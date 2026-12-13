//! Arcs (ADR 0185): a Task its Person made an Arc, which keeps their work
//! in view. This is the one place a Task's kind is written, and what an
//! Arc hears: every Project, or those it names (decision 7). What wakes
//! it is `wakes.rs`'s; how the window shows it is a later slice (#2748).

use crate::emit;
use crate::model::{Fact, TaskKind, ThreadId};
use crate::store;
use banda_kernel::{Error, Participant, ProjectId, Refusal, Tx};
use rusqlite::params;
use schemars::JsonSchema;
use serde::Deserialize;
use ts_rs::TS;

/// What `agents.make_arc` is asked: a Task, and whether it is an Arc from
/// now, or an ordinary Task again.
#[derive(Deserialize, TS, JsonSchema)]
#[ts(export_to = "agents/")]
pub struct MakeArc {
    pub(crate) task: ThreadId,
    arc: bool,
    /// The Projects whose Tasks wake it; none for every Project.
    #[serde(default)]
    #[ts(optional)]
    hears: Option<Vec<ProjectId>>,
}

/// Makes `task` an Arc, or an ordinary Task again, in a Project that is
/// `trusted` or not: an Arc is made only in a trusted one (ADR 0185,
/// decision 4). One of that kind already stays as it is. Whether it
/// became an Arc now.
pub fn make(
    tx: &mut Tx<'_>,
    author: Participant,
    trusted: bool,
    MakeArc { task, arc, hears }: MakeArc,
) -> Result<bool, Error> {
    if arc && !trusted {
        return Err(Refusal::forbidden(
            "A Task becomes an Arc only in a Project its Person trusts.",
        )
        .into());
    }
    let kind = if arc { TaskKind::Arc } else { TaskKind::Task };
    let was = store::thread(tx.sql(), task)?
        .ok_or_else(|| Refusal::not_found("There is no such Task."))?
        .kind;
    let hears = hears
        .filter(|hears| arc && !hears.is_empty())
        .map(|hears| store::json(&hears))
        .transpose()?;
    let heard: Option<String> = tx.sql().query_row(
        "SELECT hears FROM agents_threads WHERE id = ?1",
        params![task],
        |row| row.get(0),
    )?;
    if kind == was && hears == heard {
        return Ok(false);
    }
    store::set_kind(tx.sql(), task, kind)?;
    tx.sql().execute(
        "UPDATE agents_threads SET hears = ?2 WHERE id = ?1",
        params![task, hears],
    )?;
    emit(tx, author, task, &Fact::ThreadKind { thread: task, kind })?;
    Ok(kind == TaskKind::Arc && was != TaskKind::Arc)
}
