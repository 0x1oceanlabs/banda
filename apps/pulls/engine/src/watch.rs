//! Who waits on a pull request (ADR 0159, decision 4), all of it here.
//! The Tasks keep who waits, and pulls only asks them: `ask` says
//! `watch.asked` or `watch.ended` about the pull request, as one is
//! linked, let go of, merged or closed. What the Tasks answer
//! (`wait.set`, `wait.ended`) `follow` hears and keeps on the link as
//! `auto_fix`: a copy, read where pulls needs it with no call to the
//! Tasks, for which pull request is read with no window and whose turn
//! one is.

use crate::fact::{Fact, Watched};
use crate::model::{PullRef, Snapshot, State};
use crate::reader::Live;
use crate::store::Row;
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
    let watched = Watched {
        thread: thread.to_owned(),
        waits,
        label: format!("#{}", pull.number),
    };
    let fact = if waits {
        Fact::WatchAsked(watched)
    } else {
        Fact::WatchEnded(watched)
    };
    tx.say(&fact, Some(&pull.url()), author)?;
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
        let ours = event.payload["source"] == "pulls";
        let pull = event.payload["subject"]
            .as_str()
            .filter(|_| ours)
            .and_then(banda_forge::parse_url);
        let waits = event.kind == "wait.set";
        let kept = heard.react(event, move |tx, event| match (&event.subject, &pull) {
            (Some(thread), Some(pull)) => {
                keep(tx.sql(), thread, pull, waits)?;
                if waits && let Some((read, _)) = crate::store::read(tx.sql(), pull)? {
                    crate::stands::say(tx, event.author, pull, &read, true)?;
                }
                Ok(())
            }
            _ => Ok(()),
        });
        match kept.await {
            Ok(_) => live.poke(false),
            Err(error) => {
                tracing::warn!(%error, "who waits on a pull request was not kept");
                return;
            }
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

/// Whether a Task waits on `pull`, of the `rows` that link it; none
/// where none links it.
pub fn told(rows: &[Row], pull: &PullRef) -> Option<bool> {
    let mut linking = rows.iter().filter(|row| row.pull == *pull).peekable();
    linking.peek()?;
    Some(linking.any(|row| row.auto_fix))
}

/// The Person's switch (ADR 0159, decision 4): asks that the Task that
/// works on `pull` wait on it, or that none that links it does. Says
/// whether a Task links it.
pub fn set(tx: &mut Tx<'_>, author: Participant, pull: &PullRef, on: bool) -> Result<bool, Error> {
    let rows = crate::store::links(tx.sql())?;
    let linking: Vec<&Row> = rows.iter().filter(|row| row.pull == *pull).collect();
    // On, the Task that works on it; off, each that links it: the copy
    // here lags what the Tasks keep, and they take no end of a wait
    // they do not keep.
    let asked: Vec<&Row> = match on {
        true => crate::reader::owner(&linking).into_iter().collect(),
        false => linking.clone(),
    };
    for row in asked {
        ask(tx, author, &row.thread, pull, on)?;
    }
    Ok(!linking.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::By;

    /// A page says whether its pull request's news is told: to no one
    /// where no Task links it, and to one as soon as one that links it
    /// waits.
    #[test]
    fn a_pull_request_is_told_of_once_a_task_that_links_it_waits() {
        let pull = |number| PullRef {
            host: "github.com".into(),
            repo: "o/r".into(),
            number,
        };
        let row = |thread: &str, number, auto_fix| Row {
            thread: thread.into(),
            pull: pull(number),
            url: pull(number).url(),
            by: By::Person,
            auto_fix,
        };
        let rows = [row("t1", 7, false), row("t2", 7, true), row("t1", 8, false)];
        assert_eq!(told(&rows, &pull(7)), Some(true));
        assert_eq!(told(&rows, &pull(8)), Some(false));
        assert_eq!(told(&rows, &pull(9)), None);
    }
}
