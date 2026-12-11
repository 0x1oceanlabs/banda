//! The one place that decides whether a Participant may do something
//! (ADR 0001, decision 8). Every method names the [`Right`] it needs: the
//! kernel's own in one exhaustive `match`, a module's through
//! [`Module::right`](crate::Module::right) (ADR 0002, decision 9). The
//! kernel asks here before it runs any of them.

use crate::{AgentId, DeviceId, Participant, PersonId, ProjectId, Refusal};
use std::collections::BTreeMap;
use std::sync::RwLock;
use uuid::Uuid;

/// What a method needs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize, ts_rs::TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum Right {
    /// See the Project's work.
    Read,
    /// Change the Project's work: send, answer, edit.
    Write,
    /// Change the Project itself: its Agents, its settings, who is in it.
    /// An Agent has it where its Person trusts its Project (ADR 0162).
    Manage,
    /// Decide what an Agent asked a Person to decide. An Agent never
    /// answers in a Person's place (ADR 0002, decision 9).
    Decide,
    /// Run programs as the Person, as a terminal does, or hold the
    /// window's road (ADR 0029). An Agent runs them through its Harness,
    /// under its Thread's mode.
    Run,
    /// Say whether a Project is trusted: what widens its Agents' rights is
    /// the Person's gesture alone (ADR 0162, decision 3).
    Trust,
    /// Administer the machine itself: who is let in and as what, its
    /// devices and invitations, its Harnesses' accounts and keys, its own
    /// files, its updates (ADR 0179, decisions 4 and 14). An admin's
    /// alone, and their Agents' where they trust its Project (Roma,
    /// 2026-12-09).
    Administer,
}

/// A Person's role on this machine (ADR 0179, decision 3).
#[derive(
    Clone,
    Copy,
    Debug,
    PartialEq,
    Eq,
    serde::Serialize,
    serde::Deserialize,
    ts_rs::TS,
    schemars::JsonSchema,
)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum Role {
    /// Every right, and the machine itself.
    Admin,
    /// Every right of a Project's: its work, and the Project itself.
    Member,
    /// Reads, and changes nothing.
    Viewer,
}

impl Right {
    /// Every right, in the order a caller is told them (#2869). A right
    /// added is added here too, as the match in [`Right::every`] says.
    pub const EVERY: [Right; 7] = {
        use Right::*;
        [Read, Write, Manage, Decide, Run, Trust, Administer]
    };

    /// Holds [`Right::EVERY`] whole: a right it lacks fails to compile here.
    #[allow(dead_code)]
    const fn every(self) {
        match self {
            Right::Read
            | Right::Write
            | Right::Manage
            | Right::Decide
            | Right::Run
            | Right::Trust
            | Right::Administer => {}
        }
    }
}

/// Where a caller stands, all [`decide`] reads: the role of a Person on
/// this machine, or none, and whether the Project is trusted, which lets
/// its Agents manage it (ADR 0162).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Standing {
    role: Option<Role>,
    trusted: bool,
}

/// An admin may do everything, a member all but administer the machine,
/// a viewer only read; a Person with no role on this machine, nothing. An
/// Agent never has more than its Person (ADR 0179, decision 10): it reads
/// and writes the Project's work, manages it where its Person trusts the
/// Project (ADR 0162), and administers the machine there if its Person is
/// an admin (Roma, 2026-12-09); it never decides for a Person, nor says
/// what is trusted, nor runs programs as them.
fn decide(participant: &Participant, right: Right, standing: Standing) -> Result<(), Refusal> {
    let Some(role) = standing.role else {
        return Err(Refusal::forbidden(
            "Only a member of this machine may do this.",
        ));
    };
    let agent = matches!(participant, Participant::Agent(_));
    match (role, right) {
        (Role::Viewer, Right::Read) => Ok(()),
        (Role::Viewer, _) => Err(Refusal::forbidden(
            "A viewer of this machine reads, and changes nothing.",
        )),
        (Role::Member, Right::Administer) => Err(only_an_admin()),
        (Role::Admin, Right::Administer) if agent && !standing.trusted => {
            Err(Refusal::forbidden(format!(
                "{} in a Project its Person trusts.",
                ONLY_AN_ADMIN.trim_end_matches('.')
            )))
        }
        (_, _) if !agent => Ok(()),
        (_, Right::Read | Right::Write | Right::Administer) => Ok(()),
        (_, Right::Manage) if standing.trusted => Ok(()),
        (_, Right::Manage) => Err(Refusal::forbidden(
            "An Agent changes this only where its Person trusts its Project.",
        )),
        (_, Right::Trust) => Err(Refusal::forbidden(
            "Only a Person says whether a Project is trusted.",
        )),
        (_, Right::Decide) => Err(Refusal::forbidden(
            "Only a Person decides what an Agent asked.",
        )),
        (_, Right::Run) => Err(Refusal::forbidden(
            "An Agent runs programs through its Harness, not as the Person.",
        )),
    }
}

/// What a machine is told of anything its word may not run.
fn only_marked_for_a_machine() -> Refusal {
    Refusal::forbidden("A machine's word runs only a method marked as coming from a machine.")
}

/// What a machine's own word to a Project of its own machine is told.
pub(crate) fn only_to_another_machine() -> Refusal {
    Refusal::invalid("A machine's own word goes only to another machine.")
}

/// Whether `author`'s word, carried from elsewhere to `name`, which
/// is `marked` so, is a machine's own: that runs only a method marked for
/// it, and the mark is its whole right; an Agent's runs only what
/// arrives from a Project, by its rights there (ADR 0182, decisions 2
/// and 3).
pub(crate) fn arrives(
    marked: crate::Arrives,
    author: &Participant,
    name: &str,
) -> Result<bool, Refusal> {
    use crate::Arrives::{FromMachines, FromProjects};
    match (marked, author) {
        (FromMachines, Participant::Machine(_)) => Ok(true),
        (_, Participant::Machine(_)) => Err(only_marked_for_a_machine()),
        (FromProjects, _) => Ok(false),
        _ => Err(Refusal::forbidden(format!(
            "{name} takes nothing from another Project."
        ))),
    }
}

/// What a member, and an Agent of theirs, is told of the machine's own.
const ONLY_AN_ADMIN: &str = "Only an admin of this machine changes this.";

/// A caller that stands as a member at most, as a machine expected for
/// one move does (ADR 0125, decision 4), is refused what needs
/// `Administer`, at the method's right and at [`Call::allowed`] alike.
///
/// [`Call::allowed`]: crate::Call::allowed
pub(crate) fn at_most_member(capped: bool, right: Right, method: &str) -> Result<(), Refusal> {
    match capped && right == Right::Administer {
        true => Err(Refusal::forbidden(format!(
            "A machine that brings a Task stands as a member at most: {method} is an admin's."
        ))),
        false => Ok(()),
    }
}

fn only_an_admin() -> Refusal {
    Refusal::forbidden(ONLY_AN_ADMIN)
}

/// The Persons of this machine and their roles (ADR 0179, decision 1),
/// and the kernel's one way to ask whether someone may do something: it
/// finds where the caller stands and asks [`decide`]. The kernel keeps
/// them as its facts in the machine's log (`members.rs`); until it has
/// read them, as on a kernel with no log of the machine's, the owner is
/// the one member, an admin.
#[derive(Debug)]
pub struct Members {
    owner: PersonId,
    /// The members as they are now, and as they change: the door tells
    /// the devices it keeps who was taken out ([`Members::changes`]).
    roles: tokio::sync::watch::Sender<BTreeMap<PersonId, Role>>,
    /// The Person each Agent acts for, as the module that started its Task
    /// said it when its pass first came (ADR 0179, decision 21). Who
    /// started a Task never changes, so this never goes stale: a Person
    /// removed loses their role, and their Agents with it. It keeps one
    /// entry for each Agent that said hello in this run of the engine, a
    /// few bytes each, and forgets them as the engine restarts.
    acting: RwLock<BTreeMap<AgentId, PersonId>>,
    /// The table of names (ADR 0179, decision 8): each other name a
    /// Person had, and the Person it names here. Only the owner has one:
    /// the Person of the network this machine joined, as the log it keeps
    /// itself says it ([`Members::also_named`]), so what was recorded
    /// under the ID this machine minted stays theirs and nothing is
    /// rewritten (decision 19).
    names: RwLock<BTreeMap<PersonId, PersonId>>,
    /// What each member's facts say of them beside their role: their
    /// name, who brought them and since when (`members.rs`).
    about: RwLock<BTreeMap<PersonId, crate::members::About>>,
    /// Held while the members change, one change at a time.
    pub(crate) changing: tokio::sync::Mutex<()>,
}

impl Members {
    /// A machine whose one member is its owner, an admin.
    pub fn of(owner: PersonId) -> Members {
        let (roles, _) = tokio::sync::watch::channel(BTreeMap::from([(owner, Role::Admin)]));
        Members {
            owner,
            roles,
            acting: RwLock::default(),
            names: RwLock::default(),
            about: RwLock::default(),
            changing: Default::default(),
        }
    }

    /// The Person whose engine this is, who made its Projects (ADR 0179,
    /// decision 19). Who may do what is asked of [`Members::allows`].
    pub fn owner(&self) -> PersonId {
        self.owner
    }

    /// Whether `participant` may do what `right` names, in a Project that
    /// is `trusted` or not. An Agent stands as the Person who started its
    /// Task ([`Members::acts_for`]). One whose Person is not known, as a
    /// Harness process's shells, whose pass names no Task, stands as the
    /// owner while the owner is the machine's one member, and as a member
    /// once it has more: never above the least a member of theirs could
    /// be (#2813).
    /// What `participant`, a Person, may do on this machine, each right
    /// as [`Members::allows`] decides it: what the window offers them and
    /// no more (#2869). Nothing for an Agent, whose rights hang on its
    /// Project's trust too (ADR 0162).
    pub fn may(&self, participant: &Participant) -> Vec<Right> {
        match participant {
            Participant::Person(_) => (Right::EVERY.into_iter())
                .filter(|right| self.allows(participant, *right, false).is_ok())
                .collect(),
            _ => Vec::new(),
        }
    }

    pub fn allows(
        &self,
        participant: &Participant,
        right: Right,
        trusted: bool,
    ) -> Result<(), Refusal> {
        // One whose Person is not known stands as a member at most: an
        // Agent's (#2813), never a machine's, which has no role (ADR 0182).
        let role = match (self.stands_as(participant), participant) {
            (Some(person), _) => self.role_of(person),
            (None, Participant::Agent(_)) => Some(Role::Member),
            (None, _) => None,
        };
        decide(participant, right, Standing { role, trusted })
    }

    /// The Person whose own `participant` acts on, to do what `right`
    /// names (ADR 0181, decision 5): [`Members::own`], where an Agent may
    /// do it in a Project that is `trusted` or not (to change it,
    /// `Manage`, where its Person trusts its Project; ADR 0162).
    pub fn own_to(
        &self,
        participant: &Participant,
        right: Right,
        trusted: bool,
    ) -> Result<PersonId, Refusal> {
        // An Agent, by its Person's role, as `allows` decides it.
        if participant.agent().is_some() {
            self.allows(participant, right, trusted)?;
        }
        self.own(participant)
    }

    /// The Person whose own `participant` acts on, as a Person's Quiet
    /// (ADR 0181, decision 5): whom they stand as ([`Members::stands_as`]).
    /// Refused an Agent whose Person is not known once the machine has
    /// more than one member (#2813).
    pub fn own(&self, participant: &Participant) -> Result<PersonId, Refusal> {
        if let Participant::Machine(_) = participant {
            return Err(only_marked_for_a_machine());
        }
        self.stands_as(participant).ok_or_else(|| {
            Refusal::forbidden(
                "This Agent's Person is not known, and this machine has more than one member.",
            )
        })
    }

    /// Whom `participant` stands as: a Person by the name this machine
    /// knows them by, an Agent as the Person who started its Task. One
    /// whose Person is not known, as a Harness process's shells, whose
    /// pass names no Task, stands as the owner while the owner is the
    /// machine's one member, and as no one once it has more (#2813).
    fn stands_as(&self, participant: &Participant) -> Option<PersonId> {
        match participant {
            Participant::Person(person) => Some(self.named(*person)),
            Participant::Agent(agent) => match self.acting_for(*agent) {
                Some(person) => Some(self.named(person)),
                None if self.read().len() > 1 => None,
                None => Some(self.owner),
            },
            Participant::Machine(_) => None,
        }
    }

    /// The Person `agent` acts for, once known.
    fn acting_for(&self, agent: AgentId) -> Option<PersonId> {
        (self.acting.read())
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .get(&agent)
            .copied()
    }

    /// Says that `agent` acts for `person`, who started its Task.
    pub(crate) fn acts_for(&self, agent: AgentId, person: PersonId) {
        (self.acting.write())
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .insert(agent, person);
    }

    /// Whether the Person `agent` acts for is known.
    pub(crate) fn knows(&self, agent: AgentId) -> bool {
        self.acting_for(agent).is_some()
    }

    /// The member a machine whose log says none has: its owner, an admin
    /// (ADR 0179, decision 19).
    pub(crate) fn first(&self) -> (PersonId, Role) {
        (self.owner, Role::Admin)
    }

    /// Whether `person`, by any name of theirs, is this machine's owner:
    /// the one place a Person is compared with the owner.
    pub(crate) fn is_owner(&self, person: PersonId) -> bool {
        self.named(person) == self.owner
    }

    /// Whether `person` is a member of this machine.
    pub(crate) fn has(&self, person: PersonId) -> bool {
        self.role_of(person).is_some()
    }

    /// The role of `person` on this machine, or none, by the Person
    /// their name names ([`Members::named`]).
    fn role_of(&self, person: PersonId) -> Option<Role> {
        self.read().get(&self.named(person)).copied()
    }

    /// The Person `person` names on this machine: a member's own ID is
    /// theirs; another name is read through the table of names (ADR 0179,
    /// decision 8), and one it lacks names itself. The one place that
    /// says who a name is.
    pub fn named(&self, person: PersonId) -> PersonId {
        if self.read().contains_key(&person) {
            return person;
        }
        let names = self.names.read();
        let names = names.unwrap_or_else(|poisoned| poisoned.into_inner());
        names.get(&person).copied().unwrap_or(person)
    }

    /// Every name that names a member: their own IDs, and the names the
    /// table points to them by.
    pub(crate) fn every_name(&self) -> std::collections::BTreeSet<PersonId> {
        let roles = self.read();
        let names = self.names.read();
        let names = names.unwrap_or_else(|poisoned| poisoned.into_inner());
        let named =
            (names.iter()).filter(|(name, to)| !roles.contains_key(name) && roles.contains_key(to));
        (roles.keys().copied())
            .chain(named.map(|(name, _)| *name))
            .collect()
    }

    /// Takes `network`, the Person of the network this machine is in, as
    /// the log it keeps itself says it, as the owner's second name (ADR
    /// 0179, decisions 8 and 19); none, for a machine in no network,
    /// leaves the owner theirs alone. Only the door's port says it: no
    /// name a caller gives becomes one.
    pub(crate) fn also_named(&self, network: Option<PersonId>) {
        let names = network
            .filter(|network| *network != self.owner)
            .map(|network| (network, self.owner));
        *(self.names.write()).unwrap_or_else(|poisoned| poisoned.into_inner()) =
            names.into_iter().collect();
        // Who hears the members hears their names anew.
        self.roles.send_modify(|_| ());
    }

    /// Every member, with their role.
    pub(crate) fn every(&self) -> Vec<(PersonId, Role)> {
        self.read()
            .iter()
            .map(|(person, role)| (*person, *role))
            .collect()
    }

    /// What the facts say of the member `person` beside their role.
    pub(crate) fn about_of(&self, person: PersonId) -> Option<crate::members::About> {
        (self.about.read())
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .get(&person)
            .cloned()
    }

    /// Changes what the facts say of the members beside their roles, in
    /// place.
    pub(crate) fn change_about(
        &self,
        change: impl FnOnce(&mut BTreeMap<PersonId, crate::members::About>),
    ) {
        change(&mut (self.about.write()).unwrap_or_else(|poisoned| poisoned.into_inner()));
    }

    /// Takes the members as the machine's log says them, whole.
    pub(crate) fn read_as(&self, roles: BTreeMap<PersonId, Role>) {
        self.roles.send_replace(roles);
    }

    /// The members now, and each time they change.
    pub(crate) fn changes(&self) -> tokio::sync::watch::Receiver<BTreeMap<PersonId, Role>> {
        self.roles.subscribe()
    }

    fn read(&self) -> tokio::sync::watch::Ref<'_, BTreeMap<PersonId, Role>> {
        self.roles.borrow()
    }
}

/// What a call says when it is a command a Project of the calling machine
/// delivers to a Project of this one (ADR 0166, decision 6): the Project
/// it comes from and the Agent that wrote it, or none when the machine
/// says it in its own name (ADR 0182, decision 1). The machine is not
/// said: it is the one whose key opened the session.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct Carried {
    pub from: ProjectId,
    /// Left out of a machine's own word, so an engine that knows none
    /// refuses it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub author: Option<AgentId>,
}

impl Carried {
    /// Who says it here: its Agent, or `machine`, whose key opened the
    /// session, in its own name.
    pub(crate) fn said_by(&self, machine: DeviceId) -> Participant {
        self.author
            .map_or(Participant::Machine(machine), Participant::Agent)
    }
}

/// Who calls: a Participant, the one Project a pass keeps them in, and the
/// Thread whose session the pass was made for (ADR 0083, decision 2). The
/// owner's secret keeps them in none and names none. The Thread is the
/// pass's, as the engine made it: nothing the caller sends names it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Caller {
    pub participant: Participant,
    pub only: Option<ProjectId>,
    pub thread: Option<Uuid>,
    /// What runs the process or the session that holds the pass, as the
    /// module that asked for it named it: an Agent's Harness entry.
    pub runs: Option<String>,
    /// The device whose key opened the session, at the door (ADR 0124):
    /// the machine keeps its record, so what it does names where the
    /// Person sat. None for a program on this machine, which comes by the
    /// API with the owner's secret or a pass.
    pub device: Option<DeviceId>,
    /// The Copy of its Project's folder its pass names, by its name (ADR
    /// 0145, decision 7): where its Thread works, so a call of its that
    /// names none acts there. None for the owner and for a pass of a
    /// session that works in the Project's folder.
    pub copy: Option<String>,
    /// The session is a guest's (ADR 0125, decision 4): another of the
    /// Person's machines, which this one expected, brings a Task. It acts
    /// as the Person in the one Project `only` names, and reaches only
    /// what a module says a guest does ([`Module::guests_reach`]): no
    /// stream, no log, and nothing of the kernel's own.
    ///
    /// [`Module::guests_reach`]: crate::Module::guests_reach
    pub guest: bool,
    /// The guest is a machine of the Person's network, come to this one's
    /// door by its own host key (ADR 0164, decision 6): it alone brings
    /// what a Project of its delivers here ([`Carried`]).
    pub network: bool,
    /// The call is a command a Project of the calling machine delivers,
    /// as the frame said it: it runs only for a machine of the network,
    /// as its Agent's and never as the Person's (ADR 0166, decision 6).
    pub carried: Option<Carried>,
    /// The session asked that its calls' parameters be read strictly (ADR
    /// 0171, decision 4): a caller a hand wrote, the CLI or an Agent's
    /// tools. The window's does not.
    pub strict: bool,
}

impl Caller {
    /// `agent` under a pass that keeps it in `project`, and names no
    /// Thread, as a Harness process's.
    pub fn agent(agent: AgentId, project: ProjectId) -> Caller {
        Caller {
            participant: Participant::Agent(agent),
            only: Some(project),
            thread: None,
            runs: None,
            device: None,
            copy: None,
            guest: false,
            network: false,
            carried: None,
            strict: false,
        }
    }

    /// This caller, in a session that asked for strict parameters or not.
    pub fn strictly(self, strict: bool) -> Caller {
        Caller { strict, ..self }
    }

    /// This caller, in a session `device`'s key opened at the door.
    pub fn on(self, device: DeviceId) -> Caller {
        Caller {
            device: Some(device),
            ..self
        }
    }

    /// This caller as a guest, expected in `project` for one move.
    pub fn as_guest(self, project: ProjectId) -> Caller {
        Caller {
            only: Some(project),
            guest: true,
            ..self
        }
    }

    /// This caller, for one call that says it is `carried`.
    pub fn carrying(self, carried: Option<Carried>) -> Caller {
        Caller { carried, ..self }
    }

    /// This caller, under a pass made for the session of `thread`.
    pub fn in_thread(self, thread: Uuid) -> Caller {
        Caller {
            thread: Some(thread),
            ..self
        }
    }

    /// This caller, under a pass of a process or a session that `runs`
    /// names.
    pub fn running(self, runs: &str) -> Caller {
        Caller {
            runs: Some(runs.to_owned()),
            ..self
        }
    }

    /// This caller, under a pass of a session that works in `copy`.
    pub fn in_copy(self, copy: &str) -> Caller {
        Caller {
            copy: Some(copy.to_owned()),
            ..self
        }
    }
}

impl From<Participant> for Caller {
    fn from(participant: Participant) -> Caller {
        Caller {
            participant,
            only: None,
            thread: None,
            runs: None,
            device: None,
            copy: None,
            guest: false,
            network: false,
            carried: None,
            strict: false,
        }
    }
}

/// Whether a call of `participant`'s, to a method that needs `right`,
/// may reach the other Projects of this machine beside its own
/// (`Call::other`): a Person's may; an Agent's only where the method needs
/// `Manage`, which the kernel allows it where its Person trusts its
/// Project. So an Agent moves a Task as its Person does, by the method's
/// right and nothing else (ADR 0162, decisions 7 and 8).
pub(crate) fn reaches_others(participant: &Participant, right: Option<Right>) -> bool {
    !matches!(participant, Participant::Agent(_)) || right == Some(Right::Manage)
}

/// What a call that may reach no other Project is told (`reaches_others`).
pub(crate) fn reaches_none(participant: &Participant, method: &str) -> Refusal {
    match participant {
        Participant::Agent(_) => {
            Refusal::forbidden("An Agent reaches another Project only in what manages its own.")
        }
        _ => Refusal::invalid(format!("{method} reaches no other Project.")),
    }
}

/// Whether a call that may reach other Projects (`reaches_others`) reaches
/// `project`: a Person's, within its wall, if any; an Agent's crosses its
/// pass's, as its method manages its own Project.
pub(crate) fn crosses(
    participant: &Participant,
    wall: Option<ProjectId>,
    project: ProjectId,
) -> Result<(), Refusal> {
    match participant {
        Participant::Agent(_) => Ok(()),
        _ => within(wall, Some(project)),
    }
}

/// The Project wall (ADR 0019, decision 2): a caller with a pass works only
/// in the Project of its pass, `only`; one with `None` works anywhere.
/// `project` is the one a call, a subscription or a stream is for. The
/// kernel gives a walled call for no Project its own Project first; a Project
/// that is still `None` is refused, since it would reach past the wall.
pub fn within(only: Option<ProjectId>, project: Option<ProjectId>) -> Result<(), Refusal> {
    match only {
        Some(only) if project != Some(only) => Err(Refusal::forbidden(
            "An Agent works only in its own Project.",
        )),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Code;

    /// Every right there is.
    const RIGHTS: [Right; 7] = [
        Right::Read,
        Right::Write,
        Right::Manage,
        Right::Decide,
        Right::Run,
        Right::Trust,
        Right::Administer,
    ];

    #[test]
    fn the_owner_may_do_everything() {
        let owner = PersonId::new();
        let members = Members::of(owner);
        for right in RIGHTS {
            for trusted in [true, false] {
                let person = Participant::Person(owner);
                assert_eq!(members.allows(&person, right, trusted), Ok(()));
            }
        }
    }

    #[test]
    fn a_person_with_no_role_may_do_nothing() {
        let members = Members::of(PersonId::new());
        let refusal = members
            .allows(&Participant::Person(PersonId::new()), Right::Read, true)
            .unwrap_err();
        assert_eq!(refusal.code, Code::Forbidden);
        assert_eq!(
            refusal.message,
            "Only a member of this machine may do this."
        );
    }

    /// Who stands where, each right, trusted or not: `None` allowed, or
    /// the refusal's words (ADR 0179, decisions 3 and 10; Roma, 2026-12-09).
    #[test]
    fn a_role_says_what_a_person_and_their_agent_may_do() {
        use Right::*;
        let every = Right::EVERY;
        let admin_only = "Only an admin of this machine changes this.";
        let trust_it = "Only an admin of this machine changes this in a Project its Person trusts.";
        let viewer = "A viewer of this machine reads, and changes nothing.";
        let person = Participant::Person(PersonId::new());
        let agent = Participant::Agent(AgentId::new());
        for trusted in [true, false] {
            for right in every {
                let is = |participant: &Participant, role| {
                    decide(
                        participant,
                        right,
                        Standing {
                            role: Some(role),
                            trusted,
                        },
                    )
                    .map_err(|refusal| refusal.message)
                };
                // A Person: an admin all, a member all but the machine, a
                // viewer reads.
                assert_eq!(is(&person, Role::Admin), Ok(()));
                match right {
                    Administer => assert_eq!(is(&person, Role::Member), Err(admin_only.into())),
                    _ => assert_eq!(is(&person, Role::Member), Ok(())),
                }
                match right {
                    Read => assert_eq!(is(&person, Role::Viewer), Ok(())),
                    _ => assert_eq!(is(&person, Role::Viewer), Err(viewer.into())),
                }
                // An Agent: never more than its Person.
                let agents = |role| is(&agent, role).is_ok();
                let today = matches!(right, Read | Write) || (right == Manage && trusted);
                assert_eq!(agents(Role::Member), today, "{right:?} {trusted}");
                match (right, trusted) {
                    (Administer, true) => assert_eq!(is(&agent, Role::Admin), Ok(())),
                    // Was allowed through the tools that change the
                    // machine's files and accounts; refused since Roma's
                    // word of 2026-12-09.
                    (Administer, false) => {
                        assert_eq!(is(&agent, Role::Admin), Err(trust_it.into()))
                    }
                    _ => assert_eq!(agents(Role::Admin), today, "{right:?} {trusted}"),
                }
                if right == Administer {
                    assert_eq!(is(&agent, Role::Member), Err(admin_only.into()));
                }
                assert_eq!(agents(Role::Viewer), right == Read);
            }
        }
    }

    /// What another Project asks of one here under no receipt needs `Read`
    /// alone (ADR 0166, decision 6, amended 2026-12-11), and it reads by
    /// the role of the Agent's Person here: an Agent of a viewer reads it
    /// and changes nothing, and one of a Person who is no member here
    /// reads nothing.
    #[test]
    fn an_agent_of_a_viewer_reads_and_of_one_no_member_reads_nothing() {
        let (owner, ann, stranger) = (PersonId::new(), PersonId::new(), PersonId::new());
        let members = Members::of(owner);
        members.read_as(BTreeMap::from([(owner, Role::Admin), (ann, Role::Viewer)]));
        let (anns, strangers) = (AgentId::new(), AgentId::new());
        members.acts_for(anns, ann);
        members.acts_for(strangers, stranger);
        let may = |agent, right| members.allows(&Participant::Agent(agent), right, false);
        assert_eq!(may(anns, Right::Read), Ok(()));
        assert!(may(anns, Right::Write).is_err());
        assert!(may(strangers, Right::Read).is_err());
    }

    /// A machine's own word stands as no Person, with no role, in a
    /// trusted Project too, on a machine of one member or more (ADR 0182,
    /// decision 3): it is allowed no right, and whose it is, none.
    #[test]
    fn a_machine_s_word_has_no_right_and_is_no_person_s() {
        let owner = PersonId::new();
        let members = Members::of(owner);
        let machine = Participant::Machine(DeviceId::new());
        for many in [false, true] {
            if many {
                members.read_as(BTreeMap::from([
                    (owner, Role::Admin),
                    (PersonId::new(), Role::Member),
                ]));
            }
            for right in RIGHTS {
                assert!(members.allows(&machine, right, true).is_err(), "{right:?}");
            }
            assert!(members.own(&machine).is_err());
        }
    }

    /// The table of names (ADR 0179, decisions 8 and 19): the network's
    /// Person stands as the owner, and what stood before still does.
    #[test]
    fn a_second_name_of_the_owner_stands_as_the_owner_and_nothing_before_changes() {
        let (owner, network, ann) = (PersonId::new(), PersonId::new(), PersonId::new());
        let members = Members::of(owner);
        members.read_as(BTreeMap::from([(owner, Role::Admin), (ann, Role::Viewer)]));
        // A Task started before the machine joins a network, by the owner
        // and by a member.
        let (owners, anns) = (AgentId::new(), AgentId::new());
        members.acts_for(owners, owner);
        members.acts_for(anns, ann);
        let may = |participant: Participant, right| members.allows(&participant, right, true);
        assert!(may(Participant::Person(network), Right::Read).is_err());

        members.also_named(Some(network));
        for right in [Right::Read, Right::Administer, Right::Trust] {
            assert_eq!(may(Participant::Person(owner), right), Ok(()));
            assert_eq!(may(Participant::Person(network), right), Ok(()));
        }
        assert_eq!(may(Participant::Agent(owners), Right::Administer), Ok(()));
        assert_eq!(may(Participant::Agent(anns), Right::Read), Ok(()));
        assert!(may(Participant::Agent(anns), Right::Write).is_err());
        assert!(may(Participant::Person(ann), Right::Write).is_err());
        // It names no member of its own, and names the owner.
        assert_eq!(members.every().len(), 2);
        assert_eq!(members.named(network), owner);
        assert_eq!(members.every_name(), [owner, network, ann].into());

        // A network whose Person is a member here names that member
        // alone: no member stands as the owner by it.
        members.also_named(Some(ann));
        assert_eq!(members.named(ann), ann);
        assert!(may(Participant::Person(ann), Right::Write).is_err());
        assert_eq!(members.every_name(), [owner, ann].into());
        // And out of a network, the owner is theirs alone again.
        members.also_named(None);
        assert!(may(Participant::Person(network), Right::Read).is_err());
        assert_eq!(may(Participant::Person(owner), Right::Administer), Ok(()));
    }

    /// A Person's own, as their Quiet, is theirs, and their Agent's where
    /// they trust its Project (ADR 0162; ADR 0181, decision 5).
    #[test]
    fn an_agent_acts_on_the_own_of_the_person_it_stands_as() {
        let (owner, ann, network) = (PersonId::new(), PersonId::new(), PersonId::new());
        let members = Members::of(owner);
        members.also_named(Some(network));
        let (owners, anns, unknown) = (AgentId::new(), AgentId::new(), AgentId::new());
        members.acts_for(owners, owner);
        members.acts_for(anns, ann);
        let own = |participant, trusted| members.own_to(&participant, Right::Manage, trusted);
        assert_eq!(own(Participant::Person(network), false), Ok(owner));
        // The owner alone: an Agent whose Person is not known acts for them.
        assert_eq!(own(Participant::Agent(unknown), true), Ok(owner));

        members.read_as(BTreeMap::from([(owner, Role::Admin), (ann, Role::Member)]));
        assert_eq!(own(Participant::Person(ann), false), Ok(ann));
        assert_eq!(own(Participant::Agent(anns), true), Ok(ann));
        assert_eq!(own(Participant::Agent(owners), true), Ok(owner));
        let unknown = own(Participant::Agent(unknown), true).unwrap_err();
        assert_eq!(unknown.code, crate::Code::Forbidden);
        let untrusted = own(Participant::Agent(anns), false).unwrap_err();
        assert_eq!(
            untrusted.message,
            "An Agent changes this only where its Person trusts its Project."
        );
        // What it only reads of its own needs no trust.
        let reads = members.own_to(&Participant::Agent(anns), Right::Read, false);
        assert_eq!(reads, Ok(ann));
    }

    #[test]
    fn an_agent_works_only_in_the_project_of_its_pass() {
        let (own, other) = (ProjectId::new(), ProjectId::new());
        assert_eq!(within(Some(own), Some(own)), Ok(()));
        for project in [Some(other), None] {
            let refusal = within(Some(own), project).unwrap_err();
            assert_eq!(refusal.code, Code::Forbidden);
            assert_eq!(refusal.message, "An Agent works only in its own Project.");
        }
    }

    #[test]
    fn the_owner_has_no_wall() {
        assert_eq!(within(None, Some(ProjectId::new())), Ok(()));
        assert_eq!(within(None, None), Ok(()));
    }
}
