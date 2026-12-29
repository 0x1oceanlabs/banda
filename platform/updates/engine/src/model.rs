//! Wire and API types of the updates module (`updates.state`,
//! `updates.app`, `updates.restart`, `updates.take`).

use crate::feed::Notes;
use crate::restart::Waits;
use banda_machines::TakeUpdates;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use ts_rs::TS;

/// What this machine's updates are now, as `updates.state` says each
/// change of it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "updates/")]
pub struct UpdateState {
    /// The version this engine runs.
    pub running: String,
    /// The newest version its channel has, as the last look found it;
    /// none before the first look.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub newest: Option<String>,
    /// When it last looked, in ms since the epoch.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "number")]
    pub looked: Option<i64>,
    /// The engine it downloads now.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub taking: Option<Taking>,
    /// A copy in place beside this one, which it moves onto: a newer
    /// one, or the one chosen.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub ready: Option<String>,
    /// What the copy ready waits for before the engine moves onto it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub waits: Option<Waits>,
    /// The version the Person chose (`banda update --version`): the looks
    /// take nothing above it until they take the newest again.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub chosen: Option<String>,
    /// Why the last look or take failed, in words; the next look tries
    /// again.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub failed: Option<String>,
    /// Why this machine takes no update by itself, in words: a package
    /// manager owns Banda here, it is a checkout's build, or the Person
    /// turned it off. It then looks at nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub off: Option<String>,
    /// When the newest version's release was published, in ms since the
    /// epoch, as the last look found it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "number")]
    pub published: Option<i64>,
    /// What the newest version's release says of it, as the last look
    /// read its notes: the day of its commit and the PRs it holds. None
    /// for a release that says neither.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub notes: Option<Notes>,
    /// The day of the commit this engine was built from, in UTC, as
    /// `2026-12-01`; none for a build by hand.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub built: Option<String>,
    /// How this engine came to run its version, when it moved onto it
    /// from another (ADR 0119, decision 3); none for one started so.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub updated: Option<Updated>,
    /// What `machine.toml`'s `updates` says: `when-idle`, `ask` or `off`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub takes: Option<TakeUpdates>,
    /// This engine stops and starts with Banda's app, and its Agents with
    /// it: the window's child, and Windows' (`restart::Moves::Never`). An
    /// update of the app there asks first while Agents work.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub with_app: bool,
    /// What the app on this machine does with its own update, as its
    /// window's main last said it (ADR 0137, decision 2); none where no
    /// app said anything.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub app: Option<AppUpdate>,
    /// The Person's Update waits until no Turn runs, as it would stop
    /// them (ADR 0137, decision 4); `updates.later` drops it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub held: bool,
    /// Until when the app is asked to restart into a version it has
    /// ready, in ms since the epoch: the Person said Update (ADR 0137,
    /// decision 3). None once the app said it installs, restarted or
    /// could not; past, it is asked no more.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "number")]
    pub wants_app: Option<i64>,
}

/// What an app does with its own update.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema,
)]
#[serde(rename_all = "lowercase")]
#[ts(export, export_to = "updates/")]
pub enum AppPhase {
    /// Nothing new, as its last look found.
    #[default]
    None,
    /// It takes `version`.
    Downloading,
    /// `version` is down: an Update installs it, or its quit.
    Ready,
    /// The Person said Update: it installs `version`.
    Installing,
    /// And restarts into it.
    Restarting,
    /// `version` is out, and nothing here installs it: `command` does.
    Out,
    /// It could not, and `why`.
    Failed,
    /// It restarted into the version it runs, from `from`.
    Updated,
}

/// What the app on a machine does with its own update, as its window's
/// main says it with `updates.app` (ADR 0137, decision 2).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS, schemars::JsonSchema)]
#[ts(export, export_to = "updates/")]
pub struct AppUpdate {
    /// Its name, `Banda Dev`.
    pub name: String,
    /// The version it runs.
    pub running: String,
    /// Its widget stays on the bar with nothing to say, as where it updates
    /// itself: Check now is there.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub always: bool,
    pub phase: AppPhase,
    /// The version it takes, has ready, installs, or that is out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub version: Option<String>,
    /// How far a download is, 0 to 1.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub share: Option<f64>,
    /// Its bytes down, and of how many, when it knows.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "number")]
    pub down: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "number")]
    pub size: Option<i64>,
    /// The command that installs the version out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub command: Option<String>,
    /// Why it could not, or why the look the Person asked for found
    /// nothing, as the program said it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub why: Option<String>,
    /// The version it restarted from.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub from: Option<String>,
}

/// An engine that moved onto the version it runs.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "updates/")]
pub struct Updated {
    /// The version it ran before.
    pub from: String,
    /// When it moved, in ms since the epoch.
    #[ts(type = "number")]
    pub at: i64,
    /// It moved by itself, once nothing ran; not as the Person said.
    pub idle: bool,
}

/// An engine on its way.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "updates/")]
pub struct Taking {
    pub version: String,
    /// How much of it came, 0 to 1.
    pub share: f64,
    /// Its size, in bytes.
    #[ts(type = "number")]
    pub size: u64,
}

/// What a Banda is, for its updates.
#[derive(Clone, Debug)]
pub struct Banda {
    /// `stable`, `dev` or `local`, as the engine's channel names it.
    pub channel: &'static str,
    /// Its folder's name: `banda`, `banda-dev`, `banda-local`.
    pub folder: &'static str,
    /// The version it runs.
    pub version: String,
    /// The program it runs from.
    pub program: Option<PathBuf>,
    /// Where its copies of the engine are: the data folder's `engine/`.
    pub engine: PathBuf,
}

/// What Restart now asks.
#[derive(Deserialize, TS, schemars::JsonSchema)]
#[ts(export_to = "updates/")]
pub(crate) struct RestartNow {
    /// Moves while Turns run, which it ends.
    #[serde(default)]
    #[ts(optional)]
    pub(crate) force: Option<bool>,
    /// While Turns run that it would end, holds the Update until none
    /// does, in place of refusing.
    #[serde(default)]
    #[ts(optional)]
    pub(crate) wait: Option<bool>,
    /// Does nothing, and answers what it would do and how many Turns it
    /// would end (`stops`): what a caller reads before it asks the Person.
    #[serde(default)]
    #[ts(optional)]
    pub(crate) ask: Option<bool>,
}

/// What `take` asks.
#[derive(Deserialize, TS, schemars::JsonSchema)]
#[ts(export_to = "updates/")]
pub(crate) struct TakeVersion {
    /// A version of this machine's channel, or `newest`.
    pub(crate) version: String,
}

/// The engine is moving: from the version it ran onto the one ready.
/// Both are one version where the machine runs already what it is to run.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "updates/")]
pub struct Moving {
    pub from: String,
    pub to: String,
    /// Not yet: it waits until no Turn runs.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub held: bool,
    /// Asked only (`ask`): how many Turns this Update would end.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub stops: Option<u32>,
}
