//! How far each Task's log went as what a removed member had here ended
//! (`starters/gone.rs`): what of theirs is up to there is from before, but a
//! message they changed since.

use super::turns::{TURN, Turn, read_turn};
use crate::model::{ItemId, ThreadId, TurnId};
use banda_kernel::{Error, Participant, PersonId};
use rusqlite::{Connection, params};

/// Keeps, for `person`, how far each Task's log goes now, but of those `kept`,
/// where nothing of theirs ended: nothing in them is from before.
pub fn keep_before<'a>(
    sql: &Connection,
    person: PersonId,
    kept: impl IntoIterator<Item = &'a ThreadId>,
) -> Result<(), Error> {
    sql.execute(
        "INSERT OR REPLACE INTO agents_before (thread, person, item, turn)
         SELECT id, ?1,
             (SELECT ifnull(max(rowid), 0) FROM agents_items WHERE thread = threads.id),
             (SELECT ifnull(max(rowid), 0) FROM agents_turns WHERE thread = threads.id)
         FROM agents_threads AS threads",
        params![person],
    )?;
    // What they changed until now is from before by now.
    sql.execute("DELETE FROM agents_anew WHERE person = ?1", params![person])?;
    for thread in kept {
        sql.execute(
            "DELETE FROM agents_before WHERE thread = ?1 AND person = ?2",
            params![thread, person],
        )?;
    }
    Ok(())
}

/// Has a rewound `thread` say no more than it has: the next rows may take the
/// numbers of those that went, and are not from before.
pub(super) fn rewound(sql: &Connection, thread: ThreadId) -> Result<(), Error> {
    sql.execute(
        "UPDATE agents_before SET
             item = min(item, (SELECT ifnull(max(rowid), 0) FROM agents_items WHERE thread = ?1)),
             turn = min(turn, (SELECT ifnull(max(rowid), 0) FROM agents_turns WHERE thread = ?1))
         WHERE thread = ?1",
        params![thread],
    )?;
    Ok(())
}

/// Keeps that the message `item` was changed since: it is new for `person`.
pub fn keep_anew(sql: &Connection, item: ItemId, person: PersonId) -> Result<(), Error> {
    if wrote_before(sql, item, person)? {
        sql.execute(
            "INSERT INTO agents_anew (item, person, thread)
             SELECT id, ?2, thread FROM agents_items WHERE id = ?1",
            params![item, person],
        )?;
    }
    Ok(())
}

/// Whether something of `thread` is from before for `person`: nothing is for
/// the owner, by a name of theirs that was a member's too.
pub fn marked(sql: &Connection, thread: ThreadId, person: PersonId) -> Result<bool, Error> {
    let marked = "SELECT EXISTS (SELECT 1 FROM agents_before WHERE thread = ?1 AND person = ?2
         AND NOT EXISTS (SELECT 1 FROM agents_owner_names WHERE person = ?2))";
    let mut marked = sql.prepare_cached(marked)?;
    Ok(marked.query_row(params![thread, person], |row| row.get(0))?)
}

/// Whether the message `item` was in its Task as what `person` had here from
/// before a removal ended, and they did not change it since.
pub fn wrote_before(sql: &Connection, item: ItemId, person: PersonId) -> Result<bool, Error> {
    let before = "SELECT EXISTS (SELECT 1 FROM agents_items AS its
         JOIN agents_before AS b ON b.thread = its.thread AND b.person = ?2
         WHERE its.id = ?1 AND its.rowid <= b.item AND NOT EXISTS
             (SELECT 1 FROM agents_anew WHERE item = its.id AND person = ?2))";
    Ok(sql.query_row(before, params![item, person], |row| row.get(0))?)
}

/// As [`wrote_before`], of `turn`: whether it waited, ran or had ended then.
pub fn began_before(sql: &Connection, turn: TurnId, person: PersonId) -> Result<bool, Error> {
    let before = "SELECT EXISTS (SELECT 1 FROM agents_turns AS its
         JOIN agents_before AS b ON b.thread = its.thread AND b.person = ?2
         WHERE its.id = ?1 AND its.rowid <= b.turn AND NOT EXISTS
             (SELECT 1 FROM agents_anew WHERE item = its.message AND person = ?2))";
    Ok(sql.query_row(before, params![turn, person], |row| row.get(0))?)
}

/// Whether a message that `is`, by its author, joined a turn of `thread`, as it
/// ran, since what `person` had here from before a removal ended: it has a new
/// place as it joins.
pub fn joined_since(
    sql: &Connection,
    thread: ThreadId,
    person: PersonId,
    is: impl Fn(ItemId, Participant) -> Result<bool, Error>,
) -> Result<bool, Error> {
    let joined = "SELECT its.id, its.author
         FROM agents_items AS its INDEXED BY agents_items_by_writer
         JOIN agents_before AS b ON b.thread = its.thread AND b.person = ?2
         JOIN agents_turns AS ran ON ran.id = its.turn AND ran.started_at IS NOT NULL
         WHERE its.thread = ?1 AND its.rowid > b.item
           AND json_extract(its.body, '$.kind') = 'message'";
    let mut joined = sql.prepare_cached(joined)?;
    let mut joined = joined.query(params![thread, person])?;
    while let Some(row) = joined.next()? {
        // One this build cannot read names no one it knows.
        let author = serde_json::from_str(&row.get::<_, String>(1)?);
        if let Ok(author) = author
            && is(row.get(0)?, author)?
        {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Whether a turn that `is` began in `thread` since what `person` had here
/// from before a removal ended, or is of a message they changed since. The
/// last is asked first.
pub fn begun_since(
    sql: &Connection,
    thread: ThreadId,
    person: PersonId,
    is: impl Fn(&Turn) -> Result<bool, Error>,
) -> Result<bool, Error> {
    let since = format!(
        "{TURN} WHERE thread = ?1 AND started_at IS NOT NULL AND (message IN
             (SELECT item FROM agents_anew WHERE thread = ?1 AND person = ?2)
             OR rowid > (SELECT turn FROM agents_before WHERE thread = ?1 AND person = ?2))
         ORDER BY rowid DESC"
    );
    let mut since = sql.prepare_cached(&since)?;
    for turn in since.query_map(params![thread, person], read_turn)? {
        if is(&turn?)? {
            return Ok(true);
        }
    }
    Ok(false)
}
