//! The agents module: a Person works with Agents in Threads. A Thread is
//! one session with a Harness in a Project, and the Agent at work in it is
//! its own, with no name or settings (ADR 0006).
//!
//! - The **Harness list** is a text file of the machine, the module
//!   `harnesses`'s (`banda-harnesses`), and `agents.toml` says how
//!   messages are sent ([`sending`]): the module's [`SETTINGS`]. A
//!   Project's hosts of a Harness are let go as the machine says its
//!   account changed.
//! - **Threads, turns and Questions** are this module's tables and facts
//!   ([`model`]). A message queues a turn, or goes into the turn that runs
//!   (steering); the outbox runs a Thread's turns one at a time, and
//!   Threads run side by side. A waiting message can be changed, taken
//!   back or sent now, and a stop holds the queue until a Person lets it
//!   go (ADR 0003, decision 8); progress renews recovery after a restart (ADR
//!   0018, decision 4).
//! - **Harnesses** are reached through ACP, one process per Project and
//!   Harness entry (`hosts.rs`). ACP's words stop in `acp.rs` and `acp/`.
//! - **An Agent reaches Banda** through `banda mcp`, which every session
//!   gets with the Agent's pass ([`Pipe`]). Its tools are the methods
//!   marked `tool` below (ADR 0019). The `banda` it runs in its shell acts
//!   under a pass too (`live.rs`).
//!
//! Its methods, each with its right, params and answer, are the
//! `methods!` table below (ADR 0014).

mod acp;
mod agent_pane;
mod arcs;
mod aside;
mod asks;
mod between;
mod cards;
mod changes;
pub mod chosen_modes;
mod clearing;
pub mod counts;
mod crews;
mod decisions;
mod deleting;
mod divider;
mod doing;
pub use doing::HeardDoings;
mod drive;
mod effects;
mod elsewhere;
mod entries;
mod full_access;
mod handing;
mod handoff;
mod held;
mod images;
mod issues;
use banda_bytes::kept;
mod lanes;
mod laters;
pub mod laying;
mod leaving;
mod listing;
mod live;
mod marks;
mod memory;
pub mod model;
pub mod moving;
mod notes;
mod notices;
pub mod offers;
mod old_agents;
mod own_asks;
mod pages;
mod plans;
mod points;
mod questions;
mod queue;
mod queued;
mod reactions;
mod retirements;
mod rewinding;
pub mod rings;
mod rules;
mod search;
pub mod sending;
mod sent;
mod skills;
mod standing;
pub mod starters;
mod store;
mod switch_asks;
mod switching;
mod talk;
mod task_copies;
mod time_comes;
mod times;
mod titles;
mod to_machine;
mod to_project;
mod touching;
mod transcript;
mod upload;
mod visual_page;
mod visuals;
mod waits;
use waits::{WaitAsk, Waiting};
mod wakes;
mod writer;

use banda_bytes::{Bytes, Issued};
use banda_harnesses::Harnesses;
use banda_kernel::{
    AgentId, Call, Error, Holes, ModuleProject, Nothing, Participant, Pass, Program, Refusal,
    Working, pass_env,
};
use base64::engine::general_purpose::STANDARD as BASE64;
use changes::{ChangesAsk, TurnChanges};
use doing::ThreadsDoing;
use drive::module::{decoded, emit, emit_at, emit_in_project, plain, write_fact};
pub use drive::params::{
    Appearance, Defaults, Fitting, Forked, ImageData, LayOut, Logged, Previewed, Sent, VisualLink,
    VisualPage,
};
use drive::params::{
    Attach, Configure, DeleteThread, Edit, GoOn, LinkVisual, OneCrew, OneHarness, OneImage,
    OneSubagent, OneThread, OneTurn, OneVisual, PreviewVisual, Rename, ShowVisual, Since, Switch,
    WriteAsk, Written,
};
use entries::{EntriesAsk, TaskEntries};
use issues::{AnswerIssue, DraftIssue};
use laters::{LaterAsk, SeeWokeAsk, WakeAsk};
use live::Live;
use marks::{ArchiveAsk, ImportMarks, Imported, PinAsk, ReadAsk};
use model::{
    AccountUse, CrewView, Fact, Image, Listing, Opener, PostAgain, SubagentView, ThreadId,
    ThreadList, ThreadView,
};
use moving::{MoveTo, Moving};
use notes::Notify;
use offers::own::OwnCommands;
use plans::PlanAsk;
use search::{Found, SearchAsk};
use sending::{Message, Send};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use to_machine::{
    Keeps, Leave, MovedOn, OneMove, Packed, Piece, PieceAsk, TakePiece, Unpack, Unpacked,
};
use to_project::MoveThread;
use touching::Touching;
use upload::Upload;

/// How long a turn at work says nothing before it shows stuck.
const STUCK: Duration = Duration::from_millis(doing::STUCK.unsigned_abs());

/// The module's settings file in `~/.config/banda` (ADR 0016): how
/// messages are sent and what a new Thread starts with, which the look
/// resolves for the window. How a new Thread starts, the menu of each
/// Harness's models and whether Agents sign what they publish are the
/// machine's, as it runs there; what Enter does
/// and the Person's words to their Agents the Person means everywhere;
/// the rest, as how soon a Thread counts as
/// seen, is the device's (ADR 0101, decision 3).
pub const SETTINGS: [banda_look::SettingsFile; 1] = [FILE];

pub use agent_pane::AGENT_PANES;
pub use elsewhere::FROM_PROJECTS;

const FILE: banda_look::SettingsFile = banda_look::SettingsFile::of::<sending::AgentsSettings>()
    .class(
        banda_look::Class::Device,
        &[
            ("start", banda_look::Class::Machine),
            // Its Harnesses' models are the machine's (ADR 0114).
            ("models", banda_look::Class::Machine),
            // A session reads whether it signs where its Harness runs.
            ("signature", banda_look::Class::Machine),
            ("co-author", banda_look::Class::Machine),
            // What wakes an Arc is read where the Arc runs (ADR 0185, 0207).
            ("arc", banda_look::Class::Machine),
            ("enter", banda_look::Class::Shared),
            // The Person's words reach every Agent, wherever it runs.
            ("instructions", banda_look::Class::Shared),
            // Where a Task stands is the same on each of their devices.
            ("waits-in-inbox", banda_look::Class::Shared),
            // Whom a Task calls too, on every machine (#3425).
            ("rings", banda_look::Class::Shared),
            // How the Person arranged a Task's details (#3835).
            ("details", banda_look::Class::Shared),
        ],
    )
    .only_the_person(chosen_modes::only_the_person);

pub struct Agents {
    pub(crate) harnesses: Harnesses,
    /// The folder of its settings files, `~/.config/banda`; none in a
    /// test that gives none.
    pub(crate) config: Option<PathBuf>,
    /// The file that keeps the modes the Person chose for each Harness's
    /// new Threads in Settings ([`chosen_modes`]); none in a test that
    /// gives none, where none was chosen.
    pub(crate) modes: Option<PathBuf>,
    pub(crate) live: Arc<Live>,
    /// What each Harness entry offers on this machine ([`offers`]).
    pub(crate) offers: Arc<offers::Offers>,
    pub(crate) idle: Duration,
    pub(crate) quiet: Duration,
    pub(crate) stuck: Duration,
    pub(crate) grace: Duration,
    pub(crate) pipe: Option<Pipe>,
    /// The count each running turn holds one of: the engine's, which keeps
    /// its machine awake while it is above nothing (ADR 0097).
    pub(crate) working: Working,
    /// The engine's tokens for the routes beside its API, which a Visual's
    /// page is served by (ADR 0106, decision 6); its own, served nowhere,
    /// in a test that gives none.
    pub(crate) bytes: Bytes,
    /// It names a new Thread after its first turn (ADR 0118); not in a
    /// test that does not ask, whose titles stay its first messages.
    pub(crate) names: bool,
    /// Who lays a Visual's page out: the machine's browser, if given.
    pub(crate) lays: laying::LaysOut,
    /// The moves asked and not ended (ADR 0125).
    pub(crate) moves: Arc<moving::Moves>,
    /// The Projects whose Copies were looked over as they first opened
    /// ([`task_copies::sweep`]).
    pub(crate) swept: Arc<std::sync::Mutex<std::collections::HashSet<banda_kernel::ProjectId>>>,
    /// The Arcs a fact of this engine's Projects wakes (`wakes.rs`).
    pub(crate) arcs: Arc<wakes::Known>,
    /// The roads a move's job takes, which the engine gives.
    pub(crate) carries: moving::Carries,
}

/// What `banda mcp` says after the brief to a session that took no
/// system prompt: where its Task is, and its Person's words (ADR 0165).
pub const TOLD_VARIABLE: &str = "BANDA_TOLD";

/// A Task whose Harness is gone, as the Person reads it: what to do next.
pub(crate) const GONE: &str =
    "This Task's Agent is gone: move the Task to another Agent, or add it again in Settings.";

/// How an Agent reaches Banda from its session: the engine's own program
/// runs as `banda mcp` and talks to the engine's API (ADR 0019, decision
/// 1). Without it, a session gets no Banda.
#[derive(Clone, Debug)]
pub struct Pipe {
    /// The `banda` program.
    pub program: PathBuf,
    /// Where the engine's API listens: `ws://127.0.0.1:<port>/ws`.
    pub engine: String,
    /// Banda's facts, which a session that reaches Banda is told before
    /// where its Task is (ADR 0165): the skill's brief.
    pub facts: &'static str,
    /// What this machine is called now, which a session is told too; none
    /// where the engine names it nothing.
    pub named: Option<tokio::sync::watch::Receiver<banda_kernel::Named>>,
}

/// What a Thread's session gets of Banda (ADR 0019, ADR 0165): `banda
/// mcp`, the pass it holds, and what Banda tells the session's Agent.
pub struct Reach {
    pub program: Program,
    pub pass: Pass,
    pub told: Told,
}

/// What a session was told, as its Task's details name it (ADR 0165,
/// decision 6), and the whole of it: Banda's facts, then what [`Told`]
/// holds, whichever road it went.
pub type Read = (model::SessionTold, String);

/// What Banda tells a session's Agent, and by which road (ADR 0165,
/// decision 2).
pub enum Told {
    /// Its system prompt, where its Harness takes one: Banda's facts, where
    /// the Task is and the Person's words. Its `banda mcp` then says only
    /// what Banda is (`--prompted`).
    Prompt(String),
    /// Where the Task is and the Person's words, which its `banda mcp`
    /// says after the brief, in [`TOLD_VARIABLE`]: never in the Agent's
    /// shell.
    Mcp(String),
}

impl Pipe {
    /// `banda mcp` as `agent`'s session of `thread` in `project` starts it,
    /// with a new pass that names the Thread and the entry `harness`, which
    /// runs it, which the session holds; `None`, said in the log, if there
    /// is no pass. The Harness's process starts it, behind that process's
    /// fence, so it has no holes in it of its own (ADR 0083, decision 1).
    fn program(
        &self,
        project: &ModuleProject,
        agent: AgentId,
        thread: ThreadId,
        harness: &str,
    ) -> Option<(Program, Pass)> {
        let (env, pass) = self.variables(project, agent, Some(thread), harness)?;
        let banda = self.program.display().to_string();
        let mut program = Program::harness(banda, vec!["mcp".to_owned()], Holes::default());
        program.env = env;
        Some((program, pass))
    }

    /// What this machine is called now, if the engine names it.
    pub(crate) fn machine(&self) -> Option<String> {
        (self.named.as_ref()).map(|named| named.borrow().name.clone())
    }

    /// The variables that hand `banda` a new pass of `agent`'s, which the
    /// kernel walls in `project` and which names `thread`, the Thread whose
    /// session it is for, when there is one (ADR 0083, decision 2), and the
    /// entry `harness`, whose process or session holds it: a gateway
    /// account's key goes only to its own (ADR 0078, decision 1). And
    /// where the engine listens, and the pass, which the session it goes to
    /// holds; `None`, said in the log, if there is no pass.
    fn variables(
        &self,
        project: &ModuleProject,
        agent: AgentId,
        thread: Option<ThreadId>,
        harness: &str,
    ) -> Option<(BTreeMap<String, String>, Pass)> {
        let pass = project
            .pass(agent, thread.map(Into::into), Some(harness))
            .inspect_err(|error| tracing::warn!(%error, "an Agent goes without Banda"))
            .ok()?;
        let variables = pass_env(pass.secret().to_owned(), self.engine.clone());
        let variables = variables
            .map(|(name, value)| (name.to_owned(), value))
            .into();
        Some((variables, pass))
    }
}

banda_kernel::methods! {
    Agents(Call) as "AgentsMethods" in "agents/" facts Fact {
        /// The Tasks of this Project, the latest first, and how each stands.
        /// With `scope: person`, your Person's other Projects' too, on any
        /// machine, as short cards. In a Project your Person has not
        /// trusted you get no cards: ask them for a Task's ID.
        call tasks(Listing) -> ThreadList, Read, tool "tasks", was "threads";
        /// This Project's Tasks as short cards, the latest 50 not archived and
        /// every pinned one, or all that wait: what another of its Person's
        /// Projects finds (ADR 0166 d4).
        call cards(cards::CardsOf) -> cards::Cards, Read;
        /// What this Project does with a message from an Agent of a
        /// Project its Person has not trusted (ADR 0166, decision 3):
        /// `accept` it into the Task's queue, `hold` it for the Person's
        /// yes, as when nothing is set, or `refuse` it; and the Projects
        /// it says something of, trusted or not, as "always from this
        /// Project" does.
        call inbound(Nothing) -> elsewhere::Inbounds, Read;
        /// Sets what this Project does with such messages: from `project`,
        /// or from every Project not trusted with none; with no `says`,
        /// what was said is forgotten. It trusts no Project. Messages
        /// held already stay for their answer.
        command set_inbound(elsewhere::SetInbound) -> (), Manage;
        /// One Task of this Project as the window draws it: every entry,
        /// or a page of its latest with `latest`, with all each holds, its
        /// turns and what each may do now. An Agent reads it with `entries`.
        call task(pages::TaskAsk) -> ThreadView, Read;
        /// The whole of what a Task's session was told of Banda as it last
        /// opened: Banda's facts, where its Task is and its Person's words
        /// (ADR 0165, decision 6). Refused before one opened with Banda,
        /// and to one who only reads here, a viewer: it holds the Person's
        /// words and their Arc's memory (#3418).
        call told(OneThread) -> String, Read;
        /// One Task, in few words: its latest messages and replies whole,
        /// each call by its title and how it stands, and how its turns
        /// stand. `earlier` in the answer says more came before: pass it as
        /// `before`.
        call entries(EntriesAsk) -> TaskEntries, Read, tool "read";
        /// A Task of this Project, read for an Arc of another that hears it (ADR 0207).
        call entries_for(EntriesAsk) -> TaskEntries, Read;
        /// One sub-agent of a Thread, read only, as its Pane and its row
        /// opened in place show it: its record, its own entries and the
        /// Questions it asked, and the sub-agents it started (ADR 0103,
        /// decision 21).
        call subagent(OneSubagent) -> SubagentView, Read;
        /// One Crew of a Thread, read only, as its Pane shows it: its
        /// phases and agents, its Result, and what its agents did between
        /// turns (ADR 0103, step 4).
        call crew(OneCrew) -> CrewView, Read;
        /// What a new Thread on a Harness starts with.
        call defaults(OneHarness) -> Defaults, Read;
        /// What a new Thread in No Project can ask a Harness to run: no
        /// Project's commands. For who may start one.
        call commands(OneHarness) -> OwnCommands, Write, read;
        /// How much this Project's Threads use each account, a Harness
        /// entry, they ran on: its Threads now, not archived, when its
        /// latest turn began, and its turns begun since `since`
        /// (ADR 0093, decision 6).
        call accounts(Since) -> Vec<AccountUse>, Read;
        /// The turns of a Thread that changed files, the latest first, and
        /// the files one of them changed, from its tool calls: the Diff's
        /// Turn (ADR 0034).
        call changes(ChangesAsk) -> TurnChanges, Read;
        // ADR 0098, decision 17: titles are the window's to search. An
        // Agent finds the call as its tool `search` (#4898), and the
        // tools' words have a budget, so this says the short of it.
        /// This Project's Tasks whose messages hold all `words`: each by
        /// its best message, best first, with a line of it. `read` takes
        /// its `item` as `entry`.
        call search(SearchAsk) -> Vec<Found>, Read, tool "search";
        /// This Project's messages, searched for an Arc of another that hears it (#4898).
        call search_for(SearchAsk) -> Vec<Found>, Read;
        /// What a Thread's Harness, or a Harness a new Thread starts on,
        /// replies to a prompt, in a short run of its own no Thread shows:
        /// on the Thread's model at the least effort it offers, asking
        /// before it changes anything, and refused whatever it asks. Git
        /// asks it for a commit's message. It says one piece, the reply or
        /// why there is none; let go before, it stops the run.
        stream write(WriteAsk) -> Written, Write;
        /// Which file each Thread at work in this Project reads or writes
        /// now, from its tool calls as they start, with the line they name:
        /// what Files pulses in its tree and follows (ADR 0073, decision 9).
        /// It says them all at once, then again each time one changes; a
        /// Thread's goes as its turn ends.
        stream touching(Nothing) -> Touching, Read;
        /// What each Thread at work in this Project does now, from its
        /// turn's events (ADR 0099, decision 11): a tool call and what it
        /// works on, a thought or its reply; when the turn last said
        /// anything; whether its Harness compacts the context; and when a
        /// usage limit it waits on lets it go on. It says all of them at
        /// once, then each Thread's as it changes, no more than once a
        /// second; a Thread's comes with nothing as its turn ends.
        stream doing(Nothing) -> ThreadsDoing, Read;
        /// Writes into a Task of this Project, or of another of your
        /// Person's Projects on any machine, or starts a new Task on a
        /// Harness. Its Agent reads that the message is from your Task's
        /// Agent, not its Person; when the turn it asks for ends, its last
        /// reply comes back to your Task by itself: with no answer to
        /// get, `tell` instead. A message waits its turn in a Task that
        /// works. `held` in the answer: it waits for that Task's Person's yes,
        /// as they have not trusted your Project or hold its messages, and so
        /// does its answer by your Person's rule: Banda tells you a refusal.
        command send(Send) -> Sent, Write, tool "send";
        /// Tells a Task, of this Project or another of your Person's on
        /// any machine, what asks for no reply. Its Agent reads it as from
        /// your Task's Agent, not its Person, in a turn of its own, or
        /// with `quiet` before its next message. Not your own Task; one
        /// told a hundred times in a row takes no more.
        command tell(talk::Tell) -> Sent, Write, tool "tell";
        /// What another Project's Agent asks a Task of this Project,
        /// carried here by its engine (ADR 0166): it arrives from no one
        /// else.
        command asked(elsewhere::Asked) -> sent::Arrived, Write;
        /// The answer a Task of another Project gives one of this
        /// Project's Tasks, which asked it, carried here as `asked` is.
        command answered(elsewhere::Answered) -> (), Write;
        /// A Task of another Project waits for a turn of
        /// one of this Project's to end, carried here as `asked` is.
        command watched(elsewhere::Watched) -> elsewhere::Watching, Write;
        /// A turn of another Project's Task ended, or the Task left it,
        /// for one of this Project's that waits for it, carried here as
        /// `asked` is.
        command ended(elsewhere::Ended) -> (), Write;
        /// How a message of one of this Project's Tasks went on in
        /// another Project, as that it was refused and for which reason,
        /// carried here as `asked` is. Banda words its line for the
        /// Agent here.
        command said(sent::Noticed) -> (), Write;
        /// A fact of another Project's Task that wakes an Arc of this one (ADR 0185).
        command wake_arc(wakes::ArcWake) -> (), Write;
        /// An account another Project's Tasks run on nears its end, for an Arc of this one (#3449).
        command warn_arc(wakes::limits::ArcWarning) -> (), Write;
        /// This Project's Arcs, for the engine that picks whom a fact wakes.
        call arcs(Nothing) -> Vec<model::ArcOf>, Read;
        /// This Project's Tasks at their Person's turn, for an Arc that catches up.
        call at_turn(wakes::AtTurnFor) -> Vec<wakes::AtTurn>, Read;
        /// An Arc's goals (ADR 0224), by their files' names: the short goal
        /// of each document in `goals/` of its Memory, and the document's
        /// path for one who administers this machine, who alone opens it.
        /// None for a Task that is no Arc.
        call goals(OneThread) -> Vec<memory::Goal>, Read;
        /// A waiting message's new text.
        command edit(Edit) -> (), Write;
        /// Takes a waiting message back.
        command withdraw(OneTurn) -> (), Write;
        /// Sends a waiting message into the turn that runs.
        command steer(OneTurn) -> (), Write;
        /// Lets a held queue go on.
        command resume(OneThread) -> (), Write;
        /// The Thread's settings, from its next turn on. How freely an Agent
        /// acts decides what it asks a Person.
        command configure(Configure) -> (), Decide;
        /// Stops a turn.
        command stop(OneTurn) -> (), Write;
        /// Tries a failed turn's message again. A turn whose message went
        /// again already leaves nothing to do, and answers none, as
        /// `mkdir -p` does: two windows, or a Person and a terminal, may
        /// both ask.
        command retry(OneTurn) -> Option<Sent>, Write;
        /// A new Thread with the conversation to the end of an ended turn:
        /// its turns and items, and a fork of its session there (ADR 0027).
        command fork(OneTurn) -> Forked, Write;
        /// A Task's side chat (ADR 0209): a Thread beside it whose session
        /// is a fork of the Task's at its last turn, listed nowhere. The
        /// one there is while the Task went no further, else a new one.
        command side_chat(OneThread) -> Forked, Write;
        /// Takes the Thread back to before a turn's message, to edit it:
        /// that turn and the ones after it leave it, and its session goes
        /// back to the reply before (ADR 0027).
        command rewind(OneTurn) -> (), Write;
        /// Whether `rewind` would take the Thread back to before a turn's
        /// message now: refused as it would be, and nothing changes. Asked
        /// before a Copy's files go back with it (ADR 0153), so a rewind
        /// that would be refused leaves them.
        call may_rewind(OneTurn) -> (), Read;
        /// Answers a Question; `values` fill its form.
        command answer(questions::Answer) -> (), Decide;
        /// Refused always: Banda posts no answer on its page any more. For
        /// a window from before (#4297).
        command post(PostAgain) -> (), Decide;
        /// A token to send bytes up by, `PUT /u/<token>`, for `attach` or
        /// `keep` to take, of at most `size` bytes: for a window, so a
        /// picture or a file is never base64 in a call (P4-2).
        /// A call, so the token is kept in no receipt.
        call upload(Upload) -> Issued, Write, read;
        /// An image a message will carry.
        command attach(Attach) -> Image, Write;
        /// An image's bytes.
        call image(OneImage) -> ImageData, Read;
        /// A file a message points at, kept in the Project: one dropped on
        /// the Thread, or a long text pasted. `bytes.keep` under its old
        /// name, for a window from before it.
        command keep(kept::Keep) -> kept::Kept, Write;
        /// Shows your Person a finished HTML page in your Task, above
        /// your reply: a mockup, a chart, a diagram, how a feature works,
        /// an animation, a sound. Don't announce or describe it after;
        /// say only what it doesn't. The frame is your reply's width, on
        /// the Task's own background, and fits the page's height up to
        /// 20000px. Leave html, body and the outer element with no
        /// background colour, no outer card, border, banner title or side
        /// padding; Banda adds an 8px gutter for focus rings and shadows.
        /// A box that needs its own background gets 16px padding and
        /// var(--radius) corners. Give charts fixed pixel heights and let
        /// the content set the height: no vh units and no height:100% on
        /// html or body. Use the
        /// window's colours as CSS variables on :root, not fixed colours:
        /// --background, --foreground, --muted, --card, --popover,
        /// --secondary, --border, --input, --ring, --primary, --accent,
        /// --destructive, --warning, --success, --info, --code-background
        /// (most have a matching -foreground; accent, destructive and
        /// warning also have -surface), --chart-1 to --chart-6, --radius,
        /// --font-sans, --font-mono. Banda's sheet sets the text colour
        /// and font. Inline <style> and <script>; web addresses load as
        /// they are. A local image goes in by its absolute path, in src,
        /// srcset, poster or CSS url(): PNG, JPEG, GIF, WebP or SVG, up
        /// to 10 MiB each and 25 MiB a page. Sound plays once your Person
        /// clicks in the page.
        command show_visual(ShowVisual) -> String, Write, tool "show_visual";
        /// Check a Visual before show_visual. Returns pictures, height
        /// and console errors and warnings. Fix what it shows. If asked,
        /// wait for browser setup. If declined or unavailable, you may
        /// show it unchecked. The page is neither shown nor saved.
        /// Appearances name each picture's scheme in order. A theme
        /// with one scheme has no other. Use show_visual's page rules.
        call preview_visual(PreviewVisual) -> Previewed, Write, read, tool "preview_visual";
        /// Drafts an issue for your Person to send to Banda on GitHub, as
        /// the Banda skill's `problems` topic says: about a Problem of
        /// Banda's, by its fingerprint, or with none about what got in
        /// your way as you worked, which you draft at once, unasked. Look
        /// with `find_issues` first, and `comment_on` an issue that says it
        /// already. They see it as a card with Send, Edit and Cancel, and
        /// only they send it.
        command draft_issue(DraftIssue) -> String, Write, tool "draft_issue";
        /// Keeps how the Person answered a drafted issue: sent, as the
        /// problems module sent it (`problems.send_issue`), or not.
        command answer_issue(AnswerIssue) -> (), Decide;
        /// Tells your Person, when this turn ends, in one line: what is
        /// done, or what you need of them. Their toast and system
        /// notification say it in place of what they asked. Call it last,
        /// once a turn worth telling of is done; a second call replaces
        /// the first. It shows nothing until the turn ends, and nothing
        /// while they look at your Task.
        command notify(Notify) -> String, Write, tool "notify";
        /// Keeps your Task's Plan, which your Person sees beside the Task
        /// without reading it: the steps of long work, what is done, what
        /// you do now, what comes next and what waits for them. Keep one
        /// when the work has several steps and takes long, minutes of
        /// one turn or many turns, from the moment you know the steps;
        /// not for a quick Task, and not in place of your own to-do list
        /// of a turn: its steps are the few outcomes your Person follows,
        /// not each command. Give the whole Plan each time, three to seven
        /// steps as a rule. Call it again as a step starts, is done or
        /// comes to wait, and before you end a turn, so it is never stale.
        /// It calls no one: still ask or tell your Person as you would. It
        /// stays with the Task across turns and sessions.
        command plan(PlanAsk) -> Vec<model::TaskStep>, Write, tool "plan", harmless;
        /// A Visual's page, as the window serves it.
        call visual(OneVisual) -> VisualPage, Read;
        /// A token for a window to draw a Visual's page with, served at
        /// `/p/<token>` into a frame alone, until `until`, an hour: how a
        /// window on another machine shows it (ADR 0106, decision 6). An
        /// Agent is given none.
        call visual_link(LinkVisual) -> VisualLink, Read;
        /// Puts off your own Task: it leaves your Person's list for
        /// `after` (a year at most) or until `until`; with neither, until
        /// this turn ends. What needs your Person wakes it early, and so
        /// does their message. It starts no turn: `wait` with a time does.
        /// For something slow, with nothing for your Person meanwhile. Not
        /// one that asks, nor one your Person put off Someday or to go on
        /// by itself.
        // ADR 0074; ADR 0098, decisions 11 and 12.
        command later(LaterAsk) -> (), Write, tool "later";
        /// Brings your own put-off Task back to your Person's list now,
        /// as when what you waited on came early. One awake stays so; you
        /// wake none your Person put off Someday or to go on by itself.
        // ADR 0074.
        command wake(WakeAsk) -> (), Write, tool "wake";
        /// Waits for another Task, of this Project or, with `project`,
        /// another of your Person's on any machine: as its turn ends or it
        /// goes, Banda wakes you once, with its last reply's start if its
        /// Project is trusted. End your turn; never poll. `goes_on`: its
        /// turn goes on now. Or a time. Or a `fact` an App says, or, as an
        /// Arc, other `tasks` at their turn: told at each, until `off` with
        /// it. Nothing asked: your waits.
        command wait(WaitAsk) -> Waiting, Write, tool "wait";
        /// Marks that its Person saw a Thread wake by itself, or dismissed
        /// that it did (ADR 0074): its row no longer says it woke, and,
        /// dismissed, its Pane's line goes. It moves forward only, and a
        /// Thread that did not wake by itself stays as it is. The list says
        /// it, as the Later's `woke_seen`. Only a Person marks a Thread.
        command see_woke(SeeWokeAsk) -> (), Write;
        /// Marks a Thread read for its Person (ADR 0096): `turn`, or
        /// without it the latest that ended, is the last they saw, so it
        /// calls them no more. Seen moves forward only: a turn not of this
        /// Thread, one that has not ended, or one older than the mark
        /// changes nothing. The list says it, as `seen`. Only a Person
        /// marks a Thread.
        command read(ReadAsk) -> (), Write;
        /// Marks a Thread unread for its Person: what it said last calls
        /// them again. One with nothing seen stays as it is. Only a Person
        /// does.
        command unread(OneThread) -> (), Write;
        /// Archives a Thread (ADR 0096): it leaves the list of everyone in
        /// it, or with `mine` its Person's alone (#3425), until something
        /// new happens in it, and wakes if it sleeps. A Thread at work, or
        /// one that asks, is refused. The list says when, as `archived` or
        /// `hidden`. A Person archives a Thread, and an Agent of a trusted
        /// Project does as they do (ADR 0162), but none a Person put off
        /// Someday or to go on by itself.
        command archive(ArchiveAsk) -> (), Manage;
        /// Brings an archived Thread back to the list, or with `mine` to
        /// its Person's. One not archived stays as it is. A Person does,
        /// and an Agent of a trusted Project (ADR 0162).
        command unarchive(ArchiveAsk) -> (), Manage;
        /// Stops a Task waiting (#3323): each wait it has ends, of a fact or
        /// a time, or the one named by its `source` and `subject` alone,
        /// and its Agent reads so in Banda's line, with no turn. A Task
        /// that waits on nothing, or not on that, is refused.
        command stop_waiting(waits::StopWaiting) -> (), Manage;
        /// Pins a Thread for its Person, or not (#3205), as `pinned` says: not
        /// one in Archive. An Agent of a trusted Project pins too (ADR 0162).
        command pin(PinAsk) -> (), Manage;
        /// Deletes a Thread for good, as its Person asks from Archive (ADR
        /// 0098, decision 14): its messages, turns and marks leave the
        /// Project, and every list drops it. The Project's log keeps what
        /// it said, as after a rewind. A Thread not in Archive, one at
        /// work, one that asks, or one moving to another Project, is
        /// refused. A Person deletes a Thread, and an Agent of a trusted
        /// Project does as they do (ADR 0162). Its Copy (ADR 0145)
        /// goes with it when no other Task works there and nothing would
        /// be lost; one with work that is nowhere else stays, a folder
        /// and its branch, unless `lose` is true (`projects.copy_lost`
        /// says what that is).
        command delete(DeleteThread) -> (), Manage;
        /// Moves the marks a window kept of this Project's Threads to
        /// their host, once, by ID: the turn of each it saw last, which
        /// moves seen forward only, and the Threads it showed archived,
        /// each archived from now. A Thread the host does not know or has
        /// archived, one at work, one that asks and one asleep keep their
        /// archive, and one its Person took a mark off keeps both. Only a
        /// Person moves them.
        command import_marks(ImportMarks) -> Imported, Write;
        /// Renames a Thread: one line of up to 120 characters. Without a
        /// title, or with a blank one, its first message's title comes
        /// back. An Agent renames one where its Person trusts its Project
        /// (ADR 0162, decision 6).
        command rename(Rename) -> (), Manage;
        /// Sets a Person's reaction on a message of a Task, one of 👍 ❤️ 😂
        /// 🎉 👀 ✅, or takes it back: its Agent reads it with its next
        /// turn, and it wakes nothing. An Agent answers in words.
        command react(reactions::React) -> (), Write;
        /// Makes a Task an Arc, or an ordinary Task again (ADR 0185), in a
        /// trusted Project. An Arc is woken unasked, which widens what its
        /// Agent does: its Person alone makes one, with `Trust` (ADR 0227).
        /// Their first is told of every Task from its start.
        command make_arc(arcs::MakeArc) -> (), Write;
        /// Puts an Arc at its place among its Person's (ADR 0227), as they
        /// drag its line. An Agent of a trusted Project does as they do
        /// (ADR 0162).
        command place_arc(arcs::PlaceArc) -> (), Manage;
        /// Hands a Task on to another Arc of its Person's, which leads it from
        /// now (ADR 0227). An Agent hands on only what its own Arc leads.
        command hand_on(handing::HandOn) -> (), Write;
        /// Has an Arc told of every Task from now, as its Person hands it that.
        command hear(handing::Hear) -> (), Write;
        /// A title for a Thread, from what it does now, which its Harness's
        /// small model writes in a short run no Thread shows, as `write`
        /// runs. It renames nothing: the window renames the Thread with it.
        command suggest_title(OneThread) -> String, Write;
        /// Moves a Thread to another account, by its entry's ID: from its
        /// next turn it runs there, in the same session on an account of its
        /// Harness, else with its history (ADR 0078, decisions 4 and 5). Only
        /// a Person moves a Thread.
        command switch(Switch) -> (), Write;
        /// Asks your Person to move Tasks of your Project to another
        /// account of their Harness, as `limits` shows one near its end.
        /// Their answer comes as a message.
        command ask_switch(switch_asks::AskSwitch) -> String, Write, tool "ask_switch";
        /// Asks your Person to decide, when the choice is theirs. It shows
        /// in your Task and stays open past your turn: end the turn, and
        /// their answer comes as a message.
        command ask(own_asks::AskPerson) -> String, Write, tool "ask", harmless;
        /// Shows your Person another Task's Question, asked with `ask`, of
        /// any Project or machine, where you are in your reply: they answer
        /// it there or in its Task. That Task's card names it as `asks`.
        /// Point at it; never retell or relay it.
        command point(points::Point) -> String, Write, tool "point", seldom;
        /// What a pointer shows: its Question, read where it is (#4091).
        call pointed(points::PointedAsk) -> points::Pointed, Read;
        /// The pointers of a Task whose Question waits, of its latest
        /// (#4102): a window counts those it holds no page of yet.
        call pointing(points::PointingAsk) -> Vec<points::PointerWaits>, Read;
        /// Keeps that a pointer of another Project's Task points at a
        /// Question here, to tell it as the Question moves (#4096), and
        /// an Arc what comes of the answer (#4673).
        command pointer_watch(points::PointerWatch) -> (), Write;
        /// That a Question a pointer here points at, in another Project,
        /// moved there: its window reads it again (#4096).
        command pointed_moved(points::PointedMove) -> (), Write;
        /// What your Person decided in this Project: the latest 50
        /// Questions its Agents asked with `ask`, open or answered, each
        /// with its Task, the answers offered, what they answered, who and
        /// when; with `on`, those on that pull request's or issue's page,
        /// and what each is about; with `answered`, only those answered,
        /// the latest answered first. `earlier` in the answer says more
        /// came before: pass it as `before`. Read an answer here, rather
        /// than have it typed to you again.
        call decisions(decisions::DecisionsAsk) -> decisions::Decisions, Read, tool "decisions", seldom;
        /// Takes back a Question you asked with `ask` that needs no answer
        /// any more, as when a plan your Person approved answers it: they
        /// see it is no longer asked. `why` is kept with it, if you give
        /// it. `question` names it, by its entry, when your Task has
        /// several open.
        command unask(own_asks::Unask) -> String, Write, tool "unask", seldom;
        /// Goes on with a turn a usage limit stopped on account `harness`,
        /// as a limit's card does (ADR 0078, decision 6): its Thread wakes
        /// if it was put off, moves there, and the turn's message goes
        /// again, at once. Only a Person moves a Thread.
        command go_on(GoOn) -> Option<Sent>, Write;
        /// Moves a Thread to another Project of this machine, whole: its
        /// turns, items, sub-agents, marks and Later, and its session,
        /// which goes on in that Project's folder from its next turn, as a
        /// line in the Thread says; it is searched there from then on.
        /// What its Agent changed stays in this Project's folder. A Thread
        /// at work or whose sub-agent is, one that asks or has a message
        /// waiting, one another Thread works for, one being deleted, and a
        /// fork that has not run yet, is refused; none moves into a
        /// Project of No project. An Agent moves one where its Person
        /// trusts the Project, as itself (ADR 0162, decision 7); one no Task
        /// here has, only where this machine never had a second member.
        command move_task(MoveThread) -> (), Manage;
        /// Packs a Thread at rest into one artefact in this Project's
        /// data, for a Project on another machine (ADR 0116): its rows
        /// and the files they name, as `move_task` takes them. It
        /// answers the move, and its artefact's size and SHA-256. The
        /// Thread stays here until `leave_task`. It answers the account
        /// the Thread runs on too, for the window to ask the other
        /// machine for one of that Harness. Only a Person packs.
        command pack_task(OneThread) -> Packed, Write;
        /// A piece of one of a packed move's files from byte `at`, 512 KiB
        /// at most, in base64, and whether more comes after it: the
        /// Thread's artefact, or with `part` "folder" the bundle of its
        /// folder's work, which the Git App packed beside it (ADR 0116,
        /// decision 8). Only a Person reads it.
        call packed(PieceAsk) -> Piece, Write, read;
        /// Keeps a piece of one of a move's files, carried from another
        /// machine, in this Project's data: the next one, or one kept
        /// already; `part` as `packed` takes it. Only a Person carries
        /// one, or the machine it comes from, as this one's guest (ADR
        /// 0125, decision 4).
        command take_piece(TakePiece) -> (), Write, guest;
        /// Unpacks a move's artefact, once every piece is here and its
        /// SHA-256 is the one it was packed with, into this Project: the
        /// Thread whole, with the line that says where it came from. An
        /// engine that keeps a Thread another way refuses, and so does a
        /// Project that has the Thread already and went on with it. From
        /// another machine, `from` and `on` name the two in that line,
        /// and `folder` says its folder's work was unpacked here first;
        /// what its Person wrote is this machine's Person's; it runs on
        /// the account of the same ID and Harness here, else on one of
        /// that Harness that is on, and a machine with none refuses; a
        /// session that came along, as Claude Code's, goes on, and one
        /// that stayed there, as Codex's, hands its next turn the
        /// Thread's history (ADR 0116, decision 5).
        command unpack_task(Unpack) -> Unpacked, Write, guest;
        /// Takes a packed Thread out of this Project, for the `project`
        /// it was unpacked in, if it is still as it was packed and at
        /// rest; else it stays, and `give_back` there takes its copy out.
        /// `machine` names the machine it went to.
        command leave_task(Leave) -> (), Write;
        /// Takes the copy a move unpacked here back out, as the Thread
        /// stayed where it was: only while nothing went on with it here.
        /// Asked only once `leave_task` refused: after a Thread left,
        /// its copy here is the Thread.
        command give_back(OneMove) -> (), Write, guest;
        /// Moves a Task to another Project, of this machine or, with
        /// `there`, of another, as a job of this engine (ADR 0125): it
        /// waits for the Task's rest, with every window closed, then
        /// packs it, carries it to that machine's door as its guest, and
        /// lets it leave. `stop` stops the turn that runs first. `there`
        /// is what that machine's `network.expect` answered. `message` is
        /// sent to its Agent once it arrived. A job that cannot go on
        /// says why in the Task. Within this machine the job moves it as
        /// the one who asked, by their rights then, and a Project there
        /// is named by its own name. An Agent asks where its Person
        /// trusts the Project (ADR 0162, decision 7), with no `message`,
        /// which would be its Person's words, and no `there` for now
        /// (#2929).
        command move_to(MoveTo) -> (), Manage;
        /// Whether a Task may move to another Project of this machine by
        /// where it works, the one thing this asks: one that works in a
        /// Copy goes only to another machine (ADR 0150, decision 4).
        /// `move_to` asks it too, and whether the Task is at rest, which
        /// it waits for. Asked as the move's dialog opens.
        call may_move_here(OneThread) -> (), Read;
        /// Cancels a Task's move, while the other machine has not begun
        /// to unpack it: the Task stays.
        command cancel_move(OneThread) -> (), Manage;
        /// The moves asked in this Project and not ended, now and as each
        /// changes: where each goes, whether it waits, is carried or
        /// arrives, and the bytes carried.
        stream moving(Nothing) -> Vec<Moving>, Read;
        /// How this engine keeps a Task: the version of its facts and a
        /// hash of the tables its rows are in. Two machines move a Task
        /// between them only where both say the same, which the one it
        /// leaves asks before it packs (ADR 0125, decision 6).
        call keeps(Nothing) -> Keeps, Read, guest;
        /// Says the Task a move brought here left where it was, on
        /// another machine or in another Project of this one: the messages
        /// that came waiting in it get their turns, and after them `text`,
        /// the words its Person wrote as they asked for the move (ADR
        /// 0125, decision 7), whose turn it answers. Only for a Task that
        /// move brought here.
        command moved_on(MovedOn) -> Option<Sent>, Write, guest;
    }
}

/// Handlers whose caller check stays beside the table until #2929 moves
/// them into rights; the rest live in [`drive::reads`] and [`drive::commands`].
impl Agents {
    async fn tell(&self, call: Call, tell: talk::Tell) -> Result<Sent, Refusal> {
        let Participant::Agent(agent) = call.participant() else {
            return Err(Refusal::invalid(
                "An Agent tells a Task: its Person writes in it.",
            ));
        };
        talk::tell(&call, agent, tell, self.machine_named()).await
    }

    pub(crate) async fn send(&self, call: Call, mut params: Send) -> Result<Sent, Refusal> {
        params.prepare(call.participant())?;
        if let Some(arc) = &mut params.arc {
            arcs::may_start(&call, params.thread, arc).await?;
            arcs::others_here(&call, &mut arc.others).await;
        }
        if let Some(project) = params
            .project
            .filter(|project| *project != call.project().id())
        {
            let (None, false, None, None) =
                (&params.settings, params.steer, params.copy, params.replies)
            else {
                return Err(Refusal::invalid(
                    "A message to another Project's Task only says words.",
                ));
            };
            let Participant::Agent(agent) = call.participant() else {
                return Err(Refusal::invalid(
                    "A Person writes in a Task of another Project from that Project.",
                ));
            };
            let (message, named) = (
                Message {
                    text: params.text,
                    images: params.images,
                },
                self.machine_named(),
            );
            return match (params.thread, params.harness) {
                (Some(thread), None) => {
                    let to = (Some(project), thread);
                    talk::write(&call, agent, to, message, Opener::Asked, named).await
                }
                // An Arc starts one there (#4670).
                (None, Some(harness)) => {
                    let to = (project, harness);
                    talk::start_in(&call, agent, to, message, named).await
                }
                _ => Err(Refusal::invalid(
                    "Name a Task of that Project, or a Harness of its machine to start one on.",
                )),
            };
        }
        self.send_here(call, params).await
    }

    async fn draft_issue(&self, call: Call, draft: DraftIssue) -> Result<String, Refusal> {
        let Participant::Agent(agent) = call.participant() else {
            return Err(Refusal::forbidden(
                "Only a Task's Agent drafts an issue, in its own Task.",
            ));
        };
        call.command(move |tx| issues::draft(tx, agent, draft))
            .await?;
        Ok(issues::DRAFTED.to_owned())
    }

    async fn notify(&self, call: Call, notify: Notify) -> Result<String, Refusal> {
        let Participant::Agent(agent) = call.participant() else {
            return Err(Refusal::forbidden(
                "Only a Task's Agent tells its Person, from its own Task.",
            ));
        };
        call.command(move |tx| notes::note(tx, agent, notify))
            .await?;
        Ok(notes::NOTED.to_owned())
    }

    async fn plan(&self, call: Call, ask: PlanAsk) -> Result<Vec<model::TaskStep>, Refusal> {
        let Participant::Agent(agent) = call.participant() else {
            return Err(Refusal::forbidden(
                "Only a Task's Agent keeps its Plan, from its own Task.",
            ));
        };
        call.command(move |tx| plans::plan(tx, agent, ask)).await
    }

    async fn wait(&self, call: Call, wait: WaitAsk) -> Result<Waiting, Refusal> {
        let Participant::Agent(agent) = call.participant() else {
            return Err(Refusal::invalid(
                "An Agent waits for a Task: its Person sees it in the list.",
            ));
        };
        waits::answer(&call, agent, wait).await
    }

    async fn show_visual(&self, call: Call, params: ShowVisual) -> Result<String, Refusal> {
        let Participant::Agent(agent) = call.participant() else {
            return Err(Refusal::forbidden(
                "Only a Task's Agent shows a Visual, in its own Task.",
            ));
        };
        self.show_visual_as(call, agent, params).await
    }
}
