//! Project sign discovery, custom sign picking, and `projects.{sign,find_sign}`
//! handlers (ADR 0070).

use super::{OneProject, Own};
use crate::access;
use crate::kernel::{Entry, Kernel, ProjectSummary, no_project};
use crate::project::Project;
use crate::sign::{self, Kept, Picked, SignPick};
use crate::{Error, Refusal};
use std::path::Path;
use std::sync::Arc;

/// What a pick makes of a Project's sign, and the picture it keeps in
/// `data` when it picks one: checked and kept before the manifest names it.
pub(super) fn picked(data: &Path, pick: SignPick) -> Result<(Picked, Option<Kept>), Refusal> {
    let plain = |text: &str, what: &str, most: usize| -> Result<String, Refusal> {
        let text = text.trim();
        match text.chars().count() {
            0 => Err(Refusal::invalid(format!("A sign's {what} is not empty."))),
            n if n > most => Err(Refusal::invalid(format!(
                "A sign's {what} is at most {most} long."
            ))),
            _ => Ok(text.to_owned()),
        }
    };
    Ok(match pick {
        SignPick::Emoji { emoji } => (
            Picked::Emoji {
                emoji: plain(&emoji, "emoji", 8)?,
            },
            None,
        ),
        SignPick::Icon { icon, color } => {
            let icon = plain(&icon, "icon", 40)?;
            if !crate::named::lucide(&icon) {
                return Err(Refusal::invalid(
                    "A sign's icon is a Lucide name, as pen-line.",
                ));
            }
            (Picked::Icon { icon, color }, None)
        }
        SignPick::Letters { letters, color } => {
            let letters = plain(&letters, "letters", 2)?.to_uppercase();
            (Picked::Letters { letters, color }, None)
        }
        SignPick::Picture { picture, kind } => {
            let bytes = sign::decoded(&picture).map_err(Refusal::invalid)?;
            sign::fits(kind, &bytes).map_err(Refusal::invalid)?;
            let kept = sign::keep(data, kind, &bytes, None).map_err(Error::from)?;
            (Picked::Picture { picture: true }, Some(kept))
        }
    })
}

impl Kernel {
    /// `one` as `projects` lists it: its letters told apart from the
    /// others' (ADR 0070, decision 2).
    pub(super) async fn lettered(&self, one: ProjectSummary) -> ProjectSummary {
        let all = self.projects().await;
        all.into_iter().find(|p| p.id == one.id).unwrap_or(one)
    }

    /// Looks for the sign of each open Project, as the engine starts, one
    /// after another, beside everything else (ADR 0070, decision 2). It
    /// holds neither the kernel nor a Project but while it looks, so a
    /// kernel that closes lets go of them at once.
    pub(crate) fn find_signs(self: &Arc<Self>) {
        // Nothing else holds the list as the kernel opens.
        let Ok(projects) = self.projects.try_read() else {
            return;
        };
        let open: Vec<std::sync::Weak<Project>> = (projects.values())
            .filter_map(|entry| match entry {
                Entry::Open(project) => Some(Arc::downgrade(project)),
                Entry::Closed { .. } => None,
            })
            .collect();
        drop(projects);
        let mut sources = self.sources.subscribe();
        let kernel = Arc::downgrade(self);
        tokio::spawn(async move {
            // A sign found here is said as any change is.
            match kernel.upgrade() {
                Some(kernel) => kernel.note().await,
                None => return,
            }
            for project in open {
                let Some(tell) = kernel.upgrade().map(|k| k.sources.clone()) else {
                    return;
                };
                Project::find_source(&project, tell).await;
                let Some((folder, name)) = project.upgrade().and_then(|p| p.sign_wanted()) else {
                    continue;
                };
                let found = tokio::task::spawn_blocking(move || sign::find(&folder, &name)).await;
                let (Ok(found), Some(project)) = (found, project.upgrade()) else {
                    continue;
                };
                if let Err(error) = project.keep_sign(found) {
                    tracing::warn!(%error, "a Project's sign was not kept");
                }
            }
            while let Some(open) = kernel.upgrade() {
                open.tell_found().await;
                drop(open);
                if sources.changed().await.is_err() {
                    break;
                }
            }
        });
    }

    /// Looks for `summary`'s Project's sign now, as one is added or named.
    pub(crate) async fn find_sign_now(
        &self,
        summary: ProjectSummary,
    ) -> Result<ProjectSummary, Refusal> {
        let Some(project) = self.discover_source(summary.id).await else {
            return Ok(self.lettered(summary).await);
        };
        let found = tokio::task::spawn_blocking(move || project.find_sign()).await;
        let summary = found.map_err(|_| Refusal::internal())??;
        Ok(self.lettered(summary).await)
    }

    pub(super) async fn sign(
        &self,
        ask: Own<'_>,
        OneProject { project }: OneProject,
    ) -> Result<Option<String>, Refusal> {
        access::within(ask.only, Some(project))?;
        let entry = self.projects.read().await.get(&project).cloned();
        let entry = entry.ok_or_else(no_project)?;
        Ok((entry.picture()).and_then(|kept| sign::data_url(&entry.data(), &kept)))
    }

    pub(super) async fn find_sign(
        &self,
        ask: Own<'_>,
        OneProject { project }: OneProject,
    ) -> Result<ProjectSummary, Refusal> {
        access::within(ask.only, Some(project))?;
        let summary = self.project(project).await?.summary();
        self.find_sign_now(summary).await
    }
}
