//! What holds a Thread while a move or a delete works on it.

use super::Live;
use crate::model::ThreadId;
use banda_kernel::Refusal;
use std::collections::hash_map::Entry;

/// What holds a Thread a while ([`Live::hold`]): its move to another
/// Project, or its delete (ADR 0098, decision 14).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hold {
    Moving,
    Deleting,
}

impl Hold {
    /// The refusal of what finds a Thread held so.
    pub fn refused(self) -> Refusal {
        Refusal::conflict(match self {
            Hold::Moving => "This Task is moving to another Project now.",
            Hold::Deleting => "This Task is being deleted now.",
        })
    }
}

/// A Thread held ([`Live::hold`]), let go as this is.
pub struct Holding<'a> {
    live: &'a Live,
    thread: ThreadId,
}

impl Drop for Holding<'_> {
    fn drop(&mut self) {
        self.live.holds.lock().unwrap().remove(&self.thread);
        self.live.changed.notify_waiters();
    }
}

impl Live {
    /// Holds `thread` for `why`, until what this answers is let go; or,
    /// while something holds it already, says what. So two moves of one
    /// Thread, as from two windows, never cross, and neither takes back the
    /// copy the other made; and a Thread is never deleted as it moves,
    /// which would leave its copy in the other Project, nor moves as it is
    /// deleted.
    pub fn hold(&self, thread: ThreadId, why: Hold) -> Result<Holding<'_>, Hold> {
        match self.holds.lock().unwrap().entry(thread) {
            Entry::Occupied(held) => Err(*held.get()),
            Entry::Vacant(free) => {
                free.insert(why);
                Ok(Holding { live: self, thread })
            }
        }
    }

    /// Returns once nothing holds `thread` ([`Live::hold`]).
    pub async fn free(&self, thread: ThreadId) {
        loop {
            // Listening before it looks, as `until` does.
            let changed = self.changed.notified();
            if !self.holds.lock().unwrap().contains_key(&thread) {
                return;
            }
            changed.await;
        }
    }
}
