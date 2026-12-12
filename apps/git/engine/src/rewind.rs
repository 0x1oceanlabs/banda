//! A Copy's files put back as they were when a turn of its Task began
//! (ADR 0153): from the turn's checkpoint "before", the work tree alone.
//! `HEAD`, the branch and the Person's index are not touched, and neither
//! is what a checkpoint does not hold: the files git ignores, and those a
//! filter driver cleans.

use crate::checkpoint::{self, LISTENER, When};
use crate::repo::Repo;
use crate::run::{LONG, Opts, Pool};
use banda_kernel::{ModuleProject, Refusal};
use std::path::{Path, PathBuf};

/// What a file's change since the checkpoint asks of the rewind.
#[derive(Debug, PartialEq)]
enum Back {
    /// It was made since: it goes.
    Remove,
    /// It was changed or removed since: it is written as it was.
    Write,
}

/// What differs now from a turn's checkpoint "before".
enum Since {
    /// Banda kept no checkpoint of the turn's start.
    NoCheckpoint,
    /// The work tree has more new files than a checkpoint takes in.
    TooMany,
    Files(Files),
}

/// The checkpoint, the work tree now, and each file that differs.
struct Files {
    before: String,
    now: checkpoint::Now,
    files: Vec<(Back, Vec<u8>)>,
}

const NO_CHECKPOINT: &str = "Banda kept no checkpoint of the files before this message.";
const TOO_MANY: &str = "This copy has too many new files for its files to go back: remove some, or have git ignore them.";

/// The repository of the Copy the call is in, for a rewind of `thread`'s
/// files: refused outside a Copy, and for a Thread that did not start in
/// that Copy.
pub async fn copy_of(project: &ModuleProject, thread: &str) -> Result<Repo, Refusal> {
    let Some(copy) = project.copy() else {
        return Err(Refusal::invalid(
            "Only a Task in a copy of its own has its files put back.",
        ));
    };
    let agents = project.hears(LISTENER)?.module;
    let started = checkpoint::started_in(project, agents, thread).await?;
    if started.as_deref() != Some(copy.name.as_str()) {
        return Err(Refusal::invalid("This Task does not work in this copy."));
    }
    Repo::open(project).await
}

/// Refuses while a turn runs in the Copy the call is in, of its Thread
/// or of a fork that works there too: its files go back only once every
/// one stopped (ADR 0153, decision 4).
pub async fn stopped(project: &ModuleProject) -> Result<(), Refusal> {
    let Some(copy) = project.copy() else {
        return Ok(());
    };
    let agents = project.hears(LISTENER)?.module;
    if checkpoint::runs_in(project, agents, &copy.name).await? {
        return Err(Refusal::conflict(
            "A Task is working in this copy: stop it before its files go back.",
        ));
    }
    Ok(())
}

/// How many files differ from how they were as `turn` of `thread` began;
/// none when Banda kept no checkpoint of it. Refused when the work tree
/// has more new files than a checkpoint takes in.
pub async fn differ(repo: &Repo, thread: &str, turn: &str) -> Result<Option<u32>, Refusal> {
    match since(repo, thread, turn).await? {
        Since::Files(Files { files, .. }) => {
            Ok(Some(u32::try_from(files.len()).unwrap_or(u32::MAX)))
        }
        Since::NoCheckpoint => Ok(None),
        Since::TooMany => Err(Refusal::conflict(TOO_MANY)),
    }
}

/// Makes the work tree what the checkpoint of `turn`'s start holds: each
/// file changed or removed since is written as it was, then each made
/// since goes. Refused when a file made since could not be removed: what
/// was written stays, and it may be asked again.
pub async fn rewind(repo: &Repo, thread: &str, turn: &str) -> Result<(), Refusal> {
    let Files { before, now, files } = found(since(repo, thread, turn).await?)?;
    let mut written = Vec::new();
    for (_, path) in files.iter().filter(|(back, _)| *back == Back::Write) {
        written.extend_from_slice(path);
        written.push(0);
    }
    if !written.is_empty() {
        // Through the index of the engine's own, so the Person's is not
        // written; and for as long as an act may take, as a checkout's.
        let opts = |stdin| Opts {
            index: Some(&now.index),
            stdin,
            time: Some(LONG),
            pool: Pool::Long,
            ..Opts::default()
        };
        repo.run(["read-tree", before.as_str()], opts(None)).await?;
        let checkout = ["checkout-index", "--force", "-z", "--stdin"];
        repo.run(checkout, opts(Some(written))).await?;
    }
    drop(now);
    // What was made since is read again now: the rules of what git
    // ignores are as the checkpoint has them, so a file ignored then, and
    // so in no checkpoint, is not taken for one made since.
    let Files { files, .. } = found(since(repo, thread, turn).await?)?;
    let stayed = (files.iter())
        .filter(|(back, _)| *back == Back::Remove)
        .filter(|(_, path)| !remove(&repo.top, path))
        .count();
    if stayed > 0 {
        return Err(Refusal::conflict(format!(
            "{stayed} of the files made since could not be removed. The rest went back."
        )));
    }
    Ok(())
}

/// What a rewind works on, or why there is none.
fn found(since: Since) -> Result<Files, Refusal> {
    match since {
        Since::Files(files) => Ok(files),
        Since::NoCheckpoint => Err(Refusal::not_found(NO_CHECKPOINT)),
        Since::TooMany => Err(Refusal::conflict(TOO_MANY)),
    }
}

/// What differs now from the checkpoint of `turn`'s start, but for the
/// files a filter driver cleans, which no checkpoint holds as they are.
async fn since(repo: &Repo, thread: &str, turn: &str) -> Result<Since, Refusal> {
    let reference = checkpoint::reference(thread, turn, When::Before)?;
    let Some(before) = checkpoint::find(repo, &reference).await? else {
        return Ok(Since::NoCheckpoint);
    };
    let Some(now) = checkpoint::now(repo).await? else {
        return Ok(Since::TooMany);
    };
    let diff = [
        "diff-tree",
        "-r",
        "--no-renames",
        "--name-status",
        "-z",
        before.as_str(),
        now.tree.as_str(),
    ];
    let said = repo.run(diff, Opts::default()).await?;
    if said.truncated {
        return Ok(Since::TooMany);
    }
    let files = changed(&said.stdout);
    let names: Vec<u8> = (files.iter())
        .flat_map(|(_, path)| path.iter().copied().chain([0]))
        .collect();
    let opts = Opts {
        index: Some(&now.index),
        ..Opts::default()
    };
    let Some(cleaned) = checkpoint::cleaned(repo, opts, names).await? else {
        return Ok(Since::TooMany);
    };
    let files = (files.into_iter())
        .filter(|(_, path)| !cleaned.contains(path) && !now.filtered.contains(path))
        .collect();
    Ok(Since::Files(Files { before, now, files }))
}

/// Each file `diff-tree --name-status -z` names, from the checkpoint to
/// now, as `<status> NUL <path> NUL`, with what puts it back.
fn changed(said: &[u8]) -> Vec<(Back, Vec<u8>)> {
    let fields: Vec<&[u8]> = said.split(|b| *b == 0).collect();
    let (files, _) = fields.as_chunks::<2>();
    (files.iter())
        .map(|[status, path]| {
            let back = match status.first() {
                Some(b'A') => Back::Remove,
                _ => Back::Write,
            };
            (back, path.to_vec())
        })
        .collect()
}

/// The file git names `path`, in `top`; none on Windows for a name that
/// is no UTF-8, which no file there has.
pub(crate) fn named(top: &Path, path: &[u8]) -> Option<PathBuf> {
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt;
        Some(top.join(std::ffi::OsStr::from_bytes(path)))
    }
    #[cfg(not(unix))]
    {
        std::str::from_utf8(path).ok().map(|path| top.join(path))
    }
}

/// Takes what `path` names out of the work tree of `top`, a file, a link
/// or a repository cloned there, and each folder it leaves empty, as git
/// does; whether it is gone. One that is gone already is.
fn remove(top: &Path, path: &[u8]) -> bool {
    let Some(file) = named(top, path) else {
        return false;
    };
    let folder = std::fs::symlink_metadata(&file).is_ok_and(|about| about.is_dir());
    let removed = match folder {
        true => std::fs::remove_dir_all(&file),
        false => std::fs::remove_file(&file),
    };
    if let Err(error) = removed
        && error.kind() != std::io::ErrorKind::NotFound
    {
        tracing::warn!(%error, "a file made since the checkpoint stays");
        return false;
    }
    let mut folder = file.parent();
    while let Some(empty) = folder.filter(|folder| *folder != top) {
        if std::fs::remove_dir(empty).is_err() {
            break;
        }
        folder = empty.parent();
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_made_since_goes_and_any_other_is_written_as_it_was() {
        let said = b"A\0new.txt\0M\0a b.txt\0D\0gone/deep.txt\0T\0link\0";
        assert_eq!(
            changed(said),
            [
                (Back::Remove, b"new.txt".to_vec()),
                (Back::Write, b"a b.txt".to_vec()),
                (Back::Write, b"gone/deep.txt".to_vec()),
                (Back::Write, b"link".to_vec()),
            ]
        );
        assert!(changed(b"").is_empty());
    }

    #[test]
    fn a_file_removed_takes_the_folders_it_leaves_empty() {
        let root = tempfile::tempdir().unwrap();
        let top = root.path();
        std::fs::create_dir_all(top.join("a/b")).unwrap();
        std::fs::write(top.join("a/b/new.txt"), "x").unwrap();
        std::fs::write(top.join("a/kept.txt"), "x").unwrap();
        assert!(remove(top, b"a/b/new.txt"));
        assert!(!top.join("a/b").exists());
        assert!(top.join("a/kept.txt").exists());
        // One gone already, and the last file of the top, leave the top.
        assert!(remove(top, b"a/b/new.txt"));
        std::fs::write(top.join("only.txt"), "x").unwrap();
        assert!(remove(top, b"only.txt"));
        assert!(top.exists());
    }
}
