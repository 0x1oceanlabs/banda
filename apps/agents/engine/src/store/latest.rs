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
    newest(sql, thread, "")
}

/// The latest of them a list tells of: one that ended silent (#5390) left
/// nothing to tell, so the turn before it stands as it did. Where all were,
/// the latest.
pub fn latest_told(sql: &Connection, thread: ThreadId) -> Result<Option<LatestTurn>, Error> {
    match newest(sql, thread, SPOKE)? {
        None => last_begun(sql, thread),
        told => Ok(told),
    }
}

/// Leaves out the turns that ended silent, as SQL.
pub(super) const SPOKE: &str = "AND NOT silent";

/// The latest turn of `thread` that began, of those `among` leaves.
fn newest(sql: &Connection, thread: ThreadId, among: &str) -> Result<Option<LatestTurn>, Error> {
    // In two steps, so each reads the index's last few rows: the list asks
    // it of every Task.
    let newest = |and: &str| {
        format!(
            "(SELECT id FROM agents_turns WHERE thread = ?1 AND state NOT IN (?2, ?3) {among} {and}
              ORDER BY rowid DESC LIMIT 1)"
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
/// into ([`set_calls_from`]). What a silent turn started tells of none.
pub fn outlasted(sql: &Connection, thread: ThreadId, turn: TurnId) -> Result<Option<i64>, Error> {
    let silent = "COALESCE((SELECT silent FROM agents_turns WHERE id = turn), 0)";
    let latest = format!(
        "SELECT MAX(at) FROM (
             SELECT ended_at AS at FROM agents_subagents
                 WHERE thread = ?1 AND parent IS NULL AND NOT {silent}
             UNION ALL SELECT ended_at FROM agents_crews WHERE thread = ?1 AND NOT {silent}
             UNION ALL SELECT calls_from FROM agents_turns WHERE id = ?2)"
    );
    Ok(sql.query_row(&latest, params![thread, turn], |row| row.get(0))?)
}

/// Whether the end of `before` was out of its Person's sight as `turn`, the
/// next, waited or ran: it went into a wait and called no one since, or
/// `turn` waited already as it ended.
pub fn hidden_by(sql: &Connection, before: TurnId, turn: TurnId) -> Result<bool, Error> {
    Ok(sql.query_row(
        "SELECT (b.into_wait IS 1 AND b.calls_from IS NULL)
             OR t.created_at <= MAX(COALESCE(b.ended_at, 0), COALESCE(b.calls_from, 0))
         FROM agents_turns b, agents_turns t WHERE b.id = ?1 AND t.id = ?2",
        params![before, turn],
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
/// one did, of those `among` leaves.
pub(super) fn of_latest_ended<T>(
    sql: &Connection,
    thread: ThreadId,
    among: &str,
    column: &str,
    read: impl FnOnce(&Row<'_>) -> rusqlite::Result<T>,
) -> Result<Option<T>, Error> {
    let [queued, running, withdrawn] = unended();
    Ok(sql
        .query_row(
            &format!(
                "SELECT {column} FROM agents_turns
                 WHERE thread = ?1 AND state NOT IN (?2, ?3, ?4) {among}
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
    of_latest_ended(sql, thread, "", "id", |row| row.get(0))
}

/// Whether the turn of `thread` before `turn`, past the silent ones, went
/// wrong: the first after it says that the work goes on.
pub fn follows_failure(sql: &Connection, thread: ThreadId, turn: TurnId) -> Result<bool, Error> {
    let failed = "state IN ('failed', 'interrupted')";
    before(sql, (thread, turn), failed, SPOKE)
}

/// Whether the last of Banda's news that `thread` was told before `turn` was
/// stopped by a usage limit (#5609), and no turn went on with it: any other
/// since then took its place.
pub fn follows_limit(sql: &Connection, thread: ThreadId, turn: TurnId) -> Result<bool, Error> {
    let limit = "json_extract(failure, '$.class') IS 'usage_limit'";
    before(sql, (thread, turn), limit, "AND opener = 'told'")
}

/// What the SQL `asks` of the turn that began before `turn` of `thread`, of
/// those `among` leaves: no where none did.
fn before(
    sql: &Connection,
    (thread, turn): (ThreadId, TurnId),
    asks: &str,
    among: &str,
) -> Result<bool, Error> {
    Ok(sql.query_row(
        &format!(
            "SELECT COALESCE((SELECT {asks} FROM agents_turns
                 WHERE thread = ?1 AND started_at IS NOT NULL {among}
                     AND rowid < (SELECT rowid FROM agents_turns WHERE id = ?2)
                 ORDER BY rowid DESC LIMIT 1), 0)"
        ),
        params![thread, turn],
        |row| row.get(0),
    )?)
}
