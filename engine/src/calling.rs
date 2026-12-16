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
use crate::status::{self, GATHER, Listed, Lists, PROJECTS_EVERY, Reads};
use banda_agents::counts::{self, CountedThread, Stands};
use banda_kernel::{Event, Kernel, Participant, PersonId, ProjectId, now_ms};
use banda_notifications::{Called, Calls, Standing, Teller};
use serde_json::{Value, json};
use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{broadcast, mpsc};
use tokio::task::JoinSet;
use tokio::time::Instant;

/// This engine's Tasks, counted for a Person.
#[derive(Clone)]
pub(crate) struct Counted {
    places: Places,
    kernel: Arc<Kernel>,
}

impl Counted {
    pub(crate) fn new(places: Places, kernel: Arc<Kernel>) -> Self {
        Counted { places, kernel }
    }
}

impl Calls for Counted {
    type Stands = Stands;

    /// Reads `person`'s Tasks now and after each fact that may change one,
    /// as `status.rs` follows them.
    async fn follow(&self, person: PersonId, mut teller: Teller<Stands>) {
        let mut as_them = As {
            kernel: self.kernel.clone(),
            person: Participant::Person(person),
        };
        let mut lists = Lists::default();
        let (says, mut heard) = mpsc::channel(16);
        // Who hears each Project's facts: one ends as it is dropped.
        let mut hearing: HashMap<ProjectId, JoinSet<()>> = HashMap::new();
        let mut dirty = BTreeSet::new();
        let mut projects_at = Instant::now();
        loop {
            let now = Instant::now();
            if now >= projects_at {
                projects_at = now + PROJECTS_EVERY;
                let _ = lists.read(&mut as_them).await;
                let listed: BTreeSet<ProjectId> = lists.at().map(|(project, _)| project).collect();
                hearing.retain(|project, hears| {
                    listed.contains(project) && hears.try_join_next().is_none()
                });
                for project in listed {
                    if hearing.contains_key(&project) {
                        continue;
                    }
                    if let Ok(followed) = self.kernel.follow(as_them.person, project).await {
                        let mut hears = JoinSet::new();
                        hears.spawn(hear(followed.subscribe(), project, says.clone()));
                        hearing.insert(project, hears);
                        // What came since its list was read was not heard.
                        dirty.insert(project);
                    }
                }
            }
            for project in std::mem::take(&mut dirty) {
                let _ = lists.read_again(&mut as_them, project).await;
            }
            let ms = now_ms();
            if let Some(counted) = lists.counts(ms, status::holds(&self.places)) {
                let machine = self.kernel.named().map(|named| named.name);
                let tasks = counted.threads.iter().map(standing).collect();
                teller.take(tasks, machine.as_deref());
            }
            // A Later's time comes with no fact to say so.
            let wakes = counts::wakes_next(lists.threads(), ms)
                .map(|at| now + Duration::from_millis((at - ms).unsigned_abs()) + GATHER);
            let next = wakes.map_or(projects_at, |wakes| wakes.min(projects_at));
            tokio::select! {
                Some(project) = heard.recv() => {
                    dirty.insert(project);
                    // Let the facts that come with it come too.
                    tokio::time::sleep(GATHER).await;
                    while let Ok(project) = heard.try_recv() {
                        dirty.insert(project);
                    }
                }
                () = tokio::time::sleep_until(next) => {}
            }
        }
    }
}

/// `thread` as the notifications module compares and tells it: what its
/// call is, and what a tap opens, are the agents module's to say.
fn standing(thread: &CountedThread) -> Standing<Stands> {
    Standing {
        task: thread.thread.to_string(),
        stands: thread.stands,
        call: thread.call().map(|what| Called {
            title: thread.title.clone(),
            project: thread.project_name.clone(),
            what,
            words: thread.calls.clone(),
            opens: thread.opens(),
        }),
    }
}

/// Says `project` each time its log takes a fact that may change where one
/// of its Tasks stands, until it closes.
async fn hear(
    mut facts: broadcast::Receiver<Arc<Event>>,
    project: ProjectId,
    says: mpsc::Sender<ProjectId>,
) {
    loop {
        let moves = match facts.recv().await {
            Ok(fact) => fact.module == "agents" && counts::KINDS.contains(&fact.kind.as_str()),
            // What it missed may have.
            Err(broadcast::error::RecvError::Lagged(_)) => true,
            Err(broadcast::error::RecvError::Closed) => return,
        };
        if moves && says.send(project).await.is_err() {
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
        let every: Vec<_> = (banda_kernel::methods::own().into_iter())
            .map(|(prefix, _, methods, _)| (prefix, methods))
            .chain((crate::apps::APPS.iter()).filter_map(|part| Some((part.id, (part.methods?)()))))
            .flat_map(|(prefix, methods)| methods.into_iter().map(move |one| (prefix, one)))
            .collect();
        for listed in [Listed::Projects, Listed::Threads(ProjectId::new())] {
            // A read added to it comes into the list above.
            match listed {
                Listed::Projects | Listed::Threads(_) => {}
            }
            let (name, _) = listed.method();
            let (_, method) = (every.iter())
                .find(|(prefix, one)| format!("{prefix}.{}", one.name) == name)
                .unwrap_or_else(|| panic!("{name} is a method"));
            assert_eq!(method.does, Does::Read, "{name}");
            assert!(method.kind == Kind::Call, "{name} is no command");
            assert!(method.right == Right::Read, "{name}");
        }
    }
}
