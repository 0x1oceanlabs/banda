//! A Thread's latest turn that began, and when the Thread came to rest
//! after it, as `agents_turns` and its lanes' tables keep it.

use super::turns::unended;
use super::{word, word_of};
use crate::model::{LatestTurn, ThreadId, TurnId, TurnState};
use banda_kernel::Error;
use rusqlite::{Connection, OptionalExtension, Row, params};

/// Whether a row of `agents_turns`, named `turn` in the query, was stopped
/// as it waited, as SQL: it never ran, and stands before every turn that
/// did, so it is its Thread's latest only where none did.
pub(super) fn never_ran(turn: &str) -> String {
    format!("({turn}.state = 'stopped' AND {turn}.started_at IS NULL)")
}

/// The order of `agents_turns`' rows the latest is the first in, as SQL.
pub(super) fn latest_first() -> String {
    format!("{}, rowid DESC", never_ran("agents_turns"))
}

/// The Thread's latest turn that began, and where it stands: one that
/// waits, or that a Person took back, never did ([`never_ran`]). Whether it
/// went into a wait, and what its Task rested after, the list says
/// (`threads`).
pub fn last_begun(sql: &Connection, thread: ThreadId) -> Result<Option<LatestTurn>, Error> {
    // In two steps, so each reads the index's last few rows: the list asks
    // it of every Task.
    let newest = |and: &str| {
        format!(
            "(SELECT id FROM agents_turns WHERE thread = ?1 AND state NOT IN (?2, ?3) {and}
              ORDER BY created_at DESC, id DESC LIMIT 1)"
        )
    };
    let ran = newest(&format!("AND NOT {}", never_ran("agents_turns")));
    sql.query_row(
        &format!(
            "SELECT id, state, COALESCE(started_at, created_at), reason, note, failure, ended_at
             FROM agents_turns WHERE id = COALESCE({ran}, {})",
            newest("")
        ),
        params![thread, word(TurnState::Queued), word(TurnState::Withdrawn)],
        |row| {
            Ok(LatestTurn {
                turn: row.get(0)?,
                state: word_of(row, 1)?,
                began: row.get(2)?,
                rested: row.get(6)?,
                reason: row.get(3)?,
                note: row.get(4)?,
                failure: row
                    .get::<_, Option<String>>(5)?
                    .and_then(|said| serde_json::from_str(&said).ok()),
                into_wait: false,
                quiet: false,
            })
        },
    )
    .optional()
    .map_err(Error::from)
}

/// When the last of what may outlast `turn`, `thread`'s latest, ended: a
/// direct sub-agent or a Crew of the Thread, and the wait that turn went
/// into ([`set_calls_from`]).
pub fn outlasted(sql: &Connection, thread: ThreadId, turn: TurnId) -> Result<Option<i64>, Error> {
    Ok(sql.query_row(
        "SELECT MAX(at) FROM (
             SELECT ended_at AS at FROM agents_subagents WHERE thread = ?1 AND parent IS NULL
             UNION ALL SELECT ended_at FROM agents_crews WHERE thread = ?1
             UNION ALL SELECT calls_from FROM agents_turns WHERE id = ?2)",
        params![thread, turn],
        |row| row.get(0),
    )?)
}

/// Keeps that the end of `turn` calls its Person from `at` on, as the wait
/// it went into ended.
pub fn set_calls_from(sql: &Connection, turn: TurnId, at: i64) -> Result<(), Error> {
    sql.execute(
        "UPDATE agents_turns SET calls_from = ?2 WHERE id = ?1",
        params![turn, at],
    )?;
    Ok(())
}

/// Where `turn` stands among `thread`'s turns, if it is one of them and
/// it ended: what a Person's seen may name (ADR 0096, decision 2). In the
/// order the latest is found by: one stopped as it waited is before any
/// that ran ([`never_ran`]).
pub fn ended_turn(
    sql: &Connection,
    thread: ThreadId,
    turn: TurnId,
) -> Result<Option<(bool, i64)>, Error> {
    let [queued, running, withdrawn] = unended();
    Ok(sql
        .query_row(
            &format!(
                "SELECT NOT {}, rowid FROM agents_turns
                 WHERE id = ?2 AND thread = ?1 AND state NOT IN (?3, ?4, ?5)",
                never_ran("agents_turns")
            ),
            params![thread, turn, queued, running, withdrawn],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?)
}

/// What `read` makes of `column` of the Thread's latest turn that ended, if
/// one did. One query, so what the list says that turn changed and what a
/// Person's seen names are always the same turn.
pub(super) fn of_latest_ended<T>(
    sql: &Connection,
    thread: ThreadId,
    column: &str,
    read: impl FnOnce(&Row<'_>) -> rusqlite::Result<T>,
) -> Result<Option<T>, Error> {
    let [queued, running, withdrawn] = unended();
    Ok(sql
        .query_row(
            &format!(
                "SELECT {column} FROM agents_turns WHERE thread = ?1 AND state NOT IN (?2, ?3, ?4)
                 ORDER BY {} LIMIT 1",
                latest_first()
            ),
            params![thread, queued, running, withdrawn],
            read,
        )
        .optional()?)
}

/// The Thread's latest turn that ended, if one did.
pub fn latest_ended(sql: &Connection, thread: ThreadId) -> Result<Option<TurnId>, Error> {
    of_latest_ended(sql, thread, "id", |row| row.get(0))
}
