//! The door (ADR 0124): where one of the Person's devices comes into this
//! engine by its own key, over any pipe: loopback, a tailnet, an ssh
//! tunnel. It is a second way in beside the API ([`crate::api`]), which
//! stays for the programs on this machine, the CLI and the Agents, with
//! the owner's secret and their passes. The door takes neither: it has no
//! owner branch and no fallback to passes (ADR 0123, decision 1), so
//! nothing a network carries reaches the owner's secret.
//!
//! Both ends prove a key on each connection, and no session token is kept:
//!
//! 1. The door speaks first: a `challenge` with a nonce of its own, the
//!    host key, the time and the protocols it speaks, signed by the host
//!    key.
//! 2. The client answers `hello` with the range of protocols it speaks,
//!    its device's ID, a nonce of its own, and its device key's signature
//!    over the door's nonce, the host key, the origin its page came from
//!    and its own nonce. The door's nonce is used once, so a `hello` heard
//!    on one connection opens no other; the host key keeps it from being
//!    carried to another machine; the origin keeps a page elsewhere from
//!    using the device's key.
//! 3. The door answers `welcome`, as the API does, with the protocol it
//!    picked, the host key, the device, and the host key's signature over
//!    the client's nonce: a pipe that only repeats an old challenge cannot
//!    make it, so none poses as this machine. Or it says `goodbye`:
//!    `forbidden` to a `hello` that does not prove a device this machine
//!    knows; to one that does, `revoked` when the machine removed the
//!    device, and `protocol` where the ranges do not meet. A `goodbye` to
//!    a `hello`, and the one that ends a session, is signed by the host
//!    key too, over that `hello` as the door heard it and the reason: a
//!    pipe that changed the `hello` on its way gets a `goodbye` its
//!    client does not take for the machine's word, and a device forgets
//!    a key or pairs again only on that word.
//!
//! A device this machine has not paired asks to be, in place of `hello`
//! (decision 6): `ask`, with its public key, the name the Person reads it
//! by and its kind, signed by that key so no one asks in another's name.
//! It is the door's one frame that needs no pairing. The door answers
//! `asked` with a short code, made from the key and the door's nonce,
//! which both screens show, and keeps the connection until a device that
//! is the Person here allows it, `paired`, signed by the host key, or
//! refuses it, or its time is out, `goodbye`. Paired, it comes in again
//! with `hello`. The engine keeps the askings ([`Devices::ask`]): a few
//! at a time, each for a few minutes.
//!
//! A device that holds an invitation says so in its `ask` (ADR 0152,
//! decision 3): `invited`, an HMAC under the invitation's secret over the
//! door's nonce and the device's own key ([`invited_message`]), so what a
//! pipe hears lets in no other device and opens no other connection. The
//! Person allowed it as they made the invitation, so the door answers
//! `asked` and then `paired` with no one asked. The engine keeps the
//! invitations and checks the proof ([`Devices::ask`]).
//!
//! After `welcome` the frames are the API's. A device's session acts as
//! the Person it was paired by, and every act of it names the device
//! ([`Caller::device`]). Removing a device ends its sessions at once, each
//! told `revoked` ([`Devices::removals`]). Taking a member out ends those
//! of their devices, and of the machines they expected, at once too.
//!
//! A guest comes in the same way (ADR 0125, decision 4): another of the
//! Person's machines, which a device that is the Person here told this one
//! to expect, by its host key, for one move into one Project. It says
//! `hello` as the device it is here, and its session is held to what a
//! move needs ([`Caller::guest`]), until this machine expects it no more.
//!
//! Keys, nonces and signatures go as base64url with no padding. What is
//! signed is text: a line that names the message, then its fields, each on
//! a line of its own, as they are sent.

mod asking;
mod bounds;
mod standing;

use crate::access::{Caller, Role};
use crate::api;
use crate::{Code, DeviceId, Kernel, PROTOCOL, Participant, PersonId, ProjectId, Refusal, now_ms};
use axum::Router;
use axum::extract::State;
use axum::extract::ws::{WebSocket, WebSocketUpgrade};
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use futures::StreamExt;
use futures::future::BoxFuture;
use ring::signature::{ED25519, UnparsedPublicKey};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::sync::Arc;
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::sync::{oneshot, watch};
use ts_rs::TS;

use asking::asked;
pub use bounds::{Knock, Pipes, pipes};
use bounds::{Place, Unproved};
use standing::Changes;
pub(crate) use standing::stands;

/// The protocols this engine speaks at its door. A client says the range
/// it speaks, and the door picks the newest both do. At 4 the door asks a
/// member's device for its own network (#2771): the port reads this range
/// and asks for none below it, so both are turned on here, at once. 4 is
/// kept for that, and waits until a window brings it (#2771).
pub const PROTOCOLS: Protocols = Protocols {
    min: PROTOCOL,
    max: ROOTS,
};

/// The protocol from which a word one machine carries to another names
/// the Persons its Agent's Task is for, and the receiver judges them
/// (ADR 0166, decision 6, amended 2026-12-22): an older one would read
/// such an Agent as one whose Person it does not know (ADR 0183,
/// decision 6).
pub(crate) const NAMES_PERSONS: u32 = 2;

/// The protocol from which such a word names, with a Person, the root of
/// the network that brought them (#2771), and the receiver compares it
/// with its own record of them: no machine that speaks less is brought
/// such a word.
pub(crate) const ROOTS: u32 = 3;

/// A device as this machine keeps it since it was paired.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Device {
    /// Its public key: Ed25519, 32 bytes. The private half never leaves
    /// the device: on a desktop, main and its own machine's engine, which
    /// dials by it for main (ADR 0177, decision 4).
    pub key: [u8; 32],
    /// The Person who paired it: a session it opens acts as them.
    pub person: PersonId,
    /// The origin of the page it paired from, where every session of it
    /// must come from; none for a program that has no page, as the CLI.
    pub origin: Option<String>,
    /// This machine removed it: it opens no session, and is told so, to
    /// pair again. Its record is kept for that, so only the device itself
    /// learns it.
    pub removed: bool,
    /// It is a guest (ADR 0125, decision 4): another of the Person's
    /// machines, expected here for one move. None for a paired device.
    pub guest: Option<Guest>,
}

/// What a guest is let in for: one Project, until a time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Guest {
    /// The Project it comes into: its session acts in no other.
    pub project: ProjectId,
    /// When this machine expects it no more, in ms since the epoch.
    pub until: i64,
    /// What it comes for.
    pub of: crate::access::GuestFor,
}

/// How many removed keys a `hello` from an unknown ID is tried against:
/// work done before anyone is known, so it is bounded.
pub const REMOVED_TRIED: usize = 16;

/// The devices port (ADR 0124, decisions 1 and 6): this machine's host key
/// and the devices it paired, which the engine keeps in its state. The
/// kernel only asks: it makes no key and writes no record.
pub trait Devices: Send + Sync + 'static {
    /// The host key's public half: Ed25519, 32 bytes.
    fn host_key(&self) -> [u8; 32];
    /// `message`, signed with the host key: 64 bytes.
    fn sign(&self, message: &[u8]) -> [u8; 64];
    /// The device `id` as this machine keeps it; none for one it never
    /// paired.
    fn device(&self, id: DeviceId) -> Option<Device>;
    /// The id that stands now for the device known before as `id`, as
    /// where two machines' logs met and it kept the other's (#4698): a
    /// `hello` by `id` comes in as that device, by that device's own key.
    /// Asked only of an id with no record paired now; `id` itself where it
    /// had no other, by default.
    fn stands_for(&self, id: DeviceId) -> DeviceId {
        id
    }
    /// The keys of the devices this machine removed, the latest first, at
    /// most [`REMOVED_TRIED`]: a `hello` from an ID it never paired that
    /// one of them signed is told it was removed, to pair again with a
    /// code (ADR 0164, decision 7, as amended 2026-12-12). None by
    /// default.
    fn removed_keys(&self) -> Vec<[u8; 32]> {
        Vec::new()
    }
    /// A proved hello just refused as revoked. The ID is the one the
    /// machine knows where it has one. Otherwise, only the key names
    /// the device this machine removed. Never called for a lost session.
    fn refused_revoked(&self, _id: DeviceId, _key: &[u8; 32]) {}
    /// Says each time this machine removed a device: every session a
    /// device has open then asks whether it is still paired, and ends if
    /// not.
    fn removals(&self) -> watch::Receiver<u64>;
    /// Keeps `asking`, a device that asks to be paired, until the Person
    /// answers it or its time is out; or says why it keeps none, as where
    /// too many ask at once. A machine that pairs none at its door
    /// refuses each.
    fn ask(&self, _asking: Asking) -> Result<Asked, Refusal> {
        Err(Refusal::forbidden(
            "This machine pairs no device at its door.",
        ))
    }
    /// The asking kept under `code` waits no more at the door: its device
    /// went, or its time ran out. Said after its answer is let go of.
    fn left(&self, _code: &str) {}
    /// The kernel took in `device`, just paired at the door: the yes to
    /// which [`Devices::unpaired`] is the no, and said by this alone. The
    /// member it brings is one by then (#5168). The port keeps the device
    /// from now, and its record says whether it is in: one that could not
    /// be kept is gone. Ends once the roads to this machine let it in, or
    /// have had their time to: the door waits for it before it says
    /// `paired`, as the device dials by its own key from then.
    fn reaches(&self, _device: DeviceId) -> BoxFuture<'static, ()> {
        Box::pin(std::future::ready(()))
    }
    /// The device `device` the port answered an asking with is not let in
    /// after all: the member it brings was not taken in, or the member whose
    /// invitation it came by may bring none in now. What the port
    /// kept for it goes, and the invitation it used waits again.
    fn unpaired(&self, _device: DeviceId) {}
    /// This machine's members now: every name that names one, with the member
    /// it names, as the door starts and each time they change. The devices
    /// the port keeps as anyone else's are removed, and the invitations they
    /// made let in no one. With them every ID this machine knows a Person by,
    /// a member's now or before, and the root of the network that brought
    /// them, none where none did: a network a device brings that names one by
    /// another root is refused (#2771).
    fn members(
        &self,
        _members: &BTreeMap<PersonId, PersonId>,
        _roots: &BTreeMap<PersonId, Option<String>>,
    ) {
    }
    /// Every ID the Person of the network this machine is in goes by on
    /// a machine of it, the network's own first, as the log it keeps
    /// itself says them, now and as they change (ADR 0179, decisions 8 and
    /// 19): the kernel takes them as names of this machine's owner. Only
    /// what a machine of that network signed of its own owner is one
    /// (#5215). None for a machine that keeps no network.
    fn whose_network(&self) -> watch::Receiver<Vec<PersonId>> {
        watch::channel(Vec::new()).1
    }
}

/// A pipe to the door that is not its loopback port (ADR 0177, decision
/// 2): a byte stream both ways, which the door takes as one connection.
/// It names no transport: an adapter that yields pipes is the engine's.
pub trait Pipe: AsyncRead + AsyncWrite + Send + Unpin + 'static {}

impl<T: AsyncRead + AsyncWrite + Send + Unpin + 'static> Pipe for T {}

/// A device this machine has not paired, as it asks to be (ADR 0124,
/// decision 6).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Asking {
    /// Its public key, which it proved it holds.
    pub key: [u8; 32],
    /// What the Person reads it by, as the device says it.
    pub name: String,
    /// What kind of client it says it is, as the engine names them: the
    /// kernel only carries the word.
    pub kind: String,
    /// The origin of the page that asks; none for a program with no page.
    pub origin: Option<String>,
    /// The code both screens show, which the Person compares ([`code`]).
    pub code: String,
    /// The door's nonce on the connection it asks on, which its proof of
    /// an invitation is made over.
    pub nonce: String,
    /// Its proof that it holds an invitation, as it sent it; none for one
    /// that waits for the Person's answer.
    pub invited: Option<String>,
}

/// An asking the port kept.
pub struct Asked {
    /// When its time is out, in ms since the epoch.
    pub until: i64,
    /// Hears the answer: the device it is here now, or why it is none,
    /// as where the Person refused it. Let go of unanswered, the asking
    /// is forgotten.
    pub answer: oneshot::Receiver<Result<Came, Refusal>>,
    /// Where the device's own network goes, where the port takes one: it
    /// proved an invitation that brings a member (#2771). The door asks
    /// for it only of a device that said it brings one, and sends what
    /// that one sent, unread, or none for a device that brings none. Let
    /// go of unsent, it did not come whole and in time
    /// (`bounds::NETWORK_MOST`, the time of a first frame).
    pub network: Option<oneshot::Sender<Option<serde_json::Value>>>,
}

/// A device let in at the door: what it is here, by whose invitation, none
/// for one paired before or that the Person allowed, and the member it
/// brings, where that invitation offers a role. The kernel asks its maker's
/// right as it takes the device in (`Members::admit`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Came {
    pub device: DeviceId,
    pub by: Option<PersonId>,
    pub member: Option<NewMember>,
}

impl From<DeviceId> for Came {
    fn from(device: DeviceId) -> Came {
        Came {
            device,
            by: None,
            member: None,
        }
    }
}

/// A Person an invitation with a role brought (ADR 0179, decision 15):
/// by the ID their own Banda's network has, with that network's `root`,
/// where the device brought it (#2771), else by one the engine made. The
/// kernel takes them in as a member, by the admin who invited them,
/// before the device hears `paired`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NewMember {
    pub person: PersonId,
    pub role: Role,
    /// The name the others see them by, as the admin gave it; none from
    /// an invitation that gave none.
    pub name: Option<String>,
    /// The host key that signed the first entry of the network that names
    /// their ID; none for an ID the engine made.
    pub root: Option<String>,
}

/// The letters of a code: digits and capitals, none that reads as
/// another (no I, L, O or U).
const CODE_LETTERS: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";

/// The code of a device's asking on one connection: eight letters, as
/// `4F7K-92QD`, from its key and the door's nonce. The Person compares it
/// on the device that asks and on the one that allows, so what they allow
/// is what they see ask.
pub fn code(key: &[u8; 32], door_nonce: &str) -> String {
    let hash = Sha256::new()
        .chain_update(b"banda-door/code/1\n")
        .chain_update(key)
        .chain_update(door_nonce.as_bytes())
        .finalize();
    // Five bits a letter, from the hash's first forty.
    let bits = hash[..5]
        .iter()
        .fold(0u64, |bits, byte| bits << 8 | u64::from(*byte));
    let letter = |at: u32| CODE_LETTERS[(bits >> (35 - 5 * at) & 31) as usize] as char;
    let half = |from: u32| (from..from + 4).map(letter).collect::<String>();
    format!("{}-{}", half(0), half(4))
}

/// What the door says before a session: its `challenge`, first, and its
/// answers to a device that asks to be paired.
#[derive(Clone, Debug, Deserialize, Serialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
#[ts(export)]
pub enum DoorFrame {
    /// The door kept a device's `ask`: the code the Person compares, and
    /// until when it waits for their answer.
    Asked {
        code: String,
        #[ts(type = "number")]
        until: i64,
        /// The door takes the device's own network now: it proved an
        /// invitation that brings a member, and said it brings one. Its
        /// `network` frame follows within the time of a first frame
        /// (#2771). A door from before says none.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        #[ts(optional, as = "Option<bool>")]
        network: bool,
    },
    /// The Person allowed the device that asked: what it is here from now
    /// on. It comes in again, with `hello`.
    Paired {
        device: DeviceId,
        /// The host key's signature over the door's nonce, the device's
        /// key and `device` ([`paired_message`]).
        sig: String,
    },
    Challenge {
        /// 32 random bytes, used for this connection alone.
        nonce: String,
        /// This machine's host key. A client that paired with it checks
        /// it is the one it knows before it answers.
        host_key: String,
        /// This machine's time, in ms since the epoch.
        #[ts(type = "number")]
        time: i64,
        /// The protocols this engine speaks: where a client speaks none
        /// of them, it knows which of the two is the older.
        protocol: Protocols,
        /// The host key's signature over the rest ([`challenge_message`]).
        sig: String,
    },
}

/// A device's first frame at the door, in answer to its challenge.
#[derive(Clone, Debug, Deserialize, Serialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
#[ts(export)]
pub enum DeviceFrame {
    /// A device this machine has not paired asks to be.
    Ask {
        /// Its public key: Ed25519, 32 bytes.
        key: String,
        /// What the Person reads it by: "Safari on Roma's Mac".
        name: String,
        /// What kind of client it is, by a word the engine knows.
        kind: String,
        /// That key's signature over the door's nonce, the host key, the
        /// origin, the key, the kind and the name ([`ask_message`]).
        sig: String,
        /// Its proof of an invitation the Person made on this machine: an
        /// HMAC-SHA-256 under the invitation's secret over
        /// [`invited_message`]. None for a device that waits to be
        /// allowed by its code.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        invited: Option<String>,
        /// It brings its own Banda's network once the door asks for it
        /// (`asked`'s `network`), to come in as the Person that network
        /// is (#2771). Said only to a door that speaks 4: one from before
        /// never asks for it.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        #[ts(optional, as = "Option<bool>")]
        network: bool,
    },
    /// The network an asking device brings, as the door asked for it: what
    /// a machine of that network answered it (`network.vouch`), whole. The
    /// door reads none of it; its port does.
    Network { brought: serde_json::Value },
    Hello {
        /// The protocols the client speaks; the door picks one.
        protocol: Protocols,
        /// The client's Banda, its version and its build, as an engine's
        /// `welcome` says its own (ADR 0183, decision 2): a refusal of its
        /// protocol names it. A client from before says none.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        version: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        build: Option<String>,
        device: DeviceId,
        /// Random bytes of the client's own, which the door's `welcome`
        /// signs.
        nonce: String,
        /// The device key's signature over the door's nonce, the host
        /// key, the origin and `nonce` ([`hello_message`]).
        sig: String,
        /// Asks that this session's calls be read strictly: a parameter a
        /// method does not take is refused, never dropped (ADR 0183,
        /// decision 9). The window and the CLI say so. An engine from
        /// before it reads past it, and its door sessions never are.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        #[ts(optional, as = "Option<bool>")]
        strict: bool,
        /// As `ClientFrame::Hello`'s.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        #[ts(optional, as = "Option<bool>")]
        pongs: bool,
    },
}

/// A range of protocol versions, both ends in it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize, TS)]
#[ts(export)]
pub struct Protocols {
    pub min: u32,
    pub max: u32,
}

/// What a `welcome` at the door says beyond the API's (ADR 0124, decision
/// 3): who the two ends proved to be.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize, TS)]
#[ts(export)]
pub struct Proved {
    /// This machine's host key.
    pub host_key: String,
    /// The device the session is.
    pub device: DeviceId,
    /// The host key's signature over the nonce of the device's `hello`
    /// and the device ([`welcome_message`]): a client checks it against
    /// the key it paired with.
    pub sig: String,
}

/// What a device key signs in an `ask`: the door's nonce, the host key it
/// asks, the origin of the page that asks, none as the empty line, then
/// its own key, its kind and its name, the name last as it is the
/// Person's words.
pub fn ask_message(
    door_nonce: &str,
    host_key: &str,
    origin: &str,
    key: &str,
    kind: &str,
    name: &str,
) -> String {
    format!("banda-door/ask/1\n{door_nonce}\n{host_key}\n{origin}\n{key}\n{kind}\n{name}")
}

/// What a device's proof of an invitation is made over, under the
/// invitation's secret: the door's nonce, so it opens this connection
/// alone, and the device's own key, so it lets in no other.
pub fn invited_message(door_nonce: &str, key: &str) -> String {
    format!("banda-door/invited/1\n{door_nonce}\n{key}")
}

/// What a host key signs in a `paired`: the door's nonce, the key of the
/// device that asked, and the device it is here.
pub fn paired_message(door_nonce: &str, key: &str, device: DeviceId) -> String {
    format!("banda-door/paired/1\n{door_nonce}\n{key}\n{device}")
}

/// What a host key signs in a `challenge`.
pub fn challenge_message(nonce: &str, host_key: &str, time: i64, protocol: Protocols) -> String {
    let Protocols { min, max } = protocol;
    format!("banda-door/challenge/1\n{nonce}\n{host_key}\n{time}\n{min}\n{max}")
}

/// What a device key signs in a `hello`: the door's nonce, the host key it
/// answers, the origin of the page that asks, none as the empty line, and
/// the client's own nonce.
pub fn hello_message(door_nonce: &str, host_key: &str, origin: &str, nonce: &str) -> String {
    format!("banda-door/hello/1\n{door_nonce}\n{host_key}\n{origin}\n{nonce}")
}

/// What a host key signs in a `welcome`: the client's nonce, and the
/// device it welcomes.
pub fn welcome_message(nonce: &str, device: DeviceId) -> String {
    format!("banda-door/welcome/1\n{nonce}\n{device}")
}

/// What a host key signs in a `goodbye`: the `hello` it answers, as the
/// door heard it (its own nonce, the origin, the device, the client's
/// nonce, the protocols and the `hello`'s signature), then why, the code
/// and the words.
pub fn goodbye_message(
    door_nonce: &str,
    origin: &str,
    hello: &DeviceFrame,
    reason: &Refusal,
) -> String {
    // Only a `hello` is answered so: an `ask` proved no device.
    let DeviceFrame::Hello {
        protocol: Protocols { min, max },
        device,
        nonce,
        sig,
        ..
    } = hello
    else {
        return String::new();
    };
    let Refusal { code, message, .. } = reason;
    format!(
        "banda-door/goodbye/1\n{door_nonce}\n{origin}\n{device}\n{nonce}\n{min}\n{max}\n{sig}\n{code}\n{message}"
    )
}

/// Whether what a client chose, its nonce or its signature, can be signed
/// as one line of text.
fn fits(said: &str) -> bool {
    !said.is_empty() && said.len() <= 128 && said.bytes().all(|b| b.is_ascii_graphic())
}

struct Door {
    kernel: Arc<Kernel>,
    devices: Arc<dyn Devices>,
    /// The host key, as every frame says it.
    host_key: String,
    engine: String,
    /// The sessions open now that have proved no key yet, by who brought
    /// them (#3376).
    unproved: Arc<Unproved>,
}

/// The door's routes: one WebSocket at [`api::PATH`], for the devices
/// `devices` keeps.
pub fn router(kernel: Arc<Kernel>, devices: impl Devices, engine: impl Into<String>) -> Router {
    let devices: Arc<dyn Devices> = Arc::new(devices);
    let _ = kernel.door.set(Arc::downgrade(&devices));
    let door = Arc::new(Door {
        kernel,
        host_key: URL_SAFE_NO_PAD.encode(devices.host_key()),
        devices,
        engine: engine.into(),
        unproved: Arc::default(),
    });
    // What the owner's other names became since the kernel was built holds
    // before anything is served; the task takes each change after.
    let mut network = door.devices.whose_network();
    (door.kernel.members).also_named(network.borrow_and_update().clone());
    let mut changes = door.kernel.members.changes();
    changes.borrow_and_update();
    let weak = Arc::downgrade(&door);
    tokio::spawn(async move {
        if let Some(door) = weak.upgrade() {
            tell_members(door).await;
        }
        follow(weak, changes, tell_members).await;
    });
    tokio::spawn(follow(Arc::downgrade(&door), network, |door| async move {
        let names = door.devices.whose_network().borrow().clone();
        door.kernel.members.also_named(names);
    }));
    Router::new()
        .route(api::PATH, get(upgrade))
        .with_state(door)
}

/// Tells the door's devices who the members are, by every name that
/// names one, and the roots their IDs are known by. The port's files are
/// written off the async workers.
async fn tell_members(door: Arc<Door>) {
    let members = door.kernel.members.every_name();
    let roots = door.kernel.members.roots();
    let _ = tokio::task::spawn_blocking(move || door.devices.members(&members, &roots)).await;
}

/// Does `each` after each change `watched` says, while the door stands: a
/// restart catches up by itself.
async fn follow<T, F: std::future::Future<Output = ()>>(
    door: std::sync::Weak<Door>,
    mut watched: watch::Receiver<T>,
    each: impl Fn(Arc<Door>) -> F,
) {
    while watched.changed().await.is_ok() {
        watched.borrow_and_update();
        let Some(door) = door.upgrade() else { return };
        each(door).await;
    }
}

/// Any origin may come to the door: whose page it is counts once its
/// `hello` names a device, which is held to the origin it paired from.
/// One that cannot be read is no origin to hold a device to.
async fn upgrade(
    State(door): State<Arc<Door>>,
    headers: HeaderMap,
    knock: Option<axum::Extension<axum::extract::ConnectInfo<Knock>>>,
    ws: WebSocketUpgrade,
) -> Response {
    let origin = match headers.get(header::ORIGIN).map(|origin| origin.to_str()) {
        Some(Ok(origin)) => Some(origin.to_owned()),
        Some(Err(_)) => return StatusCode::FORBIDDEN.into_response(),
        None => None,
    };
    // What its listener knew of it, where it was served on [`Pipes`]: from
    // here on it is bounded in what it sends, until it is welcomed.
    let knock = knock.map(|axum::Extension(axum::extract::ConnectInfo(knock))| knock);
    if let Some(knock) = &knock {
        knock.knocked();
    }
    crate::api::upgraded(ws).on_upgrade(move |socket| serve(door, origin, knock, socket))
}

async fn serve(door: Arc<Door>, origin: Option<String>, knock: Option<Knock>, socket: WebSocket) {
    let (mut sink, mut stream) = socket.split();
    // Its place among those that proved nothing yet, given back as it
    // goes, however it goes: one hung up, refused, out of time or welcomed.
    let Some(unproved) = door.unproved.take(knock) else {
        let reason = Refusal::new(
            Code::Busy,
            "This machine has too many connections that have not said who they are yet: \
             try again in a moment.",
        );
        return api::refuse(sink, api::Farewell { reason, sig: None }).await;
    };
    let Ok(nonce) = crate::passes::random() else {
        return;
    };
    let nonce = URL_SAFE_NO_PAD.encode(nonce);
    let time = now_ms();
    let said = challenge_message(&nonce, &door.host_key, time, PROTOCOLS);
    let challenge = DoorFrame::Challenge {
        nonce: nonce.clone(),
        host_key: door.host_key.clone(),
        time,
        protocol: PROTOCOLS,
        sig: URL_SAFE_NO_PAD.encode(door.devices.sign(said.as_bytes())),
    };
    if !api::sent(&mut sink, api::text(&challenge)).await {
        return;
    }
    // Heard from before its record is read, so no removal is missed.
    let changes = Changes::of(&door);
    // The API's `hello`, with the owner's secret or a pass, is none here.
    let hello = match api::first::<DeviceFrame>(&mut stream).await {
        // One this machine has not paired asks to be.
        Some(asks @ DeviceFrame::Ask { .. }) => {
            return asked(&door, &nonce, origin, asks, unproved, sink, stream).await;
        }
        hello => hello,
    };
    // What its `goodbye` is signed over, should it get one: none for a
    // `hello` that cannot be signed as text.
    let heard = hello.clone().filter(
        |hello| matches!(hello, DeviceFrame::Hello { nonce, sig, .. } if fits(nonce) && fits(sig)),
    );
    let admitted = match hello {
        Some(hello) => admit(&door, &nonce, origin.as_deref(), hello),
        None => Err(Refusal::forbidden(
            "The first frame at the door must be hello, signed by a device this machine paired.",
        )),
    };
    let (caller, device, welcome, paired) = match admitted {
        Ok(admitted) => admitted,
        Err(reason) => {
            let farewell = door.farewell(reason, &nonce, origin.as_deref(), heard.as_ref());
            return api::refuse(sink, farewell).await;
        }
    };
    // Welcomed: it is a device's now, held as a session is.
    unproved.welcomed();
    let kernel = door.kernel.clone();
    let ended = async {
        let reason = changes.lost(&door, device, paired).await;
        reason.map(|reason| door.farewell(reason, &nonce, origin.as_deref(), heard.as_ref()))
    };
    api::session(kernel, &door.engine, caller, welcome, sink, stream, ended).await
}

/// How long is left until `until`, in ms since the epoch.
fn left(until: i64) -> std::time::Duration {
    std::time::Duration::from_millis((until - now_ms()).max(0).unsigned_abs())
}

impl Door {
    /// `reason` as this door's `goodbye` says it: signed by the host key
    /// over the `hello` it answers, as the door heard it on a connection
    /// it gave `door_nonce` from a page of `origin`, where it heard one.
    fn farewell(
        &self,
        reason: Refusal,
        door_nonce: &str,
        origin: Option<&str>,
        hello: Option<&DeviceFrame>,
    ) -> api::Farewell {
        let sig = hello.map(|hello| {
            let said = goodbye_message(door_nonce, origin.unwrap_or_default(), hello, &reason);
            URL_SAFE_NO_PAD.encode(self.devices.sign(said.as_bytes()))
        });
        api::Farewell { reason, sig }
    }
}

/// Who a `hello` is, the device its session is, what its `welcome` says
/// of the door, and the device's record as it came in; or why it gets
/// none. Only a `hello` that proves a device this machine knows learns
/// more than `forbidden`.
fn admit(
    door: &Door,
    door_nonce: &str,
    origin: Option<&str>,
    hello: DeviceFrame,
) -> Result<(Caller, DeviceId, api::Welcomed, Device), Refusal> {
    let forbidden =
        || Refusal::forbidden("This machine has not paired this device, or its key does not fit.");
    let DeviceFrame::Hello {
        protocol,
        version,
        device,
        nonce,
        sig,
        strict,
        pongs,
        ..
    } = hello
    else {
        return Err(forbidden());
    };
    if !fits(&nonce) {
        return Err(forbidden());
    }
    let message = hello_message(
        door_nonce,
        &door.host_key,
        origin.unwrap_or_default(),
        &nonce,
    );
    let sig = URL_SAFE_NO_PAD.decode(sig).map_err(|_| forbidden())?;
    let signs = |key: &[u8; 32]| {
        (UnparsedPublicKey::new(&ED25519, key).verify(message.as_bytes(), &sig)).is_ok()
    };
    // Its session is the device's under the id it has now; the `welcome`
    // proves the one it said, which is the one it knows.
    let (now, paired) = match door.devices.device(device) {
        Some(paired) if !paired.removed => (device, Some(paired)),
        _ => {
            let now = door.devices.stands_for(device);
            (now, door.devices.device(now))
        }
    };
    let Some(paired) = paired else {
        // An ID never paired here, by a key this machine removed: as a
        // window its own machine paired again (ADR 0164, decision 5).
        let keys = door.devices.removed_keys();
        let Some(key) = keys.iter().take(REMOVED_TRIED).find(|key| signs(key)) else {
            return Err(forbidden());
        };
        door.devices.refused_revoked(device, key);
        return Err(revoked());
    };
    if paired.origin.as_deref() != origin || !signs(&paired.key) {
        return Err(forbidden());
    }
    stands(&door.kernel.members, &paired).inspect_err(|reason| {
        if reason.code == Code::Revoked && paired.guest.is_none() {
            door.devices.refused_revoked(now, &paired.key);
        }
    })?;
    let welcome = api::Welcomed {
        protocol: pick(protocol, version.as_deref())?,
        door: Some(Proved {
            host_key: door.host_key.clone(),
            device,
            sig: URL_SAFE_NO_PAD.encode(
                door.devices
                    .sign(welcome_message(&nonce, device).as_bytes()),
            ),
        }),
        pongs,
        // At the door it has a device, which says where it is.
        program: false,
    };
    let caller = Caller::from(Participant::Person(paired.person))
        .on(now)
        .strictly(strict);
    let caller = match paired.guest {
        Some(guest) => caller.as_guest(guest.project, guest.of),
        None => caller,
    };
    Ok((caller, now, welcome, paired))
}

/// The newest protocol both this Banda and the other end speak, the other
/// speaking `theirs` at its `version`: the one rule every end picks by,
/// the API, the door and `banda` at another machine's door (ADR 0183,
/// decision 1). Where they share none, a `protocol` refusal names both
/// versions and the older end, the one to update (decision 3).
pub fn pick(theirs: Protocols, version: Option<&str>) -> Result<u32, Refusal> {
    let newest = theirs.max.min(PROTOCOLS.max);
    if theirs.min <= theirs.max && newest >= theirs.min.max(PROTOCOLS.min) {
        return Ok(newest);
    }
    let mine = crate::version();
    let named = |or: &str| version.map_or(or.to_owned(), |version| format!("Banda {version}"));
    let older = if theirs.max < PROTOCOLS.min {
        named("the other end")
    } else {
        format!("Banda {mine}")
    };
    let there = named("a Banda of another build");
    Err(Refusal::new(
        Code::Protocol,
        format!(
            "This end is Banda {mine}, speaking protocols {} to {}; the other is {there}, \
             speaking {} to {}. They share none: update {older}.",
            PROTOCOLS.min, PROTOCOLS.max, theirs.min, theirs.max
        ),
    ))
}

/// Why a device this machine removed gets no session, and loses the ones
/// it has.
fn revoked() -> Refusal {
    Refusal::new(
        Code::Revoked,
        "This device was removed from this machine. Pair it again.",
    )
}

/// Why a guest this machine expects no more gets no session, and loses
/// the one it has: its time ran out, its move ended, the Person removed
/// it, or they are no member now.
pub(crate) fn unexpected() -> Refusal {
    Refusal::new(
        Code::Revoked,
        "This machine expects no Task from that one now. Ask for the move again.",
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_door_picks_the_newest_protocol_both_speak_or_says_which_it_speaks() {
        let range = |min, max| Protocols { min, max };
        let (oldest, newest) = (PROTOCOLS.min, PROTOCOLS.max);
        assert_eq!(pick(range(0, newest + 5), None).unwrap(), newest);
        // An end from before the Persons were carried speaks 1 alone.
        assert_eq!(pick(range(PROTOCOL, PROTOCOL), None).unwrap(), PROTOCOL);
        let mine = format!("update Banda {}.", crate::version());
        // Newer, the other end: this one is the one to update.
        let newer = pick(range(newest + 1, newest + 2), Some("9.9.0")).unwrap_err();
        assert_eq!(newer.code, Code::Protocol);
        assert!(
            newer.message.contains("the other is Banda 9.9.0"),
            "{newer:?}"
        );
        assert!(newer.message.ends_with(&mine), "{newer:?}");
        // Older: that one is, named by its version, or as another build.
        let older = pick(range(oldest - 1, oldest - 1), Some("0.1.0")).unwrap_err();
        assert!(older.message.ends_with("update Banda 0.1.0."), "{older:?}");
        let unnamed = pick(range(oldest - 1, oldest - 1), None).unwrap_err();
        assert!(
            unnamed.message.ends_with("update the other end."),
            "{unnamed:?}"
        );
        // A range upside down is none.
        assert!(pick(range(newest, oldest), None).is_err());
    }
}
