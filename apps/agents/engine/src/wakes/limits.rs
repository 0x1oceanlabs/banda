//! An account near its end wakes an Arc (#3449; ADR 0185, decision 6), so
//! the one who leads asks its Person to move Tasks (`switch_asks.rs`)
//! before a limit stops them. `harnesses` says `limits.warned` on the
//! machine's log as an account passes it. Each Project hears it; one that
//! has a Task on that account, not in the Archive, wakes the Arcs of that
//! Task's Person that asked for every Task (ADR 0220, decision 5;
//! [`super::to_arcs`]). An Arc
//! that several Projects, entries or machines would wake for one window is
//! told once, by the window's ID, the same from all of them.
//!
//! What is carried, `agents.warn_arc`, has no word in it, the account's
//! and the models' names neither: the Arc reads those itself. There is no
//! catch-up: an Arc no machine reached as it was said, or made since, is
//! not told.

use super::{Known, Once, Wake, to_arcs};
use crate::model::{Calls, ThreadId};
use crate::sending::ArcSettings;
use crate::starters::Gone;
use crate::waits::tasks::News;
use crate::{starters, store, times};
use banda_harnesses::Warned;
use banda_harnesses::model::WindowKind;
use banda_kernel::{
    AgentId, Effect, Error, Listener, ModuleProject, Outcome, PersonId, ProjectId, Tx,
};
use rusqlite::params;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use ts_rs::TS;

/// The listener of the machine's accounts, as `app.toml` declares it.
pub(super) const LISTENER: &str = "arc-limits";

/// What an Arc is told of it by, among the causes of `agents_woken`.
pub(super) const LIMIT: &str = "limit";

/// The effect that carries the warning to the Arcs it wakes.
pub const WARN: &str = "warn-arcs";

/// What `agents.warn_arc` takes: `arc` is told of the account `task` runs
/// on, a Task of the Project it is carried from, as `harnesses` warned.
#[derive(Clone, Debug, Serialize, Deserialize, TS, JsonSchema)]
#[ts(export_to = "agents/")]
pub struct ArcWarning {
    pub arc: ThreadId,
    pub task: ThreadId,
    pub warned: Warned,
}

/// The [`WARN`] effect: the Arcs of `person` are told, for `agent`, whose
/// Task `task` is.
#[derive(Deserialize, Serialize)]
struct Near {
    person: PersonId,
    agent: AgentId,
    task: ThreadId,
    warned: Warned,
}

impl Wake for ArcWarning {
    const METHOD: &'static str = "warn_arc";

    fn arc(&self) -> ThreadId {
        self.arc
    }

    /// By the window alone: several Projects carry one, each its own Task.
    fn once(&self) -> Once {
        Once {
            task: String::new(),
            cause: LIMIT.to_owned(),
            mark: self.warned.id.to_string(),
        }
    }

    fn cause(&self) -> Option<Calls> {
        None
    }

    fn news(&self) -> News {
        News::Limit
    }

    fn says(&self, from: ProjectId) -> (String, String) {
        let warned = &self.warned;
        let limit = match warned.limit {
            WindowKind::Session => "session",
            WindowKind::Weekly => "weekly",
            WindowKind::Monthly => "monthly",
            WindowKind::Other => "usage",
        };
        // Which models, `limits` says: no word of theirs is carried.
        let (whose, theirs) = match warned.some_models {
            true => (
                " for some models, maybe not this Task's",
                " for some models, maybe not the ones it works with",
            ),
            false => ("", ""),
        };
        let anew = (warned.resets_at)
            .map(|at| format!(", which starts anew {}", times::whole(at)))
            .unwrap_or_default();
        let used = warned.used.floor();
        let agent = format!(
            "The account of the Task {} of the Project {from} has spent {used}% of its {limit} \
             limit{whose}{anew}. See by `limits` and `tasks` (`scope: person`) whose work \
             cannot wait: `ask_switch` asks your Person to move your Project's Tasks; \
             tell a Task of another to ask itself.",
            self.task,
        );
        let says = format!(
            "An account a Task of yours works on has spent {used}% of its {limit} \
             limit{theirs}{anew}."
        );
        (says, agent)
    }
}

/// Hears the accounts of this machine that near their end, and queues a
/// wake for each Person who has a Task here on one, once. One it could not
/// queue is heard again at the next start, as no later one is taken first.
pub(super) async fn watch(mut heard: Listener) {
    while let Ok(Some(event)) = heard.next().await {
        let warned = Warned::deserialize(&event.payload).ok();
        let written = match event.subject.clone().zip(warned) {
            Some((harness, warned)) => {
                let write = move |tx: &mut Tx<'_>| queue(tx, &harness, &warned);
                heard.once(&event, write).await.map(drop)
            }
            None => heard.ack_through(event.seq).await,
        };
        if let Err(error) = written {
            tracing::warn!(%error, "an account near its end woke no Arc");
            return;
        }
    }
}

/// Queues the wake, for each Person with a Task on `harness`, the entry
/// `warned` is of, by the latest of theirs, an Arc last and a copy of an
/// Arc's conversation after it, named only where nothing else is; none for
/// a window
/// that started anew while the engine was off.
fn queue(tx: &mut Tx<'_>, harness: &str, warned: &Warned) -> Result<(), Error> {
    if warned.resets_at.is_some_and(|at| at <= tx.now()) {
        return Ok(());
    }
    let tasks = tx
        .sql()
        .prepare(&format!(
            "SELECT id, agent FROM agents_threads
             WHERE archived IS NULL AND harness = ?1
             ORDER BY {}, kind = 'arc', updated_at DESC, id DESC",
            store::arc_talk::COPY
        ))?
        .query_map(params![harness], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<rusqlite::Result<Vec<(ThreadId, AgentId)>>>()?;
    let ids: Vec<ThreadId> = tasks.iter().map(|(task, _)| *task).collect();
    let persons = starters::acts_for_each(tx.sql(), &ids)?;
    let mut told = HashSet::new();
    for (task, agent) in tasks {
        let Some(person) = persons.get(&task).copied().flatten() else {
            continue;
        };
        if told.insert(person) {
            let key = format!("warn:{}:{task}", warned.id);
            let near = Near {
                person,
                agent,
                task,
                warned: warned.clone(),
            };
            tx.enqueue(WARN, &key, &near)?;
        }
    }
    Ok(())
}

/// Carries a queued warning to the Arcs of its Person.
pub(super) async fn carry(
    project: ModuleProject,
    effect: &Effect,
    known: &Known,
    gone: &Gone,
    rule: ArcSettings,
) -> Outcome {
    let Ok(near) = Near::deserialize(&effect.payload) else {
        return Outcome::Fail("a warning for Arcs that reads amiss".into());
    };
    let warning = |arc| ArcWarning {
        arc,
        task: near.task,
        warned: near.warned.clone(),
    };
    // The Task it names, if a copy of an Arc's conversation, is named to
    // this Project's Arcs alone (#3418): an Arc's own goes to all, as its
    // card does.
    let task = near.task;
    // By the ID they go by now, as the Arcs known are kept.
    let person = near.person;
    let read = project.read(move |sql| {
        let person = starters::names::of(sql, person)?;
        Ok((store::arc_talk::copy(sql, task)?, person))
    });
    let (home, person) = match read.await {
        Ok(read) => read,
        Err(error) => return Outcome::Retry(error.to_string()),
    };
    // An Arc on that account is told too: it is near its end as well.
    let whose = (near.agent, person);
    to_arcs(&project, known, gone, whose, (None, home), warning, rule).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::waits::NEWS;

    #[test]
    fn its_longest_line_is_told_whole() {
        let warned = serde_json::json!({
            "id": ThreadId::new(), "limit": "monthly", "some_models": true, "used": 100.0,
            "resets_at": 4_102_444_800_000_i64,
        });
        let warning = ArcWarning {
            arc: ThreadId::new(),
            task: ThreadId::new(),
            warned: Warned::deserialize(warned).unwrap(),
        };
        let (says, agent) = warning.says(ProjectId::new());
        for said in [says, agent] {
            let long = said.chars().count();
            assert!(long <= NEWS, "{long} of {NEWS}: {said}");
        }
    }
}
