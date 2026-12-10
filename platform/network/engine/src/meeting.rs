//! Keeps the network's log shared between its machines themselves (ADR
//! 0164, decision 6): as the log changes here, and now and then, this
//! machine comes to the door of each other machine that signs for the
//! network, says the log it has (`network.meet`), and takes the log that
//! machine answers. Until this, a device carried the log between the
//! machines it reached, and two machines no device looked at together
//! stayed apart.
//!
//! The engine gives the road ([`Doors`]): it comes in at a machine's
//! door by this machine's host key, as the device [`DeviceId::of_machine`]
//! says. A machine with no door served is met when it comes here.
//!
//! [`DeviceId::of_machine`]: banda_kernel::DeviceId::of_machine

use crate::{Entry, Member, Paired, written};
use async_trait::async_trait;
use banda_kernel::Refusal;
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::Duration;

/// How often every machine is met whether or not the log changed here:
/// what one could not say, as it has no door for this machine or was
/// away, it says then.
const EVERY: Duration = Duration::from_secs(10 * 60);

/// The wait after a change before the machines are met, so that changes
/// made together go as one.
const SETTLES: Duration = Duration::from_secs(2);

/// The road to another machine's door, which the engine gives.
#[async_trait]
pub trait Doors: Send + Sync {
    /// What `method` answers at the door of `other`, a machine of this
    /// one's network, asked as this machine by its host key; or why
    /// nothing answered.
    async fn ask(&self, other: &Member, method: &str, params: Value) -> Result<Value, Refusal>;
}

/// How long the log was here as each machine, by its host key, last had
/// all of it.
type Met = HashMap<String, usize>;

/// Meets the other machines of `paired`'s network by `doors`, for as
/// long as the engine runs.
pub fn keep(paired: Paired, doors: Arc<dyn Doors>) {
    tokio::spawn(async move {
        let (mut members, mut changes) = (paired.members(), paired.changes());
        let mut met = Met::new();
        // Its first tick is at once: what changed while this machine
        // was off. Changes that come one after another put it off no
        // further.
        let mut every = tokio::time::interval(EVERY);
        loop {
            let all = tokio::select! {
                changed = members.changed() => changed.is_err(),
                changed = changes.changed() => changed.is_err(),
                _ = every.tick() => true,
            };
            tokio::time::sleep(SETTLES).await;
            members.borrow_and_update();
            changes.borrow_and_update();
            round(&paired, doors.as_ref(), &mut met, all).await;
        }
    });
}

/// Meets each other machine that says a door and has not all of the log
/// as it is here, or each of them where `all`.
async fn round(paired: &Paired, doors: &dyn Doors, met: &mut Met, all: bool) {
    let others = paired.others();
    met.retain(|key, _| others.iter().any(|one| &one.host_key == key));
    let has = paired.entries().len();
    for other in others {
        if !all && met.get(&other.host_key) == Some(&has) {
            continue;
        }
        let both = meet(paired, doors, &other).await.unwrap_or_else(|refusal| {
            // A machine that sleeps, or a Banda from before machines
            // met: it is asked again as the log changes, or at the
            // round of all.
            tracing::debug!(machine = %other.host_key, why = %refusal.message, "a machine of the network was not met");
            has
        });
        met.insert(other.host_key, both);
    }
}

/// Shares the log with `other`; how many entries both have then. An
/// entry made here as they met is none of them, so the log is longer
/// than that, and the next round says it.
async fn meet(paired: &Paired, doors: &dyn Doors, other: &Member) -> Result<usize, Refusal> {
    let mine = paired.entries();
    let theirs = (doors.ask(other, "network.meet", json!({ "entries": mine }))).await?;
    let theirs: Vec<Entry> = serde_json::from_value(theirs)
        .map_err(|_| Refusal::invalid("That machine answered no log."))?;
    // What it answered holds what it was said, where it took it.
    let both: HashSet<&str> = theirs.iter().map(|entry| &*entry.signature).collect();
    if !mine.iter().all(|entry| both.contains(&*entry.signature)) {
        return Err(Refusal::conflict(
            "That machine did not take this one's log.",
        ));
    }
    let both = both.len();
    let paired = paired.clone();
    written(move || paired.take(crate::invited::Owner::machine(), theirs)).await?;
    Ok(both)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Admit;
    use banda_kernel::PersonId;
    use std::sync::Mutex;

    /// Doors that lead to machines kept here, and count what was asked.
    #[derive(Default)]
    struct Fake {
        machines: Mutex<Vec<Paired>>,
        asked: Mutex<usize>,
        away: Mutex<bool>,
    }

    #[async_trait]
    impl Doors for Fake {
        async fn ask(&self, other: &Member, method: &str, params: Value) -> Result<Value, Refusal> {
            assert_eq!(method, "network.meet");
            *self.asked.lock().unwrap() += 1;
            if *self.away.lock().unwrap() {
                return Err(Refusal::app_unavailable("It sleeps."));
            }
            let machines = self.machines.lock().unwrap().clone();
            let there = (machines.iter())
                .find(|one| one.host_key_text() == other.host_key)
                .expect("a machine of the network");
            let entries = serde_json::from_value(params["entries"].clone()).unwrap();
            Ok(json!(
                there.take(crate::invited::Owner::machine(), entries)?
            ))
        }
    }

    /// A machine whose door is served at `door`.
    fn machine(dir: &tempfile::TempDir, name: &str, door: &str) -> Paired {
        let state = dir.path().join(name);
        std::fs::create_dir(&state).unwrap();
        let paired = Paired::open(&state, PersonId::new()).unwrap();
        paired.served_at(vec![door.to_owned()]);
        paired.say_doors().unwrap();
        paired
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn two_machines_of_a_network_have_one_log_with_no_device_between_them() {
        let dir = tempfile::tempdir().unwrap();
        let arc = machine(&dir, "arc", "https://arc.example.ts.net");
        let mac = machine(&dir, "mac", "https://mac.example.ts.net");
        let doors = Fake::default();
        *doors.machines.lock().unwrap() = vec![arc.clone(), mac.clone()];
        let asked = || *doors.asked.lock().unwrap();
        let mut met = Met::new();

        // Alone in its network, a machine meets none.
        round(&arc, &doors, &mut met, true).await;
        assert_eq!(asked(), 0);

        // arc admits the Mac, and the Mac joins by arc's log: arc has not
        // heard that it did, nor where the Mac's door is.
        let admit = Admit {
            host_key: mac.host_key_text(),
            name: "m1pro".to_owned(),
        };
        let log = arc
            .admit(crate::invited::Owner::machine(), admit, None)
            .unwrap();
        mac.join(crate::invited::Owner::machine(), log, None)
            .unwrap();
        assert_ne!(arc.entries(), mac.entries());
        // The Mac, which reads arc's door in the log, comes to it, and
        // both have one log.
        round(&mac, &doors, &mut met, false).await;
        assert_eq!(asked(), 1);
        assert_eq!(arc.entries(), mac.entries());
        // With nothing new, it comes again only as the time for all is.
        round(&mac, &doors, &mut met, false).await;
        assert_eq!(asked(), 1);
        round(&mac, &doors, &mut met, true).await;
        assert_eq!(asked(), 2);

        // What changes on arc goes to the Mac as arc's round runs.
        let mut at_arc = Met::new();
        arc.served_at(vec!["https://arc.other.ts.net".to_owned()]);
        arc.say_doors().unwrap();
        assert_ne!(arc.entries(), mac.entries());
        round(&arc, &doors, &mut at_arc, false).await;
        assert_eq!(arc.entries(), mac.entries());
        let said = mac.members().borrow().clone();
        let arc_there = said.iter().find(|one| !one.here).unwrap();
        assert_eq!(arc_there.doors, ["https://arc.other.ts.net"]);

        // A machine that was away is asked again at the round of all.
        *doors.away.lock().unwrap() = true;
        mac.served_at(vec!["https://mac.other.ts.net".to_owned()]);
        mac.say_doors().unwrap();
        let before = asked();
        round(&mac, &doors, &mut met, false).await;
        assert_eq!(asked(), before + 1);
        assert_ne!(arc.entries(), mac.entries());
        *doors.away.lock().unwrap() = false;
        round(&mac, &doors, &mut met, false).await;
        assert_eq!(asked(), before + 1);
        round(&mac, &doors, &mut met, true).await;
        assert_eq!(asked(), before + 2);
        assert_eq!(arc.entries(), mac.entries());
    }
}
