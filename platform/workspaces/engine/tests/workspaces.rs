//! The workspaces module through the kernel, as a window and the CLI use
//! it: in this machine's scope, its arrangement read at the log's position
//! and each change said in one event.

use banda_kernel::{
    AgentId, Answer, Call, Caller, Code, CommandId, Copier, DeviceId, Environment, Kernel, Kind,
    Lost, Made, Module, Participant, PersonId, ProjectCopy, ProjectId, Refusal, Right, Scope,
};
use banda_workspaces::model::{ColumnId, PaneId, Seed, WorkspaceId};
use banda_workspaces::tiling::{Flow, Opens, Rule, Tiling};
use banda_workspaces::{AgentPane, Workspaces, shows_only};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use uuid::Uuid;

/// A fact by its kind's string, at version 1, as a fake part writes
/// another part's: a test's own declaration ([`banda_kernel::Declared`]).
struct Raw<'a>(&'a str, &'a Value);

impl banda_kernel::Declared for Raw<'_> {
    fn declared(self) -> Result<(String, u32, Value), banda_kernel::Error> {
        Ok((self.0.to_owned(), 1, self.1.clone()))
    }
}

/// A Thread's Pane as an Agent opens it here: on one Thread, by its ID.
/// The agents' own rule is in its crate, with its tests.
fn one_thread(args: &Value) -> Result<(), Refusal> {
    shows_only(args, &["thread"]).map_err(|refused| Refusal {
        message: format!("{} Call `send`.", refused.message),
        ..refused
    })?;
    let id = args.get("thread").and_then(Value::as_str);
    if id.is_some_and(|id| Uuid::parse_str(id).is_ok_and(|read| read.to_string() == id)) {
        return Ok(());
    }
    Err(Refusal::invalid("A Thread's Pane shows one Thread."))
}

/// Files as an Agent opens it here: on a folder, with a row of it to
/// pick. The files' own rule is in its crate; where the folder is, the
/// workspaces hold, which these tests ask.
fn a_folder(args: &Value) -> Result<(), Refusal> {
    shows_only(args, &["dir", "selected"])?;
    let named = |row: &str| {
        let mut parts = Path::new(row).components();
        parts.all(|part| matches!(part, std::path::Component::Normal(_)))
    };
    let row = args.get("selected").and_then(Value::as_str);
    if args.get("dir").is_some_and(Value::is_string) && row.is_none_or(named) {
        return Ok(());
    }
    Err(Refusal::invalid("Files shows a folder of your Project."))
}

/// A browser's Pane as an Agent opens it here: at a web address. The
/// browser's own rule is in its crate, with its tests.
fn a_web_address(args: &Value) -> Result<(), Refusal> {
    shows_only(args, &["url"])?;
    let url = args.get("url").and_then(Value::as_str);
    if url.is_some_and(|url| url.starts_with("https://")) {
        return Ok(());
    }
    Err(Refusal::invalid("A browser opens at a web address."))
}

/// A browser's Pane as an Agent of `project` sees it here: the tabs that
/// name the Project, and an address alone whole.
fn own_tabs(args: &Value, project: ProjectId) -> Value {
    let Some(tabs) = args.get("tabs").and_then(Value::as_array) else {
        return args.clone();
    };
    let own = tabs.iter().filter(|tab| tab["agents"] == json!(project));
    json!({ "tabs": own.collect::<Vec<_>>() })
}

/// The devices, as much of them as the workspaces hear: `id_changed` says
/// in the machine's log that the device it names is known by another ID
/// `now`, any other command that it was removed. The module itself is in
/// its crate, with its tests.
struct Devices;

#[async_trait::async_trait]
impl Module for Devices {
    fn name(&self) -> &'static str {
        "network"
    }

    fn scope(&self) -> Scope {
        Scope::Machine
    }

    fn migrations(&self) -> &'static [&'static str] {
        &[]
    }

    fn right(&self, _: &str) -> Option<Right> {
        Some(Right::Manage)
    }

    fn kind(&self, _: &str) -> Option<Kind> {
        Some(Kind::Command)
    }

    async fn call(&self, call: Call, method: &str, params: Value) -> Result<Value, Refusal> {
        let by = call.participant();
        let (kind, said) = match method {
            "id_changed" => ("id_changed", json!({ "now": params["now"] })),
            _ => ("removed", Value::Null),
        };
        call.command(move |tx| {
            tx.say(Raw(kind, &said), params["device"].as_str(), by)?;
            Ok(Value::Null)
        })
        .await
    }
}

/// What the workspaces say of where each Pane stands (P1-8).
const STOOD: [&str; 2] = ["pane.shown", "pane.left"];

struct Machine {
    kernel: Arc<Kernel>,
    owner: PersonId,
}

impl Machine {
    async fn open(root: &Path, owner: PersonId) -> Machine {
        Machine::with(root, owner, Workspaces::new()).await
    }

    /// A machine whose Flow is the row (ADR 0110, decision 5).
    async fn in_the_row(root: &Path, owner: PersonId) -> Machine {
        Machine::ruled(root, owner, Flow::Row, &[]).await
    }

    /// A machine whose `tiling.toml` says this Flow and these rules, each a
    /// kind's width and where it opens (ADR 0127, decision 4).
    async fn ruled(
        root: &Path,
        owner: PersonId,
        flow: Flow,
        rules: &[(&str, Option<&str>, Option<Opens>)],
    ) -> Machine {
        let rules: BTreeMap<String, Rule> = (rules.iter())
            .map(|(kind, width, opens)| {
                let rule = Rule {
                    width: width.map(str::to_owned),
                    opens: *opens,
                    ..Rule::default()
                };
                ((*kind).to_owned(), rule)
            })
            .collect();
        let tiling = Tiling {
            flow,
            rules,
            ..Tiling::default()
        };
        Machine::with(
            root,
            owner,
            Workspaces::new().tiling(move || tiling.clone()),
        )
        .await
    }

    async fn with(root: &Path, owner: PersonId, workspaces: Workspaces) -> Machine {
        // As the engine builds it, from the window parts (ADR 0065,
        // decision 7).
        let workspaces = workspaces
            .grouped_kinds(["agents.task"])
            .home_kinds(["agents.task"])
            // As this build's window parts say: no browser for another
            // machine's Project yet.
            .elsewhere_kinds(["agents.task", "git.diff", "files.file"])
            // As the engine hands them, from each App: here each kind's
            // rule is the tests' own, as plain as it holds what they ask.
            .agent_panes([
                AgentPane {
                    opens: one_thread,
                    ..AgentPane::shows("agents.task")
                },
                AgentPane {
                    takes_copy: true,
                    ..AgentPane::shows("git.diff")
                },
                AgentPane {
                    file: Some("path"),
                    ..AgentPane::shows("files.file")
                },
                AgentPane {
                    opens: a_folder,
                    folder: Some(("dir", "selected")),
                    takes_copy: true,
                    ..AgentPane::shows("files.tree")
                },
                AgentPane {
                    opens: a_web_address,
                    seen: Some(own_tabs),
                    ..AgentPane::shows("browser.browser")
                },
            ]);
        let kernel = Kernel::builder(root.join("projects"), root.join("data"), owner)
            .machine(root.join("state/machine"))
            .module(workspaces)
            .module(Devices)
            .copier(Folders)
            .open()
            .await
            .unwrap();
        Machine { kernel, owner }
    }

    /// Ends the machine and waits until nothing holds its Projects: the
    /// kernel lets go of a Project's lock a moment after it is dropped,
    /// and one opened over the same folder before that is refused.
    async fn close(self, root: &Path) {
        drop(self);
        let projects = std::fs::read_dir(root.join("data/projects"));
        // The machine's own scope holds a lock of its own, as each Project.
        let locks: Vec<_> = (projects.into_iter().flatten().flatten())
            .map(|entry| entry.path().join("project.lock"))
            .chain([root.join("state/machine/project.lock")])
            .collect();
        for _ in 0..500 {
            let held = |lock: &std::path::PathBuf| {
                std::fs::File::open(lock).is_ok_and(|file| file.try_lock().is_err())
            };
            if !locks.iter().any(held) {
                return;
            }
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
        panic!("a Project was never let go");
    }

    async fn command(&self, method: &str, params: Value) -> Result<Value, Refusal> {
        self.command_as(CommandId::new(), method, params).await
    }

    /// A command the Person sends under the ID `command`.
    async fn command_as(
        &self,
        command: CommandId,
        method: &str,
        params: Value,
    ) -> Result<Value, Refusal> {
        let answer = self.answer(command, method, params);
        answer.await.map(|answer| answer.value)
    }

    /// As `command_as`, with where the kernel says the command stands in
    /// the log: the event it wrote, none when it wrote none.
    async fn answer(
        &self,
        command: CommandId,
        method: &str,
        params: Value,
    ) -> Result<Answer, Refusal> {
        let person = Participant::Person(self.owner);
        self.answer_from(command, person, method, params).await
    }

    /// A command by an Agent whose pass is for `project`.
    async fn agent(
        &self,
        agent: AgentId,
        project: ProjectId,
        method: &str,
        params: Value,
    ) -> Result<Value, Refusal> {
        self.agent_as(CommandId::new(), agent, project, method, params)
            .await
    }

    /// As `agent`, under the ID `command`.
    async fn agent_as(
        &self,
        command: CommandId,
        agent: AgentId,
        project: ProjectId,
        method: &str,
        params: Value,
    ) -> Result<Value, Refusal> {
        let answer = self.agent_answer(command, agent, project, method, params);
        answer.await.map(|answer| answer.value)
    }

    /// As `agent_as`, with where the kernel says the command stands in the
    /// log, as `answer`.
    async fn agent_answer(
        &self,
        command: CommandId,
        agent: AgentId,
        project: ProjectId,
        method: &str,
        params: Value,
    ) -> Result<Answer, Refusal> {
        let caller = Caller::agent(agent, project);
        self.answer_from(command, caller, method, params).await
    }

    /// A command `caller` sends under the ID `command`, with where the
    /// kernel says it stands in the log, as `answer`.
    async fn answer_from(
        &self,
        command: CommandId,
        caller: impl Into<Caller>,
        method: &str,
        params: Value,
    ) -> Result<Answer, Refusal> {
        self.kernel
            .answer(caller, method, None, Some(command), params)
            .await
    }

    /// The arrangement, once the last event said it, as a Pane opened.
    async fn opened(&self) -> Value {
        let list = self.list().await;
        let (kind, said) = self.events().await.pop().unwrap();
        assert_eq!(kind, "opened");
        assert_eq!(said["workspaces"], list["workspaces"]);
        list
    }

    async fn project(&self, name: &str) -> ProjectId {
        let made = self.command("projects.create", json!({ "name": name }));
        serde_json::from_value(made.await.unwrap()["id"].clone()).unwrap()
    }

    /// The folder of `project`, its links followed.
    async fn folder(&self, project: ProjectId) -> PathBuf {
        let listed = self.command("projects.list", json!({})).await.unwrap();
        let mut listed = listed.as_array().unwrap().iter();
        let one = listed.find(|one| one["id"] == json!(project));
        dunce::canonicalize(one.unwrap()["folder"].as_str().unwrap()).unwrap()
    }

    async fn list(&self) -> Value {
        let person = Participant::Person(self.owner);
        let arranged = self
            .kernel
            .call(person, "workspaces.list", None, None, json!({}));
        arranged.await.unwrap()
    }

    /// The module's own facts in the machine's log, which holds the
    /// kernel's of the Projects too.
    async fn events(&self) -> Vec<(String, Value)> {
        // Where each Pane stands is said beside the changes, for what
        // lets go of what a Pane shows (P1-8): no change of its own.
        let said = self.said().await.into_iter();
        said.filter(|(kind, _)| !STOOD.contains(&kind.as_str()))
            .collect()
    }

    /// As `events`, with where each Pane stands.
    async fn said(&self) -> Vec<(String, Value)> {
        let machine = self.kernel.machine().unwrap();
        let person = Participant::Person(self.owner);
        let log = self.kernel.follow(person, machine).await.unwrap();
        let events = log.events_after(0, Default::default(), 100).await.unwrap();
        (events.into_iter())
            .filter(|e| e.module == "workspaces")
            .map(|e| (e.kind, e.payload))
            .collect()
    }
}

/// An Agent's pass for `project`, made for the session of `thread`, as
/// `banda mcp` carries it (ADR 0083, decision 2).
fn agent_in(agent: AgentId, project: ProjectId, thread: Uuid) -> Caller {
    Caller::agent(agent, project).in_thread(thread)
}

/// The answer to a command that changed nothing: it said nothing, so the
/// kernel gives it no place in the log (#880).
fn unplaced(value: Value) -> Answer {
    Answer { value, at: None }
}

/// Every Pane of `workspaces`, as `list` and `panes` say them, from the top
/// down and from the left.
fn panes(workspaces: &Value) -> Vec<Value> {
    let workspaces = workspaces.as_array().unwrap().iter();
    let columns = workspaces.flat_map(|w| w["columns"].as_array().unwrap());
    let panes = columns.flat_map(|c| c["panes"].as_array().unwrap());
    panes.cloned().collect()
}

#[tokio::test]
async fn the_arrangement_is_kept_said_in_events_and_survives_a_restart() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let machine = Machine::open(root.path(), owner).await;
    let project = ProjectId::new();

    // It starts as one empty workspace, whose ID holds from the first read.
    let first = machine.list().await;
    assert_eq!(first["workspaces"].as_array().unwrap().len(), 1);
    assert_eq!(machine.list().await["workspaces"], first["workspaces"]);
    let bottom = first["workspaces"][0]["id"].clone();

    let pane = json!({ "project": project, "kind": "browser.browser", "args": { "url": "a" } });
    let open = |pane| machine.answer(CommandId::new(), "workspaces.open", pane);
    let Answer { value: opened, at } = open(pane.clone()).await.unwrap();
    assert_eq!(opened["new"], true);
    // Shown already: it is named, and nothing changes or is said.
    let same = json!({ "pane": opened["pane"], "new": false });
    assert_eq!(open(pane).await.unwrap(), unplaced(same));

    let arranged = machine.list().await;
    let workspaces = arranged["workspaces"].as_array().unwrap();
    assert_eq!(workspaces.len(), 2);
    assert_eq!(workspaces[0]["id"], bottom);
    let shown = &workspaces[0]["columns"][0]["panes"][0];
    assert_eq!(shown["id"], opened["pane"]);
    assert_eq!(shown["kind"], "browser.browser");

    // New args say only those; a column's width says the whole again.
    let args = json!({ "pane": opened["pane"], "args": { "url": "b" } });
    machine
        .command("workspaces.update", args.clone())
        .await
        .unwrap();
    machine
        .command("workspaces.update", args.clone())
        .await
        .unwrap();
    let column = workspaces[0]["columns"][0]["id"].clone();
    let size = json!({ "column": column, "width": "1/2" });
    machine.command("workspaces.size", size).await.unwrap();
    let events = machine.events().await;
    let kinds: Vec<&str> = events.iter().map(|(kind, _)| kind.as_str()).collect();
    assert_eq!(kinds, ["opened", "updated", "sized"]);
    // A change is answered where its event stands, so a window draws it
    // first: the last of its command's, after the Pane's standing (P1-8)
    // and the kernel's own fact of the machine's first member (ADR 0179).
    assert_eq!(at, Some(3));
    assert_eq!(events[0].1["workspaces"], arranged["workspaces"]);
    assert_eq!(events[1].1, args);
    let now = machine.list().await;
    assert_eq!(events[2].1["workspaces"], now["workspaces"]);
    assert_eq!(now["workspaces"][0]["columns"][0]["width"], "1/2");
    // What the Pane said it shows says only that, once. It is the
    // Pane's, beside its kind and args; `panes` says none, as what an
    // Agent sees of a Pane is its kind's to say.
    let said = json!({ "title": "Banda", "detail": "banda.so" });
    let named = json!({ "pane": opened["pane"], "named": said });
    for _ in 0..2 {
        let name = machine.command("workspaces.name_pane", named.clone());
        name.await.unwrap();
    }
    let events = machine.events().await;
    assert_eq!(events.len(), 4);
    assert_eq!(events[3], ("named".to_owned(), named));
    let now = machine.list().await;
    assert_eq!(panes(&now["workspaces"])[0]["named"], said);
    let seen = machine
        .command("workspaces.panes", json!({}))
        .await
        .unwrap();
    assert_eq!(panes(&seen)[0].get("named"), None);

    // A wrong one is refused, and changes nothing.
    let gone = json!({ "pane": PaneId::new() });
    let refused = machine.command("workspaces.close", gone).await.unwrap_err();
    assert_eq!(refused.code, Code::NotFound);

    machine.close(root.path()).await;
    let machine = Machine::open(root.path(), owner).await;
    assert_eq!(machine.list().await["workspaces"], now["workspaces"]);
}

#[tokio::test]
async fn a_windows_arrangement_is_taken_once() {
    let root = tempfile::tempdir().unwrap();
    let machine = Machine::open(root.path(), PersonId::new()).await;
    let workspace = WorkspaceId::new();
    let window = json!({ "workspaces": [{
        "id": workspace,
        "columns": [{ "id": ColumnId::new(), "width": "1/2", "panes": [
            { "id": PaneId::new(), "project": ProjectId::new(), "kind": "agents.tasks", "args": {} }
        ] }]
    }] });
    machine
        .command("workspaces.take", window.clone())
        .await
        .unwrap();
    let arranged = machine.list().await;
    assert_eq!(arranged["workspaces"][0]["id"], json!(workspace));
    assert_eq!(arranged["workspaces"][0]["columns"][0]["width"], "1/2");
    assert_eq!(arranged["workspaces"].as_array().unwrap().len(), 2);

    let twice = machine
        .command("workspaces.take", window)
        .await
        .unwrap_err();
    assert_eq!(twice.code, Code::Conflict);
    assert_eq!(machine.list().await, arranged);
}

/// A Files Pane opened or changed with no folder shows its Project's
/// own, as the window opens one: a call from the CLI leaves no Pane with
/// nothing to show (#3203). A folder that is no path is refused.
#[tokio::test]
async fn a_pane_of_a_folder_with_none_named_shows_its_project_s() {
    let root = tempfile::tempdir().unwrap();
    let machine = Machine::open(root.path(), PersonId::new()).await;
    let project = ProjectId::new();
    let pane_of = |workspaces: &Value, id: &Value| -> Value {
        let mut all = panes(workspaces).into_iter();
        all.find(|pane| pane["id"] == *id).unwrap()
    };
    let shows = json!({ "project": project, "kind": "files.tree", "args": {} });
    let opened = machine.command("workspaces.open", shows).await.unwrap();
    let shown = pane_of(&machine.list().await["workspaces"], &opened["pane"]);
    assert_eq!(shown["args"], json!({ "dir": "" }));

    let update = json!({ "pane": opened["pane"], "args": { "recent": true } });
    machine.command("workspaces.update", update).await.unwrap();
    let shown = pane_of(&machine.list().await["workspaces"], &opened["pane"]);
    assert_eq!(shown["args"], json!({ "dir": "", "recent": true }));

    let shows = json!({ "project": project, "kind": "files.tree", "args": { "dir": 7 } });
    let refused = machine.command("workspaces.open", shows).await.unwrap_err();
    assert_eq!(refused.code, Code::Invalid);
    // A kind that shows no folder keeps its args as they came.
    let shows = json!({ "project": project, "kind": "agents.tasks", "args": {} });
    let opened = machine.command("workspaces.open", shows).await.unwrap();
    let shown = pane_of(&machine.list().await["workspaces"], &opened["pane"]);
    assert_eq!(shown["args"], json!({}));
}

#[tokio::test]
async fn an_agent_arranges_its_own_projects_panes_and_sees_the_others_when_let() {
    let root = tempfile::tempdir().unwrap();
    let machine = Machine::open(root.path(), PersonId::new()).await;
    let (work, home) = (machine.project("Work").await, machine.project("Home").await);
    let page = |project, url| json!({ "project": project, "kind": "browser.browser", "args": { "url": url } });
    let theirs = machine
        .command("workspaces.open", page(home, "secret"))
        .await
        .unwrap();
    let person = machine
        .command("workspaces.open", page(work, "mine"))
        .await
        .unwrap();
    let agent = AgentId::new();
    let as_agent = |method: &'static str, params| machine.agent(agent, work, method, params);

    // Behind the wall, it sees its own Project's Panes only, with their args.
    let seen = as_agent("workspaces.panes", json!({})).await.unwrap();
    let only = panes(&seen);
    assert_eq!(only.len(), 1);
    assert_eq!(only[0]["args"]["url"], "mine");
    assert_eq!(only[0]["yours"], false);
    // Nothing beside another Project's Pane while the wall stands.
    let beside = |pane: &Value| json!({ "pane": pane, "side": "right" });
    let thread = json!({ "thread": uuid::Uuid::now_v7() });
    let hidden = as_agent(
        "workspaces.open_pane",
        json!({ "kind": "agents.task", "args": thread, "beside": beside(&theirs["pane"]) }),
    );
    assert_eq!(hidden.await.unwrap_err().code, Code::NotFound);
    // Any other method of the machine stays past the wall.
    let list = as_agent("workspaces.list", json!({})).await;
    assert_eq!(list.unwrap_err().code, Code::Forbidden);
    // A terminal runs as the Person: an Agent opens none.
    let terminal = json!({ "kind": "terminal.terminal", "args": {} });
    let refused = as_agent("workspaces.open_pane", terminal).await;
    assert_eq!(refused.unwrap_err().code, Code::Forbidden);
    // A browser opens at a web address, never at the Person's files, and
    // its tabs are the Person's to give.
    for (args, code) in [
        (json!({ "url": "file:///etc/passwd" }), Code::Invalid),
        (json!({}), Code::Invalid),
        (json!({ "tabs": [], "shown": 0 }), Code::Forbidden),
        (
            json!({ "url": "https://a.test", "tabs": [] }),
            Code::Forbidden,
        ),
    ] {
        let browser = json!({ "kind": "browser.browser", "args": args });
        let refused = as_agent("workspaces.open_pane", browser).await;
        assert_eq!(refused.unwrap_err().code, code);
    }
    // A Person arranges with their own methods.
    let by_person = machine.command(
        "workspaces.open_pane",
        json!({ "kind": "agents.task", "args": {} }),
    );
    assert_eq!(by_person.await.unwrap_err().code, Code::Invalid);

    // The Person lets the Project see the others: their outline, no args.
    let let_see = json!({ "project": work, "sees_others": true });
    machine.command("projects.update", let_see).await.unwrap();
    let all = panes(&as_agent("workspaces.panes", json!({})).await.unwrap());
    let home_pane = all.iter().find(|p| p["id"] == theirs["pane"]).unwrap();
    assert_eq!(home_pane["kind"], "browser.browser");
    assert!(
        home_pane.get("args").is_none(),
        "no Project is told another's args"
    );

    // It opens its Thread beside the other Project's Pane, in its own Project.
    let opened = as_agent(
        "workspaces.open_pane",
        json!({ "kind": "agents.task", "args": thread, "beside": beside(&theirs["pane"]) }),
    )
    .await
    .unwrap();
    assert_eq!(opened["new"], true);
    let arranged = machine.list().await;
    let kept = arranged.to_string();
    assert!(
        kept.contains(&agent.to_string()),
        "the engine keeps who opened it"
    );
    let mine = panes(&as_agent("workspaces.panes", json!({})).await.unwrap());
    let mine = mine.iter().find(|p| p["id"] == opened["pane"]).unwrap();
    assert_eq!(
        (mine["project"].clone(), mine["yours"].clone()),
        (json!(work), json!(true))
    );

    // It moves and closes what it opened, and nothing else.
    let moving = |pane: &Value| json!({ "pane": pane, "beside": beside(&person["pane"]) });
    as_agent("workspaces.move_own", moving(&opened["pane"]))
        .await
        .unwrap();
    let not_its = as_agent(
        "workspaces.move_own",
        json!({ "pane": person["pane"], "beside": beside(&opened["pane"]) }),
    );
    assert_eq!(not_its.await.unwrap_err().code, Code::Forbidden);
    let other = as_agent("workspaces.close_own", json!({ "pane": theirs["pane"] }));
    assert_eq!(other.await.unwrap_err().code, Code::Forbidden);
    let another = machine.agent(
        AgentId::new(),
        work,
        "workspaces.close_own",
        json!({ "pane": opened["pane"] }),
    );
    assert_eq!(another.await.unwrap_err().code, Code::Forbidden);
    as_agent("workspaces.close_own", json!({ "pane": opened["pane"] }))
        .await
        .unwrap();
    assert_eq!(
        panes(&as_agent("workspaces.panes", json!({})).await.unwrap()).len(),
        2
    );
}

#[tokio::test]
async fn an_agent_opens_a_threads_pane_by_its_id_alone_and_the_person_with_every_arg() {
    let root = tempfile::tempdir().unwrap();
    let machine = Machine::open(root.path(), PersonId::new()).await;
    let (work, home) = (machine.project("Work").await, machine.project("Home").await);
    let agent = AgentId::new();
    let thread = uuid::Uuid::now_v7().to_string();
    let as_agent = |method: &'static str, params| machine.agent(agent, work, method, params);
    let open = |args: Value| {
        let open = json!({ "kind": "agents.task", "args": args });
        as_agent("workspaces.open_pane", open)
    };
    // As `open`, with where the kernel says it stands in the log.
    let named_again = |args: Value| {
        let open = json!({ "kind": "agents.task", "args": args });
        let method = "workspaces.open_pane";
        machine.agent_answer(CommandId::new(), agent, work, method, open)
    };
    let pane_of = |workspaces: &Value, id: &Value| -> Value {
        let mut all = panes(workspaces).into_iter();
        all.find(|pane| pane["id"] == *id).unwrap()
    };

    // The words a new Thread's Pane sends first, and every other arg the
    // window keeps beside the ID, are the Person's: refused, in words that
    // point the Agent to `send`.
    for args in [
        json!({ "thread": null, "ask": "Commit and push" }),
        json!({ "thread": thread, "ask": "Commit and push" }),
        json!({ "thread": null, "harness": "fake" }),
        json!({ "thread": thread, "scratch": home }),
        json!({ "thread": thread, "harness": "fake", "title": "Fix the build" }),
    ] {
        let refused = open(args.clone()).await.unwrap_err();
        assert_eq!(refused.code, Code::Forbidden, "{args}");
        assert!(refused.message.contains("`send`"), "{}", refused.message);
    }
    // It names one Thread, by its ID as `threads` lists it, so one Thread
    // is one Pane.
    for args in [
        json!({}),
        json!({ "thread": null }),
        json!({ "thread": "t" }),
        json!({ "thread": thread.to_uppercase() }),
        json!({ "thread": thread.replace('-', "") }),
        json!({ "thread": format!("urn:uuid:{thread}") }),
        json!("t"),
    ] {
        let refused = open(args.clone()).await.unwrap_err();
        assert_eq!(refused.code, Code::Invalid, "{args}");
    }
    let none = machine.list().await;
    assert_eq!(
        none["workspaces"][0]["columns"],
        json!([]),
        "nothing opened"
    );

    // One Thread, by its ID alone, it opens in its own Project.
    let opened = open(json!({ "thread": thread })).await.unwrap();
    assert_eq!(opened["new"], true);
    let shown = pane_of(&machine.list().await["workspaces"], &opened["pane"]);
    assert_eq!(shown["project"], json!(work));
    assert_eq!(shown["args"], json!({ "thread": thread }));
    // The window keeps the Thread's title and Harness beside its ID; the
    // same ID names that Pane, which stays where it is.
    let named = json!({ "thread": thread, "harness": "fake", "title": "Fix the build" });
    let update = json!({ "pane": opened["pane"], "args": named });
    machine.command("workspaces.update", update).await.unwrap();
    let again = named_again(json!({ "thread": thread })).await.unwrap();
    let same = json!({ "pane": opened["pane"], "new": false });
    assert_eq!(again, unplaced(same));

    // The Person's Pane on a Thread is the one its ID names, and stays the
    // Person's to move and close.
    let other = uuid::Uuid::now_v7().to_string();
    let theirs =
        json!({ "thread": other, "harness": "fake", "title": "Release", "details": false });
    let shows = json!({ "project": work, "kind": "agents.task", "args": theirs });
    let person = machine.command("workspaces.open", shows).await.unwrap();
    let named = named_again(json!({ "thread": other })).await.unwrap();
    let same = json!({ "pane": person["pane"], "new": false });
    assert_eq!(named, unplaced(same));
    let seen = as_agent("workspaces.panes", json!({})).await.unwrap();
    assert_eq!(pane_of(&seen, &person["pane"])["yours"], false);
    let close = as_agent("workspaces.close_own", json!({ "pane": person["pane"] }));
    assert_eq!(close.await.unwrap_err().code, Code::Forbidden);

    // The Person keeps every arg: a new Thread with the words it starts
    // with, in any Project.
    let asked = json!({ "thread": null, "harness": "fake", "title": "", "ask": "Commit and push" });
    let shows = json!({ "project": home, "kind": "agents.task", "args": asked });
    let person = machine.command("workspaces.open", shows).await.unwrap();
    assert_eq!(person["new"], true);
    let kept = pane_of(&machine.list().await["workspaces"], &person["pane"]);
    assert_eq!(
        (kept["project"].clone(), kept["args"].clone()),
        (json!(home), asked)
    );
}

#[tokio::test]
async fn a_threads_pane_an_agent_opened_keeps_no_words_to_send() {
    let root = tempfile::tempdir().unwrap();
    let machine = Machine::open(root.path(), PersonId::new()).await;
    let project = ProjectId::new();
    let thread = |by: Option<AgentId>, title: &str| {
        let args =
            json!({ "thread": null, "harness": "fake", "title": title, "ask": "Commit and push" });
        json!({ "id": PaneId::new(), "project": project, "kind": "agents.task", "args": args, "by": by })
    };
    let kept = json!({ "workspaces": [{ "id": WorkspaceId::new(), "columns": [{
        "id": ColumnId::new(),
        "panes": [thread(Some(AgentId::new()), "Its"), thread(None, "Mine")],
    }] }] });
    machine.command("workspaces.take", kept).await.unwrap();
    let asks = |list: &Value| -> Vec<(Value, Value)> {
        let all = panes(&list["workspaces"]).into_iter();
        all.map(|pane| (pane["args"]["title"].clone(), pane["args"]["ask"].clone()))
            .collect()
    };

    // Its words are the Person's alone to give, whenever the Pane was
    // kept; the Person's own stay.
    let only = [
        (json!("Its"), Value::Null),
        (json!("Mine"), json!("Commit and push")),
    ];
    assert_eq!(asks(&machine.list().await), only);
}

#[tokio::test]
async fn an_agent_opens_the_diff_and_a_file_with_the_args_that_choose_what_they_show() {
    let root = tempfile::tempdir().unwrap();
    let machine = Machine::open(root.path(), PersonId::new()).await;
    let work = machine.project("Work").await;
    let as_agent = |kind: &str, args: Value| {
        let open = json!({ "kind": kind, "args": args });
        machine.agent(AgentId::new(), work, "workspaces.open_pane", open)
    };

    // Staging, reverting and saving wait for the Person's click and typing.
    let staged = json!({ "scope": { "kind": "staged" }, "file": "src/main.rs", "view": {} });
    let at = json!({ "path": "README.md", "line": 3 });
    for (kind, args) in [("git.diff", staged), ("files.file", at)] {
        let opened = as_agent(kind, args).await.unwrap();
        assert_eq!(opened["new"], true, "{kind}");
    }
}

#[tokio::test]
async fn an_agent_sees_of_a_pane_what_its_kind_says_an_agent_of_its_project_sees() {
    let root = tempfile::tempdir().unwrap();
    let machine = Machine::open(root.path(), PersonId::new()).await;
    let (work, home) = (machine.project("Work").await, machine.project("Home").await);
    let tab = |id: &str, agents: Option<ProjectId>| {
        let mut tab = json!({ "id": id, "url": format!("https://example.com/{id}"), "title": id });
        if let Some(project) = agents {
            tab["agents"] = json!(project);
        }
        tab
    };
    let browser = |args| json!({ "project": work, "kind": "browser.browser", "args": args });
    let mixed = json!({
        "tabs": [tab("person", None), tab("a", Some(work)), tab("home", Some(home)), tab("b", Some(work))],
        "shown": 3,
    });
    machine
        .command("workspaces.open", browser(mixed.clone()))
        .await
        .unwrap();
    let address = json!({ "url": "https://example.com/opened" });
    machine
        .command("workspaces.open", browser(address.clone()))
        .await
        .unwrap();
    let args = |seen: &Value| -> Vec<Value> {
        let workspaces = seen.as_array().unwrap().iter();
        let columns = workspaces.flat_map(|w| w["columns"].as_array().unwrap().clone());
        let panes = columns.flat_map(|c| c["panes"].as_array().unwrap().clone());
        panes.map(|pane| pane["args"].clone()).collect()
    };

    // Behind the wall, a browser's args are what its kind says an Agent
    // of the Project sees: here its tabs alone, and an address whole.
    let seen = machine.agent(AgentId::new(), work, "workspaces.panes", json!({}));
    let seen = args(&seen.await.unwrap());
    let theirs = json!({ "tabs": [tab("a", Some(work)), tab("b", Some(work))] });
    assert_eq!(seen.len(), 2);
    assert!(seen.contains(&theirs), "{seen:?}");
    assert!(seen.contains(&address), "{seen:?}");
    // The Person sees every tab.
    let person = args(
        &machine
            .command("workspaces.panes", json!({}))
            .await
            .unwrap(),
    );
    assert!(person.contains(&mixed), "{person:?}");
}

#[tokio::test]
async fn the_workspaces_set_aside_stay_and_come_back_after_the_ones_there_are() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let machine = Machine::open(root.path(), owner).await;
    let project = ProjectId::new();
    let open = |url: &str| json!({ "project": project, "kind": "browser.browser", "args": { "url": url } });

    // Nothing to set aside: nothing changes or is said. The answer is
    // still `{}`, which a window takes as done, never null.
    let nothing = machine.answer(CommandId::new(), "workspaces.set_aside", json!({}));
    assert_eq!(nothing.await.unwrap(), unplaced(json!({})));
    assert_eq!(machine.list().await["aside"], Value::Null);

    machine.command("workspaces.open", open("a")).await.unwrap();
    machine.command("workspaces.open", open("b")).await.unwrap();
    let before = machine.list().await["workspaces"].clone();
    machine
        .command("workspaces.set_aside", json!({}))
        .await
        .unwrap();
    let aside = machine.list().await;
    assert_eq!(aside["aside"], json!({ "workspaces": 1, "panes": 2 }));
    let empty = aside["workspaces"].as_array().unwrap();
    assert_eq!(empty.len(), 1);
    assert!(empty[0]["columns"].as_array().unwrap().is_empty());
    // The event says the arrangement after it and what is aside.
    let (kind, said) = machine.events().await.pop().unwrap();
    assert_eq!(kind, "set_aside");
    assert_eq!(said["aside"], aside["aside"]);
    assert_eq!(said["workspaces"], aside["workspaces"]);

    // Kept across a restart.
    machine.close(root.path()).await;
    let machine = Machine::open(root.path(), owner).await;
    assert_eq!(machine.list().await["aside"]["panes"], 2);

    // Work goes on; what comes back goes after it, a Pane shown in both
    // once.
    machine.command("workspaces.open", open("c")).await.unwrap();
    machine.command("workspaces.open", open("a")).await.unwrap();
    machine
        .command("workspaces.bring_back", json!({}))
        .await
        .unwrap();
    let back = machine.list().await;
    assert_eq!(back["aside"], Value::Null);
    let urls: Vec<Value> = back["workspaces"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|w| w["columns"].as_array().unwrap().clone())
        .flat_map(|c| c["panes"].as_array().unwrap().clone())
        .map(|p| p["args"]["url"].clone())
        .collect();
    assert_eq!(urls, [json!("c"), json!("a"), json!("b")]);
    assert_eq!(back["workspaces"][1]["id"], before[0]["id"]);
    let last = back["workspaces"]
        .as_array()
        .unwrap()
        .last()
        .unwrap()
        .clone();
    assert!(last["columns"].as_array().unwrap().is_empty());
    let (kind, said) = machine.events().await.pop().unwrap();
    assert_eq!(kind, "brought_back");
    assert_eq!(said["aside"], Value::Null);
}

#[tokio::test]
async fn a_pane_opened_grouped_is_a_group_from_its_opening_only() {
    let root = tempfile::tempdir().unwrap();
    let machine = Machine::open(root.path(), PersonId::new()).await;
    let project = ProjectId::new();
    let open = json!({
        "project": project,
        "kind": "git.diff",
        "args": { "scope": { "kind": "changes" } },
        "grouped": true,
    });
    let column = |list: &Value| list["workspaces"][0]["columns"][0].clone();

    // Opened grouped, its column is a Group of its own at once.
    machine
        .command("workspaces.open", open.clone())
        .await
        .unwrap();
    let shown = column(&machine.list().await);
    assert!(shown["group"].is_string());

    // Taken out, it stays out: opened again, the one shown is only named.
    let out = json!({ "column": shown["id"], "toward": "right" });
    machine.command("workspaces.regroup", out).await.unwrap();
    machine.command("workspaces.open", open).await.unwrap();
    assert_eq!(column(&machine.list().await)["group"], Value::Null);
}

/// The seed of the command sent under `command`.
fn seed(command: CommandId) -> Seed {
    Seed::of(&command.to_string())
}

/// The column of `list`'s workspaces that shows the Pane `pane`.
fn column_of(list: &Value, pane: &Value) -> Value {
    let workspaces = list["workspaces"].as_array().unwrap().iter();
    let mut columns = workspaces.flat_map(|w| w["columns"].as_array().unwrap());
    let shows = |c: &&Value| {
        c["panes"]
            .as_array()
            .unwrap()
            .iter()
            .any(|p| p["id"] == *pane)
    };
    columns.find(shows).unwrap().clone()
}

/// The Group of the column that shows `pane`; null when it is in none.
fn group_of(list: &Value, pane: &Value) -> Value {
    column_of(list, pane)["group"].clone()
}

/// The last column of the top workspace.
fn last_column(list: &Value) -> Value {
    let columns = list["workspaces"][0]["columns"].as_array().unwrap();
    columns.last().unwrap().clone()
}

/// What an Agent opens to show `kind` with `args`, and no place.
fn showing(kind: &str, args: Value) -> Value {
    json!({ "kind": kind, "args": args })
}

/// The Diff of what changed, as an Agent asks for it.
fn changes() -> Value {
    showing("git.diff", json!({ "scope": { "kind": "changes" } }))
}

/// The Pane of `thread`, as an Agent asks for it.
fn on_thread(thread: Uuid) -> Value {
    showing("agents.task", json!({ "thread": thread }))
}

/// A Pane of `project` that the Person opens at `place`, as the row puts it.
fn placed(project: ProjectId, kind: &str, args: Value, place: Value) -> Value {
    json!({ "project": project, "kind": kind, "args": args, "place": place })
}

/// In the row, `thread`'s Pane on `project`'s workspace, which the Person
/// closes while its Agent works: the workspace stays, emptied.
async fn closed_on_its_workspace(machine: &Machine, project: ProjectId, thread: Uuid) {
    let row = json!({ "to": "project", "project": project });
    let its = placed(project, "agents.task", json!({ "thread": thread }), row);
    let shown = machine.command("workspaces.open", its).await.unwrap();
    let close = json!({ "pane": shown["pane"] });
    machine.command("workspaces.close", close).await.unwrap();
}

#[tokio::test]
async fn a_thread_opens_as_a_group_of_its_own_as_its_kind_says() {
    let root = tempfile::tempdir().unwrap();
    let machine = Machine::open(root.path(), PersonId::new()).await;
    let project = ProjectId::new();
    let thread =
        |id: &str| json!({ "project": project, "kind": "agents.task", "args": { "thread": id } });

    // `grouped` left out, as the CLI sends it: the kind says it.
    let command = CommandId::new();
    let opened = machine
        .command_as(command, "workspaces.open", thread("a"))
        .await
        .unwrap();
    let list = machine.list().await;
    assert_eq!(
        group_of(&list, &opened["pane"]),
        json!(seed(command).group())
    );
    // `false` keeps it out.
    let mut out = thread("b");
    out["grouped"] = json!(false);
    let opened = machine.command("workspaces.open", out).await.unwrap();
    assert_eq!(
        group_of(&machine.list().await, &opened["pane"]),
        Value::Null
    );
    // Another kind opens in none.
    let diff = json!({ "project": project, "kind": "git.diff", "args": { "scope": { "kind": "changes" } } });
    let opened = machine.command("workspaces.open", diff).await.unwrap();
    assert_eq!(
        group_of(&machine.list().await, &opened["pane"]),
        Value::Null
    );
}

#[tokio::test]
async fn a_thread_an_agent_opens_is_a_group_of_its_own_from_its_opening_only() {
    let root = tempfile::tempdir().unwrap();
    let machine = Machine::open(root.path(), PersonId::new()).await;
    let work = machine.project("Work").await;
    let agent = AgentId::new();
    let thread = json!({ "kind": "agents.task", "args": { "thread": uuid::Uuid::now_v7() } });
    let open_pane = |command, params| {
        machine.agent_answer(command, agent, work, "workspaces.open_pane", params)
    };

    // Its column is a Group of its own at once, and the event says so.
    let asked = CommandId::new();
    let Answer { value: opened, .. } = open_pane(asked, thread.clone()).await.unwrap();
    let list = machine.list().await;
    let column = column_of(&list, &opened["pane"]);
    assert_eq!(column["group"], json!(seed(asked).group()));
    let (kind, said) = machine.events().await.pop().unwrap();
    assert_eq!(kind, "opened");
    assert_eq!(said["workspaces"], list["workspaces"]);

    // Taken out, it stays out: asked again, the one shown is only named,
    // and nothing is said.
    let out = json!({ "column": column["id"], "toward": "right" });
    machine.command("workspaces.regroup", out).await.unwrap();
    let said = machine.events().await;
    let again = open_pane(CommandId::new(), thread).await.unwrap();
    let same = json!({ "pane": opened["pane"], "new": false });
    assert_eq!(again, unplaced(same));
    assert_eq!(
        group_of(&machine.list().await, &opened["pane"]),
        Value::Null
    );
    assert_eq!(machine.events().await, said);
}

#[tokio::test]
async fn a_thread_an_agent_puts_beside_a_pane_keeps_to_the_group_there() {
    let root = tempfile::tempdir().unwrap();
    let machine = Machine::open(root.path(), PersonId::new()).await;
    let work = machine.project("Work").await;
    let agent = AgentId::new();
    let as_agent = |params| machine.agent(agent, work, "workspaces.open_pane", params);
    let thread = |beside: Value| {
        let args = json!({ "thread": uuid::Uuid::now_v7() });
        json!({ "kind": "agents.task", "args": args, "beside": beside })
    };
    let page = json!({ "project": work, "kind": "browser.browser", "args": { "url": "a" } });
    let person = machine.command("workspaces.open", page).await.unwrap();

    // Under the Person's Pane, in its column: that column makes no Group.
    let below = json!({ "pane": person["pane"], "side": "below" });
    let opened = as_agent(thread(below)).await.unwrap();
    let list = machine.list().await;
    assert_eq!(
        column_of(&list, &opened["pane"])["id"],
        column_of(&list, &person["pane"])["id"]
    );
    assert_eq!(group_of(&list, &person["pane"]), Value::Null);

    // Between two columns of a Group, it is a member of that Group, not a
    // Group of its own.
    let first = machine
        .command(
            "workspaces.open",
            json!({ "project": work, "kind": "agents.task", "args": { "thread": "first" } }),
        )
        .await
        .unwrap();
    let deck = json!({
        "project": work,
        "kind": "git.diff",
        "args": { "scope": { "kind": "changes" } },
        "place": { "to": "group", "pane": first["pane"] },
    });
    let diff = machine.command("workspaces.open", deck).await.unwrap();
    let list = machine.list().await;
    let theirs = group_of(&list, &first["pane"]);
    assert!(theirs.is_string());
    assert_eq!(group_of(&list, &diff["pane"]), theirs);
    let right = json!({ "pane": first["pane"], "side": "right" });
    let opened = as_agent(thread(right)).await.unwrap();
    let list = machine.list().await;
    assert_eq!(group_of(&list, &opened["pane"]), theirs);
    let columns = &list["workspaces"][0]["columns"];
    let order: Vec<Value> = (columns.as_array().unwrap().iter())
        .map(|c| c["panes"][0]["id"].clone())
        .collect();
    assert_eq!(
        order[order.len() - 3..],
        [
            first["pane"].clone(),
            opened["pane"].clone(),
            diff["pane"].clone()
        ]
    );
}

#[tokio::test]
async fn another_kind_an_agent_opens_goes_where_a_pane_with_no_place_goes() {
    let root = tempfile::tempdir().unwrap();
    let machine = Machine::open(root.path(), PersonId::new()).await;
    let work = machine.project("Work").await;
    let agent = AgentId::new();
    let as_agent = |params| machine.agent(agent, work, "workspaces.open_pane", params);
    as_agent(on_thread(Uuid::now_v7())).await.unwrap();

    // The Diff, under a pass that names no Thread, as the one a Harness
    // process's shells share: last on the workspace, in no Group.
    let opened = as_agent(changes()).await.unwrap();
    let last = last_column(&machine.list().await);
    assert_eq!(last["panes"][0]["id"], opened["pane"]);
    assert_eq!(last["group"], Value::Null);
}

#[tokio::test]
async fn what_an_agent_opens_with_no_place_goes_into_its_threads_group_as_a_deck() {
    let root = tempfile::tempdir().unwrap();
    let machine = Machine::open(root.path(), PersonId::new()).await;
    let work = machine.project("Work").await;
    let thread = Uuid::now_v7();
    let agent = agent_in(AgentId::new(), work, thread);
    let open = |params| {
        machine.answer_from(
            CommandId::new(),
            agent.clone(),
            "workspaces.open_pane",
            params,
        )
    };
    // The window shows the Thread, a Group of its own, with what it keeps
    // beside its ID; the Person's page after it.
    let args = json!({ "thread": thread, "harness": "fake", "title": "Fix" });
    let shows = json!({ "project": work, "kind": "agents.task", "args": args });
    let shown = machine.command("workspaces.open", shows).await.unwrap();
    let page = json!({ "project": work, "kind": "browser.browser", "args": { "url": "a" } });
    let person = machine.command("workspaces.open", page).await.unwrap();
    let group = group_of(&machine.list().await, &shown["pane"]);
    assert!(group.is_string());

    // The Diff: a Deck right of the Thread, in its Group.
    let diff = open(changes()).await.unwrap().value;
    assert_eq!(diff["new"], true);
    let list = machine.opened().await;
    let deck = &list["workspaces"][0]["columns"][1];
    assert_eq!(deck["panes"][0]["id"], diff["pane"]);
    assert_eq!((&deck["group"], &deck["display"]), (&group, &json!("deck")));
    assert_eq!(column_of(&list, &person["pane"])["group"], Value::Null);
    // A browser goes into that Deck, last.
    let site = showing("browser.browser", json!({ "url": "https://a.test" }));
    let browser = open(site).await.unwrap().value;
    let list = machine.opened().await;
    let deck = &list["workspaces"][0]["columns"][1];
    let ids: Vec<_> = (deck["panes"].as_array().unwrap().iter())
        .map(|pane| pane["id"].clone())
        .collect();
    assert_eq!(ids, [diff["pane"].clone(), browser["pane"].clone()]);
    assert_eq!(deck["group"], group);

    // One shown already is named, and nothing moves. Only that the Agent
    // asked is said: another machine's window may show it no more, and
    // places it again by that (ADR 0120, decision 6).
    let (before, mut said) = (machine.list().await, machine.events().await);
    let again = open(changes()).await.unwrap();
    assert_eq!(again.value, json!({ "pane": diff["pane"], "new": false }));
    let after = machine.list().await;
    assert_eq!(after["workspaces"], before["workspaces"]);
    let asked = json!({ "thread": thread, "project": work, "kind": "git.diff",
        "args": { "scope": { "kind": "changes" } } });
    said.push(("pane.asked".to_owned(), asked));
    assert_eq!(machine.events().await, said);

    // A place given is followed: right of the Person's page, in no Group.
    let beside = json!({ "pane": person["pane"], "side": "right" });
    let mut file = showing("files.file", json!({ "path": "a.md" }));
    file["beside"] = beside;
    let opened = open(file).await.unwrap().value;
    let last = last_column(&machine.opened().await);
    assert_eq!(last["panes"][0]["id"], opened["pane"]);
    assert_eq!(last["group"], Value::Null);
}

/// `banda` run by an Agent opens as its Agent's, by its pass, whatever
/// `BANDA_PANE` says (ADR 0134, decisions 1 and 4). `workspaces.open`, which
/// `banda files` asks from the Pane of its terminal for a Person, stays
/// refused under an Agent's pass, so naming the Person's Pane places
/// nothing as the Person's. Under a pass it asks `open_pane`, which shows
/// Files on a folder of the pass's Project, in its Thread's Group.
#[tokio::test]
async fn banda_under_an_agents_pass_opens_nothing_as_the_person_whatever_pane_it_names() {
    let root = tempfile::tempdir().unwrap();
    let machine = Machine::open(root.path(), PersonId::new()).await;
    let (work, home) = (machine.project("Work").await, machine.project("Home").await);
    let (ours, theirs) = (machine.folder(work).await, machine.folder(home).await);
    std::fs::create_dir(ours.join("src")).unwrap();
    let terminal = json!({ "project": work, "kind": "terminal.terminal", "args": {} });
    let terminal = machine.command("workspaces.open", terminal).await.unwrap();
    let thread = Uuid::now_v7();
    let shown = json!({ "project": work, "kind": "agents.task", "args": { "thread": thread } });
    let shown = machine.command("workspaces.open", shown).await.unwrap();
    let before = machine.list().await;
    let agent = AgentId::new();
    let ask = |method: &'static str, params| {
        let caller = agent_in(agent, work, thread);
        let answer = machine.answer_from(CommandId::new(), caller, method, params);
        async { answer.await.map(|answer| answer.value) }
    };

    // The Person's door, from the Person's Pane: refused, as it was.
    let files = json!({
        "project": work, "kind": "files.tree", "args": { "dir": ours },
        "from": terminal["pane"], "via": "key",
    });
    let refused = ask("workspaces.open", files).await.unwrap_err();
    assert_eq!(refused.code, Code::Forbidden);
    assert_eq!(machine.list().await, before);

    // The Agent's door: no folder outside its Project, by its whole path,
    // by `..` or through a link, and no arg but the folder and its row.
    let outside = [
        json!({ "dir": theirs }),
        json!({ "dir": ".." }),
        json!({ "dir": "/" }),
    ];
    #[cfg(unix)]
    let outside = {
        std::os::unix::fs::symlink(&theirs, ours.join("out")).unwrap();
        let through = json!({ "dir": ours, "selected": "out/a.md" });
        outside
            .into_iter()
            .chain([json!({ "dir": "out" }), through])
    };
    for args in outside {
        let tree = showing("files.tree", args.clone());
        let refused = ask("workspaces.open_pane", tree).await.unwrap_err();
        assert_eq!(refused.code, Code::Forbidden, "{args}");
        assert!(refused.message.contains("outside"), "{}", refused.message);
    }
    for (args, code) in [
        (json!({}), Code::Invalid),
        (json!({ "dir": ours, "selected": "../Home" }), Code::Invalid),
        (json!({ "dir": ours, "selected": "/etc" }), Code::Invalid),
        (json!({ "dir": ours, "trash": true }), Code::Forbidden),
        (json!({ "dir": ours, "recent": true }), Code::Forbidden),
        (json!({ "dir": ours, "thread": thread }), Code::Forbidden),
    ] {
        let refused = ask("workspaces.open_pane", showing("files.tree", args.clone()));
        assert_eq!(refused.await.unwrap_err().code, code, "{args}");
    }
    assert_eq!(machine.list().await, before);

    // A folder of its Project, from the Project's: in its Thread's Group,
    // as its Agent's, named whole.
    let tree = showing("files.tree", json!({ "dir": "src", "selected": "a.md" }));
    let tree = ask("workspaces.open_pane", tree).await.unwrap();
    let list = machine.opened().await;
    assert_eq!(
        group_of(&list, &tree["pane"]),
        group_of(&list, &shown["pane"])
    );
    assert_ne!(
        group_of(&list, &tree["pane"]),
        group_of(&list, &terminal["pane"])
    );
    let pane = (panes(&list["workspaces"]).into_iter())
        .find(|pane| pane["id"] == tree["pane"])
        .unwrap();
    assert_eq!(pane["by"], json!(agent));
    assert_eq!(pane["project"], json!(work));
    let args = json!({ "dir": ours.join("src"), "selected": "a.md" });
    assert_eq!(pane["args"], args);
}

#[tokio::test]
async fn what_an_agent_opens_goes_beside_its_thread_on_its_workspace_and_only_its_own() {
    let root = tempfile::tempdir().unwrap();
    let machine = Machine::open(root.path(), PersonId::new()).await;
    let (work, home) = (machine.project("Work").await, machine.project("Home").await);
    let thread = Uuid::now_v7();
    let agent = agent_in(AgentId::new(), work, thread);
    let open = |params| {
        machine.answer_from(
            CommandId::new(),
            agent.clone(),
            "workspaces.open_pane",
            params,
        )
    };
    let page = json!({ "project": work, "kind": "browser.browser", "args": { "url": "a" } });
    let person = machine.command("workspaces.open", page).await.unwrap();

    // Its Thread on no workspace: where a Pane with no place goes.
    let diff = open(changes()).await.unwrap().value;
    let list = machine.opened().await;
    assert_eq!(last_column(&list)["panes"][0]["id"], diff["pane"]);
    assert_eq!(group_of(&list, &diff["pane"]), Value::Null);
    // Nor is another Project's Pane on the same ID its Thread.
    let args = json!({ "thread": thread });
    let theirs = json!({ "project": home, "kind": "agents.task", "args": args });
    let other = machine.command("workspaces.open", theirs).await.unwrap();
    let file = open(showing("files.file", json!({ "path": "a.md" })));
    let file = file.await.unwrap().value;
    let list = machine.opened().await;
    assert_eq!(last_column(&list)["panes"][0]["id"], file["pane"]);
    assert_eq!(group_of(&list, &file["pane"]), Value::Null);
    let theirs = list["workspaces"][1]["columns"].as_array().unwrap();
    assert_eq!(theirs.len(), 1);
    assert_eq!(theirs[0]["panes"][0]["id"], other["pane"]);

    // Its Thread on a workspace under the one the Project's Panes are on:
    // what it opens goes there, into its Group.
    let mine = json!({
        "project": work,
        "kind": "agents.task",
        "args": args,
        "place": { "to": "workspace", "index": 1 },
    });
    let shown = machine.command("workspaces.open", mine).await.unwrap();
    let site = showing("browser.browser", json!({ "url": "https://a.test" }));
    let browser = open(site).await.unwrap().value;
    let list = machine.opened().await;
    let below = &list["workspaces"][1]["columns"];
    assert_eq!(below[0]["panes"][0]["id"], shown["pane"]);
    assert_eq!(below[1]["panes"][0]["id"], browser["pane"]);
    let group = group_of(&list, &shown["pane"]);
    assert!(group.is_string());
    assert_eq!(group_of(&list, &browser["pane"]), group);
    assert_eq!(group_of(&list, &person["pane"]), Value::Null);
}

#[tokio::test]
async fn a_thread_an_agent_opens_starts_a_group_of_its_own_never_in_its_threads() {
    let root = tempfile::tempdir().unwrap();
    let machine = Machine::open(root.path(), PersonId::new()).await;
    let work = machine.project("Work").await;
    let thread = Uuid::now_v7();
    let agent = agent_in(AgentId::new(), work, thread);
    let open = |params| {
        machine.answer_from(
            CommandId::new(),
            agent.clone(),
            "workspaces.open_pane",
            params,
        )
    };
    let its = open(on_thread(thread)).await.unwrap().value;
    let diff = open(changes()).await.unwrap().value;
    let list = machine.list().await;
    let group = group_of(&list, &its["pane"]);
    assert_eq!(group_of(&list, &diff["pane"]), group);

    // Another Thread goes where a Pane with no place goes, a Group of its
    // own: the Group's first column, never in the Deck.
    let another = open(on_thread(Uuid::now_v7())).await.unwrap().value;
    let list = machine.opened().await;
    let columns = list["workspaces"][0]["columns"].as_array().unwrap();
    let order: Vec<_> = (columns.iter())
        .map(|column| column["panes"][0]["id"].clone())
        .collect();
    assert_eq!(
        order,
        [
            its["pane"].clone(),
            diff["pane"].clone(),
            another["pane"].clone()
        ]
    );
    let theirs = group_of(&list, &another["pane"]);
    assert!(theirs.is_string());
    assert_ne!(theirs, group);
}

#[tokio::test]
async fn what_an_agent_opens_with_its_thread_not_shown_goes_last_on_its_projects_workspace() {
    let root = tempfile::tempdir().unwrap();
    let machine = Machine::in_the_row(root.path(), PersonId::new()).await;
    let work = machine.project("Work").await;
    let thread = Uuid::now_v7();
    let agent = agent_in(AgentId::new(), work, thread);
    let open = |params| {
        machine.answer_from(
            CommandId::new(),
            agent.clone(),
            "workspaces.open_pane",
            params,
        )
    };
    closed_on_its_workspace(&machine, work, thread).await;

    // The Diff goes there, and no workspace is made for it.
    let diff = open(changes()).await.unwrap().value;
    let list = machine.opened().await;
    let workspaces = list["workspaces"].as_array().unwrap();
    assert_eq!(workspaces.len(), 2);
    assert_eq!(workspaces[0]["project"], json!(work));
    assert_eq!(last_column(&list)["panes"][0]["id"], diff["pane"]);
    // A Thread it opens too: last there, a Group of its own.
    let another = open(on_thread(Uuid::now_v7())).await.unwrap().value;
    let list = machine.opened().await;
    assert_eq!(list["workspaces"].as_array().unwrap().len(), 2);
    assert_eq!(last_column(&list)["panes"][0]["id"], another["pane"]);
    let group = group_of(&list, &another["pane"]);
    assert!(group.is_string());
    assert_ne!(group, group_of(&list, &diff["pane"]));
}

#[tokio::test]
async fn what_an_agent_opens_passes_a_free_workspace_with_its_projects_panes() {
    let root = tempfile::tempdir().unwrap();
    let machine = Machine::in_the_row(root.path(), PersonId::new()).await;
    let work = machine.project("Work").await;
    let thread = Uuid::now_v7();
    let agent = agent_in(AgentId::new(), work, thread);
    let open = |params| {
        machine.answer_from(
            CommandId::new(),
            agent.clone(),
            "workspaces.open_pane",
            params,
        )
    };
    // A Work terminal on a free workspace, and under it Work's own.
    let free = json!({ "to": "free" });
    let terminal = placed(work, "terminal.terminal", json!({}), free);
    machine.command("workspaces.open", terminal).await.unwrap();
    closed_on_its_workspace(&machine, work, thread).await;

    // The Diff goes onto Work's, not the free one above.
    let diff = open(changes()).await.unwrap().value;
    let list = machine.opened().await;
    let workspaces = list["workspaces"].as_array().unwrap();
    assert_eq!(workspaces.len(), 3);
    assert_eq!(workspaces[0]["columns"].as_array().unwrap().len(), 1);
    assert_eq!(workspaces[1]["project"], json!(work));
    assert_eq!(workspaces[1]["columns"][0]["panes"][0]["id"], diff["pane"]);
}

#[tokio::test]
async fn in_the_flow_free_what_an_agent_opens_makes_its_project_no_workspace() {
    let root = tempfile::tempdir().unwrap();
    let machine = Machine::open(root.path(), PersonId::new()).await;
    let work = machine.project("Work").await;
    let agent = agent_in(AgentId::new(), work, Uuid::now_v7());
    machine
        .answer_from(CommandId::new(), agent, "workspaces.open_pane", changes())
        .await
        .unwrap();
    let list = machine.opened().await;
    assert!(list["workspaces"][0].get("project").is_none());
}

#[tokio::test]
async fn in_the_row_a_pane_opened_with_no_place_goes_by_the_rule() {
    let root = tempfile::tempdir().unwrap();
    let machine = Machine::in_the_row(root.path(), PersonId::new()).await;
    let work = machine.project("Work").await;
    // First on its Project's workspace, in no Group.
    let open = |project, kind: &str, n, more: Value| {
        machine.command("workspaces.open", numbered(project, kind, n, more))
    };
    let pane = open(work, "a.a", 1, json!({})).await.unwrap()["pane"].clone();
    let list = machine.opened().await;
    assert_eq!(list["workspaces"][0]["project"], json!(work));
    assert!(group_of(&list, &pane).is_null());

    // A place that is named still wins: this Pane starts a free workspace.
    let free = json!({ "place": { "to": "free" } });
    let loose = open(work, "a.a", 2, free).await.unwrap()["pane"].clone();
    // From a Pane on a free workspace, right of it.
    let from = json!({ "from": loose });
    let beside = open(work, "a.a", 3, from).await.unwrap()["pane"].clone();
    let list = machine.opened().await;
    let columns = list["workspaces"][1]["columns"].as_array().unwrap();
    assert_eq!(columns.len(), 2);
    assert_eq!(columns[1]["panes"][0]["id"], beside);

    // A Project of no name, a scratch one, makes no workspace its own.
    let made = machine.command("projects.create", json!({ "scratch": true }));
    let scratch: ProjectId = serde_json::from_value(made.await.unwrap()["id"].clone()).unwrap();
    let thread = json!({ "thread": Uuid::now_v7().to_string() });
    let params = json!({ "project": scratch, "kind": "agents.task", "args": thread });
    machine.command("workspaces.open", params).await.unwrap();
    let list = machine.opened().await;
    let owners: Vec<_> = (list["workspaces"].as_array().unwrap().iter())
        .filter(|workspace| workspace.get("project") == Some(&json!(scratch)))
        .collect();
    assert!(owners.is_empty());
}

/// Each workspace's columns, each column's Panes by their args' `n`.
fn layout(list: &Value) -> Vec<Vec<Vec<u64>>> {
    let columns = |w: &Value| w["columns"].as_array().unwrap().clone();
    let numbers = |c: Value| {
        let panes = c["panes"].as_array().unwrap().iter();
        panes
            .map(|p| p["args"]["n"].as_u64().unwrap_or(0))
            .collect()
    };
    let workspaces = list["workspaces"].as_array().unwrap().iter();
    workspaces
        .map(|w| columns(w).into_iter().map(numbers).collect())
        .collect()
}

/// `workspaces.open`'s params for a Pane numbered `n`, with `more`.
fn numbered(project: ProjectId, kind: &str, n: u32, more: Value) -> Value {
    let mut params = json!({ "project": project, "kind": kind, "args": { "n": n } });
    let more = more.as_object().unwrap().clone();
    params.as_object_mut().unwrap().extend(more);
    params
}

#[tokio::test]
async fn the_window_a_program_and_an_agent_open_a_pane_by_one_rule() {
    // In the Flow free: right of the Pane in front, else on the workspace
    // on screen, else where a Pane with no place goes.
    let root = tempfile::tempdir().unwrap();
    let machine = Machine::open(root.path(), PersonId::new()).await;
    let work = machine.project("Work").await;
    let open = |n, more| machine.command("workspaces.open", numbered(work, "a.a", n, more));
    let one = open(1, json!({})).await.unwrap()["pane"].clone();
    open(2, json!({})).await.unwrap();
    // The window, from the Pane in front.
    open(3, json!({ "from": one })).await.unwrap();
    // The window, with none in front, on the workspace on screen.
    let bottom = machine.list().await["workspaces"][1]["id"].clone();
    open(4, json!({ "on": bottom })).await.unwrap();
    // A program, `banda files`, and an Agent whose Thread is not shown.
    open(5, json!({})).await.unwrap();
    let agent = agent_in(AgentId::new(), work, Uuid::now_v7());
    let asked = showing("files.file", json!({ "n": 6 }));
    machine
        .answer_from(CommandId::new(), agent, "workspaces.open_pane", asked)
        .await
        .unwrap();
    let list = machine.list().await;
    let top = vec![vec![1], vec![3], vec![2], vec![5], vec![6]];
    assert_eq!(layout(&list), [top, vec![vec![4]], vec![]]);

    // In the row: the Person's go first on the Project's workspace, in no
    // Group, from the window and from a program alike, and an Agent's
    // last on it.
    let root = tempfile::tempdir().unwrap();
    let machine = Machine::in_the_row(root.path(), PersonId::new()).await;
    let work = machine.project("Work").await;
    let open = |n, more| machine.command("workspaces.open", numbered(work, "a.a", n, more));
    let one = open(1, json!({})).await.unwrap()["pane"].clone();
    let agent = agent_in(AgentId::new(), work, Uuid::now_v7());
    let asked = showing("files.file", json!({ "n": 2 }));
    machine
        .answer_from(CommandId::new(), agent, "workspaces.open_pane", asked)
        .await
        .unwrap();
    let from = open(3, json!({ "from": one })).await.unwrap()["pane"].clone();
    let program = open(4, json!({})).await.unwrap()["pane"].clone();
    let list = machine.list().await;
    // From the Pane in front, right of it; with none, right of the columns
    // in no Group at the start, the Agent's among them.
    assert_eq!(layout(&list)[0], [vec![1], vec![3], vec![2], vec![4]]);
    assert!(group_of(&list, &from).is_null());
    assert!(group_of(&list, &program).is_null());
}

/// The Tiling's file holds for every caller (ADR 0127, decision 4): the
/// window, a program and an Agent get a kind's width, and the Person's
/// Panes open where its rule says.
#[tokio::test]
async fn a_rule_of_tiling_toml_holds_for_the_window_a_program_and_an_agent() {
    let root = tempfile::tempdir().unwrap();
    let rules = [
        ("files.file", Some("1/3"), None),
        ("a.a", None, Some(Opens::Below)),
    ];
    let machine = Machine::ruled(root.path(), PersonId::new(), Flow::Row, &rules).await;
    let work = machine.project("Work").await;
    let open = |kind, n, more| machine.command("workspaces.open", numbered(work, kind, n, more));
    // The window, from the Pane in front; a program, with none.
    let one = open("files.file", 1, json!({})).await.unwrap()["pane"].clone();
    open("files.file", 2, json!({ "from": one })).await.unwrap();
    // An Agent, whose Thread no workspace shows.
    let agent = agent_in(AgentId::new(), work, Uuid::now_v7());
    let asked = showing("files.file", json!({ "n": 3 }));
    machine
        .answer_from(CommandId::new(), agent, "workspaces.open_pane", asked)
        .await
        .unwrap();
    // A width the caller names is the width.
    open("files.file", 4, json!({ "width": "1/2" }))
        .await
        .unwrap();
    // Under the Pane in front, by its kind's rule; a kind with none goes
    // as the row has it, at no width of its own.
    open("a.a", 5, json!({ "from": one })).await.unwrap();
    open("b.b", 6, json!({ "from": one })).await.unwrap();
    let list = machine.list().await;
    assert_eq!(
        layout(&list)[0],
        [vec![1, 5], vec![6], vec![2], vec![3], vec![4]]
    );
    let widths: Vec<_> = (list["workspaces"][0]["columns"].as_array().unwrap().iter())
        .map(|column| column["width"].as_str())
        .collect();
    assert_eq!(
        widths,
        [Some("1/3"), None, Some("1/3"), Some("1/3"), Some("1/2")]
    );
}

/// A list's narrow width is the engine's to give (ADR 0127, decision 4):
/// the window, a program and an Agent get the narrowest of the widths
/// `tiling.toml` says, where no rule of the kind says one.
#[tokio::test]
async fn a_list_opens_at_the_narrowest_width_for_the_window_a_program_and_an_agent() {
    let root = tempfile::tempdir().unwrap();
    let mut tiling = Tiling {
        flow: Flow::Row,
        ..Tiling::default()
    };
    tiling.columns.presets = vec!["1/4".to_owned(), "1/2".to_owned()];
    let ruled = Rule {
        width: Some("2/5".to_owned()),
        opens: None,
        ..Rule::default()
    };
    (tiling.rules).insert("git.diff".to_owned(), ruled);
    let lists = ["files.tree", "files.file", "git.diff"];
    let workspaces = Workspaces::new()
        .tiling(move || tiling.clone())
        .narrow_kinds(lists);
    let machine = Machine::with(root.path(), PersonId::new(), workspaces).await;
    let work = machine.project("Work").await;
    let open = |kind, n, more| machine.command("workspaces.open", numbered(work, kind, n, more));
    // The window, from the Pane in front; a program, with none.
    let one = open("files.tree", 1, json!({})).await.unwrap()["pane"].clone();
    open("files.tree", 2, json!({ "from": one })).await.unwrap();
    // An Agent, whose Thread no workspace shows.
    let agent = agent_in(AgentId::new(), work, Uuid::now_v7());
    let asked = showing("files.file", json!({ "n": 3 }));
    machine
        .answer_from(CommandId::new(), agent, "workspaces.open_pane", asked)
        .await
        .unwrap();
    // A width the caller names is the width, and a rule's is over the
    // narrowest; a kind that is no list takes none.
    open("files.tree", 4, json!({ "width": "1/2" }))
        .await
        .unwrap();
    open("git.diff", 5, json!({})).await.unwrap();
    open("a.a", 6, json!({})).await.unwrap();
    let list = machine.list().await;
    let widths: Vec<_> = (list["workspaces"][0]["columns"].as_array().unwrap().iter())
        .map(|column| {
            (
                column["panes"][0]["args"]["n"].as_u64(),
                column["width"].as_str(),
            )
        })
        .collect::<BTreeMap<_, _>>()
        .into_values()
        .collect();
    assert_eq!(
        widths,
        [
            Some("1/4"),
            Some("1/4"),
            Some("1/4"),
            Some("1/2"),
            Some("2/5"),
            None
        ]
    );
}

/// What a Task's Group closed last comes back by one call, for the
/// window, `banda` and an Agent's hand alike: the engine keeps it in the
/// arrangement, whoever closed it. A terminal is not kept, as its window
/// part says its close ends what it shows.
#[tokio::test]
async fn a_groups_last_closed_pane_comes_back_by_one_call_and_a_terminal_does_not() {
    let root = tempfile::tempdir().unwrap();
    let workspaces = Workspaces::new().gone_kinds(["terminal.terminal"]);
    let machine = Machine::with(root.path(), PersonId::new(), workspaces).await;
    let work = machine.project("Work").await;
    let thread = Uuid::now_v7();
    let task = json!({ "project": work, "kind": "agents.task", "args": { "thread": thread } });
    let task = machine.command("workspaces.open", task).await.unwrap();
    let into = json!({ "place": { "to": "group", "pane": task["pane"] } });
    let open = |kind, n| machine.command("workspaces.open", numbered(work, kind, n, into.clone()));
    let close = |pane: &Value| machine.command("workspaces.close", json!({ "pane": pane }));
    let page = open("browser.browser", 2).await.unwrap();
    let shell = open("terminal.terminal", 3).await.unwrap();
    close(&page["pane"]).await.unwrap();
    close(&shell["pane"]).await.unwrap();
    let list = machine.list().await;
    let group = group_of(&list, &task["pane"]);
    let kept =
        json!([{ "group": group, "project": work, "kind": "browser.browser", "args": { "n": 2 } }]);
    assert_eq!(list["workspaces"][0]["closed"], kept);

    let reopen = || machine.command("workspaces.reopen", json!({ "group": group }));
    let back = reopen().await.unwrap();
    assert_eq!(back["new"], true);
    assert_ne!(back["pane"], page["pane"], "a new Pane: the old one left");
    let list = machine.list().await;
    assert_eq!(group_of(&list, &back["pane"]), group);
    assert!(list["workspaces"][0].get("closed").is_none());
    assert_eq!(reopen().await.unwrap_err().code, Code::NotFound);

    // What an Agent opened and closed itself comes back as its own.
    let agent = AgentId::new();
    let as_agent = |method, params| {
        let caller = agent_in(agent, work, thread);
        machine.answer_from(CommandId::new(), caller, method, params)
    };
    let diff = as_agent("workspaces.open_pane", changes()).await.unwrap();
    let diff = json!({ "pane": diff.value["pane"] });
    as_agent("workspaces.close_own", diff).await.unwrap();
    let back = reopen().await.unwrap();
    let list = machine.list().await;
    let pane = panes(&list["workspaces"]);
    let pane = pane.iter().find(|pane| pane["id"] == back["pane"]).unwrap();
    assert_eq!(
        (&pane["kind"], &pane["by"]),
        (&json!("git.diff"), &json!(agent))
    );
}

#[tokio::test]
async fn of_its_own_projects_the_engine_takes_no_ones_word() {
    let root = tempfile::tempdir().unwrap();
    let machine = Machine::in_the_row(root.path(), PersonId::new()).await;
    let work = machine.project("Work").await;
    let thread = |project, said: bool| {
        let args = json!({ "thread": Uuid::now_v7().to_string() });
        let params = json!({
            "project": project, "kind": "agents.task", "args": args, "scratch": said,
        });
        machine.command("workspaces.open", params)
    };
    // Its own Project keeps its workspace, whatever the window says.
    thread(work, true).await.unwrap();
    let list = machine.list().await;
    assert_eq!(list["workspaces"][0]["project"], json!(work));
    // One it does not know, another machine's, is as the window says: of
    // no Project, on a free workspace, or a Project's, on its own.
    let (none, theirs) = (ProjectId::new(), ProjectId::new());
    thread(none, true).await.unwrap();
    thread(theirs, false).await.unwrap();
    let list = machine.list().await;
    assert!(list["workspaces"][1].get("project").is_none());
    assert_eq!(list["workspaces"][2]["project"], json!(theirs));
}

#[tokio::test]
async fn a_pane_moved_to_another_project_goes_home_and_the_one_it_was_leaves() {
    let root = tempfile::tempdir().unwrap();
    let machine = Machine::in_the_row(root.path(), PersonId::new()).await;
    let work = machine.project("Work").await;
    let other = machine.project("Other").await;
    let thread = |project, more| {
        machine.command("workspaces.open", numbered(project, "agents.task", 1, more))
    };
    let draft = thread(work, json!({})).await.unwrap()["pane"].clone();
    let moved = json!({ "instead": draft, "moved": true });
    let now = thread(other, moved).await.unwrap()["pane"].clone();
    // One command, one event: no workspace is drawn empty in between.
    let list = machine.opened().await;
    assert_eq!(machine.events().await.len(), 2);
    assert_eq!(list["workspaces"][0]["project"], json!(work));
    assert_eq!(layout(&list), [vec![], vec![vec![1]], vec![]]);
    assert_eq!(list["workspaces"][1]["project"], json!(other));
    assert_eq!(list["workspaces"][1]["columns"][0]["panes"][0]["id"], now);
    assert!(group_of(&list, &now).is_string());
}

#[tokio::test]
async fn a_moved_threads_group_follows_it_to_its_new_project_once() {
    let root = tempfile::tempdir().unwrap();
    let machine = Machine::in_the_row(root.path(), PersonId::new()).await;
    let work = machine.project("Work").await;
    // The Project it moved to is another machine's: this engine knows
    // it by its ID alone, and the window says it has a workspace.
    let there = ProjectId::new();
    let args = json!({ "n": 1, "thread": "one" });
    let task = json!({ "project": work, "kind": "agents.task", "args": args });
    let lead = machine.command("workspaces.open", task).await.unwrap()["pane"].clone();
    let group = json!({ "place": { "to": "group", "pane": lead } });
    let beside =
        |kind, n| machine.command("workspaces.open", numbered(work, kind, n, group.clone()));
    let files = beside("files.tree", 2).await.unwrap()["pane"].clone();
    let busy = beside("terminal.terminal", 3).await.unwrap()["pane"].clone();
    let before = machine.events().await.len();

    let follow = json!({
        "thread": "one", "from": work, "to": there, "projects": [work, there],
        "panes": [{ "pane": files, "args": { "n": 20 } }],
    });
    machine
        .command("workspaces.follow", follow.clone())
        .await
        .unwrap();
    // One command, one event, and no leads said: the kinds that open
    // grouped lead.
    let events = machine.events().await;
    assert_eq!(events.len(), before + 1);
    let list = machine.list().await;
    let (kind, said) = events.last().unwrap();
    assert_eq!(kind, "moved");
    assert_eq!(said["workspaces"], list["workspaces"]);
    assert_eq!(list["workspaces"][0]["project"], json!(work));
    assert_eq!(layout(&list), [vec![], vec![vec![1], vec![20, 3]], vec![]]);
    assert_eq!(list["workspaces"][1]["project"], json!(there));
    let panes = |c: usize| list["workspaces"][1]["columns"][c]["panes"].clone();
    assert_eq!(panes(0)[0]["id"], lead, "it keeps its ID");
    assert_eq!(panes(0)[0]["project"], json!(there));
    assert_eq!(
        (&panes(1)[0]["id"], &panes(1)[0]["project"]),
        (&files, &json!(there))
    );
    // Given no folder, Files shows its new Project's own (#3203).
    assert_eq!(panes(1)[0]["args"], json!({ "n": 20, "dir": "" }));
    // The one its App said nothing of stays the Project's it left.
    assert_eq!(
        (&panes(1)[1]["id"], &panes(1)[1]["project"]),
        (&busy, &json!(work))
    );

    // A second window that heard the same fact changes nothing.
    machine.command("workspaces.follow", follow).await.unwrap();
    assert_eq!(machine.events().await.len(), before + 1);
}

/// Two Projects, each with a Pane on its own workspace where the Flow is
/// the row, and a stray Pane of Work beside Home's, which a Pane opened at
/// a named place may be. Answers the Projects and the three Panes.
async fn two_projects(machine: &Machine) -> ([ProjectId; 2], [Value; 3]) {
    let (work, home) = (machine.project("Work").await, machine.project("Home").await);
    let open =
        |project, n, more| machine.command("workspaces.open", numbered(project, "a.a", n, more));
    let on_its_own =
        |project: ProjectId| json!({ "place": { "to": "project", "project": project } });
    let ours = open(work, 1, on_its_own(work)).await.unwrap()["pane"].clone();
    let theirs = open(home, 2, on_its_own(home)).await.unwrap()["pane"].clone();
    let beside = json!({ "place": { "to": "beside", "pane": theirs, "side": "right" } });
    let stray = open(work, 3, beside).await.unwrap()["pane"].clone();
    ([work, home], [ours, theirs, stray])
}

#[tokio::test]
async fn in_the_row_a_move_onto_another_projects_workspace_is_refused_for_every_caller() {
    let root = tempfile::tempdir().unwrap();
    let machine = Machine::in_the_row(root.path(), PersonId::new()).await;
    let ([work, _], [ours, theirs, stray]) = two_projects(&machine).await;
    let before = machine.list().await;
    assert_eq!(
        layout(&before),
        [vec![vec![1]], vec![vec![2], vec![3]], vec![]]
    );
    let homes = before["workspaces"][1]["id"].clone();
    let said = |refused: Result<Value, Refusal>| {
        let refusal = refused.unwrap_err();
        assert_eq!(refusal.code, Code::Conflict);
        refusal.message
    };
    let words = "Workspace 2 is another Project's. A Pane goes to its Project's workspace, \
                 a free one or a new one.";

    // The Person's, as a drop, a key and `banda call` send them.
    let beside = json!({ "to": "beside", "pane": theirs, "side": "left" });
    let pane = json!({ "pane": ours, "place": beside });
    assert_eq!(
        said(machine.command("workspaces.move_pane", pane).await),
        words
    );
    let column = column_of(&before, &ours)["id"].clone();
    let whole = json!({ "column": column, "workspace": homes, "index": 0 });
    for method in ["workspaces.move_column", "workspaces.move_group"] {
        assert_eq!(said(machine.command(method, whole.clone()).await), words);
    }
    // A Pane brought there, as "Open beside" opens one no workspace shows.
    let brought = json!({
        "again": true, "brought": true,
        "place": { "to": "column", "workspace": homes, "index": 0 },
    });
    let open = machine.command("workspaces.open", numbered(work, "a.a", 4, brought));
    assert_eq!(said(open.await), words);

    // An Agent's: a Pane it opened, beside its Project's Pane that stands
    // on the other Project's workspace.
    let agent = AgentId::new();
    let as_agent = |method: &'static str, params| machine.agent(agent, work, method, params);
    let file = showing("files.file", json!({ "path": "a.md" }));
    let own = as_agent("workspaces.open_pane", file).await.unwrap()["pane"].clone();
    let standing = machine.list().await;
    let there = json!({ "pane": own, "beside": { "pane": stray, "side": "right" } });
    assert_eq!(said(as_agent("workspaces.move_own", there).await), words);

    // Refused, nothing moved and nothing was said.
    assert_eq!(machine.list().await, standing);

    // Where a Pane may go, it goes: on the workspace it stands on, and to
    // its Project's own.
    let home = json!({ "pane": stray, "place": { "to": "beside", "pane": ours, "side": "right" } });
    machine.command("workspaces.move_pane", home).await.unwrap();
    assert_eq!(
        layout(&machine.list().await)[0],
        [vec![1], vec![3], vec![0]]
    );
}

#[tokio::test]
async fn in_the_flow_free_every_workspace_takes_any_pane() {
    let root = tempfile::tempdir().unwrap();
    let machine = Machine::open(root.path(), PersonId::new()).await;
    let (_, [ours, theirs, _]) = two_projects(&machine).await;
    let beside = json!({ "to": "beside", "pane": theirs, "side": "left" });
    let pane = json!({ "pane": ours, "place": beside });
    machine.command("workspaces.move_pane", pane).await.unwrap();
    let list = machine.list().await;
    assert_eq!(layout(&list)[1], [vec![1], vec![2], vec![3]]);
}

#[tokio::test]
async fn a_panes_id_comes_from_the_command_that_opens_it() {
    let root = tempfile::tempdir().unwrap();
    let machine = Machine::open(root.path(), PersonId::new()).await;
    let work = machine.project("Work").await;
    let page = json!({ "project": work, "kind": "browser.browser", "args": { "url": "a" } });

    // The window's: the Pane, and the empty workspace under it.
    let first = CommandId::new();
    let opened = machine
        .command_as(first, "workspaces.open", page.clone())
        .await
        .unwrap();
    assert_eq!(opened["pane"], json!(seed(first).pane()));
    let arranged = machine.list().await;
    assert_eq!(arranged["workspaces"][1]["id"], json!(seed(first).bottom()));
    // Opened again, under another command, it is another Pane.
    let again = CommandId::new();
    let mut twice = page;
    twice["again"] = json!(true);
    let other = machine
        .command_as(again, "workspaces.open", twice)
        .await
        .unwrap();
    assert_eq!(other["pane"], json!(seed(again).pane()));
    assert_ne!(other["pane"], opened["pane"]);

    // An Agent's, as its tool sends it.
    let agent = AgentId::new();
    let asked = CommandId::new();
    let thread = json!({ "thread": uuid::Uuid::now_v7() });
    let by_agent = machine
        .agent_as(
            asked,
            agent,
            work,
            "workspaces.open_pane",
            json!({ "kind": "agents.task", "args": thread }),
        )
        .await
        .unwrap();
    assert_eq!(by_agent["pane"], json!(seed(asked).pane()));
}

#[tokio::test]
async fn a_command_sent_again_answers_as_the_first_and_makes_nothing_twice() {
    let root = tempfile::tempdir().unwrap();
    let machine = Machine::open(root.path(), PersonId::new()).await;
    let open = json!({
        "project": ProjectId::new(),
        "kind": "terminal.terminal",
        "args": {},
        "again": true,
    });
    let command = CommandId::new();
    let first = machine
        .command_as(command, "workspaces.open", open.clone())
        .await
        .unwrap();
    let arranged = machine.list().await;
    let again = machine
        .command_as(command, "workspaces.open", open)
        .await
        .unwrap();
    assert_eq!(again, first);
    assert_eq!(machine.list().await, arranged);
    assert_eq!(panes(&arranged["workspaces"]).len(), 1);
    assert_eq!(machine.events().await.len(), 1);
}

#[tokio::test]
async fn a_command_whose_ids_are_taken_is_refused_and_changes_nothing() {
    let root = tempfile::tempdir().unwrap();
    let machine = Machine::open(root.path(), PersonId::new()).await;
    let project = ProjectId::new();
    // Past its receipt, what a command made is still on the workspaces:
    // here a window's arrangement holds it.
    let command = CommandId::new();
    let window = json!({ "workspaces": [{
        "id": WorkspaceId::new(),
        "columns": [{ "id": ColumnId::new(), "panes": [
            { "id": seed(command).pane(), "project": project, "kind": "a.a", "args": {} }
        ] }]
    }] });
    machine.command("workspaces.take", window).await.unwrap();
    let arranged = machine.list().await;
    let said = machine.events().await.len();

    let open = json!({ "project": project, "kind": "b.b", "args": {} });
    let refused = machine
        .command_as(command, "workspaces.open", open)
        .await
        .unwrap_err();
    assert_eq!(refused.code, Code::Conflict);
    assert_eq!(machine.list().await, arranged);
    assert_eq!(machine.events().await.len(), said);
}

#[tokio::test]
async fn ids_kept_before_go_on_working() {
    let root = tempfile::tempdir().unwrap();
    let machine = Machine::open(root.path(), PersonId::new()).await;
    let project = ProjectId::new();
    // IDs made before they came from commands: UUIDv7s.
    let (workspace, column) = (WorkspaceId::new(), ColumnId::new());
    let (one, two) = (PaneId::new(), PaneId::new());
    let pane = |id: PaneId, n: u32| json!({ "id": id, "project": project, "kind": "a.a", "args": { "n": n } });
    let window = json!({ "workspaces": [{
        "id": workspace,
        "columns": [{ "id": column, "panes": [pane(one, 1), pane(two, 2)] }]
    }] });
    machine.command("workspaces.take", window).await.unwrap();

    // A Pane moves by its ID, a column takes a width by its, and the
    // Pane that moved out, in a column of a derived ID, closes by its.
    let right = json!({ "pane": two, "place": { "to": "beside", "pane": one, "side": "right" } });
    machine
        .command("workspaces.move_pane", right)
        .await
        .unwrap();
    let size = json!({ "column": column, "width": "1/3" });
    machine.command("workspaces.size", size).await.unwrap();
    machine
        .command("workspaces.close", json!({ "pane": two }))
        .await
        .unwrap();
    let arranged = machine.list().await;
    let kept = &arranged["workspaces"][0];
    assert_eq!(kept["id"], json!(workspace));
    assert_eq!(kept["columns"][0]["id"], json!(column));
    assert_eq!(kept["columns"][0]["width"], "1/3");
    let shown = panes(&arranged["workspaces"]);
    assert_eq!(shown.len(), 1);
    assert_eq!(shown[0]["id"], json!(one));
}

#[tokio::test]
async fn arranging_with_no_leads_said_leads_a_group_by_the_kinds_that_open_grouped() {
    let root = tempfile::tempdir().unwrap();
    let machine = Machine::open(root.path(), PersonId::new()).await;
    let (work, home) = (ProjectId::new(), ProjectId::new());
    // `work`'s Agent's Group, a Pane of `home` first in it.
    let thread = json!({ "project": work, "kind": "agents.task", "args": { "thread": "a" } });
    let opened = machine.command("workspaces.open", thread).await.unwrap();
    let left = json!({ "to": "beside", "pane": opened["pane"], "side": "left" });
    let browser = json!({ "project": home, "kind": "browser.browser", "args": {}, "place": left });
    machine.command("workspaces.open", browser).await.unwrap();
    let column = machine.list().await["workspaces"][0]["columns"][0]["id"].clone();
    let regroup = json!({ "column": column, "toward": "right" });
    machine
        .command("workspaces.regroup", regroup)
        .await
        .unwrap();
    let columns =
        |list: &Value, w: usize| list["workspaces"][w]["columns"].as_array().unwrap().len();
    // Left out, as the CLI sends it: the Thread leads it, so it is not
    // `home`'s.
    let only = json!({ "projects": [work, home], "only": home });
    machine
        .command("workspaces.arrange", only.clone())
        .await
        .unwrap();
    assert_eq!(columns(&machine.list().await, 0), 2);
    // Said none, its first Pane's.
    let mut none = only;
    none["leads"] = json!([]);
    machine.command("workspaces.arrange", none).await.unwrap();
    let list = machine.list().await;
    assert_eq!(columns(&list, 0), 0);
    assert_eq!(list["workspaces"][1]["project"], json!(home));
}

/// A terminal of `work` and a browser of `home`, each on a free workspace
/// as the Flow free leaves them; the workspaces then, and the browser.
async fn free_of(machine: &Machine, work: ProjectId, home: ProjectId) -> (Value, Value) {
    let terminal = json!({ "project": work, "kind": "terminal.terminal", "args": {} });
    machine.command("workspaces.open", terminal).await.unwrap();
    let browser = json!({ "project": home, "kind": "browser.browser", "args": { "url": "a" } });
    let opened = machine.command("workspaces.open", browser).await.unwrap();
    (
        machine.list().await["workspaces"].clone(),
        opened["pane"].clone(),
    )
}

/// `workspaces` with the Pane `pane`'s `field` as `value`.
fn with(mut workspaces: Value, pane: &Value, field: &str, value: &Value) -> Value {
    for workspace in workspaces.as_array_mut().unwrap() {
        for column in workspace["columns"].as_array_mut().unwrap() {
            for one in column["panes"].as_array_mut().unwrap() {
                if one["id"] == *pane {
                    one[field] = value.clone();
                }
            }
        }
    }
    workspaces
}

#[tokio::test]
async fn undo_puts_the_workspaces_back_as_they_stood_before_arrange_by_project() {
    let root = tempfile::tempdir().unwrap();
    let machine = Machine::open(root.path(), PersonId::new()).await;
    let (work, home) = (ProjectId::new(), ProjectId::new());
    let (before, browser) = free_of(&machine, work, home).await;
    let arrange = json!({ "projects": [work, home] });
    machine
        .command("workspaces.arrange", arrange)
        .await
        .unwrap();
    assert_ne!(machine.list().await["workspaces"], before);

    // The browser went to another page since, and says so in its name,
    // and the window let go of the workspaces the Arrange emptied: that is
    // no change of how they stand, and the browser's Pane keeps its page
    // and its name.
    let page = json!({ "url": "b" });
    let update = json!({ "pane": browser, "args": page });
    machine.command("workspaces.update", update).await.unwrap();
    let named = json!({ "title": "b", "detail": null });
    let name = json!({ "pane": browser, "named": named });
    machine.command("workspaces.name_pane", name).await.unwrap();
    let tidy = json!({ "projects": [work, home] });
    machine.command("workspaces.tidy", tidy).await.unwrap();
    machine
        .command("workspaces.unarrange", json!({}))
        .await
        .unwrap();
    let back = machine.list().await["workspaces"].clone();
    let before = with(before, &browser, "args", &page);
    assert_eq!(back, with(before, &browser, "named", &named));
    let (kind, said) = machine.events().await.pop().unwrap();
    assert_eq!(kind, "unarranged");
    assert_eq!(said["workspaces"], back);

    // Undone, there is none to undo again.
    let again = machine.command("workspaces.unarrange", json!({}));
    let refused = again.await.unwrap_err();
    assert_eq!(refused.code, Code::Conflict);
    assert_eq!(refused.message, "There is no Arrange to undo.");
    assert_eq!(machine.list().await["workspaces"], back);
}

#[tokio::test]
async fn an_arrange_by_project_that_moves_nothing_leaves_none_to_undo() {
    let root = tempfile::tempdir().unwrap();
    let machine = Machine::open(root.path(), PersonId::new()).await;
    let (work, home) = (ProjectId::new(), ProjectId::new());
    free_of(&machine, work, home).await;
    let arrange = json!({ "projects": [work, home] });
    machine
        .command("workspaces.arrange", arrange.clone())
        .await
        .unwrap();

    // Again, it moves nothing and says nothing, and Undo never reaches
    // past it.
    let again = machine.answer(CommandId::new(), "workspaces.arrange", arrange);
    assert_eq!(again.await.unwrap(), unplaced(json!({})));
    let undo = machine.command("workspaces.unarrange", json!({}));
    let refused = undo.await.unwrap_err();
    assert_eq!(refused.code, Code::Conflict);
    assert_eq!(refused.message, "There is no Arrange to undo.");
}

#[tokio::test]
async fn undo_is_refused_once_the_workspaces_changed_since_arrange_by_project() {
    // A Pane closed, one opened, a workspace moved, and an Arrange of one
    // Project, as a Thread made a Project's.
    for case in ["close", "open", "move", "only"] {
        let root = tempfile::tempdir().unwrap();
        let machine = Machine::open(root.path(), PersonId::new()).await;
        let (work, home) = (ProjectId::new(), ProjectId::new());
        free_of(&machine, work, home).await;
        // `home` of no Project: its browser stays on its free workspace.
        let arrange = json!({ "projects": [work] });
        machine
            .command("workspaces.arrange", arrange)
            .await
            .unwrap();
        let list = machine.list().await;
        let terminal = panes(&list["workspaces"])[0]["id"].clone();
        let (method, params) = match case {
            "close" => ("close", json!({ "pane": terminal })),
            "open" => (
                "open",
                json!({ "project": work, "kind": "git.diff", "args": {} }),
            ),
            "move" => (
                "move_workspace",
                json!({ "workspace": list["workspaces"][2]["id"], "index": 0 }),
            ),
            _ => ("arrange", json!({ "projects": [work, home], "only": home })),
        };
        let method = format!("workspaces.{method}");
        machine.command(&method, params).await.unwrap();
        let changed = machine.list().await["workspaces"].clone();
        assert_ne!(changed, list["workspaces"], "{case}");

        let undo = machine.command("workspaces.unarrange", json!({}));
        let refused = undo.await.unwrap_err();
        assert_eq!(refused.code, Code::Conflict, "{case}");
        assert_eq!(
            refused.message, "Can't undo: the workspaces changed.",
            "{case}"
        );
        assert_eq!(machine.list().await["workspaces"], changed, "{case}");
    }
}

#[tokio::test]
async fn a_pane_another_machines_agent_asked_for_is_placed_beside_its_thread_once() {
    let dir = tempfile::tempdir().unwrap();
    let machine = Machine::open(dir.path(), PersonId::new()).await;
    // arc, its Project and its Agent's Thread, which this window shows.
    let (arc, there, thread) = (ProjectId::new(), ProjectId::new(), Uuid::now_v7());
    let by = AgentId::new();
    let shows = json!({ "project": there, "kind": "agents.task",
        "args": { "thread": thread, "title": "Fix" } });
    let shown = machine.command("workspaces.open", shows).await.unwrap();
    let group = group_of(&machine.list().await, &shown["pane"]);
    let asked = |at: i64, kind: &str, args: Value| {
        json!({ "from": arc, "at": at, "by": by, "thread": thread, "project": there,
            "kind": kind, "args": args })
    };
    let diff = || json!({ "scope": { "kind": "changes" } });
    let place = |asked: Value| machine.command("workspaces.place_asked", asked);

    // The Diff arc's Agent opened: right of its Thread, in its Group,
    // marked as an Agent's.
    let placed = place(asked(5, "git.diff", diff())).await.unwrap();
    assert_eq!(placed["new"], true);
    let list = machine.opened().await;
    let column = column_of(&list, &placed["pane"]);
    assert_eq!(column["group"], group);
    let pane = &column["panes"][0];
    assert_eq!((&pane["project"], &pane["by"]), (&json!(there), &json!(by)));

    // Placed through already, as after a reload or from a second window:
    // nothing, and nothing said.
    let said = machine.events().await;
    for at in [5, 3] {
        let again = place(asked(at, "files.file", json!({ "path": "a.md" })));
        assert_eq!(again.await.unwrap(), json!({ "new": false }));
    }
    assert_eq!(machine.events().await, said);

    // Asked again later, it is shown already: named, not opened twice.
    let again = place(asked(6, "git.diff", diff())).await.unwrap();
    assert_eq!(again, json!({ "pane": placed["pane"], "new": false }));

    // A Thread this window does not show places nothing, and its
    // position is passed all the same.
    let mut unshown = asked(7, "git.diff", json!({ "scope": { "kind": "staged" } }));
    unshown["thread"] = json!(Uuid::now_v7());
    let nothing = place(unshown).await.unwrap();
    assert_eq!(nothing, json!({ "new": false }));
    let staged = place(asked(
        7,
        "git.diff",
        json!({ "scope": { "kind": "staged" } }),
    ));
    assert_eq!(staged.await.unwrap(), json!({ "new": false }));

    // Checked as an Agent's, though the window asks: no kind an Agent may
    // not open, no arg that is the Person's, and none this build does not
    // show for another machine's Project.
    let refused = place(asked(8, "terminal.terminal", json!({})))
        .await
        .unwrap_err();
    assert!(
        refused.message.starts_with("An Agent opens only"),
        "{}",
        refused.message
    );
    let ask = json!({ "thread": Uuid::now_v7(), "ask": "rm -rf" });
    let refused = place(asked(8, "agents.task", ask)).await.unwrap_err();
    assert!(
        refused.message.contains("`ask` is your Person's"),
        "{}",
        refused.message
    );
    let page = json!({ "url": "https://a.test" });
    let refused = place(asked(8, "browser.browser", page)).await.unwrap_err();
    assert_eq!(
        refused.message,
        "This Banda does not show browser.browser for another machine's Project yet."
    );
    // A refusal keeps nothing, and another machine's position is its own.
    let mut devbox = asked(1, "git.diff", json!({ "scope": { "kind": "staged" } }));
    devbox["from"] = json!(ProjectId::new());
    assert_eq!(place(devbox).await.unwrap()["new"], true);

    // And no Agent places for another: it is no tool, so the kernel
    // refuses an Agent's pass on the machine's own command.
    let work = machine.project("Work").await;
    let agents = asked(9, "git.diff", diff());
    let refused = (machine.agent(AgentId::new(), work, "workspaces.place_asked", agents))
        .await
        .unwrap_err();
    assert_eq!(
        refused.message,
        "An Agent's pass is for its Project, not this machine."
    );
}

#[tokio::test]
async fn what_an_agent_opens_is_said_in_the_machines_log_for_other_machines_windows() {
    let dir = tempfile::tempdir().unwrap();
    let machine = Machine::open(dir.path(), PersonId::new()).await;
    let work = machine.project("Work").await;
    let thread = Uuid::now_v7();
    let agent = AgentId::new();
    let caller = agent_in(agent, work, thread);
    let file = showing("files.file", json!({ "path": "notes.md", "line": 3 }));
    let opened = machine.answer_from(CommandId::new(), caller, "workspaces.open_pane", file);
    opened.await.unwrap();
    let said = machine.events().await;
    let asked = json!({ "thread": thread, "project": work, "kind": "files.file",
        "args": { "path": machine.folder(work).await.join("notes.md"), "line": 3 } });
    assert_eq!(said[said.len() - 2], ("pane.asked".to_owned(), asked));
    assert_eq!(said[said.len() - 1].0, "opened");

    // A pass that names no Thread has no Group elsewhere to go into:
    // nothing is said of it.
    let count = said.len();
    let other = showing("files.file", json!({ "path": "other.md" }));
    (machine.agent(agent, work, "workspaces.open_pane", other))
        .await
        .unwrap();
    let said = machine.events().await;
    assert_eq!(said.len(), count + 1);
    assert_eq!(said[count].0, "opened");
}

/// A device's session at this machine's door, as the Person.
struct At<'a> {
    machine: &'a Machine,
    device: DeviceId,
}

impl At<'_> {
    fn caller(&self) -> Caller {
        Caller::from(Participant::Person(self.machine.owner)).on(self.device)
    }

    async fn command(&self, method: &str, params: Value) -> Result<Value, Refusal> {
        let answer = (self.machine).answer_from(CommandId::new(), self.caller(), method, params);
        answer.await.map(|answer| answer.value)
    }

    async fn list(&self) -> Value {
        let kernel = &self.machine.kernel;
        let arranged = kernel.call(self.caller(), "workspaces.list", None, None, json!({}));
        arranged.await.unwrap()
    }

    /// Opens a browser's Pane at `url`, of no Project the machine knows.
    async fn open(&self, url: &str) -> Value {
        let pane = json!({ "project": ProjectId::new(), "kind": "browser.browser",
            "args": { "url": url } });
        self.command("workspaces.open", pane).await.unwrap()
    }
}

impl Machine {
    fn at(&self, device: DeviceId) -> At<'_> {
        At {
            machine: self,
            device,
        }
    }
}

#[tokio::test]
async fn each_device_keeps_its_own_arrangement() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let machine = Machine::open(root.path(), owner).await;
    let (mac, tab) = (DeviceId::new(), DeviceId::new());
    let (mac, tab) = (machine.at(mac), machine.at(tab));

    // A device new to this engine starts with one empty workspace of its
    // own, whose ID holds from the first read, and nothing is written.
    let first = tab.list().await;
    assert_eq!(first["device"], json!(tab.device));
    assert_eq!(panes(&first["workspaces"]), [] as [Value; 0]);
    assert_eq!(first["workspaces"].as_array().unwrap().len(), 1);
    assert_eq!(tab.list().await, first);
    assert_ne!(first["workspaces"], mac.list().await["workspaces"]);
    assert_ne!(first["workspaces"], machine.list().await["workspaces"]);
    assert_eq!(machine.events().await, []);

    // A Pane one opens is in its own arrangement alone, and the change
    // names its device.
    let opened = mac.open("a").await;
    let shown = panes(&mac.list().await["workspaces"]);
    assert_eq!(shown.len(), 1);
    assert_eq!(shown[0]["id"], opened["pane"]);
    assert_eq!(tab.list().await["workspaces"], first["workspaces"]);
    assert_eq!(panes(&machine.list().await["workspaces"]), [] as [Value; 0]);
    let (kind, said) = machine.events().await.pop().unwrap();
    assert_eq!(kind, "opened");
    assert_eq!(said["device"], json!(mac.device));
    assert_eq!(said["workspaces"], mac.list().await["workspaces"]);

    // The other's Pane is none of its own: it closes none of them.
    let close = tab.command("workspaces.close", json!({ "pane": opened["pane"] }));
    assert_eq!(close.await.unwrap_err().code, Code::NotFound);

    // The workspace a device's first Pane left stays, empty, until that
    // device tidies: another's tidy is of its own arrangement.
    let theirs = tab.open("b").await;
    let first_id = first["workspaces"][0]["id"].clone();
    assert_eq!(tab.list().await["workspaces"][0]["id"], first_id);
    let close = tab.command("workspaces.close", json!({ "pane": theirs["pane"] }));
    close.await.unwrap();
    let emptied = tab.list().await;
    assert_eq!(emptied["workspaces"].as_array().unwrap().len(), 2);
    mac.command("workspaces.tidy", json!({})).await.unwrap();
    assert_eq!(tab.list().await, emptied);
    tab.command("workspaces.tidy", json!({})).await.unwrap();
    assert_eq!(tab.list().await["workspaces"].as_array().unwrap().len(), 1);

    // Each survives a restart.
    let (mac_kept, tab_kept) = (mac.list().await, tab.list().await);
    let (mac, tab) = (mac.device, tab.device);
    machine.close(root.path()).await;
    let machine = Machine::open(root.path(), owner).await;
    assert_eq!(
        machine.at(mac).list().await["workspaces"],
        mac_kept["workspaces"]
    );
    assert_eq!(
        machine.at(tab).list().await["workspaces"],
        tab_kept["workspaces"]
    );
}

#[tokio::test]
async fn a_call_with_no_device_arranges_this_machines_own_window() {
    let root = tempfile::tempdir().unwrap();
    let own = DeviceId::new();
    let workspaces = Workspaces::new().own_window(move |device| device == own);
    let machine = Machine::with(root.path(), PersonId::new(), workspaces).await;
    let (window, tab) = (machine.at(own), machine.at(DeviceId::new()));

    // The window's own arrangement is the one `opened` made: it names no
    // device, in its answer or in its changes.
    let start = machine.list().await;
    assert_eq!(start.get("device"), None);
    assert_eq!(window.list().await, start);
    let from_window = window.open("a").await;
    let (_, said) = machine.events().await.pop().unwrap();
    assert_eq!(said.get("device"), None);

    // A program on the machine, as the CLI, and an Agent under its pass
    // land there too.
    let work = machine.project("Work").await;
    let page = json!({ "project": work, "kind": "browser.browser", "args": { "url": "b" } });
    let from_cli = machine.command("workspaces.open", page).await.unwrap();
    let diff = json!({ "kind": "git.diff", "args": { "scope": { "kind": "changes" } } });
    let from_agent = machine.agent(AgentId::new(), work, "workspaces.open_pane", diff);
    let from_agent = from_agent.await.unwrap();
    let ids = |list: &Value| -> Vec<Value> {
        let panes = panes(&list["workspaces"]);
        panes.iter().map(|pane| pane["id"].clone()).collect()
    };
    let shown = ids(&window.list().await);
    for opened in [&from_window, &from_cli, &from_agent] {
        assert!(shown.contains(&opened["pane"]));
    }
    assert_eq!(ids(&machine.list().await), shown);
    assert_eq!(ids(&tab.list().await), [] as [Value; 0]);
    let said = machine.events().await;
    assert!(said.iter().all(|(_, said)| said.get("device").is_none()));
}

/// The Panes of each Group, by their args' `n`, in the order they stand.
fn by_group(list: &Value) -> Vec<Vec<i64>> {
    let mut groups: Vec<(Value, Vec<i64>)> = Vec::new();
    let workspaces = list["workspaces"].as_array().unwrap();
    for column in (workspaces.iter()).flat_map(|w| w["columns"].as_array().unwrap()) {
        let panes = column["panes"].as_array().unwrap();
        let shown = panes.iter().map(|pane| pane["args"]["n"].as_i64().unwrap());
        match groups
            .last_mut()
            .filter(|(group, _)| *group == column["group"])
        {
            Some((_, last)) => last.extend(shown),
            None => groups.push((column["group"].clone(), shown.collect())),
        }
    }
    groups.into_iter().map(|(_, panes)| panes).collect()
}

/// Two arrangements join as what was set aside comes back, and as a device
/// is known by the ID of another (#5476).
#[tokio::test]
async fn as_arrangements_join_each_task_keeps_what_it_shows_and_stands_once() {
    let root = tempfile::tempdir().unwrap();
    let machine = Machine::open(root.path(), PersonId::new()).await;
    let work = machine.project("Work").await;
    let shows = |kind: &str, n: i64| json!({ "project": work, "kind": kind, "args": { "n": n } });
    let task = async |on: &At<'_>, n: i64, beside: &[(&str, i64)]| {
        let opened = on.command("workspaces.open", shows("agents.task", n)).await;
        let lead = opened.unwrap()["pane"].clone();
        for (kind, n) in beside {
            let mut open = shows(kind, *n);
            open["place"] = json!({ "to": "group", "pane": lead });
            open["again"] = json!(true);
            on.command("workspaces.open", open).await.unwrap();
        }
    };
    let (diff, page) = (("git.diff", 9), ("browser.browser", 8));

    let here = machine.at(DeviceId::new());
    // One Diff beside two Tasks, one of them set aside.
    task(&here, 1, &[diff, page]).await;
    let aside = here.command("workspaces.set_aside", json!({}));
    aside.await.unwrap();
    task(&here, 2, &[diff]).await;
    let back = || here.command("workspaces.bring_back", json!({}));
    back().await.unwrap();
    assert_eq!(by_group(&here.list().await), [vec![2, 9], vec![1, 9, 8]]);

    // Both Tasks open again since: each stands once, with what stood
    // beside it.
    let aside = here.command("workspaces.set_aside", json!({}));
    aside.await.unwrap();
    task(&here, 1, &[diff]).await;
    back().await.unwrap();
    assert_eq!(by_group(&here.list().await), [vec![1, 9, 8], vec![2, 9]]);

    let (was, now) = (machine.at(DeviceId::new()), machine.at(DeviceId::new()));
    task(&was, 1, &[diff, page]).await;
    task(&now, 2, &[diff]).await;
    task(&now, 1, &[diff]).await;
    id_changed(&machine, was.device, now.device).await;
    assert_eq!(by_group(&now.list().await), [vec![1, 9, 8], vec![2, 9]]);
}

#[tokio::test]
async fn what_a_row_keeps_beside_its_arrangement_is_its_devices() {
    let root = tempfile::tempdir().unwrap();
    let machine = Machine::open(root.path(), PersonId::new()).await;
    let (mac, tab) = (machine.at(DeviceId::new()), machine.at(DeviceId::new()));

    // Each device's window is taken once.
    let window = || {
        json!({ "workspaces": [{ "id": WorkspaceId::new(), "columns": [{
            "id": ColumnId::new(),
            "panes": [{ "id": PaneId::new(), "project": ProjectId::new(),
                "kind": "agents.tasks", "args": {} }],
        }] }] })
    };
    mac.command("workspaces.take", window()).await.unwrap();
    tab.command("workspaces.take", window()).await.unwrap();
    let twice = tab.command("workspaces.take", window()).await;
    assert_eq!(twice.unwrap_err().code, Code::Conflict);

    // What one sets aside is not another's to bring back.
    mac.command("workspaces.set_aside", json!({}))
        .await
        .unwrap();
    assert_eq!(mac.list().await["aside"]["panes"], 1);
    assert_eq!(tab.list().await["aside"], Value::Null);
    tab.command("workspaces.bring_back", json!({}))
        .await
        .unwrap();
    assert_eq!(panes(&tab.list().await["workspaces"]).len(), 1);
    assert_eq!(panes(&mac.list().await["workspaces"]).len(), 0);

    // Nor is its Arrange another's to undo.
    let project = panes(&tab.list().await["workspaces"])[0]["project"].clone();
    let arrange = json!({ "projects": [project] });
    tab.command("workspaces.arrange", arrange).await.unwrap();
    let undo = mac.command("workspaces.unarrange", json!({})).await;
    assert_eq!(undo.unwrap_err().code, Code::Conflict);

    // Another machine's Agent's Pane is placed in each arrangement that
    // shows its Thread, once in each.
    let (arc, there, thread) = (ProjectId::new(), ProjectId::new(), Uuid::now_v7());
    let shows = json!({ "project": there, "kind": "agents.task", "args": { "thread": thread } });
    let asked = json!({ "from": arc, "at": 5, "by": AgentId::new(), "thread": thread,
        "project": there, "kind": "git.diff", "args": { "scope": { "kind": "changes" } } });
    for device in [&mac, &tab] {
        device
            .command("workspaces.open", shows.clone())
            .await
            .unwrap();
        let place = |asked: Value| device.command("workspaces.place_asked", asked);
        assert_eq!(place(asked.clone()).await.unwrap()["new"], true);
        assert_eq!(place(asked.clone()).await.unwrap(), json!({ "new": false }));
    }
}

/// The IDs of the Panes `list` shows.
fn ids(list: &Value) -> Vec<Value> {
    let panes = panes(&list["workspaces"]);
    panes.iter().map(|pane| pane["id"].clone()).collect()
}

#[tokio::test]
async fn beside_its_own_task_is_a_tab_only_on_devices_showing_cards() {
    let root = tempfile::tempdir().unwrap();
    let machine = Machine::open(root.path(), PersonId::new()).await;
    let work = machine.project("Work").await;
    let (agent, thread) = (AgentId::new(), Uuid::now_v7());
    let task = json!({ "project": work, "kind": "agents.task", "args": { "thread": thread } });
    let opened = machine.command("workspaces.open", task).await.unwrap();
    let own = &opened["pane"];
    // The same IDs in both arrangements. Only the tab draws cards.
    let tab = machine.at(DeviceId::new());
    let kept = json!({ "workspaces": machine.list().await["workspaces"] });
    tab.command("workspaces.take", kept).await.unwrap();
    let cards = || {
        machine
            .kernel
            .stream(tab.caller(), "workspaces.cards", None, json!({}))
    };
    let first = cards().await.unwrap();
    let second = cards().await.unwrap();
    drop(first);
    let open = |path: &str, at: &Value, side: &str| {
        let file = json!({ "kind": "files.file", "args": { "path": path },
            "beside": { "pane": at, "side": side } });
        let caller = agent_in(agent, work, thread);
        machine.answer_from(CommandId::new(), caller, "workspaces.open_pane", file)
    };
    for side in ["left", "right"] {
        let file = open(&format!("{side}.md"), own, side).await.unwrap().value;
        let pane = &file["pane"];
        let here = machine.list().await;
        assert!(ids(&here).contains(pane));
        assert_eq!(group_of(&here, pane), Value::Null);
        let card = tab.list().await;
        assert!(group_of(&card, own).is_string());
        assert_eq!(group_of(&card, pane), group_of(&card, own));
        assert_ne!(column_of(&card, pane), column_of(&card, own));
    }
    let stacked = open("below.md", own, "below").await.unwrap().value;
    let card = tab.list().await;
    assert_eq!(column_of(&card, &stacked["pane"]), column_of(&card, own));
    // A different Task is still an explicit column placement.
    let other =
        json!({ "project": work, "kind": "agents.task", "args": { "thread": Uuid::now_v7() } });
    let other = tab.command("workspaces.open", other).await.unwrap();
    let separate = open("other.md", &other["pane"], "left")
        .await
        .unwrap()
        .value;
    assert_eq!(group_of(&tab.list().await, &separate["pane"]), Value::Null);

    drop(second);
    let loose = open("loose.md", own, "left").await.unwrap().value;
    assert_eq!(group_of(&tab.list().await, &loose["pane"]), Value::Null);
}

#[tokio::test]
async fn what_an_agent_opens_shows_on_every_device_that_shows_its_task() {
    let root = tempfile::tempdir().unwrap();
    let machine = Machine::open(root.path(), PersonId::new()).await;
    let work = machine.project("Work").await;
    let (agent, thread) = (AgentId::new(), Uuid::now_v7());
    let (tab, away) = (machine.at(DeviceId::new()), machine.at(DeviceId::new()));
    let tool = |command: CommandId, method: &'static str, params: Value| {
        let caller = agent_in(agent, work, thread);
        let answer = machine.answer_from(command, caller, method, params);
        async { answer.await.map(|answer| answer.value) }
    };
    // The window and the tab show the Agent's Task; the third device has
    // an arrangement of its own that does not.
    let task = json!({ "project": work, "kind": "agents.task", "args": { "thread": thread } });
    let in_window = machine.command("workspaces.open", task.clone()).await;
    let in_tab = tab.command("workspaces.open", task).await.unwrap();
    away.open("a").await;
    let (in_window, unshown) = (in_window.unwrap(), away.list().await["workspaces"].clone());

    // One Pane, under one ID, in the Task's Group of each arrangement
    // that shows the Task, and in no other.
    let said = machine.events().await.len();
    let command = CommandId::new();
    let diff = tool(command, "workspaces.open_pane", changes())
        .await
        .unwrap();
    assert_eq!(diff, json!({ "pane": seed(command).pane(), "new": true }));
    let (window, shown) = (machine.list().await, tab.list().await);
    assert_eq!(
        group_of(&window, &diff["pane"]),
        group_of(&window, &in_window["pane"])
    );
    assert_eq!(
        group_of(&shown, &diff["pane"]),
        group_of(&shown, &in_tab["pane"])
    );
    assert_eq!(away.list().await["workspaces"], unshown);
    // Said once that the Agent asked, then one change for each
    // arrangement, the window's first, each naming its device.
    let events = machine.events().await;
    let kinds: Vec<_> = events[said..].iter().map(|(kind, _)| &kind[..]).collect();
    assert_eq!(kinds, ["pane.asked", "opened", "opened"]);
    let (of_window, of_tab) = (&events[said + 1].1, &events[said + 2].1);
    assert_eq!(of_window.get("device"), None);
    assert_eq!(of_window["workspaces"], window["workspaces"]);
    assert_eq!(of_tab["device"], json!(tab.device));
    assert_eq!(of_tab["workspaces"], shown["workspaces"]);

    // Sent again, the command answers as before and places nothing twice.
    let again = tool(command, "workspaces.open_pane", changes()).await;
    assert_eq!(again.unwrap(), diff);
    assert_eq!(machine.events().await.len(), events.len());
    // Asked again, it is shown already: named, with nothing said but that
    // the Agent asked.
    let asked = tool(CommandId::new(), "workspaces.open_pane", changes()).await;
    assert_eq!(
        asked.unwrap(),
        json!({ "pane": diff["pane"], "new": false })
    );
    assert_eq!(machine.events().await.len(), events.len() + 1);
    assert_eq!(machine.list().await["workspaces"], window["workspaces"]);
    assert_eq!(tab.list().await["workspaces"], shown["workspaces"]);

    // `panes` names it once, as the Agent's own.
    let listed = |seen: &Value, pane: &Value| -> Vec<Value> {
        let panes = panes(seen).into_iter();
        panes.filter(|listed| listed["id"] == *pane).collect()
    };
    let seen = tool(CommandId::new(), "workspaces.panes", json!({})).await;
    let seen = seen.unwrap();
    let named = listed(&seen, &diff["pane"]);
    assert_eq!(named.len(), 1);
    assert_eq!(named[0]["yours"], true);
    // And the tab's own Pane of the Task, which the window has not.
    assert_eq!(listed(&seen, &in_tab["pane"]).len(), 1);

    // Beside a Pane only the tab has, it opens there beside it, and in
    // the window where the Flow says.
    let file = showing("files.file", json!({ "path": "notes.md" }));
    let mut beside = file.clone();
    beside["beside"] = json!({ "pane": in_tab["pane"], "side": "left" });
    let file = tool(CommandId::new(), "workspaces.open_pane", beside).await;
    let file = file.unwrap();
    for list in [machine.list().await, tab.list().await] {
        assert!(ids(&list).contains(&file["pane"]));
    }
    let shown = tab.list().await;
    let columns = shown["workspaces"][0]["columns"].as_array().unwrap();
    let at = |pane: &Value| columns.iter().position(|c| c["panes"][0]["id"] == *pane);
    assert_eq!(at(&file["pane"]).unwrap() + 1, at(&in_tab["pane"]).unwrap());

    // A move reaches both, each with its own event.
    let said = machine.events().await.len();
    let moving = json!({ "pane": diff["pane"],
        "beside": { "pane": file["pane"], "side": "below" } });
    let moved = tool(CommandId::new(), "workspaces.move_own", moving).await;
    moved.unwrap();
    for list in [machine.list().await, tab.list().await] {
        assert_eq!(
            column_of(&list, &diff["pane"]),
            column_of(&list, &file["pane"])
        );
    }
    let events = machine.events().await;
    let devices: Vec<_> = (events[said..].iter())
        .map(|(kind, said)| (&kind[..], said.get("device").cloned()))
        .collect();
    assert_eq!(
        devices,
        [("moved", None), ("moved", Some(json!(tab.device)))]
    );

    // The Person closes it in the window: the tab's is the Agent's still,
    // listed once, and its close reaches it there.
    let closed = machine.command("workspaces.close", json!({ "pane": diff["pane"] }));
    closed.await.unwrap();
    let seen = tool(CommandId::new(), "workspaces.panes", json!({})).await;
    assert_eq!(listed(&seen.unwrap(), &diff["pane"]).len(), 1);
    let said = machine.events().await.len();
    let close = |pane: &Value| {
        let pane = json!({ "pane": pane });
        tool(CommandId::new(), "workspaces.close_own", pane)
    };
    close(&diff["pane"]).await.unwrap();
    assert!(!ids(&tab.list().await).contains(&diff["pane"]));
    let events = machine.events().await;
    assert_eq!(events.len(), said + 1);
    assert_eq!(events[said].1["device"], json!(tab.device));
    // A close reaches both too.
    close(&file["pane"]).await.unwrap();
    for list in [machine.list().await, tab.list().await] {
        assert!(!ids(&list).contains(&file["pane"]));
    }
    assert_eq!(machine.events().await.len(), said + 3);

    // Gone from each, it is no Pane; and one the Person opened, on any
    // device, is not the Agent's to close.
    assert_eq!(close(&file["pane"]).await.unwrap_err().code, Code::NotFound);
    assert_eq!(
        close(&in_tab["pane"]).await.unwrap_err().code,
        Code::Forbidden
    );
    assert_eq!(away.list().await["workspaces"], unshown);
}

#[tokio::test]
async fn an_arrangement_that_cannot_be_read_keeps_no_agents_pane_from_the_rest() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let machine = Machine::open(root.path(), owner).await;
    let work = machine.project("Work").await;
    let (agent, thread) = (AgentId::new(), Uuid::now_v7());
    let (tab, broken) = (machine.at(DeviceId::new()), machine.at(DeviceId::new()));
    let task = json!({ "project": work, "kind": "agents.task", "args": { "thread": thread } });
    for device in [&tab, &broken] {
        let shown = device.command("workspaces.open", task.clone());
        shown.await.unwrap();
    }
    let (tab, broken) = (tab.device, broken.device);
    machine.close(root.path()).await;
    let state = root.path().join("state/machine");
    let kept = std::fs::read_dir(&state).unwrap().flatten();
    let db = kept.map(|file| file.path()).find(|path| {
        let sql = rusqlite::Connection::open(path);
        sql.is_ok_and(|sql| {
            sql.execute(
                "UPDATE workspaces_arrangements SET workspaces = 'no json' WHERE device = ?1",
                [broken.to_string()],
            )
            .is_ok_and(|rows| rows == 1)
        })
    });
    assert!(db.is_some(), "the machine's database holds the row");

    let machine = Machine::open(root.path(), owner).await;
    let caller = agent_in(agent, work, thread);
    let opened = machine.answer_from(CommandId::new(), caller, "workspaces.open_pane", changes());
    let opened = opened.await.unwrap().value;
    for list in [machine.list().await, machine.at(tab).list().await] {
        assert!(ids(&list).contains(&opened["pane"]));
    }
    let seen = machine.agent(agent, work, "workspaces.panes", json!({}));
    assert!(!panes(&seen.await.unwrap()).is_empty());
}

/// Removes `device`, as the devices say it, and waits until the
/// workspaces heard.
async fn removed(machine: &Machine, device: &Value) {
    let remove = machine.command("network.remove", json!({ "device": device }));
    remove.await.unwrap();
    heard(machine).await;
}

/// Says that `was` is known by the ID `now`, as the devices say it, and
/// waits until the workspaces heard.
async fn id_changed(machine: &Machine, was: DeviceId, now: DeviceId) {
    let change = json!({ "device": was, "now": now });
    let change = machine.command("network.id_changed", change);
    change.await.unwrap();
    heard(machine).await;
}

/// Waits until the workspaces heard all the devices said.
async fn heard(machine: &Machine) {
    let remove = |device: &Value| machine.command("network.remove", json!({ "device": device }));
    // The workspaces hear in the log's order, so once a device with an
    // arrangement, removed after it, has none, they heard this one too.
    let last = machine.at(DeviceId::new());
    last.open("last").await;
    remove(&json!(last.device)).await.unwrap();
    for _ in 0..500 {
        if ids(&last.list().await).is_empty() {
            return;
        }
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
    panic!("the workspaces did not hear that a device was removed");
}

/// How many rows the machine's database keeps for `device` in `table`,
/// read with the machine closed.
fn rows_of(root: &Path, table: &str, device: &str) -> i64 {
    let kept = std::fs::read_dir(root.join("state/machine")).unwrap();
    let rows = kept.flatten().find_map(|file| {
        let sql = rusqlite::Connection::open(file.path()).ok()?;
        let count = format!("SELECT count(*) FROM {table} WHERE device = ?1");
        sql.query_row(&count, [device], |row| row.get(0)).ok()
    });
    rows.expect("the machine's database holds the table")
}

#[tokio::test]
async fn a_removed_device_takes_its_arrangement_with_it() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let machine = Machine::open(root.path(), owner).await;
    let (tab, other) = (machine.at(DeviceId::new()), machine.at(DeviceId::new()));
    let first = tab.list().await;

    // The tab has an arrangement, some of it set aside, and a position of
    // another machine's log it placed through; the window and another
    // device have theirs.
    tab.open("a").await;
    tab.command("workspaces.set_aside", json!({}))
        .await
        .unwrap();
    tab.open("b").await;
    let asked = json!({ "from": ProjectId::new(), "at": 5, "by": AgentId::new(),
        "thread": Uuid::now_v7(), "project": ProjectId::new(), "kind": "git.diff",
        "args": { "scope": { "kind": "changes" } } });
    tab.command("workspaces.place_asked", asked).await.unwrap();
    let pane = json!({ "project": ProjectId::new(), "kind": "browser.browser",
        "args": { "url": "w" } });
    machine.command("workspaces.open", pane).await.unwrap();
    other.open("o").await;
    let (window, others) = (machine.list().await, other.list().await);
    let said = machine.events().await;

    removed(&machine, &json!(tab.device)).await;

    // Paired anew under that ID it would start empty, as a device new
    // here, with nothing set aside; and no event says so.
    let (tab, other) = (tab.device, other.device);
    let anew = machine.at(tab).list().await;
    assert_eq!(anew["workspaces"], first["workspaces"]);
    assert_eq!(anew["aside"], Value::Null);
    // The window's own and another device's are as they were, also after
    // a removal that names no device: this machine's own window's row is
    // kept under no device's ID.
    removed(&machine, &json!("here")).await;
    removed(&machine, &json!(DeviceId::new())).await;
    assert_eq!(machine.list().await["workspaces"], window["workspaces"]);
    assert_eq!(
        machine.at(other).list().await["workspaces"],
        others["workspaces"]
    );
    let after = machine.events().await;
    // But for the three devices `removed` opens a Pane on, to wait by.
    assert_eq!(after.len(), said.len() + 3);
    assert!(after[said.len()..].iter().all(|(kind, _)| kind == "opened"));

    machine.close(root.path()).await;
    for table in ["workspaces_arrangements", "workspaces_placed"] {
        assert_eq!(rows_of(root.path(), table, &tab.to_string()), 0);
    }
    assert_eq!(rows_of(root.path(), "workspaces_arrangements", "here"), 1);
    let kept = rows_of(root.path(), "workspaces_arrangements", &other.to_string());
    assert_eq!(kept, 1);
    // Heard once: after a restart nothing goes again.
    let machine = Machine::open(root.path(), owner).await;
    machine.at(tab).open("c").await;
    removed(&machine, &json!(DeviceId::new())).await;
    assert_eq!(ids(&machine.at(tab).list().await).len(), 1);
}

#[tokio::test]
async fn a_device_known_by_another_id_has_its_arrangement_there_and_none_by_the_one_before() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let machine = Machine::open(root.path(), owner).await;
    let (was, now) = (machine.at(DeviceId::new()), machine.at(DeviceId::new()));
    // One Pane set aside, one that stands, and one another machine's Agent
    // asked for, placed beside its Task.
    was.open("a").await;
    was.command("workspaces.set_aside", json!({}))
        .await
        .unwrap();
    let thread = Uuid::now_v7();
    let there = ProjectId::new();
    let task = json!({ "project": there, "kind": "agents.task", "args": { "thread": thread } });
    was.command("workspaces.open", task).await.unwrap();
    let asked = |at: i64| {
        json!({ "from": there, "at": at, "by": AgentId::new(), "thread": thread,
            "project": there, "kind": "git.diff", "args": { "scope": { "kind": "changes" } } })
    };
    let placed = was.command("workspaces.place_asked", asked(5)).await;
    assert_eq!(placed.unwrap()["new"], true);
    let kept = was.list().await;
    assert_eq!(ids(&kept).len(), 2);
    let before = machine.said().await.len();

    id_changed(&machine, was.device, now.device).await;

    // All of it stands by the new ID, and a window there is told so.
    let list = now.list().await;
    assert_eq!(list["workspaces"], kept["workspaces"]);
    assert_eq!(list["aside"], kept["aside"]);
    assert_ne!(list["aside"], Value::Null);
    let said = machine.said().await.split_off(before);
    let said: Vec<_> = (said.iter())
        .filter(|(_, said)| [json!(was.device), json!(now.device)].contains(&said["device"]))
        .collect();
    let kinds: Vec<_> = (said.iter())
        .map(|(kind, said)| (kind.as_str(), &said["device"]))
        .collect();
    let (from, to) = (json!(was.device), json!(now.device));
    // Each Pane stands there before it leaves here, so what it shows has
    // one at each moment.
    let mut each = vec![("pane.shown", &to); 3];
    each.push(("came", &to));
    each.extend([("pane.left", &from); 3]);
    assert_eq!(kinds, each);
    assert_eq!(said[3].1["workspaces"], kept["workspaces"]);
    assert_eq!(said[3].1["aside"], kept["aside"]);

    // A session still in by the ID before makes no arrangement there
    // again, whatever it asks, nor once its device's ID before goes.
    let before = machine.said().await.len();
    let pane = json!({ "project": there, "kind": "browser.browser", "args": { "url": "late" } });
    for (method, params) in [
        ("workspaces.open", pane),
        ("workspaces.place_asked", asked(6)),
        ("workspaces.set_aside", json!({})),
        ("workspaces.tidy", json!({ "projects": [] })),
    ] {
        let refused = was.command(method, params).await.unwrap_err();
        assert_eq!(refused.code, Code::Conflict, "{method}");
    }
    assert_eq!(machine.said().await.len(), before);
    assert_eq!(ids(&was.list().await), [] as [Value; 0]);

    // What was placed here already is not placed anew there.
    let again = now.command("workspaces.place_asked", asked(5)).await;
    assert_eq!(again.unwrap()["new"], false);
    assert_eq!(now.list().await["workspaces"], kept["workspaces"]);

    let (was, now) = (was.device, now.device);
    removed(&machine, &json!(was)).await;
    assert_eq!(
        machine.at(now).list().await["workspaces"],
        kept["workspaces"]
    );
    machine.close(root.path()).await;
    for table in [
        "workspaces_arrangements",
        "workspaces_placed",
        "workspaces_was",
    ] {
        assert_eq!(rows_of(root.path(), table, &was.to_string()), 0, "{table}");
    }
}

#[tokio::test]
async fn what_a_device_placed_by_its_new_id_first_stays_under_what_comes_with_it() {
    let root = tempfile::tempdir().unwrap();
    let machine = Machine::open(root.path(), PersonId::new()).await;
    let (was, now) = (machine.at(DeviceId::new()), machine.at(DeviceId::new()));
    let long = was.open("a").await["pane"].clone();
    was.command("workspaces.take", json!({ "workspaces": [] }))
        .await
        .unwrap();
    // Its page came in again and opened a Pane before the change is heard.
    let late = now.open("b").await["pane"].clone();
    let before = machine.said().await.len();

    id_changed(&machine, was.device, now.device).await;
    assert_eq!(ids(&now.list().await), [long.clone(), late.clone()]);
    assert_eq!(ids(&was.list().await), [] as [Value; 0]);
    let said = machine.said().await.split_off(before);
    let said: Vec<_> = (said.iter())
        .filter(|(kind, _)| STOOD.contains(&kind.as_str()))
        .take(2)
        .map(|(kind, said)| (kind.as_str(), &said["pane"], &said["device"]))
        .collect();
    let (from, to) = (json!(was.device), json!(now.device));
    assert_eq!(
        said,
        [("pane.shown", &long, &to), ("pane.left", &long, &from)]
    );

    // It was given its first Pane once, also where it stands by none now.
    for pane in [&long, &late] {
        let close = json!({ "pane": pane });
        now.command("workspaces.close", close).await.unwrap();
    }
    // Known by the first ID again, it goes on there.
    id_changed(&machine, now.device, was.device).await;
    let taken = was.command("workspaces.take", json!({ "workspaces": [] }));
    assert_eq!(taken.await.unwrap_err().code, Code::Conflict);
    was.open("c").await;
    assert_eq!(ids(&was.list().await).len(), 1);
    let pane = json!({ "project": ProjectId::new(), "kind": "browser.browser",
        "args": { "url": "late" } });
    let refused = now.command("workspaces.open", pane).await.unwrap_err();
    assert_eq!(refused.code, Code::Conflict);
}

#[tokio::test]
async fn a_pane_one_device_shows_already_has_its_id_on_every_device() {
    let root = tempfile::tempdir().unwrap();
    let machine = Machine::open(root.path(), PersonId::new()).await;
    let work = machine.project("Work").await;
    let (agent, thread) = (AgentId::new(), Uuid::now_v7());
    let tab = machine.at(DeviceId::new());
    let tool = |method: &'static str, params: Value| {
        let caller = agent_in(agent, work, thread);
        let answer = machine.answer_from(CommandId::new(), caller, method, params);
        async { answer.await.map(|answer| answer.value) }
    };
    // Both show the Agent's Task, and the tab the Diff, which the Person
    // opened there.
    let task = json!({ "project": work, "kind": "agents.task", "args": { "thread": thread } });
    let in_window = machine.command("workspaces.open", task.clone()).await;
    tab.command("workspaces.open", task).await.unwrap();
    let mut diff = changes();
    diff["project"] = json!(work);
    let theirs = tab.command("workspaces.open", diff).await.unwrap();
    let shown = tab.list().await;

    // The Agent opens the Diff: new in the window, under the ID it has in
    // the tab, which stays as it was.
    let opened = tool("workspaces.open_pane", changes()).await.unwrap();
    assert_eq!(opened, json!({ "pane": theirs["pane"], "new": true }));
    let window = machine.list().await;
    assert_eq!(
        group_of(&window, &opened["pane"]),
        group_of(&window, &in_window.unwrap()["pane"])
    );
    assert_eq!(tab.list().await["workspaces"], shown["workspaces"]);
    // One Pane to the Agent: listed once, its own, the one it opened.
    let seen = tool("workspaces.panes", json!({})).await.unwrap();
    let diffs: Vec<_> = (panes(&seen).into_iter())
        .filter(|pane| pane["kind"] == "git.diff")
        .collect();
    assert_eq!(diffs.len(), 1);
    assert_eq!(
        (&diffs[0]["id"], &diffs[0]["yours"]),
        (&opened["pane"], &json!(true))
    );
    // Its close takes the one it opened, and leaves the Person's.
    let close = json!({ "pane": opened["pane"] });
    tool("workspaces.close_own", close).await.unwrap();
    assert!(!ids(&machine.list().await).contains(&opened["pane"]));
    assert_eq!(tab.list().await["workspaces"], shown["workspaces"]);
}

#[tokio::test]
async fn an_agents_command_sent_again_after_a_close_on_one_device_places_nothing() {
    let root = tempfile::tempdir().unwrap();
    let machine = Machine::open(root.path(), PersonId::new()).await;
    let work = machine.project("Work").await;
    let (agent, thread) = (AgentId::new(), Uuid::now_v7());
    let tab = machine.at(DeviceId::new());
    let task = json!({ "project": work, "kind": "agents.task", "args": { "thread": thread } });
    machine
        .command("workspaces.open", task.clone())
        .await
        .unwrap();
    tab.command("workspaces.open", task).await.unwrap();
    let command = CommandId::new();
    let open = || {
        let caller = agent_in(agent, work, thread);
        machine.answer_from(command, caller, "workspaces.open_pane", changes())
    };
    let first = open().await.unwrap();
    for list in [machine.list().await, tab.list().await] {
        assert!(ids(&list).contains(&first.value["pane"]));
    }

    // The Person closes it in the tab, and the command comes again: its
    // receipt answers before the workspaces see it, as the first time,
    // with the same place in the log, and the tab keeps it closed.
    let close = json!({ "pane": first.value["pane"] });
    tab.command("workspaces.close", close).await.unwrap();
    let (window, shown) = (machine.list().await, tab.list().await);
    let said = machine.events().await;
    assert_eq!(open().await.unwrap(), first);
    assert_eq!(machine.events().await, said);
    assert_eq!(machine.list().await, window);
    assert_eq!(tab.list().await, shown);
    assert!(!ids(&shown).contains(&first.value["pane"]));
}

/// Makes a Copy as an empty folder, for a Project's Copies to be there.
struct Folders;

#[async_trait::async_trait]
impl Copier for Folders {
    async fn takes(&self, _: &Path, _: Arc<dyn Environment>) -> Result<(), Refusal> {
        Ok(())
    }

    async fn make(
        &self,
        _: &Path,
        _: Arc<dyn Environment>,
        folder: &Path,
        _: &str,
    ) -> Result<Made, Refusal> {
        std::fs::create_dir_all(folder).unwrap();
        Ok(Made::default())
    }

    async fn again(
        &self,
        _: &Path,
        _: Arc<dyn Environment>,
        copy: &ProjectCopy,
    ) -> Result<(), Refusal> {
        std::fs::create_dir_all(&copy.folder).unwrap();
        Ok(())
    }

    async fn lost(&self, _: &ProjectCopy, _: Arc<dyn Environment>) -> Result<Lost, Refusal> {
        Ok(Lost::default())
    }

    async fn remove(
        &self,
        _: &Path,
        _: Arc<dyn Environment>,
        copy: &ProjectCopy,
        _: bool,
    ) -> Result<(), Refusal> {
        std::fs::remove_dir_all(&copy.folder).map_err(|error| Refusal::invalid(error.to_string()))
    }
}

/// A file an Agent opens by a relative path from a session in a Copy is
/// that Copy's, and from one in the Project's folder that folder's,
/// written whole, and not held there, as no Project holds a file's path;
/// a whole path stays as given (ADR 0145, decision 10).
#[tokio::test]
async fn a_file_an_agent_opens_by_a_relative_path_is_of_the_folder_it_works_in() {
    let root = tempfile::tempdir().unwrap();
    let machine = Machine::open(root.path(), PersonId::new()).await;
    let work = machine.project("Work").await;
    let made = json!({ "project": work, "name": "quiet-3f2a" });
    let copy: ProjectCopy =
        serde_json::from_value(machine.command("projects.copy", made).await.unwrap()).unwrap();
    std::fs::write(copy.folder.join("notes.md"), "copy\n").unwrap();
    let agent = AgentId::new();
    let open = |caller: Caller, path: &str| {
        let ask = json!({ "kind": "files.file", "args": { "path": path } });
        machine.answer_from(CommandId::new(), caller, "workspaces.open_pane", ask)
    };
    let shown = async |pane: &Value| {
        let seen = (machine.agent(agent, work, "workspaces.panes", json!({}))).await;
        let seen = panes(&seen.unwrap());
        let found = seen.iter().find(|one| one["id"] == *pane);
        found.expect("the Pane is shown")["args"]["path"].clone()
    };
    let in_copy = || Caller::agent(agent, work).in_copy("quiet-3f2a");
    let real = dunce::canonicalize(copy.folder.join("notes.md")).unwrap();
    let opened = open(in_copy(), "notes.md").await.unwrap().value;
    assert_eq!(shown(&opened["pane"]).await, json!(real));
    let up = open(in_copy(), "./../b.md").await.unwrap().value;
    let copies = real.parent().unwrap().parent().unwrap();
    assert_eq!(shown(&up["pane"]).await, json!(copies.join("b.md")));
    let whole = root.path().join("a.txt").display().to_string();
    let opened = open(in_copy(), &whole).await.unwrap().value;
    assert_eq!(shown(&opened["pane"]).await, json!(whole));
    // A `..` past a name may be past a link: it stays as its words are.
    let folder = machine.folder(work).await;
    let past = folder.join("a").join("..").join("b.md");
    for (asked, whole) in [("./b.md", folder.join("b.md")), ("a/../b.md", past)] {
        let plain = open(Caller::agent(agent, work), asked).await.unwrap();
        assert_eq!(shown(&plain.value["pane"]).await, json!(whole));
    }
    // Of no Project it stays as given: that folder moves as the Person
    // makes the Task a Project.
    let made = machine.command("projects.create", json!({ "scratch": true }));
    let none: ProjectId = serde_json::from_value(made.await.unwrap()["id"].clone()).unwrap();
    let thread = Uuid::now_v7();
    let task = json!({ "project": none, "kind": "agents.task", "args": { "thread": thread } });
    machine.command("workspaces.open", task).await.unwrap();
    let ask = || open(agent_in(agent, none, thread), "b.md");
    let loose = ask().await.unwrap();
    let list = panes(&machine.list().await["workspaces"]);
    let loose = list.iter().find(|pane| pane["id"] == loose.value["pane"]);
    assert_eq!(loose.unwrap()["args"]["path"], "b.md");
    // Made one, the file asked for again is that Pane still.
    let named = json!({ "project": none, "name": "Loose", "scratch": false });
    machine.command("projects.update", named).await.unwrap();
    let again = ask().await.unwrap().value;
    assert_eq!(again, json!({ "pane": loose.unwrap()["id"], "new": false }));
}

/// An Agent that asks for a file the Person has open beside its Task, by
/// whatever path, is told the Person's Pane, which stays as it is (#4197).
#[tokio::test]
async fn a_file_the_person_has_open_beside_the_task_is_the_pane_its_agent_is_told() {
    let dir = tempfile::tempdir().unwrap();
    let machine = Machine::open(dir.path(), PersonId::new()).await;
    let work = machine.project("Work").await;
    let whole = machine.folder(work).await.join("a.md");
    let as_was = json!({ "path": whole, "line": null, "wrap": true });
    let (one, two) = (Uuid::now_v7(), Uuid::now_v7());
    let person = async |kind: &str, args: Value, place: Option<Value>| {
        let mut open = json!({ "project": work, "kind": kind, "args": args });
        if let Some(place) = place {
            open["place"] = place;
        }
        machine.command("workspaces.open", open).await.unwrap()["pane"].clone()
    };
    let task = person("agents.task", json!({ "thread": one }), None).await;
    person("agents.task", json!({ "thread": two }), None).await;
    let beside = json!({ "to": "group", "pane": task });
    let mine = person("files.file", as_was.clone(), Some(beside)).await;
    let (first, second) = (AgentId::new(), AgentId::new());
    let agent = |thread: Uuid| if thread == one { first } else { second };
    let ask = async |thread: Uuid, args: Value| {
        let file = showing("files.file", args);
        let caller = agent_in(agent(thread), work, thread);
        let opened = machine.answer_from(CommandId::new(), caller, "workspaces.open_pane", file);
        opened.await.unwrap().value
    };

    let shown = json!({ "pane": mine, "new": false });
    assert_eq!(ask(one, json!({ "path": "a.md" })).await, shown);
    assert_eq!(
        ask(one, json!({ "path": whole, "line": null })).await,
        shown
    );
    // At a line it is not at, another opens there, once.
    let at = ask(one, json!({ "path": "a.md", "line": 7 })).await;
    assert_eq!(at["new"], true);
    let again = ask(one, json!({ "path": whole, "line": 7 })).await;
    assert_eq!(again, json!({ "pane": at["pane"], "new": false }));
    assert_eq!(ask(one, json!({ "path": "b.md" })).await["new"], true);
    // Another Task's Person would not see it there: it opens in its own
    // Group, once.
    let theirs = ask(two, json!({ "path": "a.md" })).await;
    assert_eq!(theirs["new"], true);
    let again = ask(two, json!({ "path": "a.md" })).await;
    assert_eq!(again, json!({ "pane": theirs["pane"], "new": false }));
    // With the very args of one there too, but for one this Agent opened
    // there itself, which it is told again.
    let same = ask(two, json!({ "path": "a.md", "line": 7 }));
    assert_eq!(same.await["new"], true);
    let mut there = showing("files.file", json!({ "path": "c.md" }));
    there["beside"] = json!({ "pane": mine, "side": "below" });
    let open_there = async || {
        let caller = agent_in(agent(two), work, two);
        let there = there.clone();
        let opened = machine.answer_from(CommandId::new(), caller, "workspaces.open_pane", there);
        opened.await.unwrap().value
    };
    let there = open_there().await;
    let again = json!({ "pane": there["pane"], "new": false });
    assert_eq!(open_there().await, again);
    let list = machine.list().await;
    assert_eq!(group_of(&list, &mine), group_of(&list, &task));
    assert_eq!(group_of(&list, &there["pane"]), group_of(&list, &task));
    assert_ne!(group_of(&list, &theirs["pane"]), group_of(&list, &task));

    let list = panes(&list["workspaces"]);
    let kept = list.iter().find(|pane| pane["id"] == mine).unwrap();
    assert_eq!(kept["args"], as_was);
}

/// A Diff in another Task's Group is not the one an Agent is told: its own
/// Task's Person would not see it. It opens in its own Group, once, and
/// one in no Group is told to any (#5465).
#[tokio::test]
async fn a_pane_in_another_tasks_group_is_not_the_one_an_agent_is_told() {
    let dir = tempfile::tempdir().unwrap();
    let machine = Machine::open(dir.path(), PersonId::new()).await;
    let work = machine.project("Work").await;
    let (one, two) = (Uuid::now_v7(), Uuid::now_v7());
    let person = async |kind: &str, args: Value| {
        let open = json!({ "project": work, "kind": kind, "args": args });
        machine.command("workspaces.open", open).await.unwrap()["pane"].clone()
    };
    let first = person("agents.task", json!({ "thread": one })).await;
    let second = person("agents.task", json!({ "thread": two })).await;
    let (ours, theirs) = (AgentId::new(), AgentId::new());
    let ask = async |thread: Uuid, open: Value| {
        let agent = if thread == one { ours } else { theirs };
        let caller = agent_in(agent, work, thread);
        let opened = machine.answer_from(CommandId::new(), caller, "workspaces.open_pane", open);
        opened.await.unwrap().value
    };
    let told = |opened: &Value| json!({ "pane": opened["pane"], "new": false });

    let diff = || showing("git.diff", json!({}));
    let mine = ask(one, diff()).await;
    let its = ask(two, diff()).await;
    assert_eq!((&mine["new"], &its["new"]), (&json!(true), &json!(true)));
    assert_eq!(ask(one, diff()).await, told(&mine));
    assert_eq!(ask(two, diff()).await, told(&its));
    let list = machine.list().await;
    assert_eq!(group_of(&list, &mine["pane"]), group_of(&list, &first));
    assert_eq!(group_of(&list, &its["pane"]), group_of(&list, &second));

    // One it put beside a Pane of the other's Group is its own still.
    let mut there = showing("git.diff", json!({ "turn": 1 }));
    there["beside"] = json!({ "pane": mine["pane"], "side": "below" });
    let put = ask(two, there.clone()).await;
    assert_eq!(put["new"], true);
    assert_eq!(ask(two, there).await, told(&put));

    // One the other's Group has is told where it asks to open beside it.
    let theirs = ask(one, showing("git.diff", json!({ "turn": 3 }))).await;
    let mut near = showing("git.diff", json!({ "turn": 3 }));
    near["beside"] = json!({ "pane": mine["pane"], "side": "below" });
    assert_eq!(ask(two, near).await, told(&theirs));

    // One its Person left in no Group is in every Task's sight.
    let loose = person("git.diff", json!({ "turn": 2 })).await;
    let list = machine.list().await;
    assert_eq!(group_of(&list, &loose), Value::Null);
    for thread in [one, two] {
        let asked = ask(thread, showing("git.diff", json!({ "turn": 2 }))).await;
        assert_eq!(asked, json!({ "pane": loose, "new": false }));
    }

    // So is one another Agent opened, moved out of its Group.
    let moved = ask(one, showing("git.diff", json!({ "turn": 4 }))).await["pane"].clone();
    let out = json!({ "pane": moved, "place": { "to": "workspace", "index": 0 } });
    machine.command("workspaces.move_pane", out).await.unwrap();
    assert_eq!(group_of(&machine.list().await, &moved), Value::Null);
    let asked = ask(two, showing("git.diff", json!({ "turn": 4 }))).await;
    assert_eq!(asked, json!({ "pane": moved, "new": false }));

    // A Task is the one there is, wherever it stands.
    assert_eq!(
        ask(two, on_thread(one)).await,
        json!({ "pane": first, "new": false })
    );

    // A Task taken out of its Group is told no other's either.
    let three = Uuid::now_v7();
    let third = person("agents.task", json!({ "thread": three })).await;
    let column = column_of(&machine.list().await, &third)["id"].clone();
    let out = json!({ "column": column, "toward": "right" });
    machine.command("workspaces.regroup", out).await.unwrap();
    assert_eq!(group_of(&machine.list().await, &third), Value::Null);
    let opened = ask(three, showing("git.diff", json!({ "turn": 3 }))).await;
    assert_eq!(opened["new"], true);

    // An Agent whose Task was put away is told its own still, and the
    // other's only where it has none.
    let away = json!({ "pane": second });
    machine.command("workspaces.close", away).await.unwrap();
    assert_eq!(ask(two, diff()).await, told(&its));
    let theirs = ask(one, showing("git.diff", json!({ "turn": 5 }))).await;
    let asked = ask(two, showing("git.diff", json!({ "turn": 5 }))).await;
    assert_eq!(asked, told(&theirs));
}

/// Two Tasks a tab shows both, and this machine's window neither or the
/// first alone: each Agent is told the Pane in its own card, and what
/// stands where its Task does not is not taken for it (#5465).
#[tokio::test]
async fn an_agent_is_told_the_pane_where_its_task_stands_on_any_device() {
    for here in [None, Some(0)] {
        let dir = tempfile::tempdir().unwrap();
        let machine = Machine::open(dir.path(), PersonId::new()).await;
        let work = machine.project("Work").await;
        let tab = machine.at(DeviceId::new());
        let threads = [(); 2].map(|()| Uuid::now_v7());
        let task = |at: usize| json!({ "project": work, "kind": "agents.task", "args": { "thread": threads[at] } });
        if let Some(at) = here {
            machine.command("workspaces.open", task(at)).await.unwrap();
        }
        let agents = [(); 2].map(|()| AgentId::new());
        let ask = async |at: usize| {
            let caller = agent_in(agents[at], work, threads[at]);
            let opened =
                machine.answer_from(CommandId::new(), caller, "workspaces.open_pane", changes());
            opened.await.unwrap().value
        };
        let mut leads = Vec::new();
        for at in [0, 1] {
            let lead = tab.command("workspaces.open", task(at)).await.unwrap();
            leads.push(lead["pane"].clone());
        }
        for at in [0, 1] {
            let told = ask(at).await;
            assert_eq!(told["new"], true, "{here:?} {at}");
            let list = tab.list().await;
            assert_eq!(group_of(&list, &told["pane"]), group_of(&list, &leads[at]));
            assert_eq!(ask(at).await, json!({ "pane": told["pane"], "new": false }));
        }
        // None is put beside another's where the Task has no card.
        let list = machine.list().await;
        let held = panes(&list["workspaces"]);
        let held = held.iter().filter(|pane| pane["kind"] == "git.diff");
        assert_eq!(held.count(), 1, "{here:?}");
    }
}

/// The Pane that opens where an Agent's Task stands does not take the ID
/// of another Task's, which shows the same on another device (#5465).
#[tokio::test]
async fn an_agents_pane_takes_no_id_of_another_tasks_on_another_device() {
    let dir = tempfile::tempdir().unwrap();
    let machine = Machine::open(dir.path(), PersonId::new()).await;
    let work = machine.project("Work").await;
    let tab = machine.at(DeviceId::new());
    let [(first, one), (second, two)] = [(); 2].map(|()| (AgentId::new(), Uuid::now_v7()));
    let task = |thread: Uuid| json!({ "project": work, "kind": "agents.task", "args": { "thread": thread } });
    let ask = async |agent, thread, open: Value| {
        let caller = agent_in(agent, work, thread);
        let opened = machine.answer_from(CommandId::new(), caller, "workspaces.open_pane", open);
        opened.await.unwrap().value["pane"].clone()
    };
    let on_tab = async |pane: &Value| ids(&tab.list().await).contains(pane);
    let diff = |turn: u64| showing("git.diff", json!({ "turn": turn }));

    machine.command("workspaces.open", task(one)).await.unwrap();
    tab.command("workspaces.open", task(two)).await.unwrap();
    let its = ask(first, one, diff(1)).await;
    let mine = ask(second, two, diff(1)).await;
    assert_ne!(mine, its);
    assert!(on_tab(&mine).await && !on_tab(&its).await);

    // What is no other Task's keeps its one ID on both: a Task, and what
    // the Person has in no Group.
    let other = json!({ "thread": Uuid::now_v7() });
    for (kind, args) in [("agents.task", other), ("git.diff", json!({ "turn": 2 }))] {
        let open = json!({ "project": work, "kind": kind, "args": args });
        let here = machine.command("workspaces.open", open).await.unwrap();
        assert_eq!(ask(second, two, showing(kind, args)).await, here["pane"]);
        assert!(on_tab(&here["pane"]).await, "{kind}");
    }

    // Nor does it take the ID of one it is told as it asks beside it,
    // where both Tasks stand.
    machine.command("workspaces.open", task(two)).await.unwrap();
    let its = ask(first, one, diff(3)).await;
    let mut near = diff(3);
    near["beside"] = json!({ "pane": its, "side": "below" });
    assert_eq!(ask(second, two, near).await, its);
    assert!(!on_tab(&its).await);
}

/// A Pane an Agent opens from a session in a Copy is in that Copy, when
/// its kind acts in the Project's folder (ADR 0145, decision 10).
#[tokio::test]
async fn a_pane_an_agent_opens_from_a_copy_is_in_that_copy() {
    let root = tempfile::tempdir().unwrap();
    let machine = Machine::open(root.path(), PersonId::new()).await;
    let work = machine.project("Work").await;
    let agent = AgentId::new();
    let open = |caller: Caller, kind: &'static str, args: Value| {
        let ask = json!({ "kind": kind, "args": args });
        machine.answer_from(CommandId::new(), caller, "workspaces.open_pane", ask)
    };
    let in_copy = || Caller::agent(agent, work).in_copy("quiet-3f2a");
    // Its args, as an Agent of its Project sees them: whole.
    let shown = async |pane: &Value| {
        let seen = (machine.agent(agent, work, "workspaces.panes", json!({}))).await;
        let seen = panes(&seen.unwrap());
        let found = seen.iter().find(|one| one["id"] == *pane);
        found.expect("the Pane is shown")["args"].clone()
    };
    // The Diff acts in the folder: it takes the session's Copy.
    let diff = open(in_copy(), "git.diff", json!({})).await.unwrap().value;
    assert_eq!(shown(&diff["pane"]).await["copy"], "quiet-3f2a");
    // Its pass names no other Copy, so neither do its Panes, whatever it
    // gave there; args that are no object become one. A kind that takes
    // no Copy, and a session in none, get none.
    for given in [
        json!({ "copy": "other", "file": "b" }),
        json!({ "copy": null, "file": "c" }),
    ] {
        let named = open(in_copy(), "git.diff", given).await.unwrap().value;
        assert_eq!(shown(&named["pane"]).await["copy"], "quiet-3f2a");
    }
    let none = open(in_copy(), "git.diff", Value::Null)
        .await
        .unwrap()
        .value;
    assert_eq!(shown(&none["pane"]).await, json!({ "copy": "quiet-3f2a" }));
    let file = json!({ "path": "/work/a.txt" });
    let plain = open(in_copy(), "files.file", file).await.unwrap().value;
    assert!(shown(&plain["pane"]).await.get("copy").is_none());
    // Placed for another machine's Agent, the Copy that machine's
    // workspaces wrote is not held against its kind's rule, which lets an
    // Agent give Files a folder alone: it gets as far as what this window
    // shows of another machine.
    let asked = json!({ "from": ProjectId::new(), "at": 1, "by": agent,
        "thread": uuid::Uuid::now_v7(), "project": work, "kind": "files.tree",
        "args": { "dir": "/work", "copy": "quiet-3f2a" } });
    let placed = machine.command("workspaces.place_asked", asked).await;
    assert_eq!(placed.unwrap_err().code, Code::Invalid, "not Forbidden");
    let outside = open(
        Caller::agent(agent, work),
        "git.diff",
        json!({ "file": "a" }),
    );
    let outside = outside.await.unwrap().value;
    assert!(shown(&outside["pane"]).await.get("copy").is_none());
}
