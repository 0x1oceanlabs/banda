//! A Person's own part of the network, as `network.mine` says it to them
//! (#4105): their devices, the invitations of theirs that let one in, and
//! where this machine's door is served, which an invitation's links
//! carry. `network.list`, which says every Person's, is an admin's.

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
    /// Those of their devices that take pushes from this machine.
    pub pushed: Vec<DeviceId>,
    /// Where this machine's door is served beyond loopback now.
    pub doors: Vec<String>,
    /// The relay machine.toml names; none where it names none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub relay: Option<String>,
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

    /// The invitations `person` made for a device of their own that let
    /// one in: one with a role brought another Person's.
    fn used_by(&self, person: PersonId) -> Vec<Used> {
        self.used_where(|one| one.holds.person == person && one.holds.role.is_none())
    }
}

impl NetworkModule {
    pub(super) async fn mine(&self, call: Call, _: Nothing) -> Result<Mine, Refusal> {
        let person = call.own(Right::Read).await?;
        let pushed = self.paired.pushed().remove(&person).unwrap_or_default();
        Ok(Mine {
            devices: self.paired.own_devices(person),
            invited: self.paired.used_by(person),
            pushed,
            doors: self.doors().await,
            relay: self.paired.relay(),
        })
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
