//! The one connection the dialler keeps on a line, and who holds it: the
//! streams on it, and the [`Lease`]s of the roads held there (#3275).

use super::{AGAIN, Connection};
use std::sync::{Arc, Weak};
use tokio::sync::Mutex;

/// A line's place for its connection. `dialling` is held while one is
/// made, so a line makes one at a time; what is kept is under a lock of
/// its own, never held across a wait, so it can be let go of at any time.
#[derive(Default)]
pub(super) struct Slot {
    pub(super) dialling: Mutex<()>,
    connections: std::sync::Mutex<Connections>,
}

impl Slot {
    pub(super) fn now(&self) -> std::sync::MutexGuard<'_, Connections> {
        self.connections.lock().unwrap()
    }
}

#[derive(Default)]
pub(super) struct Connections {
    /// Each stream takes another reference under the lock, from
    /// opening until the pipe drops. Only an idle one can be replaced.
    pub(super) kept: Option<Arc<Connection>>,
    /// A relay that only lists the device can carry an invitation
    /// when the ordinary port is refused. Only those streams hold it.
    pub(super) invited: Weak<Connection>,
    /// The last one made for a road that ended before it was: the streams
    /// that waited for it alone hold it.
    pub(super) loose: Weak<Connection>,
    /// How many [`Lease`]s of the line there are, and how many times the
    /// last of them went.
    leases: usize,
    pub(super) let_go: u64,
}

/// `one`, unless it closed.
fn open(one: Option<Arc<Connection>>) -> Option<Arc<Connection>> {
    one.filter(|one| one.close_reason().is_none())
}

impl Connections {
    fn live(&self) -> Option<Arc<Connection>> {
        open(self.kept.clone())
    }

    /// The one live for a stream asked as the line was `let_go` of so many
    /// times, kept for it from here on as [`Self::keep`] keeps it.
    pub(super) fn take(&mut self, let_go: u64) -> Option<Arc<Connection>> {
        if let Some(live) = self.live() {
            return Some(live);
        }
        let loose = open(self.loose.upgrade())?;
        self.keep(&loose, let_go);
        Some(loose)
    }

    /// The one live for an invitation's stream, which keeps none: any there
    /// is, as the door may have one place for the key (#3234).
    pub(super) fn for_invitation(&self) -> Option<Arc<Connection>> {
        (self.live())
            .or_else(|| open(self.loose.upgrade()))
            .or_else(|| open(self.invited.upgrade()))
    }

    /// Keeps `one` for the line, unless every road held there ended since
    /// it was asked for.
    pub(super) fn keep(&mut self, one: &Arc<Connection>, let_go: u64) {
        if self.leases == 0 && self.let_go != let_go {
            self.loose = Arc::downgrade(one);
        } else {
            // With a `Weak` left, one idle could not be told ([`Self::close`]).
            self.loose = Weak::new();
            self.kept = Some(one.clone());
        }
    }

    /// Closes the one kept, for `why`, and one its streams alone hold; or,
    /// where `only_idle`, the one kept alone, with no stream on it.
    pub(super) fn close(&mut self, why: &[u8], only_idle: bool) {
        let kept = (self.kept).take_if(|one| !only_idle || Arc::get_mut(one).is_some());
        let loose = self.loose.upgrade().filter(|_| !only_idle);
        for old in kept.into_iter().chain(loose) {
            old.close(AGAIN, why);
        }
    }
}

/// A road held on a line: while there is one, the line's connection is
/// kept for it, unless a dial replaces one that carries nothing, and it
/// closes as the last goes. That is the one kept then, not the one there
/// was as the lease was taken, as a line's connection may be made anew
/// under its road. One still being made then is not kept: the streams that
/// waited for it, a go's or another window's among them, alone hold it
/// ([`Connections::loose`]).
pub(crate) struct Lease(pub(super) Arc<Slot>);

impl Lease {
    pub(super) fn of(slot: Arc<Slot>) -> Self {
        slot.now().leases += 1;
        Self(slot)
    }
}

impl Drop for Lease {
    fn drop(&mut self) {
        let mut connections = self.0.now();
        connections.leases -= 1;
        if connections.leases == 0 {
            connections.let_go += 1;
            if let Some(old) = connections.kept.take() {
                old.close(AGAIN, b"held no more");
            }
        }
    }
}
