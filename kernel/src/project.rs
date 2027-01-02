//! A Project is any folder on this machine (ADR 0005, decision 6; ADR 0026):
//! the folder holds the work alone, and what Banda keeps for it lives in
//! the engine's data, in `projects/<id>/`: `project.json`, which names the
//! folder, the SQLite, the lock, and the modules' files.

use crate::access::Members;
use crate::environment::Environment;
use crate::kernel::Entry;
use crate::module::Module;
use crate::outbox::{self, Boot};
use crate::passes::{Pass, Passes};
use crate::running::Running;
use crate::sign::{Kept, Picked, Sign};
use crate::store::Store;
use crate::window::Window;
use crate::{
    AgentId, CommandId, Error, Participant, PersonId, ProjectId, ProjectSummary, Refusal, now_ms,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::fs::{File, TryLockError};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;
use tokio::sync::{RwLock, watch};
use uuid::Uuid;

mod arrival;
mod asks;
mod came;
mod discovery;
mod landed;
mod log;
mod modules;
mod opening;
mod reads;
mod settled;
pub(crate) use arrival::{Arrival, Coming, arrive};
use log::Reaction;
pub use log::{Committed, Tally};
pub use modules::ReadEverywhere;
use opening::opened_store;
pub(crate) use reads::read_here;

pub(crate) const MANIFEST: &str = "project.json";
pub(crate) const LOCK: &str = "project.lock";
pub(crate) const DATABASE: &str = "project.sqlite3";
/// A Project's data while it is being written, before it is renamed into
/// place: the engine opens none of these, and clears them.
pub(crate) const UNFINISHED: &str = ".new";
/// A removed Project's data until it is deleted: the engine opens none of
/// these either, and clears them.
pub(crate) const GONE: &str = ".gone";

#[derive(Clone, Serialize, Deserialize)]
pub(crate) struct Manifest {
    /// Discovered on this machine. Never written to a Project file.
    #[serde(skip)]
    source: Option<String>,
    pub id: ProjectId,
    pub name: String,
    /// The Project's folder, absolute. Empty in a manifest from before
    /// ADR 0026, which sat in the folder itself.
    #[serde(default)]
    pub folder: PathBuf,
    pub author: Participant,
    /// The command that made it: the same command again gets this Project.
    pub command: CommandId,
    pub created_at: i64,
    /// Pinned Projects come first in the Project pickers (ADR 0026).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub pinned: bool,
    /// Hidden from the Project pickers; its Threads and files are kept.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub archived: bool,
    /// Its Agents see the other Projects' Panes, as their Person let them
    /// (ADR 0032).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub sees_others: bool,
    /// One Thread's Project in No Project (ADR 0046): its folder is under
    /// `scratch/`, and it has no name until the Person makes a Project of it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub scratch: bool,
    /// What the Person picked as its sign (ADR 0070); none for a picture
    /// Banda found, or letters.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sign: Option<Picked>,
    /// The picture kept beside it as `sign.<ext>`, found or picked.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub picture: Option<Kept>,
    /// The Person does not trust it ([`ProjectSummary::trusted`]). A
    /// manifest that does not say is trusted, as every one from before is.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub untrusted: bool,
    /// The Person said they trust it, as they added it or later
    /// ([`ProjectSummary::trust_said`]); one trusted only as nothing marked
    /// it foreign was not said so.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub trust_said: bool,
    /// Who said it, and when, where it is said: the Person, or the upgrade
    /// that brought the fence, for a Project trusted before it. None where
    /// it was said before this was kept.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub said: Option<Said>,
    /// Its Copies (ADR 0145), the first made first.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub copies: Vec<crate::ProjectCopy>,
    /// What starts in it starts in a Copy ([`ProjectSummary::starts_in_copy`]).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub starts_in_copy: bool,
    /// Its words to its Agents (ADR 0165, decision 5): up to
    /// [`WORDS_MOST`](crate::WORDS_MOST) characters, with no blank ends;
    /// empty when it says none, as a Project in No Project always does. Not
    /// in its summary: the list goes to every window and Agent that asks.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub instructions: String,
    /// The words it came with, from a file or from a machine outside the
    /// network, till its Person says its Agents read them: apart from
    /// `instructions`, so nothing that reads those reads these.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub(crate) instructions_waiting: String,
    /// Which [`VERSION`] wrote it: none in a manifest from before the fence,
    /// whose trust the upgrade says once ([`crate::old::said_before_fence`]).
    #[serde(default)]
    pub version: u32,
}

/// The version of the manifests this engine writes: 1 from the fence on
/// (ADR 0083, F0-3).
pub(crate) const VERSION: u32 = 1;

/// Who said the Person trusts a Project, and when ([`Manifest::said`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Said {
    pub by: SaidBy,
    /// When, in ms since the epoch.
    pub at: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum SaidBy {
    /// The Person: in the trust step as they added it, or with
    /// `projects.trust`.
    Person,
    /// The upgrade that brought the fence, once, for a Project that was
    /// trusted then (Roma, 2026-11-08).
    Upgrade,
}

impl Said {
    /// Said by `by`, now.
    pub fn now(by: SaidBy) -> Said {
        Said { by, at: now_ms() }
    }
}

impl Manifest {
    /// A new Project's manifest, for its folder `folder`.
    pub fn new(folder: &Path, name: &str, author: Participant, command: CommandId) -> Manifest {
        Manifest {
            source: None,
            id: ProjectId::new(),
            name: name.to_owned(),
            folder: folder.to_owned(),
            author,
            command,
            created_at: now_ms(),
            pinned: false,
            archived: false,
            sees_others: false,
            scratch: false,
            sign: None,
            picture: None,
            untrusted: false,
            trust_said: false,
            said: None,
            copies: Vec::new(),
            starts_in_copy: false,
            instructions: String::new(),
            instructions_waiting: String::new(),
            version: VERSION,
        }
    }

    /// What the window lists of it; `missing` when its folder is gone.
    pub fn summary(&self, missing: bool) -> ProjectSummary {
        ProjectSummary {
            source: self.source.clone(),
            id: self.id,
            name: self.name.clone(),
            folder: self.folder.display().to_string(),
            pinned: self.pinned,
            archived: self.archived,
            sees_others: self.sees_others,
            starts_in_copy: self.starts_in_copy,
            scratch: self.scratch,
            missing,
            closed: None,
            sign: Sign::of(&self.name, self.sign.as_ref(), self.picture.as_ref()),
            trusted: !self.untrusted,
            trust_said: !self.untrusted && self.trust_said,
            instructions_wait: !self.instructions_waiting.is_empty(),
        }
    }

    pub fn read(data: &Path) -> Result<Manifest, Error> {
        let mut manifest: Manifest = serde_json::from_slice(&std::fs::read(data.join(MANIFEST))?)?;
        let journal = data.join("move.json");
        if journal.exists() {
            let next: Manifest = serde_json::from_slice(&std::fs::read(&journal)?)?;
            if !manifest.folder.exists() && next.folder.is_dir() {
                next.write(data)?;
                manifest = next;
            }
            std::fs::remove_file(journal)?;
        }
        Ok(manifest)
    }

    /// Changes it with `change`, kept only once it is written to `data`.
    pub(crate) fn change_in(
        &mut self,
        data: &Path,
        change: impl FnOnce(&mut Manifest),
    ) -> Result<(), Error> {
        let mut changed = self.clone();
        change(&mut changed);
        changed.write(data)?;
        *self = changed;
        Ok(())
    }

    /// Writes it whole or not at all: beside, then renamed over the old.
    pub fn write(&self, data: &Path) -> Result<(), Error> {
        Ok(write_whole(
            &data.join(MANIFEST),
            &serde_json::to_vec_pretty(self)?,
        )?)
    }
}

/// Writes `bytes` to `path` whole or not at all: beside it first, then
/// renamed into place.
pub(crate) fn write_whole(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let mut aside = path.as_os_str().to_owned();
    aside.push(UNFINISHED);
    std::fs::write(&aside, bytes)?;
    crate::host::rename(Path::new(&aside), path)
}

/// What a Project shares with the engine and every other Project.
pub(crate) struct Shared {
    /// Who may do what here (ADR 0179): the machine's, one for every
    /// Project.
    pub members: Arc<Members>,
    pub passes: Arc<Passes>,
    pub window: Arc<Window>,
    /// Where its programs run (ADR 0084).
    pub environment: Arc<dyn Environment>,
    /// What makes its Copies, and where (ADR 0145).
    pub copies: crate::copies::Copies,
    /// This machine's scope; none for the machine itself.
    pub machine: Option<Arc<Project>>,
    /// Every Project, for the machine itself only: weak, as each Project holds
    /// the machine.
    pub projects: Option<std::sync::Weak<RwLock<BTreeMap<ProjectId, Entry>>>>,
    /// The road to the Person's other machines, for the machine itself
    /// only.
    pub peers: Option<Arc<crate::peers::Peers>>,
    /// The newer build this start came back from, whose steps a store
    /// takes back ([`KernelBuilder::back_from`](crate::KernelBuilder::back_from)).
    pub(crate) back_from: Option<String>,
}

/// A Project's data written aside, as `projects/<id>.new`, until it is
/// whole: gone with this unless it was put in place, so no start finds half
/// a Project.
pub(crate) struct Aside(PathBuf);

impl Aside {
    /// Writes a Project's data aside: `fill` writes it, and `manifest`
    /// joins it.
    pub(crate) fn write(
        projects: &Path,
        manifest: &Manifest,
        fill: impl FnOnce(&Path) -> Result<(), Error>,
    ) -> Result<Aside, Error> {
        // Said now, not once all of it is written.
        if projects.join(manifest.id.to_string()).exists() {
            return Err(std::io::Error::from(std::io::ErrorKind::AlreadyExists).into());
        }
        let aside = Aside(projects.join(format!("{}{UNFINISHED}", manifest.id)));
        if aside.path().exists() {
            crate::host::remove_all(aside.path())?;
        }
        std::fs::create_dir_all(aside.path())?;
        fill(aside.path())?;
        manifest.write(aside.path())?;
        Ok(aside)
    }

    /// Where it is, till it is put in place.
    pub(crate) fn path(&self) -> &Path {
        &self.0
    }

    /// Puts it in place, as `projects/<id>`, and answers where that is.
    pub(crate) fn place(self) -> Result<PathBuf, Error> {
        let place = self.0.with_extension("");
        crate::host::rename(&self.0, &place)?;
        Ok(place)
    }
}

impl Drop for Aside {
    fn drop(&mut self) {
        // Put in place, there is none.
        let _ = crate::host::remove_all(&self.0);
    }
}

pub struct Project {
    id: ProjectId,
    /// Held to read while a call runs in it, and to write while its folder
    /// moves: shared, so a call that reaches it from another Project holds
    /// it too ([`Call::other`](crate::Call::other)).
    pub(crate) moving: Arc<tokio::sync::RwLock<()>>,
    /// Held to read by a call that reaches it from another Project, and to
    /// write as it is removed: its data is put away only once what such a
    /// call brought it has landed ([`Call::other`](crate::Call::other)).
    pub(crate) reached: Arc<tokio::sync::RwLock<()>>,
    /// `projects/<id>/` in the engine's data.
    data: PathBuf,
    /// Its `project.json`, as the Person changes its name, pin and archive.
    /// Its ID stays fixed; a promotion may move its folder.
    pub(crate) manifest: std::sync::Mutex<Manifest>,
    /// Where its data went once it was removed, deleted as it closes, with
    /// its removal's hold where that is its place still.
    removed: std::sync::Mutex<Option<(PathBuf, Option<Arc<()>>)>>,
    members: Arc<Members>,
    store: Store,
    /// The modules that run here, and what the Apps among them publish.
    pub(crate) running: Running,
    passes: Arc<Passes>,
    pub(crate) window: Arc<Window>,
    pub(crate) environment: Arc<dyn Environment>,
    copies: crate::copies::Copies,
    /// Held while a Copy is made or removed: one at a time.
    copying: tokio::sync::Mutex<()>,
    /// Held while it moves from here: its fence is that move's own.
    pub(crate) handing: tokio::sync::Mutex<()>,
    /// How far each module's listener of this log has reacted, by its
    /// key: see [`ModuleProject::listen`].
    reactions: std::sync::Mutex<HashMap<String, Reaction>>,
    /// This machine's scope, which its modules may hear (ADR 0040,
    /// decision 3); none for the machine itself, or with no module of it.
    machine: Option<Arc<Project>>,
    /// Every Project of this machine, for the machine's own scope, whose
    /// modules count them: none for a Project. Weak, as each Project holds the
    /// machine.
    projects: Option<std::sync::Weak<RwLock<BTreeMap<ProjectId, Entry>>>>,
    /// The road to the Person's other machines, for the machine's own
    /// scope: none for a Project.
    pub(crate) peers: Option<Arc<crate::peers::Peers>>,
    /// Dropped with the Project: what hears the machine for it ends then.
    open: watch::Sender<()>,
    /// Dropped on rediscovery or close to cancel the previous watch.
    source_watch: std::sync::Mutex<Option<tokio::sync::oneshot::Sender<()>>>,
    /// The engine's run that opened it: it owns the effects the engine runs,
    /// and its clock times the workers' leases.
    boot: Boot,
    /// Held while the Project is open, so one engine at a time writes it.
    lock: Option<File>,
}

impl Project {
    /// A Project's name, which the Person may change: it names no folder.
    pub(crate) fn name_of(name: &str) -> Result<&str, Refusal> {
        let name = name.trim();
        if name.is_empty() || name.chars().count() > 64 || name.contains(char::is_control) {
            return Err(Refusal::invalid("A Project's name is 1 to 64 characters."));
        }
        Ok(name)
    }

    /// A Project's words to its Agents as it keeps them: with no blank
    /// ends, up to [`WORDS_MOST`](crate::WORDS_MOST) characters.
    pub(crate) fn words_of(words: &str) -> Result<&str, Refusal> {
        crate::words(words).ok_or_else(|| {
            Refusal::invalid(format!(
                "A Project's words hold up to {} characters.",
                crate::WORDS_MOST
            ))
        })
    }

    /// The name as a Project's folder takes it; on Windows, not one that
    /// Windows refuses for a folder.
    pub(crate) fn plain_name(name: &str) -> Result<&str, Refusal> {
        let plain = crate::plain_name(name).ok_or_else(|| {
            Refusal::invalid(
                "A Project's name is 1 to 64 characters, with no slashes and no leading dot.",
            )
        })?;
        match crate::host::refused_name(plain) {
            Some(why) => Err(Refusal::invalid(why)),
            None => Ok(plain),
        }
    }

    /// `data` is the Project's `projects/<id>/`, and `manifest` the one there,
    /// which names the folder.
    pub(crate) async fn open(
        data: PathBuf,
        manifest: Manifest,
        modules: Arc<[Arc<dyn Module>]>,
        added: Vec<&'static str>,
        engine: Shared,
        boot: &Boot,
    ) -> Result<Arc<Project>, Error> {
        let Shared {
            members,
            passes,
            window,
            environment,
            copies,
            machine,
            projects,
            peers,
            back_from,
        } = engine;
        // The machine's scope alone reaches every Project.
        let of_machine = projects.is_some();
        let folder = manifest.folder.clone();
        if !folder.is_dir() {
            return Err(Refusal::not_found(format!(
                "The Project's folder {} is not there.",
                folder.display()
            ))
            .into());
        }
        let lock = locked(&data.join(LOCK))?;
        let mut times = opening::Opening::begin(manifest.id);
        let (at, run) = (data.clone(), modules.clone());
        let store =
            tokio::task::spawn_blocking(move || opened_store(&at, &run, back_from.as_deref()))
                .await
                .map_err(|_| Error::Closed)??;
        times.stepped = times.since();
        for off in store.off() {
            tracing::error!(
                module = off.module, data = %data.display(), why = %off.words(),
                "a module is turned off in a Project: its tables did not come up to date"
            );
        }
        // The window stands on the machine's modules, so its scope opens
        // with all of them or not at all, before any of them is told.
        if of_machine && let Some(off) = store.off().first() {
            let words = format!("{} did not start. {}", off.module, off.words());
            return Err(Refusal::conflict(words).into());
        }
        // What is turned off here runs nothing here: no call, no effect,
        // no listener, and it is told of nothing.
        let modules: Arc<[_]> = (modules.iter())
            .filter(|module| store.off_of(module.name()).is_none())
            .cloned()
            .collect();
        let project = Arc::new(Project {
            id: manifest.id,
            moving: Default::default(),
            reached: Default::default(),
            data,
            manifest: std::sync::Mutex::new(manifest),
            removed: Default::default(),
            members,
            store,
            running: Running::new(modules, added),
            passes,
            window,
            environment,
            copies,
            copying: tokio::sync::Mutex::new(()),
            handing: Default::default(),
            reactions: Default::default(),
            machine,
            projects,
            peers,
            open: watch::Sender::new(()),
            source_watch: Default::default(),
            boot: boot.clone(),
            lock: Some(lock),
        });
        // What the last boot left is the engine's to pick up, whoever's
        // call opened the Project (ADR 0190).
        let picked_up = async {
            // Before any module of the machine opens: one may ask who a
            // Person is (#5272).
            if of_machine {
                project.members.read_from(&project).await?;
            }
            let recovering = Instant::now();
            outbox::recover(&project).await?;
            times.recovered = recovering.elapsed();
            let opening = Instant::now();
            // Each module picks up what the last boot left before any effect runs.
            for module in project.modules().iter() {
                module.opened(project.module(module.name())).await?;
            }
            times.opened = opening.elapsed();
            project.store.fence_as_logged().await
        };
        let picked_up = crate::events::within(crate::events::Source::engine(), picked_up).await;
        times.ended(picked_up.is_ok());
        picked_up?;
        tokio::spawn(outbox::work(Arc::downgrade(&project)));
        Ok(project)
    }

    pub fn id(&self) -> ProjectId {
        self.id
    }

    pub fn folder(&self) -> PathBuf {
        self.manifest.lock().unwrap().folder.clone()
    }

    /// What Banda keeps for this Project, outside its folder.
    pub fn data(&self) -> &Path {
        &self.data
    }

    /// Who made it, as its file names them, and by which command.
    pub(crate) fn made(&self) -> (Participant, CommandId) {
        let manifest = self.manifest.lock().unwrap();
        (manifest.author, manifest.command)
    }

    pub fn owner(&self) -> PersonId {
        self.members.owner()
    }

    /// Who may do what in it: the machine's members.
    pub(crate) fn members(&self) -> &Members {
        &self.members
    }

    /// Whether its Agents see the other Projects' Panes (ADR 0032).
    pub fn sees_others(&self) -> bool {
        self.manifest.lock().unwrap().sees_others
    }

    /// Whether it is one Thread's Project, in No Project (ADR 0046).
    pub fn scratch(&self) -> bool {
        self.manifest.lock().unwrap().scratch
    }

    /// Whether the Person trusts it ([`ProjectSummary::trusted`]).
    pub fn trusted(&self) -> bool {
        !self.manifest.lock().unwrap().untrusted
    }

    /// Whether the Person said they trust it
    /// ([`ProjectSummary::trust_said`]).
    pub fn trust_said(&self) -> bool {
        let manifest = self.manifest.lock().unwrap();
        !manifest.untrusted && manifest.trust_said
    }

    pub fn summary(&self) -> ProjectSummary {
        self.manifest.lock().unwrap().summary(false)
    }

    /// Its words to its Agents ([`Manifest::instructions`]).
    pub(crate) fn instructions(&self) -> String {
        self.manifest.lock().unwrap().instructions.clone()
    }

    /// Changes its `project.json` with `change`, and keeps it once written.
    pub(crate) fn change(
        &self,
        change: impl FnOnce(&mut Manifest),
    ) -> Result<ProjectSummary, Error> {
        (self.manifest.lock().unwrap()).change_in(&self.data, change)?;
        Ok(self.summary())
    }

    /// Journal the next manifest before renaming. A restart finishes a move
    /// whose rename succeeded before the manifest could be written.
    pub(crate) fn move_to(
        &self,
        target: &Path,
        change: impl FnOnce(&mut Manifest),
    ) -> Result<ProjectSummary, Error> {
        let mut manifest = self.manifest.lock().unwrap();
        let mut next = manifest.clone();
        change(&mut next);
        let journal = self.data.join("move.json");
        let pending = self.data.join("move.pending");
        let file = std::fs::File::create(&pending)?;
        serde_json::to_writer(&file, &next)?;
        file.sync_all()?;
        drop(file);
        crate::host::rename(&pending, &journal)?;
        // No watch holds the folder as it moves: Windows moves no folder
        // that one holds, and elsewhere one would hear it by its old name.
        let released = banda_system::kernel::let_go_under(&manifest.folder);
        if let Err(error) = crate::host::move_folder(&manifest.folder, target) {
            // It stayed, and is watched again.
            drop(released);
            std::fs::remove_file(&journal)?;
            return Err(
                Refusal::conflict(format!("The folder could not be moved: {error}")).into(),
            );
        }
        released.moved();
        // The journal is authoritative if writing project.json fails. Keep the
        // live path correct too; a retry must never create another Project.
        *manifest = next;
        manifest.write(&self.data)?;
        std::fs::remove_file(journal)?;
        Ok(manifest.summary(false))
    }

    /// This Project as one module sees it.
    pub(crate) fn module(self: &Arc<Self>, module: &'static str) -> ModuleProject {
        ModuleProject {
            project: self.clone(),
            module,
            taken: None,
            copy: None,
            at_most_member: false,
        }
    }

    /// Its Copies (ADR 0145), the first made first.
    pub fn copies(&self) -> Vec<crate::ProjectCopy> {
        self.manifest.lock().unwrap().copies.clone()
    }

    /// Its Copy named `name`.
    pub fn copy_named(&self, name: &str) -> Result<crate::ProjectCopy, Refusal> {
        let copies = &self.manifest.lock().unwrap().copies;
        let found = copies.iter().find(|copy| copy.name == name).cloned();
        found.ok_or_else(|| Refusal::not_found(format!("This Project has no Copy named {name}.")))
    }

    /// What makes its Copies, or why it has none.
    fn copier(&self) -> Result<&Arc<dyn crate::Copier>, Refusal> {
        (self.copies.copier.as_ref())
            .ok_or_else(|| Refusal::invalid("Nothing here makes a Copy of a Project's folder."))
    }

    /// Whether a Copy of its folder can be made, or why not, in plain
    /// words.
    pub async fn may_copy(&self) -> Result<(), Refusal> {
        let copier = self.copier()?;
        copier.takes(&self.folder(), self.environment.clone()).await
    }

    /// Makes a Copy of its folder named `name`, in a new folder under the
    /// root's `copies/`, and keeps it. Refused when it has one of that
    /// name, or its folder cannot be copied, as one that is no git
    /// repository.
    pub async fn copy(&self, name: &str) -> Result<crate::ProjectCopy, Refusal> {
        let name = crate::copies::checked(name)?;
        let copier = self.copier()?;
        let _one = self.copying.lock().await;
        if self.copy_named(name).is_ok() {
            return Err(Refusal::conflict(format!(
                "This Project has a Copy named {name} already."
            )));
        }
        let of = self.folder();
        let home = crate::copies::home(&self.copies.root, &of, &self.id.to_string());
        let folder = home.join(name);
        if folder.exists() {
            return Err(Refusal::conflict(format!(
                "{} is there already: a Copy needs a folder of its own.",
                folder.display()
            )));
        }
        std::fs::create_dir_all(&home).map_err(Error::from)?;
        let made = copier
            .make(&of, self.environment.clone(), &folder, name)
            .await?;
        let copy = crate::ProjectCopy {
            name: name.to_owned(),
            folder,
            branch: made.branch,
            base: made.base,
            from: made.from,
            made_at: now_ms(),
        };
        self.change(|manifest| manifest.copies.push(copy.clone()))?;
        Ok(copy)
    }

    /// Its Copy `name`, its folder made again from its branch when it is
    /// gone, as one removed by hand: what was committed there comes back,
    /// and its Task goes on in it. One whose folder is there is as it is.
    pub async fn copy_again(&self, name: &str) -> Result<crate::ProjectCopy, Refusal> {
        let _one = self.copying.lock().await;
        let copy = self.copy_named(name)?;
        if copy.folder.is_dir() {
            return Ok(copy);
        }
        let (of, environment) = (self.folder(), self.environment.clone());
        self.copier()?.again(&of, environment, &copy).await?;
        Ok(copy)
    }

    /// The Copies its file `carried` as it landed here, each made in its
    /// folder with the work it held. One not made keeps that work on a
    /// branch, as the Copier says, and its Task's next turn makes it again
    /// from its own.
    pub(crate) async fn copies_landed(&self, carried: &[(String, crate::Bundled)]) {
        let Ok(copier) = self.copier() else {
            return;
        };
        let _one = self.copying.lock().await;
        for (name, held) in carried {
            let Ok(copy) = self.copy_named(name) else {
                continue;
            };
            // git makes the folders that lead to it.
            let (of, environment) = (self.folder(), self.environment.clone());
            let made = copier.unbundle_copy(&of, environment, &copy, held).await;
            if let Err(refused) = made {
                tracing::warn!(copy = name, refused = %refused.message, "not made from its file");
            }
        }
    }

    /// What removing its Copy `name` would lose.
    pub async fn copy_lost(&self, name: &str) -> Result<crate::Lost, Refusal> {
        let copy = self.copy_named(name)?;
        if !copy.folder.is_dir() {
            return Ok(crate::Lost::default());
        }
        (self.copier()?.lost(&copy, self.environment.clone())).await
    }

    /// Removes its Copy `name`, folder and all. Refused while that would
    /// lose work that is nowhere else, unless `all` says it goes too. One
    /// whose folder is gone already is only forgotten.
    pub async fn uncopy(&self, name: &str, all: bool) -> Result<(), Refusal> {
        let _one = self.copying.lock().await;
        let copy = self.copy_named(name)?;
        if copy.folder.is_dir() {
            let copier = self.copier()?;
            if !all {
                let lost = copier.lost(&copy, self.environment.clone()).await?;
                if !lost.nothing() {
                    return Err(Refusal::conflict(format!(
                        "The Copy {name} has work that is nowhere else: {}. \
                         Remove it with `all` to lose that too.",
                        lost.words()
                    )));
                }
            }
            let (of, environment) = (self.folder(), self.environment.clone());
            copier.remove(&of, environment, &copy, all).await?;
        }
        self.change(|manifest| manifest.copies.retain(|one| one.name != name))?;
        Ok(())
    }
}

/// Takes the lock at `path`, which one engine at a time holds.
pub(crate) fn locked(path: &Path) -> Result<File, Error> {
    let lock = File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(path)?;
    match lock.try_lock() {
        Ok(()) => Ok(lock),
        Err(TryLockError::WouldBlock) => {
            Err(Refusal::conflict("This Project is open in another Banda.").into())
        }
        Err(TryLockError::Error(error)) => Err(error.into()),
    }
}

/// A Project as one module sees it: it writes under that module's name, so
/// it emits only that module's events.
#[derive(Clone)]
pub struct ModuleProject {
    pub(crate) project: Arc<Project>,
    pub(crate) module: &'static str,
    /// The module itself, while it is told it opened as the engine takes
    /// it ([`Project::add`]), before it runs here.
    taken: Option<Arc<dyn Module>>,
    /// The Copy it is seen in (ADR 0145, decision 7), as the call that
    /// named one sees it: its folder is the Copy's then.
    copy: Option<Arc<crate::ProjectCopy>>,
    /// The call it is seen by comes from a machine expected for one move,
    /// which stands as a member at most (ADR 0125, decision 4): at
    /// [`Call::allowed`](crate::Call::allowed), and in every Project of
    /// this machine that call delivers into; it delivers to none of
    /// another machine. Only the live call holds it: a
    /// [`WeakModuleProject`], kept for later work, does not.
    pub(crate) at_most_member: bool,
}

/// A [`ModuleProject`] held weakly ([`ModuleProject::downgrade`]): it
/// keeps no Project open.
#[derive(Clone)]
pub struct WeakModuleProject {
    project: std::sync::Weak<Project>,
    module: &'static str,
    copy: Option<Arc<crate::ProjectCopy>>,
}

impl WeakModuleProject {
    /// The Project as its module sees it, while it is open.
    pub fn upgrade(&self) -> Option<ModuleProject> {
        Some(ModuleProject {
            project: self.project.upgrade()?,
            module: self.module,
            taken: None,
            copy: self.copy.clone(),
            at_most_member: false,
        })
    }
}

impl ModuleProject {
    /// This Project held weakly, for what a module keeps of it past one
    /// call, in a task or a cache of its own. A strong hold there keeps the
    /// Project open after it is removed or let go of, its store, its lock
    /// and its listeners too, until the engine stops.
    pub fn downgrade(&self) -> WeakModuleProject {
        WeakModuleProject {
            project: Arc::downgrade(&self.project),
            module: self.module,
            copy: self.copy.clone(),
        }
    }

    /// The Project's work folder; seen in a Copy, the Copy's (ADR 0145,
    /// decision 7). A module of this machine gets the machine's state
    /// folder: no work of a Person's is there.
    pub fn folder(&self) -> PathBuf {
        match &self.copy {
            Some(copy) => copy.folder.clone(),
            None => self.project.folder(),
        }
    }

    /// The Project as it is seen in no Copy: for what is the whole
    /// Project's, as its Harness's process.
    pub fn outside_copy(&self) -> ModuleProject {
        ModuleProject {
            copy: None,
            ..self.clone()
        }
    }

    /// The Copy it is seen in, when its call named one.
    pub fn copy(&self) -> Option<&crate::ProjectCopy> {
        self.copy.as_deref()
    }

    /// This Project seen in its Copy `name`: the same Project, whose
    /// folder is the Copy's.
    pub fn in_copy(&self, name: &str) -> Result<ModuleProject, Refusal> {
        let copy = Arc::new(self.project.copy_named(name)?);
        Ok(ModuleProject {
            copy: Some(copy),
            ..self.clone()
        })
    }

    /// The Project's Copies, the first made first.
    pub fn copies(&self) -> Vec<crate::ProjectCopy> {
        self.project.copies()
    }

    /// Whether a Copy of the Project's folder can be made, or why not.
    pub async fn may_copy(&self) -> Result<(), Refusal> {
        self.project.may_copy().await
    }

    /// Makes a Copy of the Project's folder ([`Project::copy`]).
    pub async fn make_copy(&self, name: &str) -> Result<crate::ProjectCopy, Refusal> {
        self.project.copy(name).await
    }

    /// The Copy `name`, made again when its folder is gone
    /// ([`Project::copy_again`]).
    pub async fn copy_again(&self, name: &str) -> Result<crate::ProjectCopy, Refusal> {
        self.project.copy_again(name).await
    }

    /// What removing the Copy `name` would lose.
    pub async fn copy_lost(&self, name: &str) -> Result<crate::Lost, Refusal> {
        self.project.copy_lost(name).await
    }

    /// Removes the Copy `name` ([`Project::uncopy`]).
    pub async fn remove_copy(&self, name: &str, all: bool) -> Result<(), Refusal> {
        self.project.uncopy(name, all).await
    }

    pub fn owner(&self) -> PersonId {
        self.project.owner()
    }

    /// Whether what starts in it starts in a Copy of its folder, as its
    /// Person set it (ADR 0145, decision 1).
    pub fn starts_in_copy(&self) -> bool {
        self.project.manifest.lock().unwrap().starts_in_copy
    }

    /// A new pass that names `agent` in this Project, and works only in it:
    /// for a session's `banda mcp` and shell, which names the session's
    /// `thread`, or for the shells of a Harness process's Agents, which
    /// names none (ADR 0019, decision 2; ADR 0083, decision 2). A call
    /// under it reads the Thread as [`Call::thread`](crate::Call::thread),
    /// and what `runs` the process or session, an Agent's Harness entry,
    /// as [`Call::runs`](crate::Call::runs). Its session holds it, and
    /// lets it go as it ends: dropped, it is revoked.
    pub fn pass(
        &self,
        agent: AgentId,
        thread: Option<Uuid>,
        runs: Option<&str>,
    ) -> Result<Pass, Error> {
        // A session's, asked of the Project seen in a Copy, names that
        // Copy: its calls act there (ADR 0145, decision 7). One that names
        // no Thread is its Harness's process's, which every Task of it
        // shares: it names none.
        let copy = (self.copy.as_ref()).filter(|_| thread.is_some());
        let copy = copy.map(|copy| copy.name.as_str());
        (self.project.passes).issue(agent, self.project.id, thread, runs, copy)
    }
}

/// The same module in `other`, seen from another Project. Refused when
/// the module is turned off there.
fn beside(other: Arc<Project>, module: &'static str) -> Result<ModuleProject, Refusal> {
    other.available(module)?;
    Ok(ModuleProject {
        project: other,
        module,
        taken: None,
        copy: None,
        at_most_member: false,
    })
}
