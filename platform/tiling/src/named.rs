//! What a Pane is called where it is listed, as the arrangement keeps it
//! for every client (ADR 0143, decision 5): its title, a quieter detail
//! and what closing it ends (#4311).

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// What a Pane is called where it is listed: its title and a quieter
/// detail, as a terminal's program and folder; and what closing it ends,
/// as the program that terminal runs, which a client asks about first
/// where the Pane has said nothing to it yet (#4311).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS, JsonSchema)]
#[ts(export_to = "workspaces/")]
pub struct Named {
    pub title: String,
    pub detail: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub ends: Option<String>,
}

/// The longest each of a Pane's words is kept: a line of a list.
pub(crate) const NAME_CHARS: usize = 200;

/// A name as the arrangement keeps it: each word as long as a line of a
/// list at most. A title of no words says none, so its kind names it:
/// the one place that says so, for every client.
pub(crate) fn kept_name(named: Option<Named>) -> Option<Named> {
    let clip = |word: String| word.chars().take(NAME_CHARS).collect::<String>();
    named
        .map(|named| Named {
            title: clip(named.title),
            detail: named.detail.map(clip),
            ends: named.ends.map(clip),
        })
        .filter(|named| !named.title.trim().is_empty())
}
