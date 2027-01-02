//! A Project's SQLite, with one writer (ADR 0002, decisions 2 and 4).
//!
//! The writer is one thread that owns the only writing connection. Every
//! change is a job that runs in one transaction. A change's events go out
//! to subscribers only after it commits, in commit order. A change that
//! panics is rolled back and refused, and the writer goes on. Readers use
//! their own connection: SQLite's WAL lets them read while the writer
//! writes.
//!
//! Both connections have an authorizer (`tables`): what a module's SQL
//! runs on them reaches only its own tables. All the kernel's SQL in a
//! [`Tx`], in a module's transaction or its own, goes through
//! [`Tx::kernel`].

use crate::events::{self, Event, Source};
use crate::gates::{Gates, Shut};
use crate::outbox::Claim;
use crate::tables::{AsKernel, Authorizer, Tables};
use crate::{Error, Refusal, now_ms};
use rusqlite::{Connection, TransactionBehavior, params};
use serde::Serialize;
use serde_json::Value;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;
use tokio::sync::{Notify, broadcast, oneshot};

mod beat;
mod before;
mod closed;
mod fence;
mod migrations;
mod off;
mod receipts;
pub(crate) mod remade;
pub(crate) mod said;
pub use beat::stepped_at;
pub(crate) use before::back;
use closed::Closed;
pub use migrations::try_steps;
pub(crate) use migrations::{KERNEL_MIGRATIONS, migrate, steps};
use migrations::{bring_up, migrate_in, ready, seen};
pub(crate) use off::Off;
pub use receipts::Answer;
pub(crate) use receipts::{Begun, Receipt, Running};
#[cfg(test)]
use receipts::{Kept, unanswered};
use receipts::{Runs, lock};

/// The kernel's name in the event log, the receipts and the ledger.
pub(crate) const KERNEL: &str = "kernel";

/// How many committed events a slow subscriber may fall behind before it is
/// told to read again.
const SUBSCRIBER_LAG: usize = 4096;

/// How long the kernel keeps a receipt past its `at`, and an effect's row
/// past `settled_at`.
///
/// A resend comes within seven days of its command's first send. Today
/// that is a convention of Banda's clients, not a check: `banda mcp` sends
/// a command again at once, within its session. The host will check it: a
/// command will carry `not_after`, seven days at most, and past it the host
/// will refuse it, on its own clock (ADR 0082, decisions 4 and 16). A
/// receipt's `at` is when it was last written, as its command began or as
/// it was answered, so never before its command first came: every receipt
/// outlives its resends' window by three weeks, on the host's clock. Within
/// it a command sent again gets its first answer and runs nothing again,
/// `may_have_run` included; past it, the same command ID runs as a new
/// command. A receipt whose command still runs stays however old
/// ([`Store::collect`]).
pub(crate) const KEPT: Duration = Duration::from_secs(30 * 24 * 3600);

/// How many rows [`Store::collect`] lets go of in one transaction.
const BATCH: u16 = 1000;

type Job = Box<dyn FnOnce(&mut Connection) + Send>;

/// One open Project database.
pub(crate) struct Store {
    /// None once it closed.
    jobs: Option<mpsc::Sender<Job>>,
    /// The thread that owns the writer: [`Store::close`] waits for it.
    writer: Option<std::thread::JoinHandle<()>>,
    /// Who runs SQL on the writer, which its thread owns.
    writer_authorizer: Arc<Authorizer>,
    /// None once it closed.
    reader: Arc<Mutex<Option<Reader>>>,
    /// Held by each connection's owner: see [`Store::close`].
    closed: Arc<Closed>,
    published: broadcast::Sender<Arc<Event>>,
    outbox: Arc<Notify>,
    running: Runs,
    /// The modules turned off here, as it opened or as each was added: see
    /// [`Off`].
    off: std::sync::RwLock<Vec<Arc<Off>>>,
    /// Where the Project was handed, which refuses every module's write
    /// ([`crate::handed`]); set on the writer alone, read anywhere.
    fence: Arc<Mutex<Option<crate::handed::Handed>>>,
    /// What the Agents that work here have open.
    gates: Arc<Gates>,
}

/// The reader connection, and who runs SQL on it. Its connection closes
/// before it lets go of [`Closed`].
struct Reader {
    sql: Connection,
    authorizer: Arc<Authorizer>,
    _closed: Arc<Closed>,
}

/// One change, inside one transaction. A module sees only its own scope: the
/// events it emits carry its name, and its SQL reaches only its own tables.
pub struct Tx<'c> {
    tx: rusqlite::Transaction<'c>,
    authorizer: &'c Authorizer,
    module: &'static str,
    /// The name its rows of the kernel's go by at rest: see
    /// [`kept`](crate::tables::kept).
    kept: &'static str,
    now: i64,
    /// Where the change came from, written on each fact it emits.
    source: Source,
    emitted: Vec<Event>,
    enqueued: bool,
}

impl Tx<'_> {
    /// The transaction's connection, for the module's own tables: SQL that
    /// reaches another table is refused (ADR 0062, decision 5).
    pub fn sql(&self) -> &Connection {
        &self.tx
    }

    /// The transaction's connection for the kernel's own SQL, its tables
    /// open, until the guard is dropped.
    pub(crate) fn kernel(&self) -> AsKernel<'_> {
        self.authorizer.as_kernel(&self.tx)
    }

    /// The time of this change, read once.
    pub fn now(&self) -> i64 {
        self.now
    }

    /// The place in the log of the last fact this change wrote, if any.
    fn last_fact(&self) -> Option<i64> {
        self.emitted.last().map(|event| event.seq)
    }

    /// Queues a side effect to run after commit, after every earlier effect
    /// of this module with the same `key` (ADR 0002, decision 3). The
    /// engine runs it, through [`Module::run`](crate::Module::run).
    pub fn enqueue(
        &mut self,
        kind: &str,
        key: &str,
        payload: &impl Serialize,
    ) -> Result<(), Error> {
        self.queue("engine", kind, key, payload)
    }

    /// Queues a side effect as [`Tx::enqueue`] does, for a worker outside
    /// the engine to run: it takes it under a lease
    /// ([`ModuleProject::lease`](crate::ModuleProject::lease)), and the
    /// engine never runs it. Its order among its key's effects is the same.
    pub fn enqueue_for_worker(
        &mut self,
        kind: &str,
        key: &str,
        payload: &impl Serialize,
    ) -> Result<(), Error> {
        self.queue("worker", kind, key, payload)
    }

    fn queue(
        &mut self,
        runner: &str,
        kind: &str,
        key: &str,
        payload: &impl Serialize,
    ) -> Result<(), Error> {
        let payload = serde_json::to_string(payload)?;
        self.kernel().execute(
            "INSERT INTO kernel_outbox (module, kind, key, payload, state, next_at, created_at, runner)
             VALUES (?1, ?2, ?3, ?4, 'pending', ?7, ?5, ?6)",
            params![self.kept, kind, key, payload, self.now, runner, crate::held::AT_ONCE],
        )?;
        self.enqueued = true;
        Ok(())
    }

    /// Refuses as `conflict` unless `claim` still holds its effect, which
    /// is this module's. A module checks it in each write it makes for a
    /// worker under a lease, so a worker writes nothing once its effect was
    /// taken again, after its lease ran out, or settled (ADR 0082, A6).
    pub fn holds(&self, claim: Claim) -> Result<(), Error> {
        if crate::outbox::holds(&self.kernel(), self.kept, claim)? {
            Ok(())
        } else {
            Err(crate::outbox::lost_lease().into())
        }
    }

    pub(crate) fn module(&self) -> &'static str {
        self.module
    }
}

impl Store {
    /// Opens `path`, puts an authorizer on both its connections by
    /// `modules`' tables, brings the kernel's and every module's tables up
    /// to date, each module's steps reaching only its own, and starts the
    /// writer. A module whose tables do not come up to date is turned off
    /// here ([`Store::off`]), and the store opens with the rest; the
    /// kernel's own must, or it does not open. Before a step runs, the
    /// store as it was is kept beside it, or it does not open (`before.rs`).
    pub(crate) fn open(path: &Path, modules: &[Tables]) -> Result<Store, Error> {
        before::finish(path)?;
        let mut writer = Connection::open(path)?;
        before::keep(&writer, path, modules)?;
        let writer_authorizer = ready(&mut writer, modules)?;
        let off: Vec<Off> = (modules.iter())
            .filter_map(|tables| bring_up(&mut writer, &writer_authorizer, tables))
            .collect();
        let mut reader = Connection::open(path)?;
        reader.execute_batch(
            "PRAGMA query_only = ON; PRAGMA busy_timeout = 5000; PRAGMA trusted_schema = OFF;",
        )?;
        let reader_authorizer = Authorizer::install(&mut reader, modules)?;

        let (jobs, inbox) = mpsc::channel::<Job>();
        let closed = Arc::<Closed>::default();
        let held = closed.clone();
        let writer = std::thread::Builder::new()
            .name(format!("banda-writer {}", path.display()))
            .spawn(move || {
                while let Ok(job) = inbox.recv() {
                    run(job, &mut writer);
                }
                drop((writer, held));
            })?;
        let (published, _) = broadcast::channel(SUBSCRIBER_LAG);
        Ok(Store {
            jobs: Some(jobs),
            writer: Some(writer),
            writer_authorizer,
            reader: Arc::new(Mutex::new(Some(Reader {
                sql: reader,
                authorizer: reader_authorizer,
                _closed: closed.clone(),
            }))),
            closed,
            published,
            outbox: Arc::new(Notify::new()),
            running: Runs::default(),
            off: std::sync::RwLock::new(off.into_iter().map(Arc::new).collect()),
            fence: Arc::default(),
            gates: Arc::default(),
        })
    }

    /// The name the kernel keeps `module`'s rows by at rest here: see
    /// [`kept`](crate::tables::kept).
    pub(crate) fn kept(&self, module: &'static str) -> &'static str {
        self.writer_authorizer.kept(module)
    }

    /// The ids this store's modules had before, each with its name now:
    /// what its log is read by.
    pub(crate) fn renamed(&self) -> events::Renamed {
        self.writer_authorizer.renamed()
    }

    /// The modules turned off here now.
    pub(crate) fn off(&self) -> Vec<Arc<Off>> {
        self.off.read().unwrap().clone()
    }

    /// Why `module` is turned off here; none when it runs.
    pub(crate) fn off_of(&self, module: &str) -> Option<Arc<Off>> {
        let off = self.off.read().unwrap();
        off.iter().find(|off| off.module == module).cloned()
    }

    /// Takes `tables`, a module's added while the engine runs, or put in
    /// the place of those of its name: both connections let it reach
    /// them, and its steps this store has not seen run, each as
    /// [`Store::open`] runs them. Why it is turned off here, when they do
    /// not come up to date; one turned off before runs again when they do.
    pub(crate) async fn add(&self, tables: Tables) -> Result<Option<Arc<Off>>, Error> {
        if let Some(reader) = &*self.reader.lock().unwrap() {
            reader.authorizer.put(tables);
        }
        let authorizer = self.writer_authorizer.clone();
        let stuck = self
            .on_writer(move |writer| {
                authorizer.put(tables);
                Ok(bring_up(writer, &authorizer, &tables))
            })
            .await?;
        let stuck = stuck.map(Arc::new);
        let mut off = self.off.write().unwrap();
        off.retain(|off| off.module != tables.module);
        off.extend(stuck.clone());
        Ok(stuck)
    }

    /// Runs `change` in one transaction on the writer, as `module`, or as
    /// the kernel itself ([`KERNEL`]). Its events are published after
    /// commit; if it fails, nothing of it remains.
    pub(crate) async fn write<T: Send + 'static>(
        &self,
        module: &'static str,
        change: impl FnOnce(&mut Tx<'_>) -> Result<T, Error> + Send + 'static,
    ) -> Result<T, Error> {
        let written = self.fenced(module, fence::holds, change, |_| None).await?;
        Ok(written.expect("the fence refuses a write, and passes none over"))
    }

    /// Looks at a command's receipt as it arrives, as
    /// [`Kernel::answer`](crate::Kernel::answer) says. [`Begun::Run`]: the
    /// caller runs it, then calls [`Store::settle`].
    pub(crate) async fn begin(&self, receipt: Receipt) -> Result<Begun, Error> {
        loop {
            let (runs, receipt) = (self.running.clone(), receipt.clone());
            let mut run = match self.on_writer(move |sql| receipt.look(sql, runs)).await? {
                Ok(begun) => return Ok(begun),
                Err(run) => run,
            };
            let ended = match run.wait_for(Option::is_some).await {
                Ok(ended) => ended.clone(),
                Err(_) => None,
            };
            if let Some(answer) = ended {
                return Ok(Begun::Answered(answer));
            }
            // The run was let go of with no answer: look again.
        }
    }

    /// Runs a command under its receipt, as
    /// [`Kernel::answer`](crate::Kernel::answer) says: a resend gets the
    /// answer kept; else `run` runs once `allowed` holds, as a refusal
    /// made before the handler runs is the command's answer too (ADR 0002,
    /// decision 2), and its answer is kept.
    pub(crate) async fn run_command<F>(
        &self,
        receipt: Receipt,
        allowed: Result<(), Refusal>,
        run: impl FnOnce() -> F,
    ) -> Result<Answer, Refusal>
    where
        F: std::future::Future<Output = Result<Value, Refusal>>,
    {
        let running = match self.begin(receipt).await? {
            Begun::Run(running) => running,
            Begun::Answered(answer) => return answer,
        };
        let answer = match allowed {
            Ok(()) => run().await,
            Err(refusal) => Err(refusal),
        };
        self.settle(running, answer).await
    }

    /// Keeps a command's answer on its receipt, and hands it to the
    /// resends waiting on it.
    pub(crate) async fn settle(
        &self,
        running: Running,
        answer: Result<Value, Refusal>,
    ) -> Result<Answer, Refusal> {
        let (receipt, kept) = (running.receipt.clone(), answer.clone());
        let at = self.on_writer(move |sql| receipt.settle(sql, &kept)).await;
        let at = at.unwrap_or_else(|error| {
            // The answer stands; a resend hears that it may have run.
            tracing::error!(%error, "a command's answer was not kept");
            None
        });
        let answer = answer.map(|value| Answer { value, at });
        running.ended.send_replace(Some(answer.clone()));
        answer
    }

    /// Writes a command's change in one transaction, with a mark on its
    /// receipt that it was written: see [`Call::command`](crate::Call::command).
    pub(crate) async fn command<T: Send + 'static>(
        &self,
        receipt: Receipt,
        change: impl FnOnce(&mut Tx<'_>) -> Result<T, Error> + Send + 'static,
    ) -> Result<T, Refusal> {
        let written = self.write(receipt.module, move |tx| {
            let value = change(tx)?;
            receipt.written(tx)?;
            Ok(value)
        });
        Ok(written.await?)
    }

    /// Lets go of the receipts, and of the rows of effects that settled,
    /// older than [`KEPT`], a batch at a time, so the writer is never held
    /// long. Answers how many rows went.
    ///
    /// A receipt whose command runs in this engine stays, however old: its
    /// resends wait on the run, and the run keeps its answer there. One cut
    /// short, answered or not, goes as any other, past every resend's
    /// window. An effect pending or running stays, however old: only one
    /// that settled has `settled_at`. So does one a Project's file
    /// abandoned, till its module heard it (#3555).
    pub(crate) async fn collect(&self) -> Result<usize, Error> {
        let before = now_ms().saturating_sub(i64::try_from(KEPT.as_millis()).unwrap_or(i64::MAX));
        let runs = self.running.clone();
        let receipts = move |sql: &Connection| {
            // Read on the writer, where a run begins: one that begins after
            // this has a receipt younger than `before`.
            let running: Vec<String> = lock(&runs).keys().map(ToString::to_string).collect();
            Ok(sql.execute(
                "DELETE FROM kernel_receipts WHERE rowid IN
                   (SELECT rowid FROM kernel_receipts
                    WHERE at < ?1 AND command NOT IN (SELECT value FROM json_each(?3))
                    LIMIT ?2)",
                params![before, BATCH, serde_json::to_string(&running)?],
            )?)
        };
        let settled = move |sql: &Connection| {
            Ok(sql.execute(
                "DELETE FROM kernel_outbox WHERE id IN
                   (SELECT id FROM kernel_outbox WHERE settled_at < ?1 LIMIT ?2)",
                params![before, BATCH],
            )?)
        };
        Ok(self.batches(receipts).await? + self.batches(settled).await?)
    }

    /// Runs `delete` on the writer until it lets go of less than a batch,
    /// and answers how many rows went.
    async fn batches(
        &self,
        delete: impl Fn(&Connection) -> Result<usize, Error> + Clone + Send + 'static,
    ) -> Result<usize, Error> {
        let mut gone = 0;
        loop {
            let delete = delete.clone();
            let went = self.on_writer(move |sql| delete(sql)).await?;
            gone += went;
            if went < usize::from(BATCH) {
                return Ok(gone);
            }
        }
    }

    /// Reads as the kernel on the reader connection, off the async threads.
    pub(crate) async fn read<T: Send + 'static>(
        &self,
        query: impl FnOnce(&Connection) -> Result<T, Error> + Send + 'static,
    ) -> Result<T, Error> {
        self.read_as(KERNEL, query).await
    }

    /// Reads as `module` on the reader connection: its SQL reaches only its
    /// own tables.
    pub(crate) async fn read_as<T: Send + 'static>(
        &self,
        module: &'static str,
        query: impl FnOnce(&Connection) -> Result<T, Error> + Send + 'static,
    ) -> Result<T, Error> {
        self.on_reader(move |reader| {
            let _as = reader.authorizer.enter(&reader.sql, module);
            query(&reader.sql)
        })
        .await
    }

    /// Reads as `module` in one read transaction, with the log's head it
    /// is current at, which the kernel reads.
    pub(crate) async fn view<T: Send + 'static>(
        &self,
        module: &'static str,
        query: impl FnOnce(&Connection) -> Result<T, Error> + Send + 'static,
    ) -> Result<(i64, T), Error> {
        self.on_reader(move |reader| {
            // Ends when dropped, even if the query panics, as the kernel:
            // the guard below is dropped first.
            let snapshot = reader.sql.unchecked_transaction()?;
            let at = events::head(&snapshot)?;
            let _as = reader.authorizer.enter(&snapshot, module);
            Ok((at, query(&snapshot)?))
        })
        .await
    }

    async fn on_reader<T: Send + 'static>(
        &self,
        job: impl FnOnce(&Reader) -> Result<T, Error> + Send + 'static,
    ) -> Result<T, Error> {
        let reader = self.reader.clone();
        tokio::task::spawn_blocking(move || {
            let reader = reader
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            job(reader.as_ref().ok_or(Error::Closed)?)
        })
        .await
        .map_err(|_| Error::Closed)?
    }

    /// Committed events from now on, in commit order.
    pub(crate) fn subscribe(&self) -> broadcast::Receiver<Arc<Event>> {
        self.published.subscribe()
    }

    /// What the Agents that work here have open ([`crate::gates`]).
    pub(crate) fn gates(&self) -> &Gates {
        &self.gates
    }

    /// Woken after a commit that queued a side effect.
    pub(crate) fn outbox_signal(&self) -> Arc<Notify> {
        self.outbox.clone()
    }

    async fn on_writer<T: Send + 'static>(
        &self,
        job: impl FnOnce(&mut Connection) -> Result<T, Error> + Send + 'static,
    ) -> Result<T, Error> {
        let (reply, answer) = oneshot::channel();
        (self.jobs.as_ref().ok_or(Error::Closed)?)
            .send(Box::new(move |sql| {
                let _ = reply.send(job(sql));
            }))
            .map_err(|_| Error::Closed)?;
        // The writer drops a job's answer unsent only as it panics.
        answer.await.map_err(|_| Error::Panicked)?
    }
}

/// Runs one job on the writer. A job that panics loses its change, never
/// the writer, which would leave the Project unable to write until the
/// engine restarts: its transaction rolls back as it unwinds, its caller
/// hears [`Error::Panicked`], an engine failure that ran nothing, and the
/// next job runs. The engine's panic hook keeps the panic as a Problem
/// (ADR 0039).
fn run(job: Job, writer: &mut Connection) {
    if catch_unwind(AssertUnwindSafe(|| job(writer))).is_err() && !writer.is_autocommit() {
        // A transaction its drop did not end.
        if let Err(error) = writer.execute_batch("ROLLBACK") {
            tracing::error!(%error, "a change that panicked could not be rolled back");
        }
    }
}

/// What a change left: its answer, the facts it said, and whether it queued
/// a side effect; and the `gates` it closed.
struct Changed<T> {
    value: T,
    emitted: Vec<Event>,
    enqueued: bool,
    shut: Vec<Shut>,
}

/// Runs `change` as `module` in one transaction, which the kernel begins
/// and ends, from `source`. The `gates` of what it says a fact about close
/// before it is committed.
fn transact<T>(
    sql: &mut Connection,
    authorizer: &Authorizer,
    module: &'static str,
    source: Source,
    gates: &Gates,
    change: impl FnOnce(&mut Tx<'_>) -> Result<T, Error>,
) -> Result<Changed<T>, Error> {
    let tx = sql.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let mut scope = Tx {
        tx,
        authorizer,
        module,
        kept: authorizer.kept(module),
        now: now_ms(),
        source,
        emitted: Vec::new(),
        enqueued: false,
    };
    // Dropped before the transaction is, as it fails or panics too, so
    // the kernel rolls it back.
    let value = {
        let _as = authorizer.enter(&scope.tx, module);
        change(&mut scope)?
    };
    let Tx {
        tx,
        emitted,
        enqueued,
        ..
    } = scope;
    let closing = gates.close(module, &emitted);
    tx.commit()?;
    let shut = closing.over();
    Ok(Changed {
        value,
        emitted,
        enqueued,
        shut,
    })
}

fn publish(
    published: &broadcast::Sender<Arc<Event>>,
    outbox: &Notify,
    emitted: Vec<Event>,
    enqueued: bool,
) {
    for event in emitted {
        // No subscriber is not a failure: the log keeps the event.
        let _ = published.send(Arc::new(event));
    }
    if enqueued {
        outbox.notify_one();
    }
}

/// Writes the database on `sql` whole to `to` by SQLite's online backup,
/// a beat each some pages, journalled as a plain file, so reading it
/// later leaves nothing beside it: the copy kept before an update's steps
/// (`before.rs`, #3215).
fn copy_whole(sql: &Connection, to: &Path) -> rusqlite::Result<()> {
    let mut copy = Connection::open(to)?;
    rusqlite::backup::Backup::new(sql, &mut copy)?.run_to_completion(
        4096,
        Duration::ZERO,
        Some(|_| beat::beat()),
    )?;
    copy.pragma_update_and_check(None, "journal_mode", "DELETE", |_| Ok(()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Code, CommandId, EventFilter, EventId, Participant, PersonId};
    use serde_json::json;

    /// A fact by its kind's string, at version 1, as a test's module
    /// writes one: its own declaration.
    struct Raw(&'static str, Value);

    impl crate::Declared for Raw {
        fn declared(self) -> Result<(String, u32, Value), Error> {
            Ok((self.0.to_owned(), 1, self.1))
        }
    }

    /// The notes module's tables, with `migrations`.
    fn tables_of_notes(migrations: &'static [&'static str]) -> [Tables; 1] {
        [tables_of("notes", migrations)]
    }

    fn tables_of(module: &'static str, migrations: &'static [&'static str]) -> Tables {
        Tables {
            module,
            legacy: &[],
            was: &[],
            migrations,
        }
    }

    /// A module's steps, one more with each build, for the copy before a
    /// step (#3215).
    const NOTES: &[&str] = &[
        "CREATE TABLE notes_items (text TEXT)",
        "CREATE TABLE notes_tags (tag TEXT)",
        "ALTER TABLE notes_items ADD COLUMN at INTEGER",
        "CREATE TABLE notes_pins (text TEXT)",
    ];

    /// How many steps of `ledger` the store at `path` has seen.
    fn steps_of(path: &Path, ledger: &str) -> usize {
        steps(&Connection::open(path).unwrap(), ledger).unwrap()
    }

    /// A store closes whole before `close` returns, and only then runs
    /// what waits for it: the last connection put its log back in the
    /// database, so the next engine, which on Windows a connection still
    /// open would lock out, finds none. What is asked of it after is
    /// refused.
    #[tokio::test]
    async fn a_store_closes_whole_before_close_returns() {
        let dir = tempfile::tempdir().unwrap();
        let mut store = store(&dir);
        let wal = dir.path().join("project.sqlite3-wal");
        assert!(wal.exists());
        let after = Arc::new(Mutex::new(None));
        store.close({
            let (after, wal) = (after.clone(), wal.clone());
            move || *after.lock().unwrap() = Some(wal.exists())
        });
        assert_eq!(
            *after.lock().unwrap(),
            Some(false),
            "ran with a connection open"
        );
        let read = store.read(|_| Ok(())).await;
        assert!(matches!(read, Err(Error::Closed)), "{read:?}");
        let write = store.write(KERNEL, |_| Ok(())).await;
        assert!(matches!(write, Err(Error::Closed)), "{write:?}");
    }

    /// A store dropped by a job of its own, on the writer or the reader,
    /// as a Project's last holder may be, closes once that job ends: it
    /// neither waits for itself nor runs what waits for it too soon.
    #[tokio::test(flavor = "multi_thread")]
    async fn a_store_its_own_job_drops_closes_once_that_job_ends() {
        for on_writer in [true, false] {
            let dir = tempfile::tempdir().unwrap();
            let store = Arc::new(std::sync::Mutex::new(Some(store(&dir))));
            let wal = dir.path().join("project.sqlite3-wal");
            let after = Arc::new(Mutex::new(None));
            let closes = {
                let (store, after, wal) = (store.clone(), after.clone(), wal.clone());
                move || {
                    let mut store = store.lock().unwrap().take().unwrap();
                    store.close(move || *after.lock().unwrap() = Some(wal.exists()));
                    drop(store);
                }
            };
            // As `on_writer` and `on_reader` run a job: the reader's held
            // while its job runs.
            let (jobs, reader) = {
                let open = store.lock().unwrap();
                let open = open.as_ref().unwrap();
                (open.jobs.clone().unwrap(), open.reader.clone())
            };
            if on_writer {
                jobs.send(Box::new(move |_| closes())).unwrap();
                drop((jobs, reader));
            } else {
                drop(jobs);
                tokio::task::spawn_blocking(move || {
                    let _reading = reader.lock().unwrap();
                    closes();
                });
            }
            for _ in 0..500 {
                if after.lock().unwrap().is_some() {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
            assert_eq!(
                *after.lock().unwrap(),
                Some(false),
                "on the writer: {on_writer}"
            );
        }
    }

    fn store(dir: &tempfile::TempDir) -> Store {
        Store::open(
            &dir.path().join("project.sqlite3"),
            &tables_of_notes(&["CREATE TABLE notes_items (text TEXT NOT NULL)"]),
        )
        .unwrap()
    }

    /// Whether `error` is the authorizer's refusal: SQLite's for a
    /// statement, or for a function it uses, which comes as a plain error.
    fn refused(error: &Error) -> bool {
        matches!(error, Error::Database(e)
            if e.sqlite_error_code() == Some(rusqlite::ErrorCode::AuthorizationForStatementDenied)
                || e.to_string().starts_with("not authorized to use function"))
    }

    /// Whether `opened` opened with the notes module turned off, for a
    /// reason `why` holds of.
    fn off_as(opened: &Result<Store, Error>, why: impl Fn(&Error) -> bool) -> bool {
        let Ok(store) = opened else { return false };
        matches!(&store.off()[..], [off] if off.module == "notes" && why(&off.why))
    }

    fn author() -> Participant {
        Participant::Person(PersonId::new())
    }

    fn receipt(command: CommandId, method: &str, author: Participant) -> Receipt {
        with(command, method, author, &Value::Null)
    }

    fn with(command: CommandId, method: &str, author: Participant, params: &Value) -> Receipt {
        Receipt {
            command,
            module: "notes",
            kept: "notes",
            method: method.to_owned(),
            author,
            params: Receipt::hash(params),
            source: Source::engine(),
        }
    }

    /// Begins `receipt`, which no earlier one answered.
    async fn run(store: &Store, receipt: Receipt) -> Running {
        match store.begin(receipt).await.unwrap() {
            Begun::Run(running) => running,
            Begun::Answered(answer) => panic!("answered already: {answer:?}"),
        }
    }

    /// What `receipt` answers without running, if anything.
    async fn answered(store: &Store, receipt: Receipt) -> Option<Result<Answer, Refusal>> {
        match store.begin(receipt).await.unwrap() {
            Begun::Run(_) => None,
            Begun::Answered(answer) => Some(answer),
        }
    }

    #[tokio::test]
    async fn events_are_published_only_after_commit() {
        let dir = tempfile::tempdir().unwrap();
        let store = store(&dir);
        let mut heard = store.subscribe();
        let who = author();

        let failed: Result<(), Error> = store
            .write("notes", move |tx| {
                tx.say(Raw("added", json!("lost")), None, who)?;
                Err(Refusal::invalid("no").into())
            })
            .await;
        assert!(failed.is_err());

        store
            .write("notes", move |tx| {
                tx.say(Raw("added", json!("kept")), Some("a"), who)?;
                Ok(())
            })
            .await
            .unwrap();

        let event = heard.recv().await.unwrap();
        assert_eq!(event.payload, Value::from("kept"));
        assert_eq!(event.module, "notes");
        let stored = store
            .read(|sql| {
                Ok(events::after(
                    sql,
                    0,
                    &EventFilter::default(),
                    10,
                    &events::Renamed::default(),
                )?)
            })
            .await
            .unwrap();
        assert_eq!(stored.len(), 1);
        assert_eq!(stored[0].payload, Value::from("kept"));
    }

    #[tokio::test]
    async fn a_filter_picks_events_by_module_subject_and_kind() {
        let dir = tempfile::tempdir().unwrap();
        let store = store(&dir);
        let who = author();
        store
            .write("notes", move |tx| {
                tx.say(Raw("added", json!("one")), Some("a"), who)?;
                tx.say(Raw("grew", json!("two")), Some("a"), who)?;
                tx.say(Raw("added", json!("three")), Some("b"), who)?;
                Ok(())
            })
            .await
            .unwrap();
        let filters = [
            (EventFilter::default(), vec!["one", "two", "three"]),
            (
                EventFilter {
                    kinds: Some(vec!["added".into()]),
                    ..EventFilter::default()
                },
                vec!["one", "three"],
            ),
            (
                EventFilter {
                    subject: Some("a".into()),
                    kinds: Some(vec!["grew".into(), "gone".into()]),
                    ..EventFilter::default()
                },
                vec!["two"],
            ),
            (
                EventFilter {
                    module: Some("other".into()),
                    ..EventFilter::default()
                },
                vec![],
            ),
            // Read by the subject's index (#4840).
            (
                EventFilter {
                    module: Some("notes".into()),
                    subject: Some("a".into()),
                    ..EventFilter::default()
                },
                vec!["one", "two"],
            ),
        ];
        let all = store
            .read(|sql| {
                Ok(events::after(
                    sql,
                    0,
                    &EventFilter::default(),
                    10,
                    &events::Renamed::default(),
                )?)
            })
            .await
            .unwrap();
        for (filter, expected) in filters {
            let stored = store
                .read({
                    let filter = filter.clone();
                    move |sql| {
                        Ok(events::after(
                            sql,
                            0,
                            &filter,
                            10,
                            &events::Renamed::default(),
                        )?)
                    }
                })
                .await
                .unwrap();
            let texts: Vec<_> = stored.iter().map(|e| e.payload.clone()).collect();
            assert_eq!(texts, expected, "the log, {filter:?}");
            // A live event passes the same filter as a stored one.
            let live: Vec<_> = all
                .iter()
                .filter(|e| filter.matches(e))
                .map(|e| e.payload.clone())
                .collect();
            assert_eq!(live, expected, "live, {filter:?}");
        }
    }

    /// Writes a note under `receipt`, as `Call::command` does, and returns
    /// its event's place in the log.
    async fn add(store: &Store, receipt: Receipt) -> Result<i64, Refusal> {
        let who = receipt.author;
        let added = store.command(receipt, move |tx| {
            tx.sql()
                .execute("INSERT INTO notes_items (text) VALUES ('one')", [])?;
            Ok(tx.say(Raw("added", json!("one")), None, who)?.seq)
        });
        added.await
    }

    /// Writes a note under `receipt` as [`add`] does, with no fact.
    async fn add_quietly(store: &Store, receipt: Receipt) -> Result<(), Refusal> {
        let added = store.command(receipt, |tx| {
            tx.sql()
                .execute("INSERT INTO notes_items (text) VALUES ('quiet')", [])?;
            Ok(())
        });
        added.await
    }

    async fn notes(store: &Store) -> i64 {
        let count = store
            .read(|sql| Ok(sql.query_row("SELECT COUNT(*) FROM notes_items", [], |r| r.get(0))?));
        count.await.unwrap()
    }

    #[tokio::test]
    async fn a_resend_gets_the_first_answer_and_changes_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let store = store(&dir);
        let (command, who) = (CommandId::new(), author());
        let running = run(&store, receipt(command, "add", who)).await;
        let seq = add(&store, receipt(command, "add", who)).await.unwrap();
        // The handler answers other than its change: that is the answer.
        let settled = store.settle(running, Ok(Value::from("added"))).await;
        let first = Answer {
            value: Value::from("added"),
            at: Some(seq),
        };
        assert_eq!(settled, Ok(first.clone()));
        for _ in 0..2 {
            let again = answered(&store, receipt(command, "add", who)).await;
            assert_eq!(again, Some(Ok(first.clone())));
        }
        assert_eq!(notes(&store).await, 1);
    }

    #[tokio::test]
    async fn a_command_is_at_the_last_fact_it_wrote_and_nowhere_without_one() {
        let dir = tempfile::tempdir().unwrap();
        let store = store(&dir);
        let who = author();

        // Two facts, then a change of the same command with none.
        let (two, quiet) = (CommandId::new(), CommandId::new());
        let running = run(&store, receipt(two, "add", who)).await;
        let second = store.command(receipt(two, "add", who), move |tx| {
            tx.say(Raw("added", json!("one")), None, who)?;
            Ok(tx.say(Raw("added", json!("two")), None, who)?.seq)
        });
        let second = second.await.unwrap();
        add_quietly(&store, receipt(two, "add", who)).await.unwrap();
        let settled = store.settle(running, Ok(Value::Null)).await.unwrap();
        assert_eq!(settled.at, Some(second), "its last fact");

        // A change with no fact, as the log's head is another's: none.
        let running = run(&store, receipt(quiet, "add", who)).await;
        add_quietly(&store, receipt(quiet, "add", who))
            .await
            .unwrap();
        let settled = store.settle(running, Ok(Value::Null)).await.unwrap();
        assert_eq!(settled.at, None, "nothing of its own to hear");
        let again = answered(&store, receipt(quiet, "add", who)).await;
        assert_eq!(again, Some(Ok(settled)), "a resend, none either");
    }

    #[tokio::test]
    async fn a_final_refusal_is_kept_and_another_call_under_its_id_is_a_conflict() {
        let dir = tempfile::tempdir().unwrap();
        let store = store(&dir);
        let (command, who) = (CommandId::new(), author());
        let running = run(&store, receipt(command, "add", who)).await;
        let refused = store.settle(running, Err(Refusal::invalid("empty"))).await;
        assert_eq!(refused.unwrap_err().code, Code::Invalid);
        let again = answered(&store, receipt(command, "add", who)).await;
        assert_eq!(again.unwrap().unwrap_err().code, Code::Invalid);

        let other_params = with(command, "add", who, &serde_json::json!({ "text": "b" }));
        for other in [
            receipt(command, "remove", who),
            receipt(command, "add", author()),
            other_params,
        ] {
            let refused = answered(&store, other).await;
            assert_eq!(refused.unwrap().unwrap_err().code, Code::Conflict);
        }
    }

    #[tokio::test]
    async fn a_passing_refusal_is_not_kept() {
        let dir = tempfile::tempdir().unwrap();
        let store = store(&dir);
        let (command, who) = (CommandId::new(), author());
        let running = run(&store, receipt(command, "add", who)).await;
        let failed = store.command(receipt(command, "add", who), |_| -> Result<(), _> {
            Err(Error::Closed)
        });
        let failed = failed.await.unwrap_err();
        assert_eq!(failed.code, Code::Internal);
        let settled = store.settle(running, Err(failed)).await;
        assert_eq!(settled.unwrap_err().code, Code::Internal);

        let running = run(&store, receipt(command, "add", who)).await;
        let settled = store.settle(running, Ok(Value::from(1))).await;
        assert_eq!(settled.unwrap().value, Value::from(1), "a resend runs");
    }

    #[tokio::test]
    async fn a_passing_refusal_after_the_change_is_written_may_have_run() {
        let dir = tempfile::tempdir().unwrap();
        let store = store(&dir);
        let who = author();
        // With a fact, and with none: either change was written.
        for (count, quietly) in [(1, false), (2, true)] {
            let command = CommandId::new();
            let running = run(&store, receipt(command, "add", who)).await;
            if quietly {
                add_quietly(&store, receipt(command, "add", who))
                    .await
                    .unwrap();
            } else {
                add(&store, receipt(command, "add", who)).await.unwrap();
            }
            let settled = store.settle(running, Err(Refusal::internal())).await;
            assert_eq!(settled.unwrap_err().code, Code::Internal, "its caller's");
            for _ in 0..2 {
                let again = answered(&store, receipt(command, "add", who)).await;
                assert_eq!(again.unwrap().unwrap_err().code, Code::MayHaveRun);
            }
            assert_eq!(notes(&store).await, count, "never written again");
        }
    }

    #[test]
    fn a_receipt_kept_before_the_written_mark_answers_as_it_did() {
        let mut sql = Connection::open_in_memory().unwrap();
        // Up to the step that adds `written`, however many come after it.
        let step = KERNEL_MIGRATIONS
            .iter()
            .position(|text| text.contains("ADD COLUMN written"))
            .expect("the step that adds `written`");
        migrate(&mut sql, KERNEL, &KERNEL_MIGRATIONS[..step]).unwrap();
        let who = author();
        let (begun, done) = (CommandId::new(), CommandId::new());
        // Each at the log's head of then, 7: begun with its change
        // written, and answered.
        for (command, answered, ok) in [(begun, false, None), (done, true, Some("1"))] {
            sql.execute(
                "INSERT INTO kernel_receipts
                     (command, module, method, author_kind, author_id, params, answered, ok, seq, at)
                 VALUES (?1, 'notes', 'add', ?2, ?3, ?4, ?5, ?6, 7, 0)",
                params![
                    command,
                    who.kind(),
                    who.id(),
                    Receipt::hash(&Value::Null),
                    answered,
                    ok
                ],
            )
            .unwrap();
        }
        migrate(&mut sql, KERNEL, KERNEL_MIGRATIONS).unwrap();
        let kept = |command| receipt(command, "add", who).kept(&sql).unwrap();
        assert!(matches!(kept(begun), Some(Kept::Begun { written: true })));
        assert!(
            matches!(kept(done), Some(Kept::Answered(Ok(value), Some(7))) if value == 1),
            "a resend, the same place"
        );
    }

    /// A step beats, inside a long one too, and so does the copy kept
    /// before it (#3373).
    #[test]
    fn a_store_beats_while_it_steps_and_is_copied() {
        let folder = tempfile::tempdir().unwrap();
        let mut sql = Connection::open(folder.path().join("beats.sqlite3")).unwrap();
        let long = "CREATE TABLE beats AS WITH RECURSIVE n(i) AS \
                    (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 300000) SELECT i FROM n;";
        let before = now_ms();
        migrate(&mut sql, "beats", &[long]).unwrap();
        let stepped = stepped_at().unwrap();
        assert!(stepped >= before, "{stepped} < {before}");
        copy_whole(&sql, &folder.path().join("copy.sqlite3")).unwrap();
        assert!(stepped_at().unwrap() >= stepped);
    }

    /// A fact from before the kernel kept where each came from reads as
    /// none, and is never filled in; one written now says it (ADR 0190).
    #[test]
    fn a_fact_from_before_the_source_says_none_and_one_now_says_it() {
        let mut sql = Connection::open_in_memory().unwrap();
        let step = KERNEL_MIGRATIONS
            .iter()
            .position(|text| text.contains("kernel_events ADD COLUMN source"))
            .expect("the step that adds `source`");
        migrate(&mut sql, KERNEL, &KERNEL_MIGRATIONS[..step]).unwrap();
        let who = author();
        sql.execute(
            "INSERT INTO kernel_events (id, module, kind, version, subject, author_kind, author_id, at, payload)
             VALUES (?1, 'notes', 'added', 1, NULL, ?2, ?3, 0, '{}')",
            params![EventId::new(), who.kind(), who.id()],
        )
        .unwrap();
        migrate(&mut sql, KERNEL, KERNEL_MIGRATIONS).unwrap();
        let mut now = Event {
            seq: 0,
            id: EventId::new(),
            module: "notes".into(),
            kind: "added".into(),
            version: 1,
            subject: None,
            author: who,
            at: 1,
            payload: Value::Null,
            source: Some(Source::engine()),
        };
        events::append(&sql, &mut now).unwrap();
        let read = events::after(&sql, 0, &Default::default(), 10, &Default::default()).unwrap();
        let sources: Vec<_> = read.into_iter().map(|event| event.source).collect();
        assert_eq!(sources, [None, Some(Source::engine())]);
    }

    #[tokio::test]
    async fn params_hash_alike_however_their_fields_are_ordered() {
        let one = serde_json::json!({ "a": 1, "b": { "c": [1, "x"], "d": null } });
        let two: Value =
            serde_json::from_str(r#"{ "b": { "d": null, "c": [1, "x"] }, "a": 1 }"#).unwrap();
        assert_eq!(Receipt::hash(&one), Receipt::hash(&two));
        for other in [
            serde_json::json!({ "a": 1, "b": { "c": ["x", 1], "d": null } }),
            serde_json::json!({ "a": "1", "b": { "c": [1, "x"], "d": null } }),
            serde_json::json!({ "a": 1 }),
            Value::Null,
        ] {
            assert_ne!(Receipt::hash(&one), Receipt::hash(&other), "{other}");
        }
    }

    #[tokio::test]
    async fn a_resend_while_it_runs_gets_what_the_run_answers() {
        let dir = tempfile::tempdir().unwrap();
        let store = Arc::new(store(&dir));
        let (command, who) = (CommandId::new(), author());
        let running = run(&store, receipt(command, "add", who)).await;
        let waits = tokio::spawn({
            let store = store.clone();
            async move { answered(&store, receipt(command, "add", who)).await }
        });
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        assert!(!waits.is_finished(), "it waits for the run");
        let settled = store.settle(running, Err(Refusal::internal())).await;
        let waited = waits.await.unwrap();
        assert_eq!(waited, Some(settled), "the run's own answer, run once");
    }

    #[tokio::test]
    async fn a_run_cut_short_by_a_restart_may_have_run_for_good() {
        let dir = tempfile::tempdir().unwrap();
        let (command, who) = (CommandId::new(), author());
        let store = store(&dir);
        let running = run(&store, receipt(command, "add", who)).await;
        // The engine stops while the command runs.
        drop(running);
        drop(store);

        let store = Arc::new(self::store(&dir));
        let resend = || {
            let store = store.clone();
            tokio::spawn(async move { answered(&store, receipt(command, "add", who)).await })
        };
        let (one, two) = (resend(), resend());
        for unsure in [
            one.await.unwrap(),
            two.await.unwrap(),
            resend().await.unwrap(),
        ] {
            assert_eq!(unsure.unwrap().unwrap_err().code, Code::MayHaveRun);
        }
    }

    #[tokio::test]
    async fn a_change_written_and_never_answered_may_have_run_after_a_restart() {
        let dir = tempfile::tempdir().unwrap();
        let (command, who) = (CommandId::new(), author());
        let store = store(&dir);
        let running = run(&store, receipt(command, "add", who)).await;
        add(&store, receipt(command, "add", who)).await.unwrap();
        // The engine stops before the handler answers.
        drop(running);
        drop(store);

        let store = self::store(&dir);
        for _ in 0..2 {
            let unsure = answered(&store, receipt(command, "add", who)).await;
            let refusal = unsure.unwrap().unwrap_err();
            assert_eq!(refusal, unanswered(true), "not the change's own value");
        }
        assert_eq!(notes(&store).await, 1);
    }

    /// Sets `command`'s receipt as last written `age` ago.
    async fn age(store: &Store, command: CommandId, age: Duration) {
        let at = now_ms() - i64::try_from(age.as_millis()).unwrap();
        let aged = store.on_writer(move |sql| {
            let set = "UPDATE kernel_receipts SET at = ?1 WHERE command = ?2";
            Ok(sql.execute(set, params![at, command])?)
        });
        assert_eq!(aged.await.unwrap(), 1, "{command} has a receipt");
    }

    #[tokio::test]
    async fn collect_keeps_every_receipt_a_resend_in_its_window_needs() {
        const DAY: Duration = Duration::from_secs(24 * 3600);
        // A resend comes within seven days of its command's first send
        // (ADR 0082, decision 16), and a receipt is last written no sooner.
        let window = DAY * 7;
        assert!(window < KEPT - DAY);
        let dir = tempfile::tempdir().unwrap();
        let store = Arc::new(store(&dir));
        let who = author();
        let of = move |command| receipt(command, "add", who);

        for age in [window, KEPT - DAY] {
            // A value, a final refusal, and a run cut short.
            let (done, refused, cut) = (CommandId::new(), CommandId::new(), CommandId::new());
            let first = store.settle(run(&store, of(done)).await, Ok(Value::from(1)));
            let first = first.await;
            let refusal = Err(Refusal::invalid("empty"));
            let _ = store.settle(run(&store, of(refused)).await, refusal).await;
            drop(run(&store, of(cut)).await);
            for command in [done, refused, cut] {
                self::age(&store, command, age).await;
            }
            store.collect().await.unwrap();
            assert_eq!(answered(&store, of(done)).await, Some(first), "{age:?}");
            let again = answered(&store, of(refused)).await.unwrap();
            assert_eq!(again.unwrap_err().code, Code::Invalid);
            // Its first resend hears it may have run, and so does each
            // after, however late in its window.
            let unsure = answered(&store, of(cut)).await.unwrap();
            assert_eq!(unsure.unwrap_err().code, Code::MayHaveRun);
            self::age(&store, cut, age).await;
            store.collect().await.unwrap();
            let unsure = answered(&store, of(cut)).await.unwrap();
            assert_eq!(unsure.unwrap_err().code, Code::MayHaveRun);
        }

        // A command that still runs keeps its receipt however old, so a
        // resend waits for its answer. Past `KEPT`, one no run holds goes,
        // answered or not.
        let (long, old, old_cut) = (CommandId::new(), CommandId::new(), CommandId::new());
        let running = run(&store, of(long)).await;
        let _ = store
            .settle(run(&store, of(old)).await, Ok(Value::from(1)))
            .await;
        drop(run(&store, of(old_cut)).await);
        self::age(&store, long, KEPT + DAY * 10).await;
        for command in [old, old_cut] {
            self::age(&store, command, KEPT + DAY).await;
        }
        assert_eq!(store.collect().await.unwrap(), 2, "old and old_cut");
        let waits = tokio::spawn({
            let store = store.clone();
            async move { answered(&store, of(long)).await }
        });
        tokio::time::sleep(Duration::from_millis(50)).await;
        assert!(!waits.is_finished(), "it waits for the run");
        let settled = store.settle(running, Ok(Value::from("long"))).await;
        assert_eq!(waits.await.unwrap(), Some(settled), "run once");
        for gone in [old, old_cut] {
            let again = store.begin(of(gone)).await.unwrap();
            assert!(matches!(again, Begun::Run(_)), "a new command");
        }
    }

    #[tokio::test]
    async fn a_change_that_panics_is_refused_and_the_writer_goes_on() {
        let dir = tempfile::tempdir().unwrap();
        let store = store(&dir);
        let mut heard = store.subscribe();
        let (command, who) = (CommandId::new(), author());
        let add = move |tx: &mut Tx<'_>, text: &str| -> Result<(), Error> {
            tx.sql()
                .execute("INSERT INTO notes_items (text) VALUES (?1)", [text])?;
            tx.say(Raw("added", json!(text)), None, who)?;
            Ok(())
        };
        let refused = store
            .command(
                receipt(command, "add", who),
                move |tx| -> Result<(), Error> {
                    add(tx, "lost")?;
                    panic!("a handler's bug");
                },
            )
            .await
            .unwrap_err();
        assert_eq!(
            refused.code,
            Code::Internal,
            "an engine failure, not maybe run"
        );
        let panicked = store.write("notes", |_| -> Result<(), Error> { panic!("again") });
        assert!(matches!(panicked.await, Err(Error::Panicked)));

        // The writer goes on, and nothing of either change was kept.
        store
            .write("notes", move |tx| add(tx, "kept"))
            .await
            .unwrap();
        let texts = store
            .read(|sql| {
                let mut rows = sql.prepare("SELECT text FROM notes_items")?;
                let texts = rows.query_map([], |row| row.get::<_, String>(0))?;
                Ok(texts.collect::<Result<Vec<_>, _>>()?)
            })
            .await
            .unwrap();
        assert_eq!(texts, ["kept"]);
        assert_eq!(heard.recv().await.unwrap().payload, Value::from("kept"));
        // It kept no receipt, so the same command may go again.
        let again = store
            .command(receipt(command, "add", who), |_| Ok(Value::from(1)))
            .await;
        assert_eq!(again, Ok(Value::from(1)));
    }

    #[tokio::test]
    async fn the_event_log_is_never_rewritten() {
        let dir = tempfile::tempdir().unwrap();
        let store = store(&dir);
        let who = author();
        store
            .write("notes", move |tx| {
                tx.say(Raw("added", json!("kept")), None, who)?;
                Ok(())
            })
            .await
            .unwrap();
        for rewrite in [
            "UPDATE kernel_events SET payload = '\"changed\"'",
            "DELETE FROM kernel_events",
        ] {
            // Not even by the kernel, which the authorizer lets through.
            let rewritten = store
                .write(KERNEL, move |tx| Ok(tx.kernel().execute(rewrite, [])?))
                .await;
            assert!(rewritten.is_err_and(|e| !refused(&e)), "{rewrite}");
            let denied = store
                .write("notes", move |tx| Ok(tx.sql().execute(rewrite, [])?))
                .await;
            assert!(denied.is_err_and(|e| refused(&e)), "{rewrite}");
        }
    }

    #[tokio::test]
    async fn steps_run_once_and_a_newer_database_is_not_opened() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("project.sqlite3");
        let notes_items = tables_of_notes(&["CREATE TABLE notes_items (text TEXT)"]);
        drop(Store::open(&path, &notes_items).unwrap());
        drop(Store::open(&path, &notes_items).unwrap());
        // A module's newer data turns off the module alone.
        let older = Store::open(&path, &tables_of_notes(&[]));
        let newer = |why: &Error| matches!(why, Error::Refused(r) if r.code == Code::Conflict);
        assert!(off_as(&older, newer));
        drop(older);
        // The kernel's own keeps the store shut.
        let sql = Connection::open(&path).unwrap();
        sql.execute(
            "INSERT INTO kernel_migrations (ledger, step, at) VALUES (?1, ?2, 0)",
            params![KERNEL, KERNEL_MIGRATIONS.len() as i64 + 1],
        )
        .unwrap();
        drop(sql);
        let older = Store::open(&path, &notes_items);
        assert!(matches!(older, Err(Error::Refused(r)) if r.code == Code::Conflict));
    }

    /// #3215: the way back to the build before an update is the store as
    /// it was, kept beside it before the update's first step.
    #[tokio::test]
    async fn a_store_is_kept_as_it_was_before_its_first_new_step_and_only_then() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("project.sqlite3");
        let copy = before::beside(&path);
        let [one, two, three, four] = [1, 2, 3, 4].map(|n| &NOTES[..n]);
        // A new store has nothing to go back to, nor one with no step.
        drop(Store::open(&path, &tables_of_notes(one)).unwrap());
        drop(Store::open(&path, &tables_of_notes(one)).unwrap());
        assert!(!copy.exists());
        let sql = Connection::open(&path).unwrap();
        sql.execute("INSERT INTO notes_items VALUES ('kept')", [])
            .unwrap();
        drop(sql);
        // An update with a step: the store as it was, rows and steps.
        drop(Store::open(&path, &tables_of_notes(two)).unwrap());
        let steps = |path: &Path| steps_of(path, "notes");
        assert_eq!(steps(&copy), 1);
        assert_eq!(steps(&path), 2);
        let row: String = Connection::open(&copy)
            .unwrap()
            .query_row("SELECT text FROM notes_items", [], |row| row.get(0))
            .unwrap();
        assert_eq!(row, "kept");
        // A step that fails is tried at each start, and the way back is
        // the copy taken before it, not the store since.
        const FAILING: &[&str] = &[NOTES[0], NOTES[1], "INSERT INTO notes_tagz VALUES ('x')"];
        drop(Store::open(&path, &tables_of_notes(FAILING)).unwrap());
        assert_eq!(steps(&copy), 2);
        let sql = Connection::open(&path).unwrap();
        sql.execute("INSERT INTO notes_items (text) VALUES ('since')", [])
            .unwrap();
        drop(sql);
        drop(Store::open(&path, &tables_of_notes(FAILING)).unwrap());
        let rows: i64 = Connection::open(&copy)
            .unwrap()
            .query_row("SELECT COUNT(*) FROM notes_items", [], |row| row.get(0))
            .unwrap();
        assert_eq!(rows, 1, "the copy is the one taken before the step");
        // The build that takes that step at last keeps the same way back;
        // the next update with a step writes over it.
        drop(Store::open(&path, &tables_of_notes(three)).unwrap());
        assert_eq!((steps(&copy), steps(&path)), (2, 3));
        drop(Store::open(&path, &tables_of_notes(four)).unwrap());
        assert_eq!((steps(&copy), steps(&path)), (3, 4));
        // The way back: the build before opens the copy whole, where it
        // turns itself off in the store the update stepped.
        let older = Store::open(&path, &tables_of_notes(three)).unwrap();
        assert_eq!(older.off().len(), 1, "the store is newer than it");
        drop(older);
        let back = dir.path().join("back.sqlite3");
        std::fs::copy(&copy, &back).unwrap();
        let older = Store::open(&back, &tables_of_notes(three)).unwrap();
        assert!(older.off().is_empty(), "the copy is its own");
    }

    /// #3215: the copy is the store as the build before left it, whichever
    /// ledger an update steps: one taken before an earlier update of
    /// another ledger is no way back, and the one a store a newer kernel
    /// stepped had stays. Reading it leaves nothing beside it.
    #[tokio::test]
    async fn the_copy_is_the_build_before_whichever_ledger_an_update_steps() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("project.sqlite3");
        let copy = before::beside(&path);
        let open = |notes: &'static [&'static str], tags: &'static [&'static str]| {
            Store::open(&path, &[tables_of("notes", notes), tables_of("tags", tags)])
        };
        let steps = |path: &Path| (steps_of(path, "notes"), steps_of(path, "tags"));
        const TAGS: &[&str] = &[
            "CREATE TABLE tags_items (tag TEXT)",
            "CREATE TABLE tags_pins (tag TEXT)",
        ];
        let [notes, notes_2, notes_3] = [1, 2, 3].map(|n| &NOTES[..n]);
        let [tags, tags_2] = [1, 2].map(|n| &TAGS[..n]);
        drop(open(notes, tags).unwrap());
        drop(open(notes_2, tags).unwrap());
        assert_eq!(steps(&copy), (1, 1));
        drop(open(notes_2, tags_2).unwrap());
        assert_eq!(steps(&copy), (2, 1), "the build before stepped notes");
        for beside in ["-wal", "-shm", "-journal"] {
            assert!(!before::named(&copy, beside).exists(), "{beside}");
        }
        // A newer kernel stepped the store: it is refused, and its way back
        // is not written over.
        let sql = Connection::open(&path).unwrap();
        sql.execute(
            "INSERT INTO kernel_migrations (ledger, step, at) VALUES ('kernel', 100000, 0)",
            [],
        )
        .unwrap();
        drop(sql);
        let refused = open(notes_3, tags_2).err().unwrap();
        assert!(
            format!("{refused:?}").contains("newer Banda"),
            "{refused:?}"
        );
        assert_eq!(steps(&copy), (2, 1));
    }

    /// A store a newer build stepped, and the copy beside it from before
    /// those steps: `notes` written before the update, then `newer` by
    /// the build with one step more. Answers the store's path.
    fn stepped_by_a_newer_build(dir: &tempfile::TempDir) -> std::path::PathBuf {
        let path = dir.path().join("project.sqlite3");
        let write = |text: &str| {
            let sql = Connection::open(&path).unwrap();
            sql.execute("INSERT INTO notes_items (text) VALUES (?1)", [text])
                .unwrap();
        };
        drop(Store::open(&path, &tables_of_notes(&NOTES[..1])).unwrap());
        write("before");
        drop(Store::open(&path, &tables_of_notes(&NOTES[..2])).unwrap());
        write("newer");
        path
    }

    /// The stores in `dir`, by name, without SQLite's files beside them.
    fn stores_in(dir: &tempfile::TempDir) -> Vec<String> {
        let names = std::fs::read_dir(dir.path()).unwrap().flatten();
        let mut names: Vec<String> = names
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .filter(|name| !name.ends_with("-wal") && !name.ends_with("-shm"))
            .collect();
        names.sort();
        names
    }

    fn texts(path: &Path) -> Vec<String> {
        let sql = Connection::open(path).unwrap();
        let mut read = sql.prepare("SELECT text FROM notes_items").unwrap();
        let texts = read.query_map([], |row| row.get(0)).unwrap();
        texts.map(Result::unwrap).collect()
    }

    /// #3373: a start that comes back from a build that did not start
    /// takes back the copy from before its steps, and keeps the store it
    /// stepped aside, whole and by name; done once, it is done.
    #[tokio::test]
    async fn a_start_that_comes_back_takes_the_copy_back_and_keeps_the_newer_store() {
        let dir = tempfile::tempdir().unwrap();
        let path = stepped_by_a_newer_build(&dir);
        let notes = tables_of_notes(&NOTES[..1]);
        let at = 1_781_431_200_000; // 2026-06-14T10:00:00Z
        before::back_by(
            &path,
            &notes,
            "0.2.0-dev.3/../x",
            at,
            &mut crate::host::rename,
        )
        .unwrap();
        let aside = dir
            .path()
            .join("project.sqlite3.from-0.2.0-dev.3..x-20260614T100000Z");
        assert_eq!(texts(&aside), ["before", "newer"]);
        assert_eq!(steps_of(&aside, "notes"), 2);
        assert_eq!(texts(&path), ["before"]);
        assert!(!before::beside(&path).exists(), "the copy is the store now");
        let store = Store::open(&path, &notes).unwrap();
        assert!(store.off().is_empty(), "the store is this build's");
        drop(store);
        before::back(&path, &notes, "0.2.0-dev.3").unwrap();
        let kept = [
            "project.sqlite3",
            "project.sqlite3.from-0.2.0-dev.3..x-20260614T100000Z",
        ];
        assert_eq!(stores_in(&dir), kept, "nothing more is set aside");
    }

    /// #3373: without both a newer store and a start that comes back,
    /// nothing is taken back: a store a newer kernel stepped is refused,
    /// and so it is with no copy that fits, in words that name it; one
    /// whose module alone is newer opens with that module off.
    #[tokio::test]
    async fn without_a_come_back_and_a_copy_that_fits_nothing_is_taken_back() {
        let dir = tempfile::tempdir().unwrap();
        let path = stepped_by_a_newer_build(&dir);
        let notes = tables_of_notes(&NOTES[..1]);
        let store = Store::open(&path, &notes).unwrap();
        assert_eq!(store.off().len(), 1, "no come-back: as before");
        drop(store);
        let sql = Connection::open(&path).unwrap();
        sql.execute(
            "INSERT INTO kernel_migrations (ledger, step, at) VALUES ('kernel', 100000, 0)",
            [],
        )
        .unwrap();
        drop(sql);
        let refused = Store::open(&path, &notes).err().unwrap();
        assert!(
            format!("{refused:?}").contains("newer Banda"),
            "{refused:?}"
        );
        // The copy is gone: a come-back has none that fits.
        std::fs::remove_file(before::beside(&path)).unwrap();
        let refused = before::back(&path, &notes, "0.2.0-dev.3").err().unwrap();
        let said = format!("{refused:?}");
        assert!(said.contains("project.sqlite3.before-update"), "{said}");
        assert_eq!(texts(&path), ["before", "newer"]);
        // A store this build knows whole is left as it is.
        let fresh = dir.path().join("fresh.sqlite3");
        drop(Store::open(&fresh, &notes).unwrap());
        before::back(&fresh, &notes, "0.2.0-dev.3").unwrap();
        assert_eq!(stores_in(&dir), ["fresh.sqlite3", "project.sqlite3"]);
    }

    /// #3373: a take-back cut after its first move puts that move back,
    /// so the newer store stays where it was and is refused or opened as
    /// without it; one whose way back fails too names where the store is,
    /// and is finished as the store next opens, never opened empty.
    #[tokio::test]
    async fn a_take_back_cut_after_its_first_move_loses_no_store() {
        let dir = tempfile::tempdir().unwrap();
        let path = stepped_by_a_newer_build(&dir);
        let notes = tables_of_notes(&NOTES[..1]);
        // Each move by its count: the first sets the store aside, the
        // second takes the copy in, a third puts the first back.
        let failing = |fails: fn(usize) -> bool| {
            let mut made = 0;
            move |from: &Path, to: &Path| {
                made += 1;
                if fails(made) {
                    return Err(std::io::Error::other("the disk went away"));
                }
                crate::host::rename(from, to)
            }
        };
        let cut = before::back_by(&path, &notes, "0.2.0-dev.3", 0, &mut failing(|n| n == 2));
        // Its words, not its Debug, which doubles a Windows path's backslashes.
        let said = cut.unwrap_err().to_string();
        assert!(said.contains("it is as it was"), "{said}");
        assert_eq!(texts(&path), ["before", "newer"]);
        assert_eq!(
            stores_in(&dir),
            ["project.sqlite3", "project.sqlite3.before-update"]
        );
        // The way back is cut too: the store is aside, and said so.
        let cut = before::back_by(&path, &notes, "0.2.0-dev.3", 0, &mut failing(|n| n >= 2));
        let said = cut.unwrap_err().to_string();
        let aside = dir
            .path()
            .join("project.sqlite3.from-0.2.0-dev.3-19700101T000000Z");
        assert!(said.contains(&aside.display().to_string()), "{said}");
        assert_eq!(texts(&aside), ["before", "newer"]);
        // As after a crash between the moves: the next open finishes it,
        // and no store opens empty in the place of the one set aside.
        assert!(!path.exists());
        drop(Store::open(&path, &notes).unwrap());
        assert_eq!(texts(&path), ["before"]);
        assert_eq!(texts(&aside), ["before", "newer"]);
    }

    /// #3215: a copy that cannot be made keeps the store as it was, with
    /// why in words, and no step runs on it.
    #[tokio::test]
    async fn no_step_runs_on_a_store_whose_copy_could_not_be_made() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("project.sqlite3");
        drop(Store::open(&path, &tables_of_notes(&NOTES[..1])).unwrap());
        // Where the copy is written, a folder: it cannot be.
        let writing = before::named(&before::beside(&path), crate::project::UNFINISHED);
        std::fs::create_dir(&writing).unwrap();
        let refused = Store::open(&path, &tables_of_notes(&NOTES[..2]));
        assert!(
            matches!(&refused, Err(Error::Refused(r)) if r.code == Code::Conflict
                && r.message.starts_with("Banda did not update this store")),
            "{:?}",
            refused.err()
        );
        assert_eq!(steps_of(&path, "notes"), 1, "no step ran");
        assert!(!before::beside(&path).exists());
    }

    #[tokio::test]
    async fn a_step_that_fails_turns_off_its_module_alone_and_leaves_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("project.sqlite3");
        let other = Tables {
            module: "other",
            legacy: &[],
            was: &[],
            migrations: &["CREATE TABLE other_items (text TEXT)"],
        };
        let with = |steps| [tables_of_notes(steps)[0], other];
        let broken = with(&[
            "CREATE TABLE notes_items (text TEXT)",
            "CREATE TABLE notes_tags (tag TEXT); INSERT INTO notes_tagz VALUES ('x')",
        ]);
        let store = Store::open(&path, &broken).unwrap();
        let off = store.off();
        let [off] = &off[..] else {
            panic!("notes alone is off");
        };
        assert_eq!((off.module, off.step), ("notes", Some(2)));
        assert_eq!(
            off.words(),
            "Step 2 of its tables failed: no such table: notes_tagz."
        );
        // The module after it came up to date, and runs.
        store
            .write("other", |tx| {
                tx.sql()
                    .execute("INSERT INTO other_items VALUES ('kept')", [])?;
                Ok(())
            })
            .await
            .unwrap();
        drop(store);
        // The steps before it are kept and the failed one left nothing, so
        // the step put right runs.
        let mended = with(&[
            "CREATE TABLE notes_items (text TEXT)",
            "CREATE TABLE notes_tags (tag TEXT)",
        ]);
        let store = Store::open(&path, &mended).unwrap();
        assert!(store.off().is_empty());
    }

    #[tokio::test]
    async fn a_new_effect_is_due_at_once_by_any_clock() {
        let dir = tempfile::tempdir().unwrap();
        let store = store(&dir);
        let queued = store.write("notes", |tx| tx.enqueue("publish", "feed", &"kept"));
        queued.await.unwrap();
        // Due by a clock read before the change: the far past.
        let due = store.read(|sql| crate::outbox::next_due(sql, "this boot", 0, r#"["notes"]"#));
        assert_eq!(due.await.unwrap(), (Some(crate::held::AT_ONCE), None));
    }

    #[tokio::test]
    async fn a_module_s_change_and_reads_reach_its_own_tables_and_the_kernel_s_api() {
        let dir = tempfile::tempdir().unwrap();
        let store = store(&dir);
        let who = author();
        let seq = store
            .write("notes", move |tx| {
                tx.sql()
                    .execute("INSERT INTO notes_items (text) VALUES ('kept')", [])?;
                tx.enqueue("publish", "feed", &"kept")?;
                Ok(tx.say(Raw("added", json!("kept")), None, who)?.seq)
            })
            .await
            .unwrap();
        let receipts = "SELECT count(*) FROM kernel_receipts";
        let changed = store
            .write("notes", move |tx| {
                tx.sql()
                    .execute("INSERT INTO notes_items (text) VALUES ('lost')", [])?;
                Ok(tx
                    .sql()
                    .query_row(receipts, [], |row| row.get::<_, i64>(0))?)
            })
            .await;
        assert!(changed.is_err_and(|e| refused(&e)));
        let count = |sql: &Connection| {
            Ok(
                sql.query_row("SELECT count(*) FROM notes_items", [], |row| {
                    row.get::<_, i64>(0)
                })?,
            )
        };
        assert_eq!(
            store.read_as("notes", count).await.unwrap(),
            1,
            "rolled back"
        );
        let log = |sql: &Connection| Ok(sql.query_row(receipts, [], |row| row.get::<_, i64>(0))?);
        let read = store.read_as("notes", log).await;
        assert!(read.is_err_and(|e| refused(&e)));
        let (at, notes) = store.view("notes", count).await.unwrap();
        assert_eq!((at, notes), (seq, 1));
        let viewed = store.view("notes", log).await;
        assert!(viewed.is_err_and(|e| refused(&e)));
        // The reader is the kernel's again, out of the view's transaction.
        assert_eq!(store.read(log).await.unwrap(), 0);
        let stranger = store.read_as("stranger", count).await;
        assert!(stranger.is_err_and(|e| refused(&e)));
    }

    /// The count of `table`'s rows.
    fn count(table: &'static str) -> impl FnOnce(&Connection) -> Result<i64, Error> + Send {
        move |sql| {
            Ok(
                sql.query_row(&format!("SELECT count(*) FROM {table}"), [], |row| {
                    row.get(0)
                })?,
            )
        }
    }

    #[tokio::test]
    async fn a_module_runs_no_transaction_nor_any_change_of_shape_as_it_runs() {
        let dir = tempfile::tempdir().unwrap();
        let store = store(&dir);
        for sql in [
            "INSERT INTO notes_items (text) VALUES ('early'); COMMIT",
            "SAVEPOINT inner; INSERT INTO notes_items (text) VALUES ('inner')",
            "CREATE TABLE notes_more (text TEXT)",
            "ALTER TABLE notes_items ADD COLUMN at INTEGER",
            "ALTER TABLE notes_items RENAME TO notes_old",
            "ATTACH DATABASE ':memory:' AS elsewhere",
            "PRAGMA writable_schema = ON",
            "PRAGMA table_info(notes_items)",
            "SELECT sql FROM sqlite_master",
            "SELECT name FROM sqlite_sequence",
            "DELETE FROM sqlite_sequence WHERE name = 'kernel_outbox'",
        ] {
            let ran = store
                .write("notes", move |tx| Ok(tx.sql().execute_batch(sql)?))
                .await;
            assert!(matches!(&ran, Err(e) if refused(e)), "{sql}: {ran:?}");
        }
        assert_eq!(
            store.read_as("notes", count("notes_items")).await.unwrap(),
            0
        );
    }

    #[tokio::test]
    async fn a_module_s_read_holds_the_reader_in_no_transaction() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(
            &dir.path().join("project.sqlite3"),
            &[
                tables_of_notes(&["CREATE TABLE notes_items (text TEXT NOT NULL)"])[0],
                Tables {
                    module: "other",
                    legacy: &[],
                    was: &[],
                    migrations: &["CREATE TABLE other_items (text TEXT NOT NULL)"],
                },
            ],
        )
        .unwrap();
        let pinned = store
            .read_as("notes", |sql| {
                Ok(sql.execute_batch("SAVEPOINT pin; SELECT count(*) FROM notes_items")?)
            })
            .await;
        assert!(pinned.is_err_and(|e| refused(&e)));
        let who = author();
        let seq = store
            .write("notes", move |tx| {
                Ok(tx.say(Raw("added", json!("kept")), None, who)?.seq)
            })
            .await
            .unwrap();
        let (at, others) = store.view("other", count("other_items")).await.unwrap();
        assert_eq!((at, others), (seq, 0), "a view of now, from another module");
    }

    #[tokio::test]
    async fn a_module_is_not_given_a_statement_the_kernel_cached() {
        let dir = tempfile::tempdir().unwrap();
        let store = store(&dir);
        // No value is bound, so SQLite would hand it back as it was.
        let receipts = "SELECT count(*) FROM kernel_receipts";
        let cached = move |sql: &Connection| Ok(sql.prepare_cached(receipts).map(drop)?);
        store.read(cached).await.unwrap();
        let read = store.read_as("notes", cached).await;
        assert!(read.is_err_and(|e| refused(&e)));
        let written = store
            .write("notes", move |tx| {
                cached(&tx.kernel())?;
                cached(tx.sql())
            })
            .await;
        assert!(written.is_err_and(|e| refused(&e)));
    }

    #[tokio::test]
    async fn both_connections_trust_no_function_the_schema_names() {
        let dir = tempfile::tempdir().unwrap();
        let store = store(&dir);
        let trusted = |sql: &Connection| {
            Ok(sql.query_row("PRAGMA trusted_schema", [], |row| row.get::<_, i64>(0))?)
        };
        assert_eq!(store.read(trusted).await.unwrap(), 0);
        let written = store.write(KERNEL, move |tx| trusted(&tx.kernel()));
        assert_eq!(written.await.unwrap(), 0);
    }

    #[tokio::test]
    async fn a_module_s_steps_reach_only_its_own_tables_and_those_it_kept_from_before() {
        let dir = tempfile::tempdir().unwrap();
        let refused_steps: [&'static [&'static str]; 10] = [
            &["CREATE TABLE other_items (text TEXT)"],
            &["CREATE INDEX notes_by_seq ON kernel_events (seq)"],
            &["DROP TRIGGER kernel_events_are_not_changed"],
            &["INSERT INTO kernel_migrations (ledger, step, at) VALUES ('other', 1, 0)"],
            &["DELETE FROM sqlite_sequence WHERE name = 'kernel_outbox'"],
            &["CREATE TABLE notes_old (text TEXT); DROP TABLE notes_old"],
            &["CREATE VIEW notes_recent AS SELECT 1"],
            &["CREATE TABLE notes_items (text TEXT);
               CREATE TRIGGER notes_t AFTER INSERT ON notes_items BEGIN SELECT 1; END"],
            &["CREATE TEMP TABLE notes_scratch (text TEXT)"],
            &["CREATE TABLE notes_items (text TEXT); ALTER TABLE notes_items RENAME TO kernel_x"],
        ];
        let path = dir.path().join("refused.sqlite3");
        for steps in refused_steps {
            let opened = Store::open(&path, &tables_of_notes(steps));
            assert!(off_as(&opened, refused), "{steps:?}");
        }
        // SQLite asks nothing of a key's parent: the kernel reads it after.
        let keyed: [&'static [&'static str]; 2] = [
            &["CREATE TABLE notes_items (seq INTEGER REFERENCES kernel_events (seq))"],
            &["CREATE TABLE notes_items (id INTEGER PRIMARY KEY);
               ALTER TABLE notes_items ADD COLUMN thread TEXT REFERENCES other_threads (id)"],
        ];
        for steps in keyed {
            let opened = Store::open(&path, &tables_of_notes(steps));
            let invalid = |why: &Error| matches!(why, Error::Refused(r) if r.code == Code::Invalid);
            assert!(off_as(&opened, invalid), "{steps:?}");
        }
        let renamed = [Tables {
            module: "notes",
            legacy: &["jots"],
            was: &[],
            // A key SQLite makes an index for, and keys between its tables.
            migrations: &[
                "CREATE TABLE jots_items (text TEXT PRIMARY KEY, at INTEGER UNIQUE);
                 CREATE INDEX jots_by_at ON jots_items (at, text);
                 CREATE TABLE notes_tags (item TEXT REFERENCES jots_items (text));",
                "ALTER TABLE notes_tags ADD COLUMN seen INTEGER NOT NULL DEFAULT 0;
                 CREATE TABLE notes_counted (id INTEGER PRIMARY KEY AUTOINCREMENT);",
            ],
        }];
        let store = Store::open(&dir.path().join("kept.sqlite3"), &renamed).unwrap();
        store
            .write("notes", |tx| {
                tx.sql().execute_batch(
                    "INSERT INTO jots_items (text) VALUES ('kept');
                     INSERT INTO notes_tags (item) VALUES ('kept');
                     INSERT INTO notes_counted DEFAULT VALUES;",
                )?;
                Ok(())
            })
            .await
            .unwrap();
    }

    #[tokio::test]
    async fn a_module_s_full_text_index_is_its_own_on_both_connections() {
        let dir = tempfile::tempdir().unwrap();
        let refused_steps: [&'static [&'static str]; 2] = [
            &["CREATE VIRTUAL TABLE other_search USING fts5(text)"],
            &["CREATE VIRTUAL TABLE notes_boxes USING rtree(id, low, high)"],
        ];
        let path = dir.path().join("refused.sqlite3");
        for steps in refused_steps {
            let opened = Store::open(&path, &tables_of_notes(steps));
            assert!(off_as(&opened, refused), "{steps:?}");
        }
        let store = Store::open(
            &dir.path().join("project.sqlite3"),
            &tables_of_notes(&["CREATE VIRTUAL TABLE notes_search USING fts5(text)"]),
        )
        .unwrap();
        // FTS5 writes its shadow tables and asks its change count.
        store
            .write("notes", |tx| {
                tx.sql().execute_batch(
                    "INSERT INTO notes_search (rowid, text) VALUES (1, 'a kept note');
                     INSERT OR REPLACE INTO notes_search (rowid, text) VALUES (1, 'a found note');
                     INSERT INTO notes_search (rowid, text) VALUES (2, 'another note');
                     DELETE FROM notes_search WHERE rowid = 2;",
                )?;
                Ok(())
            })
            .await
            .unwrap();
        let found = store
            .read_as("notes", |sql| {
                Ok(sql.query_row(
                    "SELECT highlight(notes_search, 0, '[', ']'), bm25(notes_search)
                     FROM notes_search WHERE notes_search MATCH 'fou*'",
                    [],
                    |row| row.get::<_, String>(0),
                )?)
            })
            .await
            .unwrap();
        assert_eq!(found, "a [found] note", "read on the reader");
        let made = store
            .write("notes", |tx| {
                Ok(tx
                    .sql()
                    .execute_batch("CREATE VIRTUAL TABLE notes_more USING fts5(text)")?)
            })
            .await;
        assert!(made.is_err_and(|e| refused(&e)), "only in a step");
    }
}
