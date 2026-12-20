//! What wakes an Arc (ADR 0185, decisions 6 and 7), on the engine where a
//! fact happens: a Task that comes to its Person's turn, as `thread.stands`
//! says it by [`counts::for_person`], the one rule of it, and a turn that
//! failed, which stands so too. This Project's listener hears it once and
//! queues [`WAKE`]; the effect picks the Arcs of the Task's Person and
//! carries `agents.wake_arc` to each, by the road `said` takes. The Arc's
//! engine opens the turn ([`woken`]), as news is told (`waits::tell`).
//!
//! Whom: the Arcs that name the Task's Project in what they hear; with
//! none, or where the carry to one that does fails as its machine is away,
//! those that hear every Project. An Arc's own facts wake no Arc, or two
//! that hear all would wake each other. No words cross: a wake says the
//! Task, why and which turn, and the Arc's engine says the line itself.
//!
//! As its engine opens its Project, and as a machine of the network is met
//! again under it (the network's `met`, #3170), an Arc catches up once (decision 9):
//! it reads which of its Person's Tasks stand at their turn on each
//! machine (`agents.at_turn`), and is told in one turn of those it was
//! not woken for ([`CATCH_UP`]). What it was told of, by a wake or a
//! catch-up, or read itself in `tasks` ([`shown`], #4583), it keeps by
//! Task, cause and turn (`agents_woken`), so no Task is told twice and no
//! clock of another machine is read.
//!
//! What is read, and when: no card for a fact. Each engine keeps the Arcs
//! of its Persons ([`Known`]), read again when one is made, archived or
//! brought back here, as one of another machine catches up (it asks
//! `agents.at_turn`, #4580), and when ten minutes went by since it read them, on
//! this machine and the others (`agents.arcs`). One fact costs one carry
//! for each Arc it picks.
//!
//! An account of this machine that nears its end wakes them too, by the
//! same road ([`limits`], #3449).

pub mod limits;

use crate::counts;
use crate::model::{ArcOf, Calls, Stands, TaskKind, ThreadId, ThreadList, TurnId, gathered};
use crate::sending::ArcSettings;
use crate::{elsewhere, starters, store, waits};
use banda_kernel::{
    AgentId, Call, CommandId, Effect, Error, EventFilter, Listener, ModuleProject, Outcome,
    Participant, PersonId, ProjectId, Refusal, Retry, Right, Tx, Undelivered,
};
use rusqlite::{Connection, params};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use ts_rs::TS;

/// The listener that hears where this Project's Tasks stand, for Arcs.
const LISTENER: &str = "arc-wakes";

/// The effect that carries a fact to the Arcs it wakes.
pub const WAKE: &str = "wake-arcs";

/// The effect that catches an Arc up as its engine opens its Project, or
/// a machine of the network is met again.
pub const CATCH_UP: &str = "arc-catch-up";

/// The listener of the machine's network, as `app.toml` declares it.
const MET: &str = "arc-met";

/// How often a catch-up runs as its engine starts: it first lets the
/// network join, then reads again while a machine of the Person's does
/// not answer, some thirty seconds in all; then it goes on with what it
/// has, and the rest is told at the next start.
const CATCH_UP_TRIES: u32 = 6;

/// Its waits between those runs.
pub const CATCH_UP_WAITS: Retry =
    Retry::tries(CATCH_UP_TRIES).waiting(Duration::from_secs(1), Duration::from_secs(30));

/// How long the Arcs read stay the ones a fact goes to.
const FRESH: Duration = Duration::from_secs(10 * 60);

/// How long they stay where a Project did not answer. A machine away is
/// read again with the ten minutes: no wake reaches it meanwhile, and
/// those that hear every Project are woken instead.
const AGAIN: Duration = Duration::from_secs(60);

/// How long an Arc keeps that it was told of a Task that stands so no
/// more: a week.
const WOKEN_KEPT: i64 = 7 * waits::LASTS;

/// How long it keeps that it was told of a limit: as long as the longest
/// window lasts, a month.
const LIMIT_KEPT: i64 = 31 * waits::LASTS;

/// The facts that change which Arcs are here, or what one hears, beside
/// where Tasks stand.
const MOVE_ARCS: [&str; 4] = [
    "thread.kind",
    "thread.archived",
    "thread.unarchived",
    "thread.deleted",
];

/// What `agents.wake_arc` takes: `task`, of the Project it is carried from,
/// came to its Person's turn for `cause`, as its turn `mark` was the
/// latest, which Banda opened on news of a wait called `told`,
/// if it did, and wakes `arc`; nothing else of it, so a Project not
/// trusted puts no words of its Tasks into an Arc's turn.
#[derive(Clone, Debug, Serialize, Deserialize, TS, JsonSchema)]
#[ts(export_to = "agents/")]
pub struct ArcWake {
    pub arc: ThreadId,
    pub task: ThreadId,
    pub cause: Calls,
    #[serde(default)]
    #[ts(optional)]
    pub mark: Option<TurnId>,
    /// An older engine carries none (#3300).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub told: Option<String>,
}

/// What an Arc is told once by, as `agents_woken` keeps it.
pub struct Once {
    task: String,
    cause: String,
    /// What tells this time from the one before: a turn, a limit's window.
    mark: String,
}

/// What wakes an Arc, carried to its engine by a command of its own.
pub trait Wake: Serialize + Send + 'static {
    /// The command, without the module's prefix.
    const METHOD: &'static str;
    /// The Arc it wakes.
    fn arc(&self) -> ThreadId;
    /// What an Arc is told once by.
    fn once(&self) -> Once;
    /// Why a Task calls its Person; none for an account near its limit.
    fn cause(&self) -> Option<Calls>;
    /// Banda's line, of a fact of the Project `from`: what the Person
    /// reads, with no ID, and what the Agent reads (#4581).
    fn says(&self, from: ProjectId) -> (String, String);
}

impl Wake for ArcWake {
    const METHOD: &'static str = "wake_arc";

    fn arc(&self) -> ThreadId {
        self.arc
    }

    fn once(&self) -> Once {
        by_turn(self.task, self.cause, self.mark)
    }

    fn cause(&self) -> Option<Calls> {
        Some(self.cause)
    }

    fn says(&self, from: ProjectId) -> (String, String) {
        let (why, yours) = match self.cause {
            Calls::Asking => ("asks your Person", "asks you"),
            Calls::Failed => (
                "came to your Person's turn: its latest turn failed",
                "came to your turn: its turn failed",
            ),
            Calls::Done => (
                "came to your Person's turn: its latest turn ended",
                "came to your turn: its turn ended",
            ),
            Calls::Woke => ("woke from Later by itself", "woke from Later by itself"),
            Calls::Held => (
                "waits for your Person on a step of its Plan",
                "waits for you on a step of its Plan",
            ),
        };
        // The App's word, or the times' that came: cut to one line here,
        // as another engine carries it.
        let on = (self.told.as_deref())
            .map(|news| format!(", on Banda's news of {}", waits::label_of(news)))
            .unwrap_or_default();
        let says = format!("A Task of yours {yours}{on}.");
        let agent = format!(
            "The Task {} of your Person's Project {from} {why}{on}. `tasks` with \
             `scope: person` shows it.",
            self.task
        );
        (says, agent)
    }
}

/// What an Arc is told once by of `task`: why it calls, as turn `mark` was
/// its latest.
fn by_turn(task: ThreadId, cause: Calls, mark: Option<TurnId>) -> Once {
    Once {
        task: task.to_string(),
        cause: store::word(cause),
        mark: mark.map(|mark| mark.to_string()).unwrap_or_default(),
    }
}

/// The [`WAKE`] effect: `task`, whose Agent is `agent`, wakes Arcs.
#[derive(Deserialize, Serialize)]
struct Woke {
    agent: AgentId,
    task: ThreadId,
    cause: Calls,
    mark: Option<TurnId>,
    told: Option<String>,
}

/// What `thread.stands` says.
#[derive(Deserialize)]
struct Said {
    thread: ThreadId,
    stands: Stands,
}

/// Listens, as `project` opens, for what wakes Arcs: where its Tasks stand,
/// and the accounts of its machine that near their end. Its Arcs catch up
/// once.
pub async fn start(project: &ModuleProject, known: Arc<Known>) -> Result<(), Error> {
    let heard = project.listen(LISTENER, heard()).await?;
    tokio::spawn(watch(heard, known));
    let filter = project.hears(limits::LISTENER)?;
    if let Some(heard) = project.listen_to_machine(limits::LISTENER, filter).await? {
        tokio::spawn(limits::watch(heard));
    }
    let mut opened = 0;
    if project.trusted() {
        let start = project.write(|tx| {
            let now = tx.now();
            catch_ups(tx, false, now).map(|()| now)
        });
        opened = start.await?;
    }
    if let Some(heard) = project.listen_to_machine(MET, project.hears(MET)?).await? {
        tokio::spawn(met(heard, opened));
    }
    Ok(())
}

/// Catches each Arc of this Project up as a machine of the network is met
/// again under its running engine (#3170): what came to its Person's turn
/// while they did not reach each other is told once, after the catch-up
/// of its start, `opened`. One said while the Project was closed, that
/// start's covers; one in a Project not trusted, none.
async fn met(mut heard: Listener, opened: i64) {
    while let Ok(Some(event)) = heard.next().await {
        let trusted = heard.project().is_some_and(|project| project.trusted());
        let caught = if heard.late(&event) || !trusted {
            heard.ack_through(event.seq).await
        } else {
            let caught = heard.once(&event, move |tx| catch_ups(tx, true, opened));
            caught.await.map(drop)
        };
        if let Err(error) = caught {
            tracing::warn!(%error, "a machine met again caught no Arc up");
        }
    }
}

/// Runs an effect of this module's: [`WAKE`], [`limits::WARN`] or
/// [`CATCH_UP`].
pub async fn run(
    project: ModuleProject,
    effect: &Effect,
    known: &Known,
    rule: ArcSettings,
) -> Outcome {
    match effect.kind.as_str() {
        limits::WARN => limits::carry(project, effect, known, rule).await,
        CATCH_UP => catch_up(project, effect, known, rule).await,
        WAKE => carry(project, effect, known, rule).await,
        other => Outcome::Fail(format!("no effect of kind {other} wakes an Arc")),
    }
}

/// The facts [`watch`] hears.
fn heard() -> EventFilter {
    let mut kinds = vec!["thread.stands".to_string()];
    kinds.extend(MOVE_ARCS.map(String::from));
    EventFilter {
        module: Some("agents".into()),
        subject: None,
        kinds: Some(kinds),
    }
}

/// Hears where this Project's Tasks stand, and queues a wake for each
/// that came to its Person's turn, once: its ack is written with it. The
/// facts that wake nothing are acked together, once no other is ready,
/// and those that change which Arcs are here make `known` read again.
async fn watch(mut heard: Listener, known: Arc<Known>) {
    let mut through = None;
    loop {
        let next = match through {
            Some(seq) => match tokio::time::timeout(Duration::ZERO, heard.next()).await {
                Ok(next) => next,
                Err(_) => {
                    if let Err(error) = heard.ack_through(seq).await {
                        tracing::warn!(%error, "the place in the log of what wakes Arcs was not kept");
                    }
                    through = None;
                    continue;
                }
            },
            None => heard.next().await,
        };
        let Ok(Some(event)) = next else {
            return;
        };
        if MOVE_ARCS.contains(&event.kind.as_str()) {
            known.forget();
            // The other machines read it again too, at once (#4606).
            if let Some((arc, kind)) = moved(&event.kind, &event.payload)
                && let Some(project) = heard.project()
            {
                let ack = heard.ack(&event);
                let write = move |tx: &mut Tx<'_>| {
                    tx.ack(&ack)?;
                    let arc_now = store::thread(tx.sql(), arc)?
                        .is_some_and(|task| task.kind == TaskKind::Arc);
                    if kind || arc_now {
                        read_elsewhere(tx, arc)
                    } else {
                        Ok(())
                    }
                };
                if let Err(error) = project.write(write).await {
                    tracing::warn!(%error, "an Arc that changed was not read again elsewhere");
                }
                through = None;
                continue;
            }
        }
        let turn = Said::deserialize(&event.payload)
            .ok()
            .filter(|said| counts::for_person(Some(said.stands)))
            .and_then(|said| Some((said.thread, said.stands.calls?)));
        let Some((thread, calls)) = turn else {
            through = Some(event.seq);
            continue;
        };
        let Some(project) = heard.project() else {
            return;
        };
        let ack = heard.ack(&event);
        let write = move |tx: &mut Tx<'_>| {
            tx.ack(&ack)?;
            queue(tx, thread, calls)
        };
        if let Err(error) = project.write(write).await {
            tracing::warn!(%error, "what wakes an Arc was not queued");
        }
        through = None;
    }
}

/// What a fact that changes which Arcs are here says.
#[derive(Deserialize)]
struct Moved {
    thread: ThreadId,
    #[serde(default)]
    person: Option<PersonId>,
}

/// The Task a fact of [`MOVE_ARCS`] is of, where the other machines read
/// what it changed, and whether it changed its kind or what it hears,
/// which only an Arc's does: not one Person's own archive, which leaves
/// the Arcs as they are, nor a deletion, whose Agent is gone and whose
/// wakes the other machine's Arcs take after [`FRESH`].
fn moved(kind: &str, payload: &serde_json::Value) -> Option<(ThreadId, bool)> {
    if kind == "thread.deleted" {
        return None;
    }
    let moved = Moved::deserialize(payload).ok()?;
    let kinds = kind == "thread.kind";
    moved.person.is_none().then_some((moved.thread, kinds))
}

/// Queues the wake of `thread`'s Arcs for `cause`, marked with its latest
/// turn, ended or not, so the same standing wakes once and another of
/// the same turn again: none for an Arc's own.
fn queue(tx: &mut Tx<'_>, thread: ThreadId, cause: Calls) -> Result<(), Error> {
    let Some(task) = store::thread(tx.sql(), thread)? else {
        return Ok(());
    };
    if task.kind == TaskKind::Arc {
        return Ok(());
    }
    let Some(agent) = store::agent_of(tx.sql(), thread)? else {
        return Ok(());
    };
    let (mark, told) = store::latest_turn(tx.sql(), thread)?.unzip();
    // A Task woken from Later stands on no turn: none names its news.
    let told = told.flatten().filter(|_| cause != Calls::Woke);
    let woke = Woke {
        agent,
        task: thread,
        cause,
        mark,
        told,
    };
    tx.enqueue(WAKE, &format!("wake:{thread}"), &woke)
}

/// This Project's Arcs of its caller's Person, as `agents.arcs` answers:
/// in a Project not trusted, whose Arcs wake for nothing, the main one
/// alone, asleep, so a fact goes to those that hear all instead, and none
/// to a caller whose Person
/// this machine does not know. Each machine names its Persons its own way
/// (ADR 0179, decision 19), so the one that answers sorts them.
pub async fn answer(call: &Call) -> Result<Vec<ArcOf>, Refusal> {
    match call.own(Right::Read).await {
        Ok(person) => arcs(call.project(), person).await,
        Err(_) => Ok(Vec::new()),
    }
}

/// A Task at its Person's turn, as `agents.at_turn` says it: why it calls
/// and as which turn, and nothing of its words.
#[derive(Clone, Debug, Serialize, Deserialize, TS, JsonSchema)]
#[ts(export_to = "agents/")]
pub struct AtTurn {
    pub task: ThreadId,
    pub project: ProjectId,
    pub cause: Calls,
    #[serde(default)]
    #[ts(optional)]
    pub mark: Option<TurnId>,
}

/// This Project's Tasks of its caller's Person at their turn, but Arcs
/// and those in the Archive, as `agents.at_turn` answers: in a Project
/// trusted or not, as such a Task wakes an Arc while its engine runs.
/// None to a caller whose Person this machine does not know, nor to an
/// Arc of a Project whose words this one's Person holds or refuses by
/// name, as none of its Tasks wakes it (#3518). Answered to another
/// machine, it makes this engine read its Arcs again ([`Known::forget`]).
pub async fn at_turn(call: &Call, known: &Known) -> Result<Vec<AtTurn>, Refusal> {
    let Ok(person) = call.own(Right::Read).await else {
        return Ok(Vec::new());
    };
    let (here, from) = (call.project().id(), call.delivered_from());
    let read = move |sql: &Connection| {
        if let Some(from) = from
            && elsewhere::named(sql, from)?
        {
            return Ok(None);
        }
        at_turn_in(sql, here, person).map(Some)
    };
    let Some(at_turn) = call.project().read(read).await? else {
        return Ok(Vec::new());
    };
    if call.delivered_from_machine().is_some() {
        known.forget();
    }
    Ok(at_turn)
}

/// `person`'s Tasks of `sql`, the Project `here`'s, at their turn.
fn at_turn_in(sql: &Connection, here: ProjectId, person: PersonId) -> Result<Vec<AtTurn>, Error> {
    let mut read = sql.prepare(
        "SELECT id, stands FROM agents_threads
         WHERE kind != 'arc' AND archived IS NULL AND stands IS NOT NULL",
    )?;
    let rows = read.query_map(params![], |row| {
        Ok((row.get::<_, ThreadId>(0)?, row.get::<_, String>(1)?))
    })?;
    let mut found = Vec::new();
    for row in rows {
        let (task, stands) = row?;
        let stands = serde_json::from_str::<Stands>(&stands).ok();
        let cause = stands.filter(|stands| counts::for_person(Some(*stands)));
        let Some(cause) = cause.and_then(|stands| stands.calls) else {
            continue;
        };
        if starters::acts_for(sql, task)? == Some(person) {
            let mark = store::last_begun(sql, task)?.map(|latest| latest.turn);
            found.push(AtTurn {
                task,
                project: here,
                cause,
                mark,
            });
        }
    }
    Ok(found)
}

/// `person`'s Arcs of `project`, but those in the Archive.
async fn arcs(project: &ModuleProject, person: PersonId) -> Result<Vec<ArcOf>, Refusal> {
    let (here, asleep) = (project.id(), !project.trusted());
    let read = move |sql: &Connection| arcs_in(sql, here, person, asleep);
    Ok(project.read(read).await?)
}

/// `person`'s Arcs of `sql`, the Project `here`'s, `asleep` where it is
/// not trusted: then the main one alone, so none is elected beside it, as
/// an engine that knows no `asleep` would wake the rest.
fn arcs_in(
    sql: &Connection,
    here: ProjectId,
    person: PersonId,
    asleep: bool,
) -> Result<Vec<ArcOf>, Error> {
    let arcs = starters::arcs(sql, here)?.into_iter();
    let theirs = arcs.filter(|(whose, _, arc)| *whose == person && (arc.main || !asleep));
    Ok(theirs.map(|(_, _, arc)| ArcOf { asleep, ..arc }).collect())
}

/// The Arcs of this engine's Persons, as last read, until when they
/// stand, and how many times it forgot them: a read begun before is not
/// kept.
#[derive(Default)]
pub struct Known(Mutex<(u64, HashMap<PersonId, Read>)>);

/// A Person's Arcs as read, and until when they stand.
type Read = (Instant, Vec<ArcOf>);

impl Known {
    /// Reads the Arcs again for the next fact: one was made here, or
    /// turned back, archived or brought back, or one of another machine
    /// catches up, made now or met again, and asks [`at_turn`] (#4580).
    pub fn forget(&self) {
        let mut known = self.0.lock().unwrap();
        known.0 += 1;
        known.1.clear();
    }

    /// `person`'s Arcs, read from `project` as `agent` once those read
    /// stand no more: this Project's, and those of every other open
    /// Project, here and on the Person's other machines, each answering
    /// for its own Person.
    async fn of(&self, project: &ModuleProject, agent: AgentId, person: PersonId) -> Vec<ArcOf> {
        let began = {
            let known = self.0.lock().unwrap();
            if let Some((until, arcs)) = known.1.get(&person)
                && Instant::now() < *until
            {
                return arcs.clone();
            }
            known.0
        };
        let here = arcs(project, person).await;
        let whole = here.is_ok();
        let mut all = here.unwrap_or_default();
        let author = Participant::Agent(agent);
        let read = project
            .read_everywhere("arcs", author, serde_json::json!({}))
            .await;
        let (elsewhere, answered, _) = gathered::<ArcOf>(read);
        all.extend(elsewhere);
        all.retain(|arc| !arc.asleep);
        let stands = if whole && answered { FRESH } else { AGAIN };
        let mut known = self.0.lock().unwrap();
        if known.0 == began {
            known
                .1
                .insert(person, (Instant::now() + stands, all.clone()));
        }
        all
    }
}

/// The Arcs of `arcs` a fact of `task`, of Project `of`, goes to first:
/// those that name it, or, with none, those that hear every Project; and
/// those it goes to where one of the first is not reached. Never `task`
/// itself, made an Arc as its fact was carried; none, for a fact of no one
/// Task.
fn picked(arcs: &[ArcOf], task: Option<ThreadId>, of: ProjectId) -> (Vec<&ArcOf>, Vec<&ArcOf>) {
    let others = || arcs.iter().filter(move |arc| Some(arc.task) != task);
    let all: Vec<_> = others().filter(|arc| arc.hears.is_none()).collect();
    let naming: Vec<_> = others()
        .filter(|arc| arc.hears.as_ref().is_some_and(|hears| hears.contains(&of)))
        .collect();
    if naming.is_empty() {
        (all, Vec::new())
    } else {
        (naming, all)
    }
}

/// Carries a queued wake to the Arcs of the Task's Person it picks.
async fn carry(
    project: ModuleProject,
    effect: &Effect,
    known: &Known,
    rule: ArcSettings,
) -> Outcome {
    let Ok(Woke {
        agent,
        task,
        cause,
        mark,
        told,
    }) = Woke::deserialize(&effect.payload)
    else {
        return Outcome::Fail("a wake of Arcs that reads amiss".into());
    };
    // Of a Task made an Arc since it was queued, none.
    let person = project.read(move |sql| {
        let arc = store::thread(sql, task)?.is_some_and(|task| task.kind == TaskKind::Arc);
        if arc {
            Ok(None)
        } else {
            starters::acts_for(sql, task)
        }
    });
    let Ok(Some(person)) = person.await else {
        return Outcome::Done;
    };
    let wake = |arc| ArcWake {
        arc,
        task,
        cause,
        mark,
        // A Project not trusted says nothing of its own, its Apps' words
        // too.
        told: told.clone().filter(|_| project.trusted()),
    };
    to_arcs(&project, known, (agent, person), Some(task), wake, rule).await
}

/// Carries a fact of `project` to the Arcs of `person` it picks, as `wake`
/// says it to each, for `agent`, whose Task it is of; never to `task`.
/// Retried where what this Project takes from others went unread.
async fn to_arcs<W: Wake>(
    project: &ModuleProject,
    known: &Known,
    (agent, person): (AgentId, PersonId),
    task: Option<ThreadId>,
    wake: impl Fn(ThreadId) -> W,
    rule: ArcSettings,
) -> Outcome {
    let mut arcs = known.of(project, agent, person).await;
    // An Arc of a Project whose words this one holds or refuses by name
    // hears none of its facts (#3518).
    let out = match named_out(project).await {
        Ok(out) => out,
        Err(retry) => return retry,
    };
    arcs.retain(|arc| !out.contains(&arc.project));
    let (first, then) = picked(&arcs, task, project.id());
    let mut silent = false;
    for arc in first {
        silent |= !wake_one(project, agent, person, arc.project, wake(arc.task), rule).await;
    }
    if silent {
        for arc in then {
            wake_one(project, agent, person, arc.project, wake(arc.task), rule).await;
        }
    }
    Outcome::Done
}

/// Wakes `wake`'s Arc, of Project `to`: whether its machine was reached.
/// One of this Project is woken here, for `person`. A refusal that is
/// final, as of an engine that does not know the command, or a wake
/// held for an older one, reached it and is let be.
async fn wake_one<W: Wake>(
    project: &ModuleProject,
    agent: AgentId,
    person: PersonId,
    to: ProjectId,
    wake: W,
    rule: ArcSettings,
) -> bool {
    if to == project.id() {
        let (from, trusted) = (project.id(), project.trusted());
        let woken = project.write(move |tx| woken(tx, from, trusted, person, &wake, rule));
        if let Err(error) = woken.await {
            tracing::warn!(%error, "an Arc of this Project was not woken");
        }
        return true;
    }
    let params = serde_json::json!(wake);
    let author = Participant::Agent(agent);
    let carried = project.deliver(to, CommandId::new(), W::METHOD, author, params);
    match carried.await {
        Ok(_) | Err(Undelivered::Held(_)) => true,
        Err(Undelivered::Refused(refused)) => {
            tracing::debug!(%refused, project = %to, "an Arc was not woken");
            refused.code.is_final()
        }
    }
}

/// `elsewhere::named_out` of `project`, or the retry of an effect that
/// could not read it.
async fn named_out(project: &ModuleProject) -> Result<Vec<ProjectId>, Outcome> {
    let read = project.read(elsewhere::named_out).await;
    read.map_err(|error| Outcome::Retry(error.to_string()))
}

/// Takes a wake carried from another Project (ADR 0185, decision 7): none
/// of a Project whose words this one's Person holds or refuses by name
/// (#3518).
pub async fn wake<W: Wake>(call: Call, wake: W, rule: ArcSettings) -> Result<(), Refusal> {
    elsewhere::from_elsewhere(&call, None)?;
    let Some(from) = call.delivered_from() else {
        return Ok(());
    };
    // The Task's Person, as this machine names them: one it does not
    // know wakes nothing.
    let Ok(person) = call.own(Right::Read).await else {
        return Ok(());
    };
    let trusted = call.project().trusted();
    call.command(move |tx| {
        if elsewhere::named(tx.sql(), from)? {
            return Ok(());
        }
        woken(tx, from, trusted, person, &wake, rule)
    })
    .await
}

/// Opens a turn of `wake`'s Arc, one of `person` in this Project, for a
/// fact of the Project `from`, as news is told: once for the same
/// ([`Wake::once`]), and only while this Project is `trusted` and the Arc
/// not archived (ADR 0185, decision 6), for news its Person's `[arc]
/// tells` lets in (ADR 0207, decision 2), as many a day as their `[arc]
/// turns-a-day` lets. Banda says the line itself: nothing of that Task's
/// words comes with it.
fn woken<W: Wake>(
    tx: &mut Tx<'_>,
    from: ProjectId,
    trusted: bool,
    person: PersonId,
    wake: &W,
    rule: ArcSettings,
) -> Result<(), Error> {
    let arc = wake.arc();
    if !trusted || !live(tx.sql(), arc, person)? || !told(tx, arc, wake.once())? {
        return Ok(());
    }
    // Kept as told though not let in: a Person who lets more in later is
    // told of the next news, not of what passed (ADR 0207, decision 2).
    if !rule.tells().lets(wake.cause()) {
        return Ok(());
    }
    let (says, agent) = wake.says(from);
    waits::tell_within(tx, arc, (&says, &agent), rule.turns_a_day)
}

/// Whether `arc` is an Arc of `person` here, not in the Archive.
fn live(sql: &Connection, arc: ThreadId, person: PersonId) -> Result<bool, Error> {
    Ok(open_arc(sql, arc)? && starters::acts_for(sql, arc)? == Some(person))
}

/// Whether `arc` is an Arc here, not in the Archive.
fn open_arc(sql: &Connection, arc: ThreadId) -> Result<bool, Error> {
    let arc_here = store::thread(sql, arc)?.is_some_and(|task| task.kind == TaskKind::Arc);
    Ok(arc_here && store::archived(sql, arc)?.is_none())
}

/// The Arc whose Agent is `agent`, if it is one here, not in the
/// Archive: one whose reading of `tasks` is a telling ([`shown`]).
pub fn reading(sql: &Connection, agent: Option<AgentId>) -> Result<Option<ThreadId>, Error> {
    let Some(arc) = agent
        .map(|agent| store::thread_of(sql, agent))
        .transpose()?
        .flatten()
    else {
        return Ok(None);
    };
    Ok(open_arc(sql, arc)?.then_some(arc))
}

/// Keeps that `arc` was told by `once`, or that it still stands so:
/// whether it was not told yet.
fn told(tx: &mut Tx<'_>, arc: ThreadId, once: Once) -> Result<bool, Error> {
    let Once { task, cause, mark } = once;
    let now = tx.now();
    let stands = tx.sql().execute(
        "UPDATE agents_woken SET at = ?5
         WHERE arc = ?1 AND task = ?2 AND cause = ?3 AND mark = ?4",
        params![arc, task, cause, mark, now],
    )?;
    if stands > 0 {
        return Ok(false);
    }
    tx.sql().execute(
        "INSERT INTO agents_woken (arc, task, cause, mark, at) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![arc, task, cause, mark, now],
    )?;
    Ok(true)
}

/// What `arc`, the Arc whose Agent read `list` (`tasks`, [`reading`]),
/// read is told it, as a wake tells it (#4583): each Task there at its
/// Person's turn, by why and its latest turn, so a wake for it that comes
/// after opens no turn of the Arc. As a wake, only in a trusted Project.
/// A card from an engine before `turn` keeps nothing.
pub async fn shown(call: &Call, arc: Option<ThreadId>, list: &ThreadList) {
    let Some(arc) = arc.filter(|_| call.project().trusted()) else {
        return;
    };
    let rows = (list.threads.iter()).map(|row| {
        (
            row.thread.id,
            row.stands,
            row.latest.as_ref().map(|at| at.turn),
        )
    });
    let cards =
        (list.cards.iter().chain(&list.elsewhere)).map(|card| (card.task, card.stands, card.turn));
    let seen: Vec<Once> = (rows.chain(cards))
        .filter_map(|(task, stands, mark)| {
            let cause = stands
                .filter(|stands| counts::for_person(Some(*stands)))?
                .calls?;
            Some(by_turn(task, cause, Some(mark?)))
        })
        .collect();
    if seen.is_empty() {
        return;
    }
    let keep = move |tx: &mut Tx<'_>| {
        seen.into_iter()
            .try_for_each(|once| told(tx, arc, once).map(drop))
    };
    if let Err(error) = call.project().write(keep).await {
        tracing::warn!(%error, "what an Arc read was not kept as told");
    }
}

/// The [`CATCH_UP`] effect: `arc`, whose Agent is `agent`, reads what it
/// was not told; `quiet` keeps it all as told, as an Arc is made, so it
/// is not told of what stood before it; `back`, as a machine is met
/// again, says so to it; `elsewhere` only reads, so the other machines
/// read their Arcs again ([`read_elsewhere`]).
#[derive(Deserialize, Serialize)]
struct CatchUp {
    arc: ThreadId,
    agent: AgentId,
    quiet: bool,
    #[serde(default)]
    back: bool,
    #[serde(default)]
    elsewhere: bool,
}

/// Queues the catch-up of each Arc of this Project, as its engine opens
/// it at `opened`, or `back`, as a machine of the network is met again
/// since.
fn catch_ups(tx: &mut Tx<'_>, back: bool, opened: i64) -> Result<(), Error> {
    let mut read = tx
        .sql()
        .prepare("SELECT id, agent FROM agents_threads WHERE kind = 'arc' AND archived IS NULL")?;
    let arcs = read
        .query_map(params![], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<rusqlite::Result<Vec<(ThreadId, AgentId)>>>()?;
    drop(read);
    // A key of this start's own: one a start before left waiting for a
    // machine holds this one back by nothing, and one as a machine is met
    // again waits for this start's, which tells what came while Banda was
    // off as so.
    for (arc, agent) in arcs {
        let up = CatchUp {
            arc,
            agent,
            quiet: false,
            back,
            elsewhere: false,
        };
        tx.enqueue(CATCH_UP, &format!("catch-up:{arc}:{opened}"), &up)?;
    }
    Ok(())
}

/// Keeps, for `task` made an Arc now, what stands at its Person's turn
/// as told, by a quiet catch-up.
pub fn made(tx: &mut Tx<'_>, task: ThreadId) -> Result<(), Error> {
    let Some(agent) = store::agent_of(tx.sql(), task)? else {
        return Ok(());
    };
    let up = CatchUp {
        arc: task,
        agent,
        quiet: true,
        back: false,
        elsewhere: false,
    };
    tx.enqueue(CATCH_UP, &format!("catch-up:{task}"), &up)
}

/// Makes the other machines read their Arcs again at once, not after
/// [`FRESH`], as `task`, an Arc or one till now, changed what it hears,
/// its kind or its archive (#4606): `at_turn` read there as an Arc's
/// catch-up reads it, which keeps and tells nothing here. A machine not
/// reached reads them again as it is met, by the catch-up then.
fn read_elsewhere(tx: &mut Tx<'_>, task: ThreadId) -> Result<(), Error> {
    let Some(agent) = store::agent_of(tx.sql(), task)? else {
        return Ok(());
    };
    let (quiet, back, elsewhere) = (true, false, true);
    let up = CatchUp {
        arc: task,
        agent,
        quiet,
        back,
        elsewhere,
    };
    tx.enqueue(CATCH_UP, &format!("catch-up:{task}"), &up)
}

/// Catches an Arc up: what stands at its Person's turn on each machine,
/// in the Projects it hears, of which it was not told, in one turn. While
/// a machine does not answer it reads again, [`CATCH_UP_TRIES`] times,
/// then goes on with what it has.
async fn catch_up(
    project: ModuleProject,
    effect: &Effect,
    known: &Known,
    rule: ArcSettings,
) -> Outcome {
    let Ok(CatchUp {
        arc,
        agent,
        quiet,
        back,
        elsewhere,
    }) = CatchUp::deserialize(&effect.payload)
    else {
        return Outcome::Fail("a catch-up of an Arc that reads amiss".into());
    };
    if !project.trusted() {
        return Outcome::Done;
    }
    let author = Participant::Agent(agent);
    if elsewhere {
        let read = project.read_everywhere("at_turn", author, serde_json::json!({}));
        read.await;
        return Outcome::Done;
    }
    if !quiet && effect.attempts == 0 {
        return Outcome::Retry("the network joins first".into());
    }
    // The Arc as `agents.arcs` says it, while it is one, not archived.
    let here = project.id();
    let whose = project.read(move |sql| {
        let Some(person) = starters::acts_for(sql, arc)? else {
            return Ok(None);
        };
        let this = arcs_in(sql, here, person, false)?
            .into_iter()
            .find(|one| one.task == arc);
        Ok(this.map(|this| (person, this)))
    });
    let Ok(Some((person, this))) = whose.await else {
        return Outcome::Done;
    };
    let mine = project.read(move |sql| at_turn_in(sql, here, person)).await;
    let read = project.read_everywhere("at_turn", author, serde_json::json!({}));
    let (mut found, answered, reached) = gathered::<AtTurn>(read.await);
    let whole = mine.is_ok() && answered && reached;
    // One made now keeps what stands as it was made: it reads no later.
    if !whole && !quiet && effect.attempts + 1 < CATCH_UP_TRIES {
        return Outcome::Retry("a machine of the Person's did not answer".into());
    }
    found.extend(mine.unwrap_or_default());
    // None of a Project whose words this one holds or refuses by name, as
    // no wake of it comes in (#3518).
    let out = match named_out(&project).await {
        Ok(out) => out,
        Err(retry) => return retry,
    };
    // A Task goes to the Arcs a wake of it would pick (decision 7), this
    // one among them though those read are older than it.
    let mut arcs = known.of(&project, agent, person).await;
    if !arcs.iter().any(|known| known.task == arc) {
        arcs.push(this);
    }
    let to = |one: &AtTurn| picked(&arcs, Some(one.task), one.project).0;
    found.retain(|one| !out.contains(&one.project) && to(one).iter().any(|to| to.task == arc));
    // Each is kept as told, and counted only where its Person's `[arc]
    // tells` lets it in, as a wake (ADR 0207, decision 2).
    let tells = rule.tells();
    let caught = move |tx: &mut Tx<'_>| {
        if !live(tx.sql(), arc, person)? {
            return Ok(());
        }
        let mut new = 0;
        for one in found {
            let fresh = told(tx, arc, by_turn(one.task, one.cause, one.mark))?;
            new += usize::from(fresh && tells.lets(Some(one.cause)));
        }
        // What stands no more is let go after a week, a limit after a
        // month: a whole read kept what still stands just now.
        if whole {
            let now = tx.now();
            tx.sql().execute(
                "DELETE FROM agents_woken
                 WHERE arc = ?1 AND at < CASE cause WHEN ?2 THEN ?3 ELSE ?4 END",
                params![arc, limits::LIMIT, now - LIMIT_KEPT, now - WOKEN_KEPT],
            )?;
        }
        if quiet || new == 0 {
            return Ok(());
        }
        let (when, yours) = if back {
            (
                "While this machine and your Person's others did not reach each other",
                "While your machines did not reach each other",
            )
        } else {
            (
                "While Banda was off here",
                "While Banda was off on this machine",
            )
        };
        let agent = format!(
            "{when}, {new} of your Person's Tasks came to their turn. \
             `tasks` with `scope: person` shows them."
        );
        let says = match new {
            1 => format!("{yours}, a Task of yours came to your turn."),
            _ => format!("{yours}, {new} of your Tasks came to your turn."),
        };
        waits::tell_within(tx, arc, (&says, &agent), rule.turns_a_day)
    };
    match project.write(caught).await {
        Ok(()) => Outcome::Done,
        Err(error) => Outcome::Retry(error.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn arc(hears: Option<Vec<ProjectId>>) -> ArcOf {
        ArcOf {
            task: ThreadId::new(),
            project: ProjectId::new(),
            hears,
            main: false,
            asleep: false,
        }
    }

    fn tasks(arcs: &[&ArcOf]) -> Vec<ThreadId> {
        arcs.iter().map(|arc| arc.task).collect()
    }

    #[test]
    fn a_fact_goes_to_the_arcs_that_name_its_project_and_else_to_those_that_hear_all() {
        let (p, q) = (ProjectId::new(), ProjectId::new());
        let arcs = [arc(None), arc(Some(vec![p])), arc(Some(vec![q])), arc(None)];
        // The last is the Task itself, made an Arc: it wakes no one.
        let (first, then) = picked(&arcs, Some(arcs[3].task), p);
        assert_eq!(tasks(&first), [arcs[1].task]);
        assert_eq!(tasks(&then), [arcs[0].task]);
        let (first, then) = picked(&arcs, Some(arcs[3].task), ProjectId::new());
        assert_eq!(tasks(&first), [arcs[0].task]);
        assert!(then.is_empty());
    }

    #[test]
    fn a_wake_of_an_older_engine_reads_with_no_news_and_one_with_none_says_none() {
        let (arc, task) = (ThreadId::new(), ThreadId::new());
        let older = serde_json::json!({ "arc": arc, "task": task, "cause": "done", "mark": null });
        let wake = ArcWake::deserialize(&older).unwrap();
        assert_eq!(wake.told, None);
        assert_eq!(
            serde_json::json!(wake),
            older,
            "what it carries is as before"
        );
    }
}
