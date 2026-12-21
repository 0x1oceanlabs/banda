//! What a Project discovers in its folder when it opens or is refreshed.

use super::Project;
use crate::sign::{self, Kept, Picked};
use crate::{Error, ProjectSummary};
use std::path::PathBuf;

impl Project {
    /// Discover a source beside the sign. Do not hold the Project (and
    /// its store lock) open while querying the adapter at boot.
    pub(crate) async fn find_source(project: &std::sync::Weak<Self>) {
        let Some((adapter, folder)) = project
            .upgrade()
            .and_then(|p| Some((p.copier().ok()?.clone(), p.folder())))
        else {
            return;
        };
        let source = adapter.source(&folder).await;
        if let Some(open) = project.upgrade() {
            let mut manifest = open.manifest.lock().unwrap();
            if manifest.folder == folder {
                manifest.source = source;
            }
        }
    }

    /// Looks in its folder for its sign's picture again (ADR 0070, decision
    /// 2), and keeps what it finds, or lets go of what it found before.
    pub(crate) fn find_sign(&self) -> Result<ProjectSummary, Error> {
        match self.sign_wanted() {
            Some((folder, name)) => self.keep_sign(sign::find(&folder, &name)),
            None => Ok(self.summary()),
        }
    }

    /// Where to look for its sign's picture, and for which name; none when
    /// it is not looked for: a picture the Person picked stays, and No
    /// Project's has none.
    pub(crate) fn sign_wanted(&self) -> Option<(PathBuf, String)> {
        let manifest = self.manifest.lock().unwrap();
        let picked = matches!(manifest.sign, Some(Picked::Picture { .. }));
        (!manifest.scratch && !picked).then(|| (manifest.folder.clone(), manifest.name.clone()))
    }

    /// Keeps `found` as its sign's picture, or lets go of the one found
    /// before; nothing is written when it is the same.
    pub(crate) fn keep_sign(&self, found: Option<sign::Found>) -> Result<ProjectSummary, Error> {
        let before = self.manifest.lock().unwrap().picture.clone();
        let same = |found: &sign::Found| {
            before.as_ref().is_some_and(|kept| {
                kept.found.as_deref() == Some(&found.path)
                    && kept.version == sign::version(&found.bytes)
            })
        };
        let kept = match found {
            Some(found) if same(&found) => return Ok(self.summary()),
            Some(found) => Some(sign::keep(
                &self.data,
                found.kind,
                &found.bytes,
                Some(found.path),
            )?),
            None if before.as_ref().is_none_or(|kept| kept.found.is_none()) => {
                return Ok(self.summary());
            }
            None => {
                sign::forget(&self.data);
                None
            }
        };
        self.change(|manifest| manifest.picture = kept)
    }

    /// The picture its sign keeps, found or picked.
    pub(crate) fn picture(&self) -> Option<Kept> {
        self.manifest.lock().unwrap().picture.clone()
    }
}
