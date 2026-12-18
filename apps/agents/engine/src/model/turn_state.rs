//! The model's word for where a turn stands, and what it answers to code
//! outside the turn core (#3189). Kept apart from `model.rs` for its size;
//! the model's, as the rest.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "agents/")]
pub enum TurnState {
    /// Waiting for the Agent's earlier turns.
    Queued,
    Running,
    /// The Agent finished.
    Done,
    /// A Person stopped it.
    Stopped,
    /// The Harness failed it or could not run it.
    Failed,
    /// The engine stopped while it ran.
    Interrupted,
    /// A Person took its message back before it ran.
    Withdrawn,
}

/// What a turn's state answers, for code outside the turn core (#3189):
/// it asks these, never a state by its name, so what each state means
/// is said once.
impl TurnState {
    /// Whether it waits for the Agent's earlier turns.
    pub fn queued(self) -> bool {
        self == TurnState::Queued
    }

    /// Whether it runs now.
    pub fn running(self) -> bool {
        self == TurnState::Running
    }

    /// Whether it has yet to end: it waits or runs.
    pub fn ongoing(self) -> bool {
        self.queued() || self.running()
    }

    /// Whether the Agent finished it.
    pub fn done(self) -> bool {
        self == TurnState::Done
    }

    /// Whether a Person stopped it.
    pub fn stopped(self) -> bool {
        self == TurnState::Stopped
    }

    /// Whether the Harness failed it or could not run it.
    pub fn failed(self) -> bool {
        self == TurnState::Failed
    }

    /// Whether it ended as no one asked: it failed, or the engine stopped
    /// while it ran.
    pub fn went_wrong(self) -> bool {
        self.failed() || self == TurnState::Interrupted
    }

    /// Whether a Person took its message back before it ran.
    pub fn withdrawn(self) -> bool {
        self == TurnState::Withdrawn
    }
}
