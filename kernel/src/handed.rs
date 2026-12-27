//! A Project handed to another machine (ADR 0184, decision 7; ADR 0085,
//! decision 11). The Project's own log says it, as the kernel's events:
//!
//! - `project.handed_off {to, name, epoch}`: the last event a move writes
//!   here before the file is made, not while an effect runs. From then on
//!   the Project's store refuses every module's write, and says where it
//!   went, and its outbox takes no effect to run.
//! - `project.taken_back {epoch}`: the Project is here again at the next
//!   epoch ([`back`]): its move did not happen, as the target itself
//!   said, or the Person restored a backup of it made while it was fenced,
//!   or keeps it here, as where the target never answers
//!   ([`Kernel::keep_here`], #3578).
//!   A copy of that move is the older wherever the two meet.
//! - `project.arrived {epoch}`: written into the landed log before the
//!   Project opens, on the target of a move's file or wherever a Person
//!   restores their backup, which lifts the fence the file brought.
//! - `project.doubled {to, name, epoch}`: a file of it from the machine
//!   `to` met the Project here, the two changed apart since a move
//!   ([`meets`]): fenced here till the Person keeps this copy by
//!   `projects.keep_here`, or removes it to keep the other.
//!
//! The last of the four says whether the store is fenced, as it opens and
//! as each is written; the epoch is the highest any of them says, one more
//! with each move.

use crate::error::Error;
use crate::project::{DATABASE, Manifest, Project};
use crate::projects::Own;
use crate::store::KERNEL;
use crate::{Kernel, Participant, ProjectId, Refusal};
use rusqlite::{Connection, OpenFlags, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use ts_rs::TS;

const HANDED_OFF: &str = "project.handed_off";
const TAKEN_BACK: &str = "project.taken_back";
const ARRIVED: &str = "project.arrived";
const DOUBLED: &str = "project.doubled";
const KINDS: [&str; 5] = [KERNEL, HANDED_OFF, TAKEN_BACK, ARRIVED, DOUBLED];
const MOVED_HERE: &str = "SELECT EXISTS (SELECT 1 FROM kernel_events WHERE module = ?1 AND kind = ?2 AND json_extract(payload, '$.epoch') = ?3 AND json_extract(payload, '$.to') = ?4)";
const LAST: &str = "SELECT id, kind, payload FROM kernel_events WHERE module = ?1 AND kind IN (?2, ?3, ?4, ?5) ORDER BY seq DESC LIMIT 1";

crate::facts! {
    /// What the hand-over writes in a Project's log, as the `kernel`
    /// module: see the module's doc. The log carries them to another
    /// machine in a move's file. A `Doubled` read back says so by its
    /// kind alone ([`fence_of`] sets [`Handed`]'s `doubled` from it).
    pub(crate) enum HandedFact in "./", version 1 {
        #[serde(rename = "project.handed_off")]
        HandedOff(Handed),
        #[serde(rename = "project.taken_back")]
        TakenBack(Epoch),
        #[serde(rename = "project.arrived")]
        Arrived(Epoch),
        #[serde(rename = "project.doubled")]
        Doubled(Handed),
    }
}

/// Where a Project was handed: what `project.handed_off` says.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct Handed {
    /// The public host key of the machine it went to, or whose file of it
    /// met it here where it was doubled.
    pub to: String,
    /// That machine's name, as this one knows it: what a refused write
    /// says.
    pub name: String,
    /// Its epoch: one more than the last.
    #[ts(type = "number")]
    pub epoch: u64,
    /// Whether it was doubled here rather than handed on: its event's kind.
    #[serde(skip)]
    pub(crate) doubled: bool,
}

/// What `project.taken_back` says of a Project fenced by `handed`, back
/// here: the next epoch, which no copy of the move it left has.
fn back(handed: &Handed) -> Epoch {
    Epoch {
        epoch: handed.epoch + 1,
    }
}

/// What `project.taken_back` and `project.arrived` say.
#[derive(Serialize, Deserialize, TS)]
#[ts(rename = "HandedEpoch")]
pub(crate) struct Epoch {
    #[ts(type = "number")]
    epoch: u64,
}

/// Why a move's file is not made, or not landed: its log handed the
/// Project nowhere.
pub(crate) const NOT_HANDED: &str =
    "This Project was not handed on: a move's file holds one that was.";

/// The machine `handed` names, as its Person reads it.
fn there(handed: &Handed) -> &str {
    Some(&*handed.name)
        .filter(|name| !name.is_empty())
        .unwrap_or("another machine")
}

/// The refusal of a write to a Project handed to `handed`'s machine, or
/// doubled here with a copy there.
pub(crate) fn fenced(handed: &Handed) -> Refusal {
    if handed.doubled {
        let there = there(handed);
        let said = format!("This Project changed here and on {there} since a move: keep one copy.");
        return Refusal::conflict(said);
    }
    Refusal::conflict(format!(
        "This Project moved to {}: it is read here, not changed.",
        handed.name
    ))
}

/// Where the Project of `sql`'s log was handed, if the last of its handing
/// events says it went; none where it is here.
pub(crate) fn fence_of(sql: &Connection) -> Result<Option<Handed>, Error> {
    Ok(last_fence(sql)?.and_then(|(handed, _, up)| up.then_some(handed)))
}

/// The fence put up last in `sql`'s log, when, and whether it is up still;
/// none where none was, or where the Project arrived here since.
fn last_fence(sql: &Connection) -> Result<Option<(Handed, i64, bool)>, Error> {
    let up = match last(sql)? {
        Some((_, kind, _)) if kind != ARRIVED => kind != TAKEN_BACK,
        _ => return Ok(None),
    };
    let put_up = "SELECT kind, payload, at FROM kernel_events WHERE module = ?1 AND kind IN (?2, ?3) ORDER BY seq DESC LIMIT 1";
    let row = |row: &rusqlite::Row| Ok((row.get(0)?, row.get(1)?, row.get(2)?));
    let fence = sql.query_row(put_up, [KERNEL, HANDED_OFF, DOUBLED], row);
    let Some((kind, said, at)): Option<(String, String, i64)> = fence.optional()? else {
        return Ok(None);
    };
    let mut handed: Handed = serde_json::from_str(&said)?;
    handed.doubled = kind == DOUBLED;
    Ok(Some((handed, at, up)))
}

/// The last handing event of `sql`'s log: its id, kind and payload.
pub(crate) fn last(sql: &Connection) -> Result<Option<(String, String, String)>, Error> {
    let row = |row: &rusqlite::Row| Ok((row.get(0)?, row.get(1)?, row.get(2)?));
    Ok(sql.query_row(LAST, KINDS, row).optional()?)
}

/// Whether a file of the Project whose log here is `sql`, at `epoch`,
/// takes its place as it lands, by the epochs: it was handed on from here
/// by a move the file comes after, as `pack` asks of a move's file. As it
/// lands, [`meets`] decides by the two logs, and refuses a file of a copy
/// that changed apart, with no write to one fenced here.
pub(crate) fn taken_by(sql: &Connection, epoch: u64) -> Result<bool, Error> {
    let fence = fence_of(sql)?;
    Ok(fence.is_some_and(|fence| !fence.doubled && epoch >= fence.epoch))
}

/// Whether the landed file whose log is `file` replaces the copy here whose
/// log is `at`, by their lineage, not their epochs alone (#3064): refused
/// as the older where its last handing event as it came, `was`, is here or
/// none; it replaces a copy handed on by a move its log holds, which it
/// went past as it landed; else the two changed apart.
pub(crate) fn meets(at: &Connection, file: &Connection, was: Option<&str>) -> Result<bool, Error> {
    if was.map_or(Ok(true), |id| holds(at, id))? {
        return Err(Refusal::conflict("This Project is on this machine already.").into());
    }
    went_past(at, file)
}

/// Whether the copy whose log is `file` went on from where the one whose
/// log is `at` was handed on, by a move its log holds: `at` is the older.
fn went_past(at: &Connection, file: &Connection) -> Result<bool, Error> {
    match last(at)? {
        Some((id, kind, _)) if kind == HANDED_OFF => {
            Ok(holds(file, &id)? && last(file)?.is_some_and(|(past, ..)| past != id))
        }
        _ => Ok(false),
    }
}

fn holds(sql: &Connection, id: &str) -> Result<bool, Error> {
    let held = "SELECT EXISTS (SELECT 1 FROM kernel_events WHERE id = ?1)";
    Ok(sql.query_row(held, [id], |row| row.get(0))?)
}

/// The log of the Project whose data is `data`, to read it alone.
pub(crate) fn log_of(data: &Path) -> Result<Connection, Error> {
    let flags = OpenFlags::SQLITE_OPEN_READ_ONLY;
    Ok(Connection::open_with_flags(data.join(DATABASE), flags)?)
}

/// The data, of all `found` in `projects/`, of an older copy whose Project
/// landed again here as the engine ended: a file takes a copy's place
/// before that one goes (`Kernel::land`), so both have its ID, and their
/// logs say which is the older. One whose store is gone already was going.
pub(crate) fn replaced(found: &[PathBuf]) -> Vec<(ProjectId, PathBuf)> {
    let placed: Vec<(ProjectId, &PathBuf)> = (found.iter())
        .filter(|data| data.extension().is_none())
        .filter_map(|data| Some((Manifest::read(data).ok()?.id, data)))
        .collect();
    let older = |at: &Path, than: &Path| -> Result<bool, Error> {
        let than = log_of(than)?;
        Ok(!at.join(DATABASE).exists() || went_past(&log_of(at)?, &than)?)
    };
    let goes = |(id, at): &&(ProjectId, &PathBuf)| {
        let mut others = (placed.iter()).filter(|(of, than)| of == id && than != at);
        others.any(|(_, than)| older(at, than).unwrap_or(false))
    };
    (placed.iter().filter(goes))
        .map(|(id, at)| (*id, (*at).clone()))
        .collect()
}

/// The Project's epoch, as its log says: how many times it was handed on.
pub(crate) fn epoch_of(sql: &Connection) -> Result<u64, Error> {
    let epoch: Option<i64> = sql.query_row(
        "SELECT MAX(json_extract(payload, '$.epoch')) FROM kernel_events WHERE module = ?1 AND kind IN (?2, ?3, ?4, ?5)",
        KINDS,
        |row| row.get(0),
    )?;
    Ok(epoch.unwrap_or(0).try_into().unwrap_or(0))
}

/// `projects.landed`'s ask.
#[derive(Deserialize, TS, schemars::JsonSchema)]
pub(crate) struct LandedAsk {
    project: ProjectId,
    /// The epoch of the move it was handed on by.
    #[ts(type = "number")]
    epoch: u64,
}

/// `projects.keep_here`'s ask.
#[derive(Deserialize, TS, schemars::JsonSchema)]
pub(crate) struct KeepHere {
    project: ProjectId,
    /// The epoch a check answered, which lifting the fence takes: no
    /// later move's is lifted by an ask sent again.
    #[serde(default)]
    #[ts(optional, type = "number")]
    epoch: Option<u64>,
    /// Only says what it would do now, and lifts nothing.
    #[serde(default)]
    #[ts(optional)]
    check: Option<bool>,
}

/// What `projects.keep_here` says of the fence it lifts.
#[derive(Serialize, TS, schemars::JsonSchema)]
pub(crate) struct KeptHere {
    /// The public host key of the machine the Project was moved to, or
    /// whose own of it met this one, the two changed apart.
    to: String,
    /// That machine's name, as this one knows it; empty where it does not.
    name: String,
    /// The epoch of that move.
    #[ts(type = "number")]
    epoch: u64,
    /// When it was fenced here, in ms since the epoch.
    #[ts(type = "number")]
    at: i64,
    /// What follows of keeping it here, for the Person to read first.
    follows: String,
}

impl Kernel {
    /// `projects.keep_here`: a Person lifts the fence of a Project here,
    /// and asks the other machine nothing: `projects.move_to` does that.
    /// Asked again once it lifted it, it answers the same.
    pub(crate) async fn keep_here(
        &self,
        ask: Own<'_>,
        keep: KeepHere,
    ) -> Result<KeptHere, Refusal> {
        crate::access::within(ask.only, Some(keep.project))?;
        self.persons(
            &ask,
            "who is an admin of this machine keeps a Project here that moved",
        )?;
        let project = self.project(keep.project).await?;
        let fence = project.store().read(last_fence).await?;
        let (handed, at, up) = fence
            .filter(|(handed, _, up)| *up || keep.epoch == Some(handed.epoch))
            .ok_or_else(|| Refusal::conflict("This Project is on this machine already."))?;
        if up && keep.check != Some(true) {
            let epoch = keep.epoch.ok_or_else(|| {
                Refusal::invalid(
                    "Say the epoch of the move, as projects.keep_here's check answers it.",
                )
            })?;
            // A move under way lifts its own fence, or leaves it up.
            let Ok(_handing) = project.handing.try_lock() else {
                return Err(Refusal::new(
                    crate::Code::Busy,
                    "This Project is moving from this machine now: ask again once that ended.",
                ));
            };
            self.take_back(keep.project, epoch, ask.participant).await?;
        }
        let there = there(&handed);
        let apart = match handed.doubled {
            true => format!("The one on {there} goes on there apart"),
            false => format!("If it arrived on {there}, it goes on there apart"),
        };
        Ok(KeptHere {
            follows: format!(
                "{apart}: the two are never joined, and the next time they meet you keep one."
            ),
            to: handed.to,
            name: handed.name,
            epoch: handed.epoch,
            at,
        })
    }

    /// `projects.landed`: whether the Project's log here holds its move
    /// of `epoch` to this machine, as the move's file brought it. A
    /// landing under way is waited for; a Project here that did not open
    /// is no answer, as it may have landed. Where it says no, what of the
    /// move waits here goes, so it never lands after.
    pub(crate) async fn landed(&self, ask: Own<'_>, landed: LandedAsk) -> Result<bool, Refusal> {
        crate::access::within(ask.only, Some(landed.project))?;
        let _arriving = self.arriving.lock().await;
        drop(self.adding.lock().await);
        // What waits of the move goes only as its own guest hears no.
        let unwaited = || async {
            if ask.guest.is_some() {
                self.unwaited(landed.project).await;
            }
        };
        if !self.projects.read().await.contains_key(&landed.project) {
            unwaited().await;
            return Ok(false);
        }
        let (epoch, to) = (landed.epoch as i64, self.sealer()?.host_key());
        let moved = (KERNEL, HANDED_OFF, epoch, to);
        let held = move |sql: &Connection| Ok(sql.query_row(MOVED_HERE, moved, |row| row.get(0))?);
        let here = self.project(landed.project).await?;
        let here: bool = here.store().read(held).await?;
        if !here {
            unwaited().await;
        }
        Ok(here)
    }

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
                let mut handed = Handed::default();
                (handed.to, handed.name, handed.epoch) = (to, name, epoch_of(&tx.kernel())? + 1);
                tx.say(&HandedFact::HandedOff(handed.clone()), None, by)?;
                Ok(Some(handed))
            })
            .await?;
        Ok(handed.map_or(0, |handed| handed.epoch))
    }

    /// Takes the Project `id` back from the move of `epoch`, as its target
    /// said it dropped what it was sent, or its Person keeps it here
    /// ([`Kernel::keep_here`]): its store takes writes again. A landing
    /// under way ends first: it replaces a Project it found handed on.
    /// Refused where the Project is not fenced by that move.
    pub async fn take_back(
        &self,
        id: ProjectId,
        epoch: u64,
        by: Participant,
    ) -> Result<(), Refusal> {
        let _adding = self.adding.lock().await;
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
                tx.say(&HandedFact::TakenBack(back(&handed)), None, by)?;
                Ok(None)
            })
            .await?;
        Ok(())
    }
}

/// Fences `project` here, as a file of it from the machine `from`, named
/// `name`, at the epoch `at`, met it changed apart since a move: at the
/// greater of their epochs. Answers what the file is refused with, which
/// names that machine. A fence up already stays, as it says where it is.
pub(crate) async fn doubled(
    project: &Project,
    (from, name, at): (String, Option<String>, u64),
    by: Participant,
) -> Result<Refusal, Error> {
    let mut met = Handed::default();
    (met.to, met.name, met.doubled) = (from, name.unwrap_or_default(), true);
    let refused = fenced(&met);
    let doubled = move |tx: &mut crate::store::Tx<'_>| {
        if let Some(fence) = fence_of(&tx.kernel())? {
            return Ok(Some(fence));
        }
        met.epoch = epoch_of(&tx.kernel())?.max(at);
        tx.say(&HandedFact::Doubled(met.clone()), None, by)?;
        Ok(Some(met))
    };
    project.store().hand(doubled).await?;
    Ok(refused)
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
    source: crate::events::Source,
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
    let fact = match moved {
        true => HandedFact::Arrived(Epoch {
            epoch: handed.epoch,
        }),
        false => HandedFact::TakenBack(back(&handed)),
    };
    crate::store::said::said(sql, &fact, KERNEL, None, by, crate::now_ms(), source)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The hand-over writes its facts as the log held them before they
    /// were declared: a move's file carries them to another machine.
    #[test]
    fn the_hand_over_writes_its_facts_as_the_log_held_them() {
        let handed = Handed {
            to: "key".to_owned(),
            name: "devbox".to_owned(),
            epoch: 3,
            doubled: true,
        };
        let said = |fact: HandedFact| crate::Declared::declared(&fact).unwrap();
        let whole = serde_json::json!({ "to": "key", "name": "devbox", "epoch": 3 });
        let next = serde_json::json!({ "epoch": 4 });
        let off = said(HandedFact::HandedOff(handed.clone()));
        assert_eq!(off, (HANDED_OFF.to_owned(), 1, whole.clone()));
        let doubled = said(HandedFact::Doubled(handed.clone()));
        assert_eq!(doubled, (DOUBLED.to_owned(), 1, whole));
        let back = said(HandedFact::TakenBack(back(&handed)));
        assert_eq!(back, (TAKEN_BACK.to_owned(), 1, next.clone()));
        let arrived = said(HandedFact::Arrived(Epoch { epoch: 4 }));
        assert_eq!(arrived, (ARRIVED.to_owned(), 1, next));
    }
}
