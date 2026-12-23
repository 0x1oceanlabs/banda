//! What a Project's modules keep of it outside its data, as its file is
//! made (ADR 0184, decision 2): each copies it into a folder of the
//! backup's own, as an effect of the kernel's own word, [`PACKS`]
//! (#4467).

use crate::outbox::{Effect, Outcome};
use crate::project::Project;
use crate::{Error, Refusal};
use futures::FutureExt;
use std::panic::AssertUnwindSafe;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// The kind of the effect that says to a module that its Project's file is
/// being made ([`Module::run`](crate::Module::run)): no module queued it,
/// and no outbox keeps it.
const PACKS: &str = "project.packs";

/// The folder in `own`, a backup's own, that holds what the modules of
/// `project` keep of it outside its data, each at its place in it.
pub(super) async fn of_modules(project: &Arc<Project>, own: &Path) -> Result<PathBuf, Refusal> {
    let into = own.join("elsewhere");
    banda_system::kernel::folder_made(&into).map_err(Error::from)?;
    for module in project.modules().iter() {
        let effect = Effect {
            id: 0,
            kind: PACKS.to_owned(),
            key: PACKS.to_owned(),
            payload: serde_json::json!({ "into": into }),
            attempts: 0,
        };
        // One that panics refuses the file, for a Project that was leaving
        // to be taken back.
        let run = AssertUnwindSafe(module.run(project.module(module.name()), effect));
        let ran = run.catch_unwind().await.unwrap_or_else(|_| {
            tracing::error!(module = module.name(), "it panicked as the file was made");
            Outcome::Retry("The engine broke off while it made the Project's file.".to_owned())
        });
        // One that keeps nothing elsewhere runs no such effect.
        if let Outcome::Retry(why) = ran {
            return Err(Refusal::conflict(why));
        }
    }
    Ok(into)
}
