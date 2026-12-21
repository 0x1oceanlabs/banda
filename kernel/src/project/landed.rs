//! How a Project's data that came from elsewhere takes the place of what is
//! here: once its store opened, and it is on the disk.

use super::{Aside, opened_store, settled};
use crate::Error;
use crate::module::Module;
use std::path::{Path, PathBuf};
use std::sync::Arc;

impl Aside {
    /// This, for data that came from elsewhere and is to replace what is
    /// here, once its store opened here ([`opened_store`]), and it and its
    /// Project's `folder` are on the disk.
    pub(crate) fn landed(
        self,
        folder: &Path,
        modules: &[Arc<dyn Module>],
        back_from: Option<&str>,
    ) -> Result<Aside, Error> {
        drop(opened_store(&self.0, modules, back_from)?);
        settled::whole(folder)?;
        self.on_disk()
    }

    /// This, once all it holds is on the disk. Apart from
    /// [`Aside::place_whole`], so a landing waits for it before it asks
    /// that the older copy may go, not between that and its going.
    pub(crate) fn on_disk(self) -> Result<Aside, Error> {
        settled::whole(&self.0)?;
        Ok(self)
    }

    /// [`Aside::place`], and waits till its new name is on the disk, before
    /// what it replaces goes.
    pub(crate) fn place_whole(self) -> Result<PathBuf, Error> {
        let place = self.place()?;
        settled::name(&place);
        Ok(place)
    }
}
