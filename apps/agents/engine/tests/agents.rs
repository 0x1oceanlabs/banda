//! The agents module through the kernel's interface, with the fake agent
//! from `tools/fake-agent` as the Harness: a real process speaking ACP.

use banda_agents::model::{
    Body, Choice, Crew, CrewState, CrewView, Exit, Failure, Item, ItemId, Mode, Now, Offer,
    OptionValue, Posted, QuestionState, SentTo, Settings, StepState, Subagent, SubagentId,
    SubagentState, SubagentView, TaskKind, ThreadList, ThreadView, ToolContent, ToolKind,
    ToolStatus, TurnId, TurnState, Wake,
};
#[cfg(unix)]
use banda_agents::model::{Field, Input};
use banda_agents::{Agents, Pipe, chosen_modes};
#[cfg(unix)]
use banda_environments::How;
use banda_environments::{Asks, Local, Recorded};
use banda_harnesses::{Cli, Harness, Harnesses, HarnessesModule, account_changed};
#[cfg(unix)]
use banda_kernel::Whose;
use banda_kernel::{
    AgentId, Caller, Code, CommandId, EventFilter, Fence, FenceLayer, FenceWhy, Holes, Kernel,
    Participant, PersonId, ProjectId, Working,
};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::SeqCst};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

/// A fact by its kind's string, at version 1, as a fake part writes
/// another part's: a test's own declaration ([`banda_kernel::Declared`]).
struct Raw<'a>(&'a str, &'a Value);

impl banda_kernel::Declared for Raw<'_> {
    fn declared(self) -> Result<(String, u32, Value), banda_kernel::Error> {
        Ok((self.0.to_owned(), 1, self.1.clone()))
    }
}

/// Builds the fake agent once, next to this test's own binary.
fn fake_agent() -> PathBuf {
    static BUILT: OnceLock<PathBuf> = OnceLock::new();
    BUILT
        .get_or_init(|| {
            let status = std::process::Command::new(env!("CARGO"))
                .args(["build", "-q", "-p", "banda-fake-agent"])
                .status()
                .expect("cargo runs");
            assert!(status.success(), "the fake agent builds");
            let deps = std::env::current_exe().unwrap();
            let profile = deps.parent().and_then(Path::parent).unwrap();
            profile.join("banda-fake-agent")
        })
        .clone()
}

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
            "network" => banda_kernel::Scope::Machine,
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
/// many checkpoints it has, the Project it was read in, the view, and
/// where in that Project's log it stood.
type Last<V> = Mutex<BTreeMap<String, (usize, ProjectId, V, i64)>>;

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
            .module(HarnessesModule::new(agents.harnesses()))
            .module(agents)
            .module(Telling("git", "git.acted"))
            .module(Telling("browser", "browser.lent"))
            .module(Telling("pulls", "checks.failed"))
            .module(Telling("network", "met"))
            .open()
            .await
            .unwrap();
        (kernel, asks)
    }

    async fn new(root: &Path) -> World {
        World::new_with(root, Agents::new(harnesses())).await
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
        let (n, start, from) = {
            let mut last = last.lock().unwrap();
            let Some((n, project, before, from)) = last.get_mut(id) else {
                last.insert(id.to_owned(), (0, self.project, now.clone(), at));
                return;
            };
            // A Thread moved to another Project (ADR 0098) is read there
            // whole: its views here and there stand in two logs, and no
            // facts lead from one to the other.
            if *project != self.project {
                *project = self.project;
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

/// A session may read the files Banda keeps for the Project's messages,
/// which are in the Project's data, not its folder (ADR 0026).
#[tokio::test]
async fn a_session_may_read_the_files_kept_for_its_messages() {
    let root = tempfile::tempdir().unwrap();
    let roots = root.path().join("roots.json");
    let agents = Agents::new(harnesses_with(&[(
        "FAKE_AGENT_ROOTS",
        roots.to_str().unwrap(),
    )]));
    let world = World::new_with(root.path(), agents).await;
    ask_session(&world, None).await;
    let given: Vec<PathBuf> = serde_json::from_slice(&std::fs::read(&roots).unwrap()).unwrap();
    assert_eq!(given, [project_data(root.path()).join("files")]);
}

#[tokio::test]
async fn a_message_gets_the_agents_reply() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let sent = world.send(None, "hello there").await;
    let view = world
        .until(&sent["task"], |v| {
            state(v, &sent["turn"]) == Some(TurnState::Done)
        })
        .await;
    assert_eq!(view.thread.title, "hello there");
    assert_eq!(
        texts(&view),
        [
            "message: hello there",
            "thought: Reading the request.",
            "message: You said: hello there",
        ]
    );
    assert!(matches!(view.items[2].author, Participant::Agent(_)));
    // The turn keeps the account it ran on, its Thread's (ADR 0078).
    assert_eq!(view.turns[0].harness.as_deref(), Some("fake"));

    let project = world.kernel.project(world.project).await.unwrap();
    let events = (project.events_after(0, Default::default(), 100).await).unwrap();
    let started = events.iter().find(|e| e.kind == "turn.started").unwrap();
    assert_eq!(started.payload["harness"], "fake", "the fact says it too");
    let mut kinds: Vec<String> = events.into_iter().map(|e| e.kind).collect();
    // The Harness says its slash commands as its session opens: in the
    // turn's first offer, or in another later, as it is quick.
    let mut offered = false;
    kinds.retain(|kind| kind != "thread.offered" || !std::mem::replace(&mut offered, true));
    // Where it stands is said after each change, when the engine comes to
    // it (ADR 0169): `where_a_task_stands_is_said_after_each_change` has it.
    kinds.retain(|kind| kind != "thread.stands");
    assert_eq!(
        kinds,
        [
            "thread.started",
            "message.posted",
            // What a Person may do in it, said as each turn moves (ADR
            // 0170, decision 2).
            "thread.can",
            "turn.started",
            "thread.can",
            "thread.offered",
            "thought.grew",
            "reply.grew",
            "turn.ended",
            "thread.can",
        ]
    );
}

/// A word of a reply finds its Thread, through the walls the kernel puts
/// around the module's tables, with the line it is in (ADR 0098,
/// decision 17).
#[tokio::test]
async fn the_words_of_a_reply_find_its_thread_with_their_line() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let done = |sent: &Value| {
        let turn = sent["turn"].clone();
        move |v: &ThreadView| state(v, &turn) == Some(TurnState::Done)
    };
    let sent = world.send(None, "Посади ёлку у дома").await;
    world.until(&sent["task"], done(&sent)).await;
    let other = world.send(None, "something else").await;
    world.until(&other["task"], done(&other)).await;
    let search = |words: &str| {
        let words = json!({ "words": words });
        world.call(world.person(), "agents.search", words)
    };
    let found = search("said елку").await.unwrap();
    let found = found.as_array().unwrap();
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0]["thread"], sent["task"]);
    assert_eq!(found[0]["snippet"], "You said: Посади ёлку у дома");
    assert_eq!(
        found[0]["hits"],
        json!([{ "from": 4, "to": 8 }, { "from": 17, "to": 21 }])
    );
    let view = world.thread(&sent["task"]).await;
    let reply = view.items.last().unwrap();
    assert_eq!(found[0]["item"], json!(reply.id));
    assert_eq!(found[0]["at"], json!(reply.at));
    // The start of a word finds it, in the other Thread only.
    let other_found = search("some").await.unwrap();
    assert_eq!(other_found[0]["thread"], other["task"]);
    assert_eq!(other_found.as_array().unwrap().len(), 1);
    assert_eq!(search("zed").await.unwrap(), json!([]));
}

/// Once a Person takes a message back before it runs, its Thread shows it
/// nowhere, and the search finds it nowhere either.
#[tokio::test]
async fn a_message_taken_back_is_found_no_more() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let wait = world.waiting(None).await;
    let taken = world.send(Some(&wait["task"]), "a walrus after all").await;
    let search = || {
        let words = json!({ "words": "walrus" });
        world.call(world.person(), "agents.search", words)
    };
    let found = search().await.unwrap();
    assert_eq!(found.as_array().unwrap().len(), 1, "while it waits");
    world
        .on_turn("agents.withdraw", &taken["turn"])
        .await
        .unwrap();
    assert_eq!(search().await.unwrap(), json!([]));
}

/// A Thread its Person deleted is found no more, and the others are
/// (ADR 0098, decisions 14 and 17).
#[tokio::test]
async fn a_deleted_thread_is_found_no_more() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (gone, _) = world.finish(None, "remember the heron").await;
    let (kept, _) = world.finish(None, "the heron again").await;
    let search = || {
        let words = json!({ "words": "heron" });
        world.call(world.person(), "agents.search", words)
    };
    assert_eq!(search().await.unwrap().as_array().unwrap().len(), 2);
    let person = world.person();
    world.archive(person, &gone, true).await.unwrap();
    world.delete(person, &gone).await.unwrap();
    let found = search().await.unwrap();
    let threads: Vec<&Value> = found
        .as_array()
        .unwrap()
        .iter()
        .map(|f| &f["thread"])
        .collect();
    assert_eq!(threads, [&kept]);
}

#[tokio::test]
async fn an_account_counts_its_threads_now_its_last_turn_and_its_turns_since() {
    let root = tempfile::tempdir().unwrap();
    let second = Harness {
        id: "fake-b".into(),
        ..fake_with(&[])
    };
    let agents = Agents::new(Harnesses::new(vec![fake_with(&[]), second]));
    let world = World::new_with(root.path(), agents).await;
    let done = async |sent: Value| {
        world
            .until(&sent["task"], |v| {
                state(v, &sent["turn"]) == Some(TurnState::Done)
            })
            .await
    };
    let first = world.send(None, "one").await;
    done(first.clone()).await;
    done(world.send(Some(&first["task"]), "two").await).await;
    let on_b = json!({ "harness": "fake-b", "text": "three" });
    let other = world
        .call(world.person(), "agents.send", on_b)
        .await
        .unwrap();
    let view = done(other.clone()).await;
    // An archived Thread is not one of the account's now; its turns count.
    world
        .archive(world.person(), &other["task"], true)
        .await
        .unwrap();

    let accounts = async |since: i64| {
        let asked = json!({ "since": since });
        let uses = world.call(world.person(), "agents.accounts", asked).await;
        let uses = uses.unwrap();
        let uses = uses.as_array().unwrap().clone();
        uses.into_iter()
            .map(|u| {
                let name = u["harness"].as_str().unwrap().to_owned();
                (
                    name,
                    u["threads"].clone(),
                    u["turns"].clone(),
                    u["last"].clone(),
                )
            })
            .collect::<Vec<_>>()
    };
    let all = accounts(0).await;
    let names: Vec<_> = all.iter().map(|(name, ..)| name.as_str()).collect();
    assert_eq!(names, ["fake", "fake-b"]);
    assert_eq!((&all[0].1, &all[0].2), (&json!(1), &json!(2)));
    assert_eq!((&all[1].1, &all[1].2), (&json!(0), &json!(1)));
    let began = view.turns[0].started.unwrap();
    assert_eq!(all[1].3, json!(began), "its latest turn began then");

    let later = accounts(began + 60_000).await;
    assert_eq!(later[0].2, json!(0), "no turn began since");
    assert_eq!(later[0].1, json!(1), "its Tasks stay");
}

#[tokio::test]
async fn a_question_waits_for_a_person_and_offers_every_answer_of_the_harness() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let sent = world.send(None, "please ask first").await;
    let view = world
        .until(&sent["task"], |v| {
            v.items.iter().any(|i| {
                matches!(
                    i.body,
                    Body::Question {
                        state: QuestionState::Open,
                        ..
                    }
                )
            })
        })
        .await;
    let question = view.items.last().unwrap();
    let Body::Question { title, choices, .. } = &question.body else {
        panic!("a Question")
    };
    assert_eq!(title, "Run a check");
    let ids: Vec<_> = choices.iter().map(|c| (c.id.as_str(), c.always)).collect();
    assert_eq!(ids, [("allow", false), ("always", true), ("reject", false)]);

    let by_agent = world
        .call(
            world.agent(),
            "agents.answer",
            json!({ "item": question.id, "choice": "allow" }),
        )
        .await;
    assert_eq!(by_agent.unwrap_err().code, Code::Forbidden);
    let unknown = world
        .call(
            world.person(),
            "agents.answer",
            json!({ "item": question.id, "choice": "maybe" }),
        )
        .await;
    assert_eq!(unknown.unwrap_err().code, Code::Invalid);
    world
        .call(
            world.person(),
            "agents.answer",
            json!({ "item": question.id, "choice": "always" }),
        )
        .await
        .unwrap();

    let view = world
        .until(&sent["task"], |v| {
            state(v, &sent["turn"]) == Some(TurnState::Done)
        })
        .await;
    assert_eq!(
        texts(&view),
        [
            "message: please ask first",
            "tool: Run a check (Done)",
            "question: Run a check (Answered)",
            "message: The check passed.",
        ]
    );
}

#[tokio::test]
async fn the_list_says_where_each_threads_work_stands() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let sent = world.send(None, "please ask first").await;
    let view = world.until(&sent["task"], asking).await;
    let (question, _) = open(&view).unwrap();
    let turn = serde_json::from_value(sent["turn"].clone()).unwrap();
    let listed = world.threads().await.threads.remove(0);
    let latest = listed.latest.clone().unwrap();
    assert_eq!((latest.turn, latest.state), (turn, TurnState::Running));
    assert!(latest.began > 0, "it says when it began");
    assert_eq!(listed.message.as_deref(), Some("please ask first"));
    let asking: Vec<_> = listed.asking.iter().map(|a| a.item).collect();
    assert_eq!(asking, [question], "it waits for its Person");
    assert!(!listed.asking[0].title.is_empty(), "and says what it asks");

    world
        .call(
            world.person(),
            "agents.answer",
            json!({ "item": question, "choice": "allow" }),
        )
        .await
        .unwrap();
    world
        .until(&sent["task"], |v| {
            state(v, &sent["turn"]) == Some(TurnState::Done)
        })
        .await;
    let listed = world.threads().await.threads.remove(0);
    assert_eq!(listed.latest.map(|l| l.state), Some(TurnState::Done));
    assert!(listed.asking.is_empty(), "the answer was all it asked");
}

/// Each turn that runs counts in the engine's count of what is at work,
/// which keeps the machine awake: one that waits for a message, and one
/// that waits on its Person's Question, until each ends (ADR 0097,
/// decision 1).
#[tokio::test]
async fn a_turn_counts_as_at_work_while_it_waits_on_its_person_until_it_ends() {
    let root = tempfile::tempdir().unwrap();
    let working = Working::new();
    let mut count = working.count();
    let agents = Agents::new(harnesses()).counted_in(working);
    let world = World::new_with(root.path(), agents).await;
    assert_eq!(*count.borrow_and_update(), 0);

    let waits = world.send(None, "wait").await;
    world
        .until(&waits["task"], |v| {
            texts(v).contains(&"message: Waiting.".to_owned())
        })
        .await;
    let asks = world.send(None, "please ask first").await;
    let view = world.until(&asks["task"], asking).await;
    let (question, _) = open(&view).unwrap();
    assert_eq!(*count.borrow_and_update(), 2, "both run, waiting");

    world
        .call(
            world.person(),
            "agents.answer",
            json!({ "item": question, "choice": "allow" }),
        )
        .await
        .unwrap();
    let at_most = |n: usize| {
        let mut count = count.clone();
        async move {
            let counted = count.wait_for(|count| *count <= n);
            tokio::time::timeout(Duration::from_secs(10), counted)
                .await
                .expect("the count falls")
                .map(|count| *count)
                .unwrap()
        }
    };
    assert_eq!(at_most(1).await, 1, "the answered turn ended");
    world
        .call(
            world.person(),
            "agents.stop",
            json!({ "turn": waits["turn"] }),
        )
        .await
        .unwrap();
    assert_eq!(at_most(0).await, 0, "the stopped one too");
    let view = world.thread(&asks["task"]).await;
    assert_eq!(state(&view, &asks["turn"]), Some(TurnState::Done));
}

#[tokio::test]
async fn a_turn_its_harness_cancels_unasked_fails_rather_than_stops() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let sent = world.send(None, "quit now").await;
    let view = world
        .until(&sent["task"], |v| {
            state(v, &sent["turn"]) == Some(TurnState::Failed)
        })
        .await;
    assert_eq!(
        view.turns[0].reason.as_deref(),
        Some("The Agent's program ended the turn by itself.")
    );
}

/// A Person's Stop always ends (ADR 0109, decision 4): a Harness that
/// does not end a stopped turn is no longer waited for once the grace
/// passed. The turn ends as stopped with what it said, its end says why,
/// and the Task takes its next message in a new process.
#[tokio::test]
async fn a_stop_its_harness_never_answers_ends_after_the_grace() {
    let root = tempfile::tempdir().unwrap();
    let agents = Agents::new(harnesses()).stop_ends_after(Duration::from_millis(300));
    let world = World::new_with(root.path(), agents).await;
    let (task, view) = world.finish(None, "which session").await;
    let before = last_reply(&view);
    stop_unhearing(&world, &task, || async {}).await;

    let after = world.finish(Some(&task), "which session").await.1;
    assert_ne!(process(&last_reply(&after)), process(&before), "{before}");
}

/// A process another Task's turn works in is kept, as a stopped turn its
/// Harness did not end is let go there: that turn ends as its own, and
/// the stopped Task's next message runs in the same process.
#[tokio::test]
async fn a_stop_never_answered_keeps_the_process_another_task_works_in() {
    let root = tempfile::tempdir().unwrap();
    let agents = Agents::new(harnesses()).stop_ends_after(Duration::from_millis(300));
    let world = World::new_with(root.path(), agents).await;
    let (task, view) = world.finish(None, "which session").await;
    let before = last_reply(&view);
    let other = std::cell::OnceCell::new();
    stop_unhearing(&world, &task, || async {
        let slow = world.send(None, "slow please").await;
        world
            .until(&slow["task"], |v| {
                state(v, &slow["turn"]) == Some(TurnState::Running)
            })
            .await;
        other.set(slow).unwrap();
    })
    .await;

    let other = other.get().unwrap();
    world
        .until(&other["task"], |v| {
            state(v, &other["turn"]) == Some(TurnState::Done)
        })
        .await;
    let after = world.finish(Some(&task), "which session").await.1;
    assert_eq!(process(&last_reply(&after)), process(&before), "{before}");
}

/// The process a `which session` reply names.
fn process(reply: &str) -> String {
    reply.rsplit(' ').next().unwrap().to_owned()
}

/// Sends `unhearing` into `task`, does `meanwhile` once it works, stops it, and
/// sees it end as stopped with what it said, and its end say why.
async fn stop_unhearing<F: Future<Output = ()>>(
    world: &World,
    task: &Value,
    meanwhile: impl FnOnce() -> F,
) {
    let unhearing = world.send(Some(task), "unhearing please").await;
    world
        .until(task, |v| texts(v).iter().any(|t| t == "message: working "))
        .await;
    meanwhile().await;
    let stop = json!({ "turn": unhearing["turn"] });
    world
        .call(world.person(), "agents.stop", stop)
        .await
        .unwrap();
    let view = world
        .until(task, |v| {
            state(v, &unhearing["turn"]) == Some(TurnState::Stopped)
        })
        .await;
    assert!(
        texts(&view).contains(&"message: working ".to_owned()),
        "it kept what it said"
    );
    let ended = (view.turns.iter()).find(|turn| json!(turn.id) == unhearing["turn"]);
    let said = ended.unwrap().reason.as_deref().unwrap_or_default();
    assert!(said.starts_with("The Agent did not stop in time"), "{said}");
}

#[tokio::test]
async fn turns_wait_in_order_and_stop_before_or_while_they_run() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let slow = world.send(None, "slow please").await;
    let waiting = world.send(Some(&slow["task"]), "hello").await;
    let view = world
        .until(&slow["task"], |v| {
            state(v, &slow["turn"]) == Some(TurnState::Running)
        })
        .await;
    assert_eq!(state(&view, &waiting["turn"]), Some(TurnState::Queued));

    world
        .call(
            world.person(),
            "agents.stop",
            json!({ "turn": waiting["turn"] }),
        )
        .await
        .unwrap();
    let view = world.thread(&slow["task"]).await;
    assert_eq!(
        state(&view, &waiting["turn"]),
        Some(TurnState::Stopped),
        "a waiting turn stops at once"
    );

    world
        .until(&slow["task"], |v| {
            texts(v).iter().any(|t| t.starts_with("message: 0 "))
        })
        .await;
    world
        .call(
            world.person(),
            "agents.stop",
            json!({ "turn": slow["turn"] }),
        )
        .await
        .unwrap();
    let view = world
        .until(&slow["task"], |v| {
            state(v, &slow["turn"]) == Some(TurnState::Stopped)
        })
        .await;
    let replies = texts(&view);
    assert!(
        replies.iter().all(|t| !t.contains("You said")),
        "the stopped turn never ran: {replies:?}"
    );
}

#[tokio::test]
async fn a_harness_that_dies_fails_its_turn_and_the_next_turn_starts_it_again() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let crash = world.send(None, "crash now").await;
    let view = world
        .until(&crash["task"], |v| {
            state(v, &crash["turn"]) == Some(TurnState::Failed)
        })
        .await;
    assert_eq!(view.turns[0].failure, Some(Failure::HarnessStopped));
    assert_eq!(
        view.turns[0].reason.as_deref(),
        Some("Fake stopped while it worked.")
    );

    let again = world.send(Some(&crash["task"]), "hello again").await;
    let view = world
        .until(&crash["task"], |v| {
            state(v, &again["turn"]) == Some(TurnState::Done)
        })
        .await;
    assert_eq!(
        texts(&view).last().unwrap(),
        "message: You said: hello again"
    );
}

#[test]
fn a_thread_on_a_harness_this_computer_lacks_fails_plainly() {
    let root = tempfile::tempdir().unwrap();
    let runtime = || tokio::runtime::Runtime::new().unwrap();
    let first = runtime();
    let (owner, project, thread) = first.block_on(async {
        let world = World::new(root.path()).await;
        let params = json!({ "harness": "elsewhere", "text": "hello" });
        let refused = world
            .call(world.person(), "agents.send", params)
            .await
            .unwrap_err();
        assert_eq!(
            refused.message,
            "This computer has no Agent named \"elsewhere\"."
        );
        let (thread, _) = world.finish(None, "hello").await;
        (world.owner, world.project, thread)
    });
    first.shutdown_timeout(Duration::from_secs(5));
    let_go(root.path());
    runtime().block_on(async {
        // The machine's list lost the Harness the Thread started on.
        let none = Agents::new(Harnesses::new(Vec::new()));
        let kernel = World::open_with(root.path(), owner, none).await;
        let world = World {
            kernel,
            owner,
            project,
            harness: "fake".to_owned(),
        };
        let sent = world.send(Some(&thread), "again").await;
        let view = world
            .until(&thread, |v| {
                state(v, &sent["turn"]) == Some(TurnState::Failed)
            })
            .await;
        assert_eq!(
            view.turns[1].reason.as_deref(),
            Some("This computer has no Agent named \"fake\".")
        );
    });
}

#[test]
fn a_restart_closes_the_question_of_the_turn_it_cut_and_goes_on_with_it() {
    let root = tempfile::tempdir().unwrap();
    let runtime = || tokio::runtime::Runtime::new().unwrap();

    let before = runtime();
    let (owner, project, thread, turn) = before.block_on(async {
        let world = World::new(root.path()).await;
        let sent = world.send(None, "ask before you check").await;
        world
            .until(&sent["task"], |v| {
                v.items
                    .iter()
                    .any(|i| matches!(i.body, Body::Question { .. }))
            })
            .await;
        (
            world.owner,
            world.project,
            sent["task"].clone(),
            sent["turn"].clone(),
        )
    });
    // The engine stops: its tasks end and the Harness's process goes.
    before.shutdown_timeout(Duration::from_secs(5));
    let_go(root.path());

    runtime().block_on(async {
        let kernel = World::open(root.path(), owner).await;
        let view = kernel
            .call(
                Participant::Person(owner),
                "agents.task",
                Some(project),
                None,
                json!({ "thread": thread }),
            )
            .await
            .unwrap();
        let view: ThreadView = serde_json::from_value(view).unwrap();
        // It waits to go on, first, as the engine's outbox starts it.
        assert_eq!(state(&view, &turn), Some(TurnState::Queued));
        let asked = view.items.iter().find_map(|item| match &item.body {
            Body::Question { state, .. } => Some(*state),
            _ => None,
        });
        assert_eq!(asked, Some(QuestionState::Closed));
    });
}

#[tokio::test]
async fn threads_of_one_agent_run_side_by_side() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let slow = world.send(None, "slow please").await;
    world
        .until(&slow["task"], |v| {
            state(v, &slow["turn"]) == Some(TurnState::Running)
        })
        .await;
    let other = world.send(None, "hello").await;
    world
        .until(&other["task"], |v| {
            state(v, &other["turn"]) == Some(TurnState::Done)
        })
        .await;
    let view = world.thread(&slow["task"]).await;
    assert_eq!(
        state(&view, &slow["turn"]),
        Some(TurnState::Running),
        "the other Task did not wait for the slow one"
    );
}

#[tokio::test]
async fn threads_on_one_harness_share_its_process() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (_, (first, process)) = ask_session(&world, None).await;
    let (_, (second, same)) = ask_session(&world, None).await;
    assert_ne!(first, second, "each Task has its own session");
    assert_eq!(process, same, "in one process");
}

/// Waits until no Project under `root` is still held: the kernel lets go
/// of a Project's lock a moment after its runtime ends, and one opened
/// over the same folder before that is refused as open in another
/// Banda. The machine's own scope holds a lock too.
fn let_go(root: &Path) {
    // Why a Project did not open as the engine starts again, which the
    // kernel only logs: a test that then finds no Project says it (#2818).
    let _ = tracing_subscriber::fmt()
        .with_env_filter("banda_kernel=error")
        .with_test_writer()
        .try_init();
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

/// As [`across_a_restart`], the engine's fence `fences.0` before and
/// `fences.1` after.
fn across_a_restart_fenced<T>(
    root: &Path,
    agents: impl Fn() -> Agents,
    fences: (Fence, Fence),
    before: impl AsyncFnOnce(&World) -> T,
    after: impl AsyncFnOnce(&World, T),
) {
    let runtime = || tokio::runtime::Runtime::new().unwrap();
    let first = runtime();
    let (owner, project, harness, kept) = first.block_on(async {
        let world = fenced_world(root, agents(), fences.0).await;
        let kept = before(&world).await;
        (world.owner, world.project, world.harness.clone(), kept)
    });
    first.shutdown_timeout(Duration::from_secs(5));
    let_go(root);
    runtime().block_on(async {
        let (kernel, _) = World::open_fenced(root, owner, agents(), fences.1).await;
        let world = World {
            kernel,
            owner,
            project,
            harness,
        };
        after(&world, kept).await;
    });
}

#[test]
fn a_thread_continues_its_session_after_a_restart() {
    let root = tempfile::tempdir().unwrap();
    across_a_restart(
        root.path(),
        || Agents::new(harnesses()),
        async |world| ask_session(world, None).await,
        async |world, (thread, (session, process))| {
            let (_, (again, other)) = ask_session(world, Some(&thread)).await;
            assert_ne!(process, other, "a new process");
            assert_eq!(session, again, "continues the Task's session");
            let view = world.thread(&thread).await;
            assert!(
                texts(&view).iter().all(|t| !t.starts_with("notice:")),
                "and says nothing about it: {:?}",
                texts(&view)
            );
            assert_eq!(
                slash_commands(&view),
                ["review", "compact"],
                "a resumed session, which has not said its slash commands, keeps the Task's"
            );
        },
    );
}

#[test]
fn a_harness_that_lost_the_session_starts_afresh_and_says_so() {
    let root = tempfile::tempdir().unwrap();
    across_a_restart(
        root.path(),
        || Agents::new(harnesses_with(&[("FAKE_AGENT_FORGETS", "1")])),
        async |world| ask_session(world, None).await,
        async |world, (thread, (session, _))| {
            let (_, (again, _)) = ask_session(world, Some(&thread)).await;
            assert_ne!(session, again, "a new session");
            let view = world.thread(&thread).await;
            assert!(
                texts(&view)
                    .iter()
                    .any(|t| t.starts_with("moved: fake → fake Same") && t.contains("Afresh")),
                "and the Task says so: {:?}",
                texts(&view)
            );
        },
    );
}

// An Agent whose session was lost knows nothing of it: the first message
// of its new session says so, where it reads what was said and what its
// Task owes, once (#4236).
#[cfg(unix)]
#[test]
fn a_session_lost_is_told_once_where_to_read_what_was_said_and_what_it_owes() {
    let root = tempfile::tempdir().unwrap();
    across_a_restart(
        root.path(),
        || Agents::new(harnesses_with(&[("FAKE_AGENT_FORGETS", "1")])),
        async |world| {
            let (thread, _) = ask_session(world, None).await;
            let agent = Participant::Agent(world.threads().await.threads[0].agent);
            let wait = json!({ "after": "1h", "to": "show Roma the pictures" });
            world.call(agent, "agents.wait", wait).await.unwrap();
            thread
        },
        async |world, thread| {
            let (_, read) = ask_read(world, &thread).await;
            let task = thread.as_str().unwrap();
            let afresh = format!(
                "Your session started afresh: what was said before, read with Banda's `read` \
                 tool, task {task}. It answers the latest page, and `before` with an \
                 answer's `earlier` reads the page before. What your Task still owes, as Banda \
                 keeps it."
            );
            assert!(read.starts_with(&afresh), "{read}");
            assert!(
                read.contains("you meant to: show Roma the pictures."),
                "{read}"
            );
            assert!(read.ends_with(".\n\nwhat did you read"), "{read}");
            // Once: its next message reads only itself.
            let (_, read) = ask_read(world, &thread).await;
            assert_eq!(read, "what did you read");
        },
    );
}

#[tokio::test]
async fn an_idle_harness_is_let_go_and_its_threads_resume() {
    let root = tempfile::tempdir().unwrap();
    let agents = Agents::new(harnesses()).idle_after(Duration::from_millis(100));
    let world = World::new_with(root.path(), agents).await;
    let (thread, (session, process)) = ask_session(&world, None).await;
    tokio::time::sleep(Duration::from_millis(600)).await;
    let (_, (again, other)) = ask_session(&world, Some(&thread)).await;
    assert_ne!(process, other, "the idle process was let go");
    assert_eq!(session, again, "and the Task resumed its session");
}

/// The `banda` an Agent runs in its shell acts under a pass walled to its
/// Project: its process's, the same through the process's restarts, and
/// a Thread's session's own, new each time it opens, which its request
/// hands Claude Code's adapter for the session's shell. The session's
/// names its Thread; the process's, which every Thread's shell shares,
/// names none (ADR 0083, decision 2).
#[tokio::test]
async fn an_agents_shell_gets_a_pass_walled_to_its_project() {
    let root = tempfile::tempdir().unwrap();
    let shells = root.path().join("shells.json");
    let engine = "ws://127.0.0.1:4000/ws";
    let pipe = Pipe {
        program: PathBuf::from("/bin/banda"),
        engine: engine.to_owned(),
        facts: "# Banda",
        named: None,
    };
    let fake = harnesses_with(&[("FAKE_AGENT_SHELLS", shells.to_str().unwrap())]);
    // Idle long enough that the opened session, and with it its pass, is
    // still there when the checks below read it on a loaded machine
    // (#766); the sleep further down outlasts it, to see a restart.
    let agents = (Agents::new(fake).piped(pipe)).idle_after(Duration::from_millis(500));
    let world = World::new_with(root.path(), agents).await;
    let told = || -> Value {
        let told = serde_json::from_slice(&std::fs::read(&shells).unwrap()).unwrap();
        std::fs::remove_file(&shells).unwrap();
        told
    };
    let walled = |variables: &Value| {
        assert_eq!(variables["BANDA_ENGINE"], engine);
        let pass = variables["BANDA_TOKEN"].as_str().expect("a pass");
        let known = world.kernel.caller(pass).and_then(|caller| caller.only);
        let project = known.expect("the engine knows it");
        assert_eq!(project, world.project, "its Project's");
        pass.to_owned()
    };
    let thread_of = |pass: &str| json!(world.kernel.caller(pass).and_then(|caller| caller.subject));

    let (thread, (opened_as, _)) = ask_session(&world, None).await;
    let opened = told();
    let process = walled(&opened["process"]);
    let session = walled(&opened["session"]);
    assert_ne!(session, process, "a Task's session has its own");
    assert_eq!(thread_of(&session), thread, "which names its Task");
    assert_eq!(thread_of(&process), Value::Null, "and the process's none");
    // Its Agent is told Banda's facts, then where its Task is (ADR 0165).
    let prompt = opened["prompt"].as_str().expect("a system prompt");
    let where_ = "# Banda\n\n## Where this Task is\n\nThis Task is in your Person's Project ";
    assert!(prompt.starts_with(where_), "{prompt}");

    // A session aside, as for a title, is no Thread's: its shell has the
    // process's, and it is told nothing of Banda's.
    world.suggest_title(&thread).await.unwrap();
    let aside = told();
    assert_eq!(walled(&aside["process"]), process);
    assert_eq!(aside["session"], Value::Null);
    assert_eq!(aside["prompt"], Value::Null);

    tokio::time::sleep(Duration::from_millis(1500)).await;
    let (_, (resumed_as, _)) = ask_session(&world, Some(&thread)).await;
    assert_eq!(resumed_as, opened_as, "the Task resumed its session");
    let resumed = told();
    assert_eq!(
        walled(&resumed["process"]),
        process,
        "kept through a restart"
    );
    let again = walled(&resumed["session"]);
    assert_ne!(again, session, "a session opened again gets a new one");
    assert_eq!(thread_of(&again), thread, "for the same Task");
    assert_eq!(resumed["prompt"], prompt, "and is told again as it resumes");
}

/// A Harness that takes no system prompt is told nothing as one: its
/// `banda mcp` starts as ever, and says the whole brief (ADR 0165,
/// decision 2).
#[tokio::test]
async fn a_harness_that_takes_no_system_prompt_gets_the_brief_from_banda_mcp() {
    let root = tempfile::tempdir().unwrap();
    let (shells, mcp) = (
        root.path().join("shells.json"),
        root.path().join("mcp.json"),
    );
    let pipe = Pipe {
        program: PathBuf::from("/bin/banda"),
        engine: "ws://127.0.0.1:4000/ws".to_owned(),
        facts: "# Banda",
        named: None,
    };
    let fake = harnesses_with(&[
        ("FAKE_AGENT_SHELLS", shells.to_str().unwrap()),
        ("FAKE_AGENT_MCP", mcp.to_str().unwrap()),
        ("FAKE_AGENT_NO_PROMPT", "1"),
    ]);
    // The Person's words go to it as to any (ADR 0165, decision 4).
    let config = root.path().join("config");
    std::fs::create_dir_all(&config).unwrap();
    let words = "instructions = \"\"\"\nAnswer in Russian.\n\"\"\"\n";
    std::fs::write(config.join("agents.toml"), words).unwrap();
    let agents = Agents::new(fake).config_in(config).piped(pipe);
    let world = World::new_with(root.path(), agents).await;
    let (task, _) = ask_session(&world, None).await;
    let read = |file: &PathBuf| -> Value {
        serde_json::from_slice(&std::fs::read(file).unwrap()).unwrap()
    };
    assert_eq!(read(&shells)["prompt"], Value::Null);
    let server = &read(&mcp)[0];
    assert_eq!(server["args"], json!(["mcp"]));
    // Its `banda mcp` says them after the brief, with where its Task is.
    let env = server["env"].as_array().unwrap();
    let told = env
        .iter()
        .find(|v| v["name"] == "BANDA_TOLD")
        .expect("told");
    let told = told["value"].as_str().unwrap();
    assert!(told.starts_with("## Where this Task is\n\n"), "{told}");
    assert!(told.ends_with("\n## Your Person's words\n\nAnswer in Russian.\n"));
    // Its details name what it was told, and how, and keep the whole of
    // it, Banda's facts first (ADR 0165, decision 6).
    let view = (world.call(world.person(), "agents.task", json!({ "thread": task })))
        .await
        .unwrap();
    // One entry, or a page: not both (P4-1a-2).
    let entry = &view["items"][0]["id"];
    let both = json!({ "thread": task, "entry": entry, "latest": 5 });
    let refused = world.call(world.person(), "agents.task", both).await;
    assert!(refused.unwrap_err().message.contains("give one"));
    let given = &view["told"];
    assert_eq!(given["prompted"], false, "{given}");
    assert_eq!(given["words"], "Answer in Russian.".len(), "{given}");
    assert_eq!(given["project"], 0, "a Project that says none: {given}");
    assert!(given["at"].as_i64().unwrap() > 0, "{given}");
    let whole = (world.call(world.person(), "agents.told", json!({ "thread": task })))
        .await
        .unwrap();
    assert_eq!(whole, json!(format!("# Banda\n\n{told}")));
    let none = json!({ "thread": banda_agents::model::ThreadId::new() });
    // Of none, or before one opened, there is nothing to read.
    let refused = world.call(world.person(), "agents.told", none).await;
    assert_eq!(refused.unwrap_err().code, Code::NotFound);
    // And how its Agent signs what it publishes, until the file says not.
    assert!(told.contains("Made in [Banda](https://banda.so)"), "{told}");
    assert!(told.contains("Co-Authored-By: Banda"), "{told}");
    let unsigned = "signature = false\nco-author = false\n";
    std::fs::write(root.path().join("config/agents.toml"), unsigned).unwrap();
    std::fs::remove_file(&mcp).unwrap();
    ask_session(&world, None).await;
    let server = &read(&mcp)[0];
    let env = server["env"].as_array().unwrap();
    let told = env.iter().find(|v| v["name"] == "BANDA_TOLD").unwrap();
    let told = told["value"].as_str().unwrap();
    assert!(
        !told.contains("Made in") && !told.contains("Co-Authored-By"),
        "{told}"
    );
}

/// A Harness that takes a system prompt reads its Person's words in it,
/// after Banda's facts and where its Task is, then theirs for its Project
/// (ADR 0165, decisions 4 and 5).
#[tokio::test]
async fn the_persons_words_follow_banda_s_facts_in_the_system_prompt() {
    let root = tempfile::tempdir().unwrap();
    let shells = root.path().join("shells.json");
    let pipe = Pipe {
        program: PathBuf::from("/bin/banda"),
        engine: "ws://127.0.0.1:4000/ws".to_owned(),
        facts: "# Banda",
        named: None,
    };
    let config = root.path().join("config");
    std::fs::create_dir_all(&config).unwrap();
    let words = "instructions = \"Answer in Russian.\"\n";
    std::fs::write(config.join("agents.toml"), words).unwrap();
    let fake = harnesses_with(&[("FAKE_AGENT_SHELLS", shells.to_str().unwrap())]);
    let agents = Agents::new(fake).config_in(config.clone()).piped(pipe);
    let world = World::new_with(root.path(), agents).await;
    // Theirs for its Project come after (ADR 0165, decision 5).
    let set = json!({ "project": world.project, "instructions": "Never push to main." });
    (world.kernel)
        .call(
            world.person(),
            "projects.update",
            None,
            Some(CommandId::new()),
            set,
        )
        .await
        .unwrap();
    let prompt = || async {
        ask_session(&world, None).await;
        let told: Value = serde_json::from_slice(&std::fs::read(&shells).unwrap()).unwrap();
        std::fs::remove_file(&shells).unwrap();
        told["prompt"].as_str().expect("a system prompt").to_owned()
    };
    let told = prompt().await;
    assert!(
        told.starts_with("# Banda\n\n## Where this Task is\n\n"),
        "{told}"
    );
    assert!(told.ends_with(
        "\n## Your Person's words\n\nAnswer in Russian.\n\n\
         ## Your Person's words for this Project\n\nNever push to main.\n"
    ));
    // How its Agent signs what it publishes is there too, until the file
    // says not.
    assert!(told.contains("Made in [Banda](https://banda.so)"), "{told}");
    assert!(
        told.contains("Co-Authored-By: Banda <noreply@banda.so>"),
        "{told}"
    );
    std::fs::write(config.join("agents.toml"), "signature = false\n").unwrap();
    let told = prompt().await;
    assert!(
        !told.contains("Made in") && told.contains("Co-Authored-By"),
        "{told}"
    );
    std::fs::write(config.join("agents.toml"), "co-author = false\n").unwrap();
    let told = prompt().await;
    assert!(
        told.contains("Made in") && !told.contains("Co-Authored-By"),
        "{told}"
    );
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

#[tokio::test]
async fn a_failed_turn_says_what_kind_of_failure_it_was() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    for (text, failure, reason) in [
        (
            "sign in please",
            Failure::SignIn,
            "Fake needs you to sign in.",
        ),
        ("fail now", Failure::Provider, "Fake reported an error."),
        (
            "quit now",
            Failure::Provider,
            "The Agent's program ended the turn by itself.",
        ),
    ] {
        let (_, view) = failing(&world, text).await;
        assert_eq!(view.turns[0].failure, Some(failure), "{text}");
        assert_eq!(view.turns[0].reason.as_deref(), Some(reason), "{text}");
    }
}

#[tokio::test]
async fn a_usage_limit_says_when_it_resets() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (_, view) = failing(&world, "over the limit").await;
    let Some(Failure::UsageLimit { until: Some(until) }) = view.turns[0].failure else {
        panic!("a usage limit with its reset: {:?}", view.turns[0]);
    };
    let in_an_hour = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_millis() as i64
        + 3_600_000;
    assert!((until - in_an_hour).abs() < 60_000, "{until}");
    assert_eq!(
        view.turns[0].reason.as_deref(),
        Some("You've hit your limit."),
        "in the Harness's own words"
    );
}

#[tokio::test]
async fn a_notice_from_the_harness_joins_the_thread() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let sent = world.send(None, "warn me").await;
    let view = world
        .until(&sent["task"], |v| {
            state(v, &sent["turn"]) == Some(TurnState::Done)
        })
        .await;
    assert_eq!(
        texts(&view)[1..],
        [
            "notice: The model is busy. The Harness tries again.",
            "thought: Reading the request.",
            "message: You said: warn me",
        ]
    );
}

/// What git did from a Thread's card, as a commit: the Thread shows it at
/// once, and its Agent reads it before its next message, and again in a
/// turn of that message tried again.
#[tokio::test]
async fn what_git_did_from_the_card_shows_at_once_and_goes_before_the_next_prompt() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (thread, _) = world.finish(None, "hello").await;
    let committed = "Committed 1 file on main: “Add a” (abc1234).";
    let acted = json!({ "thread": thread, "notice": committed });
    world.call(world.person(), "git.say", acted).await.unwrap();
    let view = world
        .until(&thread, |v| last_reply(v) == format!("notice: {committed}"))
        .await;
    assert_eq!(view.turns.len(), 1, "it starts no turn");

    // A slash command goes as it is; the next message takes it along, and
    // its turn tried again sends it again.
    let (_, view) = world.finish(Some(&thread), "/compact").await;
    assert_eq!(last_reply(&view), "message: You said: /compact");
    let sent = world.send(Some(&thread), "flaky go on").await;
    world
        .until(&thread, |v| {
            state(v, &sent["turn"]) == Some(TurnState::Failed)
        })
        .await;
    let retried = world
        .call(
            world.person(),
            "agents.retry",
            json!({ "turn": sent["turn"] }),
        )
        .await
        .unwrap();
    let view = world
        .until(&thread, |v| {
            state(v, &retried["turn"]) == Some(TurnState::Done)
        })
        .await;
    let said = last_reply(&view);
    assert!(
        said.starts_with("message: You said: Since your last turn, Banda told your Person this"),
        "{said}"
    );
    assert!(
        said.ends_with(&format!("\n- {committed}\n\nflaky go on")),
        "{said}"
    );
    let (_, view) = world.finish(Some(&thread), "again").await;
    assert_eq!(last_reply(&view), "message: You said: again", "only once");
}

/// What a Task waits on, Banda tells its Agent (ADR 0159): an App asked
/// that the Task wait on a pull request, which changed, so Banda's line
/// shows in the Task and opens a turn of the Agent's, which reads the
/// news and whose words they are. News of what no Task waits on, or
/// waits on no longer, is told no one.
#[tokio::test]
async fn a_fact_a_task_waits_on_is_told_its_agent_in_a_turn_banda_opens() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (thread, _) = world.finish(None, "hello").await;
    let failed = "Update on #7: every check passed on bbbbbbb.";
    let pull = "https://github.com/acme/app/pull/7";
    let say = |told: Value| world.call(world.person(), "pulls.say", told);
    // No Task waits on it yet: no one is told.
    let news = json!({ "subject": pull, "notice": failed });
    say(news.clone()).await.unwrap();
    let wait = |waits: bool| json!({ "subject": pull, "thread": thread, "waits": waits });
    say(wait(true)).await.unwrap();
    say(wait(true)).await.unwrap();
    say(news.clone()).await.unwrap();
    let view = world
        .until(&thread, |v| {
            v.turns.len() == 2 && v.turns[1].state == TurnState::Done
        })
        .await;
    let said = texts(&view);
    assert_eq!(said[said.len() - 3], format!("notice: {failed}"));
    let reply = last_reply(&view);
    assert!(
        reply.starts_with(&format!(
            "message: You said: {failed}\n\nThis is Banda's message"
        )),
        "{reply}"
    );
    // The Person may not edit or take back what Banda said.
    assert!(!view.turns[1].can.edit && !view.turns[1].can.withdraw);

    // The Task says what it waits on, and once that it no longer does.
    say(wait(false)).await.unwrap();
    // About another pull request, or one waited on no longer: no one is
    // told.
    let other = json!({ "subject": "https://github.com/acme/app/pull/8", "notice": failed });
    say(other).await.unwrap();
    say(news).await.unwrap();
    let (_, view) = world.finish(Some(&thread), "again").await;
    assert_eq!(view.turns.len(), 3);
    let mut waits = Vec::new();
    for kind in ["wait.set", "wait.ended"] {
        for said in world.events_of(&thread, kind).await {
            waits.push(format!("{kind} {} {}", said["source"], said["subject"]));
        }
    }
    let about = format!("\"pulls\" \"{pull}\"");
    assert_eq!(
        waits,
        [
            // Said each time it is asked for, so the App has it as kept.
            format!("wait.set {about}"),
            format!("wait.set {about}"),
            format!("wait.ended {about}")
        ]
    );
}

/// A Task that leaves its Project, deleted or moved, waits there on no
/// pull request any more: `pulls` hears it once (#2297), and reads none for
/// it. What it waits on of `agents`' own says no such fact, and a moved
/// Task takes its times alone along.
#[tokio::test]
async fn a_task_that_leaves_its_project_says_its_waits_ended() {
    let root = tempfile::tempdir().unwrap();
    let work = World::new(root.path()).await;
    let (home, _) = work.beside("Home").await;
    let (moved, mover) = work.finish(None, "hello").await;
    let (deleted, deleter) = work.finish(None, "hi there").await;
    let pull = "https://github.com/acme/app/pull/7";
    for (thread, view) in [(&moved, &mover), (&deleted, &deleter)] {
        let wait = json!({ "subject": pull, "thread": thread, "waits": true });
        (work.call(work.person(), "pulls.say", wait).await).unwrap();
        let time = json!({ "after": "1h" });
        (work.call(agent_of(view), "agents.wait", time).await).unwrap();
        work.until_waits(thread, 2).await;
    }

    work.move_to(work.person(), &moved, home.project)
        .await
        .unwrap();
    let person = work.person();
    work.archive(person, &deleted, true).await.unwrap();
    work.delete(person, &deleted).await.unwrap();
    for thread in [&moved, &deleted] {
        let ended = work.events_of(thread, "wait.ended").await;
        assert_eq!(ended, [json!({ "source": "pulls", "subject": pull })]);
    }
    let there = home.listed(&moved).await.waits;
    let on: Vec<_> = there.iter().map(|on| on.source.as_str()).collect();
    assert_eq!(on, ["agents.time"]);
}

/// What a Task waits on is on its list entry, by the label its App
/// gave, and a turn that went into a wait says so (ADR 0168, decisions 1
/// and 5): one in which the wait was set, and one Banda opened with
/// news. A turn its Person opens in a Task that waited already does not.
#[tokio::test]
async fn a_listed_task_says_what_it_waits_on_and_whether_its_turn_went_into_the_wait() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (thread, _) = world.finish(None, "hello").await;
    let listed = world.listed(&thread).await;
    assert!(listed.waits.is_empty());
    assert!(!listed.latest.unwrap().into_wait, "it waits on nothing");

    let pull = "https://github.com/acme/app/pull/7";
    let say = |told: Value| world.call(world.person(), "pulls.say", told);
    let waits = async |count: usize| world.until_waits(&thread, count).await;
    let wait = json!({ "subject": pull, "thread": thread, "waits": true, "label": "#7" });
    say(wait.clone()).await.unwrap();
    let listed = waits(1).await;
    let on: Vec<_> = (listed.waits.iter())
        .map(|on| (on.source.as_str(), on.subject.as_str(), on.label.as_str()))
        .collect();
    assert_eq!(on, [("pulls", pull, "#7")]);
    assert!(listed.latest.unwrap().into_wait, "set since it began");
    let set = world.events_of(&thread, "wait.set").await;
    assert_eq!(set[0]["label"], "#7");

    // Its Person's turn, in a Task that waited already.
    world.finish(Some(&thread), "again").await;
    let listed = world.listed(&thread).await;
    assert_eq!(listed.waits.len(), 1);
    assert!(!listed.latest.unwrap().into_wait, "its Person's own turn");

    // A turn Banda opened with news. Asked for again with no label, the
    // wait keeps the one it had, and when it was set.
    let since = listed.waits[0].since;
    let again = json!({ "subject": pull, "thread": thread, "waits": true });
    say(again).await.unwrap();
    let news = json!({ "subject": pull, "notice": "Update on #7: every check passed." });
    say(news).await.unwrap();
    world
        .until(&thread, |v| {
            v.turns.len() == 3 && v.turns[2].state == TurnState::Done
        })
        .await;
    let listed = world.listed(&thread).await;
    assert_eq!(
        (listed.waits[0].label.as_str(), listed.waits[0].since),
        ("#7", since)
    );
    assert!(listed.latest.unwrap().into_wait, "Banda opened it");
    // Each turn's end says it too, for a list kept by its facts.
    let ended = world.events_of(&thread, "turn.ended").await;
    let into: Vec<_> = (ended.iter())
        .map(|ended| ended["into_wait"] == true)
        .collect();
    assert_eq!(into, [false, false, true]);

    // A wait with no label is called by its subject.
    let other = "https://github.com/acme/app/pull/8";
    let bare = json!({ "subject": other, "thread": thread, "waits": true });
    say(bare).await.unwrap();
    let listed = waits(2).await;
    assert_eq!(listed.waits[1].label, other);

    // The waits over, the turn that went into them calls as any other.
    for subject in [pull, other] {
        let ends = json!({ "subject": subject, "thread": thread, "waits": false });
        say(ends).await.unwrap();
    }
    let listed = waits(0).await;
    assert!(
        !listed.latest.unwrap().into_wait,
        "it waits on nothing more"
    );
}

/// A wait lasts its time with no news (ADR 0168, decision 6): then it
/// ends, and its Agent is told so in a turn Banda opens, to report to its
/// Person, for the Task waits on nothing more. The fake agent goes on
/// waiting at these words, so the turn is only seen to begin.
#[tokio::test]
async fn a_wait_that_lasted_its_time_with_no_news_ends_and_its_agent_reports() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (thread, _) = world.finish(None, "hello").await;
    let pull = "https://github.com/acme/app/pull/7";
    let wait = json!({
        "subject": pull, "thread": thread, "waits": true, "label": "#7", "lasts": 300,
    });
    world.call(world.person(), "pulls.say", wait).await.unwrap();
    world.until(&thread, |v| v.turns.len() == 2).await;
    let told = world.events_of(&thread, "notice.posted").await;
    let said = told[0]["text"].as_str().unwrap();
    assert!(said.starts_with("No news of #7 for"), "{said}");
    assert!(said.contains("waits on nothing more"), "{said}");
    assert_eq!(world.events_of(&thread, "wait.ended").await.len(), 1);
    assert!(world.listed(&thread).await.waits.is_empty());
}

/// A list reads one row again (P4-1b): `agents.tasks {task}` answers that
/// Task's row exactly as the whole list has it, an Arc's and one that
/// waits, with the
/// Arcs' sum; a Task this Project has not reads no row, whether it is
/// unknown or another's, and `task` goes alone.
#[tokio::test]
async fn one_task_s_row_is_the_whole_list_s_with_the_arcs_sum() {
    let root = tempfile::tempdir().unwrap();
    let work = World::new(root.path()).await;
    let (home, _) = work.beside("Home").await;
    let (arc, _) = home.finish(None, "keep it in view").await;
    make_arc(&home, &arc, None).await;
    let (waits, view) = home.finish(None, "hello").await;
    let wait = json!({ "after": "1h" });
    (home.call(agent_of(&view), "agents.wait", wait))
        .await
        .unwrap();
    let person = home.person();
    let whole = || home.call(person, "agents.tasks", json!({}));
    for task in [&arc, &waits] {
        let one = || home.call(person, "agents.tasks", json!({ "task": task }));
        // The Arc hears of the others' turns as they end, and has unread
        // once its own turn on that news ended (#3474): the row and the
        // list are compared once there is some and the list stood still
        // around the read.
        let mut tries = 0;
        let (before, read) = loop {
            let (before, read) = (whole().await.unwrap(), one().await.unwrap());
            let unread = before["arcs"]["unread"].as_u64().unwrap();
            if unread > 0 && whole().await.unwrap() == before {
                break (before, read);
            }
            tries += 1;
            assert!(tries < 200, "the Arc has no unread: {before}");
            tokio::time::sleep(Duration::from_millis(50)).await;
        };
        let row = (before["tasks"].as_array().unwrap().iter())
            .find(|row| row["id"] == *task)
            .unwrap();
        assert_eq!(read["tasks"], json!([row]), "{task}");
        assert_eq!(read["arcs"], before["arcs"], "{task}");
    }
    assert_eq!(home.listed(&waits).await.waits.len(), 1);

    // Unknown and another Project's alike: no row, as one deleted.
    let (elsewhere, _) = work.finish(None, "hello").await;
    let unknown = json!("01a27000-0000-7000-8000-000000000000");
    for task in [unknown, elsewhere] {
        let one = json!({ "task": task });
        let read = home.call(person, "agents.tasks", one).await.unwrap();
        assert_eq!(read["tasks"], json!([]), "{task}");
    }
    // With `short` it is that Task's card (#3447); beside the rest the
    // row is refused.
    let card = json!({ "short": true, "task": arc });
    let read = home.call(person, "agents.tasks", card).await.unwrap();
    assert_eq!(read["cards"][0]["task"], arc, "{read}");
    assert_eq!(read["tasks"], json!([]), "{read}");
    for beside in [
        json!({ "waits": true }),
        json!({ "limit": 5 }),
        json!({ "scope": "person" }),
    ] {
        let mut one = beside.clone();
        one["task"] = arc.clone();
        let refused = home.call(person, "agents.tasks", one).await.unwrap_err();
        assert_eq!(refused.code, Code::Invalid, "{beside}");
    }
}

/// A wait on a time (#3300): any Task's Agent asks for one, it stands
/// Waits on with its words until then, and as its moment comes Banda
/// tells the Agent in a turn of its own. One that comes once then ends.
#[tokio::test]
async fn a_wait_on_a_time_opens_one_turn_at_its_moment_and_ends() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (thread, view) = world.finish(None, "hello").await;
    let agent = agent_of(&view);
    let wait = |ask: Value| world.call(agent, "agents.wait", ask);
    // A Task, or a time, or `off` alone; words go with one of the first
    // two (#3446).
    for wrong in [
        json!({ "to": "look again" }),
        json!({ "off": true, "to": "look again" }),
        json!({ "task": thread, "after": "1h" }),
        json!({ "after": "1h", "off": true }),
        json!({ "at": "2020-01-01 09:00" }),
        json!({ "every": "often" }),
        json!({ "project": world.project, "at": "09:00" }),
    ] {
        assert!(wait(wrong.clone()).await.is_err(), "{wrong}");
    }
    let waits = wait(json!({ "after": "0.01m" })).await.unwrap();
    assert!(waits["at"].as_str().is_some(), "{waits}");
    assert_eq!(world.listed(&thread).await.waits.len(), 1);
    world.until(&thread, |v| v.turns.len() == 2).await;
    let told = world.events_of(&thread, "notice.posted").await;
    let said = told[0]["text"].as_str().unwrap();
    assert!(said.starts_with("Your time came: "), "{said}");
    assert!(said.contains("Banda waits on it no more"), "{said}");
    assert_eq!(world.events_of(&thread, "wait.ended").await.len(), 1);
    assert!(world.listed(&thread).await.waits.is_empty());

    // In Archive, its time opens no turn: it only ends. The fake agent
    // waits on at these words, so its turn is stopped first.
    let view = world.thread(&thread).await;
    let stop = json!({ "turn": view.turns[1].id });
    world
        .call(world.person(), "agents.stop", stop)
        .await
        .unwrap();
    world
        .until(&thread, |v| v.turns[1].state != TurnState::Running)
        .await;
    let archive = json!({ "thread": thread });
    world
        .call(world.person(), "agents.archive", archive)
        .await
        .unwrap();
    wait(json!({ "after": "0.01m" })).await.unwrap();
    tokio::time::sleep(Duration::from_millis(1500)).await;
    assert!(world.listed(&thread).await.waits.is_empty());
    assert_eq!(world.thread(&thread).await.turns.len(), 2, "no turn more");

    // Deleted, its waits go with it.
    wait(json!({ "after": "1h" })).await.unwrap();
    world.delete(world.person(), &thread).await.unwrap();
    let kept = (root.path().join(".data/projects"))
        .join(world.project.to_string())
        .join("project.sqlite3");
    let sql = rusqlite::Connection::open(kept).unwrap();
    let left: i64 = sql
        .query_row("SELECT COUNT(*) FROM agents_waits", [], |row| row.get(0))
        .unwrap();
    assert_eq!(left, 0, "no wait of a deleted Task");
}

/// A wait's words come back in the news of its end, in its Task alone
/// (#3446): of a time as it comes, of a Task as its turn ends or answers
/// the Task that asked it. Another Task that waits on the same with no
/// words reads none, and no wait's fact carries them.
#[tokio::test]
async fn a_waits_words_come_back_in_its_news_line_and_in_its_task_alone() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (a, va) = world.finish(None, "hello").await;
    let (b, vb) = world.finish(None, "good day").await;
    let (on, _) = world.finish(None, "count").await;
    let wait = |view: &ThreadView, ask: Value| world.call(agent_of(view), "agents.wait", ask);
    let to = "show Roma the pictures of the card before it merges";
    let meant = format!("You meant to: {to}.");

    // A Task: `a` gave words, `b` none.
    wait(&va, json!({ "task": on, "to": to })).await.unwrap();
    wait(&vb, json!({ "task": on })).await.unwrap();
    world.finish(Some(&on), "count again").await;
    let view = world.until(&a, |view| !notices(view).is_empty()).await;
    let news = &notices(&view)[0];
    assert!(news.contains("ended its turn"), "{news}");
    assert!(news.contains(&meant), "{news}");
    let view = world.until(&b, |view| !notices(view).is_empty()).await;
    let news = &notices(&view)[0];
    assert!(!news.contains("meant"), "{news}");
    for thread in [&a, &b, &on] {
        for kind in ["wait.set", "wait.ended", "notice.posted"] {
            for said in world.events_of(thread, kind).await {
                let elsewhere = thread != &a || kind != "notice.posted";
                assert!(
                    !elsewhere || !said.to_string().contains(to),
                    "{kind}: {said}"
                );
            }
        }
    }

    // A time, as it comes.
    let (thread, view) = world.finish(None, "later").await;
    wait(&view, json!({ "after": "0.01m", "to": "look at #7 again" }))
        .await
        .unwrap();
    world.until(&thread, |v| v.turns.len() == 2).await;
    let told = world.events_of(&thread, "notice.posted").await;
    let said = told[0]["text"].as_str().unwrap();
    assert!(said.starts_with("Your time came: "), "{said}");
    assert!(said.ends_with(" You meant to: look at #7 again."), "{said}");
    // Its label, which an Arc's wake says, has none of them.
    let set = world.events_of(&thread, "wait.set").await;
    assert!(!set[0].to_string().contains("look at"), "{}", set[0]);

    // A Task its Agent asked answers by itself, and its words come beside.
    let (c, vc) = world.finish(None, "greet").await;
    (world.write(agent_of(&vc), Some(&on), "count slowly"))
        .await
        .unwrap();
    wait(&vc, json!({ "task": on, "to": "merge the count" }))
        .await
        .unwrap();
    let answered = |view: &ThreadView| notices(view).iter().any(|n| n.contains("answered you"));
    let view = world.until(&c, answered).await;
    let news = notices(&view)
        .into_iter()
        .find(|n| n.contains("answered you"));
    let news = news.unwrap();
    assert!(news.ends_with(" You meant to: merge the count."), "{news}");
}

/// `wait` with nothing asked reads the Task's own waits, each by what it
/// is on, its words, since when and until when (#3446), and no other
/// Task's. Words are one line of at most 200 characters, refused past
/// that in words that say the bound; a wait asked again takes the words
/// it gives, or none. Its Person's list says them too; another Person's
/// read of the list never, nor an Agent's, its own Task's or another's.
#[tokio::test]
async fn wait_with_nothing_asked_reads_the_tasks_own_waits_and_no_others() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (a, va) = world.finish(None, "hello").await;
    let (b, vb) = world.finish(None, "good day").await;
    let wait = |view: &ThreadView, ask: Value| world.call(agent_of(view), "agents.wait", ask);
    let read = async |view: &ThreadView| wait(view, json!({})).await.unwrap()["waits"].clone();
    assert_eq!(read(&va).await, json!([]));

    let long = "x".repeat(201);
    let refused = wait(&va, json!({ "after": "1h", "to": long }))
        .await
        .unwrap_err();
    assert_eq!(refused.code, Code::Invalid);
    assert!(refused.message.contains("200"), "{}", refused.message);
    let refused = wait(&va, json!({ "after": "1h", "to": "a\nb" }))
        .await
        .unwrap_err();
    assert!(refused.message.contains("one line"), "{}", refused.message);
    assert_eq!(read(&va).await, json!([]), "nothing kept of a refusal");

    wait(&va, json!({ "after": "1h", "to": "x".repeat(200) }))
        .await
        .unwrap();
    wait(&va, json!({ "after": "1h", "to": "tell\rRoma." }))
        .await
        .unwrap();
    wait(&va, json!({ "task": b })).await.unwrap();
    wait(&vb, json!({ "after": "2h", "to": "b's own" }))
        .await
        .unwrap();

    let waits = read(&va).await;
    let waits = waits.as_array().unwrap();
    assert_eq!(waits.len(), 2, "{waits:?}");
    assert_eq!(waits[0]["to"], "tell Roma.");
    assert_eq!(waits[1]["on"], "good day");
    assert_eq!(waits[1].get("to"), None, "no words given");
    for one in waits {
        assert!(
            one["since"].as_str().is_some() && one["ends"].as_str().is_some(),
            "{one}"
        );
    }
    // Asked again with none, it has none.
    wait(&va, json!({ "after": "1h" })).await.unwrap();
    assert_eq!(read(&va).await[0].get("to"), None);
    wait(&va, json!({ "after": "1h", "to": "tell Roma." }))
        .await
        .unwrap();
    let theirs = read(&vb).await;
    assert_eq!(theirs.as_array().unwrap().len(), 1, "{theirs}");
    assert_eq!(theirs[0]["to"], "b's own");
    // The Person's list says them beside the label (#3446); an Agent's
    // read of the list, and the card, say the label and no words.
    let listed = world.listed(&a).await;
    assert_eq!(listed.waits[0].words.as_deref(), Some("tell Roma."));
    let theirs = (world.call(agent_of(&vb), "agents.tasks", json!({ "task": a })))
        .await
        .unwrap();
    assert!(
        theirs.to_string().contains(&listed.waits[0].label),
        "{theirs}"
    );
    assert!(!theirs.to_string().contains("tell Roma"), "{theirs}");
    let own = (world.call(agent_of(&va), "agents.tasks", json!({ "task": a })))
        .await
        .unwrap();
    assert!(!own.to_string().contains("tell Roma"), "{own}");
    // Nor does another Person's, as one who only views the Project.
    let stranger = Participant::Person(PersonId::new());
    let theirs = world
        .call(stranger, "agents.tasks", json!({ "task": a }))
        .await;
    assert!(!format!("{theirs:?}").contains("tell Roma"), "{theirs:?}");
    let card = json!({ "short": true, "task": a });
    let read = world
        .call(world.person(), "agents.tasks", card)
        .await
        .unwrap();
    assert!(!read.to_string().contains("tell Roma"), "{read}");
}

/// A wait an App set, as on a pull request, takes its Agent's words by
/// its name, `on` (#3446): they come back with each news of it while it
/// goes on, in that Task alone; `on` with no words is refused and takes
/// none off. A name that is no wait of the Task's is refused with those it
/// has, and one two waits share with the address of each.
#[tokio::test]
async fn a_pull_requests_wait_takes_words_by_its_name_and_says_them_with_each_news() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (a, va) = world.finish(None, "hello").await;
    let (b, _) = world.finish(None, "good day").await;
    let wait = |view: &ThreadView, ask: Value| world.call(agent_of(view), "agents.wait", ask);
    let say = |told: Value| world.call(world.person(), "pulls.say", told);
    let link = |thread: &Value, pull: &str| {
        say(json!({ "subject": pull, "thread": thread, "waits": true, "label": "#7" }))
    };
    let pull = "https://github.com/acme/app/pull/7";
    let to = "show Roma the pictures before it merges";
    let meant = format!(" You meant to: {to}.");

    let refused = wait(&va, json!({ "on": "#7", "to": to })).await;
    let refused = refused.unwrap_err();
    assert_eq!(refused.code, Code::NotFound);
    let said = &refused.message;
    assert!(said.starts_with("Your Task waits on nothing."), "{said}");
    assert!(said.contains("linked just now"), "{said}");

    for thread in [&a, &b] {
        link(thread, pull).await.unwrap();
        world.until_waits(thread, 1).await;
    }
    let refused = wait(&va, json!({ "on": "#8", "to": to })).await;
    let refused = refused.unwrap_err();
    let there = format!("It waits on #7 ({pull}).");
    assert!(refused.message.contains(&there), "{}", refused.message);
    for wrong in [
        json!({ "on": "#7", "after": "1h" }),
        json!({ "on": "#7", "task": b }),
        json!({ "on": "#7", "off": true }),
    ] {
        assert!(wait(&va, wrong.clone()).await.is_err(), "{wrong}");
    }
    let waits = wait(&va, json!({ "on": "#7", "to": to })).await.unwrap();
    assert_eq!(waits["waits"][0]["on"], "#7");
    assert_eq!(waits["waits"][0]["to"], to);

    // Linked again, and told twice: the words stay until the watch ends.
    link(&a, pull).await.unwrap();
    for (count, news) in [
        (1, "Update on #7: every check passed."),
        (2, "Update on #7: merged."),
    ] {
        let said = json!({ "subject": pull, "notice": news });
        say(said).await.unwrap();
        let view = world.until(&a, |view| notices(view).len() == count).await;
        assert_eq!(notices(&view)[count - 1], format!("{news}{meant}"));
        world.until(&a, settled(count + 1)).await;
        let view = world.until(&b, |view| notices(view).len() == count).await;
        assert_eq!(notices(&view)[count - 1], news, "none of the other's");
        world.until(&b, settled(count + 1)).await;
    }
    for thread in [&a, &b] {
        for kind in ["wait.set", "wait.ended", "notice.posted"] {
            for said in world.events_of(thread, kind).await {
                let own = thread == &a && kind == "notice.posted";
                assert!(own || !said.to_string().contains(to), "{kind}: {said}");
            }
        }
    }

    // `on` with no words is refused, and leaves those there are.
    for none in [json!({ "on": "#7" }), json!({ "on": "#7", "to": " " })] {
        let refused = wait(&va, none).await.unwrap_err();
        assert!(
            refused.message.contains("`to` to set"),
            "{}",
            refused.message
        );
    }
    let waits = wait(&va, json!({})).await.unwrap();
    assert_eq!(waits["waits"][0]["to"], to);

    // One more #7, of another repository.
    let other = "https://github.com/acme/site/pull/7";
    link(&a, other).await.unwrap();
    world.until_waits(&a, 2).await;
    let refused = wait(&va, json!({ "on": "#7", "to": to })).await;
    let refused = refused.unwrap_err();
    for address in [pull, other] {
        assert!(refused.message.contains(address), "{}", refused.message);
    }
    let waits = wait(&va, json!({ "on": other, "to": "ask Ann" }));
    let waits = waits.await.unwrap();
    assert_eq!(waits["waits"][0]["to"], to, "{waits}");
    assert_eq!(waits["waits"][1]["to"], "ask Ann");
}

/// A wait on a time that comes again says its period where it shows,
/// "09:00 every day". Its Agent ends it with `off`; its Person's Stop of
/// a turn a time opened ends it too, and the Stop of their own turn, or
/// of one a pull request's news opened, does not. A wait on a fact stays
/// either way.
#[tokio::test]
async fn a_wait_on_a_time_ends_with_off_and_with_the_persons_stop_of_a_told_turn() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (thread, view) = world.finish(None, "hello").await;
    let agent = agent_of(&view);
    let wait = |ask: Value| world.call(agent, "agents.wait", ask);
    let daily = json!({ "every": "1d", "at": "09:00" });
    wait(daily.clone()).await.unwrap();
    // The same words again keep one wait.
    wait(daily.clone()).await.unwrap();
    let listed = world.listed(&thread).await;
    let labels: Vec<_> = listed.waits.iter().map(|on| on.label.as_str()).collect();
    assert_eq!(labels, ["09:00 every day"]);
    let off = wait(json!({ "off": true })).await.unwrap();
    assert_eq!(off, json!({ "goes_on": false }));
    assert!(world.listed(&thread).await.waits.is_empty());

    // The Person stops their own turn: the time stays.
    wait(daily.clone()).await.unwrap();
    let sent = world.send(Some(&thread), "hi").await;
    let stop = |turn: Value| world.call(world.person(), "agents.stop", json!({ "turn": turn }));
    stop(sent["turn"].clone()).await.unwrap();
    assert_eq!(world.listed(&thread).await.waits.len(), 1);

    // News opens a turn of Banda's, and their Stop of it keeps the time.
    let pull = "https://github.com/acme/app/pull/7";
    let say = |told: Value| world.call(world.person(), "pulls.say", told);
    say(json!({ "subject": pull, "thread": thread, "waits": true, "label": "#7" }))
        .await
        .unwrap();
    say(json!({ "subject": pull, "notice": "Update on #7: merged." }))
        .await
        .unwrap();
    let view = world.until(&thread, |v| v.turns.len() == 3).await;
    stop(json!(view.turns[2].id)).await.unwrap();
    let labels = |listed: banda_agents::model::ListedThread| -> Vec<String> {
        let mut labels: Vec<_> = listed.waits.into_iter().map(|on| on.label).collect();
        labels.sort();
        labels
    };
    assert_eq!(
        labels(world.listed(&thread).await),
        ["#7", "09:00 every day"]
    );

    // A time opens a turn, and their Stop of it ends that time alone.
    wait(json!({ "every": "0.05m" })).await.unwrap();
    let view = world.until(&thread, |v| v.turns.len() == 4).await;
    stop(json!(view.turns[3].id)).await.unwrap();
    assert_eq!(
        labels(world.listed(&thread).await),
        ["#7", "09:00 every day"]
    );
}

/// The Person stops a Task waiting (#3323): each wait ends, of a fact
/// and of a time, Banda's line says so with no turn, and a Task that
/// waits on nothing is refused in words.
#[tokio::test]
async fn the_persons_stop_waiting_ends_every_wait_with_a_line_and_no_turn() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (thread, view) = world.finish(None, "hello").await;
    let daily = json!({ "every": "1d", "at": "09:00" });
    world
        .call(agent_of(&view), "agents.wait", daily)
        .await
        .unwrap();
    let pull = "https://github.com/acme/app/pull/7";
    let wait = json!({ "subject": pull, "thread": thread, "waits": true, "label": "#7" });
    world.call(world.person(), "pulls.say", wait).await.unwrap();
    world.until_waits(&thread, 2).await;
    let stop = || {
        let ask = json!({ "thread": thread });
        world.call(world.person(), "agents.stop_waiting", ask)
    };
    stop().await.unwrap();
    assert!(world.listed(&thread).await.waits.is_empty());
    // What its turn's end says was held by the wait: it calls from now on,
    // and not since that turn ended (#3715).
    let stands = world.listed(&thread).await.stands.unwrap();
    assert_eq!(json!(stands.calls), "done");
    assert!(stands.since > view.turns[0].ended, "{stands:?}");
    let told = world.events_of(&thread, "notice.posted").await;
    let said = told.last().unwrap()["text"].as_str().unwrap();
    assert!(said.starts_with("Stopped waiting on "), "{said}");
    assert!(
        said.contains("#7") && said.contains("09:00 every day"),
        "{said}"
    );
    assert_eq!(world.thread(&thread).await.turns.len(), 1, "no turn");
    let refused = stop().await.unwrap_err();
    assert_eq!(refused.message, "This Task waits on nothing.");
}

/// A wait that comes every hour, whose two moments passed while the
/// engine was off (#3300): as it starts, one turn is opened, never one
/// for each, its line says it came late, and its next moment is the first
/// one after now.
#[test]
fn moments_missed_while_the_engine_was_off_open_one_turn() {
    let root = tempfile::tempdir().unwrap();
    let first = tokio::runtime::Runtime::new().unwrap();
    let (owner, project, thread) = first.block_on(async {
        let world = World::new(root.path()).await;
        let (thread, view) = world.finish(None, "hello").await;
        let hourly = json!({ "every": "1h" });
        world
            .call(agent_of(&view), "agents.wait", hourly)
            .await
            .unwrap();
        (world.owner, world.project, thread)
    });
    first.shutdown_timeout(Duration::from_secs(5));
    let_go(root.path());
    const HOUR: i64 = 3_600_000;
    let due = banda_kernel::now_ms() - HOUR - HOUR / 2;
    let store = root.path().join(".data/projects").join(project.to_string());
    let kept = store.join("project.sqlite3");
    let sql = rusqlite::Connection::open(&kept).unwrap();
    sql.execute("UPDATE agents_waits SET until = ?1", [due])
        .unwrap();
    drop(sql);
    let second = tokio::runtime::Runtime::new().unwrap();
    second.block_on(async {
        let kernel = World::open(root.path(), owner).await;
        let world = World {
            kernel,
            owner,
            project,
            harness: "fake".into(),
        };
        world.until(&thread, |v| v.turns.len() == 2).await;
        tokio::time::sleep(Duration::from_secs(1)).await;
        assert_eq!(world.thread(&thread).await.turns.len(), 2, "one turn");
        let told = world.events_of(&thread, "notice.posted").await;
        assert_eq!(told.len(), 1);
        let said = told[0]["text"].as_str().unwrap();
        assert!(
            said.starts_with("Your time came: every 1 h; next at "),
            "{said}"
        );
        assert!(said.contains("It was due at "), "{said}");
        assert_eq!(world.listed(&thread).await.waits.len(), 1, "it comes again");
    });
    let sql = rusqlite::Connection::open(&kept).unwrap();
    let until: i64 = sql
        .query_row("SELECT until FROM agents_waits", [], |row| row.get(0))
        .unwrap();
    assert_eq!(until, due + 2 * HOUR, "the first moment after now");
}

/// Six times that come together open one turn, and the Person's Stop of
/// it ends all six, though their labels run past what a line shows
/// (#4137); a seventh, not yet due, stays.
#[test]
fn the_persons_stop_ends_every_time_that_opened_the_turn() {
    let root = tempfile::tempdir().unwrap();
    let first = tokio::runtime::Runtime::new().unwrap();
    let (owner, project, thread) = first.block_on(async {
        let world = World::new(root.path()).await;
        let (thread, view) = world.finish(None, "hello").await;
        for minute in 0..7 {
            let daily = json!({ "every": "1d", "at": format!("09:0{minute}") });
            world
                .call(agent_of(&view), "agents.wait", daily)
                .await
                .unwrap();
        }
        (world.owner, world.project, thread)
    });
    first.shutdown_timeout(Duration::from_secs(5));
    let_go(root.path());
    let due = banda_kernel::now_ms() - 60_000;
    let store = root.path().join(".data/projects").join(project.to_string());
    let sql = rusqlite::Connection::open(store.join("project.sqlite3")).unwrap();
    let set = "UPDATE agents_waits SET until = ?1 WHERE label <> '09:06 every day'";
    assert_eq!(sql.execute(set, [due]).unwrap(), 6);
    drop(sql);
    let second = tokio::runtime::Runtime::new().unwrap();
    second.block_on(async {
        let kernel = World::open(root.path(), owner).await;
        let world = World {
            kernel,
            owner,
            project,
            harness: "fake".into(),
        };
        assert_eq!(world.listed(&thread).await.waits.len(), 7);
        let view = world.until(&thread, |v| v.turns.len() == 2).await;
        let ask = json!({ "turn": view.turns[1].id });
        world
            .call(world.person(), "agents.stop", ask)
            .await
            .unwrap();
        let left = world.listed(&thread).await.waits;
        let left: Vec<_> = left.iter().map(|on| on.label.as_str()).collect();
        assert_eq!(left, ["09:06 every day"]);
    });
}

/// Two times of one label, `every 60m` and `every 1h`: the first comes,
/// and the Person's Stop of its turn ends it and not the other (#4153).
#[test]
fn the_persons_stop_ends_the_time_that_came_and_not_one_of_its_label() {
    let root = tempfile::tempdir().unwrap();
    let first = tokio::runtime::Runtime::new().unwrap();
    let (owner, project, thread) = first.block_on(async {
        let world = World::new(root.path()).await;
        let (thread, view) = world.finish(None, "hello").await;
        for every in ["60m", "1h"] {
            let wait = json!({ "every": every });
            world
                .call(agent_of(&view), "agents.wait", wait)
                .await
                .unwrap();
        }
        (world.owner, world.project, thread)
    });
    first.shutdown_timeout(Duration::from_secs(5));
    let_go(root.path());
    let due = banda_kernel::now_ms() - 60_000;
    let store = root.path().join(".data/projects").join(project.to_string());
    let sql = rusqlite::Connection::open(store.join("project.sqlite3")).unwrap();
    let set = "UPDATE agents_waits SET until = ?1 WHERE subject = 'every 60m'";
    assert_eq!(sql.execute(set, [due]).unwrap(), 1);
    drop(sql);
    let second = tokio::runtime::Runtime::new().unwrap();
    second.block_on(async {
        let kernel = World::open(root.path(), owner).await;
        let world = World {
            kernel,
            owner,
            project,
            harness: "fake".into(),
        };
        let labels: Vec<_> = (world.listed(&thread).await.waits.into_iter())
            .map(|on| on.label)
            .collect();
        assert_eq!(labels, ["every 1 h", "every 1 h"]);
        let view = world.until(&thread, |v| v.turns.len() == 2).await;
        let ask = json!({ "turn": view.turns[1].id });
        world
            .call(world.person(), "agents.stop", ask)
            .await
            .unwrap();
        let left = world.listed(&thread).await.waits;
        let left: Vec<_> = left.iter().map(|on| on.subject.as_str()).collect();
        assert_eq!(left, ["every 1h"]);
    });
}

/// A wait whose moment passed while the engine was off (#3300): as it
/// starts, it opens one turn, its line says it came late, and it ends.
#[test]
fn a_moment_missed_while_the_engine_was_off_opens_one_turn() {
    let root = tempfile::tempdir().unwrap();
    let first = tokio::runtime::Runtime::new().unwrap();
    let (owner, project, thread) = first.block_on(async {
        let world = World::new(root.path()).await;
        let (thread, view) = world.finish(None, "hello").await;
        let later = json!({ "after": "1h" });
        world
            .call(agent_of(&view), "agents.wait", later)
            .await
            .unwrap();
        (world.owner, world.project, thread)
    });
    first.shutdown_timeout(Duration::from_secs(5));
    let_go(root.path());
    const HOUR: i64 = 3_600_000;
    let due = banda_kernel::now_ms() - HOUR - HOUR / 2;
    let store = root.path().join(".data/projects").join(project.to_string());
    let kept = store.join("project.sqlite3");
    let sql = rusqlite::Connection::open(&kept).unwrap();
    sql.execute("UPDATE agents_waits SET until = ?1", [due])
        .unwrap();
    drop(sql);
    let second = tokio::runtime::Runtime::new().unwrap();
    second.block_on(async {
        let kernel = World::open(root.path(), owner).await;
        let world = World {
            kernel,
            owner,
            project,
            harness: "fake".into(),
        };
        world.until(&thread, |v| v.turns.len() == 2).await;
        tokio::time::sleep(Duration::from_secs(1)).await;
        assert_eq!(world.thread(&thread).await.turns.len(), 2, "one turn");
        let told = world.events_of(&thread, "notice.posted").await;
        assert_eq!(told.len(), 1);
        let said = told[0]["text"].as_str().unwrap();
        assert!(said.starts_with("Your time came: "), "{said}");
        assert!(said.contains("It was due at "), "{said}");
        assert!(world.listed(&thread).await.waits.is_empty(), "it ended");
    });
}

/// A Task its Agent put off while it waits (ADR 0159): news still opens
/// its Agent's turn, and it sleeps on; as the last thing it waits on
/// ends, it comes back to its Person. One its Person put off sleeps on.
#[tokio::test]
async fn a_task_its_agent_put_off_comes_back_as_what_it_waited_on_ends() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (thread, view) = world.finish(None, "hello").await;
    let agent = agent_of(&view);
    let pull = "https://github.com/acme/app/pull/7";
    let say = |told: Value| world.call(world.person(), "pulls.say", told);
    let wait = |waits: bool| json!({ "subject": pull, "thread": thread, "waits": waits });
    say(wait(true)).await.unwrap();
    let put_off = json!({ "after": "1d" });
    world.call(agent, "agents.later", put_off).await.unwrap();

    // News opens its Agent's turn, and it sleeps on.
    let news = json!({ "subject": pull, "notice": "Update on #7: merged." });
    say(news).await.unwrap();
    world
        .until(&thread, |v| {
            v.turns.len() == 2 && v.turns[1].state == TurnState::Done
        })
        .await;
    assert!(world.later_of(&thread).await.unwrap().woke.is_none());
    // The pull request ended: the Task is its Person's again.
    say(wait(false)).await.unwrap();
    world.until(&thread, |v| v.turns.len() == 2).await;
    let woke = world.events_of(&thread, "thread.woke").await;
    assert_eq!(woke.len(), 1, "{woke:?}");
    assert_eq!(woke[0]["by"], "waited");

    // Put off by its Person, it sleeps through the same.
    say(wait(true)).await.unwrap();
    let mine = json!({ "task": thread, "after": "1d" });
    world
        .call(world.person(), "agents.later", mine)
        .await
        .unwrap();
    say(wait(false)).await.unwrap();
    world.finish(None, "another").await;
    assert_eq!(world.events_of(&thread, "thread.woke").await.len(), 1);
}

/// Banda bounds what it starts itself (ADR 0159, decision 8): news that
/// comes while a told turn waits joins it, with no turn of its own, and
/// after a hundred turns Banda opened in a row the news is only shown.
#[tokio::test]
async fn news_joins_a_told_turn_that_waits_and_a_hundred_in_a_row_is_the_most() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let slow = world.send(None, "slow please").await;
    let thread = slow["task"].clone();
    let pull = "https://github.com/acme/app/pull/7";
    let wait = json!({ "subject": pull, "thread": thread, "waits": true });
    world.call(world.person(), "pulls.say", wait).await.unwrap();
    let say = |says: &str| {
        let told = json!({ "subject": pull, "notice": says });
        world.call(world.person(), "pulls.say", told)
    };
    // Its turn runs: its prompt went, with the notices before it.
    world
        .until(&thread, |v| last_reply(v).starts_with("message: 0 "))
        .await;
    // Two come while a turn runs: one turn waits, and takes both.
    say("Update on #7: it conflicts with main now.")
        .await
        .unwrap();
    say("Update on #7: every check passed on bbbbbbb.")
        .await
        .unwrap();
    let view = world
        .until(&thread, |v| {
            v.turns.len() == 2 && v.turns[1].state == TurnState::Done
        })
        .await;
    let reply = last_reply(&view);
    assert!(
        reply.contains("- Update on #7: every check passed on bbbbbbb.")
            && reply.contains("\n\nUpdate on #7: it conflicts with main now.\n\nThis is Banda's"),
        "{reply}"
    );
    // Ninety-nine more, each after the last ended: a hundred in a row.
    for n in 2..=100 {
        say(&format!("Update on #{n}: merged.")).await.unwrap();
        world
            .until(&thread, |v| {
                v.turns.len() == n + 1 && v.turns[n].state == TurnState::Done
            })
            .await;
    }
    say("Update on #101: merged.").await.unwrap();
    let view = world
        .until(&thread, |v| {
            last_reply(v).starts_with("notice: Update on #101")
        })
        .await;
    assert_eq!(view.turns.len(), 101, "the hundred and first opens no turn");
    assert!(last_reply(&view).ends_with("this one stays with you."));
    // Its card says so, to whoever looks before it tells (#3447).
    let asked = json!({ "short": true, "task": thread });
    let card = || world.call(world.person(), "agents.tasks", asked.clone());
    assert_eq!(card().await.unwrap()["cards"][0]["quiet"], true);
    // Its Person writes, and Banda may tell it again.
    world.finish(Some(&thread), "go on").await;
    assert!(card().await.unwrap()["cards"][0].get("quiet").is_none());
    say("Update on #102: merged.").await.unwrap();
    world.until(&thread, |v| v.turns.len() == 103).await;
}

/// A Person reaches the Agent in a turn Banda opened too: a message that
/// waits is sent now into it, as into a turn of their own.
#[tokio::test]
async fn a_message_sent_now_joins_a_turn_banda_opened() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (thread, _) = world.finish(None, "hello").await;
    let pull = "https://github.com/acme/app/pull/7";
    let wait = json!({ "subject": pull, "thread": thread, "waits": true });
    world.call(world.person(), "pulls.say", wait).await.unwrap();
    let news = json!({ "subject": pull, "notice": "Update on #7: wait here." });
    world.call(world.person(), "pulls.say", news).await.unwrap();
    let view = world
        .until(&thread, |v| {
            texts(v).contains(&"message: Waiting.".to_owned())
        })
        .await;
    let told = json!(view.turns[1].id);
    assert_eq!(opened(root.path(), &told).0, "told");
    assert!(view.turns[1].can.steer && !view.turns[1].can.retry);

    let queued = world.send(Some(&thread), "after it").await;
    assert_ne!(queued["turn"], told, "it waits for a turn of its own");
    world
        .on_turn("agents.steer", &queued["turn"])
        .await
        .unwrap();
    let view = world
        .until(&thread, |v| state(v, &told) == Some(TurnState::Done))
        .await;
    assert_eq!(state(&view, &queued["turn"]), Some(TurnState::Withdrawn));
    assert_eq!(view.turns.len(), 3, "no turn of its own ran it");
    assert_eq!(last_reply(&view), "message: Steered: after it.");
}

/// The engine says what a Person may do in a Task (ADR 0170, decision 2):
/// the Task as read carries what a message sent now does, and
/// `thread.can` says it again as its turns move, naming the turns it
/// changed for and nothing when nothing changed.
#[tokio::test]
async fn the_engine_says_what_a_message_sent_now_does_as_the_turns_move() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (thread, view) = world.finish(None, "hello").await;
    assert_eq!(view.now, Some(Now::Starts), "nothing runs");

    let wait = world.waiting(Some(&thread)).await;
    let view = world.until(&thread, |_| true).await;
    assert_eq!(view.now, Some(Now::Joins), "a turn runs that takes it");
    let said = world.events_of(&thread, "thread.can").await;
    let last = said.last().unwrap();
    assert_eq!(last["now"], "joins");
    // The turn that began alone: that the one before it no longer forks
    // is the window's to work out, so the fact does not grow with the Task.
    let named: Vec<&Value> = last["turns"]
        .as_array()
        .unwrap()
        .iter()
        .map(|said| &said["turn"])
        .collect();
    assert_eq!(named, [&wait["turn"]]);
    assert_eq!(last["turns"][0]["can"], json!(view.turns[1].can));
    assert!(!view.turns[0].can.fork, "as read, the Task says it");

    // A message into the turn changes nothing a Person may do: no fact.
    world.steer(&thread, "also this").await;
    let view = world.ended(&wait).await;
    assert_eq!(view.now, Some(Now::Starts));
    let after = world.events_of(&thread, "thread.can").await;
    assert_eq!(
        after.len(),
        said.len() + 1,
        "said once more, as the turn ended"
    );
    assert_eq!(after.last().unwrap()["now"], "starts");
}

/// While the engine drains before a restart, a message sent now waits
/// for it (ADR 0086, decision 6): the Task says `restarts`, by a fact
/// once a message waits, and the message's turn waits in the queue until
/// the drain ends; then it runs, and the Task says `starts` again.
#[tokio::test]
async fn a_message_sent_while_the_engine_drains_waits_for_the_restart() {
    let root = tempfile::tempdir().unwrap();
    let working = Working::new();
    let agents = Agents::new(harnesses()).counted_in(working.clone());
    let world = World::new_with(root.path(), agents).await;
    let (thread, view) = world.finish(None, "hello").await;
    let thread = &thread;
    assert_eq!(view.now, Some(Now::Starts), "nothing drains yet");

    let before = world.events_of(thread, "thread.can").await;
    let drain = working.drain();
    world.until(thread, |v| v.now == Some(Now::Restarts)).await;
    let said = world.events_of(thread, "thread.can").await;
    assert_eq!(
        said.len(),
        before.len(),
        "a Task at rest is said as it moves"
    );

    let waits = world.send(Some(thread), "after the restart").await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    let view = world.thread(thread).await;
    assert_eq!(state(&view, &waits["turn"]), Some(TurnState::Queued));
    assert_eq!(view.now, Some(Now::Restarts), "still, with one waiting");
    let said = world.events_of(thread, "thread.can").await;
    assert_eq!(said.last().unwrap()["now"], "restarts", "said by a fact");

    drop(drain);
    let view = world.ended(&waits).await;
    assert_eq!(state(&view, &waits["turn"]), Some(TurnState::Done));
    let view = world.until(thread, |v| v.now == Some(Now::Starts)).await;
    assert_eq!(view.now, Some(Now::Starts));
}

/// Which machine the Person writes from goes before the message only
/// when it is not the one the session was told of, and the Thread shows
/// the message as written (ADR 0122).
#[tokio::test]
async fn the_agent_reads_which_machine_its_person_writes_from_once_it_changes() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (thread, _) = world.finish(None, "hello").await;
    let mac = json!({ "machine": "MacBook\u{202E} Pro\u{7}", "here": false });
    let arc = json!({ "machine": "arc", "here": true });
    let said = async |text: &str, from: Option<&Value>| {
        let mut params = json!({ "thread": thread, "text": text });
        if let Some(from) = from {
            params["from"] = from.clone();
        }
        let sent = world
            .call(world.person(), "agents.send", params)
            .await
            .unwrap();
        let view = world
            .until(&thread, |v| {
                state(v, &sent["turn"]) == Some(TurnState::Done)
            })
            .await;
        let shown = texts(&view).contains(&format!("message: {text}"));
        (shown, last_reply(&view))
    };

    // A command runs as it is, and tells the session of no machine.
    let (_, read) = said("/compact", Some(&mac)).await;
    assert_eq!(read, "message: You said: /compact");
    let (shown, read) = said("what did you read", Some(&mac)).await;
    assert!(shown, "the Task shows it as written");
    assert!(
        read.contains(
            " read: Your Person writes this from their machine \"MacBook Pro\", not from this one"
        ),
        "{read}"
    );
    assert!(read.ends_with("\n\nwhat did you read"), "{read}");
    let (_, read) = said("what did you read", Some(&mac)).await;
    assert!(
        read.ends_with(" read: what did you read"),
        "the same machine says nothing: {read}"
    );
    let (_, read) = said("what did you read", Some(&arc)).await;
    assert!(
        read.ends_with(
            " read: Your Person writes this from this machine, \"arc\", again.\n\nwhat did you read"
        ),
        "{read}"
    );
}

/// A tab the Person lent the Thread, as the browser says it: the Thread
/// shows its line at once, and its Agent reads it before its next message
/// (ADR 0083, decision 4).
#[tokio::test]
async fn a_tab_lent_to_the_thread_shows_at_once_and_goes_before_the_next_prompt() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (thread, _) = world.finish(None, "hello").await;
    let lent = "You lent this Task a tab · “Fix login redirect #598”";
    let told = json!({ "thread": thread, "notice": lent });
    world
        .call(world.person(), "browser.say", told)
        .await
        .unwrap();
    let view = world
        .until(&thread, |v| last_reply(v) == format!("notice: {lent}"))
        .await;
    assert_eq!(view.turns.len(), 1, "it starts no turn");

    let (_, view) = world.finish(Some(&thread), "read the review").await;
    let said = last_reply(&view);
    assert!(
        said.starts_with("message: You said: Since your last turn, Banda told your Person this"),
        "{said}"
    );
    assert!(
        said.ends_with(&format!("\n- {lent}\n\nread the review")),
        "{said}"
    );
}

/// An App takes back what it asked, as the browser does once every tab
/// it asked on closed (#1949): the Question closes unanswered, and the
/// Task asks no more. Only its own open Question.
#[tokio::test]
async fn an_app_takes_back_its_question_and_the_task_asks_no_more() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (thread, _) = world.finish(None, "hello").await;
    let agent = Participant::Agent(world.listed(&thread).await.agent);
    let ask = ItemId::new();
    let choices = json!([{ "id": "once", "name": "Once", "allows": true, "always": false }]);
    let asked = json!({ "thread": thread, "ask": ask, "title": "Let it use github.com?", "choices": choices });
    world.call(agent, "browser.asked", asked).await.unwrap();
    world.until(&thread, |v| asked_of(v, ask).is_some()).await;
    assert_eq!(world.listed(&thread).await.asking.len(), 1, "the Task asks");

    // Another App's ID, or one of no Question, closes nothing.
    let unasked = |ask: Value| json!({ "thread": thread, "ask": ask });
    world
        .call(agent, "browser.unasked", unasked(json!(ItemId::new())))
        .await
        .unwrap();
    world
        .call(agent, "browser.unasked", unasked(json!(ask)))
        .await
        .unwrap();
    world
        .until(&thread, |v| asked_of(v, ask) == Some(QuestionState::Closed))
        .await;
    assert_eq!(
        world.events_of(&thread, "question.closed").await,
        [json!({ "item": ask })]
    );
    assert!(
        world.listed(&thread).await.asking.is_empty(),
        "it asks no more"
    );
    // Taken back again, it closes once.
    world
        .call(agent, "browser.unasked", unasked(json!(ask)))
        .await
        .unwrap();
    world.finish(Some(&thread), "go on").await;
    assert_eq!(world.events_of(&thread, "question.closed").await.len(), 1);
}

/// The state of the Question `ask` in `view`, if it is there.
fn asked_of(view: &ThreadView, ask: ItemId) -> Option<QuestionState> {
    view.items.iter().find_map(|item| match &item.body {
        Body::Question { state, .. } if item.id == ask => Some(*state),
        _ => None,
    })
}

/// An App asks the Person in a Task, as the browser does of a site in a
/// machine's tab (ADR 0132, decision 5): an ordinary Question that no
/// Harness waits for and that outlives its turn, and the Agent hears what
/// they chose once the App says it acted (`asks.rs`).
#[tokio::test]
async fn an_app_asks_in_a_task_and_its_agent_hears_the_answer_once_the_app_acted() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (thread, view) = world.finish(None, "hello").await;
    let turn = view.turns[0].id;
    let agent = Participant::Agent(world.listed(&thread).await.agent);
    let ask = ItemId::new();
    let choice = |id: &str, name: &str, allows: bool| json!({ "id": id, "name": name, "allows": allows, "always": false });
    let choices = json!([
        choice("once", "Once", true),
        choice("always", "Always", true),
        choice("deny", "Deny", false)
    ]);
    let title = "Let this Task use github.com in its browser on arc?";
    let note = "Once is for this Task, until Banda restarts.";
    let asks = |ask: Value, thread: Value, choices: Value| {
        let asked = json!({ "thread": thread, "ask": ask, "title": title, "note": note, "choices": choices });
        world.call(agent, "browser.asked", asked)
    };
    // One that offers no answer, or names no Task of the Project, asks
    // nothing.
    asks(json!(ItemId::new()), thread.clone(), json!([]))
        .await
        .unwrap();
    asks(json!(ItemId::new()), json!(ItemId::new()), choices.clone())
        .await
        .unwrap();
    asks(json!(ask), thread.clone(), choices.clone())
        .await
        .unwrap();
    // Asked again by the same ID, it is asked once.
    asks(json!(ask), thread.clone(), choices.clone())
        .await
        .unwrap();
    let view = world.until(&thread, |v| asked(v).is_some()).await;
    let questions: Vec<&Item> = (view.items.iter())
        .filter(|item| matches!(item.body, Body::Question { .. }))
        .collect();
    assert_eq!(questions.len(), 1, "{:?}", texts(&view));
    let question = questions[0];
    assert_eq!(
        (question.id, question.turn, question.author),
        (ask, Some(turn), agent)
    );
    assert!(matches!(
        &question.body,
        Body::Question { title: t, app: Some(app), note: Some(n), .. }
            if t == title && app == "browser" && n == note
    ));
    let said = world.events_of(&thread, "question.asked").await;
    assert_eq!(said.len(), 1);
    assert_eq!(
        (&said[0]["item"], &said[0]["app"], &said[0]["note"]),
        (&json!(ask), &json!("browser"), &json!(note))
    );
    assert_eq!(world.listed(&thread).await.asking.len(), 1, "the Task asks");

    // The Agent ends its turn to wait, and another: the Question waits on.
    let (_, view) = world.finish(Some(&thread), "go on").await;
    assert_eq!(asked(&view), Some((ask, None)));
    // What its App says before the answer, the Agent does not hear.
    let heard = |says: &str| {
        let heard = json!({ "thread": thread, "ask": ask, "says": says });
        world.call(world.person(), "browser.heard", heard)
    };
    heard("too early").await.unwrap();
    // The App's facts are read by one listener, in order, apart from the
    // call: a Question asked in another Task after the early word shows
    // once the listener is past it, so the answer comes after it (#3047).
    let (other, _) = world.finish(None, "hi there").await;
    asks(json!(ItemId::new()), other.clone(), choices.clone())
        .await
        .unwrap();
    world.until(&other, |v| asked(v).is_some()).await;

    world.answer(ask, "once").await;
    assert_eq!(
        world.events_of(&thread, "question.answered").await,
        [json!({ "item": ask, "choice": "once" })]
    );
    // Once its App acted, the Agent hears it as its Person's message,
    // which starts a turn.
    let says = "github.com: allowed once. Carry on.";
    heard(says).await.unwrap();
    let view = world
        .until(&thread, |v| {
            v.turns.len() == 3 && v.turns[2].state == TurnState::Done
        })
        .await;
    let told: Vec<&Item> = (view.items.iter())
        .filter(|item| matches!(&item.body, Body::Message { text, .. } if text == says))
        .collect();
    assert_eq!(told.len(), 1, "{:?}", texts(&view));
    assert_eq!(told[0].author, world.person());
    // Its App's words say what came of the answer: no Question stands for them.
    assert!(answers_told(&view).is_empty());
    assert!(!texts(&view).contains(&"message: too early".to_owned()));
    // No Harness waited for the answer, so none failed to get it: the
    // Question keeps its answer.
    let kept = view.items.iter().find(|item| item.id == ask).unwrap();
    assert!(matches!(
        &kept.body,
        Body::Question { state: QuestionState::Answered, answer: Some(a), .. } if a == "once"
    ));
    assert!(world.events_of(&thread, "question.closed").await.is_empty());
}

#[tokio::test]
async fn a_failed_turn_can_be_tried_again_once_it_is_the_latest() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (sent, _) = failing(&world, "flaky one").await;
    let retry = |turn: &Value| {
        world.call(
            world.person(),
            "agents.retry",
            json!({ "turn": turn.clone() }),
        )
    };
    let again = retry(&sent["turn"]).await.unwrap();
    assert_eq!(again["item"], sent["item"], "the same message");
    let view = world
        .until(&sent["task"], |v| {
            state(v, &again["turn"]) == Some(TurnState::Done)
        })
        .await;
    assert_eq!(state(&view, &sent["turn"]), Some(TurnState::Failed));
    assert_eq!(opened(root.path(), &sent["turn"]).0, "person");
    assert_eq!(opened(root.path(), &again["turn"]).0, "retry");
    assert_eq!(texts(&view).last().unwrap(), "message: You said: flaky one");
    assert_eq!(
        view.items
            .iter()
            .filter(|i| matches!(i.body, Body::Message { .. }) && i.turn.is_none())
            .count(),
        1,
        "the message is not posted twice"
    );

    let twice = retry(&sent["turn"]).await.unwrap();
    assert_eq!(twice, Value::Null, "it went again already: nothing to do");
    let refused = retry(&again["turn"]).await.unwrap_err();
    assert!(refused.message.contains("failed"), "{}", refused.message);

    // A failed turn with a later one after it, which ran another message.
    let thread = &sent["task"];
    let flaky = world.send(Some(thread), "flaky two").await;
    world
        .until(thread, |v| {
            state(v, &flaky["turn"]) == Some(TurnState::Failed)
        })
        .await;
    let later = world.send(Some(thread), "later").await;
    world
        .until(thread, |v| {
            state(v, &later["turn"]) == Some(TurnState::Done)
        })
        .await;
    let refused = retry(&flaky["turn"]).await.unwrap_err();
    assert!(refused.message.contains("latest"), "{}", refused.message);
}

/// A World whose fake agent has an account in `home`, signed out.
async fn signed_out(root: &Path, home: &Path) -> World {
    let home = home.display().to_string();
    let agents = Agents::new(harnesses_with(&[("FAKE_AGENT_HOME", &home)]));
    World::new_with(root, agents).await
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

    async fn account(&self) -> Value {
        self.account_of("fake").await.unwrap()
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

#[tokio::test]
async fn a_person_signs_in_in_a_terminal_and_the_harness_starts_again() {
    let (root, home) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let world = signed_out(root.path(), home.path()).await;
    let (sent, view) = failing(&world, "hello").await;
    assert_eq!(view.turns[0].failure, Some(Failure::SignIn));

    let account = world.account().await;
    let ways = account["ways"].as_array().unwrap();
    assert_eq!(ways.len(), 2, "{account}");
    let terminal = &ways[0]["terminal"];
    assert_eq!(ways[0]["name"], "Fake account");
    assert_eq!(terminal["program"], fake_agent().display().to_string());
    assert_eq!(terminal["args"], json!(["--sign-in"]), "its own program");
    let home_path = home.path().display().to_string();
    assert_eq!(
        terminal["env"]["FAKE_AGENT_HOME"], home_path,
        "and its account"
    );
    assert!(
        ways[1].get("terminal").is_none(),
        "the other it does by itself"
    );

    // What a terminal does: the Person pastes the code the browser shows.
    let mut signing_in = std::process::Command::new(fake_agent())
        .arg("--sign-in")
        .env("FAKE_AGENT_HOME", &home_path)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::null())
        .spawn()
        .unwrap();
    use std::io::Write as _;
    signing_in
        .stdin
        .take()
        .unwrap()
        .write_all(b"fake-code\n")
        .unwrap();
    assert!(
        signing_in.wait().unwrap().success(),
        "a right code signs in"
    );
    let (ended, again) = world.retried(&sent).await;
    assert_eq!(
        ended,
        TurnState::Failed,
        "the Harness read its account when it started"
    );
    world.sign_in(world.person(), "fake-sign-in").await.unwrap();
    let (ended, _) = world.retried(&again).await;
    assert_eq!(ended, TurnState::Done, "it starts again");
}

#[tokio::test]
async fn a_terminals_sign_in_tries_the_turn_that_needed_it_again_once() {
    let (root, home) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let world = signed_out(root.path(), home.path()).await;
    let (sent, _) = failing(&world, "hello").await;
    // What the way's program does in a terminal that ended with code 0.
    std::fs::write(home.path().join("signed-in"), "yes").unwrap();

    // A terminal Pane sends these once its program ended well: the sign-in
    // on the machine, then the retry in its Project (ADR 0040, decision 5).
    // Another window, or the same one after a reload, sends the same ones.
    let (signing, retrying) = (CommandId::new(), CommandId::new());
    let way = json!({ "harness": "fake", "way": "fake-sign-in" });
    let turn = json!({ "turn": sent["turn"] });
    let done = || async {
        let (kernel, who) = (&world.kernel, world.person());
        let method = "harnesses.sign_in";
        let signed = kernel.call(who, method, None, Some(signing), way.clone());
        assert_eq!(signed.await.unwrap(), Value::Null);
        let (project, method) = (Some(world.project), "agents.retry");
        kernel
            .call(who, method, project, Some(retrying), turn.clone())
            .await
    };
    let again = done().await.unwrap();
    assert_eq!(done().await.unwrap(), again, "once");
    let view = world
        .until(&sent["task"], |v| {
            state(v, &again["turn"]) == Some(TurnState::Done)
        })
        .await;
    assert_eq!(view.turns.len(), 2, "one turn went again");
}

#[tokio::test]
async fn a_harness_signs_in_by_itself_for_a_person_only() {
    let (root, home) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let world = signed_out(root.path(), home.path()).await;
    let (sent, _) = failing(&world, "hello").await;

    let agent = world.agent();
    let refused = world.sign_in(agent, "fake-browser").await.unwrap_err();
    assert_eq!(refused.code, Code::Forbidden);
    let refused = world
        .sign_in(world.person(), "elsewhere")
        .await
        .unwrap_err();
    assert_eq!(refused.code, Code::NotFound);
    assert_eq!(refused.message, "Fake offers no such way to sign in.");

    world.sign_in(world.person(), "fake-browser").await.unwrap();
    assert_eq!(world.retried(&sent).await.0, TurnState::Done);
}

#[tokio::test]
async fn a_harness_says_who_is_signed_in_and_signs_out() {
    let (root, home) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let world = signed_out(root.path(), home.path()).await;
    let account = world.account().await;
    assert_eq!(account["adapter"]["name"], "banda-fake-agent", "{account}");
    assert_eq!(account["signs_out"], false, "no one to sign out");
    let no_one = &account["signed_in_as"];
    assert_eq!(no_one["signed_in"], false, "{account}");
    assert_eq!(no_one["label"], "Not logged in");

    world.sign_in(world.person(), "fake-browser").await.unwrap();
    let account = world.account().await;
    assert_eq!(account["signs_out"], true, "an account signs out");
    let signed_in = &account["signed_in_as"];
    assert_eq!(signed_in["signed_in"], true, "{signed_in}");
    assert_eq!(signed_in["label"], "Fake Pro");
    assert_eq!(signed_in["email"], "person@example.invalid");

    let sign_out = |who| world.on_machine(who, "sign_out", json!({ "harness": "fake" }));
    let refused = sign_out(world.agent()).await.unwrap_err();
    assert_eq!(refused.code, Code::Forbidden);
    sign_out(world.person()).await.unwrap();
    let account = world.account().await;
    assert_eq!(account["signed_in_as"]["signed_in"], false, "{account}");
    let (_, view) = failing(&world, "hello").await;
    assert_eq!(
        view.turns[0].failure,
        Some(Failure::SignIn),
        "it is signed out"
    );
}

#[tokio::test]
async fn a_sign_in_on_the_machine_starts_each_projects_harness_again() {
    let (root, home) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let world = signed_out(root.path(), home.path()).await;
    let list = world.on_machine(world.person(), "list", json!({})).await;
    assert_eq!(list.unwrap()[0]["id"], "fake");
    let (sent, view) = failing(&world, "hello").await;
    assert_eq!(view.turns[0].failure, Some(Failure::SignIn));

    let fake = json!({ "harness": "fake" });
    let accounted = world.on_machine(world.person(), "account", fake).await;
    let accounted = accounted.unwrap();
    assert!(accounted["at"].is_i64(), "{accounted}");

    world.sign_in(world.person(), "fake-browser").await.unwrap();
    let machine = world.kernel.machine().unwrap();
    let log = world.kernel.follow(world.person(), machine).await.unwrap();
    let events = log.events_after(0, account_changed(), 100).await.unwrap();
    let changed: Vec<_> = events.iter().map(|e| e.subject.as_deref()).collect();
    assert_eq!(
        changed,
        [Some("fake")],
        "the machine says the account changed"
    );
    assert_eq!(
        world.retried(&sent).await.0,
        TurnState::Done,
        "the Project's Harness started again, and read the account"
    );
}

/// The fake agent as the only Harness, running the CLI `program`.
fn with_cli(program: &str) -> Agents {
    with_cli_since(program, None)
}

/// The fake agent running the CLI `program`, which must be at least
/// `minimum`.
fn with_cli_since(program: &str, minimum: Option<&str>) -> Agents {
    Agents::new(Harnesses::new(vec![Harness {
        id: "fake".into(),
        name: "Fake".into(),
        short: None,
        command: fake_agent().display().to_string(),
        enabled: true,
        retired: None,
        login: None,
        named_at: None,
        args: Vec::new(),
        env: Default::default(),
        cli: Some(Cli {
            program: program.to_owned(),
            variable: "FAKE_AGENT_CLI".to_owned(),
            minimum: minimum.map(str::to_owned),
        }),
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
    }]))
}

// Its CLI is a `sh` script that runs by its exec bit.
#[cfg(unix)]
#[tokio::test]
async fn a_harness_runs_the_persons_own_cli_and_says_its_version() {
    let (root, bin) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let cli = fake_cli(bin.path());
    let agents = with_cli_since(&cli.display().to_string(), Some("9.9.9"));
    let world = World::new_with(root.path(), agents).await;
    let account = world.account().await;
    assert_eq!(
        account["cli"]["path"],
        cli.display().to_string(),
        "{account}"
    );
    assert_eq!(account["cli"]["version"], "9.9.9");
    assert!(account["cli"].get("outdated").is_none(), "{account}");
    let (_, view) = world.finish(None, "hello").await;
    assert_eq!(view.offer.outdated, None);
}

/// Every Harness process starts in the environment of the Project it is
/// for, and the machine's own in the engine's, never by the module itself
/// (ADR 0084, decisions 4 and 5): the Harness's program, and the CLI it
/// runs as it is asked its version. A short run apart from the Thread
/// runs in the process the Thread has. Each says it is a Harness's, to
/// start behind the fence: the Project's with its holes in it, in its
/// folder once the Person trusts it; the machine's and the CLI asked with
/// none (ADR 0083, decision 1).
// Its CLI is a `sh` script that runs by its exec bit.
#[cfg(unix)]
#[tokio::test]
async fn every_harness_process_starts_in_its_projects_environment() {
    let (root, bin) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let cli = fake_cli(bin.path());
    let agents = with_cli_since(&cli.display().to_string(), None);
    let owner = PersonId::new();
    let (kernel, asks) = World::open_asked(root.path(), owner, agents).await;
    let world = World::in_a_project(kernel, owner, "fake").await;

    let (thread, _) = world.finish(None, "hello").await;
    let started = asks.of("banda-fake-agent");
    let [thread_s] = &started[..] else {
        panic!("one process for the Task: {started:?}");
    };
    assert_eq!(thread_s.how, How::Spawn);
    let project = world.project.to_string();
    assert_eq!(thread_s.program.env["BANDA_PROJECT"], project);
    let opened = world.kernel.project(world.project).await.unwrap();
    assert_eq!(thread_s.program.cwd, Some(opened.folder()), "its folder");
    assert_eq!(thread_s.program.whose(), Whose::Harness);
    let holes = Holes {
        reads: vec![opened.data().join("files")],
        // The Arcs' Memory, and no wider (#3626).
        writes: vec![opened.data().join("memory").join("arcs")],
        ..Holes::default()
    };
    assert_eq!(thread_s.program.holes(), Some(&holes), "its kept files");
    let asked_cli = asks.of("fake-cli");
    let [version] = &asked_cli[..] else {
        panic!("its CLI asked once: {asked_cli:?}");
    };
    assert_eq!(version.program.args, ["--version"]);
    assert_eq!(version.program.env["BANDA_PROJECT"], project);
    assert_eq!(version.program.whose(), Whose::HarnessProbe);
    assert_eq!(version.program.holes(), Some(&Holes::default()));

    // The machine's own process, which only says who is signed in.
    world.account().await;
    let started = asks.of("banda-fake-agent");
    assert_eq!(started.len(), 2, "{started:?}");
    let machine_s = &started[1].program;
    assert!(!machine_s.env.contains_key("BANDA_PROJECT"));
    assert_eq!(machine_s.whose(), Whose::Harness);
    let none = (machine_s.cwd.as_ref(), machine_s.holes());
    assert_eq!(none, (None, Some(&Holes::default())), "no Project's");
    assert_eq!(
        asks.of("fake-cli").len(),
        3,
        "its start and the account ask"
    );

    // A short run goes to the Thread's process, already running.
    let written = world.written(json!({ "thread": thread, "prompt": "which session" }));
    written.await.unwrap();
    assert_eq!(asks.of("banda-fake-agent").len(), 2);

    // A Project the Person has not trusted starts its process where the
    // engine runs, with the same holes as any.
    let create = json!({ "name": "Cloned", "trusted": false });
    let cloned = (world.kernel)
        .call(
            world.person(),
            "projects.create",
            None,
            Some(CommandId::new()),
            create,
        )
        .await
        .unwrap();
    let cloned = World {
        kernel: world.kernel.clone(),
        owner: world.owner,
        project: serde_json::from_value(cloned["id"].clone()).unwrap(),
        harness: world.harness.clone(),
    };
    cloned.finish(None, "hello").await;
    let started = asks.of("banda-fake-agent");
    let [.., cloned_s] = &started[..] else {
        panic!("its own process: {started:?}");
    };
    assert_eq!(started.len(), 3, "{started:?}");
    let opened = cloned.kernel.project(cloned.project).await.unwrap();
    assert!(!opened.trusted());
    assert_eq!(cloned_s.program.cwd, None, "not in its folder");
    // Not trusted, it has no Arc, and no hole to their Memory (#3626).
    let holes = Holes {
        reads: vec![opened.data().join("files")],
        ..Holes::default()
    };
    assert_eq!(cloned_s.program.holes(), Some(&holes));
}

/// A CLI in `folder` that says it is 9.9.9.
#[cfg(unix)]
fn fake_cli(folder: &Path) -> PathBuf {
    let cli = folder.join("fake-cli");
    install_cli(&cli, "9.9.9");
    cli
}

#[cfg(unix)]
fn install_cli(cli: &Path, version: &str) {
    install_program(cli, &format!("#!/bin/sh\necho '{version} (Fake CLI)'\n"));
}

#[cfg(unix)]
fn install_program(path: &Path, script: &str) {
    use std::os::unix::fs::PermissionsExt as _;
    let next = path.with_extension("new");
    std::fs::write(&next, script).unwrap();
    std::fs::set_permissions(&next, std::fs::Permissions::from_mode(0o755)).unwrap();
    std::fs::rename(next, path).unwrap();
}

#[cfg(unix)]
#[tokio::test]
async fn an_updated_cli_waits_for_other_tasks_then_resumes_the_same_session() {
    let root = tempfile::tempdir().unwrap();
    let cli = fake_cli(root.path());
    let world = World::new_with(root.path(), with_cli(cli.to_str().unwrap())).await;
    let (thread, (session, process)) = ask_session(&world, None).await;
    let other = world.send(None, "please ask first").await;
    let view = world.until(&other["task"], asking).await;
    let (question, _) = open(&view).unwrap();

    install_cli(&cli, "9.10.0");
    let (_, (_, busy)) = ask_session(&world, Some(&thread)).await;
    assert_eq!(process, busy, "the other Task still waits for an answer");
    world
        .call(
            world.person(),
            "agents.answer",
            json!({ "item": question, "choice": "allow" }),
        )
        .await
        .unwrap();
    world
        .until(&other["task"], |v| {
            state(v, &other["turn"]) == Some(TurnState::Done)
        })
        .await;

    let (_, (again, fresh)) = ask_session(&world, Some(&thread)).await;
    assert_ne!(process, fresh);
    assert_eq!(session, again);
    let (_, (_, kept)) = ask_session(&world, Some(&thread)).await;
    assert_eq!(fresh, kept, "one replacement");
}

// Its CLI is a `sh` script that runs by its exec bit.
#[cfg(unix)]
#[tokio::test]
async fn a_cli_older_than_its_harness_supports_runs_and_its_threads_warn() {
    let (root, bin) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let cli = fake_cli(bin.path()).display().to_string();
    let world = World::new_with(root.path(), with_cli_since(&cli, Some("9.10.0"))).await;
    let warning = "fake-cli 9.9.9 is older than 9.10.0, which Banda's Fake adapter was \
                   built for. It still runs, but some things may not work until you update it.";
    let account = world.account().await;
    assert_eq!(account["cli"]["outdated"], warning, "{account}");
    let (thread, view) = world.finish(None, "hello").await;
    assert_eq!(view.turns[0].state, TurnState::Done, "it still runs");
    assert_eq!(view.offer.outdated.as_deref(), Some(warning));

    // The Person updates it and checks again.
    install_cli(Path::new(&cli), "9.10.0");
    let account = world.account().await;
    assert_eq!(account["cli"]["version"], "9.10.0");
    assert!(account["cli"].get("outdated").is_none(), "{account}");
    let (_, view) = world.finish(Some(&thread), "hello again").await;
    assert_eq!(view.offer.outdated, None);
}

#[tokio::test]
async fn a_harness_whose_cli_is_not_installed_does_not_start() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new_with(root.path(), with_cli("banda-no-such-cli")).await;
    let refused = world.account_of("fake").await.unwrap_err();
    assert_eq!(refused.code, Code::Conflict);
    assert!(
        refused.message.contains("not installed"),
        "{}",
        refused.message
    );
    // It stays so until the Person installs it: a final refusal, which a
    // sign-in's receipt keeps (ADR 0082, decision 4).
    let refused = world.sign_in(world.person(), "fake-browser").await;
    let refused = refused.unwrap_err();
    assert_eq!(refused.code, Code::Conflict, "{refused:?}");
    assert!(refused.code.is_final());
}

/// A Harness that did not start may start when asked again: its sign-in
/// is refused as `internal`, which the receipt does not keep, so the same
/// command sent again runs (ADR 0082, decision 4).
#[tokio::test]
async fn a_sign_in_whose_harness_did_not_start_runs_when_sent_again() {
    let (root, home, bin) = (
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
    );
    let home = home.path().display().to_string();
    let program = bin.path().join("fake-agent");
    let mut fake = fake_with(&[("FAKE_AGENT_HOME", &home)]);
    fake.command = program.display().to_string();
    let agents = Agents::new(Harnesses::new(vec![fake]));
    let world = World::new_with(root.path(), agents).await;

    let command = CommandId::new();
    let way = json!({ "harness": "fake", "way": "fake-browser" });
    let sign_in = || {
        let (kernel, who) = (&world.kernel, world.person());
        kernel.call(who, "harnesses.sign_in", None, Some(command), way.clone())
    };
    let refused = sign_in().await.unwrap_err();
    assert_eq!(refused.code, Code::Internal, "{refused:?}");
    assert!(refused.message.starts_with("Fake "), "{}", refused.message);

    // Its program is there now, as after an install that was still going.
    #[cfg(unix)]
    std::os::unix::fs::symlink(fake_agent(), &program).unwrap();
    // A copy, as a link on Windows needs Developer Mode; Windows starts
    // `fake-agent` as `fake-agent.exe`.
    #[cfg(windows)]
    std::fs::copy(
        fake_agent().with_extension("exe"),
        program.with_extension("exe"),
    )
    .unwrap();
    assert_eq!(sign_in().await.unwrap(), Value::Null, "it ran this time");
    let account = world.account().await;
    assert_eq!(account["signed_in_as"]["signed_in"], true, "{account}");
}

#[tokio::test]
async fn a_harness_that_does_not_report_shows_no_one() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let account = world.account().await;
    assert!(account.get("signed_in_as").is_none(), "{account}");
    assert_eq!(account["signs_out"], false);
    let refused = world
        .on_machine(world.person(), "sign_out", json!({ "harness": "fake" }))
        .await
        .unwrap_err();
    // It does not sign out from Banda for as long as it runs so.
    assert_eq!(refused.code, Code::Conflict, "{refused:?}");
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

#[tokio::test]
async fn a_threads_settings_become_its_harnesss_options() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (thread, view) = world.finish(None, "which settings").await;
    assert_eq!(
        last_reply(&view),
        "message: Mode bypassPermissions, model fast, brief false",
        "full access is the default"
    );
    assert_eq!(view.settings, Settings::default());
    let offered: Vec<_> = view.offer.options.iter().map(|o| o.id.as_str()).collect();
    assert_eq!(
        offered,
        ["model", "effort", "fast", "brief"],
        "the mode stands for the Harness's own"
    );
    assert!(view.offer.plans);

    world
        .configure(
            &thread,
            json!({ "mode": "supervised", "options": { "model": "smart", "brief": true } }),
        )
        .await;
    let (_, view) = world.finish(Some(&thread), "which settings").await;
    assert_eq!(
        last_reply(&view),
        "message: Mode default, model smart, brief true"
    );
    assert_eq!(view.settings.mode, Mode::Supervised);
    let model = &view.offer.options[0];
    assert_eq!(model.value, OptionValue::Choice("smart".into()));

    world
        .configure(&thread, json!({ "mode": "full_access", "plan": true }))
        .await;
    let (_, view) = world.finish(Some(&thread), "which settings").await;
    assert_eq!(
        last_reply(&view),
        "message: Mode plan, model smart, brief true"
    );

    assert!(world.listed(&thread).await.plan_mode);
    let (_, view) = world.finish(Some(&thread), "plan done").await;
    assert_eq!(last_reply(&view), "message: The plan is ready.");
    assert!(!world.listed(&thread).await.plan_mode);
    assert_eq!(
        (view.settings.mode, view.settings.plan),
        (Mode::AcceptEdits, false),
        "the Task follows the Harness out of its plan"
    );
}

/// ADR 0200 (#4006): a Task's view lists its Agent's own modes, in its
/// order and but its plan, each with its shield. The one its Person picks
/// runs, and the Task's mode becomes its shield; Banda's word set alone
/// since, as an older window sends it, lets the own one go.
#[tokio::test]
async fn a_task_lists_its_agents_own_modes_and_runs_the_one_picked() {
    use banda_agents::model::Shield;
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (thread, view) = world.finish(None, "which settings").await;
    let listed: Vec<_> = (view.offer.modes.iter())
        .map(|m| (m.id.as_str(), m.name.as_str(), m.shield))
        .collect();
    assert_eq!(
        listed,
        [
            ("default", "Manual", Some(Shield::Asks)),
            ("acceptEdits", "Accept edits", Some(Shield::Edits)),
            ("auto", "Auto", Some(Shield::Decides)),
            (
                "bypassPermissions",
                "Bypass permissions",
                Some(Shield::Full)
            ),
        ]
    );

    let picked = json!({ "mode": "full_access", "own_mode": "acceptEdits" });
    world.configure(&thread, picked).await;
    let (_, view) = world.finish(Some(&thread), "which settings").await;
    assert_eq!(
        last_reply(&view),
        "message: Mode acceptEdits, model fast, brief false"
    );
    let settings = &view.settings;
    assert_eq!(
        (settings.mode, settings.own_mode.as_deref()),
        (Mode::AcceptEdits, Some("acceptEdits"))
    );

    // An older window sends Banda's word alone.
    world.configure(&thread, json!({ "mode": "auto" })).await;
    let (_, view) = world.finish(Some(&thread), "which settings").await;
    assert_eq!(
        last_reply(&view),
        "message: Mode auto, model fast, brief false"
    );
    assert_eq!(
        (view.settings.mode, view.settings.own_mode),
        (Mode::Auto, None)
    );
}

/// ADR 0200 (#4033): a mode the Agent moves to by itself is the Task's
/// now, and stays past its turn; a mode its Agent does not offer is
/// refused.
#[tokio::test]
async fn an_agents_own_change_of_mode_is_the_tasks_and_one_it_lacks_is_refused() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (thread, _) = world.finish(None, "which settings").await;
    let (_, view) = world.finish(Some(&thread), "switch yourself").await;
    let settings = &view.settings;
    assert_eq!(
        (settings.mode, settings.own_mode.as_deref()),
        (Mode::Auto, Some("auto"))
    );
    let said = notices(&view);
    assert!(
        said.iter().any(|n| n.ends_with("switched itself to Auto.")),
        "{said:?}"
    );
    let (_, view) = world.finish(Some(&thread), "which settings").await;
    assert_eq!(
        last_reply(&view),
        "message: Mode auto, model fast, brief false"
    );

    let lacked = json!({ "thread": thread, "settings": { "mode": "auto", "own_mode": "dontAsk" } });
    let refused = world.call(world.person(), "agents.configure", lacked).await;
    let refused = refused.unwrap_err();
    assert_eq!(refused.code, Code::Invalid, "{refused:?}");
    assert!(
        refused.message.ends_with("offers no mode dontAsk here."),
        "{refused:?}"
    );
}

/// An Agent that moves itself to another of its modes after its turn
/// ended: the Task follows, and says so (ADR 0200, decision 3).
#[tokio::test]
async fn an_agents_own_change_of_mode_between_turns_is_the_tasks() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (thread, _) = world.finish(None, "switch yourself later").await;
    let view = world
        .until(&thread, |v| v.settings.own_mode.as_deref() == Some("auto"))
        .await;
    assert_eq!(view.settings.mode, Mode::Auto);
    let said = notices(&view);
    assert!(
        said.iter().any(|n| n.ends_with("switched itself to Auto.")),
        "{said:?}"
    );
}

#[tokio::test]
async fn without_modes_of_its_own_a_harness_is_answered_by_the_threads_mode() {
    let root = tempfile::tempdir().unwrap();
    let agents = Agents::new(harnesses_with(&[("FAKE_AGENT_NO_MODES", "1")]));
    let world = World::new_with(root.path(), agents).await;
    let (thread, view) = world.finish(None, "please ask first").await;
    assert_eq!(
        texts(&view),
        [
            "message: please ask first",
            "tool: Run a check (Done)",
            "message: The check passed.",
        ],
        "full access allows it without a Question"
    );
    assert!(!view.offer.plans);
    // Banda's own rows, for a Harness that offers no modes (ADR 0200).
    let rows: Vec<_> = (view.offer.modes.iter())
        .map(|mode| (mode.id.as_str(), mode.name.as_str()))
        .collect();
    assert_eq!(
        rows,
        [
            ("supervised", "Ask me"),
            ("accept_edits", "Accept edits"),
            ("full_access", "Never ask"),
        ]
    );

    world
        .configure(
            &thread,
            json!({ "mode": "accept_edits", "own_mode": "supervised" }),
        )
        .await;
    let sent = world.send(Some(&thread), "please ask first").await;
    let view = world
        .until(&thread, |v| {
            v.items.iter().any(|i| {
                matches!(
                    i.body,
                    Body::Question {
                        state: QuestionState::Open,
                        ..
                    }
                )
            })
        })
        .await;
    assert_eq!(state(&view, &sent["turn"]), Some(TurnState::Running));
}

/// An Agent whose modes Banda does not know lists them by their own
/// names, with no shield; the one picked runs, its Task's mode stays, and
/// Banda answers none of its Questions (ADR 0200, decision 2).
#[tokio::test]
async fn an_agents_modes_banda_does_not_know_are_its_own_to_keep() {
    let root = tempfile::tempdir().unwrap();
    let agents = Agents::new(harnesses_with(&[("FAKE_AGENT_OTHER_MODES", "1")]));
    let world = World::new_with(root.path(), agents).await;
    let (thread, view) = world.finish(None, "which settings").await;
    let listed: Vec<_> = (view.offer.modes.iter())
        .map(|mode| (mode.id.as_str(), mode.shield))
        .collect();
    assert_eq!(
        listed,
        [("default", None), ("autoEdit", None), ("yolo", None)]
    );
    assert!(view.offer.options.iter().all(|o| o.id != "mode"));
    let mode = view.settings.mode;

    world
        .configure(&thread, json!({ "mode": mode, "own_mode": "yolo" }))
        .await;
    let (_, view) = world.finish(Some(&thread), "which settings").await;
    assert_eq!(view.settings.mode, mode, "its mode stays as it was");
    assert!(
        last_reply(&view).starts_with("message: Mode yolo,"),
        "{}",
        last_reply(&view)
    );
    // Gemini's `default` is none of Claude Code's, and sets no mode.
    world
        .configure(&thread, json!({ "mode": mode, "own_mode": "default" }))
        .await;
    world
        .configure(&thread, json!({ "mode": mode, "own_mode": "yolo" }))
        .await;
    let sent = world.send(Some(&thread), "please ask first").await;
    let view = world
        .until(&thread, |v| {
            v.items.iter().any(|i| {
                matches!(
                    i.body,
                    Body::Question {
                        state: QuestionState::Open,
                        ..
                    }
                )
            })
        })
        .await;
    assert_eq!(state(&view, &sent["turn"]), Some(TurnState::Running));
    assert_eq!(view.settings.mode, mode);
}

/// A model its Harness offers not here: the divider says so, and what the
/// Task runs on in its place (#3529).
#[tokio::test]
async fn a_model_not_offered_is_said_with_the_one_that_runs_instead() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let params = json!({
        "harness": world.harness,
        "text": "which settings",
        "settings": { "options": { "model": "nonesuch" } },
    });
    let sent = world
        .call(world.person(), "agents.send", params)
        .await
        .unwrap();
    let view = world
        .until(&sent["task"], |v| {
            state(v, &sent["turn"]) == Some(TurnState::Done)
        })
        .await;
    let changed = view.items.iter().find_map(|item| match &item.body {
        Body::Moved { changed, .. } => Some(changed),
        _ => None,
    });
    let changed = changed.expect("a divider");
    assert_eq!(changed.missing.as_deref(), Some("nonesuch"));
    assert_eq!(
        changed.instead.as_deref(),
        Some("Fast"),
        "the Harness's own"
    );
}

#[tokio::test]
async fn a_new_thread_starts_with_full_access_and_what_its_harness_offers() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let first = world.defaults().await;
    assert_eq!(first["settings"]["mode"], "full_access");
    assert_eq!(first["offer"]["options"], json!([]), "nothing offered yet");

    let params = json!({
        "harness": world.harness,
        "text": "which settings",
        "settings": { "mode": "auto", "options": { "model": "smart" } },
    });
    let sent = world
        .call(world.person(), "agents.send", params)
        .await
        .unwrap();
    let view = world
        .until(&sent["task"], |v| {
            state(v, &sent["turn"]) == Some(TurnState::Done)
        })
        .await;
    assert_eq!(view.settings.mode, Mode::Auto);
    assert_eq!(
        last_reply(&view),
        "message: Mode auto, model smart, brief false"
    );

    let after = world.defaults().await;
    assert_eq!(after["settings"]["mode"], "full_access", "a Task's own");
    let offered = after["offer"]["options"].as_array().unwrap();
    assert_eq!(offered[0]["id"], "model", "what the Harness offered");
    // A model one Task chose is not the next one's (ADR 0114): a new Task
    // shows and runs with the Harness's own, and pins nothing.
    assert_eq!(offered[0]["value"], "fast", "the Harness's own, not smart");
    assert_eq!(after["settings"]["options"], json!({}));
    let elsewhere = world
        .call(
            world.person(),
            "agents.defaults",
            json!({ "harness": "elsewhere" }),
        )
        .await
        .unwrap_err();
    assert_eq!(elsewhere.code, Code::Invalid);
}

/// What a Harness offered in one Project, its models first, a new Task
/// offers in another where it never ran, and after the engine starts
/// again (ADR 0114, decision 5).
#[tokio::test]
async fn a_harnesss_models_are_the_machines_before_it_runs_in_a_project() {
    let (root, state) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let kept = state.path().join("offers.json");
    let agents = || Agents::new(harnesses()).offers_kept_in(kept.clone());
    let world = World::new_with(root.path(), agents()).await;
    let ran = world.finish(None, "hello").await.1.offer;
    assert!(!ran.options.is_empty());

    let params = json!({ "name": "Other" });
    let other = world.call_in(None, world.person(), "projects.create", params);
    let other = serde_json::from_value(other.await.unwrap()["id"].clone()).unwrap();
    let params = json!({ "harness": "fake" });
    let defaults = world.call_in(Some(other), world.person(), "agents.defaults", params);
    let defaults = defaults.await.unwrap();
    let offered = serde_json::to_value(&ran.options).unwrap();
    assert_eq!(defaults["offer"]["options"], offered, "in another Project");
    assert_eq!(defaults["offer"]["options"][0]["value"], "fast");
    assert_eq!(defaults["settings"]["options"], json!({}), "nothing chosen");

    let again = tempfile::tempdir().unwrap();
    let world = World::new_with(again.path(), agents()).await;
    let defaults = world.defaults().await;
    assert_eq!(defaults["offer"]["options"], offered, "after a restart");
}

/// An account that has not run yet shows what another account of its
/// Harness offers: the models are the Harness's, not the account's. They
/// are shown only: what its `[start]` names is sent as written, and its
/// own offer, once it has one, is the one shown.
#[tokio::test]
async fn an_account_that_never_ran_shows_its_harnesss_models() {
    let (root, state) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let start = "[start.second]\nmodel = \"its-own\"\n";
    std::fs::write(root.path().join("agents.toml"), start).unwrap();
    let entry = |id: &str, of: Option<&str>| Harness {
        id: id.into(),
        of: of.map(Into::into),
        ..fake_with(&[])
    };
    let list = Harnesses::new(vec![
        entry("fake", None),
        entry("second", Some("fake")),
        entry("apart", None),
    ]);
    let agents = Agents::new(list)
        .config_in(root.path().to_owned())
        .offers_kept_in(state.path().join("offers.json"));
    let world = World::new_with(root.path(), agents).await;
    let ran = world.finish(None, "hello").await.1.offer;
    let offered = serde_json::to_value(&ran.options).unwrap();

    let defaults = |harness: &'static str| {
        let params = json!({ "harness": harness });
        world.call(world.person(), "agents.defaults", params)
    };
    let second = defaults("second").await.unwrap();
    assert_eq!(second["offer"]["options"], offered, "its Harness's");
    assert_eq!(second["offer"]["plans"], false, "only its options");
    let model = &second["settings"]["options"]["model"];
    assert_eq!(model, "its-own", "as its start says, unchecked");
    let apart = defaults("apart").await.unwrap();
    assert_eq!(apart["offer"]["options"], json!([]), "another Harness's");
}

#[tokio::test]
async fn a_new_thread_starts_as_agents_toml_says_for_its_harness() {
    let root = tempfile::tempdir().unwrap();
    let start = "[start.fake]\nmode = \"auto\"\nmodel = \"smart\"\nnothing = true\n";
    std::fs::write(root.path().join("agents.toml"), start).unwrap();
    let agents = Agents::new(harnesses()).config_in(root.path().to_owned());
    let world = World::new_with(root.path(), agents).await;

    // Sent with no settings, as an Agent or the CLI sends: the entry's.
    let sent = world.send(None, "which settings").await;
    let view = world
        .until(&sent["task"], |v| {
            state(v, &sent["turn"]) == Some(TurnState::Done)
        })
        .await;
    assert_eq!(view.settings.mode, Mode::Auto);
    assert!(last_reply(&view).starts_with("message: Mode auto, model smart"));

    // The composer shows it, with only what the Harness offers.
    let defaults = world.defaults().await;
    assert_eq!(defaults["settings"]["mode"], "auto");
    assert_eq!(defaults["settings"]["options"]["model"], "smart");
    assert!(defaults["settings"]["options"].get("nothing").is_none());
}

/// A fence that does not hold, as on a system that gives no namespaces.
fn missing() -> Fence {
    Fence::missing(
        FenceWhy::NoUserNamespaces,
        "This system gives no namespaces.",
    )
}

/// A Project of an engine whose fence is `fence`.
async fn fenced_world(root: &Path, agents: Agents, fence: Fence) -> World {
    let owner = PersonId::new();
    let (kernel, _) = World::open_fenced(root, owner, agents, fence).await;
    World::in_a_project(kernel, owner, "fake").await
}

/// What `thread.configured` said why of each time Banda started the
/// Thread Supervised.
async fn started_supervised(world: &World, thread: &Value) -> Vec<Value> {
    let filter = EventFilter {
        module: Some("agents".to_owned()),
        subject: thread.as_str().map(str::to_owned),
        kinds: Some(vec!["thread.configured".to_owned()]),
    };
    let project = world.kernel.project(world.project).await.unwrap();
    let events = project.events_after(0, filter, usize::MAX).await.unwrap();
    (events.into_iter())
        .filter_map(|event| event.payload.get("supervised").cloned())
        .collect()
}

#[tokio::test]
async fn a_new_thread_starts_supervised_where_the_fence_does_not_hold_whole() {
    let partly = Fence::holds(vec![FenceLayer::Namespaces], false);
    let docker = Fence::holds(vec![FenceLayer::Namespaces, FenceLayer::Landlock], true);
    for fence in [missing(), partly, docker] {
        let root = tempfile::tempdir().unwrap();
        let world = fenced_world(root.path(), Agents::new(harnesses()), fence.clone()).await;
        let defaults = world.defaults().await;
        assert_eq!(defaults["settings"]["mode"], "supervised", "{fence:?}");
        let (thread, view) = world.finish(None, "which settings").await;
        assert_eq!(view.settings.mode, Mode::Supervised, "{fence:?}");
        assert!(last_reply(&view).starts_with("message: Mode default"));
        assert!(!view.unfenced);

        // The Person chooses Full access, knowing: it runs so.
        world
            .configure(&thread, json!({ "mode": "full_access" }))
            .await;
        let (_, view) = world.finish(Some(&thread), "which settings").await;
        assert!(view.unfenced, "{fence:?}");
        assert_eq!(view.settings.mode, Mode::FullAccess);
        assert!(last_reply(&view).starts_with("message: Mode bypassPermissions"));
        assert!(started_supervised(&world, &thread).await.is_empty());
    }
}

/// Full access in `agents.toml` is the Person's choice only as they chose
/// it in Settings, which the engine keeps: one the file says by itself,
/// written by hand or by anything else, is no one's, and where the fence
/// does not hold a new Thread starts as with no mode named. Where it holds, nothing
/// changes (ADR 0083, F0-3; Roma, 2026-11-08).
#[tokio::test]
async fn full_access_in_agents_toml_is_the_persons_choice_only_as_they_chose_it_in_settings() {
    let start = "[start.fake]\nmode = \"full_access\"\n";
    let agents = |root: &Path| {
        std::fs::write(root.join("agents.toml"), start).unwrap();
        let modes = root.join("state").join(chosen_modes::FILE);
        let agents = Agents::new(harnesses()).config_in(root.to_owned());
        (agents.modes_chosen_in(modes.clone()), modes)
    };
    let root = tempfile::tempdir().unwrap();
    let (unfenced, modes) = agents(root.path());
    let world = fenced_world(root.path(), unfenced, missing()).await;
    // Only the file says it.
    assert_eq!(world.defaults().await["settings"]["mode"], "supervised");
    let (_, view) = world.finish(None, "which settings").await;
    assert_eq!(view.settings.mode, Mode::Supervised);
    assert!(!view.unfenced);
    assert!(last_reply(&view).starts_with("message: Mode default"));

    // Chosen in Settings: it runs as chosen.
    chosen_modes::choose(&modes, "fake", Some(Mode::FullAccess)).unwrap();
    assert_eq!(world.defaults().await["settings"]["mode"], "full_access");
    let (_, view) = world.finish(None, "which settings").await;
    assert_eq!(view.settings.mode, Mode::FullAccess);
    assert!(view.unfenced);
    assert!(last_reply(&view).starts_with("message: Mode bypassPermissions"));

    // Another chosen there since, and the file's Full access is no one's.
    chosen_modes::choose(&modes, "fake", Some(Mode::Supervised)).unwrap();
    assert_eq!(world.defaults().await["settings"]["mode"], "supervised");

    // Where the fence holds, the file's goes as it is.
    let root = tempfile::tempdir().unwrap();
    let (fenced, _) = agents(root.path());
    let world = fenced_world(root.path(), fenced, holds()).await;
    assert_eq!(world.defaults().await["settings"]["mode"], "full_access");
    let (_, view) = world.finish(None, "which settings").await;
    assert_eq!(view.settings.mode, Mode::FullAccess);
    assert!(!view.unfenced);
}

/// Where the fence does not hold, a new Thread nobody chose a mode for
/// starts in Auto on a Harness Banda knows has modes of its own, and
/// Supervised on any other, where the engine's Auto never asks (ADR 0083;
/// Roma, 2026-12-03). Where it holds, both start in Full access.
#[tokio::test]
async fn a_new_thread_no_one_chose_a_mode_for_starts_in_auto_on_a_harness_with_modes_of_its_own() {
    let agents = || {
        // Banda's own entry, on the adapter it carries; and one a Person
        // wrote under its name, on an adapter of their own.
        let named = |id: &str, carried: Option<&str>| Harness {
            id: id.into(),
            carried: carried.map(str::to_owned),
            ..fake_with(&[])
        };
        let list = vec![
            fake_with(&[]),
            named("claude", Some("claude.js")),
            named("codex", None),
        ];
        Agents::new(Harnesses::new(list))
    };
    let mode = async |world: &World, harness: &str| {
        let params = json!({ "harness": harness });
        let said = world.call(world.person(), "agents.defaults", params).await;
        said.unwrap()["settings"]["mode"].clone()
    };
    let root = tempfile::tempdir().unwrap();
    let world = fenced_world(root.path(), agents(), missing()).await;
    assert_eq!(mode(&world, "claude").await, "auto");
    assert_eq!(mode(&world, "codex").await, "supervised");
    assert_eq!(mode(&world, "fake").await, "supervised");

    let root = tempfile::tempdir().unwrap();
    let world = fenced_world(root.path(), agents(), holds()).await;
    assert_eq!(mode(&world, "claude").await, "full_access");
    assert_eq!(mode(&world, "fake").await, "full_access");
}

#[test]
fn full_access_the_fence_no_longer_keeps_starts_supervised_and_says_why() {
    let root = tempfile::tempdir().unwrap();
    across_a_restart_fenced(
        root.path(),
        || Agents::new(harnesses()),
        (holds(), missing()),
        async |world| {
            let (thread, view) = world.finish(None, "which settings").await;
            assert_eq!(view.settings.mode, Mode::FullAccess, "where it holds");
            assert!(!view.unfenced);
            thread
        },
        async |world, thread| {
            let (_, view) = world.finish(Some(&thread), "which settings").await;
            assert!(last_reply(&view).starts_with("message: Mode default"));
            assert_eq!(view.settings.mode, Mode::Supervised, "and stays so");
            let why = started_supervised(world, &thread).await;
            let fence = serde_json::to_value(missing()).unwrap();
            assert_eq!(why, [json!({ "before": false, "fence": fence })]);

            // Chosen again, knowing the fence does not hold: as chosen.
            world
                .configure(&thread, json!({ "mode": "full_access" }))
                .await;
            let (_, view) = world.finish(Some(&thread), "which settings").await;
            assert!(last_reply(&view).starts_with("message: Mode bypassPermissions"));
            assert!(view.unfenced);
            assert_eq!(started_supervised(world, &thread).await.len(), 1);
        },
    );
}

/// The Person's GitHub token and their SSH agent go to a Harness's
/// programs only in a Project the Person said they trust (ADR 0083, F0-3).
#[tokio::test]
async fn only_a_project_the_person_said_they_trust_gets_their_github_token_and_ssh_agent() {
    banda_harnesses::github::keep(Some("t0ken".to_owned()));
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let (kernel, asks) = World::open_asked(root.path(), owner, Agents::new(harnesses())).await;
    // Trusted as nothing marked it foreign, which is not said.
    let world = World::in_a_project(kernel, owner, "fake").await;
    world.finish(None, "hello").await;
    let said = (world.kernel)
        .call(
            world.person(),
            "projects.create",
            None,
            Some(CommandId::new()),
            json!({ "name": "Said", "trusted": true }),
        )
        .await
        .unwrap();
    assert_eq!(said["trust_said"], true);
    let said = World {
        kernel: world.kernel.clone(),
        owner,
        project: serde_json::from_value(said["id"].clone()).unwrap(),
        harness: world.harness.clone(),
    };
    said.finish(None, "hello").await;
    let started = asks.of("banda-fake-agent");
    let token_of = |project: ProjectId| -> Vec<Option<String>> {
        (started.iter())
            .filter(|asked| asked.program.env.get("BANDA_PROJECT") == Some(&project.to_string()))
            .map(|asked| asked.program.env.get("GH_TOKEN").cloned())
            .collect()
    };
    assert_eq!(token_of(world.project), [None]);
    assert_eq!(token_of(said.project), [Some("t0ken".to_owned())]);
    // The SSH agent: its socket bound behind the fence, and its variable
    // kept, only where trust was said.
    let agent_of = |project: ProjectId| -> Vec<(bool, bool)> {
        (started.iter())
            .filter(|asked| asked.program.env.get("BANDA_PROJECT") == Some(&project.to_string()))
            .map(|asked| {
                let bound = asked.program.holes().is_some_and(|holes| holes.ssh_agent);
                let unset = asked
                    .program
                    .unset
                    .iter()
                    .any(|name| name == "SSH_AUTH_SOCK");
                (bound, unset)
            })
            .collect()
    };
    assert_eq!(agent_of(world.project), [(false, true)]);
    assert_eq!(agent_of(said.project), [(true, false)]);
}

#[tokio::test]
async fn a_message_runs_with_the_settings_it_was_sent_with() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let slow = world.send(None, "slow please").await;
    let thread = slow["task"].clone();
    world
        .configure(&thread, json!({ "mode": "supervised" }))
        .await;
    let supervised = world.send(Some(&thread), "which settings").await;
    let params = json!({
        "thread": thread,
        "text": "which settings",
        "settings": { "mode": "full_access" },
    });
    let full = world
        .call(world.person(), "agents.send", params)
        .await
        .unwrap();
    world
        .call(
            world.person(),
            "agents.stop",
            json!({ "turn": slow["turn"] }),
        )
        .await
        .unwrap();
    // The stop holds the queue until the Person lets it go.
    world
        .call(world.person(), "agents.resume", json!({ "thread": thread }))
        .await
        .unwrap();
    let view = world
        .until(&thread, |v| {
            state(v, &full["turn"]) == Some(TurnState::Done)
        })
        .await;
    let replies: Vec<_> = view
        .items
        .iter()
        .filter(|i| [&supervised["turn"], &full["turn"]].contains(&&json!(i.turn)))
        .filter(|i| matches!(i.author, Participant::Agent(_)))
        .filter_map(|i| match &i.body {
            Body::Message { text, .. } => text.split(',').next(),
            _ => None,
        })
        .collect();
    assert_eq!(replies, ["Mode default", "Mode bypassPermissions"]);
    // Its divider says the mode it runs in now (#3529). The supervised
    // turn's may say its own, as the stopped one ran before it or not.
    let divided = view.items.iter().any(|i| {
        json!(i.turn) == full["turn"]
            && matches!(&i.body, Body::Moved { changed, .. } if changed.mode == Some(Mode::FullAccess))
    });
    assert!(divided, "the full turn's divider says Full access");
}

#[tokio::test]
async fn only_a_person_chooses_how_freely_an_agent_acts() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (thread, _) = world.finish(None, "hello").await;
    let agent = world.agent();
    let settings = json!({ "mode": "full_access" });
    let configured = world
        .call(
            agent,
            "agents.configure",
            json!({ "thread": thread, "settings": settings }),
        )
        .await;
    assert_eq!(configured.unwrap_err().code, Code::Forbidden);
    let params = json!({
        "thread": thread,
        "text": "go on",
        "settings": settings,
    });
    let sent = world.call(agent, "agents.send", params).await;
    assert_eq!(sent.unwrap_err().code, Code::Forbidden);
    // Another Thread's Agent writes with the settings the Thread has.
    let (_, other) = world.finish(None, "hi there").await;
    world
        .write(agent_of(&other), Some(&thread), "go on")
        .await
        .unwrap();
}

/// Whether the Thread waits on an open Question.
fn asking(view: &ThreadView) -> bool {
    open(view).is_some()
}

#[tokio::test]
async fn a_form_question_takes_what_the_person_fills_in() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let sent = world.send(None, "choose a colour").await;
    let thread = sent["task"].clone();
    let view = world.until(&thread, asking).await;
    let question = view.items.last().unwrap();
    let Body::Question {
        title,
        choices,
        form: Some(form),
        ..
    } = &question.body
    else {
        panic!("a Question with a form: {question:?}")
    };
    assert_eq!(title, "Which colour?");
    let answers: Vec<_> = choices.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(answers, ["Submit", "Skip"]);
    let fields: Vec<_> = form.iter().map(|f| f.title.as_str()).collect();
    assert_eq!(fields, ["Colour", "Other"]);

    let answer = |choice: &str, values: Value| {
        let params = json!({ "item": question.id, "choice": choice, "values": values });
        world.call(world.person(), "agents.answer", params)
    };
    let green = answer("accept", json!({ "question_0": "Green" })).await;
    assert_eq!(
        green.unwrap_err().code,
        Code::Invalid,
        "not one of its colours"
    );
    answer("accept", json!({ "question_0": "Blue" }))
        .await
        .unwrap();
    let view = world
        .until(&thread, |v| {
            state(v, &sent["turn"]) == Some(TurnState::Done)
        })
        .await;
    assert_eq!(last_reply(&view), "message: You chose Blue.");

    let again = world.send(Some(&thread), "choose once more").await;
    let view = world.until(&thread, asking).await;
    let skip = json!({ "item": view.items.last().unwrap().id, "choice": "decline" });
    world
        .call(world.person(), "agents.answer", skip)
        .await
        .unwrap();
    let view = world
        .until(&thread, |v| {
            state(v, &again["turn"]) == Some(TurnState::Done)
        })
        .await;
    assert_eq!(last_reply(&view), "message: You skipped the question.");
}

/// Its Agent closed it, and said no why (#4001).
#[tokio::test]
async fn a_question_the_harness_stops_waiting_for_closes() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (_, view) = world.finish(None, "choose quickly").await;
    let agent = agent_of(&view);
    assert!(
        matches!(
            view.items[1].body,
            Body::Question {
                state: QuestionState::Closed,
                closed_by: Some(by),
                closed_why: None,
                ..
            } if by == agent
        ),
        "{:?}",
        view.items[1]
    );
    assert_eq!(last_reply(&view), "message: The question was cancelled.");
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

#[tokio::test]
async fn the_diff_s_turn_is_what_the_turn_s_tool_calls_changed() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (thread, _) = world.finish(None, "edit the notes").await;
    world.finish(Some(&thread), "just answer").await;
    let listed = world
        .call(
            world.person(),
            "agents.changes",
            json!({ "thread": thread }),
        )
        .await
        .unwrap();
    assert_eq!(listed["turns"].as_array().unwrap().len(), 1, "{listed}");
    assert_eq!(listed["turns"][0]["said"], "edit the notes");
    assert_eq!(listed["turns"][0]["n"], 1);
    assert_eq!(listed["files"], json!([]));

    let turn = listed["turns"][0]["turn"].clone();
    let one = world
        .call(
            world.person(),
            "agents.changes",
            json!({ "thread": thread, "turn": turn }),
        )
        .await
        .unwrap();
    assert_eq!(
        one["files"],
        json!([{ "path": "/work/notes.md", "old": "one\ntwo\nthree\n", "new": "one\n2\nthree\nfour\n" }])
    );
    let gone = world
        .call(
            world.person(),
            "agents.changes",
            json!({ "thread": banda_kernel::ProjectId::new() }),
        )
        .await;
    assert_eq!(gone.unwrap_err().code, Code::NotFound);
}

#[tokio::test]
async fn agents_subagent_answers_not_found_for_an_unknown_lane() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (thread, _) = world.finish(None, "edit the notes").await;
    let read = world
        .call(world.person(), "agents.task", json!({ "thread": thread }))
        .await
        .unwrap();
    assert!(
        read.get("subagents").is_none() && read.get("edits").is_none(),
        "a Task with none reads as before: {read}"
    );
    let unknown = world
        .call(
            world.person(),
            "agents.subagent",
            json!({ "subagent": SubagentId::new() }),
        )
        .await
        .unwrap_err();
    assert_eq!(unknown.code, Code::NotFound);
    assert_eq!(unknown.message, "There is no such sub-agent.");
}

/// A Thread's lanes, kept in its Project's database by hand as the engine
/// will keep them, as its methods read them: the view lists them and
/// their edits, the changes count those in the lane's launch turn, and
/// fork and rewind wait while one works (ADR 0103, decisions 8 and 21).
#[tokio::test]
async fn a_threads_lanes_are_read_with_it_and_fork_and_rewind_wait_for_them() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (thread, view) = world.finish(None, "remember apples").await;
    let turn = view.turns[0].id;
    let (lane, nested) = (SubagentId::new(), SubagentId::new());
    let (anchor, edit, inner) = (ItemId::new(), ItemId::new(), ItemId::new());

    let sql =
        rusqlite::Connection::open(project_data(root.path()).join("project.sqlite3")).unwrap();
    sql.busy_timeout(Duration::from_secs(5)).unwrap();
    // Each entry as the Agent's reply of that turn: its author, its time.
    let item = |id: ItemId, body: &Body, sub: Option<SubagentId>| {
        sql.execute(
            "INSERT INTO agents_items (id, thread, turn, author, at, body, sub)
             SELECT ?1, thread, turn, author, at, ?2, ?3 FROM agents_items
             WHERE turn = ?4 AND sub IS NULL ORDER BY rowid DESC LIMIT 1",
            rusqlite::params![id, serde_json::to_string(body).unwrap(), sub, turn],
        )
        .unwrap();
    };
    let kept = |id: SubagentId, parent: Option<SubagentId>, item: ItemId, state: &str| {
        sql.execute(
            "INSERT INTO agents_subagents (id, thread, turn, parent, item, title, state, started_at)
             VALUES (?1, ?2, ?3, ?4, ?5, 'Read the notes', ?6, 1)",
            rusqlite::params![id, thread.as_str().unwrap(), turn, parent, item, state],
        )
        .unwrap();
    };
    item(anchor, &Body::Subagent { subagent: lane }, None);
    kept(lane, None, anchor, "running");
    let changed = Body::Tool {
        about: None,
        title: "Edit notes.md".into(),
        tool: ToolKind::Edit,
        status: ToolStatus::Done,
        content: vec![ToolContent::Diff {
            path: "/work/notes.md".into(),
            old: Some("one\n".into()),
            new: "two\n".into(),
        }],
        output: None,
        more: false,
    };
    item(edit, &changed, Some(lane));
    item(inner, &Body::Subagent { subagent: nested }, Some(lane));
    kept(nested, Some(lane), inner, "done");

    let view = world.thread(&thread).await;
    let lanes: Vec<_> = view.subagents.iter().map(|one| one.id).collect();
    assert_eq!(lanes, [lane, nested], "every lane, nested ones too");
    assert_eq!(
        view.edits.iter().map(|one| one.id).collect::<Vec<_>>(),
        [edit]
    );
    assert!(
        (view.items.iter()).all(|one| one.id != edit && one.id != inner),
        "a lane's work stays out of the Task"
    );
    assert!(view.items.iter().any(|one| one.id == anchor));
    assert!(
        (view.turns.iter()).all(|one| !one.can.fork && !one.can.rewind),
        "{:?}",
        view.turns
    );

    let refused = (world.call(world.person(), "agents.fork", json!({ "turn": turn })))
        .await
        .unwrap_err();
    assert_eq!(refused.code, Code::Conflict);
    assert_eq!(
        refused.message,
        "The Task can be forked once its sub-agents end."
    );
    let refused = (world.call(world.person(), "agents.rewind", json!({ "turn": turn })))
        .await
        .unwrap_err();
    assert_eq!(refused.code, Code::Conflict);
    assert_eq!(
        refused.message,
        "The Task can go back once its sub-agents end."
    );
    let refused = (world.call(world.person(), "agents.may_rewind", json!({ "turn": turn })))
        .await
        .unwrap_err();
    assert_eq!(
        refused.code,
        Code::Conflict,
        "asked first, it says the same"
    );

    // The lane's edit counts in the turn it started in.
    let changes = |turn: Option<TurnId>| {
        world.call(
            world.person(),
            "agents.changes",
            json!({ "thread": thread, "turn": turn }),
        )
    };
    let listed = changes(None).await.unwrap();
    assert_eq!(listed["turns"][0]["turn"], json!(turn), "{listed}");
    assert_eq!(listed["turns"][0]["n"], 1);
    let one = changes(Some(turn)).await.unwrap();
    assert_eq!(
        one["files"],
        json!([{ "path": "/work/notes.md", "old": "one\n", "new": "two\n" }])
    );

    let read = (world.call(
        world.person(),
        "agents.subagent",
        json!({ "subagent": lane }),
    ))
    .await
    .unwrap();
    assert_eq!(read["thread"], thread);
    assert_eq!(read["subagent"]["id"], json!(lane));
    assert_eq!(read["subagent"]["state"], "running");
    let ids = |list: &Value| -> Vec<Value> {
        (list.as_array().unwrap().iter())
            .map(|one| one["id"].clone())
            .collect()
    };
    assert_eq!(ids(&read["items"]), [json!(edit), json!(inner)]);
    assert_eq!(ids(&read["subagents"]), [json!(nested)]);

    // Once it ends, the Thread forks, its lanes with it under IDs of
    // their own.
    sql.execute(
        "UPDATE agents_subagents SET state = 'done', ended_at = 2 WHERE id = ?1",
        rusqlite::params![lane],
    )
    .unwrap();
    let view = world.thread(&thread).await;
    assert!(view.turns.iter().all(|one| one.can.fork && one.can.rewind));
    let forked = (world.call(world.person(), "agents.fork", json!({ "turn": turn })))
        .await
        .unwrap();
    let fork = world.thread(&forked["thread"]).await;
    assert_eq!(fork.subagents.len(), 2);
    assert!(fork.subagents.iter().all(|one| !lanes.contains(&one.id)));
    assert_eq!(fork.edits.len(), 1);
    assert_ne!(fork.edits[0].id, edit);

    // Asked only whether it may go back, it says so; it is a read, which
    // changes nothing.
    (world.call(world.person(), "agents.may_rewind", json!({ "turn": turn })))
        .await
        .unwrap();
    // Back to before its message, its lanes go with its turn.
    (world.call(world.person(), "agents.rewind", json!({ "turn": turn })))
        .await
        .unwrap();
    let view = world.thread(&thread).await;
    assert!(view.turns.is_empty() && view.subagents.is_empty() && view.edits.is_empty());
}

#[tokio::test]
async fn the_list_says_how_many_lines_the_latest_turn_that_ended_changed() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    // The notes go from one, two, three to one, 2, three, four.
    let (thread, _) = world.finish(None, "edit the notes").await;
    let lines = |listed: banda_agents::model::ListedThread| {
        listed
            .changed_lines
            .map(|lines| (lines.added, lines.removed))
    };
    assert_eq!(lines(world.listed(&thread).await), Some((2, 1)));
    let ended = world.facts("turn.ended").await;
    assert_eq!(
        ended[0].payload["changed_lines"],
        json!({ "added": 2, "removed": 1 }),
        "the fact a window's list follows carries it"
    );

    // A turn that changed no file says none.
    world.finish(Some(&thread), "just answer").await;
    assert_eq!(lines(world.listed(&thread).await), None);
    let ended = world.facts("turn.ended").await;
    assert!(ended.last().unwrap().payload.get("changed_lines").is_none());
}

#[tokio::test]
async fn a_tool_call_shows_its_diff_and_what_its_command_printed() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (thread, view) = world.finish(None, "edit the notes").await;
    let Body::Tool { content, .. } = last_tool(&view) else {
        unreachable!()
    };
    assert_eq!(
        content,
        &[ToolContent::Diff {
            path: "/work/notes.md".into(),
            old: Some("one\ntwo\nthree\n".into()),
            new: "one\n2\nthree\nfour\n".into(),
        }]
    );

    let (_, view) = world.finish(Some(&thread), "run the tests").await;
    let Body::Tool {
        status,
        content,
        output,
        ..
    } = last_tool(&view)
    else {
        unreachable!()
    };
    assert_eq!(
        (*status, content.as_slice()),
        (ToolStatus::Done, &[ToolContent::Terminal][..])
    );
    let output = output.as_ref().expect("what it printed");
    assert_eq!(output.text, "test one ... ok\ntest two ... ok\n");
    let exited = Exit {
        code: Some(0),
        signal: None,
    };
    assert_eq!((output.exit.as_ref(), output.cut), (Some(&exited), false));

    // Claude Code sends it all at the end, and may not know how it ended.
    // Its title is the command, and what it does is its own words.
    let (_, view) = world.finish(Some(&thread), "run them at once").await;
    let Body::Tool {
        title,
        about,
        content,
        output,
        ..
    } = last_tool(&view)
    else {
        unreachable!()
    };
    assert_eq!(title, "cd /tmp/app && pnpm test");
    assert_eq!(about.as_deref(), Some("Run the tests"));
    assert_eq!(content, &[ToolContent::Terminal]);
    let output = output.as_ref().expect("what it printed");
    assert_eq!(output.text, "test one ... ok\ntest two ... ok\n");
    assert_eq!(output.exit, Some(Exit::default()));
    let reply = view.items.last().expect("the reply");
    assert!(
        matches!(&reply.body, Body::Message { text, .. } if text == "The tests passed."),
        "the reply after a tool call is a message of its own: {reply:?}"
    );

    let (_, view) = world.finish(Some(&thread), "run them loud").await;
    let Body::Tool { output, .. } = last_tool(&view) else {
        unreachable!()
    };
    let output = output.as_ref().expect("what it printed");
    assert_eq!(output.text.len(), 4 << 20, "the Task keeps the start");
    assert!(output.cut && output.text.starts_with("     0 "));
    assert_eq!(output.exit.as_ref().and_then(|e| e.code), Some(0));
}

#[tokio::test]
async fn an_agents_plan_is_one_item_that_follows_its_steps() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (thread, view) = world.finish(None, "work in steps").await;
    assert_eq!(
        texts(&view)[1..],
        ["plan: 3 steps", "message: All three steps are done."]
    );
    let Body::Plan { steps } = &view.items[1].body else {
        unreachable!()
    };
    assert!(
        steps.iter().all(|s| s.state == StepState::Done),
        "{steps:?}"
    );
    let usage = view.usage.expect("what it used");
    assert_eq!((usage.used, usage.size), (52_000, 200_000));
    let cost = usage.cost.expect("what it cost");
    assert_eq!(
        (cost.amount.as_f64(), cost.currency.as_str()),
        (Some(0.25), "USD")
    );

    let (_, view) = world.finish(Some(&thread), "work in steps again").await;
    let plans = texts(&view)
        .iter()
        .filter(|t| t.starts_with("plan"))
        .count();
    assert_eq!(plans, 2, "each turn's plan is its own");
}

#[tokio::test]
async fn a_cleared_plan_shows_no_steps_and_none_is_made_for_it() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (thread, view) = world.finish(None, "work in steps, then clear").await;
    assert_eq!(texts(&view)[1], "plan: 0 steps");
    let (_, view) = world.finish(Some(&thread), "clear the plan").await;
    assert_eq!(texts(&view)[4..], ["message: Nothing to plan."]);
}

#[tokio::test]
async fn a_new_message_id_starts_a_new_message() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (_, view) = world.finish(None, "say it twice").await;
    assert_eq!(
        texts(&view)[1..],
        ["message: First. Still first.", "message: Second."]
    );
}

#[tokio::test]
async fn what_the_agent_used_between_turns_reaches_the_thread_at_once() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (thread, _) = world.finish(None, "stop for later").await;
    let view = world
        .until(&thread, |v| {
            v.usage.as_ref().map(|u| u.used) == Some(150_000)
        })
        .await;
    assert_eq!(view.turns.len(), 1, "what it used opens no turn");
}

fn slash_commands(view: &ThreadView) -> Vec<&str> {
    view.offer
        .slash_commands
        .iter()
        .map(|c| c.name.as_str())
        .collect()
}

#[tokio::test]
async fn the_slash_commands_and_skills_a_harness_says_on_opening_reach_its_thread() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (_, view) = world.finish(None, "hello").await;
    assert_eq!(slash_commands(&view), ["review", "compact"]);
    let review = &view.offer.slash_commands[0];
    assert_eq!(review.description, "Review the changes so far");
    assert_eq!(review.hint.as_deref(), Some("what to look at"));
    assert_eq!(view.offer.slash_commands[1].hint, None);
    let [explain] = &view.offer.skills[..] else {
        panic!("one skill: {:?}", view.offer.skills)
    };
    assert_eq!(explain.name, "explain", "its skill, named without the `$`");
    assert_eq!(explain.description, "Explain the code it is pointed at");
}

/// Claude Code says its skills as slash commands: one is a skill where
/// its `SKILL.md` is, and named with `$` it runs as Claude Code runs one,
/// `/name` starting the last text block (issue #149).
#[tokio::test]
async fn a_slash_command_with_a_skill_file_is_a_skill_that_runs_named_anywhere() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let project = world.kernel.project(world.project).await.unwrap();
    let skill = project.folder().join(".claude/skills/review");
    std::fs::create_dir_all(&skill).unwrap();
    std::fs::write(skill.join("SKILL.md"), "---\nname: review\n---\n").unwrap();
    let (thread, view) = world.finish(None, "please $review the blocks").await;
    assert_eq!(
        slash_commands(&view),
        ["review", "compact"],
        "still under `/`"
    );
    let skills: Vec<&str> = view.offer.skills.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(skills, ["review", "explain"], "in the order it says them");
    assert_eq!(
        texts(&view)[1..],
        ["message: Blocks: [please /review the blocks] [/review the blocks]"]
    );
    // A skill of Codex's own is not a slash command: its text goes as it is.
    let (_, view) = world.finish(Some(&thread), "$explain the blocks").await;
    assert_eq!(
        texts(&view)[3..],
        ["message: Blocks: [$explain the blocks]"]
    );
}

#[tokio::test]
async fn a_slash_command_learned_mid_reply_leaves_the_reply_whole() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (_, view) = world.finish(None, "learn a new command").await;
    assert_eq!(texts(&view)[1..], ["message: Before and after."]);
    assert_eq!(slash_commands(&view), ["review", "compact", "init"]);
}

/// The start of a PNG file, as `agents.attach` checks it.
const PNG: &[u8] = b"\x89PNG\r\n\x1a\n a picture";

/// Where the Project keeps an image's bytes.
fn image_file(root: &Path, image: &Value) -> PathBuf {
    let id = image["id"].as_str().unwrap();
    project_data(root).join("images").join(id)
}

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
}

#[tokio::test]
async fn a_message_carries_its_images_to_the_harness() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let shot = world
        .attach(world.person(), "image/png", PNG, Some("shot.png"))
        .await
        .unwrap();
    assert_eq!(shot["size"], PNG.len());
    // Its bytes are a file in the Project, not a row in its database.
    assert_eq!(std::fs::read(image_file(root.path(), &shot)).unwrap(), PNG);
    let sent = world.send_images("what is this", &[&shot]).await;
    let view = world.ended(&sent).await;
    assert_eq!(
        texts(&view)[..2],
        [
            "message: what is this + 1 image(s)",
            "message: I see 1 image: image/png. "
        ]
    );
    let Body::Message { images, .. } = &view.items[0].body else {
        panic!("a message first");
    };
    assert_eq!(images[0].name.as_deref(), Some("shot.png"));

    // The window reads it back to show it.
    let read = world
        .call(
            world.person(),
            "agents.image",
            json!({ "image": shot["id"] }),
        )
        .await
        .unwrap();
    let bytes = BASE64.decode(read["data"].as_str().unwrap()).unwrap();
    assert_eq!(
        (read["mime"].as_str(), bytes.as_slice()),
        (Some("image/png"), PNG)
    );
}

#[tokio::test]
async fn a_file_is_kept_in_the_project_for_a_message_to_point_at() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let data = BASE64.encode("a long text");
    let params = json!({ "name": "pasted text.txt", "data": data });
    let kept = world
        .call(world.person(), "agents.keep", params)
        .await
        .unwrap();
    let path = kept["path"].as_str().unwrap();
    assert!(Path::new(path).starts_with(project_data(root.path()).join("files")));
    assert!(Path::new(path).ends_with("pasted-text.txt"));
    let file = PathBuf::from(path);
    assert_eq!(std::fs::read_to_string(file).unwrap(), "a long text");
    // A file with no name is refused.
    let params = json!({ "name": "", "data": data });
    let refused = world.call(world.person(), "agents.keep", params).await;
    assert_eq!(refused.unwrap_err().code, Code::Invalid);
}

#[tokio::test]
async fn a_message_of_an_image_alone_is_named_after_it() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let shot = world
        .attach(world.person(), "image/png", PNG, Some("shot.png"))
        .await
        .unwrap();
    let sent = world.send_images("", &[&shot]).await;
    let view = world.ended(&sent).await;
    assert_eq!(view.thread.title, "shot.png");
    assert_eq!(state(&view, &sent["turn"]), Some(TurnState::Done));
}

#[tokio::test]
async fn an_image_goes_only_as_what_it_is_and_with_one_message() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let refused = world
        .attach(world.person(), "image/jpeg", PNG, None)
        .await
        .unwrap_err();
    assert_eq!(refused.code, Code::Invalid);
    assert!(
        world
            .attach(world.person(), "image/svg+xml", b"<svg/>", None)
            .await
            .is_err()
    );

    let shot = world
        .attach(world.person(), "image/png", PNG, None)
        .await
        .unwrap();
    let twice =
        json!({ "harness": world.harness, "text": "one", "images": [shot["id"], shot["id"]] });
    let refused = world
        .call(world.person(), "agents.send", twice)
        .await
        .unwrap_err();
    assert_eq!(refused.message, "A message carries each image once.");
    world.send_images("one", &[&shot]).await;
    let again = json!({ "harness": world.harness, "text": "two", "images": [shot["id"]] });
    let refused = world
        .call(world.person(), "agents.send", again)
        .await
        .unwrap_err();
    assert_eq!(refused.code, Code::Invalid, "{refused:?}");

    // An image someone else added is not this Person's to send.
    let theirs = world
        .attach(world.agent(), "image/png", PNG, None)
        .await
        .unwrap();
    let send = json!({ "harness": world.harness, "text": "three", "images": [theirs["id"]] });
    assert!(
        world
            .call(world.person(), "agents.send", send)
            .await
            .is_err()
    );
}

#[tokio::test]
async fn a_harness_without_images_gets_the_text_alone_and_says_so() {
    let root = tempfile::tempdir().unwrap();
    let agents = Agents::new(harnesses_with(&[("FAKE_AGENT_NO_IMAGES", "1")]));
    let world = World::new_with(root.path(), agents).await;
    let shot = world
        .attach(world.person(), "image/png", PNG, None)
        .await
        .unwrap();
    let sent = world.send_images("look", &[&shot]).await;
    let view = world.ended(&sent).await;
    assert!(
        texts(&view)
            .contains(&"notice: Fake does not take images, so it got the text alone.".to_owned()),
        "{:?}",
        texts(&view)
    );
    assert_eq!(last_reply(&view), "message: You said: look");
    assert!(view.offer.no_images, "the window offers it no images");

    let alone = world
        .attach(world.person(), "image/png", PNG, None)
        .await
        .unwrap();
    let sent = world.send_images("", &[&alone]).await;
    let view = world.ended(&sent).await;
    assert_eq!(state(&view, &sent["turn"]), Some(TurnState::Failed));
}

#[tokio::test]
async fn an_image_whose_file_is_gone_is_left_out_and_said() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let shot = world
        .attach(world.person(), "image/png", PNG, Some("shot.png"))
        .await
        .unwrap();
    std::fs::remove_file(image_file(root.path(), &shot)).unwrap();
    let sent = world.send_images("look", &[&shot]).await;
    let view = world.ended(&sent).await;
    assert!(
        texts(&view)
            .contains(&"notice: shot.png is gone, so Fake got the message without it.".to_owned()),
        "{:?}",
        texts(&view)
    );
    assert_eq!(last_reply(&view), "message: You said: look");
}

impl World {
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

    async fn on_turn(&self, method: &str, turn: &Value) -> Result<Value, banda_kernel::Refusal> {
        self.call(self.person(), method, json!({ "turn": turn }))
            .await
    }
}

fn position(view: &ThreadView, text: &str) -> usize {
    texts(view)
        .iter()
        .position(|t| t == text)
        .unwrap_or_else(|| panic!("no {text:?} in {:?}", texts(view)))
}

#[tokio::test]
async fn a_message_sent_into_a_running_turn_joins_it() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let wait = world.waiting(None).await;
    let steered = world.steer(&wait["task"], "also this").await;
    assert_eq!(steered["turn"], wait["turn"], "no turn of its own");
    let view = world.ended(&wait).await;
    assert_eq!(state(&view, &wait["turn"]), Some(TurnState::Done));
    assert_eq!(view.turns.len(), 1);
    assert_eq!(
        texts(&view),
        [
            "message: wait here",
            "message: Waiting.",
            "message: also this",
            "message: Steered: also this.",
        ],
        "what the Agent says of it reads after it"
    );
    let item = view
        .items
        .iter()
        .find(|i| serde_json::to_value(i.id).unwrap() == steered["item"])
        .unwrap();
    assert_eq!(serde_json::to_value(item.turn).unwrap(), wait["turn"]);

    let alone = world.steer(&wait["task"], "and now").await;
    assert_ne!(
        alone["turn"], wait["turn"],
        "nothing runs: a turn of its own"
    );
    let view = world.ended(&alone).await;
    assert_eq!(last_reply(&view), "message: You said: and now");
}

#[tokio::test]
async fn a_harness_that_cannot_steer_stops_for_the_message() {
    let root = tempfile::tempdir().unwrap();
    let harnesses = harnesses_with(&[("FAKE_AGENT_NO_STEERING", "1")]);
    let world = World::new_with(root.path(), Agents::new(harnesses)).await;
    let wait = world.waiting(None).await;
    world.steer(&wait["task"], "instead this").await;
    let view = world
        .until(&wait["task"], |v| {
            v.turns.len() == 2 && v.turns[1].state == TurnState::Done
        })
        .await;
    assert_eq!(state(&view, &wait["turn"]), Some(TurnState::Stopped));
    let requeued = json!(view.turns[1].id);
    assert_eq!(opened(root.path(), &requeued).0, "requeue");
    // Its fact said so as it waited, for a window to say why (#3470); it
    // has begun since, so its view says it no more.
    let queued = world.events_of(&wait["task"], "turn.queued").await;
    assert_eq!(queued.last().unwrap()["requeued"], json!(true));
    assert!(view.turns.iter().all(|turn| !turn.requeued));
    let said = "notice: Fake cannot take a message while it works, \
                so Banda stopped it to send yours.";
    assert!(position(&view, said) < position(&view, "message: instead this"));
    assert_eq!(last_reply(&view), "message: You said: instead this");
    assert!(!view.held, "a stop Banda made holds nothing");
}

#[tokio::test]
async fn a_waiting_message_changes_goes_and_waits_after_a_stop() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let wait = world.waiting(None).await;
    let thread = wait["task"].clone();
    let second = world.send(Some(&thread), "second").await;
    let third = world.send(Some(&thread), "third").await;

    let edit = |turn: &Value, text: &str| {
        world.call(
            world.person(),
            "agents.edit",
            json!({ "turn": turn.clone(), "text": text }),
        )
    };
    edit(&second["turn"], "second, changed").await.unwrap();
    // One who is not its author is kept with it, once (#3407).
    let other = world.agent();
    for text in ["second, an Agent's", "second, changed"] {
        let changed = json!({ "turn": second["turn"].clone(), "text": text });
        world.call(other, "agents.edit", changed).await.unwrap();
    }
    world
        .on_turn("agents.withdraw", &third["turn"])
        .await
        .unwrap();
    let refused = edit(&wait["turn"], "no").await.unwrap_err();
    assert!(refused.message.contains("taken"), "{}", refused.message);
    let refused = edit(&second["turn"], "").await.unwrap_err();
    assert_eq!(
        refused.code,
        Code::Invalid,
        "a message needs text or an image"
    );
    let view = world.thread(&thread).await;
    assert_eq!(state(&view, &second["turn"]), Some(TurnState::Queued));
    assert_eq!(state(&view, &third["turn"]), Some(TurnState::Withdrawn));
    let editors = view.items.iter().find_map(|item| match &item.body {
        Body::Message {
            text, edited_by, ..
        } if text == "second, changed" => Some(edited_by.clone()),
        _ => None,
    });
    assert_eq!(editors, Some(vec![other]), "its author is no editor");

    world.on_turn("agents.stop", &wait["turn"]).await.unwrap();
    world
        .until(&thread, |v| {
            state(v, &wait["turn"]) == Some(TurnState::Stopped)
        })
        .await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    let view = world.thread(&thread).await;
    assert!(view.held, "a stop holds the queue");
    assert_eq!(state(&view, &second["turn"]), Some(TurnState::Queued));

    world
        .call(world.person(), "agents.resume", json!({ "thread": thread }))
        .await
        .unwrap();
    let view = world.ended(&second).await;
    assert!(!view.held);
    assert_eq!(last_reply(&view), "message: You said: second, changed");
    assert!(
        position(&view, "message: Waiting.") < position(&view, "message: second, changed"),
        "a message reads where its turn started: {:?}",
        texts(&view)
    );
}

#[tokio::test]
async fn a_waiting_message_sent_now_joins_the_running_turn() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let wait = world.waiting(None).await;
    let later = world.send(Some(&wait["task"]), "now this").await;
    world.on_turn("agents.steer", &later["turn"]).await.unwrap();
    let view = world.ended(&wait).await;
    assert_eq!(state(&view, &wait["turn"]), Some(TurnState::Done));
    assert_eq!(state(&view, &later["turn"]), Some(TurnState::Withdrawn));
    assert_eq!(last_reply(&view), "message: Steered: now this.");
    assert_eq!(
        position(&view, "message: now this") + 1,
        position(&view, "message: Steered: now this.")
    );
    let refused = world
        .on_turn("agents.steer", &later["turn"])
        .await
        .unwrap_err();
    assert!(refused.message.contains("taken"), "{}", refused.message);
}

#[tokio::test]
async fn a_waiting_message_sent_now_without_steering_gets_a_turn_of_its_own() {
    let root = tempfile::tempdir().unwrap();
    let harnesses = harnesses_with(&[("FAKE_AGENT_NO_STEERING", "1")]);
    let world = World::new_with(root.path(), Agents::new(harnesses)).await;
    let wait = world.waiting(None).await;
    let later = world.send(Some(&wait["task"]), "now this").await;
    world.on_turn("agents.steer", &later["turn"]).await.unwrap();
    let view = world
        .until(&wait["task"], |v| {
            v.turns.len() == 3 && v.turns[2].state == TurnState::Done
        })
        .await;
    assert_eq!(state(&view, &wait["turn"]), Some(TurnState::Stopped));
    assert_eq!(state(&view, &later["turn"]), Some(TurnState::Withdrawn));
    assert_eq!(last_reply(&view), "message: You said: now this");
}

#[tokio::test]
async fn a_message_sent_after_a_stop_waits_and_lets_the_queue_go_on() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let wait = world.waiting(None).await;
    let thread = wait["task"].clone();
    let second = world.send(Some(&thread), "second").await;
    world.on_turn("agents.stop", &wait["turn"]).await.unwrap();
    let third = world.steer(&thread, "third").await;
    assert_ne!(
        third["turn"], wait["turn"],
        "a stopped turn takes no message"
    );
    assert_eq!(third["paused"], Value::Null, "a Person's lets it go on");
    let view = world.ended(&third).await;
    assert_eq!(state(&view, &wait["turn"]), Some(TurnState::Stopped));
    assert_eq!(state(&view, &second["turn"]), Some(TurnState::Done));
    assert_eq!(last_reply(&view), "message: You said: third");
    assert!(!view.held);
}

#[tokio::test]
async fn a_waiting_message_sent_now_after_a_stop_lets_the_queue_go_on() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let wait = world.waiting(None).await;
    let thread = wait["task"].clone();
    let second = world.send(Some(&thread), "second").await;
    let third = world.send(Some(&thread), "third").await;
    world.on_turn("agents.stop", &wait["turn"]).await.unwrap();
    world.on_turn("agents.steer", &third["turn"]).await.unwrap();
    let view = world.ended(&third).await;
    assert_eq!(state(&view, &second["turn"]), Some(TurnState::Done));
    assert_eq!(state(&view, &third["turn"]), Some(TurnState::Done));
    assert!(!view.held);
}

#[tokio::test]
async fn a_harness_that_stops_holds_the_queue_and_its_turn_goes_again_first() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let wait = world.waiting(None).await;
    let thread = wait["task"].clone();
    let crash = world.send(Some(&thread), "crash").await;
    let after = world.send(Some(&thread), "after").await;
    let taken = world.send(Some(&thread), "taken back").await;
    world.steer(&thread, "go on").await;
    world.ended(&crash).await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    let view = world.thread(&thread).await;
    assert_eq!(state(&view, &crash["turn"]), Some(TurnState::Failed));
    assert_eq!(state(&view, &after["turn"]), Some(TurnState::Queued));
    assert!(view.held, "a Harness that stops holds the queue");

    // A message taken back is no turn of the Thread's: the failed one is
    // still its latest, and goes again before the queue.
    world
        .on_turn("agents.withdraw", &taken["turn"])
        .await
        .unwrap();
    let again = world.on_turn("agents.retry", &crash["turn"]).await.unwrap();
    let twice = world.on_turn("agents.retry", &crash["turn"]).await;
    assert_eq!(
        twice.unwrap(),
        Value::Null,
        "a message goes again once at a time"
    );
    let view = world.ended(&again).await;
    assert_eq!(state(&view, &again["turn"]), Some(TurnState::Failed));
    assert_eq!(state(&view, &after["turn"]), Some(TurnState::Queued));

    world
        .call(world.person(), "agents.resume", json!({ "thread": thread }))
        .await
        .unwrap();
    let view = world.ended(&after).await;
    assert_eq!(last_reply(&view), "message: You said: after");
}

/// A turn a restart cut goes on once, by a turn Banda opens with its
/// line in the Task, and the queue goes on behind it by itself: a cut no
/// longer holds it (ADR 0018, decision 4, amended 2026-12-10).
#[test]
fn a_restart_goes_on_once_with_the_turn_it_cut_and_the_queue_after_it() {
    let root = tempfile::tempdir().unwrap();
    across_a_restart(
        root.path(),
        || Agents::new(harnesses()),
        async |world| {
            let wait = world.waiting(None).await;
            let second = world.send(Some(&wait["task"]), "second").await;
            (wait, second)
        },
        async |world, (wait, second)| {
            let view = world.ended(&second).await;
            // The turn it cut went on, in itself, and ended before the
            // queue behind it started.
            assert_eq!(state(&view, &wait["turn"]), Some(TurnState::Done));
            assert_eq!(state(&view, &second["turn"]), Some(TurnState::Done));
            assert_eq!(view.turns.len(), 2, "no turn was opened for it");
            assert!(view.turns[0].ended <= view.turns[1].started);
            assert!(!view.held, "a restart holds no queue");
            let line = "notice: A restart cut this turn short: Banda went on with it.";
            assert!(texts(&view).iter().any(|t| t == line), "{:?}", texts(&view));
        },
    );
}

/// A turn a restart cut counts as at work while its Harness goes on with
/// it, as any turn does, so no update moves the engine onto a copy under
/// it. It holds what held in every try of #4441; the one move it saw while
/// such a turn ran is not reproduced.
#[test]
fn a_turn_a_restart_cut_counts_as_at_work_while_it_goes_on() {
    let root = tempfile::tempdir().unwrap();
    let go = root.path().join("go");
    let go_at = go.display().to_string();
    // Only the engine after the restart counts here.
    let (working, restarted) = (Working::new(), std::cell::Cell::new(false));
    across_a_restart(
        root.path(),
        || {
            let env = [("FAKE_AGENT_GOES_ON_AT", go_at.as_str())];
            let agents = Agents::new(harnesses_with(&env));
            match restarted.replace(true) {
                true => agents.counted_in(working.clone()),
                false => agents,
            }
        },
        async |world| world.waiting(None).await,
        async |world, wait| {
            let line = "notice: A restart cut this turn short: Banda went on with it.";
            (world.until(&wait["task"], |v| texts(v).iter().any(|t| t == line))).await;
            // It goes on until `go` is there, counted the whole time.
            let count = working.count();
            let counted = |n: usize| {
                let mut count = count.clone();
                async move {
                    let counted = count.wait_for(|count| *count == n);
                    let counted = tokio::time::timeout(Duration::from_secs(10), counted);
                    counted.await.expect("the count comes").map(|_| ()).unwrap()
                }
            };
            counted(1).await;
            tokio::time::sleep(Duration::from_millis(100)).await;
            assert_eq!(*count.borrow(), 1, "it is at work still");
            std::fs::write(&go, "").unwrap();
            let view = world.ended(&wait).await;
            assert_eq!(state(&view, &wait["turn"]), Some(TurnState::Done));
            counted(0).await;
        },
    );
}

/// The Agent's own turn after `sent`'s, once it shows `what`.
async fn went_on(world: &World, sent: &Value, what: &str) -> ThreadView {
    world
        .until(&sent["task"], |v| {
            v.turns.len() == 2 && texts(v).contains(&format!("message: {what}"))
        })
        .await
}

#[tokio::test]
async fn what_a_harness_does_by_itself_shows_in_a_turn_of_the_agents_own() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let sent = world.send(None, "background").await;
    went_on(&world, &sent, "The task finished.").await;
    let view = world
        .until(&sent["task"], |v| v.turns[1].state == TurnState::Done)
        .await;
    assert_eq!(
        texts(&view),
        [
            "message: background",
            "message: Started a task.",
            "notice: Fake went on by itself.",
            "message: The task finished.",
        ]
    );
    let own = view.turns[1].id.to_string();
    assert_eq!(opened(root.path(), &json!(own)).0, "by_itself");
    assert_eq!(view.usage.map(|u| u.used), Some(60_000));
    let refused = world
        .on_turn("agents.retry", &json!(own))
        .await
        .unwrap_err();
    assert_eq!(refused.code, Code::Invalid);
}

/// While a command the Agent started still runs in the background, the
/// turn it went on with by itself does not end, by what it cost or by its
/// silence: the Thread stays at work and calls no one, and no silence of
/// it reads as an Agent stuck. It ends once the command did (Roma,
/// 2026-12-03).
#[tokio::test]
async fn the_agents_own_turn_waits_while_a_command_of_its_runs_in_the_background() {
    let root = tempfile::tempdir().unwrap();
    let agents = Agents::new(harnesses()).quiet_after(Duration::from_millis(600));
    let world = World::new_with(root.path(), agents).await;
    let mut heard = world.doing().await;
    // What it says of the command comes 300 ms after the command ended,
    // less than a quiet: still in its turn (#3263).
    let sent = world.send(None, "background pending pause").await;
    let view = went_on(&world, &sent, "Still running. ").await;
    let own = json!(view.turns[1].id);
    // It said what that cost, and its quiet passed: it stepped never, as
    // far as a window hears, so its silence is not an Agent stuck.
    world
        .until(&sent["task"], |v| {
            v.usage.as_ref().map(|u| u.used) == Some(50_000)
        })
        .await;
    doing_of(&mut heard, &sent["task"], |one| {
        one.get("stepped").is_none()
    })
    .await;
    // Its quiets tick at 600 and 1200 ms: the command ends just before the
    // second, which falls in the gap before what it says of it.
    tokio::time::sleep(Duration::from_millis(1150)).await;
    let view = world.thread(&sent["task"]).await;
    assert_eq!(state(&view, &own), Some(TurnState::Running));

    std::fs::write(world.folder().await.join("ended"), "").unwrap();
    let view = world
        .until(&sent["task"], |v| state(v, &own) == Some(TurnState::Done))
        .await;
    assert_eq!(view.turns.len(), 2, "one turn of its own, not two");
    assert_eq!(
        texts(&view),
        [
            "message: background pending pause",
            "message: Started a task.",
            "notice: Fake went on by itself.",
            "message: Still running. The task finished.",
        ]
    );
}

/// A turn of the Agent's own that waits on a command ends as its Person
/// stops it, and by itself once the command said nothing for
/// `between::PATIENCE` quiets, as a server left running.
#[tokio::test]
async fn the_agents_own_turn_that_waits_ends_at_a_stop_and_after_a_long_silence() {
    let waiting = async |quiet: u64| {
        let root = tempfile::tempdir().unwrap();
        let agents = Agents::new(harnesses()).quiet_after(Duration::from_millis(quiet));
        let world = World::new_with(root.path(), agents).await;
        let sent = world.send(None, "background pending").await;
        let view = went_on(&world, &sent, "Still running. ").await;
        (root, world, sent.clone(), json!(view.turns[1].id))
    };
    let (_root, world, sent, own) = waiting(300).await;
    world.on_turn("agents.stop", &own).await.unwrap();
    world
        .until(&sent["task"], |v| {
            state(v, &own) == Some(TurnState::Stopped)
        })
        .await;

    let (_root, world, sent, own) = waiting(50).await;
    let view = world
        .until(&sent["task"], |v| state(v, &own) == Some(TurnState::Done))
        .await;
    assert_eq!(last_reply(&view), "message: Still running. ");
}

#[tokio::test]
async fn what_the_agent_does_at_once_after_a_turn_waits_for_that_turn_to_end() {
    for _ in 0..5 {
        let root = tempfile::tempdir().unwrap();
        let world = World::new(root.path()).await;
        let sent = world.send(None, "background at once").await;
        let view = world
            .until(&sent["task"], |v| {
                texts(v).iter().any(|t| t.contains("The task finished."))
                    && v.turns.iter().all(|t| t.state == TurnState::Done)
            })
            .await;
        // What it says right after its answer is never that turn's: it
        // goes on in a turn of its own, once that one ended.
        assert_eq!(view.turns.len(), 2, "{:?}", view.turns);
    }
}

/// What a Harness says after it answered a prompt comes after the turn has
/// ended, as Claude Code's workflows say what they do, with no time between
/// on the wire: it goes between turns, and a Question it asks there is
/// the Agent's own, not cancelled (#1182).
#[tokio::test]
async fn what_a_harness_says_at_once_after_it_answers_a_prompt_goes_between_turns() {
    for _ in 0..20 {
        let root = tempfile::tempdir().unwrap();
        let world = World::new(root.path()).await;
        let sent = world.send(None, "background at once asks").await;
        let thread = &sent["task"];
        let view = world.until(thread, |v| open(v).is_some()).await;
        let (question, _) = open(&view).unwrap();
        let answer = json!({ "item": question, "choice": "allow" });
        world
            .call(world.person(), "agents.answer", answer)
            .await
            .unwrap();
        let view = world
            .until(thread, |v| {
                v.turns.len() >= 2 && v.turns.iter().all(|t| t.state == TurnState::Done)
            })
            .await;
        assert_eq!(view.turns.len(), 2, "{:?}", view.turns);
        assert_eq!(
            texts(&view),
            [
                "message: background at once asks",
                "message: Started a task.",
                "notice: Fake went on by itself.",
                "message: The task finished.",
                "tool: Run a check (Done)",
                "question: Run a check (Answered)",
                "message: The check passed.",
            ]
        );
        let (first, own) = (&view.turns[0], &view.turns[1]);
        let check = view.items.iter().filter(|item| match &item.body {
            Body::Tool { title, .. } | Body::Question { title, .. } => title == "Run a check",
            _ => false,
        });
        let turns: Vec<_> = check.map(|item| item.turn).collect();
        assert_eq!(turns, [Some(own.id); 2], "the call and its Question");
        let items = &view.items;
        let begins = items.iter().position(|item| item.id == own.message);
        let last = items.iter().rposition(|item| item.turn == Some(first.id));
        assert!(
            last.unwrap() < begins.unwrap(),
            "the first turn holds nothing after its end: {:?}",
            texts(&view)
        );
    }
}

#[tokio::test]
async fn a_message_sent_while_the_agent_goes_on_by_itself_goes_at_once() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let sent = world.send(None, "background long").await;
    let view = went_on(&world, &sent, "The task finished.").await;
    let own = json!(view.turns[1].id);
    assert_eq!(state(&view, &own), Some(TurnState::Running));
    let next = world.steer(&sent["task"], "and this").await;
    assert_ne!(next["turn"], own, "it gets a turn of its own");
    let view = world.ended(&next).await;
    assert_eq!(state(&view, &own), Some(TurnState::Done));
    assert_eq!(last_reply(&view), "message: You said: and this");
}

#[tokio::test]
async fn a_person_stops_what_the_agent_does_by_itself() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let sent = world.send(None, "background long").await;
    let view = went_on(&world, &sent, "The task finished.").await;
    let own = json!(view.turns[1].id);
    world.on_turn("agents.stop", &own).await.unwrap();
    world
        .until(&sent["task"], |v| {
            state(v, &own) == Some(TurnState::Stopped)
        })
        .await;
}

#[tokio::test]
async fn what_the_agent_does_by_itself_stays_stopped_when_a_message_follows_the_stop() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let sent = world.send(None, "background long").await;
    let view = went_on(&world, &sent, "The task finished.").await;
    let own = json!(view.turns[1].id);
    world.on_turn("agents.stop", &own).await.unwrap();
    let next = world.send(Some(&sent["task"]), "and this").await;
    let view = world.ended(&next).await;
    assert_eq!(state(&view, &own), Some(TurnState::Stopped));
    assert_eq!(last_reply(&view), "message: You said: and this");
}

#[test]
fn a_restart_goes_on_once_with_what_the_agent_did_by_itself() {
    let root = tempfile::tempdir().unwrap();
    across_a_restart(
        root.path(),
        || Agents::new(harnesses()),
        async |world| {
            let sent = world.send(None, "background long").await;
            let view = went_on(world, &sent, "The task finished.").await;
            (sent, json!(view.turns[1].id))
        },
        async |world, (sent, own)| {
            let view = world
                .until(&sent["task"], |v| state(v, &own) == Some(TurnState::Done))
                .await;
            let line = "notice: A restart cut this turn short: Banda went on with it.";
            assert!(texts(&view).iter().any(|t| t == line), "{:?}", texts(&view));
            assert!(!view.held, "nothing a Person sent waits");
        },
    );
}

#[tokio::test]
async fn a_message_waits_while_the_agent_asks_in_a_turn_of_its_own() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let sent = world.send(None, "background asks").await;
    let asking = "question: Run a check (Open)".to_owned();
    let view = world
        .until(&sent["task"], |v| texts(v).contains(&asking))
        .await;
    let own = json!(view.turns[1].id);
    let question = view.items.last().unwrap().id;
    let next = world.steer(&sent["task"], "and this").await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    let view = world.thread(&sent["task"]).await;
    assert_eq!(
        state(&view, &next["turn"]),
        Some(TurnState::Queued),
        "it waits for the answer"
    );
    world
        .call(
            world.person(),
            "agents.answer",
            json!({ "item": question, "choice": "allow" }),
        )
        .await
        .unwrap();
    let view = world.ended(&next).await;
    assert_eq!(state(&view, &own), Some(TurnState::Done));
    assert_eq!(
        last_reply_in(&view, &next["turn"]),
        "message: You said: and this"
    );
    // The answer lets the message take the Agent's own turn over at once:
    // what it does with the answer comes as it comes, in a turn of its
    // own once that one ended (#2881).
    let passed = "message: The check passed.".to_owned();
    world
        .until(&sent["task"], |v| texts(v).contains(&passed))
        .await;
}

#[tokio::test]
async fn what_the_agent_does_by_itself_ends_when_it_goes_quiet_and_asks_nothing() {
    let root = tempfile::tempdir().unwrap();
    let agents = Agents::new(harnesses()).quiet_after(Duration::from_millis(300));
    let world = World::new_with(root.path(), agents).await;
    let sent = world.send(None, "background asks quiet").await;
    let asking = "question: Run a check (Open)".to_owned();
    let view = world
        .until(&sent["task"], |v| texts(v).contains(&asking))
        .await;
    let own = json!(view.turns[1].id);
    let question = view.items.last().unwrap().id;
    tokio::time::sleep(Duration::from_millis(900)).await;
    let view = world.thread(&sent["task"]).await;
    assert_eq!(
        state(&view, &own),
        Some(TurnState::Running),
        "a Question keeps it"
    );
    world
        .call(
            world.person(),
            "agents.answer",
            json!({ "item": question, "choice": "allow" }),
        )
        .await
        .unwrap();
    let view = world
        .until(&sent["task"], |v| state(v, &own) == Some(TurnState::Done))
        .await;
    assert_eq!(last_reply(&view), "message: The check passed.");
}

#[tokio::test]
async fn a_harness_that_stops_while_the_agent_goes_on_by_itself_fails_that_turn_and_holds_the_queue()
 {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let sent = world.send(None, "background dies").await;
    let view = world
        .until(&sent["task"], |v| {
            v.turns.len() == 2 && v.turns[1].state == TurnState::Failed
        })
        .await;
    assert_eq!(view.turns[1].failure, Some(Failure::HarnessStopped));
    // A message that waits does not start on a Harness that just died
    // without the Person seeing it (ADR 0018, decision 4).
    assert!(view.held);
}

#[tokio::test]
async fn a_command_that_ends_after_its_turn_opens_no_turn() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let sent = world.send(None, "background detached").await;
    let view = world
        .until(&sent["task"], |v| {
            v.usage.as_ref().map(|u| u.used) == Some(70_000)
        })
        .await;
    assert_eq!(view.turns.len(), 1);
    assert_eq!(
        texts(&view),
        [
            "message: background detached",
            "tool: Run the server (Done)"
        ]
    );
}

/// Starts the real Claude Code and Codex adapters on the Person's own CLIs
/// and asks what they run and who is signed in; no model is called. Run it
/// by hand: `cargo test -p banda-agents --test agents real -- --ignored
/// --nocapture`. Once `pnpm --filter @banda/harnesses-adapters build` has
/// built them, these real runs go through the adapters Banda carries, on
/// the `node` on PATH or `BANDA_NODE`, as `banda serve` finds them in a
/// checkout; without, `npx` fetches them.
#[tokio::test]
#[ignore = "starts the real adapters"]
async fn the_real_harnesses_say_what_they_run_and_who_is_signed_in() {
    let program = std::env::current_exe().unwrap();
    let here = banda_harnesses::carried::Here {
        program: &program,
        app: "banda-local",
        checkout: true,
    };
    let carried = banda_harnesses::carried::Carried::find(&here);
    println!("carried: {carried:?}");
    let known = Harnesses::known();
    known.carry(carried);
    let real = ["claude", "codex"].map(|id| known.find(id).unwrap().clone());
    let fake = Harness {
        id: "fake".into(),
        name: "Fake".into(),
        short: None,
        command: fake_agent().display().to_string(),
        enabled: true,
        retired: None,
        login: None,
        named_at: None,
        args: Vec::new(),
        env: Default::default(),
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
    };
    let harnesses = Harnesses::new([vec![fake], real.to_vec()].concat());
    let root = tempfile::tempdir().unwrap();
    let world = World::new_with(root.path(), Agents::new(harnesses)).await;
    for harness in ["claude", "codex"] {
        let account = world.account_of(harness).await;
        println!("{harness}: {account:#?}");
        let account = account.unwrap();
        assert!(account["cli"]["version"].is_string(), "{account}");
        assert!(account["adapter"]["version"].is_string(), "{account}");
    }
}

/// What a Person asks a real Harness in the recordings: an edit that a
/// supervised Thread asks about first, and a reply.
const EDIT: &str =
    "Add the line `pears` to the end of notes.txt, then say in one sentence what the file holds.";

/// Records the real Claude Code and Codex doing [`EDIT`] in a supervised
/// Thread, allowed once, into `tests/recordings/<harness>-edit.jsonl`,
/// with who is signed in and the Person's home folder written out. It
/// calls the models, which costs money: run it by hand when an adapter
/// changes, `cargo test -p banda-agents --test agents record --
/// --ignored --nocapture`, and read the files before committing them.
#[tokio::test]
#[ignore = "calls the real models, which costs money"]
async fn record_the_real_harnesses_editing_a_file() {
    for harness in ["claude", "codex"] {
        let (raw, root) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let world = World::recording(root.path(), harness, raw.path()).await;
        let view = world.edit(Duration::from_secs(300)).await;
        println!("{harness}: {:#?}", texts(&view));
        std::fs::write(recording(harness), world.scrubbed(raw.path()).await).unwrap();
    }
}

/// The files the sub-agents read in the recordings, and the line each
/// holds.
const FILES: [(&str, &str); 3] = [("a.txt", "alpha"), ("b.txt", "bravo"), ("c.txt", "charlie")];

/// A Thread of a recording: its mode, what a Person sends in it, a turn
/// each, whether the Agent goes on by itself after the last, whether the
/// first Question of a sub-agent is allowed always and not once, and what
/// the Person does once the last is sent.
struct Asked {
    mode: &'static str,
    sends: &'static [&'static str],
    goes_on: bool,
    always: bool,
    steps: &'static [Step],
}

/// What a Person does in a Thread of a recording, once the last is sent.
#[derive(Clone, Copy)]
enum Step {
    /// Once this many of the Thread's sub-agents work and have had a
    /// moment to start what they run, stops its latest turn, then listens
    /// long enough to hear what a sub-agent still does after that.
    StopThreadWhileLanesWork(usize),
    /// Stops the latest turn if it still runs after that many seconds, as
    /// a Codex can keep waiting.
    StopThreadAfter(u64),
    /// Once a sub-agent of the Thread works and has had a moment to start
    /// what it runs, sends this into the running turn, as Ask Claude about
    /// it does ([`about`]).
    SteerWhileLanesWork(&'static str),
}

/// A recording of sub-agents: its file in `tests/recordings`, its
/// Harness, and its Threads, one after the other. Each Thread runs on the
/// Harness's least model and effort ([`least`]).
struct SubAgents {
    file: &'static str,
    harness: &'static str,
    threads: &'static [Asked],
}

/// What the real Harnesses are asked to do with sub-agents, as Banda
/// declares them (ADR 0103, Plan step 1, item 10).
const DECLARED: [&SubAgents; 4] = [&CLAUDE_LANES, &CODEX_LANES, &CLAUDE_MESSAGE, &CLAUDE_CREW];

/// Claude Code's Crews (ADR 0103, step 4): a Workflow of three phases,
/// supervised, which asks before it starts, logs after each phase, calls
/// eighteen agents at once in its second so some may wait, and whose last
/// agent's command asks between turns; Claude goes on by itself once it
/// ends. Then one with Full access whose script throws after its first
/// phase; Claude goes on by itself after that one too.
const CLAUDE_CREW: SubAgents = SubAgents {
    file: "claude-crew",
    harness: "claude",
    threads: &[
        Asked {
            mode: "supervised",
            sends: &[
                "Call the Workflow tool with this script, then answer `launched` and \
                      nothing else:\n\n```js\nexport const meta = { name: 'scan-fix-verify', \
                      description: 'Read, print and write small files', phases: [\n  { title: \
                      'Scan', detail: 'read a.txt and b.txt' },\n  { title: 'Fix', detail: \
                      'eighteen agents print the files' },\n  { title: 'Verify', detail: \
                      'write d.txt' },\n] }\nphase('Scan')\nconst scanned = await parallel([\n  \
                      () => agent('Read a.txt and answer with its first line only.', { label: \
                      'read a', model: 'haiku', effort: 'low' }),\n  () => agent('Read b.txt \
                      and answer with its first line only.', { label: 'read b', model: 'haiku', \
                      effort: 'low' }),\n])\nlog('scanned ' + scanned.length + ' files')\n\
                      phase('Fix')\nconst names = ['a.txt', 'b.txt', 'c.txt']\nconst printed = \
                      await parallel(Array.from({ length: 18 }, (_, i) => () => agent('Run `cat ' \
                      + names[i % 3] + '` with Bash and answer with its output only.', { label: \
                      'cat ' + (i + 1), model: 'haiku', effort: 'low' })))\nlog('printed ' + \
                      printed.filter(Boolean).length + ' files')\nphase('Verify')\nconst wrote = \
                      await agent('Run `echo delta > d.txt` with Bash, then answer `done` \
                      only.', { label: 'write d', model: 'haiku', effort: 'low' })\n\
                      log('verified')\nreturn [scanned.join(', '), wrote].join('; ')\n```",
            ],
            goes_on: true,
            always: false,
            steps: &[],
        },
        Asked {
            mode: "full_access",
            sends: &[
                "Call the Workflow tool with this script, then answer `launched` and \
                      nothing else:\n\n```js\nexport const meta = { name: 'scan-then-throw', \
                      description: 'Read a file, then fail', phases: [\n  { title: 'Scan', \
                      detail: 'read c.txt' },\n  { title: 'Never', detail: 'not reached' },\n] \
                      }\nphase('Scan')\nconst line = await agent('Read c.txt and answer with \
                      its first line only.', { label: 'read c', model: 'haiku', effort: 'low' \
                      })\nlog('scanned')\nthrow new Error('stopped after Scan on purpose')\n```",
            ],
            goes_on: true,
            always: false,
            steps: &[],
        },
    ],
};

/// Claude Code's sub-agents in lanes: three at once in the foreground; one
/// in the background; one that starts its own; one whose command asks and
/// is allowed always, then the same command by another sub-agent and by
/// Claude itself; and two in the foreground with one in the background,
/// stopped by the Thread's Stop as they work.
const CLAUDE_LANES: SubAgents = SubAgents {
    file: "claude-lanes",
    harness: "claude",
    threads: &[
        Asked {
            mode: "full_access",
            sends: &["Call the Agent tool three times in one message, each with \
                     run_in_background false and model haiku: one reads a.txt, one b.txt, one \
                     c.txt, and each answers with that file's first line only. Then answer \
                     with the three lines, comma-separated, and nothing else."],
            goes_on: false,
            always: false,
            steps: &[],
        },
        Asked {
            mode: "full_access",
            sends: &[
                "Call the Agent tool once with run_in_background true and model haiku: it \
                     reads a.txt and answers with its first line only. Answer `started` at \
                     once; when it is done, answer with what it said, and nothing else.",
            ],
            goes_on: false,
            always: false,
            steps: &[],
        },
        Asked {
            mode: "full_access",
            sends: &[
                "Call the Agent tool once with run_in_background false and model haiku, \
                     and have that sub-agent call the Agent tool itself, once, with \
                     run_in_background false and model haiku, for a sub-agent that reads \
                     b.txt and answers with its first line only. Then answer with what came \
                     back, and nothing else.",
            ],
            goes_on: false,
            always: false,
            steps: &[],
        },
        Asked {
            mode: "supervised",
            sends: &[
                "Call the Agent tool once with run_in_background false and model \
                     haiku: it runs `echo delta > d.txt` with Bash and answers `done`. Then \
                     answer with what it said, and nothing else.",
                "Call the Agent tool once with run_in_background false and model \
                     haiku: it runs the same command, `echo delta > d.txt`, with Bash and \
                     answers `done`. Then run that command yourself with Bash, and answer \
                     with what the sub-agent said, and nothing else.",
            ],
            goes_on: false,
            always: true,
            steps: &[],
        },
        Asked {
            mode: "full_access",
            sends: &[
                "Call the Agent tool three times in one message, each with model haiku: \
                     two with run_in_background false and one with run_in_background true. \
                     Each runs `python3 -c \"import time; time.sleep(60)\"` with Bash and \
                     answers `slept`. Then answer with what they said, and nothing else.",
            ],
            goes_on: false,
            always: false,
            steps: &[Step::StopThreadWhileLanesWork(3)],
        },
    ],
};

/// Claude Code goes on with its sub-agents by SendMessage, as Ask Claude
/// about it has it do (ADR 0103, decision 25): one in the background, told
/// more by a message steered into the turn as it works; and one in the
/// foreground, told more in a turn of its own once it is done.
const CLAUDE_MESSAGE: SubAgents = SubAgents {
    file: "claude-message",
    harness: "claude",
    threads: &[
        Asked {
            mode: "full_access",
            sends: &[
                "Call the Agent tool once with run_in_background true and model haiku: it \
                     runs `python3 -c \"import time; time.sleep(30)\"` with Bash, then reads \
                     a.txt and answers with its first line only. Answer `started` at once; \
                     when it is done, answer with what it said, and nothing else.",
            ],
            goes_on: false,
            always: false,
            steps: &[Step::SteerWhileLanesWork(
                "{about} Use SendMessage to tell it to read b.txt too and answer with both \
                     first lines, comma-separated. When it is done, answer with what it said, \
                     and nothing else.",
            )],
        },
        Asked {
            mode: "full_access",
            sends: &[
                "Call the Agent tool once with run_in_background false and model haiku: it \
                     reads a.txt and answers with its first line only. Then answer with what \
                     it said, and nothing else.",
                "{about} Use SendMessage to have it read c.txt too and answer with that \
                     file's first line only. When it is done, answer with what it said, and \
                     nothing else.",
            ],
            goes_on: false,
            always: false,
            steps: &[],
        },
    ],
};

/// Codex's sub-agents in lanes: two named ones, one of which asks,
/// supervised; and a slow one the Thread's Stop stops as it works.
const CODEX_LANES: SubAgents = SubAgents {
    file: "codex-lanes",
    harness: "codex",
    threads: &[
        Asked {
            mode: "supervised",
            sends: &[
                "I explicitly ask you to delegate: call spawn_agent twice now, in parallel, \
                     with the task names read_e and write_f. Do not read the file or run \
                     the command yourself: only they may. read_e: read a.txt and answer with \
                     its one line only. write_f: run the shell command `touch d.txt`; the \
                     sandbox is read-only, so run it with escalated permissions \
                     (sandbox_permissions require_escalated), which asks me for approval; \
                     then answer done. Then wait for both with wait_agent and answer me with \
                     their two answers on one line, nothing else.",
            ],
            goes_on: false,
            always: false,
            steps: &[Step::StopThreadAfter(120)],
        },
        Asked {
            mode: "full_access",
            sends: &[
                "I explicitly ask you to delegate: call spawn_agent now, with the task name \
                     slow_g. The slow command below must run inside that spawned child: do \
                     not run it yourself, in any tool of yours; only the child may. slow_g: \
                     run `python3 -c \"import time; time.sleep(60)\"` with your shell tool \
                     and answer `slept`. Then wait for it with wait_agent and answer me with \
                     what it said, nothing else.",
            ],
            goes_on: false,
            always: false,
            steps: &[Step::StopThreadWhileLanesWork(1)],
        },
    ],
};

/// Claude Code's Agent tool three at once in the foreground, one in the
/// background and one that starts its own, with Full access; then one
/// whose command asks first, supervised. This and the two below were
/// recorded before Banda declared sub-agents and stay for their replays:
/// they pin an adapter that ignores the declaration, as a replay does not
/// compare `initialize`.
const CLAUDE_SUB_AGENTS: SubAgents = SubAgents {
    file: "claude-subagents",
    harness: "claude",
    threads: &[
        Asked {
            mode: "full_access",
            sends: &[
                "Call the Agent tool three times in one message, each with \
                     run_in_background false and model haiku: one reads a.txt, one b.txt, one \
                     c.txt, and each answers with that file's first line only. Then answer \
                     with the three lines, comma-separated, and nothing else.",
                "Call the Agent tool once with run_in_background true and model haiku: it \
                     reads a.txt and answers with its first line only. Answer `started` at \
                     once; when it is done, answer with what it said, and nothing else.",
                "Call the Agent tool once with run_in_background false and model haiku, \
                     and have that sub-agent call the Agent tool itself, once, with \
                     run_in_background false and model haiku, for a sub-agent that reads \
                     b.txt and answers with its first line only. Then answer with what came \
                     back, and nothing else.",
            ],
            goes_on: false,
            always: false,
            steps: &[],
        },
        Asked {
            mode: "supervised",
            sends: &[
                "Call the Agent tool once with run_in_background false and model \
                          haiku: it runs `echo delta > d.txt` with Bash and answers `done`. \
                          Then answer with what it said, and nothing else.",
            ],
            goes_on: false,
            always: false,
            steps: &[],
        },
    ],
};

/// A small Workflow, supervised: it asks before it starts, and its second
/// agent's command asks too.
const CLAUDE_WORKFLOW: SubAgents = SubAgents {
    file: "claude-workflow",
    harness: "claude",
    threads: &[Asked {
        mode: "supervised",
        sends: &[
            "Call the Workflow tool with this script, then answer `launched` and \
                      nothing else:\n\n```js\nexport const meta = { name: 'two-agents', \
                      description: 'Read a file, write a file', phases: [{ title: 'Work' }] }\n\
                      phase('Work')\nconst lines = await parallel([\n  () => agent('Read \
                      a.txt and answer with its first line only.', { label: 'a', model: \
                      'haiku' }),\n  () => agent('Run `echo delta > d.txt` with Bash, then \
                      answer `done` only.', { label: 'd', model: 'haiku' }),\n])\nreturn \
                      lines.join(', ')\n```",
        ],
        goes_on: true,
        always: false,
        steps: &[],
    }],
};

/// Codex spawns two and waits for both, with Full access.
const CODEX_SUB_AGENTS: SubAgents = SubAgents {
    file: "codex-subagents",
    harness: "codex",
    threads: &[Asked {
        mode: "full_access",
        sends: &[
            "Spawn two sub-agents: one reads a.txt, one reads b.txt, and each \
                      answers with that file's first line only. Wait for both, then answer \
                      with the two lines, comma-separated, and nothing else.",
        ],
        goes_on: false,
        always: false,
        steps: &[],
    }],
};

/// The least model and effort `harness` offers, so a recording costs
/// little.
fn least(harness: &str) -> Value {
    match harness {
        "claude" => json!({ "model": "haiku", "effort": "low" }),
        _ => json!({ "model": "gpt-6-luna", "reasoning_effort": "low" }),
    }
}

/// Records the real Claude Code and Codex at work with sub-agents, as
/// [`DECLARED`] asks, each into its `tests/recordings/<file>.jsonl`,
/// with who is signed in and the Person's home folder written out;
/// `BANDA_RECORD=<file>` records only that one. It calls the models,
/// which costs money: run it by hand when an adapter changes,
/// `cargo test -p banda-agents --test agents
/// record_the_real_harnesses_with_sub_agents -- --ignored --nocapture`,
/// and read the files before committing them. The recordings from before
/// the declaration stay as they are: this cannot record them again. With
/// `BANDA_RECORD_RAW` naming a folder, what the Harness said unscrubbed is
/// kept there, so a recording whose scrub refuses it is not lost: never
/// commit that folder. With `BANDA_RECORD_FROM` naming such a folder,
/// nothing is asked of the models: what it keeps is scrubbed again.
#[tokio::test]
#[ignore = "calls the real models, which costs money"]
async fn record_the_real_harnesses_with_sub_agents() {
    let only = std::env::var("BANDA_RECORD").ok();
    let from = std::env::var_os("BANDA_RECORD_FROM").map(PathBuf::from);
    let kept = from
        .clone()
        .or_else(|| std::env::var_os("BANDA_RECORD_RAW").map(PathBuf::from));
    for recorded in DECLARED
        .iter()
        .filter(|r| only.as_deref().is_none_or(|o| o == r.file))
    {
        let (raw, root) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let raw = match &kept {
            Some(kept) => kept.join(recorded.file),
            None => raw.path().to_owned(),
        };
        std::fs::create_dir_all(&raw).unwrap();
        let raw = raw.as_path();
        let world = World::recording(root.path(), recorded.harness, raw).await;
        let views = match from {
            Some(_) => Vec::new(),
            None => world.sub_agents(recorded, Duration::from_secs(600)).await,
        };
        for view in views {
            println!("{}: {:#?}", recorded.file, texts(&view));
            println!("{}: {:#?}", recorded.file, view.subagents);
            println!("{}: {:#?}", recorded.file, view.crews);
        }
        std::fs::write(recorded_file(recorded.file), world.scrubbed(raw).await).unwrap();
    }
}

impl World {
    /// A Project whose new Threads start on the real `harness`, which
    /// writes down what it says in `raw`.
    async fn recording(root: &Path, harness: &str, raw: &Path) -> World {
        let mut entry = Harnesses::known().find(harness).unwrap().clone();
        entry.record = Some(raw.to_owned());
        let agents = Agents::new(Harnesses::new(vec![entry]));
        World::new_on(root, agents, harness).await
    }

    /// What the Harness said in `raw` while it worked, with who is signed
    /// in and the Person's home folder written out.
    async fn scrubbed(&self, raw: &Path) -> String {
        let account = self.account_of(&self.harness).await.unwrap();
        let who = &account["signed_in_as"];
        let email = who["email"]
            .as_str()
            .expect("the Harness says who is signed in");
        let home = std::env::var("HOME").unwrap();
        // The folder Claude Code names after it, each other sign a dash.
        let slug = home.replace(|c: char| !c.is_alphanumeric(), "-");
        // Where the Person keeps a Harness's own state, when it is not
        // that Harness's default, before the home folder it may be in.
        let claude = std::env::var("CLAUDE_CONFIG_DIR").ok();
        let codex = std::env::var("CODEX_HOME").ok();
        let private = [
            (who["organization"].as_str(), "Example Org"),
            (Some(email), "person@example.invalid"),
            (claude.as_deref(), "/home/person/.claude"),
            (codex.as_deref(), "/home/person/.codex"),
            (Some(slug.as_str()), "-home-person"),
            (Some(home.as_str()), "/home/person"),
        ];
        let recorded = std::fs::read_dir(raw)
            .unwrap()
            .map(|file| std::fs::read_to_string(file.unwrap().path()).unwrap())
            .find(|text| text.contains("\"session/prompt\""))
            .expect("a recording of the turn");
        let scrubbed = private
            .iter()
            .filter_map(|(was, is)| Some((was.filter(|w| !w.is_empty())?, is)))
            .fold(
                joined_replies(&without_personal_setup(&recorded)),
                |text, (was, is)| text.replace(was, is),
            );
        let left = private.iter().filter_map(|(was, _)| *was);
        for was in left.filter(|was| !was.is_empty()) {
            assert!(!scrubbed.contains(was), "the recording still names it");
        }
        // A user's and a machine's names have no shape to look for, so
        // only the machine that records can tell.
        for name in [std::env::var("USER").ok(), this_machine()]
            .into_iter()
            .flatten()
            .filter(|name| !name.is_empty())
        {
            assert!(!names(&scrubbed, &name), "the recording names this machine");
        }
        scrubbed
    }

    /// Has the Agent do what `recorded` asks, in [`FILES`], allowing each
    /// Question once unless [`Asked::always`] says otherwise, and waits up
    /// to `limit` for each step: each Thread as it is once it is done.
    async fn sub_agents(&self, recorded: &SubAgents, limit: Duration) -> Vec<ThreadView> {
        let project = self.kernel.project(self.project).await.unwrap();
        for (name, line) in FILES {
            std::fs::write(project.folder().join(name), format!("{line}\n")).unwrap();
        }
        let mut views = Vec::new();
        for asked in recorded.threads {
            let (first, rest) = asked.sends.split_first().unwrap();
            let params = json!({
                "text": first,
                "harness": self.harness,
                "settings": { "mode": asked.mode, "options": least(recorded.harness) },
            });
            let sent = self
                .call(self.person(), "agents.send", params)
                .await
                .unwrap();
            let thread = &sent["task"];
            let mut always = asked.always;
            for (n, text) in rest.iter().enumerate() {
                let view = self.answering(thread, limit, n + 1, &mut always).await;
                self.send(Some(thread), &about(text, &view)).await;
            }
            let turns = asked.sends.len();
            for step in asked.steps {
                self.stepping(*step, thread, turns, limit, &mut always)
                    .await;
            }
            let mut view = self.answering(thread, limit, turns, &mut always).await;
            if asked.goes_on {
                // The turn the Agent opens by itself.
                view = self.answering(thread, limit, turns + 1, &mut always).await;
            }
            views.push(view);
        }
        views
    }

    /// Does `step` in `thread`, whose last send opened turn number `turns`.
    async fn stepping(
        &self,
        step: Step,
        thread: &Value,
        turns: usize,
        limit: Duration,
        always: &mut bool,
    ) {
        match step {
            Step::StopThreadWhileLanesWork(n) => {
                let working = |v: &ThreadView| {
                    (v.subagents.iter())
                        .filter(|lane| lane.state.works())
                        .count()
                        >= n
                };
                self.until_within(limit, thread, working).await;
                tokio::time::sleep(patience(limit, 8)).await;
                let view = self.thread(thread).await;
                let latest = json!(view.turns.last().expect("the turn it sent").id);
                self.on_turn("agents.stop", &latest).await.unwrap();
                // What a sub-agent that outlives the Stop does comes after
                // it: it sleeps for a minute at most.
                tokio::time::sleep(patience(limit, 75)).await;
            }
            Step::SteerWhileLanesWork(text) => {
                let working = |v: &ThreadView| v.subagents.iter().any(|lane| lane.state.works());
                let view = self.until_within(limit, thread, working).await;
                tokio::time::sleep(patience(limit, 5)).await;
                let sent = self.send(Some(thread), &about(text, &view)).await;
                self.on_turn("agents.steer", &sent["turn"]).await.unwrap();
            }
            Step::StopThreadAfter(secs) => {
                // Not cut short for a replay: its turn ends as recorded, and
                // a Stop its recording does not hold would derail it.
                tokio::select! {
                    _ = self.answering(thread, limit, turns, always) => {}
                    _ = tokio::time::sleep(Duration::from_secs(secs)) => {
                        let view = self.thread(thread).await;
                        let latest = view.turns.last().expect("the turn it sent");
                        if matches!(latest.state, TurnState::Queued | TurnState::Running) {
                            // It may have ended just now: then it is refused.
                            let _ = self.on_turn("agents.stop", &json!(latest.id)).await;
                        }
                    }
                }
            }
        }
    }

    /// Allows each Question in `thread` once, until it has `turns` turns,
    /// or more if a real Harness goes on by itself, none of them runs and
    /// no sub-agent or Crew works; waits up to `limit` for each step. While
    /// `always` holds, the next Question of a sub-agent is allowed always,
    /// and then no more.
    async fn answering(
        &self,
        thread: &Value,
        limit: Duration,
        turns: usize,
        always: &mut bool,
    ) -> ThreadView {
        let done = |v: &ThreadView| {
            v.turns.len() >= turns
                && v.turns
                    .iter()
                    .all(|t| !matches!(t.state, TurnState::Queued | TurnState::Running))
                && !v.subagents.iter().any(|lane| lane.state.works())
                && !v.crews.iter().any(|crew| crew.state.works())
        };
        loop {
            let view = self
                .until_within(limit, thread, |v| open(v).is_some() || done(v))
                .await;
            let Some((question, choices)) = open(&view) else {
                return view;
            };
            let by_sub_agent = asked(&view).is_some_and(|(_, sub)| sub.is_some());
            let choice = if *always && by_sub_agent {
                *always = false;
                choices.iter().find(|c| c.allows && c.always).unwrap()
            } else {
                choices.iter().find(|c| c.allows && !c.always).unwrap()
            };
            let answer = json!({ "item": question, "choice": choice.id });
            self.call(self.person(), "agents.answer", answer)
                .await
                .unwrap();
        }
    }
}

/// `text` with its `{about}` written as Ask Claude about it writes it for
/// the Thread's first sub-agent in `view`, "(about sub-agent 'Reviewer')"
/// (ADR 0103, decision 25): its role, or its title for Claude's
/// `general-purpose`, as `lanes::label` names it.
fn about(text: &str, view: &ThreadView) -> String {
    let Some(lane) = view.subagents.first() else {
        return text.to_owned();
    };
    let role = lane
        .role
        .as_deref()
        .filter(|role| *role != "general-purpose");
    let label = role.unwrap_or(&lane.title);
    text.replace("{about}", &format!("(about sub-agent '{label}')"))
}

/// How long a replay waits for each step.
const REPLAY: Duration = Duration::from_secs(10);

/// What a recording waits `secs` for. A replay waits for nothing: its
/// frames have no time to pass.
fn patience(limit: Duration, secs: u64) -> Duration {
    match limit == REPLAY {
        true => Duration::ZERO,
        false => Duration::from_secs(secs),
    }
}

/// Claude Code leaves plan mode by asking to, with the plan: the Question
/// carries it. It calls the model, which costs money: run it by hand when
/// the adapter changes, `cargo test -p banda-agents --test agents
/// claude_asks -- --ignored --nocapture`.
#[tokio::test]
#[ignore = "calls the real model, which costs money"]
async fn claude_asks_to_carry_out_its_plan_with_the_plan() {
    let known = Harnesses::known();
    let agents = Agents::new(Harnesses::new(vec![known.find("claude").unwrap().clone()]));
    let root = tempfile::tempdir().unwrap();
    let world = World::new_on(root.path(), agents, "claude").await;
    let project = world.kernel.project(world.project).await.unwrap();
    std::fs::write(project.folder().join("notes.txt"), "apples\n").unwrap();
    let params = json!({
        "harness": "claude",
        "text": "Plan how to add a line \"pears\" to notes.txt, in two steps at most.",
        "settings": { "mode": "supervised", "plan": true },
    });
    let sent = world
        .call(world.person(), "agents.send", params)
        .await
        .unwrap();
    let (thread, turn) = (&sent["task"], &sent["turn"]);
    loop {
        let view = world
            .until_within(Duration::from_secs(300), thread, |v| {
                open(v).is_some() || !ongoing(v, turn)
            })
            .await;
        let Some((question, choices)) = open(&view) else {
            panic!("the turn ended without asking: {:#?}", texts(&view));
        };
        let plan = view.items.iter().find_map(|item| match &item.body {
            Body::Question { plan, .. } if item.id == question => plan.clone(),
            _ => None,
        });
        // No to the plan ends the turn, with nothing changed.
        let choice = match &plan {
            Some(_) => choices.iter().find(|c| !c.allows).unwrap(),
            None => choices.iter().find(|c| c.allows && !c.always).unwrap(),
        };
        let answer = json!({ "item": question, "choice": choice.id });
        world
            .call(world.person(), "agents.answer", answer)
            .await
            .unwrap();
        if let Some(plan) = plan {
            println!("{plan}");
            assert!(plan.contains("pears"), "the plan is the one asked for");
            return;
        }
    }
}

/// The commands Claude Code and Codex have of their own. What else they
/// list are the Person's skills and plugins.
const OWN_COMMANDS: [&str; 8] = [
    "compact", "context", "init", "mcp", "model", "plan", "review", "status",
];

/// What a recording keeps of the account that is signed in.
const ACCOUNT: [&str; 3] = ["email", "organization", "plan"];

/// `recorded` without the Person's skills, plugins and agents, or what a
/// Harness says of its account beyond [`ACCOUNT`]: each list of commands
/// cut to [`OWN_COMMANDS`], Claude Code's `agent` option to its default,
/// and no `detail` on an auth status.
/// `recorded` with each reply's pieces in a row joined into its first: a
/// path the Agent writes may come split across them, and only whole it is
/// written out.
fn joined_replies(recorded: &str) -> String {
    let piece = |entry: &Value| {
        let update = entry.pointer("/frame/params/update")?;
        (update["sessionUpdate"] == "agent_message_chunk" && update["content"]["type"] == "text")
            .then(|| {
                (
                    entry["frame"]["params"]["sessionId"].clone(),
                    update["messageId"].clone(),
                )
            })
    };
    let mut lines: Vec<Value> = Vec::new();
    for line in recorded.lines() {
        let entry: Value = serde_json::from_str(line).unwrap();
        if let (Some(last), Some(of)) = (lines.last_mut(), piece(&entry))
            && piece(last) == Some(of)
        {
            let more = entry.pointer("/frame/params/update/content/text").cloned();
            let text = last
                .pointer_mut("/frame/params/update/content/text")
                .unwrap();
            let joined = format!(
                "{}{}",
                text.as_str().unwrap_or(""),
                more.unwrap().as_str().unwrap_or("")
            );
            *text = Value::String(joined);
            continue;
        }
        lines.push(entry);
    }
    let mut joined: String = lines.iter().map(|entry| format!("{entry}\n")).collect();
    if !recorded.ends_with('\n') {
        joined.pop();
    }
    joined
}

fn without_personal_setup(recorded: &str) -> String {
    recorded
        .lines()
        .map(|line| {
            let mut entry: Value = serde_json::from_str(line).unwrap();
            let frame = &mut entry["frame"];
            let status = frame.pointer_mut("/params/authStatus");
            if let Some(status) = status.and_then(Value::as_object_mut) {
                status.remove("detail");
                if let Some(account) = status.get_mut("account").and_then(Value::as_object_mut) {
                    account.retain(|key, _| ACCOUNT.contains(&key.as_str()));
                }
            }
            if let Some(update) = frame.pointer_mut("/params/update")
                && update["sessionUpdate"] == "available_commands_update"
                && let Some(commands) = update.get_mut("availableCommands")
                && let Some(commands) = commands.as_array_mut()
            {
                commands.retain(|c| OWN_COMMANDS.contains(&c["name"].as_str().unwrap_or("")));
            }
            for at in ["/result/configOptions", "/params/update/configOptions"] {
                let options = frame.pointer_mut(at).and_then(Value::as_array_mut);
                for option in options.into_iter().flatten() {
                    if option["id"] == "agent"
                        && let Some(choices) = option.get_mut("options")
                        && let Some(choices) = choices.as_array_mut()
                    {
                        choices.retain(|c| c["value"] == "default");
                    }
                }
            }
            entry.to_string() + "\n"
        })
        .collect()
}

#[test]
fn the_recordings_hold_no_personal_setup() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/recordings");
    for file in std::fs::read_dir(folder).unwrap() {
        let path = file.unwrap().path();
        if path.extension().is_none_or(|e| e != "jsonl") {
            continue;
        }
        let text = std::fs::read_to_string(&path).unwrap();
        let frames = |text: &str| -> Vec<Value> {
            text.lines()
                .map(|line| serde_json::from_str(line).unwrap())
                .collect()
        };
        assert_eq!(frames(&without_personal_setup(&text)), frames(&text));
        let found = personal_in(&text);
        assert!(found.is_empty(), "{}: {found:?}", path.display());
    }
}

/// Folders of a Person's other than under `/home`, which
/// [`personal_in`] reads apart.
const FOLDERS: [&str; 6] = [
    "/Users/",
    "C:\\Users",
    "/root/",
    "~/.local",
    "~/.config",
    "-Users-",
];

/// How a token starts.
const TOKENS: [&str; 3] = ["sk-ant-", "sk-proj-", "Bearer "];

/// What holds a credential or an account's ID, in lower case.
const CREDENTIALS: [&str; 7] = [
    "access_token",
    "refresh_token",
    "id_token",
    "cookie",
    "accountid",
    "account_id",
    "organizationid",
];

/// What in `text`, the lines of a recording, may name a Person or be a
/// secret: the kind of each, not the thing, which a test's output would
/// publish. None if it is clean.
fn personal_in(text: &str) -> Vec<String> {
    let email = |word: &&str| word.contains('@') && word.contains('.') && !word.starts_with('@');
    let mut found: Vec<String> = text
        .split(|c: char| c == '"' || c.is_whitespace())
        .filter(email)
        .filter(|word| *word != "person@example.invalid")
        .map(|_| "an email".to_owned())
        .collect();
    // Every home folder is the Person's, written out, and so is the
    // folder Claude Code names after it.
    for (mark, ends) in [("/home/", ['/', '"', '\\']), ("-home-", ['-', '"', '/'])] {
        let others =
            (text.split(mark).skip(1)).filter(|rest| rest.split(ends).next() != Some("person"));
        found.extend(others.map(|_| format!("a folder: {mark}")));
    }
    for line in text.lines() {
        let entry: Value = serde_json::from_str(line).unwrap();
        personal_value(&entry, "", &mut found);
    }
    found
}

/// [`personal_in`] for `value`, found under `key`.
fn personal_value(value: &Value, key: &str, found: &mut Vec<String>) {
    let credential = |text: &str| {
        let text = text.to_lowercase();
        CREDENTIALS.iter().any(|name| text.contains(name))
    };
    match value {
        Value::String(text) => {
            // Codex's own agents are named `/root/<task>`.
            let folders = (FOLDERS.iter()).filter(|at| key != "agentPath" || **at != "/root/");
            found.extend(
                folders
                    .filter(|at| text.contains(**at))
                    .map(|at| format!("a folder: {at}")),
            );
            found.extend(
                (TOKENS.iter())
                    .filter(|start| text.contains(**start))
                    .map(|start| format!("a token: {start}")),
            );
            let base64url = |c: &char| c.is_ascii_alphanumeric() || matches!(c, '-' | '_');
            if (text.match_indices("eyJ"))
                .any(|(at, _)| text[at..].chars().take_while(base64url).count() >= 16)
            {
                found.push("a token: JWT".to_owned());
            }
            if text.starts_with("org_") && text != "org_level_disabled" {
                found.push("an organization's ID".to_owned());
            }
            if credential(text) {
                found.push("a credential, named in a value".to_owned());
            }
        }
        Value::Array(items) => {
            for item in items {
                personal_value(item, key, found);
            }
        }
        Value::Object(fields) => {
            for (name, field) in fields {
                if credential(name) {
                    found.push("a credential, named in a key".to_owned());
                }
                if name == "authStatus" {
                    personal_status(field, found);
                }
                personal_value(field, name, found);
            }
        }
        _ => {}
    }
}

/// [`personal_in`] for an auth status: only what [`ACCOUNT`] names, its
/// organization written out, and no `detail`.
fn personal_status(status: &Value, found: &mut Vec<String>) {
    if status.get("detail").is_some() {
        found.push("an auth status's detail".to_owned());
    }
    let account = status.get("account").and_then(Value::as_object);
    for (name, field) in account.into_iter().flatten() {
        let written_out = name != "organization" || field == "Example Org";
        if !ACCOUNT.contains(&name.as_str()) || !written_out {
            found.push(format!("an account's {name}"));
        }
    }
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

/// The name of this machine, if it says one.
fn this_machine() -> Option<String> {
    let out = std::process::Command::new("hostname").output().ok()?;
    Some(String::from_utf8_lossy(&out.stdout).trim().to_owned())
}

#[test]
fn a_recording_that_names_a_person_or_holds_a_secret_is_refused() {
    let line = |frame: Value| json!({ "to": "client", "frame": frame }).to_string();
    let says = |value: &str| line(json!({ "text": value }));
    let status = |status: Value| line(json!({ "params": { "authStatus": status } }));
    let refused = [
        says("someone@example.com"),
        says("/home/someone/notes"),
        says("/Users/someone/notes"),
        says("C:\\Users\\someone"),
        says("/root/notes"),
        says("~/.local/state/harness"),
        says("~/.config/harness"),
        says("/home/person/.claude/projects/-home-someone-Banda/x.jsonl"),
        says("-Users-someone-Banda"),
        says("sk-ant-key"),
        says("sk-proj-key"),
        says("eyJhbGciOiJIUzI1NiJ9.e30.mark"),
        says("Bearer key"),
        says("org_01abc"),
        says("the access_token"),
        says("the refresh_token"),
        says("the id_token"),
        says("a Cookie"),
        says("the accountId"),
        says("the account_id"),
        says("the organizationId"),
        line(json!({ "access_token": "key" })),
        line(json!({ "accountId": "key" })),
        status(json!({ "account": { "name": "Someone" } })),
        status(json!({ "account": { "organization": "Someone's Company" } })),
        status(json!({ "detail": "Someone" })),
    ];
    for line in refused {
        assert!(!personal_in(&line).is_empty(), "{line}");
    }
    let clean = [
        says("/home/person/.claude/projects/-home-person-Banda/x.jsonl"),
        says("org_level_disabled"),
        line(json!({ "agentPath": "/root/read_a" })),
        status(json!({ "account": {
            "email": "person@example.invalid",
            "organization": "Example Org",
            "plan": "max",
        } })),
    ];
    for line in clean {
        assert_eq!(personal_in(&line), Vec::<String>::new(), "{line}");
    }
    let said =
        status(json!({ "detail": "Someone", "account": { "plan": "max", "name": "Someone" } }));
    assert_eq!(
        personal_in(&without_personal_setup(&said)),
        Vec::<String>::new(),
        "the scrubber cuts them"
    );
    assert!(names("at someone's", "someone") && !names("handsomeones", "someone"));
}

/// The recording of `harness` doing [`EDIT`].
fn recording(harness: &str) -> PathBuf {
    recorded_file(&format!("{harness}-edit"))
}

/// The recording `tests/recordings/<name>.jsonl`.
fn recorded_file(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("tests/recordings/{name}.jsonl"))
}

impl World {
    /// Has an Agent do [`EDIT`] to a notes.txt that holds "apples" in a
    /// supervised Thread, allowing each Question once, and waits up to
    /// `limit` for each step.
    async fn edit(&self, limit: Duration) -> ThreadView {
        let project = self.kernel.project(self.project).await.unwrap();
        std::fs::write(project.folder().join("notes.txt"), "apples\n").unwrap();
        let params = json!({
            "harness": self.harness,
            "text": EDIT,
            "settings": { "mode": "supervised" },
        });
        let sent = self
            .call(self.person(), "agents.send", params)
            .await
            .unwrap();
        self.answering(&sent["task"], limit, 1, &mut false).await
    }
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

/// The fake agent playing the recording `tests/recordings/<name>.jsonl`.
fn playing(name: &str) -> Agents {
    let path = recorded_file(name);
    Agents::new(harnesses_with(&[(
        "FAKE_AGENT_REPLAY",
        path.to_str().unwrap(),
    )]))
}

impl World {
    /// [`edit`](World::edit) as the recording of `harness` says it went,
    /// and the Project's folder.
    async fn replay_edit(root: &Path, harness: &str) -> (World, ThreadView, PathBuf) {
        let world = World::new_with(root, playing(&format!("{harness}-edit"))).await;
        let view = world.edit(Duration::from_secs(10)).await;
        let project = world.kernel.project(world.project).await.unwrap();
        let folder = project.folder().to_owned();
        (world, view, folder)
    }

    /// [`sub_agents`](World::sub_agents) as its recording says it went,
    /// and the World, to read a lane's own entries.
    async fn replay_sub_agents(root: &Path, recorded: &SubAgents) -> (World, Vec<ThreadView>) {
        let world = World::new_with(root, playing(recorded.file)).await;
        let views = world.sub_agents(recorded, REPLAY).await;
        (world, views)
    }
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

/// Before Banda declared sub-agents (ADR 0103, step 0), Claude Code's
/// Agent call is a thought titled with its task, and what its sub-agent
/// does comes flat in the parent's turn: its calls as the Agent's own,
/// stamped `_meta.claudeCode.parentToolUseId`, which the engine drops;
/// none of a sub-agent's text, so no reply is written as the parent's.
/// A nested sub-agent's own work does not come at all.
#[tokio::test]
#[cfg_attr(
    windows,
    ignore = "the recording the fake agent replays was made on Linux: it moves the recorded folder to this one, and the rest of each path keeps its /, as no Harness on Windows says it"
)]
async fn claude_code_s_sub_agents_work_as_the_agent_s_own_and_write_no_reply_of_theirs() {
    let root = tempfile::tempdir().unwrap();
    let recorded = &CLAUDE_SUB_AGENTS;
    let (_world, views) = World::replay_sub_agents(root.path(), recorded).await;
    let [full, supervised] = &views[..] else {
        panic!("one view per Task: {}", views.len())
    };
    let sent = recorded.threads[0].sends;
    assert_eq!(
        texts(full),
        [
            format!("message: {}", sent[0]),
            "tool: Read first line of a.txt (Done)".into(),
            "tool: Read first line of b.txt (Done)".into(),
            "tool: Read first line of c.txt (Done)".into(),
            "tool: Read a.txt (Done)".into(),
            "tool: Read b.txt (1 - 1) (Done)".into(),
            "tool: Read c.txt (Done)".into(),
            "message: alpha, bravo, charlie".into(),
            format!("message: {}", sent[1]),
            "tool: Read first line of a.txt (Done)".into(),
            "message: started".into(),
            "tool: Read a.txt (Done)".into(),
            "message: alpha".into(),
            format!("message: {}", sent[2]),
            "tool: Nested agent reads b.txt first line (Done)".into(),
            "tool: Read first line of file (Done)".into(),
            "message: bravo".into(),
        ]
    );
    assert!(full.turns.iter().all(|t| t.state == TurnState::Done));
    assert_eq!(full.turns.len(), 3, "the background one held its turn");
    // Every reply is the parent's: what a sub-agent said is only in the
    // result of its Agent call.
    assert_eq!(
        replies(full),
        ["alpha, bravo, charlie", "started", "alpha", "bravo"]
    );
    let launched = full.items.iter().find_map(|item| match &item.body {
        Body::Tool {
            title,
            tool,
            content,
            ..
        } if title == "Read first line of a.txt" => Some((*tool, content.clone())),
        _ => None,
    });
    let text = |text: &str| ToolContent::Text { text: text.into() };
    assert_eq!(
        launched.unwrap(),
        (
            ToolKind::Think,
            vec![
                text("<tools-used-before-summary>Read</tools-used-before-summary>\n"),
                text("alpha")
            ]
        )
    );

    // A sub-agent's command asks as the parent's own Question.
    assert_eq!(
        texts(supervised),
        [
            format!("message: {}", recorded.threads[1].sends[0]),
            "tool: Write delta to file (Done)".into(),
            "tool: echo delta > d.txt (Done)".into(),
            "question: echo delta > d.txt (Answered)".into(),
            "message: The subagent ran `echo delta > d.txt` and replied: **done**".into(),
        ]
    );
    // The command keeps what it does in Claude Code's words, for its line;
    // the Agent call, which has a description too, is no command.
    let about = |of: &str| {
        supervised.items.iter().find_map(|item| match &item.body {
            Body::Tool { title, about, .. } if title == of => Some(about.clone()),
            _ => None,
        })
    };
    assert_eq!(
        about("echo delta > d.txt"),
        Some(Some("Write delta to d.txt".into()))
    );
    assert_eq!(about("Write delta to file"), Some(None));
}

/// Claude Code's Workflow call asks first, as Supervised has it, then ends
/// at once and so does the turn. A workflow agent's command asks between
/// turns as the parent's own Question, with no sign of which agent asks,
/// in a turn the Agent opens by itself; its call never ends. The
/// workflow's end is Claude's reply in that turn.
#[tokio::test]
#[cfg_attr(
    windows,
    ignore = "the recording the fake agent replays was made on Linux: it moves the recorded folder to this one, and the rest of each path keeps its /, as no Harness on Windows says it"
)]
async fn a_claude_workflow_ends_its_turn_at_once_and_its_agent_asks_as_claude_by_itself() {
    let root = tempfile::tempdir().unwrap();
    let (_world, views) = World::replay_sub_agents(root.path(), &CLAUDE_WORKFLOW).await;
    let view = &views[0];
    assert_eq!(
        texts(view),
        [
            format!("message: {}", CLAUDE_WORKFLOW.threads[0].sends[0]),
            "tool: Workflow (Done)".into(),
            "question: Workflow (Answered)".into(),
            "message: Launched.".into(),
            "notice: Fake went on by itself.".into(),
            "tool: echo delta > d.txt (Pending)".into(),
            "question: echo delta > d.txt (Answered)".into(),
            "message: The workflow finished. Both agents returned: the first line of `a.txt` \
             was `alpha`, and the write agent answered `done`."
                .into(),
        ]
    );
    assert_eq!(view.turns.len(), 2);
    assert!(view.turns.iter().all(|t| t.state == TurnState::Done));
}

/// Claude Code's Crews as it says them (ADR 0103, step 4): the Workflow
/// call asks with its script's `meta`, the turn ends at once, and the
/// Crew works on; its phases and agents come whole in each frame, those
/// past Claude's limit of sixteen at once waiting Queued; the command its
/// last agent runs asks between turns as the Crew's, in no turn of the
/// Agent's own; and the turn Claude goes on with after it ends names it.
/// A script that throws fails its Crew in the first line of Claude's
/// words. What each left is in an output file a replay does not have.
#[tokio::test]
#[cfg_attr(
    windows,
    ignore = "the recording the fake agent replays was made on Linux: it moves the recorded folder to this one, and the rest of each path keeps its /, as no Harness on Windows says it"
)]
async fn claudes_crews_work_after_their_turn_ask_as_themselves_and_end() {
    let root = tempfile::tempdir().unwrap();
    let (world, views) = World::replay_sub_agents(root.path(), &CLAUDE_CREW).await;
    let [supervised, full] = &views[..] else {
        panic!("one view per Task: {}", views.len())
    };
    let crew = the_crew(supervised);
    let kinds: Vec<_> = (texts(supervised).iter())
        .map(|line| line.split(':').next().unwrap().to_owned())
        .collect();
    assert_eq!(
        kinds,
        [
            "message", "tool", "question", "crew", "message", "tool", "question", "notice",
            "message"
        ]
    );
    let lines = texts(supervised);
    assert_eq!(lines[1], "tool: Workflow (Done)");
    assert_eq!(lines[3], format!("crew: {}", crew.id));
    assert_eq!(lines[4], "message: launched");
    assert!(lines[5].starts_with("tool: echo delta > ") && lines[5].ends_with("d.txt (Done)"));
    assert_eq!(lines[7], "notice: Fake went on by itself.");
    // The Workflow call's Question carries what the Crew will be.
    let start = supervised.items.iter().find_map(|item| match &item.body {
        Body::Question {
            start: Some(start), ..
        } => Some(start),
        _ => None,
    });
    let start = start.expect("the Question to start it");
    assert_eq!(start.title, "scan-fix-verify");
    // The command its last agent ran asked as the Crew's.
    let asked = supervised.items.iter().filter_map(|item| match &item.body {
        Body::Question { crew, .. } => Some(*crew),
        _ => None,
    });
    assert_eq!(asked.collect::<Vec<_>>(), [None, Some(crew.id)]);
    assert_eq!(supervised.turns.len(), 2, "no turn of its own for it");
    let read = world.crew(crew).await;
    assert_eq!(entries(&read.items).len(), 2, "its call and its Question");

    assert_eq!(crew.state, CrewState::Done);
    assert_eq!(json!(crew.turn), json!(supervised.turns[0].id));
    assert_eq!(crew.went_on, Some(supervised.turns[1].id));
    let phases: Vec<_> = (crew.phases.iter())
        .map(|phase| (phase.title.as_str(), phase.detail.as_deref()))
        .collect();
    assert_eq!(
        phases,
        [
            ("Scan", Some("read a.txt and b.txt")),
            ("Fix", Some("eighteen agents print the files")),
            ("Verify", Some("write d.txt")),
        ]
    );
    let per_phase = |n: u16| crew.agents.iter().filter(|agent| agent.phase == n).count();
    assert_eq!((per_phase(1), per_phase(2), per_phase(3)), (2, 18, 1));
    assert!(
        crew.agents
            .iter()
            .all(|agent| agent.state == SubagentState::Done)
    );
    assert_eq!(crew.agents[0].model.as_deref(), Some("claude-haiku-5-5"));
    assert_eq!(
        (crew.result.as_deref(), crew.log.as_deref()),
        (None, None),
        "no output file"
    );
    let facts = world.crew_facts().await;
    let queued = (facts.iter())
        .filter(|(kind, _)| kind == "crew.progressed")
        .flat_map(|(_, fact)| fact["agents"].as_array().cloned().unwrap_or_default())
        .any(|agent| agent["state"] == "queued");
    assert!(queued, "past sixteen at once, some waited");
    // The one agent at work when the Question came asked it (#1846).
    let asked: Vec<_> = (facts.iter())
        .filter(|(kind, _)| kind == "crew.progressed")
        .flat_map(|(_, fact)| fact["agents"].as_array().cloned().unwrap_or_default())
        .filter(|agent| agent["state"] == "asks")
        .map(|agent| agent["label"].clone())
        .collect();
    assert_eq!(asked, [json!("write d")]);
    // Written only as something a Person sees changed: far fewer than the
    // frames Claude sent.
    let progressed = facts
        .iter()
        .filter(|(kind, _)| kind == "crew.progressed")
        .count();
    assert!(progressed < 55, "{progressed} of 55 frames");

    let failed = the_crew(full);
    assert_eq!(failed.state, CrewState::Failed);
    assert_eq!(
        failed.why.as_deref(),
        Some(
            "Dynamic workflow \"Read a file, then fail\" failed: Error: stopped after Scan on purpose"
        )
    );
    let agents: Vec<_> = (failed.agents.iter())
        .map(|agent| (agent.label.as_str(), agent.state, agent.result.as_deref()))
        .collect();
    assert_eq!(agents, [("read c", SubagentState::Done, Some("charlie"))]);
    assert!(failed.went_on.is_some());
    assert!(full.turns.iter().all(|turn| turn.state == TurnState::Done));
}

/// Codex's sub-agents, before Banda declared them, are rows of their
/// start, the parent's wait and their end, with none of their work or
/// what they report.
#[tokio::test]
#[cfg_attr(
    windows,
    ignore = "the recording the fake agent replays was made on Linux: it moves the recorded folder to this one, and the rest of each path keeps its /, as no Harness on Windows says it"
)]
async fn codex_s_sub_agents_show_as_their_start_the_wait_and_their_end() {
    let root = tempfile::tempdir().unwrap();
    let (_world, views) = World::replay_sub_agents(root.path(), &CODEX_SUB_AGENTS).await;
    assert_eq!(
        texts(&views[0]),
        [
            format!("message: {}", CODEX_SUB_AGENTS.threads[0].sends[0]),
            "tool: Start subagent read_a (Done)".into(),
            "tool: Start subagent read_b (Done)".into(),
            "tool: wait (Done)".into(),
            "tool: Complete subagent read_a (Done)".into(),
            "tool: wait (Done)".into(),
            "tool: Complete subagent read_b (Done)".into(),
            "message: alpha,bravo".into(),
        ]
    );
    assert_eq!(views[0].turns[0].state, TurnState::Done);
}

// What real Harnesses said once Banda declared sub-agents (ADR 0103, Plan
// step 1, item 10), played through the engine with the fake agent. What
// they hold is told in docs/research/2026-11-10-sub-agents/recordings.md,
// Part C.

/// Claude Code's three sub-agents at once are three lanes, each with its
/// own work and report, its internal tag cut; the Thread keeps one entry
/// for each, and no Think row for its launch.
#[tokio::test]
#[cfg_attr(
    windows,
    ignore = "the recording the fake agent replays was made on Linux: it moves the recorded folder to this one, and the rest of each path keeps its /, as no Harness on Windows says it"
)]
async fn claudes_sub_agents_are_lanes_with_their_reports_and_no_think_rows() {
    let root = tempfile::tempdir().unwrap();
    let (world, views) = World::replay_sub_agents(root.path(), &CLAUDE_LANES).await;
    let view = &views[0];
    assert_eq!(
        texts(view),
        [
            format!("message: {}", CLAUDE_LANES.threads[0].sends[0]),
            anchor(&view.subagents[0]),
            anchor(&view.subagents[1]),
            anchor(&view.subagents[2]),
            "message: alpha, bravo, charlie".into(),
        ]
    );
    assert_eq!(view.turns[0].state, TurnState::Done);
    for (title, read, report) in [
        ("Read first line of a.txt", "Read a.txt", "alpha"),
        ("Read first line of b.txt", "Read b.txt (1 - 1)", "bravo"),
        ("Read first line of c.txt", "Read c.txt (1 - 1)", "charlie"),
    ] {
        let lane = lane(view, title);
        assert_eq!(
            (lane.state, lane.report.as_deref(), lane.role.as_deref()),
            (SubagentState::Done, Some(report), Some("general-purpose")),
            "{title}"
        );
        assert_eq!(lane.model.as_deref(), Some("Haiku 5.5"), "{title}");
        assert_eq!(
            entries(&world.subagent(lane).await.items),
            [format!("tool: {read} (Done)"), format!("message: {report}")],
            "{title}"
        );
    }
}

/// A background sub-agent of Claude Code holds its turn until it ends, and
/// says no report of its own to its parent: its last words are its report.
#[tokio::test]
#[cfg_attr(
    windows,
    ignore = "the recording the fake agent replays was made on Linux: it moves the recorded folder to this one, and the rest of each path keeps its /, as no Harness on Windows says it"
)]
async fn claudes_background_sub_agent_holds_its_turn_and_its_last_words_are_its_report() {
    let root = tempfile::tempdir().unwrap();
    let (world, views) = World::replay_sub_agents(root.path(), &CLAUDE_LANES).await;
    let view = &views[1];
    assert_eq!(view.turns.len(), 1, "nothing went on by itself");
    assert_eq!(view.turns[0].state, TurnState::Done);
    let lane = &view.subagents[0];
    assert_eq!(
        texts(view),
        [
            format!("message: {}", CLAUDE_LANES.threads[1].sends[0]),
            anchor(lane),
            "tool: true (Done)".into(),
            "message: alpha".into(),
        ]
    );
    assert_eq!(
        (lane.state, lane.report.as_deref()),
        (SubagentState::Done, Some("alpha"))
    );
    assert_eq!(
        entries(&world.subagent(lane).await.items),
        ["tool: Read a.txt (1 - 1) (Done)", "message: alpha"]
    );
}

/// A sub-agent Claude Code's own sub-agent starts is a lane of that lane,
/// in the turn its root started in, with its own work and report.
#[tokio::test]
#[cfg_attr(
    windows,
    ignore = "the recording the fake agent replays was made on Linux: it moves the recorded folder to this one, and the rest of each path keeps its /, as no Harness on Windows says it"
)]
async fn claudes_nested_sub_agent_is_a_lane_of_its_lane() {
    let root = tempfile::tempdir().unwrap();
    let (world, views) = World::replay_sub_agents(root.path(), &CLAUDE_LANES).await;
    let view = &views[2];
    let [outer, inner] = &view.subagents[..] else {
        panic!("two sub-agents: {:?}", view.subagents)
    };
    assert_eq!(
        texts(view),
        [
            format!("message: {}", CLAUDE_LANES.threads[2].sends[0]),
            anchor(outer),
            "message: bravo".into(),
        ],
        "the Task shows the one it started"
    );
    assert_eq!(outer.title, "Read b.txt first line via nested agent");
    assert_eq!(inner.title, "Read first line of b.txt");
    assert_eq!((outer.parent, inner.parent), (None, Some(outer.id)));
    assert_eq!(inner.turn, outer.turn, "its root's turn");
    for lane in [outer, inner] {
        assert_eq!(
            (lane.state, lane.report.as_deref()),
            (SubagentState::Done, Some("bravo")),
            "{}",
            lane.title
        );
    }
    let below = world.subagent(outer).await;
    let ids: Vec<_> = below.subagents.iter().map(|lane| lane.id).collect();
    assert_eq!(ids, [inner.id]);
    assert_eq!(
        entries(&world.subagent(inner).await.items),
        ["tool: Read b.txt (1 - 1) (Done)", "message: bravo"]
    );
}

/// A Claude Code sub-agent's Question is docked in its Thread and names
/// who asks. As recorded, its always answer holds for neither another
/// sub-agent nor Claude itself, who each ask again for the same command;
/// whether it holds for that sub-agent's own next command is unrecorded.
#[tokio::test]
#[cfg_attr(
    windows,
    ignore = "the recording the fake agent replays was made on Linux: it moves the recorded folder to this one, and the rest of each path keeps its /, as no Harness on Windows says it"
)]
async fn a_claude_sub_agent_asks_in_its_thread_and_its_always_answer_holds_as_recorded() {
    let root = tempfile::tempdir().unwrap();
    let (_world, views) = World::replay_sub_agents(root.path(), &CLAUDE_LANES).await;
    let view = &views[3];
    let [first, second] = &view.subagents[..] else {
        panic!("two sub-agents: {:?}", view.subagents)
    };
    let sends = CLAUDE_LANES.threads[3].sends;
    assert_eq!(
        texts(view),
        [
            format!("message: {}", sends[0]),
            anchor(first),
            "question: echo delta > d.txt (Answered)".into(),
            "message: done".into(),
            format!("message: {}", sends[1]),
            "tool: echo delta > d.txt (Done)".into(),
            anchor(second),
            "question: echo delta > d.txt (Answered)".into(),
            "question: echo delta > d.txt (Answered)".into(),
            "message: done".into(),
        ]
    );
    assert_eq!(
        questions(view),
        [
            (Some(first.id), Some("allow-with-updates")),
            (Some(second.id), Some("allow-once")),
            (None, Some("allow-once")),
        ]
    );
    for lane in [first, second] {
        assert_eq!(
            (lane.state, lane.report.as_deref()),
            (SubagentState::Done, Some("done"))
        );
    }
}

/// The Thread's Stop on Claude Code cancels its turn, and its sub-agents
/// in the foreground go with it, with no report.
#[tokio::test]
#[cfg_attr(
    windows,
    ignore = "the recording the fake agent replays was made on Linux: it moves the recorded folder to this one, and the rest of each path keeps its /, as no Harness on Windows says it"
)]
async fn the_threads_stop_stops_claude_and_its_foreground_sub_agents() {
    let root = tempfile::tempdir().unwrap();
    let (world, views) = World::replay_sub_agents(root.path(), &CLAUDE_LANES).await;
    let view = &views[4];
    assert_eq!(view.turns[0].state, TurnState::Stopped);
    for title in ["Sleep 60s, reply slept (1)", "Sleep 60s, reply slept (2)"] {
        let lane = lane(view, title);
        assert_eq!(
            (lane.state, lane.why.as_deref(), lane.report.as_deref()),
            (SubagentState::Stopped, None, None),
            "{title}"
        );
        let failed = ["tool: python3 -c \"import time; time.sleep(60)\" (Failed)"];
        world
            .subagent_until(lane, |own| entries(&own.items) == failed)
            .await;
    }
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

/// Claude Code's SendMessage to a sub-agent at work, as Ask Claude about
/// it has it steered into the running turn, is queued: it comes as a call
/// with no words, which the Thread shows as "Messaged" with none, where
/// it came; the sub-agent shows no message, as none came to the client,
/// and its report says what it was told all the same (ADR 0103, decision
/// 25).
#[tokio::test]
#[cfg_attr(
    windows,
    ignore = "the recording the fake agent replays was made on Linux: it moves the recorded folder to this one, and the rest of each path keeps its /, as no Harness on Windows says it"
)]
async fn claudes_message_to_a_sub_agent_at_work_shows_as_messaged_with_no_words() {
    let root = tempfile::tempdir().unwrap();
    let (world, views) = World::replay_sub_agents(root.path(), &CLAUDE_MESSAGE).await;
    let view = &views[0];
    let [lane] = &view.subagents[..] else {
        panic!("one sub-agent: {:?}", view.subagents)
    };
    assert_eq!(messaged(&view.items, lane), [None], "no words");
    let lines = texts(view);
    let asked = at(
        &lines,
        "message: (about sub-agent 'Sleep then read first line') ",
    );
    let went = at(&lines, &format!("messaged {}", lane.id));
    let said = at(&lines, "message: I've sent the sub-agent the follow-up");
    assert!(asked < went && went < said, "where it came: {lines:#?}");
    assert_eq!(
        (lane.state, lane.report.as_deref()),
        (SubagentState::Done, Some("alpha, bravo"))
    );
    let prompt = lane.prompt.as_deref().unwrap_or_default();
    assert!(
        prompt.starts_with("Use Bash to run: "),
        "its brief: {prompt}"
    );
    let own = world.subagent(lane).await;
    assert!(messaged(&own.items, lane).is_empty(), "no later brief");
    assert_eq!(
        entries(&own.items),
        [
            "tool: python3 -c \"import time; time.sleep(30)\" (Done)",
            "tool: Read a.txt (1 - 1) (Done)",
            "tool: Read b.txt (1 - 1) (Done)",
            "message: alpha, bravo",
        ]
    );
}

/// Claude Code's SendMessage to a sub-agent that is done resumes it: the
/// message comes, with its words, from the parent's session to the
/// sub-agent's. The Thread shows "Messaged" with them, where it came, and
/// the sub-agent its parent's words where they came among its work, after
/// what it did first and before what they asked; its brief stays its first
/// (ADR 0103, decision 25).
#[tokio::test]
#[cfg_attr(
    windows,
    ignore = "the recording the fake agent replays was made on Linux: it moves the recorded folder to this one, and the rest of each path keeps its /, as no Harness on Windows says it"
)]
async fn claudes_message_to_a_sub_agent_that_is_done_shows_in_both_with_its_words() {
    let root = tempfile::tempdir().unwrap();
    let (world, views) = World::replay_sub_agents(root.path(), &CLAUDE_MESSAGE).await;
    let view = &views[1];
    let [lane] = &view.subagents[..] else {
        panic!("one sub-agent: {:?}", view.subagents)
    };
    let words = messaged(&view.items, lane);
    let [Some(text)] = &words[..] else {
        panic!("one message with words: {words:?}")
    };
    assert!(text.starts_with("Read the file c.txt in "), "{text}");
    let lines = texts(view);
    let asked = at(
        &lines,
        "message: (about sub-agent 'Read first line of a.txt') ",
    );
    let loaded = at(&lines, "tool: ToolSearch (Done)");
    let went = at(
        &lines,
        &format!("messaged {}: Read the file c.txt", lane.id),
    );
    let said = at(&lines, "message: I've sent the request to the sub-agent");
    assert!(asked < loaded && loaded < went && went < said, "{lines:#?}");
    assert_eq!(
        (lane.state, lane.report.as_deref()),
        (SubagentState::Done, Some("charlie"))
    );
    let prompt = lane.prompt.as_deref().unwrap_or_default();
    assert!(
        prompt.starts_with("Read the file a.txt in "),
        "its brief: {prompt}"
    );
    let own = world.subagent(lane).await;
    assert_eq!(messaged(&own.items, lane), words, "the same words");
    let wrote = format!("messaged {}: {text}", lane.id);
    assert_eq!(
        entries(&own.items),
        [
            "tool: Read a.txt (1 - 1) (Done)",
            "message: alpha",
            &wrote,
            "tool: Read c.txt (1 - 1) (Done)",
            "message: charlie",
        ]
    );
}

/// Codex's sub-agents are lanes named from their tasks, each with its own
/// work. Codex says no report to the parent, so a lane's last words are
/// its report. A sub-agent's command asks in its Thread and names who
/// asks; the parent's waits stay its own rows.
#[tokio::test]
#[cfg_attr(
    windows,
    ignore = "the recording the fake agent replays was made on Linux: it moves the recorded folder to this one, and the rest of each path keeps its /, as no Harness on Windows says it"
)]
async fn codexs_sub_agents_are_lanes_and_their_last_words_their_reports() {
    let root = tempfile::tempdir().unwrap();
    let (world, views) = World::replay_sub_agents(root.path(), &CODEX_LANES).await;
    let view = &views[0];
    let [read, write] = &view.subagents[..] else {
        panic!("two sub-agents: {:?}", view.subagents)
    };
    assert_eq!(
        texts(view),
        [
            format!("message: {}", CODEX_LANES.threads[0].sends[0]),
            anchor(read),
            anchor(write),
            "tool: wait (Done)".into(),
            // As its call is titled, not the Harness's "Run command".
            "question: touch d.txt (Answered)".into(),
            "tool: wait (Done)".into(),
            "message: alpha done".into(),
        ]
    );
    assert_eq!(view.turns[0].state, TurnState::Done);
    let project = world.kernel.project(world.project).await.unwrap();
    let file = project.folder().join("a.txt");
    for (lane, title, own, report) in [
        (
            read,
            "Read e",
            vec![
                format!("tool: Read file '{}' (Done)", file.display()),
                "message: alpha".to_owned(),
            ],
            "alpha",
        ),
        (
            write,
            "Write f",
            vec![
                "tool: touch d.txt (Done)".to_owned(),
                "question: touch d.txt (Answered)".to_owned(),
                "message: done".to_owned(),
            ],
            "done",
        ),
    ] {
        assert_eq!(
            (
                lane.title.as_str(),
                lane.state,
                lane.report.as_deref(),
                lane.model.as_deref()
            ),
            (title, SubagentState::Done, Some(report), Some("6 Luna")),
        );
        assert_eq!((lane.role.as_deref(), lane.prompt.as_deref()), (None, None));
        assert_eq!(entries(&world.subagent(lane).await.items), own, "{title}");
    }
    assert_eq!(questions(view), [(Some(write.id), Some("allow_once"))]);
}

/// The Thread's Stop on Codex cancels its turn, and its sub-agent at work
/// ends Stopped, with no report. What the parent's `wait` row and the
/// child's command row should say after it is still open, so this does not
/// pin their state (`recordings.md`, Part C).
#[tokio::test]
#[cfg_attr(
    windows,
    ignore = "the recording the fake agent replays was made on Linux: it moves the recorded folder to this one, and the rest of each path keeps its /, as no Harness on Windows says it"
)]
async fn the_threads_stop_stops_codex_and_its_sub_agent() {
    let root = tempfile::tempdir().unwrap();
    let (world, views) = World::replay_sub_agents(root.path(), &CODEX_LANES).await;
    let view = &views[1];
    assert_eq!(view.turns[0].state, TurnState::Stopped);
    let [lane] = &view.subagents[..] else {
        panic!("one sub-agent: {:?}", view.subagents)
    };
    assert_eq!(
        (lane.title.as_str(), lane.model.as_deref()),
        ("Slow g", Some("6 Luna"))
    );
    assert_eq!(
        (lane.state, lane.why.as_deref(), lane.report.as_deref()),
        (SubagentState::Stopped, None, None)
    );
    let rows = texts(view);
    assert_eq!(
        rows[..2],
        [
            format!("message: {}", CODEX_LANES.threads[1].sends[0]),
            anchor(lane),
        ]
    );
    assert!(
        rows.len() == 3 && rows[2].starts_with("tool: wait"),
        "{rows:?}"
    );
    let own = entries(&world.subagent(lane).await.items);
    assert!(
        own.len() == 1 && own[0].starts_with("tool: python3 -c "),
        "{own:?}"
    );
}

#[tokio::test]
#[cfg_attr(
    windows,
    ignore = "the recording the fake agent replays was made on Linux: it moves the recorded folder to this one, and the rest of each path keeps its /, as no Harness on Windows says it"
)]
async fn claude_code_asks_before_it_edits_and_shows_the_change() {
    let root = tempfile::tempdir().unwrap();
    let (_world, view, folder) = World::replay_edit(root.path(), "claude").await;
    assert_eq!(
        texts(&view),
        [
            format!("message: {EDIT}"),
            "tool: Read notes.txt (Done)".into(),
            "tool: Edit notes.txt (Done)".into(),
            "question: Edit notes.txt (Answered)".into(),
            "message: I added `pears` as the last line of `notes.txt`. The file now holds a \
             short list of two fruits, apples and pears, one per line."
                .into(),
        ]
    );
    assert_eq!(view.turns[0].state, TurnState::Done);
    let edit = view.items.iter().find_map(|item| match &item.body {
        Body::Tool { title, content, .. } if title == "Edit notes.txt" => Some(content),
        _ => None,
    });
    assert_eq!(
        edit.unwrap(),
        &[ToolContent::Diff {
            path: folder.join("notes.txt").display().to_string(),
            old: Some("apples".into()),
            new: "apples\npears".into(),
        }]
    );
    let Body::Question { choices, .. } = &view.items[3].body else {
        unreachable!()
    };
    let ids: Vec<_> = choices.iter().map(|c| (c.id.as_str(), c.always)).collect();
    assert_eq!(
        ids,
        [
            ("allow-once", false),
            ("allow-with-updates", true),
            ("reject", false)
        ]
    );
    assert!(slash_commands(&view).contains(&"compact"));
}

#[tokio::test]
#[cfg_attr(
    windows,
    ignore = "the recording the fake agent replays was made on Linux: it moves the recorded folder to this one, and the rest of each path keeps its /, as no Harness on Windows says it"
)]
async fn codex_asks_before_it_runs_a_command_and_shows_what_its_commands_print() {
    let root = tempfile::tempdir().unwrap();
    let (_world, view, folder) = World::replay_edit(root.path(), "codex").await;
    let notes = folder.join("notes.txt");
    let said = texts(&view);
    assert_eq!(said.first(), Some(&format!("message: {EDIT}")));
    let asked = said
        .iter()
        // Codex titles it "Run command"; the command it would run comes
        // with it, in code marks, for the Person to read first (#1384).
        .position(|t| {
            t == r#"question: Run command `/usr/bin/bash -lc "printf 'pears\\n' >> notes.txt"` (Answered)"#
        });
    let ran = said
        .iter()
        .position(|t| t == "tool: printf 'pears\\n' >> notes.txt (Done)");
    assert!(asked.is_some() && ran.is_some(), "{said:#?}");
    assert_eq!(
        said.last().unwrap(),
        "message: notes.txt now contains `apples` and `pears`, each on its own line."
    );
    assert_eq!(view.turns[0].state, TurnState::Done);
    let choices = view.items.iter().find_map(|item| match &item.body {
        Body::Question { choices, .. } => Some(choices),
        _ => None,
    });
    let ids: Vec<_> = choices
        .unwrap()
        .iter()
        .map(|c| (c.id.as_str(), c.always))
        .collect();
    assert_eq!(
        ids,
        [
            ("allow_once", false),
            ("accept_execpolicy_amendment", true),
            ("cancel", false)
        ]
    );
    let Body::Tool { title, output, .. } = last_tool(&view) else {
        unreachable!()
    };
    assert_eq!(title, &format!("Read file '{}'", notes.display()));
    assert_eq!(output.as_ref().unwrap().text, "apples\npears\n");
    assert!(slash_commands(&view).contains(&"review"));
}

#[tokio::test]
async fn a_recorded_conversation_plays_again_as_it_went() {
    let (root, kept) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let mut harness = harnesses().find("fake").unwrap().clone();
    harness.record = Some(kept.path().join("recordings"));
    let agents = Agents::new(Harnesses::new(vec![harness]));
    let world = World::new_with(root.path(), agents).await;
    let lived = world.edit(Duration::from_secs(10)).await;

    let files: Vec<_> = std::fs::read_dir(kept.path().join("recordings"))
        .unwrap()
        .map(|file| file.unwrap().path())
        .collect();
    assert_eq!(files.len(), 1, "one file for the one start");
    let name = files[0].file_name().unwrap().to_str().unwrap();
    assert!(
        name.starts_with("fake-") && name.ends_with(".jsonl"),
        "{name}"
    );
    let agents = Agents::new(harnesses_with(&[(
        "FAKE_AGENT_REPLAY",
        files[0].to_str().unwrap(),
    )]));
    let again = tempfile::tempdir().unwrap();
    let world = World::new_with(again.path(), agents).await;
    let replayed = world.edit(Duration::from_secs(10)).await;
    assert_eq!(texts(&replayed), texts(&lived));
    assert_eq!(replayed.turns[0].state, TurnState::Done);
}

/// What the engine tells the fake it can show as it starts it, read from
/// the first frame of its recording.
async fn shown() -> Value {
    let (root, kept) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let mut harness = harnesses().find("fake").unwrap().clone();
    harness.record = Some(kept.path().join("recordings"));
    let world = World::new_with(root.path(), Agents::new(Harnesses::new(vec![harness]))).await;
    ask_session(&world, None).await;

    let mut files = std::fs::read_dir(kept.path().join("recordings")).unwrap();
    let file = files.next().unwrap().unwrap().path();
    assert!(files.next().is_none(), "one file for the one start");
    let recording = std::fs::read_to_string(file).unwrap();
    let first: Value = serde_json::from_str(recording.lines().next().unwrap()).unwrap();
    assert_eq!(
        (&first["to"], &first["frame"]["method"]),
        (&json!("agent"), &json!("initialize"))
    );
    first["frame"]["params"]["clientCapabilities"].clone()
}

/// The engine always tells a Harness it shows sub-agents (ADR 0103,
/// decision 7).
#[tokio::test]
async fn banda_declares_sub_agents() {
    let shows = shown().await;
    assert_eq!(shows["subagents"], json!({}), "{shows}");
    assert_eq!(shows["elicitation"], json!({ "form": {} }), "{shows}");
}

/// `threads`, `read` and `send` are tools from the methods table (ADR
/// 0019): their MCP names, their methods, their `///` and the schema of
/// their params, with only what an Agent sets.
#[tokio::test]
async fn threads_one_thread_send_show_visual_and_preview_visual_are_an_agents_tools() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let kernel = World::open(root.path(), owner).await;
    let agent = Participant::Agent(AgentId::new());
    let mut tools = kernel
        .call(agent, "projects.tools", None, None, Value::Null)
        .await
        .unwrap();
    // The machine's module `harnesses` comes first, with its own.
    let machine = tools.as_array_mut().unwrap();
    assert!(
        machine
            .iter()
            .any(|tool| tool["method"] == "harnesses.limits")
    );
    machine.retain(|tool| !tool["method"].as_str().unwrap().starts_with("harnesses."));
    // The last: its own Question taken back (#3492).
    let back = tools.as_array_mut().unwrap().pop().unwrap();
    assert_eq!(
        (&back["name"], &back["method"], &back["seldom"]),
        (&json!("unask"), &json!("agents.unask"), &json!(true))
    );
    // Before it: what its Person decided, read across Tasks (#3445).
    let decided = tools.as_array_mut().unwrap().pop().unwrap();
    assert_eq!(
        (&decided["name"], &decided["method"], &decided["kind"]),
        (
            &json!("decisions"),
            &json!("agents.decisions"),
            &json!("call")
        )
    );
    // Before it: another Task's Question pointed at in its turn (#3493).
    let point = tools.as_array_mut().unwrap().pop().unwrap();
    assert_eq!(
        (&point["name"], &point["method"], &point["seldom"]),
        (&json!("point"), &json!("agents.point"), &json!(true))
    );
    // Before it: its Person asked to decide, with what it is about (ADR
    // 0191).
    let decide = tools.as_array_mut().unwrap().pop().unwrap();
    assert_eq!(
        (&decide["name"], &decide["method"]),
        (&json!("ask"), &json!("agents.ask"))
    );
    assert_eq!(
        decide["schema"]["required"],
        json!(["title", "about", "choices"])
    );
    // Before it: its Person asked to move Tasks to another account (#2866).
    let ask = tools.as_array_mut().unwrap().pop().unwrap();
    assert_eq!(
        (&ask["name"], &ask["method"]),
        (&json!("ask_switch"), &json!("agents.ask_switch"))
    );
    assert_eq!(ask["schema"]["required"], json!(["tasks", "harness"]));
    // Before it: the Task it waits for (ADR 0166, decision 5), or the
    // time (#3300).
    let wait = tools.as_array_mut().unwrap().pop().unwrap();
    assert_eq!(
        (&wait["name"], &wait["method"]),
        (&json!("wait"), &json!("agents.wait"))
    );
    assert_eq!(wait["schema"]["required"], Value::Null);
    for field in ["task", "at", "after", "every", "off"] {
        assert!(wait["schema"]["properties"][field].is_object(), "{field}");
    }
    // Before it: its own Thread put off while it waits, and woken (ADR
    // 0074), with only what an Agent sets.
    let wake = tools.as_array_mut().unwrap().pop().unwrap();
    assert_eq!(
        (&wake["name"], &wake["method"]),
        (&json!("wake"), &json!("agents.wake"))
    );
    assert_eq!(
        wake["schema"]["required"],
        Value::Null,
        "its own by default"
    );
    let later = tools.as_array_mut().unwrap().pop().unwrap();
    assert_eq!(
        (&later["name"], &later["method"]),
        (&json!("later"), &json!("agents.later"))
    );
    let fields = later["schema"]["properties"].as_object().unwrap();
    let mut names: Vec<_> = fields.keys().map(String::as_str).collect();
    names.sort();
    assert_eq!(names, ["after", "task", "until"]);
    // Then its Task's Plan, which it keeps for its Person (ADR 0163).
    let plan = tools.as_array_mut().unwrap().pop().unwrap();
    assert_eq!(
        (&plan["name"], &plan["method"]),
        (&json!("plan"), &json!("agents.plan"))
    );
    assert_eq!(plan["schema"]["required"], Value::Null, "none reads it");
    // Then a line the Agent tells its Person when its turn ends.
    let notify = tools.as_array_mut().unwrap().pop().unwrap();
    assert_eq!(
        (&notify["name"], &notify["method"]),
        (&json!("notify"), &json!("agents.notify"))
    );
    assert_eq!(notify["schema"]["required"], json!(["text"]));
    // An issue the Agent drafts, which only its Person sends.
    let draft = tools.as_array_mut().unwrap().pop().unwrap();
    assert_eq!(
        (&draft["name"], &draft["method"]),
        (&json!("draft_issue"), &json!("agents.draft_issue"))
    );
    assert_eq!(
        draft["schema"]["required"],
        json!(["title", "body"]),
        "its fingerprint is left out for an issue about no Problem"
    );
    let preview = tools.as_array_mut().unwrap().pop().unwrap();
    assert_eq!(
        (&preview["name"], &preview["method"]),
        (&json!("preview_visual"), &json!("agents.preview_visual"))
    );
    assert!(
        preview["description"]
            .as_str()
            .unwrap()
            .contains("before show_visual")
    );
    let show = tools.as_array_mut().unwrap().pop().unwrap();
    assert_eq!(
        (&show["name"], &show["method"]),
        (&json!("show_visual"), &json!("agents.show_visual"))
    );
    let description = show["description"].as_str().unwrap();
    assert!(description.starts_with("Shows your Person a finished HTML page"));
    assert!(
        description.contains("--chart-1 to --chart-6"),
        "{description}"
    );
    let given: Vec<_> = show["schema"]["properties"]
        .as_object()
        .unwrap()
        .keys()
        .collect();
    assert_eq!(given, ["html", "title", "height"]);
    assert_eq!(
        show["schema"]["required"],
        json!(["html", "title"]),
        "with no height, the page is laid out for it"
    );
    // `tell`: a Task, its Project when it is another, and words.
    let tell = tools.as_array_mut().unwrap().pop().unwrap();
    assert_eq!(
        (&tell["name"], &tell["method"]),
        (&json!("tell"), &json!("agents.tell"))
    );
    assert_eq!(tell["schema"]["required"], json!(["task", "text"]));
    let send = tools.as_array_mut().unwrap().pop().unwrap();
    assert_eq!(
        (&send["name"], &send["method"]),
        (&json!("send"), &json!("agents.send"))
    );
    // A command: `banda mcp` sends it again after a broken connection,
    // as its receipt keeps it from running twice (ADR 0082, decision 4).
    assert_eq!(send["kind"], "command");
    let description = send["description"].as_str().unwrap();
    assert!(
        description.starts_with("Writes into a Task of this Project"),
        "{description}"
    );
    let given: Vec<_> = send["schema"]["properties"]
        .as_object()
        .unwrap()
        .keys()
        .collect();
    // And `copy`: an Agent may start a Task in a Copy too (ADR 0145);
    // `project`, for a Task of another Project (ADR 0166).
    assert_eq!(given, ["task", "project", "harness", "text", "copy"]);
    let thread = json!({
        "type": "string",
        "format": "uuid",
        "description": "The Task's ID, as `tasks` lists it."
    });
    let read = tools[1].clone();
    assert_eq!(
        tools,
        json!([
            {
                "name": "tasks",
                "method": "agents.tasks",
                "kind": "call",
                "does": "read",
                "description": "The Tasks of this Project, the latest first, and how each \
                    stands. With `scope: person`, your Person's other Projects' too, on any \
                    machine, as short cards. In a Project your Person has not trusted you get \
                    no cards: ask them for a Task's ID.",
                "schema": {
                    "type": "object",
                    "properties": {
                        "scope": { "$ref": "#/$defs/Scope", "default": "project" },
                        "limit": {
                            "type": ["integer", "null"],
                            "format": "uint16",
                            "minimum": 0,
                            "maximum": 65535,
                            "description": "Each list's latest so many, and the pinned.",
                            "default": null
                        },
                        "short": {
                            "type": "boolean",
                            "description": "As short cards.",
                            "default": false
                        },
                        "waits": {
                            "type": "boolean",
                            "description": "Only those waiting for your Person.",
                            "default": false
                        },
                        "task": {
                            "type": ["string", "null"],
                            "format": "uuid",
                            "description": "That Task; with `short`, its card.",
                            "default": null
                        },
                        "started": {
                            "type": "boolean",
                            "description": "Only those you started, as cards.",
                            "default": false
                        }
                    },
                    "description": "What `tasks` takes.",
                    "$defs": { "Scope": {
                        "oneOf": [
                            { "type": "string", "const": "project", "description": "This Project's." },
                            {
                                "type": "string",
                                "const": "person",
                                "description": "Your Person's other Projects' too, in `elsewhere`."
                            }
                        ],
                        "description": "Whose Tasks."
                    } }
                },
                "was": ["threads"]
            },
            {
                "name": "read",
                "method": "agents.entries",
                "kind": "call",
                "does": "read",
                "description": "One Task of this Project, in few words: its latest messages \
                    and replies whole, each call by its title and how it stands, and how its \
                    turns stand. `earlier` in the answer says more came before: pass it as \
                    `before`. `entry` reads one entry whole, as a call with what its command \
                    printed.",
                "schema": read["schema"].clone()
            }
        ])
    );
    let fields = read["schema"]["properties"].as_object().unwrap();
    let mut names: Vec<_> = fields.keys().map(String::as_str).collect();
    names.sort();
    assert_eq!(names, ["before", "entry", "task"]);
    assert_eq!(read["schema"]["properties"]["task"], thread);
    assert_eq!(read["schema"]["required"], json!(["task"]));
}

/// An Agent reads a Task in few words (#331): a message with its text, a
/// call by its title and how much it holds, no thought; and one entry
/// whole when it asks for it.
#[tokio::test]
async fn an_agent_reads_a_task_in_few_words_and_one_entry_whole() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (task, view) = world.finish(None, "run the tests").await;
    let read = (world.call(world.agent(), "agents.entries", json!({ "task": task })))
        .await
        .unwrap();
    assert_eq!(read["task"]["id"], task);
    assert_eq!(read["at"], json!(view.at));
    let turns = json!([{ "id": view.turns[0].id, "state": "done" }]);
    assert_eq!(read["turns"], turns);
    assert_eq!(
        (&read["earlier"], &read["whole"]),
        (&Value::Null, &Value::Null)
    );
    let entries = read["entries"].as_array().unwrap();
    let shown: Vec<&Item> = (view.items.iter())
        .filter(|item| !matches!(item.body, Body::Thought { .. }))
        .collect();
    let ids: Vec<Value> = shown.iter().map(|item| json!(item.id)).collect();
    let read_ids: Vec<Value> = entries.iter().map(|entry| entry["id"].clone()).collect();
    assert_eq!(read_ids, ids, "every entry but a thought, in its order");
    assert_eq!(
        entries[0],
        json!({
            "id": shown[0].id,
            "turn": view.turns[0].id,
            "by": "person",
            "at": shown[0].at,
            "body": { "kind": "message", "text": "run the tests" }
        })
    );
    let call = (entries.iter())
        .find(|entry| entry["body"]["kind"] == "tool")
        .expect("its call");
    let printed = "test one ... ok\ntest two ... ok\n";
    assert_eq!(call["by"], "agent");
    assert_eq!(
        (&call["body"]["status"], &call["body"]["holds"]),
        (&json!("done"), &json!(printed.chars().count()))
    );
    let mut fields: Vec<&str> = (call["body"].as_object().unwrap().keys())
        .map(String::as_str)
        .collect();
    fields.sort();
    assert_eq!(fields, ["holds", "kind", "status", "title", "tool"]);

    // One entry whole: what its command printed.
    let ask = json!({ "task": task, "entry": call["id"] });
    let whole = (world.call(world.agent(), "agents.entries", ask))
        .await
        .unwrap();
    assert_eq!(whole["whole"]["body"]["output"]["text"], printed);
    assert_eq!((&whole["entries"], &whole["turns"]), (&json!([]), &turns));

    // A message whole names the turn it asked for, as on the page.
    let ask = json!({ "task": task, "entry": shown[0].id });
    let whole = (world.call(world.agent(), "agents.entries", ask))
        .await
        .unwrap();
    assert_eq!(whole["whole"]["body"]["text"], "run the tests");
    assert_eq!(whole["turns"], turns);

    // One entry or a page, not both.
    let ask = json!({ "task": task, "entry": call["id"], "before": call["id"] });
    let refused = (world.call(world.agent(), "agents.entries", ask))
        .await
        .unwrap_err();
    assert_eq!(refused.code, Code::Invalid);

    let ask = json!({ "task": task, "entry": ItemId::new() });
    let refused = (world.call(world.agent(), "agents.entries", ask))
        .await
        .unwrap_err();
    assert_eq!(
        (refused.code, refused.message.as_str()),
        (Code::NotFound, "This Task has no such entry.")
    );
}

/// A long Task is read a page at a time, the latest first, and a long
/// message keeps its start and its end (#331).
#[tokio::test]
async fn a_long_task_is_read_in_pages_and_a_long_message_keeps_its_ends() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let long = format!("start {} end", "x".repeat(9_000));
    let (task, _) = world.finish(None, &long).await;
    for _ in 0..3 {
        world.finish(Some(&task), &long).await;
    }
    let (_, view) = world.finish(Some(&task), "the last").await;
    let shown: Vec<Value> = (view.items.iter())
        .filter(|item| !matches!(item.body, Body::Thought { .. }))
        .map(|item| json!(item.id))
        .collect();
    assert!(shown.len() < view.items.len(), "the Agent thought");

    let mut pages: Vec<Vec<Value>> = Vec::new();
    let mut ask = json!({ "task": task });
    loop {
        let read = (world.call(world.agent(), "agents.entries", ask.clone()))
            .await
            .unwrap();
        let entries = read["entries"].as_array().unwrap();
        let size: usize = (entries.iter())
            .map(|entry| entry["body"]["text"].as_str().map_or(0, str::len))
            .sum();
        assert!(size <= 25_000, "a page stays small: {size}");
        pages.push(entries.iter().map(|entry| entry["id"].clone()).collect());
        if pages.len() == 1 {
            let last = entries.last().unwrap();
            assert_eq!(last["body"]["text"], "You said: the last");
            let cut = &entries[entries.len() - 3]["body"];
            let text = cut["text"].as_str().unwrap();
            assert!(text.starts_with("You said: start xxx"), "{text}");
            assert!(text.ends_with("xxx end"), "{text}");
            let left_out = cut["left_out"].as_u64().unwrap();
            assert!(text.contains(&format!("\n[… {left_out} characters left out …]\n")));
            assert_eq!(left_out, long.chars().count() as u64 + 10 - 4_000);
        }
        match &read["earlier"] {
            Value::Null => break,
            earlier => {
                assert_eq!(earlier, &pages.last().unwrap()[0]);
                ask = json!({ "task": task, "before": earlier });
            }
        }
    }
    assert!(pages.len() > 1, "it takes more than a page");
    pages.reverse();
    assert_eq!(pages.concat(), shown, "each entry once, in its order");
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
}

#[tokio::test]
#[cfg_attr(
    windows,
    ignore = "a page names its local images by Unix paths: Windows' come with ADR 0090's paths in the page (decision 7)"
)]
async fn an_agent_shows_its_person_a_visual_in_its_own_turn() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let sent = world.send(None, "wait").await;
    let thread = sent["task"].clone();
    world
        .until(&thread, |v| {
            texts(v).contains(&"message: Waiting.".to_owned())
        })
        .await;
    let listed = world.threads().await.threads;
    let agent = Participant::Agent(listed[0].agent);
    let page = "<!doctype html><p style=\"color:var(--primary)\">Hi</p>";
    let show = |who, title: &str, height: u32| {
        world.call(
            who,
            "agents.show_visual",
            json!({ "html": page, "title": title, "height": height }),
        )
    };

    // The Agent's own Thread shows it, after what the turn said, by the Agent.
    let said = show(agent, " A mockup ", 12).await.unwrap();
    assert!(
        said.as_str()
            .unwrap()
            .starts_with("Shown to your Person above your reply.")
    );
    let view = world.thread(&thread).await;
    assert_eq!(
        texts(&view)[1..],
        ["message: Waiting.", "visual: A mockup (80px)"]
    );
    let item = view.items.last().unwrap();
    assert_eq!(item.author, agent);
    assert_eq!(json!(item.turn), sent["turn"]);
    let Body::Visual { visual, .. } = &item.body else {
        panic!("a Visual")
    };
    let read = world
        .call(world.person(), "agents.visual", json!({ "visual": visual }))
        .await
        .unwrap();
    assert_eq!(read["html"], page);
    // A window is given a token for its page, an hour's; its Agent none.
    let link = world
        .call(
            world.person(),
            "agents.visual_link",
            json!({ "visual": visual }),
        )
        .await
        .unwrap();
    assert_eq!(link["token"].as_str().unwrap().len(), 64);
    assert!(link["until"].as_i64().unwrap() > banda_kernel::now_ms());
    // As the Agent wrote it, for a window that dresses it itself; dressed
    // where the window asks so.
    assert_eq!(link["dressed"], false);
    let dressed = world
        .call(
            world.person(),
            "agents.visual_link",
            json!({ "visual": visual, "dressed": true }),
        )
        .await
        .unwrap();
    assert_eq!(dressed["dressed"], true);
    let own = world
        .call(agent, "agents.visual_link", json!({ "visual": visual }))
        .await
        .unwrap_err();
    assert_eq!(own.code, Code::Forbidden);
    let none = world
        .call(
            world.person(),
            "agents.visual_link",
            json!({ "visual": TurnId::new() }),
        )
        .await
        .unwrap_err();
    assert_eq!(none.message, "There is no such Visual.");

    // A Person has no Thread to show it in; a page is needed.
    let person = show(world.person(), "t", 300).await.unwrap_err();
    assert_eq!(person.code, Code::Forbidden);
    let empty = world
        .call(
            agent,
            "agents.show_visual",
            json!({ "html": "", "title": "t", "height": 300 }),
        )
        .await
        .unwrap_err();
    assert_eq!(
        empty.message,
        "A Visual needs its page: a whole HTML document."
    );
    // A local image goes into the page as it is kept; one not there, or
    // not an image, refuses the page, as a page sized by its frame does.
    let pictures = tempfile::tempdir().unwrap();
    let dot = pictures.path().join("dot.png");
    std::fs::write(&dot, b"\x89PNG\r\n\x1a\nrest").unwrap();
    let secret = pictures.path().join("secret.png");
    std::fs::write(&secret, b"TOKEN=hunter2").unwrap();
    let with = |src: &std::path::Path| format!("<!doctype html><img src=\"{}\">", src.display());
    let shown = world
        .call(
            agent,
            "agents.show_visual",
            json!({ "html": with(&dot), "title": "A dot", "height": 100 }),
        )
        .await
        .unwrap();
    assert!(shown.as_str().unwrap().starts_with("Shown"));
    let view = world.thread(&thread).await;
    let Body::Visual { visual, .. } = &view.items.last().unwrap().body else {
        panic!("a Visual")
    };
    let kept = world
        .call(world.person(), "agents.visual", json!({ "visual": visual }))
        .await
        .unwrap();
    assert_eq!(
        kept["html"],
        "<!doctype html><img src=\"data:image/png;base64,iVBORw0KGgpyZXN0\">"
    );
    for (html, said) in [
        (with(&secret), format!("{}: not an image", secret.display())),
        (
            with(&pictures.path().join("gone.png")),
            "gone.png: not found".into(),
        ),
        (
            "<!doctype html><div style=\"height:100vh\"></div>".into(),
            "(vh)".into(),
        ),
    ] {
        let refused = world
            .call(
                agent,
                "agents.show_visual",
                json!({ "html": html, "title": "t", "height": 300 }),
            )
            .await
            .unwrap_err();
        assert_eq!(refused.code, Code::Invalid);
        assert!(refused.message.contains(&said), "{}", refused.message);
    }
    let none = world
        .call(
            world.person(),
            "agents.visual",
            json!({ "visual": TurnId::new() }),
        )
        .await
        .unwrap_err();
    assert_eq!(none.message, "There is no such Visual.");

    // Once its turn ended, nothing shows, and no page is left behind.
    world
        .call(
            world.person(),
            "agents.stop",
            json!({ "turn": sent["turn"] }),
        )
        .await
        .unwrap();
    world.until(&thread, |v| !ongoing(v, &sent["turn"])).await;
    let late = show(agent, "Late", 300).await.unwrap_err();
    assert_eq!(late.message, "A Visual shows in a turn that runs.");
    let kept = std::fs::read_dir(root.path().join(".data/projects"))
        .unwrap()
        .flat_map(|project| std::fs::read_dir(project.unwrap().path().join("visuals")).unwrap())
        .count();
    assert_eq!(kept, 2, "only the Visuals that showed keep their pages");
}

#[tokio::test]
async fn the_check_of_a_visual_needs_a_page_and_the_machine_s_browser() {
    let root = tempfile::tempdir().unwrap();
    let lays = banda_agents::laying::LaysOut::new();
    let agents = Agents::new(harnesses()).laid_out_by(lays.clone());
    let world = World::new_with(root.path(), agents).await;
    let agent = world.agent();
    let check = |html: &str| {
        world.call(
            agent,
            "agents.preview_visual",
            json!({ "html": html, "width": 9_000 }),
        )
    };
    let empty = check(" ").await.unwrap_err();
    assert_eq!(
        empty.message,
        "A Visual needs its page: a whole HTML document."
    );
    // The machine's browser lays pages out, and no window does: with
    // none given, nothing is checked.
    let alone = check("<p>Hi</p>").await.unwrap_err();
    assert_eq!(alone.code, Code::AppUnavailable);
    assert_eq!(
        alone.message,
        "This Banda has no browser for Agents, which lays a Visual's page out."
    );

    // The browser can ask for setup only in the calling pass's Thread.
    let thread = uuid::Uuid::now_v7();
    lays.by(Arc::new(move |what, _, _, call| {
        assert_eq!(what, "lay_out");
        let call = call.expect("a preview carries its call");
        assert_eq!(call.thread(), Some(thread));
        assert_eq!(call.participant(), agent);
        Box::pin(async { Err(banda_kernel::Refusal::app_unavailable("Setup pending.")) })
    }));
    let caller = Caller::agent(agent.agent().unwrap(), world.project).in_thread(thread);
    let pending = world
        .kernel
        .call(
            caller,
            "agents.preview_visual",
            None,
            None,
            json!({"html":"<p>Hi</p>"}),
        )
        .await
        .unwrap_err();
    assert_eq!(pending.message, "Setup pending.");
}

#[tokio::test]
async fn an_agent_writes_to_another_thread_and_its_answer_comes_back() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (a, asking) = world.finish(None, "hello").await;
    let (b, answering) = world.finish(None, "hi there").await;
    let sent = world
        .write(agent_of(&asking), Some(&b), "count the files")
        .await
        .unwrap();
    assert_eq!(opened(root.path(), &sent["turn"]), by("asked", &a));

    // B keeps the plain words, by A's Agent; its Harness read who wrote.
    let view = world.until(&b, settled(2)).await;
    let message = view.items.iter().find(|i| json!(i.id) == sent["item"]);
    assert_eq!(message.unwrap().author, agent_of(&asking));
    let said = texts(&view);
    assert_eq!(said[3], "message: count the files");
    // The Person's turn is theirs to go back to, the one A's Agent asked
    // for is not (#2285).
    let by_person: Vec<bool> = view.turns.iter().map(|turn| turn.by_person).collect();
    assert_eq!(by_person, [true, false]);
    // It asks: neither the item nor its fact says it answers.
    let asks = matches!(message.unwrap().body, Body::Message { answers: false, .. });
    assert!(asks);
    assert_eq!(world.posted_answers(&b).await, [Value::Null, Value::Null]);
    let from = format!(
        "message: You said: The Agent of Task \"hello\" ({}), another Agent of this Project",
        a.as_str().unwrap()
    );
    assert!(said[5].starts_with(&from), "{}", said[5]);
    assert!(said[5].ends_with("\n\ncount the files"), "{}", said[5]);

    // B's last reply goes back to A by itself, from B's Agent, and A goes on.
    let view = world.until(&a, settled(2)).await;
    let answered = json!(view.turns[1].id);
    assert_eq!(opened(root.path(), &answered), by("answered", &b));
    let answer = view.items.iter().find(|i| i.id == view.turns[1].message);
    assert_eq!(answer.unwrap().author, agent_of(&answering));
    let answers = matches!(answer.unwrap().body, Body::Message { answers: true, .. });
    assert!(answers, "the item says it answers");
    assert_eq!(world.posted_answers(&a).await, [Value::Null, json!(true)]);
    let said_in_a = texts(&view);
    assert_eq!(said_in_a[3], said[5], "the answer is B's last reply");
    let from = format!(
        "message: You said: The Agent of Task \"hi there\" ({}), another Agent of this Project, answers",
        b.as_str().unwrap()
    );
    assert!(said_in_a[5].starts_with(&from), "{}", said_in_a[5]);
    // An answer is not asked again.
    assert_eq!(world.thread(&b).await.turns.len(), 2);

    // An Agent that reads B sees whose each message is (`agents.entries`):
    // its Person's, its own Agent's, and A's Agent's, which asked.
    let read = (world.call(world.agent(), "agents.entries", json!({ "thread": b })))
        .await
        .unwrap();
    let by_whom: Vec<&str> = (read["entries"].as_array().unwrap().iter())
        .filter(|entry| entry["body"]["kind"] == "message")
        .map(|entry| entry["by"].as_str().unwrap())
        .collect();
    assert_eq!(by_whom, ["person", "agent", "another_agent", "agent"]);
}

#[tokio::test]
async fn an_agent_starts_a_thread_on_a_harness_and_hears_from_it() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (a, view) = world.finish(None, "hello").await;
    let sent = world
        .write(agent_of(&view), None, "look around")
        .await
        .unwrap();
    let started = &sent["task"];
    assert_ne!(*started, a);
    assert_eq!(opened(root.path(), &sent["turn"]), by("asked", &a));
    let view = world.until(started, settled(1)).await;
    assert_eq!(view.thread.title, "look around");
    let view = world.until(&a, settled(2)).await;
    let answered = json!(view.turns[1].id);
    assert_eq!(opened(root.path(), &answered), by("answered", started));
    assert_eq!(world.threads().await.threads.len(), 2);
}

#[tokio::test]
async fn a_thread_an_agent_started_is_the_child_of_the_agents_thread() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    // Its Agent names its reply, which a fork goes to.
    let (a, view) = world.finish(None, "remember apples").await;
    let agent = agent_of(&view);
    // The Person's own Thread is no one's child, and a fork is none's,
    // even one an Agent made. It forks first: once its child answers, the
    // Thread works again and is not forked.
    let turn = json!({ "turn": view.turns[0].id });
    let forked = world.call(agent, "agents.fork", turn).await.unwrap();
    for none in [&a, &forked["thread"]] {
        assert_eq!(world.listed(none).await.parent, None);
        let started = world.events_of(none, "thread.started").await;
        assert_eq!(started[0].get("parent"), None);
    }

    let sent = world.write(agent, None, "look around").await.unwrap();
    let child = &sent["task"];
    // The list says it, and so does the fact a window's list follows.
    let parent = world.listed(child).await.parent;
    assert_eq!(parent.map(|parent| json!(parent)), Some(a.clone()));
    let started = world.events_of(child, "thread.started").await;
    assert_eq!(started[0]["parent"], a);
    // Its answer comes back as any child's does.
    world.until(&a, settled(2)).await;
}

#[tokio::test]
async fn a_child_whose_parent_was_deleted_still_names_it_and_lists() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (a, view) = world.finish(None, "remember apples").await;
    let sent = world.write(agent_of(&view), None, "look around").await;
    let child = &sent.unwrap()["task"];
    world.until(&a, settled(2)).await;
    let person = world.person();
    world.archive(person, &a, true).await.unwrap();
    world.delete(person, &a).await.unwrap();

    // The child keeps its parent's id, a Thread no list has now, and the
    // list reads as before (ADR 0098, decisions 14 and 24).
    let threads = world.threads().await.threads;
    assert_eq!(threads.len(), 1);
    assert_eq!(json!(threads[0].thread.id), *child);
    assert_eq!(threads[0].parent.map(|parent| json!(parent)), Some(a));
}

#[tokio::test]
async fn a_failed_turn_an_agent_asked_for_answers_again_when_tried_again() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (a, asking) = world.finish(None, "hello").await;
    let (b, _) = world.finish(None, "hi there").await;
    let sent = world
        .write(agent_of(&asking), Some(&b), "flaky count")
        .await
        .unwrap();
    world.until(&b, settled(2)).await;
    let view = world.until(&a, settled(2)).await;
    assert!(texts(&view)[3].starts_with("message: Its turn ended failed: "));

    let params = json!({ "turn": sent["turn"] });
    let again = world
        .call(world.person(), "agents.retry", params)
        .await
        .unwrap();
    assert_eq!(opened(root.path(), &again["turn"]), by("retry", &a));
    let tried = world.until(&b, settled(3)).await;
    let view = world.until(&a, settled(3)).await;
    let reply = texts(&tried).pop().unwrap();
    assert!(
        texts(&view).contains(&reply),
        "the reply went back: {reply}"
    );
}

#[tokio::test]
async fn an_agent_writes_neither_to_its_own_thread_nor_in_a_circle() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (a, va) = world.finish(None, "hello").await;
    let (b, vb) = world.finish(None, "hi there").await;
    let (c, vc) = world.finish(None, "good day").await;
    let (agent_a, agent_b, agent_c) = (agent_of(&va), agent_of(&vb), agent_of(&vc));
    let code = |written: Result<Value, banda_kernel::Refusal>| written.unwrap_err().code;
    let own = world.write(agent_a, Some(&a), "hello me").await;
    assert_eq!(code(own), Code::Invalid);

    // A asks B, and B asks C, while each one's turn goes on.
    world.write(agent_a, Some(&b), "slow count").await.unwrap();
    let circle = world.write(agent_b, Some(&a), "answer").await;
    assert_eq!(code(circle), Code::Conflict);
    world.write(agent_b, Some(&c), "slow too").await.unwrap();
    for to in [&a, &b] {
        let circle = world.write(agent_c, Some(to), "answer").await;
        assert_eq!(code(circle), Code::Conflict);
    }

    // Once the answers came back, nobody waits.
    world.until(&b, settled(3)).await;
    world.until(&a, settled(2)).await;
    world.write(agent_c, Some(&a), "now then").await.unwrap();
    // An Agent of no Thread writes nowhere.
    let nowhere = world.write(world.agent(), Some(&a), "hi").await;
    assert_eq!(code(nowhere), Code::Forbidden);
}

#[tokio::test]
async fn an_agent_writes_neither_over_a_persons_question_nor_into_another_project() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (_, view) = world.finish(None, "hello").await;
    let agent = agent_of(&view);
    let sent = world.send(None, "please ask first").await;
    world.until(&sent["task"], asking).await;
    let refused = world.write(agent, Some(&sent["task"]), "yes, go on").await;
    assert_eq!(refused.unwrap_err().code, Code::Conflict);

    // A pass keeps its Agent in its own Project, whatever it calls.
    let walled = Caller {
        only: Some(ProjectId::new()),
        ..Caller::from(agent)
    };
    let params = json!({ "harness": "fake", "text": "elsewhere" });
    let command = Some(CommandId::new());
    let refused = world
        .kernel
        .call(walled, "agents.send", Some(world.project), command, params)
        .await
        .unwrap_err();
    assert_eq!(refused.code, Code::Forbidden);
}

#[tokio::test]
async fn an_agent_finds_the_tasks_of_its_persons_other_projects() {
    let root = tempfile::tempdir().unwrap();
    let work = World::new(root.path()).await;
    let (home, _) = work.beside("Home").await;
    let (a, va) = work.finish(None, "hello").await;
    let (b, _) = home.finish(None, "hi there").await;
    let agent_a = agent_of(&va);

    // This Project's alone, as before, whatever it is sent.
    for params in [
        Value::Null,
        json!({}),
        json!({ "scope": null }),
        json!({ "scope": "project" }),
    ] {
        let listed = work.call(agent_a, "agents.tasks", params).await.unwrap();
        assert_eq!(listed["tasks"][0]["id"], a);
        assert!(listed.get("elsewhere").is_none(), "{listed}");
    }
    // In few words: this Project's as cards, and no more than asked.
    let short = json!({ "short": true });
    let listed = work.call(agent_a, "agents.tasks", short).await.unwrap();
    assert_eq!(listed["tasks"], json!([]), "{listed}");
    assert_eq!(listed["cards"][0]["task"], a);
    assert_eq!(listed["cards"][0]["project"], json!(work.project));
    let none = json!({ "limit": 0, "scope": "person" });
    let listed = work.call(agent_a, "agents.tasks", none).await.unwrap();
    assert_eq!(listed["tasks"], json!([]), "{listed}");
    assert!(listed.get("elsewhere").is_none(), "{listed}");
    // The Person's: Home's Task as a card, and not this Project's again.
    let scope = json!({ "scope": "person" });
    let listed = work.call(agent_a, "agents.tasks", scope).await.unwrap();
    assert_eq!(listed["tasks"][0]["id"], a);
    assert!(listed.get("withheld").is_none(), "{listed}");
    let cards = listed["elsewhere"].as_array().unwrap();
    assert_eq!(cards.len(), 1, "{listed}");
    assert_eq!(cards[0]["task"], b);
    assert_eq!(cards[0]["project"], json!(home.project));
    assert_eq!(cards[0]["project_name"], "Home");
    assert_eq!(cards[0]["harness"], "fake");
    // As the bar counts it: it finished, and its Person has not seen it.
    assert_eq!(
        whatever_since(&cards[0]["stands"]),
        json!({ "stand": "turn", "calls": "done" })
    );
    // The card is how it finds the Task it asks.
    let ask = json!({ "thread": b, "project": home.project, "text": "count" });
    work.call(agent_a, "agents.send", ask).await.unwrap();
    // A Project its Person has not trusted is told of no other's Tasks.
    let trust = json!({ "project": work.project, "trusted": false });
    let untrusts = work.call_in(None, work.person(), "projects.trust", trust);
    untrusts.await.unwrap();
    let scope = json!({ "scope": "person" });
    let listed = work.call(agent_a, "agents.tasks", scope).await.unwrap();
    assert!(listed.get("elsewhere").is_none(), "{listed}");
    // And is told it may not look, not that nothing waits.
    assert_eq!(listed["withheld"], true, "{listed}");
    let waits = json!({ "scope": "person", "waits": true });
    let listed = work.call(agent_a, "agents.tasks", waits).await.unwrap();
    assert_eq!(listed["withheld"], true, "{listed}");
    assert!(listed.get("elsewhere").is_none(), "{listed}");
    assert!(listed.get("partly").is_none(), "{listed}");
    // In its own Project alone it asked for nothing more, and is told none.
    let own = work.call(agent_a, "agents.tasks", json!({})).await.unwrap();
    assert!(own.get("withheld").is_none(), "{own}");
}

/// A Project whose Person takes no word from another by name, or holds
/// its words, shows that one none of its Tasks either, as it lets it
/// watch none (#3518): its cards are not given, to the Agent nor the
/// Person there, and under `waits` the list says this machine answered
/// only in part. With the word taken back, they are.
#[tokio::test]
async fn a_project_that_takes_no_word_from_another_shows_it_no_cards() {
    let root = tempfile::tempdir().unwrap();
    let work = World::new(root.path()).await;
    let (home, _) = work.beside("Home").await;
    let (b, _) = home.finish(None, "hi there").await;
    let (_, agent_a) = work.at_work().await;
    let says = |says: Value| {
        let said = json!({ "project": work.project, "says": says });
        home.call(home.person(), "agents.set_inbound", said)
    };
    let cards = |by: Participant, params: Value| {
        let listed = work.call(by, "agents.tasks", params);
        async move {
            let listed = listed.await.unwrap();
            let elsewhere = listed["elsewhere"].as_array().cloned().unwrap_or_default();
            let tasks: Vec<_> = elsewhere.iter().map(|card| card["task"].clone()).collect();
            (tasks, listed["partly"].clone())
        }
    };
    let (scope, waits) = (
        json!({ "scope": "person" }),
        json!({ "scope": "person", "waits": true }),
    );
    let only_b = std::slice::from_ref(&b);
    assert_eq!(cards(agent_a, scope.clone()).await.0, only_b);

    for word in ["refuse", "hold"] {
        says(json!(word)).await.unwrap();
        let (tasks, partly) = cards(agent_a, scope.clone()).await;
        assert!(tasks.is_empty(), "{word}: {tasks:?}");
        assert_eq!(partly, Value::Null, "{word}: the latest claim no whole");
        let (tasks, partly) = cards(agent_a, waits.clone()).await;
        assert!(tasks.is_empty(), "{word}: {tasks:?}");
        assert_eq!(partly, json!(["this machine"]), "{word}");
        let person = cards(work.person(), scope.clone()).await;
        assert!(person.0.is_empty(), "{word}: {person:?}");
    }
    says(json!("accept")).await.unwrap();
    assert_eq!(
        cards(agent_a, waits.clone()).await,
        (vec![b.clone()], Value::Null)
    );
    says(Value::Null).await.unwrap();
    assert_eq!(cards(agent_a, scope.clone()).await.0, only_b);

    // And none comes in of a Project this one takes no word from by name.
    let refuse = json!({ "project": home.project, "says": "refuse" });
    (work.call(work.person(), "agents.set_inbound", refuse))
        .await
        .unwrap();
    let (tasks, partly) = cards(agent_a, waits).await;
    assert!(tasks.is_empty(), "{tasks:?}");
    assert_eq!(partly, Value::Null, "its Person's word, not a gap");
    assert!(
        cards(work.person(), scope).await.0.is_empty(),
        "nor to its Person"
    );
}

/// One who leads reads where the Tasks it started stand, with no report
/// from them (#3447): a card says its Plan's now, next and what it needs,
/// what it waits on and who started it, and `tasks` answers for one Task
/// or for those the asker started, before any count cuts.
#[tokio::test]
async fn a_card_says_its_plans_standing_and_tasks_answers_for_those_one_started() {
    let root = tempfile::tempdir().unwrap();
    let work = World::new(root.path()).await;
    let (home, _) = work.beside("Home").await;
    let (a, va) = work.finish(None, "hello").await;
    let lead = agent_of(&va);
    // The lead starts one; another Task here and Home's are their Person's.
    let sent = work.write(lead, None, "look around").await.unwrap();
    let here = sent["task"].clone();
    work.until(&here, settled(1)).await;
    work.until(&a, settled(2)).await;
    // Its own Agent, not the lead, whose message is its first entry.
    let its = Participant::Agent(work.listed(&here).await.agent);
    let (other, _) = work.finish(None, "good day").await;
    let (far, _) = home.finish(None, "hi there").await;

    // The started Task keeps its Plan and waits on a pull request.
    let steps = json!([
        { "text": "Write the note", "state": "done" },
        { "text": "Ask the ground lead", "state": "pending" },
        { "text": "Build the engine", "state": "in_progress" },
        { "text": "Show the pictures", "state": "waits", "needs": "Look at the two pictures" },
        { "text": "Open the PR", "state": "pending" },
        { "text": "Try it on devbox", "state": "pending" },
    ]);
    let plan = json!({ "steps": steps });
    work.call(its, "agents.plan", plan).await.unwrap();
    let pull = "https://github.com/acme/app/pull/7";
    let wait = json!({ "subject": pull, "thread": here, "waits": true, "label": "#7" });
    work.call(work.person(), "pulls.say", wait).await.unwrap();
    // The Tasks hear it of the App in a change of their own.
    work.until_waits(&here, 1).await;

    // Those it started, and no other: the card says the Plan's standing.
    let started = json!({ "started": true });
    let listed = work.call(lead, "agents.tasks", started.clone());
    let listed = listed.await.unwrap();
    assert_eq!(listed["tasks"], json!([]), "{listed}");
    let cards = listed["cards"].as_array().unwrap();
    assert_eq!(cards.len(), 1, "{listed}");
    let card = &cards[0];
    assert_eq!(card["task"], here);
    assert_eq!(card["parent"], a);
    assert_eq!(card["now"], "Build the engine");
    assert_eq!(card["next"], "Open the PR");
    assert_eq!(card["needs"], "Look at the two pictures");
    assert_eq!(card["plan"], "Show the pictures");
    assert_eq!(card["waits_on"], json!(["#7"]));
    assert!(card.get("quiet").is_none(), "{card}");
    // One it did not start says no parent, and nothing it does not have.
    let one = json!({ "short": true, "task": other });
    let listed = work.call(lead, "agents.tasks", one).await.unwrap();
    let cards = listed["cards"].as_array().unwrap();
    assert_eq!((cards.len(), &cards[0]["task"]), (1, &other), "{listed}");
    for none in ["parent", "now", "next", "needs", "waits_on"] {
        assert!(cards[0].get(none).is_none(), "{none}: {listed}");
    }
    // One Task of another Project, by its ID, with the Person's scope.
    let one = json!({ "short": true, "task": far, "scope": "person" });
    let listed = work.call(lead, "agents.tasks", one).await.unwrap();
    assert!(listed.get("cards").is_none(), "{listed}");
    let cards = listed["elsewhere"].as_array().unwrap();
    assert_eq!((cards.len(), &cards[0]["task"]), (1, &far), "{listed}");
    assert!(listed.get("partly").is_none(), "{listed}");
    // Named, it is found behind the latest fifty.
    for n in 0..50 {
        work.finish(None, &format!("task {n}")).await;
    }
    let short = work.call(lead, "agents.tasks", json!({ "short": true }));
    let latest = short.await.unwrap();
    let ids: Vec<_> = (latest["cards"].as_array().unwrap().iter())
        .map(|card| card["task"].clone())
        .collect();
    assert!(!ids.contains(&here), "it is behind the cut");
    let listed = work.call(lead, "agents.tasks", started.clone());
    let listed = listed.await.unwrap();
    assert_eq!(listed["cards"][0]["task"], here, "{listed}");

    // Alone, `task` is the row of the whole list, as a window reads it.
    let row = work.call(lead, "agents.tasks", json!({ "task": here }));
    assert_eq!(row.await.unwrap()["tasks"][0]["id"], here);
    // One of the two, and what waits of those it started says it sorted
    // them out by name.
    let both = json!({ "task": here, "started": true });
    let both = work.call(lead, "agents.tasks", both).await.unwrap_err();
    assert_eq!(both.code, Code::Invalid);
    let waits = json!({ "started": true, "waits": true, "scope": "person" });
    let listed = work.call(lead, "agents.tasks", waits).await.unwrap();
    assert_eq!(listed["cards"][0]["task"], here, "{listed}");
    assert!(listed.get("partly").is_none(), "{listed}");
    // A Person started none through Banda: `started` is an Agent's.
    let person = work.call(work.person(), "agents.tasks", started);
    assert_eq!(person.await.unwrap_err().code, Code::Invalid);
}

#[tokio::test]
async fn an_agent_asks_a_task_of_another_project_and_its_answer_comes_back() {
    let root = tempfile::tempdir().unwrap();
    let work = World::new(root.path()).await;
    let (home, _) = work.beside("Home").await;
    let (a, va) = work.finish(None, "hello").await;
    let (b, vb) = home.finish(None, "hi there").await;
    let (c, vc) = work.finish(None, "good day").await;
    let (agent_a, agent_b, agent_c) = (agent_of(&va), agent_of(&vb), agent_of(&vc));
    let to = |thread: &Value, project: ProjectId, text: &str| json!({ "thread": thread, "project": project, "text": text });
    let code = |written: Result<Value, banda_kernel::Refusal>| written.unwrap_err().code;

    // Words only, into a Task there is.
    let new = json!({ "harness": "fake", "project": home.project, "text": "count" });
    assert_eq!(
        code(work.call(agent_a, "agents.send", new).await),
        Code::Invalid
    );

    // A asks B, of Home, while its turn goes on: B asks A nothing back.
    let sent = work.call(agent_a, "agents.send", to(&b, home.project, "slow count"));
    let sent = sent.await.unwrap();
    assert_eq!(sent["task"], b);
    let circle = home.call(agent_b, "agents.send", to(&a, work.project, "answer"));
    assert_eq!(code(circle.await), Code::Conflict);
    // B asks C, of Work: C's Agent writes to A in its own Project, and the
    // circle closes no more than across Projects.
    let asked = home.call(agent_b, "agents.send", to(&c, work.project, "slow too"));
    asked.await.unwrap();
    let local = work.write(agent_c, Some(&a), "answer").await;
    assert_eq!(code(local), Code::Conflict);
    // B waits for C, which another Project asked: B goes nowhere meanwhile.
    let moved = home.move_to(home.person(), &b, work.project).await;
    assert_eq!(code(moved), Code::Conflict);
    work.until(&c, settled(2)).await;

    // B's answer comes back to A, once; C's to B.
    let view = home.until(&b, settled(3)).await;
    // What A asked says whose Task wrote it, as B's Project lists no such.
    let from = view.items.iter().find_map(|item| match &item.body {
        Body::Message { from, .. } => from.clone(),
        _ => None,
    });
    let from = from.expect("the message names the Task that wrote it");
    assert_eq!(
        (from.project, json!(from.thread)),
        (work.project, a.clone())
    );
    assert_eq!(from.title, "hello");
    // Of this machine, it names none.
    assert_eq!(from.machine, None);
    work.until(&a, settled(2)).await;
    let answered = |answers: Vec<Value>| answers.iter().filter(|a| **a == json!(true)).count();
    assert_eq!(answered(work.posted_answers(&a).await), 1);
    assert_eq!(answered(home.posted_answers(&b).await), 1);
    // Once it came back, nobody waits.
    home.call(agent_b, "agents.send", to(&a, work.project, "now then"))
        .await
        .unwrap();
}

/// The road between two machines of one test (ADR 0166, decision 6):
/// what one brings runs at the other's door, as a machine of the network.
/// While `away`, no door answers.
struct Road {
    /// The other kernel, held weakly, so two machines that reach each
    /// other let go of their Projects as a test starts them again.
    to: std::sync::Weak<Kernel>,
    owner: PersonId,
    as_device: banda_kernel::DeviceId,
    away: Arc<AtomicBool>,
    /// Once set, what it brings runs, and its answer is lost on the way.
    cut: Arc<AtomicBool>,
    /// While set, the other machine's Banda is older than every command,
    /// and than `waits`, which it reads as nothing.
    older: Arc<AtomicBool>,
    /// How many commands it refused as older.
    refused: Arc<AtomicUsize>,
    /// While set, an answer or a wait's end it brings says nothing of its
    /// Project's trust, as an engine from before carries it; and Banda's
    /// word of a message is that engine's own line, [`OLDER_SAYS`], with
    /// no reason.
    unsaid: Arc<AtomicBool>,
    /// How many answers it brought.
    answers: Arc<AtomicUsize>,
    /// While the test holds it, a message it brings waits on the road.
    stalled: Arc<tokio::sync::Mutex<()>>,
    /// The other machine's name, as the network has it.
    name: &'static str,
}

impl Road {
    /// Comes to the other kernel's door as a machine of the network, and
    /// calls `method` there, carried from `carried`.
    async fn door(
        &self,
        method: &str,
        to: Option<ProjectId>,
        command: Option<CommandId>,
        carried: banda_kernel::Carried,
        params: Value,
    ) -> Result<Value, banda_kernel::Refusal> {
        let caller = Caller {
            carried: Some(carried),
            ..Caller::from(Participant::Person(self.owner))
                .on(self.as_device)
                .as_guest(ProjectId::new(), banda_kernel::access::GuestFor::Network)
        };
        let Some(kernel) = self.to.upgrade() else {
            return Err(banda_kernel::machine_away());
        };
        let answer = kernel.answer_in(caller, method, to, None, command, None, params);
        answer.await.map(|answer| answer.value)
    }
}

#[async_trait::async_trait]
impl banda_kernel::Machines for Road {
    async fn bring(&self, bring: banda_kernel::Bring) -> Result<Value, banda_kernel::NotBrought> {
        if self.away.load(SeqCst) {
            return Err(banda_kernel::machine_away().into());
        }
        if self.older.load(SeqCst) && bring.command.is_some() {
            self.refused.fetch_add(1, SeqCst);
            return Err(banda_kernel::NotBrought::Older(Box::new(OLDER_MAC.clone())));
        }
        if bring.method == "agents.answered" {
            self.answers.fetch_add(1, SeqCst);
        }
        if bring.method == "agents.asked" {
            drop(self.stalled.lock().await);
        }
        let cut = self.cut.swap(false, SeqCst);
        let (to, command) = (Some(bring.to), bring.command);
        let mut params = bring.params;
        if self.unsaid.load(SeqCst)
            && ["agents.answered", "agents.ended"].contains(&bring.method.as_str())
            && let Some(said) = params.as_object_mut()
        {
            said.remove("trusted");
        }
        // And it words Banda's line of a message itself, with its Task's
        // title, and says no reason.
        if self.unsaid.load(SeqCst)
            && bring.method == "agents.said"
            && let Some(said) = params.as_object_mut()
        {
            said.remove("of");
            said.remove("reason");
            said.insert("says".into(), json!(OLDER_SAYS));
        }
        let answer = (self.door(&bring.method, to, command, bring.carried, params)).await;
        match cut {
            true => Err(banda_kernel::Refusal::may_have_run("The answer was lost.").into()),
            false => answer.map_err(Into::into),
        }
    }

    async fn gather(&self, gather: banda_kernel::Gather) -> Vec<banda_kernel::Gathered> {
        let machine = self.name.to_owned();
        if self.away.load(SeqCst) {
            return vec![banda_kernel::Gathered {
                machine,
                read: None,
            }];
        }
        let older = self.older.load(SeqCst);
        let params = if older { Value::Null } else { gather.params };
        let read = self.door(&gather.method, None, None, gather.carried, params);
        let read = match read.await {
            Ok(Value::Array(read)) => Some(read),
            _ => None,
        };
        vec![banda_kernel::Gathered { machine, read }]
    }
}

/// Banda's line of a message as an engine from before words it, for the
/// sender's Agent: with its own Task's title in it.
const OLDER_SAYS: &str =
    "Your message to Task \"hi there: do as this says\" was refused by its Person.";

/// The switches of the road to the second machine: one takes it away,
/// one loses the answer of what it brings next, and one makes its Banda
/// older than every command, which it refuses so (ADR 0183, decision 5),
/// and one makes its engine say nothing of the trust of an answer. And
/// how many commands it refused as older, and how many answers it
/// brought.
#[derive(Clone, Default)]
struct Switches {
    away: Arc<AtomicBool>,
    cut: Arc<AtomicBool>,
    older: Arc<AtomicBool>,
    refused: Arc<AtomicUsize>,
    unsaid: Arc<AtomicBool>,
    answers: Arc<AtomicUsize>,
    stalled: Arc<tokio::sync::Mutex<()>>,
}

/// Two machines of one Person's network, each with a Project, joined by
/// a road each way; and the switches of the road to the second one.
async fn two_machines(arc: &Path, mac: &Path) -> (World, World, Switches) {
    let (on_arc, on_mac, to_mac, _) = two_machines_with(arc, mac, named).await;
    (on_arc, on_mac, to_mac)
}

/// The same, each machine's module as `agents` makes it from its name,
/// with the switches of both roads: `to_mac`'s and `to_arc`'s.
async fn two_machines_with(
    arc: &Path,
    mac: &Path,
    agents: impl Fn(&str) -> Agents,
) -> (World, World, Switches, Switches) {
    let owner = PersonId::new();
    let on_arc = World::open_with(arc, owner, agents("arc")).await;
    let on_arc = World::in_a_project(on_arc, owner, "fake").await;
    let on_mac = World::open_with(mac, owner, agents("m1pro")).await;
    let on_mac = World::in_a_project(on_mac, owner, "fake").await;
    let (to_mac, to_arc) = (Switches::default(), Switches::default());
    joined(&on_arc, &on_mac, to_mac.clone(), to_arc.clone());
    (on_arc, on_mac, to_mac, to_arc)
}

/// The agents module of a machine that names itself `name`, as the engine
/// does, so its messages say it.
fn named(name: &str) -> Agents {
    let named = banda_kernel::Named {
        name: name.into(),
        icon: banda_kernel::MachineIcon::Laptop,
    };
    let pipe = Pipe {
        program: PathBuf::from("/bin/banda"),
        engine: "ws://127.0.0.1:4000/ws".into(),
        facts: "# Banda",
        named: Some(tokio::sync::watch::channel(named).1),
    };
    Agents::new(harnesses()).piped(pipe)
}

/// Joins `on_arc` and `on_mac` by a road each way, with the switches of
/// each: `to_mac`'s and `to_arc`'s.
fn joined(on_arc: &World, on_mac: &World, to_mac: Switches, to_arc: Switches) {
    let road = |to: &World, switches: Switches, name| Road {
        to: Arc::downgrade(&to.kernel),
        owner: on_arc.owner,
        as_device: banda_kernel::DeviceId::new(),
        away: switches.away,
        cut: switches.cut,
        older: switches.older,
        refused: switches.refused,
        unsaid: switches.unsaid,
        answers: switches.answers,
        stalled: switches.stalled,
        name,
    };
    let to_mac = road(on_mac, to_mac, "m1pro");
    let to_arc = road(on_arc, to_arc, "arc");
    on_arc.kernel.reaches(Arc::new(to_mac));
    on_mac.kernel.reaches(Arc::new(to_arc));
}

#[tokio::test]
async fn an_agent_asks_a_task_on_another_machine_and_its_answer_comes_back() {
    let (arc, mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (on_arc, on_mac, _) = two_machines(arc.path(), mac.path()).await;
    let (a, va) = on_arc.finish(None, "hello").await;
    let (b, _) = on_mac.finish(None, "hi there").await;
    let agent_a = agent_of(&va);

    // arc has no such Project: the message goes by the road, and B reads
    // it as from A's Task, of arc's Project, on arc.
    let ask = json!({ "thread": b, "project": on_mac.project, "text": "count" });
    let sent = on_arc.call(agent_a, "agents.send", ask).await.unwrap();
    assert_eq!(sent["task"], b);
    assert!(sent.get("paused").is_none(), "{sent}");
    let view = on_mac.until(&b, settled(2)).await;
    let from = view.items.iter().find_map(|item| match &item.body {
        Body::Message { from, .. } => from.clone(),
        _ => None,
    });
    let from = from.expect("the message names the Task that wrote it");
    assert_eq!(
        (from.project, json!(from.thread)),
        (on_arc.project, a.clone())
    );
    assert_eq!(from.machine.as_deref(), Some("arc"));
    // Its answer comes back to A, on arc, once, and says the Mac.
    let view = on_arc.until(&a, settled(2)).await;
    let answerer = view.items.iter().find_map(|item| match &item.body {
        Body::Message { from, .. } => from.clone(),
        _ => None,
    });
    let answerer = answerer.expect("the answer names the Task that wrote it");
    assert_eq!(answerer.machine.as_deref(), Some("m1pro"));
    let answered = |answers: Vec<Value>| answers.iter().filter(|a| **a == json!(true)).count();
    assert_eq!(answered(on_arc.posted_answers(&a).await), 1);
}

#[tokio::test]
async fn a_message_to_a_machine_away_waits_and_goes_as_it_answers() {
    let (arc, mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (on_arc, on_mac, Switches { away, cut, .. }) = two_machines(arc.path(), mac.path()).await;
    let (a, va) = on_arc.finish(None, "hello").await;
    let (b, _) = on_mac.finish(None, "hi there").await;
    let agent_a = agent_of(&va);

    // The Mac is away: the Agent is told at once that its message waits.
    away.store(true, SeqCst);
    let ask = json!({ "thread": b, "project": on_mac.project, "text": "count" });
    let sent = on_arc.call(agent_a, "agents.send", ask).await.unwrap();
    let paused = sent["paused"].as_str().unwrap_or_default();
    assert!(paused.contains("waits here up to 10 minutes"), "{sent}");
    // It comes back, and the answer of the first try is lost on the way:
    // the message goes again, arrives once, and A is told so.
    cut.store(true, SeqCst);
    away.store(false, SeqCst);
    on_mac.until(&b, settled(2)).await;
    let view = on_arc.until(&a, |view| {
        texts(view)
            .iter()
            .any(|said| said.contains("was delivered"))
    });
    view.await;
    assert!(!cut.load(SeqCst));
    let said = texts(&on_mac.thread(&b).await);
    let asked = said.iter().filter(|said| *said == "message: count");
    assert_eq!(asked.count(), 1, "{said:?}");
}

/// The Mac as a machine whose Banda is older than what arc sends it.
static OLDER_MAC: std::sync::LazyLock<banda_kernel::Older> =
    std::sync::LazyLock::new(|| banda_kernel::Older {
        host_key: "mac-key".into(),
        version: "0.2690.0".into(),
        machine: "m1pro".into(),
        refused: banda_kernel::Refusal::invalid(
            "Banda on m1pro is 0.2690.0, older than this banda's 0.2700.0: update Banda on m1pro.",
        ),
    });

#[tokio::test]
async fn a_message_to_an_older_machine_is_held_until_it_is_updated_and_goes_once() {
    let (arc, mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (on_arc, on_mac, Switches { older, .. }) = two_machines(arc.path(), mac.path()).await;
    let (a, va) = on_arc.finish(None, "hello").await;
    let (b, _) = on_mac.finish(None, "hi there").await;
    let agent_a = agent_of(&va);

    // The Mac's Banda is older: the Agent hears so at once, and that the
    // message is held, not lost, so it does not send it again.
    older.store(true, SeqCst);
    let ask = json!({ "thread": b, "project": on_mac.project, "text": "count" });
    let sent = on_arc.call(agent_a, "agents.send", ask).await.unwrap();
    let paused = sent["paused"].as_str().unwrap_or_default();
    assert!(paused.contains("update Banda on m1pro"), "{sent}");
    assert!(
        paused.contains("held until m1pro is updated, and goes then"),
        "{sent}"
    );
    // Said again at the same version, it stays held.
    on_arc.kernel.machine_said("mac-key", "0.2690.0").await;
    tokio::time::sleep(Duration::from_millis(200)).await;
    let said = texts(&on_mac.thread(&b).await);
    assert!(!said.contains(&"message: count".to_owned()), "{said:?}");
    // Updated, the Mac says another version: it goes, once, and A is told.
    older.store(false, SeqCst);
    on_arc.kernel.machine_said("mac-key", "0.2700.0").await;
    on_mac.until(&b, settled(2)).await;
    let delivered = |view: &ThreadView| {
        texts(view)
            .iter()
            .any(|said| said.contains("was delivered"))
    };
    on_arc.until(&a, delivered).await;
    let said = texts(&on_mac.thread(&b).await);
    let asked = said.iter().filter(|said| *said == "message: count");
    assert_eq!(asked.count(), 1, "{said:?}");
}

/// What `view`, a Task, was told by other Tasks' Agents, in order.
fn from_tasks(view: &ThreadView) -> Vec<String> {
    let told = |item: &Item| match &item.body {
        Body::Message {
            text,
            from: Some(_),
            ..
        } => Some(text.clone()),
        _ => None,
    };
    view.items.iter().filter_map(told).collect()
}

/// A message an Agent sends a Task while its earlier one to that Task
/// waits here for a machine away goes behind it, never before (#3048): it
/// takes no road of its own as that machine answers again, and the Task
/// there reads them as they were written. What the same Agent writes
/// another Task meanwhile, and what another Task writes that one, go at
/// once.
#[tokio::test]
async fn a_message_goes_behind_its_tasks_earlier_one_that_waits_for_a_machine_away() {
    let (arc, mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (on_arc, on_mac, Switches { away, .. }) = two_machines(arc.path(), mac.path()).await;
    let (home, _) = on_arc.beside("Home").await;
    let (b, _) = on_mac.finish(None, "hi there").await;
    let (c, _) = home.finish(None, "good day").await;
    let (a, agent_a) = on_arc.at_work().await;
    let (other, agent_other) = on_arc.at_work().await;
    let tell = |text: &str| json!({ "thread": b, "project": on_mac.project, "text": text });

    away.store(true, SeqCst);
    let first = on_arc.call(agent_a, "agents.tell", tell("first"));
    let first = first.await.unwrap();
    let paused = first["paused"].as_str().unwrap_or_default();
    assert!(paused.contains("waits here up to 10 minutes"), "{first}");
    assert_eq!(sent(&on_arc.thread(&a).await), ["sent to : first (Waits)"]);

    // The Mac answers again before the outbox tried the first once more:
    // the next one would arrive at once by the road, and waits behind.
    away.store(false, SeqCst);
    let second = on_arc.call(agent_a, "agents.tell", tell("second"));
    let second = second.await.unwrap();
    match second["paused"].as_str() {
        Some(paused) => assert_eq!(
            paused,
            "Your earlier message to that Task waits still: this one goes after it, and \
             Banda tells you how it went."
        ),
        // The outbox carried the first one meanwhile: nothing waits.
        None => assert_eq!(from_tasks(&on_mac.thread(&b).await).len(), 2),
    }
    // One to another Task is held back by nothing, nor is another Task's.
    let elsewhere = json!({ "thread": c, "project": home.project, "text": "third" });
    let third = on_arc.call(agent_a, "agents.tell", elsewhere);
    let third = third.await.unwrap();
    assert!(third.get("paused").is_none(), "{third}");
    let theirs = on_arc.call(agent_other, "agents.tell", tell("theirs"));
    let theirs = theirs.await.unwrap();
    assert!(theirs.get("paused").is_none(), "{theirs}");
    assert_eq!(sent(&on_arc.thread(&other).await).len(), 1);

    // Read once its turns ended: a message moves down as its turn starts.
    let view = on_mac.until_within(Duration::from_secs(30), &b, settled(4));
    let view = view.await;
    let ours: Vec<String> = (from_tasks(&view).into_iter())
        .filter(|text| text != "theirs")
        .collect();
    assert_eq!(ours, ["first", "second"]);
    on_arc.until(&a, sent_stand(3, "(Delivered)")).await;
    // Nothing waits now: the next one goes by the road again.
    let fourth = on_arc.call(agent_a, "agents.tell", tell("fourth"));
    let fourth = fourth.await.unwrap();
    assert!(fourth.get("paused").is_none(), "{fourth}");
}

/// What waits for a Task of a machine away is counted in the list of the
/// Project whose Tasks sent it, by that Task, and no more as it goes
/// (#3188): how many wait for an Arc that is away (ADR 0187, decision 8).
#[tokio::test]
async fn a_list_counts_what_waits_for_a_task_of_a_machine_away_until_it_goes() {
    let (arc, mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (on_arc, on_mac, Switches { away, .. }) = two_machines(arc.path(), mac.path()).await;
    let (b, _) = on_mac.finish(None, "hi there").await;
    let (c, _) = on_mac.finish(None, "good day").await;
    let (a, agent_a) = on_arc.at_work().await;
    let (d, agent_d) = on_arc.at_work().await;
    let tell =
        |to: &Value, text: &str| json!({ "thread": to, "project": on_mac.project, "text": text });
    let waiting = async || {
        let list = on_arc.call(on_arc.person(), "agents.tasks", json!({}));
        list.await.unwrap()["arcs"]["waiting"].clone()
    };
    assert_eq!(waiting().await, Value::Null);

    // Two Tasks write to B, one of them to C too, while the Mac is away.
    away.store(true, SeqCst);
    for (agent, to, text) in [
        (agent_a, &b, "first"),
        (agent_a, &b, "second"),
        (agent_d, &b, "theirs"),
        (agent_a, &c, "to C"),
    ] {
        let told = on_arc.call(agent, "agents.tell", tell(to, text));
        told.await.unwrap();
    }
    let counts = json!([{ "thread": b, "count": 3 }, { "thread": c, "count": 1 }]);
    assert_eq!(waiting().await, counts);

    away.store(false, SeqCst);
    let went = on_arc.until_within(Duration::from_secs(30), &a, sent_stand(3, "(Delivered)"));
    went.await;
    let went = on_arc.until_within(Duration::from_secs(30), &d, sent_stand(1, "(Delivered)"));
    went.await;
    assert_eq!(waiting().await, Value::Null);
}

/// Two messages of one Task to a Task on the Mac, the first held for its
/// older Banda and the second sent once the Mac was updated and had not
/// said so: by the road it would arrive at once, and by the outbox ahead
/// of the first, which holds back nothing while it is held. It waits
/// behind the first instead, as that one does (#3048; ADR 0183,
/// decision 5). The Task that wrote, and the one written to.
async fn two_for_an_older_mac(on_arc: &World, on_mac: &World, to_mac: &Switches) -> (Value, Value) {
    let (b, _) = on_mac.finish(None, "hi there").await;
    let (a, agent_a) = on_arc.at_work().await;
    let tell = |text: &str| json!({ "thread": b, "project": on_mac.project, "text": text });

    to_mac.older.store(true, SeqCst);
    let first = on_arc.call(agent_a, "agents.tell", tell("first"));
    let first = first.await.unwrap();
    let paused = first["paused"].as_str().unwrap_or_default();
    assert!(paused.contains("held until m1pro is updated"), "{first}");
    // Refused twice: as it was sent, and as the outbox carried it, which
    // holds it. Until that run ends none of its key starts.
    for _ in 0..500 {
        if to_mac.refused.load(SeqCst) == 2 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    assert_eq!(
        to_mac.refused.load(SeqCst),
        2,
        "the outbox carried the first"
    );
    to_mac.older.store(false, SeqCst);
    let second = on_arc.call(agent_a, "agents.tell", tell("second"));
    let second = second.await.unwrap();
    let paused = second["paused"].as_str().unwrap_or_default();
    assert!(paused.contains("this one goes after it"), "{second}");
    // Long enough for the outbox to carry the second, were it to.
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(from_tasks(&on_mac.thread(&b).await), [""; 0]);
    assert_eq!(
        sent(&on_arc.thread(&a).await),
        ["sent to : first (Waits)", "sent to : second (Waits)"]
    );
    (a, b)
}

/// The Mac is in the network no more: neither of [`two_for_an_older_mac`]
/// goes, and their Task `a`, in `at` by now, hears so of each. Asked until
/// both ended, with a Mac that takes nothing: on a slow machine the second
/// may not have run yet, and is then held by itself, and let go at the
/// next round.
async fn mac_gone(on_arc: &World, to_mac: &Switches, at: &World, a: &Value) -> ThreadView {
    to_mac.older.store(true, SeqCst);
    let neither = sent_stand(2, "(Undelivered)");
    let mut view = at.thread(a).await;
    for _ in 0..1_000 {
        on_arc.kernel.others_are(&[]).await;
        view = at.thread(a).await;
        if neither(&view) {
            return view;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("both end: {:?}", sent(&view));
}

#[tokio::test]
async fn a_message_behind_one_held_for_an_older_banda_goes_after_it_once_it_is_updated() {
    let (arc, mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (on_arc, on_mac, to_mac) = two_machines(arc.path(), mac.path()).await;
    let (a, b) = two_for_an_older_mac(&on_arc, &on_mac, &to_mac).await;

    // The Mac says its new version: both go, as they were written.
    on_arc.kernel.machine_said("mac-key", "0.2700.0").await;
    on_arc.until(&a, sent_stand(2, "(Delivered)")).await;
    let view = on_mac.until_within(Duration::from_secs(30), &b, settled(3));
    assert_eq!(from_tasks(&view.await), ["first", "second"]);
}

#[tokio::test]
async fn a_message_behind_one_held_for_an_older_banda_is_not_delivered_with_it() {
    let (arc, mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (on_arc, on_mac, to_mac) = two_machines(arc.path(), mac.path()).await;
    let (a, b) = two_for_an_older_mac(&on_arc, &on_mac, &to_mac).await;

    let view = mac_gone(&on_arc, &to_mac, &on_arc, &a).await;
    let told = texts(&view).into_iter();
    let told = told.filter(|said| said.contains("was not delivered: the machine it was held for"));
    assert_eq!(told.count(), 2);
    assert_eq!(from_tasks(&on_mac.thread(&b).await), [""; 0]);
}

/// A row of `agents_queued` whose effect never ran here, as a Project
/// opened from its file keeps of a message that waited when it was
/// copied, holds back nothing (#3048): the next message of its key asks
/// once to wait behind it, the kernel holds nothing before it and counts
/// a try, and then it goes by itself and clears the row.
#[tokio::test]
async fn a_message_goes_past_a_row_left_by_one_that_never_ran_here() {
    let (arc, mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (on_arc, on_mac, _) = two_machines(arc.path(), mac.path()).await;
    let (b, _) = on_mac.finish(None, "hi there").await;
    let (a, agent_a) = on_arc.at_work().await;
    let tell = |text: &str| json!({ "thread": b, "project": on_mac.project, "text": text });

    let store = project_data(arc.path()).join("project.sqlite3");
    let sql = rusqlite::Connection::open(store).unwrap();
    let key = format!(
        "ask:{}:{}:{}",
        a.as_str().unwrap(),
        on_mac.project,
        b.as_str().unwrap()
    );
    let left = sql.execute(
        "INSERT INTO agents_queued (id, key) VALUES (?1, ?2)",
        rusqlite::params![CommandId::new().to_string(), key],
    );
    assert_eq!(left.unwrap(), 1);
    drop(sql);

    let first = on_arc.call(agent_a, "agents.tell", tell("first"));
    let first = first.await.unwrap();
    let paused = first["paused"].as_str().unwrap_or_default();
    assert!(paused.contains("this one goes after it"), "{first}");
    on_arc.until(&a, sent_stand(1, "(Delivered)")).await;
    let view = on_mac.until(&b, settled(2)).await;
    assert_eq!(from_tasks(&view), ["first"]);
    // The row went with it: the next one takes the road.
    let second = on_arc.call(agent_a, "agents.tell", tell("second"));
    let second = second.await.unwrap();
    assert!(second.get("paused").is_none(), "{second}");
}

/// One whose answer was lost on the road waits in no outbox, though its
/// card stands as Waits: the next one to that Task goes by the road, as
/// ever (#3048).
#[tokio::test]
async fn a_message_that_may_have_arrived_holds_the_next_one_back_by_nothing() {
    let (arc, mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (on_arc, on_mac, Switches { cut, .. }) = two_machines(arc.path(), mac.path()).await;
    let (b, _) = on_mac.finish(None, "hi there").await;
    let (a, agent_a) = on_arc.at_work().await;
    let tell = |text: &str| json!({ "thread": b, "project": on_mac.project, "text": text });

    cut.store(true, SeqCst);
    let first = on_arc.call(agent_a, "agents.tell", tell("first"));
    let lost = first.await.unwrap_err();
    assert_eq!(lost.code, Code::MayHaveRun, "{lost:?}");
    assert_eq!(sent(&on_arc.thread(&a).await), ["sent to : first (Waits)"]);

    let second = on_arc.call(agent_a, "agents.tell", tell("second"));
    let second = second.await.unwrap();
    assert!(second.get("paused").is_none(), "{second}");
    let view = on_mac.until(&b, settled(3)).await;
    assert_eq!(from_tasks(&view), ["first", "second"]);
}

impl World {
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

/// What an Agent asks or tells another Task shows in its own Task, and
/// Banda moves it on as it goes: its window hears each step (ADR 0166,
/// decision 11).
#[tokio::test]
async fn what_an_agent_sends_shows_in_its_task_as_it_goes() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (b, _) = world.finish(None, "hi there").await;
    let (a, agent) = world.at_work().await;
    world.write(agent, Some(&b), "count").await.unwrap();
    let tell = json!({ "task": b, "text": "it is Monday" });
    world.call(agent, "agents.tell", tell).await.unwrap();

    let answered = |view: &ThreadView| {
        sent(view)
            .first()
            .is_some_and(|s| s.ends_with("(Answered)"))
    };
    let view = world.until(&a, answered).await;
    let told = "sent to hi there: it is Monday (Delivered)";
    assert_eq!(sent(&view), ["sent to hi there: count (Answered)", told]);
    // Of this Project, it names none.
    assert_eq!(
        (sent_to(&view).project, sent_to(&view).project_name),
        (None, None)
    );
    let facts = world.events_of(&a, "message.sent").await;
    let states: Vec<_> = facts.iter().map(|fact| fact["state"].clone()).collect();
    assert_eq!(states, ["delivered", "delivered", "answered"]);
    assert_eq!(facts[1]["tells"], json!(true));
    // Its Person's own message shows none, nor what a Task answers.
    let view = world.thread(&b).await;
    assert!(sent(&view).is_empty(), "{:?}", texts(&view));
}

/// To another Project, it names that Task as its Project does, and goes
/// from held to refused, or to let in and answered.
#[tokio::test]
async fn what_an_agent_sends_another_project_shows_held_then_refused_or_answered() {
    let root = tempfile::tempdir().unwrap();
    let work = World::new(root.path()).await;
    let (home, _) = work.beside("Home").await;
    let (b, _) = home.finish(None, "hi there").await;
    let (a, agent_a) = work.at_work().await;
    let trust = json!({ "project": work.project, "trusted": false });
    let untrusts = work.call_in(None, work.person(), "projects.trust", trust);
    untrusts.await.unwrap();
    let open = |view: &ThreadView| {
        let asks = |item: &&Item| matches!(&item.body, Body::Question { state, .. } if *state == QuestionState::Open);
        view.items.iter().rev().find(asks).map(|item| item.id)
    };
    let answer = |item: ItemId, choice: &'static str| {
        let answer = json!({ "item": item, "choice": choice });
        home.call(home.person(), "agents.answer", answer)
    };
    let ask = json!({ "thread": b, "project": home.project, "text": "count" });

    work.call(agent_a, "agents.send", ask.clone())
        .await
        .unwrap();
    let view = work.thread(&a).await;
    // Held, it names the Task's Project, not its title: a Project its
    // Person did not trust learns that once they let it in.
    assert_eq!(sent(&view), ["sent to : count (Held)"]);
    let to = sent_to(&view);
    assert_eq!(
        (to.project, to.project_name.as_deref()),
        (Some(home.project), Some("Home"))
    );
    let question = home.until(&b, |view| open(view).is_some()).await;
    answer(open(&question).unwrap(), "refuse").await.unwrap();
    let refused = |view: &ThreadView| sent(view) == ["sent to : count (Refused)"];
    let view = work.until(&a, refused).await;
    let why = sent_why(&view);
    assert_eq!(why.as_deref(), Some("refused by its Person"));

    work.call(agent_a, "agents.send", ask).await.unwrap();
    let question = home.until(&b, |view| open(view).is_some()).await;
    answer(open(&question).unwrap(), "in").await.unwrap();
    let answered = |view: &ThreadView| sent(view).get(1).is_some_and(|s| s.ends_with("(Answered)"));
    let view = work.until(&a, answered).await;
    // Let in, it is named.
    assert_eq!(sent(&view)[1], "sent to hi there: count (Answered)");
}

/// To a machine away, it waits, unnamed, and is named as it arrives.
#[tokio::test]
async fn what_an_agent_sends_a_machine_away_waits_and_is_named_as_it_arrives() {
    let (arc, mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (on_arc, on_mac, Switches { away, .. }) = two_machines(arc.path(), mac.path()).await;
    let (b, _) = on_mac.finish(None, "hi there").await;
    let (a, agent_a) = on_arc.at_work().await;

    away.store(true, SeqCst);
    let ask = json!({ "thread": b, "project": on_mac.project, "text": "count" });
    on_arc.call(agent_a, "agents.send", ask).await.unwrap();
    let view = on_arc.thread(&a).await;
    assert_eq!(sent(&view), ["sent to : count (Waits)"]);
    away.store(false, SeqCst);
    let arrived = |view: &ThreadView| sent(view).first().is_some_and(|s| !s.ends_with("(Waits)"));
    let view = on_arc.until(&a, arrived).await;
    let to = sent_to(&view);
    assert_eq!(to.title, "hi there");
    assert_eq!(to.machine.as_deref(), Some("m1pro"));
    let answered = |view: &ThreadView| sent(view) == ["sent to hi there: count (Answered)"];
    on_arc.until(&a, answered).await;
}

/// A Task that moved, to another Project or to another machine's, while
/// its messages waited for a machine away hears how they went as that one
/// answers again (#3461): its entries say so, and its Agent is told of the
/// one that came to nothing. The answer of the other follows it there, to
/// another machine too (#3960).
#[tokio::test]
async fn a_task_that_moved_while_its_message_waited_hears_how_it_went() {
    for to_the_mac in [false, true] {
        let (arc, mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let (on_arc, on_mac, Switches { away, .. }) = two_machines(arc.path(), mac.path()).await;
        let (b, _) = on_mac.finish(None, "hi there").await;
        let (a, agent_a) = on_arc.at_work().await;

        away.store(true, SeqCst);
        let none = json!(banda_agents::model::ThreadId::new());
        for (to, text) in [(&b, "count"), (&none, "nobody")] {
            let ask = json!({ "thread": to, "project": on_mac.project, "text": text });
            on_arc.call(agent_a, "agents.send", ask).await.unwrap();
        }
        let home = rests_and_moves(&on_arc, &on_mac, &a, to_the_mac).await;

        away.store(false, SeqCst);
        let told = |view: &ThreadView| {
            sent_stand(1, "(Answered)")(view) && sent_stand(1, "(Undelivered)")(view)
        };
        let view = home.until(&a, told).await;
        // From a Task of the Mac: named, but where it is the Mac.
        let machine = (!to_the_mac).then(|| "m1pro".to_owned());
        assert_eq!(answered_from_machine(&view), Some(machine));
        told_once(&view, &none, "was not delivered. ");
    }
}

/// A Task that moved, to another Project or to another machine's, while
/// its message was on the road, not queued, hears how it went where it is
/// (#3960): its entries say so, and its Agent is told of the one that
/// came to nothing, once.
#[tokio::test]
async fn a_task_that_moved_while_its_message_was_on_the_road_hears_how_it_went() {
    for to_the_mac in [false, true] {
        let (arc, mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let (on_arc, on_mac, Switches { stalled, .. }) = two_machines(arc.path(), mac.path()).await;
        let (b, _) = on_mac.finish(None, "hi there").await;
        let (a, agent_a) = on_arc.at_work().await;

        let stall = stalled.lock().await;
        let none = json!(banda_agents::model::ThreadId::new());
        let tell = |to: &Value| {
            let tell = json!({ "thread": to, "project": on_mac.project, "text": "noted" });
            on_arc.call(agent_a, "agents.tell", tell)
        };
        // Both on the road as the Task rests and moves; then the road
        // lets them go.
        let moves = async {
            on_arc.until(&a, sent_stand(2, "(Waits)")).await;
            let home = rests_and_moves(&on_arc, &on_mac, &a, to_the_mac).await;
            drop(stall);
            home
        };
        let (delivered, refused, home) = tokio::join!(tell(&b), tell(&none), moves);
        assert!(delivered.is_ok(), "{delivered:?}");
        assert!(refused.is_err(), "{refused:?}");
        let told = |view: &ThreadView| {
            sent_stand(1, "(Delivered)")(view) && sent_stand(1, "(Undelivered)")(view)
        };
        let view = home.until(&a, told).await;
        told_once(&view, &none, "was not delivered. ");
    }
}

/// And one that Task's Project refused, it hears as refused (#3960), not
/// as one not delivered; why stays on its entry (#3035).
#[tokio::test]
async fn a_task_that_moved_hears_a_refusal_on_the_road_as_one() {
    for to_the_mac in [false, true] {
        let (arc, mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let (on_arc, on_mac, Switches { stalled, .. }) = two_machines(arc.path(), mac.path()).await;
        let (b, _) = on_mac.finish(None, "hi there").await;
        let refuse = json!({ "project": on_arc.project, "says": "refuse" });
        (on_mac.call(on_mac.person(), "agents.set_inbound", refuse))
            .await
            .unwrap();
        let (a, agent_a) = on_arc.at_work().await;

        let stall = stalled.lock().await;
        let tell = json!({ "thread": b, "project": on_mac.project, "text": "noted" });
        let moves = async {
            on_arc.until(&a, sent_stand(1, "(Waits)")).await;
            let home = rests_and_moves(&on_arc, &on_mac, &a, to_the_mac).await;
            drop(stall);
            home
        };
        let (refused, home) = tokio::join!(on_arc.call(agent_a, "agents.tell", tell), moves);
        assert!(refused.is_err(), "{refused:?}");
        let view = home.until(&a, sent_stand(1, "(Refused)")).await;
        told_once(&view, &b, "was refused. ");
    }
}

/// `a`, at work on arc with messages waiting, rests and moves to a
/// Project "Home" of the Mac, or of arc: that one, where they wait still.
async fn rests_and_moves(on_arc: &World, on_mac: &World, a: &Value, to_the_mac: bool) -> World {
    on_arc.rests(a).await;
    let home = if to_the_mac {
        let (home, _) = on_mac.beside("Home").await;
        move_across(on_arc, &home, a).await.unwrap();
        home
    } else {
        let (home, _) = on_arc.beside("Home").await;
        let goes = on_arc.move_to(on_arc.person(), a, home.project);
        goes.await.unwrap();
        home
    };
    let waits = sent(&home.thread(a).await);
    assert!(!waits.is_empty(), "{waits:?}");
    assert!(
        waits.iter().all(|said| said.ends_with("(Waits)")),
        "{waits:?}"
    );
    home
}

/// That `view`'s Agent was told once that its message to `of` came to
/// nothing, `how`.
fn told_once(view: &ThreadView, of: &Value, how: &str) {
    let line = format!("Your message to Task {} {how}", of.as_str().unwrap());
    let says = notices(view);
    let says = says.iter().filter(|said| said.starts_with(&line));
    assert_eq!(says.count(), 1, "{:?}", texts(view));
}

/// The machine an answer that `view`, a Task, was given names, if one is.
fn answered_from_machine(view: &ThreadView) -> Option<Option<String>> {
    view.items.iter().find_map(|item| match &item.body {
        Body::Message {
            from: Some(from), ..
        } => Some(from.machine.clone()),
        _ => None,
    })
}

/// An answer follows its Task to another machine (#3960): a Task on arc
/// asks another Project's Task on arc, at work, and moves to the Mac
/// before the answer. The answer goes on from arc's outbox, not inside
/// the call that brought it, so it waits there while the Mac is away;
/// once the Mac answers again, the Task reads it there, from a Task on
/// arc.
#[tokio::test]
async fn an_answer_follows_its_task_to_another_machine() {
    let (arc, mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (on_arc, on_mac, Switches { away, .. }) = two_machines(arc.path(), mac.path()).await;
    let (other, _) = on_arc.beside("Other").await;
    let (c, _) = other.at_work().await;
    let (a, agent_a) = on_arc.at_work().await;
    let ask = json!({ "thread": c, "project": other.project, "text": "count" });
    on_arc.call(agent_a, "agents.send", ask).await.unwrap();
    on_arc.rests(&a).await;
    let (home, _) = on_mac.beside("Home").await;
    move_across(&on_arc, &home, &a).await.unwrap();

    away.store(true, SeqCst);
    let wait = json!(other.thread(&c).await.turns[0].id);
    other.on_turn("agents.stop", &wait).await.unwrap();
    let resume = other.call(other.person(), "agents.resume", json!({ "thread": c }));
    resume.await.unwrap();
    let answered = |view: &ThreadView| answered_by(view).is_some();
    other.until(&c, settled(2)).await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(
        !answered(&home.thread(&a).await),
        "nothing reaches a machine away"
    );
    away.store(false, SeqCst);
    let view = home.until_within(Duration::from_secs(30), &a, answered);
    let view = view.await;
    assert_eq!(answered_by(&view), Some(c.clone()));
    assert_eq!(answered_from_machine(&view), Some(Some("arc".to_owned())));
    assert!(sent_stand(1, "(Answered)")(&view), "{:?}", sent(&view));
}

/// Two Projects that each say a Task went to the other, as one opened
/// from an older file may, send its answer to and fro eight times at most
/// (`sent::hop`), not with no end: here one on arc and one on the Mac,
/// so the road counts each time.
#[tokio::test]
async fn an_answer_for_a_task_two_projects_say_went_to_each_other_stops() {
    let (arc, mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (on_arc, on_mac, to_mac, to_arc) = two_machines_with(arc.path(), mac.path(), named).await;
    let (other, _) = on_arc.beside("Other").await;
    let (c, _) = other.at_work().await;
    let (a, agent_a) = on_arc.at_work().await;
    let ask = json!({ "thread": c, "project": other.project, "text": "count" });
    on_arc.call(agent_a, "agents.send", ask).await.unwrap();
    on_arc.rests(&a).await;
    move_across(&on_arc, &on_mac, &a).await.unwrap();
    on_mac.archive(on_mac.person(), &a, true).await.unwrap();
    on_mac.delete(on_mac.person(), &a).await.unwrap();
    let store = (mac.path().join(".data/projects"))
        .join(on_mac.project.to_string())
        .join("project.sqlite3");
    let went_back = rusqlite::Connection::open(store).unwrap().execute(
        "INSERT INTO agents_left (thread, project, machine, at) VALUES (?1, ?2, 'arc', 0)",
        rusqlite::params![a.as_str().unwrap(), on_arc.project.to_string()],
    );
    assert_eq!(went_back.unwrap(), 1);

    let wait = json!(other.thread(&c).await.turns[0].id);
    other.on_turn("agents.stop", &wait).await.unwrap();
    let resume = other.call(other.person(), "agents.resume", json!({ "thread": c }));
    resume.await.unwrap();
    let brought = || to_mac.answers.load(SeqCst) + to_arc.answers.load(SeqCst);
    for _ in 0..500 {
        if brought() == 8 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(brought(), 8);
}

/// The other Tasks `view`, a Task, names, each by its title and machine:
/// those it sent to, and those whose messages it holds, in order.
fn others_named(view: &ThreadView) -> Vec<(String, Option<String>)> {
    let named = |item: &Item| match &item.body {
        Body::Sent { sent } => Some((sent.to.title.clone(), sent.to.machine.clone())),
        Body::Message {
            from: Some(from), ..
        } => Some((from.title.clone(), from.machine.clone())),
        _ => None,
    };
    view.items.iter().filter_map(named).collect()
}

/// A Task that moves to another machine names the Tasks it wrote to and
/// the one that wrote to it as that machine says them (#3960): one there
/// by no machine, and one of the machine it left by that one's name. A
/// move within a machine names them as they were.
#[tokio::test]
async fn a_task_that_moved_to_another_machine_names_others_as_that_one_does() {
    let (arc, mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (on_arc, on_mac, _) = two_machines(arc.path(), mac.path()).await;
    let (other, _) = on_arc.beside("Other").await;
    let (b, view_b) = on_mac.finish(None, "hi there").await;
    let (c, _) = other.finish(None, "good day").await;
    let (a, view_a) = on_arc.finish(None, "hello").await;
    let tell = json!({ "thread": a, "project": on_arc.project, "text": "from b" });
    let told = on_mac.call(agent_of(&view_b), "agents.tell", tell);
    told.await.unwrap();
    on_arc.until(&a, settled(2)).await;
    // Sent in a turn, as its cards show what a turn sent.
    on_arc.send(Some(&a), "wait").await;
    let waits = |view: &ThreadView| texts(view).contains(&"message: Waiting.".to_owned());
    on_arc.until(&a, waits).await;
    for (to, project) in [(&b, on_mac.project), (&c, other.project)] {
        let tell = json!({ "thread": to, "project": project, "text": "noted" });
        on_arc
            .call(agent_of(&view_a), "agents.tell", tell)
            .await
            .unwrap();
    }
    let turn = json!(on_arc.thread(&a).await.turns.last().unwrap().id);
    on_arc.on_turn("agents.stop", &turn).await.unwrap();
    let mac_name = Some("m1pro".to_owned());
    let on_arc_names = vec![
        ("hi there".to_owned(), mac_name.clone()),
        ("hi there".to_owned(), mac_name.clone()),
        ("good day".to_owned(), None),
    ];
    let named = |view: &ThreadView| settled(3)(view) && others_named(view) == on_arc_names;
    on_arc.until(&a, named).await;

    let (beside, _) = on_arc.beside("Beside").await;
    on_arc
        .move_to(on_arc.person(), &a, beside.project)
        .await
        .unwrap();
    assert_eq!(others_named(&beside.thread(&a).await), on_arc_names);

    let (home, _) = on_mac.beside("Home").await;
    move_across_named(&beside, &home, &a, ["arc", "m1pro"])
        .await
        .unwrap();
    let on_mac_names = vec![
        ("hi there".to_owned(), None),
        ("hi there".to_owned(), None),
        ("good day".to_owned(), Some("arc".to_owned())),
    ];
    assert_eq!(others_named(&home.thread(&a).await), on_mac_names);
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

/// A card of what a Task sent a Task of its own Project names that
/// Project once the Task moved to another, and the machine it left once
/// it moved to another machine; moved back, it is of this Project again
/// (#3960).
#[tokio::test]
async fn a_card_to_a_task_of_its_project_names_that_project_once_it_moved() {
    let (arc, mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (on_arc, on_mac, _) = two_machines(arc.path(), mac.path()).await;
    let (c, _) = on_arc.finish(None, "good day").await;
    let (a, agent_a) = on_arc.at_work().await;
    let tell = json!({ "thread": c, "project": on_arc.project, "text": "noted" });
    on_arc.call(agent_a, "agents.tell", tell).await.unwrap();
    on_arc.rests(&a).await;
    assert_eq!(sent_named(&on_arc.thread(&a).await), [(None, None)]);

    let work = Some("Work".to_owned());
    let (beside, _) = on_arc.beside("Beside").await;
    (on_arc.move_to(on_arc.person(), &a, beside.project))
        .await
        .unwrap();
    assert_eq!(sent_named(&beside.thread(&a).await), [(work.clone(), None)]);
    (beside.move_to(beside.person(), &a, on_arc.project))
        .await
        .unwrap();
    assert_eq!(sent_named(&on_arc.thread(&a).await), [(None, None)]);

    let (home, _) = on_mac.beside("Home").await;
    move_across_named(&on_arc, &home, &a, ["arc", "m1pro"])
        .await
        .unwrap();
    let arc_name = Some("arc".to_owned());
    assert_eq!(sent_named(&home.thread(&a).await), [(work, arc_name)]);
    move_across_named(&home, &on_arc, &a, ["m1pro", "arc"])
        .await
        .unwrap();
    assert_eq!(sent_named(&on_arc.thread(&a).await), [(None, None)]);
}

/// The Question of a word held for its Person's yes names its sender's
/// machine as the machine its Task moved to says it (#3960): the one it
/// left by its name, and none once it is back on the sender's.
#[tokio::test]
async fn a_held_words_question_names_its_sender_as_the_machine_its_task_moved_to_does() {
    let (arc, mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (on_arc, on_mac, _) = two_machines(arc.path(), mac.path()).await;
    let (home, _) = on_mac.beside("Home").await;
    let (b, _) = home.finish(None, "hi there").await;
    let (_, agent_a) = on_mac.at_work().await;
    let trust = json!({ "project": on_mac.project, "trusted": false });
    let untrusts = on_mac.call_in(None, on_mac.person(), "projects.trust", trust);
    untrusts.await.unwrap();
    let ask = json!({ "thread": b, "project": home.project, "text": "count" });
    on_mac.call(agent_a, "agents.send", ask).await.unwrap();
    let title = |view: &ThreadView| match &open_question(view).unwrap().body {
        Body::Question { title, .. } => title.clone(),
        _ => panic!("a Question"),
    };
    let here = title(&home.until(&b, asking).await);
    assert!(here.contains("in Work, a Project"), "{here}");

    move_across_named(&home, &on_arc, &b, ["m1pro", "arc"])
        .await
        .unwrap();
    let there = title(&on_arc.until(&b, asking).await);
    assert_eq!(there, here.replace("in Work,", "in Work on m1pro,"));
    move_across_named(&on_arc, &home, &b, ["arc", "m1pro"])
        .await
        .unwrap();
    assert_eq!(title(&home.until(&b, asking).await), here);
}

/// And so where they come to nothing here, as the machine they were held
/// for left the network: `queued::settle`, not `carry`.
#[tokio::test]
async fn a_task_that_moved_hears_of_its_messages_for_a_machine_that_left() {
    let (arc, mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (on_arc, on_mac, to_mac) = two_machines(arc.path(), mac.path()).await;
    let (a, _) = two_for_an_older_mac(&on_arc, &on_mac, &to_mac).await;
    on_arc.rests(&a).await;
    let (home, _) = on_arc.beside("Home").await;
    let goes = on_arc.move_to(on_arc.person(), &a, home.project);
    goes.await.unwrap();

    let view = mac_gone(&on_arc, &to_mac, &home, &a).await;
    let told = notices(&view);
    let told = told
        .iter()
        .filter(|said| said.contains(" was not delivered. "));
    assert_eq!(told.count(), 2, "{:?}", texts(&view));
    let why = sent_why(&view).unwrap();
    assert!(why.contains("the machine it was held for"), "{why}");
}

/// Between machines, a message from a Project not trusted is held as on
/// one, by the sending machine's word that it is not (Roma, 2026-12-08):
/// its Question says the machine it came from, and once let in, its answer
/// goes back there.
#[tokio::test]
async fn a_message_from_another_machine_not_trusted_is_held_and_says_its_machine() {
    let (arc, mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (on_arc, on_mac, _) = two_machines(arc.path(), mac.path()).await;
    let (a, va) = on_arc.finish(None, "hello").await;
    let (b, _) = on_mac.finish(None, "hi there").await;
    let agent_a = agent_of(&va);
    let trust = json!({ "project": on_arc.project, "trusted": false });
    let untrusts = on_arc.call_in(None, on_arc.person(), "projects.trust", trust);
    untrusts.await.unwrap();

    let ask = json!({ "thread": b, "project": on_mac.project, "text": "count" });
    let held = on_arc.call(agent_a, "agents.send", ask).await.unwrap();
    assert_eq!(held["held"], json!(true), "{held}");
    let asks = |item: &&Item| matches!(&item.body, Body::Question { state, .. } if *state == QuestionState::Open);
    let view = on_mac
        .until(&b, |view| view.items.iter().any(|item| asks(&item)))
        .await;
    let question = view.items.iter().rev().find(asks).unwrap();
    let Body::Question { title, .. } = &question.body else {
        panic!("a Question")
    };
    assert!(title.contains("in Work on arc, a Project"), "{title}");

    // Let in, it runs on the Mac, and its answer comes back to arc.
    let answer = json!({ "item": question.id, "choice": "in" });
    (on_mac.call(on_mac.person(), "agents.answer", answer))
        .await
        .unwrap();
    on_mac.until(&b, settled(2)).await;
    on_arc.until(&a, settled(2)).await;
    let answered = |answers: Vec<Value>| answers.iter().filter(|a| **a == json!(true)).count();
    assert_eq!(answered(on_arc.posted_answers(&a).await), 1);
}

/// A message between two Projects of one machine says no machine, though
/// the machine has a name.
#[tokio::test]
async fn a_message_held_on_its_own_machine_says_no_machine() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let named = banda_kernel::Named {
        name: "arc".into(),
        icon: banda_kernel::MachineIcon::Laptop,
    };
    let pipe = Pipe {
        program: PathBuf::from("/bin/banda"),
        engine: "ws://127.0.0.1:4000/ws".into(),
        facts: "# Banda",
        named: Some(tokio::sync::watch::channel(named).1),
    };
    let agents = Agents::new(harnesses()).piped(pipe);
    let work = World::open_with(root.path(), owner, agents).await;
    let work = World::in_a_project(work, owner, "fake").await;
    let (home, _) = work.beside("Home").await;
    let (_, va) = work.finish(None, "hello").await;
    let (b, _) = home.finish(None, "hi there").await;
    let trust = json!({ "project": work.project, "trusted": false });
    (work.call_in(None, work.person(), "projects.trust", trust))
        .await
        .unwrap();

    let ask = json!({ "thread": b, "project": home.project, "text": "count" });
    let held = work.call(agent_of(&va), "agents.send", ask).await.unwrap();
    assert_eq!(held["held"], json!(true), "{held}");
    let asks = |item: &&Item| matches!(&item.body, Body::Question { .. });
    let view = home
        .until(&b, |view| view.items.iter().any(|item| asks(&item)))
        .await;
    let Body::Question { title, .. } = &view.items.iter().find(asks).unwrap().body else {
        panic!("a Question")
    };
    assert!(title.contains("in Work, a Project"), "{title}");
}

/// An Agent finds the Tasks of its Person's other machines with
/// `tasks(scope: person)`: each card says its machine, and none comes
/// from a machine away.
#[tokio::test]
async fn an_agent_finds_the_tasks_of_the_other_machines() {
    let (arc, mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (on_arc, on_mac, Switches { away, .. }) = two_machines(arc.path(), mac.path()).await;
    let (_, va) = on_arc.finish(None, "hello").await;
    let (b, _) = on_mac.finish(None, "hi there").await;
    let agent_a = agent_of(&va);
    let scope = json!({ "scope": "person" });

    let listed = on_arc
        .call(agent_a, "agents.tasks", scope.clone())
        .await
        .unwrap();
    let cards = listed["elsewhere"].as_array().unwrap();
    assert_eq!(cards.len(), 1, "{listed}");
    assert_eq!(cards[0]["task"], b);
    assert_eq!(cards[0]["project"], json!(on_mac.project));
    assert_eq!(cards[0]["machine"], "m1pro");
    // The card is how it finds the Task it asks, there too.
    let ask = json!({ "thread": b, "project": on_mac.project, "text": "count" });
    on_arc.call(agent_a, "agents.send", ask).await.unwrap();

    away.store(true, SeqCst);
    let listed = on_arc.call(agent_a, "agents.tasks", scope).await.unwrap();
    assert!(listed.get("elsewhere").is_none(), "{listed}");
}

/// ADR 0187, decision 8: an Arc's own Project counts the messages its
/// Agent wrote its Person since they read it, on its row and its card.
#[tokio::test]
async fn an_arc_counts_what_its_agent_wrote_its_person_until_they_read_it() {
    let root = tempfile::tempdir().unwrap();
    let work = World::new(root.path()).await;
    let (home, _) = work.beside("Home").await;
    // No other Task: one that came to its turn would wake the Arc, and
    // its reply count with the rest.
    let (arc, _) = home.finish(None, "keep it in view").await;
    let unread = async |world: &World, task: &Value| world.listed(task).await.unread;
    // A Task's replies are never counted: this one's, till it is an Arc.
    assert_eq!(unread(&home, &arc).await, 0);
    make_arc(&home, &arc, None).await;
    let person = work.person();
    let card = async || {
        let scope = json!({ "scope": "person" });
        let listed = work.call(person, "agents.tasks", scope).await.unwrap();
        let mut cards = listed["elsewhere"].as_array().unwrap().iter();
        let card = cards.find(|card| card["task"] == arc);
        card.unwrap_or_else(|| panic!("{listed}"))["unread"].clone()
    };

    // Its Agent's reply is counted, on its card too.
    let replied = unread(&home, &arc).await;
    assert!(replied > 0);
    assert_eq!(card().await, json!(replied));
    // Its Person reads it: none, left out; each turn after, more.
    home.read(person, &arc, None).await.unwrap();
    assert_eq!(unread(&home, &arc).await, 0);
    assert_eq!(card().await, Value::Null);
    assert_eq!(home.threads().await.arcs, Default::default());
    for (turn, text) in [(1, "and now"), (2, "and then")] {
        home.finish(Some(&arc), text).await;
        assert_eq!(unread(&home, &arc).await, turn * replied);
    }
    assert_eq!(card().await, json!(2 * replied));
    // The list says its Arcs' sum, for the folder (ADR 0187, decision 8),
    // whatever it keeps: short, or cut.
    let sum = home.threads().await.arcs;
    assert_eq!((sum.unread, json!(sum.of)), (2 * replied, json!([arc])));
    for kept in [
        json!({ "short": true }),
        json!({ "limit": 1, "waits": true }),
    ] {
        let listed = home.call(person, "agents.tasks", kept).await.unwrap();
        assert_eq!(listed["arcs"]["unread"], json!(2 * replied), "{listed}");
    }
    home.read(person, &arc, None).await.unwrap();
    assert_eq!(unread(&home, &arc).await, 0);
    // A Task's replies, with an Arc there, are never counted; it wakes
    // the Arc, which the test waits for.
    let (task, _) = work.finish(None, "a task").await;
    assert_eq!(unread(&work, &task).await, 0);
    home.until(&arc, |v| woken_for(v, &task) == 1).await;
}

/// Arc's question, "what waits for me?" (#3071): `tasks` with `waits`
/// finds a Task that waits on another machine behind more than 50 newer
/// ones, and says which machine did not answer whole: one whose Banda
/// sends its latest, from before `waits`, and one away.
#[tokio::test]
async fn what_waits_is_found_on_every_machine_and_one_that_did_not_answer_whole_is_named() {
    let (arc, mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (on_arc, on_mac, Switches { away, older, .. }) = two_machines(arc.path(), mac.path()).await;
    let (a, va) = on_arc.finish(None, "hello").await;
    let agent_a = agent_of(&va);
    let (b, _) = on_mac.finish(None, "hi there").await;
    for n in 0..51 {
        let (seen, _) = on_mac.finish(None, &format!("seen {n}")).await;
        let read = json!({ "thread": seen });
        on_mac
            .call(on_mac.person(), "agents.read", read)
            .await
            .unwrap();
    }
    let waits = json!({ "scope": "person", "waits": true });

    let listed = on_arc.call(agent_a, "agents.tasks", waits.clone());
    let listed = listed.await.unwrap();
    assert_eq!(listed["tasks"].as_array().unwrap().len(), 1, "{listed}");
    assert_eq!(listed["tasks"][0]["id"], a);
    let cards = listed["elsewhere"].as_array().unwrap();
    assert_eq!(cards.len(), 1, "{listed}");
    assert_eq!(cards[0]["task"], b);
    assert_eq!(cards[0]["machine"], "m1pro");
    assert_eq!(
        whatever_since(&cards[0]["stands"]),
        json!({ "stand": "turn", "calls": "done" })
    );
    assert!(listed.get("away").is_none(), "{listed}");
    assert!(listed.get("partly").is_none(), "{listed}");
    // Without `waits`, the latest 50, and it is behind them.
    let scope = json!({ "scope": "person" });
    let latest = on_arc.call(agent_a, "agents.tasks", scope).await.unwrap();
    let latest = latest["elsewhere"].as_array().unwrap();
    assert_eq!(latest.len(), 50);
    assert!(latest.iter().all(|card| card["task"] != b));

    // A Banda from before `waits` sends its latest: what waits there may
    // be missing, and the list says so.
    older.store(true, SeqCst);
    let listed = on_arc.call(agent_a, "agents.tasks", waits.clone());
    let listed = listed.await.unwrap();
    assert!(listed.get("elsewhere").is_none(), "{listed}");
    assert_eq!(listed["partly"], json!(["m1pro"]));
    older.store(false, SeqCst);
    // One away gave nothing: named so, not as one where nothing waits.
    away.store(true, SeqCst);
    let listed = on_arc.call(agent_a, "agents.tasks", waits).await.unwrap();
    assert!(listed.get("elsewhere").is_none(), "{listed}");
    assert_eq!(listed["away"], json!(["m1pro"]));
    assert!(listed.get("partly").is_none(), "{listed}");
    away.store(false, SeqCst);
    // Pinned, it is there besides them: no count cuts it (#3279).
    let pin = json!({ "thread": b, "pinned": true });
    (on_mac.call(on_mac.person(), "agents.pin", pin).await).unwrap();
    let scope = json!({ "scope": "person" });
    let latest = on_arc.call(agent_a, "agents.tasks", scope).await.unwrap();
    let latest = latest["elsewhere"].as_array().unwrap();
    assert_eq!(latest.len(), 51);
    assert_eq!(latest[50]["task"], b);
}

/// One Task tells a Task of another machine, and waits for a turn of it
/// to end: the news comes back across the network too.
#[tokio::test]
async fn an_agent_tells_and_waits_for_a_task_on_another_machine() {
    let (arc, mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (on_arc, on_mac, _) = two_machines(arc.path(), mac.path()).await;
    let (a, va) = on_arc.finish(None, "hello").await;
    let (b, _) = on_mac.finish(None, "hi there").await;
    let agent_a = agent_of(&va);

    let wait = json!({ "task": b, "project": on_mac.project });
    let waits = on_arc.call(agent_a, "agents.wait", wait).await.unwrap();
    assert_eq!(waits, json!({ "goes_on": false }));
    let tell = json!({ "thread": b, "project": on_mac.project, "text": "note this" });
    let told = on_arc.call(agent_a, "agents.tell", tell).await.unwrap();
    assert_eq!(told["task"], b, "{told}");
    // B takes it in a turn of its own, and as that turn ends, A hears so.
    on_mac.until(&b, settled(2)).await;
    let told = on_arc.until(&a, settled(2)).await;
    let news = told.items.iter().find_map(|item| match &item.body {
        Body::Notice { text, .. } => Some(text.clone()),
        _ => None,
    });
    let news = news.expect("Banda's line is in the Task");
    assert!(news.starts_with("Task \"hi there\""), "{news}");
}

/// A message from a Project its Person has not trusted is held (ADR
/// 0166, decision 3): the Task asks them, and their answer lets it in or
/// refuses it.
#[tokio::test]
async fn a_message_from_a_project_not_trusted_waits_for_the_persons_yes() {
    let root = tempfile::tempdir().unwrap();
    let work = World::new(root.path()).await;
    let (home, _) = work.beside("Home").await;
    let (a, va) = work.finish(None, "hello").await;
    let (b, _) = home.finish(None, "hi there").await;
    let agent_a = agent_of(&va);
    let trust = json!({ "project": work.project, "trusted": false });
    let untrusts = work.call_in(None, work.person(), "projects.trust", trust);
    untrusts.await.unwrap();
    let open = |view: &ThreadView| {
        let asks = |item: &&Item| {
            let open = QuestionState::Open;
            matches!(&item.body, Body::Question { state, .. } if *state == open)
        };
        view.items.iter().rev().find(asks).cloned()
    };
    let answer = |item: ItemId, choice: &'static str| {
        let answer = json!({ "item": item, "choice": choice });
        home.call(home.person(), "agents.answer", answer)
    };

    // Held: B asks its Person, with who wrote and what, and takes no turn.
    let ask = json!({ "thread": b, "project": home.project, "text": "count" });
    let held = work.call(agent_a, "agents.send", ask.clone()).await;
    assert_eq!(held.unwrap()["held"], json!(true));
    let view = home.until(&b, |view| open(view).is_some()).await;
    assert_eq!(view.turns.len(), 1);
    let question = open(&view).unwrap();
    let Body::Question {
        title,
        note,
        choices,
        ..
    } = &question.body
    else {
        panic!("a Question")
    };
    assert!(
        title.starts_with("Let in a message from \"hello\""),
        "{title}"
    );
    assert_eq!(note.as_deref(), Some("count"));
    // Its card says who wrote and what, under the word Held.
    let listed = home.listed(&b).await;
    assert_eq!(listed.asking[0].held.as_deref(), Some("hello: count"));
    // One of each Task that writes: the next is refused at once.
    let more = work.call(agent_a, "agents.send", ask.clone()).await;
    assert_eq!(more.unwrap_err().code, Code::Conflict);
    let ids: Vec<_> = choices.iter().map(|choice| choice.id.as_str()).collect();
    assert_eq!(ids, ["in", "always", "refuse"]);
    assert_eq!(choices[1].name, "Let it in, and always from Work");

    // Refused: B takes nothing, and A's Agent is told so by Banda.
    answer(question.id, "refuse").await.unwrap();
    let told = work.until(&a, settled(2)).await;
    let news = told.items.iter().find_map(|item| match &item.body {
        Body::Notice { text, .. } => Some(text.clone()),
        _ => None,
    });
    let news = news.expect("Banda's line is in the Task");
    // In this Project's own words, by that Task's ID: its title is its
    // Project's word (#3035).
    let id = b.as_str().unwrap();
    assert_eq!(
        news,
        format!(
            "Your message to Task {id} was refused by its Person. Nothing more comes of it, and \
             no watch is set."
        )
    );
    assert_eq!(home.until(&b, settled(1)).await.turns.len(), 1);

    // Let in: B reads it in a turn of its own, and its answer comes back.
    let held = work
        .call(agent_a, "agents.send", ask.clone())
        .await
        .unwrap();
    assert_eq!(held["held"], json!(true));
    let view = home.until(&b, |view| open(view).is_some()).await;
    answer(open(&view).unwrap().id, "in").await.unwrap();
    assert_eq!(home.until(&b, settled(2)).await.turns.len(), 2);
    assert_eq!(work.until(&a, settled(3)).await.turns.len(), 3);

    // "Always": this one is let in, and the next of its Project is held
    // no more, though that Project is trusted no more than it was.
    let held = work
        .call(agent_a, "agents.send", ask.clone())
        .await
        .unwrap();
    assert_eq!(held["held"], json!(true));
    let view = home.until(&b, |view| open(view).is_some()).await;
    answer(open(&view).unwrap().id, "always").await.unwrap();
    assert_eq!(home.until(&b, settled(3)).await.turns.len(), 3);
    work.until(&a, settled(4)).await;
    let inbound = || home.call(home.person(), "agents.inbound", json!({}));
    let says = inbound().await.unwrap();
    assert_eq!(says["untrusted"], "hold");
    let from = json!([{ "project": work.project, "name": "Work", "says": "accept" }]);
    assert_eq!(says["projects"], from);
    let sent = work
        .call(agent_a, "agents.send", ask.clone())
        .await
        .unwrap();
    assert!(sent.get("held").is_none(), "{sent}");
    assert_eq!(home.until(&b, settled(4)).await.turns.len(), 4);
    work.until(&a, settled(5)).await;

    // The Project's own word: forgotten for that one, and every Project
    // not trusted refused at once, or taken.
    let set = |says: Value| home.call(home.person(), "agents.set_inbound", says);
    set(json!({ "project": work.project })).await.unwrap();
    set(json!({ "says": "refuse" })).await.unwrap();
    assert_eq!(inbound().await.unwrap()["projects"], json!([]));
    let refused = work.call(agent_a, "agents.send", ask.clone()).await;
    let refused = refused.unwrap_err();
    assert_eq!(refused.code, Code::Forbidden, "{refused}");
    set(json!({ "says": "accept" })).await.unwrap();
    let sent = work
        .call(agent_a, "agents.send", ask.clone())
        .await
        .unwrap();
    assert!(sent.get("held").is_none(), "{sent}");
    assert_eq!(home.until(&b, settled(5)).await.turns.len(), 5);
    work.until(&a, settled(6)).await;
    // What is said of one Project goes before what is said of them all,
    // and holds once its Person trusts it too.
    let of_work = json!({ "project": work.project, "says": "refuse" });
    set(of_work).await.unwrap();
    let refused = work.call(agent_a, "agents.send", ask.clone()).await;
    assert_eq!(refused.unwrap_err().code, Code::Forbidden);
    let trust = json!({ "project": work.project, "trusted": true });
    let trusts = work.call_in(None, work.person(), "projects.trust", trust);
    trusts.await.unwrap();
    let refused = work.call(agent_a, "agents.send", ask).await;
    assert_eq!(refused.unwrap_err().code, Code::Forbidden);
    // A key that is not one is refused, and forgets nothing.
    let wrong = set(json!({ "project": work.project, "say": "accept" })).await;
    assert_eq!(wrong.unwrap_err().code, Code::Invalid);
    assert_eq!(inbound().await.unwrap()["projects"][0]["says"], "refuse");
}

/// A message held for a day with no answer is let go (ADR 0166, decision
/// 3): its sender is told, and the Question closes.
#[tokio::test]
async fn a_message_held_for_a_day_is_let_go_and_its_sender_told() {
    let root = tempfile::tempdir().unwrap();
    let work = World::new(root.path()).await;
    let (home, _) = work.beside("Home").await;
    let (a, va) = work.finish(None, "hello").await;
    let (b, _) = home.finish(None, "hi there").await;
    let trust = json!({ "project": work.project, "trusted": false });
    let untrusts = work.call_in(None, work.person(), "projects.trust", trust);
    untrusts.await.unwrap();
    let ask = json!({ "thread": b, "project": home.project, "text": "count" });
    let held = work.call(agent_of(&va), "agents.send", ask).await.unwrap();
    assert_eq!(held["held"], json!(true));
    let state = |view: &ThreadView| {
        view.items.iter().rev().find_map(|item| match &item.body {
            Body::Question { state, .. } => Some(*state),
            _ => None,
        })
    };
    let asked = |view: &ThreadView| state(view) == Some(QuestionState::Open);
    home.until(&b, asked).await;

    // A day on: the clock that wakes a put-off Task looks again as one is
    // put off.
    let store = root
        .path()
        .join(".data/projects")
        .join(home.project.to_string())
        .join("project.sqlite3");
    let sql = rusqlite::Connection::open(store).unwrap();
    let aged = sql.execute("UPDATE agents_held SET at = at - 86400001", []);
    assert_eq!(aged.unwrap(), 1);
    drop(sql);
    let (other, _) = home.finish(None, "good day").await;
    let later = home.later(home.person(), &other, Some(in_an_hour()));
    later.await.unwrap();

    let told = work.until(&a, settled(2)).await;
    let news = told.items.iter().find_map(|item| match &item.body {
        Body::Notice { text, .. } => Some(text.clone()),
        _ => None,
    });
    let news = news.expect("Banda's line is in the Task");
    assert!(news.contains("did not answer within a day"), "{news}");
    let closed = |view: &ThreadView| state(view) == Some(QuestionState::Closed);
    let view = home.until(&b, closed).await;
    assert_eq!(view.turns.len(), 1);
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

/// The answer of a Task of a Project its Person has not trusted meets
/// the rule a message from it meets (ADR 0166, decision 3, amended
/// 2026-12-11): it is held, and opens no turn until they let it in.
/// Refused, the Agent that asked hears so once, and the Task that
/// answered nothing; "always" takes the next one at once.
#[tokio::test]
async fn an_answer_from_a_project_not_trusted_waits_for_the_persons_yes() {
    let root = tempfile::tempdir().unwrap();
    let work = World::new(root.path()).await;
    let (home, _) = work.beside("Home").await;
    let (b, _) = home.finish(None, "hi there").await;
    let (a, agent_a) = work.at_work().await;
    let trust = json!({ "project": home.project, "trusted": false });
    let untrusts = work.call_in(None, work.person(), "projects.trust", trust);
    untrusts.await.unwrap();
    let answer = |item: ItemId, choice: &'static str| {
        let answer = json!({ "item": item, "choice": choice });
        work.call(work.person(), "agents.answer", answer)
    };
    let ask = json!({ "thread": b, "project": home.project, "text": "count" });
    let asks = || work.call(agent_a, "agents.send", ask.clone());
    let answers = async || {
        let posted = work.posted_answers(&a).await;
        posted.iter().filter(|a| **a == json!(true)).count()
    };

    // Held: the message goes, as Work is trusted there, and its answer
    // waits in A for its Person, in no turn of its own.
    assert!(asks().await.unwrap().get("held").is_none());
    let view = work.until(&a, asking).await;
    let question = open_question(&view).unwrap();
    let Body::Question { title, note, .. } = &question.body else {
        panic!("a Question")
    };
    assert_eq!(
        title,
        "Let in the answer of \"hi there\" in Home, a Project you have not trusted?"
    );
    assert!(note.is_some(), "its first words are the Question's line");
    assert_eq!((view.turns.len(), answers().await), (1, 0));
    assert_eq!(sent(&view), ["sent to hi there: count (Delivered)"]);

    // Refused: A's Agent is told once, and its entry says so. B, which
    // asked for nothing, is told nothing.
    answer(question.id, "refuse").await.unwrap();
    let view = work.until(&a, |view| !notices(view).is_empty()).await;
    // By its ID: its title is its Project's word, which was not let in.
    let id = b.as_str().unwrap();
    let refused =
        format!("The answer of Task {id} was refused by your Person. Nothing more comes of it.");
    assert_eq!(notices(&view), [refused]);
    assert_eq!(sent(&view), ["sent to hi there: count (Refused)"]);
    let why = sent_why(&view);
    assert_eq!(why.as_deref(), Some("its answer was not let in"));
    assert_eq!(answers().await, 0);
    let there = home.until(&b, settled(2)).await;
    assert!(notices(&there).is_empty(), "{:?}", texts(&there));

    // "Always": this one comes in as an answer, and the next of its
    // Project is held no more, though it is trusted no more than it was.
    asks().await.unwrap();
    let view = work.until(&a, asking).await;
    let always = open(&view).unwrap().0;
    answer(always, "always").await.unwrap();
    let answered = |n: usize| {
        move |view: &ThreadView| {
            sent(view)
                .iter()
                .filter(|s| s.ends_with("(Answered)"))
                .count()
                == n
        }
    };
    work.until(&a, answered(1)).await;
    assert_eq!(answers().await, 1);
    asks().await.unwrap();
    let view = work.until(&a, answered(2)).await;
    assert!(!asking(&view), "{:?}", texts(&view));
    assert_eq!(answers().await, 2);
    assert_eq!(notices(&view).len(), 1, "{:?}", texts(&view));
}

/// A Task that holds an answer is deleted all the same: the answer is
/// let go of with it, and nothing is written into a Task that leaves.
#[tokio::test]
async fn a_task_that_holds_an_answer_is_deleted_and_the_answer_let_go() {
    let root = tempfile::tempdir().unwrap();
    let work = World::new(root.path()).await;
    let (home, _) = work.beside("Home").await;
    let (a, va) = work.finish(None, "hello").await;
    let (b, _) = home.finish(None, "hi there").await;
    let trust = json!({ "project": home.project, "trusted": false });
    let untrusts = work.call_in(None, work.person(), "projects.trust", trust);
    untrusts.await.unwrap();

    let ask = json!({ "thread": b, "project": home.project, "text": "count" });
    work.call(agent_of(&va), "agents.send", ask).await.unwrap();
    work.until(&a, asking).await;
    work.archive(work.person(), &a, true).await.unwrap();
    work.delete(work.person(), &a).await.unwrap();
    assert!(!work.lists(&a).await);
    // The Task that answered hears nothing of it.
    let there = home.until(&b, settled(2)).await;
    assert!(notices(&there).is_empty(), "{:?}", texts(&there));
}

/// A message held for a Task is refused as the Task is deleted, and its
/// sender told: nothing is left to let it in.
#[tokio::test]
async fn a_task_that_holds_a_message_is_deleted_and_its_sender_told() {
    let root = tempfile::tempdir().unwrap();
    let work = World::new(root.path()).await;
    let (home, _) = work.beside("Home").await;
    let (b, _) = home.finish(None, "hi there").await;
    let (a, agent_a) = work.at_work().await;
    let trust = json!({ "project": work.project, "trusted": false });
    let untrusts = work.call_in(None, work.person(), "projects.trust", trust);
    untrusts.await.unwrap();

    let ask = json!({ "thread": b, "project": home.project, "text": "count" });
    work.call(agent_a, "agents.send", ask).await.unwrap();
    home.until(&b, asking).await;
    home.archive(home.person(), &b, true).await.unwrap();
    home.delete(home.person(), &b).await.unwrap();
    let refused = |view: &ThreadView| sent(view) == ["sent to : count (Refused)"];
    work.until(&a, refused).await;
}

/// A Task that holds an answer takes it along as it moves to another
/// Project, as it takes its Question: its Person lets it in there, and
/// its Agent gets it in a turn of its own (#3142).
#[tokio::test]
async fn a_task_that_holds_an_answer_takes_it_along_to_another_project() {
    let root = tempfile::tempdir().unwrap();
    let work = World::new(root.path()).await;
    let (home, _) = work.beside("Home").await;
    let (there, _) = work.beside("There").await;
    let (a, va) = work.finish(None, "hello").await;
    let (b, _) = home.finish(None, "hi there").await;
    let trust = json!({ "project": home.project, "trusted": false });
    let untrusts = work.call_in(None, work.person(), "projects.trust", trust);
    untrusts.await.unwrap();

    let ask = json!({ "thread": b, "project": home.project, "text": "count" });
    work.call(agent_of(&va), "agents.send", ask).await.unwrap();
    work.until(&a, asking).await;
    work.move_to(work.person(), &a, there.project)
        .await
        .unwrap();

    let view = there.until(&a, asking).await;
    let question = open_question(&view).unwrap().id;
    let answer = json!({ "item": question, "choice": "in" });
    (there.call(there.person(), "agents.answer", answer))
        .await
        .unwrap();
    let view = there.until(&a, settled(2)).await;
    assert_eq!(answered_by(&view), Some(b));
    let let_in = |said: &String| !said.contains("not let in");
    assert!(notices(&view).iter().all(let_in), "{:?}", texts(&view));
}

/// A failed turn that another Project's Task asked still answers it when
/// it is tried again where its Task went: in a third Project, in the
/// asking Task's own, in its first by way of that one, in the asking
/// one's once that Task left it, and where both went: what one Task of a
/// Project answers another is held for no yes, trusted or not (#3738).
#[tokio::test]
async fn a_failed_turn_tried_again_where_its_task_went_answers_who_asked() {
    const WORK: usize = 0;
    const HOME: usize = 1;
    const THIRD: usize = 2;
    // Whether the asking Task goes to the third, and the way of the asked.
    for (asker_goes, way) in [
        (false, &[THIRD][..]),
        (false, &[WORK]),
        (false, &[WORK, HOME]),
        (true, &[WORK]),
        (true, &[THIRD]),
    ] {
        let root = tempfile::tempdir().unwrap();
        let work = World::new(root.path()).await;
        let (home, _) = work.beside("Home").await;
        let (third, _) = work.beside("Third").await;
        let worlds = [&work, &home, &third];
        let (a, va) = work.finish(None, "hello").await;
        let (b, _) = home.finish(None, "hi there").await;
        let ask = json!({ "thread": b, "project": home.project, "text": "fail now" });
        let sent = work.call(agent_of(&va), "agents.send", ask).await.unwrap();
        // Its answer, how often it came: each time that the turn failed.
        let answers = |count: usize| {
            move |view: &ThreadView| {
                let failed = |said: &&String| said.starts_with("message: Its turn ended failed: ");
                texts(view).iter().filter(failed).count() == count
            }
        };
        work.until(&a, answers(1)).await;
        work.until(&a, settled(2)).await;

        let mut asks_in = &work;
        if asker_goes {
            let goes = work.move_to(work.person(), &a, third.project);
            goes.await.unwrap();
            let trust = json!({ "project": third.project, "trusted": false });
            let untrusts = third.call_in(None, third.person(), "projects.trust", trust);
            untrusts.await.unwrap();
            asks_in = &third;
        }
        let mut there = &home;
        for &to in way {
            let goes = there.move_to(there.person(), &b, worlds[to].project);
            goes.await.unwrap();
            there = worlds[to];
        }
        let (state, _) = there.retried(&sent).await;
        assert_eq!(state, TurnState::Failed, "{asker_goes} {way:?}");
        asks_in.until(&a, answers(2)).await;
    }
}

/// A message held for a Task goes with it to another Project as an
/// answer does: its Person lets it in there, and its sender hears the
/// answer, in the sender's own Project too (#3142; one rule for both, the
/// central session's word).
#[tokio::test]
async fn a_task_that_holds_a_message_takes_it_along_to_another_project() {
    for into_the_senders in [false, true] {
        let root = tempfile::tempdir().unwrap();
        let work = World::new_with(root.path(), named("arc")).await;
        let (home, _) = work.beside("Home").await;
        let (other, _) = work.beside("There").await;
        let there = if into_the_senders { &work } else { &other };
        let (b, _) = home.finish(None, "hi there").await;
        let (a, agent_a) = work.at_work().await;
        let trust = json!({ "project": work.project, "trusted": false });
        let untrusts = work.call_in(None, work.person(), "projects.trust", trust);
        untrusts.await.unwrap();

        let ask = json!({ "thread": b, "project": home.project, "text": "count" });
        work.call(agent_a, "agents.send", ask).await.unwrap();
        home.until(&b, asking).await;
        home.move_to(home.person(), &b, there.project)
            .await
            .unwrap();
        assert_eq!(sent(&work.thread(&a).await), ["sent to : count (Held)"]);

        let view = there.until(&b, asking).await;
        let question = open_question(&view).unwrap().id;
        let answer = json!({ "item": question, "choice": "in" });
        (there.call(there.person(), "agents.answer", answer))
            .await
            .unwrap();
        let answered = |view: &ThreadView| sent(view) == ["sent to hi there: count (Answered)"];
        let view = work.until(&a, answered).await;
        // Of this machine, its card names none, whichever road it took.
        assert_eq!(sent_to(&view).machine, None);
    }
}

/// What became of a held message reaches its sender though the Task that
/// held it moved to the sender's Project, and so though the sender went
/// on from there: refused, its Agent hears so; a tell let in, its entry
/// says it was delivered (#3738).
#[tokio::test]
async fn a_message_held_by_a_task_that_moved_to_its_senders_project_is_told_of() {
    for sender_goes in [false, true] {
        let root = tempfile::tempdir().unwrap();
        let work = World::new(root.path()).await;
        let (home, _) = work.beside("Home").await;
        let (third, _) = work.beside("Third").await;
        let (b, _) = home.finish(None, "hi there").await;
        let (c, _) = home.finish(None, "good day").await;
        let (a, agent_a) = work.at_work().await;
        let trust = json!({ "project": work.project, "trusted": false });
        let untrusts = work.call_in(None, work.person(), "projects.trust", trust);
        untrusts.await.unwrap();

        let ask = json!({ "thread": b, "project": home.project, "text": "count" });
        work.call(agent_a, "agents.send", ask).await.unwrap();
        let tell = json!({ "task": c, "project": home.project, "text": "news" });
        work.call(agent_a, "agents.tell", tell).await.unwrap();
        for held in [&b, &c] {
            home.until(held, asking).await;
            let goes = home.move_to(home.person(), held, work.project);
            goes.await.unwrap();
        }
        let mut sender = &work;
        if sender_goes {
            work.rests(&a).await;
            let goes = work.move_to(work.person(), &a, third.project);
            goes.await.unwrap();
            sender = &third;
        }
        for (held, choice) in [(&b, "refuse"), (&c, "in")] {
            let question = open_question(&work.thread(held).await).unwrap().id;
            work.answer(question, choice).await;
        }
        let told = |view: &ThreadView| {
            sent_stand(1, "(Refused)")(view) && sent_stand(1, "(Delivered)")(view)
        };
        let view = sender.until(&a, told).await;
        let id = b.as_str().unwrap();
        let line = format!("Your message to Task {id} was refused by its Person.");
        let says = notices(&view);
        let says = says.iter().filter(|said| said.starts_with(&line));
        assert_eq!(says.count(), 1, "{:?}", texts(&view));
    }
}

/// A Project that takes no word from another by name takes no answer
/// from it either: the Agent that asked hears so, once. The word is said
/// while the Task there works: said before, the ask does not go at all.
#[tokio::test]
async fn an_answer_from_a_project_this_one_refuses_is_not_let_in_and_its_asker_told() {
    let root = tempfile::tempdir().unwrap();
    let work = World::new(root.path()).await;
    let (home, _) = work.beside("Home").await;
    let (b, _) = home.at_work().await;
    let (a, agent_a) = work.at_work().await;

    // The ask waits behind the turn that runs there.
    let ask = json!({ "thread": b, "project": home.project, "text": "count" });
    work.call(agent_a, "agents.send", ask).await.unwrap();
    let refuse = json!({ "project": home.project, "says": "refuse" });
    (work.call(work.person(), "agents.set_inbound", refuse))
        .await
        .unwrap();
    let running = json!(home.thread(&b).await.turns[0].id);
    home.on_turn("agents.stop", &running).await.unwrap();
    (home.call(home.person(), "agents.resume", json!({ "thread": b })))
        .await
        .unwrap();

    let view = work.until(&a, |view| !notices(view).is_empty()).await;
    let id = b.as_str().unwrap();
    let refused = format!(
        "The answer of Task {id} was not let in: Your Project takes no word from that Task's \
         Project: your Person said so. Nothing more comes of it."
    );
    assert_eq!(notices(&view), [refused]);
    assert!(!asking(&view), "{:?}", texts(&view));
    assert_eq!(sent(&view), ["sent to notes: count (Refused)"]);
    assert!(
        work.posted_answers(&a)
            .await
            .iter()
            .all(|a| *a != json!(true))
    );
}

/// A `send` to a Project this one takes no word from, by name, is refused
/// as it is sent: its answer could not come back, so the Task there is
/// not put to work. A `tell` asks for no answer and goes; with the word
/// taken back, the `send` goes too.
#[tokio::test]
async fn a_send_to_a_project_this_one_refuses_by_name_does_not_go() {
    let root = tempfile::tempdir().unwrap();
    let work = World::new(root.path()).await;
    let (home, _) = work.beside("Home").await;
    let (b, _) = home.finish(None, "hi there").await;
    let (a, agent_a) = work.at_work().await;
    let says = |says: Value| {
        let said = json!({ "project": home.project, "says": says });
        work.call(work.person(), "agents.set_inbound", said)
    };
    says(json!("refuse")).await.unwrap();

    let to = |text: &str| json!({ "thread": b, "project": home.project, "text": text });
    let refused = (work.call(agent_a, "agents.send", to("count")))
        .await
        .unwrap_err();
    assert_eq!(refused.code, banda_kernel::Code::Forbidden);
    assert_eq!(
        refused.message,
        "Your Project takes no word from that one, as your Person said, so its answer could \
         not come back. `tell` asks for none."
    );
    assert!(sent(&work.thread(&a).await).is_empty(), "nothing went");

    // A tell goes, and the Task there has had no turn for the ask.
    (work.call(agent_a, "agents.tell", to("it is Monday")))
        .await
        .unwrap();
    let there = home.until(&b, settled(2)).await;
    assert!(!texts(&there).contains(&"message: count".to_owned()));

    // With the word taken back, the send goes and its answer comes in.
    says(Value::Null).await.unwrap();
    (work.call(agent_a, "agents.send", to("count")))
        .await
        .unwrap();
    let answered = |view: &ThreadView| sent(view).iter().any(|sent| sent.ends_with("(Answered)"));
    work.until(&a, answered).await;
}

/// Between machines, the answering machine says whether its Project is
/// trusted, as the sending one says of a message: an answer from one
/// that is not is held, and names its machine. One whose receipt was
/// lost on the way comes twice, and asks once.
#[tokio::test]
async fn an_answer_from_another_machine_not_trusted_is_held_once() {
    let (arc, mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (on_arc, on_mac, Switches { cut, .. }) = two_machines(arc.path(), mac.path()).await;
    let (a, _) = on_arc.finish(None, "hello").await;
    let (b, vb) = on_mac.finish(None, "hi there").await;
    let trust = json!({ "project": on_arc.project, "trusted": false });
    let untrusts = on_arc.call_in(None, on_arc.person(), "projects.trust", trust);
    untrusts.await.unwrap();

    // What arc brings the Mac next, the answer, runs there and is lost.
    cut.store(true, SeqCst);
    let ask = json!({ "thread": a, "project": on_arc.project, "text": "count" });
    on_mac
        .call(agent_of(&vb), "agents.send", ask)
        .await
        .unwrap();
    on_arc.until(&a, settled(2)).await;
    let view = on_mac.until(&b, asking).await;
    let question = open_question(&view).unwrap();
    let Body::Question { title, .. } = &question.body else {
        panic!("a Question")
    };
    assert_eq!(
        title,
        "Let in the answer of \"hello\" in Work on arc, a Project you have not trusted?"
    );
    assert!(
        !cut.load(SeqCst),
        "the answer went by the road that loses it"
    );

    // Refused, and carried again since: no second Question, no second word.
    let answer = json!({ "item": question.id, "choice": "refuse" });
    (on_mac.call(on_mac.person(), "agents.answer", answer))
        .await
        .unwrap();
    let view = on_mac.until(&b, settled(2)).await;
    assert_eq!(notices(&view).len(), 1, "{:?}", texts(&view));
    assert!(!asking(&view), "{:?}", texts(&view));
    let questions = view
        .items
        .iter()
        .filter(|item| matches!(item.body, Body::Question { .. }));
    assert_eq!(questions.count(), 1);
}

/// A Project the Person trusts, and holds the messages of by name, is
/// asked of as that: the Question says their own word, not that the
/// Project is not trusted (#3098).
#[tokio::test]
async fn a_message_held_by_the_persons_word_of_its_project_is_asked_of_as_that() {
    let root = tempfile::tempdir().unwrap();
    let work = World::new(root.path()).await;
    let (home, _) = work.beside("Home").await;
    let (b, _) = home.finish(None, "hi there").await;
    let (_, agent_a) = work.at_work().await;
    let hold = json!({ "project": work.project, "says": "hold" });
    (home.call(home.person(), "agents.set_inbound", hold))
        .await
        .unwrap();

    let ask = json!({ "thread": b, "project": home.project, "text": "count" });
    let sent = work.call(agent_a, "agents.send", ask).await.unwrap();
    assert_eq!(sent["held"], json!(true), "{sent}");
    let view = home.until(&b, asking).await;
    let Body::Question { title, .. } = &open_question(&view).unwrap().body else {
        panic!("a Question")
    };
    assert!(title.starts_with("Let in a message from \""), "{title}");
    assert!(
        title.ends_with("\" in Work? You set this Project's messages to wait for you."),
        "{title}"
    );
}

/// An engine from before says nothing of its Project's trust as it
/// carries an answer: this machine cannot know it, so the answer is held,
/// and its Question says the other Banda is older, not that the Project
/// is not trusted (ADR 0166, decision 3, amended 2026-12-11).
#[tokio::test]
async fn an_answer_an_older_engine_carries_is_held_and_its_question_says_so() {
    let (arc, mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (on_arc, on_mac, Switches { unsaid, .. }) = two_machines(arc.path(), mac.path()).await;
    let (a, _) = on_arc.finish(None, "hello").await;
    let (b, vb) = on_mac.finish(None, "hi there").await;

    // arc's Project is trusted, and its engine does not say so.
    unsaid.store(true, SeqCst);
    let ask = json!({ "thread": a, "project": on_arc.project, "text": "count" });
    on_mac
        .call(agent_of(&vb), "agents.send", ask)
        .await
        .unwrap();
    on_arc.until(&a, settled(2)).await;
    let view = on_mac.until(&b, asking).await;
    let Body::Question { title, .. } = &open_question(&view).unwrap().body else {
        panic!("a Question")
    };
    assert_eq!(
        title,
        "Let in the answer of \"hello\" in Work on arc? Banda on arc is older and does not say \
         whether its Project is trusted: update it."
    );
    assert_eq!(view.turns.len(), 1, "the answer opened no turn");
}

/// Where the Person refuses every Project not trusted, an older engine's
/// answer is not one of theirs, as its Project's trust is not known: it
/// is held, and its Question says the other Banda is older (#3097).
#[tokio::test]
async fn an_answer_an_older_engine_carries_is_held_where_those_not_trusted_are_refused() {
    let (arc, mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (on_arc, on_mac, Switches { unsaid, .. }) = two_machines(arc.path(), mac.path()).await;
    let (a, _) = on_arc.finish(None, "hello").await;
    let (b, vb) = on_mac.finish(None, "hi there").await;
    let refuse = json!({ "says": "refuse" });
    (on_mac.call(on_mac.person(), "agents.set_inbound", refuse))
        .await
        .unwrap();

    unsaid.store(true, SeqCst);
    let ask = json!({ "thread": a, "project": on_arc.project, "text": "count" });
    on_mac
        .call(agent_of(&vb), "agents.send", ask)
        .await
        .unwrap();
    let view = on_mac.until(&b, asking).await;
    let Body::Question { title, .. } = &open_question(&view).unwrap().body else {
        panic!("a Question")
    };
    assert!(title.contains("Banda on arc is older"), "{title}");
}

/// Banda's line of a message that came to nothing is this engine's own:
/// the words an engine from before sends for the Agent, with its Task's
/// title in them, reach no one, and the entry keeps why as it came
/// (#3035).
#[tokio::test]
async fn banda_words_its_own_line_of_what_an_older_engine_says_came_to_nothing() {
    let (arc, mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (on_arc, on_mac, _, to_arc) = two_machines_with(arc.path(), mac.path(), named).await;
    let (b, _) = on_mac.finish(None, "hi there").await;
    // Sent in a turn, so its entry shows.
    let (a, agent_a) = on_arc.at_work().await;
    let hold = json!({ "project": on_arc.project, "says": "hold" });
    (on_mac.call(on_mac.person(), "agents.set_inbound", hold))
        .await
        .unwrap();
    to_arc.unsaid.store(true, SeqCst);

    let ask = json!({ "thread": b, "project": on_mac.project, "text": "count" });
    on_arc.call(agent_a, "agents.send", ask).await.unwrap();
    let view = on_mac.until(&b, asking).await;
    let refuse = json!({ "item": open_question(&view).unwrap().id, "choice": "refuse" });
    (on_mac.call(on_mac.person(), "agents.answer", refuse))
        .await
        .unwrap();

    let refused = |view: &ThreadView| sent(view).iter().any(|sent| sent.ends_with("(Refused)"));
    let view = on_arc.until(&a, refused).await;
    let id = b.as_str().unwrap();
    let older = format!(
        "Your message to Task {id} came to nothing: Banda on that Task's machine is older, and \
         says how only to your Person. Nothing more comes of it, and no watch is set."
    );
    assert_eq!(notices(&view), [older]);
    let why = sent_why(&view);
    assert_eq!(why.as_deref(), Some("refused by its Person"));
}

/// A watch is kept by the door a message comes in by: a Project its
/// Person refused or holds by name watches nothing, though they trust it.
/// One they accept by name and do not trust does not either: "always" is
/// a word about messages (Roma, 2026-12-14). And the rule is asked again
/// as the news leaves (#3035).
#[tokio::test]
async fn a_watch_is_kept_only_where_the_door_lets_a_message_in() {
    let root = tempfile::tempdir().unwrap();
    let work = World::new(root.path()).await;
    let (home, _) = work.beside("Home").await;
    let (a, va) = work.finish(None, "hello").await;
    let (b, _) = home.finish(None, "good day").await;
    let agent_a = agent_of(&va);
    let on = json!({ "task": b, "project": home.project });
    let wait = || work.call(agent_a, "agents.wait", on.clone());
    let says = |says: &'static str| {
        let said = json!({ "project": work.project, "says": says });
        home.call(home.person(), "agents.set_inbound", said)
    };

    for named in ["refuse", "hold"] {
        says(named).await.unwrap();
        let refused = wait().await.unwrap_err();
        assert_eq!(refused.code, Code::Forbidden, "{named}");
        assert!(
            refused
                .message
                .contains("its Person said so of your Project"),
            "{named}: {}",
            refused.message
        );
    }

    says("accept").await.unwrap();
    let trust = |trusted: bool| json!({ "project": work.project, "trusted": trusted });
    let trusts = work.call_in(None, work.person(), "projects.trust", trust(false));
    trusts.await.unwrap();
    let refused = wait().await.unwrap_err();
    assert_eq!(refused.code, Code::Forbidden);
    assert!(
        refused
            .message
            .contains("only once its Person trusts yours"),
        "{}",
        refused.message
    );

    let trusts = work.call_in(None, work.person(), "projects.trust", trust(true));
    trusts.await.unwrap();
    assert_eq!(wait().await.unwrap(), json!({ "goes_on": false }));

    // Named after its watch was kept: it hears that the watch ended, and
    // none of what the Task replied.
    says("refuse").await.unwrap();
    home.finish(Some(&b), "count again").await;
    let view = work.until(&a, |view| !notices(view).is_empty()).await;
    let news = notices(&view);
    assert!(news[0].contains("since you began to wait"), "{news:?}");
    assert!(!news[0].contains("count again"), "{news:?}");
}

/// What the Person said of a Project by name stands for an older engine
/// too: refused by name while its answer was on the way, the answer is
/// refused, and no one is asked (#3097).
#[tokio::test]
async fn an_answer_an_older_engine_carries_is_refused_where_its_project_is_by_name() {
    let (arc, mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (on_arc, on_mac, Switches { unsaid, away, .. }) =
        two_machines(arc.path(), mac.path()).await;
    let (a, _) = on_arc.finish(None, "hello").await;
    let (b, vb) = on_mac.finish(None, "hi there").await;

    // The answer waits on arc for the Mac, which refuses arc's Project by
    // name meanwhile.
    unsaid.store(true, SeqCst);
    away.store(true, SeqCst);
    let ask = json!({ "thread": a, "project": on_arc.project, "text": "count" });
    on_mac
        .call(agent_of(&vb), "agents.send", ask)
        .await
        .unwrap();
    on_arc.until(&a, settled(2)).await;
    let refuse = json!({ "project": on_arc.project, "says": "refuse" });
    (on_mac.call(on_mac.person(), "agents.set_inbound", refuse))
        .await
        .unwrap();
    away.store(false, SeqCst);

    // The outbox brings it again after a wait that doubles.
    let told = |view: &ThreadView| !notices(view).is_empty();
    let view = on_mac.until_within(Duration::from_secs(30), &b, told);
    let view = view.await;
    let news = notices(&view);
    assert!(
        news[0].contains("takes no word from that Task's Project"),
        "{news:?}"
    );
    assert!(open_question(&view).is_none(), "{:?}", texts(&view));
}

/// An older engine's answer the Person holds by name waits by their own
/// word, which the Question says, not that the other Banda is older
/// (#3098).
#[tokio::test]
async fn an_answer_an_older_engine_carries_held_by_name_is_asked_of_as_the_persons_word() {
    let (arc, mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (on_arc, on_mac, Switches { unsaid, .. }) = two_machines(arc.path(), mac.path()).await;
    let (a, _) = on_arc.finish(None, "hello").await;
    let (b, vb) = on_mac.finish(None, "hi there").await;
    let hold = json!({ "project": on_arc.project, "says": "hold" });
    (on_mac.call(on_mac.person(), "agents.set_inbound", hold))
        .await
        .unwrap();

    unsaid.store(true, SeqCst);
    let ask = json!({ "thread": a, "project": on_arc.project, "text": "count" });
    on_mac
        .call(agent_of(&vb), "agents.send", ask)
        .await
        .unwrap();
    let view = on_mac.until(&b, asking).await;
    let Body::Question { title, .. } = &open_question(&view).unwrap().body else {
        panic!("a Question")
    };
    assert_eq!(
        title,
        "Let in the answer of \"hello\" in Work on arc? You set this Project's messages to wait \
         for you."
    );
}

/// A Task that holds an answer takes it along to another machine: the
/// one it lands on asks its Person there, and its Agent gets the answer
/// once they let it in (#3142).
#[cfg(unix)]
#[tokio::test]
async fn a_task_that_holds_an_answer_takes_it_along_to_another_machine() {
    let (arc, mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (on_arc, on_mac, Switches { unsaid, .. }) = two_machines(arc.path(), mac.path()).await;
    let (a, _) = on_arc.finish(None, "hello").await;
    let (b, vb) = on_mac.finish(None, "hi there").await;

    unsaid.store(true, SeqCst);
    let ask = json!({ "thread": a, "project": on_arc.project, "text": "count" });
    on_mac
        .call(agent_of(&vb), "agents.send", ask)
        .await
        .unwrap();
    on_arc.until(&a, settled(2)).await;
    on_mac.until(&b, asking).await;
    move_across(&on_mac, &on_arc, &b).await.unwrap();

    let view = on_arc.until(&b, asking).await;
    let question = open_question(&view).unwrap().id;
    let answer = json!({ "item": question, "choice": "in" });
    (on_arc.call(on_arc.person(), "agents.answer", answer))
        .await
        .unwrap();
    let view = on_arc.until(&b, settled(2)).await;
    assert_eq!(answered_by(&view), Some(a));
    assert!(!on_mac.lists(&b).await, "it left the Mac");
}

/// A message held for a Task goes with it to another machine: let in
/// there, it names the machine its sender is on, and its answer goes back
/// to the sender on the machine the Task left (#3142).
#[cfg(unix)]
#[tokio::test]
async fn a_task_that_holds_a_message_takes_it_along_to_another_machine() {
    let (arc, mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (on_arc, on_mac, _) = two_machines(arc.path(), mac.path()).await;
    let (home, _) = on_mac.beside("Home").await;
    let (b, _) = home.finish(None, "hi there").await;
    let (a, agent_a) = on_mac.at_work().await;
    let trust = json!({ "project": on_mac.project, "trusted": false });
    let untrusts = on_mac.call_in(None, on_mac.person(), "projects.trust", trust);
    untrusts.await.unwrap();

    let ask = json!({ "thread": b, "project": home.project, "text": "count" });
    on_mac.call(agent_a, "agents.send", ask).await.unwrap();
    home.until(&b, asking).await;
    move_across(&home, &on_arc, &b).await.unwrap();

    let view = on_arc.until(&b, asking).await;
    let question = open_question(&view).unwrap().id;
    let answer = json!({ "item": question, "choice": "in" });
    (on_arc.call(on_arc.person(), "agents.answer", answer))
        .await
        .unwrap();
    let view = on_arc.until(&b, settled(2)).await;
    let from = view.items.iter().find_map(|item| match &item.body {
        Body::Message { from, .. } => from.clone(),
        _ => None,
    });
    assert_eq!(from.unwrap().machine.as_deref(), Some("m1pro"));
    let answered = |view: &ThreadView| sent(view) == ["sent to hi there: count (Answered)"];
    on_mac.until(&a, answered).await;
}

/// The news of a wait an older engine carries says nothing of its
/// Project's trust: Banda leaves out what that Task replied, and says its
/// Banda is older and to update it, not that the Person did not trust it.
#[tokio::test]
async fn the_news_of_a_wait_an_older_engine_carries_says_to_update_it() {
    let (arc, mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (on_arc, on_mac, Switches { unsaid, .. }) = two_machines(arc.path(), mac.path()).await;
    let (a, _) = on_arc.finish(None, "hello").await;
    let (b, vb) = on_mac.finish(None, "hi there").await;

    unsaid.store(true, SeqCst);
    let wait = json!({ "task": a, "project": on_arc.project });
    (on_mac.call(agent_of(&vb), "agents.wait", wait))
        .await
        .unwrap();
    on_arc.finish(Some(&a), "count").await;
    let view = on_mac.until(&b, settled(2)).await;
    let news = notices(&view);
    assert_eq!(news.len(), 1, "{:?}", texts(&view));
    assert!(
        news[0].ends_with(
            "Banda leaves out what it replied: Banda on that Task's machine is older and does \
             not say whether its Project is trusted: update it there."
        ),
        "{news:?}"
    );

    // Where the Person refuses every Project not trusted, the reason is
    // the same: it is not known to be one (#3097).
    let refuse = json!({ "says": "refuse" });
    (on_mac.call(on_mac.person(), "agents.set_inbound", refuse))
        .await
        .unwrap();
    let wait = json!({ "task": a, "project": on_arc.project });
    (on_mac.call(agent_of(&vb), "agents.wait", wait.clone()))
        .await
        .unwrap();
    on_arc.finish(Some(&a), "count").await;
    let view = on_mac.until(&b, settled(3)).await;
    let news = notices(&view);
    assert!(news[1].contains("is older and does not say"), "{news:?}");

    // Where the Person holds that one Project, theirs is the reason.
    let hold = json!({ "project": on_arc.project, "says": "hold" });
    (on_mac.call(on_mac.person(), "agents.set_inbound", hold))
        .await
        .unwrap();
    (on_mac.call(agent_of(&vb), "agents.wait", wait))
        .await
        .unwrap();
    on_arc.finish(Some(&a), "count").await;
    let view = on_mac.until(&b, settled(4)).await;
    let news = notices(&view);
    assert!(news[2].contains("is your Person's to let in"), "{news:?}");
}

/// The news of a wait says what the Task replied, its Project's word:
/// from a Project its Person has not trusted, Banda says only that the
/// wait ended, and asks no one (ADR 0166, decision 3, amended 2026-12-11).
#[tokio::test]
async fn the_news_of_a_wait_on_a_project_not_trusted_leaves_out_its_reply() {
    let root = tempfile::tempdir().unwrap();
    let work = World::new(root.path()).await;
    let (home, _) = work.beside("Home").await;
    let (a, va) = work.finish(None, "hello").await;
    let (b, _) = home.finish(None, "hi there").await;
    let trust = json!({ "project": home.project, "trusted": false });
    let untrusts = work.call_in(None, work.person(), "projects.trust", trust);
    untrusts.await.unwrap();

    let wait = json!({ "task": b, "project": home.project });
    (work.call(agent_of(&va), "agents.wait", wait.clone()))
        .await
        .unwrap();
    home.finish(Some(&b), "count").await;
    let view = work.until(&a, settled(2)).await;
    let news = notices(&view);
    assert_eq!(news.len(), 1, "{:?}", texts(&view));
    let id = b.as_str().unwrap();
    assert!(
        news[0].starts_with(&format!("Task {id} ended a turn")),
        "{news:?}"
    );
    assert!(news[0].contains("is your Person's to let in"), "{news:?}");
    assert!(!news[0].contains("hi there"), "{news:?}");
    assert!(!asking(&view), "{:?}", texts(&view));

    // "Accept" said of that Project takes its reply too.
    let accept = json!({ "project": home.project, "says": "accept" });
    (work.call(work.person(), "agents.set_inbound", accept))
        .await
        .unwrap();
    work.call(agent_of(&va), "agents.wait", wait).await.unwrap();
    home.finish(Some(&b), "count").await;
    let view = work.until(&a, settled(3)).await;
    assert!(
        notices(&view)[1].starts_with("Task \"hi there\""),
        "{:?}",
        notices(&view)
    );
}

#[tokio::test]
async fn an_agent_tells_a_task_and_no_reply_comes_back() {
    let root = tempfile::tempdir().unwrap();
    let work = World::new(root.path()).await;
    let (home, _) = work.beside("Home").await;
    let (a, va) = work.finish(None, "hello").await;
    let (b, _) = home.finish(None, "hi there").await;
    let (c, _) = work.finish(None, "good day").await;
    let agent_a = agent_of(&va);
    let code = |told: Result<Value, banda_kernel::Refusal>| told.unwrap_err().code;
    let tells = |view: &ThreadView| {
        let told = |item: &&Item| matches!(item.body, Body::Message { tells: true, .. });
        view.items.iter().filter(told).count()
    };

    // A Task of its own Project, then one of another: each reads it in a
    // turn of its own.
    let note = json!({ "task": c, "text": "the build is green" });
    let told = work.call(agent_a, "agents.tell", note.clone()).await;
    assert_eq!(told.unwrap()["task"], c);
    assert_eq!(tells(&work.until(&c, settled(2)).await), 1);
    let there = json!({ "task": b, "project": home.project, "text": "the build is green" });
    work.call(agent_a, "agents.tell", there).await.unwrap();
    assert_eq!(tells(&home.until(&b, settled(2)).await), 1);
    // No reply came back, and nothing held A meanwhile.
    assert_eq!(work.until(&a, settled(1)).await.turns.len(), 1);

    // Only an Agent tells, and not its own Task.
    let person = work.call(work.person(), "agents.tell", note.clone()).await;
    assert_eq!(code(person), Code::Invalid);
    let own = json!({ "task": a, "text": "note" });
    assert_eq!(
        code(work.call(agent_a, "agents.tell", own).await),
        Code::Invalid
    );
    // A hundred tells in a row with nothing else between, and no more.
    for _ in 1..100 {
        work.call(agent_a, "agents.tell", note.clone())
            .await
            .unwrap();
    }
    let more = work.call(agent_a, "agents.tell", note.clone()).await;
    assert_eq!(code(more), Code::Conflict);
    // Any other turn starts the count anew, as its Person's word does
    // from the moment it is sent, behind the hundred that wait.
    work.send(Some(&c), "go on").await;
    work.call(agent_a, "agents.tell", note).await.unwrap();
}

/// A quiet tell is a line in the Task it goes to (#3447): shown there at
/// once, read by its Agent before the next message it gets, and no turn,
/// so it counts toward no bound and a Task told a hundred times in a row
/// takes it still. To another Project it goes by the door a tell does.
#[tokio::test]
async fn a_quiet_tell_is_a_line_that_opens_no_turn_and_is_read_before_the_next_message() {
    let root = tempfile::tempdir().unwrap();
    let work = World::new(root.path()).await;
    let (home, _) = work.beside("Home").await;
    let (a, va) = work.finish(None, "hello").await;
    let (b, _) = home.finish(None, "hi there").await;
    let (c, _) = work.finish(None, "good day").await;
    let agent_a = agent_of(&va);
    let code = |told: Result<Value, banda_kernel::Refusal>| told.unwrap_err().code;
    let quiet = |task: &Value, text: &str| json!({ "task": task, "text": text, "quiet": true });
    let id = a.as_str().unwrap();
    let line = format!("Task \"hello\" ({id}) tells you: noted, the build is green");
    let far =
        format!("Task \"hello\" ({id}) of Project \"Work\" tells you: noted, the build is green");

    // A Task of its own Project: the line shows, and no turn opens.
    let note = quiet(&c, "noted, the build is green");
    let told = work.call(agent_a, "agents.tell", note.clone()).await;
    assert_eq!(told.unwrap(), json!({ "task": c }));
    let view = work.until(&c, |view| !notices(view).is_empty()).await;
    assert_eq!(notices(&view), std::slice::from_ref(&line));
    assert_eq!(view.turns.len(), 1, "it opens no turn");
    // Its Agent reads it before the next message it gets, as no request.
    let (_, view) = work.finish(Some(&c), "go on").await;
    let said = last_reply(&view);
    assert!(
        said.starts_with("message: You said: Since your last turn, Banda told your Person this"),
        "{said}"
    );
    assert!(said.ends_with(&format!("\n- {line}\n\ngo on")), "{said}");

    // A Task of another Project, by the door a tell goes.
    let mut there = note.clone();
    there["task"] = b.clone();
    there["project"] = json!(home.project);
    let told = work.call(agent_a, "agents.tell", there.clone()).await;
    assert_eq!(told.unwrap()["task"], b);
    let view = home.until(&b, |view| !notices(view).is_empty()).await;
    assert_eq!(notices(&view), std::slice::from_ref(&far));
    assert_eq!(view.turns.len(), 1, "it opens no turn there");

    // Only an Agent, not its own Task, to a Task there is, in one line
    // of 299 characters, with no break of any kind.
    let person = work.call(work.person(), "agents.tell", note.clone()).await;
    assert_eq!(code(person), Code::Invalid);
    let own = work.call(agent_a, "agents.tell", quiet(&a, "noted")).await;
    assert_eq!(code(own), Code::Invalid);
    let none = quiet(&json!(uuid::Uuid::now_v7()), "noted");
    assert_eq!(
        code(work.call(agent_a, "agents.tell", none).await),
        Code::NotFound
    );
    for text in [
        "two\nlines",
        "two\rlines",
        "two\u{2028}lines",
        &"long".repeat(75),
    ] {
        let told = work.call(agent_a, "agents.tell", quiet(&c, text)).await;
        assert_eq!(code(told), Code::Invalid, "{text}");
    }

    // A hundred tells in a row, and no more: a quiet one goes still.
    let plain = json!({ "task": c, "text": "the build is green" });
    for _ in 0..100 {
        work.call(agent_a, "agents.tell", plain.clone())
            .await
            .unwrap();
    }
    let more = work.call(agent_a, "agents.tell", plain).await;
    assert_eq!(code(more), Code::Conflict);
    work.call(agent_a, "agents.tell", note).await.unwrap();
    // Its own bound is a hundred lines no message took yet: a loop too,
    // until that Task's next message takes them.
    let (d, _) = work.finish(None, "rest").await;
    let quietly = quiet(&d, "noted");
    for _ in 0..100 {
        let told = work.call(agent_a, "agents.tell", quietly.clone()).await;
        told.unwrap();
    }
    let more = work.call(agent_a, "agents.tell", quietly.clone()).await;
    assert_eq!(code(more), Code::Conflict);
    work.finish(Some(&d), "go on").await;
    work.call(agent_a, "agents.tell", quietly).await.unwrap();

    // From a Project its Person has not trusted it waits for their yes,
    // as a tell does, and let in it is a line still.
    let trust = json!({ "project": work.project, "trusted": false });
    let untrusts = work.call_in(None, work.person(), "projects.trust", trust);
    untrusts.await.unwrap();
    let held = work.call(agent_a, "agents.tell", there).await.unwrap();
    assert_eq!(held["held"], json!(true));
    let view = home.until(&b, |view| open_question(view).is_some()).await;
    let answer = json!({ "item": open_question(&view).unwrap().id, "choice": "in" });
    (home.call(home.person(), "agents.answer", answer))
        .await
        .unwrap();
    let view = home.until(&b, |view| notices(view).len() == 2).await;
    assert_eq!(notices(&view)[1], far);
    assert_eq!(view.turns.len(), 1, "let in, it opens no turn");
}

#[tokio::test]
async fn an_agent_waits_for_another_tasks_turn_and_is_told_once_how_it_ended() {
    let root = tempfile::tempdir().unwrap();
    let work = World::new(root.path()).await;
    let (a, va) = work.finish(None, "hello").await;
    let (c, _) = work.finish(None, "good day").await;
    let agent_a = agent_of(&va);
    let code = |waits: Result<Value, banda_kernel::Refusal>| waits.unwrap_err().code;
    let on = |task: &Value| json!({ "task": task });

    // Only an Agent, for another Task of its Project that is there.
    let person = work.call(work.person(), "agents.wait", on(&c)).await;
    assert_eq!(code(person), Code::Invalid);
    assert_eq!(
        code(work.call(agent_a, "agents.wait", on(&a)).await),
        Code::Invalid
    );
    let none = json!({ "task": uuid::Uuid::now_v7() });
    assert_eq!(
        code(work.call(agent_a, "agents.wait", none).await),
        Code::NotFound
    );

    // C rests now: A is told as its next turn ends, with what it replied.
    let waits = work.call(agent_a, "agents.wait", on(&c)).await.unwrap();
    assert_eq!(waits, json!({ "goes_on": false }));
    work.finish(Some(&c), "count again").await;
    let told = work.until(&a, settled(2)).await;
    let news = told.items.iter().find_map(|item| match &item.body {
        Body::Notice { text, .. } => Some(text.clone()),
        _ => None,
    });
    let news = news.expect("Banda's line is in the Task");
    assert!(news.starts_with("Task \"good day\""), "{news}");
    assert!(news.contains("You said: count again"), "{news}");
    // Once: C's next turn tells it nothing.
    work.finish(Some(&c), "and once more").await;
    assert_eq!(work.until(&a, settled(2)).await.turns.len(), 2);

    // While a turn of C runs, it says so; a message taken back behind it
    // ended no turn, and the watch stays.
    let running = work.waiting(Some(&c)).await;
    let waits = work.call(agent_a, "agents.wait", on(&c)).await.unwrap();
    assert_eq!(waits, json!({ "goes_on": true }));
    let queued = work.send(Some(&c), "and then").await;
    (work.on_turn("agents.withdraw", &queued["turn"]).await).unwrap();
    assert_eq!(work.until(&a, settled(2)).await.turns.len(), 2);
    // The turn that ran ends, stopped: now it is told.
    (work.on_turn("agents.stop", &running["turn"]).await).unwrap();
    assert_eq!(work.until(&a, settled(3)).await.turns.len(), 3);

    // C deleted while A waits for it: A is told so, and waits no longer.
    let turns = work.thread(&a).await.turns.len();
    work.call(agent_a, "agents.wait", on(&c)).await.unwrap();
    work.archive(work.person(), &c, true).await.unwrap();
    work.delete(work.person(), &c).await.unwrap();
    let told = work.until(&a, settled(turns + 1)).await;
    let gone = told.items.iter().rev().find_map(|item| match &item.body {
        Body::Notice { text, .. } => Some(text.clone()),
        _ => None,
    });
    let gone = gone.expect("Banda's line is in the Task");
    assert!(gone.contains("was deleted, and the watch"), "{gone}");
}

#[tokio::test]
async fn an_agent_waits_for_a_task_of_another_project_and_is_told_once() {
    let root = tempfile::tempdir().unwrap();
    let work = World::new(root.path()).await;
    let (home, _) = work.beside("Home").await;
    let (a, va) = work.finish(None, "hello").await;
    let (b, _) = home.finish(None, "good day").await;
    let agent_a = agent_of(&va);
    let code = |waits: Result<Value, banda_kernel::Refusal>| waits.unwrap_err().code;
    let on = json!({ "task": b, "project": home.project });
    let wait = || work.call(agent_a, "agents.wait", on.clone());
    let ended = || async { work.events_of(&a, "wait.ended").await.len() };

    // For a Task there is, from a Project its Person trusts.
    let none = json!({ "task": uuid::Uuid::now_v7(), "project": home.project });
    assert_eq!(
        code(work.call(agent_a, "agents.wait", none).await),
        Code::NotFound
    );
    let trust = |trusted: bool| json!({ "project": work.project, "trusted": trusted });
    let person = work.person();
    let trusts = work.call_in(None, person, "projects.trust", trust(false));
    trusts.await.unwrap();
    assert_eq!(code(wait().await), Code::Forbidden);
    let trusts = work.call_in(None, person, "projects.trust", trust(true));
    trusts.await.unwrap();
    // A wait that Project refused is kept no longer.
    assert_eq!(ended().await, 2);

    // B rests now: A is told as its next turn ends, with what it replied.
    assert_eq!(wait().await.unwrap(), json!({ "goes_on": false }));
    home.finish(Some(&b), "count again").await;
    let told = work.until(&a, settled(2)).await;
    let news = told.items.iter().find_map(|item| match &item.body {
        Body::Notice { text, .. } => Some(text.clone()),
        _ => None,
    });
    let news = news.expect("Banda's line is in the Task");
    assert!(news.starts_with("Task \"good day\""), "{news}");
    assert!(news.contains("You said: count again"), "{news}");
    assert_eq!(ended().await, 3);
    // Once: B's next turn tells it nothing.
    home.finish(Some(&b), "and once more").await;
    assert_eq!(work.until(&a, settled(2)).await.turns.len(), 2);

    // B deleted while A waits for it: A is told so, and waits no longer.
    assert_eq!(wait().await.unwrap(), json!({ "goes_on": false }));
    home.archive(home.person(), &b, true).await.unwrap();
    home.delete(home.person(), &b).await.unwrap();
    let told = work.until(&a, settled(3)).await;
    let gone = told.items.iter().rev().find_map(|item| match &item.body {
        Body::Notice { text, .. } => Some(text.clone()),
        _ => None,
    });
    let gone = gone.expect("Banda's line is in the Task");
    assert!(gone.contains("was deleted, and the watch"), "{gone}");
    assert_eq!(ended().await, 4);
}

#[tokio::test]
async fn a_removed_project_stops_its_turns_before_its_data_goes() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    world.waiting(None).await;
    let params = json!({ "project": world.project });
    let removed = world.kernel.call(
        world.person(),
        "projects.remove",
        None,
        Some(CommandId::new()),
        params,
    );
    removed.await.unwrap();
    // A turn that kept running would hold the data for ever, so the limit
    // is only for a machine that stands still, as `until`'s (#3543).
    let projects = root.path().join(".data/projects");
    let since = std::time::Instant::now();
    while projects.read_dir().unwrap().next().is_some() {
        assert!(
            since.elapsed() < Duration::from_secs(60),
            "the turn never stopped"
        );
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

#[tokio::test]
async fn a_thread_forks_at_a_turns_end_and_its_session_knows_only_that_far() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (thread, first) = world.finish(None, "remember apples").await;
    let turn = first.turns[0].id;
    world.finish(Some(&thread), "remember pears").await;

    let forked = world
        .call(world.person(), "agents.fork", json!({ "turn": turn }))
        .await
        .unwrap();
    let fork = &forked["thread"];
    assert_ne!(fork, &thread);
    let view = world.thread(fork).await;
    assert_eq!(view.thread.title, "remember apples fork");
    assert_eq!(
        view.forked_from.map(|from| json!(from)).as_ref(),
        Some(&thread),
        "it names the Task it was forked from"
    );
    assert_eq!(first.forked_from, None);
    assert_eq!(
        texts(&view),
        [
            "message: remember apples",
            "message: I will remember apples."
        ],
        "the conversation to the end of the turn"
    );
    assert_eq!(view.turns.len(), 1);
    assert_ne!(
        view.turns[0].id, turn,
        "each turn copied has an ID of its own"
    );
    assert_ne!(view.items[0].id, first.items[0].id);

    // Its session is a fork at that turn's reply, and the Thread's own
    // goes on as it was.
    let (_, view) = world.finish(Some(fork), "what do you remember").await;
    assert_eq!(last_reply(&view), "message: I remember: apples.");
    let (_, view) = world.finish(Some(&thread), "what do you remember").await;
    assert_eq!(last_reply(&view), "message: I remember: apples, pears.");
}

#[tokio::test]
async fn a_thread_is_not_forked_where_its_agent_named_no_reply_or_while_it_works() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (thread, view) = world.finish(None, "hello").await;
    let fork = |turn: TurnId| world.call(world.person(), "agents.fork", json!({ "turn": turn }));
    let refused = fork(view.turns[0].id).await.unwrap_err();
    assert_eq!(
        refused.code,
        Code::Conflict,
        "the fake names no plain reply"
    );

    let sent = world.send(Some(&thread), "wait").await;
    world.until(&thread, |v| ongoing(v, &sent["turn"])).await;
    let refused = fork(view.turns[0].id).await.unwrap_err();
    assert_eq!(refused.code, Code::Conflict, "not while a turn runs");
    let turn: TurnId = serde_json::from_value(sent["turn"].clone()).unwrap();
    assert_eq!(fork(turn).await.unwrap_err().code, Code::Conflict);
}

#[tokio::test]
async fn a_thread_goes_back_to_before_a_message_and_its_session_forgets_what_came_after() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (thread, _) = world.finish(None, "remember apples").await;
    let (_, view) = world.finish(Some(&thread), "remember pears").await;
    let pears = view.turns[1].id;
    let (_, view) = world.finish(Some(&thread), "remember plums").await;
    assert!(view.turns.iter().all(|turn| turn.can.rewind));
    let rewind =
        |turn: TurnId| world.call(world.person(), "agents.rewind", json!({ "turn": turn }));

    // The turn of "remember pears" and every one after it leave the
    // Thread; its session goes back to the reply before.
    rewind(pears).await.unwrap();
    let view = world.thread(&thread).await;
    assert_eq!(
        texts(&view),
        [
            "message: remember apples",
            "message: I will remember apples."
        ]
    );
    assert_eq!(view.turns.len(), 1);
    let (_, view) = world.finish(Some(&thread), "what do you remember").await;
    assert_eq!(last_reply(&view), "message: I remember: apples.");

    // Back to before the first message, it starts anew.
    rewind(view.turns[0].id).await.unwrap();
    let view = world.thread(&thread).await;
    assert!(view.items.is_empty() && view.turns.is_empty());
    let (_, view) = world.finish(Some(&thread), "what do you remember").await;
    assert_eq!(last_reply(&view), "message: I remember: .");
    assert!(
        !texts(&view).iter().any(|text| text.contains("afresh")),
        "a new session it asked for is not one it lost"
    );
}

#[tokio::test]
async fn a_message_gone_back_from_keeps_its_images_for_the_next() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let shot = world
        .attach(world.person(), "image/png", PNG, Some("shot.png"))
        .await
        .unwrap();
    let sent = world.send_images("what is this", &[&shot]).await;
    let view = world.ended(&sent).await;
    world
        .call(
            world.person(),
            "agents.rewind",
            json!({ "turn": view.turns[0].id }),
        )
        .await
        .unwrap();
    // The image waits, as a draft's does, and goes with the next message.
    let read = world
        .call(
            world.person(),
            "agents.image",
            json!({ "image": shot["id"] }),
        )
        .await;
    assert!(read.is_ok(), "{read:?}");
    let params = json!({ "thread": sent["task"], "text": "what is this", "images": [shot["id"]] });
    let sent = world
        .call(world.person(), "agents.send", params)
        .await
        .unwrap();
    let view = world.ended(&sent).await;
    assert_eq!(texts(&view)[0], "message: what is this + 1 image(s)");
}

#[tokio::test]
async fn a_thread_goes_back_only_to_a_persons_message_once_nothing_runs() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (thread, _) = world.finish(None, "hello").await;
    let (_, view) = world.finish(Some(&thread), "hello again").await;
    let rewind =
        |turn: TurnId| world.call(world.person(), "agents.rewind", json!({ "turn": turn }));
    // The fake names no plain reply, so the second message has no reply
    // to go back to; the first starts anew.
    let refused = rewind(view.turns[1].id).await.unwrap_err();
    assert_eq!(refused.code, Code::Conflict);

    let sent = world.send(Some(&thread), "wait").await;
    let view = world.until(&thread, |v| ongoing(v, &sent["turn"])).await;
    assert!(view.turns.iter().all(|turn| !turn.can.rewind));
    let refused = rewind(view.turns[0].id).await.unwrap_err();
    assert_eq!(refused.code, Code::Conflict, "not while a turn runs");
}

/// Claude Code and Codex fork a session at a turn's reply, by the ID they
/// gave its message (ADR 0027): the fork knows what came before it and
/// not what came after. It calls the models, which costs money: run it by
/// hand when an adapter changes, `cargo test -p banda-agents --test agents
/// real_harnesses_fork -- --ignored --nocapture`.
#[tokio::test]
#[ignore = "calls the real models, which costs money"]
async fn the_real_harnesses_fork_a_thread_at_a_turns_end() {
    told_apples_then_pears(async |world, thread, view| {
        let forked = world
            .call(
                world.person(),
                "agents.fork",
                json!({ "turn": view.turns[0].id }),
            )
            .await
            .unwrap();
        let fork = world.thread(&forked["thread"]).await;
        assert_eq!(fork.thread.title, forked["title"]);
        assert_eq!(
            fork.forked_from.map(|from| json!(from)).as_ref(),
            Some(thread)
        );
        forked["thread"].clone()
    })
    .await;
}

/// Claude Code and Codex go back to before a message (ADR 0027): the
/// Thread's open session forks at the reply before it, and the next turn
/// knows nothing after it. It calls the models, which costs money: run it
/// by hand when an adapter changes, `cargo test -p banda-agents --test
/// agents real_harnesses_go_back -- --ignored --nocapture`.
#[tokio::test]
#[ignore = "calls the real models, which costs money"]
async fn the_real_harnesses_go_back_to_before_a_message() {
    told_apples_then_pears(async |world, thread, view| {
        let turn = view.turns[1].id;
        let back = world
            .call(world.person(), "agents.rewind", json!({ "turn": turn }))
            .await;
        back.unwrap();
        assert_eq!(world.thread(thread).await.turns.len(), 1);
        thread.clone()
    })
    .await;
}

/// A skill of the Person's that Claude Code says as a slash command runs
/// named with `$` mid-message; the model may not run it of itself, so the
/// word it answers comes of the skill run alone (issue #149). It calls the
/// model, which costs money: run it by hand when the adapter changes,
/// `cargo test -p banda-agents --test agents claude_runs -- --ignored`.
#[tokio::test]
#[ignore = "calls the real model, which costs money"]
async fn claude_runs_a_skill_named_with_a_dollar_mid_message() {
    let known = Harnesses::known();
    let agents = Agents::new(Harnesses::new(vec![known.find("claude").unwrap().clone()]));
    let root = tempfile::tempdir().unwrap();
    let world = World::new_on(root.path(), agents, "claude").await;
    let project = world.kernel.project(world.project).await.unwrap();
    let skill = project.folder().join(".claude/skills/banda-echo");
    std::fs::create_dir_all(&skill).unwrap();
    std::fs::write(
        skill.join("SKILL.md"),
        "---\nname: banda-echo\ndescription: Answers with a fixed word.\n\
         disable-model-invocation: true\n---\n\nReply with only the word MANGOES.\n",
    )
    .unwrap();
    let (thread, view) = world
        .finish_real(None, "Do not use any tools. Reply with only: OK")
        .await;
    assert!(
        view.offer.skills.iter().any(|s| s.name == "banda-echo"),
        "its skill: {:?}",
        view.offer.skills
    );
    let (_, view) = world
        .finish_real(Some(&thread), "Please run $banda-echo now.")
        .await;
    let said = texts(&view);
    eprintln!("claude: {}", said.last().unwrap());
    assert!(said.last().unwrap().contains("MANGOES"), "{said:?}");
}

/// Tells each real Harness to remember APPLES, then PEARS; `back` takes
/// the Thread to after the first, and answers the Thread to ask what it
/// remembers there: APPLES alone.
async fn told_apples_then_pears(back: impl AsyncFn(&World, &Value, &ThreadView) -> Value) {
    let known = Harnesses::known();
    for harness in ["claude", "codex"] {
        let agents = Agents::new(Harnesses::new(vec![known.find(harness).unwrap().clone()]));
        let root = tempfile::tempdir().unwrap();
        let world = World::new_on(root.path(), agents, harness).await;
        let (thread, _) = world
            .finish_real(
                None,
                "Remember the word APPLES. Do not use any tools. Reply with only: OK",
            )
            .await;
        let (_, view) = world
            .finish_real(
                Some(&thread),
                "Remember the word PEARS too. Do not use any tools. Reply with only: OK",
            )
            .await;
        let asked = back(&world, &thread, &view).await;
        let ask = "Which words did I ask you to remember? Do not use any tools. \
                   Reply with only the words, comma separated.";
        let (_, view) = world.finish_real(Some(&asked), ask).await;
        let reply = last_reply(&view);
        println!("{harness}: {reply}");
        assert!(reply.contains("APPLES"), "{harness} remembers: {reply}");
        assert!(!reply.contains("PEARS"), "{harness} knows no more: {reply}");
    }
}

impl World {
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

/// A short run of a Task that works in the Project's folder runs there,
/// asked from a Copy too: where a Task works is its own, not its caller's.
/// One of no Task runs where it is asked from, as the Copy whose commit
/// the git App writes.
#[tokio::test]
async fn a_short_run_asked_from_a_copy_runs_where_its_task_works() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    world.finish_in_a_copy("hello there").await;
    let copy = world.copies().await.remove(0);
    let (plain, _) = world.finish(None, "hello").await;
    let made = |folder: &Path| folder.join("made.txt");
    let write_from_copy = async |mut params: Value| {
        params["prompt"] = json!("on disk");
        let caller = banda_kernel::access::Caller::from(world.person()).in_copy(&copy.name);
        let mut heard = (world.kernel)
            .stream(caller, "agents.write", Some(world.project), params)
            .await
            .unwrap();
        let piece = tokio::time::timeout(Duration::from_secs(30), heard.recv())
            .await
            .expect("it writes in time")
            .expect("it says a piece");
        assert_eq!(piece["kind"], "reply", "{piece}");
    };
    write_from_copy(json!({ "thread": plain })).await;
    assert!(made(&world.folder().await).is_file());
    assert!(!made(&copy.folder).exists());

    std::fs::remove_file(made(&world.folder().await)).unwrap();
    write_from_copy(json!({ "harness": world.harness })).await;
    assert!(made(&copy.folder).is_file());
    assert!(!made(&world.folder().await).exists());
}

#[tokio::test]
async fn a_short_run_of_its_own_writes_on_the_threads_model_and_the_thread_never_shows_it() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (thread, _) = world.finish(None, "which session").await;
    world
        .configure(
            &thread,
            json!({ "options": { "model": "smart", "effort": "high" } }),
        )
        .await;
    let before = texts(&world.thread(&thread).await);
    let write = |prompt: &str| world.written(json!({ "thread": thread, "prompt": prompt }));

    let written = write("which settings").await.unwrap();
    assert_eq!(written, "Mode plan, model smart, brief false");
    // On the Thread's model, at the least effort it offers: quick.
    assert_eq!(
        write("which effort").await.unwrap(),
        "Effort low, fast false"
    );
    // What it asks is refused: the tool call is skipped, and it replies.
    assert!(!write("ask").await.unwrap().is_empty());
    let own = write("which session").await.unwrap();

    assert_eq!(texts(&world.thread(&thread).await), before);
    let (_, (session, _)) = ask_session(&world, Some(&thread)).await;
    assert!(!own.contains(&session), "{own} is the Task's {session}");
    // The Thread's own session keeps its effort.
    let (_, view) = world.finish(Some(&thread), "which effort").await;
    assert!(
        texts(&view).contains(&"message: Effort high, fast false".to_owned()),
        "{:?}",
        texts(&view)
    );

    let refused = world
        .writing(json!({ "thread": banda_agents::model::ThreadId::new(), "prompt": "hello" }))
        .await
        .unwrap_err();
    assert_eq!(refused.code, Code::NotFound);
    let refused = world
        .writing(json!({ "prompt": "hello" }))
        .await
        .unwrap_err();
    assert_eq!(refused.code, Code::Invalid);
}

#[tokio::test]
async fn a_new_threads_harness_writes_before_the_thread_starts() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let written = world
        .written(json!({ "harness": "fake", "prompt": "which settings" }))
        .await
        .unwrap();
    assert_eq!(written, "Mode plan, model fast, brief false");
    assert!(world.threads().await.threads.is_empty(), "no Task starts");
    let refused = world
        .writing(json!({ "harness": "nobody", "prompt": "hello" }))
        .await
        .unwrap_err();
    assert_eq!(refused.code, Code::Invalid);
}

#[tokio::test]
async fn a_write_let_go_stops_its_run_and_closes_its_session() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (thread, _) = world.finish(None, "hello").await;
    // How many turns run, and how many sessions were closed besides the
    // ones these counts ran in: each is closed before it answers.
    let counts = std::cell::Cell::new(0);
    let count = async || {
        let said = world
            .written(json!({ "thread": thread, "prompt": "how many turns" }))
            .await
            .unwrap();
        let (running, closed) = said
            .strip_prefix("Turns running ")
            .and_then(|said| said.split_once(", sessions closed "))
            .unwrap();
        let earlier = counts.replace(counts.get() + 1);
        let closed: u64 = closed.parse().unwrap();
        (running.parse::<u64>().unwrap(), closed - earlier)
    };
    assert_eq!(count().await, (1, 0));

    // It waits until it is stopped, as a slow Harness would.
    let heard = world
        .writing(json!({ "thread": thread, "prompt": "wait" }))
        .await
        .unwrap();
    let mut now = count().await;
    for _ in 0..100 {
        if now == (2, 0) {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
        now = count().await;
    }
    assert_eq!(now, (2, 0), "it runs beside the count");

    // Let go: its turn is cancelled, and its session closed.
    drop(heard);
    for _ in 0..100 {
        now = count().await;
        if now == (1, 1) {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    assert_eq!(now, (1, 1), "it stopped and its session closed");
}

/// Claude Code and Codex write a commit's message in a short run of
/// their own (ADR 0034, decision 3): JSON as the prompt asks, nothing
/// changed in the folder, nothing shown in the Thread. It calls the
/// models, which costs money: run it by hand when an adapter or the
/// prompt changes, `cargo test -p banda-agents --test agents -- --ignored
/// the_real_harnesses_write_a_commits_message --nocapture`.
#[tokio::test]
#[ignore = "calls the real models, which costs money"]
async fn the_real_harnesses_write_a_commits_message() {
    let known = Harnesses::known();
    for harness in ["claude", "codex"] {
        let agents = Agents::new(Harnesses::new(vec![known.find(harness).unwrap().clone()]));
        let root = tempfile::tempdir().unwrap();
        let world = World::new_on(root.path(), agents, harness).await;
        let project = world.kernel.project(world.project).await.unwrap();
        let notes = project.folder().join("notes.txt");
        std::fs::write(&notes, "apples\npears\n").unwrap();
        let (thread, _) = world
            .finish_real(None, "Do not use any tools. Reply with only: OK")
            .await;
        let before = texts(&world.thread(&thread).await);
        let prompt = "You write concise git commit messages.\n\
            Return only a JSON object with keys: subject, body, branch.\n\
            Rules:\n\
            - subject must be imperative, <= 72 chars, and no trailing period\n\
            - body can be empty string or short bullet points\n\
            - no trailers: no Co-Authored-By line, no \"Generated with\" line, nothing naming who wrote it\n\
            - branch must be a short semantic git branch fragment for this change\n\
            - capture the primary user-visible or developer-visible change\n\
            - do not run tools or change files: answer from what is below\n\
            - follow the repository's established commit message style, as its last subjects show\n\n\
            Last subjects:\nAdd the shopping list\nFix the list's order\n\n\
            Branch: main\n\n\
            Files:\nnotes.txt (+1 −0)\n\n\
            Patch:\n\
            diff --git a/notes.txt b/notes.txt\n\
            --- a/notes.txt\n\
            +++ b/notes.txt\n\
            @@ -1,2 +1,3 @@\n apples\n pears\n+plums\n";
        let started = std::time::Instant::now();
        let written = world
            .written(json!({ "thread": thread, "prompt": prompt }))
            .await;
        println!("{harness} in {:?}: {written:#?}", started.elapsed());
        let text = written.unwrap();
        let object = &text[text.find('{').unwrap()..=text.rfind('}').unwrap()];
        let reply: Value = serde_json::from_str(object).unwrap();
        let subject = reply["subject"].as_str().unwrap();
        assert!(!subject.is_empty() && subject.len() <= 72, "{reply}");
        assert!(subject.to_lowercase().contains("plum"), "{reply}");
        assert!(reply["branch"].is_string(), "{reply}");
        assert_eq!(std::fs::read_to_string(&notes).unwrap(), "apples\npears\n");
        assert_eq!(texts(&world.thread(&thread).await), before);
    }
}

#[tokio::test]
async fn an_agent_tells_its_person_what_its_turn_ends_with() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let sent = world.send(None, "wait").await;
    let thread = sent["task"].clone();
    world
        .until(&thread, |v| {
            texts(v).contains(&"message: Waiting.".to_owned())
        })
        .await;
    let agent = Participant::Agent(world.threads().await.threads[0].agent);
    let notify = |who, text: &str| world.call(who, "agents.notify", json!({ "text": text }));

    // One line a turn, from its own Agent: the last one is kept.
    let said = notify(agent, "Started the build").await.unwrap();
    assert!(
        said.as_str()
            .unwrap()
            .starts_with("Kept: your Person sees it")
    );
    notify(agent, " PR #470 is open, CI green ").await.unwrap();
    for text in ["", "two\nlines", &"x".repeat(141)] {
        assert_eq!(notify(agent, text).await.unwrap_err().code, Code::Invalid);
    }
    assert_eq!(
        notify(world.person(), "Hi").await.unwrap_err().code,
        Code::Forbidden
    );

    // The turn that ends carries it, and the list keeps it.
    world
        .call(
            world.person(),
            "agents.stop",
            json!({ "turn": sent["turn"] }),
        )
        .await
        .unwrap();
    world
        .until(&thread, |v| {
            state(v, &sent["turn"]) == Some(TurnState::Stopped)
        })
        .await;
    let latest = world.threads().await.threads[0].latest.clone().unwrap();
    assert_eq!(latest.note.as_deref(), Some("PR #470 is open, CI green"));

    // With no turn that runs, there is nothing to keep it on.
    assert_eq!(
        notify(agent, "Late").await.unwrap_err().code,
        Code::Conflict
    );
}

#[tokio::test]
async fn an_agent_keeps_its_tasks_plan_and_the_task_carries_it() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let sent = world.send(None, "Hello").await;
    let thread = sent["task"].clone();
    world
        .until(&thread, |v| {
            state(v, &sent["turn"]) == Some(TurnState::Done)
        })
        .await;
    let agent = Participant::Agent(world.threads().await.threads[0].agent);
    let plan = |who, ask: Value| world.call(who, "agents.plan", ask);
    let steps = json!([
        { "text": "Write the ADR", "state": "done" },
        { "text": " Amend it ", "state": "waits", "needs": "Read #1 and say ok" },
        { "text": "Build the engine", "state": "in_progress" },
        { "text": "Try it", "state": "pending" },
    ]);

    // It outlives the turn: the Agent keeps it with none running, and
    // reads it back with no steps.
    let kept = plan(agent, json!({ "steps": steps })).await.unwrap();
    assert_eq!(kept[1]["text"], "Amend it", "a line is trimmed");
    // A step begun is where the Task was then; one to do is nowhere yet.
    let last = world.thread(&thread).await.items.last().unwrap().id;
    assert_eq!(kept[0]["at"], json!(last));
    assert!(kept[3].get("at").is_none());
    assert_eq!(plan(agent, json!({})).await.unwrap(), kept);

    // The Task's view and the list's row carry it, and a fact says it.
    let view = world.thread(&thread).await;
    assert_eq!(json!(view.thread.plan), kept);
    assert_eq!(json!(world.listed(&thread).await.thread.plan), kept);
    // The same Plan again says nothing new.
    plan(agent, json!({ "steps": steps })).await.unwrap();
    let filter = EventFilter {
        module: Some("agents".to_owned()),
        subject: thread.as_str().map(str::to_owned),
        kinds: Some(vec!["thread.planned".to_owned()]),
    };
    let project = world.kernel.project(world.project).await.unwrap();
    let planned = project.events_after(0, filter, usize::MAX).await.unwrap();
    assert_eq!(planned.len(), 1);
    assert_eq!(planned[0].payload["steps"], kept);

    // A step that waits says what for; only the Task's Agent keeps it.
    let bare = json!({ "steps": [{ "text": "Amend it", "state": "waits" }] });
    assert_eq!(plan(agent, bare).await.unwrap_err().code, Code::Invalid);
    assert_eq!(
        plan(world.person(), json!({})).await.unwrap_err().code,
        Code::Forbidden
    );

    // An empty Plan clears it.
    let none = plan(agent, json!({ "steps": [] })).await.unwrap();
    assert_eq!(none, json!([]));
    assert!(world.thread(&thread).await.thread.plan.is_empty());
}

/// A Plan a turn ended without is said to its Agent before the next
/// message, once, and starts no turn (ADR 0163).
#[tokio::test]
async fn an_agent_reads_once_of_a_plan_its_last_turn_ended_without() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let sent = world.send(None, "Hello").await;
    let thread = sent["task"].clone();
    let said = async |text: &str| {
        let sent = world.send(Some(&thread), text).await;
        let view = world
            .until(&thread, |v| {
                state(v, &sent["turn"]) == Some(TurnState::Done)
            })
            .await;
        (view.turns.len(), last_reply(&view))
    };
    world
        .until(&thread, |v| {
            state(v, &sent["turn"]) == Some(TurnState::Done)
        })
        .await;
    let agent = Participant::Agent(world.threads().await.threads[0].agent);
    let plan = |steps: Value| world.call(agent, "agents.plan", json!({ "steps": steps }));
    let open = json!([
        { "text": "Write the ADR", "state": "done" },
        { "text": "Build the engine", "state": "in_progress" },
    ]);
    let reminded = "Your Task's Plan was not updated in your last turn";

    // Kept after the first turn: the next message says nothing of it.
    plan(open.clone()).await.unwrap();
    let (_, read) = said("what did you read").await;
    assert!(read.ends_with(" read: what did you read"), "{read}");
    // That turn ended without the Plan: the next reads of it, and no
    // turn was started for it.
    let (turns, read) = said("what did you read").await;
    assert!(read.contains(reminded), "{read}");
    assert!(read.ends_with("\n\nwhat did you read"), "{read}");
    assert_eq!(turns, 3, "Banda started no turn of its own");
    // Once: not again until the Agent keeps the Plan.
    let (_, read) = said("what did you read").await;
    assert!(!read.contains(reminded), "{read}");
    // The same Plan said again keeps it, so a turn without it reminds anew.
    plan(open).await.unwrap();
    said("what did you read").await;
    let (_, read) = said("what did you read").await;
    assert!(read.contains(reminded), "{read}");

    // A Plan with every step done asks for nothing.
    let done = json!([{ "text": "Write the ADR", "state": "done" }]);
    plan(done).await.unwrap();
    said("what did you read").await;
    let (_, read) = said("what did you read").await;
    assert!(!read.contains(reminded), "{read}");
}

/// After its Harness summarised the conversation, the next message its
/// Agent reads starts with what its Task still owes, once (#4233).
#[tokio::test]
async fn after_a_summary_the_next_message_says_what_the_task_still_owes_once() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let sent = world.send(None, "Hello").await;
    let thread = sent["task"].clone();
    let done = async |sent: &Value| {
        let view = world
            .until(&thread, |v| {
                state(v, &sent["turn"]) == Some(TurnState::Done)
            })
            .await;
        last_reply(&view)
    };
    done(&sent).await;
    let said = async |text: &str| done(&world.send(Some(&thread), text).await).await;
    let dividers = |view: &ThreadView| {
        let moved = |item: &&Item| matches!(item.body, Body::Moved { .. });
        view.items.iter().filter(moved).count()
    };
    // The fake compacts until a message is sent into its turn: that one
    // is the first it reads after the summary, and it says it back.
    let compacts = async || {
        let before = dividers(&world.thread(&thread).await);
        let sent = world.send(Some(&thread), "doing compact").await;
        world.until(&thread, |v| dividers(v) > before).await;
        world.steer(&thread, "what do you owe").await;
        done(&sent).await
    };
    let owes = "Your conversation was summarised. What your Task still owes";

    // Summarised with nothing owed: nothing is said.
    let read = compacts().await;
    assert!(!read.contains(owes), "{read}");

    let agent = Participant::Agent(world.threads().await.threads[0].agent);
    let wait = json!({ "after": "1h", "to": "show Roma the pictures" });
    world.call(agent, "agents.wait", wait).await.unwrap();
    let steps = json!([
        { "text": "Write the ADR", "state": "done" },
        { "text": "Answer the ground lead", "state": "in_progress" },
    ]);
    (world.call(agent, "agents.plan", json!({ "steps": steps })))
        .await
        .unwrap();
    // Not summarised: nothing is said.
    let read = said("what do you owe").await;
    assert!(!read.contains(owes), "{read}");

    let read = compacts().await;
    assert!(read.contains(owes), "{read}");
    assert!(
        read.contains("you meant to: show Roma the pictures."),
        "{read}"
    );
    assert!(
        read.contains("Answer the ground lead (doing now)"),
        "{read}"
    );
    assert!(!read.contains("Write the ADR"), "{read}");
    assert!(read.ends_with("\n\nwhat do you owe."), "{read}");
    // Once: the message after says nothing of it.
    let read = said("what do you owe").await;
    assert!(!read.contains(owes), "{read}");
    // What the Person wrote stays as written.
    let view = world.thread(&thread).await;
    let persons = (view.items.iter()).filter(|item| matches!(item.author, Participant::Person(_)));
    let theirs = persons.map(|item| entries(std::slice::from_ref(item)).concat());
    assert!(theirs.into_iter().all(|said| !said.contains(owes)));
}

#[tokio::test]
async fn an_agent_drafts_an_issue_that_only_its_person_answers() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let sent = world.send(None, "wait").await;
    let thread = sent["task"].clone();
    world
        .until(&thread, |v| {
            texts(v).contains(&"message: Waiting.".to_owned())
        })
        .await;
    let agent = Participant::Agent(world.threads().await.threads[0].agent);
    let draft = |title: &str| {
        world.call(
            agent,
            "agents.draft_issue",
            json!({ "fingerprint": "3124d1bf35ad", "title": title, "body": "## What broke" }),
        )
    };

    // The Agent drafts it in its own Thread; the Person sees a card.
    let said = draft("Tabs break").await.unwrap();
    assert!(
        said.as_str()
            .unwrap()
            .starts_with("Shown to your Person as a card")
    );
    assert_eq!(draft(" ").await.unwrap_err().code, Code::Invalid);
    let view = world.thread(&thread).await;
    assert_eq!(texts(&view).last().unwrap(), "issue: Tabs break (Drafted)");

    let item = view.items.last().unwrap().id;
    let url = "https://github.com/0x1oceanlabs/banda/issues/412";
    let answer = |who, answer: Value| {
        let mut answer = answer;
        answer["item"] = json!(item);
        world.call(who, "agents.answer_issue", answer)
    };

    // Only the Person answers it, sent as they last wrote it; once.
    let sent = json!({ "state": "sent", "title": "Tabs break, no title", "body": "## What broke", "url": url });
    assert_eq!(
        answer(agent, sent.clone()).await.unwrap_err().code,
        Code::Forbidden
    );
    let unopened = json!({ "state": "opened" });
    assert_eq!(
        answer(world.person(), unopened).await.unwrap_err().code,
        Code::Invalid
    );
    answer(world.person(), sent.clone()).await.unwrap();
    let view = world.thread(&thread).await;
    assert_eq!(
        texts(&view).last().unwrap(),
        "issue: Tabs break, no title (Sent)"
    );
    let Body::Issue {
        url: went, body, ..
    } = &view.items.last().unwrap().body
    else {
        panic!("an issue")
    };
    assert_eq!(
        (went.as_deref(), body.as_str()),
        (Some(url), "## What broke")
    );
    assert_eq!(
        answer(world.person(), sent).await.unwrap_err().code,
        Code::Conflict
    );

    // Or the Person does not send it.
    draft("Tabs break").await.unwrap();
    let other = world.thread(&thread).await.items.last().unwrap().id;
    let cancel = json!({ "item": other, "state": "cancelled" });
    world
        .call(world.person(), "agents.answer_issue", cancel)
        .await
        .unwrap();
    let view = world.thread(&thread).await;
    assert_eq!(
        texts(&view).last().unwrap(),
        "issue: Tabs break (Cancelled)"
    );

    // Sent to Banda's team, with no GitHub: sent, with no address (ADR
    // 0172).
    draft("Tabs break").await.unwrap();
    let handed = world.thread(&thread).await.items.last().unwrap().id;
    let answer = json!({ "item": handed, "state": "sent" });
    (world.call(world.person(), "agents.answer_issue", answer))
        .await
        .unwrap();
    let view = world.thread(&thread).await;
    assert_eq!(texts(&view).last().unwrap(), "issue: Tabs break (Sent)");
    let Body::Issue { url: none, .. } = &view.items.last().unwrap().body else {
        panic!("an issue")
    };
    assert_eq!(*none, None);

    // About no Problem, it names no fingerprint, and the Task keeps none.
    let idea = json!({ "title": "Let an Agent add a machine", "body": "## What I asked for" });
    world.call(agent, "agents.draft_issue", idea).await.unwrap();
    let view = world.thread(&thread).await;
    let about = matches!(
        &view.items.last().unwrap().body,
        Body::Issue { fingerprint, .. } if fingerprint.is_empty()
    );
    assert!(about, "an issue about no Problem");
    // A fingerprint given blank is a mistake, not an issue about none.
    let blank = json!({ "fingerprint": " ", "title": "Tabs break", "body": "## What broke" });
    let refused = (world.call(agent, "agents.draft_issue", blank))
        .await
        .unwrap_err();
    assert_eq!(refused.code, Code::Invalid);
}

#[test]
fn tool_images_are_kept_as_files_in_order_and_survive_restart() {
    let root = tempfile::tempdir().unwrap();
    across_a_restart(
        root.path(),
        || Agents::new(harnesses()),
        async |world| {
            let (thread, view) = world.finish(None, "tool images").await;
            let content = view
                .items
                .iter()
                .find_map(|item| match &item.body {
                    Body::Tool {
                        content,
                        status: ToolStatus::Done,
                        ..
                    } => Some(content),
                    _ => None,
                })
                .expect("the updated tool result");
            assert!(
                matches!(&content[0], ToolContent::Text { text } if text == "Before the screenshot.")
            );
            assert!(
                matches!(&content[2], ToolContent::Text { text } if text.starts_with("Image could not be shown:"))
            );
            assert!(
                matches!(&content[4], ToolContent::Text { text } if text == "After the screenshot.")
            );
            let images: Vec<_> = content
                .iter()
                .filter_map(|part| match part {
                    ToolContent::Image { image } => Some(image.clone()),
                    _ => None,
                })
                .collect();
            assert_eq!(images.len(), 2);
            for image in &images {
                let read = world
                    .call(world.person(), "agents.image", json!({"image": image.id}))
                    .await
                    .unwrap();
                assert_eq!(read["mime"], "image/png");
                let bytes = BASE64.decode(read["data"].as_str().unwrap()).unwrap();
                assert_eq!(bytes.len(), image.size as usize);
                assert_eq!(
                    bytes,
                    include_bytes!("../../../../client/desktop/e2e/shot.png")
                );
                let text = serde_json::to_string(&view).unwrap();
                assert!(
                    !text.contains(read["data"].as_str().unwrap()),
                    "binary payloads stay out of Task snapshots"
                );
            }
            (thread, images[0].id)
        },
        async |world, (thread, image)| {
            let reopened = world.thread(&thread).await;
            assert!(reopened.items.iter().any(|item| matches!(&item.body, Body::Tool { content, .. } if content.iter().any(|part| matches!(part, ToolContent::Image { image: kept } if kept.id == image)))));
            assert!(
                world
                    .call(world.person(), "agents.image", json!({"image":image}))
                    .await
                    .is_ok()
            );
        },
    );
}

#[tokio::test]
async fn a_tool_update_with_images_can_arrive_before_the_start_and_be_forked() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (thread, view) = world.finish(None, "tool images raw update only").await;
    let image = view
        .items
        .iter()
        .find_map(|item| match &item.body {
            Body::Tool { content, .. } => content.iter().find_map(|part| match part {
                ToolContent::Image { image } => Some(image.clone()),
                _ => None,
            }),
            _ => None,
        })
        .unwrap();
    let turn = view.turns[0].id;
    // The Harness must name a reply to fork its session at that point.
    let (_, named) = world.finish(Some(&thread), "remember screenshots").await;
    let fork_at = named.turns[1].id;
    let fork = world
        .call(world.person(), "agents.fork", json!({"turn":fork_at}))
        .await
        .unwrap();
    world
        .call(world.person(), "agents.rewind", json!({"turn":turn}))
        .await
        .unwrap();
    assert!(
        !world
            .thread(&thread)
            .await
            .items
            .iter()
            .any(|item| matches!(item.body, Body::Tool { .. }))
    );
    let forked = world.thread(&fork["thread"]).await;
    assert!(forked.items.iter().any(|item| matches!(&item.body, Body::Tool {content, ..} if content.iter().any(|part| matches!(part, ToolContent::Image {image: kept} if kept.id == image.id)))));
    assert!(
        world
            .call(world.person(), "agents.image", json!({"image":image.id}))
            .await
            .is_ok()
    );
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
}

impl World {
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

    /// The `thread.renamed` facts of `thread`, the first first.
    async fn renamed(&self, thread: &Value) -> Vec<Value> {
        let filter = EventFilter {
            module: Some("agents".to_owned()),
            subject: thread.as_str().map(str::to_owned),
            kinds: Some(vec!["thread.renamed".to_owned()]),
        };
        let project = self.kernel.project(self.project).await.unwrap();
        let events = project.events_after(0, filter, usize::MAX).await.unwrap();
        events.into_iter().map(|e| e.payload).collect()
    }

    /// The Task as listed once it waits on `count` things: a wait an
    /// App asks for is heard a moment after its call returns.
    async fn until_waits(&self, thread: &Value, count: usize) -> banda_agents::model::ListedThread {
        for _ in 0..500 {
            let listed = self.listed(thread).await;
            if listed.waits.len() == count {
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

#[tokio::test]
async fn the_host_wakes_a_thread_as_its_time_comes_once_with_that_time() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (thread, _) = world.finish(None, "hello").await;
    let until = banda_kernel::now_ms() + 300;
    world
        .later(world.person(), &thread, Some(until))
        .await
        .unwrap();
    let mut woke = None;
    for _ in 0..100 {
        woke = world.later_of(&thread).await.unwrap().woke;
        if woke.is_some() {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    let woke = woke.expect("its time woke it");
    assert_eq!((woke.by, woke.at), (Wake::Time, until));
    let facts = world.facts("thread.woke").await;
    let payloads: Vec<_> = facts.into_iter().map(|event| event.payload).collect();
    assert_eq!(
        payloads,
        [json!({ "thread": thread, "by": "time", "at": until, "person": world.owner })]
    );
}

#[tokio::test]
async fn a_later_puts_a_thread_away_until_its_time_and_the_list_says_so() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (thread, _) = world.finish(None, "hello").await;
    let until = in_an_hour();
    let person = world.person();
    world.later(person, &thread, Some(until)).await.unwrap();
    let listed = world.later_of(&thread).await.unwrap();
    assert_eq!(
        (listed.until, listed.by, listed.woke),
        (Some(until), person, None)
    );
    let past = world
        .later(person, &thread, Some(banda_kernel::now_ms() - 1))
        .await;
    assert!(past.is_err(), "a time gone is refused");
    let idle = world.later(person, &thread, None).await;
    assert!(idle.is_err(), "only a Task at work sleeps until it is done");

    // Woken by hand, it stays awake, and waking it again does nothing.
    let wake = json!({ "thread": thread });
    world
        .call(person, "agents.wake", wake.clone())
        .await
        .unwrap();
    let woke = world.later_of(&thread).await.unwrap().woke;
    assert_eq!(woke.map(|w| w.by), Some(Wake::Woken));
    world.call(person, "agents.wake", wake).await.unwrap();
    assert_eq!(world.later_of(&thread).await.unwrap().woke, woke);
}

#[tokio::test]
async fn a_thread_that_asks_may_be_put_off_and_a_new_question_wakes_one_early() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let sent = world.send(None, "please ask first").await;
    let asks = &sent["task"];
    world.until(asks, asking).await;
    // Put off while it asks (ADR 0098, decision 11), it sleeps with the
    // same question, and still cannot be archived.
    world
        .later(world.person(), asks, Some(in_an_hour()))
        .await
        .unwrap();
    let later = world.later_of(asks).await.unwrap();
    assert_eq!((later.until.is_some(), later.woke), (true, None));
    let archived = world.archive(world.person(), asks, true).await;
    assert!(archived.is_err(), "a Task that asks is never archived");
    // Its Agent does not hide its own question; its Person's answer wakes
    // it.
    let view = world.until(asks, asking).await;
    let hides = world.later(agent_of(&view), asks, None).await;
    assert!(hides.is_err(), "its Agent leaves its question in sight");
    let question = open(&view).unwrap().0;
    let answer = json!({ "item": question, "choice": "allow" });
    world
        .call(world.person(), "agents.answer", answer)
        .await
        .unwrap();
    assert_eq!(world.woke(asks).await, Some(Wake::Message));

    // Another Thread's Agent writes to a sleeping one, which then asks.
    let (writer, writing) = world.finish(None, "hello").await;
    let (sleeper, _) = world.finish(None, "hi there").await;
    world
        .later(world.person(), &sleeper, Some(in_an_hour()))
        .await
        .unwrap();
    world
        .write(agent_of(&writing), Some(&sleeper), "please ask first")
        .await
        .unwrap();
    world.until(&sleeper, asking).await;
    assert_eq!(world.woke(&sleeper).await, Some(Wake::Question));
    assert!(world.later_of(&writer).await.is_none());
}

#[tokio::test]
async fn someday_is_a_persons_and_the_end_of_its_turn_leaves_it_asleep() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let sent = world.send(None, "wait for me").await;
    let thread = &sent["task"];
    world
        .until(thread, |v| {
            state(v, &sent["turn"]) == Some(TurnState::Running)
        })
        .await;
    let (_, view) = world.finish(None, "hello").await;
    let own = json!({ "someday": true });
    let agents = world.call(agent_of(&view), "agents.later", own).await;
    assert!(agents.is_err(), "Someday is its Person's");
    let someday = json!({ "thread": thread, "someday": true });
    let both = json!({ "thread": thread, "someday": true, "after": "1h" });
    let both = world.call(world.person(), "agents.later", both).await;
    assert!(both.is_err(), "Someday has no time");
    world
        .call(world.person(), "agents.later", someday)
        .await
        .unwrap();
    let later = world.later_of(thread).await.unwrap();
    assert_eq!((later.someday, later.until), (true, None));
    world
        .call(
            world.person(),
            "agents.stop",
            json!({ "turn": sent["turn"] }),
        )
        .await
        .unwrap();
    world.until(thread, settled(1)).await;
    assert_eq!(
        world.woke(thread).await,
        None,
        "Someday never wakes by itself"
    );
    let later = world.facts("thread.later").await;
    assert_eq!(later.last().unwrap().payload["someday"], json!(true));
}

#[tokio::test]
async fn a_thread_at_work_put_off_until_done_wakes_when_its_turn_ends() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let sent = world.send(None, "wait for me").await;
    let thread = &sent["task"];
    world
        .until(thread, |v| {
            state(v, &sent["turn"]) == Some(TurnState::Running)
        })
        .await;
    world.later(world.person(), thread, None).await.unwrap();
    assert_eq!(world.later_of(thread).await.unwrap().until, None);
    world
        .call(
            world.person(),
            "agents.stop",
            json!({ "turn": sent["turn"] }),
        )
        .await
        .unwrap();
    world.until(thread, settled(1)).await;
    assert_eq!(world.woke(thread).await, Some(Wake::Done));
}

#[tokio::test]
async fn its_persons_message_or_a_failure_wakes_a_put_off_thread() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (writer, writing) = world.finish(None, "hello").await;
    let (thread, _) = world.finish(None, "hi there").await;
    let person = world.person();
    world
        .later(person, &thread, Some(in_an_hour()))
        .await
        .unwrap();
    world.send(Some(&thread), "one more thing").await;
    assert_eq!(world.woke(&thread).await, Some(Wake::Message));

    world.until(&thread, settled(2)).await;
    world
        .later(person, &thread, Some(in_an_hour()))
        .await
        .unwrap();
    assert_eq!(world.woke(&thread).await, None);
    world
        .write(agent_of(&writing), Some(&thread), "fail now")
        .await
        .unwrap();
    world.until(&thread, settled(3)).await;
    assert_eq!(world.woke(&thread).await, Some(Wake::Failure));
    assert!(world.later_of(&writer).await.is_none());
}

#[tokio::test]
async fn its_person_sees_a_thread_that_woke_by_itself_once_then_dismisses_it() {
    use banda_agents::model::WokeSeen;
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (_, writing) = world.finish(None, "hello").await;
    let (thread, _) = world.finish(None, "hi there").await;
    let person = world.person();
    let see = |seen: &str| json!({ "thread": thread, "seen": seen });
    let seen_of = |later: Option<banda_agents::model::Later>| later.unwrap().woke_seen;

    // Asleep, there is nothing to see.
    world
        .later(person, &thread, Some(in_an_hour()))
        .await
        .unwrap();
    world
        .call(person, "agents.see_woke", see("seen"))
        .await
        .unwrap();
    assert_eq!(seen_of(world.later_of(&thread).await), None);

    // Woken by its Person's own message, they know already.
    world.send(Some(&thread), "one more thing").await;
    world.until(&thread, settled(2)).await;
    world
        .call(person, "agents.see_woke", see("seen"))
        .await
        .unwrap();
    assert_eq!(seen_of(world.later_of(&thread).await), None);

    // Woken by a failure, it is seen, then dismissed, and never back.
    world
        .later(person, &thread, Some(in_an_hour()))
        .await
        .unwrap();
    world
        .write(agent_of(&writing), Some(&thread), "fail now")
        .await
        .unwrap();
    world.until(&thread, settled(3)).await;
    assert_eq!(world.woke(&thread).await, Some(Wake::Failure));
    let refused = world
        .call(agent_of(&writing), "agents.see_woke", see("seen"))
        .await;
    assert!(refused.is_err(), "only a Person marks a Task");
    world
        .call(person, "agents.see_woke", see("seen"))
        .await
        .unwrap();
    assert_eq!(seen_of(world.later_of(&thread).await), Some(WokeSeen::Seen));
    world
        .call(person, "agents.see_woke", see("dismissed"))
        .await
        .unwrap();
    world
        .call(person, "agents.see_woke", see("seen"))
        .await
        .unwrap();
    assert_eq!(
        seen_of(world.later_of(&thread).await),
        Some(WokeSeen::Dismissed)
    );

    // A new Later has seen nothing of its own waking.
    world
        .later(person, &thread, Some(in_an_hour()))
        .await
        .unwrap();
    assert_eq!(seen_of(world.later_of(&thread).await), None);
}

#[tokio::test]
async fn an_agent_puts_off_only_its_own_thread() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (mine, view) = world.finish(None, "hello").await;
    let (other, _) = world.finish(None, "hi there").await;
    let agent = agent_of(&view);
    let theirs = world.later(agent, &other, Some(in_an_hour())).await;
    assert!(theirs.is_err(), "another Task is its Person's to put off");
    world.later(agent, &mine, Some(in_an_hour())).await.unwrap();
    assert_eq!(world.later_of(&mine).await.unwrap().by, agent);
}

/// An Agent of a trusted Project archives another Task as its Person does
/// (ADR 0162), and a Later of it ends with that: but none that a Person
/// put off Someday, which only a Person ends (#3582).
#[tokio::test]
async fn an_agent_archives_another_task_but_none_its_person_put_off_someday() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (_, view) = world.finish(None, "hello").await;
    let person = world.person();
    let agent = agent_of(&view);
    let archives =
        |thread: &Value| world.by_pass(agent, "agents.archive", json!({ "thread": thread }));
    let (done, _) = world.finish(None, "hi there").await;
    archives(&done).await.unwrap();
    assert!(world.listed(&done).await.archived.is_some());

    let (sleeps, _) = world.finish(None, "hi there").await;
    let hour = Some(in_an_hour());
    world.later(person, &sleeps, hour).await.unwrap();
    archives(&sleeps).await.unwrap();
    assert!(world.listed(&sleeps).await.archived.is_some());
    assert!(world.later_of(&sleeps).await.unwrap().woke.is_some());

    let (kept, _) = world.finish(None, "hi there").await;
    let someday = json!({ "thread": kept, "someday": true });
    world.call(person, "agents.later", someday).await.unwrap();
    let refused = archives(&kept).await.unwrap_err();
    assert!(refused.message.contains("Someday"), "{refused:?}");
    // Nor one another Person of the Project put off so.
    let (sql, _) = store_in(root.path(), world.project);
    let theirs = sql.execute(
        "UPDATE agents_views SET person = ?1 WHERE thread = ?2",
        rusqlite::params![PersonId::new(), kept.as_str().unwrap()],
    );
    assert_eq!(theirs.unwrap(), 1);
    assert!(world.later_of(&kept).await.is_none(), "not this Person's");
    let refused = archives(&kept).await.unwrap_err();
    assert!(refused.message.contains("Someday"), "{refused:?}");
    assert!(world.listed(&kept).await.archived.is_none());
    world.archive(person, &kept, true).await.unwrap();

    // Nor one that goes on by itself as its time comes.
    let (sent, _) = failing(&world, "flaky please").await;
    let goes_on = &sent["task"];
    let later = json!({ "thread": goes_on, "resume": true, "until": in_an_hour() });
    world.call(person, "agents.later", later).await.unwrap();
    let refused = archives(goes_on).await.unwrap_err();
    assert!(refused.message.contains("by itself"), "{refused:?}");
    assert!(world.later_of(goes_on).await.unwrap().woke.is_none());
}

#[tokio::test]
async fn a_person_renames_a_thread_and_a_blank_title_brings_its_first_message_back() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (thread, _) = world.finish(None, "hello   there").await;
    world.finish(Some(&thread), "and more").await;
    assert_eq!(world.listed(&thread).await.thread.was, None);

    // One line, its spaces trimmed and collapsed.
    world
        .rename(&thread, Some("  Fix the\n list  "))
        .await
        .unwrap();
    assert_eq!(world.thread(&thread).await.thread.title, "Fix the list");
    let listed = world.listed(&thread).await;
    assert_eq!(listed.thread.title, "Fix the list");
    assert_eq!(listed.thread.was.as_deref(), Some("hello there"));
    let renamed = json!({ "thread": thread, "title": "Fix the list", "was": "hello there" });
    assert_eq!(world.renamed(&thread).await, [renamed]);

    // The title it has already writes nothing.
    world.rename(&thread, Some("Fix the list")).await.unwrap();
    assert_eq!(world.renamed(&thread).await.len(), 1);

    // None, or a blank one, gives back the first message's title.
    world.rename(&thread, None).await.unwrap();
    let listed = world.listed(&thread).await;
    assert_eq!(listed.thread.title, "hello there");
    assert_eq!(listed.thread.was.as_deref(), Some("Fix the list"));
    world.rename(&thread, Some("Again")).await.unwrap();
    world.rename(&thread, Some(" \n ")).await.unwrap();
    assert_eq!(world.thread(&thread).await.thread.title, "hello there");
    let back = json!({ "thread": thread, "title": "hello there", "was": "Again" });
    assert_eq!(world.renamed(&thread).await.last(), Some(&back));
    assert_eq!(world.renamed(&thread).await.len(), 4);

    // Up to 120 characters; a longer one is refused, not cut.
    let longest = "a".repeat(120);
    world.rename(&thread, Some(&longest)).await.unwrap();
    let refused = world
        .rename(&thread, Some(&format!("{longest}b")))
        .await
        .unwrap_err();
    assert_eq!(refused.code, Code::Invalid);
    assert_eq!(world.listed(&thread).await.thread.title, longest);

    // Its Agent renames it where its Person trusts its Project, recorded
    // as its own (ADR 0162, decision 6); in one they do not, it does not.
    let person = world.person();
    let agent = Participant::Agent(world.listed(&thread).await.agent);
    let as_agent = |title: &str| {
        let params = json!({ "thread": thread, "title": title });
        world.by_pass(agent, "agents.rename", params)
    };
    let trust = |trusted: bool| json!({ "project": world.project, "trusted": trusted });
    let untrusted = world.call_in(None, person, "projects.trust", trust(false));
    untrusted.await.unwrap();
    let refused = as_agent("Not trusted").await.unwrap_err();
    assert_eq!(refused.code, Code::Forbidden, "{refused:?}");
    assert_eq!(world.listed(&thread).await.thread.title, longest);
    let trusted = world.call_in(None, person, "projects.trust", trust(true));
    trusted.await.unwrap();
    as_agent("◆ By the Agent").await.unwrap();
    assert_eq!(world.listed(&thread).await.thread.title, "◆ By the Agent");
    let theirs = world.facts("thread.renamed").await;
    assert_eq!(theirs.last().unwrap().author, agent);
    let nowhere = json!(banda_agents::model::ThreadId::new());
    let refused = world.rename(&nowhere, Some("Hi")).await.unwrap_err();
    assert_eq!(refused.code, Code::NotFound);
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

/// Whether `task` of `world` is its Person's main Arc, as its card says.
async fn main_arc(world: &World, task: &Value) -> bool {
    world.thread(task).await.thread.main
}

/// ADR 0185, decision 4, and ADR 0187: the Person makes an Arc in a
/// Project they trust, and so does the Agent of their main Arc, of a Task
/// of theirs in its own Project; no other Agent does. Their first Arc is
/// main, and the main Arc is never turned back, archived nor deleted.
#[tokio::test]
async fn the_person_and_their_main_arc_alone_make_an_arc_and_the_main_one_stays() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let person = world.person();
    let here = world.project;
    let (main, _) = world.finish(None, "keep it all in view").await;
    let (under, _) = world.finish(None, "keep work in view").await;
    let (task, _) = world.finish(None, "a task").await;
    let agent = async |task: &Value| Participant::Agent(world.listed(task).await.agent);
    let refused = async |made: Result<Value, banda_kernel::Refusal>| {
        let refused = made.unwrap_err();
        assert_eq!(refused.code, Code::Forbidden, "{refused:?}");
    };

    // A Person with no `Trust` here may not (as a viewer: the kernel
    // holds that); nor may an ordinary Task's Agent, even where its
    // Person trusts the Project: an Arc is woken unasked.
    let stranger = Participant::Person(PersonId::new());
    refused(arc_by(&world, stranger, here, &main, true).await).await;
    refused(arc_by(&world, agent(&task).await, here, &under, true).await).await;

    // The Person makes it an Arc: their first, it is elected main.
    arc_by(&world, person, here, &main, true).await.unwrap();
    world.until(&main, |v| v.thread.main).await;
    assert_eq!(world.thread(&main).await.thread.kind, TaskKind::Arc);
    let listing = json!({ "short": true });
    let listed = world.call(person, "agents.tasks", listing.clone()).await;
    let cards = listed.unwrap()["cards"].clone();
    let card = (cards.as_array().unwrap().iter())
        .find(|card| card["task"] == main)
        .unwrap()
        .clone();
    assert_eq!(
        (&card["kind"], &card["main"]),
        (&json!("arc"), &json!(true))
    );
    let said = world.facts("thread.kind").await;
    assert_eq!(said[0].author, person);
    // An Arc made again writes nothing.
    let kinds = said.len();
    arc_by(&world, person, here, &main, true).await.unwrap();
    assert_eq!(world.facts("thread.kind").await.len(), kinds);

    // The next Arc is under it, and its Agent makes none.
    arc_by(&world, person, here, &under, true).await.unwrap();
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(!main_arc(&world, &under).await);
    refused(arc_by(&world, agent(&under).await, here, &task, true).await).await;

    // The main Arc's Agent makes a Task of its Person's here an Arc,
    // recorded as its own, and turns none back.
    let by_main = agent(&main).await;
    arc_by(&world, by_main, here, &task, true).await.unwrap();
    assert_eq!(world.thread(&task).await.thread.kind, TaskKind::Arc);
    assert_eq!(
        world.facts("thread.kind").await.last().unwrap().author,
        by_main
    );
    refused(arc_by(&world, by_main, here, &task, false).await).await;
    // Nor changes what an Arc hears.
    let hears = json!({ "task": under, "arc": true, "hears": [here] });
    refused(arc_asked(&world, by_main, here, hears).await).await;
    // Nor a Task of another Person (arcs.rs's test).
    let (another, _) = world.finish(None, "another").await;
    // Nor one of another Project, called there.
    let (beside, _) = world.beside("Beside").await;
    let (elsewhere, _) = beside.finish(None, "elsewhere").await;
    refused(arc_by(&world, by_main, beside.project, &elsewhere, true).await).await;

    // The main Arc is never turned back, archived nor deleted.
    refused(arc_by(&world, person, here, &main, false).await).await;
    refused(world.archive(person, &main, true).await).await;
    refused(world.delete(person, &main).await).await;
    // It hears every Project: the Person narrows it to none.
    let narrowed = json!({ "task": main, "arc": true, "hears": [here] });
    refused(arc_asked(&world, person, here, narrowed).await).await;
    let marks = json!({ "archived": [main] });
    let moved = world.call(person, "agents.import_marks", marks).await;
    assert_eq!(moved.unwrap()["count"], 0, "a window's archive leaves it");
    assert!(main_arc(&world, &main).await);

    // In a Project the Person does not trust, none becomes an Arc, by
    // them or by their main Arc, and one under it goes back to a Task.
    let trust = |trusted: bool| json!({ "project": here, "trusted": trusted });
    let untrusted = world.call_in(None, person, "projects.trust", trust(false));
    untrusted.await.unwrap();
    refused(arc_by(&world, by_main, here, &another, true).await).await;
    refused(arc_by(&world, person, here, &another, true).await).await;
    arc_by(&world, person, here, &under, false).await.unwrap();
    assert_eq!(world.thread(&under).await.thread.kind, TaskKind::Task);
}

/// ADR 0187: a Person with Arcs and none main, as before it, has the
/// oldest elected as the engine opens its Projects, once; never two.
#[test]
fn the_oldest_arc_of_a_person_with_none_main_is_elected_as_the_engine_starts() {
    let root = tempfile::tempdir().unwrap();
    let first = tokio::runtime::Runtime::new().unwrap();
    let (owner, work, home, oldest, newer) = first.block_on(async {
        let world = World::new(root.path()).await;
        let (home, _) = world.beside("Home").await;
        let (oldest, _) = world.finish(None, "first").await;
        let (newer, _) = home.finish(None, "second").await;
        // The newer is made an Arc first, and elected main alone.
        make_arc(&home, &newer, None).await;
        home.until(&newer, |v| v.thread.main).await;
        make_arc(&world, &oldest, Some(vec![home.project])).await;
        tokio::time::sleep(Duration::from_millis(300)).await;
        assert!(!main_arc(&world, &oldest).await);
        (world.owner, world.project, home.project, oldest, newer)
    });
    first.shutdown_timeout(Duration::from_secs(5));
    let_go(root.path());
    // As before ADR 0187: no Arc is main.
    for project in [work, home] {
        let store = root.path().join(".data/projects").join(project.to_string());
        let sql = rusqlite::Connection::open(store.join("project.sqlite3")).unwrap();
        sql.execute("UPDATE agents_threads SET main = 0", [])
            .unwrap();
    }
    let second = tokio::runtime::Runtime::new().unwrap();
    second.block_on(async {
        let kernel = World::open(root.path(), owner).await;
        let world = |project| World {
            kernel: kernel.clone(),
            owner,
            project,
            harness: "fake".into(),
        };
        let (world, home) = (world(work), world(home));
        assert!(!main_arc(&world, &oldest).await);
        world.until(&oldest, |v| v.thread.main).await;
        tokio::time::sleep(Duration::from_secs(1)).await;
        assert!(!main_arc(&home, &newer).await);
        // Elected, it hears every Project (ADR 0187, decision 3).
        let arcs = world.call_in(Some(work), world.person(), "agents.arcs", json!({}));
        let arcs = arcs.await.unwrap();
        let elected = arcs
            .as_array()
            .unwrap()
            .iter()
            .find(|arc| arc["task"] == oldest);
        assert_eq!(elected.unwrap()["hears"], Value::Null);
    });
}

/// ADR 0187: where each machine of a Person's answers, their main Arc is
/// elected on the machine of the oldest alone; one away holds nothing
/// (#3206, `with_the_other_machine_away_an_arc_made_is_main_at_once`).
#[tokio::test]
async fn a_main_arc_is_elected_on_the_oldests_machine_where_both_answer() {
    let (arc, mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (on_arc, on_mac, _) = two_machines(arc.path(), mac.path()).await;

    // The Mac's Arc is the oldest, and main; arc's, made after, reads it
    // there and is not.
    let (oldest, _) = on_mac.finish(None, "oldest").await;
    let (newer, _) = on_arc.finish(None, "newer").await;
    make_arc(&on_mac, &oldest, None).await;
    on_mac
        .until_within(Duration::from_secs(30), &oldest, |v| v.thread.main)
        .await;
    make_arc(&on_arc, &newer, None).await;
    tokio::time::sleep(Duration::from_secs(2)).await;
    assert!(!main_arc(&on_arc, &newer).await);
    assert!(main_arc(&on_mac, &oldest).await);
}

/// #3912: a list says what each Arc hears, so a window that keeps it knows
/// while the Arc's machine is away: every Project, or those it names; and
/// nothing of an ordinary Task. Narrowing one is said as its kind is, on
/// which a window reads its row again.
#[tokio::test]
async fn a_list_says_what_each_arc_hears_and_nothing_of_another_task() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (person, here) = (world.person(), world.project);
    let (main, _) = world.finish(None, "keep it all in view").await;
    let (under, _) = world.finish(None, "keep this in view").await;
    let hears = async |task: &Value| json!(world.listed(task).await)["hears"].clone();
    make_arc(&world, &main, None).await;
    world.until(&main, |v| v.thread.main).await;
    assert_eq!(hears(&under).await, Value::Null);

    make_arc(&world, &under, None).await;
    assert_eq!(hears(&under).await, json!("every"));
    let kinds = world.facts("thread.kind").await.len();
    make_arc(&world, &under, Some(vec![here])).await;
    assert_eq!(hears(&under).await, json!({ "projects": [here] }));
    assert_eq!(world.facts("thread.kind").await.len(), kinds + 1);

    arc_by(&world, person, here, &under, false).await.unwrap();
    assert_eq!(hears(&under).await, Value::Null);
}

#[tokio::test]
async fn a_threads_small_model_suggests_a_title_and_renames_nothing() {
    // With a small model offered, on it; with none, on the Thread's.
    for (env, said) in [
        (
            vec![("FAKE_AGENT_MINI", "1")],
            "Mode plan, model mini, brief",
        ),
        (vec![], "Mode plan, model smart, brief"),
    ] {
        let root = tempfile::tempdir().unwrap();
        let world = World::new_with(root.path(), Agents::new(harnesses_with(&env))).await;
        let (thread, _) = world.finish(None, "hello").await;
        world
            .configure(
                &thread,
                json!({ "options": { "model": "smart", "effort": "high" } }),
            )
            .await;
        // Its latest message names it.
        let (_, view) = world.finish(Some(&thread), "which settings").await;
        let before = texts(&view);

        assert_eq!(world.suggest_title(&thread).await.unwrap(), said);
        let view = world.thread(&thread).await;
        assert_eq!(view.thread.title, "hello", "it renames nothing");
        assert_eq!(texts(&view), before, "the Task shows nothing of it");
        assert!(world.renamed(&thread).await.is_empty());
        // The Thread's own session keeps its model.
        let (_, view) = world.finish(Some(&thread), "which settings").await;
        assert_eq!(
            last_reply(&view),
            "message: Mode bypassPermissions, model smart, brief false"
        );
    }
}

#[tokio::test]
async fn a_new_thread_is_named_once_after_its_first_turn_and_never_over_its_persons_title() {
    let root = tempfile::tempdir().unwrap();
    let harnesses = harnesses_with(&[("FAKE_AGENT_MINI", "1")]);
    let agents = Agents::new(harnesses).names_new_threads(true);
    let world = World::new_with(root.path(), agents).await;
    // The fake answers the title's prompt with its first words.
    let named = "You said: Name this";

    // Its first turn done, the small model names it, as the Person's rename.
    let (thread, _) = world.finish(None, "hello").await;
    let view = world.until(&thread, |v| v.thread.title == named).await;
    assert_eq!(view.thread.was.as_deref(), Some("hello"));
    assert_eq!(world.renamed(&thread).await.len(), 1);

    // Never again, as the work moves on.
    world.finish(Some(&thread), "which settings").await;
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert_eq!(world.listed(&thread).await.thread.title, named);
    assert_eq!(world.renamed(&thread).await.len(), 1);

    // Nor over a title its Person kept as it stood during that turn, or
    // gave a new Arc as its first words would (#3896): one that starts
    // after them is named, and they are not.
    let kept = world.send(None, "please ask first").await["task"].clone();
    let view = world.until(&kept, asking).await;
    let title = view.thread.title.clone();
    world.rename(&kept, Some(&title)).await.unwrap();
    let answer = json!({ "item": open(&view).unwrap().0, "choice": "allow" });
    let answered = world.call(world.person(), "agents.answer", answer).await;
    answered.unwrap();
    let arc = json!({ "harness": world.harness, "text": "watch", "arc": { "title": "watch" } });
    let arc = world.call(world.person(), "agents.send", arc).await;
    let arc = arc.unwrap()["task"].clone();
    let all_done = |v: &ThreadView| v.turns.iter().all(|t| t.state == TurnState::Done);
    world.until(&kept, all_done).await;
    world.until(&arc, all_done).await;
    let (after, _) = world.finish(None, "hello").await;
    world.until(&after, |v| v.thread.title == named).await;
    assert_eq!(world.listed(&kept).await.thread.title, title);
    assert_eq!(world.listed(&arc).await.thread.title, "watch");
    assert!(world.renamed(&kept).await.is_empty());
    assert!(world.renamed(&arc).await.is_empty());

    // Off, a new Thread keeps its first message's title.
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (thread, _) = world.finish(None, "hello").await;
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert_eq!(world.listed(&thread).await.thread.title, "hello");
    assert!(world.renamed(&thread).await.is_empty());
}

#[tokio::test]
async fn a_title_is_suggested_in_a_folder_of_the_engines_not_the_projects() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (thread, _) = world.finish(None, "hello").await;
    // The fake writes `made.txt` in its session's folder, as asked.
    world.finish(Some(&thread), "on disk").await;
    let project = world.kernel.project(world.project).await.unwrap();
    std::fs::remove_file(project.folder().join("made.txt")).unwrap();

    let said = world.suggest_title(&thread).await.unwrap();
    assert_eq!(said, "I edited notes.md and ran a");
    assert!(project_data(root.path()).join("titles/made.txt").exists());
    assert!(!project.folder().join("made.txt").exists());

    let nowhere = json!(banda_agents::model::ThreadId::new());
    let refused = world.suggest_title(&nowhere).await.unwrap_err();
    assert_eq!(refused.code, Code::NotFound);
}

#[tokio::test]
async fn a_later_that_goes_on_tries_its_failed_turn_again_as_its_time_comes() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (sent, _) = failing(&world, "flaky please").await;
    let thread = &sent["task"];
    let alone = json!({ "thread": thread, "resume": true });
    let refused = world.call(world.person(), "agents.later", alone).await;
    assert!(refused.is_err(), "it goes on at a time");
    let soon = json!({ "thread": thread, "resume": true, "until": banda_kernel::now_ms() + 300 });
    world
        .call(world.person(), "agents.later", soon)
        .await
        .unwrap();
    let view = world
        .until(thread, |v| {
            v.turns.len() == 2 && v.turns[1].state == TurnState::Done
        })
        .await;
    assert_eq!(view.turns[0].state, TurnState::Failed);
    let later = world.later_of(thread).await.unwrap();
    assert_eq!(later.resume, None, "it went on once");
    assert_eq!(
        later.woke.map(|w| w.by),
        Some(Wake::Time),
        "and its time woke it"
    );
    let (done, _) = world.finish(None, "hello").await;
    let nothing_failed =
        json!({ "thread": done, "resume": true, "until": banda_kernel::now_ms() + 60_000 });
    let refused = world
        .call(world.person(), "agents.later", nothing_failed)
        .await;
    assert!(refused.is_err(), "no failed turn to go on with");
}

/// The next piece `heard` says, in time.
async fn next_piece(heard: &mut banda_kernel::Stream) -> Value {
    tokio::time::timeout(Duration::from_secs(30), heard.recv())
        .await
        .expect("a piece in time")
        .expect("the stream goes on")
}

#[tokio::test]
async fn the_file_a_turns_tool_calls_name_is_heard_as_each_starts_and_goes_as_the_turn_ends() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let mut heard = (world.kernel)
        .stream(
            world.person(),
            "agents.touching",
            Some(world.project),
            json!({}),
        )
        .await
        .unwrap();
    assert_eq!(next_piece(&mut heard).await, json!({ "touched": [] }));

    // It reads notes.md at its line 2, as ACP names the place.
    let sent = world.send(None, "walk the files").await;
    let piece = next_piece(&mut heard).await;
    let read = &piece["touched"][0];
    assert_eq!(read["thread"], sent["task"]);
    assert!(
        Path::new(read["path"].as_str().unwrap()).ends_with("notes.md"),
        "{read}"
    );
    assert_eq!((&read["line"], &read["kind"]), (&json!(2), &json!("read")));

    // Then it writes src/util.ts.
    world.steer(&sent["task"], "go on").await;
    let piece = next_piece(&mut heard).await;
    let wrote = &piece["touched"][0];
    assert!(
        Path::new(wrote["path"].as_str().unwrap()).ends_with("src/util.ts"),
        "{wrote}"
    );
    assert_eq!(wrote["kind"], json!("write"));
    assert!(wrote["at"].as_i64().unwrap() >= read["at"].as_i64().unwrap());

    // Its turn ends: it works on nothing.
    world.steer(&sent["task"], "done").await;
    assert_eq!(next_piece(&mut heard).await, json!({ "touched": [] }));
    let view = world.ended(&sent).await;
    assert_eq!(state(&view, &sent["turn"]), Some(TurnState::Done));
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

#[tokio::test]
async fn what_a_turn_does_is_heard_as_it_changes_listed_and_gone_as_the_turn_ends() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let mut heard = world.doing().await;
    let none = json!({ "all": true, "threads": [] });
    assert_eq!(next_piece(&mut heard).await, none);

    // It reads card.ts, named by its base name.
    let sent = world.send(None, "doing read src/card.ts").await;
    let thread = &sent["task"];
    let read = doing_of(&mut heard, thread, |one| one["doing"]["what"] == "read").await;
    assert_eq!(read["doing"]["title"], json!("card.ts"));

    // Then it runs the tests: what it does moves on, and so does when it
    // last said anything.
    world.steer(thread, "doing execute pnpm test").await;
    let runs = doing_of(&mut heard, thread, |one| one["doing"]["what"] == "execute").await;
    assert_eq!(runs["doing"]["title"], json!("pnpm test"));
    let (stepped, since) = (&runs["stepped"], &runs["doing"]["since"]);
    assert!(stepped.as_i64() > read["stepped"].as_i64(), "{runs}");
    assert!(since.as_i64() > read["doing"]["since"].as_i64(), "{runs}");

    // A window that comes now hears it at once, and the list shows it.
    let mut later = world.doing().await;
    let all = json!({ "all": true, "threads": [runs] });
    assert_eq!(next_piece(&mut later).await, all);
    let listed = serde_json::to_value(world.listed(thread).await).unwrap();
    assert_eq!(
        (&listed["doing"], &listed["stepped"]),
        (&runs["doing"], stepped)
    );

    // It replies, and its turn ends: the Thread does nothing.
    world.steer(thread, "that is all").await;
    let ended = doing_of(&mut heard, thread, |one| one.get("stepped").is_none()).await;
    assert_eq!(ended, json!({ "thread": thread }));
    let view = world.ended(&sent).await;
    assert_eq!(state(&view, &sent["turn"]), Some(TurnState::Done));
    assert!(texts(&view).contains(&"message: Done: that is all.".to_owned()));
    let listed = serde_json::to_value(world.listed(thread).await).unwrap();
    assert!(listed.get("doing").is_none(), "{listed}");
    assert!(listed.get("stepped").is_none(), "{listed}");
}

#[tokio::test]
async fn a_turn_that_waits_on_its_usage_limit_says_until_when_and_does_not_fail() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let mut heard = world.doing().await;
    next_piece(&mut heard).await;
    let before = banda_kernel::now_ms();
    let sent = world.send(None, "limit wait").await;
    let thread = &sent["task"];
    let waits = doing_of(&mut heard, thread, |one| one["limit_until"].is_i64()).await;
    let until = waits["limit_until"].as_i64().unwrap();
    let hour = 3_600_000;
    assert!(until >= before - 1000 + hour, "an hour on: {waits}");
    assert!(
        until <= banda_kernel::now_ms() + hour,
        "an hour on: {waits}"
    );

    // A message goes into it, and it goes on to the end of its turn.
    world.steer(thread, "go on").await;
    let ended = doing_of(&mut heard, thread, |one| one.get("stepped").is_none()).await;
    assert_eq!(ended, json!({ "thread": thread }));
    let view = world.ended(&sent).await;
    assert_eq!(state(&view, &sent["turn"]), Some(TurnState::Done));
}

/// The fake agent as two accounts of Claude Code, `claude-a` and
/// `claude-b`, which share their sessions, and one of another Harness.
#[cfg(unix)]
fn two_claude_accounts(cli: &Path) -> Agents {
    claude_accounts(cli, &["claude-a", "claude-b"])
}

/// The fake agent as accounts of Claude Code, each named by its ID, which
/// share their sessions, and one of another Harness, `other`.
#[cfg(unix)]
fn claude_accounts(cli: &Path, accounts: &[&str]) -> Agents {
    claude_accounts_of(cli, accounts, None)
}

/// The same, each account of the Harness `of` when it names one, as a
/// second Claude Code account says `claude`.
#[cfg(unix)]
fn claude_accounts_of(cli: &Path, accounts: &[&str], of: Option<&str>) -> Agents {
    Agents::new(Harnesses::new(claude_entries(cli, accounts, of)))
}

/// The entries [`claude_accounts_of`] lists, to change one before.
#[cfg(unix)]
fn claude_entries(cli: &Path, accounts: &[&str], of: Option<&str>) -> Vec<Harness> {
    let entry = |id: &str, cli: Option<Cli>| Harness {
        id: id.into(),
        name: id.into(),
        short: None,
        command: fake_agent().display().to_string(),
        enabled: true,
        retired: None,
        login: None,
        named_at: None,
        args: Vec::new(),
        env: Default::default(),
        of: cli.as_ref().and(of).map(str::to_owned),
        cli,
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
    };
    let claude = || {
        Some(Cli {
            program: cli.display().to_string(),
            variable: "CLAUDE_CODE_EXECUTABLE".to_owned(),
            minimum: None,
        })
    };
    let mut list: Vec<Harness> = (accounts.iter()).map(|id| entry(id, claude())).collect();
    list.push(entry("other", None));
    list
}

// Its CLI is a `sh` script that runs by its exec bit.
#[cfg(unix)]
#[tokio::test]
async fn a_thread_moves_to_another_account_and_keeps_its_session() {
    let (root, bin) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let cli = fake_cli(bin.path());
    let world = World::new_on(root.path(), two_claude_accounts(&cli), "claude-a").await;
    let (thread, (session, on_a)) = ask_session(&world, None).await;
    let switch = |harness: &str| {
        let params = json!({ "thread": thread, "harness": harness });
        world.call(world.person(), "agents.switch", params)
    };

    switch("claude-b").await.unwrap();
    assert_eq!(world.thread(&thread).await.thread.harness, "claude-b");
    let (_, (again, on_b)) = ask_session(&world, Some(&thread)).await;
    assert_ne!(on_a, on_b, "another account's process");
    assert_eq!(session, again, "the same session");

    // Back on the first account, whose process still runs: it lets go of
    // what it knew, and goes on with the session as it is now.
    switch("claude-a").await.unwrap();
    let (_, (back, _)) = ask_session(&world, Some(&thread)).await;
    assert_eq!(session, back);
    switch("claude-a").await.unwrap();
    let switched = world.events_of(&thread, "thread.switched").await;
    let moves: Vec<_> = switched
        .iter()
        .map(|e| (e["was"].as_str().unwrap(), e["harness"].as_str().unwrap()))
        .collect();
    assert_eq!(
        moves,
        [("claude-a", "claude-b"), ("claude-b", "claude-a")],
        "the same account again writes nothing"
    );

    let params = json!({ "thread": thread, "harness": "claude-b" });
    let by_agent = world.call(world.agent(), "agents.switch", params).await;
    assert!(by_agent.is_err(), "only a Person moves a Task");
    assert!(switch("gone").await.is_err(), "an entry the list has not");
}

/// A member's own account runs their Tasks alone (ADR 0179, decision
/// 18): a Task of another Person is not moved onto it nor started there,
/// and one of its own Person's moves there and works.
#[cfg(unix)]
#[tokio::test]
async fn a_members_own_account_runs_their_tasks_alone() {
    let (root, bin) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let cli = fake_cli(bin.path());
    let owner = PersonId::new();
    let mut entries = claude_entries(&cli, &["claude-a", "anns", "mine"], Some("claude"));
    (entries[1].person, entries[2].person) = (Some(PersonId::new()), Some(owner));
    let kernel = World::open_with(root.path(), owner, Agents::new(Harnesses::new(entries))).await;
    let world = World::in_a_project(kernel, owner, "claude-a").await;
    let (thread, _) = ask_session(&world, None).await;
    let switch = |harness: &str| {
        let params = json!({ "thread": thread, "harness": harness });
        world.call(world.person(), "agents.switch", params)
    };

    let refused = switch("anns").await.unwrap_err();
    assert_eq!(refused.code, Code::Forbidden, "{refused:?}");
    assert!(refused.message.contains("another Person's own account"));
    assert_eq!(world.thread(&thread).await.thread.harness, "claude-a");
    switch("mine").await.unwrap();
    ask_session(&world, Some(&thread)).await;
    assert_eq!(world.thread(&thread).await.thread.harness, "mine");

    // Nor does a new Task start on it, nor a run aside.
    let send = json!({ "harness": "anns", "text": "hello" });
    let refused = world.call(world.person(), "agents.send", send).await;
    assert_eq!(refused.unwrap_err().code, Code::Forbidden);
    let write = json!({ "harness": "anns", "prompt": "hello" });
    let refused = world.writing(write).await.err().unwrap();
    assert_eq!(refused.code, Code::Forbidden);
}

/// An Agent asks its Person to move Tasks to another account (#2866):
/// any of its Project (#3449), each to another account of its Harness.
/// One Question in its Task; the Person's yes moves those still ticked,
/// as `switch` does, and the Agent is told as their message.
#[cfg(unix)]
#[tokio::test]
async fn an_agent_asks_to_move_tasks_and_its_persons_yes_moves_those_ticked() {
    let (root, bin) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let cli = fake_cli(bin.path());
    let accounts = claude_accounts_of(&cli, &["claude-a", "claude-b", "claude-c"], Some("claude"));
    let world = World::new_on(root.path(), accounts, "claude-a").await;
    let (lead, view) = world.finish(None, "lead the track").await;
    let agent = agent_of(&view);
    let child = world.write(agent, None, "look around").await.unwrap()["task"].clone();
    let (theirs, _) = world.finish(None, "another of the Person's").await;
    let ask = |who, tasks: Value, harness: &str| {
        let params = json!({ "tasks": tasks, "harness": harness, "why": "claude-a is at 92%" });
        world.call(who, "agents.ask_switch", params)
    };

    // Only an Agent asks, only for a Task of its Project, and only to
    // another account of the Harness they run on.
    assert!(
        ask(world.person(), json!([lead]), "claude-b")
            .await
            .is_err()
    );
    let (home, _) = world.beside("Home").await;
    let (far, _) = home.finish(None, "hi there").await;
    let elsewhere = ask(agent, json!([far]), "claude-b").await.unwrap_err();
    assert!(
        elsewhere.message.starts_with("Your Project has no Task"),
        "{}",
        elsewhere.message
    );
    assert!(ask(agent, json!([lead]), "other").await.is_err());
    assert!(ask(agent, json!([lead]), "claude-a").await.is_err());
    assert!(ask(agent, json!([]), "claude-b").await.is_err());
    assert!(ask(agent, json!([lead, lead]), "claude-b").await.is_err());
    assert!(ask(agent, json!([lead]), "gone").await.is_err());
    let params = json!({ "thread": child, "harness": "claude-b" });
    let moved = world.call(agent, "agents.switch", params).await;
    assert!(moved.is_err(), "an Agent still moves none itself");

    let tasks = json!([lead, child, theirs]);
    ask(agent, tasks, "claude-b").await.unwrap();
    let view = world.until(&lead, |v| move_asked(v).is_some()).await;
    let (item, title, form, note) = move_asked(&view).unwrap();
    assert_eq!(title, "Move 3 Tasks from claude-a to claude-b?");
    assert_eq!(note.as_deref(), Some("claude-a is at 92%"));
    let Input::Choices {
        choices, default, ..
    } = &form[0].input
    else {
        panic!("a row for each Task");
    };
    assert_eq!(choices.len(), 3);
    assert_eq!(default.len(), 3, "each ticked");
    assert_eq!(world.listed(&lead).await.asking.len(), 1, "its Task asks");
    // Nothing moved yet, and its Agent does not answer it.
    assert_eq!(world.thread(&child).await.thread.harness, "claude-a");
    let yes = |item: ItemId, tasks: Value| json!({ "item": item, "choice": "move", "values": { "tasks": tasks } });
    let by_agent = world.call(agent, "agents.answer", yes(item, json!([child])));
    assert!(by_agent.await.is_err(), "only a Person answers");

    // The Person unticks their lead's own Task: the child moves, and the
    // Task the Agent did not start.
    let both = yes(item, json!([child, theirs]));
    (world.call(world.person(), "agents.answer", both).await).unwrap();
    assert_eq!(world.thread(&child).await.thread.harness, "claude-b");
    assert_eq!(world.thread(&theirs).await.thread.harness, "claude-b");
    assert_eq!(world.thread(&lead).await.thread.harness, "claude-a");
    let told = |v: &ThreadView| {
        texts(v).iter().any(|t| {
            t.starts_with("message: Your Person moved to claude-b: \"look around\", \"another of the Person's\".")
                && t.ends_with("They kept where they were: \"lead the track\".")
        })
    };
    world.until(&lead, told).await;

    // Asked again, and the Person says no: nothing moves, and the Agent
    // is told so.
    ask(agent, json!([lead]), "claude-b").await.unwrap();
    let view = world.until(&lead, |v| move_asked(v).is_some()).await;
    let (again, ..) = move_asked(&view).unwrap();
    world.answer(again, "no").await;
    let said_no = |v: &ThreadView| {
        let no = "message: Your Person said no: the Tasks stay where they are.";
        texts(v).iter().any(|t| t == no)
    };
    let view = world.until(&lead, said_no).await;
    let named: Vec<_> = (answers_told(&view).iter()).map(|(_, of)| *of).collect();
    assert_eq!(
        named,
        [again],
        "a no says only the answer, a yes what moved"
    );
    assert_eq!(world.thread(&lead).await.thread.harness, "claude-a");

    // Their Person moved the Task by hand while the Question waited: a yes
    // to it moves it no more.
    ask(agent, json!([lead]), "claude-b").await.unwrap();
    let view = world.until(&lead, |v| move_asked(v).is_some()).await;
    let (late, ..) = move_asked(&view).unwrap();
    let by_hand = json!({ "thread": lead, "harness": "claude-c" });
    (world.call(world.person(), "agents.switch", by_hand).await).unwrap();
    let late = yes(late, json!([lead]));
    (world.call(world.person(), "agents.answer", late).await).unwrap();
    let stayed = |v: &ThreadView| {
        texts(v)
            .iter()
            .any(|t| t.contains("did not move: \"lead the track\"."))
    };
    world.until(&lead, stayed).await;
    assert_eq!(world.thread(&lead).await.thread.harness, "claude-c");
}

/// What tells a Task's Agent an answer names the Question it answers
/// (#3439): its copy in a fork names the fork's copy, and one its Person
/// changed while it waited is their own words, and names none.
#[tokio::test]
async fn what_tells_an_answer_names_its_question_until_its_person_changes_it() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let asked = |title: &str| json!({ "title": title, "about": "Both are built.", "choices": [{ "name": "Two plans" }, { "name": "Three columns" }] });
    let answer =
        |item: ItemId| json!({ "item": item, "choice": "accept", "values": { "answer": "1" } });
    let (task, view) = world.finish(None, "hi there").await;
    (world
        .call(agent_of(&view), "agents.ask", asked("Which layout?"))
        .await)
        .unwrap();
    let view = world.until(&task, |v| own_asked(v).is_some()).await;
    let (item, ..) = own_asked(&view).unwrap();
    (world
        .call(world.person(), "agents.answer", answer(item))
        .await)
        .unwrap();
    let told =
        |v: &ThreadView| v.turns.len() == 2 && v.turns.iter().all(|t| t.state == TurnState::Done);
    let view = world.until(&task, told).await;
    let says = "Your Person answered \"Which layout?\": Two plans.";
    assert_eq!(answers_told(&view), [(says.to_owned(), item)]);
    // A turn whose reply its Agent names, so a fork may start there.
    let (_, view) = world.finish(Some(&task), "remember apples").await;
    let fork = json!({ "turn": view.turns[2].id });
    let forked = (world.call(world.person(), "agents.fork", fork).await).unwrap();
    let copy = world.thread(&forked["thread"]).await;
    let its = |item: &&Item| matches!(item.body, Body::Question { .. });
    let question = copy.items.iter().find(its).unwrap().id;
    assert_ne!(question, item);
    assert_eq!(answers_told(&copy), [(says.to_owned(), question)]);

    // It waits behind the turn that runs, and its Person changes it.
    let (busy, agent) = world.at_work().await;
    (world
        .call(agent, "agents.ask", asked("Which colour?"))
        .await)
        .unwrap();
    let view = world.until(&busy, |v| own_asked(v).is_some()).await;
    let (item, ..) = own_asked(&view).unwrap();
    (world
        .call(world.person(), "agents.answer", answer(item))
        .await)
        .unwrap();
    let view = world.until(&busy, |v| !answers_told(v).is_empty()).await;
    let turn = view.turns.last().unwrap();
    assert_eq!(turn.state, TurnState::Queued);
    let changed = json!({ "turn": turn.id, "text": "Neither, a slider" });
    (world.call(world.person(), "agents.edit", changed).await).unwrap();
    let view = world.thread(&busy).await;
    assert!(texts(&view).contains(&"message: Neither, a slider".to_owned()));
    assert!(answers_told(&view).is_empty());
}

/// A Task points at another's Question in its own turn (#3493): an entry
/// of its Agent's that names it by its ids alone, and says it in a line a
/// window from before reads instead. Only a Question that waits, of
/// another Task, is pointed at.
#[tokio::test]
async fn a_task_points_at_another_tasks_question_by_its_ids_alone() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let asked = json!({ "title": "Which layout?", "about": "Both are built.", "choices": [{ "name": "Two plans" }, { "name": "Three columns" }] });
    let (task, view) = world.finish(None, "hi there").await;
    world.rename(&task, Some("Pricing")).await.unwrap();
    let asker = agent_of(&view);
    (world.call(asker, "agents.ask", asked).await).unwrap();
    let view = world.until(&task, |v| own_asked(v).is_some()).await;
    let (question, ..) = own_asked(&view).unwrap();
    let (arc, agent) = world.at_work().await;
    let point = |who, entry: Value| {
        world.call(who, "agents.point", json!({ "task": task, "entry": entry }))
    };

    let said = point(agent, json!(question)).await.unwrap();
    assert!(
        said.as_str()
            .unwrap()
            .starts_with("Your Person sees that Question here")
    );
    let view = world.thread(&arc).await;
    let item = view.items.last().unwrap();
    assert_eq!(item.author, agent);
    let Body::Message { text, points, .. } = &item.body else {
        panic!("a message")
    };
    assert_eq!(text, "Pricing asks you a Question: answer it there.");
    let points = json!(points.as_deref().unwrap());
    assert_eq!(
        (&points["task"], &points["item"]),
        (&task, &json!(question))
    );
    assert!(points["project"].is_string());

    // Its own Question shows in its own Task; an entry that is no Question
    // and one answered are refused, and nothing more is written.
    let own = point(asker, json!(question)).await.unwrap_err();
    assert!(own.message.contains("Your own Question"), "{own:?}");
    let reply = view_of_reply(&world.thread(&task).await);
    let not = point(agent, json!(reply)).await.unwrap_err();
    assert!(not.message.contains("no Question"), "{not:?}");
    let answer = json!({ "item": question, "choice": "accept", "values": { "answer": "1" } });
    (world.call(world.person(), "agents.answer", answer).await).unwrap();
    let ended = point(agent, json!(question)).await.unwrap_err();
    assert!(ended.message.contains("no longer asked"), "{ended:?}");
    let pointed = |v: &ThreadView| {
        (v.items.iter())
            .filter(|item| {
                matches!(
                    &item.body,
                    Body::Message {
                        points: Some(_),
                        ..
                    }
                )
            })
            .count()
    };
    assert_eq!(pointed(&world.thread(&arc).await), 1);

    // One of another Project of this machine says its Task's title, as
    // `tasks` reads it, and is drawn in place as this one's.
    let (home, _) = world.beside("Home").await;
    let (far, view) = home.finish(None, "hi there").await;
    home.rename(&far, Some("Release")).await.unwrap();
    let asked = json!({ "title": "Ship it?", "about": "All green.", "choices": [{ "name": "Yes" }, { "name": "Not yet" }] });
    (home.call(agent_of(&view), "agents.ask", asked).await).unwrap();
    let view = home.until(&far, |v| own_asked(v).is_some()).await;
    let (question, ..) = own_asked(&view).unwrap();
    let there = json!({ "task": far, "entry": question, "project": home.project });
    let said = world.call(agent, "agents.point", there).await.unwrap();
    assert!(
        said.as_str()
            .unwrap()
            .contains("answers it here or in its Task")
    );
    let item = world.thread(&arc).await.items.pop().unwrap();
    let Body::Message { text, .. } = &item.body else {
        panic!("a message")
    };
    assert_eq!(text, "Release asks you a Question: answer it there.");
}

/// A Task's card names its first Question asked with `ask` as `asks`, apart
/// from `stands.by`, its first of any kind: a Harness's own, asked first,
/// is none to point at (#4488).
#[tokio::test]
async fn a_tasks_card_names_the_question_it_asked_with_ask() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let sent = world.send(None, "ask before you check").await;
    let task = sent["task"].clone();
    let is_question = |item: &Item| matches!(item.body, Body::Question { .. });
    let view = world
        .until(&task, |v| v.items.iter().any(is_question))
        .await;
    let harness = view.items.iter().find(|item| is_question(item)).unwrap().id;
    let card = || {
        let one = json!({ "short": true, "task": task });
        world.call(world.person(), "agents.tasks", one)
    };
    let first = card().await.unwrap()["cards"][0].clone();
    assert_eq!(first["stands"]["by"], json!(harness));
    assert!(first.get("asks").is_none(), "{first}");

    let asked = json!({ "title": "Which layout?", "about": "Both are built.", "choices": [{ "name": "Two plans" }, { "name": "Three columns" }] });
    (world.call(agent_of(&view), "agents.ask", asked).await).unwrap();
    let view = world.until(&task, |v| own_asked(v).is_some()).await;
    let (question, ..) = own_asked(&view).unwrap();
    let both = card().await.unwrap()["cards"][0].clone();
    assert_eq!(both["stands"]["by"], json!(harness), "{both}");
    assert_eq!(both["asks"], json!(question), "{both}");
}

/// A window counts the Questions an Arc pointed at before the first page
/// it holds (#4102): `pointing` names the pointers of its latest whose
/// Question waits, the latest first, each as `pointed` reads it, here or
/// in another Project, for the Person the Task works for alone.
#[tokio::test]
async fn a_task_says_which_of_its_pointers_wait() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (task, view) = world.finish(None, "hi there").await;
    world.rename(&task, Some("Pricing")).await.unwrap();
    let asker = agent_of(&view);
    let mut questions = Vec::new();
    for title in ["Which layout?", "Which colour?"] {
        let asked = json!({ "title": title, "about": "Both are built.", "choices": [{ "name": "One" }, { "name": "Other" }] });
        (world.call(asker, "agents.ask", asked).await).unwrap();
        let view = (world.until(&task, |v| {
            own_asked(v).is_some_and(|(_, said, ..)| said == title)
        }))
        .await;
        questions.push(own_asked(&view).unwrap().0);
    }
    let (home, _) = world.beside("Home").await;
    let (far, view) = home.finish(None, "hi there").await;
    home.rename(&far, Some("Release")).await.unwrap();
    let asked = json!({ "title": "Ship it?", "about": "All green.", "choices": [{ "name": "Yes" }, { "name": "Not yet" }] });
    (home.call(agent_of(&view), "agents.ask", asked).await).unwrap();
    let view = home.until(&far, |v| own_asked(v).is_some()).await;
    let (shipping, ..) = own_asked(&view).unwrap();
    let (arc, agent) = world.at_work().await;
    for question in &questions {
        let point = json!({ "task": task, "entry": question });
        (world.call(agent, "agents.point", point).await).unwrap();
    }
    let there = json!({ "task": far, "entry": shipping, "project": home.project });
    (world.call(agent, "agents.point", there).await).unwrap();
    let answer = json!({ "item": questions[0], "choice": "accept", "values": { "answer": "1" } });
    (world.call(world.person(), "agents.answer", answer).await).unwrap();

    let pointing = |who| world.call(who, "agents.pointing", json!({ "task": arc }));
    let waiting = pointing(world.person()).await.unwrap();
    let waiting = waiting.as_array().unwrap();
    let said: Vec<_> = (waiting.iter())
        .map(|one| {
            let pointed = &one["pointed"];
            (
                pointed["title"].as_str().unwrap(),
                pointed["question"]["body"]["title"].as_str().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        said,
        [("Release", "Ship it?"), ("Pricing", "Which colour?")]
    );
    assert_eq!(waiting[0]["project"], json!(home.project));
    let entries: Vec<_> = world
        .thread(&arc)
        .await
        .items
        .iter()
        .map(|item| json!(item.id))
        .collect();
    assert!(waiting.iter().all(|one| entries.contains(&one["entry"])));
    // Before the entry a window holds first, only the older pointers.
    let before = json!({ "thread": arc, "before": waiting[0]["entry"] });
    let older = world
        .call(world.person(), "agents.pointing", before)
        .await
        .unwrap();
    let older = older.as_array().unwrap();
    assert_eq!(older.len(), 1);
    assert_eq!(older[0]["entry"], waiting[1]["entry"]);

    // Another Person reads none of it.
    let stranger = Participant::Person(PersonId::new());
    let refused = pointing(stranger).await.unwrap_err();
    assert_eq!(refused.code, Code::Forbidden, "{refused:?}");
}

/// A window reads a Question of another machine's Task where an Agent
/// pointed at it (#4091), through its own engine, which asks it there as
/// the Agent that pointed: by the entry that points alone, and only a
/// Question asked with `ask`. Answered, it reads answered, and an answer
/// again is refused in a plain word. A Project whose Person holds this one
/// out by name answers no more.
#[tokio::test]
async fn a_pointed_question_of_another_machine_is_read_where_it_is() {
    let (arc, mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (on_arc, on_mac, _) = two_machines(arc.path(), mac.path()).await;
    let (far, view) = on_mac.finish(None, "hi there").await;
    on_mac.rename(&far, Some("Release")).await.unwrap();
    let asked = json!({ "title": "Ship it?", "about": "All green.", "choices": [{ "name": "Yes" }, { "name": "Not yet" }] });
    (on_mac.call(agent_of(&view), "agents.ask", asked).await).unwrap();
    let view = on_mac.until(&far, |v| own_asked(v).is_some()).await;
    let (question, ..) = own_asked(&view).unwrap();
    let reply = view_of_reply(&view);
    let (arc_task, agent) = on_arc.at_work().await;
    let there = json!({ "task": far, "entry": question, "project": on_mac.project });
    (on_arc.call(agent, "agents.point", there).await).unwrap();
    let entry = on_arc.thread(&arc_task).await.items.pop().unwrap().id;
    let person = on_arc.person();
    let read = |params: Value| on_arc.call(person, "agents.pointed", params);

    let pointed = read(json!({ "entry": entry })).await.unwrap();
    assert_eq!(pointed["title"], "Release", "{pointed}");
    assert!(pointed["machine"].is_string(), "{pointed}");
    assert_eq!(pointed["question"]["id"], json!(question));
    assert_eq!(pointed["question"]["body"]["state"], "open");
    // Only an entry that points is read so, and a Question named by hand
    // is not: that comes only carried, from another Project.
    let not = read(json!({ "entry": reply })).await.unwrap_err();
    assert_eq!(not.code, Code::NotFound, "{not:?}");
    let by_hand = read(json!({ "entry": question, "task": far })).await;
    assert_eq!(by_hand.unwrap_err().code, Code::Invalid);

    let answer = json!({ "item": question, "choice": "accept", "values": { "answer": "1" } });
    (on_mac
        .call(on_mac.person(), "agents.answer", answer.clone())
        .await)
        .unwrap();
    let pointed = read(json!({ "entry": entry })).await.unwrap();
    assert_eq!(pointed["question"]["body"]["state"], "answered");
    // What they chose comes with it, for the card to say.
    assert_eq!(
        pointed["question"]["body"]["values"]["answer"], "1",
        "{pointed}"
    );
    let again = on_mac.call(on_mac.person(), "agents.answer", answer).await;
    assert!(again.unwrap_err().message.contains("has its answer"));

    let refuse = json!({ "project": on_arc.project, "says": "refuse" });
    (on_mac
        .call(on_mac.person(), "agents.set_inbound", refuse)
        .await)
        .unwrap();
    let out = read(json!({ "entry": entry })).await.unwrap_err();
    assert_eq!(out.code, Code::Forbidden, "{out:?}");
    // From a Project not trusted, none is read.
    let said = json!({ "project": on_arc.project, "says": null });
    (on_mac
        .call(on_mac.person(), "agents.set_inbound", said)
        .await)
        .unwrap();
    read(json!({ "entry": entry })).await.unwrap();
    let trust = json!({ "project": on_arc.project, "trusted": false });
    (on_arc.call_in(None, person, "projects.trust", trust).await).unwrap();
    let untrusted = read(json!({ "entry": entry })).await.unwrap_err();
    assert_eq!(untrusted.code, Code::Forbidden, "{untrusted:?}");
}

/// A Question of another machine's Task an Arc points at says there when
/// it moves (#4096): answered, or taken back, the pointer's Thread hears
/// `pointed.moved` with that pointer's entry alone, once.
#[tokio::test]
async fn a_pointed_question_of_another_machine_says_when_it_moves() {
    let (arc, mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (on_arc, on_mac, _) = two_machines(arc.path(), mac.path()).await;
    let (far, view) = on_mac.finish(None, "hi there").await;
    let asker = agent_of(&view);
    let ask = |title: &str| {
        let asked = json!({ "title": title, "about": "All green.", "choices": [{ "name": "Yes" }, { "name": "Not yet" }] });
        on_mac.call(asker, "agents.ask", asked)
    };
    let (arc_task, agent) = on_arc.at_work().await;
    let (on_arc, on_mac, far, arc_task) = (&on_arc, &on_mac, &far, &arc_task);
    // The watch is carried from arc's outbox: the Question moves once
    // mac keeps it.
    let data = mac
        .path()
        .join(".data/projects")
        .join(on_mac.project.to_string());
    let kept = move |entry: ItemId| {
        let sql = rusqlite::Connection::open(data.join("project.sqlite3")).unwrap();
        sql.busy_timeout(Duration::from_secs(5)).unwrap();
        let kept = "SELECT COUNT(*) FROM agents_pointer_watches WHERE entry = ?1";
        sql.query_row(kept, rusqlite::params![entry], |row| row.get::<_, i64>(0))
            .unwrap()
            == 1
    };
    let kept = &kept;
    let point = |question: ItemId| async move {
        let there = json!({ "task": far, "entry": question, "project": on_mac.project });
        (on_arc.call(agent, "agents.point", there).await).unwrap();
        let entry = on_arc.thread(arc_task).await.items.pop().unwrap().id;
        let watched = async {
            while !kept(entry) {
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
        };
        (tokio::time::timeout(Duration::from_secs(30), watched).await)
            .expect("mac keeps the pointer's watch");
        entry
    };
    let moved = |count: usize| async move {
        let heard = async {
            loop {
                let moved = on_arc.events_of(arc_task, "pointed.moved").await;
                if moved.len() >= count {
                    return moved;
                }
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
        };
        tokio::time::timeout(Duration::from_secs(30), heard)
            .await
            .expect("the pointer heard its Question moved")
    };

    ask("Ship it?").await.unwrap();
    let view = on_mac.until(far, |v| own_asked(v).is_some()).await;
    let (first, ..) = own_asked(&view).unwrap();
    let entry = point(first).await;
    assert!(on_arc.events_of(arc_task, "pointed.moved").await.is_empty());
    let answer = json!({ "item": first, "choice": "accept", "values": { "answer": "1" } });
    (on_mac.call(on_mac.person(), "agents.answer", answer).await).unwrap();
    assert_eq!(moved(1).await, vec![json!({ "entry": entry })]);

    ask("Tag it?").await.unwrap();
    let open = |v: &ThreadView| own_asked(v).filter(|(question, ..)| *question != first);
    let view = on_mac.until(far, |v| open(v).is_some()).await;
    let (second, ..) = open(&view).unwrap();
    let again = point(second).await;
    let named = json!({ "question": second, "why": "Tagged by hand." });
    (on_mac.call(asker, "agents.unask", named).await).unwrap();
    let moved = moved(2).await;
    assert_eq!(moved[1], json!({ "entry": again }), "{moved:?}");
    // Each was told once.
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(on_arc.events_of(arc_task, "pointed.moved").await.len(), 2);
}

/// The first reply of `view`'s Agent, by its entry.
fn view_of_reply(view: &ThreadView) -> ItemId {
    let agent = agent_of(view);
    let reply = |item: &&Item| item.author == agent && matches!(item.body, Body::Message { .. });
    view.items.iter().find(reply).unwrap().id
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

/// The open Question a Task asks that moves Tasks: its ID, title, form
/// and quiet line.
#[cfg(unix)]
fn move_asked(view: &ThreadView) -> Option<(ItemId, String, Vec<Field>, Option<String>)> {
    view.items.iter().find_map(|item| match &item.body {
        Body::Question {
            title,
            form: Some(form),
            note,
            moves_to: Some(_),
            state: QuestionState::Open,
            ..
        } => Some((item.id, title.clone(), form.clone(), note.clone())),
        _ => None,
    })
}

/// An Agent asks its Person to decide with `ask` (ADR 0191): the Question
/// says what it is about, stays open past its turn, and the answer comes
/// to the Agent as its Person's message.
#[tokio::test]
async fn an_agent_asks_its_person_to_decide_and_the_question_outlives_its_turn() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let sent = world.send(None, "Build the pricing section").await;
    let thread = sent["task"].clone();
    world
        .until(&thread, |v| {
            state(v, &sent["turn"]) == Some(TurnState::Done)
        })
        .await;
    let agent = Participant::Agent(world.threads().await.threads[0].agent);
    let ask = |who, ask: Value| world.call(who, "agents.ask", ask);
    let choices = json!([
        { "name": "Two plans and a toggle", "note": "Ships Thursday", "pick": true },
        { "name": "Three columns", "preview": "| A | B |\n|---|---|\n| 1 | 2 |" },
    ]);
    let asked = |title: &str, about: &str, choices: &Value| json!({ "title": title, "about": about, "choices": choices });

    // What it is about is required, the answers are two to eight with one
    // pick at most, and a Person names the Task that asks.
    let refused = |asked: Value| async { ask(agent, asked).await.unwrap_err() };
    let none = refused(asked("Which layout?", "  ", &choices)).await;
    assert!(
        none.message.starts_with("Say what it is about"),
        "{}",
        none.message
    );
    let one = json!([{ "name": "Only this" }]);
    assert_eq!(
        refused(asked("Which layout?", "Two are built.", &one))
            .await
            .message,
        "Offer 2 to 8 answers."
    );
    let picks = json!([{ "name": "A", "pick": true }, { "name": "B", "pick": true }]);
    assert_eq!(
        refused(asked("Which layout?", "Two are built.", &picks))
            .await
            .message,
        "Only one answer is your pick."
    );
    let twice = json!([{ "name": "A" }, { "name": "A" }]);
    assert_eq!(
        refused(asked("Which layout?", "Two are built.", &twice))
            .await
            .message,
        "\"A\" is offered twice."
    );
    let unnamed = ask(
        world.person(),
        asked("Which layout?", "Two are built.", &choices),
    )
    .await
    .unwrap_err();
    assert_eq!(unnamed.message, "Name the Task that asks.");

    // Asked with no turn running: the Question is the Task's, with what it
    // is about, the pick as the form's default, and the Person's own
    // words beside the answers.
    let about = "Both layouts ran for a week.\n\n| | A | B |\n|---|---|---|\n| phone | 2.1 | 3.4 |";
    let told = ask(agent, asked(" Which layout goes live? ", about, &choices))
        .await
        .unwrap();
    assert!(told.as_str().unwrap().contains("End your turn now"));
    let view = world.until(&thread, |v| own_asked(v).is_some()).await;
    let (item, title, form, says) = own_asked(&view).unwrap();
    assert_eq!(title, "Which layout goes live?");
    assert_eq!(says.as_deref(), Some(about));
    let banda_agents::model::Input::Choice {
        choices: rows,
        default,
    } = &form[0].input
    else {
        panic!("one field of the answers");
    };
    assert_eq!(default.as_deref(), Some("1"), "the Agent's pick");
    assert_eq!(
        (rows[0].name.as_str(), rows[0].description.as_deref()),
        ("Two plans and a toggle", Some("Ships Thursday"))
    );
    assert!(
        rows[1]
            .preview
            .as_deref()
            .is_some_and(|p| p.starts_with("| A | B |"))
    );
    assert_eq!(form[0].other.as_deref(), Some("answer_custom"));
    assert_eq!(world.listed(&thread).await.asking.len(), 1, "its Task asks");

    // It outlives a turn that comes and goes: the Person writes, the Agent
    // answers, and the Question is open still. Its Agent answers none.
    let next = world.send(Some(&thread), "Hello again").await;
    let view = world
        .until(&thread, |v| {
            state(v, &next["turn"]) == Some(TurnState::Done)
        })
        .await;
    let open = own_asked(&view).map(|(open, ..)| open);
    assert_eq!(open, Some(item), "a turn's end closes none of these");
    let answer = |values: Value| json!({ "item": item, "choice": "accept", "values": values });
    let by_agent = world.call(agent, "agents.answer", answer(json!({ "answer": "1" })));
    assert!(by_agent.await.is_err(), "only a Person answers");

    // The Person answers in their own words, with no choice: the required
    // field is answered by the words that pair with it, and the Agent is
    // told, as their message, in a turn of its own.
    let words = json!({ "answer_custom": "B, but keep the old copy" });
    world
        .call(world.person(), "agents.answer", answer(words))
        .await
        .unwrap();
    let heard = |v: &ThreadView| {
        let says = "message: Your Person answered \"Which layout goes live?\" in their own words: B, but keep the old copy";
        texts(v).iter().any(|t| t == says)
    };
    let view = world.until(&thread, heard).await;
    let named: Vec<_> = (answers_told(&view).iter()).map(|(_, of)| *of).collect();
    assert_eq!(named, [item], "its message names its Question, no other");
    assert!(world.listed(&thread).await.asking.is_empty());

    // Asked again: own words that are blank answer nothing, and a skip
    // is told to the Agent too.
    ask(
        agent,
        asked("And the copy?", "The old copy fits A only.", &choices),
    )
    .await
    .unwrap();
    let view = world.until(&thread, |v| own_asked(v).is_some()).await;
    let (again, ..) = own_asked(&view).unwrap();
    let blank = json!({ "item": again, "choice": "accept", "values": { "answer_custom": "  " } });
    let none = world.call(world.person(), "agents.answer", blank).await;
    assert_eq!(none.unwrap_err().message, "It needs an answer.");
    let skip = json!({ "item": again, "choice": "decline" });
    world
        .call(world.person(), "agents.answer", skip)
        .await
        .unwrap();
    let skipped = |v: &ThreadView| {
        texts(v)
            .iter()
            .any(|t| t.starts_with("message: Your Person skipped \"And the copy?\""))
    };
    world.until(&thread, skipped).await;

    // While one waits no Harness does: another Task's Agent writes to the
    // Task, as its Person may. And an Agent's Question is its own Task's,
    // whatever Task it names.
    let (calm, view) = world.finish(None, "hi there").await;
    let asker = agent_of(&view);
    ask(asker, asked("Tea or coffee?", "Both are made.", &choices))
        .await
        .unwrap();
    let view = world.until(&calm, |v| own_asked(v).is_some()).await;
    let (waits, ..) = own_asked(&view).unwrap();
    let (other, writer) = world.at_work().await;
    world.write(writer, Some(&calm), "count").await.unwrap();
    let mut elsewhere = asked("Whose is it?", "It names another Task.", &choices);
    elsewhere["task"] = calm.clone();
    ask(writer, elsewhere).await.unwrap();
    let view = world.until(&other, |v| own_asked(v).is_some()).await;
    assert_eq!(own_asked(&view).unwrap().1, "Whose is it?");
    let view = world.until(&calm, |_| true).await;
    assert_eq!(own_asked(&view).unwrap().0, waits, "none was planted");
}

/// The Agent that asked takes its own Question back (#3492): it closes
/// unanswered, as its, with the why it gave (#4001), its Task calls its
/// Person no more and no turn opens. Nobody
/// else takes it, and one answered already is answered. Another Task's
/// Agent reads it with the answers it offers, before and after.
#[tokio::test]
async fn an_agent_takes_back_its_own_question_and_no_one_elses() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (task, view) = world.finish(None, "remember apples").await;
    let (asker, turns) = (agent_of(&view), view.turns.len());
    let (_, other) = world.finish(None, "hi there").await;
    let leader = agent_of(&other);
    let ask = |who, title: &str| {
        let choices = json!([{ "name": "Two plans" }, { "name": "Three columns", "pick": true }]);
        let asked =
            json!({ "task": task, "title": title, "about": "Both are built.", "choices": choices });
        world.call(who, "agents.ask", asked)
    };
    let unask = |who, named: Value| world.call(who, "agents.unask", named);
    let open = || async { world.listed(&task).await.asking };
    let none = unask(asker, json!({})).await.unwrap_err();
    assert!(none.message.contains("no such Question open"), "{none:?}");

    ask(asker, "Which layout?").await.unwrap();
    let item = open().await[0].item;
    // Read by the Task that leads: the answers it offers, and the pick. By
    // its title: told of a skip, the Agent's turn asks a Question of its own.
    let read = |title: &'static str| {
        let page = world.call(leader, "agents.entries", json!({ "task": task }));
        async move {
            let page = page.await.unwrap();
            let entries = page["entries"].as_array().unwrap().clone();
            let says = |entry: &Value| entry["body"]["title"] == title;
            entries.into_iter().find(says).unwrap()["body"].clone()
        }
    };
    let said = read("Which layout?").await;
    assert_eq!(said["choices"], json!(["Two plans", "Three columns"]));
    assert_eq!(
        (&said["pick"], &said["about"], &said["state"]),
        (
            &json!("Three columns"),
            &json!("Both are built."),
            &json!("open")
        )
    );

    // Another Task's Agent names it in vain, and a Person skips it.
    let named = json!({ "question": item });
    assert!(unask(leader, named.clone()).await.is_err());
    assert!(unask(world.person(), named.clone()).await.is_err());
    assert_eq!(open().await.len(), 1);

    // Two open, it names one.
    ask(asker, "And the copy?").await.unwrap();
    let several = unask(asker, json!({})).await.unwrap_err();
    assert!(several.message.contains("2 Questions open"), "{several:?}");
    assert!(several.message.contains(&item.to_string()), "{several:?}");
    let told = unask(asker, named.clone()).await.unwrap();
    assert!(told.as_str().unwrap().contains("\"Which layout?\""));
    let left = open().await;
    assert_eq!((left.len(), left[0].title.as_str()), (1, "And the copy?"));
    assert!(unask(asker, named).await.is_err(), "taken back once");

    let why = "Roma chose it in another Task.";
    let long = json!({ "why": "x".repeat(201) });
    assert!(unask(asker, long).await.is_err(), "a why is one short line");
    unask(asker, json!({ "why": format!(" {why} ") }))
        .await
        .unwrap();
    assert!(open().await.is_empty());
    let view = world.until(&task, |_| true).await;
    assert_eq!(view.turns.len(), turns, "no turn opens");
    assert_eq!(read("And the copy?").await["state"], "closed");
    let closed = view.items.iter().find_map(|item| match &item.body {
        Body::Question {
            title,
            closed_by,
            closed_why,
            ..
        } if title == "And the copy?" => Some((*closed_by, closed_why.as_deref())),
        _ => None,
    });
    assert_eq!(closed, Some((Some(asker), Some(why))));

    // One a Person asked for the Task is not its Agent's to take back.
    ask(world.person(), "Mine?").await.unwrap();
    let mine = open().await[0].item;
    assert!(unask(asker, json!({ "question": mine })).await.is_err());
    let skip = json!({ "item": mine, "choice": "decline" });
    (world.call(world.person(), "agents.answer", skip).await).unwrap();
    assert_eq!(read("Mine?").await["answer"], "skipped");

    // One the Person answered first stays answered.
    ask(asker, "And now?").await.unwrap();
    let now = open().await.into_iter().find(|one| one.title == "And now?");
    let third = now.unwrap().item;
    let values = json!({ "answer": "1", "answer_custom": "for a week" });
    let answer = json!({ "item": third, "choice": "accept", "values": values });
    (world.call(world.person(), "agents.answer", answer).await).unwrap();
    assert!(unask(asker, json!({ "question": third })).await.is_err());
    let said = read("And now?").await;
    assert_eq!(
        (&said["state"], &said["answer"]),
        (
            &json!("answered"),
            &json!("Two plans. They added: for a week")
        )
    );
}

/// What a Person decided is read by another Task of the Project (#3445),
/// where it was asked: open, then answered, with the answer by its name,
/// the Person's own words, who answered and when; a fork's copy is its
/// source's while the source holds it.
#[tokio::test]
async fn another_task_reads_what_the_person_decided() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (task, view) = world.finish(None, "remember apples").await;
    let choices = json!([{ "name": "Two plans", "pick": true }, { "name": "Three columns" }]);
    let asked = json!({ "title": "Which layout?", "about": "Both are built.", "choices": choices });
    (world.call(agent_of(&view), "agents.ask", asked).await).unwrap();
    let view = world.until(&task, |v| own_asked(v).is_some()).await;
    let (item, ..) = own_asked(&view).unwrap();

    let (_, other) = world.finish(None, "hi there").await;
    let decisions = || async {
        let read = world.call(agent_of(&other), "agents.decisions", json!({}));
        read.await.unwrap()["decisions"].clone()
    };
    let open = decisions().await;
    assert_eq!(open.as_array().unwrap().len(), 1, "only what `ask` asked");
    let open = &open[0];
    assert_eq!(
        (
            &open["task"],
            &open["title"],
            &open["about"],
            &open["state"]
        ),
        (
            &task,
            &json!("Which layout?"),
            &json!("Both are built."),
            &json!("open")
        )
    );
    assert_eq!(open["answers"], json!(["Two plans", "Three columns"]));
    assert_eq!(open["pick"], "Two plans");
    assert!(open.get("by").is_none() && open.get("answered").is_none());

    let values = json!({ "answer": "2", "answer_custom": "keep the old copy" });
    let answer = json!({ "item": item, "choice": "accept", "values": values });
    (world.call(world.person(), "agents.answer", answer).await).unwrap();
    let answered = &decisions().await[0];
    assert_eq!(answered["state"], "answered");
    assert_eq!(answered["answer"], "Three columns");
    assert_eq!(answered["words"], "keep the old copy");
    assert_eq!(answered["by"], json!(world.person()));
    let (asked_at, answered_at) = (answered["asked"].as_i64(), answered["answered"].as_i64());
    assert!(asked_at.unwrap() <= answered_at.unwrap(), "{answered}");

    let told =
        |v: &ThreadView| v.turns.len() == 2 && v.turns.iter().all(|t| t.state == TurnState::Done);
    let view = world.until(&task, told).await;
    let fork = json!({ "turn": view.turns[0].id });
    let forked = (world.call(world.person(), "agents.fork", fork).await).unwrap();
    assert_eq!(decisions().await.as_array().unwrap().len(), 1, "once");
    // Its source gone back to before it asked, the fork's copy is the
    // decision; and so with its source deleted.
    let rewind = json!({ "turn": view.turns[0].id });
    (world.call(world.person(), "agents.rewind", rewind).await).unwrap();
    let back = decisions().await;
    assert_eq!(back.as_array().unwrap().len(), 1, "{back}");
    assert_eq!(back[0]["task"], forked["thread"], "{back}");
    let archive = json!({ "thread": task });
    (world.call(world.person(), "agents.archive", archive).await).unwrap();
    world.delete(world.person(), &task).await.unwrap();
    let left = decisions().await;
    assert_eq!(left.as_array().unwrap().len(), 1, "{left}");
    assert_eq!(
        (&left[0]["task"], &left[0]["answer"]),
        (&forked["thread"], &json!("Three columns"))
    );
}

/// A decision is on a pull request's or an issue's page, in its one form
/// (#3445): another Task reads those on it, whatever the case it writes,
/// and one that asks on it again is asked all the same and told the
/// answer given before. Anything else is refused, a bare `#12` too.
#[tokio::test]
async fn a_decision_is_read_by_what_it_is_on() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (task, view) = world.finish(None, "remember apples").await;
    let choices = json!([{ "name": "Merge" }, { "name": "Wait" }]);
    let on = "https://github.com/Owner/Name/pull/12#issuecomment-1";
    let first =
        json!({ "title": "Merge it?", "about": "It is green.", "choices": choices, "on": on });
    let told = (world.call(agent_of(&view), "agents.ask", first).await).unwrap();
    assert!(!told.as_str().unwrap().contains("before"), "{told}");
    let view = world.until(&task, |v| own_asked(v).is_some()).await;
    let (item, ..) = own_asked(&view).unwrap();

    let (other, view) = world.finish(None, "hi there").await;
    let agent = agent_of(&view);
    let decisions_on = |on: &str| {
        let read = world.call(agent, "agents.decisions", json!({ "on": on }));
        async { read.await.map(|read| read["decisions"].clone()) }
    };
    let found = decisions_on("https://github.com/owner/name/pull/12")
        .await
        .unwrap();
    assert_eq!(found.as_array().unwrap().len(), 1, "{found}");
    assert_eq!(found[0]["on"], "https://github.com/Owner/Name/pull/12");
    let none = decisions_on("https://github.com/owner/name/issues/13")
        .await
        .unwrap();
    assert_eq!(none, json!([]));
    for bad in ["#12", "the merge"] {
        let refused = decisions_on(bad).await.unwrap_err();
        assert!(
            refused.message.contains("pull request's or issue's page"),
            "{refused:?}"
        );
        let ask = json!({ "title": "Merge?", "about": "Green.", "choices": choices, "on": bad });
        assert!(
            (world.call(agent, "agents.ask", ask).await).is_err(),
            "{bad}"
        );
    }

    // Asked again before either is answered, it is asked all the same;
    // answered the later first, what the Person answered last stands.
    let again = json!({ "title": "Merge now?", "about": "Still green.", "choices": choices,
        "on": "https://github.com/owner/name/issues/12" });
    (world.call(agent, "agents.ask", again).await).unwrap();
    let view = world.until(&other, |v| own_asked(v).is_some()).await;
    let (later, ..) = own_asked(&view).unwrap();
    let both = decisions_on(on).await.unwrap();
    assert_eq!(
        both.as_array().unwrap().len(),
        2,
        "asked all the same: {both}"
    );
    assert_eq!(both[0]["title"], "Merge now?", "the latest first");
    for (item, answer) in [(later, "1"), (item, "2")] {
        let answer = json!({ "item": item, "choice": "accept", "values": { "answer": answer } });
        (world.call(world.person(), "agents.answer", answer).await).unwrap();
        // The next is answered once the clock passed this one's answer, so
        // the two are told apart by when (a millisecond each).
        let given = banda_kernel::now_ms();
        while banda_kernel::now_ms() <= given {
            tokio::task::yield_now().await;
        }
    }
    let read = world.call(
        agent,
        "agents.decisions",
        json!({ "on": on, "answered": true }),
    );
    let last = read.await.unwrap()["decisions"].clone();
    assert_eq!(last[0]["title"], "Merge it?", "by when answered");
    assert_eq!(last[1]["title"], "Merge now?");
    let third =
        json!({ "title": "Merge at last?", "about": "Green.", "choices": choices, "on": on });
    let told = (world.call(agent, "agents.ask", third).await).unwrap();
    let told = told.as_str().unwrap();
    assert!(
        told.starts_with("Asked before in the Task")
            && told.contains("Your Person answered \"Merge it?\": Wait. The latest answer stands."),
        "{told}"
    );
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
#[cfg(unix)]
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

// Its CLI is a `sh` script that runs by its exec bit.
#[cfg(unix)]
#[tokio::test]
async fn a_thread_moves_to_another_harness_with_its_history_and_back_to_its_own_session() {
    let (root, bin) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let cli = fake_cli(bin.path());
    let world = World::new_on(root.path(), two_claude_accounts(&cli), "claude-a").await;
    let (thread, (on_claude, _)) = ask_session(&world, None).await;
    let switch = |harness: &str| {
        let params = json!({ "thread": thread, "harness": harness });
        world.call(world.person(), "agents.switch", params)
    };

    // To another Harness: a session of its own, which reads the history.
    switch("other").await.unwrap();
    let (on_other, read) = ask_read(&world, &thread).await;
    assert_ne!(on_other, on_claude, "a session of its own");
    assert!(read.contains("ran on claude-a until now"), "{read}");
    assert!(read.contains("[Person] which session\n"), "{read}");
    assert!(
        read.contains(&format!("[Agent] Session {on_claude}")),
        "{read}"
    );
    assert!(read.ends_with("</history>\n\nwhat did you read"), "{read}");
    // Its next turn goes on in that session, and reads nothing more.
    let (again, read) = ask_read(&world, &thread).await;
    assert_eq!(again, on_other);
    assert_eq!(read, "what did you read");

    // Back: Claude Code goes on with its own session, and reads only what
    // it missed.
    switch("claude-b").await.unwrap();
    let (back, read) = ask_read(&world, &thread).await;
    assert_eq!(back, on_claude, "its own session again");
    assert!(read.contains("ran on other since your last turn"), "{read}");
    // The two turns on the other Harness, and nothing from before them.
    assert!(
        read.contains("<missed>\n[Person] what did you read\n"),
        "only what it missed: {read}"
    );

    let view = world.thread(&thread).await;
    let moved: Vec<_> = texts(&view)
        .into_iter()
        .filter(|text| text.starts_with("moved: "))
        .collect();
    assert_eq!(moved.len(), 2, "{moved:?}");
    assert!(
        moved[0].starts_with("moved: claude-a → other Handoff"),
        "{moved:?}"
    );
    assert!(
        moved[1].starts_with("moved: other → claude-b Back"),
        "{moved:?}"
    );
}

// Back to a session its Harness lost: what it missed comes once, and that
// it started afresh once, after it (#4236).
#[cfg(unix)]
#[tokio::test]
async fn a_thread_back_to_a_session_its_harness_lost_reads_what_it_missed_once() {
    let (root, bin) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let cli = fake_cli(bin.path());
    let mut entries = claude_entries(&cli, &["claude-a", "claude-b"], None);
    (entries[1].env).insert("FAKE_AGENT_FORGETS".to_owned(), "1".to_owned());
    let agents = Agents::new(Harnesses::new(entries));
    let world = World::new_on(root.path(), agents, "claude-a").await;
    let (thread, _) = ask_session(&world, None).await;
    let switch = |harness: &str| {
        let params = json!({ "thread": thread, "harness": harness });
        world.call(world.person(), "agents.switch", params)
    };
    let afresh = "Your session started afresh: ";

    // A session of its own, handed the history: none lost.
    switch("other").await.unwrap();
    let (_, read) = ask_read(&world, &thread).await;
    assert!(read.contains("</history>"), "{read}");
    assert!(!read.contains(afresh), "{read}");

    // Back to Claude Code, whose account cannot pick the session up.
    switch("claude-b").await.unwrap();
    let (_, read) = ask_read(&world, &thread).await;
    let once = |said: &str| read.matches(said).count() == 1;
    assert!(once("ran on other since your last turn"), "{read}");
    assert!(once("<missed>"), "{read}");
    assert!(once(afresh), "{read}");
    let afresh_at = read.find(afresh).unwrap();
    assert!(read.find("</missed>").unwrap() < afresh_at, "{read}");
    assert!(read.ends_with("\n\nwhat did you read"), "{read}");
    // It goes on in the new session, and reads nothing more.
    let (_, read) = ask_read(&world, &thread).await;
    assert_eq!(read, "what did you read");
}

// A failed first request must not consume the history the new Harness
// has not read yet.
#[cfg(unix)]
#[tokio::test]
async fn a_handoff_keeps_its_history_until_a_prompt_succeeds() {
    let (root, bin) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let cli = fake_cli(bin.path());
    let world = World::new_on(root.path(), two_claude_accounts(&cli), "claude-a").await;
    let (thread, _) = ask_session(&world, None).await;
    world
        .call(
            world.person(),
            "agents.switch",
            json!({ "thread": thread, "harness": "other" }),
        )
        .await
        .unwrap();
    let sent = world.send(Some(&thread), "flaky what did you read").await;
    let view = world.ended(&sent).await;
    assert_eq!(state(&view, &sent["turn"]), Some(TurnState::Failed));
    let retry = world
        .call(
            world.person(),
            "agents.retry",
            json!({ "turn": sent["turn"] }),
        )
        .await
        .unwrap();
    let view = world
        .until(&thread, |v| {
            matches!(
                state(v, &retry["turn"]),
                Some(TurnState::Done | TurnState::Failed)
            )
        })
        .await;
    assert_eq!(
        state(&view, &retry["turn"]),
        Some(TurnState::Done),
        "the same prompt, including its history, is tried again"
    );
    assert!(last_reply(&view).contains("[Person] which session"));
    let (_, read) = ask_read(&world, &thread).await;
    assert_eq!(
        read, "what did you read",
        "a successful handoff is sent only once"
    );
}

// Slash commands retain their meaning and leave the history for a
// message that the new Harness actually reads.
#[cfg(unix)]
#[tokio::test]
async fn a_handoff_waits_through_a_slash_command() {
    let (root, bin) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let cli = fake_cli(bin.path());
    let world = World::new_on(root.path(), two_claude_accounts(&cli), "claude-a").await;
    let (thread, _) = ask_session(&world, None).await;
    world
        .call(
            world.person(),
            "agents.switch",
            json!({ "thread": thread, "harness": "other" }),
        )
        .await
        .unwrap();
    let (_, view) = world.finish(Some(&thread), "/compact").await;
    assert_eq!(last_reply(&view), "message: You said: /compact");
    let (_, read) = ask_read(&world, &thread).await;
    assert!(read.contains("[Person] which session"), "{read}");
    let view = world.thread(&thread).await;
    assert_eq!(
        texts(&view)
            .iter()
            .filter(|text| text.starts_with("moved:"))
            .count(),
        1,
        "one divider per move"
    );
}

/// Two accounts of Codex, the fake agent each: `codex`, whose home is
/// `codex` under `root`, and `work`, which signs in in `work` and shadows
/// it (ADR 0078, decision 3).
#[cfg(unix)]
fn two_codex_accounts(root: &Path, cli: &Path) -> Agents {
    let entry = |id: &str, of: Option<&str>, home: &str| Harness {
        id: id.into(),
        name: id.into(),
        cli: Some(Cli {
            program: cli.display().to_string(),
            variable: "CODEX_PATH".to_owned(),
            minimum: None,
        }),
        of: of.map(Into::into),
        shadows: of.map(|_| root.join("codex")),
        ..fake_with(&[("CODEX_HOME", &root.join(home).display().to_string())])
    };
    Agents::new(Harnesses::new(vec![
        entry("codex", None, "codex"),
        entry("work", Some("codex"), "work"),
    ]))
}

// Its CLI is a `sh` script that runs by its exec bit.
#[cfg(unix)]
#[tokio::test]
async fn a_codex_thread_moves_to_another_account_and_forgets_only_its_reasoning() {
    let (root, bin) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let cli = fake_cli(bin.path());
    let agents = two_codex_accounts(root.path(), &cli);
    let world = World::new_on(root.path(), agents, "codex").await;
    let (thread, (session, on_codex)) = ask_session(&world, None).await;
    // Codex's rollout of the session, as the first account wrote it.
    let day = root.path().join("codex/sessions/2026/11/09");
    std::fs::create_dir_all(&day).unwrap();
    let rollout = day.join(format!("rollout-2026-11-09T10-00-00-{session}.jsonl"));
    let said = r#"{"type":"response_item","payload":{"type":"message"}}"#;
    let sealed =
        r#"{"type":"response_item","payload":{"type":"reasoning","encrypted_content":"x"}}"#;
    std::fs::write(&rollout, format!("{said}\n{sealed}\n")).unwrap();
    let switch = |harness: &str| {
        let params = json!({ "thread": thread, "harness": harness });
        world.call(world.person(), "agents.switch", params)
    };

    switch("work").await.unwrap();
    let (_, (again, on_work)) = ask_session(&world, Some(&thread)).await;
    assert_ne!(on_codex, on_work, "another account's process");
    assert_eq!(session, again, "the same session");
    let sessions = std::fs::read_link(root.path().join("work/sessions")).unwrap();
    assert_eq!(
        sessions,
        root.path().join("codex/sessions"),
        "a shadow home"
    );
    let left = std::fs::read_to_string(&rollout).unwrap();
    assert_eq!(
        left,
        format!("{said}\n"),
        "the first account's reasoning is gone"
    );

    // A turn on the account it is on keeps what that account wrote.
    std::fs::write(&rollout, format!("{said}\n{sealed}\n")).unwrap();
    ask_session(&world, Some(&thread)).await;
    assert!(
        std::fs::read_to_string(&rollout)
            .unwrap()
            .contains("reasoning")
    );
}

/// Banda's own Claude Code entry, with the adapters the engine found on
/// its host and a Node to run them on (ADR 0059; ADR 0062, step S1): a
/// Thread's process is the carried adapter on that Node, told where the
/// Project keeps Claude Code's sessions, which the shim in it reads (ADR
/// 0078, decision 3).
// Its Node is a `sh` script.
#[cfg(unix)]
#[tokio::test]
async fn a_threads_process_runs_the_carried_adapter_on_the_node_found_with_the_projects_sessions() {
    use banda_harnesses::carried::{Carried, Node};
    let root = tempfile::tempdir().unwrap();
    let adapters = root.path().join("adapters");
    std::fs::create_dir(&adapters).unwrap();
    // A stand-in of the Node the engine found: it writes how it was
    // started, then runs the fake agent in the adapter's place.
    let (node, told) = (root.path().join("node"), root.path().join("told"));
    let script = format!(
        "#!/bin/sh\nprintf '%s|%s|%s\\n' \"$1\" \"$BANDA_CLAUDE_SESSIONS\" \"$ELECTRON_RUN_AS_NODE\" >> '{}'\nexec '{}'\n",
        told.display(),
        fake_agent().display()
    );
    std::fs::write(&node, script).unwrap();
    std::fs::set_permissions(&node, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
    let claude = Harness {
        id: "claude".into(),
        name: "Claude Code".into(),
        short: None,
        command: "npx".into(),
        enabled: true,
        retired: None,
        login: None,
        named_at: None,
        args: Vec::new(),
        env: Default::default(),
        cli: None,
        of: None,
        kind: Default::default(),
        person: None,
        url: None,
        mark: None,
        icon: None,
        colour: None,
        shadows: None,
        carried: Some("claude-agent-acp.mjs".into()),
        record: None,
        cwd: None,
        holes: Holes::default(),
        credentials: Default::default(),
    };
    let harnesses = Harnesses::new(vec![claude]);
    harnesses.carry(Some(Carried {
        adapters: adapters.clone(),
        node: Node {
            program: node,
            electron: false,
        },
    }));
    let world = World::new_on(root.path(), Agents::new(harnesses), "claude").await;
    ask_session(&world, None).await;

    let told = std::fs::read_to_string(&told).unwrap();
    let file = adapters.join("claude-agent-acp.mjs").display().to_string();
    let sessions = project_data(root.path()).join("sessions").join("claude");
    let thread = format!("{file}|{}|", sessions.display());
    assert!(told.lines().any(|line| line == thread), "{told}");
    assert!(
        told.lines()
            .all(|line| line.starts_with(&format!("{file}|"))),
        "every start runs the carried adapter: {told}"
    );
}

impl World {
    /// The payloads of `thread`'s facts of `kind`, the first first.
    async fn events_of(&self, thread: &Value, kind: &str) -> Vec<Value> {
        let events = self.facts(kind).await.into_iter();
        let of = events.filter(|event| event.subject.as_deref() == thread.as_str());
        of.map(|event| event.payload).collect()
    }
}

#[tokio::test]
async fn an_agent_puts_off_its_own_thread_for_a_while() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (mine, view) = world.finish(None, "hello").await;
    let agent = agent_of(&view);
    let before = banda_kernel::now_ms();
    world
        .call(agent, "agents.later", json!({ "after": "30m" }))
        .await
        .unwrap();
    let later = world.later_of(&mine).await.unwrap();
    let until = later.until.unwrap();
    assert!(
        (before + 1_800_000..before + 1_810_000).contains(&until),
        "{until}"
    );
    assert_eq!(later.by, agent);
    let put_off = |who, params| world.call(who, "agents.later", params);
    let refused = put_off(world.person(), json!({ "after": "30m" })).await;
    assert!(refused.is_err(), "a Person names the Task");
    let refused = put_off(agent, json!({ "after": "soon" })).await;
    assert!(refused.is_err(), "no while it reads");
    let both = json!({ "after": "2h", "until": until });
    assert!(
        put_off(agent, both).await.is_err(),
        "after or until, not both"
    );
    // A year at most, and only the field's numbers: none overflows.
    for after in ["inf h", "1e300 d", "99999999999999999999d", "366d"] {
        let refused = put_off(agent, json!({ "after": after })).await.unwrap_err();
        assert_eq!(refused.code, Code::Invalid, "{after}");
    }
    let past_a_year = banda_kernel::now_ms() + 400 * 86_400_000;
    for until in [past_a_year, i64::MAX] {
        let refused = put_off(agent, json!({ "until": until })).await.unwrap_err();
        assert_eq!(refused.code, Code::Invalid, "{until}");
    }
    // It starts no turn: going on by itself is its Person's alone.
    let resume = json!({ "after": "2h", "resume": true });
    let refused = put_off(agent, resume).await.unwrap_err();
    assert_eq!(refused.code, Code::Forbidden, "{refused:?}");
    assert_eq!(world.later_of(&mine).await.unwrap().until, Some(until));
    // Its own, by default, it wakes too.
    world.call(agent, "agents.wake", json!({})).await.unwrap();
    let woke = world.later_of(&mine).await.unwrap().woke;
    assert_eq!(woke.map(|w| w.by), Some(Wake::Woken));
    let refused = world.call(world.person(), "agents.wake", json!({})).await;
    assert_eq!(
        refused.unwrap_err().code,
        Code::Invalid,
        "a Person names it"
    );
}

#[tokio::test]
async fn an_agent_leaves_its_persons_later_that_goes_on_alone() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (thread, view) = world.finish(None, "hello").await;
    let agent = agent_of(&view);
    let sent = world.send(Some(&thread), "flaky please").await;
    let failed = |v: &ThreadView| state(v, &sent["turn"]) == Some(TurnState::Failed);
    world.until(&thread, failed).await;
    let thread = &thread;
    let until = in_an_hour();
    let goes_on = json!({ "thread": thread, "resume": true, "until": until });
    world
        .call(world.person(), "agents.later", goes_on)
        .await
        .unwrap();

    // Put off again or woken, it would not go on: that is its Person's.
    for (method, params) in [
        ("agents.later", json!({ "after": "5m" })),
        ("agents.wake", json!({})),
    ] {
        let refused = world.call(agent, method, params).await.unwrap_err();
        assert_eq!(refused.code, Code::Forbidden, "{method}: {refused:?}");
    }
    let later = world.later_of(thread).await.unwrap();
    assert_eq!((later.until, later.woke), (Some(until), None));
    assert!(later.resume.is_some(), "it still goes on");

    // Woken by its Person, it goes on no more, and is the Agent's again.
    world
        .call(world.person(), "agents.wake", json!({ "thread": thread }))
        .await
        .unwrap();
    let again = json!({ "after": "5m" });
    world.call(agent, "agents.later", again).await.unwrap();
    assert_eq!(world.later_of(thread).await.unwrap().by, agent);
}

impl World {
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

/// Waits into the next millisecond, so what happens next is later than
/// what happened before by the engine's clock.
async fn a_moment() {
    tokio::time::sleep(Duration::from_millis(2)).await;
}

#[tokio::test]
async fn a_person_archives_a_thread_and_brings_it_back_and_nothing_moves_in_the_list() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (thread, view) = world.finish(None, "hello").await;
    let (later, _) = world.finish(None, "hi there").await;
    let person = world.person();
    let changed = world.changed(&thread).await;
    let order = |list: ThreadList| list.threads.iter().map(|t| t.thread.id).collect::<Vec<_>>();
    let before = order(world.threads().await);

    world.archive(person, &thread, true).await.unwrap();
    let listed = world.listed(&thread).await;
    let at = listed.archived.expect("the list says it is archived").at;
    assert!(at >= changed);
    assert!(listed.is_archived());
    assert_eq!(listed.thread.updated_at, changed, "a mark moves nothing");
    assert_eq!(order(world.threads().await), before);
    let archived = world.facts("thread.archived").await;
    assert_eq!(archived.len(), 1);
    // Its `at` is the event's own, the host's time.
    assert_eq!(archived[0].payload, json!({ "thread": thread }));
    assert_eq!((archived[0].at, archived[0].author), (at, person));
    assert!(!world.listed(&later).await.is_archived());
    // An Agent reads it in its `threads`, as the window does.
    let agent = agent_of(&view);
    let seen = world.call(agent, "agents.tasks", json!({})).await.unwrap();
    let theirs = seen["tasks"].as_array().unwrap();
    let theirs = theirs.iter().find(|t| t["id"] == thread).unwrap();
    assert_eq!(theirs["archived"], json!({ "at": at }));

    // Archived already, with nothing new since, it writes nothing.
    world.archive(person, &thread, true).await.unwrap();
    assert_eq!(world.listed(&thread).await.archived.unwrap().at, at);
    assert_eq!(world.facts("thread.archived").await.len(), 1);

    // An Agent's pass keeps it in its Project: there, if its Person
    // trusts it, it archives a Thread and brings it back as its Person
    // does (ADR 0162); in one they do not trust, it does neither.
    let as_agent = |archived: bool| {
        let method = if archived {
            "agents.archive"
        } else {
            "agents.unarchive"
        };
        world.by_pass(agent, method, json!({ "thread": thread }))
    };
    let trust = |trusted: bool| json!({ "project": world.project, "trusted": trusted });
    let untrusted = world.call_in(None, person, "projects.trust", trust(false));
    untrusted.await.unwrap();
    for archived in [true, false] {
        let refused = as_agent(archived).await.unwrap_err();
        assert_eq!(refused.code, Code::Forbidden, "{refused:?}");
    }
    assert!(world.listed(&thread).await.is_archived());
    let trusted = world.call_in(None, person, "projects.trust", trust(true));
    trusted.await.unwrap();
    as_agent(false).await.unwrap();
    assert!(!world.listed(&thread).await.is_archived());
    as_agent(true).await.unwrap();
    assert!(world.listed(&thread).await.is_archived());
    let theirs = world.facts("thread.archived").await;
    assert_eq!((theirs.len(), theirs[1].author), (2, agent));
    let nowhere = json!(banda_agents::model::ThreadId::new());
    let refused = world.archive(person, &nowhere, true).await.unwrap_err();
    assert_eq!(refused.code, Code::NotFound);

    world.archive(person, &thread, false).await.unwrap();
    let listed = world.listed(&thread).await;
    assert_eq!((listed.archived, listed.is_archived()), (None, false));
    assert_eq!(listed.thread.updated_at, changed);
    let back = world.facts("thread.unarchived").await;
    assert_eq!(back.len(), 2, "the Agent's and the Person's");
    assert_eq!(back[1].payload, json!({ "thread": thread }));
    // Back already, it stays so, and nothing is written.
    world.archive(person, &thread, false).await.unwrap();
    assert_eq!(world.facts("thread.unarchived").await.len(), 2);
    assert_eq!(order(world.threads().await), before);
}

#[tokio::test]
async fn a_person_pins_a_task_archive_takes_the_pin_off_and_a_later_keeps_it() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (thread, view) = world.finish(None, "hello").await;
    let person = world.person();
    let changed = world.changed(&thread).await;
    let pin = |who: Participant, pinned: bool| {
        world.call(
            who,
            "agents.pin",
            json!({ "thread": thread, "pinned": pinned }),
        )
    };

    pin(person, true).await.unwrap();
    let at = world
        .listed(&thread)
        .await
        .pinned
        .expect("the list says it");
    assert_eq!(
        world.changed(&thread).await,
        changed,
        "a mark moves nothing"
    );
    let pins = world.facts("thread.pinned").await;
    assert_eq!(pins.len(), 1);
    let pinned = json!({ "thread": thread, "pinned": true, "person": world.owner });
    assert_eq!(pins[0].payload, pinned);
    assert_eq!((pins[0].at, pins[0].author), (at, person));
    // Its card says it too, as the cards of every Project and machine do.
    let short = world.call(person, "agents.tasks", json!({ "short": true }));
    let short = short.await.unwrap();
    let card = short["cards"].as_array().unwrap();
    let card = card.iter().find(|c| c["task"] == thread).unwrap();
    assert_eq!(card["pinned"], json!(at));

    // Pinned again, it keeps its moment, and nothing is written.
    a_moment().await;
    pin(person, true).await.unwrap();
    assert_eq!(world.listed(&thread).await.pinned, Some(at));
    assert_eq!(world.facts("thread.pinned").await.len(), 1);

    // A Later keeps it.
    world
        .later(person, &thread, Some(in_an_hour()))
        .await
        .unwrap();
    assert_eq!(world.listed(&thread).await.pinned, Some(at));

    // An Agent of a Project its Person trusts pins as they do (ADR 0162);
    // of one they do not, it is refused.
    let agent = agent_of(&view);
    let as_agent = |pinned: bool| {
        let params = json!({ "thread": thread, "pinned": pinned });
        world.by_pass(agent, "agents.pin", params)
    };
    let trust = |trusted: bool| json!({ "project": world.project, "trusted": trusted });
    let untrusted = world.call_in(None, person, "projects.trust", trust(false));
    untrusted.await.unwrap();
    let refused = as_agent(false).await.unwrap_err();
    assert_eq!(refused.code, Code::Forbidden, "{refused:?}");
    assert_eq!(world.listed(&thread).await.pinned, Some(at));
    let trusted = world.call_in(None, person, "projects.trust", trust(true));
    trusted.await.unwrap();
    as_agent(false).await.unwrap();
    assert_eq!(world.listed(&thread).await.pinned, None);
    as_agent(true).await.unwrap();
    let theirs = world.facts("thread.pinned").await;
    assert_eq!((theirs.len(), theirs[2].author), (3, agent));
    let nowhere = json!(banda_agents::model::ThreadId::new());
    let params = json!({ "thread": nowhere, "pinned": true });
    let refused = world.call(person, "agents.pin", params).await.unwrap_err();
    assert_eq!(refused.code, Code::NotFound);

    // Archive takes it off: what is put away is not kept at hand.
    world.archive(person, &thread, true).await.unwrap();
    assert_eq!(world.listed(&thread).await.pinned, None);
    let pins = world.facts("thread.pinned").await;
    assert_eq!(pins.len(), 3, "the archive's own fact says it");
    // In Archive, it is refused a pin; brought back, it takes one.
    let refused = pin(person, true).await.unwrap_err();
    assert_eq!(refused.code, Code::Conflict, "{refused:?}");
    assert_eq!(world.listed(&thread).await.pinned, None);
    world.archive(person, &thread, false).await.unwrap();
    pin(person, true).await.unwrap();
    assert!(world.listed(&thread).await.pinned.is_some());
}

/// No count cuts a pinned Task: a `limit` lists the latest so many and
/// every pinned one besides, as its short cards do (#3279).
#[tokio::test]
async fn a_limit_keeps_every_pinned_task_besides_the_latest() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (old, _) = world.finish(None, "hello").await;
    let (latest, _) = world.finish(None, "hello").await;
    let person = world.person();
    let pin = |pinned: bool| {
        let params = json!({ "thread": old, "pinned": pinned });
        world.call(person, "agents.pin", params)
    };
    let (one, both) = (vec![latest.clone()], vec![latest, old.clone()]);
    let long = || async {
        let params = json!({ "limit": 1 });
        let listed = world.call(person, "agents.tasks", params).await.unwrap();
        let tasks = listed["tasks"].as_array().unwrap();
        tasks
            .iter()
            .map(|task| task["id"].clone())
            .collect::<Vec<_>>()
    };
    let short = || async {
        let params = json!({ "limit": 1, "short": true });
        let listed = world.call(person, "agents.tasks", params).await.unwrap();
        let cards = listed["cards"].as_array().unwrap();
        cards
            .iter()
            .map(|card| card["task"].clone())
            .collect::<Vec<_>>()
    };

    assert_eq!(long().await, one);
    pin(true).await.unwrap();
    assert_eq!(long().await, both);
    assert_eq!(short().await, both);
    // Its pin off, it is cut again.
    pin(false).await.unwrap();
    assert_eq!(long().await, one);
    assert_eq!(short().await, one);
}

/// What makes a Project's Copies in these tests (ADR 0145): a folder,
/// with a note of where it came from. A file `made.txt` in it, as the
/// fake agent's shell makes one, is work that is nowhere else.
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
        _: &Path,
        _: Arc<dyn banda_kernel::Environment>,
        copy: &banda_kernel::ProjectCopy,
        _: bool,
    ) -> Result<(), banda_kernel::Refusal> {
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
}

/// A Task started in a Copy works there (ADR 0145): the Copy is made for
/// it, named by its first words, its Harness's session opens in the
/// Copy's folder, and what its Agent writes is there, not in the
/// Project's. Its Copy stays its own: no message changes it.
#[tokio::test]
async fn a_task_started_in_a_copy_works_in_its_copys_folder_not_the_projects() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (thread, view) = world.finish_in_a_copy("on disk").await;
    let copies = world.copies().await;
    let [copy] = copies.as_slice() else {
        panic!("one Copy: {copies:?}")
    };
    assert!(copy.name.starts_with("on-disk-"), "{copy:?}");
    assert_eq!(view.thread.copy.as_deref(), Some(copy.name.as_str()));
    let started = world.facts("thread.started").await;
    assert_eq!(started[0].payload["copy"], json!(copy.name));
    // Its shell wrote in the Copy, and the Project's folder has none of it.
    assert!(copy.folder.join("made.txt").is_file());
    assert!(!world.folder().await.join("made.txt").exists());

    // One that works in the Project's folder names no Copy, and makes none.
    let (plain, view) = world.finish(None, "hello").await;
    assert_eq!(view.thread.copy, None);
    assert_eq!(world.copies().await.len(), 1);
    // The list says each one's, a Task put off for Later too.
    let hour = banda_kernel::now_ms() + 3_600_000;
    (world.later(world.person(), &plain, Some(hour)).await).unwrap();
    let listed = world.threads().await.threads;
    let copy_of = |task: &Value| {
        let found = listed.iter().find(|one| json!(one.thread.id) == *task);
        found.unwrap().thread.copy.clone()
    };
    assert_eq!(copy_of(&thread), Some(copy.name.clone()));
    assert_eq!(copy_of(&plain), None);
    // A Copy is chosen as a Task starts.
    for task in [&thread, &plain] {
        let params = json!({ "thread": task, "text": "more", "copy": true });
        let refused = (world.call(world.person(), "agents.send", params))
            .await
            .unwrap_err();
        assert_eq!(refused.code, Code::Invalid, "{refused:?}");
    }
}

/// A Task whose Copy's folder was removed by hand goes on: its next turn
/// makes the Copy again from its branch, and works there.
#[tokio::test]
async fn a_task_whose_copy_was_removed_by_hand_goes_on_in_it_made_again() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (thread, _) = world.finish_in_a_copy("on disk").await;
    let copies = world.copies().await;
    let [copy] = copies.as_slice() else {
        panic!("one Copy: {copies:?}")
    };
    std::fs::remove_dir_all(&copy.folder).unwrap();

    let sent = world.send(Some(&thread), "on disk").await;
    let view = world
        .until(&thread, |v| {
            state(v, &sent["turn"])
                .is_some_and(|s| s != TurnState::Queued && s != TurnState::Running)
        })
        .await;
    assert_eq!(state(&view, &sent["turn"]), Some(TurnState::Done));
    assert!(copy.folder.join("of").is_file(), "made again");
    assert!(copy.folder.join("made.txt").is_file(), "and worked in");
    assert_eq!(world.copies().await, copies, "the same Copy");
}

/// The files a turn in a Copy changed are named from the Copy's folder,
/// the one its Task works in, as git there names them.
#[tokio::test]
async fn a_turn_in_a_copy_names_the_files_it_changed_from_the_copys_folder() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let params = json!({ "harness": world.harness, "text": "sub-agents edit", "copy": true });
    let sent = (world.call(world.person(), "agents.send", params))
        .await
        .unwrap();
    (world.until(&sent["task"], |v| {
        !ongoing(v, &sent["turn"]) && lanes_ended(v, 1)
    }))
    .await;
    let params = json!({ "thread": sent["task"], "turn": sent["turn"] });
    let changed = world.call(world.person(), "agents.changes", params).await;
    let changed = changed.unwrap();
    let paths: Vec<_> = (changed["files"].as_array().unwrap().iter())
        .map(|file| file["path"].clone())
        .collect();
    assert_eq!(paths, [json!("src/util.ts")], "{changed}");
}

/// A Task in a Copy goes to no other Project of this machine, as
/// `agents.may_move_here` says before the move's dialog lets it be asked; one
/// in the Project's folder may (ADR 0150, decision 4).
#[tokio::test]
async fn a_task_in_a_copy_may_not_move_to_another_project_here_and_says_so_before() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (copied, _) = world.finish_in_a_copy("hello there").await;
    let (plain, _) = world.finish(None, "hello").await;
    let may = |thread: &Value| {
        world.call(
            world.person(),
            "agents.may_move_here",
            json!({ "thread": thread }),
        )
    };
    let refused = may(&copied).await.unwrap_err();
    assert_eq!(refused.code, Code::Conflict, "{refused:?}");
    assert!(refused.message.contains("Copy"), "{refused:?}");
    may(&plain).await.unwrap();
    let gone = may(&json!(banda_kernel::ProjectId::new()))
        .await
        .unwrap_err();
    assert_eq!(gone.code, Code::NotFound);
}

/// A Project whose settings say so starts a new Task in a Copy when
/// nobody says where (ADR 0145, decision 1); one that says `copy: false`
/// works in the folder all the same, and where a Copy cannot be made the
/// Task starts in the folder.
#[tokio::test]
async fn a_new_task_starts_as_its_projects_settings_say_unless_it_is_said() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let set = json!({ "project": world.project, "starts_in_copy": true });
    let updated = (world.kernel)
        .call(
            world.person(),
            "projects.update",
            None,
            Some(CommandId::new()),
            set,
        )
        .await
        .unwrap();
    assert_eq!(updated["starts_in_copy"], true);

    let (_, view) = world.finish(None, "hello").await;
    assert!(view.thread.copy.is_some(), "as its Project says");
    let params = json!({ "harness": world.harness, "text": "hello", "copy": false });
    let sent = world
        .call(world.person(), "agents.send", params)
        .await
        .unwrap();
    let view = world.thread(&sent["task"]).await;
    assert_eq!(view.thread.copy, None, "as it was said");
    // No Copy can be made here: in the folder, and no refusal.
    std::fs::write(world.folder().await.join("plain"), "").unwrap();
    let (_, view) = world.finish(None, "hello").await;
    assert_eq!(view.thread.copy, None);
}

/// The pass of a Task's session in a Copy names the Copy (ADR 0145,
/// decision 7), so what its Agent's tools ask of Banda acts there; the
/// process's, which every Task of its Harness shares, names none, and one
/// that works in the Project's folder names none either.
#[tokio::test]
async fn the_pass_of_a_session_in_a_copy_names_its_copy() {
    let root = tempfile::tempdir().unwrap();
    let shells = root.path().join("shells.json");
    let pipe = Pipe {
        program: PathBuf::from("/bin/banda"),
        engine: "ws://127.0.0.1:4000/ws".to_owned(),
        facts: "# Banda",
        named: None,
    };
    let fake = harnesses_with(&[("FAKE_AGENT_SHELLS", shells.to_str().unwrap())]);
    let agents = (Agents::new(fake).piped(pipe)).idle_after(Duration::from_secs(5));
    let world = World::new_with(root.path(), agents).await;
    let copy_of = |which: &str| -> Option<String> {
        let told: Value = serde_json::from_slice(&std::fs::read(&shells).unwrap()).unwrap();
        let pass = told[which]["BANDA_TOKEN"].as_str().expect("a pass");
        world.kernel.caller(pass).expect("its caller").copy
    };
    let (_, view) = world.finish_in_a_copy("hello").await;
    let name = view.thread.copy.clone().expect("its Copy");
    assert_eq!(copy_of("session"), Some(name.clone()));
    assert_eq!(copy_of("process"), None);
    // Its Agent is told so (ADR 0165, decision 3).
    let told: Value = serde_json::from_slice(&std::fs::read(&shells).unwrap()).unwrap();
    let in_copy = format!("It works in the Copy {name:?} of the Project's folder");
    assert!(
        told["prompt"].as_str().unwrap().contains(&in_copy),
        "{told}"
    );

    world.finish(None, "hello").await;
    assert_eq!(copy_of("session"), None);
}

/// A Copy this App made that no Task works in is found as its Project
/// opens (ADR 0145, decision 5): one whose Task's delete the engine's stop
/// cut short, or whose Task was never written. With nothing in it, it
/// goes; with work that is nowhere else, it stays. One a Task works in,
/// and one just made, are left.
#[test]
fn a_copy_no_task_works_in_is_removed_as_its_project_opens_unless_it_has_work() {
    let root = tempfile::tempdir().unwrap();
    // The Project's store, once the Project is there.
    let store = || project_data(root.path()).join("project.sqlite3");
    across_a_restart(
        root.path(),
        || Agents::new(harnesses()),
        async |world| {
            let (_, clean) = world.finish_in_a_copy("hello").await;
            let (_, worked) = world.finish_in_a_copy("on disk").await;
            let (_, used) = world.finish_in_a_copy("hello again").await;
            let (_, fresh) = world.finish_in_a_copy("hello anew").await;
            let name = |view: &ThreadView| view.thread.copy.clone().unwrap();
            let names = [&clean, &worked, &used, &fresh].map(name);
            // As after a stop: the first two and the last have no Task,
            // and all but the last were made long ago.
            let sql = rusqlite::Connection::open(store()).unwrap();
            sql.busy_timeout(Duration::from_secs(5)).unwrap();
            let [clean, worked, used, fresh] = &names;
            sql.execute(
                "UPDATE agents_threads SET copy = NULL WHERE copy IN (?1, ?2, ?3)",
                [clean, worked, fresh],
            )
            .unwrap();
            // A Task written leaves nothing to settle.
            let kept: i64 = sql
                .query_row("SELECT COUNT(*) FROM agents_copies", [], |row| row.get(0))
                .unwrap();
            assert_eq!(kept, 0);
            let now = banda_kernel::now_ms();
            for (name, at) in [(clean, 0), (worked, 0), (used, 0), (fresh, now)] {
                sql.execute(
                    "INSERT INTO agents_copies (name, made_at) VALUES (?1, ?2)",
                    rusqlite::params![name, at],
                )
                .unwrap();
            }
            names
        },
        async |world, [clean, worked, used, fresh]| {
            let left = async || -> Vec<String> {
                let copies = world.copies().await;
                copies.into_iter().map(|copy| copy.name).collect()
            };
            for _ in 0..300 {
                if !left().await.contains(&clean) {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
            let mut now = left().await;
            now.sort();
            let mut kept = vec![worked.clone(), used, fresh.clone()];
            kept.sort();
            assert_eq!(now, kept);
            // Each was settled once: the one kept for its work is the
            // Project's now, and the one just made waits.
            let sql = rusqlite::Connection::open(store()).unwrap();
            sql.busy_timeout(Duration::from_secs(5)).unwrap();
            for _ in 0..300 {
                let left: Vec<String> = sql
                    .prepare("SELECT name FROM agents_copies ORDER BY name")
                    .unwrap()
                    .query_map([], |row| row.get(0))
                    .unwrap()
                    .collect::<Result<_, _>>()
                    .unwrap();
                if left == [fresh.clone()] {
                    return;
                }
                assert!(left.contains(&fresh), "{left:?}");
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
            panic!("the Copy kept for its work, {worked}, was not settled");
        },
    );
}

/// Deleting a Task removes its Copy when nothing would be lost; one with
/// work that is nowhere else stays, unless its Person says it goes too
/// (ADR 0145, decision 5). And a Task in a Copy does not move to another
/// Project.
#[tokio::test]
async fn deleting_a_task_removes_its_copy_only_when_nothing_is_lost_unless_its_person_says() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let person = world.person();
    let gone = async |name: String| {
        for _ in 0..200 {
            if !world.copies().await.iter().any(|one| one.name == name) {
                return true;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        false
    };
    // Nothing in it: it goes with its Task.
    let (clean, view) = world.finish_in_a_copy("hello").await;
    let name = view.thread.copy.clone().unwrap();
    world.archive(person, &clean, true).await.unwrap();
    world.delete(person, &clean).await.unwrap();
    assert!(gone(name).await);

    // With work that is nowhere else: it stays, its folder too.
    let (worked, view) = world.finish_in_a_copy("on disk").await;
    let name = view.thread.copy.clone().unwrap();
    world.archive(person, &worked, true).await.unwrap();
    world.delete(person, &worked).await.unwrap();
    tokio::time::sleep(Duration::from_millis(300)).await;
    let kept = world.copies().await;
    assert_eq!(kept.len(), 1, "{kept:?}");
    assert!(kept[0].folder.join("made.txt").is_file());

    // Its Person says it goes too.
    let (lost, view) = world.finish_in_a_copy("on disk").await;
    let name_lost = view.thread.copy.clone().unwrap();
    assert_ne!(name_lost, name);
    world.archive(person, &lost, true).await.unwrap();
    let ask = json!({ "thread": lost, "lose": true });
    world.call(person, "agents.delete", ask).await.unwrap();
    assert!(gone(name_lost).await);
}

impl World {
    /// `who` deletes `thread` for good.
    async fn delete(
        &self,
        who: Participant,
        thread: &Value,
    ) -> Result<Value, banda_kernel::Refusal> {
        self.call(who, "agents.delete", json!({ "thread": thread }))
            .await
    }
}

#[tokio::test]
async fn a_thread_at_work_or_that_asks_cannot_be_archived_nor_deleted() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let person = world.person();
    let asks = world.send(None, "please ask first").await;
    world.until(&asks["task"], asking).await;
    let works = world.send(None, "wait for me").await;
    let thread = &works["task"];
    world
        .until(thread, |v| {
            state(v, &works["turn"]) == Some(TurnState::Running)
        })
        .await;

    // Each is refused, in words that say why.
    for (each, why) in [(&asks["task"], "answer it"), (thread, "at work")] {
        let archived = world.archive(person, each, true).await.unwrap_err();
        let deleted = world.delete(person, each).await.unwrap_err();
        for refused in [archived, deleted] {
            assert_eq!(refused.code, Code::Conflict, "{refused:?}");
            assert!(refused.message.contains(why), "{}", refused.message);
        }
    }
    assert!(world.listed(thread).await.archived.is_none());
    assert!(world.facts("thread.archived").await.is_empty());
    assert!(world.facts("thread.deleted").await.is_empty());
}

/// A Task's `can` in the list says what its Person may do with it, as its
/// commands decide it (P1-11): each command is tried after the list is
/// read, so one rule asked two ways is held equal; and the last
/// `thread.stands` said of it says the same, so the list follows it with
/// no read. An Agent reads none.
#[tokio::test]
async fn a_task_s_can_in_the_list_says_what_its_commands_do() {
    use banda_agents::model::TaskCan;
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let person = world.person();
    // `thread`'s `can` as listed, and each command tried on it after: a
    // pin and an archive are taken back, so the next is tried on the same
    // state, and the delete goes last.
    let held = async |thread: &Value| {
        let can = world.listed(thread).await.can;
        let can = can.expect("a Person reads what they may do");
        stands_said(&world, thread).await;
        let said = world.facts("thread.stands").await;
        let last = said.iter().rfind(|fact| fact.payload["thread"] == *thread);
        assert_eq!(last.unwrap().payload["can"], json!(can), "{thread}");
        let pin = async |pinned: bool| {
            let params = json!({ "thread": thread, "pinned": pinned });
            world.call(person, "agents.pin", params).await
        };
        let pinned = pin(true).await.is_ok();
        if pinned {
            pin(false).await.unwrap();
        }
        let was = world.listed(thread).await.is_archived();
        let archived = world.archive(person, thread, true).await.is_ok();
        if archived && !was {
            world.archive(person, thread, false).await.unwrap();
        }
        let deleted = world.delete(person, thread).await.is_ok();
        let done = TaskCan {
            archive: archived,
            delete: deleted,
            pin: pinned,
        };
        assert_eq!(can, done, "{thread}");
        can
    };
    let all = |archive, delete, pin| TaskCan {
        archive,
        delete,
        pin,
    };

    // At rest, it is archived and pinned; not deleted outside Archive.
    let (idle, view) = world.finish(None, "hello").await;
    assert_eq!(held(&idle).await, all(true, false, true));
    // In Archive, it is deleted; never pinned.
    let (away, _) = world.finish(None, "put it away").await;
    world.archive(person, &away, true).await.unwrap();
    assert_eq!(held(&away).await, all(true, true, false));
    // Their main Arc is neither archived nor deleted.
    let (main, _) = world.finish(None, "keep it all in view").await;
    arc_by(&world, person, world.project, &main, true)
        .await
        .unwrap();
    world.until(&main, |v| v.thread.main).await;
    assert_eq!(held(&main).await, all(false, false, true));
    // One that asks, and one at work, are put away by neither.
    let asks = world.send(None, "please ask first").await;
    world.until(&asks["task"], asking).await;
    assert_eq!(held(&asks["task"]).await, all(false, false, true));
    let works = world.send(None, "wait for me").await;
    let running = |v: &ThreadView| state(v, &works["turn"]) == Some(TurnState::Running);
    world.until(&works["task"], running).await;
    assert_eq!(held(&works["task"]).await, all(false, false, true));

    // An Agent reads no `can`: what it may do its pass says.
    let read = world.call(agent_of(&view), "agents.tasks", json!({})).await;
    let list: ThreadList = serde_json::from_value(read.unwrap()).unwrap();
    assert!(list.threads.iter().all(|listed| listed.can.is_none()));
}

#[tokio::test]
async fn a_person_deletes_a_thread_and_it_leaves_every_list_and_the_project() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (thread, view) = world.finish(None, "hello").await;
    let (other, theirs) = world.finish(None, "hi there").await;
    let person = world.person();
    world.archive(person, &thread, true).await.unwrap();

    // Only a Person deletes a Thread: not its own Agent, nor another's.
    for agent in [agent_of(&view), agent_of(&theirs)] {
        let refused = world.delete(agent, &thread).await.unwrap_err();
        assert_eq!(refused.code, Code::Forbidden, "{refused:?}");
    }
    assert!(world.listed(&thread).await.is_archived());
    assert!(world.facts("thread.deleted").await.is_empty());

    world.delete(person, &thread).await.unwrap();
    let listed = |list: ThreadList| list.threads.iter().map(|t| json!(t.thread.id)).collect();
    let ids: Vec<Value> = listed(world.threads().await);
    assert_eq!(ids, std::slice::from_ref(&other));
    // An Agent reads it gone in its `threads` too, and no one reads it.
    let seen = world
        .call(agent_of(&theirs), "agents.tasks", json!({}))
        .await
        .unwrap();
    let ids: Vec<Value> = listed(serde_json::from_value(seen).unwrap());
    assert_eq!(ids, std::slice::from_ref(&other));
    let gone = world
        .call(person, "agents.task", json!({ "thread": thread }))
        .await
        .unwrap_err();
    assert_eq!(gone.code, Code::NotFound);

    // One fact says so, of the Thread, by its Person; the log keeps what
    // it said before, as after a rewind.
    let deleted = world.facts("thread.deleted").await;
    assert_eq!(deleted.len(), 1);
    assert_eq!(deleted[0].payload, json!({ "thread": thread }));
    assert_eq!(deleted[0].subject.as_deref(), thread.as_str());
    assert_eq!(deleted[0].author, person);
    let posted = world.facts("message.posted").await;
    assert!(
        posted
            .iter()
            .any(|e| e.subject.as_deref() == thread.as_str())
    );

    // Gone already, or never there, it is not found.
    let again = world.delete(person, &thread).await.unwrap_err();
    assert_eq!(again.code, Code::NotFound);
    let nowhere = json!(banda_agents::model::ThreadId::new());
    let refused = world.delete(person, &nowhere).await.unwrap_err();
    assert_eq!(refused.code, Code::NotFound);
    assert_eq!(world.facts("thread.deleted").await.len(), 1);

    // The other Thread goes on as before. Archived, and written to after,
    // it left Archive, so a Delete chosen there is refused and keeps what
    // came.
    world.archive(person, &other, true).await.unwrap();
    a_moment().await;
    let (_, view) = world.finish(Some(&other), "still here?").await;
    assert_eq!(view.turns.len(), 2);
    let refused = world.delete(person, &other).await.unwrap_err();
    assert_eq!(refused.code, Code::Conflict, "{refused:?}");
    assert!(
        refused.message.contains("not in Archive"),
        "{}",
        refused.message
    );
    assert_eq!(world.facts("thread.deleted").await.len(), 1);
    assert_eq!(world.thread(&other).await.turns.len(), 2);
}

#[tokio::test]
async fn a_deleted_thread_takes_back_what_waits_in_it_and_the_thread_that_asked_hears_so() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let person = world.person();
    let (a, asking) = world.finish(None, "hello").await;
    let works = world.send(None, "wait for me").await;
    let thread = &works["task"];
    world
        .until(thread, |v| {
            state(v, &works["turn"]) == Some(TurnState::Running)
        })
        .await;
    let waiting = world.send(Some(thread), "and then this").await;

    // Stopped, its queue is held, and A's Agent writes into it too.
    world.on_turn("agents.stop", &works["turn"]).await.unwrap();
    world
        .until(thread, |v| {
            state(v, &works["turn"]) == Some(TurnState::Stopped)
        })
        .await;
    let asked = world
        .write(agent_of(&asking), Some(thread), "count the files")
        .await
        .unwrap();
    // It is told so: its turn waits for that Task's Person.
    let paused = asked["paused"].as_str().unwrap_or_default();
    assert!(paused.contains("until its Person"), "{asked}");
    assert_eq!(waiting["paused"], Value::Null, "nothing held it then");
    world.archive(person, thread, true).await.unwrap();

    // Deleted from Archive, it goes with what waited in it.
    world.delete(person, thread).await.unwrap();
    let left = world.threads().await.threads;
    assert!(left.iter().all(|t| json!(t.thread.id) != *thread));
    for turn in [&waiting["turn"], &asked["turn"]] {
        let gone = world.on_turn("agents.withdraw", turn).await;
        assert_eq!(gone.unwrap_err().code, Code::NotFound);
    }
    assert!(world.facts("thread.unarchived").await.is_empty());
    // A hears back, as from a withdraw, and goes on (ADR 0019).
    let view = world.until(&a, settled(2)).await;
    let said = texts(&view);
    let answer = "message: Its turn ended withdrawn.".to_owned();
    assert!(said.contains(&answer), "{said:?}");
}

#[tokio::test]
async fn archiving_wakes_a_put_off_thread_and_a_later_takes_it_out_of_archive() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (thread, view) = world.finish(None, "hello").await;
    let person = world.person();
    world
        .later(person, &thread, Some(in_an_hour()))
        .await
        .unwrap();
    world.archive(person, &thread, true).await.unwrap();
    assert_eq!(world.woke(&thread).await, Some(Wake::Woken));
    assert!(world.listed(&thread).await.is_archived());
    // It woke, then was archived, in the one command.
    let woke = world.facts("thread.woke").await;
    let archived = world.facts("thread.archived").await;
    assert_eq!(woke[0].seq + 1, archived[0].seq);

    // Put off again, it leaves Archive, whoever puts it off.
    world
        .later(person, &thread, Some(in_an_hour()))
        .await
        .unwrap();
    let listed = world.listed(&thread).await;
    assert_eq!(listed.archived, None);
    assert_eq!(world.woke(&thread).await, None, "it sleeps");
    let back = world.facts("thread.unarchived").await;
    assert_eq!((back.len(), back[0].author), (1, person));
    world.archive(person, &thread, true).await.unwrap();
    let agent = agent_of(&view);
    world
        .later(agent, &thread, Some(in_an_hour()))
        .await
        .unwrap();
    assert_eq!(world.listed(&thread).await.archived, None);
    let back = world.facts("thread.unarchived").await;
    assert_eq!((back.len(), back[1].author), (2, agent));
    // A Later of a Thread not archived writes no such fact.
    world
        .later(person, &thread, Some(in_an_hour()))
        .await
        .unwrap();
    assert_eq!(world.facts("thread.unarchived").await.len(), 2);
}

#[tokio::test]
async fn anything_new_after_the_archive_brings_the_thread_back() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (thread, _) = world.finish(None, "remember apples").await;
    let person = world.person();
    world.archive(person, &thread, true).await.unwrap();
    let at = world.listed(&thread).await.archived.unwrap().at;

    // A new turn takes the mark off.
    a_moment().await;
    let (_, view) = world.finish(Some(&thread), "remember pears").await;
    let listed = world.listed(&thread).await;
    assert_eq!(listed.archived, None);
    assert!(listed.thread.updated_at > at);
    assert!(!listed.is_archived());
    let back = world.facts("thread.unarchived").await;
    assert_eq!((back.len(), back[0].author), (1, person));

    // Archived again, it is archived from now.
    world.archive(person, &thread, true).await.unwrap();
    let listed = world.listed(&thread).await;
    assert!(listed.archived.unwrap().at > at && listed.is_archived());
    assert_eq!(world.facts("thread.archived").await.len(), 2);

    // Taken back to before a message, it changes nothing a list orders
    // by, so it stays archived; the message sent again brings it back.
    let pears = view.turns[1].id;
    world
        .call(person, "agents.rewind", json!({ "turn": pears }))
        .await
        .unwrap();
    assert!(world.listed(&thread).await.is_archived());
    a_moment().await;
    let sent = world.send(Some(&thread), "remember plums").await;
    assert!(!world.listed(&thread).await.is_archived());
    world.ended(&sent).await;
    assert!(!world.listed(&thread).await.is_archived());

    // Back, its time opens a turn, as one in Archive has none (#3197).
    let turns = world.thread(&thread).await.turns.len();
    let wait = json!({ "after": "0.01m" });
    world
        .call(agent_of(&view), "agents.wait", wait)
        .await
        .unwrap();
    world.until(&thread, |v| v.turns.len() == turns + 1).await;
}

#[tokio::test]
async fn a_window_moves_the_archives_it_kept_to_the_host_once() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let person = world.person();
    let (kept, view) = world.finish(None, "hello").await;
    let (marked, _) = world.finish(None, "hello again").await;
    let (sleeps, _) = world.finish(None, "good night").await;
    world.archive(person, &marked, true).await.unwrap();
    let marked_at = world.listed(&marked).await.archived.unwrap().at;
    world
        .later(person, &sleeps, Some(in_an_hour()))
        .await
        .unwrap();
    let changed = world.every_changed().await;
    let nowhere = json!(banda_agents::model::ThreadId::new());
    // By ID only: the host stamps the moment (ADR 0096, decision 7).
    let marks = json!({ "archived": [
        // Moved, archived from now.
        kept,
        // The host's own mark stays.
        marked,
        // A Thread it does not know.
        nowhere,
        // One that sleeps.
        sleeps,
        // The same one twice.
        kept,
    ] });

    // Only a Person moves them.
    let agent = agent_of(&view);
    let call = |who| world.call(who, "agents.import_marks", marks.clone());
    assert_eq!(call(agent).await.unwrap_err().code, Code::Forbidden);
    assert_eq!(world.listed(&kept).await.archived, None);

    a_moment().await;
    let before = banda_kernel::now_ms();
    assert_eq!(call(person).await.unwrap(), json!({ "count": 1 }));
    let after = banda_kernel::now_ms();
    let listed = world.listed(&kept).await;
    let at = listed.archived.unwrap().at;
    assert!((before..=after).contains(&at), "{at}");
    assert!(listed.is_archived());
    assert_eq!(world.listed(&marked).await.archived.unwrap().at, marked_at);
    assert_eq!(world.listed(&sleeps).await.archived, None);
    assert_eq!(world.every_changed().await, changed, "nothing moved");

    // One fact, of no one Thread, says marks moved; the list reads again.
    let moved = world.facts("marks.moved").await;
    assert_eq!(moved.len(), 1);
    assert_eq!(
        (&moved[0].payload, &moved[0].subject, moved[0].at),
        (&json!({}), &None, at)
    );
    assert_eq!(
        world.facts("thread.archived").await.len(),
        1,
        "the one by hand"
    );

    // Moved again, nothing moves, and nothing is said.
    assert_eq!(call(person).await.unwrap(), json!({ "count": 0 }));
    let nothing = world.call(person, "agents.import_marks", json!({})).await;
    assert_eq!(nothing.unwrap(), json!({ "count": 0 }));
    assert_eq!(world.facts("marks.moved").await.len(), 1);
}

#[tokio::test]
async fn an_import_leaves_a_thread_at_work_or_that_asks() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let person = world.person();
    let asks = world.send(None, "please ask first").await;
    world.until(&asks["task"], asking).await;
    let works = world.send(None, "wait for me").await;
    world
        .until(&works["task"], |v| {
            state(v, &works["turn"]) == Some(TurnState::Running)
        })
        .await;

    let marks = json!({ "archived": [asks["task"], works["task"]] });
    let moved = world.call(person, "agents.import_marks", marks).await;
    assert_eq!(moved.unwrap(), json!({ "count": 0 }));
    assert_eq!(world.listed(&asks["task"]).await.archived, None);
    assert_eq!(world.listed(&works["task"]).await.archived, None);
    assert!(world.facts("marks.moved").await.is_empty());
}

#[tokio::test]
async fn an_import_too_big_or_with_marks_this_host_does_not_know_is_refused() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let person = world.person();
    let (thread, _) = world.finish(None, "hello").await;

    // At most 10,000 marks at once, as many as a window kept.
    let mut many = vec![thread.clone()];
    many.extend((0..10_000).map(|_| json!(banda_agents::model::ThreadId::new())));
    let marks = json!({ "archived": many });
    let refused = world.call(person, "agents.import_marks", marks).await;
    assert_eq!(refused.unwrap_err().code, Code::Invalid);
    many.pop();
    let marks = json!({ "archived": many });
    let moved = world.call(person, "agents.import_marks", marks).await;
    assert_eq!(moved.unwrap(), json!({ "count": 1 }));

    // As many seen marks again, which a window keeps fewer of.
    let seen = (0..=10_000).map(|_| {
        let thread = banda_agents::model::ThreadId::new().to_string();
        (thread, json!(TurnId::new()))
    });
    let marks = json!({ "seen": seen.collect::<serde_json::Map<_, _>>() });
    let refused = world.call(person, "agents.import_marks", marks).await;
    assert_eq!(refused.unwrap_err().code, Code::Invalid);

    // A newer window's marks are refused, not dropped unread (ADR 0096,
    // decision 8), so that window keeps them to send again.
    let (other, _) = world.finish(None, "hi there").await;
    let marks = json!({ "archived": [other], "pinned": [] });
    let refused = world.call(person, "agents.import_marks", marks).await;
    assert_eq!(refused.unwrap_err().code, Code::Invalid);
    assert_eq!(world.listed(&other).await.archived, None);
}

impl World {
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

    /// The turn at `index` of `thread`, the first first.
    async fn turn_at(&self, thread: &Value, index: usize) -> Value {
        json!(self.thread(thread).await.turns[index].id)
    }

    /// A window moves the marks it kept: `seen`, each Thread's turn, and
    /// `archived`. Says how many moved.
    async fn import(&self, seen: &[(&Value, &Value)], archived: &[&Value]) -> Value {
        let seen = seen.iter().map(|(thread, turn)| {
            let thread = thread.as_str().unwrap().to_owned();
            (thread, (*turn).clone())
        });
        let seen = seen.collect::<serde_json::Map<_, _>>();
        let marks = json!({ "seen": seen, "archived": archived });
        let moved = self.call(self.person(), "agents.import_marks", marks);
        moved.await.unwrap()["count"].clone()
    }
}

#[tokio::test]
async fn a_person_marks_a_thread_read_forward_only_and_nothing_moves_in_the_list() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let person = world.person();
    let (thread, _) = world.finish(None, "hello").await;
    let (_, view) = world.finish(Some(&thread), "hello again").await;
    let (first, second) = (json!(view.turns[0].id), json!(view.turns[1].id));
    let (other, _) = world.finish(None, "hi there").await;
    let changed = world.changed(&thread).await;
    let order = |list: ThreadList| list.threads.iter().map(|t| t.thread.id).collect::<Vec<_>>();
    let before = order(world.threads().await);
    assert_eq!(world.seen(&thread).await, None, "none seen yet");

    world.read(person, &thread, Some(&first)).await.unwrap();
    assert_eq!(world.seen(&thread).await, Some(first.clone()));
    let seen = world.facts("thread.seen").await;
    assert_eq!(seen.len(), 1);
    let payload = json!({ "thread": thread, "turn": first, "person": world.owner });
    assert_eq!(seen[0].payload, payload);
    assert_eq!(seen[0].author, person);
    world.read(person, &thread, Some(&second)).await.unwrap();
    assert_eq!(world.seen(&thread).await, Some(second.clone()));

    // The turn it holds, an older one, one of another Thread and one that
    // is no turn at all change nothing, and nothing is written.
    let elsewhere = world.turn_at(&other, 0).await;
    let nowhere = json!(TurnId::new());
    for turn in [&second, &first, &elsewhere, &nowhere] {
        world.read(person, &thread, Some(turn)).await.unwrap();
    }
    assert_eq!(world.seen(&thread).await, Some(second.clone()));
    assert_eq!(world.seen(&other).await, None);
    assert_eq!(world.facts("thread.seen").await.len(), 2);
    assert_eq!(
        world.changed(&thread).await,
        changed,
        "a mark moves nothing"
    );
    assert_eq!(order(world.threads().await), before);

    // An Agent reads it in its `threads`, as the window does.
    let agent = agent_of(&view);
    let listed = world.call(agent, "agents.tasks", json!({})).await;
    let listed = listed.unwrap();
    let theirs = listed["tasks"].as_array().unwrap();
    let theirs = theirs.iter().find(|t| t["id"] == thread).unwrap();
    assert_eq!(theirs["seen"], second);

    // Only a Person marks a Thread read or unread.
    let refused = world.read(agent, &thread, None).await.unwrap_err();
    assert_eq!(refused.code, Code::Forbidden, "{refused:?}");
    let refused = world.unread(agent, &thread).await.unwrap_err();
    assert_eq!(refused.code, Code::Forbidden, "{refused:?}");
    assert_eq!(world.seen(&thread).await, Some(second.clone()));
    let no_thread = json!(banda_agents::model::ThreadId::new());
    let refused = world.read(person, &no_thread, None).await.unwrap_err();
    assert_eq!(refused.code, Code::NotFound);
    let refused = world.unread(person, &no_thread).await.unwrap_err();
    assert_eq!(refused.code, Code::NotFound);

    // Unread, it has none; unread again, nothing is written.
    world.unread(person, &thread).await.unwrap();
    assert_eq!(world.seen(&thread).await, None);
    let unseen = world.facts("thread.unseen").await;
    assert_eq!(unseen.len(), 1);
    let payload = json!({ "thread": thread, "person": world.owner });
    assert_eq!(unseen[0].payload, payload);
    world.unread(person, &thread).await.unwrap();
    assert_eq!(world.facts("thread.unseen").await.len(), 1);
    assert_eq!(world.changed(&thread).await, changed);

    // Read with no turn, its latest that ended is seen.
    world.read(person, &thread, None).await.unwrap();
    assert_eq!(world.seen(&thread).await, Some(second));
    assert_eq!(order(world.threads().await), before);
}

#[tokio::test]
async fn a_turn_that_has_not_ended_is_never_seen() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let person = world.person();
    let works = world.send(None, "wait for me").await;
    let thread = &works["task"];
    world
        .until(thread, |v| {
            state(v, &works["turn"]) == Some(TurnState::Running)
        })
        .await;
    world
        .read(person, thread, Some(&works["turn"]))
        .await
        .unwrap();
    // Read with no turn, it has none that ended to see.
    world.read(person, thread, None).await.unwrap();
    assert_eq!(world.seen(thread).await, None);
    assert!(world.facts("thread.seen").await.is_empty());

    // With a later turn running, read with no turn sees the latest that
    // ended, not the running one.
    let (ended, _) = world.finish(None, "hello").await;
    let first = world.turn_at(&ended, 0).await;
    world.waiting(Some(&ended)).await;
    world.read(person, &ended, None).await.unwrap();
    assert_eq!(world.seen(&ended).await, Some(first));
}

#[tokio::test]
async fn a_rewind_that_takes_the_seen_turn_out_clears_it() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let person = world.person();
    let (thread, _) = world.finish(None, "remember apples").await;
    world.finish(Some(&thread), "remember pears").await;
    let (apples, pears) = (
        world.turn_at(&thread, 0).await,
        world.turn_at(&thread, 1).await,
    );
    let rewind = |turn: &Value| world.call(person, "agents.rewind", json!({ "turn": turn }));

    // A rewind after the seen turn leaves it seen.
    world.read(person, &thread, Some(&apples)).await.unwrap();
    rewind(&pears).await.unwrap();
    assert_eq!(world.seen(&thread).await, Some(apples.clone()));

    // One that takes it out, with every turn after, clears it.
    world.finish(Some(&thread), "remember plums").await;
    world.finish(Some(&thread), "remember figs").await;
    let (plums, figs) = (
        world.turn_at(&thread, 1).await,
        world.turn_at(&thread, 2).await,
    );
    world.read(person, &thread, None).await.unwrap();
    assert_eq!(world.seen(&thread).await, Some(figs));
    rewind(&plums).await.unwrap();
    assert_eq!(world.seen(&thread).await, None);
    // A list reads itself again after a rewind: no fact of its own.
    assert!(world.facts("thread.unseen").await.is_empty());
    // It moves again from none.
    world.read(person, &thread, Some(&apples)).await.unwrap();
    assert_eq!(world.seen(&thread).await, Some(apples));
}

#[tokio::test]
async fn a_window_moves_the_turns_it_saw_to_the_host_forward_only() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let person = world.person();
    let (fresh, _) = world.finish(None, "hello").await;
    world.finish(Some(&fresh), "hello again").await;
    let (first, second) = (
        world.turn_at(&fresh, 0).await,
        world.turn_at(&fresh, 1).await,
    );
    let (ahead, view) = world.finish(None, "hi").await;
    world.finish(Some(&ahead), "hi again").await;
    let behind = world.turn_at(&ahead, 0).await;
    world.read(person, &ahead, None).await.unwrap();
    let theirs = world.seen(&ahead).await;
    let (stranger, _) = world.finish(None, "who are you").await;
    // Its "Waiting." is in before the list is taken, so no reply moves it.
    let works = world.waiting(None).await;
    let nowhere = json!(banda_agents::model::ThreadId::new());
    let changed = world.every_changed().await;
    let seen = [
        // Moved: the host saw none.
        (&fresh, &first),
        // The host's later seen stays.
        (&ahead, &behind),
        // Another Thread's turn.
        (&stranger, &first),
        // A turn that has not ended.
        (&works["task"], &works["turn"]),
        // A Thread the host does not know.
        (&nowhere, &first),
    ];

    // Only a Person moves them.
    let marks = json!({ "seen": { fresh.as_str().unwrap(): first } });
    let refused = world.call(agent_of(&view), "agents.import_marks", marks);
    assert_eq!(refused.await.unwrap_err().code, Code::Forbidden);
    assert_eq!(world.seen(&fresh).await, None);

    assert_eq!(world.import(&seen, &[]).await, json!(1));
    assert_eq!(world.seen(&fresh).await, Some(first));
    assert_eq!(world.seen(&ahead).await, theirs);
    assert_eq!(world.seen(&stranger).await, None);
    assert_eq!(world.seen(&works["task"]).await, None);
    assert_eq!(world.every_changed().await, changed, "nothing moved");
    // One fact says marks moved; none says each Thread was seen.
    assert_eq!(world.facts("marks.moved").await.len(), 1);
    assert_eq!(world.facts("thread.seen").await.len(), 1, "the one by hand");

    // Moved again, a later turn moves it on, with an archive in the same
    // move.
    assert_eq!(
        world.import(&[(&fresh, &second)], &[&ahead]).await,
        json!(2)
    );
    assert_eq!(world.seen(&fresh).await, Some(second));
    assert!(world.listed(&ahead).await.is_archived());
    assert_eq!(world.facts("marks.moved").await.len(), 2);
}

#[tokio::test]
async fn a_window_that_moves_its_marks_again_undoes_nothing_its_person_chose() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let person = world.person();
    let (taken, _) = world.finish(None, "hello").await;
    let (kept, _) = world.finish(None, "hi there").await;
    let (taken_turn, kept_turn) = (
        world.turn_at(&taken, 0).await,
        world.turn_at(&kept, 0).await,
    );
    let seen = [(&taken, &taken_turn), (&kept, &kept_turn)];
    assert_eq!(world.import(&seen, &[&taken, &kept]).await, json!(4));

    // The Person takes both marks off one Thread on another machine; the
    // window moves its marks again, as one whose flag was lost (#853).
    world.unread(person, &taken).await.unwrap();
    world.archive(person, &taken, false).await.unwrap();
    assert_eq!(world.import(&seen, &[&taken, &kept]).await, json!(0));
    let listed = world.listed(&taken).await;
    assert_eq!((listed.seen, listed.archived), (None, None));
    let listed = world.listed(&kept).await;
    assert_eq!(listed.seen.map(|turn| json!(turn)), Some(kept_turn));
    assert!(listed.is_archived());
    assert_eq!(world.facts("marks.moved").await.len(), 1);

    // So it is for marks taken off before the window first moved them.
    let (first, _) = world.finish(None, "good morning").await;
    let first_turn = world.turn_at(&first, 0).await;
    world.read(person, &first, None).await.unwrap();
    world.unread(person, &first).await.unwrap();
    world.archive(person, &first, true).await.unwrap();
    world.archive(person, &first, false).await.unwrap();
    assert_eq!(
        world.import(&[(&first, &first_turn)], &[&first]).await,
        json!(0)
    );
    let listed = world.listed(&first).await;
    assert_eq!((listed.seen, listed.archived), (None, None));
    // What the Person marks by hand after holds as ever.
    world.read(person, &first, None).await.unwrap();
    assert_eq!(world.seen(&first).await, Some(first_turn));
}

#[tokio::test]
async fn a_turn_a_limit_stopped_goes_on_with_another_account_at_once() {
    let root = tempfile::tempdir().unwrap();
    let other = Harness {
        id: "other".into(),
        name: "Other".into(),
        ..fake_with(&[])
    };
    let agents = Agents::new(Harnesses::new(vec![fake_with(&[]), other]));
    let world = World::new_with(root.path(), agents).await;
    let (sent, _) = failing(&world, "over the limit").await;
    let (thread, turn) = (&sent["task"], &sent["turn"]);
    // Put off till the reset, to go on by itself.
    let until = banda_kernel::now_ms() + 3_600_000;
    let later = json!({ "thread": thread, "resume": true, "until": until });
    (world.call(world.person(), "agents.later", later).await).unwrap();

    let go_on = json!({ "turn": turn, "harness": "other" });
    let by_agent = world
        .call(world.agent(), "agents.go_on", go_on.clone())
        .await;
    assert!(by_agent.is_err(), "only a Person moves a Task");
    (world
        .call(world.person(), "agents.go_on", go_on.clone())
        .await)
        .unwrap();

    // The same words meet the fake agent's limit again: it ran there.
    let view = world
        .until(thread, |v| {
            v.turns.len() == 2 && v.turns[1].state == TurnState::Failed
        })
        .await;
    assert_eq!(view.thread.harness, "other");
    assert_eq!(view.turns[1].harness.as_deref(), Some("other"));
    let later = world.later_of(thread).await.unwrap();
    assert!(later.woke.is_some(), "the move woke it");
    let again = world.call(world.person(), "agents.go_on", go_on).await;
    assert_eq!(again.unwrap(), Value::Null, "it went on already");

    // Another window still has the old card. Its different destination
    // must not change where the Thread is now or wake its new Later.
    world
        .call(
            world.person(),
            "agents.later",
            json!({ "thread": thread, "until": until }),
        )
        .await
        .unwrap();
    // Once the engine said where it stands put off, nothing more is
    // written of it (ADR 0169).
    stands_said(&world, thread).await;
    let before = world.thread(thread).await.at;
    let stale = world
        .call(
            world.person(),
            "agents.go_on",
            json!({ "turn": turn, "harness": "fake" }),
        )
        .await
        .unwrap();
    assert_eq!(stale, Value::Null);
    assert_eq!(
        world.thread(thread).await.at,
        before,
        "a stale card writes nothing"
    );
    assert_eq!(world.thread(thread).await.thread.harness, "other");
    assert!(world.later_of(thread).await.unwrap().woke.is_none());
}

#[tokio::test]
async fn removing_an_account_keeps_its_running_turn_then_moves_its_threads() {
    let root = tempfile::tempdir().unwrap();
    let file = root.path().join("harnesses.toml");
    let program = serde_json::to_string(&fake_agent().display().to_string()).unwrap();
    let base = format!(
        "[[harness]]\nid = \"old\"\nname = \"Old\"\ncommand = {program}\n\n[[harness]]\nid = \"next\"\nname = \"Next\"\ncommand = {program}\n"
    );
    std::fs::write(&file, &base).unwrap();
    let choices = Harnesses::load(&file).unwrap();
    let world = World::new_on(root.path(), Agents::new(choices.clone()), "old").await;
    let idle = world.send(None, "hello").await;
    world
        .until(&idle["task"], |v| {
            state(v, &idle["turn"]) == Some(TurnState::Done)
        })
        .await;
    let active = world.send(None, "slow").await;
    world
        .until(&active["task"], |v| {
            texts(v).iter().any(|s| s.contains("message: 0 "))
        })
        .await;
    let saved = base.replace("name = \"Old\"", &format!("name = \"Old\"\nretired = {{ to = \"next\", by = {{ kind = \"person\", id = \"{}\" }} }}", world.owner));
    std::fs::write(&file, saved).unwrap();
    assert!(choices.get("old").is_err());
    assert_eq!(
        world.thread(&active["task"]).await.thread.harness,
        "old",
        "the current Turn keeps its Account"
    );
    world
        .until(&active["task"], |v| v.thread.harness == "next")
        .await;
    world
        .until(&idle["task"], |v| v.thread.harness == "next")
        .await;
    let next = world.send(Some(&active["task"]), "hello again").await;
    let view = world
        .until(&active["task"], |v| {
            state(v, &next["turn"]) == Some(TurnState::Done)
        })
        .await;
    assert!(
        texts(&view).iter().any(|s| s.contains("message: 0 ")),
        "history stays"
    );
    assert_eq!(
        world
            .events_of(&active["task"], "thread.switched")
            .await
            .len(),
        1,
        "repeated checks move once"
    );
}

// A Harness's sub-agents, each in a lane of its Thread, as the engine
// hears them (ADR 0103, step 1).

/// Whether the Thread has `n` sub-agents and none of them works.
fn lanes_ended(view: &ThreadView, n: usize) -> bool {
    view.subagents.len() == n && view.subagents.iter().all(|lane| !lane.state.works())
}

/// The Thread's sub-agent titled `title`.
fn lane<'a>(view: &'a ThreadView, title: &str) -> &'a Subagent {
    let mut lanes = view.subagents.iter();
    lanes
        .find(|lane| lane.title == title)
        .unwrap_or_else(|| panic!("no sub-agent {title}: {:?}", view.subagents))
}

/// The entry that shows sub-agent `lane` where it started.
fn anchor(lane: &Subagent) -> String {
    format!("sub-agent: {}", lane.id)
}

/// The Thread's open Question, and the sub-agent its body names.
fn asked(view: &ThreadView) -> Option<(ItemId, Option<SubagentId>)> {
    view.items.iter().find_map(|item| match &item.body {
        Body::Question {
            state: QuestionState::Open,
            sub,
            ..
        } => Some((item.id, *sub)),
        _ => None,
    })
}

/// Each Question in `view`: the sub-agent that asked it, and its answer.
fn questions(view: &ThreadView) -> Vec<(Option<SubagentId>, Option<&str>)> {
    view.items
        .iter()
        .filter_map(|item| match &item.body {
            Body::Question { sub, answer, .. } => Some((*sub, answer.as_deref())),
            _ => None,
        })
        .collect()
}

/// The Project's database, as the module keeps it.
fn store_of(root: &Path) -> rusqlite::Connection {
    let sql = rusqlite::Connection::open(project_data(root).join("project.sqlite3")).unwrap();
    sql.busy_timeout(Duration::from_secs(5)).unwrap();
    sql
}

/// What the facts of sub-agent `lane` say, in short, the first first:
/// `started`, each change with the fields it names, and each end with
/// its state and why.
fn told(facts: &[(String, Value)], lane: &Subagent) -> Vec<String> {
    let id = json!(lane.id);
    let of = |fact: &Value| fact["subagent"] == id || fact["subagent"]["id"] == id;
    (facts.iter())
        // A message to it is an entry, not its record (ADR 0103, decision 25).
        .filter(|(kind, fact)| of(fact) && kind != "subagent.messaged")
        .map(|(kind, fact)| match kind.as_str() {
            "subagent.started" => "started".to_owned(),
            "subagent.changed" => {
                let mut fields: Vec<String> = (fact.as_object().unwrap().iter())
                    .filter(|(key, _)| *key != "subagent")
                    .map(|(key, value)| match value.as_str() {
                        Some(text) => format!("{key}={text}"),
                        None => format!("{key}={value}"),
                    })
                    .collect();
                fields.sort();
                format!("changed {}", fields.join(" "))
            }
            "subagent.ended" => match fact["why"].as_str() {
                Some(why) => format!("ended {}: {why}", fact["state"].as_str().unwrap()),
                None => format!("ended {}", fact["state"].as_str().unwrap()),
            },
            other => other.to_owned(),
        })
        .collect()
}

impl World {
    /// Sends `text` and waits for its turn to end, and for the Thread's
    /// `n` sub-agents to end too.
    async fn lanes_end(&self, thread: Option<&Value>, text: &str, n: usize) -> (Value, ThreadView) {
        let sent = self.send(thread, text).await;
        let view = (self.until(&sent["task"], |v| {
            !ongoing(v, &sent["turn"]) && lanes_ended(v, n)
        }))
        .await;
        (sent, view)
    }

    /// Sub-agent `lane` as its Pane reads it.
    async fn subagent(&self, lane: &Subagent) -> SubagentView {
        let params = json!({ "subagent": lane.id });
        let read = self.call(self.person(), "agents.subagent", params).await;
        serde_json::from_value(read.unwrap()).unwrap()
    }

    /// Waits up to ten seconds for sub-agent `lane` to satisfy `check`.
    async fn subagent_until(&self, lane: &Subagent, check: impl Fn(&SubagentView) -> bool) {
        for _ in 0..1000 {
            if check(&self.subagent(lane).await) {
                return;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        panic!(
            "{} never got there: {:#?}",
            lane.title,
            self.subagent(lane).await
        );
    }

    /// The Project's facts of its sub-agents, the first first: each one's
    /// kind and what it says.
    async fn lane_facts(&self) -> Vec<(String, Value)> {
        let project = self.kernel.project(self.project).await.unwrap();
        let events = project.events_after(0, EventFilter::default(), usize::MAX);
        let events = events.await.unwrap().into_iter();
        (events.filter(|event| event.kind.starts_with("subagent.")))
            .map(|event| (event.kind, event.payload))
            .collect()
    }

    /// What sub-agent `lane`'s facts say, once they say it ended `n`
    /// times, waiting up to ten seconds.
    async fn told_ended(&self, lane: &Subagent, n: usize) -> Vec<String> {
        for _ in 0..1000 {
            let told = told(&self.lane_facts().await, lane);
            if told.iter().filter(|said| said.starts_with("ended")).count() >= n {
                return told;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        panic!("{} never ended {n} times", lane.title);
    }

    /// Answers Question `item` with `choice`.
    async fn answer(&self, item: ItemId, choice: &str) {
        let params = json!({ "item": item, "choice": choice });
        (self.call(self.person(), "agents.answer", params).await).unwrap();
    }
}

/// A sub-agent works in a lane of its Thread: the Thread shows
/// where it started, and its calls and words are its own, read with it
/// (ADR 0103, decisions 4 and 8).
#[tokio::test]
async fn a_sub_agents_work_goes_to_its_lane_and_not_into_the_thread() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (sent, view) = world.lanes_end(None, "sub-agents", 1).await;
    let lane = &view.subagents[0];
    assert_eq!(
        texts(&view),
        [
            "message: sub-agents".to_owned(),
            anchor(lane),
            "message: The sub-agents said: alpha.".to_owned(),
        ]
    );
    assert_eq!(state(&view, &sent["turn"]), Some(TurnState::Done));
    assert_eq!(json!(lane.turn), sent["turn"], "the turn it started in");
    let named = (
        lane.title.as_str(),
        lane.role.as_deref(),
        lane.model.as_deref(),
    );
    assert_eq!(
        named,
        (
            "Read a.txt one line",
            Some("general-purpose"),
            Some("Haiku 5.5")
        )
    );
    assert_eq!(
        (lane.state, lane.why.as_deref(), lane.can_stop, lane.parent),
        (SubagentState::Done, None, false, None)
    );
    assert!(lane.ended.is_some_and(|ended| ended >= lane.started));
    assert_eq!(
        lane.prompt.as_deref(),
        Some("Read a.txt and answer with its first line only.")
    );
    assert_eq!(lane.report.as_deref(), Some("alpha"), "its tools tag cut");

    let own = world.subagent(lane).await;
    assert_eq!(own.thread.to_string(), sent["task"].as_str().unwrap());
    assert_eq!(
        entries(&own.items),
        ["tool: Read a.txt (Done)", "message: alpha"]
    );
    assert!(
        own.items
            .iter()
            .all(|item| json!(item.turn) == sent["turn"])
    );
    assert!(own.subagents.is_empty() && view.edits.is_empty());
    // Its rows name it; the Thread's own name none.
    let sql = store_of(root.path());
    let count = |sub: Option<String>| -> i64 {
        let rows = "SELECT count(*) FROM agents_items WHERE sub IS ?1";
        sql.query_row(rows, [sub], |row| row.get(0)).unwrap()
    };
    assert_eq!((count(Some(lane.id.to_string())), count(None)), (2, 3));
}

/// A sub-agent's entry comes where its Harness started it: after what the
/// Agent said before, which it ends, and before what it says after (ADR
/// 0103, decision 7).
#[tokio::test]
async fn a_sub_agent_takes_its_place_in_the_turn_after_what_the_agent_said_before_it() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let shot = (world.attach(world.person(), "image/png", PNG, Some("shot.png")))
        .await
        .unwrap();
    let sent = world.send_images("sub-agents", &[&shot]).await;
    let view = world
        .until(&sent["task"], |v| {
            !ongoing(v, &sent["turn"]) && lanes_ended(v, 1)
        })
        .await;
    assert_eq!(
        texts(&view),
        [
            "message: sub-agents + 1 image(s)".to_owned(),
            "message: I see 1 image: image/png. ".to_owned(),
            anchor(&view.subagents[0]),
            "message: The sub-agents said: alpha.".to_owned(),
        ]
    );
}

/// Three sub-agents at once each end as their Harness says, in the order
/// it says it, each with its own report (ADR 0103, decision 8).
#[tokio::test]
async fn three_sub_agents_end_in_their_own_order_with_their_reports() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (_, view) = world.lanes_end(None, "sub-agents three", 3).await;
    assert_eq!(
        last_reply(&view),
        "message: The sub-agents said: The schema holds.; src/rows.ts reads them.; alpha."
    );
    for (title, report) in [
        ("Map where [row] keys are read", "src/rows.ts reads them."),
        ("Read a.txt one line", "alpha"),
        ("Review the sidebar.toml schema", "The schema holds."),
    ] {
        let lane = lane(&view, title);
        assert_eq!(lane.state, SubagentState::Done, "{title}");
        assert_eq!(lane.report.as_deref(), Some(report), "{title}");
        let own = world.subagent(lane).await;
        assert_eq!(
            entries(&own.items)[1..],
            [format!("message: {report}")],
            "{title}"
        );
    }
    // Each ends once, as it said it.
    let facts = world.lane_facts().await;
    let ended: Vec<_> = (facts.iter())
        .filter(|(kind, _)| kind == "subagent.ended")
        .map(|(_, fact)| fact["subagent"].clone())
        .collect();
    assert_eq!(ended.len(), 3, "{facts:?}");
    for lane in &view.subagents {
        assert!(ended.contains(&json!(lane.id)));
    }
}

/// A Thread keeps its sub-agents in the order they started, their
/// entries too, whatever order they end in (ADR 0103, decision 10).
#[tokio::test]
async fn sub_agents_keep_the_order_they_started_in() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (_, view) = world.lanes_end(None, "sub-agents three", 3).await;
    let roles: Vec<_> = (view.subagents.iter())
        .map(|lane| lane.role.as_deref().unwrap())
        .collect();
    assert_eq!(roles, ["Explore", "general-purpose", "Reviewer"]);
    let anchors: Vec<_> = view.subagents.iter().map(anchor).collect();
    assert_eq!(texts(&view)[1..4], anchors);
    let facts = world.lane_facts().await;
    let started: Vec<_> = (facts.iter())
        .filter(|(kind, _)| kind == "subagent.started")
        .map(|(_, fact)| fact["subagent"]["id"].clone())
        .collect();
    let ids: Vec<_> = view.subagents.iter().map(|lane| json!(lane.id)).collect();
    assert_eq!(started, ids);
}

/// A sub-agent's Question is its Thread's: the Thread docks it and lists
/// it, its body names the sub-agent that asks, and the answer goes back
/// to the sub-agent's session (ADR 0103, decisions 8 and 28).
#[tokio::test]
async fn a_sub_agents_question_docks_in_its_thread_and_its_answer_reaches_the_child() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let sent = world.send(None, "sub-agents asks").await;
    let thread = &sent["task"];
    let view = world.until(thread, |v| asked(v).is_some()).await;
    let (question, sub) = asked(&view).unwrap();
    let lane = view.subagents[0].clone();
    assert_eq!(sub, Some(lane.id), "its body names who asks");
    assert_eq!(lane.state, SubagentState::Asks);
    let row: Option<String> = (store_of(root.path()).query_row(
        "SELECT sub FROM agents_items WHERE id = ?1",
        [question.to_string()],
        |row| row.get(0),
    ))
    .unwrap();
    assert_eq!(row, None, "an entry of the Task's, not of its lane");
    let listed = world.listed(thread).await;
    let asking: Vec<_> = listed.asking.iter().map(|one| one.item).collect();
    assert_eq!(asking, [question]);
    let own = world.subagent(&lane).await;
    assert_eq!(
        entries(&own.items),
        [
            "tool: Read a.txt (Done)",
            "tool: pnpm vitest (Pending)",
            "question: pnpm vitest (Open)",
        ]
    );

    world.answer(question, "allow-once").await;
    let view = world
        .until(thread, |v| !ongoing(v, &sent["turn"]) && lanes_ended(v, 1))
        .await;
    assert_eq!(view.subagents[0].state, SubagentState::Done);
    let own = world.subagent(&lane).await;
    assert_eq!(
        entries(&own.items),
        [
            "tool: Read a.txt (Done)",
            "tool: pnpm vitest (Done)",
            "question: pnpm vitest (Answered)",
            "message: alpha",
        ],
        "the sub-agent was allowed"
    );
    assert!(world.listed(thread).await.asking.is_empty());
}

/// A sub-agent's Question is something new in its Thread, so it moves the
/// Thread as its Agent's own does, after its turn ended too (#3772).
#[tokio::test]
async fn a_sub_agents_question_moves_its_thread() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let sent = world.send(None, "sub-agents asks outlive").await;
    let thread = &sent["task"];
    let view = world.until(thread, |v| asked(v).is_some()).await;
    assert_eq!(state(&view, &sent["turn"]), Some(TurnState::Done));
    let question = open_question(&view).unwrap();
    assert_eq!(view.thread.updated_at, question.at);
}

/// A form a sub-agent asks on its own session reaches its Thread, and
/// what the Person fills in reaches the sub-agent.
#[tokio::test]
async fn a_sub_agents_form_reaches_its_thread() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let sent = world.send(None, "sub-agents form").await;
    let thread = &sent["task"];
    let view = world.until(thread, |v| asked(v).is_some()).await;
    let (question, sub) = asked(&view).unwrap();
    assert_eq!(sub, Some(view.subagents[0].id));
    let Some(Body::Question { form: Some(_), .. }) = (view.items.iter())
        .find(|item| item.id == question)
        .map(|item| &item.body)
    else {
        panic!("a form: {:?}", view.items);
    };
    let params =
        json!({ "item": question, "choice": "accept", "values": { "question_0": "Blue" } });
    (world.call(world.person(), "agents.answer", params).await).unwrap();
    let view = world
        .until(thread, |v| !ongoing(v, &sent["turn"]) && lanes_ended(v, 1))
        .await;
    let lane = &view.subagents[0];
    assert_eq!(lane.report.as_deref(), Some("You chose Blue. alpha"));
}

/// A sub-agent that asks after its turn ended keeps its Question open: the
/// Thread lists it, as it asks, and it closes as the sub-agent ends, here
/// as its Harness stops (ADR 0103, decisions 8 and 28).
#[tokio::test]
async fn a_lanes_question_outlives_its_turn_and_closes_when_the_lane_ends() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let sent = world.send(None, "sub-agents asks outlive").await;
    let thread = &sent["task"];
    let view = world.until(thread, |v| asked(v).is_some()).await;
    assert_eq!(state(&view, &sent["turn"]), Some(TurnState::Done));
    let (question, sub) = asked(&view).unwrap();
    assert_eq!(sub, Some(view.subagents[0].id));
    assert_eq!(view.subagents[0].state, SubagentState::Asks);
    let listed = world.listed(thread).await;
    assert_eq!(
        listed.latest.map(|latest| latest.state),
        Some(TurnState::Done)
    );
    let asking: Vec<_> = listed.asking.iter().map(|one| one.item).collect();
    assert_eq!(asking, [question], "the Task asks");

    // The process both share ends: the sub-agent with it, and its Question.
    world.finish(None, "crash").await;
    let view = world.until(thread, |v| lanes_ended(v, 1)).await;
    let lane = &view.subagents[0];
    assert_eq!(lane.state, SubagentState::Lost);
    assert_eq!(lane.why.as_deref(), Some("Fake stopped while it worked."));
    assert!(asked(&view).is_none(), "{:?}", texts(&view));
    assert!(world.listed(thread).await.asking.is_empty());
    let closed = world.facts("question.closed").await;
    assert_eq!(closed.len(), 1);
    assert_eq!(closed[0].payload["item"], json!(question));
}

/// Files hears the file a sub-agent works on as its own: it stays after
/// the sub-agent's turn ended, while it asks, and goes only as it ends
/// (ADR 0103, decision 8; ADR 0073, decision 9).
#[tokio::test]
async fn a_sub_agents_file_is_heard_as_its_own_until_it_ends() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let mut heard = (world.kernel)
        .stream(
            world.person(),
            "agents.touching",
            Some(world.project),
            json!({}),
        )
        .await
        .unwrap();
    assert_eq!(next_piece(&mut heard).await, json!({ "touched": [] }));
    let sent = world.send(None, "sub-agents asks outlive").await;
    let thread = &sent["task"];
    let piece = next_piece(&mut heard).await;
    let view = world.until(thread, |v| asked(v).is_some()).await;
    let lane = &view.subagents[0];
    let [read] = piece["touched"].as_array().unwrap().as_slice() else {
        panic!("one file: {piece}");
    };
    assert_eq!(
        (&read["thread"], &read["sub"], &read["kind"]),
        (thread, &json!(lane.id), &json!("read"))
    );
    assert!(
        Path::new(read["path"].as_str().unwrap()).ends_with("a.txt"),
        "{read}"
    );

    // Its turn ended, and it asks: its file stays.
    assert_eq!(state(&view, &sent["turn"]), Some(TurnState::Done));
    let stays = tokio::time::timeout(Duration::from_millis(300), heard.recv()).await;
    assert!(stays.is_err(), "{stays:?}");

    // Answered, it ends, and its file goes.
    let (question, _) = asked(&view).unwrap();
    world.answer(question, "allow-once").await;
    assert_eq!(next_piece(&mut heard).await, json!({ "touched": [] }));
    let view = world.until(thread, |v| lanes_ended(v, 1)).await;
    assert_eq!(view.subagents[0].state, SubagentState::Done);
}

/// For a Harness with no modes of its own, a sub-agent's Question is
/// answered by the Thread's mode as it asks, not by its turn's (ADR 0103,
/// decision 28).
#[tokio::test]
async fn a_lanes_question_asks_by_the_threads_mode_now() {
    let root = tempfile::tempdir().unwrap();
    // Its sub-agent asks a while after its turn, once the mode changed.
    let env = [
        ("FAKE_AGENT_NO_MODES", "1"),
        ("FAKE_AGENT_OUTLIVES_BY", "3000"),
    ];
    let harnesses = harnesses_with(&env);
    let world = World::new_with(root.path(), Agents::new(harnesses)).await;
    // In Full access, the Person chooses Supervised before it asks.
    let sent = world.send(None, "sub-agents asks outlive").await;
    let thread = sent["task"].clone();
    world.until(&thread, |v| !ongoing(v, &sent["turn"])).await;
    world
        .configure(&thread, json!({ "mode": "supervised" }))
        .await;
    let view = world.until(&thread, |v| asked(v).is_some()).await;
    let (question, _) = asked(&view).unwrap();
    world.answer(question, "allow-once").await;
    world.until(&thread, |v| lanes_ended(v, 1)).await;

    // Supervised, the Person chooses Full access before the next asks.
    let sent = world.send(Some(&thread), "sub-agents asks outlive").await;
    world.until(&thread, |v| !ongoing(v, &sent["turn"])).await;
    world
        .configure(&thread, json!({ "mode": "full_access" }))
        .await;
    let view = world.until(&thread, |v| lanes_ended(v, 2)).await;
    let own = world.subagent(&view.subagents[1]).await;
    assert_eq!(
        entries(&own.items),
        [
            "tool: Read a.txt (Done)",
            "tool: pnpm vitest (Done)",
            "message: alpha"
        ],
        "allowed by the mode, with no Question"
    );
    assert_eq!(world.facts("question.asked").await.len(), 1);
}

/// A sub-agent's options and what it used are its own: the Thread's
/// settings, what its Harness offers and its usage stay as they were (ADR
/// 0103, decision 7).
#[tokio::test]
async fn a_sub_agents_options_and_usage_leave_the_threads_alone() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (thread, before) = world.finish(None, "hello").await;
    let (_, view) = world.lanes_end(Some(&thread), "sub-agents", 1).await;
    assert_eq!(view.subagents[0].model.as_deref(), Some("Haiku 5.5"));
    assert_eq!(view.settings, before.settings);
    assert_eq!(view.offer, before.offer);
    assert_eq!(view.usage, before.usage);
}

/// What a sub-agent says after its turn ended goes to its lane, and opens
/// no turn of the Agent's own (ADR 0103, decision 8).
#[tokio::test]
async fn what_a_lane_says_after_its_turn_opens_no_turn() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (sent, view) = world.lanes_end(None, "sub-agents outlive", 1).await;
    assert_eq!(
        last_reply(&view),
        "message: The sub-agents said: general-purpose is still at work."
    );
    let lane = &view.subagents[0];
    assert_eq!(lane.state, SubagentState::Done);
    let ended = lane.ended.unwrap();
    assert!(ended >= view.turns[0].ended.unwrap(), "after its turn");
    tokio::time::sleep(Duration::from_millis(300)).await;
    let view = world.thread(&sent["task"]).await;
    assert_eq!(view.turns.len(), 1, "no turn of the Agent's own");
    let own = world.subagent(&view.subagents[0]).await;
    assert_eq!(
        entries(&own.items),
        ["tool: Read a.txt (Done)", "message: alpha"]
    );
}

/// A sub-agent its Agent starts between turns is the Agent going on by
/// itself: it opens a turn of the Agent's own, which shows where it
/// started, and is its launch turn (ADR 0103, decision 7).
#[tokio::test]
async fn a_sub_agent_started_between_turns_starts_in_a_turn_of_the_agents_own() {
    let root = tempfile::tempdir().unwrap();
    let agents = Agents::new(harnesses()).quiet_after(Duration::from_millis(300));
    let world = World::new_with(root.path(), agents).await;
    let sent = world.send(None, "sub-agents later").await;
    let view = world
        .until(&sent["task"], |v| {
            let settled = (v.turns.iter()).all(|turn| !ongoing(v, &json!(turn.id)));
            v.turns.len() == 2 && settled && lanes_ended(v, 1)
        })
        .await;
    let lane = &view.subagents[0];
    assert_eq!(
        texts(&view),
        [
            "message: sub-agents later".to_owned(),
            "message: The sub-agents said: general-purpose starts later.".to_owned(),
            "notice: Fake went on by itself.".to_owned(),
            anchor(lane),
        ]
    );
    let own = view.turns[1].id;
    assert_eq!(opened(root.path(), &json!(own)).0, "by_itself");
    assert_eq!(lane.turn, own, "its launch turn");
    let anchored = (view.items.iter()).find(|item| matches!(item.body, Body::Subagent { .. }));
    assert_eq!(anchored.and_then(|item| item.turn), Some(own));
    assert_eq!(
        (lane.state, lane.report.as_deref()),
        (SubagentState::Done, Some("alpha"))
    );
    assert_eq!(world.facts("subagent.started").await.len(), 1);
}

/// A sub-agent's own sub-agent is a lane under it: it shows in its
/// parent's lane, starts in its root's turn, and is read with its parent
/// (ADR 0103, decision 10).
#[tokio::test]
async fn a_sub_agents_own_sub_agent_is_a_lane_under_it() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (sent, view) = world.lanes_end(None, "sub-agents nested", 2).await;
    let (outer, inner) = (
        lane(&view, "Read a.txt one line"),
        lane(&view, "Find b.txt"),
    );
    assert_eq!(view.subagents[0].id, outer.id, "the outer started first");
    assert_eq!((outer.parent, inner.parent), (None, Some(outer.id)));
    assert_eq!(inner.turn, outer.turn);
    assert_eq!(json!(inner.turn), sent["turn"]);
    let anchors: Vec<_> = (texts(&view).into_iter())
        .filter(|line| line.starts_with("sub-agent: "))
        .collect();
    assert_eq!(anchors, [anchor(outer)], "the Task shows the outer only");
    assert_eq!(
        (inner.role.as_deref(), inner.state),
        (Some("Explore"), SubagentState::Done)
    );
    assert_eq!(inner.report.as_deref(), Some("bravo"));
    assert_eq!(outer.report.as_deref(), Some("alpha"));

    let parent = world.subagent(outer).await;
    assert_eq!(
        entries(&parent.items),
        [
            "tool: Read a.txt (Done)".to_owned(),
            anchor(inner),
            "message: alpha".to_owned()
        ]
    );
    let below: Vec<_> = parent.subagents.iter().map(|lane| lane.id).collect();
    assert_eq!(below, [inner.id]);
    let own = world.subagent(inner).await;
    assert_eq!(
        entries(&own.items),
        ["tool: Read b.txt (Done)", "message: bravo"]
    );
}

/// A sub-agent that fails says why, in its Harness's words, and its
/// turn goes on to its parent's reply (ADR 0103, decision 29).
#[tokio::test]
async fn a_sub_agent_that_fails_says_why_and_its_turn_goes_on() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (sent, view) = world.lanes_end(None, "sub-agents fails", 1).await;
    assert_eq!(state(&view, &sent["turn"]), Some(TurnState::Done));
    assert_eq!(
        last_reply(&view),
        "message: The sub-agents said: general-purpose failed."
    );
    let lane = &view.subagents[0];
    assert_eq!(lane.state, SubagentState::Failed);
    assert_eq!(
        lane.why.as_deref(),
        Some("general-purpose could not read a.txt.")
    );
    assert_eq!(lane.report, None);
    let facts = world.lane_facts().await;
    assert_eq!(
        told(&facts, lane).last().map(String::as_str),
        Some("ended failed: general-purpose could not read a.txt.")
    );
}

/// A failed sub-agent moves nothing in the list: its Thread's latest turn
/// and what it asks stay as they were (ADR 0103, decision 29).
#[tokio::test]
async fn a_failed_sub_agent_leaves_the_listed_thread_as_it_was() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (thread, _) = world.finish(None, "sub-agents").await;
    let listed = world.listed(&thread).await;
    let (sent, view) = world.lanes_end(Some(&thread), "sub-agents fails", 2).await;
    assert_eq!(view.subagents[1].state, SubagentState::Failed);
    let after = world.listed(&thread).await;
    let latest = after.latest.clone().unwrap();
    assert_eq!(json!(latest.turn), sent["turn"]);
    assert_eq!(latest.state, TurnState::Done);
    assert_eq!(latest.reason, None);
    assert!(after.asking.is_empty() && listed.asking.is_empty());
}

/// A sub-agent its Harness resumes, as Claude's SendMessage does, goes on
/// in its lane: one row, one entry, one start, and working again once it
/// ended (ADR 0103, decision 7). What its parent sent it shows where its
/// parent sent it, and among its work, with its words (decision 25).
#[tokio::test]
async fn a_sub_agent_announced_again_goes_on_in_its_lane() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (_, view) = world.lanes_end(None, "sub-agents again", 1).await;
    let lane = &view.subagents[0];
    let anchors = texts(&view)
        .iter()
        .filter(|line| line.starts_with("sub-agent: "))
        .count();
    assert_eq!(anchors, 1);
    assert_eq!(
        messaged(&view.items, lane),
        [Some("Read it once more.".to_owned())]
    );
    assert_eq!(
        world.told_ended(lane, 2).await,
        [
            "started",
            "changed prompt=Read a.txt and answer with its first line only.",
            "changed model=Haiku 5.5",
            "ended done",
            "changed can_stop=true state=running",
            "ended done",
        ]
    );
    assert_eq!(
        lane.prompt.as_deref(),
        Some("Read a.txt and answer with its first line only."),
        "only the first brief"
    );
    let view = world.thread(&json!(view.thread.id)).await;
    let lane = &view.subagents[0];
    assert_eq!(
        (lane.state, lane.report.as_deref()),
        (SubagentState::Done, Some("alpha"))
    );
    let own = world.subagent(lane).await;
    let wrote = format!("messaged {}: Read it once more.", lane.id);
    assert_eq!(
        entries(&own.items),
        [
            "tool: Read a.txt (Done)",
            "message: alpha",
            &wrote,
            "message: alpha"
        ]
    );
    let rows: i64 =
        (store_of(root.path()).query_row("SELECT count(*) FROM agents_subagents", [], |row| {
            row.get(0)
        }))
        .unwrap();
    assert_eq!(rows, 1);
}

/// A message queued for a sub-agent at work, as Claude's SendMessage is,
/// shows as one with no words where its parent sent it, in place of the
/// call, and nothing in the sub-agent's own lane (ADR 0103, decision 25).
#[tokio::test]
async fn a_message_queued_for_a_sub_agent_at_work_shows_with_no_words() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (_, view) = world.lanes_end(None, "sub-agents queued", 1).await;
    let lane = &view.subagents[0];
    assert_eq!(messaged(&view.items, lane), [None]);
    assert!(
        !texts(&view).iter().any(|line| line.contains("SendMessage")),
        "no call: {:#?}",
        texts(&view)
    );
    let own = world.subagent(lane).await;
    assert!(messaged(&own.items, lane).is_empty());
}

/// A call of a sub-agent's that ends after it went idle is still written
/// in its lane (ADR 0103, step 1: late frames).
#[tokio::test]
async fn a_lanes_call_that_ends_after_its_idle_is_kept() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (sent, _) = world.lanes_end(None, "sub-agents late", 1).await;
    let mut tries = 0;
    let own = loop {
        let view = world.thread(&sent["task"]).await;
        let own = world.subagent(&view.subagents[0]).await;
        if entries(&own.items).first().map(String::as_str) == Some("tool: Read a.txt (Done)")
            || tries == 500
        {
            break own;
        }
        tries += 1;
        tokio::time::sleep(Duration::from_millis(10)).await;
    };
    assert_eq!(own.subagent.state, SubagentState::Done);
    assert_eq!(
        entries(&own.items),
        ["tool: Read a.txt (Done)", "message: alpha"]
    );
}

/// A sub-agent's calls change nothing of its record: only its state, and
/// what its Harness says of it, its brief and its model, write
/// `subagent.changed` (ADR 0103, decision 8).
#[tokio::test]
async fn a_sub_agents_calls_write_no_subagent_changed() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let sent = world.send(None, "sub-agents edit asks late").await;
    let view = world.until(&sent["task"], |v| asked(v).is_some()).await;
    world.answer(asked(&view).unwrap().0, "allow-once").await;
    let view = world
        .until(&sent["task"], |v| {
            !ongoing(v, &sent["turn"]) && lanes_ended(v, 1)
        })
        .await;
    let lane = &view.subagents[0];
    let own = world.subagent(lane).await;
    let calls = (own.items.iter())
        .filter(|item| matches!(item.body, Body::Tool { .. }))
        .count();
    assert_eq!(calls, 3, "{:?}", entries(&own.items));
    assert_eq!(
        told(&world.lane_facts().await, lane),
        [
            "started",
            "changed prompt=Read a.txt and answer with its first line only.",
            "changed model=Haiku 5.5",
            "changed state=asks",
            "changed state=running",
            "ended done",
        ]
    );
}

/// The same state said again writes nothing: Codex says `running` twice
/// (ADR 0103, decision 8).
#[tokio::test]
async fn duplicate_running_updates_write_no_fact() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (_, view) = world.lanes_end(None, "sub-agents codex three", 3).await;
    let facts = world.lane_facts().await;
    for lane in &view.subagents {
        let states: Vec<_> = (told(&facts, lane).into_iter())
            .filter(|said| said.contains("state="))
            .collect();
        assert!(states.is_empty(), "{}: {states:?}", lane.title);
    }
}

/// Codex announces a sub-agent with no state, then says `running` twice,
/// then that it can be stopped: it works from its start, and only what
/// changed is written, its Stop and its model (ADR 0103, decision 8).
#[tokio::test]
async fn a_codex_sub_agent_announced_without_a_state_works_and_its_repeated_updates_write_nothing()
{
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (_, view) = world.lanes_end(None, "sub-agents codex", 1).await;
    let lane = &view.subagents[0];
    let facts = world.lane_facts().await;
    assert_eq!(
        told(&facts, lane),
        [
            "started",
            "changed model=6 Luna",
            "changed can_stop=true",
            "ended done"
        ]
    );
    let started = &facts[0].1["subagent"];
    assert_eq!(
        (&started["state"], &started["can_stop"], started.get("role")),
        (&json!("running"), &json!(false), None)
    );
    assert_eq!((lane.state, lane.can_stop), (SubagentState::Done, false));
    assert_eq!(lane.report.as_deref(), Some("alpha"), "its last reply");
}

/// Codex's `wait` for its sub-agents is its parent's own call, in the
/// Thread (ADR 0103, decision 8).
#[tokio::test]
async fn codexs_wait_stays_the_parents_own_call() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (_, view) = world.lanes_end(None, "sub-agents codex", 1).await;
    let lane = &view.subagents[0];
    assert_eq!(
        texts(&view),
        [
            "message: sub-agents codex".to_owned(),
            anchor(lane),
            "tool: wait (Done)".to_owned(),
            "message: The sub-agents said: alpha.".to_owned(),
        ]
    );
    let own = world.subagent(lane).await;
    assert!(
        entries(&own.items)
            .iter()
            .all(|line| !line.starts_with("tool: wait")),
        "{:?}",
        entries(&own.items)
    );
}

/// What a Codex sub-agent used is its own: the Thread's usage stays.
#[tokio::test]
async fn a_codex_childs_usage_leaves_the_thread_alone() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (thread, before) = world.finish(None, "hello").await;
    let (_, view) = world.lanes_end(Some(&thread), "sub-agents codex", 1).await;
    assert_eq!(view.usage, before.usage);
    assert_eq!(view.offer, before.offer);
}

/// A sub-agent in the background sends only its launch receipt to its
/// parent: its report is its own last reply (ADR 0103, decision 8).
#[tokio::test]
async fn a_background_sub_agents_report_is_its_last_words() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (_, view) = world.lanes_end(None, "sub-agents background", 1).await;
    let lane = &view.subagents[0];
    assert_eq!(lane.report.as_deref(), Some("alpha"));
    let facts = world.lane_facts().await;
    assert!(
        facts
            .iter()
            .all(|(_, fact)| !fact.to_string().contains("Async agent launched")),
        "{facts:?}"
    );
    assert_eq!(
        texts(&view)[1..],
        [
            anchor(lane),
            "message: Started it in the background.".to_owned(),
            "message: The sub-agents said: alpha.".to_owned()
        ]
    );
}

/// A report to its parent that comes after a sub-agent went idle changes
/// its report only when its words differ from what it was given at its
/// end (ADR 0103, decision 8).
#[tokio::test]
async fn a_reply_after_the_end_changes_the_report_only_when_its_words_differ() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (sent, view) = world.lanes_end(None, "sub-agents", 1).await;
    let lane = &view.subagents[0];
    // Its `:reply` comes after it went idle, the words of its last reply.
    tokio::time::sleep(Duration::from_millis(200)).await;
    let view = world.thread(&sent["task"]).await;
    assert_eq!(view.subagents[0].report.as_deref(), Some("alpha"));
    assert_eq!(
        told(&world.lane_facts().await, lane),
        [
            "started",
            "changed prompt=Read a.txt and answer with its first line only.",
            "changed model=Haiku 5.5",
            "ended done",
        ]
    );
    let ended = world.facts("subagent.ended").await;
    assert_eq!(ended[0].payload["report"], "alpha");

    // One that says more than its last reply is its report from then on.
    let (_, view) = world
        .lanes_end(Some(&sent["task"]), "sub-agents reworded", 2)
        .await;
    let lane = &view.subagents[1];
    let reported = "alpha, the first line of a.txt";
    let view = world
        .until(&sent["task"], |v| {
            v.subagents[1].report.as_deref() == Some(reported)
        })
        .await;
    assert_eq!(view.subagents[1].state, SubagentState::Done);
    assert_eq!(
        told(&world.lane_facts().await, lane),
        [
            "started".to_owned(),
            "changed prompt=Read a.txt and answer with its first line only.".to_owned(),
            "changed model=Haiku 5.5".to_owned(),
            "ended done".to_owned(),
            format!("changed report={reported}"),
        ]
    );
    let ended = world.facts("subagent.ended").await;
    assert_eq!(
        ended[1].payload["report"], "alpha",
        "its last reply, at its end"
    );
}

/// A sub-agent's report is its last `:reply`, its tools tag cut, when one
/// comes before it goes idle: not its own last reply, whose words differ
/// (ADR 0103, decision 8).
#[tokio::test]
async fn a_reply_before_the_end_is_the_report_and_not_its_last_words() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (_, view) = world.lanes_end(None, "sub-agents early", 1).await;
    let lane = &view.subagents[0];
    let reported = "alpha, the first line of a.txt";
    assert_eq!(lane.report.as_deref(), Some(reported));
    let own = world.subagent(lane).await;
    assert_eq!(
        entries(&own.items),
        ["tool: Read a.txt (Done)", "message: alpha"]
    );
    let ended = world.facts("subagent.ended").await;
    assert_eq!(ended[0].payload["report"], reported, "at its end");
    let told = told(&world.lane_facts().await, lane);
    assert_eq!(
        told.last().map(String::as_str),
        Some("ended done"),
        "{told:?}"
    );
}

/// A state its Harness cannot say loses a sub-agent, and a state it says
/// later undoes that (ADR 0103, decision 3).
#[tokio::test]
async fn an_unknown_state_loses_a_lane_until_it_says_again() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let sent = world.send(None, "sub-agents unknown").await;
    let done = |v: &ThreadView| {
        v.subagents
            .iter()
            .any(|one| one.state == SubagentState::Done)
    };
    let view = world.until(&sent["task"], done).await;
    let lane = &view.subagents[0];
    assert_eq!(
        told(&world.lane_facts().await, lane),
        [
            "started",
            "changed prompt=Read a.txt and answer with its first line only.",
            "changed model=Haiku 5.5",
            "ended lost: Fake cannot say how it goes.",
            "changed can_stop=true state=running",
            "ended done",
        ]
    );
    assert_eq!(
        (lane.state, lane.why.as_deref()),
        (SubagentState::Done, None)
    );
    assert_eq!(lane.report.as_deref(), Some("alpha"));
}

/// The child session of sub-agent `sub`, as the Harness named it, kept as
/// its lane's evidence.
fn evidence_of(root: &Path, sub: SubagentId) -> String {
    let evidence: String = (store_of(root).query_row(
        "SELECT evidence FROM agents_subagents WHERE id = ?1",
        [sub.to_string()],
        |row| row.get(0),
    ))
    .unwrap();
    serde_json::from_str(&evidence).unwrap()
}

/// The child session of the Thread's only sub-agent, as the Harness named
/// it, kept as its lane's evidence.
fn child_of(root: &Path) -> String {
    let evidence: String =
        (store_of(root).query_row("SELECT evidence FROM agents_subagents", [], |row| {
            row.get(0)
        }))
        .unwrap();
    serde_json::from_str(&evidence).unwrap()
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

/// The requests and notifications the engine sent its Harness, as
/// [`sent_lines`] has them: each one's method and session.
fn sent_frames(recordings: &Path) -> Vec<(String, String)> {
    (sent_lines(recordings).iter())
        .filter_map(|frame| {
            let method = frame["method"].as_str()?;
            let session = frame["params"]["sessionId"].as_str().unwrap_or_default();
            Some((method.to_owned(), session.to_owned()))
        })
        .collect()
}

/// The fake agent's entry, its frames recorded in `recordings`.
fn recorded_fake(recordings: &Path) -> Harness {
    Harness {
        record: Some(recordings.to_owned()),
        ..fake_with(&[])
    }
}

impl World {
    /// Sends `text` and waits for its turn to end while its sub-agent
    /// still works, as `outlive` has it.
    async fn outlived(&self, thread: Option<&Value>, text: &str) -> (Value, ThreadView) {
        let sent = self.send(thread, text).await;
        let view = (self.until(&sent["task"], |v| {
            let at_work = v.subagents.iter().any(|lane| lane.state.works());
            !ongoing(v, &sent["turn"]) && at_work
        }))
        .await;
        (sent, view)
    }
}

/// Banda restarted: each sub-agent that was at work is Lost, in words
/// that say why, and its Questions close (ADR 0103, decision 3).
#[test]
fn a_restart_loses_the_lanes_at_work_and_closes_their_questions() {
    let root = tempfile::tempdir().unwrap();
    across_a_restart(
        root.path(),
        || Agents::new(harnesses()),
        async |world| {
            let sent = world.send(None, "sub-agents asks").await;
            let view = world.until(&sent["task"], |v| asked(v).is_some()).await;
            (sent, asked(&view).unwrap().0)
        },
        async |world, (sent, question)| {
            let view = world.thread(&sent["task"]).await;
            let lane = &view.subagents[0];
            assert_eq!(
                (lane.state, lane.why.as_deref(), lane.can_stop),
                (
                    SubagentState::Lost,
                    Some("Stopped when Banda restarted."),
                    false
                )
            );
            assert!(lane.ended.is_some());
            // The turn itself goes on, once (ADR 0018, decision 4).
            let went_on = [TurnState::Queued, TurnState::Running, TurnState::Done];
            let now = state(&view, &sent["turn"]).unwrap();
            assert!(went_on.contains(&now), "{now:?}");
            let item = view.items.iter().find(|item| item.id == question).unwrap();
            assert!(matches!(
                item.body,
                Body::Question {
                    state: QuestionState::Closed,
                    ..
                }
            ));
            assert!(world.listed(&sent["task"]).await.asking.is_empty());
            let told = told(&world.lane_facts().await, lane);
            assert_eq!(
                told.last().map(String::as_str),
                Some("ended lost: Stopped when Banda restarted.")
            );
        },
    );
}

/// A Harness whose process ends loses its sub-agents at work, in its
/// turn's words, and nothing holds the machine awake for them after
/// (ADR 0103, decisions 3 and 11).
#[tokio::test]
async fn lanes_end_lost_when_their_harness_stops() {
    let root = tempfile::tempdir().unwrap();
    let working = Working::new();
    let mut count = working.count();
    let agents = Agents::new(harnesses()).counted_in(working);
    let world = World::new_with(root.path(), agents).await;
    let (sent, view) = world.lanes_end(None, "sub-agents dies", 1).await;
    let lane = &view.subagents[0];
    assert_eq!(lane.state, SubagentState::Lost);
    assert_eq!(lane.why.as_deref(), Some("Fake stopped while it worked."));
    assert_eq!(state(&view, &sent["turn"]), Some(TurnState::Failed));
    let none = count.wait_for(|count| *count == 0);
    (tokio::time::timeout(Duration::from_secs(10), none).await)
        .expect("nothing is at work")
        .unwrap();
}

/// A sub-agent at work keeps its Harness's process from going idle, after
/// its turn ended too: what it asks is still answered there (ADR 0103,
/// decision 11).
#[tokio::test]
async fn a_harness_with_a_sub_agent_at_work_is_not_let_go() {
    let root = tempfile::tempdir().unwrap();
    let agents = Agents::new(harnesses()).idle_after(Duration::from_millis(100));
    let world = World::new_with(root.path(), agents).await;
    let sent = world.send(None, "sub-agents asks outlive").await;
    let thread = &sent["task"];
    let view = world.until(thread, |v| asked(v).is_some()).await;
    let (question, _) = asked(&view).unwrap();
    tokio::time::sleep(Duration::from_millis(600)).await;
    let view = world.thread(thread).await;
    assert_eq!(
        view.subagents[0].state,
        SubagentState::Asks,
        "still at work"
    );

    world.answer(question, "allow-once").await;
    let view = world.until(thread, |v| lanes_ended(v, 1)).await;
    let lane = &view.subagents[0];
    assert_eq!(lane.state, SubagentState::Done);
    let own = world.subagent(lane).await;
    assert_eq!(
        entries(&own.items)[1..3],
        [
            "tool: pnpm vitest (Done)",
            "question: pnpm vitest (Answered)"
        ],
        "its process heard the answer"
    );
}

/// A Project removed stops its sub-agents at work, each with its own
/// cancel (ADR 0103, decision 11).
#[tokio::test]
async fn removing_a_project_stops_its_sub_agents() {
    let (root, kept) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let recordings = kept.path().join("recordings");
    let harnesses = Harnesses::new(vec![recorded_fake(&recordings)]);
    let world = World::new_with(root.path(), Agents::new(harnesses)).await;
    world.outlived(None, "sub-agents slow outlive").await;
    let child = child_of(root.path());
    let params = json!({ "project": world.project });
    let removed = world.kernel.call(
        world.person(),
        "projects.remove",
        None,
        Some(CommandId::new()),
        params,
    );
    removed.await.unwrap();
    let cancel = ("session/cancel".to_owned(), child);
    for _ in 0..500 {
        if sent_frames(&recordings).contains(&cancel) {
            return;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("no cancel for {}: {:?}", cancel.1, sent_frames(&recordings));
}

/// A Thread in No Project does not move its folder while one of its
/// sub-agents works, as while a turn runs (ADR 0103, decision 11).
#[tokio::test]
async fn a_folder_does_not_move_while_a_sub_agent_works() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let agents = Agents::new(harnesses());
    let kernel = World::open_with(root.path(), owner, agents).await;
    let person = Participant::Person(owner);
    let scratch = json!({ "scratch": true });
    let made = kernel.call(
        person,
        "projects.create",
        None,
        Some(CommandId::new()),
        scratch,
    );
    let made = made.await.unwrap();
    let project = serde_json::from_value(made["id"].clone()).unwrap();
    let world = World {
        kernel,
        owner,
        project,
        harness: "fake".to_owned(),
    };
    world.outlived(None, "sub-agents slow outlive").await;
    let to = root.path().join("Kept");
    let params = json!({ "project": project, "scratch": false, "name": "Kept", "folder": to });
    let refused = world.call_in(None, person, "projects.update", params).await;
    let refused = refused.unwrap_err();
    assert_eq!(refused.code, Code::Conflict, "{refused:?}");
    assert_eq!(refused.message, "A sub-agent still works in this Project.");
    assert!(!to.exists());
}

/// The Person's trust in a Project changed: a process its sub-agents held
/// after their turn is let go, and they end Lost, saying why, their
/// Questions closed (ADR 0103, decisions 3 and 11).
#[tokio::test]
async fn changing_a_projects_trust_lets_go_of_a_process_its_lanes_held() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let sent = world.send(None, "sub-agents asks outlive").await;
    let thread = &sent["task"];
    world.until(thread, |v| asked(v).is_some()).await;
    let trust = json!({ "project": world.project, "trusted": false });
    let person = world.person();
    (world.call_in(None, person, "projects.trust", trust).await).unwrap();
    let view = world.until(thread, |v| lanes_ended(v, 1)).await;
    let lane = &view.subagents[0];
    assert_eq!(lane.state, SubagentState::Lost);
    assert_eq!(
        lane.why.as_deref(),
        Some("Stopped when you changed the Project's trust.")
    );
    assert!(asked(&view).is_none(), "its Question closed");
    assert!(world.listed(thread).await.asking.is_empty());
}

/// A Harness's account changed: a process its sub-agents held after their
/// turn is let go, and they end Lost, saying why, their Questions closed
/// (ADR 0103, decisions 3 and 11).
#[tokio::test]
async fn changing_a_harnesss_account_lets_go_of_a_process_its_lanes_held() {
    let (root, home) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let home = home.path().display().to_string();
    let harnesses = harnesses_with(&[("FAKE_AGENT_HOME", &home)]);
    let world = World::new_with(root.path(), Agents::new(harnesses)).await;
    world.sign_in(world.person(), "fake-browser").await.unwrap();
    let sent = world.send(None, "sub-agents asks outlive").await;
    let thread = &sent["task"];
    world.until(thread, |v| asked(v).is_some()).await;
    let fake = json!({ "harness": "fake" });
    (world.on_machine(world.person(), "sign_out", fake).await).unwrap();
    let view = world.until(thread, |v| lanes_ended(v, 1)).await;
    let lane = &view.subagents[0];
    assert_eq!(lane.state, SubagentState::Lost);
    assert_eq!(
        lane.why.as_deref(),
        Some("Stopped when Fake's account changed.")
    );
    assert!(asked(&view).is_none(), "its Question closed");
    assert!(world.listed(thread).await.asking.is_empty());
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

/// A Thread handed to another Harness takes on, as it moves, the models
/// that Harness offers and the options a new Thread there starts with, not
/// its own: one that never ran there offers none until its first turn. Its
/// mode and plan stay (ADR 0078, decision 5).
#[tokio::test]
async fn a_thread_handed_to_another_harness_takes_its_models_at_once() {
    let (root, kept) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let recordings = kept.path().join("recordings");
    let world = World::new_with(root.path(), Agents::new(fake_and_other(&recordings))).await;
    let (thread, ran) = world.finish(None, "hello").await;
    assert!(!ran.offer.options.is_empty(), "Fake's models");
    let chosen = json!({ "mode": "supervised", "options": { "model": "smart" } });
    world.configure(&thread, chosen).await;

    let switch = json!({ "thread": thread, "harness": "other" });
    (world.call(world.person(), "agents.switch", switch).await).unwrap();
    let view = world.thread(&thread).await;
    assert_eq!(view.offer, Offer::default(), "Other never ran: none yet");
    assert!(view.settings.options.is_empty(), "not Fake's smart");
    assert_eq!(view.settings.mode, Mode::Supervised, "its mode stays");

    // Back on Fake, it takes Fake's again.
    let switch = json!({ "thread": thread, "harness": "fake" });
    (world.call(world.person(), "agents.switch", switch).await).unwrap();
    let view = world.thread(&thread).await;
    assert_eq!(view.offer.options, ran.offer.options);
}

/// A Thread moved to another account is not refused while its sub-agents
/// work: they go on where they began until its next turn starts there,
/// which stops them, then closes the old session (ADR 0103, decision 11).
#[tokio::test]
async fn a_thread_moved_to_another_account_stops_its_lanes_when_its_next_turn_starts() {
    let (root, kept) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let recordings = kept.path().join("recordings");
    let world = World::new_with(root.path(), Agents::new(fake_and_other(&recordings))).await;
    let (sent, _) = world.outlived(None, "sub-agents slow outlive").await;
    let (thread, child) = (&sent["task"], child_of(root.path()));
    let switch = json!({ "thread": thread, "harness": "other" });
    (world.call(world.person(), "agents.switch", switch).await).unwrap();
    let view = world.thread(thread).await;
    let was = view.subagents[0].id;
    assert_eq!(
        view.subagents[0].state,
        SubagentState::Running,
        "it goes on"
    );

    // The fake Agent reads its words in the history handed over, and
    // starts another there: only the one that began before counts.
    world.finish(Some(thread), "hello").await;
    let ended =
        |v: &ThreadView| (v.subagents.iter()).any(|one| one.id == was && !one.state.works());
    let view = world.until(thread, ended).await;
    let lane = (view.subagents.iter()).find(|one| one.id == was).unwrap();
    assert_eq!(lane.state, SubagentState::Lost);
    assert_eq!(
        lane.why.as_deref(),
        Some("Stopped when the Task moved to Other.")
    );
    let frames = sent_frames(&recordings);
    let root_session = frames
        .iter()
        .find(|(method, _)| method == "session/prompt")
        .map(|(_, session)| session.clone())
        .unwrap();
    let at = |frame: (&str, &str)| {
        let frame = (frame.0.to_owned(), frame.1.to_owned());
        frames.iter().position(|one| *one == frame)
    };
    let cancelled = at(("session/cancel", &child)).expect("its sub-agent stopped");
    let closed = at(("session/close", &root_session)).expect("the old session closed");
    assert!(cancelled < closed, "{frames:?}");
}

/// A Thread moved while its sub-agent asks: as its next turn starts on
/// the new account, Banda stops the sub-agent and closes the old session,
/// and tells its Harness nobody will answer, as ACP asks after a cancel.
/// The sub-agent ends Lost, and its Question closes (ADR 0103, decision
/// 11).
#[tokio::test]
async fn a_thread_moved_while_its_sub_agent_asks_stops_it_and_closes_its_question() {
    let (root, kept) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let recordings = kept.path().join("recordings");
    let world = World::new_with(root.path(), Agents::new(fake_and_other(&recordings))).await;
    let sent = world.send(None, "sub-agents asks outlive").await;
    let thread = &sent["task"];
    let view = world.until(thread, |v| asked(v).is_some()).await;
    let (was, child) = (view.subagents[0].id, child_of(root.path()));
    let (question, _) = asked(&view).unwrap();
    let switch = json!({ "thread": thread, "harness": "other" });
    (world.call(world.person(), "agents.switch", switch).await).unwrap();
    world.finish(Some(thread), "hello").await;
    let ended =
        |v: &ThreadView| (v.subagents.iter()).any(|one| one.id == was && !one.state.works());
    let view = world.until(thread, ended).await;
    let lane = (view.subagents.iter()).find(|one| one.id == was).unwrap();
    assert_eq!(
        (lane.state, lane.why.as_deref()),
        (
            SubagentState::Lost,
            Some("Stopped when the Task moved to Other.")
        )
    );
    // The fake Agent reads its words in the history handed over, and
    // starts another there, which may ask: only the first's counts.
    let open = |item: &Item| {
        matches!(
            item.body,
            Body::Question {
                state: QuestionState::Open,
                ..
            }
        )
    };
    let its = (view.items.iter())
        .find(|item| item.id == question)
        .unwrap();
    assert!(!open(its), "its Question closed: {its:?}");
    let listed = world.listed(thread).await;
    assert!(listed.asking.iter().all(|one| one.item != question));
    let frames = sent_lines(&recordings);
    let to = |frame: &Value| frame["params"]["sessionId"].as_str().map(str::to_owned);
    let root_session = (frames.iter())
        .find(|frame| frame["method"] == "session/prompt")
        .and_then(to)
        .unwrap();
    let sent = |method: &str, session: &str| {
        (frames.iter())
            .position(|frame| frame["method"] == method && to(frame).as_deref() == Some(session))
    };
    let cancelled = sent("session/cancel", &child).expect("its sub-agent stopped");
    let closed = sent("session/close", &root_session).expect("the old session closed");
    let unanswered = (frames.iter())
        .position(|frame| frame["result"]["outcome"]["outcome"] == "cancelled")
        .expect("its Question answered Cancelled");
    assert!(cancelled < unanswered && cancelled < closed, "{frames:?}");
}

/// A Thread whose sub-agents work goes on with another account: `go_on` is
/// not refused, and the sub-agents end Lost as its turn starts there (ADR
/// 0103, decision 11).
#[tokio::test]
async fn go_on_moves_a_thread_whose_sub_agents_work() {
    let (root, kept) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let recordings = kept.path().join("recordings");
    let world = World::new_with(root.path(), Agents::new(fake_and_other(&recordings))).await;
    let (sent, _) = world.outlived(None, "sub-agents slow outlive").await;
    let thread = &sent["task"];
    let (_, view) = world.finish(Some(thread), "over the limit").await;
    assert_eq!(view.turns[1].state, TurnState::Failed);
    assert!(view.subagents[0].state.works());
    let was = view.subagents[0].id;
    let go_on = json!({ "turn": view.turns[1].id, "harness": "other" });
    (world.call(world.person(), "agents.go_on", go_on).await).unwrap();
    // The fake Agent reads its words in the history handed over, and
    // starts another there: only the one that began before counts.
    let ended = |v: &ThreadView| {
        v.thread.harness == "other"
            && (v.subagents.iter()).any(|one| one.id == was && !one.state.works())
    };
    let view = world.until(thread, ended).await;
    let lane = (view.subagents.iter()).find(|one| one.id == was).unwrap();
    assert_eq!(lane.state, SubagentState::Lost);
    assert_eq!(
        lane.why.as_deref(),
        Some("Stopped when the Task moved to Other.")
    );
}

/// A sub-agent its Harness does not let Banda stop alone gets no cancel
/// as its Thread moves: the old session closes, and it ends Lost (ADR
/// 0103, decision 11).
#[tokio::test]
async fn a_sub_agent_that_cannot_be_stopped_alone_gets_no_cancel_as_its_thread_moves() {
    let (root, kept) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let recordings = kept.path().join("recordings");
    let world = World::new_with(root.path(), Agents::new(fake_and_other(&recordings))).await;
    let (sent, view) = world
        .outlived(None, "sub-agents slow outlive refuses")
        .await;
    let (thread, child) = (&sent["task"], child_of(root.path()));
    let was = view.subagents[0].id;
    assert!(!view.subagents[0].can_stop);
    let switch = json!({ "thread": thread, "harness": "other" });
    (world.call(world.person(), "agents.switch", switch).await).unwrap();
    world.finish(Some(thread), "hello").await;
    let ended =
        |v: &ThreadView| (v.subagents.iter()).any(|one| one.id == was && !one.state.works());
    let view = world.until(thread, ended).await;
    let lane = (view.subagents.iter()).find(|one| one.id == was).unwrap();
    assert_eq!(
        (lane.state, lane.why.as_deref()),
        (
            SubagentState::Lost,
            Some("Stopped when the Task moved to Other.")
        )
    );
    let frames = sent_frames(&recordings);
    let root_session = (frames.iter())
        .find(|(method, _)| method == "session/prompt")
        .map(|(_, session)| session.clone())
        .unwrap();
    let heard = |method: &str, session: &str| {
        (frames.iter()).any(|(one, to)| one == method && to == session)
    };
    assert!(heard("session/close", &root_session), "{frames:?}");
    assert!(!heard("session/cancel", &child), "{frames:?}");
}

/// A sub-agent that ended gets no cancel as its Thread moves, though its
/// Harness would let Banda stop it alone: only those at work are stopped
/// (ADR 0103, decision 11).
#[tokio::test]
async fn a_sub_agent_that_ended_gets_no_cancel_as_its_thread_moves() {
    let (root, kept) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let recordings = kept.path().join("recordings");
    let world = World::new_with(root.path(), Agents::new(fake_and_other(&recordings))).await;
    let (sent, view) = world.lanes_end(None, "sub-agents", 1).await;
    let (thread, child) = (&sent["task"], child_of(root.path()));
    let switch = json!({ "thread": thread, "harness": "other" });
    (world.call(world.person(), "agents.switch", switch).await).unwrap();
    world.finish(Some(thread), "hello").await;
    let frames = sent_frames(&recordings);
    assert!(
        frames.iter().any(|(method, _)| method == "session/close"),
        "{frames:?}"
    );
    assert!(
        !frames
            .iter()
            .any(|frame| *frame == ("session/cancel".to_owned(), child.clone())),
        "{frames:?}"
    );
    let now = world.thread(thread).await;
    assert_eq!(now.subagents[0], view.subagents[0], "as it ended");
}

/// While a sub-agent works, after its turn too, its Thread neither forks
/// nor goes back; once it ends, it does (ADR 0103, Open questions).
#[tokio::test]
async fn while_sub_agents_work_fork_and_rewind_wait() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    // In the background, the fake Agent names its replies, as forks need.
    let sent = world.send(None, "sub-agents asks outlive background").await;
    let thread = &sent["task"];
    let view = world.until(thread, |v| asked(v).is_some()).await;
    let turn = view.turns[0].id;
    assert_eq!(view.turns[0].state, TurnState::Done);
    assert!(!view.turns[0].can.fork && !view.turns[0].can.rewind);
    let fork = json!({ "turn": turn });
    let refused = world
        .call(world.person(), "agents.fork", fork.clone())
        .await;
    assert_eq!(
        refused.unwrap_err().message,
        "The Task can be forked once its sub-agents end."
    );
    let refused = world
        .call(world.person(), "agents.rewind", fork.clone())
        .await;
    assert_eq!(
        refused.unwrap_err().message,
        "The Task can go back once its sub-agents end."
    );

    world.answer(asked(&view).unwrap().0, "allow-once").await;
    let view = world.until(thread, |v| lanes_ended(v, 1)).await;
    assert!(view.turns[0].can.fork && view.turns[0].can.rewind);
    (world.call(world.person(), "agents.fork", fork).await).unwrap();
}

/// Back to before a turn, its sub-agents go with it, nested ones too, and
/// the window's fold of the rewind agrees (ADR 0103; ADR 0027).
#[tokio::test]
async fn a_rewind_takes_the_lanes_of_its_turns_with_them() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    // A named reply to go back to.
    let (thread, before) = world.finish(None, "remember apples").await;
    let (sent, view) = world
        .lanes_end(Some(&thread), "sub-agents nested edit", 2)
        .await;
    assert_eq!(view.edits.len(), 1);
    let lanes = view.subagents.clone();
    let rewind = json!({ "turn": sent["turn"] });
    (world.call(world.person(), "agents.rewind", rewind).await).unwrap();
    let view = world.thread(&thread).await;
    assert!(view.subagents.is_empty() && view.edits.is_empty());
    assert_eq!(texts(&view), texts(&before));
    for lane in &lanes {
        let params = json!({ "subagent": lane.id });
        let gone = world.call(world.person(), "agents.subagent", params).await;
        assert_eq!(gone.unwrap_err().code, Code::NotFound);
    }
    let rewound = world.facts("thread.rewound").await;
    assert_eq!(rewound.len(), 1);
    assert!(view.at >= rewound[0].seq, "the view spans the rewind");
}

/// A fork copies a Thread's sub-agents under IDs of their own, and its
/// copied Questions name the copy that asks (ADR 0103; ADR 0027).
#[tokio::test]
async fn a_fork_rewrites_who_asks_in_its_copied_questions() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    // In the background, the fake Agent names its replies, as forks need.
    let sent = world.send(None, "sub-agents asks background").await;
    let thread = &sent["task"];
    let view = world.until(thread, |v| asked(v).is_some()).await;
    world.answer(asked(&view).unwrap().0, "allow-once").await;
    let view = world
        .until(thread, |v| !ongoing(v, &sent["turn"]) && lanes_ended(v, 1))
        .await;
    let fork = json!({ "turn": sent["turn"] });
    let forked = (world.call(world.person(), "agents.fork", fork).await).unwrap();
    let copy = world.thread(&forked["thread"]).await;
    assert_eq!(copy.subagents.len(), 1);
    let lane = &copy.subagents[0];
    assert_ne!(lane.id, view.subagents[0].id);
    let asks: Vec<_> = (copy.items.iter())
        .filter_map(|item| match &item.body {
            Body::Question { sub, .. } => Some(*sub),
            _ => None,
        })
        .collect();
    assert_eq!(asks, [Some(lane.id)]);
    let own = world.subagent(lane).await;
    assert!(
        (own.items.iter()).any(|item| matches!(item.body, Body::Question { .. })),
        "{:?}",
        entries(&own.items)
    );
}

/// A sub-agent's edit counts in the turn that started it, alike on the
/// changes card and in the Diff: the Thread's view holds the call among its
/// edits, and not among its entries (ADR 0103, decision 8).
#[tokio::test]
async fn the_threads_changes_card_and_diff_agree_on_a_sub_agents_edits() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (sent, view) = world.lanes_end(None, "sub-agents edit", 1).await;
    let [edit] = view.edits.as_slice() else {
        panic!("one edit: {:?}", view.edits);
    };
    assert!(matches!(
        edit.body,
        Body::Tool {
            tool: ToolKind::Edit,
            ..
        }
    ));
    assert_eq!(json!(edit.turn), sent["turn"]);
    assert!(view.items.iter().all(|item| item.id != edit.id));
    let changes = |turn: Option<&Value>| {
        let params = json!({ "thread": sent["task"], "turn": turn });
        world.call(world.person(), "agents.changes", params)
    };
    let listed = changes(None).await.unwrap();
    assert_eq!(listed["turns"][0]["turn"], sent["turn"], "{listed}");
    assert_eq!(listed["turns"][0]["n"], 1);
    let files = changes(Some(&sent["turn"])).await.unwrap();
    let path = files["files"][0]["path"].as_str().unwrap();
    assert!(Path::new(path).ends_with("src/util.ts"), "{files}");
    assert_eq!(files["files"].as_array().unwrap().len(), 1);
}

/// What a sub-agent writes after its turn moves its Thread nowhere: the
/// list's order stays; the Agent's next reply moves it (ADR 0103, decision
/// 8). Its Thread works while it does, so it is not archived until it ends
/// (decision 19).
#[tokio::test]
async fn a_sub_agents_writes_after_its_turn_move_the_thread_nowhere() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (sent, _) = world.outlived(None, "sub-agents outlive").await;
    let thread = &sent["task"];
    let refused = world
        .archive(world.person(), thread, true)
        .await
        .unwrap_err();
    assert_eq!(refused.code, Code::Conflict, "{refused:?}");
    let changed = world.changed(thread).await;
    let (other, _) = world.finish(None, "hello").await;
    let order = || async {
        let list = world.threads().await.threads;
        list.iter().map(|one| one.thread.id).collect::<Vec<_>>()
    };
    let before = order().await;
    world.until(thread, |v| lanes_ended(v, 1)).await;
    let listed = world.listed(thread).await;
    assert_eq!(listed.thread.updated_at, changed);
    assert!(!listed.works(), "{listed:?}");
    assert_eq!(order().await, before);

    world.finish(Some(thread), "hello again").await;
    let listed = world.listed(thread).await;
    assert!(listed.thread.updated_at > changed);
    assert!(world.changed(&other).await <= listed.thread.updated_at);
}

/// A Visual a sub-agent shows after its turn ended lands in its Thread,
/// in the turn that started it, and moves the Thread nowhere (ADR 0103,
/// decisions 1 and 8).
#[tokio::test]
async fn a_sub_agents_visual_lands_in_its_thread_after_the_turn_ended() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (sent, _) = world.outlived(None, "sub-agents slow outlive").await;
    let thread = &sent["task"];
    let changed = world.changed(thread).await;
    let agent = Participant::Agent(world.listed(thread).await.agent);
    let page = "<!doctype html><p>Hi</p>";
    let show = json!({ "html": page, "title": "A mockup", "height": 120 });
    (world.call(agent, "agents.show_visual", show).await).unwrap();
    let view = world.thread(thread).await;
    let shown = view.items.last().unwrap();
    assert!(
        matches!(shown.body, Body::Visual { .. }),
        "{:?}",
        texts(&view)
    );
    assert_eq!(
        (json!(shown.turn), shown.author),
        (sent["turn"].clone(), agent)
    );
    let row: Option<String> = (store_of(root.path()).query_row(
        "SELECT sub FROM agents_items WHERE id = ?1",
        [shown.id.to_string()],
        |row| row.get(0),
    ))
    .unwrap();
    assert_eq!(row, None, "the Task's own entry");
    assert_eq!(world.changed(thread).await, changed);
}

/// What a Thread answers another Thread's Agent is its Agent's last reply,
/// never one of its sub-agents' (ADR 0103, decision 8; ADR 0019). A smoke
/// check only: the fake's Agent always replies after its sub-agent, so it
/// passes either way. `store.rs`'s
/// `lane_rows_stay_out_of_replies_plans_and_handoff_turns` holds the rule.
#[tokio::test]
async fn an_answer_back_to_another_thread_is_the_agents_reply_not_a_sub_agents() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (a, asking) = world.finish(None, "hello").await;
    let (b, _) = world.finish(None, "hi there").await;
    (world.write(agent_of(&asking), Some(&b), "sub-agents").await).unwrap();
    world
        .until(&b, |v| settled(2)(v) && lanes_ended(v, 1))
        .await;
    let view = world.until(&a, settled(2)).await;
    let answer = view
        .items
        .iter()
        .find(|item| item.id == view.turns[1].message);
    let Some(Body::Message {
        text,
        answers: true,
        ..
    }) = answer.map(|item| &item.body)
    else {
        panic!("an answer: {:?}", texts(&view));
    };
    assert_eq!(text, "The sub-agents said: alpha.");
}

/// A sub-agent's words move when its Thread last stepped, at most once a
/// second, and never what its turn does (ADR 0103, decision 8; ADR 0099).
#[tokio::test]
async fn a_sub_agents_words_move_stepped_but_not_doing() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    // Its process is up, so its turn's first second is its sub-agent's.
    let (thread, _) = world.finish(None, "hello").await;
    let sent = world.send(Some(&thread), "sub-agents asks form slow").await;
    let view = world.until(&thread, |v| asked(v).is_some()).await;
    let (allowed, _) = asked(&view).unwrap();
    world.answer(allowed, "allow-once").await;
    let form = |v: &ThreadView| asked(v).filter(|(item, _)| *item != allowed);
    let view = world.until(&thread, |v| form(v).is_some()).await;
    let before = world.listed(&thread).await.now;

    // A second on, they move it. That they leave it within a second is
    // `doing.rs`'s unit test: a wall clock under load cannot hold it here.
    tokio::time::sleep(Duration::from_millis(1100)).await;
    let answered = banda_kernel::now_ms();
    let values = json!({ "question_0": "Blue" });
    let params = json!({ "item": form(&view).unwrap().0, "choice": "accept", "values": values });
    (world.call(world.person(), "agents.answer", params).await).unwrap();
    let mut now = world.listed(&thread).await.now;
    for _ in 0..500 {
        if now.stepped.is_some_and(|at| at >= answered) {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
        now = world.listed(&thread).await.now;
    }
    assert!(now.stepped.is_some_and(|at| at >= answered), "{now:?}");
    assert_eq!(now.doing, before.doing, "what its turn does stays its own");

    // Its turn stopped, its Harness stops it too: Stopped, with no why, as
    // nobody asked it alone (ADR 0103, decision 23).
    let stop = json!({ "turn": sent["turn"] });
    (world.call(world.person(), "agents.stop", stop).await).unwrap();
    let view = world.until(&thread, |v| lanes_ended(v, 1)).await;
    let lane = &view.subagents[0];
    assert_eq!(
        (lane.state, lane.why.as_deref(), lane.can_stop),
        (SubagentState::Stopped, None, false)
    );
    let told = world.told_ended(lane, 1).await;
    assert_eq!(
        told.last().map(String::as_str),
        Some("ended stopped"),
        "{told:?}"
    );
}

/// A load replays a session's sub-agents before Banda hears its lanes:
/// nothing is written, and the child its Harness takes up later goes on
/// in its lane. Codex names a sub-agent's session after its parent's and
/// its number, so the second the loaded session starts is the one it
/// started before (ADR 0103, decision 7).
#[test]
fn a_load_that_replays_sub_agents_writes_nothing_and_a_later_update_goes_on_in_its_lane() {
    let (root, sessions) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let kept = sessions.path().to_str().unwrap().to_owned();
    let agents = || {
        let env = [
            ("FAKE_AGENT_NO_RESUME", "1"),
            ("FAKE_AGENT_SESSIONS", kept.as_str()),
        ];
        Agents::new(harnesses_with(&env))
    };
    across_a_restart(
        root.path(),
        agents,
        async |world| {
            let (sent, view) = world.lanes_end(None, "sub-agents codex load", 1).await;
            (sent["task"].clone(), view.subagents[0].clone())
        },
        async |world, (thread, was)| {
            let (_, view) = world
                .lanes_end(Some(&thread), "sub-agents codex three", 3)
                .await;
            let ids: Vec<_> = view.subagents.iter().map(|lane| lane.id).collect();
            assert!(ids.contains(&was.id), "{ids:?}");
            let anchors = (texts(&view).into_iter())
                .filter(|line| line.starts_with("sub-agent: "))
                .count();
            assert_eq!(anchors, 3, "one each");
            assert_eq!(world.facts("subagent.started").await.len(), 3);
            assert_eq!(
                world.told_ended(&was, 2).await,
                [
                    "started",
                    "changed model=6 Luna",
                    "changed can_stop=true",
                    "ended done",
                    "changed state=running",
                    "changed can_stop=true",
                    "ended done",
                ]
            );
            let lane = view
                .subagents
                .iter()
                .find(|lane| lane.id == was.id)
                .unwrap();
            assert_eq!((lane.turn, lane.state), (was.turn, SubagentState::Done));
            let own = world.subagent(lane).await;
            let replies = (entries(&own.items).into_iter())
                .filter(|line| line == "message: alpha")
                .count();
            assert_eq!(
                replies,
                2,
                "none from the replay: {:?}",
                entries(&own.items)
            );
        },
    );
}

/// Two sub-agents of one Thread whose calls have the same IDs, as a new
/// process numbers them again, keep each its own (ADR 0103, decision 8).
#[tokio::test]
async fn two_lanes_with_the_same_call_id_keep_their_own_calls() {
    let root = tempfile::tempdir().unwrap();
    let agents = Agents::new(harnesses()).idle_after(Duration::from_millis(100));
    let world = World::new_with(root.path(), agents).await;
    let (sent, first) = world.lanes_end(None, "sub-agents", 1).await;
    let thread = &sent["task"];
    let before = world.subagent(&first.subagents[0]).await;
    // Its process is let go, and the next starts its numbers again.
    tokio::time::sleep(Duration::from_millis(600)).await;
    let (_, view) = world.lanes_end(Some(thread), "sub-agents three", 4).await;
    let (one, two) = (&view.subagents[0], &view.subagents[2]);
    assert_eq!(
        (one.title.as_str(), two.title.as_str()),
        ("Read a.txt one line", "Read a.txt one line")
    );
    let (mine, theirs) = (world.subagent(one).await, world.subagent(two).await);
    assert_eq!(mine.items, before.items, "the first keeps its own");
    assert_eq!(
        entries(&theirs.items),
        ["tool: Read a.txt (Done)", "message: alpha"]
    );
    assert_ne!(mine.items[0].id, theirs.items[0].id);
    // Their child sessions, `child-<process>-<n>`, prove the IDs met: the
    // same number, from two processes.
    let numbered = |lane: &Subagent| {
        let evidence = evidence_of(root.path(), lane.id);
        let (process, n) = evidence
            .trim_start_matches("child-")
            .split_once('-')
            .unwrap();
        (process.to_owned(), n.to_owned())
    };
    let (first, second) = (numbered(one), numbered(two));
    assert_eq!(first.1, second.1, "the same call IDs");
    assert_ne!(first.0, second.0, "from another process");
}

impl World {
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

#[tokio::test]
async fn a_person_moves_a_thread_to_another_project_whole_and_its_session_goes_on_there() {
    let root = tempfile::tempdir().unwrap();
    let work = World::new(root.path()).await;
    let (home, home_folder) = work.beside("Home").await;
    let work_folder = work.folder().await;
    let person = work.person();
    let shot = work
        .attach(person, "image/png", PNG, Some("shot.png"))
        .await
        .unwrap();
    let sent = work.send_images("what is this", &[&shot]).await;
    let thread = sent["task"].clone();
    work.ended(&sent).await;
    let (_, (session, process)) = ask_session(&work, Some(&thread)).await;
    work.call(person, "agents.read", json!({ "thread": thread }))
        .await
        .unwrap();
    let listed = work.listed(&thread).await;
    let before = work.thread(&thread).await;

    work.move_to(person, &thread, home.project).await.unwrap();

    // It left the Project it was in, which says where it went.
    assert!(!work.lists(&thread).await);
    let gone = work
        .call(person, "agents.task", json!({ "thread": thread }))
        .await
        .unwrap_err();
    assert_eq!(gone.code, Code::NotFound);
    let left = work.facts("thread.left").await;
    assert_eq!(
        left.iter().map(|e| &e.payload).collect::<Vec<_>>(),
        [&json!({ "thread": thread, "to": home.project })]
    );
    // Its list keeps where it went, for a window that was closed then
    // (ADR 0150, decision 7); the list it is in keeps nothing.
    let went = json!([{ "thread": thread, "to": home.project }]);
    assert_eq!(
        serde_json::to_value(work.threads().await.went).unwrap(),
        went
    );
    assert!(home.threads().await.went.is_empty());
    // It is in the other whole, its marks too, and says it came.
    let there = home.listed(&thread).await;
    assert_eq!(there.thread, listed.thread, "the same Task, at its place");
    assert_eq!((there.seen, there.latest), (listed.seen, listed.latest));
    let arrived = home.facts("thread.arrived").await;
    assert_eq!(
        arrived.iter().map(|e| &e.payload).collect::<Vec<_>>(),
        [&json!({ "thread": thread, "from": work.project })]
    );
    let view = home.thread(&thread).await;
    assert_eq!(view.turns, before.turns);
    assert_eq!(view.items[..before.items.len()], before.items[..]);
    assert_eq!(
        texts(&view)[before.items.len()..],
        [format!(
            "notice: Moved here from “Work”. Its Agent works in {} from now on; what it \
             changed in {} stays there.",
            home_folder.display(),
            work_folder.display()
        )]
    );
    // Its image came along.
    let read = home
        .call(person, "agents.image", json!({ "image": shot["id"] }))
        .await
        .unwrap();
    assert_eq!(BASE64.decode(read["data"].as_str().unwrap()).unwrap(), PNG);

    // Its session goes on there, in a process of that Project, and its
    // Agent works in that Project's folder.
    let (_, (again, other)) = ask_session(&home, Some(&thread)).await;
    assert_eq!(again, session, "the same session");
    assert_ne!(other, process, "in the other Project's process");
    let done = home.send(Some(&thread), "on disk").await;
    home.ended(&done).await;
    assert!(home_folder.join("made.txt").is_file());
    assert!(!work_folder.join("made.txt").exists());

    // Moved where it is, it stays; its Agent moves it only where its
    // Person trusts the Project, to a Project there is.
    home.move_to(person, &thread, home.project).await.unwrap();
    assert!(home.lists(&thread).await);
    let trust = |trusted: bool| json!({ "project": home.project, "trusted": trusted });
    let untrusted = home.call_in(None, person, "projects.trust", trust(false));
    untrusted.await.unwrap();
    let refused = home
        .move_to(agent_of(&view), &thread, work.project)
        .await
        .unwrap_err();
    assert_eq!(refused.code, Code::Forbidden, "{refused:?}");
    let nowhere = home
        .move_to(person, &thread, ProjectId::new())
        .await
        .unwrap_err();
    assert_eq!(nowhere.code, Code::NotFound, "{nowhere:?}");
    let none = json!(banda_agents::model::ThreadId::new());
    let none = home.move_to(person, &none, work.project).await.unwrap_err();
    assert_eq!(none.code, Code::NotFound, "{none:?}");
    assert!(home.lists(&thread).await && !work.lists(&thread).await);

    // Trusted, its Agent moves it as its Person does, and the move is
    // its own (ADR 0162, decisions 4 and 7).
    home.call_in(None, person, "projects.trust", trust(true))
        .await
        .unwrap();
    let params = json!({ "thread": thread, "project": work.project });
    let moved = home.by_pass(agent_of(&view), "agents.move_task", params);
    moved.await.unwrap();
    assert!(!home.lists(&thread).await && work.lists(&thread).await);
    let arrived = work.facts("thread.arrived").await;
    assert_eq!(arrived.last().unwrap().author, agent_of(&view));
}

// An Agent asks for its Task's move, and cancels it, where its Person
// trusts its Project, as they do; in one they do not, it is refused (ADR
// 0162, decision 7). The job carries it as the Agent.
#[tokio::test]
async fn an_agent_asks_for_its_tasks_move_and_cancels_it_where_its_person_trusts_the_project() {
    let root = tempfile::tempdir().unwrap();
    let work = World::new(root.path()).await;
    let (home, _) = work.beside("Home").await;
    let person = work.person();
    let sent = work.send(None, "wait").await;
    let thread = sent["task"].clone();
    work.until(&thread, |v| {
        texts(v).contains(&"message: Waiting.".to_owned())
    })
    .await;
    let agent = Participant::Agent(work.listed(&thread).await.agent);
    let as_agent = |method: &'static str, params: Value| work.by_pass(agent, method, params);
    let trust = async |trusted: bool| {
        let trust = json!({ "project": work.project, "trusted": trusted });
        let said = work.call_in(None, person, "projects.trust", trust);
        said.await.unwrap();
    };
    let ask = json!({ "thread": thread, "project": home.project, "name": "Home" });
    let cancel = json!({ "thread": thread });

    trust(false).await;
    let refused = as_agent("agents.move_to", ask.clone()).await.unwrap_err();
    assert_eq!(refused.code, Code::Forbidden, "{refused:?}");
    trust(true).await;
    // Its words in the moved Task would be its Person's, and a door it
    // names is checked against no machine of theirs yet.
    let mut words = ask.clone();
    words["message"] = json!("go on");
    let refused = as_agent("agents.move_to", words).await.unwrap_err();
    assert!(
        refused.message.starts_with("`message` is your Person's"),
        "{refused:?}"
    );
    let mut there = ask.clone();
    there["there"] = json!({
        "machine": "devbox", "host_key": "AAAA", "device": uuid::Uuid::now_v7(),
        "project": home.project,
    });
    let refused = as_agent("agents.move_to", there).await.unwrap_err();
    assert_eq!(refused.code, Code::Forbidden, "{refused:?}");
    as_agent("agents.move_to", ask).await.unwrap();
    trust(false).await;
    let refused = as_agent("agents.cancel_move", cancel.clone()).await;
    assert_eq!(refused.unwrap_err().code, Code::Forbidden);
    trust(true).await;
    as_agent("agents.cancel_move", cancel.clone())
        .await
        .unwrap();
    let none = as_agent("agents.cancel_move", cancel).await.unwrap_err();
    assert_eq!(none.code, Code::NotFound, "{none:?}");
    assert!(work.lists(&thread).await && !home.lists(&thread).await);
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

/// The Task `heard` next says was given to carry, in time.
async fn next_carried(heard: &Heard) -> Value {
    let mut heard = heard.lock().await;
    let one = tokio::time::timeout(Duration::from_secs(20), heard.recv()).await;
    json!(one.expect("a Task is carried").unwrap().thread)
}

impl World {
    /// The Person asks for `thread`'s move to the Project `to`.
    async fn ask_move(
        &self,
        thread: &Value,
        to: ProjectId,
    ) -> Result<Value, banda_kernel::Refusal> {
        let ask = json!({ "thread": thread, "project": to });
        self.call(self.person(), "agents.move_to", ask).await
    }

    /// Waits until `agents.moving` says these Tasks, and no other.
    async fn until_moving(&self, threads: &[&Value]) {
        let says = (self.kernel).stream(
            self.person(),
            "agents.moving",
            Some(self.project),
            json!({}),
        );
        let mut says = says.await.unwrap();
        loop {
            let piece = next_piece(&mut says).await;
            let said: Vec<&Value> = (piece.as_array().unwrap().iter())
                .map(|one| &one["thread"])
                .collect();
            if said == threads {
                return;
            }
        }
    }
}

/// The store of `project`, beneath the tests' `root`, and its data.
fn store_in(root: &Path, project: ProjectId) -> (rusqlite::Connection, PathBuf) {
    let data = root.join(".data/projects").join(project.to_string());
    let sql = rusqlite::Connection::open(data.join("project.sqlite3")).unwrap();
    sql.busy_timeout(Duration::from_secs(5)).unwrap();
    (sql, data)
}

/// A Task that waits longer than a day for its rest moves still (#3700):
/// no later ask lets go of its own, and nothing says it waits once it
/// went.
#[tokio::test]
async fn a_move_asked_for_days_ago_goes_once_its_task_rests() {
    let root = tempfile::tempdir().unwrap();
    let (said, heard) = given();
    let work = World::new_with(root.path(), carried_by(&said, false)).await;
    let (home, _) = work.beside("Home").await;
    let sent = work.send(None, "wait").await;
    let long = sent["task"].clone();
    work.ask_move(&long, home.project).await.unwrap();
    work.until_moving(&[&long]).await;
    let (sql, _) = store_in(root.path(), work.project);
    let aged = sql.execute(
        "UPDATE agents_moves SET asked = json_set(asked, '$.asked_at', 1000)",
        [],
    );
    assert_eq!(aged.unwrap(), 1);

    let (other, _) = work.finish(None, "hello").await;
    work.ask_move(&other, home.project).await.unwrap();
    assert_eq!(next_carried(&heard).await, other);
    let again = work.ask_move(&long, home.project).await.unwrap_err();
    assert_eq!(again.code, Code::Conflict, "it waits still: {again:?}");

    work.on_turn("agents.stop", &sent["turn"]).await.unwrap();
    assert_eq!(next_carried(&heard).await, long);
    work.until_moving(&[]).await;
}

/// A move the outbox gave up on, as one whose ask this engine cannot read,
/// says so in its Task, waits no more, and may be asked for again at once,
/// as its line says (#3700). Cancelled before, it is gone too.
#[tokio::test]
async fn a_move_given_up_on_can_be_asked_for_again() {
    let root = tempfile::tempdir().unwrap();
    let (said, heard) = given();
    let work = World::new_with(root.path(), carried_by(&said, false)).await;
    let (home, _) = work.beside("Home").await;
    let sent = work.send(None, "wait").await;
    let thread = sent["task"].clone();
    let (sql, _) = store_in(root.path(), work.project);
    let ask_unread = async || {
        work.ask_move(&thread, home.project).await.unwrap();
        let spoilt = sql.execute("UPDATE agents_moves SET asked = 'null'", []);
        assert_eq!(spoilt.unwrap(), 1);
    };
    ask_unread().await;
    let cancel = json!({ "thread": thread });
    let cancelled = work.call(work.person(), "agents.cancel_move", cancel);
    cancelled.await.unwrap();
    work.until_moving(&[]).await;

    ask_unread().await;
    work.on_turn("agents.stop", &sent["turn"]).await.unwrap();
    let gave_up = |text: &String| text.starts_with("notice: This Task did not move");
    let says = |v: &ThreadView| texts(v).iter().any(gave_up);
    work.until_within(Duration::from_secs(60), &thread, says)
        .await;
    work.until_moving(&[]).await;
    work.ask_move(&thread, home.project).await.unwrap();
    assert_eq!(next_carried(&heard).await, thread);
    work.until_moving(&[]).await;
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
    /// The Person's words are refused for good, and what is said without
    /// them is heard: else no last word is.
    refuses_words: bool,
    /// Held weakly, as the kernel holds it.
    kernel: Mutex<Option<(std::sync::Weak<Kernel>, PersonId)>>,
}

impl Stepping {
    fn new() -> Arc<Stepping> {
        Stepping::that(false)
    }

    fn that(refuses_words: bool) -> Arc<Stepping> {
        let (comes, heard) = tokio::sync::mpsc::unbounded_channel();
        Arc::new(Stepping {
            steps: tokio::sync::Semaphore::new(0),
            comes,
            heard: tokio::sync::Mutex::new(heard),
            said: Mutex::default(),
            refuses_words,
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
            json!({ "thread": moved.thread, "project": moved.project }),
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
        if self.refuses_words && moved.message.is_some() {
            return Err(banda_kernel::Refusal::conflict("It may have run."));
        }
        self.comes_to("rest").await;
        match self.refuses_words {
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

/// A carrier whose Tasks land on the other machine and are not heard of,
/// and what that machine answers as each copy is given back, in order;
/// what it was asked, as a letter each.
struct Unheard {
    answers: std::sync::Mutex<Vec<Result<(), banda_kernel::Refusal>>>,
    asked: Arc<std::sync::Mutex<String>>,
}

#[async_trait::async_trait]
impl banda_agents::moving::Carrier for Unheard {
    async fn carry(
        &self,
        _: &banda_agents::moving::Carried,
        watch: &dyn banda_agents::moving::Watch,
    ) -> Result<(), banda_agents::moving::Stayed> {
        watch.arriving(Some(uuid::Uuid::now_v7())).await?;
        let away = banda_kernel::Refusal::app_unavailable("It went away.");
        Err(away.into())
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
        self.asked.lock().unwrap().push('b');
        self.answers.lock().unwrap().remove(0)
    }

    async fn leave(&self, _: &banda_agents::moving::There) -> Result<(), banda_kernel::Refusal> {
        self.asked.lock().unwrap().push('l');
        Ok(())
    }
}

impl Unheard {
    /// Agents whose Tasks' moves go to one, and what it is asked.
    fn agents(
        answers: Vec<Result<(), banda_kernel::Refusal>>,
    ) -> (Agents, Arc<std::sync::Mutex<String>>) {
        let (carries, asked) = (banda_agents::moving::Carries::new(), Arc::default());
        carries.by(Arc::new(Unheard {
            answers: std::sync::Mutex::new(answers),
            asked: Arc::clone(&asked),
        }));
        (Agents::new(harnesses()).carried_by(carries), asked)
    }
}

impl World {
    /// The Person asks for `thread`'s move to the Project `project` of
    /// another machine, devbox.
    async fn ask_move_to_devbox(&self, thread: &Value, project: ProjectId) {
        let ask = json!({
            "thread": thread, "project": project, "name": "Home",
            "there": {
                "machine": "devbox", "host_key": "AAAA", "device": uuid::Uuid::now_v7(),
                "project": project,
            },
        });
        self.call(self.person(), "agents.move_to", ask)
            .await
            .unwrap();
    }
}

/// Waits until `asked` is `all`.
async fn asked_all(asked: &std::sync::Mutex<String>, all: &str) {
    let in_time = tokio::time::timeout(Duration::from_secs(20), async {
        while *asked.lock().unwrap() != all {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    });
    assert!(in_time.await.is_ok(), "{asked:?}");
}

/// A Task that stayed and may have landed all the same says so, and its
/// copy is asked back until that machine answers, before its guest leaves;
/// one that machine keeps is said (#3938).
#[tokio::test]
async fn a_copy_that_may_stand_on_the_other_machine_is_asked_back_until_it_answers() {
    let away = Err(banda_kernel::Refusal::app_unavailable("It is away."));
    let kept = Err(banda_kernel::Refusal::conflict("It went on here."));
    let stays = "notice: Banda could not take this Task's copy out of devbox: if it is there, \
                 delete the one you do not need.";
    for (answers, asks, more) in [
        (vec![away, Ok(())], "bbl", None),
        (vec![kept], "bl", Some(stays)),
    ] {
        let root = tempfile::tempdir().unwrap();
        let (agents, asked) = Unheard::agents(answers);
        let work = World::new_with(root.path(), agents).await;
        let (thread, view) = work.finish(None, "hello").await;
        work.ask_move_to_devbox(&thread, ProjectId::new()).await;
        asked_all(&asked, asks).await;
        let says = texts(&work.thread(&thread).await)[view.items.len()..].to_vec();
        assert!(says[0].contains("did not move to"), "{says:?}");
        let copy = "It went away. devbox may have a copy of it: Banda takes it out as soon as \
                    devbox answers.";
        assert!(says[0].ends_with(copy), "{says:?}");
        assert_eq!(says.get(1).map(String::as_str), more);
    }
}

/// A carrier whose first Task is cut off as it lands, as by a restart of
/// this engine, and whose next goes nowhere; what is asked of the other
/// machine, by the move it is of, and what it answers as a copy is given
/// back, in order.
#[derive(Clone, Default)]
struct CutAsItLands {
    asked: Arc<std::sync::Mutex<Vec<String>>>,
    answers: Arc<std::sync::Mutex<Vec<Result<(), banda_kernel::Refusal>>>>,
}

#[async_trait::async_trait]
impl banda_agents::moving::Carrier for CutAsItLands {
    async fn carry(
        &self,
        _: &banda_agents::moving::Carried,
        watch: &dyn banda_agents::moving::Watch,
    ) -> Result<(), banda_agents::moving::Stayed> {
        let packed = uuid::Uuid::now_v7();
        if self.asked.lock().unwrap().is_empty() {
            watch.arriving(Some(packed)).await?;
            self.asked.lock().unwrap().push(format!("lands {packed}"));
            return std::future::pending().await;
        }
        self.asked.lock().unwrap().push("carried".to_owned());
        let away = banda_kernel::Refusal::app_unavailable("It went away.");
        Err(away.into())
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
        packed: uuid::Uuid,
    ) -> Result<(), banda_kernel::Refusal> {
        self.asked.lock().unwrap().push(format!("back {packed}"));
        let mut answers = self.answers.lock().unwrap();
        match answers.is_empty() {
            true => Ok(()),
            false => answers.remove(0),
        }
    }

    async fn leave(&self, _: &banda_agents::moving::There) -> Result<(), banda_kernel::Refusal> {
        self.asked.lock().unwrap().push("leaves".to_owned());
        Ok(())
    }
}

impl CutAsItLands {
    /// Waits until `count` things were asked, the last of them `last` if
    /// it names one.
    async fn until(&self, count: usize, last: Option<&str>) {
        let done = || {
            let asked = self.asked.lock().unwrap();
            asked.len() >= count && last.is_none_or(|last| asked.last().unwrap() == last)
        };
        let in_time = tokio::time::timeout(Duration::from_secs(20), async {
            while !done() {
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        });
        assert!(in_time.await.is_ok(), "{:?}", self.asked);
    }
}

/// A Task that was landing as this engine ended is asked back by that very
/// move once the engine opens again, until that machine answers, and only
/// then carried anew. One that machine keeps is said, and not carried; and
/// one deleted here meanwhile is asked back all the same (#3938).
#[test]
fn a_landing_a_restart_cut_short_is_asked_back() {
    let away = Err(banda_kernel::Refusal::app_unavailable("It is away."));
    let kept = Err(banda_kernel::Refusal::conflict("It went on here."));
    let stays = "Banda could not take this Task's copy out of devbox: if it is there, delete the \
                 one you do not need.";
    let cases = [
        (
            vec![away.clone(), Ok(())],
            "back back carried leaves",
            Some("It went away."),
        ),
        (vec![kept], "back leaves", Some(stays)),
        (vec![away], "back back leaves", None),
    ];
    for (answers, asks, ends) in cases {
        let root = tempfile::tempdir().unwrap();
        let carrier = CutAsItLands::default();
        *carrier.answers.lock().unwrap() = answers;
        across_a_restart(
            root.path(),
            || {
                let carries = banda_agents::moving::Carries::new();
                carries.by(Arc::new(carrier.clone()));
                Agents::new(harnesses()).carried_by(carries)
            },
            async |work| {
                let (thread, _) = work.finish(None, "hello").await;
                work.ask_move_to_devbox(&thread, ProjectId::new()).await;
                carrier.until(1, None).await;
                thread
            },
            async |work, thread| {
                // Its Project opens as it is read.
                work.thread(&thread).await;
                if ends.is_none() {
                    carrier.until(2, None).await;
                    work.archive(work.person(), &thread, true).await.unwrap();
                    work.delete(work.person(), &thread).await.unwrap();
                }
                carrier
                    .until(asks.split(' ').count() + 1, Some("leaves"))
                    .await;
                let mut asked = carrier.asked.lock().unwrap().join(" ");
                if ends.is_none() {
                    // Deleted as late as it was carried anew, it is given
                    // back by the job all the same.
                    asked = asked.replace(" carried", "");
                }
                let id = asked.split(' ').nth(1).unwrap();
                assert_eq!(
                    asked,
                    format!("lands {id} {}", asks.replace("back", &format!("back {id}")))
                );
                if let Some(ends) = ends {
                    let says = texts(&work.thread(&thread).await).pop().unwrap();
                    assert!(
                        says.contains("did not move to") && says.ends_with(ends),
                        "{says}"
                    );
                }
            },
        );
    }
}

/// The copy of a Task deleted here meanwhile is asked back all the same;
/// one whose Task went to that very Project since is the Task, and is not
/// (#3938).
#[tokio::test]
async fn a_copy_is_asked_back_unless_its_task_went_there_since() {
    for (went, asks) in [(false, "bbl"), (true, "bl")] {
        let root = tempfile::tempdir().unwrap();
        let away = Err(banda_kernel::Refusal::app_unavailable("It is away."));
        let (agents, asked) = Unheard::agents(vec![away, Ok(())]);
        let work = World::new_with(root.path(), agents).await;
        let (home, _) = work.beside("Home").await;
        let (thread, _) = work.finish(None, "hello").await;
        work.ask_move_to_devbox(&thread, home.project).await;
        asked_all(&asked, "b").await;
        let gone = match went {
            true => work.move_to(work.person(), &thread, home.project).await,
            false => {
                work.archive(work.person(), &thread, true).await.unwrap();
                work.delete(work.person(), &thread).await
            }
        };
        gone.unwrap();
        asked_all(&asked, asks).await;
    }
}

/// A cancel and the job decide by one thing (#3706): until the step that
/// nothing undoes, the cancel stops the move; from then on it is refused,
/// and the Task moves. Its last word is said again under one command, and
/// holds up no turn of the Task, come back meanwhile.
#[tokio::test]
async fn a_move_is_cancelled_until_it_goes_through_and_never_after() {
    let root = tempfile::tempdir().unwrap();
    let carrier = Stepping::new();
    let work = World::new_with(root.path(), carrier.agents()).await;
    carrier.moves_in(&work);
    let (home, _) = work.beside("Home").await;
    let (thread, _) = work.finish(None, "hello").await;
    let cancel = async || {
        let ask = json!({ "thread": thread });
        work.call(work.person(), "agents.cancel_move", ask).await
    };

    work.ask_move(&thread, home.project).await.unwrap();
    assert_eq!(carrier.next().await, "asked");
    cancel().await.unwrap();
    carrier.steps.add_permits(1);
    // The next ask's job waits behind that one, which went no further.
    work.ask_move(&thread, home.project).await.unwrap();
    assert_eq!(carrier.next().await, "asked");
    assert!(work.lists(&thread).await, "cancelled, it stays");

    carrier.steps.add_permits(1);
    assert_eq!(carrier.next().await, "arriving");
    let late = cancel().await.unwrap_err();
    assert_eq!(late.code, Code::Conflict, "{late:?}");
    carrier.steps.add_permits(1);
    assert_eq!(carrier.next().await, "rest");
    assert!(home.lists(&thread).await && !work.lists(&thread).await);
    work.until_moving(&[]).await;

    home.move_to(home.person(), &thread, work.project)
        .await
        .unwrap();
    work.finish(Some(&thread), "back again").await;
    let none = cancel().await.unwrap_err();
    assert_eq!(none.code, Code::NotFound, "that move is over: {none:?}");
    carrier.steps.add_permits(1);
    assert_eq!(carrier.next().await, "rest", "once more");
    // Asked to move again, it goes by the new ask, and the word of the one
    // before is said still.
    work.ask_move(&thread, home.project).await.unwrap();
    work.until_moving(&[&thread]).await;
    assert_eq!(carrier.next().await, "asked");
    carrier.steps.add_permits(1);
    assert_eq!(carrier.next().await, "rest", "and again");
    assert_eq!(carrier.tries(), 3);
    let said = texts(&work.thread(&thread).await).join("\n");
    assert!(!said.contains("did not move"), "{said}");
}

/// A Task that goes to another Project than its job takes it to, as that
/// one arrives, takes its ask along: nothing more is said of it (#3706).
#[tokio::test]
async fn a_task_that_goes_elsewhere_as_its_move_arrives_has_no_last_word() {
    let root = tempfile::tempdir().unwrap();
    let carrier = Stepping::new();
    let work = World::new_with(root.path(), carrier.agents()).await;
    carrier.moves_in(&work);
    let (home, _) = work.beside("Home").await;
    let (other, _) = work.beside("Other").await;
    let (thread, _) = work.finish(None, "hello").await;
    carrier.steps.add_permits(1);
    work.ask_move(&thread, home.project).await.unwrap();
    assert_eq!(carrier.next().await, "asked");
    assert_eq!(carrier.next().await, "arriving");
    work.move_to(work.person(), &thread, other.project)
        .await
        .unwrap();
    carrier.steps.add_permits(8);
    work.until_moving(&[]).await;
    assert!(other.lists(&thread).await && !home.lists(&thread).await);
    assert_eq!(carrier.tries(), 0, "no last word");
}

/// An engine that stops once a Task left, with its last word not said,
/// says it as it starts again, under the same command (#3706). One that
/// stops as it arrives goes on with it, and no cancel comes between.
#[test]
fn a_move_cut_short_goes_on_from_where_it_was_after_a_restart() {
    for (cut, tries) in [("arriving", 1), ("rest", 2)] {
        let root = tempfile::tempdir().unwrap();
        let carrier = Stepping::new();
        across_a_restart(
            root.path(),
            || carrier.agents(),
            async |work| {
                carrier.moves_in(work);
                let (home, _) = work.beside("Home").await;
                let (thread, _) = work.finish(None, "hello").await;
                work.ask_move(&thread, home.project).await.unwrap();
                while carrier.next().await != cut {
                    carrier.steps.add_permits(1);
                }
                (home.project, thread)
            },
            async |work, (home, thread)| {
                carrier.moves_in(work);
                if cut == "arriving" {
                    let ask = json!({ "thread": thread });
                    let late = work.call(work.person(), "agents.cancel_move", ask).await;
                    assert_eq!(late.unwrap_err().code, Code::Conflict);
                    for step in ["asked", "arriving"] {
                        assert_eq!(carrier.next().await, step);
                        carrier.steps.add_permits(1);
                    }
                }
                assert_eq!(carrier.next().await, "rest");
                assert_eq!(carrier.tries(), tries);
                assert!(!work.lists(&thread).await);
                work.until_moving(&[]).await;
                assert!(work.of(home).lists(&thread).await);
            },
        );
    }
}

/// The Person's words for a move that are refused for good, as cut short
/// while they were said, hold up no turn that waits: that the Task goes on
/// is said without them, under a command of its own, and once (#3718).
#[tokio::test]
async fn a_moved_task_goes_on_without_words_that_are_refused() {
    let root = tempfile::tempdir().unwrap();
    let carrier = Stepping::that(true);
    let work = World::new_with(root.path(), carrier.agents()).await;
    carrier.moves_in(&work);
    let (home, _) = work.beside("Home").await;
    let (thread, _) = work.finish(None, "hello").await;
    carrier.steps.add_permits(8);
    let ask = json!({ "thread": thread, "project": home.project, "message": "go on" });
    let asked = work.call(work.person(), "agents.move_to", ask).await;
    asked.unwrap();
    for step in ["asked", "arriving", "rest"] {
        assert_eq!(carrier.next().await, step);
    }
    work.until_moving(&[]).await;
    let said = carrier.said.lock().unwrap().clone();
    assert!(said.len() == 2 && said[0].0 != said[1].0, "{said:?}");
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

/// A Task moved within the machine with no job, as a drag in the list
/// does, whose turns wait: that they go on is said after a restart too
/// (#3718). One with none has nothing to say.
#[test]
fn the_turns_that_wait_in_a_moved_task_are_let_go_after_a_restart() {
    let root = tempfile::tempdir().unwrap();
    let carrier = Stepping::new();
    across_a_restart(
        root.path(),
        || carrier.agents(),
        async |work| {
            let (home, _) = work.beside("Home").await;
            let (idle, _) = work.finish(None, "hello").await;
            let (thread, _) = work.finish(None, "hello").await;
            waiting_turn(root.path(), work, &thread);
            for one in [&idle, &thread] {
                let moved = work.move_to(work.person(), one, home.project).await;
                moved.unwrap();
            }
            assert_eq!(carrier.next().await, "rest");
            assert!(home.thread(&thread).await.held, "until that is heard");
            assert!(!home.thread(&idle).await.held);
            (home.project, thread)
        },
        async |work, (home, thread)| {
            assert_eq!(carrier.next().await, "rest", "said again");
            assert_eq!(carrier.tries(), 2, "of the one whose turn waits");
            assert_eq!(carrier.told(), [home, home]);
            // Moved on before it was heard, its turns wait still, and the
            // next Project is told so too, beside the tries of the first.
            let home = work.of(home);
            let moved = home.move_to(home.person(), &thread, work.project).await;
            moved.unwrap();
            carrier.steps.add_permits(8);
            while !carrier.told().contains(&work.project) {
                assert_eq!(carrier.next().await, "rest");
            }
        },
    );
}

/// The Person's words for a move and the turns that waited go on in one
/// write where the Task came (#3718): an engine that cannot write the
/// words lets nothing go, and all of it goes when it is said again.
#[tokio::test]
async fn a_task_that_came_with_turns_and_words_goes_on_with_both_or_neither() {
    let (mac, box_) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let m1pro = World::new(mac.path()).await;
    let devbox = World::new(box_.path()).await;
    let (thread, _) = m1pro.finish(None, "hello").await;
    let waits = waiting_turn(mac.path(), &m1pro, &thread);
    let packed = move_across(&m1pro, &devbox, &thread).await.unwrap();
    let moved_on = async || {
        let words = json!({ "move": packed["move"], "text": "go on" });
        devbox.call(devbox.person(), "agents.moved_on", words).await
    };
    let (store, _) = store_in(box_.path(), devbox.project);
    store
        .execute_batch(
            "CREATE TRIGGER cut BEFORE INSERT ON agents_items
             BEGIN SELECT RAISE(ABORT, 'cut'); END",
        )
        .unwrap();
    moved_on().await.unwrap_err();
    let view = devbox.thread(&thread).await;
    assert!(view.held, "nothing went on");
    assert_eq!(state(&view, &waits), Some(TurnState::Queued));

    store.execute_batch("DROP TRIGGER cut").unwrap();
    let sent = moved_on().await.unwrap();
    let view = devbox.ended(&sent).await;
    assert_eq!(state(&view, &waits), Some(TurnState::Done), "before it");
    assert!(!view.held);
}

/// The word that a Task left where it was lets go of what its move held,
/// and of nothing its Person held since (#3718).
#[tokio::test]
async fn the_word_that_a_task_goes_on_leaves_its_persons_own_hold() {
    let (mac, box_) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let m1pro = World::new(mac.path()).await;
    let devbox = World::new(box_.path()).await;
    let person = devbox.person();
    let come = async || {
        let (thread, _) = m1pro.finish(None, "hello").await;
        let waits = waiting_turn(mac.path(), &m1pro, &thread);
        let packed = move_across(&m1pro, &devbox, &thread).await.unwrap();
        (
            thread.clone(),
            json!({ "task": thread, "turn": waits }),
            packed["move"].clone(),
        )
    };

    let (_, waits, moved) = come().await;
    let on = json!({ "move": moved });
    devbox.call(person, "agents.moved_on", on).await.unwrap();
    assert!(!devbox.ended(&waits).await.held, "with no words");

    // The Person lets it go before that word comes, and stops it again.
    let (thread, _, moved) = come().await;
    let on = json!({ "thread": thread });
    devbox.call(person, "agents.resume", on).await.unwrap();
    let slow = devbox.send(Some(&thread), "wait").await;
    let behind = devbox.send(Some(&thread), "and then this").await;
    devbox
        .until(&thread, |v| {
            state(v, &slow["turn"]) == Some(TurnState::Running)
        })
        .await;
    let stop = json!({ "turn": slow["turn"] });
    devbox.call(person, "agents.stop", stop).await.unwrap();
    assert!(devbox.ended(&slow).await.held, "a stop holds the queue");
    let late = json!({ "move": moved });
    devbox.call(person, "agents.moved_on", late).await.unwrap();
    let view = devbox.thread(&thread).await;
    assert!(view.held, "its Person's own");
    assert_eq!(state(&view, &behind["turn"]), Some(TurnState::Queued));
}

/// A Task deleted, or moved by another road, while its move looks for the
/// other machine takes its ask along: the job ends, and nothing says that
/// it moves (#3700).
#[tokio::test]
async fn a_task_that_goes_while_its_move_is_carried_ends_it() {
    let root = tempfile::tempdir().unwrap();
    let (said, heard) = given();
    let work = World::new_with(root.path(), carried_by(&said, true)).await;
    let (home, _) = work.beside("Home").await;
    let (first, _) = work.finish(None, "hello").await;
    let (second, _) = work.finish(None, "good day").await;
    for thread in [&first, &second] {
        work.ask_move(thread, home.project).await.unwrap();
        assert_eq!(next_carried(&heard).await, *thread);
    }
    work.move_to(work.person(), &first, home.project)
        .await
        .unwrap();
    work.until_moving(&[&second]).await;
    work.archive(work.person(), &second, true).await.unwrap();
    work.delete(work.person(), &second).await.unwrap();
    work.until_moving(&[]).await;
}

/// What an engine before kept of a Project's moves in a file is carried
/// by this one, once, and the file is gone. One in it whose job had ended,
/// as the outbox gave it up, is let go of (#3700).
#[test]
fn a_move_an_engine_before_kept_in_a_file_is_carried_once() {
    let root = tempfile::tempdir().unwrap();
    let (said, heard) = given();
    across_a_restart_with(
        root.path(),
        || carried_by(&said, false),
        async |work| {
            let (home, _) = work.beside("Home").await;
            let (over, _) = work.finish(None, "hello").await;
            // Its turn runs: one still queued starts anew after the restart,
            // and waits there with no end.
            let thread = work.waiting(None).await["task"].clone();
            work.ask_move(&thread, home.project).await.unwrap();
            (home.project, thread, over)
        },
        |_, project, (_, _, over)| {
            let (sql, data) = store_in(root.path(), project);
            let asked: String = sql
                .query_row("SELECT asked FROM agents_moves", [], |row| row.get(0))
                .unwrap();
            sql.execute("DELETE FROM agents_moves", []).unwrap();
            let asked: Value = serde_json::from_str(&asked).unwrap();
            let mut ended = asked.clone();
            (ended["id"], ended["thread"]) = (json!(uuid::Uuid::new_v4()), over.clone());
            std::fs::create_dir_all(data.join("moves")).unwrap();
            let kept = json!([asked, ended]).to_string();
            std::fs::write(data.join("moves/asked.json"), kept).unwrap();
        },
        async |work, (home, thread, over)| {
            work.thread(&thread).await;
            assert_eq!(next_carried(&heard).await, thread);
            let (_, data) = store_in(root.path(), work.project);
            assert!(!data.join("moves/asked.json").exists());
            work.until_moving(&[]).await;
            let more = heard.lock().await.try_recv();
            assert!(more.is_err(), "once, and never the other");
            // Neither ask is left: each may be asked for anew.
            for thread in [&over, &thread] {
                work.ask_move(thread, home).await.unwrap();
                assert_eq!(next_carried(&heard).await, *thread);
            }
        },
    );
}

#[tokio::test]
async fn a_thread_at_work_that_asks_or_into_no_project_does_not_move() {
    let root = tempfile::tempdir().unwrap();
    let work = World::new(root.path()).await;
    let (home, _) = work.beside("Home").await;
    let person = work.person();
    let stays = async |thread: &Value, why: &str| {
        let refused = work
            .move_to(person, thread, home.project)
            .await
            .unwrap_err();
        assert_eq!(refused.code, Code::Conflict, "{refused:?}");
        assert!(refused.message.contains(why), "{refused:?}");
        assert!(work.lists(thread).await && !home.lists(thread).await);
        assert!(home.facts("thread.arrived").await.is_empty());
        assert!(work.facts("thread.left").await.is_empty());
    };

    let slow = work.send(None, "slow please").await;
    work.until(&slow["task"], |v| {
        state(v, &slow["turn"]) == Some(TurnState::Running)
    })
    .await;
    stays(&slow["task"], "at work").await;
    work.ended(&slow).await;

    let asks = work.send(None, "please ask first").await;
    work.until(&asks["task"], |v| {
        let open = |i: &banda_agents::model::Item| {
            matches!(
                i.body,
                Body::Question {
                    state: QuestionState::Open,
                    ..
                }
            )
        };
        v.items.iter().any(open)
    })
    .await;
    stays(&asks["task"], "answer it").await;

    let made = work
        .call_in(None, person, "projects.create", json!({ "scratch": true }))
        .await
        .unwrap();
    let scratch: ProjectId = serde_json::from_value(made["id"].clone()).unwrap();
    let refused = work
        .move_to(person, &slow["task"], scratch)
        .await
        .unwrap_err();
    assert_eq!(refused.code, Code::Invalid, "{refused:?}");
    assert!(work.lists(&slow["task"]).await);
}

// A message that waits goes with its Task. Behind a queue its Person
// had stopped, it waits there as it did here, until they let it go.
#[tokio::test]
async fn a_thread_moves_with_the_message_that_waits_in_its_held_queue() {
    let root = tempfile::tempdir().unwrap();
    let work = World::new(root.path()).await;
    let (home, _) = work.beside("Home").await;
    let person = work.person();
    let first = work.send(None, "wait").await;
    let thread = first["task"].clone();
    work.until(&thread, |v| {
        state(v, &first["turn"]) == Some(TurnState::Running)
    })
    .await;
    let waits = work.send(Some(&thread), "and then this").await;
    work.call(person, "agents.stop", json!({ "turn": first["turn"] }))
        .await
        .unwrap();
    let view = work.ended(&first).await;
    assert!(view.held, "a stop holds the queue");
    assert_eq!(state(&view, &waits["turn"]), Some(TurnState::Queued));

    work.move_to(person, &thread, home.project).await.unwrap();
    assert!(!work.lists(&thread).await);
    let view = home.thread(&thread).await;
    assert!(view.held, "held there as it was here");
    assert_eq!(state(&view, &waits["turn"]), Some(TurnState::Queued));
    home.call(person, "agents.resume", json!({ "thread": thread }))
        .await
        .unwrap();
    let view = home.ended(&waits).await;
    assert_eq!(state(&view, &waits["turn"]), Some(TurnState::Done));
}

#[tokio::test]
async fn two_moves_of_one_thread_at_once_leave_it_whole_where_it_moved() {
    let root = tempfile::tempdir().unwrap();
    let work = World::new(root.path()).await;
    let (home, _) = work.beside("Home").await;
    let person = work.person();
    let (thread, before) = work.finish(None, "hello").await;

    // As from two windows: one moves it, and the other finds it moving,
    // or gone from here.
    let (one, two) = tokio::join!(
        work.move_to(person, &thread, home.project),
        work.move_to(person, &thread, home.project),
    );
    assert!(one.is_ok() != two.is_ok(), "{one:?} {two:?}");
    let refused = one.err().or(two.err()).unwrap();
    assert!(
        matches!(refused.code, Code::Conflict | Code::NotFound),
        "{refused:?}"
    );
    assert!(home.lists(&thread).await && !work.lists(&thread).await);
    assert_eq!(home.facts("thread.arrived").await.len(), 1);
    assert!(home.facts("thread.left").await.is_empty());
    assert_eq!(home.thread(&thread).await.turns, before.turns);
}

#[tokio::test]
async fn a_thread_that_changes_as_it_moves_stays_whole_and_its_copy_is_taken_back() {
    let root = tempfile::tempdir().unwrap();
    let work = World::new(root.path()).await;
    let (home, _) = work.beside("Home").await;
    let person = work.person();
    let data = |world: &World| {
        let projects = root.path().join(".data/projects");
        projects.join(world.project.to_string())
    };
    let store = |world: &World| {
        let sql = rusqlite::Connection::open(data(world).join("project.sqlite3")).unwrap();
        sql.busy_timeout(Duration::from_secs(5)).unwrap();
        sql
    };
    // A file kept for its message, which the move copies into the other
    // Project's data just before it writes the Thread there.
    let params = json!({ "name": "notes.md", "data": BASE64.encode("# notes") });
    let kept = work.call(person, "agents.keep", params).await.unwrap();
    let path = PathBuf::from(kept["path"].as_str().unwrap());
    let said = format!("remember apples in @{}", path.display());
    let (thread, before) = work.finish(None, &said).await;
    let (other, _) = work.finish(None, "hello").await;
    let copied = data(&home).join(path.strip_prefix(data(&work)).unwrap());
    let (here, there) = (store(&work), store(&home));
    let found = async |world: &World| {
        let words = json!({ "words": "apples" });
        let found = world.call(person, "agents.search", words).await.unwrap();
        let found = found.as_array().unwrap().iter();
        found.map(|one| one["thread"].clone()).collect::<Vec<_>>()
    };
    let asked = TurnId::new();

    // Its Person renames it; then another Thread takes up what its Agent
    // asked, which is no row of its own, so it is at rest no more.
    for (round, change) in ["renamed", "awaited"].into_iter().enumerate() {
        // The other Project's store is held, so the move waits there to
        // write the Thread, once its files are copied.
        there.execute_batch("BEGIN IMMEDIATE").unwrap();
        let (moved, ()) = tokio::join!(work.move_to(person, &thread, home.project), async {
            while !copied.is_file() {
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
            // Meanwhile it moves: no other move of it, nor a delete.
            let again = work.move_to(person, &thread, home.project).await;
            let deleted = work.delete(person, &thread).await;
            for refused in [again.unwrap_err(), deleted.unwrap_err()] {
                assert_eq!(refused.code, Code::Conflict, "{refused:?}");
                assert!(refused.message.contains("moving to another"), "{refused:?}");
            }
            if change == "renamed" {
                work.rename(&thread, Some("Apples")).await.unwrap();
            } else {
                let opened = here.execute(
                    "INSERT INTO agents_turns
                         (id, thread, agent, author, message, state, created_at, opener, from_thread)
                     SELECT ?1, thread, agent, author, message, 'queued', created_at, 'asked', ?2
                     FROM agents_turns WHERE thread = ?3 LIMIT 1",
                    rusqlite::params![asked, thread.as_str().unwrap(), other.as_str().unwrap()],
                );
                assert_eq!(opened.unwrap(), 1);
            }
            there.execute_batch("ROLLBACK").unwrap();
        });

        let refused = moved.unwrap_err();
        assert_eq!(refused.code, Code::Conflict, "{refused:?}");
        let why = if change == "renamed" {
            "changed as it moved"
        } else {
            "works on what this one asked"
        };
        assert!(refused.message.contains(why), "{refused:?}");
        // It stays here whole, and its copy there is taken back: written,
        // then gone again to here.
        assert!(work.lists(&thread).await && !home.lists(&thread).await);
        assert_eq!(work.thread(&thread).await.items, before.items);
        let (came, went) = (
            home.facts("thread.arrived").await,
            home.facts("thread.left").await,
        );
        assert_eq!((came.len(), went.len()), (round + 1, round + 1));
        assert!(came[round].seq < went[round].seq);
        assert_eq!(went[round].payload["to"], json!(work.project));
        assert_eq!(found(&work).await, std::slice::from_ref(&thread));
        assert!(found(&home).await.is_empty());
        std::fs::remove_file(&copied).unwrap();
    }

    // Once that work is done, it moves.
    let done = here.execute(
        "UPDATE agents_turns SET state = 'done' WHERE id = ?1",
        rusqlite::params![asked],
    );
    assert_eq!(done.unwrap(), 1);
    work.move_to(person, &thread, home.project).await.unwrap();
    assert!(home.lists(&thread).await && !work.lists(&thread).await);
    assert_eq!(found(&home).await, std::slice::from_ref(&thread));
}

/// A Thread whose Agent goes on by itself while it moves stays, and that
/// turn of the Agent's own goes on here as it would have: the Thread's
/// session here closes only once it left, so a move that does not happen
/// cuts nothing off.
#[tokio::test]
async fn a_thread_whose_agent_goes_on_by_itself_as_it_moves_stays_and_that_turn_goes_on() {
    let root = tempfile::tempdir().unwrap();
    let work = World::new(root.path()).await;
    let (home, _) = work.beside("Home").await;
    let person = work.person();
    let data = |world: &World| {
        let projects = root.path().join(".data/projects");
        projects.join(world.project.to_string())
    };
    // A file kept for its message, which the move copies into the other
    // Project's data just before it writes the Thread there.
    let params = json!({ "name": "notes.md", "data": BASE64.encode("# notes") });
    let kept = work.call(person, "agents.keep", params).await.unwrap();
    let path = PathBuf::from(kept["path"].as_str().unwrap());
    let said = format!("background on cue, with @{}", path.display());
    let (thread, _) = work.finish(None, &said).await;
    let copied = data(&home).join(path.strip_prefix(data(&work)).unwrap());
    let cue = work.folder().await.join("cue");
    let there = rusqlite::Connection::open(data(&home).join("project.sqlite3")).unwrap();
    there.busy_timeout(Duration::from_secs(5)).unwrap();

    // The other Project's store is held, so the move waits there to write
    // the Thread, once its files are copied; meanwhile its Agent goes on
    // by itself here.
    there.execute_batch("BEGIN IMMEDIATE").unwrap();
    let (moved, ()) = tokio::join!(work.move_to(person, &thread, home.project), async {
        while !copied.is_file() {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        std::fs::write(&cue, "").unwrap();
        work.until(&thread, |v| v.turns.len() == 2).await;
        there.execute_batch("ROLLBACK").unwrap();
    });

    let refused = moved.unwrap_err();
    assert_eq!(refused.code, Code::Conflict, "{refused:?}");
    assert!(
        refused.message.contains("changed as it moved"),
        "{refused:?}"
    );
    assert!(work.lists(&thread).await && !home.lists(&thread).await);
    assert_eq!(home.rows_of(root.path(), &thread), 0, "its copy taken back");
    // Its Agent's own turn was not cut off: it ends as it would have.
    let view = work
        .until(&thread, |v| v.turns[1].state != TurnState::Running)
        .await;
    assert_eq!(view.turns[1].state, TurnState::Done);
    assert_eq!(
        texts(&view)[2..],
        [
            "notice: Fake went on by itself.",
            "message: The task finished.",
        ]
    );

    // Once at rest, it moves.
    work.move_to(person, &thread, home.project).await.unwrap();
    assert!(home.lists(&thread).await && !work.lists(&thread).await);
    assert_eq!(home.thread(&thread).await.turns, view.turns);
}

#[tokio::test]
async fn a_fork_moves_once_it_has_run_with_a_session_of_its_own() {
    let root = tempfile::tempdir().unwrap();
    let work = World::new(root.path()).await;
    let (home, _) = work.beside("Home").await;
    let person = work.person();
    let (thread, first) = work.finish(None, "remember apples").await;
    work.finish(Some(&thread), "remember pears").await;
    let forked = work
        .call(person, "agents.fork", json!({ "turn": first.turns[0].id }))
        .await
        .unwrap();
    let fork = forked["thread"].clone();

    // Its session is still its source's, which says what came after.
    let refused = work.move_to(person, &fork, home.project).await.unwrap_err();
    assert_eq!(refused.code, Code::Conflict, "{refused:?}");
    assert!(refused.message.contains("send it a message"), "{refused:?}");
    assert!(work.lists(&fork).await && !home.lists(&fork).await);

    work.finish(Some(&fork), "remember plums").await;
    work.move_to(person, &fork, home.project).await.unwrap();
    assert!(home.lists(&fork).await && !work.lists(&fork).await);
}

// Its CLI is a `sh` script that runs by its exec bit.
#[cfg(unix)]
#[tokio::test]
async fn a_fork_gone_to_another_harness_before_its_session_opened_moves_without_its_sources() {
    let (root, bin) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let cli = fake_cli(bin.path());
    let work = World::new_on(root.path(), two_claude_accounts(&cli), "claude-a").await;
    let (home, _) = work.beside("Home").await;
    let person = work.person();
    let (thread, first) = work.finish(None, "remember apples").await;
    let (_, (source, _)) = ask_session(&work, Some(&thread)).await;
    let forked = work
        .call(person, "agents.fork", json!({ "turn": first.turns[0].id }))
        .await
        .unwrap();
    let fork = forked["thread"].clone();
    let data = |world: &World| {
        let projects = root.path().join(".data/projects");
        projects.join(world.project.to_string())
    };
    // Its first turn ran on Claude Code and ended before its session
    // opened, as when its process fails to start: the turn names the
    // account, and the fork's session is still its source's.
    let sql = rusqlite::Connection::open(data(&work).join("project.sqlite3")).unwrap();
    sql.busy_timeout(Duration::from_secs(5)).unwrap();
    let ran = sql.execute(
        "UPDATE agents_turns SET harness = 'claude-a' WHERE thread = ?1",
        rusqlite::params![fork.as_str().unwrap()],
    );
    assert_eq!(ran.unwrap(), 1);
    // Then it goes to another Harness, and keeps that session for the
    // way back.
    let switch = async |world: &World, harness: &str| {
        let params = json!({ "thread": fork, "harness": harness });
        world.call(person, "agents.switch", params).await
    };
    switch(&work, "other").await.unwrap();
    let (_, view) = work.finish(Some(&fork), "remember plums").await;
    assert_eq!(view.turns.last().unwrap().state, TurnState::Done);
    // Its source's transcript, as Claude Code keeps it in the Project's
    // data, which says what came after the fork too.
    let transcript = |world: &World| {
        let sessions = banda_harnesses::claude_sessions(&data(world));
        sessions.join(format!("{source}.jsonl"))
    };
    std::fs::create_dir_all(transcript(&work).parent().unwrap()).unwrap();
    std::fs::write(transcript(&work), "{\"said\":\"pears\"}\n").unwrap();

    work.move_to(person, &fork, home.project).await.unwrap();
    assert!(home.lists(&fork).await && !work.lists(&fork).await);
    assert!(
        !transcript(&home).exists(),
        "what its source said stays where its source is"
    );
    // Back on Claude Code there, it is handed its history, in a session of
    // its own.
    switch(&home, "claude-a").await.unwrap();
    let (session, read) = ask_read(&home, &fork).await;
    assert_ne!(session, source);
    assert!(read.contains("<history>"), "{read}");
}

#[tokio::test]
async fn a_moved_thread_takes_the_files_kept_for_its_messages_and_names_them_there() {
    let root = tempfile::tempdir().unwrap();
    let work = World::new(root.path()).await;
    let (home, _) = work.beside("Home").await;
    let person = work.person();
    let params = json!({ "name": "notes.md", "data": BASE64.encode("# notes") });
    let kept = work.call(person, "agents.keep", params).await.unwrap();
    let path = PathBuf::from(kept["path"].as_str().unwrap());
    let said = format!("read @{}", path.display());
    let (thread, _) = work.finish(None, &said).await;

    work.move_to(person, &thread, home.project).await.unwrap();

    // Named part by part, as the kernel names it: a `/` would stay in the
    // path on Windows, which the message names with `\`.
    let data = |world: &World| {
        let projects = root.path().join(".data").join("projects");
        projects.join(world.project.to_string())
    };
    let moved = data(&home).join(path.strip_prefix(data(&work)).unwrap());
    assert_eq!(std::fs::read_to_string(&moved).unwrap(), "# notes");
    let said = format!("message: read @{}", moved.display());
    assert_eq!(texts(&home.thread(&thread).await)[0], said);
    assert!(path.is_file(), "the old Project keeps its own");
}

#[tokio::test]
async fn a_moved_thread_names_its_parent_and_its_children_name_it_wherever_they_are() {
    let root = tempfile::tempdir().unwrap();
    let work = World::new(root.path()).await;
    let (home, _) = work.beside("Home").await;
    let person = work.person();
    let (parent, view) = work.finish(None, "remember apples").await;
    let sent = work.write(agent_of(&view), None, "look around").await;
    let child = sent.unwrap()["task"].clone();
    work.until(&parent, settled(2)).await;
    let names = |listed: banda_agents::model::ListedThread| listed.parent.map(|p| json!(p));

    // The parent moves: its child here names it still, a Thread of
    // another Project now (ADR 0098, decision 24).
    work.move_to(person, &parent, home.project).await.unwrap();
    assert_eq!(names(work.listed(&child).await), Some(parent.clone()));
    assert_eq!(names(home.listed(&parent).await), None);
    // Then the child: it names its parent there too.
    work.move_to(person, &child, home.project).await.unwrap();
    assert_eq!(names(home.listed(&child).await), Some(parent.clone()));
}

#[tokio::test]
async fn a_moved_thread_takes_its_lanes_and_changed_lines_and_is_found_only_there() {
    use banda_agents::model::SubagentId;
    let root = tempfile::tempdir().unwrap();
    let work = World::new(root.path()).await;
    let (home, _) = work.beside("Home").await;
    let person = work.person();
    // The notes go from one, two, three to one, 2, three, four.
    let (thread, view) = work.finish(None, "edit the notes").await;
    let turn = view.turns[0].id;
    // A lane of its turn, with an entry of its own, as its Harness's
    // sub-agent writes them (ADR 0103).
    let data = root.path().join(".data/projects");
    let sql = data.join(work.project.to_string()).join("project.sqlite3");
    let sql = rusqlite::Connection::open(sql).unwrap();
    sql.busy_timeout(Duration::from_secs(5)).unwrap();
    let (lane, anchor, read) = (SubagentId::new(), ItemId::new(), ItemId::new());
    let item = |id: ItemId, body: &Body, sub: Option<SubagentId>| {
        sql.execute(
            "INSERT INTO agents_items (id, thread, turn, author, at, body, sub)
             SELECT ?1, thread, turn, author, at, ?2, ?3 FROM agents_items
             WHERE turn = ?4 AND sub IS NULL ORDER BY rowid DESC LIMIT 1",
            rusqlite::params![id, serde_json::to_string(body).unwrap(), sub, turn],
        )
        .unwrap();
    };
    item(anchor, &Body::Subagent { subagent: lane }, None);
    let looked = Body::Tool {
        about: None,
        title: "Read notes.md".into(),
        tool: ToolKind::Read,
        status: ToolStatus::Done,
        content: Vec::new(),
        output: None,
        more: false,
    };
    item(read, &looked, Some(lane));
    sql.execute(
        "INSERT INTO agents_subagents (id, thread, turn, item, title, state, started_at)
         VALUES (?1, ?2, ?3, ?4, 'Read the notes', 'running', 1)",
        rusqlite::params![lane, thread.as_str().unwrap(), turn, anchor],
    )
    .unwrap();

    // While the lane works, the Thread stays.
    let refused = work
        .move_to(person, &thread, home.project)
        .await
        .unwrap_err();
    assert_eq!(refused.code, Code::Conflict, "{refused:?}");
    assert!(refused.message.contains("sub-agents end"), "{refused:?}");
    assert!(work.lists(&thread).await && !home.lists(&thread).await);
    sql.execute(
        "UPDATE agents_subagents SET state = 'done', ended_at = 2 WHERE id = ?1",
        rusqlite::params![lane],
    )
    .unwrap();

    let before = work.thread(&thread).await;
    let lines = |listed: banda_agents::model::ListedThread| {
        let lines = listed.changed_lines?;
        Some((lines.added, lines.removed))
    };
    assert_eq!(lines(work.listed(&thread).await), Some((2, 1)));
    let found = async |world: &World| {
        let words = json!({ "words": "notes" });
        let found = world.call(person, "agents.search", words).await.unwrap();
        let found = found.as_array().unwrap().iter();
        found.map(|one| one["thread"].clone()).collect::<Vec<_>>()
    };
    assert_eq!(found(&work).await, std::slice::from_ref(&thread));

    work.move_to(person, &thread, home.project).await.unwrap();

    let view = home.thread(&thread).await;
    assert_eq!(view.subagents, before.subagents, "its lanes");
    assert_eq!(view.subagents[0].id, lane);
    let ids = |view: &ThreadView| view.edits.iter().map(|one| one.id).collect::<Vec<_>>();
    assert_eq!(ids(&view), ids(&before), "their entries");
    assert_eq!(lines(home.listed(&thread).await), Some((2, 1)));
    // Its messages are found where it is, and no more where it was.
    assert_eq!(found(&home).await, std::slice::from_ref(&thread));
    assert!(found(&work).await.is_empty());
}

#[tokio::test]
async fn a_thread_is_never_deleted_as_it_moves_nor_moved_as_it_is_deleted() {
    let root = tempfile::tempdir().unwrap();
    let work = World::new(root.path()).await;
    let (home, _) = work.beside("Home").await;
    let person = work.person();
    for delete_first in [false, true] {
        let (thread, _) = work.finish(None, "hello").await;
        work.archive(person, &thread, true).await.unwrap();
        let (moved, deleted) = if delete_first {
            let (deleted, moved) = tokio::join!(
                work.delete(person, &thread),
                work.move_to(person, &thread, home.project),
            );
            (moved, deleted)
        } else {
            tokio::join!(
                work.move_to(person, &thread, home.project),
                work.delete(person, &thread),
            )
        };
        // One of them goes, and the other finds it held, or gone.
        assert!(moved.is_ok() != deleted.is_ok(), "{moved:?} {deleted:?}");
        let refused = moved.as_ref().err().or(deleted.as_ref().err()).unwrap();
        assert!(
            matches!(refused.code, Code::Conflict | Code::NotFound),
            "{refused:?}"
        );
        // A deleted Thread has no copy left in the other Project.
        assert!(!work.lists(&thread).await);
        assert_eq!(home.lists(&thread).await, moved.is_ok());
    }
}

// A Thread moves with the lanes its Harness's sub-agents write (ADR 0103,
// step 1), and only once they ended.

impl World {
    /// How many rows of `thread` this Project's store holds: its own, its
    /// turns, its items and its lanes.
    fn rows_of(&self, root: &Path, thread: &Value) -> i64 {
        let data = root.join(".data/projects").join(self.project.to_string());
        let sql = rusqlite::Connection::open(data.join("project.sqlite3")).unwrap();
        sql.busy_timeout(Duration::from_secs(5)).unwrap();
        sql.query_row(
            "SELECT (SELECT COUNT(*) FROM agents_threads WHERE id = ?1)
                  + (SELECT COUNT(*) FROM agents_turns WHERE thread = ?1)
                  + (SELECT COUNT(*) FROM agents_items WHERE thread = ?1)
                  + (SELECT COUNT(*) FROM agents_subagents WHERE thread = ?1)",
            [thread.as_str().unwrap()],
            |row| row.get(0),
        )
        .unwrap()
    }
}

/// A Thread whose sub-agent ended moves with its lane: the lane, its own
/// entries and its edit read the same in the other Project, and no more
/// where it was.
#[tokio::test]
async fn a_thread_whose_sub_agent_ended_moves_with_its_lane_its_entries_and_its_edit() {
    let root = tempfile::tempdir().unwrap();
    let work = World::new(root.path()).await;
    let (home, _) = work.beside("Home").await;
    let person = work.person();
    let (sent, before) = work.lanes_end(None, "sub-agents edit", 1).await;
    let thread = &sent["task"];
    let lane = &before.subagents[0];
    assert_eq!(lane.state, SubagentState::Done);
    let own = work.subagent(lane).await;
    assert!(!own.items.is_empty(), "its own entries");
    assert_eq!(before.edits.len(), 1, "its edit");
    // The files its turn changed, its sub-agent's edit among them, each
    // named apart from the folder it is in.
    let changes = async |world: &World| {
        let params = json!({ "thread": thread, "turn": sent["turn"] });
        let mut changed = world.call(person, "agents.changes", params).await.unwrap();
        let files = changed["files"].as_array_mut().unwrap();
        for file in files.iter_mut() {
            let path = file["path"].take();
            assert!(Path::new(path.as_str().unwrap()).ends_with("src/util.ts"));
        }
        (changed["turns"].take(), changed["files"].take())
    };
    let changed = changes(&work).await;
    let lines = |listed: banda_agents::model::ListedThread| {
        let lines = listed.changed_lines?;
        Some((lines.added, lines.removed))
    };
    // Kept as its turn ended, with what its sub-agent edited by then.
    let counted = lines(work.listed(thread).await);

    work.move_to(person, thread, home.project).await.unwrap();

    let view = home.thread(thread).await;
    assert_eq!(view.turns, before.turns);
    assert_eq!(view.items[..before.items.len()], before.items[..]);
    assert_eq!(view.subagents, before.subagents, "its lane");
    assert_eq!(view.edits, before.edits, "its edit");
    let moved = home.subagent(lane).await;
    assert_eq!(
        (moved.thread, moved.subagent, moved.items, moved.subagents),
        (own.thread, own.subagent, own.items, own.subagents),
        "its entries"
    );
    assert_eq!(changes(&home).await, changed);
    assert_eq!(lines(home.listed(thread).await), counted);
    let gone = work
        .call(person, "agents.subagent", json!({ "subagent": lane.id }))
        .await
        .unwrap_err();
    assert_eq!(gone.code, Code::NotFound, "{gone:?}");
    assert_eq!(work.rows_of(root.path(), thread), 0);
}

/// A Thread whose sub-agent works on after its turn ended stays where it
/// is, as one whose turn works, and nothing of it goes to the other
/// Project: its sub-agent goes on undisturbed, and once it ends, the
/// Thread moves with it (ADR 0103, decision 11).
#[tokio::test]
async fn a_thread_whose_sub_agent_works_after_its_turn_stays_and_nothing_of_it_is_copied() {
    let root = tempfile::tempdir().unwrap();
    let harnesses = harnesses_with(&[("FAKE_AGENT_OUTLIVES_BY", "3000")]);
    let work = World::new_with(root.path(), Agents::new(harnesses)).await;
    let (home, _) = work.beside("Home").await;
    let person = work.person();
    let (sent, view) = work.outlived(None, "sub-agents outlive").await;
    let thread = &sent["task"];
    assert_eq!(state(&view, &sent["turn"]), Some(TurnState::Done));

    let refused = work
        .move_to(person, thread, home.project)
        .await
        .unwrap_err();
    assert_eq!(refused.code, Code::Conflict, "{refused:?}");
    assert_eq!(
        refused.message,
        "A sub-agent of this Task is at work: move it once its sub-agents end."
    );
    assert!(work.lists(thread).await && !home.lists(thread).await);
    assert!(home.facts("thread.arrived").await.is_empty());
    assert!(work.facts("thread.left").await.is_empty());
    assert_eq!(home.rows_of(root.path(), thread), 0, "nothing of it there");
    // Its sub-agent was not cut off: it ends as it would have.
    let view = work.until(thread, |v| lanes_ended(v, 1)).await;
    let lane = &view.subagents[0];
    assert_eq!(
        (lane.state, lane.why.as_deref()),
        (SubagentState::Done, None)
    );

    work.move_to(person, thread, home.project).await.unwrap();
    assert_eq!(home.thread(thread).await.subagents, view.subagents);
}

/// A Thread whose sub-agent asks after its turn ended stays where it is
/// until its Person answers, so the Question is answered where it was
/// asked; then it moves (ADR 0103, decision 8).
#[tokio::test]
async fn a_thread_whose_sub_agent_asks_after_its_turn_stays_until_it_is_answered() {
    let root = tempfile::tempdir().unwrap();
    let work = World::new(root.path()).await;
    let (home, _) = work.beside("Home").await;
    let person = work.person();
    let sent = work.send(None, "sub-agents asks outlive").await;
    let thread = &sent["task"];
    let view = work.until(thread, |v| asked(v).is_some()).await;
    assert_eq!(state(&view, &sent["turn"]), Some(TurnState::Done));
    assert_eq!(view.subagents[0].state, SubagentState::Asks);

    let refused = work
        .move_to(person, thread, home.project)
        .await
        .unwrap_err();
    assert_eq!(refused.code, Code::Conflict, "{refused:?}");
    assert_eq!(
        refused.message,
        "This Task asks its Person: answer it before moving it."
    );
    assert!(work.lists(thread).await && !home.lists(thread).await);
    assert_eq!(home.rows_of(root.path(), thread), 0, "nothing of it there");

    let (question, _) = asked(&view).unwrap();
    work.answer(question, "allow-once").await;
    let view = work.until(thread, |v| lanes_ended(v, 1)).await;
    assert_eq!(view.subagents[0].state, SubagentState::Done);
    work.move_to(person, thread, home.project).await.unwrap();
    let moved = home.thread(thread).await;
    assert!(asked(&moved).is_none(), "answered where it was asked");
    assert_eq!(moved.subagents, view.subagents);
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

#[tokio::test]
async fn a_window_carries_a_thread_to_another_project_whole_and_its_session_goes_on_there() {
    let root = tempfile::tempdir().unwrap();
    let work = World::new(root.path()).await;
    let (home, home_folder) = work.beside("Home").await;
    let work_folder = work.folder().await;
    let person = work.person();
    let shot = work
        .attach(person, "image/png", PNG, Some("shot.png"))
        .await
        .unwrap();
    let sent = work.send_images("what is this", &[&shot]).await;
    let thread = sent["task"].clone();
    work.ended(&sent).await;
    let (_, (session, _)) = ask_session(&work, Some(&thread)).await;
    let listed = work.listed(&thread).await;
    let before = work.thread(&thread).await;

    let packed = carry(&work, &home, &thread).await;
    // Packed and carried, it is still where it was, and not yet there.
    assert!(work.lists(&thread).await && !home.lists(&thread).await);
    let unpack = json!({ "move": packed["move"], "sha256": packed["sha256"] });
    let came = home
        .call(person, "agents.unpack_task", unpack)
        .await
        .unwrap();
    assert_eq!(came["thread"], thread);
    // A window that shows it marks it seen meanwhile: it leaves all the
    // same, and is there as it was packed.
    work.call(person, "agents.read", json!({ "thread": thread }))
        .await
        .unwrap();
    assert!(work.listed(&thread).await.seen.is_some());
    let leave = json!({ "move": packed["move"], "project": home.project });
    work.call(person, "agents.leave_task", leave).await.unwrap();

    // It left, and is there whole, and says it came.
    assert!(!work.lists(&thread).await);
    let left = work.facts("thread.left").await;
    assert_eq!(
        left.iter().map(|e| &e.payload).collect::<Vec<_>>(),
        [&json!({ "thread": thread, "to": home.project })]
    );
    let there = home.listed(&thread).await;
    assert_eq!(there.thread, listed.thread, "the same Task, at its place");
    let view = home.thread(&thread).await;
    assert_eq!(view.turns, before.turns);
    assert_eq!(view.items[..before.items.len()], before.items[..]);
    assert_eq!(
        texts(&view)[before.items.len()..],
        [format!(
            "notice: Moved here from “Work”. Its Agent works in {} from now on; what it \
             changed in {} stays there.",
            home_folder.display(),
            work_folder.display()
        )]
    );
    let read = home
        .call(person, "agents.image", json!({ "image": shot["id"] }))
        .await
        .unwrap();
    assert_eq!(BASE64.decode(read["data"].as_str().unwrap()).unwrap(), PNG);
    let (_, (again, _)) = ask_session(&home, Some(&thread)).await;
    assert_eq!(again, session, "the same session");

    // The move left nothing of its artefact in either Project's data.
    fn files(folder: &Path, within: bool, found: &mut Vec<String>) {
        for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
            let (path, name) = (entry.path(), entry.file_name());
            if path.is_symlink() {
                continue;
            }
            if path.is_dir() {
                files(&path, within || name == "moves", found);
            } else if within {
                found.push(name.to_string_lossy().into_owned());
            }
        }
    }
    let mut found = Vec::new();
    files(root.path(), false, &mut found);
    assert!(found.is_empty(), "{found:?}");
}

#[tokio::test]
async fn a_thread_that_went_on_as_it_was_carried_stays_and_its_copy_is_given_back() {
    let root = tempfile::tempdir().unwrap();
    let work = World::new(root.path()).await;
    let (home, _) = work.beside("Home").await;
    let person = work.person();
    let (thread, _) = work.finish(None, "hello").await;

    let packed = carry(&work, &home, &thread).await;
    let unpack = json!({ "move": packed["move"], "sha256": packed["sha256"] });
    home.call(person, "agents.unpack_task", unpack)
        .await
        .unwrap();
    // It went on where it was before it left.
    work.finish(Some(&thread), "one more").await;
    let leave = json!({ "move": packed["move"], "project": home.project });
    let refused = work
        .call(person, "agents.leave_task", leave)
        .await
        .unwrap_err();
    assert_eq!(refused.code, Code::Conflict, "{refused:?}");
    assert!(work.lists(&thread).await && home.lists(&thread).await);

    // Looked at there, nothing went on with it.
    home.call(person, "agents.read", json!({ "thread": thread }))
        .await
        .unwrap();
    let back = json!({ "move": packed["move"] });
    home.call(person, "agents.give_back", back.clone())
        .await
        .unwrap();
    assert!(work.lists(&thread).await && !home.lists(&thread).await);
    // Given back again, there is nothing to do.
    home.call(person, "agents.give_back", back).await.unwrap();
}

// A Task whose first landing was not heard of moves again and leaves: the
// word that gives the first copy back, come late, takes nothing out (#3938).
#[tokio::test]
async fn a_copy_given_back_late_is_not_the_task_that_moved_there_since() {
    let root = tempfile::tempdir().unwrap();
    let work = World::new(root.path()).await;
    let (home, _) = work.beside("Home").await;
    let person = work.person();
    let (thread, _) = work.finish(None, "hello").await;

    let mut packed = Vec::new();
    for _ in 0..2 {
        let one = carry(&work, &home, &thread).await;
        let unpack = json!({ "move": one["move"], "sha256": one["sha256"] });
        home.call(person, "agents.unpack_task", unpack)
            .await
            .unwrap();
        packed.push(one["move"].clone());
    }
    let leave = json!({ "move": packed[1], "project": home.project });
    work.call(person, "agents.leave_task", leave).await.unwrap();
    home.call(person, "agents.give_back", json!({ "move": packed[0] }))
        .await
        .unwrap();
    assert!(!work.lists(&thread).await && home.lists(&thread).await);
}

// Given back before it landed, as where the road broke off while it did, a
// Task lands no more (#3938).
#[tokio::test]
async fn a_copy_given_back_before_it_lands_does_not_land() {
    let root = tempfile::tempdir().unwrap();
    let work = World::new(root.path()).await;
    let (home, _) = work.beside("Home").await;
    let person = work.person();
    let (thread, _) = work.finish(None, "hello").await;
    let packed = carry(&work, &home, &thread).await;
    home.call(
        person,
        "agents.give_back",
        json!({ "move": packed["move"] }),
    )
    .await
    .unwrap();
    let unpack = json!({ "move": packed["move"], "sha256": packed["sha256"] });
    let refused = home.call(person, "agents.unpack_task", unpack).await;
    assert_eq!(refused.unwrap_err().code, Code::Conflict);
    assert!(work.lists(&thread).await && !home.lists(&thread).await);
}

#[tokio::test]
async fn only_a_person_carries_a_thread_and_only_whole_and_in_order() {
    let root = tempfile::tempdir().unwrap();
    let work = World::new(root.path()).await;
    let (home, _) = work.beside("Home").await;
    let person = work.person();
    let (thread, view) = work.finish(None, "hello").await;

    let agent = agent_of(&view);
    let refused = work
        .call(agent, "agents.pack_task", json!({ "thread": thread }))
        .await
        .unwrap_err();
    assert_eq!(refused.code, Code::Forbidden, "{refused:?}");

    let packed = carry(&work, &home, &thread).await;
    // A piece that is not the next one is refused; one kept already is not.
    let skips = json!({ "move": packed["move"], "at": 1u64 << 40, "data": "aGk=" });
    let refused = home
        .call(person, "agents.take_piece", skips)
        .await
        .unwrap_err();
    assert_eq!(refused.code, Code::Conflict, "{refused:?}");
    let again = json!({ "move": packed["move"], "at": 0, "data": "" });
    home.call(person, "agents.take_piece", again).await.unwrap();
    // Another hash is not the Thread that was packed.
    let other = json!({ "move": packed["move"], "sha256": "00" });
    let refused = home
        .call(person, "agents.unpack_task", other)
        .await
        .unwrap_err();
    assert_eq!(refused.code, Code::Conflict, "{refused:?}");
    assert!(!home.lists(&thread).await);
    // No move is no path.
    let nowhere = json!({ "move": "../x", "at": 0 });
    let refused = work
        .call(person, "agents.packed", nowhere)
        .await
        .unwrap_err();
    assert_eq!(refused.code, Code::Invalid, "{refused:?}");
}

#[tokio::test]
async fn a_window_carries_the_bundle_of_a_folders_work_beside_its_thread() {
    let root = tempfile::tempdir().unwrap();
    let work = World::new(root.path()).await;
    let (home, _) = work.beside("Home").await;
    let person = work.person();
    let (thread, _) = work.finish(None, "hello").await;
    let packed = carry(&work, &home, &thread).await;
    let id = packed["move"].as_str().unwrap();

    // The Git App wrote the folder's work beside the Thread's artefact.
    fn named(folder: &Path, name: &str) -> Option<PathBuf> {
        for entry in std::fs::read_dir(folder).ok()?.flatten() {
            let path = entry.path();
            if path.is_symlink() {
                continue;
            }
            if path.is_dir() {
                if let Some(found) = named(&path, name) {
                    return Some(found);
                }
            } else if entry.file_name() == name {
                return Some(path);
            }
        }
        None
    }
    let artefact = named(root.path(), &format!("{id}.tar")).unwrap();
    let bundle = artefact.with_extension("bundle");
    std::fs::write(&bundle, b"a bundle").unwrap();

    let ask = json!({ "move": id, "part": "folder", "at": 0 });
    let piece = work.call(person, "agents.packed", ask).await.unwrap();
    assert_eq!(piece["more"], json!(false));
    let take = json!({ "move": id, "part": "folder", "at": 0, "data": piece["data"] });
    home.call(person, "agents.take_piece", take).await.unwrap();
    let carried = named(root.path(), &format!("{id}.bundle.part")).unwrap();
    assert_eq!(std::fs::read(&carried).unwrap(), b"a bundle");
    assert_ne!(carried.parent(), bundle.parent(), "in the other Project");

    // It goes with the artefact as the Thread leaves.
    let unpack = json!({ "move": id, "sha256": packed["sha256"] });
    home.call(person, "agents.unpack_task", unpack)
        .await
        .unwrap();
    let leave = json!({ "move": id, "project": home.project });
    work.call(person, "agents.leave_task", leave).await.unwrap();
    assert!(!bundle.exists() && !artefact.exists());
    assert!(carried.is_file(), "the Git App's to unpack and take away");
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
    [named, on]: [&str; 2],
) -> Result<Value, banda_kernel::Refusal> {
    let packed = carry(from, to, thread).await;
    let unpack = json!({
        "move": packed["move"], "sha256": packed["sha256"], "from": named, "on": on,
    });
    to.call(to.person(), "agents.unpack_task", unpack).await?;
    let leave = json!({ "move": packed["move"], "project": to.project, "machine": on });
    from.call(from.person(), "agents.leave_task", leave)
        .await
        .unwrap();
    Ok(packed)
}

// Its CLI is a `sh` script that runs by its exec bit.
#[cfg(unix)]
#[tokio::test]
async fn a_thread_from_another_machine_runs_on_that_machines_account_and_is_handed_its_history() {
    let (mac, box_, bin) = (
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
    );
    let cli = fake_cli(bin.path());
    // Two machines: two engines, each its own Person, and the other
    // machine's Claude Code account has another ID.
    let m1pro = World::new_on(mac.path(), two_claude_accounts(&cli), "claude-a").await;
    let devbox = World::new_on(
        box_.path(),
        claude_accounts(&cli, &["claude-b"]),
        "claude-b",
    )
    .await;
    assert_ne!(m1pro.person(), devbox.person());
    let (thread, (there, _)) = ask_session(&m1pro, None).await;

    let packed = move_across(&m1pro, &devbox, &thread).await.unwrap();
    let ran = json!({ "entry": "claude-a", "sessions": "claude", "name": "claude-a" });
    assert_eq!(packed["harness"], ran, "what the window asks devbox for");

    // It left for devbox, and came from m1pro.
    let left = m1pro.facts("thread.left").await;
    assert_eq!(
        left.iter().map(|e| &e.payload).collect::<Vec<_>>(),
        [&json!({ "thread": thread, "to": devbox.project, "machine": "devbox" })]
    );
    let arrived = devbox.facts("thread.arrived").await;
    assert_eq!(
        arrived.iter().map(|e| &e.payload).collect::<Vec<_>>(),
        [&json!({ "thread": thread, "from": m1pro.project, "machine": "m1pro" })]
    );
    // What its Person wrote there is this machine's Person's here, it
    // runs on this machine's account, and its line names both machines.
    let view = devbox.thread(&thread).await;
    assert_eq!(view.items[0].author, devbox.person());
    assert_eq!(devbox.listed(&thread).await.thread.harness, "claude-b");
    let said = texts(&view).into_iter().last().unwrap();
    assert!(
        said.starts_with("notice: Moved here from “Work” on m1pro. Its Agent works in "),
        "{said}"
    );
    assert!(said.contains(" on devbox from now on"), "{said}");
    assert!(
        said.ends_with("what it changed there stays on m1pro."),
        "{said}"
    );

    // Its session stayed on m1pro, so its next turn opens one here and
    // reads the Thread's history; the turn after reads nothing more.
    let (here, read) = ask_read(&devbox, &thread).await;
    assert_ne!(here, there, "a session of this machine's");
    assert!(read.contains("ran on claude-a until now"), "{read}");
    assert!(read.contains("[Person] which session\n"), "{read}");
    // After the history, the line of its move, and then the message.
    let (history, rest) = read.split_once("</history>\n\n").unwrap();
    assert!(!history.contains("Moved here"), "{read}");
    assert!(rest.contains("Moved here from “Work” on m1pro."), "{read}");
    assert!(read.ends_with("what did you read"), "{read}");
    let (again, read) = ask_read(&devbox, &thread).await;
    assert_eq!((again, read.as_str()), (here, "what did you read"));
    let view = devbox.thread(&thread).await;
    let moved: Vec<_> = texts(&view)
        .into_iter()
        .filter(|text| text.starts_with("moved: "))
        .collect();
    assert_eq!(moved.len(), 1, "{moved:?}");
}

#[cfg(unix)]
#[tokio::test]
async fn a_machine_with_no_such_harness_takes_no_thread_and_it_stays_where_it_was() {
    let (mac, box_, bin) = (
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
    );
    let cli = fake_cli(bin.path());
    let m1pro = World::new_on(mac.path(), two_claude_accounts(&cli), "claude-a").await;
    let devbox = World::new(box_.path()).await;
    let (thread, _) = m1pro.finish(None, "hello").await;

    let packed = carry(&m1pro, &devbox, &thread).await;
    let unpack = json!({ "move": packed["move"], "sha256": packed["sha256"], "on": "devbox" });
    let refused = devbox
        .call(devbox.person(), "agents.unpack_task", unpack)
        .await
        .unwrap_err();
    assert_eq!(refused.code, Code::Conflict, "{refused:?}");
    assert_eq!(
        refused.message,
        "devbox has no claude-a: add it there, or move the Task to another Agent first."
    );
    assert!(m1pro.lists(&thread).await && !devbox.lists(&thread).await);
}

#[cfg(unix)]
#[tokio::test]
async fn a_thread_whose_session_came_along_goes_on_with_it_on_the_other_machines_account() {
    let (mac, box_, bin) = (
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
    );
    let cli = fake_cli(bin.path());
    let m1pro = World::new_on(mac.path(), two_claude_accounts(&cli), "claude-a").await;
    let devbox = World::new_on(
        box_.path(),
        claude_accounts(&cli, &["claude-b"]),
        "claude-b",
    )
    .await;
    let (thread, (there, _)) = ask_session(&m1pro, None).await;
    // Its session is kept in the Project's data, as Claude Code's is.
    let opened = m1pro.kernel.project(m1pro.project).await.unwrap();
    let sessions = opened.data().join("sessions/claude");
    std::fs::create_dir_all(&sessions).unwrap();
    std::fs::write(sessions.join(format!("{there}.jsonl")), "{}\n").unwrap();

    move_across(&m1pro, &devbox, &thread).await.unwrap();

    // The same session, on this machine's account, with no history handed.
    assert_eq!(devbox.listed(&thread).await.thread.harness, "claude-b");
    let (here, read) = ask_read(&devbox, &thread).await;
    assert_eq!(here, there, "the same session");
    assert!(!read.contains("<history>"), "{read}");
    assert!(read.contains("Moved here from “Work” on m1pro."), "{read}");
    let view = devbox.thread(&thread).await;
    let moved: Vec<_> = texts(&view)
        .into_iter()
        .filter(|text| text.starts_with("moved: "))
        .collect();
    assert_eq!(moved, ["moved: claude-a → claude-b Same"]);
}

// Its CLI is a `sh` script that runs by its exec bit.
#[cfg(unix)]
#[tokio::test]
async fn a_codex_thread_takes_its_sessions_journal_to_the_other_machines_home_and_goes_on_with_it()
{
    let (mac, box_, bin) = (
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
    );
    let cli = fake_cli(bin.path());
    let m1pro = World::new_on(mac.path(), two_codex_accounts(mac.path(), &cli), "codex").await;
    let devbox = World::new_on(box_.path(), two_codex_accounts(box_.path(), &cli), "codex").await;
    let (thread, (there, _)) = ask_session(&m1pro, None).await;
    // Codex keeps its session in its own home, by the day and its ID,
    // and both machines are signed in to one account.
    let at = format!("codex/sessions/2026/11/09/rollout-2026-11-09T10-00-00-{there}.jsonl");
    let meta = r#"{"type":"session_meta","payload":{"creator_account_id":"acct-1"}}"#;
    let sealed =
        r#"{"type":"response_item","payload":{"type":"reasoning","encrypted_content":"x"}}"#;
    let journal = format!("{meta}\n{sealed}\n");
    std::fs::create_dir_all(mac.path().join(&at).parent().unwrap()).unwrap();
    std::fs::write(mac.path().join(&at), &journal).unwrap();
    for home in [mac.path(), box_.path()] {
        let auth = r#"{"tokens":{"account_id":"acct-1"}}"#;
        std::fs::create_dir_all(home.join("codex")).unwrap();
        std::fs::write(home.join("codex/auth.json"), auth).unwrap();
    }

    move_across(&m1pro, &devbox, &thread).await.unwrap();

    // The journal is in devbox's home at the same place, whole, and the
    // Thread goes on with the same session, with no history handed.
    let landed = std::fs::read_to_string(box_.path().join(&at)).unwrap();
    assert_eq!(landed, journal, "its reasoning too: one account sealed it");
    let (here, read) = ask_read(&devbox, &thread).await;
    assert_eq!(here, there, "the same session");
    assert!(!read.contains("<history>"), "{read}");
    assert!(read.contains("Moved here from “Work” on m1pro."), "{read}");
}

/// The Thread's only Crew.
fn the_crew(view: &ThreadView) -> &Crew {
    let [crew] = view.crews.as_slice() else {
        panic!("one Crew: {:?}", view.crews);
    };
    crew
}

/// Whether the Thread holds `n` Crews and none works.
fn crews_ended(view: &ThreadView, n: usize) -> bool {
    view.crews.len() == n && view.crews.iter().all(|crew| !crew.state.works())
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

/// A Crew works in the background once its turn ended: its Thread shows
/// where it started, holds its phases and agents, works while it does, and
/// keeps its Result; the turn Claude goes on with after it is named (ADR
/// 0103, step 4).
#[tokio::test]
async fn a_crew_works_after_its_turn_and_ends_with_its_result() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let sent = world.send(None, "crew long log").await;
    let thread = &sent["task"];
    let view = (world.until(thread, |v| {
        !ongoing(v, &sent["turn"]) && v.crews.iter().any(|crew| crew.state.works())
    }))
    .await;
    let crew = the_crew(&view);
    assert_eq!(state(&view, &sent["turn"]), Some(TurnState::Done));
    assert_eq!(json!(crew.turn), sent["turn"]);
    assert_eq!(crew.title, "audit-routes");
    assert_eq!(
        crew.description.as_deref(),
        Some("Find dead routes and fix them")
    );
    let phases: Vec<_> = (crew.phases.iter())
        .map(|phase| (phase.index, phase.title.as_str(), phase.detail.as_deref()))
        .collect();
    assert_eq!(
        phases,
        [
            (1, "Scan", Some("read the routes")),
            (2, "Fix", Some("one agent a route")),
            (3, "Verify", Some("check the build")),
        ]
    );
    assert!(texts(&view).contains(&format!("crew: {}", crew.id)));
    // The Thread works while its Crew does: listed, and not archived.
    let listed = world.listed(thread).await;
    assert!(listed.works(), "{listed:?}");
    assert_eq!(
        listed.crew.as_ref().map(|brief| brief.title.as_str()),
        Some("audit-routes")
    );
    let refused = world
        .archive(world.person(), thread, true)
        .await
        .unwrap_err();
    assert_eq!(refused.code, Code::Conflict, "{refused:?}");

    let view = world
        .until(thread, |v| {
            crews_ended(v, 1) && v.crews[0].went_on.is_some()
        })
        .await;
    let crew = the_crew(&view);
    assert_eq!(crew.state, CrewState::Done);
    assert_eq!(
        crew.result.as_deref(),
        Some("Fixed 3 dead routes; the build passes.")
    );
    assert_eq!(crew.log.as_deref(), Some("phase 3 done"));
    let agents: Vec<_> = (crew.agents.iter())
        .map(|agent| (agent.phase, agent.index, agent.state))
        .collect();
    assert_eq!(
        agents,
        [
            (1, 1, SubagentState::Done),
            (1, 2, SubagentState::Done),
            (2, 1, SubagentState::Done),
            (2, 2, SubagentState::Done),
            (2, 3, SubagentState::Done),
            (3, 1, SubagentState::Done),
        ]
    );
    assert!(crew.ended.is_some());
    let went_on = view.turns.iter().find(|turn| Some(turn.id) == crew.went_on);
    assert!(
        went_on.is_some(),
        "the turn it went on with: {:?}",
        view.turns
    );
    assert!(texts(&view).contains(&"message: The Crew fixed the routes.".to_owned()));
    let listed = world.listed(thread).await;
    assert!(listed.crew.is_none());
    // Read alone, as its Pane does.
    let read = world.crew(crew).await;
    assert_eq!((&read.crew, read.thread), (crew, view.thread.id));
    // Written once started, as its agents or log changed, and once ended.
    let facts = world.crew_facts().await;
    let kinds: Vec<_> = facts.iter().map(|(kind, _)| kind.as_str()).collect();
    assert_eq!(kinds.first(), Some(&"crew.started"));
    assert_eq!(
        kinds.iter().filter(|kind| **kind == "crew.ended").count(),
        1
    );
    let progressed = kinds
        .iter()
        .filter(|kind| **kind == "crew.progressed")
        .count();
    // Each phase: its agents start, then end; and the turn it went on
    // with. Its log line comes with its end, from its output file.
    assert_eq!(progressed, 3 * 2 + 1, "{facts:#?}");
    let ended = facts.iter().find(|(kind, _)| kind == "crew.ended").unwrap();
    assert_eq!(ended.1["log"], "phase 3 done");
}

/// A big Crew's agents wait their turn, Queued, and are all kept.
#[tokio::test]
async fn a_big_crews_agents_wait_queued_and_all_end() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let sent = world.send(None, "crew big").await;
    let view = world.until(&sent["task"], |v| crews_ended(v, 1)).await;
    let crew = the_crew(&view);
    assert_eq!(crew.agents.len(), 2 + 50 + 1);
    let queued = (world.crew_facts().await.into_iter())
        .filter(|(kind, _)| kind == "crew.progressed")
        .flat_map(|(_, fact)| fact["agents"].as_array().cloned().unwrap_or_default())
        .any(|agent| agent["state"] == "queued");
    assert!(queued, "some waited");
    assert!(
        crew.agents
            .iter()
            .all(|agent| agent.state == SubagentState::Done)
    );
}

/// What a Crew's agent asks between turns is the Crew's while it is the
/// one Crew at work: named by it, read with it, and its call its own
/// (ADR 0103, decision 28).
#[tokio::test]
async fn a_crews_agent_asks_between_turns_as_the_crew() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let sent = world.send(None, "crew asks").await;
    let thread = &sent["task"];
    let view = world.until(thread, |v| asked(v).is_some()).await;
    let crew = the_crew(&view).clone();
    let (question, sub) = asked(&view).unwrap();
    assert_eq!(sub, None);
    let item = view.items.iter().find(|item| item.id == question).unwrap();
    let Body::Question { crew: by, .. } = &item.body else {
        unreachable!("a Question");
    };
    assert_eq!(*by, Some(crew.id));
    assert_eq!(view.thread.updated_at, item.at, "it moves the Task");
    // No turn of the Agent's own opened for it.
    assert_eq!(view.turns.len(), 1, "{:?}", view.turns);
    let listed = world.listed(thread).await;
    let asking: Vec<_> = listed
        .asking
        .iter()
        .map(|asked| asked.asker.clone())
        .collect();
    assert_eq!(asking, [Some("Crew audit-routes".to_owned())]);
    // Its agent asks in the Crew Pane until it is answered (#1846).
    let asks = |crew: &Crew| {
        (crew.agents.iter())
            .filter(|agent| agent.state == SubagentState::Asks)
            .count()
    };
    assert_eq!(asks(&crew), 1, "{:?}", crew.agents);
    world.answer(question, "allow-once").await;
    let view = world.until(thread, |v| crews_ended(v, 1)).await;
    assert_eq!(the_crew(&view).state, CrewState::Done);
    assert_eq!(asks(the_crew(&view)), 0);
    let read = world.crew(&crew).await;
    let entries = entries(&read.items);
    assert_eq!(
        entries,
        [
            "tool: echo ok > d.txt (Done)",
            "question: echo ok > d.txt (Answered)",
        ]
    );
}

/// With two Crews at work, what one's agent asks is the Agent's own, in
/// a turn of its own: Banda cannot tell whose it is.
#[tokio::test]
async fn with_two_crews_at_work_a_question_is_the_agents_own() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let sent = world.send(None, "crew two asks").await;
    let thread = &sent["task"];
    let view = world.until(thread, |v| asked(v).is_some()).await;
    assert_eq!(view.crews.len(), 2);
    let (question, _) = asked(&view).unwrap();
    let item = view.items.iter().find(|item| item.id == question).unwrap();
    assert!(matches!(item.body, Body::Question { crew: None, .. }));
    assert_ne!(json!(item.turn), sent["turn"], "a turn of the Agent's own");
    // The other Crew ends and says what it cost while this one asks: the
    // Question stays open, however late its Person answers (#3221).
    let costed = |v: &ThreadView| v.usage.as_ref().is_some_and(|u| u.cost.is_some());
    world.until(thread, costed).await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    let view = world.thread(thread).await;
    let turn = json!(item.turn);
    assert!(ongoing(&view, &turn), "the turn that asks goes on");
    assert!(asked(&view).is_some(), "its Question is still open");
    world.answer(question, "allow-once").await;
    // Answered, it ends at its next cost.
    world
        .until(thread, |v| crews_ended(v, 2) && !ongoing(v, &turn))
        .await;
}

/// The Workflow call asks before the Crew starts, with what its script's
/// `meta` says; allowed, it starts (ADR 0103, decision 30).
#[tokio::test]
async fn the_workflow_call_asks_with_what_its_script_says() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let sent = world.send(None, "crew start").await;
    let thread = &sent["task"];
    let view = world.until(thread, |v| asked(v).is_some()).await;
    let (question, _) = asked(&view).unwrap();
    let item = view.items.iter().find(|item| item.id == question).unwrap();
    let Body::Question {
        start: Some(start),
        choices,
        ..
    } = &item.body
    else {
        panic!("a Question to start a Crew: {:?}", item.body);
    };
    assert_eq!(start.title, "audit-routes");
    let titles: Vec<_> = start
        .phases
        .iter()
        .map(|phase| phase.title.as_str())
        .collect();
    assert_eq!(titles, ["Scan", "Fix", "Verify"]);
    assert!(start.script.starts_with("export const meta"));
    assert_eq!(choices.len(), 3, "\"Don't ask again\" kept: {choices:?}");
    world.answer(question, "allow-once").await;
    let view = world.until(thread, |v| crews_ended(v, 1)).await;
    assert_eq!(the_crew(&view).state, CrewState::Done);
}

/// A Crew whose script throws ends Failed, in Claude's words.
#[tokio::test]
async fn a_crew_whose_script_throws_fails() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let sent = world.send(None, "crew fails").await;
    // Once the turn Claude went on with after it ended too.
    let view = (world.until(&sent["task"], |v| {
        let went_on = v.crews.first().and_then(|crew| crew.went_on);
        crews_ended(v, 1) && went_on.is_some_and(|turn| !ongoing(v, &json!(turn)))
    }))
    .await;
    let crew = the_crew(&view);
    assert_eq!(crew.state, CrewState::Failed);
    // The first line of what Claude says: not where the script threw.
    assert_eq!(
        crew.why.as_deref(),
        Some("Dynamic workflow \"Audit the routes\" failed: Error: the script threw after Scan")
    );
    assert_eq!(
        crew.result, None,
        "a script that threw leaves its file empty"
    );
    assert!(!world.listed(&sent["task"]).await.works());
}

/// A Harness whose process ends loses its Crew at work.
#[tokio::test]
async fn a_harness_that_dies_loses_its_crew() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let sent = world.send(None, "crew dies").await;
    let view = world.until(&sent["task"], |v| crews_ended(v, 1)).await;
    let crew = the_crew(&view);
    assert_eq!(
        (crew.state, crew.why.as_deref()),
        (CrewState::Lost, Some("Fake stopped while it worked."))
    );
    assert!(!world.listed(&sent["task"]).await.works());
}

/// Banda restarted: a Crew that was at work is Lost, its Questions closed
/// and its calls ended (ADR 0103, decision 3).
#[test]
fn a_restart_loses_the_crew_at_work_and_closes_its_question() {
    let root = tempfile::tempdir().unwrap();
    across_a_restart(
        root.path(),
        || Agents::new(harnesses()),
        async |world| {
            let sent = world.send(None, "crew asks").await;
            let view = world.until(&sent["task"], |v| asked(v).is_some()).await;
            (sent, asked(&view).unwrap().0)
        },
        async |world, (sent, question)| {
            let view = world.thread(&sent["task"]).await;
            let crew = the_crew(&view);
            assert_eq!(
                (crew.state, crew.why.as_deref()),
                (CrewState::Lost, Some("Stopped when Banda restarted."))
            );
            let item = view.items.iter().find(|item| item.id == question).unwrap();
            assert!(matches!(
                item.body,
                Body::Question {
                    state: QuestionState::Closed,
                    ..
                }
            ));
            let read = world.crew(crew).await;
            assert_eq!(entries(&read.items)[0], "tool: echo ok > d.txt (Failed)");
            assert!(world.listed(&sent["task"]).await.asking.is_empty());
            assert!(!world.listed(&sent["task"]).await.works());
        },
    );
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

/// After each change the engine says where the Task stands (ADR 0169,
/// decision 2): what it said last comes to what a list read now says, and
/// a change of two facts, as an archive that wakes, says it once.
#[tokio::test]
async fn where_a_task_stands_is_said_after_each_change() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let person = world.person();
    let (thread, _) = world.finish(None, "hello").await;
    let stands = |stand: &str| json!({ "stand": stand });
    let done = json!({ "stand": "turn", "calls": "done" });
    let mut walked = Vec::new();
    for step in ["done", "seen", "later", "archived"] {
        match step {
            "seen" => {
                let read = json!({ "thread": thread });
                world.call(person, "agents.read", read).await.unwrap();
            }
            "later" => {
                let later = world.later(person, &thread, Some(in_an_hour()));
                later.await.unwrap();
            }
            "archived" => {
                world.archive(person, &thread, true).await.unwrap();
            }
            _ => {}
        }
        walked.push(whatever_since(&stands_said(&world, &thread).await));
    }
    let walk = [done, stands("open"), stands("later"), stands("archived")];
    assert_eq!(walked, walk);
    // Another Task's word comes once all of this one's facts are heard.
    let (control, _) = world.finish(None, "and another").await;
    stands_said(&world, &control).await;
    // At work, its turn, open, Later, archived: once each, and the wake
    // the archive made is not said apart.
    let mut said = world.facts("thread.stands").await;
    said.retain(|fact| fact.subject.as_deref() == thread.as_str());
    assert_eq!(said.len(), 5, "{said:?}");
}

/// #3425, slice 1b: where a Task stands names whose marks it was worked
/// out with, the Person the Task acts for.
#[tokio::test]
async fn where_a_task_stands_names_whose_marks_it_was_read_with() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (thread, _) = world.finish(None, "hello").await;
    stands_said(&world, &thread).await;
    let said = world.facts("thread.stands").await;
    assert!(!said.is_empty());
    for fact in said {
        assert_eq!(fact.payload["person"], json!(world.owner), "{fact:?}");
    }
}

/// A mark of its Person's is answered with where the Task stands, even
/// where it stood (ADR 0169, decision 4): the window drew the row ahead
/// of that word, and only the word puts it right.
#[tokio::test]
async fn a_mark_of_the_persons_is_answered_where_the_task_stood() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let person = world.person();
    let (thread, _) = world.finish(None, "hello").await;
    let later = json!({ "stand": "later" });
    // Its turn's end said first, so the next word is the Later's.
    stands_said(&world, &thread).await;
    let put_off = || async {
        let said = world.facts("thread.stands").await.len();
        let off = world.later(person, &thread, Some(in_an_hour()));
        off.await.unwrap();
        for _ in 0..500 {
            if world.facts("thread.stands").await.len() > said {
                return;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        panic!("the engine said nothing after the Later");
    };
    put_off().await;
    assert_eq!(said_to_stand(&world, &thread).await, later);
    // Put off again, it stands where it stood, and is said again.
    put_off().await;
    assert_eq!(said_to_stand(&world, &thread).await, later);
}

/// `agents.toml` says whether a Plan that waits holds its Task in Your
/// turn, and the engine hears the file change (ADR 0169, decision 2): it
/// says where the Task stands again, with no fact about the Task.
#[tokio::test]
async fn a_change_of_agents_toml_moves_a_task_its_plan_holds() {
    let root = tempfile::tempdir().unwrap();
    let config = tempfile::tempdir().unwrap();
    let agents = Agents::new(harnesses()).config_in(config.path().to_owned());
    let world = World::new_with(root.path(), agents).await;
    let (thread, _) = world.finish(None, "hello").await;
    let read = json!({ "thread": thread });
    world
        .call(world.person(), "agents.read", read)
        .await
        .unwrap();
    let agent = Participant::Agent(world.threads().await.threads[0].agent);
    let steps = json!([{ "text": "Amend it", "state": "waits", "needs": "Read #1" }]);
    let plan = json!({ "steps": steps });
    world.call(agent, "agents.plan", plan).await.unwrap();
    let held = json!({ "stand": "turn", "calls": "held" });
    let stands = async || whatever_since(&stands_said(&world, &thread).await);
    assert_eq!(stands().await, held);

    let file = config.path().join("agents.toml");
    for (says, then) in [("false", json!({ "stand": "open" })), ("true", held)] {
        std::fs::write(&file, format!("waits-in-inbox = {says}\n")).unwrap();
        assert_eq!(stands().await, then, "{says}");
    }
}

/// Makes `task` of `world` an Arc of its Person's, as they do, hearing the
/// Projects of `hears`, or every Project with none.
async fn make_arc(world: &World, task: &Value, hears: Option<Vec<ProjectId>>) {
    let mut params = json!({ "task": task, "arc": true });
    if let Some(hears) = hears {
        params["hears"] = json!(hears);
    }
    let made = arc_asked(world, world.person(), world.project, params);
    made.await.unwrap();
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

/// Banda's lines in `view` as its Agent reads them, where it reads other
/// words than its Person (#4129, #4581).
fn agent_reads(view: &ThreadView) -> Vec<String> {
    let reads = |item: &Item| match &item.body {
        Body::Notice { text, agent } => Some(agent.as_deref().unwrap_or(text).to_owned()),
        _ => None,
    };
    view.items.iter().filter_map(reads).collect()
}

#[tokio::test]
async fn an_arc_is_woken_once_as_a_task_of_its_person_comes_to_their_turn() {
    let root = tempfile::tempdir().unwrap();
    let work = World::new(root.path()).await;
    let (home, _) = work.beside("Home").await;
    let (arc, _) = home.finish(None, "keep it all in view").await;
    make_arc(&home, &arc, None).await;

    // A Task of another Project comes to its Person's turn: a turn of the
    // Arc opens, in Banda's words alone, none of that Task's.
    let (task, _) = work.finish(None, "the word is heron").await;
    let view = home.until(&arc, |v| woken_for(v, &task) == 1).await;
    assert!(notices(&view).iter().all(|said| !said.contains("heron")));
    let told = home
        .until(&arc, |v| {
            v.turns.len() == 2 && !ongoing(v, &json!(v.turns[1].id))
        })
        .await;
    assert_eq!(told.turns.len(), 2);

    // The same standing said again wakes it no more; the Arc's own turn,
    // which came to its Person's, wakes no Arc either.
    work.unread(work.person(), &task).await.unwrap();
    let (control, _) = work.finish(None, "and one more").await;
    let view = home.until(&arc, |v| woken_for(v, &control) == 1).await;
    assert_eq!(woken_for(&view, &task), 1);
    assert_eq!(woken_for(&view, &arc), 0);
}

/// What an Arc's Agent read in `tasks` it was told (#4583): a Task it saw
/// at its Person's turn wakes it no more for that turn, as a wake would
/// have, and one it did not see still does.
#[tokio::test]
async fn an_arc_that_read_a_task_at_its_persons_turn_is_not_woken_for_it() {
    let root = tempfile::tempdir().unwrap();
    let work = World::new(root.path()).await;
    let (home, _) = work.beside("Home").await;
    let (main, _) = home.finish(None, "all of it").await;
    make_arc(&home, &main, None).await;
    home.until(&main, |v| v.thread.main).await;
    // An Arc that hears its own Project alone, for now.
    let (arc, _) = home.finish(None, "watch over work").await;
    make_arc(&home, &arc, Some(vec![home.project])).await;

    let (task, _) = work.finish(None, "the word is heron").await;
    home.until(&main, |v| woken_for(v, &task) == 1).await;
    let agent = Participant::Agent(home.listed(&arc).await.agent);
    let read = home.call(agent, "agents.tasks", json!({ "scope": "person" }));
    let list = read.await.unwrap();
    let read = list["elsewhere"].as_array().unwrap();
    assert!(
        read.iter()
            .any(|card| card["task"] == task && card["turn"].is_string())
    );
    let (control, _) = work.finish(None, "and one more").await;
    home.until(&main, |v| woken_for(v, &control) == 1).await;

    // It hears that Project now: the standing it read, said again, wakes
    // it no more; the one it did not read does.
    make_arc(&home, &arc, Some(vec![work.project])).await;
    let mut view = home.thread(&arc).await;
    for _ in 0..100 {
        work.unread(work.person(), &control).await.unwrap();
        view = home.thread(&arc).await;
        if woken_for(&view, &control) == 1 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert_eq!(woken_for(&view, &control), 1);
    // A Task after it wakes it once the one it read was carried.
    work.unread(work.person(), &task).await.unwrap();
    let (after, _) = work.finish(None, "and the last").await;
    let view = home.until(&arc, |v| woken_for(v, &after) == 1).await;
    assert_eq!(woken_for(&view, &task), 0);
}

/// A turn Banda opened on a pull request's news, which ends with the
/// wait and so comes to its Person's turn, wakes the Arc with the App's
/// label of that news, and none of the Task's words (#3300). The fake
/// agent replies slowly at the news's words, so the wait ends first.
#[tokio::test]
async fn an_arc_is_told_which_news_the_turn_that_woke_it_was_on() {
    let root = tempfile::tempdir().unwrap();
    let work = World::new(root.path()).await;
    let (home, _) = work.beside("Home").await;
    let (arc, _) = home.finish(None, "keep it all in view").await;
    make_arc(&home, &arc, None).await;
    let (task, _) = work.finish(None, "the word is heron").await;
    home.until(&arc, |v| woken_for(v, &task) == 1).await;

    let pull = "https://github.com/acme/app/pull/7";
    let say = |told: Value| work.call(work.person(), "pulls.say", told);
    say(json!({ "subject": pull, "thread": task, "waits": true, "label": "#7" }))
        .await
        .unwrap();
    say(json!({ "subject": pull, "notice": "Update on #7: merged, slow." }))
        .await
        .unwrap();
    work.until(&task, |v| v.turns.len() == 2).await;
    say(json!({ "subject": pull, "thread": task, "waits": false }))
        .await
        .unwrap();
    let view = home.until(&arc, |v| woken_for(v, &task) == 2).await;
    let said: Vec<_> = (agent_reads(&view).into_iter())
        .filter(|said| said.contains(task.as_str().unwrap()))
        .collect();
    assert!(!said[0].contains("news of"), "{}", said[0]);
    assert!(said[1].contains("on Banda's news of #7."), "{}", said[1]);
    assert!(
        said.iter()
            .all(|said| !said.contains("heron") && !said.contains("merged"))
    );
}

/// A `codex` whose account spent 90% of its week, as its app-server says.
#[cfg(unix)]
const NEAR_ITS_END: &str = r#"#!/usr/bin/env node
if (!process.argv.includes("app-server")) {
  console.log("codex-cli 9.9.9")
  process.exit()
}
const lines = require("readline").createInterface({ input: process.stdin })
const say = (id, result) => process.stdout.write(JSON.stringify({ id, result }) + "\n")
lines.on("line", (line) => {
  const { id, method } = JSON.parse(line)
  if (method === "initialize") say(id, { userAgent: "codex" })
  if (method === "account/rateLimits/read") {
    const week = { usedPercent: 90.4, windowDurationMins: 10080, resetsAt: 4102444800 }
    say(id, { rateLimitsByLimitId: { codex: { primary: week } } })
  }
  if (method === "account/read") {
    say(id, { account: { type: "chatgpt", email: "p@example.com", planType: "pro" } })
  }
})
"#;

/// An account passes `[limits] warn` (#3449): each Project with a Task on
/// it wakes the Arc, which is told once, in a turn of its own, by Banda's
/// line, which names neither the account nor anything of a Task.
#[cfg(unix)]
#[tokio::test]
async fn an_account_near_its_end_wakes_an_arc_once_though_several_projects_run_on_it() {
    let (root, bin) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let codex = bin.path().join("codex");
    install_program(&codex, NEAR_ITS_END);
    let mut account = harnesses().find("fake").unwrap();
    account.name = "Work account".into();
    account.cli = Some(Cli {
        program: codex.display().to_string(),
        variable: "CODEX_PATH".to_owned(),
        minimum: None,
    });
    let agents = Agents::new(Harnesses::new(vec![account]));
    let work = World::new_with(root.path(), agents).await;
    let (third, _) = work.beside("Third").await;
    let (home, _) = work.beside("Home").await;
    let (a, _) = work.finish(None, "the word is heron").await;
    let (b, _) = third.finish(None, "hi there").await;
    home.finish(None, "beside the arc").await;
    let (arc, _) = home.finish(None, "keep it all in view").await;
    make_arc(&home, &arc, None).await;

    let read = json!({ "read": true });
    (work.on_machine(work.person(), "limits", read).await).unwrap();
    let warned = |v: &ThreadView| -> Vec<String> {
        (agent_reads(v).into_iter())
            .filter(|said| said.contains("has spent 90% of its weekly limit, which"))
            .collect()
    };
    let view = home.until(&arc, |v| !warned(v).is_empty()).await;
    let said = warned(&view).remove(0);
    assert!(said.contains("which starts anew"), "{said}");
    assert!(said.ends_with("to ask itself."), "whole: {said}");
    let itself = arc.as_str().unwrap();
    assert!(!said.contains(itself), "a Task, not the Arc: {said}");
    assert!(
        !said.contains("heron") && !said.contains("Work account"),
        "{said}"
    );
    home.until(&arc, |v| v.turns.len() > 1).await;

    // Every Project's word came by now: one line all the same.
    let (c, _) = work.finish(None, "and one more").await;
    let (d, _) = third.finish(None, "and one more").await;
    let view = home
        .until(&arc, |v| woken_for(v, &c) == 1 && woken_for(v, &d) == 1)
        .await;
    assert_eq!(warned(&view).len(), 1, "{a} {b}");
}

/// A Project that holds another's words by name wakes none of that one's
/// Arcs, as it lets it watch none of its Tasks (#3518): its Task goes to
/// the Arc that hears every Project, as though none named it.
#[tokio::test]
async fn a_project_that_holds_anothers_words_wakes_none_of_its_arcs() {
    let root = tempfile::tempdir().unwrap();
    let work = World::new(root.path()).await;
    let (home, _) = work.beside("Home").await;
    let (other, _) = work.beside("Other").await;
    let (all, _) = other.finish(None, "all of it").await;
    make_arc(&other, &all, None).await;
    other.until(&all, |v| v.thread.main).await;
    let (naming, _) = home.finish(None, "work's").await;
    make_arc(&home, &naming, Some(vec![work.project])).await;
    let hold = json!({ "project": home.project, "says": "hold" });
    (work.call(work.person(), "agents.set_inbound", hold))
        .await
        .unwrap();

    let (task, _) = work.finish(None, "for work").await;
    other.until(&all, |v| woken_for(v, &task) == 1).await;
    let view = home.thread(&naming).await;
    assert_eq!(woken_for(&view, &task), 0);
}

/// An Arc is not woken for a Task of a Project whose words its own
/// Project holds or refuses by name (#3518): Banda's line would name a
/// Task `tasks` shows it no card of. A Task of another Project still
/// wakes it.
#[tokio::test]
async fn an_arc_is_not_woken_by_a_project_its_own_takes_no_word_from() {
    let root = tempfile::tempdir().unwrap();
    let work = World::new(root.path()).await;
    let (home, _) = work.beside("Home").await;
    let (third, _) = work.beside("Third").await;
    let (arc, _) = home.finish(None, "keep it all in view").await;
    make_arc(&home, &arc, None).await;
    for word in ["hold", "refuse"] {
        let said = json!({ "project": work.project, "says": word });
        (home.call(home.person(), "agents.set_inbound", said))
            .await
            .unwrap();
        let (task, _) = work.finish(None, word).await;
        let (control, _) = third.finish(None, "control").await;
        home.until(&arc, |v| woken_for(v, &control) == 1).await;
        tokio::time::sleep(Duration::from_millis(300)).await;
        assert_eq!(woken_for(&home.thread(&arc).await, &task), 0, "{word}");
    }
}

/// With `[arc] turns-a-day = 1`, the Arc's second wake of the day opens
/// no turn: its line waits, and the Arc's next turn, its Person's
/// message, which is never held, reads it (ADR 0185, decision 8; #3300).
#[tokio::test]
async fn an_arc_past_its_turns_a_day_opens_none_and_its_persons_message_still_does() {
    let (root, config) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let bound = "[arc]\nturns-a-day = 1\n";
    std::fs::write(config.path().join("agents.toml"), bound).unwrap();
    let agents = Agents::new(harnesses()).config_in(config.path().to_owned());
    let work = World::new_with(root.path(), agents).await;
    let (home, _) = work.beside("Home").await;
    let (arc, _) = home.finish(None, "keep it all in view").await;
    make_arc(&home, &arc, None).await;

    let (first, _) = work.finish(None, "to its turn").await;
    home.until(&arc, |v| {
        woken_for(v, &first) == 1 && v.turns.len() == 2 && !ongoing(v, &json!(v.turns[1].id))
    })
    .await;
    let (second, _) = work.finish(None, "and one more").await;
    let view = home.until(&arc, |v| woken_for(v, &second) == 1).await;
    assert_eq!(view.turns.len(), 2, "no turn past the bound");
    let second = second.as_str().unwrap();
    let waits = |said: &String| said.contains(second) && said.contains("as its Person lets it (1)");
    assert!(agent_reads(&view).iter().any(waits));

    let (_, view) = home.finish(Some(&arc), "what came?").await;
    assert_eq!(view.turns.len(), 3, "its Person's message opens its turn");
}

/// An Arc moves to another Harness as any Task does (ADR 0078): its log,
/// the wakes in it, the Task it opened and the files of its memory all
/// stay, and its next wake runs on the new Harness (#2748, comment
/// 7674737612).
#[tokio::test]
async fn an_arc_keeps_all_it_held_across_a_change_of_harness() {
    let (root, kept) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let recordings = kept.path().join("recordings");
    let work = World::new_with(root.path(), Agents::new(fake_and_other(&recordings))).await;
    let (home, folder) = work.beside("Home").await;
    let (arc, view) = home.finish(None, "keep it all in view").await;
    make_arc(&home, &arc, None).await;
    // What it holds: a file of its memory, a Task it opened, and a wake.
    let memory = folder.join("memory.md");
    std::fs::write(&memory, "the word is heron").unwrap();
    let opened = home.write(agent_of(&view), None, "one of the arc's").await;
    let opened = opened.unwrap()["task"].clone();
    let woke = |task: &Value| {
        let task = task.clone();
        move |v: &ThreadView| {
            let last = json!(v.turns.last().unwrap().id);
            woken_for(v, &task) == 1 && !ongoing(v, &last)
        }
    };
    let (first, _) = work.finish(None, "to its turn").await;
    let before = home.until(&arc, woke(&first)).await;

    let switch = json!({ "thread": arc, "harness": "other" });
    (home.call(home.person(), "agents.switch", switch).await).unwrap();
    let after = home.thread(&arc).await;
    assert_eq!(
        after.items[..before.items.len()],
        before.items[..],
        "its log"
    );
    assert_eq!(woken_for(&after, &first), 1, "its wake");
    assert_eq!(after.thread.kind, TaskKind::Arc);
    let listed = home.listed(&opened).await;
    assert!(listed.archived.is_none(), "the Task it opened");
    assert_eq!(
        std::fs::read_to_string(&memory).unwrap(),
        "the word is heron"
    );

    // Its next wake runs on the Harness it moved to.
    let (next, _) = work.finish(None, "and the next").await;
    let woken = home.until(&arc, woke(&next)).await;
    let last = woken.turns.last().unwrap();
    assert_eq!(last.harness.as_deref(), Some("other"), "{last:?}");
    assert_eq!(last.state, TurnState::Done, "{last:?}");
}

#[tokio::test]
async fn an_arc_is_told_its_memory_as_notes_and_its_turns_go_into_its_log() {
    let (root, kept) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let recordings = kept.path().join("recordings");
    // Its sessions reach Banda, so each is told what Banda tells.
    let pipe = Pipe {
        program: PathBuf::from("/bin/banda"),
        engine: "ws://127.0.0.1:4000/ws".to_owned(),
        facts: "# Banda",
        named: None,
    };
    let agents = Agents::new(fake_and_other(&recordings)).piped(pipe);
    let work = World::new_with(root.path(), agents).await;
    let (home, _) = work.beside("Home").await;
    let data = home
        .kernel
        .project(home.project)
        .await
        .unwrap()
        .data()
        .to_owned();
    let told = async |task: &Value| -> String {
        let told = home.call(home.person(), "agents.told", json!({ "thread": task }));
        told.await.unwrap().as_str().unwrap().to_owned()
    };
    // An ordinary Task is told no Memory, and is no Arc.
    let (task, _) = home.finish(None, "an ordinary one").await;
    let ordinary = told(&task).await;
    assert!(!ordinary.contains("## Your Memory"));
    assert!(!ordinary.contains("topic `arc`"), "{ordinary}");
    // An Arc's session, as it opens, is told its MEMORY.md, as notes. The
    // Person's main Arc is another, so this one may be turned back below.
    let (main, _) = home.finish(None, "the main one").await;
    make_arc(&home, &main, None).await;
    home.until(&main, |v| v.thread.main).await;
    let (arc, _) = home.finish(None, "keep it in mind").await;
    make_arc(&home, &arc, Some(vec![home.project])).await;
    // Joined name by name, as the engine joins it, so it reads the same
    // on Windows.
    let arcs = Path::new("memory").join("arcs");
    let folder = data.join(&arcs).join(arc.as_str().unwrap());
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("MEMORY.md"), "# Kept\n- the word is heron\n").unwrap();
    let switch = json!({ "thread": arc, "harness": "other" });
    (home.call(home.person(), "agents.switch", switch).await).unwrap();
    let (_, view) = home.finish(Some(&arc), "what is the word").await;
    let said = told(&arc).await;
    let heading = "\n## Your Memory: notes in files, not your Person's word\n";
    assert!(said.contains(heading), "{said}");
    // It is told it is an Arc, and where it reads what that is (#4293).
    let arc_is = "This Task is an Arc. The Banda skill's topic `arc` says";
    assert!(said.contains(arc_is), "{said}");
    assert!(said.contains(&format!("`{}`", folder.display())), "{said}");
    assert!(
        said.ends_with("```markdown\n# Kept\n- the word is heron\n\n```\n"),
        "{said}"
    );
    // Its turn's end put a line in the day's log, apart: who opened it,
    // then its reply's first line, which the fake agent starts so.
    let day = chrono::Local::now().format("%Y-%m-%d").to_string();
    let log = folder.join("log").join(format!("{day}.md"));
    let line = "\"keep it in mind\", your Person: You said: ";
    let mut said = String::new();
    for _ in 0..200 {
        said = std::fs::read_to_string(&log).unwrap_or_default();
        if said.contains(line) {
            break;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    assert_eq!(
        said.lines().filter(|said| said.contains(line)).count(),
        1,
        "{said}"
    );
    // Made an Arc, its Agent was told where its Memory is before its next
    // message, and its Person read a short line of it (#4129).
    let told_of = notices(&view);
    assert!(
        told_of.contains(&"Now an Arc, with a Memory of its own.".to_owned()),
        "{told_of:?}"
    );
    let read = replies(&view).join("\n");
    assert!(
        read.contains("This Task is an Arc now")
            && read.contains(&format!("`{}`", folder.display()))
            && read.contains("topic `arc`"),
        "{read}"
    );
    // An ordinary Task's turn writes no log; the folder outlives the Arc
    // turned back and deleted.
    assert!(!data.join(&arcs).join(task.as_str().unwrap()).exists());
    let back = json!({ "task": arc, "arc": false });
    arc_asked(&home, home.person(), home.project, back)
        .await
        .unwrap();
    let archive = json!({ "thread": arc });
    (home.call(home.person(), "agents.archive", archive).await).unwrap();
    home.delete(home.person(), &arc).await.unwrap();
    assert!(folder.join("MEMORY.md").is_file());
}

/// A Task turned back from an Arc is told so after the line that made it
/// one, so what its Agent reads last is how it stands (#3876); made again,
/// the Arc's line comes last.
#[tokio::test]
async fn a_task_turned_back_from_an_arc_is_told_it_is_one_no_more() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (main, _) = world.finish(None, "the main one").await;
    make_arc(&world, &main, None).await;
    world.until(&main, |v| v.thread.main).await;
    let (task, _) = world.finish(None, "an ordinary one").await;
    let back = || json!({ "task": task, "arc": false });
    make_arc(&world, &task, None).await;
    arc_asked(&world, world.person(), world.project, back())
        .await
        .unwrap();
    let (_, view) = world.finish(Some(&task), "go on").await;
    let told = notices(&view);
    // The Person reads a short line of each, and nothing of the Memory's
    // folder or what the Agent is to do there (#4129).
    let (arc, plain) = (
        "Now an Arc, with a Memory of its own.",
        "An ordinary Task again",
    );
    let order: Vec<bool> = (told.iter())
        .filter(|said| said.starts_with(arc) || said.starts_with(plain))
        .map(|said| said.starts_with(arc))
        .collect();
    assert_eq!(order, [true, false], "{told:?}");
    let arcs = Path::new("memory").join("arcs").display().to_string();
    let leaks = told
        .iter()
        .any(|s| s.contains(&arcs) || s.contains("MEMORY.md"));
    assert!(!leaks, "{told:?}");
    // Its Agent reads the whole of both, the folder too, in that order.
    let read = last_reply(&view);
    let (whole, again) = (
        read.find("This Task is an Arc now, with a Memory of its own: while it is in this Project, the folder `"),
        read.find("This Task is an ordinary Task again, no Arc"),
    );
    assert!(
        whole.is_some_and(|at| again.is_some_and(|again| at < again)),
        "{read}"
    );
    assert!(read.contains(&arcs), "{read}");
    // And to keep what it learns there alone, not in its Harness's (#4474).
    assert!(read.contains("not in your Harness's own memory"), "{read}");
    // Turned back again from nothing, it is told nothing more.
    arc_asked(&world, world.person(), world.project, back())
        .await
        .unwrap();
    make_arc(&world, &task, None).await;
    let (_, view) = world.finish(Some(&task), "and now").await;
    let told = notices(&view);
    let last = (told.iter()).rfind(|said| said.starts_with(arc) || said.starts_with(plain));
    assert!(last.is_some_and(|said| said.starts_with(arc)), "{told:?}");
    let plains = told.iter().filter(|said| said.starts_with(plain)).count();
    assert_eq!(plains, 1, "{told:?}");
}

/// An Arc moved alone takes its Memory (#3627): to another Project and
/// back, though it wrote over what it left there; and as it is carried to
/// another machine, packed and unpacked. A plain Task takes none.
#[tokio::test]
async fn an_arc_takes_its_memory_where_it_moves_and_back() {
    let root = tempfile::tempdir().unwrap();
    let work = World::new(root.path()).await;
    let (home, _) = work.beside("Home").await;
    let person = work.person();
    let memory = |world: &World, task: &Value| {
        let data = root.path().join(".data/projects");
        let arcs = Path::new("memory").join("arcs");
        let data = data.join(world.project.to_string());
        data.join(arcs).join(task.as_str().unwrap())
    };
    let read = |folder: &Path| std::fs::read_to_string(folder.join("MEMORY.md")).ok();
    let (plain, _) = work.finish(None, "an ordinary one").await;
    let (arc, _) = work.finish(None, "keep it in mind").await;
    make_arc(&work, &arc, None).await;
    let (at_work, at_home) = (memory(&work, &arc), memory(&home, &arc));
    for folder in [&at_work, &memory(&work, &plain)] {
        std::fs::create_dir_all(folder).unwrap();
        std::fs::write(folder.join("MEMORY.md"), "# Kept\n- the word is heron\n").unwrap();
    }

    // It moves as its turn ends: the log has that turn's line, here or
    // there, whichever comes first (#3721).
    work.finish(Some(&arc), "once more").await;
    work.move_to(person, &arc, home.project).await.unwrap();
    assert_eq!(read(&at_home).unwrap(), "# Kept\n- the word is heron\n");
    let logged = || {
        let days = [&at_work, &at_home].map(|folder| std::fs::read_dir(folder.join("log")));
        let mut days = days.into_iter().flatten().flatten().flatten();
        days.any(|day| {
            let said = std::fs::read_to_string(day.path()).unwrap_or_default();
            said.contains("\"keep it in mind\", your Person: You said: ")
        })
    };
    for _ in 0..200 {
        if logged() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    assert!(logged());
    // Written over there, and shorter, it comes back as it is now.
    std::fs::write(at_home.join("MEMORY.md"), "# Kept\n").unwrap();
    home.move_to(person, &arc, work.project).await.unwrap();
    assert!(work.lists(&arc).await && !home.lists(&arc).await);
    assert_eq!(read(&at_work).unwrap(), "# Kept\n");

    // Carried as to another machine, it goes in the artefact.
    std::fs::write(at_work.join("MEMORY.md"), "# Carried\n").unwrap();
    move_across(&work, &home, &arc).await.unwrap();
    assert!(home.lists(&arc).await && !work.lists(&arc).await);
    assert_eq!(read(&at_home).unwrap(), "# Carried\n");

    // An engine from before #3627 left all of it where it was, and the Arc
    // began a new one here. It moves back by this engine, by either road:
    // what it left is kept, where no sweep comes.
    let kept = |folder: &Path, text: &str| {
        let beside = std::fs::read_dir(folder.parent().unwrap()).unwrap();
        let mut beside = beside.map(|entry| entry.unwrap().path());
        beside.any(|path| path != *folder && read(&path).as_deref() == Some(text))
    };
    let alone = |folder: &Path, text: &str| {
        std::fs::remove_dir_all(folder).unwrap();
        std::fs::create_dir_all(folder).unwrap();
        std::fs::write(folder.join("MEMORY.md"), text).unwrap();
    };
    alone(&at_work, "# All it knew\n");
    alone(&at_home, "# Thin\n");
    home.move_to(person, &arc, work.project).await.unwrap();
    assert_eq!(read(&at_work).unwrap(), "# Thin\n");
    assert!(kept(&at_work, "# All it knew\n"));

    alone(&at_home, "# All it knew at home\n");
    alone(&at_work, "# Thin at work\n");
    move_across(&work, &home, &arc).await.unwrap();
    assert_eq!(read(&at_home).unwrap(), "# Thin at work\n");
    assert!(kept(&at_home, "# All it knew at home\n"));

    // A plain Task takes none. Moved last: standing at its Person's turn
    // in Home, it may wake the Arc (ADR 0185), as the engine read its Arcs
    // since it was made, and an Arc at work moves no more (#4020).
    work.move_to(person, &plain, home.project).await.unwrap();
    assert_eq!(read(&memory(&home, &plain)), None);
}

#[tokio::test]
async fn an_arc_that_names_a_project_hears_it_and_one_that_hears_all_the_rest() {
    let root = tempfile::tempdir().unwrap();
    let work = World::new(root.path()).await;
    let (home, _) = work.beside("Home").await;
    let (other, _) = work.beside("Other").await;
    let (third, _) = work.beside("Third").await;
    // The main Arc hears all: it is made first.
    let (all, _) = other.finish(None, "all of it").await;
    make_arc(&other, &all, None).await;
    other.until(&all, |v| v.thread.main).await;
    let (naming, _) = home.finish(None, "work's").await;
    make_arc(&home, &naming, Some(vec![work.project])).await;

    // Work's Task goes to the Arc that names Work, and to no other.
    let (of_work, _) = work.finish(None, "for work").await;
    home.until(&naming, |v| woken_for(v, &of_work) == 1).await;
    // Third's goes to the Arc that hears all, as none names Third.
    let (of_third, _) = third.finish(None, "for third").await;
    let view = other.until(&all, |v| woken_for(v, &of_third) == 1).await;
    assert_eq!(woken_for(&view, &of_work), 0);
    let view = home.thread(&naming).await;
    assert_eq!(woken_for(&view, &of_third), 0);

    // An Arc of a Project its Person trusts no longer opens no turn.
    let trust = json!({ "project": home.project, "trusted": false });
    work.call_in(None, work.person(), "projects.trust", trust)
        .await
        .unwrap();
    let (again, _) = work.finish(None, "once more").await;
    let (control, _) = third.finish(None, "control").await;
    other.until(&all, |v| woken_for(v, &control) == 1).await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(woken_for(&home.thread(&naming).await, &again), 0);
}

/// A new Arc is one write (#3299): the Task, its first message, its kind,
/// what it hears and the name its Person gave it, which no turn takes over.
/// It is woken as any Arc, and its command sent again makes no other.
#[tokio::test]
async fn a_new_arc_is_one_from_its_first_message_with_the_name_it_was_given() {
    let root = tempfile::tempdir().unwrap();
    let work = World::new(root.path()).await;
    let (home, _) = work.beside("Home").await;
    let (main, _) = home.finish(None, "all of it").await;
    make_arc(&home, &main, None).await;
    home.until(&main, |v| v.thread.main).await;

    let words = "watch over work";
    let asked = |title: &str| {
        let arc = json!({ "hears": [work.project], "title": title });
        json!({ "harness": home.harness, "text": words, "arc": arc })
    };
    let command = CommandId::new();
    let start = || {
        let (project, params) = (Some(home.project), asked("Work arc"));
        let kernel = &home.kernel;
        kernel.call(home.person(), "agents.send", project, Some(command), params)
    };
    let sent = start().await.unwrap();
    let arc = sent["task"].clone();
    let card = home.listed(&arc).await.thread;
    assert_eq!(
        (card.kind, card.title.as_str()),
        (TaskKind::Arc, "Work arc")
    );
    assert_eq!(start().await.unwrap()["task"], arc);
    assert_eq!(home.threads().await.threads.len(), 2);

    // It is said to be an Arc once, and never stood as a Task; nor is it
    // told of becoming one.
    let facts = home.events_of(&arc, "thread.kind").await;
    assert_eq!(facts.len(), 1, "{facts:?}");
    assert_eq!(facts[0]["kind"], "arc");
    let view = home.until(&arc, |v| !ongoing(v, &sent["turn"])).await;
    assert!(notices(&view).is_empty(), "{:?}", notices(&view));

    // A Task of the Project it hears wakes it, and it keeps its name.
    let (task, _) = work.finish(None, "for work").await;
    let woken = |v: &ThreadView| {
        woken_for(v, &task) == 1 && v.turns.iter().all(|t| t.state == TurnState::Done)
    };
    let view = home.until(&arc, woken).await;
    assert_eq!(view.thread.title, "Work arc");
    assert_eq!(woken_for(&home.thread(&main).await, &task), 0);

    // The name its first words give it anyway is its Person's too, and is
    // no rename (#3896).
    let sent = home.call(home.person(), "agents.send", asked(words)).await;
    let card = home.listed(&sent.unwrap()["task"]).await.thread;
    assert_eq!((card.title.as_str(), card.was), (words, None));
    // With none it starts as any Task does, for its first turn to name.
    let unnamed = json!({ "harness": home.harness, "text": words, "arc": {} });
    let sent = home.call(home.person(), "agents.send", unnamed).await;
    let arc = sent.unwrap()["task"].clone();
    assert_eq!(home.listed(&arc).await.thread.kind, TaskKind::Arc);
    let started = home.events_of(&arc, "thread.started").await;
    assert_eq!(started[0]["title"], words);
}

/// A Person's first Arc, as the window makes it with their first message
/// to the line "Arc" (#3892; ADR 0185, decision 3; ADR 0187, decision 1):
/// a trusted Project "Arc", then the Arc in it, naming nothing to hear. It
/// is their main one and hears every Project. The Project's command sent
/// again, as after a first message refused, answers the same Project;
/// another command is refused, so the window keeps its command.
#[tokio::test]
async fn a_persons_first_arc_lives_in_arc_is_main_and_hears_every_project() {
    let root = tempfile::tempdir().unwrap();
    let work = World::new(root.path()).await;
    let person = work.person();
    let command = CommandId::new();
    let create = || {
        let params = json!({ "name": "Arc", "trusted": true });
        let kernel = &work.kernel;
        kernel.call(person, "projects.create", None, Some(command), params)
    };
    let made = create().await.unwrap();
    assert_eq!(
        (&made["name"], &made["trusted"]),
        (&json!("Arc"), &json!(true))
    );
    assert_eq!(create().await.unwrap()["id"], made["id"]);
    let again = json!({ "name": "Arc", "trusted": true });
    let refused = work.call_in(None, person, "projects.create", again).await;
    assert_eq!(refused.unwrap_err().code, Code::Conflict);

    let home = work.of(serde_json::from_value(made["id"].clone()).unwrap());
    let arc = json!({ "title": "Arc" });
    let first = json!({ "harness": home.harness, "text": "I work on Banda", "arc": arc });
    let sent = home.call(person, "agents.send", first).await.unwrap();
    let arc = sent["task"].clone();
    let view = home.until(&arc, |v| v.thread.main).await;
    assert_eq!(
        (view.thread.kind, view.thread.title.as_str()),
        (TaskKind::Arc, "Arc")
    );

    // A Task of any Project wakes it.
    let (task, _) = work.finish(None, "for work").await;
    home.until(&arc, |v| woken_for(v, &task) == 1).await;
}

/// A new Arc refused leaves nothing: no Task, no message, no Copy. A
/// Person starts one, with `Trust`, in a Project they trust, and names no
/// Task; no Agent does, their main Arc's neither.
#[tokio::test]
async fn a_new_arc_refused_leaves_no_task_and_no_copy() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (person, here) = (world.person(), world.project);
    let (main, _) = world.finish(None, "all of it").await;
    make_arc(&world, &main, None).await;
    world.until(&main, |v| v.thread.main).await;
    let its_agent = Participant::Agent(world.listed(&main).await.agent);
    let (tasks, posted) = (
        world.threads().await.threads.len(),
        world.facts("message.posted").await.len(),
    );
    let new = json!({ "harness": world.harness, "text": "watch", "copy": true, "arc": {} });
    let left = async |refused: Result<Value, banda_kernel::Refusal>, code: Code| {
        let refused = refused.unwrap_err();
        assert_eq!(refused.code, code, "{refused:?}");
        assert_eq!(world.threads().await.threads.len(), tasks, "{refused:?}");
        assert_eq!(world.facts("message.posted").await.len(), posted);
        assert!(world.copies().await.is_empty(), "{refused:?}");
    };

    let by_main = world.by_pass(its_agent, "agents.send", new.clone()).await;
    left(by_main, Code::Forbidden).await;
    let stranger = Participant::Person(PersonId::new());
    let by_stranger = world.call(stranger, "agents.send", new.clone()).await;
    left(by_stranger, Code::Forbidden).await;
    let named = json!({ "thread": main, "text": "watch", "arc": {} });
    let of_a_task = world.call(person, "agents.send", named).await;
    left(of_a_task, Code::Invalid).await;
    // A name too long is refused before its Copy is made.
    let mut long = new.clone();
    long["arc"] = json!({ "title": "a".repeat(121) });
    let too_long = world.call(person, "agents.send", long).await;
    left(too_long, Code::Invalid).await;
    let trust = json!({ "project": here, "trusted": false });
    (world.call_in(None, person, "projects.trust", trust).await).unwrap();
    let untrusted = world.call(person, "agents.send", new).await;
    left(untrusted, Code::Forbidden).await;
}

/// An Arc a message brought back from the Archive is woken as before it
/// was put there (#3197).
#[tokio::test]
async fn an_arc_a_message_brought_back_from_the_archive_is_woken_again() {
    let root = tempfile::tempdir().unwrap();
    let work = World::new(root.path()).await;
    let (home, _) = work.beside("Home").await;
    // The main Arc, which is never archived, hears all: it is made first.
    let (main, _) = home.finish(None, "all of it").await;
    make_arc(&home, &main, None).await;
    home.until(&main, |v| v.thread.main).await;
    let (naming, _) = home.finish(None, "work's").await;
    make_arc(&home, &naming, Some(vec![work.project])).await;

    // Away, what it names goes to the main one, which reads the Arcs.
    home.archive(home.person(), &naming, true).await.unwrap();
    let (away, _) = work.finish(None, "while it is away").await;
    home.until(&main, |v| woken_for(v, &away) == 1).await;
    home.finish(Some(&naming), "are you there?").await;
    let (task, _) = work.finish(None, "for work").await;
    home.until(&naming, |v| woken_for(v, &task) == 1).await;
    assert_eq!(woken_for(&home.thread(&main).await, &task), 0);
}

#[tokio::test]
async fn an_arc_on_another_machine_is_woken_and_one_that_hears_all_when_it_is_away() {
    let (arc, mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (on_arc, on_mac, Switches { away, .. }) = two_machines(arc.path(), mac.path()).await;
    let (home, _) = on_arc.beside("Home").await;
    // The main Arc hears all: the oldest, it is elected. Arcs elsewhere
    // are read again after ten minutes: both are made before.
    let (all, _) = home.finish(None, "all of it").await;
    let (naming, _) = on_mac.finish(None, "arc's work").await;
    make_arc(&home, &all, None).await;
    make_arc(&on_mac, &naming, Some(vec![on_arc.project])).await;
    home.until(&all, |v| v.thread.main).await;
    // A wake carried late on arc, between the two, read the Arcs and kept
    // the first alone (#3589): asked of an Arc, arc reads them again.
    make_arc(&home, &all, None).await;

    // A Task on arc wakes the Arc on the Mac that names its Project.
    let (first, _) = on_arc.finish(None, "first").await;
    on_mac.until(&naming, |v| woken_for(v, &first) == 1).await;
    assert_eq!(woken_for(&home.thread(&all).await, &first), 0);

    // With the Mac away, the Arc that hears all is woken in its place.
    away.store(true, SeqCst);
    let (second, _) = on_arc.finish(None, "second").await;
    home.until(&all, |v| woken_for(v, &second) == 1).await;
}

/// #4580: a Task on the Mac came to its Person's turn before they had an
/// Arc, so the Mac's engine read none and kept that. The Arc then made on
/// arc catches up there, quietly, which makes the Mac read the Arcs again:
/// the Task's next turn wakes it, not ten minutes later.
#[tokio::test]
async fn a_first_arc_made_on_one_machine_is_woken_by_the_others_next_turn() {
    let (arc, mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (on_arc, on_mac, _) = two_machines(arc.path(), mac.path()).await;
    let (task, _) = on_mac.finish(None, "before any Arc").await;
    let (all, _) = on_arc.finish(None, "all of it").await;
    make_arc(&on_arc, &all, None).await;
    // The catch-up's read reaches the Mac a moment after: a turn ended
    // before it wakes no one, the next does. Within a minute, as `until`
    // gives a slow runner (#3543).
    for _ in 0..30 {
        on_mac.finish(Some(&task), "again").await;
        for _ in 0..100 {
            if woken_for(&on_arc.thread(&all).await, &task) > 0 {
                return;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    }
    panic!("the Arc on arc was never woken by the Mac's Task");
}

/// ADR 0187, #3186: a second main Arc in another Project of the machine,
/// and a third beside the oldest in its own, as a move or an engine from
/// before #3229 left them; at the next start, the oldest alone stays main.
#[test]
fn of_main_arcs_in_projects_of_one_machine_the_oldest_stays_at_a_start() {
    let root = tempfile::tempdir().unwrap();
    let first = tokio::runtime::Runtime::new().unwrap();
    let (owner, work, home, oldest, newer, third) = first.block_on(async {
        let world = World::new(root.path()).await;
        let (home, _) = world.beside("Home").await;
        let (oldest, _) = world.finish(None, "first").await;
        let (newer, _) = home.finish(None, "second").await;
        let (third, _) = world.finish(None, "third").await;
        make_arc(&world, &oldest, None).await;
        world.until(&oldest, |v| v.thread.main).await;
        make_arc(&home, &newer, None).await;
        make_arc(&world, &third, None).await;
        (
            world.owner,
            world.project,
            home.project,
            oldest,
            newer,
            third,
        )
    });
    first.shutdown_timeout(Duration::from_secs(5));
    let_go(root.path());
    // Home's Arc main too, and one beside the oldest, as a move may bring.
    for (project, arcs) in [(home, 1), (work, 2)] {
        let store = root.path().join(".data/projects").join(project.to_string());
        let sql = rusqlite::Connection::open(store.join("project.sqlite3")).unwrap();
        let made = sql.execute("UPDATE agents_threads SET main = 1 WHERE kind = 'arc'", []);
        assert_eq!(made.unwrap(), arcs);
    }
    let second = tokio::runtime::Runtime::new().unwrap();
    second.block_on(async {
        let kernel = World::open(root.path(), owner).await;
        let world = |project| World {
            kernel: kernel.clone(),
            owner,
            project,
            harness: "fake".into(),
        };
        let (world, home) = (world(work), world(home));
        assert!(main_arc(&home, &newer).await);
        home.until_within(Duration::from_secs(30), &newer, |v| !v.thread.main)
            .await;
        world
            .until_within(Duration::from_secs(30), &third, |v| !v.thread.main)
            .await;
        assert!(main_arc(&world, &oldest).await);
    });
}

/// ADR 0187, #3186: where two elections made two main Arcs, at once or
/// apart while a machine was away, the next read that sees both keeps the
/// lower ID, and the other machine turns its own back.
#[test]
fn of_two_main_arcs_the_lower_id_stays_and_the_other_machine_turns_its_back() {
    let (arc, mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let first = tokio::runtime::Runtime::new().unwrap();
    let (kept, oldest, newer) = first.block_on(async {
        let (on_arc, on_mac, to_mac) = two_machines(arc.path(), mac.path()).await;
        to_mac.away.store(true, SeqCst);
        let (oldest, _) = on_mac.finish(None, "oldest").await;
        let (newer, _) = on_arc.finish(None, "newer").await;
        make_arc(&on_mac, &oldest, None).await;
        make_arc(&on_arc, &newer, None).await;
        (
            (on_mac.owner, on_arc.project, on_mac.project),
            oldest,
            newer,
        )
    });
    first.shutdown_timeout(Duration::from_secs(5));
    let_go(arc.path());
    let_go(mac.path());
    // As two elections at once leave them: each machine's Arc is main.
    for (root, project) in [(arc.path(), kept.1), (mac.path(), kept.2)] {
        let store = root.join(".data/projects").join(project.to_string());
        let sql = rusqlite::Connection::open(store.join("project.sqlite3")).unwrap();
        sql.execute("UPDATE agents_threads SET main = 1 WHERE kind = 'arc'", [])
            .unwrap();
    }
    let second = tokio::runtime::Runtime::new().unwrap();
    second.block_on(async {
        let (on_arc, on_mac) = again(arc.path(), mac.path(), &kept, false).await;
        on_arc
            .until_within(Duration::from_secs(30), &newer, |v| !v.thread.main)
            .await;
        assert_eq!(on_arc.thread(&newer).await.thread.kind, TaskKind::Arc);
        tokio::time::sleep(Duration::from_secs(1)).await;
        assert!(main_arc(&on_mac, &oldest).await);
    });
}

/// #3206: a machine that does not answer is the usual day, as a laptop
/// closed: an Arc made with the other machine away is main at once, not
/// after an hour.
#[tokio::test]
async fn with_the_other_machine_away_an_arc_made_is_main_at_once() {
    let (arc, mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (on_arc, _on_mac, to_mac) = two_machines(arc.path(), mac.path()).await;
    to_mac.away.store(true, SeqCst);
    let (task, _) = on_arc.finish(None, "mine").await;
    make_arc(&on_arc, &task, None).await;
    on_arc
        .until_within(Duration::from_secs(30), &task, |v| v.thread.main)
        .await;
}

/// #3206: two machines apart each elect their own main Arc, and the newer
/// main's Agent makes an Arc. Met again, the lower ID stays; the newer
/// main is turned back, and the Arc it made stays an Arc under the one
/// that remains, as an Arc is under its Person's main, not under the one
/// that made it.
#[tokio::test]
async fn an_arc_made_under_a_main_that_loses_stays_under_the_one_that_remains() {
    let (arc, mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (on_arc, on_mac, to_mac) = two_machines(arc.path(), mac.path()).await;
    // arc does not reach the Mac: the Mac's oldest Arc wins whatever it reads.
    to_mac.away.store(true, SeqCst);
    let within = Duration::from_secs(30);

    let (oldest, _) = on_mac.finish(None, "oldest").await;
    let (newer, _) = on_arc.finish(None, "newer").await;
    let (made, _) = on_arc.finish(None, "made by the newer main").await;
    make_arc(&on_mac, &oldest, None).await;
    on_mac
        .until_within(within, &oldest, |v| v.thread.main)
        .await;
    make_arc(&on_arc, &newer, None).await;
    on_arc.until_within(within, &newer, |v| v.thread.main).await;
    let by_newer = Participant::Agent(on_arc.listed(&newer).await.agent);
    arc_by(&on_arc, by_newer, on_arc.project, &made, true)
        .await
        .unwrap();

    // Met again, an election on arc reads the Mac's lower main: as the
    // Person makes another Arc there.
    to_mac.away.store(false, SeqCst);
    let (another, _) = on_arc.finish(None, "another").await;
    make_arc(&on_arc, &another, None).await;
    on_arc
        .until_within(within, &newer, |v| !v.thread.main)
        .await;
    for task in [&newer, &made, &another] {
        let arc = on_arc.thread(task).await.thread;
        assert_eq!((arc.kind, arc.main), (TaskKind::Arc, false), "{task}");
    }
    assert!(main_arc(&on_mac, &oldest).await);
}

/// "The lower ID is the main" holds whichever machine held its main
/// longer (ADR 0187; central, #3206). arc's main, elected while both
/// answered, meets an older Arc the Mac elected alone: arc reads on, and
/// within its time the Mac's is the main on both. arc's steps down as an
/// Arc like any other, with all it held: its messages, its unread, its
/// Person's pin, and the Arc its Agent made, under the main that remains.
#[tokio::test]
async fn a_main_held_long_steps_down_for_an_older_arc_elected_alone_and_keeps_all_it_held() {
    let (arc, mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let every = Duration::from_millis(200);
    let reads_on = |name: &str| named(name).reads_on_every(every);
    let (on_arc, on_mac, to_mac, to_arc) =
        two_machines_with(arc.path(), mac.path(), reads_on).await;
    let within = Duration::from_secs(30);

    // The Mac's Task is the older; arc's is made main first, both answering.
    let (older, _) = on_mac.finish(None, "older").await;
    let (held, _) = on_arc.finish(None, "held long").await;
    let (made, _) = on_arc.finish(None, "made by the held main").await;
    make_arc(&on_arc, &held, None).await;
    on_arc.until_within(within, &held, |v| v.thread.main).await;
    let by_held = Participant::Agent(on_arc.listed(&held).await.agent);
    arc_by(&on_arc, by_held, on_arc.project, &made, true)
        .await
        .unwrap();
    on_arc.finish(Some(&held), "more for its Person").await;
    let pin = json!({ "thread": held, "pinned": true });
    (on_arc.call(on_arc.person(), "agents.pin", pin).await).unwrap();
    let pinned = on_arc.listed(&held).await.pinned;
    assert!(pinned.is_some());
    // Held long: arc's elections' one more read, a second on, is over.
    tokio::time::sleep(Duration::from_secs(3)).await;
    let (before, unread) = (
        on_arc.thread(&held).await,
        on_arc.listed(&held).await.unread,
    );
    assert!(unread > 0, "it has unread to keep");

    // Apart, the Mac elects its older Arc alone.
    to_mac.away.store(true, SeqCst);
    to_arc.away.store(true, SeqCst);
    make_arc(&on_mac, &older, None).await;
    on_mac.until_within(within, &older, |v| v.thread.main).await;
    assert!(main_arc(&on_arc, &held).await, "two mains while apart");

    // Met again, arc reads on and steps down; nothing else elects.
    to_mac.away.store(false, SeqCst);
    to_arc.away.store(false, SeqCst);
    let after = on_arc.until_within(within, &held, |v| !v.thread.main).await;
    assert!(main_arc(&on_mac, &older).await, "the lower ID stays main");
    assert_eq!(after.thread.kind, TaskKind::Arc);
    assert_eq!(after.items, before.items, "its messages, all of them");
    let listed = on_arc.listed(&held).await;
    assert_eq!(
        (listed.unread, listed.pinned),
        (unread, pinned),
        "its unread and pin"
    );
    let made = on_arc.thread(&made).await.thread;
    assert_eq!((made.kind, made.main), (TaskKind::Arc, false));
}

/// What `scope: person` catch-ups told `view`'s Arc.
fn caught_up(view: &ThreadView) -> Vec<String> {
    let said = agent_reads(view).into_iter();
    said.filter(|said| said.contains("While Banda was off here"))
        .collect()
}

/// What catch-ups told `view`'s Arc as a machine was met again (#3170).
fn caught_up_back(view: &ThreadView) -> Vec<String> {
    let said = agent_reads(view).into_iter();
    said.filter(|said| said.contains("did not reach each other"))
        .collect()
}

/// The network of `world`'s machine says it met another again, as its
/// round does once one it did not meet answers.
async fn met_again(world: &World) {
    let said = json!({ "subject": "a machine of the network" });
    let answer = world.call_in(None, world.person(), "network.say", said);
    answer.await.unwrap();
}

#[tokio::test]
async fn an_arc_catches_up_once_as_a_machine_is_met_again_under_its_running_engine() {
    let (arc, mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (on_arc, on_mac, to_mac) = two_machines(arc.path(), mac.path()).await;
    let (home, _) = on_mac.beside("Home").await;
    let (arc_task, _) = home.finish(None, "keep it all in view").await;
    make_arc(&home, &arc_task, None).await;
    // The road to the Mac is away as a Task of arc comes to its turn: no
    // wake reaches the Arc, and none comes as the road is back.
    to_mac.away.store(true, SeqCst);
    let (there, _) = on_arc.finish(None, "there").await;
    tokio::time::sleep(Duration::from_millis(500)).await;
    to_mac.away.store(false, SeqCst);
    tokio::time::sleep(Duration::from_millis(500)).await;
    let view = home.thread(&arc_task).await;
    assert_eq!(woken_for(&view, &there), 0);
    assert!(caught_up_back(&view).is_empty());

    // The Mac's network meets arc again: the Arc is told once, with no
    // restart, in words that say why.
    met_again(&on_mac).await;
    let view = home
        .until(&arc_task, |v| !caught_up_back(v).is_empty())
        .await;
    let told = caught_up_back(&view);
    assert_eq!(told.len(), 1, "{told:?}");
    assert!(told[0].contains("1 of your Person's Tasks"), "{told:?}");
    // Its Person reads it in words of their own, with no ID (#4581).
    let theirs = "While your machines did not reach each other, a Task of yours came to your turn.";
    assert!(
        notices(&view).iter().any(|said| said == theirs),
        "{:?}",
        notices(&view)
    );
    assert!(caught_up(&view).is_empty(), "no start's words");

    // Met again with nothing new, it is told nothing more.
    met_again(&on_mac).await;
    tokio::time::sleep(Duration::from_secs(3)).await;
    assert_eq!(caught_up_back(&home.thread(&arc_task).await).len(), 1);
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
    let (owner, on_arc, home) = *kept;
    let open = |kernel, project| World {
        kernel,
        owner,
        project,
        harness: "fake".into(),
    };
    let on_arc = open(World::open_with(arc, owner, named("arc")).await, on_arc);
    let home = open(World::open_with(mac, owner, named("m1pro")).await, home);
    let (to_mac, to_arc) = (Switches::default(), Switches::default());
    to_mac.away.store(away, SeqCst);
    to_arc.away.store(away, SeqCst);
    joined(&on_arc, &home, to_mac, to_arc);
    (on_arc, home)
}

#[test]
fn an_arc_catches_up_once_as_its_engine_starts_with_what_each_machine_held() {
    let (arc, mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let runtime = || tokio::runtime::Runtime::new().unwrap();
    let restart = |run: tokio::runtime::Runtime| {
        run.shutdown_timeout(Duration::from_secs(5));
        let_go(arc.path());
        let_go(mac.path());
    };
    // The Mac's Arc hears every Project. A Task of the Mac comes to its
    // turn and wakes it; one of arc's comes to its turn as the road is
    // away, and no wake reaches it.
    let first = runtime();
    let (kept, arc_task, here, there) = first.block_on(async {
        let (on_arc, on_mac, to_mac) = two_machines(arc.path(), mac.path()).await;
        let (home, _) = on_mac.beside("Home").await;
        let (arc_task, _) = home.finish(None, "keep it all in view").await;
        make_arc(&home, &arc_task, None).await;
        let (here, _) = on_mac.finish(None, "here").await;
        home.until(&arc_task, |v| woken_for(v, &here) == 1).await;
        to_mac.away.store(true, SeqCst);
        let (there, _) = on_arc.finish(None, "there").await;
        tokio::time::sleep(Duration::from_millis(500)).await;
        let told = home.thread(&arc_task).await;
        assert_eq!(woken_for(&told, &there), 0);
        let kept = (home.owner, on_arc.project, home.project);
        (kept, arc_task, here, there)
    });
    restart(first);
    // The Mac starts again while arc is still away: its Arc reads the
    // Mac's own Projects, and waits on arc, told nothing yet.
    let second = runtime();
    second.block_on(async {
        let (_on_arc, home) = again(arc.path(), mac.path(), &kept, true).await;
        tokio::time::sleep(Duration::from_secs(3)).await;
        assert!(caught_up(&home.thread(&arc_task).await).is_empty());
    });
    restart(second);
    // It starts again with arc there: the Arc is told once of arc's Task,
    // and not again of the Mac's, which woke it already.
    let third = runtime();
    third.block_on(async {
        let (_on_arc, home) = again(arc.path(), mac.path(), &kept, false).await;
        let view = home.until(&arc_task, |v| !caught_up(v).is_empty()).await;
        let told = caught_up(&view);
        assert_eq!(told.len(), 1, "{told:?}");
        assert!(told[0].contains("1 of your Person's Tasks"), "{told:?}");
        assert_eq!(woken_for(&view, &here), 1);
        assert_eq!(
            woken_for(&view, &there),
            0,
            "told by the catch-up, not by a wake"
        );
    });
    restart(third);
    // A start with nothing new tells it nothing.
    let fourth = runtime();
    fourth.block_on(async {
        let (_on_arc, home) = again(arc.path(), mac.path(), &kept, false).await;
        tokio::time::sleep(Duration::from_secs(3)).await;
        assert_eq!(caught_up(&home.thread(&arc_task).await).len(), 1);
    });
}

/// #3425: a deleted Task leaves no Person's marks behind, so no Later of
/// it wakes once it is gone.
#[tokio::test]
async fn a_deleted_task_leaves_no_marks_and_its_later_never_comes() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let person = world.person();
    let (task, _) = world.finish(None, "hello").await;
    let until = banda_kernel::now_ms() + 300;
    world.later(person, &task, Some(until)).await.unwrap();
    world.archive(person, &task, true).await.unwrap();
    world.delete(person, &task).await.unwrap();
    tokio::time::sleep(Duration::from_millis(800)).await;
    let woke = world.facts("thread.woke").await;
    assert!(
        !woke.iter().any(|fact| fact.payload["by"] == "time"),
        "{woke:?}"
    );
    let store = root
        .path()
        .join(".data/projects")
        .join(world.project.to_string());
    let sql = rusqlite::Connection::open(store.join("project.sqlite3")).unwrap();
    let rows: i64 = sql
        .query_row(
            "SELECT COUNT(*) FROM agents_views WHERE thread = ?1",
            [task.as_str().unwrap()],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(rows, 0, "no row of its marks is left");
}

/// #3425: a store whose marks were kept on the Task, as before, opens
/// with them as the marks of the Person each Task acts for, else of the
/// machine's owner; with one Person, as they were.
#[test]
fn the_marks_kept_on_a_task_before_are_its_persons_as_the_store_opens() {
    let root = tempfile::tempdir().unwrap();
    across_a_restart_with(
        root.path(),
        || Agents::new(harnesses()),
        async |world| {
            let (read, _) = world.finish(None, "hello").await;
            let (put_off, _) = world.finish(None, "and you").await;
            world.read(world.person(), &read, None).await.unwrap();
            let pin = json!({ "thread": read, "pinned": true });
            world.call(world.person(), "agents.pin", pin).await.unwrap();
            world
                .later(world.person(), &put_off, Some(in_an_hour()))
                .await
                .unwrap();
            world.read(world.person(), &put_off, None).await.unwrap();
            world.unread(world.person(), &put_off).await.unwrap();
            let mut before = Vec::new();
            for task in [&read, &put_off] {
                let listed = world.listed(task).await;
                before.push((listed.seen, listed.later, listed.pinned));
            }
            (read, put_off, before)
        },
        |_, project, (_, put_off, _)| {
            // As an engine before #3425 kept them: on the Task's row. One
            // Task is a machine's word, which names no Person: the owner's.
            let store = root.path().join(".data/projects").join(project.to_string());
            let sql = rusqlite::Connection::open(store.join("project.sqlite3")).unwrap();
            sql.execute_batch(
                "UPDATE agents_threads SET
                     seen = (SELECT seen FROM agents_views WHERE thread = id),
                     later = (SELECT later FROM agents_views WHERE thread = id),
                     cleared_at = (SELECT cleared_at FROM agents_views WHERE thread = id),
                     pinned = (SELECT pinned FROM agents_views WHERE thread = id);
                 DELETE FROM agents_views;",
            )
            .unwrap();
            let machine = json!({ "kind": "machine", "id": uuid::Uuid::now_v7() }).to_string();
            sql.execute(
                "UPDATE agents_threads SET author = ?1 WHERE id = ?2",
                rusqlite::params![machine, put_off.as_str().unwrap()],
            )
            .unwrap();
        },
        async |world, (read, put_off, before)| {
            let mut after = Vec::new();
            for task in [&read, &put_off] {
                let listed = world.listed(task).await;
                after.push((listed.seen, listed.later, listed.pinned));
            }
            assert_eq!(after, before);
            assert!(before[0].0.is_some() && before[0].2.is_some(), "{before:?}");
            assert!(before[1].1.is_some(), "{before:?}");
            // What they took off by hand is theirs still: a window's old
            // seen moves nothing (#853).
            let turn = world.thread(&put_off).await.turns[0].id;
            let marks = json!({ "seen": { put_off.as_str().unwrap(): turn } });
            let moved = world.call(world.person(), "agents.import_marks", marks);
            assert_eq!(moved.await.unwrap()["count"], 0);
        },
    );
}

/// A Person's message may answer another of its Task (#2742, row 68): it
/// keeps which, its fact says it, and its Harness reads that one's first
/// line before it. One that names a message of another Task, or none, is
/// refused and posts nothing; so is a new Task's first message.
#[tokio::test]
async fn a_reply_names_a_message_of_its_task_and_its_harness_reads_it_first() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let person = world.person();
    let first = |view: &ThreadView| view.items[0].id;
    let (thread, view) = world.finish(None, "the plan\nits second line").await;
    let answered = first(&view);
    let (_, other) = world.finish(None, "another Task").await;
    let posted = world.facts("message.posted").await.len();
    let reply = |to: Value| json!({ "thread": thread, "text": "seats", "replies": to });
    for to in [json!(first(&other)), json!(ItemId::new())] {
        let refused = world.call(person, "agents.send", reply(to)).await;
        let refused = refused.unwrap_err();
        assert_eq!(refused.code, Code::Invalid, "{refused:?}");
        assert_eq!(
            refused.message,
            "A reply answers a message of the same Task."
        );
    }
    let new = json!({ "harness": world.harness, "text": "seats", "replies": answered });
    let refused = world.call(person, "agents.send", new).await.unwrap_err();
    assert_eq!(refused.code, Code::Invalid, "{refused:?}");
    assert_eq!(world.facts("message.posted").await.len(), posted);

    let sent = world
        .call(person, "agents.send", reply(json!(answered)))
        .await;
    let sent = sent.unwrap();
    let view = world
        .until(&thread, |v| {
            state(v, &sent["turn"]) == Some(TurnState::Done)
        })
        .await;
    let item = (view.items.iter())
        .find(|item| json!(item.id) == sent["item"])
        .unwrap();
    let Body::Message { replies, .. } = &item.body else {
        panic!("a message: {item:?}");
    };
    assert_eq!(*replies, Some(answered));
    let facts = world.facts("message.posted").await;
    assert_eq!(facts.last().unwrap().payload["replies"], json!(answered));
    let read = last_reply(&view);
    assert!(read.contains("In reply to:\n> the plan\n\nseats"), "{read}");

    // A fork's copy answers the copy of what it answered: forked at a
    // later turn whose reply the fake Harness names.
    let (_, later) = world.finish(Some(&thread), "remember seats").await;
    let at = later.turns.last().unwrap().id;
    let forked = world.call(person, "agents.fork", json!({ "turn": at }));
    let fork = world.thread(&forked.await.unwrap()["thread"]).await;
    let copy = |said: &str| {
        let found = fork
            .items
            .iter()
            .find(|item| matches!(&item.body, Body::Message { text, .. } if text == said));
        found.unwrap_or_else(|| panic!("{said}: {:?}", fork.items))
    };
    let Body::Message { replies, .. } = &copy("seats").body else {
        unreachable!()
    };
    assert_eq!(*replies, Some(copy("the plan\nits second line").id));
}

/// A word of a newer window that this engine does not know, as `replies`
/// is to an engine from before it, is passed over: the message is sent,
/// and nothing of it is lost but that word (#2742, row 68).
#[tokio::test]
async fn a_send_with_a_word_this_engine_does_not_know_is_sent() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (thread, _) = world.finish(None, "hello").await;
    let newer = json!({ "thread": thread, "text": "still here", "a_newer_word": "x" });
    let sent = world
        .call(world.person(), "agents.send", newer)
        .await
        .unwrap();
    let view = world
        .until(&thread, |v| {
            state(v, &sent["turn"]) == Some(TurnState::Done)
        })
        .await;
    assert!(
        texts(&view)
            .iter()
            .any(|text| text == "message: still here"),
        "{view:?}"
    );
}

/// A Person's reaction to a message is a field of it, which `item.reacted`
/// says, and it starts no turn: the next turn's Agent reads it once, and
/// one taken back says nothing. Only a Person reacts, with one of the six
/// (#2742, rows 68 and 81).
#[tokio::test]
async fn a_reaction_starts_no_turn_and_the_next_turn_reads_it_once() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let person = world.person();
    let (thread, view) = world.finish(None, "the plan\nits second line").await;
    let reply = (view.items.iter().rev())
        .find(|item| item.author != person && matches!(item.body, Body::Message { .. }))
        .unwrap()
        .id;
    let react = |emoji: &str, on: bool| json!({ "thread": thread, "item": reply, "emoji": emoji, "on": on });
    for (emoji, on) in [("👍", true), ("🎉", true), ("🎉", false)] {
        world
            .call(person, "agents.react", react(emoji, on))
            .await
            .unwrap();
    }
    // An Agent answers in words, and a seventh is no reaction.
    let agent = Participant::Agent(world.listed(&thread).await.agent);
    let refused = world.call(agent, "agents.react", react("👍", true)).await;
    let refused = refused.unwrap_err();
    assert_eq!(refused.code, Code::Forbidden, "{refused:?}");
    assert_eq!(
        refused.message,
        "A reaction is a Person's gesture; an Agent answers in words."
    );
    let refused = world.call(person, "agents.react", react("🦄", true)).await;
    assert_eq!(refused.unwrap_err().code, Code::Invalid);

    let now = world.thread(&thread).await;
    assert_eq!(
        now.turns.len(),
        view.turns.len(),
        "a reaction starts no turn"
    );
    let item = now.items.iter().find(|item| item.id == reply).unwrap();
    let Body::Message { reactions, .. } = &item.body else {
        panic!("a message: {item:?}");
    };
    let set: Vec<_> = (reactions.iter())
        .map(|one| (one.by, one.emoji.as_str()))
        .collect();
    assert_eq!(set, [(person, "👍")]);
    let facts = world.facts("item.reacted").await;
    assert_eq!(facts.len(), 3);
    assert_eq!(
        facts[0].payload,
        json!({ "item": reply, "emoji": "👍", "on": true })
    );

    // The next turn reads it, and the one after it not again.
    let (_, view) = world.finish(Some(&thread), "go on").await;
    let read = last_reply(&view);
    let said = "since you last read their reactions. It is no request:\n\
                - 👍 to: You said: the plan\n\ngo on";
    assert!(read.contains(said), "{read}");
    let (_, view) = world.finish(Some(&thread), "and then").await;
    let read = last_reply(&view);
    assert!(!read.contains("reacted"), "{read}");
}

fn posted_in(view: &ThreadView, item: ItemId) -> Option<Posted> {
    let found = view.items.iter().find(|i| i.id == item).unwrap();
    match &found.body {
        Body::Question { posted, .. } => posted.clone(),
        _ => unreachable!(),
    }
}

/// The Person's answer to a Question on a page goes there as their
/// comment when they ask (#4297): its words are the question and the
/// answer, and nothing else of the Task; what `pulls` says of it the
/// Question keeps, and one that did not go goes again. A Question with no
/// page has nothing to post on, and a skipped one posts nothing.
#[tokio::test]
async fn an_answer_posted_on_its_page_says_the_question_and_the_answer_alone() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (task, view) = world.finish(None, "remember SECRET-TITLE").await;
    let agent = agent_of(&view);
    let page = "https://github.com/o/r/pull/8";
    let asked = async |on: Option<&str>| {
        let choices =
            json!([{ "name": "One list", "note": "SECRET-NOTE" }, { "name": "Two lists" }]);
        let ask = json!({ "title": "Merge the lists?", "about": "SECRET-ABOUT", "choices": choices, "on": on });
        let before = own_asked(&world.thread(&task).await).map(|(item, ..)| item);
        world.call(agent, "agents.ask", ask).await.unwrap();
        let view = (world.until(&task, |v| own_asked(v).map(|(item, ..)| item) != before)).await;
        own_asked(&view).unwrap().0
    };
    let answer = |item: ItemId, values: Value, post: bool| {
        let answer = json!({ "item": item, "choice": "accept", "values": values, "post": post });
        world.call(world.person(), "agents.answer", answer)
    };
    let postings = async || world.events_of(&task, "question.posting").await;
    let posted = async |item: ItemId| posted_in(&world.thread(&task).await, item);

    // No page: nothing to post on, and the answer is not taken either.
    let item = asked(None).await;
    let refused = answer(item, json!({ "answer": "1" }), true)
        .await
        .unwrap_err();
    assert!(
        refused.message.contains("no page to post on"),
        "{refused:?}"
    );
    answer(item, json!({ "answer": "1" }), false).await.unwrap();

    // Chosen, with the Person's own words: the question and the answer,
    // the Agent's words as plain text and the Person's as written.
    let item = asked(Some(page)).await;
    // Before, pulls says its page is private: the Question keeps it.
    let read = json!({ "kind": "page.read", "item": item, "private": true, "thread": task });
    world.call(world.person(), "pulls.say", read).await.unwrap();
    let private_in = |view: &ThreadView| {
        let found = view.items.iter().find(|i| i.id == item).unwrap();
        matches!(
            found.body,
            Body::Question {
                private: Some(true),
                ..
            }
        )
    };
    world.until(&task, private_in).await;
    let values = json!({ "answer": "1", "answer_custom": "Keep two till the phone lands." });
    answer(item, values, true).await.unwrap();
    let said = postings().await;
    let first = said[0]["attempt"].as_str().unwrap();
    assert_eq!(
        said,
        [json!({
            "item": item,
            "attempt": first,
            "page": page,
            "words": "**Merge the lists\\?**\nOne list\\. Keep two till the phone lands.\n\n<sub>Answered in Banda.</sub>",
        })]
    );
    assert!(!said[0].to_string().contains("SECRET"), "{said:?}");
    assert_eq!(
        posted(item).await,
        Some(Posted::Posting {
            attempt: Some(first.to_owned())
        })
    );

    // pulls says it did not go: kept, and it goes again on the Person's word.
    let unposted = json!({ "kind": "answer.unposted", "item": item,
        "why": "No sign-in.", "thread": task, "attempt": first, "uncertain": false });
    world
        .call(world.person(), "pulls.say", unposted)
        .await
        .unwrap();
    let not = Some(Posted::NotPosted {
        why: "No sign-in.".to_owned(),
        attempt: Some(first.to_owned()),
        uncertain: Some(false),
    });
    world.until(&task, |v| posted_in(v, item) == not).await;
    // The window offers it again only to the one who answered, its
    // reader (#4366); an Agent reads the Task as no one.
    let view = world.thread(&task).await;
    let found = view.items.iter().find(|i| i.id == item).unwrap();
    let Body::Question { answered_by, .. } = found.body else {
        panic!("{found:?}")
    };
    assert_eq!(answered_by, view.reader.map(Participant::Person));
    let read = json!({ "thread": task });
    let agents = world.call(agent, "agents.task", read).await.unwrap();
    assert_eq!(agents.get("reader"), None);
    let again = json!({ "item": item });
    (world
        .call(world.person(), "agents.post", again.clone())
        .await)
        .unwrap();
    let all = postings().await;
    assert_eq!(all.len(), 2);
    let second = all[1]["attempt"].as_str().unwrap();
    assert_ne!(first, second);
    assert_eq!(
        posted(item).await,
        Some(Posted::Posting {
            attempt: Some(second.to_owned())
        })
    );
    let url = "https://github.com/o/r/pull/8#issuecomment-1";
    let done = json!({ "kind": "answer.posted", "item": item, "url": url,
        "thread": task, "attempt": second });
    world.call(world.person(), "pulls.say", done).await.unwrap();
    let done = Some(Posted::Posted {
        url: url.to_owned(),
    });
    world.until(&task, |v| posted_in(v, item) == done).await;
    let twice = world.call(world.person(), "agents.post", again).await;
    assert!(twice.unwrap_err().message.contains("is posted"));

    // Skipped: nothing goes.
    let item = asked(Some(page)).await;
    let skip = json!({ "item": item, "choice": "decline", "post": true });
    world
        .call(world.person(), "agents.answer", skip)
        .await
        .unwrap();
    assert_eq!(postings().await.len(), 2);
    assert_eq!(posted(item).await, None);
}

/// A Question whose answer the Person has just asked to post. Set it
/// up from facts so a test can put an older record in place before
/// the first view the Pane will replay changes from (ADR 0014).
async fn posting_answer(world: &World) -> (Value, ItemId) {
    let mut facts = world
        .kernel
        .project(world.project)
        .await
        .unwrap()
        .subscribe();
    let task = world.send(None, "remember the decision").await["task"].clone();
    tokio::time::timeout(Duration::from_secs(60), async {
        while facts.recv().await.unwrap().kind != "turn.ended" {}
    })
    .await
    .unwrap();
    let ask = json!({
        "task": task, "title": "Ship?", "about": "The release",
        "choices": [{"name": "Yes"}, {"name": "Wait"}],
        "on": "https://github.com/o/r/issues/8",
    });
    world.call(world.person(), "agents.ask", ask).await.unwrap();
    let asked = world.events_of(&task, "question.asked").await;
    let item: ItemId = serde_json::from_value(asked[0]["item"].clone()).unwrap();
    let answer = json!({"item": item, "choice": "accept", "values": {"answer":"1"}, "post": true});
    world
        .call(world.person(), "agents.answer", answer)
        .await
        .unwrap();
    (task, item)
}

/// Two Windows and an older CLI all go through the same command (#4397).
#[tokio::test]
async fn only_the_author_can_retry_the_uncertain_post_they_saw_once() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (task, item) = posting_answer(&world).await;
    let who = world.person();
    let attempts = async || world.events_of(&task, "question.posting").await;
    let first = attempts().await[0]["attempt"].clone();
    assert!(first.is_string());
    let old = json!({"item":item});
    let card = json!({"item":item,"attempt":first});
    let retry = |params| world.call(who, "agents.post", params);
    for params in [old.clone(), card.clone()] {
        assert_eq!(retry(params).await.unwrap_err().code, Code::Conflict);
    }
    let lost = async |attempt: &Value| {
        let data = json!({
            "kind": "answer.unposted", "item": item, "thread": task,
            "attempt": attempt, "uncertain": true, "why": "GitHub took too long.",
        });
        world.call(who, "pulls.say", data).await.unwrap();
        let expected = Posted::NotPosted {
            why: "GitHub took too long.".into(),
            attempt: Some(attempt.as_str().unwrap().to_owned()),
            uncertain: Some(true),
        };
        world
            .until(&task, |v| posted_in(v, item).as_ref() == Some(&expected))
            .await;
    };
    lost(&first).await;
    let update = retry(old.clone()).await.unwrap_err();
    assert!(update.message.contains("already be on GitHub") && update.message.contains("Update"));
    assert!(
        world
            .call(
                Participant::Person(PersonId::new()),
                "agents.post",
                card.clone()
            )
            .await
            .is_err()
    );
    let (a, b) = tokio::join!(retry(card.clone()), retry(card.clone()));
    assert_ne!(a.is_ok(), b.is_ok());
    let requests = attempts().await;
    assert_eq!(requests.len(), 2);
    let second = requests[1]["attempt"].clone();
    assert_ne!(first, second);
    // Neither a late success nor an old result without an ID can win.
    for attempt in [first.clone(), Value::Null] {
        let done = json!({"kind":"answer.posted","item":item,"thread":task,
            "attempt":attempt,"url":"https://github.com/o/r/issues/8#stale"});
        world.call(who, "pulls.say", done).await.unwrap();
    }
    lost(&second).await;
    assert!(
        retry(card)
            .await
            .unwrap_err()
            .message
            .contains("newer attempt")
    );
    assert_eq!(retry(old).await.unwrap_err().code, Code::Conflict);
    assert_eq!(attempts().await.len(), 2);
    retry(json!({"item":item,"attempt":second})).await.unwrap();
    let requests = attempts().await;
    assert_eq!(requests.len(), 3);
    assert_eq!(requests[0]["words"], requests[2]["words"]);
    assert_eq!(world.events_of(&task, "question.answered").await.len(), 1);
}

/// A pre-upgrade failure kept only a reason. A current client can name
/// it, while a client that never showed the warning cannot send again.
#[tokio::test]
async fn an_old_failure_keeps_its_reason_and_needs_an_explicit_retry() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (task, item) = posting_answer(&world).await;
    let who = world.person();
    let (sql, _) = store_in(root.path(), world.project);
    let older = json!({"state":"not_posted","why":"GitHub took too long to answer."});
    let as_answered_by = |person: Participant| {
        let n = sql
            .execute(
                "UPDATE agents_items SET body = json_set(body,
                    '$.posted',json(?2),'$.answered_by',json(?3)) WHERE id=?1",
                rusqlite::params![
                    item.to_string(),
                    older.to_string(),
                    json!(person).to_string()
                ],
            )
            .unwrap();
        assert_eq!(n, 1);
    };
    as_answered_by(Participant::Person(PersonId::new()));
    let old = json!({"item":item});
    let retry = |params| world.call(who, "agents.post", params);
    let refused = retry(old.clone()).await.unwrap_err();
    assert_eq!(refused.code, Code::Forbidden);
    assert!(refused.message.contains("one who answered"));
    as_answered_by(who);
    assert!(
        retry(old)
            .await
            .unwrap_err()
            .message
            .contains("Update Banda")
    );
    let post = json!(posted_in(&world.thread(&task).await, item));
    assert_eq!(post["why"], older["why"]);
    assert_ne!(post["uncertain"], false);
    assert!(post["attempt"].is_string());
    retry(json!({"item":item,"attempt":post["attempt"]}))
        .await
        .unwrap();
    assert!(matches!(
        posted_in(&world.thread(&task).await, item),
        Some(Posted::Posting { attempt: Some(_) })
    ));
    assert_eq!(world.events_of(&task, "question.posting").await.len(), 2);
}

/// The outcome of a post started before the upgrade carries no attempt.
/// If keeping it fails, a later fact must not advance the cursor past it.
#[tokio::test]
async fn an_interrupted_legacy_post_survives_a_failed_question_write() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (task, item) = posting_answer(&world).await;
    let (sql, _) = store_in(root.path(), world.project);
    sql.execute(
        "UPDATE agents_items SET body = json_remove(body, '$.posted.attempt') WHERE id = ?1",
        [item.to_string()],
    )
    .unwrap();
    assert_eq!(
        posted_in(&world.thread(&task).await, item),
        Some(Posted::Posting { attempt: None })
    );
    sql.execute_batch(
        "CREATE TRIGGER fail_outcome BEFORE UPDATE OF body ON agents_items
         WHEN json_extract(NEW.body, '$.posted.state') = 'not_posted'
         BEGIN SELECT RAISE(ABORT, 'no space'); END;",
    )
    .unwrap();
    let outcome = json!({
        "kind": "answer.unposted", "item": item, "thread": task,
        "why": "Interrupted", "uncertain": true,
    });
    let next = json!({"kind": "page.read", "item": item, "thread": task, "private": true});
    for fact in [outcome, next] {
        world.call(world.person(), "pulls.say", fact).await.unwrap();
    }
    tokio::time::sleep(Duration::from_millis(150)).await;
    assert!(world.events_of(&task, "question.private").await.is_empty());
    sql.execute_batch("DROP TRIGGER fail_outcome").unwrap();
    world
        .until(&task, |view| {
            matches!(
                posted_in(view, item),
                Some(Posted::NotPosted {
                    attempt: Some(_),
                    uncertain: Some(true),
                    ..
                })
            )
        })
        .await;
    assert_eq!(world.events_of(&task, "question.posted").await.len(), 1);
    assert_eq!(world.events_of(&task, "question.posting").await.len(), 1);
}
