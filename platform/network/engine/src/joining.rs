//! Two networks made one (ADR 0164): a machine admits another, that one
//! joins its network, and the first takes back the log it answers.
//!
//! `network.unite` runs those steps itself, for the window that added a
//! machine (#3381): here and, on the session the window's device holds
//! there (`network.hold`), at the other machine, as that device. Each run
//! starts from both logs, so one cut between two steps is ended by the
//! next: an admit of one admitted stays as it is, a join of its own
//! network takes only what it lacks, and a take merges. It holds no lock
//! across the steps, so a second run beside the first waits on nothing
//! and ends in the same network. At the other machine it asks only what
//! every engine since the last Stable answers (`network.list`, `admit`,
//! `join` and `take`), so one from before is united too.

use crate::going::{At, Attempt, Left, Reach};
use crate::holding::{AskedThere, Held};
use crate::invited::Owner;
use crate::{
    Admit, Entries, Entry, Joining, NAME_MOST, NetworkModule, PINGS_EVERY, Paired, PairedDevice,
    internal, joined, log, machine_named, now_ms, written,
};
use banda_kernel::{Call, DeviceId, PersonId, Refusal};
use base64::Engine as _;
use schemars::JsonSchema;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::time::Duration;
use tokio::sync::{mpsc, oneshot, watch};
use ts_rs::TS;

/// The longest an ask waits for its answer there: the hold bounds one on
/// its session as a ping, so this one bounds an ask that waits for the
/// hold to be live again.
const ASK_MOST: Duration = Duration::from_secs(30);

/// The machine `network.unite` makes one network with this one.
#[derive(Debug, Deserialize, JsonSchema, TS)]
#[ts(export, export_to = "network/")]
pub struct Unite {
    /// Its host key, public, as the hold of it goes by: Ed25519, as
    /// base64url.
    pub host_key: String,
    /// What the Person reads it by, which this machine admits it by.
    pub name: String,
    /// What the Person reads this machine by, which that one admits it by.
    pub here: String,
}

/// What `network.unite` answers.
#[derive(Debug, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "network/")]
pub struct United {
    /// The two are one network now.
    pub united: bool,
    /// The step the other machine gave no answer to in time: it may have
    /// run there, and asking again goes on from both logs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub at: Option<Uniting>,
    /// Why not, for the Person.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub why: Option<String>,
}

/// A step of a unite: `admit` for any before the join, as nothing
/// changed there yet.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "network/")]
pub enum Uniting {
    Admit,
    Join,
    Take,
}

impl Uniting {
    /// The step that asks `method` there.
    fn of(method: &str) -> Uniting {
        match method {
            "network.join" => Uniting::Join,
            "network.take" => Uniting::Take,
            _ => Uniting::Admit,
        }
    }
}

/// Where a unite stopped short: a refusal made here, one the other
/// machine said, or the method it did not answer in time.
enum Stop {
    Refused(Refusal),
    There(Refusal),
    Unanswered(&'static str),
}

impl From<Refusal> for Stop {
    fn from(refusal: Refusal) -> Stop {
        Stop::Refused(refusal)
    }
}

/// The other machine, asked on the session a hold keeps there, which it
/// keeps heard, so the hold lasts while a unite asks.
pub(crate) struct Far {
    asks: mpsc::Sender<AskedThere>,
    _heard: watch::Receiver<Held>,
}

impl Far {
    /// What `method` answers there, read as `T`, within [`ASK_MOST`].
    async fn ask<T: DeserializeOwned>(
        &self,
        method: &'static str,
        params: Value,
    ) -> Result<T, Stop> {
        let (answer, answered) = oneshot::channel();
        let asked = AskedThere {
            method,
            params,
            answer,
        };
        let asked = async {
            self.asks.send(asked).await.ok()?;
            answered.await.ok()
        };
        match tokio::time::timeout(ASK_MOST, asked).await {
            Ok(Some(Ok(value))) => serde_json::from_value(value).map_err(|error| {
                Stop::There(Refusal::invalid(format!(
                    "it answered {method} in a form this Banda does not read: {error}"
                )))
            }),
            Ok(Some(Err(Some(refusal)))) => Err(Stop::There(refusal)),
            _ => Err(Stop::Unanswered(method)),
        }
    }
}

/// The other machine's network as `network.list` says it there: only
/// what a unite reads, so what an engine before or after says more is
/// passed over. One from before the network says no machines.
#[derive(Deserialize)]
struct Theirs {
    host_key: String,
    machines: Option<Vec<TheirMachine>>,
}

#[derive(Deserialize)]
struct TheirMachine {
    host_key: String,
}

impl NetworkModule {
    /// Makes this machine and the machine of `unite.host_key` one
    /// network (`network.unite`), at that machine as the calling device,
    /// on the session its hold keeps there: for a program on this
    /// machine, as the CLI, as this machine's window there.
    pub(crate) async fn unite(&self, call: Call, unite: Unite) -> Result<United, Refusal> {
        let owner = self.owners(&call)?;
        let by = call.device();
        let far = self.paired.holding_at(by, &unite.host_key).await?;
        let (united, then) = self.paired.unite(owner, by, &unite, &far).await?;
        // This machine joined there, and its devices' sessions end a
        // moment later, the one that asked among them: it is answered
        // first, and the log goes back there after, as its meeting there
        // would carry it too.
        if let Some(entries) = then {
            tokio::spawn(async move {
                let taken = far.ask::<Vec<Entry>>("network.take", json!({ "entries": entries }));
                if taken.await.is_err() {
                    tracing::debug!("a machine joined did not take its log back: it meets it");
                }
            });
        }
        Ok(united)
    }

    pub(crate) async fn admit(&self, call: Call, admit: Admit) -> Result<Vec<Entry>, Refusal> {
        self.paired
            .admits(self.owners(&call)?, admit, call.device())
            .await
    }

    pub(crate) async fn join(
        &self,
        call: Call,
        Entries { entries }: Entries,
    ) -> Result<Joining, Refusal> {
        let owner = self.owners(&call)?;
        self.paired.joins(owner, entries, call.device()).await
    }

    pub(crate) async fn take(
        &self,
        call: Call,
        Entries { entries }: Entries,
    ) -> Result<Vec<Entry>, Refusal> {
        self.paired.takes(self.owners(&call)?, entries).await
    }
}

impl Paired {
    /// The machine of `host_key`, as `device` holds it, or as the window
    /// there for a program on this machine, once that hold is live:
    /// refused where none is held, and where it is away, refused there, or
    /// not live within two pings' wait.
    async fn holding_at(&self, device: Option<DeviceId>, host_key: &str) -> Result<Far, Refusal> {
        let host = crate::dialled::host_of(host_key)?;
        let (asks, mut heard) = self.asks(device, host).ok_or_else(|| {
            Refusal::not_found(
                "No window holds a road to that machine now: add it first, or wait until it \
                 is reached.",
            )
        })?;
        let settled = heard.wait_for(|held| held.reach != Reach::Connecting);
        let reach = match tokio::time::timeout(PINGS_EVERY * 2, settled).await {
            Ok(Ok(held)) => held.reach.clone(),
            _ => Reach::Connecting,
        };
        match reach {
            Reach::Live { .. } => Ok(Far {
                asks,
                _heard: heard,
            }),
            Reach::Away { why } => Err(Refusal::conflict(format!("That machine is away: {why}"))),
            Reach::Refused { code, why } => Err(Refusal::new(code, why)),
            Reach::Connecting => Err(Refusal::conflict(
                "That machine is not reached yet: ask again in a moment.",
            )),
        }
    }

    /// Makes this machine and the one of `unite.host_key` one network,
    /// asking that one through `far`: what is answered, and the entries to
    /// hand back there once it is, where this machine joined its network.
    async fn unite(
        &self,
        owner: Owner,
        by: Option<DeviceId>,
        unite: &Unite,
        far: &Far,
    ) -> Result<(United, Option<Vec<Entry>>), Refusal> {
        let named = |name: &str| name.trim().chars().take(NAME_MOST).collect::<String>();
        let names = (named(&unite.name), named(&unite.here));
        match self.uniting(owner, by, &unite.host_key, &names, far).await {
            Ok(then) => Ok((United::ONE, then)),
            Err(Stop::Refused(refusal)) => Err(refusal),
            Err(Stop::There(mut refusal)) => {
                refusal.message = format!("{}: {}", names.0, refusal.message);
                Err(refusal)
            }
            Err(Stop::Unanswered(method)) => {
                let united = United {
                    united: false,
                    at: Some(Uniting::of(method)),
                    why: Some(format!("{} gave no answer in time to {method}.", names.0)),
                };
                Ok((united, None))
            }
        }
    }

    /// The steps that make this machine and the one of `host_key`, read by
    /// `name`, `here` being this one's, one network, from both logs as
    /// they are: the entries to hand back there once answered, where this
    /// machine joined its network.
    async fn uniting(
        &self,
        owner: Owner,
        by: Option<DeviceId>,
        host_key: &str,
        (name, here): &(String, String),
        far: &Far,
    ) -> Result<Option<Vec<Entry>>, Stop> {
        let theirs: Theirs = far.ask("network.list", json!({})).await?;
        if theirs.host_key != host_key {
            let why = format!("{name} answers by another host key than the one asked.");
            return Err(Refusal::conflict(why).into());
        }
        // Nothing is changed with one from before the network.
        let Some(machines) = theirs.machines else {
            let why = format!("{name}'s Banda is from before the network: update Banda there.");
            return Err(Refusal::invalid(why).into());
        };
        let mine = self.host_key_text();
        let ours = self.machines();
        let in_here = ours.iter().any(|one| one.host_key == host_key);
        let in_there = machines.iter().any(|one| one.host_key == mine);
        if in_here && in_there {
            // One network: each takes what the other lacks, as where the
            // last take was cut.
            let params = json!({ "entries": self.entries() });
            let back: Vec<Entry> = far.ask("network.take", params).await?;
            self.takes(owner, back).await?;
            return Ok(None);
        }
        // The one that admitted the other before takes it in; else the
        // one with other machines does, and this machine where neither has.
        let there_takes = !in_here && (in_there || machines.len() > 1);
        let joins_with_others = if there_takes {
            ours.len() > 1
        } else {
            machines.len() > 1
        };
        if joins_with_others {
            let why = format!(
                "{name} and {here} are each in a network with other machines. Remove one from \
                 its network first."
            );
            return Err(Refusal::conflict(why).into());
        }
        if there_takes {
            let params = json!({ "host_key": mine, "name": here });
            let entries: Vec<Entry> = far.ask("network.admit", params).await?;
            let joined = self.joins(owner, entries, by).await?;
            return Ok(Some(joined.entries));
        }
        let admit = Admit {
            host_key: host_key.to_owned(),
            name: name.clone(),
        };
        let entries = self.admits(owner, admit, by).await?;
        let joined: Joining = far
            .ask("network.join", json!({ "entries": entries }))
            .await?;
        self.takes(owner, joined.entries).await?;
        Ok(None)
    }

    /// [`Paired::admit`], off the runtime's threads.
    async fn admits(
        &self,
        owner: Owner,
        admit: Admit,
        by: Option<DeviceId>,
    ) -> Result<Vec<Entry>, Refusal> {
        let paired = self.clone();
        written(move || paired.admit(owner, admit, by)).await
    }

    /// [`Paired::join`], off the runtime's threads; the sessions of this
    /// machine's devices end a moment after, each to come in again as the
    /// device the network it joined knows.
    async fn joins(
        &self,
        owner: Owner,
        entries: Vec<Entry>,
        caller: Option<DeviceId>,
    ) -> Result<Joining, Refusal> {
        let paired = self.clone();
        let joining = written(move || paired.join(owner, entries, caller)).await?;
        let ended = self.clone();
        tokio::spawn(async move {
            tokio::time::sleep(crate::JOINED_ENDS_AFTER).await;
            ended.ended();
        });
        Ok(joining)
    }

    /// The go there ([`Paired::go_as`]) of the window or its hold, and
    /// on by a pairing handed since where the door refuses this ID.
    pub(crate) async fn goes_there(
        &self,
        doors: &dyn crate::going::Hello,
        at: &At,
        machine: &mut crate::Machine,
        seed: &crate::dialled::Seed,
        door: bool,
        retry: bool,
    ) -> Result<Left, Refusal> {
        let attempt = self.attempt(at, machine, retry);
        let door = door || attempt == Attempt::Rejoin;
        let (went, unknown) = self.go_as(doors, machine, seed, door, attempt).await?;
        if !unknown || attempt == Attempt::Rejoin {
            self.let_machine_in(&went, machine, seed, &[]);
            return Ok(went);
        }
        let on = self.goes_on(doors, at, machine, seed, door).await?;
        Ok(on.unwrap_or(went))
    }

    /// The door just refused `machine`'s ID, by any road: once more by
    /// another one it was said to have there, if any, at its `door` too or one
    /// it did not have. A relay's refusal names no ID, so an invitation
    /// can come before that word (#5166).
    pub(crate) async fn goes_on(
        &self,
        doors: &dyn crate::going::Hello,
        at: &At,
        machine: &mut crate::Machine,
        seed: &crate::dialled::Seed,
        door: bool,
    ) -> Result<Option<Left>, Refusal> {
        let Ok(record) = self.going_as(None, &machine.host_key, seed) else {
            return Ok(None);
        };
        let Some(now) = self.handed_since(at, machine, &record) else {
            return Ok(None);
        };
        let door = door || now.relay.is_none() || now.door != machine.door;
        let newer = now.device > machine.device;
        let attempt = Attempt::Renewed { newer };
        let (went, _) = self.go_as(doors, &now, seed, door, attempt).await?;
        let live = self.let_machine_in(&went, &now, seed, &[machine.device]);
        // One that did not get in is waited on as its record says.
        *machine = if live { now } else { record };
        Ok(Some(went))
    }

    /// Whether a go was let in as the device `now` says, its door having
    /// `refused` these: every road goes by that one from then on.
    fn let_machine_in(
        &self,
        went: &Left,
        now: &crate::Machine,
        seed: &crate::dialled::Seed,
        refused: &[DeviceId],
    ) -> bool {
        let live = matches!(went.0, Reach::Live { .. });
        if live {
            self.known_as(&seed.public_text(), now, refused);
        }
        live
    }

    /// The machine of `was`, whose door just refused that device, by
    /// another device this one has there: as the member it is paired it
    /// again, as its `record` says now, or as the other of what a window
    /// handed and what ssh heard. The network's own word of a
    /// member stands.
    fn handed_since(
        &self,
        at: &At,
        was: &crate::Machine,
        record: &crate::Machine,
    ) -> Option<crate::Machine> {
        let again = self.paired_again(at, was);
        if let Some(new) = again.filter(|new| new.device != was.device) {
            return Some(new);
        }
        let mut now = record.clone();
        if now.device == was.device && !self.is_other(&was.host_key) {
            let ids = self.ids_there(&at.0, &was.host_key);
            now.device = ids.into_iter().find(|one| *one != was.device)?;
        }
        (now.device != was.device).then_some(now)
    }

    /// A retry from the window or its hold can bring a new pairing.
    /// Use the roads just handed to it until the logs meet.
    fn attempt(&self, at: &At, machine: &mut crate::Machine, retry: bool) -> Attempt {
        let new = match self.0.dialler.reaches.of(at) {
            _ if !retry => None,
            Some(Reach::Refused {
                code: banda_kernel::Code::Revoked,
                ..
            }) => self.paired_again(at, machine),
            // A restart forgets the refusal. If the signed roads just
            // failed, a retry can try a different road in the new hand.
            // With the same roads, keep trying the network's own ID.
            Some(Reach::Away { .. }) => self.paired_again(at, machine).filter(|new| {
                (new.door.is_some() && new.door != machine.door)
                    || (new.relay.is_some() && new.relay != machine.relay)
            }),
            _ => None,
        };
        let Some(new) = new else {
            return Attempt::of(retry);
        };
        *machine = new;
        Attempt::Rejoin
    }

    /// The other member paired this key again before the logs met.
    /// Use the hand only to prove the key there and catch up. A
    /// hand from before a join cannot override the network's own ID.
    fn paired_again(&self, at: &At, machine: &crate::Machine) -> Option<crate::Machine> {
        if !self.is_other(&machine.host_key) {
            return None;
        }
        // Without a road in the log, the hand already names the new
        // device there. The key still identifies its old record here.
        let mut new = self.handed_to(&at.0, &machine.host_key)?;
        // A fresh hand cannot restore a relay the member withdrew.
        if machine.relay.is_none() {
            new.relay = None;
        }
        (new.has_road() && self.awaiting_log(&new)).then_some(new)
    }

    /// A hand can survive a restart before the log confirms the new
    /// pairing. A member can name that ID only while catching up.
    /// A machine outside this network has its own IDs.
    pub(crate) fn awaiting_log(&self, machine: &crate::Machine) -> bool {
        let log = self.0.log.lock().unwrap();
        let read = log.read();
        read.signs(&machine.host_key)
            && !read
                .devices
                .iter()
                .any(|one| one.ids().any(|id| id == machine.device))
    }

    /// The new pairing counts only after this member's log confirms
    /// that it is the same key under the new id: whether it does, or its
    /// refusal, none where the log did not come or was not taken here.
    pub(crate) async fn confirmed_pairing(
        &self,
        session: &mut dyn crate::Welcomed,
        host_key: &str,
        device: DeviceId,
        key: crate::going::PublicKey,
    ) -> Result<bool, Option<Refusal>> {
        let entries = Self::their_log(session)
            .await
            .map_err(|_| session.revoked())?;
        let here = self.clone();
        let host = host_key.to_owned();
        let proved = written(move || here.proves_pairing(entries, &host, device, key)).await;
        if let Some(no) = session.revoked() {
            return Err(Some(no));
        }
        Ok(proved.map_err(|_| None)? && self.is_other(host_key))
    }

    /// The hold can start again between admission here and the first
    /// join there. Until then only that machine knows its ID for the
    /// device. Check its own log without taking it into ours.
    fn proves_pairing(
        &self,
        entries: Vec<Entry>,
        host_key: &str,
        device: DeviceId,
        key: crate::going::PublicKey,
    ) -> Result<bool, Refusal> {
        let _changing = self.0.changing.lock().unwrap();
        let mut log = self.0.log.lock().unwrap();
        let mine = self.host_key_text();
        if !log.read().signs(host_key) || host_key == mine {
            return Ok(false);
        }
        if entries.first() == log.entries().first() {
            self.taken(&mut log, entries)?;
            // A join whose answer was lost can make the ID in the
            // hello an alias. Resolve it as the door does.
            let paired = self
                .key_of(device)
                .or_else(|| self.key_of(log.read().now_of(&mine, device)?));
            return Ok(paired == Some(key));
        }
        // Once it has signed here, no log from before the join counts.
        if log.signed_by(host_key) {
            return Ok(false);
        }
        let there = log::Log::joined(&self.0.state, entries).map_err(internal)?;
        let read = there.read();
        let key = crate::URL_SAFE_NO_PAD.encode(key.as_bytes());
        Ok(read.signing().map(|one| one.key.as_str()).eq([host_key])
            && read.devices.iter().any(|one| {
                one.paired_at == host_key
                    && one.device.id == device
                    && one.device.key == key
                    && one.only_at.is_none()
                    && one.removed_at.is_none()
            })
            && log
                .read()
                .devices
                .iter()
                .any(|one| one.device.key == key && one.removed_for(&mine).is_none()))
    }

    /// Read the log on a device's existing session with a member. A
    /// machine may have no door or relay of its own for a meeting.
    pub(crate) async fn learn_log(&self, session: &mut dyn crate::Welcomed) -> Result<(), Refusal> {
        let entries = Self::their_log(session).await?;
        self.takes(Owner::machine(), entries).await?;
        Ok(())
    }

    async fn their_log(session: &mut dyn crate::Welcomed) -> Result<Vec<Entry>, Refusal> {
        let read = session.ask("network.log", json!({}));
        let answer = match tokio::time::timeout(crate::PINGS_EVERY, read).await {
            Ok(Ok(answer)) => answer,
            Ok(Err(Some(no))) => return Err(no),
            _ => {
                return Err(Refusal::app_unavailable(
                    "That machine did not answer with its log.",
                ));
            }
        };
        serde_json::from_value(answer)
            .map_err(|_| Refusal::invalid("That machine answered no log."))
    }

    /// [`Paired::take`], off the runtime's threads.
    async fn takes(&self, owner: Owner, entries: Vec<Entry>) -> Result<Vec<Entry>, Refusal> {
        let paired = self.clone();
        written(move || paired.take(owner, entries)).await
    }
}

impl United {
    /// The two are one network.
    const ONE: United = United {
        united: true,
        at: None,
        why: None,
    };
}

impl Paired {
    /// Keeps `log` over `old`, the one this machine leaves for it, which
    /// stays beside it: a stop on the way leaves one of them whole. The
    /// copy goes by the time of its last entry, so one tried again writes
    /// no second one.
    fn leaves_for(&self, old: &log::Log, log: &log::Log) -> std::io::Result<()> {
        let file = self.0.state.join(log::FILE);
        let left = file.with_extension(format!("{}.left", old.last_at()));
        std::fs::copy(&file, left)?;
        log.keep()
    }

    /// Admits the machine `admit` describes to the network, by `by`'s
    /// gesture: it signs for it from here on. Answers the log, for that
    /// machine to join by. One admitted already stays as it is.
    pub(crate) fn admit(
        &self,
        owner: Owner,
        admit: Admit,
        by: Option<DeviceId>,
    ) -> Result<Vec<Entry>, Refusal> {
        let name = machine_named(&admit.name, &admit.host_key)?;
        let _changing = self.0.changing.lock().unwrap();
        let had = {
            let log = self.0.log.lock().unwrap();
            // A removal names its member by the key alone.
            if (log.read().devices.iter()).any(|one| one.device.key == admit.host_key) {
                return Err(Refusal::conflict(
                    "This key is a device's: a machine is admitted by its host key.",
                ));
            }
            (log.read().machines.iter())
                .find(|one| one.key == admit.host_key)
                .map(|one| one.removed_at.is_some())
        };
        match had {
            Some(false) => {}
            Some(true) => {
                return Err(Refusal::conflict(
                    "This machine was removed from the network: its key joins no more. It \
                     joins again by a new host key.",
                ));
            }
            None => {
                let machine = log::Admitted {
                    key: admit.host_key,
                    name: name.to_owned(),
                };
                self.record(owner, by, log::Does::Admit { machine })?;
            }
        }
        Ok(self.entries())
    }

    /// Takes in the entries of the network's log this machine lacks, as a
    /// machine of the network, or a device that reaches both, hands them;
    /// answers the log it has then, for the other to take.
    pub(crate) fn take(&self, _: Owner, entries: Vec<Entry>) -> Result<Vec<Entry>, Refusal> {
        let _changing = self.0.changing.lock().unwrap();
        let mut log = self.0.log.lock().unwrap();
        self.taken(&mut log, entries)?;
        Ok(log.entries().to_vec())
    }

    /// Has `log` take in `entries`, and the door read the devices so. A
    /// machine they remove from the network lets go of that log, put aside,
    /// and begins a network of its own, where its devices join again: by a
    /// new ID, so the two networks go by two (ADR 0164, decision 2), and
    /// with what was said there ([`Paired::carry_said`]).
    pub(crate) fn taken(&self, log: &mut log::Log, entries: Vec<Entry>) -> Result<(), Refusal> {
        let Some(mut taken) = log.with(entries).map_err(internal)? else {
            return Ok(());
        };
        if taken.read().signs(&self.host_key_text()) {
            taken.keep().map_err(internal)?;
        } else {
            let (state, host) = (&self.0.state, &self.0.host);
            let mut anew = log::Log::begin(state, host, PersonId::new(), now_ms());
            self.carry_said(&taken, &mut anew);
            self.leaves_for(log, &anew).map_err(internal)?;
            taken = anew;
        }
        *log = taken;
        self.settled(log, None)
    }

    /// Joins the network whose log `entries` is, which admitted this
    /// machine: it keeps that log from here on, with the devices it had
    /// added to it, and puts its own aside. Answers the log, for the
    /// network's other machines to take, and the device `caller` is in
    /// it. The sessions of its devices are to end after ([`Paired::ended`]):
    /// each may be another device here now. A machine in a network with
    /// others joins no second one.
    pub(crate) fn join(
        &self,
        _: Owner,
        entries: Vec<Entry>,
        caller: Option<DeviceId>,
    ) -> Result<Joining, Refusal> {
        let _changing = self.0.changing.lock().unwrap();
        let host_key = self.host_key_text();
        let mut log = self.0.log.lock().unwrap();
        let mut mine = self.0.known.lock().unwrap().clone();
        let key = (mine.iter().find(|one| Some(one.id) == caller)).map(|one| one.key.clone());
        if entries.first() == log.entries().first() {
            // Its own network: there is only what it lacks to take.
            self.taken(&mut log, entries)?;
        } else {
            if log.read().signing().count() > 1 {
                return Err(Refusal::conflict(
                    "This machine is in a network with other machines. Remove it there \
                     first, on another of them.",
                ));
            }
            let mut theirs = log::Log::joined(&self.0.state, entries).map_err(internal)?;
            if !theirs.read().signs(&host_key) {
                return Err(Refusal::invalid(
                    "That network has not admitted this machine: admit it there first, by \
                     its host key.",
                ));
            }
            let mut moved = Vec::new();
            // What it appends changes none of what that network had.
            let there = theirs.read().devices.clone();
            for one in mine.iter().filter(|one| one.removed_at.is_none()) {
                // A device that network has, or removed, stays as it says.
                let had = there.iter().rfind(|had| had.device.key == one.key);
                if had.is_some_and(|had| had.removed_at.is_some()) {
                    continue;
                }
                let id = match had {
                    Some(had) => had.device.id,
                    None if there.iter().any(|had| had.device.id == one.id) => DeviceId::new(),
                    None => one.id,
                };
                if id != one.id {
                    moved.push((one.id, id));
                }
                let (at, by, does) = match had {
                    Some(had) if !one.here || had.device.window_of.as_ref() == Some(&host_key) => {
                        // The id it had here is its own there too, as where
                        // two logs meet: a `hello` by it comes in (#4698).
                        if had.ids().any(|was| was == one.id) || had.only_at.is_some() {
                            continue;
                        }
                        let device = log::Joined {
                            window_of: None,
                            ..joined(one, one.id, &host_key)
                        };
                        (one.added_at, None, log::Does::Add { device })
                    }
                    Some(_) => {
                        let key = one.key.clone();
                        (now_ms(), one.added_by, log::Does::Window { key })
                    }
                    None => {
                        let device = joined(one, id, &host_key);
                        (one.added_at, one.added_by, log::Does::Add { device })
                    }
                };
                // One too long for an entry pairs again.
                let _ = theirs.append(&self.0.host, at, by, does);
            }
            // Where its door is served, so the log it answers, which the
            // network's other machines take, says it already.
            let doors = self.0.doors.lock().unwrap().clone().unwrap_or_default();
            let relay = self.relay();
            if !doors.is_empty() || relay.is_some() {
                let does = log::Does::Doors { doors, relay };
                let _ = theirs.append(&self.0.host, now_ms(), None, does);
            }
            // And the logins it holds, its owner's ID here, and what its
            // Person said, for the same reason.
            let logins = self.0.logins.lock().unwrap().clone().unwrap_or_default();
            if !logins.is_empty() {
                let _ = theirs.append(&self.0.host, now_ms(), None, log::Does::Logins { logins });
            }
            self.carry_said(&log, &mut theirs);
            // Each moved is known by its id there too, which that log does not
            // say was another here: what it was handed is kept by both before
            // the log, so stopped between the two, neither loses it.
            let there_too: Vec<PairedDevice> = (moved.iter())
                .filter_map(|&(was, id)| {
                    let one = mine.iter().find(|one| one.id == was)?;
                    Some(PairedDevice { id, ..one.clone() })
                })
                .collect();
            mine.extend(there_too);
            self.write_handed(&mine).map_err(internal)?;
            // So is where its pushes go.
            let pushes = self.0.pushes.all();
            for (was, now) in moved {
                if let Some((_, to)) = pushes.iter().find(|(id, _)| *id == was) {
                    let _ = self.0.pushes.keep(now, Some(to.clone()));
                }
            }
            self.leaves_for(&log, &theirs).map_err(internal)?;
            *self.0.known.lock().unwrap() = mine;
            *log = theirs;
            self.settle(&mut log, None)?;
        }
        let known = self.0.known.lock().unwrap();
        let live = |one: &&PairedDevice| one.removed_at.is_none() && Some(&one.key) == key.as_ref();
        Ok(Joining {
            device: known.iter().find(live).map(|one| one.id),
            entries: log.entries().to_vec(),
        })
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use banda_kernel::{Code, PersonId};
    use std::sync::{Arc, Mutex};

    /// How the other machine answers a test's unite.
    #[derive(Clone, Copy)]
    enum Answers {
        All,
        /// It runs this method, and its answer is lost on the way back.
        Lost(&'static str),
        /// It refuses this method.
        Refuses(&'static str),
        /// It is from before the network: its list says no machines.
        Before,
    }

    pub(crate) fn machine() -> (tempfile::TempDir, Paired) {
        let dir = tempfile::tempdir().unwrap();
        let paired = Paired::open(dir.path(), PersonId::new()).unwrap();
        (dir, paired)
    }

    fn signing(paired: &Paired) -> Vec<String> {
        let log = paired.0.log.lock().unwrap();
        log.read().signing().map(|one| one.key.clone()).collect()
    }

    /// `joins` joins the network of `into`, by hand.
    pub(crate) fn pair(into: &Paired, joins: &Paired) {
        let owner = Owner::machine();
        let admit = Admit {
            host_key: joins.host_key_text(),
            name: "another".to_owned(),
        };
        let admitted = into.admit(owner, admit, None).unwrap();
        let joined = joins.join(owner, admitted, None).unwrap();
        into.take(owner, joined.entries).unwrap();
    }

    fn uniting(there: &Paired) -> Unite {
        Unite {
            host_key: there.host_key_text(),
            name: "mac".to_owned(),
            here: "arc".to_owned(),
        }
    }

    /// The machine `there`, as a hold there asks it: each method asked is
    /// kept, and answered as `answers` says.
    fn far(there: &Paired, answers: Answers) -> (Far, Arc<Mutex<Vec<&'static str>>>) {
        let (asks, mut asked) = mpsc::channel::<AskedThere>(crate::holding::ASKS_MOST);
        let (there, said) = (there.clone(), Arc::new(Mutex::new(Vec::new())));
        let kept = said.clone();
        tokio::spawn(async move {
            while let Some(AskedThere {
                method,
                params,
                answer,
            }) = asked.recv().await
            {
                kept.lock().unwrap().push(method);
                let owner = Owner::machine();
                let entries = || {
                    serde_json::from_value::<Entries>(params.clone())
                        .unwrap()
                        .entries
                };
                let answered = match method {
                    _ if matches!(answers, Answers::Refuses(it) if it == method) => Err(
                        Refusal::forbidden("Only an admin of this machine does that."),
                    ),
                    // What a later engine says more is passed over.
                    "network.list" if matches!(answers, Answers::Before) => {
                        Ok(json!({ "host_key": there.host_key_text(), "devices": [] }))
                    }
                    "network.list" => Ok(json!({
                        "host_key": there.host_key_text(),
                        "machines": signing(&there).iter()
                            .map(|key| json!({ "host_key": key, "added_at": 1 }))
                            .collect::<Vec<_>>(),
                        "devices": [],
                        "later": true,
                    })),
                    "network.admit" => {
                        (there.admit(owner, serde_json::from_value(params).unwrap(), None))
                            .map(|entries| json!(entries))
                    }
                    "network.join" => there
                        .join(owner, entries(), None)
                        .map(|joined| json!(joined)),
                    "network.take" => there.take(owner, entries()).map(|entries| json!(entries)),
                    other => panic!("asked {other}, which an engine from before may not answer"),
                };
                if !matches!(answers, Answers::Lost(it) if it == method) {
                    let _ = answer.send(answered.map_err(Some));
                }
            }
        });
        let held = Held::of(Reach::Live {
            road: crate::road::Road::Relay,
        });
        let _heard = watch::channel(held).1;
        (Far { asks, _heard }, said)
    }

    async fn unite(
        here: &Paired,
        there: &Paired,
        far: &Far,
    ) -> Result<(United, Option<Vec<Entry>>), Refusal> {
        here.unite(Owner::machine(), None, &uniting(there), far)
            .await
    }

    #[tokio::test]
    async fn two_machines_alone_are_made_one_network_and_asked_again_take_what_they_lack() {
        let ((_a, arc), (_m, mac)) = (machine(), machine());
        let (far, asked) = far(&mac, Answers::All);
        assert_eq!(unite(&arc, &mac, &far).await.unwrap(), (United::ONE, None));
        assert_eq!(*asked.lock().unwrap(), ["network.list", "network.join"]);
        assert_eq!(signing(&arc).len(), 2);
        assert_eq!(signing(&arc), signing(&mac));
        assert_eq!(unite(&arc, &mac, &far).await.unwrap(), (United::ONE, None));
        assert_eq!(asked.lock().unwrap()[2..], ["network.list", "network.take"]);
        assert_eq!(arc.entries(), mac.entries());
    }

    /// A join that ran there, its answer lost, is said as the step to ask
    /// again from; asked again, the two are one (#3352).
    #[tokio::test]
    async fn a_unite_cut_after_the_join_there_is_ended_by_asking_again() {
        let ((_a, arc), (_m, mac)) = (machine(), machine());
        let (cut, _) = far(&mac, Answers::Lost("network.join"));
        let (united, _) = unite(&arc, &mac, &cut).await.unwrap();
        let why = "mac gave no answer in time to network.join.".to_owned();
        let stopped = United {
            united: false,
            at: Some(Uniting::Join),
            why: Some(why),
        };
        assert_eq!(united, stopped);
        assert_eq!(signing(&mac).len(), 2, "it joined there");
        let (far, asked) = far(&mac, Answers::All);
        assert_eq!(unite(&arc, &mac, &far).await.unwrap().0, United::ONE);
        assert_eq!(*asked.lock().unwrap(), ["network.list", "network.take"]);
        assert_eq!(arc.entries(), mac.entries());
    }

    /// Where the other machine has others, this one joins its network: an
    /// admit there whose answer was lost is admitted still as it is asked
    /// again, and this machine joins.
    #[tokio::test]
    async fn a_unite_cut_after_the_admit_there_joins_its_network_as_asked_again() {
        let ((_a, arc), (_m, mac), (_d, devbox)) = (machine(), machine(), machine());
        pair(&mac, &devbox);
        let (cut, _) = far(&mac, Answers::Lost("network.admit"));
        let (united, _) = unite(&arc, &mac, &cut).await.unwrap();
        assert_eq!(united.at, Some(Uniting::Admit));
        assert!(
            signing(&mac).contains(&arc.host_key_text()),
            "admitted there"
        );
        let (far, asked) = far(&mac, Answers::All);
        let (united, then) = unite(&arc, &mac, &far).await.unwrap();
        assert_eq!(united, United::ONE);
        assert_eq!(*asked.lock().unwrap(), ["network.list", "network.admit"]);
        assert_eq!(signing(&arc).len(), 3, "it keeps that network's log");
        assert_eq!(
            then.unwrap(),
            arc.entries(),
            "handed back there once answered"
        );
    }

    /// Two in networks with others are refused by code, before anything
    /// is asked to change; a refusal there comes as it came, with its
    /// code; a machine this device holds no road to is not found.
    #[tokio::test]
    async fn what_a_unite_refuses_it_says_by_code() {
        let ((_a, arc), (_m, mac), (_d, devbox), (_p, m1)) =
            (machine(), machine(), machine(), machine());
        pair(&arc, &devbox);
        pair(&mac, &m1);
        let (far_, asked) = far(&mac, Answers::All);
        let refused = unite(&arc, &mac, &far_).await.unwrap_err();
        assert_eq!(refused.code, Code::Conflict, "{refused:?}");
        assert_eq!(*asked.lock().unwrap(), ["network.list"]);

        let ((_a, arc), (_m, mac)) = (machine(), machine());
        let (refusing, _) = far(&mac, Answers::Refuses("network.join"));
        let refused = unite(&arc, &mac, &refusing).await.unwrap_err();
        let said = (
            "mac: Only an admin of this machine does that.",
            Code::Forbidden,
        );
        assert_eq!((refused.message.as_str(), refused.code), said);

        let Err(none) = arc.holding_at(None, &mac.host_key_text()).await else {
            panic!("no hold, no unite");
        };
        assert_eq!(none.code, Code::NotFound, "{none:?}");

        // One from before the network is told to update, and nothing is
        // admitted here.
        let ((_a, arc), (_m, mac)) = (machine(), machine());
        let (before, asked) = far(&mac, Answers::Before);
        let refused = unite(&arc, &mac, &before).await.unwrap_err();
        assert_eq!(refused.code, Code::Invalid, "{refused:?}");
        assert_eq!(*asked.lock().unwrap(), ["network.list"]);
        assert_eq!(signing(&arc), [arc.host_key_text()]);
    }

    /// Two unites at once wait on no lock of each other's, and end as one
    /// network.
    #[tokio::test]
    async fn two_unites_at_once_end_as_one_network() {
        let ((_a, arc), (_m, mac)) = (machine(), machine());
        let ((one, _), (two, _)) = (far(&mac, Answers::All), far(&mac, Answers::All));
        let (first, second) = tokio::join!(unite(&arc, &mac, &one), unite(&arc, &mac, &two));
        assert_eq!(
            (first.unwrap().0, second.unwrap().0),
            (United::ONE, United::ONE)
        );
        assert_eq!(signing(&arc), signing(&mac));
        let (far, _) = far(&mac, Answers::All);
        unite(&arc, &mac, &far).await.unwrap();
        assert_eq!(arc.entries(), mac.entries());
    }
}
