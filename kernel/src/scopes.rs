//! The scopes: the kernel built and opened, with the machine's scope and
//! every Project the data holds, and where a module's method runs.

use crate::access;
use crate::apps::App;
use crate::environment::{Environment, Nowhere};
use crate::kernel::{Entry, Kernel, PowerStreams, Projects, Runs};
use crate::module::{Module, Scope, Stream, Wall};
use crate::outbox::Boot;
use crate::passes::{self, Passes};
use crate::project::{GONE, Manifest, Project, Shared, UNFINISHED};
use crate::registry::Registry;
use crate::window::Window;
use crate::{CommandId, Error, Named, Participant, PersonId, ProjectId, Refusal};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use tokio::sync::watch;

pub struct KernelBuilder {
    root: PathBuf,
    data: PathBuf,
    owner: PersonId,
    modules: Vec<Arc<dyn Module>>,
    machine: Option<PathBuf>,
    environment: Arc<dyn Environment>,
    copier: Option<Arc<dyn crate::Copier>>,
    sealer: Option<Arc<dyn crate::Sealer>>,
    mover: Option<Arc<dyn crate::Mover>>,
    starters: Option<Arc<dyn crate::Starters>>,
    passes: Option<PathBuf>,
    pass_term: std::time::Duration,
    named: Option<watch::Receiver<Named>>,
    power: Option<PowerStreams>,
    apps: Vec<App>,
    registry: Option<Registry>,
    /// The names of the modules it opens with that may be replaced or
    /// taken away while it runs.
    added: Vec<&'static str>,
    /// Banda's own folders, besides its data ([`KernelBuilder::own`]).
    own: Vec<PathBuf>,
    back_from: Option<String>,
}

impl KernelBuilder {
    pub fn module(mut self, module: impl Module) -> Self {
        self.modules.push(Arc::new(module));
        self
    }

    /// The folder that keeps this machine's scope, made on first use: the
    /// engine's state folder's `machine`. A module of the machine needs it.
    pub fn machine(mut self, folder: impl Into<PathBuf>) -> Self {
        self.machine = Some(folder.into());
        self
    }

    /// That this start comes back from `version`, a newer build: a store
    /// it stepped past what this build knows is set aside, and what was
    /// kept of it before those steps opens in its place
    /// (`store/before.rs`, #3373).
    pub fn back_from(mut self, version: impl Into<String>) -> Self {
        self.back_from = Some(version.into());
        self
    }

    /// Where every Project's programs run, and the machine's (ADR 0084):
    /// with none, the kernel's modules start no program.
    pub fn environment(mut self, environment: impl Environment) -> Self {
        self.environment = Arc::new(environment);
        self
    }

    /// Banda's own folders, every Banda's on this machine: its state, its
    /// config, its cache and the others' data. No Project is made of one,
    /// nor of a folder in one (#2273), so no module reads or writes them
    /// as a Project's work. Its own data is one without being named, and
    /// a Project made in one before stays where it is.
    pub fn own(mut self, folders: impl IntoIterator<Item = PathBuf>) -> Self {
        self.own.extend(folders);
        self
    }

    /// What makes and removes the Projects' Copies (ADR 0145): git's
    /// worktree. With none, no Project has a Copy.
    pub fn copier(mut self, copier: impl crate::Copier) -> Self {
        self.copier = Some(Arc::new(copier));
        self
    }

    /// What seals a Project's file to the Person's keys and opens it (ADR
    /// 0184, decision 5): the network's. With none, no file is made.
    pub fn sealer(mut self, sealer: impl crate::Sealer) -> Self {
        self.sealer = Some(Arc::new(sealer));
        self
    }

    /// What carries a Project's move to another machine of the Person's
    /// network and asks it there (#3064): the engine's road. With none,
    /// no Project moves from here.
    pub fn mover(mut self, mover: impl crate::Mover) -> Self {
        self.mover = Some(Arc::new(mover));
        self
    }

    /// What says who started a Task (ADR 0179, decision 21): the module
    /// that keeps Tasks. With none, every Agent stands as the owner.
    pub fn starters(mut self, starters: impl crate::Starters) -> Self {
        self.starters = Some(Arc::new(starters));
        self
    }

    /// The file that keeps this host's passes, hashed: the engine's state
    /// folder's `passes.sqlite3`. Without it, the data folder's.
    pub fn passes(mut self, file: impl Into<PathBuf>) -> Self {
        self.passes = Some(file.into());
        self
    }

    /// How long a pass lasts past the last renewal of the session that
    /// held it, instead of an hour ([`passes::TERM`]).
    pub fn pass_term(mut self, term: std::time::Duration) -> Self {
        self.pass_term = term;
        self
    }

    /// What this host is called and drawn by, as it is each time a client
    /// says `hello` or hears `machine.named`: the module that names it
    /// keeps it current.
    pub fn named(mut self, named: watch::Receiver<Named>) -> Self {
        self.named = Some(named);
        self
    }

    /// What opens each `machine.power` stream a client hears: this host's
    /// battery and why it is held awake, now and then as they change (ADR
    /// 0097). The module that reads them reads only while one is heard.
    pub fn power(mut self, stream: impl Fn() -> Stream + Send + Sync + 'static) -> Self {
        self.power = Some(Arc::new(stream));
        self
    }

    /// The Apps this engine runs, as the engine's scan of their manifests
    /// found them: the `welcome` lists them (ADR 0082, decision 14). With
    /// none, it lists none.
    pub fn apps(mut self, apps: Vec<App>) -> Self {
        self.apps = apps;
        self
    }

    /// A module the kernel opens with that its [`Registry`] may replace or
    /// take away while it runs, listed as the App `app`: an App from
    /// outside the build, installed before this start. Refused as the
    /// kernel opens when it could not be added while it runs.
    pub fn added(mut self, module: impl Module, app: App) -> Self {
        self.added.push(module.name());
        self.apps.push(app);
        self.modules.push(Arc::new(module));
        self
    }

    /// The handle through which a module of the platform adds a module to
    /// this kernel while it runs, an App's from outside the build: bound to
    /// the kernel as it opens. With none, its modules are those it opens
    /// with.
    pub fn registry(mut self, registry: Registry) -> Self {
        self.registry = Some(registry);
        self
    }

    /// Opens every Project the data holds, once the old Projects under the root
    /// have moved theirs out (ADR 0026). A Project that fails to open is
    /// logged and left closed, so it cannot keep the others shut.
    pub async fn open(self) -> Result<Arc<Kernel>, Error> {
        for (index, module) in self.modules.iter().enumerate() {
            let name = module.name();
            if self.modules[..index].iter().any(|m| m.name() == name) {
                return Err(Refusal::invalid(format!("Two modules are named \"{name}\".")).into());
            }
        }
        let of_machine = |module: &&Arc<dyn Module>| {
            module.scope() == Scope::Machine && self.added.contains(&module.name())
        };
        if let Some(module) = self.modules.iter().find(of_machine) {
            let name = module.name();
            return Err(Refusal::invalid(format!(
                "{name} is a module of the machine: it is not one to replace while the engine runs."
            ))
            .into());
        }
        crate::tables::check(&self.modules)?;
        std::fs::create_dir_all(&self.root)?;
        let projects_data = self.data.join("projects");
        crate::old::from_spaces(&self.data, &projects_data, self.machine.as_deref());
        std::fs::create_dir_all(&projects_data)?;
        crate::old::move_out(&self.root, &projects_data);
        let of_machine: Vec<_> = (self.modules.iter())
            .filter(|module| module.scope() == Scope::Machine)
            .cloned()
            .collect();
        let readers = crate::listens::readers(&of_machine)?;
        let owns = crate::listens::owns(&self.modules)?;
        let boot = Boot::new();
        let passes_file = (self.passes.clone()).unwrap_or_else(|| self.data.join(PASSES));
        let term = self.pass_term;
        let passes = tokio::task::spawn_blocking(move || Passes::open(&passes_file, term))
            .await
            .map_err(|_| Error::Closed)??;
        tokio::spawn(passes::renewing(Arc::downgrade(&passes)));
        let projects = Projects::default();
        let mut found: Vec<PathBuf> = std::fs::read_dir(&projects_data)?
            .filter_map(|entry| entry.ok().map(|e| e.path()))
            .collect();
        found.sort();
        let replaced = crate::handed::replaced(&found);
        found.retain(|data| replaced.iter().all(|(_, older)| older != data));
        // What a read of every Project waits for as the machine starts.
        let peers = Arc::new(crate::peers::Peers::of(self.starters.clone()));
        let named = |data: &PathBuf| data.file_name()?.to_str()?.parse().ok();
        let ids: Arc<[Option<crate::ProjectId>]> = found.iter().map(named).collect();
        peers.tried(&ids, 0);
        let members = Arc::new(access::Members::of(self.owner).named_by(self.named.clone()));
        let window = Arc::new(Window::of(members.clone()));
        let machine = if of_machine.is_empty() {
            None
        } else {
            let folder = self.machine.as_ref().ok_or_else(|| {
                Refusal::invalid("A module of this machine needs the machine's folder.")
            })?;
            // Its data is its folder: it holds no work of its own.
            let manifest = match Manifest::read(folder) {
                Ok(manifest) => manifest,
                Err(_) => {
                    let author = Participant::Person(self.owner);
                    let made = Manifest::new(folder, "machine", author, CommandId::new());
                    std::fs::create_dir_all(folder)?;
                    made.write(folder)?;
                    made
                }
            };
            let (modules, data) = (of_machine.into(), folder.clone());
            let engine = Shared {
                members: members.clone(),
                passes: passes.clone(),
                window: window.clone(),
                environment: self.environment.clone(),
                // The machine's scope has no folder of a Person's to copy.
                copies: crate::copies::Copies {
                    copier: None,
                    root: self.root.join(crate::copies::COPIES),
                },
                machine: None,
                projects: Some(Arc::downgrade(&projects)),
                peers: Some(peers.clone()),
                back_from: self.back_from.clone(),
            };
            Some(Project::open(data, manifest, modules, engine, &boot).await?)
        };
        let mut own = self.own;
        own.push(self.data.clone());
        let kernel = Arc::new(Kernel {
            root: self.root,
            projects_data,
            own,
            members,
            boot,
            runs: watch::Sender::new(Arc::new(Runs::of(
                self.modules.clone(),
                self.apps,
                self.added,
            ))),
            projects,
            adding: Default::default(),
            moving: Default::default(),
            arriving: Default::default(),
            opened: watch::Sender::new(()),
            told: Default::default(),
            machine,
            readers,
            owns,
            passes,
            window,
            environment: self.environment,
            copier: self.copier,
            back_from: self.back_from,
            sealer: self.sealer,
            mover: self.mover,
            starters: self.starters,
            named: self.named,
            power: self.power,
        });
        if let Some(registry) = &self.registry {
            registry.bind(&kernel);
        }
        // Who the members are, before any call is answered: after the
        // registry is bound, so the machine's modules start as before.
        if let Some(machine) = &kernel.machine {
            kernel.members.read_from(machine).await?;
        }
        // The Projects here when the fence came: their trust is said once,
        // for the store, and never for one found later.
        let upgrading = crate::old::upgrading(&self.data);
        for (id, older) in replaced {
            tracing::info!(data = %older.display(), "the older data of a Project that landed goes");
            kernel.closed_goes(id, &older).await;
        }
        let mut folders: HashMap<PathBuf, PathBuf> = Default::default();
        for (tried, data) in found.into_iter().enumerate() {
            peers.tried(&ids, tried);
            let name = data.file_name().unwrap_or_default().to_string_lossy();
            if name.ends_with(UNFINISHED) || name.ends_with(GONE) {
                // Cut short while it was written, it never was a Project; or
                // it was removed before its data was all gone. What a file
                // brought into its folder stays: the Person may have put
                // more there since.
                let folder = Manifest::read(&data).map(|manifest| manifest.folder);
                tracing::info!(data = %data.display(), folder = ?folder.ok(), "a Project's data left here goes");
                let _ = std::fs::remove_dir_all(&data);
                continue;
            }
            // What a backup the engine died in was bundling.
            let _ = crate::host::remove_all(&data.join(crate::backup::BUNDLING));
            // A Space's files take their names first; left as they were, the
            // Project waits for the next start (ADR 0069, for good).
            let mut manifest =
                match crate::old::rename_files(&data).and_then(|()| Manifest::read(&data)) {
                    Ok(manifest) => manifest,
                    Err(error) => {
                        tracing::error!(data = %data.display(), %error, "a Project did not open");
                        continue;
                    }
                };
            if upgrading {
                crate::old::said_before_fence(&data, &mut manifest);
            }
            if let Some(kept) = folders.get(&manifest.folder) {
                tracing::warn!(
                    folder = %manifest.folder.display(),
                    kept = %kept.display(),
                    skipped = %data.display(),
                    "two Projects name the same folder; the second stays closed"
                );
                continue;
            }
            folders.insert(manifest.folder.clone(), data.clone());
            let id = manifest.id;
            let why = if !manifest.folder.is_dir() {
                tracing::warn!(
                    folder = %manifest.folder.display(),
                    "a Project's folder is gone; it waits to be located"
                );
                None
            } else {
                match kernel.open_project(data.clone(), manifest.clone()).await {
                    Ok(project) => {
                        kernel
                            .projects
                            .write()
                            .await
                            .insert(id, Entry::Open(project));
                        continue;
                    }
                    Err(error) => {
                        tracing::error!(data = %data.display(), %error, "a Project did not open");
                        Some(crate::kernel::said(&error).into())
                    }
                }
            };
            let manifest = Box::new(manifest);
            let closed = Entry::Closed {
                data,
                manifest,
                why,
            };
            kernel.projects.write().await.insert(id, closed);
        }
        peers.tried(&ids, ids.len());
        if upgrading {
            crate::old::upgraded(&self.data);
        }
        kernel.find_signs();
        kernel.find_missing();
        Ok(kernel)
    }
}

/// The file that keeps the passes when the engine names none.
const PASSES: &str = "passes.sqlite3";

/// A pass is for its Project, so it stops at this machine's scope but for
/// the tools (ADR 0032).
pub(crate) fn outside_machine() -> Refusal {
    Refusal::forbidden("An Agent's pass is for its Project, not this machine.")
}

impl Kernel {
    /// `root` is where a new Project's folder goes (`~/Banda` by default),
    /// and `data` where Banda keeps the Projects' own data
    /// (`~/.local/share/banda`, ADR 0026). `owner` is the Person who owns
    /// this computer's Projects.
    pub fn builder(
        root: impl Into<PathBuf>,
        data: impl Into<PathBuf>,
        owner: PersonId,
    ) -> KernelBuilder {
        KernelBuilder {
            root: root.into(),
            data: data.into(),
            owner,
            modules: Vec::new(),
            machine: None,
            environment: Arc::new(Nowhere),
            copier: None,
            sealer: None,
            mover: None,
            starters: None,
            passes: None,
            pass_term: passes::TERM,
            named: None,
            power: None,
            apps: Vec::new(),
            registry: None,
            added: Vec::new(),
            own: Vec::new(),
            back_from: None,
        }
    }

    /// Where a method of `module` runs. A module of the machine runs in
    /// this machine's scope, and its method names no Project, or the
    /// machine's own ID, as a stream does. Any other runs in the Project it
    /// names, or its caller's pass names, behind the Project wall. A pass
    /// reaches the machine only through its tools, and what the module
    /// says passes reach ([`Module::passes_reach`]), which are handed the
    /// wall they see behind (ADR 0032). A `guest` reaches there what the
    /// module says guests do ([`Module::guests_reach`]), in a Project
    /// that is none here too: the devices port lets one in so for what
    /// needs no Project.
    pub(crate) async fn place(
        &self,
        module: &dyn Module,
        method: &str,
        rest: &str,
        named: Option<ProjectId>,
        only: Option<ProjectId>,
        guest: bool,
    ) -> Result<(Arc<Project>, Option<Wall>), Refusal> {
        if module.scope() == Scope::Project {
            let id = named.or(only);
            access::within(only, id)?;
            let id = id.ok_or_else(|| Refusal::invalid(format!("{method} needs a Project.")))?;
            let project = self.project(id).await?;
            // A pass's call is walled in its Project, as the path guard
            // reads it.
            let wall = only.map(|project_id| Wall {
                project: project_id,
                sees_others: project.sees_others(),
            });
            return Ok((project, wall));
        }
        let machine = (self.machine.as_ref())
            .ok_or_else(|| Refusal::not_found("This engine has no machine's scope."))?;
        if named.is_some_and(|id| id != machine.id()) {
            return Err(Refusal::invalid(format!(
                "{method} is this machine's: it names no Project."
            )));
        }
        let wall = match only {
            None => None,
            Some(project)
                if (guest && module.guests_reach(rest))
                    || self.runs().tools.iter().any(|tool| tool.method == method)
                    || module.passes_reach(rest) =>
            {
                let sees_others = match self.project(project).await {
                    Ok(project) => project.sees_others(),
                    // A guest in a Project that is none here sees no
                    // Project at all.
                    Err(_) if guest && !self.projects.read().await.contains_key(&project) => false,
                    Err(refusal) => return Err(refusal),
                };
                Some(Wall {
                    project,
                    sees_others,
                })
            }
            Some(_) => return Err(outside_machine()),
        };
        Ok((machine.clone(), wall))
    }

    pub(crate) async fn open_project(
        &self,
        data: PathBuf,
        manifest: Manifest,
    ) -> Result<Arc<Project>, Error> {
        let engine = Shared {
            members: self.members.clone(),
            passes: self.passes.clone(),
            window: self.window.clone(),
            environment: self.environment.clone(),
            copies: crate::copies::Copies {
                copier: self.copier.clone(),
                root: self.root.join(crate::copies::COPIES),
            },
            machine: self.machine.clone(),
            projects: None,
            peers: None,
            back_from: self.back_from.clone(),
        };
        let modules = self.runs().in_projects.clone();
        Project::open(data, manifest, modules, engine, &self.boot).await
    }
}
