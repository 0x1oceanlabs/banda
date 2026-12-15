//! How long a Project takes to open, said in the engine's log where it
//! takes long (#3528): times and its id alone, so a log that is quiet
//! stays so.

use crate::ProjectId;
use std::time::{Duration, Instant};

/// How long a Project may take to open, its steps and what the last boot
/// left picked up, before the engine's log says how long each part took.
const SLOW_OPEN: Duration = Duration::from_secs(2);
/// How often the engine's log says a Project still opens, while it does:
/// an open that hangs, or that a stop cuts short, says so too.
const STILL_OPENS: Duration = Duration::from_secs(30);

/// The times of one open, from its start. While it lives, the engine's
/// log says every [`STILL_OPENS`] that the Project still opens.
pub(super) struct Opening {
    project: ProjectId,
    began: Instant,
    still: tokio::task::JoinHandle<()>,
    /// Its store's open with the tables' steps.
    pub(super) stepped: Duration,
    /// The outbox's recovery.
    pub(super) recovered: Duration,
    /// Every module's `opened`.
    pub(super) opened: Duration,
}

impl Opening {
    pub(super) fn begin(project: ProjectId) -> Opening {
        let began = Instant::now();
        let still = tokio::spawn(async move {
            loop {
                tokio::time::sleep(STILL_OPENS).await;
                let total_ms = ms(began.elapsed());
                tracing::info!(%project, total_ms, "a Project still opens");
            }
        });
        Opening {
            project,
            began,
            still,
            stepped: Duration::ZERO,
            recovered: Duration::ZERO,
            opened: Duration::ZERO,
        }
    }

    pub(super) fn since(&self) -> Duration {
        self.began.elapsed()
    }

    /// Says each part's time in the log, where the whole took longer than
    /// [`SLOW_OPEN`], whether the Project opened or not. A part it did not
    /// reach says 0.
    pub(super) fn ended(self, opened: bool) {
        let took = self.since();
        if took > SLOW_OPEN {
            tracing::info!(
                project = %self.project, total_ms = ms(took), steps_ms = ms(self.stepped),
                recovery_ms = ms(self.recovered), modules_ms = ms(self.opened),
                opened, "a Project took long to open"
            );
        }
    }
}

impl Drop for Opening {
    fn drop(&mut self) {
        self.still.abort();
    }
}

/// `time` in whole milliseconds, as the log says it.
fn ms(time: Duration) -> u64 {
    u64::try_from(time.as_millis()).unwrap_or(u64::MAX)
}
