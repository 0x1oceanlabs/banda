//! A Project's event log, durable listeners, reactions, tallies, and store
//! reads, writes and commands.

use super::{ModuleProject, Project};
use crate::cursors::{Cursor, Listener};
use crate::events::{self, Event, EventFilter};
use crate::kernel::Entry;
use crate::listens;
use crate::store::Receipt;
use crate::{CommandId, Error, Participant, Refusal, Tx};
use serde_json::Value;
use std::collections::BTreeMap;
use std::fmt::Display;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{broadcast, watch};

/// What a module of the machine counts in every Project's log: see
/// [`ModuleProject::tally`].
#[derive(Clone, Debug, Default)]
pub struct Tally {
    pub module: String,
    pub kind: String,
    /// The payload's field it counts by; none counts them all as one.
    pub by: Option<String>,
    /// From when, and till when, in ms since the epoch.
    pub from: i64,
    pub to: i64,
}

/// A module's events as they are committed: see [`ModuleProject::committed`].
pub struct Committed {
    events: broadcast::Receiver<Arc<Event>>,
    filter: EventFilter,
}

impl Committed {
    /// Returns once one is committed, or when some were missed, so the
    /// caller reads again. Once the Project closes it never returns: the
    /// caller bounds the wait.
    pub async fn next(&mut self) {
        loop {
            match self.events.recv().await {
                Ok(event) if self.filter.matches(&event) => return,
                Ok(_) => {}
                Err(broadcast::error::RecvError::Lagged(_)) => return,
                Err(broadcast::error::RecvError::Closed) => std::future::pending().await,
            }
        }
    }
}

/// How far one listener of a Project's log has reacted, while it listens.
pub(super) struct Reaction {
    handled: watch::Receiver<i64>,
    /// Whether the Project of the module that listens is open, when it
    /// hears another scope's log.
    home: Option<watch::Receiver<()>>,
}

impl Reaction {
    /// It reacts no more once its listener is gone or ended, or the
    /// Project of its module closed.
    fn live(&self) -> bool {
        self.handled.has_changed().is_ok()
            && (self.home.as_ref()).is_none_or(|home| home.has_changed().is_ok())
    }
}

impl Project {
    /// The log's position now.
    async fn head(&self) -> Result<i64, Error> {
        self.store.read(|sql| Ok(events::head(sql)?)).await
    }

    /// Closes with this Project, without keeping it open.
    pub(crate) fn while_open(&self) -> watch::Receiver<()> {
        self.open.subscribe()
    }

    /// Committed events from now on, in order.
    pub fn subscribe(&self) -> broadcast::Receiver<Arc<Event>> {
        self.store.subscribe()
    }

    /// Stored events after `after` that match `filter`, at most `limit`.
    pub async fn events_after(
        &self,
        after: i64,
        filter: EventFilter,
        limit: usize,
    ) -> Result<Vec<Event>, Error> {
        let renamed = self.store.renamed();
        self.store
            .read(move |sql| Ok(events::after(sql, after, &filter, limit, &renamed)?))
            .await
    }

    /// The listener `key` of this log, handled up to `after`: an effect
    /// that waits for the reactions ([`ModuleProject::reacted`]) waits for
    /// it until its sender says it handled more, or is dropped, or `home`,
    /// the Project of the module that listens, closes. Refused as
    /// `conflict` while another listener hears this log under its key.
    pub(crate) fn listening(
        &self,
        key: &str,
        after: i64,
        home: Option<watch::Receiver<()>>,
    ) -> Result<watch::Sender<i64>, Refusal> {
        let mut reactions = self.reactions.lock().unwrap();
        reactions.retain(|_, reaction| reaction.live());
        if reactions.contains_key(key) {
            return Err(Refusal::conflict(format!(
                "The listener {key} hears this log already: one name is one listener."
            )));
        }
        let (handled, reaction) = watch::channel(after);
        let reaction = Reaction {
            handled: reaction,
            home,
        };
        reactions.insert(key.to_owned(), reaction);
        Ok(handled)
    }
}

impl ModuleProject {
    /// One change in one transaction, outside any command: what a module
    /// writes as its effects run. Its events go out after commit.
    pub async fn write<T: Send + 'static>(
        &self,
        change: impl FnOnce(&mut Tx<'_>) -> Result<T, Error> + Send + 'static,
    ) -> Result<T, Error> {
        self.project.store.write(self.module, change).await
    }

    /// The name the kernel keeps this module's rows by at rest here: see
    /// [`kept`](crate::tables::kept).
    fn kept(&self) -> &'static str {
        self.project.store.kept(self.module)
    }

    /// This module's events of `kinds` about `subject`, from now on, as
    /// each is committed: a module waits on them for what was written, in
    /// place of reading again. Made before the read it waits after, so
    /// nothing committed between the two is missed.
    pub fn committed(&self, subject: impl Display, kinds: &[&str]) -> Committed {
        Committed {
            events: self.project.subscribe(),
            filter: EventFilter {
                module: Some(self.module.to_owned()),
                subject: Some(subject.to_string()),
                kinds: Some(kinds.iter().map(|&kind| kind.to_owned()).collect()),
            },
        }
    }

    /// Every module's stored events after `after` that match `filter`, at
    /// most `limit`.
    pub async fn events_after(
        &self,
        after: i64,
        filter: EventFilter,
        limit: usize,
    ) -> Result<Vec<Event>, Error> {
        self.project.events_after(after, filter, limit).await
    }

    /// The log's position as it stood at `at`, in ms since the epoch: its
    /// last event made before then, or 0. With [`ModuleProject::events_after`],
    /// what the log took in a span of time.
    pub async fn position_at(&self, at: i64) -> Result<i64, Error> {
        (self.project.store)
            .read(move |sql| Ok(events::position_at(sql, at)?))
            .await
    }

    /// The newest of every module's stored events before `before` in the
    /// log that matches `filter`.
    pub async fn event_before(
        &self,
        before: i64,
        filter: EventFilter,
    ) -> Result<Option<Event>, Error> {
        let renamed = self.project.store.renamed();
        (self.project.store)
            .read(move |sql| Ok(events::before(sql, before, &filter, &renamed)?))
            .await
    }

    /// This module's listener `name` of this scope's log: the events that
    /// match `filter`, its own or those of the part its manifest declares
    /// for `name` ([`ModuleProject::hears`]), from where it last acked, and
    /// then each
    /// as it is committed (ADR 0082, decision 6). How a module reacts to
    /// what another did, as git keeps a checkpoint as a turn starts (ADR
    /// 0034). A listener new to the log hears from now on. Its reaction
    /// acks each fact in the transaction that writes it
    /// ([`Listener::react`]), so it runs once; or, its work outside the
    /// store, once that is done ([`Listener::ack_through`]), so after a
    /// crash it may run again, and looks before it acts. After a restart
    /// it hears again only what it did not ack. An effect that waits for
    /// the reactions ([`ModuleProject::reacted`]) waits until it has
    /// handled each one before. `name` is lowercase letters, digits and
    /// dashes, fixed in the module's code, and names what it does: another
    /// name is another listener, which starts from the head. A second
    /// listener under a name that hears already is refused as `conflict`.
    pub async fn listen(&self, name: &'static str, filter: EventFilter) -> Result<Listener, Error> {
        self.listen_from(name, filter, None).await
    }

    /// [`ModuleProject::listen`], begun at `carried` when the listener has
    /// no cursor yet: where the module heard up to with a cursor of its
    /// own, from before the kernel kept them, so no fact is heard twice or
    /// lost as it moves over.
    pub async fn listen_from(
        &self,
        name: &'static str,
        filter: EventFilter,
        carried: Option<i64>,
    ) -> Result<Listener, Error> {
        let published = listens::admits(&*self.itself()?, name, &filter)?;
        let cursor = Cursor::new(self.module, self.kept(), name, self.project.id, None)?;
        let listener = Listener::begin(&self.project, cursor, filter, carried, None).await?;
        Ok(match published {
            true => listener.of_published(),
            false => listener,
        })
    }

    /// What this module's listener `name` hears of another part, as its
    /// `app.toml` declares it in `[needs.listens.<name>]`: the part, and
    /// the kinds of its facts ([`Module::manifest`](crate::Module::manifest)). A listener takes it
    /// for its filter, so the module's code names no other part. Refused
    /// as `forbidden` when the manifest declares no such listener.
    pub fn hears(&self, name: &str) -> Result<EventFilter, Refusal> {
        listens::declared(&*self.itself()?, name)
    }

    /// This module's listener `name` of this machine's log: its events that
    /// match `filter`, as [`ModuleProject::listen`] hears this scope's. How
    /// a module of a Project reacts to what this computer did, as `agents`
    /// lets go of its Harness processes after a sign-in (ADR 0040, decision
    /// 3). Its cursor is kept in the machine's store, beside the log it
    /// reads, so what it writes in this Project goes through
    /// [`Listener::once`], and work outside any store acks by itself. The
    /// machine's [`ModuleProject::reacted`] waits for it. It ends as this
    /// Project closes, and its cursor goes as this Project is removed.
    /// None for a module of the machine, or while the engine has none.
    pub async fn listen_to_machine(
        &self,
        name: &'static str,
        filter: EventFilter,
    ) -> Result<Option<Listener>, Error> {
        listens::admits_of_machine(&*self.itself()?, name, &filter)?;
        let Some(machine) = &self.project.machine else {
            return Ok(None);
        };
        let cursor = Cursor::new(
            self.module,
            self.kept(),
            name,
            machine.id,
            Some(&self.project),
        )?;
        let home = Some(self.project.while_open());
        let listener = Listener::begin(machine, cursor, filter, None, home).await?;
        Ok(Some(listener))
    }

    /// The machine's Projects, once each one found as the engine started was
    /// tried. None for a module of a Project.
    async fn every(&self) -> Option<crate::kernel::Projects> {
        self.project.peers.as_ref()?.opened().await;
        self.project.projects.as_ref()?.upgrade()
    }

    /// How many Projects this machine has, the missing too. It waits as
    /// [`tally`](Self::tally) does. None for a module of a Project.
    pub async fn projects(&self) -> Option<usize> {
        Some(self.every().await?.read().await.len())
    }

    /// How many events of `tally.module`'s `tally.kind` every open Project's
    /// log took in `tally.from..tally.to`, in ms since the epoch, by the
    /// text of their payload's `tally.by` field, or `""` without one. Only
    /// these numbers cross the wall, for a module of the machine, which
    /// never hears a Project's log (ADR 0040, decision 3, as ADR 0039 amends
    /// it): no Project, subject, author or word. So `by` names a field whose
    /// values are a few names, such as a Harness's. Another part's facts it
    /// counts only as its manifest declares them (`[needs.listens]`), and
    /// is refused the rest. As the engine starts it waits until each Project
    /// found was tried: a module never waits for it as it opens. None for a
    /// module of a Project.
    pub async fn tally(&self, tally: Tally) -> Result<Option<BTreeMap<String, u64>>, Error> {
        listens::counts(&*self.itself()?, &tally.module, &tally.kind)?;
        let Some(projects) = self.every().await else {
            return Ok(None);
        };
        let by = tally.by.clone().unwrap_or_default();
        if !by.chars().all(|c| c.is_ascii_lowercase() || c == '_') {
            return Err(Refusal::invalid("A tally is by a plain field of the payload.").into());
        }
        let open: Vec<Arc<Project>> = (projects.read().await.values())
            .filter_map(|entry| match entry {
                Entry::Open(project) => Some(project.clone()),
                Entry::Closed { .. } => None,
            })
            .collect();
        // The payload itself is no text: all of it counts as one.
        let path = match by.as_str() {
            "" => "$".to_owned(),
            by => format!("$.{by}"),
        };
        let mut all = BTreeMap::new();
        for project in open {
            let (tally, path, renamed) = (tally.clone(), path.clone(), project.store.renamed());
            let read =
                move |sql: &rusqlite::Connection| Ok(events::tally(sql, &tally, &path, &renamed)?);
            for (by, count) in project.store.read(read).await? {
                *all.entry(by).or_default() += count;
            }
        }
        Ok(Some(all))
    }

    /// Waits until every module reacting to the log has handled what is
    /// in it now, at most `within`, and says whether they all did: an
    /// effect about to change the world lets them react first, as an
    /// Agent's turn lets git keep the work tree as it began.
    pub async fn reacted(&self, within: Duration) -> bool {
        let Ok(at) = self.at().await else {
            return false;
        };
        let reactions: Vec<_> = {
            let mut reactions = self.project.reactions.lock().unwrap();
            reactions.retain(|_, reaction| reaction.live());
            let handled = reactions.values().map(|reaction| &reaction.handled);
            handled.cloned().collect()
        };
        let all = async {
            for mut reaction in reactions {
                let _ = reaction.wait_for(|handled| *handled >= at).await;
            }
        };
        tokio::time::timeout(within, all).await.is_ok()
    }

    /// A read of this module's own tables, on the Project's reader
    /// connection: SQL that reaches another table is refused.
    pub async fn read<T: Send + 'static>(
        &self,
        query: impl FnOnce(&rusqlite::Connection) -> Result<T, Error> + Send + 'static,
    ) -> Result<T, Error> {
        self.project.store.read_as(self.module, query).await
    }

    /// Reads a view of this module's own tables together with the log
    /// position it is current at, in one read transaction. A window shows
    /// the view, then follows the events after that position (ADR 0002,
    /// decision 5).
    pub async fn view<T: Send + 'static>(
        &self,
        query: impl FnOnce(&rusqlite::Connection) -> Result<T, Error> + Send + 'static,
    ) -> Result<(i64, T), Error> {
        self.project.store.view(self.module, query).await
    }

    /// The log position now: what a view read now is current at, for an
    /// answer read outside the Project's data, as git's.
    pub async fn at(&self) -> Result<i64, Error> {
        self.project.head().await
    }

    /// The receipt of `command`, made by `author` for `method` with
    /// `params`.
    pub(crate) fn receipt(
        &self,
        command: CommandId,
        method: &str,
        author: Participant,
        params: &Value,
    ) -> Receipt {
        Receipt {
            command,
            module: self.module,
            kept: self.kept(),
            method: method.to_owned(),
            author,
            params: Receipt::hash(params),
            source: crate::events::current(),
        }
    }

    pub(crate) async fn command<T: Send + 'static>(
        &self,
        receipt: Receipt,
        change: impl FnOnce(&mut Tx<'_>) -> Result<T, Error> + Send + 'static,
    ) -> Result<T, Refusal> {
        self.project.store.command(receipt, change).await
    }
}
