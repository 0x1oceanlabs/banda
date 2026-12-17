//! The machines this one expects as guests (ADR 0125, decision 4): each
//! for one move into one Project, a day at most, kept in `guests.json`;
//! one the network removed is expected nowhere.

use crate::{
    Expect, GUEST_FOR, GUESTS_MOST, Guest, Paired, internal, keep_json, log, machine_named,
};
use banda_kernel::{DeviceId, PersonId, Refusal, now_ms};

impl Paired {
    /// The machines this one expects now, the oldest first: none the
    /// network removed.
    pub(crate) fn expected(&self) -> Vec<Guest> {
        let now = now_ms();
        let guests: Vec<Guest> = (self.0.guests.lock().unwrap().iter())
            .filter(|one| one.until > now)
            .cloned()
            .collect();
        // One a removal let go of is none, whatever its file says.
        let log = self.0.log.lock().unwrap();
        let removed = |one: &Guest| log.read().removed_machine(&one.key);
        guests.into_iter().filter(|one| !removed(one)).collect()
    }

    /// Whether the machine of `host_key` is one the network removed. The
    /// log is read with no guest held, as a settle holds it first.
    pub(crate) fn removed_machine(&self, host_key: &str) -> bool {
        self.0.log.lock().unwrap().read().removed_machine(host_key)
    }

    /// Expects the machine `expect` describes, by `by`'s session, none
    /// for the console, of `person`, whom it stands as: a guest at the
    /// door from now on, for one move.
    /// Each ask is a guest of its own, whatever else is expected of that
    /// machine: so a move that ends shuts the door to none but itself
    /// (#3717).
    pub(crate) fn expect(
        &self,
        expect: Expect,
        by: Option<DeviceId>,
        person: PersonId,
    ) -> Result<Guest, Refusal> {
        let name = machine_named(&expect.name, &expect.key)?;
        if expect.key == self.host_key_text() {
            return Err(Refusal::invalid(
                "That is this machine's own key: a Task moves within it with no guest.",
            ));
        }
        let _changing = self.0.changing.lock().unwrap();
        if self.removed_machine(&expect.key) {
            return Err(Refusal::forbidden(
                "That machine was removed from the network: it is expected nowhere.",
            ));
        }
        let now = now_ms();
        let mut guests = self.expected();
        if guests.len() >= GUESTS_MOST {
            return Err(Refusal::conflict(
                "This machine expects too many moves now. Remove a machine it expects: banda devices list",
            ));
        }
        let guest = Guest {
            id: DeviceId::new(),
            name: name.to_owned(),
            key: expect.key,
            project: expect.project,
            moves: expect.moves,
            expected_at: now,
            expected_by: by,
            person: Some(person),
            until: now + GUEST_FOR,
        };
        guests.push(guest.clone());
        self.keep_guests(guests)?;
        Ok(guest)
    }

    /// Expects the guest `device` no more: its sessions end. Whether it
    /// was one.
    pub(crate) fn unexpect(&self, device: DeviceId) -> Result<bool, Refusal> {
        let _changing = self.0.changing.lock().unwrap();
        let mut guests = self.expected();
        let Some(at) = guests.iter().position(|one| one.id == device) else {
            return Ok(false);
        };
        guests.remove(at);
        self.keep_guests(guests)?;
        self.0.removals.send_modify(|removed| *removed += 1);
        Ok(true)
    }

    /// Writes the guests' file, whole, and only then has the door read
    /// them so.
    pub(crate) fn keep_guests(&self, guests: Vec<Guest>) -> Result<(), Refusal> {
        keep_json(&self.0.guests_file, &guests).map_err(internal)?;
        *self.0.guests.lock().unwrap() = guests;
        self.0.kept.send_modify(|kept| *kept += 1);
        Ok(())
    }

    /// Lets go of the guests of the machines `read` says were removed;
    /// whether there were any, whose sessions are to end. A file not
    /// written is said, and the door reads them gone all the same.
    pub(crate) fn expects_no_removed(&self, read: &log::Read) -> bool {
        let mut guests = self.0.guests.lock().unwrap();
        let expected = guests.iter().any(|one| read.removed_machine(&one.key));
        if expected {
            guests.retain(|one| !read.removed_machine(&one.key));
            if let Err(error) = keep_json(&self.0.guests_file, &*guests) {
                tracing::warn!(%error, "the guests a removal let go of were not kept");
            }
        }
        expected
    }
}
