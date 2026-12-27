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

#[path = "../common/mod.rs"]
mod common;
#[path = "../roles/mod.rs"]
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
            "pass" | "whose" | "known" => Some(Right::Read),
            "show" => Some(Right::Read),
            _ => None,
        }
    }

    fn kind(&self, method: &str) -> Option<Kind> {
        match method {
            "add" | "mark" | "many" | "purge" | "stamp" | "linger" | "post" | "give" | "hand" => {
                Some(Kind::Command)
            }
            "list" | "pass" | "whose" | "known" | "show" | "touch" | "type" | "admin" => {
                Some(Kind::Call)
            }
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
            // Who a Person its rows name is, as the module asks the kernel.
            "known" => Ok(json!(
                (call.project().known(decode(params["person"].clone())?))
                    .map(|(owner, member, _)| (owner, member))
            )),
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

    async fn run(&self, project: ModuleProject, effect: Effect) -> Outcome {
        if effect.kind == "project.packs" {
            // What it keeps for this machine alone goes in the Project's
            // file at another place; at its own it stays out all the same.
            let into = PathBuf::from(effect.payload["into"].as_str().unwrap());
            let kept = project.data().join("notes-here/cache");
            for at in ["files/a/b", "notes-here"] {
                if kept.exists() {
                    std::fs::create_dir_all(into.join(at)).unwrap();
                    std::fs::copy(&kept, into.join(at).join("cache")).unwrap();
                }
            }
            return Outcome::Done;
        }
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
        published = { published = true }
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

mod api_passes;
mod backup_move;
mod commands_effects;
mod listeners;
mod members;
mod modules;
mod projects;
mod refused_files;
mod turns;
mod words_that_came;

/// The notes of the Project `id` on `kernel`, as `by` reads them.
async fn notes_of(kernel: &Kernel, by: Participant, id: ProjectId) -> Value {
    let listed = kernel.call(by, "notes.list", Some(id), None, Value::Null);
    listed.await.unwrap()["items"].clone()
}

async fn open_posts(root: &Path, owner: PersonId, posts: &Posts) -> Arc<Kernel> {
    Kernel::builder(root, root.join(".data"), owner)
        .module(posts.clone())
        .sealer(Phrased(host_of(root)))
        .open()
        .await
        .unwrap()
}

/// Whether a Project's summary says that the words it came with wait.
fn words_wait(listed: &ProjectSummary) -> bool {
    let said = serde_json::to_value(listed).unwrap();
    said.get("instructions_wait") == Some(&json!(true))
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

/// The Project's SQLite, opened beside the engine's.
fn sqlite(data: &Path, project: &ProjectSummary) -> rusqlite::Connection {
    let path = data.join(format!("projects/{}/project.sqlite3", project.id));
    rusqlite::Connection::open(path).unwrap()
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

/// Whether `result` was refused with `code`.
fn refused<T>(result: Result<T, Error>, code: Code) -> bool {
    matches!(result, Err(Error::Refused(refused)) if refused.code == code)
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
