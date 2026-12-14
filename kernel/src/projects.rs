//! The kernel's own `projects.*`: the Projects of this machine added,
//! made, trusted, changed, located and removed, and their signs; and the
//! fact `changed`, which says each of those in this machine's log.

use crate::access;
use crate::cursors;
use crate::foreign::{self, Foreign};
use crate::kernel::{Entry, Kernel, ProjectSummary, no_project, present};
use crate::methods::{Asks, Kind, Nothing, Tool, needs_command_id};
use crate::project::{self, GONE, Manifest, Project, Said, SaidBy};
use crate::sign::{self, Kept, Picked, SignPick};
use crate::{CommandId, Error, Participant, ProjectId, Refusal};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use ts_rs::TS;

crate::methods! {
    Kernel(Own<'_>) as "ProjectsMethods" in "./" {
        /// This computer's Projects.
        call list(Nothing) -> Vec<ProjectSummary>, Read;
        /// This computer's Projects as of its log's position `at`: who
        /// follows them reads this again on a `changed` after it.
        call listed(Nothing) -> ProjectList, Read;
        /// Makes a Project: a new folder under the root, by its name. A
        /// scratch one, for a Thread in No Project, takes no name: its folder
        /// is new under `scratch/`, and it is trusted. A named one is
        /// trusted as `trusted` says, or else unless its folder looks
        /// foreign (`projects.foreign`); one an Agent makes is not, until
        /// its Person trusts it (ADR 0162, decision 3).
        command create(CreateProject) -> ProjectSummary, Manage;
        /// Adds a folder as a Project. A folder that already is one answers
        /// that Project, back from the archive if it was there. A new one is
        /// trusted as `trusted` says, or else unless its folder looks
        /// foreign (`projects.foreign`); one an Agent adds is not. An
        /// Agent's pass reaches only its own Project that way. Banda's own
        /// folders, its data, state, config and cache, and a folder in
        /// one, are refused (#2273).
        command add(AddProject) -> ProjectSummary, Manage;
        /// The folders that match a path as it is typed, for the field
        /// that picks a Project's folder.
        // It needs Manage, and only reads the folders.
        call browse(Browse) -> Browsed, Manage, read;
        /// Whether a folder looks foreign, and why, for Add Project to ask
        /// whether to trust it (ADR 0084, decision 13); one not made yet,
        /// as it will be. It names the Project the folder already is, when
        /// the caller's pass reaches it.
        // It needs Manage, and only looks at the folder.
        call foreign(OneFolder) -> Foreign, Manage, read;
        /// Trusts a Project, or takes its trust back, from its Harnesses'
        /// next turn. Only the Person trusts; a scratch Project always is.
        command trust(TrustProject) -> ProjectSummary, Trust;
        /// Renames, pins or archives a Project, lets its Agents see the
        /// other Projects' Panes, keeps its words to its Agents
        /// (`instructions`), or makes a Project of a scratch one, named.
        command update(UpdateProject) -> ProjectSummary, Manage;
        /// Names the folder a missing Project's work is in now, and opens
        /// the Project there. Banda's own folders are refused, as `add`
        /// refuses them.
        command locate(LocateProject) -> ProjectSummary, Manage;
        /// Forgets a Project and deletes its Threads; its folder and the
        /// files in it stay as they are.
        command remove(OneProject) -> (), Manage;
        /// The tools an Agent may call, from the methods of the modules.
        call tools(Nothing) -> Vec<Tool>, Read;
        /// The picture a Project's sign shows, as a `data:` URL; none when
        /// it shows none (ADR 0070). A window keeps it by the sign's version
        /// (`sign.text`) and asks again only when that changes.
        call sign(OneProject) -> Option<String>, Read;
        /// A Project's words to its Agents, as `update` keeps them; empty
        /// when it says none. Not in its summary, which every list carries.
        call instructions(OneProject) -> String, Read;
        /// Looks in a Project's folder for its sign's picture again.
        command find_sign(OneProject) -> ProjectSummary, Manage;
        /// A Project's Copies (ADR 0145), the first made first: folders
        /// made from its own, each for one Task to work in apart.
        call copies(OneProject) -> Vec<crate::ProjectCopy>, Read;
        /// Makes a Copy of a Project's folder, named `name`, in a new
        /// folder of the Person's Banda folder: for a git repository, a
        /// worktree on a new branch `banda/<name>`, from the tip of the
        /// remote's default branch as it is here. Refused for a folder
        /// that is no git repository, and for a name it has already. Any
        /// call may then name the Copy beside its Project, to act in the
        /// Copy's folder.
        command copy(OneCopy) -> crate::ProjectCopy, Manage;
        /// Whether a Copy of a Project's folder can be made, and why not
        /// in plain words, as for a folder that is no git repository:
        /// what a new Task's start says before anyone asks for one. A
        /// failure to find out says no reason: making one will.
        call may_copy(OneProject) -> MayCopy, Read;
        /// What removing a Copy would lose: work that is nowhere else.
        call copy_lost(OneCopy) -> crate::Lost, Read;
        /// Removes a Copy, its folder and all. Refused while that would
        /// lose work that is nowhere else, which the refusal says, unless
        /// `all` is true.
        command uncopy(RemoveCopy) -> (), Manage;
        /// Writes a Project's file (ADR 0184) on this machine: its store,
        /// its data and its folder's repository, sealed to the keys of the
        /// Person who asks, the recovery phrase first; answers what stayed
        /// out. Only a Person makes one; refused where a file is there
        /// already.
        call backup(crate::backup::BackupProject) -> crate::backup::Backed, Manage;
        /// Lands a Project's file here, opened by the recovery phrase or a
        /// device's key, its Tasks at rest, its folder in `folder`, which is
        /// empty or not made yet. Of a Project here, it lands as a copy, or
        /// by the two logs: refused as the older, in the place of a copy
        /// it moved on from, or fencing one changed apart. One cut short
        /// or not opened lands nothing. Only a Person restores one.
        command restore(crate::backup::RestoreProject) -> ProjectSummary, Manage;
        /// The keys a Project's file on this machine is sealed to, each
        /// wrapping its own key, as a device of the Person's unwraps one
        /// with its seal key to open it (`restore`'s `key`). Only a Person
        /// asks.
        call sealed_to(crate::backup::SealedToAsk) -> crate::backup::SealedTo, Manage, read;
        /// Whether a move of the Project at `epoch` landed here: it is here
        /// at that epoch or past it. Its source asks before taking it back.
        call landed(crate::handed::LandedAsk) -> bool, Administer, read;
        /// Moves a Project to another machine of the Person's network
        /// (ADR 0184, decision 7), its Tasks at rest: fenced here, its
        /// file sealed to that machine alone, carried and landed there
        /// under the same id. Where that machine says it never landed, it
        /// is here as it was; where it says nothing, it stays fenced till
        /// a move to it again asks it first. With `check`, it moves
        /// nothing and says what stays and what holds it now. It lands
        /// trusted only where a Person moves it.
        command move_to(crate::moves::MoveTo) -> crate::moves::Moved, Administer;
        /// Keeps a piece of a Project's file a machine moves here, at byte
        /// `at`: only that machine, expected for that Project, reaches it.
        command take_piece(crate::moves::TakePiece) -> (), Write, guest;
        /// Lands the Project a machine moved here, whole as its SHA-256
        /// says, by this machine's own key, under its id: only that
        /// machine, expected for that Project, reaches it.
        command arrive(crate::moves::Arrive) -> ProjectSummary, Write, guest;
    }
}

/// Who calls one of the kernel's own methods, and under which command.
pub(crate) struct Own<'a> {
    pub(crate) participant: Participant,
    pub(crate) method: &'a str,
    pub(crate) only: Option<ProjectId>,
    pub(crate) command: Option<CommandId>,
    pub(crate) strict: bool,
    /// A machine expected for one move calls (ADR 0125, decision 4).
    pub(crate) guest: bool,
}

impl Asks for Own<'_> {
    fn command_id(&self) -> Result<CommandId, Refusal> {
        self.command.ok_or_else(|| needs_command_id(self.method))
    }
}

impl crate::methods::Reads for Own<'_> {
    fn strict(&self) -> bool {
        self.strict
    }

    fn method(&self) -> &str {
        self.method
    }
}

#[derive(Deserialize, TS, schemars::JsonSchema)]
struct CreateProject {
    /// The Project's name, and its folder's. None for a scratch Project.
    #[serde(default)]
    #[ts(optional)]
    name: Option<String>,
    /// A Project for one Thread in No Project (ADR 0046).
    #[serde(default)]
    #[ts(optional)]
    scratch: Option<bool>,
    /// Whether it is trusted (`ProjectSummary`); a new folder is, unless
    /// said or its folder looks foreign. A scratch Project always is.
    #[serde(default)]
    #[ts(optional)]
    trusted: Option<bool>,
}

#[derive(Deserialize, TS, schemars::JsonSchema)]
struct AddProject {
    /// Absolute, or from the home folder: `~/code/app`.
    folder: String,
    /// The folder's name when none is given.
    #[serde(default)]
    #[ts(optional)]
    name: Option<String>,
    /// Makes the folder, and the folders above it, when it does not exist.
    #[serde(default)]
    #[ts(optional)]
    create: Option<bool>,
    /// Whether it is trusted (`ProjectSummary`). Not said, a folder that
    /// already is a Project keeps its own, and of another, one that looks
    /// foreign is not trusted.
    #[serde(default)]
    #[ts(optional)]
    trusted: Option<bool>,
}

#[derive(Deserialize, TS, schemars::JsonSchema)]
struct Browse {
    /// The path as typed: absolute, or from the home folder. One that ends
    /// in `/` lists that folder; another lists the folders beside it whose
    /// names start with its last part.
    partial: String,
}

#[derive(Serialize, TS)]
#[ts(export)]
pub struct Browsed {
    /// The folder the entries are in.
    pub parent: String,
    /// Whether the path as typed is a folder already: "Add" it, or else
    /// "Create & Add".
    pub exists: bool,
    /// Its subfolders that match, by name. Hidden ones only once a dot is
    /// typed.
    pub entries: Vec<BrowsedFolder>,
}

#[derive(Serialize, TS)]
#[ts(export)]
pub struct BrowsedFolder {
    pub name: String,
    pub path: String,
}

#[derive(Deserialize, TS, schemars::JsonSchema)]
struct UpdateProject {
    project: ProjectId,
    #[serde(default)]
    #[ts(optional)]
    name: Option<String>,
    #[serde(default)]
    #[ts(optional)]
    pinned: Option<bool>,
    #[serde(default)]
    #[ts(optional)]
    archived: Option<bool>,
    #[serde(default)]
    #[ts(optional)]
    sees_others: Option<bool>,
    /// What starts in it starts in a Copy of its folder (ADR 0145).
    #[serde(default)]
    #[ts(optional)]
    starts_in_copy: Option<bool>,
    /// `false` makes a Project of a scratch one, which needs a name then.
    /// No Project takes no Project back.
    #[serde(default)]
    #[ts(optional)]
    scratch: Option<bool>,
    /// Move a scratch Project's folder here when promoting it. Omit to keep it.
    #[serde(default)]
    #[ts(optional)]
    folder: Option<String>,
    /// The sign the Person picks; `null` goes back to what Banda finds
    /// (ADR 0070).
    #[serde(default, deserialize_with = "present")]
    #[ts(optional = nullable, as = "Option<SignPick>")]
    sign: Option<Option<SignPick>>,
    /// Its words to its Agents, up to 16 000 characters ([`WORDS_MOST`])
    /// (ADR 0165, decision 5); blank says none.
    #[serde(default)]
    #[ts(optional)]
    instructions: Option<String>,
}

/// The most characters a Project's words to its Agents hold (ADR 0165,
/// decision 5).
pub const WORDS_MOST: usize = 16_000;

/// Words to Agents, the Person's or a Project's, as Banda keeps them
/// (ADR 0165, decisions 4 and 5): with no blank ends, up to
/// [`WORDS_MOST`] characters; `None` when they hold more.
pub fn words(text: &str) -> Option<&str> {
    let words = text.trim();
    (words.chars().count() <= WORDS_MOST).then_some(words)
}

#[derive(Deserialize, TS, schemars::JsonSchema)]
struct LocateProject {
    project: ProjectId,
    /// Where its folder is now: absolute, or from the home folder.
    folder: String,
}

#[derive(Deserialize, TS, schemars::JsonSchema)]
struct OneProject {
    project: ProjectId,
}

/// A Project's Copy, by its name.
#[derive(Deserialize, TS, schemars::JsonSchema)]
struct OneCopy {
    project: ProjectId,
    /// Lower letters, digits and hyphens: `quiet-sounds-3f2a`.
    name: String,
}

/// Whether a Project's folder can be copied.
#[derive(Serialize, TS)]
#[ts(export)]
pub struct MayCopy {
    /// Why not, in plain words; none when it can.
    #[ts(optional)]
    #[serde(skip_serializing_if = "Option::is_none")]
    why: Option<String>,
}

#[derive(Deserialize, TS, schemars::JsonSchema)]
struct RemoveCopy {
    project: ProjectId,
    name: String,
    /// With what is only there too: uncommitted changes, and commits on
    /// no other branch and no remote.
    #[serde(default)]
    #[ts(optional, as = "Option<bool>")]
    all: bool,
}

#[derive(Deserialize, TS, schemars::JsonSchema)]
struct OneFolder {
    /// Absolute, or from the home folder.
    folder: String,
}

#[derive(Deserialize, TS, schemars::JsonSchema)]
struct TrustProject {
    project: ProjectId,
    trusted: bool,
}

/// This machine's Projects as of its log's position `at`: a client
/// follows that log after it, and reads this again on each fact
/// `changed` of `projects`.
#[derive(Serialize, TS)]
#[ts(export)]
pub struct ProjectList {
    /// 0 from a kernel with no log of the machine's, which says no fact.
    #[ts(type = "number")]
    pub at: i64,
    /// Every Project, as `projects.list` gives them.
    pub projects: Vec<ProjectSummary>,
}

/// What the kernel writes its facts of the Projects as, in this machine's
/// log: the prefix of its own methods, which no module takes.
const PROJECTS: &str = "projects";

/// How often a missing Project's folder is looked for again.
const LOOK_AGAIN: std::time::Duration = std::time::Duration::from_secs(2);

/// The looks between two tries of a Project that did not open: a whole open.
const TRY_AGAIN: u32 = 15;

/// The kernel's one fact of this machine's Projects (ADR 0127): one for
/// each Project whose line in `projects.list` reads otherwise than the
/// log last said, written as `projects` in this machine's log, its
/// subject the Project's ID and its payload a [`ProjectChanged`].
pub const PROJECT_CHANGED: &str = "changed";

/// The version of [`PROJECT_CHANGED`]'s payload.
const VERSION: u32 = 1;

/// What the fact `changed` says: which Project, and what happened to it.
/// It is no copy of the Project: `projects.list` says how it reads now.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ProjectChanged {
    pub project: ProjectId,
    pub change: ProjectChange,
}

/// What happened to a Project of this machine.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum ProjectChange {
    /// It is one of this machine's Projects now: made, or its folder added.
    Added,
    /// Its line in the list reads otherwise: its name, pin, archive,
    /// trust or sign, what its Agents see, or a scratch one made a Project.
    Updated,
    /// Its missing folder was found: it is open again.
    Located,
    /// It was forgotten.
    Removed,
}

/// Refuses where another Banda holds the Project's data, as one closed
/// may be: its data is not this one's to write. Held, none takes it.
fn free(data: &Path) -> Result<std::fs::File, Error> {
    crate::project::locked(&data.join(crate::project::LOCK))
}

/// What the list `now` says otherwise than `was`, a fact for each Project.
fn changes(was: &[ProjectSummary], now: &[ProjectSummary]) -> Vec<ProjectChanged> {
    let said = |project, change| ProjectChanged { project, change };
    let removed = (was.iter())
        .filter(|one| now.iter().all(|other| other.id != one.id))
        .map(|one| said(one.id, ProjectChange::Removed));
    let rest = now.iter().filter_map(|one| {
        let change = match was.iter().find(|other| other.id == one.id) {
            None => ProjectChange::Added,
            Some(before) if before == one => return None,
            Some(before) if before.missing && !one.missing => ProjectChange::Located,
            Some(_) => ProjectChange::Updated,
        };
        Some(said(one.id, change))
    });
    removed.chain(rest).collect()
}

/// The most folders `projects.browse` answers.
const BROWSED: usize = 200;

/// Why the scratch Project of a Thread in No Project is never untrusted.
pub(crate) const SCRATCH_TRUSTED: &str =
    "A Task in No Project is trusted: its folder is Banda's own.";

/// Where the scratch Projects' folders go, under the root (ADR 0046).
const SCRATCH: &str = "scratch";

/// What a pick makes of a Project's sign, and the picture it keeps in
/// `data` when it picks one: checked and kept before the manifest names it.
fn picked(data: &Path, pick: SignPick) -> Result<(Picked, Option<Kept>), Refusal> {
    let plain = |text: &str, what: &str, most: usize| -> Result<String, Refusal> {
        let text = text.trim();
        match text.chars().count() {
            0 => Err(Refusal::invalid(format!("A sign's {what} is not empty."))),
            n if n > most => Err(Refusal::invalid(format!(
                "A sign's {what} is at most {most} long."
            ))),
            _ => Ok(text.to_owned()),
        }
    };
    Ok(match pick {
        SignPick::Emoji { emoji } => (
            Picked::Emoji {
                emoji: plain(&emoji, "emoji", 8)?,
            },
            None,
        ),
        SignPick::Icon { icon, color } => {
            let icon = plain(&icon, "icon", 40)?;
            let lucide = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-';
            if !icon.chars().all(lucide) {
                return Err(Refusal::invalid(
                    "A sign's icon is a Lucide name, as pen-line.",
                ));
            }
            (Picked::Icon { icon, color }, None)
        }
        SignPick::Letters { letters, color } => {
            let letters = plain(&letters, "letters", 2)?.to_uppercase();
            (Picked::Letters { letters, color }, None)
        }
        SignPick::Picture { picture, kind } => {
            let bytes = sign::decoded(&picture).map_err(Refusal::invalid)?;
            sign::fits(kind, &bytes).map_err(Refusal::invalid)?;
            let kept = sign::keep(data, kind, &bytes, None).map_err(Error::from)?;
            (Picked::Picture { picture: true }, Some(kept))
        }
    })
}

/// Trusting a Project is the Person's to say, as it is made too (ADR 0162,
/// decision 3): an Agent may make one only not trusted.
fn only_a_person_trusts(participant: &Participant, trusted: Option<bool>) -> Result<(), Refusal> {
    match (participant, trusted) {
        (Participant::Agent(_), Some(true)) => Err(only_a_person()),
        _ => Ok(()),
    }
}

fn only_a_person() -> Refusal {
    Refusal::forbidden("Only a Person says whether a Project is trusted.")
}

impl Kernel {
    /// Whether a command of `projects.*` runs as it arrives, outside its
    /// session's queue: making and removing a Copy, which a checkout may
    /// take minutes over, and which each Project does one at a time, and
    /// landing a Project's file.
    pub(crate) fn own_runs_on(name: &str) -> bool {
        matches!(
            name,
            "copy" | "uncopy" | "restore" | "move_to" | "take_piece" | "arrive"
        )
    }

    /// Whether a machine expected for one move reaches the kernel's own
    /// method `name`: a Project's move's two alone.
    pub(crate) fn own_guests(name: &str) -> bool {
        Self::method_guests(name)
    }

    pub(crate) async fn own_call(
        &self,
        ask: Own<'_>,
        name: &str,
        params: Value,
    ) -> Result<Value, Refusal> {
        if Self::method_kind(name) != Some(Kind::Command) {
            return self.dispatch(ask, name, params).await;
        }
        let author = ask.participant;
        self.note().await;
        let answer = self.dispatch(ask, name, params).await;
        // Refused too: what it changed before it was refused is said.
        self.tell(author).await;
        answer
    }

    /// Keeps the Projects' list as it reads now as what this machine's
    /// log last said, the first time it is asked: before the first change
    /// [`Kernel::tell`] says.
    async fn note(&self) {
        let mut told = self.told.lock().await;
        if told.is_none() {
            *told = Some(self.projects().await);
        }
    }

    /// Says in this machine's log what the Projects' list reads otherwise
    /// than the log last said: one fact [`PROJECT_CHANGED`] for each such
    /// Project, by `author`, written together. One caller at a time, so
    /// each change is said once, whichever command made it. With no log
    /// of the machine's, as while no module is its, nothing is said.
    async fn tell(&self, author: Participant) {
        let Some(machine) = &self.machine else {
            return;
        };
        let mut told = self.told.lock().await;
        let now = self.projects().await;
        let changes = changes(told.as_deref().unwrap_or(&now), &now);
        if !changes.is_empty() {
            let write = machine.store().write(PROJECTS, move |tx| {
                for said in &changes {
                    let subject = said.project.to_string();
                    tx.emit(PROJECT_CHANGED, VERSION, Some(&subject), author, said)?;
                }
                Ok(())
            });
            if let Err(error) = write.await {
                // What the log last said stays, so the next one says it.
                tracing::warn!(%error, "a change of the Projects was not said");
                return;
            }
        }
        *told = Some(now);
    }
}

impl Kernel {
    /// `one` as `projects` lists it: its letters told apart from the
    /// others' (ADR 0070, decision 2).
    async fn lettered(&self, one: ProjectSummary) -> ProjectSummary {
        let all = self.projects().await;
        all.into_iter().find(|p| p.id == one.id).unwrap_or(one)
    }

    /// Looks for the sign of each open Project, as the engine starts, one
    /// after another, beside everything else (ADR 0070, decision 2). It
    /// holds neither the kernel nor a Project but while it looks, so a
    /// kernel that closes lets go of them at once.
    pub(crate) fn find_signs(self: &Arc<Self>) {
        // Nothing else holds the list as the kernel opens.
        let Ok(projects) = self.projects.try_read() else {
            return;
        };
        let open: Vec<std::sync::Weak<Project>> = (projects.values())
            .filter_map(|entry| match entry {
                Entry::Open(project) => Some(Arc::downgrade(project)),
                Entry::Closed { .. } => None,
            })
            .collect();
        drop(projects);
        let kernel = Arc::downgrade(self);
        tokio::spawn(async move {
            // A sign found here is said as any change is.
            match kernel.upgrade() {
                Some(kernel) => kernel.note().await,
                None => return,
            }
            for project in open {
                if kernel.strong_count() == 0 {
                    return;
                }
                // The Project is held only to read and to write, not while
                // its folder is read.
                let Some((folder, name)) = project.upgrade().and_then(|p| p.sign_wanted()) else {
                    continue;
                };
                let found = tokio::task::spawn_blocking(move || sign::find(&folder, &name)).await;
                let (Ok(found), Some(project)) = (found, project.upgrade()) else {
                    continue;
                };
                if let Err(error) = project.keep_sign(found) {
                    tracing::warn!(%error, "a Project's sign was not kept");
                }
            }
            if let Some(kernel) = kernel.upgrade() {
                kernel.tell(Participant::Person(kernel.owner())).await;
            }
        });
    }

    /// Looks for `summary`'s Project's sign now, as one is added or named.
    pub(crate) async fn find_sign_now(
        &self,
        summary: ProjectSummary,
    ) -> Result<ProjectSummary, Refusal> {
        let Ok(project) = self.project(summary.id).await else {
            return Ok(self.lettered(summary).await);
        };
        let found = tokio::task::spawn_blocking(move || project.find_sign()).await;
        let summary = found.map_err(|_| Refusal::internal())??;
        Ok(self.lettered(summary).await)
    }

    /// Looks again, every [`LOOK_AGAIN`], for the folder of each Project
    /// missing as the engine started, and opens the Project as `locate`
    /// does once its folder is back where it was: a disk that is
    /// unlocked or mounted after the engine starts, as at a login. One
    /// that did not open is tried again every [`TRY_AGAIN`] looks (#2820).
    /// It stops once none is closed, or the kernel closes.
    pub(crate) fn find_missing(self: &Arc<Self>) {
        let kernel = Arc::downgrade(self);
        tokio::spawn(async move {
            for looked in 1u32.. {
                tokio::time::sleep(LOOK_AGAIN).await;
                let Some(kernel) = kernel.upgrade() else {
                    return;
                };
                let closed: Vec<_> = (kernel.projects.read().await.values())
                    .filter_map(|entry| match entry {
                        Entry::Closed { manifest, why, .. } => {
                            Some((manifest.id, manifest.folder.clone(), why.is_some()))
                        }
                        Entry::Open(_) => None,
                    })
                    .collect();
                if closed.is_empty() {
                    return;
                }
                for (id, folder, failed) in closed {
                    if !folder.is_dir() || (failed && looked % TRY_AGAIN != 1) {
                        continue;
                    }
                    let _adding = kernel.adding.lock().await;
                    kernel.note().await;
                    // Located or removed meanwhile, it has nothing left to open.
                    if let Ok(found) = kernel.open_missing(id, &folder).await {
                        tracing::info!(folder = %folder.display(), "a Project's folder is back");
                        let _ = kernel.find_sign_now(found).await;
                    }
                    kernel.tell(Participant::Person(kernel.owner())).await;
                }
            }
        });
    }

    async fn copies(
        &self,
        ask: Own<'_>,
        OneProject { project }: OneProject,
    ) -> Result<Vec<crate::ProjectCopy>, Refusal> {
        // A pass sees only its own Project's (ADR 0019, decision 2).
        access::within(ask.only, Some(project))?;
        Ok(self.project(project).await?.copies())
    }

    async fn copy(
        &self,
        ask: Own<'_>,
        OneCopy { project, name }: OneCopy,
    ) -> Result<crate::ProjectCopy, Refusal> {
        access::within(ask.only, Some(project))?;
        self.project(project).await?.copy(&name).await
    }

    async fn may_copy(
        &self,
        ask: Own<'_>,
        OneProject { project }: OneProject,
    ) -> Result<MayCopy, Refusal> {
        access::within(ask.only, Some(project))?;
        let asked = self.project(project).await?.may_copy().await;
        // What makes Copies says no by `invalid`; anything else is a
        // failure to ask, which turns nothing off.
        let why = match asked {
            Err(refused) if refused.code == crate::Code::Invalid => Some(refused.message),
            _ => None,
        };
        Ok(MayCopy { why })
    }

    async fn copy_lost(
        &self,
        ask: Own<'_>,
        OneCopy { project, name }: OneCopy,
    ) -> Result<crate::Lost, Refusal> {
        access::within(ask.only, Some(project))?;
        self.project(project).await?.copy_lost(&name).await
    }

    async fn uncopy(&self, ask: Own<'_>, remove: RemoveCopy) -> Result<(), Refusal> {
        access::within(ask.only, Some(remove.project))?;
        let project = self.project(remove.project).await?;
        project.uncopy(&remove.name, remove.all).await
    }

    async fn list(&self, ask: Own<'_>, _: Nothing) -> Result<Vec<ProjectSummary>, Refusal> {
        let mut projects = self.projects().await;
        // A pass sees only its own Project (ADR 0019, decision 2).
        projects.retain(|summary| access::within(ask.only, Some(summary.id)).is_ok());
        Ok(projects)
    }

    async fn listed(&self, ask: Own<'_>, nothing: Nothing) -> Result<ProjectList, Refusal> {
        // Its place first: a change made meanwhile is heard after it.
        let at = match &self.machine {
            Some(machine) => machine.module(PROJECTS).at().await?,
            None => 0,
        };
        let projects = self.list(ask, nothing).await?;
        Ok(ProjectList { at, projects })
    }

    async fn tools(&self, _: Own<'_>, _: Nothing) -> Result<Vec<Tool>, Refusal> {
        Ok(self.runs().tools.to_vec())
    }

    async fn create(&self, ask: Own<'_>, create: CreateProject) -> Result<ProjectSummary, Refusal> {
        only_a_person_trusts(&ask.participant, create.trusted)?;
        let (author, command) = (ask.participant, ask.command_id()?);
        match (create.name, create.scratch == Some(true)) {
            (None, true) if create.trusted == Some(false) => Err(Refusal::invalid(SCRATCH_TRUSTED)),
            (None, true) => self.create_scratch(author, command).await,
            // A new folder holds no picture to find.
            (Some(name), false) => {
                let made = self
                    .create_project(&name, create.trusted, author, command)
                    .await?;
                Ok(self.lettered(made).await)
            }
            (Some(_), true) => Err(Refusal::invalid(
                "A scratch Project has no name until it becomes a Project.",
            )),
            (None, false) => Err(Refusal::invalid("A Project needs a name.")),
        }
    }

    /// A Project for one Thread in No Project: a new folder
    /// `scratch/<date>-<id8>` under the root, by the command, and no name. The same command
    /// again gets the Project it made.
    async fn create_scratch(
        &self,
        author: Participant,
        command: CommandId,
    ) -> Result<ProjectSummary, Refusal> {
        let _adding = self.adding.lock().await;
        let projects = self.projects.read().await;
        let made = projects.values().find_map(|entry| match entry {
            Entry::Open(project) if project.command() == command => Some(project.summary()),
            _ => None,
        });
        drop(projects);
        if let Some(made) = made {
            return Ok(made);
        }
        // A UUIDv7 ends in its random part.
        let id = command.to_string();
        let date = crate::utc_date(crate::now_ms());
        let folder = (self.root.join(SCRATCH)).join(format!("{date}-{}", &id[id.len() - 8..]));
        std::fs::create_dir_all(&folder).map_err(Error::from)?;
        let placed = async {
            let mut manifest = Manifest::new(&folder_found(&folder)?, "", author, command);
            manifest.scratch = true;
            self.place_project(manifest).await
        }
        .await;
        if placed.is_err() {
            let _ = std::fs::remove_dir(&folder);
        }
        placed
    }

    /// `projects.add` of a new folder `~/Banda/<name>`; one already there
    /// is refused, unless this command made its Project.
    async fn create_project(
        &self,
        name: &str,
        trusted: Option<bool>,
        author: Participant,
        command: CommandId,
    ) -> Result<ProjectSummary, Refusal> {
        let name = Project::plain_name(name)?;
        // The root's own folders, where the scratch Projects' and every
        // Project's Copies go, are no Project's: in any case of letters,
        // as some file systems tell none apart.
        if [SCRATCH, crate::copies::COPIES]
            .iter()
            .any(|own| own.eq_ignore_ascii_case(name))
        {
            return Err(Refusal::invalid(format!(
                "Banda keeps its own in a folder named {name}: give the Project another name."
            )));
        }
        let folder = self.root.join(name);
        if let Ok(canonical) = dunce::canonicalize(&folder) {
            return match self.at(&canonical).await {
                Some(Entry::Open(made)) if made.command() == command => Ok(made.summary()),
                _ => Err(Refusal::conflict(format!(
                    "A folder named \"{name}\" already exists in this place."
                ))),
            };
        }
        self.add_at(&folder, Some(name), true, trusted, author, command)
            .await
    }

    async fn add(&self, ask: Own<'_>, add: AddProject) -> Result<ProjectSummary, Refusal> {
        only_a_person_trusts(&ask.participant, add.trusted)?;
        let command = ask.command_id()?;
        let folder = from_home(&add.folder)?;
        // A pass reaches no Project but its own by its folder either.
        if let Ok(canonical) = folder_found(&folder)
            && let Some(entry) = self.at(&canonical).await
        {
            access::within(ask.only, Some(entry.summary().id))?;
        }
        let create = add.create == Some(true);
        let added = (self.add_at(
            &folder,
            add.name.as_deref(),
            create,
            add.trusted,
            ask.participant,
            command,
        ))
        .await?;
        self.find_sign_now(added).await
    }

    /// Adds `folder` as a Project, made first if `create` says so; the
    /// Project it already is comes back from the archive instead. A folder
    /// this call made is taken back when the Project is not. A Project is
    /// trusted as `trusted` says. Not said, a Project that already was
    /// keeps its own, and a new one is trusted unless its folder looks
    /// foreign: one this call made, by the repository it is in.
    async fn add_at(
        &self,
        folder: &Path,
        name: Option<&str>,
        create: bool,
        trusted: Option<bool>,
        author: Participant,
        command: CommandId,
    ) -> Result<ProjectSummary, Refusal> {
        let _adding = self.adding.lock().await;
        // Before anything is made: a folder made in Banda's own is left
        // there, with the folders above it.
        self.not_bandas(&folder_to_be(folder)?)?;
        let made = create && !folder.exists();
        if made {
            std::fs::create_dir_all(folder).map_err(Error::from)?;
        }
        let added = async {
            let canonical = folder_found(folder)?;
            let already = match self.at(&canonical).await {
                Some(Entry::Open(project)) => Some(match project.summary().archived {
                    true => project.change(|manifest| manifest.archived = false)?,
                    false => project.summary(),
                }),
                // Its missing folder is back: the Project opens there again.
                Some(Entry::Closed { manifest, .. }) => {
                    Some(self.open_missing(manifest.id, &canonical).await?)
                }
                None => None,
            };
            if let Some(already) = already {
                return match trusted {
                    Some(trusted)
                        if trusted != already.trusted || trusted != already.trust_said =>
                    {
                        if author.agent().is_some() {
                            return Err(only_a_person());
                        }
                        self.trusting(already.id, trusted).await
                    }
                    _ => Ok(already),
                };
            }
            let named = canonical.file_name().map(|n| n.to_string_lossy());
            let name = match (name, &named) {
                (Some(name), _) => name,
                (None, Some(named)) => named,
                (None, None) => "/",
            };
            let name = Project::name_of(name)?;
            let said = trusted == Some(true);
            let trusted = match (trusted, author.agent()) {
                (Some(trusted), _) => trusted,
                // Not trusted until its Person says so (ADR 0162).
                (None, Some(_)) => false,
                (None, None) => !foreign::look(&canonical).await.foreign,
            };
            let mut manifest = Manifest::new(&canonical, name, author, command);
            manifest.untrusted = !trusted;
            manifest.trust_said = said;
            manifest.said = said.then(|| Said::now(SaidBy::Person));
            self.place_project(manifest).await
        }
        .await;
        if made && added.is_err() {
            let _ = std::fs::remove_dir(folder);
        }
        added
    }

    /// The Project whose folder is `folder`, absolute and resolved: open, or
    /// missing it.
    pub(crate) async fn at(&self, folder: &Path) -> Option<Entry> {
        let projects = self.projects.read().await;
        (projects.values())
            .find(|s| crate::host::same(&s.folder(), folder))
            .cloned()
    }

    /// Makes the data of a new Project, whose folder exists, opens it and
    /// lists it.
    async fn place_project(&self, manifest: Manifest) -> Result<ProjectSummary, Refusal> {
        let data = project::place(&self.projects_data, &manifest, |_| Ok(()))?;
        self.open_placed(data, manifest).await
    }

    /// Opens the Project just placed in `data` and lists it; removes its
    /// data if it does not open.
    pub(crate) async fn open_placed(
        &self,
        data: PathBuf,
        manifest: Manifest,
    ) -> Result<ProjectSummary, Refusal> {
        let project = match self.open_project(data.clone(), manifest).await {
            Ok(project) => project,
            Err(error) => {
                let _ = std::fs::remove_dir_all(&data);
                return Err(error.into());
            }
        };
        let summary = project.summary();
        self.projects
            .write()
            .await
            .insert(project.id(), Entry::Open(project));
        Ok(summary)
    }

    /// Opens the missing Project `id` at `folder`, written into its
    /// `project.json`; as it was if it does not open.
    async fn open_missing(&self, id: ProjectId, folder: &Path) -> Result<ProjectSummary, Refusal> {
        let entry = self.projects.read().await.get(&id).cloned();
        let Some(Entry::Closed { data, manifest, .. }) = entry else {
            self.project(id).await?;
            return Err(Refusal::conflict("The Project's folder is not missing."));
        };
        // Tried again where it was, it reads what another Banda that held
        // it wrote, and writes nothing; located elsewhere, only if free.
        let moved = folder != manifest.folder;
        let found = if moved {
            let mut found = (*manifest).clone();
            found.folder = folder.to_owned();
            free(&data).and_then(|_held| found.write(&data))?;
            found
        } else {
            Manifest::read(&data)?
        };
        let project = match self.open_project(data.clone(), found).await {
            Ok(project) => project,
            Err(error) => {
                // Tried where it was, what it says now is its why (#2820).
                let said = crate::kernel::said(&error);
                if moved {
                    let _ = manifest.write(&data);
                } else if let Some(Entry::Closed { why, .. }) =
                    self.projects.write().await.get_mut(&id)
                {
                    *why = Some(said.into());
                }
                let refused = format!("\"{}\" did not open. {said}", manifest.name);
                return Err(Refusal::conflict(refused));
            }
        };
        let summary = project.summary();
        let mut projects = self.projects.write().await;
        // Removed while it opened: it stays removed.
        if !matches!(projects.get(&id), Some(Entry::Closed { .. })) {
            return Err(no_project());
        }
        projects.insert(id, Entry::Open(project));
        Ok(summary)
    }

    async fn browse(&self, _: Own<'_>, Browse { partial }: Browse) -> Result<Browsed, Refusal> {
        // By the text: a path ends its `.` and `..` as it reads, not as typed.
        let partial = partial.trim();
        let (parent, prefix) = match partial.rsplit_once('/') {
            Some(("", prefix)) => ("/", prefix),
            Some(split) => split,
            None => (partial, ""),
        };
        let (parent, prefix) = (from_home(parent)?, prefix.to_owned());
        let typed = from_home(partial)?;
        let parent_shown = parent.display().to_string();
        let (exists, entries) =
            tokio::task::spawn_blocking(move || (typed.is_dir(), subfolders(&parent, &prefix)))
                .await
                .map_err(|_| Error::Closed)?;
        Ok(Browsed {
            parent: parent_shown,
            exists,
            entries,
        })
    }

    async fn foreign(
        &self,
        ask: Own<'_>,
        OneFolder { folder }: OneFolder,
    ) -> Result<Foreign, Refusal> {
        let folder = folder_to_be(&from_home(&folder)?)?;
        let mut foreign = foreign::look(&folder).await;
        // A Project past the caller's wall stays unnamed.
        foreign.project = (self.at(&folder).await)
            .map(|entry| entry.summary().id)
            .filter(|id| access::within(ask.only, Some(*id)).is_ok());
        Ok(foreign)
    }

    /// Changes whether the Person trusts a Project. It waits for a Project
    /// being added or located, as `update` does, so its manifest has one
    /// writer at a time.
    async fn trust(&self, _: Own<'_>, trust: TrustProject) -> Result<ProjectSummary, Refusal> {
        let _adding = self.adding.lock().await;
        let summary = self.trusting(trust.project, trust.trusted).await?;
        Ok(self.lettered(summary).await)
    }

    /// Sets whether the Person trusts `project`, missing or open, and tells
    /// its modules when it changed, so what runs under the old trust goes.
    /// Who calls holds `adding`.
    async fn trusting(&self, project: ProjectId, trusted: bool) -> Result<ProjectSummary, Refusal> {
        let untrusted = !trusted;
        let mut projects = self.projects.write().await;
        let entry = projects.get_mut(&project).ok_or_else(no_project)?;
        if untrusted && entry.scratch() {
            return Err(Refusal::invalid(SCRATCH_TRUSTED));
        }
        let said = |manifest: &mut Manifest| say_trust(manifest, trusted);
        let (summary, changed) = match entry {
            Entry::Open(open) => {
                let changed = open.trust_said() != trusted || open.trusted() != trusted;
                let summary = open.change(said)?;
                (summary, changed.then(|| open.clone()))
            }
            Entry::Closed { data, manifest, .. } => {
                let _held = free(data)?;
                manifest.change_in(data, said)?;
                (entry.summary(), None)
            }
        };
        drop(projects);
        if let Some(project) = changed {
            for module in project.modules().iter() {
                module.trust_changed(project.module(module.name())).await;
            }
        }
        Ok(summary)
    }

    async fn update(&self, ask: Own<'_>, update: UpdateProject) -> Result<ProjectSummary, Refusal> {
        access::within(ask.only, Some(update.project))?;
        // What its Agents see is what widens their reach: the Person's to
        // say (ADR 0162, decision 3).
        if ask.participant.agent().is_some() && update.sees_others.is_some() {
            return Err(Refusal::forbidden(
                "Only a Person lets a Project's Agents see the other Projects' Panes.",
            ));
        }
        let _adding = self.adding.lock().await;
        let name = update.name.as_deref().map(Project::name_of).transpose()?;
        let words = (update.instructions.as_deref())
            .map(Project::words_of)
            .transpose()?;
        let target = update.folder.as_deref().map(from_home).transpose()?;
        let mut projects = self.projects.write().await;
        let Some(entry) = projects.get_mut(&update.project) else {
            return Err(no_project());
        };
        // A scratch Project has no name; a Project has one.
        let was = entry.scratch();
        let scratch = update.scratch.unwrap_or(was);
        // One Task's own folder has nothing to copy for another (ADR 0145).
        if update.starts_in_copy == Some(true) && scratch {
            return Err(Refusal::invalid(
                "A Task in No Project works in a folder of its own already.",
            ));
        }
        match (was, scratch, name.is_some()) {
            (false, true, _) => {
                return Err(Refusal::invalid(
                    "A Project does not go back to No Project.",
                ));
            }
            (true, true, true) => {
                return Err(Refusal::invalid(
                    "A Task in No Project has no name until it becomes a Project.",
                ));
            }
            (true, false, false) => {
                return Err(Refusal::invalid(
                    "A Project made of a Task in No Project needs a name.",
                ));
            }
            _ => {}
        }
        if target.is_some() && update.scratch != Some(false) {
            return Err(Refusal::invalid(
                "A folder move must make a Project from a Task in No Project.",
            ));
        }
        // A Task in No Project has no words of its own (ADR 0165).
        if words.is_some_and(|words| !words.is_empty()) && scratch {
            return Err(Refusal::invalid(
                "A Task in No Project has no words of its own: its Person's reach it.",
            ));
        }
        let opened = match entry {
            Entry::Open(project) => Some(project.clone()),
            _ => None,
        };
        let _moving = match (&opened, &target) {
            (Some(project), Some(_)) => Some(project.moving.try_write().map_err(|_| {
                Refusal::conflict(
                    "Another operation is using this Project. Try moving it again when it finishes.",
                )
            })?),
            _ => None,
        };
        let old = entry.folder();
        let target = if let Some(target) = target {
            let parent = target
                .parent()
                .ok_or_else(|| Refusal::invalid("Choose a folder with a parent."))?;
            let parent = folder_found(parent)?;
            let leaf = target
                .file_name()
                .ok_or_else(|| Refusal::invalid("Choose a folder name."))?;
            Some(parent.join(leaf))
        } else {
            None
        };
        let relocating = (target.as_ref()).filter(|target| !crate::host::same(target, &old));
        if let Some(target) = relocating {
            if !was {
                return Err(Refusal::invalid(
                    "Only a Task in No Project can move its folder this way.",
                ));
            }
            if std::fs::symlink_metadata(target).is_ok() {
                return Err(Refusal::conflict(
                    "The destination already exists. Choose a new folder.",
                ));
            }
            let project = opened
                .as_ref()
                .ok_or_else(|| Refusal::conflict("Locate the missing folder before moving it."))?;
            for module in project.modules().iter() {
                module.can_move(project.module(module.name())).await?;
            }
            for module in project.modules().iter() {
                module.moving(project.module(module.name())).await;
            }
        }
        // A picked picture is kept before the manifest names it.
        let data = entry.data();
        let back_to_found = matches!(update.sign, Some(None));
        let find_again = name.is_some() || back_to_found;
        let picked = (update.sign.flatten())
            .map(|pick| picked(&data, pick))
            .transpose()?;
        let change = |manifest: &mut Manifest| {
            if let Some((sign, picture)) = picked {
                manifest.sign = Some(sign);
                if picture.is_some() {
                    manifest.picture = picture;
                }
            }
            // A picture picked by hand goes; one Banda found stays.
            if back_to_found {
                manifest.sign = None;
                if (manifest.picture)
                    .take_if(|kept| kept.found.is_none())
                    .is_some()
                {
                    sign::forget(&data);
                }
            }
            if let Some(target) = &target {
                manifest.folder = target.clone();
            }
            if let Some(name) = name {
                manifest.name = name.to_owned();
            }
            if let Some(pinned) = update.pinned {
                manifest.pinned = pinned;
            }
            if let Some(archived) = update.archived {
                manifest.archived = archived;
            }
            if let Some(sees_others) = update.sees_others {
                manifest.sees_others = sees_others;
            }
            if let Some(starts_in_copy) = update.starts_in_copy {
                manifest.starts_in_copy = starts_in_copy;
            }
            if let Some(scratch) = update.scratch {
                manifest.scratch = scratch;
            }
            if let Some(words) = words {
                manifest.instructions = words.to_owned();
            }
        };
        // A missing Project keeps its name, pin and archive too.
        let result = match entry {
            Entry::Open(project) => match relocating {
                Some(target) => project.move_to(target, change),
                None => project.change(change),
            },
            Entry::Closed { data, manifest, .. } => (free(data))
                .and_then(|_held| manifest.change_in(data, change))
                .map(|()| entry.summary()),
        };
        drop(projects);
        let summary = result?;
        if find_again {
            self.find_sign_now(summary).await
        } else {
            Ok(self.lettered(summary).await)
        }
    }

    async fn sign(
        &self,
        ask: Own<'_>,
        OneProject { project }: OneProject,
    ) -> Result<Option<String>, Refusal> {
        access::within(ask.only, Some(project))?;
        let entry = self.projects.read().await.get(&project).cloned();
        let entry = entry.ok_or_else(no_project)?;
        Ok((entry.picture()).and_then(|kept| sign::data_url(&entry.data(), &kept)))
    }

    async fn instructions(
        &self,
        ask: Own<'_>,
        OneProject { project }: OneProject,
    ) -> Result<String, Refusal> {
        access::within(ask.only, Some(project))?;
        let projects = self.projects.read().await;
        projects
            .get(&project)
            .map(Entry::instructions)
            .ok_or_else(no_project)
    }

    async fn find_sign(
        &self,
        ask: Own<'_>,
        OneProject { project }: OneProject,
    ) -> Result<ProjectSummary, Refusal> {
        access::within(ask.only, Some(project))?;
        let summary = self.project(project).await?.summary();
        self.find_sign_now(summary).await
    }

    /// Refuses `resolved` when it is one of Banda's own folders, or in
    /// one: its modules would read and write Banda's data, state or
    /// config as a Project's work, from the engine (#2273). A folder that
    /// holds one, as the home folder, is not refused: it may be a Project.
    pub(crate) fn not_bandas(&self, resolved: &Path) -> Result<(), Refusal> {
        let own = |own: &PathBuf| dunce::canonicalize(own).unwrap_or_else(|_| own.clone());
        let bandas = |folder: &PathBuf| crate::host::within(resolved, &own(folder));
        match self.own.iter().any(bandas) {
            true => Err(Refusal::invalid(format!(
                "{} is Banda's own: it keeps Banda's data, state or settings, so it is no Project.",
                resolved.display()
            ))),
            false => Ok(()),
        }
    }

    /// Opens a missing Project at the folder its work is in now, written
    /// into its `project.json`. A folder that already is another Project is
    /// refused.
    async fn locate(&self, ask: Own<'_>, locate: LocateProject) -> Result<ProjectSummary, Refusal> {
        access::within(ask.only, Some(locate.project))?;
        let _adding = self.adding.lock().await;
        let folder = folder_found(&from_home(&locate.folder)?)?;
        self.not_bandas(&folder)?;
        if let Some(other) = self.at(&folder).await
            && other.summary().id != locate.project
        {
            let name = other.summary().name;
            return Err(Refusal::conflict(format!(
                "{} already is the Project \"{name}\".",
                folder.display()
            )));
        }
        let located = self.open_missing(locate.project, &folder).await?;
        self.find_sign_now(located).await
    }

    /// Takes the Project out of the list at once, and its data out of the
    /// engine's sight: `<id>.gone`, deleted once nothing holds the Project,
    /// or else on the next start. Its modules stop what runs there first,
    /// and their places in this machine's log go.
    /// A Project that is already gone is what was asked for.
    async fn remove(
        &self,
        ask: Own<'_>,
        OneProject { project }: OneProject,
    ) -> Result<(), Refusal> {
        access::within(ask.only, Some(project))?;
        self.forget(project).await
    }

    /// Takes the Project out of the list and its data out of sight, as
    /// `projects.remove` does: refused where its Copies or another Banda
    /// would lose it.
    pub(crate) async fn forget(&self, project: ProjectId) -> Result<(), Refusal> {
        // Its Copies are folders only its manifest names: forgotten with
        // it, nothing would find them again (ADR 0145, decision 5).
        if let Some(Entry::Open(open)) = self.projects.read().await.get(&project) {
            let copies = open.copies();
            if let Some(first) = copies.first() {
                let said = match copies.len() {
                    1 => format!("its Copy {}: remove it first", first.name),
                    n => format!("{n} Copies, as {}: remove them first", first.name),
                };
                return Err(Refusal::conflict(format!(
                    "This Project has {said} (projects.uncopy)."
                )));
            }
        }
        if let Some(Entry::Closed { data, .. }) = self.projects.read().await.get(&project) {
            free(data)?;
        }
        let Some(entry) = self.projects.write().await.remove(&project) else {
            return Ok(());
        };
        if let Some(machine) = &self.machine
            && let Err(error) = cursors::forget(machine, project).await
        {
            tracing::warn!(%error, "a removed Project's places in the machine's log stayed");
        }
        let gone = self.projects_data.join(format!("{project}{GONE}"));
        let project = match entry {
            Entry::Open(project) => project,
            // Nothing of it is open: its data goes now.
            Entry::Closed { data, .. } => {
                let away = put_away(&data, gone);
                tokio::task::spawn_blocking(move || crate::host::remove_all(&away));
                return Ok(());
            }
        };
        // A call that reaches it from another Project lands what it brings
        // first, and finds it removed after.
        let reached = project.reached.write().await;
        project.delete_when_closed(put_away(project.data(), gone));
        drop(reached);
        // What acts for it stops reaching Banda.
        self.passes.revoke_project(project.id());
        for module in project.modules().iter() {
            module.closing(project.module(module.name())).await;
        }
        Ok(())
    }
}

/// Moves a removed Project's `data` out of the engine's sight, to `gone`;
/// answers where it is now, in place if it would not move.
fn put_away(data: &Path, gone: PathBuf) -> PathBuf {
    match crate::host::rename(data, &gone) {
        Ok(()) => gone,
        Err(error) => {
            let shown = data.display();
            tracing::warn!(data = %shown, %error, "a removed Project's data stayed in place");
            data.to_owned()
        }
    }
}

/// The Person says now whether they trust it: trusting it is saying so,
/// and not trusting it unsays it.
pub(crate) fn say_trust(manifest: &mut Manifest, trusted: bool) {
    manifest.untrusted = !trusted;
    manifest.trust_said = trusted;
    manifest.said = trusted.then(|| Said::now(SaidBy::Person));
}

/// The folder at `folder`, resolved: refused when there is none.
pub(crate) fn folder_found(folder: &Path) -> Result<PathBuf, Refusal> {
    let canonical = match dunce::canonicalize(folder) {
        Ok(canonical) => canonical,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            let there = format!("There is no folder {}.", folder.display());
            return Err(Refusal::not_found(there));
        }
        Err(error) => return Err(Error::from(error).into()),
    };
    if !canonical.is_dir() {
        let what = format!("{} is not a folder.", folder.display());
        return Err(Refusal::invalid(what));
    }
    Ok(canonical)
}

/// The folder at `folder`, resolved; or, when it is not made yet, where it
/// will be: the nearest folder above it, resolved, with the rest as given.
pub(crate) fn folder_to_be(folder: &Path) -> Result<PathBuf, Refusal> {
    let Some(there) = (folder.ancestors()).find(|dir| dir.exists()) else {
        return folder_found(folder);
    };
    match folder.strip_prefix(there) {
        Ok(rest) if !rest.as_os_str().is_empty() => Ok(folder_found(there)?.join(rest)),
        _ => folder_found(folder),
    }
}

/// `~` or `~/…` from the home folder; any other path must be absolute.
pub(crate) fn from_home(path: &str) -> Result<PathBuf, Refusal> {
    let home = || dirs::home_dir().ok_or_else(|| Refusal::not_found("There is no home folder."));
    let path = match path.trim() {
        "~" => home()?,
        path => match path.strip_prefix("~/") {
            // `~/~/x` is a path typed again over the field's `~/`: no
            // folder named `~` is made of it.
            Some(rest) if rest == "~" || rest.starts_with("~/") => {
                return Err(Refusal::invalid(format!("{path} starts at ~ twice.")));
            }
            Some(rest) => home()?.join(rest),
            None => PathBuf::from(path),
        },
    };
    if !path.is_absolute() {
        return Err(Refusal::invalid(format!(
            "{} is not a whole path: start it at / or ~.",
            path.display()
        )));
    }
    Ok(path)
}

/// The subfolders of `parent` whose names start with `prefix`, any case,
/// by name; hidden ones only when `prefix` starts with a dot. A folder
/// that cannot be read has none.
fn subfolders(parent: &Path, prefix: &str) -> Vec<BrowsedFolder> {
    let Ok(read) = std::fs::read_dir(parent) else {
        return Vec::new();
    };
    let prefix = prefix.to_lowercase();
    let mut entries: Vec<BrowsedFolder> = read
        .filter_map(|entry| entry.ok())
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            let shown = name.to_lowercase().starts_with(&prefix)
                && (prefix.starts_with('.') || !name.starts_with('.'));
            if !shown {
                return None;
            }
            // The listing says what each is; only a link is looked through.
            let path = entry.path();
            let kind = entry.file_type().ok()?;
            let folder = kind.is_dir() || (kind.is_symlink() && path.is_dir());
            folder.then(|| BrowsedFolder {
                path: path.display().to_string(),
                name,
            })
        })
        .collect();
    entries.sort_by_key(|entry| entry.name.to_lowercase());
    entries.truncate(BROWSED);
    entries
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A guest, a machine expected for one move, reaches of the kernel's
    /// own methods a Project's move's two alone (#3064): one more is a
    /// door opened to another machine, and this set says so.
    #[test]
    fn a_guest_reaches_the_kernels_move_alone() {
        use crate::methods::MethodTable as _;
        let reached: Vec<&str> = (Kernel::method_list().into_iter())
            .filter(|method| method.guest)
            .map(|method| method.name)
            .collect();
        assert_eq!(reached, ["take_piece", "arrive"]);
        assert!(Kernel::own_guests("arrive") && !Kernel::own_guests("restore"));
    }

    #[test]
    fn a_path_from_home_starts_at_it_once() {
        let home = dirs::home_dir().unwrap();
        assert_eq!(from_home("~/code").unwrap(), home.join("code"));
        assert_eq!(from_home("~").unwrap(), home);
        assert!(from_home("~/~/code").is_err());
        assert!(from_home("~/~").is_err());
        assert!(from_home("code").is_err());
    }
}
