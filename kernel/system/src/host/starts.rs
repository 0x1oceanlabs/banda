//! One start of a program at a time, on macOS (#5351).
//!
//! macOS makes a pipe in one call and marks it close-on-exec in a second:
//! it has no `pipe2`. A program another thread starts between the two takes
//! a copy of the pipe's writing end, and who reads that pipe to its end
//! waits for that program too: a run that ended reads as one that goes on.
//! Rust's std makes a program's pipes as it starts it, so no two starts at
//! once is enough. Linux makes the pipe in one call, and on Windows std
//! holds such a lock itself.

use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

/// Runs `start`, which starts a program or opens what one is started on,
/// while no other `start` runs. The wait for the program stays outside:
/// `starting(|| command.spawn())?.wait_with_output()`. Tokio's `output()`
/// and `status()` start it as they are called, so
/// `starting(|| command.output()).await` holds no other start up either.
/// Never one in another, which would wait for itself.
///
/// A start holds the others up for a fraction of a millisecond as a rule,
/// and for 18 ms at most when macOS had never run the program (a Node just
/// fetched, GitHub's macOS 15 runners, 2026-12-24). One that hangs, as in a
/// folder of a share that went away, loses the lock to the next in line.
pub fn starting<T>(start: impl FnOnce() -> T) -> T {
    static ONE: Lock = Lock::new(AT_MOST);
    let _held = cfg!(target_os = "macos").then(|| ONE.take());
    start()
}

/// How long a start may hold the lock, some ten times the longest seen
/// ([`starting`]). Then the next takes it, and goes beside the one that
/// hangs: a copied pipe is rare, and an engine whose threads all wait for a
/// start answers nothing.
const AT_MOST: Duration = Duration::from_millis(250);

/// A lock that one who holds it for `at_most` loses to the next in line.
struct Lock {
    /// Since when it is held; none while it is free.
    since: Mutex<Option<Instant>>,
    let_go: Condvar,
    at_most: Duration,
}

/// The lock, held since then, and free again once this is let go of. No
/// other holds it since the same time: it is lost only `at_most` later.
struct Held<'a>(&'a Lock, Instant);

impl Lock {
    const fn new(at_most: Duration) -> Lock {
        Lock {
            since: Mutex::new(None),
            let_go: Condvar::new(),
            at_most,
        }
    }

    fn since(&self) -> MutexGuard<'_, Option<Instant>> {
        self.since.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Takes it once it is free, or from who holds it for `at_most`:
    /// however long the line is, only one that hangs loses it.
    fn take(&self) -> Held<'_> {
        let mut held = self.since();
        while let Some(since) = *held {
            let left = self.at_most.saturating_sub(since.elapsed());
            if left.is_zero() {
                break;
            }
            (held, _) =
                (self.let_go.wait_timeout(held, left)).unwrap_or_else(PoisonError::into_inner);
        }
        let now = Instant::now();
        let hangs = held.replace(now).is_some();
        drop(held);
        if hangs {
            tracing::warn!("a program's start hangs: another starts beside it");
        }
        Held(self, now)
    }
}

impl Drop for Held<'_> {
    fn drop(&mut self) {
        let mut held = self.0.since();
        // One that lost it frees it from no other.
        if *held == Some(self.1) {
            *held = None;
            self.0.let_go.notify_one();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The line is longer than one may hold the lock, and none hangs.
    #[test]
    fn no_two_hold_the_lock_however_long_the_line() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        let lock = Lock::new(Duration::from_secs(2));
        let now = AtomicUsize::new(0);
        std::thread::scope(|scope| {
            for _ in 0..12 {
                scope.spawn(|| {
                    let held = lock.take();
                    assert_eq!(now.fetch_add(1, Ordering::SeqCst), 0);
                    std::thread::sleep(Duration::from_millis(200));
                    now.fetch_sub(1, Ordering::SeqCst);
                    drop(held);
                });
            }
        });
    }

    #[test]
    fn a_start_that_hangs_loses_the_lock_to_the_next() {
        let at_most = Duration::from_millis(50);
        let lock = Lock::new(at_most);
        let from = Instant::now();
        let hangs = lock.take();
        let next = lock.take();
        assert!(from.elapsed() >= at_most, "it waits its time");
        // The one that hung goes on at last, while the next still starts.
        drop(hangs);
        assert!(lock.since().is_some(), "it frees it from no other");
        drop(next);
        assert!(lock.since().is_none());
    }

    /// Tokio starts the program as `output()` and `status()` are called,
    /// before what they return is first polled (tokio 1.55.0, read in
    /// `process/mod.rs`): only so does [`starting`] hold its start. One that
    /// started it later would do so with no lock held.
    #[cfg(unix)]
    #[tokio::test]
    async fn tokio_starts_a_program_before_it_is_waited_for() {
        /// `sh` that makes the file `named`.
        fn making(named: &std::path::Path) -> tokio::process::Command {
            let mut command = tokio::process::Command::new("sh");
            command.args(["-c", ": > \"$0\""]).arg(named);
            command
        }
        let folder = tempfile::tempdir().unwrap();
        let (output, status) = (folder.path().join("output"), folder.path().join("status"));
        let (mut first, mut second) = (making(&output), making(&status));
        let unpolled = (starting(|| first.output()), starting(|| second.status()));
        let from = Instant::now();
        while !(output.exists() && status.exists()) {
            assert!(
                from.elapsed() < Duration::from_secs(10),
                "tokio starts the program only once waited for: `starting` holds no start of \
                 its `output()` and `status()` any more"
            );
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(unpolled.0.await.unwrap().status.success());
        assert!(unpolled.1.await.unwrap().success());
    }
}
