//! What the agents module says happened: its facts. Kept apart from
//! `model.rs` for its size; the model's, as the rest.

use super::{
    Changed, ChangedLines, Choice, Crew, CrewAgent, CrewId, CrewStart, CrewState, Exit, Failure,
    Field, Fit, FromTask, Image, IssueState, ItemId, ListedThread, Moved, Now, Offer, Phase,
    PlanStep, Pointer, Posted, SentBody, SessionTold, Settings, SideDraft, Stands, Subagent,
    SubagentId, SubagentState, TaskCan, TaskKind, TaskStep, ThreadId, ToolContent, ToolKind,
    ToolStatus, TurnCan, TurnId, TurnState, Usage, Values, VisualId, Wake, WhySupervised, WokeSeen,
};
use banda_kernel::{AgentId, Participant, PersonId, ProjectId};

banda_kernel::facts! {
/// What the agents module writes, version 1: each fact is an Event's
/// `kind` and `payload`. A fact says what happened, in its own fields, and
/// copies no view, but for what the engine works out and says once, after
/// the change that moved it (`thread.stands`, `thread.listed`): the Event
/// around it carries who and when. A Thread's
/// facts have the Thread as their subject, so a Pane follows one Thread.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fact in "agents/", version 1 {
    #[serde(rename = "thread.started")]
    ThreadStarted {
        thread: ThreadId,
        /// Whether the Task is in Plan mode, independent of its steps (ADR 0206).
        #[ts(optional, as = "Option<bool>")]
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        plan_mode: bool,
        title: String,
        /// The Harness it runs on. Older logs leave it out.
        #[ts(optional)]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        harness: Option<String>,
        /// Its Agent. Older logs leave it out.
        #[ts(optional)]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        agent: Option<AgentId>,
        /// The Thread of the event's author, when that is the Agent of
        /// another Thread (ADR 0098, decision 24). None for a Person's,
        /// and for a fork; older logs leave it out.
        #[ts(optional)]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        parent: Option<ThreadId>,
        /// The Copy of its Project's folder it works in, by its name (ADR
        /// 0145). None for one that works in the Project's folder.
        #[ts(optional)]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        copy: Option<String>,
        /// The Task it is a side chat of (ADR 0209): no list of Tasks
        /// shows it. None for any other.
        #[ts(optional)]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        side_of: Option<ThreadId>,
    },
    /// A message to the Agent, which queues a turn.
    #[serde(rename = "message.posted")]
    MessagePosted {
        item: ItemId,
        turn: TurnId,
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
        /// The Question whose answer is all it tells (#3439).
        #[ts(optional)]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        question: Option<ItemId>,
        /// The message of its Thread it answers (#2742, row 68).
        #[ts(optional)]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        replies: Option<ItemId>,
        /// A request for a draft in a side chat. Its text says what
        /// the Person did and a change of text clears the request.
        #[ts(optional)]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        draft: Option<SideDraft>,
        /// Its turn is a Person's, as [`TurnView::by_person`] says.
        #[ts(as = "Option<bool>", optional)]
        #[serde(default)]
        by_person: bool,
    },
    /// A message into the turn that runs, which it joins instead of
    /// queuing one; or a waiting message a Person sent now. It reads after
    /// what the Thread showed before it.
    #[serde(rename = "message.steered")]
    MessageSteered {
        item: ItemId,
        turn: TurnId,
        text: String,
        #[serde(default)]
        images: Vec<Image>,
        /// The message of its Thread it answers (#2742, row 68).
        #[ts(optional)]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        replies: Option<ItemId>,
    },
    /// A waiting message's text, changed before its turn ran, and who
    /// changed it besides its author, as the message keeps them (#3407).
    #[serde(rename = "message.edited")]
    MessageEdited {
        item: ItemId,
        text: String,
        #[ts(as = "Option<Vec<Participant>>", optional)]
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        edited_by: Vec<Participant>,
    },
    /// The turn runs. Its message reads after what the Thread showed
    /// before, unless an earlier turn ran it.
    #[serde(rename = "turn.started")]
    TurnStarted {
        turn: TurnId,
        /// The Harness entry, the account, it runs on (ADR 0078, decision
        /// 2). Older logs leave it out.
        #[ts(optional)]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        harness: Option<String>,
        /// The Person whose own GitHub token it holds (ADR 0179, decision
        /// 18); none for the machine's, and in older logs.
        #[ts(optional)]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        token_of: Option<PersonId>,
    },
    #[serde(rename = "turn.ended")]
    TurnEnded {
        turn: TurnId,
        state: TurnState,
        #[ts(optional)]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        reason: Option<String>,
        #[ts(optional)]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        failure: Option<Failure>,
        /// What its Agent tells its Person, with `notify` (ADR 0057).
        #[ts(optional)]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        note: Option<String>,
        /// How many lines its tool calls and its sub-agents' edits so far
        /// changed, when they changed any (ADR 0098, decision 8). Older
        /// logs leave it out.
        #[ts(optional)]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        changed_lines: Option<ChangedLines>,
        /// It went into a wait, as [`LatestTurn::into_wait`] says: while
        /// its Task waits on a fact, its end calls no one (ADR 0168).
        #[ts(as = "Option<bool>", optional)]
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        into_wait: bool,
        /// As [`TurnView::silent`] says.
        #[ts(as = "Option<bool>", optional)]
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        silent: bool,
    },
    /// A message waits for a turn of its own: a failed turn's, tried
    /// again, or one that could not join the turn it was sent into; or a
    /// turn a restart cut waits again, to go on (ADR 0018, decision 4).
    #[serde(rename = "turn.queued")]
    TurnQueued {
        turn: TurnId,
        message: ItemId,
        /// As [`TurnView::by_person`] says.
        #[ts(as = "Option<bool>", optional)]
        #[serde(default)]
        by_person: bool,
        /// As [`TurnView::requeued`] says.
        #[ts(as = "Option<bool>", optional)]
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        requeued: bool,
    },
    /// The Thread's queue waits for a Person, or goes on.
    #[serde(rename = "thread.held")]
    ThreadHeld { thread: ThreadId, held: bool },
    /// What a Person may do in the Thread changed (ADR 0170, decision 2):
    /// what a message sent now does, and what may be done with each of
    /// the `turns` named, which are those it changed for. Of a turn's
    /// `can`, its fork and rewind are as they were then and are not said
    /// again as they change: a window works those two out.
    #[serde(rename = "thread.can")]
    ThreadCan {
        thread: ThreadId,
        now: Now,
        turns: Vec<TurnCan>,
        /// Every turn that is [`TurnView::forgotten`], where there are
        /// more or fewer than when it was last said.
        #[ts(as = "Option<Vec<TurnId>>", optional)]
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        forgotten: Vec<TurnId>,
    },
    /// The Thread is put away until `until`, or, without it, until the
    /// turn that runs ends (ADR 0074). Its author put it off.
    // Its name before ADR 0098, as old logs and older engines say it.
    #[serde(rename = "thread.later", alias = "thread.snoozed")]
    ThreadLater {
        thread: ThreadId,
        #[ts(optional, type = "number")]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        until: Option<i64>,
        /// Someday: no time, and it never wakes by itself.
        #[ts(as = "Option<bool>", optional)]
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        someday: bool,
        /// The failed turn that goes again as `until` comes.
        #[ts(optional)]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        resume: Option<TurnId>,
        /// Whose mark it is (#3425); none in a fact from before.
        #[ts(optional)]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        person: Option<PersonId>,
    },
    /// A put-off Thread woke, before its time or as it came.
    #[serde(rename = "thread.woke")]
    ThreadWoke {
        thread: ThreadId,
        by: Wake,
        /// When it woke: for its time, the time that came, though the
        /// fact may be written late, as the engine starts. Older facts
        /// have none, and woke at their own moment.
        #[ts(optional, type = "number")]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        at: Option<i64>,
        /// Whose mark it is (#3425); none in a fact from before.
        #[ts(optional)]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        person: Option<PersonId>,
    },
    /// The Person saw the Thread wake by itself, or dismissed that it
    /// did: its Later's `woke_seen` is `seen` now. Like each of the
    /// Person's marks below, it moves the Thread nowhere in a list.
    #[serde(rename = "thread.woke_seen")]
    ThreadWokeSeen {
        thread: ThreadId,
        seen: WokeSeen,
        /// Whose mark it is (#3425); none in a fact from before.
        #[ts(optional)]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        person: Option<PersonId>,
    },
    /// The Person saw `turn`, which ended, settled (ADR 0096): it is the
    /// Thread's `seen` now. Like each of the Person's marks below, it
    /// moves the Thread nowhere in a list.
    #[serde(rename = "thread.seen")]
    ThreadSeen {
        thread: ThreadId,
        turn: TurnId,
        /// Whose mark it is (#3425); none in a fact from before.
        #[ts(optional)]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        person: Option<PersonId>,
    },
    /// The Person marked the Thread unread: it has no `seen`, so its
    /// latest turn calls them again.
    #[serde(rename = "thread.unseen")]
    ThreadUnseen {
        thread: ThreadId,
        /// Whose mark it is (#3425); none in a fact from before.
        #[ts(optional)]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        person: Option<PersonId>,
    },
    /// The Person archived the Thread (ADR 0096): it is put away for
    /// everyone in it, or for `person` alone (#3425), until something new
    /// happens in it, and loses the pins it puts away (#3205). Its
    /// `archived.at` is the event's own `at`. Closed for everyone, its
    /// `by` is the Person who closed it, and nothing new opens it
    /// (#3425).
    #[serde(rename = "thread.archived")]
    ThreadArchived {
        thread: ThreadId,
        #[ts(optional)]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        person: Option<PersonId>,
        #[ts(optional)]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        by: Option<PersonId>,
    },
    /// The Thread left Archive, everyone's or `person`'s: its Person
    /// brought it back, a Later took it out (ADR 0074, decision 4), or
    /// something happened in it.
    #[serde(rename = "thread.unarchived")]
    ThreadUnarchived {
        thread: ThreadId,
        #[ts(optional)]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        person: Option<PersonId>,
    },
    /// The Person pinned the Thread, or took its pin off (#3205,
    /// `marks::pin`). A pin's moment is the event's own `at`.
    #[serde(rename = "thread.pinned")]
    ThreadPinned {
        thread: ThreadId,
        pinned: bool,
        /// Whose mark it is (#3425); none in a fact from before.
        #[ts(optional)]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        person: Option<PersonId>,
    },
    /// A window moved the marks it kept of the Project's Threads to their
    /// host, once (`agents.import_marks`, ADR 0096, decision 9), or
    /// `agents.toml` chose anew whom a Task calls. It names no Thread: a
    /// list reads itself again.
    #[serde(rename = "marks.moved")]
    MarksMoved {},
    /// The Thread went back to before `turn`'s message, to edit it (ADR
    /// 0027): that turn and every turn after it leave it, with their
    /// items. The Project's log keeps what they said.
    #[serde(rename = "thread.rewound")]
    ThreadRewound { thread: ThreadId, turn: TurnId },
    /// The Person deleted the Thread, from Archive (ADR 0098, decision
    /// 14): its turns, items and marks left the Project's tables, and
    /// every list drops it. The Project's log keeps what it said, as after
    /// a rewind, since the log is never rewritten (ADR 0002, decision 6).
    #[serde(rename = "thread.deleted")]
    ThreadDeleted { thread: ThreadId },
    /// The Person made the Thread an Arc, or an ordinary Task again (ADR
    /// 0185): `kind` is its kind now.
    #[serde(rename = "thread.kind")]
    ThreadKind { thread: ThreadId, kind: TaskKind },
    /// A Task was handed on: the Arc `lead` leads it from now (ADR 0227,
    /// decision 8).
    #[serde(rename = "thread.led")]
    ThreadLed { thread: ThreadId, lead: ThreadId },
    /// The Person renamed the Thread (ADR 0077): `title` is its title now,
    /// `was` the one before.
    #[serde(rename = "thread.renamed")]
    ThreadRenamed {
        thread: ThreadId,
        title: String,
        was: String,
    },
    /// Where the Thread stands for its Person changed (ADR 0169, decision
    /// 2): `stands` is where it stands now, said after the change that
    /// moved it. One none was ever said of is open.
    #[serde(rename = "thread.stands")]
    ThreadStands {
        thread: ThreadId,
        stands: Stands,
        /// Whose marks it was worked out with (#3425): a window of
        /// another Person's reads its own row again. None in a fact from
        /// before.
        #[ts(optional)]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        person: Option<PersonId>,
        /// What one who holds `Manage` may do with it now (P1-11), as its
        /// row's `can` says it to them: the list follows it so, and reads
        /// nothing again. None in a fact from before.
        #[ts(optional)]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        can: Option<TaskCan>,
    },
    /// The Thread's Agent keeps its Plan (ADR 0163): `steps` is the whole
    /// of it now, none once it cleared it.
    #[serde(rename = "thread.planned")]
    ThreadPlanned {
        thread: ThreadId,
        steps: Vec<TaskStep>,
    },
    /// The Thread's row in its Project's list changed (P4-5): `row` is the
    /// whole of what is the Task's, as `agents.tasks` lists it, said after
    /// the change that moved it. Every follower of the Project hears it,
    /// so it carries nothing that is one reader's own
    /// ([`ListedThread::shared`]): a reader's marks, and where the Task
    /// stands for them, are read by `agents.tasks {task}`.
    #[serde(rename = "thread.listed")]
    ThreadListed {
        row: Box<ListedThread>,
        /// Where the Task itself moved, as a turn began or ended or it
        /// asks: the Person `thread.stands` is said for in the same write.
        /// A list of any other reads its row again, as where the Task
        /// stands for them may have moved too. Never for a Person's own
        /// mark; none where only its looks changed, as its title.
        #[ts(optional)]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        moved_for: Option<PersonId>,
    },
    /// The Thread's session opened and was told of Banda (ADR 0165,
    /// decision 6).
    #[serde(rename = "thread.told")]
    ThreadTold { thread: ThreadId, told: SessionTold },
    /// The Person moved the Thread to another account of its Harness (ADR
    /// 0078): `harness` is the entry it runs on from its next turn, `was`
    /// the one before.
    #[serde(rename = "thread.switched")]
    ThreadSwitched {
        thread: ThreadId,
        harness: String,
        was: String,
    },
    /// The Person moved the Thread to another Project of this machine,
    /// `to` (ADR 0098, decision 14): it is not here any more. This
    /// Project's log keeps what it said here.
    #[serde(rename = "thread.left")]
    ThreadLeft {
        thread: ThreadId,
        to: ProjectId,
        /// The machine `to` is on, by its name, when it is another (ADR
        /// 0116).
        #[ts(optional)]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        machine: Option<String>,
    },
    /// The Thread came here, whole, from another Project of this machine,
    /// `from`: its turns, items and marks as they were there. A list reads
    /// itself again, as only the engine knows all of it.
    #[serde(rename = "thread.arrived")]
    ThreadArrived {
        thread: ThreadId,
        from: ProjectId,
        /// The machine `from` is on, by its name, when it is another (ADR
        /// 0116).
        #[ts(optional)]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        machine: Option<String>,
    },
    /// The Thread's settings changed, by a Person or by the Harness; or
    /// by Banda, which started it Supervised, as `supervised` says why.
    #[serde(rename = "thread.configured")]
    ThreadConfigured {
        thread: ThreadId,
        settings: Settings,
        #[ts(optional)]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        supervised: Option<WhySupervised>,
    },
    /// The Harness offers this in the Thread now.
    #[serde(rename = "thread.offered")]
    ThreadOffered { thread: ThreadId, offer: Offer },
    /// What a new Thread on Harness entry `harness` is offered changed, as
    /// its CLI was updated: its `agents.defaults` are read again.
    #[serde(rename = "harness.offered")]
    HarnessOffered { harness: String },
    /// More of the Agent's reply. The first piece of an item starts it.
    #[serde(rename = "reply.grew")]
    ReplyGrew {
        item: ItemId,
        turn: TurnId,
        text: String,
        /// The sub-agent whose lane it is of, when it is not the Agent's
        /// own; so for each fact below that names `sub`.
        #[ts(optional)]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        sub: Option<SubagentId>,
        /// The Question its entry points at, which it starts with (#3493):
        /// such an entry is written whole once, and never grows.
        #[ts(optional)]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        points: Option<Box<Pointer>>,
    },
    #[serde(rename = "thought.grew")]
    ThoughtGrew {
        item: ItemId,
        turn: TurnId,
        text: String,
        #[ts(optional)]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        sub: Option<SubagentId>,
    },
    #[serde(rename = "tool.started")]
    ToolStarted {
        item: ItemId,
        turn: TurnId,
        title: String,
        #[ts(optional)]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        about: Option<String>,
        tool: ToolKind,
        status: ToolStatus,
        #[serde(default)]
        content: Vec<ToolContent>,
        #[ts(optional)]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        sub: Option<SubagentId>,
    },
    /// Each field given replaces the tool call's.
    #[serde(rename = "tool.changed")]
    ToolChanged {
        item: ItemId,
        #[ts(optional)]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        title: Option<String>,
        #[ts(optional)]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        about: Option<String>,
        #[ts(optional)]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        status: Option<ToolStatus>,
        #[ts(optional)]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        content: Option<Vec<ToolContent>>,
        /// The command ended so.
        #[ts(optional)]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        exit: Option<Exit>,
    },
    /// The command printed more: `text` follows what it printed before.
    #[serde(rename = "tool.output")]
    ToolOutput {
        item: ItemId,
        text: String,
        /// Banda keeps no more of its output.
        #[serde(default)]
        cut: bool,
    },
    /// The Agent made a plan for its turn.
    #[serde(rename = "plan.made")]
    PlanMade {
        item: ItemId,
        turn: TurnId,
        steps: Vec<PlanStep>,
        #[ts(optional)]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        sub: Option<SubagentId>,
    },
    /// The plan's steps now, all of them.
    #[serde(rename = "plan.changed")]
    PlanChanged { item: ItemId, steps: Vec<PlanStep> },
    /// How full the Agent's context in the Thread is now.
    #[serde(rename = "thread.used")]
    ThreadUsed { thread: ThreadId, usage: Usage },
    /// A Question, the Agent's own or a sub-agent's, `sub`, which `asker`
    /// names as it asks. A sub-agent's is the Thread's entry all the same,
    /// in its launch turn (ADR 0103, decisions 8 and 28). An App's names
    /// the App, `app`, and may say a quiet line, `note`.
    #[serde(rename = "question.asked")]
    QuestionAsked {
        item: ItemId,
        turn: TurnId,
        title: String,
        choices: Vec<Choice>,
        #[ts(optional)]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        form: Option<Vec<Field>>,
        #[ts(optional)]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        plan: Option<String>,
        #[ts(optional)]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        sub: Option<SubagentId>,
        #[ts(optional)]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        asker: Option<String>,
        /// A held message's line, as `Asking::held` says it.
        #[ts(optional)]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        held: Option<String>,
        #[ts(optional)]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        crew: Option<CrewId>,
        #[ts(optional)]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        start: Option<CrewStart>,
        #[ts(optional)]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        app: Option<String>,
        #[ts(optional)]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        note: Option<String>,
        #[ts(optional)]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        moves_to: Option<String>,
        #[ts(optional)]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        about: Option<String>,
        #[ts(optional)]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        on: Option<String>,
    },
    #[serde(rename = "question.answered")]
    QuestionAnswered {
        item: ItemId,
        choice: String,
        #[ts(optional)]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        values: Option<Values>,
    },
    /// An older log's, as the two below: nothing writes them (`Posted`).
    #[serde(rename = "question.posting")]
    QuestionPosting {
        item: ItemId,
        page: String,
        words: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        attempt: Option<String>,
    },
    #[serde(rename = "question.posted")]
    QuestionPosted { item: ItemId, posted: Posted },
    #[serde(rename = "question.private")]
    QuestionPrivate { item: ItemId, private: bool },
    /// The Question `entry` points at, a pointer of this Thread at a Task
    /// of another machine, was answered or closed there: a window reads it
    /// again (#4096). Ids alone cross.
    #[serde(rename = "pointed.moved")]
    PointedMoved { entry: ItemId },
    /// It can no longer be answered, closed by the event's author, who
    /// said `why`, if they did (#4001).
    #[serde(rename = "question.closed")]
    QuestionClosed {
        item: ItemId,
        #[ts(optional)]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        why: Option<String>,
    },
    /// The event's author reacted with `emoji` to the message `item`, or
    /// took it back (#2742, rows 68 and 81). It opens no turn and wakes
    /// nothing.
    #[serde(rename = "item.reacted")]
    ItemReacted {
        item: ItemId,
        emoji: String,
        on: bool,
    },
    /// The Thread moved to another account or Harness, and its divider
    /// went in before `turn`'s first reply (ADR 0078).
    #[serde(rename = "thread.moved")]
    ThreadMoved {
        item: ItemId,
        turn: TurnId,
        from: String,
        to: String,
        how: Moved,
        #[serde(default)]
        changed: Changed,
    },
    /// A line from Banda, in a turn; or between turns, as a notice another
    /// part of Banda posts for the Agent (`agents.notice`).
    #[serde(rename = "notice.posted")]
    NoticePosted {
        item: ItemId,
        #[ts(optional)]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        turn: Option<TurnId>,
        text: String,
        #[ts(optional)]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        sub: Option<SubagentId>,
        /// Its `Body::Notice`'s `agent`, so a view the facts fold is the
        /// engine's (#4129); no window draws it.
        #[ts(optional)]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        agent: Option<String>,
        /// Its `Body::Notice`'s `task` (#4613).
        #[ts(optional)]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        task: Option<ThreadId>,
    },
    /// A sub-agent started, a lane of the Thread, and `item` is where it
    /// shows: its anchor, an entry of the Thread's, or of its parent's lane
    /// for a nested one (ADR 0103, decision 8). Its entries are each a
    /// fact of its own, naming it by `sub`.
    #[serde(rename = "subagent.started")]
    SubagentStarted { item: ItemId, subagent: Subagent },
    /// What changed of a sub-agent, and only that: each field given
    /// replaces its own. A state at work, running or asks, takes its
    /// `ended` and `why` away.
    #[serde(rename = "subagent.changed")]
    SubagentChanged {
        subagent: SubagentId,
        #[ts(optional)]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        state: Option<SubagentState>,
        /// Empty when the Harness cleared it.
        #[ts(optional)]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        title: Option<String>,
        /// `null` when the Harness cleared it.
        #[ts(optional = nullable, as = "Option<String>")]
        #[serde(
            default,
            deserialize_with = "banda_kernel::present",
            skip_serializing_if = "Option::is_none"
        )]
        role: Option<Option<String>>,
        #[ts(optional)]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        model: Option<String>,
        /// `false` when the Harness cleared what it lets a client do.
        #[ts(optional)]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        can_stop: Option<bool>,
        #[ts(optional)]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        why: Option<String>,
        #[ts(optional)]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        prompt: Option<String>,
        #[ts(optional)]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        report: Option<String>,
        #[ts(optional)]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        crew: Option<CrewId>,
        #[ts(optional)]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        phase: Option<u16>,
        #[ts(optional)]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        background: Option<bool>,
    },
    /// A sub-agent ended, as `state` says, and can no longer be stopped.
    /// `why` is this end's, none for one that needs none; a `report` given
    /// replaces its own. `turn` is the turn it started in, as a turn's end
    /// names its own, so git takes that turn's changes again (ADR 0103,
    /// decision 8).
    #[serde(rename = "subagent.ended")]
    SubagentEnded {
        subagent: SubagentId,
        turn: TurnId,
        state: SubagentState,
        #[ts(optional)]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        why: Option<String>,
        #[ts(optional)]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        report: Option<String>,
        /// When it ended, in milliseconds since the epoch.
        #[ts(type = "number")]
        ended: i64,
    },
    /// A sub-agent's parent sent it a message after its brief (ADR 0103,
    /// decision 25): `item` shows it where its parent sent it, or, with
    /// `sub` naming it, in the sub-agent's own lane. Given again for the
    /// same `item`, its `text` is all of it so far.
    #[serde(rename = "subagent.messaged")]
    SubagentMessaged {
        item: ItemId,
        turn: TurnId,
        subagent: SubagentId,
        #[ts(optional)]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        text: Option<String>,
        #[ts(optional)]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        sub: Option<SubagentId>,
    },
    /// The Agent asked or told another Task, shown by `item` in its turn;
    /// again for that `item`, as it stands now (ADR 0166, decision 11).
    #[serde(rename = "message.sent")]
    MessageSent {
        item: ItemId,
        turn: TurnId,
        #[serde(flatten)]
        sent: SentBody,
    },
    /// A Crew started, and `item` is where it shows, in its turn (ADR
    /// 0103, decision 18).
    #[serde(rename = "crew.started")]
    CrewStarted { item: ItemId, crew: Crew },
    /// What changed of a Crew at work, and only that: written only when an
    /// agent's state, a phase, a count or the log line changes, never for
    /// each frame. `agents` are the agents new or changed, each whole;
    /// `phases` all of them, when they changed. `went_on` names the turn
    /// Claude went on with by itself after it ended, as Claude's usage
    /// names the Crew's run then.
    #[serde(rename = "crew.progressed")]
    CrewProgressed {
        crew: CrewId,
        #[ts(optional)]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        phases: Option<Vec<Phase>>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        #[ts(optional, as = "Option<Vec<CrewAgent>>")]
        agents: Vec<CrewAgent>,
        #[ts(optional)]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        log: Option<String>,
        #[ts(optional, type = "number")]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        tokens: Option<u64>,
        #[ts(optional)]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        went_on: Option<TurnId>,
    },
    /// A Crew ended, as `state` says, in `turn`, the turn it started in.
    /// Its open calls ended and its Questions closed with it.
    #[serde(rename = "crew.ended")]
    CrewEnded {
        crew: CrewId,
        turn: TurnId,
        state: CrewState,
        #[ts(optional)]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        why: Option<String>,
        #[ts(optional)]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        result: Option<String>,
        /// The last line its script logged, when its end says one no
        /// frame said while it worked.
        #[ts(optional)]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        log: Option<String>,
        #[ts(optional, type = "number")]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        tokens: Option<u64>,
        #[ts(type = "number")]
        ended: i64,
    },
    /// The Agent showed its Person a Visual (ADR 0037).
    #[serde(rename = "visual.shown")]
    VisualShown {
        item: ItemId,
        turn: TurnId,
        visual: VisualId,
        title: String,
        height: u32,
        #[serde(default)]
        heights: Vec<Fit>,
    },
    /// The Agent drafted an issue about a Problem of Banda's (ADR 0039).
    #[serde(rename = "issue.drafted")]
    IssueDrafted {
        item: ItemId,
        turn: TurnId,
        fingerprint: String,
        title: String,
        body: String,
        #[ts(optional)]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        comment_on: Option<u32>,
    },
    /// The Person sent it, as they last wrote it, or did not: its title
    /// and body where they changed them.
    #[serde(rename = "issue.answered")]
    IssueAnswered {
        item: ItemId,
        state: IssueState,
        #[ts(optional)]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        title: Option<String>,
        #[ts(optional)]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        body: Option<String>,
        #[ts(optional)]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        url: Option<String>,
    },
    /// The Task waits on `subject` of the App `source`'s facts, as a
    /// pull request by its address: its Agent is told the news of it
    /// (ADR 0159, decision 2).
    #[serde(rename = "wait.set")]
    WaitSet {
        source: String,
        subject: String,
        /// What the wait is called where the Task shows it, as "#595",
        /// when its App said (ADR 0168, decision 5).
        #[ts(optional)]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        label: Option<String>,
    },
    /// It waits on it no longer.
    #[serde(rename = "wait.ended")]
    WaitEnded { source: String, subject: String },
}
}

#[cfg(test)]
mod tests {
    use super::super::Body;
    use super::*;

    #[test]
    fn a_thread_an_old_log_started_has_no_parent() {
        let old = serde_json::json!({
            "kind": "thread.started",
            "payload": { "thread": "0196a4f2-6a3c-7000-8000-000000000001", "title": "Hi" },
        });
        let Fact::ThreadStarted { parent, .. } = serde_json::from_value(old).unwrap() else {
            panic!("a start")
        };
        assert_eq!(parent, None);
    }

    /// Writes `VERSION` beside the generated types, as ts-rs writes them,
    /// so a window reads the facts' version from the Rust.
    #[test]
    fn export_the_fact_version() {
        let Ok(dir) = std::env::var("TS_RS_EXPORT_DIR") else {
            return;
        };
        let file = std::path::Path::new(&dir).join("agents/VERSION.ts");
        let text = format!(
            "// Written by apps/agents/engine/src/model/fact.rs. Do not edit this file manually.\n\n\
             /** The newest version of the agents module's facts. */\n\
             export const VERSION = {}\n",
            Fact::VERSION
        );
        if std::fs::read_to_string(&file).ok().as_deref() != Some(text.as_str()) {
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(&file, text).unwrap();
        }
    }

    #[test]
    fn a_change_names_a_cleared_role_and_leaves_out_what_did_not_change() {
        let subagent = SubagentId::new();
        let change = |role| Fact::SubagentChanged {
            subagent,
            state: None,
            title: None,
            role,
            model: None,
            can_stop: None,
            why: None,
            prompt: None,
            report: None,
            crew: None,
            phase: None,
            background: None,
        };
        let id = subagent.to_string();
        for (role, said) in [
            (None, serde_json::json!({ "subagent": id })),
            (
                Some(None),
                serde_json::json!({ "subagent": id, "role": null }),
            ),
            (
                Some(Some("Explore".to_owned())),
                serde_json::json!({ "subagent": id, "role": "Explore" }),
            ),
        ] {
            let fact = change(role);
            let written = serde_json::to_value(&fact).unwrap();
            assert_eq!(written["payload"], said);
            assert_eq!(serde_json::from_value::<Fact>(written).unwrap(), fact);
        }
    }

    #[test]
    fn what_a_thread_wrote_before_sub_agents_reads_and_writes_as_it_did() {
        let question = r#"{"kind":"question","title":"Run it?","choices":[],"state":"open"}"#;
        let body: Body = serde_json::from_str(question).unwrap();
        assert!(matches!(body, Body::Question { sub: None, .. }));
        assert_eq!(serde_json::to_string(&body).unwrap(), question);
        let grew = r#"{"kind":"reply.grew","payload":{"item":"0195f0a8-0000-7000-8000-000000000000","turn":"0195f0a8-0000-7000-8000-000000000001","text":"Hi"}}"#;
        let fact: Fact = serde_json::from_str(grew).unwrap();
        assert_eq!(serde_json::to_string(&fact).unwrap(), grew);
    }
}
