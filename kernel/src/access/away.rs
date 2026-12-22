//! Which Agents of a machine reach the owner's other machines, and how
//! one of them stands on the machine it reaches.

use super::Members;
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
    pub(crate) fn persons_of(&self, agent: AgentId) -> Option<Vec<PersonId>> {
        let (began, wrote) = {
            let acting = self.read_acting();
            let acting = acting.get(&agent)?;
            (acting.started?, acting.wrote.clone())
        };
        let owner = self.owner_as_named();
        let known = |person: PersonId| match self.is_owner(person) {
            true => owner,
            false => person,
        };
        let wrote = wrote.into_iter().filter(|person| *person != began);
        Some(std::iter::once(began).chain(wrote).map(known).collect())
    }

    /// Takes `agent`, an Agent of another machine of the network, as one
    /// whose Task is for `persons`, as that machine named them
    /// ([`Members::persons_of`]): first who began it. Refused where one
    /// of them is no member here. Otherwise it stands as the lowest of
    /// them, and never above an Agent whose Person is not known here, as
    /// it would stand had none been named: the names only lower its role.
    /// Whose own it reads is who began its Task, as on its own machine,
    /// and it changes no Person's own (`Members::own_to`). The machine
    /// that named them is trusted for whom it left out, as its key speaks
    /// for the owner's own already. None named leaves it as it stands.
    pub(crate) fn judge(&self, agent: AgentId, persons: &[PersonId]) -> Result<(), Refusal> {
        let Some((began, wrote)) = persons.split_first() else {
            return Ok(());
        };
        if !persons.iter().all(|person| self.has(*person)) {
            return Err(Refusal::forbidden(format!(
                "This Agent works for a Person who is no member of {}.",
                self.called()
            )));
        }
        self.acts_for(agent, Some(*began), wrote, true);
        Ok(())
    }
}
