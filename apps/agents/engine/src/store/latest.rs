//! A Thread's latest turn that began, and when the Thread came to rest
//! after it, as `agents_turns` and its lanes' tables keep it.

use super::{word, word_of};
use crate::model::{LatestTurn, ThreadId, TurnId, TurnState};
use banda_kernel::Error;
use rusqlite::{Connection, OptionalExtension, params};

/// Whether a row of `agents_turns`, named `turn` in the query, was stopped
/// as it waited, as SQL: it never ran, and stands before every turn that
/// did, so it is its Thread's latest only where none did. One from before a
/// turn's start was kept has entries if it ran.
pub(super) fn never_ran(turn: &str) -> String {
    format!(
        "({turn}.state = 'stopped' AND {turn}.started_at IS NULL AND NOT EXISTS
         (SELECT 1 FROM agents_items ran WHERE ran.turn = {turn}.id))"
    )
}

/// The Thread's latest turn that began, and where it stands: one that
/// waits, or that a Person took back, never did ([`never_ran`]). Whether it
/// went into a wait, and what its Task rested after, the list says
/// (`threads`).
pub fn last_begun(sql: &Connection, thread: ThreadId) -> Result<Option<LatestTurn>, Error> {
    sql.query_row(
        &format!(
            "SELECT id, state, COALESCE(started_at, created_at), reason, note, failure, ended_at
             FROM agents_turns
             WHERE thread = ?1 AND state NOT IN (?2, ?3)
             ORDER BY {}, created_at DESC, id DESC LIMIT 1",
            never_ran("agents_turns")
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
