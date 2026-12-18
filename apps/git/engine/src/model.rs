//! The git module's words on the wire.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use ts_rs::TS;

/// The Project's folder as git sees it, as `git.status` answers.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "git/")]
pub struct Status {
    /// The Project's event position as this was read: a Pane follows the
    /// events after it, and reads this again after a turn ends.
    #[ts(type = "number")]
    pub at: i64,
    /// Whether the folder is in a git repository; the rest is empty when
    /// it is not.
    pub repo: bool,
    /// Why git will not read the repository the folder is in, in plain
    /// words, as when another user owns it; `repo` is false then, and no
    /// other method works either.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub problem: Option<String>,
    /// Git is not installed, and Agent setup installs it: `problem` says
    /// so, and the window offers its Set up (#3361). An engine from before
    /// says none.
    #[ts(optional, as = "Option<bool>")]
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub set_up: bool,
    /// The branch checked out; none when `HEAD` is detached.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub branch: Option<String>,
    /// The commit `HEAD` is; none before the first commit.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub head: Option<String>,
    /// The branch's upstream, as `origin/main`: only one under the
    /// branch's own name, as a push makes it. One it only started from, as
    /// a Copy's `origin/main`, is none here.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub upstream: Option<String>,
    /// How many commits the branch has that its upstream does not, as git
    /// last fetched it; with an upstream only.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ahead: Option<u32>,
    /// How many commits its upstream has that the branch does not.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub behind: Option<u32>,
    /// The remote pushed to when the branch has no upstream: `origin`, or
    /// else the first; none when the repository has no remote.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remote: Option<String>,
    /// The repository's default branch, as `main`: `origin/HEAD`'s, or
    /// `main`, or `master`, the first that is there.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_branch: Option<String>,
    /// How many commits `HEAD` has that the default branch does not, the
    /// remote's copy of it first: for a branch with no upstream, whose
    /// Push has nothing to push without them. None when it has an
    /// upstream, or there is no default to count from.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ahead_of_default: Option<u32>,
    /// What changed against `HEAD`, in the index and the work tree, by
    /// path.
    pub files: Vec<Changed>,
    /// The lines added in all of them, an untracked file's too.
    pub added: u32,
    /// The lines removed in all of them.
    pub removed: u32,
}

/// A file that changed against `HEAD`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "git/")]
pub struct Changed {
    /// From the repository's top, with `/` between names; each untracked
    /// file of its own. A repository inside it ends with `/`.
    pub path: String,
    /// Where a renamed file was.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub old_path: Option<String>,
    pub status: Change,
    /// Whether its change is in the index: all of it (`true`), none of it
    /// (`false`), or a part (none).
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub staged: Option<bool>,
    /// Lines added: an untracked file's every line; 0 for a binary file,
    /// and for an untracked one past 1 MiB or when there are more than
    /// 5000 of them.
    pub added: u32,
    /// Lines removed.
    pub removed: u32,
}

/// How a file changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "git/")]
pub enum Change {
    Added,
    Modified,
    Deleted,
    Renamed,
    /// Not in the index, nor ignored.
    Untracked,
    /// Both sides of a merge changed it, and it waits to be resolved.
    Conflicted,
}

/// What a diff compares (ADR 0034, decision 2).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[ts(export, export_to = "git/")]
pub enum Scope {
    /// The work tree, untracked files too, against where the branch left
    /// `base`: the default branch when none is given ("Automatic").
    Changes {
        #[ts(optional)]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        base: Option<String>,
    },
    /// The work tree, untracked files too, against `HEAD`.
    Uncommitted,
    /// The work tree, untracked files too, against the index: what is not
    /// staged yet, as the Codex app's.
    Unstaged,
    /// The index against `HEAD`: what a commit would take.
    Staged,
    /// One commit against its first parent; the first commit against
    /// nothing. One the folder lacks is fetched from `from` first.
    Commit {
        sha: String,
        #[ts(optional)]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        from: Option<String>,
    },
    /// What `head` changed since it left `base`, as a pull request's
    /// files show it (`base...head`; ADR 0154, decision 4). Commits the
    /// folder lacks are fetched from `from` first.
    Compare {
        base: String,
        head: String,
        #[ts(optional)]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        from: Option<String>,
    },
    /// What a turn of an Agent's changed: the work tree as the turn began
    /// against how it ended, or against now while it runs. Only a turn
    /// with a checkpoint has it.
    Turn { thread: String, turn: String },
}

/// What `git.diff` is asked.
#[derive(Clone, Debug, Deserialize, TS, schemars::JsonSchema)]
#[ts(export, export_to = "git/")]
pub struct DiffAsk {
    pub scope: Scope,
    /// Changes in whitespace alone are no changes (`--ignore-all-space`).
    #[serde(default)]
    #[ts(as = "Option<bool>", optional)]
    pub ignore_whitespace: bool,
    /// Only these files, by their path or where they were before a rename:
    /// their lines and patch alone, each patch cut at 1 MiB, as a Pane
    /// loads a file it shows.
    #[serde(default)]
    #[ts(optional)]
    pub files: Option<Vec<String>>,
}

/// A diff: every file it holds, and its patch.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "git/")]
pub struct Diff {
    /// The Project's event position as this was read: a Pane follows the
    /// events after it, and reads this again after a turn ends.
    #[ts(type = "number")]
    pub at: i64,
    /// What Changes compared against: the base and where the branch left
    /// it. None for the other scopes, or when no base was found and the
    /// work tree was compared with `HEAD`.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base: Option<Base>,
    /// On a full Staged comparison with changes, pass as `files: { staged }`
    /// to `git.prompt` and `git.act` to take just this selection.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub staged: Option<String>,
    /// Every file that changed, whole even when the patch is cut; without
    /// untracked files when there are more than 5000 of them.
    pub files: Vec<FileDiff>,
    /// A unified diff with `a/` and `b/` prefixes, as git prints it.
    pub patch: String,
    /// The patch was cut, after the last file that fit in 120 000 bytes or
    /// at 1 MiB of a file asked by name; or untracked files were left out.
    pub truncated: bool,
}

/// The base Changes compared against.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "git/")]
pub struct Base {
    /// The ref, as `main` or `origin/main`.
    pub name: String,
    /// The commit where the branch left it: their merge base.
    pub sha: String,
}

/// One file of a diff, as `--numstat` counts it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "git/")]
pub struct FileDiff {
    pub path: String,
    /// Where a renamed file was.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub old_path: Option<String>,
    pub added: u32,
    pub removed: u32,
    /// Git compares it as bytes, not lines: both counts are 0.
    pub binary: bool,
}

/// What `git.refs` is asked.
#[derive(Clone, Debug, Default, Deserialize, TS, schemars::JsonSchema)]
#[ts(export, export_to = "git/")]
pub struct RefsAsk {
    /// Only the branches whose name holds it, in any case.
    #[serde(default)]
    #[ts(optional)]
    pub query: Option<String>,
}

/// SHAs a reply writes bare, as `4c69e82`, asked of the Project's
/// repository (ADR 0154, decision 1).
#[derive(Clone, Debug, Default, Deserialize, TS, schemars::JsonSchema)]
#[ts(export, export_to = "git/")]
pub struct NamedAsk {
    /// Each seven characters or more, hexadecimal.
    pub shas: Vec<String>,
}

/// A branch, here or on a remote.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "git/")]
pub struct Ref {
    /// `main`, or `origin/main` for a remote's.
    pub name: String,
    pub remote: bool,
    /// The branch checked out.
    pub current: bool,
    /// The default branch, or a remote's copy of it.
    pub default: bool,
}

/// What `git.commits` is asked.
#[derive(Clone, Debug, Default, Deserialize, TS, schemars::JsonSchema)]
#[ts(export, export_to = "git/")]
pub struct CommitsAsk {
    /// The ref the branch left; the default branch when none is given.
    #[serde(default)]
    #[ts(optional)]
    pub base: Option<String>,
}

/// A commit on the branch.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "git/")]
pub struct Commit {
    pub sha: String,
    /// Its sha as short as git keeps it unique.
    pub short: String,
    /// Its message's first line, at most 300 characters.
    pub subject: String,
    pub author: String,
    /// When it was committed, in seconds since 1970.
    #[ts(type = "number")]
    pub time: i64,
}

/// What `git.contents` is asked: a file of a diff.
#[derive(Clone, Debug, Deserialize, TS, schemars::JsonSchema)]
#[ts(export, export_to = "git/")]
pub struct ContentsAsk {
    pub scope: Scope,
    pub path: String,
    /// Where it was before a rename: the old side is read there.
    #[serde(default)]
    #[ts(optional)]
    pub old_path: Option<String>,
}

/// A file's text before and after, to show the lines a diff leaves out.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "git/")]
pub struct Contents {
    /// Before: none when the file was not there.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub old: Option<String>,
    /// After: none when it is gone.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub new: Option<String>,
    /// A side is binary or past 1 MiB, and neither is sent.
    pub too_large: bool,
}

/// What `git.stage`, `git.unstage` and `git.revert` change: files whole,
/// or the lines of one hunk of one file. Stage and revert take the work
/// tree against the index (Unstaged); unstage the index against `HEAD`
/// (Staged).
#[derive(Clone, Debug, Deserialize, TS, schemars::JsonSchema)]
#[ts(export, export_to = "git/")]
pub struct ChangeAsk {
    /// The files, by their path from the top; a renamed one by where it
    /// was too.
    pub files: Vec<String>,
    /// Only these lines of the one file in `files`.
    #[serde(default)]
    #[ts(optional)]
    pub hunk: Option<HunkAsk>,
    /// Each file's objects as the Diff drew it, by path: a revert of
    /// files whole changes nothing when one is no longer so, as a hunk's
    /// does. None to check is empty.
    #[serde(default)]
    #[ts(as = "Option<BTreeMap<String, Objects>>", optional)]
    pub ids: BTreeMap<String, Objects>,
}

/// A file's objects from its patch's `index` line, as short as the patch
/// has them: the index's (`old_id`) and the work tree's (`new_id`), all
/// zeros where it is not.
#[derive(Clone, Debug, Deserialize, TS, schemars::JsonSchema)]
#[ts(export, export_to = "git/")]
pub struct Objects {
    pub old_id: String,
    pub new_id: String,
}

/// A hunk of a file as the Diff drew it: its lines on either side, and
/// the file's objects from the patch's `index` line, so that nothing is
/// changed when the file has changed since. What changed in these lines
/// is taken, whitespace too, though the Diff hid it.
#[derive(Clone, Debug, Deserialize, TS, schemars::JsonSchema)]
#[ts(export, export_to = "git/")]
pub struct HunkAsk {
    pub old_start: u32,
    pub old_lines: u32,
    pub new_start: u32,
    pub new_lines: u32,
    /// The file's object before and after, as short as the patch has it.
    pub old_id: String,
    pub new_id: String,
}

/// What `git.act` does at once, as T3 Code's git button: each step after
/// the one before it succeeded.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "git/")]
pub enum Action {
    Commit,
    Push,
    CommitPush,
    Pull,
}

/// A list takes whole files. An index selection takes only staged changes.
#[derive(Clone, Debug, Deserialize, TS, schemars::JsonSchema)]
#[serde(untagged)]
#[ts(export, export_to = "git/")]
pub enum CommitFiles {
    Paths(Vec<String>),
    Staged { staged: String },
}

/// What `git.act` is asked.
#[derive(Clone, Debug, Deserialize, TS, schemars::JsonSchema)]
#[ts(export, export_to = "git/")]
pub struct ActAsk {
    pub action: Action,
    /// The commit's message: its first line the subject, the rest its
    /// body.
    #[serde(default)]
    #[ts(optional)]
    pub message: Option<String>,
    /// Whole paths from the top (others unstaged first), or the staged
    /// selection from `git.diff`. Every change when omitted.
    #[serde(default)]
    #[ts(optional)]
    pub files: Option<CommitFiles>,
    /// A branch made from here and switched to first, the changes taken
    /// along, for the commit and the push.
    #[serde(default)]
    #[ts(optional)]
    pub branch: Option<String>,
    /// The Thread whose card asks: as each step is done, its Agent hears
    /// what changed (`git.acted`).
    #[serde(default)]
    #[ts(optional)]
    pub thread: Option<String>,
}

/// The fact `git.acted`, about a Thread: a step its card asked for was
/// done, as a commit, a push, a pull or a switch, which its Agent reads
/// before its next message.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "git/")]
pub struct Acted {
    pub thread: String,
    /// What changed, in a sentence: `Committed 2 files on main: “Add
    /// multiply” (a1b2c3d).`
    pub notice: String,
}

banda_kernel::facts! {
    /// What the git module writes: a step a Task's card asked for was done.
    pub enum Fact in "git/", version 1 {
        #[serde(rename = "git.acted")]
        Acted(Acted),
    }
}

/// What `git.act` says as it goes: a step, a hook and what it prints,
/// then how it ended.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[ts(export, export_to = "git/")]
pub enum Progress {
    /// A step begins.
    Step { step: Step },
    /// A hook begins, as `pre-commit`.
    Hook { name: String },
    /// A line git or its hook wrote, its credentials taken out.
    Line { line: String },
    /// All of it was done.
    Done { done: Done },
    /// A step failed, and the ones after it were not done.
    Failed { message: String },
}

/// A step of `git.act`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "git/")]
pub enum Step {
    Branching,
    Committing,
    Pushing,
    Pulling,
}

/// How `git.act` ended, as its button says it for ten seconds.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "git/")]
pub struct Done {
    /// As `Committed and pushed a1b2c3d to origin/main`.
    pub title: String,
    /// As the commit's subject.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
}

/// What `git.folder_for` is asked: commits of the folder a Thread moves
/// from, each named whole, and whether it works in a Copy there.
#[derive(Clone, Debug, Deserialize, TS, schemars::JsonSchema)]
#[ts(export, export_to = "git/")]
pub struct FolderAsk {
    #[serde(default)]
    pub commits: Vec<String>,
    /// The Thread works in a Copy where it leaves (ADR 0145).
    #[serde(default)]
    #[ts(as = "Option<bool>", optional)]
    pub copied: bool,
}

/// Why a Thread's work goes into a Copy of the folder it moves to (ADR
/// 0150, decision 1).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "git/")]
pub enum IntoCopy {
    /// It worked in a Copy where it left.
    Had,
    /// This folder has changes of its own, or a command of Banda's writes
    /// in it now.
    Busy,
    /// Its Project starts its Tasks in Copies.
    Starts,
}

/// What a Project's folder is to a move (ADR 0116, decision 8).
#[derive(Clone, Debug, Serialize, Deserialize, TS)]
#[ts(export, export_to = "git/")]
pub struct FolderFor {
    /// Whether it is a git repository.
    pub git: bool,
    /// Whether nothing in it is changed and not committed, and no command
    /// of Banda's writes in it now. A carrier reads `into_copy` for what
    /// it means to a move; this, only of an older engine (grace, #2453).
    pub free: bool,
    /// `HEAD` and the commits before it on its own line, the newest
    /// first, then its remotes' branches, as commits: what a folder it
    /// moves to is asked for.
    pub tips: Vec<String>,
    /// The commits asked for that it has.
    pub has: Vec<String>,
    /// Whether what starts in its Project starts in a Copy (ADR 0145,
    /// decision 1); read as `free` is.
    #[serde(default)]
    pub in_copy: bool,
    /// Where a Thread's work goes here, when it goes, as it has some of
    /// `commits`: into a Copy of this folder, and why; none for the folder
    /// itself. The one rule both the window's look and the carrier read.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub into_copy: Option<IntoCopy>,
}

/// What `git.pack_folder` is asked: the move, the Thread whose snapshot
/// it keeps, and the commits the other machine has.
#[derive(Clone, Debug, Deserialize, TS, schemars::JsonSchema)]
#[ts(export, export_to = "git/")]
pub struct PackFolder {
    #[serde(rename = "move")]
    pub id: String,
    pub thread: String,
    #[serde(default)]
    pub have: Vec<String>,
}

/// What `git.pack_folder` answers: the folder as it was packed, and its
/// bundle's size and SHA-256.
#[derive(Clone, Debug, Serialize, Deserialize, TS)]
#[ts(export, export_to = "git/")]
pub struct PackedFolder {
    /// The branch checked out; none when `HEAD` is detached.
    pub branch: Option<String>,
    pub head: String,
    /// How many files are changed and not committed.
    pub changed: u32,
    #[ts(type = "number")]
    pub size: u64,
    pub sha256: String,
}

/// What `git.unpack_folder` is asked: the move, its Thread, and the
/// folder as `pack_folder` answered it.
#[derive(Clone, Debug, Deserialize, TS, schemars::JsonSchema)]
#[ts(export, export_to = "git/")]
pub struct UnpackFolder {
    #[serde(rename = "move")]
    pub id: String,
    pub thread: String,
    #[serde(default)]
    #[ts(optional)]
    pub branch: Option<String>,
    pub head: String,
    pub sha256: String,
    /// The name of a Copy to make of this Project's folder and to unpack
    /// into, in place of the folder itself (ADR 0150, decisions 1 and 2):
    /// for a Task that worked in a Copy, and for a folder with changes of
    /// its own.
    #[serde(default)]
    #[ts(optional)]
    pub copy: Option<String>,
}

/// What `git.unpack_folder` answers: where the folder's work is now.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "git/")]
pub struct UnpackedFolder {
    /// The Copy made for it, by the name it got here; none when it is
    /// in the Project's own folder.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub copy: Option<String>,
    /// The branch it is on; none for a detached `HEAD`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub branch: Option<String>,
}

/// What `git.switch` is asked: a branch here, or a remote's, which a
/// branch of its own then follows.
#[derive(Clone, Debug, Deserialize, TS, schemars::JsonSchema)]
#[ts(export, export_to = "git/")]
pub struct SwitchAsk {
    /// As `main`, or `origin/main`.
    pub name: String,
    /// The Thread whose card asks, whose Agent hears of it (`git.acted`).
    #[serde(default)]
    #[ts(optional)]
    pub thread: Option<String>,
}

/// What `git.branch` is asked: a new branch, switched to.
#[derive(Clone, Debug, Deserialize, TS, schemars::JsonSchema)]
#[ts(export, export_to = "git/")]
pub struct BranchAsk {
    pub name: String,
    /// Where it starts; `HEAD` when none is given, the changes taken
    /// along.
    #[serde(default)]
    #[ts(optional)]
    pub from: Option<String>,
    /// The Thread whose card asks, whose Agent hears of it (`git.acted`).
    #[serde(default)]
    #[ts(optional)]
    pub thread: Option<String>,
}

/// What `git.prompt` is asked: the commit a message is written for.
#[derive(Clone, Debug, Default, Deserialize, TS, schemars::JsonSchema)]
#[ts(export, export_to = "git/")]
pub struct PromptAsk {
    /// The selection as `git.act` takes it. Every change when omitted.
    #[serde(default)]
    #[ts(optional)]
    pub files: Option<CommitFiles>,
    /// The Harness names a new branch for it too.
    #[serde(default)]
    #[ts(as = "Option<bool>", optional)]
    pub branch: bool,
}

/// A prompt for a Harness, which writes a commit's message from it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "git/")]
pub struct Prompted {
    pub prompt: String,
}

/// What `git.written` is asked: a Harness's reply to `git.prompt`.
#[derive(Clone, Debug, Deserialize, TS, schemars::JsonSchema)]
#[ts(export, export_to = "git/")]
pub struct WrittenAsk {
    pub reply: String,
    /// A new branch's name is read from it too.
    #[serde(default)]
    #[ts(as = "Option<bool>", optional)]
    pub branch: bool,
}

/// A commit's message, as `git.act` takes it, and a new branch's name.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "git/")]
pub struct Message {
    pub message: String,
    /// One no branch here has.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub branch: Option<String>,
}

/// What `git.rewindable` and `git.rewind` are asked: a turn of a Thread
/// that works in the Copy the call is in (ADR 0153).
#[derive(Clone, Debug, Deserialize, TS, schemars::JsonSchema)]
#[ts(export, export_to = "git/")]
pub struct TurnAsk {
    pub thread: String,
    pub turn: String,
}

/// What a rewind of a Copy's files to a turn's start would change.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "git/")]
pub struct Rewindable {
    /// How many files differ from how they were as the turn began; none
    /// when Banda kept no checkpoint of it, so its files cannot go back.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub files: Option<u32>,
}
