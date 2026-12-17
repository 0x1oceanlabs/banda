//! The folder's work goes with a Thread to another machine (ADR 0116,
//! decision 8): what the folder holds that is not committed, as a
//! snapshot commit in a git bundle, with no push and no remote.
//!
//! The Thread's machine keeps the work tree as a checkpoint is kept
//! ([`crate::checkpoint::capture`]), under `refs/banda/moves/<thread>`,
//! and writes a bundle of it without the commits the other machine has
//! ([`pack`]), in the Project's data beside the Thread's artefact:
//! `moves/<move>.bundle`, which the Thread's engine carries in pieces as
//! it carries the Thread (ADR 0125). The other machine takes the
//! bundle's objects and puts its folder as the old one was ([`unpack`]):
//! the same branch at the same commit, the snapshot's changes not
//! committed. Into its own folder only when that is free
//! ([`folder_for`]), and else into a Copy made for it (ADR 0150): nothing
//! of the folder's own is touched. A branch of that name that went
//! another way refuses.
//!
//! The snapshot and the bundle are Banda's own git, which runs no hook
//! and no filter; putting the folder as it was is an act the Person asked
//! for, and runs as their own git does.

use crate::checkpoint;
use crate::model::{
    FolderAsk, FolderFor, IntoCopy, PackFolder, PackedFolder, UnpackFolder, UnpackedFolder,
};
use crate::repo::{Repo, in_way};
use crate::run::Opts;
use banda_kernel::{Call, Error, ModuleProject, Refusal};
use sha2::{Digest, Sha256};
use std::path::PathBuf;

/// Where a move's snapshot is kept.
const ROOT: &str = "refs/banda/moves";

/// The most commits a folder names of itself: so many of `HEAD`'s own
/// line, the newest first, and so many of its remotes' branches. A folder
/// that has not fetched for a while still has one of them.
const TIPS: usize = 200;

pub fn person_only(call: &Call) -> Result<(), Refusal> {
    if call.participant().agent().is_some() {
        return Err(Refusal::forbidden(
            "Only a Person moves a Task to another machine: ask your Person to move it.",
        ));
    }
    Ok(())
}

/// The ref a Thread's snapshot is kept under: named by the Thread's ID
/// alone, letters, digits and dashes.
fn reference(thread: &str) -> Result<String, Refusal> {
    let id = !thread.is_empty()
        && thread
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-');
    match id {
        true => Ok(format!("{ROOT}/{thread}")),
        false => Err(Refusal::invalid("A Task is named by its ID.")),
    }
}

/// A commit named whole, in hex: never an option, a ref or a range.
pub(crate) use crate::repo::full as commit;

/// A move's bundle in the Project's data, as the Thread's machine wrote
/// it, or as it was carried here.
fn bundle(project: &ModuleProject, id: &str, carried: bool) -> Result<PathBuf, Refusal> {
    let named = id.len() == 36 && id.chars().all(|c| c.is_ascii_hexdigit() || c == '-');
    if !named {
        return Err(Refusal::invalid("That is no move's ID."));
    }
    let name = match carried {
        true => format!("{id}.bundle.part"),
        false => format!("{id}.bundle"),
    };
    Ok(project.data().join("moves").join(name))
}

/// Where the name of the Copy made for move `id` is kept until a Task
/// lands as it: the Agents App takes that Copy away where the move is
/// given back first, and lets the name go as the Task lands (#3938).
fn made_for(project: &ModuleProject, id: &str) -> Result<PathBuf, Refusal> {
    let id = id.to_ascii_lowercase();
    Ok(bundle(project, &id, false)?.with_extension("copy"))
}

pub(crate) async fn sha256(path: PathBuf) -> Result<(u64, String), Error> {
    let read = tokio::task::spawn_blocking(move || {
        let (mut file, mut hash) = (std::fs::File::open(&path)?, Sha256::new());
        let size = std::io::copy(&mut file, &mut hash)?;
        let hex = hash.finalize().iter().map(|b| format!("{b:02x}")).collect();
        Ok::<_, std::io::Error>((size, hex))
    });
    Ok(read.await.map_err(std::io::Error::other)??)
}

/// What this Project's folder is to a move: whether it is a repository,
/// its own tips, which of `commits` it has, and whether it is free.
pub async fn folder_for(
    project: &ModuleProject,
    busy: bool,
    FolderAsk { commits, copied }: FolderAsk,
) -> Result<FolderFor, Refusal> {
    let Some(repo) = Repo::find(project).await? else {
        return Ok(FolderFor {
            git: false,
            free: true,
            tips: Vec::new(),
            has: Vec::new(),
            in_copy: false,
            into_copy: None,
        });
    };
    let mut has = Vec::new();
    for named in commits.iter().filter(|named| commit(named)).take(2 * TIPS) {
        let known = format!("{named}^{{commit}}");
        let there = ["rev-parse", "--verify", "--quiet", known.as_str()];
        if repo.verified(there).await?.is_some() {
            has.push(named.clone());
        }
    }
    let listed = ["for-each-ref", "--format=%(objectname)", "refs/remotes"];
    let listed = repo.run(listed, Opts::default()).await?.text();
    let mut tips: Vec<String> = Vec::new();
    if repo.head().await?.is_some() {
        let most = format!("--max-count={TIPS}");
        let line = ["rev-list", "--first-parent", most.as_str(), "HEAD"];
        let line = repo.run(line, Opts::default()).await?.text();
        tips.extend(line.lines().map(str::to_owned));
    }
    let own = tips.len();
    for tip in listed.lines() {
        if tips.len() < own + TIPS && !tips.iter().any(|known| known == tip) {
            tips.push(tip.to_owned());
        }
    }
    let free = !busy && repo.porcelain().await?.files.is_empty();
    let in_copy = project.starts_in_copy();
    let into_copy = (!has.is_empty())
        .then(|| into_copy(copied, free, in_copy))
        .flatten();
    Ok(FolderFor {
        git: true,
        free,
        tips,
        has,
        in_copy,
        into_copy,
    })
}

/// Why a Thread's work that goes here goes into a Copy, if it does (ADR
/// 0150, decision 1): it was in one, or it would meet this folder's own
/// changes, or this Project starts its Tasks in one.
fn into_copy(copied: bool, free: bool, starts_in_copy: bool) -> Option<IntoCopy> {
    if copied {
        Some(IntoCopy::Had)
    } else if !free {
        Some(IntoCopy::Busy)
    } else {
        starts_in_copy.then_some(IntoCopy::Starts)
    }
}

/// Keeps the folder as it is now as `thread`'s snapshot, and writes move
/// `id`'s bundle of it without the commits of `have`.
pub async fn pack(
    project: &ModuleProject,
    PackFolder { id, thread, have }: PackFolder,
) -> Result<PackedFolder, Refusal> {
    let repo = Repo::open(project).await?;
    let (reference, path) = (reference(&thread)?, bundle(project, &id, false)?);
    let Some(head) = repo.head().await? else {
        return Err(Refusal::conflict(
            "This folder has no commit yet, so its work stays here.",
        ));
    };
    let branch = repo.branch().await?;
    let changed = repo.porcelain().await?.files.len();
    // One kept before is not this folder as it is now.
    let _ = repo
        .run(["update-ref", "-d", reference.as_str()], Opts::default())
        .await;
    checkpoint::capture(&repo, &reference).await?;
    if checkpoint::find(&repo, &reference).await?.is_none() {
        return Err(Refusal::conflict(
            "This folder has too many files that are new or changed to go along: commit \
             them, or move the Task alone.",
        ));
    }
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder).map_err(Error::from)?;
    }
    let mut args = vec!["bundle".to_owned(), "create".to_owned()];
    args.push(path.display().to_string());
    args.push(reference.clone());
    for known in have.iter().filter(|named| commit(named)).take(2 * TIPS) {
        let named = format!("{known}^{{commit}}");
        let here = ["rev-parse", "--verify", "--quiet", named.as_str()];
        if repo.verified(here).await?.is_some() {
            args.push(format!("^{known}"));
        }
    }
    repo.run(args, Opts::default()).await?;
    let (size, sha256) = sha256(path).await?;
    Ok(PackedFolder {
        branch,
        head,
        changed: u32::try_from(changed).unwrap_or(u32::MAX),
        size,
        sha256,
    })
}

/// Takes the bundle carried here as move `id`, and puts this folder as
/// the one it comes from was: `branch` at `head`, the snapshot's changes
/// not committed. Asked for a Copy, it makes one of the Project's folder
/// and puts that so: a Copy that got none of the work is removed again.
pub async fn unpack(project: &ModuleProject, ask: UnpackFolder) -> Result<UnpackedFolder, Refusal> {
    let Some(wanted) = ask.copy.clone() else {
        let branch = unpack_into(project, ask).await?;
        return Ok(UnpackedFolder { copy: None, branch });
    };
    let name = free_name(project, &wanted).await?;
    // Named before it is made, so no Copy made for the move goes unnamed,
    // and again once its work is laid: what changes in it after that is
    // no move's.
    let made = made_for(project, &ask.id)?;
    let named = || std::fs::write(&made, &name).map_err(Error::from);
    named()?;
    if let Err(refusal) = project.make_copy(&name).await {
        let _ = std::fs::remove_file(&made);
        return Err(refusal);
    }
    let unpacked = match project.in_copy(&name) {
        Ok(copy) => unpack_into(&copy, ask).await,
        Err(refusal) => Err(refusal),
    };
    let unpacked = unpacked.and_then(|branch| Ok(named().map(|()| branch)?));
    match unpacked {
        Ok(branch) => Ok(UnpackedFolder {
            copy: Some(name),
            branch,
        }),
        Err(refusal) => {
            let _ = std::fs::remove_file(&made);
            if let Err(error) = project.remove_copy(&name, true).await {
                tracing::warn!(%error, "a Copy made for a move that did not come stays");
            }
            Err(refusal)
        }
    }
}

/// The name `wanted` as this Project has no Copy yet, and no branch in the
/// way of its own, as a Task that moved away leaves: itself, or with a
/// number after it.
async fn free_name(project: &ModuleProject, wanted: &str) -> Result<String, Refusal> {
    let taken = project.copies();
    let branches = Repo::open(project).await?.branches().await?;
    let free = |name: &str| {
        !taken.iter().any(|copy| copy.name == name)
            && in_way(&branches, &crate::copy::branch_of(name)).is_none()
    };
    let mut names =
        std::iter::once(wanted.to_owned()).chain((2..10).map(|n| format!("{wanted}-{n}")));
    names.find(|name| free(name)).ok_or_else(|| {
        Refusal::conflict(format!(
            "This Project has Copies or branches named {wanted} already: remove one, then move the Task."
        ))
    })
}

/// Puts `project`'s folder, its Copy's when it is seen in one, as the
/// folder the bundle comes from was, and answers the branch it is on.
async fn unpack_into(
    project: &ModuleProject,
    UnpackFolder {
        id,
        thread,
        branch,
        head,
        sha256: sha,
        ..
    }: UnpackFolder,
) -> Result<Option<String>, Refusal> {
    let repo = Repo::open(project).await?;
    let (reference, path) = (reference(&thread)?, bundle(project, &id, true)?);
    if !commit(&head) {
        return Err(Refusal::invalid("A commit is named whole."));
    }
    if let Some(branch) = &branch {
        crate::act::ref_name(branch)?;
    }
    if !repo.porcelain().await?.files.is_empty() {
        return Err(not_free(project));
    }
    let not_whole = || Refusal::conflict("The folder's work did not come whole: carry it again.");
    match sha256(path.clone()).await {
        Ok((_, found)) if found.eq_ignore_ascii_case(&sha) => {}
        _ => return Err(not_whole()),
    }
    let taken = repo
        .run(
            ["bundle", "unbundle", &path.display().to_string()],
            Opts::default(),
        )
        .await
        .map_err(|_| {
            Refusal::conflict(
                "This folder lacks commits the work was made on: fetch the branch here, then \
                 move the Task.",
            )
        })?
        .text();
    let snapshot = (taken.lines())
        .find_map(|line| line.strip_suffix(reference.as_str()))
        .map(|sha| sha.trim().to_owned())
        .filter(|sha| commit(sha))
        .ok_or_else(not_whole)?;
    if repo.parent(&snapshot).await?.as_deref() != Some(head.as_str()) {
        return Err(not_whole());
    }
    repo.run(
        ["update-ref", reference.as_str(), snapshot.as_str()],
        Opts::default(),
    )
    .await?;
    // In a Copy, a branch another folder here has checked out is not
    // this one's to take: it keeps the branch made with it, at the same
    // commit (ADR 0150, decision 1). That branch was made a moment ago,
    // from this folder's own base: it has no way of its own to keep.
    let own = project.copy().and_then(|copy| copy.branch.as_deref());
    let mut branch = branch;
    if let (Some(asked), Some(own)) = (&branch, own)
        && asked != own
        && checked_out(&repo, asked).await?
    {
        branch = Some(own.to_owned());
    }
    if let Some(branch) = branch.as_deref().filter(|branch| Some(*branch) != own) {
        went_another_way(&repo, branch, &head).await?;
    }
    lay(&repo, branch.as_deref(), &head, &snapshot, &[]).await?;
    if let Err(error) = std::fs::remove_file(&path) {
        tracing::warn!(%error, "a move's bundle could not be taken away");
    }
    Ok(branch)
}

fn not_free(project: &ModuleProject) -> Refusal {
    Refusal::conflict(format!(
        "{} has changes that are not committed: commit or stash them there, then move the \
         Task.",
        project.name()
    ))
}

/// Whether a folder of this repository has `branch` checked out: its own,
/// or a worktree's.
async fn checked_out(repo: &Repo, branch: &str) -> Result<bool, Refusal> {
    let named = format!("refs/heads/{branch}");
    let asked = ["for-each-ref", "--format=%(worktreepath)", named.as_str()];
    let listed = repo.run(asked, Opts::default()).await?.text();
    Ok(listed.lines().any(|folder| !folder.trim().is_empty()))
}

/// Refuses a `branch` here that is not on the way to `head`: its commits
/// would be left by a checkout that moves it.
async fn went_another_way(repo: &Repo, branch: &str, head: &str) -> Result<(), Refusal> {
    let named = format!("refs/heads/{branch}");
    let there = ["rev-parse", "--verify", "--quiet", named.as_str()];
    let Some(tip) = repo.verified(there).await? else {
        return Ok(());
    };
    let on_the_way = ["merge-base", "--is-ancestor", tip.as_str(), head];
    if tip == head || repo.yes(on_the_way).await? {
        return Ok(());
    }
    Err(Refusal::conflict(format!(
        "The branch {branch} went another way in this folder: move the Task once they \
         agree."
    )))
}

/// Checks `branch` out at `head`, or `head` alone, as the Person's own git,
/// hooks and all, with `env` beside theirs; then lays `snapshot`, a commit
/// on it, on the work tree, and leaves the index at `head`: its work is
/// work not committed again.
pub(crate) async fn lay(
    repo: &Repo,
    branch: Option<&str>,
    head: &str,
    snapshot: &str,
    env: &[(&str, &std::ffi::OsStr)],
) -> Result<(), Refusal> {
    let asked = || Opts {
        env,
        ..repo.asked()
    };
    let checkout = match branch {
        Some(branch) => ["checkout", "--quiet", "-B", branch, head, "--"].to_vec(),
        None => ["checkout", "--quiet", "--detach", head, "--"].to_vec(),
    };
    repo.run(checkout, asked()).await?;
    // Its files as the snapshot holds them, as Banda's own git made it
    // from the work tree: no filter runs on them twice.
    repo.run(["read-tree", "-u", "--reset", snapshot], Opts::default())
        .await?;
    repo.run(["reset", "--quiet", head], asked()).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn work_goes_into_a_copy_as_it_was_in_one_then_as_the_folder_is_busy_then_as_its_project_starts_in_one()
     {
        assert_eq!(into_copy(true, false, true), Some(IntoCopy::Had));
        assert_eq!(into_copy(false, false, true), Some(IntoCopy::Busy));
        assert_eq!(into_copy(false, true, true), Some(IntoCopy::Starts));
        assert_eq!(into_copy(false, true, false), None);
    }

    #[test]
    fn a_commit_is_named_whole_and_a_snapshot_by_its_threads_id() {
        assert!(commit(&"a".repeat(40)) && commit(&"0".repeat(64)));
        assert!(!commit("HEAD") && !commit("--all") && !commit(&"g".repeat(40)));
        assert_eq!(reference("t-1").unwrap(), "refs/banda/moves/t-1");
        assert!(reference("../heads/main").is_err() && reference("").is_err());
    }
}
