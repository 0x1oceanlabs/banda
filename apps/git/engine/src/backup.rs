//! A Project's file carries its folder (ADR 0184, decision 2): the whole
//! repository as one git bundle, which the kernel puts in the file as
//! `folder.bundle` through its `Copier` port ([`bundle`], [`unbundle`]).
//!
//! - Every ref goes, and the work tree as it is now as one snapshot commit
//!   on `HEAD`: files changed and new, those git ignores, as `.env`, and
//!   work under a `filter` as its bytes are, since Banda's own git runs no
//!   filter. Every stash goes too.
//! - The snapshot is made through an index of the engine's own, and its
//!   refs are under `refs/banda/backup/` while the bundle is written and
//!   only then: the Person's folder, index and refs are as they were.
//! - What stays out is said by its path: a folder git ignores whole, an
//!   ignored file over [`TOO_BIG`], a repository inside, a submodule or
//!   not, which goes as its commit at most, a committed file git LFS
//!   keeps, whose contents its remote has, unchanged where its bytes are
//!   those its pointer names ([`pointed`]), and a file this engine cannot
//!   read, which goes as `HEAD` has it, if it has it.
//! - A restore makes a repository in the empty folder the kernel names,
//!   never in one around it, takes every ref as a Thread's move takes its
//!   bundle, adds the remotes and the stashes, and lays the branch and the
//!   snapshot as the move does ([`crate::folder::lay`]), with no LFS smudge:
//!   it needs no sign-in to LFS, and `git lfs pull` fills those files.
//! - Not carried, and so said in ADR 0184: branches' upstreams, the
//!   repository's own config, its hooks and `info/exclude`.

use crate::checkpoint;
use crate::folder::{commit, lay};
use crate::repo::Repo;
use crate::run::Opts;
use banda_kernel::{Bundled, Environment, Left, LeftOut, ProjectCopy, Refusal};
use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsStr;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, SystemTime};

/// Where a backup's snapshot and stashes are kept while its bundle is
/// written, and only then.
const BACKUP: &str = "refs/banda/backup/";
/// A backup's snapshot, beside its stashes, `stash-<n>`, under its own name.
const SNAPSHOT: &str = "snapshot";

/// An ignored file bigger than this stays out of a Project's file, and is
/// named so (ADR 0184, decision 2).
pub const TOO_BIG: u64 = 100 << 20;

/// How long writing or taking a whole repository's bundle may take.
const WHOLE: Duration = Duration::from_secs(30 * 60);

/// What a listing of the whole folder may hold: no cap, so nothing of it
/// is left out unsaid.
fn whole(index: Option<&Path>, stdin: Option<Vec<u8>>) -> Opts<'_> {
    Opts {
        cap: Some(usize::MAX),
        index,
        stdin,
        time: Some(WHOLE),
        ..Opts::default()
    }
}

/// The names `listed` says, each ended with a NUL.
fn names(listed: &[u8]) -> impl Iterator<Item = &[u8]> {
    listed.split(|b| *b == 0).filter(|name| !name.is_empty())
}

/// What stayed out, said by `path` as git names it.
fn said(path: &[u8], why: Left) -> LeftOut {
    LeftOut {
        path: String::from_utf8_lossy(path).into_owned(),
        why,
    }
}

/// Writes the repository `repo` is the top of to `to`, as the module says,
/// with each of its Copies' work, `copies` by their names and folders, and
/// what stayed out: the folder's, then each Copy's. A Copy whose work
/// cannot be taken stays out, and the kernel says so. Where it fails, what
/// it wrote in `to`'s folder is the kernel's to take away.
pub async fn bundle(
    repo: &Repo,
    to: &Path,
    copies: Vec<(String, Repo)>,
) -> Result<(Bundled, Vec<(String, Bundled)>), Refusal> {
    swept(repo).await?;
    let (own, folder) = snapshot(repo).await?;
    let mut carried = Vec::new();
    for (name, copy) in copies {
        if let Ok((_, held)) = snapshot(&copy).await {
            carried.push((name, held));
        }
    }
    let stashes = stashes(repo).await?;
    let mut remotes = Vec::new();
    for name in repo.remotes().await? {
        if let Some(url) = repo.config(&format!("remote.{name}.url")).await? {
            remotes.push((name, url));
        }
    }
    // Named as the index of this backup's own is.
    let own = own.path().file_name().unwrap_or_default();
    let own = format!("{BACKUP}{}", own.to_string_lossy());
    let mut kept = vec![(format!("{own}/{SNAPSHOT}"), folder.snapshot.clone())];
    for (n, (stash, _)) in stashes.iter().enumerate() {
        kept.push((format!("{own}/stash-{n}"), stash.clone()));
    }
    for (n, (_, copy)) in carried.iter().enumerate() {
        kept.push((format!("{own}/copy-{n}"), copy.snapshot.clone()));
    }
    let made: String = (kept.iter())
        .map(|(name, commit)| format!("update {name} {commit}\n"))
        .collect();
    checkpoint::update_refs(repo, made).await?;
    let to = to.display().to_string();
    let written = repo
        .run(
            ["bundle", "create", to.as_str(), "--all"],
            whole(None, None),
        )
        .await;
    let gone = (kept.iter())
        .map(|(name, _)| format!("delete {name}\n"))
        .collect();
    let _ = checkpoint::update_refs(repo, gone).await;
    written?;
    let folder = Bundled {
        remotes,
        stashes,
        ..folder
    };
    Ok((folder, carried))
}

/// The work tree `repo` is the top of, a Project's folder or a Copy's, as
/// one snapshot commit on its `HEAD`, with what stayed out of it; and the
/// folder of the index it was made through, whose name its refs take while
/// the bundle is written. Its remotes and stashes are the bundle's to say.
async fn snapshot(repo: &Repo) -> Result<(tempfile::TempDir, Bundled), Refusal> {
    let Some(head) = repo.head().await? else {
        return Err(Refusal::conflict(
            "This folder's repository has no commit yet: commit once, then back it up.",
        ));
    };
    let branch = repo.branch().await?;
    let mut left_out = Vec::new();
    let (carried, ignored) = ignored(repo).await?;
    left_out.extend(ignored);
    let (folder, index) = crate::index::own_index(repo).await?;
    let opts = |stdin| whole(Some(&index), stdin);
    // A repository inside, a submodule or not, is no file of this one;
    // and a file of the work this engine cannot read goes as `HEAD` has
    // it, said, where it would fail the whole backup.
    let all = [
        "ls-files",
        "--others",
        "--modified",
        "--deduplicate",
        "--exclude-standard",
        "-z",
    ];
    let all = repo.run(all, opts(None)).await?.stdout;
    let mut inside: BTreeSet<Vec<u8>> = names(&all)
        .filter(|name| name.ends_with(b"/"))
        .map(<[u8]>::to_vec)
        .collect();
    left_out.extend(inside.iter().map(|name| {
        let name = name.strip_suffix(b"/").unwrap_or(name);
        said(name, Left::Submodule)
    }));
    let top = repo.top.clone();
    let unread = tokio::task::spawn_blocking(move || unreadable(&top, &all));
    let unread = unread.await.map_err(|_| Refusal::internal())?;
    left_out.extend(unread.iter().map(|name| said(name, Left::Unreadable)));
    inside.extend(unread.iter().cloned());
    let at = &crate::index::INDEX[..];
    let add = [
        at,
        &[
            "add",
            "--all",
            "--pathspec-from-file=-",
            "--pathspec-file-nul",
        ],
    ]
    .concat();
    repo.run(add, opts(Some(checkpoint::all_but(&inside))))
        .await?;
    carry(repo, &index, carried).await?;
    let staged = repo.run(["ls-files", "--stage", "-z"], opts(None)).await?;
    for entry in names(&staged.stdout).filter(|entry| entry.starts_with(b"160000 ")) {
        if let Some(tab) = entry.iter().position(|b| *b == b'\t') {
            left_out.push(said(&entry[tab + 1..], Left::Submodule));
        }
    }
    let too_many = || Refusal::conflict("This folder has more files than Banda can list.");
    let mut tree = repo.run(["write-tree"], opts(None)).await?.text();
    // Work under a filter goes as its bytes are, which a filter would
    // have kept small: one too big goes as `HEAD` has it, and is said.
    // `:<mode> <mode> <blob> <blob> <status>` and the path, each ended
    // with a NUL: `HEAD`'s, then the work's.
    let changed = ["diff-tree", "-r", "-z", &head, &tree];
    let changed = repo.run(changed, whole(None, None)).await?.stdout;
    let changed: Vec<&[u8]> = names(&changed).collect();
    let (changed, _) = changed.as_chunks::<2>();
    let paths = (changed.iter())
        .flat_map(|[_, path]| path.iter().copied().chain([0]))
        .collect();
    let mut filtered = checkpoint::cleaned(repo, whole(None, None), paths)
        .await?
        .ok_or_else(too_many)?;
    let lfs = ["ls-files", "--cached", "-z", "--", ":(attr:filter=lfs)"];
    let lfs = repo.run(lfs, whole(None, None)).await?.stdout;
    let lfs: BTreeSet<&[u8]> = names(&lfs).collect();
    let kept = (changed.iter())
        .filter(|[_, path]| lfs.contains(path) && filtered.contains(*path))
        .filter_map(|[modes, name]| {
            let modes = std::str::from_utf8(modes).ok()?;
            match modes.split(' ').collect::<Vec<_>>()[..] {
                [_, mode, blob, _, _] if blob.bytes().any(|b| b != b'0') => {
                    Some(Kept { name, mode, blob })
                }
                _ => None,
            }
        })
        .collect();
    let same = pointed(repo, kept).await?;
    filtered.retain(|name| !same.contains_key(name));
    let (big, as_bytes): (BTreeSet<_>, BTreeSet<_>) = (filtered.into_iter())
        .partition(|name| size(&repo.top, name).is_some_and(|size| size > TOO_BIG));
    left_out.extend(big.iter().map(|name| said(name, Left::TooBig)));
    // What the index had of a file not read, staged before, goes no more.
    let as_head: BTreeSet<_> = big.into_iter().chain(unread.iter().cloned()).collect();
    if !as_head.is_empty() {
        let back = [
            at,
            &["--literal-pathspecs", "reset", "--quiet", head.as_str()],
            &["--pathspec-from-file=-", "--pathspec-file-nul"],
        ]
        .concat();
        let names: Vec<u8> = as_head
            .iter()
            .flat_map(|name| name.iter().copied().chain([0]))
            .collect();
        repo.run(back, opts(Some(names))).await?;
    }
    // An LFS file its pointer names goes as that pointer, in the mode the
    // work gave it.
    if !same.is_empty() {
        let info = [at, &["update-index", "-z", "--index-info"]].concat();
        repo.run(info, opts(Some(same.values().flatten().copied().collect())))
            .await?;
    }
    if !as_head.is_empty() || !same.is_empty() {
        tree = repo.run(["write-tree"], opts(None)).await?.text();
    }
    // A committed file LFS keeps goes as its pointer, but where its work
    // went as its bytes, or was said.
    let lfs =
        (lfs.into_iter()).filter(|name| !as_bytes.contains(*name) && !as_head.contains(*name));
    left_out.extend(lfs.map(|name| said(name, Left::Lfs)));
    let snapshot = checkpoint::commit_on(repo, &tree, Some(&head), "Banda backup").await?;
    let snapshot = Bundled {
        branch,
        head,
        snapshot,
        remotes: Vec::new(),
        stashes: Vec::new(),
        left_out,
    };
    Ok((folder, snapshot))
}

/// The ignored files that go, each ended with a NUL, and what of them
/// stays out: a folder ignored whole, a file too big and one Banda cannot
/// read.
async fn ignored(repo: &Repo) -> Result<(Vec<u8>, Vec<LeftOut>), Refusal> {
    let listed = [
        "ls-files",
        "--others",
        "--ignored",
        "--exclude-standard",
        "--directory",
        "-z",
    ];
    let listed = repo.run(listed, whole(None, None)).await?.stdout;
    // Each is looked at on disk, many maybe: off the engine's threads.
    let top = repo.top.clone();
    let looked = tokio::task::spawn_blocking(move || looked(&top, &listed));
    looked.await.map_err(|_| Refusal::internal())
}

/// [`ignored`]'s look at each of `listed` in `top`.
fn looked(top: &Path, listed: &[u8]) -> (Vec<u8>, Vec<LeftOut>) {
    let listed: Vec<&[u8]> = names(listed).collect();
    let (mut carried, mut left_out) = (Vec::new(), Vec::new());
    for (n, name) in listed.iter().enumerate() {
        if name.ends_with(b"/") {
            // A folder git lists with its files, as `logs/` under `*.log`,
            // is not ignored whole: its files are, and go as files do.
            if !listed.get(n + 1).is_some_and(|next| next.starts_with(name)) {
                left_out.push(said(name, Left::IgnoredFolder));
            }
        } else {
            // A link by its own size; one gone meanwhile is passed over.
            let Some(file) = crate::rewind::named(top, name) else {
                left_out.push(said(name, Left::Unreadable));
                continue;
            };
            let readable = |found: &std::fs::Metadata| {
                found.is_symlink() || std::fs::File::open(&file).is_ok()
            };
            match std::fs::symlink_metadata(&file) {
                Ok(found) if found.len() > TOO_BIG => {
                    left_out.push(said(name, Left::TooBig));
                }
                Ok(found) if readable(&found) => {
                    carried.extend_from_slice(name);
                    carried.push(0);
                }
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                _ => left_out.push(said(name, Left::Unreadable)),
            }
        }
    }
    (carried, left_out)
}

/// Those files of `listed` in `top` that are there but cannot be read.
fn unreadable(top: &Path, listed: &[u8]) -> Vec<Vec<u8>> {
    names(listed)
        .filter(|name| !name.ends_with(b"/"))
        .filter(|name| {
            let Some(file) = crate::rewind::named(top, name) else {
                return false;
            };
            // A file alone: a folder, a pipe or a link is git's to add.
            match std::fs::symlink_metadata(&file) {
                Ok(found) => found.is_file() && std::fs::File::open(&file).is_err(),
                Err(error) => error.kind() != std::io::ErrorKind::NotFound,
            }
        })
        .map(<[u8]>::to_vec)
        .collect()
}

/// Adds `names`, each ended with a NUL, to `index`: each by its name as it
/// is, no glob nor ignore rule, and one gone meanwhile passed over.
async fn carry(repo: &Repo, index: &Path, names: Vec<u8>) -> Result<(), Refusal> {
    if names.is_empty() {
        return Ok(());
    }
    let carry = ["update-index", "--add", "--remove", "-z", "--stdin"];
    let carry = [&crate::index::INDEX[..], &carry].concat();
    repo.run(carry, whole(Some(index), Some(names))).await?;
    Ok(())
}

/// The repository's stashes, the newest first, by commit and what each
/// says.
async fn stashes(repo: &Repo) -> Result<Vec<(String, String)>, Refusal> {
    let listed = repo
        .run(["stash", "list", "--format=%H%x09%gs"], Opts::default())
        .await?
        .text();
    Ok((listed.lines())
        .filter_map(|line| line.split_once('\t'))
        .map(|(commit, said)| (commit.to_owned(), said.to_owned()))
        .collect())
}

/// Takes away the refs under [`BACKUP`] a backup that died left: those of
/// a snapshot made longer ago than a bundle may take, twice over, with
/// their stashes. Another engine's backup of the same repository, as
/// Stable's beside Dev's, keeps its own.
async fn swept(repo: &Repo) -> Result<(), Refusal> {
    let listed = [
        "for-each-ref",
        "--format=%(refname) %(committerdate:unix)",
        BACKUP,
    ];
    let listed = repo.run(listed, Opts::default()).await?.text();
    let listed: Vec<(&str, i64)> = (listed.lines())
        .filter_map(|line| line.split_once(' '))
        .map(|(name, at)| (name, at.parse().unwrap_or(0)))
        .collect();
    let since = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |now| now.as_secs() as i64)
        - 2 * WHOLE.as_secs() as i64;
    let own = |name: &str| {
        name.rsplit_once('/')
            .map_or(name, |(own, _)| own)
            .to_owned()
    };
    let alive: BTreeSet<String> = (listed.iter())
        .filter(|(name, at)| name.ends_with(&format!("/{SNAPSHOT}")) && *at > since)
        .map(|(name, _)| own(name))
        .collect();
    let gone: String = (listed.iter())
        .filter(|(name, _)| !alive.contains(&own(name)))
        .map(|(name, _)| format!("delete {name}\n"))
        .collect();
    if !gone.is_empty() {
        checkpoint::update_refs(repo, gone).await?;
    }
    Ok(())
}

/// A committed file LFS keeps that the work changed, as git reads it.
struct Kept<'a> {
    name: &'a [u8],
    /// Its mode in the work.
    mode: &'a str,
    /// Its blob in `HEAD`.
    blob: &'a str,
}

/// Of `kept`, those whose bytes are the ones their pointer in `HEAD`
/// names, each with the line `update-index -z --index-info` stages that
/// pointer with: no change, though git, which runs no filter here, reads
/// one as changed where what its index knows of it is stale.
async fn pointed(repo: &Repo, kept: Vec<Kept<'_>>) -> Result<BTreeMap<Vec<u8>, Vec<u8>>, Refusal> {
    let mut same = BTreeMap::new();
    if kept.is_empty() {
        return Ok(same);
    }
    let blobs = |kept: &mut dyn Iterator<Item = &Kept>| {
        let blobs: String = kept.map(|kept| format!("{}\n", kept.blob)).collect();
        whole(None, Some(blobs.into_bytes()))
    };
    let found = repo.run(["cat-file", "--batch-check"], blobs(&mut kept.iter()));
    let found = found.await?.text();
    // `<blob> blob <size>` a line; a pointer is under 1024 bytes, as LFS's
    // spec says.
    let small: Vec<(&Kept, usize)> = (kept.iter().zip(found.lines()))
        .filter_map(|(kept, line)| {
            let size = line.strip_prefix(kept.blob)?.strip_prefix(" blob ")?;
            Some((kept, size.parse().ok().filter(|size| *size < 1024)?))
        })
        .collect();
    if small.is_empty() {
        return Ok(same);
    }
    let read = blobs(&mut small.iter().map(|(kept, _)| *kept));
    let read = repo.run(["cat-file", "--batch"], read).await?.stdout;
    let mut rest = &read[..];
    for (kept, size) in small {
        // A line as `--batch-check`'s, the blob, then `\n`.
        let Some(start) = rest.iter().position(|b| *b == b'\n').map(|end| end + 1) else {
            break;
        };
        let Some(pointer) = rest.get(start..start + size) else {
            break;
        };
        rest = rest.get(start + size + 1..).unwrap_or_default();
        let pointer = String::from_utf8_lossy(pointer);
        let field = |key: &str| (pointer.lines()).find_map(|line| line.strip_prefix(key));
        let (Some(oid), Some(Ok(bytes))) =
            (field("oid sha256:"), field("size ").map(str::parse::<u64>))
        else {
            continue;
        };
        // A file of another size, or no file at all, is no pointer's.
        let Some(file) = (crate::rewind::named(&repo.top, kept.name)).filter(|file| {
            std::fs::symlink_metadata(file).is_ok_and(|met| met.is_file() && met.len() == bytes)
        }) else {
            continue;
        };
        if crate::folder::sha256(file)
            .await
            .is_ok_and(|read| read == (bytes, oid.to_owned()))
        {
            let line = format!("{} {}\t", kept.mode, kept.blob);
            let line = [line.as_bytes(), kept.name, b"\0"].concat();
            same.insert(kept.name.to_vec(), line);
        }
    }
    Ok(same)
}

/// The size of the file git names `name` in `top`, as a link has it.
fn size(top: &Path, name: &[u8]) -> Option<u64> {
    let file = crate::rewind::named(top, name)?;
    std::fs::symlink_metadata(file)
        .ok()
        .map(|found| found.len())
}

/// Makes `into`, an empty folder, the one `held` says `from` was bundled
/// from, as the module says, and the work of each of `copies` it carried on
/// a branch ([`kept_on`]). `environment` is where the Person's acts
/// run there.
pub async fn unbundle(
    from: &Path,
    into: &Path,
    environment: Arc<dyn Environment>,
    held: &Bundled,
    copies: &[(String, Bundled)],
) -> Result<(), Refusal> {
    if !held.stashes.iter().all(|(stash, _)| commit(stash)) {
        return Err(not_whole());
    }
    named(held)?;
    let format = match held.head.len() {
        64 => "--object-format=sha256",
        _ => "--object-format=sha1",
    };
    crate::run::git(into, ["init", "--quiet", format], Opts::default())
        .await?
        .checked()?;
    // The repository just made, and never one around it.
    let repo = crate::copy::top_at(into, environment)
        .await
        .map_err(|_| not_whole())?;
    // Taken as a Thread's move takes its bundle: by `bundle unbundle`,
    // then each ref but a backup's own and the stash, which is stored
    // again entry by entry.
    let from = from.display().to_string();
    let taken = repo
        .run(["bundle", "unbundle", from.as_str()], whole(None, None))
        .await
        .map_err(|_| not_whole())?
        .text();
    let made: String = (taken.lines())
        .filter_map(|line| line.split_once(' '))
        .filter(|(sha, name)| {
            commit(sha)
                && name.starts_with("refs/")
                && !name.starts_with(BACKUP)
                && *name != "refs/stash"
        })
        .map(|(sha, name)| format!("create {name} {sha}\n"))
        .collect();
    checkpoint::update_refs(&repo, made).await?;
    is_whole(&repo, held).await?;
    for (name, url) in &held.remotes {
        crate::act::ref_name(name)?;
        repo.run(
            ["remote", "add", "--", name.as_str(), url.as_str()],
            Opts::default(),
        )
        .await?;
    }
    for (stash, says) in held.stashes.iter().rev() {
        let store = [
            "stash",
            "store",
            "--quiet",
            "-m",
            says.as_str(),
            stash.as_str(),
        ];
        repo.run(store, repo.asked()).await?;
    }
    for (name, copy) in copies {
        let kept = async {
            is_whole(&repo, copy).await?;
            restored(&repo, name, copy).await
        };
        // Tried again as it is made, and none fails the folder or another.
        if let Err(refused) = kept.await {
            tracing::warn!(copy = name, refused = ?refused.code, "its work is on no branch yet");
        }
    }
    lay(
        &repo,
        held.branch.as_deref(),
        &held.head,
        &held.snapshot,
        &no_smudge(),
    )
    .await
}

/// No LFS smudge where a file lands: its snapshot holds its files.
fn no_smudge() -> [(&'static str, &'static OsStr); 1] {
    [("GIT_LFS_SKIP_SMUDGE", OsStr::new("1"))]
}

fn not_whole() -> Refusal {
    Refusal::invalid("This is not a Project's file from Banda, or not whole.")
}

/// Whether `held` names its commits whole, and a branch git takes.
fn named(held: &Bundled) -> Result<(), Refusal> {
    if !commit(&held.head) || !commit(&held.snapshot) {
        return Err(not_whole());
    }
    if let Some(branch) = &held.branch {
        crate::act::ref_name(branch)?;
    }
    Ok(())
}

/// Whether `held` is whole in `repo`, where it landed: its snapshot was
/// made on its `HEAD`.
async fn is_whole(repo: &Repo, held: &Bundled) -> Result<(), Refusal> {
    named(held)?;
    let parent = repo.parent(&held.snapshot).await.ok().flatten();
    match parent.as_deref() == Some(held.head.as_str()) {
        true => Ok(()),
        false => Err(not_whole()),
    }
}

/// The branch the work of the Copy `name` is on, from when its Project's
/// file landed till the Copy is made: named by its snapshot too, so it
/// never takes a branch that is there.
fn kept_on(name: &str, snapshot: &str) -> String {
    branch_at(name, "restored", snapshot)
}

/// What every branch [`kept_on`] names for the Copy `name` begins with.
fn kept_of(name: &str) -> String {
    format!("{}-restored-", crate::copy::branch_of(name))
}

/// The branch the work of the Copy `name` is on once it is laid, till the
/// engine's next start finds the Copy whole ([`sweep_laid`]): named by its
/// snapshot, as [`kept_on`]'s is.
fn laid_on(name: &str, snapshot: &str) -> String {
    branch_at(name, "laid", snapshot)
}

/// The branch of the Copy `name`'s work `kind`, by its snapshot.
fn branch_at(name: &str, kind: &str, snapshot: &str) -> String {
    let at = snapshot.get(..8).unwrap_or(snapshot);
    format!("{}-{kind}-{at}", crate::copy::branch_of(name))
}

/// The branches `pattern` matches that are checked out nowhere, each by
/// its name under `refs/heads/` and the commit it is at: one checked out
/// is a Copy's own.
async fn unchecked(repo: &Repo, pattern: &str) -> Result<Vec<(String, String)>, Refusal> {
    let listed = [
        "for-each-ref",
        "--format=%(objectname) %(refname) %(worktreepath)",
        pattern,
    ];
    let listed = repo.run(listed, Opts::default()).await?.text();
    let found = (listed.lines()).filter_map(|line| {
        let mut parts = line.splitn(3, ' ');
        let (at, branch) = (parts.next()?, parts.next()?.strip_prefix("refs/heads/")?);
        let out = parts.next().unwrap_or_default();
        out.is_empty().then(|| (branch.to_owned(), at.to_owned()))
    });
    Ok(found.collect())
}

/// Moves the work of the Copy `name`, just laid, from [`kept_on`]'s branch
/// to [`laid_on`]'s, in one step: only where that branch is still at
/// `snapshot`, so work someone went on from there stays where it is, and
/// only where no [`laid_on`] branch went on from it either, as the same
/// file landed twice may find.
async fn keep_laid(repo: &Repo, name: &str, snapshot: &str) -> Result<(), Refusal> {
    let (laid, kept) = (laid_on(name, snapshot), kept_on(name, snapshot));
    let there = [
        "rev-parse",
        "--verify",
        "--quiet",
        &format!("refs/heads/{laid}"),
    ];
    let make = match repo.verified(there).await?.as_deref() {
        None => format!("create refs/heads/{laid} {snapshot}\n"),
        Some(at) if at == snapshot => String::new(),
        Some(_) => return Ok(()),
    };
    let lines = format!("{make}delete refs/heads/{kept} {snapshot}\n");
    checkpoint::update_refs(repo, lines).await
}

/// The [`laid_on`] branches of the Copies in `copies`, each with the Copy
/// and its snapshot.
pub async fn laid_before(repo: &Repo, copies: Vec<ProjectCopy>) -> Vec<(ProjectCopy, String)> {
    let found = unchecked(repo, "refs/heads/banda/*-laid-*").await;
    let found = found
        .unwrap_or_default()
        .into_iter()
        .filter_map(|(branch, snapshot)| {
            let copy = (copies.iter()).find(|copy| branch == laid_on(&copy.name, &snapshot))?;
            Some((copy.clone(), snapshot))
        });
    found.collect()
}

/// How long after a Copy is laid its branch stays at the least: past
/// the time a system takes to write out what it holds back, a laptop's
/// too.
const LAID_STAYS: Duration = Duration::from_secs(30 * 60);

/// Takes away each branch [`laid_before`] found whose Copy an earlier run
/// of the engine laid, [`LAID_STAYS`] ago or more, by when its worktree was
/// made, where the Copy still holds that work ([`holds_laid`]): an
/// engine's start writes nothing out by itself, and time does. One that
/// does not keeps its branch, said in the log: a power cut may have cut a
/// file short, and the Person tells.
pub async fn sweep_laid(
    repo: Repo,
    laid: Vec<(ProjectCopy, String)>,
    environment: Arc<dyn Environment>,
    started: SystemTime,
) {
    let mut gone = String::new();
    for (copy, snapshot) in laid {
        let branch = format!("refs/heads/{}", laid_on(&copy.name, &snapshot));
        // Its worktree was made as it was laid, and its `.git` with it.
        let made = std::fs::metadata(copy.folder.join(".git")).and_then(|git| git.modified());
        let made = made
            .ok()
            .filter(|made| *made < started && made.elapsed().is_ok_and(|ago| ago >= LAID_STAYS));
        let Some(made) = made else {
            tracing::info!(
                copy = copy.name,
                branch,
                "its laid work stays on its branch till a later start"
            );
            continue;
        };
        match holds_laid(&copy.folder, &snapshot, made, environment.clone()).await {
            Ok(None) => gone.push_str(&format!("delete {branch} {snapshot}\n")),
            Ok(Some(file)) => {
                tracing::info!(
                    copy = copy.name,
                    branch,
                    ?file,
                    "its laid work stays on its branch: a file is not as laid, and changed no later"
                );
            }
            Err(refused) => {
                tracing::info!(
                    copy = copy.name,
                    branch,
                    refused = ?refused.code,
                    "its laid work stays on its branch"
                );
            }
        }
    }
    if !gone.is_empty()
        && let Err(refused) = checkpoint::update_refs(&repo, gone).await
    {
        tracing::warn!(refused = ?refused.code, "the laid work's branches stay");
    }
}

/// The first file that says the Copy in `folder`, laid at `made`, does not
/// hold the work of `snapshot`, none where it does: each file of it as it was laid, held against the folder by
/// an index of its own and by its bytes as git reads them, or changed
/// [`LAID_STAYS`] after the lay or later, which a power cut then did not
/// do; one gone, where its folder changed so. One empty, cut short or not
/// there since the lay is not.
async fn holds_laid(
    folder: &Path,
    snapshot: &str,
    made: SystemTime,
    environment: Arc<dyn Environment>,
) -> Result<Option<String>, Refusal> {
    let copy = crate::copy::top_at(folder, environment).await?;
    let (_scratch, index) = crate::index::own_index(&copy).await?;
    let opts = || whole(Some(&index), None);
    let at = &crate::index::INDEX[..];
    copy.run([at, &["read-tree", snapshot]].concat(), opts())
        .await?;
    let fresh = [at, &["update-index", "-q", "--refresh"]].concat();
    copy.run(fresh, opts()).await?;
    let changed = copy
        .run(["diff-files", "--name-only", "-z"], opts())
        .await?;
    let since = made + LAID_STAYS;
    for path in names(&changed.stdout) {
        // One gone was taken away when the folder it was in last changed.
        let changed = crate::rewind::named(folder, path).and_then(|file| {
            let at = |path: &Path| std::fs::symlink_metadata(path).ok()?.modified().ok();
            at(&file).or_else(|| at(file.parent()?))
        });
        if changed.is_none_or(|changed| changed < since) {
            return Ok(Some(String::from_utf8_lossy(path).into_owned()));
        }
    }
    Ok(None)
}

/// Has the work of the Copy `name`, whole in `held`, on [`kept_on`]'s
/// branch in `repo`. A branch there already stays as it is: someone may
/// have gone on from that work.
async fn restored(repo: &Repo, name: &str, held: &Bundled) -> Result<(), Refusal> {
    let branch = format!("refs/heads/{}", kept_on(name, &held.snapshot));
    let there = ["rev-parse", "--verify", "--quiet", &branch];
    if repo.verified(there).await?.is_none() {
        // The empty word: only where there is none.
        let made = ["update-ref", &branch, &held.snapshot, ""];
        repo.run(made, Opts::default()).await?;
    }
    Ok(())
}

/// Makes the Copy `name` of the repository `repo` is the top of, landed
/// from a Project's file, in `folder`, which is not there: a worktree at
/// its `HEAD`, on its branch where it had one, with its work not committed
/// laid as the folder's is, and moved from the branch [`unbundle`] kept it
/// on to [`laid_on`]'s ([`keep_laid`]), but where someone went on from it there. One that cannot be made leaves its
/// work there, said with git's words, and `folder` as it was.
pub async fn unbundle_copy(
    repo: &Repo,
    folder: &Path,
    environment: Arc<dyn Environment>,
    name: &str,
    held: &Bundled,
) -> Result<(), Refusal> {
    is_whole(repo, held).await?;
    let kept = restored(repo, name, held).await;
    let laid_work = laid_copy(repo, folder, environment, held).await;
    let Err(refused) = laid_work else {
        let _ = keep_laid(repo, name, &held.snapshot).await;
        return Ok(());
    };
    let said = |refused: &Refusal| refused.message.trim_end_matches('.').to_owned();
    let work = match kept {
        Ok(()) => format!("on the branch {}", kept_on(name, &held.snapshot)),
        Err(none) => format!("on no branch: {}", said(&none)),
    };
    Err(Refusal::conflict(format!(
        "The Copy {name} was not made again: {}. Its work is {work}.",
        said(&refused)
    )))
}

/// Lays on the Copy `name` of the repository `repo` is the top of, made
/// again just now in `folder` on `branch` (`Copier::again`), the work not
/// committed a landing kept for it on [`kept_on`]'s branch, and moves it to
/// [`laid_on`]'s ([`keep_laid`]): only where the Copy, with nothing changed yet, is at the
/// commit that work was on, so nothing of its own is laid over. Refused
/// where it keeps one it did not lay, which stays the Person's to merge.
pub async fn laid_again(
    repo: &Repo,
    folder: &Path,
    environment: Arc<dyn Environment>,
    name: &str,
    branch: &str,
) -> Result<(), Refusal> {
    // Its own, named by its snapshot as `kept_on` names it: a Copy named as
    // one kept, on its branch, is checked out.
    let listed = unchecked(repo, &format!("refs/heads/{}*", kept_of(name))).await?;
    let own: Vec<(&str, &str)> = (listed.iter())
        .filter(|(kept, snapshot)| *kept == kept_on(name, snapshot))
        .map(|(kept, snapshot)| (snapshot.as_str(), kept.as_str()))
        .collect();
    if own.is_empty() {
        return Ok(());
    }
    let copy = crate::copy::top_at(folder, environment).await?;
    let head = match copy.porcelain().await?.files.is_empty() {
        true => copy.head().await?,
        false => None,
    };
    if let Some(head) = head.as_deref() {
        for (snapshot, _) in &own {
            if repo.parent(snapshot).await.ok().flatten().as_deref() != Some(head) {
                continue;
            }
            if let Err(refused) = lay(&copy, Some(branch), head, snapshot, &no_smudge()).await {
                // Made just now: back as it was made.
                let back = ["reset", "--hard", "--quiet", head];
                let _ = copy.run(back, Opts::default()).await;
                return Err(refused);
            }
            return keep_laid(repo, name, snapshot).await;
        }
    }
    let on: Vec<&str> = own.iter().map(|(_, kept)| *kept).collect();
    tracing::info!(
        copy = name,
        "the Copy is not at the commit its kept work was on"
    );
    Err(Refusal::conflict(format!(
        "Its work kept on {} was not laid: the Copy is not at the commit that work was on.",
        on.join(", ")
    )))
}

/// The worktree of a Copy landed in `folder`, its work laid; where it
/// fails after git made it, git takes it back.
async fn laid_copy(
    repo: &Repo,
    folder: &Path,
    environment: Arc<dyn Environment>,
    held: &Bundled,
) -> Result<(), Refusal> {
    let added = [
        "worktree".as_ref(),
        "add".as_ref(),
        "--quiet".as_ref(),
        "--detach".as_ref(),
        folder.as_os_str(),
        held.head.as_ref(),
    ];
    let skip = no_smudge();
    let asked = Opts {
        env: &skip,
        ..repo.asked()
    };
    repo.run(added, asked).await?;
    let laid = async {
        let copy = crate::copy::top_at(folder, environment).await?;
        let branch = held.branch.as_deref();
        lay(&copy, branch, &held.head, &held.snapshot, &skip).await
    };
    let laid = laid.await;
    if laid.is_err() {
        repo.take_back(folder, None).await;
    }
    laid
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::run::tests::{in_log, log_in};
    use sha2::{Digest, Sha256};
    use std::path::PathBuf;
    use std::process::Command;
    use tracing::instrument::WithSubscriber as _;

    fn git(folder: &Path, args: &[&str]) -> String {
        git_with(folder, args, &[])
    }

    fn git_with(folder: &Path, args: &[&str], env: &[(&str, &str)]) -> String {
        let ran = Command::new("git")
            .current_dir(folder)
            .args(["-c", "user.name=Test", "-c", "user.email=test@example.com"])
            .args(args)
            .envs(env.iter().copied())
            .env_remove("GIT_DIR")
            .output()
            .unwrap();
        assert!(ran.status.success(), "git {args:?}: {ran:?}");
        String::from_utf8(ran.stdout).unwrap()
    }

    fn write(folder: &Path, name: &str, text: &str) {
        let file = folder.join(name);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, text).unwrap();
    }

    /// A repository with a commit, in a folder of its own in `root`.
    fn repository(root: &Path) -> PathBuf {
        // A program that does not start says at which step, in a failed
        // test's output: git on Windows refused as "Access is denied"
        // (#2548).
        let _ = tracing_subscriber::fmt().with_test_writer().try_init();
        let top = root.join("work");
        std::fs::create_dir_all(&top).unwrap();
        git(&top, &["init", "--quiet", "--initial-branch=main"]);
        write(&top, ".gitignore", "*.log\nnode_modules/\n.env\n*.bin\n");
        write(
            &top,
            ".gitattributes",
            "*.psd filter=lfs\n*.sec filter=crypt\n",
        );
        write(&top, "README", "one");
        write(&top, "kept.psd", "a pointer");
        write(&top, "edited.psd", "a pointer");
        git(&top, &["add", "."]);
        git(&top, &["commit", "--quiet", "-m", "first"]);
        top
    }

    fn backup_refs(top: &Path) -> String {
        git(top, &["for-each-ref", BACKUP])
    }

    #[tokio::test]
    async fn a_backup_carries_all_the_work_and_its_stashes_and_names_what_stays_out() {
        let root = tempfile::tempdir().unwrap();
        let top = repository(root.path());
        write(&top, "held.txt", "committed");
        git(&top, &["add", "held.txt"]);
        git(&top, &["commit", "--quiet", "-m", "held"]);
        for n in 1..=3 {
            write(&top, "README", &format!("stashed {n}"));
            git(
                &top,
                &["stash", "push", "--quiet", "-m", &format!("stash {n}")],
            );
        }
        write(&top, "README", "two");
        write(&top, "new.psd", "raw psd");
        write(&top, "edited.psd", "edited psd");
        let huge = std::fs::File::create(top.join("huge.psd")).unwrap();
        huge.set_len(TOO_BIG + 1).unwrap();
        write(&top, "secret.sec", "plain");
        write(&top, "logs/a.log", "a log");
        write(&top, "node_modules/m.js", "built");
        write(&top, ".env", "SECRET=1");
        let big = std::fs::File::create(top.join("big.bin")).unwrap();
        big.set_len(TOO_BIG + 1).unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink("big.bin", top.join("link.bin")).unwrap();
        std::fs::create_dir_all(top.join("inside")).unwrap();
        git(&top.join("inside"), &["init", "--quiet"]);
        // Files Banda cannot read, where it runs as no one who reads all:
        // one git ignores, one new and one changed that it does not.
        write(&top, "locked.log", "locked");
        write(&top, "cache.db", "a container's");
        write(&top, "held.txt", "changed");
        #[cfg(unix)]
        for name in ["locked.log", "cache.db", "held.txt"] {
            use std::os::unix::fs::PermissionsExt;
            let locked = std::fs::Permissions::from_mode(0o000);
            std::fs::set_permissions(top.join(name), locked).unwrap();
        }
        let unreadable = std::fs::File::open(top.join("locked.log")).is_err();
        let stashed = git(&top, &["stash", "list", "--format=%H %gs"]);
        let index = std::fs::read(top.join(".git/index")).unwrap();

        let to = root.path().join("folder.bundle");
        let repo = Repo::at(top.clone());
        let (held, _) = bundle(&repo, &to, Vec::new()).await.unwrap();
        let mut out: Vec<_> = (held.left_out.iter())
            .map(|left| (left.path.as_str(), left.why))
            .collect();
        out.sort_by_key(|(path, _)| *path);
        let mut expected = vec![("big.bin", Left::TooBig)];
        if unreadable {
            expected.push(("cache.db", Left::Unreadable));
            expected.push(("held.txt", Left::Unreadable));
        }
        expected.extend([
            ("huge.psd", Left::TooBig),
            ("inside", Left::Submodule),
            ("kept.psd", Left::Lfs),
        ]);
        if unreadable {
            expected.push(("locked.log", Left::Unreadable));
        }
        expected.push(("node_modules/", Left::IgnoredFolder));
        assert_eq!(out, expected);
        assert_eq!(backup_refs(&top), "", "no backup's ref stays");
        assert_eq!(std::fs::read(top.join(".git/index")).unwrap(), index);

        let into = root.path().join("there");
        std::fs::create_dir_all(&into).unwrap();
        let environment = Arc::new(banda_environments::Local);
        unbundle(&to, &into, environment, &held, &[]).await.unwrap();
        let read = |name: &str| std::fs::read_to_string(into.join(name)).unwrap();
        assert_eq!(read("README"), "two");
        assert_eq!(read("new.psd"), "raw psd", "new work under a filter");
        assert_eq!(read("edited.psd"), "edited psd", "and changed work");
        assert!(!into.join("huge.psd").exists());
        assert_eq!(read("secret.sec"), "plain", "under a filter of its own");
        assert_eq!(read("logs/a.log"), "a log", "a file `*.log` ignores");
        assert_eq!(read(".env"), "SECRET=1");
        if unreadable {
            assert_eq!(read("held.txt"), "committed", "as `HEAD` has it");
            assert!(!into.join("cache.db").exists());
        }
        assert!(!into.join("node_modules").exists() && !into.join("big.bin").exists());
        #[cfg(unix)]
        assert_eq!(
            std::fs::read_link(into.join("link.bin")).unwrap(),
            Path::new("big.bin"),
            "a link goes as a link"
        );
        assert_eq!(git(&into, &["stash", "list", "--format=%H %gs"]), stashed);
        assert_eq!(git(&into, &["branch", "--show-current"]).trim(), "main");
    }

    #[tokio::test]
    async fn a_backup_that_fails_leaves_no_ref_and_the_next_sweeps_what_one_that_died_left() {
        let root = tempfile::tempdir().unwrap();
        let top = repository(root.path());
        let repo = Repo::at(top.clone());
        let nowhere = root.path().join("none/folder.bundle");
        assert!(bundle(&repo, &nowhere, Vec::new()).await.is_err());
        assert_eq!(backup_refs(&top), "");

        // A snapshot made long ago is one a backup that died left, with its
        // stashes; one made now is another engine's, at work.
        let tree = git(&top, &["write-tree"]);
        let long_ago = [("GIT_COMMITTER_DATE", "2000-01-01T00:00:00Z")];
        let old = git_with(&top, &["commit-tree", tree.trim(), "-m", "old"], &long_ago);
        let head = git(&top, &["rev-parse", "HEAD"]);
        git(
            &top,
            &["update-ref", "refs/banda/backup/died/snapshot", old.trim()],
        );
        git(
            &top,
            &["update-ref", "refs/banda/backup/died/stash-0", head.trim()],
        );
        git(
            &top,
            &[
                "update-ref",
                "refs/banda/backup/alive/snapshot",
                head.trim(),
            ],
        );
        let to = root.path().join("folder.bundle");
        bundle(&repo, &to, Vec::new()).await.unwrap();
        let left = backup_refs(&top);
        assert!(!left.contains("died") && left.contains("alive"), "{left}");
        let heads = git(&top, &["bundle", "list-heads", &to.display().to_string()]);
        assert!(!heads.contains("refs/banda/backup/died"), "{heads}");
    }

    /// An index of the engine's own that git does not make says why, in
    /// git's words: what a failed backup tells its caller (#2607).
    #[tokio::test]
    async fn an_own_index_git_does_not_make_says_why_in_git_s_words() {
        let root = tempfile::tempdir().unwrap();
        let top = repository(root.path());
        std::fs::write(top.join(".git").join("index"), "no index").unwrap();
        let refused = crate::index::own_index(&Repo::at(top)).await.unwrap_err();
        let said = refused.message;
        assert!(said.contains("git update-index on"), "{said}");
        assert!(
            said.contains("fatal:") && said.contains("index file"),
            "{said}"
        );
    }

    #[tokio::test]
    async fn an_ignored_file_gone_before_it_is_added_is_passed_over() {
        let root = tempfile::tempdir().unwrap();
        let top = repository(root.path());
        write(&top, "here.log", "here");
        let repo = Repo::at(top.clone());
        let (_folder, index) = crate::index::own_index(&repo).await.unwrap();
        carry(&repo, &index, b"gone.log\0here.log\0".to_vec())
            .await
            .unwrap();
        let opts = Opts {
            index: Some(&index),
            ..Opts::default()
        };
        let listed = repo.run(["ls-files"], opts).await.unwrap().text();
        assert!(
            listed.contains("here.log") && !listed.contains("gone.log"),
            "{listed}"
        );
    }

    #[tokio::test]
    async fn an_lfs_file_its_pointer_names_goes_as_the_pointer_though_its_index_entry_is_stale() {
        let root = tempfile::tempdir().unwrap();
        let top = repository(root.path());
        // Committed as LFS commits them, which no filter here does: a
        // pointer in `HEAD`, the bytes it names in the work tree, and an
        // index that knows nothing of the file, as a racy one may not.
        let bytes = "the picture";
        let sha: String = Sha256::digest(bytes)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        let pointer = format!(
            "version https://git-lfs.github.com/spec/v1\noid sha256:{sha}\nsize {}\n",
            bytes.len()
        );
        write(&top, "pointer", &pointer);
        let blob = git(&top, &["hash-object", "-w", "--no-filters", "pointer"]);
        std::fs::remove_file(top.join("pointer")).unwrap();
        for name in ["same.psd", "other.psd"] {
            let cached = format!("100644,{},{name}", blob.trim());
            git(&top, &["update-index", "--add", "--cacheinfo", &cached]);
        }
        git(&top, &["commit", "--quiet", "-m", "pointers"]);
        write(&top, "same.psd", bytes);
        write(&top, "other.psd", "the picture, drawn on");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let run = std::fs::Permissions::from_mode(0o755);
            std::fs::set_permissions(top.join("same.psd"), run).unwrap();
        }

        let to = root.path().join("folder.bundle");
        let (held, _) = bundle(&Repo::at(top.clone()), &to, Vec::new())
            .await
            .unwrap();
        let lfs: Vec<_> = (held.left_out.iter())
            .filter(|left| left.why == Left::Lfs)
            .map(|left| left.path.as_str())
            .collect();
        assert_eq!(lfs, ["edited.psd", "kept.psd", "same.psd"]);
        let snapshot = |name: &str| git(&top, &["show", &format!("{}:{name}", held.snapshot)]);
        assert_eq!(snapshot("same.psd"), pointer, "as its pointer");
        #[cfg(unix)]
        {
            let listed = git(&top, &["ls-tree", &held.snapshot, "same.psd"]);
            assert!(
                listed.starts_with("100755 "),
                "in the work's mode: {listed}"
            );
        }
        assert_eq!(
            snapshot("other.psd"),
            "the picture, drawn on",
            "changed, as its bytes"
        );
    }

    #[tokio::test]
    async fn each_copy_goes_with_its_work_and_lands_on_its_branch_or_detached_and_one_not_made_keeps_its_work_on_a_branch()
     {
        let root = tempfile::tempdir().unwrap();
        let top = repository(root.path());
        let copies = root.path().join("copies");
        let (one, two) = (copies.join("one"), copies.join("two"));
        let at = |folder: &Path| folder.to_str().unwrap().to_owned();
        git(
            &top,
            &["worktree", "add", "--quiet", "-b", "banda/one", &at(&one)],
        );
        git(&top, &["worktree", "add", "--quiet", "--detach", &at(&two)]);
        write(&one, "README", "one's");
        write(&one, "new.txt", "new in one");
        git(&one, &["add", "--all"]);
        git(&one, &["commit", "--quiet", "-m", "one's commit"]);
        write(&one, "new.txt", "changed in one");
        write(&two, "README", "two's");
        let one_head = git(&one, &["rev-parse", "HEAD"]);

        let to = root.path().join("folder.bundle");
        let repo = Repo::at(top.clone());
        let taken = vec![
            ("one".to_owned(), Repo::at(one.clone())),
            ("two".to_owned(), Repo::at(two.clone())),
        ];
        let (held, carried) = bundle(&repo, &to, taken).await.unwrap();
        assert_eq!(backup_refs(&top), "", "no backup's ref stays");
        assert_eq!(git(&one, &["status", "--porcelain"]).trim(), "M new.txt");
        let [(_, one_held), (_, two_held)] = &carried[..] else {
            panic!("two Copies: {carried:?}");
        };
        assert_eq!(one_held.branch.as_deref(), Some("banda/one"));
        assert_eq!(one_held.head, one_head.trim());
        assert_eq!(two_held.branch, None);

        let there = root.path().join("there");
        std::fs::create_dir_all(&there).unwrap();
        let environment: Arc<dyn Environment> = Arc::new(banda_environments::Local);
        // A name that is no branch's is passed over, and says git nothing.
        let mut said = carried.clone();
        let more = "x\ncreate refs/heads/told HEAD\ncreate refs/heads/y";
        said.push((more.to_owned(), one_held.clone()));
        unbundle(&to, &there, environment.clone(), &held, &said)
            .await
            .unwrap();
        assert_eq!(git(&there, &["branch", "--list", "told"]), "");
        let landed = Repo::at(there.clone());
        let home = root.path().join("landed");
        std::fs::create_dir_all(&home).unwrap();
        let (one, two) = (home.join("one"), home.join("two"));
        // Till each Copy is made, its work not committed is on a branch: also
        // where the engine ends before.
        let kept = format!("banda/one-restored-{}", &one_held.snapshot[..8]);
        let shown = git(&there, &["show", &format!("{kept}:new.txt")]);
        assert_eq!(shown, "changed in one");
        // A folder taken: not made, and its work stays there.
        let taken = home.join("taken");
        write(&taken, "someone's.txt", "theirs");
        let refused = unbundle_copy(&landed, &taken, environment.clone(), "one", one_held)
            .await
            .unwrap_err();
        assert!(refused.message.contains(&kept), "{refused:?}");
        let read = |folder: &Path, name: &str| std::fs::read_to_string(folder.join(name)).unwrap();
        assert_eq!(read(&taken, "someone's.txt"), "theirs", "left as it was");
        let shown = git(&there, &["show", &format!("{kept}:new.txt")]);
        assert_eq!(shown, "changed in one");

        // Someone went on from the work of `two` on its branch: it stays.
        let on = format!("refs/heads/banda/two-restored-{}", &two_held.snapshot[..8]);
        let tree = format!("{on}^{{tree}}");
        let more = git(&there, &["commit-tree", &tree, "-p", &on, "-m", "went on"]);
        git(&there, &["update-ref", &on, more.trim()]);

        unbundle_copy(&landed, &one, environment.clone(), "one", one_held)
            .await
            .unwrap();
        unbundle_copy(&landed, &two, environment.clone(), "two", two_held)
            .await
            .unwrap();
        assert_eq!(git(&there, &["rev-parse", &on]), more);
        git(&there, &["update-ref", "-d", &on]);
        let left = git(&there, &["branch", "--list", "banda/*-restored-*"]);
        assert_eq!(left, "", "made, none is left");
        // Laid, its work stays on a branch till the engine's next start; not
        // where someone went on from it.
        let laid = git(&there, &["branch", "--list", "banda/*-laid-*"]);
        let one_laid = format!("banda/one-laid-{}", &one_held.snapshot[..8]);
        assert_eq!(laid.trim(), one_laid);
        git(&there, &["branch", "-D", &one_laid]);
        assert_eq!(
            read(&one, "new.txt"),
            "changed in one",
            "its work not committed"
        );
        assert_eq!(read(&one, "README"), "one's", "and what it committed");
        assert_eq!(git(&one, &["status", "--porcelain"]).trim(), "M new.txt");
        assert_eq!(git(&one, &["branch", "--show-current"]).trim(), "banda/one");
        assert_eq!(read(&two, "README"), "two's");
        assert_eq!(
            git(&two, &["branch", "--show-current"]).trim(),
            "",
            "detached"
        );
        assert_eq!(
            read(&there, "README"),
            "one",
            "the folder's own work is its own"
        );

        // Git takes no branch under one named `banda`: the Copy is made all
        // the same, and one that is not says why its work is on none.
        git(&two, &["checkout", "--quiet", "--detach"]);
        git(&one, &["checkout", "--quiet", "-b", "own"]);
        git(&there, &["branch", "-D", "banda/one"]);
        git(&there, &["branch", "banda"]);
        let refused = unbundle_copy(&landed, &taken, environment.clone(), "two", two_held)
            .await
            .unwrap_err();
        assert!(refused.message.contains("on no branch"), "{refused:?}");
        let again = home.join("again");
        unbundle_copy(&landed, &again, environment, "two", two_held)
            .await
            .unwrap();
        assert_eq!(read(&again, "README"), "two's");
    }

    /// A laid branch someone went on from stays as it is, and so does the
    /// kept one: the same file landed twice may find one (#4897).
    #[tokio::test]
    async fn a_laid_branch_someone_went_on_from_is_not_taken_back() {
        let root = tempfile::tempdir().unwrap();
        let top = repository(root.path());
        let repo = Repo::at(top.clone());
        let snapshot = git(&top, &["rev-parse", "HEAD"]).trim().to_owned();
        let (kept, laid_branch) = (kept_on("one", &snapshot), laid_on("one", &snapshot));
        git(&top, &["branch", &kept, &snapshot]);
        let tree = format!("{snapshot}^{{tree}}");
        let went = git(
            &top,
            &["commit-tree", &tree, "-p", &snapshot, "-m", "went on"],
        );
        git(&top, &["branch", &laid_branch, went.trim()]);
        keep_laid(&repo, "one", &snapshot).await.unwrap();
        assert_eq!(git(&top, &["rev-parse", &laid_branch]).trim(), went.trim());
        assert!(!git(&top, &["branch", "--list", &kept]).trim().is_empty());

        // One at that work already: the kept one goes.
        git(&top, &["branch", "-f", &laid_branch, &snapshot]);
        keep_laid(&repo, "one", &snapshot).await.unwrap();
        assert_eq!(git(&top, &["branch", "--list", &kept]), "");
    }

    /// A Copy a landing did not make, made again from its branch as one
    /// removed by hand, takes the work kept for it, which stays on a branch
    /// till the engine's next start finds the Copy whole; one at another
    /// commit leaves the kept branch as it is (#4897).
    #[tokio::test]
    async fn a_copy_made_again_takes_the_work_its_landing_kept_where_it_is_at_that_commit() {
        let root = tempfile::tempdir().unwrap();
        let top = repository(root.path());
        let one = root.path().join("copies/one");
        let at = one.to_str().unwrap();
        git(&top, &["worktree", "add", "--quiet", "-b", "banda/one", at]);
        write(&one, "README", "one's");
        let taken = vec![("one".to_owned(), Repo::at(one.clone()))];
        let to = root.path().join("folder.bundle");
        let (held, carried) = bundle(&Repo::at(top.clone()), &to, taken).await.unwrap();
        let there = root.path().join("there");
        std::fs::create_dir_all(&there).unwrap();
        let environment: Arc<dyn Environment> = Arc::new(banda_environments::Local);
        unbundle(&to, &there, environment.clone(), &held, &carried)
            .await
            .unwrap();
        let landed = Repo::at(there.clone());
        let snapshot = &carried[0].1.snapshot;
        let kept = format!("banda/one-restored-{}", &snapshot[..8]);
        // A Copy named as one kept, on another snapshot's name, is no Copy
        // of `one`'s.
        let other = "banda/one-restored-00000000";
        git(&there, &["branch", other, &kept]);

        // The engine ended before it was made: its Task makes it again.
        let again = root.path().join("landed/one");
        // As `Repo::copy_again` makes it, but that the test's LFS files
        // pass as they are.
        let to = again.to_str().unwrap();
        let skip = [("GIT_LFS_SKIP_SMUDGE", "1")];
        git_with(
            &there,
            &["worktree", "add", "--quiet", to, "banda/one"],
            &skip,
        );
        laid_again(&landed, &again, environment.clone(), "one", "banda/one")
            .await
            .unwrap();

        let read = std::fs::read_to_string(again.join("README")).unwrap();
        assert_eq!(read, "one's", "its work not committed");
        assert_eq!(git(&again, &["status", "--porcelain"]).trim(), "M README");
        let left = git(&there, &["branch", "--list", "banda/one-restored-*"]);
        assert_eq!(left.trim(), other, "its own is gone, the other's stays");
        let laid = format!("banda/one-laid-{}", &snapshot[..8]);
        let shown = git(&there, &["show", &format!("{laid}:README")]);
        assert_eq!(shown, "one's", "its work stays on a branch till a start");

        // The next start: a Copy a power cut left a file of empty keeps it,
        // and a whole one lets it go.
        let copy = ProjectCopy {
            name: "one".to_owned(),
            folder: again.clone(),
            branch: Some("banda/one".to_owned()),
            base: None,
            from: None,
            made_at: 0,
        };
        let log = tempfile::NamedTempFile::new().unwrap();
        let start = || async {
            let found = laid_before(&landed, vec![copy.clone()]).await;
            sweep_laid(
                landed.clone(),
                found,
                environment.clone(),
                SystemTime::now(),
            )
            .with_subscriber(log_in(&log))
            .await;
            git(&there, &["branch", "--list", &laid])
        };
        assert!(!start().await.trim().is_empty(), "laid just now: it stays");
        // As laid an hour ago: a file a power cut left empty then keeps it,
        // one as laid lets it go, and so does one changed well after.
        let ago = SystemTime::now() - Duration::from_secs(60 * 60);
        let stamp = |name: &str, at: SystemTime| {
            let file = std::fs::OpenOptions::new()
                .write(true)
                .open(again.join(name));
            file.unwrap().set_modified(at).unwrap();
        };
        stamp(".git", ago);
        std::fs::write(again.join("README"), "").unwrap();
        stamp("README", ago);
        assert!(!start().await.trim().is_empty(), "cut short: it stays");
        let said = in_log(&log);
        assert!(said.contains("file=\"README\""), "the log names it: {said}");
        std::fs::write(again.join("README"), "one's").unwrap();
        stamp("README", ago);
        assert_eq!(start().await, "", "as laid: it goes");
        git(&there, &["branch", &laid, snapshot]);
        std::fs::write(again.join("README"), "went on").unwrap();
        assert_eq!(start().await, "", "changed since: it goes");
        git(&there, &["branch", &laid, snapshot]);
        std::fs::remove_file(again.join("README")).unwrap();
        assert_eq!(start().await, "", "taken away since: it goes");
        std::fs::write(again.join("README"), "went on").unwrap();

        // Kept again, and the Copy went on: it stays.
        git(&there, &["branch", &kept, snapshot]);
        git(&again, &["checkout", "--quiet", "--", "README"]);
        git(
            &again,
            &["commit", "--quiet", "--allow-empty", "-m", "went on"],
        );
        let refused = laid_again(&landed, &again, environment, "one", "banda/one")
            .await
            .unwrap_err();
        assert!(refused.message.contains(&kept), "{refused:?}");
        let left = git(&there, &["branch", "--list", &kept]);
        assert!(
            !left.trim().is_empty(),
            "a Copy at another commit keeps it there"
        );
    }
}
