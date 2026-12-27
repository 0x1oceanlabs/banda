//! A Task's turns, as `agents_turns` keeps them (#3118): a turn's row, its
//! state and what it ran with, and what is read over a Task's turns, as
//! those that wait, the last that failed, those Banda opened by telling
//! and those its session holds no more (#4733). The latest that began is
//! `latest.rs`'s.

use super::latest::{SPOKE, latest_first, never_ran, of_latest_ended};
use super::{ITEM, column, json, maybe_column, read_item, settings, unreadable, word, word_of};
use crate::model::{
    AccountUse, Body, ChangedLines, Failure, Item, ItemId, Opener, Settings, ThreadId, TurnId,
    TurnState, TurnView,
};
use banda_kernel::{AgentId, Error, Participant, PersonId};
use rusqlite::{Connection, OptionalExtension, Row, params};
use std::collections::HashMap;

/// One turn, with what running it needs.
#[derive(Clone)]
pub struct Turn {
    pub id: TurnId,
    pub thread: ThreadId,
    pub agent: AgentId,
    pub message: ItemId,
    pub state: TurnState,
    pub opener: Opener,
    /// The other Thread, for a turn another Thread's Agent opened: the one
    /// that asked, kept when a Person tries it again; or the one that
    /// answers.
    pub from_thread: Option<ThreadId>,
    /// It runs and was asked to stop.
    pub stopping: bool,
    /// The label of the wait whose news opened it, if one did (#3300): of
    /// times that came together, their labels joined by ", ".
    pub news: Option<String>,
    /// The words of the times that opened it, which a Stop of it ends
    /// (#4153); none for a turn kept before they were kept.
    pub times: Vec<String>,
    /// Whose it is, where no Person's message opened it (#5369;
    /// `starters::whose_turn`): none for one kept before this was.
    pub person: Option<PersonId>,
    /// The Person whose own GitHub token it holds, set as it starts to run
    /// and said in its fact (#2950); no row keeps it.
    pub token_of: Option<PersonId>,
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
            person: None,
            token_of: None,
        }
    }

    /// The Thread that waits for this turn's answer, if one does.
    pub fn answers(&self) -> Option<ThreadId> {
        (self.from_thread).filter(|_| !Opener::NO_REPLY.contains(&self.opener))
    }
}

/// A turn, with the settings it runs with: its Thread's when it was sent.
/// Its place among its Thread's turns is its row, after every other, and no
/// time: one may come from a machine whose clock is ahead (#5128).
pub fn insert_turn(
    sql: &Connection,
    turn: &Turn,
    author: Participant,
    at: i64,
    settings: &Settings,
) -> Result<(), Error> {
    sql.execute(
        "INSERT INTO agents_turns
         (id, thread, agent, author, message, state, settings, created_at, started_at, opener,
          from_thread, news, times, person)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)",
        params![
            turn.id,
            turn.thread,
            turn.agent,
            json(&author)?,
            turn.message,
            word(turn.state),
            json(settings)?,
            at,
            (turn.state == TurnState::Running).then_some(at),
            word(turn.opener),
            turn.from_thread,
            turn.news,
            json(&turn.times)?,
            turn.person
        ],
    )?;
    Ok(())
}

/// What a turn runs with; a turn from before turns kept it runs with its
/// Thread's.
pub fn turn_settings(sql: &Connection, turn: &Turn) -> Result<Settings, Error> {
    let text: Option<String> = sql.query_row(
        "SELECT settings FROM agents_turns WHERE id = ?1",
        params![turn.id],
        |row| row.get(0),
    )?;
    match text {
        Some(text) => Ok(serde_json::from_str(&text)?),
        None => settings(sql, turn.thread),
    }
}

pub(super) const TURN: &str =
    "SELECT id, thread, agent, message, state, opener, from_thread, stopping, news, times,
                    person FROM agents_turns";

pub(super) fn read_turn(row: &Row<'_>) -> rusqlite::Result<Turn> {
    Ok(Turn {
        id: row.get(0)?,
        thread: row.get(1)?,
        agent: row.get(2)?,
        message: row.get(3)?,
        state: word_of(row, 4)?,
        opener: word_of(row, 5)?,
        from_thread: row.get(6)?,
        stopping: row.get(7)?,
        news: row.get(8)?,
        times: column(row, 9)?,
        person: row.get(10)?,
        token_of: None,
    })
}

pub fn turn(sql: &Connection, id: TurnId) -> Result<Option<Turn>, Error> {
    Ok(sql
        .query_row(&format!("{TURN} WHERE id = ?1"), params![id], read_turn)
        .optional()?)
}

/// The news that opened `turn`, if any did.
pub fn news_of(sql: &Connection, turn: TurnId) -> Result<Option<String>, Error> {
    let news = "SELECT news FROM agents_turns WHERE id = ?1";
    let news = sql.query_row(news, params![turn], |row| row.get(0));
    Ok(news.optional()?.flatten())
}

/// Every Thread's turns that run.
pub fn every_running(sql: &Connection) -> Result<Vec<Turn>, Error> {
    let mut statement = sql.prepare(&format!("{TURN} WHERE state = ?1"))?;
    let rows = statement.query_map(params![word(TurnState::Running)], read_turn)?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// Every turn of the Thread, whole, in the order they were sent.
pub fn every_turn(sql: &Connection, thread: ThreadId) -> Result<Vec<Turn>, Error> {
    let mut statement = sql.prepare(&format!("{TURN} WHERE thread = ?1 ORDER BY rowid"))?;
    let rows = statement.query_map(params![thread], read_turn)?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// The Thread's turns in `state`, in the order they were sent.
fn turns_in(sql: &Connection, thread: ThreadId, state: TurnState) -> Result<Vec<Turn>, Error> {
    let mut statement = sql.prepare(&format!(
        "{TURN} WHERE thread = ?1 AND state = ?2 ORDER BY rowid"
    ))?;
    let rows = statement.query_map(params![thread, word(state)], read_turn)?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// The Thread's turn that runs, if one does.
pub fn running(sql: &Connection, thread: ThreadId) -> Result<Option<Turn>, Error> {
    Ok(turns_in(sql, thread, TurnState::Running)?.pop())
}

/// The Thread's turns that wait, in the order they run: the one a restart
/// cut, then one tried again, then the others as they were sent.
pub fn queued(sql: &Connection, thread: ThreadId) -> Result<Vec<Turn>, Error> {
    let going = going_on(sql, thread)?;
    let mut waits = Vec::new();
    for turn in turns_in(sql, thread, TurnState::Queued)? {
        let again = match turn.opener {
            Opener::Retry => true,
            // One of Banda's news stays that as it is tried again (#5609).
            Opener::Told => !starts_last(sql, &turn)?,
            _ => false,
        };
        waits.push(((Some(turn.id) != going, !again), turn));
    }
    // The sort keeps the order of equals, and `false` comes before `true`.
    waits.sort_by_key(|&(place, _)| place);
    Ok(waits.into_iter().map(|(_, turn)| turn).collect())
}

/// The Thread's turn that failed last, if one did.
pub fn last_failed(sql: &Connection, thread: ThreadId) -> Result<Option<Turn>, Error> {
    Ok(turns_in(sql, thread, TurnState::Failed)?.pop())
}

/// Marks `turn`, which runs, as asked to stop.
pub fn set_stopping(sql: &Connection, turn: TurnId) -> Result<(), Error> {
    sql.execute(
        "UPDATE agents_turns SET stopping = 1 WHERE id = ?1",
        params![turn],
    )?;
    Ok(())
}

/// The turns that ran or will run `message`, the first first. A turn a
/// Person took back never ran it.
pub fn turns_of(sql: &Connection, message: ItemId) -> Result<Vec<Turn>, Error> {
    let mut statement = sql.prepare(&format!(
        "{TURN} WHERE thread = (SELECT thread FROM agents_items WHERE id = ?1) \
         AND message = ?1 AND state != ?2 ORDER BY rowid"
    ))?;
    let withdrawn = word(TurnState::Withdrawn);
    let rows = statement.query_map(params![message, withdrawn], read_turn)?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// Who opened a turn, how it stands and when it came.
pub struct Opened {
    pub opener: Opener,
    pub state: TurnState,
    pub at: i64,
}

/// `thread`'s latest turns as each was opened, the newest first, `most` at
/// most; those taken back left out.
pub fn latest_openers(
    sql: &Connection,
    thread: ThreadId,
    most: usize,
) -> Result<Vec<Opened>, Error> {
    let mut statement = sql.prepare_cached(
        "SELECT opener, state, created_at FROM agents_turns WHERE thread = ?1 AND state != ?2
         ORDER BY rowid DESC LIMIT ?3",
    )?;
    let withdrawn = word(TurnState::Withdrawn);
    let rows = statement.query_map(params![thread, withdrawn, most as i64], |row| {
        Ok(Opened {
            opener: word_of(row, 0)?,
            state: word_of(row, 1)?,
            at: row.get(2)?,
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// Sets `turn`'s state at `at`: a turn that runs began then, and one that
/// no longer runs or waits ended then.
pub fn set_turn(
    sql: &Connection,
    turn: TurnId,
    state: TurnState,
    reason: Option<&str>,
    failure: Option<Failure>,
    at: i64,
) -> Result<(), Error> {
    let failure = failure.as_ref().map(json).transpose()?;
    let started = (state == TurnState::Running).then_some(at);
    let ended = !state.ongoing();
    sql.execute(
        "UPDATE agents_turns SET state = ?2, reason = ?3, failure = ?4,
         started_at = COALESCE(?5, started_at), ended_at = ?6 WHERE id = ?1",
        params![
            turn,
            word(state),
            reason,
            failure,
            started,
            ended.then_some(at)
        ],
    )?;
    Ok(())
}

/// Puts the turns that wait behind `turn`, one of them that now begins, in
/// their order, if one stands before it, as where it is one tried again
/// ([`queued`]): the turns stand as they run (#5456).
pub fn waiting_behind(sql: &Connection, turn: &Turn) -> Result<(), Error> {
    let waiting = turns_in(sql, turn.thread, TurnState::Queued)?;
    if waiting.first().is_none_or(|first| first.id == turn.id) {
        return Ok(());
    }
    for behind in waiting.iter().filter(|one| one.id != turn.id) {
        sql.execute(
            "UPDATE agents_turns SET rowid = (SELECT MAX(rowid) + 1 FROM agents_turns)
             WHERE id = ?1",
            params![behind.id],
        )?;
    }
    Ok(())
}

/// The states of a turn that has not ended, or never began: one that
/// waits, or that a Person took back. A Person sees any other settled.
pub(super) fn unended() -> [String; 3] {
    [TurnState::Queued, TurnState::Running, TurnState::Withdrawn].map(word)
}

/// Keeps how many lines `turn`'s tool calls changed, as it ends.
pub fn set_changed_lines(
    sql: &Connection,
    turn: TurnId,
    lines: Option<ChangedLines>,
) -> Result<(), Error> {
    let lines = lines.as_ref().map(json).transpose()?;
    sql.execute(
        "UPDATE agents_turns SET changed_lines = ?2 WHERE id = ?1",
        params![turn, lines],
    )?;
    Ok(())
}

/// Keeps whether `turn`, which ended well, left its Person nothing
/// ([`TurnView::silent`]), and answers it: not one that shows them something,
/// a picture in a reply too. Asked only of one that said so and may
/// ([`crate::waits::may_be_silent`]).
pub fn set_silent(sql: &Connection, turn: &Turn) -> Result<bool, Error> {
    Ok(sql.query_row(
        "UPDATE agents_turns SET silent = note IS NULL AND NOT EXISTS(
             SELECT 1 FROM agents_items i WHERE i.thread = ?2 AND i.turn = ?1 AND i.sub IS NULL
                 AND (json_extract(i.body, '$.kind') IN ('question', 'visual', 'issue')
                     OR json_extract(i.body, '$.points') IS NOT NULL
                     OR (i.author = ?3 AND json_extract(i.body, '$.kind') = 'message'
                         AND json_extract(i.body, '$.text') LIKE '%![%](%')))
         WHERE id = ?1 RETURNING silent",
        params![turn.id, turn.thread, json(&Participant::Agent(turn.agent))?],
        |row| row.get(0),
    )?)
}

/// Whether the turn of `thread` before `turn`, past the silent ones, went
/// wrong: the first after it says that the work goes on.
pub fn follows_failure(sql: &Connection, thread: ThreadId, turn: TurnId) -> Result<bool, Error> {
    Ok(sql.query_row(
        "SELECT COALESCE((SELECT state IN ('failed', 'interrupted') FROM agents_turns
             WHERE thread = ?1 AND NOT silent AND started_at IS NOT NULL
                 AND rowid < (SELECT rowid FROM agents_turns WHERE id = ?2)
             ORDER BY rowid DESC LIMIT 1), 0)",
        params![thread, turn],
        |row| row.get(0),
    )?)
}

/// Keeps whether `turn` went into a wait as it ended ([`super::hidden_by`]).
pub fn set_into_wait(sql: &Connection, turn: TurnId, into_wait: bool) -> Result<(), Error> {
    sql.execute(
        "UPDATE agents_turns SET into_wait = ?2 WHERE id = ?1",
        params![turn, into_wait],
    )?;
    Ok(())
}

/// Whether the `most` turns before `turn` were all silent, and all opened
/// `within` so many milliseconds of it.
pub fn after_silence(
    sql: &Connection,
    turn: TurnId,
    most: usize,
    within: i64,
) -> Result<bool, Error> {
    Ok(sql.query_row(
        "SELECT COUNT(*) = ?2 AND MIN(b.silent) AND MIN(b.created_at) > t.created_at - ?3
         FROM agents_turns t, (SELECT silent, created_at FROM agents_turns
             WHERE thread = (SELECT thread FROM agents_turns WHERE id = ?1)
                 AND rowid < (SELECT rowid FROM agents_turns WHERE id = ?1)
             ORDER BY rowid DESC LIMIT ?2) b WHERE t.id = ?1",
        params![turn, most as i64, within],
        |row| Ok(row.get::<_, Option<bool>>(0)?.unwrap_or_default()),
    )?)
}

/// Whether `turn` left its Person nothing, as [`set_silent`] kept it.
pub fn silent(sql: &Connection, turn: TurnId) -> Result<bool, Error> {
    let kept = "SELECT silent FROM agents_turns WHERE id = ?1";
    Ok(sql.query_row(kept, params![turn], |row| row.get(0))?)
}

/// How many lines the Thread's latest turn that ended changed, if it
/// changed any and was kept so: the turn [`super::latest_told`] names, or
/// while one runs the one before.
pub fn last_changed_lines(
    sql: &Connection,
    thread: ThreadId,
) -> Result<Option<ChangedLines>, Error> {
    let lines = of_latest_ended(sql, thread, SPOKE, "changed_lines", |row| {
        maybe_column(row, 0)
    })?;
    Ok(lines.flatten())
}

/// What `crate::waits::into_wait` reads of `turn`: its Task, who opened it,
/// whether what its Task waits on was set since it began, and whether
/// its Task waits on anything, as [`super::waits_on`] reads it. Of one that
/// ended in no wait, or calls its Person since that ended, only what was set
/// before the next turn began: the rest is that one's.
pub fn turn_waits(sql: &Connection, turn: TurnId) -> Result<(ThreadId, Opener, bool, bool), Error> {
    Ok(sql.query_row(
        "SELECT t.thread, t.opener,
            COALESCE(MAX(w.set_at) > COALESCE(t.started_at, t.created_at), 0), COUNT(w.set_at) > 0
         FROM agents_turns t LEFT JOIN agents_waits w ON w.thread = t.thread AND w.source != ?2
             AND ((t.into_wait IS 1 AND t.calls_from IS NULL) OR NOT EXISTS(SELECT 1 FROM agents_turns n
                 WHERE n.thread = t.thread AND n.rowid > t.rowid AND n.started_at <= w.set_at))
         WHERE t.id = ?1 GROUP BY t.id",
        params![turn, crate::waits::TASKS],
        |row| Ok((row.get(0)?, word_of(row, 1)?, row.get(2)?, row.get(3)?)),
    )?)
}

/// Whether a Person wrote into `turn` of `thread` after the message that
/// opened it.
pub fn person_joined(sql: &Connection, thread: ThreadId, turn: TurnId) -> Result<bool, Error> {
    Ok(sql.query_row(
        "SELECT EXISTS(SELECT 1 FROM agents_items i, agents_turns t
            WHERE t.id = ?2 AND i.thread = ?1 AND i.turn = t.id AND i.id != t.message
                AND json_extract(i.author, '$.kind') = 'person'
                AND json_extract(i.body, '$.kind') = 'message')",
        params![thread, turn],
        |row| row.get(0),
    )?)
}

/// Whose the latest turn of the message `item` said it is, one taken back
/// too; none where it said none.
pub fn person_of_message(sql: &Connection, item: ItemId) -> Result<Option<PersonId>, Error> {
    let latest = "SELECT person FROM agents_turns WHERE message = ?1
        AND thread = (SELECT thread FROM agents_items WHERE id = ?1)
        ORDER BY rowid DESC LIMIT 1";
    let person = sql.query_row(latest, params![item], |row| row.get(0));
    Ok(person.optional()?.flatten())
}

/// Keeps that `turn` is `person`'s, where they are known.
pub fn set_person(sql: &Connection, turn: TurnId, person: Option<PersonId>) -> Result<(), Error> {
    sql.execute(
        "UPDATE agents_turns SET person = coalesce(?2, person) WHERE id = ?1",
        params![turn, person],
    )?;
    Ok(())
}

/// Keeps what `turn`'s Agent tells its Person when it ends, in place of
/// what it told before (ADR 0057).
pub fn set_note(sql: &Connection, turn: TurnId, note: &str) -> Result<(), Error> {
    sql.execute(
        "UPDATE agents_turns SET note = ?2 WHERE id = ?1",
        params![turn, note],
    )?;
    Ok(())
}

/// What `turn`'s Agent tells its Person when it ends, if it said.
pub fn note(sql: &Connection, turn: TurnId) -> Result<Option<String>, Error> {
    Ok(sql
        .query_row(
            "SELECT note FROM agents_turns WHERE id = ?1",
            params![turn],
            |row| row.get(0),
        )
        .optional()?
        .flatten())
}

pub fn turns(sql: &Connection, thread: ThreadId) -> Result<Vec<TurnView>, Error> {
    let mut statement = sql.prepare(
        "SELECT id, message, state, reason, failure, started_at, ended_at, settings, harness,
            opener, forgotten, silent FROM agents_turns WHERE thread = ?1 ORDER BY rowid",
    )?;
    let mut places = 0..;
    let rows = statement.query_map(params![thread], |row| {
        let opener = word_of::<Opener>(row, 9)?;
        let failure: Option<String> = row.get(4)?;
        // A turn from before turns kept their settings made no plan.
        let settings: Option<String> = row.get(7)?;
        let settings: Option<Settings> = settings
            .map(|text| serde_json::from_str(&text).map_err(|e| unreadable(7, e)))
            .transpose()?;
        Ok(TurnView {
            id: row.get(0)?,
            message: row.get(1)?,
            state: word_of(row, 2)?,
            place: places.next(),
            reason: row.get(3)?,
            failure: failure
                .map(|text| serde_json::from_str(&text).map_err(|e| unreadable(4, e)))
                .transpose()?,
            started: row.get(5)?,
            ended: row.get(6)?,
            harness: row.get(8)?,
            plan: settings.is_some_and(|settings| settings.plan),
            by_person: opener.by_person(),
            requeued: opener == Opener::Requeue && row.get::<_, Option<i64>>(5)?.is_none(),
            forgotten: row.get(10)?,
            silent: row.get(11)?,
            can: Default::default(),
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// Keeps the Harness entry `turn` runs on, its Thread's now, and says it.
pub fn run_on(sql: &Connection, turn: TurnId) -> Result<Option<String>, Error> {
    Ok(sql.query_row(
        "UPDATE agents_turns SET harness =
             (SELECT harness FROM agents_threads WHERE id = agents_turns.thread)
         WHERE id = ?1 RETURNING harness",
        params![turn],
        |row| row.get(0),
    )?)
}

/// The Harness entry each of the Thread's turns but `turn` ran on, in
/// order, and the last of its Agent's own items each one holds: not a
/// lane's, nor a Question a lane asked, which may come after the next
/// turn's message (ADR 0103, decision 8). Of one that is done and holds
/// none, the message it read (#5390).
pub fn turns_ran(
    sql: &Connection,
    thread: ThreadId,
    turn: TurnId,
) -> Result<Vec<(String, Option<ItemId>)>, Error> {
    let mut statement = sql.prepare(
        "SELECT t.harness, COALESCE((SELECT i.id FROM agents_items i
                            WHERE i.turn = t.id AND i.sub IS NULL
                              AND json_extract(i.body, '$.sub') IS NULL
                            ORDER BY i.rowid DESC LIMIT 1),
                CASE WHEN t.state = 'done' THEN t.message END)
         FROM agents_turns t
         WHERE t.thread = ?1 AND t.id != ?2 AND t.harness IS NOT NULL
         ORDER BY t.rowid",
    )?;
    let rows = statement.query_map(params![thread, turn], |row| Ok((row.get(0)?, row.get(1)?)))?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// The Harness entry the Thread's latest turn but `turn` ran on: the
/// account a session moves from, when it moved (ADR 0078).
pub fn ran_before(
    sql: &Connection,
    thread: ThreadId,
    turn: TurnId,
) -> Result<Option<String>, Error> {
    Ok(sql
        .query_row(
            "SELECT harness FROM agents_turns
             WHERE thread = ?1 AND id != ?2 AND harness IS NOT NULL
             ORDER BY rowid DESC LIMIT 1",
            params![thread, turn],
            |row| row.get(0),
        )
        .optional()?)
}

/// How much the Project's Threads use each account they ran on: its
/// Threads now, not archived, its latest turn, and its turns begun since
/// `since` (ADR 0093, decision 6). A turn from before turns named their
/// account ran on its Thread's.
pub fn account_uses(sql: &Connection, since: i64) -> Result<Vec<AccountUse>, Error> {
    let mut statement = sql.prepare(
        "WITH turns AS (
             SELECT COALESCE(t.harness, h.harness) AS harness, t.started_at
             FROM agents_turns t JOIN agents_threads h ON h.id = t.thread
             WHERE t.started_at IS NOT NULL
         ), threads AS (
             SELECT harness FROM agents_threads
             WHERE harness IS NOT NULL AND archived IS NULL
         )
         SELECT harness,
                (SELECT COUNT(*) FROM threads WHERE threads.harness = a.harness),
                (SELECT MAX(started_at) FROM turns WHERE turns.harness = a.harness),
                (SELECT COUNT(*) FROM turns WHERE turns.harness = a.harness AND started_at >= ?1)
         FROM (SELECT harness FROM turns UNION SELECT harness FROM threads) a
         WHERE harness IS NOT NULL
         ORDER BY harness",
    )?;
    let rows = statement.query_map(params![since], |row| {
        Ok(AccountUse {
            harness: row.get(0)?,
            threads: row.get(1)?,
            last: row.get(2)?,
            turns: row.get(3)?,
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// Who opened each of the Thread's turns.
pub fn openers(sql: &Connection, thread: ThreadId) -> Result<HashMap<TurnId, Opener>, Error> {
    let mut statement = sql.prepare("SELECT id, opener FROM agents_turns WHERE thread = ?1")?;
    let rows = statement.query_map(params![thread], |row| Ok((row.get(0)?, word_of(row, 1)?)))?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// What `turn` runs with, changed as it starts.
pub fn set_turn_settings(sql: &Connection, turn: TurnId, settings: &Settings) -> Result<(), Error> {
    sql.execute(
        "UPDATE agents_turns SET settings = ?2 WHERE id = ?1",
        params![turn, json(settings)?],
    )?;
    Ok(())
}

/// Marks `turn` as one a restart cut, which Banda goes on with.
pub fn set_restarted(sql: &Connection, turn: TurnId) -> Result<(), Error> {
    sql.execute(
        "UPDATE agents_turns SET restarted = 1 WHERE id = ?1",
        params![turn],
    )?;
    Ok(())
}

/// The turn of `thread` Banda goes on with after a restart cut it, while
/// it waits or runs.
pub fn going_on(sql: &Connection, thread: ThreadId) -> Result<Option<TurnId>, Error> {
    Ok(sql
        .query_row(
            "SELECT id FROM agents_turns WHERE thread = ?1 AND restarted = 1
             AND state IN ('queued', 'running') ORDER BY rowid DESC LIMIT 1",
            params![thread],
            |row| row.get(0),
        )
        .optional()?)
}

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

/// How a turn that waits is kept, in its row's `state`.
pub fn queued_word() -> String {
    word(TurnState::Queued)
}

/// How a turn that was stopped is kept, there too.
pub fn stopped_word() -> String {
    word(TurnState::Stopped)
}

/// How a turn that was taken back is kept, there too.
pub fn withdrawn_word() -> String {
    word(TurnState::Withdrawn)
}

/// Whether the message of `turn`, which waits, goes to the Thread's end as
/// it starts, after what came meanwhile. One tried again, or whose turn a
/// restart cut, stays where it ran.
pub fn starts_last(sql: &Connection, turn: &Turn) -> Result<bool, Error> {
    let first = turns_of(sql, turn.message)?.first().map(|t| t.id);
    Ok(first == Some(turn.id) && going_on(sql, turn.thread)? != Some(turn.id))
}

/// When `author`, another Task's Agent as its rows write it, last wrote in
/// `thread` a message it was not asked for, by whose turn there each began:
/// an answer to what `thread`'s own Agent asked is no one's write.
pub fn told_for(
    sql: &Connection,
    thread: ThreadId,
    author: &str,
) -> Result<Vec<(Option<PersonId>, i64)>, Error> {
    let mut read = sql.prepare_cached(
        "SELECT agents_turns.person, max(agents_items.at)
         FROM agents_items LEFT JOIN agents_turns ON agents_turns.message = agents_items.id
             AND agents_turns.thread = agents_items.thread
         WHERE agents_items.thread = ?1 AND agents_items.author = ?2
             AND json_extract(body, '$.kind') = 'message'
             AND coalesce(json_extract(body, '$.answers'), 0) = 0
         GROUP BY agents_turns.person",
    )?;
    let rows = read.query_map(params![thread, author], |row| {
        Ok((row.get(0)?, row.get(1)?))
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// Every Person whom a turn says it is of.
pub fn persons_of_turns(sql: &Connection) -> Result<Vec<PersonId>, Error> {
    let mut read =
        sql.prepare("SELECT DISTINCT person FROM agents_turns WHERE person IS NOT NULL")?;
    let rows = read.query_map([], |row| row.get(0))?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// Every turn of the Project that waits, in the order they were sent.
pub fn every_queued(sql: &Connection) -> Result<Vec<Turn>, Error> {
    let mut statement = sql.prepare(&format!("{TURN} WHERE state = ?1 ORDER BY rowid"))?;
    let rows = statement.query_map(params![queued_word()], read_turn)?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// The Thread's turn that runs, or else the one that began last, as they
/// stand in the order they run ([`waiting_behind`]).
pub fn latest_run(sql: &Connection, thread: ThreadId) -> Result<Option<Turn>, Error> {
    if let Some(running) = running(sql, thread)? {
        return Ok(Some(running));
    }
    let last =
        format!("{TURN} WHERE thread = ?1 AND started_at IS NOT NULL ORDER BY rowid DESC LIMIT 1");
    Ok(sql
        .prepare_cached(&last)?
        .query_row(params![thread], read_turn)
        .optional()?)
}

/// The Thread's turn that began last by `at`, in the order they run. One a
/// restart cut began before it, whenever it went on.
pub fn run_by(sql: &Connection, thread: ThreadId, at: i64) -> Result<Option<Turn>, Error> {
    let last = format!(
        "{TURN} WHERE thread = ?1
           AND (started_at <= ?2 OR restarted = 1 AND created_at <= ?2)
         ORDER BY rowid DESC LIMIT 1"
    );
    Ok(sql
        .prepare_cached(&last)?
        .query_row(params![thread, at], read_turn)
        .optional()?)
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

/// The Threads that wait for an answer from `thread`'s Agent: those whose
/// Agent asked it in a turn still going, and up the chain from them.
pub fn waiting_for(sql: &Connection, thread: ThreadId) -> Result<Vec<ThreadId>, Error> {
    let mut statement = sql.prepare(
        "WITH RECURSIVE up (thread) AS (
             SELECT ?1
             UNION
             SELECT t.from_thread FROM agents_turns t JOIN up ON t.thread = up.thread
             WHERE t.from_thread IS NOT NULL AND t.opener NOT IN (?2, ?3)
               AND t.state IN (?4, ?5)
         )
         SELECT thread FROM up WHERE thread != ?1",
    )?;
    let ongoing = [TurnState::Queued, TurnState::Running].map(word);
    let [answered, tell] = Opener::NO_REPLY.map(word);
    let rows = statement.query_map(
        params![thread, answered, tell, ongoing[0], ongoing[1]],
        |row| row.get(0),
    )?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// Whether another Thread works on what `thread`'s Agent asked it (ADR
/// 0019, decision 4): its last reply comes back here once its turn ends.
pub fn awaited(sql: &Connection, thread: ThreadId) -> Result<bool, Error> {
    let ongoing = [TurnState::Queued, TurnState::Running].map(word);
    Ok(sql.query_row(
        "SELECT EXISTS (SELECT 1 FROM agents_turns
         WHERE from_thread = ?1 AND opener = ?2 AND state IN (?3, ?4))",
        params![thread, word(Opener::Asked), ongoing[0], ongoing[1]],
        |row| row.get(0),
    )?)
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
