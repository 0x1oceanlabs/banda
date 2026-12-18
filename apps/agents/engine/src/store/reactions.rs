//! What a Task's Agent has read of its Person's reactions (#4146): the
//! reactions on its messages, and when it last read them, kept on the
//! Task's row.

use super::column;
use crate::model::{Body, ThreadId};
use banda_kernel::{Error, Participant};
use rusqlite::{Connection, params};

/// Each reaction a Person set on a message of `thread`: when, which, and
/// the message's words.
pub fn reacted(sql: &Connection, thread: ThreadId) -> Result<Vec<(i64, String, String)>, Error> {
    let mut read = sql.prepare(
        "SELECT body FROM agents_items
         WHERE thread = ?1 AND json_extract(body, '$.reactions') IS NOT NULL",
    )?;
    let bodies = read
        .query_map(params![thread], |row| column::<Body>(row, 0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let mut all = Vec::new();
    for body in bodies {
        let Body::Message {
            text, reactions, ..
        } = body
        else {
            continue;
        };
        for one in reactions {
            if matches!(one.by, Participant::Person(_)) {
                all.push((one.at, one.emoji, text.clone()));
            }
        }
    }
    Ok(all)
}

/// When `thread`'s Agent last read its Person's reactions, if it has.
pub fn reactions_read(sql: &Connection, thread: ThreadId) -> Result<Option<i64>, Error> {
    Ok(sql.query_row(
        "SELECT reactions_read FROM agents_threads WHERE id = ?1",
        params![thread],
        |row| row.get(0),
    )?)
}

/// `thread`'s Agent read its Person's reactions `at`.
pub fn set_reactions_read(sql: &Connection, thread: ThreadId, at: i64) -> Result<(), Error> {
    sql.execute(
        "UPDATE agents_threads SET reactions_read = ?2 WHERE id = ?1",
        params![thread, at],
    )?;
    Ok(())
}
