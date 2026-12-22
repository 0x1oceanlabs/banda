//! The devices that ask to join this machine and wait for the Person, who
//! lets each in or sends it away by the code both screens show (ADR 0124,
//! decision 6). One that holds an invitation waits for nobody (invited.rs).

use super::*;

impl Paired {
    /// Keeps `one` until the Person answers it or its time is out.
    pub(super) fn waits(&self, one: Waiting) -> Result<(), Refusal> {
        {
            let mut waiting = self.0.waiting.lock().unwrap();
            // One device asks once: asked again, as from a page opened
            // anew, its older asking goes.
            waiting.retain(|other| other.key != one.key);
            if waiting.len() >= ASKING_MOST {
                return Err(Refusal::conflict(
                    "Too many devices ask to join this machine now. Try again in a few minutes.",
                ));
            }
            // A code names one asking: another key that came to the same
            // one asks again, on a new connection, for another.
            if waiting.iter().any(|other| other.ask.code == one.ask.code) {
                return Err(Refusal::conflict(
                    "Another device asks under this code now. Ask again.",
                ));
            }
            waiting.push(one);
        }
        self.tidy();
        Ok(())
    }

    /// Lets go of each asking whose time is out, or whose device went
    /// from the door, and says what is left to who hears them.
    pub(super) fn tidy(&self) {
        let now = now_ms();
        let mut waiting = self.0.waiting.lock().unwrap();
        waiting.retain(|one| one.ask.until > now && !one.answer.is_closed());
        let left: Vec<Ask> = waiting.iter().map(|one| one.ask.clone()).collect();
        self.0.asking.send_if_modified(|said| {
            let changed = *said != left;
            if changed {
                *said = left;
            }
            changed
        });
    }

    /// Takes the asking with `code` out, as the Person answers it; none
    /// with that code waits, as when its time ran out.
    fn answered(&self, code: &str) -> Result<Waiting, Refusal> {
        self.tidy();
        let code = typed(code);
        let mut waiting = self.0.waiting.lock().unwrap();
        let at = (waiting.iter().position(|one| one.ask.code == code)).ok_or_else(|| {
            Refusal::not_found("No device asks with this code now: its time may be out.")
        })?;
        Ok(waiting.remove(at))
    }

    /// Pairs the device that asks with `code`, by `by`'s session, and
    /// tells it at the door.
    pub(super) fn allow(
        &self,
        code: &str,
        by: Option<DeviceId>,
        person: PersonId,
    ) -> Result<PairedDevice, Refusal> {
        let Waiting { ask, key, answer } = self.answered(code)?;
        let add = Add {
            key,
            name: ask.name,
            kind: ask.kind,
            origin: ask.origin,
            here: false,
            // The Person allows it: one removed here comes back.
            again: true,
        };
        let paired = self.add_as(add, by, person);
        // Told either way: a device that was not paired asks again.
        let _ = answer.send(paired.clone().map(|device| device.id.into()));
        self.tidy();
        paired
    }

    /// Sends the device that asks with `code` away.
    pub(super) fn refuse(&self, code: &str) -> Result<(), Refusal> {
        let refused = Refusal::forbidden("This device was not allowed to join this machine.");
        let _ = self.answered(code)?.answer.send(Err(refused));
        self.tidy();
        Ok(())
    }
}
