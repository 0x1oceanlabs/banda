//! How a change writes a fact in the log: see [`Tx::say`].

use super::Tx;
use crate::events::{self, Event};
use crate::{Error, EventId, Participant};
use serde::Serialize;
use serde_json::Value;

impl Tx<'_> {
    /// Appends one of this module's facts, as its part declared it
    /// ([`Declared`](crate::Declared)): the one road a part outside the
    /// kernel writes one by. Subscribers hear it after commit.
    pub fn say(
        &mut self,
        fact: impl crate::Declared,
        subject: Option<&str>,
        author: Participant,
    ) -> Result<&Event, Error> {
        self.append(fact.declared()?, subject, author)
    }

    /// Appends one of this module's events by its kind's string, as the
    /// kernel's own hand-over writes: no part outside the kernel reaches
    /// it ([`Tx::say`]).
    pub(crate) fn emit(
        &mut self,
        kind: &str,
        version: u32,
        subject: Option<&str>,
        author: Participant,
        payload: &impl Serialize,
    ) -> Result<&Event, Error> {
        let fact = (kind.to_owned(), version, serde_json::to_value(payload)?);
        self.append(fact, subject, author)
    }

    /// Appends the fact of `kind`, `version` and `payload`.
    fn append(
        &mut self,
        (kind, version, payload): (String, u32, Value),
        subject: Option<&str>,
        author: Participant,
    ) -> Result<&Event, Error> {
        let mut event = Event {
            seq: 0,
            id: EventId::new(),
            module: self.module.to_owned(),
            kind,
            version,
            subject: subject.map(str::to_owned),
            author,
            at: self.now,
            payload,
            source: Some(self.source.clone()),
        };
        events::append(&self.kernel(), &mut event)?;
        self.emitted.push(event);
        Ok(self.emitted.last().expect("just pushed"))
    }
}
