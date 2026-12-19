//! What the browser writes to the machine's log, declared once
//! ([`Fact`]), and what each says: the road `asks.rs` takes to the Tasks.

use crate::Lent;
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use ts_rs::TS;

banda_kernel::facts! {
    /// What the browser writes, each about a Task: its Question asked,
    /// answered or gone, and a tab lent to it.
    pub enum Fact in "browser/", version 1 {
        #[serde(rename = "browser.asked")]
        Asked(Asking),
        #[serde(rename = "browser.heard")]
        Heard(Heard),
        #[serde(rename = "browser.unasked")]
        Unasked(Unasked),
        #[serde(rename = "browser.lent")]
        Lent(Lent),
    }
}

/// `browser.asked`: of a site, or of the setup.
#[derive(Serialize, Deserialize, TS)]
#[serde(untagged)]
#[ts(export, export_to = "browser/")]
pub enum Asking {
    Site(Asked),
    Setup(AskedSetup),
}

impl Asking {
    /// The ID its Question's item takes.
    pub fn ask(&self) -> &str {
        match self {
            Asking::Site(asked) => &asked.ask,
            Asking::Setup(asked) => &asked.ask,
        }
    }
}

/// The fact `browser.asked`, about a Thread: its Agent's call came to
/// `site`, which the Person has not said of, and the Thread asks them.
/// `ask` is the ID its Question's item takes.
#[derive(Serialize, Deserialize, TS)]
#[ts(export, export_to = "browser/")]
pub struct Asked {
    pub thread: String,
    pub ask: String,
    pub site: String,
    /// Of a tab the Person lent from their window, signed in as them.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[ts(optional, as = "Option<bool>")]
    pub yours: bool,
    pub title: String,
    pub note: String,
    pub choices: [Choice; 3],
}

/// The fact `browser.asked`, about a Thread whose Agent's call found the
/// browser not set up: `setup` says it is that Question.
#[derive(Serialize, Deserialize, TS)]
#[ts(export, export_to = "browser/")]
pub struct AskedSetup {
    pub thread: String,
    pub ask: String,
    #[ts(type = "true")]
    pub setup: bool,
    pub title: String,
    pub note: String,
    pub choices: [Choice; 2],
}

/// One answer `browser.asked` offers.
#[derive(Serialize, Deserialize, TS)]
#[ts(export, export_to = "browser/")]
pub struct Choice {
    #[ts(type = "string")]
    pub id: Cow<'static, str>,
    #[ts(type = "string")]
    pub name: Cow<'static, str>,
    pub allows: bool,
    pub always: bool,
}

/// The fact `browser.heard`, about a Thread: the Person's answer to
/// `ask` holds now, and `says` is what its Agent is told.
#[derive(Serialize, Deserialize, TS)]
#[ts(export, export_to = "browser/")]
pub struct Heard {
    pub thread: String,
    pub ask: String,
    pub says: String,
}

/// The fact `browser.unasked`, about a Thread: what `ask` asked of is
/// gone, every tab it was asked on closed, and its Question closes.
#[derive(Serialize, Deserialize, TS)]
#[ts(export, export_to = "browser/")]
pub struct Unasked {
    pub thread: String,
    pub ask: String,
}
