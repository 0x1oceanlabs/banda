//! An Agent's own modes, as a Task's menu lists them (ADR 0200). Kept
//! apart from `model.rs` for its size; the model's, as the rest.

use super::Mode;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// One of the Agent's own modes, by its own id, name and line.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "agents/")]
pub struct OwnMode {
    /// The Agent's own, sent back as it is to pick it (`Settings::own_mode`).
    pub id: String,
    pub name: String,
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub about: Option<String>,
    /// How freely it lets the Agent act; none for a mode Banda does not
    /// know, which claims nothing (ADR 0200, decision 2).
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shield: Option<Shield>,
}

/// How freely a mode lets its Agent act: Banda's four modes, one for one,
/// so the window's own words never name an Agent's mode.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "agents/")]
pub enum Shield {
    /// It asks before any change.
    Asks,
    /// It edits files without asking, and asks before anything else.
    Edits,
    /// It decides itself when to ask.
    Decides,
    /// It asks nothing.
    Full,
}

impl From<Shield> for Mode {
    fn from(shield: Shield) -> Mode {
        match shield {
            Shield::Asks => Mode::Supervised,
            Shield::Edits => Mode::AcceptEdits,
            Shield::Decides => Mode::Auto,
            Shield::Full => Mode::FullAccess,
        }
    }
}

impl From<Mode> for Shield {
    fn from(mode: Mode) -> Shield {
        match mode {
            Mode::Supervised => Shield::Asks,
            Mode::AcceptEdits => Shield::Edits,
            Mode::Auto => Shield::Decides,
            Mode::FullAccess => Shield::Full,
        }
    }
}
