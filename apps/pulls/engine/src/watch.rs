//! Who waits on a pull request (ADR 0159, decision 4), all of it here.
//! The Tasks keep who waits, and pulls only asks them: `ask` says
//! `watch.asked` or `watch.ended` about the pull request, as one is
//! linked, let go of, merged or closed. What the Tasks answer
//! (`wait.set`, `wait.ended`) `follow` hears and keeps on the link as
//! `auto_fix`: a copy, read where pulls needs it with no call to the
//! Tasks, for which pull request is read with no window and whose turn
//! one is.

use crate::model::{PullRef, Snapshot, State};
use crate::reader::Live;
use crate::shell;
use crate::store::{Row, VERSION};
use banda_kernel::{Error, Listener, Participant, Tx};
use rusqlite::{Connection, params};
use std::sync::Arc;

/// The name of its listener of who waits on a pull request, as the Tasks
/// say (ADR 0159, decision 2).
pub const WAITS: &str = "waits";

/// Asks that `thread` wait on `pull`, or `waits` no longer: `watch.asked`
/// or `watch.ended` about the pull request, which the Tasks hear. They
/// keep who waits, and say so (`follow`).
pub fn ask(
    tx: &mut Tx<'_>,
    author: Participant,
    thread: &str,
    pull: &PullRef,
    waits: bool,
) -> Result<(), Error> {
    let kind = if waits { "watch.asked" } else { "watch.ended" };
    // What the Task calls the wait where it shows it (ADR 0168).
    let label = format!("#{}", pull.number);
    let asked = serde_json::json!({ "thread": thread, "waits": waits, "label": label });
    tx.emit(kind, VERSION, Some(&pull.url()), author, &asked)?;
    Ok(())
}

/// Keeps what the Tasks said: `thread` waits on `pull`, or no longer.
fn keep(sql: &Connection, thread: &str, pull: &PullRef, waits: bool) -> Result<(), Error> {
    sql.execute(
        "UPDATE pulls_links SET auto_fix = ?5
         WHERE thread = ?1 AND host = ?2 AND repo = ?3 AND number = ?4",
        params![thread, pull.host, pull.repo, pull.number, waits],
    )?;
    Ok(())
}

/// Keeps which Task waits on which pull request, as the Tasks say it
/// (`wait.set`, `wait.ended`): one waited on is read with no window, and
/// what it needs is its Agent's turn.
pub async fn follow(mut heard: Listener, live: Arc<Live>) {
    loop {
        let event = match heard.next().await {
            Ok(Some(event)) => event,
            Ok(None) => return,
            Err(error) => {
                tracing::warn!(%error, "pulls stopped hearing who waits");
                return;
            }
        };
        let Some(project) = heard.project() else {
            return;
        };
        let ours = event.payload["source"] == "pulls";
        let pull = event.payload["subject"]
            .as_str()
            .filter(|_| ours)
            .and_then(shell::parse_url);
        let waits = event.kind == "wait.set";
        let ack = heard.ack(&event);
        let kept = project.write(move |tx| {
            tx.ack(&ack)?;
            match (&event.subject, &pull) {
                (Some(thread), Some(pull)) => keep(tx.sql(), thread, pull, waits),
                _ => Ok(()),
            }
        });
        match kept.await {
            Ok(()) => live.poke(false),
            Err(error) => tracing::warn!(%error, "who waits on a pull request was not kept"),
        }
    }
}

/// Whether a Task waits on a pull request still open, or not read yet.
pub fn open(rows: &[Row], known: &[(PullRef, Option<(Snapshot, bool)>)]) -> bool {
    known.iter().any(|(pull, kept)| {
        let open = kept
            .as_ref()
            .is_none_or(|(snapshot, _)| snapshot.state == State::Open);
        open && rows.iter().any(|row| row.pull == *pull && row.auto_fix)
    })
}
