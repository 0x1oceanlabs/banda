//! The rows of the context `crate::elsewhere` (ADR 0166): who of another
//! Project wrote a turn's message, `agents_askers`, which its answer goes
//! back to; the answers that came, `agents_answers`; what this Project
//! says of a message from one not trusted, `agents_inbound`; and which
//! Tasks of other Projects wait for a turn of one of this Project's to
//! end, `agents_watchers` (decision 5).

use super::{column, json, word};
use crate::elsewhere::{Asker, Inbound, Place, RemoteWatch};
use crate::model::{ItemId, Opener, ThreadId, TurnId, TurnState};
use banda_kernel::{Error, ProjectId};
use rusqlite::{Connection, OptionalExtension, params};

/// Keeps who of another Project wrote `turn`'s message (ADR 0166).
pub fn keep_asker(sql: &Connection, turn: TurnId, asker: &Asker) -> Result<(), Error> {
    sql.execute(
        "INSERT OR REPLACE INTO agents_askers (turn, asker, answers) VALUES (?1, ?2, ?3)",
        params![turn, json(asker)?, asker.answers],
    )?;
    Ok(())
}

/// Who of another Project wrote `turn`'s message, if one did.
pub fn asker_of_turn(sql: &Connection, turn: TurnId) -> Result<Option<Asker>, Error> {
    Ok(sql
        .query_row(
            "SELECT asker FROM agents_askers WHERE turn = ?1",
            params![turn],
            |row| column(row, 0),
        )
        .optional()?)
}

/// Who of another Project wrote the message `item` of `thread`, if one did.
pub fn asker_of_item(
    sql: &Connection,
    thread: ThreadId,
    item: ItemId,
) -> Result<Option<Asker>, Error> {
    Ok(sql
        .query_row(
            "SELECT a.asker FROM agents_turns t JOIN agents_askers a ON a.turn = t.id
             WHERE t.thread = ?1 AND t.message = ?2 LIMIT 1",
            params![thread, item],
            |row| column(row, 0),
        )
        .optional()?)
}

/// Those of other Projects whose asked turns of `thread` go on.
pub fn askers_waiting_on(sql: &Connection, thread: ThreadId) -> Result<Vec<Asker>, Error> {
    let mut statement = sql.prepare_cached(
        "SELECT a.asker FROM agents_askers a JOIN agents_turns t ON t.id = a.turn
         WHERE t.thread = ?1 AND t.opener NOT IN (?2, ?3) AND t.state IN (?4, ?5)",
    )?;
    let ongoing = [TurnState::Queued, TurnState::Running].map(word);
    let [answered, tell] = Opener::NO_REPLY.map(word);
    let rows = statement.query_map(
        params![thread, answered, tell, ongoing[0], ongoing[1]],
        |row| column(row, 0),
    )?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// Register a watch, or replace it with a newer request from that
/// Project in its current store. An older engine asks without a number.
/// What it was told of last goes with its series: restored from a file,
/// that Project may know none of it. Says whether this request set it.
pub fn keep_watcher(
    sql: &Connection,
    thread: ThreadId,
    watcher: Place,
    watch: Option<RemoteWatch>,
) -> Result<bool, Error> {
    if let Some(watch) = watch
        && !super::waits::accept_series(sql, thread, watcher.project, watch.series)?
    {
        return Ok(false);
    }
    let set = sql.execute(
        "INSERT INTO agents_watchers (thread, project, watcher, watch, series, numbered)
         VALUES (?1, ?2, ?3, ?4, ?5, ?4 IS NOT NULL)
         ON CONFLICT (thread, project, watcher)
         DO UPDATE SET watch = COALESCE(excluded.watch, watch),
                       series = COALESCE(excluded.series, series),
                       told = CASE WHEN excluded.series != series THEN NULL ELSE told END,
                       active = 1, numbered = excluded.numbered
         WHERE watch IS NULL OR excluded.watch > watch
             OR (excluded.watch IS NOT NULL AND excluded.series IS NOT series)
             OR (excluded.watch IS NULL AND active = 0)",
        params![
            thread,
            watcher.project,
            watcher.thread,
            watch.map(|w| w.number),
            watch.map(|w| w.series)
        ],
    )?;
    Ok(set > 0)
}

/// The last turn of `thread` that `watcher`, which watches it, was told of.
pub fn watcher_told(
    sql: &Connection,
    thread: ThreadId,
    watcher: Place,
) -> Result<Option<TurnId>, Error> {
    let told = "SELECT told FROM agents_watchers
                WHERE thread = ?1 AND project = ?2 AND watcher = ?3";
    let params = params![thread, watcher.project, watcher.thread];
    let told = sql.query_row(told, params, |row| row.get(0)).optional()?;
    Ok(told.flatten())
}

/// Take just `watcher`'s watch of `thread`, for the end of `turn`, as
/// [`take_watchers`] takes each. An Arc told of that turn with no watch
/// is kept as told too: one of its own that comes late tells it no more.
pub fn take_watcher(
    sql: &Connection,
    thread: ThreadId,
    watcher: Place,
    turn: TurnId,
) -> Result<(), Error> {
    sql.execute(
        "INSERT INTO agents_watchers (thread, project, watcher, active, told)
         VALUES (?1, ?2, ?3, 0, ?4)
         ON CONFLICT (thread, project, watcher) DO UPDATE SET active = 0, told = excluded.told",
        params![thread, watcher.project, watcher.thread, turn],
    )?;
    Ok(())
}

/// Take each active watch once, for the end of `turn`, or, with none, as
/// the Task leaves. Keep its number until the Task leaves,
/// so a late registration cannot bring a watch back after the turn.
pub fn take_watchers(
    sql: &Connection,
    thread: ThreadId,
    turn: Option<TurnId>,
) -> Result<Vec<(Place, Option<RemoteWatch>)>, Error> {
    let mut statement = sql.prepare_cached(
        "UPDATE agents_watchers SET active = 0, told = COALESCE(?2, told)
         WHERE thread = ?1 AND active = 1
         RETURNING project, watcher, CASE WHEN numbered THEN watch END, series",
    )?;
    let places = statement.query_map(params![thread, turn], |row| {
        let place = Place {
            project: row.get(0)?,
            thread: row.get(1)?,
        };
        let watch = match row.get(2)? {
            Some(number) => Some(RemoteWatch {
                number,
                series: row.get(3)?,
            }),
            None => None,
        };
        Ok((place, watch))
    })?;
    Ok(places.collect::<Result<_, _>>()?)
}

/// Whether a Task of this Project or of another waits for a turn of
/// `thread` to end.
pub fn is_waited_on(sql: &Connection, thread: ThreadId) -> Result<bool, Error> {
    let here = super::waiting(sql, crate::waits::TASK, &thread.to_string())?;
    let elsewhere = "SELECT EXISTS(SELECT 1 FROM agents_watchers WHERE thread = ?1 AND active = 1)";
    Ok(!here.is_empty() || sql.query_row(elsewhere, params![thread], |row| row.get(0))?)
}

/// No other Project hears of a turn of this one any more: none waits for
/// one to end, no pointer, of this Project's Arcs neither, hears its
/// Questions move, and one of them that asked for a turn, which ended
/// without an answer or has not ended, is no longer answered, as if it had
/// told and not asked. Who wrote its message stays known.
pub fn answers_nobody(sql: &Connection) -> Result<(), Error> {
    sql.execute("DELETE FROM agents_watchers", [])?;
    sql.execute(
        "DELETE FROM agents_watch_series WHERE thread IS NOT NULL",
        [],
    )?;
    sql.execute("DELETE FROM agents_pointer_watches", [])?;
    let [answered, tell] = Opener::NO_REPLY.map(word);
    sql.execute(
        "UPDATE agents_turns SET opener = ?1 WHERE state != ?2 AND opener != ?3
           AND id IN (SELECT turn FROM agents_askers)",
        params![tell, word(TurnState::Done), answered],
    )?;
    Ok(())
}

/// Keeps that the answer of `turn`, a turn of another Project, came for
/// `thread`, one held or not let in too. Whether it came now first.
pub fn keep_answer(sql: &Connection, turn: TurnId, thread: ThreadId) -> Result<bool, Error> {
    let kept = sql.execute(
        "INSERT OR IGNORE INTO agents_answers (turn, thread) VALUES (?1, ?2)",
        params![turn, thread],
    )?;
    Ok(kept == 1)
}

/// What this Project says of a message from `project`, one its Person
/// has not trusted, or of every such Project with none; if it says.
pub fn inbound(sql: &Connection, project: Option<ProjectId>) -> Result<Option<Inbound>, Error> {
    Ok(sql
        .query_row(
            "SELECT says FROM agents_inbound WHERE project = ?1",
            params![inbound_of(project)],
            |row| column(row, 0),
        )
        .optional()?)
}

/// The row of `agents_inbound` that speaks of `project`, or of every
/// Project not trusted with none.
fn inbound_of(project: Option<ProjectId>) -> String {
    project
        .map(|project| project.to_string())
        .unwrap_or_default()
}

/// Keeps what this Project `says` of a message from `project`, or of
/// every Project not trusted with none; nothing said forgets it.
pub fn set_inbound(
    sql: &Connection,
    project: Option<ProjectId>,
    says: Option<Inbound>,
) -> Result<(), Error> {
    let project = inbound_of(project);
    match says {
        Some(says) => sql.execute(
            "INSERT INTO agents_inbound (project, says) VALUES (?1, ?2)
             ON CONFLICT (project) DO UPDATE SET says = excluded.says",
            params![project, json(&says)?],
        )?,
        None => sql.execute(
            "DELETE FROM agents_inbound WHERE project = ?1",
            params![project],
        )?,
    };
    Ok(())
}

/// What this Project says of each Project it says something of.
pub fn inbounds(sql: &Connection) -> Result<Vec<(ProjectId, Inbound)>, Error> {
    let mut statement = sql.prepare_cached(
        "SELECT project, says FROM agents_inbound WHERE project != '' ORDER BY project",
    )?;
    let said = statement.query_map([], |row| Ok((row.get(0)?, column(row, 1)?)))?;
    Ok(said.collect::<Result<_, _>>()?)
}
