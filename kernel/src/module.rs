use crate::access::{self, Right};
use crate::kernel::Projects;
use crate::methods::{Kind, Tool, needs_command_id};
use crate::outbox::{Effect, OnRestart, Outcome, Retry, Settled};
use crate::project::ModuleProject;
use crate::store::Receipt;
use crate::{CommandId, DeviceId, Error, Participant, PersonId, ProjectId, Refusal, Tx};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;
use std::time::Duration;
use tokio::sync::mpsc;
use uuid::Uuid;

/// What a module says now and keeps nowhere, such as a terminal's output:
/// pieces in order, until its sender drops. Only those who hear it now get
/// it, and one heard again starts again; the event log is for what the work
/// keeps.
pub type Stream = mpsc::Receiver<Value>;

/// What `watched` holds now, then again each time it changes, until the one
/// who hears it stops: the stream of a value its module keeps current.
pub fn watching<T>(watched: tokio::sync::watch::Receiver<T>) -> Stream
where
    T: Serialize + Send + Sync + 'static,
{
    watching_as(watched, |value| serde_json::to_value(value).ok())
}

/// [`watching`], each value said as `say` says it; the stream ends at one
/// it says nothing of.
pub fn watching_as<T>(
    mut watched: tokio::sync::watch::Receiver<T>,
    say: impl Fn(&T) -> Option<Value> + Send + 'static,
) -> Stream
where
    T: Send + Sync + 'static,
{
    let (send, hear) = mpsc::channel(1);
    tokio::spawn(async move {
        loop {
            let Some(now) = say(&*watched.borrow_and_update()) else {
                break;
            };
            if send.send(now).await.is_err() {
                break;
            }
            tokio::select! {
                changed = watched.changed() => if changed.is_err() { break },
                () = send.closed() => break,
            }
        }
    });
    hear
}

/// Where a module keeps its data and runs its methods (ADR 0025,
/// decision 1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scope {
    /// In each Project: its methods name one.
    Project,
    /// Once for this machine, as the workspaces are, holding every
    /// Project's Panes: its methods name no Project.
    Machine,
}

/// Whose word a method takes from elsewhere ([`Module::arrives`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Arrives {
    /// None: it is called here alone.
    Not,
    /// An Agent's, carried from another Project of this machine or of
    /// another machine of the Person's network (ADR 0166, decision 6).
    /// To another machine it goes only from an Agent whose Task is the
    /// owner's own ([`Members::crosses`](crate::access::Members::crosses)).
    FromProjects,
    /// As [`Arrives::FromProjects`], news the module itself carries, which
    /// tells the Agent it goes as nothing: an answer to one that asked, the
    /// end of a wait, a wake, or the read of whom to wake. It goes to
    /// another machine whoever that Agent's Task is for, as the one there
    /// asked for it; that read is for who began the Task alone (#5302). So
    /// it is between two Projects of one machine (#5429).
    NewsFromProjects,
    /// Another machine's own, as it says one in its own name by the host
    /// key its door proved, and with no Person's rights (ADR 0182): the
    /// mark is its whole right, and the kernel runs no other method so.
    FromMachines,
}

/// A bounded context: its own words, data and contract (ADR 0001, decision
/// 3). The kernel knows a module only through this trait.
///
/// A module's name prefixes its methods (`notes.add`) and its tables
/// (`notes_items`), and its events carry it. It writes only its own tables and reads no
/// other module's, and the kernel holds it to that: its SQL reaches no
/// table outside its prefixes (ADR 0062, decision 5). Modules reach each
/// other only by commands and events.
#[async_trait::async_trait]
pub trait Module: Send + Sync + 'static {
    /// Lowercase letters: the prefix of its methods, events and tables.
    fn name(&self) -> &'static str;

    /// The prefixes its tables kept from an id it had before, as its
    /// `app.toml` declares them (`legacy-prefixes`): its SQL reaches
    /// `<prefix>_*` too. A module whose id changes keeps its tables'
    /// names, for data at rest is never renamed (ADR 0085, decision 12).
    /// Lowercase letters, none another module's name.
    fn legacy_prefixes(&self) -> &'static [&'static str] {
        &[]
    }

    /// The ids it had before, the oldest first, as its `app.toml` declares
    /// them (`was`). Nothing written under one is lost (ADR 0085, decision
    /// 12): its methods answer by an old id too, and its events written
    /// under one read as under its name. What the kernel keeps for it at
    /// rest stays under the oldest ([`kept`](crate::tables::kept)), so a
    /// build from before the change still finds it. Lowercase letters,
    /// none another module's name.
    fn was(&self) -> &'static [&'static str] {
        &[]
    }

    /// The names its methods had in another module's table, as its
    /// `app.toml` declares them (`was-methods`): each the start of an old
    /// name, which the method's own name ends. `notes.old_` says its
    /// `add` was `notes.old_add`. Its methods answer by those names
    /// too, before that module's own, so a window or a CLI of another
    /// build still finds a method that moved (ADR 0085, decision 12).
    fn was_methods(&self) -> &'static [&'static str] {
        &[]
    }

    /// Its `app.toml`, whole: `include_str!("../../app.toml")`. The kernel
    /// reads in it what the module hears of other parts
    /// (`[needs.listens]`, ADR 0082, decision 2), and refuses it a
    /// listener of another's facts it does not declare
    /// ([`ModuleProject::hears`](crate::ModuleProject::hears)). One that
    /// hears only its own says nothing. And it reads in it what one who
    /// only reads hears of a module of the machine (`[readers]`), and which
    /// of its facts are one Person's own (`[own]`).
    fn manifest(&self) -> &'static str {
        ""
    }

    /// Where its data lives: each Project's, or this machine's.
    fn scope(&self) -> Scope {
        Scope::Project
    }

    /// Its own ledger of migrations. Each step runs once, in order, and a
    /// shipped step never changes.
    fn migrations(&self) -> &'static [&'static str];

    /// The right each of its methods needs, or `None` when it has no such
    /// method. `method` comes without the module's prefix. A module parses
    /// it into its own method enum and maps that with one exhaustive
    /// `match`, so the compiler rejects a method without a right (ADR 0002,
    /// decision 9). The kernel decides before [`Module::call`] runs.
    fn right(&self, method: &str) -> Option<Right>;

    /// The kind of each of its methods, `Self::method_kind(method)`, or
    /// `None` when it has no such method. A command keeps a receipt
    /// ([`Kernel::answer`](crate::Kernel::answer)).
    fn kind(&self, method: &str) -> Option<Kind>;

    /// Whether one of its commands runs on past one write before it
    /// answers, as a sign-in that waits for the Person does. The router
    /// keeps such a command in no queue, so the next commands of its
    /// session go on beside it (ADR 0082, decision 4). `method` comes
    /// without the module's prefix. Work longer than one write should
    /// answer at once and report through facts; until it does, it is
    /// named here.
    fn runs_on(&self, _method: &str) -> bool {
        false
    }

    /// What one of its calls keeps its order by, when it runs after every
    /// such call its session sent before it: the thing it acts on, as the
    /// terminal a Person types into, where a key lands after the key
    /// before it. The router keeps the calls of one such thing in a queue
    /// of their own, beside the scope's commands and behind none of them,
    /// nor behind another thing's calls, so a client sends the next before
    /// the last answers (ADR 0124, SE8). `method` comes without the
    /// module's prefix. `None` for a call that runs as it arrives, and for
    /// a thing there is not: the queue lasts as long as the connection, so
    /// a client makes none for an ID of its choosing.
    fn in_order(&self, _method: &str, _params: &Value) -> Option<Uuid> {
        None
    }

    /// Its methods an Agent may call as tools: the lines of its `methods!`
    /// table marked `tool`, `Self::method_tools(self.name())` (ADR 0019,
    /// decision 3).
    fn tools(&self) -> Vec<Tool> {
        Vec::new()
    }

    /// Whether a pass reaches `method` of this machine's module, named
    /// without the module's prefix, though it is no Agent's tool: what a
    /// Harness process asks for itself, as a gateway account's key (ADR
    /// 0078, decision 1). Its handler says whose pass may. The lines of its
    /// `methods!` table marked `pass`, `Self::method_passes(method)`.
    fn passes_reach(&self, _method: &str) -> bool {
        false
    }

    /// Whether a guest reaches `method`: another of the Person's machines,
    /// let in at the door to bring one Task into one Project (ADR 0125,
    /// decision 4). The lines of its `methods!` table marked `guest`,
    /// `Self::method_guests(method)`; a guest calls nothing else.
    fn guests_reach(&self, _method: &str) -> bool {
        false
    }

    /// Whose word `method`, a command or a call named without the
    /// module's prefix, takes from elsewhere ([`ModuleProject::deliver`]).
    /// [`Arrives::FromProjects`]: what this module carries to it from
    /// another Project of this machine, an Agent's message to a Task of
    /// another Project or a call that reads its Tasks (ADR 0166,
    /// decisions 4 and 6), and what a machine of the Person's network
    /// brings from a Project of its own (decision 6).
    /// [`Arrives::FromMachines`]: what another machine says in its own
    /// name (ADR 0182), and nothing else. Its handler reads where it came
    /// from in [`Call::delivered_from`], and from which machine when it is
    /// another in [`Call::delivered_from_machine`]: one that takes
    /// nothing from another machine refuses there. Nothing else arrives
    /// so.
    fn arrives(&self, _method: &str) -> Arrives {
        Arrives::Not
    }

    /// Runs once a Project opens, after the outbox settled what a restart cut
    /// short and before any effect runs: a module can pick up its work here,
    /// and finds it as the last boot left it.
    async fn opened(&self, _project: ModuleProject) -> Result<(), Error> {
        Ok(())
    }

    /// Runs as the Project is removed (ADR 0026): a module stops what it
    /// runs there, its turns and its programs, before the Project's data
    /// goes.
    async fn closing(&self, _project: ModuleProject) {}

    /// Refuses a folder move while this module still has work in the Project.
    /// The kernel excludes new calls while checking every module and moving.
    async fn can_move(&self, _project: ModuleProject) -> Result<(), Refusal> {
        Ok(())
    }

    /// The folder is about to move, as every module let it
    /// ([`Module::can_move`]). Let go of idle processes that work in it:
    /// Windows moves no folder a process works in (ADR 0090, decision 3).
    /// No call runs till it moved, and work after reads the new folder.
    async fn moving(&self, _project: ModuleProject) {}

    /// The Person trusted the Project, or took its trust back (ADR 0083,
    /// decision 5). A module lets go of what started under the other, so
    /// what starts next reads [`ModuleProject::trusted`] as it is now.
    async fn trust_changed(&self, _project: ModuleProject) {}

    /// One of its methods, already allowed. `method` comes without the
    /// module's prefix.
    async fn call(&self, call: Call, method: &str, params: Value) -> Result<Value, Refusal>;

    /// One of its streams, already allowed. `method` comes without the
    /// module's prefix, and [`Module::right`] names its right too.
    async fn stream(&self, _call: Call, method: &str, _params: Value) -> Result<Stream, Refusal> {
        Err(Refusal::invalid(format!(
            "{} has no stream named {method}.",
            self.name()
        )))
    }

    /// Runs one of its side effects from the outbox, of those the engine
    /// runs ([`Tx::enqueue`]). A run holds its key until it ends, so a
    /// module bounds how long its own runs take.
    ///
    /// One of the kind `project.packs` no module queued: its Project's file
    /// is being made (ADR 0184, decision 2), and its payload's `into` names
    /// an empty folder. What the module puts there goes in the file as if it
    /// were in the Project's data, at the same place: what it keeps outside
    /// it, as a session in its Harness's own home. A module that keeps
    /// nothing so runs no such effect.
    async fn run(&self, _project: ModuleProject, effect: Effect) -> Outcome {
        Outcome::Fail(format!(
            "{} runs no effect of kind {}",
            self.name(),
            effect.kind
        ))
    }

    /// What one of its effects that a restart cut short becomes, or one
    /// whose worker's lease ran out.
    fn on_restart(&self, _kind: &str) -> OnRestart {
        OnRestart::Abandon
    }

    /// How one of its effects that asks to retry tries again: a few tries,
    /// for work on this host, or until a deadline, for work over the
    /// network (ADR 0082, A6).
    fn retry(&self, _kind: &str) -> Retry {
        Retry::default()
    }

    /// Writes, in the same transaction, what it means that an effect will
    /// not run to its end: an event the Person can see, a state to undo.
    ///
    /// One of the kind `project.restored` no module queued: its Project was
    /// restored from a file a Person kept (ADR 0184, decision 6), so its
    /// module writes that it is at rest, and nothing that ran or waited as
    /// the file was made goes on by itself. Its payload's `anew` says
    /// whether it is a new Project beside the one it was, which may go on
    /// elsewhere. It comes once, before the effects the file carried and
    /// before [`Module::opened`]; never to a Project that moved here, which
    /// goes on.
    fn settle(&self, _tx: &mut Tx<'_>, _effect: &Effect, _settled: &Settled) -> Result<(), Error> {
        Ok(())
    }
}

/// The wall a pass keeps an Agent behind (ADR 0019, decision 2): the one
/// Project it works in, and whether its Person lets that Project's Agents see
/// the other Projects' Panes (ADR 0032). A module of this machine answers a
/// walled call with what it may see; a module of a Project holds its paths
/// inside the Project's folder ([`Reach`](crate::Reach)).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Wall {
    pub project: ProjectId,
    pub sees_others: bool,
}

/// Where a delivered call came from: a Project, and the machine of the
/// Person's network it is on when it is another than this one
/// ([`Kernel::carried`](crate::Kernel)).
#[derive(Clone, Copy)]
struct Delivered {
    project: ProjectId,
    machine: Option<DeviceId>,
    /// Whose own it reads, where that is not whom its Agent works for now:
    /// who began its Task, as another machine says, a member here or one who
    /// was (`Members::said_to_begin`), and for news from a Project beside;
    /// whom such a machine names first; and whose a word from a Project
    /// beside is that waited (#5369).
    began: Option<PersonId>,
}

/// One allowed call to a module's method: who makes it, in which Project, and
/// for a command the receipt that makes it run once.
pub struct Call {
    participant: Participant,
    project: ModuleProject,
    method: String,
    receipt: Option<Receipt>,
    wall: Option<Wall>,
    subject: Option<Uuid>,
    runs: Option<String>,
    device: Option<DeviceId>,
    /// The Copy its caller's pass names (ADR 0145, decision 7), for a call
    /// to a module of the machine, which is seen in no Project's Copy.
    works_in: Option<String>,
    /// Every Project of this machine, which a call may reach
    /// ([`Call::other`]); none for a stream.
    projects: Option<Projects>,
    /// Where a delivered command came from ([`ModuleProject::deliver`]);
    /// none for any other call.
    from: Option<Delivered>,
    /// Whether its caller asked for strict parameters (ADR 0171, decision
    /// 4).
    strict: bool,
}

/// Another Project, as the module of a call that reaches it sees it
/// ([`Call::other`]). While it is held, that Project's folder does not
/// move, as the call's own does not while it runs, and its data is not
/// put away: removed meanwhile, it goes once the call let go of it.
pub struct Other {
    project: ModuleProject,
    _reached: crate::kernel::Reached,
}

impl std::ops::Deref for Other {
    type Target = ModuleProject;

    fn deref(&self) -> &ModuleProject {
        &self.project
    }
}

impl Call {
    pub(crate) fn new(
        participant: Participant,
        project: ModuleProject,
        method: String,
        receipt: Option<Receipt>,
        wall: Option<Wall>,
        subject: Option<Uuid>,
        runs: Option<String>,
    ) -> Self {
        Self {
            participant,
            project,
            method,
            receipt,
            wall,
            subject,
            runs,
            device: None,
            works_in: None,
            projects: None,
            from: None,
            strict: false,
        }
    }

    /// The call, its parameters read strictly when its caller asked so.
    pub(crate) fn strictly(self, strict: bool) -> Self {
        Self { strict, ..self }
    }

    /// The call, a command or a read carried from `project`, another
    /// Project of this machine or, with `machine`, of another machine of
    /// the Person's network, which reads the own of who `began` it.
    pub(crate) fn delivered(
        self,
        project: ProjectId,
        machine: Option<DeviceId>,
        began: Option<PersonId>,
    ) -> Self {
        Self {
            from: Some(Delivered {
                project,
                machine,
                began,
            }),
            ..self
        }
    }

    /// The machine of the Person's network this call was carried from,
    /// as its key at the door said it; none for one this machine's own
    /// Project delivered. [`Call::delivered_from`] names the Project
    /// there.
    pub fn delivered_from_machine(&self) -> Option<DeviceId> {
        self.from.and_then(|from| from.machine)
    }

    /// The Project this call was carried from, when its module
    /// delivered it from another Project ([`ModuleProject::deliver`]),
    /// of this machine or, with [`Call::delivered_from_machine`], of
    /// another of the Person's network: its caller's words come from
    /// there.
    pub fn delivered_from(&self) -> Option<ProjectId> {
        self.from.map(|from| from.project)
    }

    /// The call, of a caller that works in the Copy `copy`.
    pub(crate) fn working_in(self, copy: Option<String>) -> Self {
        Self {
            works_in: copy,
            ..self
        }
    }

    /// The Copy its caller works in (ADR 0145): the one its pass names,
    /// where its session works, else, for a pass that names none, as a
    /// Harness's shells', the Copy of its Project the call names, where
    /// they run. None for a caller in no Copy. For a module of the machine,
    /// whose calls are in no Copy themselves.
    pub fn works_in(&self) -> Option<&str> {
        self.works_in.as_deref()
    }

    /// The call, in a session that `device`'s key opened at the door.
    pub(crate) fn on(self, device: Option<DeviceId>) -> Self {
        Self { device, ..self }
    }

    /// The call, able to reach the other Projects of `projects`.
    pub(crate) fn reaching(self, projects: Projects) -> Self {
        Self {
            projects: Some(projects),
            ..self
        }
    }

    pub fn participant(&self) -> Participant {
        self.participant
    }

    /// The Person who calls, as this machine names them (ADR 0179,
    /// decision 8): another name of a member is read as that member.
    /// None for an Agent and for a machine's own word.
    pub fn person(&self) -> Option<PersonId> {
        match self.participant {
            Participant::Person(person) => Some(self.project.project.members().named(person)),
            Participant::Agent(_) | Participant::Machine(_) => None,
        }
    }

    /// The wall its caller's pass keeps it behind; none for the owner.
    pub fn wall(&self) -> Option<Wall> {
        self.wall
    }

    /// Whether its caller names a path outside a Project's folder, which
    /// is the machine's own, its OS user's files (P3-6, #3112): a Person
    /// with no wall who has the machine's right, `Administer`, as the
    /// kernel decides it. A member, a viewer, a guest machine and an
    /// Agent reach only inside the Project's folder they call in.
    pub fn reaches_whole(&self) -> bool {
        self.wall.is_none() && self.allows(Right::Administer, false).is_ok()
    }

    /// Whether its caller may also do what `right` names, as the kernel
    /// decides it: for a method that needs more for some of what it is
    /// given, as `settings.set` does to change the machine's own files
    /// (ADR 0179). An Agent's Project counts as trusted, as its Person
    /// trusts it, for `Administer` alone: a Project's `Manage` is asked by
    /// the right its method names.
    pub async fn allowed(&self, right: Right) -> Result<(), Refusal> {
        let trusts = right == Right::Administer && self.trusts().await;
        self.allows(right, trusts)
    }

    /// [`Call::allowed`], once it is known whether the caller's Project
    /// counts as trusted.
    pub(crate) fn allows(&self, right: Right, trusts: bool) -> Result<(), Refusal> {
        access::at_most_member(self.project.capped(), right, &self.method)?;
        (self.project.project.members()).allows(&self.participant, right, trusts)
    }

    /// The Person whose own the call acts on, as a Person's Quiet, to do
    /// what `right` names: its Person's, or its Agent's Person's, where an
    /// Agent may do it there (`access::Members::own_to`). An Agent of
    /// another machine reads the own of who that machine says began its Task
    /// (#5302), and so does news of a Project beside; a word that waited, of
    /// whose it is; no one's once they were removed; with one member here,
    /// that member's where it names one this machine never had. An Agent of
    /// this machine whose call names no Task has no one's once it had another
    /// member: whom it worked for before says nothing of this call.
    pub async fn own(&self, right: Right) -> Result<PersonId, Refusal> {
        let trusts = self.participant.agent().is_some() && self.trusts().await;
        let members = self.project.project.members();
        if self.from.is_none() && self.subject.is_none() {
            members.own_unnamed(&self.participant)?;
        }
        match self.from.and_then(|from| from.began) {
            Some(began) if !members.has(began) => Err(members.no_member()),
            // Every role reads.
            Some(began) if right == Right::Read => Ok(began),
            _ => members.own_to(&self.participant, right, trusts),
        }
    }

    /// Refused unless the call acts as this machine's owner, to do what
    /// `right` names, for what is the owner's alone, as their look and
    /// their keys (`Members::as_owner`): whom [`Call::own`] says is the
    /// owner. A machine that brings a Task, a member at most, is refused.
    pub async fn as_owner(&self, right: Right) -> Result<(), Refusal> {
        access::not_as_owner(self.project.capped(), &self.method)?;
        let person = self.own(right).await?;
        (self.project.project.members()).as_owner(person)
    }

    /// Whether the Project its caller's pass keeps it in is trusted; none
    /// is for a caller with no wall.
    async fn trusts(&self) -> bool {
        match (self.wall, &self.projects) {
            (Some(wall), Some(projects)) => (crate::kernel::open_in(projects, wall.project).await)
                .is_ok_and(|project| project.trusted()),
            _ => false,
        }
    }

    /// The device whose key opened its caller's session, at the door (ADR
    /// 0124): where the Person sat as they did this. None for a program on
    /// this machine, as the CLI and an Agent.
    pub fn device(&self) -> Option<DeviceId> {
        self.device
    }

    /// The device where the Person is as they make this call: its own at
    /// the door ([`Call::device`]); for a program they run on this
    /// machine, as `banda`, that of their window touched last, as `banda
    /// act` reaches it (ADR 0127, decision 3, as built 2026-12-21). None
    /// for an Agent's call and the window's own page's, and where that
    /// window is this machine's own or none is open: what it does is done
    /// here then, as before.
    pub fn person_at(&self) -> Option<DeviceId> {
        (self.device).or_else(|| self.project.project.window.at(&self.participant))
    }

    /// Refused unless its caller is a program on this machine, as the
    /// window's main is: no device at the door, as the page there, no pass
    /// and no Agent. What a `methods!` line marked `here` asks before its
    /// handler runs, as `network.dial`, which main hands the seed of its
    /// device key. A page served with the owner's secret on the loopback,
    /// where no door is served, is not told from main.
    pub fn asked_here(&self) -> Result<(), Refusal> {
        if self.device.is_none()
            && self.wall.is_none()
            && matches!(self.participant, Participant::Person(_))
        {
            Ok(())
        } else {
            Err(Refusal::forbidden(format!(
                "Only a program on this machine calls {}, as its window's main does.",
                self.method
            )))
        }
    }

    /// The Thread whose session its caller's pass was made for; none for
    /// the owner and for a Harness process's shared pass (ADR 0083,
    /// decision 2). The module that asked for the pass named it, so the
    /// Agent never does.
    pub fn thread(&self) -> Option<Uuid> {
        self.subject
    }

    /// What runs the process or the session its caller's pass is for, as
    /// the module that asked for the pass named it: an Agent's Harness
    /// entry. None for the owner, and for a pass that names nothing.
    pub fn runs(&self) -> Option<&str> {
        self.runs.as_deref()
    }

    pub fn project(&self) -> &ModuleProject {
        &self.project
    }

    /// Whether `project` of this machine is a scratch one, a Thread's in
    /// No Project (ADR 0046); none when this machine does not know it.
    pub async fn scratch(&self, project: ProjectId) -> Option<bool> {
        let projects = self.projects.as_ref()?.read().await;
        projects.get(&project).map(|entry| entry.scratch())
    }

    /// The folder of the Project its caller's pass walls it in, for a call
    /// to a module of the machine ([`Reach::of_machine`](crate::Reach));
    /// none for the owner, and when this machine does not know the Project.
    pub(crate) async fn walled_folder(&self) -> Option<std::path::PathBuf> {
        let wall = self.wall?;
        let projects = self.projects.as_ref()?.read().await;
        let entry = projects.get(&wall.project)?;
        // Its pass names the Copy its session works in: that is where it
        // is held, and where its relative paths start (ADR 0145).
        match &self.works_in {
            Some(copy) => entry.copy_folder(copy),
            None => Some(entry.folder()),
        }
    }

    /// This module in `project`, another open Project of this machine, for
    /// a call that moves the module's own data there, as a Thread moves to
    /// another Project (ADR 0098, decision 14). What it writes there is the
    /// module's own, in that Project's store and data, under no receipt:
    /// it is the call's to write once. Its caller writes there by its
    /// role; an Agent crosses its Project's wall only in a call whose
    /// method needs `Manage` (`access::reaches_others`). The call's own
    /// Project is no other.
    pub async fn other(&self, project: ProjectId) -> Result<Other, Refusal> {
        // The right its method needs, as the Project serves it now.
        let right = (self.method.split_once('.'))
            .and_then(|(module, rest)| self.project.project.serving(module)?.right(rest));
        let projects = (self.projects.as_ref())
            .filter(|_| access::reaches_others(&self.participant, right))
            .ok_or_else(|| access::reaches_none(&self.participant, &self.method))?;
        access::crosses(&self.participant, self.wall.map(|w| w.project), project)?;
        if project == self.project.id() {
            return Err(Refusal::invalid("That is the Project this call runs in."));
        }
        let reached = crate::kernel::reach(projects, project).await?;
        // Writing needs no trust.
        reached
            .project
            .members()
            .allows(&self.participant, Right::Write, false)?;
        Ok(Other {
            project: self.project.beside(reached.project.clone())?,
            _reached: reached,
        })
    }

    /// Asks a window that can do `need` `what`, under this module's name,
    /// for this call's caller in its Project, and waits for the answer at
    /// most `within` (ADR 0029, decision 2): the one its Person touched
    /// last. With no such window, or none that answers in time, it is
    /// refused, and the refusal says whether it may have run; an answer
    /// that is not a `T` is refused too.
    pub async fn ask_window<T: DeserializeOwned>(
        &self,
        need: crate::Can,
        what: &str,
        params: &impl Serialize,
        within: Duration,
    ) -> Result<T, Refusal> {
        let params = serde_json::to_value(params).map_err(|_| Refusal::internal())?;
        let answer = (self.project)
            .ask_window(self.participant, need, what, params, within)
            .await?;
        serde_json::from_value(answer)
            .map_err(|e| Refusal::invalid(format!("Banda's window answered amiss: {e}.")))
    }

    /// The ID this call runs under as a command; a `call` has none.
    pub fn command_id(&self) -> Result<CommandId, Refusal> {
        Ok(self.receipt()?.command)
    }

    fn receipt(&self) -> Result<&Receipt, Refusal> {
        (self.receipt.as_ref()).ok_or_else(|| needs_command_id(&self.method))
    }

    /// Writes this command's change in one transaction with its events,
    /// its outbox rows and a mark on its receipt, so a crash leaves all of
    /// it or none. Once it is written, a resend never runs the command
    /// again ([`Kernel::answer`](crate::Kernel::answer)).
    pub async fn command<T: Send + 'static>(
        &self,
        change: impl FnOnce(&mut Tx<'_>) -> Result<T, Error> + Send + 'static,
    ) -> Result<T, Refusal> {
        let receipt = self.receipt()?.clone();
        self.project.command(receipt, change).await
    }
}

impl crate::methods::Asks for Call {
    fn command_id(&self) -> Result<CommandId, Refusal> {
        Call::command_id(self)
    }

    fn asked_here(&self) -> Result<(), Refusal> {
        Call::asked_here(self)
    }
}

impl crate::methods::Reads for Call {
    fn strict(&self) -> bool {
        self.strict
    }

    fn method(&self) -> &str {
        &self.method
    }
}
