//! The rows of an Agent's sub-agents and Crews (ADR 0103), as
//! `agents_subagents` and `agents_crews` keep them: each read and written
//! whole, what works now, and the items a row asks for (a lane's last
//! reply, a Crew's items, Questions and open calls, and an item marked as
//! a Crew's). `crate::lanes` and `crate::crews` write them from what the
//! Harness said. A lane's entries and Questions as a Task shows them
//! (`lane_items`, `lane_questions`) stay with the items in `store.rs`,
//! which finds a lane's Thread through [`LANES_THREAD`].

use super::questions::{OPEN_QUESTION, open_word};
use super::{ITEM, column, json, read_item, word, word_of};
use crate::model::{
    Crew, CrewEnded, CrewId, CrewState, Item, ItemId, Lanes, LatestTurn, Subagent, SubagentId,
    SubagentState, ThreadId, ToolStatus, TurnId,
};
use banda_kernel::Error;
use rusqlite::{Connection, OptionalExtension, Row, params};
use serde::Serialize;
use std::collections::HashSet;

/// The Thread of lane `?1`.
pub(super) const LANES_THREAD: &str = "SELECT thread FROM agents_subagents WHERE id = ?1";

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

/// The lanes of the Thread's turns `turns`, a JSON list of their IDs, in
/// the order they started.
pub fn subagents_of(
    sql: &Connection,
    thread: ThreadId,
    turns: &str,
) -> Result<Vec<Subagent>, Error> {
    let mut statement = sql.prepare(&format!(
        "{LANE} WHERE thread = ?1 AND turn IN (SELECT value FROM json_each(?2)) ORDER BY rowid"
    ))?;
    let rows = statement.query_map(params![thread, turns], read_lane)?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// The Thread's turns whose direct sub-agent or Crew works, or ended at
/// `since` or after, or whose Crew one of the turns `on`, a JSON list of
/// their IDs, went on with.
pub fn turns_worked_on(
    sql: &Connection,
    thread: ThreadId,
    since: i64,
    on: &str,
) -> Result<HashSet<TurnId>, Error> {
    let mut statement = sql.prepare(
        "SELECT turn FROM agents_subagents WHERE thread = ?1 AND parent IS NULL
             AND (ended_at IS NULL OR ended_at >= ?2)
         UNION SELECT turn FROM agents_crews WHERE thread = ?1
             AND (ended_at IS NULL OR ended_at >= ?2
                 OR went_on IN (SELECT value FROM json_each(?3)))",
    )?;
    let rows = statement.query_map(params![thread, since, on], |row| row.get(0))?;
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
pub(super) fn lanes_in(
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
/// run stay, and the turn it was gone on with, which only
/// [`name_went_on`] writes: its hearer keeps the Crew from what it held,
/// which may not know that turn yet (#2044).
pub fn set_crew(sql: &Connection, crew: &Crew) -> Result<(), Error> {
    sql.execute(
        "UPDATE agents_crews SET title = ?2, description = ?3, phases = ?4, agents = ?5,
             state = ?6, why = ?7, ended_at = ?8, tokens = ?9, log = ?10, script = ?11,
             result = ?12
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
            crew.result
        ],
    )?;
    Ok(())
}

/// Takes out the Crews of the turns `later` names, a rewind's, and frees
/// a Crew of a turn kept that one of them went on with: it waits to be
/// gone on with again (#4647).
pub(super) fn rewind_crews(
    sql: &Connection,
    later: &str,
    thread: ThreadId,
    turn: TurnId,
) -> Result<(), Error> {
    sql.execute(
        &format!("DELETE FROM agents_crews WHERE thread = ?1 AND turn IN ({later})"),
        params![thread, turn],
    )?;
    sql.execute(
        &format!(
            "UPDATE agents_crews SET went_on = NULL WHERE thread = ?1 AND went_on IN ({later})"
        ),
        params![thread, turn],
    )?;
    Ok(())
}

/// Names `turn` the one the Thread's Crew of Claude's run `run` was gone
/// on with (ADR 0103, decision 19), once: that Crew, when named now.
pub fn name_went_on(
    sql: &Connection,
    thread: ThreadId,
    run: &str,
    turn: TurnId,
) -> Result<Option<CrewId>, Error> {
    Ok(sql
        .query_row(
            "UPDATE agents_crews SET went_on = ?3
             WHERE thread = ?1 AND run = ?2 AND went_on IS NULL RETURNING id",
            params![thread, run, turn],
            |row| row.get(0),
        )
        .optional()?)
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

/// Whether a Crew of the Thread works.
fn crew_at_work(sql: &Connection, thread: ThreadId) -> Result<bool, Error> {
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
