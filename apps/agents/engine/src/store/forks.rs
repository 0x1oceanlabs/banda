//! What a fork copies of its source (ADR 0027), in the agents tables:
//! its turns, with their items, sub-agents and Crews under IDs of their
//! own.

use super::{json, maybe_column};
use crate::model::{Body, CrewId, ItemId, SubagentId, ThreadId, TurnId};
use banda_kernel::{AgentId, Error, Participant};
use rusqlite::{Connection, params};
use std::collections::HashMap;

/// The rows [`super::copy_turns`] copies; it then indexes them.
pub(super) fn copy_turns(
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
    // Its own items to the last of `through`'s, or to its message where it
    // wrote none (#5390), but for a later turn's, as
    // a message queued while it ran, which names no turn; and its lanes' and
    // Crews' items and the Questions they asked, which may come after and end
    // nothing. An anchor, a Question a lane or a Crew asked, a message that
    // tells of a Question's answer, or a reply, names its copy.
    let mut listed = sql.prepare(
        "SELECT id, turn, author, sub,
                CASE WHEN json_extract(body, '$.kind') IN ('subagent', 'crew')
                       OR json_extract(body, '$.sub') IS NOT NULL
                       OR json_extract(body, '$.crew') IS NOT NULL
                       OR json_extract(body, '$.question') IS NOT NULL
                       OR json_extract(body, '$.replies') IS NOT NULL THEN body END,
                COALESCE(crew, json_extract(body, '$.crew'))
         FROM agents_items WHERE thread = ?1
         AND (turn IS NOT NULL OR id NOT IN (
              SELECT message FROM agents_turns WHERE thread = ?1 GROUP BY message
              HAVING MIN(rowid) > (SELECT rowid FROM agents_turns WHERE id = ?2)))
         AND (sub IS NOT NULL OR json_extract(body, '$.sub') IS NOT NULL
              OR crew IS NOT NULL OR json_extract(body, '$.crew') IS NOT NULL
              OR rowid <= COALESCE(
                  (SELECT MAX(rowid) FROM agents_items
                   WHERE thread = ?1 AND turn = ?2 AND sub IS NULL AND crew IS NULL
                     AND json_extract(body, '$.sub') IS NULL
                     AND json_extract(body, '$.crew') IS NULL),
                  (SELECT rowid FROM agents_items
                   WHERE id = (SELECT message FROM agents_turns WHERE id = ?2))))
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
        "INSERT INTO agents_items (id, thread, turn, author, at, body, harness_message, sub, crew,
             said_by)
         SELECT ?2, ?3, ?4, ?5, at, COALESCE(?6, body), harness_message, ?7, ?8, said_by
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
        let mut body = body.map(|body| lanes_named(body, lane_of, crew_of));
        if let Some(Body::Message {
            question, replies, ..
        }) = &mut body
        {
            *question = question.and_then(|asked| new_items.get(&asked).copied());
            *replies = replies.and_then(|answered| new_items.get(&answered).copied());
        }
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
    // Keep the Harness that named each reply. A side chat can open
    // while the first turn of this fork is still running.
    let mut insert = sql.prepare(
        "INSERT INTO agents_turns (id, thread, agent, author, message, state, reason,
             created_at, failure, settings, started_at, ended_at, opener, from_thread,
             changed_lines, news, calls_from, forgotten, harness, person, silent, into_wait)
         SELECT ?2, ?3, ?4, ?5, ?6, state, reason, created_at, failure, settings,
             started_at, ended_at, opener, from_thread, changed_lines, news, calls_from,
             forgotten, harness, person, silent, into_wait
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
