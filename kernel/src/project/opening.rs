//! Opening and closing a Project: bringing its store up (`opened_store`),
//! logging slow opens (#3528), and closing its store, lock and removed data
//! on drop.

use super::{DATABASE, Project};
use crate::module::Module;
use crate::store::Store;
use crate::tables::Tables;
use crate::{Error, ProjectId};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// The store in a Project's `data`, with the tables of `modules`, first
/// brought back from the version `back_from`, if one is taken back.
pub(super) fn opened_store(
    data: &Path,
    modules: &[Arc<dyn Module>],
    back_from: Option<&str>,
) -> Result<Store, Error> {
    let tables: Vec<_> = modules.iter().map(|m| Tables::of(&**m)).collect();
    let path = data.join(DATABASE);
    if let Some(from) = back_from {
        crate::store::back(&path, &tables, from)?;
    }
    Store::open(&path, &tables)
}

impl Project {
    /// Its data, now at `data`, is deleted once the last holder lets go
    /// of the Project: its turns and terminals have stopped.
    pub(crate) fn delete_when_closed(&self, data: PathBuf, hold: Option<Arc<()>>) {
        *self.removed.lock().unwrap() = Some((data, hold));
    }

    /// Whether it was removed, and is deleted as it closes.
    pub(crate) fn removed(&self) -> bool {
        self.removed.lock().unwrap().is_some()
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        // Wake the worker so it sees the Project is gone and ends.
        self.store.outbox_signal().notify_one();
        let (lock, removed) = (self.lock.take(), self.removed.get_mut().unwrap().take());
        self.store.close(move || {
            drop(lock);
            let Some((data, hold)) = removed else { return };
            let delete = move || {
                let _hold = hold;
                if let Err(error) = crate::host::remove_all(&data) {
                    let data = data.display();
                    tracing::warn!(%data, %error, "a removed Project's data was not deleted");
                }
            };
            match tokio::runtime::Handle::try_current() {
                Ok(runtime) => drop(runtime.spawn_blocking(delete)),
                Err(_) => delete(),
            }
        });
    }
}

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
