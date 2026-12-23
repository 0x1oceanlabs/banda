//! The network's log (ADR 0164, decisions 3 to 5): which devices are the
//! Person's, as entries this machine signs with its host key and keeps in
//! `network.json` in the engine's state. The devices are the log read
//! through ([`Log::read`]); nothing else says who is paired.
//!
//! Each entry names the entries it follows by their hashes, so the log is
//! a small graph that two machines writing while apart join again
//! ([`Log::take`]); it is read in that order, the earlier first where two
//! follow the same. The first entry in the file begins the network and
//! names it by its Person; its signer is the network's first machine, and
//! an `admit` lets another in, which signs from then on. An entry counts
//! only where a machine of the network signed it.
//!
//! A removal wins over an `add` of its key written beside it, as on
//! another machine apart; an `add` that follows the removal, as the Person
//! pairs the device again, lets it in anew. A machine removed signs
//! nothing the removal did not see, and its key is admitted no more
//! (decision 5); the last machine is not removed, and of two that remove
//! each other while apart, the one longer in the network stays.
//!
//! An entry's body is kept as the very text that was signed, so an entry
//! this Banda cannot read, as a later one's, is kept, ordered and skipped.
//! Each signature is checked as the log is opened, and as it takes in
//! what another machine hands it.

mod said;

pub use said::SaidLogin;
pub(crate) use said::{doors_said, logins_said, news};

use crate::DeviceKind;
use banda_kernel::{DeviceId, PersonId};
use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use ring::digest;
use ring::signature::{ED25519, Ed25519KeyPair, KeyPair, UnparsedPublicKey};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use ts_rs::TS;

/// The log's file in the engine's state.
pub(crate) const FILE: &str = "network.json";

/// What a signature of an entry is made over, before its body: so no
/// other message the host key signs reads as an entry.
const SIGNED_AS: &[u8] = b"banda-network/entry/1\n";

/// What an entry says.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(tag = "does", rename_all = "snake_case")]
pub(crate) enum Does {
    /// The network begins, as the Person `network` is: its signer is its
    /// first machine.
    Begin { network: PersonId },
    /// A device joins.
    Add { device: Joined },
    /// Another machine joins, and signs for the network from here on.
    Admit { machine: Admitted },
    /// The member of `key`, a device or a machine, is let in no more.
    Remove { key: String },
    /// The device of `key` is the signer's own window: one the network
    /// had before this machine joined it says so by no `add` of its own.
    Window { key: String },
    /// Where the signer's door is served beyond its loopback now (decision
    /// 8), each as `https://name[:port]`: all of them, so what it said
    /// before holds no more; and the relay it is dialled at by its host
    /// key, none where it names none (ADR 0164, decision 3, as amended
    /// 2026-12-12). An entry from before says no relay, and an engine
    /// from before reads none.
    Doors {
        doors: Vec<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        relay: Option<String>,
    },
    /// The logins the signer's Harnesses are signed in as now (ADR 0174):
    /// all of them, so what it said before holds no more.
    Logins { logins: Vec<SaidLogin> },
    /// The ID the signer's owner goes by on it, which it minted before it
    /// joined and keeps (ADR 0179, decision 19): what was recorded under it
    /// there, as in a Project moved to another machine, is theirs on each
    /// machine of the network (#5215). Each it says stays.
    Owner { person: PersonId },
    /// The Person's Quiet from `at` on (ADR 0181): the last by `at` holds,
    /// on every machine of the network, whichever machine signed it.
    Quiet {
        person: PersonId,
        #[serde(flatten)]
        quiet: Quiet,
    },
    /// The public half of the Person's recovery phrase (ADR 0184, decision
    /// 5), an age recipient: the last by `at` is the one a Project's file
    /// is sealed to, whichever machine signed it.
    Recovery { recipient: String },
    /// The device of `key` seals a Project's file with `seal`, the public
    /// half of an X25519 key of its own for that alone, 32 bytes as
    /// base64url (ADR 0184, decision 5): the last by `at` holds, while the
    /// device is paired.
    Seal { key: String, seal: String },
}

/// A Person's Quiet as the network's log says it (ADR 0181, decision 1):
/// until when, in ms since the epoch, or until it is turned off; said at
/// `at`. Off is an `until` at or before `at`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize, JsonSchema, TS)]
#[ts(export, export_to = "network/")]
pub struct Quiet {
    /// When it ends; none until it is turned off.
    #[ts(type = "number | null")]
    pub until: Option<i64>,
    /// When the Person set it, by the clock of the machine they did.
    #[ts(type = "number")]
    pub at: i64,
}

impl Quiet {
    /// Whether it holds at `now`; the window reads it so too
    /// (`quietOf`, `client/web/src/calls/quiet.ts`).
    pub fn holds(&self, now: i64) -> bool {
        self.until
            .is_none_or(|until| until > now && until > self.at)
    }
}

/// How long a log may be for a machine to say its doors and logins in it
/// still, and the Person's Quiet: a machine writes those by itself, and
/// the rest is left to what the Person does ([`Log::has_room`]).
const SAID_UNTIL: usize = ENTRIES_MOST / 2;

/// The relay `relay` names, where it is an http or https address, as its
/// origin: an invitation is a link at it, with no path. None for anything
/// else.
pub(crate) fn relay_said(relay: &str) -> Option<String> {
    let url: iroh::RelayUrl = relay.parse().ok()?;
    (url.has_host() && matches!(url.scheme(), "http" | "https"))
        .then(|| url.origin().ascii_serialization())
}

/// A machine as the entry that admits it says it.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub(crate) struct Admitted {
    /// Its host key, public: Ed25519, as base64url.
    pub key: String,
    /// What the Person reads it by.
    pub name: String,
}

/// A device as the entry that adds it says it.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub(crate) struct Joined {
    /// What its sessions name it by.
    pub id: DeviceId,
    /// Its public key: Ed25519, as base64url.
    pub key: String,
    pub name: String,
    pub kind: DeviceKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin: Option<String>,
    /// The machine whose own window it is, by its host key.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub window_of: Option<String>,
    /// It came in by an invitation (ADR 0152, decision 3).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub invited: bool,
}

/// A device the log added, as it reads.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Member {
    pub device: Joined,
    /// The machine that signed the add giving it this id.
    pub paired_at: String,
    /// When it was added, in ms since the epoch.
    pub added_at: i64,
    /// The device whose gesture added it; none for the console.
    pub added_by: Option<DeviceId>,
    /// When a machine removed it; none while it is paired.
    pub removed_at: Option<i64>,
    /// The seal key it seals a Project's file with, as base64url, the
    /// last it said by `at`; none before it said one (ADR 0184, decision
    /// 5).
    pub seal: Option<Recipient>,
    /// The machine, by its host key, it counts at alone: a window its own
    /// machine's main paired again after its key was removed, which the
    /// others read as removed still (ADR 0164, decision 5, as amended
    /// 2026-12-12). None for one the network has.
    pub only_at: Option<String>,
    /// The ids other adds of its key gave it, which this one stands for: a
    /// machine that paired it while apart, or at which alone it counted.
    /// None a removal ended: what was let go of then is not its own.
    pub also: Vec<DeviceId>,
}

/// A machine of the network, as the log reads.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Host {
    /// Its host key, public: Ed25519, as base64url.
    pub key: String,
    /// What the entry that admitted it calls it; none for the first.
    pub name: Option<String>,
    /// When it began the network or was admitted, in ms since the epoch.
    pub added_at: i64,
    /// When a machine removed it; none while it signs.
    pub removed_at: Option<i64>,
    /// Where its door is served, as it last said; none before it said.
    pub doors: Vec<String>,
    /// The relay it is dialled at, as it last said; none before it said.
    pub relay: Option<String>,
    /// Once the signer has named a relay, an entry without one withdraws it.
    /// Before then it may be an engine from before the log said relays.
    pub named_relay: bool,
    /// The logins it holds, as it last said; none before it said.
    pub logins: Vec<SaidLogin>,
}

/// The log read through.
#[derive(Clone, Debug, Default)]
pub(crate) struct Read {
    /// The Person the network is; none before it began.
    pub begun: Option<PersonId>,
    /// Every ID that Person goes by on a machine of the network, each once
    /// and `begun` first. A machine says its own while it signs, and what
    /// it said stays once it is removed, as what was recorded under it is
    /// theirs still.
    pub owners: Vec<PersonId>,
    /// Its machines, the first first.
    pub machines: Vec<Host>,
    /// The devices it added, the oldest first.
    pub devices: Vec<Member>,
    /// Each Person's Quiet, the last said by `at` (ADR 0181).
    pub quiet: std::collections::BTreeMap<PersonId, Quiet>,
    /// The recovery phrase's public half, the last said by `at` (ADR 0184).
    pub recovery: Option<Recipient>,
}

/// An age recipient as the log says it, the recovery phrase's or a
/// device's seal key, and when it was said: the last by `at` holds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Recipient {
    pub recipient: String,
    pub at: i64,
}

impl Read {
    /// The machines that sign for the network, the first first.
    pub fn signing(&self) -> impl Iterator<Item = &Host> {
        self.machines.iter().filter(|one| one.removed_at.is_none())
    }

    /// Whether the machine of `host_key` was one of the network, and is
    /// removed.
    pub fn removed_machine(&self, host_key: &str) -> bool {
        (self.machines.iter()).any(|one| one.key == host_key && one.removed_at.is_some())
    }

    /// The network's root: the host key that signed its first entry.
    pub fn root(&self) -> Option<&str> {
        self.machines.first().map(|one| one.key.as_str())
    }

    /// Whether the machine of `host_key` signs for the network.
    pub fn signs(&self, host_key: &str) -> bool {
        self.signing().any(|one| one.key == host_key)
    }
}

/// An entry's body: what its signature is made over. Read, what it does
/// is kept as `Value` until the log is read through, so one this Banda
/// does not know still has its place.
#[derive(Debug, Deserialize, Serialize)]
struct Body<D = Does> {
    /// The hashes of the entries it follows: the heads of the log as it
    /// was written; none for the first.
    after: Vec<String>,
    /// When it was written, in ms since the epoch.
    at: i64,
    /// The machine that signs it, by its host key.
    signer: String,
    /// The device whose gesture it was; none for the machine's console.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    by: Option<DeviceId>,
    does: D,
}

/// An entry of the network's log (ADR 0164, decision 3), as the file
/// keeps it and as one machine hands it to another: the text a machine
/// signed, and its signature.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize, JsonSchema, TS)]
#[ts(export, export_to = "network/")]
pub struct Entry {
    /// The body, as the text that was signed: JSON that names the entries
    /// it follows, its signer and what it does.
    pub body: String,
    /// Its signature, by the signer's host key, as base64url.
    pub signature: String,
}

/// The most an entry's body holds.
const BODY_MOST: usize = 4096;

/// The most entries a log holds: more are not taken.
const ENTRIES_MOST: usize = 4096;

/// The most passes a log is read in ([`read`]).
const PASSES_MOST: usize = 16;

fn refused(why: &str) -> std::io::Error {
    std::io::Error::new(std::io::ErrorKind::InvalidInput, why)
}

/// Refuses `entries` handed that are more than a log holds, before any
/// is checked.
fn short(entries: &[Entry]) -> std::io::Result<()> {
    match entries.len() > ENTRIES_MOST {
        true => Err(refused("the log handed is longer than a log may be")),
        false => Ok(()),
    }
}

impl Member {
    /// Whether it is the device of `key`, and counts on every machine.
    pub fn stands(&self, key: &str) -> bool {
        self.device.key == key && self.removed_at.is_none() && self.only_at.is_none()
    }

    /// When it was removed, as the machine of `host_key` reads it: one
    /// that counts at another machine alone is removed here since it was
    /// added (ADR 0164, decision 5).
    pub fn removed_for(&self, host_key: &str) -> Option<i64> {
        let elsewhere = (self.only_at.as_deref()).is_some_and(|only| only != host_key);
        self.removed_at.or(elsewhere.then_some(self.added_at))
    }

    /// The ids a machine may have kept things of it by: its own first.
    pub fn ids(&self) -> impl Iterator<Item = DeviceId> {
        std::iter::once(self.device.id).chain(self.also.iter().copied())
    }
}

impl Read {
    /// Each id a device had before, with the one that stands for it now, of
    /// those paired at the machine of `host_key`.
    pub fn renamed(&self, host_key: &str) -> impl Iterator<Item = (DeviceId, DeviceId)> {
        (self.devices.iter())
            .filter(move |one| one.removed_for(host_key).is_none())
            .flat_map(|one| one.also.iter().map(|was| (*was, one.device.id)))
    }

    /// The id that stands now for a device known before as `id`, at the
    /// machine of `host_key`; none where it had no other.
    pub fn now_of(&self, host_key: &str, id: DeviceId) -> Option<DeviceId> {
        (self.renamed(host_key).find(|(was, _)| *was == id)).map(|(_, now)| now)
    }
}

/// The device of `key` among `devices` that is paired now.
fn live<'a>(devices: &'a mut [Member], key: &str) -> Option<&'a mut Member> {
    (devices.iter_mut()).find(|one| one.device.key == key && one.removed_at.is_none())
}

impl Entry {
    /// What names it in the entries that follow it.
    fn hash(&self) -> String {
        URL_SAFE_NO_PAD.encode(digest::digest(&digest::SHA256, self.body.as_bytes()))
    }

    /// Its body, where it reads and its signer signed it.
    fn checked(&self) -> Option<Body<Value>> {
        if self.body.len() > BODY_MOST {
            return None;
        }
        let body: Body<Value> = serde_json::from_str(&self.body).ok()?;
        let signer = URL_SAFE_NO_PAD.decode(&body.signer).ok()?;
        let signature = URL_SAFE_NO_PAD.decode(&self.signature).ok()?;
        UnparsedPublicKey::new(&ED25519, signer)
            .verify(&signed(&self.body), &signature)
            .ok()?;
        Some(body)
    }
}

fn signed(body: &str) -> Vec<u8> {
    [SIGNED_AS, body.as_bytes()].concat()
}

/// The log, as this machine keeps it.
pub(crate) struct Log {
    file: PathBuf,
    /// As the file has them.
    entries: Vec<Entry>,
    /// Those that read and are signed, each with its hash, after those it
    /// follows.
    ordered: Vec<(String, Body<Value>)>,
    read: Read,
}

impl Log {
    /// The log kept in `state` where this machine, of `host_key`, signs
    /// for it; none where no network began here yet. A log that does not
    /// read, or that this machine signs none of, as where its host key was
    /// made again, is put aside: a network begins anew, and its devices
    /// join again.
    pub fn open(state: &Path, host_key: &str) -> std::io::Result<Option<Log>> {
        let file = state.join(FILE);
        let read = crate::read_or_set_aside::<Vec<Entry>>(&file, "the network's log")?;
        let Some(entries) = read else {
            return Ok(None);
        };
        let all = entries.len();
        let log = Log::of(file.clone(), entries, all);
        if log.read.signs(host_key) {
            return Ok(Some(log));
        }
        tracing::warn!("this machine signs none of its network's log: it is put aside");
        crate::set_aside(&file, "unread")?;
        Ok(None)
    }

    /// A network that begins here, as the Person `network` is, with this
    /// machine, which `host` is, its first; not kept until [`Log::keep`].
    pub fn begin(state: &Path, host: &Ed25519KeyPair, network: PersonId, at: i64) -> Log {
        let mut log = Log::of(state.join(FILE), Vec::new(), 0);
        (log.append(host, at, None, Does::Begin { network })).expect("a beginning is short");
        log
    }

    /// Another network's log, as one of its machines handed its
    /// `entries`, for this machine to keep in `state` as its own; not kept
    /// until [`Log::keep`]. Only what follows its first entry, signed, is
    /// kept; more than a log holds is refused.
    pub fn joined(state: &Path, entries: Vec<Entry>) -> std::io::Result<Log> {
        short(&entries)?;
        Ok(Log::of(state.join(FILE), entries, 0))
    }

    /// Another network's log as a device that asks at the door brings it
    /// (#2771), read through and kept nowhere: more than a log holds is
    /// refused before any entry is checked.
    pub fn brought(entries: Vec<Entry>) -> std::io::Result<Read> {
        short(&entries)?;
        Ok(read(&ordered(&entries)))
    }

    /// The entries, as the file has them.
    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    /// When its last entry was written, by the clock of who signed it.
    pub(crate) fn last_at(&self) -> i64 {
        self.ordered.last().map_or(0, |(_, body)| body.at)
    }

    /// Admission is signed by a machine already in. The one admitted
    /// signs its own entries only after joining.
    pub fn signed_by(&self, host_key: &str) -> bool {
        self.ordered.iter().any(|(_, body)| body.signer == host_key)
    }

    /// The entries the removals of the machine of `key` follow, with
    /// them: what that machine is told as it learns it is out, whichever
    /// removal counted, and nothing written after. None where no removal
    /// of it is in the log.
    pub(crate) fn removal_of(&self, key: &str) -> Vec<Entry> {
        let removes = |body: &Body<Value>| matches!(Does::deserialize(&body.does), Ok(Does::Remove { key: removed }) if removed == key);
        let removals: Vec<_> = (self.ordered.iter())
            .filter(|(_, body)| removes(body))
            .collect();
        if removals.is_empty() {
            return Vec::new();
        }
        let parents: HashMap<&str, &[String]> = (self.ordered.iter())
            .map(|(hash, body)| (hash.as_str(), body.after.as_slice()))
            .collect();
        let mut told = HashSet::new();
        for (hash, body) in removals {
            told.extend(ancestors(&parents, &body.after));
            told.insert(hash.as_str());
        }
        (self.entries.iter())
            .filter(|one| told.contains(one.hash().as_str()))
            .cloned()
            .collect()
    }

    /// Whether it is short enough for a machine to say in it what it
    /// writes by itself ([`SAID_UNTIL`]).
    pub(crate) fn has_room(&self) -> bool {
        self.entries.len() < SAID_UNTIL
    }

    /// This log with those of `entries` it lacks, as another machine of
    /// the network hands them, not kept yet; none where it lacks none.
    /// Only what follows this log's first entry, signed, is taken, so
    /// another network's entries are not; more than a log holds is
    /// refused.
    pub fn with(&self, entries: Vec<Entry>) -> std::io::Result<Option<Log>> {
        short(&entries)?;
        let had = self.entries.len();
        let mut have: HashSet<String> = self.entries.iter().map(Entry::hash).collect();
        let new: Vec<Entry> = (entries.into_iter())
            .filter(|one| have.insert(one.hash()))
            .collect();
        if new.is_empty() {
            return Ok(None);
        }
        let all = [self.entries.clone(), new].concat();
        let log = Log::of(self.file.clone(), all, had);
        if log.entries.len() == had {
            return Ok(None);
        }
        if log.entries.len() > ENTRIES_MOST {
            return Err(refused("the network's log is full"));
        }
        Ok(Some(log))
    }

    /// The log of `entries`, each checked and ordered once. Of those from
    /// `taken` on, as another machine handed them, only the ones that
    /// have their place in the order are kept.
    fn of(file: PathBuf, mut entries: Vec<Entry>, taken: usize) -> Log {
        let ordered = ordered(&entries);
        let placed: HashSet<&str> = ordered.iter().map(|(hash, _)| hash.as_str()).collect();
        let handed = entries.split_off(taken);
        entries.extend((handed.into_iter()).filter(|one| placed.contains(one.hash().as_str())));
        let read = read(&ordered);
        Log {
            file,
            entries,
            ordered,
            read,
        }
    }

    /// The log read through.
    pub fn read(&self) -> &Read {
        &self.read
    }

    /// Writes an entry `does`, at `at`, by the gesture of `by`, and keeps
    /// the log; a log that was not kept stays as it was, and so does one
    /// whose entry would be too long to read.
    pub fn write(
        &mut self,
        host: &Ed25519KeyPair,
        at: i64,
        by: Option<DeviceId>,
        does: Does,
    ) -> std::io::Result<()> {
        self.append(host, at, by, does)?;
        let kept = self.keep();
        if kept.is_err() {
            self.entries.pop();
            self.ordered.pop();
            self.read = read(&self.ordered);
        }
        kept
    }

    /// Adds an entry `does`, signed by `host`, after the heads of the log:
    /// the entries that are signed and that no other follows. Not kept
    /// until [`Log::keep`]. One whose body no machine would read, as too
    /// long, is refused.
    pub fn append(
        &mut self,
        host: &Ed25519KeyPair,
        at: i64,
        by: Option<DeviceId>,
        does: Does,
    ) -> std::io::Result<()> {
        let followed: HashSet<&String> = (self.ordered.iter())
            .flat_map(|(_, one)| &one.after)
            .collect();
        let after = (self.ordered.iter())
            .map(|(hash, _)| hash)
            .filter(|hash| !followed.contains(hash))
            .cloned()
            .collect();
        let body = Body {
            after,
            at,
            signer: URL_SAFE_NO_PAD.encode(host.public_key()),
            by,
            does,
        };
        let text = serde_json::to_string(&body).expect("a body is plain JSON");
        if text.len() > BODY_MOST {
            return Err(refused("an entry of the network's log is too long"));
        }
        // One more than a log holds, no other machine would take.
        if self.entries.len() >= ENTRIES_MOST {
            return Err(refused("the network's log is full"));
        }
        let signature = URL_SAFE_NO_PAD.encode(host.sign(&signed(&text)));
        let entry = Entry {
            body: text,
            signature,
        };
        // It follows every entry there is, so it is read last.
        let body = Body {
            after: body.after,
            at,
            signer: body.signer,
            by,
            does: serde_json::to_value(body.does).expect("an entry is plain JSON"),
        };
        self.ordered.push((entry.hash(), body));
        self.entries.push(entry);
        self.read = read(&self.ordered);
        Ok(())
    }

    /// Adds that `host`'s owner goes by `person` on it, where it signs for
    /// the network and the log lacks that ID: whether it did. Not kept
    /// until [`Log::keep`].
    pub fn say_owner(&mut self, host: &Ed25519KeyPair, at: i64, person: PersonId) -> bool {
        let signs = (self.read).signs(&URL_SAFE_NO_PAD.encode(host.public_key()));
        let lacks = !self.read.owners.contains(&person);
        signs && lacks && (self.append(host, at, None, Does::Owner { person })).is_ok()
    }

    /// Each ID the machine of `host_key` said its owner goes by, that of
    /// the network where it began it: those its removal did not see too.
    pub fn said_by(&self, host_key: &str) -> impl Iterator<Item = PersonId> {
        (self.ordered.iter())
            .filter(move |(_, body)| body.signer == host_key)
            .filter_map(|(_, body)| match Does::deserialize(&body.does).ok()? {
                Does::Begin { network: person } | Does::Owner { person } => Some(person),
                _ => None,
            })
    }

    /// Writes the log's file, whole.
    pub fn keep(&self) -> std::io::Result<()> {
        crate::keep_json(&self.file, &self.entries)
    }
}

/// The entries of `entries` that read and are signed, each with its hash,
/// after those it follows, the earlier first where two may go next; one
/// that follows an entry the log lacks waits for it, and is skipped. Only
/// the file's first entry follows none: another that does, as another
/// network's beginning, is skipped with all that follows it.
fn ordered(entries: &[Entry]) -> Vec<(String, Body<Value>)> {
    let first = entries.first().map(Entry::hash);
    let mut left: Vec<(String, Body<Value>)> = (entries.iter())
        .filter_map(|one| Some((one.hash(), one.checked()?)))
        .filter(|(hash, body)| !body.after.is_empty() || Some(hash) == first.as_ref())
        .collect();
    let mut done = HashSet::new();
    let mut ordered = Vec::with_capacity(left.len());
    loop {
        let ready = (left.iter().enumerate())
            .filter(|(_, (_, body))| body.after.iter().all(|hash| done.contains(hash)))
            .min_by(|(_, (a, one)), (_, (b, other))| (one.at, a).cmp(&(other.at, b)))
            .map(|(at, _)| at);
        let Some(at) = ready else {
            return ordered;
        };
        let (hash, body) = left.remove(at);
        done.insert(hash.clone());
        ordered.push((hash, body));
    }
}

/// The log of `ordered` entries read through.
fn read(ordered: &[(String, Body<Value>)]) -> Read {
    let parents: HashMap<&str, &[String]> = (ordered.iter())
        .map(|(hash, body)| (hash.as_str(), body.after.as_slice()))
        .collect();
    // What a machine removed signed that its removal did not see counts
    // for nothing: read again without it, until a pass finds the same. A
    // removal that counts no more voids nothing, so each pass finds its
    // own; a log made so that none settles is read as the last pass has
    // it, the same on every machine.
    let mut void: HashSet<&str> = HashSet::new();
    for _ in 0..PASSES_MOST {
        let (read, found) = read_but(ordered, &parents, &void);
        if found == void {
            return read;
        }
        void = found;
    }
    read_but(ordered, &parents, &void).0
}

/// The log read through, but for the entries `void`; and the entries a
/// machine it removed signed that the removal does not follow.
fn read_but<'a>(
    ordered: &'a [(String, Body<Value>)],
    parents: &HashMap<&str, &[String]>,
    void: &HashSet<&str>,
) -> (Read, HashSet<&'a str>) {
    let mut read = Read::default();
    let mut unseen = HashSet::new();
    // The removals of each device's key, by their entries' hashes.
    let mut removals: HashMap<String, Vec<&str>> = HashMap::new();
    // The adds a machine removed signed that its removal did not see, by
    // what each follows.
    let mut voided: Vec<(&[String], Joined)> = Vec::new();
    for (hash, body) in ordered {
        let Ok(does) = Does::deserialize(&body.does) else {
            continue;
        };
        if void.contains(hash.as_str()) {
            if let Does::Add { device } = does {
                voided.push((&body.after, device));
            }
            continue;
        }
        if read.begun.is_none() {
            // Nothing counts before the network began.
            if let Does::Begin { network } = &does {
                read.begun = Some(*network);
                read.owners.push(*network);
                read.machines.push(Host {
                    key: body.signer.clone(),
                    name: None,
                    added_at: body.at,
                    removed_at: None,
                    doors: Vec::new(),
                    relay: None,
                    named_relay: false,
                    logins: Vec::new(),
                });
            }
            continue;
        }
        if !read.signs(&body.signer) {
            continue;
        }
        match does {
            Does::Begin { .. } => {}
            Does::Add { device } => {
                // After its key's removal, its own main pairing the window
                // again counts at its machine alone; the Person pairing it
                // with a code brings it back everywhere, in its place.
                let removals = removals.get(&device.key);
                let again = removals.is_some_and(|all| !all.is_empty());
                let only_at = (again && device.window_of.as_ref() == Some(&body.signer))
                    .then(|| body.signer.clone());
                let live = |one: &Member| one.removed_at.is_none() && one.device.key == device.key;
                // A removal wins over an add it does not come before.
                let removed = ended(parents, removals, &body.after);
                if removed {
                    continue;
                }
                let taken = (read.devices.iter_mut()).find(|one| {
                    one.device.id == device.id
                        || live(one) && (one.only_at.is_none() || one.only_at == only_at)
                });
                if let Some(one) = taken {
                    if one.device.id != device.id {
                        one.also.push(device.id);
                    }
                    continue;
                }
                let mut also = Vec::new();
                if only_at.is_none() {
                    for one in read.devices.iter_mut().filter(|one| live(one)) {
                        one.removed_at = Some(body.at);
                        also.extend(one.ids());
                    }
                }
                read.devices.push(Member {
                    device,
                    paired_at: body.signer.clone(),
                    added_at: body.at,
                    added_by: body.by,
                    removed_at: None,
                    seal: None,
                    only_at,
                    also,
                });
            }
            Does::Admit { machine } => {
                // A machine's key joins once: one removed is admitted no
                // more.
                if read.machines.iter().all(|one| one.key != machine.key) {
                    read.machines.push(Host {
                        key: machine.key,
                        name: Some(machine.name),
                        added_at: body.at,
                        removed_at: None,
                        doors: Vec::new(),
                        relay: None,
                        named_relay: false,
                        logins: Vec::new(),
                    });
                }
            }
            Does::Remove { key } if read.signs(&key) => {
                // What the removal follows, itself and all before it.
                let seen = ancestors(parents, &body.after);
                // Where two machines remove each other while apart, the
                // one longer in the network stays: its removal is read
                // when its turn comes, and this one counts for nothing.
                let place = |key: &str| read.machines.iter().position(|one| one.key == key);
                let removes_signer = |(other, theirs): &(String, Body<Value>)| {
                    theirs.signer == key
                        && !seen.contains(other.as_str())
                        && matches!(Does::deserialize(&theirs.does),
                            Ok(Does::Remove { key }) if key == body.signer)
                };
                let overruled = place(&key) < place(&body.signer)
                    && ordered
                        .iter()
                        .any(|one| !void.contains(one.0.as_str()) && removes_signer(one));
                if read.signing().count() == 1 || overruled {
                    continue;
                }
                if let Some(one) = read.machines.iter_mut().find(|one| one.key == key) {
                    one.removed_at = Some(body.at);
                }
                // Its own window goes with it, as its key's removal does.
                let own = |one: &&mut Member| {
                    one.removed_at.is_none() && one.device.window_of.as_ref() == Some(&key)
                };
                for one in read.devices.iter_mut().filter(own) {
                    one.removed_at = Some(body.at);
                    removals
                        .entry(one.device.key.clone())
                        .or_default()
                        .push(hash);
                }
                unseen.extend(
                    (ordered.iter())
                        .filter(|(other, signed)| signed.signer == key && other != hash)
                        .map(|(other, _)| other.as_str())
                        .filter(|other| !seen.contains(other)),
                );
            }
            Does::Remove { key } => {
                if let Some(one) = live(&mut read.devices, &key) {
                    one.removed_at = Some(body.at);
                }
                removals.entry(key).or_default().push(hash);
            }
            Does::Window { key } => {
                if let Some(one) = live(&mut read.devices, &key) {
                    one.device.window_of = Some(body.signer.clone());
                }
            }
            // A machine says its own doors, and no other's.
            Does::Doors { doors, relay } => {
                if let Some(one) = (read.machines.iter_mut()).find(|one| one.key == body.signer) {
                    one.doors = doors_said(doors);
                    one.relay = relay.as_deref().and_then(relay_said);
                    one.named_relay |= one.relay.is_some();
                }
            }
            // A machine says its own logins, and no other's.
            Does::Logins { logins } => {
                if let Some(one) = (read.machines.iter_mut()).find(|one| one.key == body.signer) {
                    one.logins = logins_said(logins);
                }
            }
            Does::Owner { person } => {
                if !read.owners.contains(&person) {
                    read.owners.push(person);
                }
            }
            // Any machine says the Person's Quiet: the last by `at` holds,
            // and of two at once, the one read later.
            Does::Quiet { person, quiet } => {
                let held = read.quiet.entry(person).or_insert(quiet);
                if quiet.at >= held.at {
                    *held = quiet;
                }
            }
            // Any machine says a device's seal key: the last by `at`
            // holds, as the device made it last.
            Does::Seal { key, seal } => {
                if let Some(one) = live(&mut read.devices, &key)
                    && (one.seal.as_ref()).is_none_or(|held| body.at >= held.at)
                {
                    one.seal = Some(Recipient {
                        recipient: seal,
                        at: body.at,
                    });
                }
            }
            // Any machine says the recovery phrase: the last by `at`
            // holds, as a Quiet does.
            Does::Recovery { recipient } => {
                if (read.recovery.as_ref()).is_none_or(|held| body.at >= held.at) {
                    read.recovery = Some(Recipient {
                        recipient,
                        at: body.at,
                    });
                }
            }
        }
    }
    // A void add's id was its key's device all the same, as long as it
    // counted: what was kept by it is that device's, where it counts on
    // every machine, but where a removal of its key ended it, or another
    // device has that id (#3712).
    for (after, device) in voided {
        let had = (read.devices.iter()).any(|one| one.ids().any(|id| id == device.id));
        if had || ended(parents, removals.get(&device.key), after) {
            continue;
        }
        let stands = (read.devices.iter_mut()).find(|one| one.stands(&device.key));
        if let Some(one) = stands {
            one.also.push(device.id);
        }
    }
    (read, unseen)
}

/// Whether one of `removals` of a key ends an add that follows `after`: a
/// removal wins over an add it does not come before.
fn ended(
    parents: &HashMap<&str, &[String]>,
    removals: Option<&Vec<&str>>,
    after: &[String],
) -> bool {
    let Some(removals) = removals.filter(|all| !all.is_empty()) else {
        return false;
    };
    // Walked once for them all: a log may hold thousands.
    let seen = ancestors(parents, after);
    removals.iter().any(|removal| !seen.contains(removal))
}

/// The entries `after` names and all those they follow.
fn ancestors<'a>(parents: &HashMap<&str, &'a [String]>, after: &'a [String]) -> HashSet<&'a str> {
    let mut seen = HashSet::new();
    let mut next: Vec<&str> = after.iter().map(String::as_str).collect();
    while let Some(hash) = next.pop() {
        if seen.insert(hash) {
            next.extend(
                (parents.get(hash).into_iter()).flat_map(|one| one.iter().map(String::as_str)),
            );
        }
    }
    seen
}

#[cfg(test)]
mod tests {
    use super::said::{DOORS_MOST, LOGINS_MOST};
    use super::*;
    use ring::rand::SystemRandom;

    fn key() -> Ed25519KeyPair {
        let made = Ed25519KeyPair::generate_pkcs8(&SystemRandom::new()).unwrap();
        Ed25519KeyPair::from_pkcs8(made.as_ref()).unwrap()
    }

    fn joined(key: u8) -> Joined {
        Joined {
            id: DeviceId::new(),
            key: URL_SAFE_NO_PAD.encode([key; 32]),
            name: format!("device {key}"),
            kind: DeviceKind::Phone,
            origin: None,
            window_of: None,
            invited: false,
        }
    }

    fn text(host: &Ed25519KeyPair) -> String {
        URL_SAFE_NO_PAD.encode(host.public_key())
    }

    fn add(device: &Joined) -> Does {
        Does::Add {
            device: Joined {
                id: DeviceId::new(),
                ..device.clone()
            },
        }
    }

    /// The log of `entries`, as a file has them.
    fn of(file: PathBuf, entries: Vec<Entry>) -> Log {
        let all = entries.len();
        Log::of(file, entries, all)
    }

    impl Log {
        /// [`Log::with`], kept; whether it took any.
        fn take(&mut self, entries: Vec<Entry>) -> std::io::Result<bool> {
            let Some(log) = self.with(entries)? else {
                return Ok(false);
            };
            log.keep()?;
            *self = log;
            Ok(true)
        }
    }

    /// The log with its entries as `change` leaves them, read anew.
    fn changed(log: Log, change: impl FnOnce(&mut Vec<Entry>)) -> Log {
        let mut entries = log.entries;
        change(&mut entries);
        of(log.file, entries)
    }

    /// The last entry of `log`, taken out of it.
    fn taken(log: &mut Log) -> Entry {
        let mut last = None;
        let left = std::mem::replace(log, of(PathBuf::new(), Vec::new()));
        *log = changed(left, |entries| last = entries.pop());
        last.unwrap()
    }

    #[test]
    fn the_devices_are_the_log_read_through_and_it_is_kept_as_written() {
        let state = tempfile::tempdir().unwrap();
        let host = key();
        let person = PersonId::new();
        let mut log = Log::begin(state.path(), &host, person, 1);
        let (phone, mac) = (joined(1), joined(2));
        let by = DeviceId::new();
        let does = Does::Add {
            device: phone.clone(),
        };
        log.write(&host, 2, Some(by), does).unwrap();
        log.write(
            &host,
            3,
            None,
            Does::Add {
                device: mac.clone(),
            },
        )
        .unwrap();
        let remove = Does::Remove {
            key: phone.key.clone(),
        };
        log.write(&host, 4, None, remove).unwrap();

        let log = Log::open(state.path(), &text(&host)).unwrap().unwrap();
        let read = log.read();
        assert_eq!(read.begun, Some(person));
        assert!(read.signs(&text(&host)));
        assert_eq!(read.devices.len(), 2);
        assert_eq!(read.devices[0].device, phone);
        assert_eq!(
            (read.devices[0].added_at, read.devices[0].added_by),
            (2, Some(by))
        );
        assert_eq!(read.devices[0].removed_at, Some(4), "removed, and said so");
        assert_eq!(read.devices[1].device, mac);

        // Another machine began it: put aside.
        assert!(Log::open(state.path(), &text(&key())).unwrap().is_none());
        assert!(state.path().join("network.unread").exists());
    }

    #[test]
    fn a_removal_wins_over_an_add_beside_it_and_an_add_after_it_lets_in_anew() {
        let state = tempfile::tempdir().unwrap();
        let host = key();
        let mut log = Log::begin(state.path(), &host, PersonId::new(), 1);
        let phone = joined(1);
        log.write(&host, 2, None, add(&phone)).unwrap();
        log.write(&host, 3, None, add(&phone)).unwrap();
        assert_eq!(log.read().devices.len(), 1, "one device for one key");

        // Beside the removal, as on a machine apart, a later add of its
        // key, by time, counts for nothing.
        log.write(&host, 9, None, add(&phone)).unwrap();
        let beside = taken(&mut log);
        let remove = Does::Remove {
            key: phone.key.clone(),
        };
        log.write(&host, 4, None, remove).unwrap();
        let mut log = changed(log, |entries| entries.push(beside));
        let devices = &log.read().devices;
        assert_eq!(devices.len(), 1);
        assert_eq!(devices[0].removed_at, Some(4), "it stays removed");

        // After the removal, the Person paired it again: another device.
        log.write(&host, 10, None, add(&phone)).unwrap();
        let devices = &log.read().devices;
        assert_eq!(devices.len(), 2);
        assert_eq!(devices[1].removed_at, None);
    }

    #[test]
    fn a_window_its_own_main_pairs_again_after_its_removal_counts_there_alone_until_a_code_pairs_it()
     {
        let state = tempfile::tempdir().unwrap();
        let (arc, mac) = (key(), key());
        let mut log = Log::begin(state.path(), &arc, PersonId::new(), 1);
        let machine = Admitted {
            key: text(&mac),
            name: "m1pro".to_owned(),
        };
        log.write(&arc, 2, None, Does::Admit { machine }).unwrap();
        let window = Joined {
            window_of: Some(text(&mac)),
            ..joined(1)
        };
        log.write(&mac, 3, None, add(&window)).unwrap();
        // Removed on arc, for the network.
        let remove = Does::Remove {
            key: window.key.clone(),
        };
        log.write(&arc, 4, None, remove).unwrap();
        // Its own main pairs it again on the Mac: as the Mac's alone, as
        // the IDs a Mac doubled before this read too.
        let anew = Joined {
            id: DeviceId::new(),
            ..window.clone()
        };
        log.write(&mac, 5, None, add(&anew)).unwrap();
        let devices = &log.read().devices;
        assert_eq!(devices.len(), 2);
        assert_eq!(devices[1].only_at, Some(text(&mac)));
        assert_eq!(devices[1].removed_at, None);
        // Paired with a code at a door, by arc's console, it is the
        // network's again, in the place of the Mac's own.
        let coded = Joined {
            id: DeviceId::new(),
            window_of: None,
            ..window
        };
        log.write(&arc, 6, None, add(&coded)).unwrap();
        let devices = &log.read().devices;
        assert_eq!(devices.len(), 3);
        assert_eq!(devices[1].removed_at, Some(6), "the Mac's own gives way");
        assert_eq!(
            (devices[2].only_at.as_ref(), devices[2].removed_at),
            (None, None)
        );
    }

    #[test]
    fn a_machine_removed_takes_its_own_window_with_it_and_no_other_device() {
        let state = tempfile::tempdir().unwrap();
        let (arc, mac) = (key(), key());
        let mut log = Log::begin(state.path(), &arc, PersonId::new(), 1);
        let machine = Admitted {
            key: text(&mac),
            name: "m1pro".to_owned(),
        };
        log.write(&arc, 2, None, Does::Admit { machine }).unwrap();
        let window = Joined {
            window_of: Some(text(&mac)),
            ..joined(1)
        };
        log.write(&mac, 3, None, add(&window)).unwrap();
        // A phone paired at the Mac's door is the network's, not the Mac's.
        log.write(&mac, 4, None, add(&joined(2))).unwrap();
        let remove = Does::Remove { key: text(&mac) };
        log.write(&arc, 5, None, remove).unwrap();
        let removed = |log: &Log| {
            (log.read().devices.iter())
                .map(|one| one.removed_at)
                .collect::<Vec<_>>()
        };
        assert_eq!(removed(&log), [Some(5), None]);
        // What the Mac signs from then on counts for nothing: its main
        // pairs its window again in vain.
        log.write(&mac, 6, None, add(&window)).unwrap();
        assert_eq!(removed(&log), [Some(5), None]);
        // The Person's pairing with a code at another door brings it back.
        let coded = Joined {
            window_of: None,
            ..window
        };
        log.write(&arc, 7, None, add(&coded)).unwrap();
        assert_eq!(removed(&log), [Some(5), None, None]);
    }

    #[test]
    fn an_entry_this_banda_does_not_know_keeps_its_place_and_hides_none_after_it() {
        let state = tempfile::tempdir().unwrap();
        let host = key();
        let mut log = Log::begin(state.path(), &host, PersonId::new(), 1);
        let remove = Does::Remove {
            key: "k".to_owned(),
        };
        log.write(&host, 2, None, remove).unwrap();
        // As a later Banda would write it.
        let mut log = changed(log, |entries| {
            let last = entries.last_mut().unwrap();
            last.body = last.body.replace(
                r#"{"does":"remove","key":"k"}"#,
                r#"{"does":"from_a_later_banda","what":"k"}"#,
            );
            last.signature = URL_SAFE_NO_PAD.encode(host.sign(&signed(&last.body)));
        });
        assert!(log.entries[1].body.contains("from_a_later_banda"));
        log.write(&host, 3, None, add(&joined(1))).unwrap();
        assert!(log.entries[2].body.contains(&log.entries[1].hash()));
        assert_eq!(log.read().devices.len(), 1);
    }

    #[test]
    fn the_person_s_quiet_said_last_holds_whichever_machine_said_it() {
        let state = tempfile::tempdir().unwrap();
        let (arc, mac) = (key(), key());
        let person = PersonId::new();
        let mut log = Log::begin(state.path(), &arc, person, 1);
        let machine = Admitted {
            key: text(&mac),
            name: "m1pro".to_owned(),
        };
        log.write(&arc, 2, None, Does::Admit { machine }).unwrap();
        let quiet = |until, at| Does::Quiet {
            person,
            quiet: Quiet { until, at },
        };
        log.write(&arc, 3, None, quiet(None, 3)).unwrap();
        assert_eq!(log.read().quiet[&person], Quiet { until: None, at: 3 });
        // The Mac turns it off later: that holds, and an earlier one said
        // after it, by a clock behind, does not.
        log.write(&mac, 4, None, quiet(Some(4), 4)).unwrap();
        log.write(&arc, 5, None, quiet(None, 2)).unwrap();
        let held = log.read().quiet[&person];
        assert_eq!(
            held,
            Quiet {
                until: Some(4),
                at: 4
            }
        );
        assert!(!held.holds(4));
        // As a machine reads it again from its file.
        let again = Log::open(state.path(), &text(&arc)).unwrap().unwrap();
        assert_eq!(again.read().quiet[&person], held);
    }

    /// What a machine says its owner goes by is the network's Person's
    /// (#5215), the network's own first; a machine says it of itself, while
    /// it signs, and what it said stays once it is removed.
    #[test]
    fn a_machine_says_what_its_own_owner_goes_by_while_it_signs() {
        let state = tempfile::tempdir().unwrap();
        let (arc, mac, stranger) = (key(), key(), key());
        let (network, on_mac, late) = (PersonId::new(), PersonId::new(), PersonId::new());
        let mut log = Log::begin(state.path(), &arc, network, 1);
        let owner = |person| Does::Owner { person };
        // Not in the network yet, it says nothing.
        log.write(&mac, 2, None, owner(late)).unwrap();
        assert!(!log.say_owner(&mac, 2, late));
        log.write(&arc, 3, None, admit(&mac)).unwrap();
        assert_eq!(log.read().owners, [network]);
        assert!(log.say_owner(&mac, 4, on_mac), "once");
        assert!(!log.say_owner(&mac, 5, on_mac), "and not again");
        log.write(&stranger, 6, None, owner(late)).unwrap();
        assert_eq!(log.read().owners, [network, on_mac]);

        log.write(&arc, 7, None, remove(&text(&mac))).unwrap();
        log.write(&mac, 8, None, owner(late)).unwrap();
        assert_eq!(log.read().owners, [network, on_mac]);
        let again = Log::open(state.path(), &text(&arc)).unwrap().unwrap();
        assert_eq!(again.read().owners, [network, on_mac]);
    }

    #[test]
    fn a_machine_says_its_own_doors_and_what_it_says_last_holds() {
        let state = tempfile::tempdir().unwrap();
        let (arc, mac, stranger) = (key(), key(), key());
        let mut log = Log::begin(state.path(), &arc, PersonId::new(), 1);
        let machine = Admitted {
            key: text(&mac),
            name: "m1pro".to_owned(),
        };
        log.write(&arc, 2, None, Does::Admit { machine }).unwrap();
        let doors = |doors: &[&str]| Does::Doors {
            doors: doors.iter().map(|door| (*door).to_owned()).collect(),
            relay: None,
        };
        log.write(&arc, 3, None, doors(&["https://arc.example.ts.net"]))
            .unwrap();
        // Only a plain https address is a door, each once.
        let said = [
            "https://m1pro.example.ts.net:8443",
            "http://m1pro.example.ts.net",
            "https://m1pro.example.ts.net/ws",
            "https://m1pro.example.ts.net:8443",
        ];
        log.write(&mac, 4, None, doors(&said)).unwrap();
        // One that is no machine of the network says nothing.
        log.write(&stranger, 5, None, doors(&["https://evil.example"]))
            .unwrap();
        let machines = &log.read().machines;
        assert_eq!(machines[0].doors, ["https://arc.example.ts.net"]);
        assert_eq!(machines[1].doors, ["https://m1pro.example.ts.net:8443"]);

        // Said again, all of them: what it said before holds no more.
        log.write(&arc, 6, None, doors(&[])).unwrap();
        assert!(log.read().machines[0].doors.is_empty());
        let many: Vec<String> = (0..DOORS_MOST + 3)
            .map(|at| format!("https://m{at}.example.ts.net"))
            .collect();
        log.write(
            &mac,
            7,
            None,
            Does::Doors {
                doors: many,
                relay: None,
            },
        )
        .unwrap();
        assert_eq!(log.read().machines[1].doors.len(), DOORS_MOST);

        // Kept as written: a log opened again reads the same.
        let again = Log::open(state.path(), &text(&arc)).unwrap().unwrap();
        assert_eq!(again.read().machines[1].doors.len(), DOORS_MOST);
    }

    #[test]
    fn a_machine_says_its_relay_beside_its_doors_and_an_entry_from_before_says_none() {
        let state = tempfile::tempdir().unwrap();
        let (arc, stranger) = (key(), key());
        let mut log = Log::begin(state.path(), &arc, PersonId::new(), 1);
        let said = |relay: &str| Does::Doors {
            doors: vec!["https://arc.example.ts.net".to_owned()],
            relay: Some(relay.to_owned()),
        };
        log.write(&arc, 2, None, said("https://relay.example.net"))
            .unwrap();
        let arc_reads = |log: &Log| log.read().machines[0].clone();
        assert_eq!(
            arc_reads(&log).relay.as_deref(),
            Some("https://relay.example.net")
        );
        assert_eq!(arc_reads(&log).doors, ["https://arc.example.ts.net"]);
        // One that is no relay's address is none; and one that is no
        // machine of the network says nothing.
        log.write(&arc, 3, None, said("ftp://relay.example.net"))
            .unwrap();
        assert_eq!(arc_reads(&log).relay, None);
        log.write(&arc, 4, None, said("https://relay.example.net"))
            .unwrap();
        log.write(&stranger, 5, None, said("https://evil.example"))
            .unwrap();
        assert_eq!(
            arc_reads(&log).relay.as_deref(),
            Some("https://relay.example.net")
        );
        // Said again with none, it holds no more.
        log.write(
            &arc,
            6,
            None,
            Does::Doors {
                doors: Vec::new(),
                relay: None,
            },
        )
        .unwrap();
        assert_eq!(arc_reads(&log).relay, None);

        // An entry from before says none, and writes as it was.
        let before =
            serde_json::json!({ "does": "doors", "doors": ["https://arc.example.ts.net"] });
        let read = Does::deserialize(&before).unwrap();
        assert_eq!(
            read,
            Does::Doors {
                doors: vec!["https://arc.example.ts.net".to_owned()],
                relay: None
            }
        );
        assert_eq!(serde_json::to_value(&read).unwrap(), before);
        // And an engine from before, Stable 0.2697's, which knows no relay,
        // takes an entry written now: it checks the signature over the
        // body's very text (`Entry::checked`, the same there), and its
        // `doors` has no `deny_unknown_fields`, so it reads the doors.
        #[derive(Deserialize)]
        #[serde(tag = "does", rename_all = "snake_case")]
        enum Before {
            Doors { doors: Vec<String> },
        }
        let written = (log.entries().iter())
            .find(|one| one.body.contains("\"relay\""))
            .unwrap();
        let body = written.checked().expect("signed over the text written");
        let Before::Doors { doors } = Before::deserialize(&body.does).unwrap();
        assert_eq!(doors, ["https://arc.example.ts.net"]);
    }

    #[test]
    fn a_machine_says_its_own_logins_and_what_it_says_last_holds() {
        let state = tempfile::tempdir().unwrap();
        let (arc, stranger) = (key(), key());
        let mut log = Log::begin(state.path(), &arc, PersonId::new(), 1);
        let login = |id: usize| SaidLogin {
            harness: "claude".to_owned(),
            id: format!("{id}"),
            email: None,
            name: format!("C{id}"),
            mark: "C".to_owned(),
            icon: None,
            colour: 0,
            named_at: 0,
        };
        let logins = |ids: std::ops::Range<usize>| Does::Logins {
            logins: ids.map(login).collect(),
        };
        log.write(&arc, 2, None, logins(0..LOGINS_MOST + 3))
            .unwrap();
        assert_eq!(log.read().machines[0].logins.len(), LOGINS_MOST);
        // Long ones are said while their entry fits.
        let long = |id: usize| SaidLogin {
            name: "n".repeat(500),
            ..login(id)
        };
        let said = logins_said((0..LOGINS_MOST).map(long).collect());
        let fit = said.len();
        assert!(fit > 0 && fit < LOGINS_MOST);
        log.write(&arc, 2, None, Does::Logins { logins: said })
            .unwrap();
        // One that is no machine of the network says nothing.
        log.write(&stranger, 3, None, logins(0..1)).unwrap();
        assert_eq!(log.read().machines.len(), 1);
        assert_eq!(log.read().machines[0].logins.len(), fit);
        log.write(&arc, 4, None, logins(5..6)).unwrap();
        assert_eq!(log.read().machines[0].logins, [login(5)]);
        // Kept as written: a log opened again reads the same.
        let again = Log::open(state.path(), &text(&arc)).unwrap().unwrap();
        assert_eq!(again.read().machines[0].logins, [login(5)]);
    }

    #[test]
    fn an_entry_counts_only_where_a_machine_of_the_network_signed_it() {
        let state = tempfile::tempdir().unwrap();
        let (host, stranger) = (key(), key());
        let mut log = Log::begin(state.path(), &host, PersonId::new(), 1);
        log.write(&stranger, 2, None, add(&joined(1))).unwrap();
        assert!(log.read().devices.is_empty(), "no machine of the network");

        // A body changed after it was signed is no entry.
        log.write(&host, 3, None, add(&joined(2))).unwrap();
        let log = changed(log, |entries| {
            let last = entries.last_mut().unwrap();
            last.body = last.body.replace("device 2", "device 3");
        });
        assert!(log.read().devices.is_empty(), "its signature fails");
    }

    #[test]
    fn entries_written_apart_are_read_in_one_order_wherever_they_are() {
        let state = tempfile::tempdir().unwrap();
        let host = key();
        let mut log = Log::begin(state.path(), &host, PersonId::new(), 1);
        // Two entries that follow the same head, as two machines apart
        // would write them.
        let head = log.entries.clone();
        log.write(&host, 5, None, add(&joined(1))).unwrap();
        let one = taken(&mut log);
        log.write(&host, 3, None, add(&joined(2))).unwrap();
        let other = taken(&mut log);
        let read = |entries: Vec<Entry>| {
            let log = of(PathBuf::new(), entries);
            (log.read().devices.iter())
                .map(|one| one.device.name.clone())
                .collect::<Vec<_>>()
        };
        let a = read([head.clone(), vec![one.clone(), other.clone()]].concat());
        let b = read([head, vec![other, one]].concat());
        assert_eq!(a, b, "the same order, whatever the file's");
        assert_eq!(a, ["device 2", "device 1"], "the earlier first");
    }

    fn admit(host: &Ed25519KeyPair) -> Does {
        Does::Admit {
            machine: Admitted {
                key: text(host),
                name: "devbox".to_owned(),
            },
        }
    }

    fn remove(key: &str) -> Does {
        Does::Remove {
            key: key.to_owned(),
        }
    }

    fn names(log: &Log) -> Vec<String> {
        let live = |one: &&Member| one.removed_at.is_none();
        (log.read().devices.iter().filter(live))
            .map(|one| one.device.name.clone())
            .collect()
    }

    #[test]
    fn a_machine_admitted_signs_and_two_logs_written_apart_come_to_the_same() {
        let (at_arc, at_mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let (arc, mac) = (key(), key());
        let mut on_arc = Log::begin(at_arc.path(), &arc, PersonId::new(), 1);
        // Before it is admitted, the Mac signs nothing here.
        on_arc.write(&mac, 2, None, add(&joined(1))).unwrap();
        on_arc.write(&arc, 3, None, admit(&mac)).unwrap();
        on_arc.write(&arc, 3, None, admit(&mac)).unwrap();
        assert_eq!(on_arc.read().machines.len(), 2, "admitted once");
        assert!(names(&on_arc).is_empty());

        // The Mac keeps that log, and each writes while apart.
        let mut on_mac = Log::joined(at_mac.path(), on_arc.entries().to_vec()).unwrap();
        assert!(on_mac.read().signs(&text(&mac)));
        on_mac.write(&mac, 5, None, add(&joined(2))).unwrap();
        on_arc.write(&arc, 4, None, add(&joined(3))).unwrap();
        assert!(on_arc.take(on_mac.entries().to_vec()).unwrap());
        assert!(on_mac.take(on_arc.entries().to_vec()).unwrap());
        assert!(
            !on_mac.take(on_arc.entries().to_vec()).unwrap(),
            "nothing new"
        );
        assert_eq!(names(&on_arc), ["device 3", "device 2"]);
        assert_eq!(names(&on_arc), names(&on_mac));

        // What follows both is one entry after two.
        on_arc.write(&arc, 6, None, remove(&joined(2).key)).unwrap();
        assert!(on_arc.entries().last().unwrap().body.contains(r#"","#));
        on_mac.take(on_arc.entries().to_vec()).unwrap();
        assert_eq!(names(&on_mac), ["device 3"], "a removal holds everywhere");

        // Read again from the file, the same.
        let again = Log::open(at_mac.path(), &text(&mac)).unwrap().unwrap();
        assert_eq!(names(&again), names(&on_mac));
    }

    #[test]
    fn a_machine_removed_signs_nothing_its_removal_did_not_see_and_comes_back_no_more() {
        let state = tempfile::tempdir().unwrap();
        let (arc, mac) = (key(), key());
        let mut on_arc = Log::begin(state.path(), &arc, PersonId::new(), 1);
        on_arc.write(&arc, 2, None, remove(&text(&arc))).unwrap();
        assert!(on_arc.read().signs(&text(&arc)), "the last is not removed");
        on_arc.write(&arc, 3, None, admit(&mac)).unwrap();
        let mut on_mac = Log::joined(state.path(), on_arc.entries().to_vec()).unwrap();
        on_mac.append(&mac, 4, None, add(&joined(1))).unwrap();
        on_arc.take(on_mac.entries().to_vec()).unwrap();
        assert_eq!(
            names(&on_arc),
            ["device 1"],
            "what it added while it signed"
        );

        // Apart, the Mac adds a device, earlier by its clock, and arc
        // removes the Mac: the removal did not see it.
        on_mac.append(&mac, 5, None, add(&joined(2))).unwrap();
        on_mac.append(&mac, 5, None, remove(&text(&arc))).unwrap();
        on_arc.write(&arc, 9, None, remove(&text(&mac))).unwrap();
        on_arc.take(on_mac.entries().to_vec()).unwrap();
        assert!(!on_arc.read().signs(&text(&mac)));
        assert!(
            on_arc.read().signs(&text(&arc)),
            "its removal of arc is void"
        );
        assert_eq!(names(&on_arc), ["device 1"]);
        // The Mac reads the same, once it has both.
        let on_mac = of(PathBuf::new(), on_arc.entries().to_vec());
        assert!(!on_mac.read().signs(&text(&mac)));

        // Its key is admitted no more.
        on_arc.write(&arc, 10, None, admit(&mac)).unwrap();
        assert!(!on_arc.read().signs(&text(&mac)));
    }

    /// An add that is void later gives its id to the device of its key all
    /// the same, so what was kept by that id stays the device's; one a
    /// removal of its key ended gives nothing (#3712).
    #[test]
    fn a_void_add_s_id_stays_its_device_s_but_where_a_removal_ended_it() {
        let dirs = [(); 3].map(|()| tempfile::tempdir().unwrap());
        let (arc, mac, devbox) = (key(), key(), key());
        let mut on_arc = Log::begin(dirs[0].path(), &arc, PersonId::new(), 1);
        on_arc.write(&arc, 2, None, admit(&mac)).unwrap();
        on_arc.write(&arc, 3, None, admit(&devbox)).unwrap();
        let mut on_mac = Log::joined(dirs[1].path(), on_arc.entries().to_vec()).unwrap();
        let mut on_devbox = Log::joined(dirs[2].path(), on_arc.entries().to_vec()).unwrap();
        // Apart, arc and the Mac each pair the phone, and devbox removes
        // arc without seeing arc's add.
        let (by_arc, by_mac) = (joined(1), joined(1));
        let adds = |device: &Joined| Does::Add {
            device: device.clone(),
        };
        on_arc.append(&arc, 4, None, adds(&by_arc)).unwrap();
        on_mac.append(&mac, 5, None, adds(&by_mac)).unwrap();
        on_devbox
            .append(&devbox, 6, None, remove(&text(&arc)))
            .unwrap();
        on_devbox.take(on_arc.entries().to_vec()).unwrap();
        on_devbox.take(on_mac.entries().to_vec()).unwrap();
        let phone = |log: &Log| {
            let live = |one: &&Member| one.removed_at.is_none();
            let found: Vec<_> = log.read().devices.iter().filter(live).cloned().collect();
            let [one] = found.as_slice() else {
                panic!("one phone: {found:?}")
            };
            (one.device.id, one.also.clone())
        };
        assert!(!on_devbox.read().signs(&text(&arc)));
        assert_eq!(phone(&on_devbox), (by_mac.id, vec![by_arc.id]));

        // The Mac removes the phone, having seen only its own add, and
        // pairs it anew: arc's add, which that removal did not see, is
        // ended with the rest.
        let again = joined(1);
        on_mac.append(&mac, 7, None, remove(&by_mac.key)).unwrap();
        on_devbox.take(on_mac.entries().to_vec()).unwrap();
        on_devbox.append(&mac, 8, None, adds(&again)).unwrap();
        assert_eq!(phone(&on_devbox), (again.id, Vec::new()));
    }

    #[test]
    fn another_networks_beginning_takes_nothing_over() {
        let state = tempfile::tempdir().unwrap();
        let (arc, stranger) = (key(), key());
        let mut on_arc = Log::begin(state.path(), &arc, PersonId::new(), 5);
        on_arc.write(&arc, 6, None, add(&joined(1))).unwrap();
        // An earlier beginning, with a device of its own.
        let mut theirs = Log::begin(state.path(), &stranger, PersonId::new(), 1);
        (theirs.append(&stranger, 2, None, add(&joined(2)))).unwrap();
        // Handed, none of it is kept; in the file by hand, none is read.
        assert!(!on_arc.take(theirs.entries().to_vec()).unwrap());
        assert_eq!(on_arc.entries().len(), 2);
        let both = [on_arc.entries(), theirs.entries()].concat();
        let on_arc = of(PathBuf::new(), both);
        assert!(on_arc.read().signs(&text(&arc)));
        assert!(!on_arc.read().signs(&text(&stranger)));
        assert_eq!(names(&on_arc), ["device 1"]);
    }

    #[test]
    fn a_removal_by_a_machine_that_counts_no_more_voids_nothing() {
        let state = tempfile::tempdir().unwrap();
        let (m1, m2, m3, m4) = (key(), key(), key(), key());
        let mut on_m1 = Log::begin(state.path(), &m1, PersonId::new(), 1);
        on_m1.write(&m1, 2, None, admit(&m2)).unwrap();
        on_m1.write(&m1, 3, None, admit(&m4)).unwrap();
        let base = on_m1.entries().to_vec();
        // Apart: the second admits a third, which removes the fourth; the
        // fourth adds a device; and the first removes the second, having
        // seen none of it.
        let mut on_m2 = Log::joined(state.path(), base.clone()).unwrap();
        on_m2.append(&m2, 5, None, admit(&m3)).unwrap();
        (on_m2.append(&m3, 6, None, remove(&text(&m4)))).unwrap();
        let mut on_m4 = Log::joined(state.path(), base).unwrap();
        on_m4.append(&m4, 7, None, add(&joined(1))).unwrap();
        on_m1.write(&m1, 8, None, remove(&text(&m2))).unwrap();
        assert!(on_m1.take(on_m2.entries().to_vec()).unwrap());
        assert!(on_m1.take(on_m4.entries().to_vec()).unwrap());
        // The third was never admitted, so the fourth stays and signs.
        let read = on_m1.read();
        assert!(!read.signs(&text(&m2)) && !read.signs(&text(&m3)));
        assert!(read.signs(&text(&m4)));
        assert_eq!(names(&on_m1), ["device 1"]);
    }

    #[test]
    fn a_machine_says_which_device_is_its_own_window() {
        let state = tempfile::tempdir().unwrap();
        let (arc, mac) = (key(), key());
        let mut log = Log::begin(state.path(), &arc, PersonId::new(), 1);
        let desk = joined(1);
        log.write(&arc, 2, None, add(&desk)).unwrap();
        log.write(&arc, 3, None, admit(&mac)).unwrap();
        let window = Does::Window {
            key: desk.key.clone(),
        };
        log.write(&mac, 4, None, window).unwrap();
        let read = &log.read().devices;
        assert_eq!(read.len(), 1);
        assert_eq!(read[0].device.window_of, Some(text(&mac)));
    }

    #[test]
    fn an_entry_no_machine_would_read_is_not_written_and_a_log_too_long_is_not_taken() {
        let state = tempfile::tempdir().unwrap();
        let host = key();
        let mut log = Log::begin(state.path(), &host, PersonId::new(), 1);
        let long = Joined {
            origin: Some("o".repeat(BODY_MOST)),
            ..joined(1)
        };
        let refused = log.write(&host, 2, None, add(&long)).unwrap_err();
        assert_eq!(refused.kind(), std::io::ErrorKind::InvalidInput);
        assert_eq!(log.entries().len(), 1);
        log.write(&host, 3, None, add(&joined(2))).unwrap();
        assert_eq!(names(&log), ["device 2"], "what follows is read");

        let many = vec![log.entries()[1].clone(); ENTRIES_MOST + 1];
        assert!(log.take(many).is_err());
        assert!(
            Log::joined(
                state.path(),
                vec![log.entries()[0].clone(); ENTRIES_MOST + 1]
            )
            .is_err()
        );
        assert_eq!(log.entries().len(), 2);
    }
}
