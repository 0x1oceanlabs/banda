//! Who has a session at the door: a device's record and the machine's
//! members say it, at its `hello` and for as long as its session lasts.

use super::{Device, DeviceId, Door, now_ms};
use crate::access::Role;
use crate::{Code, PersonId, Refusal};
use std::collections::BTreeMap;
use tokio::sync::watch;

/// Whether `paired` has a session here, by its record and the members as
/// they are now; or why it gets none, and loses the one it has. The one
/// rule, asked at its `hello` and each time either changes: a device's
/// Person is let in while they are a member (ADR 0179, decision 1), and a
/// guest, which stands as the Person who expected it, while they are one
/// and its time lasts.
pub(super) fn stands(door: &Door, paired: &Device) -> Result<(), Refusal> {
    let member = door.kernel.members.has(paired.person);
    match paired.guest {
        _ if paired.removed => Err(revoked()),
        Some(guest) if !member || now_ms() >= guest.until => Err(unexpected()),
        None if !member => Err(Refusal::forbidden(
            "The Person of this device is no member of this machine.",
        )),
        _ => Ok(()),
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

    /// Waits until `device` stands here no more ([`stands`]), and says
    /// why. A guest's time, which is `until`, runs out by itself.
    pub(super) async fn lost(
        mut self,
        door: &Door,
        device: DeviceId,
        until: Option<i64>,
    ) -> Refusal {
        let over = async {
            match until {
                Some(until) => tokio::time::sleep(super::left(until)).await,
                None => std::future::pending().await,
            }
        };
        let out = async {
            loop {
                tokio::select! {
                    Ok(()) = self.removals.changed() => {}
                    Ok(()) = self.members.changed() => {}
                    // What keeps them is gone: none is removed now.
                    else => std::future::pending().await,
                }
                let stands = match door.devices.device(device) {
                    Some(paired) => stands(door, &paired),
                    None if until.is_some() => Err(unexpected()),
                    None => Err(revoked()),
                };
                if let Err(reason) = stands {
                    return reason;
                }
            }
        };
        tokio::select! {
            reason = out => reason,
            () = over => unexpected(),
        }
    }
}

/// Why a device this machine removed gets no session, and loses the ones
/// it has.
pub(super) fn revoked() -> Refusal {
    Refusal::new(
        Code::Revoked,
        "This device was removed from this machine. Pair it again.",
    )
}

/// Why a guest this machine expects no more gets no session, and loses
/// the one it has: its time ran out, its move ended, the Person removed
/// it, or they are no member now.
fn unexpected() -> Refusal {
    Refusal::new(
        Code::Revoked,
        "This machine expects no Task from that one now. Ask for the move again.",
    )
}
