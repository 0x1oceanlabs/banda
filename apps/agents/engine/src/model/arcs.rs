//! The model's words of an Arc as each Project answers for it (ADR 0185,
//! ADR 0227), and how what Projects answered everywhere reads. Kept apart
//! from `model.rs` for its size; the model's, as the rest.

use super::{ItemId, ThreadId};
use banda_kernel::{AgentId, Code, ProjectId, ReadEverywhere, decode};
use schemars::JsonSchema;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// What kind a Task is (ADR 0185): an ordinary one, or an Arc, which keeps
/// its Person's work in view. Only `arcs.rs` writes it: for
/// `agents.make_arc` and a new Arc's `agents.send`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export, export_to = "agents/")]
pub enum TaskKind {
    Arc,
    /// An ordinary Task; a kind a newer engine names is read as one.
    #[default]
    #[serde(other)]
    Task,
}

impl TaskKind {
    pub fn is_task(&self) -> bool {
        *self == TaskKind::Task
    }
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
    /// What it asked to be told of other Tasks (ADR 0220): `started`,
    /// `person`, or a Project's ID; not said by an engine before, whose
    /// Arcs are told of every Project they hear.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub asked: Option<Vec<String>>,
    /// Never said: every Arc is equal (ADR 0227). An engine from before
    /// says it of its Person's main one, and nothing here reads it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[ts(optional, as = "Option<bool>")]
    pub main: bool,
    /// Never said, as an engine from before says it of a main Arc whose
    /// Project is not trusted, so nothing wakes it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[ts(optional, as = "Option<bool>")]
    pub asleep: bool,
    /// Its Person put it in the Archive for themselves alone (#3425): it
    /// is woken as before, and is none of those they have listed.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[ts(optional, as = "Option<bool>")]
    pub archived: bool,
    /// Its title, and its Agent: for a Task handed on to it or by it (ADR
    /// 0227, decision 8). Not said by an engine from before.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub agent: Option<AgentId>,
}

/// What an Arc is set to hear, as its list says it (#3912). That none of it
/// wakes one whose Project is not trusted is that Project's to say.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export_to = "agents/")]
#[serde(rename_all = "snake_case")]
pub enum Hears {
    /// The Tasks of every Project.
    Every,
    /// Those of these Projects alone.
    Projects(Vec<ProjectId>),
}

/// What `read` gathered, decoded; whether each Project that was asked
/// answered, not so where none was as whom the Agent's Task is for went
/// unread; and whether each machine was reached: so too where this one
/// keeps its Agent from the others.
pub fn gathered<T: DeserializeOwned>(read: ReadEverywhere) -> (Vec<T>, bool, bool) {
    let (reached, asked) = match &read.elsewhere {
        Ok(elsewhere) => (elsewhere.iter().all(|one| one.read.is_some()), true),
        Err(refused) => (true, refused.code != Code::Busy),
    };
    let mut answers = read.here;
    for one in read.elsewhere.into_iter().flatten() {
        answers.extend(one.read.unwrap_or_default());
    }
    let (mut all, mut answered) = (Vec::new(), asked);
    for answer in answers {
        match decode::<Vec<T>>(answer) {
            Ok(found) => all.extend(found),
            Err(_) => answered = false,
        }
    }
    (all, answered, reached)
}

/// Another Task's Question a Task points at in its own Thread (ADR 0191,
/// decision 4; #3493): by its ids alone, no copy of its words. The window
/// reads the Question where it is and draws it in place.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "agents/")]
pub struct Pointer {
    pub project: ProjectId,
    pub task: ThreadId,
    pub item: ItemId,
}
