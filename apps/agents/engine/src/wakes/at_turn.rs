//! What stands at its Person's turn in a Project now, as an Arc that
//! catches up reads it, of each Project on each machine (ADR 0185,
//! decision 9): each Task, why it calls, by which turn and since when, and
//! nothing of its words.

use super::{Known, cause_of, led_later, mark_of};
use crate::model::{Calls, Stands, ThreadId, TurnId};
use crate::{elsewhere, starters, store};
use banda_kernel::{Call, Error, PersonId, ProjectId, Refusal, Right, now_ms};
use rusqlite::{Connection, params};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// A Task at its Person's turn, as `agents.at_turn` says it: why it calls
/// and as which turn, and nothing of its words.
#[derive(Clone, Debug, Serialize, Deserialize, TS, JsonSchema)]
#[ts(export_to = "agents/")]
pub struct AtTurn {
    pub task: ThreadId,
    pub project: ProjectId,
    pub cause: Calls,
    #[serde(default)]
    #[ts(optional)]
    pub mark: Option<TurnId>,
    /// Since when it calls, in ms since the epoch, or since the Arc that
    /// asked leads it, where that came later: said on this machine alone, as
    /// no machine reads another's clock.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "number")]
    pub since: Option<i64>,
    /// And to another machine, for how long, in ms. Neither from an engine
    /// before (#4756).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "number")]
    pub stood: Option<i64>,
    /// Whether the Agent of the Arc that asked started it: said where the
    /// Arc named itself ([`AtTurnFor`]), by no older engine.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub started: Option<bool>,
    /// When it was handed on to that Arc, where it stood so before
    /// ([`super::ArcWake::led`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "number")]
    pub led: Option<i64>,
    /// It carries an Arc's conversation, so its Project's Arcs alone hear
    /// it ([`super::to_arcs`], #3418): answered to no other Project's.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[ts(as = "Option<bool>", optional)]
    pub home: bool,
}

/// Whom `agents.at_turn` is read for.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, TS, JsonSchema)]
#[ts(export_to = "agents/")]
pub struct AtTurnFor {
    /// The Arc that catches up; an older engine names none.
    #[serde(default)]
    #[ts(optional)]
    pub arc: Option<ThreadId>,
}

/// This Project's Tasks of its caller's Person at their turn, but Arcs
/// and those in the Archive, as `agents.at_turn` answers: in a Project
/// trusted or not, as such a Task wakes an Arc while its engine runs.
/// None to a caller whose Person this machine does not know, nor to an
/// Arc of a Project whose words this one's Person holds or refuses by
/// name, as none of its Tasks wakes it (#3518). Answered to another
/// machine, it makes this engine read its Arcs again ([`Known::forget`]).
pub async fn at_turn(
    call: &Call,
    AtTurnFor { arc }: AtTurnFor,
    known: &Known,
    holds: bool,
) -> Result<Vec<AtTurn>, Refusal> {
    let Ok(person) = call.own(Right::Read).await else {
        return Ok(Vec::new());
    };
    let (here, from) = (call.project().id(), call.delivered_from());
    let read = move |sql: &Connection| {
        if let Some(from) = from
            && elsewhere::named(sql, from)?
        {
            return Ok(Vec::new());
        }
        let others = from.is_some_and(|from| from != here);
        at_turn_in(sql, (here, others), (person, arc), holds)
    };
    // Before it reads: a Task that comes to its turn meanwhile is in the
    // answer, or its wake goes to the Arcs as they are now.
    let away = call.delivered_from_machine().is_some();
    if away {
        known.forget();
    }
    let mut at_turn = call.project().read(read).await?;
    if away {
        for one in &mut at_turn {
            one.stood = one.since.take().map(|since| now_ms() - since);
        }
    }
    Ok(at_turn)
}

/// `person`'s Tasks of `sql`, the Project `here`'s, at their turn, and
/// why, as `holds` ([`cause_of`]), and whether `arc` leads each; for an Arc
/// of `others`, none that carries an Arc's conversation (`store::arc_talk`,
/// #3418).
pub(super) fn at_turn_in(
    sql: &Connection,
    (here, others): (ProjectId, bool),
    (person, arc): (PersonId, Option<ThreadId>),
    holds: bool,
) -> Result<Vec<AtTurn>, Error> {
    let mut read = sql.prepare(
        "SELECT id, stands, arc_talk, COALESCE(lead, parent), lead_at FROM agents_threads
         WHERE kind != 'arc' AND archived IS NULL AND stands IS NOT NULL
             AND NOT (?1 AND arc_talk)",
    )?;
    let rows = read.query_map(params![others], |row| {
        Ok((
            row.get::<_, ThreadId>(0)?,
            row.get::<_, String>(1)?,
            row.get(2)?,
            row.get::<_, Option<ThreadId>>(3)?,
            row.get::<_, Option<i64>>(4)?,
        ))
    })?;
    let mut calling = Vec::new();
    for row in rows {
        let (task, stands, home, lead, lead_at) = row?;
        let started = arc.map(|arc| lead == Some(arc));
        let stands = serde_json::from_str::<Stands>(&stands).ok();
        calling.extend(super::calling(stands).map(|(stands, calls)| {
            let led =
                arc.and_then(|arc| led_later(arc, lead.map(|lead| (lead, lead_at)), stands.since));
            (task, stands, calls, (home, started, led))
        }));
    }
    let ids: Vec<ThreadId> = calling.iter().map(|(task, ..)| *task).collect();
    let persons = starters::acts_for_each(sql, &ids)?;
    // As they go by now ([`live`]).
    let person = starters::names::of(sql, person)?;
    let mut found = Vec::new();
    for (task, stands, calls, (home, started, led)) in calling {
        if persons.get(&task) != Some(&Some(person)) {
            continue;
        }
        let plan = match calls == Calls::Done && holds {
            true => store::thread(sql, task)?.map(|task| task.plan),
            false => None,
        };
        let latest = store::latest_told(sql, task)?.map(|latest| latest.turn);
        found.push(AtTurn {
            task,
            project: here,
            cause: cause_of(sql, (task, &plan.unwrap_or_default()), calls, holds)?,
            mark: mark_of(stands, latest),
            since: led.or(stands.since),
            stood: None,
            started,
            led,
            home,
        });
    }
    Ok(found)
}
