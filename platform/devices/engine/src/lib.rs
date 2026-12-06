//! The devices module (ADR 0124, decisions 1, 5 and 6): this machine's
//! host key, and the devices it lets in at its door. A device is a
//! desktop's window, a browser, a phone or a CLI on another machine, known
//! by a key of its own whose private half never leaves it.
//!
//! Both are kept in the engine's state, readable only by its user: the
//! host key in `host.key`, made on first use, and the devices in
//! `devices.json`. [`Paired`] holds them while the engine runs, and is the
//! kernel's devices port, which its door asks on every connection; the
//! module's methods list, add and remove a device, as only the Person
//! does. A device removed keeps its record, marked, so it alone is told
//! `revoked`, and its sessions end at once; the machine's log says it,
//! `removed` with the device for its subject, so a part that keeps
//! something for a device lets go of it.
//!
//! A device this machine has not paired asks at the door, and waits there
//! (decision 6). The askings are kept in memory only, a few at a time,
//! each for five minutes: `devices.asking` says them to every window that
//! is the Person here, each with the code its own screen shows, and
//! `devices.allow` pairs one, `devices.refuse` sends it away. An engine
//! that restarts forgets them: the device asks again.
//!
//! The Person lets a device in before it asks by an invitation (ADR 0152,
//! decision 3): `devices.invite` makes a secret for one device and five
//! minutes, kept in memory only, and answers it with a link to each place
//! this machine's door is served. A device that asks with a proof of it
//! is paired with no one asked, and its record says so, `invited`.
//!
//! Another of the Person's machines that brings a Task here is a guest
//! (ADR 0125, decision 4): `devices.expect`, from a device that is the
//! Person here, lets its host key in at the door for one move into one
//! Project, for a day at most, and `devices.leave`, which the guest itself
//! says as its move ended, lets go of it. The guests are kept in
//! `guests.json`, so a Task that works for hours still arrives after this
//! engine restarted. The Person reads them in `devices.list` and removes
//! one as a device.
//!
//! A device says where a push reaches it while it is not looking
//! (`devices.push_to`, [`push`]), and this machine pushes there
//! ([`Paired::push`]).

mod push;
mod served;

pub use push::{Pushed, Subscription};

use banda_kernel::api::APP_ORIGIN;
use banda_kernel::devices::{self, Asked, Asking, Device, Devices};
use banda_kernel::methods::Nothing;
use banda_kernel::{
    Call, DeviceId, Kind, Module, PersonId, ProjectId, Refusal, Right, Scope, Stream, now_ms,
    watching, watching_as,
};
use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use ring::hmac;
use ring::rand::{SecureRandom, SystemRandom};
use ring::signature::{Ed25519KeyPair, KeyPair};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use tokio::sync::{oneshot, watch};
use ts_rs::TS;

/// The host key's file in the engine's state: an Ed25519 key, as PKCS#8.
const HOST_KEY: &str = "host.key";

/// The devices' file in the engine's state.
const DEVICES: &str = "devices.json";

/// The guests' file in the engine's state.
const GUESTS: &str = "guests.json";

/// How many machines this one expects at once: more are refused, so the
/// file stays small whatever asks.
const GUESTS_MOST: usize = 16;

/// How long a guest is expected at most, in ms: a day, for a Task that
/// works for hours before it moves.
const GUEST_FOR: i64 = 24 * 60 * 60 * 1000;

/// The fact that a device was removed: its subject is the device's ID.
pub const REMOVED: &str = "removed";

/// The version of every event this module writes.
pub const VERSION: u32 = 1;

/// The most a device's name holds.
const NAME_MOST: usize = 64;

/// The most other machines a device is handed.
const MACHINES_MOST: usize = 16;

/// How many devices may ask to be paired at once: more are told to try
/// again, so whoever reaches the door fills no memory.
const ASKING_MOST: usize = 8;

/// How long an asking waits for the Person's answer, in ms.
const ASKING_FOR: i64 = 5 * 60 * 1000;

/// How many invitations wait to be used at once.
const INVITED_MOST: usize = 8;

/// How long an invitation lets a device in, in ms: as long as an asking
/// waits.
const INVITED_FOR: i64 = ASKING_FOR;

/// What kind of client a device is, for the Person who reads the list.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize, JsonSchema, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "devices/")]
pub enum DeviceKind {
    /// Banda's window on a computer.
    Desktop,
    /// A tab of a browser.
    Browser,
    Phone,
    /// The `banda` CLI on another machine.
    Cli,
}

/// Another machine a device was let in on, as the window that let it in
/// hands it over (ADR 0124, decision 6): where its door is served, the
/// host key it proves there, and the device it is there. This machine
/// vouches for none of it: the Person's window said so, and the device
/// checks the host key at that door itself.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize, JsonSchema, TS)]
#[ts(export, export_to = "devices/")]
pub struct Machine {
    /// What it says it is called: "devbox".
    pub name: String,
    /// Its host key, public: Ed25519, as base64url.
    pub host_key: String,
    /// Where its door is served: `https://devbox.example.ts.net`.
    pub door: String,
    /// The device this one is on that machine.
    pub device: DeviceId,
}

/// A device as this machine keeps it, and as `devices.list` says it.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize, TS)]
#[ts(export, export_to = "devices/")]
pub struct PairedDevice {
    pub id: DeviceId,
    /// What the Person reads it by: "Roma's Mac".
    pub name: String,
    pub kind: DeviceKind,
    /// Its public key: Ed25519, 32 bytes, as base64url.
    pub key: String,
    /// The origin of the page it paired from; none for a program with no
    /// page.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub origin: Option<String>,
    /// It is this machine's own window, which pairs itself as this
    /// machine's console does (ADR 0124, decision 6).
    #[serde(default)]
    pub here: bool,
    /// When it was paired, in ms since the epoch.
    #[ts(type = "number")]
    pub added_at: i64,
    /// The device whose session paired it; none for this machine's
    /// console, as `banda devices add`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub added_by: Option<DeviceId>,
    /// It came in by an invitation (ADR 0152, decision 3), which
    /// `added_by` made: nobody saw it ask.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[ts(optional, as = "Option<bool>")]
    pub invited: bool,
    /// When this machine removed it; none while it is paired.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "number")]
    pub removed_at: Option<i64>,
    /// The other machines it was let in on with this one, for it to reach
    /// them from here; none until a window hands them (`devices.hand`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(optional, as = "Option<Vec<Machine>>")]
    pub machines: Vec<Machine>,
}

/// Another machine this one expects, to bring a Task (ADR 0125, decision
/// 4), as this machine keeps it and as `devices.list` says it.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize, TS)]
#[ts(export, export_to = "devices/")]
pub struct Guest {
    /// The device it is at this machine's door: its `hello` names it.
    pub id: DeviceId,
    /// What the Person reads that machine by: "arc".
    pub name: String,
    /// Its host key, public: Ed25519, 32 bytes, as base64url.
    pub key: String,
    /// The Project its Task comes into: it acts in no other.
    pub project: ProjectId,
    /// When it was expected, in ms since the epoch.
    #[ts(type = "number")]
    pub expected_at: i64,
    /// The device whose session expected it; none for this machine's
    /// console.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub expected_by: Option<DeviceId>,
    /// When this machine expects it no more.
    #[ts(type = "number")]
    pub until: i64,
}

/// A device that asks to be paired, as `devices.asking` says it.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize, TS)]
#[ts(export, export_to = "devices/")]
pub struct Ask {
    /// The code its own screen shows: the Person allows it only where
    /// the two are the same.
    pub code: String,
    /// What it says it is called.
    pub name: String,
    pub kind: DeviceKind,
    /// The origin of the page that asks; none for a program with no page.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub origin: Option<String>,
    /// When it asked, in ms since the epoch.
    #[ts(type = "number")]
    pub asked_at: i64,
    /// When its time is out.
    #[ts(type = "number")]
    pub until: i64,
}

/// An asking as it waits: what the Person sees of it, the key it proved,
/// and who hears the answer at the door.
struct Waiting {
    ask: Ask,
    key: String,
    answer: oneshot::Sender<Result<DeviceId, Refusal>>,
}

/// An invitation as it waits to be used.
struct Invited {
    secret: [u8; 32],
    until: i64,
    /// The device whose session made it; none for the console.
    by: Option<DeviceId>,
    /// The key of the device it let in, which alone it lets in again
    /// until its time is out, as where the door's word was lost on the
    /// way; none while no device used it.
    used_by: Option<String>,
}

struct Kept {
    /// The devices that ask now, which the door keeps waiting.
    waiting: Mutex<Vec<Waiting>>,
    /// The invitations made and not used yet.
    invitations: Mutex<Vec<Invited>>,
    /// The same as the Person's windows hear them.
    asking: watch::Sender<Vec<Ask>>,
    host: Ed25519KeyPair,
    /// The loopback port the door listens on, once the engine opened it.
    door: OnceLock<u16>,
    file: PathBuf,
    /// Who a device's session acts as: this machine's owner.
    owner: PersonId,
    /// The devices as the file has them: the door reads them on every
    /// connection, so a change is put here only once it is written.
    known: Mutex<Vec<PairedDevice>>,
    /// The machines this one expects, as their file has them.
    guests: Mutex<Vec<Guest>>,
    guests_file: PathBuf,
    /// Held by one change at a time, across its write.
    changing: Mutex<()>,
    removals: watch::Sender<u64>,
    /// Counts the changes kept, for who hears what a device was handed.
    kept: watch::Sender<u64>,
    /// Where a push reaches each device, and the key that signs it.
    pushes: push::Pushes,
    /// The devices that say their Person looks at Banda there now, one
    /// for each window that says so.
    front: watch::Sender<Vec<DeviceId>>,
    /// Why the door is served nowhere though machine.toml asks for it, as
    /// Tailscale said at the last ask ([`keep_served`]).
    serve_why: Mutex<Option<String>>,
}

/// This machine's host key and the devices it paired, as the engine holds
/// them while it runs: the kernel's devices port, and what the module's
/// methods change.
#[derive(Clone)]
pub struct Paired(Arc<Kept>);

impl Paired {
    /// Reads the host key and the devices from `state`, the engine's state
    /// folder, and makes the key on first use. A devices file that does
    /// not read is put aside, and the machine starts with none: its own
    /// window pairs itself again.
    pub fn open(state: &Path, owner: PersonId) -> std::io::Result<Paired> {
        let host = host_key(&state.join(HOST_KEY))?;
        let file = state.join(DEVICES);
        let known = match std::fs::read(&file) {
            Ok(bytes) => serde_json::from_slice(&bytes).unwrap_or_else(|error| {
                tracing::warn!(%error, "the devices file does not read: it is put aside");
                let _ = std::fs::rename(&file, file.with_extension("unread"));
                Vec::new()
            }),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Vec::new(),
            Err(error) => return Err(error),
        };
        // Guests that do not read are let go of: each is asked for again.
        let guests_file = state.join(GUESTS);
        let guests = (std::fs::read(&guests_file).ok())
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        Ok(Paired(Arc::new(Kept {
            waiting: Mutex::new(Vec::new()),
            invitations: Mutex::new(Vec::new()),
            asking: watch::channel(Vec::new()).0,
            host,
            door: OnceLock::new(),
            file,
            owner,
            known: Mutex::new(known),
            guests: Mutex::new(guests),
            guests_file,
            changing: Mutex::new(()),
            removals: watch::channel(0).0,
            kept: watch::channel(0).0,
            pushes: push::Pushes::open(state)?,
            front: watch::channel(Vec::new()).0,
            serve_why: Mutex::new(None),
        })))
    }

    /// Says which loopback port the door listens on, so the machine can
    /// tell where that door is served ([`served`]).
    pub fn at_door(&self, port: u16) {
        let _ = self.0.door.set(port);
    }

    /// The host key's public half, as every frame of the door says it.
    pub fn host_key_text(&self) -> String {
        URL_SAFE_NO_PAD.encode(self.host_key())
    }

    /// Whether `device` is this machine's own window, as it paired itself.
    pub fn here(&self, device: DeviceId) -> bool {
        let known = self.0.known.lock().unwrap();
        known.iter().any(|one| one.id == device && one.here)
    }

    /// The devices paired now, the oldest first.
    fn listed(&self) -> Vec<PairedDevice> {
        let known = self.0.known.lock().unwrap();
        (known.iter().filter(|one| one.removed_at.is_none()))
            .cloned()
            .collect()
    }

    /// Pairs the device `add` describes, by `by`'s session, none for the
    /// console. One paired already by that key, from that origin, stays as
    /// it is, and is answered: a window that pairs itself again makes no
    /// second record.
    fn add(&self, add: Add, by: Option<DeviceId>) -> Result<PairedDevice, Refusal> {
        self.pair(add, by, false)
    }

    /// Pairs the device `add` describes ([`Paired::add`]), `invited` where
    /// an invitation `by` made let it in.
    fn pair(&self, add: Add, by: Option<DeviceId>, invited: bool) -> Result<PairedDevice, Refusal> {
        let name = add.name.trim();
        if name.is_empty() || name.chars().count() > NAME_MOST {
            return Err(Refusal::invalid(format!(
                "A device's name has 1 to {NAME_MOST} characters."
            )));
        }
        if !matches!(URL_SAFE_NO_PAD.decode(&add.key), Ok(key) if key.len() == 32) {
            return Err(Refusal::invalid(
                "A device's key is an Ed25519 public key: 32 bytes, as base64url.",
            ));
        }
        // Banda's window pairs from its own origin, whoever says it.
        let origin = match add.here {
            true => Some(APP_ORIGIN.to_owned()),
            false => add.origin,
        };
        let _changing = self.0.changing.lock().unwrap();
        let mut known = self.0.known.lock().unwrap().clone();
        let paired = |one: &&PairedDevice| one.removed_at.is_none() && one.key == add.key;
        if let Some(already) = known.iter().find(paired) {
            return match already.origin == origin {
                true => Ok(already.clone()),
                // Its sessions come from where it paired: another origin
                // is another device, which this key cannot be too.
                false => Err(Refusal::conflict(format!(
                    "This key is paired already, as {}. Remove that device first.",
                    already.name
                ))),
            };
        }
        let device = PairedDevice {
            id: DeviceId::new(),
            name: name.to_owned(),
            kind: add.kind,
            key: add.key,
            origin,
            here: add.here,
            added_at: now_ms(),
            added_by: by,
            invited,
            removed_at: None,
            machines: Vec::new(),
        };
        known.push(device.clone());
        self.keep(known)?;
        Ok(device)
    }

    /// Keeps the other machines `device` was let in on, in place of those
    /// it had.
    fn hand(&self, device: DeviceId, machines: Vec<Machine>) -> Result<PairedDevice, Refusal> {
        if machines.len() > MACHINES_MOST {
            return Err(Refusal::invalid(format!(
                "A device is handed {MACHINES_MOST} machines at most."
            )));
        }
        for machine in &machines {
            let name = machine.name.trim();
            if name.is_empty() || name.chars().count() > NAME_MOST {
                return Err(Refusal::invalid(format!(
                    "A machine's name has 1 to {NAME_MOST} characters."
                )));
            }
            if !matches!(URL_SAFE_NO_PAD.decode(&machine.host_key), Ok(key) if key.len() == 32) {
                return Err(Refusal::invalid(
                    "A machine's host key is an Ed25519 public key: 32 bytes, as base64url.",
                ));
            }
            if door_host(&machine.door).is_none() {
                return Err(Refusal::invalid(
                    "A machine's door is an https address with no path: https://name or \
                     https://name:port.",
                ));
            }
        }
        let _changing = self.0.changing.lock().unwrap();
        let mut known = self.0.known.lock().unwrap().clone();
        let Some(one) = (known.iter_mut()).find(|one| one.id == device && one.removed_at.is_none())
        else {
            return Err(Refusal::not_found("This machine has no such device."));
        };
        one.machines = machines;
        let handed = one.clone();
        self.keep(known)?;
        Ok(handed)
    }

    /// The other machines `device` was handed; none for one this machine
    /// lets in no more, and for a caller that is no device.
    fn handed(&self, device: Option<DeviceId>) -> Vec<Machine> {
        let known = self.0.known.lock().unwrap();
        (known.iter())
            .find(|one| Some(one.id) == device && one.removed_at.is_none())
            .map(|one| one.machines.clone())
            .unwrap_or_default()
    }

    /// The doors of the other machines this machine's devices were handed,
    /// each once, as `name` or `name:port`: where a page this machine
    /// serves may connect besides its own door.
    pub fn handed_doors(&self) -> Vec<String> {
        let known = self.0.known.lock().unwrap();
        let mut doors: Vec<String> = (known.iter())
            .filter(|one| one.removed_at.is_none())
            .flat_map(|one| &one.machines)
            .filter_map(|machine| door_host(&machine.door))
            .map(str::to_owned)
            .collect();
        doors.sort();
        doors.dedup();
        doors
    }

    /// The machines this one expects now, the oldest first.
    fn expected(&self) -> Vec<Guest> {
        let now = now_ms();
        let guests = self.0.guests.lock().unwrap();
        guests
            .iter()
            .filter(|one| one.until > now)
            .cloned()
            .collect()
    }

    /// Expects the machine `expect` describes, by `by`'s session, none
    /// for the console: a guest at the door from now on, for one move.
    /// Expected already by that key for that Project, it is the same
    /// guest, with its time begun anew.
    fn expect(&self, expect: Expect, by: Option<DeviceId>) -> Result<Guest, Refusal> {
        let name = expect.name.trim();
        if name.is_empty() || name.chars().count() > NAME_MOST {
            return Err(Refusal::invalid(format!(
                "A machine's name has 1 to {NAME_MOST} characters."
            )));
        }
        if !matches!(URL_SAFE_NO_PAD.decode(&expect.key), Ok(key) if key.len() == 32) {
            return Err(Refusal::invalid(
                "A machine's host key is an Ed25519 public key: 32 bytes, as base64url.",
            ));
        }
        if expect.key == self.host_key_text() {
            return Err(Refusal::invalid(
                "That is this machine's own key: a Task moves within it with no guest.",
            ));
        }
        let _changing = self.0.changing.lock().unwrap();
        let now = now_ms();
        let mut guests = self.expected();
        let same = |one: &Guest| one.key == expect.key && one.project == expect.project;
        let id = match guests.iter().position(same) {
            Some(at) => guests.remove(at).id,
            None => DeviceId::new(),
        };
        if guests.len() >= GUESTS_MOST {
            return Err(Refusal::conflict(
                "This machine expects too many Tasks now. Remove a machine it expects: banda devices list",
            ));
        }
        let guest = Guest {
            id,
            name: name.to_owned(),
            key: expect.key,
            project: expect.project,
            expected_at: now,
            expected_by: by,
            until: now + GUEST_FOR,
        };
        guests.push(guest.clone());
        self.keep_guests(guests)?;
        Ok(guest)
    }

    /// Expects the guest `device` no more: its sessions end. Whether it
    /// was one.
    fn unexpect(&self, device: DeviceId) -> Result<bool, Refusal> {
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
    fn keep_guests(&self, guests: Vec<Guest>) -> Result<(), Refusal> {
        let bytes = serde_json::to_vec_pretty(&guests).map_err(internal)?;
        banda_kernel::host::write_private(&self.0.guests_file, &bytes).map_err(internal)?;
        *self.0.guests.lock().unwrap() = guests;
        self.0.kept.send_modify(|kept| *kept += 1);
        Ok(())
    }

    /// Removes `device`: its record stays, marked, and its sessions end.
    /// A guest is expected no more, and keeps no record.
    fn remove(&self, device: DeviceId) -> Result<(), Refusal> {
        if self.unexpect(device)? {
            return Ok(());
        }
        let _changing = self.0.changing.lock().unwrap();
        let mut known = self.0.known.lock().unwrap().clone();
        let Some(one) = (known.iter_mut()).find(|one| one.id == device && one.removed_at.is_none())
        else {
            return Err(Refusal::not_found("This machine has no such device."));
        };
        one.removed_at = Some(now_ms());
        self.keep(known)?;
        // What it invited comes in no more.
        (self.0.invitations.lock().unwrap()).retain(|one| one.by != Some(device));
        self.0.removals.send_modify(|removed| *removed += 1);
        // It is told nothing more; a file that would not write keeps a
        // subscription `push` finds no device for.
        let _ = self.0.pushes.keep(device, None);
        Ok(())
    }

    /// The devices that take pushes from this machine.
    pub fn pushed(&self) -> Vec<DeviceId> {
        let paired = self.listed();
        let takes = |(id, _): (DeviceId, _)| paired.iter().any(|one| one.id == id).then_some(id);
        self.0.pushes.all().into_iter().filter_map(takes).collect()
    }

    /// Counts up as a device is paired, handed machines or removed, and
    /// as one says where its pushes go.
    pub fn changes(&self) -> watch::Receiver<u64> {
        self.0.kept.subscribe()
    }

    /// Whether the Person looks at Banda on some device that reaches this
    /// machine, as the devices say (`devices.front`): they see there what
    /// calls them, and a push would say it twice.
    pub fn looking(&self) -> bool {
        !self.0.front.borrow().is_empty()
    }

    /// Whether they look at it on a device other than `device`, now and
    /// as it changes.
    fn elsewhere(&self, device: DeviceId) -> Stream {
        watching_as(self.0.front.subscribe(), move |front| {
            Some(Value::Bool(front.iter().any(|one| *one != device)))
        })
    }

    /// A window of `device` says its Person looks at Banda there, or,
    /// with `looks` false, no more.
    fn looks(&self, device: DeviceId, looks: bool) {
        self.0.front.send_modify(|front| {
            if looks {
                front.push(device);
            } else if let Some(at) = front.iter().position(|one| *one == device) {
                front.swap_remove(at);
            }
        });
    }

    /// Pushes `pushed` to `device`, where it said a push reaches it; or
    /// says why none went.
    pub async fn push(&self, device: DeviceId, pushed: &Pushed) -> Result<(), Refusal> {
        if !self.listed().iter().any(|one| one.id == device) {
            return Err(Refusal::not_found("This machine has no such device."));
        }
        self.0.pushes.push(device, pushed).await
    }

    /// Lets go of each asking whose time is out, or whose device went
    /// from the door, and says what is left to who hears them.
    fn tidy(&self) {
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
    fn allow(&self, code: &str, by: Option<DeviceId>) -> Result<PairedDevice, Refusal> {
        let Waiting { ask, key, answer } = self.answered(code)?;
        let add = Add {
            key,
            name: ask.name,
            kind: ask.kind,
            origin: ask.origin,
            here: false,
        };
        let paired = self.add(add, by);
        // Told either way: a device that was not paired asks again.
        let _ = answer.send(paired.clone().map(|device| device.id));
        self.tidy();
        paired
    }

    /// Sends the device that asks with `code` away.
    fn refuse(&self, code: &str) -> Result<(), Refusal> {
        let refused = Refusal::forbidden("This device was not allowed to join this machine.");
        let _ = self.answered(code)?.answer.send(Err(refused));
        self.tidy();
        Ok(())
    }

    /// Makes an invitation by `by`'s session, none for the console: its
    /// secret, and when its time is out. It lets one device in.
    fn invite(&self, by: Option<DeviceId>) -> Result<(String, i64), Refusal> {
        let mut secret = [0u8; 32];
        SystemRandom::new().fill(&mut secret).map_err(internal)?;
        let now = now_ms();
        let until = now + INVITED_FOR;
        let mut invitations = self.0.invitations.lock().unwrap();
        invitations.retain(|one| one.until > now);
        if invitations.len() >= INVITED_MOST {
            return Err(Refusal::conflict(
                "Too many invitations wait to be used on this machine. Use one, or try again \
                 in a few minutes.",
            ));
        }
        invitations.push(Invited {
            secret,
            until,
            by,
            used_by: None,
        });
        Ok((URL_SAFE_NO_PAD.encode(secret), until))
    }

    /// Holds for the device of `key` the invitation that `proof` proves
    /// on the connection the door gave `nonce`: who made it, and whether
    /// this device is the first to use it. Refused where it proves none
    /// that waits, or one another device used.
    fn invited(
        &self,
        proof: &str,
        nonce: &str,
        key: &str,
    ) -> Result<(Option<DeviceId>, bool), Refusal> {
        let refused = || {
            Refusal::forbidden(
                "This invitation was used already, or its time is out. Make a new one on \
                 that machine.",
            )
        };
        let proof = URL_SAFE_NO_PAD.decode(proof).map_err(|_| refused())?;
        let message = devices::invited_message(nonce, key);
        let proves = |one: &Invited| {
            let secret = hmac::Key::new(hmac::HMAC_SHA256, &one.secret);
            hmac::verify(&secret, message.as_bytes(), &proof).is_ok()
        };
        let now = now_ms();
        let mut invitations = self.0.invitations.lock().unwrap();
        invitations.retain(|one| one.until > now);
        let one = invitations.iter_mut().find(|one| proves(one));
        let one = one.ok_or_else(refused)?;
        let first = one.used_by.is_none();
        if one.used_by.as_deref().is_some_and(|used| used != key) {
            return Err(refused());
        }
        one.used_by = Some(key.to_owned());
        Ok((one.by, first))
    }

    /// The device of `key` came in by its invitation as `device`: an
    /// asking it left without one, as from another page, is answered so.
    fn joined(&self, key: &str, device: DeviceId) {
        let left: Vec<Waiting> = {
            let mut waiting = self.0.waiting.lock().unwrap();
            let (left, stay) = waiting.drain(..).partition(|one| one.key == key);
            *waiting = stay;
            left
        };
        for one in left {
            let _ = one.answer.send(Ok(device));
        }
        self.tidy();
    }

    /// The device of `key` was not paired after all: the invitation it
    /// was the first to use waits for a device again.
    fn uninvited(&self, key: &str) {
        let mut invitations = self.0.invitations.lock().unwrap();
        for one in invitations.iter_mut() {
            if one.used_by.as_deref() == Some(key) {
                one.used_by = None;
            }
        }
    }

    /// Writes the devices' file, whole, and only then has the door read
    /// them so: a change that was not kept is not made.
    fn keep(&self, known: Vec<PairedDevice>) -> Result<(), Refusal> {
        let bytes = serde_json::to_vec_pretty(&known).map_err(internal)?;
        banda_kernel::host::write_private(&self.0.file, &bytes).map_err(internal)?;
        *self.0.known.lock().unwrap() = known;
        self.0.kept.send_modify(|kept| *kept += 1);
        Ok(())
    }
}

fn internal(error: impl std::fmt::Display) -> Refusal {
    tracing::error!(%error, "the devices were not kept");
    Refusal::internal()
}

/// The host key in `file`, made there on first use. One that does not
/// read is put aside and made again, so the engine starts all the same:
/// the machine is then another to its devices, which pair again.
fn host_key(file: &Path) -> std::io::Result<Ed25519KeyPair> {
    let other = |error: &dyn std::fmt::Display| std::io::Error::other(error.to_string());
    let read = |bytes: &[u8]| Ed25519KeyPair::from_pkcs8(bytes).map_err(|error| other(&error));
    match std::fs::read(file) {
        Ok(bytes) => match read(&bytes) {
            Ok(key) => return Ok(key),
            Err(error) => {
                tracing::warn!(%error, "the host key does not read: it is put aside, and made again");
                let _ = std::fs::rename(file, file.with_extension("unread"));
            }
        },
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => return Err(error),
    }
    let made =
        Ed25519KeyPair::generate_pkcs8(&SystemRandom::new()).map_err(|error| other(&error))?;
    banda_kernel::host::write_private(file, made.as_ref())?;
    read(made.as_ref())
}

impl Devices for Paired {
    fn host_key(&self) -> [u8; 32] {
        let key = self.0.host.public_key().as_ref();
        key.try_into().expect("an Ed25519 public key is 32 bytes")
    }

    fn sign(&self, message: &[u8]) -> [u8; 64] {
        let sig = self.0.host.sign(message);
        (sig.as_ref().try_into()).expect("an Ed25519 signature is 64 bytes")
    }

    fn device(&self, id: DeviceId) -> Option<Device> {
        let key = |key: &str| URL_SAFE_NO_PAD.decode(key).ok()?.try_into().ok();
        // A guest past its time stays known, so it is told why it gets
        // no session, until the next change lets go of it.
        if let Some(guest) = (self.0.guests.lock().unwrap().iter()).find(|one| one.id == id) {
            return Some(Device {
                key: key(&guest.key)?,
                person: self.0.owner,
                origin: None,
                removed: false,
                guest: Some(devices::Guest {
                    project: guest.project,
                    until: guest.until,
                }),
            });
        }
        let known = self.0.known.lock().unwrap();
        let one = known.iter().find(|one| one.id == id)?;
        Some(Device {
            key: key(&one.key)?,
            person: self.0.owner,
            origin: one.origin.clone(),
            removed: one.removed_at.is_some(),
            guest: None,
        })
    }

    fn removals(&self) -> watch::Receiver<u64> {
        self.0.removals.subscribe()
    }

    fn ask(&self, asking: Asking) -> Result<Asked, Refusal> {
        self.tidy();
        let invalid = || Refusal::invalid("A device is a desktop, a browser, a phone or a cli.");
        let kind = serde_json::from_value(Value::String(asking.kind)).map_err(|_| invalid())?;
        let key = URL_SAFE_NO_PAD.encode(asking.key);
        let now = now_ms();
        let until = now + ASKING_FOR;
        let (answer, heard) = oneshot::channel();
        // The Person allowed it as they made the invitation: nobody is
        // asked, and it waits only for its record to be written.
        if let Some(proof) = &asking.invited {
            let (by, first) = self.invited(proof, &asking.nonce, &key)?;
            let add = Add {
                key: key.clone(),
                name: asking.name,
                kind,
                origin: asking.origin,
                here: false,
            };
            let paired = self.clone();
            tokio::task::spawn_blocking(move || {
                let device = paired.pair(add, by, true).map(|device| device.id);
                match &device {
                    Ok(device) => paired.joined(&key, *device),
                    // What it was the first to use is not used up by a
                    // record that was not kept.
                    Err(_) if first => paired.uninvited(&key),
                    Err(_) => {}
                }
                let _ = answer.send(device);
            });
            return Ok(Asked {
                until,
                answer: heard,
            });
        }
        {
            let mut waiting = self.0.waiting.lock().unwrap();
            // One device asks once: asked again, as from a page opened
            // anew, its older asking goes.
            waiting.retain(|one| one.key != key);
            if waiting.len() >= ASKING_MOST {
                return Err(Refusal::conflict(
                    "Too many devices ask to join this machine now. Try again in a few minutes.",
                ));
            }
            // A code names one asking: another key that came to the same
            // one asks again, on a new connection, for another.
            if waiting.iter().any(|one| one.ask.code == asking.code) {
                return Err(Refusal::conflict(
                    "Another device asks under this code now. Ask again.",
                ));
            }
            waiting.push(Waiting {
                ask: Ask {
                    code: asking.code,
                    name: asking.name,
                    kind,
                    origin: asking.origin,
                    asked_at: now,
                    until,
                },
                key,
                answer,
            });
        }
        self.tidy();
        Ok(Asked {
            until,
            answer: heard,
        })
    }

    fn left(&self, _code: &str) {
        // Its answer is let go of: it goes with the rest that went.
        self.tidy();
    }
}

/// How long a door that would not be served, or taken down, waits
/// before it is asked again: Tailscale may have come up, or the Person
/// turned HTTPS on.
const SERVE_AGAIN: std::time::Duration = std::time::Duration::from_secs(5 * 60);

/// What this Banda served on the tailnet, kept in its state so a run
/// after takes down only that: the tailnet's HTTPS port, and the loopback
/// port of the door it went to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
struct Served {
    https: u16,
    door: u16,
}

/// The file of what this Banda served, in the engine's state.
const SERVED: &str = "served-door.json";

/// Keeps this machine's door served on the tailnet, on `https`, as
/// `wanted` says (ADR 0152, decision 4).
///
/// - On, at the engine's start too, as the door's port may differ from
///   the last run's: served, unless the port serves something else, the
///   Person's own, which is not replaced: that is said, as why not.
/// - Off: what this Banda served is taken down, and only that, at the
///   start too, as the key may have gone off while no engine ran; a door
///   the Person served by hand, and anything else on the port, stays.
///
/// What it served is kept in the state. Why it would not, or could not
/// take it down, is kept for `devices.list`, and it is asked again in a
/// while.
pub async fn keep_served(paired: Paired, mut wanted: watch::Receiver<bool>, https: u16) {
    let Some(door) = paired.0.door.get().copied() else {
        return;
    };
    let file = paired.0.file.with_file_name(SERVED);
    loop {
        let on = *wanted.borrow_and_update();
        let kept = (std::fs::read(&file).ok())
            .and_then(|bytes| serde_json::from_slice::<Served>(&bytes).ok());
        let done = match on {
            true => serve_owned(https, door, kept, &file).await,
            false => match kept {
                Some(kept) => unserve_owned(kept, door, &file).await,
                None => Ok(()),
            },
        };
        if let Err(why) = &done {
            tracing::warn!(%why, https, on, "the door is not as machine.toml asks");
        }
        let failed = done.is_err();
        *paired.0.serve_why.lock().unwrap() = done.err();
        tokio::select! {
            changed = wanted.changed() => if changed.is_err() { return },
            () = tokio::time::sleep(SERVE_AGAIN), if failed => {}
        }
    }
}

/// Serves the door on loopback `door` on `https`, where the port is free
/// or serves the door already, this run's or the one `kept`; and keeps
/// what it served in `file`.
async fn serve_owned(
    https: u16,
    door: u16,
    kept: Option<Served>,
    file: &Path,
) -> Result<(), String> {
    let said = served::serving().await?;
    let ours: Vec<u16> = std::iter::once(door)
        .chain(kept.map(|kept| kept.door))
        .collect();
    if let served::On::Else(what) = served::on_port(&said, https, &ours) {
        return Err(format!(
            "Port {https} of your tailnet serves something else here ({what}). Banda \
             leaves it as it is: take it down, or serve the door by hand."
        ));
    }
    served::serve(https, door).await?;
    let bytes = serde_json::to_vec(&Served { https, door }).map_err(|error| error.to_string())?;
    banda_kernel::host::write_private(file, &bytes).map_err(|error| error.to_string())
}

/// Takes down what this Banda served (`kept`), where its port still goes
/// to a door of Banda's, `kept`'s or this run's; and forgets it.
async fn unserve_owned(kept: Served, door: u16, file: &Path) -> Result<(), String> {
    let said = served::serving().await?;
    if served::on_port(&said, kept.https, &[kept.door, door]) == served::On::Door {
        served::unserve(kept.https)
            .await
            .map_err(|why| format!("Banda could not take its door down. {why}"))?;
    }
    match std::fs::remove_file(file) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error.to_string()),
        _ => Ok(()),
    }
}

/// A code as the Person typed it, as the door says them: in capitals,
/// with its dash, and each letter that reads as a digit taken for it.
fn typed(code: &str) -> String {
    let letters: String = code
        .chars()
        .filter(|letter| letter.is_ascii_alphanumeric())
        .map(|letter| match letter.to_ascii_uppercase() {
            'O' => '0',
            'I' | 'L' => '1',
            letter => letter,
        })
        .collect();
    match letters.len() {
        8 => format!("{}-{}", &letters[..4], &letters[4..]),
        _ => letters,
    }
}

/// The host of a door's address, with its port where it has one, if the
/// address is `https://` and that alone: plain letters, digits, dots and
/// dashes, so it is put in a page's policy as it is.
fn door_host(door: &str) -> Option<&str> {
    let host = door.strip_prefix("https://")?;
    let (name, port) = match host.split_once(':') {
        Some((name, port)) => (name, Some(port)),
        None => (host, None),
    };
    let plain = |part: &str| {
        !part.is_empty() && part.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
    };
    let named = name.len() <= 253 && name.split('.').all(plain);
    let ported = port.is_none_or(|port| port.parse::<u16>().is_ok_and(|port| port > 0));
    (named && ported).then_some(host)
}

/// The devices module.
pub struct DevicesModule {
    paired: Paired,
}

impl DevicesModule {
    pub fn new(paired: Paired) -> Self {
        Self { paired }
    }
}

banda_kernel::methods! {
    DevicesModule(Call) as "DevicesMethods" in "devices/" {
        /// This machine's host key, and the devices it lets in at its
        /// door, the oldest first.
        call list(Nothing) -> Listed, Manage, read;
        /// Pairs a device by its public key, so it comes in at this
        /// machine's door as the Person. One whose key is paired already
        /// is answered as it is.
        command add(Add) -> PairedDevice, Manage;
        /// Removes a device: its sessions end at once, and it opens none
        /// until it is paired again. Said in the machine's log, `removed`.
        command remove(Remove) -> (), Manage;
        /// The devices that ask at the door to be paired now, then again
        /// as one asks, is answered or runs out of time: each with the
        /// code its own screen shows.
        stream asking(Nothing) -> Vec<Ask>, Manage, read;
        /// Pairs the device that asks with this code, so it comes in at
        /// this machine's door as the Person. Allow it only where its
        /// screen shows the same code.
        command allow(Answer) -> PairedDevice, Manage;
        /// Sends the device that asks with this code away.
        command refuse(Answer) -> (), Manage;
        /// Makes an invitation (ADR 0152, decision 3): a secret that lets
        /// one device in at this machine's door with no one asked, for
        /// five minutes, and a link that carries it for each place the
        /// door is served. Refused where nothing serves the door beyond
        /// this machine: no other device would reach it. Whoever holds
        /// the link joins as the Person: give it only to a device of
        /// theirs.
        command invite(Nothing) -> Invitation, Manage;
        /// Hands a device the other machines it was let in on, in place
        /// of those it had: it reads them in its own record
        /// (`devices.list`) and reaches each at its door, and the page
        /// this machine serves may connect there.
        command hand(Hand) -> PairedDevice, Manage;
        /// The other machines the device that asks was handed, then again
        /// as this machine's devices change: where it reaches each, and
        /// as which device. None for a program on the machine.
        stream machines(Nothing) -> Vec<Machine>, Manage, read;
        /// Expects another of the Person's machines, by its host key, to
        /// bring one Task into this Project (ADR 0125, decision 4): it
        /// comes in at this machine's door as a guest, calls only what a
        /// move needs there, and is expected for a day at most. Answers
        /// the device it is here, which its `hello` names, this machine's
        /// host key, and where its door is reached.
        command expect(Expect) -> Expected, Manage;
        /// Said by a guest as its move ended, whichever way: this machine
        /// expects it no more, and its session ends.
        command leave(Nothing) -> (), Manage, guest;
        /// Says where a push reaches the device that asks while it is
        /// not looking, as its browser's subscription has it; with none,
        /// this machine pushes to it no more.
        command push_to(PushTo) -> (), Manage;
        /// Pushes a few words to the device that asks, so its Person
        /// sees that pushes from this machine reach it.
        command push_try(Nothing) -> (), Manage;
        /// Held by the device that asks while its Person looks at Banda
        /// there: this machine pushes to no device while one holds it. It
        /// says `true` once, and ends as the device lets go of it.
        stream front(Nothing) -> bool, Manage, read;
        /// Whether the Person looks at Banda on a device other than the
        /// one that asks, now and as it changes: a window they do not
        /// look at tells of nothing while they see it there.
        stream elsewhere(Nothing) -> bool, Manage, read;
    }
}

/// The asking the Person answers, by its code.
#[derive(Debug, Deserialize, JsonSchema, TS)]
#[ts(export, export_to = "devices/")]
pub struct Answer {
    /// As both screens show it: `4F7K-92QD`.
    code: String,
}

/// What `devices.invite` answers: an invitation, as the Person hands it
/// to the device it is for.
#[derive(Debug, Serialize, Deserialize, TS)]
#[ts(export, export_to = "devices/")]
pub struct Invitation {
    /// What the device proves it holds as it asks: 32 random bytes, as
    /// base64url. It is said once, here.
    pub secret: String,
    /// This machine's host key, which the device holds its door to.
    pub host_key: String,
    /// When its time is out, in ms since the epoch.
    #[ts(type = "number")]
    pub until: i64,
    /// The invitation as a link, one for each place this machine's door
    /// is served beyond loopback: `https://<door>/#<host key>.<secret>`.
    pub links: Vec<String>,
    /// The device whose session made it, as the device it lets in names
    /// it (`added_by`); none for this machine's console.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub by: Option<DeviceId>,
}

/// The machine `devices.expect` is asked to expect.
#[derive(Debug, Deserialize, JsonSchema, TS)]
#[ts(export, export_to = "devices/")]
pub struct Expect {
    /// Its host key, public, as the device that asks pinned it: Ed25519,
    /// 32 bytes, as base64url.
    key: String,
    /// What the Person reads that machine by.
    name: String,
    /// The Project of this machine its Task comes into.
    project: ProjectId,
}

/// What `devices.expect` answers: how the machine it expects comes in.
#[derive(Debug, Serialize, Deserialize, TS)]
#[ts(export, export_to = "devices/")]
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
}

/// What `devices.list` answers.
#[derive(Debug, Serialize, Deserialize, TS)]
#[ts(export, export_to = "devices/")]
pub struct Listed {
    /// This machine's host key, public: Ed25519, as base64url.
    pub host_key: String,
    pub devices: Vec<PairedDevice>,
    /// The machines it expects now, each to bring a Task (ADR 0125).
    #[serde(default)]
    pub guests: Vec<Guest>,
    /// Where this machine's door is served beyond loopback now, as
    /// `https://arc.example.ts.net`: none where nothing serves it.
    #[serde(default)]
    pub doors: Vec<String>,
    /// The devices that take pushes from this machine.
    #[serde(default)]
    pub pushed: Vec<DeviceId>,
    /// Why this machine's door is served nowhere though its machine.toml
    /// asks for it (`serve-door`), as Tailscale said at the last ask;
    /// none where it serves, or is not asked to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub serve_why: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema, TS)]
#[ts(export, export_to = "devices/")]
pub struct PushTo {
    /// None to take pushes from this machine no more.
    #[serde(default)]
    #[ts(optional)]
    subscription: Option<Subscription>,
}

#[derive(Debug, Deserialize, JsonSchema, TS)]
#[ts(export, export_to = "devices/")]
pub struct Add {
    /// Its public key: Ed25519, 32 bytes, as base64url.
    key: String,
    /// What the Person reads it by.
    name: String,
    kind: DeviceKind,
    /// The origin of the page it pairs from; none for a program with no
    /// page.
    #[serde(default)]
    #[ts(optional)]
    origin: Option<String>,
    /// It is this machine's own window: it pairs from Banda's window's
    /// origin.
    #[serde(default)]
    #[ts(optional, as = "Option<bool>")]
    here: bool,
}

#[derive(Debug, Deserialize, JsonSchema, TS)]
#[ts(export, export_to = "devices/")]
pub struct Remove {
    device: DeviceId,
}

#[derive(Debug, Deserialize, JsonSchema, TS)]
#[ts(export, export_to = "devices/")]
pub struct Hand {
    device: DeviceId,
    /// The other machines it was let in on.
    machines: Vec<Machine>,
}

impl DevicesModule {
    /// Where this machine's door is served beyond loopback now.
    async fn doors(&self) -> Vec<String> {
        match self.paired.0.door.get() {
            Some(port) => served::doors(*port).await,
            None => Vec::new(),
        }
    }

    async fn list(&self, _: Call, _: Nothing) -> Result<Listed, Refusal> {
        Ok(Listed {
            host_key: self.paired.host_key_text(),
            devices: self.paired.listed(),
            guests: self.paired.expected(),
            doors: self.doors().await,
            pushed: self.paired.pushed(),
            serve_why: self.paired.0.serve_why.lock().unwrap().clone(),
        })
    }

    async fn add(&self, call: Call, add: Add) -> Result<PairedDevice, Refusal> {
        let (paired, by) = (self.paired.clone(), call.device());
        written(move || paired.add(add, by)).await
    }

    async fn remove(&self, call: Call, Remove { device }: Remove) -> Result<(), Refusal> {
        let (paired, by) = (self.paired.clone(), call.participant());
        // Said in the change that removes it: a removal refused says
        // nothing.
        call.command(move |tx| {
            tx.emit(
                REMOVED,
                VERSION,
                Some(&device.to_string()),
                by,
                &Value::Null,
            )?;
            Ok(paired.remove(device)?)
        })
        .await
    }

    async fn expect(&self, call: Call, expect: Expect) -> Result<Expected, Refusal> {
        let (paired, by) = (self.paired.clone(), call.device());
        let guest = written(move || paired.expect(expect, by)).await?;
        Ok(Expected {
            guest,
            host_key: self.paired.host_key_text(),
            doors: self.doors().await,
            port: self.paired.0.door.get().copied(),
        })
    }

    async fn leave(&self, call: Call, _: Nothing) -> Result<(), Refusal> {
        let (paired, guest) = (self.paired.clone(), asks(&call)?);
        match written(move || paired.unexpect(guest)).await? {
            true => Ok(()),
            false => Err(Refusal::invalid(
                "Only a machine this one expects says it leaves.",
            )),
        }
    }

    async fn asking(&self, _: Call, _: Nothing) -> Result<Stream, Refusal> {
        self.paired.tidy();
        Ok(watching(self.paired.0.asking.subscribe()))
    }

    async fn allow(&self, call: Call, Answer { code }: Answer) -> Result<PairedDevice, Refusal> {
        let (paired, by) = (self.paired.clone(), call.device());
        written(move || paired.allow(&code, by)).await
    }

    async fn refuse(&self, _: Call, Answer { code }: Answer) -> Result<(), Refusal> {
        self.paired.refuse(&code)
    }

    async fn invite(&self, call: Call, _: Nothing) -> Result<Invitation, Refusal> {
        let doors = self.doors().await;
        if doors.is_empty() {
            return Err(Refusal::conflict(
                "Nothing serves this machine's door beyond the machine itself, so no other \
                 device could use an invitation. Serve its door on your tailnet first.",
            ));
        }
        let by = call.device();
        let (secret, until) = self.paired.invite(by)?;
        let host_key = self.paired.host_key_text();
        let link = |door: String| format!("{door}/#{host_key}.{secret}");
        let links = doors.into_iter().map(link).collect();
        Ok(Invitation {
            secret,
            host_key,
            until,
            links,
            by,
        })
    }

    async fn machines(&self, call: Call, _: Nothing) -> Result<Stream, Refusal> {
        let (paired, device) = (self.paired.clone(), call.device());
        Ok(watching_as(self.paired.0.kept.subscribe(), move |_| {
            serde_json::to_value(paired.handed(device)).ok()
        }))
    }

    async fn hand(&self, _: Call, hand: Hand) -> Result<PairedDevice, Refusal> {
        let paired = self.paired.clone();
        written(move || paired.hand(hand.device, hand.machines)).await
    }
}

impl DevicesModule {
    async fn push_to(&self, call: Call, to: PushTo) -> Result<(), Refusal> {
        let (paired, device) = (self.paired.clone(), asks(&call)?);
        written(move || {
            paired.0.pushes.keep(device, to.subscription)?;
            paired.0.kept.send_modify(|kept| *kept += 1);
            Ok(())
        })
        .await
    }

    async fn front(&self, call: Call, _: Nothing) -> Result<Stream, Refusal> {
        let device = asks(&call)?;
        let (says, stream) = tokio::sync::mpsc::channel(1);
        let paired = self.paired.clone();
        paired.looks(device, true);
        tokio::spawn(async move {
            let _ = says.send(Value::Bool(true)).await;
            // Its device stopped hearing it, or its session ended.
            says.closed().await;
            paired.looks(device, false);
        });
        Ok(stream)
    }

    async fn elsewhere(&self, call: Call, _: Nothing) -> Result<Stream, Refusal> {
        Ok(self.paired.elsewhere(asks(&call)?))
    }

    async fn push_try(&self, call: Call, _: Nothing) -> Result<(), Refusal> {
        let pushed = Pushed {
            title: "Banda".to_owned(),
            body: "Pushes from this machine reach this device.".to_owned(),
            tag: "banda.try".to_owned(),
            to: None,
        };
        self.paired.push(asks(&call)?, &pushed).await
    }
}

/// The device a call came from, which alone says where its pushes go and
/// whether its Person looks.
fn asks(call: &Call) -> Result<DeviceId, Refusal> {
    call.device().ok_or_else(|| {
        Refusal::invalid("Only a device says this of itself: a program on the machine is none.")
    })
}

/// Runs a change that writes the devices' file where a wait for the disk
/// holds up no other call.
async fn written<T: Send + 'static>(
    change: impl FnOnce() -> Result<T, Refusal> + Send + 'static,
) -> Result<T, Refusal> {
    tokio::task::spawn_blocking(change)
        .await
        .map_err(internal)?
}

#[async_trait::async_trait]
impl Module for DevicesModule {
    fn name(&self) -> &'static str {
        "devices"
    }

    fn scope(&self) -> Scope {
        Scope::Machine
    }

    fn migrations(&self) -> &'static [&'static str] {
        &[]
    }

    fn right(&self, method: &str) -> Option<Right> {
        Self::method_right(method)
    }

    fn kind(&self, method: &str) -> Option<Kind> {
        Self::method_kind(method)
    }

    fn guests_reach(&self, method: &str) -> bool {
        Self::method_guests(method)
    }

    async fn call(&self, call: Call, method: &str, params: Value) -> Result<Value, Refusal> {
        self.dispatch(call, method, params).await
    }

    async fn stream(&self, call: Call, method: &str, params: Value) -> Result<Stream, Refusal> {
        self.dispatch_stream(call, method, params).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn add(key: &str, name: &str) -> Add {
        Add {
            key: key.to_owned(),
            name: name.to_owned(),
            kind: DeviceKind::Phone,
            origin: Some("https://arc.example".to_owned()),
            here: false,
        }
    }

    /// A device's asking: its key `byte` over, named `name`, with `code`.
    fn asking(byte: u8, name: &str, code: &str) -> Asking {
        Asking {
            key: [byte; 32],
            name: name.to_owned(),
            kind: "browser".to_owned(),
            origin: Some("https://arc.example".to_owned()),
            code: code.to_owned(),
            nonce: "nonce".to_owned(),
            invited: None,
        }
    }

    #[tokio::test]
    async fn a_device_hears_that_its_person_looks_at_another_and_not_at_itself() {
        let state = tempfile::tempdir().unwrap();
        let paired = Paired::open(state.path(), PersonId::new()).unwrap();
        let (mac, phone) = (DeviceId::new(), DeviceId::new());
        let mut heard = paired.elsewhere(mac);
        assert_eq!(heard.recv().await, Some(Value::Bool(false)));
        // Its own window in front is not another device's.
        paired.looks(mac, true);
        assert_eq!(heard.recv().await, Some(Value::Bool(false)));
        assert!(paired.looking());
        // Two of the phone's windows: it looks there until both let go.
        paired.looks(phone, true);
        assert_eq!(heard.recv().await, Some(Value::Bool(true)));
        paired.looks(phone, true);
        assert_eq!(heard.recv().await, Some(Value::Bool(true)));
        paired.looks(phone, false);
        assert_eq!(heard.recv().await, Some(Value::Bool(true)));
        paired.looks(phone, false);
        assert_eq!(heard.recv().await, Some(Value::Bool(false)));
        paired.looks(mac, false);
        assert!(!paired.looking());
    }

    #[tokio::test]
    async fn a_device_that_asks_waits_for_the_person_who_allows_it_by_its_code_or_refuses_it() {
        let state = tempfile::tempdir().unwrap();
        let paired = Paired::open(state.path(), PersonId::new()).unwrap();
        let heard = paired.0.asking.subscribe();
        let Asked { until, mut answer } = paired.ask(asking(1, "Safari", "4F7K-92QD")).unwrap();
        assert!(until > now_ms());
        // Every window that is the Person here hears it, with its code.
        let said = heard.borrow().clone();
        assert_eq!(said.len(), 1);
        assert_eq!(
            (said[0].code.as_str(), said[0].name.as_str(), said[0].kind),
            ("4F7K-92QD", "Safari", DeviceKind::Browser)
        );
        assert!(answer.try_recv().is_err());
        // Another code allows nothing; its own, as the Person types it,
        // pairs it from where it asked, and says who allowed it.
        let by = DeviceId::new();
        let none = paired.allow("0000-0000", Some(by)).unwrap_err();
        assert_eq!(none.code, banda_kernel::Code::NotFound);
        let device = paired.allow(" 4f7k-92qd ", Some(by)).unwrap();
        assert_eq!(answer.try_recv().unwrap(), Ok(device.id));
        assert_eq!(device.name, "Safari");
        assert_eq!(device.origin.as_deref(), Some("https://arc.example"));
        assert_eq!(device.added_by, Some(by));
        assert_eq!(paired.device(device.id).unwrap().key, [1u8; 32]);
        assert!(heard.borrow().is_empty());
        // Allowed once: the code is no more.
        assert!(paired.allow("4F7K-92QD", None).is_err());

        // Refused, it hears so, and is not paired.
        let Asked { mut answer, .. } = paired.ask(asking(2, "iPhone", "AAAA-BBBB")).unwrap();
        paired.refuse("AAAA-BBBB").unwrap();
        assert!(answer.try_recv().unwrap().is_err());
        assert_eq!(paired.listed().len(), 1);
        assert!(heard.borrow().is_empty());
    }

    #[tokio::test]
    async fn only_a_few_devices_ask_at_once_each_once_under_a_code_of_its_own_and_one_that_left_makes_room()
     {
        let state = tempfile::tempdir().unwrap();
        let paired = Paired::open(state.path(), PersonId::new()).unwrap();
        let heard = paired.0.asking.subscribe();
        let mut waiting = Vec::new();
        for byte in 0..ASKING_MOST as u8 {
            let code = format!("AB12-{byte:04}");
            waiting.push(paired.ask(asking(byte, "one", &code)).unwrap());
        }
        let Err(full) = paired.ask(asking(99, "one more", "FE11-0000")) else {
            panic!("it keeps no more than a few");
        };
        assert_eq!(full.code, banda_kernel::Code::Conflict);
        // One that asks again takes its own place, under its new code.
        waiting.push(paired.ask(asking(0, "one", "AB12-AGA1")).unwrap());
        assert_eq!(heard.borrow().len(), ASKING_MOST);
        assert!(heard.borrow().iter().all(|one| one.code != "AB12-0000"));
        assert!(paired.allow("AB12-0000", None).is_err());
        // One that left the door is forgotten as the door says so, and
        // makes room for another.
        drop(waiting.remove(1));
        paired.left("AB12-0001");
        assert!(heard.borrow().iter().all(|one| one.code != "AB12-0001"));
        assert_eq!(heard.borrow().len(), ASKING_MOST - 1);
        // A code names one asking: another key under it asks again.
        let Err(taken) = paired.ask(asking(98, "another", "AB12-0003")) else {
            panic!("two devices never wait under one code");
        };
        assert_eq!(taken.code, banda_kernel::Code::Conflict);
        paired.ask(asking(99, "one more", "R00M-0000")).unwrap();
        assert!(heard.borrow().iter().any(|one| one.code == "R00M-0000"));
        // What is not a kind of device is not kept.
        let toaster = Asking {
            kind: "toaster".to_owned(),
            ..asking(50, "toaster", "T0AS-TER0")
        };
        assert!(paired.ask(toaster).is_err());
    }

    #[test]
    fn only_a_few_invitations_wait_at_once() {
        let state = tempfile::tempdir().unwrap();
        let paired = Paired::open(state.path(), PersonId::new()).unwrap();
        let secrets: Vec<String> = (0..INVITED_MOST)
            .map(|_| paired.invite(None).unwrap().0)
            .collect();
        // Each is its own.
        let mut once = secrets.clone();
        once.sort();
        once.dedup();
        assert_eq!(once.len(), INVITED_MOST);
        let Err(full) = paired.invite(None) else {
            panic!("one more than the most is refused");
        };
        assert_eq!(full.code, banda_kernel::Code::Conflict);
        // A proof that proves none of them takes none out.
        assert!(paired.invited("bm90LWEtcHJvb2Y", "nonce", "key").is_err());
        assert!(paired.invite(None).is_err());
    }

    #[test]
    fn a_code_is_read_as_the_person_typed_it() {
        for said in ["4F7K-92QD", " 4f7k-92qd ", "4f7k92qd", "4F7K 92QD"] {
            assert_eq!(typed(said), "4F7K-92QD", "{said}");
        }
        // A letter that reads as a digit is that digit: the door says
        // neither O, I nor L.
        assert_eq!(typed("o0il-1234"), "0011-1234");
        // What is no code stays what it is, and finds nothing.
        assert_eq!(typed("4F7K"), "4F7K");
    }

    #[test]
    fn a_device_is_paired_by_a_key_and_a_name_that_fit_and_kept_as_it_was_removed() {
        let state = tempfile::tempdir().unwrap();
        let paired = Paired::open(state.path(), PersonId::new()).unwrap();
        let key = URL_SAFE_NO_PAD.encode([7u8; 32]);
        for (key, name) in [
            ("not a key", "iPhone"),
            (URL_SAFE_NO_PAD.encode([7u8; 31]).as_str(), "iPhone"),
            (key.as_str(), "  "),
            (key.as_str(), "x".repeat(NAME_MOST + 1).as_str()),
        ] {
            let refused = paired.add(add(key, name), None).unwrap_err();
            assert_eq!(refused.code, banda_kernel::Code::Invalid, "{key} {name}");
        }
        let phone = paired.add(add(&key, " iPhone "), None).unwrap();
        assert_eq!(phone.name, "iPhone");
        assert_eq!(phone.origin.as_deref(), Some("https://arc.example"));
        // Again from where it paired, it is the same device; from another
        // origin its key cannot be another too.
        assert_eq!(paired.add(add(&key, "iPhone"), None).unwrap().id, phone.id);
        let elsewhere = Add {
            here: true,
            ..add(&key, "This machine")
        };
        let taken = paired.add(elsewhere, None).unwrap_err();
        assert_eq!(taken.code, banda_kernel::Code::Conflict);
        let known = paired.device(phone.id).unwrap();
        assert_eq!((known.key, known.removed), ([7u8; 32], false));

        // Removed, its record says so, and it is paired no more: its key
        // pairs again as another device.
        let removals = paired.removals();
        paired.remove(phone.id).unwrap();
        assert!(removals.has_changed().unwrap());
        assert!(paired.device(phone.id).unwrap().removed);
        assert!(paired.listed().is_empty());
        let gone = paired.remove(phone.id).unwrap_err();
        assert_eq!(gone.code, banda_kernel::Code::NotFound);
        let again = paired.add(add(&key, "iPhone"), None).unwrap();
        assert_ne!(again.id, phone.id);

        // A new engine reads what the last kept.
        let reopened = Paired::open(state.path(), PersonId::new()).unwrap();
        assert_eq!(reopened.host_key(), paired.host_key());
        assert_eq!(reopened.listed(), [again]);
        assert!(reopened.device(phone.id).unwrap().removed);
    }

    #[tokio::test]
    async fn a_removal_is_said_in_the_machines_log_and_one_refused_says_nothing() {
        let root = tempfile::tempdir().unwrap();
        let owner = PersonId::new();
        let paired = Paired::open(root.path(), owner).unwrap();
        let key = URL_SAFE_NO_PAD.encode([7u8; 32]);
        let phone = paired.add(add(&key, "iPhone"), None).unwrap();
        let kernel =
            banda_kernel::Kernel::builder(root.path().join("p"), root.path().join("d"), owner)
                .machine(root.path().join("machine"))
                .module(DevicesModule::new(paired.clone()))
                .open()
                .await
                .unwrap();
        let person = banda_kernel::Participant::Person(owner);
        let remove = |device: DeviceId| {
            let command = Some(banda_kernel::CommandId::new());
            let params = serde_json::json!({ "device": device });
            kernel.answer(person, "devices.remove", None, command, params)
        };
        let unknown = remove(DeviceId::new()).await.unwrap_err();
        assert_eq!(unknown.code, banda_kernel::Code::NotFound);
        remove(phone.id).await.unwrap();
        assert!(paired.device(phone.id).unwrap().removed);
        // Removed already, it is no device to remove.
        assert!(remove(phone.id).await.is_err());

        let log = kernel.follow(person, kernel.machine().unwrap()).await;
        let events = log.unwrap().events_after(0, Default::default(), 100).await;
        let said: Vec<_> = (events.unwrap().into_iter())
            .filter(|event| event.module == "devices")
            .map(|event| (event.kind, event.subject, event.payload))
            .collect();
        let device = Some(phone.id.to_string());
        assert_eq!(said, [(REMOVED.to_owned(), device, Value::Null)]);
    }

    #[tokio::test]
    async fn only_the_person_makes_an_invitation_never_an_agents_pass() {
        let root = tempfile::tempdir().unwrap();
        let owner = PersonId::new();
        let paired = Paired::open(root.path(), owner).unwrap();
        let kernel =
            banda_kernel::Kernel::builder(root.path().join("p"), root.path().join("d"), owner)
                .machine(root.path().join("machine"))
                .module(DevicesModule::new(paired.clone()))
                .open()
                .await
                .unwrap();
        let invite = |caller: banda_kernel::Caller| {
            let command = Some(banda_kernel::CommandId::new());
            kernel.call(caller, "devices.invite", None, command, Value::Null)
        };
        let agent = banda_kernel::Caller::agent(banda_kernel::AgentId::new(), ProjectId::new());
        let refused = invite(agent).await.unwrap_err();
        assert_eq!(refused.code, banda_kernel::Code::Forbidden);
        assert!(paired.0.invitations.lock().unwrap().is_empty());
        // The Person may, but this machine's door is served nowhere: it
        // makes none, and says why.
        let person = banda_kernel::Participant::Person(owner);
        let nowhere = invite(person.into()).await.unwrap_err();
        assert_eq!(nowhere.code, banda_kernel::Code::Conflict);
        assert!(paired.0.invitations.lock().unwrap().is_empty());
    }

    #[test]
    fn a_machine_is_expected_by_its_host_key_for_one_project_and_a_day_and_let_go_of() {
        let state = tempfile::tempdir().unwrap();
        let paired = Paired::open(state.path(), PersonId::new()).unwrap();
        let (work, other) = (ProjectId::new(), ProjectId::new());
        let expect = |key: &str, name: &str, project| Expect {
            key: key.to_owned(),
            name: name.to_owned(),
            project,
        };
        let arc = URL_SAFE_NO_PAD.encode([3u8; 32]);
        for (key, name) in [
            ("not a key", "arc"),
            (arc.as_str(), " "),
            // Its own key is no other machine's.
            (paired.host_key_text().as_str(), "this one"),
        ] {
            let refused = paired.expect(expect(key, name, work), None).unwrap_err();
            assert_eq!(refused.code, banda_kernel::Code::Invalid, "{key} {name}");
        }
        let by = DeviceId::new();
        let guest = paired
            .expect(expect(&arc, " arc ", work), Some(by))
            .unwrap();
        assert_eq!((guest.name.as_str(), guest.project), ("arc", work));
        assert_eq!(guest.expected_by, Some(by));
        assert!(guest.until - guest.expected_at == GUEST_FOR);
        // The door lets it in as a guest, in that Project, as the owner,
        // from no page.
        let known = paired.device(guest.id).unwrap();
        assert_eq!(
            (known.key, known.origin, known.removed),
            ([3u8; 32], None, false)
        );
        let held = known.guest.unwrap();
        assert_eq!((held.project, held.until), (work, guest.until));
        // It is no paired device: the list says it apart.
        assert!(paired.listed().is_empty());
        assert_eq!(paired.expected(), std::slice::from_ref(&guest));

        // Expected again for that Project it is the same guest; for
        // another, another.
        let again = paired.expect(expect(&arc, "arc", work), None).unwrap();
        assert_eq!(again.id, guest.id);
        let elsewhere = paired.expect(expect(&arc, "arc", other), None).unwrap();
        assert_ne!(elsewhere.id, guest.id);
        assert_eq!(paired.expected().len(), 2);

        // Kept: an engine that starts again still expects them.
        let reopened = Paired::open(state.path(), PersonId::new()).unwrap();
        assert_eq!(reopened.expected().len(), 2);
        assert!(reopened.device(guest.id).unwrap().guest.is_some());

        // Let go of, as its move ended or the Person removed it, its
        // sessions hear, and it is known no more.
        let removals = paired.removals();
        assert!(paired.unexpect(guest.id).unwrap());
        assert!(removals.has_changed().unwrap());
        assert!(paired.device(guest.id).is_none());
        assert!(!paired.unexpect(guest.id).unwrap());
        paired.remove(elsewhere.id).unwrap();
        assert!(paired.expected().is_empty());

        // Only so many at once.
        for at in 0..GUESTS_MOST as u8 {
            let key = URL_SAFE_NO_PAD.encode([100 + at; 32]);
            paired.expect(expect(&key, "one", work), None).unwrap();
        }
        let full = paired.expect(expect(&arc, "arc", work), None).unwrap_err();
        assert_eq!(full.code, banda_kernel::Code::Conflict);
    }

    #[test]
    fn a_guest_past_its_time_is_expected_no_more() {
        let state = tempfile::tempdir().unwrap();
        let paired = Paired::open(state.path(), PersonId::new()).unwrap();
        let past = Guest {
            id: DeviceId::new(),
            name: "arc".to_owned(),
            key: URL_SAFE_NO_PAD.encode([3u8; 32]),
            project: ProjectId::new(),
            expected_at: now_ms() - GUEST_FOR - 1000,
            expected_by: None,
            until: now_ms() - 1000,
        };
        paired.keep_guests(vec![past.clone()]).unwrap();
        // The list has it no more; the door still knows whom to tell.
        assert!(paired.expected().is_empty());
        assert!(paired.device(past.id).unwrap().guest.unwrap().until < now_ms());
        assert!(!paired.unexpect(past.id).unwrap());
        // The next change lets go of its record.
        let key = URL_SAFE_NO_PAD.encode([4u8; 32]);
        let expect = Expect {
            key,
            name: "devbox".to_owned(),
            project: past.project,
        };
        paired.expect(expect, None).unwrap();
        assert!(paired.device(past.id).is_none());
    }

    #[test]
    fn a_file_that_does_not_read_is_put_aside_and_the_engine_starts_all_the_same() {
        let state = tempfile::tempdir().unwrap();
        let first = Paired::open(state.path(), PersonId::new()).unwrap();
        std::fs::write(state.path().join(DEVICES), "not json").unwrap();
        let next = Paired::open(state.path(), PersonId::new()).unwrap();
        assert!(next.listed().is_empty());
        assert_eq!(next.host_key(), first.host_key());
        assert!(state.path().join("devices.unread").exists());

        // A host key that does not read is made again: another machine to
        // its devices, which pair again.
        std::fs::write(state.path().join(HOST_KEY), "not a key").unwrap();
        let again = Paired::open(state.path(), PersonId::new()).unwrap();
        assert_ne!(again.host_key(), first.host_key());
        assert!(state.path().join("host.unread").exists());
    }

    #[test]
    fn a_device_is_handed_the_other_machines_and_the_page_may_connect_to_their_doors() {
        let state = tempfile::tempdir().unwrap();
        let paired = Paired::open(state.path(), PersonId::new()).unwrap();
        let key = URL_SAFE_NO_PAD.encode([7; 32]);
        let phone = paired.add(add(&key, "iPhone"), None).unwrap();
        let machine = |name: &str, door: &str| Machine {
            name: name.to_owned(),
            host_key: URL_SAFE_NO_PAD.encode([9; 32]),
            door: door.to_owned(),
            device: DeviceId::new(),
        };
        let devbox = machine("devbox", "https://devbox.example.ts.net");
        let mac = machine("M1PRO", "https://m1pro.example.ts.net:8443");
        let handed = paired
            .hand(phone.id, vec![devbox.clone(), mac.clone()])
            .unwrap();
        assert_eq!(handed.machines, [devbox.clone(), mac]);
        // The device reads them as its own; a program on the machine has none.
        assert_eq!(paired.handed(Some(phone.id)).len(), 2);
        assert!(paired.handed(None).is_empty());
        assert!(paired.handed(Some(DeviceId::new())).is_empty());
        assert_eq!(
            paired.handed_doors(),
            ["devbox.example.ts.net", "m1pro.example.ts.net:8443"]
        );
        // Kept: an engine that starts again reads them.
        let again = Paired::open(state.path(), PersonId::new()).unwrap();
        assert_eq!(again.listed()[0].machines.len(), 2);
        // Handed anew, those it had go.
        paired.hand(phone.id, vec![devbox]).unwrap();
        assert_eq!(paired.handed_doors(), ["devbox.example.ts.net"]);
        // A door that is no plain https address goes into no policy.
        for door in [
            "http://devbox.example.ts.net",
            "https://devbox.example.ts.net/ws",
            "https://*.ts.net",
            "https://a b; script-src *",
            "https://devbox:0",
            "https://",
        ] {
            let refused = paired.hand(phone.id, vec![machine("devbox", door)]);
            assert!(refused.is_err(), "{door}");
        }
        // A device removed hands nothing on, and is handed nothing.
        paired.remove(phone.id).unwrap();
        assert!(paired.handed(Some(phone.id)).is_empty());
        assert!(paired.handed_doors().is_empty());
        assert!(paired.hand(phone.id, Vec::new()).is_err());
    }
}
