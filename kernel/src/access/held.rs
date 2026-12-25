//! What a caller was let in to for as long as it lasts, a stream or a
//! subscription, and what ends it.

use super::{Members, Right, Role};
use crate::gates::{Gate, Opened, anothers};
use crate::{Participant, PersonId, Refusal};
use futures::future::OptionFuture;
use std::collections::BTreeMap;
use std::sync::Arc;

impl Members {
    /// What `participant` stands by, followed from now on.
    pub(super) fn stands(self: &Arc<Self>, participant: &Participant) -> Stands {
        Stands {
            members: self.clone(),
            participant: *participant,
            // Heard from before it is read, so no change falls between.
            changes: self.changes(),
            moves: self.moves.subscribe(),
            by: self.role_by(participant),
        }
    }

    /// What says when to ask again for what `participant` is refused: read
    /// before it is asked. None for an Agent, whose next turn may be another
    /// Person's.
    pub(crate) fn waits(self: &Arc<Self>, participant: &Participant) -> Option<Stands> {
        let agent = matches!(participant, Participant::Agent(_));
        (!agent).then(|| self.stands(participant))
    }

    /// What `participant` may do, as [`Members::allows`] decides it, held
    /// for as long as it lasts, and what an Agent opens behind its `gate`,
    /// where it has one ([`crate::gates`]): a stream is ([`Held::lost`]).
    pub(crate) fn hold(
        self: &Arc<Self>,
        participant: &Participant,
        right: Right,
        trusted: bool,
        gate: Option<Opened>,
    ) -> Result<Held, Refusal> {
        let stands = self.stands(participant);
        // Before it is asked, so a turn that starts between is asked it too.
        if let Some(gate) = &gate {
            gate.needs(right, trusted);
        }
        self.allows(participant, right, trusted)?;
        let whose = match gate {
            None if matches!(participant, Participant::Agent(_)) => self.stands_as(participant),
            _ => None,
        };
        Ok(Held {
            stands,
            right,
            trusted,
            gate,
            whose,
        })
    }
}

/// A right its caller was let in by, as [`Members::hold`] found it.
pub(crate) struct Held {
    stands: Stands,
    right: Right,
    trusted: bool,
    /// What stands before it, of an Agent whose subject is known.
    gate: Option<Opened>,
    /// Of an Agent with none, as a Harness process's shells, the Person it
    /// was let in as, if one: as the owner, while the machine has no other
    /// member. It is lost once the Agent stands as another, or as no one.
    whose: Option<PersonId>,
}

impl Held {
    /// Waits until its caller may do it no more, and says why. Whether the
    /// Project is trusted stays as it was found: trust taken back ends its
    /// Agents' sessions by itself.
    pub(crate) async fn lost(mut self) -> Refusal {
        loop {
            let by = &self.stands;
            if let Err(why) = (by.members).allows(&by.participant, self.right, self.trusted) {
                return why;
            }
            if let Some(whose) = self.whose {
                match by.members.own(&by.participant) {
                    Ok(now) if now == by.members.named(whose) => {}
                    Ok(_) => return anothers(),
                    Err(why) => return why,
                }
            }
            let gate = OptionFuture::from(self.gate.as_ref().map(|gate| gate.gate().over()));
            tokio::select! {
                biased;
                Some(why) = gate => return why,
                () = self.stands.changed() => {}
            }
        }
    }

    /// What stands before what it holds.
    pub(crate) fn gate(&self) -> Option<Arc<Gate>> {
        self.gate.as_ref().map(|gate| gate.gate().clone())
    }
}

/// The role a caller stands by, as [`Members::stands`] found it: the one
/// place that knows what moves it.
pub(crate) struct Stands {
    members: Arc<Members>,
    participant: Participant,
    by: Option<Role>,
    changes: tokio::sync::watch::Receiver<BTreeMap<PersonId, Role>>,
    moves: tokio::sync::watch::Receiver<()>,
}

impl Stands {
    /// Waits until the role its caller stands by is another: a change of
    /// another member says nothing to them. One that came since it was
    /// last read counts whatever it was: what was asked meanwhile may have
    /// been decided by a role that came and went.
    pub(crate) async fn changed(&mut self) {
        let mut moved = self.changes.borrow_and_update().has_changed();
        moved |= self.moves.borrow_and_update().has_changed();
        loop {
            let now = self.members.role_by(&self.participant);
            moved |= now != self.by;
            self.by = now;
            if moved {
                return;
            }
            // The members it holds keep who says either.
            tokio::select! {
                _ = self.changes.changed() => {}
                _ = self.moves.changed() => {}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{AgentId, Code};
    use futures::FutureExt;

    /// A right held is lost as the role it stands on no more gives it, an
    /// Agent's with its Person's (#3722), and not before.
    #[tokio::test]
    async fn a_held_right_is_lost_once_the_role_it_stands_on_falls() {
        let (owner, ann) = (PersonId::new(), PersonId::new());
        let members = Arc::new(Members::of(owner));
        let role = |role| members.read_as(BTreeMap::from([(owner, Role::Admin), (ann, role)]));
        role(Role::Admin);
        let anns = AgentId::new();
        members.is_for(anns, Some(ann), &[], false);
        let hold = |participant: Participant, right| {
            let held = members.hold(&participant, right, true, None).unwrap();
            Box::pin(held.lost())
        };
        let mut hers = hold(Participant::Person(ann), Right::Run);
        let mut its = hold(Participant::Agent(anns), Right::Administer);
        let mut reads = hold(Participant::Agent(anns), Right::Read);
        for held in [&mut hers, &mut its, &mut reads] {
            assert!(held.now_or_never().is_none());
        }
        role(Role::Member);
        assert!((&mut hers).now_or_never().is_none(), "a member runs too");
        // Ann, a member now, writes to a Task of an admin's Agent.
        let admins = AgentId::new();
        members.is_for(admins, Some(owner), &[], false);
        let mut lowered = hold(Participant::Agent(admins), Right::Administer);
        assert!((&mut lowered).now_or_never().is_none());
        members.is_for(admins, Some(owner), &[ann], false);
        assert!(lowered.now_or_never().is_some());
        assert_eq!(
            its.now_or_never().unwrap().message,
            "Only the owner or an admin of this machine changes this."
        );
        role(Role::Viewer);
        assert!(hers.now_or_never().is_some());
        assert!((&mut reads).now_or_never().is_none(), "a viewer reads");
        members.read_as(BTreeMap::from([(owner, Role::Admin)]));
        assert!(reads.now_or_never().is_some());
    }

    /// What an Agent whose Person is not known, as a Harness process's
    /// shells, had open as the machine's one member ends as another comes;
    /// what it opens after that stands as no one, and goes on.
    #[tokio::test]
    async fn what_was_open_as_the_one_member_ends_as_another_comes() {
        let (owner, ann, bo) = (PersonId::new(), PersonId::new(), PersonId::new());
        let members = Arc::new(Members::of(owner));
        let shell = Participant::Agent(AgentId::new());
        let hold = || {
            let held = members.hold(&shell, Right::Read, true, None).unwrap();
            Box::pin(held.lost())
        };
        let mut before = hold();
        assert!((&mut before).now_or_never().is_none());
        members.read_as(BTreeMap::from([(owner, Role::Admin), (ann, Role::Member)]));
        assert_eq!(before.now_or_never().unwrap().code, Code::Forbidden);
        let mut after = hold();
        assert!((&mut after).now_or_never().is_none());
        let three = [
            (owner, Role::Admin),
            (ann, Role::Member),
            (bo, Role::Viewer),
        ];
        members.read_as(BTreeMap::from(three));
        assert!(after.now_or_never().is_none());
    }

    /// The role a caller stands by changes with their own alone, an
    /// Agent's with its Person's (#3739): not as another member comes, nor
    /// where it is the same again before it is heard, but where it moved
    /// before the wait.
    #[tokio::test]
    async fn the_role_a_caller_stands_by_changes_with_their_own_alone() {
        let (owner, ann, bo) = (PersonId::new(), PersonId::new(), PersonId::new());
        let members = Arc::new(Members::of(owner));
        let roles = |role, more: &[(PersonId, Role)]| {
            let all = [(owner, Role::Admin), (ann, role)];
            members.read_as(all.iter().chain(more).copied().collect());
        };
        roles(Role::Viewer, &[]);
        let anns = AgentId::new();
        members.is_for(anns, Some(ann), &[], false);
        for participant in [Participant::Person(ann), Participant::Agent(anns)] {
            roles(Role::Viewer, &[]);
            let mut stands = members.stands(&participant);
            let mut waits = Box::pin(stands.changed());
            assert!((&mut waits).now_or_never().is_none());
            roles(Role::Viewer, &[(bo, Role::Member)]);
            assert!((&mut waits).now_or_never().is_none(), "another came");
            roles(Role::Member, &[]);
            roles(Role::Viewer, &[]);
            assert!((&mut waits).now_or_never().is_none(), "as before");
            roles(Role::Member, &[]);
            assert!(waits.now_or_never().is_some());
            assert!(stands.changed().now_or_never().is_none(), "said once");
            // It fell and rose while something was asked, which the fall
            // may have refused.
            roles(Role::Viewer, &[]);
            roles(Role::Member, &[]);
            assert!(stands.changed().now_or_never().is_some());
            assert!(stands.changed().now_or_never().is_none(), "said once");
        }
    }
}
