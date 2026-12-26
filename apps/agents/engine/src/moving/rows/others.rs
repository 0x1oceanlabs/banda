//! What a Task that comes may not name as its own: another Task's. By its
//! Agent this Project knows whose the Agent's words are, by a turn's message
//! whose the turn is, by an entry's turn what the turn did, by the Question
//! of a word held for a yes what that yes or no is said of, and by a notice's
//! message what that message's turn is told; and a lane or a Crew is what its
//! entries say. So each is of one Task (ADR 0006).

use super::TableRows;
use crate::store;
use banda_kernel::{Error, Refusal};
use rusqlite::Connection;
use rusqlite::types::Value;
use std::collections::HashSet;

/// The columns that name a Task's own by its ID, in any table that has them.
const IDS: [&str; 9] = [
    "id", "thread", "agent", "turn", "message", "item", "taken_by", "sub", "crew",
];

/// Refused where the Task of `tables`, which is not here, names another's:
/// its `agent`, a turn or an entry.
pub(super) fn none(
    sql: &Connection,
    agent: Option<&str>,
    tables: &[TableRows],
) -> Result<(), Error> {
    let not_whole = || Refusal::conflict("The Task did not come whole: carry it again.");
    // A turn's session has the pass of the Agent it names, one's too that an
    // earlier version let land.
    let own = Value::Text(agent.unwrap_or_default().to_owned());
    let mut turns = tables.iter().filter(|one| one.table == "agents_turns");
    if !tables.iter().all(as_written) || !turns.all(|turns| turns.only("agent", &own)) {
        return Err(not_whole().into());
    }
    if let Some(agent) = agent.and_then(|agent| agent.parse().ok())
        && store::thread_of(sql, agent)?.is_some()
    {
        return Err(Refusal::conflict(
            "This Task’s Agent already works in another Task there. Choose another Project.",
        )
        .into());
    }
    for (table, column, other) in [
        ("agents_turns", "message", "agents_items"),
        ("agents_held", "item", "agents_items"),
        ("agents_items", "turn", "agents_turns"),
        ("agents_items", "sub", "agents_subagents"),
        ("agents_items", "crew", "agents_crews"),
        ("agents_subagents", "turn", "agents_turns"),
        ("agents_crews", "turn", "agents_turns"),
        ("agents_notices", "item", "agents_items"),
        ("agents_notices", "taken_by", "agents_items"),
        ("agents_asked", "item", "agents_items"),
    ] {
        let table = tables.iter().find(|one| one.table == table);
        let Some((table, at)) = table.and_then(|table| Some((table, table.at(column)?))) else {
            continue;
        };
        let mut asked = HashSet::new();
        for row in table.rows.iter().filter(|row| !taken_back(table, row)) {
            // Many entries are of one turn.
            if let Value::Text(id) = &row[at]
                && asked.insert(id)
                && store::has(sql, other, id)?
            {
                return Err(not_whole().into());
            }
        }
    }
    Ok(())
}

impl TableRows {
    /// Whether `row` has `value` in `column`.
    fn says(&self, row: &[Value], column: &str, value: &Value) -> bool {
        self.at(column).is_some_and(|at| row[at] == *value)
    }

    /// Whether `row`, a turn's, is of one stopped before it ran.
    pub(super) fn never_ran(&self, row: &[Value]) -> bool {
        self.says(row, "state", &Value::Text(store::stopped_word()))
            && self.says(row, "started_at", &Value::Null)
    }
}

/// Whether each of the [`IDS`] in `table` is written the one way this engine
/// writes it: rows are found by that text, and read back in any other too.
fn as_written(table: &TableRows) -> bool {
    let written = |id: &Value| match id {
        Value::Null => true,
        Value::Text(id) => id
            .parse::<uuid::Uuid>()
            .is_ok_and(|read| read.to_string() == *id),
        _ => false,
    };
    let mut at = IDS.iter().filter_map(|column| table.at(column));
    at.all(|at| table.rows.iter().all(|row| written(&row[at])))
}

/// Whether `row` is a turn taken back, or stopped before it ran, which does
/// nothing more: a fork's may name its source's message, which it has no copy
/// of.
fn taken_back(table: &TableRows, row: &[Value]) -> bool {
    let withdrawn = Value::Text(store::withdrawn_word());
    table.table == "agents_turns" && (table.says(row, "state", &withdrawn) || table.never_ran(row))
}
