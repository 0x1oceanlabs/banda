//! The Projects that are here and closed: each opens by itself once it can.

use crate::kernel::{Entry, Kernel};
use std::sync::Arc;
use std::time::Duration;

/// How often a missing Project's folder is looked for again.
const LOOK_AGAIN: Duration = Duration::from_secs(2);

/// The looks between two tries of a Project that did not open: a whole open.
const TRY_AGAIN: u32 = 15;

impl Kernel {
    /// Looks again, every [`LOOK_AGAIN`], for the folder of each closed
    /// Project, and opens the Project as `locate`
    /// does once its folder is back where it was: a disk that is
    /// unlocked or mounted after the engine starts, as at a login. One
    /// that did not open is tried again every [`TRY_AGAIN`] looks (#2820).
    /// While none is closed it waits till a Project is listed, as one that
    /// landed and did not open; it stops as the kernel closes.
    pub(crate) fn find_missing(self: &Arc<Self>) {
        let mut listed = self.opened.subscribe();
        let kernel = Arc::downgrade(self);
        tokio::spawn(async move {
            let mut looked = 0u32;
            loop {
                looked += 1;
                tokio::time::sleep(LOOK_AGAIN).await;
                let Some(kernel) = kernel.upgrade() else {
                    return;
                };
                let closed: Vec<_> = (kernel.projects.read().await.values())
                    .filter_map(|entry| match entry {
                        Entry::Closed { manifest, why, .. } => {
                            Some((manifest.id, manifest.folder.clone(), why.is_some()))
                        }
                        Entry::Open(_) => None,
                    })
                    .collect();
                if closed.is_empty() {
                    drop(kernel);
                    if listed.changed().await.is_err() {
                        return;
                    }
                    // Looked for as after a start.
                    looked = 0;
                    continue;
                }
                for (id, folder, failed) in closed {
                    if !folder.is_dir() || (failed && looked % TRY_AGAIN != 1) {
                        continue;
                    }
                    let _adding = kernel.adding.lock().await;
                    kernel.note().await;
                    // Located or removed meanwhile, it has nothing left to open.
                    if let Ok(found) = kernel.open_missing(id, &folder).await {
                        tracing::info!(folder = %folder.display(), "a Project's folder is back");
                        let _ = kernel.find_sign_now(found).await;
                    }
                    kernel.tell_found().await;
                }
            }
        });
    }
}
