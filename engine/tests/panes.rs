//! A terminal runs while a Pane shows it, on any device, and stops as the
//! last one leaves, with no window (P1-8): the workspaces say where each
//! Pane stands, and the terminal hears them. Each road a Pane leaves by
//! is a case, and a move is none.
#![cfg(unix)]

use banda_environments::{Local, Recorded};
use banda_kernel::{
    Call, Caller, CommandId, DeviceId, Kernel, Kind, Module, Participant, PersonId, ProjectId,
    Refusal, Right, Scope,
};
use banda_network::{NetworkModule, Paired};
use banda_terminal::Terminals;
use banda_terminal::model::TerminalId;
use banda_workspaces::Workspaces;
use serde_json::{Value, json};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

/// A fact by its kind's string, at version 1, as a fake part writes
/// another part's: a test's own declaration ([`banda_kernel::Declared`]).
struct Raw<'a>(&'a str, &'a Value);

impl banda_kernel::Declared for Raw<'_> {
    fn declared(self) -> Result<(String, u32, Value), banda_kernel::Error> {
        Ok((self.0.to_owned(), 1, self.1.clone()))
    }
}

/// The network, as much of it as the workspaces hear: `removed` says in
/// the machine's log that the device, or the machine, it names was removed.
struct Network;

#[async_trait::async_trait]
impl Module for Network {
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

    async fn call(&self, call: Call, _: &str, params: Value) -> Result<Value, Refusal> {
        let by = call.participant();
        call.command(move |tx| {
            tx.say(Raw("removed", &Value::Null), params["device"].as_str(), by)?;
            Ok(Value::Null)
        })
        .await
    }
}

/// A machine with the terminals and the workspaces, and one Project.
struct Machine {
    kernel: Arc<Kernel>,
    owner: PersonId,
    project: ProjectId,
    /// The ID its words arrive by at another machine's door.
    key: DeviceId,
    /// The network it is in, of one that has the real one.
    network: Option<Paired>,
    _root: tempfile::TempDir,
}

impl Machine {
    async fn new() -> Machine {
        let root = tempfile::tempdir().unwrap();
        Machine::with(root, PersonId::new(), DeviceId::new(), Network, None).await
    }

    /// One with the network as it is, its words arriving by its host key.
    async fn in_a_network() -> Machine {
        let (root, owner) = (tempfile::tempdir().unwrap(), PersonId::new());
        let paired = Paired::open(&root.path().join("network"), owner).unwrap();
        let key = DeviceId::of_machine(&paired.host_key_text());
        let network = NetworkModule::new(paired.clone(), 0);
        Machine::with(root, owner, key, network, Some(paired)).await
    }

    async fn with(
        root: tempfile::TempDir,
        owner: PersonId,
        key: DeviceId,
        module: impl Module,
        network: Option<Paired>,
    ) -> Machine {
        let kernel = Kernel::builder(
            root.path().join("projects"),
            root.path().join("data"),
            owner,
        )
        .machine(root.path().join("state/machine"))
        .environment(Recorded::new(Local))
        .module(Terminals::new())
        .module(Workspaces::new())
        .module(module)
        .open()
        .await
        .unwrap();
        let person = Participant::Person(owner);
        let made = kernel.call(
            person,
            "projects.create",
            None,
            Some(CommandId::new()),
            json!({ "name": "Work" }),
        );
        let project = serde_json::from_value(made.await.unwrap()["id"].clone()).unwrap();
        Machine {
            kernel,
            owner,
            project,
            key,
            network,
            _root: root,
        }
    }

    fn host_key(&self) -> String {
        self.network.as_ref().unwrap().host_key_text()
    }

    /// Takes in what the network's log says elsewhere; answers its own.
    async fn takes(&self, entries: &Value) -> Value {
        let entries = json!({ "entries": entries });
        self.call(None, "network.take", None, entries).await
    }

    /// Joins the network of `to`; answers its log.
    async fn joins(&self, to: &Machine) -> Value {
        let admit = json!({ "host_key": self.host_key(), "name": "another" });
        let log = to.call(None, "network.admit", None, admit).await;
        let join = json!({ "entries": log });
        let joined = self.call(None, "network.join", None, join).await;
        to.takes(&joined["entries"]).await
    }

    /// The Person, on `device`; with none, on this machine's own window.
    fn caller(&self, device: Option<DeviceId>) -> Caller {
        let person = Caller::from(Participant::Person(self.owner));
        match device {
            Some(device) => person.on(device),
            None => person,
        }
    }

    async fn call(
        &self,
        device: Option<DeviceId>,
        method: &str,
        project: Option<ProjectId>,
        params: Value,
    ) -> Value {
        let caller = self.caller(device);
        let answer = self
            .kernel
            .answer(caller, method, project, Some(CommandId::new()), params);
        answer.await.unwrap().value
    }

    /// A terminal of the Project, running a shell that waits.
    async fn terminal(&self) -> TerminalId {
        let terminal = TerminalId::new();
        let open = json!({
            "terminal": terminal, "program": "sh", "args": ["-c", "sleep 600"],
            "size": { "cols": 80, "rows": 24 },
        });
        self.call(None, "terminal.open", Some(self.project), open)
            .await;
        terminal
    }

    /// Places a Pane of `terminal` in the arrangement of `device`.
    async fn show(&self, device: Option<DeviceId>, terminal: TerminalId) -> Value {
        self.show_of(device, self.project, terminal).await
    }

    /// Places a Pane of `terminal`, of `project`, maybe another machine's.
    async fn show_of(
        &self,
        device: Option<DeviceId>,
        project: ProjectId,
        terminal: TerminalId,
    ) -> Value {
        let pane = json!({ "project": project, "kind": "terminal.terminal",
            "args": { "terminal": terminal } });
        self.call(device, "workspaces.open", None, pane).await["pane"].clone()
    }

    /// Places a Task's Pane of `kind`, and one of `terminal` in its Group.
    async fn beside(&self, kind: &str, terminal: TerminalId) -> [Value; 2] {
        let thread = json!({ "project": self.project, "kind": kind,
            "args": { "thread": "one" }, "grouped": true });
        let thread = self.call(None, "workspaces.open", None, thread).await["pane"].clone();
        let shell = json!({ "project": self.project, "kind": "terminal.terminal",
            "args": { "terminal": terminal }, "place": { "to": "group", "pane": thread } });
        let shell = self.call(None, "workspaces.open", None, shell).await["pane"].clone();
        [thread, shell]
    }

    /// Reaches `to`'s machine from now on, while the flag this answers is
    /// not set.
    fn reaches(&self, to: &Machine) -> Arc<AtomicBool> {
        let away = Arc::new(AtomicBool::new(false));
        self.kernel.reaches(Arc::new(Road {
            to: to.kernel.clone(),
            owner: to.owner,
            as_device: self.key,
            away: away.clone(),
        }));
        away
    }

    /// Whether `terminal` still runs.
    async fn runs(&self, terminal: TerminalId) -> bool {
        let person = Participant::Person(self.owner);
        let seen = self.kernel.call(
            person,
            "terminal.seen",
            Some(self.project),
            None,
            json!({ "terminal": terminal }),
        );
        seen.await.is_ok()
    }

    /// Waits until `terminal` stops, or says it did not.
    async fn stops(&self, terminal: TerminalId) {
        for _ in 0..200 {
            if !self.runs(terminal).await {
                return;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        panic!("the terminal still runs");
    }

    /// Waits a moment for what the terminal hears, then says it runs.
    async fn still_runs(&self, terminal: TerminalId) {
        tokio::time::sleep(Duration::from_millis(300)).await;
        assert!(self.runs(terminal).await, "the terminal stopped");
    }
}

#[tokio::test]
async fn two_panes_on_one_shell_on_two_devices_keep_it_until_the_last_closes() {
    let machine = Machine::new().await;
    let (mac, tab) = (Some(DeviceId::new()), Some(DeviceId::new()));
    let terminal = machine.terminal().await;
    let on_mac = machine.show(mac, terminal).await;
    let on_tab = machine.show(tab, terminal).await;

    machine
        .call(mac, "workspaces.close", None, json!({ "pane": on_mac }))
        .await;
    machine.still_runs(terminal).await;
    machine
        .call(tab, "workspaces.close", None, json!({ "pane": on_tab }))
        .await;
    machine.stops(terminal).await;
}

#[tokio::test]
async fn a_move_and_a_set_aside_keep_it_and_new_args_let_the_old_one_go() {
    let machine = Machine::new().await;
    let terminal = machine.terminal().await;
    let pane = machine.show(None, terminal).await;

    // A move keeps the Pane.
    let place = json!({ "pane": pane, "place": { "to": "workspace", "index": 0 } });
    machine
        .call(None, "workspaces.move_pane", None, place)
        .await;
    machine.still_runs(terminal).await;

    // Set aside, the Pane comes back: it never left.
    machine
        .call(None, "workspaces.set_aside", None, json!({}))
        .await;
    machine.still_runs(terminal).await;
    machine
        .call(None, "workspaces.bring_back", None, json!({}))
        .await;
    machine.still_runs(terminal).await;

    // New args that show the same shell, as a line typed: it stays.
    let args = json!({ "pane": pane, "args": { "terminal": terminal, "line": "ls" } });
    machine.call(None, "workspaces.update", None, args).await;
    machine.still_runs(terminal).await;

    // The same Pane on another shell: the first has no Pane any more.
    let other = machine.terminal().await;
    let args = json!({ "pane": pane, "args": { "terminal": other } });
    machine.call(None, "workspaces.update", None, args).await;
    machine.stops(terminal).await;
    machine.still_runs(other).await;
}

#[tokio::test]
async fn a_device_removed_takes_its_panes_and_a_shell_no_pane_showed_runs_on() {
    let machine = Machine::new().await;
    let tab = DeviceId::new();
    let shown = machine.terminal().await;
    let alone = machine.terminal().await;
    machine.show(Some(tab), shown).await;

    machine
        .call(None, "network.removed", None, json!({ "device": tab }))
        .await;
    machine.stops(shown).await;
    // One opened from the CLI, which no Pane ever showed, is not touched.
    machine.still_runs(alone).await;
}

#[tokio::test]
async fn a_task_deleted_closes_its_thread_s_pane_and_a_terminal_its_group_shows_runs_on() {
    let machine = Machine::new().await;
    let terminal = machine.terminal().await;
    let [thread, shell] = machine.beside("agents.thread", terminal).await;

    // A Task deleted puts away the Panes that show it (`pane.put-away`):
    // its Thread's, and not the terminal beside it in its Group, which
    // still shows its shell.
    machine
        .call(None, "workspaces.close", None, json!({ "pane": thread }))
        .await;
    machine.still_runs(terminal).await;
    // Its Person closes that Pane too, and the shell stops.
    machine
        .call(None, "workspaces.close", None, json!({ "pane": shell }))
        .await;
    machine.stops(terminal).await;
}

/// A Pane that goes with its Task to another Project shows a fresh shell
/// there: the one it showed stops, on the machine it runs on (#2639).
#[tokio::test]
async fn a_pane_that_goes_to_another_project_lets_its_shell_go() {
    let machine = Machine::new().await;
    let terminal = machine.terminal().await;
    let [_, shell] = machine.beside("agents.task", terminal).await;

    // The Project it goes to is another machine's: known by its ID alone.
    let to = ProjectId::new();
    let follow = json!({
        "thread": "one", "from": machine.project, "to": to,
        "projects": [machine.project, to], "leads": ["agents.task"],
        "panes": [{ "pane": shell, "args": { "terminal": null } }],
    });
    machine.call(None, "workspaces.follow", None, follow).await;
    machine.stops(terminal).await;
}

/// The road from one machine to another's door, as a machine of the
/// network comes in by its key (`as_device`): `away` while it does not
/// answer.
struct Road {
    to: Arc<Kernel>,
    owner: PersonId,
    as_device: DeviceId,
    away: Arc<AtomicBool>,
}

#[async_trait::async_trait]
impl banda_kernel::Machines for Road {
    async fn bring(
        &self,
        bring: banda_kernel::Bring,
        _: u32,
    ) -> Result<Value, banda_kernel::NotBrought> {
        if self.away.load(Ordering::SeqCst) {
            return Err(banda_kernel::machine_away().into());
        }
        let caller = Caller {
            carried: Some(bring.carried),
            ..Caller::from(Participant::Person(self.owner))
                .on(self.as_device)
                .as_guest(ProjectId::new(), banda_kernel::access::GuestFor::Network)
        };
        let answer = self.to.answer_in(
            caller,
            &bring.method,
            Some(bring.to),
            None,
            bring.command,
            None,
            bring.params,
        );
        answer.await.map(|answer| answer.value).map_err(Into::into)
    }

    async fn gather(&self, _: banda_kernel::Gather, _: u32) -> Vec<banda_kernel::Gathered> {
        Vec::new()
    }
}

/// A Pane of arc's shell on the Mac holds it on arc as arc's own does:
/// the Mac says where it stands, in its own name (ADR 0182), and arc
/// keeps it by the Mac's key. A close while arc is away waits, and lets
/// go once arc is back (#2447, P1-8b).
#[tokio::test]
async fn a_pane_of_another_machine_holds_its_shell_there_and_its_close_waits_while_it_is_away() {
    let (arc, mac) = (Machine::new().await, Machine::new().await);
    let away = mac.reaches(&arc);
    let terminal = arc.terminal().await;
    let on_arc = arc.show(None, terminal).await;
    let on_mac = mac.show_of(None, arc.project, terminal).await;
    // The Mac's word goes from its outbox, a moment after.
    tokio::time::sleep(Duration::from_millis(1500)).await;

    // Closed on arc, the Mac's Pane still holds it.
    let close = |pane: &Value| json!({ "pane": pane });
    arc.call(None, "workspaces.close", None, close(&on_arc))
        .await;
    arc.still_runs(terminal).await;

    // Closed on the Mac while arc is away: it waits, and once arc is
    // back, the shell stops.
    away.store(true, Ordering::SeqCst);
    mac.call(None, "workspaces.close", None, close(&on_mac))
        .await;
    arc.still_runs(terminal).await;
    away.store(false, Ordering::SeqCst);
    for _ in 0..600 {
        if !arc.runs(terminal).await {
            return;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    panic!("the terminal still runs once arc is back");
}

/// A machine removed from the network says nothing of its Panes again:
/// each is said to leave, so a shell only they showed stops, and one shown
/// elsewhere too stops with its last Pane (#2897).
#[tokio::test]
async fn a_machine_removed_lets_go_of_the_shells_its_panes_showed() {
    let (arc, mac, pc) = (
        Machine::new().await,
        Machine::new().await,
        Machine::new().await,
    );
    mac.reaches(&arc);
    pc.reaches(&arc);
    let (its, both, others) = (
        arc.terminal().await,
        arc.terminal().await,
        arc.terminal().await,
    );
    let on_arc = arc.show(None, both).await;
    mac.show_of(None, arc.project, its).await;
    mac.show_of(Some(DeviceId::new()), arc.project, both).await;
    mac.show_of(None, arc.project, others).await;
    pc.show_of(None, arc.project, others).await;
    // Their words go from the outbox, a moment after.
    tokio::time::sleep(Duration::from_millis(1500)).await;

    arc.call(None, "network.removed", None, json!({ "device": mac.key }))
        .await;
    arc.stops(its).await;
    arc.still_runs(both).await;
    arc.still_runs(others).await;

    let close = json!({ "pane": on_arc });
    arc.call(None, "workspaces.close", None, close).await;
    arc.stops(both).await;
    arc.call(None, "network.removed", None, json!({ "device": pc.key }))
        .await;
    arc.stops(others).await;
}

/// So does one removed on another machine, which the network's log says
/// here, with no one asking this machine to remove it (#2897).
#[tokio::test]
async fn a_machine_removed_on_another_lets_go_here_once_the_log_says_so() {
    let (arc, mac, pc) = (
        Machine::in_a_network().await,
        Machine::in_a_network().await,
        Machine::in_a_network().await,
    );
    pc.joins(&arc).await;
    pc.takes(&mac.joins(&arc).await).await;
    mac.reaches(&arc);
    pc.reaches(&arc);
    let (its, others) = (arc.terminal().await, arc.terminal().await);
    mac.show_of(None, arc.project, its).await;
    mac.show_of(None, arc.project, others).await;
    pc.show_of(None, arc.project, others).await;
    // Their words go from the outbox, a moment after.
    tokio::time::sleep(Duration::from_millis(1500)).await;

    let gone = json!({ "host_key": mac.host_key() });
    pc.call(None, "network.remove_machine", None, gone).await;
    arc.still_runs(its).await;
    arc.takes(&pc.takes(&json!([])).await).await;
    arc.stops(its).await;
    arc.still_runs(others).await;
}

/// A Pane that goes from arc's Project to one of a machine that is away
/// lets its shell on arc go at once: the word that waits for the one
/// holds back none to the other (#2639).
#[tokio::test]
async fn a_pane_gone_to_a_machine_away_lets_its_shell_on_another_go() {
    let (arc, mac) = (Machine::new().await, Machine::new().await);
    mac.reaches(&arc);
    let terminal = arc.terminal().await;
    let pane = json!({ "project": arc.project, "kind": "terminal.terminal",
        "args": { "terminal": terminal, "thread": "one" } });
    mac.call(None, "workspaces.open", None, pane).await;

    // No machine answers for the Project it goes to.
    let to = ProjectId::new();
    let follow = json!({
        "thread": "one", "from": arc.project, "to": to,
        "projects": [arc.project, to], "leads": ["terminal.terminal"],
        "args": { "terminal": null }, "panes": [],
    });
    mac.call(None, "workspaces.follow", None, follow).await;
    arc.stops(terminal).await;
}

/// A device paired here before this machine joined a network that has it
/// by another ID keeps what its Panes show through the join, and lets go
/// of it as the device is removed (#3972).
#[tokio::test]
async fn a_device_known_by_another_id_after_a_join_keeps_its_shell_until_it_is_removed() {
    let (arc, mac) = (Machine::in_a_network().await, Machine::in_a_network().await);
    // One phone, by one key, paired on both while they were apart.
    let phone = json!({ "name": "phone", "kind": "browser",
        "key": "BwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwc" });
    let id = |paired: Value| serde_json::from_value::<DeviceId>(paired["id"].clone()).unwrap();
    let now = id(mac.call(None, "network.add", None, phone.clone()).await);
    let was = id(arc.call(None, "network.add", None, phone).await);
    assert_ne!(was, now);
    let terminal = arc.terminal().await;
    let pane = arc.show(Some(was), terminal).await;

    arc.joins(&mac).await;
    arc.still_runs(terminal).await;
    let list = arc
        .call(Some(now), "workspaces.list", None, json!({}))
        .await;
    assert_eq!(list["workspaces"][0]["columns"][0]["panes"][0]["id"], pane);

    let gone = json!({ "device": now });
    mac.call(None, "network.remove", None, gone).await;
    arc.takes(&mac.takes(&json!([])).await).await;
    arc.stops(terminal).await;
}
