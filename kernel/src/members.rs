//! The kernel's own `members.*`: who is a member of this machine and as
//! what (ADR 0179, decisions 1 and 3), and the fact `changed`, which says
//! each change in this machine's log: the log of its scope (ADR 0025),
//! not the Person's network log (ADR 0164), so the members are this
//! machine's alone. The members are those facts read through, into
//! [`Members`]; a machine whose log says none has its owner as its one
//! member, an admin, and says so as it first starts (decision 19).

use crate::access::{Members, Right, Role};
use crate::devices::NewMember;
use crate::methods::{Asks, Nothing, Reads};
use crate::project::{ModuleProject, Project};
use crate::projects::Own;
use crate::{AgentId, CommandId, Error, EventFilter, EventId, Participant, PersonId, Refusal};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use ts_rs::TS;
use uuid::Uuid;

crate::methods! {
    Members(Asked<'_>) as "MembersMethods" in "./" facts MembersFact {
        /// This machine's members, each with their role.
        call list(Nothing) -> Vec<Member>, Read;
        /// Gives a member another role. The Person who set the machine up
        /// stays its admin (ADR 0179, decision 22): the machine has one
        /// always. A Person comes in as a member by an
        /// invitation with a role (`network.invite`), not here. A
        /// Person's alone: no Agent changes who is a member (ADR 0179,
        /// decision 21).
        command role(SetRole) -> Member, Administer;
        /// Takes a member out of this machine: their devices are let in no
        /// more, and what they have open here ends at once, with the moves
        /// they have coming from other machines. The Person who set the
        /// machine up stays.
        command remove(RemoveMember) -> (), Administer;
        /// What this machine knows an ID by: the name it last had here,
        /// and whether it is a member's now or the owner's. Not found
        /// where it knows none by it. It says nothing of who holds that ID
        /// now (#5175).
        call known(KnownBy) -> Known, Administer, read;
        /// Frees the ID of a Person who is no member now of the network
        /// that first brought it, so the next one who comes in by it binds
        /// theirs (#5175): for a Person who set their Banda up anew. The
        /// door still refuses that ID from any other network, but by the
        /// invitation an admin lets it in by (`network.let_in`). What was
        /// written here under the ID stays under it. A member's now is
        /// refused, and the owner's. A Person's alone, as the other
        /// changes of members.
        command free(KnownBy) -> (), Administer;
        /// Names the caller here, as the others see them (ADR 0179,
        /// decision 23), again too: the window asks the owner once, in
        /// their first invitation of a member (#2771). An admin's, and a
        /// Person's alone, as the other changes of members.
        command name(NameSelf) -> Member, Administer;
    }
}

/// The most characters a member's name has, as an invitation gives it.
pub const MEMBER_NAME_MOST: usize = 40;

/// A member's name as it is kept: `name` without the blanks around it,
/// refused when nothing is left or it is longer than
/// [`MEMBER_NAME_MOST`] characters. The one rule of a name, whoever
/// gives it: an invitation or its Person.
pub fn member_name(name: &str) -> Result<&str, Refusal> {
    let name = name.trim();
    if name.is_empty() {
        return Err(Refusal::invalid("Give a name, as the others will see it."));
    }
    if name.chars().count() > MEMBER_NAME_MOST {
        return Err(Refusal::invalid(format!(
            "A name has at most {MEMBER_NAME_MOST} characters."
        )));
    }
    Ok(name)
}

/// What the kernel writes its facts of the members as, in this machine's
/// log: the prefix of its own methods, which no module takes.
pub(crate) const MEMBERS: &str = "members";

/// The kernel's one fact of this machine's members: one for each change,
/// its subject the Person's ID and its payload a [`MemberChanged`], its
/// author who made it.
pub const MEMBER_CHANGED: &str = "changed";

crate::facts! {
    /// What the kernel writes of this machine's members, as `members`.
    pub(crate) enum MembersFact in "./", version 1 {
        /// A Person's role or name changed, or they are no member.
        #[serde(rename = "changed")]
        Changed(MemberChanged),
    }
}

/// How many facts are read at once as the members are read through.
const PAGE: usize = 1000;

/// What the fact `changed` says: a Person, and their role now, or none
/// once they are no member; and the name the others see them by, where
/// the invitation that brought them gave one (ADR 0179, decision 1). A
/// fact from before names none. And the root of the network that brought
/// them, where their own Banda's did (#2771): the host key that signed its
/// first entry, which binds their ID, as a word another machine carries
/// for them names it too ([`Members::judge`]). None for an ID this
/// machine made, and in a fact from before: an engine from before passes
/// over it, as it passes over any field it does not know.
///
/// [`Members::judge`]: crate::access::Members::judge
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct MemberChanged {
    pub person: PersonId,
    pub role: Option<Role>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub(crate) root: Option<String>,
    /// An admin freed the ID, no member's now, of its root (#5175): the
    /// next fact that makes a member of it says its root anew. An engine
    /// from before passes over it, and keeps the first root.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[ts(optional, as = "Option<bool>")]
    pub(crate) freed: bool,
}

impl MemberChanged {
    /// `person` has `role` from now, or none, with no more said of them.
    fn of(person: PersonId, role: Option<Role>) -> MemberChanged {
        MemberChanged {
            person,
            role,
            name: None,
            root: None,
            freed: false,
        }
    }
}

/// A member of this machine.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Member {
    pub person: PersonId,
    pub role: Role,
    /// The name the others see them by, as the invitation that brought
    /// them gave it; none for the owner, and for a member from before.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub name: Option<String>,
    /// Who brought them, as the fact that first made them a member says
    /// its author; none for the owner, who was invited by nobody.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub invited_by: Option<PersonId>,
    /// Since when they are a member, in ms since the epoch, as that fact
    /// says it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "number")]
    pub since: Option<i64>,
    /// They are the machine's owner, whose engine this is and who made
    /// its Projects (ADR 0179, decision 19), and who stays its admin: no
    /// one changes their role or takes them out (decision 22). Left out
    /// for every other member.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[ts(optional, as = "Option<bool>")]
    pub owner: bool,
    /// It is the caller, as whom they stand here. Left out for every
    /// other member.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[ts(optional, as = "Option<bool>")]
    pub you: bool,
    /// What the caller may do on this machine ([`Members::may`]): the window offers what is here and no more
    /// (#2869). Said on the caller's row alone, and to a Person alone: an
    /// Agent's rights hang on its Project's trust too (ADR 0162).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(optional, as = "Option<Vec<Right>>")]
    pub may: Vec<Right>,
}

/// What a member's first fact says of them, and the name the last that
/// named them gave: kept beside their role, read through as it is.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct About {
    pub(crate) name: Option<String>,
    pub(crate) by: Option<PersonId>,
    pub(crate) since: Option<i64>,
    /// The root of the network that brought them, as the first fact ever
    /// says it ([`MemberChanged`]), or the first since an admin freed
    /// their ID: kept of one no member now too, with their name, so none
    /// comes in by their ID with another root (#2771).
    pub(crate) root: Option<String>,
    /// An admin freed their ID, and no one came in by it since (#5175).
    pub(crate) freed: bool,
    /// The role they have, or last had: kept of one no member now, whose
    /// words an Agent still has in its subject (#5369).
    pub(crate) last: Option<Role>,
    /// The fact that last made them no member, or a member again since: what
    /// they had waiting before it is over (#5369).
    pub(crate) anew: Option<EventId>,
}

impl About {
    /// What the fact `changed` by `author` at `at` that made its Person a
    /// member says of them: who brought them, where it was another
    /// Person, and when; with the `root` their ID has.
    fn first(
        changed: &MemberChanged,
        author: &Participant,
        at: i64,
        root: Option<String>,
    ) -> About {
        let by = match author {
            Participant::Person(by) if *by != changed.person => Some(*by),
            _ => None,
        };
        About {
            name: None,
            by,
            since: Some(at),
            root,
            freed: false,
            last: changed.role,
            anew: None,
        }
    }
}

/// Takes in what the fact `changed`, by `author`, with its `at` and `id` in the
/// log, says of its member: what their first fact says, and the name the last
/// gives.
fn took(
    about: &mut BTreeMap<PersonId, About>,
    changed: &MemberChanged,
    author: &Participant,
    (at, id): (i64, EventId),
) {
    let new = !about.contains_key(&changed.person);
    let kept = about.entry(changed.person).or_default();
    // The first fact ever says it, for good, but where an admin freed it:
    // the next that makes a member of it does.
    if new || kept.freed && changed.role.is_some() {
        kept.root.clone_from(&changed.root);
    }
    if changed.role.is_none() {
        (kept.by, kept.since, kept.anew) = (None, None, Some(id));
        kept.freed |= changed.freed;
        return;
    }
    // One no member until now: `since` is none.
    if kept.since.is_none() {
        *kept = About {
            anew: kept.anew.map(|_| id),
            ..About::first(changed, author, at, kept.root.take())
        };
    }
    kept.last = changed.role;
    if changed.name.is_some() {
        kept.name.clone_from(&changed.name);
    }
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

#[derive(Deserialize, TS, schemars::JsonSchema)]
struct KnownBy {
    person: PersonId,
}

/// What this machine knows an ID by, as `members.known` answers.
#[derive(Serialize, TS)]
struct Known {
    /// The name the machine last knew that ID by, as an invitation gave
    /// it: whoever brings the ID now may be another Person.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    name: Option<String>,
    /// A member has it now.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    #[ts(optional, as = "Option<bool>")]
    member: bool,
    /// It is the machine's owner's, by any name of theirs.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    #[ts(optional, as = "Option<bool>")]
    owner: bool,
}

#[derive(Deserialize, TS, schemars::JsonSchema)]
struct NameSelf {
    /// At most [`MEMBER_NAME_MOST`] characters, none blank.
    name: String,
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
    /// `participant`, a Person by the ID this machine has for them
    /// ([`Members::named`]).
    pub(crate) fn author_named(&self, participant: Participant) -> Participant {
        match participant {
            Participant::Person(person) => Participant::Person(self.named(person)),
            other => other,
        }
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
        let (mut roles, mut about, mut after, mut said) =
            (BTreeMap::new(), BTreeMap::new(), 0, false);
        let mut owner_since = None;
        loop {
            let page = machine.events_after(after, filter.clone(), PAGE).await?;
            let Some(last) = page.last() else { break };
            after = last.seq;
            for event in page {
                // A payload this engine cannot read is a later one's: it
                // is passed over, as an older engine passes over this.
                if let Ok(changed) = serde_json::from_value::<MemberChanged>(event.payload) {
                    said = true;
                    if self.is_owner(changed.person) {
                        owner_since.get_or_insert(event.at);
                    }
                    match changed.role {
                        Some(role) => drop(roles.insert(changed.person, role)),
                        None => drop(roles.remove(&changed.person)),
                    }
                    took(&mut about, &changed, &event.author, (event.at, event.id));
                }
            }
        }
        if !said {
            let (person, role) = self.first();
            let first = MemberChanged::of(person, Some(role));
            let author = Participant::Person(person);
            let said = say(machine, author, first.clone()).await?;
            took(&mut about, &first, &author, said);
            roles.insert(person, role);
        }
        // The owner is an admin whatever the facts say, as an engine
        // before decision 22 may have written them less (ADR 0179): the
        // machine is never shut to them, and always has an admin. Brought
        // by no one, since their first fact.
        let (owner, admin) = self.first();
        roles.insert(owner, admin);
        let kept = about.entry(owner).or_default();
        (kept.by, kept.since) = (None, owner_since.or(kept.since));
        self.change_about(|kept| *kept = about);
        self.read_as(roles);
        Ok(())
    }

    async fn list(&self, ask: Asked<'_>, _: Nothing) -> Result<Vec<Member>, Refusal> {
        let you = self.you(&ask.own.participant);
        Ok((self.every().into_iter())
            .map(|(person, role)| self.member(person, role, &you))
            .collect())
    }

    async fn role(&self, ask: Asked<'_>, set: SetRole) -> Result<Member, Refusal> {
        let you = self.you(&ask.own.participant);
        self.change(ask, set.person, Some(set.role)).await?;
        Ok(self.member(set.person, set.role, &you))
    }

    async fn remove(&self, ask: Asked<'_>, remove: RemoveMember) -> Result<(), Refusal> {
        self.change(ask, remove.person, None).await
    }

    async fn known(&self, _: Asked<'_>, KnownBy { person }: KnownBy) -> Result<Known, Refusal> {
        let person = self.named(person);
        let about = self.about_of(person).ok_or_else(|| unknown(person))?;
        Ok(Known {
            name: about.name,
            member: self.has(person),
            owner: self.is_owner(person),
        })
    }

    async fn free(&self, ask: Asked<'_>, KnownBy { person }: KnownBy) -> Result<(), Refusal> {
        let (_one, roles) = self.opened(&ask).await?;
        let person = self.named(person);
        if self.is_owner(person) {
            return Err(Refusal::forbidden(
                "This is the ID of the Person who set this machine up: it is always theirs.",
            ));
        }
        if roles.contains_key(&person) {
            return Err(Refusal::conflict(format!(
                "{person} is a member of this machine: take them out of it first."
            )));
        }
        let about = self.about_of(person).ok_or_else(|| unknown(person))?;
        if about.freed {
            return Ok(());
        }
        let changed = MemberChanged {
            freed: true,
            ..MemberChanged::of(person, None)
        };
        self.keep(ask.machine, ask.own.participant, changed, roles)
            .await
    }

    async fn name(&self, ask: Asked<'_>, NameSelf { name }: NameSelf) -> Result<Member, Refusal> {
        let name = member_name(&name)?;
        let (_one, roles) = self.opened(&ask).await?;
        let person = self.own(&ask.own.participant)?;
        // `opened` held the caller an admin.
        let role = Role::Admin;
        let changed = MemberChanged {
            name: Some(name.to_owned()),
            ..MemberChanged::of(person, Some(role))
        };
        self.keep(ask.machine, ask.own.participant, changed, roles)
            .await?;
        Ok(self.member(person, role, &self.you(&ask.own.participant)))
    }

    /// Who `caller` stands as here, and what they may do
    /// ([`Members::may`]).
    fn you(&self, caller: &Participant) -> Option<(PersonId, Vec<Right>)> {
        Some((self.own(caller).ok()?, self.may(caller)))
    }

    /// `person`, a member as `role`, as `you`, the caller, reads them: by
    /// their name, who brought them and since when, their invitation's
    /// by the name the machine knows that Person by, and on the caller's
    /// own row what that Person may do here.
    fn member(&self, person: PersonId, role: Role, you: &Option<(PersonId, Vec<Right>)>) -> Member {
        let yours = you.as_ref().filter(|(you, _)| *you == person);
        let about = self.about_of(person).unwrap_or_default();
        Member {
            person,
            role,
            name: about.name,
            invited_by: about.by.map(|by| self.named(by)),
            since: about.since,
            owner: self.is_owner(person),
            you: yours.is_some(),
            may: yours.map(|(_, may)| may.clone()).unwrap_or_default(),
        }
    }

    /// The members to change, one change at a time, each by its role, once
    /// the caller is an admin as it stands now, under the lock: a change
    /// meanwhile may have made them no admin.
    async fn opened(
        &self,
        ask: &Asked<'_>,
    ) -> Result<(tokio::sync::MutexGuard<'_, ()>, BTreeMap<PersonId, Role>), Refusal> {
        let one = self.changing.lock().await;
        self.allows(&ask.own.participant, crate::Right::Administer, false)?;
        Ok((one, self.every().into_iter().collect()))
    }

    /// Gives `person`, by any name of theirs, the role `to`, or takes them
    /// out with none: said in the machine's log, then taken here. One
    /// change at a time, as each reads the members the last left.
    async fn change(
        &self,
        ask: Asked<'_>,
        person: PersonId,
        to: Option<Role>,
    ) -> Result<(), Refusal> {
        let (_one, mut roles) = self.opened(&ask).await?;
        let person = self.named(person);
        let Some(was) = roles.get(&person).copied() else {
            return Err(Refusal::not_found(format!(
                "{person} is no member of this machine: a Person comes in by an invitation."
            )));
        };
        if Some(was) == to {
            return Ok(());
        }
        // So the machine always has an admin too (ADR 0179, decision 22).
        if self.is_owner(person) {
            return Err(Refusal::forbidden(
                "The Person who set this machine up stays its admin: no one changes their role \
                 or takes them out.",
            ));
        }
        match to {
            Some(role) => roles.insert(person, role),
            None => roles.remove(&person),
        };
        let changed = MemberChanged::of(person, to);
        self.keep(ask.machine, ask.own.participant, changed, roles)
            .await
    }

    /// Holds the invitation of `by` that let a device in at the door to what
    /// they may do now: with no `member`, to bring in a device of their own,
    /// which no viewer may (#3418). Takes in `member`, whom an admin's
    /// invitation with a role brought (ADR 0179, decision 15): said in the
    /// machine's log by that admin, then taken here. Refused where they are
    /// no admin now, or the log keeps nothing.
    pub(crate) async fn admit(
        &self,
        machine: Option<&Project>,
        by: PersonId,
        member: Option<NewMember>,
    ) -> Result<(), Refusal> {
        let not_taken_in =
            || Refusal::forbidden("This device could not be taken in: ask for a new invitation.");
        let _one = self.changing.lock().await;
        let by = Participant::Person(by);
        let Some(member) = member else {
            return (self.allows(&by, crate::Right::Write, false)).map_err(|_| not_taken_in());
        };
        self.allows(&by, crate::Right::Administer, false)?;
        let mut roles: BTreeMap<_, _> = self.every().into_iter().collect();
        // The port refuses an ID known here by another root (`Devices::members`);
        // this holds it where the members changed meanwhile, and says as
        // little of whom this machine knows.
        // One an admin freed binds the root it comes with (#5175).
        let known = self.about_of(self.named(member.person));
        if known.is_some_and(|known| !known.freed && known.root != member.root) {
            return Err(not_taken_in());
        }
        // By any name of theirs: the owner is not let in again by their
        // network's.
        if roles.contains_key(&self.named(member.person)) {
            return Err(Refusal::conflict(format!(
                "{} is a member of this machine already.",
                member.person
            )));
        }
        roles.insert(member.person, member.role);
        let changed = MemberChanged {
            name: member.name,
            root: member.root,
            ..MemberChanged::of(member.person, Some(member.role))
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
        let said = say(machine, author, changed.clone()).await?;
        self.change_about(|about| took(about, &changed, &author, said));
        self.read_as(roles);
        Ok(())
    }
}

/// Why `person`, an ID no Person was ever known by here, is not found.
fn unknown(person: PersonId) -> Refusal {
    Refusal::not_found(format!("This machine knows no Person by {person}."))
}

/// Says `changed` in `machine`'s log, and answers the `at` and the ID the
/// log gave it: what a member's `since` and `anew` are read from, now and
/// after a restart alike (#2904).
async fn say(
    machine: &Project,
    author: Participant,
    changed: MemberChanged,
) -> Result<(i64, EventId), Error> {
    let subject = changed.person.to_string();
    (machine.store())
        .write(MEMBERS, move |tx| {
            let said = tx.say(&MembersFact::Changed(changed), Some(&subject), author)?;
            Ok((said.at, said.id))
        })
        .await
}

/// Whom an Agent's subject is for (ADR 0179, decision 21; #3374): the
/// port the kernel asks at each call of the Agent's, and keeps the answer
/// in [`Members`]. The module that keeps those subjects answers it from
/// its own tables, which it alone writes, so what was written is the one
/// truth, after a restart too; the kernel names no module, as it takes
/// [`Copier`](crate::Copier).
#[async_trait::async_trait]
pub trait Starters: Send + Sync + 'static {
    /// The module whose tables say it.
    fn module(&self) -> &'static str;

    /// The subject `agent` works on, as `project` keeps it, and the Persons
    /// it is for: first the one it works for now, whose turn runs or ran
    /// last, then the one who began it, then each other who wrote to
    /// it, an Agent as the Persons of its own; none in place of one whose
    /// Person is not known here, as another Project's Agent. Then whether one
    /// more may have written to it whom nothing the module keeps says any
    /// more: true only lowers, and stays so while the engine runs. Such a one
    /// counts as one not known here wherever this machine has or had another
    /// member, and as its one Person where it never did. The subject is
    /// the one its pass names, if `subject` says it, else the one the
    /// module knows the Agent by, as an effect queued before a restart runs
    /// with no session of the Agent's; none at all where it keeps none.
    /// What a subject is, the module says: the kernel keeps its id and
    /// knows no more of it (ADR 0189).
    async fn acts_for(
        &self,
        project: &ModuleProject,
        agent: AgentId,
        subject: Option<Uuid>,
    ) -> Result<Option<(Uuid, Vec<Option<PersonId>>, bool)>, Error>;

    /// What the Agent whose `subject` it is may do fell to `now`, as
    /// someone of a lower role, or one not known here, wrote to it: none
    /// for one this machine never had. The module says so in it, in its own words,
    /// once.
    async fn fell(&self, project: &ModuleProject, subject: Uuid, now: Option<Role>) {
        let _ = (project, subject, now);
    }
}

/// How long a read of whom an Agent acts for may take: past it, it is as
/// one that failed.
pub(crate) const LEARNS_WITHIN: std::time::Duration = std::time::Duration::from_secs(2);

/// Has `members` learn whom `agent` acts for, by `subject` where its pass
/// names one, as `starters` reads it in `asked`, and that module say it
/// where the Agent's standing fell. Whether it was read: one that failed
/// or came late is kept as unread ([`Members::unread`]), and nothing is
/// said. An Agent with no subject is read well, and nothing learned.
pub(crate) async fn learned(
    members: &Members,
    starters: &dyn Starters,
    asked: &ModuleProject,
    agent: AgentId,
    subject: Option<Uuid>,
) -> bool {
    let Some(fell) = read(members, starters, asked, agent, subject).await else {
        return false;
    };
    if let Some((subject, now)) = fell {
        starters.fell(asked, subject, now).await;
    }
    true
}

/// [`learned`], with what is left to say: the subject whose standing fell
/// and the role it fell to, none where it did not. None at all where it was
/// not read.
pub(crate) async fn read(
    members: &Members,
    starters: &dyn Starters,
    asked: &ModuleProject,
    agent: AgentId,
    subject: Option<Uuid>,
) -> Option<Option<(Uuid, Option<Role>)>> {
    let ask = members.asks();
    let read = starters.acts_for(asked, agent, subject);
    let Ok(Ok(read)) = tokio::time::timeout(LEARNS_WITHIN, read).await else {
        members.unread(agent, ask);
        return None;
    };
    let Some((subject, persons, lost)) = read else {
        return Some(None);
    };
    let first = [0, 1].map(|at| persons.get(at).copied().flatten());
    let wrote = persons.get(2..).unwrap_or_default();
    let unknown = wrote.iter().any(Option::is_none);
    let wrote: Vec<PersonId> = wrote.iter().flatten().copied().collect();
    let fell = members.acts_for(agent, ask, first, &wrote, [unknown, lost]);
    Some(fell.map(|now| (subject, now)))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A member's root is the one their first fact names, none or one: a
    /// later fact gives none and changes none, so what binds their ID
    /// stays (#2771), once out and in again too: their ID is that root's
    /// for good.
    #[test]
    fn a_member_keeps_the_root_their_first_fact_names() {
        let (person, author) = (PersonId::new(), Participant::Person(PersonId::new()));
        let fact = |role, root: Option<&str>| MemberChanged {
            person,
            role,
            name: Some("Ann".into()),
            root: root.map(str::to_owned),
            freed: false,
        };
        let after = |facts: &[MemberChanged]| {
            let mut about = BTreeMap::new();
            for changed in facts {
                took(&mut about, changed, &author, (0, EventId::new()));
            }
            about.remove(&person).unwrap_or_default()
        };
        let root_after = |facts: &[MemberChanged]| after(facts).root;
        let (member, out) = (Some(Role::Member), None);
        assert_eq!(
            root_after(&[fact(member, None), fact(member, Some("k"))]),
            None
        );
        let kept = [fact(member, Some("k")), fact(member, Some("j"))];
        assert_eq!(root_after(&kept).as_deref(), Some("k"));
        let again = [fact(member, None), fact(out, None), fact(member, Some("k"))];
        assert_eq!(root_after(&again), None);
        let away = [fact(member, Some("k")), fact(out, None)];
        assert_eq!(root_after(&away).as_deref(), Some("k"));

        // Freed by an admin, it keeps that root, and the name, until the
        // next who comes in by it says theirs, for good again (#5175).
        let freed = MemberChanged {
            name: None,
            freed: true,
            ..fact(out, None)
        };
        let [in_as_k, gone] = away;
        let mut facts = vec![in_as_k, gone, freed];
        let kept = after(&facts);
        assert!(kept.freed && kept.since.is_none());
        let known = (kept.root.as_deref(), kept.name.as_deref());
        assert_eq!(known, (Some("k"), Some("Ann")));
        facts.push(fact(member, Some("j")));
        let kept = after(&facts);
        assert!(!kept.freed);
        assert_eq!(kept.root.as_deref(), Some("j"));
        facts.extend([fact(out, None), fact(member, Some("k"))]);
        assert_eq!(root_after(&facts).as_deref(), Some("j"));
    }

    /// Which fact last removed a member, or made them one again, is known by
    /// its own ID, as two may be of one time: none for one never removed.
    #[test]
    fn the_last_removal_or_coming_back_is_known_by_its_own_fact() {
        let (person, author) = (PersonId::new(), Participant::Person(PersonId::new()));
        let (member, viewer) = (Some(Role::Member), Some(Role::Viewer));
        let mut about = BTreeMap::new();
        let mut anew_by = |role| {
            let id = EventId::new();
            let changed = MemberChanged::of(person, role);
            took(&mut about, &changed, &author, (0, id));
            about[&person].anew.map(|anew| anew == id)
        };
        assert_eq!([member, viewer].map(&mut anew_by), [None, None]);
        let twice = [None, member, viewer, None, member].map(&mut anew_by);
        assert_eq!(twice, [true, true, false, true, true].map(Some));
    }

    /// Its readers name its kind by [`MEMBER_CHANGED`]: the kind its
    /// declaration writes.
    #[test]
    fn its_readers_name_the_kind_it_writes() {
        let changed = MembersFact::Changed(MemberChanged::of(PersonId::new(), None));
        let said = serde_json::to_value(changed).unwrap();
        assert_eq!(said["kind"], MEMBER_CHANGED);
    }

    /// A fact this engine writes, with a name and a root, reads on an
    /// engine from before either as the member it was: its `MemberChanged`
    /// passes over what it does not know, so the member keeps their role
    /// there (#2864), and their name on one that knows names, as a newer
    /// log does after a downgrade or a restore (#2771). Each `Before` is
    /// that engine's, copied as it was. One that frees an ID (#5175) reads
    /// as the Person out, as they were: that engine keeps the first root.
    #[test]
    fn an_older_engine_reads_a_member_with_a_name_and_a_root() {
        #[derive(Deserialize)]
        struct BeforeNames {
            person: PersonId,
            role: Option<Role>,
        }
        #[derive(Debug, PartialEq, Deserialize)]
        struct BeforeRoots {
            person: PersonId,
            role: Option<Role>,
            #[serde(default)]
            name: Option<String>,
        }
        let (person, role, name) = (PersonId::new(), Some(Role::Member), Some("Ann".to_owned()));
        let now = MemberChanged {
            person,
            role,
            name: name.clone(),
            root: Some("host key".into()),
            freed: true,
        };
        let payload = serde_json::to_value(&now).unwrap();
        let names: BeforeNames = serde_json::from_value(payload.clone()).unwrap();
        assert_eq!((names.person, names.role), (person, role));
        let roots: BeforeRoots = serde_json::from_value(payload.clone()).unwrap();
        assert_eq!(roots, BeforeRoots { person, role, name });
        assert_eq!(
            serde_json::from_value::<MemberChanged>(payload).unwrap(),
            now
        );
    }
}
