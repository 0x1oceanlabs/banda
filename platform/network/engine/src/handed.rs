//! The machines a device reaches beside this one: the network's, and
//! those it was handed (`network.hand`), as `handed.json` keeps them on
//! disk. A machine handed by its relay alone has no door, and
//! an engine from before takes a door only as text: it reads the whole
//! file as none where one machine has no door, and every device loses
//! what it was handed. So a door is kept as text, empty for none (#3045).
//! That engine keeps no relay: a machine handed by its relay alone, which
//! it writes again, comes back with no road, and is read as none.
//!
//! Beside what a window handed or brought by ssh, `said.json` keeps
//! the roads each machine says it has (`Said`), by its host key, as a hold heard
//! them there: a road the window handed none of, as the relay of one
//! joined at its door, or the door on the tailnet of one joined through
//! its relay. What a window handed it proved, or the Person wrote, so
//! that wins. Only a hold writes the file, and a window's `network.hand`
//! never, so neither undoes the other (#3045 PR 5).

use crate::PairedDevice;
use crate::files::{keep_json, read_or_none};
use crate::going::PublicKey;
use crate::invited::Owner;
use banda_kernel::{DeviceId, Refusal};
use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::Path;
use ts_rs::TS;

/// Another machine a device was let in on, as the window that let it in
/// hands it over (ADR 0124, decision 6): where its door is served, the
/// host key it proves there, and the device it is there. This machine
/// vouches for none of it: the Person's window said so, and the device
/// checks the host key at that door itself.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize, JsonSchema, TS)]
#[ts(export, export_to = "network/")]
pub struct Machine {
    /// What it says it is called: "devbox".
    pub name: String,
    /// Its host key, public: Ed25519, as base64url.
    pub host_key: String,
    /// Where its door is served: `https://devbox.example.ts.net`; none
    /// for one reached through its relay alone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub door: Option<String>,
    /// The relay it is dialled at by its host key, as it says it: none
    /// where it names none, or said none yet (ADR 0164, decision 3, as
    /// amended 2026-12-12).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub relay: Option<String>,
    /// The device this one is on that machine.
    pub device: DeviceId,
}

/// Whose machines `machines` is asked.
#[derive(Debug, Default, JsonSchema, TS)]
#[ts(export, export_to = "network/")]
pub struct Reaching {
    /// The device a program on the machine asks for. A device leaves it
    /// out, or names itself.
    #[ts(optional)]
    pub(crate) device: Option<DeviceId>,
}

/// With no params at all it reads as with none named, as it took none
/// before it took a device.
impl<'de> Deserialize<'de> for Reaching {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        struct Said {
            #[serde(default)]
            device: Option<DeviceId>,
        }
        let said = Option::<Said>::deserialize(deserializer)?;
        Ok(Self {
            device: said.and_then(|said| said.device),
        })
    }
}

/// Who asks for the machines a device reaches.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Asks {
    /// That device, of itself.
    Device(DeviceId),
    /// A program on this machine, of the device it names. It is told the
    /// rows of this machine's `hosts.toml` too, which no device is.
    Program(Option<DeviceId>),
}

/// Who asks `machines`: the device `asks`, or a program on the machine, of
/// the device it `named`. A device that names another is refused: it reads
/// no other's roads.
pub(crate) fn reaching(asks: Option<DeviceId>, named: Option<DeviceId>) -> Result<Asks, Refusal> {
    match (asks, named) {
        (Some(own), Some(other)) if own != other => Err(Refusal::forbidden(
            "A device hears the machines it reaches itself, not another's.",
        )),
        (Some(own), _) => Ok(Asks::Device(own)),
        (None, named) => Ok(Asks::Program(named)),
    }
}

#[derive(Debug, Deserialize, JsonSchema, TS)]
#[ts(export, export_to = "network/")]
pub struct Hand {
    pub(crate) device: DeviceId,
    /// The other machines it was let in on.
    pub(crate) machines: Vec<Machine>,
}

/// What `network.unhand` is asked: the device, and the machine it lets go of.
#[derive(Debug, Deserialize, JsonSchema, TS)]
#[ts(export, export_to = "network/")]
pub struct Unhand {
    pub(crate) device: DeviceId,
    /// The machine's host key.
    pub(crate) host_key: String,
}

/// The roads a machine handed or brought says it has, itself (`network.shown`
/// there): its first door on the tailnet, and its relay.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
pub(crate) struct Said {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) door: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) relay: Option<String>,
}

impl Said {
    /// Read only the machine's own doors and its relay. Another version
    /// of Banda may say more in `network.shown` than this one knows.
    pub(crate) fn from_shown(answer: serde_json::Value) -> Result<Self, serde_json::Error> {
        #[derive(Deserialize)]
        struct ShownRoads {
            #[serde(default)]
            machines: Vec<ShownRow>,
            #[serde(default)]
            relay: Option<String>,
        }

        #[derive(Deserialize)]
        struct ShownRow {
            #[serde(default)]
            here: bool,
            #[serde(default)]
            doors: Vec<String>,
        }

        let shown: ShownRoads = serde_json::from_value(answer)?;
        let here = shown.machines.into_iter().find(|one| one.here);
        Ok(Self {
            door: here.and_then(|here| here.doors.into_iter().next()),
            relay: shown.relay,
        })
    }
}

/// What machines handed or brought say of their own roads, by host key, as
/// `said.json` keeps it.
pub(crate) type Says = HashMap<String, Said>;

/// A machine's answer from before it joined may still be on disk.
/// For a member, only the log can add an address to a hand.
fn said_by<'a>(says: &'a Says, log: &crate::log::Read, key: &str) -> Option<&'a Said> {
    says.get(key).filter(|_| !log.signs(key))
}

/// A machine as the file keeps it.
#[derive(Deserialize, Serialize)]
struct Kept {
    name: String,
    host_key: String,
    /// Empty for none.
    #[serde(default)]
    door: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    relay: Option<String>,
    device: DeviceId,
}

impl Machine {
    /// Whether it says a road to it: a door, a relay or both.
    pub(crate) fn has_road(&self) -> bool {
        self.door.is_some() || self.relay.is_some()
    }

    /// Whether `relay`, as a Person may write it, is the one it is at.
    pub(crate) fn at_relay(&self, relay: &str) -> bool {
        self.relay.is_some() && self.relay == relay_origin(relay)
    }
}

/// A machine's relay as it is kept, its origin; none for one that is no
/// http or https address, or too long.
pub(crate) fn relay_origin(relay: &str) -> Option<String> {
    crate::log::relay_said(relay).filter(|origin| origin.len() <= crate::ORIGIN_MOST)
}

/// What `file` keeps, but a machine with no road; none where it is
/// missing or does not read.
pub(crate) fn read(file: &Path) -> Vec<(DeviceId, Vec<Machine>)> {
    let kept: Vec<(DeviceId, Vec<Kept>)> = read_or_none(file);
    let machine = |one: Kept| Machine {
        name: one.name,
        host_key: one.host_key,
        door: Some(one.door).filter(|door| !door.is_empty()),
        relay: one.relay,
        device: one.device,
    };
    (kept.into_iter())
        .map(|(id, machines)| {
            let machines = machines.into_iter().map(machine).filter(Machine::has_road);
            (id, machines.collect())
        })
        .collect()
}

/// What each device in `known` was handed, by its id, but those handed
/// nothing.
pub(crate) fn rows(known: &[PairedDevice]) -> impl Iterator<Item = (DeviceId, &Vec<Machine>)> {
    (known.iter())
        .filter(|one| !one.machines.is_empty())
        .map(|one| (one.id, &one.machines))
}

/// What remains of each hand as the log changes device IDs. The same
/// rule applies to the hands on disk at startup and those still in
/// memory when two machines meet.
pub(super) fn for_log<'a>(
    read: &crate::log::Read,
    host_key: &str,
    machines: impl Fn(DeviceId) -> Option<&'a Vec<Machine>>,
) -> impl Fn(&crate::log::Member) -> Vec<Machine> {
    // A window can take a new invitation while this machine still
    // has its old id. Carry only the hand that already names the new
    // id at the machine that signed that add for this very key. All
    // other hands end with the removal, even after a restart.
    let mut again = HashMap::new();
    for old in read
        .devices
        .iter()
        .filter(|one| one.removed_for(host_key).is_some())
    {
        for machine in old.ids().filter_map(&machines).flatten() {
            again.insert(
                (&old.device.key, machine.device, &machine.host_key),
                machine,
            );
        }
    }
    move |one| {
        let device = &one.device;
        let mut handed = one.ids().find_map(&machines).cloned().unwrap_or_default();
        if handed.is_empty()
            && one.paired_at != host_key
            && let Some(machine) = again.get(&(&device.key, device.id, &one.paired_at))
        {
            handed.push((*machine).clone());
        }
        handed.retain(|machine| !crate::gone(read, machine));
        handed
    }
}

/// Keeps `handed` in `file`.
pub(crate) fn keep<'a>(
    file: &Path,
    handed: impl IntoIterator<Item = (DeviceId, &'a Vec<Machine>)>,
) -> std::io::Result<()> {
    let kept = |one: &Machine| Kept {
        name: one.name.clone(),
        host_key: one.host_key.clone(),
        door: one.door.clone().unwrap_or_default(),
        relay: one.relay.clone(),
        device: one.device,
    };
    let handed: Vec<(DeviceId, Vec<Kept>)> = (handed.into_iter())
        .map(|(id, machines)| (id, machines.iter().map(kept).collect()))
        .collect();
    keep_json(file, &handed)
}

/// The most other machines a device is handed.
pub(crate) const MACHINES_MOST: usize = 64;

impl crate::NetworkModule {
    pub(super) async fn hand(
        &self,
        call: banda_kernel::Call,
        hand: Hand,
    ) -> Result<PairedDevice, Refusal> {
        let (owner, paired) = (self.owners(&call)?, self.paired.clone());
        crate::written(move || paired.hand(owner, hand.device, hand.machines)).await
    }

    pub(super) async fn unhand(
        &self,
        call: banda_kernel::Call,
        unhand: Unhand,
    ) -> Result<PairedDevice, Refusal> {
        let (owner, paired) = (self.owners(&call)?, self.paired.clone());
        crate::written(move || paired.unhand(owner, unhand.device, &unhand.host_key)).await
    }
}

impl crate::Paired {
    /// Keeps other machines `device` was let in on, beside those it had
    /// (ADR 0152, decision 6): one handed again by its host key is as
    /// handed now, and one past the most is refused in words, those it
    /// had taken all the same.
    pub(crate) fn hand(
        &self,
        _: Owner,
        device: DeviceId,
        machines: Vec<Machine>,
    ) -> Result<PairedDevice, Refusal> {
        if machines.len() > MACHINES_MOST {
            return Err(Refusal::invalid(format!(
                "A device is handed {MACHINES_MOST} machines at most."
            )));
        }
        let mut machines = machines;
        for machine in &mut machines {
            crate::machine_named(&machine.name, &machine.host_key)?;
            if !machine.has_road() {
                return Err(Refusal::invalid(
                    "A machine is handed with its door, its relay or both.",
                ));
            }
            if (machine.door.as_deref()).is_some_and(|door| crate::door_host(door).is_none()) {
                return Err(Refusal::invalid(
                    "A machine's door is an https address with no path: https://name or \
                     https://name:port.",
                ));
            }
            // Kept as its origin, as the log keeps one.
            if let Some(relay) = &mut machine.relay {
                *relay = relay_origin(relay).ok_or_else(|| {
                    Refusal::invalid("A machine's relay is an http or https address.")
                })?;
            }
        }
        let _changing = self.0.changing.lock().unwrap();
        let mine = |one: &PairedDevice| one.id == device && one.removed_at.is_none();
        // Handed as it is already: nothing changes, nor moves in order.
        if let Some(one) = self.0.known.lock().unwrap().iter().find(|one| mine(one))
            && machines.iter().all(|now| one.machines.contains(now))
        {
            return Ok(one.clone());
        }
        // One the network removed is handed to none: a window that
        // reaches it still may name it.
        machines.retain(|one| !crate::gone(self.0.log.lock().unwrap().read(), one));
        let mut known = self.0.known.lock().unwrap().clone();
        let Some(one) = known.iter_mut().find(|one| mine(one)) else {
            return Err(Refusal::not_found("This machine has no such device."));
        };
        // A machine handed again is as handed now; one not handed now
        // stays, as a window hands only the machines it reaches. Past the
        // most, those it had are still taken as handed now, the new ones
        // are refused in words, and none is let go of unsaid (ADR 0152,
        // decision 6, as amended 2026-12-16).
        let had = |now: &Machine| one.machines.iter().any(|was| was.host_key == now.host_key);
        let new = machines.iter().filter(|now| !had(now)).count();
        let over = one.machines.len() + new > MACHINES_MOST;
        let refused = || {
            Refusal::conflict(format!(
                "A device reaches {MACHINES_MOST} other machines at most: remove one before you \
                 add another."
            ))
        };
        if over {
            machines.retain(had);
            // Nothing it had changes: nothing is written, nor said.
            if machines.iter().all(|now| one.machines.contains(now)) {
                return Err(refused());
            }
        }
        one.machines
            .retain(|had| machines.iter().all(|now| now.host_key != had.host_key));
        one.machines.extend(machines);
        let handed = one.clone();
        self.keep_handed(known)?;
        if over {
            return Err(refused());
        }
        Ok(handed)
    }

    /// Lets `device` go of the machine of the host key `host_key` it was
    /// handed: it reaches it no more, unless that machine is of this
    /// machine's network, which hands it its members itself. One it was
    /// not handed is let go already.
    pub(crate) fn unhand(
        &self,
        _: Owner,
        device: DeviceId,
        host_key: &str,
    ) -> Result<PairedDevice, Refusal> {
        crate::host_key_fits(host_key)?;
        // The window took its row out before it asked: the file is as meant.
        self.rows_settled();
        let _changing = self.0.changing.lock().unwrap();
        let mut known = self.0.known.lock().unwrap().clone();
        let Some(one) = (known.iter_mut()).find(|one| one.id == device && one.removed_at.is_none())
        else {
            return Err(Refusal::not_found("This machine has no such device."));
        };
        let had = one.machines.len();
        one.machines.retain(|machine| machine.host_key != host_key);
        if one.machines.len() == had {
            // The window removes its row before asking to unhand it. An
            // ssh row has no hand to write, but its listeners must reread.
            if self.brought_as(host_key, &one.key).is_some() {
                self.0.kept.send_modify(|kept| *kept += 1);
            }
            return Ok(one.clone());
        }
        let let_go = one.clone();
        self.keep_handed(known)?;
        Ok(let_go)
    }

    /// The IDs the device of the public key `by` may have at the machine
    /// of `host_key`, in the order a road says hello by them until its door
    /// takes one ([`Paired::known_as`]): what ssh heard and what a window
    /// handed (#5208). That machine makes them by its clock, so the later
    /// comes first; a member's may be made at any machine of the network,
    /// and there ssh's own does.
    pub(crate) fn ids_there(&self, by: &PublicKey, host_key: &str) -> Vec<DeviceId> {
        let key = URL_SAFE_NO_PAD.encode(by.as_bytes());
        let heard = self.brought_as(host_key, &key);
        let both = [heard, self.handed_to(by, host_key)];
        let mut ids: Vec<_> = both.into_iter().flatten().map(|one| one.device).collect();
        if !self.is_other(host_key) {
            ids.sort_by(|one, two| two.cmp(one));
        }
        ids.dedup();
        ids
    }

    /// The machine of `host_key` as a window handed it to its device of
    /// the public key `by`.
    pub(crate) fn handed_to(&self, by: &PublicKey, host_key: &str) -> Option<Machine> {
        let here = self.paired_by(&URL_SAFE_NO_PAD.encode(by.as_bytes()))?;
        (here.machines.into_iter()).find(|m| m.host_key == host_key)
    }

    /// The door of `now` let the device of `key` in as this one, by any
    /// road: the row that brought it and what a window handed go by it
    /// from now on, but not where a later one was handed that the door did
    /// not refuse in that go (`refused`): it came as the hello was on its
    /// way. A member's log speaks for what was handed of it.
    pub(crate) fn known_as(&self, key: &str, now: &Machine, refused: &[DeviceId]) {
        let row = self.brought_anew(key, now);
        let handed = match self.is_other(&now.host_key) {
            true => Ok(()),
            false => self.handed_anew(key, now, refused),
        };
        if let Err(no) = row.and(handed) {
            tracing::warn!(
                why = no.message,
                "the ID it let this device in as is not kept"
            );
        }
    }

    /// `machine` of the record as its door let this device in, as `device`.
    /// An ID handed as that hello was on its way was let in by no door: the
    /// record names it, and the session is not the record's then. A
    /// member's log speaks for its ID.
    pub(crate) fn let_in_as(&self, machine: Machine, device: DeviceId) -> Machine {
        match self.is_other(&machine.host_key) {
            true => machine,
            false => Machine { device, ..machine },
        }
    }

    /// The door of `now` let the device of `key` in as this one: what a
    /// window handed of it names no other from now on, in this run also
    /// where it cannot be written.
    fn handed_anew(&self, key: &str, now: &Machine, refused: &[DeviceId]) -> Result<(), Refusal> {
        let other = |one: &Machine| {
            one.host_key == now.host_key
                && (one.device < now.device
                    || (one.device > now.device && refused.contains(&one.device)))
        };
        let had = |one: &PairedDevice| {
            crate::invited::paired_by(one, key) && one.machines.iter().any(other)
        };
        if !self.0.known.lock().unwrap().iter().any(had) {
            return Ok(());
        }
        let _changing = self.0.changing.lock().unwrap();
        let mut known = self.0.known.lock().unwrap().clone();
        for one in known.iter_mut().filter(|one| had(one)) {
            for handed in one.machines.iter_mut().filter(|one| other(one)) {
                handed.device = now.device;
            }
        }
        let written = self.write_handed(&known).map_err(crate::internal);
        *self.0.known.lock().unwrap() = known;
        self.0.kept.send_modify(|kept| *kept += 1);
        written
    }

    /// Writes what each device in `known` was handed, whole.
    pub(crate) fn write_handed(&self, known: &[PairedDevice]) -> std::io::Result<()> {
        keep(&self.0.handed_file, rows(known))
    }

    /// Writes what each device in `known` was handed, whole, and only then
    /// has the door read `known`.
    fn keep_handed(&self, known: Vec<PairedDevice>) -> Result<(), Refusal> {
        self.write_handed(&known).map_err(crate::internal)?;
        *self.0.known.lock().unwrap() = known;
        self.0.kept.send_modify(|kept| *kept += 1);
        Ok(())
    }

    /// The other machines `device` reaches beside this one: those of this
    /// machine's network that say a door or a relay, at the first door
    /// each says in the log, as the device it is here; then those it was
    /// handed that are none of them, as machines from before the network
    /// and members that say no road, as one admitted here that never
    /// joined: as it was handed, the device that machine paired with it,
    /// which is all it knows (#3352), and by a road it says itself where it
    /// was handed none. A member it was handed keeps the name
    /// it was handed by, which the device knows it by. A row brought by
    /// ssh for this device has the roads the machine says it has, unless
    /// the log knows that machine already. None for one this
    /// machine lets in no more, and for a caller that is no device.
    pub(crate) fn reached(&self, device: Option<DeviceId>) -> Vec<Machine> {
        self.reached_of(|one| Some(one.id) == device)
    }

    /// The machines the device of `key` reaches ([`Paired::reached`]),
    /// whichever id a join gave it: found and read at once, so one that
    /// comes meanwhile is never seen halfway.
    pub(crate) fn reached_by(&self, key: &PublicKey) -> Vec<Machine> {
        let key = URL_SAFE_NO_PAD.encode(key.as_bytes());
        self.reached_of(|one| one.key == key)
    }

    fn reached_of(&self, it: impl Fn(&PairedDevice) -> bool) -> Vec<Machine> {
        let brought = self.brought_rows();
        // The log before the devices, as in settle. Only its in-memory
        // view distinguishes a withdrawn relay from one never named.
        let log = self.0.log.lock().unwrap();
        let known = self.0.known.lock().unwrap();
        let Some(device) = (known.iter()).find(|one| one.removed_at.is_none() && it(one)) else {
            return Vec::new();
        };
        let handed = |key: &str| device.machines.iter().find(|one| one.host_key == key);
        let here = self.host_key_text();
        let mut machines: Vec<Machine> = (log.read().signing())
            .filter(|one| one.key != here && (!one.doors.is_empty() || one.relay.is_some()))
            .filter_map(|one| {
                let had = handed(&one.key);
                let door = (one.doors.first().cloned()).or_else(|| had?.door.clone());
                let relay = (one.relay.clone()).or_else(|| had?.relay.clone());
                // The network's first has no name another gave it: its
                // door's, then, or by its host key where it says none.
                let named = || crate::door_name(door.as_deref()?);
                let keyed = || format!("machine {}", one.key.get(..6).unwrap_or_default());
                let before = had.map(|had| had.name.clone());
                Some(Machine {
                    name: (before.or_else(|| one.name.clone()).or_else(named))
                        .unwrap_or_else(keyed),
                    host_key: one.key.clone(),
                    door,
                    relay,
                    device: device.id,
                })
                .filter(Machine::has_road)
            })
            .collect();
        let says = self.0.says.lock().unwrap();
        let mut more: Vec<_> = (device.machines.iter())
            .filter(|one| !(machines.iter()).any(|member| member.host_key == one.host_key))
            .cloned()
            .collect();
        // A row belongs to one device. The log speaks for its members,
        // even one removed or one that no longer names any road.
        let mut seen: HashSet<_> = log.read().machines.iter().map(|one| &one.key).collect();
        let handed = more.len();
        for row in &brought {
            if !device.brings(&row.key) || row.host_key == here || !seen.insert(&row.host_key) {
                continue;
            }
            // A window and ssh may each have heard which device it is
            // there: the later one first, as ssh does (`ids_there`).
            let had = more[..handed]
                .iter_mut()
                .find(|one| one.host_key == row.host_key);
            if let Some(had) = had {
                had.device = had.device.max(row.device);
            } else if says.contains_key(&row.host_key) {
                more.push(row.machine());
            }
        }
        for mut machine in more {
            if let Some(said) = said_by(&says, log.read(), &machine.host_key) {
                machine.door = machine.door.or_else(|| said.door.clone());
                machine.relay = machine.relay.or_else(|| said.relay.clone());
            }
            machines.push(machine);
        }
        // A member with no roads left can still be in the handed list.
        // Neither the hand nor a hold restores a relay it withdrew (#3086).
        let withdrawn: HashSet<_> = (log.read().signing())
            .filter(|one| one.named_relay && one.relay.is_none())
            .map(|one| &one.key)
            .collect();
        machines.retain_mut(|machine| {
            if withdrawn.contains(&machine.host_key) {
                machine.relay = None;
            }
            machine.has_road()
        });
        machines
    }

    /// What a hold heard at `host_key`, a door and a relay of the forms a
    /// window hands, each other one as none. Whether that changed what is
    /// kept. Keep only machines a device was handed or brought, and only
    /// once written, as `known` is.
    pub(crate) fn says_roads(&self, host_key: &str, said: Said) -> Result<bool, Refusal> {
        let said = Said {
            door: said.door.filter(|door| crate::door_host(door).is_some()),
            relay: said.relay.as_deref().and_then(relay_origin),
        };
        let _changing = self.0.changing.lock().unwrap();
        // It could have joined while the hold waited for its answer.
        if self.is_other(host_key) {
            return Ok(false);
        }
        let mut says = self.0.says.lock().unwrap().clone();
        if says.get(host_key) == Some(&said) {
            return Ok(false);
        }
        says.insert(host_key.to_owned(), said);
        let known = self.0.known.lock().unwrap();
        let handed = |key: &String| {
            (known.iter()).any(|one| one.machines.iter().any(|machine| &machine.host_key == key))
        };
        let brought = self.0.brought.lock().unwrap();
        let rows: HashSet<_> = brought.iter().map(|one| &one.host_key).collect();
        says.retain(|key, _| rows.contains(key) || handed(key));
        drop(brought);
        drop(known);
        keep_json(&self.0.said_file, &says).map_err(crate::internal)?;
        *self.0.says.lock().unwrap() = says;
        self.0.kept.send_modify(|kept| *kept += 1);
        Ok(true)
    }

    /// The doors of the other machines of this machine's network, as
    /// each says them, and of those its devices were handed, each once,
    /// as `name` or `name:port`, or the door it says itself where it was
    /// handed none: where a page this machine serves may connect besides
    /// its own door.
    pub fn other_doors(&self) -> Vec<String> {
        let here = self.host_key_text();
        let log = self.0.log.lock().unwrap();
        let mut doors: Vec<String> = (log.read().signing())
            .filter(|one| one.key != here)
            .flat_map(|one| &one.doors)
            .filter_map(|door| crate::door_host(door))
            .map(str::to_owned)
            .collect();
        let known = self.0.known.lock().unwrap();
        let says = self.0.says.lock().unwrap();
        let said = |machine: &Machine| {
            said_by(&says, log.read(), &machine.host_key)?
                .door
                .as_deref()
        };
        doors.extend(
            (known.iter())
                .filter(|one| one.removed_at.is_none())
                .flat_map(|one| &one.machines)
                .filter_map(|machine| machine.door.as_deref().or_else(|| said(machine)))
                .filter_map(crate::door_host)
                .map(str::to_owned),
        );
        doors.sort();
        doors.dedup();
        doors
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A machine as Stable 0.2697 reads `handed.json` (tag `v0.2697.0`,
    /// `platform/network/engine/src/lib.rs`), with `read_or_none` as it
    /// is there: the whole file, or none.
    #[derive(Debug, Deserialize)]
    #[allow(dead_code)]
    struct Before {
        name: String,
        host_key: String,
        door: String,
        device: DeviceId,
    }

    #[test]
    fn an_engine_from_before_reads_a_handed_file_whole_with_a_machine_that_has_no_door() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("handed.json");
        let machine = |name: &str, door: Option<&str>, relay: Option<&str>| Machine {
            name: name.to_owned(),
            host_key: "a".repeat(43),
            door: door.map(str::to_owned),
            relay: relay.map(str::to_owned),
            device: DeviceId::new(),
        };
        let devbox = machine("devbox", Some("https://devbox.example.ts.net"), None);
        let away = machine("away", None, Some("https://relay.example.net"));
        let both = vec![devbox, away];
        let (window, phone) = (DeviceId::new(), DeviceId::new());
        let first = both[..1].to_vec();
        keep(&file, [(window, &both), (phone, &first)]).unwrap();
        // Read back as it was.
        assert_eq!(
            read(&file),
            vec![(window, both.clone()), (phone, both[..1].to_vec())]
        );
        // As 0.2697 reads it: whole, the one with no door as an empty one,
        // which its window takes no row of.
        let bytes = std::fs::read(&file).unwrap();
        let before: Vec<(DeviceId, Vec<Before>)> = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(before.len(), 2);
        assert_eq!(before[0].1[1].door, "");
        // The form it would refuse whole, a machine with no door at all.
        let mut missing: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        missing[0][1][1].as_object_mut().unwrap().remove("door");
        assert!(serde_json::from_value::<Vec<(DeviceId, Vec<Before>)>>(missing).is_err());
    }

    #[test]
    fn a_machine_handed_is_reached_by_a_road_it_says_where_it_was_handed_none() {
        use base64::Engine as _;
        let dir = tempfile::tempdir().unwrap();
        let paired = crate::Paired::open(dir.path(), banda_kernel::PersonId::new()).unwrap();
        let encode = |byte| base64::engine::general_purpose::URL_SAFE_NO_PAD.encode([byte; 32]);
        let add = crate::tests::add(&encode(7), "phone");
        let phone = paired.add_as(add, None, paired.0.owner).unwrap().id;
        let key = encode(8);
        let handed = Machine {
            name: "arc".to_owned(),
            host_key: key.clone(),
            door: None,
            relay: Some("https://relay.example.net".to_owned()),
            device: DeviceId::new(),
        };
        let owner = crate::invited::Owner::machine();
        paired.hand(owner, phone, vec![handed]).unwrap();
        let roads = |paired: &crate::Paired| {
            let arc = paired.reached(Some(phone)).pop().unwrap();
            (arc.door, arc.relay)
        };
        let door = || Some("https://arc.example.ts.net".to_owned());
        let said = Said {
            door: door(),
            relay: Some("https://other.example.net".to_owned()),
        };
        assert!(paired.says_roads(&key, said.clone()).unwrap());
        // Its door is the one it says; its relay the one it was handed.
        let both = (door(), Some("https://relay.example.net".to_owned()));
        assert_eq!(roads(&paired), both);
        assert_eq!(paired.other_doors(), ["arc.example.ts.net"]);
        // The same again changes nothing; kept for the engine's next start.
        assert!(!paired.says_roads(&key, said).unwrap());
        let again = crate::Paired::open(dir.path(), banda_kernel::PersonId::new()).unwrap();
        assert_eq!(roads(&again), both);
        // A door that is none of the forms a window hands is none.
        let odd = Said {
            door: Some("ftp://arc".to_owned()),
            relay: None,
        };
        assert!(paired.says_roads(&key, odd).unwrap());
        assert_eq!(roads(&paired).0, None);
        // What a machine handed to none says is not kept.
        assert!(paired.says_roads(&encode(9), Said::default()).unwrap());
        assert!(!paired.0.says.lock().unwrap().contains_key(&encode(9)));
    }

    #[test]
    fn a_relay_the_member_withdrew_is_not_restored_by_a_hand_or_a_hold() {
        use crate::joining::tests::{machine, pair};
        let ((at_arc, arc), (_at_mac, mac)) = (machine(), machine());
        let add = crate::tests::add(&URL_SAFE_NO_PAD.encode([7; 32]), "phone");
        let phone = arc.add_as(add, None, arc.0.owner).unwrap().id;
        let owner = Owner::machine;
        let old = Some("https://old.example.net".to_owned());
        let handed = Machine {
            name: "Mac".to_owned(),
            host_key: mac.host_key_text(),
            device: DeviceId::new(),
            door: None,
            relay: old.clone(),
        };
        arc.hand(owner(), phone, vec![handed.clone()]).unwrap();
        // A hold can keep a relay only before the machine joins.
        let key = handed.host_key.clone();
        let cached = Said {
            door: None,
            relay: old.clone(),
        };
        assert!(arc.says_roads(&key, cached.clone()).unwrap());
        assert_eq!(arc.0.says.lock().unwrap()[&key], cached);
        let door = "https://mac.example.ts.net".to_owned();
        mac.served_at(vec![door.clone()]);
        pair(&arc, &mac);
        let reached = |arc: &crate::Paired| arc.reached(Some(phone));
        // A machine from before the log said relays keeps the handed road.
        assert_eq!(reached(&arc)[0].relay, old);

        let relay = Some("https://relay.example.net".to_owned());
        let (says, at) = tokio::sync::watch::channel(None);
        mac.0.relay.set(at).unwrap();
        let tell = |arc: &crate::Paired, relay| {
            says.send_replace(relay);
            mac.say_doors().unwrap();
            arc.take(owner(), mac.entries()).unwrap();
        };
        // The announcement and withdrawal reach arc together. Its last
        // view of the Mac's doors alone would look unchanged.
        says.send_replace(relay.clone());
        mac.say_doors().unwrap();
        tell(&arc, None);
        let here = &reached(&arc)[0];
        assert_eq!(here.relay, None);
        assert_eq!(here.door, Some(door.clone()));
        assert_eq!((&here.name, here.device), (&handed.name, phone));

        // With no road left the handed relay cannot bring the row back.
        mac.served_at(Vec::new());
        tell(&arc, None);
        assert!(reached(&arc).is_empty());
        // Nor can the relay cached by that hold, even after a restart.
        let by_door = Machine {
            door: Some(door),
            relay: None,
            ..handed
        };
        arc.hand(owner(), phone, vec![by_door.clone()]).unwrap();
        assert_eq!(reached(&arc), std::slice::from_ref(&by_door));
        drop(arc);
        let again = crate::Paired::open(at_arc.path(), banda_kernel::PersonId::new()).unwrap();
        assert_eq!(again.0.says.lock().unwrap()[&key], cached);
        assert_eq!(reached(&again), [by_door]);
        tell(&again, relay.clone());
        assert_eq!(reached(&again)[0].relay, relay);
    }

    /// After a rollback, an engine from before writes the file again with
    /// no relay: a machine handed by its relay alone comes back with no
    /// road, and is read as none.
    #[test]
    fn a_machine_an_engine_from_before_left_with_no_road_is_read_as_none() {
        use base64::Engine as _;
        let dir = tempfile::tempdir().unwrap();
        let paired = crate::Paired::open(dir.path(), banda_kernel::PersonId::new()).unwrap();
        let key = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode([7; 32]);
        let add = crate::tests::add(&key, "phone");
        let phone = paired.add_as(add, None, paired.0.owner).unwrap().id;
        let rewritten = serde_json::json!([[phone, [{
            "name": "away",
            "host_key": base64::engine::general_purpose::URL_SAFE_NO_PAD.encode([8; 32]),
            "door": "",
            "device": DeviceId::new(),
        }]]]);
        let file = dir.path().join("handed.json");
        keep_json(&file, &rewritten).unwrap();
        let again = crate::Paired::open(dir.path(), banda_kernel::PersonId::new()).unwrap();
        assert!(again.listed()[0].machines.is_empty());
        assert!(again.reached(Some(phone)).is_empty());
    }
}
