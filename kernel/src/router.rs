//! The router: a call, a command, a stream or a follow, to the module that
//! owns its method, in the scope it runs in, once the Project wall and the
//! access decision allow it.

use crate::access::{self, Caller, Carried, GuestFor, Held, Members, Right};
use crate::events::{self, By, Source};
use crate::kernel::Kernel;
use crate::methods::{Kind, needs_command_id};
use crate::module::{Call, Module, Scope, Stream, Wall};
use crate::project::{Coming, Project, arrive};
use crate::projects::Own;
use crate::scopes::outside_machine;
use crate::store::Answer;
use crate::window::Window;
use crate::{CommandId, DeviceId, ProjectId, Refusal};
use serde_json::Value;
use std::sync::Arc;
use uuid::Uuid;

/// One of a session's queues ([`Kernel::queue`]): of commands, by the scope
/// they run in; or of a module's calls that run in the order sent, by
/// that module, the Project they name and the thing they act on
/// ([`Module::in_order`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Queue {
    Machine,
    Project(ProjectId),
    InOrder(&'static str, Option<ProjectId>, Uuid),
}

/// The prefixes of the kernel's own methods, which no module takes:
/// `projects.*`, the window's road (ADR 0029, decision 2) and the
/// machine's members (ADR 0179).
pub(crate) const OWN: [&str; 3] = ["projects", "window", "members"];

/// The prefixes of the methods that act in no Project's folder and so
/// take no Copy (ADR 0145, decision 7): the kernel's own, `spaces.*`
/// by their name before ADR 0069 (grace), and the window's road. The one
/// list: a call of one that names a Copy is refused, and the Copy the
/// CLI finds from its folder, and the window's `Engine.in` its own, are
/// named for every other method, as [`takes_copy`] says.
pub const NO_COPY: [&str; 4] = ["projects.", "spaces.", "window.", "members."];

/// Whether a call of `method` may name a Copy of its Project: it acts in
/// the Project's folder.
pub fn takes_copy(method: &str) -> bool {
    !NO_COPY.iter().any(|prefix| method.starts_with(prefix))
}

/// Refuses a Copy named for a method that takes none, a mistake.
fn no_copy(method: &str, copy: Option<&str>) -> Result<(), Refusal> {
    match copy {
        Some(_) if !takes_copy(method) => Err(Refusal::invalid(format!(
            "{method} acts in no Project's folder: it takes no Copy."
        ))),
        _ => Ok(()),
    }
}

/// A method of the kernel's own `projects.*` without its prefix, or of
/// `spaces.*`, their name before ADR 0069 (grace).
fn own_method(method: &str) -> Option<&str> {
    (method.strip_prefix("projects.")).or_else(|| method.strip_prefix("spaces."))
}

/// The stream of what this host is called and drawn by (ADR 0095,
/// decision 2): a stream of the machine's, as `window.requests` is, so it
/// is there whatever modules run.
const NAMED: &str = "machine.named";

/// The stream of the Apps this host's engine runs, as its `welcome` lists
/// them: the list now, then again each time one is added, replaced or
/// taken away while it runs (ADR 0126, decision 5). A session's tools are
/// read again as it says so. A stream of the machine's, as
/// `machine.named` is.
const APPS: &str = "machine.apps";

/// The stream of this host's battery and why it is held awake (ADR 0097,
/// decision 6), a stream of the machine's as `machine.named` is.
const POWER: &str = "machine.power";

/// Whether a command may still run by `not_after`, by this machine's clock
/// (ADR 0105): refused `expired` once past it.
fn in_time(not_after: Option<i64>) -> Result<(), Refusal> {
    match not_after {
        Some(at) if crate::now_ms() > at => Err(Refusal::new(
            crate::Code::Expired,
            "Its time had passed, so it did not run.",
        )),
        _ => Ok(()),
    }
}

/// `project` as `module` sees it in a call that names the Copy `copy`,
/// whose caller's pass names `own` (ADR 0145, decision 7).
///
/// - A call that names none acts where its caller's pass says its Thread
///   works, so a session's tools need no word of it.
/// - A pass that names a Copy holds its caller there: it names no other.
///   One that names none, as its Harness's shells' or a Task's in the
///   Project's folder, may name any Copy of its Project.
/// - A module of the machine is seen in no Project's Copy: the Copy its
///   caller works in is the call's to know ([`Call::working_in`], and
///   [`works_in`]).
fn seen(
    project: &Arc<crate::Project>,
    module: &dyn Module,
    copy: Option<&str>,
    own: Option<&str>,
) -> Result<crate::ModuleProject, Refusal> {
    let scope = project.module(module.name());
    // A window's Pane in a Copy names it in all it asks of its Project
    // (`Engine.in`), whichever module answers: this one is in none.
    if module.scope() == crate::Scope::Machine {
        return match (copy, own) {
            (Some(named), Some(own)) if named != own => Err(held(own)),
            _ => Ok(scope),
        };
    }
    match (copy, own) {
        (Some(named), Some(own)) if named != own => Err(held(own)),
        (Some(name), _) | (None, Some(name)) => scope.in_copy(name),
        (None, None) => Ok(scope),
    }
}

/// A guest (ADR 0125, decision 4), a machine that brings a Task, is held
/// to what a move needs: `reached` says whether `method` is that.
fn guest_only(guest: bool, reached: bool, method: &str) -> Result<(), Refusal> {
    match guest && !reached {
        true => Err(Refusal::forbidden(format!(
            "A machine that moves a Task or a Project here calls only what its move needs: {method} is not that."
        ))),
        false => Ok(()),
    }
}

/// Why a pass that names the Copy `own` names no other.
fn held(own: &str) -> Refusal {
    Refusal::forbidden(format!(
        "This Task works in the Copy {own}, and reaches no other."
    ))
}

/// Whether the Project a pass keeps an Agent in counts as trusted for
/// `right` of `module`: its Agent manages a Project's module where its
/// Person trusts it (ADR 0162), the machine's being no Project's to
/// manage, and administers the machine there if its Person is an admin
/// (Roma, 2026-12-09).
fn trusted_for(module: &dyn Module, right: Right, trusts: bool) -> bool {
    trusts && (right == Right::Administer || module.scope() == Scope::Project)
}

/// The module of `method` as `project` runs it now, and the right its
/// method `rest` needs there. One the engine runs may be another in a
/// Project, put in its place while the engine runs and not taken there
/// yet; or none: turned off there, which is refused as such to who may
/// call it by `right`, or taken away.
fn served(
    project: &Project,
    participant: &crate::Participant,
    module: &dyn Module,
    method: &str,
    rest: &str,
    right: Right,
    trusts: bool,
) -> Result<(Arc<dyn Module>, Right), Refusal> {
    let Some(here) = project.serving(module.name()) else {
        let trusted = trusted_for(module, right, trusts);
        project.members().allows(participant, right, trusted)?;
        project.available(module.name())?;
        // The engine has the method, and this Project does not serve its
        // module: no newer Banda serves it either (ADR 0183, decision 4).
        let unknown = None;
        return Err(Refusal {
            unknown,
            ..crate::methods::none(method)
        });
    };
    let right = here
        .right(rest)
        .ok_or_else(|| crate::methods::none(method))?;
    Ok((here, right))
}

/// `method` of `module` by its name now: one called by an id the module
/// had before is the same method, to a pass, a receipt and the module.
fn named<'a>(module: &dyn Module, method: &'a str, rest: &str) -> std::borrow::Cow<'a, str> {
    let name = module.name();
    if method
        .strip_suffix(rest)
        .is_some_and(|prefix| prefix.strip_suffix('.') == Some(name))
    {
        method.into()
    } else {
        format!("{name}.{rest}").into()
    }
}

/// A command another machine of the network brings ([`Kernel::carried`]):
/// the `machine` whose key opened the session, what its frame said it
/// carries, the Project it is for, its ID, and its time.
struct Brought {
    machine: DeviceId,
    carried: Carried,
    to: ProjectId,
    command: CommandId,
    not_after: Option<i64>,
}

impl Kernel {
    /// Gives the road to the Person's other machines, once: what a
    /// module carries to a Project this machine does not have goes by it
    /// ([`ModuleProject::deliver`](crate::ModuleProject::deliver)). With
    /// no module of the machine there is no scope to keep it, and none
    /// is given.
    pub fn reaches(&self, road: Arc<dyn crate::Machines>) {
        if let Some(peers) = self.machine.as_ref().and_then(|own| own.peers.as_ref()) {
            peers.by(road);
        }
    }

    /// The machine of `host_key` said `version` as it welcomed this one:
    /// what was held for it under another version goes now (ADR 0183,
    /// decision 5). The road says it on each welcome; the same version
    /// again wakes nothing.
    pub async fn machine_said(&self, host_key: &str, version: &str) {
        let scopes = self.scopes().await;
        let woke = scopes.iter().map(|project| async move {
            if let Err(error) = crate::held::wake(project, host_key, version).await {
                tracing::error!(%error, project = %project.id(), "the outbox could not wake what it held");
            }
        });
        futures::future::join_all(woke).await;
    }

    /// The network's other machines are `others` now, by their host
    /// keys: what was held for a machine no longer among them ends as
    /// not delivered, as its module says (ADR 0183, decision 5).
    pub async fn others_are(&self, others: &[String]) {
        let Ok(others) = serde_json::to_string(others) else {
            return;
        };
        let scopes = self.scopes().await;
        let ended = scopes.iter().map(|project| {
            let others = others.clone();
            async move {
                if let Err(error) = crate::held::let_go(project, others).await {
                    tracing::error!(%error, project = %project.id(), "the outbox could not let go of what it held");
                }
            }
        });
        futures::future::join_all(ended).await;
    }

    /// This machine's own scope and every open Project: where an effect
    /// may be held.
    async fn scopes(&self) -> Vec<Arc<crate::Project>> {
        let open = self.open_projects().await;
        self.machine.iter().cloned().chain(open).collect()
    }

    /// The Copy a caller works in: its pass's, else the one its call
    /// names, where its pass names none and its Project has that Copy, as
    /// a Harness's shells say from the folder they run in (ADR 0145,
    /// decision 10). The Project is the one its pass walls it in, for a
    /// module of the machine. A Copy of no such name is none: the call is
    /// then where it was.
    async fn works_in(
        &self,
        project: &Arc<crate::Project>,
        wall: Option<&Wall>,
        copy: Option<&str>,
        own: Option<String>,
    ) -> Option<String> {
        if own.is_some() {
            return own;
        }
        let name = copy?;
        let of = match wall {
            Some(wall) if wall.project != project.id() => self.project(wall.project).await.ok()?,
            _ => project.clone(),
        };
        of.copy_named(name).ok().map(|_| name.to_owned())
    }

    /// Whether the Person trusts the Project a pass keeps its caller in,
    /// which lets an Agent manage it as they do (ADR 0162). The owner's
    /// secret keeps them in none, and needs no trust.
    async fn trusts(&self, only: Option<ProjectId>) -> bool {
        match only {
            Some(only) => self
                .project(only)
                .await
                .is_ok_and(|project| project.trusted()),
            None => false,
        }
    }

    /// Routes a call: `projects.*` to the kernel, `<module>.*` to that module
    /// in the given Project. Every method passes the Project wall and the
    /// access decision first. A caller with a pass that names no Project
    /// calls in its own. See [`Kernel::answer`] for a command's receipt.
    pub async fn call(
        &self,
        caller: impl Into<Caller>,
        method: &str,
        project: Option<ProjectId>,
        command: Option<CommandId>,
        params: Value,
    ) -> Result<Value, Refusal> {
        let answer = self.answer(caller, method, project, command, params);
        answer.await.map(|answer| answer.value)
    }

    /// Routes a call as [`Kernel::call`] does, and answers a module's
    /// command with its place in the log, `at`.
    ///
    /// Every command keeps a receipt, whatever its handler does (ADR 0082,
    /// decision 4):
    ///
    /// - It is written before the handler runs, and keeps the answer once
    ///   it ends, so a resend gets that answer and runs nothing again. A
    ///   resend while the command runs waits, and gets what the run answers.
    /// - It keeps a hash of the params. The same ID from someone else, for
    ///   another method or with other params, is refused as `conflict`.
    /// - It keeps a value or a final refusal (`Code::is_final`). After a
    ///   passing refusal it is forgotten, so a resend runs, unless the
    ///   command's change was written: then it answers `may_have_run`.
    /// - A run cut short, by a crash or by a caller that went away, leaves
    ///   it unanswered. A resend then gets `may_have_run`, kept as any
    ///   answer is, as the handler may have acted outside the store before
    ///   it ended.
    /// - `at` is a seq of the log of the scope the command ran in: the
    ///   last fact it wrote with its change ([`Call::command`]). A view
    ///   current at `at` shows what the command did. One that wrote no
    ///   fact carries none, though it may have changed what it keeps: a
    ///   client has nothing in the log to wait to hear, and a read sent
    ///   after the answer shows what it did (#880). A refusal carries none
    ///   either: what a run wrote before it was refused comes through the
    ///   log alone. A resend gets the same `at`. The router runs a
    ///   session's commands to one scope in the order sent
    ///   ([`api`](crate::api)), so their `at`s go in that order too, but
    ///   for one that runs on ([`Module::runs_on`]) or hung.
    /// - A receipt is kept thirty days past its last write, as its command
    ///   began or was answered, and while its command runs, however long.
    ///   A resend comes within seven days of the first send, so each finds
    ///   its receipt. Past them the same ID runs as a new command. Those
    ///   seven days are a convention of Banda's clients, and the most a
    ///   message waits for this machine ([`Kernel::answer_in`]).
    ///
    /// A `call` keeps no receipt, whatever it changes, so `banda mcp`
    /// never sends one again ([`Tool::kind`](crate::Tool)). The kernel's own
    /// `projects.*` commands are not yet among these: they leave the
    /// kernel with A1 and A2 of the architecture vision.
    pub async fn answer(
        &self,
        caller: impl Into<Caller>,
        method: &str,
        project: Option<ProjectId>,
        command: Option<CommandId>,
        params: Value,
    ) -> Result<Answer, Refusal> {
        self.answer_in(caller, method, project, None, command, None, params)
            .await
    }

    /// Runs `method`, a command the Project `carried.from` of `machine`,
    /// another machine of the Person's network, delivers to `to`, a
    /// Project of this one, by its Agent (ADR 0166, decision 6) or in the
    /// machine's own name (ADR 0182). The way is
    /// [`ModuleProject::deliver`]'s: only a method its module says
    /// arrives so, under a receipt by `command`, so one sent again runs
    /// once, by an Agent's rights with no trust or as the machine, walled
    /// in `to`, and the call says where it came from
    /// ([`Call::delivered_from`], [`Call::delivered_from_machine`]). It
    /// is never the Person's word: the machine's key opened the session.
    ///
    /// [`ModuleProject::deliver`]: crate::ModuleProject::deliver
    /// [`Call::delivered_from`]: crate::Call::delivered_from
    /// [`Call::delivered_from_machine`]: crate::Call::delivered_from_machine
    async fn carried(
        &self,
        brought: Brought,
        method: &str,
        params: Value,
    ) -> Result<Value, Refusal> {
        let Brought {
            machine,
            carried,
            to,
            command,
            not_after,
        } = brought;
        if carried.from == to {
            return Err(Refusal::invalid("That is the Project it comes from."));
        }
        let from = (machine, carried);
        let (arrival, rest) =
            (self.carried_arrival(from, to, method, &params, Some(command))).await?;
        // One past its time is refused before it runs; brought again
        // after it ran, it gets its answer all the same (ADR 0105).
        arrival.run(rest, params, in_time(not_after)).await
    }

    /// Answers `method`, a call the Project `carried.from` of `machine`
    /// makes of every open Project of this machine, as one of
    /// this machine reads them (ADR 0166, decision 4; [`ModuleProject::read_everywhere`]):
    /// by the way of [`Kernel::carried`], under no receipt. One that
    /// refuses, does not answer in time or is not open gives null; one
    /// handed on, none. A name no module has is no method.
    ///
    /// [`ModuleProject::read_everywhere`]: crate::ModuleProject::read_everywhere
    async fn carried_read(
        &self,
        machine: DeviceId,
        carried: Carried,
        method: &str,
        params: Value,
    ) -> Result<Vec<Value>, Refusal> {
        self.method(method)?;
        let read = |to| {
            let params = params.clone();
            async move {
                let from = (machine, carried);
                let (arrival, rest) =
                    (self.carried_arrival(from, to, method, &params, None)).await?;
                arrival.read(rest, params).await
            }
        };
        let peers = self.machine.as_ref().and_then(|own| own.peers.as_deref());
        // Not the Project it says it comes from, as a command is not.
        let except = Some(carried.from);
        let (answers, _) = crate::project::read_here(&self.projects, peers, except, read).await;
        Ok(answers)
    }

    /// Answers `method`, a call the Project `carried.from` of `machine`
    /// asks of `to` alone by its Agent ([`ModuleProject::ask`]): by the
    /// way of [`Kernel::carried`], under no receipt. A machine's own word
    /// asks nothing so.
    ///
    /// [`ModuleProject::ask`]: crate::ModuleProject::ask
    async fn carried_ask(
        &self,
        machine: DeviceId,
        carried: Carried,
        to: ProjectId,
        method: &str,
        params: Value,
    ) -> Result<Value, Refusal> {
        if carried.author.is_none() {
            return Err(Refusal::forbidden(
                "Only an Agent's call is asked of another Project.",
            ));
        }
        if carried.from == to {
            return Err(Refusal::invalid("That is the Project it comes from."));
        }
        let from = (machine, carried);
        let (arrival, rest) = (self.carried_arrival(from, to, method, &params, None)).await?;
        // The Project first, as `carried_arrival` reaches it: a machine
        // that has none says so, whatever the method.
        let (module, _, _) = self.method(method)?;
        crate::peers::reads_only(&*module, rest)?;
        arrival.read(rest, params).await
    }

    /// The way of `method`, which the Project `carried.from` of `machine`
    /// brings to `to`, as [`ModuleProject::deliver`]'s, with a command's
    /// ID or none. The Project first: a machine that has none says so,
    /// whatever the method, and the sender asks the next. Held without
    /// waiting, as between two Projects of one machine: the sender holds
    /// its own while it waits for this, and two that deliver to each
    /// other while both change would each wait for the other. The module
    /// by its name now, as any call: one named by an id it had before is
    /// the same method, and a name no module has is no method.
    ///
    /// [`ModuleProject::deliver`]: crate::ModuleProject::deliver
    async fn carried_arrival<'m>(
        &self,
        (machine, carried): (DeviceId, Carried),
        to: ProjectId,
        method: &'m str,
        params: &Value,
        command: Option<CommandId>,
    ) -> Result<(crate::project::Arrival, &'m str), Refusal> {
        let reached = crate::kernel::reach(&self.projects, to, false).await?;
        let (module, rest, _) = self.method(method)?;
        // A machine's own word to a module of the machine runs in this
        // machine's scope, once the Project it names is here (ADR 0182).
        let reached = match (&self.machine, module.scope(), carried.author) {
            (Some(machine), crate::Scope::Machine, None) => {
                crate::kernel::held(machine.clone(), false).await?
            }
            _ => reached,
        };
        let coming = Coming {
            from: carried.from,
            machine: Some(machine),
            // A machine of the network brings it, which is not capped.
            at_most_member: false,
            module: module.name(),
            method: rest,
            author: carried.said_by(machine),
            params,
            command,
        };
        Ok((arrive(self.projects.clone(), reached, coming)?, rest))
    }

    /// Answers as [`Kernel::answer`] does a call that may name a Copy of
    /// its Project, `copy`, by its name (ADR 0145, decision 7): its module
    /// sees the Copy's folder as the Project's. Refused when the Project
    /// has no Copy of that name.
    ///
    /// A command may run only until `not_after`, in ms since the epoch by
    /// this machine's clock, as one that waited for this machine is sent
    /// (ADR 0105). Its receipt is looked up first, so a resend of one that
    /// ran gets its answer however late. One not run yet is refused
    /// `expired` past that time, before its module sees it, and that is
    /// its answer, so a resend gets it too. The kernel's own commands keep
    /// no receipt, and go by none.
    ///
    /// A call that says it is carried ([`Caller::carried`]) goes by
    /// [`Kernel::carried`] alone.
    #[expect(
        clippy::too_many_arguments,
        reason = "a call's parts, as the frame carries them"
    )]
    pub async fn answer_in(
        &self,
        caller: impl Into<Caller>,
        method: &str,
        project: Option<ProjectId>,
        copy: Option<&str>,
        command: Option<CommandId>,
        not_after: Option<i64>,
        params: Value,
    ) -> Result<Answer, Refusal> {
        let caller = caller.into();
        // An Agent stands as whoever wrote to its subject until now
        // (#3374), read before each of its calls is decided.
        self.learn(&caller).await?;
        // All the call writes says where it came from (ADR 0190). Its
        // answer is boxed, so a call's future stays small on Windows'
        // stack.
        let source = self.source_of(&caller, command);
        let answered = self.answer_as(caller, method, project, copy, command, not_after, params);
        events::within(source, Box::pin(answered)).await
    }

    /// What a call writes comes from: who it acts for, and through what.
    fn source_of(&self, caller: &Caller, command: Option<CommandId>) -> Source {
        let member = self.members.member_of(&caller.participant);
        let brought = caller.guest.is_some() || caller.carried.is_some();
        Source {
            by: By::Call,
            member,
            device: caller.device,
            session: crate::window::SESSION.try_with(|session| *session).ok(),
            subject: caller.subject,
            machine: caller.device.filter(|_| brought),
            command,
        }
    }

    /// [`Kernel::answer_in`], once what the call writes knows where it
    /// came from.
    #[expect(
        clippy::too_many_arguments,
        reason = "a call's parts, as the frame carries them"
    )]
    async fn answer_as(
        &self,
        caller: Caller,
        method: &str,
        project: Option<ProjectId>,
        copy: Option<&str>,
        command: Option<CommandId>,
        not_after: Option<i64>,
        params: Value,
    ) -> Result<Answer, Refusal> {
        let plain = |value| Answer { value, at: None };
        let Caller {
            participant,
            only,
            subject,
            runs,
            device,
            copy: own_copy,
            guest: of,
            carried,
            strict,
        } = caller;
        let (guest, network) = (of.is_some(), of == Some(GuestFor::Network));
        if let Some(carried) = carried {
            // Only a machine of the Person's network brings one, and the
            // machine it is from is the one whose key opened the session.
            let machine = device.filter(|_| network).ok_or_else(|| {
                Refusal::forbidden(
                    "Only a machine of the Person's network brings a command of its Projects.",
                )
            })?;
            if copy.is_some() {
                return Err(Refusal::invalid(
                    "A command a Project delivers names no Copy: it acts in no folder.",
                ));
            }
            // With no Project, a read of every Project of this machine.
            let Some(to) = project else {
                if command.is_some() {
                    return Err(Refusal::invalid(
                        "A command a Project delivers names the Project it is for.",
                    ));
                }
                let read = self.carried_read(machine, carried, method, params).await?;
                return Ok(plain(Value::Array(read)));
            };
            // With no command, an Agent's read of that one Project.
            let Some(command) = command else {
                let read = self.carried_ask(machine, carried, to, method, params);
                return read.await.map(plain);
            };
            let brought = Brought {
                machine,
                carried,
                to,
                command,
                not_after,
            };
            return self.carried(brought, method, params).await.map(plain);
        }
        if let Some(own) = method.strip_prefix("window.")
            && let Some(right) = Window::method_right(own)
        {
            no_copy(method, copy)?;
            guest_only(guest, false, method)?;
            self.members.allows(&participant, right, false)?;
            return self.window.call(participant, own, params).await.map(plain);
        }
        if let Some(name) = method.strip_prefix("members.")
            && let Some(right) = Members::method_right(name)
        {
            no_copy(method, copy)?;
            guest_only(guest, false, method)?;
            if participant.agent().is_some() && right != Right::Read {
                return Err(Refusal::forbidden(
                    "Only a Person changes who is a member of this machine.",
                ));
            }
            self.members.allows(&participant, right, false)?;
            let own = Own {
                participant,
                method,
                only,
                command,
                strict,
                guest,
            };
            let machine = self.machine.as_deref();
            let ask = crate::members::Asked { own, machine };
            return self.members.call(ask, name, params).await.map(plain);
        }
        if let Some(own) = own_method(method)
            && let Some(right) = Self::method_right(own)
        {
            no_copy(method, copy)?;
            // Only a machine expected for a Project's move reaches its
            // methods: one that brings a Task, or what a Project of the
            // network delivers, moves none here (#3596).
            let guests = Self::method_guests(own);
            match of {
                Some(GuestFor::Module) if guests => {
                    return Err(Refusal::forbidden(format!(
                        "This machine expects the one that calls {method} for another move than the Project's: expect it again with network.expect's moves: true."
                    )));
                }
                _ => guest_only(guest, guests && of == Some(GuestFor::Project), method)?,
            }
            access::within(only, project.or(only))?;
            let trusted = self.trusts(only).await;
            self.members.allows(&participant, right, trusted)?;
            let ask = Own {
                participant,
                method,
                only,
                command,
                strict,
                guest,
            };
            // Boxed: inline, the kernel's own methods grew every call's
            // future past the stack of Windows' threads (#3302).
            return Box::pin(self.own_call(ask, own, params)).await.map(plain);
        }
        let (module, rest, right) = self.method(method)?;
        let method = &*named(&*module, method, rest);
        guest_only(guest, module.guests_reach(rest), method)?;
        if guest && project.is_some_and(|named| Some(named) != only) {
            return Err(Refusal::forbidden(
                "A machine that brings a Task works only in the Project it was expected in.",
            ));
        }
        let (project, wall) = (self.place(&*module, method, rest, project, only, guest)).await?;
        let _moving = project.moving.read().await;
        let trusts = self.trusts(only).await;
        let (module, right) = served(
            &project,
            &participant,
            &*module,
            method,
            rest,
            right,
            trusts,
        )?;
        // As the Project runs it now, which may be another module.
        guest_only(guest, module.guests_reach(rest), method)?;
        // A machine expected for one move stands as the Person who
        // expected it, and never above a member: a machine of the
        // Person's network, come to share its log, stands as the
        // machine's owner (ADR 0164, decision 6).
        let at_most_member = guest && !network;
        crate::access::at_most_member(at_most_member, right, method)?;
        let kind = module
            .kind(rest)
            .ok_or_else(|| crate::methods::none(method))?;
        let scope =
            seen(&project, &*module, copy, own_copy.as_deref())?.at_most_member(at_most_member);
        let trusted = trusted_for(&*module, right, trusts);
        if kind != Kind::Command {
            project.members().allows(&participant, right, trusted)?;
            let call = Call::new(
                participant,
                scope,
                method.to_owned(),
                None,
                wall,
                subject,
                runs,
            )
            .on(device)
            .strictly(strict)
            .working_in(self.works_in(&project, wall.as_ref(), copy, own_copy).await);
            let call = call.reaching(self.projects.clone());
            return module.call(call, rest, params).await.map(plain);
        }
        let command = command.ok_or_else(|| needs_command_id(method))?;
        let receipt = scope.receipt(command, method, participant, &params);
        // One past its time, or not allowed, is refused before it runs.
        let allowed = in_time(not_after)
            .and_then(|()| project.members().allows(&participant, right, trusted));
        let store = project.store();
        let run = || async {
            let call = Call::new(
                participant,
                scope,
                method.to_owned(),
                Some(receipt.clone()),
                wall,
                subject,
                runs,
            )
            .on(device)
            .strictly(strict)
            .working_in(self.works_in(&project, wall.as_ref(), copy, own_copy).await);
            let call = call.reaching(self.projects.clone());
            module.call(call, rest, params).await
        };
        store.run_command(receipt.clone(), allowed, run).await
    }

    /// Whether this machine has the Project `id`. While the list of
    /// Projects changes, a Project goes unchecked.
    fn known(&self, id: ProjectId) -> bool {
        (self.projects.try_read()).map_or(true, |all| all.contains_key(&id))
    }

    /// The queue the router keeps a call from one session in, so the
    /// session's commands to one scope commit in the order sent (ADR 0082,
    /// decision 4): a command's scope, this machine's or a Project's. The
    /// kernel's own `projects.*` are this machine's. A module's calls that
    /// run in the order sent ([`Module::in_order`]) have a queue of their
    /// own for each thing they act on, so keys typed into a terminal wait
    /// for no command, nor for another terminal's keys.
    /// `None` for any other call or a stream, which runs as it
    /// arrives, as does a command that runs on ([`Module::runs_on`]).
    /// `None` too for what will be refused: a method there is not, or a
    /// Project there is not or outside the caller's pass, so a client
    /// makes no queue, which lasts as long as its connection, for a
    /// Project of its choosing.
    pub(crate) fn queue(
        &self,
        caller: &Caller,
        method: &str,
        project: Option<ProjectId>,
        params: &Value,
    ) -> Option<Queue> {
        // What a machine of the network brings for the Project it names,
        // a command or an Agent's call, which its own pass does not: in
        // that Project's order.
        if caller.carried.is_some() {
            let known = |id: &ProjectId| self.known(*id);
            let network = |_: &ProjectId| caller.guest == Some(GuestFor::Network);
            return (project.filter(network).filter(known)).map(Queue::Project);
        }
        if let Some(own) = own_method(method)
            && let Some(kind) = Self::method_kind(own)
        {
            return (kind == Kind::Command && !Self::own_runs_on(own)).then_some(Queue::Machine);
        }
        let (module, rest, _) = self.method(method).ok()?;
        // What a call keeps its order by; none for a command.
        let by = match module.kind(rest)? {
            Kind::Command if !module.runs_on(rest) => None,
            Kind::Call | Kind::View => Some(module.in_order(rest, params)?),
            _ => return None,
        };
        let scope = if module.scope() == Scope::Machine {
            None
        } else {
            let id = project.or(caller.only)?;
            let known = self.known(id);
            let within = caller.only.is_none_or(|only| only == id);
            if !(known && within) {
                return None;
            }
            Some(id)
        };
        Some(match by {
            Some(thing) => Queue::InOrder(module.name(), scope, thing),
            None => scope.map_or(Queue::Machine, Queue::Project),
        })
    }

    /// Opens a module's stream in a Project, or this machine's for a module
    /// of the machine, which names none, once the access decision allows
    /// it. `window.requests`, `machine.named` and `machine.power` name none
    /// either.
    pub async fn stream(
        &self,
        caller: impl Into<Caller>,
        method: &str,
        project: Option<ProjectId>,
        params: Value,
    ) -> Result<Stream, Refusal> {
        let heard = self.stream_in(caller.into(), method, project, None, params);
        Ok(heard.await?.0)
    }

    /// A stream as [`Kernel::stream`] opens one, in a Copy of its Project
    /// when it names one ([`Kernel::answer_in`]), and the right its caller
    /// hears it by, for a session to end it as that right is lost.
    pub(crate) async fn stream_in(
        &self,
        caller: Caller,
        method: &str,
        project: Option<ProjectId>,
        copy: Option<&str>,
        params: Value,
    ) -> Result<(Stream, Held), Refusal> {
        // As a call is (#3374): a stream is decided by the standing read now.
        self.learn(&caller).await?;
        let Caller {
            participant,
            only,
            subject,
            runs,
            device,
            copy: own_copy,
            guest,
            strict,
            ..
        } = caller;
        guest_only(guest.is_some(), false, method)?;
        if let Some(own) = method.strip_prefix("window.")
            && let Some(right) = Window::method_right(own)
        {
            let held = self.members.hold(&participant, right, false)?;
            let asks = self.window.stream(participant, own, params).await?;
            return Ok((asks, held));
        }
        if let Some(says) = self.says(method) {
            let held = self.members.hold(&participant, Right::Read, false)?;
            return Ok((says, held));
        }
        let (module, rest, right) = self.method(method)?;
        let method = &*named(&*module, method, rest);
        let (project, wall) = (self.place(&*module, method, rest, project, only, false)).await?;
        let trusts = self.trusts(only).await;
        let (module, right) = served(
            &project,
            &participant,
            &*module,
            method,
            rest,
            right,
            trusts,
        )?;
        let trusted = trusted_for(&*module, right, trusts);
        let held = self.members.hold(&participant, right, trusted)?;
        let call = Call::new(
            participant,
            seen(&project, &*module, copy, own_copy.as_deref())?,
            method.to_owned(),
            None,
            wall,
            subject,
            runs,
        )
        .on(device)
        .strictly(strict)
        .working_in(self.works_in(&project, wall.as_ref(), copy, own_copy).await);
        Ok((module.stream(call, rest, params).await?, held))
    }

    /// What the kernel itself says of this machine on `method`, to all who
    /// read here.
    fn says(&self, method: &str) -> Option<Stream> {
        let listed = |runs: &Arc<crate::kernel::Runs>| serde_json::to_value(&*runs.apps).ok();
        match method {
            NAMED => self.named.clone().map(crate::module::watching),
            APPS => Some(crate::module::watching_as(self.runs.subscribe(), listed)),
            POWER => self.power.as_ref().map(|power| power()),
            _ => None,
        }
    }

    /// The module of `method`, by its name, an id it had before or a name
    /// one of its methods had in another's table (ADR 0085, decision 12),
    /// the method without its prefix, and the right it needs.
    fn method<'a>(&self, method: &'a str) -> Result<(Arc<dyn Module>, &'a str, Right), Refusal> {
        let runs = self.runs();
        let named = method.split_once('.').and_then(|(prefix, rest)| {
            let module =
                (runs.modules.iter()).find(|m| m.name() == prefix || m.was().contains(&prefix))?;
            Some((module, rest, module.right(rest)?))
        });
        // Else a name a method had in another's table: only one its module
        // serves now.
        let moved = || {
            (runs.modules.iter()).find_map(|m| {
                let rest = (m.was_methods().iter()).find_map(|was| method.strip_prefix(was))?;
                Some((m, rest, m.right(rest)?))
            })
        };
        let (module, rest, right) = named
            .or_else(moved)
            .ok_or_else(|| crate::methods::none(method))?;
        Ok((module.clone(), rest, right))
    }

    /// The Project `caller` follows, once the Project wall and the access
    /// decision allow it.
    pub async fn follow(
        &self,
        caller: impl Into<Caller>,
        project: ProjectId,
    ) -> Result<Arc<Project>, Refusal> {
        Ok(self.follow_held(caller.into(), project).await?.0)
    }

    /// The Project [`Kernel::follow`] answers, and the right its caller
    /// follows it by, as [`Kernel::stream_in`] answers a stream's.
    pub(crate) async fn follow_held(
        &self,
        caller: Caller,
        project: ProjectId,
    ) -> Result<(Arc<Project>, Held), Refusal> {
        let Caller {
            participant,
            only,
            guest,
            ..
        } = caller;
        guest_only(guest.is_some(), false, "A Project's log")?;
        let project = match &self.machine {
            Some(machine) if machine.id() == project => {
                // Its log holds every Project's Panes: no pass follows it.
                if only.is_some() {
                    return Err(outside_machine());
                }
                machine.clone()
            }
            _ => {
                access::within(only, Some(project))?;
                self.project(project).await?
            }
        };
        // Reading needs no trust.
        let held = self.members.hold(&participant, Right::Read, false)?;
        Ok((project, held))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_kernels_own_methods_and_the_windows_take_no_copy() {
        assert!(takes_copy("an_app.reads"));
        assert!(takes_copy("an_app.opens_pane"));
        assert!(!takes_copy("projects.list"));
        assert!(!takes_copy("spaces.list"));
        assert!(!takes_copy("window.panes"));
        assert!(no_copy("projects.list", None).is_ok());
        assert!(no_copy("an_app.reads", Some("quiet-3f2a")).is_ok());
        let refused = no_copy("window.panes", Some("quiet-3f2a")).unwrap_err();
        assert_eq!(refused.code, crate::Code::Invalid);
    }
}
