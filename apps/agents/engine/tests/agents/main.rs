//! The agents module through the kernel's interface, with the fake agent
//! from `tools/fake-agent` as the Harness: a real process speaking ACP.

use banda_agents::model::{
    Body, Choice, Crew, CrewState, CrewView, Exit, Failure, Item, ItemId, Mode, Now, Offer,
    OptionValue, QuestionState, SentTo, Settings, StepState, Subagent, SubagentId, SubagentState,
    SubagentView, TaskKind, ThreadList, ThreadView, ToolContent, ToolKind, ToolStatus, TurnId,
    TurnState, Wake,
};
use banda_agents::{Agents, Pipe, chosen_modes};
use banda_environments::{Asks, Local, Recorded};
use banda_harnesses::model::AccountStop;
use banda_harnesses::{Cli, Harness, Harnesses, HarnessesModule, Secrets, account_changed};
use banda_kernel::{
    AgentId, Caller, Code, CommandId, EventFilter, Fence, FenceLayer, FenceWhy, Holes, Kernel,
    Module as _, Participant, PersonId, ProjectId, Retry, Working,
};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::SeqCst};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

#[path = "../../../../../kernel/tests/roles/mod.rs"]
mod roles;
// A client's socket and its frames, as the kernel's tests have them.
#[path = "../../../../../kernel/tests/common/mod.rs"]
mod socket;

mod accounts;
mod agent_tools;
mod archive;
mod arcs;
mod arcs_between_machines;
mod arcs_put_off;
mod arcs_reading;
mod between_machines;
mod between_tasks;
mod by_itself;
mod calls;
mod clears;
#[cfg(unix)]
mod clis;
mod copies;
mod crews;
mod decisions;
mod doing;
mod entries;
mod equal_arcs;
mod forks;
mod handing;
mod held;
mod images;
mod lanes;
mod later;
mod limited;
mod messages;
mod moved_projects;
mod moves;
mod moves_between_machines;
mod no_project;
mod notices;
mod older_tasks;
mod programs;
mod questions;
mod queue;
mod remote_waits;
mod removals_that_fail;
mod removed_and_back;
mod removed_members;
mod replays;
mod restored;
mod road;
mod seen;
mod sessions;
mod settings;
mod short_runs;
mod side_chats;
mod standing;
mod streams;
mod sub_agents;
mod sub_agents_end;
mod titles;
mod turns;
mod waits;
mod whose_agents;
mod whose_answers;

#[cfg(unix)]
use clis::*;
use lanes::*;
use road::*;

/// A fact by its kind's string, at version 1, as a fake part writes
/// another part's: a test's own declaration ([`banda_kernel::Declared`]).
struct Raw<'a>(&'a str, &'a Value);

impl banda_kernel::Declared for Raw<'_> {
    fn declared(self) -> Result<(String, u32, Value), banda_kernel::Error> {
        Ok((self.0.to_owned(), 1, self.1.clone()))
    }
}

/// Builds the fake agent once, where cargo says it put it: a test's own
/// binary is no longer beside it since cargo 1.100's build directory.
fn fake_agent() -> PathBuf {
    static BUILT: OnceLock<PathBuf> = OnceLock::new();
    BUILT
        .get_or_init(|| {
            let built = std::process::Command::new(env!("CARGO"))
                .args([
                    "build",
                    "-q",
                    "-p",
                    "banda-fake-agent",
                    "--message-format=json-render-diagnostics",
                ])
                .output()
                .expect("cargo runs");
            let said = String::from_utf8_lossy(&built.stderr);
            assert!(built.status.success(), "the fake agent builds: {said}");
            String::from_utf8_lossy(&built.stdout)
                .lines()
                .filter_map(|line| serde_json::from_str::<Value>(line).ok())
                .filter(|message| message["target"]["name"] == "banda-fake-agent")
                .find_map(|message| message["executable"].as_str().map(PathBuf::from))
                .expect("cargo says where the fake agent is")
        })
        .clone()
}

/// Raises the soft limit on open files, as the engine does where it runs:
/// on 32 cores these tests hold more than 900, and a shell starts at 1024,
/// on macOS at 256 (#4807). To 10240, the most every Mac allows.
#[cfg(unix)]
fn open_files() {
    use rustix::process::{Resource, getrlimit, setrlimit};
    let mut limit = getrlimit(Resource::Nofile);
    let most = limit.maximum.unwrap_or(u64::MAX).min(10_240);
    if limit.current.is_some_and(|now| now < most) {
        limit.current = Some(most);
        setrlimit(Resource::Nofile, limit).unwrap();
    }
}

#[cfg(not(unix))]
fn open_files() {}

/// The fence as it holds whole.
fn holds() -> Fence {
    Fence::holds(vec![FenceLayer::Namespaces, FenceLayer::Landlock], false)
}

fn harnesses() -> Harnesses {
    harnesses_with(&[])
}

/// The fake agent as the only Harness, started with `env`.
fn harnesses_with(env: &[(&str, &str)]) -> Harnesses {
    Harnesses::new(vec![fake_with(env)])
}

/// The fake agent's Harness entry, started with `env`.
fn fake_with(env: &[(&str, &str)]) -> Harness {
    Harness {
        id: "fake".into(),
        name: "Fake".into(),
        short: None,
        command: fake_agent().display().to_string(),
        enabled: true,
        retired: None,
        login: None,
        named_at: None,
        args: Vec::new(),
        env: env
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect(),
        cli: None,
        of: None,
        kind: Default::default(),
        person: None,
        url: None,
        mark: None,
        icon: None,
        colour: None,
        shadows: None,
        carried: None,
        record: None,
        cwd: None,
        holes: Holes::default(),
        credentials: Default::default(),
    }
}

/// The fake agent's entry, its frames recorded in `recordings`.
fn recorded_fake(recordings: &Path) -> Harness {
    Harness {
        record: Some(recordings.to_owned()),
        ..fake_with(&[])
    }
}

/// The fake agent, its frames recorded in `recordings`, and another
/// Harness, Other.
fn fake_and_other(recordings: &Path) -> Harnesses {
    let other = Harness {
        id: "other".into(),
        name: "Other".into(),
        ..fake_with(&[])
    };
    Harnesses::new(vec![recorded_fake(recordings), other])
}

/// The frames the engine sent its Harness, as each process `recordings`
/// holds recorded them, the first first: its requests and notifications,
/// and its answers.
fn sent_lines(recordings: &Path) -> Vec<Value> {
    let Ok(files) = std::fs::read_dir(recordings) else {
        return Vec::new();
    };
    let mut files: Vec<PathBuf> = files.map(|file| file.unwrap().path()).collect();
    files.sort();
    let lines: Vec<Value> = (files.iter())
        .flat_map(|file| {
            let recorded = std::fs::read_to_string(file).unwrap();
            let lines: Vec<String> = recorded.lines().map(str::to_owned).collect();
            lines.into_iter()
        })
        .filter_map(|line| serde_json::from_str(&line).ok())
        .collect();
    (lines.into_iter())
        .filter(|line| line["to"] == "agent")
        .map(|mut line| line["frame"].take())
        .collect()
}

/// A module as the agents module hears its notices: `say { thread,
/// notice }` writes its fact, as git's `git.acted` when a step its card
/// asked for is done, or the browser's `browser.lent` when the Person lends
/// a Thread a tab. Any other method writes the fact of its name, as the
/// browser's `browser.asked`. The fact is about its `subject`, or else
/// its `thread`. The network is the machine's, as the engine's is: it says
/// `met` on the machine's log.
struct Telling(&'static str, &'static str);

#[async_trait::async_trait]
impl banda_kernel::Module for Telling {
    fn name(&self) -> &'static str {
        self.0
    }

    fn scope(&self) -> banda_kernel::Scope {
        match self.0 {
            "network" | "apps" => banda_kernel::Scope::Machine,
            _ => banda_kernel::Scope::Project,
        }
    }

    fn migrations(&self) -> &'static [&'static str] {
        &[]
    }

    fn right(&self, _: &str) -> Option<banda_kernel::Right> {
        Some(banda_kernel::Right::Write)
    }

    fn kind(&self, _: &str) -> Option<banda_kernel::Kind> {
        Some(banda_kernel::Kind::Command)
    }

    async fn call(
        &self,
        call: banda_kernel::Call,
        method: &str,
        told: Value,
    ) -> Result<Value, banda_kernel::Refusal> {
        let by = call.participant();
        let kind = match method {
            // What it says, or another kind of its own it names.
            "say" => told["kind"].as_str().unwrap_or(self.1).to_owned(),
            other => format!("{}.{other}", self.0),
        };
        call.command(move |tx| {
            let subject = told["subject"].as_str().or(told["thread"].as_str());
            tx.say(Raw(&kind, &told), subject, by)?;
            Ok(())
        })
        .await?;
        Ok(Value::Null)
    }
}

/// The last view a test read of each Thread or sub-agent, by its ID: how
/// many checkpoints it has, the Project it was read in and whose machine's
/// that is, the view, and where in that Project's log it stood.
type Last<V> = Mutex<BTreeMap<String, (usize, (ProjectId, PersonId), V, i64)>>;

/// The Tasks whose rows a test wrote past the engine, by ID: no facts lead
/// from the view read before that to the next.
static BY_HAND: Mutex<BTreeSet<String>> = Mutex::new(BTreeSet::new());

struct World {
    kernel: Arc<Kernel>,
    owner: PersonId,
    project: ProjectId,
    /// What a new Thread starts on.
    harness: String,
}

impl World {
    async fn open(root: &Path, owner: PersonId) -> Arc<Kernel> {
        World::open_with(root, owner, Agents::new(harnesses())).await
    }

    /// A kernel with the machine, its module `harnesses` on the same list
    /// as `agents`, `agents`, and git as it tells of its card.
    async fn open_with(root: &Path, owner: PersonId, agents: Agents) -> Arc<Kernel> {
        World::open_asked(root, owner, agents).await.0
    }

    /// As [`World::open_with`], and what its environment, the host's, is
    /// asked to start.
    async fn open_asked(root: &Path, owner: PersonId, agents: Agents) -> (Arc<Kernel>, Asks) {
        World::open_fenced(root, owner, agents, holds()).await
    }

    /// As [`World::open_asked`], its environment saying `fence` of the
    /// fence: these tests' own say it holds whole, as it does where Banda
    /// lets a new Thread start in Full access (ADR 0083).
    async fn open_fenced(
        root: &Path,
        owner: PersonId,
        agents: Agents,
        fence: Fence,
    ) -> (Arc<Kernel>, Asks) {
        World::open_beside(root, owner, agents, fence, |kernel| kernel).await
    }

    /// As [`World::open_fenced`], with what `more` puts beside.
    async fn open_beside(
        root: &Path,
        owner: PersonId,
        agents: Agents,
        fence: Fence,
        more: impl FnOnce(banda_kernel::KernelBuilder) -> banda_kernel::KernelBuilder,
    ) -> (Arc<Kernel>, Asks) {
        open_files();
        let environment = Recorded::new(Local).saying(fence);
        let asks = environment.asks();
        // A new Project is trusted unless its folder looks like another's
        // code, and that looks above it up to its repository's top. This is
        // the top here: what another program leaves in the shared temp
        // folder, as a `.git` and a `.mcp.json`, is not read (#3611).
        std::fs::create_dir_all(root.join(".git")).unwrap();
        let kernel = Kernel::builder(root, root.join(".data"), owner)
            .machine(root.join(".machine"))
            .environment(environment)
            .copier(Folders)
            .sealer(InTheClear)
            .starters(banda_agents::starters::Starters)
            .module(HarnessesModule::new(agents.harnesses()))
            .module(agents)
            .module(Telling("git", "git.acted"))
            .module(Telling("browser", "browser.lent"))
            .module(Telling("pulls", "checks.failed"))
            .module(Telling("network", "met"))
            .module(Telling("apps", "installed"));
        let kernel = more(kernel).open().await.unwrap();
        (kernel, asks)
    }

    async fn new(root: &Path) -> World {
        World::new_with(root, Agents::new(harnesses())).await
    }

    /// One whose Arcs are told of every news of a Task, a turn that
    /// ended well among it ([`tells_all`]).
    async fn told_all(root: &Path) -> World {
        let agents = Agents::new(harnesses()).config_in(tells_all(root));
        World::new_with(root, agents).await
    }

    /// A World whose Project is trusted, and where its Persons may keep
    /// GitHub tokens of their own.
    async fn with_secrets(root: &Path) -> (World, Secrets) {
        let secrets = Secrets::with_keyring("banda-test", root.join("secrets"), None);
        let list = harnesses();
        list.secrets_in(secrets.clone());
        let world = World::new_with(root, Agents::new(list)).await;
        let trust = json!({ "project": world.project, "trusted": true });
        let trusted = world.call_in(None, world.person(), "projects.trust", trust);
        trusted.await.unwrap();
        (world, secrets)
    }

    async fn new_with(root: &Path, agents: Agents) -> World {
        World::new_on(root, agents, "fake").await
    }

    /// A Project whose new Threads start on `harness`.
    async fn new_on(root: &Path, agents: Agents, harness: &str) -> World {
        let owner = PersonId::new();
        let kernel = World::open_with(root, owner, agents).await;
        World::in_a_project(kernel, owner, harness).await
    }

    /// A new Project of `kernel`, whose new Threads start on `harness`.
    async fn in_a_project(kernel: Arc<Kernel>, owner: PersonId, harness: &str) -> World {
        let person = Participant::Person(owner);
        let project = kernel
            .call(
                person,
                "projects.create",
                None,
                Some(CommandId::new()),
                json!({ "name": "Work" }),
            )
            .await
            .unwrap();
        let project: ProjectId = serde_json::from_value(project["id"].clone()).unwrap();
        World {
            kernel,
            owner,
            project,
            harness: harness.to_owned(),
        }
    }

    fn person(&self) -> Participant {
        Participant::Person(self.owner)
    }

    /// An Agent. What the kernel refuses an Agent, it refuses whichever
    /// Thread the Agent works in.
    fn agent(&self) -> Participant {
        Participant::Agent(AgentId::new())
    }

    async fn call(
        &self,
        who: Participant,
        method: &str,
        params: Value,
    ) -> Result<Value, banda_kernel::Refusal> {
        self.call_in(Some(self.project), who, method, params).await
    }

    /// Calls `method` in `project`, or on the machine.
    async fn call_in(
        &self,
        project: Option<ProjectId>,
        who: Participant,
        method: &str,
        params: Value,
    ) -> Result<Value, banda_kernel::Refusal> {
        let command = Some(CommandId::new());
        self.kernel
            .call(who, method, project, command, params)
            .await
    }

    /// `who` calls `method` by a pass that keeps it in the Project, as an
    /// Agent's Harness does: what its Person's trust there opens to it.
    async fn by_pass(
        &self,
        who: Participant,
        method: &str,
        params: Value,
    ) -> Result<Value, banda_kernel::Refusal> {
        let passed = Caller {
            only: Some(self.project),
            ..Caller::from(who)
        };
        let command = Some(CommandId::new());
        self.kernel
            .call(passed, method, Some(self.project), command, params)
            .await
    }

    async fn send(&self, thread: Option<&Value>, text: &str) -> Value {
        let mut params = json!({ "text": text });
        match thread {
            Some(thread) => params["thread"] = thread.clone(),
            None => params["harness"] = json!(self.harness),
        }
        self.call(self.person(), "agents.send", params)
            .await
            .unwrap()
    }

    async fn thread(&self, thread: &Value) -> ThreadView {
        let view = self
            .kernel
            .call(
                self.person(),
                "agents.task",
                Some(self.project),
                None,
                json!({ "thread": thread }),
            )
            .await
            .unwrap();
        let view: ThreadView = serde_json::from_value(view).unwrap();
        self.checkpoint(&view).await;
        self.lane_checkpoints(&view).await;
        view
    }

    /// With `BANDA_CHECKPOINTS` set, writes there each change a test reads
    /// of a Thread: the view it read before, the facts after that, and the
    /// view it reads now. The Pane's tests apply those facts to the first
    /// view and must get this one (ADR 0014, decision 3).
    async fn checkpoint(&self, view: &ThreadView) {
        static LAST: Last<ThreadView> = Mutex::new(BTreeMap::new());
        let Some(folder) = std::env::var_os("BANDA_CHECKPOINTS") else {
            return;
        };
        let thread = view.thread.id.to_string();
        self.write_checkpoint(&LAST, Path::new(&folder), &thread, &thread, view, view.at)
            .await;
    }

    /// With `BANDA_CHECKPOINTS` set, writes in its `lanes` folder each
    /// change a test's read of a Thread shows of its sub-agents, as
    /// [`World::checkpoint`] does for the Thread: a sub-agent's view as it
    /// read it before, its Thread's facts after that, and its view now
    /// (ADR 0103, decision 15).
    async fn lane_checkpoints(&self, view: &ThreadView) {
        static LAST: Last<SubagentView> = Mutex::new(BTreeMap::new());
        let Some(folder) = std::env::var_os("BANDA_CHECKPOINTS") else {
            return;
        };
        let folder = Path::new(&folder).join("lanes");
        for lane in &view.subagents {
            let params = json!({ "subagent": lane.id });
            // A rewind may have taken it since its Thread was read.
            let Ok(read) = self.call(self.person(), "agents.subagent", params).await else {
                continue;
            };
            let now: SubagentView = serde_json::from_value(read).unwrap();
            let thread = now.thread.to_string();
            self.write_checkpoint(&LAST, &folder, &lane.id.to_string(), &thread, &now, now.at)
                .await;
        }
    }

    /// Writes `<folder>/<id>-<n>.json` once `last` holds an earlier view of
    /// `id` than `now`, at `at`: that view, the facts of Thread `thread`
    /// after it, and `now`, which `last` keeps for the next. The first
    /// view of `id` is only kept.
    async fn write_checkpoint<V: serde::Serialize + Clone>(
        &self,
        last: &Last<V>,
        folder: &Path,
        id: &str,
        thread: &str,
        now: &V,
        at: i64,
    ) {
        let log = (self.project, self.owner);
        let (n, start, from) = {
            let mut last = last.lock().unwrap();
            let Some((n, read, before, from)) = last.get_mut(id) else {
                last.insert(id.to_owned(), (0, log, now.clone(), at));
                return;
            };
            // A Thread moved to another Project (ADR 0098) is read there
            // whole: its views here and there stand in two logs, and no
            // facts lead from one to the other. So on another machine, though
            // that Project has the same ID.
            if BY_HAND.lock().unwrap().remove(id) || *read != log {
                *read = log;
                *before = now.clone();
                *from = at;
                return;
            }
            if *from == at {
                return;
            }
            *n += 1;
            let start = std::mem::replace(before, now.clone());
            (*n, start, std::mem::replace(from, at))
        };
        let filter = EventFilter {
            module: Some("agents".to_owned()),
            subject: Some(thread.to_owned()),
            kinds: None,
        };
        let project = self.kernel.project(self.project).await.unwrap();
        let events: Vec<_> = project
            .events_after(from, filter, usize::MAX)
            .await
            .unwrap()
            .into_iter()
            .filter(|event| event.seq <= at)
            .collect();
        // Nor do this one's, where it went there and came back unread.
        if events.iter().any(|event| event.kind == "thread.arrived") {
            return;
        }
        // Nor those of a Task closed or reopened for everyone: what its
        // turns take then the window reads of its list (`writers.closed`).
        let shuts = |event: &banda_kernel::Event| {
            ["thread.archived", "thread.unarchived"].contains(&event.kind.as_str())
                && event.payload["person"].is_null()
        };
        if events.iter().any(shuts) {
            return;
        }
        let checkpoint = json!({ "start": start, "events": events, "end": now });
        std::fs::create_dir_all(folder).unwrap();
        let path = folder.join(format!("{id}-{n}.json"));
        std::fs::write(path, serde_json::to_vec(&checkpoint).unwrap()).unwrap();
    }

    async fn threads(&self) -> ThreadList {
        let list = self
            .kernel
            .call(
                self.person(),
                "agents.tasks",
                Some(self.project),
                None,
                json!({}),
            )
            .await
            .unwrap();
        serde_json::from_value(list).unwrap()
    }

    /// Waits up to a minute for the Thread to satisfy `check`: CI's
    /// Windows machines stand still for fifteen seconds at times (#3543).
    async fn until(&self, thread: &Value, check: impl Fn(&ThreadView) -> bool) -> ThreadView {
        self.until_within(Duration::from_secs(60), thread, check)
            .await
    }

    async fn until_within(
        &self,
        limit: Duration,
        thread: &Value,
        check: impl Fn(&ThreadView) -> bool,
    ) -> ThreadView {
        let tries = limit.as_millis() / 10;
        for _ in 0..tries {
            let view = self.thread(thread).await;
            if check(&view) {
                // The engine says where the Task stands after the change
                // that moved it (ADR 0169): the view is read again once it
                // did, so what a test reads next is at the same place in
                // the log.
                self.stands_said(thread).await;
                let settled = self.thread(thread).await;
                return if check(&settled) { settled } else { view };
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        panic!("the Task never got there: {:#?}", self.thread(thread).await);
    }

    /// Waits, for a second at most, until the engine said where `thread`
    /// stands as a list read now says it; at once for a Task not listed.
    async fn stands_said(&self, thread: &Value) {
        for _ in 0..100 {
            let threads = self.threads().await.threads;
            let listed = threads
                .into_iter()
                .find(|listed| json!(listed.thread.id) == *thread);
            let Some(listed) = listed else {
                return;
            };
            if said_to_stand(self, thread).await == json!(listed.stands) {
                return;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    }
}

fn state(view: &ThreadView, turn: &Value) -> Option<TurnState> {
    view.turns
        .iter()
        .find(|t| serde_json::to_value(t.id).unwrap() == *turn)
        .map(|t| t.state)
}

/// Who opened `turn`, and from which other Thread, as the module keeps it
/// in the Project's database: the window does not read it.
fn opened(root: &Path, turn: &Value) -> (String, Option<String>) {
    let sql = rusqlite::Connection::open(project_data(root).join("project.sqlite3")).unwrap();
    sql.query_row(
        "SELECT opener, from_thread FROM agents_turns WHERE id = ?1",
        [turn.as_str().unwrap()],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )
    .unwrap()
}

fn texts(view: &ThreadView) -> Vec<String> {
    entries(&view.items)
}

/// Each of `items` as a line: its kind, then what it says.
fn entries(items: &[Item]) -> Vec<String> {
    items
        .iter()
        .map(|item| match &item.body {
            Body::Message { text, images, .. } if images.is_empty() => format!("message: {text}"),
            Body::Message { text, images, .. } => {
                format!("message: {text} + {} image(s)", images.len())
            }
            Body::Thought { text } => format!("thought: {text}"),
            Body::Tool { title, status, .. } => format!("tool: {title} ({status:?})"),
            Body::Question { title, state, .. } => format!("question: {title} ({state:?})"),
            Body::Notice { text, .. } => format!("notice: {text}"),
            Body::Plan { steps } => format!("plan: {} steps", steps.len()),
            Body::Moved {
                from,
                to,
                how,
                changed,
            } => {
                let changed = (!changed.is_empty()).then(|| format!(" {changed:?}"));
                format!(
                    "moved: {from} → {to} {how:?}{}",
                    changed.unwrap_or_default()
                )
            }
            Body::Visual { title, height, .. } => format!("visual: {title} ({height}px)"),
            Body::Issue { title, state, .. } => format!("issue: {title} ({state:?})"),
            Body::Subagent { subagent } => format!("sub-agent: {subagent}"),
            Body::Messaged {
                subagent,
                text: Some(text),
            } => format!("messaged {subagent}: {text}"),
            Body::Messaged {
                subagent,
                text: None,
            } => format!("messaged {subagent}"),
            Body::Crew { crew } => format!("crew: {crew}"),
            Body::Sent { sent } => {
                format!(
                    "sent to {}: {} ({:?})",
                    sent.to.title, sent.text, sent.state
                )
            }
        })
        .collect()
}

/// The fake agent's answer to "which session" in `turn`: its session and
/// process. Only that turn's: a Thread may hold one from before, as a
/// moved Thread does.
fn session_of(view: &ThreadView, turn: &Value) -> (String, String) {
    let reply = (view.items.iter())
        .filter(|item| item.turn.is_some_and(|its| json!(its) == *turn))
        .find_map(|item| match &item.body {
            Body::Message { text, .. } => text.strip_prefix("Session "),
            _ => None,
        })
        .expect("the agent named its session in that turn");
    let (session, process) = reply.split_once(" in process ").unwrap();
    (session.to_owned(), process.to_owned())
}

/// Sends "which session" in `thread` and waits for the answer.
async fn ask_session(world: &World, thread: Option<&Value>) -> (Value, (String, String)) {
    let sent = world.send(thread, "which session").await;
    let view = world
        .until(&sent["task"], |v| {
            state(v, &sent["turn"]) == Some(TurnState::Done)
        })
        .await;
    (sent["task"].clone(), session_of(&view, &sent["turn"]))
}

/// The process a `which session` reply names.
fn process(reply: &str) -> String {
    reply.rsplit(' ').next().unwrap().to_owned()
}

/// Ends `run`, which had the machines `arc` and `mac` open, and waits until
/// each lets go ([`let_go`]).
fn both_let_go(run: tokio::runtime::Runtime, arc: &Path, mac: &Path) {
    run.shutdown_timeout(Duration::from_secs(5));
    let_go(arc);
    let_go(mac);
}

/// What the engine logs, of every test of this program, from the first
/// [`logs`] on.
static LOGS: Mutex<Vec<u8>> = Mutex::new(Vec::new());

struct Logs;

impl std::io::Write for Logs {
    fn write(&mut self, said: &[u8]) -> std::io::Result<usize> {
        LOGS.lock().unwrap().write(said)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// Keeps what is logged from now on in [`LOGS`]. Its errors a test that
/// fails prints too.
fn logs() {
    use tracing_subscriber::fmt::{TestWriter, writer::MakeWriterExt as _};
    let errors = TestWriter::default().with_max_level(tracing::Level::ERROR);
    let _ = tracing_subscriber::fmt()
        .with_env_filter("banda_kernel=info,banda_agents=info")
        .with_ansi(false)
        .with_writer(errors.and(|| Logs))
        .try_init();
}

/// Waits until no Project under `root` is still held: the kernel lets go
/// of a Project's lock a moment after its runtime ends, and one opened
/// over the same folder before that is refused as open in another
/// Banda. The machine's own scope holds a lock too.
fn let_go(root: &Path) {
    // Why a Project did not open as the engine starts again, which the
    // kernel only logs: a test that then finds no Project says it (#2818).
    logs();
    let projects = std::fs::read_dir(root.join(".data").join("projects"));
    let locks: Vec<PathBuf> = (projects.into_iter().flatten().flatten())
        .map(|entry| entry.path().join("project.lock"))
        .chain([root.join(".machine").join("project.lock")])
        .collect();
    let held =
        |lock: &PathBuf| std::fs::File::open(lock).is_ok_and(|file| file.try_lock().is_err());
    for _ in 0..1000 {
        if !locks.iter().any(held) {
            return;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    panic!("a Project was never let go");
}

/// Restarts the engine between `before` and `after`, as the restart test
/// does: the first runtime's tasks end and the Harness's process goes.
fn across_a_restart<T>(
    root: &Path,
    agents: impl Fn() -> Agents,
    before: impl AsyncFnOnce(&World) -> T,
    after: impl AsyncFnOnce(&World, T),
) {
    across_a_restart_with(root, agents, before, |_, _, _| {}, after);
}

/// As [`across_a_restart`], with `between` run while no engine holds the
/// machine, on its owner, its Project and what `before` kept.
fn across_a_restart_with<T>(
    root: &Path,
    agents: impl Fn() -> Agents,
    before: impl AsyncFnOnce(&World) -> T,
    between: impl FnOnce(PersonId, ProjectId, &T),
    after: impl AsyncFnOnce(&World, T),
) {
    let runtime = || tokio::runtime::Runtime::new().unwrap();
    let first = runtime();
    let (owner, project, harness, kept) = first.block_on(async {
        let world = World::new_with(root, agents()).await;
        let kept = before(&world).await;
        (world.owner, world.project, world.harness.clone(), kept)
    });
    first.shutdown_timeout(Duration::from_secs(5));
    let_go(root);
    between(owner, project, &kept);
    runtime().block_on(async {
        let kernel = World::open_with(root, owner, agents()).await;
        let world = World {
            kernel,
            owner,
            project,
            harness,
        };
        after(&world, kept).await;
    });
}

/// Sends `text` in a new Thread and waits for its turn to fail.
async fn failing(world: &World, text: &str) -> (Value, ThreadView) {
    let sent = world.send(None, text).await;
    let view = world
        .until(&sent["task"], |v| {
            state(v, &sent["turn"]) == Some(TurnState::Failed)
        })
        .await;
    (sent, view)
}

/// Has `task`'s turn `turns`, whose line has the word the fake Agent stands
/// still at, end.
async fn go_on(world: &World, task: &Value, turns: usize) -> ThreadView {
    let stands = |v: &ThreadView| {
        v.turns.len() == turns
            && texts(v)
                .last()
                .is_some_and(|said| said == "message: Waiting.")
    };
    world.until(task, stands).await;
    world.steer(task, "go on").await;
    world.until(task, settled(turns)).await
}

/// The turn the list says is `thread`'s latest.
async fn latest(world: &World, thread: &Value) -> Value {
    json!(world.listed(thread).await.latest.unwrap().turn)
}

/// The state of the Question `ask` in `view`, if it is there.
fn asked_of(view: &ThreadView, ask: ItemId) -> Option<QuestionState> {
    view.items.iter().find_map(|item| match &item.body {
        Body::Question { state, .. } if item.id == ask => Some(*state),
        _ => None,
    })
}

impl World {
    /// Calls `method` of the machine's module `harnesses`.
    async fn on_machine(
        &self,
        who: Participant,
        method: &str,
        params: Value,
    ) -> Result<Value, banda_kernel::Refusal> {
        let method = format!("harnesses.{method}");
        self.call_in(None, who, &method, params).await
    }

    async fn sign_in(&self, who: Participant, way: &str) -> Result<Value, banda_kernel::Refusal> {
        let params = json!({ "harness": "fake", "way": way });
        self.on_machine(who, "sign_in", params).await
    }

    /// Who is signed in to `harness`, as the machine says.
    async fn account_of(&self, harness: &str) -> Result<Value, banda_kernel::Refusal> {
        let params = json!({ "harness": harness });
        let accounted = self.on_machine(self.person(), "account", params).await?;
        Ok(accounted["account"].clone())
    }

    /// Tries the failed turn of `sent` again and waits for it to end:
    /// how it ended, and what was sent to try it.
    async fn retried(&self, sent: &Value) -> (TurnState, Value) {
        let params = json!({ "turn": sent["turn"] });
        let mut again = self
            .call(self.person(), "agents.retry", params)
            .await
            .unwrap();
        let view = self
            .until(&sent["task"], |v| {
                state(v, &again["turn"])
                    .is_some_and(|s| s != TurnState::Queued && s != TurnState::Running)
            })
            .await;
        again["thread"] = sent["task"].clone();
        (state(&view, &again["turn"]).unwrap(), again)
    }
}

impl World {
    async fn defaults(&self) -> Value {
        let params = json!({ "harness": self.harness });
        self.call(self.person(), "agents.defaults", params)
            .await
            .unwrap()
    }

    async fn configure(&self, thread: &Value, settings: Value) {
        self.call(
            self.person(),
            "agents.configure",
            json!({ "thread": thread, "settings": settings }),
        )
        .await
        .unwrap();
    }

    /// Sends `text` and waits for its turn to end as it did.
    async fn finish(&self, thread: Option<&Value>, text: &str) -> (Value, ThreadView) {
        let sent = self.send(thread, text).await;
        let view = self
            .until(&sent["task"], |v| {
                state(v, &sent["turn"])
                    .is_some_and(|s| s != TurnState::Queued && s != TurnState::Running)
            })
            .await;
        (sent["task"].clone(), view)
    }

    /// Sends `text` to a real Harness and waits, as a model may, for its
    /// turn to end done.
    async fn finish_real(&self, thread: Option<&Value>, text: &str) -> (Value, ThreadView) {
        let sent = self.send(thread, text).await;
        let view = self
            .until_within(Duration::from_secs(300), &sent["task"], |v| {
                !ongoing(v, &sent["turn"])
            })
            .await;
        assert_eq!(state(&view, &sent["turn"]), Some(TurnState::Done));
        (sent["task"].clone(), view)
    }
}

fn last_reply(view: &ThreadView) -> String {
    texts(view).last().cloned().unwrap_or_default()
}

/// The last line of `turn` alone: a turn of the Agent's own may write
/// after it, as it comes (#1933).
fn last_reply_in(view: &ThreadView, turn: &Value) -> String {
    let items: Vec<Item> = (view.items.iter())
        .filter(|item| item.turn.is_some_and(|its| json!(its) == *turn))
        .cloned()
        .collect();
    entries(&items).pop().unwrap_or_default()
}

/// Whether `text` holds `name` as a word of its own, not inside another.
fn names(text: &str, name: &str) -> bool {
    text.match_indices(name).any(|(at, _)| {
        let before = text[..at].chars().next_back();
        let after = text[at + name.len()..].chars().next();
        ![before, after]
            .into_iter()
            .flatten()
            .any(char::is_alphanumeric)
    })
}

/// The Thread's open Question and its choices.
fn open(view: &ThreadView) -> Option<(ItemId, &[Choice])> {
    view.items.iter().find_map(|item| match &item.body {
        Body::Question {
            state: QuestionState::Open,
            choices,
            ..
        } => Some((item.id, choices.as_slice())),
        _ => None,
    })
}

fn ongoing(view: &ThreadView, turn: &Value) -> bool {
    matches!(
        state(view, turn),
        Some(TurnState::Queued | TurnState::Running)
    )
}

/// The replies the Agent wrote in `view`.
fn replies(view: &ThreadView) -> Vec<&str> {
    view.items
        .iter()
        .filter_map(|item| match &item.body {
            Body::Message { text, .. } if item.author.agent().is_some() => Some(text.as_str()),
            _ => None,
        })
        .collect()
}

/// The messages to sub-agent `lane` in `items`, each with its words, if
/// any (ADR 0103, decision 25).
fn messaged(items: &[Item], lane: &Subagent) -> Vec<Option<String>> {
    (items.iter())
        .filter_map(|item| match &item.body {
            Body::Messaged { subagent, text } if *subagent == lane.id => Some(text.clone()),
            _ => None,
        })
        .collect()
}

/// Where the first of `lines` that starts with `start` is.
fn at(lines: &[String], start: &str) -> usize {
    (lines.iter().position(|line| line.starts_with(start)))
        .unwrap_or_else(|| panic!("no line starts with {start:?}: {lines:#?}"))
}

/// Whether the Thread waits on an open Question.
fn asking(view: &ThreadView) -> bool {
    open(view).is_some()
}

/// The last tool call's body in a Thread.
fn last_tool(view: &ThreadView) -> &Body {
    let tool = view
        .items
        .iter()
        .rev()
        .find(|i| matches!(i.body, Body::Tool { .. }));
    &tool.expect("a tool call").body
}

fn slash_commands(view: &ThreadView) -> Vec<&str> {
    view.offer
        .slash_commands
        .iter()
        .map(|c| c.name.as_str())
        .collect()
}

/// The start of a PNG file, as `agents.attach` checks it.
const PNG: &[u8] = b"\x89PNG\r\n\x1a\n a picture";

/// The data of the one Project under `root`, which the tests keep in
/// `root/.data` (ADR 0026).
fn project_data(root: &Path) -> PathBuf {
    let mut projects = std::fs::read_dir(root.join(".data/projects")).unwrap();
    let project = projects.next().unwrap().unwrap().path();
    assert!(projects.next().is_none(), "one Project");
    project
}

impl World {
    /// Adds an image of `who`'s for a message; the image as the engine
    /// keeps it, or why it would not.
    async fn attach(
        &self,
        who: Participant,
        mime: &str,
        bytes: &[u8],
        name: Option<&str>,
    ) -> Result<Value, banda_kernel::Refusal> {
        let data = BASE64.encode(bytes);
        let params = json!({ "mime": mime, "data": data, "name": name });
        self.call(who, "agents.attach", params).await
    }

    async fn send_images(&self, text: &str, images: &[&Value]) -> Value {
        let ids: Vec<&Value> = images.iter().map(|image| &image["id"]).collect();
        let params = json!({ "harness": self.harness, "text": text, "images": ids });
        self.call(self.person(), "agents.send", params)
            .await
            .unwrap()
    }

    async fn ended(&self, sent: &Value) -> ThreadView {
        self.until(&sent["task"], |v| {
            state(v, &sent["turn"])
                .is_some_and(|s| s != TurnState::Queued && s != TurnState::Running)
        })
        .await
    }

    /// Sends `text` into the Thread's running turn, if one runs.
    async fn steer(&self, thread: &Value, text: &str) -> Value {
        let params = json!({ "thread": thread, "text": text, "steer": true });
        self.call(self.person(), "agents.send", params)
            .await
            .unwrap()
    }

    /// Starts a turn that waits for a message sent into it.
    async fn waiting(&self, thread: Option<&Value>) -> Value {
        let sent = self.send(thread, "wait here").await;
        self.until(&sent["task"], |v| {
            texts(v).contains(&"message: Waiting.".to_owned())
        })
        .await;
        sent
    }

    /// `person`, a member, is removed.
    async fn removes(&self, person: PersonId) {
        let remove = json!({ "person": person });
        let removed = self.call_in(None, self.person(), "members.remove", remove);
        removed.await.unwrap();
    }

    async fn on_turn(&self, method: &str, turn: &Value) -> Result<Value, banda_kernel::Refusal> {
        self.call(self.person(), method, json!({ "turn": turn }))
            .await
    }
}

/// The Agent's own turn after `sent`'s, once it shows `what`.
async fn went_on(world: &World, sent: &Value, what: &str) -> ThreadView {
    world
        .until(&sent["task"], |v| {
            v.turns.len() == 2 && texts(v).contains(&format!("message: {what}"))
        })
        .await
}

/// The Agent at work in a Thread, as its replies name it.
fn agent_of(view: &ThreadView) -> Participant {
    let mut authors = view.items.iter().map(|item| item.author);
    authors
        .find(|author| matches!(author, Participant::Agent(_)))
        .expect("the Agent replied")
}

/// Whether the Thread has `turns` turns and every one has ended.
fn settled(turns: usize) -> impl Fn(&ThreadView) -> bool {
    move |view| view.turns.len() == turns && view.turns.iter().all(|t| !ongoing(view, &json!(t.id)))
}

/// `(opener, from_thread)` as a turn that `from`'s Agent opened keeps it.
fn by(opener: &str, from: &Value) -> (String, Option<String>) {
    (opener.to_owned(), from.as_str().map(str::to_owned))
}

impl World {
    /// An Agent's message into a Thread, or into a new one on the Harness.
    async fn write(
        &self,
        agent: Participant,
        thread: Option<&Value>,
        text: &str,
    ) -> Result<Value, banda_kernel::Refusal> {
        let mut params = json!({ "text": text });
        match thread {
            Some(thread) => params["thread"] = thread.clone(),
            None => params["harness"] = json!(self.harness),
        }
        self.call(agent, "agents.send", params).await
    }

    /// Whether each message posted into `thread` answers, as its fact says.
    async fn posted_answers(&self, thread: &Value) -> Vec<Value> {
        let filter = EventFilter {
            module: Some("agents".to_owned()),
            subject: thread.as_str().map(str::to_owned),
            kinds: Some(vec!["message.posted".to_owned()]),
        };
        let project = self.kernel.project(self.project).await.unwrap();
        let events = project.events_after(0, filter, usize::MAX).await.unwrap();
        events
            .into_iter()
            .map(|e| e.payload["answers"].clone())
            .collect()
    }

    /// A Task whose Agent is at work, its turn waiting: what it sends
    /// shows there.
    async fn at_work(&self) -> (Value, Participant) {
        let thread = self.send(None, "wait").await["task"].clone();
        let waits = |view: &ThreadView| texts(view).contains(&"message: Waiting.".to_owned());
        let view = self.until(&thread, waits).await;
        // Named so, as the Agents it writes to read who writes, which a
        // fake one would read as its word to wait.
        self.rename(&thread, Some("notes")).await.unwrap();
        (thread, agent_of(&view))
    }

    /// Stops `thread`'s first turn, so it may move.
    async fn rests(&self, thread: &Value) {
        let turn = json!(self.thread(thread).await.turns.last().unwrap().id);
        self.on_turn("agents.stop", &turn).await.unwrap();
        self.until(thread, settled(1)).await;
    }
}

/// What a Task shows of what its Agent sent, each a line.
fn sent(view: &ThreadView) -> Vec<String> {
    let lines = texts(view).into_iter();
    lines.filter(|said| said.starts_with("sent to ")).collect()
}

/// Whether `count` of what the Task sent stand as `how`, as its cards
/// say: `(Delivered)`.
fn sent_stand(count: usize, how: &'static str) -> impl Fn(&ThreadView) -> bool {
    move |view| sent(view).iter().filter(|said| said.ends_with(how)).count() == count
}

/// Why the first entry of what `view`'s Agent sent that says so came to
/// nothing.
fn sent_why(view: &ThreadView) -> Option<String> {
    view.items.iter().find_map(|item| match &item.body {
        Body::Sent { sent } => sent.why.clone(),
        _ => None,
    })
}

/// Where the Task `view` shows what its Agent sent, the last one went.
fn sent_to(view: &ThreadView) -> SentTo {
    let to = view.items.iter().rev().find_map(|item| match &item.body {
        Body::Sent { sent } => Some(sent.to.clone()),
        _ => None,
    });
    to.expect("the Task shows what was sent")
}

/// The Project and machine each card of what `view`'s Agent sent names
/// the Task it went to by: none for this Project and this machine.
fn sent_named(view: &ThreadView) -> Vec<(Option<String>, Option<String>)> {
    let named = |item: &Item| match &item.body {
        Body::Sent { sent } => Some((sent.to.project_name.clone(), sent.to.machine.clone())),
        _ => None,
    };
    view.items.iter().filter_map(named).collect()
}

/// The Task of another Project whose message a turn of `view` opened,
/// if one did.
fn answered_by(view: &ThreadView) -> Option<Value> {
    view.items.iter().find_map(|item| match &item.body {
        Body::Message {
            from: Some(from), ..
        } => Some(json!(from.thread)),
        _ => None,
    })
}

/// Banda's lines in a Task, in order.
fn notices(view: &ThreadView) -> Vec<String> {
    let notice = |said: String| said.strip_prefix("notice: ").map(str::to_owned);
    texts(view).into_iter().filter_map(notice).collect()
}

/// The Question a Task asks its Person now, whole.
fn open_question(view: &ThreadView) -> Option<&Item> {
    let (id, _) = open(view)?;
    view.items.iter().find(|item| item.id == id)
}

impl World {
    /// The side chat of `thread` its Person opens (ADR 0209).
    async fn side_chat(&self, thread: &Value) -> Result<Value, banda_kernel::Refusal> {
        let asked = json!({ "thread": thread });
        let opened = self.call(self.person(), "agents.side_chat", asked).await?;
        Ok(opened["thread"].clone())
    }

    /// Makes what `task` has of its Person another Person's, in the store
    /// under `root`, so two wrote in it and it may be closed for everyone.
    fn another_wrote(&self, root: &Path, task: &Value) {
        let (sql, _) = store_in(root, self.project);
        let [ann, me] = [Participant::Person(PersonId::new()), self.person()]
            .map(|person| serde_json::to_string(&person).unwrap());
        let hers = "UPDATE agents_items SET author = ?1 WHERE thread = ?2 AND author = ?3";
        let wrote = sql.execute(hers, [&ann, task.as_str().unwrap(), &me]);
        assert_eq!(wrote.unwrap(), 1);
    }

    /// The ids of the Tasks the list has.
    async fn all_listed(&self) -> Vec<Value> {
        let threads = self.threads().await.threads;
        threads.iter().map(|one| json!(one.thread.id)).collect()
    }

    /// Opens `agents.write` with `params`: its stream, or why not.
    async fn writing(&self, params: Value) -> Result<banda_kernel::Stream, banda_kernel::Refusal> {
        (self.kernel)
            .stream(self.person(), "agents.write", Some(self.project), params)
            .await
    }

    /// What `agents.write` says to `params`: the reply's text, or why
    /// there is none.
    async fn written(&self, params: Value) -> Result<String, banda_kernel::Refusal> {
        let mut heard = self.writing(params).await?;
        let piece = tokio::time::timeout(Duration::from_secs(30), heard.recv())
            .await
            .expect("it writes in time")
            .expect("it says a piece");
        match piece["kind"].as_str() {
            Some("reply") => Ok(piece["text"].as_str().unwrap().to_owned()),
            _ => Err(serde_json::from_value(piece["refusal"].clone()).unwrap()),
        }
    }
}

/// An hour from now, in milliseconds since the epoch.
fn in_an_hour() -> i64 {
    banda_kernel::now_ms() + 3_600_000
}

impl World {
    /// `who` puts off `thread` until `until`, or, without it, until done.
    async fn later(
        &self,
        who: Participant,
        thread: &Value,
        until: Option<i64>,
    ) -> Result<Value, banda_kernel::Refusal> {
        let mut params = json!({ "thread": thread });
        if let Some(until) = until {
            params["until"] = json!(until);
        }
        self.call(who, "agents.later", params).await
    }

    /// The Later the list shows for `thread`.
    async fn later_of(&self, thread: &Value) -> Option<banda_agents::model::Later> {
        let list = self.threads().await.threads;
        let listed = list.into_iter().find(|t| json!(t.thread.id) == *thread);
        listed.expect("the Task is listed").later
    }

    /// What woke `thread` before its time, as the list says.
    async fn woke(&self, thread: &Value) -> Option<Wake> {
        self.later_of(thread).await?.woke.map(|woke| woke.by)
    }

    /// Renames `thread` to `title`, or to its first message's with none.
    async fn rename(
        &self,
        thread: &Value,
        title: Option<&str>,
    ) -> Result<Value, banda_kernel::Refusal> {
        let mut params = json!({ "thread": thread });
        if let Some(title) = title {
            params["title"] = json!(title);
        }
        self.call(self.person(), "agents.rename", params).await
    }

    /// The Task as listed once it waits on `count` things: a wait an
    /// App asks for is heard a moment after its call returns.
    async fn until_waits(&self, thread: &Value, count: usize) -> banda_agents::model::ListedThread {
        for _ in 0..500 {
            let listed = self.listed(thread).await;
            if waits_on(&listed) == count {
                return listed;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        panic!("the Task never waited on {count}");
    }

    /// The Thread as `agents.tasks` lists it.
    async fn listed(&self, thread: &Value) -> banda_agents::model::ListedThread {
        let threads = self.threads().await.threads;
        let found = threads
            .into_iter()
            .find(|listed| json!(listed.thread.id) == *thread);
        found.expect("the Task is listed")
    }

    async fn suggest_title(&self, thread: &Value) -> Result<String, banda_kernel::Refusal> {
        let asked = json!({ "thread": thread });
        let said = self
            .call(self.person(), "agents.suggest_title", asked)
            .await?;
        Ok(said.as_str().unwrap().to_owned())
    }
}

/// What `arc` asked to be told of other Tasks, as its list says it.
async fn told_of(world: &World, arc: &Value) -> Vec<String> {
    let waits = world.listed(arc).await.waits.into_iter();
    let asked = waits.filter(|on| on.source == "agents.tasks");
    asked.map(|on| on.subject).collect()
}

/// `who` makes `task` of `world` an Arc, or turns it back, called in
/// `project`.
async fn arc_by(
    world: &World,
    who: Participant,
    project: ProjectId,
    task: &Value,
    arc: bool,
) -> Result<Value, banda_kernel::Refusal> {
    let params = json!({ "task": task, "arc": arc });
    arc_asked(world, who, project, params).await
}

/// `who` calls `agents.make_arc` with `params`, in `project`.
async fn arc_asked(
    world: &World,
    who: Participant,
    project: ProjectId,
    params: Value,
) -> Result<Value, banda_kernel::Refusal> {
    let passed = Caller {
        only: Some(project),
        ..Caller::from(who)
    };
    let command = Some(CommandId::new());
    let made = world
        .kernel
        .call(passed, "agents.make_arc", Some(project), command, params);
    made.await
}

/// The next piece `heard` says, in time.
async fn next_piece(heard: &mut banda_kernel::Stream) -> Value {
    tokio::time::timeout(Duration::from_secs(30), heard.recv())
        .await
        .expect("a piece in time")
        .expect("the stream goes on")
}

impl World {
    /// The Project's `agents.doing`.
    async fn doing(&self) -> banda_kernel::Stream {
        let heard =
            self.kernel
                .stream(self.person(), "agents.doing", Some(self.project), json!({}));
        heard.await.unwrap()
    }
}

/// What `heard` next says `thread` does that `holds`, in time.
async fn doing_of(
    heard: &mut banda_kernel::Stream,
    thread: &Value,
    holds: impl Fn(&Value) -> bool,
) -> Value {
    loop {
        let piece = next_piece(heard).await;
        let threads = piece["threads"].as_array().unwrap();
        let found = threads.iter().find(|one| one["thread"] == *thread);
        if let Some(one) = found.filter(|one| holds(one)) {
            return one.clone();
        }
    }
}

impl World {
    /// `asker` asks its Person a Question called `title`: its entry.
    async fn asks(&self, asker: &Value, title: &str) -> ItemId {
        let agent = agent_of(&self.thread(asker).await);
        let asked = json!({ "title": title, "about": "Both are built.", "choices": [{ "name": "Two plans" }, { "name": "Three columns" }] });
        self.call(agent, "agents.ask", asked).await.unwrap();
        let view = (self.until(asker, |v| {
            own_asked(v).is_some_and(|(_, said, ..)| said == title)
        }))
        .await;
        own_asked(&view).unwrap().0
    }

    /// An Arc at work.
    async fn arc_at_work(&self) -> Value {
        let (arc, _) = self.at_work().await;
        make_arc(self, &arc, None).await;
        arc
    }

    /// `pointing` points at Question `entry` of `task` of `world`.
    async fn points_at(&self, world: &World, pointing: &Value, task: &Value, entry: ItemId) {
        let agent = agent_of(&self.thread(pointing).await);
        let point = json!({ "task": task, "entry": entry, "project": world.project });
        self.call(agent, "agents.point", point).await.unwrap();
    }

    /// Waits until this Project, of the machine at `root`, keeps `count`
    /// pointers of Arcs: one of another Project comes from its outbox.
    async fn keeps_pointers(&self, root: &Path, count: i64) {
        let kept = (root.join(".data/projects"))
            .join(self.project.to_string())
            .join("project.sqlite3");
        let sql = rusqlite::Connection::open(kept).unwrap();
        sql.busy_timeout(Duration::from_secs(5)).unwrap();
        let rows = "SELECT COUNT(*) FROM agents_pointer_watches WHERE follows";
        for _ in 0..3000 {
            let kept: i64 = sql.query_row(rows, [], |row| row.get(0)).unwrap();
            if kept == count {
                return;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        panic!("the Project never kept {count} pointers");
    }

    /// Its Person answers Question `item`.
    async fn answers(&self, item: ItemId) {
        let answer = json!({ "item": item, "choice": "accept", "values": { "answer": "1" } });
        (self.call(self.person(), "agents.answer", answer).await).unwrap();
    }

    /// The news Banda told `thread`'s Agent that a Task it follows or
    /// waits on ended its turn, once there are `count`.
    async fn followed(&self, thread: &Value, count: usize) -> Vec<String> {
        let news = |view: &ThreadView| {
            let mut news = agent_reads(view);
            news.retain(|line| line.contains("ended its turn, and the watch"));
            news
        };
        news(&self.until(thread, |view| news(view).len() >= count).await)
    }
}

/// Each message of `view` that tells its Agent an answer: its words, and
/// the Question it names.
fn answers_told(view: &ThreadView) -> Vec<(String, ItemId)> {
    (view.items.iter())
        .filter_map(|item| match &item.body {
            Body::Message { text, question, .. } => Some((text.clone(), (*question)?)),
            _ => None,
        })
        .collect()
}

/// The open Question a Task's Agent asked with `ask`, the latest: its ID,
/// title, form and what it is about.
fn own_asked(
    view: &ThreadView,
) -> Option<(
    ItemId,
    String,
    Vec<banda_agents::model::Field>,
    Option<String>,
)> {
    view.items.iter().rev().find_map(|item| match &item.body {
        Body::Question {
            title,
            form: Some(form),
            about,
            app: Some(app),
            state: QuestionState::Open,
            ..
        } if app == "agents.asks" => Some((item.id, title.clone(), form.clone(), about.clone())),
        _ => None,
    })
}

/// Asks `thread`'s Agent what it read, and the reply: the prompt as it
/// came, after the session's ID.
async fn ask_read(world: &World, thread: &Value) -> (String, String) {
    let sent = world.send(Some(thread), "what did you read").await;
    let view = world
        .until(thread, |v| state(v, &sent["turn"]) == Some(TurnState::Done))
        .await;
    let reply = texts(&view)
        .into_iter()
        .rev()
        .find_map(|t| t.strip_prefix("message: Session ").map(str::to_owned))
        .expect("the agent said what it read");
    let (session, read) = reply.split_once(" read: ").unwrap();
    (session.to_owned(), read.to_owned())
}

impl World {
    /// The payloads of `thread`'s facts of `kind`, the first first.
    async fn events_of(&self, thread: &Value, kind: &str) -> Vec<Value> {
        let events = self.facts(kind).await.into_iter();
        let of = events.filter(|event| event.subject.as_deref() == thread.as_str());
        of.map(|event| event.payload).collect()
    }

    /// `who` archives `thread`, or brings it back.
    async fn archive(
        &self,
        who: Participant,
        thread: &Value,
        archived: bool,
    ) -> Result<Value, banda_kernel::Refusal> {
        let method = if archived {
            "agents.archive"
        } else {
            "agents.unarchive"
        };
        self.call(who, method, json!({ "thread": thread })).await
    }

    /// The Project's facts of `kind`, of any Thread or of none, the first
    /// first.
    async fn facts(&self, kind: &str) -> Vec<banda_kernel::Event> {
        let filter = EventFilter {
            module: Some("agents".to_owned()),
            subject: None,
            kinds: Some(vec![kind.to_owned()]),
        };
        let project = self.kernel.project(self.project).await.unwrap();
        project.events_after(0, filter, usize::MAX).await.unwrap()
    }

    /// When `thread` last changed, as the list says.
    async fn changed(&self, thread: &Value) -> i64 {
        self.listed(thread).await.thread.updated_at
    }

    /// When each Thread last changed, as the list says.
    async fn every_changed(&self) -> BTreeMap<String, i64> {
        let list = self.threads().await.threads;
        let each = list.iter();
        let each = each.map(|t| (t.thread.id.to_string(), t.thread.updated_at));
        each.collect()
    }
}

/// What makes a Project's Copies in these tests (ADR 0145): a folder,
/// with a note of where it came from. A file `made.txt` in it, as the
/// fake agent's shell makes one, is work that is nowhere else. None can be
/// made of a folder with a file `plain`, nor removed while it has `locked`.
struct Folders;

#[async_trait::async_trait]
impl banda_kernel::Copier for Folders {
    async fn takes(
        &self,
        of: &Path,
        _: Arc<dyn banda_kernel::Environment>,
    ) -> Result<(), banda_kernel::Refusal> {
        match of.join("plain").exists() {
            true => Err(banda_kernel::Refusal::invalid("A Copy needs git here.")),
            false => Ok(()),
        }
    }

    async fn make(
        &self,
        of: &Path,
        environment: Arc<dyn banda_kernel::Environment>,
        folder: &Path,
        name: &str,
    ) -> Result<banda_kernel::Made, banda_kernel::Refusal> {
        self.takes(of, environment).await?;
        std::fs::create_dir(folder).unwrap();
        std::fs::write(folder.join("of"), of.display().to_string()).unwrap();
        Ok(banda_kernel::Made {
            branch: Some(format!("banda/{name}")),
            ..Default::default()
        })
    }

    async fn again(
        &self,
        of: &Path,
        _: Arc<dyn banda_kernel::Environment>,
        copy: &banda_kernel::ProjectCopy,
    ) -> Result<(), banda_kernel::Refusal> {
        std::fs::create_dir_all(&copy.folder).unwrap();
        std::fs::write(copy.folder.join("of"), of.display().to_string()).unwrap();
        Ok(())
    }

    async fn lost(
        &self,
        copy: &banda_kernel::ProjectCopy,
        _: Arc<dyn banda_kernel::Environment>,
    ) -> Result<banda_kernel::Lost, banda_kernel::Refusal> {
        Ok(banda_kernel::Lost {
            changed: u32::from(copy.folder.join("made.txt").exists()),
            commits: 0,
        })
    }

    async fn remove(
        &self,
        of: &Path,
        _: Arc<dyn banda_kernel::Environment>,
        copy: &banda_kernel::ProjectCopy,
        _: bool,
    ) -> Result<(), banda_kernel::Refusal> {
        if of.join("locked").exists() {
            return Err(banda_kernel::Refusal::conflict("Another git works here."));
        }
        std::fs::remove_dir_all(&copy.folder).unwrap();
        Ok(())
    }
}

impl World {
    /// The Project's Copies, as `projects.copies` lists them.
    async fn copies(&self) -> Vec<banda_kernel::ProjectCopy> {
        let ask = json!({ "project": self.project });
        let listed = (self.kernel).call(self.person(), "projects.copies", None, None, ask);
        serde_json::from_value(listed.await.unwrap()).unwrap()
    }

    /// Starts a Task in a Copy of its own with `text`, and waits for its
    /// turn to end.
    async fn finish_in_a_copy(&self, text: &str) -> (Value, ThreadView) {
        let params = json!({ "harness": self.harness, "text": text, "copy": true });
        let sent = (self.call(self.person(), "agents.send", params))
            .await
            .unwrap();
        let ended = |v: &ThreadView| {
            state(v, &sent["turn"])
                .is_some_and(|s| s != TurnState::Queued && s != TurnState::Running)
        };
        (sent["task"].clone(), self.until(&sent["task"], ended).await)
    }

    /// `who` deletes `thread` for good.
    async fn delete(
        &self,
        who: Participant,
        thread: &Value,
    ) -> Result<Value, banda_kernel::Refusal> {
        self.call(who, "agents.delete", json!({ "thread": thread }))
            .await
    }

    /// `who` marks `thread` read: `turn` seen, or without it, its latest
    /// that ended.
    async fn read(
        &self,
        who: Participant,
        thread: &Value,
        turn: Option<&Value>,
    ) -> Result<Value, banda_kernel::Refusal> {
        let mut ask = json!({ "thread": thread });
        if let Some(turn) = turn {
            ask["turn"] = turn.clone();
        }
        self.call(who, "agents.read", ask).await
    }

    /// `who` marks `thread` unread.
    async fn unread(
        &self,
        who: Participant,
        thread: &Value,
    ) -> Result<Value, banda_kernel::Refusal> {
        self.call(who, "agents.unread", json!({ "thread": thread }))
            .await
    }

    /// The turn of `thread` its Person saw last, as the list says.
    async fn seen(&self, thread: &Value) -> Option<Value> {
        self.listed(thread).await.seen.map(|turn| json!(turn))
    }

    /// The same machine, seen from its Project `project`.
    fn of(&self, project: ProjectId) -> World {
        World {
            kernel: self.kernel.clone(),
            owner: self.owner,
            project,
            harness: self.harness.clone(),
        }
    }

    /// Another Project of the same machine, `name`, whose new Threads
    /// start on the same Harness, and its folder.
    async fn beside(&self, name: &str) -> (World, PathBuf) {
        let made = self
            .call_in(
                None,
                self.person(),
                "projects.create",
                json!({ "name": name }),
            )
            .await
            .unwrap();
        let world = self.of(serde_json::from_value(made["id"].clone()).unwrap());
        (world, PathBuf::from(made["folder"].as_str().unwrap()))
    }

    /// The Project's folder, as the kernel lists it.
    async fn folder(&self) -> PathBuf {
        let all = self.kernel.projects().await;
        let this = all.into_iter().find(|p| p.id == self.project).unwrap();
        PathBuf::from(this.folder)
    }

    /// `who` moves `thread` from this Project to `to`.
    async fn move_to(
        &self,
        who: Participant,
        thread: &Value,
        to: ProjectId,
    ) -> Result<Value, banda_kernel::Refusal> {
        let params = json!({ "thread": thread, "project": to });
        self.call(who, "agents.move_task", params).await
    }

    /// Whether the list has `thread`.
    async fn lists(&self, thread: &Value) -> bool {
        let threads = self.threads().await.threads;
        threads.iter().any(|t| json!(t.thread.id) == *thread)
    }
}

/// A carrier that says what it was given to carry, and leaves each Task
/// where it is; `stuck`, it goes on until the move is cancelled.
struct Given {
    stuck: bool,
    said: Saying,
}

#[async_trait::async_trait]
impl banda_agents::moving::Carrier for Given {
    async fn carry(
        &self,
        moved: &banda_agents::moving::Carried,
        watch: &dyn banda_agents::moving::Watch,
    ) -> Result<(), banda_agents::moving::Stayed> {
        self.said.send(moved.clone()).unwrap();
        if !self.stuck {
            return Ok(());
        }
        loop {
            watch.goes_on().await?;
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    }

    async fn rest(
        &self,
        _: &banda_agents::moving::Carried,
        _: uuid::Uuid,
        _: CommandId,
    ) -> Result<(), banda_kernel::Refusal> {
        unreachable!("no Task leaves by it")
    }

    async fn give_back(
        &self,
        _: &banda_agents::moving::There,
        _: uuid::Uuid,
    ) -> Result<(), banda_kernel::Refusal> {
        unreachable!("no Task lands by it")
    }

    async fn leave(&self, _: &banda_agents::moving::There) -> Result<(), banda_kernel::Refusal> {
        Ok(())
    }
}

type Saying = tokio::sync::mpsc::UnboundedSender<banda_agents::moving::Carried>;

type Heard =
    tokio::sync::Mutex<tokio::sync::mpsc::UnboundedReceiver<banda_agents::moving::Carried>>;

/// What [`Given`]s say, of one engine or of two, one after the other.
fn given() -> (Saying, Heard) {
    let (said, heard) = tokio::sync::mpsc::unbounded_channel();
    (said, tokio::sync::Mutex::new(heard))
}

/// Agents whose Tasks' moves go to a [`Given`].
fn carried_by(said: &Saying, stuck: bool) -> Agents {
    let carries = banda_agents::moving::Carries::new();
    let said = said.clone();
    carries.by(Arc::new(Given { stuck, said }));
    Agents::new(harnesses()).carried_by(carries)
}

/// The Project's database, as the module keeps it.
fn store_of(root: &Path) -> rusqlite::Connection {
    let sql = rusqlite::Connection::open(project_data(root).join("project.sqlite3")).unwrap();
    sql.busy_timeout(Duration::from_secs(5)).unwrap();
    sql
}

/// Runs `sql` on the rows of the Project beneath `root`, as no engine would.
fn by_hand(root: &Path, sql: &str) {
    let store = store_of(root);
    store.execute_batch(sql).unwrap();
    let mut tasks = store.prepare("SELECT id FROM agents_threads").unwrap();
    let tasks = tasks.query_map([], |row| row.get(0)).unwrap();
    (BY_HAND.lock().unwrap()).extend(tasks.map(|task| task.unwrap()));
}

/// The store of `project`, beneath the tests' `root`, and its data.
fn store_in(root: &Path, project: ProjectId) -> (rusqlite::Connection, PathBuf) {
    let data = root.join(".data/projects").join(project.to_string());
    let sql = rusqlite::Connection::open(data.join("project.sqlite3")).unwrap();
    sql.busy_timeout(Duration::from_secs(5)).unwrap();
    (sql, data)
}

/// A carrier within the machine, of one engine or of two, one after the
/// other. It says each step it comes to ([`Stepping::next`]), and takes it
/// as the test lets it, by `steps`.
struct Stepping {
    steps: tokio::sync::Semaphore,
    comes: tokio::sync::mpsc::UnboundedSender<&'static str>,
    heard: tokio::sync::Mutex<tokio::sync::mpsc::UnboundedReceiver<&'static str>>,
    /// Each try of a last word: its command, and the Project it was said in.
    said: Mutex<Vec<(CommandId, ProjectId)>>,
    /// A last word is heard: else none is.
    hears: bool,
    /// Held weakly, as the kernel holds it.
    kernel: Mutex<Option<(std::sync::Weak<Kernel>, PersonId)>>,
}

impl Stepping {
    fn new() -> Arc<Stepping> {
        Stepping::that(false)
    }

    fn that(hears: bool) -> Arc<Stepping> {
        let (comes, heard) = tokio::sync::mpsc::unbounded_channel();
        Arc::new(Stepping {
            steps: tokio::sync::Semaphore::new(0),
            comes,
            heard: tokio::sync::Mutex::new(heard),
            said: Mutex::default(),
            hears,
            kernel: Mutex::default(),
        })
    }

    /// Agents whose Tasks' moves go to it.
    fn agents(self: &Arc<Self>) -> Agents {
        let carries = banda_agents::moving::Carries::new();
        carries.by(self.clone());
        Agents::new(harnesses()).carried_by(carries)
    }

    fn moves_in(&self, world: &World) {
        *self.kernel.lock().unwrap() = Some((Arc::downgrade(&world.kernel), world.owner));
    }

    async fn comes_to(&self, step: &'static str) {
        self.comes.send(step).unwrap();
        self.steps.acquire().await.unwrap().forget();
    }

    /// The step it comes to next, in time.
    async fn next(&self) -> &'static str {
        let mut heard = self.heard.lock().await;
        let one = tokio::time::timeout(Duration::from_secs(60), heard.recv()).await;
        one.expect("a step in time").unwrap()
    }

    /// How often a last word was tried, always under one command.
    fn tries(&self) -> usize {
        let said = self.said.lock().unwrap();
        assert!(said.iter().all(|one| one.0 == said[0].0), "{said:?}");
        said.len()
    }

    /// The Project each try of a last word was said in.
    fn told(&self) -> Vec<ProjectId> {
        self.said.lock().unwrap().iter().map(|one| one.1).collect()
    }
}

#[async_trait::async_trait]
impl banda_agents::moving::Carrier for Stepping {
    async fn carry(
        &self,
        moved: &banda_agents::moving::Carried,
        watch: &dyn banda_agents::moving::Watch,
    ) -> Result<(), banda_agents::moving::Stayed> {
        self.comes_to("asked").await;
        watch.arriving(None).await?;
        self.comes_to("arriving").await;
        let (kernel, owner) = self.kernel.lock().unwrap().clone().unwrap();
        let kernel = kernel.upgrade().unwrap();
        let left = kernel.call(
            Participant::Person(owner),
            "agents.move_task",
            Some(moved.from),
            Some(CommandId::new()),
            json!({
                "thread": moved.thread, "project": moved.project, "message": moved.message,
            }),
        );
        Ok(left.await.map(drop)?)
    }

    async fn rest(
        &self,
        moved: &banda_agents::moving::Carried,
        _: uuid::Uuid,
        command: CommandId,
    ) -> Result<(), banda_kernel::Refusal> {
        self.said.lock().unwrap().push((command, moved.project));
        self.comes_to("rest").await;
        match self.hears {
            true => Ok(()),
            false => Err(banda_kernel::Refusal::app_unavailable("It went away.")),
        }
    }

    async fn give_back(
        &self,
        _: &banda_agents::moving::There,
        _: uuid::Uuid,
    ) -> Result<(), banda_kernel::Refusal> {
        unreachable!("no other machine")
    }

    async fn leave(&self, _: &banda_agents::moving::There) -> Result<(), banda_kernel::Refusal> {
        unreachable!("no other machine")
    }
}

/// Opens a turn that waits in `thread`, at rest, of `world` beneath
/// `root`, as one sent while the engine drained.
fn waiting_turn(root: &Path, world: &World, thread: &Value) -> Value {
    let (sql, _) = store_in(root, world.project);
    let turn = TurnId::new();
    let opened = sql.execute(
        "INSERT INTO agents_turns
             (id, thread, agent, author, message, state, created_at, opener)
         SELECT ?1, thread, agent, author, message, 'queued', created_at, opener
         FROM agents_turns WHERE thread = ?2 LIMIT 1",
        rusqlite::params![turn, thread.as_str().unwrap()],
    );
    assert_eq!(opened.unwrap(), 1);
    json!(turn)
}

/// Carries `thread` from `from` to `to` as a window does (ADR 0116,
/// decision 4): packed there, read in pieces, each kept here. It answers
/// what `pack_task` did.
async fn carry(from: &World, to: &World, thread: &Value) -> Value {
    let person = from.person();
    let packed = from
        .call(person, "agents.pack_task", json!({ "thread": thread }))
        .await
        .unwrap();
    let mut at = 0;
    loop {
        let ask = json!({ "move": packed["move"], "at": at });
        let piece = from.call(person, "agents.packed", ask).await.unwrap();
        let data = piece["data"].as_str().unwrap();
        let take = json!({ "move": packed["move"], "at": at, "data": data });
        to.call(to.person(), "agents.take_piece", take)
            .await
            .unwrap();
        at += BASE64.decode(data).unwrap().len();
        if piece["more"] == json!(false) {
            break;
        }
    }
    assert_eq!(json!(at), packed["size"], "every byte was carried");
    packed
}

/// What `packed` is unpacked by, as from the machine `from`, or as packed here.
fn unpacking(packed: &Value, from: Option<&str>) -> Value {
    json!({ "move": packed["move"], "sha256": packed["sha256"], "from": from })
}

/// Carries `thread` from `from` to `to`, another machine's Project, and
/// unpacks it there, named as a window names the two; then it leaves.
async fn move_across(
    from: &World,
    to: &World,
    thread: &Value,
) -> Result<Value, banda_kernel::Refusal> {
    move_across_named(from, to, thread, ["m1pro", "devbox"]).await
}

/// The same, the two machines named `[from, on]`.
async fn move_across_named(
    from: &World,
    to: &World,
    thread: &Value,
    names: [&str; 2],
) -> Result<Value, banda_kernel::Refusal> {
    move_across_by(to.person(), (from, to), thread, names).await
}

/// The same, unpacked there by `who`, whose it is then.
async fn move_across_by(
    who: Participant,
    (from, to): (&World, &World),
    thread: &Value,
    [named, on]: [&str; 2],
) -> Result<Value, banda_kernel::Refusal> {
    let packed = carry(from, to, thread).await;
    let unpack = json!({
        "move": packed["move"], "sha256": packed["sha256"], "from": named, "on": on,
    });
    to.call(who, "agents.unpack_task", unpack).await?;
    let leave = json!({ "move": packed["move"], "project": to.project, "machine": on });
    from.call(from.person(), "agents.leave_task", leave)
        .await
        .unwrap();
    Ok(packed)
}

/// The Thread's only Crew.
fn the_crew(view: &ThreadView) -> &Crew {
    let [crew] = view.crews.as_slice() else {
        panic!("one Crew: {:?}", view.crews);
    };
    crew
}

impl World {
    /// What the Project's facts said of Crews, each by its kind.
    async fn crew_facts(&self) -> Vec<(String, Value)> {
        let project = self.kernel.project(self.project).await.unwrap();
        let events = project.events_after(0, EventFilter::default(), usize::MAX);
        let events = events.await.unwrap().into_iter();
        (events.filter(|event| event.kind.starts_with("crew.")))
            .map(|event| (event.kind, event.payload))
            .collect()
    }

    /// Crew `crew` as its Pane reads it.
    async fn crew(&self, crew: &Crew) -> CrewView {
        let params = json!({ "crew": crew.id });
        let read = self.call(self.person(), "agents.crew", params).await;
        serde_json::from_value(read.unwrap()).unwrap()
    }
}

/// `stands` as it is but for what calls and since when, which it says just
/// where a Task calls.
fn whatever_since(stands: &Value) -> Value {
    let mut stands = stands.clone();
    for says in ["since", "by"] {
        let said = stands.as_object_mut().unwrap().remove(says);
        assert_eq!(said.is_some(), stands.get("calls").is_some(), "{stands}");
    }
    stands
}

/// Where a Task stands as the engine last said it by `thread.stands`:
/// open while none was said of it.
async fn said_to_stand(world: &World, thread: &Value) -> Value {
    let said = world.facts("thread.stands").await;
    let last = said.iter().rfind(|fact| fact.payload["thread"] == *thread);
    last.map_or(json!({ "stand": "open" }), |fact| {
        fact.payload["stands"].clone()
    })
}

/// Where `thread` stands, once the engine said it: it says it after the
/// change that moved the Task, so a test waits for what a list read says.
async fn stands_said(world: &World, thread: &Value) -> Value {
    let listed = json!(world.listed(thread).await.stands);
    for _ in 0..500 {
        if said_to_stand(world, thread).await == listed {
            return listed;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("the engine did not say that the Task stands {listed}");
}

/// Makes `task` an Arc that hears the Projects in `hears`, or all, and
/// asked for no news of other Tasks.
async fn arc_alone(world: &World, task: &Value, hears: Option<&Vec<ProjectId>>) {
    let mut params = json!({ "task": task, "arc": true });
    if let Some(hears) = hears {
        params["hears"] = json!(hears);
    }
    let made = arc_asked(world, world.person(), world.project, params);
    made.await.unwrap();
}

/// Makes `task` of `world` an Arc of its Person's, as they do, hearing the
/// Projects of `hears`, or every Project with none.
async fn make_arc(world: &World, task: &Value, hears: Option<Vec<ProjectId>>) {
    arc_alone(world, task, hears.as_ref()).await;
    let Some(hears) = hears else {
        asks(world, task, json!({ "tasks": "person" })).await;
        return;
    };
    for project in hears {
        asks(
            world,
            task,
            json!({ "tasks": "project", "project": project }),
        )
        .await;
    }
}

/// How many waits a Task has that a turn's end waits for: all but what an
/// Arc asked to be told of other Tasks (ADR 0220).
fn waits_on(listed: &banda_agents::model::ListedThread) -> usize {
    let on = listed.waits.iter().filter(|on| on.holds());
    on.count()
}

/// `arc`'s Agent asks `wait` for `news` of other Tasks, or for less.
async fn asks(world: &World, arc: &Value, news: Value) -> Value {
    let agent = agent_of(&world.thread(arc).await);
    world.call(agent, "agents.wait", news).await.unwrap()
}

/// Banda's lines in `view`, as its Agent reads them, that name `task`,
/// but the one that tells a Task made an Arc where its Memory is, which
/// names its own. Its Person reads none of the IDs (#4581).
fn woken_for(view: &ThreadView, task: &Value) -> usize {
    let task = task.as_str().unwrap();
    let theirs = notices(view);
    let id = |said: &String| said.contains(task) || said.contains("your Person's Project");
    assert!(!theirs.iter().any(id), "the Person reads an ID: {theirs:?}");
    agent_reads(view)
        .iter()
        .filter(|said| said.contains(task) && !said.starts_with("This Task is an Arc now"))
        .count()
}

/// The Tasks Banda's lines in `view` are of, by their IDs alone: for its
/// Person's window to name, none of their words (#4613).
fn lines_of(view: &ThreadView) -> Vec<Value> {
    let of = |item: &Item| match &item.body {
        Body::Notice { task: Some(of), .. } => Some(json!(of)),
        _ => None,
    };
    view.items.iter().filter_map(of).collect()
}

/// Banda's lines in `view` as its Person reads them, with the Task each
/// is of, if one: no ID, and none of its Agent's own notes (#4731).
fn person_lines(view: &ThreadView) -> Vec<(String, Option<Value>)> {
    let line = |item: &Item| match &item.body {
        Body::Notice { text, task, .. } => Some((text.clone(), task.map(|task| json!(task)))),
        _ => None,
    };
    view.items.iter().filter_map(line).collect()
}

/// Banda's lines in `view` as its Agent reads them, where it reads other
/// words than its Person (#4129, #4581).
fn agent_reads(view: &ThreadView) -> Vec<String> {
    let reads = |item: &Item| match &item.body {
        Body::Notice { text, agent, .. } => Some(agent.as_deref().unwrap_or(text).to_owned()),
        _ => None,
    };
    view.items.iter().filter_map(reads).collect()
}

/// Makes `task`, of the Project `sql` is of, one `who` began.
fn began_by(sql: &rusqlite::Connection, task: &Value, who: &Participant) {
    let who = serde_json::to_string(who).unwrap();
    let began = "UPDATE agents_threads SET author = ?1 WHERE id = ?2";
    let began = sql.execute(began, [&who, task.as_str().unwrap()]);
    assert_eq!(began.unwrap(), 1);
}

/// The words of a refusal, which must be `Forbidden`.
fn forbidden(read: Result<Value, banda_kernel::Refusal>) -> String {
    let refused = read.unwrap_err();
    assert_eq!(refused.code, Code::Forbidden, "{refused:?}");
    refused.message
}

/// arc and the Mac start again, the road between them away or not, with
/// `kept`, the owner, arc's Project and the Mac's Home: arc's Project,
/// for the caller to keep open, and that Home, where its Arc is.
async fn again(
    arc: &Path,
    mac: &Path,
    kept: &(PersonId, ProjectId, ProjectId),
    away: bool,
) -> (World, World) {
    let agents = |name: &str| {
        let root = if name == "arc" { arc } else { mac };
        named(name).config_in(tells_all(root))
    };
    again_with(arc, mac, kept, away, agents).await
}

/// The same, each machine's module as `agents` makes it from its name.
async fn again_with(
    arc: &Path,
    mac: &Path,
    kept: &(PersonId, ProjectId, ProjectId),
    away: bool,
    agents: impl Fn(&str) -> Agents,
) -> (World, World) {
    let (on_arc, home, _) = again_on(arc, mac, kept, away, agents).await;
    (on_arc, home)
}

/// The same, with the switches of the road from arc to the Mac.
async fn again_on(
    arc: &Path,
    mac: &Path,
    kept: &(PersonId, ProjectId, ProjectId),
    away: bool,
    agents: impl Fn(&str) -> Agents,
) -> (World, World, Switches) {
    let (owner, on_arc, home) = *kept;
    let open = |kernel, project| World {
        kernel,
        owner,
        project,
        harness: "fake".into(),
    };
    let on_arc = open(World::open_with(arc, owner, agents("arc")).await, on_arc);
    let home = open(World::open_with(mac, owner, agents("m1pro")).await, home);
    let (to_mac, to_arc) = (Switches::default(), Switches::default());
    to_mac.away.store(away, SeqCst);
    to_arc.away.store(away, SeqCst);
    joined(&on_arc, &home, to_mac.clone(), to_arc);
    (on_arc, home, to_mac)
}

/// Seals a Project's file with nothing: the kernel's part of it alone.
struct InTheClear;

struct Clear(Box<dyn std::io::Write + Send>);

impl std::io::Write for Clear {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.write(bytes)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.0.flush()
    }
}

impl banda_kernel::Sealing for Clear {
    fn finish(mut self: Box<Self>) -> std::io::Result<()> {
        self.0.flush()
    }
}

impl banda_kernel::Sealer for InTheClear {
    fn seal(
        &self,
        _: PersonId,
        _: &[PersonId],
        to: Box<dyn std::io::Write + Send>,
    ) -> Result<Box<dyn banda_kernel::Sealing>, banda_kernel::Refusal> {
        Ok(Box::new(Clear(to)))
    }

    fn host_key(&self) -> String {
        "this machine".to_owned()
    }

    fn open(
        &self,
        from: Box<dyn std::io::Read + Send>,
        _: &banda_kernel::Opening,
    ) -> Result<Box<dyn std::io::Read + Send>, banda_kernel::Refusal> {
        Ok(from)
    }

    fn wrapped(
        &self,
        _: Box<dyn std::io::Read + Send>,
    ) -> Result<Vec<banda_kernel::Wrapped>, banda_kernel::Refusal> {
        Ok(Vec::new())
    }

    fn machine_key(&self) -> Result<String, banda_kernel::Refusal> {
        Ok("this machine's".to_owned())
    }

    fn seal_to(
        &self,
        _: &str,
        to: Box<dyn std::io::Write + Send>,
    ) -> Result<Box<dyn banda_kernel::Sealing>, banda_kernel::Refusal> {
        Ok(Box::new(Clear(to)))
    }
}

impl World {
    async fn backup(&self, root: &Path) -> PathBuf {
        // No git here, so its folder stays out of the file.
        std::fs::write(self.folder().await.join("plain"), "").unwrap();
        let file = root.join("work.banda");
        let made = std::fs::File::create(&file).unwrap();
        let whose = banda_kernel::SealedFor::Person(self.owner);
        self.kernel.pack(self.project, whose, made).await.unwrap();
        file
    }

    async fn restore(&self, file: PathBuf, folder: PathBuf, anew: bool) -> World {
        let landing = banda_kernel::Landing {
            folder,
            anew,
            trusted: true,
            by: self.person(),
        };
        let from = std::fs::File::open(&file).unwrap();
        let phrase = banda_kernel::Opening::Phrase(String::new());
        let (_, restored) = self.kernel.unpack(from, phrase, landing).await.unwrap();
        assert_eq!(restored.id != self.project, anew);
        self.of(restored.id)
    }

    /// This Project backed up as it is now, and restored beside itself as
    /// a copy (ADR 0184, decision 6).
    async fn restored_beside(&self, root: &Path) -> World {
        self.restore(self.backup(root).await, root.join("Copy"), true)
            .await
    }

    /// Lets the queue of `thread` go on, as its Person does.
    async fn resumes(&self, thread: &Value) {
        let thread = json!({ "thread": thread });
        let resumed = self.call(self.person(), "agents.resume", thread);
        resumed.await.unwrap();
    }
}

/// A machine's door to its devices that keeps none, and says what IDs the
/// Person of its network goes by.
struct Named(tokio::sync::watch::Receiver<Vec<PersonId>>);

impl banda_kernel::devices::Devices for Named {
    fn host_key(&self) -> [u8; 32] {
        [0; 32]
    }

    fn sign(&self, _: &[u8]) -> [u8; 64] {
        [0; 64]
    }

    fn device(&self, _: banda_kernel::DeviceId) -> Option<banda_kernel::devices::Device> {
        None
    }

    fn removals(&self) -> tokio::sync::watch::Receiver<u64> {
        tokio::sync::watch::channel(0).1
    }

    fn whose_network(&self) -> tokio::sync::watch::Receiver<Vec<PersonId>> {
        self.0.clone()
    }
}

/// The Project `project` of `root`, opened as the machine of `owner`.
async fn opened_as(root: &Path, owner: PersonId, project: ProjectId) -> World {
    opened_with(root, owner, project, Agents::new(harnesses())).await
}

/// As [`opened_as`], by `agents`.
async fn opened_with(root: &Path, owner: PersonId, project: ProjectId, agents: Agents) -> World {
    opened_named(root, owner, project, agents, Vec::new()).await
}

/// As [`opened_with`], the kernel knowing the owner by `names` too.
async fn opened_named(
    root: &Path,
    owner: PersonId,
    project: ProjectId,
    agents: Agents,
    names: Vec<PersonId>,
) -> World {
    let agents = agents.config_in(tells_all(root));
    let named = |kernel: banda_kernel::KernelBuilder| kernel.also_named(names);
    let opened = World::open_beside(root, owner, agents, holds(), named);
    World {
        kernel: opened.await.0,
        owner,
        project,
        harness: "fake".to_owned(),
    }
}

/// How often `view` says a line that starts with `line`.
fn says(view: &ThreadView, line: &str) -> usize {
    let said = notices(view).into_iter();
    said.filter(|notice| notice.starts_with(line)).count()
}
