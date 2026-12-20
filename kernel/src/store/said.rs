//! How a change writes a fact in the log: see [`Tx::say`].

use super::Tx;
use crate::events::{self, Event};
use crate::{Error, EventId, Participant};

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
        let (kind, version, payload) = fact.declared()?;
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
