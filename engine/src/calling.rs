//! Who calls each Person on this machine, for the notifications module,
//! which tells them of it (ADR 0196): the agents module's counts, as this
//! engine lists them for that Person.
//!
//! They are read in the engine's own process, as that Person and by their
//! rights, the owner's and each member's by one road: no token of theirs
//! is made, and nothing but the two lists ([`Listed`]) is asked, so this
//! road never acts as them. `status.rs` reads the same lists over a
//! connection, for the bar. A Task that does not call its reader
//! (`banda_agents::rings`) calls them here neither (#3425).

use crate::Failure;
use crate::places::Places;
use crate::status::{self, GATHER, Listed, Lists, Reads};
use banda_agents::counts::{Calls, CountedThread};
use banda_kernel::{Event, EventFilter, Kernel, Participant, PersonId, ProjectId, now_ms};
use banda_notifications::{Called, Chime, Read, Teller};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::{broadcast, mpsc};
use tokio::task::{AbortHandle, JoinSet};

/// Hands `teller` `person`'s Tasks, now, after each fact that may change
/// one, as `status.rs` follows them, and as a window of theirs comes, until
/// it is dropped.
pub(crate) async fn follow(
    places: Places,
    kernel: Arc<Kernel>,
    person: PersonId,
    mut teller: Teller,
) {
    let mut lists = Lists::new(kernel.machine());
    let mut heard = Heard::new(kernel.clone(), person);
    loop {
        heard.catch_up(&mut lists).await;
        let ms = now_ms();
        if let Some(counted) = lists.counts(ms, status::holds(&places)) {
            let machine = kernel.named().map(|named| named.name);
            let mut read: Read = (lists.at())
                .map(|(project, _)| (project, Vec::new()))
                .collect();
            for thread in &counted.threads {
                read.entry(thread.project)
                    .or_default()
                    .extend(called(thread));
            }
            teller.take(read, heard.at..ms, lists.away(), machine.as_deref());
        }
        let moved = tokio::select! {
            moved = heard.moved() => Some(moved),
            () = teller.called_for() => None,
            () = lists.looks_next(ms) => None,
        };
        if let Some(moved) = moved {
            heard.gather(moved, &mut lists).await;
        }
    }
}

/// `person`'s lists as read in the engine's own process, and the logs they
/// come from, each heard for the facts that move them.
pub(crate) struct Heard {
    kernel: Arc<Kernel>,
    as_them: As,
    says: mpsc::Sender<ProjectId>,
    moves: mpsc::Receiver<ProjectId>,
    /// Who hears each log's facts: all end as this does.
    hears: JoinSet<()>,
    heard: HashMap<ProjectId, AbortHandle>,
    /// When the lists were last read: what begins to move from then on may
    /// not be in that reading.
    pub(crate) at: i64,
}

impl Heard {
    pub(crate) fn new(kernel: Arc<Kernel>, person: PersonId) -> Heard {
        let (says, moves) = mpsc::channel(16);
        Heard {
            as_them: As {
                kernel: kernel.clone(),
                person: Participant::Person(person),
            },
            kernel,
            says,
            moves,
            hears: JoinSet::new(),
            heard: HashMap::new(),
            at: now_ms(),
        }
    }

    /// Reads what of `lists` moved, and hears each of its logs not heard
    /// yet; those gone it hears no more.
    pub(crate) async fn catch_up(&mut self, lists: &mut Lists) {
        self.at = now_ms();
        let _ = lists.catch_up(&mut self.as_them).await;
        let logs: HashMap<ProjectId, i64> = lists.logs().collect();
        self.heard.retain(|log, hears| {
            let stays = logs.contains_key(log);
            if !stays {
                hears.abort();
            }
            stays && !hears.is_finished()
        });
        for (log, at) in logs {
            if self.heard.contains_key(&log) {
                continue;
            }
            let Ok(follows) = self.kernel.follow(self.as_them.person, log).await else {
                lists.unheard();
                continue;
            };
            let facts = hear(
                follows.subscribe(),
                lists.moves(log),
                log,
                self.says.clone(),
            );
            self.heard.insert(log, self.hears.spawn(facts));
            // What came since its list was read was not heard.
            let missed = follows.events_after(at, lists.moves(log), 1).await;
            if missed.is_ok_and(|missed| !missed.is_empty()) {
                lists.moved(log);
            }
        }
    }

    /// Returns as a fact moves a list, or as a log closes. Each select it
    /// is one branch of may drop it, so it holds nothing it took: what
    /// comes with a fact is [`Heard::gather`]'s.
    pub(crate) async fn moved(&mut self) -> Moved {
        tokio::select! {
            Some(log) = self.moves.recv() => Moved::Logs(vec![log]),
            Some(ended) = self.hears.join_next() => {
                // A log closed, as a Project opens anew in another folder:
                // what stopped hearing as its Project went did not.
                let mut closed = ended.is_ok();
                while let Some(ended) = self.hears.try_join_next() {
                    closed |= ended.is_ok();
                }
                Moved::Closed(closed)
            }
        }
    }

    /// Tells `lists` what `moved` moved, with the facts that come with it
    /// (`GATHER`), so they are read again once.
    pub(crate) async fn gather(&mut self, moved: Moved, lists: &mut Lists) {
        if let Moved::Logs(mut logs) = moved {
            tokio::time::sleep(GATHER).await;
            while let Ok(log) = self.moves.try_recv() {
                logs.push(log);
            }
            return Moved::Logs(logs).tell(lists);
        }
        moved.tell(lists);
    }
}

/// What [`Heard::moved`] found.
pub(crate) enum Moved {
    /// Facts in these logs moved what they list.
    Logs(Vec<ProjectId>),
    /// A log ended; whether one closed, so the Projects are read again.
    Closed(bool),
}

impl Moved {
    /// Tells `lists` what to read again.
    pub(crate) fn tell(self, lists: &mut Lists) {
        match self {
            Moved::Logs(logs) => logs.into_iter().for_each(|log| lists.moved(log)),
            Moved::Closed(true) => lists.unheard(),
            Moved::Closed(false) => {}
        }
    }
}

/// What `thread` calls its Person for, as the notifications module tells
/// it: what it is, since when, and what a tap opens are the agents
/// module's to say. None of what rings nowhere.
/// Each Question behind its first is told of as it is asked, by a notice
/// of its own (ADR 0198).
fn called(thread: &CountedThread) -> Vec<Called> {
    let first = || {
        Some(Called {
            task: thread.thread.to_string(),
            behind: false,
            chime: thread.stands.calls.and_then(chime)?,
            since: thread.stands.since?,
            by: thread.stands.by?.to_string(),
            title: thread.title.clone(),
            project: thread.project_name.clone(),
            what: thread.call()?,
            words: thread.calls.clone(),
            opens: thread.opens.clone(),
        })
    };
    let behind = thread.behind.iter().filter_map(|asks| {
        Some(Called {
            behind: true,
            by: asks.by.to_string(),
            since: asks.since?,
            what: asks.call,
            words: asks.calls.clone(),
            ..first()?
        })
    });
    first().into_iter().chain(behind).collect()
}

/// How a window tells of `calls`; none of what rings nowhere.
fn chime(calls: Calls) -> Option<Chime> {
    match calls {
        Calls::Asking => Some(Chime::Asking),
        Calls::Done => Some(Chime::Done),
        Calls::Failed => Some(Chime::Failed),
        Calls::Woke | Calls::Held => None,
    }
}

/// Says `log`, whose `facts` these are, each time it takes one of `which`,
/// until it closes.
async fn hear(
    mut facts: broadcast::Receiver<Arc<Event>>,
    which: EventFilter,
    log: ProjectId,
    says: mpsc::Sender<ProjectId>,
) {
    loop {
        let moves = match facts.recv().await {
            Ok(fact) => which.matches(&fact),
            // What it missed may have.
            Err(broadcast::error::RecvError::Lagged(_)) => true,
            Err(broadcast::error::RecvError::Closed) => return,
        };
        if moves && says.send(log).await.is_err() {
            return;
        }
    }
}

/// A Person, who reads the lists in the engine's own process: by their
/// rights, as the router decides them, and under no command's ID, so it
/// runs no command for them.
struct As {
    kernel: Arc<Kernel>,
    person: Participant,
}

impl Reads for As {
    async fn read(&mut self, what: Listed) -> Result<Value, Failure> {
        let (method, project) = what.method();
        (self.kernel)
            .call(self.person, method, project, None, json!({}))
            .await
            .map_err(Failure::Refused)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use banda_kernel::methods::Does;
    use banda_kernel::{Kind, Right};

    /// What is read as a Person only reads: each of the lists is a `call`
    /// that does nothing, by the right every member has. [`Listed`] is all
    /// [`As`] can ask, so one more read is held here too.
    #[test]
    fn what_is_read_as_a_person_changes_nothing() {
        let known = crate::methods::known(None);
        for listed in [Listed::Projects, Listed::Threads(ProjectId::new())] {
            // A read added to it comes into the list above.
            match listed {
                Listed::Projects | Listed::Threads(_) => {}
            }
            let (name, _) = listed.method();
            let method = &(known.iter().find(|one| one.method == name))
                .unwrap_or_else(|| panic!("{name} is a method"))
                .line;
            assert_eq!(method.does, Does::Read, "{name}");
            assert!(method.kind == Kind::Call, "{name} is no command");
            assert!(method.right == Right::Read, "{name}");
        }
    }
}
