//! The network's log (ADR 0164, decisions 3 to 5): which devices are the
//! Person's, as entries this machine signs with its host key and keeps in
//! `network.json` in the engine's state. The devices are the log read
//! through ([`Log::read`]); nothing else says who is paired.
//!
//! Each entry names the entries it follows by their hashes, so the log is
//! a small graph that two machines writing while apart join again; it is
//! read in that order, the earlier first where two follow the same. The
//! first entry begins the network and names it by its Person; its signer
//! is the network's first machine. An entry counts only where a machine
//! of the network signed it. A removal wins over an `add` of its key
//! written beside it, as on another machine apart; an `add` that follows
//! the removal, as the Person pairs the device again, lets it in anew.
//!
//! An entry's body is kept as the very text that was signed, so an entry
//! this Banda cannot read, as a later one's, is kept, ordered and skipped.
//! Each signature is checked once, as the log is opened.

use crate::DeviceKind;
use banda_kernel::{DeviceId, PersonId};
use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use ring::digest;
use ring::signature::{ED25519, Ed25519KeyPair, KeyPair, UnparsedPublicKey};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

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
    /// The member of `key` is let in no more.
    Remove { key: String },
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
    /// When it was added, in ms since the epoch.
    pub added_at: i64,
    /// The device whose gesture added it; none for the console.
    pub added_by: Option<DeviceId>,
    /// When a machine removed it; none while it is paired.
    pub removed_at: Option<i64>,
}

/// The log read through.
#[derive(Clone, Debug, Default)]
pub(crate) struct Read {
    /// The Person the network is, and its first machine, by its host key;
    /// none before it began.
    pub begun: Option<(PersonId, String)>,
    /// The devices it added, the oldest first.
    pub devices: Vec<Member>,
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

/// An entry as the file keeps it.
#[derive(Clone, Debug, Deserialize, Serialize)]
struct Signed {
    /// The body, as the text that was signed.
    body: String,
    /// Its signature, by the signer's host key, as base64url.
    signature: String,
}

impl Signed {
    /// What names it in the entries that follow it.
    fn hash(&self) -> String {
        URL_SAFE_NO_PAD.encode(digest::digest(&digest::SHA256, self.body.as_bytes()))
    }

    /// Its body, where it reads and its signer signed it.
    fn checked(&self) -> Option<Body<Value>> {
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
    entries: Vec<Signed>,
    /// Those that read and are signed, each with its hash, after those it
    /// follows.
    ordered: Vec<(String, Body<Value>)>,
    read: Read,
}

impl Log {
    /// The log kept in `state` where this machine, of `host_key`, began
    /// it; none where no network began here yet. A log that does not read,
    /// or that another machine began, as where this one's host key was
    /// made again, is put aside: a network begins anew, and its devices
    /// join again.
    pub fn open(state: &Path, host_key: &str) -> std::io::Result<Option<Log>> {
        let file = state.join(FILE);
        let bytes = match std::fs::read(&file) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(error),
        };
        match serde_json::from_slice(&bytes) {
            Ok(entries) => {
                let log = Log::of(file.clone(), entries);
                if log
                    .read
                    .begun
                    .as_ref()
                    .is_some_and(|(_, by)| by == host_key)
                {
                    return Ok(Some(log));
                }
                tracing::warn!("another machine began this network's log: it is put aside");
            }
            Err(error) => {
                tracing::warn!(%error, "the network's log does not read: it is put aside")
            }
        }
        crate::set_aside(&file, "unread")?;
        Ok(None)
    }

    /// A network that begins here, as the Person `network` is, with this
    /// machine, which `host` is, its first; not kept until [`Log::keep`].
    pub fn begin(state: &Path, host: &Ed25519KeyPair, network: PersonId, at: i64) -> Log {
        let mut log = Log::of(state.join(FILE), Vec::new());
        log.append(host, at, None, Does::Begin { network });
        log
    }

    /// The log of `entries`, each checked and ordered once.
    fn of(file: PathBuf, entries: Vec<Signed>) -> Log {
        let ordered = ordered(&entries);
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
    /// the log; a log that was not kept stays as it was.
    pub fn write(
        &mut self,
        host: &Ed25519KeyPair,
        at: i64,
        by: Option<DeviceId>,
        does: Does,
    ) -> std::io::Result<()> {
        let read = self.read.clone();
        self.append(host, at, by, does);
        let kept = self.keep();
        if kept.is_err() {
            self.entries.pop();
            self.ordered.pop();
            self.read = read;
        }
        kept
    }

    /// Adds an entry `does`, signed by `host`, after the heads of the log:
    /// the entries that are signed and that no other follows. Not kept
    /// until [`Log::keep`].
    pub fn append(&mut self, host: &Ed25519KeyPair, at: i64, by: Option<DeviceId>, does: Does) {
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
        let signature = URL_SAFE_NO_PAD.encode(host.sign(&signed(&text)));
        let entry = Signed {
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
    }

    /// Writes the log's file, whole.
    pub fn keep(&self) -> std::io::Result<()> {
        crate::keep_json(&self.file, &self.entries)
    }
}

/// The entries of `entries` that read and are signed, each with its hash,
/// after those it follows, the earlier first where two may go next; one
/// that follows an entry the log lacks waits for it, and is skipped.
fn ordered(entries: &[Signed]) -> Vec<(String, Body<Value>)> {
    let mut left: Vec<(String, Body<Value>)> = (entries.iter())
        .filter_map(|one| Some((one.hash(), one.checked()?)))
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
    let mut read = Read::default();
    // The removals of each key, by their entries' hashes.
    let mut removals: HashMap<String, Vec<&str>> = HashMap::new();
    for (hash, body) in ordered {
        let Ok(does) = Does::deserialize(&body.does) else {
            continue;
        };
        let Some((_, machine)) = &read.begun else {
            // Nothing counts before the network began.
            if let (Does::Begin { network }, true) = (&does, body.after.is_empty()) {
                read.begun = Some((*network, body.signer.clone()));
            }
            continue;
        };
        if *machine != body.signer {
            continue;
        }
        match does {
            Does::Begin { .. } => {}
            Does::Add { device } => {
                let live = |one: &Member| one.removed_at.is_none() && one.device.key == device.key;
                let taken =
                    (read.devices.iter()).any(|one| one.device.id == device.id || live(one));
                // A removal wins over an add it does not come before.
                let removed = (removals.get(&device.key).into_iter().flatten())
                    .any(|removal| !follows(&parents, &body.after, removal));
                if taken || removed {
                    continue;
                }
                read.devices.push(Member {
                    device,
                    added_at: body.at,
                    added_by: body.by,
                    removed_at: None,
                });
            }
            Does::Remove { key } => {
                let live = (read.devices.iter_mut())
                    .find(|one| one.device.key == key && one.removed_at.is_none());
                if let Some(one) = live {
                    one.removed_at = Some(body.at);
                }
                removals.entry(key).or_default().push(hash);
            }
        }
    }
    read
}

/// Whether the entries `after` names, or those they follow, take in the
/// entry `target`.
fn follows(parents: &HashMap<&str, &[String]>, after: &[String], target: &str) -> bool {
    let mut seen = HashSet::new();
    let mut next: Vec<&str> = after.iter().map(String::as_str).collect();
    while let Some(hash) = next.pop() {
        if hash == target {
            return true;
        }
        if seen.insert(hash) {
            next.extend(
                (parents.get(hash).into_iter()).flat_map(|one| one.iter().map(String::as_str)),
            );
        }
    }
    false
}

#[cfg(test)]
mod tests {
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

    /// The log with its entries as `change` leaves them, read anew.
    fn changed(log: Log, change: impl FnOnce(&mut Vec<Signed>)) -> Log {
        let mut entries = log.entries;
        change(&mut entries);
        Log::of(log.file, entries)
    }

    /// The last entry of `log`, taken out of it.
    fn taken(log: &mut Log) -> Signed {
        let mut last = None;
        let left = std::mem::replace(log, Log::of(PathBuf::new(), Vec::new()));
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
        assert_eq!(read.begun, Some((person, text(&host))));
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
                r#"{"does":"doors","doors":[]}"#,
            );
            last.signature = URL_SAFE_NO_PAD.encode(host.sign(&signed(&last.body)));
        });
        assert!(log.entries[1].body.contains("doors"));
        log.write(&host, 3, None, add(&joined(1))).unwrap();
        assert!(log.entries[2].body.contains(&log.entries[1].hash()));
        assert_eq!(log.read().devices.len(), 1);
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
        let read = |entries: Vec<Signed>| {
            let log = Log::of(PathBuf::new(), entries);
            (log.read().devices.iter())
                .map(|one| one.device.name.clone())
                .collect::<Vec<_>>()
        };
        let a = read([head.clone(), vec![one.clone(), other.clone()]].concat());
        let b = read([vec![other, one], head].concat());
        assert_eq!(a, b, "the same order, whatever the file's");
        assert_eq!(a, ["device 2", "device 1"], "the earlier first");
    }
}
