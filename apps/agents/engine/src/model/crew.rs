//! The model's words of a Crew (ADR 0103, decision 2): as its Thread
//! keeps it, as its Pane and its list read it, and as the Question to
//! start it shows it. Kept apart from `model.rs` for its size; the
//! model's, as the rest.

use super::{CrewId, Item, SubagentId, SubagentState, ThreadId, TurnId};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// A Crew as its Thread keeps it (ADR 0103, decisions 2, 9 and 10): its
/// script's title, description and phases, and each agent the script
/// called so far, as Claude's raw frames last said them.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "agents/")]
pub struct Crew {
    pub id: CrewId,
    /// The turn it started in.
    pub turn: TurnId,
    /// Its script's name: "audit-routes".
    pub title: String,
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// Its phases, as its script names them, in order.
    pub phases: Vec<Phase>,
    /// The agents its script called, by phase, each in the order of its
    /// index there; a phase's agents grow as the script calls them.
    pub agents: Vec<CrewAgent>,
    pub state: CrewState,
    /// Why it ended as it did, when that is worth saying.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
    /// When it started, in milliseconds since the epoch.
    #[ts(type = "number")]
    pub started: i64,
    /// When it ended, the same way; none while it works.
    #[ts(optional, type = "number")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ended: Option<i64>,
    /// How many tokens its agents used, as Claude last said.
    #[ts(optional, type = "number")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tokens: Option<u64>,
    /// What its script last logged, when a frame carries it.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub log: Option<String>,
    /// Its script, for View script.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub script: Option<String>,
    /// What it gave back as it ended: its output file, read once, at most
    /// 64 KB. None when it gave none.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub result: Option<String>,
    /// The turn Claude went on with by itself after it ended, once its
    /// usage names the Crew's run.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub went_on: Option<TurnId>,
}

/// Where a Crew stands, in Banda's words (ADR 0103, decision 3).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "agents/")]
pub enum CrewState {
    /// Its script runs.
    Working,
    /// Its script finished.
    Done,
    /// Its script failed.
    Failed,
    /// It was stopped: by Claude, or by the Thread's Stop.
    Stopped,
    /// It was cut off from Banda, as a sub-agent is (decision 3).
    Lost,
}

impl CrewState {
    /// Whether it works.
    pub fn works(self) -> bool {
        self == CrewState::Working
    }
}

/// One step of a Crew, as its script names it: "Scan", "Fix", "Verify".
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "agents/")]
pub struct Phase {
    /// From 1, as Claude counts them.
    pub index: u16,
    pub title: String,
    /// What the script's `meta` says the phase does.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
}

/// One agent a Crew's script called, as Claude's raw frames say it. It is
/// no lane: its work is in Claude's transcript (ADR 0103, decision 22).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "agents/")]
pub struct CrewAgent {
    /// Its place in its phase, from 1; an agent of a pipeline keeps it from
    /// phase to phase.
    pub index: u32,
    pub label: String,
    /// Its phase, by the phase's index.
    pub phase: u16,
    /// Queued while it waits for a slot.
    pub state: SubagentState,
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    /// Which try this is, from 1.
    pub attempt: u16,
    #[ts(optional, type = "number")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tokens: Option<u64>,
    /// How many tool calls it made.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub calls: Option<u32>,
    /// How long it took, in milliseconds.
    #[ts(optional, type = "number")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub took: Option<i64>,
    /// When it started, in milliseconds since the epoch; none while queued.
    #[ts(optional, type = "number")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub started: Option<i64>,
    /// The start of its brief.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prompt: Option<String>,
    /// The start of what it gave back.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub result: Option<String>,
    /// What it last did: its last tool and what that worked on.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last: Option<String>,
    /// Why it failed or stopped, as Claude says.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
    /// Its lane, when it is one of the Thread's sub-agents.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lane: Option<SubagentId>,
}

/// A Crew Claude asks to start, as its script's `meta` says it (ADR 0103,
/// decision 30): what the Question to start it shows.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "agents/")]
pub struct CrewStart {
    pub title: String,
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    pub phases: Vec<Phase>,
    /// The script, for View script.
    pub script: String,
}

/// A Crew as its Pane reads it (`agents.crew`), current at `at`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "agents/")]
pub struct CrewView {
    #[ts(type = "number")]
    pub at: i64,
    /// The Thread it works in.
    pub thread: ThreadId,
    pub crew: Crew,
    /// What its agents did between turns, as the Thread shows it too:
    /// their calls and the Questions they asked.
    pub items: Vec<Item>,
}

/// A Thread's Crew at work as its list says it (ADR 0103, decisions 10 and
/// 32): "Crew ‹title› · ‹phase› ‹done›/‹of›".
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "agents/")]
pub struct CrewBrief {
    pub title: String,
    /// The phase of the agent that started last; empty before any did.
    pub phase: String,
    /// That phase's agents done.
    pub done: u16,
    /// That phase's agents so far: it grows as the script calls them.
    pub of: u16,
}

/// A Crew a Thread's latest turn went on from, as its call says it (ADR
/// 0103, decision 33).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "agents/")]
pub struct CrewEnded {
    pub title: String,
    pub state: CrewState,
    /// How many of its agents failed.
    pub failed: u16,
}
