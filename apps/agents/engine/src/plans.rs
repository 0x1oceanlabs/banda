//! A Task's Plan (ADR 0163): the short list of the steps of its work
//! across its turns, which its Agent keeps with `plan` and its Person sees
//! beside the Task. It calls no one and changes nothing of the Task's
//! state: it says where long work stands.
//!
//! A Plan a turn ended without may say what is no longer so. Banda starts
//! no turn for that: the Agent reads a line of it before the next message
//! it gets, once, until it keeps the Plan again ([`reminder`]).

use crate::model::{Fact, ItemId, TaskStep, TaskStepState, ThreadId, TurnId};
use crate::rules::message::own_thread;
use crate::rules::title::a_line;
use crate::{emit, store};
use banda_kernel::{AgentId, Error, Participant, Refusal, Tx};
use rusqlite::{Connection, params};
use schemars::JsonSchema;
use serde::Deserialize;
use ts_rs::TS;

/// How many steps a Plan may have: it is read at a glance.
pub const STEPS: usize = 12;
/// How long a step may be, in characters, and what it needs of the Person.
pub const STEP: usize = 120;
pub const NEEDS: usize = 200;

/// What the Agent keeps as its Task's Plan.
#[derive(Deserialize, TS, JsonSchema)]
#[ts(export_to = "agents/")]
pub struct PlanAsk {
    /// The whole Plan, in order, at most 12 steps: it replaces the one
    /// kept. An empty list clears it. Leave it out to read the Plan kept,
    /// as when you take a Task up again.
    #[ts(optional)]
    #[serde(default)]
    pub steps: Option<Vec<TaskStep>>,
}

/// Keeps `steps` as the Plan of the Agent's own Task, and answers the
/// Plan it has now; with none, only answers it. A Plan that is the same
/// says no fact: it is only kept as it stands.
pub fn plan(
    tx: &mut Tx<'_>,
    agent: AgentId,
    PlanAsk { steps }: PlanAsk,
) -> Result<Vec<TaskStep>, Error> {
    let thread = own_thread(store::thread_of(tx.sql(), agent)?)?;
    let kept = store::thread(tx.sql(), thread)?
        .map(|summary| summary.plan)
        .unwrap_or_default();
    let Some(steps) = steps else {
        return Ok(kept);
    };
    let steps = placed(checked(steps)?, &kept, store::last_item(tx.sql(), thread)?);
    // Kept in the turn that runs, or after the last that ended: the same
    // Plan said again is kept too, as it still stands.
    let turn = match store::running(tx.sql(), thread)? {
        Some(turn) => Some(turn.id),
        None => store::latest_ended(tx.sql(), thread)?,
    };
    set_plan_turn(tx.sql(), thread, turn)?;
    if steps == kept {
        return Ok(kept);
    }
    set_plan(tx.sql(), thread, &steps)?;
    let fact = Fact::ThreadPlanned {
        thread,
        steps: steps.clone(),
    };
    emit(tx, Participant::Agent(agent), thread, &fact)?;
    Ok(steps)
}

/// What the Agent reads before a message when the last turn ended without
/// the Plan.
const REMINDER: &str = "Your Task's Plan was not updated in your last turn, and your Person \
     sees it beside the Task: say with the `plan` tool where it stands now.";

/// `text` as the Agent of `thread` reads it at the start of a turn: after
/// a line about its Plan, when the Plan has steps not done and the last
/// turn that ended was not the one it was kept in. Once: the next comes
/// only after the Agent keeps the Plan again.
pub fn reminder(tx: &mut Tx<'_>, thread: ThreadId, text: &str) -> Result<String, Error> {
    let sql = tx.sql();
    let (Some(kept), Some(ended)) = (plan_turn(sql, thread)?, store::latest_ended(sql, thread)?)
    else {
        return Ok(text.to_owned());
    };
    if kept == ended {
        return Ok(text.to_owned());
    }
    let open = store::thread(sql, thread)?.is_some_and(|summary| open(&summary.plan));
    set_plan_turn(sql, thread, None)?;
    Ok(if open {
        format!("{REMINDER}\n\n{text}")
    } else {
        text.to_owned()
    })
}

/// The first step of `plan` that waits for the Person; none while none
/// waits.
pub fn waits(plan: &[TaskStep]) -> Option<&TaskStep> {
    plan.iter().find(|step| step.state == TaskStepState::Waits)
}

/// Whether a step of `thread`'s Plan waits for the Person.
pub fn has_waiting(sql: &Connection, thread: ThreadId) -> Result<bool, Error> {
    let task = store::thread(sql, thread)?;
    Ok(task.is_some_and(|task| waits(&task.plan).is_some()))
}

/// Whether a step of `thread`'s Plan came to wait for the Person in `turn`.
pub fn waits_since(sql: &Connection, thread: ThreadId, turn: TurnId) -> Result<bool, Error> {
    // One kept before `turn` began may stand at the message it began with.
    if plan_turn(sql, thread)? != Some(turn) {
        return Ok(false);
    }
    let plan = store::thread(sql, thread)?.map(|summary| summary.plan);
    for step in plan.iter().flatten() {
        if step.state == TaskStepState::Waits
            && let Some(at) = step.at
            && store::is_since(sql, at, turn)?
        {
            return Ok(true);
        }
    }
    Ok(false)
}

/// The step `plan` stands at, as a card says it in a line: the one that
/// waits for the Person, or else the one the Agent does now.
pub fn stands(plan: &[TaskStep]) -> Option<&TaskStep> {
    waits(plan).or_else(|| now(plan))
}

/// The step of `plan` the Agent does now, and the first it has not begun:
/// with [`waits`], what a card says of where a Task's work stands (#3447).
pub fn now(plan: &[TaskStep]) -> Option<&TaskStep> {
    (plan.iter()).find(|step| step.state == TaskStepState::InProgress)
}

/// The first step not begun after the one `plan` stands at, or of them
/// all while it stands at none: a step left behind is not what is next.
pub fn next(plan: &[TaskStep]) -> Option<&TaskStep> {
    let at =
        |step: &TaskStep| matches!(step.state, TaskStepState::InProgress | TaskStepState::Waits);
    let from = plan.iter().rposition(at).map_or(0, |at| at + 1);
    (plan[from..].iter()).find(|step| step.state == TaskStepState::Pending)
}

/// Whether `plan` has a step not done.
fn open(plan: &[TaskStep]) -> bool {
    plan.iter().any(|step| step.state != TaskStepState::Done)
}

/// Keeps `steps` as `thread`'s Plan, or none of it when there are none.
fn set_plan(sql: &Connection, thread: ThreadId, steps: &[TaskStep]) -> Result<(), Error> {
    let plan = (!steps.is_empty())
        .then(|| store::json(&steps))
        .transpose()?;
    sql.execute(
        "UPDATE agents_threads SET plan = ?2 WHERE id = ?1",
        params![thread, plan],
    )?;
    Ok(())
}

/// The turn `thread`'s Plan was last kept in, until its Agent is reminded
/// of it.
fn plan_turn(sql: &Connection, thread: ThreadId) -> Result<Option<TurnId>, Error> {
    Ok(sql.query_row(
        "SELECT plan_turn FROM agents_threads WHERE id = ?1",
        params![thread],
        |row| row.get(0),
    )?)
}

/// Keeps that `thread`'s Plan was kept in `turn`, or with none that its
/// Agent was reminded of it.
fn set_plan_turn(sql: &Connection, thread: ThreadId, turn: Option<TurnId>) -> Result<(), Error> {
    sql.execute(
        "UPDATE agents_threads SET plan_turn = ?2 WHERE id = ?1",
        params![thread, turn],
    )?;
    Ok(())
}

/// `steps` with where each last changed: a step as it was `kept`, by its
/// line, stays where it was; one that changed, or a new one begun, is at
/// `now`, the Task's last item; a new one to do is nowhere yet.
fn placed(steps: Vec<TaskStep>, kept: &[TaskStep], now: Option<ItemId>) -> Vec<TaskStep> {
    steps
        .into_iter()
        .map(|step| {
            let was = kept.iter().find(|was| was.text == step.text);
            let at = match was {
                Some(was) if was.state == step.state && was.needs == step.needs => was.at,
                None if step.state == TaskStepState::Pending => None,
                _ => now,
            };
            TaskStep { at, ..step }
        })
        .collect()
}

/// `steps` with each line trimmed, when they make a Plan; why not, when
/// they do not, in words that say how to mend it.
fn checked(steps: Vec<TaskStep>) -> Result<Vec<TaskStep>, Refusal> {
    if steps.len() > STEPS {
        return Err(Refusal::invalid(format!(
            "A Plan has at most {STEPS} steps: your Person reads it at a glance. \
             Join the small ones."
        )));
    }
    steps
        .into_iter()
        .map(
            |TaskStep {
                 text, state, needs, ..
             }| {
                let text = a_line(&text, STEP, "step")?.to_owned();
                let needs = match (state, needs) {
                    (TaskStepState::Waits, Some(needs)) => {
                        Some(a_line(&needs, NEEDS, "step's `needs`")?.to_owned())
                    }
                    (TaskStepState::Waits, None) => {
                        return Err(Refusal::invalid(
                            "A step that waits says in `needs` what your Person is to do.",
                        ));
                    }
                    // What a step needed is said no more once it waits no more.
                    (_, _) => None,
                };
                Ok(TaskStep {
                    text,
                    state,
                    needs,
                    at: None,
                })
            },
        )
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn step(text: &str, state: TaskStepState, needs: Option<&str>) -> TaskStep {
        TaskStep {
            text: text.to_owned(),
            state,
            needs: needs.map(str::to_owned),
            at: None,
        }
    }

    #[test]
    fn a_step_that_waits_says_what_the_person_is_to_do() {
        let waits = step("Amend the ADR", TaskStepState::Waits, None);
        assert!(checked(vec![waits]).is_err());
        let said = step(" Amend the ADR ", TaskStepState::Waits, Some(" Read #1 "));
        let kept = checked(vec![said]).unwrap();
        assert_eq!(kept[0].text, "Amend the ADR");
        assert_eq!(kept[0].needs.as_deref(), Some("Read #1"));
    }

    #[test]
    fn a_step_that_waits_no_more_needs_nothing() {
        let done = step("Amend the ADR", TaskStepState::Done, Some("Read #1"));
        assert_eq!(checked(vec![done]).unwrap()[0].needs, None);
    }

    #[test]
    fn a_step_is_where_it_last_changed() {
        let (was, now) = (ItemId::new(), ItemId::new());
        let kept = vec![
            TaskStep {
                at: Some(was),
                ..step("Write the ADR", TaskStepState::Done, None)
            },
            TaskStep {
                at: Some(was),
                ..step("Build it", TaskStepState::InProgress, None)
            },
        ];
        let said = vec![
            // What an Agent says of a place is not read.
            TaskStep {
                at: Some(now),
                ..step("Write the ADR", TaskStepState::Done, None)
            },
            step("Build it", TaskStepState::Done, None),
            step("Try it", TaskStepState::Pending, None),
            step("Ask Roma", TaskStepState::Waits, Some("Say ok")),
        ];
        let at: Vec<_> = placed(said, &kept, Some(now))
            .into_iter()
            .map(|step| step.at)
            .collect();
        assert_eq!(at, [Some(was), Some(now), None, Some(now)]);
    }

    #[test]
    fn a_plan_is_short_and_its_steps_one_line() {
        let many = (0..=STEPS)
            .map(|at| step(&format!("Step {at}"), TaskStepState::Pending, None))
            .collect();
        assert!(checked(many).is_err());
        let lines = step("One\ntwo", TaskStepState::Pending, None);
        assert!(checked(vec![lines]).is_err());
        let long = step(&"a".repeat(STEP + 1), TaskStepState::Pending, None);
        assert!(checked(vec![long]).is_err());
    }
}
