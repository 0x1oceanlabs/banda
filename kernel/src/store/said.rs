//! How a change writes a fact in the log: see [`Tx::say`].

use super::Tx;
use crate::events::{self, Event, Source};
use crate::{Declared, Error, EventId, Participant};
use rusqlite::Connection;

impl Tx<'_> {
    /// Appends one of this module's facts, as its part declared it
    /// ([`Declared`](crate::Declared)): the one road a part outside the
    /// kernel writes one by. Subscribers hear it after commit.
    pub fn say(
        &mut self,
        fact: impl Declared,
        subject: Option<&str>,
        author: Participant,
    ) -> Result<&Event, Error> {
        let (module, at, source) = (self.module, self.now, self.source.clone());
        let event = said(&self.kernel(), fact, module, subject, author, at, source)?;
        self.emitted.push(event);
        Ok(self.emitted.last().expect("just pushed"))
    }
}

/// Appends `fact` to the log `sql` holds, as `module`'s, at `at`: the one
/// place a declared fact becomes a row. [`Tx::say`] writes by it, and the
/// hand-over where a move's file lands, outside a change.
pub(crate) fn said(
    sql: &Connection,
    fact: impl Declared,
    module: &str,
    subject: Option<&str>,
    author: Participant,
    at: i64,
    source: Source,
) -> Result<Event, Error> {
    let (kind, version, payload) = fact.declared()?;
    let mut event = Event {
        seq: 0,
        id: EventId::new(),
        module: module.to_owned(),
        kind,
        version,
        subject: subject.map(str::to_owned),
        author,
        at,
        payload,
        source: Some(source),
    };
    events::append(sql, &mut event)?;
    Ok(event)
}
