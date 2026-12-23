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
mod handoff;
mod held;
mod images;
mod issues;
use banda_bytes::kept;
mod lanes;
mod laters;
pub mod laying;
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
use waits::{Asked, WaitAsk, Waiting};
mod wakes;
mod writer;

use acp::{Connection, Session};
use banda_bytes::{Bytes, Issued};
use banda_harnesses::hosts::IDLE;
use banda_harnesses::{Harness, Harnesses};
use banda_kernel::{
    AgentId, Call, Effect, Error, Holes, Kind, Module, ModuleProject, Nothing, OnRestart, Outcome,
    Participant, Pass, PersonId, Picture, Program, Refusal, Retry, Right, Settled, Tool, Tx,
    Working, pass_env,
};
use banda_look::OneFile as _;
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use changes::{ChangesAsk, TurnChanges};
use doing::ThreadsDoing;
use entries::{EntriesAsk, TaskEntries};
use full_access::Chosen;
use images::Images;
use issues::{AnswerIssue, DraftIssue};
use laters::{LaterAsk, SeeWokeAsk, WakeAsk};
use live::{Hold, Live};
use marks::{ArchiveAsk, ImportMarks, Imported, PinAsk, ReadAsk};
use model::{
    AccountUse, CrewId, CrewView, Fact, Fit, Image, ImageId, ItemId, Listing, Offer, Opener,
    PostAgain, Settings, SubagentId, SubagentView, ThreadId, ThreadList, ThreadView, TurnId,
    VisualId,
};
use moving::{MoveTo, Moving};
use notes::Notify;
use plans::PlanAsk;
use queue::{retry, stop, turn_of};
use rewinding::{fork, rewind, rewinds_to};
use schemars::JsonSchema;
use search::{Found, SearchAsk};
use sending::{Message, Send, Target, fresh, send};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use starters::Reader;
use std::collections::BTreeMap;
use std::fmt::Display;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use to_machine::{
    Keeps, Leave, MovedOn, OneMove, Packed, Piece, PieceAsk, TakePiece, Unpack, Unpacked,
};
use to_project::MoveThread;
use touching::Touching;
use ts_rs::TS;
use upload::{Came, Upload};
use visuals::{Inlined, Visuals};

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
    harnesses: Harnesses,
    /// The folder of its settings files, `~/.config/banda`; none in a
    /// test that gives none.
    config: Option<PathBuf>,
    /// The file that keeps the modes the Person chose for each Harness's
    /// new Threads in Settings ([`chosen_modes`]); none in a test that
    /// gives none, where none was chosen.
    modes: Option<PathBuf>,
    live: Arc<Live>,
    /// What each Harness entry offers on this machine ([`offers`]).
    offers: Arc<offers::Offers>,
    idle: Duration,
    quiet: Duration,
    stuck: Duration,
    grace: Duration,
    reads_on: Duration,
    pipe: Option<Pipe>,
    /// The count each running turn holds one of: the engine's, which keeps
    /// its machine awake while it is above nothing (ADR 0097).
    working: Working,
    /// The engine's tokens for the routes beside its API, which a Visual's
    /// page is served by (ADR 0106, decision 6); its own, served nowhere,
    /// in a test that gives none.
    bytes: Bytes,
    /// It names a new Thread after its first turn (ADR 0118); not in a
    /// test that does not ask, whose titles stay its first messages.
    names: bool,
    /// Who lays a Visual's page out: the machine's browser, if given.
    lays: laying::LaysOut,
    /// The moves asked and not ended (ADR 0125).
    moves: Arc<moving::Moves>,
    /// The Projects whose Copies were looked over as they first opened
    /// ([`deleting::sweep_copies`]).
    swept: Arc<std::sync::Mutex<std::collections::HashSet<banda_kernel::ProjectId>>>,
    /// The Arcs a fact of this engine's Projects wakes (`wakes.rs`).
    arcs: Arc<wakes::Known>,
    /// The roads a move's job takes, which the engine gives.
    carries: moving::Carries,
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
    fn machine(&self) -> Option<String> {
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

impl Agents {
    pub fn new(harnesses: Harnesses) -> Self {
        let (working, offers) = (Working::new(), Arc::<offers::Offers>::default());
        Self {
            harnesses,
            config: None,
            modes: None,
            live: Arc::new(Live::new(
                IDLE,
                between::QUIET,
                STUCK,
                None,
                working.clone(),
                offers.clone(),
                None,
            )),
            offers,
            idle: IDLE,
            quiet: between::QUIET,
            stuck: STUCK,
            grace: live::STOP_GRACE,
            reads_on: arcs::READ_ON,
            pipe: None,
            working,
            bytes: Bytes::new(),
            names: false,
            lays: laying::LaysOut::new(),
            moves: Arc::default(),
            swept: Arc::default(),
            arcs: Arc::default(),
            carries: moving::Carries::new(),
        }
    }

    /// A Task's move takes the roads `carries` has, this engine's own
    /// methods and another machine's door (ADR 0125, decision 1).
    pub fn carried_by(self, carries: moving::Carries) -> Self {
        Self { carries, ..self }
    }

    /// Lays a Visual's page out through `lays`, the machine's browser
    /// where the engine has one (ADR 0132, decision 7).
    pub fn laid_out_by(self, lays: laying::LaysOut) -> Self {
        Self { lays, ..self }
    }

    /// Names each new Thread after its first turn, or not (ADR 0118).
    pub fn names_new_threads(self, names: bool) -> Self {
        Self { names, ..self }
    }

    /// Gives a Visual's page its token from `bytes`, the engine's, whose
    /// routes serve it.
    pub fn served_by(self, bytes: Bytes) -> Self {
        Self { bytes, ..self }
    }

    /// Reads its settings files in `config`, `~/.config/banda`: each new
    /// Thread starts as `agents.toml` there says for its Harness.
    pub fn config_in(self, config: PathBuf) -> Self {
        Self {
            config: Some(config),
            ..self
        }
        .live_again()
    }

    /// Keeps what each Harness entry offers on this machine in
    /// `file`, in the engine's state folder ([`offers`]).
    pub fn offers_kept_in(self, file: PathBuf) -> Self {
        let offers = Arc::new(offers::Offers::kept_in(file));
        Self { offers, ..self }.live_again()
    }

    /// Reads the modes the Person chose for each Harness's new Threads in
    /// Settings from `file`, in the engine's state folder ([`chosen_modes`]).
    pub fn modes_chosen_in(self, file: PathBuf) -> Self {
        Self {
            modes: Some(file),
            ..self
        }
    }

    /// What this machine is called now, if the engine names it: a
    /// message to another machine's Task says it.
    fn machine_named(&self) -> Option<String> {
        self.pipe.as_ref().and_then(Pipe::machine)
    }

    /// Hands every session it opens `banda mcp` through `pipe`.
    pub fn piped(self, pipe: Pipe) -> Self {
        Self {
            pipe: Some(pipe),
            ..self
        }
        .live_again()
    }

    /// Counts each turn in `working` while it runs, a Question it waits on
    /// too: the engine's count, which keeps its machine awake (ADR 0097,
    /// decision 1).
    pub fn counted_in(self, working: Working) -> Self {
        Self { working, ..self }.live_again()
    }

    /// Lets a Harness process go after `idle` with nothing to do, instead
    /// of half an hour.
    pub fn idle_after(self, idle: Duration) -> Self {
        Self { idle, ..self }.live_again()
    }

    /// Ends a turn the Agent went on with by itself after `quiet` with
    /// nothing said, instead of a minute.
    pub fn quiet_after(self, quiet: Duration) -> Self {
        Self { quiet, ..self }.live_again()
    }

    /// Shows a turn at work stuck after `stuck` with nothing said,
    /// instead of three minutes: a test's clock.
    pub fn stuck_after(self, stuck: Duration) -> Self {
        Self { stuck, ..self }.live_again()
    }

    /// Ends a turn its Person stopped, and its Harness did not end, after
    /// `grace` instead of a minute: a test's clock.
    pub fn stop_ends_after(self, grace: Duration) -> Self {
        Self { grace, ..self }.live_again()
    }

    fn live_again(mut self) -> Self {
        let live = Live::new(
            self.idle,
            self.quiet,
            self.stuck,
            self.pipe.clone(),
            self.working.clone(),
            self.offers.clone(),
            self.agents_file(),
        );
        self.live = Arc::new(live.stops_after(self.grace));
        self
    }

    /// What Banda does for an Arc of this machine, as its `agents.toml`
    /// says now: how many turns it opens a day and for what news.
    fn arc(&self) -> sending::ArcSettings {
        sending::arc(self.config.as_deref())
    }

    /// Whether a Task whose Plan waits for its Person stays in Your turn,
    /// as its `agents.toml` says now (ADR 0163, decision 6).
    fn holds(&self) -> bool {
        (self.config.as_deref()).is_none_or(sending::waits_in_inbox)
    }

    /// Whom a Task calls of those who wrote in it, as its `agents.toml`
    /// says now (#3425).
    fn rings(&self) -> rings::Rings {
        sending::rings(self.config.as_deref())
    }

    /// This machine's `agents.toml`, for an engine that keeps settings.
    fn agents_file(&self) -> Option<PathBuf> {
        (self.config.as_ref()).map(|config| config.join(sending::AgentsSettings::NAME))
    }

    /// What a new Thread on Harness entry `id` starts with, when Threads
    /// may start with it.
    /// Full access in `agents.toml` counts only as the Person chose it in
    /// Settings (ADR 0083, F0-3): one the file says by itself is no one's
    /// choice, and the fence's default holds.
    fn new_start(&self, id: &str) -> Result<sending::Start, Refusal> {
        let harness = self.harness(id)?;
        let mut start =
            (self.agents_file()).map_or_else(Default::default, |file| sending::start(&file, id));
        start.own_modes = harness.own_modes();
        let offers = self.live.offers();
        start.offered = offers.of(id);
        if start.offered.is_none() {
            start.borrowed = self.borrowed(&harness);
        }
        let chosen = (self.modes.as_deref()).and_then(|modes| chosen_modes::chosen(modes, id));
        if start.mode == Some(model::Mode::FullAccess) && chosen != start.mode {
            start.mode = None;
        }
        Ok(start)
    }

    /// The options an account like `harness` offers on this machine: one
    /// of its Harness and its kind that is on, the Harness's first entry
    /// before its other accounts. Its models and their efforts are the
    /// Harness's; what else an offer says is each entry's own.
    fn borrowed(&self, harness: &Harness) -> Option<Vec<model::HarnessOption>> {
        let mut alike = self.harnesses.views();
        alike.retain(|one| {
            one.enabled
                && one.id != harness.id
                && one.harness == harness.harness()
                && one.kind == harness.kind
        });
        alike.sort_by_key(|one| one.id != one.harness);
        let own = alike
            .iter()
            .find_map(|one| self.live.offers().of(&one.id))?;
        Some(own.options)
    }

    /// Where a message goes, or who writes (`agents.write`): a Thread,
    /// else a new one on `harness`, with what its entry starts it with,
    /// where it may run for `call`.
    async fn target(
        &self,
        call: &Call,
        thread: Option<ThreadId>,
        harness: Option<String>,
    ) -> Result<Target, Refusal> {
        match (thread, harness) {
            (Some(thread), _) => Ok(Target::Thread(thread)),
            (None, Some(harness)) => {
                switching::may_start(call, &self.harness(&harness)?).await?;
                let start = self.new_start(&harness)?;
                Ok(Target::New(harness, Box::new(start), None))
            }
            (None, None) => Err(Refusal::invalid(
                "Name a Task, or a Harness to start one on.",
            )),
        }
    }

    /// The Harness list it starts from, which the machine's module
    /// `harnesses` shares (ADR 0040).
    pub fn harnesses(&self) -> Harnesses {
        self.harnesses.clone()
    }

    fn harness(&self, id: &str) -> Result<Harness, Refusal> {
        self.harnesses.get(id).map_err(Refusal::invalid)
    }

    /// Harness entry `id`'s process in `project` for work of `person`, as
    /// their turns', started if need be, for a run apart from every turn.
    async fn running(
        &self,
        project: &ModuleProject,
        id: &str,
        person: Option<PersonId>,
    ) -> Result<Arc<Connection>, Refusal> {
        let harness = self.harness(id)?;
        let connection = (self.live)
            .connection(project, &self.harnesses, &harness, person, None)
            .await;
        connection.map_err(Refusal::from)
    }

    /// A title for `thread`, from its Harness's small model, in a run apart
    /// from it (ADR 0077, decision 4); it renames nothing. A caller that
    /// goes away stops the run: its turn and its session.
    async fn title_for(
        &self,
        project: &ModuleProject,
        thread: ThreadId,
    ) -> Result<String, Refusal> {
        let asking = move |sql: &_| {
            let person = starters::acts_for(sql, thread)?;
            Ok(titles::asking(sql, thread)?.map(|asked| (asked, person)))
        };
        let found = project.read(asking).await?;
        let ((harness, settings, prompt), person) =
            found.ok_or_else(|| Refusal::not_found("There is no such Task."))?;
        if harness.is_empty() {
            return Err(Refusal::conflict(GONE));
        }
        let connection = self.running(project, &harness, person).await?;
        let name = connection.process().name().to_owned();
        let folder = titles::folder(project.data()).await.map_err(Error::from)?;
        let (_held, let_go) = tokio::sync::oneshot::channel::<()>();
        let (harnesses, id) = (self.harnesses.clone(), project.id());
        let ran = tokio::spawn(async move {
            let stopped = async {
                let _ = let_go.await;
            };
            let small = aside::Model::Small;
            let opened = |session: &Session| harnesses.ran(session.ran(id, Some(thread)));
            aside::write(
                connection, &folder, &settings, small, prompt, opened, stopped,
            )
            .await
        });
        let reply = ran.await.map_err(|_| Refusal::internal())??;
        rules::title::suggested(&reply)
            .ok_or_else(|| Refusal::conflict(format!("{name} suggested no title.")))
    }

    /// Names a Thread after its first turn, for its Person (ADR 0118). A
    /// title that does not come is no failure: the Thread keeps its own.
    async fn auto_title(&self, project: ModuleProject, effect: &Effect) -> Outcome {
        let Ok(titles::AutoTitle { thread }) = serde_json::from_value(effect.payload.clone())
        else {
            return Outcome::Fail("The title could not be read.".to_owned());
        };
        if !self.names {
            return Outcome::Done;
        }
        let title = match self.title_for(&project, thread).await {
            Ok(title) => title,
            Err(refusal) => {
                tracing::info!(%thread, %refusal, "no title came for a new Task");
                return Outcome::Done;
            }
        };
        let person = Participant::Person(effects::banda(&project));
        Outcome::done_writing(move |tx| titles::auto(tx, person, thread, title.clone()))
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
        call at_turn(Nothing) -> Vec<wakes::AtTurn>, Read;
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
        command plan(PlanAsk) -> Vec<model::TaskStep>, Write, tool "plan";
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
        /// goes, Banda tells you in a turn of yours, once, with its last
        /// reply's start if your Person trusted its Project; call again for
        /// the next. End your turn; never poll. `goes_on`: its turn goes on
        /// now. Or a time (`at`, `after`, `every`). Nothing asked: your waits.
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
        /// a time, and its Agent reads so in Banda's line, with no turn. A
        /// Task that waits on nothing is refused.
        command stop_waiting(OneThread) -> (), Manage;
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
        /// Agent does: its Person makes one with `Trust`, and of Agents only
        /// that of their main Arc, of a Task of theirs in its own Project
        /// (ADR 0187). The main Arc is never turned back.
        command make_arc(arcs::MakeArc) -> (), Write;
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
        command ask(own_asks::AskPerson) -> String, Write, tool "ask";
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
        /// Questions its Agents asked with `ask`, open or answered, with
        /// its Task, what it is about, the answers offered, what they
        /// answered, who and when; with `on`, those on that pull
        /// request's or issue's page; with `answered`, only those
        /// answered, the latest answered first. Read an answer here, rather than
        /// have it typed to you again.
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
        /// trusts the Project, as itself (ADR 0162, decision 7).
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

#[derive(Deserialize, TS, JsonSchema)]
#[ts(export_to = "agents/")]
struct OneHarness {
    harness: String,
}

/// What `agents.accounts` is asked: from when its turns count.
#[derive(Deserialize, TS, JsonSchema)]
#[ts(export_to = "agents/")]
struct Since {
    /// In milliseconds since the epoch: the start of the Person's week.
    #[ts(type = "number")]
    since: i64,
}

/// What `agents.write` is asked: who writes, a Thread or a Harness, one
/// of them, and the prompt.
#[derive(Deserialize, TS, JsonSchema)]
#[ts(export, export_to = "agents/")]
struct WriteAsk {
    /// The Thread whose Harness and model write.
    #[serde(default)]
    #[ts(optional)]
    thread: Option<ThreadId>,
    /// A Harness, as a new Thread starts on it, for a Thread not started
    /// yet.
    #[serde(default)]
    #[ts(optional)]
    harness: Option<String>,
    prompt: String,
}

/// What `agents.write` says, once: the reply, or why there is none.
#[derive(Serialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[ts(export, export_to = "agents/")]
enum Written {
    Reply { text: String },
    Refused { refusal: Refusal },
}

#[derive(Deserialize, TS, JsonSchema)]
#[ts(export_to = "agents/")]
struct DeleteThread {
    /// The Task's ID, as `tasks` lists it.
    #[serde(rename = "task", alias = "thread")]
    #[ts(rename = "thread")]
    thread: ThreadId,
    /// Its Copy goes with what is only there too: changes not committed,
    /// and commits on no other branch and no remote.
    #[serde(default)]
    #[ts(as = "Option<bool>", optional)]
    lose: bool,
}

#[derive(Deserialize, TS, JsonSchema)]
#[ts(export_to = "agents/")]
struct OneThread {
    /// The Task's ID, as `tasks` lists it.
    #[serde(rename = "task", alias = "thread")]
    #[ts(rename = "thread")]
    thread: ThreadId,
}

#[derive(Deserialize, TS, JsonSchema)]
#[ts(export_to = "agents/")]
struct OneSubagent {
    /// The sub-agent's ID, as its Thread's `subagents` lists it.
    subagent: SubagentId,
}

#[derive(Deserialize, TS, JsonSchema)]
#[ts(export_to = "agents/")]
struct OneCrew {
    /// The Crew's ID, as its Thread's `crews` lists it.
    crew: CrewId,
}

/// A waiting message's new text, by the turn it waits for.
#[derive(Deserialize, TS, JsonSchema)]
#[ts(export_to = "agents/")]
struct Edit {
    turn: TurnId,
    text: String,
}

/// An image a message will carry: its kind, its bytes in base64 as `data`
/// or sent up by the token `bytes` (`agents.upload`), and the name of its
/// file.
#[derive(Deserialize, TS, JsonSchema)]
#[ts(export_to = "agents/")]
struct Attach {
    mime: String,
    #[serde(default)]
    #[ts(optional)]
    data: Option<String>,
    #[serde(default)]
    #[ts(optional)]
    bytes: Option<String>,
    #[serde(default)]
    #[ts(optional = nullable)]
    name: Option<String>,
}

/// A page to show in your Task.
#[derive(Deserialize, TS, JsonSchema)]
#[ts(export_to = "agents/")]
struct ShowVisual {
    /// A complete, self-contained HTML document.
    html: String,
    /// What it shows, in a few words.
    title: String,
    /// Its height in CSS pixels, 80 to 2000, at your reply's width. Leave
    /// it out where preview_visual laid the page out: show_visual then
    /// lays it out for its height.
    #[serde(default)]
    #[ts(optional = nullable)]
    height: Option<u32>,
}

/// A page to lay out as a Visual.
#[derive(Deserialize, TS, JsonSchema)]
#[ts(export_to = "agents/")]
struct PreviewVisual {
    /// A complete, self-contained HTML document.
    html: String,
    /// CSS pixels, 240 to 1600; 728 by default, your reply's width. About
    /// 390 for a phone.
    #[serde(default)]
    #[ts(optional = nullable)]
    width: Option<u32>,
    /// The colours to lay it out in; both by default, dark first.
    #[serde(default)]
    #[ts(optional = nullable)]
    appearance: Option<Appearance>,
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
const LAYING_OUT: Duration = Duration::from_secs(20);
/// How long a show waits for its page's heights.
const FITTING: Duration = Duration::from_secs(5);

#[derive(Deserialize, TS, JsonSchema)]
#[ts(export_to = "agents/")]
struct OneVisual {
    visual: VisualId,
}

/// What `agents.visual_link` asks: a Visual's page, dressed for its frame
/// where the window asks so. A window that dresses the page itself, as
/// one older than the engine's dress, asks for it as the Agent wrote it.
#[derive(Deserialize, TS, JsonSchema)]
#[ts(export_to = "agents/")]
struct LinkVisual {
    visual: VisualId,
    #[serde(default)]
    #[ts(optional)]
    dressed: Option<bool>,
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
const SHOWN: &str = "Shown to your Person above your reply. Don't mention or describe \
    it; reply with only what it doesn't already say.";

#[derive(Deserialize, TS, JsonSchema)]
#[ts(export_to = "agents/")]
struct OneImage {
    image: ImageId,
    /// A token for its bytes in place of base64 (`upload::down`).
    #[serde(default)]
    #[ts(optional)]
    token: Option<bool>,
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
struct Rename {
    thread: ThreadId,
    #[serde(default)]
    #[ts(optional)]
    title: Option<String>,
}

/// What `agents.switch` is asked: a Thread, and the Harness entry, the
/// account, it runs on from its next turn.
#[derive(Deserialize, TS, JsonSchema)]
#[ts(export_to = "agents/")]
struct Switch {
    thread: ThreadId,
    harness: String,
}

/// What `agents.go_on` is asked: the stopped turn, and the account it
/// goes on with.
#[derive(Deserialize, TS, JsonSchema)]
#[ts(export_to = "agents/")]
struct GoOn {
    turn: TurnId,
    harness: String,
}

#[derive(Deserialize, TS, JsonSchema)]
#[ts(export_to = "agents/")]
struct Configure {
    thread: ThreadId,
    settings: Settings,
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
struct OneTurn {
    turn: TurnId,
}

/// An error in plain words, for a turn that fails by it.
fn plain(error: impl Display) -> String {
    error.to_string()
}

/// Writes one of the module's facts about `thread`, and wakes the Thread
/// if it sleeps and the fact calls its Person (ADR 0074).
fn emit(tx: &mut Tx<'_>, author: Participant, thread: ThreadId, fact: &Fact) -> Result<(), Error> {
    write_fact(tx, author, Some(thread), fact)?;
    laters::heard(tx, author, thread, fact)?;
    queue::heard(tx, author, thread, fact)
}

/// Writes one of the module's facts about the Project's Threads together:
/// no one Thread is its subject.
fn emit_in_project(tx: &mut Tx<'_>, author: Participant, fact: &Fact) -> Result<(), Error> {
    write_fact(tx, author, None, fact).map(drop)
}

/// Writes `fact`, and answers its place in the log.
fn write_fact(
    tx: &mut Tx<'_>,
    author: Participant,
    thread: Option<ThreadId>,
    fact: &Fact,
) -> Result<i64, Error> {
    let subject = thread.map(|thread| thread.to_string());
    Ok(tx.say(fact, subject.as_deref(), author)?.seq)
}

/// The handlers of the module's methods, one each (ADR 0014).
impl Agents {
    async fn tasks(&self, call: Call, listing: Listing) -> Result<ThreadList, Refusal> {
        let (author, by) = marks::caller(&call);
        let short = cards::asked_short(&listing)?;
        let whole = !short && !listing.waits;
        let doing = self.live.doings().now(call.project().id());
        // Cut after: the cards leave the archived out first, `waits` all but those that wait.
        let read = listing.limit.filter(|_| whole);
        // One Task's row or card reads that Task alone.
        let (only, rings) = (listing.task, self.rings());
        let reader = Reader::of(&call).await;
        // What a Person who reads it may do with each Task (P1-11), by the
        // right its commands ask; an Agent reads none.
        let manages = match call.participant() {
            Participant::Person(_) => Some(call.allowed(Right::Manage).await.is_ok()),
            _ => None,
        };
        let listed = move |sql: &_| {
            let threads = listing::listed(sql, &doing, (only, read), (by, reader, rings))?;
            let went = if only.is_some_and(|_| !short) {
                Vec::new()
            } else {
                store::left(sql)?
            };
            let asked = cards::asked(sql, &listing, author.agent())?;
            let unread = arcs::unread(sql, reader, queued::waiting_by(sql)?)?;
            let arcs = (unread, reader.person());
            let arc = wakes::reading(sql, author.agent())?;
            // Who wrote is asked only where its reader may close (#3425).
            let closes = manages == Some(true) && !short;
            let shared = rings::shared_of(sql, if closes { &threads[..] } else { &[] })?;
            Ok((threads, went, arcs, asked, (arc, shared)))
        };
        let (at, (mut threads, went, arcs, asked, (arc, shared))) =
            call.project().view(listed).await?;
        let mut cards = Vec::new();
        if short {
            let taken = std::mem::take(&mut threads);
            cards = self.cards_of(&call, &taken, asked).into_cards();
        } else {
            let now = banda_kernel::now_ms();
            let holds = self.holds();
            for thread in &mut threads {
                thread.stands = Some(standing::stands(thread, now, holds));
                let others = shared.contains(&thread.thread.id);
                thread.can = manages.map(|manages| thread.can(manages, others));
                thread.manages = manages;
            }
            threads.retain(|thread| !listing.waits || counts::for_person(thread.stands));
        }
        let list = cards::list(&call, &listing, at, threads, went, arcs, (cards, asked)).await;
        wakes::shown(&call, arc, &list).await;
        Ok(list)
    }

    async fn tell(&self, call: Call, tell: talk::Tell) -> Result<Sent, Refusal> {
        let Participant::Agent(agent) = call.participant() else {
            return Err(Refusal::invalid(
                "An Agent tells a Task: its Person writes in it.",
            ));
        };
        talk::tell(&call, agent, tell, self.machine_named()).await
    }

    async fn decisions(
        &self,
        call: Call,
        ask: decisions::DecisionsAsk,
    ) -> Result<decisions::Decisions, Refusal> {
        let decisions::DecisionsAsk { on, answered } = ask;
        let on = on.as_deref().map(decisions::subject).transpose()?;
        let read = move |sql: &rusqlite::Connection| decisions::read(sql, on.as_deref(), answered);
        Ok(call.project().view(read).await?.1)
    }

    async fn inbound(&self, call: Call, _: Nothing) -> Result<elsewhere::Inbounds, Refusal> {
        elsewhere::inbound(&call).await
    }

    async fn set_inbound(&self, call: Call, set: elsewhere::SetInbound) -> Result<(), Refusal> {
        let elsewhere::SetInbound { project, says } = set;
        call.command(move |tx| store::set_inbound(tx.sql(), project, says))
            .await
    }

    async fn cards(&self, call: Call, of: cards::CardsOf) -> Result<cards::Cards, Refusal> {
        elsewhere::reads_cards(&call).await?;
        let doing = self.live.doings().now(call.project().id());
        let (_, by) = marks::caller(&call);
        let (reader, rings) = (Reader::of(&call).await, self.rings());
        // An Agent of another Project is shown no copy of an Arc's
        // conversation, a fork or a side chat (`arc_talk::as_across`), and
        // of the Arc's own card what finds it. Its Person is shown each whole.
        let here = call.project().id();
        let across =
            elsewhere::from_elsewhere(&call, None).is_ok() && call.delivered_from() != Some(here);
        // One Task named is read alone.
        let listed = move |sql: &_| {
            let mut threads = listing::listed(sql, &doing, (of.task, None), (by, reader, rings))?;
            let mut arcs = Default::default();
            if across {
                arcs = store::arc_talk::as_across(sql, &mut threads)?;
            }
            Ok((threads, arcs))
        };
        let (_, (threads, arcs)) = call.project().view(listed).await?;
        let mut cards = self.cards_of(&call, &threads, of);
        cards.only_to_find(&arcs);
        // Read from another machine, each says this one.
        if call.delivered_from_machine().is_some() {
            cards.on(self.machine_named());
        }
        Ok(cards)
    }

    /// `threads` of the call's Project as its short cards, as they stand now (`cards::of`).
    fn cards_of(
        &self,
        call: &Call,
        threads: &[model::ListedThread],
        asked: cards::CardsOf,
    ) -> cards::Cards {
        let holds = self.holds();
        let at = (banda_kernel::now_ms(), holds);
        cards::of(call.project(), threads, at, asked)
    }

    async fn task(&self, call: Call, ask: pages::TaskAsk) -> Result<ThreadView, Refusal> {
        if ask.entry.is_some() && (ask.latest.is_some() || ask.before.is_some()) {
            return Err(Refusal::invalid(
                "`entry` reads one entry and `latest` a page: give one of them.",
            ));
        }
        let thread = ask.thread;
        let first = ask.entry.is_none() && ask.before.is_none();
        let (at, found) = call
            .project()
            .view(move |sql| {
                let Some(summary) = store::thread(sql, thread)? else {
                    return Ok(None);
                };
                let paged = pages::read(sql, &ask)?;
                let queue::Answer { turns, now, held } = queue::answer(sql, thread)?;
                let settings = store::settings(sql, thread)?;
                let unfenced = settings.mode == model::Mode::FullAccess
                    && store::full_access(sql, thread)? == Some(Chosen::Unfenced);
                Ok(Some(ThreadView {
                    at: 0,
                    items: paged.items,
                    earlier: paged.earlier,
                    turns,
                    settings,
                    offer: store::offer(sql, thread)?,
                    usage: store::usage(sql, thread)?,
                    held,
                    now: Some(now),
                    forked_from: store::forked_from(sql, thread)?,
                    side_of: store::sides::of(sql, thread)?,
                    unfenced,
                    subagents: store::subagents(sql, thread)?,
                    crews: store::crews(sql, thread)?,
                    edits: paged.edits,
                    told: store::told(sql, thread)?,
                    thread: summary,
                }))
            })
            .await?;
        let view = found.ok_or_else(|| Refusal::not_found("There is no such Task."))?;
        // A page of what came before, or one entry, opens no Task.
        if first {
            let offers = (thread, view.offer.cli.clone());
            self.look_at_offer(&call, view.thread.harness.clone(), Some(offers));
        }
        Ok(ThreadView { at, ..view })
    }

    async fn told(&self, call: Call, OneThread { thread }: OneThread) -> Result<String, Refusal> {
        if call.allowed(Right::Write).await.is_err() {
            return Err(Refusal::forbidden(
                "What a Task's session was told is for those who work here.",
            ));
        }
        let (_, text) = call
            .project()
            .view(move |sql| store::told_text(sql, thread))
            .await?;
        text.ok_or_else(|| Refusal::not_found("No session of this Task opened with Banda yet."))
    }

    async fn entries(&self, call: Call, ask: EntriesAsk) -> Result<TaskEntries, Refusal> {
        match talk::other(&call, ask.project) {
            Some(to) => entries::across(&call, to, "entries_for", ask).await,
            None => entries::read(call.project(), ask.task, ask.before, ask.entry).await,
        }
    }

    async fn entries_for(&self, call: Call, ask: EntriesAsk) -> Result<TaskEntries, Refusal> {
        entries::for_arc(&call, ask).await
    }

    async fn subagent(
        &self,
        call: Call,
        OneSubagent { subagent }: OneSubagent,
    ) -> Result<SubagentView, Refusal> {
        let (at, found) = call
            .project()
            .view(move |sql| {
                let Some((thread, lane)) = store::subagent(sql, subagent)? else {
                    return Ok(None);
                };
                Ok(Some(SubagentView {
                    at: 0,
                    thread,
                    subagent: lane,
                    items: store::lane_items(sql, subagent)?,
                    subagents: store::children(sql, subagent)?,
                }))
            })
            .await?;
        let view = found.ok_or_else(|| Refusal::not_found("There is no such sub-agent."))?;
        Ok(SubagentView { at, ..view })
    }

    async fn crew(&self, call: Call, OneCrew { crew }: OneCrew) -> Result<CrewView, Refusal> {
        let (at, found) = call
            .project()
            .view(move |sql| {
                let Some((thread, kept)) = store::crew(sql, crew)? else {
                    return Ok(None);
                };
                Ok(Some(CrewView {
                    at: 0,
                    thread,
                    crew: kept,
                    items: store::crew_items(sql, crew)?,
                }))
            })
            .await?;
        let view = found.ok_or_else(|| Refusal::not_found("There is no such Crew."))?;
        Ok(CrewView { at, ..view })
    }

    async fn changes(
        &self,
        call: Call,
        ChangesAsk { thread, turn }: ChangesAsk,
    ) -> Result<TurnChanges, Refusal> {
        let (at, found) = call
            .project()
            .view(move |sql| {
                let Some(summary) = store::thread(sql, thread)? else {
                    return Ok(None);
                };
                let items = store::items(sql, thread)?;
                let edits = store::edits(sql, thread)?;
                let turns = store::turns(sql, thread)?;
                let changed = changes::changes(&items, &edits, &turns, turn);
                Ok(Some((summary.copy, changed)))
            })
            .await?;
        let (copy, (turns, mut files)) =
            found.ok_or_else(|| Refusal::not_found("There is no such Task."))?;
        // A file in the folder the Task works in is named from there, as
        // git names it: its Copy's (ADR 0145), else its Project's, whatever
        // Copy the caller works in. One elsewhere, as the Project's own
        // beside a Copy, or in a Copy removed since, keeps its whole path,
        // which no other folder's name could be mistaken for.
        let project = call.project();
        let folder = match &copy {
            Some(copy) => project.in_copy(copy).ok().map(|there| there.folder()),
            None => Some(project.own_folder()),
        };
        for file in &mut files {
            let path = std::path::Path::new(&file.path);
            if let Some(inside) = folder.as_ref().and_then(|it| path.strip_prefix(it).ok()) {
                file.path = inside.to_string_lossy().replace('\\', "/");
            }
        }
        Ok(TurnChanges { at, turns, files })
    }

    async fn search(&self, call: Call, ask: SearchAsk) -> Result<Vec<Found>, Refusal> {
        match talk::other(&call, ask.project) {
            Some(to) => entries::across(&call, to, "search_for", ask).await,
            None => search::here(&call, ask, true).await,
        }
    }

    async fn search_for(&self, call: Call, ask: SearchAsk) -> Result<Vec<Found>, Refusal> {
        search::for_arc(&call, ask).await
    }

    async fn write(
        &self,
        call: Call,
        WriteAsk {
            thread,
            harness,
            prompt,
        }: WriteAsk,
    ) -> Result<banda_kernel::Stream, Refusal> {
        // A Task's run works where its Task does, in a Copy or not: the
        // Copy it names, or none, as `Some`.
        let (harness, settings, task) = match self.target(&call, thread, harness).await? {
            Target::Thread(thread) => {
                let found = call
                    .project()
                    .read(move |sql| {
                        let Some(summary) = store::thread(sql, thread)? else {
                            return Ok(None);
                        };
                        let settings = store::settings(sql, thread)?;
                        Ok(Some((summary.harness, settings, Some(summary.copy))))
                    })
                    .await?;
                found.ok_or_else(|| Refusal::not_found("There is no such Task."))?
            }
            // As a new Thread on it starts.
            Target::New(harness, start, _) => {
                let on = harness.clone();
                let fence = call.project().environment().fence();
                let (settings, _) = call
                    .project()
                    .read(move |sql| fresh(sql, &on, &start, &fence))
                    .await?;
                (harness, settings, None)
            }
        };
        if harness.is_empty() {
            return Err(Refusal::conflict(GONE));
        }
        let connection = (self.running(call.project(), &harness, call.person())).await?;
        // Where the Task works, its Copy's folder or its Project's; a run
        // of no Task, where it is asked from, as in the Copy whose commit
        // the git App writes.
        let folder = match task {
            Some(copy) => effects::works_in(call.project(), copy.as_deref()).await?,
            None => call.project().clone(),
        }
        .folder();
        let (say, heard) = tokio::sync::mpsc::channel(1);
        let (harnesses, id) = (self.harnesses.clone(), call.project().id());
        // Let go, the stream stops the run: its turn and its session.
        tokio::spawn(async move {
            let model = aside::Model::Thread;
            let opened = |session: &Session| harnesses.ran(session.ran(id, thread));
            let stopped = say.closed();
            let ran = aside::write(
                connection, &folder, &settings, model, prompt, opened, stopped,
            )
            .await;
            let written = match ran {
                Ok(text) => Written::Reply { text },
                Err(refusal) => Written::Refused { refusal },
            };
            if let Ok(piece) = serde_json::to_value(written) {
                let _ = say.send(piece).await;
            }
        });
        Ok(heard)
    }

    async fn touching(&self, call: Call, _: Nothing) -> Result<banda_kernel::Stream, Refusal> {
        Ok(self.live.touches().hear(call.project().id()))
    }

    async fn doing(&self, call: Call, _: Nothing) -> Result<banda_kernel::Stream, Refusal> {
        Ok(self.live.doings().hear(call.project().id()))
    }

    async fn defaults(
        &self,
        call: Call,
        OneHarness { harness }: OneHarness,
    ) -> Result<Defaults, Refusal> {
        let start = self.new_start(&harness)?;
        self.look_at_offer(&call, harness.clone(), None);
        let fence = call.project().environment().fence();
        // What the composer shows is what the new Thread gets.
        let (at, (settings, offer)) = call
            .project()
            .view(move |sql| fresh(sql, &harness, &start, &fence))
            .await?;
        Ok(Defaults {
            at,
            settings,
            offer,
        })
    }

    /// Looks whether `harness` offers other models since its CLI was updated,
    /// for whoever `call` answers ([`offers::look`]).
    fn look_at_offer(
        &self,
        call: &Call,
        harness: String,
        thread: Option<(ThreadId, Option<String>)>,
    ) {
        let (live, harnesses) = (self.live.clone(), self.harnesses.clone());
        let project = call.project().clone();
        offers::look(live, harnesses, project, harness, call.person(), thread);
    }

    async fn accounts(
        &self,
        call: Call,
        Since { since }: Since,
    ) -> Result<Vec<AccountUse>, Refusal> {
        let uses = call
            .project()
            .read(move |sql| store::account_uses(sql, since));
        Ok(uses.await?)
    }

    async fn asked(&self, call: Call, asked: elsewhere::Asked) -> Result<sent::Arrived, Refusal> {
        let on = self.machine_named();
        let Some(elsewhere::StartIn { harness }) = asked.start.clone() else {
            return elsewhere::asked(call, asked, on, None).await;
        };
        // A Task an Arc of another Project starts here (#4670): on the
        // Harness it names, as a Task here starts, in a Copy where this
        // Project starts its Tasks in one.
        let person = elsewhere::starts_for(&call, &asked).await?;
        let mut target = self.target(&call, None, Some(harness)).await?;
        let made = task_copies::make(&call, &mut target, None, &asked.text).await?;
        let Target::New(harness, start, _) = target else {
            return Err(Refusal::internal());
        };
        let project = call.project().clone();
        let new = elsewhere::New {
            person,
            harness,
            start,
        };
        let arrived = elsewhere::asked(call, asked, on, Some(new)).await;
        let sent = arrived.as_ref().map(|arrived| &arrived.sent);
        task_copies::settle(&project, made, sent).await;
        arrived
    }

    async fn answered(&self, call: Call, answered: elsewhere::Answered) -> Result<(), Refusal> {
        elsewhere::answered(call, answered, self.machine_named()).await
    }

    async fn send(&self, call: Call, mut params: Send) -> Result<Sent, Refusal> {
        params.prepare(call.participant())?;
        let Send {
            thread,
            project: elsewhere,
            harness,
            text,
            images,
            settings,
            steer,
            from: written,
            copy,
            arc,
            replies,
            discusses,
            draft,
        } = params;
        if let Some(arc) = &arc {
            arcs::may_start(&call, thread, arc).await?;
        }
        if let Some(project) = elsewhere.filter(|project| *project != call.project().id()) {
            let (None, false, None, None) = (&settings, steer, copy, replies) else {
                return Err(Refusal::invalid(
                    "A message to another Project's Task only says words.",
                ));
            };
            let Participant::Agent(agent) = call.participant() else {
                return Err(Refusal::invalid(
                    "A Person writes in a Task of another Project from that Project.",
                ));
            };
            let (message, named) = (Message { text, images }, self.machine_named());
            return match (thread, harness) {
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
        let mut target = self.target(&call, thread, harness).await?;
        let author = call.participant();
        if settings.is_some() {
            rules::message::may_choose(author)?;
        }
        // A new Task has no message to answer, and no Copy is made for it.
        if let (Target::New(..), Some(_)) = (&target, replies) {
            return Err(Refusal::invalid(queue::NOT_A_REPLY));
        }
        let written = rules::message::written_from(author, written);
        let message = Message { text, images };
        let fence = call.project().environment().fence();
        let project = call.project().clone();
        let starts_arc = arc.is_some();
        if let Target::New(.., starts) = &mut target {
            *starts = arc.map(|arc| Box::new((arc, project.clone())));
        }
        let made = task_copies::make(&call, &mut target, copy, &message.text).await?;
        let sent = call
            .command(move |tx| {
                // An Agent writes from its Thread, which waits for the answer.
                let by = match author {
                    Participant::Agent(agent) => Some(talk::By::of(tx, agent, Opener::Asked)?),
                    Participant::Person(_) | Participant::Machine(_) => None,
                };
                let links = queue::Links {
                    replies,
                    discusses,
                    draft,
                    ..Default::default()
                };
                let how = (settings, steer, links);
                let sent = send(tx, author, target, message, how, by, &fence)?;
                if let (Some(item), Some(written)) = (sent.item, &written) {
                    store::keep_written_from(tx.sql(), item, written)?;
                }
                Ok(sent)
            })
            .await;
        // What a fact wakes is read again for the next.
        if starts_arc && sent.is_ok() {
            self.arcs.forget();
        }
        task_copies::settle(&project, made, sent.as_ref()).await;
        sent
    }

    async fn edit(&self, call: Call, Edit { turn, text }: Edit) -> Result<(), Refusal> {
        let author = call.participant();
        call.command(move |tx| queue::edit(tx, author, turn, text))
            .await
    }

    async fn withdraw(&self, call: Call, OneTurn { turn }: OneTurn) -> Result<(), Refusal> {
        let author = call.participant();
        call.command(move |tx| queue::withdraw(tx, author, turn))
            .await
    }

    async fn steer(&self, call: Call, OneTurn { turn }: OneTurn) -> Result<(), Refusal> {
        let author = call.participant();
        call.command(move |tx| queue::send_now(tx, author, turn))
            .await
    }

    async fn resume(&self, call: Call, OneThread { thread }: OneThread) -> Result<(), Refusal> {
        let author = call.participant();
        call.command(move |tx| {
            store::thread(tx.sql(), thread)?
                .ok_or_else(|| Refusal::not_found("There is no such Task."))?;
            marks::open(tx.sql(), thread)?;
            writer::resume(tx, author, thread)
        })
        .await
    }

    async fn configure(
        &self,
        call: Call,
        Configure { thread, settings }: Configure,
    ) -> Result<(), Refusal> {
        let author = call.participant();
        let fence = call.project().environment().fence();
        call.command(move |tx| {
            store::thread(tx.sql(), thread)?
                .ok_or_else(|| Refusal::not_found("There is no such Task."))?;
            full_access::configure(tx, author, thread, settings, &fence, None)
        })
        .await
    }

    async fn stop(&self, call: Call, OneTurn { turn }: OneTurn) -> Result<(), Refusal> {
        let author = call.participant();
        call.command(move |tx| stop(tx, author, turn)).await
    }

    async fn fork(&self, call: Call, OneTurn { turn }: OneTurn) -> Result<Forked, Refusal> {
        let author = call.participant();
        call.command(move |tx| {
            let forked = fork(tx, author, turn)?;
            divider::forked(tx.sql(), forked.thread)?;
            Ok(forked)
        })
        .await
    }

    async fn side_chat(
        &self,
        call: Call,
        OneThread { thread }: OneThread,
    ) -> Result<Forked, Refusal> {
        let author = call.participant();
        call.command(move |tx| {
            marks::open(tx.sql(), thread)?;
            rewinding::side_chat(tx, author, thread)
        })
        .await
    }

    async fn rewind(&self, call: Call, OneTurn { turn }: OneTurn) -> Result<(), Refusal> {
        let author = call.participant();
        call.command(move |tx| {
            let thread = rewind(tx, author, turn)?;
            marks::open(tx.sql(), thread)?;
            divider::rewound(tx.sql(), thread)?;
            marks::rewound(thread, tx.sql())
        })
        .await
    }

    async fn may_rewind(&self, call: Call, OneTurn { turn }: OneTurn) -> Result<(), Refusal> {
        // Asked before its files go back: a closed Task is not cut back.
        let may = move |sql: &_| marks::open(sql, rewinds_to(sql, turn)?.0);
        call.project().read(may).await?;
        Ok(())
    }

    async fn retry(&self, call: Call, OneTurn { turn }: OneTurn) -> Result<Option<Sent>, Refusal> {
        let author = call.participant();
        call.command(move |tx| retry(tx, author, turn)).await
    }

    async fn answer(&self, call: Call, params: questions::Answer) -> Result<(), Refusal> {
        let questions::Answer {
            item,
            choice,
            values,
            post: _,
        } = params;
        let author = call.participant();
        let here = call.project().id();
        let (live, harnesses) = (self.live.clone(), self.harnesses.clone());
        call.command(move |tx| {
            let answered = questions::answer(tx, &live, author, item, choice.clone(), values)?;
            // The engine's own: an Agent's ask (ADR 0191), a move's (#2866)
            // and a held message's (ADR 0166).
            own_asks::decided(tx, author, item, &answered)?;
            points::tell(tx, here, item)?;
            switch_asks::decided(tx, &harnesses, author, item, answered)?;
            held::decided(tx, item, &choice)
        })
        .await
    }

    async fn post(&self, _: Call, _: PostAgain) -> Result<(), Refusal> {
        Err(Refusal::invalid(
            "Banda no longer posts an answer on its page.",
        ))
    }

    async fn upload(&self, call: Call, ask: Upload) -> Result<Issued, Refusal> {
        upload::ticket(&self.bytes, &call, ask).await
    }

    async fn attach(
        &self,
        call: Call,
        Attach {
            mime,
            data,
            bytes,
            name,
        }: Attach,
    ) -> Result<Image, Refusal> {
        // Refused before bytes sent up are taken, so they are not lost.
        rules::message::may_carry_kind(&mime)?;
        let (image, bytes) = match upload::sent(&self.bytes, &call, data, bytes).await? {
            Came::Up(bytes) => images::prepared(mime, bytes, name)?,
            Came::Base64(data) => images::prepare(mime, &data, name)?,
        };
        let project = call.project();
        let images = Images::of(project.data());
        // The file first: a row never names bytes that are not
        // there. A file left without a row goes with the sweep.
        images.keep(image.id, bytes).await.map_err(Error::from)?;
        let author = call.participant();
        let kept = call
            .command(move |tx| {
                store::attach_image(tx.sql(), &image, author, tx.now())?;
                Ok(image)
            })
            .await;
        tokio::spawn(images::sweep(project.clone(), images));
        kept
    }

    async fn keep(&self, call: Call, ask: kept::Keep) -> Result<kept::Kept, Refusal> {
        self.bytes.keep(call, ask).await
    }

    async fn image(&self, call: Call, asked: OneImage) -> Result<ImageData, Refusal> {
        let (OneImage { image, token }, project) = (asked, call.project());
        let gone = || Refusal::not_found("There is no such image.");
        let mime = project.read(move |sql| store::image_kind(sql, image));
        let mime = mime.await?.ok_or_else(gone)?;
        let images = Images::of(project.data());
        if let Some(kind) = rules::message::image_kind_of(&mime).filter(|_| token == Some(true)) {
            return upload::down(&self.bytes, &call, images.path(image), kind).await;
        }
        let bytes = images.read(image).await.map_err(|_| gone())?;
        Ok(ImageData {
            mime,
            data: Some(BASE64.encode(bytes)),
            token: None,
        })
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

    async fn later(&self, call: Call, ask: LaterAsk) -> Result<(), Refusal> {
        let caller = marks::caller(&call);
        call.command(move |tx| laters::later(tx, caller, ask)).await
    }

    async fn wake(&self, call: Call, WakeAsk { thread }: WakeAsk) -> Result<(), Refusal> {
        let caller = marks::caller(&call);
        call.command(move |tx| laters::wake(tx, caller, thread))
            .await
    }

    async fn watched(
        &self,
        call: Call,
        watched: elsewhere::Watched,
    ) -> Result<elsewhere::Watching, Refusal> {
        elsewhere::watched(call, watched).await
    }

    async fn said(&self, call: Call, said: sent::Noticed) -> Result<(), Refusal> {
        sent::said(call, said).await
    }

    async fn ended(&self, call: Call, ended: elsewhere::Ended) -> Result<(), Refusal> {
        elsewhere::ended(call, ended).await
    }

    async fn wait(&self, call: Call, wait: WaitAsk) -> Result<Waiting, Refusal> {
        let Participant::Agent(agent) = call.participant() else {
            return Err(Refusal::invalid(
                "An Agent waits for a Task: its Person sees it in the list.",
            ));
        };
        match wait.asked(banda_kernel::now_ms())? {
            Asked::Task(project, thread, to) => {
                talk::wait(&call, agent, (project, thread, to)).await
            }
            Asked::Time(time) => waits::timed(&call, agent, time).await,
            Asked::On(on, to) => waits::worded(&call, agent, on, to).await,
            Asked::Read => waits::read(&call, agent).await,
        }
    }

    async fn archive(&self, call: Call, ask: ArchiveAsk) -> Result<(), Refusal> {
        // The kernel lets an Agent through only in a trusted Project.
        let caller = marks::caller(&call);
        let command = call.command_id()?;
        let (project, thread, close) = (call.project().id(), ask.thread, ask.close);
        call.command(move |tx| rings::archive(tx, caller, ask, command))
            .await?;
        // Closed, its session goes until it is reopened (#3425).
        if close {
            self.live.forget_thread(project, thread).await;
        }
        Ok(())
    }

    async fn unarchive(&self, call: Call, ask: ArchiveAsk) -> Result<(), Refusal> {
        let caller = marks::caller(&call);
        call.command(move |tx| marks::unarchive(tx, caller, ask))
            .await
    }

    async fn stop_waiting(&self, call: Call, ask: OneThread) -> Result<(), Refusal> {
        let author = call.participant();
        call.command(move |tx| waits::stop_waiting(tx, author, ask.thread))
            .await
    }

    async fn pin(&self, call: Call, ask: PinAsk) -> Result<(), Refusal> {
        let caller = marks::caller(&call); // an Agent's, in a trusted Project only
        call.command(move |tx| marks::pin(tx, caller, ask)).await
    }

    async fn delete(&self, call: Call, ask: DeleteThread) -> Result<(), Refusal> {
        let DeleteThread { thread, lose } = ask;
        // The kernel lets an Agent through only in a trusted Project
        // (ADR 0162).
        let author = call.participant();
        // Not while it moves to another Project, nor moves as it goes.
        let _held = (self.live.hold(thread, Hold::Deleting)).map_err(Hold::refused)?;
        let (copy, sides) = call
            .command(move |tx| deleting::delete(tx, author, thread))
            .await?;
        // Its side chats' sessions close before its Copy goes.
        let copy = copy.map(|name| deleting::Leaves { name, lose });
        deleting::let_go(&self.live, call.project(), (thread, sides), copy);
        Ok(())
    }

    async fn rename(&self, call: Call, Rename { thread, title }: Rename) -> Result<(), Refusal> {
        let author = call.participant();
        call.command(move |tx| titles::rename(tx, author, thread, title))
            .await
    }

    async fn react(&self, call: Call, ask: reactions::React) -> Result<(), Refusal> {
        let author = call.participant();
        call.command(move |tx| reactions::react(tx, author, ask))
            .await
    }

    async fn wake_arc(&self, call: Call, wake: wakes::ArcWake) -> Result<(), Refusal> {
        wakes::wake(call, wake, self.arc()).await
    }

    async fn warn_arc(&self, call: Call, near: wakes::limits::ArcWarning) -> Result<(), Refusal> {
        wakes::wake(call, near, self.arc()).await
    }

    async fn arcs(&self, call: Call, _: Nothing) -> Result<Vec<model::ArcOf>, Refusal> {
        wakes::answer(&call).await
    }

    async fn at_turn(&self, call: Call, _: Nothing) -> Result<Vec<wakes::AtTurn>, Refusal> {
        wakes::at_turn(&call, &self.arcs, self.holds()).await
    }

    async fn make_arc(&self, call: Call, ask: arcs::MakeArc) -> Result<(), Refusal> {
        let (author, trusted, task) = (call.participant(), call.project().trusted(), ask.task);
        // A Person makes an Arc with `Trust`; an Agent as `arcs::make` says.
        if let Participant::Person(_) = author {
            call.allowed(Right::Trust).await?;
        }
        let data = call.project().data().to_owned();
        // An Arc made now is not told of what stood before it.
        let make = move |tx: &mut Tx<'_>| match arcs::make(tx, author, trusted, ask)? {
            arcs::Changed::Became => {
                wakes::made(tx, task).and_then(|()| memory::became(tx, author, task, &data))
            }
            arcs::Changed::TurnedBack => memory::turned_back(tx, author, task),
            arcs::Changed::Not => Ok(()),
        };
        call.command(make).await?;
        // What a fact wakes is read again for the next.
        self.arcs.forget();
        Ok(())
    }

    async fn switch(&self, call: Call, Switch { thread, harness }: Switch) -> Result<(), Refusal> {
        let author = switching::by_person(call.participant())?;

        let was = (call.project())
            .read(move |sql| store::thread(sql, thread))
            .await?
            .ok_or_else(|| Refusal::not_found("There is no such Task."))?
            .harness;
        // What it takes on there, from the entry's start, which refuses
        // one that is not on.
        let (start, to) = (self.new_start(&harness)?, self.harness(&harness)?);
        let fence = call.project().environment().fence();
        let arriving = switching::Arriving::of(&self.harnesses, &was, &harness, start, fence);
        call.command(move |tx| switching::switch(tx, author, thread, was, &to, arriving.as_ref()))
            .await
    }

    async fn ask_switch(&self, call: Call, ask: switch_asks::AskSwitch) -> Result<String, Refusal> {
        let (author, harnesses) = (call.participant(), self.harnesses.clone());
        let to = self.harness(&ask.harness)?;
        call.command(move |tx| switch_asks::ask(tx, &harnesses, author, &to, ask))
            .await?;
        Ok(switch_asks::ASKED.to_owned())
    }

    async fn ask(&self, call: Call, ask: own_asks::AskPerson) -> Result<String, Refusal> {
        let author = call.participant();
        call.command(move |tx| own_asks::ask(tx, author, ask)).await
    }

    async fn unask(&self, call: Call, unask: own_asks::Unask) -> Result<String, Refusal> {
        let author = call.participant();
        (call.command(move |tx| own_asks::unask(tx, author, unask))).await
    }

    async fn go_on(
        &self,
        call: Call,
        GoOn { turn, harness }: GoOn,
    ) -> Result<Option<Sent>, Refusal> {
        let (author, by) = marks::caller(&call);
        let author = switching::by_person(author)?;
        let (start, to) = (self.new_start(&harness)?, self.harness(&harness)?);
        let fence = call.project().environment().fence();
        let harnesses = self.harnesses.clone();
        call.command(move |tx| {
            let found = turn_of(tx, turn)?;
            let thread = found.thread;
            let turns = store::turns(tx.sql(), thread)?;
            // A stale card must neither wake nor move a Thread whose
            // stopped turn has already gone on.
            if !rules::retry(&turns, turn, found.opener.by_notice())? {
                return Ok(None);
            }
            let was = (store::thread(tx.sql(), thread)?)
                .ok_or_else(|| Refusal::not_found("There is no such Task."))?
                .harness;
            laters::wake(tx, (author, by), Some(thread))?;
            let arriving = switching::Arriving::of(&harnesses, &was, &harness, start, fence);
            switching::switch(tx, author, thread, was, &to, arriving.as_ref())?;
            retry(tx, author, turn)
        })
        .await
    }

    async fn move_task(&self, call: Call, ask: MoveThread) -> Result<(), Refusal> {
        to_project::move_task(&self.live, &call, ask).await
    }

    async fn pack_task(
        &self,
        call: Call,
        OneThread { thread }: OneThread,
    ) -> Result<Packed, Refusal> {
        to_machine::pack(&self.live, &self.harnesses, &call, thread).await
    }

    async fn packed(&self, call: Call, ask: PieceAsk) -> Result<Piece, Refusal> {
        to_machine::packed(&call, ask).await
    }

    async fn take_piece(&self, call: Call, ask: TakePiece) -> Result<(), Refusal> {
        to_machine::take_piece(&call, ask).await
    }

    async fn unpack_task(&self, call: Call, ask: Unpack) -> Result<Unpacked, Refusal> {
        to_machine::unpack(&self.live, &self.harnesses, &call, ask).await
    }

    async fn leave_task(&self, call: Call, ask: Leave) -> Result<(), Refusal> {
        to_machine::leave(&self.live, &call, ask).await
    }

    async fn give_back(&self, call: Call, ask: OneMove) -> Result<(), Refusal> {
        to_machine::give_back(&self.live, &call, ask).await
    }

    async fn move_to(&self, call: Call, ask: MoveTo) -> Result<(), Refusal> {
        moving::ask(&self.moves, &call, ask).await
    }

    async fn may_move_here(
        &self,
        call: Call,
        OneThread { thread }: OneThread,
    ) -> Result<(), Refusal> {
        let found = call.project().read(move |sql| store::thread(sql, thread));
        let found = found
            .await?
            .ok_or_else(|| Refusal::not_found("There is no such Task."))?;
        rules::to_project::moves_here(found.copy.as_deref())
    }

    async fn cancel_move(
        &self,
        call: Call,
        OneThread { thread }: OneThread,
    ) -> Result<(), Refusal> {
        moving::cancel(&self.moves, &call, thread).await
    }

    async fn moving(&self, call: Call, _: Nothing) -> Result<banda_kernel::Stream, Refusal> {
        Ok(self.moves.moving(call.project().id()))
    }

    async fn keeps(&self, call: Call, _: Nothing) -> Result<Keeps, Refusal> {
        to_machine::keeps(&call).await
    }

    async fn moved_on(&self, call: Call, ask: MovedOn) -> Result<Option<Sent>, Refusal> {
        let MovedOn { id, text } = ask;
        let thread = to_machine::brought(&call, &id).await?;
        let Some(text) = text else {
            let author = call.participant();
            let goes_on = call.command(move |tx| writer::arrived(tx, author, thread));
            return goes_on.await.map(|()| None);
        };
        // Words come only where they did not land with the Task, from an
        // engine before #4779 (grace: drop once every machine runs a
        // Stable that lands them). They let the queue go themselves,
        // before they wait in it (`queue::post`): in one write, so a stop
        // loses neither.
        let send = serde_json::json!({ "thread": thread, "text": text });
        let send = serde_json::from_value(send).map_err(|_| Refusal::internal())?;
        self.send(call, send).await.map(Some)
    }

    async fn suggest_title(
        &self,
        call: Call,
        OneThread { thread }: OneThread,
    ) -> Result<String, Refusal> {
        self.title_for(call.project(), thread).await
    }

    async fn answer_issue(&self, call: Call, answer: AnswerIssue) -> Result<(), Refusal> {
        let author = call.participant();
        call.command(move |tx| issues::answer(tx, author, answer))
            .await
    }

    async fn show_visual(&self, call: Call, params: ShowVisual) -> Result<String, Refusal> {
        let ShowVisual {
            html,
            title,
            height,
        } = params;
        let Participant::Agent(agent) = call.participant() else {
            return Err(Refusal::forbidden(
                "Only a Task's Agent shows a Visual, in its own Task.",
            ));
        };
        let (title, asked) = visuals::may_show(&html, &title, height)?;
        let Inlined { html, unread } = visuals::inlined(html).await.map_err(Error::from)?;
        if !unread.is_empty() {
            return Err(Refusal::invalid(format!(
                "These images did not go into the page: {}.",
                unread.join("; ")
            )));
        }
        // The page is laid out at each width the Thread may be, so its
        // frame is as tall as it will be before it loads: by the machine's
        // browser, where it is set up. Where it is not, or with none in a
        // few seconds, the frame takes the Agent's height, or with none
        // the lowest, and grows to fit the page as it loads: a hint holds
        // no show up for long, and sets nothing up.
        let dressed = visual_page::dressed(&html);
        let fitting = Fitting {
            html: &dressed,
            widths: &visuals::FIT_WIDTHS,
        };
        let heights: Vec<Fit> = (self.lays)
            .ask("heights", &fitting, FITTING, None)
            .await
            .inspect_err(|refusal| tracing::debug!(%refusal.message, "no heights for a Visual"))
            .unwrap_or_default();
        let height = asked.unwrap_or_else(|| visuals::height_at(&heights, visuals::WIDTH));
        let visual = VisualId::new();
        let project = call.project();
        let visuals = Visuals::of(project.data());
        // The file first: an item never names a page that is not there.
        visuals.keep(visual, html).await.map_err(Error::from)?;
        let shown = call
            .command(move |tx| visuals::show(tx, agent, visual, title, height, heights))
            .await;
        if shown.is_err() {
            visuals.forget(visual).await;
        }
        tokio::spawn(visuals::sweep_unnamed(project.clone(), visuals));
        shown.map(|()| SHOWN.to_owned())
    }

    async fn preview_visual(
        &self,
        call: Call,
        params: PreviewVisual,
    ) -> Result<Previewed, Refusal> {
        let PreviewVisual {
            html,
            width,
            appearance,
        } = params;
        visuals::may_lay_out(&html)?;
        let Inlined { html, unread } = visuals::inlined(html).await.map_err(Error::from)?;
        let width = width
            .unwrap_or(visuals::WIDTH)
            .clamp(visuals::NARROWEST, visuals::WIDEST);
        let dressed = visual_page::dressed(&html);
        let asked = LayOut {
            html: &dressed,
            width,
            appearance,
        };
        let mut previewed: Previewed = (self.lays)
            .ask("lay_out", &asked, LAYING_OUT, Some(call))
            .await?;
        previewed.unread_images = unread;
        Ok(previewed)
    }

    async fn visual(
        &self,
        call: Call,
        OneVisual { visual }: OneVisual,
    ) -> Result<VisualPage, Refusal> {
        let html = Visuals::of(call.project().data())
            .read(visual)
            .await
            .map_err(|_| Refusal::not_found("There is no such Visual."))?;
        Ok(VisualPage { html })
    }

    async fn visual_link(
        &self,
        call: Call,
        LinkVisual { visual, dressed }: LinkVisual,
    ) -> Result<VisualLink, Refusal> {
        let path = Visuals::of(call.project().data()).path(visual);
        let dressed = dressed == Some(true);
        let dress = dressed.then(|| banda_bytes::Dress {
            put: visual_page::dressed,
            policy: visual_page::dressed_policy(),
        });
        let issued = self.bytes.page(&call, path, dress).await;
        let issued = issued.map_err(|refusal| match refusal.code {
            banda_kernel::Code::NotFound => Refusal::not_found("There is no such Visual."),
            _ => refusal,
        })?;
        Ok(VisualLink {
            token: issued.token,
            until: issued.until,
            dressed,
        })
    }
}

#[async_trait::async_trait]
impl Module for Agents {
    fn name(&self) -> &'static str {
        "agents"
    }

    fn manifest(&self) -> &'static str {
        include_str!("../../app.toml")
    }

    fn migrations(&self) -> &'static [&'static str] {
        store::MIGRATIONS
    }

    fn right(&self, method: &str) -> Option<Right> {
        Self::method_right(method)
    }

    fn kind(&self, method: &str) -> Option<Kind> {
        Self::method_kind(method)
    }

    fn guests_reach(&self, method: &str) -> bool {
        Self::method_guests(method)
    }

    fn arrives(&self, method: &str) -> banda_kernel::Arrives {
        let how = FROM_PROJECTS.iter().find(|(name, _)| *name == method);
        how.map_or(banda_kernel::Arrives::Not, |(_, how)| *how)
    }

    /// A title waits for a Harness's model to write it.
    fn runs_on(&self, method: &str) -> bool {
        method == "suggest_title"
    }

    fn tools(&self) -> Vec<Tool> {
        Self::method_tools(self.name())
    }

    async fn call(&self, call: Call, method: &str, params: Value) -> Result<Value, Refusal> {
        self.dispatch(call, method, params).await
    }

    async fn stream(
        &self,
        call: Call,
        method: &str,
        params: Value,
    ) -> Result<banda_kernel::Stream, Refusal> {
        self.dispatch_stream(call, method, params).await
    }

    async fn run(&self, project: ModuleProject, effect: Effect) -> Outcome {
        match effect.kind.as_str() {
            effects::START => effects::start(&self.live, &self.harnesses, project, &effect).await,
            effects::STOP => effects::stop(&self.live, project, &effect).await,
            questions::REPLY => questions::reply(&self.live, &effect),
            effects::STEER => effects::steer(&self.live, &self.harnesses, project, &effect).await,
            titles::AUTO => self.auto_title(project, &effect).await,
            moving::MOVE => moving::run(&self.moves, &self.carries, project, &effect).await,
            moving::OVER => moving::run_over(&self.live, &self.carries, project, &effect).await,
            moving::BACK => moving::run_back(&self.carries, project, &effect).await,
            elsewhere::ANSWER => elsewhere::carry(project, &effect, self.machine_named()).await,
            elsewhere::ANSWER_ON => elsewhere::carry_on(project, &effect).await,
            elsewhere::ENDED => elsewhere::carry_end(project, &effect).await,
            points::WATCH => points::carry_pointing(project, &effect, "pointer_watch").await,
            points::MOVED => points::carry_pointing(project, &effect, "pointed_moved").await,
            sent::SAID => sent::carry_said(project, &effect).await,
            wakes::WAKE | wakes::limits::WARN | wakes::CATCH_UP => {
                wakes::run(project, &effect, &self.arcs, self.arc(), self.holds()).await
            }
            arcs::ELECT => arcs::elect(project, &effect).await,
            memory::LOG => memory::carry(project, &effect).await,
            queued::ASK => queued::carry(project, &effect).await,
            other => Outcome::Fail(format!("agents runs no effect of kind {other}")),
        }
    }

    /// From now on, a Project lets go of its hosts of a Harness whose
    /// account changed (ADR 0040, decision 4).
    async fn opened(&self, project: ModuleProject) -> Result<(), Error> {
        self.moves.opened(&project).await?;
        queue::follow_drains(&project, &self.working);
        // Once for a Project, as the engine starts: nothing of this run
        // is in its way then.
        if self.swept.lock().unwrap().insert(project.id()) {
            tokio::spawn(deleting::sweep_copies(project.clone()));
        }
        let (agents, draining) = (old_agents::read(project.data()), self.working.draining());
        let owner = effects::banda(&project);
        project
            .write(move |tx| {
                marks::moved_in(tx.sql(), owner)?; // Before anything writes a mark (#3425).
                queue::drained(tx, draining)?; // A drain an ended engine left goes first.
                store::fill_harnesses(tx.sql(), &agents)?;
                between::cut_short(tx)?;
                lanes::lost(tx)?;
                crews::lost(tx)
            })
            .await?;
        let harnesses = self.harnesses.clone();
        project
            .write(move |tx| retirements::quiet(tx, &harnesses))
            .await?;
        if let Some(heard) = project
            .listen_to_machine("removed-accounts", project.hears("removed-accounts")?)
            .await?
        {
            tokio::spawn(retirements::follow(heard, self.harnesses.clone(), true));
        }
        let ended = project.listen("removed-accounts-turns", retirements::ended());
        tokio::spawn(retirements::follow(
            ended.await?,
            self.harnesses.clone(),
            false,
        ));
        // What git did from a Thread's card and the tabs its Person lent
        // it, its Agent reads next; what a Task waits on, its Agent is
        // told. Each once.
        for (name, waits) in notices::HEARD {
            let heard = project.listen(name, project.hears(name)?).await?;
            tokio::spawn(notices::follow(heard, waits));
        }
        // What an App asks the Person in a Thread, and what it says once
        // they answered.
        let heard = project.listen(asks::HEARD, project.hears(asks::HEARD)?);
        tokio::spawn(asks::follow(heard.await?));
        // A put-off Thread's failed turn goes on as its time comes.
        let heard = project.listen(time_comes::LISTENER, time_comes::put_off());
        tokio::spawn(time_comes::watch(heard.await?));
        // Where each Task stands is said as it moves (ADR 0169).
        let heard = project.listen(standing::LISTENER, standing::moves());
        tokio::spawn(standing::watch(heard.await?, self.config.clone()));
        wakes::start(&project, self.arcs.clone(), self.config.clone()).await?;
        // A pointer of another machine hears as its Question moves (#4096).
        let heard = project.listen(points::LISTENER, points::moves());
        tokio::spawn(points::moved(heard.await?));
        // A Person's main Arc is elected (ADR 0187).
        if project.trusted() {
            project.write(|tx| arcs::elect_later(tx, true)).await?;
        }
        let filter = project.hears(Live::ACCOUNTS)?;
        if let Some(heard) = project.listen_to_machine(Live::ACCOUNTS, filter).await? {
            let live = self.live.clone();
            tokio::spawn(live.let_go_as_accounts_change(project.id(), heard));
        }
        effects::ran::say(&project, &self.harnesses).await?;
        // The messages from before the message index join it meanwhile.
        tokio::spawn(search::backfill(project.downgrade()));
        // A main Arc here meets one another machine elected apart (#3206).
        tokio::spawn(arcs::read_on(project.downgrade(), self.reads_on));
        Ok(())
    }

    async fn can_move(&self, project: ModuleProject) -> Result<(), Refusal> {
        if project.read(store::any_ongoing).await? {
            return Err(Refusal::conflict(
                "A Turn is running or queued in this Project. Stop it before moving the folder.",
            ));
        }
        if project.read(store::any_lane_at_work).await? {
            return Err(Refusal::conflict(
                "A sub-agent still works in this Project.",
            ));
        }
        Ok(())
    }

    async fn moving(&self, project: ModuleProject) {
        self.live.close(project.id()).await;
    }

    /// Its Harness processes go, and the next turn's reads the Project's
    /// trust as it is now (ADR 0083, decision 5).
    async fn trust_changed(&self, project: ModuleProject) {
        self.live.let_go(project.id());
    }

    async fn closing(&self, project: ModuleProject) {
        self.live.close(project.id()).await;
    }

    /// Every effect of this module dies with the Harness's process.
    fn on_restart(&self, kind: &str) -> OnRestart {
        match kind {
            // A move cut short is carried again from the start, as ADR
            // 0116 lets one be (ADR 0125, decision 2).
            moving::MOVE | moving::OVER | moving::BACK => OnRestart::Replay,
            // Carried again, it arrives once: its command's receipt there
            // answers.
            kind if elsewhere::CARRIED.contains(&kind) => OnRestart::Replay,
            _ => OnRestart::Abandon,
        }
    }

    /// What goes to another Project's Task waits for its machine (ADR
    /// 0166, decision 6), a minute apart at most.
    fn retry(&self, kind: &str) -> Retry {
        let to_a_task =
            |within| Retry::within(within).waiting(Duration::from_secs(1), Duration::from_secs(60));
        match kind {
            moving::OVER | queued::ASK => to_a_task(elsewhere::WAITS_FOR),
            kind if elsewhere::CARRIED.contains(&kind) => to_a_task(elsewhere::CARRIED_WITHIN),
            moving::BACK => Retry::within(moving::BACK_WITHIN)
                .waiting(Duration::from_secs(1), Duration::from_secs(5 * 60)),
            wakes::CATCH_UP => wakes::CATCH_UP_WAITS,
            arcs::ELECT => arcs::ELECT_WAITS,
            _ => Retry::default(),
        }
    }

    fn settle(&self, tx: &mut Tx<'_>, effect: &Effect, settled: &Settled) -> Result<(), Error> {
        match effect.kind.as_str() {
            moving::MOVE => moving::settle(&self.moves, tx, effect, settled),
            // A Task that left waits where it is now for its Person.
            moving::OVER => {
                tracing::warn!(ask = effect.key, why = ?settled, "the last word of a move was not heard");
                Ok(())
            }
            moving::BACK => moving::settle_back(tx, effect, settled),
            queued::ASK => queued::settle(tx, effect, settled),
            // An answer that never reached the Harness closes its Question.
            questions::REPLY => questions::abandoned(tx, effect),
            _ => effects::settle(tx, effect, settled),
        }
    }
}

/// The bytes of `data`, which a call sends in base64, of `what`.
fn decoded(data: &str, what: &str) -> Result<Vec<u8>, Refusal> {
    BASE64
        .decode(data.as_bytes())
        .map_err(|_| Refusal::invalid(format!("The {what}'s bytes are not base64.")))
}
