//! Whether the Person trusts a Project (ADR 0083, decision 5), and with it
//! whether its Agents read the instructions it came with (ADR 0165,
//! decision 5).

use super::{Own, SCRATCH_TRUSTED, free, say_trust};
use crate::kernel::{Entry, Kernel, ProjectSummary, no_project};
use crate::project::Manifest;
use crate::{ProjectId, Refusal};
use serde::Deserialize;
use ts_rs::TS;

#[derive(Deserialize, TS, schemars::JsonSchema)]
pub(super) struct TrustProject {
    project: ProjectId,
    trusted: bool,
    /// The instructions it came with (`instructions_wait`) as the Person was
    /// shown them: trusting it, they let its Agents read them. Left out, or
    /// not those that wait, they wait on.
    #[serde(default)]
    #[ts(optional)]
    instructions: Option<String>,
}

impl Kernel {
    /// Changes whether the Person trusts a Project. It waits for a Project
    /// being added or located, as `update` does, so its manifest has one
    /// writer at a time.
    pub(super) async fn trust(
        &self,
        _: Own<'_>,
        trust: TrustProject,
    ) -> Result<ProjectSummary, Refusal> {
        let _adding = self.adding.lock().await;
        let shown = trust.instructions.as_deref().filter(|_| trust.trusted);
        let summary = (self.trusting(trust.project, trust.trusted, shown)).await?;
        Ok(self.lettered(summary).await)
    }

    /// Sets whether the Person trusts `project`, missing or open, and tells
    /// its modules when it changed, so what runs under the old trust goes.
    /// Its Agents' next sessions read the words it came with, where they are
    /// those `shown` to them. Who calls holds `adding`.
    pub(super) async fn trusting(
        &self,
        project: ProjectId,
        trusted: bool,
        shown: Option<&str>,
    ) -> Result<ProjectSummary, Refusal> {
        let untrusted = !trusted;
        let mut projects = self.projects.write().await;
        let entry = projects.get_mut(&project).ok_or_else(no_project)?;
        if untrusted && entry.scratch() {
            return Err(Refusal::invalid(SCRATCH_TRUSTED));
        }
        let said = |manifest: &mut Manifest| {
            say_trust(manifest, trusted);
            manifest.use_words(shown);
        };
        let (summary, changed) = match entry {
            Entry::Open(open) => {
                let changed = open.trust_said() != trusted || open.trusted() != trusted;
                let summary = open.change(said)?;
                (summary, changed.then(|| open.clone()))
            }
            Entry::Closed { data, manifest, .. } => {
                let _held = free(data)?;
                manifest.change_in(data, said)?;
                (entry.summary(), None)
            }
        };
        drop(projects);
        if let Some(project) = changed {
            for module in project.modules().iter() {
                module.trust_changed(project.module(module.name())).await;
            }
        }
        Ok(summary)
    }
}
