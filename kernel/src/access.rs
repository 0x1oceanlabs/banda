//! The one place that decides whether a Participant may do something
//! (ADR 0001, decision 8). Every method names the [`Right`] it needs: the
//! kernel's own in one exhaustive `match`, a module's through
//! [`Module::right`](crate::Module::right) (ADR 0002, decision 9). The
//! kernel asks here before it runs any of them.

mod acting;
mod away;
mod held;

use crate::{AgentId, Code, DeviceId, Participant, PersonId, ProjectId, Refusal};
use acting::Acting;
pub(crate) use held::{Held, Stands};
use std::collections::BTreeMap;
use std::sync::RwLock;
use std::sync::atomic::AtomicU64;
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
/// `machine` says what this machine is called, as a refusal names it.
fn decide(
    participant: &Participant,
    right: Right,
    standing: Standing,
    machine: &dyn Fn() -> String,
) -> Result<(), Refusal> {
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
        (Role::Member, Right::Administer) => Err(only_an_admin(&machine(), "changes this.")),
        (Role::Admin, Right::Administer) if agent && !standing.trusted => Err(only_an_admin(
            &machine(),
            "can do this in a Project its Person trusts.",
        )),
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

/// What an Agent whose pass names no Task is told as a change is refused.
const NAMES_NO_SUBJECT: &str = "Banda can't tell who's using this shell. On a machine that has \
     or had another member, `banda` in this shell is read-only. Use a Banda tool if available, or \
     ask the Person to make the change.";

/// A read of whom an Agent acts for that failed, or did not end in time.
pub(crate) fn unread() -> Refusal {
    Refusal::new(
        Code::Busy,
        "Banda could not read in time who wrote here, so this call did not run. Try it again.",
    )
}

/// The refusal of a Person's own to an Agent nothing says works for them.
fn whose_not_known() -> Refusal {
    Refusal::forbidden(
        "This Agent's Person is not known, and this machine has or had another member: \
         call from the Agent's own session, whose pass names what it works on, \
         or ask the Person to do this.",
    )
}

/// What a machine is told of anything its word may not run.
fn only_marked_for_a_machine() -> Refusal {
    Refusal::forbidden("A machine's word runs only a method marked as coming from a machine.")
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
    use crate::Arrives::{FromMachines, FromProjects, NewsFromProjects};
    match (marked, author) {
        (FromMachines, Participant::Machine(_)) => Ok(true),
        (_, Participant::Machine(_)) => Err(only_marked_for_a_machine()),
        (FromProjects | NewsFromProjects, _) => Ok(false),
        _ => Err(Refusal::forbidden(format!(
            "{name} takes nothing from another Project."
        ))),
    }
}

/// What one who is not the owner, an admin too, is told of the owner's
/// own ([`Members::as_owner`]).
const ONLY_THE_OWNER: &str = "Only this machine's owner changes this: it is their own.";

/// A caller that stands as a member at most, as a machine expected for
/// one move does (ADR 0125, decision 4), is refused what needs
/// `Administer`, at the method's right and at [`Call::allowed`] alike.
///
/// [`Call::allowed`]: crate::Call::allowed
pub(crate) fn at_most_member(capped: bool, right: Right, method: &str) -> Result<(), Refusal> {
    match capped && right == Right::Administer {
        true => Err(capped_to_member(method, "an admin's")),
        false => Ok(()),
    }
}

/// The same Project trust check guards reads and writes (#3235).
fn only_an_admin(machine: &str, action: &str) -> Refusal {
    Refusal::forbidden(format!("Only the owner or an admin of {machine} {action}"))
}

/// [`at_most_member`] of what is the owner's alone ([`Members::as_owner`]).
pub(crate) fn not_as_owner(capped: bool, method: &str) -> Result<(), Refusal> {
    match capped {
        true => Err(capped_to_member(method, "the owner's")),
        false => Ok(()),
    }
}

/// What a machine that brings a Task is told of `method`, which is
/// `whose`.
fn capped_to_member(method: &str, whose: &str) -> Refusal {
    Refusal::forbidden(format!(
        "A machine that brings a Task stands as a member at most: {method} is {whose}."
    ))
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
    /// Says that an Agent's standing fell with no member changed, for what
    /// it holds ([`Held::lost`]).
    moves: tokio::sync::watch::Sender<()>,
    /// Whom each Agent works for: the Person whose turn it works on
    /// (#5369), the one who began its subject (ADR 0179, decision 21) and
    /// whoever else wrote to it (#3374), as the module that keeps it read
    /// it at the Agent's calls. A Person removed loses their role, and with
    /// it the Agents that work for them. It keeps one entry for each Agent
    /// heard of in this run of the engine, a few bytes each, and forgets
    /// them as the engine restarts: the module's tables are what was
    /// written.
    acting: RwLock<BTreeMap<AgentId, Acting>>,
    /// How many reads of it began ([`Members::asks`]).
    asked: AtomicU64,
    /// The table of names (ADR 0179, decision 8). Only the owner has other
    /// names, so it is theirs: the Person of the network this machine is
    /// in, first, then the ID they go by on each machine of it, as the log
    /// it keeps itself says them ([`Members::also_named`]). So what was
    /// recorded under the ID a machine minted stays theirs, here and where
    /// a Project went (#5215), and nothing is rewritten (decision 19).
    names: RwLock<Vec<PersonId>>,
    /// What each member's facts say of them beside their role: their
    /// name, who brought them and since when (`members.rs`), and the root
    /// that binds their ID, which `Members::judge` takes a carried word
    /// by (#2771): what changes it changes who is let in.
    about: RwLock<BTreeMap<PersonId, crate::members::About>>,
    /// Held while the members change, one change at a time.
    pub(crate) changing: tokio::sync::Mutex<()>,
    /// What this machine is called, as a refusal names it: none on a
    /// kernel no module names, whose refusals say "this machine".
    named: Option<tokio::sync::watch::Receiver<crate::Named>>,
}

impl Members {
    /// A machine whose one member is its owner, an admin.
    pub fn of(owner: PersonId) -> Members {
        let (roles, _) = tokio::sync::watch::channel(BTreeMap::from([(owner, Role::Admin)]));
        Members {
            owner,
            roles,
            moves: Default::default(),
            acting: RwLock::default(),
            asked: Default::default(),
            names: RwLock::default(),
            about: RwLock::default(),
            changing: Default::default(),
            named: None,
        }
    }

    /// These members, of a machine `named` so, as its refusals say.
    pub(crate) fn named_by(
        self,
        named: Option<tokio::sync::watch::Receiver<crate::Named>>,
    ) -> Self {
        Members { named, ..self }
    }

    /// The Person whose engine this is, who made its Projects (ADR 0179,
    /// decision 19). Who may do what is asked of [`Members::allows`].
    pub fn owner(&self) -> PersonId {
        self.owner
    }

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

    /// Whether `participant` may do what `right` names, in a Project that
    /// is `trusted` or not. An Agent has rights while the Person it works
    /// for now is a member, as the lowest role among the Persons its subject
    /// is for ([`Members::acts_for`]). One whose Person is not known stands
    /// as the owner while the owner is the machine's one member, and as a
    /// member once it has more: never above the least a member of theirs
    /// could be (#2813). One whose pass names no Task only reads then
    /// ([`Members::names_no_subject`]).
    pub fn allows(
        &self,
        participant: &Participant,
        right: Right,
        trusted: bool,
    ) -> Result<(), Refusal> {
        let role = self.role_by(participant);
        self.decided(participant, right, Standing { role, trusted })
    }

    /// [`decide`], on this machine: an Agent that only reads as its pass
    /// names no Task is told so, and what to do.
    fn decided(
        &self,
        participant: &Participant,
        right: Right,
        standing: Standing,
    ) -> Result<(), Refusal> {
        let decided = decide(participant, right, standing, &|| self.called());
        match participant {
            Participant::Agent(agent) if decided.is_err() && self.only_reads(*agent) => {
                Err(Refusal::forbidden(NAMES_NO_SUBJECT))
            }
            _ => decided,
        }
    }

    /// [`Members::allows`], with no trust, of a word that is `whose`, where
    /// its module says so: by them, in place of whom its Agent works for now.
    pub(crate) fn allows_as(
        &self,
        participant: &Participant,
        whose: Option<PersonId>,
        right: Right,
    ) -> Result<(), Refusal> {
        let (Participant::Agent(agent), Some(whose)) = (participant, whose) else {
            return self.allows(participant, right, false);
        };
        let role = self.standing_for(*agent, whose);
        let trusted = false;
        self.decided(participant, right, Standing { role, trusted })
    }

    /// What this machine is called, as a refusal names it.
    fn called(&self) -> String {
        match &self.named {
            Some(named) => named.borrow().name.clone(),
            None => "this machine".to_owned(),
        }
    }

    /// The role `participant` stands by now; none where no member is
    /// behind them.
    fn role_by(&self, participant: &Participant) -> Option<Role> {
        match participant {
            Participant::Agent(agent) => self.standing(*agent),
            _ => self
                .stands_as(participant)
                .and_then(|person| self.role_of(person)),
        }
    }

    /// The Person whose own `participant` acts on, to do what `right`
    /// names (ADR 0181, decision 5): [`Members::own`], where an Agent may
    /// do it in a Project that is `trusted` or not (to change it,
    /// `Manage`, where its Person trusts its Project; ADR 0162). An Agent
    /// changes a Person's own only where its subject is theirs alone: one
    /// another Person wrote to is refused all but a read. As `busy` where
    /// the last read of whom it works for failed.
    pub fn own_to(
        &self,
        participant: &Participant,
        right: Right,
        trusted: bool,
    ) -> Result<PersonId, Refusal> {
        // An Agent, by its Person's role, as `allows` decides it.
        let Participant::Agent(agent) = participant else {
            return self.own(participant);
        };
        self.allows(participant, right, trusted)?;
        let whose = self.own(participant)?;
        if right == Right::Read {
            return Ok(whose);
        }
        match self.alone(*agent, whose)? {
            true => Ok(whose),
            false => Err(Refusal::forbidden(
                "A Person other than this Agent's own wrote to it: a Person's own is changed only \
                 by them, or by an Agent only they wrote to.",
            )),
        }
    }

    /// Whether what is `person`'s own is `participant`'s to hear: theirs,
    /// by any name of theirs, and an Agent's whose subject only they wrote
    /// to. Refused as [`Members::own`] is, and as `busy` where the last
    /// read of who wrote failed.
    pub(crate) fn is_own(
        &self,
        participant: &Participant,
        person: PersonId,
    ) -> Result<bool, Refusal> {
        let whose = self.whose(participant)?;
        Ok(whose == self.named(person)
            && match participant {
                Participant::Agent(agent) => self.alone(*agent, whose)?,
                _ => true,
            })
    }

    /// Refused unless `person`, whose own a call acts on as
    /// [`Members::own_to`] says, is this machine's owner, by any name of
    /// theirs. The owner's own, as their look and their keys, is theirs
    /// alone: an admin is refused it as a member is. An Agent in a Task
    /// another Person wrote to `own_to` refuses already, above `Read`.
    pub(crate) fn as_owner(&self, person: PersonId) -> Result<(), Refusal> {
        match self.is_owner(person) {
            true => Ok(()),
            false => Err(Refusal::forbidden(ONLY_THE_OWNER)),
        }
    }

    /// The Person whose own `participant` acts on, as a Person's Quiet
    /// (ADR 0181, decision 5): whom they stand as ([`Members::stands_as`]).
    /// Refused an Agent whose Person is not known while the machine has
    /// more than one member (#2813), one whose pass names no Task once it
    /// had more too ([`Members::names_no_subject`]), and as `busy` one of
    /// which the last read failed: it may work for another by now, where
    /// there is another, or was one.
    pub fn own(&self, participant: &Participant) -> Result<PersonId, Refusal> {
        match participant {
            Participant::Agent(agent) if self.is_unread(*agent) && !self.had_one() => Err(unread()),
            _ => self.whose(participant),
        }
    }

    /// Refuses a Person's own to an Agent whose call names no subject, once
    /// this machine had another member: whom it was heard to work for before
    /// says nothing of this call.
    pub(crate) fn own_unnamed(&self, participant: &Participant) -> Result<(), Refusal> {
        match participant {
            Participant::Agent(_) if !self.had_one() => Err(whose_not_known()),
            _ => Ok(()),
        }
    }

    /// [`Members::own`], as the last read that ended well says it.
    fn whose(&self, participant: &Participant) -> Result<PersonId, Refusal> {
        if let Participant::Machine(_) = participant {
            return Err(only_marked_for_a_machine());
        }
        self.stands_as(participant).ok_or_else(whose_not_known)
    }

    /// Whom `participant` stands as: a Person by the name this machine
    /// knows them by, an Agent as the Person it works for now. One
    /// whose Person is not known stands as the owner while the owner is the
    /// machine's one member, and as no one once it has more (#2813); one
    /// whose pass names no Task, as a Harness process's shells, as no one
    /// once it had more too.
    pub(crate) fn stands_as(&self, participant: &Participant) -> Option<PersonId> {
        match participant {
            Participant::Person(person) => Some(self.named(*person)),
            Participant::Agent(agent) => match self.acting_for(*agent) {
                Some(person) => Some(self.named(person)),
                None => self.unknown().filter(|_| !self.only_reads(*agent)),
            },
            Participant::Machine(_) => None,
        }
    }

    /// Whom an Agent whose Person is not known stands as: the owner while
    /// the owner is the machine's one member, and no one once it has more.
    fn unknown(&self) -> Option<PersonId> {
        (self.read().len() <= 1).then_some(self.owner)
    }

    /// The member a change by `participant` acts for, as a record keeps
    /// it (ADR 0190): a Person, as named here; an Agent, the member whose
    /// role it stands as, whom it works for now, or else who began its
    /// subject or the first who wrote to it with that role (#3374), and the
    /// one member where its Person is not known. Whom it works for, where
    /// only one who was removed had that role. None for a machine, and for
    /// one that stands as no one.
    pub(crate) fn member_of(&self, participant: &Participant) -> Option<PersonId> {
        let Participant::Agent(agent) = *participant else {
            return self.stands_as(participant);
        };
        let acting = self.read_acting();
        let acting = acting.get(&agent);
        let standing = self.standing_of(acting)?;
        let learned = acting.into_iter().flat_map(Acting::persons);
        (learned.map(|person| self.named(person)))
            .chain(self.unknown())
            .find(|person| self.role_of(*person) == Some(standing))
            .or_else(|| Some(self.named(acting?.person()?)))
            .or_else(|| self.unknown())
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
        // Named before the read: one inside another waits for a change
        // that waits for it.
        let person = self.named(person);
        self.read().get(&person).copied()
    }

    /// The Person `person` names on this machine: a member's own ID is
    /// theirs; another name is read through the table of names (ADR 0179,
    /// decision 8), and one it lacks names itself. The one place that
    /// says who a name is.
    pub fn named(&self, person: PersonId) -> PersonId {
        if person == self.owner {
            return person;
        }
        let place = (self.names.read())
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .iter()
            .position(|name| *name == person);
        // The network's own is first, and its machines say the owner by it:
        // theirs also where a member had it once.
        let owners = place.is_some_and(|place| {
            !self.read().contains_key(&person) && (place == 0 || !self.knows(person))
        });
        if owners { self.owner } else { person }
    }

    /// The owner's other names, as the table has them, the network's first.
    fn owners_names(&self) -> Vec<PersonId> {
        let names = self.names.read();
        names
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
    }

    /// Every name that names a member, their own IDs and the names the
    /// table points to them by, each with the member it names.
    pub(crate) fn every_name(&self) -> BTreeMap<PersonId, PersonId> {
        let mut names: std::collections::BTreeSet<_> = self.read().keys().copied().collect();
        if names.contains(&self.owner) {
            let others = self.owners_names().into_iter();
            names.extend(others.filter(|name| self.is_owner(*name)));
        }
        (names.into_iter())
            .map(|name| (name, self.named(name)))
            .collect()
    }

    /// Every ID this machine knows a Person by, a member now or before,
    /// each with the root of the network that brought them: none for one
    /// it made, and for the owner's by any name (#2771).
    pub(crate) fn roots(&self) -> BTreeMap<PersonId, Option<String>> {
        let named = self.owners_names();
        let about = self.about.read();
        let about = about.unwrap_or_else(|poisoned| poisoned.into_inner());
        (named.into_iter().map(|name| (name, None)))
            .chain((about.iter()).map(|(person, about)| (*person, about.root.clone())))
            .collect()
    }

    /// Takes `names`, the Person of the network this machine is in and then
    /// the ID they go by on each machine of it, as the log it keeps itself
    /// says them, as the owner's (ADR 0179, decisions 8 and 19); none, for
    /// a machine in no network, leaves the owner theirs alone. Only the
    /// engine as it starts and the door's port after say them, by that log:
    /// no name a caller gives becomes one.
    pub(crate) fn also_named(&self, names: Vec<PersonId>) {
        *(self.names.write()).unwrap_or_else(|poisoned| poisoned.into_inner()) = names;
        // Who hears the members hears their names anew.
        self.roles.send_modify(|_| ());
    }

    /// The name the network knows the owner by ([`Members::also_named`]),
    /// or their own ID on a machine in no network.
    fn owner_as_named(&self) -> PersonId {
        (self.owners_names().first().copied()).unwrap_or(self.owner)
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

    /// Whether the facts say anything of `person`, a member now or before.
    pub(crate) fn knows(&self, person: PersonId) -> bool {
        (self.about.read())
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .contains_key(&person)
    }

    /// Whether `person` is the owner and whether they are a member now, as
    /// [`ModuleProject::known`](crate::ModuleProject::known) says it: none
    /// for one this machine never had.
    pub(crate) fn stood(&self, person: PersonId) -> Option<(bool, bool)> {
        // The owner first: a name of theirs learned meanwhile makes no owner
        // who is no member.
        let owner = self.is_owner(person);
        // Before who is a member: one who joins between was not removed.
        let knows = self.knows(person);
        let member = owner || self.has(person);
        (member || knows).then_some((owner, member))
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
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct Carried {
    pub from: ProjectId,
    /// Left out of a machine's own word, so an engine that knows none
    /// refuses it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub author: Option<AgentId>,
    /// The Persons the Agent's Task is for, where it is not the owner's
    /// own (ADR 0166, decision 6, amended 2026-12-22): first the one it works
    /// for now, then who began it and each other who wrote in it, by the names the network knows
    /// them by, each with the root of the network that brought them, where
    /// one did (#2771). The receiver judges them by its own members
    /// ([`Members::judge`]), so it goes only to a machine that speaks
    /// [`NAMES_PERSONS`](crate::devices::NAMES_PERSONS), and one that names
    /// a root to one that speaks [`ROOTS`](crate::devices::ROOTS). None
    /// for the owner's own, for news but what asks, and from an engine from
    /// before it: the receiver reads that Agent as one whose Person it does
    /// not know.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<away::NamedPerson>>", optional)]
    pub(crate) persons: Vec<away::Named>,
    /// Who began the Agent's Task, by the name the network knows them by, on
    /// the owner's own word and on news (#5302). It only says whose own the
    /// Agent reads ([`Call::own`](crate::Call::own)): it gives no right, and an engine
    /// from before it passes over it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(as = "Option<away::NamedPerson>", optional)]
    pub(crate) began: Option<away::Named>,
}

impl Carried {
    /// Who says it here: its Agent, or `machine`, whose key opened the
    /// session, in its own name.
    pub(crate) fn said_by(&self, machine: DeviceId) -> Participant {
        self.author
            .map_or(Participant::Machine(machine), Participant::Agent)
    }

    /// The oldest protocol a machine must speak to take it: one that
    /// names Persons goes only to one that judges them, and one that
    /// names a root only to one that compares it.
    pub(crate) fn speaks(&self) -> u32 {
        if self.persons.iter().any(|named| named.root.is_some()) {
            crate::devices::ROOTS
        } else if self.persons.is_empty() {
            crate::devices::PROTOCOLS.min
        } else {
            crate::devices::NAMES_PERSONS
        }
    }
}

/// Who calls: a Participant, the one Project a pass keeps them in, and the
/// subject whose session the pass was made for (ADR 0083, decision 2), a
/// Thread to the agents module. The owner's secret keeps them in none and
/// names none. The subject is the pass's, as the engine made it: nothing
/// the caller sends names it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Caller {
    pub participant: Participant,
    pub only: Option<ProjectId>,
    pub subject: Option<Uuid>,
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
    /// The session is a guest's (ADR 0125, decision 4), and what it came
    /// for: another of the Person's machines, which this one expected,
    /// brings a Task or the Project. It acts as the Person in the one
    /// Project `only` names, and reaches only what a module says a guest
    /// does ([`Module::guests_reach`]), and for a Project's move the
    /// kernel's methods of a move: no stream, no log, and nothing else of
    /// the kernel's own. A machine of the Person's network, come to this
    /// one's door by its own host key (ADR 0164, decision 6), alone brings
    /// what a Project of its delivers here ([`Carried`]).
    ///
    /// [`Module::guests_reach`]: crate::Module::guests_reach
    pub guest: Option<GuestFor>,
    /// The call is a command a Project of the calling machine delivers,
    /// as the frame said it: it runs only for a machine of the network,
    /// as its Agent's and never as the Person's (ADR 0166, decision 6).
    pub carried: Option<Carried>,
    /// The session asked that its calls' parameters be read strictly (ADR
    /// 0171, decision 4): a caller a hand wrote, the CLI or an Agent's
    /// tools. The window's does not.
    pub strict: bool,
}

/// What a guest comes for, which says what it reaches (#3596).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GuestFor {
    /// What a module takes from a guest, as a Task's move into its
    /// Project (ADR 0125, decision 4): what the module says a guest does.
    Module,
    /// Its Project's move here (ADR 0184, decision 7): that too, and the
    /// kernel's methods of a move.
    Project,
    /// The same, from a machine that is none of this one's network: the
    /// Project lands as one restored from a file does, for who made that
    /// file is not known here.
    ProjectFromOutside,
    /// It is a machine of the Person's network, come by its own host key
    /// (ADR 0164, decision 6), not one expected for a move: it brings
    /// what its Projects deliver here (ADR 0166, decision 6).
    Network,
}

impl GuestFor {
    /// Whether it is a Project's move here.
    pub(crate) fn moves(self) -> bool {
        matches!(self, GuestFor::Project | GuestFor::ProjectFromOutside)
    }
}

impl Caller {
    /// Where it works, if it is an Agent whose pass says it: the Project,
    /// and which Agent on what subject.
    pub(crate) fn works(&self) -> Option<(ProjectId, (AgentId, Uuid))> {
        Some((self.only?, (self.participant.agent()?, self.subject?)))
    }

    /// `agent` under a pass that keeps it in `project`, and names no
    /// Thread, as a Harness process's.
    pub fn agent(agent: AgentId, project: ProjectId) -> Caller {
        Caller {
            participant: Participant::Agent(agent),
            only: Some(project),
            subject: None,
            runs: None,
            device: None,
            copy: None,
            guest: None,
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

    /// This caller as a guest in `project`, come `of`.
    pub fn as_guest(self, project: ProjectId, of: GuestFor) -> Caller {
        Caller {
            only: Some(project),
            guest: Some(of),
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
            subject: Some(thread),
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
            subject: None,
            runs: None,
            device: None,
            copy: None,
            guest: None,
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
    use std::sync::Arc;

    impl Members {
        /// Says `agent` works for `started`, who began its subject, as a
        /// read from now says it ([`Members::acts_for`]).
        pub(super) fn is_for(
            &self,
            agent: AgentId,
            started: Option<PersonId>,
            wrote: &[PersonId],
            unknown: bool,
        ) -> Option<Option<Role>> {
            self.acts_for(agent, self.asks(), [started; 2], wrote, [unknown, false])
        }

        /// Says it works for `now`, whose turn it is, in a subject that
        /// `started` began and `wrote` wrote to.
        fn works_for(
            &self,
            agent: AgentId,
            now: PersonId,
            started: PersonId,
            wrote: &[PersonId],
        ) -> Option<Option<Role>> {
            let persons = [Some(now), Some(started)];
            self.acts_for(agent, self.asks(), persons, wrote, [false; 2])
        }

        /// Takes `person` out, once a member as `last`.
        fn without(&self, person: PersonId, last: Role) {
            self.change_about(|about| about.entry(person).or_default().last = Some(last));
            let mut roles: BTreeMap<_, _> = self.every().into_iter().collect();
            roles.remove(&person);
            self.read_as(roles);
        }
    }

    /// `persons`, each named with no root, as one whose ID a machine made.
    fn bare(persons: &[PersonId]) -> Vec<away::Named> {
        let named = |person: &PersonId| away::Named {
            person: *person,
            root: None,
        };
        persons.iter().map(named).collect()
    }

    /// A Person a word names with no root is said as a bare ID, as an
    /// engine that names Persons but knows no roots reads it; one with a
    /// root as an object, which such a word never goes to (#2771).
    #[test]
    fn a_person_named_with_no_root_is_said_as_an_engine_from_before_reads_it() {
        #[derive(Debug, PartialEq, serde::Deserialize)]
        struct Before {
            persons: Vec<PersonId>,
        }
        let (ann, bob) = (PersonId::new(), PersonId::new());
        let mut carried = Carried {
            from: ProjectId::new(),
            author: Some(AgentId::new()),
            persons: bare(&[ann, bob]),
            began: None,
        };
        let said = serde_json::to_value(&carried).unwrap();
        assert_eq!(said["persons"], serde_json::json!([ann, bob]));
        let before: Before = serde_json::from_value(said.clone()).unwrap();
        assert_eq!(before.persons, [ann, bob]);
        assert_eq!(serde_json::from_value::<Carried>(said).unwrap(), carried);
        assert_eq!(carried.speaks(), crate::devices::NAMES_PERSONS);

        carried.persons[1].root = Some("bob's".into());
        let said = serde_json::to_value(&carried).unwrap();
        let rooted = serde_json::json!({ "person": bob, "root": "bob's" });
        assert_eq!(said["persons"], serde_json::json!([ann, rooted]));
        assert_eq!(serde_json::from_value::<Carried>(said).unwrap(), carried);
        assert_eq!(carried.speaks(), crate::devices::ROOTS);
    }

    /// Who began a Task the word names no Persons of goes beside them
    /// (#5302): an engine from before, which judges Persons or not, reads
    /// that word as one that names none, and none newer is asked for. One
    /// that says none, as such an engine's, is read as before.
    #[test]
    fn who_began_a_task_is_said_to_an_engine_from_before_as_nothing() {
        #[derive(Debug, PartialEq, serde::Deserialize)]
        struct Before {
            from: ProjectId,
            author: Option<AgentId>,
            #[serde(default)]
            persons: Vec<PersonId>,
        }
        let (owner, from, author) = (PersonId::new(), ProjectId::new(), Some(AgentId::new()));
        let mut carried = Carried {
            from,
            author,
            persons: Vec::new(),
            began: bare(&[owner]).pop(),
        };
        let said = serde_json::to_value(&carried).unwrap();
        assert_eq!(said["began"], serde_json::json!(owner));
        let before: Before = serde_json::from_value(said.clone()).unwrap();
        let none = Before {
            from,
            author,
            persons: Vec::new(),
        };
        assert_eq!(before, none);
        assert_eq!(serde_json::from_value::<Carried>(said).unwrap(), carried);
        assert_eq!(carried.speaks(), crate::devices::PROTOCOLS.min);

        let said = serde_json::json!({ "from": from, "author": author });
        carried.began = None;
        assert_eq!(serde_json::from_value::<Carried>(said).unwrap(), carried);
    }

    /// Who began another machine's Agent's Task, as that machine says it
    /// beside no Persons (#5302), is a member here or no one, and changes
    /// nothing the Agent may do: it keeps the role of one whose Person is
    /// not known, has no Person's own for its own, and is refused nothing
    /// for one who is no member here. On a machine of one member it is that
    /// one's, as before.
    #[test]
    fn who_began_another_machine_s_task_is_a_member_and_gives_no_right() {
        let (owner, ann, network) = (PersonId::new(), PersonId::new(), PersonId::new());
        let word = |persons: &[PersonId], began: Option<PersonId>| Carried {
            from: ProjectId::new(),
            author: Some(AgentId::new()),
            persons: bare(persons),
            began: began.and_then(|person| bare(&[person]).pop()),
        };
        let hears = |members: &Members, word: &Carried| {
            let agent = word.author.unwrap();
            members.takes(agent, word).map(|()| agent)
        };
        let own = |members: &Members, agent, right| {
            (members.own_to(&Participant::Agent(agent), right, true))
                .map_err(|refused| refused.code)
        };
        let may = |members: &Members, agent, right| {
            members.allows(&Participant::Agent(agent), right, true)
        };
        let team = Members::of(owner);
        team.read_as([(owner, Role::Admin), (ann, Role::Viewer)].into());
        team.also_named(vec![network]);
        let unsaid = hears(&team, &word(&[], None)).unwrap();
        let cases = [
            (None, None),
            (Some(PersonId::new()), None),
            (Some(network), Some(owner)),
            (Some(ann), Some(ann)),
        ];
        for (began, member) in cases {
            // News that asks names them too, for an engine from before.
            let named: Vec<PersonId> = member.into_iter().collect();
            for persons in [&[][..], &named] {
                let word = word(persons, began);
                assert_eq!(team.said_to_begin(&word), member);
                if began.is_none() {
                    continue;
                }
                let agent = hears(&team, &word).unwrap();
                let as_unsaid = |right| may(&team, agent, right) == may(&team, unsaid, right);
                assert!(RIGHTS.into_iter().all(as_unsaid));
                for right in [Right::Read, Right::Write] {
                    assert_eq!(own(&team, agent, right), Err(Code::Forbidden));
                }
            }
        }
        let stranger = PersonId::new();
        assert!(hears(&team, &word(&[stranger], Some(stranger))).is_err());

        // The owner alone: as one that says none, to change too.
        let alone = Members::of(owner);
        for began in [None, Some(owner), Some(ann)] {
            let agent = hears(&alone, &word(&[], began)).unwrap();
            assert_eq!(own(&alone, agent, Right::Write), Ok(owner));
            assert_eq!(may(&alone, agent, Right::Administer), Ok(()));
        }
    }

    /// A word of the owner's own names no Person (#5302): the Agent works for
    /// them from then on, though its word before was in a turn of another's
    /// (#5369). Whoever wrote in its Task lowers it still.
    #[test]
    fn a_word_of_the_owners_after_one_of_anothers_turn_is_the_owners() {
        let (owner, ann, agent) = (PersonId::new(), PersonId::new(), AgentId::new());
        let team = Members::of(owner);
        team.read_as([(owner, Role::Admin), (ann, Role::Member)].into());
        let mut word = Carried {
            from: ProjectId::new(),
            author: Some(agent),
            persons: bare(&[ann, owner]),
            began: None,
        };
        let agents = Participant::Agent(agent);
        team.takes(agent, &word).unwrap();
        assert_eq!(team.own_to(&agents, Right::Read, true), Ok(ann));
        (word.persons, word.began) = (Vec::new(), bare(&[owner]).pop());
        team.takes(agent, &word).unwrap();
        assert_eq!(team.own_to(&agents, Right::Read, true), Ok(owner));
        assert_eq!(team.standing(agent), Some(Role::Member));
    }

    /// An Agent in whose Task one not known here wrote stays a member's as
    /// the last other member goes: it may be them who did (#5369). And one of
    /// which the last read failed is the one member's, till there was another.
    #[test]
    fn the_last_other_member_who_goes_raises_no_agent_they_may_have_written_to() {
        let (owner, ann, agent) = (PersonId::new(), PersonId::new(), AgentId::new());
        let members = Members::of(owner);
        let by = Participant::Agent(agent);
        let reads = |unknown| {
            let whose = [Some(owner); 2];
            members.acts_for(agent, members.asks(), whose, &[], [unknown, false]);
        };
        reads(false);
        members.unread(agent, members.asks());
        assert!(members.had_one());
        assert_eq!(members.own(&by), Ok(owner));

        members.read_as([(owner, Role::Admin), (ann, Role::Member)].into());
        assert_eq!(members.own(&by).unwrap_err().code, Code::Busy);
        reads(false);
        assert_eq!(members.standing(agent), Some(Role::Admin));
        reads(true);
        assert_eq!(members.standing(agent), Some(Role::Member));
        assert!(!members.had_one());
        members.without(ann, Role::Member);
        assert!(!members.had_one());
        assert_eq!(members.standing(agent), Some(Role::Member));
        members.unread(agent, members.asks());
        assert_eq!(members.own(&by).unwrap_err().code, Code::Busy);

        // Nor one that began where that is not known.
        let begun = AgentId::new();
        let whose = [Some(owner), None];
        members.acts_for(begun, members.asks(), whose, &[], [false; 2]);
        assert_eq!(members.standing(begun), Some(Role::Member));
        let changes = members.own_to(&Participant::Agent(begun), Right::Write, true);
        assert_eq!(changes.unwrap_err().code, Code::Forbidden);
    }

    /// An Agent whose Task may have had a word of one whom nothing says any
    /// more: on a machine that never had another member it was that one, who
    /// loses nothing by it. Once there is another, and after they left too, it
    /// is no admin's, its Person's own is not its to change, nor does it reach
    /// their other machines; one that was at work already falls as it is read.
    /// It raises none a viewer wrote to, and who began it is known still.
    #[test]
    fn one_nothing_says_any_more_may_be_another_member_where_there_was_one() {
        let [owner, ann, bo] = [(); 3].map(|()| PersonId::new());
        let [works, reads] = [(); 2].map(|()| AgentId::new());
        let members = Members::of(owner);
        let read = |agent, wrote: &[PersonId], lost| {
            let whose = [Some(owner); 2];
            members.acts_for(agent, members.asks(), whose, wrote, [false, lost])
        };
        let all = |agent| {
            let by = Participant::Agent(agent);
            let is = [
                members.allows(&by, Right::Administer, true).is_ok(),
                members.own_to(&by, Right::Write, true).is_ok(),
                members.is_own(&by, owner).unwrap(),
                members.crosses(agent).is_ok(),
                members.persons_of(agent, None).is_some(),
                members.persons_of(agent, Some(owner)).is_some(),
            ];
            assert_eq!(members.beginner_of(agent), Some(owner));
            assert_eq!(members.own_to(&by, Right::Read, true), Ok(owner));
            assert!(is.iter().all(|one| *one == is[0]), "{is:?}");
            is[0]
        };
        assert_eq!(read(works, &[], true), None, "nothing falls");
        assert!(all(works));

        let team = [
            (owner, Role::Admin),
            (ann, Role::Member),
            (bo, Role::Viewer),
        ];
        members.read_as(team.into());
        assert!(!all(works), "at once, with no read");
        assert_eq!(members.standing(works), Some(Role::Member));

        assert_eq!(read(reads, &[], false), None);
        assert!(all(reads));
        let fell = read(reads, &[], true);
        assert_eq!(fell, Some(Some(Role::Member)), "said as it falls");
        assert!(!all(reads));
        assert_eq!(read(reads, &[], false), None, "it stays so");
        assert!(!all(reads));

        let (viewers, neither): (&[_], &[_]) = (&[bo], &[]);
        for [first, then] in [[viewers, neither], [neither, viewers]] {
            let agent = AgentId::new();
            read(agent, first, first.is_empty());
            read(agent, then, then.is_empty());
            assert_eq!(members.standing(agent), Some(Role::Viewer));
        }

        members.read_as([(owner, Role::Admin), (ann, Role::Member)].into());
        members.without(ann, Role::Member);
        assert!(!all(works), "it may have been them");
        assert_eq!(members.standing(works), Some(Role::Member));
    }

    /// An Agent whose pass names no Task stands as the owner on a machine
    /// that never had another member; from the moment one comes it only
    /// reads, in a word of another's too, and still as they left. One whose
    /// Task is not read yet keeps a member's rights.
    #[test]
    fn one_whose_pass_names_no_subject_only_reads_where_another_member_was() {
        let [owner, ann] = [(); 2].map(|()| PersonId::new());
        let [shell, works] = [(); 2].map(|()| AgentId::new());
        let members = Members::of(owner);
        members.names_no_subject(shell);
        let by = Participant::Agent(shell);
        let changes = || {
            let is = [
                members.allows(&by, Right::Write, true).is_ok(),
                members.allows(&by, Right::Administer, true).is_ok(),
                members.allows_as(&by, Some(owner), Right::Write).is_ok(),
                members.own_to(&by, Right::Write, true).is_ok(),
                members.crosses(shell).is_ok(),
            ];
            assert!(members.allows(&by, Right::Read, true).is_ok());
            assert!(is.iter().all(|one| *one == is[0]), "{is:?}");
            is[0]
        };
        assert!(changes());
        members.read_as([(owner, Role::Admin), (ann, Role::Member)].into());
        assert!(!changes(), "at once");
        assert_eq!(members.standing(works), Some(Role::Member));
        members.without(ann, Role::Member);
        assert!(!changes(), "for good");
        assert!(members.own(&by).is_err(), "nor reads the owner's own");
        let of_a_task = Participant::Agent(works);
        assert_eq!(members.own(&of_a_task).unwrap(), owner);
    }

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
        let admin_only = "Only the owner or an admin of arc changes this.";
        let trust_it =
            "Only the owner or an admin of arc can do this in a Project its Person trusts.";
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
                        &|| "arc".to_owned(),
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
        members.is_for(anns, Some(ann), &[], false);
        members.is_for(strangers, Some(stranger), &[], false);
        let may = |agent, right| members.allows(&Participant::Agent(agent), right, false);
        assert_eq!(may(anns, Right::Read), Ok(()));
        assert!(may(anns, Right::Write).is_err());
        assert!(may(strangers, Right::Read).is_err());
    }

    /// An Agent changes a Person's own only where its subject is theirs
    /// alone; it reads it as its starter's all the same.
    #[test]
    fn an_agent_changes_its_person_s_own_only_for_a_task_of_theirs_alone() {
        let (owner, ann) = (PersonId::new(), PersonId::new());
        let members = Members::of(owner);
        let own = |agent, right| members.own_to(&Participant::Agent(agent), right, true);
        // Heard of by no read, on a machine of one member: that one's.
        let unheard = AgentId::new();
        assert_eq!(own(unheard, Right::Write), Ok(owner));
        // Its starter not known, written to by the one member alone.
        let orphan = AgentId::new();
        members.is_for(orphan, None, &[owner], false);
        assert_eq!(own(orphan, Right::Write), Ok(owner));
        members.read_as(BTreeMap::from([(owner, Role::Admin), (ann, Role::Member)]));
        // On a team's machine, no one's.
        assert!(own(unheard, Right::Write).is_err());

        let alone = AgentId::new();
        members.is_for(alone, Some(owner), &[owner], false);
        assert_eq!(own(alone, Right::Write), Ok(owner));
        assert_eq!(own(alone, Right::Manage), Ok(owner));
        let shared = AgentId::new();
        members.is_for(shared, Some(owner), &[ann], false);
        let foreign = AgentId::new();
        members.is_for(foreign, Some(owner), &[], true);
        for agent in [shared, foreign] {
            assert_eq!(own(agent, Right::Read), Ok(owner));
            for right in [Right::Write, Right::Manage] {
                assert_eq!(own(agent, right).unwrap_err().code, Code::Forbidden);
            }
        }
        // A member's own Task, theirs alone.
        let anns = AgentId::new();
        members.is_for(anns, Some(ann), &[], false);
        assert_eq!(own(anns, Right::Write), Ok(ann));
        // A read that failed could have made it shared: until one ends
        // well, it is refused but a read.
        members.unread(anns, members.asks());
        assert_eq!(own(anns, Right::Write).unwrap_err().code, Code::Busy);
        assert_eq!(own(anns, Right::Read).unwrap_err().code, Code::Busy);
        members.is_for(anns, Some(ann), &[], false);
        assert_eq!(own(anns, Right::Write), Ok(ann));
        // The owner, written to by a name of theirs learned later.
        let network = PersonId::new();
        let renamed = AgentId::new();
        members.is_for(renamed, Some(owner), &[network], false);
        members.also_named(vec![network]);
        assert_eq!(own(renamed, Right::Write), Ok(owner));
    }

    /// An Agent stands as the lowest role among the Persons who wrote to
    /// its subject (#3374), as its module reads them at each call: a
    /// member who writes to an admin's leaves it a member's, said once as
    /// it falls; a read that ends late, older than one before it, raises
    /// nothing; one whose Person is not known here, or a read that failed,
    /// leaves it a member's at most; and one this machine never had leaves
    /// it no one's.
    #[test]
    fn an_agent_stands_as_the_lowest_of_those_who_wrote_to_its_subject() {
        let (owner, ann, bo) = (PersonId::new(), PersonId::new(), PersonId::new());
        let members = Members::of(owner);
        let roles = [
            (owner, Role::Admin),
            (ann, Role::Member),
            (bo, Role::Viewer),
        ];
        members.read_as(BTreeMap::from(roles));
        let admins = AgentId::new();
        assert_eq!(members.is_for(admins, Some(owner), &[], false), None);
        let may = |agent, right| members.allows(&Participant::Agent(agent), right, true);
        assert_eq!(may(admins, Right::Administer), Ok(()));

        let fell = members.is_for(admins, Some(owner), &[ann], false);
        assert_eq!(fell, Some(Some(Role::Member)), "said as it falls");
        assert!(may(admins, Right::Administer).is_err());
        assert_eq!(may(admins, Right::Write), Ok(()));
        assert_eq!(
            members.is_for(admins, Some(owner), &[ann], false),
            None,
            "once"
        );
        // A read begun before Ann wrote, and ended after: no higher.
        assert_eq!(members.is_for(admins, Some(owner), &[], false), None);
        assert!(may(admins, Right::Administer).is_err());
        // Its own Person stays the one who started it, to read; to change
        // their own, its subject is theirs alone no more.
        assert_eq!(members.own(&Participant::Agent(admins)), Ok(owner));
        let own = |agent, right| members.own_to(&Participant::Agent(agent), right, true);
        assert_eq!(own(admins, Right::Read), Ok(owner));
        assert_eq!(own(admins, Right::Write).unwrap_err().code, Code::Forbidden);

        // First heard of after a restart, with a member's word in it: it
        // falls from its starter's.
        let again = AgentId::new();
        let fell = members.is_for(again, Some(owner), &[ann], false);
        assert_eq!(fell, Some(Some(Role::Member)));
        // A starter no longer named, as its parent Task was deleted, keeps
        // the one learned before: nothing falls.
        let orphan = AgentId::new();
        assert_eq!(members.is_for(orphan, Some(owner), &[], false), None);
        assert_eq!(members.is_for(orphan, None, &[], false), None);
        assert_eq!(may(orphan, Right::Administer), Ok(()));
        // A starter named only after a first read could not: it rises, and
        // a rise is no fall to say.
        let late = AgentId::new();
        assert_eq!(members.is_for(late, None, &[], false), None);
        assert!(may(late, Right::Administer).is_err());
        assert_eq!(members.is_for(late, Some(owner), &[], false), None);
        assert_eq!(may(late, Right::Administer), Ok(()));
        // One whose Person is not known here wrote: a member's at most, and
        // why is said.
        let foreign = AgentId::new();
        assert_eq!(members.is_for(foreign, Some(owner), &[], false), None);
        let fell = members.is_for(foreign, None, &[], true);
        assert_eq!(fell, Some(Some(Role::Member)));
        assert!(may(foreign, Right::Administer).is_err());

        let fell = members.is_for(admins, Some(owner), &[bo], false);
        assert_eq!(fell, Some(Some(Role::Viewer)));
        assert!(may(admins, Right::Write).is_err());

        members.read_as(BTreeMap::from([(owner, Role::Admin), (ann, Role::Member)]));
        assert!(may(admins, Right::Read).is_err());
    }

    /// An Agent has rights while the Person whose turn it works on is a
    /// member (#5369): in a Task of one who was removed it works for the
    /// member who writes there, and for the one removed no more.
    #[test]
    fn an_agent_has_rights_while_the_person_whose_turn_it_works_on_is_a_member() {
        use futures::FutureExt as _;
        let (owner, ann, bob) = (PersonId::new(), PersonId::new(), PersonId::new());
        let members = Arc::new(Members::of(owner));
        let roles = [
            (owner, Role::Admin),
            (ann, Role::Member),
            (bob, Role::Member),
        ];
        members.read_as(BTreeMap::from(roles));
        let agent = AgentId::new();
        let (by, may) = (Participant::Agent(agent), |right| {
            members.allows(&Participant::Agent(agent), right, true)
        });
        // Bob wrote in Ann's Task before, and her turn runs as she goes.
        members.works_for(agent, bob, ann, &[bob]);
        assert_eq!(members.own(&by), Ok(bob));
        members.works_for(agent, ann, ann, &[bob]);
        assert_eq!(members.own(&by), Ok(ann));
        assert_eq!(may(Right::Write), Ok(()));
        let mut stands = members.stands(&by);
        members.without(ann, Role::Member);
        assert!(may(Right::Read).is_err(), "hers has none");
        assert!(stands.changed().now_or_never().is_some());
        assert_eq!(members.member_of(&by), None);

        // Bob's turn there: his rights, and his own to read, none of hers.
        // What it was refused meanwhile is asked again.
        let mut waits = Box::pin(stands.changed());
        assert!((&mut waits).now_or_never().is_none());
        assert_eq!(members.works_for(agent, bob, ann, &[bob]), None);
        assert!(waits.now_or_never().is_some());
        assert_eq!(may(Right::Write), Ok(()));
        assert_eq!(members.own(&by), Ok(bob));
        assert_eq!(members.member_of(&by), Some(bob));
        assert_eq!(members.is_own(&by, ann), Ok(false));
        // It is not his alone: he changes none of his own by it.
        let changes = members.own_to(&by, Right::Write, true).unwrap_err();
        assert_eq!(changes.code, Code::Forbidden);
        assert_eq!(members.is_own(&by, bob), Ok(false));
        // To another machine, his first, and hers among them still.
        assert!(members.crosses(agent).is_err());
        assert_eq!(members.persons_of(agent, None), Some(bare(&[bob, ann])));
        // One that waited goes as theirs whose it was.
        assert_eq!(
            members.persons_of(agent, Some(ann)),
            Some(bare(&[ann, bob]))
        );
        // As one another Project's Agent asked for does, whom no row here
        // names.
        let carl = PersonId::new();
        assert_eq!(
            members.persons_of(agent, Some(carl)),
            Some(bare(&[carl, bob, ann]))
        );
        assert_eq!(members.beginner_of(agent), Some(ann), "news is by its Task");

        // The owner's turn there: a member's rights, as her words stay, and
        // not the owner's word on their other machines.
        members.works_for(agent, owner, ann, &[bob, owner]);
        assert!(may(Right::Administer).is_err());
        assert_eq!(may(Right::Write), Ok(()));
        assert!(members.crosses(agent).is_err());
        // The record names whom it works for, where no member has its role.
        members.without(bob, Role::Member);
        assert_eq!(members.member_of(&by), Some(owner));
    }

    /// One who was removed counts by the role they last had, a member's at
    /// most (#5369): in the owner's own Task where they wrote, its Agent
    /// keeps a member's rights, or a viewer's, and no removal raises it.
    #[test]
    fn no_removal_raises_an_agent_nor_takes_anothers_rights() {
        for last in [Role::Admin, Role::Member, Role::Viewer] {
            let (owner, ann) = (PersonId::new(), PersonId::new());
            let members = Members::of(owner);
            members.read_as(BTreeMap::from([(owner, Role::Admin), (ann, last)]));
            let agent = AgentId::new();
            members.works_for(agent, owner, owner, &[ann]);
            let may = |right| members.allows(&Participant::Agent(agent), right, true);
            let before = RIGHTS.map(|right| may(right).is_ok());
            members.without(ann, last);
            // Read anew too, and with no other member left.
            members.works_for(agent, owner, owner, &[ann]);
            for (right, before) in RIGHTS.into_iter().zip(before) {
                assert!(before || may(right).is_err(), "{last:?} {right:?}");
            }
            assert_eq!(may(Right::Read), Ok(()));
            assert_eq!(may(Right::Write).is_ok(), last != Role::Viewer);
            assert!(may(Right::Administer).is_err(), "{last:?}");
            // The record names the one member for one no one is known of.
            let unknown = AgentId::new();
            members.acts_for(unknown, members.asks(), [None; 2], &[], [false; 2]);
            let named = members.member_of(&Participant::Agent(unknown));
            assert_eq!(named, Some(owner));
            // A word whose Person is known goes to another machine as theirs.
            let owners = members.persons_of(unknown, Some(owner)).unwrap();
            assert_eq!(owners, [members.as_named(owner)]);
            assert_eq!(members.persons_of(unknown, None), None);
            // Whom it works for is the owner still, to read.
            let own = members.own(&Participant::Agent(agent));
            assert_eq!(own, Ok(owner));
        }
    }

    /// A read begun in one turn that ends in the next puts back no Person
    /// of the turn before (#5369), and a read that failed says no one's own.
    #[test]
    fn a_read_that_ends_late_puts_back_no_earlier_turns_person() {
        let (owner, ann) = (PersonId::new(), PersonId::new());
        let members = Members::of(owner);
        members.read_as(BTreeMap::from([(owner, Role::Admin), (ann, Role::Member)]));
        let agent = AgentId::new();
        let own = || members.own(&Participant::Agent(agent));
        let late = members.asks();
        members.works_for(agent, ann, owner, &[ann]);
        members.acts_for(agent, late, [Some(owner); 2], &[], [false; 2]);
        assert_eq!(own(), Ok(ann));
        // One begun before the read that failed says nothing of what it missed.
        let late = members.asks();
        members.unread(agent, members.asks());
        assert_eq!(own().unwrap_err().code, Code::Busy);
        members.acts_for(agent, late, [Some(ann), Some(owner)], &[], [false; 2]);
        assert_eq!(own().unwrap_err().code, Code::Busy);
        members.works_for(agent, owner, owner, &[ann]);
        assert_eq!(own(), Ok(owner));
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
        members.is_for(owners, Some(owner), &[], false);
        members.is_for(anns, Some(ann), &[], false);
        let may = |participant: Participant, right| members.allows(&participant, right, true);
        assert!(may(Participant::Person(network), Right::Read).is_err());

        members.also_named(vec![network]);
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
        assert_eq!(
            members.every_name(),
            [(owner, owner), (network, owner), (ann, ann)].into()
        );

        // A network whose Person is a member here names that member
        // alone: no member stands as the owner by it.
        members.also_named(vec![ann]);
        assert_eq!(members.named(ann), ann);
        assert!(may(Participant::Person(ann), Right::Write).is_err());
        assert_eq!(members.every_name(), [(owner, owner), (ann, ann)].into());
        // And out of a network, the owner is theirs alone again.
        members.also_named(Vec::new());
        assert!(may(Participant::Person(network), Right::Read).is_err());
        assert_eq!(may(Participant::Person(owner), Right::Administer), Ok(()));
    }

    /// The owner goes by an ID of its own on each of their machines
    /// (#5215): the Agent of a Task one of them began, in a Project moved
    /// here, stands as the owner's once its ID is learned, and the owner is
    /// said by the network's to another machine still. One a member has, or
    /// had, is no name of the owner's.
    #[test]
    fn a_name_of_the_owner_on_another_machine_stands_as_the_owner_and_a_members_never() {
        let (owner, network, there) = (PersonId::new(), PersonId::new(), PersonId::new());
        let (ann, bo) = (PersonId::new(), PersonId::new());
        let members = Members::of(owner);
        members.read_as(BTreeMap::from([(owner, Role::Admin), (ann, Role::Viewer)]));
        // Bo was a member, and is none now.
        members.change_about(|about| {
            about.insert(bo, Default::default());
        });
        let (moved, bos) = (AgentId::new(), AgentId::new());
        members.is_for(moved, Some(there), &[owner], false);
        members.is_for(bos, Some(bo), &[], false);
        members.also_named(vec![network]);
        let may = |agent, right| members.allows(&Participant::Agent(agent), right, true);
        assert!(may(moved, Right::Read).is_err());

        members.also_named(vec![network, there, ann, bo]);
        assert_eq!(may(moved, Right::Administer), Ok(()));
        assert_eq!(members.crosses(moved), Ok(()));
        assert!(may(bos, Right::Read).is_err());
        assert_eq!(members.named(there), owner);
        for one in [ann, bo] {
            assert_eq!(members.named(one), one);
            assert!(!members.is_owner(one));
        }
        let names = [(owner, owner), (network, owner), (there, owner), (ann, ann)];
        assert_eq!(members.every_name(), names.into());
        assert_eq!(members.owner_as_named(), network);
        // The network's own is the owner's, whoever had it before.
        members.also_named(vec![bo, there]);
        assert_eq!(members.named(bo), owner);
        // On the network's first machine, by the owner's own.
        members.also_named(vec![owner, there]);
        assert_eq!(members.owner_as_named(), owner);
        assert_eq!(members.named(there), owner);
    }

    /// A Person's own, as their Quiet, is theirs, and their Agent's where
    /// they trust its Project (ADR 0162; ADR 0181, decision 5).
    #[test]
    fn an_agent_acts_on_the_own_of_the_person_it_stands_as() {
        let (owner, ann, network) = (PersonId::new(), PersonId::new(), PersonId::new());
        let members = Members::of(owner);
        members.also_named(vec![network]);
        let (owners, anns, unknown) = (AgentId::new(), AgentId::new(), AgentId::new());
        members.is_for(owners, Some(owner), &[], false);
        members.is_for(anns, Some(ann), &[], false);
        let own = |participant, trusted| members.own_to(&participant, Right::Manage, trusted);
        assert_eq!(own(Participant::Person(network), false), Ok(owner));
        // What is one Person's own to hear.
        let hears = |participant, person| members.is_own(&participant, person).unwrap();
        for name in [owner, network] {
            assert!(hears(Participant::Person(name), owner));
            assert!(hears(Participant::Person(owner), name));
            assert!(!hears(Participant::Person(name), ann));
        }
        assert!(hears(Participant::Agent(anns), ann));
        assert!(!hears(Participant::Agent(anns), owner));
        let both = AgentId::new();
        members.is_for(both, Some(ann), &[owner], false);
        assert!(!hears(Participant::Agent(both), ann), "two wrote to it");
        assert!(!hears(Participant::Agent(both), owner));
        // Who wrote was not read: not known, but another's stays another's.
        members.unread(anns, members.asks());
        let anns_own = members.is_own(&Participant::Agent(anns), ann);
        assert_eq!(anns_own.unwrap_err().code, Code::Busy);
        assert!(!hears(Participant::Agent(anns), owner));
        members.is_for(anns, Some(ann), &[], false);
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

    /// A member is told who changes the machine's own by the machine's
    /// name, as it is now: a machine renamed names its new one.
    #[test]
    fn a_refusal_names_the_machine_as_it_is_called_now() {
        let (owner, ann) = (PersonId::new(), PersonId::new());
        let found = crate::Named {
            name: "arc".to_owned(),
            icon: "desktop".into(),
        };
        let (name, named) = tokio::sync::watch::channel(found.clone());
        let members = Members::of(owner).named_by(Some(named));
        members.read_as(BTreeMap::from([(owner, Role::Admin), (ann, Role::Member)]));
        let refused = |words: &str| Err(Refusal::forbidden(words));
        let ann = Participant::Person(ann);
        let asked = || members.allows(&ann, Right::Administer, false);
        assert_eq!(
            asked(),
            refused("Only the owner or an admin of arc changes this.")
        );
        name.send_replace(crate::Named {
            name: "studio".to_owned(),
            ..found
        });
        assert_eq!(
            asked(),
            refused("Only the owner or an admin of studio changes this.")
        );
    }

    /// A capped caller is told the owner's own is the owner's, and the
    /// machine's own an admin's.
    #[test]
    fn a_capped_caller_is_told_whose_it_is() {
        let words = |refused: Result<(), Refusal>| refused.unwrap_err().message;
        let owners = words(not_as_owner(true, "notes.admin"));
        assert!(
            owners.ends_with(": notes.admin is the owner's."),
            "{owners}"
        );
        let admins = words(at_most_member(true, Right::Administer, "notes.admin"));
        assert!(admins.ends_with(": notes.admin is an admin's."), "{admins}");
        assert_eq!(not_as_owner(false, "notes.admin"), Ok(()));
    }

    /// The owner's own is theirs alone: an admin, a member and an Agent
    /// of theirs are refused it, and so is the owner's Agent once another
    /// Person, an admin too, or an Agent not known wrote to its Task.
    #[test]
    fn only_the_owner_acts_as_the_owner() {
        let (owner, admin, ann, network) = (
            PersonId::new(),
            PersonId::new(),
            PersonId::new(),
            PersonId::new(),
        );
        let members = Members::of(owner);
        members.also_named(vec![network]);
        let (owners, admins, unknown) = (AgentId::new(), AgentId::new(), AgentId::new());
        let (by_admin, by_ann, by_unknown) = (AgentId::new(), AgentId::new(), AgentId::new());
        members.is_for(owners, Some(owner), &[network], false);
        members.is_for(admins, Some(admin), &[], false);
        members.is_for(by_admin, Some(owner), &[admin], false);
        members.is_for(by_ann, Some(owner), &[ann], false);
        members.is_for(by_unknown, Some(owner), &[], true);
        let as_owner = |participant: Participant| {
            let person = members.own_to(&participant, Right::Write, false)?;
            members.as_owner(person)
        };
        // The owner alone: an Agent whose Person is not known acts for them.
        assert_eq!(as_owner(Participant::Agent(unknown)), Ok(()));

        let roles = [
            (owner, Role::Admin),
            (admin, Role::Admin),
            (ann, Role::Member),
        ];
        members.read_as(BTreeMap::from(roles));
        // The owner, by either name, and their Agent in a Task they alone
        // wrote to, by either name.
        assert_eq!(as_owner(Participant::Person(owner)), Ok(()));
        assert_eq!(as_owner(Participant::Person(network)), Ok(()));
        assert_eq!(as_owner(Participant::Agent(owners)), Ok(()));
        // An admin as a member, and their Agent.
        for refused in [
            Participant::Person(admin),
            Participant::Person(ann),
            Participant::Agent(admins),
        ] {
            let refusal = Err(Refusal::forbidden(ONLY_THE_OWNER));
            assert_eq!(as_owner(refused), refusal, "{refused:?}");
        }
        // The owner's Agent in a Task another wrote to, an admin too, or
        // an Agent not known: `own_to` refuses it.
        for refused in [by_admin, by_ann, by_unknown].map(Participant::Agent) {
            let refusal = as_owner(refused).unwrap_err();
            assert_eq!(refusal.code, crate::Code::Forbidden, "{refused:?}");
            assert_ne!(refusal.message, ONLY_THE_OWNER, "{refused:?}");
        }
        // An Agent whose Person is not known says so, and a machine is
        // no Person.
        let unknown = as_owner(Participant::Agent(unknown)).unwrap_err();
        assert_ne!(unknown.message, ONLY_THE_OWNER);
        let machine = as_owner(Participant::Machine(DeviceId::new()));
        assert_eq!(machine, Err(only_marked_for_a_machine()));
    }

    #[test]
    fn a_record_names_the_member_a_change_acts_for() {
        let (owner, ann, network) = (PersonId::new(), PersonId::new(), PersonId::new());
        let members = Members::of(owner);
        members.also_named(vec![network]);
        let (anns, mixed, unknown) = (AgentId::new(), AgentId::new(), AgentId::new());
        let member_of = |participant| members.member_of(&participant);
        // A Person by the name this machine knows them by.
        assert_eq!(member_of(Participant::Person(network)), Some(owner));
        assert_eq!(member_of(Participant::Machine(DeviceId::new())), None);
        // The owner alone: an Agent learned of by no module acts for them.
        assert_eq!(member_of(Participant::Agent(unknown)), Some(owner));

        members.read_as(BTreeMap::from([(owner, Role::Admin), (ann, Role::Member)]));
        members.is_for(anns, Some(ann), &[], false);
        members.is_for(mixed, Some(owner), &[ann], false);
        assert_eq!(member_of(Participant::Agent(anns)), Some(ann));
        // The owner began it and Ann wrote: it stands as Ann does.
        assert_eq!(member_of(Participant::Agent(mixed)), Some(ann));
        // Two members: one whose Person is not known names no one.
        assert_eq!(member_of(Participant::Agent(unknown)), None);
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

    #[test]
    fn a_task_not_the_owner_s_own_names_its_persons_as_each_machine_knows_them() {
        let (owner, ann, network) = (PersonId::new(), PersonId::new(), PersonId::new());
        let members = Members::of(owner);
        members.read_as(BTreeMap::from([(owner, Role::Admin), (ann, Role::Member)]));
        members.also_named(vec![network]);
        // Who began it first, then who else wrote, once each; the owner by
        // the network's name, which each of its machines reads as theirs.
        let shared = AgentId::new();
        members.is_for(shared, Some(ann), &[owner, ann], false);
        assert_eq!(
            members.persons_of(shared, None),
            Some(bare(&[ann, network]))
        );
        // One whose beginner is not known names none.
        let nameless = AgentId::new();
        members.is_for(nameless, None, &[ann], false);
        assert_eq!(members.persons_of(nameless, None), None);
        assert_eq!(members.persons_of(AgentId::new(), None), None);
    }

    #[test]
    fn an_agent_of_another_machine_stands_no_higher_than_the_persons_named_nor_one_not_known() {
        let (owner, ann, bo, network) = (
            PersonId::new(),
            PersonId::new(),
            PersonId::new(),
            PersonId::new(),
        );
        let may = |members: &Members, agent, right| {
            members.allows(&Participant::Agent(agent), right, true)
        };
        // One member: one not known stands as the owner, and so does one
        // named the owner. One for a Person who is no member is refused.
        let alone = Members::of(owner);
        let owners = AgentId::new();
        assert_eq!(alone.judge(owners, &bare(&[owner])), Ok(()));
        assert_eq!(may(&alone, owners, Right::Administer), Ok(()));
        let anns = AgentId::new();
        let refused = alone.judge(anns, &bare(&[ann])).unwrap_err();
        assert_eq!(refused.code, Code::Forbidden);
        assert_eq!(
            refused.message,
            "This Agent works for a Person who is no member of this machine."
        );
        // The limit: a list emptied by the machine that named it is not
        // seen, and stands as one not known, here the owner.
        let emptied = AgentId::new();
        assert_eq!(alone.judge(emptied, &[]), Ok(()));
        assert_eq!(may(&alone, emptied, Right::Administer), Ok(()));

        // More members: one not known stands as a member.
        let team = Members::of(owner);
        let roles = [
            (owner, Role::Admin),
            (ann, Role::Member),
            (bo, Role::Viewer),
        ];
        team.read_as(BTreeMap::from(roles));
        let unnamed = AgentId::new();
        assert!(may(&team, unnamed, Right::Administer).is_err());
        assert_eq!(may(&team, unnamed, Right::Write), Ok(()));
        // The owner named: no higher than that. Its own, to read, is the
        // owner's; to change, nobody's.
        let owners = AgentId::new();
        assert_eq!(team.judge(owners, &bare(&[owner])), Ok(()));
        assert!(may(&team, owners, Right::Administer).is_err());
        assert_eq!(may(&team, owners, Right::Write), Ok(()));
        let own = |agent, right| team.own_to(&Participant::Agent(agent), right, true);
        assert_eq!(own(owners, Right::Read), Ok(owner));
        assert!(own(owners, Right::Write).is_err());
        // Ann on both machines stands as she does here.
        let anns = AgentId::new();
        assert_eq!(team.judge(anns, &bare(&[ann])), Ok(()));
        assert_eq!(may(&team, anns, Right::Write), Ok(()));
        assert_eq!(own(anns, Right::Read), Ok(ann));
        // Whose turn it is names no one as who began its Task.
        assert_eq!(team.beginner_of(anns), None);
        // Bo, a viewer, among them: it reads, and changes nothing.
        let shared = AgentId::new();
        assert_eq!(team.judge(shared, &bare(&[owner, bo])), Ok(()));
        assert_eq!(may(&team, shared, Right::Read), Ok(()));
        assert!(may(&team, shared, Right::Write).is_err());
        // His turn first, and a word of another's after it: his role stays.
        let his = AgentId::new();
        assert_eq!(team.judge(his, &bare(&[bo, ann])), Ok(()));
        assert_eq!(team.judge(his, &bare(&[ann])), Ok(()));
        assert!(may(&team, his, Right::Write).is_err());
        // The limit: Bo left out stands as one not known, and no lower.
        let shortened = AgentId::new();
        assert_eq!(team.judge(shortened, &bare(&[owner])), Ok(()));
        assert_eq!(may(&team, shortened, Right::Write), Ok(()));
        // One no member among them is refused, whoever else is.
        let strangers = AgentId::new();
        assert!(
            team.judge(strangers, &bare(&[owner, PersonId::new()]))
                .is_err()
        );
        // The network's name of the owner names the owner here.
        team.also_named(vec![network]);
        let by_network = AgentId::new();
        assert_eq!(team.judge(by_network, &bare(&[network])), Ok(()));
        assert_eq!(team.own(&Participant::Agent(by_network)), Ok(owner));
        // By no name with a root, as the owner's record has none (#2771).
        let rooted = [away::Named {
            person: network,
            root: Some("another network's".into()),
        }];
        assert!(team.judge(AgentId::new(), &rooted).is_err());
    }
}
