//! Pairing and removing the owner's devices in the network's log. A
//! member's device is kept apart (invited.rs). Both report a change
//! the same way, without the device's key.

use super::*;

impl PairedDevice {
    /// Only the record's public description, with the Person's name for
    /// the device quoted so even a line break stays on this line.
    pub(super) fn report(&self, what: impl std::fmt::Display, by: &str) {
        tracing::info!(device = %self.id, name = ?self.name, kind = ?self.kind, by = %by, "{what}");
    }
}

pub(super) fn actor(by: Option<DeviceId>) -> String {
    by.map_or_else(|| "console".to_owned(), |id| id.to_string())
}

impl Paired {
    /// Pairs the device `add` describes in the network's log, by `by`'s
    /// session, none for the console, `invited` where an invitation `by`
    /// made let it in. One paired already by that key, from that origin,
    /// stays as it is, and is answered: a window that pairs itself again
    /// makes no second record.
    pub(super) fn pair(
        &self,
        owner: Owner,
        add: Add,
        by: Option<DeviceId>,
        invited: bool,
    ) -> Result<PairedDevice, Refusal> {
        let (name, origin) = fitting(&add)?;
        let _changing = self.0.changing.lock().unwrap();
        self.no_machine(&add.key)?;
        self.not_removed(&add)?;
        // A window its own main paired again here, which counts here alone,
        // is no pairing a code at this door makes the network's.
        let own_alone = || {
            let log = self.0.log.lock().unwrap();
            let live = |one: &&log::Member| one.removed_at.is_none() && one.device.key == add.key;
            (log.read().devices.iter()).any(|one| live(&one) && one.only_at.is_some())
        };
        let already = self.find(|one| one.removed_at.is_none() && one.key == add.key);
        if let Some(already) = already.filter(|_| add.here || !own_alone()) {
            if already.person.is_some() {
                return Err(Refusal::conflict(
                    "This key is paired already, as a member's device. Remove that device first.",
                ));
            }
            return match already.origin == origin {
                // This machine's own window, which the network had before
                // as a device of another machine's: said once.
                true if add.here && !already.here => {
                    let key = already.key.clone();
                    self.record(owner, by, log::Does::Window { key })?;
                    Ok(PairedDevice {
                        here: true,
                        ..already
                    })
                }
                true => Ok(already),
                // Its sessions come from where it paired: another origin
                // is another device, which this key cannot be too.
                false => Err(Refusal::conflict(format!(
                    "This key is paired already, as {}. Remove that device first.",
                    already.name
                ))),
            };
        }
        let device = log::Joined {
            id: DeviceId::new(),
            key: add.key,
            name,
            kind: add.kind,
            origin,
            window_of: add.here.then(|| self.host_key_text()),
            invited,
        };
        let id = device.id;
        self.record(owner, by, log::Does::Add { device })?;
        let paired = self.paired_now(id).ok_or_else(Refusal::internal)?;
        paired.report("device paired", &actor(by));
        Ok(paired)
    }

    /// Refused where `key` is a machine's host key: a removal names its
    /// member by the key alone.
    pub(super) fn no_machine(&self, key: &str) -> Result<(), Refusal> {
        match (self.0.log.lock().unwrap().read().machines.iter()).any(|one| one.key == key) {
            true => Err(Refusal::conflict(
                "This key is a machine's host key: a device has a key of its own.",
            )),
            false => Ok(()),
        }
    }

    /// Removes the network's device `device`, by `by`'s session, none for
    /// the console: its record stays, marked, and its sessions end.
    pub(super) fn remove(
        &self,
        owner: Owner,
        device: DeviceId,
        by: Option<DeviceId>,
    ) -> Result<(), Refusal> {
        let _changing = self.0.changing.lock().unwrap();
        let live = |one: &&PairedDevice| one.id == device && one.removed_at.is_none();
        let key = (self.0.known.lock().unwrap().iter().find(live)).map(|one| one.key.clone());
        let Some(key) = key else {
            return Err(Refusal::not_found("This machine has no such device."));
        };
        self.record(owner, by, log::Does::Remove { key })
    }
}
