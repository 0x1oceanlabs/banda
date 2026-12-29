//! The model's words a list of Tasks carries: where a Task stands, what
//! it does now, the lines it changed, whether its lanes work, the Arcs'
//! unread, the Tasks that left, how much each account is used, what may
//! be done with a Task and when it was archived. Kept
//! apart from `model.rs` for its size; the model's, as the rest.

use super::{Scope, ThreadId};
use banda_kernel::{CommandId, PersonId, ProjectId};
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

/// Whether a Thread's sub-agents are at work: running or asking (ADR 0103,
/// Open questions). Fork and rewind wait for any; Stop reaches the direct
/// ones.
#[derive(Clone, Copy, Debug, Default)]
pub struct Lanes {
    /// A lane of the Thread is at work.
    pub work: bool,
    /// A direct one is: a lane the Agent started itself.
    pub direct: bool,
}

/// What a Task with no title yet is called.
pub const UNTITLED: &str = "New Task";

/// How much of a message a list keeps.
pub const LISTED_MESSAGE: usize = 200;

/// Where a Task stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "agents/")]
pub enum Stand {
    /// It calls its Person, or is held theirs: `Stands::calls` says why.
    Turn,
    /// Nothing runs in it and nothing calls.
    Open,
    /// Its Agent is at work.
    Working,
    /// Its Agent waits on a fact Banda watches for it, a pull request or
    /// another Task's turn, and nothing calls its Person (ADR 0168).
    WaitsOn,
    /// Put off, it sleeps (ADR 0074).
    Later,
    /// Its Person put it away (ADR 0096).
    Archived,
}

/// Why a Task is its Person's turn, the loudest first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "agents/")]
pub enum Calls {
    /// A Question waits for its answer.
    Asking,
    /// Its latest turn failed, or Banda stopped while it ran, and its
    /// Person has not seen it.
    Failed,
    /// Its latest turn ended well, and its Person has not seen it.
    Done,
    /// It woke from Later by itself, and its Person has not seen it wake.
    Woke,
    /// A step of its Plan waits for its Person, who saw it, and
    /// `agents.toml` keeps such a Task theirs (ADR 0163, decision 6): it
    /// calls no one.
    Held,
}

/// What a Task put off does while it sleeps.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "agents/")]
pub enum Does {
    /// A Question waits for its answer.
    Asking,
    /// Its Agent is at work.
    Working,
}

/// Where a Task stands, and why when it is its Person's turn.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "agents/")]
pub struct Stands {
    pub stand: Stand,
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub calls: Option<Calls>,
    /// When what calls began to, in ms since the epoch, by what is kept: an
    /// old call is as old after the Archive or a mark unread. None where
    /// nothing calls, and from an engine before it said so.
    #[ts(optional, type = "number")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub since: Option<i64>,
    /// What calls: the Question asked first, else the latest turn. It tells
    /// a Task's next call from one that goes on, whose time may move.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<Uuid>,
    /// What one put off does all the same: a Later outranks its work and
    /// its Question, so `stand` says neither, and its Mark and what may
    /// be done with it need them, as "When it's done" and quitting.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub does: Option<Does>,
    /// It is its reader's turn, but it calls them for nothing: they wrote
    /// in it before the one it calls, and see it unread with no sound,
    /// notice or push (`rings.rs`, #4574).
    #[ts(optional, as = "Option<bool>")]
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub quiet: bool,
}

/// What a running turn does: a tool call of its kind, thinking, or writing
/// its reply.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "agents/")]
pub enum DoingKind {
    Read,
    Edit,
    Delete,
    Move,
    Search,
    Execute,
    Think,
    Fetch,
    Other,
    Reply,
}

/// What a Thread at work shows of what it does (ADR 0169, decision 1),
/// the first that holds, in the order its card says them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "agents/")]
pub enum Shows {
    /// It waits on a usage limit, until `limit_until`.
    Limit,
    /// It said nothing for [`crate::doing::STUCK`], since `stepped`.
    Stuck,
    /// Its Harness compacts the context.
    Compacting,
    /// What its turn does now, `doing`; with none said yet, it only works.
    Doing,
}

/// What a Thread's running turn does now, and since when.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "agents/")]
pub struct Doing {
    pub what: DoingKind,
    /// What it works on, in a few words for its card: the command, the
    /// file's base name, the query or the host; else its tool's title. At
    /// most 60 characters. None while it thinks or writes its reply.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// When it began, in milliseconds since the epoch.
    #[ts(type = "number")]
    pub since: i64,
}

/// What a Thread does while a turn of its runs (ADR 0099, decision 11):
/// none of it while none runs.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "agents/")]
pub struct DoingNow {
    /// What its turn does now, and since when.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub doing: Option<Doing>,
    /// When its turn last said anything, a sub-agent's words too, in
    /// milliseconds since the epoch; the turn's start until it says
    /// something. A window tells by it that an Agent is stuck. None while
    /// a turn the Agent opened itself waits on a command in the background
    /// (`between.rs`): its silence is no Agent stuck.
    #[ts(optional, type = "number")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stepped: Option<i64>,
    /// Its Harness compacts the context now.
    #[ts(as = "Option<bool>", optional)]
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub compacting: bool,
    /// When a usage limit the turn waits on lets it go on, in
    /// milliseconds since the epoch. Only a turn that runs waits so: one
    /// that failed on its limit says it as it ended (`Failure`).
    #[ts(optional, type = "number")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit_until: Option<i64>,
    /// What of all this its Mark shows, by the engine's clock (ADR 0169):
    /// a window draws it, and works nothing out. None from an engine that
    /// does not say it, once its turn ended, and while it only waits on a
    /// command in the background.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shows: Option<Shows>,
}

/// How many lines a turn's tool calls, with its sub-agents' edits, added
/// and removed over every file it changed: what a Thread's card says of
/// it, as "+38 −9" (ADR 0098, decision 8).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "agents/")]
pub struct ChangedLines {
    pub added: u32,
    pub removed: u32,
}

// What `tasks` takes. No doc: each Agent would pay for it.
#[derive(Clone, Copy, Debug, Default, Serialize, TS, schemars::JsonSchema)]
#[ts(export, export_to = "agents/")]
pub struct Listing {
    #[ts(optional, as = "Option<Scope>")]
    #[serde(default)]
    pub scope: Scope,
    /// Each list's latest so many, and the pinned.
    #[ts(optional)]
    #[serde(default)]
    pub limit: Option<u16>,
    /// As short cards.
    #[ts(optional, as = "Option<bool>")]
    #[serde(default)]
    pub short: bool,
    /// Only those waiting for your Person.
    #[ts(optional, as = "Option<bool>")]
    #[serde(default)]
    pub waits: bool,
    // With `short`, its card, wherever it is with `scope: person`.
    // Without, its row as the whole list has it, of this Project only,
    // which a window reads again of one row (P4-1b): no row where it has
    // no such Task, and refused beside `scope`, `limit` or `waits`. The
    // tools' words have a budget, so the tool says the short of it.
    /// That Task; with `short`, its card.
    #[ts(optional)]
    #[serde(default)]
    pub task: Option<ThreadId>,
    /// Only those you started, as cards.
    #[ts(optional, as = "Option<bool>")]
    #[serde(default)]
    pub started: bool,
}

/// Read from `null` too, as the CLI sends a call with no parameters.
impl<'de> Deserialize<'de> for Listing {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Default, Deserialize)]
        struct Given {
            #[serde(default)]
            scope: Option<Scope>,
            #[serde(default)]
            limit: Option<u16>,
            #[serde(default)]
            short: Option<bool>,
            #[serde(default)]
            waits: Option<bool>,
            #[serde(default)]
            task: Option<ThreadId>,
            #[serde(default)]
            started: Option<bool>,
        }
        let given = Option::<Given>::deserialize(deserializer)?.unwrap_or_default();
        Ok(Listing {
            scope: given.scope.unwrap_or_default(),
            limit: given.limit,
            short: given.short.unwrap_or_default(),
            waits: given.waits.unwrap_or_default(),
            task: given.task,
            started: given.started.unwrap_or_default(),
        })
    }
}

/// The unread messages of a Project's Arcs not archived, added, but those
/// of another Person's Arcs than the reader (`ListedThread::of`), and what
/// waits in its outbox for another machine's Tasks (ADR 0187, decision 8,
/// which says how the Arcs' section adds every list's).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "agents/")]
pub struct ArcsUnread {
    /// Their `unread`, added.
    pub unread: u32,
    /// The Arcs that have any, the latest first.
    pub of: Vec<ThreadId>,
    /// The messages this Project's Tasks sent that wait in its outbox for
    /// another machine, by the Task they wait for (#3188,
    /// `queued::waiting_by`): for it to answer, for its Banda to be
    /// updated, or behind an earlier one. Where it is an Arc whose machine
    /// is away, every list's added is how many wait for it, which the
    /// window is to show (#4224). Left out where none waits.
    #[ts(as = "Option<Vec<WaitsFor>>", optional)]
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub waiting: Vec<WaitsFor>,
}

/// How many messages wait for one Task of another machine.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "agents/")]
pub struct WaitsFor {
    pub thread: ThreadId,
    pub count: u32,
}

/// How a Task reaches the Person who reads a list, as its turn ends or it
/// asks (`rings.rs`, #3425).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "agents/")]
pub enum Ring {
    /// It calls them: a sound, a notice, a push.
    #[default]
    Rings,
    /// They wrote in it, and it stays unread for them, with no call.
    Unread,
    /// They never wrote in it: no call and no mark.
    Nothing,
}

impl Ring {
    /// Whether it calls them, as a list leaves it unsaid.
    pub fn rings(&self) -> bool {
        *self == Ring::Rings
    }

    /// Whether it reaches them at all, by a call or unread with none: they
    /// wrote in it (#4574).
    pub fn reaches(&self) -> bool {
        *self != Ring::Nothing
    }
}

/// A Task that left its Project, and where it went.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "agents/")]
pub struct Went {
    pub thread: ThreadId,
    pub to: ProjectId,
    /// The machine `to` is on, by its name, when it is another.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub machine: Option<String>,
    /// When it left, in ms: one that comes back and leaves again is
    /// another leave, which a window follows anew.
    #[ts(optional, type = "number")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<i64>,
}

/// How much a Project's Threads use one account, a Harness entry, as its
/// settings say it (ADR 0093, decision 6).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "agents/")]
pub struct AccountUse {
    /// The entry's ID.
    pub harness: String,
    /// Its Threads now: those on it that are not archived.
    pub threads: u32,
    /// When its latest turn began, in milliseconds since the epoch.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(type = "number", optional)]
    pub last: Option<i64>,
    /// Its turns that began since the time asked.
    pub turns: u32,
}

/// What a Person may do with a Task in the list now, as the rules and the
/// right its commands ask say (ADR 0014, decision 2): the window offers
/// only what this allows, as a turn's `Can`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "agents/")]
pub struct TaskCan {
    /// Archive it (`agents.archive`).
    pub archive: bool,
    /// Delete it for good (`agents.delete`).
    pub delete: bool,
    /// Pin it, or take its pin off (`agents.pin`).
    pub pin: bool,
    /// Close it for everyone (`agents.archive` with `close`): another
    /// Person wrote in it too (#3425).
    #[serde(default)]
    #[ts(optional, as = "Option<bool>")]
    pub close: bool,
    /// Reopen it, closed (`agents.unarchive`).
    #[serde(default)]
    #[ts(optional, as = "Option<bool>")]
    pub reopen: bool,
}

/// A Thread's direct sub-agents as its list says them (ADR 0103, decisions
/// 10 and 32): how many work, running or asking, which are its Mark's
/// satellites; how many failed since its latest turn began, its red one;
/// and, when one works, what names it: "Waiting on Explore".
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "agents/")]
pub struct Subagents {
    pub working: u16,
    pub failed: u16,
    /// The label of the one at work, when it is one (`lanes::label`).
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub only: Option<String>,
}

/// When its Person archived a Thread (ADR 0096, decision 4): by its
/// host's clock, never a window's, so it is compared only with the host's
/// own times.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "agents/")]
pub struct Archived {
    /// In milliseconds since the epoch.
    #[ts(type = "number")]
    pub at: i64,
    /// The Person who closed it for everyone (#3425): closed, nothing new
    /// takes it out of Archive, and only Reopen does. An archive with none
    /// is no close.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<PersonId>,
    /// The command that closed it. Undo applies only to that Close (#5081).
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub close_id: Option<CommandId>,
}

impl Archived {
    pub(crate) fn plain(at: i64) -> Self {
        Self {
            at,
            by: None,
            close_id: None,
        }
    }
}
