//! The machines a device reaches beside this one: the network's, and
//! those it was handed (`network.hand`), as `handed.json` keeps them on
//! disk. A machine handed by its relay alone has no door, and
//! an engine from before takes a door only as text: it reads the whole
//! file as none where one machine has no door, and every device loses
//! what it was handed. So a door is kept as text, empty for none (#3045).
//! That engine keeps no relay: a machine handed by its relay alone, which
//! it writes again, comes back with no road, and is read as none.

use crate::PairedDevice;
use crate::files::{keep_json, read_or_none};
use banda_kernel::{DeviceId, Refusal};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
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

/// The device `machines` answers for: the one that asks, or the one a
/// program on the machine names. A device that names another is refused:
/// it reads no other's roads.
pub(crate) fn reaching(
    asks: Option<DeviceId>,
    named: Option<DeviceId>,
) -> Result<Option<DeviceId>, Refusal> {
    match (asks, named) {
        (Some(own), Some(other)) if own != other => Err(Refusal::forbidden(
            "A device hears the machines it reaches itself, not another's.",
        )),
        (own, named) => Ok(own.or(named)),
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

impl crate::Paired {
    /// The other machines `device` reaches beside this one: those of this
    /// machine's network that say a door or a relay, at the first door
    /// each says in the log, as the device it is here; then those it was
    /// handed that are none of them, as machines from before the network
    /// and members that say no road. A member it was handed keeps the name
    /// it was handed by, which the device knows it by, and one that said no
    /// road in the log yet, as it never joined, the device that machine
    /// paired too. None for one this machine lets in no more, and for a
    /// caller that is no device.
    pub(crate) fn reached(&self, device: Option<DeviceId>) -> Vec<Machine> {
        let known = self.0.known.lock().unwrap();
        let it = |one: &&PairedDevice| Some(one.id) == device && one.removed_at.is_none();
        let Some(device) = known.iter().find(it) else {
            return Vec::new();
        };
        let handed = |key: &str| device.machines.iter().find(|one| one.host_key == key);
        let mut machines: Vec<Machine> = (self.0.members.borrow().iter())
            .filter(|one| !one.here)
            .filter_map(|one| {
                // What it says no more, or an engine from before never
                // said: the road handed stands.
                let had = handed(&one.host_key);
                let door = (one.doors.first().cloned()).or_else(|| had?.door.clone());
                let relay = (one.relay.clone()).or_else(|| had?.relay.clone());
                // The network's first has no name another gave it: its
                // door's, then, or by its host key where it says none.
                let named = || crate::door_name(door.as_deref()?);
                let keyed = || format!("machine {}", one.host_key.get(..6).unwrap_or_default());
                let before = had.map(|had| had.name.clone());
                Some(Machine {
                    name: (before.or_else(|| one.name.clone()).or_else(named))
                        .unwrap_or_else(keyed),
                    host_key: one.host_key.clone(),
                    door,
                    relay,
                    // One that joined says its roads, and has the device
                    // as the network does; one admitted here that never
                    // joined, as Add's join was lost, knows it only as it
                    // paired it (#3352).
                    device: match had {
                        Some(had) if one.doors.is_empty() && one.relay.is_none() => had.device,
                        _ => device.id,
                    },
                })
                .filter(Machine::has_road)
            })
            .collect();
        let more: Vec<Machine> = (device.machines.iter())
            .filter(|one| !(machines.iter()).any(|member| member.host_key == one.host_key))
            .cloned()
            .collect();
        machines.extend(more);
        machines
    }

    /// The doors of the other machines of this machine's network, as
    /// each says them, and of those its devices were handed, each once,
    /// as `name` or `name:port`: where a page this machine serves may
    /// connect besides its own door.
    pub fn other_doors(&self) -> Vec<String> {
        let mut doors: Vec<String> = (self.0.members.borrow().iter())
            .filter(|one| !one.here)
            .flat_map(|one| &one.doors)
            .filter_map(|door| crate::door_host(door))
            .map(str::to_owned)
            .collect();
        let known = self.0.known.lock().unwrap();
        doors.extend(
            (known.iter())
                .filter(|one| one.removed_at.is_none())
                .flat_map(|one| &one.machines)
                .filter_map(|machine| crate::door_host(machine.door.as_deref()?))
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
