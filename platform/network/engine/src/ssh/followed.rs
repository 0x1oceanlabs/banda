//! `hosts.toml` as this engine last read it, told as it changes.

use super::Listed;
use crate::Paired;
use banda_kernel::WeakModuleProject;
use std::collections::HashSet;
use std::path::Path;
use std::time::Duration;
use tokio::time::timeout;

impl Paired {
    /// The rows of `hosts.toml`, the first of each name, which decides as
    /// in `Row::among`; or those last told while it does not read, or has
    /// none: an editor may empty it first. Who hears them is told where
    /// they changed. None before it is said where the file is.
    pub(crate) fn rows_read(&self) -> Vec<Listed> {
        self.reads(false);
        self.0.rows.borrow().clone().unwrap_or_default()
    }

    /// Reads the file once it settled, or as whoever wrote it asks: no rows
    /// in it are none.
    pub(crate) fn rows_settled(&self) {
        self.reads(true);
    }

    /// Reads and tells as one, so a slower reader tells no older rows after.
    fn reads(&self, settled: bool) {
        let Some(here) = self.0.here.get() else {
            return;
        };
        self.0.rows.send_if_modified(|told| {
            let now = first_of_each(&here.config);
            let now = now.filter(|rows| settled || !rows.is_empty());
            if now.is_none() && told.is_some() {
                return false;
            }
            let now = Some(now.unwrap_or_default());
            let changed = *told != now;
            *told = now;
            changed
        });
    }
}

/// The first row of each name; none where the file does not read.
fn first_of_each(config: &Path) -> Option<Vec<Listed>> {
    let mut rows = super::rows(config).ok()?;
    let mut names = HashSet::new();
    rows.retain(|row| names.insert(row.name.clone()));
    Some(rows)
}

/// How long the file is let settle before no rows in it are believed.
pub(crate) const SETTLE: Duration = Duration::from_millis(300);

/// How often it is read with no change heard: the system may give no watch,
/// and hears none of a file a link leads to, nor of a folder put in place
/// of the one watched.
const UNHEARD: Duration = Duration::from_secs(30);

/// Reads `hosts.toml` again as it changes, from when this machine's own ssh
/// is lent, which says where it is.
pub(crate) async fn follow(paired: Paired, machine: WeakModuleProject) {
    let _ = (paired.0.rows.subscribe()).wait_for(Option::is_some).await;
    let Some(here) = paired.0.here.get() else {
        return;
    };
    // Resolved, as the system names what changed by the real path.
    let config = dunce::canonicalize(&here.config).unwrap_or_else(|_| here.config.clone());
    let watching = machine.upgrade().map(|machine| machine.watch([config]));
    let mut watch = (watching.and_then(Result::ok)).filter(|watch| !watch.watched().is_empty());
    if watch.is_none() {
        tracing::warn!(
            every = ?UNHEARD,
            "the system gave no watch of the config folder: hosts.toml is read now and then"
        );
    }
    while machine.upgrade().is_some() {
        // First what changed before the watch began.
        paired.rows_settled();
        let Some(watch) = &mut watch else {
            tokio::time::sleep(UNHEARD).await;
            continue;
        };
        if let Ok(None) = timeout(UNHEARD, watch.next()).await {
            return;
        }
        while let Ok(Some(_)) = timeout(SETTLE, watch.next()).await {}
    }
}
