//! The agents module's tables. Only this module writes them, and only
//! through these functions.

use crate::elsewhere::{Asker, Inbound, Place};
use crate::full_access::Chosen;
use crate::model::{
    AccountUse, Archived, Asking, Body, ChangedLines, Crew, CrewEnded, CrewId, CrewState, Failure,
    Image, ImageId, Item, ItemId, LISTED_MESSAGE, Lanes, Later, LatestTurn, Offer, Opener,
    PlanStep, QuestionState, SessionTold, Settings, Subagent, SubagentId, SubagentState, TaskKind,
    TaskStep, ThreadId, ThreadSummary, ToolContent, ToolStatus, TurnId, TurnState, TurnView, Usage,
    VisualId, WaitsOn, Went, WrittenFrom,
};
use crate::search;
use banda_kernel::{AgentId, Error, Participant, ProjectId, Refusal};
use rusqlite::{Connection, OptionalExtension, Row, params};
use serde::Serialize;
use serde::de::DeserializeOwned;
use std::collections::{HashMap, HashSet};

pub const MIGRATIONS: &[&str] = &[
    r#"
CREATE TABLE agents_threads (
    id TEXT PRIMARY KEY,
    agent TEXT NOT NULL,
    -- Who started it, as JSON.
    author TEXT NOT NULL,
    title TEXT NOT NULL,
    -- The Harness's session as JSON: evidence, not identity (ADR 0002,
    -- decision 7).
    evidence TEXT,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
);
CREATE INDEX agents_threads_by_agent ON agents_threads (agent, updated_at);

CREATE TABLE agents_turns (
    id TEXT PRIMARY KEY,
    thread TEXT NOT NULL REFERENCES agents_threads (id),
    agent TEXT NOT NULL,
    -- Who asked for it, as JSON.
    author TEXT NOT NULL,
    -- The message that asked for this turn.
    message TEXT NOT NULL,
    state TEXT NOT NULL,
    reason TEXT,
    created_at INTEGER NOT NULL
);
CREATE INDEX agents_turns_by_thread ON agents_turns (thread, created_at);

CREATE TABLE agents_items (
    id TEXT PRIMARY KEY,
    thread TEXT NOT NULL REFERENCES agents_threads (id),
    turn TEXT,
    author TEXT NOT NULL,
    at INTEGER NOT NULL,
    body TEXT NOT NULL
);
CREATE INDEX agents_items_by_thread ON agents_items (thread);
"#,
    r#"
-- What kind of failure ended the turn, as JSON.
ALTER TABLE agents_turns ADD COLUMN failure TEXT;
"#,
    r#"
-- What the Thread runs with, and what its Harness last offered, as JSON;
-- and what each turn was sent with. Threads from before ran in their
-- Harness's own mode and asked a Person, so they stay Supervised.
ALTER TABLE agents_threads ADD COLUMN settings TEXT;
ALTER TABLE agents_threads ADD COLUMN offer TEXT;
ALTER TABLE agents_turns ADD COLUMN settings TEXT;
UPDATE agents_threads SET settings = '{"mode":"supervised"}';
"#,
    r#"
-- How full the Agent's context in the Thread is, as JSON.
ALTER TABLE agents_threads ADD COLUMN usage TEXT;
"#,
    r#"
-- The images messages carry; their bytes are files in .banda/images/.
-- One is added before its message is sent, and belongs to that message
-- once it is.
CREATE TABLE agents_images (
    id TEXT PRIMARY KEY,
    mime TEXT NOT NULL,
    name TEXT,
    size INTEGER NOT NULL,
    -- Who added it, as JSON.
    author TEXT NOT NULL,
    added_at INTEGER NOT NULL,
    item TEXT REFERENCES agents_items (id)
);
CREATE INDEX agents_images_by_item ON agents_images (item);
"#,
    r#"
-- The Thread's queue waits for a Person: a stop or a restart held it.
ALTER TABLE agents_threads ADD COLUMN held INTEGER NOT NULL DEFAULT 0;
"#,
    r#"
-- A Thread names its Harness; the module fills it in for older Threads
-- from their Agents' files (ADR 0006).
ALTER TABLE agents_threads ADD COLUMN harness TEXT;
"#,
    r#"
-- When each turn began to run and when it ended, so a Thread can say how
-- long the Agent worked (ADR 0010, decision 4). Older turns have neither.
ALTER TABLE agents_turns ADD COLUMN started_at INTEGER;
ALTER TABLE agents_turns ADD COLUMN ended_at INTEGER;
"#,
    r#"
-- Who opened each turn (ADR 0018, decision 2). A turn from
-- before was the Agent's own when its message is a notice from Banda, and
-- its Person's otherwise.
ALTER TABLE agents_turns ADD COLUMN opener TEXT NOT NULL DEFAULT 'person';
UPDATE agents_turns SET opener = 'by_itself' WHERE message IN
    (SELECT id FROM agents_items WHERE json_extract(body, '$.kind') = 'notice');
"#,
    r#"
-- The other Thread of a turn another Thread's Agent opened (ADR 0019,
-- decision 4): the one that asked, for 'asked'; the one that answers, for
-- 'answered'. NULL for every other turn.
ALTER TABLE agents_turns ADD COLUMN from_thread TEXT;
"#,
    r#"
-- The ID the Harness gave each reply's message, which a fork of its
-- session goes to (ADR 0027).
ALTER TABLE agents_items ADD COLUMN harness_message TEXT;
"#,
    r#"
-- The Thread a Thread was forked from (ADR 0027, decision 3).
ALTER TABLE agents_threads ADD COLUMN forked_from TEXT;
"#,
    r#"
-- A Thread runs one turn at a time (ADR 0018, decision 2). A Thread that
-- ran two, as the Agent's own turn beside one the outbox ran, keeps the
-- latter, and the other was cut short.
UPDATE agents_turns
SET state = 'interrupted', reason = 'Banda stopped while the Agent worked.',
    ended_at = COALESCE(started_at, created_at)
WHERE state = 'running' AND id NOT IN (
    SELECT id FROM (
        SELECT id, ROW_NUMBER() OVER (
            PARTITION BY thread
            ORDER BY opener = 'by_itself', created_at DESC, id DESC
        ) AS kept
        FROM agents_turns WHERE state = 'running'
    ) WHERE kept = 1
);
CREATE UNIQUE INDEX agents_turns_one_running ON agents_turns (thread)
    WHERE state = 'running';
"#,
    r#"
-- A running turn was asked to stop: by a Person, or by Banda for a
-- message its Harness cannot take while it works (ADR 0018, decision 3).
ALTER TABLE agents_turns ADD COLUMN stopping INTEGER NOT NULL DEFAULT 0;
"#,
    r#"
-- What the turn's Agent tells its Person when it ends (ADR 0057).
ALTER TABLE agents_turns ADD COLUMN note TEXT;
"#,
    r#"
-- The notices another module posted for the Thread's Agent, as git's
-- after a commit from the Thread's card, and the message whose prompt
-- took them: NULL until one did, which sends them again in each of its
-- turns.
CREATE TABLE agents_notices (
    item TEXT PRIMARY KEY,
    thread TEXT NOT NULL,
    taken_by TEXT
);
CREATE INDEX agents_notices_untaken ON agents_notices (thread)
    WHERE taken_by IS NULL;
CREATE INDEX agents_notices_taken ON agents_notices (taken_by)
    WHERE taken_by IS NOT NULL;
"#,
    r#"
-- The Thread's latest snooze, as JSON (ADR 0074).
ALTER TABLE agents_threads ADD COLUMN snooze TEXT;
"#,
    r#"
-- The Thread's title before its Person last renamed it (ADR 0077).
ALTER TABLE agents_threads ADD COLUMN was_title TEXT;
"#,
    r#"
-- The Harness entry, the account, each turn ran on, kept as it starts
-- (ADR 0078, decision 2).
ALTER TABLE agents_turns ADD COLUMN harness TEXT;
"#,
    r#"
-- How a Thread's Full access was chosen (ADR 0083): 'fenced' where the
-- fence held whole, 'unfenced' by its Person where it did not. NULL for
-- any other mode, and for Full access from before the fence.
ALTER TABLE agents_threads ADD COLUMN full_access TEXT;
"#,
    r#"
-- When its Person archived the Thread, as JSON (ADR 0096): its host
-- keeps it beside the Later, as each window kept it before.
ALTER TABLE agents_threads ADD COLUMN archived TEXT;
"#,
    r#"
-- The latest ended turn of the Thread its Person saw (ADR 0096), beside
-- the archive; a rewind that takes that turn out clears it.
ALTER TABLE agents_threads ADD COLUMN seen TEXT;
-- When its Person last took a mark off the Thread by hand, unread or
-- unarchived: a window's old marks moved after leave it as they chose.
ALTER TABLE agents_threads ADD COLUMN cleared_at INTEGER;
"#,
    r#"
-- A snooze is called Later now (ADR 0098, decision 28).
ALTER TABLE agents_threads RENAME COLUMN snooze TO later;
"#,
    r#"
-- The sessions of each Harness the Thread ran on but its own now, by
-- where they live, as JSON: a Thread that goes back to one goes on with
-- it (ADR 0078, decision 5).
ALTER TABLE agents_threads ADD COLUMN sessions TEXT;
"#,
    r#"
-- A handoff is pending until its first ordinary prompt succeeds. A failed
-- attempt, a slash command or a restart must not consume its history.
ALTER TABLE agents_threads ADD COLUMN arrival TEXT;
"#,
    r#"
-- A Thread's sub-agents, each a lane of it (ADR 0103, decision 8): the
-- turn it started in, its root's for a nested one; the lane that started
-- it; its anchor, the entry where it shows; and its own words and state.
-- `stopping` is unused: Banda stops no sub-agent (ADR 0103, call 11), so
-- nothing writes it.
-- `evidence` is the Harness's child session, as JSON (ADR 0002, decision
-- 7): a Thread keeps one lane for each.
CREATE TABLE agents_subagents (
    id TEXT PRIMARY KEY,
    thread TEXT NOT NULL,
    turn TEXT NOT NULL,
    parent TEXT,
    item TEXT NOT NULL,
    title TEXT NOT NULL,
    role TEXT,
    model TEXT,
    state TEXT NOT NULL,
    why TEXT,
    can_stop INTEGER NOT NULL DEFAULT 0,
    stopping TEXT,
    started_at INTEGER NOT NULL,
    ended_at INTEGER,
    prompt TEXT,
    report TEXT,
    evidence TEXT
);
CREATE UNIQUE INDEX agents_subagents_by_evidence ON agents_subagents (thread, evidence)
    WHERE evidence IS NOT NULL;
CREATE INDEX agents_subagents_by_thread ON agents_subagents (thread);

-- The lane an entry is of; NULL for the Thread's own. A lane's Question
-- is the Thread's, NULL here, and names its lane in its body.
ALTER TABLE agents_items ADD COLUMN sub TEXT;
CREATE INDEX agents_items_by_sub ON agents_items (sub) WHERE sub IS NOT NULL;
"#,
    r#"
-- How many lines each turn's tool calls changed, with its sub-agents'
-- edits (ADR 0103, decision 8), as JSON, kept as it ends so the list says
-- it without reading its diffs again (ADR 0098, decision 8). NULL when it
-- changed none, and for turns that ended before.
ALTER TABLE agents_turns ADD COLUMN changed_lines TEXT;
"#,
    r#"
-- The Thread whose Agent started the Thread through Banda: its parent
-- (ADR 0098, decision 24). A Thread from before takes it from its
-- `author`, who wrote its `thread.started` too, when that is the Agent
-- of another Thread: the latest, as `thread_of` finds it. A fork is no
-- one's child.
ALTER TABLE agents_threads ADD COLUMN parent TEXT;
UPDATE agents_threads SET parent = (
    SELECT p.id FROM agents_threads p
    WHERE p.agent = json_extract(agents_threads.author, '$.id')
      AND p.id != agents_threads.id
    ORDER BY p.updated_at DESC, p.id DESC LIMIT 1
)
WHERE forked_from IS NULL AND json_extract(author, '$.kind') = 'agent';
"#,
    r#"
-- The messages a Person searches (ADR 0098, decision 17): each message's
-- text, its Person's and its Agents', under its item's rowid, and the
-- item's ID beside it (`search.rs`). The tokenizer folds case in every
-- script, and Latin accents.
CREATE VIRTUAL TABLE agents_search USING fts5(
    text, item UNINDEXED, tokenize = 'unicode61 remove_diacritics 2'
);
-- How far the index came with the messages written before it: those
-- with a rowid below this are not in it yet; 0 once none is left.
CREATE TABLE agents_backfill (below INTEGER NOT NULL);
INSERT INTO agents_backfill SELECT COALESCE(MAX(rowid), 0) + 1 FROM agents_items;
"#,
    r#"
-- A Thread's Crews (ADR 0103, decisions 2, 9 and 10): the turn it started
-- in, its anchor, Claude's task and run it is, as raw frames name them;
-- its script's title, description and phases, and its agents, as JSON;
-- its state, and what it gave back. `went_on` is the turn Claude went on
-- with by itself after it ended.
CREATE TABLE agents_crews (
    id TEXT PRIMARY KEY,
    thread TEXT NOT NULL,
    turn TEXT NOT NULL,
    item TEXT NOT NULL,
    task TEXT NOT NULL,
    run TEXT,
    title TEXT NOT NULL,
    description TEXT,
    phases TEXT NOT NULL,
    agents TEXT NOT NULL,
    state TEXT NOT NULL,
    why TEXT,
    started_at INTEGER NOT NULL,
    ended_at INTEGER,
    tokens INTEGER,
    log TEXT,
    script TEXT,
    result TEXT,
    went_on TEXT
);
CREATE UNIQUE INDEX agents_crews_by_task ON agents_crews (thread, task);
CREATE INDEX agents_crews_by_state ON agents_crews (state);

-- A lane's Crew and phase, whether it runs in the background, and the
-- tool use that launched it, which ties it to Claude's raw frames.
ALTER TABLE agents_subagents ADD COLUMN crew TEXT;
ALTER TABLE agents_subagents ADD COLUMN phase INTEGER;
ALTER TABLE agents_subagents ADD COLUMN background INTEGER NOT NULL DEFAULT 0;
ALTER TABLE agents_subagents ADD COLUMN launch TEXT;

-- The Crew a call of the Thread's is, as one of its agents made it between
-- turns: it ends as the Crew ends.
ALTER TABLE agents_items ADD COLUMN crew TEXT;
CREATE INDEX agents_items_by_crew ON agents_items (crew) WHERE crew IS NOT NULL;
"#,
    r#"
-- Where the Person wrote a message from, as JSON (ADR 0122): their
-- window's machine, and whether it was the Task's. NULL when no window
-- said, and for every item but a Person's message. And the one the
-- Thread's session was last told of: NULL while it was told of none.
ALTER TABLE agents_items ADD COLUMN written_from TEXT;
ALTER TABLE agents_threads ADD COLUMN told_from TEXT;
"#,
    r#"
-- The Copy of its Project's folder a Thread works in, by its name (ADR
-- 0145): kept as it starts, it stays. NULL for one that works in the
-- Project's folder, as every Thread from before did.
ALTER TABLE agents_threads ADD COLUMN copy TEXT;
"#,
    r#"
-- The Copies this App has to settle, by name (ADR 0145, decision 5): one
-- it makes, written before its folder is and until its Thread is, and
-- one whose last Thread it deletes, until its folder went or was kept.
-- One left here, as the engine stopped meanwhile, is found as the
-- Project opens. A Copy made by hand is never here.
CREATE TABLE agents_copies (
    name TEXT PRIMARY KEY,
    made_at INTEGER NOT NULL
);
"#,
    r#"
-- Where each Task that left this Project went (ADR 0150, decision 7): a
-- window that was closed as it moved asks as it next opens, and puts
-- its Panes again there. The row goes as the Task comes back.
CREATE TABLE agents_left (
    thread TEXT PRIMARY KEY,
    project TEXT NOT NULL,
    machine TEXT,
    at INTEGER NOT NULL
);
"#,
    r#"
-- A Thread's Plan (ADR 0163): the steps of its work as its Agent keeps
-- them, as JSON. NULL while it has none.
ALTER TABLE agents_threads ADD COLUMN plan TEXT;
"#,
    r#"
-- What each Task waits on (ADR 0159, decision 2): a subject of an App's
-- facts, in that App's own words, as a pull request's address. News of
-- it is told the Task's Agent.
CREATE TABLE agents_waits (
    thread TEXT NOT NULL,
    source TEXT NOT NULL,
    subject TEXT NOT NULL,
    set_at INTEGER NOT NULL,
    PRIMARY KEY (thread, source, subject)
);
CREATE INDEX agents_waits_on ON agents_waits (source, subject);
"#,
    r#"
-- The turn a Thread's Plan was last kept in (ADR 0163): its Agent is
-- reminded of a Plan a later turn ended without. NULL once it was
-- reminded, and for a Plan kept before this was.
ALTER TABLE agents_threads ADD COLUMN plan_turn TEXT;
"#,
    r#"
-- Who of another Project of this machine wrote a turn's message: the
-- Task that asked, with the chain of those that wait for it, or the one
-- that answers (ADR 0166, `elsewhere.rs`), as JSON; for one that
-- answers, the turn whose answer it is, kept once.
CREATE TABLE agents_askers (
    turn TEXT PRIMARY KEY,
    asker TEXT NOT NULL,
    answers TEXT UNIQUE
);
"#,
    r#"
-- The Tasks of other Projects of this machine that wait for a turn of a
-- Task of this one to end (ADR 0166, decision 5; `elsewhere.rs`): told
-- once, and then no longer kept.
CREATE TABLE agents_watchers (
    thread TEXT NOT NULL,
    project TEXT NOT NULL,
    watcher TEXT NOT NULL,
    PRIMARY KEY (thread, project, watcher)
);
"#,
    r#"
-- The messages of other Projects' Agents that wait for the Person's yes
-- (ADR 0166, decision 3; `elsewhere.rs`): each by the Question that
-- asks for it, with who wrote it, as JSON, until it is answered.
CREATE TABLE agents_held (
    item TEXT PRIMARY KEY,
    thread TEXT NOT NULL,
    held TEXT NOT NULL,
    at INTEGER NOT NULL
);
"#,
    r#"
-- Where a Thread stands for its Person, as the engine last said it by
-- `thread.stands` (ADR 0169), as JSON: a change is said once. NULL until
-- it was said of.
ALTER TABLE agents_threads ADD COLUMN stands TEXT;
"#,
    r#"
-- What a wait is called where it shows, in its App's words, as a pull request's number
-- (ADR 0168, decision 5). NULL for one kept before this was.
ALTER TABLE agents_waits ADD COLUMN label TEXT;
"#,
    r#"
-- What this Project does with a message from an Agent of a Project its
-- Person has not trusted (ADR 0166, decision 3), as JSON: `accept`,
-- `hold` or `refuse`. The row of project '' says it for every such
-- Project, and none is `hold`; a row of a Project's ID says it for that
-- one, as its Person's "always from this Project" does.
CREATE TABLE agents_inbound (
    project TEXT PRIMARY KEY,
    says TEXT NOT NULL
);
"#,
    r#"
-- How long a wait lasts with no news of its subject, and until when by now, both in
-- milliseconds (ADR 0168, decision 6). One kept before this was lasts a day from here:
-- what news came of it before was not kept.
ALTER TABLE agents_waits ADD COLUMN lasts INTEGER;
ALTER TABLE agents_waits ADD COLUMN until INTEGER;
UPDATE agents_waits SET lasts = 86400000,
    until = CAST(strftime('%s', 'now') AS INTEGER) * 1000 + 86400000;
"#,
    r#"
-- What the engine last said a Person may do in the Thread, by the fact
-- `thread.can` (ADR 0170, decision 2), so it says only what changed.
ALTER TABLE agents_threads ADD COLUMN said TEXT;
"#,
    r#"
-- What a Thread's session was told of Banda as it last opened (ADR 0165,
-- decision 6): as its details name it, as JSON, and the whole text. Apart
-- from the Thread's row, which each of its entries writes again.
CREATE TABLE agents_told (
    thread TEXT PRIMARY KEY,
    told TEXT NOT NULL,
    text TEXT NOT NULL
);
"#,
    r#"
-- A Thread's questions, found without reading its every item: the list of
-- Tasks asks each Thread for its open ones. The query names the kind in
-- these words, or the index is not taken.
CREATE INDEX agents_items_questions ON agents_items (thread)
    WHERE json_extract(body, '$.kind') = 'question';
"#,
    r#"
-- The asking Task's entry of what asked a turn (ADR 0166, decision 11).
CREATE TABLE agents_sent (
    turn TEXT PRIMARY KEY,
    item TEXT NOT NULL
);
"#,
    r#"
-- A turn a restart cut, which Banda went on with once (ADR 0018,
-- decision 4, amended): a restart that cuts it again leaves it cut.
ALTER TABLE agents_turns ADD COLUMN restarted INTEGER NOT NULL DEFAULT 0;
"#,
    // A row while the engine drains before a restart (`queue.rs`).
    "CREATE TABLE agents_drains (since INTEGER NOT NULL);",
    r#"
-- The answers of other Projects' Tasks that came for a Task of this one
-- (ADR 0166, decision 3; `elsewhere.rs`), each by the turn it answers:
-- one held or not let in opens no turn, and is taken once all the same.
CREATE TABLE agents_answers (turn TEXT PRIMARY KEY, thread TEXT NOT NULL);
INSERT INTO agents_answers SELECT a.answers, t.thread FROM agents_askers a
    JOIN agents_turns t ON t.id = a.turn WHERE a.answers IS NOT NULL;
"#,
    // A Task's kind (ADR 0185): an ordinary one, or an Arc.
    "ALTER TABLE agents_threads ADD COLUMN kind TEXT NOT NULL DEFAULT 'task';",
    "DELETE FROM agents_answers WHERE thread IN (SELECT thread FROM agents_left) AND thread NOT IN (SELECT id FROM agents_threads);", // what Tasks that left took before they took it along (#3142)
    // What an Arc hears, and what it was woken for once (`arcs.rs`, `wakes.rs`).
    "ALTER TABLE agents_threads ADD COLUMN hears TEXT; CREATE TABLE agents_woken (arc TEXT NOT NULL, task TEXT NOT NULL, cause TEXT NOT NULL, mark TEXT NOT NULL, at INTEGER NOT NULL, PRIMARY KEY (arc, task, cause, mark));",
    // A turn's items, as an Arc's unread are read by the turns after its
    // `seen` (ADR 0187, decision 8).
    "CREATE INDEX agents_items_by_turn ON agents_items (turn);",
    "ALTER TABLE agents_threads ADD COLUMN main INTEGER NOT NULL DEFAULT 0;", // the Person's main Arc (ADR 0187; `arcs.rs`)
    "ALTER TABLE agents_threads ADD COLUMN pinned INTEGER;", // when its Person pinned the Task (#3205; `marks.rs`)
    "ALTER TABLE agents_turns ADD COLUMN news TEXT;", // the wait whose news opened the turn, by its label (#3300; `waits.rs`)
];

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
        sql.prepare("SELECT thread, project, machine FROM agents_left ORDER BY at, rowid")?;
    let rows = statement.query_map([], |row| {
        Ok(Went {
            thread: row.get(0)?,
            to: row.get(1)?,
            machine: row.get(2)?,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

pub(crate) fn json<T: Serialize>(value: &T) -> Result<String, Error> {
    Ok(serde_json::to_string(value)?)
}

fn unreadable(index: usize, error: serde_json::Error) -> rusqlite::Error {
    rusqlite::Error::FromSqlConversionFailure(index, rusqlite::types::Type::Text, Box::new(error))
}

pub(crate) fn column<T: DeserializeOwned>(row: &Row<'_>, index: usize) -> rusqlite::Result<T> {
    let text: String = row.get(index)?;
    serde_json::from_str(&text).map_err(|e| unreadable(index, e))
}

/// A JSON column that may hold nothing.
fn maybe_column<T: DeserializeOwned>(row: &Row<'_>, index: usize) -> rusqlite::Result<Option<T>> {
    let text: Option<String> = row.get(index)?;
    let value = text.map(|text| serde_json::from_str(&text));
    value.transpose().map_err(|e| unreadable(index, e))
}

/// A turn's state or opener as its table keeps it: the word serde gives.
pub(crate) fn word<T: Serialize>(value: T) -> String {
    serde_json::to_value(value)
        .ok()
        .and_then(|v| v.as_str().map(str::to_owned))
        .unwrap_or_default()
}

fn word_of<T: DeserializeOwned>(row: &Row<'_>, index: usize) -> rusqlite::Result<T> {
    let word: String = row.get(index)?;
    serde_json::from_value(serde_json::Value::String(word)).map_err(|e| unreadable(index, e))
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
fn thread_json<T: DeserializeOwned + Default>(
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

fn set_thread_json<T: Serialize>(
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

/// The Thread's latest Later, asleep or woken (ADR 0074).
pub fn later(sql: &Connection, thread: ThreadId) -> Result<Option<Later>, Error> {
    thread_json(sql, thread, "later")
}

pub fn set_later(sql: &Connection, thread: ThreadId, later: &Later) -> Result<(), Error> {
    set_thread_json(sql, thread, "later", later)
}

/// When its Person archived the Thread, unless it left Archive since
/// (ADR 0096).
pub fn archived(sql: &Connection, thread: ThreadId) -> Result<Option<Archived>, Error> {
    thread_json(sql, thread, "archived")
}

/// Marks the Thread archived, or with none, not. Archived, it loses its
/// pin, as what is put away is not kept at hand (#3205). Its `updated_at`
/// stays: a mark moves it nowhere in a list.
pub fn set_archived(
    sql: &Connection,
    thread: ThreadId,
    archived: Option<Archived>,
) -> Result<(), Error> {
    sql.execute(
        "UPDATE agents_threads
         SET archived = ?2, pinned = CASE WHEN ?2 IS NULL THEN pinned END WHERE id = ?1",
        params![thread, archived.as_ref().map(json).transpose()?],
    )?;
    Ok(())
}

/// Pins the Thread from `at`, or with none, takes its pin off; one pinned
/// already keeps its moment. Whether it changed.
pub fn set_pinned(sql: &Connection, thread: ThreadId, at: Option<i64>) -> Result<bool, Error> {
    let sets = "UPDATE agents_threads SET pinned = ?2 WHERE id = ?1 AND (pinned IS NULL) = (?2 IS NOT NULL)";
    Ok(sql.execute(sets, params![thread, at])? == 1)
}

/// The latest ended turn of the Thread its Person saw (ADR 0096).
pub fn seen(sql: &Connection, thread: ThreadId) -> Result<Option<TurnId>, Error> {
    Ok(sql
        .query_row(
            "SELECT seen FROM agents_threads WHERE id = ?1",
            params![thread],
            |row| row.get(0),
        )
        .optional()?
        .flatten())
}

/// Marks the turn of the Thread its Person saw, or with none, that they
/// saw none. Its `updated_at` stays: a mark moves it nowhere in a list.
pub fn set_seen(sql: &Connection, thread: ThreadId, turn: Option<TurnId>) -> Result<(), Error> {
    sql.execute(
        "UPDATE agents_threads SET seen = ?2 WHERE id = ?1",
        params![thread, turn],
    )?;
    Ok(())
}

/// Whether its Person took a mark off the Thread by hand: what a window
/// kept of it before is theirs no longer (#853).
pub fn cleared(sql: &Connection, thread: ThreadId) -> Result<bool, Error> {
    Ok(sql
        .query_row(
            "SELECT cleared_at IS NOT NULL FROM agents_threads WHERE id = ?1",
            params![thread],
            |row| row.get(0),
        )
        .optional()?
        .unwrap_or(false))
}

/// Keeps that its Person took a mark off the Thread by hand, at `at`.
pub fn set_cleared(sql: &Connection, thread: ThreadId, at: i64) -> Result<(), Error> {
    sql.execute(
        "UPDATE agents_threads SET cleared_at = ?2 WHERE id = ?1",
        params![thread, at],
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

/// Keeps what an image a message will carry is, and who added it.
pub fn attach_image(
    sql: &Connection,
    image: &Image,
    author: Participant,
    at: i64,
) -> Result<(), Error> {
    sql.execute(
        "INSERT INTO agents_images (id, mime, name, size, author, added_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![
            image.id,
            image.mime,
            image.name,
            image.size,
            json(&author)?,
            at
        ],
    )?;
    Ok(())
}

/// Lets go of the images added before `before` that no message carried,
/// and answers which they were.
pub fn drop_unsent_images(sql: &Connection, before: i64) -> Result<Vec<ImageId>, Error> {
    let mut dropped = sql.prepare(
        "DELETE FROM agents_images WHERE item IS NULL AND added_at < ?1
         AND NOT EXISTS (
           SELECT 1 FROM agents_items, json_each(agents_items.body, '$.images') AS image
           WHERE json_extract(image.value, '$.id') = agents_images.id
         )
         AND NOT EXISTS (
           SELECT 1 FROM agents_items, json_each(agents_items.body, '$.content') AS part
           WHERE json_extract(part.value, '$.kind') = 'image'
             AND json_extract(part.value, '$.image.id') = agents_images.id
         ) RETURNING id",
    )?;
    let ids = dropped.query_map(params![before], |row| row.get(0))?;
    Ok(ids.collect::<Result<_, _>>()?)
}

/// Every image the Project keeps.
pub fn image_ids(sql: &Connection) -> Result<HashSet<ImageId>, Error> {
    let mut all = sql.prepare("SELECT id FROM agents_images")?;
    let ids = all.query_map([], |row| row.get(0))?;
    Ok(ids.collect::<Result<_, _>>()?)
}

/// Every Visual an item of the Project names (ADR 0037).
pub fn visual_ids(sql: &Connection) -> Result<HashSet<VisualId>, Error> {
    let mut named = sql.prepare(
        "SELECT json_extract(body, '$.visual') FROM agents_items \
         WHERE json_extract(body, '$.kind') = 'visual'",
    )?;
    let ids = named.query_map([], |row| row.get(0))?;
    Ok(ids.collect::<Result<_, _>>()?)
}

/// The images `author` added for a message and no message carries yet, in
/// the order given.
pub fn unsent_images(
    sql: &Connection,
    ids: &[ImageId],
    author: Participant,
) -> Result<Vec<Image>, Error> {
    let mut images = Vec::with_capacity(ids.len());
    for id in ids {
        let found = sql
            .query_row(
                "SELECT mime, name, size, author, item FROM agents_images WHERE id = ?1",
                params![id],
                |row| {
                    Ok((
                        Image {
                            id: *id,
                            mime: row.get(0)?,
                            name: row.get(1)?,
                            size: row.get(2)?,
                        },
                        column::<Participant>(row, 3)?,
                        row.get::<_, Option<ItemId>>(4)?,
                    ))
                },
            )
            .optional()?;
        let Some((image, added_by, carried)) = found else {
            return Err(
                Refusal::not_found("An image this message carries is gone. Add it again.").into(),
            );
        };
        if added_by != author || carried.is_some() {
            return Err(Refusal::invalid("This message cannot carry that image.").into());
        }
        images.push(image);
    }
    Ok(images)
}

/// Gives `item` its images.
pub fn carry_images(sql: &Connection, images: &[Image], item: ItemId) -> Result<(), Error> {
    for image in images {
        sql.execute(
            "UPDATE agents_images SET item = ?2 WHERE id = ?1",
            params![image.id, item],
        )?;
    }
    Ok(())
}

/// Keep tool images in the same ledger as message images, linked to the
/// tool item so ordinary attachment sweeps do not remove them.
pub fn tool_images(
    sql: &Connection,
    content: &[ToolContent],
    item: ItemId,
    author: Participant,
    at: i64,
) -> Result<(), Error> {
    // A content update replaces the previous result. Its images wait a
    // day like unused attachments; references in surviving forks protect
    // them during the sweep.
    sql.execute(
        "UPDATE agents_images SET item = NULL, added_at = ?2 WHERE item = ?1",
        params![item, at],
    )?;
    for part in content {
        if let ToolContent::Image { image } = part {
            attach_image(sql, image, author, at)?;
            carry_images(sql, std::slice::from_ref(image), item)?;
        }
    }
    Ok(())
}

/// An image's kind, if the Project keeps it.
pub fn image_kind(sql: &Connection, id: ImageId) -> Result<Option<String>, Error> {
    Ok(sql
        .query_row(
            "SELECT mime FROM agents_images WHERE id = ?1",
            params![id],
            |row| row.get(0),
        )
        .optional()?)
}

/// Marks `turn` as one a restart cut, which Banda goes on with once.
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
             AND state IN ('queued', 'running') ORDER BY created_at DESC LIMIT 1",
            params![thread],
            |row| row.get(0),
        )
        .optional()?)
}

/// Whether the Thread's queue waits for a Person.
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

/// How many messages `?1`'s own Agent wrote its Person in the turns
/// after the one they saw, in the order `seen` moves by (`rowid`), or in
/// its latest turn that began if none is seen (ADR 0187, decision 8). A
/// turn another Task asked writes there, not to the Person: none of it
/// counts.
const UNREAD: &str = "SELECT COUNT(*) FROM agents_threads a
    JOIN agents_turns t ON t.thread = a.id
    JOIN agents_items i ON i.turn = t.id
    WHERE a.id = ?1 AND t.opener <> 'asked'
      AND CASE WHEN a.seen IS NULL
          THEN t.rowid = (SELECT MAX(rowid) FROM agents_turns WHERE thread = ?1
              AND state NOT IN ('queued', 'withdrawn') AND opener <> 'asked')
          ELSE t.rowid > (SELECT rowid FROM agents_turns WHERE id = a.seen)
      END
      AND i.sub IS NULL
      AND json_extract(i.author, '$.kind') = 'agent'
      AND json_extract(i.author, '$.id') = a.agent
      AND json_extract(i.body, '$.kind') = 'message'";

/// Of an Arc, the messages its Person has not read ([`UNREAD`]).
pub fn unread(sql: &Connection, arc: ThreadId) -> Result<u32, Error> {
    Ok(sql
        .prepare_cached(UNREAD)?
        .query_row(params![arc], |row| row.get(0))?)
}

/// A Thread's summary, then its Agent.
const THREAD: &str = "SELECT id, COALESCE(harness, ''), title, updated_at, was_title, agent,
    copy, plan, kind, main FROM agents_threads";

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
        main: row.get("main")?,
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

/// What `turn` runs with, changed as it starts.
pub fn set_turn_settings(sql: &Connection, turn: TurnId, settings: &Settings) -> Result<(), Error> {
    sql.execute(
        "UPDATE agents_turns SET settings = ?2 WHERE id = ?1",
        params![turn, json(settings)?],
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

/// Keeps that the Agent of `parent` started `thread` (ADR 0098, decision
/// 24), as it starts: a Thread's parent never changes.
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

/// A Thread's row: it, its Agent and parent, and the Person's marks.
pub type ThreadRow = (
    ThreadSummary,
    (AgentId, Option<ThreadId>),
    (Option<Later>, Option<TurnId>, Option<Archived>, Option<i64>),
);

/// The Project's Threads' rows, the latest first, or `only` that one;
/// the latest `limit` of them and every pinned one, reading no more than
/// those (#3279): each with its Agent and parent, and the Person's marks
/// (`later`, `seen`, `archived`, `pinned`).
/// What the list says of each is `listing`'s.
pub fn thread_rows(
    sql: &Connection,
    only: Option<ThreadId>,
    limit: Option<u16>,
) -> Result<Vec<ThreadRow>, Error> {
    // The Person's marks come with each row, not by a query of their own.
    let mut statement = sql.prepare(
        "SELECT id, COALESCE(harness, ''), title, updated_at, was_title, agent, later,
                seen, archived, parent, copy, plan, kind, main, pinned
         FROM agents_threads WHERE (?1 IS NULL OR id = ?1)
           AND (?2 < 0 OR pinned IS NOT NULL OR id IN
             (SELECT id FROM agents_threads ORDER BY updated_at DESC, id DESC LIMIT ?2))
         ORDER BY updated_at DESC, id DESC",
    )?;
    // -1: no limit, every row.
    let limit = limit.map_or(-1, i64::from);
    let rows = statement.query_map(params![only, limit], |row| {
        let marks = (
            maybe_column(row, 6)?,
            row.get(7)?,
            maybe_column(row, 8)?,
            row.get(14)?,
        );
        Ok((read_thread(row)?, (row.get(5)?, row.get(9)?), marks))
    })?;
    Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
}

/// One turn, with what running it needs.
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
}

impl Turn {
    /// The Thread that waits for this turn's answer, if one does.
    pub fn answers(&self) -> Option<ThreadId> {
        (self.from_thread).filter(|_| !Opener::NO_REPLY.contains(&self.opener))
    }
}

/// A turn, with the settings it runs with: its Thread's when it was sent.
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
          from_thread)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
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
            turn.from_thread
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

const TURN: &str =
    "SELECT id, thread, agent, message, state, opener, from_thread, stopping FROM agents_turns";

fn read_turn(row: &Row<'_>) -> rusqlite::Result<Turn> {
    Ok(Turn {
        id: row.get(0)?,
        thread: row.get(1)?,
        agent: row.get(2)?,
        message: row.get(3)?,
        state: word_of(row, 4)?,
        opener: word_of(row, 5)?,
        from_thread: row.get(6)?,
        stopping: row.get(7)?,
    })
}

pub fn turn(sql: &Connection, id: TurnId) -> Result<Option<Turn>, Error> {
    Ok(sql
        .query_row(&format!("{TURN} WHERE id = ?1"), params![id], read_turn)
        .optional()?)
}

/// The Thread's turns in `state`, in the order they were sent.
pub fn turns_in(sql: &Connection, thread: ThreadId, state: TurnState) -> Result<Vec<Turn>, Error> {
    let mut statement = sql.prepare(&format!(
        "{TURN} WHERE thread = ?1 AND state = ?2 ORDER BY created_at, id"
    ))?;
    let rows = statement.query_map(params![thread, word(state)], read_turn)?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// Every Thread's turns that run.
pub fn every_running(sql: &Connection) -> Result<Vec<Turn>, Error> {
    let mut statement = sql.prepare(&format!("{TURN} WHERE state = ?1"))?;
    let rows = statement.query_map(params![word(TurnState::Running)], read_turn)?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// The Thread's turn that runs, if one does.
pub fn running(sql: &Connection, thread: ThreadId) -> Result<Option<Turn>, Error> {
    Ok(turns_in(sql, thread, TurnState::Running)?.pop())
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
        "{TURN} WHERE message = ?1 AND state != ?2 ORDER BY created_at, id"
    ))?;
    let withdrawn = word(TurnState::Withdrawn);
    let rows = statement.query_map(params![message, withdrawn], read_turn)?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// Who opened each of `thread`'s latest turns, and how it stands, the
/// newest first, `most` at most; those taken back left out.
pub fn latest_openers(
    sql: &Connection,
    thread: ThreadId,
    most: usize,
) -> Result<Vec<(Opener, TurnState)>, Error> {
    let mut statement = sql.prepare_cached(
        "SELECT opener, state FROM agents_turns WHERE thread = ?1 AND state != ?2
         ORDER BY created_at DESC, rowid DESC LIMIT ?3",
    )?;
    let withdrawn = word(TurnState::Withdrawn);
    let rows = statement.query_map(params![thread, withdrawn, most as i64], |row| {
        Ok((word_of(row, 0)?, word_of(row, 1)?))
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
    let ended = !matches!(state, TurnState::Queued | TurnState::Running);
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

/// The states of a turn that has not ended, or never began: one that
/// waits, or that a Person took back. A Person sees any other settled.
fn unended() -> [String; 3] {
    [TurnState::Queued, TurnState::Running, TurnState::Withdrawn].map(word)
}

/// Where `turn` stands among `thread`'s turns, if it is one of them and
/// it ended: what a Person's seen may name (ADR 0096, decision 2).
pub fn ended_turn(sql: &Connection, thread: ThreadId, turn: TurnId) -> Result<Option<i64>, Error> {
    let [queued, running, withdrawn] = unended();
    Ok(sql
        .query_row(
            "SELECT rowid FROM agents_turns
             WHERE id = ?2 AND thread = ?1 AND state NOT IN (?3, ?4, ?5)",
            params![thread, turn, queued, running, withdrawn],
            |row| row.get(0),
        )
        .optional()?)
}

/// The Thread's latest turn that ended, with `?1` the Thread and `?2` to
/// `?4` bound to [`unended`]. One clause, so what the list says that turn
/// changed and what a Person's seen names are always the same turn.
const LATEST_ENDED: &str = "FROM agents_turns WHERE thread = ?1 AND state NOT IN (?2, ?3, ?4)
     ORDER BY rowid DESC LIMIT 1";

/// The Thread's latest turn that ended, if one did.
pub fn latest_ended(sql: &Connection, thread: ThreadId) -> Result<Option<TurnId>, Error> {
    let [queued, running, withdrawn] = unended();
    Ok(sql
        .query_row(
            &format!("SELECT id {LATEST_ENDED}"),
            params![thread, queued, running, withdrawn],
            |row| row.get(0),
        )
        .optional()?)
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

/// How many lines the Thread's latest turn that ended changed, if it
/// changed any and was kept so: the same turn [`latest_ended`] names.
pub fn last_changed_lines(
    sql: &Connection,
    thread: ThreadId,
) -> Result<Option<ChangedLines>, Error> {
    let [queued, running, withdrawn] = unended();
    Ok(sql
        .query_row(
            &format!("SELECT changed_lines {LATEST_ENDED}"),
            params![thread, queued, running, withdrawn],
            |row| maybe_column(row, 0),
        )
        .optional()?
        .flatten())
}

/// The Thread's latest turn that began, and where it stands: one that
/// waits, or that a Person took back, never did. Whether it went into a
/// wait the list says (`threads`).
pub fn last_begun(sql: &Connection, thread: ThreadId) -> Result<Option<LatestTurn>, Error> {
    sql.query_row(
        "SELECT id, state, COALESCE(started_at, created_at), reason, note, failure
             FROM agents_turns
             WHERE thread = ?1 AND state NOT IN (?2, ?3)
             ORDER BY created_at DESC, id DESC LIMIT 1",
        params![thread, word(TurnState::Queued), word(TurnState::Withdrawn)],
        |row| {
            Ok(LatestTurn {
                turn: row.get(0)?,
                state: word_of(row, 1)?,
                began: row.get(2)?,
                reason: row.get(3)?,
                note: row.get(4)?,
                failure: row
                    .get::<_, Option<String>>(5)?
                    .and_then(|said| serde_json::from_str(&said).ok()),
                into_wait: false,
            })
        },
    )
    .optional()
    .map_err(Error::from)
}

/// What `waits::into_wait` reads of `turn`: its Task, who opened it,
/// whether what its Task waits on was set since it began, and whether
/// its Task waits on anything.
pub fn turn_waits(sql: &Connection, turn: TurnId) -> Result<(ThreadId, Opener, bool, bool), Error> {
    Ok(sql.query_row(
        "SELECT t.thread, t.opener,
            EXISTS(SELECT 1 FROM agents_waits w WHERE w.thread = t.thread
                AND w.set_at > COALESCE(t.started_at, t.created_at)),
            EXISTS(SELECT 1 FROM agents_waits w WHERE w.thread = t.thread)
         FROM agents_turns t WHERE t.id = ?1",
        params![turn],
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
        "SELECT id, message, state, reason, failure, started_at, ended_at, settings, harness
         FROM agents_turns WHERE thread = ?1 ORDER BY created_at, id",
    )?;
    let rows = statement.query_map(params![thread], |row| {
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
            reason: row.get(3)?,
            failure: failure
                .map(|text| serde_json::from_str(&text).map_err(|e| unreadable(4, e)))
                .transpose()?,
            started: row.get(5)?,
            ended: row.get(6)?,
            harness: row.get(8)?,
            plan: settings.is_some_and(|settings| settings.plan),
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

/// The Harness entry each of the Thread's turns but `turn` ran on, in
/// order, and the last of its Agent's own items each one holds: not a
/// lane's, nor a Question a lane asked, which may come after the next
/// turn's message (ADR 0103, decision 8).
pub fn turns_ran(
    sql: &Connection,
    thread: ThreadId,
    turn: TurnId,
) -> Result<Vec<(String, Option<ItemId>)>, Error> {
    let mut statement = sql.prepare(
        "SELECT t.harness, (SELECT i.id FROM agents_items i
                            WHERE i.turn = t.id AND i.sub IS NULL
                              AND json_extract(i.body, '$.sub') IS NULL
                            ORDER BY i.rowid DESC LIMIT 1)
         FROM agents_turns t
         WHERE t.thread = ?1 AND t.id != ?2 AND t.harness IS NOT NULL
         ORDER BY t.created_at, t.id",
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
             ORDER BY created_at DESC, id DESC LIMIT 1",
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
             WHERE harness IS NOT NULL
               AND (archived IS NULL OR updated_at > json_extract(archived, '$.at'))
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

/// Writes `item` into `thread`: its own, or with `sub`, a lane's.
pub fn insert_item(
    sql: &Connection,
    thread: ThreadId,
    item: &Item,
    sub: Option<SubagentId>,
) -> Result<(), Error> {
    sql.execute(
        "INSERT INTO agents_items (id, thread, turn, author, at, body, sub)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            item.id,
            thread,
            item.turn,
            json(&item.author)?,
            item.at,
            json(&item.body)?,
            sub
        ],
    )?;
    // A message is searched as soon as it is written (ADR 0098, decision
    // 17).
    if matches!(item.body, Body::Message { .. }) {
        search::index(sql, item.id)?;
    }
    Ok(())
}

/// Keeps where the Person wrote `item` from (ADR 0122).
pub fn keep_written_from(sql: &Connection, item: ItemId, from: &WrittenFrom) -> Result<(), Error> {
    sql.execute(
        "UPDATE agents_items SET written_from = ?2 WHERE id = ?1",
        params![item, json(from)?],
    )?;
    Ok(())
}

/// Where the Person wrote `item` from (ADR 0122).
pub fn written_from(sql: &Connection, item: ItemId) -> Result<Option<WrittenFrom>, Error> {
    let from = sql
        .query_row(
            "SELECT written_from FROM agents_items WHERE id = ?1",
            params![item],
            |row| maybe_column(row, 0),
        )
        .optional()?;
    Ok(from.flatten())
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

pub(crate) const ITEM: &str = "SELECT id, turn, author, at, body, thread FROM agents_items";

/// Keeps `item`, a notice of `thread`, for the next message its Agent
/// gets.
pub fn keep_notice(sql: &Connection, thread: ThreadId, item: ItemId) -> Result<(), Error> {
    sql.execute(
        "INSERT INTO agents_notices (item, thread) VALUES (?1, ?2)",
        params![item, thread],
    )?;
    Ok(())
}

/// The notices of `thread` the message `by` sends before it, in the order
/// they came: those it took already, as a turn of it tried again; and,
/// when it `takes`, those no message took yet, now its.
pub fn notices_of(
    sql: &Connection,
    thread: ThreadId,
    by: ItemId,
    takes: bool,
) -> Result<Vec<String>, Error> {
    let untaken = takes
        && sql.query_row(
            "SELECT EXISTS(SELECT 1 FROM agents_notices WHERE thread = ?1 AND taken_by IS NULL)",
            params![thread],
            |row| row.get::<_, bool>(0),
        )?;
    if untaken {
        sql.execute(
            "UPDATE agents_notices SET taken_by = ?2 WHERE thread = ?1 AND taken_by IS NULL",
            params![thread, by],
        )?;
    }
    let mut statement = sql.prepare(
        "SELECT i.body FROM agents_notices n JOIN agents_items i ON i.id = n.item
         WHERE n.taken_by = ?1 ORDER BY i.rowid",
    )?;
    let bodies = statement
        .query_map(params![by], |row| column::<Body>(row, 0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(bodies
        .into_iter()
        .filter_map(|body| match body {
            Body::Notice { text } => Some(text),
            _ => None,
        })
        .collect())
}

pub(crate) fn read_item(row: &Row<'_>) -> rusqlite::Result<Item> {
    Ok(Item {
        id: row.get(0)?,
        turn: row.get(1)?,
        author: column(row, 2)?,
        at: row.get(3)?,
        body: column(row, 4)?,
    })
}

/// One item and its Thread.
pub fn item(sql: &Connection, id: ItemId) -> Result<Option<(ThreadId, Item)>, Error> {
    Ok(sql
        .query_row(&format!("{ITEM} WHERE id = ?1"), params![id], |row| {
            Ok((row.get(5)?, read_item(row)?))
        })
        .optional()?)
}

/// Copies the turns of the Thread `from`, to `through` and with it, their
/// items and their sub-agents, into the new Thread `to`: each with an ID
/// of its own, in the same order, `to`'s Agent for `from`'s (ADR 0027;
/// ADR 0103, Open questions). A fork waits for its sub-agents to end, so
/// each it copies has ended; none keeps its child session.
pub fn copy_turns(
    sql: &Connection,
    (from, old): (ThreadId, AgentId),
    through: TurnId,
    (to, agent): (ThreadId, AgentId),
) -> Result<(), Error> {
    let (was, now) = (
        json(&Participant::Agent(old))?,
        json(&Participant::Agent(agent))?,
    );
    let whose = |author: String| if author == was { now.clone() } else { author };
    let mut listed = sql.prepare(
        "SELECT id, author, message FROM agents_turns WHERE thread = ?1
         AND rowid <= (SELECT rowid FROM agents_turns WHERE id = ?2) ORDER BY rowid",
    )?;
    let turns = listed
        .query_map(params![from, through], |row| {
            Ok((row.get::<_, TurnId>(0)?, row.get(1)?, row.get(2)?))
        })?
        .collect::<rusqlite::Result<Vec<(TurnId, String, ItemId)>>>()?;
    let new_turns: HashMap<TurnId, TurnId> =
        turns.iter().map(|(id, ..)| (*id, TurnId::new())).collect();
    // The lanes of those turns, each under an ID of its own.
    let mut listed = sql.prepare(
        "SELECT id, turn, parent, item FROM agents_subagents WHERE thread = ?1 ORDER BY rowid",
    )?;
    let lanes = listed
        .query_map(params![from], |row| {
            Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?))
        })?
        .collect::<rusqlite::Result<Vec<(SubagentId, TurnId, Option<SubagentId>, ItemId)>>>()?;
    let lanes: Vec<_> = (lanes.into_iter())
        .filter(|(_, turn, ..)| new_turns.contains_key(turn))
        .collect();
    let new_lanes: HashMap<SubagentId, SubagentId> = lanes
        .iter()
        .map(|(id, ..)| (*id, SubagentId::new()))
        .collect();
    // The Crews of those turns, the same way.
    let mut listed =
        sql.prepare("SELECT id, turn, item FROM agents_crews WHERE thread = ?1 ORDER BY rowid")?;
    let crews = listed
        .query_map(params![from], |row| {
            Ok((row.get(0)?, row.get(1)?, row.get(2)?))
        })?
        .collect::<rusqlite::Result<Vec<(CrewId, TurnId, ItemId)>>>()?;
    let crews: Vec<_> = (crews.into_iter())
        .filter(|(_, turn, _)| new_turns.contains_key(turn))
        .collect();
    let new_crews: HashMap<CrewId, CrewId> =
        crews.iter().map(|(id, ..)| (*id, CrewId::new())).collect();
    // Its own items to the last of `through`'s, but for a later turn's, as
    // a message queued while it ran; and its lanes' and Crews' items and
    // the Questions they asked, which may come after and end nothing. An
    // anchor, or a Question a lane or a Crew asked, names its copy.
    let mut listed = sql.prepare(
        "SELECT id, turn, author, sub,
                CASE WHEN json_extract(body, '$.kind') IN ('subagent', 'crew')
                       OR json_extract(body, '$.sub') IS NOT NULL
                       OR json_extract(body, '$.crew') IS NOT NULL THEN body END,
                COALESCE(crew, json_extract(body, '$.crew'))
         FROM agents_items WHERE thread = ?1
         AND (sub IS NOT NULL OR json_extract(body, '$.sub') IS NOT NULL
              OR crew IS NOT NULL OR json_extract(body, '$.crew') IS NOT NULL
              OR rowid <= (SELECT MAX(rowid) FROM agents_items
                           WHERE thread = ?1 AND turn = ?2 AND sub IS NULL AND crew IS NULL
                             AND json_extract(body, '$.sub') IS NULL
                             AND json_extract(body, '$.crew') IS NULL))
         ORDER BY rowid",
    )?;
    let items = listed
        .query_map(params![from, through], |row| {
            Ok((
                row.get::<_, ItemId>(0)?,
                row.get(1)?,
                row.get(2)?,
                row.get(3)?,
                maybe_column::<Body>(row, 4)?,
                row.get(5)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<CopiedItem>>>()?;
    let mut new_items = HashMap::new();
    let mut insert = sql.prepare(
        "INSERT INTO agents_items (id, thread, turn, author, at, body, harness_message, sub, crew)
         SELECT ?2, ?3, ?4, ?5, at, COALESCE(?6, body), harness_message, ?7, ?8
         FROM agents_items WHERE id = ?1",
    )?;
    let lane_of = |id: SubagentId| new_lanes.get(&id).copied();
    let crew_of = |id: CrewId| new_crews.get(&id).copied();
    for (id, turn, author, sub, body, crew) in items {
        // A Crew's call or Question goes with its copy.
        if crew.is_some_and(|crew| crew_of(crew).is_none()) {
            continue;
        }
        let turn = match turn.map(|turn| new_turns.get(&turn)) {
            Some(None) => continue,
            new => new.flatten(),
        };
        // A lane's entry, and a Question it asked, go with its copy.
        let asker = match &body {
            Some(Body::Question { sub, .. }) => *sub,
            _ => None,
        };
        if sub.or(asker).is_some_and(|lane| lane_of(lane).is_none()) {
            continue;
        }
        let body = body.map(|body| lanes_named(body, lane_of, crew_of));
        let new = ItemId::new();
        new_items.insert(id, new);
        insert.execute(params![
            id,
            new,
            to,
            turn,
            whose(author),
            body.as_ref().map(json).transpose()?,
            sub.and_then(lane_of),
            crew.and_then(crew_of)
        ])?;
    }
    let mut insert = sql.prepare(
        "INSERT INTO agents_subagents (id, thread, turn, parent, item, title, role, model,
             state, why, can_stop, started_at, ended_at, prompt, report, crew, phase,
             background)
         SELECT ?2, ?3, ?4, ?5, ?6, title, role, model, state, why, can_stop, started_at,
             ended_at, prompt, report, ?7, phase, background
         FROM agents_subagents WHERE id = ?1",
    )?;
    for (id, turn, parent, item) in lanes {
        let crew: Option<CrewId> = sql.query_row(
            "SELECT crew FROM agents_subagents WHERE id = ?1",
            params![id],
            |row| row.get(0),
        )?;
        insert.execute(params![
            id,
            new_lanes[&id],
            to,
            new_turns[&turn],
            parent.and_then(lane_of),
            new_items.get(&item).copied().unwrap_or(item),
            crew.and_then(crew_of)
        ])?;
    }
    let mut insert = sql.prepare(
        "INSERT INTO agents_crews (id, thread, turn, item, task, run, title, description,
             phases, agents, state, why, started_at, ended_at, tokens, log, script, result,
             went_on)
         SELECT ?2, ?3, ?4, ?5, task, run, title, description, phases, agents, state, why,
             started_at, ended_at, tokens, log, script, result, ?6
         FROM agents_crews WHERE id = ?1",
    )?;
    for (id, turn, item) in crews {
        let went_on: Option<TurnId> = sql.query_row(
            "SELECT went_on FROM agents_crews WHERE id = ?1",
            params![id],
            |row| row.get(0),
        )?;
        insert.execute(params![
            id,
            new_crews[&id],
            to,
            new_turns[&turn],
            new_items.get(&item).copied().unwrap_or(item),
            went_on.and_then(|turn| new_turns.get(&turn).copied())
        ])?;
    }
    let mut insert = sql.prepare(
        "INSERT INTO agents_turns (id, thread, agent, author, message, state, reason,
             created_at, failure, settings, started_at, ended_at, opener, from_thread,
             changed_lines, news)
         SELECT ?2, ?3, ?4, ?5, ?6, state, reason, created_at, failure, settings,
             started_at, ended_at, opener, from_thread, changed_lines, news
         FROM agents_turns WHERE id = ?1",
    )?;
    for (id, author, message) in turns {
        let message = new_items.get(&message).copied().unwrap_or(message);
        insert.execute(params![
            id,
            new_turns[&id],
            to,
            agent,
            whose(author),
            message
        ])?;
    }
    // Its messages are found in the fork too, once its turns say which
    // of them it shows.
    search::index_thread(sql, to)?;
    Ok(())
}

/// An item a fork copies: its ID, turn, author and lane; its body, when it
/// names a lane or a Crew; and its Crew.
type CopiedItem = (
    ItemId,
    Option<TurnId>,
    String,
    Option<SubagentId>,
    Option<Body>,
    Option<CrewId>,
);

/// `body` with the lane it names, its anchor's or the one that asks, as
/// `lane_of` renames it, and the Crew it names, as `crew_of` does.
fn lanes_named(
    mut body: Body,
    lane_of: impl Fn(SubagentId) -> Option<SubagentId>,
    crew_of: impl Fn(CrewId) -> Option<CrewId>,
) -> Body {
    match &mut body {
        Body::Subagent { subagent: lane }
        | Body::Messaged { subagent: lane, .. }
        | Body::Question {
            sub: Some(lane), ..
        } => {
            *lane = lane_of(*lane).unwrap_or(*lane);
        }
        Body::Crew { crew }
        | Body::Question {
            crew: Some(crew), ..
        } => {
            *crew = crew_of(*crew).unwrap_or(*crew);
        }
        _ => {}
    }
    body
}

/// The ID the Harness gave the last reply of `turn` that it named.
pub fn last_named_reply(
    sql: &Connection,
    thread: ThreadId,
    turn: TurnId,
) -> Result<Option<String>, Error> {
    Ok(sql
        .query_row(
            "SELECT harness_message FROM agents_items
             WHERE thread = ?1 AND turn = ?2 AND harness_message IS NOT NULL AND sub IS NULL
             ORDER BY rowid DESC LIMIT 1",
            params![thread, turn],
            |row| row.get(0),
        )
        .optional()?)
}

/// The ID the Harness gave the last reply it named before `message`.
pub fn named_reply_before(
    sql: &Connection,
    thread: ThreadId,
    message: ItemId,
) -> Result<Option<String>, Error> {
    Ok(sql
        .query_row(
            "SELECT harness_message FROM agents_items
             WHERE thread = ?1 AND harness_message IS NOT NULL AND sub IS NULL
             AND rowid < (SELECT rowid FROM agents_items WHERE id = ?2)
             ORDER BY rowid DESC LIMIT 1",
            params![thread, message],
            |row| row.get(0),
        )
        .optional()?)
}

/// Takes `turn` and every turn of the Thread after it out, with their
/// items and their sub-agents (ADR 0103, Open questions). The images their
/// messages carried wait from `now` as a draft's do, so a message put back
/// in the composer keeps them.
pub fn rewind(sql: &Connection, thread: ThreadId, turn: TurnId, now: i64) -> Result<(), Error> {
    const LATER: &str = "SELECT id FROM agents_turns WHERE thread = ?1
        AND rowid >= (SELECT rowid FROM agents_turns WHERE id = ?2)";
    // Their messages, and what the Agent wrote in them.
    let items = format!(
        "SELECT id FROM agents_items WHERE thread = ?1 AND (turn IN ({LATER})
         OR id IN (SELECT message FROM agents_turns WHERE id IN ({LATER})))"
    );
    sql.execute(
        &format!("UPDATE agents_images SET item = NULL, added_at = ?3 WHERE item IN ({items})"),
        params![thread, turn, now],
    )?;
    // The session goes back to before them: the notices they took go with
    // the next message again.
    sql.execute(
        &format!("UPDATE agents_notices SET taken_by = NULL WHERE taken_by IN ({items})"),
        params![thread, turn],
    )?;
    // What they said is no longer found in it.
    search::unindex(sql, &items, params![thread, turn])?;
    sql.execute(
        &format!("DELETE FROM agents_items WHERE id IN ({items})"),
        params![thread, turn],
    )?;
    // A seen that named one of them names none (ADR 0096, decision 2).
    sql.execute(
        &format!("UPDATE agents_threads SET seen = NULL WHERE id = ?1 AND seen IN ({LATER})"),
        params![thread, turn],
    )?;
    // Their sub-agents never happened in the session either; a nested one
    // has its root's turn, and its entries went with the items above.
    sql.execute(
        &format!("DELETE FROM agents_subagents WHERE thread = ?1 AND turn IN ({LATER})"),
        params![thread, turn],
    )?;
    // Nor did their Crews; their calls and Questions went with the items.
    sql.execute(
        &format!("DELETE FROM agents_crews WHERE thread = ?1 AND turn IN ({LATER})"),
        params![thread, turn],
    )?;
    sql.execute(
        &format!("DELETE FROM agents_askers WHERE turn IN ({LATER})"),
        params![thread, turn],
    )?;
    sql.execute(
        &format!("DELETE FROM agents_sent WHERE turn IN ({LATER})"),
        params![thread, turn],
    )?;
    sql.execute(
        &format!("DELETE FROM agents_turns WHERE id IN ({LATER})"),
        params![thread, turn],
    )?;
    Ok(())
}

/// Takes `thread` out of the Project for good, as its Person deletes it
/// (ADR 0098, decision 14): its turns, its items, its sub-agents' lanes,
/// the notices left for its Agent, and the row with its marks and its
/// Later. The images its
/// messages and tools carried wait as a draft's do, from when they were
/// added, so the sweep lets them go unless a fork's item shows them still.
/// Another Thread's turn it asked or answered keeps naming it, as what
/// happened there.
pub fn delete_thread(sql: &Connection, thread: ThreadId) -> Result<(), Error> {
    const ITEMS: &str = "SELECT id FROM agents_items WHERE thread = ?1";
    sql.execute(
        &format!("UPDATE agents_images SET item = NULL WHERE item IN ({ITEMS})"),
        params![thread],
    )?;
    // What it said is found nowhere (ADR 0098, decision 17).
    search::unindex(sql, ITEMS, params![thread])?;
    for each in [
        "DELETE FROM agents_notices WHERE thread = ?1",
        "DELETE FROM agents_waits WHERE thread = ?1",
        "DELETE FROM agents_told WHERE thread = ?1",
        "DELETE FROM agents_items WHERE thread = ?1",
        "DELETE FROM agents_subagents WHERE thread = ?1",
        "DELETE FROM agents_crews WHERE thread = ?1",
        "DELETE FROM agents_askers WHERE turn IN (SELECT id FROM agents_turns WHERE thread = ?1)",
        "DELETE FROM agents_sent WHERE turn IN (SELECT id FROM agents_turns WHERE thread = ?1)",
        "DELETE FROM agents_answers WHERE thread = ?1",
        "DELETE FROM agents_turns WHERE thread = ?1",
        "DELETE FROM agents_threads WHERE id = ?1",
    ] {
        sql.execute(each, params![thread])?;
    }
    Ok(())
}

/// Which turn an item belongs to, if any.
pub fn set_item_turn(sql: &Connection, id: ItemId, turn: Option<TurnId>) -> Result<(), Error> {
    sql.execute(
        "UPDATE agents_items SET turn = ?2 WHERE id = ?1",
        params![id, turn],
    )?;
    Ok(())
}

/// The last item `thread` shows now, of its own lane.
pub fn last_item(sql: &Connection, thread: ThreadId) -> Result<Option<ItemId>, Error> {
    Ok(sql
        .query_row(
            "SELECT id FROM agents_items WHERE thread = ?1 AND sub IS NULL
             ORDER BY rowid DESC LIMIT 1",
            params![thread],
            |row| row.get(0),
        )
        .optional()?)
}

/// Moves an item after every other: the Thread shows it there now.
pub fn move_last(sql: &Connection, id: ItemId) -> Result<(), Error> {
    // Its row in the message index goes by its rowid, so it moves too.
    search::unindex(sql, "?1", params![id])?;
    sql.execute(
        "UPDATE agents_items SET rowid = (SELECT MAX(rowid) + 1 FROM agents_items) WHERE id = ?1",
        params![id],
    )?;
    search::index(sql, id)?;
    Ok(())
}

pub fn set_body(sql: &Connection, id: ItemId, body: &Body) -> Result<(), Error> {
    sql.execute(
        "UPDATE agents_items SET body = ?2 WHERE id = ?1",
        params![id, json(body)?],
    )?;
    // A message is searched as it reads now: edited, or grown by a piece.
    // Each piece indexes the whole reply again: on a reply of 20 KB in 400
    // pieces, about 0.3 ms a piece at its end, while the transcript gathers
    // pieces for 80 ms (`search::tests::cost` measures it on a real log).
    if matches!(body, Body::Message { .. }) {
        search::index(sql, id)?;
    }
    Ok(())
}

/// Writes an item the Agent sends, its own or, with `sub`, a lane's. A
/// reply or a thought comes in pieces: a piece of an item that is already
/// written adds its text to it. A reply keeps `named`, the ID the Harness
/// gave its message.
pub fn put(
    sql: &Connection,
    thread: ThreadId,
    item: &Item,
    named: Option<&str>,
    sub: Option<SubagentId>,
) -> Result<(), Error> {
    let Some((_, mut stored)) = self::item(sql, item.id)? else {
        insert_item(sql, thread, item, sub)?;
        sql.execute(
            "UPDATE agents_items SET harness_message = ?2 WHERE id = ?1",
            params![item.id, named],
        )?;
        return Ok(());
    };
    match (&mut stored.body, &item.body) {
        (Body::Message { text, .. }, Body::Message { text: more, .. })
        | (Body::Thought { text }, Body::Thought { text: more }) => text.push_str(more),
        // A message to a sub-agent is all of it so far.
        (Body::Messaged { text, .. }, Body::Messaged { text: now, .. }) => text.clone_from(now),
        _ => return Err(Refusal::conflict(format!("Item {} is written already.", item.id)).into()),
    }
    set_body(sql, item.id, &stored.body)
}

/// A Thread's items, in the order they came: its own, with its
/// sub-agents' Questions, which are the Thread's (ADR 0103, decision 8),
/// and none of its lanes' work.
pub fn items(sql: &Connection, thread: ThreadId) -> Result<Vec<Item>, Error> {
    let mut statement = sql.prepare(&format!(
        "{ITEM} WHERE thread = ?1 AND sub IS NULL ORDER BY rowid"
    ))?;
    let rows = statement.query_map(params![thread], read_item)?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// A Question of the Thread's that a lane asked, `?1`.
const ASKED_BY: &str = "sub IS NULL AND json_extract(body, '$.kind') = 'question' AND json_extract(body, '$.sub') = ?1";

/// The Thread of lane `?1`.
const LANES_THREAD: &str = "SELECT thread FROM agents_subagents WHERE id = ?1";

/// A lane's items, in the order they came: its own, and the Questions it
/// asked, which are its Thread's.
pub fn lane_items(sql: &Connection, sub: SubagentId) -> Result<Vec<Item>, Error> {
    let mut statement = sql.prepare(&format!(
        "{ITEM} WHERE thread = ({LANES_THREAD}) AND (sub = ?1 OR ({ASKED_BY})) ORDER BY rowid"
    ))?;
    let rows = statement.query_map(params![sub], read_item)?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// A lane's call that edits, deletes or moves files: what of a lane's work
/// its launch turn's changes count (ADR 0103, decision 8).
pub(crate) const LANE_EDIT: &str = "sub IS NOT NULL AND json_extract(body, '$.kind') = 'tool'
    AND json_extract(body, '$.tool') IN ('edit', 'delete', 'move')";

/// The calls of the Thread's lanes that edit, delete or move files, in the
/// order they came: what of their work its turns' changes count (ADR
/// 0103, decision 8). A call's kind is set as it starts, so a window that
/// follows the Thread's facts keeps the same ones.
pub fn edits(sql: &Connection, thread: ThreadId) -> Result<Vec<Item>, Error> {
    let mut statement = sql.prepare(&format!(
        "{ITEM} WHERE thread = ?1 AND {LANE_EDIT} ORDER BY rowid"
    ))?;
    let rows = statement.query_map(params![thread], read_item)?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// What `thread`'s `turn` changed in files is in the diffs of these, each
/// list in the order it came (`changes.rs`): the Agent's own tool calls of
/// it, and the [`edits`] of its sub-agents, which count in the turn they
/// started in.
pub fn turn_calls(
    sql: &Connection,
    thread: ThreadId,
    turn: TurnId,
) -> Result<(Vec<Item>, Vec<Item>), Error> {
    let of = |which: &str| -> Result<Vec<Item>, Error> {
        let mut statement = sql.prepare(&format!(
            "{ITEM} WHERE thread = ?1 AND turn = ?2 AND {which} ORDER BY rowid"
        ))?;
        let rows = statement.query_map(params![thread, turn], read_item)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    };
    let own = of("sub IS NULL AND json_extract(body, '$.kind') = 'tool'")?;
    Ok((own, of(LANE_EDIT)?))
}

/// An item that is a Question still waiting for an answer, with `?2`
/// bound to [`open_word`].
const OPEN_QUESTION: &str =
    "json_extract(body, '$.kind') = 'question' AND json_extract(body, '$.state') = ?2";

fn open_word() -> Result<String, Error> {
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
                json_extract(body, '$.held')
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
            title: row.get::<_, Option<String>>(1)?.unwrap_or_default(),
            choices,
            asker: None,
            held: row.get(5)?,
        };
        let whose = (row.get::<_, Option<SubagentId>>(3)?, row.get(4)?);
        Ok((question, whose))
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// How many of the Thread's direct sub-agents work, running or asking,
/// how many failed since `began`, and the latest at work.
pub fn subagents_at_work(
    sql: &Connection,
    thread: ThreadId,
    began: i64,
) -> Result<(u16, u16, Option<SubagentId>), Error> {
    let [running, asks] = at_work();
    Ok(sql.query_row(
        "SELECT COALESCE(SUM(state IN (?2, ?3)), 0),
                COALESCE(SUM(state = ?4 AND ended_at >= ?5), 0),
                MAX(CASE WHEN state IN (?2, ?3) THEN id END)
         FROM agents_subagents WHERE thread = ?1 AND parent IS NULL",
        params![thread, running, asks, word(SubagentState::Failed), began],
        |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
    )?)
}

/// Sub-agent `sub` and those started beside it, by the same parent in the
/// same turn, itself among them, in the order they started; none for a
/// lane no longer kept. What names it among them is `listing`'s.
pub fn lane_beside(
    sql: &Connection,
    sub: SubagentId,
) -> Result<Option<(Subagent, Vec<Subagent>)>, Error> {
    let Some(lane) = sql
        .query_row(&format!("{LANE} WHERE id = ?1"), params![sub], read_lane)
        .optional()?
    else {
        return Ok(None);
    };
    let mut statement = sql.prepare(&format!(
        "{LANE} WHERE thread = ({LANES_THREAD}) AND turn = ?2 AND parent IS ?3 ORDER BY rowid"
    ))?;
    let siblings = statement
        .query_map(params![sub, lane.turn, lane.parent], read_lane)?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(Some((lane, siblings)))
}

/// The message of the Thread's latest turn. From its turns to their
/// messages, each by its key: the other way read every item of the
/// Thread, and a list of Tasks took seconds for it.
/// Only the one found is read as JSON.
const LATEST_MESSAGE: &str = "SELECT json_extract(body, '$.text') FROM agents_items WHERE id = (
         SELECT i.id FROM agents_turns t CROSS JOIN agents_items i ON i.id = t.message
         WHERE t.thread = ?1 AND i.thread = ?1 AND i.sub IS NULL
         ORDER BY i.at DESC, i.rowid DESC LIMIT 1)";

/// The start of the latest message sent into the Thread: one a turn of
/// its was asked for, not an Agent's reply.
pub fn latest_message(sql: &Connection, thread: ThreadId) -> Result<Option<String>, Error> {
    let text: Option<Option<String>> = sql
        .query_row(LATEST_MESSAGE, params![thread], |row| row.get(0))
        .optional()?;
    Ok(text
        .flatten()
        .map(|text| text.chars().take(LISTED_MESSAGE).collect()))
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

/// Keeps that the answer of `turn`, a turn of another Project, came for
/// `thread`, one held or not let in too. Whether it came now first.
pub fn keep_answer(sql: &Connection, turn: TurnId, thread: ThreadId) -> Result<bool, Error> {
    let kept = sql.execute(
        "INSERT OR IGNORE INTO agents_answers (turn, thread) VALUES (?1, ?2)",
        params![turn, thread],
    )?;
    Ok(kept == 1)
}

/// The Project of this machine `thread` went to, if it left this one for
/// another of this machine.
pub fn went_to(sql: &Connection, thread: ThreadId) -> Result<Option<ProjectId>, Error> {
    Ok(sql
        .query_row(
            "SELECT project FROM agents_left WHERE thread = ?1 AND machine IS NULL",
            params![thread],
            |row| row.get(0),
        )
        .optional()?)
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

/// Makes a Thread of `kind` (ADR 0185), its Person's `main` Arc or not
/// (ADR 0187), hearing the Projects in `hears`, as JSON, or every one.
pub fn set_kind(
    sql: &Connection,
    thread: ThreadId,
    kind: TaskKind,
    main: bool,
    hears: Option<&str>,
) -> Result<(), Error> {
    sql.execute(
        "UPDATE agents_threads SET kind = ?2, main = ?3, hears = ?4 WHERE id = ?1",
        params![thread, word(kind), main, hears],
    )?;
    Ok(())
}

/// Renames a Thread to `title`, keeping `was`, the title it had (ADR
/// 0077).
pub fn rename(sql: &Connection, thread: ThreadId, title: &str, was: &str) -> Result<(), Error> {
    sql.execute(
        "UPDATE agents_threads SET title = ?2, was_title = ?3 WHERE id = ?1",
        params![thread, title, was],
    )?;
    Ok(())
}

/// A message item of `thread`'s that its Agent, `agent`, did not write,
/// nor any of its lanes: `?1` is the Thread and `?2` the Agent.
const SENT_IN: &str =
    "thread = ?1 AND sub IS NULL AND json_extract(body, '$.kind') = 'message' AND author != ?2";

/// The first message sent into the Thread, its text and its images: what
/// its title was taken from. None once a rewind took every message.
pub fn first_message(
    sql: &Connection,
    thread: ThreadId,
    agent: AgentId,
) -> Result<Option<(String, Vec<Image>)>, Error> {
    let agent = json(&Participant::Agent(agent))?;
    let item = sql
        .query_row(
            &format!("{ITEM} WHERE {SENT_IN} ORDER BY rowid LIMIT 1"),
            params![thread, agent],
            read_item,
        )
        .optional()?;
    Ok(item.and_then(|item| match item.body {
        Body::Message { text, images, .. } => Some((text, images)),
        _ => None,
    }))
}

/// The texts of the latest `count` messages sent into the Thread, with
/// any text, the latest first.
pub fn latest_messages(
    sql: &Connection,
    thread: ThreadId,
    agent: AgentId,
    count: usize,
) -> Result<Vec<String>, Error> {
    let mut statement = sql.prepare(&format!(
        "SELECT json_extract(body, '$.text') FROM agents_items
         WHERE {SENT_IN} AND TRIM(COALESCE(json_extract(body, '$.text'), '')) != ''
         ORDER BY rowid DESC LIMIT ?3"
    ))?;
    let agent = json(&Participant::Agent(agent))?;
    let rows = statement.query_map(params![thread, agent, count as i64], |row| row.get(0))?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// What the Thread's Agent, `agent`, said last, in any turn.
pub fn latest_reply(
    sql: &Connection,
    thread: ThreadId,
    agent: AgentId,
) -> Result<Option<String>, Error> {
    Ok(sql
        .query_row(
            "SELECT json_extract(body, '$.text') FROM agents_items
             WHERE thread = ?1 AND author = ?2 AND sub IS NULL
                 AND json_extract(body, '$.kind') = 'message'
             ORDER BY rowid DESC LIMIT 1",
            params![thread, json(&Participant::Agent(agent))?],
            |row| row.get(0),
        )
        .optional()?)
}

/// The steps of the Agent's latest plan in the Thread; none without one.
pub fn latest_plan(sql: &Connection, thread: ThreadId) -> Result<Vec<PlanStep>, Error> {
    let item = sql
        .query_row(
            &format!(
                "{ITEM} WHERE thread = ?1 AND sub IS NULL AND json_extract(body, '$.kind') = 'plan'
                 ORDER BY rowid DESC LIMIT 1"
            ),
            params![thread],
            read_item,
        )
        .optional()?;
    Ok(match item.map(|item| item.body) {
        Some(Body::Plan { steps }) => steps,
        _ => Vec::new(),
    })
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

/// The Thread whose Agent this is. An Agent from before ADR 0006 may work
/// in several: the latest.
pub fn thread_of(sql: &Connection, agent: AgentId) -> Result<Option<ThreadId>, Error> {
    Ok(sql
        .query_row(
            "SELECT id FROM agents_threads WHERE agent = ?1 ORDER BY updated_at DESC LIMIT 1",
            params![agent],
            |row| row.get(0),
        )
        .optional()?)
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

/// What the Agent last said in `turn` of `thread`: its last message there.
pub fn last_reply(
    sql: &Connection,
    thread: ThreadId,
    turn: TurnId,
    agent: AgentId,
) -> Result<Option<String>, Error> {
    Ok(sql
        .query_row(
            "SELECT json_extract(body, '$.text') FROM agents_items
             WHERE thread = ?1 AND turn = ?2 AND author = ?3 AND sub IS NULL
                 AND json_extract(body, '$.kind') = 'message'
             ORDER BY rowid DESC LIMIT 1",
            params![thread, turn, json(&Participant::Agent(agent))?],
            |row| row.get(0),
        )
        .optional()?)
}

/// A lane as its row reads, then its Thread.
const LANE: &str = "SELECT id, turn, parent, title, role, model, state, why, can_stop,
    started_at, ended_at, prompt, report, thread, crew, phase, background
    FROM agents_subagents";

fn read_lane(row: &Row<'_>) -> rusqlite::Result<Subagent> {
    Ok(Subagent {
        id: row.get(0)?,
        turn: row.get(1)?,
        parent: row.get(2)?,
        title: row.get(3)?,
        role: row.get(4)?,
        model: row.get(5)?,
        state: word_of(row, 6)?,
        why: row.get(7)?,
        can_stop: row.get(8)?,
        started: row.get(9)?,
        ended: row.get(10)?,
        prompt: row.get(11)?,
        report: row.get(12)?,
        crew: row.get(14)?,
        phase: row.get(15)?,
        background: row.get(16)?,
    })
}

/// What [`insert_lane`] or [`insert_crew`] did.
#[derive(Debug, PartialEq)]
pub enum Upserted<T = Subagent> {
    /// It is new, and kept.
    New,
    /// The Thread keeps it already, for that child session or that task:
    /// this one, as kept. Nothing was written.
    Known(Box<T>),
}

/// Keeps `lane`, a new sub-agent of `thread` that shows at `item`, for the
/// Harness's child session `evidence`; or, when the Thread keeps a lane
/// for that session already, as a child announced again, resumed or
/// replayed goes on in it, answers that one and writes nothing (ADR 0103,
/// decision 7).
pub fn insert_lane(
    sql: &Connection,
    thread: ThreadId,
    lane: &Subagent,
    item: ItemId,
    evidence: &impl Serialize,
) -> Result<Upserted, Error> {
    let evidence = json(evidence)?;
    let known = sql
        .query_row(
            &format!("{LANE} WHERE thread = ?1 AND evidence = ?2"),
            params![thread, evidence],
            read_lane,
        )
        .optional()?;
    if let Some(known) = known {
        return Ok(Upserted::Known(Box::new(known)));
    }
    sql.execute(
        "INSERT INTO agents_subagents (id, thread, turn, parent, item, title, role, model, state,
             why, can_stop, started_at, ended_at, prompt, report, evidence, crew, phase,
             background)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18,
             ?19)",
        params![
            lane.id,
            thread,
            lane.turn,
            lane.parent,
            item,
            lane.title,
            lane.role,
            lane.model,
            word(lane.state),
            lane.why,
            lane.can_stop,
            lane.started,
            lane.ended,
            lane.prompt,
            lane.report,
            evidence,
            lane.crew,
            lane.phase,
            lane.background
        ],
    )?;
    Ok(Upserted::New)
}

/// The lane `thread` keeps for the Harness's child session `evidence`,
/// as [`insert_lane`] kept it; none for a child it does not know.
pub fn lane_of_child(
    sql: &Connection,
    thread: ThreadId,
    evidence: &impl Serialize,
) -> Result<Option<SubagentId>, Error> {
    Ok(sql
        .query_row(
            "SELECT id FROM agents_subagents WHERE thread = ?1 AND evidence = ?2",
            params![thread, json(evidence)?],
            |row| row.get(0),
        )
        .optional()?)
}

/// Keeps what `lane` is now, by its ID; its Thread, turn, parent and
/// anchor stay.
pub fn set_lane(sql: &Connection, lane: &Subagent) -> Result<(), Error> {
    sql.execute(
        "UPDATE agents_subagents SET title = ?2, role = ?3, model = ?4, state = ?5, why = ?6,
             can_stop = ?7, ended_at = ?8, prompt = ?9, report = ?10, crew = ?11, phase = ?12,
             background = ?13
         WHERE id = ?1",
        params![
            lane.id,
            lane.title,
            lane.role,
            lane.model,
            word(lane.state),
            lane.why,
            lane.can_stop,
            lane.ended,
            lane.prompt,
            lane.report,
            lane.crew,
            lane.phase,
            lane.background
        ],
    )?;
    Ok(())
}

/// Keeps `launch`, the tool use that launched lane `sub`, which Claude's
/// raw frames name it by.
pub fn set_launch(sql: &Connection, sub: SubagentId, launch: &str) -> Result<(), Error> {
    sql.execute(
        "UPDATE agents_subagents SET launch = ?2 WHERE id = ?1",
        params![sub, launch],
    )?;
    Ok(())
}

/// One lane and its Thread.
pub fn subagent(sql: &Connection, id: SubagentId) -> Result<Option<(ThreadId, Subagent)>, Error> {
    Ok(sql
        .query_row(&format!("{LANE} WHERE id = ?1"), params![id], |row| {
            Ok((row.get(13)?, read_lane(row)?))
        })
        .optional()?)
}

/// The Thread's lanes, nested ones too, in the order they started.
pub fn subagents(sql: &Connection, thread: ThreadId) -> Result<Vec<Subagent>, Error> {
    let mut statement = sql.prepare(&format!("{LANE} WHERE thread = ?1 ORDER BY rowid"))?;
    let rows = statement.query_map(params![thread], read_lane)?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// The lanes lane `sub` started, in the order they started.
pub fn children(sql: &Connection, sub: SubagentId) -> Result<Vec<Subagent>, Error> {
    let mut statement = sql.prepare(&format!(
        "{LANE} WHERE thread = ({LANES_THREAD}) AND parent = ?1 ORDER BY rowid"
    ))?;
    let rows = statement.query_map(params![sub], read_lane)?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// The states of a lane at work, as its row keeps them: it runs or asks.
fn at_work() -> [String; 2] {
    AT_WORK.map(word)
}

/// The states of a lane at work, as [`SubagentState::works`] has them.
const AT_WORK: [SubagentState; 2] = [SubagentState::Running, SubagentState::Asks];

/// Whether a lane of the Thread is at work, and a direct one.
pub fn lanes_at_work(sql: &Connection, thread: ThreadId) -> Result<Lanes, Error> {
    let [running, asks] = at_work();
    let (work, direct) = sql.query_row(
        "SELECT EXISTS (SELECT 1 FROM agents_subagents
                        WHERE thread = ?1 AND state IN (?2, ?3)),
                EXISTS (SELECT 1 FROM agents_subagents
                        WHERE thread = ?1 AND state IN (?2, ?3) AND parent IS NULL)",
        params![thread, running, asks],
        |row| Ok((row.get::<_, bool>(0)?, row.get::<_, bool>(1)?)),
    )?;
    // A Crew at work is the Agent's own work outliving its turn, as a
    // direct lane is: fork and rewind wait for it, and Stop reaches it.
    let crew = crew_at_work(sql, thread)?;
    Ok(Lanes {
        work: work || crew,
        direct: direct || crew,
    })
}

/// Whether a lane of the Thread has not ended: it works, or waits for a
/// slot in a Crew (ADR 0103).
pub fn lanes_unended(sql: &Connection, thread: ThreadId) -> Result<bool, Error> {
    let [running, asks] = at_work();
    Ok(sql.query_row(
        "SELECT EXISTS (SELECT 1 FROM agents_subagents
                        WHERE thread = ?1 AND state IN (?2, ?3, ?4))",
        params![thread, running, asks, word(SubagentState::Queued)],
        |row| row.get(0),
    )?)
}

/// Whether a lane or a Crew of any of the Project's Threads is at work.
pub fn any_lane_at_work(sql: &Connection) -> Result<bool, Error> {
    let [running, asks] = at_work();
    Ok(sql.query_row(
        "SELECT EXISTS (SELECT 1 FROM agents_subagents WHERE state IN (?1, ?2))
             OR EXISTS (SELECT 1 FROM agents_crews WHERE state = ?3)",
        params![running, asks, word(CrewState::Working)],
        |row| row.get(0),
    )?)
}

/// The Project's lanes at work, each with its Thread, in the order they
/// started.
pub fn every_lane_at_work(sql: &Connection) -> Result<Vec<(ThreadId, Subagent)>, Error> {
    let [running, asks] = at_work();
    let mut statement = sql.prepare(&format!("{LANE} WHERE state IN (?1, ?2) ORDER BY rowid"))?;
    let rows = statement.query_map(params![running, asks], |row| {
        Ok((row.get(13)?, read_lane(row)?))
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// The words of lane `sub`'s last reply, if it replied.
pub fn last_lane_reply(sql: &Connection, sub: SubagentId) -> Result<Option<String>, Error> {
    Ok(sql
        .query_row(
            "SELECT json_extract(body, '$.text') FROM agents_items
             WHERE sub = ?1 AND json_extract(body, '$.kind') = 'message'
             ORDER BY rowid DESC LIMIT 1",
            params![sub],
            |row| row.get(0),
        )
        .optional()?)
}

/// The Thread's lane at work that started last, if one is.
pub fn newest_lane_at_work(sql: &Connection, thread: ThreadId) -> Result<Option<Subagent>, Error> {
    Ok(lanes_in(sql, thread, &AT_WORK)?.pop())
}

/// The Thread's lanes in any of `states`, in the order they started.
pub fn lanes_in(
    sql: &Connection,
    thread: ThreadId,
    states: &[SubagentState],
) -> Result<Vec<Subagent>, Error> {
    let words: Vec<String> = states.iter().copied().map(word).collect();
    let mut statement = sql.prepare(&format!(
        "{LANE} WHERE thread = ?1 AND state IN (SELECT value FROM json_each(?2)) ORDER BY rowid"
    ))?;
    let rows = statement.query_map(params![thread, json(&words)?], read_lane)?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// A Crew as its row reads, then its Thread.
const CREW: &str = "SELECT id, turn, title, description, phases, agents, state, why,
    started_at, ended_at, tokens, log, script, result, went_on, thread FROM agents_crews";

fn read_crew(row: &Row<'_>) -> rusqlite::Result<Crew> {
    Ok(Crew {
        id: row.get(0)?,
        turn: row.get(1)?,
        title: row.get(2)?,
        description: row.get(3)?,
        phases: column(row, 4)?,
        agents: column(row, 5)?,
        state: word_of(row, 6)?,
        why: row.get(7)?,
        started: row.get(8)?,
        ended: row.get(9)?,
        tokens: row
            .get::<_, Option<i64>>(10)?
            .map(|tokens| tokens.max(0) as u64),
        log: row.get(11)?,
        script: row.get(12)?,
        result: row.get(13)?,
        went_on: row.get(14)?,
    })
}

/// Keeps `crew`, a new Crew of `thread` that shows at `item`, Claude's task
/// `task` of run `run`; or, when the Thread keeps that task already, as a
/// frame said again, answers that one and writes nothing.
pub fn insert_crew(
    sql: &Connection,
    thread: ThreadId,
    crew: &Crew,
    item: ItemId,
    (task, run): (&str, Option<&str>),
) -> Result<Upserted<Crew>, Error> {
    if let Some(known) = crew_of_task(sql, thread, task)? {
        return Ok(Upserted::Known(Box::new(known)));
    }
    sql.execute(
        "INSERT INTO agents_crews (id, thread, turn, item, task, run, title, description,
             phases, agents, state, why, started_at, ended_at, tokens, log, script, result,
             went_on)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17,
             ?18, ?19)",
        params![
            crew.id,
            thread,
            crew.turn,
            item,
            task,
            run,
            crew.title,
            crew.description,
            json(&crew.phases)?,
            json(&crew.agents)?,
            word(crew.state),
            crew.why,
            crew.started,
            crew.ended,
            crew.tokens.map(|tokens| tokens as i64),
            crew.log,
            crew.script,
            crew.result,
            crew.went_on
        ],
    )?;
    Ok(Upserted::New)
}

/// Keeps what `crew` is now, by its ID; its Thread, turn, anchor, task and
/// run stay.
pub fn set_crew(sql: &Connection, crew: &Crew) -> Result<(), Error> {
    sql.execute(
        "UPDATE agents_crews SET title = ?2, description = ?3, phases = ?4, agents = ?5,
             state = ?6, why = ?7, ended_at = ?8, tokens = ?9, log = ?10, script = ?11,
             result = ?12, went_on = ?13
         WHERE id = ?1",
        params![
            crew.id,
            crew.title,
            crew.description,
            json(&crew.phases)?,
            json(&crew.agents)?,
            word(crew.state),
            crew.why,
            crew.ended,
            crew.tokens.map(|tokens| tokens as i64),
            crew.log,
            crew.script,
            crew.result,
            crew.went_on
        ],
    )?;
    Ok(())
}

/// One Crew and its Thread.
pub fn crew(sql: &Connection, id: CrewId) -> Result<Option<(ThreadId, Crew)>, Error> {
    Ok(sql
        .query_row(&format!("{CREW} WHERE id = ?1"), params![id], |row| {
            Ok((row.get(15)?, read_crew(row)?))
        })
        .optional()?)
}

/// The Thread's Crews, in the order they started.
pub fn crews(sql: &Connection, thread: ThreadId) -> Result<Vec<Crew>, Error> {
    let mut statement = sql.prepare(&format!("{CREW} WHERE thread = ?1 ORDER BY rowid"))?;
    let rows = statement.query_map(params![thread], read_crew)?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// The Thread's Crew that is Claude's task `task`, if it keeps one.
pub fn crew_of_task(sql: &Connection, thread: ThreadId, task: &str) -> Result<Option<Crew>, Error> {
    Ok(sql
        .query_row(
            &format!("{CREW} WHERE thread = ?1 AND task = ?2"),
            params![thread, task],
            read_crew,
        )
        .optional()?)
}

/// The Thread's Crew of Claude's run `run`, if it keeps one.
pub fn crew_of_run(sql: &Connection, thread: ThreadId, run: &str) -> Result<Option<Crew>, Error> {
    Ok(sql
        .query_row(
            &format!("{CREW} WHERE thread = ?1 AND run = ?2"),
            params![thread, run],
            read_crew,
        )
        .optional()?)
}

/// Whether a Crew of the Thread works.
pub fn crew_at_work(sql: &Connection, thread: ThreadId) -> Result<bool, Error> {
    Ok(sql.query_row(
        "SELECT EXISTS (SELECT 1 FROM agents_crews WHERE thread = ?1 AND state = ?2)",
        params![thread, word(CrewState::Working)],
        |row| row.get(0),
    )?)
}

/// The Project's Crews at work, each with its Thread, in the order they
/// started.
pub fn every_crew_at_work(sql: &Connection) -> Result<Vec<(ThreadId, Crew)>, Error> {
    let mut statement = sql.prepare(&format!("{CREW} WHERE state = ?1 ORDER BY rowid"))?;
    let rows = statement.query_map(params![word(CrewState::Working)], |row| {
        Ok((row.get(15)?, read_crew(row)?))
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// The Thread's Crew at work that started last.
pub fn working_crew(sql: &Connection, thread: ThreadId) -> Result<Option<Crew>, Error> {
    Ok(sql
        .query_row(
            &format!("{CREW} WHERE thread = ?1 AND state = ?2 ORDER BY rowid DESC LIMIT 1"),
            params![thread, word(CrewState::Working)],
            read_crew,
        )
        .optional()?)
}

/// The Crew the Thread's latest turn went on from, as its call says it
/// (ADR 0103, decision 33).
pub fn crew_went_on(
    sql: &Connection,
    thread: ThreadId,
    latest: Option<&LatestTurn>,
) -> Result<Option<CrewEnded>, Error> {
    let Some(latest) = latest else {
        return Ok(None);
    };
    let crew = sql
        .query_row(
            &format!("{CREW} WHERE thread = ?1 AND went_on = ?2 ORDER BY rowid DESC LIMIT 1"),
            params![thread, latest.turn],
            read_crew,
        )
        .optional()?;
    Ok(crew.map(|crew| {
        let failed = (crew.agents.iter())
            .filter(|agent| agent.state == crate::model::SubagentState::Failed)
            .count();
        CrewEnded {
            title: crew.title,
            state: crew.state,
            failed: u16::try_from(failed).unwrap_or(u16::MAX),
        }
    }))
}

/// A Question of the Thread's that a Crew's agent asked, `?1`.
const ASKED_BY_CREW: &str = "sub IS NULL AND json_extract(body, '$.kind') = 'question'
    AND json_extract(body, '$.crew') = ?1";

/// The Questions Crew `crew`'s agents asked that still wait for an answer.
pub fn crew_questions(sql: &Connection, crew: CrewId) -> Result<Vec<Item>, Error> {
    let mut statement = sql.prepare(&format!(
        "{ITEM} WHERE {ASKED_BY_CREW} AND {OPEN_QUESTION} ORDER BY rowid"
    ))?;
    let rows = statement.query_map(params![crew, open_word()?], read_item)?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// The calls Crew `crew`'s agents made between turns that have not ended.
pub fn crew_open_calls(sql: &Connection, crew: CrewId) -> Result<Vec<Item>, Error> {
    let open = [ToolStatus::Pending, ToolStatus::Running].map(word);
    let mut statement = sql.prepare(&format!(
        "{ITEM} WHERE crew = ?1 AND json_extract(body, '$.kind') = 'tool'
         AND json_extract(body, '$.status') IN (?2, ?3) ORDER BY rowid"
    ))?;
    let rows = statement.query_map(params![crew, open[0], open[1]], read_item)?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// What Crew `crew`'s agents did between turns: their calls and the
/// Questions they asked, in the order they came.
pub fn crew_items(sql: &Connection, crew: CrewId) -> Result<Vec<Item>, Error> {
    let mut statement = sql.prepare(&format!(
        "{ITEM} WHERE crew = ?1 OR ({ASKED_BY_CREW}) ORDER BY rowid"
    ))?;
    let rows = statement.query_map(params![crew], read_item)?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// Marks item `id` as a call Crew `crew`'s agent made.
pub fn set_item_crew(sql: &Connection, id: ItemId, crew: CrewId) -> Result<(), Error> {
    sql.execute(
        "UPDATE agents_items SET crew = ?2 WHERE id = ?1",
        params![id, crew],
    )?;
    Ok(())
}

/// The title of Crew `crew`, while it is kept.
pub fn crew_title(sql: &Connection, crew: CrewId) -> Result<Option<String>, Error> {
    Ok(sql
        .query_row(
            "SELECT title FROM agents_crews WHERE id = ?1",
            params![crew],
            |row| row.get(0),
        )
        .optional()?)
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

/// Every Visual an item of `thread` names (ADR 0037).
pub fn thread_visuals(sql: &Connection, thread: ThreadId) -> Result<Vec<VisualId>, Error> {
    let mut named = sql.prepare(
        "SELECT json_extract(body, '$.visual') FROM agents_items \
         WHERE thread = ?1 AND json_extract(body, '$.kind') = 'visual' ORDER BY rowid",
    )?;
    let ids = named.query_map(params![thread], |row| row.get(0))?;
    Ok(ids.collect::<Result<_, _>>()?)
}

/// Keeps that `thread` waits on `subject` of `source`'s facts, called
/// `label` where it shows, from `now`, for `lasts` milliseconds with no
/// news and until `until` by now, or, with no `ends`, that it no longer
/// does. Says whether that changed. A wait asked for again keeps when it
/// was set, takes the label given now, and its time starts again.
pub fn keep_wait(
    sql: &Connection,
    thread: ThreadId,
    (source, subject, label): (&str, &str, Option<&str>),
    ends: Option<(i64, i64)>,
    now: i64,
) -> Result<bool, Error> {
    let changed = if let Some((lasts, until)) = ends {
        sql.execute(
            "INSERT INTO agents_waits (thread, source, subject, set_at, label, lasts, until)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
             ON CONFLICT (thread, source, subject)
             DO UPDATE SET label = COALESCE(excluded.label, label),
                 lasts = excluded.lasts, until = excluded.until",
            params![thread, source, subject, now, label, lasts, until],
        )?
    } else {
        sql.execute(
            "DELETE FROM agents_waits WHERE thread = ?1 AND source = ?2 AND subject = ?3",
            params![thread, source, subject],
        )?
    };
    Ok(changed > 0)
}

/// News of `subject` of `source`'s facts came at `now`: the time of each
/// wait on it starts again.
pub fn renew_waits(sql: &Connection, source: &str, subject: &str, now: i64) -> Result<(), Error> {
    sql.execute(
        "UPDATE agents_waits SET until = ?3 + lasts WHERE source = ?1 AND subject = ?2",
        params![source, subject, now],
    )?;
    Ok(())
}

/// Each Task that waits, and when the first of its waits ends with no
/// news, in milliseconds since the epoch.
pub fn wait_ends(sql: &Connection) -> Result<Vec<(ThreadId, i64)>, Error> {
    let mut statement =
        sql.prepare_cached("SELECT thread, MIN(until) FROM agents_waits GROUP BY thread")?;
    let ends = statement.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?;
    Ok(ends.collect::<Result<_, _>>()?)
}

/// Whether a turn of `thread` runs or waits to.
pub fn goes_on(sql: &Connection, thread: ThreadId) -> Result<bool, Error> {
    let ongoing = [TurnState::Queued, TurnState::Running].map(word);
    Ok(sql.query_row(
        "SELECT EXISTS (SELECT 1 FROM agents_turns WHERE thread = ?1 AND state IN (?2, ?3))",
        params![thread, ongoing[0], ongoing[1]],
        |row| row.get(0),
    )?)
}

/// What `thread` waits on, the first set first: each by its label, a
/// Task of this Project by its title, or by its subject where it has
/// neither.
pub fn waits(sql: &Connection, thread: ThreadId) -> Result<Vec<WaitsOn>, Error> {
    let all = waits_up(sql, thread, i64::MAX)?;
    Ok(all.into_iter().map(|(on, ..)| on).collect())
}

/// The waits of `thread` whose time is up at `now`, as [`waits`] says
/// them, each with how long it lasted and when it was up, in
/// milliseconds.
pub fn waits_up(
    sql: &Connection,
    thread: ThreadId,
    now: i64,
) -> Result<Vec<(WaitsOn, i64, i64)>, Error> {
    let mut statement = sql.prepare_cached(
        "SELECT w.source, w.subject,
            COALESCE(w.label, NULLIF(t.title, ''),
                CASE WHEN t.id IS NOT NULL THEN ?3 WHEN w.source = ?2 THEN ?4 ELSE w.subject END),
            w.set_at, COALESCE(w.lasts, 0), COALESCE(w.until, 0)
         FROM agents_waits w
         LEFT JOIN agents_threads t ON w.source = ?2 AND t.id = w.subject
         WHERE w.thread = ?1 AND COALESCE(w.until, 0) <= ?5 ORDER BY w.set_at, w.rowid",
    )?;
    let (task, elsewhere) = (crate::waits::TASK, crate::waits::ELSEWHERE);
    let waits = statement.query_map(
        params![thread, task, crate::model::UNTITLED, elsewhere, now],
        |row| {
            let on = WaitsOn {
                source: row.get(0)?,
                subject: row.get(1)?,
                label: row.get(2)?,
                since: row.get(3)?,
            };
            Ok((on, row.get(4)?, row.get(5)?))
        },
    )?;
    Ok(waits.collect::<Result<_, _>>()?)
}

pub type Waiter = (ThreadId, Option<String>);
/// The Tasks that wait on `subject` of `source`'s facts, the first to
/// wait first, each with its wait's label, if its App gave one.
pub fn waiting(sql: &Connection, source: &str, subject: &str) -> Result<Vec<Waiter>, Error> {
    let mut statement = sql.prepare(
        "SELECT thread, label FROM agents_waits WHERE source = ?1 AND subject = ?2 ORDER BY set_at, rowid",
    )?;
    let threads = statement.query_map(params![source, subject], |row| row.try_into())?;
    Ok(threads.collect::<Result<_, _>>()?)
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

/// Keeps that `watcher`, a Task of another Project, waits for a turn of
/// `thread` to end.
pub fn keep_watcher(sql: &Connection, thread: ThreadId, watcher: Place) -> Result<(), Error> {
    sql.execute(
        "INSERT OR IGNORE INTO agents_watchers (thread, project, watcher) VALUES (?1, ?2, ?3)",
        params![thread, watcher.project, watcher.thread],
    )?;
    Ok(())
}

/// The Tasks of other Projects that wait for a turn of `thread` to end,
/// which are kept no longer.
pub fn take_watchers(sql: &Connection, thread: ThreadId) -> Result<Vec<Place>, Error> {
    let mut statement = sql.prepare_cached(
        "DELETE FROM agents_watchers WHERE thread = ?1 RETURNING project, watcher",
    )?;
    let places = statement.query_map(params![thread], |row| {
        Ok(Place {
            project: row.get(0)?,
            thread: row.get(1)?,
        })
    })?;
    Ok(places.collect::<Result<_, _>>()?)
}

/// Each table that holds a Thread's rows, its own first, and which of
/// their rows are the Thread's, with `?1` its ID. A table added later that
/// holds a Thread's rows joins it, or a move leaves them behind. Its
/// images' rows go apart ([`crate::moving::rows::thread_images`]), and the index of its
/// messages is written again where they go ([`search`]).
pub(crate) const THREAD_TABLES: [(&str, &str); 9] = [
    ("agents_threads", "id = ?1"),
    ("agents_turns", "thread = ?1"),
    ("agents_items", "thread = ?1"),
    ("agents_held", "thread = ?1"), // what waits for its Person's yes (ADR 0166)
    ("agents_answers", "thread = ?1"), // the answers it took, taken once where it is
    ("agents_notices", "thread = ?1"),
    // What it waits on (ADR 0159), but this Project's Tasks
    // (`waits::TASK`), which are not where it goes.
    ("agents_waits", "thread = ?1 AND source != 'agents'"),
    // Its sub-agents' lanes (ADR 0103), whose entries are its items.
    ("agents_subagents", "thread = ?1"),
    // Its Crews (ADR 0103).
    ("agents_crews", "thread = ?1"),
];

/// Takes `thread` out of the module's tables, every row of it, and its
/// messages out of the index. The images its items carried wait from
/// `now` as a draft's do, and go with the sweep unless an item left here
/// names them, as a fork's.
pub fn forget_thread(sql: &Connection, thread: ThreadId, now: i64) -> Result<(), Error> {
    const ITEMS: &str = "SELECT id FROM agents_items WHERE thread = ?1";
    sql.execute(
        &format!("UPDATE agents_images SET item = NULL, added_at = ?2 WHERE item IN ({ITEMS})"),
        params![thread, now],
    )?;
    search::unindex(sql, ITEMS, params![thread])?;
    for (table, whose) in THREAD_TABLES.iter().rev() {
        sql.execute(
            &format!("DELETE FROM {table} WHERE {whose}"),
            params![thread],
        )?;
    }
    // And the waits that did not go with it.
    sql.execute(
        "DELETE FROM agents_waits WHERE thread = ?1",
        params![thread],
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::doing::AtWork;
    use crate::listing::{asking, lane_label, threads};
    use crate::model::{Choice, Field, Subagents};
    use crate::moving::rows::{ThreadRows, keep_images, thread_images};

    /// The list of Tasks reads no Thread's every item: a Thread's latest
    /// message is found from its turns, and its open Questions by the
    /// index of questions, which the query takes only in the index's words.
    #[test]
    fn a_listed_thread_is_read_by_its_indexes() {
        let sql = migrated();
        let plan = |query: &str, values: &[&dyn rusqlite::ToSql]| {
            let mut statement = sql.prepare(&format!("EXPLAIN QUERY PLAN {query}")).unwrap();
            let rows = statement.query_map(values, |row| row.get::<_, String>(3));
            rows.unwrap()
                .map(Result::unwrap)
                .collect::<Vec<_>>()
                .join("\n")
        };
        let asked = format!("SELECT id FROM agents_items WHERE thread = ?1 AND {OPEN_QUESTION}");
        let read = plan(&asked, &[&"t", &"open"]);
        assert!(read.contains("agents_items_questions"), "{read}");
        let read = plan(LATEST_MESSAGE, &[&"t"]);
        assert!(read.contains("agents_turns_by_thread"), "{read}");
        assert!(read.contains("sqlite_autoindex_agents_items_1"), "{read}");
        assert!(!read.contains("agents_items_by_thread"), "{read}");
        // An Arc's unread, by its turns, then their items alone.
        let read = plan(UNREAD, &[&"t"]);
        assert!(read.contains("agents_turns_by_thread"), "{read}");
        assert!(read.contains("agents_items_by_turn"), "{read}");
        assert!(!read.contains("agents_items_by_thread"), "{read}");
    }

    /// The list's latest message is the one its latest turn was asked
    /// with, not a reply; none before any turn.
    #[test]
    fn a_listed_threads_message_is_its_latest_turns() {
        let kept = kept();
        assert_eq!(latest_message(&kept.sql, kept.thread).unwrap(), None);
        for text in ["first", "second"] {
            let (turn, _) = kept.turn(text);
            kept.put(Some(turn), reply("a reply"), None);
        }
        let latest = latest_message(&kept.sql, kept.thread).unwrap();
        assert_eq!(latest.as_deref(), Some("second"));
    }

    fn migrated() -> Connection {
        let sql = Connection::open_in_memory().unwrap();
        for migration in MIGRATIONS {
            sql.execute_batch(migration).unwrap();
        }
        sql
    }

    /// A turn kept before a turn kept the news that opened it has none,
    /// and one opened after keeps it (#3300).
    #[test]
    fn a_turn_kept_from_before_news_was_kept_has_none_and_one_after_keeps_it() {
        let sql = Connection::open_in_memory().unwrap();
        let news = |m: &&str| m.contains("ADD COLUMN news");
        let (before, from) = MIGRATIONS.split_at(MIGRATIONS.iter().position(news).unwrap());
        for migration in before {
            sql.execute_batch(migration).unwrap();
        }
        let (thread, old, new) = (ThreadId::new(), TurnId::new(), TurnId::new());
        sql.pragma_update(None, "foreign_keys", false).unwrap();
        let turn = |turn| {
            sql.execute(
                "INSERT INTO agents_turns (id, thread, agent, author, message, state, created_at)
                 VALUES (?1, ?2, '', '', '', 'done', 0)",
                params![turn, thread],
            )
            .unwrap()
        };
        turn(old);
        sql.execute_batch(from[0]).unwrap();
        turn(new);
        let set = "UPDATE agents_turns SET news = '#7' WHERE id = ?1";
        sql.execute(set, params![new]).unwrap();
        let news = |turn: TurnId| -> Option<String> {
            let read = "SELECT news FROM agents_turns WHERE id = ?1";
            sql.query_row(read, params![turn], |row| row.get(0))
                .unwrap()
        };
        assert_eq!((news(old), news(new).as_deref()), (None, Some("#7")));
    }

    /// An answer a turn of this Project has from before answers were
    /// kept apart is taken once still, as one that comes now is.
    #[test]
    fn an_answer_a_turn_has_from_before_is_taken_once_as_one_that_comes_now() {
        let sql = Connection::open_in_memory().unwrap();
        let apart = |m: &&str| m.contains("CREATE TABLE agents_answers");
        let at = MIGRATIONS.iter().position(apart).unwrap();
        let (before, from) = MIGRATIONS.split_at(at);
        for migration in before {
            sql.execute_batch(migration).unwrap();
        }
        let (thread, turn, had) = (ThreadId::new(), TurnId::new(), TurnId::new());
        // A turn's row alone, of no Thread kept here.
        sql.pragma_update(None, "foreign_keys", false).unwrap();
        sql.execute(
            "INSERT INTO agents_turns (id, thread, agent, author, message, state, created_at)
             VALUES (?1, ?2, '', '', '', 'done', 0)",
            params![turn, thread],
        )
        .unwrap();
        sql.execute(
            "INSERT INTO agents_askers (turn, asker, answers) VALUES (?1, '{}', ?2)",
            params![turn, had],
        )
        .unwrap();
        for migration in from {
            sql.execute_batch(migration).unwrap();
        }
        assert!(!keep_answer(&sql, had, thread).unwrap());
        let comes = TurnId::new();
        assert!(keep_answer(&sql, comes, thread).unwrap());
        assert!(!keep_answer(&sql, comes, thread).unwrap());
    }

    #[test]
    fn a_thread_runs_one_turn_and_one_that_ran_two_keeps_the_outboxs() {
        let sql = Connection::open_in_memory().unwrap();
        let at = MIGRATIONS
            .iter()
            .position(|m| m.contains("agents_turns_one_running"))
            .unwrap();
        let (before, from) = MIGRATIONS.split_at(at);
        for migration in before {
            sql.execute_batch(migration).unwrap();
        }
        let agent = AgentId::new();
        let thread = ThreadId::new();
        let summary = ThreadSummary {
            kind: Default::default(),
            main: false,
            id: thread,
            harness: "fake".to_owned(),
            title: "Hello".to_owned(),
            updated_at: 0,
            was: None,
            copy: None,
            plan: Vec::new(),
        };
        let author = Participant::Agent(agent);
        insert_thread(&sql, &summary, agent, author, &Settings::default()).unwrap();
        let running = |opener: Opener, at: i64| {
            let turn = Turn {
                id: TurnId::new(),
                thread,
                agent,
                message: ItemId::new(),
                state: TurnState::Running,
                opener,
                from_thread: None,
                stopping: false,
            };
            insert_turn(&sql, &turn, author, at, &Settings::default()).unwrap();
            turn.id
        };
        let sent = running(Opener::Person, 1);
        let own = running(Opener::ByItself, 2);
        for migration in from {
            sql.execute_batch(migration).unwrap();
        }
        let state = |id| turn(&sql, id).unwrap().unwrap().state;
        assert_eq!(state(sent), TurnState::Running);
        assert_eq!(state(own), TurnState::Interrupted);
        assert!(
            sql.execute(
                "UPDATE agents_turns SET state = 'running' WHERE id = ?1",
                params![own],
            )
            .is_err(),
            "a second turn cannot run"
        );
    }

    #[test]
    fn an_arc_counts_its_agents_messages_after_the_turn_its_person_saw() {
        let sql = migrated();
        let (agent, person) = (AgentId::new(), PersonId::new());
        let (by_agent, by_person) = (Participant::Agent(agent), Participant::Person(person));
        let summary = ThreadSummary {
            kind: TaskKind::Arc,
            main: false,
            id: ThreadId::new(),
            harness: "fake".to_owned(),
            title: "Arc".to_owned(),
            updated_at: 0,
            was: None,
            copy: None,
            plan: Vec::new(),
        };
        let arc = summary.id;
        insert_thread(&sql, &summary, agent, by_person, &Settings::default()).unwrap();
        set_kind(&sql, arc, TaskKind::Arc, false, None).unwrap();
        let turn = |at, opener| {
            let turn = Turn {
                id: TurnId::new(),
                thread: arc,
                agent,
                message: ItemId::new(),
                state: TurnState::Done,
                opener,
                from_thread: None,
                stopping: false,
            };
            insert_turn(&sql, &turn, by_person, at, &Settings::default()).unwrap();
            turn.id
        };
        let item = |turn, author, message: bool| {
            let body = match message {
                true => reply("Done."),
                false => call(crate::model::ToolKind::Read),
            };
            let item = Item {
                id: ItemId::new(),
                turn: Some(turn),
                author,
                at: 0,
                body,
            };
            insert_item(&sql, arc, &item, None).unwrap();
        };
        let unread = || unread(&sql, arc).unwrap();

        // The Person's words and the Agent's tool steps are none.
        let first = turn(2, Opener::Person);
        item(first, by_person, true);
        item(first, by_agent, true);
        item(first, by_agent, false);
        assert_eq!(unread(), 1);
        set_seen(&sql, arc, Some(first)).unwrap();
        assert_eq!(unread(), 0);
        // A turn that wrote the Person nothing, as one that woke it.
        let woke = turn(3, Opener::Told);
        item(woke, by_agent, false);
        assert_eq!(unread(), 0);
        // Another Task asks it: its reply goes there.
        let asked = turn(4, Opener::Asked);
        item(asked, by_agent, true);
        assert_eq!(unread(), 0);
        // Another Task's Agent tells it: its own Agent's alone count, in
        // the order turns were written, whatever a clock said.
        let told = turn(1, Opener::Tell);
        item(told, Participant::Agent(AgentId::new()), true);
        item(told, by_agent, true);
        item(told, by_agent, true);
        assert_eq!(unread(), 2);
        // Marked unread, none seen: its latest turn's that began, of its
        // Person's, not one asked or still queued.
        let latest = turn(5, Opener::Person);
        item(latest, by_agent, true);
        set_seen(&sql, arc, None).unwrap();
        assert_eq!(unread(), 1);
        turn(6, Opener::Asked);
        sql.execute(
            "UPDATE agents_turns SET state = 'queued' WHERE id = ?1",
            params![turn(7, Opener::Tell)],
        )
        .unwrap();
        assert_eq!(unread(), 1);
    }

    #[test]
    fn a_turn_from_before_was_opened_by_its_message() {
        let sql = Connection::open_in_memory().unwrap();
        let at = MIGRATIONS
            .iter()
            .position(|m| m.contains("opener"))
            .unwrap();
        let (before, from) = MIGRATIONS.split_at(at);
        for migration in before {
            sql.execute_batch(migration).unwrap();
        }
        let agent = AgentId::new();
        let summary = ThreadSummary {
            kind: Default::default(),
            main: false,
            id: ThreadId::new(),
            harness: "fake".to_owned(),
            title: "Hello".to_owned(),
            updated_at: 0,
            was: None,
            copy: None,
            plan: Vec::new(),
        };
        let author = Participant::Agent(agent);
        insert_thread(&sql, &summary, agent, author, &Settings::default()).unwrap();
        // As an engine of then wrote its items.
        let old = |body: Body| {
            let item = ItemId::new();
            sql.execute(
                "INSERT INTO agents_items (id, thread, author, at, body) VALUES (?1, ?2, ?3, 0, ?4)",
                params![item, summary.id, json(&author).unwrap(), json(&body).unwrap()],
            )
            .unwrap();
            let turn = TurnId::new();
            sql.execute(
                "INSERT INTO agents_turns (id, thread, agent, author, message, state, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, 'done', 0)",
                params![turn, summary.id, agent, json(&author).unwrap(), item],
            )
            .unwrap();
            turn
        };
        let asked = old(Body::Message {
            text: "Hi".to_owned(),
            images: Vec::new(),
            answers: false,
            tells: false,
            from: None,
        });
        let own = old(Body::Notice {
            text: "It went on by itself.".to_owned(),
        });
        for migration in from {
            sql.execute_batch(migration).unwrap();
        }
        let opener = |id| turn(&sql, id).unwrap().unwrap().opener;
        assert_eq!(opener(asked), Opener::Person);
        assert_eq!(opener(own), Opener::ByItself, "its message is a notice");
        let openers = openers(&sql, summary.id).unwrap();
        assert_eq!(
            openers,
            HashMap::from([(asked, Opener::Person), (own, Opener::ByItself)])
        );
    }

    #[test]
    fn a_turn_keeps_when_it_ran() {
        let sql = migrated();
        let agent = AgentId::new();
        let thread = ThreadSummary {
            kind: Default::default(),
            main: false,
            id: ThreadId::new(),
            harness: "fake".to_owned(),
            title: "Hello".to_owned(),
            updated_at: 0,
            was: None,
            copy: None,
            plan: Vec::new(),
        };
        insert_thread(
            &sql,
            &thread,
            agent,
            Participant::Agent(agent),
            &Settings::default(),
        )
        .unwrap();
        let turn = Turn {
            id: TurnId::new(),
            thread: thread.id,
            agent,
            message: ItemId::new(),
            state: TurnState::Queued,
            opener: Opener::Person,
            from_thread: None,
            stopping: false,
        };
        let settings = Settings::default();
        insert_turn(&sql, &turn, Participant::Agent(agent), 10, &settings).unwrap();
        let times = || {
            let view = turns(&sql, thread.id).unwrap().pop().unwrap();
            (view.started, view.ended)
        };
        assert_eq!(times(), (None, None), "a turn that waits has not run");
        set_turn(&sql, turn.id, TurnState::Running, None, None, 20).unwrap();
        assert_eq!(times(), (Some(20), None));
        set_turn(&sql, turn.id, TurnState::Done, None, None, 85).unwrap();
        assert_eq!(times(), (Some(20), Some(85)));
        let planned = Turn {
            id: TurnId::new(),
            ..turn
        };
        let plan = Settings {
            plan: true,
            ..Settings::default()
        };
        insert_turn(&sql, &planned, Participant::Agent(agent), 90, &plan).unwrap();
        let plans: Vec<bool> = turns(&sql, thread.id)
            .unwrap()
            .iter()
            .map(|t| t.plan)
            .collect();
        assert_eq!(plans, [false, true], "a turn keeps whether it made a plan");
    }

    #[test]
    fn a_listed_thread_says_where_its_work_stands() {
        let sql = migrated();
        let agent = AgentId::new();
        let author = Participant::Agent(agent);
        let summary = ThreadSummary {
            kind: Default::default(),
            main: false,
            id: ThreadId::new(),
            harness: "fake".to_owned(),
            title: "Hello".to_owned(),
            updated_at: 0,
            was: None,
            copy: None,
            plan: Vec::new(),
        };
        let settings = Settings::default();
        insert_thread(&sql, &summary, agent, author, &settings).unwrap();
        let listed = || threads(&sql, &AtWork::new()).unwrap().remove(0);
        assert_eq!(listed().latest, None, "no turn began yet");

        let mut at = 0;
        let mut add = |state: TurnState| {
            at += 1;
            let turn = Turn {
                id: TurnId::new(),
                thread: summary.id,
                agent,
                message: ItemId::new(),
                state,
                opener: Opener::Person,
                from_thread: None,
                stopping: false,
            };
            insert_turn(&sql, &turn, author, at, &settings).unwrap();
            turn.id
        };
        let ran = add(TurnState::Running);
        add(TurnState::Queued);
        let running = Some(LatestTurn {
            turn: ran,
            state: TurnState::Running,
            began: 1,
            reason: None,
            note: None,
            failure: None,
            into_wait: false,
        });
        assert_eq!(listed().latest, running, "a turn that waits never began");
        set_turn(&sql, ran, TurnState::Running, None, None, 7).unwrap();
        assert_eq!(listed().latest.unwrap().began, 7, "it began when it ran");
        set_turn(&sql, ran, TurnState::Failed, Some("It broke."), None, 100).unwrap();
        set_note(&sql, ran, "Tried twice.").unwrap();
        add(TurnState::Withdrawn);
        assert_eq!(
            listed().latest,
            Some(LatestTurn {
                turn: ran,
                state: TurnState::Failed,
                began: 7,
                reason: Some("It broke.".to_owned()),
                note: Some("Tried twice.".to_owned()),
                failure: None,
                into_wait: false,
            }),
            "nor one a Person took back"
        );

        let allow = Choice {
            id: "allow".to_owned(),
            name: "Allow".to_owned(),
            allows: true,
            always: false,
        };
        let asked = |state: QuestionState, form: Option<Vec<Field>>| {
            let item = Item {
                id: ItemId::new(),
                turn: Some(ran),
                author,
                at: 0,
                body: Body::Question {
                    title: "Which?".to_owned(),
                    choices: vec![allow.clone()],
                    form: form.clone(),
                    plan: None,
                    state,
                    answer: None,
                    values: None,
                    sub: None,
                    crew: None,
                    start: None,
                    app: None,
                    moves_to: None,
                    note: None,
                    held: None,
                },
            };
            insert_item(&sql, summary.id, &item, None).unwrap();
            item.id
        };
        let question = |state| asked(state, None);
        question(QuestionState::Answered);
        let first = question(QuestionState::Open);
        question(QuestionState::Closed);
        let second = question(QuestionState::Open);
        let asking: Vec<_> = listed().asking.into_iter().map(|a| a.item).collect();
        assert_eq!(asking, [first, second], "only open Questions ask");
        assert_eq!(
            listed().asking[0].title,
            "Which?",
            "each names what it asks"
        );
        // A click answers one with no form: its choices are listed.
        assert_eq!(listed().asking[0].choices, std::slice::from_ref(&allow));
        asked(QuestionState::Open, Some(Vec::new()));
        assert!(
            listed().asking[2].choices.is_empty(),
            "one with a form is answered in its Task"
        );
    }

    #[test]
    fn a_listed_thread_says_how_many_lines_its_latest_turn_that_ended_changed() {
        let sql = migrated();
        let agent = AgentId::new();
        let author = Participant::Agent(agent);
        let settings = Settings::default();
        let summary = |title: &str| ThreadSummary {
            kind: Default::default(),
            main: false,
            id: ThreadId::new(),
            harness: "fake".to_owned(),
            title: title.to_owned(),
            updated_at: 0,
            was: None,
            copy: None,
            plan: Vec::new(),
        };
        let (thread, fork) = (summary("Hello"), summary("Hello fork"));
        insert_thread(&sql, &thread, agent, author, &settings).unwrap();
        insert_thread(&sql, &fork, agent, author, &settings).unwrap();
        let listed = |id: ThreadId| {
            let all = threads(&sql, &AtWork::new()).unwrap();
            all.into_iter().find(|t| t.thread.id == id).unwrap()
        };
        let mut at = 0;
        let mut add = |state: TurnState| {
            at += 1;
            let turn = Turn {
                id: TurnId::new(),
                thread: thread.id,
                agent,
                message: ItemId::new(),
                state,
                opener: Opener::Person,
                from_thread: None,
                stopping: false,
            };
            insert_turn(&sql, &turn, author, at, &settings).unwrap();
            turn.id
        };
        let lines = Some(ChangedLines {
            added: 38,
            removed: 9,
        });
        let first = add(TurnState::Running);
        set_turn(&sql, first, TurnState::Done, None, None, 5).unwrap();
        set_changed_lines(&sql, first, lines).unwrap();
        assert_eq!(listed(thread.id).changed_lines, lines);

        let second = add(TurnState::Running);
        add(TurnState::Withdrawn);
        assert_eq!(
            listed(thread.id).changed_lines,
            lines,
            "the one before's, while another runs or was taken back"
        );
        copy_turns(&sql, (thread.id, agent), first, (fork.id, agent)).unwrap();
        assert_eq!(listed(fork.id).changed_lines, lines, "a fork keeps it");
        set_turn(&sql, second, TurnState::Stopped, None, None, 9).unwrap();
        set_changed_lines(&sql, second, None).unwrap();
        assert_eq!(listed(thread.id).changed_lines, None, "it changed none");
    }

    #[test]
    fn a_turn_s_calls_are_its_own_tools_and_its_lanes_edits() {
        use crate::model::ToolKind;
        let kept = kept();
        let (turn, _) = kept.turn("Fix it");
        let (other, _) = kept.turn("And this");
        let lane = kept.lane(turn, None);
        let first = kept.put(Some(turn), call(ToolKind::Read), None);
        kept.put(Some(turn), reply("Looking"), None);
        let edited = kept.put(Some(turn), call(ToolKind::Edit), Some(lane.id));
        kept.put(Some(turn), call(ToolKind::Read), Some(lane.id));
        let later = kept.lane(other, None);
        kept.put(Some(other), call(ToolKind::Edit), Some(later.id));
        kept.put(Some(other), call(ToolKind::Edit), None);
        kept.put(None, call(ToolKind::Edit), None);
        let moved = kept.put(Some(turn), call(ToolKind::Move), Some(lane.id));
        let last = kept.put(Some(turn), call(ToolKind::Edit), None);
        let (own, edits) = turn_calls(&kept.sql, kept.thread, turn).unwrap();
        assert_eq!(kept.ids(own), [first, last], "its own tool calls");
        assert_eq!(kept.ids(edits), [edited, moved], "its lanes' edits");
    }

    #[test]
    fn older_threads_learn_their_harness_from_their_agents_files() {
        let sql = Connection::open_in_memory().unwrap();
        for migration in MIGRATIONS {
            sql.execute_batch(migration).unwrap();
        }
        let (writer, gone) = (AgentId::new(), AgentId::new());
        for (title, agent) in [("by Writer", writer), ("by one whose file went", gone)] {
            sql.execute(
                "INSERT INTO agents_threads (id, agent, author, title, created_at, updated_at)
                 VALUES (?1, ?2, '{}', ?3, 0, 0)",
                params![ThreadId::new(), agent, title],
            )
            .unwrap();
        }
        let agents = [(writer, "codex".to_owned())];
        fill_harnesses(&sql, &agents).unwrap();
        fill_harnesses(&sql, &[(writer, "claude".to_owned())]).unwrap();
        let mut named: Vec<_> = threads(&sql, &AtWork::new())
            .unwrap()
            .into_iter()
            .map(|t| (t.thread.title, t.thread.harness))
            .collect();
        named.sort();
        assert_eq!(
            named,
            [
                ("by Writer".to_owned(), "codex".to_owned()),
                ("by one whose file went".to_owned(), String::new()),
            ],
            "a Harness once named stays"
        );
    }

    #[test]
    fn a_thread_from_before_is_the_child_of_the_agent_that_started_it() {
        let sql = Connection::open_in_memory().unwrap();
        let at = MIGRATIONS
            .iter()
            .position(|m| m.contains("ADD COLUMN parent"))
            .unwrap();
        let (before, from) = MIGRATIONS.split_at(at);
        for migration in before {
            sql.execute_batch(migration).unwrap();
        }
        let person = Participant::Person(banda_kernel::PersonId::new());
        let started = |title: &str, author: Participant, updated_at: i64| {
            let summary = ThreadSummary {
                kind: Default::default(),
                main: false,
                id: ThreadId::new(),
                harness: "fake".to_owned(),
                title: title.to_owned(),
                updated_at,
                was: None,
                copy: None,
                plan: Vec::new(),
            };
            let agent = AgentId::new();
            insert_thread(&sql, &summary, agent, author, &Settings::default()).unwrap();
            (summary.id, agent)
        };
        let (plan, planner) = started("Plan", person, 1);
        let (child, _) = started("Look around", Participant::Agent(planner), 2);
        let (own, _) = started("By hand", person, 3);
        let (fork, _) = started("Plan fork", Participant::Agent(planner), 4);
        set_forked_from(&sql, fork, plan).unwrap();
        let (stray, _) = started(
            "By an Agent now gone",
            Participant::Agent(AgentId::new()),
            5,
        );
        for migration in from {
            sql.execute_batch(migration).unwrap();
        }
        let parents: HashMap<_, _> = threads(&sql, &AtWork::new())
            .unwrap()
            .into_iter()
            .map(|t| (t.thread.id, t.parent))
            .collect();
        assert_eq!(parents[&child], Some(plan), "its Agent's Task");
        for none in [plan, own, fork, stray] {
            assert_eq!(parents[&none], None);
        }
    }

    #[test]
    fn an_unsent_sweep_keeps_images_still_referenced_by_a_fork() {
        let sql = migrated();
        let agent = AgentId::new();
        let author = Participant::Agent(agent);
        let summary = ThreadSummary {
            kind: Default::default(),
            main: false,
            id: ThreadId::new(),
            harness: "fake".into(),
            title: "Fork".into(),
            updated_at: 0,
            was: None,
            copy: None,
            plan: Vec::new(),
        };
        insert_thread(&sql, &summary, agent, author, &Settings::default()).unwrap();
        for tool in [false, true] {
            let image = Image {
                id: ImageId::new(),
                mime: "image/png".into(),
                name: None,
                size: 8,
            };
            attach_image(&sql, &image, author, 0).unwrap();
            let body = if tool {
                Body::Tool {
                    about: None,
                    title: "Shot".into(),
                    tool: crate::model::ToolKind::Fetch,
                    status: crate::model::ToolStatus::Done,
                    content: vec![ToolContent::Image {
                        image: image.clone(),
                    }],
                    output: None,
                    more: false,
                }
            } else {
                Body::Message {
                    text: "Shot".into(),
                    images: vec![image.clone()],
                    answers: false,
                    tells: false,
                    from: None,
                }
            };
            let item = Item {
                id: ItemId::new(),
                turn: None,
                author,
                at: 0,
                body,
            };
            put(&sql, summary.id, &item, None, None).unwrap();
            assert!(
                drop_unsent_images(&sql, 10).unwrap().is_empty(),
                "the surviving fork still names it"
            );
            sql.execute("DELETE FROM agents_items WHERE id = ?1", params![item.id])
                .unwrap();
            assert_eq!(drop_unsent_images(&sql, 10).unwrap(), vec![image.id]);
        }
    }
    #[test]
    fn replaced_tool_images_wait_the_grace_period_before_they_are_swept() {
        let sql = migrated();
        let agent = AgentId::new();
        let author = Participant::Agent(agent);
        let summary = ThreadSummary {
            kind: Default::default(),
            main: false,
            id: ThreadId::new(),
            harness: "fake".into(),
            title: "Shot".into(),
            updated_at: 0,
            was: None,
            copy: None,
            plan: Vec::new(),
        };
        insert_thread(&sql, &summary, agent, author, &Settings::default()).unwrap();
        let image = || Image {
            id: ImageId::new(),
            mime: "image/png".into(),
            name: None,
            size: 8,
        };
        let old = image();
        let new = image();
        let mut item = Item {
            id: ItemId::new(),
            turn: None,
            author,
            at: 0,
            body: Body::Tool {
                about: None,
                title: "Shot".into(),
                tool: crate::model::ToolKind::Fetch,
                status: crate::model::ToolStatus::Running,
                content: vec![ToolContent::Image { image: old.clone() }],
                output: None,
                more: false,
            },
        };
        put(&sql, summary.id, &item, None, None).unwrap();
        tool_images(
            &sql,
            &[ToolContent::Image { image: old.clone() }],
            item.id,
            author,
            0,
        )
        .unwrap();
        let content = vec![ToolContent::Image { image: new.clone() }];
        tool_images(&sql, &content, item.id, author, 20).unwrap();
        if let Body::Tool { content: shown, .. } = &mut item.body {
            *shown = content;
        }
        set_body(&sql, item.id, &item.body).unwrap();
        assert!(drop_unsent_images(&sql, 20).unwrap().is_empty());
        assert_eq!(drop_unsent_images(&sql, 21).unwrap(), vec![old.id]);
        assert!(image_kind(&sql, new.id).unwrap().is_some());
    }

    /// A Thread of its own Agent, kept in a store of every step, to write
    /// turns, items and lanes into.
    struct Kept {
        sql: Connection,
        thread: ThreadId,
        agent: AgentId,
    }

    fn kept() -> Kept {
        let kept = Kept {
            sql: migrated(),
            thread: ThreadId::new(),
            agent: AgentId::new(),
        };
        kept.thread_of(kept.thread, kept.agent);
        kept
    }

    fn reply(text: &str) -> Body {
        Body::Message {
            text: text.into(),
            images: Vec::new(),
            answers: false,
            tells: false,
            from: None,
        }
    }

    fn call(tool: crate::model::ToolKind) -> Body {
        Body::Tool {
            about: None,
            title: format!("{tool:?}"),
            tool,
            status: crate::model::ToolStatus::Done,
            content: Vec::new(),
            output: None,
            more: false,
        }
    }

    fn question(title: &str, sub: Option<SubagentId>) -> Body {
        Body::Question {
            title: title.into(),
            choices: Vec::new(),
            form: None,
            plan: None,
            state: QuestionState::Open,
            answer: None,
            values: None,
            sub,
            crew: None,
            start: None,
            app: None,
            moves_to: None,
            note: None,
            held: None,
        }
    }

    impl Kept {
        fn thread_of(&self, thread: ThreadId, agent: AgentId) {
            let summary = ThreadSummary {
                kind: Default::default(),
                main: false,
                id: thread,
                harness: "fake".into(),
                title: "Move the settings".into(),
                updated_at: 0,
                was: None,
                copy: None,
                plan: Vec::new(),
            };
            let author = Participant::Agent(agent);
            insert_thread(&self.sql, &summary, agent, author, &Settings::default()).unwrap();
        }

        /// A Person's message and the turn that ran it, done.
        fn turn(&self, text: &str) -> (TurnId, ItemId) {
            let message = Item {
                id: ItemId::new(),
                turn: None,
                author: Participant::Person(PersonId::new()),
                at: 0,
                body: reply(text),
            };
            insert_item(&self.sql, self.thread, &message, None).unwrap();
            let turn = Turn {
                id: TurnId::new(),
                thread: self.thread,
                agent: self.agent,
                message: message.id,
                state: TurnState::Done,
                opener: Opener::Person,
                from_thread: None,
                stopping: false,
            };
            let author = message.author;
            insert_turn(&self.sql, &turn, author, 0, &Settings::default()).unwrap();
            set_item_turn(&self.sql, message.id, Some(turn.id)).unwrap();
            (turn.id, message.id)
        }

        /// A turn as the engine keeps one: the message that asked for it
        /// has no turn of its own.
        fn asked(&self, text: &str) -> (TurnId, ItemId) {
            let (turn, message) = self.turn(text);
            set_item_turn(&self.sql, message, None).unwrap();
            (turn, message)
        }

        /// What the Agent writes in `turn`: its own, or with `sub`, a lane's.
        fn put(&self, turn: Option<TurnId>, body: Body, sub: Option<SubagentId>) -> ItemId {
            self.named(turn, body, None, sub)
        }

        fn named(
            &self,
            turn: Option<TurnId>,
            body: Body,
            named: Option<&str>,
            sub: Option<SubagentId>,
        ) -> ItemId {
            let item = Item {
                id: ItemId::new(),
                turn,
                author: Participant::Agent(self.agent),
                at: 0,
                body,
            };
            put(&self.sql, self.thread, &item, named, sub).unwrap();
            item.id
        }

        /// A lane that started in `turn`, under `parent` if given, and its
        /// anchor where it started: the Thread's, or its parent's lane's.
        fn lane(&self, turn: TurnId, parent: Option<SubagentId>) -> Subagent {
            let lane = Subagent {
                id: SubagentId::new(),
                turn,
                parent,
                title: "Read the settings".into(),
                role: Some("Explore".into()),
                model: None,
                state: SubagentState::Done,
                why: None,
                can_stop: false,
                started: 1,
                ended: Some(2),
                prompt: Some("Find where the sidebar reads them".into()),
                report: Some("In sidebar.ts".into()),
                crew: None,
                phase: None,
                background: false,
            };
            let anchor = Body::Subagent { subagent: lane.id };
            let item = self.put(Some(turn), anchor, parent);
            let child = json!({ "session": lane.id.to_string() });
            let kept = insert_lane(&self.sql, self.thread, &lane, item, &child).unwrap();
            assert_eq!(kept, Upserted::New);
            lane
        }

        fn ids(&self, items: Vec<Item>) -> Vec<ItemId> {
            items.into_iter().map(|item| item.id).collect()
        }
    }

    use banda_kernel::PersonId;
    use serde_json::json;

    #[test]
    fn the_lanes_migration_keeps_every_thread() {
        let sql = Connection::open_in_memory().unwrap();
        let at = MIGRATIONS
            .iter()
            .position(|m| m.contains("CREATE TABLE agents_subagents"))
            .unwrap();
        let (before, from) = MIGRATIONS.split_at(at);
        for migration in before {
            sql.execute_batch(migration).unwrap();
        }
        let agent = AgentId::new();
        let summary = ThreadSummary {
            kind: Default::default(),
            main: false,
            id: ThreadId::new(),
            harness: "fake".to_owned(),
            title: "Hello".to_owned(),
            updated_at: 0,
            was: None,
            copy: None,
            plan: Vec::new(),
        };
        let author = Participant::Agent(agent);
        insert_thread(&sql, &summary, agent, author, &Settings::default()).unwrap();
        let old = Item {
            id: ItemId::new(),
            turn: None,
            author,
            at: 3,
            body: reply("From before sub-agents"),
        };
        // As an engine from before wrote it.
        sql.execute(
            "INSERT INTO agents_items (id, thread, turn, author, at, body)
             VALUES (?1, ?2, NULL, ?3, ?4, ?5)",
            params![
                old.id,
                summary.id,
                json(&author).unwrap(),
                old.at,
                json(&old.body).unwrap()
            ],
        )
        .unwrap();
        for migration in from {
            sql.execute_batch(migration).unwrap();
        }
        assert_eq!(items(&sql, summary.id).unwrap(), [old]);
        assert!(edits(&sql, summary.id).unwrap().is_empty());
        assert!(subagents(&sql, summary.id).unwrap().is_empty());
        let listed = threads(&sql, &AtWork::new()).unwrap();
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].thread, summary);
        assert!(!lanes_at_work(&sql, summary.id).unwrap().work);
    }

    #[test]
    fn a_listed_thread_counts_its_direct_sub_agents_while_it_works() {
        use crate::counts::{Calls, Stand, Stands, counted};
        let kept = kept();
        let (turn, _) = kept.turn("Review it");
        let listed = || {
            let all = threads(&kept.sql, &AtWork::new()).unwrap();
            all.into_iter()
                .find(|t| t.thread.id == kept.thread)
                .unwrap()
        };
        let set = |lane: &mut Subagent, state: SubagentState, ended: Option<i64>| {
            lane.state = state;
            lane.ended = ended;
            set_lane(&kept.sql, lane).unwrap();
        };
        let subs = |working, failed, only: Option<&str>| {
            Some(Subagents {
                working,
                failed,
                only: only.map(str::to_owned),
            })
        };

        let mut reviewer = kept.lane(turn, None);
        assert_eq!(listed().subagents, None, "it ended with its turn");

        // It starts again after its turn ended: the Thread works, not Done.
        set(&mut reviewer, SubagentState::Running, None);
        let now = listed();
        assert_eq!(now.subagents, subs(1, 0, Some("Explore")));
        assert!(now.works());
        assert_eq!(
            counted(&now, 0, true).map(|stands| stands.stand),
            Some(Stand::Working)
        );

        // One it started is not the Thread's to count.
        let mut nested = kept.lane(turn, Some(reviewer.id));
        set(&mut nested, SubagentState::Running, None);
        assert_eq!(listed().subagents, subs(1, 0, Some("Explore")));

        // A second one: they are counted, and none is named.
        let mut second = kept.lane(turn, None);
        set(&mut second, SubagentState::Asks, None);
        assert_eq!(listed().subagents, subs(2, 0, None));

        // It fails: counted as failed while the Thread works.
        set(&mut second, SubagentState::Failed, Some(3));
        assert_eq!(listed().subagents, subs(1, 1, Some("Explore")));

        // The last ends: the Thread works no more, and its turn is Done.
        set(&mut reviewer, SubagentState::Done, Some(4));
        let now = listed();
        assert_eq!(now.subagents, None);
        assert!(!now.works());
        assert_eq!(counted(&now, 0, true), Some(Stands::turn(Calls::Done)));

        // A new turn runs: what failed before it began is not counted, what
        // fails in it is.
        let running = Turn {
            id: TurnId::new(),
            thread: kept.thread,
            agent: kept.agent,
            message: ItemId::new(),
            state: TurnState::Running,
            opener: Opener::Person,
            from_thread: None,
            stopping: false,
        };
        let author = Participant::Agent(kept.agent);
        insert_turn(&kept.sql, &running, author, 10, &Settings::default()).unwrap();
        assert_eq!(listed().subagents, None, "none works, none failed since");
        let mut third = kept.lane(running.id, None);
        set(&mut third, SubagentState::Failed, Some(12));
        assert_eq!(listed().subagents, subs(0, 1, None));
    }

    #[test]
    fn a_lanes_question_is_the_threads_entry_and_its_work_the_lanes() {
        let kept = kept();
        let (turn, message) = kept.turn("Review it");
        let lane = kept.lane(turn, None);
        let own_reply = kept.put(Some(turn), reply("Looking"), None);
        let work = kept.put(
            Some(turn),
            call(crate::model::ToolKind::Execute),
            Some(lane.id),
        );
        let asked = kept.put(Some(turn), question("Run pnpm test?", Some(lane.id)), None);
        let own = kept.put(Some(turn), question("Edit a.ts?", None), None);

        let anchor = kept.ids(items(&kept.sql, kept.thread).unwrap())[1];
        assert_eq!(
            kept.ids(items(&kept.sql, kept.thread).unwrap()),
            [message, anchor, own_reply, asked, own],
            "the Task keeps its sub-agent's Question, not its work"
        );
        assert_eq!(
            kept.ids(open_questions(&kept.sql, turn).unwrap()),
            [own],
            "the turn's end closes only the Agent's own"
        );
        assert_eq!(
            kept.ids(lane_questions(&kept.sql, lane.id).unwrap()),
            [asked]
        );
        assert_eq!(
            kept.ids(lane_items(&kept.sql, lane.id).unwrap()),
            [work, asked]
        );
        let asking: Vec<_> = (asking(&kept.sql, kept.thread).unwrap().into_iter())
            .map(|a| a.item)
            .collect();
        assert_eq!(asking, [asked, own], "the Task asks for both");
        assert!(asks(&kept.sql, kept.thread).unwrap());
    }

    #[test]
    fn a_listed_question_says_its_sub_agents_label() {
        let kept = kept();
        let (turn, _) = kept.turn("Review it");
        let lane = kept.lane(turn, None);
        let asks = |sub| question("Run pnpm test?", sub);
        kept.put(Some(turn), asks(Some(lane.id)), None);
        kept.put(Some(turn), asks(None), None);
        let askers: Vec<_> = (asking(&kept.sql, kept.thread).unwrap().into_iter())
            .map(|a| a.asker)
            .collect();
        assert_eq!(
            askers,
            [Some("Explore".to_owned()), None],
            "by its role, and none for the Agent's own"
        );
        // A Codex one of its turn, named by its number among its siblings.
        let mut bare = kept.lane(turn, None);
        bare.title = "Agent".into();
        bare.role = None;
        set_lane(&kept.sql, &bare).unwrap();
        assert_eq!(
            lane_label(&kept.sql, bare.id).unwrap().as_deref(),
            Some("Agent 2")
        );
        assert_eq!(lane_label(&kept.sql, SubagentId::new()).unwrap(), None);
    }

    #[test]
    fn a_lane_is_kept_once_per_child_session() {
        let kept = kept();
        let (turn, _) = kept.turn("Review it");
        let lane = kept.lane(turn, None);
        let rowid = |id: SubagentId| -> i64 {
            kept.sql
                .query_row(
                    "SELECT rowid FROM agents_subagents WHERE id = ?1",
                    params![id],
                    |row| row.get(0),
                )
                .unwrap()
        };
        let first = rowid(lane.id);
        let child = json!({ "session": lane.id.to_string() });
        let again = Subagent {
            id: SubagentId::new(),
            title: "Announced again".into(),
            ..lane.clone()
        };
        let kept_again =
            insert_lane(&kept.sql, kept.thread, &again, ItemId::new(), &child).unwrap();
        assert_eq!(
            kept_again,
            Upserted::Known(Box::new(lane.clone())),
            "as it was kept"
        );
        assert_eq!(rowid(lane.id), first, "in its place");
        assert_eq!(
            subagents(&kept.sql, kept.thread).unwrap(),
            std::slice::from_ref(&lane)
        );

        // Another Thread keeps its own lane for a session of that name.
        let (other, agent) = (ThreadId::new(), AgentId::new());
        kept.thread_of(other, agent);
        let theirs = insert_lane(&kept.sql, other, &again, ItemId::new(), &child).unwrap();
        assert_eq!(theirs, Upserted::New);
        assert_eq!(subagents(&kept.sql, other).unwrap(), [again]);
    }

    #[test]
    fn a_lane_changes_in_place_and_says_whether_it_works() {
        let kept = kept();
        let (turn, _) = kept.turn("Review it");
        let done = kept.lane(turn, None);
        let mut working = kept.lane(turn, None);
        let nested = kept.lane(turn, Some(working.id));
        assert!(!lanes_at_work(&kept.sql, kept.thread).unwrap().work);
        assert!(!any_lane_at_work(&kept.sql).unwrap());

        working.state = SubagentState::Asks;
        working.ended = None;
        working.title = String::new();
        working.can_stop = true;
        set_lane(&kept.sql, &working).unwrap();
        assert_eq!(
            subagent(&kept.sql, working.id).unwrap(),
            Some((kept.thread, working.clone()))
        );
        let lanes = lanes_at_work(&kept.sql, kept.thread).unwrap();
        assert!(lanes.work && lanes.direct);
        assert!(any_lane_at_work(&kept.sql).unwrap());

        // Only a nested one at work: fork and rewind wait, Stop does not
        // reach it.
        working.state = SubagentState::Stopped;
        set_lane(&kept.sql, &working).unwrap();
        let running = Subagent {
            state: SubagentState::Running,
            ..nested.clone()
        };
        set_lane(&kept.sql, &running).unwrap();
        let lanes = lanes_at_work(&kept.sql, kept.thread).unwrap();
        assert!(lanes.work && !lanes.direct);
        let all = subagents(&kept.sql, kept.thread).unwrap();
        assert_eq!(
            all.iter().map(|lane| lane.id).collect::<Vec<_>>(),
            [done.id, working.id, nested.id],
            "in the order they started"
        );
        let by_state = |states: &[SubagentState]| -> Vec<SubagentId> {
            (lanes_in(&kept.sql, kept.thread, states)
                .unwrap()
                .into_iter())
            .map(|lane| lane.id)
            .collect()
        };
        assert_eq!(by_state(&[SubagentState::Running]), [nested.id]);
        assert_eq!(
            by_state(&[SubagentState::Done, SubagentState::Stopped]),
            [done.id, working.id]
        );
        assert_eq!(children(&kept.sql, working.id).unwrap(), [running]);
        assert_eq!(subagent(&kept.sql, SubagentId::new()).unwrap(), None);
    }

    #[test]
    fn lanes_keep_the_order_they_were_kept_in_not_their_starts_or_ids() {
        let kept = kept();
        let (turn, _) = kept.turn("Review it");
        // Kept last, with an ID made first and a start said as earlier.
        let late = SubagentId::new();
        let parent = kept.lane(turn, None);
        let first = kept.lane(turn, Some(parent.id));
        let last = Subagent {
            id: late,
            started: 0,
            ..first.clone()
        };
        let anchor = kept.put(
            Some(turn),
            Body::Subagent { subagent: late },
            Some(parent.id),
        );
        let child = json!({ "session": late.to_string() });
        let new = insert_lane(&kept.sql, kept.thread, &last, anchor, &child).unwrap();
        assert_eq!(new, Upserted::New);
        let ids = (subagents(&kept.sql, kept.thread).unwrap().into_iter())
            .map(|lane| lane.id)
            .collect::<Vec<_>>();
        assert_eq!(ids, [parent.id, first.id, late]);
        assert_eq!(children(&kept.sql, parent.id).unwrap(), [first, last]);
    }

    #[test]
    fn lane_rows_stay_out_of_replies_plans_and_handoff_turns() {
        use crate::model::StepState;
        let kept = kept();
        let (turn, _) = kept.turn("Review it");
        run_on(&kept.sql, turn).unwrap();
        let lane = kept.lane(turn, None);
        let steps = |text: &str| Body::Plan {
            steps: vec![PlanStep {
                text: text.into(),
                state: StepState::Pending,
            }],
        };
        let own_plan = kept.put(Some(turn), steps("The Agent's plan"), None);
        let own = kept.named(Some(turn), reply("The Agent's reply"), Some("own"), None);
        kept.put(Some(turn), steps("The lane's plan"), Some(lane.id));
        kept.named(
            Some(turn),
            reply("The lane's reply"),
            Some("lane's"),
            Some(lane.id),
        );
        // What a lane's parent wrote to it, which no Person sent.
        let brief = Item {
            id: ItemId::new(),
            turn: Some(turn),
            author: Participant::Person(PersonId::new()),
            at: 0,
            body: reply("The lane's brief"),
        };
        insert_item(&kept.sql, kept.thread, &brief, Some(lane.id)).unwrap();
        let (next, message) = kept.turn("Go on");
        // The lane asks late: its Question has the lane's launch turn and
        // comes after the next turn's message.
        kept.put(Some(turn), question("Run it?", Some(lane.id)), None);

        let (sql, thread, agent) = (&kept.sql, kept.thread, kept.agent);
        assert_eq!(
            last_named_reply(sql, thread, turn).unwrap().as_deref(),
            Some("own")
        );
        assert_eq!(
            named_reply_before(sql, thread, message).unwrap().as_deref(),
            Some("own")
        );
        let own_words = Some("The Agent's reply".to_owned());
        assert_eq!(latest_reply(sql, thread, agent).unwrap(), own_words);
        assert_eq!(last_reply(sql, thread, turn, agent).unwrap(), own_words);
        let plan = latest_plan(sql, thread).unwrap();
        assert_eq!(plan[0].text, "The Agent's plan", "not {own_plan}'s lane");
        assert_eq!(
            latest_messages(sql, thread, agent, 5).unwrap(),
            ["Go on", "Review it"]
        );
        assert_eq!(
            turns_ran(sql, thread, next).unwrap(),
            [("fake".to_owned(), Some(own))],
            "a handoff reads to the Agent's own last item"
        );
    }

    /// A Task of 10,000 entries is read in pages (P4-1, #3273): each from a
    /// turn's first entry, back to its start with none lost or repeated,
    /// and whole when asked for no page, as an older window asks.
    #[test]
    fn a_long_task_is_read_in_pages_each_from_a_turns_start() {
        use crate::pages::{TaskAsk, read};
        let kept = kept();
        let mut written = Vec::new();
        // 1,000 turns of a message and 9 replies: 10,000 entries.
        for at in 0..1_000 {
            let (turn, message) = kept.asked(&format!("Turn {at}"));
            written.push(message);
            for reply_at in 0..9 {
                // An entry of no turn in the middle of one, as a notice.
                let of = (reply_at != 4).then_some(turn);
                written.push(kept.put(of, reply(&format!("{at}.{reply_at}")), None));
            }
        }
        let ask = |latest, before| TaskAsk {
            thread: kept.thread,
            latest,
            before,
            entry: None,
        };
        let whole = read(&kept.sql, &ask(None, None)).unwrap();
        assert_eq!(whole.items.len(), 10_000);
        assert_eq!(whole.earlier, None);

        // 25 asked: the last 25, and the rest of the oldest one's turn.
        let last = read(&kept.sql, &ask(Some(25), None)).unwrap();
        assert_eq!(last.items.len(), 30, "three turns, whole");
        assert!(matches!(last.items[0].body, Body::Message { ref text, .. } if text == "Turn 997"));
        assert_eq!(last.earlier, Some(last.items[0].id));

        let mut read_back = last.items.iter().map(|item| item.id).collect::<Vec<_>>();
        let mut earlier = last.earlier;
        while let Some(before) = earlier {
            let page = read(&kept.sql, &ask(Some(200), Some(before))).unwrap();
            assert!(page.items.len() <= 210 && !page.items.is_empty());
            assert!(
                matches!(page.items[0].body, Body::Message { .. }),
                "a turn's start"
            );
            let ids = page.items.iter().map(|item| item.id);
            read_back = ids.chain(read_back).collect();
            earlier = page.earlier;
        }
        assert_eq!(read_back, written, "each entry once, in the order it came");

        // An entry the Task has no more has no page before it.
        let gone = read(&kept.sql, &ask(Some(10), Some(ItemId::new()))).unwrap();
        assert!(gone.items.is_empty() && gone.earlier.is_none());
    }

    /// A page comes with its sub-agents' edits of its own turns alone.
    #[test]
    fn a_page_has_the_edits_of_its_turns() {
        use crate::model::ToolKind;
        use crate::pages::{TaskAsk, read};
        let kept = kept();
        let (mut edits, mut turns) = (Vec::new(), Vec::new());
        for text in ["First", "Second"] {
            let (turn, _) = kept.asked(text);
            turns.push(turn);
            let lane = kept.lane(turn, None).id;
            kept.put(Some(turn), reply(text), None);
            edits.push(kept.put(Some(turn), call(ToolKind::Edit), Some(lane)));
            kept.put(Some(turn), call(ToolKind::Read), Some(lane));
        }
        let ask = TaskAsk {
            thread: kept.thread,
            latest: Some(1),
            before: None,
            entry: None,
        };
        let page = read(&kept.sql, &ask).unwrap();
        assert!(
            page.items[1..]
                .iter()
                .all(|item| item.turn == Some(turns[1])),
            "the second turn alone"
        );
        assert!(
            matches!(page.items[0].body, Body::Message { .. }),
            "from its start"
        );
        let of = |page: &crate::pages::Paged| page.edits.iter().map(|e| e.id).collect::<Vec<_>>();
        assert_eq!(of(&page), vec![edits[1]]);
        let whole = read(
            &kept.sql,
            &TaskAsk {
                latest: None,
                ..ask
            },
        )
        .unwrap();
        assert_eq!(of(&whole), edits);
    }

    /// A page carries an ended tool's long output by its head and says
    /// `more`; `entry` gives it whole; a running one comes whole (P4-1a-2).
    #[test]
    fn a_page_cuts_an_ended_tools_long_output_and_entry_gives_it_whole() {
        use crate::model::{Output, ToolKind};
        use crate::pages::{TaskAsk, read};
        let kept = kept();
        let (turn, _) = kept.asked("Run it");
        let long = format!("a{}", "é".repeat(50 * 1024));
        let ran = |status| Body::Tool {
            title: "Run".into(),
            about: None,
            tool: ToolKind::Execute,
            status,
            content: vec![ToolContent::Text { text: long.clone() }],
            output: Some(Output {
                text: long.clone(),
                exit: None,
                cut: false,
            }),
            more: false,
        };
        let ended = kept.put(Some(turn), ran(ToolStatus::Done), None);
        let running = kept.put(Some(turn), ran(ToolStatus::Running), None);
        let ask = |latest, entry| TaskAsk {
            thread: kept.thread,
            latest,
            before: None,
            entry,
        };
        let texts = |body: &Body| match body {
            Body::Tool {
                content,
                output,
                more,
                ..
            } => {
                let ToolContent::Text { text } = &content[0] else {
                    unreachable!()
                };
                (text.len(), output.as_ref().unwrap().text.len(), *more)
            }
            _ => unreachable!(),
        };
        let page = read(&kept.sql, &ask(Some(10), None)).unwrap();
        let of = |id| texts(&page.items.iter().find(|item| item.id == id).unwrap().body);
        let head = 32 * 1024 - 1;
        assert_eq!(of(ended), (head, head, true), "cut at a char's border");
        assert_eq!(of(running), (long.len(), long.len(), false));

        let whole = read(&kept.sql, &ask(None, Some(ended))).unwrap();
        assert_eq!(whole.items.len(), 1);
        assert_eq!(texts(&whole.items[0].body), (long.len(), long.len(), false));
        let bare = read(&kept.sql, &ask(None, None)).unwrap();
        assert!(
            bare.items
                .iter()
                .all(|item| !matches!(item.body, Body::Tool { more: true, .. }))
        );
        let other = TaskAsk {
            thread: ThreadId::new(),
            ..ask(None, Some(ended))
        };
        assert!(
            read(&kept.sql, &other).unwrap().items.is_empty(),
            "of its own Task alone"
        );
    }

    #[test]
    fn edits_are_a_lanes_edit_delete_and_move_calls() {
        use crate::model::ToolKind;
        let kept = kept();
        let (turn, _) = kept.turn("Fix it");
        let lane = kept.lane(turn, None);
        kept.put(Some(turn), call(ToolKind::Edit), None);
        let mut lanes = Vec::new();
        for tool in [
            ToolKind::Read,
            ToolKind::Edit,
            ToolKind::Execute,
            ToolKind::Delete,
            ToolKind::Move,
            ToolKind::Search,
        ] {
            let id = kept.put(Some(turn), call(tool), Some(lane.id));
            if matches!(tool, ToolKind::Edit | ToolKind::Delete | ToolKind::Move) {
                lanes.push(id);
            }
        }
        assert_eq!(kept.ids(edits(&kept.sql, kept.thread).unwrap()), lanes);
    }

    #[test]
    fn a_rewind_takes_the_lanes_of_its_turns_with_them() {
        let kept = kept();
        let (first, _) = kept.turn("Look");
        let stays = kept.lane(first, None);
        let stays_work = kept.put(
            Some(first),
            call(crate::model::ToolKind::Read),
            Some(stays.id),
        );
        let (second, _) = kept.turn("Look again");
        let goes = kept.lane(second, None);
        let nested = kept.lane(second, Some(goes.id));
        kept.put(
            Some(second),
            call(crate::model::ToolKind::Edit),
            Some(nested.id),
        );
        kept.put(Some(second), question("Run it?", Some(goes.id)), None);

        rewind(&kept.sql, kept.thread, second, 9).unwrap();
        assert_eq!(
            subagents(&kept.sql, kept.thread).unwrap(),
            std::slice::from_ref(&stays)
        );
        assert_eq!(
            kept.ids(lane_items(&kept.sql, stays.id).unwrap()),
            [stays_work]
        );
        assert!(lane_items(&kept.sql, goes.id).unwrap().is_empty());
        let left: i64 = kept
            .sql
            .query_row(
                "SELECT COUNT(*) FROM agents_items WHERE sub IN (?1, ?2)",
                params![goes.id, nested.id],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(left, 0, "a whole tree leaves with its turn");
        assert!(edits(&kept.sql, kept.thread).unwrap().is_empty());
        assert_eq!(items(&kept.sql, kept.thread).unwrap().len(), 2);
    }

    #[test]
    fn a_fork_copies_lanes_under_new_ids_and_rewrites_who_asks() {
        use crate::model::ToolKind;
        let kept = kept();
        let (first, _) = kept.turn("Review it");
        kept.put(Some(first), reply("Starting"), None);
        let lane = kept.lane(first, None);
        let edited = kept.put(Some(first), call(ToolKind::Edit), Some(lane.id));
        let nested = kept.lane(first, Some(lane.id));
        kept.put(Some(first), call(ToolKind::Read), Some(nested.id));
        kept.put(Some(first), question("Run it?", Some(lane.id)), None);
        kept.put(Some(first), reply("Reviewed"), None);
        // Between turns, after the Agent's last word in the first.
        kept.put(
            None,
            Body::Notice {
                text: "Later on".into(),
            },
            None,
        );
        let (second, _) = kept.turn("Go on");
        kept.put(Some(second), reply("Went on"), None);
        // The first turn's lane still at it after the second began.
        kept.put(Some(first), call(ToolKind::Edit), Some(lane.id));
        kept.put(Some(first), question("And this?", Some(lane.id)), None);

        let (to, agent) = (ThreadId::new(), AgentId::new());
        kept.thread_of(to, agent);
        copy_turns(&kept.sql, (kept.thread, kept.agent), first, (to, agent)).unwrap();

        let lanes = subagents(&kept.sql, to).unwrap();
        assert_eq!(lanes.len(), 2);
        let (copy, nested_copy) = (&lanes[0], &lanes[1]);
        let new_turn = turns(&kept.sql, to).unwrap()[0].id;
        assert!(copy.id != lane.id && nested_copy.id != nested.id);
        assert_eq!(
            (copy.turn, copy.parent, nested_copy.turn, nested_copy.parent),
            (new_turn, None, new_turn, Some(copy.id))
        );
        assert_eq!(
            Subagent {
                id: lane.id,
                turn: lane.turn,
                ..copy.clone()
            },
            lane,
            "the rest as it was"
        );
        let unkept: Vec<Option<String>> = {
            let mut rows = kept
                .sql
                .prepare("SELECT evidence FROM agents_subagents WHERE thread = ?1")
                .unwrap();
            rows.query_map(params![to], |row| row.get(0))
                .unwrap()
                .collect::<rusqlite::Result<_>>()
                .unwrap()
        };
        assert_eq!(unkept, [None, None]);

        let bodies =
            |items: Vec<Item>| -> Vec<Body> { items.into_iter().map(|i| i.body).collect() };
        let thread = items(&kept.sql, to).unwrap();
        assert_eq!(
            bodies(thread.clone()),
            [
                reply("Review it"),
                reply("Starting"),
                Body::Subagent { subagent: copy.id },
                question("Run it?", Some(copy.id)),
                reply("Reviewed"),
                question("And this?", Some(copy.id)),
            ],
            "neither the later turn's nor what came between, though the lane went on"
        );
        let anchor = |lane: &Subagent| -> ItemId {
            kept.sql
                .query_row(
                    "SELECT item FROM agents_subagents WHERE id = ?1",
                    params![lane.id],
                    |row| row.get(0),
                )
                .unwrap()
        };
        assert_eq!(anchor(copy), thread[2].id);
        let own = lane_items(&kept.sql, copy.id).unwrap();
        assert_eq!(
            bodies(own.clone()),
            [
                call(ToolKind::Edit),
                Body::Subagent {
                    subagent: nested_copy.id
                },
                question("Run it?", Some(copy.id)),
                call(ToolKind::Edit),
                question("And this?", Some(copy.id)),
            ]
        );
        assert_eq!(anchor(nested_copy), own[1].id);
        assert!(own[0].id != edited);
        assert_eq!(
            bodies(lane_items(&kept.sql, nested_copy.id).unwrap()),
            [call(ToolKind::Read)]
        );
        assert_eq!(edits(&kept.sql, to).unwrap().len(), 2);
    }

    #[test]
    fn a_deleted_thread_takes_its_rows_and_leaves_its_images_to_the_sweep() {
        let sql = migrated();
        let agent = AgentId::new();
        let author = Participant::Agent(agent);
        let started = |title: &str| {
            let summary = ThreadSummary {
                kind: Default::default(),
                main: false,
                id: ThreadId::new(),
                harness: "fake".into(),
                title: title.into(),
                updated_at: 0,
                was: None,
                copy: None,
                plan: Vec::new(),
            };
            insert_thread(&sql, &summary, agent, author, &Settings::default()).unwrap();
            summary.id
        };
        let (gone, fork) = (started("Gone"), started("Gone fork"));
        let image = || Image {
            id: ImageId::new(),
            mime: "image/png".into(),
            name: None,
            size: 8,
        };
        let (shot, shown) = (image(), image());
        let said = |body: Body| Item {
            id: ItemId::new(),
            turn: None,
            author,
            at: 0,
            body,
        };
        // Its message carries both images, and the fork's copy of it shows
        // one of them still.
        let message = said(Body::Message {
            text: "Look".into(),
            images: vec![shot.clone(), shown.clone()],
            answers: false,
            tells: false,
            from: None,
        });
        insert_item(&sql, gone, &message, None).unwrap();
        for one in [&shot, &shown] {
            attach_image(&sql, one, author, 0).unwrap();
        }
        carry_images(&sql, &[shot.clone(), shown.clone()], message.id).unwrap();
        let copy = said(Body::Message {
            text: "Look".into(),
            images: vec![shown.clone()],
            answers: false,
            tells: false,
            from: None,
        });
        insert_item(&sql, fork, &copy, None).unwrap();
        let turn = Turn {
            id: TurnId::new(),
            thread: gone,
            agent,
            message: message.id,
            state: TurnState::Done,
            opener: Opener::Person,
            from_thread: None,
            stopping: false,
        };
        insert_turn(&sql, &turn, author, 1, &Settings::default()).unwrap();
        let notice = said(Body::Notice {
            text: "Committed.".into(),
        });
        insert_item(&sql, gone, &notice, None).unwrap();
        keep_notice(&sql, gone, notice.id).unwrap();
        // A sub-agent's lane of the turn, and an entry of its own.
        let lane = Subagent {
            id: SubagentId::new(),
            turn: turn.id,
            parent: None,
            title: "Read the settings".into(),
            role: None,
            model: None,
            state: SubagentState::Done,
            why: None,
            can_stop: false,
            started: 1,
            ended: Some(2),
            prompt: None,
            report: None,
            crew: None,
            phase: None,
            background: false,
        };
        let anchor = said(Body::Subagent { subagent: lane.id });
        insert_item(&sql, gone, &anchor, None).unwrap();
        let child = json!({ "session": lane.id.to_string() });
        insert_lane(&sql, gone, &lane, anchor.id, &child).unwrap();
        let work = said(call(crate::model::ToolKind::Read));
        insert_item(&sql, gone, &work, Some(lane.id)).unwrap();

        delete_thread(&sql, gone).unwrap();
        assert!(thread(&sql, gone).unwrap().is_none());
        assert!(items(&sql, gone).unwrap().is_empty());
        assert!(turns(&sql, gone).unwrap().is_empty());
        assert!(subagents(&sql, gone).unwrap().is_empty());
        assert!(lane_items(&sql, lane.id).unwrap().is_empty());
        let notices: i64 = sql
            .query_row("SELECT COUNT(*) FROM agents_notices", [], |row| row.get(0))
            .unwrap();
        assert_eq!(notices, 0);
        assert_eq!(
            threads(&sql, &AtWork::new())
                .unwrap()
                .iter()
                .map(|t| t.thread.id)
                .collect::<Vec<_>>(),
            [fork],
            "the other Task stays"
        );
        assert_eq!(items(&sql, fork).unwrap().len(), 1);
        // The sweep takes the image no item shows, and leaves the fork's.
        assert_eq!(drop_unsent_images(&sql, 10).unwrap(), vec![shot.id]);
        assert!(image_kind(&sql, shown.id).unwrap().is_some());
    }

    /// A Thread with a turn, its message, the image it carries, a notice
    /// its Agent has yet to read, the lines its turn changed, a sub-agent's
    /// lane with an entry of its own, and the Thread that is its parent, in
    /// `sql`.
    fn a_whole_thread(sql: &Connection) -> ThreadId {
        let agent = AgentId::new();
        let summary = ThreadSummary {
            kind: Default::default(),
            main: false,
            id: ThreadId::new(),
            harness: "fake".to_owned(),
            title: "Hello".to_owned(),
            updated_at: 0,
            was: None,
            copy: None,
            plan: Vec::new(),
        };
        let author = Participant::Agent(agent);
        insert_thread(sql, &summary, agent, author, &Settings::default()).unwrap();
        set_parent(sql, summary.id, ThreadId::new()).unwrap();
        let image = Image {
            id: ImageId::new(),
            mime: "image/png".into(),
            name: None,
            size: 8,
        };
        attach_image(sql, &image, author, 0).unwrap();
        let message = Item {
            id: ItemId::new(),
            turn: None,
            author,
            at: 0,
            body: Body::Message {
                text: "Hi apples".to_owned(),
                images: vec![image.clone()],
                answers: false,
                tells: false,
                from: None,
            },
        };
        insert_item(sql, summary.id, &message, None).unwrap();
        carry_images(sql, &[image], message.id).unwrap();
        let turn = Turn {
            id: TurnId::new(),
            thread: summary.id,
            agent,
            message: message.id,
            state: TurnState::Done,
            opener: Opener::Person,
            from_thread: None,
            stopping: false,
        };
        insert_turn(sql, &turn, author, 1, &Settings::default()).unwrap();
        let lines = ChangedLines {
            added: 2,
            removed: 1,
        };
        set_changed_lines(sql, turn.id, Some(lines)).unwrap();
        let said = |at: i64, body: Body| Item {
            id: ItemId::new(),
            turn: Some(turn.id),
            author,
            at,
            body,
        };
        let lane = Subagent {
            id: SubagentId::new(),
            turn: turn.id,
            parent: None,
            title: "Read the notes".into(),
            role: None,
            model: None,
            state: SubagentState::Done,
            why: None,
            can_stop: false,
            started: 1,
            ended: Some(2),
            prompt: None,
            report: None,
            crew: None,
            phase: None,
            background: false,
        };
        let anchor = said(1, Body::Subagent { subagent: lane.id });
        insert_item(sql, summary.id, &anchor, None).unwrap();
        let child = json!({ "session": lane.id.to_string() });
        insert_lane(sql, summary.id, &lane, anchor.id, &child).unwrap();
        let own = said(1, call(crate::model::ToolKind::Read));
        insert_item(sql, summary.id, &own, Some(lane.id)).unwrap();
        let notice = Item {
            id: ItemId::new(),
            turn: None,
            author,
            at: 2,
            body: Body::Notice {
                text: "Committed".to_owned(),
            },
        };
        insert_item(sql, summary.id, &notice, None).unwrap();
        keep_notice(sql, summary.id, notice.id).unwrap();
        summary.id
    }

    #[test]
    fn a_thread_goes_to_another_store_as_its_rows_whole_and_leaves_none_behind() {
        let (here, there) = (migrated(), migrated());
        let thread = a_whole_thread(&here);
        let other = a_whole_thread(&here);
        let rows = ThreadRows::read(&here, thread).unwrap().unwrap();
        let images = thread_images(&here, thread).unwrap();
        assert_eq!(images.len(), 1);
        let (said, ran) = (items(&here, thread).unwrap(), turns(&here, thread).unwrap());
        let lanes = subagents(&here, thread).unwrap();
        assert_eq!(lanes.len(), 1);
        let found = |sql: &Connection| {
            let found = search::search(sql, "apples", None).unwrap();
            found.into_iter().map(|one| one.thread).collect::<Vec<_>>()
        };
        rows.insert(&there).unwrap();
        search::index_thread(&there, thread).unwrap();
        keep_images(&there, &images).unwrap();
        assert_eq!(
            ThreadRows::read(&there, thread).unwrap(),
            Some(rows.clone())
        );
        // Its parent, the lines its turn changed, its lanes and their
        // entries go with it, and its messages are found there.
        assert_eq!(thread_parent(&there, thread), thread_parent(&here, thread));
        assert!(thread_parent(&there, thread).is_some());
        assert_eq!(subagents(&there, thread).unwrap(), lanes);
        assert_eq!(
            lane_items(&there, lanes[0].id).unwrap(),
            lane_items(&here, lanes[0].id).unwrap()
        );
        assert_eq!(found(&there), [thread]);
        assert_eq!(thread_images(&there, thread).unwrap(), images);
        assert_eq!(
            items(&there, thread).unwrap(),
            said,
            "in the order they came"
        );
        assert_eq!(turns(&there, thread).unwrap(), ran);
        assert_eq!(
            notices_of(&there, thread, said[0].id, true).unwrap(),
            ["Committed"]
        );

        assert_eq!(found(&here).len(), 2);
        forget_thread(&here, thread, 5).unwrap();
        assert_eq!(ThreadRows::read(&here, thread).unwrap(), None);
        assert_eq!(found(&here), [other], "found no more where it was");
        let kept = ThreadRows::read(&here, other).unwrap().unwrap();
        forget_thread(&here, other, 5).unwrap();
        for (table, _) in THREAD_TABLES {
            let count = format!("SELECT COUNT(*) FROM {table}");
            let left: i64 = here.query_row(&count, [], |row| row.get(0)).unwrap();
            assert_eq!(left, 0, "nothing of either is left in {table}");
        }
        // Their images wait for the sweep, as a draft's do.
        assert!(drop_unsent_images(&here, 5).unwrap().is_empty());
        assert_eq!(drop_unsent_images(&here, 6).unwrap().len(), 2);
        kept.insert(&here).unwrap();
        assert_eq!(ThreadRows::read(&here, other).unwrap(), Some(kept));
    }

    /// The parent `thread` names, as its row keeps it.
    fn thread_parent(sql: &Connection, thread: ThreadId) -> Option<String> {
        sql.query_row(
            "SELECT parent FROM agents_threads WHERE id = ?1",
            params![thread],
            |row| row.get(0),
        )
        .unwrap()
    }

    /// A fork of `source`, whose message names the image `source`'s
    /// carries, as a fork's copied items do (ADR 0027).
    fn a_fork(sql: &Connection, source: ThreadId) -> ThreadId {
        let agent = AgentId::new();
        let fork = ThreadSummary {
            kind: Default::default(),
            main: false,
            id: ThreadId::new(),
            harness: "fake".to_owned(),
            title: "Hello again".to_owned(),
            updated_at: 0,
            was: None,
            copy: None,
            plan: Vec::new(),
        };
        let author = Participant::Agent(agent);
        insert_thread(sql, &fork, agent, author, &Settings::default()).unwrap();
        let image = thread_images(sql, source).unwrap().remove(0).image;
        let message = Item {
            id: ItemId::new(),
            turn: None,
            author,
            at: 0,
            body: Body::Message {
                text: "Hi".to_owned(),
                images: vec![image],
                answers: false,
                tells: false,
                from: None,
            },
        };
        insert_item(sql, fork.id, &message, None).unwrap();
        fork.id
    }

    #[test]
    fn a_fork_and_its_source_each_move_with_the_images_both_name() {
        let (here, there) = (migrated(), migrated());
        let source = a_whole_thread(&here);
        let fork = a_fork(&here, source);
        let named = thread_images(&here, fork).unwrap();
        let carried = thread_images(&here, source).unwrap();
        assert_eq!(named.len(), 1);
        assert_eq!(named[0].image, carried[0].image, "the same image");
        assert_eq!((named[0].item, carried[0].item.is_some()), (None, true));

        // The fork moves: the image goes with it, kept there for it.
        let rows = ThreadRows::read(&here, fork).unwrap().unwrap();
        rows.insert(&there).unwrap();
        keep_images(&there, &named).unwrap();
        let id = named[0].image.id;
        assert!(image_kind(&there, id).unwrap().is_some());
        assert!(drop_unsent_images(&there, i64::MAX).unwrap().is_empty());
        forget_thread(&here, fork, 5).unwrap();
        assert_eq!(thread_images(&here, source).unwrap(), carried);

        // Then its source: the image it carries is its own there too.
        let rows = ThreadRows::read(&here, source).unwrap().unwrap();
        rows.insert(&there).unwrap();
        keep_images(&there, &carried).unwrap();
        assert_eq!(thread_images(&there, source).unwrap(), carried);

        // A source that moves while its fork stays leaves the image for it.
        let (here, there) = (migrated(), migrated());
        let source = a_whole_thread(&here);
        let fork = a_fork(&here, source);
        let carried = thread_images(&here, source).unwrap();
        let rows = ThreadRows::read(&here, source).unwrap().unwrap();
        rows.insert(&there).unwrap();
        keep_images(&there, &carried).unwrap();
        forget_thread(&here, source, 5).unwrap();
        let id = carried[0].image.id;
        assert!(drop_unsent_images(&here, i64::MAX).unwrap().is_empty());
        assert!(image_kind(&here, id).unwrap().is_some(), "the fork's still");
        assert_eq!(thread_images(&here, fork).unwrap()[0].image.id, id);
    }

    #[test]
    fn a_thread_that_came_is_told_from_one_that_went_on_where_it_came() {
        let (here, there) = (migrated(), migrated());
        let thread = a_whole_thread(&here);
        let rows = ThreadRows::read(&here, thread).unwrap().unwrap();
        rows.insert(&there).unwrap();
        let notice = |sql: &Connection, text: &str| {
            let item = Item {
                id: ItemId::new(),
                turn: None,
                author: Participant::Agent(AgentId::new()),
                at: 9,
                body: Body::Notice {
                    text: text.to_owned(),
                },
            };
            insert_item(sql, thread, &item, None).unwrap();
            keep_notice(sql, thread, item.id).unwrap();
        };
        assert!(
            !ThreadRows::read(&there, thread)
                .unwrap()
                .unwrap()
                .came_with(&rows)
        );
        notice(&there, "Moved here");
        let came = ThreadRows::read(&there, thread).unwrap().unwrap();
        assert!(came.came_with(&rows));
        assert!(!rows.came_with(&came));
        notice(&there, "Committed");
        let went_on = ThreadRows::read(&there, thread).unwrap().unwrap();
        assert!(!went_on.came_with(&rows));
    }

    #[test]
    fn every_table_of_the_module_that_holds_a_threads_rows_goes_with_it() {
        // A table that holds no Thread's rows, or whose rows go apart, is
        // named here instead: the images', and the backfill's mark. The
        // index of messages and its own tables, `agents_search*`, are
        // written again where the messages go.
        // And the Copies the App made: the Project's, which no Thread
        // that works in one leaves (ADR 0145, decision 9).
        // And where the Tasks that left went: the Project's own word,
        // which stays as they go (ADR 0150, decision 7).
        // And who of another Project wrote a turn's message (ADR 0166):
        // a Task another Project's Task waits on does not move.
        // And who of another Project waits for a turn of it to end: let
        // go as it leaves (`waits::task_gone`).
        // And what the Project does with messages from Projects not
        // trusted: the Project's own word, of no Task.
        // And what its session read as it opened (ADR 0165): where it
        // goes, its session opens anew and keeps what it reads there.
        // And what showed what asked a turn of it: the asking Task's
        // entry stays in this Project, as it stood (ADR 0166, decision 11).
        // And whether the engine drains: the Project's, of no Task.
        // And what an Arc was woken for: kept so it is woken once, and a
        // week at most; one that moves is woken anew where it lands.
        const APART: [&str; 11] = [
            "agents_woken",
            "agents_drains",
            "agents_sent",
            "agents_told",
            "agents_inbound",
            "agents_images",
            "agents_backfill",
            "agents_copies",
            "agents_left",
            "agents_askers",
            "agents_watchers",
        ];
        let sql = migrated();
        let mut statement = sql
            .prepare("SELECT name FROM sqlite_master WHERE type = 'table' AND name LIKE 'agents_%'")
            .unwrap();
        let names = statement
            .query_map([], |row| row.get::<_, String>(0))
            .unwrap();
        let mut tables: Vec<String> = names.collect::<rusqlite::Result<_>>().unwrap();
        tables.retain(|table| {
            !APART.contains(&table.as_str()) && !table.starts_with("agents_search")
        });
        tables.sort();
        let mut moved: Vec<String> = THREAD_TABLES.iter().map(|(t, _)| t.to_string()).collect();
        moved.sort();
        assert_eq!(
            tables, moved,
            "name a new table in THREAD_TABLES, or in APART"
        );
        // An image's row goes as `keep_images` names its columns.
        let mut columns = sql
            .prepare("SELECT name FROM pragma_table_info('agents_images')")
            .unwrap();
        let columns: Vec<String> = (columns.query_map([], |row| row.get(0)).unwrap())
            .collect::<rusqlite::Result<_>>()
            .unwrap();
        assert_eq!(
            columns,
            ["id", "mime", "name", "size", "author", "added_at", "item"]
        );
    }
}
