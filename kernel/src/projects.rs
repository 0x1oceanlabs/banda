//! The kernel's own `projects.*`: the Projects of this machine added,
//! made, trusted, changed, located and removed, and their signs; and the
//! fact `changed`, which says each of those in this machine's log.

mod closed;
mod folders;
mod going;

pub(crate) use folders::{folder_found, folder_to_be, from_home};
pub(crate) use going::Going;

use crate::access::{self, GuestFor};
use crate::cursors;
use crate::foreign::{self, Foreign};
use crate::kernel::{Entry, Kernel, ProjectSummary, no_project, present};
use crate::methods::{Asks, Kind, Nothing, Tool, needs_command_id};
use crate::project::{self, Manifest, Project, Said, SaidBy};
use crate::sign::{self, Kept, Picked, SignPick};
use crate::{CommandId, DeviceId, Error, Participant, ProjectId, Refusal};
use folders::subfolders;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use ts_rs::TS;

crate::methods! {
    Kernel(Own<'_>) as "ProjectsMethods" in "./" facts ProjectsFact {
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
        call sealed_to(crate::peek::SealedToAsk) -> crate::peek::SealedTo, Manage, read;
        /// What a Project's file on this machine says it holds, opened as
        /// `restore` opens it and refused as it would be: its Project's
        /// name, when it was made, and whether that Project is here, so
        /// it lands only as a copy. Writes nothing. Only a Person asks.
        call peek(crate::peek::PeekAsk) -> crate::peek::Peeked, Manage, read;
        /// Whether a move of the Project at `epoch` landed here: it is here
        /// at that epoch or past it. Its source asks before taking it back,
        /// as the machine expected for that Project's move: one boolean,
        /// of that Project alone.
        call landed(crate::handed::LandedAsk) -> bool, Read, guest;
        /// Moves a Project to another machine of the Person's network
        /// (ADR 0184, decision 7), its Tasks at rest: fenced here, its
        /// file sealed to that machine alone, carried and landed there
        /// under the same id. Where that machine says it never landed, it
        /// is here as it was; where it says nothing, it stays fenced till
        /// a move to it again asks it first, or `keep_here`. With `check`, it moves
        /// nothing and says what stays and what holds it now. It lands
        /// trusted only where a Person moves it.
        command move_to(crate::moves::MoveTo) -> crate::moves::Moved, Administer;
        /// Keeps a Project here that moved to a machine which does not
        /// answer, or that changed here and on another since a move: it is
        /// written to here again. The other machine is not asked, as
        /// `move_to` there does: if the Project arrived there, it goes on
        /// there apart. With `check`, it changes nothing, and says where
        /// the Project went, at which `epoch`, which keeping it takes, and
        /// what follows. Only a Person keeps one.
        command keep_here(crate::handed::KeepHere) -> crate::handed::KeptHere, Administer;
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
    pub(crate) guest: Option<GuestFor>,
    /// The device whose key opened its session at the door.
    pub(crate) device: Option<DeviceId>,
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
    /// Lists the files whose names end in `.` and this beside the folders,
    /// as `banda` for a Project's file; none lists folders alone.
    #[serde(default)]
    #[ts(optional)]
    ending: Option<String>,
}

#[derive(Serialize, TS)]
#[ts(export)]
pub struct Browsed {
    /// The folder the entries are in.
    pub parent: String,
    /// Whether the path as typed is a folder already: "Add" it, or else
    /// "Create & Add".
    pub exists: bool,
    /// Its subfolders that match, by name, and its files of the ending
    /// asked. Hidden ones only once a dot is typed.
    pub entries: Vec<BrowsedFolder>,
}

#[derive(Serialize, TS)]
#[ts(export)]
pub struct BrowsedFolder {
    pub name: String,
    pub path: String,
    /// A file's size in bytes; none for a folder.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "number")]
    pub(crate) size: Option<u64>,
    /// When a file last changed, in ms since the epoch; none for a folder.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "number")]
    pub(crate) modified: Option<i64>,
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
#[derive(Serialize, Deserialize, TS)]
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
pub(crate) const PROJECTS: &str = "projects";

/// The kernel's one fact of this machine's Projects (ADR 0127): one for
/// each Project whose line in `projects.list` reads otherwise than the
/// log last said, written as `projects` in this machine's log, its
/// subject the Project's ID and its payload a [`ProjectChanged`].
pub const PROJECT_CHANGED: &str = "changed";

crate::facts! {
    /// What the kernel writes of this machine's Projects, as `projects`.
    pub(crate) enum ProjectsFact in "./", version 1 {
        /// A Project's line in `projects.list` reads otherwise.
        #[serde(rename = "changed")]
        Changed(ProjectChanged),
    }
}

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

/// Why the scratch Project of a Thread in No Project is never untrusted.
pub(crate) const SCRATCH_TRUSTED: &str =
    "A Task in No Project is trusted: its folder is Banda's own.";

/// Where the scratch Projects' folders go, under the root (ADR 0046).
const SCRATCH: &str = "scratch";

/// Whether `name` is one of the root's own folders, where the scratch
/// Projects' and every Project's Copies go, which are no Project's: in
/// any case of letters, as some file systems tell none apart.
pub(crate) fn banda_s_own(name: &str) -> bool {
    [SCRATCH, crate::copies::COPIES]
        .iter()
        .any(|own| own.eq_ignore_ascii_case(name))
}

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
            if !crate::named::lucide(&icon) {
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

/// A new Project's folder that is there already, and is not its command's.
fn taken(name: &str) -> Refusal {
    Refusal::conflict(format!(
        "A folder named \"{name}\" already exists in this place."
    ))
}

fn only_a_person() -> Refusal {
    Refusal::forbidden("Only a Person says whether a Project is trusted.")
}

impl Kernel {
    /// Whether a command of `projects.*` runs as it arrives, outside its
    /// session's queue: making and removing a Copy, which a checkout may
    /// take minutes over, and which each Project does one at a time, and
    /// landing a Project's file, or keeping one here, which waits for a
    /// landing under way.
    pub(crate) fn own_runs_on(name: &str) -> bool {
        matches!(
            name,
            "copy" | "uncopy" | "restore" | "move_to" | "keep_here" | "take_piece" | "arrive"
        )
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
                    tx.say(&ProjectsFact::Changed(*said), Some(&subject), author)?;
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

    /// [`Kernel::tell`] of what the engine found by itself, as the owner's.
    async fn tell_found(&self) {
        self.tell(Participant::Person(self.owner())).await;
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
        let mut sources = self.sources.subscribe();
        let kernel = Arc::downgrade(self);
        tokio::spawn(async move {
            // A sign found here is said as any change is.
            match kernel.upgrade() {
                Some(kernel) => kernel.note().await,
                None => return,
            }
            for project in open {
                let Some(tell) = kernel.upgrade().map(|k| k.sources.clone()) else {
                    return;
                };
                Project::find_source(&project, tell).await;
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
            while let Some(open) = kernel.upgrade() {
                open.tell_found().await;
                drop(open);
                if sources.changed().await.is_err() {
                    break;
                }
            }
        });
    }

    /// Looks for `summary`'s Project's sign now, as one is added or named.
    pub(crate) async fn find_sign_now(
        &self,
        summary: ProjectSummary,
    ) -> Result<ProjectSummary, Refusal> {
        let Some(project) = self.discover_source(summary.id).await else {
            return Ok(self.lettered(summary).await);
        };
        let found = tokio::task::spawn_blocking(move || project.find_sign()).await;
        let summary = found.map_err(|_| Refusal::internal())??;
        Ok(self.lettered(summary).await)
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

    async fn create(
        &self,
        mut ask: Own<'_>,
        create: CreateProject,
    ) -> Result<ProjectSummary, Refusal> {
        only_a_person_trusts(&ask.participant, create.trusted)?;
        ask.participant = self.members.author_named(ask.participant);
        match (create.name, create.scratch == Some(true)) {
            (None, true) if create.trusted == Some(false) => Err(Refusal::invalid(SCRATCH_TRUSTED)),
            (None, true) => self.create_scratch(&ask).await,
            // A new folder can gain a source after it opens.
            (Some(name), false) => {
                let made = self.create_project(&name, create.trusted, &ask).await?;
                self.discover_source(made.id).await;
                Ok(self.lettered(made).await)
            }
            (Some(_), true) => Err(Refusal::invalid(
                "A scratch Project has no name until it becomes a Project.",
            )),
            (None, false) => Err(Refusal::invalid("A Project needs a name.")),
        }
    }

    /// A Project for one Thread in No Project: a new folder
    /// `scratch/<date>-<id8>` under the root, by the command, and no name.
    /// The same command again gets the Project it made, closed or not; a
    /// folder another Project has is refused.
    async fn create_scratch(&self, ask: &Own<'_>) -> Result<ProjectSummary, Refusal> {
        let command = ask.command_id()?;
        let _adding = self.adding.lock().await;
        let projects = self.projects.read().await;
        let own = |entry: &&Entry| self.made_by(entry, ask.participant, command);
        if let Some(made) = projects.values().find(own) {
            return Ok(made.summary());
        }
        drop(projects);
        // A UUIDv7 ends in its random part.
        let id = command.to_string();
        let date = crate::utc_date(crate::now_ms());
        let name = format!("{date}-{}", &id[id.len() - 8..]);
        let folder = self.root.join(SCRATCH).join(&name);
        if let Ok(canonical) = dunce::canonicalize(&folder)
            && self.at(&canonical).await.is_some()
        {
            return Err(taken(&name));
        }
        std::fs::create_dir_all(&folder).map_err(Error::from)?;
        let placed = async {
            let mut manifest = Manifest::new(&folder_found(&folder)?, "", ask.participant, command);
            manifest.scratch = true;
            self.place_project(manifest).await
        }
        .await;
        if placed.is_err() {
            let _ = std::fs::remove_dir(&folder);
        }
        placed
    }

    /// Whether `command` of `author`'s made the Project `entry` is.
    fn made_by(&self, entry: &Entry, author: Participant, command: CommandId) -> bool {
        let (by, made) = entry.made();
        made == command && self.members.author_named(by) == author
    }

    /// `projects.add` of a new folder `~/Banda/<name>`; one already there
    /// is refused, unless this command made its Project. Looked for and made
    /// under one lock, so the same command twice at once makes one.
    async fn create_project(
        &self,
        name: &str,
        trusted: Option<bool>,
        ask: &Own<'_>,
    ) -> Result<ProjectSummary, Refusal> {
        let (author, command) = (ask.participant, ask.command_id()?);
        let name = Project::plain_name(name)?;
        if banda_s_own(name) {
            return Err(Refusal::invalid(format!(
                "Banda keeps its own in a folder named {name}: give the Project another name."
            )));
        }
        let folder = self.root.join(name);
        let _adding = self.adding.lock().await;
        if let Ok(canonical) = dunce::canonicalize(&folder) {
            return match self.at(&canonical).await {
                Some(own @ Entry::Open(_)) if self.made_by(&own, author, command) => {
                    Ok(own.summary())
                }
                _ => Err(taken(name)),
            };
        }
        // One that misses its folder opens there again, but not another
        // member's; for an Agent, as its pass reaches (`add_at`).
        if let Some(missing) = self.at(&folder_to_be(&folder)?).await
            && let by @ Participant::Person(person) = self.members.author_named(missing.made().0)
            && let Participant::Person(_) = author
            && by != author
            && self.members.has(person)
        {
            return Err(Refusal::conflict(format!(
                "Another member's Project uses the name \"{name}\", but its folder is missing."
            )));
        }
        self.add_at(&folder, Some(name), true, trusted, ask).await
    }

    async fn add(&self, mut ask: Own<'_>, add: AddProject) -> Result<ProjectSummary, Refusal> {
        only_a_person_trusts(&ask.participant, add.trusted)?;
        ask.participant = self.members.author_named(ask.participant);
        let folder = from_home(&add.folder)?;
        let create = add.create == Some(true);
        let adding = self.adding.lock().await;
        let added = self.add_at(&folder, add.name.as_deref(), create, add.trusted, &ask);
        let added = added.await?;
        drop(adding);
        self.find_sign_now(added).await
    }

    /// Adds `folder` as a Project, made first if `create` says so; the
    /// Project it already is comes back from the archive instead. A folder
    /// this call made is taken back when the Project is not. A Project is
    /// trusted as `trusted` says. Not said, a Project that already was
    /// keeps its own, and a new one is trusted unless its folder looks
    /// foreign: one this call made, by the repository it is in. Who calls
    /// holds `adding`.
    async fn add_at(
        &self,
        folder: &Path,
        name: Option<&str>,
        create: bool,
        trusted: Option<bool>,
        ask: &Own<'_>,
    ) -> Result<ProjectSummary, Refusal> {
        let (author, command) = (ask.participant, ask.command_id()?);
        // Before anything is made: a folder made in Banda's own is left
        // there, with the folders above it.
        let folder = &folder_to_be(folder)?;
        self.not_bandas(folder)?;
        // Nor does a pass reach another Project by its folder, there or
        // missing. Both are asked of what is then found too.
        let reached = |there: &Option<Entry>| match there {
            Some(there) => access::within(ask.only, Some(there.summary().id)),
            None => Ok(()),
        };
        reached(&self.at(folder).await)?;
        let made = create && !folder.exists();
        if made {
            std::fs::create_dir_all(folder).map_err(Error::from)?;
        }
        let added = async {
            let canonical = folder_found(folder)?;
            self.not_bandas(&canonical)?;
            let there = self.at(&canonical).await;
            reached(&there)?;
            let already = match there {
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
        let data = project::Aside::write(&self.projects_data, &manifest, |_| Ok(()))?.place()?;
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
        Ok(self.enlist(Entry::Open(project)).await)
    }

    /// [`Kernel::open_placed`], but one whose folder is gone, or that does
    /// not open, is listed closed, with its why.
    pub(crate) async fn open_or_closed(&self, data: PathBuf, manifest: Manifest) -> ProjectSummary {
        let why = if manifest.folder.is_dir() {
            match self.open_project(data.clone(), manifest.clone()).await {
                Ok(project) => return self.enlist(Entry::Open(project)).await,
                Err(error) => {
                    tracing::error!(data = %data.display(), %error, "a Project did not open");
                    Some(crate::kernel::said(&error).into())
                }
            }
        } else {
            tracing::warn!(
                folder = %manifest.folder.display(),
                "a Project's folder is gone; it waits to be located"
            );
            None
        };
        let manifest = Box::new(manifest);
        let closed = Entry::Closed {
            data,
            manifest,
            why,
        };
        self.enlist(closed).await
    }

    /// Lists the Project `entry` is.
    async fn enlist(&self, entry: Entry) -> ProjectSummary {
        let summary = entry.summary();
        self.projects.write().await.insert(summary.id, entry);
        self.opened.send_replace(());
        summary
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
        self.opened.send_replace(());
        Ok(summary)
    }

    async fn browse(
        &self,
        _: Own<'_>,
        Browse { partial, ending }: Browse,
    ) -> Result<Browsed, Refusal> {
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
        let (exists, entries) = tokio::task::spawn_blocking(move || {
            (
                typed.is_dir(),
                subfolders(&parent, &prefix, ending.as_deref()),
            )
        })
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
        let find_again = target.is_some() || name.is_some() || back_to_found;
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
            access::within(ask.only, Some(other.summary().id))?;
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

    /// Whether [`Kernel::forget`] takes the Project, or why not.
    pub(crate) async fn may_go(&self, project: ProjectId) -> Result<(), Refusal> {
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
        Ok(())
    }

    /// Lets go of `project`, none of whose data in `data` is open: what
    /// acts for it stops reaching Banda, and its data goes.
    pub(crate) async fn closed_goes(&self, project: ProjectId, data: &Path) {
        self.forget_places(project).await;
        self.passes.revoke_project(project);
        let (away, hold) = self.put_away(project, data);
        tokio::task::spawn_blocking(move || {
            let _hold = hold;
            crate::host::remove_all(&away)
        });
    }

    /// Lets go of the places `project`'s modules kept in the machine's log.
    async fn forget_places(&self, project: ProjectId) {
        if let Some(machine) = &self.machine
            && let Err(error) = cursors::forget(machine, project).await
        {
            tracing::warn!(%error, "a removed Project's places in the machine's log stayed");
        }
    }

    /// Takes the Project out of the list and its data out of sight, as
    /// `projects.remove` does: refused where its Copies or another Banda
    /// would lose it.
    pub(crate) async fn forget(&self, project: ProjectId) -> Result<(), Refusal> {
        self.may_go(project).await?;
        self.goes(project).await;
        Ok(())
    }

    /// [`Kernel::forget`], once [`Kernel::may_go`] let it.
    pub(crate) async fn goes(&self, project: ProjectId) {
        // Till its modules closed, which know it by its ID alone.
        let _closing = self.going.holds(project);
        // Taken first, so no list waits for what follows.
        let entry = self.projects.write().await.remove(&project);
        let project = match entry {
            None => return,
            Some(Entry::Closed { data, .. }) => return self.closed_goes(project, &data).await,
            Some(Entry::Open(project)) => project,
        };
        self.forget_places(project.id()).await;
        // A call that reaches it from another Project lands what it brings
        // first, and finds it removed after.
        let reached = project.reached.write().await;
        let (away, in_place) = self.put_away(project.id(), project.data());
        project.delete_when_closed(away, in_place);
        drop(reached);
        // What acts for it stops reaching Banda.
        self.passes.revoke_project(project.id());
        for module in project.modules().iter() {
            module.closing(project.module(module.name())).await;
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::PersonId;

    /// Its readers name its kind by [`PROJECT_CHANGED`]: the kind its
    /// declaration writes.
    #[test]
    fn its_readers_name_the_kind_it_writes() {
        let changed = ProjectsFact::Changed(ProjectChanged {
            project: ProjectId::new(),
            change: ProjectChange::Added,
        });
        let said = serde_json::to_value(changed).unwrap();
        assert_eq!(said["kind"], PROJECT_CHANGED);
    }

    fn asks(participant: Participant, command: CommandId) -> Own<'static> {
        Own {
            participant,
            method: "projects.create",
            only: None,
            command: Some(command),
            strict: true,
            guest: None,
            device: None,
        }
    }

    fn new(create: serde_json::Value) -> CreateProject {
        serde_json::from_value(create).unwrap()
    }

    fn named(name: &str) -> CreateProject {
        new(serde_json::json!({ "name": name }))
    }

    /// A Project `by` made with `command` in `folder`, which is gone.
    async fn missing(
        kernel: &Kernel,
        folder: &Path,
        by: Participant,
        command: CommandId,
    ) -> ProjectId {
        let manifest = Manifest::new(folder, "Gone", by, command);
        let aside = project::Aside::write(&kernel.projects_data, &manifest, |_| Ok(()));
        let data = aside.unwrap().place().unwrap();
        kernel.open_or_closed(data, manifest).await.id
    }

    /// A command finds the Project it made whichever name its Person came
    /// by, and once the machine has that name no more. One that misses its
    /// folder opens there again by its name, but not while
    /// another member made it.
    #[tokio::test]
    async fn a_project_is_its_persons_by_each_name_they_have() {
        let root = tempfile::tempdir().unwrap();
        let (owner, network) = (PersonId::new(), PersonId::new());
        let kernel = Kernel::builder(root.path(), root.path().join(".data"), owner).open();
        let kernel = kernel.await.unwrap();
        let [owner, by_network] = [owner, network].map(Participant::Person);
        kernel.members.also_named(vec![network]);
        let [arc, old] = [(); 2].map(|()| CommandId::new());
        let made = kernel.create(asks(by_network, arc), named("Arc")).await;
        let made = made.unwrap().id;
        // Kept by that name, as before it was read as the owner's.
        let folder = dunce::canonicalize(root.path()).unwrap().join("Old");
        std::fs::create_dir(&folder).unwrap();
        let kept = Manifest::new(&folder, "Old", by_network, old);
        let kept = kernel.place_project(kept).await.unwrap().id;
        let again = kernel.create(asks(owner, old), named("Old")).await;
        assert_eq!(again.unwrap().id, kept);
        kernel.members.also_named(Vec::new());
        let again = kernel.create(asks(owner, arc), named("Arc")).await;
        assert_eq!(again.unwrap().id, made);
        let gone = folder.with_file_name("Gone");
        let gone = missing(&kernel, &gone, owner, CommandId::new()).await;
        let scratch = CommandId::new();
        let closed = missing(&kernel, &folder.with_file_name("Closed"), owner, scratch).await;
        let again = new(serde_json::json!({ "scratch": true }));
        let again = kernel.create(asks(owner, scratch), again).await;
        assert_eq!(again.unwrap().id, closed);
        let other = asks(Participant::Person(PersonId::new()), CommandId::new());
        let refused = kernel.create(other, named("Gone")).await.unwrap_err();
        assert_eq!(refused.code, crate::Code::Conflict);
        let again = kernel.create(asks(owner, CommandId::new()), named("Gone"));
        assert_eq!(again.await.unwrap().id, gone);
        // Who made this one is a member no more.
        let max = PersonId::new();
        (kernel.members).change_about(|about| _ = about.insert(max, Default::default()));
        let left = folder.with_file_name("Left");
        let left = missing(&kernel, &left, Participant::Person(max), CommandId::new()).await;
        let again = kernel.create(asks(owner, CommandId::new()), named("Left"));
        assert_eq!(again.await.unwrap().id, left);
    }

    /// An Agent that adds the folder of a Project being made, or of one that
    /// misses it, or goes there and back, is told of it no more than of one
    /// that was there.
    #[tokio::test]
    async fn a_pass_does_not_reach_a_project_as_it_is_made() {
        let root = tempfile::tempdir().unwrap();
        let owner = PersonId::new();
        let kernel = Kernel::builder(root.path(), root.path().join(".data"), owner).open();
        let kernel = kernel.await.unwrap();
        let person = Participant::Person(owner);
        let gone = dunce::canonicalize(root.path()).unwrap().join("Gone");
        missing(&kernel, &gone, person, CommandId::new()).await;
        let agent = Participant::Agent(crate::AgentId::new());
        let held = |command| Own {
            only: Some(ProjectId::new()),
            ..asks(agent, command)
        };
        let add = |folder: &str| {
            let add = serde_json::json!({ "folder": root.path().join(folder), "create": true });
            kernel.add(held(CommandId::new()), serde_json::from_value(add).unwrap())
        };
        let refused = |added: Result<ProjectSummary, Refusal>| {
            assert_eq!(added.unwrap_err().code, crate::Code::Forbidden);
        };
        refused(add("Gone").await);
        refused(add("nowhere/../Gone").await);
        refused(kernel.create(held(CommandId::new()), named("Gone")).await);
        assert!(!gone.exists() && !root.path().join("nowhere").exists());
        // One it made itself it gets by the same command, while it is there.
        let own = CommandId::new();
        let its = kernel.create(held(own), named("Its")).await.unwrap().id;
        let again = kernel.create(held(own), named("Its")).await;
        assert_eq!(again.unwrap().id, its);
        refused(add("Its").await);
        let making = kernel.create(asks(person, CommandId::new()), named("Arc"));
        let (made, added) = tokio::join!(making, add("Arc"));
        let arc = made.unwrap();
        refused(added);
        // Nor is it named as an Agent locates its own Project there.
        let locate = serde_json::json!({ "project": its, "folder": arc.folder });
        let only = Some(its);
        let locates = Own { only, ..held(own) };
        refused(
            kernel
                .locate(locates, serde_json::from_value(locate).unwrap())
                .await,
        );
    }

    /// A guest, a machine expected for one move, reaches of the kernel's
    /// own methods a Project's move's three alone (#3064): one more is a
    /// door opened to another machine, and this set says so.
    #[test]
    fn a_guest_reaches_the_kernels_move_alone() {
        use crate::methods::MethodTable as _;
        let reached: Vec<&str> = (Kernel::method_list().into_iter())
            .filter(|method| method.guest)
            .map(|method| method.name)
            .collect();
        assert_eq!(reached, ["landed", "take_piece", "arrive"]);
        assert!(Kernel::method_guests("arrive") && !Kernel::method_guests("restore"));
    }
}
