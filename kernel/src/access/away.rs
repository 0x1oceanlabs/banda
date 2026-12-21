//! Which Agents of a machine reach the owner's other machines.

use super::Members;
use crate::{AgentId, Participant, Refusal};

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
}
