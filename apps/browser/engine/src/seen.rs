//! One of the browser's tabs as a list says it, an Agent's or the
//! Person's (`browser.tabs`, `browser.following`), and where it runs.

use crate::{Driving, Handed, Question};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// One of the browser's tabs, as an Agent sees it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "browser/")]
pub struct SeenTab {
    /// What the other tools name it by, while Banda runs.
    pub id: u32,
    pub url: String,
    pub title: String,
    /// Whether an Agent drives it now.
    pub driven: bool,
    /// Whether the Person lent it the asking Agent's Thread: a tab of
    /// theirs, signed in to their sites, until they take it back.
    #[serde(default)]
    pub lent: bool,
    /// Where it runs: in the window, unless it says.
    #[serde(default)]
    pub place: TabPlace,
    /// Of a machine's tab, to the Person alone: the Agent whose call came
    /// to it last, and its step, as a watch's `state` says them, without
    /// where its hands went. It stays after that Agent's turn ended. Of a
    /// tab lent from their window that `asks`, the Agent whose Task asks,
    /// with no step (#3027); its `url` then says the address it waits to
    /// load on that site, as the Question does, and nothing where it waits
    /// for none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub driving: Option<Driving>,
    /// Of a machine's tab, to the Person alone: whether `driving`'s Agent
    /// is in it now, as its own call came here last of the machine's
    /// tabs (#4257), said of each machine's tab `driving` names (#4268).
    /// A machine older than that says it only where it is: none may be
    /// either there.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub here: Option<bool>,
    /// Of a machine's tab, to the Person alone: its page's icon, as a
    /// `data:` image the driver read as the page loaded, of 16 KB at most
    /// (#4343).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub icon: Option<String>,
    /// Of a tab with an icon, on a stream asked `once` (#4349): a short
    /// key of its image, the same for the same image. One that stream
    /// said already comes without its `icon`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub icon_key: Option<String>,
    /// Of a machine's tab, or one lent from the Person's window, to the
    /// Person alone: the site that Agent may not use yet, when its Task
    /// asks the Person for the site of this page.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub asks: Option<String>,
    /// The Question in that Agent's Task that asks for `asks`, which
    /// `agents.answer` answers: `once`, `always` or `deny`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub question: Option<Question>,
    /// Of a machine's tab, to the Person alone: the Agent they stopped
    /// there, by its id, until they let it drive again.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub stopped: Option<String>,
    /// Of a machine's tab, to the Person alone: the Agent that handed it
    /// to them, and for what, until they hand it back.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub handed: Option<Handed>,
}

/// Where a tab runs (ADR 0132, decision 1).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "browser/")]
pub enum TabPlace {
    /// In the window open on this machine, which shows it.
    #[default]
    Window,
    /// In this machine's Chromium, with no window: a Pane shows it from
    /// `browser.watch`.
    Machine,
}
