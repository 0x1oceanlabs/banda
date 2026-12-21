//! Find git's metadata without starting a process or parsing the config.

use std::path::{Path, PathBuf};

/// The lock file git takes on the index as it changes it, for the
/// repository `dir` is in, or on `index` when one is named
/// (`GIT_INDEX_FILE`, from `dir`): `index.lock` beside it. None when `dir`
/// is in no repository.
pub fn index_lock(dir: &Path, index: Option<&Path>) -> Option<PathBuf> {
    let index = match index {
        Some(index) => dir.join(index),
        None => {
            let dot = dir
                .ancestors()
                .map(|folder| folder.join(".git"))
                .find(|dot| dot.exists())?;
            local_dir(dot)?.join("index")
        }
    };
    let mut lock = index.into_os_string();
    lock.push(".lock");
    Some(lock.into())
}

/// The metadata of the repository rooted at `top` alone: this worktree's
/// and the common directory. Reading the pointers directly works even
/// while a broken config prevents git itself from starting.
pub fn repository_dirs(top: &Path) -> Option<(PathBuf, PathBuf)> {
    let local = local_dir(top.join(".git"))?;
    let common = points_to(&local.join("commondir"), "").unwrap_or_else(|| local.clone());
    Some((local, common))
}

/// A submodule or linked worktree has a file in place of its .git directory.
fn local_dir(dot: PathBuf) -> Option<PathBuf> {
    if dot.is_dir() {
        Some(dot)
    } else {
        points_to(&dot, "gitdir:")
    }
}

/// Git path files are small, regular files. A relative path is from the
/// directory of the file that names it.
fn points_to(file: &Path, prefix: &str) -> Option<PathBuf> {
    let meta = file.metadata().ok()?;
    if !meta.is_file() || meta.len() > 1024 * 1024 {
        return None;
    }
    let text = std::fs::read_to_string(file).ok()?;
    let named = text.lines().next()?.strip_prefix(prefix)?.trim();
    let dir = file.parent()?;
    (!named.is_empty()).then(|| dir.join(named))
}
