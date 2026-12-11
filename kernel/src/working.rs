//! How many Turns run on this host now, in every Project: each running
//! Turn holds one [`AtWork`] while it runs, and the engine keeps its
//! machine awake while the count is above nothing (ADR 0097, decision 1).
//! It names no module: the agents module holds it, and the engine reads
//! it.
//!
//! While the engine drains before a restart, no new Turn starts
//! ([`Working::drain`]): those that run end, and what would start waits
//! in its Task's queue (ADR 0086, decision 6). Each that drains holds its
//! own [`Drains`], the update and a stop alike, and it drains while any
//! is held; the agents module reads it.

use std::sync::Arc;
use tokio::sync::watch;

/// The count of what is at work, and whether new work waits. A clone
/// counts the same.
#[derive(Clone, Debug)]
pub struct Working {
    count: Arc<watch::Sender<usize>>,
    drains: Arc<watch::Sender<usize>>,
}

impl Working {
    /// A count of nothing at work, with nothing draining.
    pub fn new() -> Working {
        Working {
            count: Arc::new(watch::Sender::new(0)),
            drains: Arc::new(watch::Sender::new(0)),
        }
    }

    /// One more at work, until the returned guard drops.
    pub fn hold(&self) -> AtWork {
        self.count.send_modify(|count| *count += 1);
        AtWork(self.count.clone())
    }

    /// How many are at work now, kept current.
    pub fn count(&self) -> watch::Receiver<usize> {
        self.count.subscribe()
    }

    /// New work waits until the returned guard drops, and every other.
    pub fn drain(&self) -> Drains {
        self.drains.send_modify(|count| *count += 1);
        Drains(self.drains.clone())
    }

    /// Once no drain holds new work: at once where none does.
    pub async fn undrained(&self) {
        let mut drains = self.drains.subscribe();
        // `self` keeps the sender: it never closes while this waits.
        let _ = drains.wait_for(|count| *count == 0).await;
    }

    /// How many drains hold new work now, kept current.
    pub fn drains(&self) -> watch::Receiver<usize> {
        self.drains.subscribe()
    }

    /// Whether new work waits now.
    pub fn draining(&self) -> bool {
        *self.drains.borrow() > 0
    }
}

impl Default for Working {
    fn default() -> Working {
        Working::new()
    }
}

/// A drain, held until it drops.
#[derive(Debug)]
pub struct Drains(Arc<watch::Sender<usize>>);

impl Drop for Drains {
    fn drop(&mut self) {
        self.0.send_modify(|count| *count = count.saturating_sub(1));
    }
}

/// One at work, counted until it drops.
#[derive(Debug)]
pub struct AtWork(Arc<watch::Sender<usize>>);

impl Drop for AtWork {
    fn drop(&mut self) {
        self.0.send_modify(|count| *count = count.saturating_sub(1));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_guard_counts_until_it_drops() {
        let working = Working::new();
        let mut count = working.count();
        assert_eq!(*count.borrow_and_update(), 0);

        let first = working.hold();
        let second = working.clone().hold();
        assert!(count.has_changed().unwrap());
        assert_eq!(*count.borrow_and_update(), 2, "a clone counts the same");

        drop(first);
        assert_eq!(*count.borrow_and_update(), 1);
        drop(second);
        assert_eq!(*count.borrow_and_update(), 0);
    }

    #[test]
    fn new_work_waits_while_any_drain_is_held() {
        let working = Working::new();
        let other = working.clone();
        assert!(!other.draining());
        let update = working.drain();
        let stop = other.drain();
        assert!(other.draining(), "a clone sees it");
        assert_eq!(*other.drains().borrow(), 2, "each drain counts");
        drop(update);
        assert!(working.draining(), "the stop's holds still");
        drop(stop);
        assert!(!working.draining());
    }

    #[test]
    fn a_count_read_later_sees_what_holds_now() {
        let working = Working::new();
        let held = working.hold();
        assert_eq!(*working.count().borrow(), 1, "read after it was taken");
        drop(held);
        assert_eq!(*working.count().borrow(), 0);
    }
}
