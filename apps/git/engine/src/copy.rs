//! A Copy of a repository's folder, as git makes one (ADR 0145): a
//! worktree on a branch of its own, in a folder outside the repository.
//! Three things, which whoever keeps a Project's Copies asks for: make
//! one, say what removing one would lose, and remove it.
//!
//! Making and removing are acts, run as the Person's own git in the
//! Project's environment: a checkout runs their hooks and filters, as
//! LFS's. Reading what would be lost is Banda's own bookkeeping.

use crate::repo::{Repo, in_way};
use crate::run::{Failure, NOT_INSTALLED, Opts, Pool, Reason, git};
use banda_kernel::{Environment, Lost, Refusal};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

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

/// The file at a repository's top that names the ignored files a new Copy
/// takes, in `.gitignore`'s syntax.
const INCLUDE: &str = ".worktreeinclude";
/// The most files a new Copy takes by it: it is for an `.env`, not for a
/// folder of dependencies.
const INCLUDED: usize = 1000;
/// The largest file a new Copy takes by it.
const INCLUDED_BYTES: u64 = 16 * 1024 * 1024;
/// How long git may walk the folder for the files it names.
const INCLUDE_WALK: Duration = Duration::from_secs(120);

/// How long the fetch of a new Copy's base may take: past it, the Copy
/// starts from the remote's branch as it is here.
const FETCH: Duration = Duration::from_secs(20);

/// The branch a Copy named `name` is made with (ADR 0145, decision 8).
pub fn branch_of(name: &str) -> String {
    format!("banda/{name}")
}

impl Repo {
    /// Makes a Copy in `folder`, which is not there yet, on a new `branch`:
    /// from the tip of the default branch on its primary remote, fetched
    /// first as the Person's own git fetches, and as it is here when the
    /// remote is out of reach; with no remote, from `HEAD`. Its branch
    /// follows the remote's one. A repository with no commit has nothing to
    /// copy.
    ///
    /// When git fails, nothing of the Copy stays, neither its folder nor
    /// its branch, so the same name can be tried again; but a worktree git
    /// made whole, whose checkout's hook then failed, is a Copy. A branch
    /// in the way of its own is refused before git runs, and stays.
    pub async fn copy(&self, folder: &Path, branch: &str) -> Result<Made, Failure> {
        if let Some(there) = in_way(&self.branches().await?, branch) {
            return Err(Failure(Reason::BranchThere {
                branch: there.to_owned(),
            }));
        }
        let remote = self.primary_remote().await?;
        let default = self.default_branch(remote.as_deref(), None).await?;
        let tip = default.and_then(|default| default.tip);
        // The remote's copy of it, when there is one; a branch only here
        // is what `HEAD` is on, or behind it.
        let from = tip.filter(|tip| tip.full.starts_with("refs/remotes/"));
        // The remote's branch the Copy's follows, as `git worktree add -b`
        // from it sets: what its diffs and its ahead and behind count from.
        let follows = match (&remote, &from) {
            (Some(remote), Some(tip)) => {
                let name = tip.name.strip_prefix(&format!("{remote}/"));
                self.fetch_base(remote, name.unwrap_or(&tip.name)).await;
                // By its whole ref: a branch here named `origin/main` is
                // not it.
                name.map(|_| tip.full.clone())
            }
            _ => None,
        };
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
        if let Err(failed) = self.run(added, self.asked()).await {
            if !self.is_copy_at(folder, &base).await {
                self.take_back(folder, Some(branch)).await;
                return Err(failed);
            }
            tracing::warn!(folder = %folder.display(), "a Copy was made, and its checkout's hook failed");
        }
        if let Some(follows) = follows {
            let set = format!("--set-upstream-to={follows}");
            // Again after a moment, twice: other Copies made at once may
            // hold the repository's config.
            let mut followed = Ok(());
            for wait in [0, 200, 800] {
                tokio::time::sleep(Duration::from_millis(wait)).await;
                let args = ["branch", "--quiet", &set, branch];
                followed = self.run(args, self.asked()).await.map(drop);
                if followed.is_ok() {
                    break;
                }
            }
            if let Err(error) = followed {
                tracing::warn!(?error, "a Copy's branch follows nothing");
            }
        }
        // What git ignores is in no checkout: the files the repository
        // names for a new Copy come from its own folder.
        match self.include(folder).await {
            Ok(0) => {}
            Ok(copied) => tracing::info!(copied, "a Copy took its ignored files"),
            Err(error) => {
                tracing::warn!(?error, "a Copy's ignored files were not all copied");
            }
        }
        Ok(Made {
            folder: folder.to_owned(),
            branch: branch.to_owned(),
            base,
            from: from.map(|tip| tip.name),
        })
    }

    /// Makes the Copy in `folder` again, which is gone, as one removed by
    /// hand, on the branch git last saw checked out there, else `made`
    /// (`BadRef` when neither is here). What was committed comes back. Says
    /// that branch, or none where the folder was put back meanwhile.
    pub async fn copy_again(
        &self,
        folder: &Path,
        made: Option<&str>,
    ) -> Result<Option<String>, Failure> {
        let last = self.checked_out_at(folder).await?;
        let _ = git(&self.top, ["worktree", "prune"], self.asked()).await;
        let branches = self.branches().await?;
        let branch = (last.iter().map(String::as_str).chain(made))
            .find(|one| branches.iter().any(|b| b == one))
            .ok_or(Failure(Reason::BadRef))?;
        // Put back by hand meanwhile: it is the Person's, as it is.
        if folder.exists() {
            return Ok(None);
        }
        let added = [
            "worktree".as_ref(),
            "add".as_ref(),
            folder.as_os_str(),
            branch.as_ref(),
        ];
        if let Err(failed) = self.run(added, self.asked()).await {
            let on = git(folder, ["symbolic-ref", "--quiet", "HEAD"], Opts::default()).await;
            let whole = on.is_ok_and(|ran| {
                ran.success && ran.text().trim() == format!("refs/heads/{branch}")
            });
            if !whole {
                self.take_back(folder, None).await;
                return Err(failed);
            }
            tracing::warn!(folder = %folder.display(), "a Copy was made again, and its checkout's hook failed");
        }
        tracing::warn!(folder = %folder.display(), branch, "a Copy's folder was gone, and was made again");
        if let Err(error) = self.include(folder).await {
            tracing::warn!(
                ?error,
                "a Copy made again did not take all its ignored files"
            );
        }
        Ok(Some(branch.to_owned()))
    }

    /// The branch git last saw checked out in the worktree at `folder`,
    /// whether that folder is there or gone; none for a detached one, or
    /// a folder git keeps no worktree at.
    async fn checked_out_at(&self, folder: &Path) -> Result<Option<String>, Failure> {
        let ran = self
            .run(["worktree", "list", "--porcelain"], Opts::default())
            .await?;
        let text = ran.text();
        let block = text.split("\n\n").find(|block| {
            block
                .lines()
                .next()
                .and_then(|line| line.strip_prefix("worktree "))
                .is_some_and(|at| Path::new(at) == folder)
        });
        Ok(block.and_then(|block| {
            block
                .lines()
                .find_map(|line| line.strip_prefix("branch refs/heads/"))
                .map(str::to_owned)
        }))
    }

    /// Copies into the Copy at `folder` the files `.worktreeinclude` at
    /// the repository's top names (ADR 0145, decision 4): the file Claude
    /// Code, Codex and Conductor read, in `.gitignore`'s syntax. Only a
    /// file that matches it and that git ignores, here and in the Copy, is
    /// copied, as `.env`: a tracked one is in the checkout already, and
    /// one the Copy's own `.gitignore` does not ignore would read as work
    /// there. Nothing in the Copy is written over, a link is passed by and
    /// none is written through, a file over [`INCLUDED_BYTES`] stays, and
    /// at most [`INCLUDED`] files go, the nearest the top first. It
    /// answers how many went; with no such file, none.
    async fn include(&self, folder: &Path) -> Result<usize, Failure> {
        let named = self.top.join(INCLUDE);
        if !named.is_file() {
            return Ok(0);
        }
        // What matches its patterns and is not tracked, each file: a walk
        // of every untracked folder, so it takes its own time.
        let mut from = std::ffi::OsString::from("--exclude-from=");
        from.push(&named);
        let listed = [
            "ls-files".as_ref(),
            "--others".as_ref(),
            "--ignored".as_ref(),
            "-z".as_ref(),
            from.as_os_str(),
        ];
        let walk = Opts {
            time: Some(INCLUDE_WALK),
            pool: Pool::Long,
            ..Opts::default()
        };
        let ran = self.run(listed, walk).await?;
        let mut matched = ran.stdout;
        if ran.truncated {
            // Cut at the cap: the name it was cut in is no file's.
            let whole = matched
                .iter()
                .rposition(|byte| *byte == 0)
                .map_or(0, |at| at + 1);
            matched.truncate(whole);
            tracing::warn!("the files .worktreeinclude names are too many: not all were read");
        }
        if matched.is_empty() {
            return Ok(0);
        }
        // Of those, what git ignores, here and in the Copy.
        let here = ignored(&self.top, matched).await?;
        let both = ignored(folder, here).await?;
        let mut names: Vec<String> = both
            .split(|byte| *byte == 0)
            .filter(|name| !name.is_empty())
            .filter_map(|name| match std::str::from_utf8(name) {
                Ok(name) => Some(name.to_owned()),
                Err(_) => {
                    tracing::warn!(
                        "a file .worktreeinclude names has a name that is no text: left"
                    );
                    None
                }
            })
            .collect();
        // The nearest the top first, so an `.env` there goes before the
        // many that dependencies bring.
        names.sort_by_key(|name| name.matches('/').count());
        if names.len() > INCLUDED {
            tracing::warn!(
                left = names.len() - INCLUDED,
                "a Copy takes {INCLUDED} files at most"
            );
            names.truncate(INCLUDED);
        }
        let (top, folder) = (self.top.clone(), folder.to_owned());
        let copied = tokio::task::spawn_blocking(move || {
            (names.iter())
                .filter(|name| take(&top, &folder, name))
                .count()
        });
        copied.await.map_err(|_| Failure(Reason::Other))
    }

    /// Fetches `branch` from `remote`, as the Person's own git does, for a
    /// moment: what it brings is the remote's branch here. A remote out of
    /// reach, or one that asks what nobody answers, changes nothing.
    async fn fetch_base(&self, remote: &str, branch: &str) {
        if remote.starts_with('-') || branch.starts_with('-') {
            return;
        }
        let opts = Opts {
            time: Some(FETCH),
            ..self.asked()
        };
        let args = ["fetch", "--quiet", "--no-tags", "--", remote, branch];
        if let Ok(ran) = git(&self.top, args, opts).await
            && !ran.success
        {
            tracing::info!(
                remote,
                branch,
                "a Copy's base was not fetched: it starts from what is here"
            );
        }
    }

    /// Whether `folder` is a worktree of this repository at `base`: what
    /// a `worktree add` whose hook failed still made.
    async fn is_copy_at(&self, folder: &Path, base: &str) -> bool {
        if !folder.join(".git").exists() {
            return false;
        }
        let head = git(
            folder,
            ["rev-parse", "--verify", "--quiet", "HEAD^{commit}"],
            Opts::default(),
        )
        .await;
        head.is_ok_and(|ran| ran.success && ran.text() == base)
    }

    /// Takes back what a `worktree add` that failed left: its folder, what
    /// git kept of it, and the branch made for it, when one was.
    pub(crate) async fn take_back(&self, folder: &Path, branch: Option<&str>) {
        let removed = [
            "worktree".as_ref(),
            "remove".as_ref(),
            "--force".as_ref(),
            folder.as_os_str(),
        ];
        let _ = git(&self.top, removed, self.asked()).await;
        if folder.exists() {
            let _ = std::fs::remove_dir_all(folder);
        }
        let _ = git(&self.top, ["worktree", "prune"], self.asked()).await;
        if let Some(branch) = branch {
            let _ = git(&self.top, ["branch", "-D", "--", branch], self.asked()).await;
        }
    }

    /// Removes the Copy in `folder`, and `made`, the branch made with it,
    /// when it is still there and no commit is only on it. Without `all`,
    /// git itself refuses a folder with changes; with `all`, what is in
    /// the folder goes, and `made` whatever is on it. No other branch is
    /// touched: one the Copy was switched or renamed to stays.
    pub async fn remove_copy(
        &self,
        folder: &Path,
        made: Option<&str>,
        all: bool,
    ) -> Result<(), Failure> {
        let made = match made {
            Some(branch) if self.branches().await?.iter().any(|one| one == branch) => Some(branch),
            _ => None,
        };
        let only_there = match (made, all) {
            (Some(branch), false) => unshared(&self.top, &[branch], branch).await?,
            _ => 0,
        };
        let mut removed = vec!["worktree".as_ref(), "remove".as_ref()];
        if all {
            removed.push("--force".as_ref());
        }
        removed.push(folder.as_os_str());
        let ran = self.run(removed, self.asked()).await;
        match ran {
            Ok(_) => {}
            // Its link to the repository broke: with `all`, the folder
            // goes all the same, and git forgets it.
            Err(_) if all => {
                if folder.exists() {
                    std::fs::remove_dir_all(folder).map_err(|_| Failure(Reason::Other))?;
                }
                let _ = git(&self.top, ["worktree", "prune"], self.asked()).await;
            }
            Err(failed) => return Err(failed),
        }
        if let Some(branch) = made
            && only_there == 0
        {
            self.run(["branch", "-D", "--", branch], self.asked())
                .await?;
        }
        Ok(())
    }
}

/// Of `names`, NUL-ended, those git ignores in `folder`, NUL-ended. git
/// answers 1 when none is, which is no failure.
async fn ignored(folder: &Path, names: Vec<u8>) -> Result<Vec<u8>, Failure> {
    if names.is_empty() {
        return Ok(names);
    }
    let opts = Opts {
        stdin: Some(names),
        ..Opts::default()
    };
    let ran = git(folder, ["check-ignore", "-z", "--stdin"], opts).await?;
    match ran.success || ran.stdout.is_empty() && ran.quiet() {
        true => Ok(ran.stdout),
        false => Err(ran.failure()),
    }
}

/// Copies the file `name` of `top` into `folder`, the Copy's, and says
/// whether it went: a plain file, not too large, to a place that is not
/// there yet and that no link on the way leads out of the Copy.
fn take(top: &Path, folder: &Path, name: &str) -> bool {
    let (source, target) = (top.join(name), folder.join(name));
    let Ok(meta) = std::fs::symlink_metadata(&source) else {
        return false;
    };
    if !meta.is_file() || target.symlink_metadata().is_ok() {
        return false;
    }
    if meta.len() > INCLUDED_BYTES {
        tracing::warn!(file = name, "too large for a Copy to take: left");
        return false;
    }
    let Some(parent) = target.parent() else {
        return false;
    };
    let within = || {
        let (parent, folder) = (dunce::canonicalize(parent)?, dunce::canonicalize(folder)?);
        Ok::<_, std::io::Error>(parent.starts_with(folder))
    };
    let made = std::fs::create_dir_all(parent).and_then(|()| within());
    match made {
        Ok(true) => match std::fs::copy(&source, &target) {
            Ok(_) => true,
            Err(error) => {
                tracing::warn!(%error, file = name, "a Copy did not take a file");
                false
            }
        },
        // A link the checkout put on the way leads elsewhere.
        Ok(false) => false,
        Err(error) => {
            tracing::warn!(%error, file = name, "a Copy did not take a file");
            false
        }
    }
}

/// git as what makes a Project's Copies (ADR 0145, decision 8): the
/// kernel's [`Copier`](banda_kernel::Copier), which the engine gives it.
pub struct Worktrees;

/// Why a folder that is no repository's top has no Copy.
const NO_GIT: &str = "This Project's folder is no git repository: a Copy needs git here, for now.";

/// The repository `of`, a Project's folder, is the top of.
pub(crate) async fn top_at(of: &Path, environment: Arc<dyn Environment>) -> Result<Repo, Refusal> {
    // No Git makes no Copy, as no repository does: `invalid` says so
    // before anyone asks for one (#3361).
    let found = Repo::in_folder(of, environment)
        .await
        .map_err(|failure| match failure {
            Failure(Reason::NotInstalled) => Refusal::invalid(NOT_INSTALLED),
            failure => failure.into(),
        });
    let repo = found?.ok_or_else(|| Refusal::invalid(NO_GIT))?;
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

/// The repository `of` is the top of, when it has a commit to copy.
async fn copied(of: &Path, environment: Arc<dyn Environment>) -> Result<Repo, Refusal> {
    let repo = top_at(of, environment).await?;
    if repo.head().await?.is_none() {
        return Err(Refusal::invalid(
            "This repository has no commit yet: there is nothing to copy.",
        ));
    }
    Ok(repo)
}

#[async_trait::async_trait]
impl banda_kernel::Copier for Worktrees {
    async fn source(&self, of: &Path) -> Option<String> {
        // Never inherit a parent repository for a subfolder. This reads
        // only local metadata and contacts no remote.
        if !of.join(".git").exists() {
            return None;
        }
        let ran = git(of, ["remote", "get-url", "origin"], Opts::default())
            .await
            .ok()?;
        if !ran.success {
            return None;
        }
        crate::repo::source_of(&ran.text())
    }

    async fn takes(&self, of: &Path, environment: Arc<dyn Environment>) -> Result<(), Refusal> {
        copied(of, environment).await.map(|_| ())
    }

    async fn make(
        &self,
        of: &Path,
        environment: Arc<dyn Environment>,
        folder: &Path,
        name: &str,
    ) -> Result<banda_kernel::Made, Refusal> {
        let repo = copied(of, environment).await?;
        let made = repo.copy(folder, &branch_of(name)).await?;
        Ok(banda_kernel::Made {
            branch: Some(made.branch),
            base: Some(made.base),
            from: made.from,
        })
    }

    async fn again(
        &self,
        of: &Path,
        environment: Arc<dyn Environment>,
        copy: &banda_kernel::ProjectCopy,
    ) -> Result<(), Refusal> {
        let repo = top_at(of, environment.clone()).await?;
        let made = match repo.copy_again(&copy.folder, copy.branch.as_deref()).await {
            Err(Failure(Reason::BadRef)) => {
                return Err(Refusal::conflict(
                    "Its branch is not in the repository any more: there is nothing to make it again from.",
                ));
            }
            again => again?,
        };
        // What a landing kept of it, where it was not made then (#4897):
        // only in a folder made now, never in one put back by hand.
        let Some(branch) = made else {
            return Ok(());
        };
        let (folder, name) = (&copy.folder, &copy.name);
        let laid = crate::backup::laid_again(&repo, folder, environment, name, &branch);
        if let Err(refused) = laid.await {
            tracing::warn!(copy = name, refused = %refused.message, "its kept work stays on its branch");
        }
        Ok(())
    }

    async fn lost(
        &self,
        copy: &banda_kernel::ProjectCopy,
        environment: Arc<dyn Environment>,
    ) -> Result<Lost, Refusal> {
        lost(&copy.folder, copy.branch.as_deref(), environment).await
    }

    async fn bundle(
        &self,
        of: &Path,
        environment: Arc<dyn Environment>,
        to: &Path,
        copies: &[banda_kernel::ProjectCopy],
    ) -> Result<(banda_kernel::Bundled, Vec<(String, banda_kernel::Bundled)>), Refusal> {
        let repo = top_at(of, environment.clone()).await?;
        // A Copy no repository reads any more stays out, said by the kernel.
        let mut taken = Vec::new();
        for copy in copies {
            if let Ok(at) = top_at(&copy.folder, environment.clone()).await {
                taken.push((copy.name.clone(), at));
            }
        }
        crate::backup::bundle(&repo, to, taken).await
    }

    async fn unbundle(
        &self,
        from: &Path,
        into: &Path,
        environment: Arc<dyn Environment>,
        held: &banda_kernel::Bundled,
        copies: &[(String, banda_kernel::Bundled)],
    ) -> Result<(), Refusal> {
        crate::backup::unbundle(from, into, environment, held, copies).await
    }

    async fn unbundle_copy(
        &self,
        of: &Path,
        environment: Arc<dyn Environment>,
        copy: &banda_kernel::ProjectCopy,
        held: &banda_kernel::Bundled,
    ) -> Result<(), Refusal> {
        let repo = top_at(of, environment.clone()).await?;
        crate::backup::unbundle_copy(&repo, &copy.folder, environment, &copy.name, held).await
    }

    async fn remove(
        &self,
        of: &Path,
        environment: Arc<dyn Environment>,
        copy: &banda_kernel::ProjectCopy,
        all: bool,
    ) -> Result<(), Refusal> {
        let repo = match top_at(of, environment).await {
            Ok(repo) => repo,
            // The Project's folder is no repository any more, or no Git
            // reads it: with `all`, the Copy's folder goes all the same,
            // as losing it was asked.
            Err(_) if all => {
                if copy.folder.exists() {
                    std::fs::remove_dir_all(&copy.folder).map_err(banda_kernel::Error::from)?;
                }
                return Ok(());
            }
            Err(refused) => return Err(refused),
        };
        Ok(repo
            .remove_copy(&copy.folder, copy.branch.as_deref(), all)
            .await?)
    }
}

/// What removing the Copy in `folder` would lose, `made` being the branch
/// made with it; `environment` is its Project's. Its files changed or new
/// and not committed, ignored ones left out; and the commits of what it
/// has checked out, and of `made`, that are on no other branch and no
/// remote. A folder that is gone loses nothing. One that is there, and no
/// git's any more, cannot be told: that is refused.
pub async fn lost(
    folder: &Path,
    made: Option<&str>,
    environment: Arc<dyn Environment>,
) -> Result<Lost, Refusal> {
    if !folder.is_dir() {
        return Ok(Lost::default());
    }
    let Some(copy) = Repo::in_folder(folder, environment).await? else {
        return Err(Refusal::conflict(format!(
            "{} is no longer a Copy git knows, so what is in it cannot be told.",
            folder.display()
        )));
    };
    let count = |n: usize| u32::try_from(n).unwrap_or(u32::MAX);
    let changed = count(copy.porcelain().await?.files.len());
    let made = match made {
        Some(branch) if copy.branches().await?.iter().any(|one| one == branch) => Some(branch),
        _ => None,
    };
    let mut tips = vec!["HEAD"];
    tips.extend(made);
    let commits = count(unshared(folder, &tips, made.unwrap_or_default()).await?);
    Ok(Lost { changed, commits })
}

/// How many commits of `tips`, read in `folder`, are on no branch but
/// `own` and on no remote; `own` empty leaves no branch out.
async fn unshared(folder: &Path, tips: &[&str], own: &str) -> Result<usize, Failure> {
    let exclude = format!("--exclude={own}");
    let mut args = vec!["rev-list", "--count"];
    args.extend(tips);
    args.push("--not");
    if !own.is_empty() {
        args.push(&exclude);
    }
    args.extend(["--branches", "--remotes"]);
    let ran = git(folder, args, Opts::default()).await?;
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

    fn sh(folder: &Path, args: &[&str]) -> String {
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
        // What git said as it failed, in a failed test's output: a Copy
        // that fails says only `Other`, and git's own words say why.
        let _ = tracing_subscriber::fmt().with_test_writer().try_init();
        let root = tempfile::tempdir().unwrap();
        let top = dunce::canonicalize(root.path()).unwrap();
        let (repo, copies) = (top.join("repo"), top.join("copies"));
        std::fs::create_dir_all(&repo).unwrap();
        sh(&repo, &["init", "--quiet", "--initial-branch=main"]);
        // Git for Windows checks a file out with CRLF by default, and these
        // tests read a Copy's files as they were written.
        sh(&repo, &["config", "core.autocrlf", "false"]);
        std::fs::write(repo.join("a.txt"), "one\n").unwrap();
        sh(&repo, &["add", "."]);
        sh(&repo, &["commit", "--quiet", "-m", "one"]);
        (root, repo, copies)
    }

    fn local() -> Arc<dyn Environment> {
        Arc::new(banda_environments::Local)
    }

    #[tokio::test]
    async fn a_copy_is_a_folder_of_its_own_on_a_new_branch_from_head() {
        let (_root, repo, copies) = world();
        let head = sh(&repo, &["rev-parse", "HEAD"]);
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
            sh(&folder, &["branch", "--show-current"]),
            "banda/quiet-3f2a"
        );
        // The repository's own folder stays as it was.
        assert_eq!(sh(&repo, &["branch", "--show-current"]), "main");
        let lost = lost(&folder, Some("banda/quiet-3f2a"), local()).await;
        assert!(lost.unwrap().nothing());
    }

    #[tokio::test]
    async fn a_copy_starts_from_the_remotes_default_branch_fetched_first() {
        let (root, repo, copies) = world();
        // A remote, which then moves on past what the repository has of it.
        let remote = dunce::canonicalize(root.path()).unwrap().join("remote.git");
        sh(
            &repo,
            &["clone", "--quiet", "--bare", ".", remote.to_str().unwrap()],
        );
        sh(
            &repo,
            &["remote", "add", "origin", remote.to_str().unwrap()],
        );
        sh(&repo, &["fetch", "--quiet", "origin"]);
        let first = sh(&repo, &["rev-parse", "origin/main"]);
        // From another clone, so this repository hears nothing of it.
        let other = dunce::canonicalize(root.path()).unwrap().join("other");
        let (from, to) = (remote.to_str().unwrap(), other.to_str().unwrap());
        sh(root.path(), &["clone", "--quiet", from, to]);
        std::fs::write(other.join("b.txt"), "two\n").unwrap();
        sh(&other, &["add", "."]);
        sh(&other, &["commit", "--quiet", "-m", "two"]);
        sh(&other, &["push", "--quiet", "origin", "HEAD:main"]);
        let second = sh(&other, &["rev-parse", "HEAD"]);
        assert_eq!(
            sh(&repo, &["rev-parse", "origin/main"]),
            first,
            "not fetched yet"
        );

        let folder = copies.join("c");
        let made = Repo::at(repo.clone())
            .copy(&folder, "banda/c")
            .await
            .unwrap();
        assert_eq!(made.base, second, "the remote's tip, fetched");
        assert_eq!(made.from.as_deref(), Some("origin/main"));
        assert!(folder.join("b.txt").exists());
        // It follows the remote's branch, so a diff from its upstream is
        // its own work, and it pushes under its own name all the same.
        assert_eq!(
            sh(&folder, &["rev-parse", "--abbrev-ref", "@{upstream}"]),
            "origin/main"
        );
        std::fs::write(folder.join("c.txt"), "three\n").unwrap();
        sh(&folder, &["add", "."]);
        sh(&folder, &["commit", "--quiet", "-m", "three"]);
        assert_eq!(
            sh(&folder, &["diff", "--name-only", "@{upstream}...HEAD"]),
            "c.txt"
        );

        // The remote out of reach: from its branch as it is here.
        sh(
            &repo,
            &["remote", "set-url", "origin", "/nowhere/at/all.git"],
        );
        let folder = copies.join("d");
        let made = Repo::at(repo).copy(&folder, "banda/d").await.unwrap();
        assert_eq!(made.base, second);
    }

    #[tokio::test]
    async fn a_new_copy_takes_the_ignored_files_worktreeinclude_names() {
        let (_root, repo, copies) = world();
        std::fs::write(repo.join(".gitignore"), ".env*\nsecret/\nbuild/\n").unwrap();
        std::fs::write(
            repo.join(".worktreeinclude"),
            ".env*\nsecret/\nb.txt\nnotes.txt\n",
        )
        .unwrap();
        std::fs::write(repo.join("b.txt"), "tracked\n").unwrap();
        sh(&repo, &["add", "."]);
        sh(&repo, &["commit", "--quiet", "-m", "names"]);
        // Ignored and named: they go. Ignored and not named, named and
        // not ignored, and a link: they do not.
        std::fs::write(repo.join(".env"), "KEY=1\n").unwrap();
        std::fs::write(repo.join(".env.local"), "KEY=2\n").unwrap();
        std::fs::create_dir_all(repo.join("secret/deep")).unwrap();
        std::fs::write(repo.join("secret/deep/key"), "k\n").unwrap();
        std::fs::create_dir_all(repo.join("build")).unwrap();
        std::fs::write(repo.join("build/out"), "o\n").unwrap();
        std::fs::write(repo.join("notes.txt"), "untracked, not ignored\n").unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink(repo.join(".env"), repo.join(".env.link")).unwrap();

        let folder = copies.join("c");
        Repo::at(repo.clone())
            .copy(&folder, "banda/c")
            .await
            .unwrap();
        let read = |name: &str| std::fs::read_to_string(folder.join(name)).ok();
        assert_eq!(read(".env").as_deref(), Some("KEY=1\n"));
        assert_eq!(read(".env.local").as_deref(), Some("KEY=2\n"));
        assert_eq!(read("secret/deep/key").as_deref(), Some("k\n"));
        assert_eq!(
            read("b.txt").as_deref(),
            Some("tracked\n"),
            "from the checkout"
        );
        assert_eq!(read("build/out"), None, "ignored, and not named");
        assert_eq!(read("notes.txt"), None, "named, and not ignored");
        assert!(
            folder.join(".env.link").symlink_metadata().is_err(),
            "a link"
        );
        // Nearer the top goes first, and what the Copy's own checkout
        // does not ignore stays out of it: on a base with no such rule
        // it would read as work there.
        sh(&repo, &["switch", "--quiet", "--orphan", "bare"]);
        std::fs::write(repo.join("c.txt"), "c\n").unwrap();
        sh(&repo, &["add", "c.txt"]);
        sh(&repo, &["commit", "--quiet", "-m", "no ignore rule"]);
        std::fs::write(repo.join(".gitignore"), ".env*\n").unwrap();
        std::fs::write(repo.join(".worktreeinclude"), ".env*\n").unwrap();
        let other = copies.join("d");
        Repo::at(repo.clone())
            .copy(&other, "banda/d")
            .await
            .unwrap();
        assert!(!other.join(".env").exists(), "not ignored in that Copy");
        // They are ignored there too: nothing would be lost with it.
        let lost = lost(&folder, Some("banda/c"), local()).await.unwrap();
        assert!(lost.nothing(), "{lost:?}");
    }

    #[tokio::test]
    async fn a_copy_removed_by_hand_is_made_again_from_its_branch() {
        let (_root, repo, copies) = world();
        let folder = copies.join("c");
        let at = Repo::at(repo.clone());
        at.copy(&folder, "banda/c").await.unwrap();
        std::fs::write(folder.join("b.txt"), "kept\n").unwrap();
        sh(&folder, &["add", "."]);
        sh(&folder, &["commit", "--quiet", "-m", "kept"]);
        std::fs::write(folder.join("c.txt"), "never committed\n").unwrap();
        std::fs::remove_dir_all(&folder).unwrap();

        at.copy_again(&folder, Some("banda/c")).await.unwrap();
        assert_eq!(
            std::fs::read_to_string(folder.join("b.txt")).unwrap(),
            "kept\n"
        );
        assert!(!folder.join("c.txt").exists(), "only what was committed");
        let on = sh(&folder, &["symbolic-ref", "--short", "HEAD"]);
        assert_eq!(on, "banda/c");
        // Its folder there, it is as it is.
        at.copy_again(&folder, Some("banda/c")).await.unwrap();

        // Renamed there, as an Agent may, it comes back on the new name.
        sh(&folder, &["branch", "--quiet", "-m", "fix/y"]);
        std::fs::remove_dir_all(&folder).unwrap();
        at.copy_again(&folder, Some("banda/c")).await.unwrap();
        let on = sh(&folder, &["symbolic-ref", "--short", "HEAD"]);
        assert_eq!(on, "fix/y");
        assert!(folder.join("b.txt").is_file());

        // Its branches gone too, there is nothing to make it from.
        std::fs::remove_dir_all(&folder).unwrap();
        sh(&repo, &["worktree", "prune"]);
        sh(&repo, &["branch", "--quiet", "-D", "fix/y"]);
        let refused = at.copy_again(&folder, Some("banda/c")).await.unwrap_err();
        assert_eq!(refused, Failure(Reason::BadRef));
        assert!(!folder.exists(), "no folder stays");
    }

    #[tokio::test]
    async fn a_copy_that_could_not_be_made_leaves_nothing_so_its_name_can_be_tried_again() {
        let (_root, repo, copies) = world();
        // git refuses the worktree: its folder's place is a file.
        std::fs::create_dir_all(&copies).unwrap();
        let folder = copies.join("c");
        std::fs::write(&folder, "in the way").unwrap();
        let at = Repo::at(repo.clone());
        at.copy(&folder, "banda/c").await.unwrap_err();
        assert_eq!(
            sh(&repo, &["branch", "--list", "banda/c"]),
            "",
            "no branch stays"
        );
        std::fs::remove_file(&folder).unwrap();
        at.copy(&folder, "banda/c").await.unwrap();
    }

    #[tokio::test]
    async fn a_copy_whose_branch_is_there_already_is_refused_and_leaves_that_branch() {
        let (_root, repo, copies) = world();
        // A branch of its name with a commit only on it, as a Copy whose
        // folder was removed by hand leaves.
        sh(&repo, &["checkout", "--quiet", "-b", "banda/c"]);
        std::fs::write(repo.join("b.txt"), "work\n").unwrap();
        sh(&repo, &["add", "."]);
        sh(&repo, &["commit", "--quiet", "-m", "work"]);
        let work = sh(&repo, &["rev-parse", "banda/c"]);
        sh(&repo, &["checkout", "--quiet", "main"]);
        let folder = copies.join("c");
        let at = Repo::at(repo.clone());
        let refused = at.copy(&folder, "banda/c").await.unwrap_err();
        assert_eq!(
            refused,
            Failure(Reason::BranchThere {
                branch: "banda/c".into()
            })
        );
        assert_eq!(sh(&repo, &["rev-parse", "banda/c"]), work, "its work stays");
        assert!(!folder.exists(), "no folder stays");
        // That branch gone, the name is free again.
        sh(&repo, &["branch", "--quiet", "-D", "banda/c"]);
        at.copy(&folder, "banda/c").await.unwrap();
    }

    #[tokio::test]
    async fn what_removing_a_copy_would_lose_is_its_changes_and_its_own_commits() {
        let (_root, repo, copies) = world();
        let folder = copies.join("c");
        Repo::at(repo.clone())
            .copy(&folder, "banda/c")
            .await
            .unwrap();
        let now = || lost(&folder, Some("banda/c"), local());
        std::fs::write(folder.join("new.txt"), "new\n").unwrap();
        std::fs::write(folder.join("a.txt"), "changed\n").unwrap();
        assert_eq!(
            now().await.unwrap(),
            Lost {
                changed: 2,
                commits: 0
            }
        );

        sh(&folder, &["add", "."]);
        sh(&folder, &["commit", "--quiet", "-m", "work"]);
        assert_eq!(
            now().await.unwrap(),
            Lost {
                changed: 0,
                commits: 1
            }
        );

        // Its `HEAD` let go of the branch: the branch's commit still counts.
        sh(&folder, &["checkout", "--quiet", "--detach", "main"]);
        assert_eq!(
            now().await.unwrap(),
            Lost {
                changed: 0,
                commits: 1
            }
        );
        // A commit on no branch at all counts too.
        std::fs::write(folder.join("loose.txt"), "loose\n").unwrap();
        sh(&folder, &["add", "."]);
        sh(&folder, &["commit", "--quiet", "-m", "loose"]);
        assert_eq!(
            now().await.unwrap(),
            Lost {
                changed: 0,
                commits: 2
            }
        );
        sh(&folder, &["checkout", "--quiet", "banda/c"]);

        // On another branch too, the branch's commit is no longer only here.
        sh(&repo, &["branch", "kept", "banda/c"]);
        assert!(now().await.unwrap().nothing());
        // A folder that is gone loses nothing; one that is no git's any
        // more cannot be told.
        assert!(
            lost(&copies.join("none"), None, local())
                .await
                .unwrap()
                .nothing()
        );
        let plain = copies.join("plain");
        std::fs::create_dir_all(&plain).unwrap();
        lost(&plain, None, local()).await.unwrap_err();
    }

    #[tokio::test]
    async fn removing_a_copy_takes_its_folder_and_only_its_own_branch_when_nothing_is_only_there() {
        let (_root, repo, copies) = world();
        let at = Repo::at(repo.clone());
        let branches = |name: &str| sh(&repo, &["branch", "--list", name]);
        // Clean: the folder and the branch go.
        let clean = copies.join("clean");
        at.copy(&clean, "banda/clean").await.unwrap();
        at.remove_copy(&clean, Some("banda/clean"), false)
            .await
            .unwrap();
        assert!(!clean.exists());
        assert_eq!(branches("banda/clean"), "");

        // With a commit of its own: the folder goes, the branch stays.
        let worked = copies.join("worked");
        at.copy(&worked, "banda/worked").await.unwrap();
        std::fs::write(worked.join("w.txt"), "w\n").unwrap();
        sh(&worked, &["add", "."]);
        sh(&worked, &["commit", "--quiet", "-m", "work"]);
        at.remove_copy(&worked, Some("banda/worked"), false)
            .await
            .unwrap();
        assert!(!worked.exists());
        assert_ne!(branches("banda/worked"), "");

        // With changes not committed: git itself refuses, unless `all`,
        // which takes the branch too.
        let dirty = copies.join("dirty");
        at.copy(&dirty, "banda/dirty").await.unwrap();
        std::fs::write(dirty.join("left.txt"), "uncommitted\n").unwrap();
        at.remove_copy(&dirty, Some("banda/dirty"), false)
            .await
            .unwrap_err();
        assert!(dirty.join("left.txt").exists(), "nothing went");
        at.remove_copy(&dirty, Some("banda/dirty"), true)
            .await
            .unwrap();
        assert!(!dirty.exists());
        assert_eq!(branches("banda/dirty"), "");
    }

    #[tokio::test]
    async fn removing_a_copy_touches_no_branch_but_the_one_made_with_it() {
        let (_root, repo, copies) = world();
        let at = Repo::at(repo.clone());
        // The Project's folder is on another branch, and the Copy was
        // switched to `main`: `main` stays, and the Copy's own goes.
        sh(&repo, &["switch", "--quiet", "-c", "topic"]);
        let folder = copies.join("c");
        at.copy(&folder, "banda/c").await.unwrap();
        sh(&folder, &["switch", "--quiet", "main"]);
        at.remove_copy(&folder, Some("banda/c"), true)
            .await
            .unwrap();
        assert_ne!(sh(&repo, &["branch", "--list", "main"]), "");
        assert_eq!(sh(&repo, &["branch", "--list", "banda/c"]), "");

        // Renamed: the new name is its Agent's branch now, and stays.
        let folder = copies.join("d");
        at.copy(&folder, "banda/d").await.unwrap();
        sh(&folder, &["branch", "-m", "feat/d"]);
        at.remove_copy(&folder, Some("banda/d"), true)
            .await
            .unwrap();
        assert_ne!(sh(&repo, &["branch", "--list", "feat/d"]), "");
    }

    /// What the start of a new Task says before anyone asks for a Copy.
    #[tokio::test]
    async fn only_the_top_of_a_repository_with_a_commit_is_copied() {
        use banda_kernel::Copier;
        let (root, repo, _) = world();
        let takes = |folder: PathBuf| async move { Worktrees.takes(&folder, local()).await };
        takes(repo.clone()).await.unwrap();
        // A folder inside it, a plain folder, and a repository with no
        // commit: each refused, as invalid, with its reason.
        let inside = repo.join("src");
        let plain = dunce::canonicalize(root.path()).unwrap().join("plain");
        let empty = dunce::canonicalize(root.path()).unwrap().join("empty");
        for folder in [&inside, &plain, &empty] {
            std::fs::create_dir_all(folder).unwrap();
        }
        sh(&empty, &["init", "--quiet"]);
        for (folder, says) in [
            (inside, "inside a git repository"),
            (plain, "no git repository"),
            (empty, "no commit yet"),
        ] {
            let refused = takes(folder).await.unwrap_err();
            assert_eq!(refused.code, banda_kernel::Code::Invalid, "{refused:?}");
            assert!(refused.message.contains(says), "{refused:?}");
        }
    }

    #[tokio::test]
    async fn a_copy_whose_link_to_its_repository_broke_goes_only_with_all() {
        let (_root, repo, copies) = world();
        let at = Repo::at(repo.clone());
        let folder = copies.join("c");
        at.copy(&folder, "banda/c").await.unwrap();
        std::fs::remove_file(folder.join(".git")).unwrap();
        at.remove_copy(&folder, Some("banda/c"), false)
            .await
            .unwrap_err();
        assert!(folder.exists());
        at.remove_copy(&folder, Some("banda/c"), true)
            .await
            .unwrap();
        assert!(!folder.exists());
        assert_eq!(
            sh(&repo, &["worktree", "list", "--porcelain"])
                .matches("worktree ")
                .count(),
            1
        );
    }
}
