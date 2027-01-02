//! The agents module's published language: its IDs, the facts it publishes
//! and the views a window reads. TypeScript types come from here.

mod arcs;
mod crews;
mod divider;
mod fact;
mod form;
mod item;
mod later;
mod list;
mod listed;
mod modes;
mod opener;
mod reactions;
mod settings;
mod steps;
mod subagents;
mod turn_state;
mod was_posted;
pub use crate::sent::{SentBody, SentState, SentTo};
pub use arcs::*;
use banda_harnesses::model::AccountStop;
use banda_kernel::{AgentId, PersonId, ProjectId};
pub use crews::*;
pub use divider::*;
pub use fact::*;
pub use form::*;
pub use item::*;
pub use later::*;
pub use list::*;
pub use listed::*;
pub use modes::*;
pub use opener::*;
pub use reactions::*;
use serde::{Deserialize, Serialize};
pub use settings::*;
pub use steps::*;
pub use subagents::*;
use ts_rs::TS;
pub use turn_state::*;
pub use was_posted::*;

banda_kernel::id!(
    /// A Thread: one conversation between a Person and an Agent.
    ThreadId,
    export_to = "agents/"
);
banda_kernel::id!(
    /// A Turn: one stretch of an Agent's work in a Thread.
    TurnId,
    export_to = "agents/"
);
banda_kernel::id!(
    /// One entry a Thread shows: a message, a thought, a tool call or a
    /// Question.
    ItemId,
    export_to = "agents/"
);
banda_kernel::id!(
    /// A sub-agent: a Harness's helper at work inside a Thread, kept as a
    /// lane of it (ADR 0103, decision 4).
    SubagentId,
    export_to = "agents/"
);
banda_kernel::id!(
    /// A Crew: the sub-agents one Thread set to work together in phases,
    /// what Claude Code calls a workflow (ADR 0103, decision 2).
    CrewId,
    export_to = "agents/"
);
banda_kernel::id!(
    /// An image a Thread item carries.
    ImageId,
    export_to = "agents/"
);
banda_kernel::id!(
    /// A Visual: a page an Agent showed in its Thread (ADR 0037).
    VisualId,
    export_to = "agents/"
);

/// Where the Person writes a message from (ADR 0122): the name of the
/// machine their window runs on, as its engine names it, and whether that
/// is the Thread's own machine.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "agents/")]
pub struct WrittenFrom {
    pub machine: String,
    pub here: bool,
}

/// Why a turn failed, so the Thread can offer what to do about it (ADR 0003,
/// decision 12). A Person's stop is a state of its own, not a failure.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "class", rename_all = "snake_case")]
#[ts(export, export_to = "agents/")]
pub enum Failure {
    /// The Harness needs its Person to sign in.
    SignIn,
    /// The account has used up what it may use for now.
    UsageLimit {
        /// When it may be used again, in milliseconds since the epoch, if
        /// the Harness said.
        #[ts(optional, type = "number")]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        until: Option<i64>,
        /// The account itself is stopped, if the Harness said so: no wait
        /// ends that. No class of its own, which an older Banda could not
        /// read (ADR 0183, decision 7).
        #[ts(optional)]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        account: Option<AccountStop>,
    },
    /// The Harness's process stopped, or could not start.
    HarnessStopped,
    /// The model's provider, or the Harness, reported an error.
    Provider {
        /// The Harness refused what was asked, as it was asked, such as a
        /// command it does not run in a Task: it would refuse it again, so
        /// it is not tried again. No class of its own, which an older
        /// Banda could not read (ADR 0183, decision 7).
        #[ts(optional, as = "Option<bool>")]
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        refused: bool,
    },
}

impl Failure {
    /// The provider, or the Harness, reported an error.
    pub const PROVIDER: Failure = Failure::Provider { refused: false };
    /// The Harness refused what was asked, as it was asked.
    pub const REFUSED: Failure = Failure::Provider { refused: true };
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "agents/")]
pub struct TurnView {
    pub id: TurnId,
    /// The message that asked for it.
    pub message: ItemId,
    pub state: TurnState,
    /// Where it stands among its Task's turns, which are in the order they
    /// run: after each of a lesser one. It is counted in its Task, so it
    /// stays as the Task moves. A window that joins the turns of pages goes
    /// by it (#5462); an engine from before says none.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub place: Option<u32>,
    /// Why it ended, in plain words, when that is worth saying.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    /// What kind of failure it was, when the turn failed and that is known.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub failure: Option<Failure>,
    /// When it began to run, in ms since the epoch. A turn from before
    /// Banda kept it has none.
    #[ts(optional, type = "number")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub started: Option<i64>,
    /// When it stopped running, the same way.
    #[ts(optional, type = "number")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ended: Option<i64>,
    /// The Harness entry, the account, it ran on (ADR 0078, decision 2):
    /// its Thread's as it started. A turn that has not run, or ran before
    /// Banda kept it, has none.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub harness: Option<String>,
    /// It made a plan before changing anything: its Thread was in plan
    /// mode when it was asked for.
    #[ts(as = "Option<bool>", optional)]
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub plan: bool,
    /// A Person opened it, by their message, a retry or a requeue, not
    /// another Agent nor Banda: only such a turn is gone back to (#2285).
    /// Always said; an engine from before says none.
    #[ts(as = "Option<bool>", optional)]
    #[serde(default)]
    pub by_person: bool,
    /// Its message was sent into a turn that could not take it, and waits
    /// for this one of its own, which has not begun (#3470).
    #[ts(as = "Option<bool>", optional)]
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub requeued: bool,
    /// Its Thread's session holds nothing of it: its Person cleared the
    /// conversation since, or its Harness lost it (#4733).
    #[ts(as = "Option<bool>", optional)]
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub forgotten: bool,
    /// It left its Person nothing, and calls no one: no Person opened it or
    /// wrote into it, it ended well, and its Agent asked and showed nothing
    /// and said last that it had nothing to say: what it said before is of
    /// its work (#5390). An engine from before says none.
    #[ts(as = "Option<bool>", optional)]
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub silent: bool,
    /// What a Person may do with it now.
    #[serde(default)]
    pub can: Can,
}

/// What a message a Person sends now does in a Task, as its turns stand
/// (ADR 0170, decision 2).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "agents/")]
#[serde(rename_all = "snake_case")]
pub enum Now {
    /// Nothing runs: it starts a turn of its own, and a held queue goes
    /// on after it.
    Starts,
    /// It goes into the turn that runs, which the Agent reads as it
    /// works.
    Joins,
    /// The Agent went on by itself: it starts a turn of its own at once,
    /// which takes that one over.
    TakesOver,
    /// The Agent went on by itself and asks its Person: it waits until
    /// they answer.
    Asks,
    /// The turn that runs is stopping, its queue is held, or a message that
    /// clears the conversation waits (#4733): it waits until the turn has
    /// ended.
    Stopping,
    /// The engine drains before a restart: it waits in the queue and
    /// starts once Banda is back (ADR 0086, decision 6).
    Restarts,
}

/// What a Person may do with one turn, as the engine says it by a fact
/// (ADR 0170, decision 2).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "agents/")]
pub struct TurnCan {
    pub turn: TurnId,
    pub can: Can,
}

/// What a Person may do with a turn now, as the rules its commands ask
/// say (ADR 0014, decision 2). The window shows only what this allows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "agents/")]
pub struct Can {
    /// Stop it: it waits or runs (`agents.stop`).
    pub stop: bool,
    /// Try its message again: it failed or was cut short, it is the
    /// Thread's latest, and a Person asked for it (`agents.retry`).
    pub retry: bool,
    /// Change its message: it waits, and no turn ran the message yet
    /// (`agents.edit`).
    pub edit: bool,
    /// Take its message back, or send it now: it waits (`agents.withdraw`,
    /// `agents.steer`).
    pub withdraw: bool,
    /// A message sent now reaches the Agent as it works (`agents.send`
    /// with `steer`, `agents.steer`): it runs, and [`Now`] says the
    /// message joins it or takes it over. For a window from before
    /// ADR 0170, which reads no `now`.
    pub steer: bool,
    /// Fork its Thread at its end: it ran and ended, and no turn of the
    /// Thread runs (`agents.fork`).
    pub fork: bool,
    /// Take its Thread back to before its message, which a Person sent
    /// and it ran first, to edit it: it ended, and nothing runs or waits
    /// in the Thread (`agents.rewind`).
    pub rewind: bool,
}

/// What the Agent has used in its session: its context window, in tokens,
/// `used` of `size`; and what it cost so far, when the Harness says.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "agents/")]
pub struct Usage {
    pub used: u32,
    pub size: u32,
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cost: Option<Cost>,
}

/// An amount of money, in a currency's ISO 4217 code.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "agents/")]
pub struct Cost {
    pub amount: serde_json::Number,
    pub currency: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "agents/")]
pub struct ThreadSummary {
    pub id: ThreadId,
    /// The Harness it runs on, by its ID in the Harness list; chosen when
    /// it starts, it stays (ADR 0006). Empty for a Thread from before
    /// Threads named theirs whose Agent's file is gone.
    pub harness: String,
    /// The start of its first message, until its Person, or an Agent of
    /// a Project they trust, renames it (ADR 0077, 0162).
    pub title: String,
    #[ts(type = "number")]
    pub updated_at: i64,
    /// Its title before the Person last renamed it, which "Previous
    /// title" brings back. None before a rename.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub was: Option<String>,
    /// The Copy of its Project's folder it works in, by its name (ADR
    /// 0145): chosen as it starts, it stays. None for one that works in
    /// the Project's folder.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub copy: Option<String>,
    /// Its Plan (ADR 0163): the steps of its work across its turns, as
    /// its Agent keeps them with `plan`. Left out while it has none.
    #[ts(optional, as = "Option<Vec<TaskStep>>")]
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub plan: Vec<TaskStep>,
    /// Its kind (ADR 0185), left out for an ordinary Task.
    #[ts(optional, as = "Option<TaskKind>")]
    #[serde(default, skip_serializing_if = "TaskKind::is_task")]
    pub kind: TaskKind,
    /// Never said: every Arc is equal (ADR 0227). An engine from before says
    /// it of its Person's main one.
    #[ts(optional, as = "Option<bool>")]
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub main: bool,
}

/// A Thread as a window first loads it. It is current at `at`; the window
/// then follows the Thread's events after `at`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "agents/")]
pub struct ThreadView {
    #[ts(type = "number")]
    pub at: i64,
    #[serde(rename = "task", alias = "thread")]
    pub thread: ThreadSummary,
    pub items: Vec<Item>,
    /// Asked for a page (`latest`), the entry the page before it ends
    /// before; none at the Task's start, or read whole (P4-1).
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub earlier: Option<ItemId>,
    pub turns: Vec<TurnView>,
    pub settings: Settings,
    /// What the Harness last offered in this Thread.
    pub offer: Offer,
    /// How full the Agent's context is, as the Harness last said.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub usage: Option<Usage>,
    /// Its queue waits for a Person: a stop or a restart held it, and
    /// sending or going on lets it go.
    #[serde(default)]
    pub held: bool,
    /// What a message sent now does (ADR 0170). An engine from before
    /// says none, and its window then offers nothing of the queue.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub now: Option<Now>,
    /// The Thread it was forked from (`agents.fork`), if it was.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub forked_from: Option<ThreadId>,
    /// The Task it is a side chat of (`agents.side_chat`, ADR 0209), if it
    /// is one.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub side_of: Option<ThreadId>,
    /// It is in Full access its Person chose where the fence does not
    /// hold (ADR 0083): it runs so, its Agent acting as the Person.
    #[ts(optional, as = "Option<bool>")]
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub unfenced: bool,
    /// Its sub-agents, nested ones with their parent, in the order they
    /// started (ADR 0103, decision 10). Left out when it has none, so a
    /// window and an engine from before read the same view.
    #[ts(optional, as = "Option<Vec<Subagent>>")]
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub subagents: Vec<Subagent>,
    /// The calls of its sub-agents that edit, delete or move files, in the
    /// order they came: of a lane's entries only these come with the
    /// Thread, so its turns' changes count them (ADR 0103, decision 8).
    #[ts(optional, as = "Option<Vec<Item>>")]
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub edits: Vec<Item>,
    /// Its Crews, in the order they started (ADR 0103, decision 10). Left
    /// out when it has none.
    #[ts(optional, as = "Option<Vec<Crew>>")]
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub crews: Vec<Crew>,
    /// What its session was told as it last opened (ADR 0165, decision
    /// 6); none before one opened with Banda.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub told: Option<SessionTold>,
}

/// What a Task's session was told of Banda as it last opened (ADR 0165,
/// decision 6), as its details name it: the whole text is `agents.told`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "agents/")]
pub struct SessionTold {
    /// When it opened.
    #[ts(type = "number")]
    pub at: i64,
    /// Whether its Harness took it as its system prompt; else its `banda
    /// mcp` said it after the brief.
    pub prompted: bool,
    /// How many characters of its Person's words it read: 0 for none.
    pub words: usize,
    /// How many of its Project's: 0 for none, and none in No Project.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project: Option<usize>,
}

/// Why Banda started a turn of a Thread in Full access Supervised, and
/// keeps the Thread so (ADR 0083): the fence does not hold here now, and
/// its Person did not choose Full access knowing that.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "agents/")]
pub struct WhySupervised {
    /// Its Full access was from before the fence: the window says so once
    /// on a machine, not for each Thread.
    pub before: bool,
    /// The fence as the engine found it.
    pub fence: banda_kernel::Fence,
}

/// Whose Tasks.
// ADR 0166, decision 4.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema,
)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "agents/")]
pub enum Scope {
    /// This Project's.
    #[default]
    Project,
    /// Your Person's other Projects' too, in `elsewhere`.
    Person,
}

/// A Task of another Project of its Person, in few words, as Banda makes
/// it from what it knows (ADR 0166, decision 4): how an Agent finds the
/// Task it asks. An Agent writes none of its own.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "agents/")]
pub struct TaskCard {
    pub task: ThreadId,
    /// Its title, "New Task" while it has none, as the sidebar shows it.
    pub title: String,
    pub project: ProjectId,
    /// Its Project's name; empty in No Project.
    pub project_name: String,
    pub harness: String,
    /// Where it stands, as the bar counts it: its Person's turn and why,
    /// at work, or waiting on a fact. None while it is open or sleeps
    /// under a Later.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stands: Option<Stands>,
    /// Its first Question that waits, asked with `ask`, by its entry: the
    /// one another Task points at (`point`), whatever `stands` says.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asks: Option<ItemId>,
    /// Its latest turn that began, as its row's `latest` says: what an
    /// Arc that reads it is told of it by, as a wake is (#4583).
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub turn: Option<TurnId>,
    /// The step of its Plan that waits on its Person, else the one its
    /// Agent does now (ADR 0163).
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plan: Option<String>,
    /// Its Plan's standing, each a step's line (#3447): the step its Agent
    /// does `now`, the first it has not begun, `next`, and what the step
    /// that waits `needs` of its Person. One who leads reads these in
    /// place of a report.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub now: Option<String>,
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next: Option<String>,
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub needs: Option<String>,
    /// What it waits on, a line each: "#595, 4 h: every check passed", its
    /// label, how long it has waited and how that stands, where its App
    /// says so; "09:00 every day", a Task's title (ADR 0168, #5776).
    #[ts(optional, as = "Option<Vec<String>>")]
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub waits_on: Vec<String>,
    /// Banda opens it no turn more for news now, having opened as many in a
    /// row as it does within a day (`LatestTurn::quiet`): the news is only
    /// posted there until its Person or a Task writes to it, or the day
    /// has passed. Left out when not.
    #[ts(optional, as = "Option<bool>")]
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub quiet: bool,
    /// The Task whose Agent started it, as its row says
    /// (`ListedThread::parent`): the one that leads it.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<ThreadId>,
    /// When it last changed, in milliseconds since the epoch.
    #[ts(type = "number")]
    pub updated_at: i64,
    /// The machine of the Person's network it is on, when another than
    /// this one: the name that machine gives itself.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub machine: Option<String>,
    /// Its kind (ADR 0185), left out for an ordinary Task.
    #[ts(optional, as = "Option<TaskKind>")]
    #[serde(default, skip_serializing_if = "TaskKind::is_task")]
    pub kind: TaskKind,
    /// Never said: every Arc is equal (ADR 0227). An engine from before says
    /// it of its Person's main one.
    #[ts(optional, as = "Option<bool>")]
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub main: bool,
    /// Of an Arc, its messages its Person has not read, as its row says
    /// (`ListedThread::unread`).
    #[ts(optional, as = "Option<u32>")]
    #[serde(default, skip_serializing_if = "unread_none")]
    pub unread: u32,
    /// When its Person pinned it, as its row says (`ListedThread::pinned`).
    #[ts(optional, type = "number")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pinned: Option<i64>,
}

/// Whether there is nothing unread, so `unread` is left out.
fn unread_none(unread: &u32) -> bool {
    *unread == 0
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "agents/")]
pub struct ThreadList {
    #[ts(type = "number")]
    pub at: i64,
    #[serde(rename = "tasks", alias = "threads")]
    pub threads: Vec<ListedThread>,
    /// The Tasks that left this Project for another, and where each
    /// went, the oldest first (ADR 0150, decision 7): a window that was
    /// closed as one moved puts its Panes again there. One that came
    /// back is not here.
    #[ts(as = "Option<Vec<Went>>", optional)]
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub went: Vec<Went>,
    /// With `short`: this Project's Tasks as cards, the latest first, at
    /// most 50, those archived left out; with `task` or `started`, all of
    /// those asked for.
    #[ts(as = "Option<Vec<TaskCard>>", optional)]
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cards: Vec<TaskCard>,
    /// With `scope: person`: the Tasks of your Person's other Projects, of
    /// this machine and their others, as cards, the latest first: 50, or
    /// with `waits` all that wait, or all asked for by `task` or
    /// `started`; none archived (ADR 0166 d4); a card of another machine
    /// says it (`machine`).
    #[ts(as = "Option<Vec<TaskCard>>", optional)]
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub elsewhere: Vec<TaskCard>,
    /// With `scope: person`: your Person's other Projects with no Task
    /// but archived ones, so no card in `elsewhere`; `act task.new`
    /// starts one there by its `project`. An engine from before names
    /// none of its own.
    #[ts(as = "Option<Vec<EmptyProject>>", optional)]
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub empty: Vec<EmptyProject>,
    /// With `scope: person`: the machines that gave nothing, so their
    /// Tasks are not in `elsewhere` (`crate::cards`).
    #[ts(as = "Option<Vec<String>>", optional)]
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub away: Vec<String>,
    /// With `waits`, `task` or `started`: the machines that answered but
    /// did not say they gave every Task asked for, so some may be missing.
    #[ts(as = "Option<Vec<String>>", optional)]
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub partly: Vec<String>,
    /// With `scope: person`: some Tasks were not read, because you may not
    /// look, not because none waits there. Your Person has not trusted this
    /// Project, so `elsewhere` is empty; or Banda could not say who began
    /// this Task, so it has none of the other machines'.
    #[ts(as = "Option<bool>", optional)]
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub withheld: bool,
    /// This Project's Arcs' unread messages together, those archived left
    /// out, whatever the listing keeps (ADR 0187, decision 8,
    /// `arcs::unread`). Always said: a list without it is of an
    /// engine from before, whose sum is not known.
    #[ts(as = "Option<ArcsUnread>", optional)]
    #[serde(default)]
    pub arcs: ArcsUnread,
    /// The Person whose marks it read (#3425, `starters::Reader`): a
    /// window follows only their marks, and reads again a Task's row
    /// where it moved for another. None for an Agent's in whose Task
    /// another Person wrote, which shows no mark, and from an engine from
    /// before.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reader: Option<PersonId>,
    /// This engine says each row's change whole, in `thread.listed`
    /// (P4-5): a list it answers puts that row in place and works out
    /// nothing of the Task's. An engine from before leaves it out, and a
    /// list of it follows each fact as before.
    #[ts(as = "Option<bool>", optional)]
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub rows: bool,
}

/// One of the Person's other Projects with no Task but archived ones, as `tasks` with
/// `scope: person` finds it beside the cards (`crate::cards`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "agents/")]
pub struct EmptyProject {
    pub project: ProjectId,
    pub project_name: String,
    /// The machine it is on, where it is another than this one.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub machine: Option<String>,
}

/// A Question that waits for an answer, as a list names it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "agents/")]
pub struct Asking {
    pub item: ItemId,
    /// When it was asked, in ms since the epoch.
    #[ts(optional, type = "number")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asked: Option<i64>,
    pub title: String,
    /// Its choices, when a click on one answers it: no form to fill in
    /// and no plan to read (ADR 0056, decision 3).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub choices: Vec<Choice>,
    /// What names the sub-agent that asks (ADR 0103, decision 28); none
    /// for the Agent's own.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asker: Option<String>,
    /// The side chat it stands in, where one asks: it is read there, as it
    /// is in no page of its Task's (ADR 0209).
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub side: Option<ThreadId>,
    /// The message it asks to let in, from an Agent of a Project its
    /// Person has not trusted (ADR 0166, decision 3): its Task's title and
    /// its words, on one line. The card says it under the word Held.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub held: Option<String>,
    /// Whether its Agent asked it with `ask`, not its Harness: the one
    /// another Task points at (`point`). Left out when not.
    #[ts(optional, as = "Option<bool>")]
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub ask: bool,
}

/// A Thread's latest turn that began, and where it stands: it runs, or how
/// it ended. A turn that waits, or that a Person took back, never began. Of
/// one that ended silent ([`TurnView::silent`]) it is the one before
/// that did not, if any.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "agents/")]
pub struct LatestTurn {
    pub turn: TurnId,
    pub state: TurnState,
    /// When it began to run, in milliseconds since the epoch.
    #[ts(type = "number")]
    pub began: i64,
    /// When its Task came to rest after it, in ms since the epoch: as it
    /// ended, or as the last sub-agent or Crew that worked on after it did
    /// (ADR 0103, decision 19), or the wait it went into, with no turn after
    /// (ADR 0168). None while it runs.
    #[ts(optional, type = "number")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rested: Option<i64>,
    /// Why it ended as it did, when the Harness or the engine said.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    /// What its Agent tells its Person, with `notify` (ADR 0057).
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    /// What failed, when the turn failed for a reason the Person mends.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub failure: Option<Failure>,
    /// It went into a wait (ADR 0168, decision 1): its Person did not
    /// open it, as one Banda opened with news, or what its Task waits on
    /// was set since it began. While its Task still waits, its end calls
    /// no one. A turn its Person opened in a Task that waited already
    /// calls as any other. So too one that left its Person nothing
    /// ([`TurnView::silent`]), whatever its Task waits on.
    #[ts(as = "Option<bool>", optional)]
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub into_wait: bool,
    /// It is the last of as many turns in a row as Banda opens for news
    /// within a day (`waits::of_latest`): the next news is only posted in
    /// its Task, until its Person or a Task writes there, or the first of
    /// them is a day old. A list says it of a Task's latest turn, and its
    /// card says `quiet` (#3447).
    #[ts(as = "Option<bool>", optional)]
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub quiet: bool,
}

/// One thing a Task waits on (ADR 0159): a subject of an App's facts.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "agents/")]
pub struct WaitsOn {
    /// The App whose facts it waits on, as `pulls`.
    pub source: String,
    /// The subject of those facts, in that App's words: a pull request's
    /// address.
    pub subject: String,
    /// What it is called where the Task shows it, as "#595": the App's
    /// word, or the subject where it gave none.
    pub label: String,
    /// When the wait was set, in milliseconds since the epoch.
    #[ts(type = "number")]
    pub since: i64,
    /// What its Agent meant to do as it ends, if it said (#3446). The
    /// store reads them; a list gives them to the Person its Task acts
    /// for alone (`listing::worded`), and no fact or card carries them.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub words: Option<String>,
    /// When its next moment is, of a time or of a call an App is asked, in
    /// milliseconds since the epoch.
    #[ts(optional, type = "number")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next: Option<i64>,
    /// How often it comes again, in milliseconds: a time that does, and a
    /// call (ADR 0226).
    #[ts(optional, type = "number")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub every: Option<i64>,
    /// The App a call is asked of.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub app: Option<String>,
    /// When a call answered last. What it answered is not here: its Agent
    /// says it.
    #[ts(optional, type = "number")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub looked: Option<i64>,
    /// When what a call answered was last another thing than before.
    #[ts(optional, type = "number")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub changed: Option<i64>,
    /// Since when a call gives no answer: when it answered last, or when
    /// the wait was set.
    #[ts(optional, type = "number")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub silent_since: Option<i64>,
    /// How its subject stands, in its App's few words, as "every check
    /// passed": a card says it to who leads the Task (#5776). No list or
    /// fact carries it, as its change says nothing of the Task.
    #[ts(skip)]
    #[serde(skip)]
    pub stands: Option<String>,
}

impl WaitsOn {
    /// It as every reader may be told it, and as a row is compared to say
    /// whether its Task moved: without what its Agent meant, which is its
    /// Person's, and without what each look of a call moves and no fact
    /// says, its last look and its next, which a list's own read has. The
    /// rest stays, and is as old as the last fact of its Task: who shows
    /// it reads the row anew.
    pub fn shared(self) -> WaitsOn {
        let call = self.source == crate::waits::CALL;
        WaitsOn {
            words: None,
            looked: None,
            stands: None,
            next: self.next.filter(|_| !call),
            ..self
        }
    }

    /// It says what its row keeps of its moments, for where its Task shows
    /// it: when it comes next and how `often`, of a time and of a call
    /// alone, as another wait's time is how long it lasts with no news; and
    /// of a call its App, and since when it gives no answer, where its last
    /// looks `failed`: since it answered last, or since it was set.
    pub fn timed(&mut self, often: i64, next: i64, failed: i64) {
        let call = self.source == crate::waits::CALL;
        if self.on_clock() {
            self.next = (next > 0).then_some(next);
            self.every = (often > 0).then_some(often);
        }
        if call {
            let app = self.subject.split(['.', ' ']).next().unwrap_or_default();
            self.app = Some(app.to_owned());
            self.silent_since = (failed > 0).then(|| self.looked.unwrap_or(self.since));
        }
    }

    /// Whether it comes by the clock: a time, or a call asked each while.
    pub fn on_clock(&self) -> bool {
        [crate::waits::TIME, crate::waits::CALL].contains(&self.source.as_str())
    }

    /// Whether its Task stands waiting on it: not on what an Arc asked to be
    /// told of other Tasks, which no turn's end waits for (ADR 0220).
    pub fn holds(&self) -> bool {
        self.source != crate::waits::TASKS
    }

    /// Since when it is, by this machine's clock: none where it came with an
    /// Arc from another (`ThreadRows::tasks_asked_before`), and so kept as 0.
    pub fn since_here(&self) -> Option<i64> {
        (self.since > 0).then_some(self.since)
    }
}
