//! The copies a move leaves on the other machine where its Task stays
//! here (#3938): which may stand there, taking them out before the Task is
//! carried anew, and as a job of its own ([`BACK`]) once its move ends. And
//! a move within this machine cut short between its two writes ([`begun`]).

use super::{
    Asked, Carried, Carrier, Carries, GIVEN_WITHIN, Stayed, There, Watch, Watching, arriving,
    over_for_good, over_key, says,
};
use crate::model::ThreadId;
use crate::sent::unsure;
use crate::store;
use crate::to_project::NOT_THERE;
use banda_kernel::{
    Effect, Error, ModuleProject, Outcome, Participant, ProjectId, Refusal, Settled, Tx,
};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use std::time::Duration;
use uuid::Uuid;

/// The effect that takes the copy of a Task that stayed here out where it
/// went, under its ask's key, as [`OVER`](super::OVER): before its guest leaves.
pub const BACK: &str = "task.move-back";

/// How long [`BACK`] waits for that machine: as long as it expects the
/// guest, and keeps how the copy came ([`came`](super::came)).
pub const BACK_WITHIN: Duration = Duration::from_secs(24 * 60 * 60);

/// What [`BACK`] carries: the Task that stayed here, and the move as it is
/// known where its copy may stand.
#[derive(Serialize, Deserialize)]
pub(super) struct Back {
    pub(super) thread: ThreadId,
    pub(super) there: There,
    pub(super) packed: Uuid,
}

/// The moves a copy of the ask `id`'s Task may stand on the other machine
/// as: each that began to land, but for those known not to be there.
pub(super) fn landings(sql: &Connection, id: Uuid) -> Result<Vec<Uuid>, Error> {
    let found = sql.query_row(
        "SELECT landings FROM agents_moves WHERE id = ?1",
        params![id.to_string()],
        |row| store::column(row, 0),
    );
    Ok(found.optional()?.unwrap_or_default())
}

/// The ask whose job takes `thread` to the Project `to` of this machine now.
fn within(sql: &Connection, thread: ThreadId, to: ProjectId) -> Result<Option<Asked>, Error> {
    let asked = arriving(sql, thread)?;
    Ok(asked.filter(|one| one.there.is_none() && one.project == to))
}

/// Keeps that the move asked for `thread` lands in the Project `to` of this
/// machine as `id` in the next write, which is another store's.
pub fn begins(sql: &Connection, thread: ThreadId, to: ProjectId, id: Uuid) -> Result<(), Error> {
    if let Some(asked) = within(sql, thread, to)? {
        let mark = "UPDATE agents_moves SET landings = json_array(?2) WHERE id = ?1";
        sql.execute(mark, params![asked.id.to_string(), id.to_string()])?;
    }
    Ok(())
}

/// Nothing of the move [`begins`] kept for `thread` stands in `to`: it did
/// not land, or was taken back out.
pub fn nothing_there(sql: &Connection, thread: ThreadId, to: ProjectId) -> Result<(), Error> {
    if let Some(asked) = within(sql, thread, to)? {
        let mark = "UPDATE agents_moves SET landings = '[]' WHERE id = ?1";
        sql.execute(mark, params![asked.id.to_string()])?;
    }
    Ok(())
}

/// A move within this machine whose job is at its step.
pub struct Begun {
    /// What [`begins`] kept it is known as there, where it may have landed:
    /// cut short by a restart before the Task left.
    pub id: Option<Uuid>,
    /// Who asked for it, whose the move is.
    pub by: Option<Participant>,
}

/// The move of `thread` to `to` whose job is at its step.
pub fn begun(sql: &Connection, thread: ThreadId, to: ProjectId) -> Result<Option<Begun>, Error> {
    let Some(asked) = within(sql, thread, to)? else {
        return Ok(None);
    };
    let landed = landings(sql, asked.id)?;
    let id = landed.first().copied();
    Ok(Some(Begun { id, by: asked.by }))
}

/// Has each copy of `thread` that may stand on the machine `there`, by the
/// ask `ask`, taken out of it. Whether there may be one.
pub(super) fn asks_back(
    tx: &mut Tx<'_>,
    (ask, thread): (Uuid, ThreadId),
    there: &There,
) -> Result<bool, Error> {
    let landed = landings(tx.sql(), ask)?;
    for &packed in &landed {
        let there = there.clone();
        let back = Back {
            thread,
            there,
            packed,
        };
        tx.enqueue(BACK, &over_key(ask), &back)?;
    }
    Ok(!landed.is_empty())
}

/// `thread` goes from this Project, and its ask with it, though its move
/// had begun to land: what came of that is taken out where it went.
pub(crate) fn gone(tx: &mut Tx<'_>, thread: ThreadId) -> Result<(), Error> {
    let found = arriving(tx.sql(), thread)?;
    gone_as(tx, thread, found)
}

/// As [`gone`], with its ask `found` already.
pub(super) fn gone_as(
    tx: &mut Tx<'_>,
    thread: ThreadId,
    found: Option<Asked>,
) -> Result<(), Error> {
    match found {
        Some(Asked {
            id,
            there: Some(there),
            ..
        }) => asks_back(tx, (id, thread), &there).map(drop),
        _ => Ok(()),
    }
}

/// How long a job waits for the other machine to take out what came of a
/// landing a restart cut short, as a carry does for it to answer; and
/// between two tries.
const CLEARED_WITHIN: Duration = Duration::from_secs(10 * 60);
const CLEARED_AGAIN: Duration = Duration::from_secs(5);

impl Watching<'_> {
    /// Takes what came of `landed`, landings a restart cut short, out of
    /// the machine `there`, as their Task is here still: carried anew, it
    /// would stand in its way. One that went on there stays, and is said;
    /// one not taken out in time is asked back once the job ends.
    pub(super) async fn clears(
        &self,
        carrier: &dyn Carrier,
        there: &There,
        landed: Vec<Uuid>,
    ) -> Result<(), Stayed> {
        let until = tokio::time::Instant::now() + CLEARED_WITHIN;
        let mut why = Vec::new();
        for packed in landed {
            loop {
                let refusal = match carrier.give_back(there, packed).await {
                    Ok(()) => break self.not_there(packed).await,
                    Err(refusal) => refusal,
                };
                if stands(&refusal) {
                    self.not_there(packed).await;
                    why.push(copy_stays(&there.machine));
                    break;
                }
                if tokio::time::Instant::now() >= until {
                    why.push(refusal.message);
                    break;
                }
                tokio::time::sleep(CLEARED_AGAIN).await;
                self.goes_on().await?;
            }
        }
        why.dedup();
        match why.is_empty() {
            true => Ok(()),
            false => Err(Stayed::Cannot(why.join(" "))),
        }
    }

    /// Ends `moved`, a move within this machine cut short, that its asker may
    /// not go on with, as `why` says: as the owner's, who only ends one that
    /// landed ([`begun`]). Where that is refused too, a copy may stand there,
    /// as the Task's line says ([`stayed`](super::stayed)); the log has the
    /// ask it was, and neither refusal's words.
    pub(super) async fn ends(
        &self,
        carrier: &dyn Carrier,
        mut moved: Carried,
        landed: Vec<Uuid>,
        why: String,
    ) -> Result<(), Stayed> {
        moved.by = None;
        match carrier.carry(&moved, self).await {
            Err(Stayed::Cannot(last)) if last == NOT_THERE => {
                for packed in landed {
                    self.not_there(packed).await;
                }
                Err(Stayed::Cannot(why))
            }
            Err(Stayed::Cannot(_)) => {
                tracing::warn!(ask = %self.ask, "a move that landed is not ended");
                Err(Stayed::Cannot(why))
            }
            ended => ended,
        }
    }
}

/// Takes out the copy of a Task that stayed here, as `effect` has it: not
/// once the Task went to that very Project, by a later move or by this one,
/// whose end was not heard here: there it is the Task.
pub async fn run_back(carries: &Carries, project: ModuleProject, effect: &Effect) -> Outcome {
    let Ok(back) = serde_json::from_value::<Back>(effect.payload.clone()) else {
        return Outcome::Fail("The move could not be read.".to_owned());
    };
    let (thread, to) = (back.thread, back.there.project);
    match project.read(store::left).await {
        Ok(left) if (left.iter()).any(|went| went.thread == thread && went.to == to) => {
            return Outcome::Done;
        }
        Ok(_) => {}
        Err(error) => return Outcome::Retry(error.to_string()),
    }
    let given = match carries.carrier(GIVEN_WITHIN).await {
        Ok(carrier) => carrier.give_back(&back.there, back.packed).await,
        Err(refusal) => Err(refusal),
    };
    match given {
        Ok(()) => Outcome::Done,
        Err(refusal) if stands(&refusal) => {
            Outcome::done_writing(move |tx| stays_there(tx, &back, &refusal.message))
        }
        Err(refusal) => Outcome::Retry(refusal.message),
    }
}

/// Says in the Task of `back` that its copy may stay where it went, for
/// the log with `why`.
fn stays_there(tx: &mut Tx<'_>, back: &Back, why: &str) -> Result<(), Error> {
    let (thread, machine) = (back.thread, &back.there.machine);
    // Gone to another Project since, the Task takes no line here.
    tracing::warn!(%thread, machine, why, "a Task that stayed here may have a copy left there");
    says(tx, thread, copy_stays(machine))
}

fn copy_stays(machine: &str) -> String {
    format!(
        "Banda could not take this Task's copy out of {machine}: if it is there, delete the one \
         you do not need."
    )
}

/// Whether a copy asked back stays for good, as `refusal` says. Asked again
/// where it may have run: gone already, it is as given.
fn stands(refusal: &Refusal) -> bool {
    over_for_good(refusal) && !unsure(refusal)
}

/// Ends a job [`BACK`] the outbox gave up on: that machine did not answer
/// for as long as it lets the guest in. One of a Project opened elsewhere
/// than where it was queued says nothing, as in [`settle`](super::settle).
pub fn settle_back(tx: &mut Tx<'_>, effect: &Effect, settled: &Settled) -> Result<(), Error> {
    match (serde_json::from_value(effect.payload.clone()), settled) {
        (Ok(back), Settled::Failed(why)) => stays_there(tx, &back, why),
        _ => Ok(()),
    }
}
