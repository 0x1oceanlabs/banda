//! Whether a Task carries an Arc's conversation (#3418): it was an Arc's
//! Task, or was forked from or opened beside one that does. The store
//! keeps it on the Task's row (`arc_talk`: 2 for a Task that is or was an
//! Arc, 1 for a copy, a fork or a side chat), set as it is made so and
//! never cleared: a fork keeps it with its source deleted or moved, a
//! side chat as it is detached, and an Arc turned back what it was told.
//! A move carries it with the row. An Arc's memory stays home, and a copy
//! of it is the same memory: no Agent of another Project reads such a
//! Task (`entries::for_arc`), waits on it for its reply (`elsewhere::watched`,
//! `elsewhere::carry_end`), is shown its Questions (`points::pointed`,
//! `pointer_watch`), or the card of a copy (`agents.cards`: the Arc's own
//! stays, to be sent to), and no other Project's Arc is woken for it
//! (`wakes::picked`, `wakes::at_turn`).

use crate::model::{ListedThread, ThreadId};
use banda_kernel::{Error, Refusal};
use rusqlite::{Connection, OptionalExtension, params};
use std::collections::HashSet;

/// Whether a row of `agents_threads` carries an Arc's conversation, in
/// SQL: an Arc's Task does by its kind still, whatever its mark says.
pub(crate) const CARRIES: &str = "(arc_talk OR kind = 'arc')";

/// Whether a row is a copy of an Arc's conversation, in SQL: a fork or a
/// side chat, not a Task that is or was an Arc. Its card and ID go to no
/// other Project, where the Arc's own go.
pub(crate) const COPY: &str = "(arc_talk = 1 AND kind != 'arc')";

/// What an Agent of another Project is told of such a Task, whatever it
/// asked: the same words each time.
pub(crate) const ACROSS: &str = "An Arc's Task, or one forked from it or beside it, is not read \
                                 from another Project: ask it with `send`.";

/// Refuses `thread` to an Agent of another Project where it carries an
/// Arc's conversation.
pub(crate) fn not_across(sql: &Connection, thread: ThreadId) -> Result<(), Error> {
    match carries(sql, thread)? {
        true => Err(Refusal::forbidden(ACROSS).into()),
        false => Ok(()),
    }
}

/// Leaves out of `threads` the copies of an Arc's conversation ([`COPY`]),
/// and the parent each other names among them. A Task that is or was an
/// Arc keeps its card: that is how another Project's Agent finds it to
/// `send` to it, as [`ACROSS`] says.
pub(crate) fn leave_out(sql: &Connection, threads: &mut Vec<ListedThread>) -> Result<(), Error> {
    let mut carried = sql.prepare(&format!("SELECT id FROM agents_threads WHERE {COPY}"))?;
    let carried = (carried.query_map([], |row| row.get::<_, ThreadId>(0))?)
        .collect::<Result<HashSet<_>, _>>()?;
    threads.retain(|task| !carried.contains(&task.thread.id));
    for task in threads {
        task.parent = task.parent.filter(|parent| !carried.contains(parent));
    }
    Ok(())
}

/// Whether `thread` is a copy of an Arc's conversation ([`COPY`]).
pub(crate) fn copy(sql: &Connection, thread: ThreadId) -> Result<bool, Error> {
    let copy = format!("SELECT {COPY} FROM agents_threads WHERE id = ?1");
    let copy = sql.query_row(&copy, params![thread], |row| row.get(0));
    Ok(copy.optional()?.unwrap_or(false))
}

/// Whether `thread` carries an Arc's conversation: an Arc's Task does by
/// its kind still, whatever its row says.
pub(crate) fn carries(sql: &Connection, thread: ThreadId) -> Result<bool, Error> {
    let carries = format!("SELECT {CARRIES} FROM agents_threads WHERE id = ?1");
    let carries = sql.query_row(&carries, params![thread], |row| row.get(0));
    Ok(carries.optional()?.unwrap_or(false))
}

/// Makes `thread` carry an Arc's conversation if `from`, its source as a
/// fork or a side chat, does.
pub(crate) fn take(sql: &Connection, thread: ThreadId, from: ThreadId) -> Result<(), Error> {
    sql.execute(
        &format!(
            "UPDATE agents_threads SET arc_talk = arc_talk
                 OR (SELECT {CARRIES} FROM agents_threads WHERE id = ?2)
             WHERE id = ?1"
        ),
        params![thread, from],
    )?;
    Ok(())
}

/// Marks `thread`, made an Arc, as one (2), and the forks and side chats
/// it has from before, and theirs, as copies (1) where none was an Arc.
pub(super) fn mark(sql: &Connection, thread: ThreadId) -> Result<(), Error> {
    sql.execute(
        "WITH RECURSIVE talk(id) AS (
             SELECT ?1
             UNION SELECT t.id FROM agents_threads t JOIN talk
                 ON t.forked_from = talk.id OR t.side_of = talk.id
         )
         UPDATE agents_threads SET arc_talk = CASE WHEN id = ?1 THEN 2 ELSE max(arc_talk, 1) END
         WHERE id IN (SELECT id FROM talk)",
        params![thread],
    )?;
    Ok(())
}
