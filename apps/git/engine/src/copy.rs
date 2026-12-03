//! A Copy of a repository's folder, as git makes one (ADR 0145): a
//! worktree on a branch of its own, in a folder outside the repository.
//! Three things, which whoever keeps a Project's Copies asks for: make
//! one, say what removing one would lose, and remove it.
//!
//! Making and removing are acts, run as the Person's own git in the
//! Project's environment: a checkout runs their hooks and filters, as
//! LFS's. Reading what would be lost is Banda's own bookkeeping.

use crate::repo::Repo;
use crate::run::{Failure, Opts, Reason};
use banda_kernel::{Environment, Refusal};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// A Copy as it was made.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Made {
    pub folder: PathBuf,
    /// Its branch, new with it.
    pub branch: String,
    /// The commit it was made from.
    pub base: String,
    /// What that commit was the tip of, as `origin/main`; none when it was
    /// the repository's `HEAD`.
    pub from: Option<String>,
}

/// What removing a Copy would lose: work that is nowhere else.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Lost {
    /// Files changed or new, and not committed. Ignored files do not
    /// count: a build's output is no one's work.
    pub changed: usize,
    /// Commits that are on no other branch and no remote.
    pub commits: usize,
}

impl Lost {
    /// Whether nothing would be lost.
    pub fn nothing(self) -> bool {
        self == Lost::default()
    }
}

impl Repo {
    /// Makes a Copy in `folder`, which is not there yet, on a new `branch`:
    /// from the tip of the default branch as its primary remote has it
    /// here, else from `HEAD`. It fetches nothing: the watch keeps the
    /// remote's branches current. A repository with no commit has nothing
    /// to copy.
    pub async fn copy(&self, folder: &Path, branch: &str) -> Result<Made, Failure> {
        let remote = self.primary_remote().await?;
        let default = self.default_branch(remote.as_deref(), None).await?;
        let tip = default.and_then(|default| default.tip);
        // The remote's copy of it, when there is one; a branch only here
        // is what `HEAD` is on, or behind it.
        let from = tip.filter(|tip| tip.full.starts_with("refs/remotes/"));
        let start = match &from {
            Some(tip) => tip.full.clone(),
            None => "HEAD".to_owned(),
        };
        let commit = format!("{start}^{{commit}}");
        let base = (self
            .verified(["rev-parse", "--verify", "--quiet", &commit])
            .await?)
            .ok_or(Failure(Reason::BadRef))?;
        let added = [
            "worktree".as_ref(),
            "add".as_ref(),
            "--no-track".as_ref(),
            "-b".as_ref(),
            branch.as_ref(),
            folder.as_os_str(),
            base.as_ref(),
        ];
        self.run(added, self.asked()).await?;
        Ok(Made {
            folder: folder.to_owned(),
            branch: branch.to_owned(),
            base,
            from: from.map(|tip| tip.name),
        })
    }

    /// Removes the Copy in `folder` and, when no commit is only on it, its
    /// `branch`; with `all`, the branch whatever is on it. Whoever asks
    /// has read [`lost`] first: what is in the folder goes.
    pub async fn remove_copy(&self, folder: &Path, branch: &str, all: bool) -> Result<(), Failure> {
        let only_here = match all {
            true => 0,
            false => unshared(folder, branch).await?,
        };
        let removed = [
            "worktree".as_ref(),
            "remove".as_ref(),
            "--force".as_ref(),
            folder.as_os_str(),
        ];
        self.run(removed, self.asked()).await?;
        let there = !branch.is_empty() && self.branches().await?.iter().any(|one| one == branch);
        if only_here == 0 && there {
            self.run(["branch", "-D", "--", branch], self.asked())
                .await?;
        }
        Ok(())
    }
}

/// git as what makes a Project's Copies (ADR 0145, decision 8): the
/// kernel's [`Copier`](banda_kernel::Copier), which the engine gives it.
pub struct Worktrees;

/// Why a folder that is no repository's top has no Copy.
const NO_GIT: &str = "This Project's folder is no git repository: a Copy needs git here, for now.";

/// The repository `of`, a Project's folder, is the top of.
async fn top_at(of: &Path, environment: Arc<dyn Environment>) -> Result<Repo, Refusal> {
    let repo = (Repo::in_folder(of, environment).await?).ok_or_else(|| Refusal::invalid(NO_GIT))?;
    // A worktree is of the whole repository: a Project that is a folder
    // inside one would get more than its own.
    let same = |a: &Path, b: &Path| match (dunce::canonicalize(a), dunce::canonicalize(b)) {
        (Ok(a), Ok(b)) => a == b,
        _ => a == b,
    };
    if !same(&repo.top, of) {
        return Err(Refusal::invalid(
            "This Project's folder is inside a git repository, not its top: \
             a Copy is of a whole repository, for now.",
        ));
    }
    Ok(repo)
}

#[async_trait::async_trait]
impl banda_kernel::Copier for Worktrees {
    async fn make(
        &self,
        of: &Path,
        environment: Arc<dyn Environment>,
        folder: &Path,
        name: &str,
    ) -> Result<banda_kernel::Made, Refusal> {
        let repo = top_at(of, environment).await?;
        if repo.head().await?.is_none() {
            return Err(Refusal::invalid(
                "This repository has no commit yet: there is nothing to copy.",
            ));
        }
        let made = repo.copy(folder, &format!("banda/{name}")).await?;
        Ok(banda_kernel::Made {
            branch: Some(made.branch),
            base: Some(made.base),
            from: made.from,
        })
    }

    async fn lost(
        &self,
        copy: &banda_kernel::ProjectCopy,
        environment: Arc<dyn Environment>,
    ) -> Result<banda_kernel::Lost, Refusal> {
        let lost = lost(&copy.folder, environment).await?;
        let count = |n: usize| u32::try_from(n).unwrap_or(u32::MAX);
        Ok(banda_kernel::Lost {
            changed: count(lost.changed),
            commits: count(lost.commits),
        })
    }

    async fn remove(
        &self,
        of: &Path,
        environment: Arc<dyn Environment>,
        copy: &banda_kernel::ProjectCopy,
        all: bool,
    ) -> Result<(), Refusal> {
        let repo = top_at(of, environment.clone()).await?;
        // The branch it is on now: whoever worked in it may have renamed
        // the one it was made with.
        let now = match Repo::in_folder(&copy.folder, environment).await? {
            Some(there) => there.branch().await?,
            None => None,
        };
        let branch = now.or_else(|| copy.branch.clone()).unwrap_or_default();
        Ok(repo.remove_copy(&copy.folder, &branch, all).await?)
    }
}

/// What removing the Copy in `folder` would lose; `environment` is its
/// Project's. A folder that is gone, or no repository's any more, loses
/// nothing.
pub async fn lost(folder: &Path, environment: Arc<dyn Environment>) -> Result<Lost, Failure> {
    if !folder.is_dir() {
        return Ok(Lost::default());
    }
    let Some(copy) = Repo::in_folder(folder, environment).await? else {
        return Ok(Lost::default());
    };
    let changed = copy.porcelain().await?.files.len();
    let commits = match copy.branch().await? {
        Some(branch) => unshared(folder, &branch).await?,
        // Detached: what no branch and no remote has.
        None => unshared(folder, "").await?,
    };
    Ok(Lost { changed, commits })
}

/// How many commits of the `HEAD` in `folder` are on no branch but
/// `branch` and on no remote.
async fn unshared(folder: &Path, branch: &str) -> Result<usize, Failure> {
    let exclude = format!("--exclude={branch}");
    let mut args = vec!["rev-list", "--count", "HEAD", "--not"];
    if !branch.is_empty() {
        args.push(&exclude);
    }
    args.extend(["--branches", "--remotes"]);
    let ran = crate::run::git(folder, args, Opts::default()).await?;
    // No commit yet, or no `HEAD` to read: nothing is only here.
    if !ran.success {
        return Ok(0);
    }
    Ok(ran.text().trim().parse().unwrap_or(0))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Command;

    fn git(folder: &Path, args: &[&str]) -> String {
        let ran = Command::new("git")
            .args(["-c", "user.name=T", "-c", "user.email=t@example.com"])
            .args(args)
            .current_dir(folder)
            .env_remove("GIT_DIR")
            .env_remove("GIT_INDEX_FILE")
            .env_remove("GIT_WORK_TREE")
            .output()
            .unwrap();
        assert!(ran.status.success(), "git {args:?}: {ran:?}");
        String::from_utf8(ran.stdout).unwrap().trim().to_owned()
    }

    /// A repository with one commit on `main`, and a folder beside it for
    /// its Copies.
    fn world() -> (tempfile::TempDir, PathBuf, PathBuf) {
        let root = tempfile::tempdir().unwrap();
        let top = dunce::canonicalize(root.path()).unwrap();
        let (repo, copies) = (top.join("repo"), top.join("copies"));
        std::fs::create_dir_all(&repo).unwrap();
        git(&repo, &["init", "--quiet", "--initial-branch=main"]);
        std::fs::write(repo.join("a.txt"), "one\n").unwrap();
        git(&repo, &["add", "."]);
        git(&repo, &["commit", "--quiet", "-m", "one"]);
        (root, repo, copies)
    }

    fn local() -> Arc<dyn Environment> {
        Arc::new(banda_environments::Local)
    }

    #[tokio::test]
    async fn a_copy_is_a_folder_of_its_own_on_a_new_branch_from_head() {
        let (_root, repo, copies) = world();
        let head = git(&repo, &["rev-parse", "HEAD"]);
        let folder = copies.join("quiet-3f2a");
        let made = Repo::at(repo.clone())
            .copy(&folder, "banda/quiet-3f2a")
            .await
            .unwrap();
        assert_eq!(made.base, head);
        assert_eq!(made.from, None, "no remote: from HEAD");
        assert_eq!(
            std::fs::read_to_string(folder.join("a.txt")).unwrap(),
            "one\n"
        );
        assert_eq!(
            git(&folder, &["branch", "--show-current"]),
            "banda/quiet-3f2a"
        );
        // The repository's own folder stays as it was.
        assert_eq!(git(&repo, &["branch", "--show-current"]), "main");
        assert!(lost(&folder, local()).await.unwrap().nothing());
    }

    #[tokio::test]
    async fn a_copy_starts_from_the_remotes_default_branch_as_it_is_here() {
        let (_root, repo, copies) = world();
        let first = git(&repo, &["rev-parse", "HEAD"]);
        git(&repo, &["update-ref", "refs/remotes/origin/main", &first]);
        git(
            &repo,
            &["remote", "add", "origin", "https://example.com/r.git"],
        );
        // The folder moved on, on another branch.
        git(&repo, &["switch", "--quiet", "-c", "topic"]);
        std::fs::write(repo.join("b.txt"), "two\n").unwrap();
        git(&repo, &["add", "."]);
        git(&repo, &["commit", "--quiet", "-m", "two"]);
        let folder = copies.join("c");
        let made = Repo::at(repo).copy(&folder, "banda/c").await.unwrap();
        assert_eq!(made.base, first);
        assert_eq!(made.from.as_deref(), Some("origin/main"));
        assert!(!folder.join("b.txt").exists());
    }

    #[tokio::test]
    async fn what_removing_a_copy_would_lose_is_its_changes_and_its_own_commits() {
        let (_root, repo, copies) = world();
        let folder = copies.join("c");
        Repo::at(repo.clone())
            .copy(&folder, "banda/c")
            .await
            .unwrap();
        std::fs::write(folder.join("new.txt"), "new\n").unwrap();
        std::fs::write(folder.join("a.txt"), "changed\n").unwrap();
        let now = lost(&folder, local()).await.unwrap();
        assert_eq!(
            now,
            Lost {
                changed: 2,
                commits: 0
            }
        );

        git(&folder, &["add", "."]);
        git(&folder, &["commit", "--quiet", "-m", "work"]);
        let now = lost(&folder, local()).await.unwrap();
        assert_eq!(
            now,
            Lost {
                changed: 0,
                commits: 1
            }
        );

        // On another branch too, it is no longer only here.
        git(&repo, &["branch", "kept", "banda/c"]);
        assert!(lost(&folder, local()).await.unwrap().nothing());
        // A folder that is gone loses nothing.
        assert!(lost(&copies.join("none"), local()).await.unwrap().nothing());
    }

    #[tokio::test]
    async fn removing_a_copy_takes_its_folder_and_keeps_a_branch_with_commits_of_its_own() {
        let (_root, repo, copies) = world();
        let at = Repo::at(repo.clone());
        // Clean: the folder and the branch go.
        let clean = copies.join("clean");
        at.copy(&clean, "banda/clean").await.unwrap();
        at.remove_copy(&clean, "banda/clean", false).await.unwrap();
        assert!(!clean.exists());
        assert_eq!(git(&repo, &["branch", "--list", "banda/clean"]), "");

        // With a commit of its own: the folder goes, the branch stays.
        let worked = copies.join("worked");
        at.copy(&worked, "banda/worked").await.unwrap();
        std::fs::write(worked.join("w.txt"), "w\n").unwrap();
        git(&worked, &["add", "."]);
        git(&worked, &["commit", "--quiet", "-m", "work"]);
        std::fs::write(worked.join("left.txt"), "uncommitted\n").unwrap();
        at.remove_copy(&worked, "banda/worked", false)
            .await
            .unwrap();
        assert!(!worked.exists());
        assert_ne!(git(&repo, &["branch", "--list", "banda/worked"]), "");

        // All of it, as the Person said: the branch too.
        let all = copies.join("all");
        at.copy(&all, "banda/all").await.unwrap();
        std::fs::write(all.join("w.txt"), "w\n").unwrap();
        git(&all, &["add", "."]);
        git(&all, &["commit", "--quiet", "-m", "work"]);
        at.remove_copy(&all, "banda/all", true).await.unwrap();
        assert!(!all.exists());
        assert_eq!(git(&repo, &["branch", "--list", "banda/all"]), "");
    }
}
