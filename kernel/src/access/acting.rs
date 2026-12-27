//! Whom an Agent acts for, and so what it stands as (#3374).

use super::{Members, Role, unread};
use crate::{AgentId, PersonId, Refusal};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::Ordering;

/// Whom an Agent works for (#3374, #5369): the Person whose turn it works
/// on, the one who began its subject, once known, and the others who wrote
/// to it. The Agent has rights while the first is a member, and no more
/// than the lowest role among them all.
#[derive(Debug, Default)]
pub(super) struct Acting {
    /// Whose turn it works on, as the latest read says it; none where that
    /// is who began the subject.
    now: Option<PersonId>,
    /// Which read said so ([`Members::asks`]): one before it changes
    /// nothing of whose turn it is.
    asked: u64,
    started: Option<PersonId>,
    wrote: BTreeSet<PersonId>,
    /// An Agent whose Person is not known wrote into it, as a Harness
    /// process's shells: it stands as such an Agent does.
    unknown: bool,
    /// One more may have written to it whom nothing says any more. It stands
    /// as where one not known did, but on a machine that never had another
    /// member: there it was that one.
    pub(super) lost: bool,
    /// Its pass names no Task ([`Members::names_no_subject`]).
    no_subject: bool,
    /// The latest read that failed. Until a later one ends well, whose turn
    /// it is and who wrote may be others'.
    failed: u64,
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

impl Acting {
    /// Whether the latest read of it failed.
    fn unread(&self) -> bool {
        self.failed > self.asked
    }

    /// The Person it works for now, once known.
    pub(super) fn person(&self) -> Option<PersonId> {
        self.now.or(self.started)
    }

    /// Every Person known that it works for or whose words are in its
    /// subject: the one it works for now first, then who began it. One may
    /// be said twice.
    pub(super) fn persons(&self) -> impl Iterator<Item = PersonId> {
        let first = self.person().into_iter().chain(self.started);
        first.chain(self.wrote.iter().copied())
    }
}

impl Members {
    /// Says a read of whom an Agent works for begins: its number, for
    /// [`Members::acts_for`]. It is taken before the read, so one that ends
    /// late, of a turn before, is known as older.
    pub(crate) fn asks(&self) -> u64 {
        self.asked.fetch_add(1, Ordering::Relaxed) + 1
    }

    /// Whether no other than `whose` wrote to `agent`'s subject: one who
    /// did stays so. Refused as `busy` where the last read of who wrote
    /// failed.
    pub(super) fn alone(&self, agent: AgentId, whose: PersonId) -> Result<bool, Refusal> {
        let acting = self.read_acting();
        let Some(acting) = acting.get(&agent) else {
            return Ok(true);
        };
        if acting.unknown || !self.all(acting, |person| self.named(person) == whose) {
            return Ok(false);
        }
        match acting.unread() {
            true => Err(unread()),
            false => Ok(true),
        }
    }

    /// Whether each Person known whom `acting` is for is one that `is`, the
    /// one who began it too: known, or the one member there ever was. None
    /// where one it lost may have been another.
    pub(super) fn all(&self, acting: &Acting, is: impl Fn(PersonId) -> bool) -> bool {
        let only = || self.unknown().filter(|_| !self.some_left());
        let began = acting.started.or_else(only);
        began.is_some_and(&is) && acting.persons().all(is) && (!acting.lost || self.had_one())
    }

    /// The role an Agent stands as: none where the Person it works for now
    /// is no member, and else the lowest among the Persons its subject is
    /// for ([`Members::floor`]). One whose Person is not known stands as a
    /// member at most (#2813), and as its Person does where there is one
    /// member.
    pub(super) fn standing(&self, agent: AgentId) -> Option<Role> {
        self.standing_of(self.read_acting().get(&agent))
    }

    /// The role `agent` stands as in what is `person`'s: theirs, and no more
    /// than any other its subject is for.
    pub(super) fn standing_for(&self, agent: AgentId, person: PersonId) -> Option<Role> {
        let role = self.role_of(person)?;
        let acting = self.read_acting();
        let floor = (acting.get(&agent)).map_or(self.unknown_stands(), |acting| self.floor(acting));
        lower(Some(role), floor)
    }

    /// The role one whose subject is for `acting` stands as; one heard of
    /// by no module stands as one whose Person is not known.
    pub(super) fn standing_of(&self, acting: Option<&Acting>) -> Option<Role> {
        let Some(acting) = acting else {
            return self.unknown_stands();
        };
        if let Some(person) = acting.person() {
            self.role_of(person)?;
        }
        self.floor(acting)
    }

    /// The lowest role among those `acting`'s subject is for, whoever's
    /// turn it is: it only falls as another writes. One who was removed
    /// counts by the role they last had, a member's at most, so that they
    /// left raises no Agent and takes no other's rights (#5369); one this
    /// machine never had has none.
    fn floor(&self, acting: &Acting) -> Option<Role> {
        // One not known here, who wrote or began it, may be one who left.
        let unknown = || match self.had_one() {
            true => self.unknown_stands(),
            false if acting.no_subject => Some(Role::Viewer),
            false => Some(Role::Member),
        };
        let known = acting.persons().map(|person| self.role_or_last(person));
        let other = acting.started.is_none() || acting.unknown || acting.lost || acting.no_subject;
        (known.chain(other.then(unknown))).reduce(lower).flatten()
    }

    /// The role `person` has here, or, of one who was removed, the one they
    /// last had, a member's at most.
    fn role_or_last(&self, person: PersonId) -> Option<Role> {
        self.role_of(person).or_else(|| {
            let last = self.about_of(self.named(person))?.last?;
            lower(Some(last), Some(Role::Member))
        })
    }

    /// The role one whose Person is not known here stands as: the one
    /// member's, or a member's.
    fn unknown_stands(&self) -> Option<Role> {
        match self.unknown() {
            Some(owner) => self.role_of(owner),
            None => Some(Role::Member),
        }
    }

    /// Whether this machine has one member and never had another: whoever
    /// wrote, and whosever turn it is, is them.
    pub(crate) fn had_one(&self) -> bool {
        self.unknown().is_some() && !self.some_left()
    }

    /// Waits until this machine has, or had, another member.
    pub(crate) async fn another(&self) {
        let mut members = self.changes();
        while self.had_one() {
            // What it is asked of keeps who says it.
            let _ = members.changed().await;
        }
    }

    /// Whether one who was a member here is none now.
    fn some_left(&self) -> bool {
        (self.roots().into_keys())
            .any(|person| self.stood(person).is_some_and(|(_, member)| !member))
    }

    /// Says `agent`'s pass names no Task, as the one every shell of a Harness
    /// process shares: whichever Person's work a shell does, it calls by the
    /// same pass, so nothing says for whom. It reads, and changes nothing, on
    /// a machine that has another member, or ever had one, whose Task it may
    /// work on. Such a pass is of an Agent no Task has, so this lowers no
    /// Task's. Each hello with such a pass says it again, after a restart too.
    pub(crate) fn names_no_subject(&self, agent: AgentId) {
        let mut acting = (self.acting.write()).unwrap_or_else(|poisoned| poisoned.into_inner());
        acting.entry(agent).or_default().no_subject = true;
    }

    /// Whether `agent` only reads, as its pass names no Task.
    pub(super) fn only_reads(&self, agent: AgentId) -> bool {
        (self.read_acting().get(&agent)).is_some_and(|acting| acting.no_subject) && !self.had_one()
    }

    /// Says the read `asked` ([`Members::asks`]) of whom `agent` acts for
    /// failed: until a later one ends well, it changes no Person's own
    /// ([`Members::own_to`]).
    pub(crate) fn unread(&self, agent: AgentId, asked: u64) {
        let mut acting = (self.acting.write()).unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some(acting) = acting.get_mut(&agent) {
            acting.failed = acting.failed.max(asked);
        }
    }

    pub(super) fn read_acting(&self) -> std::sync::RwLockReadGuard<'_, BTreeMap<AgentId, Acting>> {
        (self.acting.read()).unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Whether the last read of whom `agent` acts for failed: whose turn
    /// it works on may be another's since.
    pub(super) fn is_unread(&self, agent: AgentId) -> bool {
        (self.read_acting().get(&agent)).is_some_and(Acting::unread)
    }

    /// The Person `agent` works for now, once known.
    pub(crate) fn acting_for(&self, agent: AgentId) -> Option<PersonId> {
        self.read_acting().get(&agent)?.person()
    }

    /// Whose `agent`'s Task is, who began it, as news of it goes by
    /// (#5302), whoever's turn it works on: where that is not known, the
    /// machine's one member's, and no one's once it has more.
    pub(crate) fn beginner_of(&self, agent: AgentId) -> Option<PersonId> {
        let began = (self.read_acting().get(&agent)).and_then(|acting| acting.started);
        began
            .map(|began| self.named(began))
            .or_else(|| self.unknown())
    }

    /// Whether who began `agent`'s Task was read: it stays so.
    pub(crate) fn knows_beginner(&self, agent: AgentId) -> bool {
        (self.read_acting().get(&agent)).is_some_and(|acting| acting.started.is_some())
    }

    /// Says whom `agent` works for, as the module that keeps its subject
    /// read it from what was written, by the read `asked`: whose turn it
    /// works on `now`, and who `started` the subject, where it knows; the
    /// Persons who `wrote` to it too; whether one whose Person is not
    /// known here wrote (`unknown`), and whether one more may have whom
    /// nothing says any more (`lost`). Whose turn it is goes by the latest
    /// read. The rest is added to what was said before in this run, so
    /// what the others allow only falls, and a read that ends late never
    /// raises it again: that role as it falls; none where it is as before.
    /// One heard of first stood as the Person who began it.
    pub(crate) fn acts_for(
        &self,
        agent: AgentId,
        asked: u64,
        [now, started]: [Option<PersonId>; 2],
        wrote: &[PersonId],
        [unknown, lost]: [bool; 2],
    ) -> Option<Option<Role>> {
        let [now, started] = [now, started].map(|one| one.map(|person| self.named(person)));
        let mut acting = (self.acting.write()).unwrap_or_else(|poisoned| poisoned.into_inner());
        let was = acting.entry(agent).or_insert_with(|| Acting {
            started,
            ..Acting::default()
        });
        let before = (self.floor(was), self.standing_of(Some(was)));
        if asked >= was.asked {
            (was.asked, was.now) = (asked, now);
        }
        was.started = was.started.or(started);
        was.wrote
            .extend(wrote.iter().map(|person| self.named(*person)));
        was.unknown |= unknown;
        was.lost |= lost;
        let after = (self.floor(was), self.standing_of(Some(was)));
        drop(acting);
        if after != before {
            // What it holds or was refused is asked again, as when a role
            // changes: a turn of another's can raise it too.
            self.moves.send_replace(());
        }
        // A starter named late can raise it: only a fall is said.
        let fell = after.0 != before.0 && lower(after.0, before.0) == after.0;
        fell.then_some(after.0)
    }
}
