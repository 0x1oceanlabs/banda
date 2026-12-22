//! The kernel through its interface: a small test module, real SQLite in a
//! temporary folder, and the real API over a WebSocket.

use banda_kernel::access::GuestFor;
use banda_kernel::api::Identity;
use banda_kernel::{
    AgentId, App, Call, Caller, Code, CommandId, DeviceId, Effect, Error, Event, EventFilter,
    Kernel, Kind, Landing, Lease, Listener, Module, ModuleProject, OnRestart, Opening, Outcome,
    PROJECT_CHANGED, Participant, Pass, PersonId, ProjectChange, ProjectChanged, ProjectId,
    ProjectSummary, Refusal, Registry, Retry, Right, Scope, Sealer, Sealing, Settled, SignKind,
    Stream, TurnedOff, Tx, decode, now_ms,
};
use futures::{SinkExt, StreamExt};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::VecDeque;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio_tungstenite::tungstenite::Message;
use uuid::Uuid;

mod common;
mod roles;
use common::{Socket, next, say};
use roles::write_role;

/// A fact by its kind's string, at version 1, as a fake part writes
/// another part's: a test's own declaration ([`banda_kernel::Declared`]).
struct Raw<'a>(&'a str, &'a Value);

impl banda_kernel::Declared for Raw<'_> {
    fn declared(self) -> Result<(String, u32, Value), banda_kernel::Error> {
        Ok((self.0.to_owned(), 1, self.1.clone()))
    }
}

/// Notes: `add` writes a note and queues `publish`, keyed by one feed,
/// after the wait it is given, as a slow change takes. `stamp` is a
/// command that acts outside the store and writes nothing there, as a
/// file's rename does; `linger` is a `stamp` that runs on past one write,
/// as a sign-in does; `post` writes a note, then answers other than its
/// change; `touch` is a call that acts and keeps no receipt; `whose`
/// answers the Thread its caller's pass names, as `stamp` does too;
/// `give` writes a note in another Project, as a module moves its own
/// data there.
#[derive(Clone, Default)]
struct Notes {
    published: Arc<Mutex<Vec<String>>>,
    /// How many times `stamp` acted.
    stamped: Arc<AtomicUsize>,
    /// How the next runs of `stamp` and `post` are refused, after acting;
    /// they answer once the script is empty.
    stamp_refusals: Arc<Mutex<VecDeque<Refusal>>>,
    /// Said as each run of `stamp` begins, and as `give` reached the other
    /// Project; a run waits while it is held.
    stamp_began: Arc<tokio::sync::Notify>,
    stamp_held: Arc<tokio::sync::RwLock<()>>,
    /// How many times `touch` acted.
    touched: Arc<AtomicUsize>,
    /// What `type` took, as it ran: a call that runs in the order sent.
    typed: Arc<Mutex<Vec<String>>>,
    /// How the next runs of `publish` end; `Done` once the script is empty.
    script: Arc<Mutex<VecDeque<Outcome>>>,
    /// Whether the next run of `publish` panics.
    panics: Arc<AtomicBool>,
    /// The Projects it was told were removed.
    closed: Arc<Mutex<Vec<ProjectId>>>,
    /// Each Project it was told changed its trust, as it read it then.
    trusts: Arc<Mutex<Vec<(ProjectId, bool)>>>,
    /// The passes it gave, held as a session holds its own.
    passes: Arc<Mutex<Vec<Pass>>>,
    /// Who started each Task, as the agents module keeps it.
    started: Arc<Mutex<std::collections::HashMap<Uuid, PersonId>>>,
    /// Who else wrote to each Task.
    wrote: Arc<Mutex<std::collections::HashMap<Uuid, Vec<PersonId>>>>,
    /// Whether reading who wrote fails now.
    unread: Arc<AtomicBool>,
}

#[derive(Deserialize)]
struct Add {
    text: String,
    /// How many milliseconds it waits before it writes.
    #[serde(default)]
    wait: u64,
}

#[async_trait::async_trait]
impl Module for Notes {
    fn name(&self) -> &'static str {
        "notes"
    }

    fn migrations(&self) -> &'static [&'static str] {
        &["CREATE TABLE notes_items (id INTEGER PRIMARY KEY, text TEXT NOT NULL)"]
    }

    /// What it keeps for this machine alone, and whose a fact that names a
    /// Person is, as an `app.toml` says them.
    fn manifest(&self) -> &'static str {
        "stays = [\"notes-here\"]\n[own]\nwhose = \"person\"\n"
    }

    async fn closing(&self, project: ModuleProject) {
        self.closed.lock().unwrap().push(project.id());
    }

    async fn trust_changed(&self, project: ModuleProject) {
        (self.trusts.lock().unwrap()).push((project.id(), project.trusted()));
    }

    fn right(&self, method: &str) -> Option<Right> {
        match method {
            "add" | "mark" | "many" | "stamp" | "linger" | "post" | "touch" | "type" | "give" => {
                Some(Right::Write)
            }
            "list" => Some(Right::Read),
            "purge" | "hand" => Some(Right::Manage),
            "admin" => Some(Right::Administer),
            "count" => Some(Right::Read),
            "pass" | "whose" => Some(Right::Read),
            "show" => Some(Right::Read),
            _ => None,
        }
    }

    fn kind(&self, method: &str) -> Option<Kind> {
        match method {
            "add" | "mark" | "many" | "purge" | "stamp" | "linger" | "post" | "give" | "hand" => {
                Some(Kind::Command)
            }
            "list" | "pass" | "whose" | "show" | "touch" | "type" | "admin" => Some(Kind::Call),
            "count" => Some(Kind::Stream),
            _ => None,
        }
    }

    fn runs_on(&self, method: &str) -> bool {
        method == "linger"
    }

    /// Each `pad` it types on keeps its own order.
    fn in_order(&self, method: &str, params: &Value) -> Option<Uuid> {
        (method == "type").then(|| Uuid::from_u128(params["pad"].as_u64().unwrap_or(0).into()))
    }

    /// `count` says the numbers up to `to`, then ends.
    async fn stream(&self, _call: Call, method: &str, params: Value) -> Result<Stream, Refusal> {
        if method != "count" {
            return Err(Refusal::invalid("No such stream."));
        }
        let to = params["to"].as_u64().unwrap_or(0);
        let (say, heard) = tokio::sync::mpsc::channel(4);
        tokio::spawn(async move {
            for n in 1..=to {
                if say.send(json!({ "n": n })).await.is_err() {
                    return;
                }
            }
        });
        Ok(heard)
    }

    async fn call(&self, call: Call, method: &str, params: Value) -> Result<Value, Refusal> {
        match method {
            "add" => {
                let Add { text, wait } = decode(params)?;
                tokio::time::sleep(Duration::from_millis(wait)).await;
                let author = call.participant();
                call.command(move |tx| {
                    tx.sql()
                        .execute("INSERT INTO notes_items (text) VALUES (?1)", [&text])?;
                    let seq = tx
                        .say(Raw("added", &json!({ "text": text })), Some("feed"), author)?
                        .seq;
                    tx.enqueue(
                        "publish",
                        "feed",
                        &json!({ "text": text, "author": author }),
                    )?;
                    Ok(json!({ "seq": seq }))
                })
                .await
            }
            // A fact of its `person`'s own.
            "mark" => {
                let author = call.participant();
                call.command(move |tx| {
                    tx.say(Raw("marked", &params), None, author)?;
                    Ok(Value::Null)
                })
                .await
            }
            // `count` events in one command, for a log far ahead of a
            // follower (#4826).
            "many" => {
                let count = params["count"].as_u64().unwrap_or(0);
                let author = call.participant();
                call.command(move |tx| {
                    for n in 0..count {
                        tx.say(Raw("added", &json!({ "text": n })), None, author)?;
                    }
                    Ok(Value::Null)
                })
                .await
            }
            // Acts, and writes nothing in the store: the kernel keeps its
            // receipt all the same.
            "stamp" | "linger" => {
                self.stamp_began.notify_one();
                let _held = self.stamp_held.read().await;
                let stamp = self.stamped.fetch_add(1, Ordering::SeqCst) + 1;
                let thread = call.thread();
                match self.stamp_refusals.lock().unwrap().pop_front() {
                    Some(refusal) => Err(refusal),
                    None => Ok(json!({ "stamp": stamp, "params": params, "thread": thread })),
                }
            }
            "post" => {
                let author = call.participant();
                call.command(move |tx| {
                    tx.sql()
                        .execute("INSERT INTO notes_items (text) VALUES ('post')", [])?;
                    Ok(tx
                        .say(Raw("added", &json!("post")), Some("feed"), author)?
                        .seq)
                })
                .await?;
                match self.stamp_refusals.lock().unwrap().pop_front() {
                    Some(refusal) => Err(refusal),
                    None => Ok(json!("posted")),
                }
            }
            "touch" => Ok(json!(self.touched.fetch_add(1, Ordering::SeqCst) + 1)),
            "type" => {
                let Add { text, wait } = decode(params)?;
                tokio::time::sleep(Duration::from_millis(wait)).await;
                self.typed.lock().unwrap().push(text);
                Ok(Value::Null)
            }
            // `give` as `Write`, `hand` as `Manage`, as a Task's move is.
            "give" | "hand" => {
                let to: ProjectId = decode(params["to"].clone())?;
                let text = params["text"].as_str().unwrap_or_default().to_owned();
                let other = call.other(to).await?;
                self.stamp_began.notify_one();
                let _held = self.stamp_held.read().await;
                (other.write(move |tx| {
                    tx.sql()
                        .execute("INSERT INTO notes_items (text) VALUES (?1)", [&text])?;
                    Ok(())
                }))
                .await?;
                Ok(Value::Null)
            }
            "whose" => Ok(json!({ "thread": call.thread() })),
            "admin" => Ok(Value::Null),
            // The pass of the Agent `agent` in this Project, and in the
            // session of `thread` when it names one, as the agents module
            // asks for one when it opens a session.
            "pass" => {
                let agent: AgentId = decode(params["agent"].clone())?;
                let thread: Option<Uuid> = decode(params["thread"].clone())?;
                let pass = call.project().pass(agent, thread, None)?;
                let secret = pass.secret().to_owned();
                self.passes.lock().unwrap().push(pass);
                Ok(json!(secret))
            }
            // Asks the window to show what it is given, as the browser asks
            // it for a page.
            "show" => {
                (call.ask_window(
                    banda_kernel::Can::Act,
                    "show",
                    &params,
                    Duration::from_secs(5),
                ))
                .await
            }
            "list" => {
                let (at, items) = call
                    .project()
                    .view(|sql| {
                        let mut statement =
                            sql.prepare("SELECT text FROM notes_items ORDER BY id")?;
                        let items = statement.query_map([], |row| row.get::<_, String>(0))?;
                        Ok(items.collect::<rusqlite::Result<Vec<_>>>()?)
                    })
                    .await?;
                Ok(json!({ "at": at, "items": items }))
            }
            _ => {
                call.command(|tx| {
                    tx.sql().execute("DELETE FROM notes_items", [])?;
                    Ok(Value::Null)
                })
                .await
            }
        }
    }

    async fn run(&self, _project: ModuleProject, effect: Effect) -> Outcome {
        assert!(
            !self.panics.swap(false, Ordering::SeqCst),
            "a scripted panic"
        );
        let outcome = self
            .script
            .lock()
            .unwrap()
            .pop_front()
            .unwrap_or(Outcome::Done);
        if matches!(outcome, Outcome::Done) {
            let text = effect.payload["text"]
                .as_str()
                .unwrap_or_default()
                .to_owned();
            self.published.lock().unwrap().push(text);
        }
        outcome
    }

    fn on_restart(&self, kind: &str) -> OnRestart {
        if kind == "publish" {
            OnRestart::Replay
        } else {
            OnRestart::Abandon
        }
    }

    fn settle(&self, tx: &mut Tx<'_>, effect: &Effect, settled: &Settled) -> Result<(), Error> {
        if effect.kind == "project.restored" {
            return Ok(());
        }
        let author: Participant = serde_json::from_value(effect.payload["author"].clone())?;
        let how = match settled {
            Settled::Abandoned => "abandoned".to_owned(),
            Settled::Failed(reason) => format!("failed: {reason}"),
        };
        tx.say(
            Raw("lost", &json!({ "kind": effect.kind, "how": how })),
            Some("feed"),
            author,
        )?;
        Ok(())
    }
}

/// Posts: `post` queues an effect of the kind it is given for a worker
/// outside the engine, keyed by one feed, or for the engine when asked. A
/// `post` goes over the network, and tries until its deadline; a `ping`
/// tries three times; a `notify` whose worker went is abandoned, and one
/// of the text `stuck` cannot write that. It keeps each Project it opens
/// in, so a test acts as its worker (ADR 0082, A6).
#[derive(Clone, Default)]
struct Posts {
    projects: Arc<Mutex<Vec<ModuleProject>>>,
    /// The kinds of its effects the engine ran: none, as workers run them.
    ran: Arc<Mutex<Vec<String>>>,
    /// Whether it cannot write that its Project was restored.
    shy: bool,
}

#[async_trait::async_trait]
impl Module for Posts {
    fn name(&self) -> &'static str {
        "posts"
    }

    fn migrations(&self) -> &'static [&'static str] {
        &[]
    }

    fn right(&self, method: &str) -> Option<Right> {
        (method == "post").then_some(Right::Write)
    }

    fn kind(&self, method: &str) -> Option<Kind> {
        (method == "post").then_some(Kind::Command)
    }

    async fn opened(&self, project: ModuleProject) -> Result<(), Error> {
        self.projects.lock().unwrap().push(project);
        Ok(())
    }

    async fn call(&self, call: Call, _: &str, params: Value) -> Result<Value, Refusal> {
        let kind = params["kind"].as_str().unwrap_or("post").to_owned();
        let (text, engine) = (params["text"].clone(), params["engine"] == true);
        let author = call.participant();
        call.command(move |tx| {
            let payload = json!({ "text": text, "author": author });
            if engine {
                tx.enqueue(&kind, "engine", &payload)?;
            } else {
                tx.enqueue_for_worker(&kind, "feed", &payload)?;
            }
            Ok(Value::Null)
        })
        .await
    }

    async fn run(&self, _project: ModuleProject, effect: Effect) -> Outcome {
        self.ran.lock().unwrap().push(effect.kind);
        Outcome::Done
    }

    fn on_restart(&self, kind: &str) -> OnRestart {
        if kind == "notify" {
            OnRestart::Abandon
        } else {
            OnRestart::Replay
        }
    }

    fn retry(&self, kind: &str) -> Retry {
        let soon = Duration::from_millis(1);
        let retry = match kind {
            "ping" => Retry::tries(3),
            _ => Retry::within(Duration::from_secs(3600)),
        };
        retry.waiting(soon, soon)
    }

    fn settle(&self, tx: &mut Tx<'_>, effect: &Effect, settled: &Settled) -> Result<(), Error> {
        if effect.kind == "project.restored" {
            if self.shy {
                return Err(Refusal::invalid("This one says nothing.").into());
            }
            let by = Participant::Agent(AgentId::new());
            assert_eq!(effect.payload, json!({ "anew": false }));
            tx.say(Raw("restored", &Value::Null), Some("feed"), by)?;
            return Ok(());
        }
        if effect.payload["text"] == "stuck" {
            return Err(Refusal::invalid("This one never settles.").into());
        }
        Notes::default().settle(tx, effect, settled)
    }
}

/// Desk: a module of this machine, as the workspaces are (ADR 0025).
struct Desk;

#[async_trait::async_trait]
impl Module for Desk {
    fn name(&self) -> &'static str {
        "desk"
    }

    fn scope(&self) -> Scope {
        Scope::Machine
    }

    fn migrations(&self) -> &'static [&'static str] {
        &["CREATE TABLE desk_panes (id INTEGER PRIMARY KEY, kind TEXT NOT NULL)"]
    }

    fn right(&self, method: &str) -> Option<Right> {
        match method {
            "open" => Some(Right::Write),
            "list" | "kinds" | "seed" => Some(Right::Read),
            "wipe" => Some(Right::Manage),
            _ => None,
        }
    }

    fn kind(&self, method: &str) -> Option<Kind> {
        match method {
            "open" | "wipe" => Some(Kind::Command),
            "list" | "kinds" | "seed" => Some(Kind::Call),
            _ => None,
        }
    }

    /// `kinds`, as a Harness process asks for what is its own, and `wipe`
    /// and `seed`, which a pass reaches only to be refused.
    fn passes_reach(&self, method: &str) -> bool {
        matches!(method, "kinds" | "wipe" | "seed")
    }

    async fn call(&self, call: Call, method: &str, params: Value) -> Result<Value, Refusal> {
        if method == "wipe" {
            return Ok(Value::Null);
        }
        // Only a program on this machine calls it, as the window's main
        // hands the seed of its device key: a pass reaches it only to be
        // refused, as a `methods!` line marked `here` asks.
        if method == "seed" {
            return call.asked_here().map(|()| Value::Null);
        }
        if method == "open" {
            let kind = params["kind"].as_str().unwrap_or_default().to_owned();
            let author = call.participant();
            return call
                .command(move |tx| {
                    tx.sql()
                        .execute("INSERT INTO desk_panes (kind) VALUES (?1)", [&kind])?;
                    tx.say(Raw("opened", &json!({ "kind": kind })), None, author)?;
                    Ok(Value::Null)
                })
                .await;
        }
        let (_, kinds) = call
            .project()
            .view(|sql| {
                let mut statement = sql.prepare("SELECT kind FROM desk_panes ORDER BY id")?;
                let kinds = statement.query_map([], |row| row.get::<_, String>(0))?;
                Ok(kinds.collect::<rusqlite::Result<Vec<_>>>()?)
            })
            .await?;
        Ok(json!(kinds))
    }
}

/// A module that keeps each Project it opens in, to react to the log as a
/// test says: a Project's, or, as `listens`, the machine's. A Project's
/// keeps the texts it copies of what it hears in `hears_copies`.
#[derive(Clone, Default)]
struct Hears {
    projects: Arc<Mutex<Vec<ModuleProject>>>,
    machine: bool,
}

#[async_trait::async_trait]
impl Module for Hears {
    fn name(&self) -> &'static str {
        if self.machine { "listens" } else { "hears" }
    }

    /// What its listeners hear of the other modules, as an `app.toml`
    /// declares it.
    fn manifest(&self) -> &'static str {
        r#"
        [needs.listens]
        notes = { from = "notes", kinds = ["added"] }
        copies = { from = "notes", kinds = ["added"] }
        carried = { from = "notes", kinds = ["added"] }
        ahead = { from = "notes", kinds = ["added"] }
        nothing = { from = "notes", kinds = ["added"] }
        added = { from = "notes", kinds = ["added"] }
        panes = { from = "desk", kinds = ["opened"] }
        "#
    }

    fn scope(&self) -> Scope {
        if self.machine {
            Scope::Machine
        } else {
            Scope::Project
        }
    }

    fn migrations(&self) -> &'static [&'static str] {
        if self.machine {
            &[]
        } else {
            &["CREATE TABLE hears_copies (text TEXT NOT NULL)"]
        }
    }

    fn right(&self, _: &str) -> Option<Right> {
        None
    }

    fn kind(&self, _: &str) -> Option<Kind> {
        None
    }

    async fn opened(&self, project: ModuleProject) -> Result<(), Error> {
        self.projects.lock().unwrap().push(project);
        Ok(())
    }

    async fn call(&self, _: Call, _: &str, _: Value) -> Result<Value, Refusal> {
        Err(Refusal::invalid("No methods."))
    }
}

/// Makes `root` its repository's top, so whether a Project in it looks
/// foreign never depends on what is in the shared temp folder (#3699).
fn own_top(root: &Path) {
    std::fs::create_dir_all(root.join(".git")).unwrap();
}

async fn open(root: &Path, owner: PersonId, notes: &Notes) -> Arc<Kernel> {
    own_top(root);
    Kernel::builder(root, root.join(".data"), owner)
        .module(notes.clone())
        .sealer(Phrased(host_of(root)))
        .open()
        .await
        .unwrap()
}

/// Seals a Project's file to the phrase [`RIGHT`] alone, in the clear behind
/// a line that says so: the kernel's part of a file, with no cipher. Its
/// machine's host key is its own.
struct Phrased(String);

/// The host key of the machine whose engine's folder is `root`.
fn host_of(root: &Path) -> String {
    format!("host-{}", root.file_name().unwrap().to_string_lossy())
}

const SEALED: &[u8] = b"sealed to right\n";

/// The phrase that opens a file [`Phrased`] seals: words no file of an
/// engine's would hold but by keeping it.
const RIGHT: &str = "right orbit canal velvet humble";

struct Sealed(Box<dyn std::io::Write + Send>);

impl std::io::Write for Sealed {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.write(bytes)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.0.flush()
    }
}

impl Sealing for Sealed {
    fn finish(mut self: Box<Self>) -> std::io::Result<()> {
        self.0.flush()
    }
}

impl Sealer for Phrased {
    fn seal(
        &self,
        _: banda_kernel::PersonId,
        _: &[banda_kernel::PersonId],
        mut to: Box<dyn std::io::Write + Send>,
    ) -> Result<Box<dyn Sealing>, Refusal> {
        to.write_all(SEALED).unwrap();
        Ok(Box::new(Sealed(to)))
    }

    fn host_key(&self) -> String {
        self.0.clone()
    }

    fn open(
        &self,
        mut from: Box<dyn std::io::Read + Send>,
        by: &Opening,
    ) -> Result<Box<dyn std::io::Read + Send>, Refusal> {
        let mut said = [0; SEALED.len()];
        from.read_exact(&mut said).unwrap();
        assert_eq!(said, SEALED);
        match by {
            Opening::Phrase(words) if words == RIGHT => Ok(from),
            Opening::Phrase(_) => Err(Refusal::forbidden("This phrase does not open this file.")),
            Opening::Key(key) if key.as_str() == "BwcHBwcHBwcHBwcHBwcHBw" => Ok(from),
            Opening::Key(_) => Err(Refusal::forbidden("This key does not open this file.")),
            Opening::Machine => Ok(from),
        }
    }

    fn wrapped(
        &self,
        mut from: Box<dyn std::io::Read + Send>,
    ) -> Result<Vec<banda_kernel::Wrapped>, Refusal> {
        let mut said = [0; SEALED.len()];
        from.read_exact(&mut said).unwrap();
        assert_eq!(said, SEALED);
        let wrapped = banda_kernel::Wrapped {
            share: "share".to_owned(),
            key: "wrapped".to_owned(),
        };
        Ok(vec![wrapped])
    }

    fn machine_key(&self) -> Result<String, Refusal> {
        Ok("machine-key".to_owned())
    }

    fn seal_to(
        &self,
        machine: &str,
        to: Box<dyn std::io::Write + Send>,
    ) -> Result<Box<dyn Sealing>, Refusal> {
        if machine != "machine-key" {
            return Err(Refusal::invalid("That is no machine's seal key."));
        }
        self.seal(banda_kernel::PersonId::new(), &[], to)
    }
}

async fn create_project(
    kernel: &Kernel,
    participant: Participant,
    command: CommandId,
    name: &str,
) -> Result<ProjectSummary, Refusal> {
    let created = kernel
        .call(
            participant,
            "projects.create",
            None,
            Some(command),
            json!({ "name": name }),
        )
        .await?;
    Ok(serde_json::from_value(created).unwrap())
}

async fn create(kernel: &Kernel, owner: PersonId, name: &str) -> ProjectSummary {
    create_project(kernel, Participant::Person(owner), CommandId::new(), name)
        .await
        .unwrap()
}

async fn add(
    kernel: &Kernel,
    participant: Participant,
    project: &ProjectSummary,
    text: &str,
) -> Result<Value, Refusal> {
    kernel
        .call(
            participant,
            "notes.add",
            Some(project.id),
            Some(CommandId::new()),
            json!({ "text": text }),
        )
        .await
}

/// Calls one of the kernel's own Project methods as the owner, a new command.
async fn projects(
    kernel: &Kernel,
    owner: PersonId,
    method: &str,
    params: Value,
) -> Result<Value, Refusal> {
    let method = format!("projects.{method}");
    let command = Some(CommandId::new());
    kernel
        .call(Participant::Person(owner), &method, None, command, params)
        .await
}

async fn add_folder(
    kernel: &Kernel,
    owner: PersonId,
    params: Value,
) -> Result<ProjectSummary, Refusal> {
    let added = projects(kernel, owner, "add", params).await?;
    Ok(serde_json::from_value(added).unwrap())
}

/// Opens the kernel again once the one before let go of its Projects: an
/// effect still running holds a Project a moment longer.
async fn reopen(root: &Path, owner: PersonId, notes: &Notes, count: usize) -> Arc<Kernel> {
    for _ in 0..500 {
        let again = open(root, owner, notes).await;
        let listed = again.projects().await;
        // One still held a moment by the engine before is closed (#2820).
        if listed.len() == count && listed.iter().all(|one| one.closed.is_none()) {
            return again;
        }
        drop(again);
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("the Projects never opened again");
}

/// Drops `kernel` and waits until nothing holds the Projects whose data
/// is under `data`, the machine's in `folders` too: an effect still
/// running, or a Project the machine is held by, lets go a moment later.
async fn let_go(kernel: Arc<Kernel>, data: &Path, folders: &[&Path]) {
    drop(kernel);
    let mut locks: Vec<PathBuf> = std::fs::read_dir(data.join("projects"))
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path().join("project.lock"))
        .collect();
    locks.extend(folders.iter().map(|folder| folder.join("project.lock")));
    let free = |lock: &PathBuf| {
        std::fs::File::open(lock).is_ok_and(|file| file.try_lock().is_ok()) || !lock.exists()
    };
    for _ in 0..500 {
        if locks.iter().all(free) {
            return;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("a Project was never let go");
}

/// Waits for `check` to hold, for up to five seconds.
async fn eventually<F: Future<Output = bool>>(mut check: impl FnMut() -> F) {
    for _ in 0..500 {
        if check().await {
            return;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("the condition never held");
}

async fn kinds(kernel: &Kernel, project: &ProjectSummary) -> Vec<String> {
    let project = kernel.project(project.id).await.unwrap();
    let events = project
        .events_after(0, Default::default(), 100)
        .await
        .unwrap();
    events.into_iter().map(|e| e.kind).collect()
}

/// What the `lost` events say of the effects their module settled, in
/// the order they were.
async fn lost(kernel: &Kernel, project: &ProjectSummary) -> Vec<Value> {
    let project = kernel.project(project.id).await.unwrap();
    let events = project
        .events_after(0, Default::default(), 100)
        .await
        .unwrap();
    let lost = events.into_iter().filter(|e| e.kind == "lost");
    lost.map(|e| e.payload).collect()
}

/// How the effect its module settled was lost, as the `lost` event says.
async fn lost_how(kernel: &Kernel, project: &ProjectSummary) -> Value {
    let lost = lost(kernel, project).await.into_iter().next();
    lost.expect("an effect was settled")["how"].clone()
}

#[tokio::test]
async fn a_project_is_a_folder_and_opens_again_after_a_restart() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let notes = Notes::default();
    let kernel = open(root.path(), owner, &notes).await;
    let person = Participant::Person(owner);
    let command = CommandId::new();
    let project = create_project(&kernel, person, command, "Research")
        .await
        .unwrap();
    let data = root
        .path()
        .join(".data/projects")
        .join(project.id.to_string());
    assert!(data.join("project.json").is_file());
    assert!(!root.path().join("Research/.banda").exists());
    add(&kernel, person, &project, "first").await.unwrap();

    let again = create_project(&kernel, person, command, "Research").await;
    assert_eq!(
        again,
        Ok(project.clone()),
        "the same command gets the same Project"
    );
    let twin = create_project(&kernel, person, CommandId::new(), "Research").await;
    assert_eq!(twin.unwrap_err().code, Code::Conflict);
    for bad in ["", ".hidden", "a/b", "..", &"x".repeat(65)] {
        let refused = create_project(&kernel, person, CommandId::new(), bad).await;
        assert_eq!(refused.unwrap_err().code, Code::Invalid, "{bad:?}");
    }

    let second = open(root.path(), owner, &notes).await;
    let listed = second.projects().await;
    let closed = !listed.is_empty() && listed.iter().all(|one| one.closed.is_some());
    assert!(closed, "a Project opens in one engine at a time");
    drop(second);
    drop(kernel);

    // An effect still running holds the Project a moment longer; a real
    // restart ends the process, and the lock with it.
    let again = reopen(root.path(), owner, &notes, 1).await;
    assert_eq!(again.projects().await, vec![project.clone()]);
    let listed = again
        .call(
            Participant::Person(owner),
            "notes.list",
            Some(project.id),
            None,
            Value::Null,
        )
        .await
        .unwrap();
    assert_eq!(listed["items"], json!(["first"]));
}

/// A Project's file (ADR 0184): its store, one moment's, and its data but
/// what a module keeps for this machine alone, back on another machine under its id, or as a copy
/// beside it.
#[tokio::test]
async fn a_project_s_file_brings_it_back_on_another_machine_with_its_store_and_data() {
    let (here, there) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let owner = PersonId::new();
    let notes = Notes::default();
    let kernel = open(here.path(), owner, &notes).await;
    let person = Participant::Person(owner);
    let project = create(&kernel, owner, "Research").await;
    add(&kernel, person, &project, "first").await.unwrap();
    let data = kernel.project(project.id).await.unwrap().data().to_owned();
    std::fs::create_dir_all(data.join("files/a")).unwrap();
    std::fs::write(data.join("files/a/notes.md"), "# kept").unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink(here.path(), data.join("files/a/out")).unwrap();
    std::fs::create_dir_all(data.join("notes-here")).unwrap();
    std::fs::write(data.join("notes-here/cache"), "this machine's").unwrap();

    let file = here.path().join("research.banda");
    let made = std::fs::File::create(&file).unwrap();
    let whose = banda_kernel::SealedFor::Person(kernel.owner());
    let contents = kernel.pack(project.id, whose, made).await.unwrap();
    assert_eq!(contents.format, banda_kernel::FORMAT);
    assert_eq!(contents.host, host_of(here.path()));
    let [held] = &contents.projects[..] else {
        panic!("one Project: {contents:?}")
    };
    assert_eq!((held.id, held.name.as_str()), (project.id, "Research"));
    assert!(held.head > 0, "{held:?}");
    assert_eq!(held.data, data);
    add(&kernel, person, &project, "after").await.unwrap();

    let other = open(there.path(), owner, &notes).await;
    let folder = there.path().join("Research");
    std::fs::create_dir_all(&folder).unwrap();
    let landing = |anew| Landing {
        folder: folder.clone(),
        anew,
        trusted: true,
        by: Participant::Person(owner),
    };
    let phrase = |words: &str| Opening::Phrase(words.to_owned());
    let opened = std::fs::File::open(&file).unwrap();
    let wrong = other.unpack(opened, phrase("wrong"), landing(false));
    let wrong = wrong.await.unwrap_err();
    assert_eq!(wrong.code, Code::Forbidden, "{wrong:?}");
    assert!(
        other.projects().await.is_empty(),
        "a file not opened lands nothing"
    );
    let opened = std::fs::File::open(&file).unwrap();
    let (read, back) = other
        .unpack(opened, phrase(RIGHT), landing(false))
        .await
        .unwrap();
    assert_eq!(read, contents);
    assert_eq!((back.id, back.name.as_str()), (project.id, "Research"));
    assert!(
        back.trusted && back.trust_said,
        "trusted as the Person said here"
    );
    assert_eq!(
        back.folder,
        dunce::canonicalize(&folder).unwrap().display().to_string()
    );
    let listed = (other.call(person, "notes.list", Some(project.id), None, Value::Null))
        .await
        .unwrap();
    assert_eq!(
        listed["items"],
        json!(["first"]),
        "the store as it was packed"
    );
    let placed = other.project(project.id).await.unwrap().data().to_owned();
    let kept = std::fs::read_to_string(placed.join("files/a/notes.md")).unwrap();
    assert_eq!(kept, "# kept");
    let out = placed.join("files/a/out");
    assert!(!out.exists() && !out.is_symlink(), "a link is not carried");
    let mine = placed.join("notes-here");
    assert!(!mine.exists(), "what a module keeps for its machine stays");

    let opened = std::fs::File::open(&file).unwrap();
    let twice = other.unpack(opened, phrase(RIGHT), landing(false));
    let twice = twice.await.unwrap_err();
    assert_eq!(twice.code, Code::Conflict, "{twice:?}");
    let elsewhere = here.path().join("Copy");
    std::fs::create_dir_all(&elsewhere).unwrap();
    let copy = || Landing {
        folder: elsewhere.clone(),
        anew: true,
        trusted: false,
        by: Participant::Person(owner),
    };
    let opened = std::fs::File::open(&file).unwrap();
    let (_, copied) = kernel.unpack(opened, phrase(RIGHT), copy()).await.unwrap();
    assert_ne!(copied.id, project.id, "a copy has an id of its own");
    assert!(!copied.trusted, "a file says nothing of trust here");
    let listed = (kernel.call(person, "notes.list", Some(copied.id), None, Value::Null))
        .await
        .unwrap();
    assert_eq!(listed["items"], json!(["first"]));
    assert_eq!(kernel.projects().await.len(), 2);
    let opened = std::fs::File::open(&file).unwrap();
    let taken = kernel.unpack(opened, phrase(RIGHT), copy());
    let taken = taken.await.unwrap_err();
    assert_eq!(taken.code, Code::Conflict, "one folder is one Project");
}

/// A Project removed while something in it is open keeps its data in place
/// where it cannot be moved, as on Windows, until it closes: its file
/// restored at once waits for that (#5205).
#[tokio::test]
async fn a_project_removed_and_restored_at_once_lands_once_its_old_data_went() {
    let here = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let notes = Notes::default();
    let kernel = open(here.path(), owner, &notes).await;
    let person = Participant::Person(owner);
    let project = create(&kernel, owner, "Research").await;
    add(&kernel, person, &project, "first").await.unwrap();
    let call = |method: &'static str, ask: Value| {
        let command = Some(CommandId::new());
        kernel.call(person, method, None, command, ask)
    };
    let file = here.path().join("research.banda");
    let ask = json!({ "project": project.id, "to": file });
    call("projects.backup", ask).await.unwrap();

    let still_open = kernel.project(project.id).await.unwrap();
    // No folder moves over one with a file in it, on any system.
    let data = still_open.data().to_owned();
    let gone = data.with_extension("gone");
    std::fs::create_dir_all(&gone).unwrap();
    std::fs::write(gone.join("in the way"), "").unwrap();
    let folder = here.path().join("Restored");
    let ask = json!({ "project": project.id });
    call("projects.remove", ask).await.unwrap();
    assert!(data.exists(), "it could not be moved");

    let ask = json!({ "from": file, "phrase": RIGHT, "folder": folder });
    let closes = async {
        tokio::time::sleep(std::time::Duration::from_millis(200)).await;
        drop(still_open);
    };
    let (restored, ()) = tokio::join!(call("projects.restore", ask), closes);
    restored.unwrap();
    let listed = kernel.call(person, "notes.list", Some(project.id), None, Value::Null);
    assert_eq!(listed.await.unwrap()["items"], json!(["first"]));

    // Data of no Project in the list is the Person's, and never written over.
    let other = tempfile::tempdir().unwrap();
    let kernel = open(other.path(), owner, &notes).await;
    let made = create(&kernel, owner, "Other").await;
    let beside = kernel.project(made.id).await.unwrap().data().to_owned();
    let stray = beside.with_file_name(project.id.to_string());
    std::fs::create_dir_all(&stray).unwrap();
    let folder = other.path().join("Restored");
    let ask = json!({ "from": file, "phrase": RIGHT, "folder": folder });
    let command = Some(CommandId::new());
    let refused = kernel.call(person, "projects.restore", None, command, ask);
    let refused = refused.await.unwrap_err();
    assert_eq!(refused.code, Code::Conflict, "{refused:?}");
    let named = refused.message.contains(&stray.display().to_string());
    assert!(named && stray.exists(), "{refused:?}");
}

/// `projects.backup` writes the file whole or not at all, for a Person
/// alone; `projects.restore` lands it, and a file cut short, or one the
/// phrase does not open, lands nothing, half a Project least of all.
#[tokio::test]
async fn a_person_backs_a_project_up_and_restores_it_by_its_methods() {
    let (here, there) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let owner = PersonId::new();
    let notes = Notes::default();
    let kernel = open(here.path(), owner, &notes).await;
    let person = Participant::Person(owner);
    let project = create(&kernel, owner, "Research").await;
    add(&kernel, person, &project, "first").await.unwrap();
    // Into a folder not made yet, which it makes.
    let file = here.path().join("Backups").join("research.banda");
    let backup = |caller: Participant, to: &Path| {
        let ask = json!({ "project": project.id, "to": to });
        kernel.call(caller, "projects.backup", None, None, ask)
    };

    // An Agent, in the trusted Project it may manage, makes none.
    let trust = json!({ "project": project.id, "trusted": true });
    let command = Some(CommandId::new());
    let trusted = kernel.call(person, "projects.trust", None, command, trust);
    trusted.await.unwrap();
    let agent = banda_kernel::Caller::agent(banda_kernel::AgentId::new(), project.id);
    let ask = json!({ "project": project.id, "to": file });
    let refused = kernel.call(agent, "projects.backup", Some(project.id), None, ask);
    let refused = refused.await.unwrap_err();
    assert_eq!(refused.code, Code::Forbidden, "{refused:?}");
    assert!(refused.message.starts_with("Only a Person"), "{refused:?}");
    // What a backup the engine died in left goes as the next engine
    // starts; what one makes goes as it ends.
    let data = walkdir(here.path()).into_iter();
    let mut data = data.filter(|path| path.ends_with(project.id.to_string()) && path.is_dir());
    let bundling = data.next_back().unwrap().join("bundling");
    let stale = bundling.join("died/folder.bundle");
    std::fs::create_dir_all(stale.parent().unwrap()).unwrap();
    std::fs::write(&stale, "half").unwrap();
    let backed = backup(person, &file).await.unwrap();
    let size = std::fs::metadata(&file).unwrap().len();
    assert_eq!(backed["size"], size, "it says the file's size");
    assert_eq!(
        std::fs::read_dir(&bundling).unwrap().count(),
        1,
        "its own went"
    );
    let parts = walkdir(here.path()).into_iter();
    let parts = parts.filter(|path| path.extension() == Some("part".as_ref()));
    assert!(file.exists() && parts.count() == 0, "only the file is left");
    let again = backup(person, &file).await.unwrap_err();
    assert_eq!(again.code, Code::Conflict, "never over a file: {again:?}");

    let other = open(there.path(), owner, &notes).await;
    let folder = there.path().join("Research");
    std::fs::create_dir_all(&folder).unwrap();
    let restore = |from: &Path, phrase: &str| {
        let ask = json!({ "from": from, "phrase": phrase, "folder": folder });
        let command = Some(CommandId::new());
        other.call(person, "projects.restore", None, command, ask)
    };
    let bytes = std::fs::read(&file).unwrap();
    let short = there.path().join("short.banda");
    std::fs::write(&short, &bytes[..bytes.len() - 10]).unwrap();
    let ask = json!({ "from": file, "phrase": RIGHT, "folder": folder });
    let command = Some(CommandId::new());
    let agent = Participant::Agent(banda_kernel::AgentId::new());
    let refused = other.call(agent, "projects.restore", None, command, ask);
    assert_eq!(refused.await.unwrap_err().code, Code::Forbidden);
    // Never into a folder with files in it; one it makes for a file that
    // does not land goes again, and one that was empty is empty again.
    std::fs::write(folder.join("mine.txt"), "mine").unwrap();
    let full = restore(&file, RIGHT).await.unwrap_err();
    assert_eq!(full.code, Code::Conflict, "{full:?}");
    assert!(full.message.contains("has files in it"), "{full:?}");
    std::fs::remove_file(folder.join("mine.txt")).unwrap();
    let missing = there.path().join("Missing");
    let ask = json!({ "from": file, "phrase": "wrong", "folder": missing });
    let made = other.call(
        person,
        "projects.restore",
        None,
        Some(CommandId::new()),
        ask,
    );
    made.await.unwrap_err();
    assert!(!missing.exists(), "the folder it made went again");
    let cut = restore(&short, RIGHT).await.unwrap_err();
    assert_eq!(cut.code, Code::Invalid, "{cut:?}");
    let wrong = restore(&file, "wrong").await.unwrap_err();
    assert_eq!(wrong.code, Code::Forbidden, "{wrong:?}");
    assert!(other.projects().await.is_empty());
    let left = walkdir(there.path()).into_iter().find(|path| {
        let name = path.file_name().unwrap().to_string_lossy();
        name.ends_with(".new") || name == project.id.to_string()
    });
    assert_eq!(left, None, "no half of a Project is left");
    assert_eq!(
        std::fs::read_dir(&folder).unwrap().count(),
        0,
        "empty again"
    );

    // A device's key opens it as the phrase does: the keys it was sealed
    // to are a Person's to ask for, and one road opens it, not two.
    let ask = json!({ "from": file });
    let sealed = other.call(person, "projects.sealed_to", None, None, ask.clone());
    let sealed = sealed.await.unwrap();
    assert_eq!(
        sealed["keys"],
        json!([{ "share": "share", "key": "wrapped" }])
    );
    let agent = Participant::Agent(banda_kernel::AgentId::new());
    let refused = other.call(agent, "projects.sealed_to", None, None, ask);
    assert_eq!(refused.await.unwrap_err().code, Code::Forbidden);
    let by = |opening: Value| {
        let mut ask = json!({ "from": file, "folder": folder });
        ask.as_object_mut()
            .unwrap()
            .extend(opening.as_object().unwrap().clone());
        let command = Some(CommandId::new());
        other.call(person, "projects.restore", None, command, ask)
    };
    let seven = "BwcHBwcHBwcHBwcHBwcHBw";
    let both = by(json!({ "key": seven, "phrase": RIGHT }))
        .await
        .unwrap_err();
    assert_eq!(both.code, Code::Invalid, "{both:?}");
    let wrong = by(json!({ "key": "CAgICAgICAgICAgICAgICA" }));
    assert_eq!(wrong.await.unwrap_err().code, Code::Forbidden);
    // What the file holds is told before it lands, opened as it would be,
    // and refused as it would be: to a Person alone, writing nothing.
    let peek = |caller: Participant, opening: Value| {
        let mut ask = json!({ "from": file });
        ask.as_object_mut()
            .unwrap()
            .extend(opening.as_object().unwrap().clone());
        other.call(caller, "projects.peek", None, None, ask)
    };
    let peeked = peek(person, json!({ "key": seven })).await.unwrap();
    assert_eq!(peeked["name"], json!("Research"), "{peeked}");
    assert_eq!(peeked["here"], json!(false), "{peeked}");
    let free = there.path().join("Research");
    assert!(free.exists(), "its root's Research is there already");
    let suggested = peeked["folder"].as_str().unwrap();
    assert!(suggested.ends_with("Research-2"), "{peeked}");
    assert!(peeked["made_at"].as_i64().unwrap() > 0, "{peeked}");
    let by_phrase = peek(person, json!({ "phrase": RIGHT })).await.unwrap();
    assert_eq!(by_phrase["name"], json!("Research"));
    let wrong = peek(person, json!({ "phrase": "wrong" }))
        .await
        .unwrap_err();
    assert_eq!(wrong.code, Code::Forbidden, "{wrong:?}");
    let wrong = peek(person, json!({ "key": "CAgICAgICAgICAgICAgICA" }));
    assert_eq!(wrong.await.unwrap_err().code, Code::Forbidden);
    let agent = Participant::Agent(banda_kernel::AgentId::new());
    let refused = peek(agent, json!({ "key": seven })).await.unwrap_err();
    assert_eq!(refused.code, Code::Forbidden, "{refused:?}");
    assert!(other.projects().await.is_empty(), "a peek lands nothing");
    let back = by(json!({ "key": seven })).await.unwrap();
    let peeked = peek(person, json!({ "key": seven })).await.unwrap();
    assert_eq!(peeked["here"], json!(true), "it is here now: {peeked}");
    assert_eq!(back["id"], json!(project.id));
    assert_eq!(back["trusted"], json!(false), "trusted only as said here");
    let listed = (other.call(person, "notes.list", Some(project.id), None, Value::Null))
        .await
        .unwrap();
    assert_eq!(listed["items"], json!(["first"]));
    let twice = restore(&file, RIGHT).await.unwrap_err();
    assert_eq!(twice.code, Code::Conflict, "{twice:?}");
    // The key and the phrase open this file alone, peeked, landed or
    // refused, and are written nowhere: not to the store, a receipt, a log
    // or a problem of the machine it opened on (#4239).
    for path in walkdir(there.path()).into_iter().chain(walkdir(&folder)) {
        let Ok(bytes) = std::fs::read(&path) else {
            continue;
        };
        for (what, words) in [("key", seven), ("phrase", RIGHT)] {
            let has = bytes.windows(words.len()).any(|w| w == words.as_bytes());
            assert!(!has, "{} holds the {what}", path.display());
        }
    }
    drop(other);
    drop(kernel);
    let _again = open(here.path(), owner, &notes).await;
    assert!(!stale.exists(), "swept as the engine starts again");
}

/// Hands `project` to `to`, named `name`, once no effect of it runs: each
/// note added queues one, which may run still. Answers the epoch.
async fn hand_on(
    kernel: &Kernel,
    project: ProjectId,
    to: &str,
    name: &str,
    by: Participant,
) -> u64 {
    for _ in 0..500 {
        match kernel.hand_off(project, to.into(), name.into(), by).await {
            Err(refused) if refused.message.contains("runs now") => {
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
            handed => return handed.unwrap(),
        }
    }
    panic!("an effect of the Project never ended");
}

/// A Project handed to another machine refuses every write and says where
/// it went, by its log, again as the engine starts; it lands only on the
/// machine it was handed to, which takes writes again (ADR 0184,
/// decision 7).
#[tokio::test]
async fn a_project_handed_on_is_read_here_and_lands_only_where_it_went() {
    let (here, there) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let owner = PersonId::new();
    let notes = Notes::default();
    let person = Participant::Person(owner);
    let kernel = open(here.path(), owner, &notes).await;
    let project = create(&kernel, owner, "Atlas").await;
    add(&kernel, person, &project, "first").await.unwrap();

    // Handed elsewhere and taken back, at the next epoch: written to again.
    let away = hand_on(&kernel, project.id, "elsewhere", "devbox", person);
    assert_eq!(away.await, 1);
    let refused = add(&kernel, person, &project, "late").await.unwrap_err();
    assert_eq!(refused.code, Code::Conflict, "{refused:?}");
    assert!(refused.message.contains("moved to devbox"), "{refused:?}");
    let twice = kernel.hand_off(project.id, "x".to_owned(), "x".to_owned(), person);
    assert_eq!(twice.await.unwrap_err().code, Code::Conflict, "handed once");
    let wrong = kernel.take_back(project.id, 7, person).await.unwrap_err();
    assert_eq!(wrong.code, Code::Conflict, "not that move");
    kernel.take_back(project.id, 1, person).await.unwrap();
    add(&kernel, person, &project, "second").await.unwrap();
    let mine = (kernel.hand_off(project.id, host_of(here.path()), "arc".into(), person)).await;
    assert_eq!(mine.unwrap_err().code, Code::Invalid, "not to itself");
    let unhanded = std::fs::File::create(here.path().join("unhanded.banda")).unwrap();
    let sealed = banda_kernel::SealedFor::Machine("machine-key".to_owned());
    let unhanded = kernel.pack(project.id, sealed, unhanded).await.unwrap_err();
    assert_eq!(
        unhanded.code,
        Code::Conflict,
        "a move's file of a Project handed nowhere"
    );

    // Handed to a machine: fenced as the engine starts again too.
    let there_key = host_of(there.path());
    let to = hand_on(&kernel, project.id, &there_key, "there", person);
    assert_eq!(to.await, 3, "taken back at 2");
    drop(kernel);
    let kernel = reopen(here.path(), owner, &notes, 1).await;
    let again = add(&kernel, person, &project, "late").await.unwrap_err();
    assert_eq!(again.code, Code::Conflict, "fenced by its log: {again:?}");
    let listed = (kernel.call(person, "notes.list", Some(project.id), None, Value::Null))
        .await
        .unwrap();
    assert_eq!(
        listed["items"],
        json!(["first", "second"]),
        "read as it was"
    );

    let file = here.path().join("atlas.banda");
    let made = std::fs::File::create(&file).unwrap();
    let sealed = banda_kernel::SealedFor::Machine("machine-key".to_owned());
    let contents = kernel.pack(project.id, sealed, made).await.unwrap();
    assert_eq!(contents.projects[0].epoch, 3);

    // Its target opens it by its own key, and it is written to there.
    let other = open(there.path(), owner, &notes).await;
    let folder = there.path().join("Atlas");
    let landing = Landing {
        folder: folder.clone(),
        anew: false,
        trusted: false,
        by: person,
    };
    let opened = std::fs::File::open(&file).unwrap();
    let (_, landed) = other
        .unpack(opened, Opening::Machine, landing)
        .await
        .unwrap();
    assert_eq!(landed.id, project.id);
    let summary = |id| ProjectSummary {
        id,
        ..landed.clone()
    };
    add(&other, person, &summary(project.id), "third")
        .await
        .unwrap();
    drop(other);
    let other = reopen(there.path(), owner, &notes, 1).await;
    add(&other, person, &summary(project.id), "after a start")
        .await
        .unwrap();

    // Handed on from there to a machine that is not this one: refused
    // here, and nothing of it left.
    let on = hand_on(&other, project.id, "elsewhere", "devbox", person);
    assert_eq!(on.await, 4);
    let file = there.path().join("on.banda");
    let made = std::fs::File::create(&file).unwrap();
    let sealed = banda_kernel::SealedFor::Machine("machine-key".to_owned());
    other.pack(project.id, sealed, made).await.unwrap();
    let backup = there.path().join("backup.banda");
    let made = std::fs::File::create(&backup).unwrap();
    let whose = banda_kernel::SealedFor::Person(owner);
    other.pack(project.id, whose, made).await.unwrap();
    let third = tempfile::tempdir().unwrap();
    let kernel = open(third.path(), owner, &notes).await;
    let folder = third.path().join("Atlas");
    let landing = Landing {
        folder: folder.clone(),
        anew: false,
        trusted: false,
        by: person,
    };
    let opened = std::fs::File::open(&file).unwrap();
    let refused = kernel
        .unpack(opened, Opening::Machine, landing)
        .await
        .unwrap_err();
    assert_eq!(refused.code, Code::Forbidden, "{refused:?}");
    assert!(
        refused.message.contains("to devbox, not to this machine"),
        "{refused:?}"
    );
    assert!(!folder.exists() && kernel.projects().await.is_empty());

    // The Person's own backup of it lands anywhere, as they restore it,
    // and is written to there: where its move never arrived, a way back.
    // It is taken back at the next epoch, so the move's copy is the older.
    let landing = Landing {
        folder: folder.clone(),
        anew: false,
        trusted: false,
        by: person,
    };
    let opened = std::fs::File::open(&backup).unwrap();
    let restored = kernel.unpack(opened, Opening::Phrase(RIGHT.to_owned()), landing);
    let (_, restored) = restored.await.unwrap();
    add(&kernel, person, &restored, "restored").await.unwrap();
    let again = std::fs::File::create(third.path().join("again.banda")).unwrap();
    let whose = banda_kernel::SealedFor::Person(owner);
    let again = kernel.pack(project.id, whose, again).await.unwrap();
    assert_eq!(again.projects[0].epoch, 5, "past the move's 4");
}

/// Moves `id` from `from` to the machine whose engine's folder is `to_root`
/// by a file at `file`, which `to` lands in `folder`: what `to` answers.
async fn move_by_file(
    (from, to): (&Kernel, &Kernel),
    id: ProjectId,
    to_root: &Path,
    (file, folder): (&Path, &Path),
    by: Participant,
) -> Result<ProjectSummary, Refusal> {
    hand_on(from, id, &host_of(to_root), "there", by).await;
    let made = std::fs::File::create(file).unwrap();
    let sealed = banda_kernel::SealedFor::Machine("machine-key".to_owned());
    from.pack(id, sealed, made).await.unwrap();
    land_moved(to, file, folder, by).await
}

/// The notes of the Project `id` on `kernel`, as `by` reads them.
async fn notes_of(kernel: &Kernel, by: Participant, id: ProjectId) -> Value {
    let listed = kernel.call(by, "notes.list", Some(id), None, Value::Null);
    listed.await.unwrap()["items"].clone()
}

/// Lands the move's file at `file` on `to`, in `folder`.
async fn land_moved(
    to: &Kernel,
    file: &Path,
    folder: &Path,
    by: Participant,
) -> Result<ProjectSummary, Refusal> {
    land(to, file, folder, Opening::Machine, by).await
}

/// Lands the file at `file`, opened so, on `to`, in `folder`.
async fn land(
    to: &Kernel,
    file: &Path,
    folder: &Path,
    opening: Opening,
    by: Participant,
) -> Result<ProjectSummary, Refusal> {
    let landing = Landing {
        folder: folder.to_owned(),
        anew: false,
        trusted: false,
        by,
    };
    let opened = std::fs::File::open(file).unwrap();
    let landed = to.unpack(opened, opening, landing).await;
    landed.map(|(_, project)| project)
}

/// A Project moved back takes the place of the copy it left, under its id,
/// and so on each move; a file of it that is the older is refused; one of
/// a copy that changed apart from the one here replaces nothing, and fences
/// the one here till the Person keeps it (#3064).
#[tokio::test]
async fn a_project_moved_back_replaces_its_copy_and_two_changed_apart_are_doubled() {
    let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let owner = PersonId::new();
    let notes = Notes::default();
    let person = Participant::Person(owner);
    let (here, there) = (
        open(a.path(), owner, &notes).await,
        open(b.path(), owner, &notes).await,
    );
    let project = create(&here, owner, "Atlas").await;
    add(&here, person, &project, "first").await.unwrap();

    let to_b = (a.path().join("1.banda"), b.path().join("Atlas"));
    let moves = (&*here, &*there);
    let landed = move_by_file(moves, project.id, b.path(), (&to_b.0, &to_b.1), person);
    assert_eq!(landed.await.unwrap().id, project.id);
    add(&there, person, &project, "on b").await.unwrap();
    let to_a = (b.path().join("2.banda"), a.path().join("Back"));
    let moves = (&*there, &*here);
    let back = move_by_file(moves, project.id, a.path(), (&to_a.0, &to_a.1), person).await;
    assert_eq!(back.unwrap().id, project.id, "under its own id");
    assert_eq!(
        notes_of(&here, person, project.id).await,
        json!(["first", "on b"])
    );
    add(&here, person, &project, "back").await.unwrap();
    assert_eq!(
        here.projects().await.len(),
        1,
        "in the place of the one it left"
    );
    let older = land_moved(&here, &to_a.0, &a.path().join("Older"), person).await;
    let older = older.unwrap_err();
    assert!(
        older.message.contains("on this machine already"),
        "{older:?}"
    );
    let to_b = (a.path().join("3.banda"), b.path().join("Again"));
    let moves = (&*here, &*there);
    let again = move_by_file(moves, project.id, b.path(), (&to_b.0, &to_b.1), person).await;
    assert_eq!(again.unwrap().id, project.id, "and again there");

    // Taken back here as there it changed too: two copies changed apart.
    here.take_back(project.id, 3, person).await.unwrap();
    add(&here, person, &project, "here alone").await.unwrap();
    add(&there, person, &project, "there alone").await.unwrap();
    let to_a = (b.path().join("4.banda"), a.path().join("Apart"));
    let moves = (&*there, &*here);
    let apart = move_by_file(moves, project.id, a.path(), (&to_a.0, &to_a.1), person).await;
    let apart = apart.unwrap_err();
    assert!(
        apart.message.contains("on another machine since a move"),
        "no network names it: {apart:?}"
    );
    assert!(!to_a.1.exists() || std::fs::read_dir(&to_a.1).unwrap().next().is_none());
    let fenced = add(&here, person, &project, "late").await.unwrap_err();
    assert!(fenced.message.contains("keep one copy"), "{fenced:?}");
    let twice = land_moved(&here, &to_a.0, &a.path().join("Twice"), person).await;
    assert!(twice.unwrap_err().message.contains("keep one copy"));
    let kept = json!(["first", "on b", "back", "here alone"]);
    assert_eq!(
        notes_of(&here, person, project.id).await,
        kept,
        "read, and nothing replaced"
    );
    // Kept here: taken back past both.
    here.take_back(project.id, 4, person).await.unwrap();
    add(&here, person, &project, "kept here").await.unwrap();
}

/// A Person's backup of a Project made where it arrived replaces the copy
/// it left, fenced since, whatever its epoch: its log holds the move. A
/// second file of a copy changed apart leaves the fence up as it was.
#[tokio::test]
async fn a_backup_made_where_it_arrived_replaces_the_copy_it_left() {
    let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let owner = PersonId::new();
    let notes = Notes::default();
    let person = Participant::Person(owner);
    let (here, there) = (
        open(a.path(), owner, &notes).await,
        open(b.path(), owner, &notes).await,
    );
    let project = create(&here, owner, "Atlas").await;
    // A backup made before the move, which the move goes past.
    let before = a.path().join("before.banda");
    let made = std::fs::File::create(&before).unwrap();
    let whose = banda_kernel::SealedFor::Person(owner);
    here.pack(project.id, whose, made).await.unwrap();
    let to_b = (a.path().join("1.banda"), b.path().join("Atlas"));
    let moves = (&*here, &*there);
    let landed = move_by_file(moves, project.id, b.path(), (&to_b.0, &to_b.1), person);
    assert_eq!(landed.await.unwrap().id, project.id);
    add(&there, person, &project, "on b").await.unwrap();
    // Its source asks whether the move landed: there, at its epoch; not
    // at the source, whose log holds the move to another machine.
    for (kernel, epoch, landed) in [(&there, 1, true), (&there, 2, false), (&here, 1, false)] {
        let ask = json!({ "project": project.id, "epoch": epoch });
        let said = kernel
            .call(person, "projects.landed", None, None, ask)
            .await;
        assert_eq!(said.unwrap(), json!(landed), "at {epoch}");
    }
    let elsewhere = json!({ "project": ProjectId::new(), "epoch": 1 });
    let said = there.call(person, "projects.landed", None, None, elsewhere);
    assert_eq!(said.await.unwrap(), json!(false), "never there");

    let file = b.path().join("backup.banda");
    let made = std::fs::File::create(&file).unwrap();
    let whose = banda_kernel::SealedFor::Person(owner);
    there.pack(project.id, whose, made).await.unwrap();
    // A window follows the copy it left: what was added there alone, as a
    // backup made before the note was published says too that it was not
    // (#3825).
    let hello = json!({ "type": "hello", "protocol": 1, "token": "secret" });
    let (mut window, _) = connect(serve(&here, owner).await, hello).await;
    let follow = |id: u64| json!({ "type": "subscribe", "id": id, "project": project.id, "after": 0, "filter": { "module": "notes", "kinds": ["added"] } });
    say(&mut window, follow(1)).await;
    assert_eq!(next(&mut window).await["ok"]["subscription"], 1);
    // Peeked here, the file made after the move takes the place of the
    // copy it left, and the one made before lands only anew.
    for (file, here_still) in [(&file, false), (&before, true)] {
        let ask = json!({ "from": file, "phrase": RIGHT });
        let peeked = here.call(person, "projects.peek", None, None, ask);
        let peeked = peeked.await.unwrap();
        assert_eq!(peeked["here"], json!(here_still), "{}", file.display());
    }
    let landing = Landing {
        folder: a.path().join("Restored"),
        anew: false,
        trusted: false,
        by: person,
    };
    let opened = std::fs::File::open(&file).unwrap();
    let restored = here.unpack(opened, Opening::Phrase(RIGHT.to_owned()), landing);
    let (_, restored) = restored.await.unwrap();
    assert_eq!(restored.id, project.id, "under its own id");
    assert_eq!(here.projects().await.len(), 1);
    assert_eq!(notes_of(&here, person, project.id).await, json!(["on b"]));
    // It reads again now that the Project is open, and goes on from there;
    // of one that is gone for good it hears nothing (#3735).
    assert_eq!(
        next(&mut window).await,
        json!({ "type": "resync", "subscription": 1 })
    );
    say(&mut window, follow(2)).await;
    assert_eq!(next(&mut window).await["ok"]["subscription"], 2);
    assert_eq!(next(&mut window).await["event"]["payload"]["text"], "on b");
    // One that was away meanwhile comes back with its place in the log that
    // was here, which this one has not come to (#3783).
    let mut away = follow(3);
    away["after"] = json!(1_000);
    say(&mut window, away).await;
    assert_eq!(next(&mut window).await["ok"]["subscription"], 3);
    assert_eq!(
        next(&mut window).await,
        json!({ "type": "resync", "subscription": 3 })
    );
    projects(&here, owner, "remove", json!({ "project": project.id }))
        .await
        .unwrap();
    create(&here, owner, "Other").await;
    let silent = tokio::time::timeout(Duration::from_millis(100), next(&mut window));
    assert!(silent.await.is_err(), "the Projects' list says it went");
}

/// A Project is not handed on while one of its effects runs, whose end
/// neither machine would then write; once it settled, it is, and what
/// still waits goes with it: a worker here leases none of it.
#[tokio::test]
async fn a_project_is_not_handed_on_while_an_effect_of_it_runs() {
    let root = tempfile::tempdir().unwrap();
    let (owner, posts) = (PersonId::new(), Posts::default());
    let kernel = Kernel::builder(root.path(), root.path().join(".data"), owner)
        .module(posts.clone())
        .sealer(Phrased(host_of(root.path())))
        .open()
        .await
        .unwrap();
    let project = create(&kernel, owner, "Work").await;
    let person = Participant::Person(owner);
    post(&kernel, owner, &project, "post", "a").await;
    post(&kernel, owner, &project, "post", "b").await;
    let worker = worker_of(&posts);
    let minute = Duration::from_secs(60);
    let lease = worker.lease("w1", &["post"], minute).await.unwrap();
    let lease = lease.expect("the engine left it for a worker");

    let hand = || kernel.hand_off(project.id, "elsewhere".into(), "devbox".into(), person);
    let refused = hand().await.unwrap_err();
    assert_eq!(refused.code, Code::Conflict, "{refused:?}");
    assert!(refused.message.contains("runs now"), "{refused:?}");
    worker
        .finish(lease.claim, posted("w1", person))
        .await
        .unwrap();
    assert_eq!(hand().await.unwrap(), 1);
    let left = worker.lease("w2", &["post"], minute).await.unwrap();
    assert!(left.is_none(), "b waits, and goes with the file");
}

/// What a Project's file abandoned of its outbox, each effect's module
/// hears as the file's Project opens, once; one it cannot settle stays
/// unheard, and the Project opens all the same. The Project the file was
/// made of hears nothing, and its effects still wait there (#3555).
#[tokio::test]
async fn a_module_hears_once_what_a_projects_file_abandoned_as_it_lands() {
    let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let owner = PersonId::new();
    let (posts_a, posts_b) = (Posts::default(), Posts::default());
    let here = open_posts(a.path(), owner, &posts_a).await;
    let project = create(&here, owner, "Work").await;
    post(&here, owner, &project, "post", "a").await;
    post(&here, owner, &project, "notify", "b").await;
    // One its module cannot settle stays unheard, and holds back nothing.
    post(&here, owner, &project, "notify", "stuck").await;
    let file = a.path().join("work.banda");
    let made = std::fs::File::create(&file).unwrap();
    let whose = banda_kernel::SealedFor::Person(owner);
    here.pack(project.id, whose, made).await.unwrap();
    assert_eq!(lost(&here, &project).await, Vec::<Value>::new());
    let minute = Duration::from_secs(60);
    let waits = worker_of(&posts_a).lease("w1", &["post"], minute).await;
    assert!(
        waits.unwrap().is_some(),
        "it still runs where it was queued"
    );

    let there = open_posts(b.path(), owner, &posts_b).await;
    let (folder, opening) = (b.path().join("Work"), Opening::Phrase(RIGHT.to_owned()));
    let landed = land(&there, &file, &folder, opening, Participant::Person(owner));
    let landed = landed.await.unwrap();
    let both = vec![
        json!({ "kind": "post", "how": "abandoned" }),
        json!({ "kind": "notify", "how": "abandoned" }),
    ];
    assert_eq!(lost(&there, &landed).await, both);
    // That the Project was restored, it heard before (#4767).
    let restored = ["restored", "lost", "lost"];
    assert_eq!(heard(&there, &landed).await, restored);
    let none = worker_of(&posts_b)
        .lease("w2", &["post", "notify"], minute)
        .await;
    assert!(none.unwrap().is_none(), "never run from the file");

    // Opened again, it hears nothing more.
    let there = restart_posts(there, b.path(), owner, &posts_b).await;
    assert_eq!(lost(&there, &landed).await, both);
    assert_eq!(heard(&there, &landed).await, restored);
}

/// What a module says it heard of its Project's file, in order.
async fn heard(kernel: &Kernel, project: &ProjectSummary) -> Vec<String> {
    let mut kinds = kinds(kernel, project).await;
    kinds.retain(|kind| ["restored", "lost"].contains(&&**kind));
    kinds
}

/// A Project that moved here goes on: its modules hear what its file
/// carried, and not that it was restored (ADR 0184, decision 6; #4767).
#[tokio::test]
async fn a_module_does_not_hear_of_a_project_that_moved_that_it_was_restored() {
    let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let owner = PersonId::new();
    let posts = Posts::default();
    let here = open_posts(a.path(), owner, &posts).await;
    let project = create(&here, owner, "Work").await;
    post(&here, owner, &project, "post", "a").await;
    let there = open_posts(b.path(), owner, &posts).await;
    let (carried, folder) = (b.path().join("move.banda"), b.path().join("Work"));
    let (roads, by) = ((&*here, &*there), Participant::Person(owner));
    let moved = move_by_file(roads, project.id, b.path(), (&carried, &folder), by);
    assert_eq!(heard(&there, &moved.await.unwrap()).await, ["lost"]);
}

/// A file one of whose modules cannot write that it was restored does not
/// land, so nothing it carried goes on by itself (#4767).
#[tokio::test]
async fn a_file_does_not_land_where_a_module_cannot_say_it_was_restored() {
    let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let owner = PersonId::new();
    let here = open_posts(a.path(), owner, &Posts::default()).await;
    let project = create(&here, owner, "Work").await;
    post(&here, owner, &project, "post", "a").await;
    let file = a.path().join("work.banda");
    let made = std::fs::File::create(&file).unwrap();
    let whose = banda_kernel::SealedFor::Person(owner);
    here.pack(project.id, whose, made).await.unwrap();

    let shy = Posts {
        shy: true,
        ..Posts::default()
    };
    let there = open_posts(b.path(), owner, &shy).await;
    let (folder, opening) = (b.path().join("Work"), Opening::Phrase(RIGHT.to_owned()));
    let landed = land(&there, &file, &folder, opening, Participant::Person(owner));
    let refused = landed.await.map(|_| ()).unwrap_err();
    assert!(refused.message.contains("says nothing"), "{refused:?}");
    let gone = there.project(project.id).await.map(|_| ()).unwrap_err();
    assert_eq!(gone.code, Code::NotFound, "nothing of it stays");
}

/// Where a move's road gives out, as [`Carrier`] carries it.
#[derive(Clone, Copy, PartialEq)]
enum Cut {
    /// Nowhere: it lands.
    Not,
    /// Its pieces came, and it never arrived.
    BeforeArrive,
    /// It arrived, and the answer was lost.
    AfterArrive,
    /// The target answers nothing at all, once asked to land it.
    Silent,
    /// It arrived, and the target answers nothing since.
    Gone,
    /// The road is slow: it goes on once this is another.
    Held,
}

/// Carries a move to the kernel `there` as the engine does on its road:
/// the file in pieces, then its arrival, each as a guest of the Project
/// alone; and asks it there whether it landed, so too.
struct Carrier {
    there: Arc<Kernel>,
    by: Participant,
    cut: Arc<Mutex<Cut>>,
}

#[async_trait::async_trait]
impl banda_kernel::Mover for Carrier {
    async fn carry(
        &self,
        _: &Value,
        id: &str,
        file: &Path,
        arrive: Value,
    ) -> Result<(), (Refusal, bool)> {
        use base64::Engine as _;
        eventually(|| async { *self.cut.lock().unwrap() != Cut::Held }).await;
        let cut = *self.cut.lock().unwrap();
        if cut == Cut::Silent {
            return Err((Refusal::conflict("the road is cut"), true));
        }
        let project: ProjectId = serde_json::from_value(arrive["project"].clone()).unwrap();
        let guest = Caller::from(self.by).as_guest(project, GuestFor::Project);
        let bytes = std::fs::read(file).unwrap();
        for (n, piece) in bytes.chunks(4096).enumerate() {
            let data = base64::engine::general_purpose::STANDARD.encode(piece);
            let piece = json!({ "project": project, "move": id, "at": n * 4096, "data": data });
            let command = Some(CommandId::new());
            let took = self
                .there
                .call(guest.clone(), "projects.take_piece", None, command, piece);
            took.await.map_err(|refused| (refused, false))?;
        }
        if cut == Cut::BeforeArrive {
            return Err((
                Refusal::conflict("the road was cut before it arrived"),
                false,
            ));
        }
        let command = Some(CommandId::new());
        (self
            .there
            .call(guest, "projects.arrive", None, command, arrive))
        .await
        .map_err(|refused| (refused, true))?;
        match cut {
            Cut::AfterArrive | Cut::Gone => {
                Err((Refusal::conflict("the road was cut as it arrived"), true))
            }
            _ => Ok(()),
        }
    }

    async fn ask(&self, _: &Value, method: &str, params: Value) -> Result<Value, Refusal> {
        if matches!(*self.cut.lock().unwrap(), Cut::Silent | Cut::Gone) {
            return Err(Refusal::conflict("no answer"));
        }
        let project: ProjectId = serde_json::from_value(params["project"].clone()).unwrap();
        let guest = Caller::from(self.by).as_guest(project, GuestFor::Project);
        self.there.call(guest, method, None, None, params).await
    }
}

/// Opens the machine at `here` that moves its Projects to `there`, its
/// road cut as `cut` says.
async fn open_mover(
    here: &Path,
    owner: PersonId,
    notes: &Notes,
    there: Arc<Kernel>,
    cut: Arc<Mutex<Cut>>,
) -> Arc<Kernel> {
    let by = Participant::Person(owner);
    Kernel::builder(here, here.join(".data"), owner)
        .module(notes.clone())
        .sealer(Phrased(host_of(here)))
        .mover(Carrier { there, by, cut })
        .open()
        .await
        .unwrap()
}

/// `projects.move_to` of `project` to the machine at `there`, as `by`,
/// once no effect of it runs; a check alone where `check`.
async fn move_to(
    kernel: &Kernel,
    by: impl Into<Caller>,
    project: ProjectId,
    there: &Path,
    check: bool,
) -> Result<Value, Refusal> {
    let ask = json!({
        "project": project, "to": host_of(there), "name": "there", "seal": "machine-key",
        "door": { "machine": "there" }, "folder": there.join("Atlas"), "check": check,
    });
    moved(kernel, by, ask).await
}

/// `projects.move_to` asked `ask`, as `by`, once no effect of its Project
/// runs.
async fn moved(kernel: &Kernel, by: impl Into<Caller>, ask: Value) -> Result<Value, Refusal> {
    let by = by.into();
    for _ in 0..500 {
        let command = Some(CommandId::new());
        match kernel
            .call(by.clone(), "projects.move_to", None, command, ask.clone())
            .await
        {
            Err(refused) if refused.message.contains("runs now") => {
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
            moved => return moved,
        }
    }
    panic!("an effect of the Project never ended");
}

/// A Project moves by `projects.move_to`: a check says what stays and how
/// it lands and moves nothing, and the move carries it whole to the
/// machine it names, which writes to it there while this one reads it
/// fenced; its file is left on neither (ADR 0184, decision 7; #3064).
#[tokio::test]
async fn a_project_moves_to_another_machine_by_its_method() {
    let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let owner = PersonId::new();
    let (notes, person) = (Notes::default(), Participant::Person(owner));
    let there = open(b.path(), owner, &notes).await;
    let cut = Arc::new(Mutex::new(Cut::Not));
    let here = open_mover(a.path(), owner, &notes, there.clone(), cut).await;
    let project = create(&here, owner, "Atlas").await;
    add(&here, person, &project, "first").await.unwrap();
    let trust = json!({ "project": project.id, "trusted": true });
    projects(&here, owner, "trust", trust).await.unwrap();

    let none = move_to(&there, person, project.id, a.path(), false).await;
    assert!(none.unwrap_err().message.contains("moves no Project"));
    let checked = move_to(&here, person, project.id, b.path(), true)
        .await
        .unwrap();
    assert_eq!(checked["held"], json!([]));
    assert_eq!(checked["trusted"], json!(true), "a Person's move");
    assert_eq!(checked["epoch"], Value::Null, "a check moves nothing");
    let folder = checked["left_out"][0].clone();
    assert_eq!(folder["why"], json!("folder"), "no Copier bundles it here");
    let agent = Caller::agent(AgentId::new(), project.id);
    let by_agent = move_to(&here, agent, project.id, b.path(), true).await;
    assert_eq!(
        by_agent.unwrap()["trusted"],
        json!(false),
        "never an Agent's"
    );
    add(&here, person, &project, "second").await.unwrap();

    let moved = move_to(&here, person, project.id, b.path(), false)
        .await
        .unwrap();
    assert_eq!(moved["left_out"], json!([folder]), "said as it moved too");
    assert_eq!(moved["epoch"], json!(1));
    let late = add(&here, person, &project, "late").await.unwrap_err();
    assert!(late.message.contains("moved to there"), "{late:?}");
    let landed = there.projects().await.remove(0);
    assert_eq!(landed.id, project.id);
    assert!(landed.trusted, "trusted there as here, by a Person's move");
    add(&there, person, &landed, "third").await.unwrap();
    let all = json!(["first", "second", "third"]);
    assert_eq!(notes_of(&there, person, project.id).await, all);
    // Made apart where it goes from, and waiting in `moves` where it comes.
    for moves in [
        a.path().join(".data/moves-out"),
        b.path().join(".data/moves"),
    ] {
        let left = walkdir(&moves);
        let files: Vec<_> = left.into_iter().filter(|path| path.is_file()).collect();
        assert_eq!(files, Vec::<PathBuf>::new(), "no move's file is left");
    }
}

/// A move cut before it arrived is taken back, and the Project is written
/// to here again; one whose answer was lost as it arrived is a move; one
/// the target says nothing of stays fenced, and the next move asks it
/// first and carries it again (ADR 0184, decision 7).
#[tokio::test]
async fn a_move_cut_short_is_taken_back_or_stays_fenced_till_its_target_answers() {
    let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let owner = PersonId::new();
    let (notes, person) = (Notes::default(), Participant::Person(owner));
    let there = open(b.path(), owner, &notes).await;
    let cut = Arc::new(Mutex::new(Cut::BeforeArrive));
    let here = open_mover(a.path(), owner, &notes, there.clone(), cut.clone()).await;
    let project = create(&here, owner, "Atlas").await;
    add(&here, person, &project, "first").await.unwrap();

    // A file never made here was carried nowhere: the fence is lifted,
    // and nothing is asked there.
    let unmade = json!({
        "project": project.id, "to": host_of(b.path()), "name": "there", "seal": "no-key",
        "door": { "machine": "there" }, "folder": b.path().join("Atlas"),
    });
    let unmade = moved(&here, person, unmade).await.unwrap_err();
    assert!(
        unmade.message.contains("no machine's seal key"),
        "{unmade:?}"
    );
    add(&here, person, &project, "not fenced").await.unwrap();

    let refused = move_to(&here, person, project.id, b.path(), false).await;
    let refused = refused.unwrap_err();
    assert!(
        refused.message.contains("it is here as it was"),
        "{refused:?}"
    );
    add(&here, person, &project, "second").await.unwrap();
    assert!(there.projects().await.is_empty());

    *cut.lock().unwrap() = Cut::Silent;
    let silent = move_to(&here, person, project.id, b.path(), false).await;
    let silent = silent.unwrap_err();
    assert!(silent.message.contains("stays fenced here"), "{silent:?}");
    assert!(
        silent.message.contains("it said: no answer"),
        "why: {silent:?}"
    );
    let fenced = add(&here, person, &project, "late").await.unwrap_err();
    assert!(fenced.message.contains("moved to there"), "{fenced:?}");

    *cut.lock().unwrap() = Cut::AfterArrive;
    let moved = move_to(&here, person, project.id, b.path(), false)
        .await
        .unwrap();
    assert_eq!(moved["epoch"], json!(7), "taken back at 6, unheard at 5");
    let all = json!(["first", "not fenced", "second"]);
    assert_eq!(notes_of(&there, person, project.id).await, all);
    *cut.lock().unwrap() = Cut::Not;
    let again = move_to(&here, person, project.id, b.path(), false)
        .await
        .unwrap();
    assert_eq!(
        again["epoch"],
        json!(7),
        "it landed there: asked, not carried"
    );
}

/// A Project moved to a machine that never answers is kept here by its
/// Person, an admin, and by no Agent, once a check said what follows. What
/// arrived there goes on apart, and neither is lost as the two meet: there
/// it is kept by the same method (#3578).
#[tokio::test]
async fn a_person_keeps_here_a_project_whose_other_machine_never_answers() {
    let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let owner = PersonId::new();
    let (notes, person) = (Notes::default(), Participant::Person(owner));
    let there = open(b.path(), owner, &notes).await;
    let cut = Arc::new(Mutex::new(Cut::Gone));
    let here = open_mover(a.path(), owner, &notes, there.clone(), cut.clone()).await;
    let project = create(&here, owner, "Atlas").await;
    add(&here, person, &project, "first").await.unwrap();
    let keep = async |kernel: &Kernel, by: Caller, with: Value| {
        let mut ask = json!({ "project": project.id });
        (ask.as_object_mut().unwrap()).extend(with.as_object().unwrap().clone());
        let command = Some(CommandId::new());
        (kernel.call(by, "projects.keep_here", None, command, ask)).await
    };

    let never = keep(&here, person.into(), json!({})).await.unwrap_err();
    assert!(
        never.message.contains("on this machine already"),
        "{never:?}"
    );
    let unheard = move_to(&here, person, project.id, b.path(), false).await;
    let unheard = unheard.unwrap_err();
    assert!(
        unheard.message.contains("by projects.keep_here"),
        "the way out is named: {unheard:?}"
    );

    // A check says where it went and what follows, and lifts nothing.
    let check = json!({ "check": true });
    let said = keep(&here, person.into(), check.clone()).await.unwrap();
    assert_eq!(said["to"], json!(host_of(b.path())));
    assert_eq!(
        (&said["name"], &said["epoch"]),
        (&json!("there"), &json!(1))
    );
    assert!(said["at"].as_i64().unwrap() > 0);
    let follows = said["follows"].as_str().unwrap();
    assert!(
        follows.starts_with("If it arrived on there, it goes on there apart"),
        "{follows}"
    );
    // No Agent does, where its Project is trusted too.
    let agent = || Caller::agent(AgentId::new(), project.id);
    for (trusted, words) in [
        (false, "Only the owner or an admin of this machine"),
        (true, "Only a Person who is an admin of this machine"),
    ] {
        let trust = json!({ "project": project.id, "trusted": trusted });
        projects(&here, owner, "trust", trust).await.unwrap();
        let refused = keep(&here, agent(), json!({})).await.unwrap_err();
        assert_eq!(refused.code, Code::Forbidden);
        assert!(refused.message.starts_with(words), "{refused:?}");
    }
    let stranger = Participant::Person(PersonId::new());
    let refused = keep(&here, stranger.into(), json!({})).await.unwrap_err();
    assert_eq!(refused.code, Code::Forbidden, "{refused:?}");
    let other = keep(&here, person.into(), json!({ "epoch": 7 })).await;
    assert_eq!(other.unwrap_err().code, Code::Conflict, "not that move");
    let unsaid = keep(&here, person.into(), json!({})).await;
    assert_eq!(unsaid.unwrap_err().code, Code::Invalid, "no epoch said");
    let fenced = add(&here, person, &project, "late").await.unwrap_err();
    assert!(fenced.message.contains("moved to there"), "{fenced:?}");

    let kept = keep(&here, person.into(), json!({ "epoch": 1 }));
    assert_eq!(kept.await.unwrap(), said);
    add(&here, person, &project, "here alone").await.unwrap();
    let again = keep(&here, person.into(), json!({ "epoch": 1 }));
    assert_eq!(again.await.unwrap(), said, "its answer was lost");

    // It had arrived, and the machine is back: moved there again, the two
    // meet as changed apart. This one stays as it is, and that one is kept
    // there by its Person.
    add(&there, person, &project, "there alone").await.unwrap();
    *cut.lock().unwrap() = Cut::Not;
    let again = json!({
        "project": project.id, "to": host_of(b.path()), "name": "there", "seal": "machine-key",
        "door": { "machine": "there" }, "folder": b.path().join("Again"),
    });
    let met = moved(&here, person, again).await.unwrap_err();
    assert!(met.message.contains("it is here as it was"), "{met:?}");
    add(&here, person, &project, "on").await.unwrap();
    let doubled = add(&there, person, &project, "late").await.unwrap_err();
    assert!(doubled.message.contains("keep one copy"), "{doubled:?}");
    let said = keep(&there, person.into(), check).await.unwrap();
    let follows = said["follows"].as_str().unwrap();
    assert!(follows.starts_with("The one on another machine goes on there apart"));
    let epoch = json!({ "epoch": said["epoch"] });
    keep(&there, person.into(), epoch).await.unwrap();
    add(&there, person, &project, "kept").await.unwrap();
    let ours = json!(["first", "here alone", "on"]);
    assert_eq!(notes_of(&here, person, project.id).await, ours);
    let theirs = json!(["first", "there alone", "kept"]);
    assert_eq!(notes_of(&there, person, project.id).await, theirs);

    // A move under way is not cut from under itself, nor holds back
    // another's.
    let away = hand_on(&here, project.id, "elsewhere", "devbox", person).await;
    let other = create(&here, owner, "Borea").await;
    *cut.lock().unwrap() = Cut::Held;
    let carried = move_to(&here, person, other.id, b.path(), false);
    let asked = async {
        eventually(|| async { add(&here, person, &other, "waits").await.is_err() }).await;
        let ask = json!({ "project": other.id, "epoch": 1 });
        let busy = keep(&here, person.into(), ask).await;
        let free = keep(&here, person.into(), json!({ "epoch": away })).await;
        assert_eq!(free.unwrap()["epoch"], json!(away));
        *cut.lock().unwrap() = Cut::Silent;
        busy
    };
    let (carried, busy) = tokio::join!(carried, asked);
    assert_eq!(busy.unwrap_err().code, Code::Busy);
    let carried = carried.unwrap_err();
    assert!(carried.message.contains("stays fenced here"), "{carried:?}");
}

/// `projects.take_piece`, `projects.arrive` and `projects.landed` are the
/// only methods of the kernel's a guest reaches, for its own Project alone,
/// and a member reaches neither of the first two; `landed` answers one
/// boolean; a file of another Project than its guest's is not landed.
#[tokio::test]
async fn a_guest_reaches_a_move_of_its_own_project_alone() {
    let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let owner = PersonId::new();
    let (notes, person) = (Notes::default(), Participant::Person(owner));
    let here = open(a.path(), owner, &notes).await;
    let there = open(b.path(), owner, &notes).await;
    let project = create(&here, owner, "Atlas").await;
    let other = ProjectId::new();
    let guest = Caller::from(person).as_guest(other, GuestFor::Project);
    let id = Uuid::new_v4().to_string();
    let piece = |project: ProjectId| json!({ "project": project, "move": id, "at": 0, "data": "" });
    let call = |by: Caller, method: &'static str, params: Value| {
        there.call(by, method, None, Some(CommandId::new()), params)
    };

    let member = call(person.into(), "projects.take_piece", piece(other)).await;
    assert_eq!(member.unwrap_err().code, Code::Forbidden, "a member's");
    let elsewhere = call(guest.clone(), "projects.take_piece", piece(project.id)).await;
    assert_eq!(
        elsewhere.unwrap_err().code,
        Code::Forbidden,
        "another Project"
    );
    let listed = call(guest.clone(), "projects.list", Value::Null).await;
    assert_eq!(listed.unwrap_err().code, Code::Forbidden, "no other method");
    let landed = |project: ProjectId| json!({ "project": project, "epoch": 1 });
    let asked = there.call(
        guest.clone(),
        "projects.landed",
        None,
        None,
        landed(project.id),
    );
    assert_eq!(
        asked.await.unwrap_err().code,
        Code::Forbidden,
        "another Project's"
    );
    let asked = there.call(guest.clone(), "projects.landed", None, None, landed(other));
    assert_eq!(
        asked.await.unwrap(),
        json!(false),
        "one boolean, and nothing else"
    );
    // A machine of the network, come to bring what its Projects deliver,
    // moves none here; nor does one expected to bring a Task into it
    // (#3596), though it reaches that Task's move.
    for of in [GuestFor::Network, GuestFor::Module] {
        let by = Caller::from(person).as_guest(other, of);
        let asked = there.call(by.clone(), "projects.landed", None, None, landed(other));
        assert_eq!(asked.await.unwrap_err().code, Code::Forbidden, "{of:?}");
        let took = call(by, "projects.take_piece", piece(other)).await;
        let refused = took.unwrap_err();
        assert_eq!(refused.code, Code::Forbidden, "{of:?}");
        let said = refused.message.contains("moves: true");
        assert_eq!(said, of == GuestFor::Module, "{refused:?}");
    }

    // The file of `project`, carried as `other`'s, is refused and goes.
    hand_on(&here, project.id, &host_of(b.path()), "there", person).await;
    let file = a.path().join("atlas.banda");
    let sealed = banda_kernel::SealedFor::Machine("machine-key".to_owned());
    let made = std::fs::File::create(&file).unwrap();
    here.pack(project.id, sealed, made).await.unwrap();
    let bytes = std::fs::read(&file).unwrap();
    let data = {
        use base64::Engine as _;
        base64::engine::general_purpose::STANDARD.encode(&bytes)
    };
    let piece = json!({ "project": other, "move": id, "at": 0, "data": data });
    call(guest.clone(), "projects.take_piece", piece)
        .await
        .unwrap();
    let sha256 = {
        use sha2::Digest as _;
        let hash = sha2::Sha256::digest(&bytes);
        hash.iter()
            .map(|byte| format!("{byte:02x}"))
            .collect::<String>()
    };
    let folder = b.path().join("Atlas");
    let arrive = json!({
        "project": other, "move": id, "sha256": sha256, "folder": folder, "trusted": false,
    });
    let refused = call(guest.clone(), "projects.arrive", arrive.clone()).await;
    let refused = refused.unwrap_err();
    assert!(refused.message.contains("another Project"), "{refused:?}");
    assert!(there.projects().await.is_empty() && !folder.exists());
    let gone = call(guest, "projects.arrive", arrive).await.unwrap_err();
    assert_eq!(gone.code, Code::NotFound, "its file went: {gone:?}");
}

/// Every path beneath `root`.
fn walkdir(root: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for entry in std::fs::read_dir(root).unwrap().flatten() {
        let path = entry.path();
        if path.is_dir() {
            found.extend(walkdir(&path));
        }
        found.push(path);
    }
    found
}

#[tokio::test]
async fn the_kernel_s_methods_answer_by_their_names_before_adr_0069() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let kernel = open(root.path(), owner, &Notes::default()).await;
    let project = create(&kernel, owner, "Work").await;
    let person = Participant::Person(owner);

    let listed = kernel
        .call(person, "spaces.list", None, None, json!({}))
        .await
        .unwrap();
    assert_eq!(listed[0]["id"], json!(project.id));
}

#[tokio::test]
async fn a_command_runs_once_and_its_effect_runs_after_commit() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let notes = Notes::default();
    let kernel = open(root.path(), owner, &notes).await;
    let project = create(&kernel, owner, "Work").await;
    let person = Participant::Person(owner);

    let command = CommandId::new();
    let call = || {
        kernel.call(
            person,
            "notes.add",
            Some(project.id),
            Some(command),
            json!({ "text": "once" }),
        )
    };
    let first = call().await.unwrap();
    let second = call().await.unwrap();
    assert_eq!(first, second);

    let missing = kernel
        .call(
            person,
            "notes.add",
            Some(project.id),
            None,
            json!({ "text": "x" }),
        )
        .await;
    assert_eq!(
        missing.unwrap_err().code,
        Code::Invalid,
        "a command needs its ID"
    );

    eventually(|| async { notes.published.lock().unwrap().len() == 1 }).await;
    let listed = kernel
        .call(person, "notes.list", Some(project.id), None, Value::Null)
        .await
        .unwrap();
    assert_eq!(listed["items"], json!(["once"]));
    assert_eq!(
        listed["at"], first["seq"],
        "the view is current at the log's head"
    );
}

/// Calls `notes.stamp` with `params` under `command`, as the owner.
async fn stamp(
    kernel: &Kernel,
    owner: PersonId,
    project: &ProjectSummary,
    command: CommandId,
    params: Value,
) -> Result<Value, Refusal> {
    let person = Participant::Person(owner);
    let stamped = kernel.call(
        person,
        "notes.stamp",
        Some(project.id),
        Some(command),
        params,
    );
    stamped.await
}

#[tokio::test]
async fn every_command_keeps_a_receipt_whatever_its_handler_does() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let notes = Notes::default();
    let kernel = open(root.path(), owner, &notes).await;
    let project = create(&kernel, owner, "Work").await;
    let command = CommandId::new();
    let params = json!({ "to": "a.txt", "from": "b.txt" });

    let first = stamp(&kernel, owner, &project, command, params.clone()).await;
    let again = stamp(&kernel, owner, &project, command, params).await;
    assert_eq!(first, again, "the same command gets the same answer");
    assert_eq!(first.unwrap()["stamp"], 1);
    let reordered = json!({ "from": "b.txt", "to": "a.txt" });
    let reordered = stamp(&kernel, owner, &project, command, reordered).await;
    assert_eq!(reordered, again, "the same params, however ordered");
    assert_eq!(notes.stamped.load(Ordering::SeqCst), 1, "it acted once");

    let other = json!({ "to": "c.txt", "from": "b.txt" });
    let other = stamp(&kernel, owner, &project, command, other).await;
    assert_eq!(other.unwrap_err().code, Code::Conflict, "other params");
    let person = Participant::Person(owner);
    let added = kernel.call(
        person,
        "notes.add",
        Some(project.id),
        Some(command),
        json!({ "text": "x" }),
    );
    assert_eq!(
        added.await.unwrap_err().code,
        Code::Conflict,
        "another method"
    );
    assert_eq!(notes.stamped.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn a_call_keeps_no_receipt_whatever_it_changes() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let notes = Notes::default();
    let kernel = open(root.path(), owner, &notes).await;
    let project = create(&kernel, owner, "Work").await;
    let person = Participant::Person(owner);
    let id = CommandId::new();
    for touch in 1..=2 {
        let touched = kernel.call(
            person,
            "notes.touch",
            Some(project.id),
            Some(id),
            Value::Null,
        );
        assert_eq!(touched.await, Ok(json!(touch)), "a call runs each time");
    }
    let stamped = stamp(&kernel, owner, &project, id, Value::Null).await;
    assert!(stamped.is_ok(), "the ID was never a command's");
}

#[tokio::test]
async fn a_passing_refusal_is_not_kept_and_a_final_one_is() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let notes = Notes::default();
    let kernel = open(root.path(), owner, &notes).await;
    let project = create(&kernel, owner, "Work").await;
    let refuse = |refusal| notes.stamp_refusals.lock().unwrap().push_back(refusal);

    let command = CommandId::new();
    refuse(Refusal::internal());
    let broke = stamp(&kernel, owner, &project, command, Value::Null).await;
    assert_eq!(broke.unwrap_err().code, Code::Internal);
    let again = stamp(&kernel, owner, &project, command, Value::Null).await;
    assert_eq!(again.unwrap()["stamp"], 2, "a resend goes through");

    // What may have run never runs again under its ID.
    for refusal in [
        Refusal::may_have_run("no answer in time"),
        Refusal::conflict("already there"),
    ] {
        let (command, code) = (CommandId::new(), refusal.code.clone());
        refuse(refusal);
        for _ in 0..2 {
            let refused = stamp(&kernel, owner, &project, command, Value::Null).await;
            assert_eq!(refused.unwrap_err().code, code);
        }
    }
    assert_eq!(
        notes.stamped.load(Ordering::SeqCst),
        4,
        "a final refusal is the command's answer: it does not run again"
    );
}

/// Calls `notes.stamp` under `command` as the owner, to run only until
/// `not_after`.
async fn stamp_until(
    kernel: &Kernel,
    owner: PersonId,
    project: &ProjectSummary,
    command: CommandId,
    not_after: i64,
) -> Result<Value, Refusal> {
    let person = Participant::Person(owner);
    let stamped = kernel.answer_in(
        person,
        "notes.stamp",
        Some(project.id),
        None,
        Some(command),
        Some(not_after),
        Value::Null,
    );
    stamped.await.map(|answer| answer.value)
}

#[tokio::test]
async fn a_command_past_its_not_after_is_refused_expired_and_never_runs_and_one_that_ran_gets_its_answer_however_late()
 {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let notes = Notes::default();
    let kernel = open(root.path(), owner, &notes).await;
    let project = create(&kernel, owner, "Work").await;

    // Within its time it runs.
    let ran = CommandId::new();
    let first = stamp_until(&kernel, owner, &project, ran, now_ms() + 60_000).await;
    assert_eq!(first.clone().unwrap()["stamp"], 1);

    // Unseen, and past its time: refused before its module sees it, and
    // that is its answer, so a resend gets it too.
    let late = CommandId::new();
    for _ in 0..2 {
        let refused = stamp_until(&kernel, owner, &project, late, now_ms() - 1).await;
        assert_eq!(refused.unwrap_err().code, Code::Expired);
    }
    let again = stamp(&kernel, owner, &project, late, Value::Null).await;
    assert_eq!(
        again.unwrap_err().code,
        Code::Expired,
        "expired is final: kept, whatever is sent after"
    );
    assert_eq!(
        notes.stamped.load(Ordering::SeqCst),
        1,
        "only the first ran"
    );

    // One that ran, sent again past its time, as one that went as its
    // machine went away: its receipt answers first, never expired.
    let resent = stamp_until(&kernel, owner, &project, ran, now_ms() - 1).await;
    assert_eq!(resent, first);
    assert_eq!(notes.stamped.load(Ordering::SeqCst), 1, "it ran once");
}

#[tokio::test]
async fn a_call_frame_s_not_after_reaches_the_receipt_check() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let notes = Notes::default();
    let kernel = open(root.path(), owner, &notes).await;
    let project = create(&kernel, owner, "Work").await;
    let address = serve(&kernel, owner).await;
    let hello = json!({ "type": "hello", "protocol": 1, "token": "secret" });
    let (mut socket, _) = connect(address, hello).await;
    let stamping = |id: u64, command: CommandId, not_after: i64| {
        json!({
            "type": "call", "id": id, "method": "notes.stamp", "project": project.id,
            "command": command, "not_after": not_after
        })
    };

    let ran = CommandId::new();
    say(&mut socket, stamping(1, ran, now_ms() + 60_000)).await;
    let first = next(&mut socket).await;
    assert_eq!(first["ok"]["stamp"], 1);
    let late = CommandId::new();
    say(&mut socket, stamping(2, late, now_ms() - 1)).await;
    let refused = next(&mut socket).await;
    assert_eq!(refused["id"], 2);
    assert_eq!(refused["error"]["code"], "expired");
    say(&mut socket, stamping(3, ran, now_ms() - 1)).await;
    let resent = next(&mut socket).await;
    assert_eq!(resent["ok"], first["ok"], "a resend of one that ran");
    assert_eq!(notes.stamped.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn a_command_sent_again_while_it_runs_waits_for_its_answer() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let notes = Notes::default();
    let kernel = open(root.path(), owner, &notes).await;
    let project = create(&kernel, owner, "Work").await;
    let command = CommandId::new();

    let held = notes.stamp_held.clone().write_owned().await;
    let first = tokio::spawn({
        let (kernel, project) = (kernel.clone(), project.clone());
        async move { stamp(&kernel, owner, &project, command, Value::Null).await }
    });
    notes.stamp_began.notified().await;
    let second = tokio::spawn({
        let (kernel, project) = (kernel.clone(), project.clone());
        async move { stamp(&kernel, owner, &project, command, Value::Null).await }
    });
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert!(!second.is_finished(), "the second waits for the first");
    drop(held);

    let (first, second) = (first.await.unwrap(), second.await.unwrap());
    assert_eq!(first, second);
    assert_eq!(first.unwrap()["stamp"], 1);
    assert_eq!(notes.stamped.load(Ordering::SeqCst), 1, "it acted once");

    // A run that fails as it may pass: the resend that waited hears the
    // same, and runs nothing.
    let command = CommandId::new();
    notes
        .stamp_refusals
        .lock()
        .unwrap()
        .push_back(Refusal::internal());
    let held = notes.stamp_held.clone().write_owned().await;
    let first = tokio::spawn({
        let (kernel, project) = (kernel.clone(), project.clone());
        async move { stamp(&kernel, owner, &project, command, Value::Null).await }
    });
    notes.stamp_began.notified().await;
    let second = tokio::spawn({
        let (kernel, project) = (kernel.clone(), project.clone());
        async move { stamp(&kernel, owner, &project, command, Value::Null).await }
    });
    tokio::time::sleep(Duration::from_millis(100)).await;
    drop(held);
    let (first, second) = (first.await.unwrap(), second.await.unwrap());
    assert_eq!(first.unwrap_err().code, Code::Internal);
    assert_eq!(second.unwrap_err().code, Code::Internal);
    assert_eq!(notes.stamped.load(Ordering::SeqCst), 2);
}

#[tokio::test]
async fn a_command_cut_short_may_have_run_and_never_runs_again() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let notes = Notes::default();
    let kernel = open(root.path(), owner, &notes).await;
    let project = create(&kernel, owner, "Work").await;
    let command = CommandId::new();

    // The run stops where it acts, outside the store, and its caller goes.
    let held = notes.stamp_held.clone().write_owned().await;
    let cut = tokio::spawn({
        let (kernel, project) = (kernel.clone(), project.clone());
        async move { stamp(&kernel, owner, &project, command, Value::Null).await }
    });
    notes.stamp_began.notified().await;
    cut.abort();
    assert!(cut.await.unwrap_err().is_cancelled());
    drop(held);

    for _ in 0..2 {
        let unsure = stamp(&kernel, owner, &project, command, Value::Null).await;
        assert_eq!(unsure.unwrap_err().code, Code::MayHaveRun);
    }
    assert_eq!(notes.stamped.load(Ordering::SeqCst), 0, "never run again");
}

#[tokio::test]
async fn a_command_begun_before_a_restart_may_have_run_for_every_resend() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let notes = Notes::default();
    let kernel = open(root.path(), owner, &notes).await;
    let project = create(&kernel, owner, "Work").await;
    let command = CommandId::new();

    // The engine stops while the command acts: its receipt says it began.
    let held = notes.stamp_held.clone().write_owned().await;
    let cut = tokio::spawn({
        let (kernel, project) = (kernel.clone(), project.clone());
        async move { stamp(&kernel, owner, &project, command, Value::Null).await }
    });
    notes.stamp_began.notified().await;
    cut.abort();
    let _ = cut.await;
    drop(held);
    let data = root.path().join(".data");
    let_go(kernel, &data, &[]).await;

    // Two resends at once, as two clients after the restart: neither runs.
    let kernel = reopen(root.path(), owner, &notes, 1).await;
    let resend = || stamp(&kernel, owner, &project, command, Value::Null);
    let (one, two) = tokio::join!(resend(), resend());
    for unsure in [one, two, resend().await] {
        assert_eq!(unsure.unwrap_err().code, Code::MayHaveRun);
    }
    assert_eq!(notes.stamped.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn a_command_whose_change_was_written_never_writes_it_again() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let notes = Notes::default();
    let kernel = open(root.path(), owner, &notes).await;
    let project = create(&kernel, owner, "Work").await;
    let person = Participant::Person(owner);
    let post = |command| {
        kernel.call(
            person,
            "notes.post",
            Some(project.id),
            Some(command),
            json!({}),
        )
    };
    let count = || async {
        let listed = kernel.call(person, "notes.list", Some(project.id), None, Value::Null);
        listed.await.unwrap()["items"].as_array().unwrap().len()
    };

    let command = CommandId::new();
    let posted = post(command).await;
    assert_eq!(posted, Ok(json!("posted")));
    assert_eq!(
        post(command).await,
        posted,
        "the handler's answer, not its change's"
    );

    // It fails after its change, as a failure that may pass: a resend
    // hears that it ran, and writes nothing.
    let command = CommandId::new();
    notes
        .stamp_refusals
        .lock()
        .unwrap()
        .push_back(Refusal::internal());
    assert_eq!(post(command).await.unwrap_err().code, Code::Internal);
    for _ in 0..2 {
        assert_eq!(post(command).await.unwrap_err().code, Code::MayHaveRun);
    }
    assert_eq!(count().await, 2);
}

#[tokio::test]
async fn a_passing_refusal_kept_before_adr_0082_is_no_answer() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let notes = Notes::default();
    let kernel = open(root.path(), owner, &notes).await;
    let project = create(&kernel, owner, "Work").await;
    let data = root.path().join(".data");
    let_go(kernel, &data, &[]).await;

    // Receipts as the kernel kept them before, just now: every refusal, no
    // params.
    let database =
        rusqlite::Connection::open(data.join(format!("projects/{}/project.sqlite3", project.id)))
            .unwrap();
    let (broke, refused) = (CommandId::new(), CommandId::new());
    for (command, code) in [(broke, "internal"), (refused, "forbidden")] {
        let refusal = json!({ "code": code, "message": "kept before" }).to_string();
        database
            .execute(
                "INSERT INTO kernel_receipts (command, module, method, author_kind, author_id, refusal, at)
                 VALUES (?1, 'notes', 'notes.stamp', 'person', ?2, ?3, ?4)",
                rusqlite::params![command.to_string(), owner.to_string(), refusal, now_ms()],
            )
            .unwrap();
    }
    drop(database);

    let kernel = reopen(root.path(), owner, &notes, 1).await;
    let ran = stamp(&kernel, owner, &project, broke, json!({ "any": 1 })).await;
    assert_eq!(ran.unwrap()["stamp"], 1);
    let kept = stamp(&kernel, owner, &project, refused, json!({ "any": 2 })).await;
    assert_eq!(kept.unwrap_err().code, Code::Forbidden);
}

#[tokio::test]
async fn a_command_s_answer_carries_its_place_in_the_log() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let notes = Notes::default();
    let kernel = open(root.path(), owner, &notes).await;
    let project = create(&kernel, owner, "Work").await;
    let person = Participant::Person(owner);
    let (command, text) = (CommandId::new(), json!({ "text": "one" }));

    let add = || {
        kernel.answer(
            person,
            "notes.add",
            Some(project.id),
            Some(command),
            text.clone(),
        )
    };
    let added = add().await.unwrap();
    assert_eq!(added.at, added.value["seq"].as_i64(), "where its event is");
    assert_eq!(add().await.unwrap(), added, "a resend, the same place");

    // One that wrote no fact has no place, though the log has a head: a
    // client that hears only some facts may never hear the head (#880).
    let stamp = CommandId::new();
    let stamped = || {
        kernel.answer(
            person,
            "notes.stamp",
            Some(project.id),
            Some(stamp),
            Value::Null,
        )
    };
    let first = stamped().await.unwrap();
    assert_eq!(first.at, None, "one that wrote nothing");
    assert_eq!(stamped().await.unwrap(), first, "a resend, no place either");
    let purged = kernel.answer(
        person,
        "notes.purge",
        Some(project.id),
        Some(CommandId::new()),
        Value::Null,
    );
    assert_eq!(purged.await.unwrap().at, None, "a change with no fact");
    let listed = kernel.answer(person, "notes.list", Some(project.id), None, Value::Null);
    assert_eq!(listed.await.unwrap().at, None, "a call has no place");
}

#[tokio::test]
async fn effects_with_one_key_run_in_order_even_across_a_retry() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let notes = Notes::default();
    notes
        .script
        .lock()
        .unwrap()
        .push_back(Outcome::Retry("not yet".into()));
    let kernel = open(root.path(), owner, &notes).await;
    let project = create(&kernel, owner, "Work").await;
    let person = Participant::Person(owner);

    add(&kernel, person, &project, "a").await.unwrap();
    add(&kernel, person, &project, "b").await.unwrap();
    eventually(|| async { notes.published.lock().unwrap().len() == 2 }).await;
    assert_eq!(*notes.published.lock().unwrap(), vec!["a", "b"]);
}

#[tokio::test]
async fn an_effect_that_fails_is_settled_by_its_module() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let notes = Notes::default();
    notes
        .script
        .lock()
        .unwrap()
        .push_back(Outcome::Fail("the feed is gone".into()));
    let kernel = open(root.path(), owner, &notes).await;
    let project = create(&kernel, owner, "Work").await;

    add(&kernel, Participant::Person(owner), &project, "a")
        .await
        .unwrap();
    eventually(|| async { kinds(&kernel, &project).await == ["added", "lost"] }).await;
    assert_eq!(
        lost_how(&kernel, &project).await,
        "failed: the feed is gone"
    );
}

/// A disk that failed a write once, as SQLite says it.
fn disk_failed() -> Error {
    Error::Database(rusqlite::Error::SqliteFailure(
        rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_IOERR),
        Some("disk I/O error".into()),
    ))
}

/// `publish` ends done, writing a `noted` event, after `failures` tries of
/// that write fail.
fn noted_after(failures: usize, author: Participant) -> Outcome {
    let tried = Arc::new(Mutex::new(0));
    Outcome::done_writing(move |tx| {
        let mut tried = tried.lock().unwrap();
        *tried += 1;
        if *tried <= failures {
            return Err(disk_failed());
        }
        tx.say(Raw("noted", &json!({})), Some("feed"), author)?;
        Ok(())
    })
}

#[tokio::test]
async fn an_end_whose_write_fails_once_is_written_and_its_key_goes_on() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let person = Participant::Person(owner);
    let notes = Notes::default();
    notes
        .script
        .lock()
        .unwrap()
        .push_back(noted_after(1, person));
    let kernel = open(root.path(), owner, &notes).await;
    let project = create(&kernel, owner, "Work").await;

    add(&kernel, person, &project, "a").await.unwrap();
    add(&kernel, person, &project, "b").await.unwrap();
    // The next effect of the feed waited for the first one's end.
    eventually(|| async { *notes.published.lock().unwrap() == ["b"] }).await;
    let mut kinds = kinds(&kernel, &project).await;
    kinds.sort();
    assert_eq!(kinds, ["added", "added", "noted"]);
}

#[tokio::test]
async fn an_end_whose_write_keeps_failing_is_settled_as_failed() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let person = Participant::Person(owner);
    let notes = Notes::default();
    notes
        .script
        .lock()
        .unwrap()
        .push_back(noted_after(usize::MAX, person));
    let kernel = open(root.path(), owner, &notes).await;
    let project = create(&kernel, owner, "Work").await;

    add(&kernel, person, &project, "a").await.unwrap();
    eventually(|| async { kinds(&kernel, &project).await == ["added", "lost"] }).await;
    assert_eq!(
        lost_how(&kernel, &project).await,
        "failed: Banda could not write how it ended."
    );
}

#[tokio::test]
async fn an_effect_that_panics_is_settled_as_failed() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let person = Participant::Person(owner);
    let notes = Notes::default();
    notes.panics.store(true, Ordering::SeqCst);
    let kernel = open(root.path(), owner, &notes).await;
    let project = create(&kernel, owner, "Work").await;

    add(&kernel, person, &project, "a").await.unwrap();
    add(&kernel, person, &project, "b").await.unwrap();
    eventually(|| async { *notes.published.lock().unwrap() == ["b"] }).await;
    assert_eq!(
        lost_how(&kernel, &project).await,
        "failed: The engine broke off while it ran this."
    );
}

#[tokio::test]
async fn a_restart_replays_or_abandons_what_it_cut_short() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let notes = Notes::default();
    let kernel = open(root.path(), owner, &notes).await;
    let project = create(&kernel, owner, "Work").await;
    drop(kernel);
    tokio::time::sleep(Duration::from_millis(50)).await;

    // An earlier run claimed two effects and then the engine stopped.
    let author = serde_json::to_string(&Participant::Person(owner)).unwrap();
    let database = rusqlite::Connection::open(
        root.path()
            .join(format!(".data/projects/{}/project.sqlite3", project.id)),
    )
    .unwrap();
    for (kind, key, text, attempts) in [
        ("publish", "a", "replayed", "0"),
        ("notify", "b", "abandoned", "0"),
        ("publish", "c", "worn out", "4"),
    ] {
        database
            .execute(
                "INSERT INTO kernel_outbox (module, kind, key, payload, state, boot, attempts, next_at, created_at)
                 VALUES ('notes', ?1, ?2, ?3, 'running', 'an-earlier-boot', ?4, 0, 0)",
                [
                    kind,
                    key,
                    &format!(r#"{{"text":"{text}","author":{author}}}"#),
                    attempts,
                ],
            )
            .unwrap();
    }
    drop(database);

    let kernel = open(root.path(), owner, &notes).await;
    eventually(|| async { *notes.published.lock().unwrap() == ["replayed"] }).await;
    let project = kernel.project(project.id).await.unwrap();
    let lost: Vec<Value> = project
        .events_after(0, Default::default(), 10)
        .await
        .unwrap()
        .into_iter()
        .map(|e| e.payload["how"].clone())
        .collect();
    assert_eq!(
        lost,
        [
            json!("abandoned"),
            json!("failed: Restarts cut it short too many times.")
        ]
    );
}

async fn open_posts(root: &Path, owner: PersonId, posts: &Posts) -> Arc<Kernel> {
    Kernel::builder(root, root.join(".data"), owner)
        .module(posts.clone())
        .sealer(Phrased(host_of(root)))
        .open()
        .await
        .unwrap()
}

/// Queues a `kind` of effect for a worker, as the owner.
async fn post(kernel: &Kernel, owner: PersonId, project: &ProjectSummary, kind: &str, text: &str) {
    let (owner, params) = (
        Participant::Person(owner),
        json!({ "kind": kind, "text": text }),
    );
    (kernel.call(
        owner,
        "posts.post",
        Some(project.id),
        Some(CommandId::new()),
        params,
    ))
    .await
    .unwrap();
}

/// Where a worker of `posts` reaches the Project it opened in last.
fn worker_of(posts: &Posts) -> ModuleProject {
    posts.projects.lock().unwrap().last().unwrap().clone()
}

/// The lease `worker` takes of one of `kinds`, for a minute, once one is
/// ready: within five seconds.
async fn leased(project: &ModuleProject, worker: &str, kinds: &[&str]) -> Lease {
    leased_for(project, worker, kinds, Duration::from_secs(60)).await
}

async fn leased_for(
    project: &ModuleProject,
    worker: &str,
    kinds: &[&str],
    term: Duration,
) -> Lease {
    for _ in 0..500 {
        if let Some(lease) = project.lease(worker, kinds, term).await.unwrap() {
            return lease;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("nothing was ready to lease");
}

/// Done, with a `posted` event that says `by` whom.
fn posted(by: &'static str, author: Participant) -> Outcome {
    Outcome::done_writing(move |tx| {
        tx.say(Raw("posted", &json!({ "by": by })), Some("feed"), author)?;
        Ok(())
    })
}

/// Who posted, as the `posted` events say.
async fn posted_by(kernel: &Kernel, project: &ProjectSummary) -> Vec<Value> {
    let project = kernel.project(project.id).await.unwrap();
    let events = project
        .events_after(0, Default::default(), 100)
        .await
        .unwrap();
    let posted = events.into_iter().filter(|e| e.kind == "posted");
    posted.map(|e| e.payload["by"].clone()).collect()
}

#[tokio::test]
async fn a_worker_outside_the_engine_runs_an_effect_under_a_lease_and_settles_it_once() {
    let root = tempfile::tempdir().unwrap();
    let (owner, posts) = (PersonId::new(), Posts::default());
    let kernel = open_posts(root.path(), owner, &posts).await;
    let project = create(&kernel, owner, "Work").await;
    let person = Participant::Person(owner);
    post(&kernel, owner, &project, "post", "a").await;
    post(&kernel, owner, &project, "post", "b").await;
    let worker = worker_of(&posts);
    let minute = Duration::from_secs(60);

    let lease = worker.lease("w1", &["post"], minute).await.unwrap();
    let lease = lease.expect("the engine left it for a worker");
    assert_eq!(
        (lease.effect.payload["text"].clone(), lease.effect.attempts),
        (json!("a"), 0)
    );
    // One effect of a key runs at a time, in order.
    assert!(
        worker
            .lease("w2", &["post"], minute)
            .await
            .unwrap()
            .is_none()
    );
    assert!(
        worker
            .lease("w2", &["ping"], minute)
            .await
            .unwrap()
            .is_none()
    );

    worker.renew(lease.claim, minute).await.unwrap();
    // What its module writes for the worker checks the claim, which holds.
    let claim = lease.claim;
    let noted = worker.write(move |tx| tx.holds(claim)).await;
    assert!(noted.is_ok(), "{noted:?}");
    worker.finish(claim, posted("w1", person)).await.unwrap();
    // It settled once: the same claim again is refused, and writes nothing.
    let again = worker.finish(claim, posted("w1 again", person)).await;
    assert_eq!(again.unwrap_err().code, Code::Conflict);
    assert_eq!(
        worker.renew(claim, minute).await.unwrap_err().code,
        Code::Conflict
    );
    assert_eq!(posted_by(&kernel, &project).await, [json!("w1")]);

    let next = worker.lease("w2", &["post"], minute).await.unwrap();
    assert_eq!(next.expect("b is next").effect.payload["text"], "b");
    assert!(posts.ran.lock().unwrap().is_empty(), "the engine ran none");
}

#[tokio::test]
async fn a_lease_that_runs_out_is_taken_again_and_its_late_worker_writes_nothing() {
    let root = tempfile::tempdir().unwrap();
    let (owner, posts) = (PersonId::new(), Posts::default());
    let kernel = open_posts(root.path(), owner, &posts).await;
    let project = create(&kernel, owner, "Work").await;
    let person = Participant::Person(owner);
    let worker = worker_of(&posts);
    let (minute, short) = (Duration::from_secs(60), Duration::from_millis(50));

    post(&kernel, owner, &project, "post", "a").await;
    let late = worker.lease("w1", &["post"], short).await.unwrap().unwrap();
    // w1 stops renewing: its run is cut short, as a restart cuts the
    // engine's, and the effect is taken again under a newer claim.
    let taken = leased(&worker, "w2", &["post"]).await;
    assert_eq!(taken.effect.id, late.effect.id);
    assert!(taken.claim.token > late.claim.token);
    assert_eq!(taken.effect.attempts, 1, "a run cut short counts as a try");

    // However late it comes, w1 is refused at every step.
    let (renewed, wrote, finished) = (
        worker.renew(late.claim, minute).await,
        worker.write(move |tx| tx.holds(late.claim)).await,
        worker.finish(late.claim, posted("w1", person)).await,
    );
    assert_eq!(renewed.unwrap_err().code, Code::Conflict);
    assert!(matches!(wrote, Err(Error::Refused(r)) if r.code == Code::Conflict));
    assert_eq!(finished.unwrap_err().code, Code::Conflict);
    worker
        .finish(taken.claim, posted("w2", person))
        .await
        .unwrap();
    assert_eq!(posted_by(&kernel, &project).await, [json!("w2")]);

    // A kind that dies with its worker is abandoned instead, and its module
    // says so.
    post(&kernel, owner, &project, "notify", "b").await;
    let gone = worker
        .lease("w1", &["notify"], short)
        .await
        .unwrap()
        .unwrap();
    eventually(|| async { kinds(&kernel, &project).await.contains(&"lost".to_owned()) }).await;
    assert_eq!(lost_how(&kernel, &project).await, "abandoned");
    let finished = worker.finish(gone.claim, Outcome::Done).await;
    assert_eq!(finished.unwrap_err().code, Code::Conflict);
}

#[tokio::test]
async fn a_lease_outlives_a_restart_of_the_engine_until_its_term_runs_out() {
    let root = tempfile::tempdir().unwrap();
    let data = root.path().join(".data");
    let (owner, posts) = (PersonId::new(), Posts::default());
    let kernel = open_posts(root.path(), owner, &posts).await;
    let project = create(&kernel, owner, "Work").await;
    let person = Participant::Person(owner);
    let minute = Duration::from_secs(60);
    post(&kernel, owner, &project, "post", "a").await;
    let held = worker_of(&posts).lease("w1", &["post"], minute).await;
    let held = held.unwrap().unwrap();

    // The engine stops and starts again while its worker runs on.
    posts.projects.lock().unwrap().clear();
    let_go(kernel, &data, &[]).await;
    let kernel = open_posts(root.path(), owner, &posts).await;
    let worker = worker_of(&posts);
    // A restart cut nothing short: the worker's claim holds on the new boot.
    assert!(
        worker
            .lease("w2", &["post"], minute)
            .await
            .unwrap()
            .is_none()
    );
    worker.renew(held.claim, minute).await.unwrap();
    worker
        .finish(held.claim, posted("w1", person))
        .await
        .unwrap();
    assert_eq!(posted_by(&kernel, &project).await, [json!("w1")]);

    // A worker that went with the engine lets its fresh term run out.
    post(&kernel, owner, &project, "post", "b").await;
    let short = Duration::from_millis(100);
    let gone = worker.lease("w1", &["post"], short).await.unwrap().unwrap();
    drop(worker);
    posts.projects.lock().unwrap().clear();
    let_go(kernel, &data, &[]).await;
    let kernel = open_posts(root.path(), owner, &posts).await;
    let taken = leased(&worker_of(&posts), "w2", &["post"]).await;
    assert_eq!(
        (taken.effect.id, taken.effect.attempts),
        (gone.effect.id, 1)
    );
    drop(kernel);
}

#[tokio::test]
async fn an_effect_retries_as_its_kind_says() {
    let root = tempfile::tempdir().unwrap();
    let (owner, posts) = (PersonId::new(), Posts::default());
    let kernel = open_posts(root.path(), owner, &posts).await;
    let project = create(&kernel, owner, "Work").await;
    let person = Participant::Person(owner);
    let worker = worker_of(&posts);

    // Work on this host gives up after its tries.
    post(&kernel, owner, &project, "ping", "p").await;
    for tried in 0..3 {
        let lease = leased(&worker, "w", &["ping"]).await;
        assert_eq!(lease.effect.attempts, tried);
        let offline = Outcome::Retry("offline".into());
        worker.finish(lease.claim, offline).await.unwrap();
    }
    assert_eq!(lost_how(&kernel, &project).await, "failed: offline");

    // Work over the network goes on past five tries, until its deadline.
    post(&kernel, owner, &project, "post", "q").await;
    for tried in 0..8 {
        let lease = leased(&worker, "w", &["post"]).await;
        assert_eq!(lease.effect.attempts, tried);
        let offline = Outcome::Retry("offline".into());
        worker.finish(lease.claim, offline).await.unwrap();
    }
    let lease = leased(&worker, "w", &["post"]).await;
    worker
        .finish(lease.claim, posted("w", person))
        .await
        .unwrap();
    assert_eq!(posted_by(&kernel, &project).await, [json!("w")]);
}

/// Stops the engine and starts it again, while its workers run on.
async fn restart_posts(
    kernel: Arc<Kernel>,
    root: &Path,
    owner: PersonId,
    posts: &Posts,
) -> Arc<Kernel> {
    posts.projects.lock().unwrap().clear();
    let_go(kernel, &root.join(".data"), &[]).await;
    open_posts(root, owner, posts).await
}

/// What a machine of the network at `version`, older than this one,
/// says of a command it does not take (ADR 0183, decision 5).
fn older(host_key: &str, version: &str) -> banda_kernel::Older {
    banda_kernel::Older {
        host_key: host_key.to_owned(),
        version: version.to_owned(),
        machine: "devbox".to_owned(),
        refused: Refusal::invalid("Banda on devbox is older: update Banda on devbox."),
    }
}

/// That `worker` finds none of `kinds` ready, a while after it asks.
async fn none_ready(worker: &ModuleProject, kinds: &[&str]) {
    tokio::time::sleep(Duration::from_millis(50)).await;
    let lease = worker.lease("w", kinds, Duration::from_secs(60)).await;
    assert!(lease.unwrap().is_none(), "nothing is ready");
}

#[tokio::test]
async fn an_effect_held_for_an_older_machine_goes_once_it_says_another_version() {
    let root = tempfile::tempdir().unwrap();
    let (owner, posts) = (PersonId::new(), Posts::default());
    let kernel = open_posts(root.path(), owner, &posts).await;
    let project = create(&kernel, owner, "Work").await;
    let worker = worker_of(&posts);
    post(&kernel, owner, &project, "post", "a").await;
    let lease = leased(&worker, "w", &["post"]).await;
    let held = Outcome::Held(Box::new(older("devbox-key", "0.2690.0")));
    worker.finish(lease.claim, held).await.unwrap();

    // Held, it is due never: not as the same version is said again, nor
    // as another machine says another.
    none_ready(&worker, &["post"]).await;
    kernel.machine_said("devbox-key", "0.2690.0").await;
    kernel.machine_said("mac-key", "0.2700.0").await;
    none_ready(&worker, &["post"]).await;

    // Updated, it goes, counting no try; refused so again, it is held
    // again under the new version, with no count of the times.
    kernel.machine_said("devbox-key", "0.2695.0").await;
    let lease = leased(&worker, "w", &["post"]).await;
    assert_eq!(lease.effect.attempts, 0);
    let held = Outcome::Held(Box::new(older("devbox-key", "0.2695.0")));
    worker.finish(lease.claim, held).await.unwrap();
    kernel.machine_said("devbox-key", "0.2695.0").await;
    none_ready(&worker, &["post"]).await;
    kernel.machine_said("devbox-key", "0.2700.0").await;
    let lease = leased(&worker, "w", &["post"]).await;
    assert_eq!(lease.effect.attempts, 0);
    let person = Participant::Person(owner);
    worker
        .finish(lease.claim, posted("w", person))
        .await
        .unwrap();
    assert_eq!(posted_by(&kernel, &project).await, [json!("w")]);
}

#[tokio::test]
async fn a_held_effect_outlives_a_restart_and_wakes_at_the_first_welcome_of_another_version() {
    let root = tempfile::tempdir().unwrap();
    let (owner, posts) = (PersonId::new(), Posts::default());
    let kernel = open_posts(root.path(), owner, &posts).await;
    let project = create(&kernel, owner, "Work").await;
    post(&kernel, owner, &project, "post", "a").await;
    let worker = worker_of(&posts);
    let lease = leased(&worker, "w", &["post"]).await;
    let held = Outcome::Held(Box::new(older("devbox-key", "0.2690.0")));
    worker.finish(lease.claim, held).await.unwrap();

    // devbox was updated while this engine was down: the version it
    // said before wakes nothing, the one it says now does.
    drop(worker);
    let kernel = restart_posts(kernel, root.path(), owner, &posts).await;
    let worker = worker_of(&posts);
    kernel.machine_said("devbox-key", "0.2690.0").await;
    none_ready(&worker, &["post"]).await;
    kernel.machine_said("devbox-key", "0.2700.0").await;
    leased(&worker, "w", &["post"]).await;
}

#[tokio::test]
async fn a_held_effect_ends_as_not_delivered_once_its_machine_leaves_the_network() {
    let root = tempfile::tempdir().unwrap();
    let (owner, posts) = (PersonId::new(), Posts::default());
    let kernel = open_posts(root.path(), owner, &posts).await;
    let project = create(&kernel, owner, "Work").await;
    post(&kernel, owner, &project, "post", "a").await;
    let worker = worker_of(&posts);
    let lease = leased(&worker, "w", &["post"]).await;
    let held = Outcome::Held(Box::new(older("devbox-key", "0.2690.0")));
    worker.finish(lease.claim, held).await.unwrap();

    kernel.others_are(&["devbox-key".to_owned()]).await;
    none_ready(&worker, &["post"]).await;
    assert!(!kinds(&kernel, &project).await.contains(&"lost".to_owned()));
    kernel.others_are(&["mac-key".to_owned()]).await;
    assert_eq!(
        lost_how(&kernel, &project).await,
        "failed: the machine it was held for is in your network no more"
    );
    none_ready(&worker, &["post"]).await;
}

/// Queues three effects of one key, of the kinds `first`, `second` and
/// `third`: the first is held for devbox at 0.2690.0, the second asks to
/// wait behind it, and the third behind that one.
async fn three_behind(kernel: &Kernel, owner: PersonId, project: &ProjectSummary, posts: &Posts) {
    let worker = worker_of(posts);
    for kind in THREE {
        post(kernel, owner, project, kind, "a").await;
    }
    let lease = leased(&worker, "w", &THREE).await;
    assert_eq!(lease.effect.kind, "first");
    let held = Outcome::Held(Box::new(older("devbox-key", "0.2690.0")));
    worker.finish(lease.claim, held).await.unwrap();
    for kind in &THREE[1..] {
        let lease = leased(&worker, "w", &THREE).await;
        assert_eq!(lease.effect.kind, *kind);
        worker.finish(lease.claim, Outcome::Behind).await.unwrap();
    }
    none_ready(&worker, &THREE).await;
}

const THREE: [&str; 3] = ["first", "second", "third"];

#[tokio::test]
async fn effects_behind_a_held_one_wake_with_it_and_run_after_it_in_their_order() {
    let root = tempfile::tempdir().unwrap();
    let (owner, posts) = (PersonId::new(), Posts::default());
    let kernel = open_posts(root.path(), owner, &posts).await;
    let project = create(&kernel, owner, "Work").await;
    let worker = worker_of(&posts);
    three_behind(&kernel, owner, &project, &posts).await;

    // The version it said before wakes none of them; another wakes all
    // three, and each runs once the one before it ended, counting no try.
    kernel.machine_said("devbox-key", "0.2690.0").await;
    none_ready(&worker, &THREE).await;
    kernel.machine_said("devbox-key", "0.2700.0").await;
    for kind in THREE {
        let lease = leased(&worker, "w", &THREE).await;
        assert_eq!(
            (lease.effect.kind.as_str(), lease.effect.attempts),
            (kind, 0)
        );
        none_ready(&worker, &THREE).await;
        let person = Participant::Person(owner);
        worker
            .finish(lease.claim, posted(kind, person))
            .await
            .unwrap();
    }
    assert_eq!(posted_by(&kernel, &project).await, THREE.map(Value::from));
}

#[tokio::test]
async fn effects_behind_a_held_one_end_as_not_delivered_with_it_in_their_order() {
    let root = tempfile::tempdir().unwrap();
    let (owner, posts) = (PersonId::new(), Posts::default());
    let kernel = open_posts(root.path(), owner, &posts).await;
    let project = create(&kernel, owner, "Work").await;
    three_behind(&kernel, owner, &project, &posts).await;

    kernel.others_are(&["devbox-key".to_owned()]).await;
    assert!(!kinds(&kernel, &project).await.contains(&"lost".to_owned()));
    kernel.others_are(&["mac-key".to_owned()]).await;
    let left = "failed: the machine it was held for is in your network no more";
    assert_eq!(
        lost(&kernel, &project).await,
        THREE.map(|kind| json!({ "kind": kind, "how": left }))
    );
    none_ready(&worker_of(&posts), &THREE).await;
}

#[tokio::test]
async fn an_effect_that_asks_to_wait_behind_with_none_held_before_it_tries_again() {
    let root = tempfile::tempdir().unwrap();
    let (owner, posts) = (PersonId::new(), Posts::default());
    let kernel = open_posts(root.path(), owner, &posts).await;
    let project = create(&kernel, owner, "Work").await;
    let worker = worker_of(&posts);
    let person = Participant::Person(owner);

    // The held one woke while the one behind it ran: that one is not
    // held for a version said already. It counts a try and runs again,
    // after the one it waited behind.
    post(&kernel, owner, &project, "first", "a").await;
    post(&kernel, owner, &project, "second", "a").await;
    let first = leased(&worker, "w", &THREE).await;
    let held = Outcome::Held(Box::new(older("devbox-key", "0.2690.0")));
    worker.finish(first.claim, held).await.unwrap();
    let second = leased(&worker, "w", &THREE).await;
    assert_eq!(second.effect.kind, "second");
    kernel.machine_said("devbox-key", "0.2700.0").await;
    worker.finish(second.claim, Outcome::Behind).await.unwrap();
    for (kind, tries) in [("first", 0), ("second", 1)] {
        let lease = leased(&worker, "w", &THREE).await;
        assert_eq!(
            (lease.effect.kind.as_str(), lease.effect.attempts),
            (kind, tries)
        );
        worker
            .finish(lease.claim, posted(kind, person))
            .await
            .unwrap();
    }
    assert_eq!(posted_by(&kernel, &project).await, ["first", "second"]);

    // One that asks with nothing before it gives up as its kind's tries
    // say: a ping's three.
    post(&kernel, owner, &project, "ping", "a").await;
    for tries in 0..3 {
        let lease = leased(&worker, "w", &["ping"]).await;
        assert_eq!(lease.effect.attempts, tries);
        worker.finish(lease.claim, Outcome::Behind).await.unwrap();
    }
    assert_eq!(
        lost_how(&kernel, &project).await,
        "failed: what it waited behind waits no more"
    );
    none_ready(&worker, &["ping"]).await;
}

#[tokio::test]
async fn a_lease_its_worker_does_not_renew_outlives_one_restart_only() {
    let root = tempfile::tempdir().unwrap();
    let (owner, posts) = (PersonId::new(), Posts::default());
    let kernel = open_posts(root.path(), owner, &posts).await;
    let project = create(&kernel, owner, "Work").await;
    let minute = Duration::from_secs(60);
    post(&kernel, owner, &project, "post", "a").await;
    let held = leased(&worker_of(&posts), "w1", &["post"]).await;
    let holds = async |posts: &Posts| {
        let claim = held.claim;
        worker_of(posts)
            .write(move |tx| tx.holds(claim))
            .await
            .is_ok()
    };

    // A worker that renews on each run of the engine keeps its lease
    // through every restart.
    let kernel = restart_posts(kernel, root.path(), owner, &posts).await;
    assert!(holds(&posts).await);
    worker_of(&posts).renew(held.claim, minute).await.unwrap();
    let kernel = restart_posts(kernel, root.path(), owner, &posts).await;
    assert!(holds(&posts).await);

    // One that renews no more is cut short as the engine starts again,
    // however short its runs: its effect waits on no gone worker.
    let kernel = restart_posts(kernel, root.path(), owner, &posts).await;
    assert!(!holds(&posts).await);
    let taken = leased(&worker_of(&posts), "w2", &["post"]).await;
    assert_eq!(
        (taken.effect.id, taken.effect.attempts),
        (held.effect.id, 1)
    );
    let renewed = worker_of(&posts).renew(held.claim, minute).await;
    assert_eq!(renewed.unwrap_err().code, Code::Conflict);
    drop(kernel);
}

#[tokio::test]
async fn a_lease_that_cannot_be_cut_short_holds_up_only_its_own_key() {
    let root = tempfile::tempdir().unwrap();
    let (owner, posts) = (PersonId::new(), Posts::default());
    let kernel = open_posts(root.path(), owner, &posts).await;
    let project = create(&kernel, owner, "Work").await;
    post(&kernel, owner, &project, "notify", "stuck").await;
    let short = Duration::from_millis(20);
    let stuck = leased_for(&worker_of(&posts), "w1", &["notify"], short).await;
    tokio::time::sleep(Duration::from_millis(60)).await;

    // Its module cannot write that it was abandoned, and the engine still
    // runs the effects of other keys.
    let (person, params) = (
        Participant::Person(owner),
        json!({ "kind": "ping", "text": "p", "engine": true }),
    );
    (kernel.call(
        person,
        "posts.post",
        Some(project.id),
        Some(CommandId::new()),
        params,
    ))
    .await
    .unwrap();
    eventually(|| async { posts.ran.lock().unwrap().contains(&"ping".to_owned()) }).await;
    let claim = stuck.claim;
    let held = worker_of(&posts).write(move |tx| tx.holds(claim)).await;
    assert!(held.is_ok(), "it waits to be cut short: {held:?}");
}

#[tokio::test]
async fn an_effect_whose_worker_keeps_going_fails_before_its_deadline() {
    let root = tempfile::tempdir().unwrap();
    let (owner, posts) = (PersonId::new(), Posts::default());
    let kernel = open_posts(root.path(), owner, &posts).await;
    let project = create(&kernel, owner, "Work").await;
    let worker = worker_of(&posts);
    let short = Duration::from_millis(20);

    // A post tries for an hour, but a run cut short counts up to five
    // times: a post that takes its worker down with it does not replay
    // all that hour.
    post(&kernel, owner, &project, "post", "a").await;
    for cut in 0..5 {
        let lease = leased_for(&worker, "w", &["post"], short).await;
        assert_eq!(lease.effect.attempts, cut);
    }
    eventually(|| async { kinds(&kernel, &project).await.contains(&"lost".to_owned()) }).await;
    assert_eq!(
        lost_how(&kernel, &project).await,
        "failed: Its worker stopped renewing its lease too many times."
    );
}

#[tokio::test]
async fn work_over_the_network_tries_five_times_more_past_its_deadline() {
    let root = tempfile::tempdir().unwrap();
    let data = root.path().join(".data");
    let (owner, posts) = (PersonId::new(), Posts::default());
    let kernel = open_posts(root.path(), owner, &posts).await;
    let project = create(&kernel, owner, "Work").await;
    post(&kernel, owner, &project, "post", "a").await;
    posts.projects.lock().unwrap().clear();
    let_go(kernel, &data, &[]).await;

    // It tried ten times in its hour, then the host slept all night.
    let night = now_ms() - 10 * 3_600_000;
    (sqlite(&data, &project).execute(
        "UPDATE kernel_outbox SET attempts = 10, created_at = ?1",
        rusqlite::params![night],
    ))
    .unwrap();
    let kernel = open_posts(root.path(), owner, &posts).await;
    let worker = worker_of(&posts);
    for tried in 10..15 {
        let lease = leased(&worker, "w", &["post"]).await;
        assert_eq!(lease.effect.attempts, tried, "it tries as it wakes");
        let offline = Outcome::Retry("offline".into());
        worker.finish(lease.claim, offline).await.unwrap();
    }
    assert_eq!(lost_how(&kernel, &project).await, "failed: offline");
}

/// The Project's SQLite, opened beside the engine's.
fn sqlite(data: &Path, project: &ProjectSummary) -> rusqlite::Connection {
    let path = data.join(format!("projects/{}/project.sqlite3", project.id));
    rusqlite::Connection::open(path).unwrap()
}

#[tokio::test]
async fn receipts_and_settled_effects_go_after_thirty_days_and_not_before() {
    let root = tempfile::tempdir().unwrap();
    let data = root.path().join(".data");
    let owner = PersonId::new();
    let notes = Notes::default();
    let kernel = open(root.path(), owner, &notes).await;
    let project = create(&kernel, owner, "Work").await;
    let person = Participant::Person(owner);
    let (old, recent) = (CommandId::new(), CommandId::new());
    let add = async |kernel: &Kernel, command: CommandId, text: &str| {
        let params = json!({ "text": text });
        (kernel.call(person, "notes.add", Some(project.id), Some(command), params)).await
    };
    add(&kernel, old, "old").await.unwrap();
    let first = add(&kernel, recent, "recent").await.unwrap();
    eventually(|| async { notes.published.lock().unwrap().len() == 2 }).await;
    let_go(kernel, &data, &[]).await;

    // Days go by.
    let (now, day) = (now_ms(), 86_400_000_i64);
    let author = serde_json::to_string(&person).unwrap();
    let database = sqlite(&data, &project);
    for (age, command, text) in [(31, old, "old"), (29, recent, "recent")] {
        let at = now - age * day;
        let (command, text) = (command.to_string(), format!("%\"{text}\"%"));
        database
            .execute(
                "UPDATE kernel_receipts SET at = ?1 WHERE command = ?2",
                rusqlite::params![at, command],
            )
            .unwrap();
        database
            .execute(
                "UPDATE kernel_outbox SET settled_at = ?1 WHERE payload LIKE ?2",
                rusqlite::params![at, text],
            )
            .unwrap();
    }
    // An effect not yet run stays, however old: this one is due tomorrow.
    database
        .execute(
            "INSERT INTO kernel_outbox (module, kind, key, payload, state, next_at, created_at)
             VALUES ('notes', 'publish', 'later', ?1, 'pending', ?2, ?3)",
            rusqlite::params![
                format!(r#"{{"text":"later","author":{author}}}"#),
                now + day,
                now - 40 * day
            ],
        )
        .unwrap();
    drop(database);

    let kernel = reopen(root.path(), owner, &notes, 1).await;
    let receipts = || {
        let database = sqlite(&data, &project);
        let mut statement = database
            .prepare("SELECT command FROM kernel_receipts ORDER BY at")
            .unwrap();
        let rows = statement
            .query_map([], |row| row.get::<_, String>(0))
            .unwrap();
        rows.collect::<rusqlite::Result<Vec<_>>>().unwrap()
    };
    eventually(|| async { !receipts().contains(&old.to_string()) }).await;
    assert!(receipts().contains(&recent.to_string()));
    let effects = || {
        let database = sqlite(&data, &project);
        let mut statement = database
            .prepare("SELECT json_extract(payload, '$.text'), state FROM kernel_outbox ORDER BY id")
            .unwrap();
        let rows = statement
            .query_map([], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            })
            .unwrap();
        rows.collect::<rusqlite::Result<Vec<_>>>().unwrap()
    };
    let left = [
        ("recent".to_owned(), "done".to_owned()),
        ("later".to_owned(), "pending".to_owned()),
    ];
    // The settled effects go in batches of their own, after the receipts.
    eventually(|| async { effects() == left }).await;

    // Within thirty days a command sent again gets its first answer and
    // runs nothing; past them, it is a new command.
    assert_eq!(add(&kernel, recent, "recent").await.unwrap(), first);
    add(&kernel, old, "old").await.unwrap();
    let listed = kernel
        .call(person, "notes.list", Some(project.id), None, Value::Null)
        .await
        .unwrap();
    assert_eq!(listed["items"], json!(["old", "recent", "old"]));
}

/// Sets `command`'s receipt as last written `days` ago, with the engine
/// stopped.
fn age(data: &Path, project: &ProjectSummary, command: CommandId, days: i64) {
    let at = now_ms() - days * 86_400_000;
    let aged = sqlite(data, project).execute(
        "UPDATE kernel_receipts SET at = ?1 WHERE command = ?2",
        rusqlite::params![at, command.to_string()],
    );
    assert_eq!(aged.unwrap(), 1, "{command} has a receipt");
}

fn has_receipt(data: &Path, project: &ProjectSummary, command: CommandId) -> bool {
    let kept = sqlite(data, project).query_row(
        "SELECT COUNT(*) FROM kernel_receipts WHERE command = ?1",
        [command.to_string()],
        |row| row.get::<_, i64>(0),
    );
    kept.unwrap() == 1
}

#[tokio::test]
async fn a_command_cut_short_may_have_run_for_every_resend_its_window_lets_come() {
    let root = tempfile::tempdir().unwrap();
    let data = root.path().join(".data");
    let owner = PersonId::new();
    let person = Participant::Person(owner);
    let notes = Notes::default();
    let mut kernel = open(root.path(), owner, &notes).await;
    let project = create(&kernel, owner, "Work").await;
    let cut = CommandId::new();

    // The engine stops while `stamp` acts, outside the store.
    let held = notes.stamp_held.clone().write_owned().await;
    let stamping = tokio::spawn({
        let (kernel, project) = (kernel.clone(), project.clone());
        async move { stamp(&kernel, owner, &project, cut, Value::Null).await }
    });
    notes.stamp_began.notified().await;
    stamping.abort();
    let _ = stamping.await;
    drop(held);

    // Its first resend comes as its window ends, seven days after it was
    // sent; the next as that one's answer is 29 days old. Each comes once
    // the Project's loop has let go of an older receipt: never this one.
    for days in [7, 29] {
        let older = CommandId::new();
        let params = json!({ "text": "older" });
        let added = kernel.call(person, "notes.add", Some(project.id), Some(older), params);
        added.await.unwrap();
        let_go(kernel, &data, &[]).await;
        age(&data, &project, cut, days);
        age(&data, &project, older, 31);

        kernel = reopen(root.path(), owner, &notes, 1).await;
        eventually(|| async { !has_receipt(&data, &project, older) }).await;
        let unsure = stamp(&kernel, owner, &project, cut, Value::Null).await;
        assert_eq!(unsure.unwrap_err().code, Code::MayHaveRun, "{days} days");
        assert_eq!(notes.stamped.load(Ordering::SeqCst), 0, "never run again");
    }

    // Thirty days past its last answer, long past its window, it goes, and
    // the same ID runs as a new command.
    let_go(kernel, &data, &[]).await;
    age(&data, &project, cut, 31);
    let kernel = reopen(root.path(), owner, &notes, 1).await;
    eventually(|| async { !has_receipt(&data, &project, cut) }).await;
    let stamped = stamp(&kernel, owner, &project, cut, Value::Null).await;
    assert_eq!(stamped.unwrap()["stamp"], 1);
}

#[tokio::test]
async fn an_agent_works_in_the_project_but_may_not_manage_it() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let notes = Notes::default();
    let kernel = open(root.path(), owner, &notes).await;
    let project = create(&kernel, owner, "Work").await;
    let agent = Participant::Agent(AgentId::new());

    add(&kernel, agent, &project, "by an agent").await.unwrap();
    let purge = kernel
        .call(
            agent,
            "notes.purge",
            Some(project.id),
            Some(CommandId::new()),
            Value::Null,
        )
        .await;
    assert_eq!(purge.unwrap_err().code, Code::Forbidden);
    let create = create_project(&kernel, agent, CommandId::new(), "Mine").await;
    assert_eq!(create.unwrap_err().code, Code::Forbidden);
    let stranger = add(
        &kernel,
        Participant::Person(PersonId::new()),
        &project,
        "no",
    )
    .await;
    assert_eq!(stranger.unwrap_err().code, Code::Forbidden);
    let unknown = kernel
        .call(
            Participant::Person(owner),
            "nobody.add",
            Some(project.id),
            None,
            Value::Null,
        )
        .await;
    assert_eq!(unknown.unwrap_err().code, Code::Invalid);
}

/// Tokens for the owner, an Agent and a Person who is not the owner.
struct Tokens {
    owner: PersonId,
}

impl Identity for Tokens {
    fn identify(&self, token: &str) -> Option<Participant> {
        match token {
            "secret" => Some(Participant::Person(self.owner)),
            "stranger" => Some(Participant::Person(PersonId::new())),
            _ => None,
        }
    }
}

/// Serves the kernel's API on a free port of this machine.
async fn serve(kernel: &Arc<Kernel>, owner: PersonId) -> std::net::SocketAddr {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let app = banda_kernel::api::router(kernel.clone(), Tokens { owner }, "test");
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    address
}

async fn connect(address: std::net::SocketAddr, hello: Value) -> (Socket, Value) {
    let (mut socket, _) = tokio_tungstenite::connect_async(format!("ws://{address}/ws"))
        .await
        .unwrap();
    socket.send(Message::text(hello.to_string())).await.unwrap();
    let answer = next(&mut socket).await;
    (socket, answer)
}

#[tokio::test]
async fn the_api_refuses_strangers_and_follows_events_without_gaps() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let notes = Notes::default();
    let kernel = open(root.path(), owner, &notes).await;
    let project = create(&kernel, owner, "Work").await;
    add(&kernel, Participant::Person(owner), &project, "before")
        .await
        .unwrap();

    let address = serve(&kernel, owner).await;

    let (_, refused) = connect(
        address,
        json!({ "type": "hello", "protocol": 1, "token": "guess" }),
    )
    .await;
    assert_eq!(refused["type"], "goodbye");
    assert_eq!(refused["reason"]["code"], "forbidden");
    let (_, old) = connect(
        address,
        json!({ "type": "hello", "protocol": 0, "token": "secret" }),
    )
    .await;
    assert_eq!(old["reason"]["code"], "protocol");

    let (mut socket, welcome) = connect(
        address,
        json!({ "type": "hello", "protocol": 1, "token": "secret", "later": "ignored" }),
    )
    .await;
    assert_eq!(welcome["type"], "welcome");
    assert_eq!(welcome["modules"], json!(["notes"]));

    let (mut stranger, _) = connect(
        address,
        json!({ "type": "hello", "protocol": 1, "token": "stranger" }),
    )
    .await;
    let peek = json!({ "type": "subscribe", "id": 1, "project": project.id, "after": 0 });
    stranger
        .send(Message::text(peek.to_string()))
        .await
        .unwrap();
    assert_eq!(next(&mut stranger).await["error"]["code"], "forbidden");

    let list = json!({ "type": "call", "id": 1, "method": "notes.list", "project": project.id });
    socket.send(Message::text(list.to_string())).await.unwrap();
    let view = next(&mut socket).await;
    assert_eq!(view["ok"]["items"], json!(["before"]));
    let at = view["ok"]["at"].as_i64().unwrap();

    let follow = json!({ "type": "subscribe", "id": 2, "project": project.id, "after": at, "filter": { "module": "notes" } });
    socket
        .send(Message::text(follow.to_string()))
        .await
        .unwrap();
    assert_eq!(next(&mut socket).await["ok"]["subscription"], 2);

    let command = CommandId::new();
    let send = json!({
        "type": "call", "id": 3, "method": "notes.add", "project": project.id,
        "command": command, "params": { "text": "after" }
    });
    socket.send(Message::text(send.to_string())).await.unwrap();
    let mut frames = [next(&mut socket).await, next(&mut socket).await];
    frames.sort_by_key(|f| f["type"].as_str().unwrap_or_default().to_owned());
    assert_eq!(frames[0]["type"], "event");
    assert_eq!(frames[0]["event"]["payload"]["text"], "after");
    assert_eq!(
        frames[0]["event"]["seq"],
        at + 1,
        "no event before the view's position, no gap after it"
    );
    assert_eq!(frames[1]["type"], "result");
    assert_eq!(
        frames[1]["at"],
        at + 1,
        "a command's answer carries its place in the log"
    );
    assert!(view.get("at").is_none(), "a call's answer has none");

    socket
        .send(Message::text(r#"{"type":"call","id":4}"#))
        .await
        .unwrap();
    assert_eq!(next(&mut socket).await["error"]["code"], "invalid");
}

/// A follower of a view far behind the log's head reads the view again
/// rather than hear each event it missed, and following on from the view it
/// read it is not told so twice; one with the events alone, or not so far
/// behind, hears them all (#4826).
#[tokio::test]
async fn a_view_far_behind_reads_again_once_and_events_alone_are_heard_whole() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let notes = Notes::default();
    let kernel = open(root.path(), owner, &notes).await;
    let project = create(&kernel, owner, "Work").await;
    let by = Participant::Person(owner);
    let many = json!({ "count": 5_001 });
    let wrote = kernel.call(
        by,
        "notes.many",
        Some(project.id),
        Some(CommandId::new()),
        many,
    );
    wrote.await.unwrap();
    let hello = json!({ "type": "hello", "protocol": 1, "token": "secret" });
    let address = serve(&kernel, owner).await;
    let (mut socket, _) = connect(address, hello.clone()).await;
    let notes = json!({ "module": "notes" });
    let follow = |id: u64, after: i64, view: bool, filter: &Value| json!({ "type": "subscribe", "id": id, "project": project.id, "after": after, "filter": filter, "view": view });
    let list = json!({ "type": "call", "id": 9, "method": "notes.list", "project": project.id });
    say(&mut socket, list).await;
    let head = next(&mut socket).await["ok"]["at"].as_i64().unwrap();
    let first = head - 5_001;

    // Far behind, a view is read again.
    say(&mut socket, follow(1, first, true, &notes)).await;
    assert_eq!(next(&mut socket).await["ok"]["subscription"], 1);
    let resync = json!({ "type": "resync", "subscription": 1 });
    assert_eq!(next(&mut socket).await, resync);
    // Followed on from the view read again, it is not told so twice: it
    // hears what comes next.
    say(&mut socket, follow(2, head, true, &notes)).await;
    assert_eq!(next(&mut socket).await["ok"]["subscription"], 2);
    add(&kernel, by, &project, "next").await.unwrap();
    let heard = next(&mut socket).await;
    assert_eq!(heard["event"]["seq"], head + 1, "{heard}");

    // With the events alone, or a view just inside the bound, each is heard
    // from where it was, on a socket of its own; and a view whose filter
    // hears few of them is as near as what it hears, not as the log.
    let feed = json!({ "module": "notes", "subject": "feed" });
    for (id, after, view, filter, first_heard) in [
        (3, first, false, &notes, first + 1),
        (4, head + 1 - 5_000, true, &notes, head + 1 - 5_000 + 1),
        (5, first, true, &feed, head + 1),
    ] {
        let (mut socket, _) = connect(address, hello.clone()).await;
        say(&mut socket, follow(id, after, view, filter)).await;
        assert_eq!(next(&mut socket).await["ok"]["subscription"], id);
        let heard = next(&mut socket).await;
        assert_eq!(heard["event"]["seq"], first_heard, "{id}: {heard}");
    }
}

/// A follower that asks is told how far it passed the log: as it catches
/// up, then once each thousand events of the log, however few of them it
/// hears; never before an event up to there that it hears, so one that
/// follows on from there loses none. One that did not ask, as a client
/// that decodes each frame strictly, is told nothing of it (#4865).
#[tokio::test]
async fn a_follower_that_asks_is_told_how_far_it_passed_the_log_and_no_other_is() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let notes = Notes::default();
    let kernel = open(root.path(), owner, &notes).await;
    let project = create(&kernel, owner, "Work").await;
    let by = Participant::Person(owner);
    // Events the followers below do not hear.
    let many = |count: u64| {
        let many = json!({ "count": count });
        kernel.call(
            by,
            "notes.many",
            Some(project.id),
            Some(CommandId::new()),
            many,
        )
    };
    add(&kernel, by, &project, "first").await.unwrap();
    many(1_500).await.unwrap();
    let hello = json!({ "type": "hello", "protocol": 1, "token": "secret" });
    let address = serve(&kernel, owner).await;
    let (mut asks, _) = connect(address, hello.clone()).await;
    let (mut strict, _) = connect(address, hello).await;
    let list = json!({ "type": "call", "id": 9, "method": "notes.list", "project": project.id });
    say(&mut asks, list).await;
    let head = next(&mut asks).await["ok"]["at"].as_i64().unwrap();
    let first = head - 1_500;
    let feed = json!({ "module": "notes", "subject": "feed" });
    let follow = |id: u64, after: i64, passed: bool| json!({ "type": "subscribe", "id": id, "project": project.id, "after": after, "filter": feed, "passed": passed });
    let passed = |id: u64, at: i64| json!({ "type": "passed", "subscription": id, "at": at });
    async fn seq(socket: &mut Socket) -> i64 {
        let heard = next(socket).await;
        heard["event"]["seq"]
            .as_i64()
            .unwrap_or_else(|| panic!("{heard}"))
    }

    // Caught up, it is told so after the one event it hears.
    say(&mut asks, follow(1, first - 1, true)).await;
    assert_eq!(next(&mut asks).await["ok"]["subscription"], 1);
    assert_eq!(seq(&mut asks).await, first);
    assert_eq!(next(&mut asks).await, passed(1, head));
    say(&mut strict, follow(2, first - 1, false)).await;
    assert_eq!(next(&mut strict).await["ok"]["subscription"], 2);
    assert_eq!(seq(&mut strict).await, first);

    // Live, a thousand events of the log on, after the event it hears
    // among them and before the next.
    many(600).await.unwrap();
    add(&kernel, by, &project, "among").await.unwrap();
    many(400).await.unwrap();
    add(&kernel, by, &project, "next").await.unwrap();
    assert_eq!(seq(&mut asks).await, head + 601);
    assert_eq!(next(&mut asks).await, passed(1, head + 1_000));
    assert_eq!(seq(&mut asks).await, head + 1_002);
    // One that did not ask hears the events alone, past 2,500 it does not
    // hear.
    assert_eq!(seq(&mut strict).await, head + 601);
    assert_eq!(seq(&mut strict).await, head + 1_002);

    // Following on from where it was told it stands, it loses nothing.
    say(&mut asks, follow(3, head + 1_000, true)).await;
    assert_eq!(next(&mut asks).await["ok"]["subscription"], 3);
    assert_eq!(seq(&mut asks).await, head + 1_002);
    assert_eq!(next(&mut asks).await, passed(3, head + 1_002));
}

/// The welcome lists each App with its version and API, word for word as
/// here: a client of another build reads this shape (ADR 0082, decision
/// 14; ADR 0124, decision 3).
#[tokio::test]
async fn the_welcome_lists_the_apps() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let notes = Notes::default();
    let app = |id: &str, version: &str| App {
        id: id.to_owned(),
        version: version.to_owned(),
        api: 1,
    };
    let kernel = Kernel::builder(root.path(), root.path().join(".data"), owner)
        .module(notes.clone())
        .apps(vec![app("notes", "0.2.0"), app("clock", "0.1.0")])
        .open()
        .await
        .unwrap();
    let address = serve(&kernel, owner).await;
    let (_, welcome) = connect(
        address,
        json!({ "type": "hello", "protocol": 1, "token": "secret" }),
    )
    .await;
    assert_eq!(
        welcome["apps"],
        json!([
            { "id": "notes", "version": "0.2.0", "api": 1 },
            { "id": "clock", "version": "0.1.0", "api": 1 },
        ])
    );

    // An engine handed none lists none.
    let bare = open(root.path(), owner, &notes).await;
    let address = serve(&bare, owner).await;
    let (_, welcome) = connect(
        address,
        json!({ "type": "hello", "protocol": 1, "token": "secret" }),
    )
    .await;
    assert!(welcome.get("apps").is_none(), "{welcome}");
}

#[tokio::test]
async fn a_ping_is_answered_with_a_pong_and_the_host_s_time() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let notes = Notes::default();
    let kernel = open(root.path(), owner, &notes).await;
    let address = serve(&kernel, owner).await;
    let hello = json!({ "type": "hello", "protocol": 1, "token": "secret" });
    let (mut socket, _) = connect(address, hello).await;

    let before = now_ms();
    say(&mut socket, json!({ "type": "ping", "id": 7 })).await;
    let pong = next(&mut socket).await;
    let after = now_ms();
    assert_eq!(pong["type"], "pong");
    assert_eq!(pong["id"], 7, "the ping's own id");
    let time = pong["time"].as_i64().expect("its time, in ms");
    assert!(
        (before..=after).contains(&time),
        "this machine's time, {before} to {after}: {time}"
    );
}

/// The frame that adds a note in `project` under `command`, after `wait`
/// milliseconds.
fn adding(id: u64, project: &ProjectSummary, command: CommandId, text: &str, wait: u64) -> Value {
    json!({
        "type": "call", "id": id, "method": "notes.add", "project": project.id,
        "command": command, "params": { "text": text, "wait": wait }
    })
}

/// The frame that stamps in `project` by `method`: `stamp`, or `linger`,
/// which runs on.
fn stamping(id: u64, project: &ProjectSummary, method: &str) -> Value {
    json!({
        "type": "call", "id": id, "method": format!("notes.{method}"), "project": project.id,
        "command": CommandId::new()
    })
}

async fn listed(kernel: &Kernel, owner: PersonId, project: &ProjectSummary) -> Value {
    let person = Participant::Person(owner);
    let list = kernel.call(person, "notes.list", Some(project.id), None, Value::Null);
    list.await.unwrap()["items"].clone()
}

#[tokio::test]
async fn a_session_s_commands_to_one_scope_commit_and_answer_in_the_order_sent() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let notes = Notes::default();
    let kernel = open(root.path(), owner, &notes).await;
    let project = create(&kernel, owner, "Work").await;
    let address = serve(&kernel, owner).await;
    let hello = json!({ "type": "hello", "protocol": 1, "token": "secret" });
    let (mut socket, _) = connect(address, hello).await;
    let follow = json!({ "type": "subscribe", "id": 1, "project": project.id, "after": 0, "filter": { "module": "notes" } });
    say(&mut socket, follow).await;
    assert_eq!(next(&mut socket).await["ok"]["subscription"], 1);

    // Sent together, the first the slowest: run as they came, each would
    // commit after those sent after it.
    let commands = [CommandId::new(), CommandId::new(), CommandId::new()];
    let sent = [("one", 300), ("two", 0), ("three", 100)];
    for (id, (command, (text, wait))) in (10..).zip(commands.iter().zip(sent)) {
        say(&mut socket, adding(id, &project, *command, text, wait)).await;
    }
    let (mut answers, mut heard) = (Vec::new(), Vec::new());
    while answers.len() < 3 || heard.len() < 3 {
        let frame = next(&mut socket).await;
        match frame["type"].as_str() {
            Some("result") => answers.push(frame),
            Some("event") => heard.push(frame["event"].clone()),
            _ => panic!("no such frame here: {frame}"),
        }
    }
    let ids: Vec<_> = answers.iter().map(|answer| answer["id"].clone()).collect();
    assert_eq!(ids, [10, 11, 12], "answered in the order sent");
    let texts: Vec<_> = heard.iter().map(|e| e["payload"]["text"].clone()).collect();
    assert_eq!(
        texts,
        ["one", "two", "three"],
        "committed in the order sent"
    );
    for (answer, event) in answers.iter().zip(&heard) {
        assert_eq!(
            answer["at"], event["seq"],
            "at the fact it wrote: a client that heard the log up to `at` heard what it did"
        );
    }

    say(&mut socket, adding(13, &project, commands[1], "two", 0)).await;
    let again = next(&mut socket).await;
    assert_eq!(again["id"], 13);
    assert_eq!(
        (&again["ok"], &again["at"]),
        (&answers[1]["ok"], &answers[1]["at"]),
        "a resend, the same answer at the same place"
    );

    let unfit = json!({
        "type": "call", "id": 14, "method": "notes.add", "project": project.id,
        "command": CommandId::new(), "params": {}
    });
    say(&mut socket, unfit).await;
    let refused = next(&mut socket).await;
    assert_eq!(refused["error"]["code"], "invalid");
    assert!(
        refused.get("at").is_none(),
        "a refusal has no place: {refused}"
    );
    say(&mut socket, stamping(15, &project, "stamp")).await;
    let stamped = next(&mut socket).await;
    assert_eq!(stamped["ok"]["stamp"], 1);
    assert!(
        stamped.get("at").is_none(),
        "nor has one that wrote no fact, so a client waits for none: {stamped}"
    );
    assert_eq!(
        listed(&kernel, owner, &project).await,
        json!(["one", "two", "three"]),
        "the resend wrote nothing again"
    );
}

#[tokio::test]
async fn a_command_that_runs_holds_up_its_own_queue_alone() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let notes = Notes::default();
    let kernel = open(root.path(), owner, &notes).await;
    let (a, b) = (
        create(&kernel, owner, "A").await,
        create(&kernel, owner, "B").await,
    );
    let address = serve(&kernel, owner).await;
    let hello = json!({ "type": "hello", "protocol": 1, "token": "secret" });
    let (mut socket, _) = connect(address, hello.clone()).await;
    let (mut other, _) = connect(address, hello).await;

    let held = notes.stamp_held.write().await;
    say(&mut socket, stamping(1, &a, "stamp")).await;
    notes.stamp_began.notified().await;
    say(
        &mut socket,
        adding(2, &a, CommandId::new(), "after the stamp", 0),
    )
    .await;
    say(&mut socket, adding(3, &b, CommandId::new(), "in B", 0)).await;
    assert_eq!(
        next(&mut socket).await["id"],
        3,
        "another scope's queue goes on"
    );
    let list = json!({ "type": "call", "id": 4, "method": "notes.list", "project": a.id });
    say(&mut socket, list).await;
    assert_eq!(next(&mut socket).await["id"], 4, "a call waits in no queue");
    say(
        &mut other,
        adding(1, &a, CommandId::new(), "from elsewhere", 0),
    )
    .await;
    assert_eq!(
        next(&mut other).await["id"],
        1,
        "another session's queue goes on"
    );
    let waits = tokio::time::timeout(Duration::from_millis(100), socket.next()).await;
    assert!(waits.is_err(), "the stamp's own queue waits for it");

    drop(held);
    assert_eq!(next(&mut socket).await["id"], 1);
    assert_eq!(
        next(&mut socket).await["id"],
        2,
        "then the one after it runs"
    );
    assert_eq!(
        listed(&kernel, owner, &a).await,
        json!(["from elsewhere", "after the stamp"])
    );
}

#[tokio::test]
async fn a_session_s_calls_that_run_in_order_do_and_wait_for_no_command() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let notes = Notes::default();
    let kernel = open(root.path(), owner, &notes).await;
    let project = create(&kernel, owner, "Work").await;
    let address = serve(&kernel, owner).await;
    let hello = json!({ "type": "hello", "protocol": 1, "token": "secret" });
    let (mut socket, _) = connect(address, hello).await;

    // A command of the same Project runs meanwhile: its queue is another.
    let held = notes.stamp_held.write().await;
    say(&mut socket, stamping(1, &project, "stamp")).await;
    notes.stamp_began.notified().await;

    // Sent together, the first the slowest: run as they came, each would
    // land after those sent after it. What is typed on another pad waits
    // for none of them.
    let keys = [("l", 300, 1), ("s", 0, 1), ("x", 0, 2), ("\r", 100, 1)];
    for (id, (text, wait, pad)) in (10..).zip(keys) {
        let typing = json!({
            "type": "call", "id": id, "method": "notes.type", "project": project.id,
            "params": { "text": text, "wait": wait, "pad": pad }
        });
        say(&mut socket, typing).await;
    }
    let mut ids = Vec::new();
    for _ in keys {
        ids.push(next(&mut socket).await["id"].clone());
    }
    assert_eq!(
        ids,
        [12, 10, 11, 13],
        "one pad's answered in the order sent, the other's beside them"
    );
    assert_eq!(
        *notes.typed.lock().unwrap(),
        ["x", "l", "s", "\r"],
        "run in the order sent, while the command still runs"
    );
    drop(held);
    assert_eq!(next(&mut socket).await["id"], 1);
}

#[tokio::test]
async fn a_session_past_a_bound_is_refused_busy_naming_it_and_another_is_answered() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let notes = Notes::default();
    let kernel = open(root.path(), owner, &notes).await;
    let project = create(&kernel, owner, "Work").await;
    let address = serve(&kernel, owner).await;
    let hello = json!({ "type": "hello", "protocol": 1, "token": "secret" });
    let (mut socket, _) = connect(address, hello.clone()).await;

    // One command runs and holds its queue; 128 wait behind it, the 129th
    // finds the queue full.
    let _held = notes.stamp_held.write().await;
    say(&mut socket, stamping(1, &project, "stamp")).await;
    notes.stamp_began.notified().await;
    for id in 2..=130 {
        say(&mut socket, stamping(id, &project, "stamp")).await;
    }
    // 129 calls held; 383 more, each on a pad of its own, make 512.
    for id in 1_000..1_384 {
        let typing = json!({
            "type": "call", "id": id, "method": "notes.type", "project": project.id,
            "params": { "text": "k", "wait": 600_000, "pad": id }
        });
        say(&mut socket, typing).await;
    }
    // Read as they are asked, in batches, so what they replay never fills
    // a small socket's buffers while nothing reads it.
    let mut refused = std::collections::HashMap::new();
    let mut followed = 0;
    let follows: Vec<u64> = (10_000..10_000 + 2_049).collect();
    for batch in follows.chunks(128) {
        for id in batch {
            let follow =
                json!({ "type": "subscribe", "id": id, "project": project.id, "after": 0 });
            say(&mut socket, follow).await;
        }
        let asked = (batch[batch.len() - 1] - 10_000 + 1) as usize;
        // And the two refused above.
        while followed + refused.len() < asked + 2 {
            let said = next(&mut socket).await;
            match said["error"]["code"].as_str() {
                Some(code) => {
                    assert_eq!(code, "busy", "{said}");
                    let words = said["error"]["message"].as_str().unwrap().to_owned();
                    refused.insert(said["id"].as_u64().unwrap(), words);
                }
                None if said["ok"]["subscription"].is_u64() => followed += 1,
                // An event a subscription replays.
                None => {}
            }
        }
    }
    assert_eq!(followed, 2_048);
    let words = |id: u64| refused.get(&id).cloned().unwrap_or_default();
    assert!(words(130).contains("128 commands queued"), "{}", words(130));
    assert!(words(1_383).contains("512 calls"), "{}", words(1_383));
    assert!(
        words(12_048).contains("2048 subscriptions"),
        "{}",
        words(12_048)
    );

    // Another session on the same engine is answered all the while.
    let (mut other, _) = connect(address, hello).await;
    let list = json!({ "type": "call", "id": 1, "method": "notes.list", "project": project.id });
    say(&mut other, list).await;
    assert!(next(&mut other).await["ok"]["items"].is_array());
}

#[tokio::test]
async fn a_session_that_answers_pings_and_says_nothing_for_a_minute_ends_and_the_cli_s_lives_on() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let notes = Notes::default();
    let kernel = open(root.path(), owner, &notes).await;
    let project = create(&kernel, owner, "Work").await;
    let address = serve(&kernel, owner).await;
    let hello = json!({ "type": "hello", "protocol": 1, "token": "secret", "pongs": true });
    let (mut socket, _) = connect(address, hello).await;
    // The CLI's says no `pongs`: it reads only while it waits.
    let cli = json!({ "type": "hello", "protocol": 1, "token": "secret" });
    let (mut quiet, _) = connect(address, cli).await;
    let follow = json!({ "type": "subscribe", "id": 1, "project": project.id, "after": 0 });
    say(&mut socket, follow).await;
    assert_eq!(next(&mut socket).await["ok"]["subscription"], 1);

    // A client that reads nothing answers no ping: as a phone gone with
    // its connection half open, it says nothing for a minute.
    tokio::time::pause();
    tokio::time::sleep(Duration::from_secs(61)).await;
    tokio::time::resume();
    // Read at last, it hears only what was said before, and its end.
    loop {
        let heard = tokio::time::timeout(Duration::from_secs(5), socket.next()).await;
        match heard.expect("the engine ended the session") {
            // What it said before, and its pings.
            Some(Ok(Message::Close(_))) | Some(Err(_)) | None => break,
            Some(Ok(_)) => continue,
        }
    }
    let list = json!({ "type": "call", "id": 2, "method": "notes.list", "project": project.id });
    say(&mut quiet, list).await;
    assert!(
        next(&mut quiet).await["ok"]["items"].is_array(),
        "the CLI's lives on"
    );
}

#[tokio::test]
async fn a_command_that_runs_on_waits_in_no_queue() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let notes = Notes::default();
    let kernel = open(root.path(), owner, &notes).await;
    let project = create(&kernel, owner, "Work").await;
    let address = serve(&kernel, owner).await;
    let hello = json!({ "type": "hello", "protocol": 1, "token": "secret" });
    let (mut socket, _) = connect(address, hello).await;

    let held = notes.stamp_held.write().await;
    say(&mut socket, stamping(1, &project, "linger")).await;
    notes.stamp_began.notified().await;
    say(
        &mut socket,
        adding(2, &project, CommandId::new(), "next", 0),
    )
    .await;
    assert_eq!(
        next(&mut socket).await["id"],
        2,
        "the next goes on while it runs"
    );
    drop(held);
    assert_eq!(next(&mut socket).await["id"], 1);
}

#[tokio::test]
async fn a_stream_says_its_pieces_then_that_it_ended() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let notes = Notes::default();
    let kernel = open(root.path(), owner, &notes).await;
    let project = create(&kernel, owner, "Work").await;
    let address = serve(&kernel, owner).await;

    let count = |id: u64| json!({ "type": "stream", "id": id, "project": project.id, "method": "notes.count", "params": { "to": 3 } });
    let (mut stranger, _) = connect(
        address,
        json!({ "type": "hello", "protocol": 1, "token": "stranger" }),
    )
    .await;
    stranger
        .send(Message::text(count(1).to_string()))
        .await
        .unwrap();
    assert_eq!(next(&mut stranger).await["error"]["code"], "forbidden");

    let (mut socket, _) = connect(
        address,
        json!({ "type": "hello", "protocol": 1, "token": "secret" }),
    )
    .await;
    socket
        .send(Message::text(count(7).to_string()))
        .await
        .unwrap();
    assert_eq!(next(&mut socket).await["ok"]["stream"], 7);
    for n in 1..=3 {
        let piece = next(&mut socket).await;
        assert_eq!(piece["type"], "piece");
        assert_eq!(piece["stream"], 7);
        assert_eq!(piece["data"]["n"], n);
    }
    let ended = next(&mut socket).await;
    assert_eq!(ended, json!({ "type": "ended", "stream": 7 }));

    let unknown =
        json!({ "type": "stream", "id": 8, "project": project.id, "method": "notes.nothing" });
    socket
        .send(Message::text(unknown.to_string()))
        .await
        .unwrap();
    assert_eq!(next(&mut socket).await["error"]["code"], "invalid");
}

#[tokio::test]
async fn a_subscription_replays_a_long_log_a_page_at_a_time() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let notes = Notes::default();
    let kernel = open(root.path(), owner, &notes).await;
    let project = create(&kernel, owner, "Work").await;
    let person = Participant::Person(owner);
    const MANY: usize = 1200;
    for n in 0..MANY {
        add(&kernel, person, &project, &n.to_string())
            .await
            .unwrap();
    }

    let address = serve(&kernel, owner).await;
    let (mut socket, _) = connect(
        address,
        json!({ "type": "hello", "protocol": 1, "token": "secret" }),
    )
    .await;
    let follow = json!({ "type": "subscribe", "id": 1, "project": project.id, "after": 0, "filter": { "module": "notes" } });
    socket
        .send(Message::text(follow.to_string()))
        .await
        .unwrap();
    assert_eq!(next(&mut socket).await["type"], "result");
    let mut seq = 0;
    for n in 0..MANY {
        let frame = next(&mut socket).await;
        assert_eq!(frame["type"], "event", "event {n}");
        assert_eq!(frame["event"]["payload"]["text"], n.to_string());
        let now = frame["event"]["seq"].as_i64().unwrap();
        assert!(now > seq, "in order, none twice");
        seq = now;
    }
    add(&kernel, person, &project, "live").await.unwrap();
    assert_eq!(next(&mut socket).await["event"]["payload"]["text"], "live");
}

#[tokio::test]
async fn a_pass_connects_as_its_agent_and_only_in_its_project() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let notes = Notes::default();
    let kernel = open(root.path(), owner, &notes).await;
    let (work, other) = (
        create(&kernel, owner, "Work").await,
        create(&kernel, owner, "Other").await,
    );
    let agent = AgentId::new();
    let person = Participant::Person(owner);
    let ask = json!({ "agent": agent });
    let pass = kernel
        .call(person, "notes.pass", Some(work.id), None, ask)
        .await
        .unwrap();
    let address = serve(&kernel, owner).await;

    let (mut socket, welcome) = connect(
        address,
        json!({ "type": "hello", "protocol": 1, "token": pass }),
    )
    .await;
    assert_eq!(welcome["type"], "welcome");
    let mut ask = async |frame: Value| {
        socket.send(Message::text(frame.to_string())).await.unwrap();
        next(&mut socket).await
    };
    let add = json!({
        "type": "call", "id": 1, "method": "notes.add", "project": work.id,
        "command": CommandId::new(), "params": { "text": "by its agent" }
    });
    assert!(ask(add).await["ok"]["seq"].is_number());
    let project = kernel.project(work.id).await.unwrap();
    let added = project
        .events_after(0, Default::default(), 100)
        .await
        .unwrap();
    assert_eq!(added.last().unwrap().author, Participant::Agent(agent));

    let wall = "An Agent works only in its own Project.";
    let elsewhere = [
        json!({ "type": "call", "id": 2, "method": "notes.list", "project": other.id }),
        json!({ "type": "subscribe", "id": 3, "project": other.id, "after": 0 }),
        json!({ "type": "stream", "id": 4, "project": other.id, "method": "notes.count" }),
        json!({ "type": "call", "id": 10, "method": "projects.sign", "params": { "project": other.id } }),
    ];
    for frame in elsewhere {
        let refused = ask(frame.clone()).await;
        assert_eq!(refused["error"]["code"], "forbidden", "{frame}");
        assert_eq!(refused["error"]["message"], wall, "{frame}");
    }
    // A call that names no Project is in its own.
    let list = ask(json!({ "type": "call", "id": 5, "method": "notes.list" })).await;
    assert_eq!(list["ok"]["items"], json!(["by its agent"]));
    let mine = ask(json!({ "type": "call", "id": 6, "method": "projects.list" })).await;
    assert_eq!(mine["ok"], json!([work]), "it sees only its own Project");
    // Its Person trusts the Project: it manages it as they do (ADR 0162),
    // but never says what is trusted.
    assert!(work.trusted);
    let purge = |id| json!({ "type": "call", "id": id, "method": "notes.purge", "project": work.id, "command": CommandId::new() });
    assert!(ask(purge(7)).await["error"].is_null(), "it manages it");
    let trust = json!({
        "type": "call", "id": 8, "method": "projects.trust", "command": CommandId::new(),
        "params": { "project": work.id, "trusted": false }
    });
    let refused = ask(trust).await;
    assert_eq!(refused["error"]["code"], "forbidden");
    assert_eq!(
        refused["error"]["message"],
        "Only a Person says whether a Project is trusted."
    );
    // Its Person takes the trust back: it manages nothing.
    let untrust = json!({ "project": work.id, "trusted": false });
    let command = Some(CommandId::new());
    let untrusted = kernel.call(person, "projects.trust", None, command, untrust);
    assert_eq!(untrusted.await.unwrap()["trusted"], json!(false));
    let refused = ask(purge(9)).await;
    assert_eq!(
        refused["error"]["code"], "forbidden",
        "nor may it manage it"
    );
}

#[tokio::test]
async fn an_agent_of_a_trusted_project_manages_it_but_widens_no_reach() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let notes = Notes::default();
    let kernel = open(root.path(), owner, &notes).await;
    let (work, other) = (
        create(&kernel, owner, "Work").await,
        create(&kernel, owner, "Other").await,
    );
    let agent = Caller::agent(AgentId::new(), work.id);
    let projects = async |method: &str, params: Value| {
        let method = format!("projects.{method}");
        let command = Some(CommandId::new());
        (kernel.call(agent.clone(), &method, None, command, params)).await
    };

    // Its own Project's settings are its to change, as its Person's are.
    let pinned = projects("update", json!({ "project": work.id, "pinned": true })).await;
    assert_eq!(pinned.unwrap()["pinned"], json!(true));
    // It makes a Project, which is not trusted until its Person says so,
    // and may say so itself.
    let made = projects("create", json!({ "name": "Made" })).await.unwrap();
    assert_eq!(made["trusted"], json!(false));
    let plain = json!({ "name": "Plain", "trusted": false });
    assert_eq!(
        projects("create", plain).await.unwrap()["trusted"],
        json!(false)
    );

    // What widens an Agent's reach is the Person's to say.
    let forbidden = |answer: Result<Value, Refusal>| answer.unwrap_err().code == Code::Forbidden;
    let trusting = json!({ "name": "Trusting", "trusted": true });
    assert!(forbidden(projects("create", trusting).await));
    let folder = root.path().join("elsewhere");
    std::fs::create_dir_all(&folder).unwrap();
    let adding = json!({ "folder": folder, "trusted": true });
    assert!(forbidden(projects("add", adding).await));
    let seeing = json!({ "project": work.id, "sees_others": true });
    assert!(forbidden(projects("update", seeing).await));

    // Another Project is past its wall still (ADR 0162, plan step 2): by
    // its ID, by its folder, and in what a folder is said to be.
    let renamed = json!({ "project": other.id, "name": "Mine" });
    assert!(forbidden(projects("update", renamed).await));
    let removed = json!({ "project": other.id });
    assert!(forbidden(projects("remove", removed).await));
    assert!(kernel.project(other.id).await.is_ok());
    let theirs = json!({ "folder": other.folder });
    assert!(forbidden(projects("add", theirs.clone()).await));
    let looked = projects("foreign", theirs).await.unwrap();
    assert_eq!(looked.get("project"), None, "{looked}");
    let mine = projects("foreign", json!({ "folder": work.folder })).await;
    assert_eq!(mine.unwrap()["project"], json!(work.id));
}

/// A pass made for a Thread's session names that Thread to the module a
/// call or a command under it reaches; a pass made for none, and the
/// owner, name none. What the caller sends never names it.
#[tokio::test]
async fn a_call_under_a_sessions_pass_names_its_thread_and_the_owners_none() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let notes = Notes::default();
    let kernel = open(root.path(), owner, &notes).await;
    let work = create(&kernel, owner, "Work").await;
    let (agent, thread) = (AgentId::new(), Uuid::now_v7());
    let person = Participant::Person(owner);
    let pass = async |ask: Value| {
        let pass = kernel.call(person, "notes.pass", Some(work.id), None, ask);
        pass.await.unwrap()
    };
    let session = pass(json!({ "agent": agent, "thread": thread })).await;
    let process = pass(json!({ "agent": agent })).await;
    let address = serve(&kernel, owner).await;
    // A call and a command ask, each sending a Thread of its own, which
    // the kernel never reads.
    let whose = async |token: Value| {
        let hello = json!({ "type": "hello", "protocol": 1, "token": token });
        let (mut socket, welcome) = connect(address, hello).await;
        assert_eq!(welcome["type"], "welcome");
        let mut named = Vec::new();
        let asks = [
            ("notes.whose", None),
            ("notes.stamp", Some(CommandId::new())),
        ];
        for (id, (method, command)) in (1..).zip(asks) {
            let ask = json!({
                "type": "call", "id": id, "method": method, "project": work.id,
                "command": command, "thread": Uuid::now_v7(),
                "params": { "thread": Uuid::now_v7() }
            });
            socket.send(Message::text(ask.to_string())).await.unwrap();
            let answer = next(&mut socket).await;
            assert!(answer["error"].is_null(), "{answer}");
            named.push(answer["ok"]["thread"].clone());
        }
        named
    };
    assert_eq!(whose(session).await, vec![json!(thread); 2]);
    let none = vec![Value::Null; 2];
    assert_eq!(whose(process).await, none, "a process's names none");
    assert_eq!(whose(json!("secret")).await, none, "nor the owner");
}

#[tokio::test]
async fn a_pass_outlives_a_restart_until_its_session_ends_or_it_expires() {
    let dir = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let person = Participant::Person(owner);
    let term = Duration::from_secs(2);
    let open = |notes: &Notes| {
        Kernel::builder(dir.path().join("root"), dir.path().join("data"), owner)
            .module(notes.clone())
            .passes(dir.path().join("state").join("passes.sqlite3"))
            .pass_term(term)
            .open()
    };
    let notes = Notes::default();
    let kernel = open(&notes).await.unwrap();
    let work = create(&kernel, owner, "Work").await;
    let (agent, thread) = (AgentId::new(), Uuid::now_v7());
    let issue = async |kernel: &Kernel, thread: Option<Uuid>| {
        let ask = json!({ "agent": agent, "thread": thread });
        let pass = kernel.call(person, "notes.pass", Some(work.id), None, ask);
        pass.await.unwrap().as_str().unwrap().to_owned()
    };
    let in_thread = Caller::agent(agent, work.id).in_thread(thread);
    let going_on = issue(&kernel, Some(thread)).await;
    let ended = issue(&kernel, Some(thread)).await;
    // The second session ends: its pass is revoked as it lets go of it.
    drop(notes.passes.lock().unwrap().remove(1));
    assert_eq!(kernel.caller(&going_on), Some(in_thread.clone()));
    assert_eq!(kernel.caller(&ended), None);

    // The engine stops, and what held the passes goes with it: the next
    // engine takes the pass of the session that goes on, through its API
    // too, and never the one revoked.
    kernel.stopping();
    let_go(kernel, &dir.path().join("data"), &[]).await;
    notes.passes.lock().unwrap().clear();
    let kernel = open(&Notes::default()).await.unwrap();
    assert_eq!(kernel.caller(&going_on), Some(in_thread), "with its Thread");
    assert_eq!(kernel.caller(&ended), None);
    let address = serve(&kernel, owner).await;
    let hello = |token: &str| json!({ "type": "hello", "protocol": 1, "token": token });
    assert_eq!(
        connect(address, hello(&going_on)).await.1["type"],
        "welcome"
    );
    assert_eq!(connect(address, hello(&ended)).await.1["type"], "goodbye");

    // No session of this engine holds it, and a use does not renew it: a
    // term after the engine that held it stopped, it expires.
    tokio::time::sleep(term * 3 / 2).await;
    assert_eq!(kernel.caller(&going_on), None);
    assert_eq!(
        connect(address, hello(&going_on)).await.1["type"],
        "goodbye"
    );

    // A Project removed takes its passes with it, held or not.
    let held = issue(&kernel, None).await;
    assert!(kernel.caller(&held).is_some());
    let remove = json!({ "project": work.id });
    let removed = kernel.call(
        person,
        "projects.remove",
        None,
        Some(CommandId::new()),
        remove,
    );
    removed.await.unwrap();
    assert_eq!(kernel.caller(&held), None);
}

#[tokio::test]
async fn a_module_asks_the_window_and_only_the_owners_window_answers() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let notes = Notes::default();
    let kernel = open(root.path(), owner, &notes).await;
    let work = create(&kernel, owner, "Work").await;
    let agent = AgentId::new();
    let person = Participant::Person(owner);
    let pass = kernel
        .call(
            person,
            "notes.pass",
            Some(work.id),
            None,
            json!({ "agent": agent }),
        )
        .await
        .unwrap();
    let address = serve(&kernel, owner).await;
    let hello = |token: &Value| json!({ "type": "hello", "protocol": 1, "token": token });
    let (mut by_agent, _) = connect(address, hello(&pass)).await;
    let (mut window, _) = connect(address, hello(&json!("secret"))).await;
    async fn say(socket: &mut Socket, frame: Value) {
        socket.send(Message::text(frame.to_string())).await.unwrap();
    }

    let show = |id: u64| json!({ "type": "call", "id": id, "method": "notes.show", "params": { "text": "hi" } });
    say(&mut by_agent, show(1)).await;
    let refused = next(&mut by_agent).await;
    assert_eq!(refused["error"]["code"], "conflict");
    assert_eq!(refused["error"]["message"], "Banda's window is not open.");

    let requests = |id: u64| json!({ "type": "stream", "id": id, "method": "window.requests" });
    let answer = |id: u64, request: &Value| {
        json!({
            "type": "call", "id": id, "method": "window.answer",
            "params": { "request": request, "ok": { "shown": true } }
        })
    };
    say(&mut by_agent, requests(2)).await;
    assert_eq!(next(&mut by_agent).await["error"]["code"], "forbidden");
    say(&mut by_agent, answer(3, &json!(0))).await;
    assert_eq!(next(&mut by_agent).await["error"]["code"], "forbidden");

    say(&mut window, requests(1)).await;
    assert_eq!(next(&mut window).await["ok"]["stream"], 1);
    say(&mut by_agent, show(4)).await;
    let piece = next(&mut window).await;
    assert_eq!(piece["type"], "piece");
    let asked = &piece["data"];
    assert_eq!(asked["method"], "notes.show");
    assert_eq!(asked["project"], json!(work.id));
    assert_eq!(asked["by"], json!(Participant::Agent(agent)));
    assert_eq!(asked["params"], json!({ "text": "hi" }));
    say(&mut window, answer(2, &asked["id"])).await;
    assert_eq!(next(&mut window).await["ok"], Value::Null);
    let shown = next(&mut by_agent).await;
    assert_eq!(shown["id"], 4);
    assert_eq!(shown["ok"], json!({ "shown": true }));
}

#[tokio::test]
async fn a_module_of_the_machine_names_no_project_and_keeps_its_own_log() {
    let dir = tempfile::tempdir().unwrap();
    own_top(dir.path());
    let owner = PersonId::new();
    let person = Participant::Person(owner);
    let open = || {
        Kernel::builder(dir.path().join("root"), dir.path().join("data"), owner)
            .module(Notes::default())
            .module(Desk)
            .machine(dir.path().join("state").join("machine"))
            .open()
    };
    let kernel = open().await.unwrap();
    let machine = kernel.machine().unwrap();
    let work = create(&kernel, owner, "Work").await;

    // Its methods name no Project, and a command runs once.
    let command = Some(CommandId::new());
    let terminal = json!({ "kind": "terminal" });
    for _ in 0..2 {
        let call = kernel.call(person, "desk.open", None, command, terminal.clone());
        call.await.unwrap();
    }
    let list = kernel.call(person, "desk.list", None, None, Value::Null);
    assert_eq!(list.await.unwrap(), json!(["terminal"]));

    // It is no Project: a Project's ID is refused to it, and its ID to a
    // Project's module, and the Projects' list leaves it out.
    let in_work = kernel.call(person, "desk.list", Some(work.id), None, Value::Null);
    assert_eq!(in_work.await.unwrap_err().code, Code::Invalid);
    let notes = kernel.call(person, "notes.list", Some(machine), None, Value::Null);
    assert_eq!(notes.await.unwrap_err().code, Code::NotFound);
    assert!(
        kernel
            .projects()
            .await
            .iter()
            .all(|project| project.id != machine)
    );

    // Its log is followed as a Project's is: the kernel's own facts, of
    // its first member (ADR 0179) and of the Project made, are in it, and
    // the module's.
    let log = kernel.follow(person, machine).await.unwrap();
    let events = log.events_after(0, Default::default(), 100).await.unwrap();
    let kinds: Vec<_> = (events.iter())
        .map(|e| (e.module.as_str(), e.kind.as_str()))
        .collect();
    assert_eq!(
        kinds,
        [
            ("members", "changed"),
            ("projects", "changed"),
            ("desk", "opened")
        ]
    );

    // An Agent's pass is for its Project: the machine is past its wall,
    // but for what its module says passes reach.
    let agent = Caller::agent(AgentId::new(), work.id);
    let by_agent = kernel.call(agent.clone(), "desk.list", None, None, Value::Null);
    assert_eq!(by_agent.await.unwrap_err().code, Code::Forbidden);
    let reached = kernel.call(agent.clone(), "desk.kinds", None, None, Value::Null);
    assert_eq!(reached.await.unwrap(), json!(["terminal"]));
    // Its Project is trusted, and still the machine is not its to manage
    // (ADR 0162).
    assert!(work.trusted);
    let wipe = kernel.call(
        agent.clone(),
        "desk.wipe",
        None,
        Some(CommandId::new()),
        Value::Null,
    );
    assert_eq!(wipe.await.unwrap_err().code, Code::Forbidden);

    // What only a program on this machine calls, as the window's main: a
    // device at the door, as the page, is refused it, and so is an Agent,
    // though its module lets passes reach it.
    let here = kernel.call(person, "desk.seed", None, None, Value::Null);
    assert_eq!(here.await.unwrap(), Value::Null);
    let page = Caller::from(person).on(DeviceId::new());
    let page = kernel.call(page, "desk.seed", None, None, Value::Null);
    let refused = page.await.unwrap_err();
    assert_eq!(refused.code, Code::Forbidden);
    assert_eq!(
        refused.message,
        "Only a program on this machine calls desk.seed, as its window's main does."
    );
    let by_agent = kernel.call(agent, "desk.seed", None, None, Value::Null);
    assert_eq!(by_agent.await.unwrap_err().message, refused.message);

    // After a restart, it is the same machine, with what it kept.
    drop(log);
    let machine_folder = dir.path().join("state").join("machine");
    let_go(kernel, &dir.path().join("data"), &[&machine_folder]).await;
    let kernel = open().await.unwrap();
    assert_eq!(kernel.machine(), Some(machine));
    let list = kernel.call(person, "desk.list", None, None, Value::Null);
    assert_eq!(list.await.unwrap(), json!(["terminal"]));
}

#[tokio::test]
async fn a_module_of_a_project_hears_the_machine_until_its_project_closes() {
    let dir = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let person = Participant::Person(owner);
    let hears = Hears::default();
    let listens = Hears {
        machine: true,
        ..Hears::default()
    };
    let kernel = Kernel::builder(dir.path().join("root"), dir.path().join("data"), owner)
        .module(Desk)
        .module(hears.clone())
        .module(listens.clone())
        .machine(dir.path().join("machine"))
        .open()
        .await
        .unwrap();
    let work = create(&kernel, owner, "Work").await;
    let module = hears.projects.lock().unwrap()[0].clone();
    let machine = listens.projects.lock().unwrap()[0].clone();
    let open_pane = |kind: &str| {
        let params = json!({ "kind": kind });
        kernel.call(person, "desk.open", None, Some(CommandId::new()), params)
    };
    let short = Duration::from_millis(50);

    // A new listener hears from now on, and what it writes goes in its
    // own Project, never in the machine's log.
    open_pane("before").await.unwrap();
    let filter = EventFilter {
        module: Some("desk".into()),
        kinds: Some(vec!["opened".into()]),
        ..EventFilter::default()
    };
    let heard = module.listen_to_machine("panes", filter.clone()).await;
    let mut heard = heard.unwrap().unwrap();
    assert_eq!(heard.project().map(|own| own.id()), Some(work.id));
    open_pane("terminal").await.unwrap();
    assert!(!machine.reacted(short).await, "the machine waits for it");
    let event = heard.next().await.unwrap().unwrap();
    assert_eq!(event.payload["kind"], "terminal");
    let next = tokio::spawn(async move { heard.next().await });
    assert!(machine.reacted(Duration::from_secs(5)).await);
    let places = || -> i64 {
        let machine = rusqlite::Connection::open(dir.path().join("machine/project.sqlite3"));
        let listener = format!("hears.panes@{}", work.id);
        let count = "SELECT count(*) FROM kernel_cursors WHERE listener = ?1";
        let machine = machine.unwrap();
        machine
            .query_row(count, [listener], |row| row.get(0))
            .unwrap()
    };
    assert_eq!(places(), 1, "its place is kept in the machine's store");

    // Its Project removed and closed, it hears no more, and its place goes.
    drop(module);
    hears.projects.lock().unwrap().clear();
    let remove = json!({ "project": work.id });
    let removed = kernel.call(
        person,
        "projects.remove",
        None,
        Some(CommandId::new()),
        remove,
    );
    removed.await.unwrap();
    assert_eq!(places(), 0);
    let ended = tokio::time::timeout(Duration::from_secs(5), next).await;
    assert!(ended.unwrap().unwrap().unwrap().is_none());
    open_pane("after").await.unwrap();
    assert!(machine.reacted(short).await);

    // A module of the machine has no machine to hear but its own log.
    let own = machine.listen_to_machine("panes", filter).await;
    assert!(own.unwrap().is_none());
}

/// A module of the machine counts what every Project's log took, only as
/// numbers: what the usage summary is made of (ADR 0039, step 5).
#[tokio::test]
async fn a_module_of_the_machine_counts_every_projects_events() {
    let dir = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let person = Participant::Person(owner);
    let (notes, hears) = (Notes::default(), Hears::default());
    let listens = Hears {
        machine: true,
        ..Hears::default()
    };
    let kernel = Kernel::builder(dir.path().join("root"), dir.path().join("data"), owner)
        .module(notes.clone())
        .module(hears.clone())
        .module(listens.clone())
        .machine(dir.path().join("machine"))
        .open()
        .await
        .unwrap();
    let machine = listens.projects.lock().unwrap()[0].clone();
    assert_eq!(machine.projects().await, Some(0));
    let (work, home) = (
        create(&kernel, owner, "Work").await,
        create(&kernel, owner, "Home").await,
    );
    let from = banda_kernel::now_ms();
    for (project, text) in [(&work, "a"), (&work, "b"), (&home, "a")] {
        add(&kernel, person, project, text).await.unwrap();
    }
    let to = banda_kernel::now_ms() + 1;
    let tally = |by: Option<&str>, from, to| banda_kernel::Tally {
        module: "notes".into(),
        kind: "added".into(),
        by: by.map(str::to_owned),
        from,
        to,
    };

    assert_eq!(machine.projects().await, Some(2));
    let all = machine.tally(tally(None, from, to)).await.unwrap().unwrap();
    assert_eq!(all, [("".to_owned(), 3)].into());
    let by = machine
        .tally(tally(Some("text"), from, to))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(by, [("a".to_owned(), 2), ("b".to_owned(), 1)].into());
    // Only what the log took in that time.
    let later = machine
        .tally(tally(None, to, to + 1000))
        .await
        .unwrap()
        .unwrap();
    assert!(later.is_empty());
    // By a plain field only.
    assert!(machine.tally(tally(Some("$.x"), from, to)).await.is_err());
    // Only the facts its manifest declares: another kind is refused.
    let undeclared = banda_kernel::Tally {
        kind: "noted".into(),
        ..tally(None, from, to)
    };
    assert!(refused(machine.tally(undeclared).await, Code::Forbidden));

    // A module of a Project counts nothing beyond its wall.
    let module = hears.projects.lock().unwrap()[0].clone();
    assert_eq!(module.projects().await, None);
    assert!(module.tally(tally(None, from, to)).await.unwrap().is_none());
}

#[tokio::test]
async fn a_module_of_the_machine_needs_the_machines_folder() {
    let dir = tempfile::tempdir().unwrap();
    let opened = Kernel::builder(dir.path(), dir.path().join(".data"), PersonId::new())
        .module(Desk)
        .open()
        .await;
    assert!(opened.is_err());
}

// A link on Windows needs Developer Mode.
#[cfg(unix)]
#[tokio::test]
async fn any_folder_is_added_as_a_project_and_one_folder_is_one_project() {
    let root = tempfile::tempdir().unwrap();
    let elsewhere = tempfile::tempdir().unwrap();
    let (owner, notes) = (PersonId::new(), Notes::default());
    let kernel = open(root.path(), owner, &notes).await;
    let app = elsewhere.path().join("app");
    std::fs::create_dir(&app).unwrap();
    std::fs::write(app.join("README.md"), "work").unwrap();

    let added = add_folder(&kernel, owner, json!({ "folder": app }))
        .await
        .unwrap();
    let app = dunce::canonicalize(&app).unwrap();
    assert_eq!(added.name, "app", "a Project is named after its folder");
    assert_eq!(added.folder, app.display().to_string());
    assert!((!added.pinned) && (!added.archived));
    assert_eq!(
        std::fs::read_dir(&app).unwrap().count(),
        1,
        "the folder holds the work alone"
    );

    let link = elsewhere.path().join("link");
    std::os::unix::fs::symlink(&app, &link).unwrap();
    let again = add_folder(&kernel, owner, json!({ "folder": link, "name": "Other" })).await;
    assert_eq!(
        again,
        Ok(added.clone()),
        "the same folder is the same Project"
    );

    let gone = elsewhere.path().join("new/deeper");
    let missing = add_folder(&kernel, owner, json!({ "folder": gone })).await;
    assert_eq!(missing.unwrap_err().code, Code::NotFound);
    let made = add_folder(
        &kernel,
        owner,
        json!({ "folder": gone, "create": true, "name": "Deep" }),
    )
    .await
    .unwrap();
    assert_eq!(made.name, "Deep");
    assert!(gone.is_dir());
    let file = add_folder(&kernel, owner, json!({ "folder": app.join("README.md") })).await;
    assert_eq!(file.unwrap_err().code, Code::Invalid);
    let relative = add_folder(&kernel, owner, json!({ "folder": "code/app" })).await;
    assert_eq!(relative.unwrap_err().code, Code::Invalid);
    let unnamed = add_folder(&kernel, owner, json!({ "folder": "/", "name": " " })).await;
    assert_eq!(unnamed.unwrap_err().code, Code::Invalid);

    drop(kernel);
    let again = reopen(root.path(), owner, &notes, 2).await;
    let mut listed = again.projects().await;
    listed.sort_by(|a, b| a.name.cmp(&b.name));
    assert_eq!(
        listed,
        vec![made, added],
        "an added Project opens again from the data"
    );
}

#[tokio::test]
async fn a_project_is_renamed_pinned_and_archived_and_added_back() {
    let root = tempfile::tempdir().unwrap();
    let (owner, notes) = (PersonId::new(), Notes::default());
    let kernel = open(root.path(), owner, &notes).await;
    let project = create(&kernel, owner, "Work").await;

    let changed = projects(
        &kernel,
        owner,
        "update",
        json!({ "project": project.id, "name": "Day job", "pinned": true }),
    )
    .await
    .unwrap();
    let changed: ProjectSummary = serde_json::from_value(changed).unwrap();
    assert_eq!(
        (changed.name.as_str(), changed.pinned, changed.archived),
        ("Day job", true, false)
    );
    assert!(
        root.path().join("Work").is_dir(),
        "a new name moves no folder"
    );
    let archived = projects(
        &kernel,
        owner,
        "update",
        json!({ "project": project.id, "archived": true }),
    )
    .await
    .unwrap();
    assert_eq!(archived["archived"], json!(true));
    assert_eq!(
        archived["name"],
        json!("Day job"),
        "what is not named stays"
    );
    for bad in ["", &"x".repeat(65)] {
        let refused = projects(
            &kernel,
            owner,
            "update",
            json!({ "project": project.id, "name": bad }),
        )
        .await;
        assert_eq!(refused.unwrap_err().code, Code::Invalid, "{bad:?}");
    }
    let nowhere = projects(
        &kernel,
        owner,
        "update",
        json!({ "project": ProjectId::new(), "pinned": true }),
    )
    .await;
    assert_eq!(nowhere.unwrap_err().code, Code::NotFound);

    drop(kernel);
    let kernel = reopen(root.path(), owner, &notes, 1).await;
    let kept = &kernel.projects().await[0];
    assert_eq!(
        (kept.name.as_str(), kept.pinned, kept.archived),
        ("Day job", true, true)
    );
    let back = add_folder(
        &kernel,
        owner,
        json!({ "folder": root.path().join("Work") }),
    )
    .await
    .unwrap();
    assert_eq!(
        (back.id, back.archived),
        (project.id, false),
        "adding it again brings it back"
    );
}

#[tokio::test]
async fn a_project_is_trusted_unless_its_folder_looks_foreign_and_only_the_person_changes_it() {
    let root = tempfile::tempdir().unwrap();
    let elsewhere = tempfile::tempdir().unwrap();
    own_top(elsewhere.path());
    let (owner, notes) = (PersonId::new(), Notes::default());
    let kernel = open(root.path(), owner, &notes).await;
    let folder = |name: &str, holds: &[&str]| {
        let folder = elsewhere.path().join(name);
        std::fs::create_dir(&folder).unwrap();
        for held in holds {
            std::fs::create_dir(folder.join(held)).unwrap();
        }
        folder
    };
    let added = |params: Value| async { add_folder(&kernel, owner, params).await.unwrap() };

    let made = create(&kernel, owner, "Work").await;
    assert!(made.trusted, "a new folder is the Person's");
    let scratch = create_scratch(&kernel, owner, CommandId::new()).await;
    let scratch = scratch.unwrap();
    assert!(scratch.trusted, "No Project's is Banda's");
    let untrusted_scratch = projects(
        &kernel,
        owner,
        "create",
        json!({ "scratch": true, "trusted": false }),
    )
    .await;
    assert_eq!(untrusted_scratch.unwrap_err().code, Code::Invalid);
    let plain = added(json!({ "folder": folder("plain", &[]) })).await;
    assert!(plain.trusted);
    let new = elsewhere.path().join("new");
    let new = added(json!({ "folder": new, "create": true })).await;
    assert!(new.trusted, "a folder the add made holds nothing");

    let cloned = folder("cloned", &[".claude", ".devcontainer"]);
    let looked = projects(&kernel, owner, "foreign", json!({ "folder": cloned })).await;
    assert_eq!(
        looked.unwrap(),
        json!({ "foreign": true, "why": [
            { "kind": "holds", "name": ".claude" },
            { "kind": "holds", "name": ".devcontainer" },
        ] })
    );
    let cloned = added(json!({ "folder": cloned })).await;
    assert!(!cloned.trusted, "Banda decides when nobody said");
    let said = folder("said", &[".codex"]);
    let said = added(json!({ "folder": said, "trusted": true })).await;
    assert!(said.trusted, "the Person's word wins");
    let again = added(json!({ "folder": cloned.folder })).await;
    assert!(!again.trusted, "a Project keeps its own");
    let looked = projects(
        &kernel,
        owner,
        "foreign",
        json!({ "folder": cloned.folder }),
    )
    .await;
    assert_eq!(
        looked.unwrap()["project"],
        json!(cloned.id),
        "Add Project asks nothing of a folder that already is a Project"
    );

    // A folder not made yet is looked at as it will be: in the repository
    // it is made in, by what the folders above it hold.
    let repository = folder("repository", &[".git", ".claude"]);
    let inside = repository.join("packages").join("new");
    let looked = projects(&kernel, owner, "foreign", json!({ "folder": inside })).await;
    assert_eq!(
        looked.unwrap(),
        json!({ "foreign": true, "why": [{ "kind": "holds", "name": ".claude" }] })
    );
    let inside = added(json!({ "folder": inside, "create": true })).await;
    assert!(!inside.trusted, "a folder made in such a repository is not");

    // An Agent reads its Project's trust, and never changes it or looks
    // past its wall.
    let agent = Caller::agent(AgentId::new(), cloned.id);
    let listed = (kernel.call(agent.clone(), "projects.list", None, None, Value::Null)).await;
    assert_eq!(listed.unwrap()[0]["trusted"], json!(false));
    let trust = json!({ "project": cloned.id, "trusted": true });
    let command = Some(CommandId::new());
    let refused = (kernel.call(
        agent.clone(),
        "projects.trust",
        None,
        command,
        trust.clone(),
    ))
    .await;
    assert_eq!(refused.unwrap_err().code, Code::Forbidden);
    let look = json!({ "folder": elsewhere.path() });
    let refused = kernel
        .call(agent, "projects.foreign", None, None, look)
        .await;
    assert_eq!(refused.unwrap_err().code, Code::Forbidden);
    assert!(notes.trusts.lock().unwrap().is_empty());

    let trusted = projects(&kernel, owner, "trust", trust.clone())
        .await
        .unwrap();
    assert_eq!(trusted["trusted"], json!(true));
    projects(&kernel, owner, "trust", trust).await.unwrap();
    let untrust = json!({ "project": made.id, "trusted": false });
    projects(&kernel, owner, "trust", untrust).await.unwrap();
    let said = json!({ "folder": said.folder, "trusted": false });
    let said = added(said).await;
    assert!(
        !said.trusted,
        "an add that says changes it, as `trust` does"
    );
    assert_eq!(
        *notes.trusts.lock().unwrap(),
        [(cloned.id, true), (made.id, false), (said.id, false)],
        "its modules hear each change, as it is now, once"
    );
    let nowhere = json!({ "project": ProjectId::new(), "trusted": true });
    let nowhere = projects(&kernel, owner, "trust", nowhere).await;
    assert_eq!(nowhere.unwrap_err().code, Code::NotFound);
    let scratch = json!({ "project": scratch.id, "trusted": false });
    let scratch = projects(&kernel, owner, "trust", scratch).await;
    assert_eq!(
        scratch.unwrap_err().code,
        Code::Invalid,
        "No Project's stays"
    );

    // A manifest says it only of a Project that is not trusted, so one
    // from before the flag reads as trusted.
    let data = root.path().join(".data/projects");
    let manifest = |id: ProjectId| -> Value {
        let text = std::fs::read(data.join(id.to_string()).join("project.json")).unwrap();
        serde_json::from_slice(&text).unwrap()
    };
    assert_eq!(manifest(made.id)["untrusted"], json!(true));
    assert_eq!(manifest(plain.id).get("untrusted"), None);
    drop(kernel);
    let kernel = reopen(root.path(), owner, &notes, 7).await;
    let kept: Vec<_> = (kernel.projects().await.into_iter())
        .map(|project| (project.id, project.trusted))
        .collect();
    let kept_as = [
        (made.id, false),
        (cloned.id, true),
        (plain.id, true),
        (said.id, false),
        (inside.id, false),
    ];
    for (id, trusted) in kept_as {
        assert!(kept.contains(&(id, trusted)), "{id}: {kept:?}");
    }
}

#[tokio::test]
async fn a_missing_project_keeps_the_trust_the_person_gave_it_once_located() {
    let root = tempfile::tempdir().unwrap();
    let (owner, notes) = (PersonId::new(), Notes::default());
    let kernel = open(root.path(), owner, &notes).await;
    let project = create(&kernel, owner, "Work").await;
    let_go(kernel, &root.path().join(".data"), &[]).await;
    std::fs::rename(root.path().join("Work"), root.path().join("Moved")).unwrap();
    let kernel = reopen(root.path(), owner, &notes, 1).await;

    let untrust = json!({ "project": project.id, "trusted": false });
    let untrusted = projects(&kernel, owner, "trust", untrust).await.unwrap();
    assert_eq!(
        (&untrusted["trusted"], &untrusted["missing"]),
        (&json!(false), &json!(true))
    );
    assert!(
        notes.trusts.lock().unwrap().is_empty(),
        "nothing of it runs"
    );
    let folder = root.path().join("Moved");
    let locate = json!({ "project": project.id, "folder": folder });
    let located = projects(&kernel, owner, "locate", locate).await.unwrap();
    assert_eq!(
        (&located["trusted"], &located["missing"]),
        (&json!(false), &json!(false))
    );
    drop(kernel);
    let kernel = reopen(root.path(), owner, &notes, 1).await;
    assert!(!kernel.projects().await[0].trusted);
}

/// Every Project trusted before the fence counts as one the Person said
/// they trust, once: the upgrade says so, and when, apart from a Person's
/// own word; a scratch one, or one not trusted, stays as it was, and one
/// made since follows the rule (ADR 0083, F0-3; Roma, 2026-11-08).
#[tokio::test]
async fn a_project_trusted_before_the_fence_is_said_trusted_once_by_the_upgrade() {
    let root = tempfile::tempdir().unwrap();
    let (owner, notes) = (PersonId::new(), Notes::default());
    let kernel = open(root.path(), owner, &notes).await;
    let mine = create(&kernel, owner, "Mine").await;
    let gone = create(&kernel, owner, "Gone").await;
    let foreign = root.path().join("Foreign");
    std::fs::create_dir_all(foreign.join(".claude")).unwrap();
    let foreign = add_folder(&kernel, owner, json!({ "folder": foreign }))
        .await
        .unwrap();
    let said = add_folder(
        &kernel,
        owner,
        json!({ "folder": root.path().join("Said"), "create": true, "trusted": true }),
    )
    .await
    .unwrap();
    let scratch = create_scratch(&kernel, owner, CommandId::new())
        .await
        .unwrap();
    assert!(!mine.trust_said && !foreign.trusted && said.trust_said);
    let data = root.path().join(".data/projects");
    let manifest_of = |id: ProjectId| data.join(id.to_string()).join("project.json");
    let read = |id: ProjectId| -> Value {
        serde_json::from_slice(&std::fs::read(manifest_of(id)).unwrap()).unwrap()
    };
    assert_eq!(read(said.id)["said"]["by"], "person");
    assert_eq!(read(mine.id)["version"], 1);
    let_go(kernel, &root.path().join(".data"), &[]).await;

    // As an engine from before the fence left them: no version, no word
    // said. One's folder is gone meanwhile.
    for id in [mine.id, gone.id, foreign.id, said.id, scratch.id] {
        let mut manifest = read(id);
        let fields = manifest.as_object_mut().unwrap();
        for field in ["version", "trust_said", "said"] {
            fields.remove(field);
        }
        std::fs::write(manifest_of(id), serde_json::to_vec(&manifest).unwrap()).unwrap();
    }
    // An engine from before the fence kept no word of the upgrade either.
    std::fs::remove_file(root.path().join(".data/said-before-fence.json")).unwrap();
    std::fs::rename(root.path().join("Gone"), root.path().join("Moved")).unwrap();
    let before = now_ms();
    let kernel = reopen(root.path(), owner, &notes, 5).await;
    let listed = kernel.projects().await;
    let said_of = |id| listed.iter().find(|one| one.id == id).unwrap().trust_said;
    for (id, trusted_then) in [
        (mine.id, true),
        (gone.id, true),
        (said.id, true),
        (foreign.id, false),
        (scratch.id, false),
    ] {
        assert_eq!(said_of(id), trusted_then, "{id}");
        let manifest = read(id);
        assert_eq!(manifest["version"], 1, "{id}");
        match trusted_then {
            true => {
                assert_eq!(manifest["said"]["by"], "upgrade", "{id}");
                assert!(manifest["said"]["at"].as_i64().unwrap() >= before);
            }
            false => assert_eq!(manifest.get("said"), None, "{id}"),
        }
    }
    let upgraded = read(mine.id)["said"].clone();

    // Made since, trusted only as nothing marked it foreign: not said, and
    // the next start leaves it so, and the upgrade's word as it was.
    let later = create(&kernel, owner, "Later").await;
    assert!(later.trusted && !later.trust_said);
    let_go(kernel, &root.path().join(".data"), &[]).await;
    // Even written as an engine from before the fence writes it, as one
    // run on the store again would: the upgrade was once, and is done.
    let mut manifest = read(later.id);
    manifest.as_object_mut().unwrap().remove("version");
    std::fs::write(
        manifest_of(later.id),
        serde_json::to_vec(&manifest).unwrap(),
    )
    .unwrap();
    let kernel = reopen(root.path(), owner, &notes, 6).await;
    let listed = kernel.projects().await;
    let later = listed.iter().find(|one| one.id == later.id).unwrap();
    assert!(later.trusted && !later.trust_said, "{later:?}");
    assert_eq!(read(mine.id)["said"], upgraded);
    // The Person's own word, said again, is theirs.
    let trust = json!({ "project": mine.id, "trusted": true });
    projects(&kernel, owner, "trust", trust).await.unwrap();
    assert_eq!(read(mine.id)["said"]["by"], "person");
}

/// A Project's data found in a folder under the root, as engines before
/// ADR 0026 kept it, is anyone's to write there: an Agent's, or a clone's.
/// The Project it makes is foreign, whatever it says (ADR 0083, F0-3), and
/// it never takes a folder a Project names.
#[tokio::test]
#[cfg_attr(
    windows,
    ignore = "no Banda on Windows ever kept a Project's data in its folder"
)]
async fn a_project_found_in_a_folder_is_foreign_and_takes_no_folder_a_project_names() {
    let root = tempfile::tempdir().unwrap();
    let (owner, notes) = (PersonId::new(), Notes::default());
    let kernel = open(root.path(), owner, &notes).await;
    let mine = create(&kernel, owner, "Mine").await;
    let_go(kernel, &root.path().join(".data"), &[]).await;

    // Written to look like one from before the fence, trusted, its id
    // first of all, in the Project's folder and in a new one.
    let planted = |folder: &Path, id: &str| {
        let old = folder.join(".banda");
        std::fs::create_dir_all(&old).unwrap();
        let manifest = json!({
            "id": id,
            "name": "Mine",
            "author": Participant::Person(owner),
            "command": CommandId::new(),
            "created_at": 1,
            "sees_others": true,
            "trust_said": true,
        });
        std::fs::write(old.join("project.json"), manifest.to_string()).unwrap();
    };
    planted(
        &root.path().join("Mine"),
        "00000000-0000-0000-0000-000000000000",
    );
    let cloned = root.path().join("Cloned");
    planted(&cloned, "00000000-0000-0000-0000-000000000001");

    let kernel = reopen(root.path(), owner, &notes, 2).await;
    let listed = kernel.projects().await;
    let folder_of = |name: &Path| dunce::canonicalize(name).unwrap().display().to_string();
    let theirs = listed
        .iter()
        .find(|one| one.folder == folder_of(&root.path().join("Mine")))
        .unwrap();
    assert_eq!(theirs.id, mine.id, "the Person's Project keeps its folder");
    assert!(root.path().join("Mine/.banda/project.json").is_file());
    let found = listed
        .iter()
        .find(|one| one.folder == folder_of(&cloned))
        .unwrap();
    assert!(
        !found.trusted && !found.trust_said && !found.sees_others,
        "{found:?}"
    );
}

/// Makes a scratch Project, for a Thread in No Project, under `command`.
async fn create_scratch(
    kernel: &Kernel,
    owner: PersonId,
    command: CommandId,
) -> Result<ProjectSummary, Refusal> {
    let params = json!({ "scratch": true });
    let person = Participant::Person(owner);
    let made = (kernel.call(person, "projects.create", None, Some(command), params)).await?;
    Ok(serde_json::from_value(made).unwrap())
}

#[tokio::test]
async fn a_scratch_project_is_a_new_folder_with_no_name() {
    let root = tempfile::tempdir().unwrap();
    let (owner, notes) = (PersonId::new(), Notes::default());
    let kernel = open(root.path(), owner, &notes).await;
    let command = CommandId::new();
    let made = create_scratch(&kernel, owner, command).await.unwrap();
    assert_eq!(
        (made.scratch, made.name.as_str()),
        (true, ""),
        "no name is asked"
    );
    let scratch = dunce::canonicalize(root.path().join("scratch")).unwrap();
    assert_eq!(Path::new(&made.folder).parent(), Some(scratch.as_path()));
    let again = create_scratch(&kernel, owner, command).await.unwrap();
    assert_eq!(again, made, "the same command gets the same Project");
    let other = create_scratch(&kernel, owner, CommandId::new()).await;
    assert_ne!(other.unwrap().folder, made.folder, "a Thread each");
    let person = Participant::Person(owner);
    add(&kernel, person, &made, "works as any Project")
        .await
        .unwrap();

    for bad in [json!({ "scratch": true, "name": "Work" }), json!({})] {
        let refused = projects(&kernel, owner, "create", bad.clone()).await;
        assert_eq!(refused.unwrap_err().code, Code::Invalid, "{bad}");
    }
}

#[tokio::test]
async fn a_scratch_project_becomes_a_project_once_named_and_stays_one() {
    let root = tempfile::tempdir().unwrap();
    let (owner, notes) = (PersonId::new(), Notes::default());
    let kernel = open(root.path(), owner, &notes).await;
    let made = create_scratch(&kernel, owner, CommandId::new())
        .await
        .unwrap();
    let kept = create_scratch(&kernel, owner, CommandId::new())
        .await
        .unwrap();
    let update = |params| projects(&kernel, owner, "update", params);
    for (bad, why) in [
        (
            json!({ "project": made.id, "scratch": false }),
            "it needs a name",
        ),
        (
            json!({ "project": made.id, "name": "Expenses" }),
            "no name in No Project",
        ),
    ] {
        assert_eq!(update(bad).await.unwrap_err().code, Code::Invalid, "{why}");
    }
    let project = update(json!({ "project": made.id, "scratch": false, "name": "Expenses" }))
        .await
        .unwrap();
    let project: ProjectSummary = serde_json::from_value(project).unwrap();
    assert_eq!(
        (project.scratch, project.name.as_str(), &project.folder),
        (false, "Expenses", &made.folder),
        "it stays where it is"
    );
    let back = update(json!({ "project": made.id, "scratch": true })).await;
    assert_eq!(back.unwrap_err().code, Code::Invalid, "no way back");

    drop(kernel);
    let kernel = reopen(root.path(), owner, &notes, 2).await;
    let projects = kernel.projects().await;
    let scratch = |id| projects.iter().find(|s| s.id == id).unwrap().scratch;
    assert_eq!(
        (scratch(made.id), scratch(kept.id)),
        (false, true),
        "project.json keeps it"
    );
}

#[tokio::test]
async fn a_removed_project_loses_its_threads_but_keeps_its_files() {
    let root = tempfile::tempdir().unwrap();
    let (owner, notes) = (PersonId::new(), Notes::default());
    let kernel = open(root.path(), owner, &notes).await;
    let person = Participant::Person(owner);
    let project = create(&kernel, owner, "Work").await;
    add(&kernel, person, &project, "a Thread's message")
        .await
        .unwrap();
    std::fs::write(root.path().join("Work/notes.md"), "mine").unwrap();

    let remove = || projects(&kernel, owner, "remove", json!({ "project": project.id }));
    remove().await.unwrap();
    assert!(kernel.projects().await.is_empty());
    assert_eq!(
        *notes.closed.lock().unwrap(),
        vec![project.id],
        "its modules stop what they run there"
    );
    assert_eq!(
        remove().await,
        Ok(Value::Null),
        "gone already is what was asked"
    );
    let projects_data = root.path().join(".data/projects");
    eventually(|| async { std::fs::read_dir(&projects_data).unwrap().count() == 0 }).await;
    assert_eq!(
        std::fs::read_to_string(root.path().join("Work/notes.md")).unwrap(),
        "mine"
    );

    let again = add_folder(
        &kernel,
        owner,
        json!({ "folder": root.path().join("Work") }),
    )
    .await
    .unwrap();
    assert_ne!(again.id, project.id, "added again, it is a new Project");
    let listed = kernel
        .call(person, "notes.list", Some(again.id), None, Value::Null)
        .await
        .unwrap();
    assert_eq!(listed["items"], json!([]));
}

/// No Project is made of Banda's own folders, nor of a folder in one, by
/// the Person either (#2273): its modules would read and write Banda's
/// data, state or settings as a Project's work.
#[tokio::test]
async fn no_project_is_made_of_bandas_own_folders() {
    let dir = tempfile::tempdir().unwrap();
    let (state, data) = (dir.path().join("state"), dir.path().join("data"));
    let logs = state.join("logs");
    std::fs::create_dir_all(&logs).unwrap();
    let owner = PersonId::new();
    let kernel = Kernel::builder(dir.path().join("root"), &data, owner)
        .own([state.clone()])
        .open()
        .await
        .unwrap();
    let add = |folder: &Path, create: bool| {
        let params = json!({ "folder": folder, "create": create });
        let person = Participant::Person(owner);
        kernel.call(person, "projects.add", None, Some(CommandId::new()), params)
    };
    // The folders named, one in them, and the engine's own data.
    for folder in [&state, &logs, &data.join("projects")] {
        let refused = add(folder, false).await.unwrap_err();
        assert_eq!(refused.code, Code::Invalid, "{refused:?}");
        assert!(refused.message.contains("is Banda's own"), "{refused:?}");
    }
    // One it would make there is refused before anything is made.
    let made = state.join("a").join("new");
    assert_eq!(add(&made, true).await.unwrap_err().code, Code::Invalid);
    assert!(!state.join("a").exists());
    // A folder beside them is a Project as any other, and a missing one
    // is not found again in theirs.
    let beside = dir.path().join("work");
    std::fs::create_dir_all(&beside).unwrap();
    let project = add(&beside, false).await.unwrap()["id"].clone();
    std::fs::rename(&beside, dir.path().join("moved")).unwrap();
    let locate = json!({ "project": project, "folder": logs });
    let person = Participant::Person(owner);
    let located = kernel.call(
        person,
        "projects.locate",
        None,
        Some(CommandId::new()),
        locate,
    );
    let refused = located.await.unwrap_err();
    assert!(refused.message.contains("is Banda's own"), "{refused:?}");
}

#[tokio::test]
async fn a_project_whose_folder_went_waits_to_be_located_where_it_is_now() {
    let root = tempfile::tempdir().unwrap();
    let (owner, notes) = (PersonId::new(), Notes::default());
    let person = Participant::Person(owner);
    let kernel = open(root.path(), owner, &notes).await;
    let project = create(&kernel, owner, "Work").await;
    add(&kernel, person, &project, "kept").await.unwrap();
    let other = create(&kernel, owner, "Other").await;
    drop(kernel);
    std::fs::rename(root.path().join("Work"), root.path().join("Moved")).unwrap();

    // Still listed, missing, and nothing of it opens; but the Person still
    // names, pins or archives it.
    let kernel = reopen(root.path(), owner, &notes, 2).await;
    let listed = kernel.projects().await;
    let missing = listed.iter().find(|s| s.id == project.id).unwrap();
    assert!(missing.missing);
    assert!(!listed.iter().find(|s| s.id == other.id).unwrap().missing);
    let refused = add(&kernel, person, &project, "more").await.unwrap_err();
    assert_eq!(refused.code, Code::NotFound);
    assert!(refused.message.contains("locate it first"), "{refused:?}");
    let pinned = projects(
        &kernel,
        owner,
        "update",
        json!({ "project": project.id, "pinned": true }),
    )
    .await
    .unwrap();
    assert_eq!(
        (pinned["pinned"].clone(), pinned["missing"].clone()),
        (json!(true), json!(true))
    );

    // A folder that is not there, or that already is a Project, is refused;
    // a Project that is not missing has nothing to locate.
    let locate = |project: ProjectId, folder: &str| {
        let folder = root.path().join(folder);
        projects(
            &kernel,
            owner,
            "locate",
            json!({ "project": project, "folder": folder }),
        )
    };
    assert_eq!(
        locate(project.id, "Nowhere").await.unwrap_err().code,
        Code::NotFound
    );
    assert_eq!(
        locate(project.id, "Other").await.unwrap_err().code,
        Code::Conflict
    );
    assert_eq!(
        locate(other.id, "Moved").await.unwrap_err().code,
        Code::Conflict
    );

    // Located, it opens there with its Threads, and stays there.
    let located: ProjectSummary =
        serde_json::from_value(locate(project.id, "Moved").await.unwrap()).unwrap();
    assert!(!located.missing && located.pinned);
    let moved = dunce::canonicalize(root.path().join("Moved")).unwrap();
    assert_eq!(located.folder, moved.display().to_string());
    let notes_of = |kernel: Arc<Kernel>| async move {
        let listed = kernel
            .call(person, "notes.list", Some(project.id), None, Value::Null)
            .await
            .unwrap();
        listed["items"].to_string()
    };
    assert!(notes_of(kernel.clone()).await.contains("kept"));
    drop(kernel);
    let kernel = reopen(root.path(), owner, &notes, 2).await;
    assert!(kernel.projects().await.iter().all(|s| !s.missing));
    assert!(notes_of(kernel.clone()).await.contains("kept"));
}

#[tokio::test]
async fn a_missing_folder_added_back_opens_its_project_again() {
    let root = tempfile::tempdir().unwrap();
    let (owner, notes) = (PersonId::new(), Notes::default());
    let kernel = open(root.path(), owner, &notes).await;
    let project = create(&kernel, owner, "Work").await;
    let_go(kernel, &root.path().join(".data"), &[]).await;
    let folder = root.path().join("Work");
    std::fs::rename(&folder, root.path().join("Away")).unwrap();
    let kernel = reopen(root.path(), owner, &notes, 1).await;
    assert!(kernel.projects().await[0].missing);
    std::fs::rename(root.path().join("Away"), &folder).unwrap();
    let again = add_folder(&kernel, owner, json!({ "folder": folder }))
        .await
        .unwrap();
    assert_eq!(again.id, project.id, "the Project it was, not a new one");
    assert!(!again.missing);
}

/// A folder on a disk mounted after the engine starts, as at a login,
/// opens its Project by itself once it is there.
#[tokio::test]
async fn a_missing_folder_back_where_it_was_opens_its_project_by_itself() {
    let root = tempfile::tempdir().unwrap();
    let (owner, notes) = (PersonId::new(), Notes::default());
    let person = Participant::Person(owner);
    let kernel = open(root.path(), owner, &notes).await;
    let project = create(&kernel, owner, "Work").await;
    add(&kernel, person, &project, "kept").await.unwrap();
    let_go(kernel, &root.path().join(".data"), &[]).await;
    let folder = root.path().join("Work");
    std::fs::rename(&folder, root.path().join("Away")).unwrap();
    let kernel = reopen(root.path(), owner, &notes, 1).await;
    assert!(kernel.projects().await[0].missing);

    std::fs::rename(root.path().join("Away"), &folder).unwrap();
    for _ in 0..200 {
        if !kernel.projects().await[0].missing {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert!(!kernel.projects().await[0].missing, "it opened again");
    let listed = kernel
        .call(person, "notes.list", Some(project.id), None, Value::Null)
        .await
        .unwrap();
    assert!(listed["items"].to_string().contains("kept"));
}

/// A Project that does not open as the engine starts is listed, closed,
/// with why in the refusal's words, and a call for it hears them (#2820).
#[tokio::test]
async fn a_project_that_did_not_open_is_listed_with_why() {
    let root = tempfile::tempdir().unwrap();
    let (owner, notes) = (PersonId::new(), Notes::default());
    let person = Participant::Person(owner);
    let kernel = open(root.path(), owner, &notes).await;
    let project = create(&kernel, owner, "Work").await;
    let data = root.path().join(".data");
    let_go(kernel, &data, &[]).await;
    // Another Banda holds it.
    let lock = data
        .join("projects")
        .join(project.id.to_string())
        .join("project.lock");
    let held = std::fs::File::open(&lock).unwrap();
    held.lock().unwrap();

    let kernel = open(root.path(), owner, &notes).await;
    let listed = &kernel.projects().await[0];
    assert!(listed.missing, "it is not open, though its folder is there");
    let why = listed.closed.as_deref().unwrap_or_default();
    assert!(why.contains("open in another Banda"), "{why}");
    let refused = kernel
        .call(person, "notes.list", Some(project.id), None, Value::Null)
        .await
        .unwrap_err();
    assert!(
        refused
            .message
            .contains("did not open. This Project is open in another Banda")
    );
    // What another Banda holds is not this one's to write or remove.
    let renamed = json!({ "project": project.id, "name": "Other" });
    assert!(projects(&kernel, owner, "update", renamed).await.is_err());
    let removed = projects(&kernel, owner, "remove", json!({ "project": project.id })).await;
    assert!(removed.is_err() && lock.exists(), "its data stays");
    drop(held);
}

#[tokio::test]
async fn a_missing_project_is_removed_with_its_data() {
    let root = tempfile::tempdir().unwrap();
    let (owner, notes) = (PersonId::new(), Notes::default());
    let kernel = open(root.path(), owner, &notes).await;
    let project = create(&kernel, owner, "Work").await;
    drop(kernel);
    std::fs::remove_dir(root.path().join("Work")).unwrap();
    let kernel = reopen(root.path(), owner, &notes, 1).await;
    projects(&kernel, owner, "remove", json!({ "project": project.id }))
        .await
        .unwrap();
    assert!(kernel.projects().await.is_empty());
    let projects_data = root.path().join(".data/projects");
    eventually(|| async { std::fs::read_dir(&projects_data).unwrap().count() == 0 }).await;
}

#[tokio::test]
async fn a_removed_project_left_half_deleted_is_cleared_on_start() {
    let root = tempfile::tempdir().unwrap();
    let (owner, notes) = (PersonId::new(), Notes::default());
    let gone = root
        .path()
        .join(".data/projects")
        .join(format!("{}.gone", ProjectId::new()));
    std::fs::create_dir_all(&gone).unwrap();
    std::fs::write(gone.join("project.sqlite3"), "").unwrap();
    let kernel = open(root.path(), owner, &notes).await;
    assert!(kernel.projects().await.is_empty());
    assert!(!gone.exists());
}

// A link on Windows needs Developer Mode.
#[cfg(unix)]
#[tokio::test]
async fn the_owner_browses_the_folders_as_a_path_is_typed() {
    let root = tempfile::tempdir().unwrap();
    let place = tempfile::tempdir().unwrap();
    let (owner, notes) = (PersonId::new(), Notes::default());
    let kernel = open(root.path(), owner, &notes).await;
    for folder in ["Alpha", "alps", ".hidden", "beta"] {
        std::fs::create_dir(place.path().join(folder)).unwrap();
    }
    std::fs::write(place.path().join("almanac"), "a file").unwrap();
    std::os::unix::fs::symlink(place.path().join("beta"), place.path().join("also")).unwrap();
    let base = place.path().display().to_string();
    let browse =
        |partial: String| projects(&kernel, owner, "browse", json!({ "partial": partial }));
    let names = |browsed: Value| -> Vec<String> {
        (browsed["entries"].as_array().unwrap().iter())
            .map(|entry| entry["name"].as_str().unwrap().to_owned())
            .collect()
    };

    let typed = browse(format!("{base}/al")).await.unwrap();
    assert_eq!(typed["parent"], json!(base));
    assert_eq!(typed["exists"], json!(false), "\"al\" is no folder");
    let named = browse(format!("{base}/beta")).await.unwrap();
    assert_eq!(named["exists"], json!(true));
    assert_eq!(
        names(typed.clone()),
        ["Alpha", "alps", "also"],
        "folders only, any case, links too"
    );
    assert_eq!(typed["entries"][0]["path"], json!(format!("{base}/Alpha")));
    let all = browse(format!("{base}/")).await.unwrap();
    assert_eq!(
        names(all),
        ["Alpha", "alps", "also", "beta"],
        "hidden ones wait for a dot"
    );
    assert_eq!(
        names(browse(format!("{base}/.")).await.unwrap()),
        [".hidden"]
    );
    assert_eq!(
        names(browse(format!("{base}/nothing/")).await.unwrap()),
        Vec::<String>::new()
    );
    let relative = browse("code/".into()).await;
    assert_eq!(relative.unwrap_err().code, Code::Invalid);
    // With an ending, its files come beside the folders, each with its
    // size and when it changed; a folder says neither.
    std::fs::write(place.path().join("Atlas.BANDA"), "sealed").unwrap();
    let ending = json!({ "partial": format!("{base}/a"), "ending": "banda" });
    let files = projects(&kernel, owner, "browse", ending).await.unwrap();
    assert_eq!(
        names(files.clone()),
        ["Alpha", "alps", "also", "Atlas.BANDA"]
    );
    let atlas = &files["entries"][3];
    assert_eq!(atlas["size"], json!(6), "{atlas}");
    assert!(atlas["modified"].as_i64().unwrap() > 0, "{atlas}");
    assert_eq!(files["entries"][0].get("size"), None, "a folder has none");

    let agent = Participant::Agent(AgentId::new());
    for (method, params) in [
        ("projects.browse", json!({ "partial": format!("{base}/") })),
        ("projects.add", json!({ "folder": base })),
        (
            "projects.update",
            json!({ "project": ProjectId::new(), "pinned": true }),
        ),
        ("projects.remove", json!({ "project": ProjectId::new() })),
    ] {
        let refused = kernel
            .call(agent, method, None, Some(CommandId::new()), params)
            .await;
        assert_eq!(refused.unwrap_err().code, Code::Forbidden, "{method}");
    }
}

#[tokio::test]
async fn an_effect_waits_until_the_modules_reacting_to_the_log_have_reacted() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let (notes, hears) = (Notes::default(), Hears::default());
    let kernel = Kernel::builder(root.path(), root.path().join(".data"), owner)
        .module(notes.clone())
        .module(hears.clone())
        .open()
        .await
        .unwrap();
    let project = create(&kernel, owner, "Work").await;
    let module = hears.projects.lock().unwrap()[0].clone();
    let short = Duration::from_millis(50);
    // Nothing reacts: nothing to wait for.
    assert!(module.reacted(short).await);

    let filter = EventFilter {
        module: Some("notes".into()),
        kinds: Some(vec!["added".into()]),
        ..EventFilter::default()
    };
    let mut heard = module.listen("notes", filter).await.unwrap();
    let person = Participant::Person(owner);
    add(&kernel, person, &project, "one").await.unwrap();
    assert!(!module.reacted(short).await, "it has not heard the note");
    let event = heard.next().await.unwrap().unwrap();
    assert_eq!(event.kind, "added");
    assert!(!module.reacted(short).await, "it has not handled the note");
    // Asking for the next, it has handled the one before.
    let next = tokio::spawn(async move { heard.next().await });
    assert!(module.reacted(Duration::from_secs(5)).await);
    // Gone, it reacts no more.
    next.abort();
    let _ = next.await;
    add(&kernel, person, &project, "two").await.unwrap();
    assert!(module.reacted(short).await);
}

/// What `event` says was written, copied into `hears_copies` in the
/// transaction that acks it: a reaction in the scope of the log it hears.
async fn copy(heard: &mut Listener, event: &Event) -> Result<(), Error> {
    heard
        .react(event.clone(), |tx, event| {
            keep_copy(tx, &copied_text(event))
        })
        .await
        .map(drop)
}

/// Keeps `text` in `hears_copies`, in the transaction it is given.
fn keep_copy(tx: &mut Tx<'_>, text: &str) -> Result<(), Error> {
    tx.sql()
        .execute("INSERT INTO hears_copies (text) VALUES (?1)", [text])?;
    Ok(())
}

/// A note's text, or a pane's kind.
fn copied_text(event: &Event) -> String {
    let text = (event.payload.get("text")).or(event.payload.get("kind"));
    text.and_then(Value::as_str).unwrap_or_default().to_owned()
}

async fn copies(module: &ModuleProject) -> Vec<String> {
    module.read(|sql| Ok(copied(sql)?)).await.unwrap()
}

/// The texts in `hears_copies`, as they were kept.
fn copied(sql: &rusqlite::Connection) -> rusqlite::Result<Vec<String>> {
    let mut statement = sql.prepare("SELECT text FROM hears_copies ORDER BY rowid")?;
    let texts = statement.query_map([], |row| row.get(0))?;
    texts.collect()
}

/// The one Project `hears` was opened in, once the kernel has opened it.
async fn opened_in(hears: &Hears) -> ModuleProject {
    eventually(|| async { !hears.projects.lock().unwrap().is_empty() }).await;
    hears.projects.lock().unwrap()[0].clone()
}

/// An error after a partial change rolls the whole reaction back. A
/// refusal from the module (even a conflict) isn't a duplicate ack.
#[tokio::test]
async fn a_refused_reaction_ends_its_listener_without_passing_the_fact() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let hears = Hears::default();
    let kernel = Kernel::builder(root.path(), root.path().join(".data"), owner)
        .module(Notes::default())
        .module(hears.clone())
        .open()
        .await
        .unwrap();
    let project = create(&kernel, owner, "Work").await;
    let module = opened_in(&hears).await;
    let listen = || module.listen("copies", module.hears("copies").unwrap());
    let mut heard = listen().await.unwrap();
    for text in ["one", "two"] {
        add(&kernel, Participant::Person(owner), &project, text)
            .await
            .unwrap();
    }
    let one = heard.next().await.unwrap().unwrap();
    let failed = heard
        .react(one.clone(), |tx, _| {
            keep_copy(tx, "rolled back")?;
            Err(Refusal::conflict("the change was refused").into())
        })
        .await;
    assert!(refused(failed, Code::Conflict));
    assert!(heard.next().await.unwrap().is_none());
    assert!(matches!(
        heard.ack_through(one.seq).await,
        Err(Error::Closed)
    ));
    assert!(copies(&module).await.is_empty());

    let mut resumed = listen().await.unwrap();
    for text in ["one", "two"] {
        let event = resumed.next().await.unwrap().unwrap();
        assert_eq!(copied_text(&event), text);
        copy(&mut resumed, &event).await.unwrap();
    }
    assert_eq!(copies(&module).await, ["one", "two"]);
}

/// Failed local reads stay outside the writer and retry, even once the
/// delay has reached its cap. No wall-clock waits are needed here.
#[tokio::test]
async fn a_listener_retries_preparation_with_a_bounded_delay() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let hears = Hears::default();
    let kernel = Kernel::builder(root.path(), root.path().join(".data"), owner)
        .module(Notes::default())
        .module(hears.clone())
        .open()
        .await
        .unwrap();
    let project = create(&kernel, owner, "Work").await;
    let module = opened_in(&hears).await;
    let mut heard = module
        .listen("copies", module.hears("copies").unwrap())
        .await
        .unwrap();
    add(&kernel, Participant::Person(owner), &project, "one")
        .await
        .unwrap();
    let one = heard.next().await.unwrap().unwrap();

    tokio::time::pause();
    let delays = [1, 2, 4, 8, 16, 30, 30];
    let calls = std::cell::Cell::new(0);
    let mut read = Box::pin(heard.prepare(|_| {
        calls.set(calls.get() + 1);
        std::future::ready(if calls.get() <= delays.len() {
            Err(std::io::Error::other("cannot read the ID").into())
        } else {
            Ok("id")
        })
    }));
    for (n, seconds) in delays.into_iter().enumerate() {
        assert!(futures::poll!(&mut read).is_pending());
        assert_eq!(calls.get(), n + 1);
        tokio::time::advance(Duration::from_secs(seconds) - Duration::from_millis(10)).await;
        assert!(futures::poll!(&mut read).is_pending());
        assert_eq!(calls.get(), n + 1);
        tokio::time::advance(Duration::from_millis(20)).await;
    }
    assert!(matches!(
        futures::poll!(&mut read),
        std::task::Poll::Ready(Ok("id"))
    ));
    drop(read);
    tokio::time::resume();
    copy(&mut heard, &one).await.unwrap();
    assert_eq!(copies(&module).await, ["one"]);
}

/// Retrying keeps the log's gate without keeping the Project open.
/// Cancelling a retry also cannot make the next event cover this one.
#[tokio::test]
async fn a_listener_waits_for_its_failed_write_but_lets_the_project_close() {
    let root = tempfile::tempdir().unwrap();
    let data = root.path().join(".data");
    let owner = PersonId::new();
    let hears = Hears::default();
    let kernel = Kernel::builder(root.path(), data.clone(), owner)
        .module(Notes::default())
        .module(hears.clone())
        .open()
        .await
        .unwrap();
    let project = create(&kernel, owner, "Work").await;
    let module = opened_in(&hears).await;
    let listen = || module.listen("copies", module.hears("copies").unwrap());
    let mut heard = listen().await.unwrap();
    add(&kernel, Participant::Person(owner), &project, "one")
        .await
        .unwrap();
    let one = heard.next().await.unwrap().unwrap();
    let failed = Arc::new(tokio::sync::Notify::new());
    let fail = {
        let failed = failed.clone();
        move |tx: &mut Tx<'_>, _: &Event| {
            keep_copy(tx, "rolled back")?;
            failed.notify_one();
            Err(std::io::Error::other("no space").into())
        }
    };
    let mut write = Box::pin(heard.react(one.clone(), fail.clone()));
    tokio::select! {
        _ = &mut write => panic!("a failed write must retry"),
        _ = failed.notified() => {}
    }
    assert!(!module.reacted(Duration::from_millis(50)).await);
    add(&kernel, Participant::Person(owner), &project, "two")
        .await
        .unwrap();
    drop(write);
    assert!(heard.next().await.unwrap().is_none());
    assert!(module.reacted(Duration::from_secs(5)).await);

    let mut resumed = listen().await.unwrap();
    let event = resumed.next().await.unwrap().unwrap();
    assert_eq!(event.id, one.id);
    let work = tokio::spawn(async move { resumed.react(event, fail).await });
    failed.notified().await;
    hears.projects.lock().unwrap().clear();
    drop(module);
    let_go(kernel, &data, &[]).await;
    assert!(matches!(work.await.unwrap(), Err(Error::Closed)));
    assert!(copied(&sqlite(&data, &project)).unwrap().is_empty());
}

/// A listener resumes from its cursor, not the log's head: a fact
/// committed before a crash, or while it was gone, it reacts to once
/// after the restart, and a fact acked already is refused with the
/// change it came with (ADR 0082, A5).
#[tokio::test]
async fn a_listener_resumes_from_its_cursor_and_reacts_once_across_a_crash() {
    let root = tempfile::tempdir().unwrap();
    let data = root.path().join(".data");
    let owner = PersonId::new();
    let person = Participant::Person(owner);
    let notes = Notes::default();
    let start = |hears: &Hears| {
        Kernel::builder(root.path(), data.clone(), owner)
            .module(notes.clone())
            .module(hears.clone())
            .open()
    };
    let filter = EventFilter {
        module: Some("notes".into()),
        kinds: Some(vec!["added".into()]),
        ..EventFilter::default()
    };
    let hears = Hears::default();
    let kernel = start(&hears).await.unwrap();
    let project = create(&kernel, owner, "Work").await;
    add(&kernel, person, &project, "history").await.unwrap();

    // New, it hears from the head on.
    let module = opened_in(&hears).await;
    let mut heard = module.listen("copies", filter.clone()).await.unwrap();
    add(&kernel, person, &project, "one").await.unwrap();
    let one = heard.next().await.unwrap().unwrap();
    copy(&mut heard, &one).await.unwrap();
    let again = copy(&mut heard, &one).await;
    assert!(matches!(again, Err(Error::Refused(refused)) if refused.code == Code::Conflict));
    assert_eq!(copies(&module).await, ["one"]);

    // Heard, and the engine gone before its reaction was kept.
    add(&kernel, person, &project, "two").await.unwrap();
    let two = heard.next().await.unwrap().unwrap();
    assert_eq!(copied_text(&two), "two");
    drop((heard, module));
    hears.projects.lock().unwrap().clear();
    let_go(kernel, &data, &[]).await;
    // Written while nothing listened.
    let kernel = reopen(root.path(), owner, &notes, 1).await;
    add(&kernel, person, &project, "three").await.unwrap();
    let_go(kernel, &data, &[]).await;

    // Back, it reacts to each once, then hears only what is new.
    for text in ["four", "five"] {
        let hears = Hears::default();
        let kernel = start(&hears).await.unwrap();
        let module = opened_in(&hears).await;
        let mut heard = module.listen("copies", filter.clone()).await.unwrap();
        // Recovery can inspect old facts before draining the queue.
        // Only a fact past the saved cursor can still be waiting.
        assert!(!heard.late(&one));
        assert_eq!(heard.late(&two), text == "four");
        add(&kernel, person, &project, text).await.unwrap();
        loop {
            let event = heard.next().await.unwrap().unwrap();
            assert_eq!(heard.late(&event), copied_text(&event) != text);
            copy(&mut heard, &event).await.unwrap();
            if copied_text(&event) == text {
                break;
            }
        }
        drop((heard, module));
        hears.projects.lock().unwrap().clear();
        let_go(kernel, &data, &[]).await;
    }
    let texts = copied(&sqlite(&data, &project)).unwrap();
    assert_eq!(texts, ["one", "two", "three", "four", "five"]);
}

/// A listener new to the kernel begins where its module's own cursor
/// stood before the kernel kept one, never past the log's head; once the
/// kernel keeps it, that cursor no longer counts (ADR 0082, A5).
#[tokio::test]
async fn a_listener_begins_once_where_its_modules_own_cursor_stood() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let person = Participant::Person(owner);
    let (notes, hears) = (Notes::default(), Hears::default());
    let kernel = Kernel::builder(root.path(), root.path().join(".data"), owner)
        .module(notes.clone())
        .module(hears.clone())
        .open()
        .await
        .unwrap();
    let project = create(&kernel, owner, "Work").await;
    let module = opened_in(&hears).await;
    let filter = EventFilter {
        module: Some("notes".into()),
        kinds: Some(vec!["added".into()]),
        ..EventFilter::default()
    };
    let one = add(&kernel, person, &project, "one").await.unwrap();
    add(&kernel, person, &project, "two").await.unwrap();
    let carried = one["seq"].as_i64();
    let mut heard = (module.listen_from("carried", filter.clone(), carried).await).unwrap();
    let two = heard.next().await.unwrap().unwrap();
    assert_eq!(copied_text(&two), "two");
    heard.ack_through(two.seq).await.unwrap();
    drop(heard);
    // Its own cursor counts no more; one past the head begins there.
    add(&kernel, person, &project, "three").await.unwrap();
    let mut heard = module.listen_from("carried", filter.clone(), carried).await;
    let three = heard.as_mut().unwrap().next().await.unwrap().unwrap();
    assert_eq!(copied_text(&three), "three");
    let mut heard = module.listen_from("ahead", filter, Some(i64::MAX)).await;
    add(&kernel, person, &project, "four").await.unwrap();
    let four = heard.as_mut().unwrap().next().await.unwrap().unwrap();
    assert_eq!(copied_text(&four), "four");
}

/// Whether `result` was refused with `code`.
fn refused<T>(result: Result<T, Error>, code: Code) -> bool {
    matches!(result, Err(Error::Refused(refused)) if refused.code == code)
}

/// A module hears another's facts only through a listener its manifest
/// declares, and no more of them than it declares; its own it hears as it
/// likes (ADR 0082, decision 2).
#[tokio::test]
async fn a_module_hears_another_only_as_its_manifest_declares() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let (notes, hears) = (Notes::default(), Hears::default());
    let kernel = Kernel::builder(root.path(), root.path().join(".data"), owner)
        .module(notes.clone())
        .module(hears.clone())
        .open()
        .await
        .unwrap();
    create(&kernel, owner, "Work").await;
    let module = opened_in(&hears).await;
    let of = |module: &str, kinds: Option<&[&str]>| EventFilter {
        module: Some(module.into()),
        subject: None,
        kinds: kinds.map(|kinds| kinds.iter().map(|&kind| kind.to_owned()).collect()),
    };

    // What its manifest declares for a listener is its filter.
    let declared = module.hears("added").unwrap();
    assert_eq!(declared, of("notes", Some(&["added"])));
    assert!(module.listen("added", declared).await.is_ok());
    assert_eq!(
        module.hears("undeclared").unwrap_err().code,
        Code::Forbidden
    );

    // A listener it does not declare, another part than it declares, more
    // kinds than it declares, and no part at all are refused.
    let undeclared = module.listen("undeclared", of("notes", None)).await;
    assert!(refused(undeclared, Code::Forbidden));
    let another = module.listen("panes", of("notes", None)).await;
    assert!(refused(another, Code::Forbidden));
    let more = module
        .listen("added", of("notes", Some(&["added", "lost"])))
        .await;
    assert!(refused(more, Code::Forbidden));
    let every = module.listen("added", of("notes", None)).await;
    assert!(refused(every, Code::Forbidden));
    let unnamed = module.listen("added", EventFilter::default()).await;
    assert!(refused(unnamed, Code::Invalid));

    // The machine's log is heard by the same rule, with a machine or none.
    let machine = module.listen_to_machine("undeclared", of("desk", Some(&["opened"])));
    assert!(refused(machine.await, Code::Forbidden));

    // Its own facts it hears with no word in its manifest.
    assert!(module.listen("own", of("hears", None)).await.is_ok());
}

/// One name is one listener of a log while it listens, and it acks only
/// what it has heard, in its reaction's transaction (ADR 0082, A5).
#[tokio::test]
async fn one_name_is_one_listener_and_it_acks_only_what_it_heard() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let person = Participant::Person(owner);
    let (notes, hears) = (Notes::default(), Hears::default());
    let kernel = Kernel::builder(root.path(), root.path().join(".data"), owner)
        .module(notes.clone())
        .module(hears.clone())
        .open()
        .await
        .unwrap();
    let project = create(&kernel, owner, "Work").await;
    let module = opened_in(&hears).await;
    let filter = EventFilter {
        module: Some("notes".into()),
        kinds: Some(vec!["added".into()]),
        ..EventFilter::default()
    };
    let mut heard = module.listen("copies", filter.clone()).await.unwrap();
    let twice = module.listen("copies", filter.clone()).await;
    assert!(refused(twice, Code::Conflict), "one name, one listener");

    add(&kernel, person, &project, "one").await.unwrap();
    add(&kernel, person, &project, "two").await.unwrap();
    let one = heard.next().await.unwrap().unwrap();
    let two = Event {
        seq: one.seq + 1,
        ..one.clone()
    };
    assert!(refused(heard.ack_through(two.seq).await, Code::Invalid));
    let unheard = copy(&mut heard, &two).await;
    assert!(refused(unheard, Code::Invalid), "it has not heard two");
    let own = heard.once(&one, |tx| keep_copy(tx, "one")).await;
    assert!(
        refused(own, Code::Invalid),
        "it acks in its own transaction"
    );
    copy(&mut heard, &one).await.unwrap();

    // Gone, its name is free again, and it hears on from its cursor.
    drop(heard);
    let mut heard = module.listen("copies", filter).await.unwrap();
    assert_eq!(copied_text(&heard.next().await.unwrap().unwrap()), "two");
    assert_eq!(copies(&module).await, ["one"]);
}

/// A listener begun behind the log's head, where nothing is for it, has
/// handled the log once it reads it: an effect does not wait on it until
/// the next event (ADR 0082, A5).
#[tokio::test]
async fn a_listener_begun_behind_the_head_has_handled_what_it_does_not_hear() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let person = Participant::Person(owner);
    let (notes, hears) = (Notes::default(), Hears::default());
    let kernel = Kernel::builder(root.path(), root.path().join(".data"), owner)
        .module(notes.clone())
        .module(hears.clone())
        .open()
        .await
        .unwrap();
    let project = create(&kernel, owner, "Work").await;
    let module = opened_in(&hears).await;
    let one = add(&kernel, person, &project, "one").await.unwrap();
    add(&kernel, person, &project, "two").await.unwrap();
    let nothing = EventFilter {
        module: Some("notes".into()),
        subject: Some("nothing".into()),
        kinds: Some(vec!["added".into()]),
    };
    let carried = one["seq"].as_i64();
    let mut heard = module.listen_from("nothing", nothing, carried).await;
    let short = Duration::from_millis(50);
    assert!(!module.reacted(short).await, "it has not read the log");
    let next = tokio::spawn(async move { heard.as_mut().unwrap().next().await.map(drop) });
    assert!(module.reacted(Duration::from_secs(5)).await);
    next.abort();
}

/// A Project's module hears the machine's log, its cursor in the
/// machine's store and its reaction in its own Project's: written under
/// the receipt of a derived command, then acked. A crash between the two,
/// and the fact is heard again, but its reaction is not written again
/// (ADR 0082, decision 4; A5).
#[tokio::test]
async fn a_reaction_across_scopes_is_written_once_though_its_ack_was_lost() {
    let dir = tempfile::tempdir().unwrap();
    let (data, machine) = (dir.path().join("data"), dir.path().join("machine"));
    let owner = PersonId::new();
    let person = Participant::Person(owner);
    let start = |hears: &Hears| {
        Kernel::builder(dir.path().join("root"), data.clone(), owner)
            .module(Desk)
            .module(hears.clone())
            .machine(machine.clone())
            .open()
    };
    let filter = EventFilter {
        module: Some("desk".into()),
        kinds: Some(vec!["opened".into()]),
        ..EventFilter::default()
    };
    let hears = Hears::default();
    let kernel = start(&hears).await.unwrap();
    create(&kernel, owner, "Work").await;
    let open_pane = |kernel: &Arc<Kernel>, kind: &str| {
        let params = json!({ "kind": kind });
        let command = Some(CommandId::new());
        let kernel = kernel.clone();
        async move {
            kernel
                .call(person, "desk.open", None, command, params)
                .await
        }
    };

    let module = opened_in(&hears).await;
    let heard = module.listen_to_machine("panes", filter.clone()).await;
    let mut heard = heard.unwrap().unwrap();
    open_pane(&kernel, "terminal").await.unwrap();
    let terminal = heard.next().await.unwrap().unwrap();
    // Its cursor is in another store: an ack in its own transaction is refused.
    let own = copy(&mut heard, &terminal).await;
    assert!(matches!(own, Err(Error::Refused(refused)) if refused.code == Code::Invalid));
    // The local change commits, but the first acknowledgements cannot.
    // Once the machine can write again the original value must reach the
    // caller. Replaying the receipt here would give None.
    let sql = rusqlite::Connection::open(machine.join("project.sqlite3")).unwrap();
    sql.execute_batch(
        "CREATE TRIGGER fail_cursor BEFORE UPDATE OF seq ON kernel_cursors
         WHEN NEW.listener LIKE 'hears.panes@%'
         BEGIN SELECT RAISE(ABORT, 'no space'); END;",
    )
    .unwrap();
    let text = copied_text(&terminal);
    let copy = move |tx: &mut Tx<'_>| keep_copy(tx, &text);
    let mut write = Box::pin(heard.once(&terminal, copy));
    tokio::select! {
        _ = &mut write => panic!("the cursor cannot yet move"),
        () = eventually(|| async { copies(&module).await == ["terminal"] }) => {}
    }
    assert!(
        tokio::time::timeout(Duration::from_millis(50), &mut write)
            .await
            .is_err()
    );
    sql.execute_batch("DROP TRIGGER fail_cursor").unwrap();
    drop(sql);
    assert_eq!(write.await.unwrap(), Some(()));
    assert_eq!(copies(&module).await, ["terminal"]);
    drop((heard, module));
    hears.projects.lock().unwrap().clear();
    let_go(kernel, &data, &[&machine]).await;

    // The engine died after the Project's write, before the machine's ack.
    let rewound = rusqlite::Connection::open(machine.join("project.sqlite3"))
        .unwrap()
        .execute(
            "UPDATE kernel_cursors SET seq = seq - 1 WHERE listener LIKE 'hears.panes@%'",
            [],
        )
        .unwrap();
    assert_eq!(rewound, 1);

    let hears = Hears::default();
    let kernel = start(&hears).await.unwrap();
    let module = opened_in(&hears).await;
    let heard = module.listen_to_machine("panes", filter).await;
    let mut heard = heard.unwrap().unwrap();
    open_pane(&kernel, "editor").await.unwrap();
    for (kind, written) in [("terminal", None), ("editor", Some(()))] {
        let event = heard.next().await.unwrap().unwrap();
        assert_eq!(copied_text(&event), kind);
        let copy = move |tx: &mut Tx<'_>| keep_copy(tx, kind);
        assert_eq!(heard.once(&event, copy).await.unwrap(), written, "{kind}");
    }
    assert_eq!(copies(&module).await, ["terminal", "editor"]);
}

#[tokio::test]
async fn promotion_moves_files_and_keeps_the_open_project_and_log() {
    let root = tempfile::tempdir().unwrap();
    let (owner, notes) = (PersonId::new(), Notes::default());
    let kernel = open(root.path(), owner, &notes).await;
    let made = create_scratch(&kernel, owner, CommandId::new())
        .await
        .unwrap();
    let held = kernel.project(made.id).await.unwrap();
    std::fs::write(held.folder().join("work.txt"), "keep me").unwrap();
    // As the system names it, as the kernel keeps a folder: on Windows
    // the temporary folder's name may be a short one.
    let destination = dunce::canonicalize(root.path()).unwrap().join("Promoted");
    let params =
        json!({"project": made.id, "scratch": false, "name": "Promoted", "folder": destination});
    let promoted: ProjectSummary = serde_json::from_value(
        projects(&kernel, owner, "update", params.clone())
            .await
            .unwrap(),
    )
    .unwrap();
    assert_eq!(promoted.id, made.id);
    assert!(!promoted.scratch);
    assert_eq!(held.folder(), destination);
    assert!(!Path::new(&made.folder).exists());
    assert_eq!(
        std::fs::read_to_string(destination.join("work.txt")).unwrap(),
        "keep me"
    );
    let again: ProjectSummary =
        serde_json::from_value(projects(&kernel, owner, "update", params).await.unwrap()).unwrap();
    assert_eq!(again, promoted);
    drop(held);
    drop(kernel);
    let kernel = reopen(root.path(), owner, &notes, 1).await;
    assert_eq!(kernel.projects().await[0], promoted);
}

#[tokio::test]
async fn promotion_never_overwrites_a_destination_or_promotes_after_a_failed_move() {
    let root = tempfile::tempdir().unwrap();
    let (owner, notes) = (PersonId::new(), Notes::default());
    let kernel = open(root.path(), owner, &notes).await;
    let made = create_scratch(&kernel, owner, CommandId::new())
        .await
        .unwrap();
    let destination = root.path().join("Taken");
    std::fs::create_dir(&destination).unwrap();
    let refused = projects(
        &kernel,
        owner,
        "update",
        json!({"project": made.id, "scratch": false, "name": "Taken", "folder": destination}),
    )
    .await
    .unwrap_err();
    assert_eq!(refused.code, Code::Conflict);
    assert_eq!(kernel.projects().await[0], made);
    assert!(Path::new(&made.folder).is_dir());
    assert!(destination.is_dir());
}

#[tokio::test]
async fn a_restart_finishes_a_journaled_folder_move() {
    let root = tempfile::tempdir().unwrap();
    let (owner, notes) = (PersonId::new(), Notes::default());
    let kernel = open(root.path(), owner, &notes).await;
    let made = create_scratch(&kernel, owner, CommandId::new())
        .await
        .unwrap();
    let project = kernel.project(made.id).await.unwrap();
    let destination = root.path().join("Recovered");
    let mut next: Value =
        serde_json::from_slice(&std::fs::read(project.data().join("project.json")).unwrap())
            .unwrap();
    next["folder"] = json!(destination);
    next["name"] = json!("Recovered");
    next["scratch"] = json!(false);
    std::fs::write(
        project.data().join("move.json"),
        serde_json::to_vec(&next).unwrap(),
    )
    .unwrap();
    std::fs::rename(&made.folder, &destination).unwrap();
    drop(project);
    drop(kernel);
    let kernel = reopen(root.path(), owner, &notes, 1).await;
    let recovered = &kernel.projects().await[0];
    assert_eq!(recovered.name, "Recovered");
    assert!(!recovered.scratch && !recovered.missing);
    assert_eq!(recovered.folder, destination.to_str().unwrap());
}

#[tokio::test]
async fn a_project_s_sign_is_found_picked_and_found_again() {
    let root = tempfile::tempdir().unwrap();
    let (owner, notes) = (PersonId::new(), Notes::default());
    let kernel = open(root.path(), owner, &notes).await;
    let folder = root.path().join("site");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(
        folder.join("logo.svg"),
        "<svg xmlns='http://www.w3.org/2000/svg'/>",
    )
    .unwrap();

    // Found in the folder, as the Project is added.
    let added = add_folder(&kernel, owner, json!({ "folder": folder }))
        .await
        .unwrap();
    assert_eq!(added.sign.kind, SignKind::Picture);
    assert_eq!(added.sign.found.as_deref(), Some("logo.svg"));
    assert!(!added.sign.picked);
    let one = json!({ "project": added.id });
    let url = projects(&kernel, owner, "sign", one.clone()).await.unwrap();
    assert!(
        url.as_str()
            .unwrap()
            .starts_with("data:image/svg+xml;base64,")
    );

    // Picked by hand, then back to what Banda finds.
    let pick = |sign: Value| json!({ "project": added.id, "sign": sign });
    let emoji = projects(&kernel, owner, "update", pick(json!({ "emoji": "⌨️" })))
        .await
        .unwrap();
    assert_eq!(emoji["sign"]["kind"], "emoji");
    assert_eq!(emoji["sign"]["picked"], true);
    let back = projects(&kernel, owner, "update", pick(Value::Null))
        .await
        .unwrap();
    assert_eq!(back["sign"]["kind"], "picture");
    assert_eq!(back["sign"]["found"], "logo.svg");

    // A picture picked by hand stays as the folder changes.
    let png = [
        &b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR"[..],
        &32u32.to_be_bytes(),
        &32u32.to_be_bytes(),
        &[8, 6, 0, 0, 0],
    ]
    .concat();
    use base64::Engine as _;
    let picture = base64::engine::general_purpose::STANDARD.encode(&png);
    let picked = projects(
        &kernel,
        owner,
        "update",
        pick(json!({ "picture": picture, "kind": "png" })),
    )
    .await
    .unwrap();
    assert_eq!(picked["sign"]["kind"], "picture");
    assert_eq!(picked["sign"]["picked"], true);
    std::fs::remove_file(folder.join("logo.svg")).unwrap();
    let again = projects(&kernel, owner, "find_sign", one.clone())
        .await
        .unwrap();
    assert_eq!(again["sign"]["picked"], true);
    let url = projects(&kernel, owner, "sign", one).await.unwrap();
    assert!(url.as_str().unwrap().starts_with("data:image/png;base64,"));

    // A picture that is no picture is refused.
    let wrong = projects(
        &kernel,
        owner,
        "update",
        pick(json!({ "picture": "aGVsbG8=", "kind": "png" })),
    )
    .await;
    assert_eq!(wrong.unwrap_err().code, Code::Invalid);
}

#[tokio::test]
async fn letters_that_start_alike_are_told_apart() {
    let root = tempfile::tempdir().unwrap();
    let (owner, notes) = (PersonId::new(), Notes::default());
    let kernel = open(root.path(), owner, &notes).await;
    create(&kernel, owner, "banda").await;
    create(&kernel, owner, "bandad").await;
    create(&kernel, owner, "work").await;
    let mut letters: Vec<(String, String)> = (kernel.projects().await.into_iter())
        .map(|p| (p.name, p.sign.text))
        .collect();
    letters.sort();
    assert_eq!(
        letters,
        [
            ("banda".to_owned(), "BD".to_owned()),
            ("bandad".to_owned(), "BN".to_owned()),
            ("work".to_owned(), "W".to_owned()),
        ]
    );
}

#[tokio::test]
async fn a_persons_command_reaches_another_project_and_an_agents_only_where_it_manages() {
    let dir = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let notes = Notes::default();
    let kernel = open(dir.path(), owner, &notes).await;
    let work = create(&kernel, owner, "Work").await;
    let home = create(&kernel, owner, "Home").await;
    let person = Participant::Person(owner);
    let give = |to: ProjectId| json!({ "to": to, "text": "moved" });
    let items = async |project: &ProjectSummary| {
        let list = kernel.call(person, "notes.list", Some(project.id), None, Value::Null);
        list.await.unwrap()["items"].clone()
    };

    let given = kernel.call(
        person,
        "notes.give",
        Some(work.id),
        Some(CommandId::new()),
        give(home.id),
    );
    given.await.unwrap();
    assert_eq!(items(&home).await, json!(["moved"]));
    assert_eq!(items(&work).await, json!([]));

    // An Agent's pass keeps it in its own Project, but in a method that
    // manages it, which it calls where its Person trusts the Project
    // (ADR 0162, decisions 7 and 8).
    let agent = Caller::agent(AgentId::new(), work.id);
    let trust = async |trusted: bool| {
        let trust = json!({ "project": work.id, "trusted": trusted });
        let command = Some(CommandId::new());
        let said = kernel.call(person, "projects.trust", None, command, trust);
        said.await.unwrap();
    };
    let by_agent = |method: &'static str| {
        let command = Some(CommandId::new());
        kernel.call(agent.clone(), method, Some(work.id), command, give(home.id))
    };
    trust(true).await;
    let refused = by_agent("notes.give").await.unwrap_err();
    assert_eq!(refused.code, Code::Forbidden);
    assert_eq!(
        refused.message,
        "An Agent reaches another Project only in what manages its own."
    );
    trust(false).await;
    let refused = by_agent("notes.hand").await.unwrap_err();
    assert_eq!(refused.code, Code::Forbidden);
    assert_eq!(items(&home).await, json!(["moved"]));
    trust(true).await;
    by_agent("notes.hand").await.unwrap();
    assert_eq!(items(&home).await, json!(["moved", "moved"]));
    // Nor does one with no pass, whose own Project is no wall.
    let unwalled = kernel.call(
        Participant::Agent(AgentId::new()),
        "notes.hand",
        Some(work.id),
        Some(CommandId::new()),
        give(home.id),
    );
    let refused = unwalled.await.unwrap_err();
    assert_eq!(
        refused.message,
        "An Agent changes this only where its Person trusts its Project."
    );
    // Its own Project is no other, and one there is not, is not found.
    let own = kernel.call(
        person,
        "notes.give",
        Some(work.id),
        Some(CommandId::new()),
        give(work.id),
    );
    assert_eq!(own.await.unwrap_err().code, Code::Invalid);
    let nowhere = kernel.call(
        person,
        "notes.give",
        Some(work.id),
        Some(CommandId::new()),
        give(ProjectId::new()),
    );
    assert_eq!(nowhere.await.unwrap_err().code, Code::NotFound);
    assert_eq!(items(&home).await, json!(["moved", "moved"]));
    assert_eq!(items(&work).await, json!([]));
}

#[tokio::test]
async fn a_project_removed_as_a_call_reaches_it_goes_once_what_the_call_brought_landed() {
    let dir = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let notes = Notes::default();
    let kernel = open(dir.path(), owner, &notes).await;
    let work = create(&kernel, owner, "Work").await;
    let home = create(&kernel, owner, "Home").await;
    let person = Participant::Person(owner);
    let (from, to) = (work.id, home.id);
    let give = move |kernel: Arc<Kernel>| async move {
        let given = json!({ "to": to, "text": "moved" });
        let id = Some(CommandId::new());
        kernel
            .call(person, "notes.give", Some(from), id, given)
            .await
    };
    let data = dir.path().join(".data/projects").join(to.to_string());
    assert!(data.is_dir());

    let held = notes.stamp_held.clone().write_owned().await;
    let given = tokio::spawn(give(kernel.clone()));
    notes.stamp_began.notified().await;
    let removed = tokio::spawn({
        let kernel = kernel.clone();
        let remove = json!({ "project": to });
        async move {
            let id = Some(CommandId::new());
            kernel
                .call(person, "projects.remove", None, id, remove)
                .await
        }
    });
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert!(!removed.is_finished(), "the removal waits for the call");
    assert!(data.is_dir(), "its data is in place while the call writes");
    drop(held);
    given.await.unwrap().unwrap();
    removed.await.unwrap().unwrap();
    // Put away at once where an open Project's data may be renamed; on
    // Windows, where its open files keep it in place, deleted as it
    // closes, a moment after.
    let gone = data.with_file_name(format!("{to}.gone"));
    eventually(|| async { !data.exists() && !gone.exists() }).await;

    // Removed, it is reached no more.
    let after = give(kernel.clone()).await.unwrap_err();
    assert_eq!(after.code, Code::NotFound);
}

/// Tally: a module whose steps a test picks, as an App's ledger grows and
/// breaks. `mark` writes a mark and queues `ring` for the engine; `count`
/// reads the marks. It keeps each Project it opened in, and each `ring`
/// it ran.
#[derive(Clone)]
struct Tally {
    steps: &'static [&'static str],
    scope: Scope,
    opened: Arc<Mutex<Vec<ProjectId>>>,
    rang: Arc<AtomicUsize>,
}

impl Tally {
    const MARKS: &'static str = "CREATE TABLE tally_marks (id INTEGER PRIMARY KEY)";

    fn with(steps: &'static [&'static str]) -> Tally {
        Tally {
            steps,
            scope: Scope::Project,
            opened: Default::default(),
            rang: Default::default(),
        }
    }
}

#[async_trait::async_trait]
impl Module for Tally {
    fn name(&self) -> &'static str {
        "tally"
    }

    fn scope(&self) -> Scope {
        self.scope
    }

    fn migrations(&self) -> &'static [&'static str] {
        self.steps
    }

    fn right(&self, method: &str) -> Option<Right> {
        match method {
            "mark" => Some(Right::Write),
            "count" | "watch" => Some(Right::Read),
            _ => None,
        }
    }

    fn kind(&self, method: &str) -> Option<Kind> {
        match method {
            "mark" => Some(Kind::Command),
            "count" => Some(Kind::Call),
            "watch" => Some(Kind::Stream),
            _ => None,
        }
    }

    async fn opened(&self, project: ModuleProject) -> Result<(), Error> {
        self.opened.lock().unwrap().push(project.id());
        Ok(())
    }

    async fn stream(&self, _call: Call, _: &str, _: Value) -> Result<Stream, Refusal> {
        Ok(tokio::sync::mpsc::channel(1).1)
    }

    async fn call(&self, call: Call, method: &str, _: Value) -> Result<Value, Refusal> {
        if method == "mark" {
            return call
                .command(|tx| {
                    tx.sql()
                        .execute("INSERT INTO tally_marks DEFAULT VALUES", [])?;
                    tx.enqueue("ring", "bell", &Value::Null)?;
                    Ok(Value::Null)
                })
                .await;
        }
        let (_, marks) = call
            .project()
            .view(|sql| {
                let marks: i64 =
                    sql.query_row("SELECT COUNT(*) FROM tally_marks", [], |row| row.get(0))?;
                Ok(marks)
            })
            .await?;
        Ok(Value::from(marks))
    }

    async fn run(&self, _project: ModuleProject, _effect: Effect) -> Outcome {
        self.rang.fetch_add(1, Ordering::SeqCst);
        Outcome::Done
    }
}

#[tokio::test]
async fn a_module_whose_tables_do_not_come_up_to_date_is_turned_off_in_that_project_alone() {
    let dir = tempfile::tempdir().unwrap();
    let (root, data) = (dir.path().join("root"), dir.path().join("root/.data"));
    let owner = PersonId::new();
    let person = Participant::Person(owner);
    let open = |tally: &Tally| {
        Kernel::builder(&root, &data, owner)
            .module(Notes::default())
            .module(tally.clone())
            .open()
    };
    let ask = |kernel: Arc<Kernel>, method: &'static str, project: ProjectId, id: CommandId| async move {
        let command = method.ends_with("mark").then_some(id);
        kernel
            .call(person, method, Some(project), command, Value::Null)
            .await
    };
    let any = CommandId::new;

    let first = Tally::with(&[Tally::MARKS]);
    let kernel = open(&first).await.unwrap();
    let work = create(&kernel, owner, "Work").await;
    ask(kernel.clone(), "tally.mark", work.id, any())
        .await
        .unwrap();
    eventually(|| async { first.rang.load(Ordering::SeqCst) == 1 }).await;
    let_go(kernel, &data, &[]).await;

    // A step that fails turns the module off where it failed: the Project
    // opens, its other modules go on, and each of its methods says why.
    let broken = Tally::with(&[
        Tally::MARKS,
        "ALTER TABLE tally_markz ADD COLUMN at INTEGER",
    ]);
    let kernel = open(&broken).await.unwrap();
    assert_eq!(kernel.projects().await.len(), 1, "the Project opened");
    add(&kernel, person, &work, "kept").await.unwrap();
    assert!(broken.opened.lock().unwrap().is_empty(), "told of nothing");
    let read = ask(kernel.clone(), "tally.count", work.id, any()).await;
    let refusal = read.unwrap_err();
    assert_eq!(refusal.code, Code::AppUnavailable);
    assert!(
        refusal
            .message
            .starts_with("tally is turned off in this Project. Step 2 of its tables failed:"),
        "{}",
        refusal.message
    );
    let again = any();
    let marked = ask(kernel.clone(), "tally.mark", work.id, again).await;
    assert_eq!(marked.unwrap_err().code, Code::AppUnavailable);
    let watched = kernel.stream(person, "tally.watch", Some(work.id), Value::Null);
    assert_eq!(watched.await.unwrap_err().code, Code::AppUnavailable);
    // A Project made meanwhile has it off too: its steps fail there alike.
    let other = create(&kernel, owner, "Other").await;
    let there = ask(kernel.clone(), "tally.count", other.id, any()).await;
    assert_eq!(there.unwrap_err().code, Code::AppUnavailable);
    let_go(kernel, &data, &[]).await;

    // The step that failed left nothing, so it may be put right: the
    // module runs again with what it kept, and a command refused while it
    // was off runs under the same ID.
    let fixed: &[&str] = &[
        Tally::MARKS,
        "ALTER TABLE tally_marks ADD COLUMN at INTEGER",
    ];
    let mended = Tally::with(fixed);
    let kernel = open(&mended).await.unwrap();
    assert_eq!(mended.opened.lock().unwrap().len(), 2);
    ask(kernel.clone(), "tally.mark", work.id, again)
        .await
        .unwrap();
    let count = ask(kernel.clone(), "tally.count", work.id, any()).await;
    assert_eq!(count.unwrap(), json!(2));
    let_go(kernel, &data, &[]).await;

    // Data a newer one wrote turns an older one off, and is not touched.
    let kernel = open(&first).await.unwrap();
    let older = ask(kernel.clone(), "tally.count", work.id, any()).await;
    let refusal = older.unwrap_err();
    assert_eq!(refusal.code, Code::AppUnavailable);
    assert!(
        refusal.message.contains("newer tally"),
        "{}",
        refusal.message
    );
    add(&kernel, person, &work, "still").await.unwrap();
    let_go(kernel, &data, &[]).await;
    let kernel = open(&mended).await.unwrap();
    let count = ask(kernel.clone(), "tally.count", work.id, any()).await;
    assert_eq!(count.unwrap(), json!(2));
}

#[tokio::test]
async fn an_effect_of_a_module_turned_off_waits_until_it_runs_again() {
    let dir = tempfile::tempdir().unwrap();
    let (root, data) = (dir.path().join("root"), dir.path().join("root/.data"));
    let owner = PersonId::new();
    let person = Participant::Person(owner);
    let open = |tally: &Tally| {
        Kernel::builder(&root, &data, owner)
            .module(tally.clone())
            .open()
    };
    // Its effect is queued as the engine stops: the writer keeps it, and
    // no run began.
    let first = Tally::with(&[Tally::MARKS]);
    let kernel = open(&first).await.unwrap();
    let work = create(&kernel, owner, "Work").await;
    let_go(kernel, &data, &[]).await;
    let sql = sqlite(&data, &work);
    sql.execute(
        "INSERT INTO kernel_outbox (module, kind, key, payload, state, next_at, created_at, runner)
         VALUES ('tally', 'ring', 'bell', 'null', 'pending', 0, 0, 'engine')",
        [],
    )
    .unwrap();
    drop(sql);

    let broken = Tally::with(&[Tally::MARKS, "CREATE TABLE other_marks (id INTEGER)"]);
    let kernel = open(&broken).await.unwrap();
    let refused = kernel.call(person, "tally.count", Some(work.id), None, Value::Null);
    assert_eq!(refused.await.unwrap_err().code, Code::AppUnavailable);
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert_eq!(broken.rang.load(Ordering::SeqCst), 0);
    let_go(kernel, &data, &[]).await;

    let kernel = open(&first).await.unwrap();
    eventually(|| async { first.rang.load(Ordering::SeqCst) == 1 }).await;
    drop(kernel);
}

#[tokio::test]
async fn the_engine_does_not_start_with_a_module_of_the_machine_turned_off() {
    let dir = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let tally = Tally {
        scope: Scope::Machine,
        ..Tally::with(&["CREATE TABLE tally_marks (id INTEGER PRIMARY KEY"])
    };
    let opened = Kernel::builder(dir.path().join("root"), dir.path().join("data"), owner)
        .module(tally)
        .machine(dir.path().join("state").join("machine"))
        .open()
        .await;
    let Err(Error::Refused(refusal)) = opened else {
        panic!("it opened");
    };
    assert_eq!(refusal.code, Code::Conflict);
    assert!(
        refusal
            .message
            .starts_with("tally did not start. Step 1 of its tables failed:"),
        "{}",
        refusal.message
    );
}

/// A module is added to the running engine, put in the place of itself
/// and taken away, as an App installed from a folder is (ADR 0126,
/// decision 5).
#[tokio::test]
async fn a_module_is_added_to_the_running_engine_replaced_and_taken_away() {
    let dir = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let person = Participant::Person(owner);
    let registry = Registry::new();
    let kernel = Kernel::builder(dir.path().join("root"), dir.path().join("data"), owner)
        .module(Notes::default())
        .module(Desk)
        .machine(dir.path().join("state").join("machine"))
        .registry(registry.clone())
        .open()
        .await
        .unwrap();
    let work = create(&kernel, owner, "Work").await;
    let app = |version: &str| App {
        id: "tally".to_owned(),
        version: version.to_owned(),
        api: 1,
    };
    let call = |method: &'static str, project: &ProjectSummary| {
        let command = method.ends_with("mark").then(CommandId::new);
        kernel.call(person, method, Some(project.id), command, Value::Null)
    };
    let no_method = call("tally.count", &work).await.unwrap_err();
    assert_eq!(no_method.code, Code::Invalid);

    // Added, every open Project takes it at once, and a Project made after.
    let first = Tally::with(&[Tally::MARKS]);
    let off = registry.add(first.clone(), app("0.1.0")).await.unwrap();
    assert_eq!(off, []);
    assert_eq!(first.opened.lock().unwrap().as_slice(), [work.id]);
    call("tally.mark", &work).await.unwrap();
    assert_eq!(call("tally.count", &work).await.unwrap(), json!(1));
    eventually(|| async { first.rang.load(Ordering::SeqCst) == 1 }).await;
    assert_eq!(kernel.apps(), [app("0.1.0")]);
    assert!(kernel.modules().contains(&"tally"));
    let home = create(&kernel, owner, "Home").await;
    assert_eq!(call("tally.count", &home).await.unwrap(), json!(0));

    // Put in its own place with a step that fails, it is turned off where
    // the step failed, and the rest go on.
    let broken = Tally::with(&[
        Tally::MARKS,
        "ALTER TABLE tally_markz ADD COLUMN at INTEGER",
    ]);
    let off = registry.add(broken, app("0.2.0")).await.unwrap();
    let projects: Vec<_> = off.iter().map(|off| off.project).collect();
    assert_eq!(projects.len(), 2);
    assert!(projects.contains(&work.id) && projects.contains(&home.id));
    assert!(
        off[0].why.starts_with("Step 2 of its tables failed"),
        "{off:?}"
    );
    let refused = call("tally.count", &work).await.unwrap_err();
    assert_eq!(refused.code, Code::AppUnavailable);
    add(&kernel, person, &work, "kept").await.unwrap();
    // Put right, it runs again with what it kept, and the list says its
    // version.
    let mended = Tally::with(&[
        Tally::MARKS,
        "ALTER TABLE tally_marks ADD COLUMN at INTEGER",
    ]);
    let off = registry.add(mended.clone(), app("0.3.0")).await.unwrap();
    assert_eq!(off, Vec::<TurnedOff>::new());
    assert_eq!(call("tally.count", &work).await.unwrap(), json!(1));
    assert_eq!(kernel.apps(), [app("0.3.0")]);

    // A module the engine was built with keeps its name, and the machine's
    // scope takes none while it runs.
    let taken = registry.add(
        Notes::default(),
        App {
            id: "notes".to_owned(),
            ..app("1")
        },
    );
    assert_eq!(taken.await.unwrap_err().code, Code::Conflict);
    let of_machine = Tally {
        scope: Scope::Machine,
        ..Tally::with(&[])
    };
    let refused = registry.add(of_machine, app("1")).await.unwrap_err();
    assert_eq!(refused.code, Code::Invalid);

    // Taken away, it has no method; what it kept stays, for the next one.
    registry.remove("tally").await.unwrap();
    assert_eq!(
        call("tally.count", &work).await.unwrap_err().code,
        Code::Invalid
    );
    assert_eq!(kernel.apps(), []);
    assert_eq!(
        registry.remove("tally").await.unwrap_err().code,
        Code::NotFound
    );
    assert_eq!(
        registry.remove("notes").await.unwrap_err().code,
        Code::NotFound
    );
    registry.add(mended, app("0.3.0")).await.unwrap();
    assert_eq!(call("tally.count", &work).await.unwrap(), json!(1));
}

/// A module the engine names as added as it starts, an App installed
/// before, is replaced and taken away while it runs as one added then.
#[tokio::test]
async fn a_module_the_engine_started_with_as_added_is_replaced_while_it_runs() {
    let dir = tempfile::tempdir().unwrap();
    let (root, data) = (dir.path().join("root"), dir.path().join("data"));
    let owner = PersonId::new();
    let person = Participant::Person(owner);
    let app = |version: &str| App {
        id: "tally".to_owned(),
        version: version.to_owned(),
        api: 1,
    };
    let registry = Registry::new();
    let kernel = Kernel::builder(&root, &data, owner)
        .module(Notes::default())
        .added(Tally::with(&[Tally::MARKS]), app("0.1.0"))
        .registry(registry.clone())
        .open()
        .await
        .unwrap();
    assert_eq!(kernel.apps(), [app("0.1.0")]);
    let work = create(&kernel, owner, "Work").await;
    let mark = Some(CommandId::new());
    let marked = kernel.call(person, "tally.mark", Some(work.id), mark, Value::Null);
    marked.await.unwrap();

    let next: &[&str] = &[
        Tally::MARKS,
        "ALTER TABLE tally_marks ADD COLUMN at INTEGER",
    ];
    let off = registry.add(Tally::with(next), app("0.2.0")).await.unwrap();
    assert_eq!(off, []);
    assert_eq!(kernel.apps(), [app("0.2.0")]);
    let count = kernel.call(person, "tally.count", Some(work.id), None, Value::Null);
    assert_eq!(count.await.unwrap(), json!(1));
    registry.remove("tally").await.unwrap();
    assert_eq!(kernel.apps(), []);
    drop(kernel);

    // The machine's scope takes none it could not add while it runs.
    let of_machine = Tally {
        scope: Scope::Machine,
        ..Tally::with(&[])
    };
    let refused = Kernel::builder(
        dir.path().join("other"),
        dir.path().join("other/data"),
        owner,
    )
    .added(of_machine, app("1"))
    .machine(dir.path().join("state").join("machine"))
    .open()
    .await;
    assert!(matches!(refused, Err(Error::Refused(refusal)) if refusal.code == Code::Invalid));
}

/// An App's export reads what it keeps as lines (ADR 0085, decision 10):
/// every row of a long table, a page at a time by its key; bytes in
/// base64; a full-text index by its CREATE alone; and `done` last.
#[tokio::test]
async fn an_export_is_every_row_as_a_line_and_says_when_it_is_whole() {
    let dir = tempfile::tempdir().unwrap();
    let (root, data) = (dir.path().join("root"), dir.path().join("root/.data"));
    let owner = PersonId::new();
    let steps: &[&str] = &[
        Tally::MARKS,
        "CREATE TABLE tally_bytes (kept BLOB)",
        "CREATE VIRTUAL TABLE tally_search USING fts5(text)",
    ];
    // A registry is its kernel's: each start has its own.
    let open = |registry: &Registry| {
        Kernel::builder(&root, &data, owner)
            .module(Tally::with(steps))
            .registry(registry.clone())
            .open()
    };
    let kernel = open(&Registry::new()).await.unwrap();
    let work = create(&kernel, owner, "Work").await;
    let_go(kernel, &data, &[]).await;
    // Written beside the engine, as its tables would hold them: more marks
    // than a page, with some gone from the middle.
    let sql = sqlite(&data, &work);
    sql.execute_batch(
        "WITH RECURSIVE n(id) AS (SELECT 1 UNION ALL SELECT id + 1 FROM n WHERE id < 1203)
         INSERT INTO tally_marks (id) SELECT id FROM n;
         DELETE FROM tally_marks WHERE id IN (2, 500, 501);
         INSERT INTO tally_bytes (kept) VALUES (x'000102');
         INSERT INTO tally_search (text) VALUES ('a found note');",
    )
    .unwrap();
    drop(sql);

    let registry = Registry::new();
    let kernel = open(&registry).await.unwrap();
    let mut pieces = registry.export(work.id, "tally").await.unwrap();
    let mut files: Vec<(String, Vec<Value>)> = Vec::new();
    let mut done = Value::Null;
    while let Some(piece) = pieces.recv().await {
        if let Some(counts) = piece.get("done") {
            done = counts.clone();
            continue;
        }
        let (file, lines) = (
            piece["file"].as_str().unwrap(),
            piece["lines"].as_array().unwrap(),
        );
        match files.last_mut() {
            Some((last, kept)) if last == file => kept.extend(lines.iter().cloned()),
            _ => files.push((file.to_owned(), lines.clone())),
        }
    }
    let names: Vec<&str> = files.iter().map(|(file, _)| &**file).collect();
    assert_eq!(
        names,
        ["app.json", "tally_bytes.ndjson", "tally_marks.ndjson"]
    );
    let head = &files[0].1[0];
    assert_eq!((&head["id"], &head["ledger"]), (&json!("tally"), &json!(3)));
    let tables: Vec<&str> = (head["tables"].as_array().unwrap().iter())
        .map(|table| table["name"].as_str().unwrap())
        .collect();
    assert_eq!(tables, ["tally_bytes", "tally_marks", "tally_search"]);
    let index = head["tables"][2]["create"].as_str().unwrap();
    assert!(
        index.starts_with("CREATE VIRTUAL TABLE tally_search"),
        "{index}"
    );
    assert_eq!(files[1].1, [json!({ "kept": { "$base64": "AAEC" } })]);
    let marks: Vec<i64> = (files[2].1.iter())
        .map(|mark| mark["id"].as_i64().unwrap())
        .collect();
    let kept: Vec<i64> = (1..=1203)
        .filter(|id| ![2, 500, 501].contains(id))
        .collect();
    assert_eq!(marks, kept);
    let whole = json!({ "app.json": 1, "tally_bytes.ndjson": 1, "tally_marks.ndjson": 1200 });
    assert_eq!(done, whole);

    // A name that is no App's exports nothing.
    for name in ["kernel", "sqlite", "My App"] {
        let refused = registry.export(work.id, name).await.unwrap_err();
        assert_eq!(refused.code, Code::Invalid, "{name}");
    }
    drop(kernel);
}

/// What this machine's log says of its Projects after `after`: each fact
/// `changed` of `projects`, by its Project and what happened to it.
async fn told(kernel: &Kernel, owner: PersonId, after: i64) -> Vec<(ProjectId, ProjectChange)> {
    let person = Participant::Person(owner);
    let log = kernel.follow(person, kernel.machine().unwrap()).await;
    let filter = EventFilter {
        module: Some("projects".into()),
        ..Default::default()
    };
    let events = log.unwrap().events_after(after, filter, 100).await.unwrap();
    (events.into_iter())
        .map(|event| {
            assert_eq!(
                (event.kind.as_str(), event.version, event.author),
                (PROJECT_CHANGED, 1, person)
            );
            let said: ProjectChanged = serde_json::from_value(event.payload).unwrap();
            assert_eq!(event.subject, Some(said.project.to_string()));
            (said.project, said.change)
        })
        .collect()
}

/// The place `projects.listed` says its list is current at, which is the
/// machine's log's head.
async fn listed_at(kernel: &Kernel, owner: PersonId) -> i64 {
    let listed = projects(kernel, owner, "listed", Value::Null)
        .await
        .unwrap();
    let list = projects(kernel, owner, "list", Value::Null).await.unwrap();
    assert_eq!(listed["projects"], list);
    listed["at"].as_i64().unwrap()
}

/// ADR 0127 (WS9): who follows the Projects reads their list at a place in
/// this machine's log, and hears each change after it once.
#[tokio::test]
async fn each_change_of_a_project_is_said_once_in_the_machines_log() {
    let root = tempfile::tempdir().unwrap();
    own_top(root.path());
    let owner = PersonId::new();
    let person = Participant::Person(owner);
    let data = root.path().join(".data");
    let machine = root.path().join(".machine");
    let open = || {
        Kernel::builder(root.path(), &data, owner)
            .module(Desk)
            .machine(&machine)
            .open()
    };
    let kernel = open().await.unwrap();
    let start = listed_at(&kernel, owner).await;
    // What `act` made the log say, and the list is current after it.
    let said = async |kernel: &Kernel, method: &str, params: Value| {
        let before = listed_at(kernel, owner).await;
        let answer = projects(kernel, owner, method, params).await;
        let facts = told(kernel, owner, before).await;
        let after = listed_at(kernel, owner).await;
        let wrote = i64::try_from(facts.len()).unwrap();
        assert_eq!(after, before + wrote, "{method}");
        (answer, facts)
    };
    use ProjectChange::{Added, Located, Removed, Updated};

    // Made: said once, and the same command sent again says nothing.
    let command = CommandId::new();
    let work = create_project(&kernel, person, command, "Work")
        .await
        .unwrap();
    assert_eq!(told(&kernel, owner, start).await, [(work.id, Added)]);
    let again = create_project(&kernel, person, command, "Work")
        .await
        .unwrap();
    assert_eq!(again.id, work.id);
    assert_eq!(told(&kernel, owner, start).await, [(work.id, Added)]);

    // Renamed, pinned, archived and trusted otherwise: each once, and
    // what changes nothing says nothing.
    for change in [
        json!({ "name": "Play" }),
        json!({ "pinned": true }),
        json!({ "archived": true }),
    ] {
        let mut update = change.clone();
        update["project"] = json!(work.id);
        let (_, facts) = said(&kernel, "update", update.clone()).await;
        assert_eq!(facts, [(work.id, Updated)], "{change}");
        let (_, facts) = said(&kernel, "update", update).await;
        assert_eq!(facts, [], "{change}, again");
    }
    let trust = json!({ "project": work.id, "trusted": false });
    assert_eq!(
        said(&kernel, "trust", trust.clone()).await.1,
        [(work.id, Updated)]
    );
    assert_eq!(said(&kernel, "trust", trust).await.1, []);

    // Its folder added again brings it back from the archive, which is a
    // change; added once more, it is as it was.
    let folder = json!({ "folder": root.path().join("Work") });
    assert_eq!(
        said(&kernel, "add", folder.clone()).await.1,
        [(work.id, Updated)]
    );
    assert_eq!(said(&kernel, "add", folder).await.1, []);

    // A folder added, and a Thread's own Project in No Project.
    let other = root.path().join("elsewhere");
    std::fs::create_dir(&other).unwrap();
    let (added, facts) = said(&kernel, "add", json!({ "folder": other })).await;
    let added: ProjectSummary = serde_json::from_value(added.unwrap()).unwrap();
    assert_eq!(facts, [(added.id, Added)]);
    let (scratch, facts) = said(&kernel, "create", json!({ "scratch": true })).await;
    let scratch: ProjectSummary = serde_json::from_value(scratch.unwrap()).unwrap();
    assert_eq!(facts, [(scratch.id, Added)]);

    // A command refused says nothing, and a call never does.
    let (refused, facts) = said(&kernel, "update", json!({ "project": ProjectId::new() })).await;
    assert_eq!(refused.unwrap_err().code, Code::NotFound);
    assert_eq!(facts, []);

    // Removed: once; one already gone is what was asked for, and says
    // nothing.
    let remove = json!({ "project": added.id });
    assert_eq!(
        said(&kernel, "remove", remove.clone()).await.1,
        [(added.id, Removed)]
    );
    assert_eq!(said(&kernel, "remove", remove).await.1, []);

    // Its folder gone as the engine starts, it waits to be located: found,
    // it is said located, by the engine that found it.
    let_go(kernel, &data, &[&machine]).await;
    std::fs::rename(root.path().join("Work"), root.path().join("Moved")).unwrap();
    let kernel = open().await.unwrap();
    let locate = json!({ "project": work.id, "folder": root.path().join("Moved") });
    assert_eq!(
        said(&kernel, "locate", locate).await.1,
        [(work.id, Located)]
    );

    // An Agent's pass follows no log of the machine's, so hears none of it.
    let agent = Caller::agent(AgentId::new(), work.id);
    let followed = kernel.follow(agent, kernel.machine().unwrap()).await;
    assert_eq!(followed.err().unwrap().code, Code::Forbidden);
}

/// A kernel with no module of the machine's has no log to say it in: its
/// Projects change as before, and their list is current at 0.
#[tokio::test]
async fn with_no_log_of_the_machines_a_project_changes_and_nothing_is_said() {
    let root = tempfile::tempdir().unwrap();
    let (owner, notes) = (PersonId::new(), Notes::default());
    let kernel = open(root.path(), owner, &notes).await;
    assert_eq!(kernel.machine(), None);
    let work = create(&kernel, owner, "Work").await;
    let listed = projects(&kernel, owner, "listed", Value::Null)
        .await
        .unwrap();
    assert_eq!(listed["at"], 0);
    assert_eq!(listed["projects"][0]["id"], json!(work.id));
}

/// A Project keeps words for its Agents in its manifest (ADR 0165,
/// decision 5), which a module reads: blank ones are none, they hold up to
/// `WORDS_MOST` characters, and a Task in No Project has none.
#[tokio::test]
async fn a_project_keeps_words_for_its_agents() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let hears = Hears::default();
    let kernel = Kernel::builder(root.path(), root.path().join(".data"), owner)
        .module(hears.clone())
        .open()
        .await
        .unwrap();
    let project = create(&kernel, owner, "Web").await;
    let module = hears.projects.lock().unwrap()[0].clone();
    assert_eq!(module.instructions(), None);
    let say = |project: ProjectId, words: String| {
        let params = json!({ "project": project, "instructions": words });
        projects(&kernel, owner, "update", params)
    };
    let words = "Answer in Russian.";
    let said = say(project.id, format!("\n{words}\n\n")).await.unwrap();
    assert_eq!(said.get("instructions"), None, "not in the list's line");
    assert_eq!(module.instructions().unwrap(), words, "with no blank ends");
    let read = projects(
        &kernel,
        owner,
        "instructions",
        json!({ "project": project.id }),
    );
    assert_eq!(read.await.unwrap(), words, "as a window reads them");
    let manifest = root
        .path()
        .join(format!(".data/projects/{}/project.json", project.id));
    let kept: Value = serde_json::from_slice(&std::fs::read(&manifest).unwrap()).unwrap();
    assert_eq!(kept["instructions"], words);
    say(project.id, " \n".into()).await.unwrap();
    assert_eq!(module.instructions(), None, "blank is none");
    let long = "x".repeat(banda_kernel::WORDS_MOST + 1);
    assert_eq!(say(project.id, long).await.unwrap_err().code, Code::Invalid);
    let scratch = create_scratch(&kernel, owner, CommandId::new())
        .await
        .unwrap();
    let refused = say(scratch.id, words.into()).await.unwrap_err();
    assert_eq!(refused.code, Code::Invalid, "{refused:?}");
}

/// ADR 0179, decisions 1, 3 and 19: the members are the kernel's facts in
/// this machine's log, the log of its scope and of no network; a machine
/// whose log says none has its owner as its one admin, said once; and the
/// owner stays an admin (decision 22).
#[tokio::test]
async fn the_members_are_facts_of_this_machines_log_and_keep_an_admin() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let person = Participant::Person(owner);
    let (data, machine) = (root.path().join(".data"), root.path().join(".machine"));
    let open = || {
        Kernel::builder(root.path(), &data, owner)
            .module(Desk)
            .machine(&machine)
            .open()
    };
    let members = async |kernel: &Kernel, by: Participant, method: &str, params: Value| {
        let method = format!("members.{method}");
        let command = Some(CommandId::new());
        kernel.call(by, &method, None, command, params).await
    };
    let said = async |kernel: &Kernel, by: Participant| -> Vec<(Value, Participant)> {
        let log = kernel.follow(by, kernel.machine().unwrap()).await;
        let filter = EventFilter {
            module: Some("members".into()),
            ..Default::default()
        };
        let events = log.unwrap().events_after(0, filter, 100).await.unwrap();
        (events.into_iter())
            .map(|event| {
                assert_eq!((event.kind.as_str(), event.version), ("changed", 1));
                (event.payload, event.author)
            })
            .collect()
    };
    // The `at` the log gave the first fact of `who`: what their `since`
    // is, before a restart as after it (#2904).
    let first_at = async |kernel: &Kernel, by: Participant, who: PersonId| -> i64 {
        let log = kernel.follow(by, kernel.machine().unwrap()).await;
        let filter = EventFilter {
            module: Some("members".into()),
            ..Default::default()
        };
        let events = log.unwrap().events_after(0, filter, 100).await.unwrap();
        (events.into_iter())
            .find(|event| event.payload["person"] == json!(who))
            .expect("their first fact")
            .at
    };

    let roles = |list: &Value| -> Vec<(Value, Value)> {
        (list.as_array().unwrap().iter())
            .map(|one| (one["person"].clone(), one["role"].clone()))
            .collect()
    };

    // The owner is the one member, an admin, listed as the owner and said
    // once in the machine's log: as it first opened, and not again.
    let kernel = open().await.unwrap();
    let list = members(&kernel, person, "list", Value::Null).await.unwrap();
    let since = list[0]["since"].as_i64().expect("since when");
    assert_eq!(
        list,
        json!([{
            "person": owner, "role": "admin", "owner": true, "you": true, "since": since,
            "may": ["read", "write", "manage", "decide", "run", "trust", "administer"],
        }])
    );
    assert_eq!(since, first_at(&kernel, person, owner).await);
    let first = (json!({ "person": owner, "role": "admin" }), person);
    assert_eq!(said(&kernel, person).await, std::slice::from_ref(&first));
    let_go(kernel, &data, &[&machine]).await;
    let kernel = open().await.unwrap();
    assert_eq!(said(&kernel, person).await, std::slice::from_ref(&first));

    // The Person who set the machine up stays its admin (decision 22),
    // and a Person is no member by a role.
    for (method, params) in [
        ("role", json!({ "person": owner, "role": "member" })),
        ("remove", json!({ "person": owner })),
    ] {
        let refused = members(&kernel, person, method, params).await.unwrap_err();
        assert_eq!(refused.code, Code::Forbidden, "{method}");
        assert_eq!(
            refused.message,
            "The Person who set this machine up stays its admin: no one changes their role or \
             takes them out."
        );
    }
    let stranger = PersonId::new();
    let params = json!({ "person": stranger, "role": "viewer" });
    let refused = members(&kernel, person, "role", params).await.unwrap_err();
    assert_eq!(refused.code, Code::NotFound);
    // An Agent reads them; a Person who is none, nothing.
    let agent = Participant::Agent(AgentId::new());
    members(&kernel, agent, "list", Value::Null).await.unwrap();
    let params = json!({ "person": owner, "role": "admin" });
    let refused = members(&kernel, agent, "role", params).await.unwrap_err();
    assert_eq!(
        refused.message,
        "Only a Person changes who is a member of this machine."
    );
    let refused = (members(&kernel, Participant::Person(stranger), "list", Value::Null))
        .await
        .unwrap_err();
    assert_eq!(
        refused.message,
        "Only a member of this machine may do this."
    );
    let_go(kernel, &data, &[&machine]).await;

    // A second member, as an invitation will write them (S3): written by
    // hand in the machine's log, read as the kernel opens.
    write_role(&machine, owner, stranger, json!("viewer"));
    let kernel = open().await.unwrap();
    let viewer = Participant::Person(stranger);
    members(&kernel, viewer, "list", Value::Null).await.unwrap();
    let open_a_pane = (kernel.call(viewer, "desk.open", None, Some(CommandId::new()), json!({})))
        .await
        .unwrap_err();
    assert_eq!(
        open_a_pane.message,
        "A viewer of this machine reads, and changes nothing."
    );
    let params = json!({ "person": owner, "role": "viewer" });
    let refused = members(&kernel, viewer, "role", params).await.unwrap_err();
    assert_eq!(refused.code, Code::Forbidden);

    // An admin changes them: said in the log, by them, and so read again.
    let params = json!({ "person": stranger, "role": "admin" });
    members(&kernel, person, "role", params).await.unwrap();
    // The owner stays an admin (decision 22): another admin neither makes
    // them less nor takes them out.
    let admin = viewer;
    for (method, params) in [
        ("role", json!({ "person": owner, "role": "member" })),
        ("remove", json!({ "person": owner })),
    ] {
        let refused = members(&kernel, admin, method, params).await.unwrap_err();
        assert_eq!(refused.code, Code::Forbidden, "{method}");
    }
    let list = members(&kernel, admin, "list", Value::Null).await.unwrap();
    let both = [
        (json!(owner), json!("admin")),
        (json!(stranger), json!("admin")),
    ];
    assert_eq!(roles(&list), both);
    // Who brought them, and since when, is their first fact's: the
    // owner's, who wrote it, whom the table of names still names.
    assert_eq!(list[1]["invited_by"], json!(owner), "{list}");
    assert_eq!(list[1]["you"], true, "{list}");
    let theirs = first_at(&kernel, admin, stranger).await;
    assert_eq!(list[1]["since"], json!(theirs), "{list}");
    let_go(kernel, &data, &[&machine]).await;

    // Facts an engine before decision 22 wrote that made the owner less:
    // they are read as an admin all the same.
    write_role(&machine, stranger, owner, json!(null));
    let kernel = open().await.unwrap();
    let list = members(&kernel, admin, "list", Value::Null).await.unwrap();
    assert_eq!(roles(&list), both);
    members(&kernel, person, "list", Value::Null).await.unwrap();
    let changes: Vec<Value> = said(&kernel, admin)
        .await
        .into_iter()
        .map(|(said, _)| said)
        .collect();
    // The engine wrote nothing of its own about the owner: the facts stay
    // as they were.
    assert_eq!(
        changes[2..],
        [
            json!({ "person": stranger, "role": "admin" }),
            json!({ "person": owner, "role": null }),
        ]
    );
    // Brought by no one, since their first fact.
    assert_eq!(list[0]["invited_by"], Value::Null, "{list}");
    assert_eq!(list[0]["since"], json!(since), "{list}");

    // Another member taken out loses the machine at once.
    let removed = json!({ "person": stranger });
    members(&kernel, person, "remove", removed).await.unwrap();
    let refused = members(&kernel, admin, "list", Value::Null)
        .await
        .unwrap_err();
    assert_eq!(refused.code, Code::Forbidden);

    // The owner names themselves (#2771), kept as their own fact and read
    // again as the kernel opens: not blank, and not by an Agent.
    let blank = members(&kernel, person, "name", json!({ "name": "  " })).await;
    assert_eq!(blank.unwrap_err().code, Code::Invalid);
    let by_agent = members(&kernel, agent, "name", json!({ "name": "Bot" })).await;
    assert_eq!(by_agent.unwrap_err().code, Code::Forbidden);
    let named = members(&kernel, person, "name", json!({ "name": " Roma " })).await;
    assert_eq!(named.unwrap()["name"], "Roma");
    let_go(kernel, &data, &[&machine]).await;
    let kernel = open().await.unwrap();
    let list = members(&kernel, person, "list", Value::Null).await.unwrap();
    assert_eq!(list[0]["name"], "Roma", "{list}");
    assert_eq!(list[0]["role"], "admin", "{list}");
}

/// Every record says where it came from (ADR 0190): what an Agent's call
/// wrote, its fact and its receipt, says the call, the member it acts for,
/// its session, its subject and its command; what the engine wrote of its
/// own, as it settled an effect, says the engine.
#[tokio::test]
async fn a_record_says_where_it_came_from() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let person = Participant::Person(owner);
    let data = root.path().join(".data");
    let notes = Notes::default();
    (notes.script.lock().unwrap()).push_back(Outcome::Fail("the feed is gone".into()));
    let kernel = Kernel::builder(root.path(), &data, owner)
        .module(notes.clone())
        .module(Desk)
        .starters(notes.clone())
        .machine(root.path().join(".machine"))
        .open()
        .await
        .unwrap();
    let work = create(&kernel, owner, "Work").await;
    let address = serve(&kernel, owner).await;
    let task = Uuid::now_v7();
    (notes.started.lock().unwrap()).insert(task, owner);
    let ask = json!({ "agent": AgentId::new(), "thread": task });
    let pass = (kernel.call(person, "notes.pass", Some(work.id), None, ask))
        .await
        .unwrap();
    let hello = json!({ "type": "hello", "protocol": 1, "token": pass });
    let mut socket = connect(address, hello).await.0;
    let command = CommandId::new();
    let frame = json!({
        "type": "call", "id": 1, "method": "notes.add", "project": work.id,
        "command": command, "params": { "text": "by a call" }
    });
    socket.send(Message::text(frame.to_string())).await.unwrap();
    let answered = next(&mut socket).await;
    assert!(answered["error"].is_null(), "{answered}");
    eventually(|| async { kinds(&kernel, &work).await.contains(&"lost".to_owned()) }).await;

    let project = kernel.project(work.id).await.unwrap();
    let events = project
        .events_after(0, Default::default(), 100)
        .await
        .unwrap();
    let source_of = |kind: &str| {
        let event = events.iter().find(|event| event.kind == kind).unwrap();
        serde_json::to_value(&event.source).unwrap()
    };
    let called = source_of("added");
    assert_eq!(called["by"], "call", "{called}");
    assert_eq!(called["member"], json!(owner), "{called}");
    assert_eq!(called["subject"], json!(task), "{called}");
    assert_eq!(called["command"], json!(command), "{called}");
    assert!(called["session"].is_string(), "{called}");
    assert!(
        called.get("device").is_none(),
        "no door opened it: {called}"
    );
    assert_eq!(source_of("lost"), json!({ "by": "engine" }));

    // Its receipt says the same, but for the command it is.
    let path = data.join(format!("projects/{}/project.sqlite3", work.id));
    let sql = rusqlite::Connection::open(path).unwrap();
    let kept: String = sql
        .query_row(
            "SELECT source FROM kernel_receipts WHERE command = ?1",
            [command.to_string()],
            |row| row.get(0),
        )
        .unwrap();
    let mut said = called.clone();
    said.as_object_mut().unwrap().remove("command");
    assert_eq!(serde_json::from_str::<Value>(&kept).unwrap(), said);
}

#[tokio::test]
async fn an_agent_stands_as_the_person_who_started_its_task_and_one_of_no_task_as_a_member() {
    let root = tempfile::tempdir().unwrap();
    own_top(root.path());
    let owner = PersonId::new();
    let person = Participant::Person(owner);
    let (data, machine) = (root.path().join(".data"), root.path().join(".machine"));
    let notes = Notes::default();
    let open = || {
        Kernel::builder(root.path(), &data, owner)
            .module(notes.clone())
            .module(Desk)
            .starters(notes.clone())
            .machine(&machine)
            .open()
    };
    let kernel = open().await.unwrap();
    let work = create(&kernel, owner, "Work").await;
    let_go(kernel, &data, &[&machine]).await;
    // A second member, as an invitation will write them (S3b).
    let max = PersonId::new();
    write_role(&machine, owner, max, json!("member"));
    let kernel = open().await.unwrap();
    let address = serve(&kernel, owner).await;
    let (owners_task, maxs_task) = (Uuid::now_v7(), Uuid::now_v7());
    (notes.started.lock().unwrap()).extend([(owners_task, owner), (maxs_task, max)]);
    let session = async |thread: Option<Uuid>| {
        let ask = json!({ "agent": AgentId::new(), "thread": thread });
        let command = None;
        let pass = (kernel.call(person, "notes.pass", Some(work.id), command, ask))
            .await
            .unwrap();
        let hello = json!({ "type": "hello", "protocol": 1, "token": pass });
        connect(address, hello).await.0
    };
    let ask = async |socket: &mut Socket, method: &str| -> Value {
        let frame = json!({
            "type": "call", "id": 1, "method": method, "project": work.id,
            "command": CommandId::new(), "params": { "text": "x" }
        });
        socket.send(Message::text(frame.to_string())).await.unwrap();
        next(socket).await
    };

    // The owner's Task administers, as its Person does in a Project they
    // trust.
    let mut owners = session(Some(owners_task)).await;
    assert!(ask(&mut owners, "notes.admin").await["error"].is_null());
    // Who wrote to it cannot be read, as a member just did: access fails
    // closed, and the call runs nothing, to be tried again (#3374).
    notes.unread.store(true, Ordering::SeqCst);
    (notes.wrote.lock().unwrap()).insert(owners_task, vec![max]);
    let busy = ask(&mut owners, "notes.admin").await;
    assert_eq!(busy["error"]["code"], "busy", "{busy}");
    // Read again, it stands as the member who wrote.
    notes.unread.store(false, Ordering::SeqCst);
    let refused = ask(&mut owners, "notes.admin").await;
    assert_eq!(
        refused["error"]["message"],
        "Only the owner or an admin of this machine changes this."
    );
    assert!(ask(&mut owners, "notes.add").await["error"].is_null());
    // A Harness process's shell names no Task, so no one it acts for is
    // known: with two members, it is no more than a member (#2813).
    let mut shared = session(None).await;
    assert!(ask(&mut shared, "notes.add").await["error"].is_null());
    let refused = ask(&mut shared, "notes.admin").await;
    assert_eq!(
        refused["error"]["message"],
        "Only the owner or an admin of this machine changes this."
    );
    // A member's Task works, and does not administer.
    let mut maxs = session(Some(maxs_task)).await;
    assert!(ask(&mut maxs, "notes.add").await["error"].is_null());
    let refused = ask(&mut maxs, "notes.admin").await;
    assert_eq!(
        refused["error"]["message"],
        "Only the owner or an admin of this machine changes this."
    );
    // Removed, the member's Agent has nothing at once: on its very next
    // call, with the pass it holds.
    let params = json!({ "person": max });
    let command = Some(CommandId::new());
    (kernel.call(person, "members.remove", None, command, params))
        .await
        .unwrap();
    let refused = ask(&mut maxs, "notes.add").await;
    assert_eq!(
        refused["error"]["message"],
        "Only a member of this machine may do this."
    );
    // The owner alone again: the shared shell stands as the owner, as on a
    // machine of one Person.
    assert!(ask(&mut shared, "notes.admin").await["error"].is_null());
}

/// A window is its Person's: an Agent's ask goes to the window of the
/// Person who started its Task, as `Members::own` says, and never to
/// another member's (#3375). That one, not the member who wrote to it
/// last, whom it stands as for its rights (#3374).
#[tokio::test]
async fn an_agents_ask_goes_only_to_the_window_of_the_person_who_started_its_task() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let person = Participant::Person(owner);
    let (data, machine) = (root.path().join(".data"), root.path().join(".machine"));
    let notes = Notes::default();
    let open = || {
        Kernel::builder(root.path(), &data, owner)
            .module(notes.clone())
            .module(Desk)
            .starters(notes.clone())
            .machine(&machine)
            .open()
    };
    let kernel = open().await.unwrap();
    let work = create(&kernel, owner, "Work").await;
    let_go(kernel, &data, &[&machine]).await;
    let max = PersonId::new();
    write_role(&machine, owner, max, json!("member"));
    let kernel = open().await.unwrap();
    let address = serve(&kernel, owner).await;
    let (owners_task, maxs_task) = (Uuid::now_v7(), Uuid::now_v7());
    (notes.started.lock().unwrap()).extend([(owners_task, owner), (maxs_task, max)]);
    // The member wrote to the owner's Task: it stands as a member now.
    (notes.wrote.lock().unwrap()).insert(owners_task, vec![max]);
    let session = async |thread: Option<Uuid>| {
        let ask = json!({ "agent": AgentId::new(), "thread": thread });
        let pass = (kernel.call(person, "notes.pass", Some(work.id), None, ask))
            .await
            .unwrap();
        let hello = json!({ "type": "hello", "protocol": 1, "token": pass });
        connect(address, hello).await.0
    };
    async fn say(socket: &mut Socket, frame: Value) {
        socket.send(Message::text(frame.to_string())).await.unwrap();
    }
    let show = |id: u64| json!({ "type": "call", "id": id, "method": "notes.show", "project": work.id, "params": {} });
    // Only the owner's window is open.
    let hello = json!({ "type": "hello", "protocol": 1, "token": "secret" });
    let (mut window, _) = connect(address, hello).await;
    let requests = json!({ "type": "stream", "id": 1, "method": "window.requests" });
    say(&mut window, requests).await;
    assert_eq!(next(&mut window).await["ok"]["stream"], 1);

    // The member's Agent finds no window of theirs, though the owner's is
    // open, and the owner's window hears nothing of it.
    let mut maxs = session(Some(maxs_task)).await;
    say(&mut maxs, show(1)).await;
    let refused = next(&mut maxs).await;
    assert_eq!(refused["error"]["message"], "Banda's window is not open.");
    // A shell of no Task is no one's: refused, saying what to do.
    let mut shared = session(None).await;
    say(&mut shared, show(1)).await;
    let refused = next(&mut shared).await;
    let said = refused["error"]["message"].as_str().unwrap();
    assert!(
        said.starts_with("This Agent's Person is not known"),
        "{said}"
    );
    assert!(said.contains("call from the Agent's own session"), "{said}");
    // The owner's Task asks the owner's window, the member's writing
    // notwithstanding; the first request it hears is this one.
    let mut owners = session(Some(owners_task)).await;
    say(&mut owners, show(2)).await;
    let piece = next(&mut window).await;
    assert_eq!(piece["data"]["method"], "notes.show");
    let answer = json!({
        "type": "call", "id": 2, "method": "window.answer",
        "params": { "request": piece["data"]["id"], "ok": "shown" }
    });
    say(&mut window, answer).await;
    assert_eq!(next(&mut window).await["ok"], Value::Null);
    assert_eq!(next(&mut owners).await["ok"], "shown");
}

/// A machine of `owner`, with `notes`, a Project, and Max, a member beside
/// them.
async fn beside_max(
    root: &Path,
    owner: PersonId,
    notes: &Notes,
) -> (Arc<Kernel>, ProjectSummary, PersonId) {
    let (data, machine) = (root.join(".data"), root.join(".machine"));
    let open = || {
        Kernel::builder(root, &data, owner)
            .module(notes.clone())
            .module(Desk)
            .starters(notes.clone())
            .machine(&machine)
            .open()
    };
    let kernel = open().await.unwrap();
    let work = create(&kernel, owner, "Work").await;
    let_go(kernel, &data, &[&machine]).await;
    let max = PersonId::new();
    write_role(&machine, owner, max, json!("member"));
    (open().await.unwrap(), work, max)
}

/// A session of an Agent whose Task in `project` `person` started.
async fn agent_of(
    kernel: &Arc<Kernel>,
    owner: PersonId,
    project: ProjectId,
    notes: &Notes,
    person: PersonId,
) -> Socket {
    let task = Uuid::now_v7();
    notes.started.lock().unwrap().insert(task, person);
    let ask = json!({ "agent": AgentId::new(), "thread": task });
    let owns = Participant::Person(owner);
    let pass = kernel.call(owns, "notes.pass", Some(project), None, ask);
    let hello = json!({ "type": "hello", "protocol": 1, "token": pass.await.unwrap() });
    connect(serve(kernel, owner).await, hello).await.0
}

/// A Person's own fact waits for a read of who wrote to an Agent's Task
/// that fails for a moment, also where that Task was never read: the Agent
/// hears it then, and is not passed over. Where the read goes on failing,
/// it is told to read anew.
#[tokio::test]
async fn an_agent_hears_its_persons_own_once_who_wrote_is_read() {
    let root = tempfile::tempdir().unwrap();
    let (owner, notes) = (PersonId::new(), Notes::default());
    let person = Participant::Person(owner);
    let (kernel, work, max) = beside_max(root.path(), owner, &notes).await;
    let mark = async |whose: PersonId| {
        let (command, whose) = (Some(CommandId::new()), json!({ "person": whose }));
        let marked = kernel.call(person, "notes.mark", Some(work.id), command, whose);
        marked.await.unwrap();
    };
    mark(owner).await;
    mark(max).await;

    notes.unread.store(true, Ordering::SeqCst);
    let mut maxs = agent_of(&kernel, owner, work.id, &notes, max).await;
    let follow = json!({
        "type": "subscribe", "id": 1, "project": work.id, "after": 0,
        "filter": { "kinds": ["marked"] }
    });
    say(&mut maxs, follow).await;
    assert_eq!(next(&mut maxs).await["ok"]["subscription"], 1);
    let early = tokio::time::timeout(Duration::from_millis(300), next(&mut maxs)).await;
    assert!(early.is_err(), "{early:?}");
    notes.unread.store(false, Ordering::SeqCst);
    let heard = next(&mut maxs).await;
    assert_eq!(heard["event"]["payload"]["person"], json!(max), "{heard}");

    notes.unread.store(true, Ordering::SeqCst);
    mark(max).await;
    let ended = next(&mut maxs).await;
    assert_eq!(ended["type"], "resync", "{ended}");
}

/// A follower that asks how far it passed the log is told so the same
/// whatever of the log it may not hear: another Person's own fact counts
/// as passed, as one its filter does not match (#4865).
#[tokio::test]
async fn a_follower_passes_what_it_may_not_hear_as_what_it_does_not_match() {
    let root = tempfile::tempdir().unwrap();
    let (owner, notes) = (PersonId::new(), Notes::default());
    let person = Participant::Person(owner);
    let (kernel, work, max) = beside_max(root.path(), owner, &notes).await;
    let mark = async |whose: PersonId| {
        let (command, whose) = (Some(CommandId::new()), json!({ "person": whose }));
        let marked = kernel.call(person, "notes.mark", Some(work.id), command, whose);
        marked.await.unwrap();
    };
    let many = async |count: u64| {
        let (command, many) = (Some(CommandId::new()), json!({ "count": count }));
        let wrote = kernel.call(person, "notes.many", Some(work.id), command, many);
        wrote.await.unwrap();
    };
    let hello = json!({ "type": "hello", "protocol": 1, "token": "secret" });
    let (mut owners, _) = connect(serve(&kernel, owner).await, hello).await;
    let follow = json!({
        "type": "subscribe", "id": 1, "project": work.id, "after": 0,
        "filter": { "kinds": ["marked"] }, "passed": true
    });
    say(&mut owners, follow).await;
    assert_eq!(next(&mut owners).await["ok"]["subscription"], 1);
    let caught_up = next(&mut owners).await;
    assert_eq!(caught_up["type"], "passed", "{caught_up}");
    let start = caught_up["at"].as_i64().unwrap();
    let passed = |at: i64| json!({ "type": "passed", "subscription": 1, "at": at });

    // A thousand events on, one of them Max's own: passed, and not heard.
    mark(max).await;
    many(999).await;
    assert_eq!(next(&mut owners).await, passed(start + 1_000));
    // A thousand none of which it may hear: passed alike.
    many(1_000).await;
    assert_eq!(next(&mut owners).await, passed(start + 2_000));
    // Its Person's own is heard.
    mark(owner).await;
    let heard = next(&mut owners).await;
    assert_eq!(heard["event"]["seq"], start + 2_001, "{heard}");
}

#[tokio::test]
async fn an_agent_hears_its_project_no_more_once_its_person_is_taken_out() {
    let root = tempfile::tempdir().unwrap();
    let (owner, notes) = (PersonId::new(), Notes::default());
    let person = Participant::Person(owner);
    let (kernel, work, max) = beside_max(root.path(), owner, &notes).await;
    let mut maxs = agent_of(&kernel, owner, work.id, &notes, max).await;
    let follow = json!({ "type": "subscribe", "id": 1, "project": work.id, "after": 0 });
    say(&mut maxs, follow).await;
    assert_eq!(next(&mut maxs).await["ok"]["subscription"], 1);

    let out = json!({ "person": max });
    let command = Some(CommandId::new());
    let removed = kernel.call(person, "members.remove", None, command, out);
    removed.await.unwrap();
    let ended = loop {
        let frame = next(&mut maxs).await;
        if frame["type"] != "event" {
            break frame;
        }
    };
    assert_eq!(ended["id"], 1, "{ended}");
    assert_eq!(ended["error"]["code"], "forbidden", "{ended}");
}

#[async_trait::async_trait]
impl banda_kernel::Starters for Notes {
    fn module(&self) -> &'static str {
        "notes"
    }

    async fn acts_for(
        &self,
        _project: &ModuleProject,
        _agent: AgentId,
        thread: Option<Uuid>,
    ) -> Result<Option<(Uuid, Vec<Option<PersonId>>)>, Error> {
        if self.unread.load(Ordering::SeqCst) {
            return Err(Error::Closed);
        }
        let Some(thread) = thread else {
            return Ok(None);
        };
        let started = self.started.lock().unwrap().get(&thread).copied();
        let wrote = self.wrote.lock().unwrap().get(&thread).cloned();
        let wrote = wrote.into_iter().flatten().map(Some);
        Ok(Some((
            thread,
            std::iter::once(started).chain(wrote).collect(),
        )))
    }
}

/// Answers where a path its caller names is, as the kernel's guard reads
/// it: `reach` as the files module asks before it reads, `machine` as a
/// module of the machine asks.
struct Paths;

#[async_trait::async_trait]
impl Module for Paths {
    fn name(&self) -> &'static str {
        "paths"
    }

    fn migrations(&self) -> &'static [&'static str] {
        &[]
    }

    fn right(&self, method: &str) -> Option<Right> {
        matches!(method, "reach" | "machine").then_some(Right::Read)
    }

    fn kind(&self, method: &str) -> Option<Kind> {
        matches!(method, "reach" | "machine").then_some(Kind::Call)
    }

    async fn call(&self, call: Call, method: &str, params: Value) -> Result<Value, Refusal> {
        let asked = params["path"].as_str().unwrap_or_default();
        let reach = match method {
            "machine" => banda_kernel::Reach::of_machine(&call, asked).await?,
            _ => banda_kernel::Reach::of(&call, asked)?,
        };
        Ok(json!(reach.path()))
    }
}

/// P3-6 (#3112): a path outside a Project's folder is the machine's own,
/// named by its admin alone; a member, a viewer and an Agent reach only
/// inside the folder of the Project they call in.
#[tokio::test]
async fn only_an_admin_names_a_path_outside_a_project_s_folder() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let (data, machine) = (root.path().join(".data"), root.path().join(".machine"));
    let open = || {
        Kernel::builder(root.path(), &data, owner)
            .module(Paths)
            .module(Desk)
            .machine(&machine)
            .open()
    };
    let kernel = open().await.unwrap();
    let project = create(&kernel, owner, "Work").await;
    std::fs::write(Path::new(&project.folder).join("notes.md"), "mine").unwrap();
    let_go(kernel, &data, &[&machine]).await;
    // A member and a viewer, as an invitation writes them.
    let (member, viewer) = (PersonId::new(), PersonId::new());
    write_role(&machine, owner, member, json!("member"));
    write_role(&machine, owner, viewer, json!("viewer"));
    let kernel = open().await.unwrap();
    let outside = root.path().join("secret.txt");
    std::fs::write(&outside, "the machine's").unwrap();
    let asks = async |by: PersonId, method: &str, path: &Path| {
        let params = json!({ "path": path });
        (kernel.call(
            Participant::Person(by),
            method,
            Some(project.id),
            None,
            params,
        ))
        .await
    };
    let reach = async |by: PersonId, path: &Path| asks(by, "paths.reach", path).await;

    for path in [outside.as_path(), Path::new("../secret.txt")] {
        reach(owner, path)
            .await
            .expect("its admin names the machine's own");
    }
    asks(owner, "paths.machine", &outside)
        .await
        .expect("its admin names a path to a module of the machine");
    for person in [member, viewer] {
        let refused = asks(person, "paths.machine", &outside).await.unwrap_err();
        assert_eq!(refused.code, Code::Forbidden, "{refused:?}");
        assert!(refused.message.contains("Only an admin of this machine"));
        for path in [outside.as_path(), Path::new("../secret.txt")] {
            let refused = reach(person, path).await.unwrap_err();
            assert_eq!(refused.code, Code::Forbidden, "{refused:?}");
            assert!(
                refused
                    .message
                    .contains("Only an admin of this machine names a path outside"),
                "{refused:?}"
            );
        }
        let inside = reach(person, Path::new("notes.md")).await.unwrap();
        let file = dunce::canonicalize(Path::new(&project.folder).join("notes.md")).unwrap();
        assert_eq!(inside, json!(file), "inside the Project's folder");
    }
}

/// One who only reads reaches a Project's files, `.env` among them, and
/// none inside a `.git` folder of it, the repository's own, however the
/// path leads there (#3418; Roma, 2026-12-17). A member reaches them.
#[tokio::test]
async fn one_who_only_reads_opens_nothing_of_a_repositorys_own_folder() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let (data, machine) = (root.path().join(".data"), root.path().join(".machine"));
    let open = || {
        Kernel::builder(root.path(), &data, owner)
            .module(Paths)
            .module(Desk)
            .machine(&machine)
            .open()
    };
    let kernel = open().await.unwrap();
    let project = create(&kernel, owner, "Work").await;
    let folder = Path::new(&project.folder);
    for file in [".env", ".git/config", "sub/.git/config", "notes.md"] {
        std::fs::create_dir_all(folder.join(file).parent().unwrap()).unwrap();
        std::fs::write(folder.join(file), "x").unwrap();
    }
    #[cfg(unix)]
    std::os::unix::fs::symlink(".git/config", folder.join("config")).unwrap();
    let_go(kernel, &data, &[&machine]).await;
    let (member, viewer) = (PersonId::new(), PersonId::new());
    write_role(&machine, owner, member, json!("member"));
    write_role(&machine, owner, viewer, json!("viewer"));
    let kernel = open().await.unwrap();
    let reach = async |by: PersonId, path: &str| {
        let params = json!({ "path": path });
        (kernel.call(
            Participant::Person(by),
            "paths.reach",
            Some(project.id),
            None,
            params,
        ))
        .await
    };
    let mut gits = vec![
        ".git",
        ".git/config",
        "sub/.git/config",
        "sub/../.git/config",
    ];
    if cfg!(unix) {
        gits.push("config");
    }
    for path in [".env", "notes.md"] {
        reach(viewer, path)
            .await
            .expect("one who only reads reads the Project's files");
    }
    for path in &gits {
        let refused = reach(viewer, path).await.unwrap_err();
        assert_eq!(refused.code, Code::Forbidden, "{path}: {refused:?}");
        assert!(refused.message.contains("repository's own"), "{refused:?}");
    }
    for path in &gits {
        reach(member, path)
            .await
            .expect("a member reaches the repository's own files");
    }
}

/// A kernel call's future stays small enough for Windows' test threads: at
/// 6,056 bytes their stack overflowed (#3302). The kernel's own methods,
/// `projects.*`, are boxed where `Kernel::call` sends them, so their growth
/// stays out of it; a branch that grows it past this is boxed the same way.
#[tokio::test]
async fn a_kernel_calls_future_fits_the_stack_of_windows() {
    let root = tempfile::tempdir().unwrap();
    let (owner, notes) = (PersonId::new(), Notes::default());
    let kernel = open(root.path(), owner, &notes).await;
    let call = kernel.call(
        Participant::Person(owner),
        "projects.list",
        None,
        None,
        Value::Null,
    );
    let size = std::mem::size_of_val(&call);
    assert!(size <= 6_000, "a call's future holds {size} bytes");
}
