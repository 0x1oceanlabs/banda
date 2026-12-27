//! A Person's own marks of a Task (#3425), as `agents_views` keeps them:
//! the reads of one Task's or Person's, and what an Arc wrote them since
//! the turn they saw ([`unread`]). Their one writer is `crate::marks`
//! (`only_marks_writes_a_persons_marks`); the list's queries join the
//! row to the Task's through [`marks_at`], and a Task's rows go with it
//! as it moves or is deleted.

use super::latest::{latest_first, never_ran};
use super::{column, json, maybe_column};
use crate::model::{Archived, Later, ThreadId, TurnId};
use banda_kernel::{Error, PersonId};
use rusqlite::{Connection, OptionalExtension, Row, params};
use std::collections::HashMap;

/// `person`'s latest Later of the Thread, asleep or woken (ADR 0074).
pub fn later(sql: &Connection, thread: ThreadId, person: PersonId) -> Result<Option<Later>, Error> {
    Ok(marks(sql, thread, person)?.0)
}

/// Every Person's Later of the Thread, each with whose it is: what wakes
/// a Later walks them all (#3425).
pub fn laters(sql: &Connection, thread: ThreadId) -> Result<Vec<(PersonId, Later)>, Error> {
    let mut statement = sql.prepare_cached(
        "SELECT person, later FROM agents_views
         WHERE thread = ?1 AND later IS NOT NULL ORDER BY rowid",
    )?;
    let rows = statement.query_map(params![thread], |row| Ok((row.get(0)?, column(row, 1)?)))?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// Every Person's Later of any Thread that is yet to send a failed turn
/// again.
pub fn every_resume(sql: &Connection) -> Result<Vec<(ThreadId, PersonId, Later)>, Error> {
    let mut statement = sql.prepare(
        "SELECT thread, person, later FROM agents_views
         WHERE json_extract(later, '$.resume') IS NOT NULL
           AND json_extract(later, '$.woke') IS NULL",
    )?;
    let rows = statement.query_map([], |row| Ok((row.get(0)?, row.get(1)?, column(row, 2)?)))?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// The latest ended turn of the Thread `person` saw (ADR 0096).
pub fn seen(sql: &Connection, thread: ThreadId, person: PersonId) -> Result<Option<TurnId>, Error> {
    Ok(marks(sql, thread, person)?.1)
}

/// Whether `person`, or with none any Person, took a mark off the
/// Thread by hand: what a window kept of it before is theirs no longer
/// (#853), and an archive, everyone's, no one's (#3425).
pub fn cleared(
    sql: &Connection,
    thread: ThreadId,
    person: Option<PersonId>,
) -> Result<bool, Error> {
    let mark = "SELECT EXISTS (SELECT 1 FROM agents_views
                WHERE thread = ?1 AND (?2 IS NULL OR person = ?2) AND cleared_at IS NOT NULL)";
    Ok(sql.query_row(mark, params![thread, person], |row| row.get(0))?)
}

/// When `person` archived the Thread for themselves alone (#3425).
pub fn hidden(
    sql: &Connection,
    thread: ThreadId,
    person: PersonId,
) -> Result<Option<Archived>, Error> {
    Ok(marks(sql, thread, person)?.3)
}

/// A Person's marks of a Thread as a list says them: their Later, the
/// turn they saw, since when they pinned it, and their own archive.
pub type Marks = (Option<Later>, Option<TurnId>, Option<i64>, Option<Archived>);

/// [`Marks`] as a row holds them from its column `at`: `later`, `seen`,
/// `pinned`, `hidden`.
pub(super) fn marks_at(row: &Row<'_>, at: usize) -> rusqlite::Result<Marks> {
    Ok((
        maybe_column(row, at)?,
        row.get(at + 1)?,
        row.get(at + 2)?,
        maybe_column(row, at + 3)?,
    ))
}

/// `person`'s marks of the Thread ([`Marks`]), none where they have none.
fn marks(sql: &Connection, thread: ThreadId, person: PersonId) -> Result<Marks, Error> {
    let read = sql
        .prepare_cached(
            "SELECT later, seen, pinned, hidden FROM agents_views WHERE thread = ?1 AND person = ?2",
        )?
        .query_row(params![thread, person], |row| marks_at(row, 0))
        .optional()?;
    Ok(read.unwrap_or_default())
}

/// Each Person's marks of each of `threads` ([`Marks`]), in one query:
/// what a list with no Person calling reads (#3425).
pub fn marks_of(
    sql: &Connection,
    threads: &[ThreadId],
) -> Result<HashMap<(ThreadId, PersonId), Marks>, Error> {
    let mut read = sql.prepare_cached(
        "SELECT thread, person, later, seen, pinned, hidden FROM agents_views
         WHERE thread IN (SELECT value FROM json_each(?1))",
    )?;
    let rows = read.query_map(params![json(&threads)?], |row| {
        Ok(((row.get(0)?, row.get(1)?), marks_at(row, 2)?))
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// How many messages `?1`'s own Agent wrote its Person in the turns
/// after the one `?2` saw, in the order `seen` moves by ([`super::ended_turn`]),
/// or in its latest turn that began if none is seen (ADR 0187, decision 8).
/// A turn another Task asked writes there, not to the Person, and what a
/// silent one said on its way is of its work: none of either counts.
pub(super) fn unread_query() -> String {
    let (first, unran, its) = (latest_first(), never_ran("agents_turns"), never_ran("t"));
    format!(
        "SELECT COUNT(*) FROM agents_threads a
    LEFT JOIN agents_views v ON v.thread = a.id AND v.person = ?2
    JOIN agents_turns t ON t.thread = a.id
    JOIN agents_items i ON i.turn = t.id
    WHERE a.id = ?1 AND t.opener <> 'asked' AND NOT t.silent
      AND CASE WHEN v.seen IS NULL
          THEN t.id = (SELECT id FROM agents_turns WHERE thread = ?1
              AND state NOT IN ('queued', 'withdrawn') AND opener <> 'asked' AND NOT silent
              ORDER BY {first} LIMIT 1)
          ELSE (NOT {its}, t.rowid) > (SELECT NOT {unran}, rowid FROM agents_turns WHERE id = v.seen)
      END
      AND i.sub IS NULL
      AND json_extract(i.author, '$.kind') = 'agent'
      AND json_extract(i.author, '$.id') = a.agent
      AND json_extract(i.body, '$.kind') = 'message'"
    )
}

/// Of an Arc, the messages `person` has not read ([`unread_query`]).
pub fn unread(sql: &Connection, arc: ThreadId, person: PersonId) -> Result<u32, Error> {
    Ok(sql
        .prepare_cached(&unread_query())?
        .query_row(params![arc, person], |row| row.get(0))?)
}
