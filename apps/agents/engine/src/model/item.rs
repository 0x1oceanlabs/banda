//! One entry of a Task, and what each kind of it holds. Kept apart from
//! `model.rs` for its size; the model's, as the rest.

use super::{
    Changed, CrewId, CrewStart, Field, ImageId, ItemId, Moved, PlanStep, Pointer, Reaction,
    SentBody, SideDraft, SubagentId, ThreadId, TurnId, Values, VisualId,
};
use banda_kernel::{Participant, ProjectId};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// What kind of action a tool call is, as the Harness says.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "agents/")]
pub enum ToolKind {
    Read,
    Edit,
    Delete,
    Move,
    Search,
    Execute,
    Think,
    Fetch,
    Other,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "agents/")]
pub enum ToolStatus {
    Pending,
    Running,
    Done,
    Failed,
}

/// The Task of another Project whose Agent wrote a message here (ADR
/// 0166): where it is, and its Project's name and its title as they were
/// when it wrote. The Project's own list knows no such Task, so the
/// message says who wrote it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "agents/")]
pub struct FromTask {
    pub project: ProjectId,
    pub thread: ThreadId,
    pub project_name: String,
    pub title: String,
    /// For a Task of another machine of the Person's network: that
    /// machine's name, as it was.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub machine: Option<String>,
}

/// One answer a Question offers. The Harness wrote it; Banda passes it on
/// unchanged.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "agents/")]
pub struct Choice {
    pub id: String,
    pub name: String,
    pub allows: bool,
    /// The Harness keeps this answer for next time.
    #[serde(default)]
    pub always: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "agents/")]
pub enum QuestionState {
    Open,
    Answered,
    /// It can no longer be answered: its turn ended first.
    Closed,
}

/// An image in a message or tool result. Its bytes are kept apart, in
/// the Project's data, `projects/<id>/images/`, and read with `agents.image`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "agents/")]
pub struct Image {
    pub id: ImageId,
    /// Its kind: `image/png`, `image/jpeg`, `image/gif` or `image/webp`.
    pub mime: String,
    /// How large it is, in bytes.
    pub size: u32,
    /// The name of the file it came from, if it had one.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
}

/// What a tool call shows besides its title.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[ts(export, export_to = "agents/")]
pub enum ToolContent {
    /// The bytes are kept in the Project's images folder, as for messages.
    Image {
        image: Image,
    },
    Text {
        text: String,
    },
    /// A file's text before and after the change; none before for a new
    /// file.
    Diff {
        path: String,
        #[ts(optional)]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        old: Option<String>,
        new: String,
    },
    /// Where what its command prints shows: the tool call's output.
    Terminal,
}

/// What a command printed, as far as Banda keeps it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "agents/")]
pub struct Output {
    pub text: String,
    /// How the command ended, once it has.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exit: Option<Exit>,
    /// It printed more than Banda keeps.
    #[serde(default)]
    pub cut: bool,
}

/// How a command ended: its exit code, or the signal that stopped it;
/// neither when the Harness does not know.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "agents/")]
pub struct Exit {
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<i32>,
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signal: Option<String>,
}

/// What one Thread entry holds.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[ts(export, export_to = "agents/")]
#[expect(
    clippy::large_enum_variant,
    reason = "a Question's asker fields grow it; boxed whole in #3530"
)]
pub enum Body {
    Message {
        text: String,
        #[serde(default)]
        images: Vec<Image>,
        /// It answers what this Thread's Agent asked another Thread's
        /// (ADR 0019); its author is that Thread's Agent.
        #[ts(as = "Option<bool>", optional)]
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        answers: bool,
        /// Another Task's Agent tells it, and waits for no reply (ADR
        /// 0166, decision 5); its author is that Task's Agent.
        #[ts(as = "Option<bool>", optional)]
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        tells: bool,
        /// The Task of another Project whose Agent wrote it (ADR 0166).
        #[ts(optional)]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        from: Option<Box<FromTask>>,
        /// The Question whose answer is all it tells, so it shows once
        /// (#3439); none once its Person changed it (`message.edited`).
        #[ts(optional)]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        question: Option<ItemId>,
        /// The message of its Thread it answers, which a window draws as a
        /// quote over it and the Harness reads first (#2742, row 68).
        #[ts(optional)]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        replies: Option<ItemId>,
        /// A request for a draft in a side chat. Its text says what
        /// the Person did and a change of text clears the request.
        #[ts(optional)]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        draft: Option<SideDraft>,
        /// The reactions set on it, each by whom (#2742, rows 68 and 81).
        /// A Person it names is named anew as a Task moves, as `edited_by`.
        #[ts(as = "Option<Vec<Reaction>>", optional)]
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        reactions: Vec<Reaction>,
        /// Each other than its author who changed it while it waited: its
        /// Task's Agent counts them among those who wrote to it (#3407).
        /// A Person it names is named anew as a Task moves between machines
        /// (`moving::rows::named_as`), as `answered_by` and `closed_by` are.
        #[ts(as = "Option<Vec<Participant>>", optional)]
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        edited_by: Vec<Participant>,
        /// Another Task's Question its Agent points at with `point`
        /// (#3493), which a window draws in place of `text`: `text` is
        /// the line a window from before says instead.
        #[ts(optional)]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        points: Option<Box<Pointer>>,
    },
    Thought {
        text: String,
    },
    Tool {
        title: String,
        /// What a command does in its Harness's own words, as Claude Code
        /// describes one; the Thread's line says it in place of the
        /// command when it is there. None for any other call.
        #[ts(optional)]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        about: Option<String>,
        tool: ToolKind,
        status: ToolStatus,
        /// What it shows besides its title, as the Harness last said.
        #[serde(default)]
        content: Vec<ToolContent>,
        /// What the command printed.
        #[ts(optional)]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        output: Option<Output>,
        /// A page cut its output or a text to their head: `agents.task`
        /// with `entry` gives it whole (P4-1a-2). Never kept.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        #[ts(as = "Option<bool>", optional)]
        more: bool,
    },
    /// What the Agent means to do in this turn, step by step.
    Plan {
        steps: Vec<PlanStep>,
    },
    Question {
        title: String,
        choices: Vec<Choice>,
        /// A form to fill in, when the Harness asks for more than a choice.
        /// Its choices then submit it or skip it.
        #[ts(optional)]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        form: Option<Vec<Field>>,
        /// The plan the Agent asks to carry out, when it asks to leave plan
        /// mode.
        #[ts(optional)]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        plan: Option<String>,
        state: QuestionState,
        #[ts(optional)]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        answer: Option<String>,
        /// What the Person filled in the form.
        #[ts(optional)]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        values: Option<Values>,
        /// The sub-agent that asks, when it is not the Agent itself. Its
        /// Question is an entry of the Thread, not of its lane, so the
        /// Thread asks (ADR 0103, decision 8).
        #[ts(optional)]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        sub: Option<SubagentId>,
        /// The Crew whose agent asks, between turns, while it is the one
        /// Crew at work (ADR 0103, decision 28).
        #[ts(optional)]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        crew: Option<CrewId>,
        /// The Crew Claude asks to start, as its script's `meta` says it
        /// (ADR 0103, decision 30).
        #[ts(optional)]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        start: Option<Box<CrewStart>>,
        /// The App that asks, by its id, when it is no Harness: it acts
        /// on the answer itself, and its Question outlives the turn it
        /// was asked in (`asks.rs`).
        #[ts(optional)]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        app: Option<String>,
        /// A quiet line under the title: what each answer means.
        #[ts(optional)]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        note: Option<String>,
        /// A held message's line, as `Asking::held` says it.
        #[ts(optional)]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        held: Option<String>,
        /// The account an Agent asks to move the Tasks its form ticks to
        /// (`switch_asks.rs`): the Person's yes moves each, as `switch` does.
        #[ts(optional)]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        moves_to: Option<String>,
        /// Who answered it (#3374). A Harness's Question's answer steers
        /// the Agent, as a message does, so its Task stands as them too;
        /// an App's goes to the App alone, and the Agent's own `ask`'s
        /// reaches it as its Person's message.
        #[ts(optional)]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        answered_by: Option<Participant>,
        /// When it was answered, in milliseconds: a decision says when
        /// its Person took it (#3445).
        #[ts(optional, type = "number")]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        answered_at: Option<i64>,
        /// Who closed it (#4001): the one whose turn or lane ended, the
        /// asker that took it back, or its Thread's Agent where no one
        /// waits for it any more. A Person it names is named anew as a
        /// Task moves between machines (`moving::rows::named_as`).
        #[ts(optional)]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        closed_by: Option<Participant>,
        /// Why, in the words of the one that closed it, where it gave any:
        /// an Agent that takes its Question back (`own_asks::unask`).
        #[ts(optional)]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        closed_why: Option<String>,
        /// What it is about, in the asker's words, as markdown a reply is
        /// drawn with: enough to decide by with nothing else of the Task
        /// read (ADR 0191). An Agent's own `ask` says it (`own_asks.rs`).
        #[ts(optional)]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        about: Option<String>,
        /// What it decides, by its one form: a pull request's or an
        /// issue's page (`banda_forge`), so another Task finds it by that
        /// (#3445).
        #[ts(optional)]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        on: Option<String>,
    },
    /// A line from Banda about the Thread, such as a session the
    /// Harness could not continue.
    Notice {
        text: String,
        /// What its Agent reads in place of `text`, where the Person is
        /// told less: what it is to do, and where, is its alone (#4129).
        #[ts(optional)]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        agent: Option<String>,
        /// The Task the line is of, where it is of one: by its ID alone,
        /// as a wake carries none of its words (ADR 0185, decision 7).
        /// The window reads its title as its Person (#4613).
        #[ts(optional)]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        task: Option<ThreadId>,
    },
    /// The Thread moved from the Harness entry `from` to `to` before this
    /// turn (ADR 0078), or `changed` else of who runs it: the Thread's
    /// divider. `from` is `to` where only that changed.
    Moved {
        from: String,
        to: String,
        how: Moved,
        #[serde(default)]
        changed: Box<Changed>,
    },
    /// A page the Agent showed its Person (ADR 0037): read with
    /// `agents.visual`, it shows as tall as `heights` says for its width,
    /// or `height` pixels, till it says its own.
    Visual {
        visual: VisualId,
        title: String,
        height: u32,
        /// How tall the page laid out at each of several widths, as the
        /// window found when it showed; none without a window.
        #[serde(default)]
        heights: Vec<Fit>,
    },
    /// An issue the Agent drafted, for its Person to send to Banda on
    /// GitHub, or not (ADR 0039, decision 3): about a Problem of Banda's,
    /// or about none.
    Issue {
        /// The Problem's; empty for an issue about no Problem.
        fingerprint: String,
        title: String,
        body: String,
        /// The issue it comments on instead, which has the fingerprint.
        #[ts(optional)]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        comment_on: Option<u32>,
        state: IssueState,
        /// Where it went, once it did.
        #[ts(optional)]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        url: Option<String>,
    },
    /// Where a sub-agent started, which shows it (ADR 0103, decision 15):
    /// its record is the Thread's `subagents`, its work its own lane.
    Subagent {
        subagent: SubagentId,
    },
    /// A message its parent sent sub-agent `subagent` after its brief, as
    /// Claude's SendMessage does (ADR 0103, decision 25): where its parent
    /// sent it, the Thread's turn or its parent's lane, and in its own
    /// lane, where it came among its work. `text` is the message's words,
    /// none when the Harness did not send them, as for one queued for a
    /// sub-agent at work.
    Messaged {
        subagent: SubagentId,
        #[ts(optional)]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        text: Option<String>,
    },
    /// Where a Crew started, which shows it (ADR 0103, decision 18): its
    /// record is the Thread's `crews`.
    Crew {
        crew: CrewId,
    },
    /// What this Thread's Agent asked or told another Task, and how it
    /// stands, which Banda keeps (ADR 0166, decision 11).
    Sent {
        #[serde(flatten)]
        sent: SentBody,
    },
}

/// Where an issue the Agent drafted stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "agents/")]
pub enum IssueState {
    /// It waits for the Person.
    Drafted,
    /// `gh` filed it, or its comment, at its address; or, with none, it
    /// went to Banda's team, which files it (ADR 0172). A new state would
    /// be one a window of the last Dev could not read.
    Sent,
    /// GitHub opened in the browser with it, for the Person to send there.
    Opened,
    /// The Person did not send it.
    Cancelled,
}

/// How tall a page lays out at a width, in CSS pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "agents/")]
pub struct Fit {
    pub width: u32,
    pub height: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "agents/")]
pub struct Item {
    pub id: ItemId,
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub turn: Option<TurnId>,
    pub author: Participant,
    #[ts(type = "number")]
    pub at: i64,
    pub body: Body,
}
