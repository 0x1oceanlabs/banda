//! A Person's own part of the network, as `network.mine` says it to them
//! (#4105): their devices, the invitations of theirs that let one in, and
//! where this machine's door is served, which an invitation's links
//! carry; and the removal of a device of their own (#4121).
//! `network.list` and `network.remove`, of every Person's, are an admin's.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::*;

/// What `network.mine` answers.
#[derive(Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "network/")]
pub struct Mine {
    /// The caller's own devices, the oldest first.
    pub devices: Vec<PairedDevice>,
    /// The invitations the caller made that let a device in, as
    /// `network.list` says them.
    pub invited: Vec<Used>,
    /// The invitations the caller made for a device of their own that may
    /// let one in still, as `network.list` says them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub waits: Option<Vec<String>>,
    /// Those of their devices that take pushes from this machine.
    pub pushed: Vec<DeviceId>,
    /// Where this machine's door is served beyond loopback now.
    pub doors: Vec<String>,
    /// The relay machine.toml names; none where it names none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub relay: Option<String>,
    /// The device whose session asks, which `remove_own` keeps (#4158);
    /// none for a program on the machine.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub calling: Option<DeviceId>,
    /// Those of `devices` the caller may remove (`network.remove_own`):
    /// all but `calling` and this machine's own window, and none to a
    /// viewer (#4169). Absent from an engine before it, which a reader
    /// that defaults it takes for none.
    #[serde(default)]
    #[ts(optional, as = "Option<Vec<DeviceId>>")]
    pub removable: Vec<DeviceId>,
}

/// What `network.remove_own` answers, for the window to word.
#[derive(Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "removed", rename_all = "snake_case")]
#[ts(export, export_to = "network/")]
pub enum RemovedOwn {
    /// It was the caller's, and is removed: its sessions end.
    Removed,
    /// No device is paired by that ID now: removed already, or never.
    Gone,
    /// Another Person's, which stays an admin's to remove.
    NotYours,
    /// The one whose session asks, which is kept: removed, it would shut
    /// its Person out. Another of theirs, or an admin, removes it (#4158).
    ThisDevice,
}

impl Paired {
    /// `person`'s own devices: the owner's in the network's log, where a
    /// device that names no Person is theirs; another Person's kept apart.
    pub(super) fn own_devices(&self, person: PersonId) -> Vec<PairedDevice> {
        let devices = match self.owner_of(person) {
            Some(_) => self.named(),
            None => self.listed_apart(),
        };
        let theirs = |device: &PairedDevice| device.person == Some(person);
        devices.into_iter().filter(theirs).collect()
    }
}

impl NetworkModule {
    pub(super) async fn mine(&self, call: Call, _: Nothing) -> Result<Mine, Refusal> {
        let person = call.own(Right::Read).await?;
        let pushed = self.paired.pushed().remove(&person).unwrap_or_default();
        let devices = self.paired.own_devices(person);
        let removable = match call.allowed(Right::Write).await.is_ok() {
            true => removable(&call, &devices),
            false => Vec::new(),
        };
        // Those for a device of their own: one with a role brings another's.
        let (waits, invited) = self.paired.uses(|holds| holds.owners(person));
        Ok(Mine {
            devices,
            removable,
            waits: Some(waits),
            invited,
            pushed,
            doors: self.doors().await,
            relay: self.paired.relay(),
            calling: call.device(),
        })
    }

    /// Removes `device` where it is the caller's own, as `network.remove`
    /// removes it: whose it is, the Person the call is signed in as says,
    /// never what the caller sends (#4121).
    pub(super) async fn remove_own(
        &self,
        call: Call,
        Remove { device }: Remove,
    ) -> Result<RemovedOwn, Refusal> {
        let person = person(&call)?;
        let (paired, by, gesture) = (self.paired.clone(), call.participant(), call.device());
        call.command(move |tx| {
            let own = paired.own_devices(person);
            if !own.iter().any(|one| one.id == device) {
                return Ok(match paired.paired_now(device) {
                    Some(_) => RemovedOwn::NotYours,
                    None => RemovedOwn::Gone,
                });
            }
            if gesture == Some(device) {
                return Ok(RemovedOwn::ThisDevice);
            }
            // Said once it is removed: a member's another road took first is
            // gone; the owner's is refused as `network.remove` refuses it.
            let removed = match paired.owner_of(person) {
                Some(owner) => {
                    paired.remove(owner, device, gesture)?;
                    true
                }
                None => paired.remove_apart(device, gesture)?,
            };
            if !removed {
                return Ok(RemovedOwn::Gone);
            }
            went::say(tx, &device.to_string(), by)?;
            Ok(RemovedOwn::Removed)
        })
        .await
    }

    /// The devices `network.shown` tells `call`'s caller of: to a Person,
    /// or their Agent, their own, which are the network's to its owner
    /// (#4105); to one who only reads, none (#3418). A caller who stands
    /// as no Person, as an Agent whose Person is not known, is told the
    /// network's where it administers the machine, and none else.
    pub(super) async fn shown_devices(&self, call: &Call) -> Vec<PairedDevice> {
        if call.allowed(Right::Write).await.is_err() {
            return Vec::new();
        }
        match call.own(Right::Read).await {
            Ok(person) => self.paired.own_devices(person),
            Err(_) if call.allowed(Right::Administer).await.is_ok() => self.paired.listed(),
            Err(_) => Vec::new(),
        }
    }
}

/// Of `devices`, those `call`'s caller may remove, as `network.remove` and
/// `network.remove_own` hold it: none the device whose session asks
/// (#4158, #4169), nor a machine's own window, which pairs itself again
/// (ADR 0124, decision 6).
pub(super) fn removable(call: &Call, devices: &[PairedDevice]) -> Vec<DeviceId> {
    let calling = call.device();
    let kept = |one: &&PairedDevice| one.here || Some(one.id) == calling;
    devices
        .iter()
        .filter(|one| !kept(one))
        .map(|one| one.id)
        .collect()
}
