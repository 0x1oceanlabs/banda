//! How many turns Banda opens for an Arc a day, as its Person bounds them.

use super::{LASTS, short, tell_both};
use crate::model::ThreadId;
use crate::notices::put;
use crate::wakes::put_off::stopped;
use crate::{store, times};
use banda_kernel::{Error, Participant, Tx};

/// [`super::tell`], of a wake no one asked for, for an Arc whose Person bounds
/// the turns Banda opens for it a day (`[arc] turns-a-day`, ADR 0185,
/// decision 8): once Banda opened `bound` of its turns since this
/// machine's midnight, those of the Arc's own waits among them, the line
/// is only posted, for the Agent's next turn. News the Arc waits on
/// asked for its turn, as its Person's message does: it counts, and is
/// not held. With no bound, or put off, when no turn opens at all, as
/// [`super::tell`]. The Person reads `says`, the Agent `reads` (#4581), and
/// after it what it `meant` to do; a line of one Task says which, `task`
/// (#4613).
pub(crate) fn tell_within(
    tx: &mut Tx<'_>,
    thread: ThreadId,
    (says, reads): (&str, &str),
    task: Option<ThreadId>,
    meant: &str,
    bound: Option<u32>,
) -> Result<(), Error> {
    let most = match bound {
        Some(most)
            if store::told_since(tx.sql(), thread, midnight(tx.now()))? >= most
                && !stopped(tx.sql(), thread)? =>
        {
            most
        }
        _ => return tell_both(tx, (thread, None), says, Some(reads), task, meant, None),
    };
    let Some((_, by)) = store::title_and_agent(tx.sql(), thread)? else {
        return Ok(());
    };
    let held = |line: &str, whom: &str| {
        format!(
            "{} It waits: Banda opened as many turns of this Arc today as {whom} ({most}).",
            short(line)
        )
    };
    let reads = held(reads, "its Person lets it") + meant;
    let says = held(says, "you let it");
    put(tx, Participant::Agent(by), thread, &says, Some(reads), task)
}

/// When `now`'s day began on this machine's clock, both in ms: its
/// midnight, or the hour after where a change of time skipped it
/// ([`times::local`]); a day before `now` where its clock knows neither.
fn midnight(now: i64) -> i64 {
    use chrono::{Local, NaiveTime, TimeZone};
    let day = Local.timestamp_millis_opt(now).single();
    let began = day.and_then(|at| times::local(&Local, at.date_naive().and_time(NaiveTime::MIN)));
    began.unwrap_or(now - LASTS)
}
