//! The model's words of a Thread's divider (ADR 0078, #3529): how it
//! moved, and what else changed of who runs it. Kept apart from
//! `model.rs` for its size; the model's, as the rest.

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
    /// The model it runs in its place, by its name, beside `missing` when
    /// `model` does not say it already.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub instead: Option<String>,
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
    /// Its Person cleared the conversation, beside a `session` that starts
    /// afresh (#4733).
    #[ts(optional, as = "Option<bool>")]
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub cleared: bool,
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

/// How a Thread went on as it moved (ADR 0078).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[ts(export, export_to = "agents/")]
pub enum Moved {
    /// To another account of its Harness, in the same session: only the
    /// prompt cache and the hidden reasoning are lost (decision 4).
    Same,
    /// To another Harness, which started a session of its own with the
    /// history Banda handed it (decision 5).
    Handoff {
        #[serde(flatten)]
        handed: Handed,
    },
    /// Back to a Harness the Thread ran on before, which goes on with its
    /// own session and was handed only what it missed.
    Back {
        #[serde(flatten)]
        handed: Handed,
    },
}

/// What of a Thread's history went to the Harness it moved to.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "agents/")]
pub struct Handed {
    /// Messages, plans and Questions that went.
    pub messages: u32,
    /// Tool calls that went, as text.
    pub tools: u32,
    /// About how many tokens went.
    pub tokens: u32,
    /// Entries left out, which the Agent reads with `read`.
    pub left_out: u32,
}
