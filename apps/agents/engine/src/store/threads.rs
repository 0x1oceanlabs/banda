//! A Task's own row, and what hangs on it alone: the Copies Tasks work in,
//! what its session was told, and the Tasks that left the Project.

use super::views::{Marks, marks_at};
use super::{arc_talk, json, maybe_column, word};
use crate::full_access::Chosen;
use crate::model::{
    Archived, Offer, SessionTold, Settings, TaskKind, TaskStep, ThreadId, ThreadSummary, Usage,
    Went, WrittenFrom,
};
use banda_kernel::{AgentId, Error, Participant, PersonId, ProjectId};
use rusqlite::{Connection, OptionalExtension, Row, params};
use serde::Serialize;
use serde::de::DeserializeOwned;

/// How many Tasks that left a Project it remembers, the newest: a window
/// asks only for the Tasks its Panes still show.
const LEFT_KEPT: i64 = 200;

/// Keeps where `thread` went as it left this Project.
pub fn keep_left(
    sql: &Connection,
    thread: ThreadId,
    (to, machine): (ProjectId, Option<&str>),
    now: i64,
) -> Result<(), Error> {
    sql.execute(
        "INSERT OR REPLACE INTO agents_left (thread, project, machine, at) VALUES (?1, ?2, ?3, ?4)",
        params![thread, to, machine, now],
    )?;
    sql.execute(
        "DELETE FROM agents_left WHERE thread NOT IN \
         (SELECT thread FROM agents_left ORDER BY at DESC, rowid DESC LIMIT ?1)",
        params![LEFT_KEPT],
    )?;
    Ok(())
}

/// `thread` is here again: it went nowhere.
pub fn forget_left(sql: &Connection, thread: ThreadId) -> Result<(), Error> {
    sql.execute("DELETE FROM agents_left WHERE thread = ?1", params![thread])?;
    Ok(())
}

/// The Tasks that left this Project and where each went, the oldest
/// first.
pub fn left(sql: &Connection) -> Result<Vec<Went>, Error> {
    let mut statement =
        sql.prepare("SELECT thread, project, machine, at FROM agents_left ORDER BY at, rowid")?;
    let rows = statement.query_map([], read_went)?;
    Ok(rows.collect::<Result<_, _>>()?)
}

fn read_went(row: &Row<'_>) -> rusqlite::Result<Went> {
    Ok(Went {
        thread: row.get(0)?,
        to: row.get(1)?,
        machine: row.get(2)?,
        at: row.get(3)?,
    })
}

/// A new Thread, and the Agent at work in it: its own, and only one.
pub fn insert_thread(
    sql: &Connection,
    thread: &ThreadSummary,
    agent: AgentId,
    author: Participant,
    settings: &Settings,
) -> Result<(), Error> {
    sql.execute(
        "INSERT INTO agents_threads
         (id, agent, harness, author, title, settings, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?7)",
        params![
            thread.id,
            agent,
            thread.harness,
            json(&author)?,
            thread.title,
            json(settings)?,
            thread.updated_at
        ],
    )?;
    Ok(())
}

/// Names the Harness of each older Thread whose Agent's file named one.
pub fn fill_harnesses(sql: &Connection, agents: &[(AgentId, String)]) -> Result<(), Error> {
    let mut statement =
        sql.prepare("UPDATE agents_threads SET harness = ?2 WHERE agent = ?1 AND harness IS NULL")?;
    for (agent, harness) in agents {
        statement.execute(params![agent, harness])?;
    }
    Ok(())
}

/// A JSON column of a Thread; its default where it holds nothing.
pub(crate) fn thread_json<T: DeserializeOwned + Default>(
    sql: &Connection,
    thread: ThreadId,
    column: &str,
) -> Result<T, Error> {
    let text: Option<String> = sql
        .query_row(
            &format!("SELECT {column} FROM agents_threads WHERE id = ?1"),
            params![thread],
            |row| row.get(0),
        )
        .optional()?
        .flatten();
    Ok(match text {
        Some(text) => serde_json::from_str(&text)?,
        None => T::default(),
    })
}

pub(crate) fn set_thread_json<T: Serialize>(
    sql: &Connection,
    thread: ThreadId,
    column: &str,
    value: &T,
) -> Result<(), Error> {
    sql.execute(
        &format!("UPDATE agents_threads SET {column} = ?2 WHERE id = ?1"),
        params![thread, json(value)?],
    )?;
    Ok(())
}

pub fn settings(sql: &Connection, thread: ThreadId) -> Result<Settings, Error> {
    thread_json(sql, thread, "settings")
}

pub fn set_settings(sql: &Connection, thread: ThreadId, settings: &Settings) -> Result<(), Error> {
    set_thread_json(sql, thread, "settings", settings)
}

pub fn offer(sql: &Connection, thread: ThreadId) -> Result<Offer, Error> {
    thread_json(sql, thread, "offer")
}

pub fn set_offer(sql: &Connection, thread: ThreadId, offer: &Offer) -> Result<(), Error> {
    set_thread_json(sql, thread, "offer", offer)
}

/// When its Person archived the Thread, unless it left Archive since
/// (ADR 0096). The Task's, shared by everyone in it.
pub fn archived(sql: &Connection, thread: ThreadId) -> Result<Option<Archived>, Error> {
    thread_json(sql, thread, "archived")
}

/// Marks the Thread archived, or with none, not, for everyone in it. Its
/// `updated_at` stays: a mark moves it nowhere in a list.
pub fn set_archived(
    sql: &Connection,
    thread: ThreadId,
    archived: Option<Archived>,
) -> Result<(), Error> {
    sql.execute(
        "UPDATE agents_threads SET archived = ?2 WHERE id = ?1",
        params![thread, archived.as_ref().map(json).transpose()?],
    )?;
    Ok(())
}

pub fn usage(sql: &Connection, thread: ThreadId) -> Result<Option<Usage>, Error> {
    thread_json(sql, thread, "usage")
}

pub fn set_usage(sql: &Connection, thread: ThreadId, usage: &Usage) -> Result<(), Error> {
    set_thread_json(sql, thread, "usage", usage)
}

/// What a Harness last offered, in any Thread of the Project.
pub fn latest_offer(sql: &Connection, harness: &str) -> Result<Option<Offer>, Error> {
    let text: Option<String> = sql
        .query_row(
            "SELECT offer FROM agents_threads WHERE harness = ?1 AND offer IS NOT NULL
             ORDER BY updated_at DESC, id DESC LIMIT 1",
            params![harness],
            |row| row.get(0),
        )
        .optional()?;
    Ok(text.map(|text| serde_json::from_str(&text)).transpose()?)
}

/// When `thread` last landed here by a move, while that is kept
/// (`moving::came`).
pub fn landed_at(sql: &Connection, thread: ThreadId) -> Result<Option<i64>, Error> {
    let landed = "SELECT MAX(at) FROM agents_landed WHERE thread = ?1";
    Ok(sql.query_row(landed, params![thread], |row| row.get(0))?)
}

/// What a Thread's `held` is where nothing but its move holds its queue,
/// until it left where it was: let go by the move's last word
/// ([`crate::writer::arrived`]), and a Person's hold by them alone (#3718).
pub const HELD_BY_MOVE: i64 = 2;

/// Whether only its move holds the Thread's queue.
pub fn held_by_move(sql: &Connection, thread: ThreadId) -> Result<bool, Error> {
    Ok(sql.query_row(
        "SELECT EXISTS (SELECT 1 FROM agents_threads WHERE id = ?1 AND held = ?2)",
        params![thread, HELD_BY_MOVE],
        |row| row.get(0),
    )?)
}

/// Whether the Thread's queue waits for a Person, or for its move.
pub fn held(sql: &Connection, thread: ThreadId) -> Result<bool, Error> {
    Ok(sql
        .query_row(
            "SELECT held FROM agents_threads WHERE id = ?1",
            params![thread],
            |row| row.get(0),
        )
        .optional()?
        .unwrap_or(false))
}

pub fn set_held(sql: &Connection, thread: ThreadId, held: bool) -> Result<(), Error> {
    sql.execute(
        "UPDATE agents_threads SET held = ?2 WHERE id = ?1",
        params![thread, held],
    )?;
    Ok(())
}

/// Moves the Thread in the lists: `writer::touched`'s write alone.
pub fn touch_thread(sql: &Connection, thread: ThreadId, at: i64) -> Result<(), Error> {
    sql.execute(
        "UPDATE agents_threads SET updated_at = ?2 WHERE id = ?1",
        params![thread, at],
    )?;
    Ok(())
}

pub fn set_evidence(
    sql: &Connection,
    thread: ThreadId,
    evidence: &impl Serialize,
) -> Result<(), Error> {
    sql.execute(
        "UPDATE agents_threads SET evidence = ?2 WHERE id = ?1",
        params![thread, json(evidence)?],
    )?;
    Ok(())
}

/// The Harness's session the Thread had, if it had one.
pub fn evidence<T: DeserializeOwned>(
    sql: &Connection,
    thread: ThreadId,
) -> Result<Option<T>, Error> {
    let text: Option<String> = sql
        .query_row(
            "SELECT evidence FROM agents_threads WHERE id = ?1",
            params![thread],
            |row| row.get(0),
        )
        .optional()?
        .flatten();
    // Evidence a newer engine wrote in another shape is no evidence.
    Ok(text.and_then(|text| serde_json::from_str(&text).ok()))
}

/// A Thread's summary, then its Agent.
const THREAD: &str = "SELECT id, COALESCE(harness, ''), title, updated_at, was_title, agent,
    copy, plan, kind FROM agents_threads";

fn read_thread(row: &Row<'_>) -> rusqlite::Result<ThreadSummary> {
    Ok(ThreadSummary {
        id: row.get(0)?,
        harness: row.get(1)?,
        title: row.get(2)?,
        updated_at: row.get(3)?,
        was: row.get(4)?,
        // By its name: the list's query has it elsewhere than `THREAD`.
        copy: row.get("copy")?,
        plan: read_plan(row)?,
        // One a newer engine named otherwise is an ordinary Task.
        kind: match row.get_ref("kind")?.as_str()? {
            "arc" => TaskKind::Arc,
            _ => TaskKind::Task,
        },
        main: false,
    })
}

/// A Thread's Plan as its row keeps it. One a newer engine wrote in
/// another shape is no Plan.
fn read_plan(row: &Row<'_>) -> rusqlite::Result<Vec<TaskStep>> {
    let text: Option<String> = row.get("plan")?;
    Ok(text
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default())
}

/// Keeps what `thread`'s session was told as it opened, and the whole
/// `text` of it.
pub fn set_told(
    sql: &Connection,
    thread: ThreadId,
    told: &SessionTold,
    text: &str,
) -> Result<(), Error> {
    sql.execute(
        "INSERT INTO agents_told (thread, told, text) VALUES (?1, ?2, ?3)
         ON CONFLICT (thread) DO UPDATE SET told = ?2, text = ?3",
        params![thread, json(told)?, text],
    )?;
    Ok(())
}

/// What `thread`'s session was told as it last opened. One a newer
/// engine wrote in another shape is none.
pub fn told(sql: &Connection, thread: ThreadId) -> Result<Option<SessionTold>, Error> {
    let told = told_as(sql, thread, "told")?;
    Ok(told.and_then(|told| serde_json::from_str(&told).ok()))
}

/// The whole of what `thread`'s session was told as it last opened.
pub fn told_text(sql: &Connection, thread: ThreadId) -> Result<Option<String>, Error> {
    told_as(sql, thread, "text")
}

/// The `column` of what `thread`'s session was told, once one opened.
fn told_as(sql: &Connection, thread: ThreadId, column: &str) -> Result<Option<String>, Error> {
    let query = format!("SELECT {column} FROM agents_told WHERE thread = ?1");
    Ok(sql
        .query_row(&query, params![thread], |row| row.get(0))
        .optional()?)
}

pub fn thread(sql: &Connection, id: ThreadId) -> Result<Option<ThreadSummary>, Error> {
    Ok(sql
        .query_row(&format!("{THREAD} WHERE id = ?1"), params![id], read_thread)
        .optional()?)
}

/// The Thread `thread` was forked from, if it was.
pub fn forked_from(sql: &Connection, thread: ThreadId) -> Result<Option<ThreadId>, Error> {
    Ok(sql
        .query_row(
            "SELECT forked_from FROM agents_threads WHERE id = ?1",
            params![thread],
            |row| row.get(0),
        )
        .optional()?
        .flatten())
}

/// How the Thread's Full access was chosen; none for any other mode, or
/// for Full access from before the fence.
pub fn full_access(sql: &Connection, thread: ThreadId) -> Result<Option<Chosen>, Error> {
    let word: Option<String> = sql
        .query_row(
            "SELECT full_access FROM agents_threads WHERE id = ?1",
            params![thread],
            |row| row.get(0),
        )
        .optional()?
        .flatten();
    // A word this build does not know is no mark.
    Ok(word.and_then(|word| serde_json::from_value(serde_json::Value::String(word)).ok()))
}

pub fn set_full_access(
    sql: &Connection,
    thread: ThreadId,
    chosen: Option<Chosen>,
) -> Result<(), Error> {
    sql.execute(
        "UPDATE agents_threads SET full_access = ?2 WHERE id = ?1",
        params![thread, chosen.map(word)],
    )?;
    Ok(())
}

pub fn set_forked_from(sql: &Connection, thread: ThreadId, from: ThreadId) -> Result<(), Error> {
    sql.execute(
        "UPDATE agents_threads SET forked_from = ?2 WHERE id = ?1",
        params![thread, from],
    )?;
    Ok(())
}

/// Keeps the Copy `thread` works in, by its name (ADR 0145), as it starts:
/// a Thread's Copy never changes.
pub fn set_copy(sql: &Connection, thread: ThreadId, copy: &str) -> Result<(), Error> {
    sql.execute(
        "UPDATE agents_threads SET copy = ?2 WHERE id = ?1",
        params![thread, copy],
    )?;
    Ok(())
}

/// Keeps that the Copy `name` is this App's to settle, from `at`: it
/// makes it now, or deletes the last Thread that works in it.
pub fn keep_copy(sql: &Connection, name: &str, at: i64) -> Result<(), Error> {
    sql.execute(
        "INSERT INTO agents_copies (name, made_at) VALUES (?1, ?2)
         ON CONFLICT (name) DO UPDATE SET made_at = excluded.made_at",
        params![name, at],
    )?;
    Ok(())
}

/// Whether the Copy `name` is this App's to settle ([`keep_copy`]).
pub fn keeps_copy(sql: &Connection, name: &str) -> Result<bool, Error> {
    let mut kept = sql.prepare("SELECT 1 FROM agents_copies WHERE name = ?1")?;
    Ok(kept.exists(params![name])?)
}

/// Forgets the Copy `name`: it is gone, was never made, or was settled
/// once, and is the Project's from then on.
pub fn forget_copy(sql: &Connection, name: &str) -> Result<(), Error> {
    sql.execute("DELETE FROM agents_copies WHERE name = ?1", params![name])?;
    Ok(())
}

/// The Copies this App has had to settle since before `before`.
pub fn unsettled_copies(sql: &Connection, before: i64) -> Result<Vec<String>, Error> {
    let mut statement = sql.prepare(
        "SELECT name FROM agents_copies
         WHERE made_at < ?1
         ORDER BY made_at",
    )?;
    let names = statement.query_map(params![before], |row| row.get(0))?;
    Ok(names.collect::<Result<_, _>>()?)
}

/// How many Threads work in the Copy `copy`: a fork works where its
/// source does.
pub fn threads_in_copy(sql: &Connection, copy: &str) -> Result<usize, Error> {
    let count: i64 = sql.query_row(
        "SELECT COUNT(*) FROM agents_threads WHERE copy = ?1",
        params![copy],
        |row| row.get(0),
    )?;
    Ok(usize::try_from(count).unwrap_or_default())
}

/// The Task that leads `thread`: the Arc it was handed to last, else the one
/// whose Agent started it, if one's did.
pub fn lead_of(sql: &Connection, thread: ThreadId) -> Result<Option<ThreadId>, Error> {
    Ok(led_since(sql, thread)?.map(|(lead, _)| lead))
}

/// It ([`lead_of`]), and since when, where `thread` was handed to it.
pub fn led_since(
    sql: &Connection,
    thread: ThreadId,
) -> Result<Option<(ThreadId, Option<i64>)>, Error> {
    let led = "SELECT COALESCE(lead, parent), lead_at FROM agents_threads WHERE id = ?1";
    let led = sql.query_row(led, params![thread], |row| {
        let lead: Option<ThreadId> = row.get(0)?;
        Ok(lead.zip(Some(row.get(1)?)))
    });
    Ok(led.optional()?.flatten())
}

/// Writes that the Arc `lead` leads `thread` since `at`.
pub fn set_lead(sql: &Connection, thread: ThreadId, lead: ThreadId, at: i64) -> Result<(), Error> {
    let set = "UPDATE agents_threads SET lead = ?2, lead_at = ?3 WHERE id = ?1";
    sql.execute(set, params![thread, lead, at])?;
    Ok(())
}

/// Keeps that the Agent of `parent` started `thread` (ADR 0098, decision
/// 24), as it starts: that never changes, though who leads it may
/// ([`set_lead`]).
pub fn set_parent(sql: &Connection, thread: ThreadId, parent: ThreadId) -> Result<(), Error> {
    sql.execute(
        "UPDATE agents_threads SET parent = ?2 WHERE id = ?1",
        params![thread, parent],
    )?;
    Ok(())
}

/// Idle Threads still assigned to a removed Account, including archived
/// Threads. Queued Turns follow the new Account when they start.
pub fn idle_on(sql: &Connection, harness: &str) -> Result<Vec<ThreadId>, Error> {
    let mut statement = sql.prepare("SELECT id FROM agents_threads WHERE harness = ?1 AND NOT EXISTS (SELECT 1 FROM agents_turns WHERE thread = agents_threads.id AND state = 'running')")?;
    Ok(statement
        .query_map([harness], |row| row.get(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?)
}

/// A Thread's row: it, its Agent and who leads it ([`lead_of`]), its Plan mode, the shared
/// archive and a Person's own marks (#3425).
pub type ThreadRow = (
    ThreadSummary,
    (AgentId, Option<ThreadId>),
    bool, // Plan mode, independent of the steps in the Task's Plan.
    (Option<Archived>, Marks),
);

/// The Project's Threads' rows, the latest first, or `only` that one;
/// the latest `limit` of them and every one `person` pinned, reading no
/// more than those (#3279): each with its Agent and parent, and
/// `person`'s marks. A side chat is none of them, and has no row even as
/// `only`: it is no Task of the Project's (ADR 0209, `sides`). What the list says of each is `listing`'s.
pub fn thread_rows(
    sql: &Connection,
    only: Option<ThreadId>,
    limit: Option<u16>,
    person: Option<PersonId>,
) -> Result<Vec<ThreadRow>, Error> {
    // The Person's marks come with each row, not by a query of their own.
    let mut statement = sql.prepare(
        "SELECT id, COALESCE(harness, ''), title, updated_at, was_title, agent, COALESCE(lead, parent),
                archived, v.later, v.seen, v.pinned, v.hidden, copy, plan, kind,
                COALESCE(json_extract(settings, '$.plan'), 0)
         FROM agents_threads LEFT JOIN agents_views v ON v.thread = id AND v.person = ?3
         WHERE side_of IS NULL AND (?1 IS NULL OR id = ?1)
           AND (?2 < 0 OR v.pinned IS NOT NULL OR id IN
             (SELECT id FROM agents_threads WHERE side_of IS NULL
              ORDER BY updated_at DESC, id DESC LIMIT ?2))
         ORDER BY updated_at DESC, id DESC",
    )?;
    // -1: no limit, every row.
    let limit = limit.map_or(-1, i64::from);
    let rows = statement.query_map(params![only, limit, person], |row| {
        let agent_and_parent = (row.get(5)?, row.get(6)?);
        let marks = (maybe_column(row, 7)?, marks_at(row, 8)?);
        let plan_mode = row.get(15)?;
        Ok((read_thread(row)?, agent_and_parent, plan_mode, marks))
    })?;
    Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
}

/// The sessions of the Harnesses the Thread ran on before, by where they
/// live (ADR 0078, decision 5).
pub fn sessions<T: DeserializeOwned>(
    sql: &Connection,
    thread: ThreadId,
) -> Result<std::collections::BTreeMap<String, T>, Error> {
    let text: Option<String> = sql
        .query_row(
            "SELECT sessions FROM agents_threads WHERE id = ?1",
            params![thread],
            |row| row.get(0),
        )
        .optional()?
        .flatten();
    Ok(text
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default())
}

/// Keeps the Thread's earlier sessions, and its session now: `None` when
/// the Harness it moves to opens one of its own.
pub fn set_sessions(
    sql: &Connection,
    thread: ThreadId,
    now: Option<&impl Serialize>,
    earlier: &std::collections::BTreeMap<String, impl Serialize>,
) -> Result<(), Error> {
    let now = now.map(json).transpose()?;
    sql.execute(
        "UPDATE agents_threads SET evidence = ?2, sessions = ?3 WHERE id = ?1",
        params![thread, now, json(earlier)?],
    )?;
    Ok(())
}

/// The handoff still owed to this Thread's next Harness.
pub fn arrival<T: DeserializeOwned>(
    sql: &Connection,
    thread: ThreadId,
) -> Result<Option<T>, Error> {
    let text: Option<String> = sql.query_row(
        "SELECT arrival FROM agents_threads WHERE id = ?1",
        params![thread],
        |row| row.get(0),
    )?;
    Ok(text.map(|text| serde_json::from_str(&text)).transpose()?)
}

pub fn set_arrival(
    sql: &Connection,
    thread: ThreadId,
    arrival: Option<&impl Serialize>,
) -> Result<(), Error> {
    sql.execute(
        "UPDATE agents_threads SET arrival = ?2 WHERE id = ?1",
        params![thread, arrival.map(json).transpose()?],
    )?;
    Ok(())
}

/// Where the Thread's session was last told its Person writes from (ADR
/// 0122).
pub fn told_from(sql: &Connection, thread: ThreadId) -> Result<Option<WrittenFrom>, Error> {
    let told = sql
        .query_row(
            "SELECT told_from FROM agents_threads WHERE id = ?1",
            params![thread],
            |row| maybe_column(row, 0),
        )
        .optional()?;
    Ok(told.flatten())
}

/// Keeps where the Thread's session was told its Person writes from; none
/// for a session told nothing.
pub fn set_told_from(
    sql: &Connection,
    thread: ThreadId,
    told: Option<&WrittenFrom>,
) -> Result<(), Error> {
    let told = told.map(json).transpose()?;
    sql.execute(
        "UPDATE agents_threads SET told_from = ?2 WHERE id = ?1",
        params![thread, told],
    )?;
    Ok(())
}

/// The Agent at work in a Thread.
pub fn agent_of(sql: &Connection, thread: ThreadId) -> Result<Option<AgentId>, Error> {
    Ok(sql
        .query_row(
            "SELECT agent FROM agents_threads WHERE id = ?1",
            params![thread],
            |row| row.get(0),
        )
        .optional()?)
}

/// A Thread's title.
pub fn title(sql: &Connection, thread: ThreadId) -> Result<Option<String>, Error> {
    Ok(title_and_agent(sql, thread)?.map(|(title, _)| title))
}

/// Where `thread` went, if it left this Project for another.
pub fn went_to(sql: &Connection, thread: ThreadId) -> Result<Option<Went>, Error> {
    let left = "SELECT thread, project, machine, at FROM agents_left WHERE thread = ?1";
    Ok(sql.query_row(left, params![thread], read_went).optional()?)
}

/// A Thread's title and its Agent.
pub fn title_and_agent(
    sql: &Connection,
    thread: ThreadId,
) -> Result<Option<(String, AgentId)>, Error> {
    Ok(sql
        .query_row(
            "SELECT title, agent FROM agents_threads WHERE id = ?1",
            params![thread],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?)
}

/// Moves a Thread to the Harness entry `harness` (ADR 0078).
pub fn switch(sql: &Connection, thread: ThreadId, harness: &str) -> Result<(), Error> {
    sql.execute(
        "UPDATE agents_threads SET harness = ?2 WHERE id = ?1",
        params![thread, harness],
    )?;
    Ok(())
}

/// The place of `thread` among its Person's Arcs; none for one that is no
/// Arc.
pub fn place(sql: &Connection, thread: ThreadId) -> Result<Option<String>, Error> {
    Ok(sql
        .prepare_cached("SELECT place FROM agents_threads WHERE id = ?1")?
        .query_row(params![thread], |row| row.get(0))?)
}

/// Writes that `arc` stands at `place` among its Person's Arcs.
pub fn set_place(sql: &Connection, arc: ThreadId, place: &str) -> Result<(), Error> {
    let set = "UPDATE agents_threads SET place = ?2 WHERE id = ?1";
    sql.execute(set, params![arc, place])?;
    Ok(())
}

/// Makes a Thread of `kind` (ADR 0185), hearing the Projects in `hears`, as
/// JSON, or every one. An Arc keeps the place it has, or stands at `place`;
/// a Task has none.
pub fn set_kind(
    sql: &Connection,
    thread: ThreadId,
    kind: TaskKind,
    hears: Option<&str>,
    place: &str,
) -> Result<(), Error> {
    let arc = kind == TaskKind::Arc;
    sql.execute(
        "UPDATE agents_threads
         SET kind = ?2, hears = ?3, place = iif(?4, COALESCE(place, ?5), NULL) WHERE id = ?1",
        params![thread, word(kind), hears, arc, place],
    )?;
    if arc {
        arc_talk::mark(sql, thread)?;
    }
    Ok(())
}

/// Renames a Thread to `title`, which is settled then, keeping `was`, the
/// title it had (ADR 0077).
pub fn rename(sql: &Connection, thread: ThreadId, title: &str, was: &str) -> Result<(), Error> {
    sql.execute(
        "UPDATE agents_threads SET title = ?2, was_title = ?3 WHERE id = ?1",
        params![thread, title, was],
    )?;
    settle_title(sql, thread)
}

/// Whether a Thread's title is settled, so the engine names it no more
/// ([`crate::titles`]).
pub fn title_settled(sql: &Connection, thread: ThreadId) -> Result<bool, Error> {
    thread_json(sql, thread, "titled")
}

pub fn settle_title(sql: &Connection, thread: ThreadId) -> Result<(), Error> {
    set_thread_json(sql, thread, "titled", &true)
}

/// The Thread whose Agent this is. An Agent from before ADR 0006 may work
/// in several: the latest.
pub fn thread_of(sql: &Connection, agent: AgentId) -> Result<Option<ThreadId>, Error> {
    Ok(sql
        .prepare_cached(
            "SELECT id FROM agents_threads WHERE agent = ?1 ORDER BY updated_at DESC LIMIT 1",
        )?
        .query_row(params![agent], |row| row.get(0))
        .optional()?)
}

/// Every Arc of the Project, with its Agent, archived or not.
pub fn every_arc(sql: &Connection) -> Result<Vec<(ThreadId, AgentId)>, Error> {
    let mut statement = sql.prepare("SELECT id, agent FROM agents_threads WHERE kind = 'arc'")?;
    let rows = statement.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// Every Task of the Project, with its Agent, archived or not.
pub fn every_thread(sql: &Connection) -> Result<Vec<(ThreadId, AgentId)>, Error> {
    let mut statement = sql.prepare("SELECT id, agent FROM agents_threads")?;
    let rows = statement.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}
