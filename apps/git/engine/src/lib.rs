//! The git module: the Project's folder as git sees it (ADR 0034,
//! decision 3).
//!
//! The engine runs the `git` program in the Project's folder, as T3 Code
//! does, with no library of its own: its branch and what changed
//! (`status`), the diff of a scope (`diff`, `contents`), the branches to
//! compare with (`refs`) and the branch's commits (`commits`). These only
//! read, and never take the repository's locks, so they run beside the
//! Person's own git and an Agent's; `watch` follows the status as it
//! changes. `stage`, `unstage`, `revert`, `act` (the git button's commit,
//! push and pull), `switch`, `branch` and `init` write, one at a time in
//! each repository. A folder git does not know is no repository: `status`
//! says so, `init` makes it one, and the rest refuse.
//!
//! What it runs by itself, the reads, the watch and its fetch, and the
//! checkpoints, is Banda's own git (`banda_git_cli`). Its writes are acts
//! the Person asks for, which run as their own git does, hooks and all, so
//! they need `Right::Run`, which no Agent holds.

pub mod model;

mod act;
mod backup;
mod checkpoint;
pub mod copy;
mod diff;
mod folder;
mod index;
mod lines;
mod message;
mod origin;
mod parse;
mod refs;
mod repo;
mod rewind;
mod run;
mod stage;
mod status;
mod watch;

use banda_kernel::{Call, Error, Kind, Module, ModuleProject, Nothing, Refusal, Right, Stream};
use model::{
    ActAsk, BranchAsk, ChangeAsk, Commit, CommitsAsk, Contents, ContentsAsk, Diff, DiffAsk, Fact,
    FolderAsk, FolderFor, Message, NamedAsk, PackFolder, PackedFolder, Progress, PromptAsk,
    Prompted, Ref, RefsAsk, Rewindable, Status, SwitchAsk, TurnAsk, UnpackFolder, UnpackedFolder,
    WrittenAsk,
};
use repo::Repo;
use serde_json::Value;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

/// When this run of the engine first opened a Project: a Copy laid since is
/// this run's, which the system may not have written out yet.
static STARTED: std::sync::OnceLock<std::time::SystemTime> = std::sync::OnceLock::new();

/// The kinds of Pane of this App an Agent may open: the Diff, whose args
/// choose only what it shows. Staging, reverting and committing wait for
/// the Person's click (ADR 0083, decision 3). Opened from a session in a
/// Copy, it shows that Copy's changes (ADR 0145, decision 10).
pub const AGENT_PANES: [banda_tiling::agent::AgentPane; 1] = [banda_tiling::agent::AgentPane {
    opens: diff_opens,
    takes_copy: true,
    ..banda_tiling::agent::AgentPane::shows("git.diff")
}];

/// Refuses a Diff an Agent opens with no scope, or with one the Diff does
/// not know, which its Person would see break while the Agent heard it
/// opened (#486).
fn diff_opens(args: &Value) -> Result<(), Refusal> {
    let why = match args.get("scope") {
        None | Some(Value::Null) => "it names none".to_owned(),
        Some(scope) => match <model::Scope as serde::Deserialize>::deserialize(scope) {
            Ok(_) => return Ok(()),
            Err(why) => why.to_string(),
        },
    };
    Err(Refusal::invalid(format!(
        "A Diff shows one `scope`, and {why}: {{\"kind\": \"changes\"}}, `uncommitted`, \
         `unstaged`, `staged`, {{\"kind\": \"commit\", \"sha\": \"<sha>\"}} or \
         {{\"kind\": \"turn\", \"thread\": \"<id>\", \"turn\": \"<id>\"}}."
    )))
}

#[derive(Default)]
pub struct Git {
    writing: Repositories,
}

/// Each repository's [`Writes`], by its top folder as git names it, or by
/// the folder of a Project that is no repository yet, its links followed as
/// git follows them: a hook that runs long in one keeps no other waiting.
/// Every Project in a repository shares its own.
#[derive(Clone, Default)]
pub(crate) struct Repositories(Arc<Mutex<HashMap<PathBuf, Writes>>>);

impl Repositories {
    /// The repository's at `top`, as `rev-parse --show-toplevel` says it.
    pub(crate) fn of(&self, top: &Path) -> Writes {
        let mut known = self
            .0
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        match known.get(top) {
            Some(writes) => writes.clone(),
            None => known.entry(top.to_owned()).or_default().clone(),
        }
    }

    /// The one of a folder that is no repository yet.
    pub(crate) fn of_folder(&self, folder: &Path) -> Writes {
        match dunce::canonicalize(folder) {
            Ok(top) => self.of(&top),
            Err(_) => self.of(folder),
        }
    }
}

/// Held while one of its commands writes in a repository, so two of them
/// never race for its index's lock; `act` holds it till it ends. As it is
/// let go, each `git.watch` of that repository reads the status again at
/// once. Its status's untracked files as last counted go with it, so no
/// read of the status counts one again that did not change.
#[derive(Clone, Default)]
pub(crate) struct Writes {
    lock: Arc<tokio::sync::Mutex<()>>,
    pub(crate) done: Arc<tokio::sync::Notify>,
    pub(crate) counted: Arc<Mutex<lines::Counted>>,
}

impl Writes {
    async fn hold(&self) -> Writing {
        Writing {
            _lock: self.lock.clone().lock_owned().await,
            done: self.done.clone(),
        }
    }

    /// Whether a command of Banda's writes in the repository now.
    pub(crate) fn busy(&self) -> bool {
        self.lock.try_lock().is_err()
    }
}

struct Writing {
    _lock: tokio::sync::OwnedMutexGuard<()>,
    done: Arc<tokio::sync::Notify>,
}

impl Drop for Writing {
    fn drop(&mut self) {
        self.done.notify_waiters();
    }
}

impl Git {
    pub fn new() -> Self {
        Self::default()
    }
}

banda_kernel::methods! {
    Git(Call) as "GitMethods" in "git/" facts Fact {
        /// The branch checked out, its upstream and how far ahead and
        /// behind it is, the default branch, and each file changed against
        /// `HEAD` with its lines added and removed.
        call status(Nothing) -> Status, Read;
        /// What a scope changed: each file's lines added and removed, and
        /// the patch, cut past 120 000 bytes.
        call diff(DiffAsk) -> Diff, Read;
        /// The branches here and on remotes, to compare with: the one
        /// checked out first, then the default, then the newest.
        call refs(RefsAsk) -> Vec<Ref>, Read;
        /// The commits on the branch since it left its base, newest first.
        call commits(CommitsAsk) -> Vec<Commit>, Read;
        /// The repositories on github.com the folder's remotes are, by
        /// their page's address: a link to a commit of one opens in the
        /// Diff, and one of another repository in the browser.
        call repos(Nothing) -> Vec<String>, Read;
        /// The address on github.com of each commit a reply names by a
        /// short SHA, where the folder has that commit and a remote there
        /// (ADR 0154, decision 1); none for any other word.
        call named(NamedAsk) -> Vec<Option<String>>, Read;
        /// A file's text before and after a scope, to show the lines its
        /// diff leaves out.
        call contents(ContentsAsk) -> Contents, Read;
        /// Stages files, or the lines of one hunk, from the work tree.
        call stage(ChangeAsk) -> (), Run;
        /// Takes files, or the lines of one hunk, out of the index, back
        /// to `HEAD`.
        call unstage(ChangeAsk) -> (), Run;
        /// Puts files, or the lines of one hunk, in the work tree back as
        /// the index has them; an untracked file goes. It cannot be undone.
        call revert(ChangeAsk) -> (), Run;
        /// How many files of the Copy the call is in differ from how they
        /// were as a turn of its Thread began, by the turn's checkpoint;
        /// none where Banda kept no checkpoint (ADR 0153). Refused outside
        /// a Copy, and for a Thread that did not start in that Copy.
        call rewindable(TurnAsk) -> Rewindable, Read;
        /// Puts the files of the Copy the call is in back as they were
        /// when a turn of its Thread began: a file made since goes, one
        /// changed or removed since is as it was. `HEAD`, the branch, the
        /// index and the files git ignores stay. It cannot be undone, and
        /// is refused while the Thread works.
        call rewind(TurnAsk) -> (), Run;
        /// The status again each time it changes, first as it is now. It
        /// fetches the upstream's remote every 30 seconds meanwhile, but
        /// for one who only reads.
        stream watch(Nothing) -> Status, Read;
        /// Commits all changes, chosen paths or the staged selection,
        /// pushes, or pulls. It reports each step and each hook
        /// as it goes, then how it ended. It runs the repository's hooks.
        /// Asked from a Thread's card, it says what each step changed in
        /// its fact `git.acted` about the Thread.
        stream act(ActAsk) -> Progress, Run;
        /// Switches to a branch here, or to a remote's through a branch
        /// that follows it; the changes go along, or git refuses.
        call switch(SwitchAsk) -> (), Run;
        /// Makes a branch, and switches to it.
        call branch(BranchAsk) -> (), Run;
        /// Makes the Project's folder a git repository.
        call init(Nothing) -> (), Run;
        /// The prompt a Harness writes a commit's message from: what the
        /// commit would take, its branch and the repository's last
        /// subjects. The index is left as it is.
        call prompt(PromptAsk) -> Prompted, Write, read;
        /// A Harness's reply to `prompt` read as a message for `act`, and
        /// as the name of a new branch no branch here has.
        call written(WrittenAsk) -> Message, Write, read;
        /// What this Project's folder is to a Thread that moves between
        /// machines (ADR 0116, decision 8): whether it is a repository,
        /// `HEAD`, its line before it and its remotes' branches as commits, which of
        /// `commits` it has, and whether it is free, with nothing changed
        /// and not committed. Only a Person asks.
        call folder_for(FolderAsk) -> FolderFor, Read, guest;
        /// Keeps the folder as it is now as a snapshot commit, as a
        /// checkpoint is kept, and writes a bundle of it without the
        /// commits of `have` in the Project's data, `moves/<move>.bundle`,
        /// for the window to carry. The branch, the index and the files
        /// are not touched. It answers the branch, `HEAD`, how many files
        /// are changed, and the bundle's size and SHA-256.
        call pack_folder(PackFolder) -> PackedFolder, Run;
        /// Takes a move's bundle carried here, and puts the folder as the
        /// one it comes from was: the same branch at the same commit, the
        /// snapshot's changes not committed. With `copy`, it makes a Copy
        /// of the folder by that name and puts that so, and the folder
        /// itself is not touched (ADR 0150); else a folder with changes
        /// of its own refuses. So does a branch of that name that went
        /// another way. It answers the Copy and the branch the work is
        /// on. The machine it comes from asks it too, as this one's
        /// guest (ADR 0125, decision 4).
        call unpack_folder(UnpackFolder) -> UnpackedFolder, Run, guest;
    }
}

#[async_trait::async_trait]
impl Module for Git {
    fn name(&self) -> &'static str {
        "git"
    }

    fn manifest(&self) -> &'static str {
        include_str!("../../app.toml")
    }

    fn migrations(&self) -> &'static [&'static str] {
        &[]
    }

    fn right(&self, method: &str) -> Option<Right> {
        Self::method_right(method)
    }

    fn kind(&self, method: &str) -> Option<Kind> {
        Self::method_kind(method)
    }

    fn guests_reach(&self, method: &str) -> bool {
        Self::method_guests(method)
    }

    /// It keeps a checkpoint as each turn begins and ends, before the
    /// turn's Harness is asked anything, from where it last heard: a turn
    /// that ended as the engine stopped gets its "after" as it starts
    /// again. And it takes away the branches that kept the work of Copies
    /// an earlier run laid, where each Copy holds it (`backup::sweep_laid`).
    async fn opened(&self, project: ModuleProject) -> Result<(), Error> {
        let started = *STARTED.get_or_init(std::time::SystemTime::now);
        let heard = project.listen(checkpoint::LISTENER, project.hears(checkpoint::LISTENER)?);
        tokio::spawn(checkpoint::follow(heard.await?));
        let copies = project.copies();
        if !copies.is_empty() {
            tokio::spawn(async move {
                let Ok(repo) = Repo::open(&project).await else {
                    return;
                };
                let laid = backup::laid_before(&repo, copies).await;
                backup::sweep_laid(repo, laid, project.environment(), started).await;
            });
        }
        Ok(())
    }

    async fn call(&self, call: Call, method: &str, params: Value) -> Result<Value, Refusal> {
        self.dispatch(call, method, params).await
    }

    async fn stream(&self, call: Call, method: &str, params: Value) -> Result<Stream, Refusal> {
        self.dispatch_stream(call, method, params).await
    }
}

impl Git {
    async fn status(&self, call: Call, _: Nothing) -> Result<Status, Refusal> {
        // Read before git is: an event after it may change what git reads,
        // and a Pane following it reads again.
        let at = call.project().at().await?;
        let found = Repo::find_for(&call).await;
        Ok(status::read(found, at, &self.writing).await?)
    }

    async fn diff(&self, call: Call, ask: DiffAsk) -> Result<Diff, Refusal> {
        // Read before git is: an event after it may change what git reads,
        // and a Pane following it reads again.
        let at = call.project().at().await?;
        let repo = Repo::open_for(&call).await?;
        diff::diff(&repo, ask, at).await
    }

    async fn refs(&self, call: Call, ask: RefsAsk) -> Result<Vec<Ref>, Refusal> {
        refs::refs(&Repo::open_for(&call).await?, ask).await
    }

    async fn commits(&self, call: Call, ask: CommitsAsk) -> Result<Vec<Commit>, Refusal> {
        refs::commits(&Repo::open_for(&call).await?, ask).await
    }

    async fn repos(&self, call: Call, _: Nothing) -> Result<Vec<String>, Refusal> {
        let repos = Repo::open_for(&call).await?.repos().await?;
        Ok(repos.into_iter().map(|(_, web)| web).collect())
    }

    async fn named(&self, call: Call, ask: NamedAsk) -> Result<Vec<Option<String>>, Refusal> {
        let none = vec![None; ask.shas.len()];
        // A folder that is no repository names no commit.
        let Ok(repo) = Repo::open_for(&call).await else {
            return Ok(none);
        };
        // Most words that read as a SHA are none: the remotes are read
        // only for a commit the folder has.
        let whole = repo.whole(&ask.shas).await?;
        if whole.iter().all(Option::is_none) {
            return Ok(none);
        }
        let Some(page) = repo.page().await? else {
            return Ok(none);
        };
        let address = |sha: Option<String>| sha.map(|sha| format!("{page}/commit/{sha}"));
        Ok(whole.into_iter().map(address).collect())
    }

    async fn contents(&self, call: Call, ask: ContentsAsk) -> Result<Contents, Refusal> {
        diff::contents(&Repo::open_for(&call).await?, ask).await
    }

    async fn stage(&self, call: Call, ask: ChangeAsk) -> Result<(), Refusal> {
        self.change(call, stage::Act::Stage, ask).await
    }

    async fn unstage(&self, call: Call, ask: ChangeAsk) -> Result<(), Refusal> {
        self.change(call, stage::Act::Unstage, ask).await
    }

    async fn revert(&self, call: Call, ask: ChangeAsk) -> Result<(), Refusal> {
        self.change(call, stage::Act::Revert, ask).await
    }

    async fn rewindable(&self, call: Call, ask: TurnAsk) -> Result<Rewindable, Refusal> {
        let repo = rewind::copy_of(call.project(), &ask.thread).await?;
        let files = rewind::differ(&repo, &ask.thread, &ask.turn).await?;
        Ok(Rewindable { files })
    }

    async fn rewind(&self, call: Call, ask: TurnAsk) -> Result<(), Refusal> {
        let repo = rewind::copy_of(call.project(), &ask.thread).await?;
        // Asked once it holds the repository: a turn that began while it
        // waited is seen.
        let _writing = self.writing.of(&repo.top).hold().await;
        rewind::stopped(call.project()).await?;
        rewind::rewind(&repo, &ask.thread, &ask.turn).await
    }

    async fn change(&self, call: Call, act: stage::Act, ask: ChangeAsk) -> Result<(), Refusal> {
        let repo = Repo::open_for(&call).await?;
        let _writing = self.writing.of(&repo.top).hold().await;
        stage::change(&repo, act, ask).await
    }

    async fn watch(&self, call: Call, _: Nothing) -> Result<Stream, Refusal> {
        Ok(watch::watch(call, self.writing.clone()))
    }

    async fn act(&self, call: Call, ask: ActAsk) -> Result<Stream, Refusal> {
        let repo = Repo::open_for(&call).await?;
        let writing = self.writing.of(&repo.top);
        let (say, heard) = tokio::sync::mpsc::channel(64);
        let card = act::Card::of(call.project(), call.participant(), ask.thread.clone());
        // It goes on when the window lets go: a commit is not left half
        // done.
        tokio::spawn(async move {
            let tell = act::Teller { say, card };
            let _writing = writing.hold().await;
            let ended = act::act(&repo, ask, &tell).await;
            tell.ended(ended).await;
        });
        Ok(heard)
    }

    async fn switch(&self, call: Call, ask: SwitchAsk) -> Result<(), Refusal> {
        let repo = Repo::open_for(&call).await?;
        let _writing = self.writing.of(&repo.top).hold().await;
        let switched = act::switch(&repo, &ask.name).await?;
        if let Some(card) = act::Card::of(call.project(), call.participant(), ask.thread) {
            card.acted(switched).await;
        }
        Ok(())
    }

    async fn branch(&self, call: Call, ask: BranchAsk) -> Result<(), Refusal> {
        let repo = Repo::open_for(&call).await?;
        let _writing = self.writing.of(&repo.top).hold().await;
        let made = act::make_branch(&repo, &ask.name, ask.from.as_deref()).await?;
        if let Some(card) = act::Card::of(call.project(), call.participant(), ask.thread) {
            card.acted(made).await;
        }
        Ok(())
    }

    async fn prompt(&self, call: Call, ask: PromptAsk) -> Result<Prompted, Refusal> {
        message::prompt(&Repo::open_for(&call).await?, ask).await
    }

    async fn written(&self, call: Call, ask: WrittenAsk) -> Result<Message, Refusal> {
        message::written(&Repo::open_for(&call).await?, ask).await
    }

    async fn folder_for(&self, call: Call, ask: FolderAsk) -> Result<FolderFor, Refusal> {
        folder::person_only(&call)?;
        let busy = match Repo::find(call.project()).await? {
            Some(repo) => self.writing.of(&repo.top).busy(),
            None => false,
        };
        folder::folder_for(call.project(), busy, ask).await
    }

    async fn pack_folder(&self, call: Call, ask: PackFolder) -> Result<PackedFolder, Refusal> {
        folder::person_only(&call)?;
        folder::pack(call.project(), ask).await
    }

    async fn unpack_folder(
        &self,
        call: Call,
        ask: UnpackFolder,
    ) -> Result<UnpackedFolder, Refusal> {
        folder::person_only(&call)?;
        let repo = Repo::open_for(&call).await?;
        let _writing = self.writing.of(&repo.top).hold().await;
        folder::unpack(call.project(), ask).await
    }

    async fn init(&self, call: Call, _: Nothing) -> Result<(), Refusal> {
        let folder = call.project().folder();
        let _writing = self.writing.of_folder(&folder).hold().await;
        act::init(call.project()).await
    }
}

#[cfg(test)]
mod tests {
    use super::diff_opens;
    use serde_json::json;

    #[test]
    fn an_agent_s_diff_names_a_scope_the_diff_knows() {
        assert!(diff_opens(&json!({ "scope": { "kind": "changes" }, "file": null })).is_ok());
        let turn = json!({ "scope": { "kind": "turn", "thread": "t", "turn": "u", "title": "" } });
        assert!(diff_opens(&turn).is_ok());
        let none = diff_opens(&json!({})).unwrap_err();
        assert!(
            none.message.contains("names none") && none.message.contains("unstaged"),
            "{}",
            none.message
        );
        assert!(diff_opens(&json!({ "scope": { "kind": "nonsense" } })).is_err());
    }
}
