//! The steps of a Task's Plan (ADR 0163) and of what an Agent means to
//! do in a turn, as its Harness lists them. Kept apart from `model.rs`
//! for its size; the model's, as the rest.

use super::ItemId;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// One step of a Task's Plan: a line of its work, and where it stands.
// ADR 0163.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
#[ts(export, export_to = "agents/")]
pub struct TaskStep {
    /// One short line, at most 120 characters, in your Person's
    /// language: an outcome, not a command.
    pub text: String,
    pub state: TaskStepState,
    /// What your Person is to do, in one line of at most 200 characters:
    /// a step that `waits` says it, and no other step does.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub needs: Option<String>,
    /// Where in the Task it last changed: the Task's last item then, so
    /// its Person goes there from the step. Banda keeps it; what an
    /// Agent says here is not read.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(skip)]
    pub at: Option<ItemId>,
}

/// Where a step of a Task's Plan stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "agents/")]
pub enum TaskStepState {
    /// To do.
    Pending,
    /// The one you do now.
    InProgress,
    Done,
    /// It waits for your Person, as `needs` says.
    Waits,
}

/// One step of what an Agent means to do in a turn, as its Harness lists
/// it: the Task's messages show them as Steps.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "agents/")]
pub struct PlanStep {
    pub text: String,
    pub state: StepState,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "agents/")]
pub enum StepState {
    Pending,
    InProgress,
    Done,
}
