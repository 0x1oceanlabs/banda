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

use crate::{Entry, Fact, Member, Paired, now_ms, written};
use async_trait::async_trait;
use banda_kernel::{Code, DeviceId, Participant, Refusal, WeakModuleProject};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::broadcast;
use ts_rs::TS;

/// Another machine of the network this one did not meet at its last try,
/// or that a road to it found away since (#2831): since when, and why, in
/// words a window shows as they are. It goes as they meet again.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "network/")]
pub struct Unmet {
    /// Its host key, as the network's log names it.
    pub host_key: String,
    /// The first try it was not met at, in ms since the epoch.
    #[ts(type = "number")]
    pub since: i64,
    /// Why not, and what to do.
    pub why: String,
}

/// What `network.meet` is said: the log of the machine that says it, and
/// whether it did not meet this one at a try before.
#[derive(Debug, Deserialize, JsonSchema, TS)]
#[ts(export, export_to = "network/")]
pub struct Meeting {
    pub(crate) entries: Vec<Entry>,
    /// It did not meet this machine at a try before: this one says [`Fact::Met`]
    /// of it, as it does of one it did not meet (#3170). A Banda before
    /// it sends none, read as false, and takes it as a field it does not
    /// know, which it lets be: nothing refuses it either way.
    #[serde(default)]
    #[ts(optional, as = "Option<bool>")]
    pub(crate) again: bool,
}

/// How often every machine is met whether or not the log changed here:
/// what one could not say, as it has no door for this machine or was
/// away, it says then.
const EVERY: Duration = Duration::from_secs(10 * 60);

/// The wait after a change before the machines are met, so that changes
/// made together go as one.
const SETTLES: Duration = Duration::from_secs(2);

/// How long after its removal a machine is met to be told of it, and how
/// many such at most, the last removed first: what is tried each round
/// cannot grow without end.
const TOLD_FOR: i64 = 30 * 24 * 60 * 60 * 1000;
const TOLD_MOST: usize = 8;

/// The road to another machine's door, which the engine gives.
#[async_trait]
pub trait Doors: Send + Sync {
    /// What `method` answers at the door of `other`, a machine of this
    /// one's network, asked as this machine by its host key; or why
    /// nothing answered.
    async fn ask(&self, other: &Member, method: &str, params: Value) -> Result<Value, Refusal>;

    /// The network's other machines are `others` now, by their host keys,
    /// as each round finds them in the log: what waits for a machine
    /// among them no more lets go (ADR 0183, decision 5).
    async fn others_are(&self, _others: &[String]) {}
}

/// How long the log was here as each machine, by its host key, last had
/// all of it.
type Met = HashMap<String, usize>;

impl Paired {
    /// Says `other` not met, for `why`.
    fn not_met(&self, other: &Member, why: String) {
        let mut unmet = self.0.unmet.borrow().clone();
        not_met(&mut unmet, other, why);
        crate::tell_changed(&self.0.unmet, unmet);
    }

    /// Says `other`, by its host key, met: no longer among those not met,
    /// and met again ([`say_met`]) where it was, or where `again`, as it
    /// did not meet this one at a try of its own. Said once either way.
    pub(crate) fn met(&self, other: &str, again: bool) {
        let mut unmet = self.0.unmet.borrow().clone();
        let was = unmet.len();
        unmet.retain(|one| one.host_key != other);
        if again || unmet.len() < was {
            // None hears it while no machine's store is open.
            let _ = self.0.met_again.send(other.to_owned());
        }
        crate::tell_changed(&self.0.unmet, unmet);
    }

    /// Says `other` not met, as a road to it found it away: what goes to
    /// it meanwhile, as a wake, does not reach it, and as they meet again
    /// each says [`Fact::Met`].
    pub fn away(&self, other: &Member) {
        self.not_met(other, self.unreached(other));
    }

    /// The network's other machines this one reaches, as its log has them
    /// now: those this one meets, and where what a Project of this one
    /// delivers to a Project it does not have may go (ADR 0166, decision
    /// 6). Those that say a door; and every one while this machine is
    /// dialled by its key, as it dials them by theirs through its relay
    /// ([`Paired::by_key`], #2828).
    pub fn others(&self) -> Vec<Member> {
        self.roads().0
    }

    /// The machines the network removed lately that this one has a road
    /// to: each is met once more, so it learns it is out
    /// ([`tell_out`]).
    pub(crate) fn removed_lately(&self) -> Vec<Member> {
        let by_key = self.0.endpoint.borrow().is_some();
        let since = now_ms() - TOLD_FOR;
        let log = self.0.log.lock().unwrap();
        let mut removed: Vec<_> = (log.read().machines.iter().rev())
            .filter(|one| one.removed_at.is_some_and(|at| at > since))
            .filter(|one| by_key || !one.doors.is_empty())
            .collect();
        // The last removed first; of two at once, the one admitted later.
        removed.sort_by_key(|one| std::cmp::Reverse(one.removed_at));
        (removed.into_iter().take(TOLD_MOST))
            .map(|one| crate::member(one, &self.host_key_text()))
            .collect()
    }

    /// The network's other machines: those this one has a road to
    /// ([`Paired::others`]), and those it has none to.
    fn roads(&self) -> (Vec<Member>, Vec<Member>) {
        let by_key = self.0.endpoint.borrow().is_some();
        let members = self.0.members.borrow();
        (members.iter())
            .filter(|one| !one.here)
            .cloned()
            .partition(|one| by_key || !one.doors.is_empty())
    }
}

/// Meets the other machines of `paired`'s network by `doors`, for as
/// long as the engine runs.
pub fn keep(paired: Paired, doors: Arc<dyn Doors>) {
    tokio::spawn(telling(paired.clone(), doors.clone()));
    tokio::spawn(async move {
        let (mut members, mut changes) = (paired.members(), paired.changes());
        // The endpoint by the host key, once bound, reaches the machines
        // that say no door: all are met then.
        let mut keyed = paired.keyed();
        let mut met = Met::new();
        // Its first tick is at once: what changed while this machine
        // was off. Changes that come one after another put it off no
        // further.
        let mut every = tokio::time::interval(EVERY);
        loop {
            let all = tokio::select! {
                changed = members.changed() => changed.is_err(),
                changed = changes.changed() => changed.is_err(),
                changed = keyed.changed() => changed.is_err() || keyed.borrow().is_some(),
                _ = every.tick() => true,
            };
            tokio::time::sleep(SETTLES).await;
            members.borrow_and_update();
            changes.borrow_and_update();
            round(&paired, doors.as_ref(), &mut met, all).await;
        }
    });
}

/// Says [`Fact::Met`] of each machine met again, until the machine's store
/// closes. No state is kept: an engine starts with none not met, and its
/// Projects' own start catches up what came while it was off.
pub(crate) async fn say_met(paired: Paired, machine: WeakModuleProject) {
    let mut again = paired.0.met_again.subscribe();
    loop {
        let key = match again.recv().await {
            Ok(key) => key,
            // One not said is caught up as the next is.
            Err(broadcast::error::RecvError::Lagged(_)) => continue,
            Err(broadcast::error::RecvError::Closed) => return,
        };
        let Some(open) = machine.upgrade() else {
            return;
        };
        let (id, owner) = (DeviceId::of_machine(&key).to_string(), paired.0.owner);
        let said = open.write(move |tx| {
            let by = Participant::Person(owner);
            tx.say(&Fact::Met, Some(&id), by).map(drop)
        });
        if let Err(error) = said.await {
            tracing::warn!(%error, "a machine of the network met again is not said");
        }
    }
}

/// Tells the machines the network removed lately that they are out, as
/// the members change and now and then, beside the rounds: one that does
/// not answer holds up no meeting.
async fn telling(paired: Paired, doors: Arc<dyn Doors>) {
    let (mut members, mut keyed) = (paired.members(), paired.keyed());
    let mut every = tokio::time::interval(EVERY);
    let mut told = HashSet::new();
    loop {
        let gone = tokio::select! {
            changed = members.changed() => changed.is_err(),
            changed = keyed.changed() => changed.is_err(),
            _ = every.tick() => false,
        };
        if gone {
            return;
        }
        tokio::time::sleep(SETTLES).await;
        members.borrow_and_update();
        tell(&paired, doors.as_ref(), &mut told).await;
    }
}

/// Meets each other machine that says a door and has not all of the log
/// as it is here, or each of them where `all`.
async fn round(paired: &Paired, doors: &dyn Doors, met: &mut Met, all: bool) {
    let (others, roadless) = paired.roads();
    met.retain(|key, _| others.iter().any(|one| &one.host_key == key));
    // A machine no longer in the network is not said; one this machine
    // has no road to is, as not met, with why.
    let mut unmet = paired.0.unmet.borrow().clone();
    let member = |key: &str| {
        others
            .iter()
            .chain(&roadless)
            .any(|one| one.host_key == key)
    };
    unmet.retain(|one| member(&one.host_key));
    let keys: Vec<String> = (others.iter().chain(&roadless))
        .map(|one| one.host_key.clone())
        .collect();
    doors.others_are(&keys).await;
    for other in &roadless {
        not_met(&mut unmet, other, paired.unreached(other));
    }
    crate::tell_changed(&paired.0.unmet, unmet);
    let has = paired.entries().len();
    for other in others {
        if !all && met.get(&other.host_key) == Some(&has) {
            continue;
        }
        let both = match meet(paired, doors, &other).await {
            Ok(both) => {
                paired.met(&other.host_key, false);
                both
            }
            // A machine that sleeps, or a Banda from before machines
            // met: it is asked again as the log changes, or at the
            // round of all.
            Err(refusal) => {
                tracing::debug!(machine = %other.host_key, why = %refusal.message, "a machine of the network was not met");
                let why = match refusal.code {
                    Code::AppUnavailable => paired.unreached(&other),
                    _ => refusal.message,
                };
                paired.not_met(&other, why);
                has
            }
        };
        met.insert(other.host_key, both);
    }
}

/// Meets each machine the network removed lately and `told` does not
/// hold, so it learns it is out; one that answered is told.
async fn tell(paired: &Paired, doors: &dyn Doors, told: &mut HashSet<String>) {
    let removed = paired.removed_lately();
    told.retain(|key| removed.iter().any(|one| &one.host_key == key));
    let untold = (removed.iter()).filter(|one| !told.contains(&one.host_key));
    let heard = futures::future::join_all(untold.map(async |other| {
        tell_out(paired, doors, other)
            .await
            .then(|| other.host_key.clone())
    }));
    told.extend(heard.await.into_iter().flatten());
}

/// Says to `other`, a machine the network removed, the log up to its
/// removal, which it takes and so leaves; whether it was heard. Nothing
/// it answers is taken: it signs for the network no more.
async fn tell_out(paired: &Paired, doors: &dyn Doors, other: &Member) -> bool {
    let removal = paired.0.log.lock().unwrap().removal_of(&other.host_key);
    let told = json!({ "entries": removal });
    let telling = || paired.0.telling.lock().unwrap();
    telling().insert(other.host_key.clone());
    let heard = doors.ask(other, "network.meet", told).await;
    telling().remove(&other.host_key);
    heard.is_ok()
}

/// Says in `unmet` that `other` was not met, for `why`: since its first
/// try not met.
fn not_met(unmet: &mut Vec<Unmet>, other: &Member, why: String) {
    match unmet.iter_mut().find(|one| one.host_key == other.host_key) {
        Some(one) => one.why = why,
        None => unmet.push(Unmet {
            host_key: other.host_key.clone(),
            since: now_ms(),
            why,
        }),
    }
}

/// `network.meet` at this machine's door, said by the machine `by`: takes
/// the log it says, answers the one this machine has then, and says it met
/// again where it did not meet this one at a try before.
pub(crate) async fn at_door(
    paired: &Paired,
    by: Option<DeviceId>,
    Meeting { entries, again }: Meeting,
) -> Result<Vec<Entry>, Refusal> {
    let Some(other) = by.and_then(|id| paired.meets(id)) else {
        return Err(Refusal::forbidden(
            "Only a machine of this machine's network shares its log here.",
        ));
    };
    let taking = paired.clone();
    let taken = written(move || taking.take(crate::invited::Owner::machine(), entries)).await?;
    if again {
        paired.met(&other, true);
    }
    Ok(taken)
}

/// Shares the log with `other`; how many entries both have then. An
/// entry made here as they met is none of them, so the log is longer
/// than that, and the next round says it.
async fn meet(paired: &Paired, doors: &dyn Doors, other: &Member) -> Result<usize, Refusal> {
    let mine = paired.entries();
    let mut meeting = json!({ "entries": mine });
    // Not met before: it says met as well, as this one does.
    let unmet = |one: &Unmet| one.host_key == other.host_key;
    if paired.0.unmet.borrow().iter().any(unmet) {
        meeting["again"] = Value::Bool(true);
    }
    let theirs = (doors.ask(other, "network.meet", meeting)).await?;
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
    use banda_kernel::{Caller, PersonId};
    use base64::Engine as _;
    use base64::engine::general_purpose::URL_SAFE_NO_PAD;
    use std::sync::Mutex;

    /// Doors that lead to machines kept here, and count what was asked.
    #[derive(Default)]
    struct Fake {
        machines: Mutex<Vec<Paired>>,
        asked: Mutex<usize>,
        away: Mutex<bool>,
        /// The machines asked as ones not met before, by their host keys.
        again: Mutex<Vec<String>>,
    }

    #[async_trait]
    impl Doors for Fake {
        async fn ask(&self, other: &Member, method: &str, params: Value) -> Result<Value, Refusal> {
            assert_eq!(method, "network.meet");
            *self.asked.lock().unwrap() += 1;
            if *self.away.lock().unwrap() {
                return Err(Refusal::app_unavailable("It sleeps."));
            }
            if params["again"] == true {
                self.again.lock().unwrap().push(other.host_key.clone());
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

    /// A machine that serves no door, as one with no tailnet, dialled
    /// by its key: an endpoint of its own, which the fake doors do not use.
    async fn doorless(dir: &tempfile::TempDir, name: &str) -> Paired {
        let state = dir.path().join(name);
        std::fs::create_dir(&state).unwrap();
        let paired = Paired::open(&state, PersonId::new()).unwrap();
        let endpoint = iroh::Endpoint::builder(iroh::endpoint::presets::Minimal)
            .relay_mode(iroh::RelayMode::Disabled)
            .bind()
            .await
            .unwrap();
        paired.0.endpoint.send_replace(Some(endpoint));
        paired
    }

    /// Two machines joined with no door on either, as through a relay
    /// alone, still meet: a device removed and the Person's Quiet on one
    /// are on the other after one round (#2828). The engine's road meets
    /// such a machine by its key ([`Paired::by_key`]).
    #[tokio::test(flavor = "multi_thread")]
    async fn machines_with_no_door_meet_and_share_a_removal_and_quiet_in_one_round() {
        let dir = tempfile::tempdir().unwrap();
        let (arc, mac) = (doorless(&dir, "arc").await, doorless(&dir, "mac").await);
        let doors = Fake::default();
        *doors.machines.lock().unwrap() = vec![arc.clone(), mac.clone()];
        let admit = Admit {
            host_key: mac.host_key_text(),
            name: "m1pro".to_owned(),
        };
        let log = (arc.admit(crate::invited::Owner::machine(), admit, None)).unwrap();
        mac.join(crate::invited::Owner::machine(), log, None)
            .unwrap();
        let mut met = Met::new();
        round(&mac, &doors, &mut met, true).await;
        assert_eq!(arc.entries(), mac.entries());
        let doors_of = |paired: &Paired| -> Vec<Vec<String>> {
            paired
                .members()
                .borrow()
                .iter()
                .map(|one| one.doors.clone())
                .collect()
        };
        assert!(
            doors_of(&arc)
                .iter()
                .chain(&doors_of(&mac))
                .all(Vec::is_empty)
        );

        let phone = crate::Add {
            key: URL_SAFE_NO_PAD.encode([7; 32]),
            name: "phone".to_owned(),
            kind: crate::DeviceKind::Phone,
            origin: None,
            here: false,
            again: false,
        };
        let phone = arc.add_as(phone, None, arc.0.owner).unwrap().id;
        let mut at_arc = Met::new();
        round(&arc, &doors, &mut at_arc, false).await;
        assert_eq!(arc.entries(), mac.entries());
        assert!(mac.listed().iter().any(|one| one.id == phone));

        // Removed, and Quiet, on arc: one round of arc's, and the Mac has both.
        arc.remove(crate::invited::Owner::machine(), phone, None)
            .unwrap();
        arc.say_quiet(crate::invited::Owner::machine(), None, None, None)
            .unwrap();
        let before = *doors.asked.lock().unwrap();
        round(&arc, &doors, &mut at_arc, false).await;
        assert_eq!(*doors.asked.lock().unwrap(), before + 1);
        assert_eq!(arc.entries(), mac.entries());
        assert!(mac.listed().iter().all(|one| one.id != phone));
        assert!(mac.quiet_holds(mac.0.owner, 0));
    }

    /// A machine the network removed is met once more, told the log up
    /// to its removal, and leaves: what it answers is not taken, and once
    /// it answered it is met no more. While it sleeps it is met again.
    #[tokio::test(flavor = "multi_thread")]
    async fn a_machine_removed_learns_it_is_out_and_nothing_it_answers_is_taken() {
        let dir = tempfile::tempdir().unwrap();
        let (arc, mac) = (doorless(&dir, "arc").await, doorless(&dir, "mac").await);
        let doors = Fake::default();
        *doors.machines.lock().unwrap() = vec![arc.clone(), mac.clone()];
        let admit = Admit {
            host_key: mac.host_key_text(),
            name: "m1pro".to_owned(),
        };
        let log = (arc.admit(crate::invited::Owner::machine(), admit, None)).unwrap();
        mac.join(crate::invited::Owner::machine(), log, None)
            .unwrap();
        round(&mac, &doors, &mut Met::new(), true).await;
        arc.remove_machine(crate::invited::Owner::machine(), &mac.host_key_text(), None)
            .unwrap();
        // What the network writes after the removal is not said to it.
        let at_removal = arc.entries().len();
        let phone = crate::Add {
            key: URL_SAFE_NO_PAD.encode([7; 32]),
            name: "phone".to_owned(),
            kind: crate::DeviceKind::Phone,
            origin: None,
            here: false,
            again: false,
        };
        arc.add_as(phone, None, arc.0.owner).unwrap();
        let removal = arc.0.log.lock().unwrap().removal_of(&mac.host_key_text());
        assert_eq!(removal.len(), at_removal);
        let had = arc.entries();
        let mut told = HashSet::new();
        *doors.away.lock().unwrap() = true;
        tell(&arc, &doors, &mut told).await;
        assert!(told.is_empty(), "asleep, it is met again");
        assert_eq!(mac.machines().len(), 2);

        *doors.away.lock().unwrap() = false;
        tell(&arc, &doors, &mut told).await;
        assert!(told.contains(&mac.host_key_text()));
        assert_eq!(mac.machines().len(), 1, "it left");
        assert!(mac.machines()[0].here);
        assert_eq!(arc.entries(), had, "nothing it answered is taken");
        let asked = *doors.asked.lock().unwrap();
        tell(&arc, &doors, &mut told).await;
        assert_eq!(*doors.asked.lock().unwrap(), asked, "and it is met no more");
    }

    /// Those removed that are met to be told are the last removed, a few
    /// at most.
    #[tokio::test(flavor = "multi_thread")]
    async fn the_machines_met_to_be_told_they_are_out_are_a_few_at_most() {
        let dir = tempfile::tempdir().unwrap();
        let arc = doorless(&dir, "arc").await;
        let keys: Vec<String> = (1..=TOLD_MOST as u8 + 2)
            .map(|byte| URL_SAFE_NO_PAD.encode([byte; 32]))
            .collect();
        for key in &keys {
            let admit = Admit {
                host_key: key.clone(),
                name: "other".to_owned(),
            };
            arc.admit(crate::invited::Owner::machine(), admit, None)
                .unwrap();
        }
        for key in &keys {
            arc.remove_machine(crate::invited::Owner::machine(), key, None)
                .unwrap();
        }
        let told: Vec<String> = (arc.removed_lately().into_iter())
            .map(|one| one.host_key)
            .collect();
        assert_eq!(told.len(), TOLD_MOST);
        assert!(!told.contains(&keys[0]));
        // Its relay lets them in as devices, so they are reached to be
        // told, while their word lets no one in.
        let vouched = arc.vouches();
        let key = |text: &String| crate::key_bytes(text).unwrap();
        assert!(told.iter().all(|one| vouched.devices.contains(&key(one))));
        assert!(!vouched.machines.contains(&key(&keys[2])));
    }

    /// A machine whose endpoint by its key binds after it started, as
    /// one whose Person sets the relay then, meets the machines with no
    /// door at once: not at the next change, nor ten minutes on.
    #[tokio::test(flavor = "multi_thread")]
    async fn a_machine_meets_those_with_no_door_as_its_endpoint_binds() {
        let dir = tempfile::tempdir().unwrap();
        let (arc, mac) = (doorless(&dir, "arc").await, doorless(&dir, "mac").await);
        let admit = Admit {
            host_key: mac.host_key_text(),
            name: "m1pro".to_owned(),
        };
        let log = (arc.admit(crate::invited::Owner::machine(), admit, None)).unwrap();
        mac.join(crate::invited::Owner::machine(), log, None)
            .unwrap();
        let endpoint = arc.0.endpoint.send_replace(None);
        let doors = Arc::new(Fake::default());
        *doors.machines.lock().unwrap() = vec![arc.clone(), mac.clone()];
        keep(arc.clone(), doors.clone());
        let asked = || *doors.asked.lock().unwrap();
        tokio::time::sleep(SETTLES * 2).await;
        assert_eq!(asked(), 0, "no road to a machine with no door");

        arc.0.endpoint.send_replace(endpoint);
        let met = async {
            while asked() == 0 {
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
        };
        tokio::time::timeout(SETTLES * 3, met)
            .await
            .expect("met at once");
    }

    /// A machine not met at a round, then met again, says `met` once and
    /// tells that machine so, which says it too; one the network removed
    /// meanwhile says nothing, and a round that meets them all again says
    /// no more (#3170).
    #[tokio::test(flavor = "multi_thread")]
    async fn a_machine_met_again_is_said_once_and_one_removed_is_not() {
        let dir = tempfile::tempdir().unwrap();
        let arc = doorless(&dir, "arc").await;
        let (mac, pc) = (doorless(&dir, "mac").await, doorless(&dir, "pc").await);
        for (other, name) in [(&mac, "m1pro"), (&pc, "pc")] {
            let admit = Admit {
                host_key: other.host_key_text(),
                name: name.to_owned(),
            };
            let log = (arc.admit(crate::invited::Owner::machine(), admit, None)).unwrap();
            other
                .join(crate::invited::Owner::machine(), log, None)
                .unwrap();
        }
        let at = dir.path().join("engine");
        let here = crate::tests::kernel(&at, &arc).await;
        let doors = Fake::default();
        *doors.machines.lock().unwrap() = vec![arc.clone(), mac.clone(), pc.clone()];
        let mut met = Met::new();
        let said = async || crate::went::tests::said(&here, &arc, "met", 1).await;

        // Both asleep: not met, and nothing said.
        *doors.away.lock().unwrap() = true;
        round(&arc, &doors, &mut met, true).await;
        assert_eq!(arc.0.unmet.borrow().len(), 2);
        tokio::time::sleep(Duration::from_millis(100)).await;
        // The PC leaves the network; the Mac wakes and is met.
        arc.remove_machine(crate::invited::Owner::machine(), &pc.host_key_text(), None)
            .unwrap();
        *doors.away.lock().unwrap() = false;
        round(&arc, &doors, &mut met, true).await;
        assert!(arc.0.unmet.borrow().is_empty());
        let mac_id = DeviceId::of_machine(&mac.host_key_text()).to_string();
        let ids = |said: Vec<(String, Participant, Value)>| -> Vec<String> {
            said.into_iter().map(|(id, _, _)| id).collect()
        };
        assert_eq!(ids(said().await), std::slice::from_ref(&mac_id));
        let mac_key = mac.host_key_text();
        assert_eq!(*doors.again.lock().unwrap(), std::slice::from_ref(&mac_key));

        // Met again at the next round of all, it was never away.
        round(&arc, &doors, &mut met, true).await;
        assert_eq!(ids(said().await), [mac_id]);
        assert_eq!(*doors.again.lock().unwrap(), [mac_key]);
    }

    /// A machine that did not meet this one at a try before says so as it
    /// meets it, and this one says `met` of it, though it never missed it:
    /// so the machine that was away hears it too (#3170). Met so again, it
    /// says no more.
    #[tokio::test(flavor = "multi_thread")]
    async fn a_machine_that_did_not_meet_this_one_has_it_say_met() {
        let dir = tempfile::tempdir().unwrap();
        let (arc, mac) = (doorless(&dir, "arc").await, doorless(&dir, "mac").await);
        let admit = Admit {
            host_key: mac.host_key_text(),
            name: "m1pro".to_owned(),
        };
        let log = (arc.admit(crate::invited::Owner::machine(), admit, None)).unwrap();
        mac.join(crate::invited::Owner::machine(), log, None)
            .unwrap();
        let here = crate::tests::kernel(&dir.path().join("engine"), &arc).await;
        let mac_id = DeviceId::of_machine(&mac.host_key_text());
        let meets = async |again: Option<bool>| {
            let mut meeting = json!({ "entries": mac.entries() });
            if let Some(again) = again {
                meeting["again"] = json!(again);
            }
            let by = Caller::from(Participant::Person(arc.0.owner)).on(mac_id);
            let answer = here.answer(by, "network.meet", None, None, meeting);
            answer.await.unwrap();
        };

        meets(None).await;
        meets(Some(false)).await;
        let said = crate::went::tests::said(&here, &arc, "met", 1).await;
        assert!(said.is_empty());
        meets(Some(true)).await;
        meets(None).await;
        let said = crate::went::tests::said(&here, &arc, "met", 2).await;
        let ids: Vec<String> = said.into_iter().map(|(id, _, _)| id).collect();
        assert_eq!(ids, [mac_id.to_string()]);
    }

    /// `again` crosses Bandas of two versions (ADR 0183): one from before,
    /// whose `meet` took `Entries`, reads past it, as a machine's session
    /// is never read strictly; and a meeting without it is one not again.
    #[test]
    fn a_meeting_says_again_to_a_banda_before_it_and_hears_none_from_one() {
        let said = json!({ "entries": [], "again": true });
        let before: crate::Entries = banda_kernel::decode(said).unwrap();
        assert!(before.entries.is_empty());
        let from_before = json!({ "entries": [] });
        let meeting: Meeting = banda_kernel::decode_strictly(from_before).unwrap();
        assert!(!meeting.again);
    }

    /// A machine not met is said, with since when and why in words, and
    /// goes once they meet (#2831): one with no relay says it has none.
    #[tokio::test(flavor = "multi_thread")]
    async fn a_machine_not_met_is_said_with_why_until_they_meet() {
        let dir = tempfile::tempdir().unwrap();
        let (arc, mac) = (doorless(&dir, "arc").await, doorless(&dir, "mac").await);
        let admit = Admit {
            host_key: mac.host_key_text(),
            name: "m1pro".to_owned(),
        };
        let log = (arc.admit(crate::invited::Owner::machine(), admit, None)).unwrap();
        mac.join(crate::invited::Owner::machine(), log, None)
            .unwrap();
        let doors = Fake::default();
        *doors.machines.lock().unwrap() = vec![arc.clone(), mac.clone()];
        let asked = || *doors.asked.lock().unwrap();
        let mut met = Met::new();

        // No relay, so no endpoint by its key: the Mac, with no door, is
        // not tried, and is said not met, with why.
        let endpoint = arc.0.endpoint.send_replace(None);
        round(&arc, &doors, &mut met, true).await;
        assert_eq!(asked(), 0);
        let unmet = arc.0.unmet.borrow().clone();
        assert_eq!(unmet.len(), 1, "{unmet:?}");
        assert_eq!(unmet[0].host_key, mac.host_key_text());
        let why = &unmet[0].why;
        assert!(
            why.starts_with("m1pro serves no door that answers; this machine has no relay set"),
            "{why}"
        );
        let since = unmet[0].since;

        // Tried by its key and asleep: still not met, since the first.
        arc.0.endpoint.send_replace(endpoint);
        *doors.away.lock().unwrap() = true;
        round(&arc, &doors, &mut met, true).await;
        assert_eq!(asked(), 1);
        assert_eq!(arc.0.unmet.borrow()[0].since, since);

        *doors.away.lock().unwrap() = false;
        round(&arc, &doors, &mut met, true).await;
        assert!(arc.0.unmet.borrow().is_empty());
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
