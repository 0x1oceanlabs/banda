//! The folders a Project had before its folder moved (#5466): "Make a
//! Project" moves the folder of a Task in No Project, and Locate finds one
//! that was moved. A Pane and a reply's link keep whole paths, so
//! `files.locate` looks for one that is not there in the folder now. No
//! other call reads an old path: what writes or deletes is asked by the
//! path as it is.

use crate::locate::relative;
use crate::shown;
use banda_kernel::{ModuleProject, ProjectId};
use banda_system::host::{self, on_this_machine};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// Its table.
pub const MIGRATION: &str = "CREATE TABLE files_folders (path TEXT PRIMARY KEY)";

/// Each Project open here, with the folders it was seen in, now's too.
#[derive(Default)]
pub struct Formerly(Mutex<HashMap<ProjectId, Vec<PathBuf>>>);

impl Formerly {
    /// Keeps the folder `project` is in, if it is new: as it opens, and as
    /// a call comes, since a move opens no Project again. One that cannot
    /// be written, as on a full disk, refuses no call: the next tries again.
    pub async fn seen(&self, project: &ModuleProject) {
        let folder = project.folder();
        let known = || Some(self.0.lock().unwrap().get(&project.id())?.contains(&folder));
        // A Copy's folder is not the Project's.
        if project.copy().is_some() || known() == Some(true) {
            return;
        }
        let now = shown(&folder);
        let written = (project.write(move |tx| {
            let sql = tx.sql();
            sql.execute(
                "INSERT OR IGNORE INTO files_folders (path) VALUES (?1)",
                [&now],
            )?;
            let mut query = sql.prepare("SELECT path FROM files_folders")?;
            let folders = query.query_map([], |row| Ok(PathBuf::from(row.get::<_, String>(0)?)))?;
            Ok(folders.collect::<Result<Vec<_>, _>>()?)
        }))
        .await;
        match written {
            Ok(folders) => _ = self.0.lock().unwrap().insert(project.id(), folders),
            Err(error) => tracing::warn!(%error, "a Project's folder was not kept"),
        }
    }

    /// Lets go of a Project that is removed.
    pub fn closing(&self, project: ProjectId) {
        self.0.lock().unwrap().remove(&project);
    }

    /// The folders `project` was seen in; none in a Copy, whose folder
    /// never was the Project's.
    pub fn of(&self, project: &ModuleProject) -> Vec<PathBuf> {
        match project.copy() {
            Some(_) => Vec::new(),
            None => (self.0.lock().unwrap().get(&project.id()).cloned()).unwrap_or_default(),
        }
    }
}

/// Where the whole `path`, with no `..` in it, may be in `folder`, when it
/// was in folders a Project `had` that are there no more: a place for each,
/// where one held another. None for one in `folder` as it is.
pub fn moved(had: &[PathBuf], folder: &Path, path: &Path) -> Vec<PathBuf> {
    if host::within(path, folder) {
        return Vec::new();
    }
    let gone = |was: &Path| on_this_machine(was) && !was.exists();
    (had.iter())
        .filter(|was| host::within(path, was) && gone(was))
        .map(|was| folder.join(relative(was, path)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_moves_with_each_folder_it_was_in_that_is_gone() {
        let root = tempfile::tempdir().unwrap();
        let at = |path: &str| root.path().join(path);
        let now = |had: &[&str], folder: &str, path: &str| {
            let had: Vec<PathBuf> = had.iter().map(|had| at(had)).collect();
            moved(&had, &at(folder), &at(path))
        };
        // Of two gone, one in the other, it may be named from either.
        assert_eq!(
            now(&["w", "w/app"], "z", "w/app/src/a.md"),
            [at("z/app/src/a.md"), at("z/src/a.md")]
        );
        assert_eq!(now(&["w", "w/app"], "z", "w/b.md"), [at("z/b.md")]);
        assert_eq!(now(&["w"], "z", "w"), [at("z")]);
        // In none of them; in the folder now, which is read as it is, one
        // the Project had in it too.
        let none: [PathBuf; 0] = [];
        assert_eq!(now(&["w"], "z", "work/a.md"), none);
        assert_eq!(now(&["z"], "z", "z/a.md"), none);
        assert_eq!(now(&["w/app"], "w", "w/app/a.md"), none);
        // In one there again.
        std::fs::create_dir(at("w")).unwrap();
        assert_eq!(now(&["w"], "z", "w/a.md"), none);
    }
}
