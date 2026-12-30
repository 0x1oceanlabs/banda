//! A Later's time comes (ADR 0074, decision 3 as changed on 2026-11-09):
//! the host, which keeps the Later, is its one clock. As the time comes it
//! writes `thread.woke` by `time`, once, so every window and machine hears
//! the same waking, and one put off to go on by itself (decision 8) sends
//! its failed turn again. A time that passed while the engine was off
//! comes as it starts, with the moment it was due.
//!
//! The same clock ends a wait that lasted its time with no news (ADR
//! 0168, decision 6; `waits::overdue`), tells a wait on a time as it
//! comes (#3300), asks the App a wait on a call names (ADR 0226), and lets
//! go of a message held for a day (ADR 0166, decision 3; `held::let_go`).

use crate::model::{ThreadId, Wake, Woke};
use crate::rules::later::asleep;
use crate::{store, waits};
use banda_kernel::{Error, EventFilter, Listener, PersonId, Tx, now_ms};
use rusqlite::Connection;
use std::time::Duration;

/// The name of the module's listener of new Laters. It kept its name
/// from when it heard only those that go on by themselves, so its place
/// in the log holds.
pub const LISTENER: &str = "laters";

/// The facts that may bring a nearer time: a new Later, a Thread that
/// came with its Later from another Project (ADR 0098, decision 14), and
/// a new wait.
pub fn put_off() -> EventFilter {
    EventFilter {
        module: Some("agents".into()),
        subject: None,
        kinds: Some(vec![
            "thread.later".into(),
            "thread.arrived".into(),
            "wait.set".into(),
        ]),
    }
}

/// Wakes each put-off Thread as its time comes. It hears new Laters, each
/// acked once the Laters are read again, looks again at least once a
/// minute, and stops with its Project.
pub async fn watch(mut heard: Listener) {
    let mut woken: Option<i64> = None;
    let mut looking = waits::Looking::default();
    loop {
        let Some(project) = heard.project() else {
            return;
        };
        let now = now_ms();
        let timed = project.read(timed).await.unwrap_or_else(|error| {
            tracing::warn!(%error, "the Laters with a time were not read");
            Vec::new()
        });
        let (due, waiting): (Vec<_>, Vec<_>) = timed.into_iter().partition(|&(_, at)| at <= now);
        // One write each, so one that fails leaves the others, and is
        // tried again on the next look.
        for (whose, _) in due {
            if let Err(error) = project.write(move |tx| comes(tx, whose)).await {
                tracing::warn!(%error, "a put-off Task did not wake at its time");
            }
        }
        // And each wait that lasted its time with no news ends (ADR
        // 0168, decision 6), on the same clock.
        let ends = project.read(wait_ends).await.unwrap_or_else(|error| {
            tracing::warn!(%error, "when the waits end was not read");
            Vec::new()
        });
        for &(thread, at) in &ends {
            if at > now {
                continue;
            }
            match project.write(move |tx| waits::overdue(tx, thread)).await {
                Ok(looks) => looking.look(&project, looks),
                Err(error) => {
                    tracing::warn!(%error, "a wait that lasted its time did not end");
                }
            }
        }
        // What came due ended: read again, so a Task's next time, under
        // the one that came, is not a look late (#3300).
        let ends = match ends.iter().any(|&(_, at)| at <= now) {
            true => project.read(wait_ends).await.unwrap_or(ends),
            false => ends,
        };
        // And a message held for a day is let go (ADR 0166, decision 3),
        // by the same clock: a minute late at most.
        let overdue = project.read(move |sql| crate::held::overdue(sql, now));
        let overdue = overdue.await.unwrap_or_else(|error| {
            tracing::warn!(%error, "the messages held for a day were not read");
            Vec::new()
        });
        for item in overdue {
            let gone = project.write(move |tx| crate::held::let_go(tx, item));
            if let Err(error) = gone.await {
                tracing::warn!(%error, "a message held for a day was not let go");
            }
        }
        drop(project);
        if let Some(seq) = woken.take()
            && let Err(error) = heard.ack_through(seq).await
        {
            tracing::warn!(%error, "the Laters' place in the log was not kept");
        }
        // Until the next one's time, a new Later, or a minute: a timer
        // stops while the machine sleeps, and the wall clock does not.
        let times = waiting
            .iter()
            .map(|&(_, at)| at)
            .chain(ends.iter().map(|&(_, at)| at));
        let later = times.map(|at| at - now);
        let next = later.filter(|&ms| ms > 0).min();
        let wait = next.map_or(LOOK, |ms| LOOK.min(Duration::from_millis(ms as u64)));
        match tokio::time::timeout(wait, heard.next()).await {
            Ok(Ok(Some(event))) => woken = Some(event.seq),
            Ok(Ok(None) | Err(_)) => return,
            Err(_) => {}
        }
    }
}

/// How long the host waits at most before it looks at the clock again.
const LOOK: Duration = Duration::from_secs(60);

/// The time of `person`'s Later of `thread` has come: it woke at that
/// time, by `time`, as the one who put it off, and a failed turn it goes
/// on with goes again, once. A Later that woke, or was put off again to a
/// later time, stays as it is.
fn comes(tx: &mut Tx<'_>, (thread, person): Whose) -> Result<(), Error> {
    let Some(mut later) = store::later(tx.sql(), thread, person)? else {
        return Ok(());
    };
    // Woken already, or put off again to a later time.
    if later.woke.is_some() || asleep(&later, tx.now()) {
        return Ok(());
    }
    let Some(at) = later.until else {
        return Ok(());
    };
    // One Banda set itself calls no one: the turn that goes on does.
    let own = crate::waits::limited::is_own(&later);
    let wake = if own { Wake::Woken } else { Wake::Time };
    let (by, resume) = (later.by, later.resume.take());
    let woke = Woke { at, by: wake };
    crate::laters::woke(tx, by, (thread, person), later, woke)?;
    // Refused, it is not tried again: the Later has gone on once.
    if let Some(turn) = resume
        && let Err(error) = crate::queue::retry(tx, by, turn)
    {
        tracing::warn!(%error, "a put-off Task's failed turn did not go again");
    }
    Ok(())
}

/// When the first wait of each Task ends or comes, but the times due of an
/// Arc its Person put off: they come as it wakes (`wakes::put_off`).
fn wait_ends(sql: &Connection) -> Result<Vec<(ThreadId, i64)>, Error> {
    let now = now_ms();
    let mut ends = Vec::new();
    for (thread, at) in store::wait_ends(sql)? {
        if at > now || !waits::due(sql, thread, now)?.is_empty() {
            ends.push((thread, at));
        }
    }
    Ok(ends)
}

/// A Later, by its Thread and whose it is (#3425).
type Whose = (ThreadId, PersonId);

/// Each Later with a time that has yet to wake, with its time: every
/// Person's.
fn timed(sql: &Connection) -> Result<Vec<(Whose, i64)>, Error> {
    let mut statement = sql.prepare(
        "SELECT thread, person, json_extract(later, '$.until') FROM agents_views
         WHERE json_extract(later, '$.until') IS NOT NULL
           AND json_extract(later, '$.woke') IS NULL",
    )?;
    let rows = statement.query_map([], |row| Ok(((row.get(0)?, row.get(1)?), row.get(2)?)))?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}
