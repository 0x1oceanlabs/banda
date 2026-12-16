//! An account near its end wakes an Arc (#3449; ADR 0185, decision 6), so
//! the one who leads asks its Person to move Tasks (`switch_asks.rs`)
//! before a limit stops them. `harnesses` says `limits.warned` on the
//! machine's log, once for a window. Each Project hears it; one that has a
//! Task on that account, not in the Archive, wakes the Arcs of that Task's
//! Person by the rule every wake has ([`super::to_arcs`]), and an Arc that
//! several Projects would wake is told once, by the fact's ID.
//!
//! What is carried, `agents.warn_arc`, has no word in it, the account's
//! name neither: the Arc reads that itself.

use super::{Known, Wake, to_arcs};
use crate::model::ThreadId;
use crate::{starters, store, times};
use banda_harnesses::Warned;
use banda_harnesses::model::WindowKind;
use banda_kernel::{
    AgentId, Effect, Error, EventId, Listener, ModuleProject, Outcome, ProjectId, Tx,
};
use rusqlite::params;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use ts_rs::TS;

/// The listener of the machine's accounts, as `app.toml` declares it.
pub(super) const LISTENER: &str = "arc-limits";

/// The effect that carries the warning to the Arcs it wakes.
pub const WARN: &str = "warn-arcs";

/// What an Arc is told of an account near its end.
#[derive(Clone, Debug, Serialize, Deserialize, TS, JsonSchema)]
#[ts(export_to = "agents/")]
pub struct NearEnd {
    /// A Task of the Project it comes from that runs on the account.
    pub task: ThreadId,
    /// The fact that said it, by which an Arc is told once.
    #[ts(type = "string")]
    pub fact: EventId,
    pub limit: WindowKind,
    /// The share spent, out of 100.
    pub used: u8,
    /// When the window starts again, in milliseconds since 1970.
    #[serde(default)]
    #[ts(optional, type = "number")]
    pub resets_at: Option<i64>,
}

/// What `agents.warn_arc` takes: `arc` is told of `near`.
#[derive(Clone, Debug, Serialize, Deserialize, TS, JsonSchema)]
#[ts(export_to = "agents/")]
pub struct ArcWarning {
    pub arc: ThreadId,
    pub near: NearEnd,
}

/// The [`WARN`] effect: `near`, whose Task's Agent is `agent`.
#[derive(Deserialize, Serialize)]
struct Near {
    agent: AgentId,
    near: NearEnd,
}

impl Wake for ArcWarning {
    const METHOD: &'static str = "warn_arc";

    fn arc(&self) -> ThreadId {
        self.arc
    }

    /// By the fact alone: several Projects carry one, each its own Task.
    fn once(&self) -> (String, String, String) {
        let fact = self.near.fact.to_string();
        (String::new(), "limit".to_owned(), fact)
    }

    fn says(&self, from: ProjectId) -> String {
        let NearEnd {
            task,
            limit,
            used,
            resets_at,
            ..
        } = self.near;
        let limit = match limit {
            WindowKind::Session => "session",
            WindowKind::Weekly => "weekly",
            WindowKind::Monthly => "monthly",
            WindowKind::Other => "usage",
        };
        let anew = resets_at
            .map(|at| format!(", which starts anew {}", times::whole(at)))
            .unwrap_or_default();
        format!(
            "The account that the Task {task} of your Person's Project {from} runs on has spent \
             {used}% of a {limit} limit{anew}. `limits` shows a machine's accounts, `tasks` with \
             `scope: person` who runs on which, and `ask_switch` asks your Person to move Tasks \
             of your own Project."
        )
    }
}

/// Hears the accounts of this machine that near their end, and queues a
/// wake for each Person who has a Task here on one, once.
pub(super) async fn watch(mut heard: Listener) {
    while let Ok(Some(event)) = heard.next().await {
        let fact = event.id;
        let written = match Warned::deserialize(&event.payload) {
            Ok(warned) => {
                let write = move |tx: &mut Tx<'_>| queue(tx, fact, &warned);
                heard.once(&event, write).await.map(drop)
            }
            Err(_) => heard.ack_through(event.seq).await,
        };
        if let Err(error) = written {
            tracing::warn!(%error, "an account near its end woke no Arc");
        }
    }
}

/// Queues the wake, for each Person with a Task on one of `warned`'s
/// entries, by the latest of theirs; none for a window that started anew
/// while the engine was off.
fn queue(tx: &mut Tx<'_>, fact: EventId, warned: &Warned) -> Result<(), Error> {
    if warned.resets_at.is_some_and(|at| at <= tx.now()) {
        return Ok(());
    }
    let on = serde_json::to_string(&warned.harnesses)?;
    let tasks = tx
        .sql()
        .prepare(
            "SELECT id, agent FROM agents_threads
             WHERE archived IS NULL AND harness IN (SELECT value FROM json_each(?1))
             ORDER BY updated_at DESC, id DESC",
        )?
        .query_map(params![on], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<rusqlite::Result<Vec<(ThreadId, AgentId)>>>()?;
    let ids: Vec<ThreadId> = tasks.iter().map(|(task, _)| *task).collect();
    let persons = starters::acts_for_each(tx.sql(), &ids)?;
    let mut told = HashSet::new();
    for (task, agent) in tasks {
        let Some(person) = persons.get(&task).copied().flatten() else {
            continue;
        };
        if told.insert(person) {
            let near = NearEnd {
                task,
                fact,
                limit: warned.limit,
                used: warned.used as u8,
                resets_at: warned.resets_at,
            };
            tx.enqueue(WARN, &format!("warn:{fact}:{task}"), &Near { agent, near })?;
        }
    }
    Ok(())
}

/// Carries a queued warning to the Arcs of its Task's Person.
pub(super) async fn carry(
    project: ModuleProject,
    effect: &Effect,
    known: &Known,
    bound: Option<u32>,
) -> Outcome {
    let Ok(Near { agent, near }) = Near::deserialize(&effect.payload) else {
        return Outcome::Fail("a warning for Arcs that reads amiss".into());
    };
    let task = near.task;
    let person = project.read(move |sql| match store::thread(sql, task)? {
        Some(_) => starters::acts_for(sql, task),
        None => Ok(None),
    });
    if let Ok(Some(person)) = person.await {
        let warning = |arc| ArcWarning {
            arc,
            near: near.clone(),
        };
        // An Arc on that account is told too: it is near its end as well.
        to_arcs(&project, known, (agent, person), None, warning, bound).await;
    }
    Outcome::Done
}
