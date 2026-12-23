//! A Task's turns as code outside the turn core asks for them (#3189): those
//! that wait, the last that failed, those Banda opened by telling, the
//! Tasks with one going on, a new one that waits, and those its session
//! holds no more (#4733). A new session reads the ended turns only (#5006).

use super::{
    ITEM, TURN, Turn, going_on, latest_first, never_ran, read_item, read_turn, turns_of, unended,
    word, word_of,
};
use crate::model::{Body, Item, ItemId, Opener, ThreadId, TurnId, TurnState};
use banda_kernel::{AgentId, Error, Participant};
use rusqlite::{Connection, OptionalExtension, params};

/// The later of two turns, `one` and `other`, as SQL that names each: by
/// their place, as [`super::ended_turn`] says it, and no clock.
pub(crate) fn later_of(one: &str, other: &str) -> String {
    format!(
        "(SELECT id FROM agents_turns WHERE id IN ({one}, {other})
          ORDER BY {} LIMIT 1)",
        latest_first()
    )
}

/// Count the Agent's successful calls and report how far into this run
/// the latest began, in milliseconds. Each start replaces started_at.
/// An item's time stays the time it was posted as its status changes.
pub(crate) fn completed_calls(sql: &Connection, turn: TurnId) -> Result<(i64, i64), Error> {
    Ok(sql.query_row(
        "SELECT count(*), coalesce(max(i.at - t.started_at), 0)
         FROM agents_turns t JOIN agents_items i ON i.turn = t.id
         WHERE t.id = ?1 AND i.at >= t.started_at
           AND i.sub IS NULL AND i.crew IS NULL
           AND json_extract(i.body, '$.kind') = 'tool'
           AND json_extract(i.body, '$.status') = 'done'",
        params![turn],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )?)
}

impl Turn {
    /// A new turn of `agent` in `thread`, for `message`, that waits to run.
    pub fn queued(thread: ThreadId, agent: AgentId, message: ItemId, opener: Opener) -> Turn {
        Turn {
            id: TurnId::new(),
            thread,
            agent,
            message,
            state: TurnState::Queued,
            opener,
            from_thread: None,
            stopping: false,
            news: None,
            times: Vec::new(),
            token_of: None,
        }
    }
}

/// The Thread's turns in `state`, in the order they were sent.
pub(super) fn turns_in(
    sql: &Connection,
    thread: ThreadId,
    state: TurnState,
) -> Result<Vec<Turn>, Error> {
    let mut statement = sql.prepare(&format!(
        "{TURN} WHERE thread = ?1 AND state = ?2 ORDER BY created_at, id"
    ))?;
    let rows = statement.query_map(params![thread, word(state)], read_turn)?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// How a turn that waits is kept, in its row's `state`.
pub fn queued_word() -> String {
    word(TurnState::Queued)
}

/// How a turn that was stopped is kept, there too.
pub fn stopped_word() -> String {
    word(TurnState::Stopped)
}

/// The Thread's turns that wait, in the order they were sent.
pub fn queued(sql: &Connection, thread: ThreadId) -> Result<Vec<Turn>, Error> {
    turns_in(sql, thread, TurnState::Queued)
}

/// Whether the message of `turn`, which waits, goes to the Thread's end as
/// it starts, after what came meanwhile. One tried again, or whose turn a
/// restart cut, stays where it ran.
pub fn starts_last(sql: &Connection, turn: &Turn) -> Result<bool, Error> {
    let first = turns_of(sql, turn.message)?.first().map(|t| t.id);
    Ok(first == Some(turn.id) && going_on(sql, turn.thread)? != Some(turn.id))
}

/// The message appended on landing, if the last turn still waits. The
/// sending machine's clock can put older queued turns later by time.
pub(crate) fn appended_message(
    sql: &Connection,
    thread: ThreadId,
) -> Result<Option<ItemId>, Error> {
    let appended = "SELECT message FROM (
        SELECT message, state FROM agents_turns WHERE thread = ?1 ORDER BY rowid DESC LIMIT 1
    ) WHERE state = ?2";
    Ok(sql
        .query_row(appended, params![thread, queued_word()], |row| row.get(0))
        .optional()?)
}

/// The Thread's turn that failed last, if one did.
pub fn last_failed(sql: &Connection, thread: ThreadId) -> Result<Option<Turn>, Error> {
    Ok(turns_in(sql, thread, TurnState::Failed)?.pop())
}

/// How many turns Banda opened in `thread` by telling its Agent news since
/// `since`: one taken back before it ran opened nothing.
pub fn told_since(sql: &Connection, thread: ThreadId, since: i64) -> Result<u32, Error> {
    let told = "SELECT COUNT(*) FROM agents_turns WHERE thread = ?1 AND opener = ?2
                AND created_at >= ?3 AND state <> ?4";
    let (told_by, withdrawn) = (word(Opener::Told), word(TurnState::Withdrawn));
    let params = params![thread, told_by, since, withdrawn];
    Ok(sql.query_row(told, params, |row| row.get(0))?)
}

/// Whether a turn of the Project waits or runs.
pub fn any_ongoing(sql: &Connection) -> Result<bool, Error> {
    let any = "SELECT EXISTS(SELECT 1 FROM agents_turns WHERE state IN (?1, ?2))";
    let [queued, running] = [TurnState::Queued, TurnState::Running].map(word);
    Ok(sql.query_row(any, params![queued, running], |row| row.get(0))?)
}

/// Whether a turn of `thread` runs or waits to.
pub fn goes_on(sql: &Connection, thread: ThreadId) -> Result<bool, Error> {
    let [queued, running] = [TurnState::Queued, TurnState::Running].map(word);
    Ok(sql.query_row(
        "SELECT EXISTS (SELECT 1 FROM agents_turns WHERE thread = ?1 AND state IN (?2, ?3))",
        params![thread, queued, running],
        |row| row.get(0),
    )?)
}

/// Whether a turn of `thread` its Person opened is on its way: it waits,
/// and nothing keeps it from its start (`rules::next`, `Event::Start`). One
/// that news or another Task opened is not: they said nothing.
pub fn on_its_way(sql: &Connection, thread: ThreadId) -> Result<bool, Error> {
    let mut statement = sql.prepare_cached(
        "SELECT t.opener FROM agents_turns t, agents_threads h
         WHERE t.thread = ?1 AND t.state = ?2 AND h.id = ?1
             AND (h.held = 0 OR t.restarted = 1)",
    )?;
    let openers = statement.query_map(params![thread, queued_word()], |row| word_of(row, 0))?;
    for opener in openers {
        let opener: Opener = opener?;
        if opener.by_person() {
            return Ok(true);
        }
    }
    Ok(false)
}

/// `thread`'s turns that ran and ended at `since` or later, the first to
/// end first, each with when and why it ended so: of those that ended after
/// `told`, where it is given. A clear is none to tell of.
pub fn ended_since(
    sql: &Connection,
    thread: ThreadId,
    since: i64,
    told: Option<TurnId>,
) -> Result<Vec<(TurnId, i64, Option<String>)>, Error> {
    let mut statement = sql.prepare(
        "SELECT id, ended_at, reason FROM agents_turns
         WHERE thread = ?1 AND started_at IS NOT NULL AND ended_at >= ?2
           AND NOT EXISTS (SELECT 1 FROM agents_turns told WHERE told.id = ?3
               AND (told.ended_at, told.rowid) >= (agents_turns.ended_at, agents_turns.rowid))
         ORDER BY ended_at, rowid",
    )?;
    let ended = statement.query_map(params![thread, since, told], |row| row.try_into())?;
    let mut turns = Vec::new();
    for one in ended {
        let one: (TurnId, i64, Option<String>) = one?;
        if !turn_cleared(sql, thread, one.0)? {
            turns.push(one);
        }
    }
    Ok(turns)
}

/// Whether `turn` of `thread` cleared its conversation: it holds the
/// divider that says so, written once as it began, so
/// what its Harness offers later changes nothing of it (#4733).
pub fn turn_cleared(sql: &Connection, thread: ThreadId, turn: TurnId) -> Result<bool, Error> {
    let found = sql.query_row(
        "SELECT EXISTS (SELECT 1 FROM agents_items
           WHERE thread = ?1 AND turn = ?2
             AND json_extract(body, '$.kind') = 'moved'
             AND json_extract(body, '$.changed.cleared') = 1)",
        params![thread, turn],
        |row| row.get(0),
    )?;
    Ok(found)
}

/// The Tasks with a turn that waits or runs, with their Agents.
pub fn ongoing_threads(sql: &Connection) -> Result<Vec<(ThreadId, AgentId)>, Error> {
    let [queued, running] = [TurnState::Queued, TurnState::Running].map(word);
    let mut statement = sql.prepare(
        "SELECT id, agent FROM agents_threads \
         WHERE id IN (SELECT thread FROM agents_turns WHERE state IN (?1, ?2))",
    )?;
    let rows = statement.query_map(params![queued, running], |row| {
        Ok((row.get(0)?, row.get(1)?))
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// Every Task of the Project, with its Agent, archived or not.
pub fn every_thread(sql: &Connection) -> Result<Vec<(ThreadId, AgentId)>, Error> {
    let mut statement = sql.prepare("SELECT id, agent FROM agents_threads")?;
    let rows = statement.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// Keeps that `thread`'s session holds none of its turns to now, but
/// `turn`, if given, which starts a new one, and those that wait.
pub fn forget_turns(sql: &Connection, thread: ThreadId, but: Option<TurnId>) -> Result<(), Error> {
    sql.execute(
        "UPDATE agents_turns SET forgotten = 1
         WHERE thread = ?1 AND state <> ?2 AND id IS NOT ?3",
        params![thread, queued_word(), but],
    )?;
    Ok(())
}

/// The entries a new session may read, up to and including `through`
/// or all ended turns. Exclude messages still in the queue or withdrawn,
/// and those whose turn was stopped as it waited: no session read them. A
/// turn from before its start was kept has entries if it ran.
/// An opening message belongs to its turn by `message`, even when queued
/// while another turn ran.
pub(crate) fn ended_items(
    sql: &Connection,
    task: ThreadId,
    through: Option<TurnId>,
) -> Result<Vec<Item>, Error> {
    let mut statement = sql.prepare_cached(&format!(
        "WITH ended AS (
             SELECT id, message FROM agents_turns
             WHERE thread = ?1 AND state NOT IN (?3, ?4, ?5)
               AND NOT ({} AND NOT EXISTS
                   (SELECT 1 FROM agents_items i WHERE i.turn = agents_turns.id))
               AND (?2 IS NULL OR rowid <= (SELECT rowid FROM agents_turns WHERE thread = ?1 AND id = ?2))
         )
         {ITEM} WHERE thread = ?1 AND sub IS NULL AND crew IS NULL
           AND (turn IN (SELECT id FROM ended) OR id IN (SELECT message FROM ended))
         ORDER BY rowid",
        never_ran("agents_turns")
    ))?;
    let [queued, running, withdrawn] = unended();
    let rows = statement.query_map(
        params![task, through, queued, running, withdrawn],
        read_item,
    )?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// A retry reuses a failed turn's message. It is the current request
/// again, so a handoff must not also quote it as an earlier message.
pub(crate) fn before_prompt(
    sql: &Connection,
    thread: ThreadId,
    message: ItemId,
) -> Result<Vec<Item>, Error> {
    let mut items = ended_items(sql, thread, None)?;
    items.retain(|item| item.id != message);
    Ok(items)
}

/// A Person's own message, for actions that only their words can ask
/// for. Edits leave the original author on the message (#4733, #4995).
pub fn person_message(sql: &Connection, message: ItemId) -> Result<Option<Body>, Error> {
    let Some((_, item)) = super::item(sql, message)? else {
        return Ok(None);
    };
    let person = |by: &Participant| matches!(by, Participant::Person(_));
    if person(&item.author)
        && let Body::Message { edited_by, .. } = &item.body
        && edited_by.iter().all(person)
    {
        return Ok(Some(item.body));
    }
    Ok(None)
}

/// What a turn ran on: its Thread, whether that is a fork or a side chat,
/// the entry and when it began.
pub struct RanOn {
    pub thread: ThreadId,
    pub forked: bool,
    pub account: String,
    pub since: i64,
}

/// What each turn begun since `since` ran on, Thread by Thread, in order.
/// A turn from before turns named their account ran on its Thread's. One
/// from before its Task landed here names an entry of another machine.
pub fn ran_since(sql: &Connection, since: i64) -> Result<Vec<RanOn>, Error> {
    let mut statement = sql.prepare(
        "SELECT t.thread, COALESCE(t.harness, h.harness) AS ran, t.started_at,
                h.forked_from IS NOT NULL OR h.side_of IS NOT NULL
         FROM agents_turns t JOIN agents_threads h ON h.id = t.thread
         WHERE t.started_at >= ?1 AND ran IS NOT NULL
         AND t.started_at >= COALESCE((SELECT MAX(at) FROM agents_landed l WHERE l.thread = t.thread), 0)
         ORDER BY t.thread, t.started_at",
    )?;
    let rows = statement.query_map(params![since], |row| {
        Ok(RanOn {
            thread: row.get(0)?,
            account: row.get(1)?,
            since: row.get(2)?,
            forked: row.get(3)?,
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}
