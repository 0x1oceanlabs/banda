//! Request and answer types carried across the `agents.*` methods table.

use crate::model::{
    CrewId, ImageId, ItemId, Offer, Settings, SubagentId, ThreadId, TurnId, VisualId,
};
use banda_bytes::Issued;
use banda_kernel::{Picture, Refusal};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::time::Duration;
use ts_rs::TS;

#[derive(Deserialize, TS, JsonSchema)]
#[ts(export_to = "agents/")]
pub(crate) struct OneHarness {
    pub(crate) harness: String,
}

/// What `agents.accounts` is asked: from when its turns count.
#[derive(Deserialize, TS, JsonSchema)]
#[ts(export_to = "agents/")]
pub(crate) struct Since {
    /// In milliseconds since the epoch: the start of the Person's week.
    #[ts(type = "number")]
    pub(crate) since: i64,
}

/// What `agents.write` is asked: who writes, a Thread or a Harness, one
/// of them, and the prompt.
#[derive(Deserialize, TS, JsonSchema)]
#[ts(export, export_to = "agents/")]
pub(crate) struct WriteAsk {
    /// The Thread whose Harness and model write.
    #[serde(default)]
    #[ts(optional)]
    pub(crate) thread: Option<ThreadId>,
    /// A Harness, as a new Thread starts on it, for a Thread not started
    /// yet.
    #[serde(default)]
    #[ts(optional)]
    pub(crate) harness: Option<String>,
    pub(crate) prompt: String,
}

/// What `agents.write` says, once: the reply, or why there is none.
#[derive(Serialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[ts(export, export_to = "agents/")]
pub(crate) enum Written {
    Reply { text: String },
    Refused { refusal: Refusal },
}

#[derive(Deserialize, TS, JsonSchema)]
#[ts(export_to = "agents/")]
pub(crate) struct DeleteThread {
    /// The Task's ID, as `tasks` lists it.
    #[serde(rename = "task", alias = "thread")]
    #[ts(rename = "thread")]
    pub(crate) thread: ThreadId,
    /// Its Copy goes with what is only there too: changes not committed,
    /// and commits on no other branch and no remote.
    #[serde(default)]
    #[ts(as = "Option<bool>", optional)]
    pub(crate) lose: bool,
}

#[derive(Deserialize, TS, JsonSchema)]
#[ts(export_to = "agents/")]
pub(crate) struct OneThread {
    /// The Task's ID, as `tasks` lists it.
    #[serde(rename = "task", alias = "thread")]
    #[ts(rename = "thread")]
    pub(crate) thread: ThreadId,
}

#[derive(Deserialize, TS, JsonSchema)]
#[ts(export_to = "agents/")]
pub(crate) struct OneSubagent {
    /// The sub-agent's ID, as its Thread's `subagents` lists it.
    pub(crate) subagent: SubagentId,
}

#[derive(Deserialize, TS, JsonSchema)]
#[ts(export_to = "agents/")]
pub(crate) struct OneCrew {
    /// The Crew's ID, as its Thread's `crews` lists it.
    pub(crate) crew: CrewId,
}

/// A waiting message's new text, by the turn it waits for.
#[derive(Deserialize, TS, JsonSchema)]
#[ts(export_to = "agents/")]
pub(crate) struct Edit {
    pub(crate) turn: TurnId,
    pub(crate) text: String,
}

/// An image a message will carry: its kind, its bytes in base64 as `data`
/// or sent up by the token `bytes` (`agents.upload`), and the name of its
/// file.
#[derive(Deserialize, TS, JsonSchema)]
#[ts(export_to = "agents/")]
pub(crate) struct Attach {
    pub(crate) mime: String,
    #[serde(default)]
    #[ts(optional)]
    pub(crate) data: Option<String>,
    #[serde(default)]
    #[ts(optional)]
    pub(crate) bytes: Option<String>,
    #[serde(default)]
    #[ts(optional = nullable)]
    pub(crate) name: Option<String>,
}

/// A page to show in your Task.
#[derive(Deserialize, TS, JsonSchema)]
#[ts(export_to = "agents/")]
pub(crate) struct ShowVisual {
    /// A complete, self-contained HTML document.
    pub(crate) html: String,
    /// What it shows, in a few words.
    pub(crate) title: String,
    /// Its height in CSS pixels, 80 to 2000, at your reply's width. Leave
    /// it out where preview_visual laid the page out: show_visual then
    /// lays it out for its height.
    #[serde(default)]
    #[ts(optional = nullable)]
    pub(crate) height: Option<u32>,
}

/// A page to lay out as a Visual.
#[derive(Deserialize, TS, JsonSchema)]
#[ts(export_to = "agents/")]
pub(crate) struct PreviewVisual {
    /// A complete, self-contained HTML document.
    pub(crate) html: String,
    /// CSS pixels, 240 to 1600; 728 by default, your reply's width. About
    /// 390 for a phone.
    #[serde(default)]
    #[ts(optional = nullable)]
    pub(crate) width: Option<u32>,
    /// The colours to lay it out in; both by default, dark first.
    #[serde(default)]
    #[ts(optional = nullable)]
    pub(crate) appearance: Option<Appearance>,
}

/// Light or dark, as the window shows a Visual.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "agents/")]
pub enum Appearance {
    Light,
    #[default]
    Dark,
}

/// What the machine's browser is asked to lay out (ADR 0037, decision 3):
/// in one appearance, or with none in both.
#[derive(Clone, Debug, Serialize, TS)]
#[ts(export, export_to = "agents/")]
pub struct LayOut<'a> {
    /// The page, dressed as its frame shows it.
    pub html: &'a str,
    pub width: u32,
    pub appearance: Option<Appearance>,
}

/// A line the page's console said.
#[derive(Clone, Debug, Serialize, Deserialize, TS)]
#[ts(export, export_to = "agents/")]
pub struct Logged {
    /// `error` or `warning`.
    pub level: String,
    pub text: String,
}

/// What `preview_visual` answers, as the page is laid out: its width
/// and height, and a picture in each scheme it was laid out in.
#[derive(Serialize, Deserialize, TS)]
#[ts(export, export_to = "agents/")]
pub struct Previewed {
    pub width: u32,
    /// At the width asked, the tallest of its schemes'.
    pub height: u32,
    /// Its console's errors and warnings, the first 20.
    pub console: Vec<Logged>,
    pub pictures: Vec<Picture>,
    /// The colours of each picture, in order: not those asked for
    /// where this machine's theme has the other scheme alone.
    pub appearances: Vec<Appearance>,
    /// The local images it names that did not go in, each `path: why`;
    /// show_visual refuses the page until they do.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(optional, as = "Option<Vec<String>>")]
    pub unread_images: Vec<String>,
}

/// What is laid out at several widths for a Visual's heights.
#[derive(Serialize, TS)]
#[ts(export, export_to = "agents/")]
pub struct Fitting<'a> {
    /// The page, dressed as its frame shows it.
    pub html: &'a str,
    pub widths: &'a [u32],
}

/// How long a page has to be laid out.
pub(crate) const LAYING_OUT: Duration = Duration::from_secs(20);
/// How long a show waits for its page's heights.
pub(crate) const FITTING: Duration = Duration::from_secs(5);

#[derive(Deserialize, TS, JsonSchema)]
#[ts(export_to = "agents/")]
pub(crate) struct OneVisual {
    pub(crate) visual: VisualId,
}

/// What `agents.visual_link` asks: a Visual's page, dressed for its frame
/// where the window asks so. A window that dresses the page itself, as
/// one older than the engine's dress, asks for it as the Agent wrote it.
#[derive(Deserialize, TS, JsonSchema)]
#[ts(export_to = "agents/")]
pub(crate) struct LinkVisual {
    pub(crate) visual: VisualId,
    #[serde(default)]
    #[ts(optional)]
    pub(crate) dressed: Option<bool>,
}

/// What `agents.visual` answers: a Visual's page.
#[derive(Clone, Debug, Serialize, Deserialize, TS)]
#[ts(export, export_to = "agents/")]
pub struct VisualPage {
    pub html: String,
}

/// What `agents.visual_link` answers: a token for the Visual's page, for
/// `/p/<token>`, which serves it dressed for its frame.
#[derive(Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "agents/")]
pub struct VisualLink {
    pub token: String,
    /// When it stops serving the page, in ms since the epoch.
    #[ts(type = "number")]
    pub until: i64,
    /// The page comes dressed for its frame, as asked. An engine older
    /// than the dress says nothing of it, and serves the page as the Agent
    /// wrote it.
    pub dressed: bool,
}

/// Its token is the capability, so no log, panic or test says it.
impl std::fmt::Debug for VisualLink {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        (f.debug_struct("VisualLink"))
            .field("token", &"…")
            .field("until", &self.until)
            .field("dressed", &self.dressed)
            .finish()
    }
}

/// What an Agent hears once its Visual shows, as T3 Code says it.
pub(crate) const SHOWN: &str = "Shown to your Person above your reply. Don't mention or describe \
    it; reply with only what it doesn't already say.";

#[derive(Deserialize, TS, JsonSchema)]
#[ts(export_to = "agents/")]
pub(crate) struct OneImage {
    pub(crate) image: ImageId,
    /// A token for its bytes in place of base64 (`upload::down`).
    #[serde(default)]
    #[ts(optional)]
    pub(crate) token: Option<bool>,
}

/// What `agents.image` answers: an image's kind, its bytes or a token.
#[derive(Clone, Debug, Serialize, Deserialize, TS)]
#[ts(export, export_to = "agents/")]
pub struct ImageData {
    pub mime: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub data: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub token: Option<Issued>,
}

/// What `agents.rename` is asked: a Thread, and its new title; none, or a
/// blank one, gives back its first message's title.
#[derive(Deserialize, TS, JsonSchema)]
#[ts(export_to = "agents/")]
pub(crate) struct Rename {
    pub(crate) thread: ThreadId,
    #[serde(default)]
    #[ts(optional)]
    pub(crate) title: Option<String>,
}

/// What `agents.switch` is asked: a Thread, and the Harness entry, the
/// account, it runs on from its next turn.
#[derive(Deserialize, TS, JsonSchema)]
#[ts(export_to = "agents/")]
pub(crate) struct Switch {
    pub(crate) thread: ThreadId,
    pub(crate) harness: String,
}

/// What `agents.go_on` is asked: the stopped turn, the account it goes on
/// with, and the model, by its value in what the Task is offered, where its
/// Person picks another.
#[derive(Deserialize, TS, JsonSchema)]
#[ts(export_to = "agents/")]
pub(crate) struct GoOn {
    pub(crate) turn: TurnId,
    pub(crate) harness: String,
    #[serde(default)]
    #[ts(optional)]
    pub(crate) model: Option<String>,
}

#[derive(Deserialize, TS, JsonSchema)]
#[ts(export_to = "agents/")]
pub(crate) struct Configure {
    pub(crate) thread: ThreadId,
    pub(crate) settings: Settings,
}

/// What `agents.defaults` answers: what a new Thread on a Harness starts
/// with, and what the Harness last offered in this Project; which account
/// it starts on is the harnesses module's answer (ADR 0167, decision 3).
/// `at` is where the Project's log stood,
/// so a window hears when a Thread learns more of what the Harness offers.
#[derive(Clone, Debug, Serialize, Deserialize, TS)]
#[ts(export, export_to = "agents/")]
pub struct Defaults {
    #[ts(type = "number")]
    pub at: i64,
    pub settings: Settings,
    pub offer: Offer,
}

/// What `agents.send` answers: the turn that will run the message, or
/// the running one it went into.
#[derive(Clone, Debug, Serialize, Deserialize, TS)]
#[ts(export, export_to = "agents/")]
pub struct Sent {
    /// The Task it went into; `thread` in what was kept before ADR 0138.
    #[serde(rename = "task", alias = "thread")]
    pub thread: ThreadId,
    /// The turn that runs it, and the message; none while it waits for
    /// that Task's machine, whose to make they are, and none of a quiet
    /// `tell`, which opens no turn.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub turn: Option<TurnId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub item: Option<ItemId>,
    /// It waits for the Person of that Task to let it in (ADR 0166,
    /// decision 3): `item` is the Question that asks them, in `turn`.
    /// Banda tells you if they refuse it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[ts(optional, as = "Option<bool>")]
    pub held: bool,
    /// Why the message waits, when that Task's queue is paused, its
    /// machine does not answer now, or your earlier one to it waits
    /// still: said in words to the Agent that wrote, as no tool's text
    /// has room for it (ADR 0173, decision 5).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub paused: Option<String>,
}

/// What `agents.fork` answers: the new Thread; and `agents.side_chat`, the
/// side chat.
#[derive(Clone, Debug, Serialize, Deserialize, TS)]
#[ts(export, export_to = "agents/")]
pub struct Forked {
    pub thread: ThreadId,
    /// Its title, "<title> fork".
    pub title: String,
}

#[derive(Deserialize, TS, JsonSchema)]
#[ts(export_to = "agents/")]
pub(crate) struct OneTurn {
    pub(crate) turn: TurnId,
}
