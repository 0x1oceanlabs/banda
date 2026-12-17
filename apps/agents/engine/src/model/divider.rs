//! The model's words of a Thread's divider (#3529): what else changed of
//! who runs it. Kept apart from `model.rs` for its size; the model's, as
//! the rest.

use super::Mode;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// What else changed of who runs a Thread, as its divider says beside
/// its account (#3529): only what differs from its turn before.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "agents/")]
pub struct Changed {
    /// The model it runs now, by its name, and the one it ran.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<Was>,
    /// The model its Person chose, by the Task's word, which the Harness
    /// does not offer here: what runs is no choice of theirs.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub missing: Option<String>,
    /// The machine it runs on now, by its name, and the one it ran on.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub machine: Option<Was>,
    /// How freely it runs now, where that changed.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mode: Option<Mode>,
    /// What became of its session.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session: Option<SessionWent>,
}

impl Changed {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}

/// What a thing is now, and what it was.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "agents/")]
pub struct Was {
    pub from: String,
    pub to: String,
}

/// What became of a Thread's session, as its divider says.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "agents/")]
pub enum SessionWent {
    /// Its Harness could not pick it up: it starts afresh and remembers
    /// nothing said before.
    Afresh,
    /// Its Harness compacted it: what was said before is summarised.
    Compacted,
}
