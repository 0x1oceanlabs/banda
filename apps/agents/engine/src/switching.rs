//! A Thread moves to another account of its Harness (ADR 0078, decision 4):
//! `agents.switch` names the Harness entry it runs on from its next turn.
//! The turn that runs ends on the account it began on. The next one opens
//! the same session on the new account's process, whose sessions are kept
//! where every account of the Harness reads them; the old process lets go
//! of the Thread's (`Live::forget_elsewhere`).
//!
//! On another Harness the Thread takes on what a new Thread there starts
//! with, its models and their settings (ADR 0078, decision 5): the old
//! Harness's model means nothing to it, and its picker shows its own at
//! once, not after its first turn there. Its mode and plan are Banda's,
//! and stay.

use crate::model::{Fact, Offer, Settings, ThreadId};
use crate::{emit, sending, starters, store};
use banda_harnesses::{Harness, Harnesses};
use banda_kernel::{Call, Error, Fence, Participant, Refusal, Tx};
use rusqlite::Connection;

/// What a Thread takes on as it moves to another Harness: what a new
/// Thread on its entry starts with, and the fence as it stands.
pub struct Arriving {
    start: sending::Start,
    fence: Fence,
}

impl Arriving {
    /// What a Thread moving from entry `was` to `to` takes on: none on
    /// another account of the same Harness, whose session goes on with
    /// the Thread's settings (ADR 0078, decision 4).
    pub fn of(
        harnesses: &Harnesses,
        was: &str,
        to: &str,
        start: sending::Start,
        fence: Fence,
    ) -> Option<Self> {
        (!same_harness(harnesses, was, to)).then_some(Self { start, fence })
    }

    /// What a new Thread on `harness` starts with: read before the Thread
    /// moves there, or it would read its own offer as that Harness's.
    fn read(&self, tx: &mut Tx<'_>, harness: &str) -> Result<(Settings, Offer), Error> {
        crate::fresh(tx.sql(), harness, &self.start, &self.fence)
    }

    /// `thread`, now on its new entry, takes its offer and its options,
    /// as [`Arriving::read`] found them.
    fn take(
        &self,
        tx: &mut Tx<'_>,
        author: Participant,
        thread: ThreadId,
        (fresh, offer): (Settings, Offer),
    ) -> Result<(), Error> {
        if store::offer(tx.sql(), thread)? != offer {
            store::set_offer(tx.sql(), thread, &offer)?;
            emit(tx, author, thread, &Fact::ThreadOffered { thread, offer })?;
        }
        let before = store::settings(tx.sql(), thread)?;
        let settings = Settings {
            options: fresh.options,
            ..before
        };
        crate::full_access::configure(tx, author, thread, settings, &self.fence, None)
    }
}

/// Whether entries `a` and `b` are accounts of one Harness, as this
/// machine's list says.
pub fn same_harness(harnesses: &Harnesses, a: &str, b: &str) -> bool {
    let of = |id: &str| harnesses.find(id).map(|h| h.harness().to_owned());
    of(a) == of(b)
}

/// `author`, when a Person: only one moves a Task to another account. An
/// Agent asks them (`switch_asks.rs`).
pub fn by_person(author: Participant) -> Result<Participant, Refusal> {
    match author.agent() {
        Some(_) => Err(Refusal::forbidden(
            "Only a Person moves a Task to another account.",
        )),
        None => Ok(author),
    }
}

/// Whether `thread` may run on `to`: any Task on the machine's accounts,
/// and on a member's own only one that acts for them, as their sign-in
/// runs their Tasks alone (ADR 0179, decision 18).
pub fn serves(sql: &Connection, thread: ThreadId, to: &Harness) -> Result<bool, Error> {
    Ok(to.person.is_none() || starters::acts_for(sql, thread)? == to.person)
}

/// [`serves`], refused where it does not.
pub fn may_run(sql: &Connection, thread: ThreadId, to: &Harness) -> Result<(), Error> {
    match serves(sql, thread, to)? {
        true => Ok(()),
        false => Err(not_theirs(to).into()),
    }
}

/// [`serves`] of a new Task `call` starts on `to`, or of a run aside on
/// it: the Task acts for the Person who calls, or for an Agent's own
/// Task's Person.
pub async fn may_start(call: &Call, to: &Harness) -> Result<(), Refusal> {
    let Some(kept) = to.person else {
        return Ok(());
    };
    let person = match call.participant() {
        Participant::Agent(agent) => {
            (call.project())
                .read(move |sql| match store::thread_of(sql, agent)? {
                    Some(own) => starters::acts_for(sql, own),
                    None => Ok(None),
                })
                .await?
        }
        _ => call.person(),
    };
    (person == Some(kept))
        .then_some(())
        .ok_or_else(|| not_theirs(to))
}

fn not_theirs(to: &Harness) -> Refusal {
    Refusal::forbidden(format!(
        "{} is another Person's own account: a Task runs on the machine's accounts or on its own Person's.",
        to.name
    ))
}

/// [`may_run`] of `thread` on the entry it is on, as its turn opens.
pub fn may_open(tx: &mut Tx<'_>, harnesses: &Harnesses, thread: ThreadId) -> Result<(), Error> {
    let on = store::thread(tx.sql(), thread)?.and_then(|now| harnesses.find(&now.harness));
    on.map_or(Ok(()), |on| may_run(tx.sql(), thread, &on))
}

/// Moves `thread` from the entry `was`, as the caller found it, to
/// `to`, taking on what `arriving` says. A Thread already there
/// writes nothing; one that moved meanwhile is refused, so two windows do
/// not cross.
pub fn switch(
    tx: &mut Tx<'_>,
    author: Participant,
    thread: ThreadId,
    was: String,
    to: &Harness,
    arriving: Option<&Arriving>,
) -> Result<(), Error> {
    let harness = to.id.clone();
    let now = store::thread(tx.sql(), thread)?
        .ok_or_else(|| Refusal::not_found("There is no such Task."))?
        .harness;
    if now == harness {
        return Ok(());
    }
    if now != was {
        return Err(Refusal::conflict("The Task moved to another account meanwhile.").into());
    }
    may_run(tx.sql(), thread, to)?;
    let fresh = arriving.map(|a| a.read(tx, &harness)).transpose()?;
    store::switch(tx.sql(), thread, &harness)?;
    let fact = Fact::ThreadSwitched {
        thread,
        harness,
        was,
    };
    emit(tx, author, thread, &fact)?;
    match arriving.zip(fresh) {
        Some((arriving, fresh)) => arriving.take(tx, author, thread, fresh),
        None => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::ThreadSummary;
    use banda_kernel::{AgentId, PersonId};

    /// A Task `author` started, on the entry `fake`.
    fn task(sql: &Connection, author: Participant, agent: AgentId) -> ThreadId {
        let summary = ThreadSummary {
            kind: Default::default(),
            main: false,
            id: ThreadId::new(),
            harness: "fake".to_owned(),
            title: "Work".to_owned(),
            updated_at: 0,
            was: None,
            copy: None,
            plan: Vec::new(),
        };
        let settings = crate::model::Settings::default();
        store::insert_thread(sql, &summary, agent, author, &settings).unwrap();
        summary.id
    }

    /// A member's own account serves the Tasks that act for them, their
    /// Agents' too, and no other; the machine's serves every Task (ADR
    /// 0179, decision 18).
    #[test]
    fn a_members_own_account_serves_their_tasks_alone() {
        let sql = Connection::open_in_memory().unwrap();
        for migration in store::MIGRATIONS {
            sql.execute_batch(migration).unwrap();
        }
        let (ann, bo, anns_agent) = (PersonId::new(), PersonId::new(), AgentId::new());
        let hers = task(&sql, Participant::Person(ann), anns_agent);
        let her_agents = task(&sql, Participant::Agent(anns_agent), AgentId::new());
        let his = task(&sql, Participant::Person(bo), AgentId::new());
        let nobodys = task(&sql, Participant::Agent(AgentId::new()), AgentId::new());
        let machines = Harnesses::known().get("claude").unwrap();
        let own = Harness {
            person: Some(ann),
            ..machines.clone()
        };
        for thread in [hers, her_agents, his, nobodys] {
            assert!(serves(&sql, thread, &machines).unwrap());
        }
        assert!(serves(&sql, hers, &own).unwrap());
        assert!(serves(&sql, her_agents, &own).unwrap());
        assert!(!serves(&sql, his, &own).unwrap());
        assert!(!serves(&sql, nobodys, &own).unwrap());
        let refused = may_run(&sql, his, &own).unwrap_err();
        assert!(refused.to_string().contains("another Person's own account"));
    }
}
