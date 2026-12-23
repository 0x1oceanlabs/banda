//! The Questions a Task's Agent, its lanes and the Apps asked: those that
//! wait for an answer, those an App asked, and the plan its Person did not
//! approve.

use super::lanes::LANES_THREAD;
use super::{ASKED_BY, ITEM, Turn, json, read_item};
use crate::model::{
    Asking, Body, CrewId, Item, ItemId, QuestionState, SubagentId, ThreadId, TurnId,
};
use banda_kernel::{Error, Participant};
use rusqlite::{Connection, OptionalExtension, params};

/// An item that is a Question still waiting for an answer, with `?2`
/// bound to [`open_word`].
pub(super) const OPEN_QUESTION: &str =
    "json_extract(body, '$.kind') = 'question' AND json_extract(body, '$.state') = ?2";

pub(super) fn open_word() -> Result<String, Error> {
    Ok(json(&QuestionState::Open)?.trim_matches('"').to_owned())
}

/// The Agent's own Questions of a turn that still wait for an answer. A
/// lane's, which has its launch turn, closes as the lane ends, not with
/// the turn (ADR 0103, decision 8); an App's waits past the turn it was
/// asked in (`asks.rs`).
pub fn open_questions(sql: &Connection, turn: TurnId) -> Result<Vec<Item>, Error> {
    let mut statement = sql.prepare(&format!(
        "{ITEM} WHERE turn = ?1 AND {OPEN_QUESTION} AND json_extract(body, '$.sub') IS NULL
         AND json_extract(body, '$.app') IS NULL
         ORDER BY rowid"
    ))?;
    let rows = statement.query_map(params![turn, open_word()?], read_item)?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// Whether the last thing `turn`'s own Agent did in it was to ask for its
/// plan, and its Person did not approve it: answered with a choice that
/// does not allow, as Claude Code's "No, keep planning" (#4744). An Agent
/// that went on after that answer did more.
pub fn plan_declined(sql: &Connection, turn: &Turn) -> Result<bool, Error> {
    let last = sql
        .prepare_cached(&format!(
            "{ITEM} WHERE turn = ?1 AND author = ?2 AND sub IS NULL
             AND json_extract(body, '$.sub') IS NULL AND json_extract(body, '$.app') IS NULL
             ORDER BY rowid DESC LIMIT 1"
        ))?
        .query_row(
            params![turn.id, json(&Participant::Agent(turn.agent))?],
            read_item,
        )
        .optional()?;
    Ok(match last.map(|item| item.body) {
        Some(Body::Question {
            plan: Some(_),
            answer: Some(answer),
            choices,
            ..
        }) => choices.iter().any(|c| c.id == answer && !c.allows),
        _ => false,
    })
}

/// The Questions lane `sub` asked that still wait for an answer.
pub fn lane_questions(sql: &Connection, sub: SubagentId) -> Result<Vec<Item>, Error> {
    let mut statement = sql.prepare(&format!(
        "{ITEM} WHERE thread = ({LANES_THREAD}) AND {ASKED_BY} AND {OPEN_QUESTION} ORDER BY rowid"
    ))?;
    let rows = statement.query_map(params![sub, open_word()?], read_item)?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// A Question that waits, with the sub-agent or the Crew that asked it.
pub type AskingRow = (Asking, (Option<SubagentId>, Option<CrewId>));

/// The Thread's Questions that still wait for an answer, the first asked
/// first, each with the sub-agent or the Crew that asked it: who asks, in
/// words, is `listing`'s.
pub fn asking_rows(sql: &Connection, thread: ThreadId) -> Result<Vec<AskingRow>, Error> {
    let mut statement = sql.prepare(&format!(
        "SELECT id, json_extract(body, '$.title'),
                CASE WHEN json_extract(body, '$.form') IS NULL
                      AND json_extract(body, '$.plan') IS NULL
                     THEN json_extract(body, '$.choices') END,
                json_extract(body, '$.sub'), json_extract(body, '$.crew'),
                json_extract(body, '$.held'), at, json_extract(body, '$.app')
         FROM agents_items
         WHERE thread = ?1 AND {OPEN_QUESTION} ORDER BY rowid"
    ))?;
    let rows = statement.query_map(params![thread, open_word()?], |row| {
        let choices = row
            .get::<_, Option<String>>(2)?
            .and_then(|said| serde_json::from_str(&said).ok())
            .unwrap_or_default();
        let question = Asking {
            item: row.get(0)?,
            asked: Some(row.get(6)?),
            title: row.get::<_, Option<String>>(1)?.unwrap_or_default(),
            choices,
            asker: None,
            held: row.get(5)?,
            // The rule's own test is `own_asks::asked_with_ask`; a store
            // names its constant and calls no rule.
            ask: row.get::<_, Option<String>>(7)?.as_deref() == Some(crate::own_asks::APP),
        };
        let whose = (row.get::<_, Option<SubagentId>>(3)?, row.get(4)?);
        Ok((question, whose))
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// Whether the Thread's Agent waits for its Person to answer a Question.
/// One that asks for a held message (`agents_held`) is Banda's, not its
/// Agent's.
pub fn asks(sql: &Connection, thread: ThreadId) -> Result<bool, Error> {
    Ok(sql.query_row(
        &format!(
            "SELECT EXISTS (SELECT 1 FROM agents_items
             WHERE thread = ?1 AND {OPEN_QUESTION}
               AND NOT EXISTS (SELECT 1 FROM agents_held WHERE item = agents_items.id)
             LIMIT 1)"
        ),
        params![thread, open_word()?],
        |row| row.get(0),
    )?)
}

/// The Questions `?1` asked, the latest `?2` first, on `?3` if it is
/// bound, only those answered and by when if `?4`, those after `?5` in
/// that order if it is bound; see [`asked_by`]. It names the kind in the
/// words of the index of questions, which it scans so, and finds a
/// source's copy by that index too.
pub(super) const ASKED_BY_APP: &str = "SELECT i.id, i.turn, i.author, i.at, i.body, i.thread, t.title \
     FROM agents_items i JOIN agents_threads t ON t.id = i.thread \
     WHERE json_extract(i.body, '$.kind') = 'question' \
     AND json_extract(i.body, '$.app') = ?1 \
     AND (?3 IS NULL OR json_extract(i.body, '$.on') = ?3 COLLATE NOCASE) \
     AND (NOT ?4 OR json_extract(i.body, '$.state') = 'answered') \
     AND (?5 IS NULL OR \
          (CASE WHEN ?4 THEN COALESCE(json_extract(i.body, '$.answered_at'), i.at) ELSE 0 END, \
           i.at, i.id) < \
          (SELECT CASE WHEN ?4 THEN COALESCE(json_extract(b.body, '$.answered_at'), b.at) \
                  ELSE 0 END, b.at, b.id FROM agents_items b WHERE b.id = ?5)) \
     AND NOT (t.forked_from IS NOT NULL \
          AND COALESCE(json_extract(i.body, '$.answered_at'), 0) <= t.created_at \
          AND EXISTS (SELECT 1 FROM agents_items s WHERE s.thread = t.forked_from \
               AND json_extract(s.body, '$.kind') = 'question' AND s.at = i.at \
               AND json_extract(s.body, '$.title') = json_extract(i.body, '$.title'))) \
     ORDER BY CASE WHEN ?4 THEN COALESCE(json_extract(i.body, '$.answered_at'), i.at) END DESC, \
          i.at DESC, i.id DESC LIMIT ?2";

/// The latest `most` Questions `app` asked in this Project's Tasks, the
/// latest first, each with its Task and that Task's title; with `on`,
/// those that decide it, its case aside, as a forge's page reads alike in
/// any (`decisions::subject`); `answered`, only those answered, the
/// latest answered first; with `before`, those the same order puts after
/// that Question, none lost or read twice where two came at one time. A
/// fork's copy of one is left out while its source holds the same
/// Question, asked at the same time, and the fork answered none of it
/// after it was made.
pub fn asked_by(
    sql: &Connection,
    app: &str,
    on: Option<&str>,
    answered: bool,
    before: Option<ItemId>,
    most: u32,
) -> Result<Vec<(ThreadId, String, Item)>, Error> {
    let mut asked = sql.prepare(ASKED_BY_APP)?;
    let rows = asked.query_map(params![app, most, on, answered, before], |row| {
        Ok((row.get(5)?, row.get(6)?, read_item(row)?))
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}
