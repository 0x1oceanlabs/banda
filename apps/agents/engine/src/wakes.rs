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
//! What is read, and when: no card for a fact. Each engine keeps the Arcs
//! of its Persons ([`Known`]), read again when one is made, archived or
//! brought back here, and when ten minutes went by since it read them, on
//! this machine and the others (`agents.arcs`). One fact costs one carry
//! for each Arc it picks.

use crate::counts;
use crate::model::{Calls, Stands, TaskKind, ThreadId, TurnId};
use crate::{elsewhere, starters, store, waits};
use banda_kernel::{
    AgentId, Call, CommandId, Effect, Error, EventFilter, Listener, ModuleProject, Outcome,
    Participant, PersonId, ProjectId, Refusal, Right, Tx, Undelivered, decode,
};
use rusqlite::{Connection, OptionalExtension, params};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use ts_rs::TS;

/// The listener that hears where this Project's Tasks stand, for Arcs.
pub const LISTENER: &str = "arc-wakes";

/// The effect that carries a fact to the Arcs it wakes.
pub const WAKE: &str = "wake-arcs";

/// How long the Arcs read stay the ones a fact goes to.
const FRESH: Duration = Duration::from_secs(10 * 60);

/// How long they stay where a Project did not answer. A machine away is
/// read again with the ten minutes: no wake reaches it meanwhile, and
/// those that hear every Project are woken instead.
const AGAIN: Duration = Duration::from_secs(60);

/// How long an Arc keeps that it was woken for a Task: a week.
const WOKEN_KEPT: i64 = 7 * waits::LASTS;

/// The facts that change which Arcs are here, beside where Tasks stand.
const MOVE_ARCS: [&str; 3] = ["thread.archived", "thread.unarchived", "thread.deleted"];

/// What `agents.wake_arc` takes: `task`, of the Project it is carried from,
/// came to its Person's turn for `cause`, as its turn `mark` was the
/// latest, and wakes `arc`; nothing else of it, so a Project not trusted
/// puts no words into an Arc's turn.
#[derive(Clone, Debug, Serialize, Deserialize, TS, JsonSchema)]
#[ts(export_to = "agents/")]
pub struct ArcWake {
    pub arc: ThreadId,
    pub task: ThreadId,
    pub cause: Calls,
    #[serde(default)]
    #[ts(optional)]
    pub mark: Option<TurnId>,
}

/// An Arc of a Project, as `agents.arcs` says it to its caller's Person:
/// the Projects it hears, none for all.
#[derive(Clone, Debug, Serialize, Deserialize, TS, JsonSchema)]
#[ts(export_to = "agents/")]
pub struct ArcOf {
    pub task: ThreadId,
    pub project: ProjectId,
    #[serde(default)]
    #[ts(optional)]
    pub hears: Option<Vec<ProjectId>>,
}

/// The [`WAKE`] effect: `task`, whose Agent is `agent`, wakes Arcs.
#[derive(Deserialize, Serialize)]
struct Woke {
    agent: AgentId,
    task: ThreadId,
    cause: Calls,
    mark: Option<TurnId>,
}

/// What `thread.stands` says.
#[derive(Deserialize)]
struct Said {
    thread: ThreadId,
    stands: Stands,
}

/// The facts [`watch`] hears.
pub fn heard() -> EventFilter {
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
pub async fn watch(mut heard: Listener, known: Arc<Known>) {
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
    let mark = tx
        .sql()
        .query_row(
            "SELECT id FROM agents_turns WHERE thread = ?1 ORDER BY rowid DESC LIMIT 1",
            params![thread],
            |row| row.get(0),
        )
        .optional()?;
    let woke = Woke {
        agent,
        task: thread,
        cause,
        mark,
    };
    tx.enqueue(WAKE, &format!("wake:{thread}"), &woke)
}

/// This Project's Arcs of its caller's Person, as `agents.arcs` answers:
/// none in a Project not trusted, whose Arcs wake for nothing, so a fact
/// goes to those that hear all instead, and none to a caller whose
/// Person this machine does not know. Each machine names its Persons its
/// own way (ADR 0179, decision 19), so the one that answers sorts them.
pub async fn answer(call: &Call) -> Result<Vec<ArcOf>, Refusal> {
    if !call.project().trusted() {
        return Ok(Vec::new());
    }
    match call.own(Right::Read).await {
        Ok(person) => arcs(call.project(), person).await,
        Err(_) => Ok(Vec::new()),
    }
}

/// `person`'s Arcs of `project`, but those in the Archive.
async fn arcs(project: &ModuleProject, person: PersonId) -> Result<Vec<ArcOf>, Refusal> {
    let here = project.id();
    let read = move |sql: &Connection| arcs_in(sql, here, person);
    Ok(project.read(read).await?)
}

/// `person`'s Arcs of `sql`, the Project `here`'s.
fn arcs_in(sql: &Connection, here: ProjectId, person: PersonId) -> Result<Vec<ArcOf>, Error> {
    let mut read = sql
        .prepare("SELECT id, hears FROM agents_threads WHERE kind = 'arc' AND archived IS NULL")?;
    let rows = read.query_map(params![], |row| {
        Ok((row.get::<_, ThreadId>(0)?, row.get::<_, Option<String>>(1)?))
    })?;
    let mut arcs = Vec::new();
    for row in rows {
        let (task, hears) = row?;
        if starters::acts_for(sql, task)? == Some(person) {
            arcs.push(ArcOf {
                task,
                project: here,
                hears: hears.and_then(|hears| serde_json::from_str(&hears).ok()),
            });
        }
    }
    Ok(arcs)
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
    /// turned back, archived or brought back.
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
        let mut whole = here.is_ok();
        let mut all = here.unwrap_or_default();
        let author = Participant::Agent(agent);
        let read = project
            .read_everywhere("arcs", author, serde_json::json!({}))
            .await;
        let mut answers = read.here;
        for one in read.elsewhere {
            answers.extend(one.read.unwrap_or_default());
        }
        for answer in answers {
            let arcs = decode::<Vec<ArcOf>>(answer);
            whole &= arcs.is_ok();
            all.extend(arcs.unwrap_or_default());
        }
        let stands = if whole { FRESH } else { AGAIN };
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
/// itself, made an Arc as its fact was carried.
fn picked(arcs: &[ArcOf], task: ThreadId, of: ProjectId) -> (Vec<&ArcOf>, Vec<&ArcOf>) {
    let others = || arcs.iter().filter(move |arc| arc.task != task);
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
pub async fn carry(project: ModuleProject, effect: &Effect, known: &Known) -> Outcome {
    let Ok(Woke {
        agent,
        task,
        cause,
        mark,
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
    let arcs = known.of(&project, agent, person).await;
    let (first, then) = picked(&arcs, task, project.id());
    let wake = |arc: &ArcOf| ArcWake {
        arc: arc.task,
        task,
        cause,
        mark,
    };
    let mut silent = false;
    for arc in first {
        silent |= !wake_one(&project, agent, person, arc.project, wake(arc)).await;
    }
    if silent {
        for arc in then {
            wake_one(&project, agent, person, arc.project, wake(arc)).await;
        }
    }
    Outcome::Done
}

/// Wakes `wake.arc`, of Project `to`: whether its machine was reached.
/// One of this Project is woken here, for `person`. A refusal that is
/// final, as of an engine that knows no `agents.wake_arc`, or a wake
/// held for an older one, reached it and is let be.
async fn wake_one(
    project: &ModuleProject,
    agent: AgentId,
    person: PersonId,
    to: ProjectId,
    wake: ArcWake,
) -> bool {
    if to == project.id() {
        let (from, trusted) = (project.id(), project.trusted());
        let woken = project.write(move |tx| woken(tx, from, trusted, person, &wake));
        if let Err(error) = woken.await {
            tracing::warn!(%error, "an Arc of this Project was not woken");
        }
        return true;
    }
    let params = serde_json::json!(wake);
    let author = Participant::Agent(agent);
    let carried = project.deliver(to, CommandId::new(), "wake_arc", author, params);
    match carried.await {
        Ok(_) | Err(Undelivered::Held(_)) => true,
        Err(Undelivered::Refused(refused)) => {
            tracing::debug!(%refused, project = %to, "an Arc was not woken");
            refused.code.is_final()
        }
    }
}

/// Takes a wake carried from another Project (ADR 0185, decision 7).
pub async fn wake(call: Call, wake: ArcWake) -> Result<(), Refusal> {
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
    call.command(move |tx| woken(tx, from, trusted, person, &wake))
        .await
}

/// Opens a turn of `wake.arc`, an Arc of `person` in this Project, for
/// their Task of the Project `from`, as news is told: once for the same
/// cause and turn, and only while this Project is `trusted` and the Arc
/// not archived (ADR 0185, decision 6). Banda says the line itself:
/// nothing of that Task's words comes with it.
fn woken(
    tx: &mut Tx<'_>,
    from: ProjectId,
    trusted: bool,
    person: PersonId,
    wake: &ArcWake,
) -> Result<(), Error> {
    let arc = store::thread(tx.sql(), wake.arc)?;
    if !trusted
        || arc.is_none_or(|arc| arc.kind != TaskKind::Arc)
        || store::archived(tx.sql(), wake.arc)?.is_some()
        || starters::acts_for(tx.sql(), wake.arc)? != Some(person)
    {
        return Ok(());
    }
    let now = tx.now();
    tx.sql().execute(
        "DELETE FROM agents_woken WHERE at < ?1",
        params![now - WOKEN_KEPT],
    )?;
    let mark = wake.mark.map(|mark| mark.to_string()).unwrap_or_default();
    let kept = tx.sql().execute(
        "INSERT OR IGNORE INTO agents_woken (arc, task, cause, mark, at) \
         VALUES (?1, ?2, ?3, ?4, ?5)",
        params![wake.arc, wake.task, store::word(wake.cause), mark, now],
    )?;
    if kept == 0 {
        return Ok(());
    }
    let why = match wake.cause {
        Calls::Asking => "asks your Person",
        Calls::Failed => "came to your Person's turn: its latest turn failed",
        Calls::Done => "came to your Person's turn: its latest turn ended",
        Calls::Woke => "woke from Later by itself",
        Calls::Held => "waits for your Person on a step of its Plan",
    };
    let says = format!(
        "The Task {} of your Person's Project {from} {why}. `tasks` with `scope: person` \
         shows it.",
        wake.task
    );
    waits::tell(tx, wake.arc, &says)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn arc(hears: Option<Vec<ProjectId>>) -> ArcOf {
        ArcOf {
            task: ThreadId::new(),
            project: ProjectId::new(),
            hears,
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
        let (first, then) = picked(&arcs, arcs[3].task, p);
        assert_eq!(tasks(&first), [arcs[1].task]);
        assert_eq!(tasks(&then), [arcs[0].task]);
        let (first, then) = picked(&arcs, arcs[3].task, ProjectId::new());
        assert_eq!(tasks(&first), [arcs[0].task]);
        assert!(then.is_empty());
    }
}
