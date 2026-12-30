//! An Arc its Person put off is stopped (ADR 0185, decision 8; ADR 0227,
//! decision 9): no news opens a turn of it, nor a time of its own. A
//! message to it does. An ordinary Task is not stopped so: what it waits on
//! opens its turn, put off or not. Nor is an Arc its own Agent put off, till
//! what it waits on comes.
//!
//! What came waits where it is kept already. The Tasks at its Person's turn
//! are read as it wakes, as by any catch-up ([`super::catch_up`]); a time
//! stays due, so one missed five times comes once; and other news is a line
//! for the Agent's next message, as past the day's turns (`notices::put`),
//! which its Later keeps that it waits ([`Later::news`]).

pub use super::catch_up::awake;
use super::open_arc;
use crate::model::{Later, ThreadId};
use crate::{starters, store, waits};
use banda_kernel::{Error, PersonId, Tx};
use rusqlite::Connection;

/// Whether `thread` is an Arc its Person put off, and not awake yet.
pub fn stopped(sql: &Connection, thread: ThreadId) -> Result<bool, Error> {
    if !open_arc(sql, thread)? {
        return Ok(false);
    }
    let Some(person) = starters::acts_for(sql, thread)? else {
        return Ok(false);
    };
    Ok(store::later(sql, thread, person)?.is_some_and(|later| later.stops()))
}

/// Whether `later`, about to be kept as `person`'s of `thread`, ends the
/// stop of an Arc: its times that came are told now, before it is awake, so
/// they open no turn of their own; and once it is kept, [`awake`] is due.
pub fn ends(
    tx: &mut Tx<'_>,
    (thread, person): (ThreadId, PersonId),
    later: &Later,
) -> Result<bool, Error> {
    let ends = !later.stops()
        && stopped(tx.sql(), thread)?
        && starters::acts_for(tx.sql(), thread)? == Some(person);
    if ends {
        waits::times_up(tx, thread)?;
    }
    Ok(ends)
}
