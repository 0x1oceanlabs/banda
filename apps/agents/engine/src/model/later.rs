//! The model's words a put-off Task carries (ADR 0074): its Later, and
//! what woke it. Kept apart from `model.rs` for its size; the model's, as
//! the rest.

use super::TurnId;
use banda_kernel::Participant;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// A Thread put away by its Person, or by its own Agent, until a time,
/// until the turn that ran ended, or, its Person's, Someday (ADR 0074;
/// ADR 0098, decision 12). It sleeps until it ends, unless `woke` says what woke it first: a reader compares `until` with
/// now, and no fact says that the time came.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "agents/")]
pub struct Later {
    /// When it was put off, in milliseconds since the epoch.
    #[ts(type = "number")]
    pub at: i64,
    pub by: Participant,
    /// When it wakes, in milliseconds since the epoch; none: when the turn
    /// that ran ends, or, with `someday`, never by itself.
    #[ts(optional, type = "number")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub until: Option<i64>,
    /// Someday (ADR 0098, decision 12): no time, and it never wakes by
    /// itself, only as something calls its Person or they wake it.
    #[ts(as = "Option<bool>", optional)]
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub someday: bool,
    /// What woke it, and when: its time, or what came first.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub woke: Option<Woke>,
    /// The failed turn that goes again as its time comes: a usage limit's
    /// reset (ADR 0074, decision 8). Cleared once it went.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resume: Option<TurnId>,
    /// What its Person has seen of it waking by itself (ADR 0074,
    /// decisions 3 and 7; ADR 0096): kept here, beside the Later, so
    /// every window and machine reads the same.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub woke_seen: Option<WokeSeen>,
    /// Whether news that would have opened a turn of an Arc waits for it to
    /// wake (`wakes::put_off`): the engine's own, which the contract does not name.
    #[ts(skip)]
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub news: bool,
}

/// When a [`Later`] ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Until {
    /// At a moment, in milliseconds since the epoch.
    At(i64),
    /// When the turn that ran ends.
    Done,
    /// Never by itself (ADR 0098, decision 12).
    Someday,
}

impl Later {
    /// Whether an Arc under it is stopped: its Person put it off themselves,
    /// and not until the turn that runs is done, which is no stop; nothing
    /// woke it.
    pub fn stops(&self) -> bool {
        matches!(self.by, Participant::Person(_))
            && self.woke.is_none()
            && self.ends() != Until::Done
    }

    /// When it ends.
    pub fn ends(&self) -> Until {
        match (self.until, self.someday) {
            (Some(at), _) => Until::At(at),
            (None, true) => Until::Someday,
            (None, false) => Until::Done,
        }
    }
}

impl Until {
    /// `Later.until` and `Later.someday`, as kept: the other way of
    /// [`Later::ends`].
    pub fn kept(self) -> (Option<i64>, bool) {
        match self {
            Until::At(at) => (Some(at), false),
            Until::Done => (None, false),
            Until::Someday => (None, true),
        }
    }
}

/// What a Person has seen of a Thread that woke by itself. It moves
/// forward only: `seen`, then `dismissed`.
#[derive(
    Clone,
    Copy,
    Debug,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Serialize,
    Deserialize,
    TS,
    schemars::JsonSchema,
)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "agents/")]
pub enum WokeSeen {
    /// They looked at it: the sidebar's row no longer says it woke.
    Seen,
    /// They dismissed its Pane's "Woke at" line too.
    Dismissed,
}

/// What woke a put-off Thread, and when.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "agents/")]
pub struct Woke {
    #[ts(type = "number")]
    pub at: i64,
    pub by: Wake,
}

/// Why a put-off Thread woke: its time came, or what came first (ADR
/// 0074, decision 3).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "agents/")]
pub enum Wake {
    /// It asks its Person: a Question waits.
    Question,
    /// A turn failed.
    Failure,
    /// Its Person wrote to it.
    Message,
    /// The turn it slept through ended.
    Done,
    /// Someone woke it with `agents.wake`.
    Woken,
    /// Its time came: the host wrote it, as the one who put it off.
    Time,
    /// The last thing it waited on ended, as a pull request merged or
    /// closed (ADR 0159): only one its Agent put off wakes so.
    Waited,
}
