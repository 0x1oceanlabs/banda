//! Arcs (ADR 0185): a Task its Person made an Arc, which keeps their work
//! in view. This is the one place a Task's kind is written; what wakes an
//! Arc and how the window shows it are later slices (#2748).

use crate::emit;
use crate::model::{Fact, TaskKind, ThreadId};
use crate::store;
use banda_kernel::{Error, Participant, Refusal, Tx};
use schemars::JsonSchema;
use serde::Deserialize;
use ts_rs::TS;

/// What `agents.make_arc` is asked: a Task, and whether it is an Arc from
/// now, or an ordinary Task again.
#[derive(Deserialize, TS, JsonSchema)]
#[ts(export_to = "agents/")]
pub struct MakeArc {
    task: ThreadId,
    arc: bool,
}

/// Makes `task` an Arc, or an ordinary Task again, in a Project that is
/// `trusted` or not: an Arc is made only in a trusted one (ADR 0185,
/// decision 4). One of that kind already stays as it is.
pub fn make(
    tx: &mut Tx<'_>,
    author: Participant,
    trusted: bool,
    MakeArc { task, arc }: MakeArc,
) -> Result<(), Error> {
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
    if kind == was {
        return Ok(());
    }
    store::set_kind(tx.sql(), task, kind)?;
    emit(tx, author, task, &Fact::ThreadKind { thread: task, kind })
}
