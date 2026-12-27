//! A turn Banda opened that a usage limit stopped (#5609): what its Agent
//! is told as it goes on, when it does by itself, and what the next one is
//! told where nothing went on with it.

use super::TIME;
use crate::model::{Failure, Later, Opener, ThreadId, Wake};
use crate::{laters, marks, rules, starters, store};
use banda_kernel::{Error, Participant, PersonId, Tx};
use rusqlite::Connection;

/// What goes before the news of a turn that goes on: its session may not
/// hold it, as after a move to another account, so the news is said again.
const GO_ON: &str = "A usage limit stopped your last turn. Go on from where it stood, and do \
     nothing again that it did. It began with this:";

/// What goes after news that comes to an Agent whose turn before it a
/// limit stopped.
pub(super) const STOPPED: &str = " A usage limit stopped your turn before this one: what it \
     was to do may not be done.";

/// What the Agent of `turn`, one Banda opened, reads for its notice's
/// words, `news`.
pub fn reads(sql: &Connection, turn: &store::Turn, news: &str) -> Result<String, Error> {
    Ok(super::prompt(&match goes_again(sql, turn)? {
        true => format!("{GO_ON}\n\n{news}"),
        false => news.to_owned(),
    }))
}

/// Whether `turn` goes on with one before it, on the same news.
fn goes_again(sql: &Connection, turn: &store::Turn) -> Result<bool, Error> {
    let first = store::turns_of(sql, turn.message)?.into_iter().next();
    Ok(first.is_some_and(|first| first.id != turn.id))
}

/// Whose `turn`, which ends now with `failure`, goes on by itself, and
/// when: one Banda opened, as the limit that stopped it resets. Not where a
/// time of its Task comes first, whose turn is told instead ([`STOPPED`]);
/// not one that went on so already, as a moment gets one turn more at most;
/// and not in a Task no turn runs in, or that asks its Person, whom it
/// calls on, or that they put off themselves: their Later is theirs, and
/// the failure wakes it.
pub fn resets(
    tx: &Tx<'_>,
    turn: &store::Turn,
    failure: Option<Failure>,
) -> Result<Option<(PersonId, i64)>, Error> {
    let (sql, thread) = (tx.sql(), turn.thread);
    let at = match failure {
        Some(Failure::UsageLimit {
            until: Some(at), ..
        }) if turn.opener == Opener::Told => at,
        _ => return Ok(None),
    };
    let whose = starters::whose_turn(sql, turn)?;
    let Some(person) = starters::or_began(sql, thread, whose)? else {
        return Ok(None);
    };
    let sleeps = store::later(sql, thread, person)?
        .is_some_and(|later| rules::later::asleep(&later, tx.now()));
    let comes_first = || -> Result<bool, Error> {
        let up = store::waits_up(sql, thread, at)?;
        Ok(up.iter().any(|(on, ..)| on.source == TIME))
    };
    let stays = at <= tx.now()
        || sleeps
        || marks::shut(sql, thread)?
        || store::asks(sql, thread)?
        || store::archived(sql, thread)?.is_some()
        || goes_again(sql, turn)?
        || comes_first()?;
    Ok((!stays).then_some((person, at)))
}

/// `turn`, which a limit stopped, goes on at `until` for `person`: the
/// Later they would have put its Task off with.
pub fn goes_on(
    tx: &mut Tx<'_>,
    turn: &store::Turn,
    (person, until): (PersonId, i64),
) -> Result<(), Error> {
    let by = Participant::Agent(turn.agent);
    let later = Later {
        at: tx.now(),
        by,
        until: Some(until),
        someday: false,
        woke: None,
        resume: Some(turn.id),
        woke_seen: None,
    };
    laters::keep(tx, by, (turn.thread, person), &later)
}

/// Whether Banda put a Task off with `later`, till a turn of its own goes on
/// ([`goes_on`]): an Agent's never does (ADR 0074, decision 10).
pub fn is_own(later: &Later) -> bool {
    let banda = matches!(later.by, Participant::Agent(_));
    banda && later.woke.is_none() && later.resume.is_some()
}

/// A turn of `thread` starts, so what Banda put it off for is over: that
/// turn went on, or another came first and it never does. It calls no one.
pub fn over(tx: &mut Tx<'_>, thread: ThreadId) -> Result<(), Error> {
    for (person, later) in store::laters(tx.sql(), thread)? {
        if is_own(&later) {
            let by = later.by;
            let woke = crate::model::Woke {
                at: tx.now(),
                by: Wake::Woken,
            };
            laters::woke(tx, by, (thread, person), later, woke)?;
        }
    }
    Ok(())
}
