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
use banda_agents::counts::{self, CountedThread};
use banda_kernel::{Event, Kernel, Participant, PersonId, ProjectId, now_ms};
use banda_notifications::{Called, Read, Standing, Teller};
use serde_json::{Value, json};
use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;
use tokio::sync::{broadcast, mpsc};
use tokio::task::{AbortHandle, JoinSet};
use tokio::time::Instant;

/// Hands `teller` `person`'s Tasks, now and after each fact that may
/// change one, as `status.rs` follows them, until it is dropped.
pub(crate) async fn follow(
    places: Places,
    kernel: Arc<Kernel>,
    person: PersonId,
    mut teller: Teller,
) {
    let person = Participant::Person(person);
    let mut as_them = As {
        kernel: kernel.clone(),
        person,
    };
    let mut lists = Lists::default();
    let (says, mut moved) = mpsc::channel(16);
    // Who hears each Project's facts: all end as this does.
    let mut hears = JoinSet::new();
    let mut heard: HashMap<ProjectId, AbortHandle> = HashMap::new();
    let mut dirty = BTreeSet::new();
    let mut projects_at = Instant::now();
    loop {
        let now = Instant::now();
        if now >= projects_at {
            projects_at = now + PROJECTS_EVERY;
            let _ = lists.read(&mut as_them).await;
            while hears.try_join_next().is_some() {}
            let listed: HashMap<ProjectId, i64> = lists.at().collect();
            heard.retain(|project, hears| {
                let stays = listed.contains_key(project);
                if !stays {
                    hears.abort();
                }
                stays && !hears.is_finished()
            });
            for (project, at) in listed {
                if heard.contains_key(&project) {
                    continue;
                }
                if let Ok(log) = kernel.follow(person, project).await {
                    let facts = log.subscribe();
                    heard.insert(project, hears.spawn(hear(facts, project, says.clone())));
                    // What came since its list was read was not heard.
                    let missed = log.events_after(at, counts::heard(), 1).await;
                    if missed.is_ok_and(|missed| !missed.is_empty()) {
                        dirty.insert(project);
                    }
                }
            }
        }
        for project in std::mem::take(&mut dirty) {
            let _ = lists.read_again(&mut as_them, project).await;
        }
        let ms = now_ms();
        if let Some(counted) = lists.counts(ms, status::holds(&places)) {
            let machine = kernel.named().map(|named| named.name);
            let mut read: Read = (lists.at())
                .map(|(project, _)| (project, Vec::new()))
                .collect();
            for thread in &counted.threads {
                read.entry(thread.project)
                    .or_default()
                    .push(standing(thread));
            }
            teller.take(read, lists.away(), machine.as_deref());
        }
        let next = lists.looks_next(now, ms).min(projects_at);
        tokio::select! {
            Some(project) = moved.recv() => {
                dirty.insert(project);
                // Let the facts that come with it come too.
                tokio::time::sleep(GATHER).await;
                while let Ok(project) = moved.try_recv() {
                    dirty.insert(project);
                }
            }
            () = tokio::time::sleep_until(next) => {}
        }
    }
}

/// `thread` as the notifications module compares and tells it: what its
/// call is, and what a tap opens, are the agents module's to say.
fn standing(thread: &CountedThread) -> Standing {
    Standing {
        task: thread.thread.to_string(),
        stands: json!(thread.stands),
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
    let moves_one = counts::heard();
    loop {
        let moves = match facts.recv().await {
            Ok(fact) => moves_one.matches(&fact),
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
