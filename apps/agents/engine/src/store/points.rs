//! The rows of the context `crate::points` (#4096): which pointers of
//! Arcs, and of another machine's Tasks, point at a Question of this
//! Project's, `agents_pointer_watches`. Each is told once as its Question
//! moves, and an Arc's, past its answer, as the turn that takes it ends
//! (#4673).

use crate::elsewhere::Place;
use crate::model::{ItemId, TurnState};
use crate::points::PointerWatch;
use crate::store::Turn;
use banda_kernel::Error;
use rusqlite::{Connection, Row, params};

/// Keeps that a pointer points at a Question of this Project.
pub fn keep_pointer(sql: &Connection, watch: &PointerWatch) -> Result<(), Error> {
    let PointerWatch {
        task,
        item,
        at,
        entry,
        follows,
    } = watch;
    sql.execute(
        "INSERT OR IGNORE INTO agents_pointer_watches
         (item, thread, project, pointer, entry, follows) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![item, task, at.project, at.thread, entry, follows],
    )?;
    Ok(())
}

/// The pointers at Question `item`, which moved, not told so yet. Kept no
/// longer, but (as the answer is written) an Arc's where a turn that waits or runs takes the answer:
/// by the message that is the answer, which stays the same as its Person
/// edits it, sends it now, or it waits again.
pub fn take_pointers(sql: &Connection, item: ItemId) -> Result<Vec<PointerWatch>, Error> {
    let mut statement = sql.prepare_cached(
        "SELECT project, pointer, thread, entry, follows FROM agents_pointer_watches
         WHERE item = ?1 AND answer IS NULL",
    )?;
    let pointers = statement.query_map(params![item], |row| {
        Ok(PointerWatch {
            task: row.get(2)?,
            item,
            at: place(row)?,
            entry: row.get(3)?,
            follows: row.get(4)?,
        })
    })?;
    let pointers: Vec<PointerWatch> = pointers.collect::<Result<_, _>>()?;
    if pointers.is_empty() {
        return Ok(pointers);
    }
    let [queued, running] = [TurnState::Queued, TurnState::Running].map(super::word);
    sql.prepare_cached(
        "UPDATE agents_pointer_watches SET answer = (
             SELECT t.message FROM agents_turns t JOIN agents_items i ON i.id = t.message
             WHERE t.thread = agents_pointer_watches.thread AND t.state IN (?2, ?3)
             AND json_extract(i.body, '$.question') = ?1)
         WHERE item = ?1 AND answer IS NULL AND follows",
    )?
    .execute(params![item, queued, running])?;
    sql.prepare_cached("DELETE FROM agents_pointer_watches WHERE item = ?1 AND answer IS NULL")?
        .execute(params![item])?;
    Ok(pointers)
}

/// The Arcs that follow an answer `turn` took, which opened it or was sent
/// into it: each once, and kept no longer. By the index of those answered.
pub fn take_followers(sql: &Connection, turn: &Turn) -> Result<Vec<Place>, Error> {
    let mut statement = sql.prepare_cached(
        "DELETE FROM agents_pointer_watches WHERE thread = ?1 AND answer IS NOT NULL AND EXISTS (
             SELECT 1 FROM agents_items i WHERE i.id = answer AND (i.id = ?2 OR i.turn = ?3))
         RETURNING project, pointer",
    )?;
    let found = statement.query_map(params![turn.thread, turn.message, turn.id], place)?;
    Ok(found.collect::<Result<_, _>>()?)
}

/// The Task of a pointer's row, which begins with it.
fn place(row: &Row<'_>) -> rusqlite::Result<Place> {
    Ok(Place {
        project: row.get(0)?,
        thread: row.get(1)?,
    })
}
