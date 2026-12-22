//! The Projects being removed: what each still has to end, and where its
//! data goes.

use crate::ProjectId;
use crate::kernel::Kernel;
use crate::project::GONE;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Weak};
use std::time::Duration;

/// The Projects being removed, each while a hold of it is left: its modules
/// still close, or its data is still in place. One lands under the same ID
/// only then.
#[derive(Clone, Default)]
pub(crate) struct Going(Arc<std::sync::Mutex<Holds>>);

type Holds = Vec<(ProjectId, Weak<()>)>;

impl Going {
    pub(super) fn holds(&self, project: ProjectId) -> Arc<()> {
        let hold = Arc::new(());
        let mut going = self.0.lock().unwrap();
        going.retain(|(_, hold)| hold.strong_count() > 0);
        going.push((project, Arc::downgrade(&hold)));
        hold
    }

    /// Whether `project`'s removal ended, or none runs: waits a few seconds
    /// for it, on a blocking thread.
    pub(crate) fn ended(&self, project: ProjectId) -> bool {
        let runs = || {
            let going = self.0.lock().unwrap();
            (going.iter()).any(|(id, hold)| *id == project && hold.strong_count() > 0)
        };
        for _ in 0..250 {
            if !runs() {
                return true;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        false
    }
}

impl Kernel {
    /// Moves the removed `project`'s `data` out of the engine's sight;
    /// answers where it is now. In place if it would not move, as on Windows
    /// while a file in it is open: then with a hold, to keep till it is
    /// deleted.
    pub(super) fn put_away(&self, project: ProjectId, data: &Path) -> (PathBuf, Option<Arc<()>>) {
        let gone = self.projects_data.join(format!("{project}{GONE}"));
        match crate::host::rename(data, &gone) {
            Ok(()) => (gone, None),
            Err(error) => {
                let shown = data.display();
                tracing::warn!(data = %shown, %error, "a removed Project's data stayed in place");
                (data.to_owned(), Some(self.going.holds(project)))
            }
        }
    }
}
