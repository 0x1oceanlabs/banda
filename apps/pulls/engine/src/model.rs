//! The pulls module's words (ADR 0076): a pull request linked to a Thread,
//! what GitHub last said of it, what it needs and whose turn it is.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

pub use banda_forge::PullRef;

/// Who linked a pull request to a Thread.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "pulls/")]
pub enum By {
    /// The Person, by its URL or number.
    Person,
    /// Create PR in the Thread's details.
    Created,
    /// The Thread's Agent: its own `gh pr create`, or its tool.
    Agent,
}

impl By {
    pub(crate) fn word(self) -> &'static str {
        match self {
            By::Person => "person",
            By::Created => "created",
            By::Agent => "agent",
        }
    }

    pub(crate) fn from_word(word: &str) -> By {
        match word {
            "created" => By::Created,
            "agent" => By::Agent,
            _ => By::Person,
        }
    }

    /// It was made in the Thread, which works on it (ADR 0076, decision 4).
    pub fn made(self) -> bool {
        self != By::Person
    }
}

/// Open, closed, or merged.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "pulls/")]
pub enum State {
    Open,
    Closed,
    Merged,
}

/// Its checks, summed up (ADR 0076, decision 2).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "pulls/")]
pub enum Checks {
    /// Any failed or was cancelled.
    Failing,
    /// None failed, and some still run.
    Running,
    /// None failed or runs, and some passed.
    Passing,
}

/// How many of its checks passed, failed and run, a re-run counted once.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "pulls/")]
pub struct Counted {
    pub passed: u32,
    pub failed: u32,
    pub running: u32,
    /// Every check, the skipped and neutral too.
    pub total: u32,
}

/// What its reviewers decided.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "pulls/")]
pub enum Review {
    Approved,
    ChangesRequested,
    /// A review the branch's rules ask for, not given yet.
    Required,
}

/// How someone last spoke on a pull request.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "pulls/")]
pub enum How {
    Commented,
    /// A review with comments, and no verdict.
    Reviewed,
    Approved,
    ChangesRequested,
}

/// The last word on a pull request of someone else than the Person's
/// account: a comment or a review, by whom and when.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "pulls/")]
pub struct Spoke {
    pub by: String,
    pub how: How,
    /// In ms since the epoch, by GitHub's clock.
    #[ts(type = "number")]
    pub at: i64,
}

/// The last time a pull request left its merge queue unmerged.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "pulls/")]
pub struct LeftQueue {
    /// In ms since the epoch, by GitHub's clock.
    #[ts(type = "number")]
    pub at: i64,
    /// GitHub's word for why, as `failed_checks` or `manual`.
    pub why: String,
    /// Who took it out: the queue itself, or a person by hand.
    pub by: String,
    /// The queue's own commit, on which its checks ran; empty where it
    /// had none.
    pub commit: String,
    /// The checks that failed on that commit, by their names.
    pub failed: Vec<String>,
}

impl LeftQueue {
    /// Why it left the queue of `base`, in a few words.
    pub(crate) fn why(&self, base: &str) -> String {
        match self.why.as_str() {
            "failed_checks" => "checks failed there".into(),
            "merge_conflict" => format!("it conflicts with {base} there"),
            "manual" => format!("taken out by {}", self.by),
            why => format!("GitHub says {}", why.replace('_', " ")),
        }
    }
}

/// What GitHub said of a pull request, the last time it was read.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "pulls/")]
pub struct Snapshot {
    pub state: State,
    pub draft: bool,
    pub title: String,
    pub head: String,
    /// The head's commit; empty in a read kept before Banda read it.
    #[serde(default)]
    pub commit: String,
    pub base: String,
    /// None when it has no checks.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub checks: Option<Checks>,
    pub counted: Counted,
    /// A workflow with a check here has not ended, though none of its
    /// checks may run: GitHub lists a job that waits for another only once
    /// that one ended.
    #[ts(optional, as = "Option<bool>")]
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub to_come: bool,
    /// How many of its head's checks had passed and failed when Banda last
    /// said that they ended with one red: the same end is not said again,
    /// as after a check that ran again.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end_said: Option<(u32, u32)>,
    /// The checks of its head that failed, by their names.
    #[ts(optional, as = "Option<Vec<String>>")]
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub failed: Vec<String>,
    /// None when no review is asked for or given.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub review: Option<Review>,
    /// The last comment or review of someone else than the Person's
    /// account, among its newest. None when no one else spoke, and in a
    /// read kept before Banda read it.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spoke: Option<Spoke>,
    /// When checks of its head are missed, where the head before had
    /// some: 15 minutes after Banda first read the new head (ADR 0159,
    /// decision 3). None once a check came, or it was said.
    #[ts(optional, type = "number")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub checks_due: Option<i64>,
    /// A review is asked of the Person's account.
    pub asked_of_you: bool,
    /// It conflicts with its base.
    pub conflicts: bool,
    /// GitHub merges it once it may.
    pub auto_merge: bool,
    /// It is in its base's merge queue.
    #[ts(optional, as = "Option<bool>")]
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub queued: bool,
    /// None where it never left one unmerged, and in a read kept before
    /// Banda read it.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub left_queue: Option<LeftQueue>,
    pub additions: u32,
    pub deletions: u32,
    /// When it last changed on GitHub, in ms since the epoch.
    #[ts(type = "number")]
    pub updated_at: i64,
    #[ts(optional, type = "number")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub merged_at: Option<i64>,
    #[ts(optional, type = "number")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub closed_at: Option<i64>,
    /// When Banda read it.
    #[ts(type = "number")]
    pub synced_at: i64,
}

impl Snapshot {
    /// None of its head's checks runs, and none is still to come.
    pub(crate) fn ended(&self) -> bool {
        self.counted.running == 0 && !self.to_come
    }

    /// GitHub merges it with no step more of anyone's.
    pub(crate) fn merges_itself(&self) -> bool {
        self.auto_merge || self.queued
    }
}

/// What a pull request needs, the most urgent first (ADR 0076, decision 3).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "pulls/")]
pub enum Need {
    Conflicts,
    Changes,
    Failing,
    /// Passing, approved or no review asked, not a draft.
    Ready,
    Review,
    Running,
    Draft,
    Merged,
    Closed,
}

/// Whose turn it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "pulls/")]
pub enum Turn {
    /// The Person's: to merge, to review, to mend.
    Person,
    /// An Agent's: its Thread works on it, or will be told.
    Agent,
    /// Its checks run, a review is asked of someone else, or GitHub merges
    /// it by itself.
    Waiting,
    /// Merged or closed.
    Landed,
}

/// A pull request linked to the Project's Threads, as a list shows it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "pulls/")]
pub struct Pull {
    #[serde(flatten)]
    pub pull: PullRef,
    pub url: String,
    /// The Tasks that link it, the first linked first.
    #[serde(rename = "tasks", alias = "threads")]
    pub threads: Vec<String>,
    /// The Thread that works on it: the one that made it, or else the last
    /// that linked it.
    pub owner: String,
    /// How it came to its owner.
    pub by: By,
    /// A Task that links it waits on it, as the Tasks say (ADR 0159,
    /// decision 4): Banda tells its Agent the news of it.
    pub auto_fix: bool,
    /// None until it was read.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub snapshot: Option<Snapshot>,
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub need: Option<Need>,
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub turn: Option<Turn>,
}

/// The Project's pull requests, the most urgent first.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "pulls/")]
pub struct Listed {
    pub pulls: Vec<Pull>,
    /// Why GitHub could not be read, in plain words: no `gh`, no sign-in.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub missing: Option<String>,
    /// When GitHub was last read for the Project.
    #[ts(optional, type = "number")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub synced_at: Option<i64>,
}

/// A pull request linked to a Thread, or let go of.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "pulls/")]
pub struct Linked {
    pub thread: String,
    #[serde(flatten)]
    pub pull: PullRef,
    pub url: String,
    pub by: By,
}

/// What `link` and `unlink` are asked.
#[derive(Clone, Debug, Deserialize, TS, JsonSchema)]
#[ts(export, export_to = "pulls/")]
pub struct LinkAsk {
    /// Its URL, or `#42` for one of the Project's own repository.
    pub pull: String,
    /// The Task; an Agent's own when it asks, so it leaves it out.
    #[serde(default, rename = "task", alias = "thread")]
    #[ts(optional, rename = "thread")]
    pub thread: Option<String>,
}

/// What `tell` is asked.
#[derive(Clone, Debug, Deserialize, TS, JsonSchema)]
#[ts(export, export_to = "pulls/")]
pub struct TellAsk {
    /// Its URL, or `#42` for one of the Project's own repository.
    pub pull: String,
    /// Whether the Tasks that link it wait on it.
    pub on: bool,
}

/// What `list_thread` is asked.
#[derive(Clone, Debug, Default, Deserialize, TS, JsonSchema)]
#[ts(export, export_to = "pulls/")]
pub struct ThreadAsk {
    /// The Task; an Agent's own when it asks, so it leaves it out.
    #[serde(default, rename = "task", alias = "thread")]
    #[ts(optional, rename = "thread")]
    pub thread: Option<String>,
}

/// What `page` is asked: a pull request, by its URL or `#42` in the
/// Project's own repository.
#[derive(Clone, Debug, Deserialize, TS, JsonSchema)]
#[ts(export, export_to = "pulls/")]
pub struct PageAsk {
    pub pull: String,
}

/// A pull request as its Pane shows it (ADR 0154, decision 4): what the
/// list knows of it, and its words and conversation, read while the Pane
/// is open.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "pulls/")]
pub struct Page {
    pub pull: PullRef,
    pub url: String,
    /// Its author's login; empty for a deleted account.
    pub author: String,
    /// Its description, in GitHub's Markdown.
    pub body: String,
    #[ts(type = "number")]
    pub created_at: i64,
    pub snapshot: Snapshot,
    /// Its conversation's comments, the oldest first, the last 50.
    pub comments: Vec<Said>,
    /// Its checks one by one, a re-run counted once: the failed first,
    /// then the running, the passed and the skipped, each by its name.
    pub checks: Vec<Check>,
    /// The one thing to do next, and why, as the Pane's foot says it
    /// (ADR 0154, decision 5).
    pub next: Next,
    /// The ways its repository lets it merge, the one GitHub picks for the
    /// Person first; none where the Person may not merge it.
    pub ways: Vec<Way>,
    /// The steps its `⋯` holds beside the button's own, each one GitHub
    /// lets the Person take.
    pub more: Vec<Step>,
    /// The commit its branch stands at: a merge lands only this one.
    pub head_oid: String,
    /// The commit its base branch is at: its files are what `head_oid`
    /// changed since it left this one, as its Code shows them.
    pub base_oid: String,
    /// How many files it changes.
    pub files: u32,
    /// Whether a Task of the Project waits on it, so Banda tells that
    /// Task's Agent its news (ADR 0159, decision 4); none where no Task
    /// links it, so there is no one to tell.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub told: Option<bool>,
    /// The Task that works on it, where one links it: the one that made
    /// it, or else the last that linked it. An Agent's work goes there.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub task: Option<String>,
}

/// What the Pane's one button does next, with the words beside it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "pulls/")]
pub struct Next {
    /// None where nothing is the Person's to do here: the words say who
    /// or what is waited for.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub act: Option<Step>,
    pub why: String,
    /// Where the next thing is an Agent's work, as a check that failed:
    /// what to ask of it. The Person reads it in a Task's composer and
    /// sends it; nothing sends it by itself (ADR 0154, decision 5).
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub agent: Option<AgentWork>,
}

/// What a Person may ask an Agent to do to a pull request.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "pulls/")]
pub struct AgentWork {
    pub kind: Work,
    /// The message, written for the Agent: what is wrong, where, and
    /// what to do.
    pub words: String,
}

/// The work an Agent is asked for, which names the foot's button.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "pulls/")]
pub enum Work {
    /// A check failed: Fix with the Agent.
    Fix,
    /// It conflicts with its base: Resolve with the Agent.
    Resolve,
    /// A review asked for changes: Answer with the Agent.
    Answer,
}

/// A step the Person takes on a pull request: the foot's button, a way of
/// its arrow, an item of its `⋯`, or a comment.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[ts(export, export_to = "pulls/")]
pub enum Step {
    /// Merges it now, in `way`.
    Merge {
        way: Way,
    },
    /// GitHub merges it in `way` once it may.
    MergeWhenReady {
        way: Way,
    },
    /// GitHub no longer merges it by itself.
    CancelAutoMerge,
    /// A draft asks to be merged.
    Ready,
    /// It goes back to being a draft.
    Draft,
    Close,
    Reopen,
    /// Deletes its branch on GitHub, once it is merged or closed.
    DeleteBranch,
    /// Says `body` in its conversation, as the Person.
    Comment {
        body: String,
    },
}

/// How a pull request is merged.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "pulls/")]
pub enum Way {
    /// Its commits as one.
    Squash,
    /// Its commits, each on the base.
    Rebase,
    /// A merge commit.
    Merge,
}

/// What `act` is asked: a step on a pull request, by its URL or `#42`.
#[derive(Clone, Debug, Deserialize, TS, JsonSchema)]
#[ts(export, export_to = "pulls/")]
pub struct ActAsk {
    pub pull: String,
    pub step: Step,
    /// The commit the Person saw it at, `Page.head_oid`: a merge of a
    /// branch pushed since is refused, not landed unseen.
    #[serde(default)]
    #[ts(optional)]
    pub seen: Option<String>,
}

/// One check of a pull request, its newest run.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "pulls/")]
pub struct Check {
    /// `workflow / job`, or a status's context.
    pub name: String,
    pub ran: Ran,
    /// Its page on GitHub or at its service, where it has one.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub url: Option<String>,
    /// When it started, in ms since the epoch.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "number")]
    pub started_at: Option<i64>,
    /// When it ended; none while it runs.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "number")]
    pub ended_at: Option<i64>,
}

/// How a check stands. Their order is the order they are shown in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "pulls/")]
pub enum Ran {
    /// It failed, was cancelled or timed out.
    Failed,
    /// It runs still, or waits for someone.
    Running,
    Passed,
    /// Skipped or neutral: it counts, and says nothing.
    Skipped,
}

/// A comment of a pull request's conversation.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "pulls/")]
pub struct Said {
    pub author: String,
    pub body: String,
    #[ts(type = "number")]
    pub at: i64,
}

/// What `issue` is asked: an issue of the Project's own repository, by
/// its URL or `#42`.
#[derive(Clone, Debug, Deserialize, TS, JsonSchema)]
#[ts(export, export_to = "pulls/")]
pub struct IssueAsk {
    pub issue: String,
}

/// Numbers a reply writes bare, as `#42`, asked of the Project's
/// repository on GitHub (ADR 0154, decision 1).
#[derive(Clone, Debug, Deserialize, TS, JsonSchema)]
#[ts(export, export_to = "pulls/")]
pub struct NamedAsk {
    pub numbers: Vec<u32>,
}

/// An issue as its Pane shows it (ADR 0154, decision 6), read while the
/// Pane is open.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "pulls/")]
pub struct IssuePage {
    /// Where it lives: its host, repository and number.
    pub issue: PullRef,
    pub url: String,
    pub title: String,
    /// Its author's login; empty for a deleted account.
    pub author: String,
    /// Its description, in GitHub's Markdown.
    pub body: String,
    #[ts(type = "number")]
    pub created_at: i64,
    pub open: bool,
    /// Its conversation's comments, the oldest first, the last 50.
    pub comments: Vec<Said>,
    /// What GitHub lets the Person do to it at its foot: close it, or
    /// open it again.
    pub steps: Vec<IssueStep>,
    /// What to ask an Agent that takes it, for "Start a Task on it": the
    /// Person reads it in a New Task's composer and sends it.
    pub work: String,
}

/// A step the Person takes on an issue.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[ts(export, export_to = "pulls/")]
pub enum IssueStep {
    Close,
    Reopen,
    /// Says `body` in its conversation, as the Person.
    Comment {
        body: String,
    },
}

/// What `act_issue` is asked: a step on an issue, by its URL or `#42`.
#[derive(Clone, Debug, Deserialize, TS, JsonSchema)]
#[ts(export, export_to = "pulls/")]
pub struct IssueActAsk {
    pub issue: String,
    pub step: IssueStep,
}
