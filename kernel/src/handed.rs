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

use crate::backup::not_one;
use crate::error::Error;
use crate::moves::MovedBy;
use crate::project::{DATABASE, Manifest, Project};
use crate::projects::Own;
use crate::store::KERNEL;
use crate::{Kernel, Participant, ProjectId, Refusal};
use rusqlite::{Connection, OpenFlags, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use ts_rs::TS;

/// The last epoch a log may say, the highest whole number a window holds
/// surely. A move takes none so high that taking it back has none left.
const LAST_EPOCH: u64 = (1 << 53) - 1;
const HANDED_OFF: &str = "project.handed_off";
const TAKEN_BACK: &str = "project.taken_back";
const ARRIVED: &str = "project.arrived";
const DOUBLED: &str = "project.doubled";
const KINDS: [&str; 5] = [KERNEL, HANDED_OFF, TAKEN_BACK, ARRIVED, DOUBLED];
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
    /// The epoch its event wrote, sound or not ([`sound`]): an older Banda is
    /// asked by it whether the move landed, and compares it with the log's.
    #[serde(skip)]
    pub(crate) wrote: u64,
    /// Its event, by which a move is told from every other: two moves of
    /// logs that went apart may have the same number.
    #[serde(skip)]
    pub(crate) event: String,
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
    let put_up = "SELECT id, kind, payload, at, seq FROM kernel_events WHERE module = ?1 AND kind IN (?2, ?3) ORDER BY seq DESC LIMIT 1";
    let row = |row: &rusqlite::Row| {
        let event: [String; 3] = [row.get(0)?, row.get(1)?, row.get(2)?];
        Ok((event, row.get(3)?, row.get(4)?))
    };
    let fence = sql.query_row(put_up, [KERNEL, HANDED_OFF, DOUBLED], row);
    let Some(([event, kind, said], at, seq)) = fence.optional()? else {
        return Ok(None);
    };
    let mut handed: Handed = serde_json::from_str(&said)?;
    (handed.doubled, handed.event) = (kind == DOUBLED, event);
    (handed.wrote, handed.epoch) = (handed.epoch, sound(sql, handed.epoch, seq)?);
    Ok(Some((handed, at, up)))
}

/// The epoch of the fence `seq` of `sql`'s log, which says `epoch`: that, or
/// where it is none, the one it has by the log as it was then. So it is the
/// same once the fence was lifted, and in the log of the machine it went to.
fn sound(sql: &Connection, epoch: u64, seq: i64) -> Result<u64, Error> {
    match epoch < LAST_EPOCH {
        true => Ok(epoch),
        false => Ok(epoch_at(sql, seq)?.min(LAST_EPOCH - 1)),
    }
}

/// Whether `sql`'s log has the move to the machine `to` that its source wrote
/// at `epoch` ([`Handed::wrote`]), and as its `event`, which one of an older
/// Banda does not say. A log holds moves to other machines too.
fn moved_here(sql: &Connection, epoch: u64, event: Option<&str>, to: &str) -> Result<bool, Error> {
    let moves = "SELECT payload FROM kernel_events WHERE module = ?1 AND kind = ?2 AND id = COALESCE(?3, id)";
    let mut moves = sql.prepare(moves)?;
    let moves = moves.query_map((KERNEL, HANDED_OFF, event), |row| row.get::<_, String>(0))?;
    for said in moves {
        let handed = serde_json::from_str::<Handed>(&said?);
        if handed.is_ok_and(|handed| handed.epoch == epoch && handed.to == to) {
            return Ok(true);
        }
    }
    Ok(false)
}

/// The last handing event of `sql`'s log: its id, kind and payload.
pub(crate) fn last(sql: &Connection) -> Result<Option<(String, String, String)>, Error> {
    let row = |row: &rusqlite::Row| Ok((row.get(0)?, row.get(1)?, row.get(2)?));
    Ok(sql.query_row(LAST, KINDS, row).optional()?)
}

/// Whether a file of the Project whose log here is `sql`, at `epoch`, may
/// take its place as it lands, by the epochs alone: it was handed on from
/// here, and the file is no older. Its log says whether it went on from
/// there ([`went_past`]).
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
pub(crate) fn went_past(at: &Connection, file: &Connection) -> Result<bool, Error> {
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

/// The Project's epoch, as its log says: how many times it was handed on. An
/// event whose epoch is none, which a file made by hand brings, or an older
/// Banda wrote after one, counts for one more each time this is asked, so the
/// epoch never falls, and may rise by more than one a move: its log goes on
/// from the last sound epoch, never from an earlier one, here and wherever a
/// backup of it lands.
pub(crate) fn epoch_of(sql: &Connection) -> Result<u64, Error> {
    epoch_at(sql, i64::MAX)
}

/// [`epoch_of`], as the log said it once it held the event `seq`.
fn epoch_at(sql: &Connection, seq: i64) -> Result<u64, Error> {
    let said = format!(
        "SELECT COALESCE(MAX(epoch) FILTER (WHERE sound), 0) + COUNT(*) FILTER (WHERE NOT sound)
         FROM (SELECT epoch, typeof(epoch) = 'integer' AND epoch BETWEEN 0 AND {LAST_EPOCH} AS sound
               FROM (SELECT CASE WHEN json_valid(payload) THEN json_extract(payload, '$.epoch') END AS epoch FROM kernel_events
                     WHERE module = ?1 AND kind IN (?2, ?3, ?4, ?5) AND seq <= {seq}))"
    );
    let epoch: i64 = sql.query_row(&said, KINDS, |row| row.get(0))?;
    Ok(epoch.unsigned_abs().min(LAST_EPOCH))
}

/// `projects.landed`'s ask.
#[derive(Deserialize, TS, schemars::JsonSchema)]
pub(crate) struct LandedAsk {
    project: ProjectId,
    /// The epoch of the move it was handed on by.
    #[ts(type = "number")]
    epoch: u64,
    /// That move's `project.handed_off`, by its ID: another move here may have
    /// had the same epoch. None from an older engine.
    #[serde(default)]
    #[ts(optional)]
    event: Option<String>,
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

    /// `projects.landed`: whether the Project's log here holds that move
    /// to this machine, as the move's file brought it. A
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
        let (epoch, event) = (landed.epoch, landed.event);
        let to = self.sealer()?.host_key();
        let held = move |sql: &Connection| moved_here(sql, epoch, event.as_deref(), &to);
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
    /// Answers that fence.
    pub async fn hand_off(
        &self,
        id: ProjectId,
        to: String,
        name: String,
        by: Participant,
    ) -> Result<Handed, Refusal> {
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
                if handed.epoch >= LAST_EPOCH {
                    let none = "This Project has moved as often as one can: it stays here.";
                    return Err(Refusal::conflict(none).into());
                }
                tx.say(&HandedFact::HandedOff(handed), None, by)?;
                // As the log holds it, with its event.
                fence_of(&tx.kernel())
            })
            .await?;
        handed.ok_or_else(Refusal::internal)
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

    /// Why a file is refused that met the Project `id` here changed apart,
    /// one of a machine of the network, `host`, at its log's `epoch`: it
    /// fences the Project here for its Person to keep one ([`doubled`]), once
    /// `by`, the move it came by, still comes, and in the name of the machine
    /// that proved itself at the door. One whose machine proved none stops no
    /// Project here. The file's own `host` is taken only of one that names no
    /// move, as [`Kernel::unpack`] lands it and no caller by a door does.
    pub(crate) async fn met_apart(
        &self,
        id: ProjectId,
        (host, epoch): (String, u64),
        by: Option<&MovedBy>,
        whom: Participant,
    ) -> Result<Refusal, Refusal> {
        let project = self.project(id).await?;
        let host = match by {
            Some(by) => self.still_comes(by)?,
            None => Some(host),
        };
        let Some(host) = host else {
            return Ok(apart(true));
        };
        let peers = self.machine.as_ref().and_then(|own| own.peers.as_ref());
        let name = peers.and_then(|peers| peers.road()?.name_of(&host));
        Ok(doubled(&project, (host, name, epoch), whom).await?)
    }
}

/// Why a file is refused that met its Project here changed apart, where who
/// made it is not known: it writes nothing, so whoever did stops no Project
/// here, and a move's (`moved`) stays where it was too.
pub(crate) fn apart(moved: bool) -> Refusal {
    Refusal::conflict(match moved {
        true => {
            "This Project has changed on both machines since the last move. Each stays on its \
             own machine, as it was."
        }
        false => {
            "This Project and the backup have both changed since the move. Nothing changed \
             here. Restore the backup as a new Project to keep both versions."
        }
    })
}

/// Fences `project` here, as a file of it from the machine `from`, named
/// `name`, at the epoch `at`, met it changed apart since a move: at the
/// greater of their epochs, the file's counted to half of all there are, so
/// the one here still moves. Answers what the file is refused with, which
/// names that machine. A fence up already stays, as it says where it is.
/// Where the one here has no epoch left to be kept by, none is put up: it
/// would have the epoch of the one before, and an ask to lift that one, sent
/// again, would lift it.
async fn doubled(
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
        let at = at.min(LAST_EPOCH / 2);
        met.epoch = epoch_of(&tx.kernel())?.max(at);
        if met.epoch == LAST_EPOCH {
            return Err(apart(true).into());
        }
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
    let fence = fence_of(sql).map_err(|error| match error {
        Error::Json(_) => not_one(()),
        error => error.into(),
    })?;
    let handed = match (fence, moved) {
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
            wrote: 3,
            event: "its".to_owned(),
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

    /// A move an engine from before wrote at an epoch that is none is known on
    /// both machines by the same one, and asked for by the one it was written
    /// with.
    #[test]
    fn a_move_at_an_epoch_that_is_none_is_the_same_on_both_machines() {
        let sql = Connection::open_in_memory().unwrap();
        let log =
            "CREATE TABLE kernel_events (seq INTEGER PRIMARY KEY, id, module, kind, payload, at)";
        sql.execute(log, []).unwrap();
        let says = |kind: &str, epoch: u64| {
            let said = format!("{{\"to\":\"k\",\"name\":\"m\",\"epoch\":{epoch}}}");
            let wrote = "INSERT INTO kernel_events (id, module, kind, payload, at) VALUES (?2, ?1, ?2, ?3, 1)";
            sql.execute(wrote, [KERNEL, kind, &said]).unwrap();
        };
        let raw = LAST_EPOCH + 2;
        says(TAKEN_BACK, 2);
        says(HANDED_OFF, raw);
        let fence = fence_of(&sql).unwrap().unwrap();
        assert_eq!((fence.epoch, fence.wrote), (3, raw));
        let fence = fence.epoch;
        // There, its file says it arrived. One that says nothing counts too.
        says(ARRIVED, 4);
        let wrote = "INSERT INTO kernel_events (id, module, kind, payload, at) VALUES ('x', ?1, ?2, 'x', 1)";
        sql.execute(wrote, [KERNEL, HANDED_OFF]).unwrap();
        assert_eq!(epoch_of(&sql).unwrap(), 6);
        let here = |epoch, event, to| moved_here(&sql, epoch, event, to).unwrap();
        for (epoch, is) in [(raw, true), (fence, false), (2, false), (4, false)] {
            assert_eq!(here(epoch, None, "k"), is, "{epoch}");
        }
        // Its source says which it was: no other of that epoch is it, nor is
        // it one to another machine, whose log may hold it too.
        assert!(here(raw, Some(HANDED_OFF), "k"));
        assert!(!here(raw, Some("another's"), "k"));
        for event in [None, Some(HANDED_OFF)] {
            assert!(!here(raw, event, "another"));
        }
    }

    /// A file whose last fence says no epoch at all was made by hand: it is
    /// refused as such, and is no failure of the engine.
    #[test]
    fn a_file_whose_fence_cannot_be_read_is_no_projects_file() {
        for epoch in ["-1", "null", "\"9\""] {
            let sql = Connection::open_in_memory().unwrap();
            let log = "CREATE TABLE kernel_events (seq INTEGER PRIMARY KEY, id, module, kind, payload, at)";
            sql.execute(log, []).unwrap();
            let said = format!("{{\"to\":\"k\",\"name\":\"m\",\"epoch\":{epoch}}}");
            let wrote = "INSERT INTO kernel_events (id, module, kind, payload, at) VALUES ('1', ?1, ?2, ?3, 1)";
            sql.execute(wrote, [KERNEL, HANDED_OFF, &said]).unwrap();
            let by = Participant::Person(crate::PersonId::new());
            let source = crate::events::Source::engine();
            let refused = landed(&sql, "here", false, by, source, "Atlas").unwrap_err();
            assert_eq!(refused, not_one(()), "{epoch}");
        }
    }
}
