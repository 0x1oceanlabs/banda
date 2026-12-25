//! The network as `network.shown` says it to whoever may read: its
//! machines, its devices and its relay, with no key in it.

use banda_kernel::methods::Nothing;
use banda_kernel::{Call, Refusal, Right};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{DeviceKind, NetworkModule, machine_name};

/// The network, as `network.shown` says it to whoever may read: with no
/// key in it. One who only reads the machine that answers is told that
/// machine and the relay alone: no other, and no devices.
#[derive(Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "network/")]
pub struct Shown {
    /// The machines that sign for it, the first first.
    pub machines: Vec<ShownMachine>,
    /// The devices let in at their doors, the oldest first: to any
    /// Person but the owner, their own alone.
    pub devices: Vec<ShownDevice>,
    /// The relay machine.toml names, where this machine is reached by
    /// its host key when its doors do not answer (ADR 0177, decision 4):
    /// a device that joined at a door keeps it, as one that joined
    /// through it does. None where it names none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub relay: Option<String>,
}

/// A machine of the network, in [`Shown`].
#[derive(Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "network/")]
pub struct ShownMachine {
    /// What the machine that admitted it calls it; for the network's
    /// first, what its door says; none where that one says no door.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub name: Option<String>,
    /// It is the machine that answers.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[ts(optional, as = "Option<bool>")]
    pub here: bool,
    /// Where its door is served beyond its loopback, each as
    /// `https://name[:port]`; none where it says none.
    pub doors: Vec<String>,
    /// When it began the network or was admitted, in ms since the epoch.
    #[ts(type = "number")]
    pub added_at: i64,
}

/// A device of the network, in [`Shown`].
#[derive(Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "network/")]
pub struct ShownDevice {
    /// What the Person reads it by: "Roma's Mac".
    pub name: String,
    pub kind: DeviceKind,
    /// It is the own window of the machine that answers.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[ts(optional, as = "Option<bool>")]
    pub here: bool,
    /// It came in by an invitation.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[ts(optional, as = "Option<bool>")]
    pub invited: bool,
    /// When it was paired, in ms since the epoch.
    #[ts(type = "number")]
    pub added_at: i64,
}

impl NetworkModule {
    pub(super) async fn shown(&self, call: Call, _: Nothing) -> Result<Shown, Refusal> {
        // This machine's doors as they are served now, as `list` says
        // them: the log says them later, and only while it has room.
        let served = self.doors().await;
        let members = self.paired.0.members.borrow().clone();
        let machines = (members.into_iter())
            .map(|one| {
                let doors = if one.here { served.clone() } else { one.doors };
                ShownMachine {
                    // The network's first was admitted by no name: its
                    // door says one.
                    name: machine_name(one.name, &doors),
                    here: one.here,
                    doors,
                    added_at: one.added_at,
                }
            })
            .collect();
        let devices = (self.shown_devices(&call).await.into_iter())
            .map(|one| ShownDevice {
                name: one.name,
                kind: one.kind,
                here: one.here,
                invited: one.invited,
                added_at: one.added_at,
            })
            .collect();
        let mut shown = Shown {
            machines,
            devices,
            relay: self.paired.relay(),
        };
        // One who only reads is told of this machine (#3418).
        if call.allowed(Right::Write).await.is_err() {
            shown.machines.retain(|one| one.here);
        }
        Ok(shown)
    }
}
