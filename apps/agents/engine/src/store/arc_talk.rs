//! Whether a Task carries an Arc's conversation (#3418): it was an Arc's
//! Task, or was forked from or opened beside one that does. The store
//! keeps it on the Task's row (`arc_talk`), set as it is made so and
//! never cleared: a fork keeps it with its source deleted or moved, a
//! side chat as it is detached, and an Arc turned back what it was told.
//! A move carries it with the row. An Arc's memory stays home, and a copy
//! of it is the same memory: no other Project's Arc reads such a Task
//! (`entries::for_arc`), nor is woken for it (`wakes::picked`).

use crate::model::ThreadId;
use banda_kernel::Error;
use rusqlite::{Connection, OptionalExtension, params};

/// Whether `thread` carries an Arc's conversation: an Arc's Task does by
/// its kind still, whatever its row says.
pub(crate) fn carries(sql: &Connection, thread: ThreadId) -> Result<bool, Error> {
    let carries = "SELECT arc_talk OR kind = 'arc' FROM agents_threads WHERE id = ?1";
    let carries = sql.query_row(carries, params![thread], |row| row.get(0));
    Ok(carries.optional()?.unwrap_or(false))
}

/// Makes `thread` carry an Arc's conversation if `from`, its source as a
/// fork or a side chat, does.
pub(crate) fn take(sql: &Connection, thread: ThreadId, from: ThreadId) -> Result<(), Error> {
    sql.execute(
        "UPDATE agents_threads SET arc_talk = arc_talk
             OR (SELECT arc_talk OR kind = 'arc' FROM agents_threads WHERE id = ?2)
         WHERE id = ?1",
        params![thread, from],
    )?;
    Ok(())
}

/// Marks `thread`, made an Arc, and the forks and side chats it has from
/// before, and theirs.
pub(super) fn mark(sql: &Connection, thread: ThreadId) -> Result<(), Error> {
    sql.execute(
        "WITH RECURSIVE talk(id) AS (
             SELECT ?1
             UNION SELECT t.id FROM agents_threads t JOIN talk
                 ON t.forked_from = talk.id OR t.side_of = talk.id
         )
         UPDATE agents_threads SET arc_talk = 1 WHERE id IN (SELECT id FROM talk)",
        params![thread],
    )?;
    Ok(())
}
