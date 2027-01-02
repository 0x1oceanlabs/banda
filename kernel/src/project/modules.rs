//! Running modules of a Project, cross-Project delivery and reads, and the
//! environment, window and outbox services a module reaches on its Project.

use super::{ModuleProject, Project, read_here, reads};
use crate::environment::Environment;
use crate::module::Module;
use crate::outbox::{self, Boot, Claim, Lease, Outcome};
use crate::store::Store;
use crate::tables::Tables;
use crate::{CommandId, Error, Participant, PersonId, ProjectId, Refusal};
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

impl Project {
    pub(crate) fn store(&self) -> &Store {
        &self.store
    }

    /// The modules that run here now: every one of its scope but those
    /// turned off here ([`Project::available`]).
    pub(crate) fn modules(&self) -> Arc<[Arc<dyn Module>]> {
        self.running.modules()
    }

    /// The module `name` as this Project runs it now; none when it is
    /// turned off here, or was taken away. One put in another's place
    /// while the engine runs is each Project's as that Project took it,
    /// so a call here never runs the old one over tables the new one's
    /// steps changed.
    pub(crate) fn serving(&self, name: &str) -> Option<Arc<dyn Module>> {
        self.running.serving(name)
    }

    /// Takes `module`, added while the engine runs, or put in the place of
    /// the one of its name: its tables come up to date here
    /// ([`Store::add`]), and it is told it opened, as when the Project
    /// does. One it replaces has ended its calls here first, and none
    /// begins meanwhile: a module new here waits for nothing. Why it is
    /// turned off here, when its tables do not come up to date or it does
    /// not open.
    pub(crate) async fn add(self: &Arc<Self>, module: &Arc<dyn Module>) -> Option<String> {
        let name = module.name();
        let _still = match self.serving(name) {
            Some(_) => Some(self.moving.write().await),
            None => None,
        };
        let taken = async {
            if let Some(off) = self.store.add(Tables::of(&**module)).await? {
                return Ok::<_, Error>(Some(off.words()));
            }
            // What the Project's file carried for it, it hears first, as it
            // would have as the Project opened.
            outbox::hear(self, std::slice::from_ref(module)).await?;
            // It is not among those that run here yet: what it declares
            // is read of it, not of one it takes the place of.
            let taken = ModuleProject {
                taken: Some(module.clone()),
                ..self.module(name)
            };
            module.opened(taken).await?;
            Ok(None)
        };
        let off = match taken.await {
            Ok(off) => off,
            Err(error) => Some(Refusal::from(error).message),
        };
        let runs = off.is_none().then(|| module.clone());
        self.running.put(name, runs);
        match &off {
            None => {
                // What waited while it was off, or not there, may run.
                self.store.outbox_signal().notify_one();
            }
            Some(why) => {
                tracing::error!(
                    module = name, project = %self.id, why,
                    "a module added is turned off in a Project"
                );
            }
        }
        off
    }

    /// Lets go of the module `name`, taken away while the engine runs,
    /// once its calls here have ended: it runs nothing here from then,
    /// and what it kept stays.
    pub(crate) async fn remove(&self, name: &str) {
        let _still = self.moving.write().await;
        self.running.put(name, None);
    }

    /// Refuses `app_unavailable`, with why, when `module` is turned off
    /// here: its tables did not come up to date as this opened.
    pub(crate) fn available(&self, module: &str) -> Result<(), Refusal> {
        match self.store.off_of(module) {
            None => Ok(()),
            Some(off) => Err(Refusal::app_unavailable(format!(
                "{module} is turned off in this Project. {}",
                off.words()
            ))),
        }
    }

    pub(crate) fn boot(&self) -> &Boot {
        &self.boot
    }
}

impl ModuleProject {
    pub fn id(&self) -> ProjectId {
        self.project.id
    }

    /// The Project as the call of a caller that stands as a member at
    /// most sees it.
    pub(crate) fn at_most_member(self, at_most_member: bool) -> Self {
        Self {
            at_most_member,
            ..self
        }
    }

    /// Whether the call it is seen by stands as a member at most.
    pub(crate) fn capped(&self) -> bool {
        self.at_most_member
    }

    /// The Project's own folder, in a Copy too.
    pub fn own_folder(&self) -> PathBuf {
        self.project.folder()
    }

    /// Where this module may keep files of its own for the Project, outside
    /// its folder: `projects/<id>/`, beside the Project's SQLite.
    pub fn data(&self) -> &Path {
        &self.project.data
    }

    /// Whether the Person trusts the Project now
    /// ([`ProjectSummary::trusted`](crate::ProjectSummary::trusted));
    /// [`Module::trust_changed`](crate::Module::trust_changed) tells when it
    /// changes.
    pub fn trusted(&self) -> bool {
        self.project.trusted()
    }

    /// Whether the Person said they trust the Project
    /// ([`ProjectSummary::trust_said`](crate::ProjectSummary::trust_said)): only then do its Harnesses' programs
    /// get the Person's GitHub token (ADR 0083).
    pub fn trust_said(&self) -> bool {
        self.project.trust_said()
    }

    /// The Project's name as the Person sees it; empty for one in No
    /// Project.
    pub fn name(&self) -> String {
        self.project.manifest.lock().unwrap().name.clone()
    }

    /// Whether it is one Thread's Project, in No Project (ADR 0046).
    pub fn scratch(&self) -> bool {
        self.project.scratch()
    }

    /// Its words to its Agents, as its Person or a trusted Agent wrote them
    /// (`projects.update`); none when it says none, as in No Project.
    pub fn instructions(&self) -> Option<String> {
        Some(self.project.instructions()).filter(|words| !words.is_empty())
    }

    /// Carries `method`, a command of this module named without its
    /// prefix, to the same module in `to`, another open Project of this
    /// machine, for `author`: what an effect of this Project delivers
    /// there, as an Agent's message to a Task of another Project (ADR
    /// 0166, decisions 3 and 6). The way is the router's for a command:
    ///
    /// - only a method the module says arrives so ([`Module::arrives`]);
    /// - it keeps a receipt there under `command`, so an effect run again
    ///   delivers once, and gets the answer it got;
    /// - the access rule runs there, by `author`'s rights in `to` with no
    ///   trust, and the module's handler decides the rest;
    /// - the call is walled in `to`, and says it came from here
    ///   ([`Call::delivered_from`](crate::Call::delivered_from)).
    ///
    /// An Agent's word is its Person's whose turn it works on now, or, where
    /// the module says `whose` it is, as of one that waited, theirs: by them it
    /// is judged in `to`, and another machine is told them first, if its Task
    /// is for them (#5369).
    ///
    /// A word of this machine's own (`Participant::Machine`, ADR 0182)
    /// goes only to another machine, which names it by its key there.
    ///
    /// A Project this machine does not have is one of another machine of
    /// the Person's network: an Agent's command goes to it by the road
    /// the engine gave ([`Machines`](crate::Machines)), and arrives there
    /// by the same way (`Kernel::carried`); one older there holds it
    /// (`Undelivered::Held`, ADR 0183). With no road, no such Project,
    /// which is final; as the engine starts, one not opened yet, or any not
    /// here before that road is given, is refused `app_unavailable`.
    ///
    /// [`Module::arrives`]: crate::Module::arrives
    pub async fn deliver(
        &self,
        to: ProjectId,
        command: CommandId,
        method: &str,
        author: Participant,
        whose: Option<PersonId>,
        params: Value,
    ) -> Result<Value, crate::Undelivered> {
        let arrival = match (author, self.machine_projects()) {
            (Participant::Machine(_), Some(here)) if here.read().await.contains_key(&to) => {
                let refused = "A machine's own word goes only to another machine.";
                return Err(Refusal::invalid(refused).into());
            }
            (Participant::Machine(_), _) => Err(crate::no_project()),
            _ => {
                let learned = self.learns(author);
                let by = (author, whose);
                (self.arrival(to, method, by, &params, Some(command), learned)).await
            }
        };
        match arrival {
            Ok(arrival) => Ok(arrival.run(method, params, Ok(())).await?),
            // Not of this machine: by the road, if it takes this one's word.
            Err(refused) if refused == crate::no_project() => {
                (self.by_road(to, method, Some(command), (author, whose), params)).await
            }
            Err(refused) => Err(refused.into()),
        }
    }

    /// This machine's own scope.
    pub(crate) fn machine(&self) -> &Project {
        self.project.machine.as_deref().unwrap_or(&self.project)
    }

    /// Reads with `method`, a call of this module named without its
    /// prefix, in the same module in every other open Project, for
    /// `author`, by the way [`ModuleProject::deliver`] takes with a
    /// command, under no receipt: what an Agent finds of the others, as
    /// their Tasks (ADR 0166, decision 4). This machine's Projects first,
    /// then those of the Person's other machines, by the road the engine
    /// gave ([`Machines::gather`](crate::Machines::gather)), for an
    /// Agent's reading alone, as what goes between machines is never a
    /// Person's word. This machine's are read once its first opening
    /// ended ([`read_here`]); one that gives no answer is a null, and in
    /// `unanswered`. A machine away gives none (`Gathered`).
    pub async fn read_everywhere(
        &self,
        method: &str,
        author: Participant,
        params: Value,
    ) -> ReadEverywhere {
        // Read once for them all, and not at all where none asks.
        let learned = futures::FutureExt::shared(self.learns(author));
        let here = async {
            // A machine's own word reads nothing here (ADR 0182).
            let not_a_machine = |_: &_| !matches!(author, Participant::Machine(_));
            let Some(projects) = self.machine_projects().filter(not_a_machine) else {
                return Default::default();
            };
            let read = |to| {
                let (params, learned) = (params.clone(), learned.clone());
                async move {
                    let arrival = self.arrival(to, method, (author, None), &params, None, learned);
                    let arrival = arrival.await?;
                    arrival.read(method, params).await
                }
            };
            let peers = self.machine().peers.as_deref();
            read_here(&projects, peers, Some(self.id()), read).await
        };
        let elsewhere = async {
            let Participant::Agent(_) = author else {
                return Ok(Vec::new());
            };
            let by = (author, None);
            let Some((road, carried)) = self.road_for(method, by, learned.clone()).await? else {
                return Ok(Vec::new());
            };
            let speaks = carried.speaks();
            let gather = crate::peers::Gather {
                method: format!("{}.{method}", self.module),
                carried,
                params: params.clone(),
            };
            Ok(road.gather(gather, speaks).await)
        };
        let ((here, unanswered), elsewhere) = futures::join!(here, elsewhere);
        ReadEverywhere {
            here,
            elsewhere,
            unanswered,
        }
    }

    /// The other open Projects of this machine, every one its members', by ID and name, where
    /// [`ModuleProject::deliver`] and [`ModuleProject::read_everywhere`] reach (ADR 0166,
    /// decision 4), from a module of the machine too; one in No Project by an empty name.
    pub async fn neighbours(&self) -> Vec<(ProjectId, String)> {
        let Some(projects) = self.machine_projects() else {
            return Vec::new();
        };
        let projects = projects.read().await;
        let open = reads::answering(&projects, Some(self.id()));
        let named = |open: &Arc<Project>| (open.id, open.manifest.lock().unwrap().name.clone());
        open.map(named).collect()
    }

    /// This machine's Projects.
    pub(super) fn machine_projects(&self) -> Option<crate::kernel::Projects> {
        self.machine().projects.as_ref()?.upgrade()
    }

    /// The same module in `other`, as a call that reaches it from this
    /// Project sees it ([`Call::other`](crate::Call::other)).
    /// Refused when the module is turned off there.
    pub(crate) fn beside(&self, other: Arc<Project>) -> Result<ModuleProject, Refusal> {
        Ok(super::beside(other, self.module)?.at_most_member(self.at_most_member))
    }

    /// Where the Project's programs run (ADR 0084): a module starts each
    /// one there, never by itself. The machine's scope has the engine's,
    /// for what its modules start.
    pub fn environment(&self) -> Arc<dyn Environment> {
        self.project.environment.clone()
    }

    /// Asks a window that can do `need` `what`, under this module's name,
    /// for `by` in this Project (ADR 0029, decision 2): a window of the
    /// Person `by` stands as ([`Members::own`](crate::access::Members::own): an Agent's, the Person who
    /// started what it works on), never another member's (#3375).
    pub async fn ask_window(
        &self,
        by: Participant,
        need: crate::Can,
        what: &str,
        params: Value,
        within: Duration,
    ) -> Result<Value, Refusal> {
        let method = format!("{}.{what}", self.module);
        let window = &self.project.window;
        (window.ask(need, method, self.project.id, by, params, within)).await
    }

    /// Watches `dirs`, each by itself, until the [`Watch`](banda_system::Watch)
    /// is dropped: the engine's one watcher, shared by every module (ADR
    /// 0073, decision 14). Fails only when the system gives no watcher.
    pub fn watch(&self, dirs: impl IntoIterator<Item = PathBuf>) -> std::io::Result<crate::Watch> {
        banda_system::kernel::watch(dirs)
    }

    /// Whether a window that can do `need` is open to ask: a module's own
    /// work that only a window does, or that only a window shows, waits
    /// for one, anyone's; a call's asks of `by`'s, the one
    /// [`Call::ask_window`](crate::Call::ask_window) asks (#3375).
    pub fn window_open(&self, need: crate::Can, by: Option<&crate::Participant>) -> bool {
        self.project.window.open(need, by)
    }

    /// Takes for `worker`, a worker outside the engine, the first ready
    /// effect of this module's `kinds` queued for one
    /// ([`Tx::enqueue_for_worker`](crate::Tx::enqueue_for_worker)): due, and the first of its key, with
    /// nothing of its key running. Its lease lasts `term`, at most
    /// [`LONGEST_LEASE`](crate::LONGEST_LEASE): the worker renews it before
    /// it runs out, and settles the effect under its claim. One that runs
    /// out is cut short, as a restart cuts the engine's own runs
    /// ([`Module::on_restart`](crate::Module::on_restart)). None when
    /// nothing is ready (ADR 0082, A6).
    pub async fn lease(
        &self,
        worker: &str,
        kinds: &[&str],
        term: Duration,
    ) -> Result<Option<Lease>, Error> {
        outbox::lease(&self.project, self.module, worker, kinds, term).await
    }

    /// Renews the lease of `claim` for `term` from now. Refused as
    /// `conflict` once the effect was taken again, after its lease ran out,
    /// or settled: its worker stops, and writes nothing.
    pub async fn renew(&self, claim: Claim, term: Duration) -> Result<(), Refusal> {
        outbox::renew(&self.project, self.module, claim, term).await
    }

    /// Settles a run a worker held under `claim`, as a run in the engine
    /// ends: done, with what this module writes of it; to retry, as its
    /// kind's [`Retry`](crate::Retry) says; or failed. Refused as
    /// `conflict`, writing nothing, once the effect was taken again, after
    /// its lease ran out, or settled. A write that fails leaves the lease
    /// as it was, for the worker to finish again.
    pub async fn finish(&self, claim: Claim, outcome: Outcome) -> Result<(), Refusal> {
        outbox::finish_leased(&self.project, self.module, claim, outcome).await
    }

    /// This module, as it is taken here now, or as it runs here.
    pub(crate) fn itself(&self) -> Result<Arc<dyn Module>, Refusal> {
        (self.taken.clone())
            .or_else(|| self.project.serving(self.module))
            .ok_or_else(|| Refusal::conflict(format!("{} does not run here.", self.module)))
    }
}

/// What [`ModuleProject::read_everywhere`] read: what this machine's
/// other Projects answered, and each of the Person's other machines.
#[derive(Debug)]
pub struct ReadEverywhere {
    pub here: Vec<Value>,
    /// Refused where this machine kept the Agent from the others, as
    /// `busy` where that could not be read ([`ModuleProject::road_for`]).
    pub elsewhere: Result<Vec<crate::Gathered>, Refusal>,
    /// The Projects here that gave no answer, each a null in `here`:
    /// refused, late, missing, or not opened yet (#3186).
    pub unanswered: Vec<ProjectId>,
}
