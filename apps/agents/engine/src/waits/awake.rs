//! What waited for an Arc its Person put off is told as it is stopped no more
//! (`wakes::put_off`): its own waits' news, so no bound of its turns holds it.

use super::{CALL, TIME, short, tasks, tell_both, times_up};
use crate::model::ThreadId;
use crate::wakes::put_off::stopped;
use crate::{laters, starters, store, transcript};
use banda_kernel::{Error, Participant, Tx};
use rusqlite::Connection;

/// Whether lines wait in `thread` since its Person put it off, to be told
/// now: none where a turn took them since. A message about to take them
/// leaves them waiting, as it may be taken back. They are told once.
pub(crate) fn takes_waiting(tx: &mut Tx<'_>, thread: ThreadId) -> Result<bool, Error> {
    Ok(!laters::takes_lines(tx.sql(), thread)?
        && laters::takes_news(tx, thread)?
        && store::untaken_notices(tx.sql(), thread)? > 0)
}

/// Keeps `news` about `about`, an App and its subject, as a line for `thread`,
/// where its Person put it off, with what it `meant` to do then. Whether it
/// did. An Arc may be off for weeks, so of one subject its Agent reads the
/// last lines alone as it wakes (#5817, `store::notices_of`).
pub(crate) fn keeps(
    tx: &mut Tx<'_>,
    thread: ThreadId,
    news: &str,
    meant: &str,
    about: (&str, &str),
) -> Result<bool, Error> {
    let says = short(news);
    if says.is_empty() || !stopped(tx.sql(), thread)? {
        return Ok(false);
    }
    let Some((_, agent)) = store::title_and_agent(tx.sql(), thread)? else {
        return Ok(false);
    };
    laters::news_waits(tx, thread)?;
    let reads = (!meant.is_empty()).then(|| format!("{says}{meant}"));
    let by = Participant::Agent(agent);
    let line = transcript::notice_for(tx, by, thread, None, says, reads, None)?;
    store::keep_notice(tx.sql(), thread, line, Some(about))?;
    Ok(true)
}

/// Tells `arc`, awake again, that what waited stands above.
pub(crate) fn tell_awake(tx: &mut Tx<'_>, arc: ThreadId) -> Result<(), Error> {
    let says = "This Arc is awake: its Agent reads what came meanwhile.";
    let reads =
        "Your Person had put you off, and you are awake again. What came meanwhile is above.";
    tell_both(tx, (arc, None), says, Some(reads), None, "", None)
}

/// `task`, where it is to be no `arc`, is stopped by nothing from then on: its
/// times that came while it was are lines too, before it is an ordinary Task.
pub(crate) fn turns_back(tx: &mut Tx<'_>, task: ThreadId, arc: bool) -> Result<(), Error> {
    match !arc && in_the_list(tx.sql(), task)? && stopped(tx.sql(), task)? {
        true => times_up(tx, task),
        false => Ok(()),
    }
}

/// Whether `task` is in no Archive: everyone's, nor its own Person's.
fn in_the_list(sql: &Connection, task: ThreadId) -> Result<bool, Error> {
    let hidden = match starters::acts_for(sql, task)? {
        Some(person) => store::hidden(sql, task, person)?.is_some(),
        None => false,
    };
    Ok(!hidden && store::archived(sql, task)?.is_none())
}

/// The waits of `thread` that end or come at `now`: a stopped Arc's times stay
/// due till it wakes, and its other waits end as any, so nothing goes on to be
/// watched for it.
pub(crate) fn due(sql: &Connection, thread: ThreadId, now: i64) -> Result<Vec<store::Wait>, Error> {
    let mut up = store::waits_up(sql, thread, now)?;
    if stopped(sql, thread)? {
        up.retain(|(on, ..)| on.source != TIME && on.source != CALL);
    }
    Ok(up)
}

/// `task`, an Arc till now, is told of no other Tasks ([`tasks::no_arc`]), and
/// of what waited for it. One in Archive stays there: its lines wait for its
/// next message.
pub(crate) fn turned_back(
    tx: &mut Tx<'_>,
    author: Participant,
    task: ThreadId,
) -> Result<(), Error> {
    tasks::no_arc(tx, author, task)?;
    if !in_the_list(tx.sql(), task)? || !takes_waiting(tx, task)? {
        return Ok(());
    }
    let says = "This Task is stopped no more: its Agent reads what came meanwhile.";
    let reads = "News opens your turn again, as you are no Arc now. What came while your Person \
                 had put you off is above.";
    tell_both(tx, (task, None), says, Some(reads), None, "", None)
}
