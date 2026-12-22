//! The link from a side chat to its Task and the turn it knows (ADR 0209).

use super::questions::{OPEN_QUESTION, open_word};
use super::{ITEM, json, read_item};
use crate::handoff::SideHistory;
use crate::model::{Body, ItemId, QuestionState, SideDraft, ThreadId, TurnId};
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

/// At Send and again at delivery, only a waiting Harness Question or
/// one asked through Banda's `ask` in this very Task can be quoted.
fn open_card(sql: &Connection, task: ThreadId, question: ItemId) -> Result<Option<Body>, Error> {
    if let Some((owner, item)) = super::item(sql, question)?
        && owner == task
        && let Body::Question {
            state: QuestionState::Open,
            app,
            ..
        } = &item.body
        && (app.is_none() || app.as_deref() == Some(crate::own_asks::APP))
    {
        return Ok(Some(item.body));
    }
    Ok(None)
}

/// Check that this is a side chat and keep the selected Question, if
/// any, on this message. Return the card for the caller to check the
/// field. Another window may be discussing a different Question.
pub(crate) fn discuss(
    sql: &Connection,
    side: ThreadId,
    message: ItemId,
    question: Option<ItemId>,
) -> Result<Option<Body>, Error> {
    let why = "Choose an open Question in this Task, or reopen Side chat without one.";
    let task = of(sql, side)?.ok_or_else(|| Refusal::invalid("Open a side chat first."))?;
    let Some(question) = question else {
        // A draft message needs only the Task.
        return Ok(None);
    };
    let card = open_card(sql, task, question)?.ok_or_else(|| Refusal::invalid(why))?;
    sql.execute(
        "UPDATE agents_items SET side_question = ?2 WHERE id = ?1",
        params![message, question],
    )?;
    Ok(Some(card))
}

/// Read the selected card at the time the message goes. A closed
/// Question, its answer and the contents of its fields stay there.
pub(crate) fn discussed(
    sql: &Connection,
    task: ThreadId,
    side: ThreadId,
    message: ItemId,
) -> Result<(Option<Body>, Option<SideDraft>), Error> {
    // Only the Person discusses a Question. An incoming request may
    // return this prompt's reply to a different Task. Notices and a
    // retry of another Agent's message are not the Person's words either.
    let Some(Body::Message { draft, .. }) = super::person_message(sql, message)? else {
        return Ok((None, None));
    };
    let question: Option<ItemId> = sql.query_row(
        "SELECT side_question FROM agents_items WHERE id = ?1 AND thread = ?2",
        params![message, side],
        |row| row.get(0),
    )?;
    // A closed card is never replaced by another. A request to draft
    // a message to the Task has no card either.
    let card = match question {
        Some(id) => open_card(sql, task, id)?,
        None if draft.is_some() => None,
        None => waiting_card(sql, task, side)?,
    };
    Ok((card, draft))
}

fn waiting_card(sql: &Connection, task: ThreadId, side: ThreadId) -> Result<Option<Body>, Error> {
    // A plain /side can explain a single waiting Harness Question
    // (including a lane's). Do not guess between cards or give a tab
    // from an earlier turn news of a later one.
    if latest(sql, task, super::latest_ended(sql, task)?)? != Some(side) {
        return Ok(None);
    }
    let mut read = sql.prepare_cached(&format!(
        "{ITEM} WHERE thread = ?1 AND {OPEN_QUESTION}
         AND json_extract(body, '$.app') IS NULL LIMIT 2"
    ))?;
    let mut rows = read.query_map(params![task, open_word()?], read_item)?;
    let first = rows.next().transpose()?;
    if rows.next().transpose()?.is_some() {
        return Ok(None);
    }
    Ok(first.map(|item| item.body))
}

/// The source of a side chat, before or after a snapshot was needed.
pub(crate) enum Source {
    Through(ThreadId, TurnId),
    Saved(SideHistory),
}

pub(crate) fn source(sql: &Connection, side: ThreadId) -> Result<Option<Source>, Error> {
    let source = sql
        .query_row(
            "SELECT side_of, side_at, side_history FROM agents_threads
             WHERE id = ?1 AND side_of IS NOT NULL",
            params![side],
            |row| Ok((row.get(0)?, row.get(1)?, row.get::<_, Option<String>>(2)?)),
        )
        .optional()?;
    match source {
        None => Ok(None),
        Some((_, _, Some(text))) => Ok(Some(Source::Saved(serde_json::from_str(&text)?))),
        Some((task, Some(at), None)) => Ok(Some(Source::Through(task, at))),
        // Before the Task's first reply only the side chat has entries.
        // On rewind the surviving ones still belong in the new session.
        Some((_, None, None)) => Ok(Some(Source::Saved(SideHistory::of(&[])))),
    }
}

/// Keep a bounded selection before the original entries disappear.
pub(crate) fn keep(sql: &Connection, side: ThreadId, history: &SideHistory) -> Result<(), Error> {
    sql.execute(
        "UPDATE agents_threads SET side_history = ?2 WHERE id = ?1",
        params![side, json(history)?],
    )?;
    Ok(())
}

/// The side chats whose source a rewind of `task` to `turn` would remove.
pub(crate) fn losing(
    sql: &Connection,
    task: ThreadId,
    turn: TurnId,
) -> Result<Vec<(ThreadId, TurnId)>, Error> {
    let mut statement = sql.prepare(&format!(
        "SELECT id, side_at FROM agents_threads WHERE side_of = ?1
           AND side_history IS NULL AND side_at IN ({})",
        super::LATER
    ))?;
    let sides = statement.query_map(params![task, turn], |row| Ok((row.get(0)?, row.get(1)?)))?;
    Ok(sides.collect::<rusqlite::Result<_>>()?)
}

/// The side chats of `task`, the first made first.
pub(crate) fn beside(sql: &Connection, task: ThreadId) -> Result<Vec<ThreadId>, Error> {
    let mut read = sql.prepare_cached(
        "SELECT id FROM agents_threads WHERE side_of = ?1 ORDER BY created_at, id",
    )?;
    let sides = read.query_map(params![task], |row| row.get(0))?;
    Ok(sides.collect::<rusqlite::Result<_>>()?)
}

/// Whether the Task's session still holds this turn, and the Harness
/// it ran on if known. Older copies made by Fork have none.
pub(crate) fn retained(
    sql: &Connection,
    task: ThreadId,
    turn: TurnId,
) -> Result<(bool, Option<String>), Error> {
    Ok(sql.query_row(
        "SELECT forgotten = 0, harness FROM agents_turns WHERE thread = ?1 AND id = ?2",
        params![task, turn],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )?)
}

/// The latest side chat that knows this turn of the Task, or none yet
/// while its first turn runs. SQL `IS` also matches that NULL snapshot.
pub(crate) fn latest(
    sql: &Connection,
    task: ThreadId,
    turn: Option<TurnId>,
) -> Result<Option<ThreadId>, Error> {
    Ok(sql
        .query_row(
            "SELECT id FROM agents_threads WHERE side_of = ?1 AND side_at IS ?2
             ORDER BY created_at DESC, id DESC LIMIT 1",
            params![task, turn],
            |row| row.get(0),
        )
        .optional()?)
}

/// Before the first reply there is no cutoff to distinguish a new start
/// from the old one. Once rewound, tie that empty snapshot to the removed
/// turn. It can never match again or supply entries from the new start.
pub(crate) fn rewound(sql: &Connection, task: ThreadId, removed: TurnId) -> Result<(), Error> {
    sql.execute(
        "UPDATE agents_threads SET side_at = ?2 WHERE side_of = ?1 AND side_at IS NULL",
        params![task, removed],
    )?;
    Ok(())
}

/// Marks a new Thread as a side chat.
pub(crate) fn link(
    sql: &Connection,
    made: ThreadId,
    task: ThreadId,
    turn: Option<TurnId>,
) -> Result<(), Error> {
    sql.execute(
        "UPDATE agents_threads SET side_of = ?2, side_at = ?3 WHERE id = ?1",
        params![made, task, turn],
    )?;
    Ok(())
}
