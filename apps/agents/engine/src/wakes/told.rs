//! What an Arc was told already (`agents_woken`): a wake, a Task read in
//! `tasks` and the end of an answered turn keep it here, so no Arc is told
//! one thing twice.

use super::{calling, limits, mark_of, open_arc};
use crate::model::{Calls, ThreadId, ThreadList, TurnId};
use crate::{store, waits};
use banda_kernel::{AgentId, Call, Error, Tx};
use rusqlite::{Connection, params};

/// How long an Arc keeps that it was told of a Task that stands so no
/// more: a week.
const WOKEN_KEPT: i64 = 7 * waits::LASTS;

/// How long it keeps that it was told of a limit: as long as the longest
/// window lasts, a month.
const LIMIT_KEPT: i64 = 31 * waits::LASTS;

/// What an Arc is told once by, as `agents_woken` keeps it.
pub struct Once {
    pub(super) task: String,
    pub(super) cause: String,
    /// What tells this time from the one before: a turn, a limit's window.
    pub(super) mark: String,
    /// When its Task was handed on to the Arc, where that is the news too.
    pub(super) led: Option<i64>,
}

/// What an Arc is told once by of `task`: why it calls, by its turn `mark`
/// ([`mark_of`]).
pub(super) fn by_turn(task: ThreadId, cause: Calls, mark: Option<TurnId>) -> Once {
    Once {
        task: task.to_string(),
        cause: store::word(cause),
        mark: mark.map(|mark| mark.to_string()).unwrap_or_default(),
        led: None,
    }
}

/// The Arc whose Agent is `agent`, if it is one here, not in the
/// Archive: one whose reading of `tasks` is a telling ([`shown`]).
pub fn reading(sql: &Connection, agent: Option<AgentId>) -> Result<Option<ThreadId>, Error> {
    let Some(arc) = agent
        .map(|agent| store::thread_of(sql, agent))
        .transpose()?
        .flatten()
    else {
        return Ok(None);
    };
    Ok(open_arc(sql, arc)?.then_some(arc))
}

/// What a Task was told, as it moves to another Project of this machine.
pub struct Had(Vec<(String, String, String, i64)>);

/// What `task` was told here.
pub fn had(sql: &Connection, task: ThreadId) -> Result<Had, Error> {
    let mut read = sql.prepare("SELECT task, cause, mark, at FROM agents_woken WHERE arc = ?1")?;
    let rows = read.query_map(params![task], |row| {
        Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?))
    })?;
    Ok(Had(rows.collect::<rusqlite::Result<_>>()?))
}

/// Keeps that `task`, come here, was told what it `had`.
pub fn came(sql: &Connection, task: ThreadId, Had(had): Had) -> Result<(), Error> {
    let mut keep = sql.prepare(
        "INSERT OR REPLACE INTO agents_woken (arc, task, cause, mark, at)
         VALUES (?1, ?2, ?3, ?4, ?5)",
    )?;
    for (of, cause, mark, at) in had {
        keep.execute(params![task, of, cause, mark, at])?;
    }
    Ok(())
}

/// Whether `arc` hears now first that `task`'s turn `turn`, which took
/// the answer to a Question it pointed at, ended (#4673): kept as told, a
/// week as a wake is, so its news carried again tells it no more. A wake
/// for that turn's end that comes after it is the same news, and opens no
/// turn: kept as told too. One that came before, from another machine,
/// may have told it already. One that is no open Arc here hears nothing.
pub(crate) fn first_of_answer(
    tx: &mut Tx<'_>,
    arc: ThreadId,
    task: ThreadId,
    turn: TurnId,
) -> Result<bool, Error> {
    if !open_arc(tx.sql(), arc)? {
        return Ok(false);
    }
    let answered = Once {
        task: task.to_string(),
        cause: "answered".to_owned(),
        mark: turn.to_string(),
        led: None,
    };
    let first = told(tx, arc, answered)?;
    if first {
        for cause in [Calls::Done, Calls::Failed, Calls::Held] {
            told(tx, arc, by_turn(task, cause, Some(turn)))?;
        }
    }
    Ok(first)
}

/// Keeps that `arc` was told by `once`, or that it still stands so:
/// whether it was not told yet. Of a Task handed on to it since, it was not,
/// though it was told of that turn before.
pub(super) fn told(tx: &mut Tx<'_>, arc: ThreadId, once: Once) -> Result<bool, Error> {
    let Once {
        task,
        cause,
        mark,
        led,
    } = once;
    let first = keep_told(tx, arc, (&task, &cause, &mark))?;
    match led {
        Some(at) => keep_told(tx, arc, (&task, &cause, &format!("{mark} led {at}"))),
        None => Ok(first),
    }
}

/// Keeps one row of `agents_woken`, or that it still stands: whether it is
/// new.
fn keep_told(
    tx: &mut Tx<'_>,
    arc: ThreadId,
    (task, cause, mark): (&str, &str, &str),
) -> Result<bool, Error> {
    let now = tx.now();
    let stands = tx.sql().execute(
        "UPDATE agents_woken SET at = ?5
         WHERE arc = ?1 AND task = ?2 AND cause = ?3 AND mark = ?4",
        params![arc, task, cause, mark, now],
    )?;
    if stands > 0 {
        return Ok(false);
    }
    tx.sql().execute(
        "INSERT INTO agents_woken (arc, task, cause, mark, at) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![arc, task, cause, mark, now],
    )?;
    Ok(true)
}

/// Lets go what `arc` was told of and stands no more: after a week, a limit
/// after a month.
pub(super) fn forget_old(tx: &mut Tx<'_>, arc: ThreadId) -> Result<(), Error> {
    let now = tx.now();
    tx.sql().execute(
        "DELETE FROM agents_woken
         WHERE arc = ?1 AND at < CASE cause WHEN ?2 THEN ?3 ELSE ?4 END",
        params![arc, limits::LIMIT, now - LIMIT_KEPT, now - WOKEN_KEPT],
    )?;
    Ok(())
}

/// What `arc`, the Arc whose Agent read `list` (`tasks`, [`reading`]),
/// read is told it, as a wake tells it (#4583): each Task there at its
/// Person's turn, by why and the turn that calls, so a wake for it that comes
/// after opens no turn of the Arc. As a wake, only in a trusted Project.
/// A card from an engine before `turn` keeps nothing. Nor does a list read
/// for no one (`starters::Reader::NoOne`), by an Arc whose Task another
/// Person wrote in: no row there stands at a reader's turn, and what its own
/// Person's marks say is not that Agent's to act by. A wake may then open one
/// more turn for a Task it read, and no more than one (#4953). So may the
/// wake for one handed on to it since it stands so, as no row says when.
pub async fn shown(call: &Call, arc: Option<ThreadId>, list: &ThreadList) {
    let Some(arc) = arc.filter(|_| call.project().trusted()) else {
        return;
    };
    let rows = (list.threads.iter()).map(|row| {
        (
            row.thread.id,
            row.stands,
            row.latest.as_ref().map(|at| at.turn),
        )
    });
    let cards =
        (list.cards.iter().chain(&list.elsewhere)).map(|card| (card.task, card.stands, card.turn));
    let seen: Vec<Once> = (rows.chain(cards))
        .filter_map(|(task, stands, latest)| {
            let (stands, cause) = calling(stands)?;
            Some((task, cause, mark_of(stands, Some(latest?))?))
        })
        // A turn read as ended well is read as its step that waits too,
        // which its wake may say instead ([`cause_of`]).
        .flat_map(|(task, cause, mark)| {
            let held = (cause == Calls::Done).then_some(Calls::Held);
            std::iter::once(cause)
                .chain(held)
                .map(move |cause| by_turn(task, cause, Some(mark)))
        })
        .collect();
    if seen.is_empty() {
        return;
    }
    let keep = move |tx: &mut Tx<'_>| {
        seen.into_iter()
            .try_for_each(|once| told(tx, arc, once).map(drop))
    };
    if let Err(error) = call.project().write(keep).await {
        tracing::warn!(%error, "what an Arc read was not kept as told");
    }
}
