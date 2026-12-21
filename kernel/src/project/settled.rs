//! That a power cut takes nothing of what came whole: waits till a
//! folder's files, and then its name, are on the disk. On Windows it waits
//! for nothing yet: there a file that is read-only, as git's own objects
//! are, cannot be waited for (#4847).

use std::io;
use std::path::Path;

/// Waits till all that `folder` holds is on the disk: on Linux by one call
/// for its whole file system, however many files it has, and on a Mac file
/// by file, and the name of each folder it is in, as one may be new.
pub(super) fn whole(folder: &Path) -> io::Result<()> {
    #[cfg(target_os = "linux")]
    rustix::fs::syncfs(std::fs::File::open(folder)?)?;
    #[cfg(target_os = "macos")]
    {
        each(folder)?;
        for above in folder.ancestors().skip(1) {
            passed(handed(above))?;
        }
        // Then the disk writes what it held back of them all; a network's
        // may know no such wait.
        if let Err(error) = std::fs::File::open(folder)?.sync_all() {
            tracing::warn!(at = %folder.display(), %error, "may not be on the disk yet");
        }
    }
    #[cfg(windows)]
    let _ = folder;
    Ok(())
}

/// Hands each file under `folder`, and each folder, to the disk. One gone
/// meanwhile, or that opens to no one, is passed over.
#[cfg(target_os = "macos")]
fn each(folder: &Path) -> io::Result<()> {
    let all = || {
        for entry in std::fs::read_dir(folder)? {
            let entry = entry?;
            let kind = entry.file_type()?;
            if kind.is_dir() {
                each(&entry.path())?;
            } else if kind.is_file() {
                passed(handed(&entry.path()))?;
            }
        }
        handed(folder)
    };
    passed(all())
}

/// Hands what `path` names to the disk.
#[cfg(target_os = "macos")]
fn handed(path: &Path) -> io::Result<()> {
    Ok(rustix::fs::fsync(std::fs::File::open(path)?)?)
}

/// `done`, where what was to be handed is there and may be opened.
#[cfg(target_os = "macos")]
fn passed(done: io::Result<()>) -> io::Result<()> {
    use io::ErrorKind::{InvalidInput, NotFound, PermissionDenied, Unsupported};
    match done {
        Err(error)
            if matches!(
                error.kind(),
                NotFound | PermissionDenied | Unsupported | InvalidInput
            ) =>
        {
            Ok(())
        }
        done => done,
    }
}

/// Waits till the name `path` has now is on the disk. It is in place
/// whatever this finds, so it fails nothing.
pub(super) fn name(path: &Path) {
    #[cfg(unix)]
    if let Some(parent) = path.parent()
        && let Err(error) = std::fs::File::open(parent).and_then(|parent| parent.sync_all())
    {
        tracing::warn!(at = %path.display(), %error, "a new name may not be on the disk yet");
    }
    #[cfg(windows)]
    let _ = path;
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_folder_is_waited_for_whole_and_one_not_there_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("in/it");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("file"), "text").unwrap();
        super::whole(dir.path()).unwrap();
        super::name(&folder);
        #[cfg(unix)]
        super::whole(&dir.path().join("none")).unwrap_err();
    }
}
