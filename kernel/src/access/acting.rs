//! Whom an Agent acts for, and so what it stands as (#3374).

use super::{Members, Role, unread};
use crate::{AgentId, PersonId, Refusal};
use std::collections::{BTreeMap, BTreeSet};

/// Whom an Agent's subject is for (#3374): the Person who began it, once
/// known, and the others who wrote to it. The Agent stands as the lowest
/// role among them, which only falls.
#[derive(Debug, Default)]
pub(super) struct Acting {
    pub(super) started: Option<PersonId>,
    pub(super) wrote: BTreeSet<PersonId>,
    /// An Agent whose Person is not known wrote into it, as a Harness
    /// process's shells: it stands as such an Agent does.
    unknown: bool,
    /// The last read of who wrote failed: another may have written since.
    unread: bool,
}

/// The lower of two standings: none is below every role.
fn lower(one: Option<Role>, other: Option<Role>) -> Option<Role> {
    let rank = |role: Option<Role>| match role {
        None => 0,
        Some(Role::Viewer) => 1,
        Some(Role::Member) => 2,
        Some(Role::Admin) => 3,
    };
    if rank(other) < rank(one) { other } else { one }
}

impl Members {
    /// Whether no other than `whose` wrote to `agent`'s subject: one who
    /// did stays so. Refused as `busy` where the last read of who wrote
    /// failed.
    pub(super) fn alone(&self, agent: AgentId, whose: PersonId) -> Result<bool, Refusal> {
        let acting = self.read_acting();
        let Some(acting) = acting.get(&agent) else {
            return Ok(true);
        };
        let theirs = |person: &PersonId| self.named(*person) == whose;
        if acting.unknown || !acting.wrote.iter().all(theirs) {
            return Ok(false);
        }
        match acting.unread {
            true => Err(unread()),
            false => Ok(true),
        }
    }

    /// The role an Agent stands as: the lowest among the Persons its
    /// subject is for. One whose Person is not known stands as a member at most
    /// (#2813), and as its Person does where there is one member.
    pub(super) fn standing(&self, agent: AgentId) -> Option<Role> {
        self.standing_of(self.read_acting().get(&agent))
    }

    /// The role one whose subject is for `acting` stands as; one heard of
    /// by no module stands as one whose Person is not known.
    pub(super) fn standing_of(&self, acting: Option<&Acting>) -> Option<Role> {
        let Some(acting) = acting else {
            return self.unknown_stands();
        };
        let mut role = match acting.started {
            Some(person) => self.role_of(person),
            None => self.unknown_stands(),
        };
        if acting.unknown {
            role = lower(role, self.unknown_stands());
        }
        (acting.wrote.iter()).fold(role, |role, person| lower(role, self.role_of(*person)))
    }

    /// The role one whose Person is not known here stands as: the one
    /// member's, or a member's.
    fn unknown_stands(&self) -> Option<Role> {
        match self.unknown() {
            Some(owner) => self.role_of(owner),
            None => Some(Role::Member),
        }
    }

    /// Whether `agent` stands above one whose Person is not known here:
    /// what a read of whom it acts for that failed could have lowered.
    pub(crate) fn may_fall(&self, agent: AgentId) -> bool {
        let now = self.standing(agent);
        lower(now, self.unknown_stands()) != now
    }

    /// Says the read of whom `agent` acts for failed: until one ends
    /// well, it changes no Person's own ([`Members::own_to`]).
    pub(crate) fn unread(&self, agent: AgentId) {
        let mut acting = (self.acting.write()).unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some(acting) = acting.get_mut(&agent) {
            acting.unread = true;
        }
    }

    pub(super) fn read_acting(&self) -> std::sync::RwLockReadGuard<'_, BTreeMap<AgentId, Acting>> {
        (self.acting.read()).unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// The Person `agent` acts for, once known.
    pub(crate) fn acting_for(&self, agent: AgentId) -> Option<PersonId> {
        self.read_acting().get(&agent)?.started
    }

    /// Says whom `agent`'s subject is for, as the module that keeps it
    /// read it from what was written: `started`, who began it, where it
    /// knows; the Persons who `wrote` to it too; and whether one whose
    /// Person is not known here wrote (`unknown`). What it says is added
    /// to what was said before in this run, so the standing only falls,
    /// and a read that ends late never raises it again. Its standing as
    /// it falls; none where it stands as before. One heard of first stood
    /// as the Person who began it.
    pub(crate) fn acts_for(
        &self,
        agent: AgentId,
        started: Option<PersonId>,
        wrote: &[PersonId],
        unknown: bool,
    ) -> Option<Option<Role>> {
        let started = started.map(|person| self.named(person));
        let mut acting = (self.acting.write()).unwrap_or_else(|poisoned| poisoned.into_inner());
        let was = acting.entry(agent).or_insert_with(|| Acting {
            started,
            ..Acting::default()
        });
        let before = self.standing_of(Some(was));
        was.started = was.started.or(started);
        was.wrote
            .extend(wrote.iter().map(|person| self.named(*person)));
        was.unknown |= unknown;
        was.unread = false;
        let after = self.standing_of(Some(was));
        drop(acting);
        // A starter named late can raise it: only a fall is said.
        let fell = after != before && lower(after, before) == after;
        if fell {
            // What it holds is asked again, as when a role changes.
            self.falls.send_replace(());
        }
        fell.then_some(after)
    }
}
