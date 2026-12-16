//! A Task's move as a job of its engine (ADR 0125): the Person asks once,
//! on any device, and that device has no more to do. This engine waits
//! for the Task's rest, packs it, carries it to the other machine, has it
//! unpacked there, and lets it leave here.
//!
//! - **The wait is the outbox's.** The job is an effect under the Task's
//!   key, so it runs after the turn that runs now ([`MOVE`]): with every
//!   window closed, and after a restart, as the outbox replays it.
//! - **The ask is a row of the Project's store**, `agents_moves`: where
//!   the Task goes, and the message that goes with it. It is written with
//!   its job, which only names it, and goes with the job's end, however
//!   it ends. Cancelled, it is gone, and the job finds nothing to do. No
//!   age ends one (#3700): the other machine's door refuses a guest it
//!   expects no more, and the job says so in the Task.
//! - **The carry is the one ADR 0116 says**, step for step, through the
//!   methods a window called. The engine's binary takes them
//!   ([`Carrier`]): it knows every App a move takes a step of, and has
//!   the road to the other machine's door, where it comes as a guest.
//! - **Until the other machine unpacks, nothing there changed**, and the
//!   Person cancels. From then on it goes through.
//! - **A job that cannot go on says why in the Task**, as its line, and
//!   ends: the Task stays where it was.
//!
//! A move to another Project of this machine is the same job: it waits
//! for rest the same way, and its carrier takes the one step.

pub(crate) mod rows;

use crate::model::ThreadId;
use crate::store;
use crate::transcript::notice;
use banda_kernel::{
    Call, DeviceId, Effect, Error, ModuleProject, Outcome, Participant, ProjectId, Refusal, Stream,
    Tx, now_ms, watching_as,
};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};
use std::time::Duration;
use tokio::sync::watch;
use ts_rs::TS;
use uuid::Uuid;

/// The effect that moves a Task, under the Task's key.
pub const MOVE: &str = "task.move";

/// The other machine a Task moves to, as the device that asks learned it
/// from that machine's `network.expect`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
#[ts(export, export_to = "agents/")]
pub struct There {
    /// What the Person reads that machine by: "devbox".
    pub machine: String,
    /// The name this machine's `hosts.toml` has it under, where the
    /// device that asks knows it: this machine's own ssh to it is found
    /// by that. With none, by `machine`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub host: Option<String>,
    /// Its host key, which its door must prove.
    pub host_key: String,
    /// The guest this machine is there: its `hello` names it.
    pub device: DeviceId,
    /// The Project it was expected in, where its Task goes.
    pub project: ProjectId,
    /// Where its door is served beyond loopback, as `https://name`.
    #[serde(default)]
    pub doors: Vec<String>,
    /// The port of its door on its loopback, for this machine's own ssh
    /// to it.
    #[serde(default)]
    #[ts(optional)]
    pub port: Option<u16>,
}

/// What `agents.move_to` is asked.
#[derive(Deserialize, TS, schemars::JsonSchema)]
#[ts(export_to = "agents/")]
pub struct MoveTo {
    pub thread: ThreadId,
    /// The Project it moves to: one of the other machine's with `there`,
    /// else another of this machine's.
    pub project: ProjectId,
    /// That Project's name, for the words a refusal says, with `there`:
    /// a Project of this machine is named by its own name.
    #[serde(default)]
    #[ts(optional)]
    pub name: Option<String>,
    /// The other machine; none for a move within this one.
    #[serde(default)]
    #[ts(optional)]
    pub there: Option<There>,
    /// What the Person writes to its Agent there, sent once it arrived.
    #[serde(default)]
    #[ts(optional)]
    pub message: Option<String>,
    /// Stops the turn that runs, as Stop does, so it moves now.
    #[serde(default)]
    #[ts(optional, as = "Option<bool>")]
    pub stop: bool,
}

/// How far a move is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "agents/")]
pub enum Step {
    /// It waits for the Task's rest.
    #[default]
    Waiting,
    /// It is packed and carried: nothing there changed yet.
    Carrying,
    /// The other machine unpacks it: it goes through from here.
    Arriving,
}

/// A move that was asked and has not ended, as `agents.moving` says it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "agents/")]
pub struct Moving {
    pub thread: ThreadId,
    /// The Project it goes to.
    pub project: ProjectId,
    /// That Project's name, where the ask said one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub name: Option<String>,
    /// The machine it goes to; none within this one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub machine: Option<String>,
    pub step: Step,
    /// The bytes carried, of all there are.
    #[ts(type = "number")]
    pub done: u64,
    #[ts(type = "number")]
    pub of: u64,
    /// When it was asked, in ms since the epoch.
    #[ts(type = "number")]
    pub asked_at: i64,
}

/// An ask as it is kept until its move ends.
#[derive(Clone, Debug, Serialize, Deserialize)]
struct Asked {
    id: Uuid,
    thread: ThreadId,
    project: ProjectId,
    name: Option<String>,
    there: Option<There>,
    message: Option<String>,
    asked_at: i64,
    /// Who asked: the job takes its step on this machine as them, by
    /// their rights then (#2937). None for an ask kept before, which goes
    /// as the machine's owner.
    #[serde(default)]
    by: Option<Participant>,
}

/// What the effect carries: the ask it runs, and its Task, for the line
/// of a job that never ran to its end.
#[derive(Serialize, Deserialize)]
struct Job {
    ask: Uuid,
    thread: ThreadId,
    /// It moves nothing: behind every other job of its Task, it lets go
    /// of an ask taken from an old file that none of them ended, as the
    /// file kept one the outbox had given up on.
    #[serde(default)]
    left: bool,
}

/// A move as its carrier reads it: the Task, where it goes, and the
/// Person's words for its Agent there.
#[derive(Clone, Debug)]
pub struct Carried {
    pub thread: ThreadId,
    /// The Project it leaves.
    pub from: ProjectId,
    /// The Project it goes to, and its name where the ask said one.
    pub project: ProjectId,
    pub name: Option<String>,
    /// The other machine; none within this one.
    pub there: Option<There>,
    pub message: Option<String>,
    /// Who asked for it, whose the step on this machine is; none for the
    /// machine's owner.
    pub by: Option<Participant>,
}

/// Why a Task stayed where it was.
pub enum Stayed {
    /// The Person cancelled its move.
    Cancelled,
    /// It cannot go on, and the words say why, for the Task's line.
    Cannot(String),
}

impl From<Refusal> for Stayed {
    fn from(refusal: Refusal) -> Self {
        Stayed::Cannot(refusal.message)
    }
}

/// What a carrier asks and tells of the move it carries.
#[async_trait::async_trait]
pub trait Watch: Send + Sync {
    /// Refuses once the Person cancelled: asked before each step that
    /// may still be undone.
    async fn goes_on(&self) -> Result<(), Stayed>;
    /// It is packed, `of` bytes in all, and carried from now.
    fn carrying(&self, of: u64);
    /// `more` bytes were carried.
    fn carried(&self, more: u64);
    /// The other machine unpacks it: it goes through from here.
    fn arriving(&self);
}

/// Who carries a Task once it is at rest: the engine's binary, which
/// knows every App a move takes a step of, and has the road to another
/// machine's door (ADR 0125, decisions 1 and 5). It takes ADR 0116's
/// steps in their order, and leaves the Task whole where it was if one
/// refuses before the other machine unpacks.
#[async_trait::async_trait]
pub trait Carrier: Send + Sync + 'static {
    async fn carry(&self, moved: &Carried, watch: &dyn Watch) -> Result<(), Stayed>;
}

/// The carrier, once the engine said: none until then, and in a test
/// that gives none.
#[derive(Clone, Default)]
pub struct Carries(Arc<Said>);

#[derive(Default)]
struct Said {
    carrier: OnceLock<Arc<dyn Carrier>>,
    given: tokio::sync::Notify,
}

/// How long a job waits for the engine to give its carrier: it gives it
/// as soon as its kernel is open, and the kernel runs the jobs a start
/// found from that same moment (ADR 0125, decision 3).
const GIVEN_WITHIN: Duration = Duration::from_secs(30);

impl Carries {
    pub fn new() -> Self {
        Self::default()
    }

    /// Moves are carried by `carrier` from now on.
    pub fn by(&self, carrier: Arc<dyn Carrier>) {
        // The first holds: an engine has one kernel and one door.
        let _ = self.0.carrier.set(carrier);
        self.0.given.notify_waiters();
    }

    /// The carrier, waited for `within` while the engine starts.
    async fn carrier(&self, within: Duration) -> Result<Arc<dyn Carrier>, Refusal> {
        let given = async {
            loop {
                // Heard from before it looks, so one given meanwhile is
                // not missed.
                let said = self.0.given.notified();
                tokio::pin!(said);
                said.as_mut().enable();
                if let Some(carrier) = self.0.carrier.get() {
                    return carrier.clone();
                }
                said.await;
            }
        };
        tokio::time::timeout(within, given).await.map_err(|_| {
            Refusal::app_unavailable("This Banda carries no Task: its engine gave it no carrier.")
        })
    }
}

/// The moves asked and not ended, of every Project, while the engine
/// runs: what `agents.moving` says, and where a cancel reaches a job.
#[derive(Default)]
pub struct Moves {
    /// Each by the Project it leaves and its ask.
    said: watch::Sender<Vec<(ProjectId, Uuid, Moving)>>,
}

/// Keeps `asked`; false, writing nothing, where its Task's move was asked
/// already and has not ended.
fn keep(sql: &Connection, asked: &Asked) -> Result<bool, Error> {
    let kept = sql.execute(
        "INSERT INTO agents_moves (thread, id, asked) VALUES (?1, ?2, ?3)
         ON CONFLICT (thread) DO NOTHING",
        params![asked.thread, asked.id.to_string(), store::json(asked)?],
    )?;
    Ok(kept == 1)
}

/// The ask of `thread`'s move that has not ended.
fn kept(sql: &Connection, thread: ThreadId) -> Result<Option<Asked>, Error> {
    let found = sql.query_row(
        "SELECT asked FROM agents_moves WHERE thread = ?1",
        params![thread],
        |row| store::column(row, 0),
    );
    Ok(found.optional()?)
}

/// Lets go of the ask `id`, and of no later one of its Task.
fn let_go(sql: &Connection, id: Uuid) -> Result<(), Error> {
    let id = id.to_string();
    sql.execute("DELETE FROM agents_moves WHERE id = ?1", params![id])?;
    Ok(())
}

/// Where an engine before #3700 kept a Project's asks.
fn before(data: &Path) -> PathBuf {
    data.join("moves").join("asked.json")
}

impl Asked {
    fn moving(&self) -> Moving {
        Moving {
            thread: self.thread,
            project: self.project,
            name: self.name.clone(),
            machine: self.there.as_ref().map(|there| there.machine.clone()),
            step: Step::Waiting,
            done: 0,
            of: 0,
            asked_at: self.asked_at,
        }
    }

    /// Where it goes, as a line says it: "Work on devbox".
    fn to(&self) -> String {
        let name = self.name.as_deref().unwrap_or("another Project");
        match &self.there {
            Some(there) => format!("{name} on {}", there.machine),
            None => name.to_owned(),
        }
    }
}

impl Moves {
    /// Says `asked`, of `project`, from now on.
    fn say(&self, project: ProjectId, asked: &Asked) {
        let one = (project, asked.id, asked.moving());
        self.said.send_modify(|said| said.push(one));
    }

    /// Says the ask `id` no more.
    fn forget(&self, id: Uuid) {
        (self.said).send_modify(|said| said.retain(|(_, ask, _)| *ask != id));
    }

    fn step(&self, id: Uuid, change: impl FnOnce(&mut Moving)) {
        self.said.send_modify(|said| {
            if let Some((_, _, one)) = said.iter_mut().find(|(_, ask, _)| *ask == id) {
                change(one);
            }
        });
    }

    /// The asks a Project kept, said again as it opens: each waits, or is
    /// carried again from the start, as the outbox replays its job. Those
    /// an engine before kept in a file become rows first, once.
    pub async fn opened(&self, project: &ModuleProject) -> Result<(), Error> {
        let file = before(project.data());
        let was: Option<Vec<Asked>> = std::fs::read(&file).ok().and_then(|bytes| {
            (serde_json::from_slice(&bytes))
                .inspect_err(|error| {
                    tracing::warn!(%error, "the moves an engine before kept could not be read");
                })
                .ok()
        });
        let moved_in = was.is_some();
        let asked: Vec<Asked> = project
            .write(move |tx| {
                for asked in was.into_iter().flatten() {
                    // One whose Task left since is of no job.
                    let (ask, thread) = (asked.id, asked.thread);
                    if store::agent_of(tx.sql(), thread)?.is_some() && keep(tx.sql(), &asked)? {
                        let left = true;
                        tx.enqueue(MOVE, &thread.to_string(), &Job { ask, thread, left })?;
                    }
                }
                let mut all = tx.sql().prepare("SELECT asked FROM agents_moves")?;
                let all = all.query_map([], |row| store::column(row, 0))?;
                // One this engine cannot read keeps no Project shut: its
                // job says why it did not go.
                Ok(all.filter_map(Result::ok).collect())
            })
            .await?;
        if moved_in && let Err(error) = banda_system::host::remove_left(&file) {
            tracing::warn!(%error, "the moves an engine before kept could not be removed");
        }
        let of = project.id();
        self.said.send_modify(|said| {
            said.retain(|(project, _, _)| *project != of);
            said.extend(asked.iter().map(|asked| (of, asked.id, asked.moving())));
        });
        Ok(())
    }

    /// The moves of a Project, now and as each changes.
    pub fn moving(&self, project: ProjectId) -> Stream {
        watching_as(self.said.subscribe(), move |said| {
            let ours: Vec<&Moving> = (said.iter())
                .filter(|(of, _, _)| *of == project)
                .map(|(_, _, one)| one)
                .collect();
            serde_json::to_value(ours).ok()
        })
    }
}

/// What an Agent may not give `agents.move_to`, and why: the job sends
/// `message` as its Person's words (ADR 0083, decision 3), and comes to
/// the door `there` names as this machine, which nothing checks against
/// the machines of the Person's network yet (#2929).
fn agents_may_not(ask: &MoveTo) -> Option<&'static str> {
    if ask
        .message
        .as_deref()
        .is_some_and(|words| !words.trim().is_empty())
    {
        return Some("`message` is your Person's to give: send it once the Task moved.");
    }
    if ask.there.is_some() {
        return Some(
            "An Agent moves a Task to another Project of this machine only: ask your Person to move it to another machine.",
        );
    }
    None
}

/// `agents.move_to`: keeps the ask, stops the turn that runs when asked
/// to, and queues the job behind the Task's turn.
pub async fn ask(moves: &Arc<Moves>, call: &Call, ask: MoveTo) -> Result<(), Refusal> {
    if call.participant().agent().is_some()
        && let Some(why) = agents_may_not(&ask)
    {
        return Err(Refusal::forbidden(why));
    }
    let MoveTo {
        thread,
        project,
        name,
        there,
        message,
        stop,
    } = ask;
    let here = call.project();
    if there.is_none() && project == here.id() {
        return Err(Refusal::invalid("The Task is in that Project already."));
    }
    let known = here.read(move |sql| Ok(store::thread(sql, thread)?.is_some()));
    if !known.await? {
        return Err(Refusal::not_found("There is no such Task."));
    }
    let short =
        |words: Option<String>| words.map(|w| w.trim().to_owned()).filter(|w| !w.is_empty());
    // A Project of this machine is reached now, by the asker's rights, and
    // named by its own name.
    let name = match there {
        None => Some(call.other(project).await?.name()),
        Some(_) => short(name),
    };
    let asked = Asked {
        id: Uuid::new_v4(),
        thread,
        project,
        name,
        there,
        message: short(message),
        asked_at: now_ms(),
        by: Some(call.participant()),
    };
    let (id, here, said) = (asked.id, here.id(), moves.clone());
    let author = call.participant();
    let queued = call.command(move |tx| {
        if !keep(tx.sql(), &asked)? {
            return Ok(false);
        }
        if stop && let Some(running) = store::running(tx.sql(), thread)? {
            crate::stop(tx, author, running.id)?;
        }
        let job = Job {
            ask: id,
            thread,
            left: false,
        };
        tx.enqueue(MOVE, &thread.to_string(), &job)?;
        // Said before the job can run, so its end is never said first.
        said.say(here, &asked);
        Ok(true)
    });
    match queued.await {
        Ok(true) => Ok(()),
        Ok(false) => Err(Refusal::conflict(
            "This Task waits to move already. Cancel that move first.",
        )),
        Err(refusal) => {
            moves.forget(id);
            Err(refusal)
        }
    }
}

/// `agents.cancel_move`: the Task stays, while the other machine has not
/// begun to unpack it.
pub async fn cancel(moves: &Arc<Moves>, call: &Call, thread: ThreadId) -> Result<(), Refusal> {
    let here = call.project();
    let arriving = (moves.said.borrow().iter())
        .any(|(of, _, one)| *of == here.id() && one.thread == thread && one.step == Step::Arriving);
    if arriving {
        return Err(Refusal::conflict(
            "The other machine unpacks this Task now: its move goes through.",
        ));
    }
    let found = call.command(move |tx| {
        let found = kept(tx.sql(), thread)?;
        if let Some(asked) = &found {
            let_go(tx.sql(), asked.id)?;
        }
        Ok(found.map(|asked| asked.id))
    });
    let Some(id) = found.await? else {
        return Err(Refusal::not_found("This Task waits for no move."));
    };
    moves.forget(id);
    Ok(())
}

/// What a carrier asks and tells of one ask's move.
struct Watching<'a> {
    moves: &'a Arc<Moves>,
    project: &'a ModuleProject,
    ask: Uuid,
    thread: ThreadId,
}

impl Watching<'_> {
    fn step(&self, change: impl FnOnce(&mut Moving)) {
        self.moves.step(self.ask, change);
    }
}

#[async_trait::async_trait]
impl Watch for Watching<'_> {
    async fn goes_on(&self) -> Result<(), Stayed> {
        let thread = self.thread;
        let found = self.project.read(move |sql| kept(sql, thread)).await;
        match found.map_err(Refusal::from)? {
            Some(asked) if asked.id == self.ask => Ok(()),
            _ => Err(Stayed::Cancelled),
        }
    }

    fn carrying(&self, of: u64) {
        self.step(|one| (one.step, one.of) = (Step::Carrying, of));
    }

    fn carried(&self, more: u64) {
        self.step(|one| one.done += more);
    }

    fn arriving(&self) {
        self.step(|one| one.step = Step::Arriving);
    }
}

/// Runs the job of `effect`: the Task is at rest now, as its turn's
/// effect ended before this one began.
pub async fn run(
    moves: &Arc<Moves>,
    carries: &Carries,
    project: ModuleProject,
    effect: &Effect,
) -> Outcome {
    let Ok(Job { ask, thread, left }) = serde_json::from_value(effect.payload.clone()) else {
        return Outcome::Fail("The move could not be read.".to_owned());
    };
    // Said no more in the write that ends the ask: the Task can be asked
    // for again from then, and not before.
    let ended = {
        let moves = moves.clone();
        move |tx: &mut Tx<'_>| {
            let_go(tx.sql(), ask)?;
            moves.forget(ask);
            Ok::<_, Error>(())
        }
    };
    if left {
        return Outcome::done_writing(ended);
    }
    let asked = match project.read(move |sql| kept(sql, thread)).await {
        Ok(Some(asked)) if asked.id == ask => asked,
        // Cancelled while it waited, maybe asked again since, which has a
        // job of its own; or its Task is gone, and what was said of it goes.
        Ok(_) => {
            moves.forget(ask);
            return Outcome::Done;
        }
        Err(error) => return Outcome::Retry(error.to_string()),
    };
    let moved = Carried {
        thread,
        from: project.id(),
        project: asked.project,
        name: asked.name.clone(),
        there: asked.there.clone(),
        message: asked.message.clone(),
        by: asked.by,
    };
    let watch = Watching {
        moves,
        project: &project,
        ask,
        thread,
    };
    let carried = match carries.carrier(GIVEN_WITHIN).await {
        Ok(carrier) => carrier.carry(&moved, &watch).await,
        Err(refusal) => Err(refusal.into()),
    };
    let line = match carried {
        // Its ask is gone, or its Task with it.
        Err(Stayed::Cancelled) => None,
        Ok(()) => None,
        Err(Stayed::Cannot(why)) => {
            Some(format!("This Task did not move to {}. {why}", asked.to()))
        }
    };
    Outcome::done_writing(move |tx| {
        ended(tx)?;
        // Gone meanwhile, as one deleted, it takes no line.
        if let Some(line) = &line
            && let Some(agent) = store::agent_of(tx.sql(), thread)?
        {
            notice(tx, Participant::Agent(agent), thread, None, line.clone())?;
        }
        Ok(())
    })
}

/// Ends a job the outbox gave up on, as one a restart cut short too often:
/// its ask goes, so the Task can be asked for again, as its line says.
pub fn settle(moves: &Moves, tx: &mut Tx<'_>, effect: &Effect) -> Result<(), Error> {
    let Ok(Job { ask, thread, left }) = serde_json::from_value(effect.payload.clone()) else {
        return Ok(());
    };
    let_go(tx.sql(), ask)?;
    moves.forget(ask);
    if left {
        return Ok(());
    }
    if let Some(agent) = store::agent_of(tx.sql(), thread)? {
        let banda = Participant::Agent(agent);
        let line = "This Task did not move: Banda could not carry it. Ask for the move again.";
        notice(tx, banda, thread, None, line.to_owned())?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Carrying;

    #[async_trait::async_trait]
    impl Carrier for Carrying {
        async fn carry(&self, _: &Carried, _: &dyn Watch) -> Result<(), Stayed> {
            Ok(())
        }
    }

    // A job the kernel runs as it opens comes before the engine gave its
    // carrier, which it gives once the kernel is open.
    #[tokio::test]
    async fn a_job_waits_for_the_carrier_the_engine_gives_as_it_starts() {
        let carries = Carries::new();
        let waiting = {
            let carries = carries.clone();
            tokio::spawn(async move { carries.carrier(GIVEN_WITHIN).await.is_ok() })
        };
        tokio::time::sleep(Duration::from_millis(50)).await;
        assert!(!waiting.is_finished());
        carries.by(Arc::new(Carrying));
        assert!(waiting.await.unwrap(), "given while it waited");
        // Given already, it is there at once.
        assert!(carries.carrier(Duration::ZERO).await.is_ok());

        // An engine that gives none refuses, once it waited.
        let soon = Duration::from_millis(20);
        let none = Carries::new().carrier(soon).await.err().unwrap();
        assert_eq!(
            none.message,
            "This Banda carries no Task: its engine gave it no carrier."
        );
    }
}
