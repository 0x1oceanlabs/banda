//! The rows of the context `crate::points` (#4096): which pointers of
//! another machine's Tasks point at a Question of this Project's,
//! `agents_pointer_watches`, each told once as its Question moves.

use crate::elsewhere::Place;
use crate::model::{ItemId, ThreadId};
use banda_kernel::Error;
use rusqlite::{Connection, params};

/// Keeps that `entry`, a pointer of the Task `at`, points at the Question
/// `item` of this Project's Task `thread`.
pub fn keep_pointer(
    sql: &Connection,
    item: ItemId,
    thread: ThreadId,
    at: Place,
    entry: ItemId,
) -> Result<(), Error> {
    sql.execute(
        "INSERT OR IGNORE INTO agents_pointer_watches (item, thread, project, pointer, entry)
         VALUES (?1, ?2, ?3, ?4, ?5)",
        params![item, thread, at.project, at.thread, entry],
    )?;
    Ok(())
}

/// The pointers at Question `item`, each with the Task that asks it and
/// the Task it is of, which are kept no longer.
pub fn take_pointers(
    sql: &Connection,
    item: ItemId,
) -> Result<Vec<(ThreadId, Place, ItemId)>, Error> {
    let mut statement = sql.prepare_cached(
        "DELETE FROM agents_pointer_watches WHERE item = ?1
         RETURNING thread, project, pointer, entry",
    )?;
    let pointers = statement.query_map(params![item], |row| {
        let at = Place {
            project: row.get(1)?,
            thread: row.get(2)?,
        };
        Ok((row.get(0)?, at, row.get(3)?))
    })?;
    Ok(pointers.collect::<Result<_, _>>()?)
}
