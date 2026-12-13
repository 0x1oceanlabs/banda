//! The model's words of an Arc as each Project answers for it (ADR 0185,
//! ADR 0187), and how what Projects answered everywhere reads. Kept apart
//! from `model.rs` for its size; the model's, as the rest.

use super::ThreadId;
use banda_kernel::{ProjectId, ReadEverywhere, decode};
use schemars::JsonSchema;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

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
    /// Whether it is its Person's main Arc (ADR 0187).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[ts(optional, as = "Option<bool>")]
    pub main: bool,
    /// Whether its Project is not trusted, so nothing wakes it: only the
    /// main Arc is said so, as no other is elected main while it is.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[ts(optional, as = "Option<bool>")]
    pub asleep: bool,
}

/// What `read` gathered, decoded; whether each Project that was asked
/// answered, and whether each machine was reached.
pub fn gathered<T: DeserializeOwned>(read: ReadEverywhere) -> (Vec<T>, bool, bool) {
    let reached = read.elsewhere.iter().all(|one| one.read.is_some());
    let mut answers = read.here;
    for one in read.elsewhere {
        answers.extend(one.read.unwrap_or_default());
    }
    let (mut all, mut answered) = (Vec::new(), true);
    for answer in answers {
        match decode::<Vec<T>>(answer) {
            Ok(found) => all.extend(found),
            Err(_) => answered = false,
        }
    }
    (all, answered, reached)
}
