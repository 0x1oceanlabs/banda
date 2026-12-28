//! The browser module's tool request and answer types, exported for
//! TypeScript and MCP tool schemas.

use crate::SeenTab;
use banda_kernel::Picture;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// What became of a tab the Person lent a Thread (ADR 0083, decision 4).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "browser/")]
pub enum Lending {
    /// The Person lent the Thread the tab.
    Lent,
    /// The Person took it back.
    Back,
    /// The tab closed.
    Closed,
    /// The Thread's session ended.
    Session,
}

/// What `browser.lent` is told: the Thread, the title of the tab's page,
/// and what became of its lend.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[ts(export, export_to = "browser/")]
pub struct LentAsk {
    pub thread: String,
    pub title: String,
    pub lending: Lending,
}

/// The fact `browser.lent`, about a Thread: a tab its Person lent it, or
/// the end of that lend, in a line the Thread shows and its Agent reads
/// before its next message.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "browser/")]
pub struct Lent {
    pub thread: String,
    /// The line, as its Person reads it: `You lent this Thread a tab ·
    /// “Fix login redirect #598”`.
    pub notice: String,
}

/// Which tab a tool reads or acts in.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[ts(export, export_to = "browser/")]
pub struct OneTab {
    /// The tab's id, as `browser_tabs` lists it.
    pub tab: u32,
}

/// The Agent whose Task left this machine (`browser.left`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[ts(export, export_to = "browser/")]
pub struct LeftAgent {
    #[schemars(with = "String")]
    pub agent: banda_kernel::AgentId,
}

/// Where `browser_open` opens a tab.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[ts(export, export_to = "browser/")]
pub struct Open {
    /// The address, with http:// or https://; with none, a blank tab.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub url: Option<String>,
}

/// Where `browser_navigate` takes a tab.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[ts(export, export_to = "browser/")]
pub struct Navigate {
    /// The tab's id, as `browser_tabs` lists it.
    pub tab: u32,
    /// An address, with http:// or https://; or `back`, `forward` or
    /// `reload`.
    pub to: String,
}

/// What `browser_act` does.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "browser/")]
pub enum Action {
    Click,
    DoubleClick,
    /// Types `text` key by key, as a Person does.
    Type,
    /// Puts `text` in a field, in place of what it had.
    Fill,
    /// Chooses `values` in a list, by their values or labels.
    Select,
    /// Presses `key`, in the element of `ref` or where the focus is.
    Press,
    Hover,
    /// Scrolls the element of `ref` into view, or the page a screen
    /// `down` or `up`.
    Scroll,
    /// Drags the element of `ref` onto the element of `to`.
    Drag,
    /// Presses `ref`, an upload button or file field, and gives the
    /// page `files`.
    Upload,
    /// Answers the page dialog named by `dialog`.
    DialogAccept,
    DialogDismiss,
}

/// Which way `scroll` scrolls a page.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "browser/")]
pub enum Direction {
    Down,
    Up,
}

/// One action of `browser_act`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[ts(export, export_to = "browser/")]
pub struct Act {
    /// The tab's id, as `browser_tabs` lists it.
    pub tab: u32,
    pub action: Action,
    /// The element's ref, as e12. All but press, scroll and the dialog
    /// answers need one.
    #[serde(default, rename = "ref", skip_serializing_if = "Option::is_none")]
    #[ts(optional, rename = "ref")]
    pub target: Option<String>,
    /// The ID of the page dialog to answer, from the last snapshot or
    /// action.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub dialog: Option<String>,
    /// What type and fill put in, or the text accepting a prompt submits.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub text: Option<String>,
    /// What select chooses.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub values: Option<Vec<String>>,
    /// What press presses, as Enter, Tab, ArrowDown or Control+A. A
    /// press of one of Banda's keys, as Alt+W or ControlOrMeta+L, is
    /// refused.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub key: Option<String>,
    /// The ref drag drops on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub to: Option<String>,
    /// Which way scroll scrolls the page, with no ref; down if none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub direction: Option<Direction>,
    /// What upload gives: paths in the folder you work in.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub files: Option<Vec<String>>,
}

/// What `browser_wait_for` waits for: one of a text, a ref or an
/// address.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[ts(export, export_to = "browser/")]
pub struct WaitFor {
    /// The tab's id, as `browser_tabs` lists it.
    pub tab: u32,
    /// A text the page shows.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub text: Option<String>,
    /// An element's ref, from the tab's last snapshot.
    #[serde(default, rename = "ref", skip_serializing_if = "Option::is_none")]
    #[ts(optional, rename = "ref")]
    pub target: Option<String>,
    /// A part of the address the tab goes to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub url: Option<String>,
    /// How long it waits, in seconds: 15 if none, 60 at most.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub seconds: Option<u32>,
}

/// What `browser_handoff` hands the Person.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[ts(export, export_to = "browser/")]
pub struct Handoff {
    /// The tab's id, as `browser_tabs` lists it.
    pub tab: u32,
    /// What the Person does there, in a line, as "Sign in to GitHub".
    pub why: String,
}

/// A dialog a page shows: an alert, a confirm, a prompt, or one before
/// it unloads.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "browser/")]
pub struct Dialog {
    pub id: String,
    pub kind: String,
    pub message: String,
    pub url: String,
    pub default_prompt: String,
}

/// A file chooser a page opened in a machine's tab, which the Person
/// answers with files of that machine, or none (#3559).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "browser/")]
pub struct Chooser {
    pub id: String,
    /// Whether it takes more than one file.
    pub multiple: bool,
}

/// A tab as the window left it, once it opened it, moved it, acted in it
/// or waited on it: where it is, and what changed.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "browser/")]
pub struct Shown {
    pub tab: u32,
    pub url: String,
    pub title: String,
    /// Whether the page still loaded when the window stopped waiting.
    pub loading: bool,
    /// Whether it went to another address meanwhile.
    pub moved: bool,
    /// Why its page shows nothing, when the page's load failed (#2023):
    /// Chromium's name of the error. `url` is then the address that did
    /// not open.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub failed: Option<String>,
    /// The tabs it opened meanwhile.
    pub opened: Vec<SeenTab>,
    /// The dialog its page shows now.
    pub dialog: Option<Dialog>,
    /// The file it began to download meanwhile.
    pub download: Option<String>,
    /// Whether the Person acted on the page since the asking Agent's last
    /// snapshot (ADR 0029, decision 5).
    pub touched: bool,
    /// Whether an `upload` pressed its element and the page opened no file
    /// chooser for the files: none was given (#4998).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[ts(as = "Option<bool>", optional)]
    pub no_chooser: bool,
    /// What Banda asked the Person before the tab goes to the address an
    /// Agent named, on a site it may not use yet: the tab waits for their
    /// answer, with nothing loaded there (ADR 0029, decision 7, B).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub asked: Option<String>,
}

/// The visible page as a bounded image, carried by MCP as image content.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "browser/")]
pub struct Screenshot {
    pub tab: u32,
    pub url: String,
    pub title: String,
    pub width: u32,
    pub height: u32,
    pub pictures: Vec<Picture>,
}

/// A tab as the window read it, for `browser_snapshot`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "browser/")]
pub struct ReadTab {
    pub url: String,
    pub title: String,
    /// Why the page shows nothing, as `Shown.failed` says it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub failed: Option<String>,
    /// The page's tree, as Playwright's `ariaSnapshot({ mode: "ai" })`
    /// makes it: refs like `[ref=e2]` name its elements.
    pub tree: String,
    /// The page's errors since the last snapshot.
    pub errors: Vec<String>,
    pub dialog: Option<Dialog>,
}
