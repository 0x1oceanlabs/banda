//! The model's words a sub-agent carries (ADR 0103): where its work
//! stands, the lane its Thread keeps of it and what its Pane reads. Kept
//! apart from `model.rs` for its size; the model's, as the rest.

use super::{CrewId, Item, SubagentId, ThreadId, TurnId};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Where a sub-agent's work stands, in Banda's words (ADR 0103, decision
/// 3).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "agents/")]
pub enum SubagentState {
    /// It works.
    Running,
    /// It waits for its Person to answer its Question.
    Asks,
    /// It finished.
    Done,
    /// It ended without finishing what it was given.
    Failed,
    /// The Person, its Thread's Agent or its parent stopped it.
    Stopped,
    /// A Crew's agent waits for a slot. No lane is in it before Crews come
    /// (ADR 0103, step 4).
    Queued,
    /// It was cut off from Banda: by a restart, its Harness stopping, or
    /// Banda letting go of its process. A state the Harness says later
    /// undoes it.
    Lost,
}

impl SubagentState {
    /// Whether it is at work: it runs or asks. Fork and rewind wait for
    /// such a lane, as for a turn that runs (ADR 0103, Open questions).
    pub fn works(self) -> bool {
        matches!(self, SubagentState::Running | SubagentState::Asks)
    }
}

/// A sub-agent as its Thread keeps it: a lane of the Thread, with a slice
/// of its entries of its own (ADR 0103, decisions 4 and 10). It keeps no
/// counts and nothing of what it does now: those come from its entries.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "agents/")]
pub struct Subagent {
    pub id: SubagentId,
    /// The turn it started in; a nested one's is its root's, so a rewind
    /// takes a whole tree with its turn.
    pub turn: TurnId,
    /// The sub-agent that started it, when one did.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<SubagentId>,
    /// What its parent calls it, as the Harness says; empty once the
    /// Harness cleared it.
    pub title: String,
    /// What it is for, as the Harness says: "Explore", "general-purpose".
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role: Option<String>,
    /// The model it runs on, when the Harness says.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    pub state: SubagentState,
    /// Why it ended as it did, in plain words, when that is worth saying.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
    /// It may be stopped alone, as the Harness allows
    /// (`capabilities.cancel`).
    pub can_stop: bool,
    /// When it started, in milliseconds since the epoch.
    #[ts(type = "number")]
    pub started: i64,
    /// When it ended, the same way; none while it is at work.
    #[ts(optional, type = "number")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ended: Option<i64>,
    /// The brief it was given as it started. A Task's latest page may leave
    /// it and `report` out (`TaskAsk::joins`).
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prompt: Option<String>,
    /// What it reported back as it went idle.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub report: Option<String>,
    /// The Crew it works in, when Claude's raw frames tie it to one by its
    /// task (ADR 0103, decision 10).
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub crew: Option<CrewId>,
    /// Its phase in that Crew, by the phase's index.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub phase: Option<u16>,
    /// It runs in the background: its parent's turn need not wait for it.
    #[ts(optional, as = "Option<bool>")]
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub background: bool,
}

/// A sub-agent as its Pane, or its row opened in place, reads it
/// (`agents.subagent`): its own entries and the Questions it asked, and
/// its own sub-agents, one level down. It is current at `at`, as a
/// Thread's view is.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "agents/")]
pub struct SubagentView {
    #[ts(type = "number")]
    pub at: i64,
    /// The Thread it works in.
    pub thread: ThreadId,
    pub subagent: Subagent,
    pub items: Vec<Item>,
    /// The sub-agents it started, in the order they started.
    pub subagents: Vec<Subagent>,
}
