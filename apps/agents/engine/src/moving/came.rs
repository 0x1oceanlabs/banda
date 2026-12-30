//! How a Task came here by a move, kept a day, and one from another Project
//! of this machine while the Task is here: for the move's last words,
//! which name it by the move alone, and to give its copy back where it
//! stayed where it was (ADR 0116, decision 4; #3938). A row of the store,
//! written as the Task lands, so the store orders a landing and a
//! give-back: the copy of a move given back first never lands.

use super::rows::Came;
use crate::model::ThreadId;
use crate::store;
use banda_kernel::{Error, ModuleProject, Refusal, Tx};
use rusqlite::{Connection, OptionalExtension, params};
use uuid::Uuid;

/// How long a landing from another machine is kept, in ms.
const KEPT: i64 = super::BACK_WITHIN.as_millis() as i64;

/// Lets go of what is kept no more, as a Project opens.
pub async fn opened(project: &ModuleProject) -> Result<(), Error> {
    project.write(|tx| expire(tx)).await
}

/// Lets go of what is kept no more. That a Task came from another Project
/// of this machine is kept while it is here: where the move was cut short
/// before the Task left there, only this says that it landed.
fn expire(tx: &Tx<'_>) -> Result<(), Error> {
    let before = tx.now() - KEPT;
    let past = "DELETE FROM agents_landed WHERE at < ?1 AND (came IS NOT NULL
        OR thread IS NULL OR thread NOT IN (SELECT id FROM agents_threads))";
    (tx.sql()).execute(past, params![before])?;
    Ok(())
}

/// A give-back can beat the landing to this machine. Check before
/// installing files, then once more in the transaction that keeps it.
pub fn may_land(sql: &Connection, id: Uuid) -> Result<(), Error> {
    let given_back = sql.query_row(
        "SELECT EXISTS (SELECT 1 FROM agents_landed WHERE id = ?1 AND thread IS NULL)",
        params![id.to_string()],
        |row| row.get::<_, bool>(0),
    )?;
    if given_back {
        return Err(Refusal::conflict("The Task stayed where it was.").into());
    }
    Ok(())
}

/// Keeps that `thread` lands as move `id`, as `came`; with none, from
/// another Project of this machine, it is given back no more. How it came
/// by an earlier move goes: that one's give-back, come late, is not its. One
/// that landed so already, as a move taken up again, landed then.
pub fn keep(tx: &mut Tx<'_>, id: Uuid, thread: ThreadId, came: Option<&Came>) -> Result<(), Error> {
    may_land(tx.sql(), id)?;
    let (sql, now, id) = (tx.sql(), tx.now(), id.to_string());
    expire(tx)?;
    let before = "SELECT at FROM agents_landed WHERE id = ?1 AND thread = ?2";
    let before = sql.query_row(before, params![id, thread], |row| row.get(0));
    let at = before.optional()?.unwrap_or(now);
    sql.execute(
        "DELETE FROM agents_landed WHERE thread = ?1",
        params![thread],
    )?;
    sql.execute(
        "INSERT INTO agents_landed (id, thread, came, at) VALUES (?1, ?2, ?3, ?4)",
        params![id, thread, came.map(store::json).transpose()?, at],
    )?;
    Ok(())
}

/// The Thread move `id` brought here, while that is kept.
pub fn of(sql: &Connection, id: Uuid) -> Result<Option<ThreadId>, Error> {
    let found = sql.query_row(
        "SELECT thread FROM agents_landed WHERE id = ?1 AND thread IS NOT NULL",
        params![id.to_string()],
        |row| row.get(0),
    );
    Ok(found.optional()?)
}

/// As [`of`], what gives its copy back.
pub fn kept(sql: &Connection, id: Uuid) -> Result<Option<Came>, Error> {
    let found = sql.query_row(
        "SELECT came FROM agents_landed WHERE id = ?1 AND came IS NOT NULL",
        params![id.to_string()],
        |row| store::column(row, 0),
    );
    Ok(found.optional()?)
}

/// The Thread to give back as move `id` is; with none here, that move
/// lands no more.
pub fn give_back(tx: &mut Tx<'_>, id: Uuid) -> Result<Option<ThreadId>, Error> {
    let found = of(tx.sql(), id)?;
    if found.is_none() {
        tx.sql().execute(
            "INSERT OR IGNORE INTO agents_landed (id, at) VALUES (?1, ?2)",
            params![id.to_string(), tx.now()],
        )?;
    }
    Ok(found)
}
