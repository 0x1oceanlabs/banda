//! What every test of the terminal module shares: a kernel with the
//! module, a Project, and what its terminals say.
// Each test file uses some of these.
#![allow(dead_code)]

use banda_environments::{Asks, Local, Recorded};
use banda_kernel::{CommandId, Kernel, Participant, PersonId, ProjectId, Stream};
use banda_terminal::Terminals;
use banda_terminal::model::{Drawn, Piece, TerminalId};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

/// Where `name` is on the PATH, when it is.
pub fn found(name: &str) -> Option<PathBuf> {
    banda_kernel::host::find(name, &std::env::var_os("PATH")?)
}

/// Whether `shell` marks where a command starts (C): each but a bash
/// older than 4.4, which has no PS0.
pub fn marks_commands(name: &str, shell: &Path) -> bool {
    name != "bash"
        || std::process::Command::new(shell)
            .args(["-c", "((BASH_VERSINFO[0] * 100 + BASH_VERSINFO[1] >= 404))"])
            .status()
            .is_ok_and(|status| status.success())
}

pub struct World {
    pub kernel: Arc<Kernel>,
    pub owner: PersonId,
    pub project: ProjectId,
    /// What the Projects' environment was asked to start, on the host.
    pub asks: Asks,
    _root: tempfile::TempDir,
}

impl World {
    pub async fn new() -> World {
        World::with(Terminals::new()).await
    }

    /// A world whose terminal module is `terminals`.
    pub async fn with(terminals: Terminals) -> World {
        let root = tempfile::tempdir().unwrap();
        let owner = PersonId::new();
        let environment = Recorded::new(Local);
        let asks = environment.asks();
        let kernel = Kernel::builder(root.path(), root.path().join(".data"), owner)
            .environment(environment)
            .module(terminals)
            .open()
            .await
            .unwrap();
        let project = kernel
            .call(
                Participant::Person(owner),
                "projects.create",
                None,
                Some(CommandId::new()),
                json!({ "name": "Work" }),
            )
            .await
            .unwrap();
        let project = serde_json::from_value(project["id"].clone()).unwrap();
        World {
            kernel,
            owner,
            project,
            asks,
            _root: root,
        }
    }

    pub async fn call(&self, method: &str, params: Value) -> Result<Value, banda_kernel::Refusal> {
        self.call_in(self.project, method, params).await
    }

    pub async fn call_in(
        &self,
        project: ProjectId,
        method: &str,
        params: Value,
    ) -> Result<Value, banda_kernel::Refusal> {
        let person = Participant::Person(self.owner);
        self.kernel
            .call(person, method, Some(project), None, params)
            .await
    }

    /// The Project's folder.
    pub async fn folder(&self) -> std::path::PathBuf {
        self.kernel.project(self.project).await.unwrap().folder()
    }

    pub async fn another_project(&self) -> ProjectId {
        let person = Participant::Person(self.owner);
        let project = self
            .kernel
            .call(
                person,
                "projects.create",
                None,
                Some(CommandId::new()),
                json!({ "name": "Other" }),
            )
            .await
            .unwrap();
        serde_json::from_value(project["id"].clone()).unwrap()
    }

    /// Opens a terminal running `sh -c script`.
    pub async fn run(&self, script: &str) -> TerminalId {
        let terminal = TerminalId::new();
        self.open(terminal, script).await.unwrap();
        terminal
    }

    pub async fn open(
        &self,
        terminal: TerminalId,
        script: &str,
    ) -> Result<Value, banda_kernel::Refusal> {
        let open = json!({
            "terminal": terminal, "program": "sh", "args": ["-c", script],
            "size": { "cols": 100, "rows": 30 },
        });
        self.call("terminal.open", open).await
    }

    /// How many of `project`'s terminals run a program in front, as a
    /// machine's update hears it while it waits (ADR 0106, decision 4).
    pub async fn running(&self, project: ProjectId) -> Stream {
        let person = Participant::Person(self.owner);
        (self.kernel)
            .stream(person, "terminal.running", Some(project), json!({}))
            .await
            .unwrap()
    }

    /// The Project's terminals that call or work, as the window hears them
    /// (ADR 0161).
    pub async fn calls(&self) -> Stream {
        let person = Participant::Person(self.owner);
        (self.kernel)
            .stream(person, "terminal.calls", Some(self.project), json!({}))
            .await
            .unwrap()
    }

    /// `project`'s servers, as the bar's widget hears them (ADR 0044).
    pub async fn ports(&self, project: ProjectId) -> Stream {
        let person = Participant::Person(self.owner);
        (self.kernel)
            .stream(person, "terminal.ports", Some(project), json!({}))
            .await
            .unwrap()
    }

    pub async fn watch(&self, terminal: TerminalId) -> Stream {
        self.watch_as(json!({ "terminal": terminal })).await
    }

    /// Watches on from what a window drew, as it does after a reconnect.
    pub async fn watch_after(&self, terminal: TerminalId, after: Drawn) -> Stream {
        self.watch_as(json!({ "terminal": terminal, "after": after }))
            .await
    }

    async fn watch_as(&self, params: serde_json::Value) -> Stream {
        let person = Participant::Person(self.owner);
        (self.kernel)
            .stream(person, "terminal.watch", Some(self.project), params)
            .await
            .unwrap()
    }
}

/// What the stream says until `done` holds for the screen so far, and
/// how it ended, if it did.
pub async fn until(stream: &mut Stream, done: impl Fn(&str) -> bool) -> (String, Option<Piece>) {
    let mut screen = String::new();
    loop {
        match piece(stream).await {
            Some(Piece::Snapshot { history, .. }) => screen = history,
            Some(Piece::Output { text, .. }) => screen.push_str(&text),
            Some(Piece::Resumed { missed, .. }) => screen.push_str(&missed),
            Some(Piece::Resized { .. } | Piece::Titled { .. }) => {}
            ended @ (Some(Piece::Exited { .. }) | None) => return (screen, ended),
        }
        if done(&screen) {
            return (screen, None);
        }
    }
}

/// What the stream says next; `None` once it ended.
pub async fn piece(stream: &mut Stream) -> Option<Piece> {
    tokio::time::timeout(Duration::from_secs(5), stream.recv())
        .await
        .expect("the terminal said something in time")
        .map(|v| serde_json::from_value::<Piece>(v).unwrap())
}

/// The next piece the stream says that `wanted` holds for.
pub async fn next(stream: &mut Stream, wanted: impl Fn(&Piece) -> bool) -> Option<Piece> {
    loop {
        let piece = piece(stream).await;
        if piece.as_ref().is_none_or(&wanted) {
            return piece;
        }
    }
}
