//! What becomes of an invitation as a device uses it: held by that
//! device's key, used once the device is paired, open again where it was
//! not after all, or dropped by who made it.

use super::*;

/// An invitation that let a device in, as `network.list` says it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "network/")]
pub struct Used {
    /// The invitation, by its `id`.
    pub invitation: String,
    /// The device it let in, or that held it and was paired already.
    pub device: DeviceId,
}

impl Paired {
    /// Of the invitations `keep` holds for: those that may let a device in
    /// still, each by its `id`, one a device is using now too, as it may
    /// not come in by it; and those that let one in, each while the machine
    /// keeps it ([`Invited::kept`]). Read at once: one that is good is in
    /// one of them.
    pub(crate) fn uses(&self, keep: impl Fn(&Holds) -> bool) -> (Vec<String>, Vec<Used>) {
        let now = now_ms();
        let (mut waits, mut used) = (Vec::new(), Vec::new());
        let invitations = self.0.invitations.lock().unwrap();
        for one in invitations.iter().filter(|one| keep(&one.holds)) {
            let invitation = one.id.clone();
            match one.device {
                Some(device) => used.push(Used { invitation, device }),
                None if one.waits(now) => waits.push(invitation),
                None => {}
            }
        }
        (waits, used)
    }
}

impl Invited {
    /// By when the answer to its device goes: a dial's time before the relay
    /// forgets the pass that carries it.
    pub(super) fn answer_by(&self) -> i64 {
        self.until - crate::relayed::DIALS_WITHIN.as_millis() as i64
    }

    /// The device of `key` that held it was not paired by it: it waits
    /// for a device again, unless one came in by it.
    pub(super) fn reopen(&mut self, key: &str) {
        if self.device.is_none() && self.used_by.as_deref() == Some(key) {
            self.used_by = None;
        }
    }
}

impl Paired {
    /// Drops the invitation told by `id`, which let no device in: it lets
    /// none in, one that asks by it now neither. One that is gone already
    /// is dropped; one that let a device in is refused, as that device is
    /// in.
    pub(crate) fn uninvite(&self, id: &str) -> Result<(), Refusal> {
        // A device being paired by it now is in, or not, once that is done.
        let _one = self.0.invitations.pairing.lock().unwrap();
        let mut invitations = self.0.invitations.lock().unwrap();
        if (invitations.iter()).any(|one| one.id == id && one.device.is_some()) {
            return Err(Refusal::conflict(
                "A device came in by this invitation already: remove it from the machine's \
                 members or devices instead.",
            ));
        }
        // Under the same lock as the look above: no device uses it between.
        invitations.retain(|one| one.id != id);
        drop(invitations);
        self.invitations_changed();
        Ok(())
    }

    /// The device of `key`, which holds the invitation it used, is
    /// `device`.
    pub(crate) fn came(&self, key: &str, device: DeviceId) {
        let mut invitations = self.0.invitations.lock().unwrap();
        for one in (invitations.iter_mut()).filter(|one| one.used_by.as_deref() == Some(key)) {
            one.device = Some(device);
        }
    }

    /// The device of `key` came in by its invitation as `device`: an
    /// asking it left without one, as from another page, is answered so.
    pub(super) fn joined(&self, key: &str, device: DeviceId) {
        self.came(key, device);
        let left: Vec<Waiting> = {
            let mut waiting = self.0.waiting.lock().unwrap();
            let (left, stay) = waiting.drain(..).partition(|one| one.key == key);
            *waiting = stay;
            left
        };
        for one in left {
            let _ = one.answer.send(Ok(device.into()));
        }
        self.tidy();
    }

    /// Whether the invitation told by `id` still lets the device of `key`
    /// in, which held it a while ago: it was not dropped since, nor taken
    /// by another key, and one with a role let no device in yet. It is
    /// that device's then.
    pub(super) fn still_invited(&self, id: &str, key: &str) -> bool {
        let mut invitations = self.0.invitations.lock().unwrap();
        let Some(one) = invitations.iter_mut().find(|one| one.id == id) else {
            return false;
        };
        if one.holds.role.is_some() && one.device.is_some()
            || one.used_by.as_deref().is_some_and(|used| used != key)
        {
            return false;
        }
        one.used_by = Some(key.to_owned());
        true
    }

    /// The device of `key`, which held the invitation told by `id`, was
    /// not paired by it: it waits for a device again, unless one came in
    /// by it meanwhile.
    pub(super) fn reopened(&self, id: &str, key: &str) {
        let mut invitations = self.0.invitations.lock().unwrap();
        if let Some(one) = invitations.iter_mut().find(|one| one.id == id) {
            one.reopen(key);
        }
        drop(invitations);
        self.invitations_changed();
    }

    /// The device of `key`, paired by the invitation it used, was taken
    /// back: that invitation waits for a device again.
    pub(crate) fn uninvited(&self, key: &str) {
        let mut invitations = self.0.invitations.lock().unwrap();
        for one in (invitations.iter_mut()).filter(|one| one.used_by.as_deref() == Some(key)) {
            one.used_by = None;
            one.device = None;
            one.answered = false;
        }
        drop(invitations);
        self.invitations_changed();
    }
}
