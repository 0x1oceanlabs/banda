//! The kernel: the Projects of this machine and the modules that serve
//! them. It routes each call (`router.rs`), opens the scopes and their
//! stores (`scopes.rs`), and serves its own `projects.*` (`projects.rs`).

use crate::access::{self, Caller, Members};
use crate::apps::App;
use crate::environment::Environment;
use crate::gates::Opened;
use crate::listens::{Own, Readers};
use crate::methods::Tool;
use crate::module::{Module, Scope, Stream};
use crate::outbox::Boot;
use crate::passes::{Audience, Passes};
use crate::project::{Manifest, Project};
use crate::sign::{self, Kept, Sign};
use crate::window::Window;
use crate::{CommandId, Named, Participant, PersonId, ProjectId, Refusal, Starters};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::sync::Arc;
use tokio::sync::{RwLock, watch};
use ts_rs::TS;

/// The Projects of this machine and the modules that serve them.
pub struct Kernel {
    pub(crate) root: PathBuf,
    /// `projects/` in the engine's data: one folder per Project.
    pub(crate) projects_data: PathBuf,
    /// Banda's own folders, its data among them: none is a Project's.
    pub(crate) own: Vec<PathBuf>,
    /// Who may do what on this machine (ADR 0179): the one way the
    /// kernel asks.
    pub(crate) members: Arc<Members>,
    /// This boot of the engine. Outbox rows the engine claimed under another
    /// boot were cut short by a restart; workers' leases run on its clock.
    pub(crate) boot: Boot,
    /// The modules it runs now ([`Runs`]): one is added, replaced or taken
    /// away while it runs through its [`Registry`](crate::Registry).
    pub(crate) runs: watch::Sender<Arc<Runs>>,
    pub(crate) projects: Projects,
    /// Said as a Project opens or is listed closed, once `projects` has
    /// it: what waits for one to be open again, or for a closed one, looks
    /// then.
    pub(crate) opened: watch::Sender<()>,
    /// Coalesced changes to the common sources in the Projects' list.
    pub(crate) sources: watch::Sender<()>,
    /// Held while a Project is added, so one folder never becomes two.
    pub(crate) adding: tokio::sync::Mutex<()>,
    pub(crate) going: crate::projects::Going,
    /// Held while a Project moves from here, so two moves never cross.
    pub(crate) moving: tokio::sync::Mutex<()>,
    /// The devices of its door, once it has one: who a guest is, asked anew
    /// as what it brings lands ([`Kernel::still_comes`]).
    pub(crate) door: std::sync::OnceLock<std::sync::Weak<dyn crate::devices::Devices>>,
    /// Held while a move's file lands here, and while `projects.landed`
    /// answers: no answer is given while a landing is under way.
    pub(crate) arriving: tokio::sync::Mutex<()>,
    /// The Projects' list as this machine's log last said it: what the
    /// fact `changed` is told from (`projects.rs`). None until first asked.
    pub(crate) told: tokio::sync::Mutex<Option<Vec<ProjectSummary>>>,
    /// This machine's scope (ADR 0025, decision 1): a store and a log like
    /// a Project's, for the modules of the machine. None while no module is.
    pub(crate) machine: Option<Arc<Project>>,
    /// What one who only reads hears of the machine's log, by the part that
    /// wrote it: its modules stay as they opened.
    pub(crate) readers: HashMap<&'static str, Readers>,
    /// Which facts are one Person's own, by the part that wrote them
    /// ([`crate::listens::owns`]).
    pub(crate) owns: HashMap<&'static str, Own>,
    pub(crate) passes: Arc<Passes>,
    /// The road from a module to the window (ADR 0029).
    pub(crate) window: Arc<Window>,
    /// Where the Projects' programs run (ADR 0084).
    pub(crate) environment: Arc<dyn Environment>,
    /// What makes the Projects' Copies (ADR 0145).
    pub(crate) copier: Option<Arc<dyn crate::Copier>>,
    /// The newer build this start came back from
    /// ([`KernelBuilder::back_from`](crate::KernelBuilder::back_from)).
    pub(crate) back_from: Option<String>,
    /// What seals a Project's file and opens it (ADR 0184, decision 5).
    pub(crate) sealer: Option<Arc<dyn crate::Sealer>>,
    /// What carries a Project's move to another machine (#3064).
    pub(crate) mover: Option<Arc<dyn crate::Mover>>,
    /// What says who started a Task (ADR 0179, decision 21).
    pub(crate) starters: Option<Arc<dyn Starters>>,
    /// What this host is called and drawn by, as it is now; none when the
    /// engine names it nothing.
    pub(crate) named: Option<watch::Receiver<Named>>,
    /// What opens a `machine.power` stream; none when the engine says no
    /// power.
    pub(crate) power: Option<PowerStreams>,
}

/// What a kernel runs at one moment, each list swapped whole as it changes.
#[derive(Clone)]
pub(crate) struct Runs {
    pub modules: Arc<[Arc<dyn Module>]>,
    /// The modules each Project runs: those of the Project's scope.
    pub(crate) in_projects: Arc<[Arc<dyn Module>]>,
    /// The tools of the modules, for Agents.
    pub tools: Arc<[Tool]>,
    /// The Apps this engine runs, as the engine handed them and as each
    /// was added: what its `welcome` lists.
    pub apps: Arc<[App]>,
    /// The names of the modules added while it runs: only these are
    /// replaced or taken away.
    pub added: Arc<[&'static str]>,
}

impl Runs {
    /// What a kernel runs with `modules`, of which `added` may be
    /// replaced or taken away, listed as `apps`.
    pub(crate) fn of(
        modules: Vec<Arc<dyn Module>>,
        apps: Vec<App>,
        added: Vec<&'static str>,
    ) -> Runs {
        let in_projects = modules.iter().filter(|m| m.scope() == Scope::Project);
        Runs {
            in_projects: in_projects.cloned().collect(),
            tools: modules.iter().flat_map(|m| m.tools()).collect(),
            modules: modules.into(),
            apps: apps.into(),
            added: added.into(),
        }
    }

    /// What it runs but the module `name`, with its tools and its App.
    pub(crate) fn without(&self, name: &str) -> Runs {
        Runs::of(
            (self
                .modules
                .iter()
                .filter(|had| had.name() != name)
                .cloned())
            .collect(),
            (self.apps.iter().filter(|had| had.id != name).cloned()).collect(),
            (self.added.iter().copied().filter(|had| *had != name)).collect(),
        )
    }

    /// What it runs with `module` too, added while the engine runs, listed
    /// as the App `app`.
    pub(crate) fn with(&self, module: Arc<dyn Module>, app: App) -> Runs {
        let name = module.name();
        Runs::of(
            self.modules.iter().cloned().chain([module]).collect(),
            self.apps.iter().cloned().chain([app]).collect(),
            self.added.iter().copied().chain([name]).collect(),
        )
    }
}

/// What opens a `machine.power` stream, each time a client hears it.
pub(crate) type PowerStreams = Arc<dyn Fn() -> Stream + Send + Sync>;

/// Every Project the engine knows. The machine's own scope holds them too,
/// so a module of the machine can count them (ADR 0040, decision 3).
pub(crate) type Projects = Arc<RwLock<BTreeMap<ProjectId, Entry>>>;

/// A Project the engine knows: open, or waiting for its folder.
#[derive(Clone)]
pub(crate) enum Entry {
    Open(Arc<Project>),
    /// Not open, but listed. With no `why`, its folder was gone as the
    /// engine started (ADR 0026, decision 6): `missing` till the Person
    /// locates it. With one, it did not open, as [`said`] says why, and is
    /// tried again (#2820).
    Closed {
        data: PathBuf,
        manifest: Box<Manifest>,
        why: Option<String>,
    },
}

const FULL: &str = "Its disk is full: free some space, and Banda opens it by itself.";
const NO_RIGHT: &str = "Banda has no right to its data: give your user that right back.";
const DAMAGED: &str = "Its data is damaged: restore it from a backup.";
const STORE: &str = "Banda could not reach its store. The engine's log says why.";
const ELSE: &str = "Its data could not be read. The engine's log says why.";

/// What `error` says, as a closed Project's why (#2820): a refusal's own
/// words, or a sentence of what is wrong and what to do, never a raw error.
pub(crate) fn said(error: &crate::Error) -> &str {
    use rusqlite::ErrorCode as Sql;
    use std::io::ErrorKind as Io;
    match error {
        crate::Error::Refused(refused) => &refused.message,
        crate::Error::Io(io) => match io.kind() {
            Io::StorageFull | Io::QuotaExceeded => FULL,
            Io::PermissionDenied => NO_RIGHT,
            Io::InvalidData => DAMAGED,
            _ => ELSE,
        },
        crate::Error::Database(sql) => match sql.sqlite_error_code() {
            Some(Sql::DiskFull) => FULL,
            Some(Sql::PermissionDenied | Sql::ReadOnly) => NO_RIGHT,
            Some(Sql::CannotOpen) => STORE,
            Some(Sql::DatabaseCorrupt | Sql::NotADatabase) => DAMAGED,
            _ => ELSE,
        },
        _ => ELSE,
    }
}

impl Entry {
    pub(crate) fn summary(&self) -> ProjectSummary {
        match self {
            Entry::Open(project) => project.summary(),
            Entry::Closed { manifest, why, .. } => ProjectSummary {
                closed: why.clone(),
                ..manifest.summary(true)
            },
        }
    }

    pub(crate) fn scratch(&self) -> bool {
        match self {
            Entry::Open(project) => project.scratch(),
            Entry::Closed { manifest, .. } => manifest.scratch,
        }
    }

    /// The folder of its Copy `name` (ADR 0145), if it has one so named.
    pub(crate) fn copy_folder(&self, name: &str) -> Option<PathBuf> {
        let copies = match self {
            Entry::Open(project) => project.copies(),
            Entry::Closed { manifest, .. } => manifest.copies.clone(),
        };
        let found = copies.into_iter().find(|copy| copy.name == name);
        found.map(|copy| copy.folder)
    }

    pub(crate) fn folder(&self) -> PathBuf {
        match self {
            Entry::Open(project) => project.folder(),
            Entry::Closed { manifest, .. } => manifest.folder.clone(),
        }
    }

    /// Who made it, as its file names them, and by which command.
    pub(crate) fn made(&self) -> (Participant, CommandId) {
        match self {
            Entry::Open(project) => project.made(),
            Entry::Closed { manifest, .. } => (manifest.author, manifest.command),
        }
    }

    /// Where Banda keeps the Project's data.
    pub(crate) fn data(&self) -> PathBuf {
        match self {
            Entry::Open(project) => project.data().to_owned(),
            Entry::Closed { data, .. } => data.clone(),
        }
    }

    /// The picture its sign keeps, found or picked.
    pub(crate) fn picture(&self) -> Option<Kept> {
        match self {
            Entry::Open(project) => project.picture(),
            Entry::Closed { manifest, .. } => manifest.picture.clone(),
        }
    }

    /// Its words to its Agents, missing or not; or those it came with,
    /// which wait for its Person ([`ProjectSummary::instructions_wait`]).
    pub(crate) fn came_with(&self) -> String {
        match self {
            Entry::Open(project) => project.manifest.lock().unwrap().came_with().to_owned(),
            Entry::Closed { manifest, .. } => manifest.came_with().to_owned(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ProjectSummary {
    /// Opaque key of a common source, for grouping in the list only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub source: Option<String>,
    pub id: ProjectId,
    pub name: String,
    /// Where the Project's folder is on this machine.
    pub folder: String,
    /// Pinned Projects come first in the Project pickers.
    pub pinned: bool,
    /// Hidden from the Project pickers; its Threads and files are kept.
    pub archived: bool,
    /// Its Agents see the other Projects' Panes (ADR 0032). Only the Person
    /// sets it.
    pub sees_others: bool,
    /// What starts in it starts in a Copy of its folder, not in the folder
    /// (ADR 0145, decision 1), unless whoever starts it says otherwise: a
    /// new Task, by the agents App. Only the Person sets it.
    #[ts(optional, as = "Option<bool>")]
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub starts_in_copy: bool,
    /// One Thread's Project, in No Project (ADR 0046): its name is empty, and
    /// the Project pickers leave it out.
    pub scratch: bool,
    /// It is not open: its folder was gone as the engine started, and none
    /// of its Threads open until the Person locates it (`projects.locate`);
    /// or, with `closed`, it did not open.
    pub missing: bool,
    /// Why it did not open, in the engine's words, its folder there: it is
    /// tried again (#2820).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub closed: Option<String>,
    /// What stands for it beside its name (ADR 0070).
    pub sign: Sign,
    /// Its Harnesses load the settings, hooks and MCP servers its folder
    /// names for them; while it is not trusted, only the Person's own (ADR
    /// 0083, decision 5). Only the Person changes it (`projects.trust`).
    pub trusted: bool,
    /// The Person said they trust it: in the trust step as they added it,
    /// or with `projects.trust` later. One trusted only as nothing marked it
    /// foreign was not said so. Its Harnesses' programs get the Person's
    /// GitHub token only then, as `GH_TOKEN` (ADR 0083).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[ts(optional, as = "Option<bool>")]
    pub trust_said: bool,
    /// It came with instructions, from a file or from a machine outside the
    /// network, which its Agents read only once its Person says so: as they
    /// trust it (`projects.trust`), or write its instructions
    /// (`projects.update`).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[ts(optional, as = "Option<bool>")]
    pub(crate) instructions_wait: bool,
}

/// A key given, `null` too, as `Some`; left out, `None`, by `default`: a
/// field a call or a fact may clear.
pub fn present<'de, D, T>(deserializer: D) -> Result<Option<T>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Deserialize<'de>,
{
    T::deserialize(deserializer).map(Some)
}

impl Kernel {
    pub fn owner(&self) -> PersonId {
        self.members.owner()
    }

    /// The names of the modules this engine runs: what a window may use.
    pub fn modules(&self) -> Vec<&'static str> {
        self.runs().modules.iter().map(|m| m.name()).collect()
    }

    /// What it runs now.
    pub(crate) fn runs(&self) -> Arc<Runs> {
        self.runs.borrow().clone()
    }

    /// Who calls with a pass, when the API takes it, or `None`: its Agent,
    /// walled in its Project, and the Thread whose session it was made
    /// for, as the store keeps them (ADR 0083, decision 2). One that names
    /// none is told to the members ([`Members::names_no_subject`]).
    pub fn caller(&self, pass: &str) -> Option<Caller> {
        let holder = self.passes.named(pass, Audience::Ws)?;
        let subject = holder.thread;
        if subject.is_none() {
            self.members.names_no_subject(holder.agent);
        }
        Some(Caller {
            subject,
            runs: holder.runs,
            copy: holder.copy,
            ..Caller::agent(holder.agent, holder.project)
        })
    }

    /// Learns the Persons an Agent's session acts for, at its hello and
    /// at each call it makes: the module that keeps the subject its pass
    /// names says whose turn it works on (#5369), who began it (ADR 0179,
    /// decision 21) and who else wrote to it (#3374), from what was
    /// written. Where its standing fell, the
    /// module is told, to say so. A pass that names no Task, as a Harness
    /// process's, has none to read ([`Members::names_no_subject`]). A starter no longer
    /// named, as one whose parent Task was deleted, keeps the one learned
    /// before.
    ///
    /// Access fails closed: where the read fails, or does not end in
    /// time, the call is refused as `busy`, to be tried again, as another may
    /// have written meanwhile, or it may be another's turn by now: not where
    /// there never was another ([`Members::had_one`]). Nothing is said, and
    /// only that it failed is kept: until a read ends well, the Agent has no
    /// Person's own. Its next call reads again.
    pub(crate) async fn learn(&self, caller: &Caller) -> Result<(), Refusal> {
        match self.learned(caller).await || self.members.had_one() {
            true => Ok(()),
            false => Err(access::unread()),
        }
    }

    /// The gate of what `caller` opens now, where it is an Agent whose pass
    /// names what it works on: it ends as another Person's turn starts there
    /// ([`crate::gates`]). It `follows` its Project's log, or hears a stream.
    /// Whom it acts for is learned here, as before a call ([`Kernel::learn`]),
    /// by the gate's own read where there is or was another member, so no
    /// turn starts between unseen.
    pub(crate) async fn opens(
        &self,
        caller: &Caller,
        follows: bool,
    ) -> Result<Option<Opened>, Refusal> {
        let gate = match self.starters.as_ref().zip(caller.works()) {
            Some((starters, (project, works))) => {
                let project = open_in(&self.projects, project).await.ok();
                let project = project.as_ref();
                Opened::new(&self.members, starters, project, works, follows)
            }
            None => return Ok(None),
        };
        gate.judged().await?;
        if !follows && self.members.had_one() {
            self.learn(caller).await?;
        }
        Ok(Some(gate))
    }

    /// Reads whom `caller` acts for, as [`Kernel::learn`] says, and whether
    /// that went well; one with nothing to read, as a Person, is read well.
    pub(crate) async fn learned(&self, caller: &Caller) -> bool {
        let Some((starters, (project, (agent, subject)))) =
            self.starters.as_ref().zip(caller.works())
        else {
            return true;
        };
        let ask = self.members.asks();
        let Ok(project) = open_in(&self.projects, project).await else {
            self.members.unread(agent, ask);
            return false;
        };
        let asked = project.module(starters.module());
        crate::members::learned(&self.members, &**starters, &asked, agent, Some(subject)).await
    }

    /// The engine stops: the passes its sessions hold get a whole term, for
    /// the sessions that go on past the restart, and none is revoked as
    /// what holds it goes from here on (ADR 0083, decision 2).
    pub fn stopping(&self) {
        self.passes.stopping();
    }

    /// The ID a window follows this machine's modules by, as a Project's;
    /// none while no module is the machine's. Their streams name it, or
    /// no Project at all.
    pub fn machine(&self) -> Option<ProjectId> {
        self.machine.as_ref().map(|machine| machine.id())
    }

    /// This boot of the engine: another after a restart, which ended every
    /// session of the last.
    pub fn boot(&self) -> &str {
        self.boot.id()
    }

    /// Whether the fence around a Harness's programs holds where the
    /// Projects' programs run, as their environment found it (ADR 0083).
    pub fn fence(&self) -> crate::Fence {
        self.environment.fence()
    }

    /// What this host is called and drawn by now; none when the engine
    /// names it nothing.
    pub fn named(&self) -> Option<Named> {
        (self.named.as_ref()).map(|named| named.borrow().clone())
    }

    /// The Apps this engine runs, as its `welcome` lists them.
    pub fn apps(&self) -> Vec<App> {
        self.runs().apps.to_vec()
    }

    pub async fn project(&self, id: ProjectId) -> Result<Arc<Project>, Refusal> {
        open_in(&self.projects, id).await
    }

    /// Every Project, the missing too.
    pub async fn projects(&self) -> Vec<ProjectSummary> {
        let projects = self.projects.read().await;
        let mut summaries: Vec<_> = projects.values().map(Entry::summary).collect();
        sign::lettered(&mut summaries);
        summaries
    }
}

/// The Project `id` of `projects`, while it is open: one whose folder is
/// gone waits to be located.
pub(crate) async fn open_in(projects: &Projects, id: ProjectId) -> Result<Arc<Project>, Refusal> {
    match projects.read().await.get(&id) {
        Some(Entry::Open(project)) => Ok(project.clone()),
        Some(Entry::Closed { manifest, why, .. }) => Err(match why {
            Some(why) => Refusal::conflict(format!("\"{}\" did not open. {why}", manifest.name)),
            None => Refusal::not_found(format!(
                "The folder of the Project \"{}\", {}, is gone: locate it first.",
                manifest.name,
                manifest.folder.display()
            )),
        }),
        None => Err(no_project()),
    }
}

/// Project `id` of `projects`, held as a call from another Project
/// reaches it: its folder does not move, nor its data go, while the guards
/// are held.
pub(crate) async fn reach(projects: &Projects, id: ProjectId) -> Result<Reached, Refusal> {
    held(open_in(projects, id).await?, true).await
}

/// Project `id` as what another Project carries reaches it: held only when
/// it is free, as the caller holds its own Project's
/// (`ModuleProject::deliver`). One this machine found as it started and has
/// not opened yet is refused for now, not as one it does not have, which is
/// final (#4952).
pub(crate) async fn reach_carried(
    projects: &Projects,
    peers: Option<&crate::peers::Peers>,
    id: ProjectId,
) -> Result<Reached, Refusal> {
    // Asked first: one that opens meanwhile is reached.
    let opening = peers.is_some_and(|peers| peers.opening(id));
    match open_in(projects, id).await {
        Err(refused) if opening && refused == no_project() => Err(Refusal::app_unavailable(
            "That Project is still opening: send it again in a moment.",
        )),
        project => held(project?, false).await,
    }
}

/// `project` held as [`reach`] holds one: this machine's own scope too.
pub(crate) async fn held(project: Arc<Project>, wait: bool) -> Result<Reached, Refusal> {
    let (moving, reached) = match wait {
        true => (
            project.moving.clone().read_owned().await,
            project.reached.clone().read_owned().await,
        ),
        false => {
            let busy = |_| {
                Refusal::app_unavailable(
                    "That Project moves or changes its Apps now: send it again in a moment.",
                )
            };
            (
                project.moving.clone().try_read_owned().map_err(busy)?,
                project.reached.clone().try_read_owned().map_err(busy)?,
            )
        }
    };
    // Removed as it was found: it is not there any more.
    if project.removed() {
        return Err(no_project());
    }
    Ok(Reached {
        project,
        _moving: moving,
        _reached: reached,
    })
}

/// Another Project as [`reach`] holds it.
pub(crate) struct Reached {
    pub project: Arc<Project>,
    pub _moving: tokio::sync::OwnedRwLockReadGuard<()>,
    pub _reached: tokio::sync::OwnedRwLockReadGuard<()>,
}

/// Why a call for a Project this machine does not have is refused. What
/// brings a command to the network's machines reads it as "not here", by
/// its words too ([`Machines`](crate::Machines)): they cross the network,
/// so a machine of an older Banda says them still. Never change them.
pub fn no_project() -> Refusal {
    Refusal::not_found("There is no such Project on this computer.")
}

/// Why a command for a Project of another machine is not brought now: a
/// machine of the Person's network that may have it did not let this one
/// in, or this one, as it starts, reaches none yet. Its sender keeps it,
/// and brings it again later ([`Machines`](crate::Machines)). It is said to
/// this machine's modules alone.
pub fn machine_away() -> Refusal {
    Refusal::app_unavailable(
        "A machine of your Person's network does not answer now: the Project may be there.",
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_closed_project_s_why_is_a_sentence_and_never_a_raw_error() {
        use rusqlite::ffi;
        use std::io::ErrorKind as Io;
        let sql = |code| {
            let failed = rusqlite::ffi::Error::new(code);
            crate::Error::Database(rusqlite::Error::SqliteFailure(failed, Some("raw".into())))
        };
        let io = |kind| crate::Error::Io(std::io::Error::new(kind, "raw"));
        let refused = Refusal::conflict("This Project is open in another Banda.");
        let cases = [
            (io(Io::StorageFull), FULL),
            (io(Io::QuotaExceeded), FULL),
            (io(Io::PermissionDenied), NO_RIGHT),
            (io(Io::InvalidData), DAMAGED),
            // A read-only disk is no right to give back.
            (io(Io::ReadOnlyFilesystem), ELSE),
            (sql(ffi::SQLITE_FULL), FULL),
            (sql(ffi::SQLITE_PERM), NO_RIGHT),
            (sql(ffi::SQLITE_READONLY), NO_RIGHT),
            (sql(ffi::SQLITE_CANTOPEN), STORE),
            (sql(ffi::SQLITE_CORRUPT), DAMAGED),
            (sql(ffi::SQLITE_NOTADB), DAMAGED),
            (sql(ffi::SQLITE_BUSY), ELSE),
            (crate::Error::Closed, ELSE),
            (
                crate::Error::Refused(refused),
                "This Project is open in another Banda.",
            ),
        ];
        for (error, why) in &cases {
            assert_eq!(said(error), *why, "{error}");
        }
        // Each is a sentence of its own, with none of the raw error.
        for why in [FULL, NO_RIGHT, DAMAGED, STORE, ELSE] {
            assert!(
                why.starts_with(char::is_uppercase) && why.ends_with('.'),
                "{why}"
            );
        }
    }
}
