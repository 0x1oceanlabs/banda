//! What is left of posting an answer on its Question's page, taken back on
//! 2026-12-21 (#4297): a log may hold its facts and a Banda of a Stable
//! from before calls its method (ADR 0183, decision 7), so their shapes
//! stay as they were. Nothing writes them, and all of it goes once
//! `PROTOCOLS`' min has passed v0.5341.0's max.

use super::ItemId;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// How the post of an answer stood, as an older log says it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "state", rename_all = "snake_case")]
#[ts(export, export_to = "agents/")]
pub enum Posted {
    Posting {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        attempt: Option<String>,
    },
    Posted {
        url: String,
    },
    NotPosted {
        why: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        attempt: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        uncertain: Option<bool>,
    },
}

/// What an older window asks `agents.post`.
#[derive(Deserialize, TS, JsonSchema)]
#[ts(export_to = "agents/")]
pub struct PostAgain {
    pub item: ItemId,
    #[serde(default)]
    #[ts(optional)]
    pub attempt: Option<String>,
}
