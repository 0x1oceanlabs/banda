//! Which Agents of a machine reach the owner's other machines, and how
//! one of them stands on the machine it reaches.

use super::{Carried, Members};
use crate::{AgentId, Participant, PersonId, Refusal};

impl Members {
    /// Whether what `agent` asks goes to the owner's other machines: it
    /// stands as this machine's owner ([`Members::stands_as`]), and each
    /// Person known who wrote in its Task is the owner. Those machines take
    /// an Agent of this one for the owner's, so one of another member's
    /// reaches none of them, as an Agent never has more than its Person
    /// (ADR 0179, decision 10). A writer not known here, as another
    /// Project's Agent that answered, closes nothing: its words run with
    /// the reader's rights (ADR 0166, decision 7).
    pub(crate) fn crosses(&self, agent: AgentId) -> Result<(), Refusal> {
        // Before `acting` is held, which this reads too.
        let stands = self.stands_as(&Participant::Agent(agent));
        let began = stands.is_some_and(|person| self.is_owner(person));
        let wrote = (self.read_acting().get(&agent))
            .is_none_or(|acting| (acting.wrote.iter()).all(|person| self.is_owner(*person)));
        match began && wrote {
            true => Ok(()),
            false => Err(Refusal::forbidden(
                "This Agent cannot reach other machines: its work was started or written in by \
                 someone other than this machine's owner. For work on another machine, the owner \
                 starts anew.",
            )),
        }
    }

    /// The Persons `agent`'s Task is for, as another machine of the
    /// network knows them, to name in what it carries there (ADR 0166,
    /// decision 6, amended 2026-12-22): who began it, then each other
    /// who wrote in it. The owner goes by the network's name, which each
    /// of its machines reads as its own owner (ADR 0179, decision 8). None
    /// where who began it is not known. A writer not known here is not
    /// named: its words run with the reader's rights (ADR 0166, decision 7).
    /// Each with the root of the network that brought them here, where
    /// one did (#2771).
    pub(crate) fn persons_of(&self, agent: AgentId) -> Option<Vec<Named>> {
        let (began, wrote) = {
            let acting = self.read_acting();
            let acting = acting.get(&agent)?;
            (acting.started?, acting.wrote.clone())
        };
        let wrote = wrote.into_iter().filter(|person| *person != began);
        let persons = std::iter::once(began).chain(wrote);
        Some(persons.map(|person| self.as_named(person)).collect())
    }

    /// Who began `agent`'s Task, as [`Members::persons_of`] names them,
    /// whoever else wrote in it; none where that is not known
    /// ([`Members::stands_as`]).
    pub(crate) fn began(&self, agent: AgentId) -> Option<Named> {
        let began = self.stands_as(&Participant::Agent(agent))?;
        Some(self.as_named(began))
    }

    /// `person` as another machine of the network knows them.
    fn as_named(&self, person: PersonId) -> Named {
        let owner = self.is_owner(person).then(|| self.owner_as_named());
        Named {
            person: owner.unwrap_or(person),
            root: self.root_of(person),
        }
    }

    /// The root of the network that brought `person` here, by the Person
    /// their name names; none for the owner and for an ID this machine
    /// made.
    fn root_of(&self, person: PersonId) -> Option<String> {
        self.about_of(self.named(person))
            .and_then(|about| about.root)
    }

    /// Takes `agent`, an Agent of another machine of the network, as one
    /// whose Task is for `persons`, as that machine named them
    /// ([`Members::persons_of`]): first who began it. Refused where one
    /// of them is no member here, or is one by another root: the root of
    /// the network that brought them, or none on both sides (#2771).
    /// Otherwise it stands as the lowest of
    /// them, and never above an Agent whose Person is not known here, as
    /// it would stand had none been named: the names only lower its role.
    /// Whose own it reads is who began its Task, as on its own machine,
    /// and it changes no Person's own (`Members::own_to`). The machine
    /// that named them is trusted for whom it left out, as its key speaks
    /// for the owner's own already. None named leaves it as it stands.
    pub(super) fn judge(&self, agent: AgentId, persons: &[Named]) -> Result<(), Refusal> {
        let Some((began, wrote)) = persons.split_first() else {
            return Ok(());
        };
        self.has_each(persons)?;
        let wrote: Vec<PersonId> = wrote.iter().map(|named| named.person).collect();
        self.acts_for(agent, Some(began.person), &wrote, true);
        Ok(())
    }

    /// Refused where one of `persons` is no member here.
    fn has_each(&self, persons: &[Named]) -> Result<(), Refusal> {
        match persons.iter().all(|named| self.has_named(named)) {
            true => Ok(()),
            false => Err(self.no_member()),
        }
    }

    /// The refusal of an Agent whose Task is for one who is no member here.
    pub(crate) fn no_member(&self) -> Refusal {
        Refusal::forbidden(format!(
            "This Agent works for a Person who is no member of {}.",
            self.called()
        ))
    }

    /// Whether `named` is a member here, by the root that machine has.
    fn has_named(&self, named: &Named) -> bool {
        self.has(named.person) && self.root_of(named.person) == named.root
    }

    /// Takes `agent`, whose word another machine of the network brought as
    /// `carried`: judged by the Persons it names ([`Members::judge`]). One
    /// that says who began its Task keeps the role of one whose Person is
    /// not known, and is refused for whom it names all the same.
    pub(crate) fn takes(&self, agent: AgentId, carried: &Carried) -> Result<(), Refusal> {
        match carried.began {
            None => self.judge(agent, &carried.persons),
            Some(_) => self.has_each(&carried.persons),
        }
    }

    /// Who began the Task of the Agent whose word is `carried`, as its
    /// machine says ([`Carried::began`]): a member here, or one who was;
    /// none for one this machine never had, and for a member by another
    /// root.
    pub(crate) fn said_to_begin(&self, carried: &Carried) -> Option<PersonId> {
        let began = carried.began.as_ref()?;
        let person = self.named(began.person);
        let (_, member) = self.stood(person)?;
        (!member || self.has_named(began)).then_some(person)
    }
}

/// A Person a carried word names, with the root of the network that
/// brought them, where one did (#2771): the host key that signed that
/// network's first entry, as the machine that says it has them. On the
/// wire one with none is a bare ID, as an engine that names Persons but
/// knows no roots reads and says it (`NAMES_PERSONS`); a word that names a
/// root goes only to a machine that speaks `ROOTS`.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(from = "NamedPerson", into = "NamedPerson")]
pub(crate) struct Named {
    pub(crate) person: PersonId,
    pub(crate) root: Option<String>,
}

/// A Person a carried word names, as it is said: a bare ID, or with the
/// root of the network that brought them (#2771).
#[derive(Clone, serde::Serialize, serde::Deserialize, ts_rs::TS)]
#[serde(untagged)]
pub(crate) enum NamedPerson {
    Bare(PersonId),
    Rooted { person: PersonId, root: String },
}

impl From<NamedPerson> for Named {
    fn from(said: NamedPerson) -> Named {
        match said {
            NamedPerson::Bare(person) => Named { person, root: None },
            NamedPerson::Rooted { person, root } => Named {
                person,
                root: Some(root),
            },
        }
    }
}

impl From<Named> for NamedPerson {
    fn from(Named { person, root }: Named) -> NamedPerson {
        match root {
            None => NamedPerson::Bare(person),
            Some(root) => NamedPerson::Rooted { person, root },
        }
    }
}
