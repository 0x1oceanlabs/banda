//! What the machine kept for a member goes as they are removed (#4643):
//! their accounts, each removed and then signed out, and the GitHub token
//! they kept of their own. The kernel's outbox runs each, so one that does
//! not go is tried again, after a restart too, and holds up no other. And
//! the list is said to read otherwise as a member's role changes (#5526).

use super::*;
use crate::module::Removed;
use banda_kernel::{Effect, Event, EventFilter, Listener, Outcome, PersonId, Retry, Tx};
use serde_json::{Value, json};

/// The listener that hears it, as `app.toml` declares it.
pub(crate) const GONE_MEMBERS: &str = "gone-members";

/// The effect that removes one account of theirs, by its ID.
const REMOVE: &str = "remove_gone";

/// The effect that signs it out, once it is removed.
const SIGN_OUT: &str = "sign_out_gone";

/// How long a call that was let through may take to write what it keeps.
const CALLS_END: Duration = Duration::from_secs(1);

/// How often an effect of `kind` is tried: a removal until it goes, and a
/// sign-out for some minutes, as a Harness may not sign out at all.
pub(crate) fn tried(kind: &str) -> Retry {
    let (tries, longest) = match kind {
        REMOVE => (u32::MAX, 60),
        _ => (8, 300),
    };
    Retry::tries(tries).waiting(Duration::from_secs(2), Duration::from_secs(longest))
}

/// An account of a removed member, to let go of.
#[derive(Clone, Serialize, Deserialize)]
struct Leaving {
    account: String,
    person: PersonId,
    /// Who removed them.
    by: Participant,
}

impl Accounts {
    /// Lets go of what is kept for each Person `heard` says is a member no
    /// more: of their GitHub token at once, and of each account by an
    /// effect of its own.
    pub(crate) async fn let_go_of_gone(self: Arc<Self>, mut heard: Listener) {
        loop {
            let fact = match heard.next().await {
                Ok(Some(fact)) => fact,
                Ok(None) => return,
                Err(error) => {
                    tracing::warn!(%error, "removed members are heard of no more till Banda starts again");
                    return;
                }
            };
            let late = heard.late(&fact);
            if !late && !freed(&fact) {
                // A call of theirs the kernel let through before ends first,
                // and a new role, said before it holds, holds. Neither is
                // left from before a restart.
                tokio::time::sleep(CALLS_END).await;
            }
            let left = heard.prepare(|project| self.left_by(project, &fact, late));
            let left = match left.await {
                Ok(left) => left,
                Err(error) => {
                    tracing::warn!(%error, "what a removed member kept is not known");
                    return;
                }
            };
            let queued = heard.react(fact, move |tx, fact| {
                // What one may change of the list goes by their role.
                if !out(fact) {
                    tx.say(&Fact::ListChanged, None, fact.author)?;
                }
                (left.iter()).try_for_each(|one| tx.enqueue(REMOVE, &one.account, one))
            });
            if let Err(error) = queued.await {
                tracing::warn!(%error, "what a removed member kept is not let go of");
                return;
            }
        }
    }

    /// Forgets the GitHub token of whom `fact` says is a member no more, and
    /// answers the accounts kept for them, on or off, to let go of: one
    /// removed before too, as that does not sign it out. The owner, by
    /// any name of theirs, keeps all; so does one who is a member again,
    /// where the fact is heard `late`, after a restart.
    async fn left_by(
        &self,
        project: ModuleProject,
        fact: &Event,
        late: bool,
    ) -> Result<Vec<Leaving>, banda_kernel::Error> {
        let owners = |person| (project.known(person)).is_some_and(|(owner, ..)| owner);
        let Some(person) = gone(fact).filter(|person| !owners(*person)) else {
            return Ok(Vec::new());
        };
        if late && member_again(&project, person, fact.seq).await? {
            return Ok(Vec::new());
        }
        if let Ok(secrets) = self.secrets() {
            crate::github::let_go_own(&secrets, person);
        }
        let theirs = (self.harnesses.now().iter())
            .filter(|one| one.person == Some(person))
            .map(|one| Leaving {
                account: one.id.clone(),
                person,
                by: fact.author,
            })
            .collect();
        Ok(theirs)
    }

    /// Runs one of the effects above.
    pub(crate) async fn run_gone(&self, project: &ModuleProject, effect: &Effect) -> Outcome {
        let leaving = match serde_json::from_value::<Leaving>(effect.payload.clone()) {
            Ok(leaving) => leaving,
            Err(error) => return Outcome::Fail(error.to_string()),
        };
        // It may be taken out of the settings by hand meanwhile, or made
        // another's.
        let account = self.harnesses.find(&leaving.account);
        let Some(account) = account.filter(|one| one.person == Some(leaving.person)) else {
            return Outcome::Done;
        };
        let ran = match effect.kind.as_str() {
            REMOVE => self.remove_gone(project, leaving),
            SIGN_OUT => (self.end_sign_in(project, &account).await).map(|()| Outcome::Done),
            other => return Outcome::Fail(format!("harnesses runs no effect of kind {other}")),
        };
        ran.unwrap_or_else(|error| Outcome::Retry(error.message))
    }

    /// Removes the account `leaving` names as [`Accounts::remove_account`]
    /// removes one, also where the machine has no account on: its Tasks
    /// wait for the one it is of. Then it is told of, and to be signed out.
    fn remove_gone(&self, project: &ModuleProject, leaving: Leaving) -> Result<Outcome, Refusal> {
        let id = &leaving.account;
        self.cancel_sign_in(id);
        let to = self.removing(id, |profiles| profiles.remove_gone(id, leaving.by))?;
        self.hosts.let_go(project.id(), Some(id));
        Ok(Outcome::done_writing(move |tx: &mut Tx<'_>| {
            tell_removed(tx, leaving.by, &leaving.account, to.clone())?;
            tx.enqueue(SIGN_OUT, &leaving.account, &leaving)
        }))
    }

    /// Has the Harness of `account`, removed, end its sign-in, once the
    /// Tasks' processes heard it and no sign-in writes there. A turn that
    /// runs on it still may fail by it, as by a `sign_out`. One that does
    /// not sign out keeps it in the account's folder.
    async fn end_sign_in(&self, project: &ModuleProject, account: &Harness) -> Result<(), Refusal> {
        // A gateway has a key, gone with it, and no sign-in.
        if account.url.is_some() || !self.owning()?.alone(account) {
            return Ok(());
        }
        if self.cancel_sign_in(&account.id) {
            return Err(Refusal::conflict("Its sign-in is still ending."));
        }
        project.reacted(REACTED).await;
        let (asker, _asking) = self.asker_of(project, account).await?;
        asker.process.sign_out().await?;
        self.hosts.let_go(project.id(), Some(&account.id));
        self.signed.notify_one();
        Ok(())
    }

    /// Whether a sign-in to `account` ran, which it cancels.
    fn cancel_sign_in(&self, account: &str) -> bool {
        let running = self.logins.running(account, None);
        if let Some(running) = &running {
            let _ = self.logins.cancel(&running.login);
        }
        running.is_some()
    }
}

/// Says that the account `harness` was removed, and that its Tasks go on
/// with `to`.
pub(super) fn tell_removed(
    tx: &mut Tx<'_>,
    by: Participant,
    harness: &str,
    to: String,
) -> Result<(), banda_kernel::Error> {
    let removed = Fact::AccountChanged(Some(Removed { removed: true, to }));
    tx.say(&removed, Some(harness), by).map(|_| ())
}

/// Whom `fact` says is a member no more: not a later engine's fact with no
/// such field, nor that the ID of one removed before was freed.
fn gone(fact: &Event) -> Option<PersonId> {
    let gone = out(fact) && !freed(fact);
    fact.subject.as_ref().filter(|_| gone)?.parse().ok()
}

/// Whether `fact`, of a member, says they are none.
fn out(fact: &Event) -> bool {
    fact.payload.get("role") == Some(&Value::Null)
}

/// Whether `fact`, of a member, says an admin freed their ID.
fn freed(fact: &Event) -> bool {
    fact.payload.get("freed") == Some(&json!(true))
}

/// Whether `person`, removed by the fact at `removed`, is a member again by
/// this machine's log.
async fn member_again(
    project: &ModuleProject,
    person: PersonId,
    removed: i64,
) -> Result<bool, banda_kernel::Error> {
    let said = EventFilter {
        subject: Some(person.to_string()),
        ..project.hears(GONE_MEMBERS)?
    };
    let since = project.events_after(removed, said, usize::MAX).await?;
    Ok(again(&since))
}

/// Whether one removed is a member again by the facts of them `since`: not
/// where an admin freed their ID, as who has it now may be another.
fn again(since: &[Event]) -> bool {
    !since.iter().any(freed) && since.last().is_some_and(|last| !out(last))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_let_in_again_is_a_member_again_and_another_with_their_freed_id_is_not() {
        let fact = |payload: Value| -> Event {
            serde_json::from_value(json!({
                "seq": 1, "id": uuid::Uuid::now_v7(), "module": "members", "kind": "changed",
                "version": 1, "subject": PersonId::new(), "at": 0, "payload": payload,
                "author": Participant::Person(PersonId::new()),
            }))
            .unwrap()
        };
        let (member, out) = (json!({ "role": "member" }), json!({ "role": null }));
        let freed = json!({ "role": null, "freed": true });
        let again = |said: &[&Value]| {
            let since: Vec<Event> = said.iter().map(|one| fact((*one).clone())).collect();
            again(&since)
        };
        assert!(!again(&[]));
        assert!(again(&[&member]));
        assert!(!again(&[&member, &out]));
        assert!(!again(&[&freed]));
        assert!(!again(&[&freed, &member]));
        assert!(gone(&fact(out)).is_some());
        assert!(gone(&fact(freed)).is_none() && gone(&fact(member)).is_none());
    }
}
