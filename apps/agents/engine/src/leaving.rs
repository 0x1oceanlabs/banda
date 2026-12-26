//! What the Project itself asks of its Threads as it goes elsewhere: whether
//! its folder may move, and what of them its file takes from outside its
//! data and brings (ADR 0184): the journals of their sessions, of a Harness
//! that keeps those in its own home (#4467).

use crate::acp::Evidence;
use crate::model::{ItemId, ThreadId};
use crate::to_machine::handed;
use crate::to_project::named_by;
use crate::{starters, store};
use banda_harnesses::{Harness, Harnesses, journals_wait};
use banda_kernel::{Effect, Error, ModuleProject, Outcome, Refusal};
use rusqlite::Connection;
use serde::Deserialize;
use std::path::PathBuf;

/// The kernel's word that the Project's file is being made (`Module::run`).
pub const PACKS: &str = "project.packs";

/// What [`PACKS`] says.
#[derive(Deserialize)]
struct Packs {
    /// The folder that goes in the file as the Project's data does.
    into: PathBuf,
}

/// Refuses while a turn or a sub-agent works here.
pub async fn can_move(project: &ModuleProject) -> Result<(), Refusal> {
    if project.read(store::any_ongoing).await? {
        return Err(Refusal::conflict(
            "A Turn is running or queued in this Project. Stop it before moving the folder.",
        ));
    }
    if project.read(store::any_lane_at_work).await? {
        return Err(Refusal::conflict(
            "A sub-agent still works in this Project.",
        ));
    }
    Ok(())
}

/// Puts the journals of the sessions the Threads go on in, or fork from,
/// into the Project's file. Without them the file is made all the same, and
/// such a Thread's next turn says its session is lost.
pub async fn pack(harnesses: &Harnesses, project: &ModuleProject, effect: &Effect) -> Outcome {
    let into = match serde_json::from_value::<Packs>(effect.payload.clone()) {
        Ok(packs) => packs.into,
        Err(error) => return Outcome::Retry(error.to_string()),
    };
    let named = project.read(|sql| {
        let mut all = Vec::new();
        for (thread, _) in store::every_thread(sql)? {
            let its = named_by(sql, thread)?;
            all.extend((its.iter()).map(|e| (e.harness().to_owned(), e.session().to_owned())));
        }
        Ok(all)
    });
    let packed = match named.await {
        Ok(named) => harnesses.pack_journals(project.data(), named, &into).await,
        Err(error) => return Outcome::Retry(error.to_string()),
    };
    match packed {
        Ok(()) => Outcome::Done,
        Err(error) => Outcome::Retry(error.to_string()),
    }
}

/// Has `thread` ready to move: its journals are where they are found
/// ([`land`]), what a removed member had waiting has ended, as nothing
/// says where it goes that it is over (`starters/gone.rs`), and who wrote in
/// it before that was kept is known, as they go along.
pub async fn ready(
    harnesses: &Harnesses,
    project: &ModuleProject,
    thread: ThreadId,
) -> Result<(), Refusal> {
    starters::gone::ends_all(project).await?;
    land(harnesses, project, thread, None).await?;
    Ok(starters::wrote::logged::read(project).await?)
}

/// Takes the journals that wait in the Project's data for the sessions of
/// `thread` to the home of the account it is on: from then on each is found
/// where its Harness keeps it. All of them, and those of its side chats,
/// before it moves; before a `turn`, on an entry with its message, those
/// that turn may open, for what another Harness's home lacks is not in its
/// way.
///
/// - One that could not be written there waits still, and this refuses: a
///   Thread that went on without it would lose it.
/// - One whose session the home has gone on in by now, as its Project went
///   on there too, is not the Thread's: it names that session no more, and
///   is handed its history ([`unnamed`]). One yet to fork it still may.
/// - On a machine with no Codex at all it stays, and a Thread that moves
///   goes without it: one that works with another Harness is not held here.
pub async fn land(
    harnesses: &Harnesses,
    project: &ModuleProject,
    thread: ThreadId,
    turn: Option<(&Harness, ItemId)>,
) -> Result<(), Refusal> {
    if !journals_wait(project.data()) {
        return Ok(());
    }
    let sides = turn.is_none();
    let named = project.read(move |sql| {
        let mut threads = vec![thread];
        if sides {
            threads.extend(store::sides::beside(sql, thread)?);
        }
        let mut all = Vec::new();
        for thread in threads {
            let on = store::thread(sql, thread)?.map(|thread| thread.harness);
            let on = on.unwrap_or_default();
            let its = named_by(sql, thread)?;
            all.extend(its.into_iter().map(|e| (thread, on.clone(), e)));
        }
        Ok(all)
    });
    for (thread, on, evidence) in named.await? {
        // Its turns may run on another account than the one that began it.
        let its = harnesses.find(evidence.harness());
        let shares = |on: &Harness| its.as_ref().is_some_and(|its| on.shares_sessions(its));
        let entry = match turn {
            Some((on, _)) => Some(on.clone()).filter(shares),
            // Of an account that is gone, to where another finds it.
            None => (harnesses.find(&on).filter(shares))
                .or(its)
                .or_else(|| harnesses.keeps_journals()),
        };
        let Some(entry) = entry else {
            continue;
        };
        let taken = entry.take_waiting(project.data(), evidence.session(), evidence.forks());
        let goes_on = taken.await.map_err(|error| {
            Refusal::conflict(format!(
                "What {} keeps of this Task came with the Project's file, and could not \
                 be put in its home folder ({error}). Nothing is lost: try again once it can.",
                entry.name
            ))
        })?;
        if !goes_on {
            let message = turn.map(|(_, message)| message);
            let write =
                project.write(move |tx| unnamed(tx.sql(), thread, &evidence, &entry, message));
            write.await?;
        }
    }
    Ok(())
}

/// Has `thread` go on without the session of `evidence`. Where it is the
/// one it goes on in, its next turn on `entry` is handed its history, as a
/// Task's that came to a machine without its session; a side chat's is
/// handed its Task's, as any that has no session. The history is what came
/// before the `message` of that turn, where it runs already.
fn unnamed(
    sql: &Connection,
    thread: ThreadId,
    evidence: &Evidence,
    entry: &Harness,
    message: Option<ItemId>,
) -> Result<(), Error> {
    let its = |one: &Evidence| one.session() == evidence.session();
    let mut now = store::evidence::<Evidence>(sql, thread)?;
    let lost = now.take_if(|one| its(one)).is_some();
    let mut earlier = store::sessions::<Evidence>(sql, thread)?;
    earlier.retain(|_, one| !its(one));
    store::set_sessions(sql, thread, now.as_ref(), &earlier)?;
    if !lost {
        return Ok(());
    }
    let handed = if store::sides::of(sql, thread)?.is_some() {
        None
    } else {
        let items = match message {
            Some(message) => store::before_prompt(sql, thread, message)?,
            None => store::ended_items(sql, thread, None)?,
        };
        let between = (entry.id.clone(), entry.id.clone());
        Some(handed(thread, between, Some(&entry.name), &items))
    };
    store::set_arrival(sql, thread, handed.as_ref())
}
