//! A Project's Copies (ADR 0145): folders made from the Project's, each
//! for one Task to work in apart. The Project keeps them in its manifest,
//! and a call may name one, by its name: its module then sees the Copy's
//! folder as the Project's ([`ModuleProject::folder`](crate::ModuleProject)).
//!
//! What makes and removes a Copy is a port, [`Copier`], as where a
//! Project's programs run is one: git's worktree is the first, and the
//! kernel knows no git.

use crate::{Environment, Refusal};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use ts_rs::TS;

/// Where the Copies' folders go, under the root, beside the scratch
/// Projects': `copies/<project>/<name>` (ADR 0145, decision 3).
pub(crate) const COPIES: &str = "copies";

/// The most a Copy's name holds.
const NAME_MOST: usize = 48;

/// A Copy of a Project's folder (the glossary's Copy).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ProjectCopy {
    /// Its name, its Project's own for it, which a call names it by:
    /// `quiet-sounds-3f2a`. It stays.
    pub name: String,
    #[ts(type = "string")]
    pub folder: PathBuf,
    /// The branch made with it, where its Copier makes one. Whoever works
    /// in it may rename the branch: this is what it was made as.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub branch: Option<String>,
    /// The commit it was made from.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base: Option<String>,
    /// What that commit was the tip of, as `origin/main`.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
    /// When it was made, in ms since the epoch.
    #[ts(type = "number")]
    pub made_at: i64,
}

/// What a [`Copier`] says of the Copy it made.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Made {
    pub branch: Option<String>,
    pub base: Option<String>,
    pub from: Option<String>,
}

/// What removing a Copy would lose: work that is nowhere else.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Lost {
    /// Files changed or new, and not committed.
    pub changed: u32,
    /// Commits that are on no other branch and no remote.
    pub commits: u32,
}

impl Lost {
    /// Whether nothing would be lost.
    pub fn nothing(self) -> bool {
        self == Lost::default()
    }

    /// It, in plain words: "3 files changed, not committed, and 2 commits
    /// that are nowhere else".
    pub fn words(self) -> String {
        let changed = match self.changed {
            0 => None,
            1 => Some("1 file changed, not committed".to_owned()),
            n => Some(format!("{n} files changed, not committed")),
        };
        let commits = match self.commits {
            0 => None,
            1 => Some("1 commit that is nowhere else".to_owned()),
            n => Some(format!("{n} commits that are nowhere else")),
        };
        match (changed, commits) {
            (Some(changed), Some(commits)) => format!("{changed}, and {commits}"),
            (Some(said), None) | (None, Some(said)) => said,
            (None, None) => "nothing".to_owned(),
        }
    }
}

/// A Project's folder as its file's `folder.bundle` holds it (ADR 0184,
/// decision 2): every ref of its repository, and its work not committed
/// as a snapshot commit on `head`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Bundled {
    /// The branch checked out; none for a `HEAD` detached.
    pub branch: Option<String>,
    /// The commit checked out.
    pub head: String,
    /// The commit that holds the work not committed: `head`'s child.
    pub snapshot: String,
    /// Its remotes, each by its name and the address it fetches from,
    /// which a bundle does not hold.
    pub remotes: Vec<(String, String)>,
    /// Its stashes, the newest first, each by its commit and what it says.
    #[serde(default)]
    pub stashes: Vec<(String, String)>,
    /// What stayed out of it, each said by its path.
    pub left_out: Vec<LeftOut>,
}

/// What stayed out of a Project's file, and why: said to the Person as it
/// is made, never left to the log.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
#[ts(export)]
pub struct LeftOut {
    /// Its path in the folder, a folder's ending in `/`.
    pub path: String,
    pub why: Left,
}

/// Why a machine with no [`Copier`] that bundles refuses a file's folder.
pub(crate) const UNBUNDLES_NONE: &str = "This machine unbundles no Project's folder.";

/// Why something stayed out of a Project's file.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum Left {
    /// The Project's folder, said by its path: it is no repository with a
    /// commit, whose files this Banda does not carry yet (#2949).
    Folder,
    /// A Copy of the Project's folder, said by its name, whose folder was
    /// not there or no repository: its branch is in the file, its work not
    /// committed is not (#3052).
    Copy,
    /// A folder git ignores, as `node_modules/`: a build makes it again.
    IgnoredFolder,
    /// A file too big to carry: one git ignores, or work under a filter
    /// that goes as its committed version.
    TooBig,
    /// A repository inside the folder, a submodule or not: the file holds
    /// the commit it is at, which comes from its own remote.
    Submodule,
    /// A file git LFS keeps: the file holds its pointer, and its contents
    /// come from the LFS remote. Contents committed and not pushed there
    /// are on this machine alone: push them before the file leaves it.
    Lfs,
    /// A file Banda could not read, as one another user owns: one git
    /// tracks goes as its last commit has it, a new one not at all.
    Unreadable,
}

/// What makes and removes Copies of a folder: git's worktree, for a
/// repository's. `of` is the Project's own folder, and `environment` where
/// its programs run.
#[async_trait::async_trait]
pub trait Copier: Send + Sync + 'static {
    /// Local metadata whose creation, replacement or removal can change
    /// the source. The kernel watches its parent folders before reading.
    fn source_files(&self, _of: &Path) -> Vec<PathBuf> {
        Vec::new()
    }

    /// An opaque key shared by folders with the same source, for display
    /// only. A folder without a known source stands alone.
    async fn source(&self, _of: &Path) -> Option<String> {
        None
    }

    /// Whether it makes Copies of `of`, or why not in plain words, as for
    /// a folder that is no git repository: what a new Task's start says
    /// before anyone asks for one.
    async fn takes(&self, of: &Path, environment: Arc<dyn Environment>) -> Result<(), Refusal>;

    /// Makes a Copy of `of` named `name` in `folder`, which is not there.
    /// It refuses a folder it cannot copy, saying why in plain words.
    async fn make(
        &self,
        of: &Path,
        environment: Arc<dyn Environment>,
        folder: &Path,
        name: &str,
    ) -> Result<Made, Refusal>;

    /// Makes `copy`'s folder again, which is not there, as one removed by
    /// hand: its branch checked out in it as it was last committed. It
    /// refuses when its branch is gone too, saying why in plain words.
    async fn again(
        &self,
        of: &Path,
        environment: Arc<dyn Environment>,
        copy: &ProjectCopy,
    ) -> Result<(), Refusal>;

    /// What removing `copy` would lose.
    async fn lost(
        &self,
        copy: &ProjectCopy,
        environment: Arc<dyn Environment>,
    ) -> Result<Lost, Refusal>;

    /// Removes `copy`'s folder, with what is in it; `all`, with what was
    /// only there too, as commits on its branch alone.
    async fn remove(
        &self,
        of: &Path,
        environment: Arc<dyn Environment>,
        copy: &ProjectCopy,
        all: bool,
    ) -> Result<(), Refusal>;

    /// Writes the repository `of` is the top of to `to`, one bundle of
    /// every ref, its work not committed too, and that of each of `copies`
    /// it takes, and says what stayed out: the folder's, then each Copy's
    /// by its name. The folders, their indexes and their refs are left as
    /// they were.
    async fn bundle(
        &self,
        of: &Path,
        environment: Arc<dyn Environment>,
        to: &Path,
        copies: &[ProjectCopy],
    ) -> Result<(Bundled, Vec<(String, Bundled)>), Refusal> {
        let _ = (of, environment, to, copies);
        Err(Refusal::invalid(
            "This machine bundles no Project's folder.",
        ))
    }

    /// Makes `into`, an empty folder, the one `held` says `from` was
    /// bundled from: its branch at its commit, its work not committed on
    /// top, and its remotes. The work not committed of each Copy it
    /// `carried` is on a branch of its own there, till that one is made
    /// ([`Copier::unbundle_copy`]).
    async fn unbundle(
        &self,
        from: &Path,
        into: &Path,
        environment: Arc<dyn Environment>,
        held: &Bundled,
        carried: &[(String, Bundled)],
    ) -> Result<(), Refusal> {
        let _ = (from, into, environment, held, carried);
        Err(Refusal::invalid(UNBUNDLES_NONE))
    }

    /// Makes `copy` of the repository `of` is the top of, unbundled from a
    /// Project's file, in its folder, which is not there: at the commit
    /// `held` says, its work not committed on top, and off the branch it was
    /// on since. One it cannot make keeps it there, and the refusal names
    /// that branch.
    async fn unbundle_copy(
        &self,
        of: &Path,
        environment: Arc<dyn Environment>,
        copy: &ProjectCopy,
        held: &Bundled,
    ) -> Result<(), Refusal> {
        let _ = (of, environment, copy, held);
        Err(Refusal::invalid(UNBUNDLES_NONE))
    }
}

/// What every Project makes its Copies with, and where.
#[derive(Clone)]
pub(crate) struct Copies {
    pub copier: Option<Arc<dyn Copier>>,
    /// `copies/` under the root.
    pub root: PathBuf,
}

/// A Copy's name from `words`, as a Task's first message, and `id`, as its
/// Task's: the first words in plain letters, then four characters of the
/// ID. `quiet-sounds-3f2a`; `copy-3f2a` when the words have no letter this
/// keeps.
pub fn named(words: &str, id: &str) -> String {
    let mut name = String::new();
    for word in words.split(|c: char| !c.is_ascii_alphanumeric()) {
        if word.is_empty() {
            continue;
        }
        if name.len() + word.len() + 1 > NAME_MOST - 5 || name.matches('-').count() >= 3 {
            break;
        }
        if !name.is_empty() {
            name.push('-');
        }
        name.push_str(&word.to_ascii_lowercase());
    }
    if name.is_empty() {
        name.push_str("copy");
    }
    let tail: String = (id.chars().rev())
        .filter(char::is_ascii_alphanumeric)
        .take(4)
        .collect();
    let tail: String = tail.chars().rev().collect();
    match tail.is_empty() {
        true => name,
        false => format!("{name}-{}", tail.to_ascii_lowercase()),
    }
}

/// `name`, if it may be a Copy's: plain lower letters, digits and hyphens,
/// so it is a folder's name and a branch's on every system.
pub(crate) fn checked(name: &str) -> Result<&str, Refusal> {
    let plain = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-';
    let fits = !name.is_empty()
        && name.len() <= NAME_MOST
        && name.chars().all(plain)
        && !name.starts_with('-')
        && !name.ends_with('-');
    match fits {
        true => Ok(name),
        false => Err(Refusal::invalid(format!(
            "A Copy's name is lower letters, digits and hyphens, {NAME_MOST} at most, not {name:?}."
        ))),
    }
}

/// The folder of a Project's Copies under `root`: its folder's name and
/// eight characters of its ID, so two Projects never share one.
pub(crate) fn home(root: &Path, project_folder: &Path, id: &str) -> PathBuf {
    let base = project_folder
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    let base = named(&base, "");
    root.join(format!("{base}-{}", tail(id)))
}

/// The eight characters of a Project's ID its Copies' folder ends in.
fn tail(id: &str) -> String {
    let tail: String = id.chars().filter(char::is_ascii_alphanumeric).collect();
    tail[tail.len().saturating_sub(8)..].to_owned()
}

/// The name of the Copy of `project` that `folder` is in, under the
/// Banda folder `root`; none outside its Copies. A Harness's shells, whose
/// pass names no Copy, say by it where they run (ADR 0145, decision 10).
pub fn copy_at(root: &Path, project: crate::ProjectId, folder: &Path) -> Option<String> {
    let copies = dunce::canonicalize(root.join(COPIES)).ok()?;
    let folder = dunce::canonicalize(folder).ok()?;
    let mut parts = folder.strip_prefix(copies).ok()?.components();
    let home = parts.next()?.as_os_str().to_str()?;
    let ours = home.ends_with(&format!("-{}", tail(&project.to_string())));
    let name = parts.next()?.as_os_str().to_str()?;
    ours.then(|| name.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_in_a_copy_of_its_project_names_it_and_any_other_names_none() {
        let root = tempfile::tempdir().unwrap();
        let project: crate::ProjectId = "01a24c5f-413a-72f1-8ca7-247d78244e74".parse().unwrap();
        let copy = root.path().join("copies/work-78244e74/quiet-sounds-3f2a");
        std::fs::create_dir_all(copy.join("src")).unwrap();
        let other = root.path().join("copies/docs-11112222/quiet-sounds-3f2a");
        std::fs::create_dir_all(&other).unwrap();
        let named = Some("quiet-sounds-3f2a".to_owned());
        assert_eq!(copy_at(root.path(), project, &copy), named);
        assert_eq!(copy_at(root.path(), project, &copy.join("src")), named);
        assert_eq!(copy_at(root.path(), project, &other), None);
        let home = root.path().join("copies/work-78244e74");
        assert_eq!(copy_at(root.path(), project, &home), None);
        assert_eq!(copy_at(root.path(), project, root.path()), None);
    }

    #[test]
    fn a_copys_name_is_its_first_words_and_four_of_its_id() {
        let id = "01a23970-30b0-766a-a733-ca67de6a3f2a";
        assert_eq!(
            named("Quiet the sounds, please", id),
            "quiet-the-sounds-please-3f2a"
        );
        assert_eq!(
            named("Fix  blank/window on reload now", id),
            "fix-blank-window-on-3f2a"
        );
        // No letter it keeps: Russian, or nothing.
        assert_eq!(named("сделать тихо", id), "copy-3f2a");
        assert_eq!(named("", ""), "copy");
        let long = named(&"word ".repeat(40), id);
        assert!(long.len() <= NAME_MOST, "{long}");
        for name in [named("Quiet sounds", id), long] {
            assert!(checked(&name).is_ok(), "{name}");
        }
    }

    #[test]
    fn a_copys_name_is_a_folders_and_a_branchs_on_every_system() {
        for bad in [
            "",
            "A",
            "a b",
            "a/b",
            "../x",
            "-a",
            "a-",
            "é",
            &"a".repeat(49),
        ] {
            assert!(checked(bad).is_err(), "{bad:?}");
        }
        assert!(checked("quiet-sounds-3f2a").is_ok());
    }

    #[test]
    fn what_would_be_lost_reads_in_plain_words() {
        let lost = |changed, commits| Lost { changed, commits }.words();
        assert_eq!(lost(3, 0), "3 files changed, not committed");
        assert_eq!(lost(0, 1), "1 commit that is nowhere else");
        assert_eq!(
            lost(1, 2),
            "1 file changed, not committed, and 2 commits that are nowhere else"
        );
    }

    #[test]
    fn each_projects_copies_have_a_folder_of_their_own() {
        let root = Path::new("/home/p/Banda/copies");
        let id = "01a23931-3c5b-769c-a39f-10bd1bf3877b";
        assert_eq!(
            home(root, Path::new("/work/code/banda"), id),
            root.join("banda-1bf3877b")
        );
        assert_eq!(home(root, Path::new("/"), id), root.join("copy-1bf3877b"));
    }
}
