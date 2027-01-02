//! Kernel and module schema migrations (`KERNEL_MIGRATIONS`, ledger tracking,
//! authorizer-guarded step execution, and `try_steps`).

use super::{KERNEL, Off, beat};
use crate::tables::{Authorizer, Tables};
use crate::{Error, Refusal, now_ms};
use rusqlite::{Connection, params};
use std::sync::Arc;

/// The kernel's own steps. Each module keeps its own ledger next to them.
pub(crate) const KERNEL_MIGRATIONS: &[&str] = &[
    r#"
CREATE TABLE kernel_events (
    seq INTEGER PRIMARY KEY AUTOINCREMENT,
    id TEXT NOT NULL UNIQUE,
    module TEXT NOT NULL,
    kind TEXT NOT NULL,
    version INTEGER NOT NULL,
    subject TEXT,
    author_kind TEXT NOT NULL,
    author_id TEXT NOT NULL,
    at INTEGER NOT NULL,
    payload TEXT NOT NULL
);
CREATE INDEX kernel_events_by_subject ON kernel_events (module, subject, seq);
CREATE TRIGGER kernel_events_are_not_changed BEFORE UPDATE ON kernel_events
BEGIN SELECT RAISE(ABORT, 'the event log is never rewritten'); END;
CREATE TRIGGER kernel_events_are_not_deleted BEFORE DELETE ON kernel_events
BEGIN SELECT RAISE(ABORT, 'the event log is never rewritten'); END;

CREATE TABLE kernel_receipts (
    command TEXT PRIMARY KEY,
    module TEXT NOT NULL,
    method TEXT NOT NULL,
    author_kind TEXT NOT NULL,
    author_id TEXT NOT NULL,
    ok TEXT,
    refusal TEXT,
    at INTEGER NOT NULL
);

CREATE TABLE kernel_outbox (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    module TEXT NOT NULL,
    kind TEXT NOT NULL,
    key TEXT NOT NULL,
    payload TEXT NOT NULL,
    state TEXT NOT NULL CHECK (state IN ('pending', 'running', 'done', 'abandoned', 'failed')),
    boot TEXT,
    attempts INTEGER NOT NULL DEFAULT 0,
    next_at INTEGER NOT NULL,
    error TEXT,
    created_at INTEGER NOT NULL,
    settled_at INTEGER
);
CREATE INDEX kernel_outbox_by_key ON kernel_outbox (module, key, state, id);
"#,
    // Who runs an effect: the engine, or a worker outside it under a lease,
    // `lease_until` on the clock of the boot that gave it, and `carried`
    // while a restart gave it a fresh term its worker has not renewed.
    // `claim` counts the times an effect was taken: its claim's token.
    // `late_from` is the try an effect over the network counts its tries
    // from, past its deadline, and `cuts` its runs cut short. The indexes
    // let the rows a resend no longer needs go (ADR 0082, A6).
    r#"
ALTER TABLE kernel_outbox ADD COLUMN runner TEXT NOT NULL DEFAULT 'engine'
    CHECK (runner IN ('engine', 'worker'));
ALTER TABLE kernel_outbox ADD COLUMN claim INTEGER NOT NULL DEFAULT 0;
ALTER TABLE kernel_outbox ADD COLUMN worker TEXT;
ALTER TABLE kernel_outbox ADD COLUMN lease_ms INTEGER;
ALTER TABLE kernel_outbox ADD COLUMN lease_until INTEGER;
ALTER TABLE kernel_outbox ADD COLUMN carried INTEGER NOT NULL DEFAULT 0;
ALTER TABLE kernel_outbox ADD COLUMN late_from INTEGER;
ALTER TABLE kernel_outbox ADD COLUMN cuts INTEGER NOT NULL DEFAULT 0;
CREATE INDEX kernel_outbox_by_settled ON kernel_outbox (settled_at) WHERE settled_at IS NOT NULL;
CREATE INDEX kernel_receipts_by_at ON kernel_receipts (at);
"#,
    // A receipt is written as its command begins and answered as it ends,
    // with a hash of the params and the command's place in the log (ADR
    // 0082, decision 4). One kept before is answered, and has no hash.
    r#"
ALTER TABLE kernel_receipts ADD COLUMN params TEXT;
ALTER TABLE kernel_receipts ADD COLUMN seq INTEGER;
ALTER TABLE kernel_receipts ADD COLUMN answered INTEGER NOT NULL DEFAULT 1;
"#,
    // How far each durable listener has heard this store's log, kept
    // beside it (ADR 0082, decision 6): `listener` is `<module>.<name>`,
    // with `@<Project>` for a Project's module that hears this machine's
    // log, and `source_scope` the scope whose log it is (`cursors.rs`).
    r#"
CREATE TABLE kernel_cursors (
    listener TEXT NOT NULL,
    source_scope TEXT NOT NULL,
    seq INTEGER NOT NULL,
    at INTEGER NOT NULL,
    PRIMARY KEY (listener, source_scope)
);
"#,
    // Whether a command's change was written is kept apart from its place
    // in the log, `seq`, which is now the last fact it wrote, or none: a
    // client has nothing to wait to hear of one that wrote none (#880). A
    // receipt answered before keeps its place, so a resend gets the same.
    r#"
ALTER TABLE kernel_receipts ADD COLUMN written INTEGER NOT NULL DEFAULT 0;
UPDATE kernel_receipts SET written = 1 WHERE answered = 0 AND seq IS NOT NULL;
"#,
    // An effect held for a machine whose Banda is older than it (ADR 0183,
    // decision 5): by that machine's host key and the version it said,
    // until it says another; and when it woke, which its deadline counts
    // from then.
    r#"
ALTER TABLE kernel_outbox ADD COLUMN held_host TEXT;
ALTER TABLE kernel_outbox ADD COLUMN held_version TEXT;
ALTER TABLE kernel_outbox ADD COLUMN woke_at INTEGER;
CREATE INDEX kernel_outbox_held ON kernel_outbox (held_host) WHERE held_host IS NOT NULL;
"#,
    // Where each fact and each receipt came from (ADR 0190): a `Source`
    // as JSON. A row from before has none, and keeps none: the log is
    // never rewritten.
    r#"
ALTER TABLE kernel_events ADD COLUMN source TEXT;
ALTER TABLE kernel_receipts ADD COLUMN source TEXT;
"#,
];

/// Applies the steps of `ledger` that this database has not seen, each in
/// its own transaction. A database that has seen more steps than this engine
/// knows was written by a newer engine and is not opened.
pub(crate) fn migrate(
    sql: &mut Connection,
    ledger: &'static str,
    steps: &[&str],
) -> Result<(), Error> {
    migrate_in(sql, ledger, steps, None).map_err(|stuck| stuck.why)
}

/// [`migrate`], with a module's tables: each step runs as the module
/// through the writer's authorizer, and the foreign keys it leaves are
/// read after it. A step that reaches past its module's tables is
/// refused, and so is a ledger with more steps than `steps`, which a newer
/// version of the module wrote. The steps before the one that failed are
/// kept, and it left nothing.
pub(super) fn migrate_in(
    sql: &mut Connection,
    ledger: &'static str,
    steps: &[&str],
    module: Option<(&Authorizer, &Tables)>,
) -> Result<(), Off> {
    let stuck = |step| {
        move |why| Off {
            module: ledger,
            step,
            why,
        }
    };
    let done = seen(sql, ledger, steps.len(), module.is_some()).map_err(stuck(None))?;
    if done == steps.len() {
        return Ok(());
    }
    // Each step's commit writes with no beat: it beats once that is done.
    beat::along(sql, |sql| {
        for (step, script) in (1_i64..).zip(steps.iter()).skip(done) {
            apply(sql, ledger, step, script, module).map_err(stuck(Some(step)))?;
            beat::beat();
        }
        Ok(())
    })
    .map_err(stuck(None))?
}

/// How many steps of `ledger` this database has seen, of the `known` this
/// engine has; refused when it has seen more.
pub(super) fn seen(
    sql: &Connection,
    ledger: &str,
    known: usize,
    module: bool,
) -> Result<usize, Error> {
    sql.execute_batch(
        "CREATE TABLE IF NOT EXISTS kernel_migrations (
            ledger TEXT NOT NULL,
            step INTEGER NOT NULL,
            at INTEGER NOT NULL,
            PRIMARY KEY (ledger, step)
        )",
    )?;
    let done = steps(sql, ledger)?;
    if done <= known {
        return Ok(done);
    }
    Err(Refusal::conflict(if module {
        format!(
            "Its data here was written by a newer {ledger} ({done} steps of its tables, this one knows {known})."
        )
    } else {
        format!(
            "This Project was opened by a newer Banda ({ledger} has {done} steps, this one knows {known})."
        )
    })
    .into())
}

/// How many steps of `ledger` the database on `sql` has seen.
pub(crate) fn steps(sql: &Connection, ledger: &str) -> Result<usize, Error> {
    let done: i64 = sql.query_row(
        "SELECT COUNT(*) FROM kernel_migrations WHERE ledger = ?1",
        params![ledger],
        |row| row.get(0),
    )?;
    Ok(usize::try_from(done).unwrap_or(usize::MAX))
}

/// Tries a module's steps on a database of its own, in memory, as a
/// Project's store runs them ([`ready`]): why they do not come up to date,
/// in the words a Project it is turned off in says. Nothing is kept, and
/// its tables are empty: a step that fails only over rows a Project holds
/// passes here. Whoever takes an App from outside the build tries its
/// steps so before it is installed.
pub fn try_steps(module: &'static str, steps: &[&str]) -> Result<(), String> {
    // Its steps come beside, as they are tried: the authorizer reads only
    // whose tables are whose.
    let tables = Tables {
        module,
        legacy: &[],
        was: &[],
        migrations: &[],
    };
    let tried = || -> Result<(), Off> {
        let unopened = |why| Off {
            module,
            step: None,
            why,
        };
        let mut sql = Connection::open_in_memory().map_err(|e| unopened(e.into()))?;
        let authorizer = ready(&mut sql, &[tables]).map_err(unopened)?;
        migrate_in(&mut sql, module, steps, Some((&authorizer, &tables)))
    };
    tried().map_err(|off| off.words())
}

/// Makes `writer` ready for its modules' steps, as every store's is: its
/// pragmas, the authorizer by `modules`' tables, and the kernel's own
/// tables up to date.
pub(super) fn ready(writer: &mut Connection, modules: &[Tables]) -> Result<Arc<Authorizer>, Error> {
    writer.execute_batch(
        "PRAGMA journal_mode = WAL;
         PRAGMA synchronous = NORMAL;
         PRAGMA foreign_keys = ON;
         PRAGMA busy_timeout = 5000;
         PRAGMA trusted_schema = OFF;",
    )?;
    let authorizer = Authorizer::install(writer, modules)?;
    migrate(writer, KERNEL, KERNEL_MIGRATIONS)?;
    Ok(authorizer)
}

/// Brings a module's tables up to date on the writer: why it is turned
/// off, when they do not come.
pub(super) fn bring_up(
    writer: &mut Connection,
    authorizer: &Authorizer,
    tables: &Tables,
) -> Option<Off> {
    let of = Some((authorizer, tables));
    let off = migrate_in(writer, tables.kept(), tables.migrations, of).err()?;
    // The ledger goes by the name kept at rest; who is turned off, by its
    // name now.
    Some(Off {
        module: tables.module,
        ..off
    })
}

/// Runs one step of `ledger` and writes it in the ledger, in one
/// transaction.
fn apply(
    sql: &mut Connection,
    ledger: &str,
    step: i64,
    script: &str,
    module: Option<(&Authorizer, &Tables)>,
) -> Result<(), Error> {
    let tx = sql.transaction()?;
    match module {
        None => tx.execute_batch(script)?,
        Some((authorizer, tables)) => {
            {
                // As the module by its name now, which the authorizer
                // knows it by; its ledger goes by the name kept at rest.
                let _as = authorizer.migrate(&tx, tables.module);
                tx.execute_batch(script)?;
            }
            tables.parents_are_its_own(&tx)?;
        }
    }
    tx.execute(
        "INSERT INTO kernel_migrations (ledger, step, at) VALUES (?1, ?2, ?3)",
        params![ledger, step, now_ms()],
    )?;
    tx.commit()?;
    Ok(())
}
