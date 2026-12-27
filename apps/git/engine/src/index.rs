//! Indexes of the engine's own, so the Person's is never written: the
//! diff's, which takes the untracked files in as added, and the one a
//! checkpoint is made through.

use crate::repo::{Repo, scratch};
use crate::run::{Failure, Opts, Ran, Reason, git};
use banda_kernel::{Code, Refusal};
use std::collections::HashSet;
use std::path::{Path, PathBuf};

/// The most untracked files a diff takes in; past it, none.
pub const UNTRACKED: usize = 5000;

/// An index of the diff's own, so untracked files show as added without
/// the repository's index being written, as T3 Code does: a copy of it
/// with the untracked files added as intents (`add --intent-to-add`).
pub struct Scratch {
    _folder: Option<tempfile::TempDir>,
    pub index: Option<PathBuf>,
    /// There were more untracked files than [`UNTRACKED`], and none was
    /// taken in.
    pub left_out: bool,
}

impl Scratch {
    pub fn none() -> Scratch {
        Scratch {
            _folder: None,
            index: None,
            left_out: false,
        }
    }

    /// Freeze one selection across the several git commands that read it.
    pub async fn snapshot(repo: &Repo) -> Result<Scratch, Refusal> {
        let (folder, index) = own_index(repo).await?;
        Ok(Scratch {
            _folder: Some(folder),
            index: Some(index),
            left_out: false,
        })
    }

    /// The scratch index with the untracked files; `head` says whether
    /// the repository has a commit yet.
    pub async fn with_untracked(repo: &Repo, head: bool) -> Result<Scratch, Refusal> {
        let Some(untracked) = added(repo, untracked(repo).await?, head).await? else {
            return Ok(Scratch {
                left_out: true,
                ..Scratch::none()
            });
        };
        if untracked.is_empty() {
            return Ok(Scratch::none());
        }
        let scratch = Scratch::snapshot(repo).await?;
        let args = [
            &INDEX[..],
            &["-c", "core.preloadIndex=false", "add", "--intent-to-add"],
        ]
        .concat();
        let paths: Vec<&str> = untracked.iter().map(String::as_str).collect();
        let opts = Opts {
            index: scratch.index.as_deref(),
            ..Opts::default()
        };
        repo.run_on_paths(&args, &paths, opts).await?;
        Ok(scratch)
    }
}

/// The ones of `untracked` a diff of the work tree takes in as added, and
/// the status counts the lines of: none past [`UNTRACKED`]; and not one
/// whose removal is staged, which stays removed. `head` says whether the
/// repository has a commit yet.
pub async fn added(
    repo: &Repo,
    mut untracked: Vec<String>,
    head: bool,
) -> Result<Option<Vec<String>>, Failure> {
    if untracked.len() > UNTRACKED {
        return Ok(None);
    }
    if head && !untracked.is_empty() {
        let removed = repo
            .run(
                [
                    "diff",
                    "--cached",
                    "--name-only",
                    "--diff-filter=D",
                    "-z",
                    "HEAD",
                    "--",
                ],
                Opts::default(),
            )
            .await?;
        let removed = String::from_utf8_lossy(&removed.stdout);
        let removed: HashSet<&str> = removed.split('\0').collect();
        untracked.retain(|path| !removed.contains(path.as_str()));
    }
    Ok(Some(untracked))
}

/// The files git does not track and does not ignore.
pub async fn untracked(repo: &Repo) -> Result<Vec<String>, Failure> {
    let args = ["ls-files", "--others", "--exclude-standard", "-z"];
    let listed = repo.run_read(&args, Opts::default()).await?;
    let listed = String::from_utf8_lossy(&listed.stdout);
    Ok(listed
        .split('\0')
        .filter(|p| !p.is_empty())
        .map(str::to_owned)
        .collect())
}

/// What every index of the engine's own is written with, as T3 Code's:
/// whole.
pub const INDEX: [&str; 4] = [
    "-c",
    "core.splitIndex=false",
    "-c",
    "splitIndex.sharedIndexExpire=never",
];

/// A copy of the repository's index in a folder of its own, whole, which
/// a git given it writes in place of the Person's (`GIT_INDEX_FILE`). The
/// copy keeps what the index knows of each file, so git reads again only
/// those changed. It goes with the folder. A copy that fails says its
/// step, its path and the system's error; a git that fails for no reason
/// the App words, git's stderr whole, and one that did not start, the
/// system's error.
pub async fn own_index(repo: &Repo) -> Result<(tempfile::TempDir, PathBuf), Refusal> {
    let folder = scratch("banda-git-index-")?;
    let index = folder.path().join("index");
    let own = git(
        &repo.top,
        ["rev-parse", "--git-path", "index"],
        Opts::default(),
    )
    .await;
    let own = checked(own, || format!("git rev-parse in {}", repo.top.display()))?;
    let persons = repo.top.join(own.text());
    copy_index(&persons, &index)?;
    if !index.exists() {
        return Ok((folder, index));
    }
    let args = [&INDEX[..], &["update-index", "--no-split-index"]].concat();
    let opts = Opts {
        index: Some(&index),
        ..Opts::default()
    };
    let updated = git(&repo.top, args, opts).await;
    checked(updated, || {
        format!("git update-index on a copy of {}", persons.display())
    })?;
    Ok((folder, index))
}

/// A git of `own_index`'s that ran well, `what` it was in words; or why
/// not: git's stderr whole for no reason the App words, and the system's
/// error for one that did not start, but where there is no Git, which
/// says so.
fn checked(result: Result<Ran, Failure>, what: impl FnOnce() -> String) -> Result<Ran, Refusal> {
    let why = match result {
        Ok(ran) if ran.success => return Ok(ran),
        Ok(failed) => match failed.failure() {
            Failure(Reason::Other) if failed.quiet() => "failed: it said nothing".to_owned(),
            Failure(Reason::Other) => format!("failed: {}", failed.said()),
            failure => return Err(failure.into()),
        },
        Err(Failure(Reason::DidNotStart(error))) => format!("did not start: {error}"),
        Err(failure) => return Err(failure.into()),
    };
    Err(unmade(Code::Conflict, format!("{} {why}", what())))
}

/// Why the engine's own index was not made, `why` in words.
fn unmade(code: Code, why: String) -> Refusal {
    let said = format!("Banda could not make its own copy of this repository's index: {why}");
    Refusal::new(code, said)
}

/// Copies the repository's index to `to`, with its time cut to the second,
/// so git's check for files changed in the same second as the index still
/// holds. No index yet is an empty one, and `to` stays absent.
fn copy_index(from: &Path, to: &Path) -> Result<(), Refusal> {
    let Ok(about) = std::fs::metadata(from) else {
        return Ok(());
    };
    std::fs::copy(from, to).map_err(failed("copying the index to", to))?;
    let time = about
        .modified()
        .map_err(failed("reading the time of", from))?;
    let seconds = time
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| std::time::Duration::from_secs(d.as_secs()))
        .unwrap_or_default();
    let file = std::fs::File::options()
        .write(true)
        .open(to)
        .map_err(failed("opening", to))?;
    file.set_modified(std::time::UNIX_EPOCH + seconds)
        .map_err(failed("setting the time of", to))
}

/// What a step of `copy_index` on `path` that the system refused says.
fn failed<'a>(step: &'static str, path: &'a Path) -> impl FnOnce(std::io::Error) -> Refusal + 'a {
    move |error| {
        let path = path.display();
        tracing::warn!(%error, step, %path, "an index of the engine's own could not be copied");
        unmade(Code::Internal, format!("{step} {path} failed ({error})"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A git that did not start says the system's error in `own_index`'s
    /// refusal, and only the App's own words to any other caller.
    #[test]
    fn a_git_that_did_not_start_says_the_system_s_error_where_it_is_read() {
        let failure = || Failure(Reason::DidNotStart("os error 1455".to_owned()));
        let Err(refused) = checked(Err(failure()), || "git rev-parse in /x".to_owned()) else {
            panic!("it did not start")
        };
        assert!(
            refused
                .message
                .ends_with("git rev-parse in /x did not start: os error 1455"),
            "{}",
            refused.message
        );
        let said = Refusal::from(failure()).message;
        assert_eq!(
            said,
            "Git could not read this; the engine's log names the command."
        );
    }
    /// A real git over a damaged index: its Person's refusal holds git's
    /// words, and the engine's log neither them nor the folder.
    #[cfg(unix)]
    #[tokio::test]
    async fn a_refusal_with_gits_words_is_logged_without_them() {
        let folder = crate::run::tests::with_hook("#!/bin/sh\n");
        std::fs::write(folder.path().join(".git/index"), "made up").unwrap();
        let ran = git(
            folder.path(),
            ["update-index", "--refresh"],
            Opts::default(),
        );
        let ran = ran.await;
        let mut refused = None;
        let said = crate::run::tests::logged(|| {
            let what = || "git update-index on a copy of /made-up".to_owned();
            let refusal = checked(ran, what).err().expect("the index does not read");
            crate::checkpoint::not_kept("turn.started", &refusal);
            refused = Some(refusal.message);
        });
        let refused = refused.unwrap();
        assert!(refused.contains("fatal:"), "{refused}");
        assert!(said.contains("a checkpoint was not kept"), "{said}");
        for words in ["fatal", "/made-up", "index file"] {
            assert!(!said.contains(words), "{words}: {said}");
        }
    }
}
