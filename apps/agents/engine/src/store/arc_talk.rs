//! Whether a Task carries an Arc's conversation (#3418): it was an Arc's
//! Task, or was forked from or opened beside one that does. The store
//! keeps it on the Task's row (`arc_talk`: 2 for a Task that is or was an
//! Arc, 1 for a copy, a fork or a side chat), set as it is made so and
//! never cleared: a fork keeps it with its source deleted or moved, a
//! side chat as it is detached, and an Arc turned back what it was told.
//! A move carries it with the row. An Arc's memory stays home, and a copy
//! of it is the same memory: no Agent of another Project reads such a
//! Task (`entries::for_arc`) or finds its messages (`search::for_arc`),
//! waits on it for its reply (`elsewhere::watched`,
//! `elsewhere::carry_end`), is shown its Questions (`points::pointed`,
//! `pointer_watch`), or the card of a copy (`agents.cards`: the Arc's own
//! stays, to be sent to, with only what finds it,
//! `Cards::only_to_find`), and no other Project's Arc is woken for it
//! (`wakes::to_arcs`, `wakes::at_turn`).

use crate::model::{ListedThread, ThreadId};
use crate::waits::{ELSEWHERE, TASK};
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

/// Makes of `threads` what another Project's Agent is shown: without the
/// copies of an Arc's conversation ([`COPY`]), and with none of them named
/// as another's parent, nor by its title in what another waits on. A Task
/// that is or was an Arc stays, to be found and sent to, as [`ACROSS`]
/// says. Answers the Project's Tasks of that kind, whose cards say only
/// what finds them (`Cards::only_to_find`).
pub(crate) fn as_across(
    sql: &Connection,
    threads: &mut Vec<ListedThread>,
) -> Result<HashSet<ThreadId>, Error> {
    let mut carry = sql.prepare(&format!(
        "SELECT id, {COPY} FROM agents_threads WHERE {CARRIES}"
    ))?;
    let carry = carry.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?;
    let (mut copies, mut arcs) = (HashSet::new(), HashSet::new());
    for one in carry {
        let (task, copy): (ThreadId, bool) = one?;
        if copy { &mut copies } else { &mut arcs }.insert(task);
    }
    threads.retain(|task| !copies.contains(&task.thread.id));
    for task in threads {
        task.parent = task.parent.filter(|parent| !copies.contains(parent));
        for on in &mut task.waits {
            // As it is to that Agent: a Task of a Project not its own.
            if on.source == TASK && on.subject.parse().is_ok_and(|on| copies.contains(&on)) {
                on.label = ELSEWHERE.to_owned();
            }
        }
    }
    Ok(arcs)
}

/// Whether `thread` is a copy of an Arc's conversation ([`COPY`]).
pub(crate) fn copy(sql: &Connection, thread: ThreadId) -> Result<bool, Error> {
    row_is(sql, thread, COPY)
}

/// Whether `thread` carries an Arc's conversation: an Arc's Task does by
/// its kind still, whatever its row says.
pub(crate) fn carries(sql: &Connection, thread: ThreadId) -> Result<bool, Error> {
    row_is(sql, thread, CARRIES)
}

/// Whether `thread`'s row is as `which`, in SQL, says; one gone is not.
fn row_is(sql: &Connection, thread: ThreadId, which: &str) -> Result<bool, Error> {
    let asked = format!("SELECT {which} FROM agents_threads WHERE id = ?1");
    let is = sql.query_row(&asked, params![thread], |row| row.get(0));
    Ok(is.optional()?.unwrap_or(false))
}

/// Makes `thread` carry an Arc's conversation if `from`, its source as a
/// fork or a side chat, does.
pub(crate) fn take(sql: &Connection, thread: ThreadId, from: ThreadId) -> Result<(), Error> {
    sql.execute(
        &format!(
            "UPDATE agents_threads SET arc_talk = max(arc_talk,
                 coalesce((SELECT {CARRIES} FROM agents_threads WHERE id = ?2), 0))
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
