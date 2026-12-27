//! Checkpoints: the Project's work tree as each turn of an Agent's began and
//! as it ended, kept as commits, so the Diff's Turn shows all the turn
//! changed, the shell's work too (ADR 0034, decision 2). As T3 Code's
//! (`docs/research/2026-11-02-t3-code-git-backend.md`, section 5): made
//! through an index of the engine's own, so the Person's index, `HEAD` and
//! branch are never touched, and kept under refs of Banda's own,
//! `refs/banda/checkpoints/<thread>/<turn>/{before,after}`.

use crate::index::{INDEX, UNTRACKED, own_index};
use crate::repo::Repo;
use crate::run::{Failure, Opts};
use banda_kernel::{Event, EventFilter, Listener, ModuleProject, Refusal};
use std::collections::BTreeSet;
use std::path::Path;

/// Where every checkpoint is kept.
const ROOT: &str = "refs/banda/checkpoints";

/// The facts a checkpoint is made or let go on, a Task's turns, which
/// git's `app.toml` declares its listener hears.
const STARTED: &str = "turn.started";
const ENDED: &str = "turn.ended";
const REWOUND: &str = "thread.rewound";
const DELETED: &str = "thread.deleted";
/// A Thread's start, which names the Copy it works in.
const THREAD_STARTED: &str = "thread.started";

/// The name of git's listener of the turns, which the kernel keeps its
/// place in the log by (ADR 0082, decision 6), and its `app.toml` declares
/// what it hears by.
pub const LISTENER: &str = "checkpoints";

/// Which side of a turn a checkpoint is.
#[derive(Clone, Copy)]
pub enum When {
    Before,
    After,
}

/// The ref a turn's checkpoint is kept under. A Thread's and a turn's IDs
/// are the agents module's UUIDs, letters, digits and dashes: anything
/// else is refused, so no name reaches outside Banda's refs.
pub fn reference(thread: &str, turn: &str, side: When) -> Result<String, Refusal> {
    let id = |id: &str| !id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
    if !id(thread) || !id(turn) {
        return Err(Refusal::invalid("A Task or a turn is named by its ID."));
    }
    let side = match side {
        When::Before => "before",
        When::After => "after",
    };
    Ok(format!("{ROOT}/{thread}/{turn}/{side}"))
}

/// The commit a checkpoint is, when it was made.
pub async fn find(repo: &Repo, reference: &str) -> Result<Option<String>, Refusal> {
    let named = format!("{reference}^{{commit}}");
    Ok(repo
        .verified(["rev-parse", "--verify", "--quiet", named.as_str()])
        .await?)
}

/// The work tree as it is now, as a tree: every file but those git
/// ignores. A file a filter driver cleans is in it as the index has it, or
/// not at all, since Banda's own git runs no filter and would keep its
/// bytes as they are on disk (`banda_git_cli`): `filtered` names each.
pub struct Now {
    pub tree: String,
    pub filtered: BTreeSet<Vec<u8>>,
    /// The index of the engine's own the tree was written through, which
    /// goes with its folder.
    pub index: std::path::PathBuf,
    _folder: tempfile::TempDir,
}

/// The work tree as it is now, through an index of the engine's own; none
/// with more untracked files than a diff takes in.
pub async fn now(repo: &Repo) -> Result<Option<Now>, Refusal> {
    let (folder, index) = own_index(repo).await?;
    let Some(filtered) = filtered(repo, &index).await? else {
        return Ok(None);
    };
    let opts = |stdin| Opts {
        index: Some(&index),
        stdin,
        ..Opts::default()
    };
    let add = [
        "add",
        "--all",
        "--pathspec-from-file=-",
        "--pathspec-file-nul",
    ];
    let add = [&INDEX[..], &add].concat();
    repo.run(add, opts(Some(all_but(&filtered)))).await?;
    let tree = repo.run(["write-tree"], opts(None)).await?.text();
    Ok(Some(Now {
        tree,
        filtered,
        index,
        _folder: folder,
    }))
}

/// Keeps the work tree as it is now ([`now`]) under `reference`, as a
/// commit whose parent is `HEAD`, so a later look can tell whether `HEAD`
/// moved. With more untracked files than a diff takes in, none is kept:
/// the turn shows what its tool calls changed.
pub async fn capture(repo: &Repo, reference: &str) -> Result<(), Refusal> {
    let (now, head) = futures::join!(now(repo), repo.head());
    let (now, head) = (now?, head?);
    let Some(Now { tree, .. }) = now else {
        tracing::info!(%reference, "too many untracked or changed files for a checkpoint");
        return Ok(());
    };
    let commit = commit_on(repo, &tree, head.as_deref(), "Banda checkpoint").await?;
    repo.run(["update-ref", reference, &commit], Opts::default())
        .await?;
    Ok(())
}

/// A commit of `tree` on `parent`, by Banda, said `message`: a snapshot
/// of the work tree no branch holds.
pub async fn commit_on(
    repo: &Repo,
    tree: &str,
    parent: Option<&str>,
    message: &str,
) -> Result<String, Failure> {
    let mut commit = vec![
        "-c",
        "user.name=Banda",
        "-c",
        "user.email=banda@users.noreply.banda.so",
        "commit-tree",
        tree,
        "-m",
        message,
    ];
    if let Some(parent) = parent {
        commit.extend(["-p", parent]);
    }
    Ok(repo.run(commit, Opts::default()).await?.text())
}

/// The files untracked, changed or gone against `index` whose `filter`
/// is set or has a value, each read by `check-attr`, as `add` reads an
/// attribute in a pathspec only from git 2.44 on; none when more are
/// untracked than [`UNTRACKED`], or they are more than a git's output
/// holds.
async fn filtered(repo: &Repo, index: &Path) -> Result<Option<BTreeSet<Vec<u8>>>, Failure> {
    let opts = |stdin| Opts {
        index: Some(index),
        stdin,
        ..Opts::default()
    };
    let untracked = ["ls-files", "--others", "--exclude-standard", "-z", "--"];
    let changed = ["ls-files", "--modified", "--deleted", "-z", "--"];
    let (untracked, changed) = futures::join!(
        repo.run(untracked, opts(None)),
        repo.run(changed, opts(None))
    );
    let (untracked, changed) = (untracked?, changed?);
    let named = (untracked.stdout.split(|b| *b == 0))
        .filter(|name| !name.is_empty())
        .count();
    if untracked.truncated || changed.truncated || named > UNTRACKED {
        return Ok(None);
    }
    let names = [untracked.stdout, changed.stdout].concat();
    let opts = Opts {
        index: Some(index),
        ..Opts::default()
    };
    cleaned(repo, opts, names).await
}

/// The ones of `names`, each ended with a NUL, a filter driver cleans, as
/// the attributes say now, read through the index `opts` names; none when
/// they are more than a git's output holds.
pub async fn cleaned(
    repo: &Repo,
    opts: Opts<'_>,
    names: Vec<u8>,
) -> Result<Option<BTreeSet<Vec<u8>>>, Failure> {
    if names.is_empty() {
        return Ok(Some(BTreeSet::new()));
    }
    let opts = Opts {
        stdin: Some(names),
        ..opts
    };
    let check = ["check-attr", "--stdin", "-z", "filter"];
    let said = repo.run(check, opts).await?;
    Ok((!said.truncated).then(|| with_filter(&said.stdout)))
}

/// The files whose `filter` is set or has a value, as `check-attr -z`
/// says each: `<path> NUL filter NUL <value> NUL`. A driver named
/// `unspecified` or `unset` reads as none, as `check-attr` says it so.
fn with_filter(said: &[u8]) -> BTreeSet<Vec<u8>> {
    let fields: Vec<&[u8]> = said.split(|b| *b == 0).collect();
    let (files, _) = fields.as_chunks::<3>();
    (files.iter())
        .filter(|[_, _, value]| !matches!(*value, b"unspecified" | b"unset"))
        .map(|[path, _, _]| path.to_vec())
        .collect()
}

/// The pathspecs, as `--pathspec-file-nul` reads them, of every file but
/// `left`, each named as it is.
pub fn all_but(left: &BTreeSet<Vec<u8>>) -> Vec<u8> {
    let mut pathspecs = b".\0".to_vec();
    for name in left {
        pathspecs.extend_from_slice(b":(exclude,literal)");
        pathspecs.extend_from_slice(name);
        pathspecs.push(0);
    }
    pathspecs
}

/// Lets go of the checkpoints of `turns` of `thread`.
async fn forget(repo: &Repo, thread: &str, turns: &[&str]) -> Result<(), Refusal> {
    if turns.is_empty() {
        return Ok(());
    }
    // A turn begun again after a restart is heard twice, and a ref
    // deleted twice fails the whole batch.
    let mut turns = turns.to_vec();
    turns.sort_unstable();
    turns.dedup();
    let mut deletes = String::new();
    for turn in turns {
        for side in [When::Before, When::After] {
            deletes.push_str(&format!("delete {}\n", reference(thread, turn, side)?));
        }
    }
    update_refs(repo, deletes).await
}

/// Runs `update-ref --stdin` on `lines`: all of them, or none.
pub(crate) async fn update_refs(repo: &Repo, lines: String) -> Result<(), Refusal> {
    let opts = Opts {
        stdin: Some(lines.into_bytes()),
        ..Opts::default()
    };
    repo.run(["update-ref", "--stdin"], opts).await?;
    Ok(())
}

/// Makes or lets go of checkpoints as the agents module's facts are
/// heard, one at a time, until the Project is gone. Each fact is acked
/// once git has handled it, outside the store, whether it kept its
/// checkpoint or not: one heard again after a crash before the ack finds
/// its checkpoint there, and keeps it.
pub async fn follow(mut heard: Listener) {
    loop {
        let event = match heard.next().await {
            Ok(Some(event)) => event,
            Ok(None) => return,
            Err(error) => {
                tracing::warn!(%error, "git stopped hearing the turns");
                return;
            }
        };
        let Some(project) = heard.project() else {
            return;
        };
        if let Err(refusal) = on(&project, &event, heard.late(&event)).await {
            not_kept(&event.kind, &refusal);
        }
        drop(project);
        if let Err(error) = heard.ack_through(event.seq).await {
            tracing::warn!(%error, "git's place among the turns was not kept");
        }
    }
}

/// Logs why a checkpoint was not kept, by its kind: a refusal's words may
/// be git's own, and `run` logged which git failed.
pub(crate) fn not_kept(kind: &str, refusal: &Refusal) {
    tracing::warn!(%kind, refused = ?refusal.code, "a checkpoint was not kept");
}

/// What one fact does to the checkpoints of its Thread; `late`, it was
/// committed while git was not there to hear it.
async fn on(project: &ModuleProject, event: &Event, late: bool) -> Result<(), Refusal> {
    let Some(thread) = &event.subject else {
        return Ok(());
    };
    // A Thread's start is heard only to be read as a turn's is.
    if event.kind == THREAD_STARTED {
        return Ok(());
    }
    // A turn's checkpoints are of the folder its Thread works in: its own
    // Copy, when it has one (ADR 0145). What lets go of them reads the
    // Project's own repository, whose refs every Copy of it shares, as
    // the Copy may be gone by then.
    let works = matches!(event.kind.as_str(), STARTED | ENDED);
    let there = match works {
        true => match works_in(project, event, thread).await? {
            Some(there) => there,
            // Its Copy is gone: there is no tree to keep.
            None => return Ok(()),
        },
        false => project.outside_copy(),
    };
    let Some(repo) = Repo::find(&there).await? else {
        return Ok(());
    };
    match (event.kind.as_str(), turn_of(event)) {
        // A turn run again after a restart keeps how it first began. One
        // that began while git was not there may have changed the tree
        // since, so it has none, as one that began before checkpoints were
        // kept.
        (STARTED, Some(turn)) if !late => {
            let before = reference(thread, turn, When::Before)?;
            if find(&repo, &before).await?.is_none() {
                capture(&repo, &before).await?;
            }
        }
        // A turn that began before checkpoints were kept has none, and one
        // heard ending again keeps how it first ended. One that ended while
        // git was not there, its start kept, gets its end as git is back.
        (ENDED, Some(turn)) => {
            let (before, after) = (
                reference(thread, turn, When::Before)?,
                reference(thread, turn, When::After)?,
            );
            if find(&repo, &before).await?.is_some() && find(&repo, &after).await?.is_none() {
                capture(&repo, &after).await?;
            }
        }
        // The turn and every turn after it left the Thread, and so do
        // their checkpoints.
        (REWOUND, Some(turn)) => {
            let started = started(project, event, thread).await?;
            let turns: Vec<&str> = (started.iter().filter_map(turn_of))
                .skip_while(|each| *each != turn)
                .collect();
            forget(&repo, thread, &turns).await?;
        }
        // Its Person deleted the Thread (ADR 0098, decision 14): every
        // turn of it left the Project, and so does every checkpoint.
        (DELETED, _) => {
            let started = started(project, event, thread).await?;
            let turns: Vec<&str> = started.iter().filter_map(turn_of).collect();
            forget(&repo, thread, &turns).await?;
        }
        _ => {}
    }
    Ok(())
}

/// The Project as `thread` works in it: seen in its Copy, when its start
/// names one (`thread.started`), none when that Copy is gone; else as it
/// is.
async fn works_in(
    project: &ModuleProject,
    event: &Event,
    thread: &str,
) -> Result<Option<ModuleProject>, Refusal> {
    let copy = started_in(project, event.module.clone().into(), thread).await?;
    Ok(match copy {
        Some(name) => project.in_copy(&name).ok(),
        None => Some(project.outside_copy()),
    })
}

/// The Copy `thread` started in, by its name, as its start says
/// (`thread.started` of `module`); none for one that works in its
/// Project's folder.
pub async fn started_in(
    project: &ModuleProject,
    module: Option<String>,
    thread: &str,
) -> Result<Option<String>, Refusal> {
    let filter = EventFilter {
        module,
        subject: Some(thread.to_owned()),
        kinds: Some(vec![THREAD_STARTED.into()]),
    };
    let started = project.events_after(0, filter, 1).await?;
    Ok(started
        .first()
        .and_then(|fact| fact.payload["copy"].as_str())
        .map(str::to_owned))
}

/// Whether a turn runs now of any Thread that started in the Copy
/// `copy`, as a fork works where its source does: the newest its facts
/// say of it is that a turn began.
pub async fn runs_in(
    project: &ModuleProject,
    module: Option<String>,
    copy: &str,
) -> Result<bool, Refusal> {
    let filter = EventFilter {
        module: module.clone(),
        subject: None,
        kinds: Some(vec![THREAD_STARTED.into()]),
    };
    let started = project.events_after(0, filter, usize::MAX).await?;
    let threads = (started.iter())
        .filter(|fact| fact.payload["copy"].as_str() == Some(copy))
        .filter_map(|fact| fact.subject.clone());
    for thread in threads {
        let filter = EventFilter {
            module: module.clone(),
            subject: Some(thread),
            kinds: Some(vec![STARTED.into(), ENDED.into(), DELETED.into()]),
        };
        let newest = project.event_before(i64::MAX, filter).await?;
        if newest.is_some_and(|fact| fact.kind == STARTED) {
            return Ok(true);
        }
    }
    Ok(false)
}

/// The facts of each turn of `thread` that began, the first first, from
/// the log `event` is in.
async fn started(
    project: &ModuleProject,
    event: &Event,
    thread: &str,
) -> Result<Vec<Event>, Refusal> {
    let filter = EventFilter {
        module: event.module.clone().into(),
        subject: Some(thread.to_owned()),
        kinds: Some(vec![STARTED.into()]),
    };
    Ok(project.events_after(0, filter, usize::MAX).await?)
}

/// The turn a turn's fact names.
fn turn_of(event: &Event) -> Option<&str> {
    event.payload["turn"].as_str()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_checkpoint_adds_all_but_each_file_whose_filter_is_set_or_has_a_value() {
        let said = b"b.lfs\0filter\0lfs\0a.txt\0filter\0unspecified\0\
            raw\0filter\0unset\0*.lfs\0filter\0set\0b.lfs\0filter\0lfs\0";
        let left = with_filter(said);
        assert_eq!(
            all_but(&left),
            b".\0:(exclude,literal)*.lfs\0:(exclude,literal)b.lfs\0"
        );
        assert_eq!(all_but(&with_filter(b"")), b".\0");
    }

    #[test]
    fn a_checkpoint_is_named_only_by_ids() {
        assert_eq!(
            reference("t-1", "u-2", When::After).unwrap(),
            "refs/banda/checkpoints/t-1/u-2/after"
        );
        for bad in ["", "../x", "a/b", "a b", "a^"] {
            assert!(reference(bad, "u", When::Before).is_err());
            assert!(reference("t", bad, When::Before).is_err());
        }
    }
}
