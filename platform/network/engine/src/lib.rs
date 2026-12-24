//! The network module (ADR 0164; ADR 0124, decisions 1, 5 and 6): this machine's
//! host key, and the devices it lets in at its door. A device is a
//! desktop's window, a browser, a phone or a CLI on another machine, known
//! by a key of its own whose private half never leaves it.
//!
//! Both are kept in the engine's state, readable only by its user: the
//! host key in `host.key`, made on first use, and the devices in the
//! network's log (ADR 0164, [`log`]), which this machine signs. A machine
//! that kept them in `devices.json` before writes its log from it once.
//! [`Paired`] holds them while the engine runs, and is the kernel's
//! devices port, which its door asks on every connection; the module's
//! methods list, add and remove a device, as only the Person does. A
//! device removed keeps its record, marked, so it alone is told `revoked`,
//! and its sessions end at once; paired again, it is another device. The
//! machine's log says it, `removed` with the device for its subject, and
//! so of a machine of the network, by whichever road it went ([`went`]),
//! so a part that keeps something for either lets go of it.
//!
//! A device this machine has not paired asks at the door, and waits there
//! (decision 6). The askings are kept in memory only, a few at a time,
//! each for five minutes: `network.asking` says them to every window that
//! is the Person here, each with the code its own screen shows, and
//! `network.allow` pairs one, `network.refuse` sends it away. An engine
//! that restarts forgets them: the device asks again.
//!
//! The Person lets a device in before it asks by an invitation (ADR 0152,
//! decision 3): `network.invite` makes a secret for one device and five
//! minutes, kept in memory only, and answers what it is told by;
//! `network.invitation` reads the secret by that, with a link to each
//! place this machine's door is served, while it waits to be used. The
//! command's receipt so keeps no secret. A device that asks with a proof of it
//! is paired with no one asked, and its record says so, `invited`.
//!
//! An invitation is for a device of whoever makes it, or, with a role,
//! which only an admin offers, for a Person new to this machine (ADR 0179,
//! decision 15). The network's log is the owner's own network: a device
//! of another member, and the device a new member comes in on, are kept
//! apart, in `members-devices.json`, and act as that member. The engine
//! makes a new member's ID, as no device proves one it names, and the
//! kernel takes them in as a member before the device hears it is paired
//! ([`devices::Came`]).
//!
//! Another of the Person's machines that brings a Task here is a guest
//! (ADR 0125, decision 4): `network.expect`, from a device that is the
//! Person here, lets its host key in at the door for one move into one
//! Project, for a day at most, and `network.leave`, which the guest itself
//! says as its move ended, lets go of it. The guests are kept in
//! `guests.json`, so a Task that works for hours still arrives after this
//! engine restarted. The Person reads them in `network.list` and removes
//! one as a device.
//!
//! A device says where a push reaches it while it is not looking
//! (`network.push_to`, [`push`]), and this machine pushes there
//! ([`Paired::push`]).

mod address;
mod bringing;
mod by_row;
pub mod carry;
mod dialled;
mod files;
mod front;
mod going;
mod guests;
mod handed;
mod holding;
mod joining;
mod keys;
mod listens;
pub use handed::{Hand, Machine, Reaching, Unhand};
pub mod host;
mod invited;
mod log;
pub mod meeting;
mod mine;
mod nearby;
mod pairing;
mod pipe;
mod printed;
mod push;
mod quiet;
mod reaches;
mod relayed;
mod road;
pub mod sealed;
mod served;
mod shown;
pub mod ssh;
mod trying;
mod vouched;
pub mod vouching;
mod waiting;
mod went;

pub use address::door_at;
use address::{door_host, door_name};
pub use bringing::{Bring, Was};
pub use dialled::{Dial, Dialled, DialledTeam, Seed, Signer, TeamAt, TeamDoor};
use files::{keep_json, read_or_none, read_or_set_aside, set_aside};
pub use going::{
    ComesAs, Coming, Gone, Hello, Ping, Pinged, Reach, Reached, Step, WAITS_FIRST, WAITS_MOST,
    Welcomed,
};
use handed::{Asks, reaching};
pub use holding::{DOOR_FIRST, DOOR_MOST, Held, Hold, PINGS_EVERY};
pub use invited::{Add, Claimed, Invitation, InvitationId, Inviting, LetIn, Link, NEEDS, Used};
use invited::{Owner, Persons, live, person};
pub use joining::{Unite, United, Uniting};
use keys::{host_key_fits, is_key, key_bytes, machine_named};
pub use log::{Entry, SaidLogin};
pub use mine::{Mine, RemovedOwn};
pub use nearby::{Near, door_line};
use pairing::actor;
pub use push::{Pushed, Subscription};
pub use quiet::{Carried, Carry, Quiet, Quieted, Quieting};
pub use road::Road;
pub use served::Serving;
pub use shown::{Shown, ShownDevice, ShownMachine};
pub use trying::{
    BuildThere, EngineThere, InstallAt, InstallEnded, Installing, OpenPort, PortHere, StopThere,
    StoppedThere, Tried, TrySsh,
};

use banda_kernel::access::{GuestFor, Role};
use banda_kernel::api::APP_ORIGIN;
use banda_kernel::devices::{self, Asked, Asking, Came, Device, Devices, NewMember};
use banda_kernel::methods::Nothing;
use banda_kernel::{
    Call, DeviceId, Kind, Module, ModuleProject, PersonId, ProjectId, Refusal, Right, Scope,
    Stream, now_ms, watching, watching_as,
};
use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use futures::FutureExt as _;
use futures::future::BoxFuture;
use ring::hmac;
use ring::rand::{SecureRandom, SystemRandom};
use ring::signature::{Ed25519KeyPair, KeyPair};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use tokio::sync::{broadcast, oneshot, watch};
use ts_rs::TS;

/// The host key's file in the engine's state: an Ed25519 key, as PKCS#8.
const HOST_KEY: &str = "host.key";

/// The devices' file in the engine's state, before the network's log:
/// read once, to write the log from it, then put aside as
/// `devices.moved`, so a log lost later brings back no device it removed;
/// one that does not read, as `devices.unread`.
const DEVICES: &str = "devices.json";

/// The machines each device was handed, in the engine's state.
const HANDED: &str = "handed.json";
/// What the machines handed say of their own roads (`handed::Said`).
const SAID: &str = "said.json";

/// The rows of `hosts.toml` brought by ssh (`bringing.rs`), in the
/// engine's state.
const BROUGHT: &str = "brought.json";

/// The guests' file in the engine's state.
const GUESTS: &str = "guests.json";

/// The file of the devices of members other than the owner, in the
/// engine's state: none of them is in the network's log.
const MEMBERS_DEVICES: &str = "members-devices.json";

/// What this Banda served on the tailnet, in the engine's state.
const SERVED: &str = "served-door.json";

/// How many moves this machine expects at once, each a guest: more are
/// refused, so the file stays small whatever asks.
const GUESTS_MOST: usize = 64;

/// How long a guest is expected at most, in ms: a day, for a Task that
/// works for hours before it moves.
const GUEST_FOR: i64 = 24 * 60 * 60 * 1000;

banda_kernel::facts! {
    /// What the network module writes, each about a device or a machine
    /// by the ID it is at this machine's door.
    pub enum Fact in "network/", version 1 {
        /// A device, or another machine of the network, is here no more:
        /// its subject is the ID it was at this machine's door.
        #[serde(rename = "removed")]
        Removed,
        /// A device is known here by another ID now, as a network joined
        /// or a machine that paired it apart has it: its subject is the ID
        /// it stood by until now, and `now` the one it stands by.
        #[serde(rename = "id_changed")]
        IdChanged { now: String },
        /// Another machine of the network and this one, after a try of
        /// either did not reach the other, are met again (#3170): its
        /// subject is the ID that machine is at this machine's door. What
        /// did not reach it meanwhile, as an Arc's wake, is caught up.
        #[serde(rename = "met")]
        Met,
    }
}

/// The most a device's name holds.
const NAME_MOST: usize = 64;

/// How long the origin a device pairs from is at most, in bytes: an
/// entry of the network's log holds it.
const ORIGIN_MOST: usize = 255;

/// How long after this machine joined a network the sessions of its
/// devices end, each to come in again as the device that network has it
/// as: the caller has its answer first.
const JOINED_ENDS_AFTER: std::time::Duration = std::time::Duration::from_secs(1);

/// How many devices may ask to be paired at once: more are told to try
/// again, so whoever reaches the door fills no memory.
const ASKING_MOST: usize = 8;

/// How long an asking waits for the Person's answer, in ms.
const ASKING_FOR: i64 = 5 * 60 * 1000;

/// How long a machine of the network stays at another's door as it comes
/// to share the log, in ms.
const MEETS_FOR: i64 = 60 * 1000;

/// How many invitations are open at once: as many as the relay takes
/// passes, and the door has room for them all.
const INVITED_MOST: usize = vouched::PASSES_MOST;
/// How many of them may be for members' own further devices: the rest is
/// left to the owner and to an admin who brings a Person.
const MEMBERS_MOST: usize = 6;
/// How many of those may be one member's, so another has room.
const MEMBER_MOST: usize = 4;

/// How long an invitation lets a device in, in ms: as long as an asking
/// waits.
const INVITED_FOR: i64 = ASKING_FOR;

/// The longest pairing takes at the door: an asking waits for its answer,
/// or an invitation lasts, whichever is longer.
pub(crate) const PAIRING_TAKES: std::time::Duration =
    std::time::Duration::from_millis(if ASKING_FOR > INVITED_FOR {
        ASKING_FOR
    } else {
        INVITED_FOR
    } as u64);

/// What kind of client a device is, for the Person who reads the list.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize, JsonSchema, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "network/")]
pub enum DeviceKind {
    /// Banda's window on a computer.
    Desktop,
    /// A tab of a browser.
    Browser,
    Phone,
    /// The `banda` CLI on another machine.
    Cli,
}

/// A device as this machine keeps it, and as `network.list` says it.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize, TS)]
#[ts(export, export_to = "network/")]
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
    /// them from here; none until a window hands them (`network.hand`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(optional, as = "Option<Vec<Machine>>")]
    pub machines: Vec<Machine>,
    /// The member it is a device of, and acts as, where that is not this
    /// machine's owner (ADR 0179, decision 15): it is kept apart from the
    /// network's log. None for a device of the owner's as kept;
    /// `network.list` names the owner there too (#2869).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub person: Option<PersonId>,
    /// A member's device's seal key (#3049); the owner's is in the log.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub seal: Option<String>,
}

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

/// A device that asks to be paired, as `network.asking` says it.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize, TS)]
#[ts(export, export_to = "network/")]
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
    answer: oneshot::Sender<Result<Came, Refusal>>,
}

struct Kept {
    /// The devices that ask now, which the door keeps waiting.
    waiting: Mutex<Vec<Waiting>>,
    /// The invitations made and not used yet.
    invitations: invited::Invitations,
    /// The devices of Persons new here whom the kernel has not said are
    /// members yet: no telling of the members lets go of them meanwhile.
    coming: Mutex<Vec<DeviceId>>,
    /// The same as the Person's windows hear them.
    asking: watch::Sender<Vec<Ask>>,
    host: Ed25519KeyPair,
    /// The host key's private seed, which the endpoint dialled by it is
    /// made of (ADR 0177, decision 1): it never leaves this crate. None
    /// for a key ring reads in a layout other than its own, which is kept
    /// as it is: the machine is then not dialled by its key.
    seed: Option<[u8; 32]>,
    /// The loopback port the door listens on, once the engine opened it.
    door: OnceLock<u16>,
    /// The relay machine.toml names, as `answer_at_key` follows it: an
    /// invitation carries it (ADR 0177, decision 5).
    relay: OnceLock<watch::Receiver<Option<String>>>,
    /// The doors of other machines the engine says hello at, which each
    /// go and the Quiet's carry take, once the engine lent them.
    hello: OnceLock<Arc<dyn going::Hello>>,
    /// What this machine starts an ssh of its own with, once the engine
    /// lent it ([`Paired::by_ssh`]).
    here: OnceLock<ssh::Here>,
    /// The rows of `hosts.toml` brought by ssh, as their file has them.
    brought: Mutex<Vec<bringing::Brought>>,
    brought_file: PathBuf,
    /// The rows of `hosts.toml` as last read ([`Paired::rows_read`]): none
    /// before this machine's ssh is lent, which says where the file is.
    rows: watch::Sender<Option<Vec<ssh::Listed>>>,
    /// The Installs on other machines, by the address each goes to, the last
    /// one at each (`network.install`).
    installs: Mutex<HashMap<String, trying::KeptInstall>>,
    /// The holds of devices at machines, one each, by the device's key
    /// and the machine's host key (`network.hold`).
    holds: Mutex<HashMap<going::At, holding::KeptHold>>,
    /// The endpoint by the host key while it is bound: it dials the
    /// network's other machines too ([`Paired::by_key`]).
    endpoint: watch::Sender<Option<iroh::Endpoint>>,
    /// The connection it keeps to each of them, which their pipes share.
    dialled: Mutex<HashMap<iroh::PublicKey, iroh::endpoint::Connection>>,
    /// The machines this one's window dials by their host keys, by its
    /// device's key.
    dialler: Arc<dialled::Dialler>,
    /// The others not met at their last try, and why (#2831).
    unmet: watch::Sender<Vec<meeting::Unmet>>,
    /// The others met again, by their host keys, as [`Fact::Met`] says them.
    met_again: broadcast::Sender<String>,
    /// The machines the network removed that are told so now, by their
    /// host keys: this machine dials them for that alone.
    telling: Mutex<BTreeSet<String>>,
    /// Who a session of a device of the network's log acts as: this
    /// machine's owner, whom its Projects name. The network names its
    /// Person by its first machine's.
    owner: PersonId,
    /// A Project that is none, made anew at each start: where a machine
    /// of the network is a guest as it comes to share the log, so it
    /// reaches nothing a Project holds.
    nowhere: ProjectId,
    /// The engine's state folder, where the log is kept.
    state: PathBuf,
    /// The network's log, as its file has it.
    log: Mutex<log::Log>,
    /// The public half of the recovery phrase last shown, and when the
    /// one it would follow was made, until the Person says they kept its
    /// words (`network.keep_phrase`).
    phrased: Mutex<Option<(String, Option<i64>)>>,
    /// Where what each device was handed is kept.
    handed_file: PathBuf,
    /// What the machines handed say of their own roads, as `said_file`
    /// keeps it (`handed::Said`).
    says: Mutex<handed::Says>,
    said_file: PathBuf,
    /// The devices as the log has them, with what each was handed: the
    /// door reads them on every connection, so a change is put here only
    /// once it is written.
    known: Mutex<Vec<PairedDevice>>,
    /// The machines this one expects, as their file has them.
    guests: Mutex<Vec<Guest>>,
    guests_file: PathBuf,
    /// The devices of members other than the owner, as their file has
    /// them, removed ones too.
    members_devices: Mutex<Vec<PairedDevice>>,
    members_devices_file: PathBuf,
    /// Whom the machine knows, as the door last said: what a device's
    /// network is held against (#2771).
    persons: Mutex<Persons>,
    /// Their recovery phrases, kept apart too.
    apart: sealed::Apart,
    /// Held by one change at a time, across its write.
    changing: Mutex<()>,
    removals: watch::Sender<u64>,
    /// Counts the changes kept, for who hears what a device was handed.
    kept: watch::Sender<u64>,
    /// Where a push reaches each device, and the key that signs it.
    pushes: push::Pushes,
    /// The devices that say their Person looks at Banda there now, each
    /// with that Person, one for each window that says so.
    front: watch::Sender<Vec<(PersonId, DeviceId)>>,
    /// How the door on the tailnet stands ([`served::keep`]).
    serving: watch::Sender<served::Serving>,
    /// What this Banda served on the tailnet, as `served::keep` keeps it.
    served_file: PathBuf,
    /// Where the door is served beyond loopback, as Tailscale last said;
    /// none before it answered.
    doors: Mutex<Option<Vec<String>>>,
    /// The machines that sign for the network, as the log has them: said
    /// anew only as they change.
    members: watch::Sender<Vec<Member>>,
    /// The logins this machine says, as its Harnesses last told; none
    /// before they did.
    logins: Mutex<Option<Vec<SaidLogin>>>,
    /// The logins each machine of the network says, as the log has them:
    /// said anew only as they change.
    held: watch::Sender<Vec<MachineLogins>>,
    quiet: quiet::Held,
    /// Every ID the network's Person goes by, as its log says them
    /// ([`log::Read`]'s `owners`): the kernel's other names of this machine's
    /// owner (ADR 0179, decision 8), said anew as they change.
    owners: watch::Sender<Vec<PersonId>>,
}

/// This machine's host key and the devices it paired, as the engine holds
/// them while it runs: the kernel's devices port, and what the module's
/// methods change.
#[derive(Clone)]
pub struct Paired(Arc<Kept>);

impl Paired {
    /// Reads the host key and the devices from `state`, the engine's state
    /// folder, and makes the key on first use. Where no network began
    /// here, one begins, as `owner` is, with the devices `devices.json`
    /// kept.
    pub fn open(state: &Path, owner: PersonId) -> std::io::Result<Paired> {
        let (host, seed) = host::key(&state.join(HOST_KEY))?;
        let host_key = URL_SAFE_NO_PAD.encode(host.public_key());
        let log = match log::Log::open(state, &host_key)? {
            Some(mut log) => {
                // A start that stopped as it wrote the log left it.
                set_aside(&state.join(DEVICES), "moved")?;
                // One that joined before a machine said it (#5215).
                if log.say_owner(&host, now_ms(), owner)
                    && let Err(why) = log.keep()
                {
                    tracing::warn!(%why, "its owner's ID is not in this machine's log");
                }
                log
            }
            None => begun(state, &host, &host_key, owner)?,
        };
        // What was handed that does not read is handed again.
        let handed_file = state.join(HANDED);
        let handed = handed::read(&handed_file);
        let machines = |id| Some(&handed.iter().find(|(one, _)| *one == id)?.1);
        let known = read_through(log.read(), &host_key, machines);
        // A stop as the log was written left them under the ids before.
        let pushes = push::Pushes::open(state)?;
        pushes.follow(log.read().renamed(&host_key));
        let members = members_of(log.read(), &host_key);
        let held = held_of(log.read(), &host_key, None);
        // Guests that do not read are let go of: each is asked for again.
        let guests_file = state.join(GUESTS);
        let guests = read_or_none(&guests_file);
        let members_devices_file = state.join(MEMBERS_DEVICES);
        let members_devices = invited::read_apart(&members_devices_file)?;
        Ok(Paired(Arc::new(Kept {
            waiting: Mutex::new(Vec::new()),
            invitations: invited::Invitations::default(),
            coming: Mutex::new(Vec::new()),
            asking: watch::channel(Vec::new()).0,
            host,
            seed,
            door: OnceLock::new(),
            relay: OnceLock::new(),
            hello: OnceLock::new(),
            here: OnceLock::new(),
            brought: Mutex::new(bringing::read(&state.join(BROUGHT))),
            brought_file: state.join(BROUGHT),
            rows: watch::channel(None).0,
            installs: Mutex::default(),
            holds: Mutex::default(),
            endpoint: watch::channel(None).0,
            dialled: Mutex::default(),
            dialler: Arc::default(),
            unmet: watch::channel(Vec::new()).0,
            met_again: broadcast::channel(16).0,
            telling: Mutex::default(),
            owner,
            nowhere: ProjectId::new(),
            state: state.to_owned(),
            quiet: quiet::Held::new(log.read(), owner, state),
            owners: watch::channel(log.read().owners.clone()).0,
            log: Mutex::new(log),
            phrased: Mutex::default(),
            handed_file,
            says: Mutex::new(read_or_none(&state.join(SAID))),
            said_file: state.join(SAID),
            known: Mutex::new(known),
            guests: Mutex::new(guests),
            guests_file,
            members_devices: Mutex::new(members_devices),
            members_devices_file,
            persons: Mutex::default(),
            apart: sealed::Apart::open(state)?,
            changing: Mutex::new(()),
            removals: watch::channel(0).0,
            kept: watch::channel(0).0,
            pushes,
            front: watch::channel(Vec::new()).0,
            serving: watch::channel(served::Serving::default()).0,
            served_file: state.join(SERVED),
            doors: Mutex::new(None),
            members: watch::channel(members).0,
            logins: Mutex::new(None),
            held: watch::channel(held).0,
        })))
    }

    /// Keeps the door served on the tailnet, on `https`, as `wanted` says
    /// (ADR 0152, decision 4): `network.serving` says how it stands. Once
    /// the door listens ([`Paired::at_door`]); before, it does nothing.
    /// After [`Paired::answer_at_key`], so the doors it says carry the
    /// relay.
    pub fn serve_door(&self, wanted: watch::Receiver<bool>, https: u16) {
        let Some(door) = self.0.door.get().copied() else {
            return;
        };
        let (file, told) = (self.0.served_file.clone(), self.0.serving.clone());
        // Heard from before the serving starts, so its first word is not
        // missed.
        let serving = told.subscribe();
        tokio::spawn(served::keep(door, file, wanted, https, told));
        tokio::spawn(self.clone().say_where(door, serving));
    }

    /// Takes the hello the engine lends at other machines' doors, which
    /// each go goes by, and carries the Person's Quiet by it to the team
    /// machines, for the engine's run.
    pub fn goes_by(&self, doors: Arc<dyn going::Hello>) {
        if self.0.hello.set(doors.clone()).is_ok() {
            carry::keep(self.clone(), doors);
        }
    }

    /// Keeps this machine dialled by its host key at the relay `relay`
    /// names, and hands the door each stream a device opens there
    /// (ADR 0177, decisions 1 to 3): an endpoint is bound while `relay`
    /// names one, closed as it names none, and bound again as it changes.
    /// Says where the endpoint listens on this machine's own addresses,
    /// none while there is no endpoint.
    pub fn answer_at_key(
        &self,
        relay: watch::Receiver<Option<String>>,
        pipes: relayed::ToDoor,
    ) -> watch::Receiver<Vec<std::net::SocketAddr>> {
        let (bound, listens) = watch::channel(Vec::new());
        match self.0.seed {
            Some(seed) => {
                // Said only where the door is served there.
                let _ = self.0.relay.set(relay.clone());
                drop(tokio::spawn(relayed::keep(
                    seed,
                    relay,
                    relayed::Door {
                        pipes,
                        paired: self.clone(),
                        bounds: relayed::Bounds::DOOR,
                    },
                    bound,
                )))
            }
            None => tracing::warn!(
                "the host key is in a layout whose seed Banda does not read: the door is not served by it"
            ),
        }
        listens
    }

    /// Keeps the network's log saying where this machine's door, on
    /// loopback `door`, is served (ADR 0164, decision 8): asked of
    /// Tailscale once the door's serving has settled for this run
    /// ([`served::keep`]), as it settles again, and in a while, as a door
    /// may be served or taken down by hand; and said again where the log
    /// says otherwise, as after this machine joined a network. What
    /// Tailscale does not answer changes nothing said.
    async fn say_where(self, door: u16, mut serving: watch::Receiver<served::Serving>) {
        let mut members = self.0.members.subscribe();
        // The relay machine.toml names, which `answer_at_key` follows
        // already: said again as it changes.
        let mut relay = self.0.relay.get().cloned();
        // Before the serving's first word, the door may go to the last
        // run's port still.
        let mut asks = false;
        loop {
            let settled = !serving.borrow_and_update().pending;
            if asks && settled {
                if let Some(doors) = served::doors_known(door).await {
                    self.served_at(doors);
                }
                asks = false;
            }
            members.borrow_and_update();
            let saying = self.clone();
            if let Err(refusal) = written(move || saying.say_doors()).await {
                tracing::warn!(why = %refusal.message, "this machine's doors are not in its log");
            }
            tokio::select! {
                changed = serving.changed() => match changed {
                    Ok(()) => asks = true,
                    Err(_) => return,
                },
                changed = members.changed() => if changed.is_err() { return },
                changed = async {
                    match relay.as_mut() {
                        Some(relay) => relay.changed().await,
                        None => std::future::pending().await,
                    }
                } => if changed.is_err() { relay = None },
                () = tokio::time::sleep(served::SERVE_AGAIN) => asks = true,
            }
        }
    }

    /// Notes where this machine's door is served now, for
    /// [`Paired::say_doors`] to say.
    fn served_at(&self, mut doors: Vec<String>) {
        doors.sort();
        *self.0.doors.lock().unwrap() = Some(log::doors_said(doors));
    }

    /// Says this machine's doors and its relay in the network's log, where
    /// the log says others, or none yet: before Tailscale said where its
    /// doors are, the doors it said before stand.
    fn say_doors(&self) -> Result<(), Refusal> {
        let (doors, relay) = (self.0.doors.lock().unwrap().clone(), self.relay());
        self.say_own("doors", |own| {
            let doors = doors.unwrap_or_else(|| own.doors.clone());
            (own.doors != doors || own.relay != relay).then_some(log::Does::Doors { doors, relay })
        })
    }

    /// Writes what `says` makes of this machine's entry in the network's
    /// log, where it differs, and while the log has room for what a
    /// machine writes by itself: the Person's gestures keep its other
    /// half, and a machine whose `what` changes over and over fills none
    /// of it.
    fn say_own(
        &self,
        what: &str,
        says: impl FnOnce(&log::Host) -> Option<log::Does>,
    ) -> Result<(), Refusal> {
        let _changing = self.0.changing.lock().unwrap();
        let host_key = self.host_key_text();
        let does = {
            let log = self.0.log.lock().unwrap();
            // What this machine holds is said here at once, written or not.
            self.tell_held(&log, &host_key);
            let does = (log.read().signing())
                .find(|one| one.key == host_key)
                .and_then(says);
            let room = log.has_room();
            if does.is_some() && !room {
                tracing::warn!(
                    "the network's log is half full: this machine's {what} are said no more"
                );
            }
            does.filter(|_| room)
        };
        match does {
            Some(does) => self.record(Owner::machine(), None, does),
            None => Ok(()),
        }
    }

    /// Says the logins this machine's Harnesses hold now in the network's
    /// log (ADR 0174), where the log says others, or none yet: kept, it is
    /// said again in a network this machine joins.
    pub fn say_logins(&self, logins: Vec<SaidLogin>) -> Result<(), Refusal> {
        let logins = log::logins_said(logins);
        *self.0.logins.lock().unwrap() = Some(logins.clone());
        // Only who is signed in and what each is called is written again:
        // new letters or a colour wait for the next, and fill no room.
        let news = log::news(&logins);
        self.say_own("logins", |own| {
            (log::news(&own.logins) != news).then(|| log::Does::Logins {
                logins: logins.clone(),
            })
        })
    }

    /// The logins each machine of the network says, this one's too, as
    /// the log has them now and as they change (ADR 0174).
    pub fn logins(&self) -> watch::Receiver<Vec<MachineLogins>> {
        self.0.held.subscribe()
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

    /// The relay machine.toml names now, as its origin: an invitation
    /// is a link at it, with no path.
    pub(crate) fn relay(&self) -> Option<String> {
        (self.0.relay.get()?.borrow().as_deref()).and_then(log::relay_said)
    }

    /// The network's devices paired now, the oldest first: the owner's.
    /// A member's device is none of them ([`Paired::listed_apart`]).
    fn listed(&self) -> Vec<PairedDevice> {
        live(&self.0.known.lock().unwrap())
    }

    /// [`Paired::listed`], each named by its Person, the owner's too
    /// (#2869).
    fn named(&self) -> Vec<PairedDevice> {
        let named = |device: PairedDevice| PairedDevice {
            person: device.person.or(Some(self.0.owner)),
            ..device
        };
        self.listed().into_iter().map(named).collect()
    }

    /// Counts up as a device is paired, handed machines or removed, and
    /// as one says where its pushes go.
    pub fn changes(&self) -> watch::Receiver<u64> {
        self.0.kept.subscribe()
    }

    /// Writes an entry `does` in the network's log, by `by`'s gesture,
    /// and only then has the door read the devices so: a change that was
    /// not kept is not made.
    fn record(&self, _: Owner, by: Option<DeviceId>, does: log::Does) -> Result<(), Refusal> {
        let mut log = self.0.log.lock().unwrap();
        let removal = matches!(does, log::Does::Remove { .. }).then(|| actor(by));
        log.write(&self.0.host, now_ms(), by, does)
            .map_err(internal)?;
        self.settled(&mut log, removal.as_deref())
    }

    /// Has the door read the devices as `log`, changed, has them, and ends
    /// the sessions of those it let go of ([`Paired::settle`]).
    fn settled(&self, log: &mut log::Log, removed_by: Option<&str>) -> Result<(), Refusal> {
        if self.settle(log, removed_by)? {
            self.ended();
        }
        Ok(())
    }

    /// Has the door read the devices as `log`, changed, has them; whether
    /// it let go of any, whose sessions are to end.
    fn settle(&self, log: &mut log::Log, removed_by: Option<&str>) -> Result<bool, Refusal> {
        let host_key = self.host_key_text();
        let mut known = self.0.known.lock().unwrap();
        let had = |id| {
            (known.iter())
                .find(|one| one.id == id && one.removed_at.is_none())
                .map(|one| &one.machines)
        };
        let read = read_through(log.read(), &host_key, had);
        let live = |all: &[PairedDevice], id: DeviceId| {
            (all.iter()).any(|one| one.id == id && one.removed_at.is_none())
        };
        let lost: Vec<DeviceId> = (known.iter())
            .filter(|one| one.removed_at.is_none() && !live(&read, one.id))
            // A local removal may be a machine's. Its own windows go
            // with it. A change of IDs as two logs meet is no removal.
            .inspect(|one| {
                if let Some(by) = removed_by {
                    one.report("device removed", by);
                }
            })
            .map(|one| one.id)
            .collect();
        // Before who pushes reads the new ids.
        self.0.pushes.follow(log.read().renamed(&host_key));
        let passed = !handed::rows(&known).eq(handed::rows(&read));
        let passed = passed.then(|| read.clone());
        *known = read;
        drop(known);
        // The file says what is handed now, by the ids there are now: the
        // log of another network says none of those before. One not written
        // is found by the ids this log says, and written with the next.
        if let Some(Err(error)) = passed.map(|now| self.write_handed(&now)) {
            tracing::warn!(%error, "what the devices are handed now was not kept");
        }
        // What it invited, and the invitation it came by, go on under its
        // id now (#3712); what a device that went leaves is let go of.
        self.follow_invitations(log.read().renamed(&host_key));
        // By each id it had too: a session begun before the logs met may
        // have made an invitation by one since.
        let ids = |id: DeviceId| {
            let member = (log.read().devices.iter()).find(|one| one.device.id == id);
            member.map_or(vec![id], |one| one.ids().collect())
        };
        for device in lost.iter().flat_map(|id| ids(*id)) {
            self.let_go(device);
        }
        let expected = self.expects_no_removed(log.read());
        // The members first: who hears the count reads them too
        // (`network.machines`).
        let members = members_of(log.read(), &host_key);
        tell_changed(&self.0.members, members);
        tell_changed(&self.0.owners, log.read().owners.clone());
        self.tell_held(log, &host_key);
        self.0.kept.send_modify(|kept| *kept += 1);
        Ok(!lost.is_empty() || expected)
    }

    /// Says anew the logins each machine holds, as `log` has them and this
    /// one's as its Harnesses last told, and the Person's Quiet, if changed.
    fn tell_held(&self, log: &log::Log, host_key: &str) {
        let here = self.0.logins.lock().unwrap();
        tell_changed(&self.0.held, held_of(log.read(), host_key, here.as_deref()));
        self.0.quiet.tell(log.read());
    }

    /// Ends the sessions of the devices that are this machine's no more.
    fn ended(&self) {
        self.0.removals.send_modify(|removed| *removed += 1);
    }

    /// The machines that sign for the network, the first first.
    fn machines(&self) -> Vec<Member> {
        self.0.members.borrow().clone()
    }

    /// The other machine of the network that is the device `id` at this
    /// machine's door ([`DeviceId::of_machine`]), by its host key; none for
    /// any other device, and for a machine the network removed.
    fn meets(&self, id: DeviceId) -> Option<String> {
        (self.0.members.borrow().iter())
            .find(|one| !one.here && DeviceId::of_machine(&one.host_key) == id)
            .map(|one| one.host_key.clone())
    }

    /// The machines that sign for the network, now and as they change:
    /// who keeps the log shared with them hears it ([`Paired::take`]).
    fn members(&self) -> watch::Receiver<Vec<Member>> {
        self.0.members.subscribe()
    }

    /// The network's log, as this machine has it.
    fn entries(&self) -> Vec<Entry> {
        self.0.log.lock().unwrap().entries().to_vec()
    }

    /// Removes the machine of `host_key` from the network, by `by`'s
    /// gesture: it signs for it no more, and its key is admitted no more.
    /// Another machine of the network removes it, never itself: what it
    /// wrote as it left, no other would have.
    fn remove_machine(
        &self,
        owner: Owner,
        host_key: &str,
        by: Option<DeviceId>,
    ) -> Result<(), Refusal> {
        if host_key == self.host_key_text() {
            return Err(Refusal::conflict(
                "A machine does not remove itself from its network: remove it on another \
                 machine of the network.",
            ));
        }
        let _changing = self.0.changing.lock().unwrap();
        if !self.0.log.lock().unwrap().read().signs(host_key) {
            return Err(Refusal::not_found("The network has no such machine."));
        }
        let key = host_key.to_owned();
        self.record(owner, by, log::Does::Remove { key })
    }
}

/// The machines that sign for the network `read` is, the first first, as
/// this machine of `host_key` says them.
fn members_of(read: &log::Read, host_key: &str) -> Vec<Member> {
    (read.signing()).map(|one| member(one, host_key)).collect()
}

/// The machine `one` of the log, as this machine of `host_key` says it.
fn member(one: &log::Host, host_key: &str) -> Member {
    Member {
        here: one.key == host_key,
        host_key: one.key.clone(),
        name: one.name.clone(),
        added_at: one.added_at,
        doors: one.doors.clone(),
        relay: one.relay.clone(),
    }
}

/// The logins each machine that signs for the network `read` is says,
/// as this machine of `host_key` reads them: its own as `here` has them,
/// where its Harnesses told, else as the log does.
fn held_of(read: &log::Read, host_key: &str, here: Option<&[SaidLogin]>) -> Vec<MachineLogins> {
    (read.signing())
        .map(|one| {
            let mine = one.key == host_key;
            MachineLogins {
                here: mine,
                machine: machine_name(one.name.clone(), &one.doors)
                    .unwrap_or_else(|| "another machine".to_owned()),
                logins: here.filter(|_| mine).unwrap_or(&one.logins).to_vec(),
            }
        })
        .collect()
}

/// Has `sender` say `now`, where it said otherwise.
fn tell_changed<T: PartialEq>(sender: &watch::Sender<T>, now: T) {
    sender.send_if_modified(|said| {
        let changed = *said != now;
        if changed {
            *said = now;
        }
        changed
    });
}

/// The name and the origin of the device `add` describes, as it is
/// paired: or why it is none.
fn fitting(add: &Add) -> Result<(String, Option<String>), Refusal> {
    let name = add.name.trim();
    if name.is_empty() || name.chars().count() > NAME_MOST {
        return Err(Refusal::invalid(format!(
            "A device's name has 1 to {NAME_MOST} characters."
        )));
    }
    if !is_key(&add.key) {
        return Err(Refusal::invalid(
            "A device's key is an Ed25519 public key: 32 bytes, as base64url.",
        ));
    }
    // Banda's window pairs from its own origin, whoever says it.
    let origin = match add.here {
        true => Some(APP_ORIGIN.to_owned()),
        false => add.origin.clone(),
    };
    if origin.as_ref().is_some_and(|one| one.len() > ORIGIN_MOST) {
        return Err(Refusal::invalid(format!(
            "A device's origin has {ORIGIN_MOST} bytes at most."
        )));
    }
    Ok((name.to_owned(), origin))
}

/// A machine's name: its own, else its first door's, as the network's
/// first machine was admitted by none.
fn machine_name(name: Option<String>, doors: &[String]) -> Option<String> {
    name.or_else(|| door_name(doors.first()?))
}

/// Whether `machine` is one the network `read` is removed: it is handed
/// to no device any more.
fn gone(read: &log::Read, machine: &Machine) -> bool {
    read.removed_machine(&machine.host_key)
}

/// The devices `read` has, as this machine of `host_key` says them, each
/// paired now with the machines `machines` says it was handed: but one
/// the network removed, which is handed to none any more.
fn read_through<'a>(
    read: &log::Read,
    host_key: &str,
    machines: impl Fn(DeviceId) -> Option<&'a Vec<Machine>>,
) -> Vec<PairedDevice> {
    let handed = handed::for_log(read, host_key, machines);
    (read.devices.iter())
        .map(|one| {
            let device = &one.device;
            let removed_at = one.removed_for(host_key);
            PairedDevice {
                id: device.id,
                name: device.name.clone(),
                kind: device.kind,
                key: device.key.clone(),
                origin: device.origin.clone(),
                here: device.window_of.as_deref() == Some(host_key),
                added_at: one.added_at,
                added_by: one.added_by,
                invited: device.invited,
                removed_at,
                machines: match removed_at {
                    None => handed(one),
                    Some(_) => Vec::new(),
                },
                person: None,
                seal: None,
            }
        })
        .collect()
}

/// The device `one`, as an entry that adds it as `id` says it, on this
/// machine of `host_key`: what [`read_through`] reads back.
fn joined(one: &PairedDevice, id: DeviceId, host_key: &str) -> log::Joined {
    log::Joined {
        id,
        key: one.key.clone(),
        name: one.name.clone(),
        kind: one.kind,
        origin: one.origin.clone(),
        window_of: one.here.then(|| host_key.to_owned()),
        invited: one.invited,
    }
}

/// A network that begins here, as `owner` is, with the devices
/// `devices.json` kept, and what each was handed. The log is kept last,
/// so a start that stopped on the way begins it again.
fn begun(
    state: &Path,
    host: &Ed25519KeyPair,
    host_key: &str,
    owner: PersonId,
) -> std::io::Result<log::Log> {
    let file = state.join(DEVICES);
    let devices: Vec<PairedDevice> = match std::fs::read(&file) {
        Ok(bytes) => match serde_json::from_slice(&bytes) {
            Ok(devices) => devices,
            Err(error) => {
                tracing::warn!(%error, "the devices file does not read: it is put aside");
                set_aside(&file, "unread")?;
                Vec::new()
            }
        },
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Vec::new(),
        Err(error) => return Err(error),
    };
    let mut log = log::Log::begin(state, host, owner, now_ms());
    let mut handed = Vec::new();
    for one in &devices {
        let device = joined(one, one.id, host_key);
        // One too long for an entry, as by its origin, pairs again.
        if (log.append(host, one.added_at, one.added_by, log::Does::Add { device })).is_err() {
            tracing::warn!(name = %one.name, "a device is too long for the log: it pairs again");
            continue;
        }
        match one.removed_at {
            Some(at) => {
                let key = one.key.clone();
                let _ = log.append(host, at, None, log::Does::Remove { key });
            }
            None if !one.machines.is_empty() => handed.push((one.id, &one.machines)),
            None => {}
        }
    }
    if !handed.is_empty() {
        handed::keep(&state.join(HANDED), handed)?;
    }
    log.keep()?;
    set_aside(&file, "moved")?;
    Ok(log)
}

fn internal(error: impl std::fmt::Display) -> Refusal {
    tracing::error!(%error, "the devices were not kept");
    Refusal::internal()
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
        // A machine of the network, come to share its log (ADR 0164,
        // decision 6): a guest in no Project, for a moment.
        if let Some(host_key) = self.meets(id) {
            return Some(Device {
                key: key_bytes(&host_key)?,
                person: self.0.owner,
                origin: None,
                removed: false,
                guest: Some(devices::Guest {
                    project: self.0.nowhere,
                    until: now_ms() + MEETS_FOR,
                    of: GuestFor::Network,
                }),
            });
        }
        // A guest past its time stays known, so it is told why it gets
        // no session, until the next change lets go of it.
        // One a removal let go of is none, whatever its file says: the
        // guests are read before the log, which a settle holds first.
        let guest = (self.0.guests.lock().unwrap().iter())
            .find(|one| one.id == id)
            .cloned();
        if let Some(guest) = guest.filter(|one| !self.removed_machine(&one.key)) {
            return Some(Device {
                key: key_bytes(&guest.key)?,
                person: guest.person.unwrap_or(self.0.owner),
                origin: None,
                removed: false,
                guest: Some(devices::Guest {
                    project: guest.project,
                    until: guest.until,
                    of: if guest.moves {
                        GuestFor::Project
                    } else {
                        GuestFor::Module
                    },
                }),
            });
        }
        // The network's devices are the owner's; a member's acts as them.
        let one = self.find(|one| one.id == id)?;
        Some(Device {
            key: key_bytes(&one.key)?,
            person: one.person.unwrap_or(self.0.owner),
            origin: one.origin,
            removed: one.removed_at.is_some(),
            guest: None,
        })
    }

    fn stands_for(&self, id: DeviceId) -> DeviceId {
        let log = self.0.log.lock().unwrap();
        (log.read().now_of(&self.host_key_text(), id)).unwrap_or(id)
    }

    fn removals(&self) -> watch::Receiver<u64> {
        self.0.removals.subscribe()
    }

    fn refused_revoked(&self, id: DeviceId, key: &[u8; 32]) {
        let key = URL_SAFE_NO_PAD.encode(key);
        let removed = |one: &PairedDevice| one.removed_at.is_some() && one.key == key;
        // A window paired again at home can have a new ID at this
        // door. Its proved key names our last record of that device.
        let device = self.find(|one| one.id == id && removed(one)).or_else(|| {
            let known = self.0.known.lock().unwrap();
            known
                .iter()
                .filter(|one| removed(one))
                .max_by_key(|one| one.removed_at)
                .cloned()
        });
        if let Some(device) = device {
            device.report(format_args!("device refused as revoked hello={id}"), "door");
        }
    }

    fn removed_keys(&self) -> Vec<[u8; 32]> {
        let known = self.0.known.lock().unwrap();
        // A key paired again, as the window its own main paired anew, is
        // no removed key here: its other IDs are strangers.
        let live = |key: &str| {
            known
                .iter()
                .any(|one| one.removed_at.is_none() && one.key == key)
        };
        let mut removed: Vec<&PairedDevice> = (known.iter())
            .filter(|one| one.removed_at.is_some() && !live(&one.key))
            .collect();
        removed.sort_by_key(|one| std::cmp::Reverse(one.removed_at));
        let mut keys: Vec<[u8; 32]> = Vec::new();
        for key in removed.iter().filter_map(|one| key_bytes(&one.key)) {
            if !keys.contains(&key) && keys.len() < devices::REMOVED_TRIED {
                keys.push(key);
            }
        }
        keys
    }

    fn ask(&self, asking: Asking) -> Result<Asked, Refusal> {
        self.tidy();
        let invalid = || Refusal::invalid("A device is a desktop, a browser, a phone or a cli.");
        let kind = serde_json::from_value(Value::String(asking.kind)).map_err(|_| invalid())?;
        let key = URL_SAFE_NO_PAD.encode(asking.key);
        let now = now_ms();
        let until = now + ASKING_FOR;
        let (answer, heard) = oneshot::channel();
        // A device of the network is let in by the log (ADR 0164,
        // decision 7): it proved its key, and is told who it is here.
        if let Some(device) = self.paired_as(&key, Some(&asking.origin)) {
            // It needs no invitation, yet one it holds is used by it: the
            // window that made it hears who came, and no other device
            // comes in by it.
            if let Some(proof) = &asking.invited
                && self.invited(proof, &asking.nonce, &key).is_ok()
            {
                self.came(&key, device);
            }
            let _ = answer.send(Ok(device.into()));
            return Ok(Asked {
                until,
                answer: heard,
                network: None,
            });
        }
        // The Person allowed it as they made the invitation (invited.rs).
        if let Some(proof) = &asking.invited {
            let add = Add {
                key,
                name: asking.name,
                kind,
                origin: asking.origin,
                here: false,
                // The Person's invitation lets it in, removed before or not.
                again: true,
            };
            let network = self.ask_invited(proof, &asking.nonce, add, answer)?;
            return Ok(Asked {
                until,
                answer: heard,
                network,
            });
        }
        let ask = Ask {
            code: asking.code,
            name: asking.name,
            kind,
            origin: asking.origin,
            asked_at: now,
            until,
        };
        self.waits(Waiting { ask, key, answer })?;
        Ok(Asked {
            until,
            answer: heard,
            network: None,
        })
    }

    fn left(&self, _code: &str) {
        // Its answer is let go of: it goes with the rest that went.
        self.tidy();
    }

    fn reaches(&self, device: DeviceId) -> BoxFuture<'static, ()> {
        let paired = self.clone();
        Box::pin(async move { paired.relay_knows(device).await })
    }

    fn unpaired(&self, device: DeviceId) {
        self.not_taken_in(device);
        Paired::unpaired(self, device);
    }

    fn members(
        &self,
        members: &BTreeMap<PersonId, PersonId>,
        roots: &BTreeMap<PersonId, Option<String>>,
    ) {
        *self.0.persons.lock().unwrap() = Persons {
            members: members.clone(),
            roots: roots.clone(),
        };
        let members = &members.keys().copied().collect();
        if let Err(refusal) = self.members_now(members) {
            tracing::warn!(
                ?refusal,
                "the devices of those no more members were not let go of"
            );
        }
        if let Err(refusal) = self.0.quiet.members_now(members) {
            tracing::warn!(
                ?refusal,
                "the Quiet of those no more members was not let go of"
            );
        }
        if let Err(refusal) = self.0.apart.members_now(members) {
            tracing::warn!(
                ?refusal,
                "the phrases of those no more members were not let go of"
            );
        }
    }

    fn whose_network(&self) -> watch::Receiver<Vec<PersonId>> {
        self.0.owners.subscribe()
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

/// The network module.
pub struct NetworkModule {
    paired: Paired,
    /// The tailnet's HTTPS port this Banda's doors are served on, its
    /// channel's (`served_port`), where it looks for those near.
    https: u16,
}

impl NetworkModule {
    pub fn new(paired: Paired, https: u16) -> Self {
        Self { paired, https }
    }
}

banda_kernel::methods! {
    NetworkModule(Call) as "NetworkMethods" in "network/" facts Fact {
        /// This machine's host key, and the devices it lets in at its
        /// door, the oldest first.
        call list(Nothing) -> Listed, Administer, read;
        /// Pairs a device by its public key, so it comes in at this
        /// machine's door as the Person. One whose key is paired already
        /// is answered as it is.
        command add(Add) -> PairedDevice, Administer;
        /// Removes a device: its sessions end at once, and it opens none
        /// until it is paired again. Said in the machine's log, `removed`.
        /// The device whose session asks is refused (#4169).
        command remove(Remove) -> (), Administer;
        /// The network's log as this machine has it (ADR 0164): the
        /// signed entries that say which machines and devices are the
        /// Person's. Hand it to another machine of the network with
        /// `network.take`.
        call log(Nothing) -> Vec<Entry>, Administer, read;
        /// This network's log and this machine's word that the device that
        /// asks is of it now, for that device to come in by at the door of
        /// another Person's machine, on one connection (#2771).
        call vouch(vouching::Vouch) -> vouching::Vouched, Administer, read;
        /// Admits another of the Person's machines to this machine's
        /// network, by its host key: it signs for the network from here
        /// on, and a device of the network is let in at its door. Answers
        /// the log: hand it to that machine with `network.join`.
        command admit(Admit) -> Vec<Entry>, Administer;
        /// Joins the network whose log this is, which admitted this
        /// machine (`network.admit` there): this machine keeps that log
        /// from here on and adds the devices it had to it. Answers the
        /// log it has then, for the network's other machines to take, and
        /// the device that asks as the network knows it: the sessions of
        /// this machine's devices end a moment later, and each comes in
        /// again as that device. A machine in a network with other
        /// machines joins no second one.
        command join(Entries) -> Joining, Administer;
        /// Takes in the entries of the network's log this machine lacks,
        /// and answers the log it has then: handed back to where the
        /// entries came from, both have the same. A removal it learns of
        /// holds here at once.
        command take(Entries) -> Vec<Entry>, Administer;
        /// Makes this machine and the machine of `host_key` one network,
        /// at that machine as the calling device, on the session its hold
        /// keeps there (`network.hold`), or as this machine's window there
        /// for a program on it, as the CLI: the one alone in its network
        /// joins the other's, as `admit`, `join` and `take` do, here and
        /// there. Each run starts from both logs, so one cut short is
        /// ended by asking again: `at` says the step that machine gave
        /// no answer to in time. Two machines each in a network with
        /// others are refused.
        command unite(Unite) -> United, Administer;
        /// Said by another machine of this machine's network, come to
        /// its door by its host key (ADR 0164, decision 6): takes in the
        /// entries of the log this machine lacks, as `take` does, and
        /// answers the log it has then, for that machine to take. Only a
        /// machine that signs for the network says it: a device, and a
        /// machine expected for a move, are refused. A `call`, though it
        /// writes: said over and over, it keeps no receipt of each log
        /// it answered, and said twice it changes nothing more.
        call meet(meeting::Meeting) -> Vec<Entry>, Administer, guest;
        /// Dials another machine by its host key, through a relay (ADR
        /// 0177, decision 4), for this machine's window, which speaks no
        /// iroh: answers a port of this machine's loopback that carries
        /// each connection made there to that machine's door, the same
        /// port for the rest of this engine's run. It dials by the device
        /// key whose seed it is handed, never this machine's host key:
        /// main hands it with each dial, and the engine holds it in
        /// memory alone, never written or logged. Only a program on the
        /// machine dials, as main's own client does (`here`). A `call`: it
        /// answers the run's live state, which a receipt would replay
        /// stale. An admin's, with the network's methods (ADR 0179,
        /// decision 14). With `team`, the machine is a team's where the
        /// window is that device: this engine carries the Person's Quiet
        /// there (#2867). With no relay it is the device's go (#3045), by
        /// the roads its record gives, door first, and keeps where it
        /// stands there (`reach`): a machine that refused it, or one away
        /// and waiting, is dialled again only as the Person asks (`retry`).
        call dial(Dial) -> Dialled, Administer, here;
        /// Goes to another machine now, and says each step as it happens:
        /// each road tried, the door on the tailnet first, then the relay;
        /// whether its door said welcome or refused, in its own words, and
        /// in how many milliseconds; then where the go left the one that
        /// went (#3043). It goes as this machine's window, by the key the
        /// window last went by in this engine's run, or `as_machine`, by
        /// this machine's host key to another machine of its network. It
        /// is the window's own go, asked again now, yet it keeps nothing:
        /// where the window stands there is not written, and a relay
        /// connection it opened closes as it ends. An Agent proves the
        /// network as its Person does, by `banda call`.
        stream ping(Ping) -> Step, Administer, read, pass;
        /// Holds the device of the seed's key at the machine of `host_key`
        /// while it is heard, and says where it is there each time that
        /// changes, with the address the page opens and why it moved
        /// (#3045, PR 4a): the window's one road to another machine. It
        /// goes by the one go, door first, then the relay, and keeps the
        /// session its hello made there, asked by a `ping` every five
        /// seconds; through the relay it moves to the door on the tailnet
        /// once that says welcome, and goes again as a road ends. One hold
        /// is kept for a device at a machine, whoever hears it, and it ends
        /// as the last stops. Only a program on the machine holds, as
        /// main's own client does (`here`); the seed is held in memory
        /// alone.
        stream hold(Hold) -> Held, Administer, read, here;
        /// Brings the machine of a row of this machine's `hosts.toml` by
        /// this machine's own ssh, and holds the window there while it is
        /// heard, as `hold` does, with ssh as the last road (#3380): finds
        /// Banda there, starts it, pairs the window by the ssh login, and
        /// keeps a line to its door while no other road answers. An engine
        /// that stopped there as asked is started only with `start`. Where
        /// ssh goes is the row's, never the call's. For the Person's
        /// gesture at this machine: a program on the machine with no pass
        /// (`here`), by the key of this machine's window or of the
        /// Person's `banda` CLI, which is paired there as a CLI.
        stream bring(Bring) -> Held, Administer, here;
        /// Test: what is at the address the Person typed, or a row has, asked
        /// by this machine's own ssh, starting nothing there (#837): its
        /// Banda and whether that runs, or what Install would put there. It
        /// and Install's three are asked before the machine has a row, so
        /// they alone take an address, held to what a row may have. The
        /// Person's gesture, as `bring` is.
        call try_ssh(TrySsh) -> Tried, Administer, read, here;
        /// Install: begins to put this Banda on the machine at the address,
        /// by this Banda's own `install.sh` there (ADR 0119, decision 8),
        /// one at an address at a time; `installing` says how it goes.
        command install(InstallAt) -> (), Administer, here;
        /// The Install at the address, each time it says a line, until it
        /// says how it ended.
        stream installing(InstallAt) -> Installing, Administer, read, here;
        /// Ends the Install at the address, its ssh and the script there,
        /// which leaves nothing half put in place.
        command cancel_install(InstallAt) -> (), Administer, here;
        /// Stop Banda on the machine of a row of `hosts.toml`, by its own
        /// `banda stop` there, by ssh: `working`, having stopped nothing,
        /// while Agents work there, unless `force`.
        command stop_there(StopThere) -> StoppedThere, Administer, here;
        /// Opens a port of the machine of a row of `hosts.toml` on this
        /// machine's loopback, by ssh, while it is heard (ADR 0120,
        /// decision 2): at the same number where that is free, else the
        /// next free one, or with `same` at that alone and for a sign-in's
        /// time. It keeps nothing here or there, as `hold` keeps none.
        stream open_port(OpenPort) -> PortHere, Administer, read, here;
        /// Says a team's machine the window reached at its door on the
        /// tailnet, where it is that device (#2867, path B): this engine
        /// comes to that door too, as that device by the seed main hands,
        /// to carry the Person's Quiet there, before its relay. Main says
        /// it at each go live there; the seed is held in memory alone, as
        /// a dial's. Only a program on the machine says it (`here`), and
        /// a `call`, so no receipt keeps what it was handed.
        call team_door(TeamAt) -> (), Administer, here;
        /// Removes a machine from the network, by its host key: it signs
        /// for it no more, what it wrote apart counts for nothing, and
        /// its key is admitted no more. Called on another machine of the
        /// network, never on the one removed, which begins a network of
        /// its own once it learns of it. The last machine is not removed.
        command remove_machine(RemoveMachine) -> (), Administer;
        /// The devices that ask at the door to be paired now, then again
        /// as one asks, is answered or runs out of time: each with the
        /// code its own screen shows.
        stream asking(Nothing) -> Vec<Ask>, Administer, read;
        /// Pairs the device that asks with this code, so it comes in at
        /// this machine's door as the Person. Allow it only where its
        /// screen shows the same code.
        command allow(Answer) -> PairedDevice, Administer;
        /// Sends the device that asks with this code away.
        command refuse(Answer) -> (), Administer;
        /// How this machine's door on the tailnet stands, now and as it
        /// changes (ADR 0152, decision 4): whether its machine.toml asks
        /// for it, whether Banda asks Tailscale now, where it is served,
        /// and why not.
        stream serving(Nothing) -> Serving, Administer, read;
        /// The other computers of this machine's tailnet whose door
        /// answers as a Banda engine's now, on the port this Banda's
        /// doors are served on (ADR 0152, decision 5): each one's name and
        /// host key, as its door says them, and the door. A suggestion,
        /// never a trust: ask at that door to join it. None where
        /// Tailscale is not on this machine.
        call nearby(Nothing) -> Vec<Near>, Administer, read;
        /// Makes an invitation (ADR 0152, decision 3): a secret that lets
        /// one device in at this machine's door with no one asked, for
        /// five minutes, and a link that carries it for each place the
        /// door is served. Refused where nothing serves the door beyond
        /// this machine: no other device would reach it. With no role it
        /// is for a device of whoever makes it, and whoever holds the link
        /// joins as them: give it only to a device of yours; a viewer makes
        /// none (#3418). With a role, which only an admin offers, it brings a
        /// Person new to this machine, a member with that role (ADR 0179,
        /// decision 15), whose
        /// name the others see them by is needed with it; `viewer` is
        /// refused, as that role is not given out yet. It answers what
        /// the invitation is told by, never its secret, as the receipt
        /// keeps its answer: `network.invitation` reads that.
        command invite(Inviting) -> Invitation, Read;
        /// The secret of an invitation this Person made, by its `id`, and
        /// the links that carry it: read from memory while it waits to be
        /// used, refused once a device used it, its time is out, it was
        /// dropped or the engine started again, and to a viewer. A `call`,
        /// so no receipt keeps it.
        call invitation(InvitationId) -> Link, Read;
        /// Drops an invitation no device used, by its `id`, so it lets
        /// none in: its maker's to drop, and one with a role an admin's.
        /// One gone already is dropped; one a device used is refused, as
        /// that device is in.
        command uninvite(InvitationId) -> (), Read;
        /// Lets in, by the invitation told by `id`, the device it was
        /// refused by as this machine knows its `person` by another
        /// network (`claimed` in `network.list`), once it asks again: a
        /// Person who set their Banda up anew. Free the ID first
        /// (`members.free`). By that invitation alone: that ID from any
        /// other network, or by another invitation, is refused as before.
        /// Refused while a member has the ID, and where the invitation was
        /// refused for another since.
        command let_in(LetIn) -> (), Administer;
        /// Hands a device other machines it was let in on: a machine
        /// handed again is as handed now, those not handed now stay, and
        /// one past 64 is refused. It reads them in its own record
        /// (`network.list`) and reaches each at its door, and the page
        /// this machine serves may connect there.
        command hand(Hand) -> PairedDevice, Administer;
        /// Lets a device go of a machine it was handed (`network.hand`),
        /// by its host key: it reaches it no more, unless that machine is
        /// of this machine's network. One it was not handed is let go
        /// already.
        command unhand(Unhand) -> PairedDevice, Administer;
        /// The other machines the device that asks reaches, then again as
        /// they change: those of this machine's network whose door is
        /// served (ADR 0164), where it is the device it is here, and
        /// those it was handed besides (`network.hand`). Where it reaches
        /// each, and as which device. A program on the machine, as the
        /// window's own, names the device it asks for, and hears none
        /// where it names none; a device asks for itself alone. To a
        /// program each says its row of `hosts.toml` too (`row`), and one
        /// only a row's ssh reaches is there, with no door and no relay.
        stream machines(Reaching) -> Vec<Reached>, Read;
        /// The machines of this machine's network (ADR 0164), now and as
        /// the network changes: each by its host key, with the name it was
        /// admitted by and where it says its door is served, the first
        /// first, and this machine marked `here`.
        // One who only reads is told of this machine alone (#3418).
        stream members(Nothing) -> Vec<Member>, Read;
        /// The other machines this one did not meet at its last try, and
        /// why, in words; none once they meet (#2831).
        stream unmet(Nothing) -> Vec<meeting::Unmet>, Write, read;
        /// Sets the caller's own Quiet (ADR 0181): until a time in ms,
        /// until turned off with none, or off with a past one. The owner's
        /// is said on all their machines, in the network's log; another
        /// member's, a viewer's too, is kept on this machine alone, and
        /// silences them and no one else (decision 5). With `at`, as a
        /// member's own engine carries their Quiet here (#2867), it holds
        /// only if newer than the one held. An Agent sets its Person's,
        /// where they trust its Project.
        command quiet(Quieting) -> Quieted, Read, pass;
        /// The caller's own Quiet here, now and as it changes (ADR 0181).
        stream quieted(Nothing) -> Quieted, Read, pass;
        /// A new recovery phrase (ADR 0184), to show the Person: it holds
        /// once they say they kept it, `keep_phrase`. Where one is kept
        /// already, it is refused unless `new` asks for one to replace it.
        /// A `call`, so no receipt keeps it. A member's is their own.
        call phrase(sealed::Phrasing) -> sealed::Phrase, Write;
        /// The phrase `phrase` showed last, kept by the Person: files
        /// sealed from now on open by it, those before by the old one
        /// alone.
        command keep_phrase(sealed::KeepPhrase) -> (), Write;
        /// Says the X25519 key the device that asks seals a Project's file
        /// with, made for that alone (ADR 0184): each time it comes in.
        command seal_key(sealed::SealKey) -> (), Read;
        /// The Person's network as this machine has it: its
        /// machines, each with the name it was admitted by and where its
        /// door is served, the first first and this machine marked
        /// `here`; and the devices let in at their doors, the oldest
        /// first: to any Person but the owner, and their Agents, their
        /// own alone. It names no key, and changes nothing: the Person
        /// lets a machine or a device in or removes one, in Settings.
        call shown(Nothing) -> Shown, Read, tool "network", seldom;
        /// The caller's own part of the network: their devices, the
        /// invitations of theirs that let one in, those of their devices
        /// that take pushes, and where this machine's door is served. What
        /// Settings → Devices shows a Person who is no admin (#4105).
        call mine(Nothing) -> Mine, Read;
        /// Removes a device of the caller's own, as `network.remove` does:
        /// its sessions end at once, and it opens none until it is paired
        /// again. Whose it is, the engine says by the Person the call is
        /// signed in as; another Person's is answered `not_yours`, and
        /// stays an admin's to remove (#4121). The device whose session
        /// asks is kept, answered `this_device` (#4158).
        command remove_own(Remove) -> RemovedOwn, Write;
        /// Expects another of the Person's machines, by its host key, to
        /// bring one Task into this Project (ADR 0125, decision 4): it
        /// comes in at this machine's door as a guest, calls only what a
        /// move needs there, and is expected for a day at most. Answers
        /// the device it is here, which its `hello` names, this machine's
        /// host key, and where its door is reached.
        command expect(Expect) -> Expected, Administer;
        /// Said by a guest as its move ended, whichever way: this machine
        /// expects it no more, and its session ends. Of the asking guest
        /// alone, which stands as a member at most.
        command leave(Nothing) -> (), Read, guest;
        /// Says where a push reaches the device that asks while it is
        /// not looking, as its browser's subscription has it; with none,
        /// this machine pushes to it no more.
        command push_to(PushTo) -> (), Read;
        /// Pushes a few words to the device that asks, so its Person
        /// sees that pushes from this machine reach it.
        command push_try(Nothing) -> (), Read;
        /// Held by the device that asks while its Person looks at Banda
        /// there: this machine pushes to no device of theirs while one
        /// holds it, and to another Person's as ever. It says `true` once,
        /// and ends as the device lets go of it.
        stream front(Nothing) -> bool, Read;
        /// Whether the Person of the device that asks looks at Banda on
        /// another of theirs, now and as it changes: a window they do not
        /// look at tells of nothing while they see it there.
        stream elsewhere(Nothing) -> bool, Read;
    }
}

/// The asking the Person answers, by its code.
#[derive(Debug, Deserialize, JsonSchema, TS)]
#[ts(export, export_to = "network/")]
pub struct Answer {
    /// As both screens show it: `4F7K-92QD`.
    code: String,
}

/// The machine `network.expect` is asked to expect.
#[derive(Debug, Deserialize, JsonSchema, TS)]
#[ts(export, export_to = "network/")]
pub struct Expect {
    /// Its host key, public, as the device that asks pinned it: Ed25519,
    /// 32 bytes, as base64url.
    key: String,
    /// What the Person reads that machine by.
    name: String,
    /// The Project of this machine its Task, or its move, comes into.
    project: ProjectId,
    /// It brings that Project's move here, not a Task (#3596).
    #[serde(default)]
    #[ts(optional, as = "Option<bool>")]
    moves: bool,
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

/// What `network.list` answers.
#[derive(Debug, Serialize, Deserialize, TS)]
#[ts(export, export_to = "network/")]
pub struct Listed {
    /// This machine's host key, public: Ed25519, as base64url.
    pub host_key: String,
    pub devices: Vec<PairedDevice>,
    /// The machines that sign for its network (ADR 0164), this one among
    /// them, the first first.
    #[serde(default)]
    pub machines: Vec<Member>,
    /// The machines it expects now, each to bring a Task (ADR 0125).
    #[serde(default)]
    pub guests: Vec<Guest>,
    /// The invitations this machine made that let a device in, each
    /// until twice its time is out or this engine stops: the window that
    /// made one reads here which device came by it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(optional, as = "Option<Vec<Used>>")]
    pub invited: Vec<Used>,
    /// The invitations a device was refused by as this machine knows its
    /// Person's ID by another network: each waits for an admin to let it in
    /// (`network.let_in`) or to drop it (#5175).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(optional, as = "Option<Vec<Claimed>>")]
    pub claimed: Vec<Claimed>,
    /// The invitations of this machine that may let a device in still, by
    /// `id`: one in neither these nor `invited` lets no one in any more,
    /// as its time is out, it was dropped or spent, or the engine started
    /// again (#5281). None from an engine before it said so.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub waits: Option<Vec<String>>,
    /// Where this machine's door is served beyond loopback now, as
    /// `https://arc.example.ts.net`: none where nothing serves it.
    #[serde(default)]
    pub doors: Vec<String>,
    /// The relay machine.toml names, which an invitation goes through
    /// (ADR 0177, decision 5): none where it names none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub relay: Option<String>,
    /// The devices that take pushes from this machine.
    #[serde(default)]
    pub pushed: Vec<DeviceId>,
    /// When the recovery phrase that seals the files made from now on was
    /// made, as milliseconds since the epoch (ADR 0184): its entry's `at`
    /// in the log, which a machine whose clock ran ahead may have put
    /// later. None where none was made yet. Its words are never said again.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "number")]
    pub recovery: Option<i64>,
    /// The device whose session asks (#4158); none for a program on the
    /// machine.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub calling: Option<DeviceId>,
    /// Those of `devices` the caller may remove (`network.remove`): the
    /// members' to any admin, the network's own to its owner alone, and
    /// none the device whose session asks nor this machine's own window
    /// (#4169). Absent from an engine before it, which a reader that
    /// defaults it takes for none.
    #[serde(default)]
    #[ts(optional, as = "Option<Vec<DeviceId>>")]
    pub removable: Vec<DeviceId>,
    /// Whether the caller makes the recovery phrase (`network.phrase`):
    /// the network's owner alone (#4210). Absent from an engine before
    /// it, which a reader takes for no.
    #[serde(default)]
    #[ts(optional, as = "Option<bool>")]
    pub makes_recovery: bool,
}

#[derive(Debug, Deserialize, JsonSchema, TS)]
#[ts(export, export_to = "network/")]
pub struct PushTo {
    /// None to take pushes from this machine no more.
    #[serde(default)]
    #[ts(optional)]
    subscription: Option<Subscription>,
}

#[derive(Debug, Deserialize, JsonSchema, TS)]
#[ts(export, export_to = "network/")]
pub struct Remove {
    device: DeviceId,
}

/// A machine of the network, as `network.list` says it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "network/")]
pub struct Member {
    /// Its host key, public: Ed25519, as base64url.
    pub host_key: String,
    /// What the machine that admitted it calls it; none for the
    /// network's first.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub name: Option<String>,
    /// It is the machine that answers.
    #[serde(default)]
    pub here: bool,
    /// When it began the network or was admitted, in ms since the epoch.
    #[ts(type = "number")]
    pub added_at: i64,
    /// Where its door is served beyond its loopback, as it last said in
    /// the network's log: each as `https://name[:port]`; none before it
    /// said, as for a machine with no door served, and from an engine
    /// from before the log said doors.
    #[serde(default)]
    #[ts(optional, as = "Option<Vec<String>>")]
    pub doors: Vec<String>,
    /// The relay it is dialled at by its host key, as it last said in the
    /// network's log: none where it names none, and from an engine from
    /// before the log said relays.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub relay: Option<String>,
}

/// The logins a machine of the network says it holds (ADR 0174).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MachineLogins {
    /// What the Person reads the machine by: the name the machine that
    /// admitted it gave it, else its door's.
    pub machine: String,
    /// It is the machine that answers.
    pub here: bool,
    pub logins: Vec<SaidLogin>,
}

/// The machine `network.admit` lets into the network.
#[derive(Debug, Deserialize, JsonSchema, TS)]
#[ts(export, export_to = "network/")]
pub struct Admit {
    /// Its host key, public, as its door proves it: Ed25519, 32 bytes,
    /// as base64url.
    host_key: String,
    /// What the Person reads that machine by.
    name: String,
}

/// The machine `network.remove_machine` removes from the network.
#[derive(Debug, Deserialize, JsonSchema, TS)]
#[ts(export, export_to = "network/")]
pub struct RemoveMachine {
    /// Its host key, as `network.list` says it.
    host_key: String,
}

/// Entries of a network's log, as `network.take` and `network.join` are
/// handed them.
#[derive(Debug, Deserialize, JsonSchema, TS)]
#[ts(export, export_to = "network/")]
pub struct Entries {
    entries: Vec<Entry>,
}

/// What `network.join` answers.
#[derive(Debug, Serialize, Deserialize, TS)]
#[ts(export, export_to = "network/")]
pub struct Joining {
    /// The device that asked, as the network it joined knows it; none for
    /// a program on the machine.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub device: Option<DeviceId>,
    /// The log this machine has now: the network's other machines take
    /// it.
    pub entries: Vec<Entry>,
}

impl NetworkModule {
    /// Where this machine's door is served beyond loopback now.
    async fn doors(&self) -> Vec<String> {
        self.doors_said().await.unwrap_or_default()
    }

    /// The same, or none where Tailscale does not say.
    async fn doors_said(&self) -> Option<Vec<String>> {
        match self.paired.0.door.get() {
            Some(port) => served::doors_said(*port).await,
            None => Some(Vec::new()),
        }
    }

    async fn list(&self, call: Call, _: Nothing) -> Result<Listed, Refusal> {
        let network = self.paired.named();
        // The network's own are its owner's to remove, and its recovery
        // phrase theirs to make; the rest any admin's.
        let owner = self.owners(&call).is_ok();
        let from = if owner { 0 } else { network.len() };
        let devices: Vec<PairedDevice> = network
            .into_iter()
            .chain(self.paired.listed_apart())
            .collect();
        let (waits, invited) = self.paired.uses(|_| true);
        Ok(Listed {
            host_key: self.paired.host_key_text(),
            removable: mine::removable(&call, &devices[from..]),
            devices,
            machines: self.paired.machines(),
            guests: self.paired.expected(),
            waits: Some(waits),
            invited,
            claimed: self.paired.claimed(),
            doors: self.doors().await,
            relay: self.paired.relay(),
            pushed: self.paired.pushed().into_values().flatten().collect(),
            recovery: self.paired.recovery_made(),
            makes_recovery: owner,
            calling: call.device(),
        })
    }

    async fn add(&self, call: Call, add: Add) -> Result<PairedDevice, Refusal> {
        let (paired, by, person) = (self.paired.clone(), call.device(), person(&call)?);
        written(move || paired.add_as(add, by, person)).await
    }

    async fn remove(&self, call: Call, Remove { device }: Remove) -> Result<(), Refusal> {
        let (paired, by, gesture) = (self.paired.clone(), call.participant(), call.device());
        let owner = self.owners(&call);
        // The device in use is kept, as `remove_own` keeps it (#4169).
        if gesture == Some(device) {
            return Err(Refusal::conflict(
                "This is the device you are using: remove it from another of yours.",
            ));
        }
        // Said in the change that removes it: a removal refused says
        // nothing.
        call.command(move |tx| {
            went::say(tx, &device.to_string(), by)?;
            // A guest is expected no more, and keeps no record; a member's
            // device is removed apart; the network's, only by its owner.
            if paired.unexpect(device)? || paired.remove_apart(device, gesture)? {
                return Ok(());
            }
            Ok(paired.remove(owner?, device, gesture)?)
        })
        .await
    }

    async fn log(&self, _: Call, _: Nothing) -> Result<Vec<Entry>, Refusal> {
        Ok(self.paired.entries())
    }

    async fn vouch(&self, call: Call, at: vouching::Vouch) -> Result<vouching::Vouched, Refusal> {
        self.paired.vouch(call.device(), at)
    }

    async fn meet(&self, call: Call, meeting: meeting::Meeting) -> Result<Vec<Entry>, Refusal> {
        meeting::at_door(&self.paired, call.device(), meeting).await
    }

    async fn team_door(&self, _: Call, at: TeamAt) -> Result<(), Refusal> {
        self.paired.0.dialler.team_at(at)
    }

    async fn remove_machine(
        &self,
        call: Call,
        RemoveMachine { host_key }: RemoveMachine,
    ) -> Result<(), Refusal> {
        let (owner, paired, by) = (self.owners(&call)?, self.paired.clone(), call.device());
        written(move || paired.remove_machine(owner, &host_key, by)).await
    }

    async fn expect(&self, call: Call, expect: Expect) -> Result<Expected, Refusal> {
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
        let (paired, by, person) = (self.paired.clone(), call.device(), person(&call)?);
        written(move || paired.allow(&code, by, person)).await
    }

    async fn refuse(&self, _: Call, Answer { code }: Answer) -> Result<(), Refusal> {
        self.paired.refuse(&code)
    }

    async fn serving(&self, _: Call, _: Nothing) -> Result<Stream, Refusal> {
        Ok(watching(self.paired.0.serving.subscribe()))
    }

    async fn nearby(&self, _: Call, _: Nothing) -> Result<Vec<Near>, Refusal> {
        Ok(nearby::nearby(self.https, &self.paired.host_key_text()).await)
    }

    async fn machines(&self, call: Call, whose: Reaching) -> Result<Stream, Refusal> {
        Ok((self.paired).machines_of(reaching(call.device(), whose.device)?))
    }

    async fn shown(&self, call: Call, _: Nothing) -> Result<Shown, Refusal> {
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

    async fn unmet(&self, _: Call, _: Nothing) -> Result<Stream, Refusal> {
        Ok(watching(self.paired.0.unmet.subscribe()))
    }

    async fn members(&self, call: Call, _: Nothing) -> Result<Stream, Refusal> {
        Ok(watching_as(
            self.paired.0.members.subscribe(),
            move |members| {
                // Asked at each change, as a role may change meanwhile:
                // `Write` is known at once, and one not known is not told.
                let asked = call.allowed(Right::Write).now_or_never();
                let whole = asked.is_some_and(|may| may.is_ok());
                let told: Vec<&Member> = members.iter().filter(|one| whole || one.here).collect();
                serde_json::to_value(told).ok()
            },
        ))
    }

    async fn quiet(&self, call: Call, quieting: Quieting) -> Result<Quieted, Refusal> {
        // `at` is the Person's own engine's, carrying their Quiet (#2867):
        // an Agent's would outlast the Quiet they set next.
        if quieting.at.is_some() && call.participant().agent().is_some() {
            return Err(Refusal::invalid(
                "`at` is for a Person's own engine carrying their Quiet; an Agent sets it now.",
            ));
        }
        let whose = self.whose_quiet(&call, Right::Manage).await?;
        let (paired, by) = (self.paired.clone(), call.device());
        written(move || paired.say_quiet_of(whose, by, quieting)).await
    }

    async fn quieted(&self, call: Call, _: Nothing) -> Result<Stream, Refusal> {
        Ok(watching(self.quieted_for(&call).await?))
    }

    async fn hand(&self, call: Call, hand: Hand) -> Result<PairedDevice, Refusal> {
        let (owner, paired) = (self.owners(&call)?, self.paired.clone());
        written(move || paired.hand(owner, hand.device, hand.machines)).await
    }

    async fn unhand(&self, call: Call, unhand: Unhand) -> Result<PairedDevice, Refusal> {
        let (owner, paired) = (self.owners(&call)?, self.paired.clone());
        written(move || paired.unhand(owner, unhand.device, &unhand.host_key)).await
    }
}

/// Runs a change that writes the devices' file, or a read as long, where
/// the wait for it holds up no other call.
async fn written<T: Send + 'static>(
    change: impl FnOnce() -> Result<T, Refusal> + Send + 'static,
) -> Result<T, Refusal> {
    tokio::task::spawn_blocking(change)
        .await
        .map_err(internal)?
}

#[async_trait::async_trait]
impl Module for NetworkModule {
    fn name(&self) -> &'static str {
        "network"
    }

    fn was(&self) -> &'static [&'static str] {
        &["devices"]
    }

    fn tools(&self) -> Vec<banda_kernel::Tool> {
        Self::method_tools(self.name())
    }

    fn scope(&self) -> Scope {
        Scope::Machine
    }

    fn migrations(&self) -> &'static [&'static str] {
        &[went::HERE]
    }

    /// Says who went from here on, and while the engine was stopped; and met.
    async fn opened(&self, machine: ModuleProject) -> Result<(), banda_kernel::Error> {
        tokio::spawn(went::follow(self.paired.clone(), machine.downgrade()));
        tokio::spawn(meeting::say_met(self.paired.clone(), machine.downgrade()));
        tokio::spawn(ssh::followed::follow(
            self.paired.clone(),
            machine.downgrade(),
        ));
        Ok(())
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

    fn passes_reach(&self, method: &str) -> bool {
        Self::method_passes(method)
    }

    async fn call(&self, call: Call, method: &str, params: Value) -> Result<Value, Refusal> {
        self.dispatch(call, method, params).await
    }

    async fn stream(&self, call: Call, method: &str, params: Value) -> Result<Stream, Refusal> {
        self.dispatch_stream(call, method, params).await
    }
}

/// The device a call came from, which alone says where its pushes go and
/// whether its Person looks.
fn asks(call: &Call) -> Result<DeviceId, Refusal> {
    call.device().ok_or_else(|| {
        Refusal::invalid("Only a device says this of itself: a program on the machine is none.")
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::handed::MACHINES_MOST;
    use crate::joining::tests::{machine, pair};

    pub(crate) fn add(key: &str, name: &str) -> Add {
        Add {
            key: key.to_owned(),
            name: name.to_owned(),
            kind: DeviceKind::Phone,
            origin: Some("https://arc.example".to_owned()),
            here: false,
            again: false,
        }
    }

    /// Hears the answer to a device that asked and brings no network.
    pub(crate) fn bare(asked: Result<Asked, Refusal>) -> oneshot::Receiver<Result<Came, Refusal>> {
        let Asked {
            answer, network, ..
        } = asked.unwrap();
        if let Some(network) = network {
            network.send(None).unwrap();
        }
        answer
    }

    /// `add` as the Person adds it, a removed one back too (#4646).
    pub(crate) fn back(add: Add) -> Add {
        Add { again: true, ..add }
    }

    /// The kernel of the machine in `root`, with this module of `paired`.
    pub(crate) async fn kernel(root: &Path, paired: &Paired) -> Arc<banda_kernel::Kernel> {
        banda_kernel::Kernel::builder(root.join("p"), root.join("d"), paired.0.owner)
            .machine(root.join("machine"))
            .module(NetworkModule::new(paired.clone(), 443))
            .open()
            .await
            .unwrap()
    }

    /// A device's asking: its key `byte` over, named `name`, with `code`.
    pub(crate) fn asking(byte: u8, name: &str, code: &str) -> Asking {
        Asking {
            key: [byte; 32],
            name: name.to_owned(),
            kind: "browser".to_owned(),
            origin: Some("https://arc.example".to_owned()),
            code: code.to_owned(),
            nonce: vouching::tests::nonce(vouching::tests::NONCE),
            invited: None,
        }
    }

    #[tokio::test]
    async fn a_device_that_asks_waits_for_the_person_who_allows_it_by_its_code_or_refuses_it() {
        let state = tempfile::tempdir().unwrap();
        let paired = Paired::open(state.path(), PersonId::new()).unwrap();
        let heard = paired.0.asking.subscribe();
        let Asked {
            until, mut answer, ..
        } = paired.ask(asking(1, "Safari", "4F7K-92QD")).unwrap();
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
        let none = paired
            .allow("0000-0000", Some(by), paired.0.owner)
            .unwrap_err();
        assert_eq!(none.code, banda_kernel::Code::NotFound);
        let device = paired
            .allow(" 4f7k-92qd ", Some(by), paired.0.owner)
            .unwrap();
        assert_eq!(answer.try_recv().unwrap(), Ok(device.id.into()));
        assert_eq!(device.name, "Safari");
        assert_eq!(device.origin.as_deref(), Some("https://arc.example"));
        assert_eq!(device.added_by, Some(by));
        assert_eq!(paired.device(device.id).unwrap().key, [1u8; 32]);
        assert!(heard.borrow().is_empty());
        // Allowed once: the code is no more.
        assert!(paired.allow("4F7K-92QD", None, paired.0.owner).is_err());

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
        assert!(paired.allow("AB12-0000", None, paired.0.owner).is_err());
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
    fn an_invitation_no_device_used_is_dropped_and_lets_none_in() {
        let state = tempfile::tempdir().unwrap();
        let paired = Paired::open(state.path(), PersonId::new()).unwrap();
        let (id, _, _) = paired.invite(None, PersonId::new(), None, None).unwrap();
        paired.uninvite(&id).unwrap();
        assert!(paired.0.invitations.lock().unwrap().is_empty());
        // One gone already is dropped.
        paired.uninvite(&id).unwrap();
        // One a device used is refused: that device is in.
        let (id, _, _) = paired.invite(None, PersonId::new(), None, None).unwrap();
        (paired.0.invitations.lock().unwrap())[0].used_by = Some("key".into());
        (paired.0.invitations.lock().unwrap())[0].device = Some(DeviceId::new());
        let refused = paired.uninvite(&id).unwrap_err();
        assert_eq!(refused.code, banda_kernel::Code::Conflict);
    }

    #[test]
    fn only_a_few_invitations_wait_at_once() {
        let state = tempfile::tempdir().unwrap();
        let owner = PersonId::new();
        let paired = Paired::open(state.path(), owner).unwrap();
        let secrets: Vec<String> = (0..INVITED_MOST)
            .map(|_| paired.invite(None, owner, None, None).unwrap().1)
            .collect();
        // Each is its own.
        let mut once = secrets.clone();
        once.sort();
        once.dedup();
        assert_eq!(once.len(), INVITED_MOST);
        let Err(full) = paired.invite(None, owner, None, None) else {
            panic!("one more than the most is refused");
        };
        assert_eq!(full.code, banda_kernel::Code::Conflict);
        // A proof that proves none of them takes none out.
        assert!(paired.invited("bm90LWEtcHJvb2Y", "nonce", "key").is_err());
        assert!(paired.invite(None, owner, None, None).is_err());
        // One nobody used goes as its time is out; one a device used is
        // kept as long again, for its window to read who came.
        let mut invitations = paired.0.invitations.lock().unwrap();
        let one = &mut invitations[0];
        assert!(one.kept(one.until - 1) && !one.kept(one.until));
        one.used_by = Some("key".to_owned());
        assert!(one.kept(one.until + INVITED_FOR - 1) && !one.kept(one.until + INVITED_FOR));
    }

    /// The invitations members make for their own devices keep neither the
    /// owner nor an admin from inviting, nor one member another.
    #[test]
    fn a_members_invitations_leave_room_for_the_others() {
        use banda_kernel::access::Role;
        let (_at, paired) = machine();
        let owner = paired.0.owner;
        let (ann, bob, cy) = (PersonId::new(), PersonId::new(), PersonId::new());
        let invite = |person| paired.invite(None, person, None, None);
        let made = |person| std::iter::from_fn(|| invite(person).ok()).count();
        assert_eq!(made(ann), MEMBER_MOST);
        let full = invite(ann).unwrap_err();
        assert!(full.message.starts_with("You have made"), "{full:?}");
        assert_eq!(made(bob), MEMBERS_MOST - MEMBER_MOST);
        let full = invite(cy).unwrap_err();
        assert!(full.message.starts_with("Too many"), "not theirs: {full:?}");

        // An admin, who may be Ann, brings a Person; the owner a device.
        let brings = || paired.invite(None, ann, Some(Role::Member), Some("Dee".into()));
        brings().unwrap();
        assert_eq!(made(owner), INVITED_MOST - MEMBERS_MOST - 1);
        assert!(brings().is_err(), "the machine holds its most");

        // One of a member's that is dropped is another member's.
        let first = paired.0.invitations.lock().unwrap()[0].id.clone();
        paired.uninvite(&first).unwrap();
        invite(cy).unwrap();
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
            let refused = paired
                .add_as(add(key, name), None, paired.0.owner)
                .unwrap_err();
            assert_eq!(refused.code, banda_kernel::Code::Invalid, "{key} {name}");
        }
        let phone = paired
            .add_as(add(&key, " iPhone "), None, paired.0.owner)
            .unwrap();
        assert_eq!(phone.name, "iPhone");
        assert_eq!(phone.origin.as_deref(), Some("https://arc.example"));
        // Again from where it paired, it is the same device; from another
        // origin its key cannot be another too.
        assert_eq!(
            paired
                .add_as(add(&key, "iPhone"), None, paired.0.owner)
                .unwrap()
                .id,
            phone.id
        );
        let elsewhere = Add {
            here: true,
            ..add(&key, "This machine")
        };
        let taken = paired.add_as(elsewhere, None, paired.0.owner).unwrap_err();
        assert_eq!(taken.code, banda_kernel::Code::Conflict);
        let known = paired.device(phone.id).unwrap();
        assert_eq!((known.key, known.removed), ([7u8; 32], false));

        // Removed, its record says so, and it is paired no more: its key
        // pairs again as another device.
        let removals = paired.removals();
        paired
            .remove(crate::invited::Owner::machine(), phone.id, None)
            .unwrap();
        assert!(removals.has_changed().unwrap());
        assert!(paired.device(phone.id).unwrap().removed);
        assert!(paired.listed().is_empty());
        let gone = paired
            .remove(crate::invited::Owner::machine(), phone.id, None)
            .unwrap_err();
        assert_eq!(gone.code, banda_kernel::Code::NotFound);
        let again = back(add(&key, "iPhone"));
        let again = paired.add_as(again, None, paired.0.owner).unwrap();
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
        let phone = paired
            .add_as(add(&key, "iPhone"), None, paired.0.owner)
            .unwrap();
        let kernel = kernel(root.path(), &paired).await;
        let person = banda_kernel::Participant::Person(owner);
        let remove = |device: DeviceId| {
            let command = Some(banda_kernel::CommandId::new());
            let params = serde_json::json!({ "device": device });
            kernel.answer(person, "network.remove", None, command, params)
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
            .filter(|event| event.module == "network")
            .map(|event| (event.kind, event.subject, event.payload))
            .collect();
        let device = Some(phone.id.to_string());
        assert_eq!(said, [("removed".to_owned(), device, Value::Null)]);
    }

    /// #4646: a key removed here is paired again by `network.add` only as
    /// the Person adds it back; one paired now is answered as it is, and
    /// a machine's own window pairs itself as before.
    #[tokio::test]
    async fn a_removed_device_is_added_back_only_as_the_person_asks() {
        // A name the device chose, which the line offered quotes for the
        // shell.
        const NAME: &str = r#"Roma's "phone" $(touch x)"#;
        let root = tempfile::tempdir().unwrap();
        let owner = PersonId::new();
        let paired = Paired::open(root.path(), owner).unwrap();
        let key = URL_SAFE_NO_PAD.encode([7u8; 32]);
        let phone = paired
            .add_as(add(&key, NAME), None, paired.0.owner)
            .unwrap();
        let kernel = kernel(root.path(), &paired).await;
        let person = banda_kernel::Participant::Person(owner);
        let ask = |method: &'static str, params: Value| {
            let command = Some(banda_kernel::CommandId::new());
            kernel.answer(person, method, None, command, params)
        };
        let phone_add = |again: bool| {
            serde_json::json!({
                "key": key, "name": NAME, "kind": "phone",
                "origin": "https://arc.example", "again": again,
            })
        };
        let device = serde_json::json!({ "device": phone.id });
        ask("network.remove", device).await.unwrap();

        let refused = ask("network.add", phone_add(false)).await.unwrap_err();
        assert_eq!(refused.code, banda_kernel::Code::Conflict);
        let words = "banda devices add --again --kind phone --key";
        assert!(
            refused
                .message
                .starts_with("This device was removed from this machine. Only you")
        );
        let name = r#"--name 'Roma'\''s "phone" $(touch x)' --origin 'https://arc.example'"#;
        assert!(
            refused.message.ends_with(&format!("{words} {key} {name}")),
            "{}",
            refused.message
        );
        let back = ask("network.add", phone_add(true)).await.unwrap().value;
        let same = ask("network.add", phone_add(false)).await.unwrap().value;
        assert_eq!(back["id"], same["id"], "paired now, it is as it is");
        assert_ne!(back["id"], serde_json::json!(phone.id));
        // Paired now as another kind, `again` changes nothing of it: refused.
        let cli =
            serde_json::json!({ "key": key, "name": "arc CLI", "kind": "cli", "again": true });
        let other = ask("network.add", cli).await.unwrap_err();
        assert_eq!(other.code, banda_kernel::Code::Conflict);
        assert!(
            other.message.starts_with("This key is paired already"),
            "{}",
            other.message
        );
        assert_eq!(
            paired
                .paired_now(serde_json::from_value(back["id"].clone()).unwrap())
                .unwrap()
                .kind,
            DeviceKind::Phone
        );

        // A window removed with its machine pairs itself again here.
        let window = URL_SAFE_NO_PAD.encode([8u8; 32]);
        let own =
            || serde_json::json!({ "key": window, "name": "arc", "kind": "desktop", "here": true });
        let first = ask("network.add", own()).await.unwrap().value;
        paired
            .remove(
                Owner::machine(),
                serde_json::from_value(first["id"].clone()).unwrap(),
                None,
            )
            .unwrap();
        ask("network.add", own()).await.unwrap();
    }

    #[tokio::test]
    async fn only_the_person_makes_an_invitation_never_an_agents_pass() {
        let root = tempfile::tempdir().unwrap();
        let owner = PersonId::new();
        let paired = Paired::open(root.path(), owner).unwrap();
        let kernel = kernel(root.path(), &paired).await;
        let invite = |caller: banda_kernel::Caller| {
            let command = Some(banda_kernel::CommandId::new());
            kernel.call(caller, "network.invite", None, command, Value::Null)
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
        let work = ProjectId::new();
        let expect = |key: &str, name: &str, project| Expect {
            key: key.to_owned(),
            name: name.to_owned(),
            project,
            moves: false,
        };
        let arc = URL_SAFE_NO_PAD.encode([3u8; 32]);
        for (key, name) in [
            ("not a key", "arc"),
            (arc.as_str(), " "),
            // Its own key is no other machine's.
            (paired.host_key_text().as_str(), "this one"),
        ] {
            let refused = paired
                .expect(expect(key, name, work), None, PersonId::new())
                .unwrap_err();
            assert_eq!(refused.code, banda_kernel::Code::Invalid, "{key} {name}");
        }
        let (by, ann) = (DeviceId::new(), PersonId::new());
        let guest = paired
            .expect(expect(&arc, " arc ", work), Some(by), ann)
            .unwrap();
        assert_eq!((guest.name.as_str(), guest.project), ("arc", work));
        assert_eq!(guest.expected_by, Some(by));
        assert!(guest.until - guest.expected_at == GUEST_FOR);
        // The door lets it in as a guest, in that Project, as the Person
        // who expected it, from no page.
        let known = paired.device(guest.id).unwrap();
        assert_eq!(
            (known.key, known.origin, known.removed, known.person),
            ([3u8; 32], None, false, ann)
        );
        let held = known.guest.unwrap();
        assert_eq!((held.project, held.until), (work, guest.until));
        assert_eq!(held.of, GuestFor::Module, "a Task's, as asked");
        // It is no paired device: the list says it apart.
        assert!(paired.listed().is_empty());
        assert_eq!(paired.expected(), std::slice::from_ref(&guest));

        // Another move from there is another guest, into that Project or
        // not, and a Project's move is of its own kind (#3596).
        let moving = Expect {
            moves: true,
            ..expect(&arc, "arc", work)
        };
        let moving = paired.expect(moving, None, ann).unwrap();
        let of = |paired: &Paired, id| paired.device(id).unwrap().guest.unwrap().of;
        assert_eq!(of(&paired, moving.id), GuestFor::Project);
        assert_eq!(of(&paired, guest.id), GuestFor::Module);
        assert_eq!(paired.expected().len(), 2);

        // Kept: an engine that starts again still expects them.
        let reopened = Paired::open(state.path(), PersonId::new()).unwrap();
        assert_eq!(reopened.expected().len(), 2);
        assert_eq!(of(&reopened, moving.id), GuestFor::Project);

        // Let go of, as its move ended or the Person removed it, its
        // sessions hear, and it is known no more; the other stays (#3717).
        let removals = paired.removals();
        assert!(paired.unexpect(guest.id).unwrap());
        assert!(removals.has_changed().unwrap());
        assert!(paired.device(guest.id).is_none());
        assert!(!paired.unexpect(guest.id).unwrap());
        assert_eq!(paired.expected(), std::slice::from_ref(&moving));
        assert!(paired.unexpect(moving.id).unwrap());
        assert!(paired.expected().is_empty());

        // Only so many at once.
        for at in 0..GUESTS_MOST as u8 {
            let key = URL_SAFE_NO_PAD.encode([100 + at; 32]);
            paired
                .expect(expect(&key, "one", work), None, PersonId::new())
                .unwrap();
        }
        let full = paired
            .expect(expect(&arc, "arc", work), None, PersonId::new())
            .unwrap_err();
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
            moves: false,
            expected_at: now_ms() - GUEST_FOR - 1000,
            expected_by: None,
            person: None,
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
            moves: false,
        };
        paired.expect(expect, None, PersonId::new()).unwrap();
        assert!(paired.device(past.id).is_none());
    }

    #[test]
    fn a_file_that_does_not_read_is_put_aside_and_the_engine_starts_all_the_same() {
        let state = tempfile::tempdir().unwrap();
        let first = Paired::open(state.path(), PersonId::new()).unwrap();
        let key = URL_SAFE_NO_PAD.encode([7u8; 32]);
        first
            .add_as(add(&key, "iPhone"), None, first.0.owner)
            .unwrap();
        std::fs::write(state.path().join(log::FILE), "not json").unwrap();
        let next = Paired::open(state.path(), PersonId::new()).unwrap();
        assert!(next.listed().is_empty());
        assert_eq!(next.host_key(), first.host_key());
        assert!(state.path().join("network.unread").exists());

        // A host key that does not read is made again: another machine to
        // its devices, whose network begins anew, and they join again.
        next.add_as(add(&key, "iPhone"), None, next.0.owner)
            .unwrap();
        std::fs::write(state.path().join(HOST_KEY), "not a key").unwrap();
        let again = Paired::open(state.path(), PersonId::new()).unwrap();
        assert_ne!(again.host_key(), first.host_key());
        assert!(state.path().join("host.unread").exists());
        assert!(again.listed().is_empty());
        again
            .add_as(add(&key, "iPhone"), None, again.0.owner)
            .unwrap();
    }

    #[tokio::test]
    async fn a_machine_admitted_joins_the_network_and_a_removal_holds_on_both() {
        let (at_arc, at_mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let arc = Paired::open(at_arc.path(), PersonId::new()).unwrap();
        let mac_owner = PersonId::new();
        let mac = Paired::open(at_mac.path(), mac_owner).unwrap();
        let key = |byte: u8| URL_SAFE_NO_PAD.encode([byte; 32]);
        // The Mac's desktop is its own window, and paired on arc too; the
        // Person's phone is on arc, a tablet on the Mac.
        let from_app = |add: Add| Add {
            origin: Some(APP_ORIGIN.to_owned()),
            ..add
        };
        let desk = arc
            .add_as(from_app(add(&key(1), "Desk")), None, arc.0.owner)
            .unwrap();
        let own = || Add {
            here: true,
            ..add(&key(1), "Desk")
        };
        let desk_on_mac = mac.add_as(own(), None, mac.0.owner).unwrap();
        let phone = arc
            .add_as(add(&key(2), "Phone"), None, arc.0.owner)
            .unwrap();
        let tablet = mac
            .add_as(add(&key(3), "Tablet"), None, mac.0.owner)
            .unwrap();

        // A network that has not admitted the Mac is not joined.
        let refused = mac
            .join(crate::invited::Owner::machine(), arc.entries(), None)
            .unwrap_err();
        assert_eq!(refused.code, banda_kernel::Code::Invalid);
        let admit = |name: &str| Admit {
            host_key: mac.host_key_text(),
            name: name.to_owned(),
        };
        // A device's key is no machine's, and a machine's no device's.
        let devices = Admit {
            host_key: key(2),
            name: "phone".to_owned(),
        };
        let conflict = banda_kernel::Code::Conflict;
        assert_eq!(
            arc.admit(crate::invited::Owner::machine(), devices, None)
                .unwrap_err()
                .code,
            conflict
        );
        let log = arc
            .admit(
                crate::invited::Owner::machine(),
                admit("m1pro"),
                Some(desk.id),
            )
            .unwrap();
        assert_eq!(
            arc.admit(crate::invited::Owner::machine(), admit("again"), None)
                .unwrap(),
            log,
            "admitted once"
        );
        let machines = arc.add_as(add(&mac.host_key_text(), "Mac"), None, arc.0.owner);
        assert_eq!(machines.unwrap_err().code, conflict);

        let removals = mac.removals();
        let joining = mac
            .join(crate::invited::Owner::machine(), log, Some(desk_on_mac.id))
            .unwrap();
        assert_eq!(
            joining.device,
            Some(desk.id),
            "the desktop, as the network knows it"
        );
        assert!(
            !removals.has_changed().unwrap(),
            "the caller has its answer before its session ends"
        );
        arc.take(crate::invited::Owner::machine(), joining.entries)
            .unwrap();

        // One network: the same devices and machines on both.
        let ids = |paired: &Paired| paired.listed().iter().map(|one| one.id).collect::<Vec<_>>();
        assert_eq!(ids(&arc), [desk.id, phone.id, tablet.id]);
        assert_eq!(ids(&arc), ids(&mac));
        let machines = arc.machines();
        assert_eq!(machines.len(), 2);
        assert!(machines[0].here && machines[0].name.is_none());
        assert_eq!(machines[1].name.as_deref(), Some("m1pro"));
        assert!(mac.machines()[1].here);
        // The phone is let in at the Mac, as the Mac's own owner; the
        // desktop is there no more as the device it was, and is the Mac's
        // own window still, as it pairs itself again.
        assert_eq!(mac.device(phone.id).unwrap().person, mac_owner);
        assert!(mac.device(desk_on_mac.id).is_none());
        assert!(mac.here(desk.id) && !arc.here(desk.id));
        let had = mac.entries().len();
        assert_eq!(mac.add_as(own(), None, mac.0.owner).unwrap().id, desk.id);
        assert_eq!(mac.entries().len(), had, "said once");
        let asides = |state: &tempfile::TempDir| {
            (std::fs::read_dir(state.path()).unwrap())
                .filter(|one| {
                    let name = one.as_ref().unwrap().file_name();
                    name.to_string_lossy().ends_with(".left")
                })
                .count()
        };
        assert_eq!(asides(&at_mac), 1);

        // A device of the network that asks is told who it is here.
        let asked = mac.ask(asking(2, "Phone", "AAAA-BBBB")).unwrap();
        assert_eq!(asked.answer.await.unwrap().unwrap().device, phone.id);

        // Removed on arc, the tablet is let in at the Mac no more once
        // the Mac has the entry, and what it invited there comes in no
        // more.
        mac.invite(Some(tablet.id), PersonId::new(), None, None)
            .unwrap();
        arc.remove(crate::invited::Owner::machine(), tablet.id, None)
            .unwrap();
        let theirs = mac
            .take(crate::invited::Owner::machine(), arc.entries())
            .unwrap();
        assert!(removals.has_changed().unwrap());
        assert!(mac.device(tablet.id).unwrap().removed);
        assert!(mac.0.invitations.lock().unwrap().is_empty());
        assert_eq!(theirs, arc.entries(), "both have the same");

        // A machine does not remove itself, and one in a network with
        // others joins no second one.
        let own = mac.remove_machine(crate::invited::Owner::machine(), &mac.host_key_text(), None);
        assert_eq!(own.unwrap_err().code, conflict);
        let at_devbox = tempfile::tempdir().unwrap();
        let devbox = Paired::open(at_devbox.path(), PersonId::new()).unwrap();
        let other = devbox
            .admit(crate::invited::Owner::machine(), admit("m1pro"), None)
            .unwrap();
        let second = mac
            .join(crate::invited::Owner::machine(), other.clone(), None)
            .unwrap_err();
        assert_eq!(second.code, conflict);

        // arc removes the Mac, which begins a network of its own once it
        // learns of it; arc takes nothing of that one. The Mac's own
        // window goes with it, and its guest at arc: their sessions end.
        let moving = Expect {
            key: mac.host_key_text(),
            name: "m1pro".to_owned(),
            project: ProjectId::new(),
            moves: true,
        };
        let guest = arc.expect(moving, None, arc.0.owner).unwrap();
        let ended = arc.removals();
        arc.remove_machine(crate::invited::Owner::machine(), &mac.host_key_text(), None)
            .unwrap();
        assert!(ended.has_changed().unwrap());
        assert!(arc.device(desk.id).unwrap().removed);
        assert!(arc.device(guest.id).is_none());
        let again = Expect {
            key: mac.host_key_text(),
            name: "m1pro".to_owned(),
            project: ProjectId::new(),
            moves: true,
        };
        let refused = arc.expect(again, None, arc.0.owner).unwrap_err();
        assert_eq!(refused.code, banda_kernel::Code::Forbidden);
        mac.take(crate::invited::Owner::machine(), arc.entries())
            .unwrap();
        assert_eq!(arc.machines().len(), 1);
        assert_eq!(ids(&arc), [phone.id]);
        assert_eq!(mac.machines().len(), 1);
        assert!(mac.machines()[0].here && mac.listed().is_empty());
        // By an ID of its own, no other network's, with its owner's here
        // beside it: what it recorded under that is theirs still.
        let owners = mac.0.owners.borrow().clone();
        assert_eq!(owners[1..], [mac_owner]);
        assert_ne!(owners[0], mac_owner);
        assert!(!arc.0.owners.borrow().contains(&owners[0]));
        let had = arc.entries();
        assert_eq!(
            arc.take(crate::invited::Owner::machine(), mac.entries())
                .unwrap(),
            had
        );
        // Each log the Mac let go of is kept apart, and it may join
        // another network now.
        assert_eq!(asides(&at_mac), 2);
        mac.join(crate::invited::Owner::machine(), other, None)
            .unwrap();
        assert_eq!(mac.machines().len(), 2);
    }

    #[test]
    fn the_devices_a_machine_kept_before_its_network_are_its_first_members() {
        let state = tempfile::tempdir().unwrap();
        let owner = PersonId::new();
        let device = |key: u8, removed_at: Option<i64>| PairedDevice {
            id: DeviceId::new(),
            name: format!("device {key}"),
            kind: DeviceKind::Browser,
            key: URL_SAFE_NO_PAD.encode([key; 32]),
            origin: Some("https://arc.example".to_owned()),
            here: false,
            added_at: i64::from(key),
            added_by: None,
            invited: false,
            removed_at,
            machines: Vec::new(),
            person: None,
            seal: None,
        };
        let window = PairedDevice {
            here: true,
            origin: Some(APP_ORIGIN.to_owned()),
            ..device(1, None)
        };
        let phone = PairedDevice {
            machines: vec![Machine {
                name: "devbox".to_owned(),
                host_key: URL_SAFE_NO_PAD.encode([9u8; 32]),
                door: Some("https://devbox.example.ts.net".to_owned()),
                relay: None,
                device: DeviceId::new(),
            }],
            added_by: Some(window.id),
            invited: true,
            ..device(2, None)
        };
        let gone = device(3, Some(30));
        // Removed, then paired again by the same key: another device.
        let (before, after) = (device(4, Some(40)), device(4, None));
        let kept = [&window, &phone, &gone, &before, &after];
        std::fs::write(
            state.path().join(DEVICES),
            serde_json::to_vec(&kept).unwrap(),
        )
        .unwrap();

        let paired = Paired::open(state.path(), owner).unwrap();
        assert_eq!(
            paired.listed(),
            [window.clone(), phone.clone(), after.clone()]
        );
        assert!(
            paired.device(gone.id).unwrap().removed,
            "told it was removed"
        );
        assert!(paired.device(before.id).unwrap().removed);
        assert!(paired.here(window.id));
        assert!(state.path().join("devices.moved").exists());
        assert!(!state.path().join(DEVICES).exists());

        // Read again from the log, the same.
        let reopened = Paired::open(state.path(), owner).unwrap();
        assert_eq!(reopened.listed(), paired.listed());
        assert_eq!(reopened.device(phone.id).unwrap().person, owner);
    }

    #[test]
    fn a_machine_says_its_logins_in_the_log_once_and_again_in_a_network_it_joins() {
        let (at_arc, at_mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let arc = Paired::open(at_arc.path(), PersonId::new()).unwrap();
        let mac = Paired::open(at_mac.path(), PersonId::new()).unwrap();
        let login = |id: &str| SaidLogin {
            harness: "claude".to_owned(),
            id: id.to_owned(),
            email: Some(format!("{id}@example.com")),
            name: id.to_uppercase(),
            mark: id[..1].to_uppercase(),
            icon: None,
            colour: 1,
            named_at: 0,
        };
        // None held is what the log says already.
        let had = arc.entries().len();
        arc.say_logins(Vec::new()).unwrap();
        assert_eq!(arc.entries().len(), had);
        let held = arc.logins();
        arc.say_logins(vec![login("work"), login("work")]).unwrap();
        arc.say_logins(vec![login("work")]).unwrap();
        assert_eq!(arc.entries().len(), had + 1, "said once, each login once");
        assert!(held.has_changed().unwrap());
        assert_eq!(arc.logins().borrow()[0].logins, [login("work")]);
        assert!(arc.logins().borrow()[0].here);
        // New letters or a colour are no news: told here at once, written
        // with the next change. A new name is said (decision 5).
        let drawn = SaidLogin {
            colour: 3,
            ..login("work")
        };
        arc.say_logins(vec![drawn.clone()]).unwrap();
        assert_eq!(arc.entries().len(), had + 1, "nothing written");
        assert_eq!(arc.logins().borrow()[0].logins, [drawn]);
        let renamed = SaidLogin {
            name: "Work".to_owned(),
            named_at: 5,
            ..login("work")
        };
        arc.say_logins(vec![renamed.clone()]).unwrap();
        assert_eq!(arc.entries().len(), had + 2, "a name is said");
        arc.say_logins(vec![login("work")]).unwrap();

        // The Mac joins arc's network and says what it holds there as it
        // joins; arc reads it by the name it admitted the Mac by.
        mac.say_logins(vec![login("home")]).unwrap();
        let admit = Admit {
            host_key: mac.host_key_text(),
            name: "m1pro".to_owned(),
        };
        let joining = mac
            .join(
                crate::invited::Owner::machine(),
                arc.admit(crate::invited::Owner::machine(), admit, None)
                    .unwrap(),
                None,
            )
            .unwrap();
        let had = mac.entries().len();
        mac.say_logins(vec![login("home")]).unwrap();
        assert_eq!(mac.entries().len(), had, "said as it joined");
        arc.take(crate::invited::Owner::machine(), joining.entries)
            .unwrap();
        let held = arc.logins().borrow().clone();
        assert_eq!(held.len(), 2);
        assert_eq!((&*held[1].machine, held[1].here), ("m1pro", false));
        assert_eq!(held[1].logins, [login("home")]);
        // Said again, all of them: what it said before holds no more.
        mac.say_logins(Vec::new()).unwrap();
        arc.take(crate::invited::Owner::machine(), mac.entries())
            .unwrap();
        assert!(arc.logins().borrow()[1].logins.is_empty());
    }

    #[test]
    fn a_machine_says_where_its_door_is_served_in_the_log_once_and_again_in_a_network_it_joins() {
        let (at_arc, at_mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let arc = Paired::open(at_arc.path(), PersonId::new()).unwrap();
        let mac = Paired::open(at_mac.path(), PersonId::new()).unwrap();
        // Before Tailscale said where, nothing is said.
        let had = arc.entries().len();
        arc.say_doors().unwrap();
        assert_eq!(arc.entries().len(), had);
        // No door served is what the log says already.
        arc.served_at(Vec::new());
        arc.say_doors().unwrap();
        assert_eq!(arc.entries().len(), had);

        let door = |name: &str| format!("https://{name}.example.ts.net");
        arc.served_at(vec![door("b"), door("arc")]);
        arc.say_doors().unwrap();
        arc.say_doors().unwrap();
        assert_eq!(arc.entries().len(), had + 1, "said once");
        assert_eq!(arc.machines()[0].doors, [door("arc"), door("b")]);
        assert!(arc.other_doors().is_empty(), "its own door is no other's");

        // The Mac joins arc's network: what it said in its own log is not
        // in this one, so it says its doors again there.
        mac.served_at(vec![door("m1pro")]);
        mac.say_doors().unwrap();
        let admit = Admit {
            host_key: mac.host_key_text(),
            name: "m1pro".to_owned(),
        };
        let members = arc.0.members.subscribe();
        let joining = mac
            .join(
                crate::invited::Owner::machine(),
                arc.admit(crate::invited::Owner::machine(), admit, None)
                    .unwrap(),
                None,
            )
            .unwrap();
        assert_eq!(mac.machines()[1].doors, [door("m1pro")]);
        let had = mac.entries().len();
        mac.say_doors().unwrap();
        assert_eq!(mac.entries().len(), had, "said as it joined");
        assert_eq!(
            mac.other_doors(),
            ["arc.example.ts.net", "b.example.ts.net"]
        );
        arc.take(crate::invited::Owner::machine(), joining.entries)
            .unwrap();
        assert_eq!(arc.other_doors(), ["m1pro.example.ts.net"]);
        // The members are said anew as a machine comes, and not as a
        // device does.
        assert!(members.has_changed().unwrap());
        let members = arc.0.members.subscribe();
        let phone = URL_SAFE_NO_PAD.encode([9; 32]);
        let phone = arc.add_as(add(&phone, "Phone"), None, arc.0.owner).unwrap();
        assert!(!members.has_changed().unwrap());
        let members = arc.machines();
        assert!(members[0].here && !members[1].here);
        assert_eq!(members[1].doors, [door("m1pro")]);
        // A device of the network reaches its other machines where each
        // says its door is, as the device it is here: nobody handed it
        // them. One handed that is a member is said once, as the log has it.
        let at_mac = Machine {
            name: "m1pro".to_owned(),
            host_key: mac.host_key_text(),
            door: Some(door("m1pro")),
            relay: None,
            device: phone.id,
        };
        assert_eq!(arc.reached(Some(phone.id)), std::slice::from_ref(&at_mac));
        let before = Machine {
            name: "Roma's Mac".to_owned(),
            door: Some(door("old")),
            ..at_mac
        };
        arc.hand(crate::invited::Owner::machine(), phone.id, vec![before])
            .unwrap();
        let reaches = arc.reached(Some(phone.id));
        assert_eq!(reaches.len(), 1);
        let by = (reaches[0].name.as_str(), &reaches[0].door);
        assert_eq!(
            by,
            ("Roma's Mac", &Some(door("m1pro"))),
            "by the name it knows"
        );
        // The network's first has no name another gave it: its door's.
        mac.take(crate::invited::Owner::machine(), arc.entries())
            .unwrap();
        let at_arc = &mac.reached(Some(phone.id))[0];
        assert_eq!(
            (at_arc.name.as_str(), &at_arc.door),
            ("arc", &Some(door("arc")))
        );
        assert!(arc.reached(None).is_empty());
        // Saying its relay and no door, it is reached by its relay, by a
        // name its host key gives.
        let (arc_says, said) = watch::channel(Some("https://relay.example.net".to_owned()));
        let _ = arc.0.relay.set(said);
        arc.served_at(Vec::new());
        arc.say_doors().unwrap();
        mac.take(crate::invited::Owner::machine(), arc.entries())
            .unwrap();
        let at_arc = mac.reached(Some(phone.id)).remove(0);
        assert_eq!(
            at_arc.name,
            format!("machine {}", &arc.host_key_text()[..6])
        );
        assert_eq!(at_arc.door, None);
        assert_eq!(at_arc.relay.as_deref(), Some("https://relay.example.net"));
        arc_says.send_replace(None);
        arc.served_at(vec![door("b"), door("arc")]);
        arc.say_doors().unwrap();
        mac.take(crate::invited::Owner::machine(), arc.entries())
            .unwrap();
        // Its relay is said beside its doors, and a device reaches it by it.
        let (says, relay) = watch::channel(Some("https://relay.example.net".to_owned()));
        let _ = mac.0.relay.set(relay);
        mac.say_doors().unwrap();
        arc.take(crate::invited::Owner::machine(), mac.entries())
            .unwrap();
        let relay = Some("https://relay.example.net".to_owned());
        assert_eq!(arc.machines()[1].relay, relay);
        assert_eq!(arc.reached(Some(phone.id))[0].relay, relay);
        // One it names no more is said so, though Tailscale has said
        // nothing this run: the doors said before stand.
        let doors = mac.0.doors.lock().unwrap().take();
        says.send_replace(None);
        mac.say_doors().unwrap();
        arc.take(crate::invited::Owner::machine(), mac.entries())
            .unwrap();
        assert_eq!(arc.machines()[1].relay, None);
        assert_eq!(arc.machines()[1].doors, [door("m1pro")]);
        *mac.0.doors.lock().unwrap() = doors;

        // Served no more: said, and the page connects there no more.
        mac.served_at(Vec::new());
        mac.say_doors().unwrap();
        arc.take(crate::invited::Owner::machine(), mac.entries())
            .unwrap();
        assert_eq!(arc.other_doors(), ["old.example.ts.net"], "the handed one");
        assert_eq!(arc.reached(Some(phone.id))[0].door, Some(door("old")));
        // One that says its relay alone is reached by it, beside the door
        // it was handed by.
        says.send_replace(relay.clone());
        mac.say_doors().unwrap();
        arc.take(crate::invited::Owner::machine(), mac.entries())
            .unwrap();
        let by_relay = &arc.reached(Some(phone.id))[0];
        assert_eq!(
            (&by_relay.door, &by_relay.relay),
            (&Some(door("old")), &relay)
        );
        says.send_replace(None);
        // A machine removed is no member, and its doors go with it.
        mac.served_at(vec![door("m1pro")]);
        mac.say_doors().unwrap();
        arc.take(crate::invited::Owner::machine(), mac.entries())
            .unwrap();
        let removed = arc.reached(Some(phone.id));
        arc.remove_machine(crate::invited::Owner::machine(), &mac.host_key_text(), None)
            .unwrap();
        assert!(arc.other_doors().is_empty(), "nor is it handed any more");
        assert!(arc.reached(Some(phone.id)).is_empty());
        arc.hand(crate::invited::Owner::machine(), phone.id, removed)
            .unwrap();
        assert!(arc.reached(Some(phone.id)).is_empty(), "nor handed again");
        assert_eq!(arc.machines().len(), 1);
    }

    /// A machine outside the network, as one device was handed it.
    fn outside(name: &str, byte: u8) -> Machine {
        Machine {
            name: name.to_owned(),
            host_key: URL_SAFE_NO_PAD.encode([byte; 32]),
            door: Some(format!("https://{name}.example.ts.net")),
            relay: None,
            device: DeviceId::new(),
        }
    }

    /// What a device was handed is its own, whatever id it has: as its
    /// machine joins a network that knows it by another, it reaches the
    /// same machines, now and as the engine opens again (#3045, 4c). The
    /// file says them by both ids before the log says the new one, so an
    /// engine stopped between the two loses none.
    #[test]
    fn a_device_known_by_another_id_in_the_network_joined_keeps_what_it_was_handed() {
        let ((_at_arc, arc), (at_mac, mac)) = (machine(), machine());
        let owner = crate::invited::Owner::machine;
        let key = URL_SAFE_NO_PAD.encode([9; 32]);
        let there = (arc.add_as(add(&key, "Window"), None, arc.0.owner).unwrap()).id;
        let here = (mac.add_as(add(&key, "Window"), None, mac.0.owner).unwrap()).id;
        assert_ne!(there, here);
        let devbox = outside("devbox", 7);
        mac.hand(owner(), here, vec![devbox.clone()]).unwrap();
        let admit = Admit {
            host_key: mac.host_key_text(),
            name: "m1pro".to_owned(),
        };
        arc.admit(owner(), admit, None).unwrap();
        // A join that stops as it puts its own log aside, with none there:
        // the new log is not written, and the file says both ids already.
        let log = at_mac.path().join(log::FILE);
        let aside = at_mac.path().join("log.aside");
        std::fs::rename(&log, &aside).unwrap();
        assert!(mac.join(owner(), arc.entries(), None).is_err());
        let both = handed::read(&at_mac.path().join(HANDED));
        assert_eq!(
            both,
            [(here, vec![devbox.clone()]), (there, vec![devbox.clone()])]
        );
        std::fs::rename(&aside, &log).unwrap();
        mac.join(owner(), arc.entries(), None).unwrap();
        assert!(
            mac.device(here).is_none(),
            "it is as the network has it now"
        );
        assert!(
            mac.reached(Some(there)).contains(&devbox),
            "and keeps its own"
        );
        drop(mac);
        let again = Paired::open(at_mac.path(), PersonId::new()).unwrap();
        assert!(
            again.reached(Some(there)).contains(&devbox),
            "as it opens again"
        );
    }

    /// Two machines of one network that paired one device while apart know
    /// it by one id as their logs meet, and it keeps what each handed it.
    /// Removed and paired again, it was let go of, and is handed none.
    #[test]
    fn a_device_two_machines_paired_apart_keeps_what_each_handed_it_and_one_removed_does_not() {
        let ((at_arc, arc), (at_mac, mac)) = (machine(), machine());
        let owner = crate::invited::Owner::machine;
        pair(&arc, &mac);
        // Apart, each pairs the phone, and hands it a machine.
        let key = URL_SAFE_NO_PAD.encode([9; 32]);
        let phone = || add(&key, "Phone");
        let (devbox, harbor) = (outside("devbox", 7), outside("harbor", 8));
        let at = |paired: &Paired, machine: &Machine| {
            let id = (paired.add_as(phone(), None, paired.0.owner).unwrap()).id;
            paired.hand(owner(), id, vec![machine.clone()]).unwrap();
            id
        };
        assert_ne!(at(&arc, &devbox), at(&mac, &harbor));
        // Their logs meet.
        let (arcs, macs) = (arc.entries(), mac.entries());
        arc.take(owner(), macs).unwrap();
        mac.take(owner(), arcs).unwrap();
        let of = |paired: &Paired| {
            let mut all = paired.listed().into_iter().filter(|one| one.key == key);
            let one = all.next().expect("the phone, live");
            assert!(all.next().is_none(), "once");
            one
        };
        assert_eq!(of(&arc).id, of(&mac).id);
        assert_eq!(of(&arc).machines, std::slice::from_ref(&devbox));
        assert_eq!(of(&mac).machines, std::slice::from_ref(&harbor));
        for (at, has) in [(&at_arc, &devbox), (&at_mac, &harbor)] {
            let again = Paired::open(at.path(), PersonId::new()).unwrap();
            assert_eq!(of(&again).machines, std::slice::from_ref(has));
        }
        let gone = of(&arc).id;
        arc.remove(owner(), gone, None).unwrap();
        let again = (arc.add_as(back(phone()), None, arc.0.owner)).unwrap();
        assert_ne!(again.id, gone);
        assert!(again.machines.is_empty(), "let go of as it was removed");
        // The removal and the new pairing heard at once let go of it too.
        mac.take(owner(), arc.entries()).unwrap();
        assert_eq!(of(&mac).id, again.id);
        assert!(of(&mac).machines.is_empty(), "and where both are heard");
        // So is one paired here while apart, as another machine removed its
        // key and paired it again: the removal ended what was here.
        let tablet = || back(add(&URL_SAFE_NO_PAD.encode([10; 32]), "Tablet"));
        let pairs = |paired: &Paired| paired.add_as(tablet(), None, paired.0.owner).unwrap().id;
        let first = pairs(&arc);
        arc.remove(owner(), first, None).unwrap();
        let again = pairs(&arc);
        let apart = pairs(&mac);
        mac.hand(owner(), apart, vec![harbor.clone()]).unwrap();
        mac.take(owner(), arc.entries()).unwrap();
        assert!(mac.device(apart).is_none() && mac.device(again).is_some());
        assert!(mac.reached(Some(again)).iter().all(|one| *one != harbor));
    }

    /// Two machines that paired a phone while apart both push to it once
    /// their logs meet, by whichever id stays (#3712); removed and paired
    /// again, it is pushed nothing till it subscribes.
    #[test]
    fn a_device_two_machines_paired_apart_is_pushed_to_by_both_and_one_removed_is_not() {
        let ((at_arc, arc), (at_mac, mac)) = (machine(), machine());
        let owner = crate::invited::Owner::machine;
        pair(&arc, &mac);
        let phone = || add(&URL_SAFE_NO_PAD.encode([9; 32]), "Phone");
        // Where the phone has each push: each subscription has its own key.
        let to_arc = push::tests::subscription("https://arc.example/1");
        let to_mac = push::tests::subscription("https://mac.example/1");
        let subscribes = |paired: &Paired, to: &push::Subscription| {
            let id = (paired.add_as(phone(), None, paired.0.owner).unwrap()).id;
            paired.0.pushes.keep(id, Some(to.clone())).unwrap();
            id
        };
        let (by_arc, by_mac) = (subscribes(&arc, &to_arc), subscribes(&mac, &to_mac));
        let (arcs, macs) = (arc.entries(), mac.entries());
        arc.take(owner(), macs).unwrap();
        mac.take(owner(), arcs).unwrap();
        // One id went, whichever: each pushes by the one that stays alone.
        let stays = [by_arc, by_mac]
            .into_iter()
            .find(|id| arc.device(*id).is_some());
        let stays = stays.expect("one stays");
        assert_eq!(arc.0.pushes.all(), [(stays, to_arc.clone())]);
        assert_eq!(mac.0.pushes.all(), [(stays, to_mac.clone())]);
        for (at, to) in [(&at_arc, &to_arc), (&at_mac, &to_mac)] {
            let again = Paired::open(at.path(), PersonId::new()).unwrap();
            assert_eq!(again.0.pushes.all(), [(stays, to.clone())]);
        }
        // A stop before the pushes followed is made good as it opens.
        let (gone, at, to) = match stays == by_arc {
            true => (by_mac, &at_mac, &to_mac),
            false => (by_arc, &at_arc, &to_arc),
        };
        let pushes = push::Pushes::open(at.path()).unwrap();
        pushes.keep(stays, None).unwrap();
        pushes.keep(gone, Some(to.clone())).unwrap();
        let again = Paired::open(at.path(), PersonId::new()).unwrap();
        assert_eq!(again.0.pushes.all(), [(stays, to.clone())]);
        // The removal and the new pairing heard at once.
        arc.remove(owner(), stays, None).unwrap();
        arc.add_as(back(phone()), None, arc.0.owner).unwrap();
        mac.take(owner(), arc.entries()).unwrap();
        assert_eq!((arc.0.pushes.all(), mac.0.pushes.all()), (vec![], vec![]));

        // Paired by each before the Mac joins arc's network, by arc's id.
        let ((_at_arc, arc), (_at_mac, mac)) = (machine(), machine());
        let (by_arc, by_mac) = (subscribes(&arc, &to_arc), subscribes(&mac, &to_mac));
        assert_ne!(by_arc, by_mac);
        pair(&arc, &mac);
        assert_eq!(mac.0.pushes.all(), [(by_arc, to_mac.clone())]);
        assert_eq!(arc.0.pushes.all(), [(by_arc, to_arc.clone())]);
    }

    /// What a phone keeps here follows its id as two machines' logs meet
    /// (#3712): a subscription said by the id it had before lands under
    /// the one that stays, and the invitations it made go on under it.
    /// Removed, it is refused a subscription, and keeps nothing.
    #[test]
    fn what_a_device_keeps_here_follows_its_id_and_a_removed_one_keeps_nothing() {
        let ((_at_arc, arc), (_at_mac, mac)) = (machine(), machine());
        let owner = crate::invited::Owner::machine;
        pair(&arc, &mac);
        let phone = || add(&URL_SAFE_NO_PAD.encode([9; 32]), "Phone");
        let by_arc = arc.add_as(phone(), None, arc.0.owner).unwrap().id;
        let by_mac = mac.add_as(phone(), None, mac.0.owner).unwrap().id;
        let invites =
            |paired: &Paired, by| (paired.invite(Some(by), paired.0.owner, None, None).unwrap()).0;
        let (made_arc, made_mac) = (invites(&arc, by_arc), invites(&mac, by_mac));
        let (arcs, macs) = (arc.entries(), mac.entries());
        let (ends_arc, ends_mac) = (arc.removals(), mac.removals());
        arc.take(owner(), macs).unwrap();
        mac.take(owner(), arcs).unwrap();
        let stays = [by_arc, by_mac]
            .into_iter()
            .find(|id| arc.device(*id).is_some());
        let stays = stays.expect("one stays");
        let (gone, ends, not) = match stays == by_arc {
            true => (by_mac, &ends_mac, &ends_arc),
            false => (by_arc, &ends_arc, &ends_mac),
        };
        // The id it had before is no device on either machine, and the one
        // that knew it so says a removal: the door ends a session begun by it
        // there. The other says none, so the removal is the lost id's. A
        // call already on its way may still say it (#4685).
        assert_eq!((arc.device(gone), mac.device(gone)), (None, None));
        let said = (ends.has_changed().unwrap(), not.has_changed().unwrap());
        assert_eq!(said, (true, false));
        // A `hello` by it comes in as the device it stands for now, whose
        // own key alone signs for it (#4698).
        for paired in [&arc, &mac] {
            assert_eq!(paired.stands_for(gone), stays);
            assert_eq!(paired.device(stays).map(|one| one.key), Some([9; 32]));
        }
        for (paired, made) in [(&arc, &made_arc), (&mac, &made_mac)] {
            let invitations = paired.0.invitations.lock().unwrap();
            let one = (invitations.iter()).find(|one| one.id == *made);
            assert_eq!(one.expect("kept").holds.by, Some(stays));
        }
        // Said by either id, as a session begun before the logs met says it.
        let to = push::tests::subscription("https://push.example/1");
        for paired in [&arc, &mac] {
            for said in [by_arc, by_mac] {
                paired.keep_push(said, Some(to.clone())).unwrap();
                assert_eq!(paired.0.pushes.all(), [(stays, to.clone())]);
            }
        }
        // An invitation its session made by the id it had before, since.
        invites(&arc, gone);
        arc.remove(owner(), stays, None).unwrap();
        for said in [by_arc, by_mac] {
            arc.keep_push(said, None).unwrap();
            let refused = arc.keep_push(said, Some(to.clone())).unwrap_err();
            assert_eq!(refused.code, banda_kernel::Code::NotFound);
        }
        assert_eq!(arc.0.pushes.all(), []);
        assert!(arc.0.invitations.lock().unwrap().is_empty());
        // Removed, it stands for none by the id it had: its key is told so.
        assert_eq!(arc.stands_for(gone), gone);
        assert!(arc.device(gone).is_none() && arc.removed_keys().contains(&[9; 32]));
    }

    /// A window that counts at its own machine alone, paired by a code
    /// after, is the network's by another id, and keeps what it was handed.
    #[test]
    fn a_window_paired_by_a_code_after_its_own_machine_paired_it_keeps_what_it_was_handed() {
        let (state, paired) = machine();
        let owner = crate::invited::Owner::machine;
        let key = URL_SAFE_NO_PAD.encode([9; 32]);
        let pairs = |here: bool| {
            let add = Add {
                here,
                ..add(&key, "Window")
            };
            paired.add_as(add, None, paired.0.owner).unwrap().id
        };
        let first = pairs(true);
        paired.remove(owner(), first, None).unwrap();
        let alone = pairs(true);
        let devbox = outside("devbox", 7);
        paired.hand(owner(), alone, vec![devbox.clone()]).unwrap();
        let by_code = pairs(false);
        assert_ne!(by_code, alone);
        let its_own = std::slice::from_ref(&devbox);
        assert_eq!(paired.reached(Some(by_code)), its_own);
        let again = Paired::open(state.path(), PersonId::new()).unwrap();
        assert_eq!(again.reached(Some(by_code)), its_own);
        // Nor does it lose it in a network that knows the window by no
        // other id, whose log says nothing of the one it was handed by.
        let (_at_arc, arc) = machine();
        pair(&arc, &again);
        let joined = Paired::open(state.path(), PersonId::new()).unwrap();
        assert!(joined.reached(Some(by_code)).contains(&devbox));
        // Removed, the file says nothing of it under any id.
        joined.remove(owner(), by_code, None).unwrap();
        assert!(handed::read(&state.path().join(HANDED)).is_empty());
    }

    /// #3352: Add pairs the window at the new machine and hands it, then
    /// admits it here. Where the new machine missed the rest, it is a
    /// member here that never let this machine's devices in, so its door
    /// knows the window only as the device it paired there: the window
    /// reaches it as that one. Handed an id that machine never paired, the
    /// window reaches it as that one, which its door refuses as before.
    #[test]
    fn a_member_that_never_let_the_devices_in_is_reached_as_the_device_it_paired() {
        use banda_kernel::devices::Devices as _;
        let (at_arc, at_mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let arc = Paired::open(at_arc.path(), PersonId::new()).unwrap();
        let mac = Paired::open(at_mac.path(), PersonId::new()).unwrap();
        let owner = crate::invited::Owner::machine;
        let key = URL_SAFE_NO_PAD.encode([9; 32]);
        let here = arc.add_as(add(&key, "Window"), None, arc.0.owner).unwrap();
        let there = mac.add_as(add(&key, "Window"), None, mac.0.owner).unwrap();
        let handed = Machine {
            name: "m1pro".to_owned(),
            host_key: mac.host_key_text(),
            door: None,
            relay: Some("https://relay.example.net".to_owned()),
            device: there.id,
        };
        arc.hand(owner(), here.id, vec![handed.clone()]).unwrap();
        let admit = Admit {
            host_key: mac.host_key_text(),
            name: "m1pro".to_owned(),
        };
        arc.admit(owner(), admit, None).unwrap();
        assert!(
            (arc.machines().iter()).any(|one| one.host_key == mac.host_key_text()),
            "a member here, and it never joined"
        );
        let reached = arc.reached(Some(here.id));
        assert_eq!(reached.len(), 1);
        assert_eq!(reached[0].device, there.id, "as it paired the window");
        assert!(mac.device(there.id).is_some(), "which its door knows");
        assert!(mac.device(here.id).is_none(), "not as the window is here");
        let never = DeviceId::new();
        let wrong = Machine {
            device: never,
            ..handed
        };
        arc.hand(owner(), here.id, vec![wrong.clone()]).unwrap();
        assert_eq!(arc.reached(Some(here.id))[0].device, never);
        assert!(mac.device(never).is_none(), "refused there as before");
        // Once it joins, it has the window as the network does, and says
        // its roads: reached so, whatever it was handed before.
        mac.served_at(vec!["https://m1pro.example.ts.net".to_owned()]);
        let joining = mac.join(owner(), arc.entries(), None).unwrap();
        arc.take(owner(), joining.entries).unwrap();
        assert!(
            mac.device(here.id).is_some(),
            "the window, as the network has it"
        );
        assert!(mac.device(there.id).is_none(), "as it paired it no more");
        arc.hand(owner(), here.id, vec![wrong]).unwrap();
        assert_eq!(arc.reached(Some(here.id))[0].device, here.id);
    }

    #[test]
    fn a_device_is_handed_the_other_machines_and_the_page_may_connect_to_their_doors() {
        let state = tempfile::tempdir().unwrap();
        let paired = Paired::open(state.path(), PersonId::new()).unwrap();
        let key = URL_SAFE_NO_PAD.encode([7; 32]);
        let phone = paired
            .add_as(add(&key, "iPhone"), None, paired.0.owner)
            .unwrap();
        let machine = |name: &str, door: &str| Machine {
            name: name.to_owned(),
            host_key: URL_SAFE_NO_PAD.encode([name.len() as u8; 32]),
            door: Some(door.to_owned()),
            relay: None,
            device: DeviceId::new(),
        };
        let devbox = machine("devbox", "https://devbox.example.ts.net");
        let mac = machine("M1PRO", "https://m1pro.example.ts.net:8443");
        let handed = paired
            .hand(
                crate::invited::Owner::machine(),
                phone.id,
                vec![devbox.clone(), mac.clone()],
            )
            .unwrap();
        assert_eq!(handed.machines, [devbox.clone(), mac.clone()]);
        // The device reads them as its own; a program on the machine has none.
        assert_eq!(paired.reached(Some(phone.id)).len(), 2);
        assert!(paired.reached(None).is_empty());
        assert!(paired.reached(Some(DeviceId::new())).is_empty());
        assert_eq!(
            paired.other_doors(),
            ["devbox.example.ts.net", "m1pro.example.ts.net:8443"]
        );
        // Kept: an engine that starts again reads them.
        let again = Paired::open(state.path(), PersonId::new()).unwrap();
        assert_eq!(again.listed()[0].machines.len(), 2);
        // Handed again, a machine is as handed now, and those not handed
        // now stay: a window hands only the machines it reaches.
        let moved = machine("devbox", "https://devbox.example.ts.net:8443");
        paired
            .hand(crate::invited::Owner::machine(), phone.id, vec![moved])
            .unwrap();
        assert_eq!(
            paired.other_doors(),
            ["devbox.example.ts.net:8443", "m1pro.example.ts.net:8443"]
        );
        // Handed again as it is, nothing moves: the oldest stays first.
        let order = || {
            paired.listed()[0]
                .machines
                .iter()
                .map(|one| one.name.clone())
                .collect::<Vec<_>>()
        };
        assert_eq!(order(), ["M1PRO", "devbox"]);
        paired
            .hand(crate::invited::Owner::machine(), phone.id, vec![mac])
            .unwrap();
        assert_eq!(order(), ["M1PRO", "devbox"]);
        // With the relay it says, kept as its origin, which a hand with
        // none forgets; one that is no relay's address is refused.
        let relayed = Machine {
            relay: Some("HTTPS://Relay.Example.net/".to_owned()),
            ..machine("devbox", "https://devbox.example.ts.net:8443")
        };
        let hand = |machine: &Machine| {
            paired.hand(
                crate::invited::Owner::machine(),
                phone.id,
                vec![machine.clone()],
            )
        };
        hand(&relayed).unwrap();
        let devbox_now = || {
            paired
                .reached(Some(phone.id))
                .into_iter()
                .find(|one| one.name == "devbox")
        };
        let origin = Some("https://relay.example.net".to_owned());
        assert_eq!(devbox_now().unwrap().relay, origin);
        let bad = Machine {
            relay: Some("ftp://relay.example.net".to_owned()),
            ..relayed.clone()
        };
        assert!(hand(&bad).unwrap_err().message.contains("relay"));
        let long = Machine {
            relay: Some(format!("https://{}.net", "r".repeat(ORIGIN_MOST))),
            ..relayed.clone()
        };
        assert!(hand(&long).unwrap_err().message.contains("relay"));
        assert_eq!(devbox_now().unwrap().relay, origin);
        hand(&Machine {
            relay: None,
            ..relayed
        })
        .unwrap();
        assert_eq!(devbox_now().unwrap().relay, None);
        // Handed by its relay alone, a machine is reached so, and its
        // door is no road for the page; one with neither is refused.
        let away = Machine {
            door: None,
            relay: Some("https://relay.example.net".to_owned()),
            ..machine("away", "https://unused.example.ts.net")
        };
        hand(&away).unwrap();
        let reached = paired.reached(Some(phone.id));
        let found = reached.iter().find(|one| one.name == "away").unwrap();
        assert_eq!((&found.door, &found.relay), (&None, &away.relay));
        assert!(
            !paired
                .other_doors()
                .iter()
                .any(|door| door.contains("unused"))
        );
        let neither = Machine {
            relay: None,
            ..away
        };
        assert!(hand(&neither).unwrap_err().message.contains("relay"));
        // Past the most, one more is refused in words, and none it had
        // is let go of.
        let had = order().len();
        let many: Vec<Machine> = (0..MACHINES_MOST)
            .map(|at| Machine {
                host_key: URL_SAFE_NO_PAD.encode([100 + at as u8; 32]),
                ..machine("m", &format!("https://m{at}.example.ts.net"))
            })
            .collect();
        let over = paired.hand(crate::invited::Owner::machine(), phone.id, many.clone());
        assert!(over.unwrap_err().message.contains("remove one"));
        assert_eq!(order().len(), had);
        let full = paired
            .hand(
                crate::invited::Owner::machine(),
                phone.id,
                many[..MACHINES_MOST - had].to_vec(),
            )
            .unwrap();
        assert_eq!(full.machines.len(), MACHINES_MOST);
        assert_eq!(order()[0], "M1PRO", "the oldest stays");
        assert!(hand(&many[MACHINES_MOST - had]).is_err());
        // Full, one it has is still handed anew beside one refused, and
        // one it has, handed again, is no more.
        let moved = Machine {
            door: Some("https://m0.moved.ts.net".to_owned()),
            ..many[0].clone()
        };
        let beside = paired.hand(
            crate::invited::Owner::machine(),
            phone.id,
            vec![moved.clone(), many[MACHINES_MOST - had].clone()],
        );
        assert!(beside.unwrap_err().message.contains("remove one"));
        assert!(paired.listed()[0].machines.contains(&moved));
        assert_eq!(order().len(), MACHINES_MOST);
        hand(&many[0]).unwrap();
        // A door that is no plain https address goes into no policy.
        for door in [
            "http://devbox.example.ts.net",
            "https://devbox.example.ts.net/ws",
            "https://*.ts.net",
            "https://a b; script-src *",
            "https://devbox:0",
            "https://",
        ] {
            let refused = paired.hand(
                crate::invited::Owner::machine(),
                phone.id,
                vec![machine("devbox", door)],
            );
            assert!(refused.is_err(), "{door}");
        }
        // Let go of, a machine is reached no more, and kept so; one not
        // handed is let go already.
        let first = many[0].clone();
        let kept = paired.0.kept.subscribe();
        let let_go = paired
            .unhand(crate::invited::Owner::machine(), phone.id, &first.host_key)
            .unwrap();
        assert_eq!(let_go.machines.len(), MACHINES_MOST - 1);
        assert!(kept.has_changed().unwrap(), "said to who hears it");
        assert!(
            !paired
                .other_doors()
                .contains(&"m0.example.ts.net".to_owned())
        );
        let again = Paired::open(state.path(), PersonId::new()).unwrap();
        assert_eq!(again.listed()[0].machines.len(), MACHINES_MOST - 1);
        let kept = paired.0.kept.subscribe();
        paired
            .unhand(crate::invited::Owner::machine(), phone.id, &first.host_key)
            .unwrap();
        assert!(!kept.has_changed().unwrap(), "nothing written");
        assert!(
            paired
                .unhand(
                    crate::invited::Owner::machine(),
                    DeviceId::new(),
                    &first.host_key
                )
                .is_err()
        );
        assert!(
            paired
                .unhand(crate::invited::Owner::machine(), phone.id, "devbox")
                .is_err(),
            "no host key"
        );
        // A device removed hands nothing on, and is handed nothing.
        paired
            .remove(crate::invited::Owner::machine(), phone.id, None)
            .unwrap();
        assert!(paired.reached(Some(phone.id)).is_empty());
        assert!(paired.other_doors().is_empty());
        assert!(
            paired
                .hand(crate::invited::Owner::machine(), phone.id, Vec::new())
                .is_err()
        );
    }

    /// A machine of the network is a device at this door by its host
    /// key alone (ADR 0164, decision 6): the same for the same key, no
    /// other machine's, and for no longer than it signs for the network.
    #[test]
    fn a_machine_of_the_network_is_a_guest_at_the_door_by_its_host_key() {
        let dir = tempfile::tempdir().unwrap();
        let paired = Paired::open(dir.path(), PersonId::new()).unwrap();
        let own = DeviceId::of_machine(&paired.host_key_text());
        assert_eq!(own, DeviceId::of_machine(&paired.host_key_text()));
        // Its own key is no other machine's.
        assert!(paired.device(own).is_none());

        let (other, _) = host::key(&dir.path().join("other")).unwrap();
        let key = URL_SAFE_NO_PAD.encode(other.public_key());
        let id = DeviceId::of_machine(&key);
        assert_ne!(id, own);
        assert!(paired.device(id).is_none());
        let admit = Admit {
            host_key: key.clone(),
            name: "m1pro".to_owned(),
        };
        paired
            .admit(crate::invited::Owner::machine(), admit, None)
            .unwrap();
        let known = paired.device(id).expect("a machine of the network");
        assert_eq!(known.key.as_slice(), other.public_key().as_ref());
        let guest = known.guest.expect("it comes as a guest");
        assert_eq!(guest.project, paired.0.nowhere);
        assert!(guest.until <= now_ms() + MEETS_FOR);
        assert_eq!(paired.meets(id), Some(key.clone()));

        // Removed, it is a stranger at once: no guest, and no meeting.
        paired
            .remove_machine(crate::invited::Owner::machine(), &key, None)
            .unwrap();
        assert!(paired.device(id).is_none());
        assert!(paired.meets(id).is_none());
        assert!(!paired.comes(other.public_key().as_ref().try_into().unwrap()));
    }

    #[test]
    fn a_program_on_the_machine_names_the_device_whose_machines_it_asks_and_a_device_only_itself() {
        let (phone, other) = (DeviceId::new(), DeviceId::new());
        assert_eq!(reaching(Some(phone), None).unwrap(), Asks::Device(phone));
        assert_eq!(
            reaching(Some(phone), Some(phone)).unwrap(),
            Asks::Device(phone)
        );
        assert_eq!(
            reaching(None, Some(phone)).unwrap(),
            Asks::Program(Some(phone))
        );
        assert_eq!(reaching(None, None).unwrap(), Asks::Program(None));
        let refused = reaching(Some(phone), Some(other)).unwrap_err();
        assert_eq!(refused.code, banda_kernel::Code::Forbidden, "{refused:?}");
    }

    /// `asking`, with the proof that it holds the invitation of `secret`.
    pub(crate) fn holding(asking: Asking, secret: &str) -> Asking {
        let secret = URL_SAFE_NO_PAD.decode(secret).unwrap();
        let secret = hmac::Key::new(hmac::HMAC_SHA256, &secret);
        let key = URL_SAFE_NO_PAD.encode(asking.key);
        let said = devices::invited_message(&asking.nonce, &key);
        let proof = URL_SAFE_NO_PAD.encode(hmac::sign(&secret, said.as_bytes()));
        Asking {
            invited: Some(proof),
            ..asking
        }
    }

    #[tokio::test]
    async fn a_members_devices_are_kept_apart_from_the_network_and_act_as_them_across_a_restart() {
        let state = tempfile::tempdir().unwrap();
        let owner = PersonId::new();
        let paired = Paired::open(state.path(), owner).unwrap();
        let came = |asking: Asking| {
            let answer = bare(paired.ask(asking));
            async move { answer.await.unwrap().unwrap() }
        };
        let in_log = |paired: &Paired, device: DeviceId| {
            let log = paired.0.log.lock().unwrap();
            (log.read().devices.iter()).any(|one| one.device.id == device)
        };

        // The owner's invitation with a role brings a Person new here,
        // whose ID the engine makes: the kernel takes them in.
        let (_, secret, _) = paired
            .invite(None, owner, Some(Role::Member), Some("Ann".into()))
            .unwrap();
        let phone = came(holding(asking(1, "Ann's phone", "AAAA-0001"), &secret)).await;
        let ann = phone.member.expect("a new member");
        assert_eq!(
            (ann.role, phone.by, ann.name.as_deref()),
            (Role::Member, Some(owner), Some("Ann"))
        );
        assert_ne!(ann.person, owner);
        assert_eq!(paired.device(phone.device).unwrap().person, ann.person);
        // Her device is not in the network's log, the owner's own network.
        assert!(!in_log(&paired, phone.device));

        // Her own invitation, with no role, lets in a device of hers.
        let (_, secret, _) = (paired.invite(Some(phone.device), ann.person, None, None)).unwrap();
        let laptop = came(holding(asking(2, "Ann's laptop", "AAAA-0002"), &secret)).await;
        assert_eq!((laptop.by, laptop.member), (Some(ann.person), None));
        assert_eq!(paired.device(laptop.device).unwrap().person, ann.person);
        assert!(!in_log(&paired, laptop.device));
        // Asked again with no invitation, it is told who it is here.
        let again = came(asking(2, "Ann's laptop", "AAAA-0003")).await;
        assert_eq!((again.device, again.by), (laptop.device, None));

        // The owner's own, with no role, is the network's, as before.
        let (_, secret, _) = paired.invite(None, owner, None, None).unwrap();
        let tablet = came(holding(asking(3, "Roma's tablet", "AAAA-0004"), &secret)).await;
        assert_eq!(tablet.member, None);
        assert_eq!(paired.device(tablet.device).unwrap().person, owner);
        assert!(in_log(&paired, tablet.device));
        // The network's devices are the owner's alone; Settings says hers
        // beside them.
        let ids = |devices: Vec<PairedDevice>| devices.iter().map(|one| one.id).collect::<Vec<_>>();
        assert_eq!(ids(paired.listed()), [tablet.device]);
        assert_eq!(ids(paired.listed_apart()), [phone.device, laptop.device]);
        // Her phone takes her pushes, and none of the owner's.
        let push = |endpoint| Some(crate::push::tests::subscription(endpoint));
        (paired
            .0
            .pushes
            .keep(phone.device, push("https://push.example/ann")))
        .unwrap();
        (paired
            .0
            .pushes
            .keep(tablet.device, push("https://push.example/roma")))
        .unwrap();
        let pushed = paired.pushed();
        assert_eq!(pushed[&owner], [tablet.device]);
        assert_eq!(pushed[&ann.person], [phone.device]);
        // A key a member's device has is paired as no other.
        let taken = paired.add_as(
            add(&URL_SAFE_NO_PAD.encode([1u8; 32]), "Not hers"),
            None,
            paired.0.owner,
        );
        assert_eq!(taken.unwrap_err().code, banda_kernel::Code::Conflict);

        // Removed, her laptop is told so and its sessions end.
        let mut removals = paired.removals();
        removals.borrow_and_update();
        paired.remove_apart(laptop.device, None).unwrap();
        assert!(removals.has_changed().unwrap());
        assert!(paired.device(laptop.device).unwrap().removed);
        assert!(!paired.comes(&[2u8; 32]));

        // Kept: an engine that starts again has them as they were.
        drop(paired);
        let reopened = Paired::open(state.path(), owner).unwrap();
        assert_eq!(reopened.device(phone.device).unwrap().person, ann.person);
        assert!(reopened.device(laptop.device).unwrap().removed);
        assert_eq!(ids(reopened.listed()), [tablet.device]);
        assert_eq!(ids(reopened.listed_apart()), [phone.device]);
        assert_eq!(reopened.listed_apart()[0].person, Some(ann.person));

        // Taken out of the members, she loses her phone here, and the
        // invitation she made lets in no one.
        let (_, secret, _) = (reopened.invite(Some(phone.device), ann.person, None, None)).unwrap();
        reopened.members_now(&BTreeSet::from([owner])).unwrap();
        assert!(reopened.device(phone.device).unwrap().removed);
        assert!(reopened.listed_apart().is_empty());
        let asked = reopened.ask(holding(asking(5, "Ann's other", "AAAA-0005"), &secret));
        assert_eq!(asked.err().unwrap().code, banda_kernel::Code::Forbidden);
    }

    #[tokio::test]
    async fn another_admin_pairs_a_device_as_their_own_and_a_member_not_let_in_frees_the_invitation()
     {
        let state = tempfile::tempdir().unwrap();
        let owner = PersonId::new();
        let paired = Paired::open(state.path(), owner).unwrap();

        // An admin who is not the owner pairs by key a device of theirs,
        // apart from the owner's network.
        let bob = PersonId::new();
        let key = URL_SAFE_NO_PAD.encode([7u8; 32]);
        let bobs = paired.add_as(add(&key, "Bob's phone"), None, bob).unwrap();
        assert_eq!(bobs.person, Some(bob));
        assert!(paired.listed().is_empty());
        assert_eq!(paired.listed_apart().len(), 1);

        // A member the door did not take in after all: their device's
        // record goes, and the invitation waits for it again.
        let (_, secret, _) = paired
            .invite(None, owner, Some(Role::Member), Some("Ann".into()))
            .unwrap();
        let carol = asking(8, "Carol's phone", "AAAA-0008");
        let answer = bare(paired.ask(holding(carol.clone(), &secret)));
        let came = answer.await.unwrap().unwrap();
        // Told the members before the kernel took her in, her device stays.
        paired.members_now(&BTreeSet::from([owner])).unwrap();
        assert!(paired.device(came.device).is_some_and(|one| !one.removed));
        paired.unpaired(came.device);
        assert!(paired.device(came.device).is_none());
        assert!(!paired.comes(&[8u8; 32]));
        let answer = bare(paired.ask(holding(carol, &secret)));
        assert!(answer.await.unwrap().unwrap().member.is_some());
    }

    /// What a machine says in the log it says of itself: gone to another
    /// network, it takes no other machine's ID along, so none of the
    /// Person who had it before reaches the next one's machines (#5215).
    /// The ID of each network it began itself is its owner's too.
    #[test]
    fn a_machine_takes_its_own_owners_ids_alone_to_another_network() {
        let [(_a, arc), (_b, mac), (_c, devbox)] = [(); 3].map(|()| machine());
        let [on_arc, on_mac, on_devbox] = [&arc, &mac, &devbox].map(|one| one.0.owner);
        let goes_by = |one: &Paired| one.whose_network().borrow().clone();
        pair(&arc, &mac);
        (arc.remove_machine(Owner::machine(), &mac.host_key_text(), None)).unwrap();
        mac.take(Owner::machine(), arc.entries()).unwrap();
        // The one that stays keeps what was said; the one removed begins
        // anew by a new ID, with its own beside it.
        assert_eq!(goes_by(&arc), [on_arc, on_mac]);
        let anew = goes_by(&mac);
        assert_eq!(anew[1..], [on_mac]);
        assert!(![on_arc, on_mac].contains(&anew[0]));

        pair(&devbox, &arc);
        assert_eq!(goes_by(&arc), [on_devbox, on_arc]);
        assert_eq!(goes_by(&devbox), [on_devbox, on_arc]);

        pair(&devbox, &mac);
        assert_eq!(goes_by(&mac), [on_devbox, on_arc, on_mac, anew[0]]);
        assert_eq!(goes_by(&devbox), goes_by(&mac));
        // Removed once more, it keeps both of its own.
        (devbox.remove_machine(Owner::machine(), &mac.host_key_text(), None)).unwrap();
        mac.take(Owner::machine(), devbox.entries()).unwrap();
        assert_eq!(goes_by(&mac)[1..], [on_mac, anew[0]]);
        assert!(!goes_by(&devbox).contains(&goes_by(&mac)[0]));

        // By one that never took what it said there, too.
        let (_d, pi) = machine();
        let second = goes_by(&mac)[0];
        let admit = Admit {
            host_key: mac.host_key_text(),
            name: "m1pro".to_owned(),
        };
        let admitted = pi.admit(Owner::machine(), admit, None).unwrap();
        mac.join(Owner::machine(), admitted, None).unwrap();
        (pi.remove_machine(Owner::machine(), &mac.host_key_text(), None)).unwrap();
        mac.take(Owner::machine(), pi.entries()).unwrap();
        assert_eq!(goes_by(&pi), [pi.0.owner]);
        assert_eq!(goes_by(&mac)[1..], [on_mac, second, anew[0]]);
    }

    /// A machine whose disk refuses the log it begins anew keeps the one it
    /// has, with one copy of it however often it is told, and begins as it
    /// is told again.
    #[test]
    fn a_machine_that_could_not_keep_its_new_log_tries_again() {
        let [(_a, arc), (at_mac, mac)] = [(); 2].map(|()| machine());
        let on_mac = mac.0.owner;
        pair(&mac, &arc);
        (arc.remove_machine(Owner::machine(), &mac.host_key_text(), None)).unwrap();
        let left = || {
            (std::fs::read_dir(at_mac.path()).unwrap())
                .filter(|one| one.as_ref().unwrap().path().extension() == Some("left".as_ref()))
                .count()
        };
        let had = left();
        // A folder where the file is written first.
        let taken = at_mac.path().join(log::FILE).with_extension("new");
        std::fs::create_dir(&taken).unwrap();
        for _ in 0..2 {
            assert!(mac.take(Owner::machine(), arc.entries()).is_err());
            assert_eq!(left(), had + 1);
            assert_eq!(mac.machines().len(), 2);
        }
        std::fs::remove_dir(&taken).unwrap();
        mac.take(Owner::machine(), arc.entries()).unwrap();
        assert_eq!(left(), had + 1);
        assert_eq!(mac.machines().len(), 1);
        assert_eq!(mac.whose_network().borrow()[1..], [on_mac]);
    }

    /// ADR 0179, decisions 8 and 19: a machine that joins keeps the
    /// PersonId it minted, and each reads the network's Person from the
    /// log, by every ID they go by (#5215).
    #[tokio::test]
    async fn two_machines_of_one_network_read_one_person_and_a_members_device_is_not_it() {
        let (at_arc, at_mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let (on_arc, on_mac) = (PersonId::new(), PersonId::new());
        let arc = Paired::open(at_arc.path(), on_arc).unwrap();
        let mac = Paired::open(at_mac.path(), on_mac).unwrap();
        let network = mac.whose_network();
        assert_eq!(*network.borrow(), [on_mac]);

        let admit = Admit {
            host_key: mac.host_key_text(),
            name: "m1pro".to_owned(),
        };
        let admitted = arc.admit(Owner::machine(), admit, None).unwrap();
        let joining = mac.join(Owner::machine(), admitted, None).unwrap();
        arc.take(Owner::machine(), joining.entries).unwrap();
        assert!(network.has_changed().unwrap());
        assert_eq!(*arc.whose_network().borrow(), [on_arc, on_mac]);
        assert_eq!(*network.borrow(), [on_arc, on_mac]);
        assert_eq!(mac.0.owner, on_mac, "its own ID stays");
        // Said once: a machine that starts again says nothing anew, and one
        // that joined before a machine said it says it then.
        let mut said = mac.entries();
        let again = Paired::open(at_mac.path(), on_mac).unwrap();
        assert_eq!(again.entries(), said);
        assert!(said.pop().unwrap().body.contains(&on_mac.to_string()));
        keep_json(&at_mac.path().join(log::FILE), &said).unwrap();
        let again = Paired::open(at_mac.path(), on_mac).unwrap();
        assert_eq!(*again.whose_network().borrow(), [on_arc, on_mac]);
        let read = log::Log::open(at_mac.path(), &mac.host_key_text()).unwrap();
        assert_eq!(read.unwrap().read().owners, [on_arc, on_mac], "and kept");
        // A later meeting changes it not.
        mac.take(Owner::machine(), arc.entries()).unwrap();
        arc.take(Owner::machine(), mac.entries()).unwrap();
        assert_eq!(*mac.whose_network().borrow(), [on_arc, on_mac]);

        // A member's device acts as the member, never as the network's
        // Person.
        let (_, secret, _) = arc
            .invite(None, on_arc, Some(Role::Member), Some("Ann".into()))
            .unwrap();
        let answer = bare(arc.ask(holding(asking(8, "Ann's phone", "AAAA-0008"), &secret)));
        let came = answer.await.unwrap().unwrap();
        let ann = came.member.unwrap().person;
        assert_ne!(ann, on_arc);
        assert_eq!(arc.device(came.device).unwrap().person, ann);
        assert_eq!(*arc.whose_network().borrow(), [on_arc, on_mac]);
    }

    #[test]
    fn a_window_removed_for_the_network_lives_on_its_own_machine_and_is_refused_elsewhere_until_a_code_pairs_it()
     {
        let (at_arc, at_mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let arc = Paired::open(at_arc.path(), PersonId::new()).unwrap();
        let mac = Paired::open(at_mac.path(), PersonId::new()).unwrap();
        let admit = Admit {
            host_key: mac.host_key_text(),
            name: "m1pro".to_owned(),
        };
        let admitted = arc.admit(Owner::machine(), admit, None).unwrap();
        let joining = mac.join(Owner::machine(), admitted, None).unwrap();
        arc.take(Owner::machine(), joining.entries).unwrap();
        let meet = || {
            mac.take(Owner::machine(), arc.entries()).unwrap();
            arc.take(Owner::machine(), mac.entries()).unwrap();
        };
        // The Mac's own window, as its main pairs it at each start.
        let key = URL_SAFE_NO_PAD.encode([5; 32]);
        let window = || Add {
            kind: DeviceKind::Desktop,
            origin: Some(APP_ORIGIN.to_owned()),
            here: true,
            ..add(&key, "Roma's Mac")
        };
        let first = mac.add_as(window(), None, mac.0.owner).unwrap().id;
        meet();
        // Removed on arc for the network, the Mac's too.
        arc.remove(Owner::machine(), first, None).unwrap();
        meet();
        assert!(mac.device(first).unwrap().removed);
        // Its main pairs it again at once: it lives on the Mac, and arc
        // still says it was removed, by its new ID and by its key alone.
        let again = mac.add_as(window(), None, mac.0.owner).unwrap().id;
        meet();
        assert!(!mac.device(again).unwrap().removed);
        assert!(arc.device(again).unwrap().removed);
        assert!(arc.listed().iter().all(|one| one.key != key));
        assert_eq!(arc.removed_keys(), [[5; 32]]);
        // A start of the Mac's again changes nothing.
        let mac = Paired::open(at_mac.path(), PersonId::new()).unwrap();
        let meet = || {
            mac.take(Owner::machine(), arc.entries()).unwrap();
            arc.take(Owner::machine(), mac.entries()).unwrap();
        };
        assert_eq!(mac.add_as(window(), None, mac.0.owner).unwrap().id, again);
        assert!(!mac.device(again).unwrap().removed);
        // Paired by the Person at arc's door, it is the network's again,
        // and the Mac's own gives way to it.
        let coded = Add {
            here: false,
            again: true,
            ..window()
        };
        let back = arc.add_as(coded, None, arc.0.owner).unwrap().id;
        mac.take(Owner::machine(), arc.entries()).unwrap();
        assert!(!arc.device(back).unwrap().removed);
        assert!(!mac.device(back).unwrap().removed);
        assert!(mac.device(again).unwrap().removed);
        // And the Mac's main finds it its own window there; its key is no
        // removed one now.
        assert_eq!(mac.add_as(window(), None, mac.0.owner).unwrap().id, back);
        assert!(arc.removed_keys().is_empty());

        // Paired with a code at the Mac's own door, one its main paired
        // again there is the network's too.
        arc.remove(Owner::machine(), back, None).unwrap();
        meet();
        let alone = mac.add_as(window(), None, mac.0.owner).unwrap().id;
        let coded = Add {
            here: false,
            ..window()
        };
        let back = mac.add_as(coded, None, mac.0.owner).unwrap().id;
        assert_ne!(back, alone);
        meet();
        assert!(!arc.device(back).unwrap().removed);
        assert!(mac.device(alone).unwrap().removed);
    }

    #[test]
    fn a_members_devices_file_that_does_not_read_is_put_aside_not_written_over() {
        let state = tempfile::tempdir().unwrap();
        let file = state.path().join("members-devices.json");
        std::fs::write(&file, b"{ not json").unwrap();
        let paired = Paired::open(state.path(), PersonId::new()).unwrap();
        assert!(paired.listed_apart().is_empty());
        assert!(!file.exists());
        let aside = std::fs::read_dir(state.path()).unwrap().flatten();
        let aside: Vec<_> = aside
            .map(|one| one.file_name().to_string_lossy().into_owned())
            .collect();
        assert!(
            aside.contains(&"members-devices.unread".to_owned()),
            "{aside:?}"
        );
    }
}
