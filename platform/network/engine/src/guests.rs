//! The machines this one expects as guests (ADR 0125, decision 4): each
//! for one move into one Project, a day at most, kept in `guests.json`;
//! one the network removed is expected nowhere.

use crate::invited::person;
use crate::{NetworkModule, Paired, asks, internal, keep_json, log, machine_named, written};
use banda_kernel::methods::Nothing;
use banda_kernel::{Call, DeviceId, PersonId, ProjectId, Refusal, now_ms};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// How many moves this machine expects at once, each a guest: more are
/// refused, so the file stays small whatever asks.
pub(crate) const GUESTS_MOST: usize = 64;

/// How long a guest is expected at most, in ms: a day, for a Task that
/// works for hours before it moves.
pub(crate) const GUEST_FOR: i64 = 24 * 60 * 60 * 1000;

/// Another machine this one expects, to bring a Task (ADR 0125, decision
/// 4), as this machine keeps it and as `network.list` says it.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize, TS)]
#[ts(export, export_to = "network/")]
pub struct Guest {
    /// The device it is at this machine's door: its `hello` names it.
    pub id: DeviceId,
    /// What the Person reads that machine by: "arc".
    pub name: String,
    /// Its host key, public: Ed25519, 32 bytes, as base64url.
    pub key: String,
    /// The Project its Task, or its move, comes into: it acts in no other.
    pub project: ProjectId,
    /// It is expected to bring that Project's move, not a Task: it
    /// reaches the kernel's methods of a move too (#3596). False in a
    /// guests file written before.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[ts(optional, as = "Option<bool>")]
    pub moves: bool,
    /// When it was expected, in ms since the epoch.
    #[ts(type = "number")]
    pub expected_at: i64,
    /// The device whose session expected it; none for this machine's
    /// console.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub expected_by: Option<DeviceId>,
    /// The Person who expected it, whom it stands as, never above a
    /// member; none for one expected before it was said, the owner.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub person: Option<PersonId>,
    /// When this machine expects it no more.
    #[ts(type = "number")]
    pub until: i64,
}

/// The machine `network.expect` is asked to expect.
#[derive(Debug, Deserialize, JsonSchema, TS)]
#[ts(export, export_to = "network/")]
pub struct Expect {
    /// Its host key, public, as the device that asks pinned it: Ed25519,
    /// 32 bytes, as base64url.
    pub(crate) key: String,
    /// What the Person reads that machine by.
    pub(crate) name: String,
    /// The Project of this machine its Task, or its move, comes into.
    pub(crate) project: ProjectId,
    /// It brings that Project's move here, not a Task (#3596).
    #[serde(default)]
    #[ts(optional, as = "Option<bool>")]
    pub(crate) moves: bool,
}

/// What `network.expect` answers: how the machine it expects comes in.
#[derive(Debug, Serialize, Deserialize, TS)]
#[ts(export, export_to = "network/")]
pub struct Expected {
    /// The guest, as this machine keeps it: `id` is the device its
    /// `hello` names.
    pub guest: Guest,
    /// This machine's host key, which its door proves.
    pub host_key: String,
    /// Where this machine's door is served beyond loopback now; none
    /// where nothing serves it.
    pub doors: Vec<String>,
    /// The port of its door on its own loopback, which an ssh to this
    /// machine reaches; none before the engine opened it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub port: Option<u16>,
    /// This machine's own seal key, its public half, which a Project moved
    /// here is sealed to (ADR 0184, decision 7): said here alone, over the
    /// door its host key proves. None where its host key has no seed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub seal: Option<String>,
}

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

    /// Whether the machine of `host_key` signs for the network now.
    pub(crate) fn signs(&self, host_key: &str) -> bool {
        self.0.log.lock().unwrap().read().signs(host_key)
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

impl NetworkModule {
    pub(super) async fn expect(&self, call: Call, expect: Expect) -> Result<Expected, Refusal> {
        let (paired, by, person) = (self.paired.clone(), call.device(), person(&call)?);
        let guest = written(move || paired.expect(expect, by, person)).await?;
        Ok(Expected {
            guest,
            host_key: self.paired.host_key_text(),
            doors: self.doors().await,
            port: self.paired.0.door.get().copied(),
            seal: banda_kernel::Sealer::machine_key(&self.paired).ok(),
        })
    }

    pub(super) async fn leave(&self, call: Call, _: Nothing) -> Result<(), Refusal> {
        let (paired, guest) = (self.paired.clone(), asks(&call)?);
        match written(move || paired.unexpect(guest)).await? {
            true => Ok(()),
            false => Err(Refusal::invalid(
                "Only a machine this one expects says it leaves.",
            )),
        }
    }
}
