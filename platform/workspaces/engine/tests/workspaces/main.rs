//! The workspaces module through the kernel, as a window and the CLI use
//! it: in this machine's scope, its arrangement read at the log's position
//! and each change said in one event.

mod arrangements;
mod copies;
mod devices;
mod placement;
mod projects;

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

/// The IDs of the Panes `list` shows.
fn ids(list: &Value) -> Vec<Value> {
    let panes = panes(&list["workspaces"]);
    panes.iter().map(|pane| pane["id"].clone()).collect()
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
