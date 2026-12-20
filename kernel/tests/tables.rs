//! Each module reaches only its own tables (ADR 0062, decision 5; ADR 0085,
//! decisions 10 and 12): the kernel's authorizer, through its interface,
//! with real SQLite in a temporary folder.

use banda_kernel::{
    Call, Code, CommandId, Error, EventFilter, Kernel, KernelBuilder, Kind, Module, ModuleProject,
    Participant, PersonId, ProjectSummary, Refusal, Right,
};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// A fact by its kind's string, at version 1, as a fake part writes
/// another part's: a test's own declaration ([`banda_kernel::Declared`]).
struct Raw<'a>(&'a str, &'a Value);

impl banda_kernel::Declared for Raw<'_> {
    fn declared(self) -> Result<(String, u32, Value), banda_kernel::Error> {
        Ok((self.0.to_owned(), 1, self.1.clone()))
    }
}

/// A stand-in for the agents module: its Threads in `agents_threads`, and
/// `start`, a command that starts one.
struct Agents;

#[async_trait::async_trait]
impl Module for Agents {
    fn name(&self) -> &'static str {
        "agents"
    }

    fn migrations(&self) -> &'static [&'static str] {
        &["CREATE TABLE agents_threads (id INTEGER PRIMARY KEY, title TEXT NOT NULL)"]
    }

    fn right(&self, method: &str) -> Option<Right> {
        (method == "start").then_some(Right::Write)
    }

    fn kind(&self, method: &str) -> Option<Kind> {
        (method == "start").then_some(Kind::Command)
    }

    async fn call(&self, call: Call, _: &str, _: Value) -> Result<Value, Refusal> {
        let author = call.participant();
        call.command(move |tx| {
            tx.sql()
                .execute("INSERT INTO agents_threads (title) VALUES ('first')", [])?;
            tx.enqueue("title", "thread", &json!({}))?;
            tx.say(Raw("thread.started", &json!({})), None, author)?;
            Ok(Value::Null)
        })
        .await
    }
}

/// The agents module once its id is `threads`: the same steps, tables and
/// command, and the id it had before (ADR 0085, decision 12). It keeps
/// each Project it opens in, for a test to read its log.
#[derive(Clone, Default)]
struct Threads {
    projects: Arc<Mutex<Vec<ModuleProject>>>,
}

#[async_trait::async_trait]
impl Module for Threads {
    fn name(&self) -> &'static str {
        "threads"
    }

    fn was(&self) -> &'static [&'static str] {
        &["agents"]
    }

    fn legacy_prefixes(&self) -> &'static [&'static str] {
        &["agents"]
    }

    fn migrations(&self) -> &'static [&'static str] {
        // The step it had, and one it grew since.
        &[
            "CREATE TABLE agents_threads (id INTEGER PRIMARY KEY, title TEXT NOT NULL)",
            "CREATE TABLE threads_marks (thread INTEGER NOT NULL)",
        ]
    }

    fn right(&self, method: &str) -> Option<Right> {
        Agents.right(method)
    }

    fn kind(&self, method: &str) -> Option<Kind> {
        Agents.kind(method)
    }

    async fn opened(&self, project: ModuleProject) -> Result<(), Error> {
        self.projects.lock().unwrap().push(project);
        Ok(())
    }

    async fn call(&self, call: Call, method: &str, params: Value) -> Result<Value, Refusal> {
        Agents.call(call, method, params).await
    }
}

/// A module that keeps each Project it opens in, for a test to read and
/// write as it; `peek` is a command that reads the kernel's receipts.
#[derive(Clone)]
struct Spy {
    name: &'static str,
    legacy: &'static [&'static str],
    migrations: &'static [&'static str],
    projects: Arc<Mutex<Vec<ModuleProject>>>,
}

impl Spy {
    fn new(
        name: &'static str,
        legacy: &'static [&'static str],
        migrations: &'static [&'static str],
    ) -> Spy {
        Spy {
            name,
            legacy,
            migrations,
            projects: Default::default(),
        }
    }

    /// The spy, with a table of its own.
    fn with_notes() -> Spy {
        Spy::new("spy", &[], &["CREATE TABLE spy_notes (text TEXT NOT NULL)"])
    }

    fn project(&self) -> ModuleProject {
        self.projects.lock().unwrap()[0].clone()
    }
}

#[async_trait::async_trait]
impl Module for Spy {
    fn name(&self) -> &'static str {
        self.name
    }

    fn legacy_prefixes(&self) -> &'static [&'static str] {
        self.legacy
    }

    fn migrations(&self) -> &'static [&'static str] {
        self.migrations
    }

    fn right(&self, method: &str) -> Option<Right> {
        (method == "peek").then_some(Right::Write)
    }

    fn kind(&self, method: &str) -> Option<Kind> {
        (method == "peek").then_some(Kind::Command)
    }

    async fn opened(&self, project: ModuleProject) -> Result<(), Error> {
        self.projects.lock().unwrap().push(project);
        Ok(())
    }

    async fn call(&self, call: Call, _: &str, _: Value) -> Result<Value, Refusal> {
        let receipts = "SELECT count(*) FROM kernel_receipts";
        call.command(move |tx| {
            Ok(tx
                .sql()
                .query_row(receipts, [], |row| row.get::<_, i64>(0))?)
        })
        .await
        .map(Value::from)
    }
}

/// Whether `error` is the authorizer's refusal.
fn refused(error: &Error) -> bool {
    matches!(error, Error::Database(e)
        if e.sqlite_error_code() == Some(rusqlite::ErrorCode::AuthorizationForStatementDenied))
}

/// The count `sql` reads.
fn count(
    sql: &'static str,
) -> impl FnOnce(&rusqlite::Connection) -> Result<i64, Error> + Send + 'static {
    move |connection| Ok(connection.query_row(sql, [], |row| row.get(0))?)
}

/// A kernel over `root`, its data in `.data`.
fn builder(root: &Path, owner: PersonId) -> KernelBuilder {
    Kernel::builder(root, root.join(".data"), owner)
}

async fn create(kernel: &Kernel, owner: PersonId) -> Result<ProjectSummary, Refusal> {
    create_named(kernel, owner, "Walls").await
}

async fn create_named(
    kernel: &Kernel,
    owner: PersonId,
    name: &str,
) -> Result<ProjectSummary, Refusal> {
    let params = json!({ "name": name });
    let created = kernel.call(
        Participant::Person(owner),
        "projects.create",
        None,
        Some(CommandId::new()),
        params,
    );
    Ok(serde_json::from_value(created.await?).unwrap())
}

async fn start(kernel: &Kernel, owner: PersonId, project: &ProjectSummary) {
    start_as(kernel, owner, project, "agents.start")
        .await
        .unwrap();
}

/// Starts a Thread by `method`, the command under one of its App's ids.
async fn start_as(
    kernel: &Kernel,
    owner: PersonId,
    project: &ProjectSummary,
    method: &str,
) -> Result<Value, Refusal> {
    let command = Some(CommandId::new());
    let started = kernel.call(
        Participant::Person(owner),
        method,
        Some(project.id),
        command,
        json!({}),
    );
    started.await
}

/// Drops `kernel` and waits until nothing holds its Projects.
async fn let_go(kernel: Arc<Kernel>, data: &Path) {
    drop(kernel);
    let locks: Vec<PathBuf> = std::fs::read_dir(data.join("projects"))
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path().join("project.lock"))
        .collect();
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

#[tokio::test]
async fn a_module_that_reads_the_kernel_s_receipts_or_another_s_threads_is_refused() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let spy = Spy::with_notes();
    let opened = builder(root.path(), owner)
        .module(Agents)
        .module(spy.clone());
    let kernel = opened.open().await.unwrap();
    let project = create(&kernel, owner).await.unwrap();
    start(&kernel, owner, &project).await;
    let spying = spy.project();

    for read in [
        "SELECT count(*) FROM kernel_receipts",
        "SELECT count(*) FROM kernel_events",
        "SELECT count(*) FROM kernel_outbox",
        "SELECT count(*) FROM kernel_migrations",
        "SELECT count(*) FROM agents_threads",
        "SELECT max(id) FROM agents_threads",
        "SELECT count(*) FROM spy_notes WHERE text IN (SELECT title FROM agents_threads)",
    ] {
        let read_now = spying.read(count(read)).await;
        assert!(read_now.is_err_and(|e| refused(&e)), "{read}");
        let viewed = spying.view(count(read)).await;
        assert!(viewed.is_err_and(|e| refused(&e)), "{read}");
    }
    for write in [
        "INSERT INTO agents_threads (title) VALUES ('planted')",
        "UPDATE kernel_receipts SET ok = 'null'",
        "DELETE FROM kernel_outbox",
        "INSERT INTO kernel_events (id, module, kind, version, author_kind, author_id, at, payload)
         VALUES ('e', 'agents', 'forged', 1, 'person', 'p', 0, '{}')",
        "DROP TABLE agents_threads",
    ] {
        let written = spying
            .write(move |tx| Ok(tx.sql().execute(write, [])?))
            .await;
        assert!(written.is_err_and(|e| refused(&e)), "{write}");
    }

    // Its own tables, and the kernel's API, it reaches as before.
    let author = Participant::Person(owner);
    spying
        .write(move |tx| {
            tx.sql()
                .execute("INSERT INTO spy_notes (text) VALUES ('mine')", [])?;
            tx.say(Raw("noted", &json!({})), None, author)?;
            Ok(())
        })
        .await
        .unwrap();
    let (at, notes) = (spying.view(count("SELECT count(*) FROM spy_notes")).await).unwrap();
    assert_eq!(notes, 1);
    assert!(at > 0);
    let log = spying
        .events_after(0, Default::default(), 10)
        .await
        .unwrap();
    let kinds: Vec<&str> = log.iter().map(|event| event.kind.as_str()).collect();
    assert_eq!(kinds, ["thread.started", "noted"]);

    // Through the API, a command that reaches past its tables breaks, and
    // keeps no answer; the Project's writer goes on.
    let peek = kernel.call(
        Participant::Person(owner),
        "spy.peek",
        Some(project.id),
        Some(CommandId::new()),
        json!({}),
    );
    assert_eq!(peek.await.unwrap_err().code, Code::Internal);
    start(&kernel, owner, &project).await;
}

#[tokio::test]
async fn an_app_whose_id_changed_reaches_the_tables_it_kept_under_its_legacy_prefix() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let kernel = builder(root.path(), owner).module(Agents).open().await;
    let kernel = kernel.unwrap();
    let project = create(&kernel, owner).await.unwrap();
    start(&kernel, owner, &project).await;
    let_go(kernel, &root.path().join(".data")).await;

    // Agents by its new id: no migration of its own yet, its tables kept.
    let threads = Spy::new("threads", &["agents"], &[]);
    let kernel = builder(root.path(), owner)
        .module(threads.clone())
        .open()
        .await;
    let kernel = kernel.unwrap();
    let kept = threads.project();
    let titles = kept
        .read(|sql| {
            Ok(sql.query_row("SELECT title FROM agents_threads", [], |r| {
                r.get::<_, String>(0)
            })?)
        })
        .await;
    assert_eq!(titles.unwrap(), "first");
    kept.write(|tx| {
        let add = "INSERT INTO agents_threads (title) VALUES ('second')";
        Ok(tx.sql().execute(add, [])?)
    })
    .await
    .unwrap();
    let receipts = kept
        .read(count("SELECT count(*) FROM kernel_receipts"))
        .await;
    assert!(receipts.is_err_and(|e| refused(&e)));
    drop(kernel);
}

#[tokio::test]
async fn a_module_whose_steps_reach_past_its_tables_is_turned_off_and_its_project_opens() {
    let owner = PersonId::new();
    // What the spy's `peek` answers in a new Project, the agents module
    // having started a thread there.
    let peeked = async |steps: &'static [&'static str]| {
        let root = tempfile::tempdir().unwrap();
        let spy = Spy::new("spy", &[], steps);
        let kernel = builder(root.path(), owner).module(Agents).module(spy);
        let kernel = kernel.open().await.unwrap();
        let project = create(&kernel, owner).await.unwrap();
        start(&kernel, owner, &project).await;
        let (person, id) = (Participant::Person(owner), Some(CommandId::new()));
        let peek = kernel.call(person, "spy.peek", Some(project.id), id, json!({}));
        peek.await
    };
    let own = &["CREATE TABLE spy_notes (module TEXT); CREATE INDEX spy_by ON spy_notes (module)"];
    // Its own tables made, its `peek` runs, and is refused the receipts.
    assert_eq!(peeked(own).await.unwrap_err().code, Code::Internal);
    let past = peeked(&["CREATE INDEX spy_by ON kernel_events (module)"]).await;
    let past = past.unwrap_err();
    assert_eq!(past.code, Code::AppUnavailable);
    assert!(past.message.contains("not authorized"), "{}", past.message);
    let keyed = peeked(&["CREATE TABLE spy_x (thread INTEGER REFERENCES agents_threads (id))"]);
    let keyed = keyed.await.unwrap_err();
    assert_eq!(keyed.code, Code::AppUnavailable);
    assert!(
        keyed.message.contains("agents_threads"),
        "{}",
        keyed.message
    );
}

#[tokio::test]
async fn an_app_whose_id_changed_answers_by_both_and_its_log_reads_under_the_new_one() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let data = root.path().join(".data");
    let kernel = builder(root.path(), owner).module(Agents).open().await;
    let kernel = kernel.unwrap();
    let project = create(&kernel, owner).await.unwrap();
    start(&kernel, owner, &project).await;
    let_go(kernel, &data).await;

    // Its id is `threads` now. Its ledger is found where it was, so no
    // step runs again and it is not turned off: both ids answer.
    let threads = Threads::default();
    let kernel = builder(root.path(), owner).module(threads.clone()).open();
    let kernel = kernel.await.unwrap();
    for method in ["agents.start", "threads.start"] {
        let started = start_as(&kernel, owner, &project, method).await;
        assert!(started.is_ok(), "{method}: {started:?}");
    }
    // What the log held as `agents` reads as `threads`, and a filter by
    // either id hears all three.
    let log = threads.projects.lock().unwrap().remove(0);
    let by = |module: Option<&str>| EventFilter {
        module: module.map(str::to_owned),
        kinds: Some(vec!["thread.started".to_owned()]),
        ..EventFilter::default()
    };
    for module in [Some("agents"), Some("threads"), None] {
        let read = log.events_after(0, by(module), 10).await.unwrap();
        let modules: Vec<&str> = read.iter().map(|event| event.module.as_str()).collect();
        assert_eq!(modules, ["threads"; 3], "{module:?}");
    }
    let newest = log.event_before(i64::MAX, by(Some("agents"))).await;
    assert_eq!(newest.unwrap().unwrap().module, "threads");
    // The step it grew ran as its own, here and in a Project made since,
    // where every step did.
    let marks = log.read(count("SELECT count(*) FROM threads_marks")).await;
    assert_eq!(marks.unwrap(), 0);
    let new = create_named(&kernel, owner, "Since").await.unwrap();
    let started = start_as(&kernel, owner, &new, "threads.start").await;
    assert!(started.is_ok(), "{started:?}");
    drop(log);
    threads.projects.lock().unwrap().clear();
    let_go(kernel, &data).await;

    // A build that knows it as `agents` opens the same data (with the
    // step it grew, as a ledger ahead of a build turns it off whatever
    // its id): the ledger, the tables and its own events are where it
    // left them, and what was written as `threads` it does not take for
    // its own.
    let old = Spy::new(
        "agents",
        &["threads"],
        &[
            "CREATE TABLE agents_threads (id INTEGER PRIMARY KEY, title TEXT NOT NULL)",
            "CREATE TABLE threads_marks (thread INTEGER NOT NULL)",
        ],
    );
    let kernel = builder(root.path(), owner).module(old.clone()).open();
    let kernel = kernel.await.unwrap();
    let log = old.project();
    let threads = log.read(count("SELECT count(*) FROM agents_threads")).await;
    assert_eq!(threads.unwrap(), 3);
    let its = log.events_after(0, by(Some("agents")), 10).await.unwrap();
    assert_eq!(its.len(), 1);
    assert_eq!(log.events_after(0, by(None), 10).await.unwrap().len(), 3);
    drop(kernel);
}

/// A module whose method `hello` was the agents module's `moved_hello`,
/// before it was a module's of its own.
struct Moved;

#[async_trait::async_trait]
impl Module for Moved {
    fn name(&self) -> &'static str {
        "moved"
    }

    fn was_methods(&self) -> &'static [&'static str] {
        &["agents.moved_"]
    }

    fn migrations(&self) -> &'static [&'static str] {
        &[]
    }

    fn right(&self, method: &str) -> Option<Right> {
        (method == "hello").then_some(Right::Read)
    }

    fn kind(&self, method: &str) -> Option<Kind> {
        (method == "hello").then_some(Kind::Call)
    }

    async fn call(&self, _: Call, method: &str, _: Value) -> Result<Value, Refusal> {
        Ok(Value::from(method))
    }
}

#[tokio::test]
async fn a_method_that_moved_to_a_module_of_its_own_answers_by_its_old_name_too() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let kernel = builder(root.path(), owner).module(Agents).module(Moved);
    let kernel = kernel.open().await.unwrap();
    let project = create(&kernel, owner).await.unwrap();
    let call = async |method: &str| {
        let person = Participant::Person(owner);
        (kernel.call(person, method, Some(project.id), None, json!({}))).await
    };
    for method in ["moved.hello", "agents.moved_hello"] {
        assert_eq!(call(method).await.unwrap(), json!("hello"), "{method}");
    }
    // The module it moved from keeps its own, and a name of the old ones
    // the new module has not is no method.
    start(&kernel, owner, &project).await;
    let none = call("agents.moved_nothing").await.unwrap_err();
    assert_eq!(none.code, Code::Invalid);
}

#[tokio::test]
async fn names_and_legacy_prefixes_that_meet_another_s_tables_are_refused() {
    let root = tempfile::tempdir().unwrap();
    let refused = async |builder: KernelBuilder| match builder.open().await {
        Err(Error::Refused(refusal)) => refusal.code == Code::Invalid,
        _ => false,
    };
    let modules = || builder(root.path(), PersonId::new());
    let renamed = |legacy: &'static [&'static str]| Spy::new("threads", legacy, &[]);
    assert!(refused(modules().module(Agents).module(renamed(&["agents"]))).await);
    for legacy in [
        &["kernel"][..],
        &["sqlite"],
        &["pragma"],
        &["json"],
        &["Old"],
        &["old_ones"],
        &[""],
        &["threads"],
    ] {
        assert!(
            refused(modules().module(renamed(legacy))).await,
            "{legacy:?}"
        );
    }
    let other = Spy::new("other", &["old"], &[]);
    assert!(refused(modules().module(renamed(&["old"])).module(other)).await);
    // An id a module had before is a name as its own is: none another
    // module goes by, and none the kernel routes or keeps.
    assert!(refused(modules().module(Agents).module(Threads::default())).await);
    assert!(
        refused(
            modules()
                .module(Threads::default())
                .module(renamed(&["agents"]))
        )
        .await
    );
    for name in ["sqlite", "pragma", "json"] {
        let reserved = Spy::new(name, &[], &[]);
        assert!(refused(modules().module(reserved)).await, "{name}");
    }
}
