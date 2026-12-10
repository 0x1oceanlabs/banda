//! The kernel's own `members.*`: who is a member of this machine and as
//! what (ADR 0179, decisions 1 and 3), and the fact `changed`, which says
//! each change in this machine's log: the log of its scope (ADR 0025),
//! not the Person's network log (ADR 0164), so the members are this
//! machine's alone. The members are those facts read through, into
//! [`Members`]; a machine whose log says none has its owner as its one
//! member, an admin, and says so as it first starts (decision 19).

use crate::access::{Members, Role};
use crate::devices::NewMember;
use crate::methods::{Asks, Nothing, Reads};
use crate::project::{ModuleProject, Project};
use crate::projects::Own;
use crate::{CommandId, Error, EventFilter, Participant, PersonId, Refusal};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use ts_rs::TS;
use uuid::Uuid;

crate::methods! {
    Members(Asked<'_>) as "MembersMethods" in "./" {
        /// This machine's members, each with their role.
        call list(Nothing) -> Vec<Member>, Read;
        /// Gives a member another role. The last admin stays one: the
        /// machine needs an admin. A Person comes in as a member by an
        /// invitation with a role (`network.invite`), not here. A
        /// Person's alone: no Agent changes who is a member (ADR 0179,
        /// decision 21).
        command role(SetRole) -> Member, Administer;
        /// Takes a member out of this machine: their devices are let in no
        /// more. The last admin stays.
        command remove(RemoveMember) -> (), Administer;
    }
}

/// What the kernel writes its facts of the members as, in this machine's
/// log: the prefix of its own methods, which no module takes.
pub(crate) const MEMBERS: &str = "members";

/// The kernel's one fact of this machine's members: one for each change,
/// its subject the Person's ID and its payload a [`MemberChanged`], its
/// author who made it.
pub const MEMBER_CHANGED: &str = "changed";

/// The version of [`MEMBER_CHANGED`]'s payload.
const VERSION: u32 = 1;

/// How many facts are read at once as the members are read through.
const PAGE: usize = 1000;

/// What the fact `changed` says: a Person, and their role now, or none
/// once they are no member.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct MemberChanged {
    pub person: PersonId,
    pub role: Option<Role>,
}

/// A member of this machine.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Member {
    pub person: PersonId,
    pub role: Role,
}

#[derive(Deserialize, TS, schemars::JsonSchema)]
struct SetRole {
    person: PersonId,
    role: Role,
}

#[derive(Deserialize, TS, schemars::JsonSchema)]
struct RemoveMember {
    person: PersonId,
}

/// Who asks of `members.*`, and the machine's log its changes are said
/// in: none on a kernel with no log of the machine's, which changes none.
pub(crate) struct Asked<'a> {
    pub(crate) own: Own<'a>,
    pub(crate) machine: Option<&'a Project>,
}

impl Asks for Asked<'_> {
    fn command_id(&self) -> Result<CommandId, Refusal> {
        self.own.command_id()
    }
}

impl Reads for Asked<'_> {
    fn strict(&self) -> bool {
        self.own.strict
    }

    fn method(&self) -> &str {
        self.own.method
    }
}

impl Members {
    /// The right a method of `members.*` needs, or `None`.
    pub(crate) fn right(name: &str) -> Option<crate::Right> {
        Self::method_right(name)
    }

    pub(crate) async fn call(
        &self,
        ask: Asked<'_>,
        name: &str,
        params: serde_json::Value,
    ) -> Result<serde_json::Value, Refusal> {
        self.dispatch(ask, name, params).await
    }

    /// Reads the members through from `machine`'s log. A log that says
    /// none has the owner as its one member, an admin, and says so first
    /// (ADR 0179, decision 19): an engine before this one reads past it.
    pub(crate) async fn read_from(&self, machine: &Project) -> Result<(), Error> {
        let filter = EventFilter {
            module: Some(MEMBERS.into()),
            subject: None,
            kinds: Some(vec![MEMBER_CHANGED.into()]),
        };
        let (mut roles, mut after, mut said) = (BTreeMap::new(), 0, false);
        loop {
            let page = machine.events_after(after, filter.clone(), PAGE).await?;
            let Some(last) = page.last() else { break };
            after = last.seq;
            for event in page {
                // A payload this engine cannot read is a later one's: it
                // is passed over, as an older engine passes over this.
                if let Ok(changed) = serde_json::from_value::<MemberChanged>(event.payload) {
                    said = true;
                    match changed.role {
                        Some(role) => roles.insert(changed.person, role),
                        None => roles.remove(&changed.person),
                    };
                }
            }
        }
        if !said {
            let (person, role) = self.first();
            let first = MemberChanged {
                person,
                role: Some(role),
            };
            say(machine, Participant::Person(person), first).await?;
            roles.insert(person, role);
        }
        // Facts it reads that leave no admin, as a later engine's might:
        // the owner stays one, so the machine is never shut to them.
        if !roles.values().any(|role| *role == Role::Admin) {
            let (person, role) = self.first();
            roles.insert(person, role);
        }
        self.read_as(roles);
        Ok(())
    }

    async fn list(&self, _: Asked<'_>, _: Nothing) -> Result<Vec<Member>, Refusal> {
        Ok(self.members())
    }

    async fn role(&self, ask: Asked<'_>, set: SetRole) -> Result<Member, Refusal> {
        let member = Member {
            person: set.person,
            role: set.role,
        };
        self.change(ask, set.person, Some(set.role)).await?;
        Ok(member)
    }

    async fn remove(&self, ask: Asked<'_>, remove: RemoveMember) -> Result<(), Refusal> {
        self.change(ask, remove.person, None).await
    }

    fn members(&self) -> Vec<Member> {
        (self.every().into_iter())
            .map(|(person, role)| Member { person, role })
            .collect()
    }

    /// Gives `person` the role `to`, or takes them out with none: said in
    /// the machine's log, then taken here. One change at a time, so two
    /// never leave the machine with no admin between them.
    async fn change(
        &self,
        ask: Asked<'_>,
        person: PersonId,
        to: Option<Role>,
    ) -> Result<(), Refusal> {
        let _one = self.changing.lock().await;
        // As it stands now, under the lock: a change meanwhile may have
        // made its caller no admin.
        self.allows(&ask.own.participant, crate::Right::Administer, false)?;
        let mut roles: BTreeMap<_, _> = self.every().into_iter().collect();
        let Some(was) = roles.get(&person).copied() else {
            return Err(Refusal::not_found(format!(
                "{person} is no member of this machine: a Person comes in by an invitation."
            )));
        };
        if Some(was) == to {
            return Ok(());
        }
        match to {
            Some(role) => roles.insert(person, role),
            None => roles.remove(&person),
        };
        if !roles.values().any(|role| *role == Role::Admin) {
            return Err(Refusal::conflict(
                "This machine needs an admin: make another member one first.",
            ));
        }
        let changed = MemberChanged { person, role: to };
        self.keep(ask.machine, ask.own.participant, changed, roles)
            .await
    }

    /// Takes in `member`, whom an admin's invitation with a role brought
    /// (ADR 0179, decision 15), as the device it came on is let in at the
    /// door: said in the machine's log by that admin, then taken here.
    /// Refused where they are no admin now, or the log keeps nothing.
    pub(crate) async fn admit(
        &self,
        machine: Option<&Project>,
        member: NewMember,
    ) -> Result<(), Refusal> {
        let _one = self.changing.lock().await;
        let by = Participant::Person(member.by);
        self.allows(&by, crate::Right::Administer, false)?;
        let mut roles: BTreeMap<_, _> = self.every().into_iter().collect();
        if roles.contains_key(&member.person) {
            return Err(Refusal::conflict(format!(
                "{} is a member of this machine already.",
                member.person
            )));
        }
        roles.insert(member.person, member.role);
        let changed = MemberChanged {
            person: member.person,
            role: Some(member.role),
        };
        self.keep(machine, by, changed, roles).await
    }

    /// Says `changed`, by `author`, in `machine`'s log, then takes the
    /// members as `roles`. Under [`Members::changing`].
    async fn keep(
        &self,
        machine: Option<&Project>,
        author: Participant,
        changed: MemberChanged,
        roles: BTreeMap<PersonId, Role>,
    ) -> Result<(), Refusal> {
        let machine = machine.ok_or_else(|| {
            Refusal::invalid(
                "This engine keeps no log of the machine's: its members do not change.",
            )
        })?;
        say(machine, author, changed).await?;
        self.read_as(roles);
        Ok(())
    }
}

/// Says `changed` in `machine`'s log, by `author`.
async fn say(machine: &Project, author: Participant, changed: MemberChanged) -> Result<(), Error> {
    let subject = changed.person.to_string();
    (machine.store())
        .write(MEMBERS, move |tx| {
            tx.emit(MEMBER_CHANGED, VERSION, Some(&subject), author, &changed)?;
            Ok(())
        })
        .await
}

/// Who started a Task (ADR 0179, decision 21): the port the kernel asks
/// once for each Agent, as its pass first comes, and keeps the answer in
/// [`Members`]. The module that keeps Tasks answers it from its own
/// tables, which it alone writes; the kernel names no module, as it takes
/// [`Copier`](crate::Copier).
#[async_trait::async_trait]
pub trait Starters: Send + Sync + 'static {
    /// The module whose tables say it.
    fn module(&self) -> &'static str;

    /// The Person the Task `thread` acts for, as `project` keeps it: the
    /// one who started it, or the Person of the Task whose Agent did. None
    /// for one it cannot say.
    async fn acts_for(&self, project: &ModuleProject, thread: Uuid) -> Option<PersonId>;
}
