//! The machine's tabs (ADR 0132): what the tools do with no window open,
//! through a driver of the test's own, `driver.mjs`, which speaks the
//! driver's lines on the Node on PATH and has no Chromium. The last test in
//! `driver.rs` runs the real driver on a real Chromium, by hand.

mod control;
mod driver;
mod files;
mod rules;
mod tabs;
mod watch;

use super::{agent, answer, ask, open_with, project, window};
use banda_browser::chromium::{Chromium, Pin};
use banda_browser::{Browser, Driving, Handed, PointerShape, Question, WatchEnd, Watched};
use banda_kernel::{
    AgentId, Caller, Code, CommandId, Kernel, Participant, PersonId, ProjectId, Refusal, Stream,
};
use banda_system::host::Node;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// A fact by its kind's string, at version 1, as a fake part writes
/// another part's: a test's own declaration ([`banda_kernel::Declared`]).
struct Raw<'a>(&'a str, &'a Value);

impl banda_kernel::Declared for Raw<'_> {
    fn declared(self) -> Result<(String, u32, Value), banda_kernel::Error> {
        Ok((self.0.to_owned(), 1, self.1.clone()))
    }
}

/// The Chromium the tests' driver is started for: it runs none.
const CHROMIUM: &str = "/the/test/s/chrome-headless-shell";

const NO_TAB: &str = "There is no tab 100001: browser_tabs lists them.";

/// The Node on PATH, which runs the tests' driver.
fn node() -> Node {
    let path = banda_system::host::path();
    Node {
        program: banda_system::host::find("node", &path).expect("node is on PATH"),
        electron: false,
    }
}

/// A machine with no window: its kernel, a Project in it, and the folder
/// its driver is in.
struct Machine {
    root: tempfile::TempDir,
    owner: PersonId,
    kernel: Arc<Kernel>,
    project: ProjectId,
}

impl Machine {
    async fn new() -> Machine {
        Self::on(node()).await
    }

    async fn on(node: Node) -> Machine {
        let root = tempfile::tempdir().unwrap();
        let counted = root.path().join("tabs-given");
        Self::counting(root, node, counted).await
    }

    /// One whose count of the tabs' ids is kept in `counted`: another
    /// machine's, as the same machine's engine started again.
    async fn counting(root: tempfile::TempDir, node: Node, counted: PathBuf) -> Machine {
        let browser = Self::browser(root.path(), node, counted);
        Self::with(root, browser).await
    }

    /// The browser of a machine in `root`, driven by the tests' driver.
    fn browser(root: &Path, node: Node, counted: PathBuf) -> Browser {
        let driver = root.join("driver");
        std::fs::create_dir_all(&driver).unwrap();
        std::fs::write(
            driver.join("browser-driver.mjs"),
            include_str!("driver.mjs"),
        )
        .unwrap();
        Browser::new()
            .chromium(Chromium::at(CHROMIUM.into()))
            .driven_by(Some(node), vec![root.join("none"), driver])
            .counts_in(counted)
            .gives_in(root.join("given"))
            .config_in(root.join("config"))
    }

    /// A machine with one who had it before its owner, and stands as
    /// `role` now. A module of the machine's has it keep its store, where
    /// its members are.
    async fn with_a(role: &str) -> (Machine, PersonId) {
        let root = tempfile::tempdir().unwrap();
        let (owner, viewer) = (PersonId::new(), PersonId::new());
        let open = |owner: PersonId, browser: Browser| {
            Kernel::builder(
                root.path().join("projects"),
                root.path().join("data"),
                owner,
            )
            .machine(root.path().join("machine"))
            .module(Room)
            .module(browser)
            .open()
        };
        drop(open(viewer, Browser::new()).await.unwrap());
        let lock = root.path().join("machine/project.lock");
        for _ in 0..500 {
            if std::fs::File::open(&lock).is_ok_and(|file| file.try_lock().is_ok()) {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
        let browser = Self::browser(root.path(), node(), root.path().join("tabs-given"));
        let kernel = open(owner, browser).await.unwrap();
        let project = project(&kernel, owner, "Work").await;
        let machine = Machine {
            root,
            owner,
            kernel,
            project,
        };
        machine.stands(viewer, role).await;
        (machine, viewer)
    }

    /// `person` stands as `role` from now on, as the owner says.
    async fn stands(&self, person: PersonId, role: &str) {
        let role = json!({ "person": person, "role": role });
        let by = Participant::Person(self.owner);
        let call = (self.kernel).call(by, "members.role", None, Some(CommandId::new()), role);
        call.await.unwrap();
    }

    async fn with(root: tempfile::TempDir, browser: Browser) -> Machine {
        let owner = PersonId::new();
        let (kernel, project) = open_with(root.path(), owner, browser).await;
        Machine {
            root,
            owner,
            kernel,
            project,
        }
    }

    /// An Agent of the Project calls `method`.
    async fn call(&self, method: &str, params: Value) -> Result<Value, Refusal> {
        self.call_in(self.project, method, params).await
    }

    /// An Agent of `project` calls `method`.
    async fn call_in(
        &self,
        project: ProjectId,
        method: &str,
        params: Value,
    ) -> Result<Value, Refusal> {
        (self.kernel)
            .call(agent(project), method, None, None, params)
            .await
    }

    /// What `method` says, as a text.
    async fn said(&self, method: &str, params: Value) -> String {
        let said = self.call(method, params).await.unwrap();
        said.as_str().unwrap().to_owned()
    }

    /// A new machine's tab at `url`, by its id.
    async fn open(&self, url: &str) -> u64 {
        let said = self.said("browser.open", json!({ "url": url })).await;
        let id = said.strip_prefix("Opened tab ").unwrap();
        id.split_once('.').unwrap().0.parse().unwrap()
    }

    /// A new machine's tab at `url`, on `site`, which the Person lets
    /// Agents use while it opens, and says nothing of after.
    async fn open_allowed(&self, url: &str, site: &str) -> u64 {
        let file = self.root.path().join("config/browser.toml");
        let was = std::fs::read_to_string(&file).ok();
        let kept = was.clone().unwrap_or_default();
        self.settings(&format!("{kept}\n[agents.sites]\n\"{site}\" = \"allow\"\n"));
        let tab = self.open(url).await;
        match was {
            Some(was) => self.settings(&was),
            None => std::fs::remove_file(file).unwrap(),
        }
        tab
    }

    /// What the machine's `browser.toml` says from now on.
    fn settings(&self, text: &str) {
        let config = self.root.path().join("config");
        std::fs::create_dir_all(&config).unwrap();
        std::fs::write(config.join("browser.toml"), text).unwrap();
    }

    /// Each line the driver heard, and how each driver was started.
    fn heard(&self) -> Vec<Value> {
        let heard = self.root.path().join("driver/heard.jsonl");
        let Ok(heard) = std::fs::read_to_string(heard) else {
            return Vec::new();
        };
        (heard.lines())
            .map(|line| serde_json::from_str(line).unwrap())
            .collect()
    }

    /// The params of the request of `method` the driver heard cancelled
    /// last, once it heard one.
    async fn cancelled(&self, method: &str) -> Value {
        for _ in 0..200 {
            let mut heard = self.heard().into_iter().rev();
            if let Some(mut line) = heard.find(|line| line["cancelled"]["method"] == method) {
                return line["cancelled"]["params"].take();
            }
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
        panic!("the driver heard no {method} cancelled");
    }

    /// The methods the driver was asked, in order.
    fn asked(&self) -> Vec<String> {
        (self.heard().iter())
            .filter_map(|line| Some(line["method"].as_str()?.to_owned()))
            .collect()
    }
}

fn refused(answer: Result<Value, Refusal>, code: Code, message: &str) {
    let refused = answer.unwrap_err();
    assert_eq!((refused.code, refused.message.as_str()), (code, message));
}

/// The Tasks' App, as the browser hears it: `said { kind, thread, … }`
/// writes its fact of that kind about the Thread, as its
/// `question.answered` when the Person answers a Question.
struct Tasks(banda_browser::Laying);

#[async_trait::async_trait]
impl banda_kernel::Module for Tasks {
    fn name(&self) -> &'static str {
        "agents"
    }

    fn migrations(&self) -> &'static [&'static str] {
        &[]
    }

    fn right(&self, _: &str) -> Option<banda_kernel::Right> {
        Some(banda_kernel::Right::Write)
    }

    fn kind(&self, method: &str) -> Option<banda_kernel::Kind> {
        Some(match method {
            "preview_visual" => banda_kernel::Kind::Call,
            _ => banda_kernel::Kind::Command,
        })
    }

    async fn call(
        &self,
        call: banda_kernel::Call,
        method: &str,
        said: Value,
    ) -> Result<Value, Refusal> {
        if method == "preview_visual" {
            return (self.0)(
                "lay_out",
                said,
                std::time::Duration::from_secs(10),
                Some(call),
            )
            .await;
        }
        let by = call.participant();
        call.command(move |tx| {
            let (kind, thread) = (said["kind"].as_str().unwrap(), said["thread"].as_str());
            tx.say(Raw(kind, &said), thread, by)?;
            Ok(())
        })
        .await?;
        Ok(Value::Null)
    }
}

/// A machine whose Agents work in Threads: with the Tasks' App to hear,
/// and a writer of its `browser.toml`, which puts each key it is given
/// on a line of the file.
async fn with_tasks() -> Machine {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let kernel = tasks_kernel(root.path(), owner).await;
    let project = project(&kernel, owner, "Work").await;
    Machine {
        root,
        owner,
        kernel,
        project,
    }
}

/// The kernel of [`with_tasks`] in `root`, started, or started again.
async fn tasks_kernel(root: &Path, owner: PersonId) -> Arc<Kernel> {
    tasks_with(root, owner, Chromium::at(CHROMIUM.into())).await
}

/// [`tasks_kernel`], its machine's tabs in `chromium`.
async fn tasks_with(root: &Path, owner: PersonId, chromium: Arc<Chromium>) -> Arc<Kernel> {
    let driver = root.join("driver");
    std::fs::create_dir_all(&driver).unwrap();
    let program = driver.join("browser-driver.mjs");
    std::fs::write(program, include_str!("driver.mjs")).unwrap();
    let config = root.join("config");
    std::fs::create_dir_all(&config).unwrap();
    let file = config.join("browser.toml");
    let write = move |key: &str, value: &str| {
        let was = std::fs::read_to_string(&file).unwrap_or_default();
        let now = format!("{key} = \"{value}\"\n{was}");
        std::fs::write(&file, now).map_err(|error| error.to_string())
    };
    let browser = Browser::new()
        .chromium(chromium)
        .driven_by(Some(node()), vec![driver])
        .config_in(config)
        .written_by(Arc::new(write));
    Kernel::builder(root.join("projects"), root.join("data"), owner)
        .module(Tasks(browser.laying()))
        .module(browser)
        .open()
        .await
        .unwrap()
}

impl Machine {
    /// The Agent `by`, in the session of its Thread `thread`, reads `tab`.
    async fn reads(&self, by: AgentId, thread: uuid::Uuid, tab: u64) -> Result<Value, Refusal> {
        let caller = Caller::agent(by, self.project).in_thread(thread);
        let read = json!({ "tab": tab });
        (self
            .kernel
            .call(caller, "browser.snapshot", None, None, read))
        .await
    }

    /// The browser's facts of `kind`, the first first.
    async fn facts(&self, kind: &str) -> Vec<banda_kernel::Event> {
        let person = Participant::Person(self.owner);
        let log = self.kernel.follow(person, self.project).await.unwrap();
        let filter = banda_kernel::EventFilter {
            module: Some("browser".to_owned()),
            subject: None,
            kinds: Some(vec![kind.to_owned()]),
        };
        log.events_after(0, filter, 100).await.unwrap()
    }

    /// The Tasks' App says `kind` of the Question `item` in `thread`, as
    /// the Person answers it with `choice`, or as it closes.
    async fn says(&self, kind: &str, thread: uuid::Uuid, item: &Value, choice: Option<&str>) {
        let said = json!({ "kind": kind, "thread": thread, "item": item, "choice": choice });
        let person = Participant::Person(self.owner);
        let command = Some(banda_kernel::CommandId::new());
        (self.kernel)
            .call(person, "agents.said", Some(self.project), command, said)
            .await
            .unwrap();
    }

    /// Waits until the browser said `browser.heard` `count` times, and
    /// gives the last.
    async fn heard_answers(&self, count: usize) -> banda_kernel::Event {
        for _ in 0..500 {
            let mut heard = self.facts("browser.heard").await;
            if heard.len() >= count {
                assert_eq!(heard.len(), count);
                return heard.pop().unwrap();
            }
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
        panic!("the browser never said it heard answer {count}");
    }

    /// The Questions taken back, once there are `count`.
    async fn unasked(&self, count: usize) -> Vec<banda_kernel::Event> {
        for _ in 0..500 {
            let unasked = self.facts("browser.unasked").await;
            if unasked.len() >= count {
                return unasked;
            }
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
        panic!("no Question was taken back");
    }
}

/// The machine's engine started again over the same folders and log.
async fn started_again(machine: Machine) -> Machine {
    started_again_with(machine, Chromium::at(CHROMIUM.into())).await
}

/// [`started_again`], its machine's tabs in `chromium`.
async fn started_again_with(machine: Machine, chromium: Arc<Chromium>) -> Machine {
    let Machine {
        root,
        owner,
        kernel,
        project,
    } = machine;
    drop(kernel);
    // The kernel before holds the Project's lock until its tasks ended:
    // one started sooner leaves the Project closed.
    let mut tries = 0;
    let kernel = loop {
        let kernel = tasks_with(root.path(), owner, chromium.clone()).await;
        let person = Participant::Person(owner);
        if kernel.follow(person, project).await.is_ok() {
            break kernel;
        }
        tries += 1;
        assert!(tries < 500, "the Project never opened again");
        drop(kernel);
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    };
    Machine {
        root,
        owner,
        kernel,
        project,
    }
}

#[cfg(target_os = "linux")]
impl Machine {
    /// The Agent `by`, in the session of its Thread `thread`, opens a tab.
    async fn opens(&self, by: AgentId, thread: uuid::Uuid) -> Result<Value, Refusal> {
        let caller = Caller::agent(by, self.project).in_thread(thread);
        (self
            .kernel
            .call(caller, "browser.open", None, None, json!({})))
        .await
    }

    async fn previews(&self, by: AgentId, thread: uuid::Uuid) -> Result<Value, Refusal> {
        let caller = Caller::agent(by, self.project).in_thread(thread);
        self.kernel
            .call(
                caller,
                "agents.preview_visual",
                None,
                None,
                json!({"html":"<p>Hi</p>", "width":400}),
            )
            .await
    }

    /// The Person asks `method` of the browser's setup.
    async fn setup(&self, method: &str) -> Value {
        let person = Participant::Person(self.owner);
        (self.kernel)
            .call(person, method, Some(self.project), None, json!({}))
            .await
            .unwrap()
    }
}

impl Machine {
    /// The Person calls `method` in the Project.
    async fn person(&self, method: &str, params: Value) -> Result<Value, Refusal> {
        let person = Participant::Person(self.owner);
        (self.kernel)
            .call(person, method, Some(self.project), None, params)
            .await
    }

    /// `caller` sends a piece of a file of their device to a tab.
    async fn put_file(&self, caller: Caller, params: Value) -> Result<Value, Refusal> {
        self.command(caller, "browser.put_file", params).await
    }

    /// `caller` calls `method` as a command, which leaves a receipt.
    async fn command(&self, caller: Caller, method: &str, params: Value) -> Result<Value, Refusal> {
        let (project, command) = (Some(self.project), Some(CommandId::new()));
        (self.kernel)
            .call(caller, method, project, command, params)
            .await
    }

    /// The Agent `by` of the Project calls `method`.
    async fn by(&self, by: AgentId, method: &str, params: Value) -> Result<Value, Refusal> {
        let caller = Caller::agent(by, self.project);
        self.kernel.call(caller, method, None, None, params).await
    }

    /// The folder its Project works in.
    async fn folder(&self) -> PathBuf {
        let caller = Participant::Person(self.owner);
        let listed = (self.kernel)
            .call(caller, "projects.list", None, None, Value::Null)
            .await
            .unwrap();
        listed[0]["folder"].as_str().unwrap().into()
    }

    /// The Agent `by` opens a machine's tab, by its id.
    async fn opened_by(&self, by: AgentId) -> u64 {
        let open = json!({ "url": "http://localhost/" });
        let said = self.by(by, "browser.open", open).await.unwrap();
        let id = said.as_str().unwrap().strip_prefix("Opened tab ").unwrap();
        id.split_once('.').unwrap().0.parse().unwrap()
    }

    /// The id of the watch the driver was last asked for.
    fn watch_id(&self) -> u32 {
        let heard = self.heard();
        let began = heard.iter().rfind(|line| line["method"] == "watch");
        began.unwrap()["params"]["watch"].as_u64().unwrap() as u32
    }
}

/// A module of the machine's, which does nothing: with it the machine
/// keeps its own store.
struct Room;

#[async_trait::async_trait]
impl banda_kernel::Module for Room {
    fn name(&self) -> &'static str {
        "room"
    }

    fn scope(&self) -> banda_kernel::Scope {
        banda_kernel::Scope::Machine
    }

    fn migrations(&self) -> &'static [&'static str] {
        &["CREATE TABLE room_here (id INTEGER PRIMARY KEY)"]
    }

    fn right(&self, _: &str) -> Option<banda_kernel::Right> {
        None
    }

    fn kind(&self, _: &str) -> Option<banda_kernel::Kind> {
        None
    }

    async fn call(&self, _: banda_kernel::Call, _: &str, _: Value) -> Result<Value, Refusal> {
        Err(Refusal::not_found("Nothing is here."))
    }
}

/// A phone's Pane, as it watches.
fn phone(tab: u64) -> Value {
    json!({ "tab": tab, "width": 390, "height": 844, "scale": 3, "phone": true })
}

impl Machine {
    /// The Person watches `tab` from a phone.
    async fn watch(&self, tab: u64) -> Result<Stream, Refusal> {
        self.watch_in(self.project, tab).await
    }

    /// The Person watches `tab` as of `project`.
    async fn watch_in(&self, project: ProjectId, tab: u64) -> Result<Stream, Refusal> {
        let person = Participant::Person(self.owner);
        (self.kernel)
            .stream(person, "browser.watch", Some(project), phone(tab))
            .await
    }

    /// The Person's Pane drew `frame` of `watch` of `tab`.
    async fn drew(&self, tab: u64, watch: u32, frame: u32) -> Result<Value, Refusal> {
        let person = Participant::Person(self.owner);
        let seen = json!({ "tab": tab, "watch": watch, "frame": frame });
        (self.kernel)
            .call(person, "browser.watched", Some(self.project), None, seen)
            .await
    }

    /// Waits until the driver was asked `method` `times` times.
    async fn asked_times(&self, method: &str, times: usize) {
        for _ in 0..500 {
            if self.asked().iter().filter(|asked| *asked == method).count() == times {
                return;
            }
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
        panic!(
            "the driver was not asked {method} {times} times: {:?}",
            self.asked()
        );
    }
}

/// What `stream` says next, within 10 s.
async fn next(stream: &mut Stream) -> Value {
    let within = std::time::Duration::from_secs(10);
    let said = tokio::time::timeout(within, stream.recv()).await;
    said.expect("the stream said nothing for 10 s").unwrap()
}

/// What `watch` says next, or none once it ended.
async fn told(watch: &mut Stream) -> Option<Watched> {
    let within = std::time::Duration::from_secs(10);
    let said = tokio::time::timeout(within, watch.recv()).await;
    said.expect("the watch said nothing for 10 s")
        .map(|said| serde_json::from_value(said).unwrap())
}

/// Who drives a tab and who waits in it, as a watch says them with no
/// site asked for.
fn waits(driver: Option<Driving>, stopped: Option<AgentId>, handed: Option<Handed>) -> Watched {
    Watched::State {
        driver,
        asks: None,
        question: None,
        stopped: stopped.map(|agent| agent.to_string()),
        handed,
        dialog: None,
        chooser: None,
        watch: None,
        given: Vec::new(),
    }
}

fn page(url: &str) -> Watched {
    Watched::Page {
        url: url.to_owned(),
        title: "Page".to_owned(),
        back: None,
        forward: None,
        failed: None,
    }
}

impl Machine {
    /// The Person follows the machine's tabs of `project`.
    async fn follow_in(&self, project: ProjectId) -> Stream {
        self.follow_as(project, Value::Null).await
    }

    /// The Person follows the machine's tabs of `project`, asked `how`.
    async fn follow_as(&self, project: ProjectId, how: Value) -> Stream {
        let person = Participant::Person(self.owner);
        (self.kernel)
            .stream(person, "browser.following", Some(project), how)
            .await
            .unwrap()
    }

    /// The Person follows the Project's machine tabs.
    async fn follow(&self) -> Stream {
        self.follow_in(self.project).await
    }
}

/// The list `following` says next.
async fn listed(following: &mut Stream) -> Value {
    let within = std::time::Duration::from_secs(10);
    let said = tokio::time::timeout(within, following.recv()).await;
    said.expect("no list was said for 10 s").expect("it ended")
}

/// Nothing more is said to `following`: a list is said only when it
/// differs from the last.
async fn quiet(following: &mut Stream) {
    let within = std::time::Duration::from_millis(300);
    let said = tokio::time::timeout(within, following.recv()).await;
    assert!(said.is_err(), "a list was said again: {said:?}");
}

/// A machine's tab at `url` that the Agent `by` drives, at `step`, and
/// is in now, as a list says it to the Person; `more` is who waits there.
fn followed(tab: u64, url: &str, by: AgentId, step: &str, more: Value) -> Value {
    let mut seen = json!({
        "id": tab, "url": url, "title": "Page", "driven": false, "lent": false,
        "place": "machine", "driving": { "agent": by, "step": step }, "here": true,
    });
    for (key, value) in more.as_object().into_iter().flatten() {
        seen[key] = value.clone();
    }
    seen
}

/// `caller` reads the lent tab 7, at `url` as the window says, and is
/// refused: its Task asks the Person for the site.
async fn read_lent(
    kernel: &Arc<Kernel>,
    owner: PersonId,
    hear: &mut Stream,
    caller: &Caller,
    url: &str,
) {
    let reading = {
        let (kernel, caller) = (kernel.clone(), caller.clone());
        tokio::spawn(async move {
            let one = json!({ "tab": 7 });
            (kernel.call(caller, "browser.snapshot", None, None, one)).await
        })
    };
    let asked = hear.recv().await.unwrap();
    assert_eq!(asked["method"], "browser.where");
    answer(kernel, owner, &asked, json!({ "url": url })).await;
    assert_eq!(reading.await.unwrap().unwrap_err().code, Code::Forbidden);
}

/// The lists `following` says, until one is `wanted`, which it gives.
async fn until_listed(following: &mut Stream, wanted: &Value) -> Value {
    let mut seen = Vec::new();
    loop {
        let within = std::time::Duration::from_secs(10);
        let said = tokio::time::timeout(within, following.recv()).await;
        let Ok(Some(list)) = said else {
            panic!("{wanted} was never listed, but {seen:?}");
        };
        if list == *wanted {
            return list;
        }
        seen.push(list);
    }
}

/// A click of the left button at a place, as a Pane sends it.
fn click() -> Value {
    let pointer = |what: &str, button: &str, buttons: u8| json!({ "kind": "pointer", "what": what, "x": 10.5, "y": 20, "button": button, "buttons": buttons, "count": 1, "mods": 0 });
    json!([pointer("down", "left", 1), pointer("up", "left", 0)])
}
