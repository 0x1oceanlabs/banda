//! What a removed member had waiting in a Project ends as they are removed
//! (#5369): each turn that waits and is theirs, unrun, each wait their turn
//! left, each failed turn put off to go again, and each message it sent that
//! waits for a yes or for a machine that is away. So nothing of it goes by
//! itself, though they be a member again before it would have. Their messages
//! stay in the Task, and their Arcs are held whole. What is another's in the
//! same Task goes on.

use super::*;
use crate::{held, laters, queued, waits};
use banda_kernel::{Event, Listener};
use std::collections::BTreeSet;

/// The listener that hears it, as `app.toml` declares it.
pub const LISTENER: &str = "gone-members";

/// Ends what each member had waiting here, as they are removed: what was
/// sent or set before that alone, where it is heard late.
pub async fn follow(mut heard: Listener) {
    loop {
        let fact = match heard.next().await {
            Ok(Some(fact)) => fact,
            Ok(None) => return,
            Err(error) => {
                tracing::warn!(%error, "that a member is removed is heard no more");
                return;
            }
        };
        let Some(here) = heard.project() else {
            return;
        };
        // Held weakly: a write that is tried again goes on until the
        // Project closes.
        let project = here.downgrade();
        let at = fact.at;
        // The owner keeps all, by any name of theirs.
        let ended = match removed(&fact).filter(|person| !owns(&here, *person)) {
            Some(gone) => {
                if !heard.late(&fact) {
                    known_gone(&here, gone).await;
                }
                drop(here);
                let theirs = move |person, since| person == gone && since <= at;
                let ended = heard.once(&fact, move |tx| {
                    let project = project.upgrade().ok_or(Error::Closed)?;
                    end(tx, &project, theirs)
                });
                ended.await.map(drop)
            }
            None => heard.ack_through(fact.seq).await,
        };
        // A store that is busy or full it tried again itself; the rest is
        // [`sweep`]'s, as the Project opens again.
        if let Err(error) = ended {
            tracing::warn!(%error, "what a removed member had waiting is not ended");
            return;
        }
    }
}

/// Waits until the kernel has `person` as a member no more: it reads its
/// members anew just after it wrote the fact that says so. One who is a
/// member again by now is waited for in vain, for a moment.
async fn known_gone(project: &ModuleProject, person: PersonId) {
    for _ in 0..100 {
        if left(project, person) {
            return;
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
}

/// Whom `fact` says is a member no more.
fn removed(fact: &Event) -> Option<PersonId> {
    let out = fact.payload.get("role") == Some(&serde_json::Value::Null);
    fact.subject.as_ref().filter(|_| out)?.parse().ok()
}

/// Ends what those who left had waiting in `project`, as it opens: they may
/// have been removed while it was closed, or by an engine from before.
pub fn sweep(tx: &mut Tx<'_>, project: &ModuleProject) -> Result<(), Error> {
    end(tx, project, |person, _| left(project, person))
}

/// Ends, in `project`, what is of those `theirs` says and waited
/// from then.
fn end(
    tx: &mut Tx<'_>,
    project: &ModuleProject,
    theirs: impl Fn(PersonId, i64) -> bool,
) -> Result<(), Error> {
    let (mut resting, mut said) = (BTreeSet::new(), BTreeSet::new());
    for (arc, agent) in store::every_arc(tx.sql())? {
        // One who is a member again by now has it go on.
        let gone = |who| theirs(who, i64::MIN) && left(project, who);
        if acts_for(tx.sql(), arc)?.is_some_and(gone) {
            rest(tx, arc, agent)?;
            resting.insert(arc);
        }
    }
    for (thread, source, subject, set, person) in store::every_wait(tx.sql())? {
        let theirs = or_began(tx.sql(), thread, person)?.is_some_and(|who| theirs(who, set));
        if theirs
            && !resting.contains(&thread)
            && let Some(agent) = store::agent_of(tx.sql(), thread)?
        {
            let on = (&*source, &*subject, None);
            waits::wait(tx, Participant::Agent(agent), thread, on, None)?;
            said.insert((thread, agent, Stopped::Work));
        }
    }
    for (thread, person, mut later) in store::every_resume(tx.sql())? {
        let set = later.at;
        let turn = later.resume.map(|turn| store::turn(tx.sql(), turn));
        let whose = match turn.transpose()?.flatten() {
            Some(turn) => whose_turn(tx.sql(), &turn)?,
            None => None,
        };
        let theirs = theirs(person, set) || whose.is_some_and(|person| theirs(person, set));
        // In a held Arc too: it would let the queue go.
        let rests = resting.contains(&thread);
        if (theirs || rests)
            && let Some(agent) = store::agent_of(tx.sql(), thread)?
        {
            // The Task wakes at its time still.
            later.resume = None;
            laters::keep(tx, Participant::Agent(agent), (thread, person), &later)?;
            if !rests {
                said.insert((thread, agent, Stopped::Work));
            }
        }
    }
    for (item, thread, person, at) in held::every(tx.sql())? {
        if theirs(person, at) && !resting.contains(&thread) {
            held::stop(tx, item)?;
        }
    }
    // After the waits: one that ends would tell a wait of theirs, in a new turn.
    for (turn, sent) in store::every_queued(tx.sql())? {
        if resting.contains(&turn.thread) || !is_of(tx.sql(), &turn, |person| theirs(person, sent))?
        {
            continue;
        }
        let (agent, stopped) = (
            turn.agent,
            Stopped::of(&turn, &writer::known(tx.sql(), &turn)?),
        );
        let thread = turn.thread;
        stop(tx, turn, |person| theirs(person, sent))?;
        said.insert((thread, agent, stopped));
    }
    for (id, person, at) in queued::every(tx.sql())? {
        if theirs(person, at) {
            queued::stop(tx.sql(), &id)?;
        }
    }
    for (thread, agent, stopped) in said {
        say_stopped(tx, project, thread, agent, stopped)?;
    }
    Ok(())
}
