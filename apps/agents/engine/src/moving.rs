//! A Task's move as a job of its engine (ADR 0125): the Person asks once,
//! on any device, and that device has no more to do. This engine waits
//! for the Task's rest, packs it, carries it to the other machine, has it
//! unpacked there, and lets it leave here.
//!
//! - **The wait is the outbox's.** The job is an effect under the Task's
//!   key, so it runs after the turn that runs now ([`MOVE`]): with every
//!   window closed, and after a restart, as the outbox replays it.
//! - **The ask is a row of the Project's store**, `agents_moves`: where
//!   the Task goes, the message that goes with it, and each move it began
//!   to land as where it goes. It is written with
//!   its job, which only names it, and goes with the job's end, however
//!   it ends. Cancelled, it is gone, and the job finds nothing to do. No
//!   age ends one (#3700): the other machine's door refuses a guest it
//!   expects no more, and the job says so in the Task.
//! - **The carry is the one ADR 0116 says**, step for step, through the
//!   methods a window called. The engine's binary takes them
//!   ([`Carrier`]): it knows every App a move takes a step of, and has
//!   the road to the other machine's door, where it comes as a guest.
//! - **Until the other machine unpacks, nothing there changed**, and the
//!   Person cancels. From then on it goes through: the row says which, so
//!   the cancel and the job decide by one thing (#3706).
//! - **What is left to say once a move is over is a job of its own**
//!   ([`OVER`]), under its ask's key, so it holds up no turn of a Task that
//!   stayed or came back. In this order: that the Task goes on there,
//!   queued in the write by which it leaves, which lets its queue go; and,
//!   to another machine, that its guest leaves, queued as the move's job
//!   ends and not before, as that job may still come there. That the Task
//!   goes on is safe to say again. A Task moved within the machine with no
//!   job (`agents.move_task`) is told it too, where turns wait in it.
//! - **The Person's words for the move go with the Task** (#4779): they
//!   land as a message that waits in its queue, held by the move as its
//!   other turns that wait, so they run once it left here, or once its
//!   Person lets them go where that word never came; never lost. To an
//!   engine before, which takes none, they are said after it left, once or
//!   not at all, as before (grace: drop once every machine runs a Stable
//!   that lands them).
//! - **A copy that may stand there is taken out**, where the other machine
//!   was not heard of as it landed, or the Task stayed here after it did
//!   (#3938): a job of its own too ([`BACK`]), before its guest leaves, so
//!   it is done once that machine answers, within the day it lets the
//!   guest in. What cannot be taken out is said in the Task. A job a
//!   restart cut short as its Task landed takes those landings out first,
//!   and only then carries the Task anew.
//! - **A job that cannot go on says why in the Task**, as its line, and
//!   ends: the Task stays where it was.
//!
//! A move to another Project of this machine is the same job: it waits
//! for rest the same way, and its carrier takes the one step: judged then,
//! by what its asker may do. A restart before the Task landed there has it
//! judged anew; one after, before it left, ends that move and no other
//! ([`begun`]), or the Task would stay in both.

mod back;
pub(crate) mod came;
pub(crate) mod rows;

pub(crate) use back::gone;
pub use back::{BACK, BACK_WITHIN, begins, begun, nothing_there, run_back, settle_back};
use back::{asks_back, gone_as};

use crate::live::Live;
use crate::model::ThreadId;
pub use crate::sent::unsure;
use crate::store;
use crate::transcript::notice;
use banda_kernel::{
    Call, Code, CommandId, DeviceId, Effect, Error, ModuleProject, Outcome, Participant, ProjectId,
    Refusal, Settled, Stream, Tx, now_ms, watching_as,
};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use std::sync::{Arc, OnceLock};
use std::time::Duration;
use tokio::sync::watch;
use ts_rs::TS;
use uuid::Uuid;

/// The effect that moves a Task, under the Task's key.
pub const MOVE: &str = "task.move";

/// The effect that says what is left to say once a move is over, under its
/// ask's key. It is tried as long as a message to another machine's
/// Task (`elsewhere::WAITS_FOR`): then that Task waits for its Person.
pub const OVER: &str = "task.move-over";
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

/// What [`OVER`] carries: one thing that is left to say.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Last {
    /// To the Task that left: that it goes on, or the Person's words for
    /// the move, where they did not land with it ([`Carrier::rest`]).
    GoesOn {
        asked: Asked,
        /// The move as it is known where the Task went.
        packed: Uuid,
        /// The command it is said under, so said again it is done once.
        command: CommandId,
    },
    /// To the other machine: that its guest leaves ([`Carrier::leave`]).
    Leaves(There),
}

/// What [`MOVE`] carries: the ask it runs, and its Task, for the line
/// of a job that never ran to its end.
#[derive(Serialize, Deserialize)]
struct Job {
    ask: Uuid,
    thread: ThreadId,
    /// It moves nothing, and lets go of its ask: queued by an engine from
    /// #3700 on for an ask one before it had left (grace).
    #[serde(default)]
    left: bool,
    /// The other machine it comes to, told as the job ends: the ask may be
    /// gone by then. None in a job queued before #3717.
    #[serde(default)]
    there: Option<There>,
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
    /// machine's owner, who ends one that landed too ([`begun`]).
    pub by: Option<Participant>,
    /// The Task that Agent works on, if one has it: what it may do is read
    /// by it as the step is taken, as by its pass.
    pub works_on: Option<ThreadId>,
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
    /// The step comes that nothing undoes, as the other machine unpacks
    /// it as the move `packed`, none within this one: it goes through from
    /// here, or the Person cancelled first.
    async fn arriving(&self, packed: Option<Uuid>) -> Result<(), Stayed>;
    /// No copy stands on the other machine as the move `packed`, though it
    /// began to land. Where none says so and the Task stays, it is asked
    /// back.
    async fn not_there(&self, packed: Uuid);
}

/// Who carries a Task once it is at rest: the engine's binary, which
/// knows every App a move takes a step of, and has the road to another
/// machine's door (ADR 0125, decisions 1 and 5). It takes ADR 0116's
/// steps in their order, and leaves the Task whole where it was if one
/// refuses before the other machine unpacks.
#[async_trait::async_trait]
pub trait Carrier: Send + Sync + 'static {
    async fn carry(&self, moved: &Carried, watch: &dyn Watch) -> Result<(), Stayed>;

    /// Tells a Task that left, as the move known as `packed` where it
    /// went, the Person's words for the move, or with none that its queue
    /// goes on: under `command`. One refused so that it may pass is tried
    /// again.
    async fn rest(&self, moved: &Carried, packed: Uuid, command: CommandId) -> Result<(), Refusal>;

    /// Takes the copy that came to the machine `there` as the move
    /// `packed` out of it, tried again as [`Carrier::rest`].
    async fn give_back(&self, there: &There, packed: Uuid) -> Result<(), Refusal>;

    /// Tells the machine `there` that the guest it named comes no more,
    /// tried again as [`Carrier::rest`].
    async fn leave(&self, there: &There) -> Result<(), Refusal>;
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
pub(super) const GIVEN_WITHIN: Duration = Duration::from_secs(30);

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
    pub(super) async fn carrier(&self, within: Duration) -> Result<Arc<dyn Carrier>, Refusal> {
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
/// runs: what `agents.moving` says.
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

/// The ask `id`, while its move has not ended.
fn kept(sql: &Connection, id: Uuid) -> Result<Option<Asked>, Error> {
    Ok(with_landings(sql, id)?.map(|(asked, _)| asked))
}

/// As [`kept`], with its [`landings`].
fn with_landings(sql: &Connection, id: Uuid) -> Result<Option<(Asked, Vec<Uuid>)>, Error> {
    let found = sql.query_row(
        "SELECT asked, landings FROM agents_moves WHERE id = ?1",
        params![id.to_string()],
        |row| Ok((store::column(row, 0)?, store::column(row, 1)?)),
    );
    Ok(found.optional()?)
}

/// The ask of `thread` whose move began to land.
fn arriving(sql: &Connection, thread: ThreadId) -> Result<Option<Asked>, Error> {
    let found = sql.query_row(
        "SELECT asked FROM agents_moves WHERE thread = ?1 AND arriving",
        params![thread],
        |row| store::column(row, 0),
    );
    Ok(found.optional()?)
}

/// `thread` leaves this Project for `to` in this write, which takes its
/// ask along (`store::forget_thread`), as the move known as `packed`
/// there. Where that is the move its job has begun, that it goes on is
/// queued, and the Person's words before it where they did not land with
/// it (`landed`: an engine before #4779 takes none). With no job, that it
/// goes on is where its turns, or an Arc's catch-up, wait for it (`waits`)
/// in another Project of this machine: to another machine, only a job knows
/// the door to say it at.
pub(crate) fn left(
    tx: &mut Tx<'_>,
    thread: ThreadId,
    to: ProjectId,
    packed: Uuid,
    waits: bool,
    landed: bool,
) -> Result<(), Error> {
    let mut asked = match arriving(tx.sql(), thread)? {
        Some(asked) if asked.project == to => asked,
        other => {
            gone_as(tx, thread, other)?;
            if !waits {
                return Ok(());
            }
            Asked {
                id: packed,
                thread,
                project: to,
                name: None,
                there: None,
                message: None,
                asked_at: tx.now(),
                by: None,
            }
        }
    };
    let goes_on = |asked: Asked| Last::GoesOn {
        asked,
        packed,
        command: CommandId::new(),
    };
    if asked.message.is_some() && !landed {
        over(tx, asked.id, goes_on(asked.clone()))?;
    }
    asked.message = None;
    over(tx, asked.id, goes_on(asked))
}

/// Queues `last` of the ask `ask`, behind what it has to say already.
fn over(tx: &mut Tx<'_>, ask: Uuid, last: Last) -> Result<(), Error> {
    tx.enqueue(OVER, &over_key(ask), &last)
}

/// The key of what is left to do once the move `ask` ended, in its order.
fn over_key(ask: Uuid) -> String {
    format!("over:{ask}")
}

/// Whether an ask that has not ended comes as `guest`: an engine before
/// #3717 names one guest for every move into a Project. Another Project's
/// asks are not seen here (grace, #3717: drop once every machine runs a
/// Stable that names a guest for each ask).
fn comes(sql: &Connection, guest: DeviceId) -> Result<bool, Error> {
    Ok(sql.query_row(
        "SELECT EXISTS (SELECT 1 FROM agents_moves
           WHERE json_extract(asked, '$.there.device') = ?1)",
        params![guest.to_string()],
        |row| row.get(0),
    )?)
}

impl Asked {
    /// What `agents.moving` says of it, at `step`.
    fn moving(&self, step: Step) -> Moving {
        Moving {
            thread: self.thread,
            project: self.project,
            name: self.name.clone(),
            machine: self.there.as_ref().map(|there| there.machine.clone()),
            step,
            done: 0,
            of: 0,
            asked_at: self.asked_at,
        }
    }

    /// What a carrier reads of it: its Task goes from the Project `from`.
    fn carried(&self, from: ProjectId) -> Carried {
        Carried {
            thread: self.thread,
            from,
            project: self.project,
            name: self.name.clone(),
            there: self.there.clone(),
            message: self.message.clone(),
            by: self.by,
            works_on: None,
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
        let one = (project, asked.id, asked.moving(Step::Waiting));
        self.said.send_modify(|said| said.push(one));
    }

    /// Says the ask `id` no more.
    fn forget(&self, id: Uuid) {
        self.said.send_if_modified(|said| {
            let before = said.len();
            said.retain(|(_, ask, _)| *ask != id);
            said.len() < before
        });
    }

    /// Ends the ask `id`, and no later one of its Task: said no more in
    /// the write that lets go of it, so the Task can be asked for again
    /// from then, and not before. Whether it was there to end: not where
    /// it was cancelled, or its Task is gone.
    fn end(&self, tx: &Tx<'_>, id: Uuid) -> Result<bool, Error> {
        let row = id.to_string();
        let ended = (tx.sql()).execute("DELETE FROM agents_moves WHERE id = ?1", params![row])?;
        self.forget(id);
        Ok(ended > 0)
    }

    /// Ends the ask of `job`, which ends, and has the other machine hear
    /// that its guest leaves: behind the last word of a Task that left, by
    /// the same key. Whether the ask was there to end.
    fn done(&self, tx: &mut Tx<'_>, job: &Job) -> Result<bool, Error> {
        if let Some(there) = job.there.clone() {
            over(tx, job.ask, Last::Leaves(there))?;
        }
        self.end(tx, job.ask)
    }

    fn step(&self, id: Uuid, change: impl FnOnce(&mut Moving)) {
        self.said.send_if_modified(|said| {
            let found = said.iter_mut().find(|(_, ask, _)| *ask == id);
            found.map(|(_, _, one)| change(one)).is_some()
        });
    }

    /// The asks a Project kept, said again as it opens: each waits, or is
    /// carried again from the start, as the outbox replays its job.
    pub async fn opened(&self, project: &ModuleProject) -> Result<(), Error> {
        came::opened(project).await?;
        let asked = project.read(|sql| {
            let mut all = sql.prepare("SELECT asked, arriving FROM agents_moves")?;
            let all = all.query_map([], |row| {
                let step = if row.get(1)? {
                    Step::Arriving
                } else {
                    Step::Waiting
                };
                let asked: Asked = store::column(row, 0)?;
                Ok((asked.id, asked.moving(step)))
            })?;
            // One this engine cannot read keeps no Project shut: its job
            // says why it did not go.
            Ok(all.filter_map(Result::ok).collect::<Vec<_>>())
        });
        let asked = asked.await?;
        let of = project.id();
        self.said.send_modify(|said| {
            said.retain(|(project, _, _)| *project != of);
            said.extend(asked.into_iter().map(|(ask, moving)| (of, ask, moving)));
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

/// Why an Agent gives no `message` for a move.
const PERSONS_WORDS: &str = "`message` is your Person's to give: send it once the Task moved.";

/// The words `author` gives a move for the Task's Agent there, which
/// only a Person gives (ADR 0083, decision 3); none where they are blank.
pub(crate) fn words(
    author: Participant,
    message: Option<String>,
) -> Result<Option<String>, Refusal> {
    let message = message.filter(|words| !words.trim().is_empty());
    match (author, &message) {
        (Participant::Person(_), _) | (_, None) => Ok(message),
        _ => Err(Refusal::forbidden(PERSONS_WORDS)),
    }
}

/// What an Agent may not give `agents.move_to`, and why: the job comes
/// to the door `there` names as this machine, which nothing checks
/// against the machines of the Person's network yet (#2929). Its words
/// are [`words`]'s.
fn agents_may_not(ask: &MoveTo) -> Option<&'static str> {
    if ask.there.is_some() {
        return Some(
            "An Agent moves a Task to another Project of this machine only: ask your Person to move it to another machine.",
        );
    }
    None
}

/// `agents.move_to`: keeps the ask, stops the turn that runs when asked
/// to, and queues the job behind the Task's turn.
pub async fn ask(moves: &Arc<Moves>, call: &Call, mut ask: MoveTo) -> Result<(), Refusal> {
    ask.message = words(call.participant(), ask.message)?;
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
            crate::queue::stop(tx, author, running.id)?;
        }
        let job = Job {
            ask: id,
            thread,
            left: false,
            there: asked.there.clone(),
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
    let moves = moves.clone();
    let found = call.command(move |tx| {
        let found = tx.sql().query_row(
            "SELECT id, NOT arriving FROM agents_moves WHERE thread = ?1",
            params![thread],
            |row| Ok((row.get::<_, String>(0)?, row.get::<_, bool>(1)?)),
        );
        // By its ID alone: one this engine cannot read is cancelled too.
        match found.optional()? {
            Some((_, false)) => Err(Refusal::conflict(
                "This Task arrives there now: its move can no longer be cancelled.",
            )
            .into()),
            Some((id, true)) => {
                let id = id.parse().map_err(|_| Refusal::internal())?;
                moves.end(tx, id)
            }
            None => Ok(false),
        }
    });
    match found.await? {
        true => Ok(()),
        false => Err(Refusal::not_found("This Task waits for no move.")),
    }
}

/// What a carrier asks and tells of one ask's move.
struct Watching<'a> {
    moves: &'a Arc<Moves>,
    project: &'a ModuleProject,
    ask: Uuid,
}

impl Watching<'_> {
    fn step(&self, change: impl FnOnce(&mut Moving)) {
        self.moves.step(self.ask, change);
    }
}

#[async_trait::async_trait]
impl Watch for Watching<'_> {
    async fn goes_on(&self) -> Result<(), Stayed> {
        let ask = self.ask;
        let found = self.project.read(move |sql| kept(sql, ask)).await;
        match found.map_err(Refusal::from)? {
            Some(_) => Ok(()),
            None => Err(Stayed::Cancelled),
        }
    }

    fn carrying(&self, of: u64) {
        self.step(|one| {
            one.of = of;
            // One cut short as it arrived goes through still, as `cancel`
            // holds too.
            if one.step == Step::Waiting {
                one.step = Step::Carrying;
            }
        });
    }

    fn carried(&self, more: u64) {
        self.step(|one| one.done += more);
    }

    async fn arriving(&self, packed: Option<Uuid>) -> Result<(), Stayed> {
        let ask = self.ask.to_string();
        let marked = self.project.write(move |tx| {
            let mark = "UPDATE agents_moves SET arriving = 1,
                          landings = iif(?2 IS NULL, landings, json_insert(landings, '$[#]', ?2))
                        WHERE id = ?1";
            let packed = packed.map(|packed| packed.to_string());
            Ok(tx.sql().execute(mark, params![ask, packed])?)
        });
        if marked.await.map_err(Refusal::from)? == 0 {
            return Err(Stayed::Cancelled);
        }
        self.step(|one| one.step = Step::Arriving);
        Ok(())
    }

    async fn not_there(&self, packed: Uuid) {
        let ask = self.ask.to_string();
        let marked = self.project.write(move |tx| {
            // Not one this machine knows how it went.
            let not = "UPDATE agents_moves SET landings = (SELECT json_group_array(value)
                         FROM json_each(landings) WHERE value <> ?2) WHERE id = ?1";
            tx.sql().execute(not, params![ask, packed.to_string()])?;
            // With none left, the move may be cancelled again.
            let none = "UPDATE agents_moves SET arriving = 0
                          WHERE id = ?1 AND json_array_length(landings) = 0";
            Ok(tx.sql().execute(none, params![ask])?)
        });
        match marked.await {
            Ok(0) => {}
            Ok(_) => self.step(|one| one.step = Step::Waiting),
            // Asked back all the same then, where nothing is to take out.
            Err(error) => tracing::warn!(%error, "a landing that came to nothing is kept"),
        }
    }
}

/// effect ended before this one began.
pub async fn run(
    moves: &Arc<Moves>,
    carries: &Carries,
    project: ModuleProject,
    effect: &Effect,
) -> Outcome {
    let Ok(mut job) = serde_json::from_value::<Job>(effect.payload.clone()) else {
        return Outcome::Fail("The move could not be read.".to_owned());
    };
    let (ask, ended) = (job.ask, moves.clone());
    let (asked, landed) = match project.read(move |sql| with_landings(sql, ask)).await {
        Ok(Some(found)) if !job.left => found,
        // Cancelled while it waited, or its Task is gone; or a job that
        // only lets go of it.
        Ok(_) => return Outcome::done_writing(move |tx| ended.done(tx, &job).map(drop)),
        Err(error) => return Outcome::Retry(error.to_string()),
    };
    // A job queued before #3717 does not name it (grace, as `comes`).
    job.there = asked.there.clone();
    let carried = match carries.carrier(GIVEN_WITHIN).await {
        Ok(carrier) => {
            let mut moved = asked.carried(project.id());
            // As its asker's Task is now: it may have left while this waited.
            if let Some(agent) = moved.by.and_then(|by| by.agent()) {
                let on = project.read(move |sql| store::thread_of(sql, agent));
                match on.await {
                    Ok(on) => moved.works_on = on,
                    Err(error) => return Outcome::Retry(error.to_string()),
                }
            }
            let watch = Watching {
                moves,
                project: &project,
                ask,
            };
            let begun = asked.there.is_none() && !landed.is_empty();
            async {
                if let Some(there) = &asked.there {
                    watch.clears(&*carrier, there, landed.clone()).await?;
                }
                match carrier.carry(&moved, &watch).await {
                    // Its asker may move it no more, but it may stand there
                    // already.
                    Err(Stayed::Cannot(why)) if begun => {
                        watch.ends(&*carrier, moved, landed, why).await
                    }
                    went => went,
                }
            }
            .await
        }
        Err(refusal) => Err(refusal.into()),
    };
    let why = match carried {
        Ok(()) | Err(Stayed::Cancelled) => None,
        Err(Stayed::Cannot(why)) => Some(why),
    };
    let line = why.map(|why| format!("This Task did not move to {}. {why}", asked.to()));
    Outcome::done_writing(move |tx| match &line {
        Some(line) => stayed(&ended, tx, &job, line),
        None => ended.done(tx, &job).map(drop),
    })
}

/// Ends `job`, whose Task stayed here, as `line` says in it, and has each
/// copy that may stand there taken out: before the guest leaves, which
/// `done` queues behind it. Where that is another Project of this machine,
/// the line says to look for it, and nothing else: another reason may say to
/// move the Task again.
fn stayed(moves: &Moves, tx: &mut Tx<'_>, job: &Job, line: &str) -> Result<(), Error> {
    let mut line = line.to_owned();
    if let Some(there) = &job.there
        && asks_back(tx, (job.ask, job.thread), there)?
    {
        let machine = &there.machine;
        line += &format!(
            " {machine} may have a copy of it: Banda takes it out as soon as {machine} answers."
        );
    }
    // An ask this engine cannot read names no Project to look in.
    if let Ok(Some((asked, landed))) = with_landings(tx.sql(), job.ask)
        && asked.there.is_none()
        && !landed.is_empty()
    {
        let to = asked.to();
        line = format!(
            "This Task did not move to {to}. Check {to} for a copy of this Task before trying \
             again."
        );
    }
    match moves.done(tx, job)? {
        true => says(tx, job.thread, line),
        false => Ok(()),
    }
}

/// Says what is left to say of the move that is over, as `effect` has it.
pub async fn run_over(
    live: &Live,
    carries: &Carries,
    project: ModuleProject,
    effect: &Effect,
) -> Outcome {
    let Ok(last) = serde_json::from_value::<Last>(effect.payload.clone()) else {
        return Outcome::Fail("The move could not be read.".to_owned());
    };
    match say(live, carries, &project, last).await {
        Ok(()) => Outcome::Done,
        Err(refusal) if over_for_good(&refusal) => {
            tracing::warn!(%refusal, "the last word of a move was not heard");
            Outcome::Done
        }
        Err(refusal) => Outcome::Retry(refusal.message),
    }
}

/// Whether no later try changes `refusal`, as of a Task deleted since or
/// one who may not write there now; or it may have run, as cut short while
/// it was said.
fn over_for_good(refusal: &Refusal) -> bool {
    refusal.code.is_final() || refusal.code == Code::Revoked
}

async fn say(
    live: &Live,
    carries: &Carries,
    project: &ModuleProject,
    last: Last,
) -> Result<(), Refusal> {
    let carrier = carries.carrier(GIVEN_WITHIN).await?;
    match last {
        Last::GoesOn {
            asked,
            packed,
            command,
        } => {
            // Once this Project let go of it whole, its session too.
            live.free(asked.thread).await;
            let moved = asked.carried(project.id());
            carrier.rest(&moved, packed, command).await
        }
        Last::Leaves(there) => {
            let guest = there.device;
            if project.read(move |sql| comes(sql, guest)).await? {
                return Ok(());
            }
            carrier.leave(&there).await
        }
    }
}

/// Writes `line` in `thread`, as Banda's; gone meanwhile, as one deleted,
/// it takes none.
fn says(tx: &mut Tx<'_>, thread: ThreadId, line: String) -> Result<(), Error> {
    if let Some(agent) = store::agent_of(tx.sql(), thread)? {
        notice(tx, Participant::Agent(agent), thread, None, line)?;
    }
    Ok(())
}

/// Ends a job the outbox gave up on, as one a restart cut short too often:
/// its ask goes, so the Task can be asked for again, as its line says.
/// One of a Project opened elsewhere than where it was queued, as from a
/// backup, tells the other machine nothing: its guest is no ask of here.
pub fn settle(
    moves: &Moves,
    tx: &mut Tx<'_>,
    effect: &Effect,
    settled: &Settled,
) -> Result<(), Error> {
    let Ok(mut job) = serde_json::from_value::<Job>(effect.payload.clone()) else {
        return Ok(());
    };
    if *settled == Settled::Abandoned {
        job.there = None;
    }
    let line = "This Task did not move: Banda could not carry it. Ask for the move again.";
    stayed(moves, tx, &job, line)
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
        async fn rest(&self, _: &Carried, _: Uuid, _: CommandId) -> Result<(), Refusal> {
            Ok(())
        }
        async fn give_back(&self, _: &There, _: Uuid) -> Result<(), Refusal> {
            Ok(())
        }
        async fn leave(&self, _: &There) -> Result<(), Refusal> {
            Ok(())
        }
    }

    // Two moves into one Project of a machine with an engine before #3717
    // come as one guest: it stays while either is still to come.
    #[test]
    fn a_guest_stays_while_another_ask_comes_as_it() {
        let sql = Connection::open_in_memory().unwrap();
        for migration in store::MIGRATIONS {
            sql.execute_batch(migration).unwrap();
        }
        let there = There {
            machine: "devbox".to_owned(),
            host: None,
            host_key: "key".to_owned(),
            device: DeviceId::new(),
            project: ProjectId::new(),
            doors: Vec::new(),
            port: None,
        };
        let asked = Asked {
            id: Uuid::new_v4(),
            thread: ThreadId::new(),
            project: there.project,
            name: None,
            there: Some(there.clone()),
            message: None,
            asked_at: 0,
            by: None,
        };
        assert!(!comes(&sql, there.device).unwrap());
        assert!(keep(&sql, &asked).unwrap());
        assert!(comes(&sql, there.device).unwrap());
        assert!(!comes(&sql, DeviceId::new()).unwrap());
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
