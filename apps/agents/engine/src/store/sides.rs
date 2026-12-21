//! The link from a side chat to its Task and the turn it knows (ADR 0209).

use super::{ITEM, json, read_item, unended};
use crate::handoff::SideHistory;
use crate::model::{Body, Item, ItemId, QuestionState, ThreadId, TurnId};
use banda_kernel::{Error, Refusal};
use rusqlite::{Connection, OptionalExtension, params};

/// What a side chat is called, in its tab and where it asks.
pub(crate) const TITLE: &str = "Side chat";

/// The Task `thread` is a side chat of, if it is one.
pub(crate) fn of(sql: &Connection, thread: ThreadId) -> Result<Option<ThreadId>, Error> {
    Ok(sql
        .prepare_cached("SELECT side_of FROM agents_threads WHERE id = ?1")?
        .query_row(params![thread], |row| row.get(0))
        .optional()?
        .flatten())
}

/// Keep the reference on the message itself. Another window may be
/// discussing another Question in this same tab, or a turn may wait.
pub(crate) fn discuss(
    sql: &Connection,
    side: ThreadId,
    message: ItemId,
    question: ItemId,
) -> Result<(), Error> {
    // The parent may have moved or rewound past this entry since the
    // window sent the message. Keep the Person's words without a quote.
    let Some((owner, item)) = super::item(sql, question)? else {
        return Ok(());
    };
    if of(sql, side)? == Some(owner)
        && matches!(item.body, Body::Question { app, .. } if app.as_deref() == Some(crate::own_asks::APP))
    {
        sql.execute(
            "UPDATE agents_items SET side_question = ?2 WHERE id = ?1",
            params![message, question],
        )?;
        return Ok(());
    }
    Err(Refusal::invalid("Discuss a Question of the side chat's own Task.").into())
}

/// Read the live card, never a copy or the Person's answer. A Question
/// closed while a message waited no longer goes before it.
pub(crate) fn discussed(
    sql: &Connection,
    task: ThreadId,
    message: ItemId,
) -> Result<Option<Body>, Error> {
    let question: Option<ItemId> = sql.query_row(
        "SELECT side_question FROM agents_items WHERE id = ?1",
        params![message],
        |row| row.get(0),
    )?;
    if let Some(id) = question
        && let Some((owner, item)) = super::item(sql, id)?
        && task == owner
        && matches!(
            item.body,
            Body::Question {
                state: QuestionState::Open,
                ..
            }
        )
    {
        return Ok(Some(item.body));
    }
    Ok(None)
}

/// The bounded entries of the Task for a new session. Usually a fork
/// needs no copy. Keep the selection when a fork is unavailable, or when
/// rewinding the Task would remove the original.
pub(crate) fn keep(
    sql: &Connection,
    side: ThreadId,
    task: ThreadId,
    at: TurnId,
) -> Result<(), Error> {
    let history = SideHistory::of(&through(sql, task, at)?);
    sql.execute(
        "UPDATE agents_threads SET side_history = ?2 WHERE id = ?1",
        params![side, json(&history)?],
    )?;
    Ok(())
}

/// Keep the source of a side chat that is about to disappear along with
/// the turns in `discarded`. The usual fork still uses its own session.
pub(super) fn before_rewind(
    sql: &Connection,
    task: ThreadId,
    turn: TurnId,
    discarded: &str,
) -> Result<(), Error> {
    let mut statement = sql.prepare(&format!(
        "SELECT id, side_at FROM agents_threads WHERE side_of = ?1
           AND side_history IS NULL AND side_at IN ({discarded})"
    ))?;
    let sides = statement.query_map(params![task, turn], |row| Ok((row.get(0)?, row.get(1)?)))?;
    for (side, at) in sides.collect::<rusqlite::Result<Vec<_>>>()? {
        keep(sql, side, task, at)?;
    }
    Ok(())
}

pub(crate) fn history(sql: &Connection, side: ThreadId) -> Result<Option<SideHistory>, Error> {
    let source = sql
        .query_row(
            "SELECT side_of, side_at, side_history FROM agents_threads
             WHERE id = ?1 AND side_of IS NOT NULL AND side_at IS NOT NULL",
            params![side],
            |row| Ok((row.get(0)?, row.get(1)?, row.get::<_, Option<String>>(2)?)),
        )
        .optional()?;
    match source {
        None => Ok(None),
        Some((_, _, Some(text))) => Ok(Some(serde_json::from_str(&text)?)),
        Some((task, at, None)) => Ok(Some(SideHistory::of(&through(sql, task, at)?))),
    }
}

/// Only ended turns through the recorded turn. An opening message belongs
/// to its turn by `message`, even when queued while another turn ran.
pub(crate) fn through(
    sql: &Connection,
    task: ThreadId,
    through: TurnId,
) -> Result<Vec<Item>, Error> {
    let mut statement = sql.prepare_cached(&format!(
        "WITH ended AS (
             SELECT id, message FROM agents_turns
             WHERE thread = ?1 AND state NOT IN (?3, ?4, ?5)
               AND rowid <= (SELECT rowid FROM agents_turns WHERE thread = ?1 AND id = ?2)
         )
         {ITEM} WHERE thread = ?1 AND sub IS NULL AND crew IS NULL
           AND (turn IN (SELECT id FROM ended) OR id IN (SELECT message FROM ended))
         ORDER BY rowid"
    ))?;
    let [queued, running, withdrawn] = unended();
    let rows = statement.query_map(
        params![task, through, queued, running, withdrawn],
        read_item,
    )?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// The side chats of `task`, the first made first.
pub(crate) fn beside(sql: &Connection, task: ThreadId) -> Result<Vec<ThreadId>, Error> {
    let mut read = sql.prepare_cached(
        "SELECT id FROM agents_threads WHERE side_of = ?1 ORDER BY created_at, id",
    )?;
    let sides = read.query_map(params![task], |row| row.get(0))?;
    Ok(sides.collect::<rusqlite::Result<_>>()?)
}

/// The latest side chat that knows this turn of the Task.
pub(crate) fn latest(
    sql: &Connection,
    task: ThreadId,
    turn: TurnId,
) -> Result<Option<ThreadId>, Error> {
    Ok(sql
        .query_row(
            "SELECT id FROM agents_threads WHERE side_of = ?1 AND side_at = ?2
             ORDER BY created_at DESC, id DESC LIMIT 1",
            params![task, turn],
            |row| row.get(0),
        )
        .optional()?)
}

/// Marks a fresh fork as a side chat.
pub(crate) fn link(
    sql: &Connection,
    made: ThreadId,
    task: ThreadId,
    turn: TurnId,
) -> Result<(), Error> {
    sql.execute(
        "UPDATE agents_threads SET side_of = ?2, side_at = ?3 WHERE id = ?1",
        params![made, task, turn],
    )?;
    Ok(())
}

/// Leaves the side chat as a Task of its own when its Task moves.
pub(crate) fn detach(sql: &Connection, side: ThreadId, title: &str) -> Result<(), Error> {
    sql.execute(
        "UPDATE agents_threads SET side_of = NULL, side_at = NULL, side_history = NULL, title = ?2 WHERE id = ?1",
        params![side, format!("{TITLE}: {title}")],
    )?;
    Ok(())
}
