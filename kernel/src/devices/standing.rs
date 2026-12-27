//! Who has a session at the door: a device's record and the machine's
//! members say it, at its `hello` and for as long as its session lasts.

use super::{Device, Door, left, revoked, unexpected};
use crate::access::{Members, Role};
use crate::{DeviceId, PersonId, Refusal, now_ms};
use std::collections::BTreeMap;
use tokio::sync::watch;

/// Whether `paired` has a session here now, or why not. A device's Person
/// is let in while they are a member (ADR 0179, decision 1), and a guest,
/// which stands as the Person who expected it, while they are one and its
/// time lasts; neither once it was removed.
pub(crate) fn stands(members: &Members, paired: &Device) -> Result<(), Refusal> {
    let member = members.has(paired.person);
    match paired.guest {
        Some(guest) if member && !paired.removed && now_ms() < guest.until => Ok(()),
        Some(_) => Err(unexpected()),
        None if paired.removed => Err(revoked()),
        None if member => Ok(()),
        None => Err(Refusal::forbidden(
            "The Person of this device is no member of this machine.",
        )),
    }
}

/// What may take a device's session from it, heard of from when this is
/// made.
pub(super) struct Changes {
    removals: watch::Receiver<u64>,
    members: watch::Receiver<BTreeMap<PersonId, Role>>,
}

impl Changes {
    pub(super) fn of(door: &Door) -> Changes {
        Changes {
            removals: door.devices.removals(),
            members: door.kernel.members.changes(),
        }
    }

    /// Waits until `device`, which came in as `came` says, stands here no
    /// more ([`stands`]), and says why. The session acts as whom it came in
    /// as, though another member expects the same machine since: of its
    /// record now, only that it went counts. None where it stands now
    /// under another id (#4698): its session ends with no word, as a lost
    /// one, and the device comes again by the id it knows.
    pub(super) async fn lost(
        mut self,
        door: &Door,
        device: DeviceId,
        mut came: Device,
    ) -> Option<Refusal> {
        loop {
            let over = async {
                match came.guest {
                    Some(guest) => tokio::time::sleep(left(guest.until)).await,
                    None => std::future::pending().await,
                }
            };
            // One whose keeper is gone says nothing: the rest are heard.
            tokio::select! {
                Ok(()) = self.removals.changed() => {}
                Ok(()) = self.members.changed() => {}
                () = over => {}
            }
            came.removed = (door.devices.device(device)).is_none_or(|now| now.removed);
            if came.removed && door.devices.stands_for(device) != device {
                return None;
            }
            if let Err(reason) = stands(&door.kernel.members, &came) {
                return Some(reason);
            }
        }
    }
}
