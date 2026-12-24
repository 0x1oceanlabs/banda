//! How the log is heard: in order from a place in it, with no gap and no
//! repeat ([`Heard`]), by a window's subscription or by a module's durable
//! [`Listener`], whose place the kernel keeps (ADR 0082, decision 6; A5 of
//! the architecture vision).
//!
//! A module hears the log only through a listener it names
//! ([`ModuleProject::listen`]). The kernel keeps how far each has heard,
//! its cursor, in `kernel_cursors`, and it resumes from there, never from
//! the log's head: a crash loses no fact.
//!
//! - A cursor is kept in the store of the log it reads, beside that log,
//!   so a Project's cursors move with it. `source_scope` names that log's
//!   scope, and a cursor is read only against it. A listener new to a log
//!   starts at its head: what came before is history it was not there for,
//!   unless its module carries a cursor it kept itself
//!   ([`ModuleProject::listen_from`]). One name is one listener: a second
//!   that hears the same log under it, while the first does, is refused.
//! - In one scope, a reaction acks its fact in the transaction that writes
//!   what it does ([`Listener::react`]): it runs exactly once. A fact acked
//!   already is refused, and the change it came with is not kept.
//! - A reaction whose work is outside the store, as git's checkpoints, or
//!   kept by a key of its own, acks once it is done
//!   ([`Listener::ack_through`]): it may run again after a crash, so it
//!   looks before it acts, and what it does is done once.
//! - Across scopes, as a Project's module hears this machine's log
//!   ([`ModuleProject::listen_to_machine`]), the cursor and what the
//!   reaction writes are in two stores. The reaction writes under the
//!   receipt of the command `CommandId::derive(listener, event)`, and the
//!   cursor moves after ([`Listener::once`]): heard again after a crash
//!   between the two, the receipt answers, and nothing is written again.
//! - A listener says how far it has handled the log, so an effect that
//!   waits for the reactions ([`ModuleProject::reacted`]) waits for it:
//!   asking for the next fact, it has handled the one before.
//!
//! [`ModuleProject::listen`]: crate::ModuleProject::listen
//! [`ModuleProject::listen_from`]: crate::ModuleProject::listen_from
//! [`ModuleProject::listen_to_machine`]: crate::ModuleProject::listen_to_machine
//! [`ModuleProject::reacted`]: crate::ModuleProject::reacted

use crate::events::{self, Event, EventFilter};
use crate::listens;
use crate::project::{ModuleProject, Project};
use crate::store::{KERNEL, Receipt};
use crate::{CommandId, Error, ProjectId, Refusal, Tx, now_ms};
use rusqlite::{Connection, params};
use std::collections::VecDeque;
use std::sync::{Arc, Weak};
use std::time::Duration;
use tokio::sync::{broadcast, watch};

/// How many events one read of the log takes.
const PAGE: usize = 500;

/// How many events of the log a follower that asked passes before it is
/// told where it stands (#4865): what it reads again after a reconnect.
const PASSED: i64 = 1_000;

/// The longest name a module gives a listener.
const NAME: usize = 64;

/// Where a module's listener keeps its place: who listens, and in which
/// log.
pub(crate) struct Cursor {
    module: &'static str,
    /// Its row in `kernel_cursors`: `<module>.<name>`, with `@<Project>`
    /// for a Project's module that hears this machine's log. The module
    /// is named as the kernel keeps it at rest
    /// ([`kept`](crate::tables::kept)).
    key: String,
    /// The scope whose log it hears, where its cursor is.
    source: ProjectId,
    /// The Project of the module that listens, when it hears another
    /// scope's log: what its reaction writes goes there.
    home: Option<Weak<Project>>,
}

impl Cursor {
    /// `module`'s listener `name` of the log of `source`; `home` is the
    /// module's own Project when that log is another scope's.
    pub(crate) fn new(
        module: &'static str,
        kept: &'static str,
        name: &str,
        source: ProjectId,
        home: Option<&Arc<Project>>,
    ) -> Result<Cursor, Refusal> {
        let plain = !name.is_empty()
            && name.len() <= NAME
            && (name.bytes()).all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');
        if !plain {
            return Err(Refusal::invalid(format!(
                "A listener's name is 1 to {NAME} lowercase letters, digits and dashes, not \"{name}\"."
            )));
        }
        let key = match home {
            Some(home) => format!("{kept}.{name}@{}", home.id()),
            None => format!("{kept}.{name}"),
        };
        Ok(Cursor {
            module,
            key,
            source,
            home: home.map(Arc::downgrade),
        })
    }
}

/// Where `listener` stands in the log of `source`, kept from before or
/// begun now: at `carried`, a cursor its module kept itself before, or
/// else at the log's head, and never past it. Says the head too.
fn begun(
    sql: &Connection,
    listener: &str,
    source: ProjectId,
    carried: Option<i64>,
) -> Result<(i64, i64), Error> {
    let head = events::head(sql)?;
    let at = carried.map_or(head, |carried| carried.clamp(0, head));
    sql.execute(
        "INSERT INTO kernel_cursors (listener, source_scope, seq, at) VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT (listener, source_scope) DO NOTHING",
        params![listener, source, at, now_ms()],
    )?;
    let at = sql.query_row(
        "SELECT seq FROM kernel_cursors WHERE listener = ?1 AND source_scope = ?2",
        params![listener, source],
        |row| row.get(0),
    )?;
    Ok((at, head))
}

/// Moves `listener`'s cursor in the log of `source` on to `seq`; says
/// whether it moved, which it does not when it stands there or past it,
/// or has no row here.
fn moved(sql: &Connection, listener: &str, source: ProjectId, seq: i64) -> Result<bool, Error> {
    let moved = sql.execute(
        "UPDATE kernel_cursors SET seq = ?3, at = ?4
         WHERE listener = ?1 AND source_scope = ?2 AND seq < ?3",
        params![listener, source, seq, now_ms()],
    )?;
    Ok(moved == 1)
}

fn unheard() -> Refusal {
    Refusal::invalid("A listener acks only what it has heard.")
}

/// Lets go of the cursors `home`'s modules kept in this machine's log, as
/// that Project is removed: none of them hears it again.
pub(crate) async fn forget(machine: &Project, home: ProjectId) -> Result<(), Error> {
    let of = format!("@{home}");
    let forget = move |tx: &mut Tx<'_>| {
        tx.kernel().execute(
            "DELETE FROM kernel_cursors WHERE substr(listener, -length(?1)) = ?1",
            [&of],
        )?;
        Ok(())
    };
    machine.store().write(KERNEL, forget).await
}

/// Events of any module as they are committed, from a place in the log
/// on: a window's subscription, or what a module's [`Listener`] hears. It
/// holds the Project only while it reads the log, so a removed Project
/// still goes.
pub(crate) struct Heard {
    project: Weak<Project>,
    live: broadcast::Receiver<Arc<Event>>,
    filter: EventFilter,
    /// The last event heard.
    last: i64,
    /// The last event given.
    given: i64,
    /// Where a listener says how far it has handled the log.
    handled: Option<watch::Sender<i64>>,
    /// Read from the log and not yet given.
    read: VecDeque<Event>,
    /// The log is read up to the live events.
    caught_up: bool,
    /// Whether the Project of the module that listens is open, when it
    /// hears another's log: it ends as that Project closes. A watch, not
    /// that Project's log, which would wake it at each of its events.
    from: Option<watch::Receiver<()>>,
    /// For a follower that asked, where it was last told it stands
    /// ([`Step::Passed`]); none for one that did not.
    passed: Option<i64>,
    /// It hears what the installed Apps publish, as each is on and says so
    /// at the moment the fact is given (ADR 0217), and nothing else.
    published: bool,
}

/// What a follower hears next: an event, or how far it passed the log.
#[expect(
    clippy::large_enum_variant,
    reason = "taken apart as it is returned, as the `Option<Event>` before it"
)]
pub(crate) enum Step {
    Event(Event),
    /// Every event up to here that it hears was given: it may go on from
    /// here. Said as it first catches up and then once each [`PASSED`]
    /// events of the log, of any module, whatever it hears of them, so
    /// where it stands is all it says.
    Passed(i64),
}

impl Heard {
    /// The events of `project`'s log after `after` that match `filter`, as
    /// a window's subscription hears them. Listening before the log is
    /// read, nothing falls between the two.
    pub(crate) fn new(project: &Arc<Project>, after: i64, filter: EventFilter) -> Heard {
        Heard {
            project: Arc::downgrade(project),
            live: project.subscribe(),
            filter: project.store().renamed().asked(filter),
            last: after,
            given: after,
            handled: None,
            read: VecDeque::new(),
            caught_up: false,
            from: None,
            passed: None,
            published: false,
        }
    }

    /// Whether it is given `event`, which matches its filter.
    fn gives(&self, event: &Event) -> bool {
        !self.published
            || (self.project.upgrade())
                .is_some_and(|project| listens::is_published(&project.running.published(), event))
    }

    /// It says how far it passed the log too ([`Step::Passed`]), if it
    /// `asks`: first as it catches up, as if told [`PASSED`] events ago.
    pub(crate) fn passing(mut self, asks: bool) -> Heard {
        self.passed = asks.then_some(self.last - PASSED);
        self
    }

    /// The next event, in the log's order; none once the Project is gone.
    /// Falling behind the live events, it reads the log again, so none is
    /// missed. Asking for the next says the last one given is handled.
    pub(crate) async fn next(&mut self) -> Result<Option<Event>, Error> {
        loop {
            match self.step().await? {
                Some(Step::Event(event)) => return Ok(Some(event)),
                Some(Step::Passed(_)) => {}
                None => return Ok(None),
            }
        }
    }

    /// The next event, or how far it passed the log, where it asked
    /// ([`Heard::passing`]): never before an event up to there that it
    /// hears.
    pub(crate) async fn step(&mut self) -> Result<Option<Step>, Error> {
        self.reacted(self.given);
        loop {
            if self
                .from
                .as_ref()
                .is_some_and(|from| from.has_changed().is_err())
            {
                return Ok(self.end());
            }
            if let Some(event) = self.read.pop_front() {
                if !self.gives(&event) {
                    continue;
                }
                self.given = event.seq;
                return Ok(Some(Step::Event(event)));
            }
            if let Some(passed) = self.passed
                && self.caught_up
                && self.last - passed >= PASSED
            {
                self.passed = Some(self.last);
                return Ok(Some(Step::Passed(self.last)));
            }
            if !self.caught_up {
                let Some(project) = self.project.upgrade() else {
                    return Ok(None);
                };
                let after = self.last;
                let published = project.running.published();
                let filter = match self.published {
                    true => listens::read_as(&published),
                    false => self.filter.clone(),
                };
                let renamed = project.store().renamed();
                // The head with the page, in one read: a short page holds
                // all it had to hear up to there.
                let (head, page) = (project.store())
                    .view(KERNEL, move |sql| {
                        Ok(events::after(sql, after, &filter, PAGE, &renamed)?)
                    })
                    .await?;
                // What is published changed as it read: a fact of an App put
                // on meanwhile may be in the log up to that head.
                if self.published && !Arc::ptr_eq(&published, &project.running.published()) {
                    continue;
                }
                self.caught_up = page.len() < PAGE;
                if let Some(last) = page.last() {
                    self.last = last.seq;
                }
                if self.caught_up {
                    self.last = self.last.max(head);
                }
                self.read.extend(page);
                continue;
            }
            // Everything up to the last heard is handled: the log's events
            // were given, and the others are not its to react to.
            self.reacted(self.last);
            let heard = match &mut self.from {
                Some(from) => tokio::select! {
                    heard = self.live.recv() => heard,
                    _ = from.changed() => return Ok(self.end()),
                },
                None => self.live.recv().await,
            };
            match heard {
                Ok(event) if event.seq > self.last => {
                    self.last = event.seq;
                    if self.filter.matches(&event) && self.gives(&event) {
                        self.given = event.seq;
                        return Ok(Some(Step::Event(Event::clone(&event))));
                    }
                }
                Ok(_) => {}
                // Back to the log for what went by.
                Err(broadcast::error::RecvError::Lagged(_)) => self.caught_up = false,
                Err(broadcast::error::RecvError::Closed) => return Ok(None),
            }
        }
    }

    /// Its hearing Project closed: it reacts no more, so no one waits on it.
    fn end(&mut self) -> Option<Step> {
        self.handled = None;
        None
    }

    /// Says it has reacted to every event up to `seq`.
    fn reacted(&self, seq: i64) {
        if let Some(handled) = &self.handled {
            handled.send_if_modified(|was| {
                let further = seq > *was;
                if further {
                    *was = seq;
                }
                further
            });
        }
    }
}

/// A module's durable listener of a log: the events of any module that
/// match its filter, from where it last acked, each once it is committed
/// (ADR 0082, decision 6). See [`ModuleProject::listen`].
///
/// [`ModuleProject::listen`]: crate::ModuleProject::listen
pub struct Listener {
    heard: Heard,
    cursor: Cursor,
    /// The lower edge of the backlog, fixed as the cursor moves.
    resumed_after: i64,
    /// The log's head as it began: what came up to there, it hears late.
    began: i64,
}

impl Listener {
    /// `cursor`'s listener of `source`'s log, its events that match
    /// `filter` from its cursor on, begun at `carried` or the head if it
    /// has none. The effects that wait for the reactions to `source`'s log
    /// wait for it. With `from`, it ends as the Project of the module that
    /// listens closes. Refused while another listener of `source` hears
    /// it under the same name.
    pub(crate) async fn begin(
        source: &Arc<Project>,
        cursor: Cursor,
        filter: EventFilter,
        carried: Option<i64>,
        from: Option<watch::Receiver<()>>,
    ) -> Result<Listener, Error> {
        let (key, of) = (cursor.key.clone(), cursor.source);
        let begin = move |tx: &mut Tx<'_>| begun(&tx.kernel(), &key, of, carried);
        let (after, head) = source.store().write(KERNEL, begin).await?;
        let handled = source.listening(&cursor.key, after, from.clone())?;
        let heard = Heard {
            handled: Some(handled),
            from,
            ..Heard::new(source, after, filter)
        };
        Ok(Listener {
            heard,
            cursor,
            resumed_after: after,
            began: head,
        })
    }

    /// The same, of what the installed Apps publish alone.
    pub(crate) fn of_published(mut self) -> Listener {
        self.heard.published = true;
        self
    }

    /// The next event, in the log's order; none once the Project whose
    /// log it hears is gone, or the one of the module that listens.
    /// Asking for the next says the last one given is handled.
    pub async fn next(&mut self) -> Result<Option<Event>, Error> {
        if self.heard.handled.is_none() {
            return Ok(None);
        }
        self.heard.next().await
    }

    /// The Project of the module that listens, while it is open, as that
    /// module sees it: where its reaction writes.
    pub fn project(&self) -> Option<ModuleProject> {
        Some(self.home()?.module(self.cursor.module))
    }

    /// Where its reaction writes, while it is open: its module's own
    /// Project, or else the one whose log it hears.
    fn home(&self) -> Option<Arc<Project>> {
        match &self.cursor.home {
            Some(home) => home.upgrade(),
            None => self.heard.project.upgrade(),
        }
    }

    /// Whether a matching `event` from this log was waiting for this
    /// listener at startup. Recovery can ask about history too: a fact
    /// at or before the saved cursor will never be delivered again.
    pub fn late(&self, event: &Event) -> bool {
        self.resumed_after < event.seq && event.seq <= self.began
    }

    /// One reaction in the scope of the log. The listener writes it in
    /// its own module's transaction, together with the cursor (ADR 0082,
    /// decision 6). A fact already kept is refused as a conflict. An
    /// intentional no-op is a successful reaction too.
    ///
    /// Only local work belongs in `change`: it may run again after a
    /// rollback. The returned Project lets a caller hold it from commit
    /// through a following effect, without holding it during a retry.
    pub async fn react(
        &mut self,
        event: Event,
        change: impl Fn(&mut Tx<'_>, &Event) -> Result<(), Error> + Send + Sync + 'static,
    ) -> Result<ModuleProject, Error> {
        if self.cursor.home.is_some() {
            return Err(Refusal::invalid(
                "A listener of another scope's log writes through `Listener::once`.",
            )
            .into());
        }
        if event.seq > self.heard.given {
            return Err(unheard().into());
        }
        let (key, source) = (self.cursor.key.clone(), self.cursor.source);
        let write = move |tx: &mut Tx<'_>| {
            if !moved(&tx.kernel(), &key, source, event.seq)? {
                return Ok(false);
            }
            change(tx, &event)?;
            Ok(true)
        };
        let (project, kept) = self.write(write).await?;
        if !kept {
            return Err(Refusal::conflict("This fact was heard already: its reaction ran.").into());
        }
        Ok(project)
    }

    /// A fallible local read or preparation before a reaction. Keep it
    /// outside the writer. Like the transaction, it must be safe to repeat.
    pub async fn prepare<T, F: Future<Output = Result<T, Error>>>(
        &mut self,
        read: impl Fn(ModuleProject) -> F,
    ) -> Result<T, Error> {
        self.retry(|listener| {
            let project = listener.project();
            let read = &read;
            async move { read(project.ok_or(Error::Closed)?).await }
        })
        .await
    }

    /// Run one transaction again only if it rolled back. Acquire the
    /// Project afresh each time and keep it through a successful return.
    async fn write<T: Send + 'static>(
        &mut self,
        change: impl Fn(&mut Tx<'_>) -> Result<T, Error> + Send + Sync + 'static,
    ) -> Result<(ModuleProject, T), Error> {
        let change = Arc::new(change);
        self.prepare(|project| {
            let write = change.clone();
            async move {
                let value = project.write(move |tx| write(tx)).await?;
                Ok((project, value))
            }
        })
        .await
    }

    /// Keep the gate while retrying. An unexpected error or cancellation
    /// drops the sender and ends this listener. Even if its caller asks
    /// again it cannot report progress or ack a later fact past this one.
    async fn retry<T, F: Future<Output = Result<T, Error>>>(
        &mut self,
        attempt: impl Fn(&Self) -> F,
    ) -> Result<T, Error> {
        let handled = self.heard.handled.take().ok_or(Error::Closed)?;
        let mut pause = Duration::from_secs(1);
        loop {
            match attempt(self).await {
                Ok(value) => {
                    self.heard.handled = Some(handled);
                    return Ok(value);
                }
                Err(error @ (Error::Database(_) | Error::Io(_))) => {
                    tracing::warn!(listener = %self.cursor.key, seq = self.heard.given, %error, ?pause, "retrying a listener's local work");
                }
                Err(error) => return Err(error),
            }
            let mut open = self.home().ok_or(Error::Closed)?.while_open();
            tokio::select! {
                _ = open.changed() => return Err(Error::Closed),
                _ = tokio::time::sleep(pause) => {}
            }
            pause = (pause * 2).min(Duration::from_secs(30));
        }
    }

    /// Acks, by itself, every fact up to `seq`: after a reaction whose work
    /// is outside the store, as git's checkpoints, or kept by a key of its
    /// own, as pulls' links. A crash before it, and the reaction runs
    /// again, so it looks before it acts. A cursor at or past `seq` stays;
    /// one past what it has given is refused.
    pub async fn ack_through(&self, seq: i64) -> Result<(), Error> {
        if self.heard.handled.is_none() {
            return Err(Error::Closed);
        }
        if seq > self.heard.given {
            return Err(unheard().into());
        }
        self.advance(seq).await
    }

    fn advance(&self, seq: i64) -> impl Future<Output = Result<(), Error>> + use<> {
        let source = self.heard.project.upgrade();
        let (key, of) = (self.cursor.key.clone(), self.cursor.source);
        async move {
            let source = source.ok_or(Error::Closed)?;
            let through = move |tx: &mut Tx<'_>| moved(&tx.kernel(), &key, of, seq).map(drop);
            source.store().write(KERNEL, through).await
        }
    }

    /// The reaction to `event` of a listener of another scope's log:
    /// `change`, written in the listener's own Project under the receipt
    /// of the command `CommandId::derive(listener, event)`, then the
    /// cursor acked (ADR 0082, decision 4). Heard again after a crash
    /// between the two, the receipt answers, and `change` does not run:
    /// none. A listener of its own scope's log acks in its reaction's
    /// transaction instead ([`Listener::react`]), and is refused here.
    ///
    /// Its limits: the receipt is kept thirty days, as a command's, so a
    /// crash between the two and that Project closed past them, and the
    /// change runs again. And as the two stores sync each on its own, a
    /// power cut just after may keep the cursor's move and lose the change.
    pub async fn once<T: Send + 'static>(
        &mut self,
        event: &Event,
        change: impl Fn(&mut Tx<'_>) -> Result<T, Error> + Send + Sync + 'static,
    ) -> Result<Option<T>, Error> {
        if self.cursor.home.is_none() {
            let own = "A listener of its own scope's log acks in its reaction's transaction.";
            return Err(Refusal::invalid(own).into());
        }
        if event.seq > self.heard.given {
            return Err(unheard().into());
        }
        let receipt = Receipt {
            command: CommandId::derive(&self.cursor.key, &event.id.to_string()),
            module: self.cursor.module,
            kept: self
                .home()
                .ok_or(Error::Closed)?
                .store()
                .kept(self.cursor.module),
            method: self.cursor.key.clone(),
            author: event.author,
            params: Receipt::hash(&serde_json::json!(event.id)),
            source: crate::events::current(),
        };
        let write = move |tx: &mut Tx<'_>| {
            if receipt.ran(&tx.kernel())? {
                return Ok(None);
            }
            let value = change(tx)?;
            receipt.ran_now(tx)?;
            Ok(Some(value))
        };
        // A failed second commit must not rerun the first. Its receipt
        // would answer None and lose the value the caller still needs.
        let (_, written) = self.write(write).await?;
        self.retry(|listener| listener.advance(event.seq)).await?;
        Ok(written)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_listener_is_named_plainly() {
        let source = ProjectId::new();
        let own = Cursor::new("notes", "notes", "copies", source, None).unwrap();
        assert_eq!(own.key, "notes.copies");
        // A module whose id changed keeps its place under the id it had.
        let renamed = Cursor::new("jottings", "notes", "copies", source, None).unwrap();
        assert_eq!(renamed.key, "notes.copies");
        for bad in ["", "A", "a.b", "a@b", "a b", &"a".repeat(NAME + 1)] {
            assert!(
                Cursor::new("notes", "notes", bad, source, None).is_err(),
                "{bad}"
            );
        }
    }
}
