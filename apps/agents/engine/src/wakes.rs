//! What wakes an Arc (ADR 0185, decisions 6 and 7), on the engine where a
//! fact happens: a Task that comes to its Person's turn, as `thread.stands`
//! says it by [`counts::for_person`], the one rule of it, and a turn that
//! failed, which stands so too. This Project's listener hears it once and
//! queues [`WAKE`]; the effect picks the Arcs of the Task's Person and
//! carries `agents.wake_arc` to each, by the road `said` takes. The Arc's
//! engine opens the turn ([`woken`]), as news is told (`waits::tell`).
//!
//! Whom: each Arc that asked for such news, and no other (ADR 0220): what
//! it asked is a wait of its own ([`crate::waits::tasks`]), which its own
//! engine judges a wake by ([`woken`]). An engine carries one only to an
//! Arc whose wait covers it, which spares a carry and decides nothing. An
//! Arc's own facts wake no Arc, or two told of every Task would wake each
//! other. No words cross: a wake says the Task, why and which turn, and the
//! Arc's engine says the line itself.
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

mod at_turn;
mod catch_up;
pub mod limits;

pub use at_turn::{AtTurn, AtTurnFor, at_turn};
use catch_up::{again_elsewhere, catch_up, catch_ups};

use crate::counts;
use crate::model::{
    ArcOf, Calls, Fact, Stands, TaskKind, TaskStep, ThreadId, ThreadList, ThreadSummary, TurnId,
    WaitsOn,
};
use crate::sending::{self, ArcSettings};
use crate::starters::Gone;
use crate::waits::tasks::{self, News, Of};
use crate::{elsewhere, plans, starters, store, waits};
use banda_kernel::{
    AgentId, Call, CommandId, Effect, Error, EventFilter, Listener, ModuleProject, Outcome,
    Participant, PersonId, ProjectId, Refusal, Retry, Right, Tx, Undelivered,
};
use rusqlite::{Connection, params};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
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

/// How long they stay where a Project did not answer, or none was asked as
/// whom the Task is for went unread. A machine away is read again with the
/// ten minutes: no wake reaches it meanwhile, and its Arcs catch up as it
/// is back.
const AGAIN: Duration = Duration::from_secs(60);

/// How long an Arc keeps that it was told of a Task that stands so no
/// more: a week.
const WOKEN_KEPT: i64 = 7 * waits::LASTS;

/// How long it keeps that it was told of a limit: as long as the longest
/// window lasts, a month.
const LIMIT_KEPT: i64 = 31 * waits::LASTS;

/// The facts that change which Arcs are here, whose they are
/// (`starters::names`), or what one hears, beside where Tasks stand and
/// what one asks to be told ([`asks`]).
const MOVE_ARCS: [&str; 5] = [
    "thread.kind",
    "thread.archived",
    "thread.unarchived",
    "thread.deleted",
    "marks.moved",
];

/// What `agents.wake_arc` takes: `task`, of the Project it is carried from,
/// came to its Person's turn for `cause`, by its turn `mark`
/// ([`mark_of`]), which Banda opened on news of a wait called `told`,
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
    /// Whether the Arc's own Agent started it; not said by an older engine
    /// (ADR 0220).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub started: Option<bool>,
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
    /// The one Task it is of, which its line names by its ID alone
    /// (#4613): none for a limit's, told once for the window of whichever
    /// Task on the account came first, and so of the account.
    fn task(&self) -> Option<ThreadId> {
        None
    }
    /// What an Arc is told once by.
    fn once(&self) -> Once;
    /// Why a Task calls its Person; none for an account near its limit.
    fn cause(&self) -> Option<Calls>;
    /// What it is news of, for what an Arc asked.
    fn news(&self) -> News;
    /// Banda's line, of a fact of the Project `from`: what the Person
    /// reads, with no ID, and what the Agent reads (#4581).
    fn says(&self, from: ProjectId) -> (String, String);
}

impl Wake for ArcWake {
    const METHOD: &'static str = "wake_arc";

    fn arc(&self) -> ThreadId {
        self.arc
    }

    fn task(&self) -> Option<ThreadId> {
        Some(self.task)
    }

    fn once(&self) -> Once {
        by_turn(self.task, self.cause, self.mark)
    }

    fn cause(&self) -> Option<Calls> {
        Some(self.cause)
    }

    fn news(&self) -> News {
        News::Task {
            started: self.started,
        }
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

/// What an Arc is told once by of `task`: why it calls, by its turn `mark`
/// ([`mark_of`]).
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
pub async fn start(
    project: &ModuleProject,
    known: Arc<Known>,
    config: Option<PathBuf>,
) -> Result<(), Error> {
    let heard = project.listen(LISTENER, heard()).await?;
    tokio::spawn(watch(heard, known.clone(), config));
    let filter = project.hears(limits::LISTENER)?;
    if let Some(heard) = project.listen_to_machine(limits::LISTENER, filter).await? {
        tokio::spawn(limits::watch(heard));
    }
    let trusted = project.trusted();
    let start = project.write(move |tx| {
        tasks::untold(tx)?;
        let now = tx.now();
        match trusted {
            true => catch_ups(tx, false, now).map(|()| now),
            false => Ok(0),
        }
    });
    let opened = start.await?;
    known.starts(project.id(), opened);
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
            return;
        }
    }
}

/// Runs an effect of this module's: [`WAKE`], [`limits::WARN`] or
/// [`CATCH_UP`], as `rule` says, and `holds` ([`cause_of`]).
pub async fn run(
    project: ModuleProject,
    effect: &Effect,
    known: &Known,
    gone: &Gone,
    rule: ArcSettings,
    holds: bool,
) -> Outcome {
    match effect.kind.as_str() {
        limits::WARN => limits::carry(project, effect, known, gone, rule).await,
        CATCH_UP => catch_up(project, effect, known, gone, rule, holds).await,
        WAKE => carry(project, effect, known, gone, rule).await,
        other => Outcome::Fail(format!("no effect of kind {other} wakes an Arc")),
    }
}

/// The facts [`watch`] hears.
fn heard() -> EventFilter {
    let mut kinds = vec!["thread.stands".to_string()];
    kinds.extend(MOVE_ARCS.map(String::from));
    kinds.extend(["wait.set", "wait.ended"].map(String::from));
    EventFilter {
        module: Some("agents".into()),
        subject: None,
        kinds: Some(kinds),
    }
}

/// An Arc the other machines are to read again, at once (#4606).
struct Again {
    arc: ThreadId,
    /// It asked now to be told of other Tasks: what stood before it asked is
    /// kept as told by the same read.
    quiet: bool,
    /// Though it is no Arc now, as its kind changed.
    any: bool,
}

/// Whether `event` changes which Arcs are here or what one is told of, and
/// the one the other machines are to read again: as its kind, what it hears
/// or what it asked changes, and as everyone's archive of one does. Not one
/// Person's own archive, which leaves the Arcs as they are, nor a deletion,
/// whose Agent is gone: the others read that after [`FRESH`].
fn moves_arcs(event: &banda_kernel::Event) -> (bool, Option<Again>) {
    let waits = ["wait.set", "wait.ended"].contains(&event.kind.as_str());
    if !waits && !MOVE_ARCS.contains(&event.kind.as_str()) {
        return (false, None);
    }
    let again = |arc, quiet, any| Some(Again { arc, quiet, any });
    let asker = || event.subject.as_deref().and_then(|arc| arc.parse().ok());
    let again = match Fact::read(event) {
        Some(Fact::WaitSet { source, .. }) if source == waits::TASKS => {
            asker().and_then(|arc| again(arc, true, true))
        }
        Some(Fact::WaitEnded { source, .. }) if source == waits::TASKS => {
            asker().and_then(|arc| again(arc, false, true))
        }
        // Another wait is no Arc's news.
        _ if waits => return (false, None),
        Some(Fact::ThreadKind { thread, .. }) => again(thread, false, true),
        Some(
            Fact::ThreadArchived {
                thread,
                person: None,
                ..
            }
            | Fact::ThreadUnarchived {
                thread,
                person: None,
            },
        ) => again(thread, false, false),
        _ => None,
    };
    (true, again)
}

/// Hears where this Project's Tasks stand, and queues a wake for each
/// that came to its Person's turn, once: its ack is written with it. The
/// facts that wake nothing are acked together, once no other is ready,
/// and those that change which Arcs are here make `known` read again.
async fn watch(mut heard: Listener, known: Arc<Known>, config: Option<PathBuf>) {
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
        let (moves, again) = moves_arcs(&event);
        if moves {
            known.forget();
        }
        if let Some(Again { arc, quiet, any }) = again {
            let write = heard.react(event, move |tx, _| {
                let arc_now = |task: Option<ThreadSummary>| {
                    task.is_some_and(|task| task.kind == TaskKind::Arc)
                };
                if any || arc_now(store::thread(tx.sql(), arc)?) {
                    return again_elsewhere(tx, arc, quiet);
                }
                Ok(())
            });
            if let Err(error) = write.await {
                tracing::warn!(%error, "an Arc that changed was not read again elsewhere");
                return;
            }
            through = None;
            continue;
        }
        let turn = Said::deserialize(&event.payload)
            .ok()
            .filter(|said| counts::for_person(Some(said.stands)))
            .and_then(|said| Some((said.thread, said.stands, said.stands.calls?)));
        let Some((thread, stands, calls)) = turn else {
            through = Some(event.seq);
            continue;
        };
        // As the setting is now, read out of the write.
        let holds = calls == Calls::Done && config.as_deref().is_none_or(sending::waits_in_inbox);
        let write = heard.react(event, move |tx, _| {
            queue(tx, thread, (stands, calls), holds)
        });
        if let Err(error) = write.await {
            tracing::warn!(%error, "what wakes an Arc was not queued");
            return;
        }
        through = None;
    }
}

/// Queues the wake of `thread`'s Arcs for `calls`, as it `stands`, marked
/// with the turn that calls ([`mark_of`]), so the same standing wakes once
/// and another of the same turn again: none for an Arc's own, nor for one
/// heard after a later turn began, which says its own as it ends.
fn queue(
    tx: &mut Tx<'_>,
    thread: ThreadId,
    (stands, calls): (Stands, Calls),
    holds: bool,
) -> Result<(), Error> {
    let Some(task) = store::thread(tx.sql(), thread)? else {
        return Ok(());
    };
    if task.kind == TaskKind::Arc {
        return Ok(());
    }
    let latest = store::last_begun(tx.sql(), thread)?.map(|latest| latest.turn);
    let mark = mark_of(stands, latest);
    if latest.is_some() && mark != latest {
        return Ok(());
    }
    let Some(agent) = store::agent_of(tx.sql(), thread)? else {
        return Ok(());
    };
    let cause = cause_of(tx.sql(), (thread, &task.plan), calls, holds)?;
    // A Task woken from Later stands on no turn: none names its news.
    let told = match mark {
        Some(turn) if cause != Calls::Woke => store::news_of(tx.sql(), turn)?,
        _ => None,
    };
    let woke = Woke {
        agent,
        task: thread,
        cause,
        mark,
        told,
    };
    tx.enqueue(WAKE, &format!("wake:{thread}"), &woke)
}

/// The turn a Task that `stands` so is told by: the one that calls, as it
/// was as the standing was said, and not its `latest`, which may have begun
/// since and is told of as it ends (#4778). It is `latest` where a Question
/// calls, as `by` names the Question, and where an engine before `by` said
/// the standing.
fn mark_of(stands: Stands, latest: Option<TurnId>) -> Option<TurnId> {
    let by = stands.by.filter(|_| stands.calls != Some(Calls::Asking));
    by.and_then(|by| by.to_string().parse().ok()).or(latest)
}

/// Why a Task whose Plan is `plan`, standing at `calls`, wakes an Arc. A
/// turn that ended well with a step of its Plan waiting for its Person
/// calls as that step does, at once, where their `waits-in-inbox`
/// `holds`: its Person's card says Done until they see it, and Held after
/// (ADR 0163, decision 6; `standing::stands_for` owns that rule), and an
/// Arc that hears only what needs it would hear neither until then
/// (#4730). One cause for both, of the same turn, so an Arc that hears
/// all is told once. No step calls while their word is on its way to the
/// Agent, as an answer they gave with the Task unseen (#5322).
fn cause_of(
    sql: &Connection,
    (task, plan): (ThreadId, &[TaskStep]),
    calls: Calls,
    holds: bool,
) -> Result<Calls, Error> {
    let step = calls == Calls::Done && holds && plans::waits(plan).is_some();
    Ok(match step && !store::on_its_way(sql, task)? {
        true => Calls::Held,
        false => calls,
    })
}

/// This Project's Arcs of its caller's Person, as `agents.arcs` answers:
/// in a Project not trusted, whose Arcs wake for nothing, the main one
/// alone, asleep, and none to a caller whose Person this machine does not
/// know. Each machine names its Persons its own way
/// (ADR 0179, decision 19), so the one that answers sorts them.
pub async fn answer(call: &Call) -> Result<Vec<ArcOf>, Refusal> {
    match call.own(Right::Read).await {
        Ok(person) => arcs(call.project(), person).await,
        Err(_) => Ok(Vec::new()),
    }
}

/// `person`'s Arcs of `project`, but those in the Archive, `asleep` where it
/// is not trusted: then the main one alone, so none is elected beside it, as
/// an engine that knows no `asleep` would wake the rest.
async fn arcs(project: &ModuleProject, person: PersonId) -> Result<Vec<ArcOf>, Refusal> {
    let (here, asleep) = (project.id(), !project.trusted());
    let read = move |sql: &Connection| {
        // As they go by now ([`live`]).
        let person = starters::names::of(sql, person)?;
        let arcs = starters::arcs(sql, here)?.into_iter();
        let theirs = arcs.filter(|(whose, _, arc)| *whose == person && (arc.main || !asleep));
        let theirs = theirs.map(|(_, _, arc)| ArcOf { asleep, ..arc });
        Ok(theirs.collect())
    };
    Ok(project.read(read).await?)
}

/// The Arcs of this engine's Persons, as last read, until when they
/// stand, and how many times it forgot them: a read begun before is not
/// kept. And when each Project opened last, by which a start's catch-ups
/// take the place of those the starts before left ([`catch_ups`]).
#[derive(Default)]
pub struct Known(
    Mutex<(u64, HashMap<PersonId, Read>)>,
    Mutex<HashMap<ProjectId, i64>>,
);

/// A Person's Arcs as read, and until when they stand.
type Read = (Instant, Vec<ArcOf>);

impl Known {
    /// `project` opened at `opened`.
    fn starts(&self, project: ProjectId, opened: i64) {
        self.1.lock().unwrap().insert(project, opened);
    }

    /// Whether `project` opened again since it did at `opened`.
    fn started_since(&self, project: ProjectId, opened: i64) -> bool {
        (self.1.lock().unwrap().get(&project)).is_some_and(|last| *last > opened)
    }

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
    /// Project, here and on the network's other machines, each answering
    /// for that Person ([`starters::arcs_elsewhere`]).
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
        let (elsewhere, answered, _) = starters::arcs_elsewhere(project, agent).await;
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

/// Carries a queued wake to the Arcs of the Task's Person that asked for
/// it.
async fn carry(
    project: ModuleProject,
    effect: &Effect,
    known: &Known,
    gone: &Gone,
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
    // Of a Task made an Arc since it was queued, none; of one that carries
    // an Arc's conversation, none of another Project's (#3418).
    let person = project.read(move |sql| {
        let arc = store::thread(sql, task)?.is_some_and(|task| task.kind == TaskKind::Arc);
        if arc {
            return Ok(None);
        }
        let home = store::arc_talk::carries(sql, task)?;
        let parent = store::parent_of(sql, task)?;
        Ok(starters::acts_for(sql, task)?.map(|person| (person, home, parent)))
    });
    let Ok(Some((person, home, parent))) = person.await else {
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
        started: Some(parent == Some(arc)),
    };
    let whose = (agent, person);
    to_arcs(&project, known, gone, whose, (Some(task), home), wake, rule).await
}

/// Carries a fact of `project` to the Arcs of `person` that asked for it
/// ([`asked_for`]), as `wake` says it to each, for `agent`, whose Task it is
/// of; never to `task`, made an Arc as its fact was carried, and with
/// `home`, of a Task that carries an Arc's conversation
/// (`store::arc_talk`, #3418), to none of another Project. None for one who
/// was removed from this machine. Retried where what this Project takes
/// from others went unread.
async fn to_arcs<W: Wake>(
    project: &ModuleProject,
    known: &Known,
    gone: &Gone,
    (agent, person): (AgentId, PersonId),
    (task, home): (Option<ThreadId>, bool),
    wake: impl Fn(ThreadId) -> W,
    rule: ArcSettings,
) -> Outcome {
    if let Err(ends) = gone.still_here(project, person).await {
        return ends;
    }
    let mut arcs = known.of(project, agent, person).await;
    // An Arc of a Project whose words this one holds or refuses by name
    // hears none of its facts (#3518).
    let out = match named_out(project).await {
        Ok(out) => out,
        Err(retry) => return retry,
    };
    arcs.retain(|arc| !out.contains(&arc.project));
    let of = project.id();
    arcs.retain(|arc| Some(arc.task) != task && (!home || arc.project == of));
    // Side by side: a machine that is off is slow to say so (#5560).
    let told = arcs.iter().filter_map(|arc| {
        let wake = wake(arc.task);
        let asked = asked_for(arc, of, wake.news());
        asked.then(|| wake_one(project, agent, person, arc.project, wake, rule))
    });
    futures::future::join_all(told).await;
    Outcome::Done
}

/// Whether `arc`, as its Project answers for it, asked for `news` of the
/// Project `of`; one of an engine before ADR 0220 is told of all it hears.
fn asked_for(arc: &ArcOf, of: ProjectId, news: News) -> bool {
    let hears = arc.hears.as_ref().is_none_or(|hears| hears.contains(&of));
    let from = Of::new(of, arc.project, hears);
    match &arc.asked {
        Some(asked) => asked.iter().any(|one| tasks::covers(one, from, news)),
        None => hears,
    }
}

/// Wakes `wake`'s Arc, of Project `to`: one of this Project here, for
/// `person`. What a machine refuses or is away for is let be: its Arc
/// catches up as it is back.
async fn wake_one<W: Wake>(
    project: &ModuleProject,
    agent: AgentId,
    person: PersonId,
    to: ProjectId,
    wake: W,
    rule: ArcSettings,
) {
    if to == project.id() {
        let trusted = project.trusted();
        let woken = project.write(move |tx| woken(tx, (to, to), trusted, person, &wake, rule));
        if let Err(error) = woken.await {
            tracing::warn!(%error, "an Arc of this Project was not woken");
        }
        return;
    }
    let params = serde_json::json!(wake);
    let author = Participant::Agent(agent);
    let carried = project.deliver(to, CommandId::new(), W::METHOD, author, None, params);
    if let Err(Undelivered::Refused(refused)) = carried.await {
        tracing::debug!(%refused, project = %to, "an Arc was not woken");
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
    // The Task's Person, as this machine names them: refused for one it
    // does not know.
    let person = call.own(Right::Read).await?;
    let (here, trusted) = (call.project().id(), call.project().trusted());
    call.command(move |tx| {
        if elsewhere::named(tx.sql(), from)? {
            return Ok(());
        }
        woken(tx, (here, from), trusted, person, &wake, rule)
    })
    .await
}

/// Opens a turn of `wake`'s Arc, one of `person` in this Project, `here`,
/// for a fact of the Project `from`, as news is told: only what the Arc
/// asked for (ADR 0220), with what its Agent meant to do then, once for the
/// same ([`Wake::once`]), and only while this Project is `trusted` and the
/// Arc not archived (ADR 0185, decision 6), for news its Person's `[arc]
/// tells` lets in (ADR 0207, decision 2), as many a day as their `[arc]
/// turns-a-day` lets. Banda says the line itself: nothing of that Task's
/// words comes with it.
fn woken<W: Wake>(
    tx: &mut Tx<'_>,
    (here, from): (ProjectId, ProjectId),
    trusted: bool,
    person: PersonId,
    wake: &W,
    rule: ArcSettings,
) -> Result<(), Error> {
    let arc = wake.arc();
    if !trusted || !live(tx.sql(), arc, person)? {
        return Ok(());
    }
    let asked = asked_of(tx.sql(), (here, arc), from, wake.news())?;
    if asked.is_empty() || !told(tx, arc, wake.once())? {
        return Ok(());
    }
    // Kept as told though not let in: a Person who lets more in later is
    // told of the next news, not of what passed (ADR 0207, decision 2).
    if !rule.tells().lets(wake.cause()) {
        return Ok(());
    }
    let (says, agent) = wake.says(from);
    let meant = tasks::meant_by(&asked);
    let line = (says.as_str(), agent.as_str());
    waits::tell_within(tx, arc, line, wake.task(), &meant, rule.turns_a_day)
}

/// What `arc`, of the Project `here`, asked that covers `news` of the
/// Project `of`: none where it asked for no such news.
fn asked_of(
    sql: &Connection,
    (here, arc): (ProjectId, ThreadId),
    of: ProjectId,
    news: News,
) -> Result<Vec<WaitsOn>, Error> {
    let of = Of::new(of, here, starters::hears_project(sql, arc, of)?);
    let mut asked = store::asked_tasks(sql, arc)?;
    asked.retain(|one| tasks::covers(&one.subject, of, news));
    Ok(asked)
}

/// Whether `arc` is an Arc of `person` here, not in the Archive.
fn live(sql: &Connection, arc: ThreadId, person: PersonId) -> Result<bool, Error> {
    // As they go by now: their name may be learned while a wake is carried.
    let person = starters::names::of(sql, person)?;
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

/// Whether `arc` hears now first that `task`'s turn `turn`, which took
/// the answer to a Question it pointed at, ended (#4673): kept as told, a
/// week as a wake is, so its news carried again tells it no more. A wake
/// for that turn's end that comes after it is the same news, and opens no
/// turn: kept as told too. One that came before, from another machine,
/// may have told it already. One that is no open Arc here hears nothing.
pub(crate) fn first_of_answer(
    tx: &mut Tx<'_>,
    arc: ThreadId,
    task: ThreadId,
    turn: TurnId,
) -> Result<bool, Error> {
    if !open_arc(tx.sql(), arc)? {
        return Ok(false);
    }
    let answered = Once {
        task: task.to_string(),
        cause: "answered".to_owned(),
        mark: turn.to_string(),
    };
    let first = told(tx, arc, answered)?;
    if first {
        for cause in [Calls::Done, Calls::Failed, Calls::Held] {
            told(tx, arc, by_turn(task, cause, Some(turn)))?;
        }
    }
    Ok(first)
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
/// Person's turn, by why and the turn that calls, so a wake for it that comes
/// after opens no turn of the Arc. As a wake, only in a trusted Project.
/// A card from an engine before `turn` keeps nothing. Nor does a list read
/// for no one (`starters::Reader::NoOne`), by an Arc whose Task another
/// Person wrote in: no row there stands at a reader's turn, and what its own
/// Person's marks say is not that Agent's to act by. A wake may then open one
/// more turn for a Task it read, and no more than one (#4953).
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
        .filter_map(|(task, stands, latest)| {
            let stands = stands.filter(|stands| counts::for_person(Some(*stands)))?;
            Some((task, stands.calls?, mark_of(stands, Some(latest?))?))
        })
        // A turn read as ended well is read as its step that waits too,
        // which its wake may say instead ([`cause_of`]).
        .flat_map(|(task, cause, mark)| {
            let held = (cause == Calls::Done).then_some(Calls::Held);
            std::iter::once(cause)
                .chain(held)
                .map(move |cause| by_turn(task, cause, Some(mark)))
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_older_engines_arc_is_told_of_all_it_hears_and_another_of_what_it_asked() {
        let (p, q) = (ProjectId::new(), ProjectId::new());
        let arc = |hears: Option<Vec<ProjectId>>, asked: Option<&[&str]>| ArcOf {
            task: ThreadId::new(),
            project: ProjectId::new(),
            hears,
            asked: asked.map(|asked| asked.iter().map(|one| (*one).to_owned()).collect()),
            main: false,
            asleep: false,
        };
        let news = News::Task {
            started: Some(false),
        };
        let told = |arc: ArcOf| asked_for(&arc, p, news);
        assert!(told(arc(None, None)));
        assert!(told(arc(Some(vec![p]), None)));
        assert!(!told(arc(Some(vec![q]), None)));
        assert!(!told(arc(None, Some(&[]))));
        assert!(!told(arc(None, Some(&["started"]))));
        assert!(told(arc(None, Some(&["started", "person"]))));
    }

    /// A turn that began since is told of as it ends: marked by it now, that
    /// end would be told already (#4778).
    #[test]
    fn a_wake_is_marked_with_the_turn_that_calls_and_a_question_with_the_latest() {
        let (calls, latest) = (TurnId::new(), TurnId::new());
        let by = |cause, by: Option<TurnId>| {
            let stands = Stands::turn(cause).from(by.map(Into::into), None);
            mark_of(stands, Some(latest))
        };
        assert_eq!(by(Calls::Done, Some(calls)), Some(calls));
        assert_eq!(by(Calls::Asking, Some(calls)), Some(latest), "a Question's");
        assert_eq!(by(Calls::Done, None), Some(latest), "an engine before");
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
