//! Whose what a Task holds is, in the places a version before this one left
//! as they came from another machine: a turn or a wait of nobody, who put it
//! off or closed it, and who wrote a word it holds for a yes. Each is its
//! bringer's (ADR 0116, decision 5), as it lands, and in a copy that version
//! let land, as the same move comes again.

use super::{TableRows, VIEWS, named_as};
use crate::model::{Archived, ThreadId};
use crate::store::{THREAD_TABLES, json};
use banda_kernel::{Error, Participant, PersonId};
use rusqlite::types::Value;
use rusqlite::{Connection, params};

/// Those places of `tables`, `one`'s.
pub(super) fn said(tables: &mut [TableRows], one: PersonId) -> Result<(), Error> {
    let whole = serde_json::to_value(Participant::Person(one)).map_err(Error::from)?;
    for table in tables {
        let named = match table.table {
            "agents_held" => table.at("held"),
            // Who put it off wakes it, and has its failed turn go again. A
            // Task keeps one of its own from before each had theirs, which
            // becomes theirs as the Project opens (`marks::moved_in`).
            VIEWS | "agents_threads" => table.at("later"),
            _ => None,
        };
        let whose = table.at("person");
        let archived = table.at("archived");
        for row in &mut table.rows {
            if let Some(whose) = whose.and_then(|at| row.get_mut(at))
                && *whose == Value::Null
            {
                *whose = Value::Text(one.to_string());
            }
            // Who closed it.
            if let Some(Value::Text(archived)) = archived.and_then(|at| row.get_mut(at)) {
                let mut read: Archived = serde_json::from_str(archived)?;
                read.by = read.by.and(Some(one));
                *archived = json(&read)?;
            }
            if let Some(Value::Text(text)) = named.and_then(|at| row.get_mut(at))
                && let Some(named) = named_as(text, &whole)
            {
                *text = named;
            }
        }
    }
    Ok(())
}

/// Writes `now` over `was`, `thread`'s rows as they are kept: the same rows,
/// in the same order, some of whose values are others.
pub(super) fn write(
    sql: &Connection,
    thread: ThreadId,
    was: &[TableRows],
    now: &[TableRows],
) -> Result<(), Error> {
    for ((was, now), (table, whose)) in was.iter().zip(now).zip(THREAD_TABLES) {
        if was == now {
            continue;
        }
        let mut kept = sql.prepare(&format!(
            "SELECT rowid FROM {table} WHERE {whose} ORDER BY rowid"
        ))?;
        let kept = kept
            .query_map(params![thread], |row| row.get::<_, i64>(0))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        for (id, (before, row)) in kept.iter().zip(was.rows.iter().zip(&now.rows)) {
            for (column, (before, value)) in now.columns.iter().zip(before.iter().zip(row)) {
                if before != value {
                    sql.execute(
                        &format!("UPDATE {table} SET {column} = ?2 WHERE rowid = ?1"),
                        params![id, value],
                    )?;
                }
            }
        }
    }
    Ok(())
}
