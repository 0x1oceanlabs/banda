//! A Project handed to another machine (ADR 0184, decision 7; ADR 0085,
//! decision 11). The Project's own log says it, as the kernel's events:
//!
//! - `project.handed_off {to, name, epoch}`: the last event a move writes
//!   here before the file is made, not while an effect runs. From then on
//!   the Project's store refuses every module's write, and says where it
//!   went, and its outbox takes no effect to run.
//! - `project.taken_back {epoch}`: the Project is here again at the next
//!   epoch ([`back`]): its move did not happen, as the target itself
//!   said, or the Person restored a backup of it made while it was fenced.
//!   A copy of that move is the older wherever the two meet.
//! - `project.arrived {epoch}`: written into the landed log before the
//!   Project opens, on the target of a move's file or wherever a Person
//!   restores their backup, which lifts the fence the file brought.
//!
//! The last of the three says whether the store is fenced, as it opens and
//! as each is written; the epoch is the highest any of them says, one more
//! with each move.

use crate::error::Error;
use crate::events::Event;
use crate::store::KERNEL;
use crate::{EventId, Kernel, Participant, ProjectId, Refusal};
use rusqlite::{Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

const HANDED_OFF: &str = "project.handed_off";
const TAKEN_BACK: &str = "project.taken_back";
const ARRIVED: &str = "project.arrived";

/// Where a Project was handed: what `project.handed_off` says.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Handed {
    /// The public host key of the machine it went to.
    pub to: String,
    /// That machine's name, as this one knows it: what a refused write
    /// says.
    pub name: String,
    /// Its epoch: one more than the last.
    pub epoch: u64,
}

/// What `project.taken_back` says of a Project fenced by `handed`, back
/// here: the next epoch, which no copy of the move it left has.
fn back(handed: &Handed) -> Epoch {
    Epoch {
        epoch: handed.epoch + 1,
    }
}

/// What `project.taken_back` and `project.arrived` say.
#[derive(Serialize, Deserialize)]
struct Epoch {
    epoch: u64,
}

/// Why a move's file is not made, or not landed: its log handed the
/// Project nowhere.
pub(crate) const NOT_HANDED: &str =
    "This Project was not handed on: a move's file holds one that was.";

/// The refusal of a write to a Project handed to `handed`'s machine.
pub(crate) fn fenced(handed: &Handed) -> Refusal {
    Refusal::conflict(format!(
        "This Project moved to {}: it is read here, not changed.",
        handed.name
    ))
}

/// Where the Project of `sql`'s log was handed, if the last of its handing
/// events says it went; none where it is here.
pub(crate) fn fence_of(sql: &Connection) -> Result<Option<Handed>, Error> {
    let last: Option<(String, String)> = sql
        .query_row(
            "SELECT kind, payload FROM kernel_events
             WHERE module = ?1 AND kind IN (?2, ?3, ?4) ORDER BY seq DESC LIMIT 1",
            (KERNEL, HANDED_OFF, TAKEN_BACK, ARRIVED),
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?;
    match last {
        Some((kind, payload)) if kind == HANDED_OFF => Ok(Some(serde_json::from_str(&payload)?)),
        _ => Ok(None),
    }
}

/// The Project's epoch, as its log says: how many times it was handed on.
pub(crate) fn epoch_of(sql: &Connection) -> Result<u64, Error> {
    let epoch: Option<i64> = sql.query_row(
        "SELECT MAX(json_extract(payload, '$.epoch')) FROM kernel_events
         WHERE module = ?1 AND kind IN (?2, ?3, ?4)",
        (KERNEL, HANDED_OFF, TAKEN_BACK, ARRIVED),
        |row| row.get(0),
    )?;
    Ok(epoch.unwrap_or(0).try_into().unwrap_or(0))
}

impl Kernel {
    /// Hands the Project `id` to the machine `to`, named `name`, by its
    /// Person `by`: writes `project.handed_off` with the next epoch as the
    /// last event of its log, and fences its store in the same write.
    /// Answers the epoch.
    pub async fn hand_off(
        &self,
        id: ProjectId,
        to: String,
        name: String,
        by: Participant,
    ) -> Result<u64, Refusal> {
        if to == self.sealer()?.host_key() {
            return Err(Refusal::invalid("A Project is handed to another machine."));
        }
        let project = self.project(id).await?;
        let handed = (project.store())
            .hand(move |tx| {
                if let Some(handed) = fence_of(&tx.kernel())? {
                    return Err(fenced(&handed).into());
                }
                // None of its effects runs on from here: what waits goes
                // with the file.
                let running = "SELECT EXISTS (SELECT 1 FROM kernel_outbox WHERE state = 'running')";
                if tx.kernel().query_row(running, [], |row| row.get(0))? {
                    return Err(Refusal::conflict(
                        "An effect of this Project runs now: hand it on once it ended.",
                    )
                    .into());
                }
                let epoch = epoch_of(&tx.kernel())? + 1;
                let handed = Handed { to, name, epoch };
                tx.emit(HANDED_OFF, 1, None, by, &handed)?;
                Ok(Some(handed))
            })
            .await?;
        Ok(handed.map_or(0, |handed| handed.epoch))
    }

    /// Takes the Project `id` back from the move of `epoch`, as its target
    /// said it dropped what it was sent: its store takes writes again.
    /// Refused where the Project is not fenced by that move.
    pub async fn take_back(
        &self,
        id: ProjectId,
        epoch: u64,
        by: Participant,
    ) -> Result<(), Refusal> {
        let project = self.project(id).await?;
        (project.store())
            .hand(move |tx| {
                let handed = match fence_of(&tx.kernel())? {
                    Some(handed) if handed.epoch == epoch => handed,
                    _ => {
                        return Err(Refusal::conflict(format!(
                            "This Project was not handed on by move {epoch}."
                        ))
                        .into());
                    }
                };
                tx.emit(TAKEN_BACK, 1, None, by, &back(&handed))?;
                Ok(None)
            })
            .await?;
        Ok(())
    }
}

/// Lands the log `sql` of a Project's file opened on the machine `here`,
/// before the Project opens: a move's file (`moved`) lands only where its
/// log handed it, and says it arrived; a Person's backup lands anywhere,
/// and where its log is fenced, takes the Project back at the next epoch,
/// as [`Kernel::take_back`] does. Either lifts the fence, as `by` lands it.
pub(crate) fn landed(
    sql: &Connection,
    here: &str,
    moved: bool,
    by: Participant,
    name: &str,
) -> Result<(), Refusal> {
    let handed = match (fence_of(sql)?, moved) {
        (None, false) => return Ok(()),
        (None, true) => return Err(Refusal::invalid(NOT_HANDED)),
        (Some(handed), true) if handed.to != here => {
            return Err(Refusal::forbidden(format!(
                "This file moves the Project {name} to {}, not to this machine.",
                handed.name
            )));
        }
        (Some(handed), _) => handed,
    };
    let (kind, epoch) = match moved {
        true => (
            ARRIVED,
            Epoch {
                epoch: handed.epoch,
            },
        ),
        false => (TAKEN_BACK, back(&handed)),
    };
    let mut event = Event {
        seq: 0,
        id: EventId::new(),
        module: KERNEL.to_owned(),
        kind: kind.to_owned(),
        version: 1,
        subject: None,
        author: by,
        at: crate::now_ms(),
        payload: serde_json::to_value(epoch).map_err(Error::from)?,
    };
    crate::events::append(sql, &mut event).map_err(Error::from)?;
    Ok(())
}
