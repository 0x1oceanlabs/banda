//! What a removed member had waiting in a Project ends as they are removed
//! (#5369): each turn that waits and is theirs, unrun, each wait their turn
//! left, each failed turn put off to go again, and each message it sent that
//! waits for a yes or for a machine that is away. So nothing of it goes by
//! itself, though they be a member again before it would have. Their messages
//! stay in the Task, and their Arcs are held whole. What is another's in the
//! same Task goes on.
//!
//! Who hears that they were removed ends it ([`follow`]). Where that is late
//! or fails, their own next command here does, before it writes ([`before`]).
//! Until it is done no turn starts for them, whatever failed, as nothing here
//! can be newer ([`is_over`]): so nothing from before a removal begins however
//! soon they are a member again. Of one who is, all from before they were
//! again is over, but what their Arc has.
//!
//! No clock says what is from before, as one may be set back, and a Task may
//! come from a machine whose clock is another. All of theirs that is here as
//! it ends is, since they write nothing here until it did; and what comes of
//! that later, as an answer, is known by the place each Task's log had then
//! (`agents_before`).

use super::*;
use crate::{held, laters, queued, waits};
use banda_kernel::{Call, Event, Listener};
use rusqlite::{OptionalExtension, params};
use std::collections::BTreeSet;

/// The listener that hears it, as `app.toml` declares it.
pub const LISTENER: &str = "gone-members";

/// Ends what each member had waiting here as they are removed, and what came
/// for them meanwhile as they are a member again ([`first`]).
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
        // The owner keeps all, by any name of theirs.
        let person = fact.subject.as_ref().and_then(|person| person.parse().ok());
        let ended = match person.filter(|person| !owns(&here, *person)) {
            Some(person) => {
                known(&here, person, &fact).await;
                drop(here);
                let ended = heard.once(&fact, move |tx| {
                    let project = project.upgrade().ok_or(Error::Closed)?;
                    first(tx, &project, person, &[])
                });
                ended.await.map(drop)
            }
            None => heard.ack_through(fact.seq).await,
        };
        // A store that is busy or full it tried again itself; the rest ends
        // with their next command, or as the Project opens again.
        if let Err(error) = ended {
            tracing::warn!(%error, "what a removed member had waiting is not ended");
            return;
        }
    }
}

/// Waits, for a moment, until the kernel knows what `fact` says of `person`:
/// it reads its members anew just after it wrote that.
async fn known(project: &ModuleProject, person: PersonId, fact: &Event) {
    let removed = fact.payload.get("role") == Some(&serde_json::Value::Null);
    for _ in 0..100 {
        if left(project, person) == removed {
            return;
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
}

/// Ends what each of `removed` had here from before, as `project` opens and
/// before any of it goes on: they may have been removed while it was closed.
/// Where that fails, it ends later, as [`self`] says: it keeps no Project
/// shut.
pub async fn ends(project: &ModuleProject, removed: Vec<PersonId>) {
    for person in removed {
        if let Err(error) = ends_of(project, person).await {
            tracing::warn!(%error, "what a removed member had waiting is not ended yet");
        }
    }
}

/// Ends what each Person the rows of `project` name had here from before,
/// where it has not ended yet: before a Task goes to where nothing says so.
pub async fn ends_all(project: &ModuleProject) -> Result<(), Error> {
    for person in project.read(names::named).await? {
        ends_of(project, person).await?;
    }
    Ok(())
}

/// Ends all of whoever calls that is from before they were removed, or a
/// member again, before their command `call` writes: what it does is new.
pub async fn before(call: &Call) -> Result<(), Error> {
    match call.participant() {
        Participant::Person(person) if call.command_id().is_ok() => {
            ends_of(call.project(), person).await
        }
        _ => Ok(()),
    }
}

/// [`first`] of `person`, in a write of its own where there is something to
/// end.
async fn ends_of(project: &ModuleProject, person: PersonId) -> Result<(), Error> {
    // Nearly every one was never removed: nothing is read for them.
    if begins_anew(project, person).is_none() {
        return Ok(());
    }
    let here = project.clone();
    let ended = project.read(move |sql| Ok(unended(sql, &here, person)?.is_none()));
    if ended.await? {
        return Ok(());
    }
    let here = project.clone();
    project.write(move |tx| first(tx, &here, person, &[])).await
}

/// Ends, once, all `person` has here where they were removed, or are a member
/// again, since that was done last, but in the Tasks that `arrived` just now;
/// and keeps how far each other Task's log goes.
pub fn first(
    tx: &mut Tx<'_>,
    project: &ModuleProject,
    person: PersonId,
    arrived: &[ThreadId],
) -> Result<(), Error> {
    let Some(anew) = unended(tx.sql(), project, person)? else {
        return Ok(());
    };
    let kept = end(tx, project, person, arrived)?;
    store::keep_before(tx.sql(), person, &kept)?;
    sent::end(tx.sql(), person)?;
    tx.sql().execute(
        "INSERT OR REPLACE INTO agents_gone (person, fact) VALUES (?1, ?2)",
        params![person, anew],
    )?;
    Ok(())
}

/// Whether all of `person`'s here is over: they left, or what they had from
/// before a removal has not ended yet, and nothing here is newer.
pub fn is_over(sql: &Connection, project: &ModuleProject, person: PersonId) -> Result<bool, Error> {
    Ok(left(project, person) || unended(sql, project, person)?.is_some())
}

/// Which change to `person` ([`begins_anew`]) has yet to end what they had
/// here from before it.
pub(super) fn unended(
    sql: &Connection,
    project: &ModuleProject,
    person: PersonId,
) -> Result<Option<EventId>, Error> {
    let Some(anew) = begins_anew(project, person) else {
        return Ok(None);
    };
    let ended = "SELECT fact FROM agents_gone WHERE person = ?1";
    let ended = sql.query_row(ended, params![person], |row| row.get(0));
    Ok((ended.optional()? != Some(anew)).then_some(anew))
}

/// Ends, in `project`, all that is `person`'s, but in the Tasks that `arrived`
/// just now. Their Arcs are held whole while they are gone, and go on with
/// what they have where they are a member again by now. The Tasks nothing
/// ended in: those that arrived, and their Arcs.
fn end(
    tx: &mut Tx<'_>,
    project: &ModuleProject,
    person: PersonId,
    arrived: &[ThreadId],
) -> Result<BTreeSet<ThreadId>, Error> {
    let gone = left(project, person);
    let (mut resting, mut said) = (BTreeSet::new(), BTreeSet::new());
    let mut kept: BTreeSet<_> = arrived.iter().copied().collect();
    for (arc, agent) in store::every_arc(tx.sql())? {
        if kept.contains(&arc) || acts_for(tx.sql(), arc)? != Some(person) {
            continue;
        }
        kept.insert(arc);
        if gone {
            rest(tx, arc, agent)?;
            resting.insert(arc);
        }
    }
    for (thread, source, subject, whose) in store::every_wait(tx.sql())? {
        if !kept.contains(&thread)
            && or_began(tx.sql(), thread, whose)? == Some(person)
            && let Some(agent) = store::agent_of(tx.sql(), thread)?
        {
            let on = (&*source, &*subject, None);
            waits::wait(tx, Participant::Agent(agent), thread, on, None)?;
            said.insert((thread, agent, Stopped::Work));
        }
    }
    for (thread, by, mut later) in store::every_resume(tx.sql())? {
        // In a held Arc whoever put it off: it would let the queue go.
        let rests = resting.contains(&thread);
        if !rests {
            let turn = later.resume.map(|turn| store::turn(tx.sql(), turn));
            let whose = match turn.transpose()?.flatten() {
                Some(turn) => whose_turn(tx.sql(), &turn)?,
                None => None,
            };
            if kept.contains(&thread) || (by != person && whose != Some(person)) {
                continue;
            }
        }
        if let Some(agent) = store::agent_of(tx.sql(), thread)? {
            // The Task wakes at its time still.
            later.resume = None;
            laters::keep(tx, Participant::Agent(agent), (thread, by), &later)?;
            if !rests {
                said.insert((thread, agent, Stopped::Work));
            }
        }
    }
    for (item, thread, whose) in held::every(tx.sql())? {
        if whose == person && !kept.contains(&thread) {
            held::stop(tx, item)?;
        }
    }
    // After the waits: one that ends would tell a wait of theirs, in a new turn.
    for turn in store::every_queued(tx.sql())? {
        let theirs = |who| who == person;
        if kept.contains(&turn.thread) || !is_of(tx.sql(), &turn, theirs)? {
            continue;
        }
        let stopped = Stopped::of(&turn, &writer::known(tx.sql(), &turn)?);
        said.insert((turn.thread, turn.agent, stopped));
        stop(tx, turn, theirs)?;
    }
    queued::stop(tx.sql(), person)?;
    for (thread, agent, stopped) in said {
        say_stopped(tx, project, thread, agent, stopped)?;
    }
    Ok(kept)
}
