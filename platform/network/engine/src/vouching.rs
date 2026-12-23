//! The word of a machine that a device is of its network now, said for
//! one connection at one door (#2771). A member's device brings its own
//! network's log there to come in as the Person that network is, and a
//! log cannot say it is the newest. So the door takes a log only with
//! this word, by a machine that signs for that network, for that very
//! log, door and connection ([`message`]). A machine says it by what it
//! knows of its network now (#5198).
//!
//! Both sides are here: `network.vouch`, which a device asks of its own
//! machine, and [`said`], the one reader of a network brought.

use crate::{Entry, Paired, host_key_fits, is_key, log};
use banda_kernel::devices::{Devices as _, PROTOCOLS};
use banda_kernel::{DeviceId, PersonId, Refusal};
use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use ring::digest;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

/// The protocol from which a door asks a member's device for its own
/// network: at an older one she comes in as a Person new there, so what
/// brings a network can say so first.
const ASKED_FROM: u32 = 4;

/// Whether this engine's door asks for a network: none does while the
/// protocols it says end below [`ASKED_FROM`], until the rest of #2771 is
/// in. A test tries it before: this crate's, and in a debug build alone
/// an engine started with `BANDA_TEST_NETWORK`. Held by
/// engine/tests/door.rs.
pub(crate) fn asked_for() -> bool {
    let tried = cfg!(debug_assertions) && std::env::var_os("BANDA_TEST_NETWORK").is_some();
    PROTOCOLS.max >= ASKED_FROM || cfg!(test) || tried
}

/// The most a network and the word for it take, as JSON: what a door
/// takes of one (the kernel's `NETWORK_MOST`).
const VOUCHED_MOST: usize = 1 << 20;

/// The door a device brings its network to: what its `challenge` said.
#[derive(Debug, Deserialize, JsonSchema, TS)]
#[ts(export, export_to = "network/")]
pub struct Vouch {
    /// The door's nonce on the connection the device asks on.
    pub nonce: String,
    /// The door's host key, as it proved it.
    pub host_key: String,
}

/// A network as a device brings it to another Person's machine: the
/// `network` frame's `brought`, whole.
#[derive(Debug, Deserialize, Serialize, TS)]
#[ts(export, export_to = "network/")]
pub struct Vouched {
    /// The network's log.
    pub entries: Vec<Entry>,
    /// The machine that says the device is of it now, by its host key.
    pub by: String,
    /// That key's signature: for this door's connection, this device and
    /// these entries alone.
    pub sig: String,
}

/// What a machine signs to vouch for the device of `key` at the door of
/// `host_key`, on the connection the door gave `nonce`, by the log of
/// `entries` and no other: a machine that left a network for another
/// keeps its key, and its word for the one is none for the other.
fn message(nonce: &str, host_key: &str, key: &str, entries: &[Entry]) -> String {
    let mut log = digest::Context::new(&digest::SHA256);
    // Each text by its own digest, so none runs into the next.
    for text in entries.iter().flat_map(|one| [&one.body, &one.signature]) {
        log.update(digest::digest(&digest::SHA256, text.as_bytes()).as_ref());
    }
    let log = URL_SAFE_NO_PAD.encode(log.finish());
    format!("banda-network/vouch/1\n{nonce}\n{host_key}\n{key}\n{log}")
}

impl Paired {
    /// This machine's network, and its word that `device`, whose session
    /// asks, is of it now, for the door `at` names. Refused to whatever is
    /// no device of the owner's network that every machine of it counts:
    /// a program on the machine, an Agent, a member's device, or one
    /// removed.
    pub(crate) fn vouch(&self, device: Option<DeviceId>, at: Vouch) -> Result<Vouched, Refusal> {
        let Vouch { nonce, host_key } = at;
        host_key_fits(&host_key)?;
        // As long as a key: no line of the text signed is another's.
        if !is_key(&nonce) {
            return Err(Refusal::invalid(
                "A door's nonce is 32 bytes, as base64url.",
            ));
        }
        let (key, entries) = {
            let log = self.0.log.lock().unwrap();
            let asks = |one: &&log::Member| {
                one.ids().any(|id| Some(id) == device) && one.stands(&one.device.key)
            };
            let one = log.read().devices.iter().find(asks).ok_or_else(|| {
                Refusal::forbidden(
                    "Only a device of this machine's owner brings their network along.",
                )
            })?;
            (one.device.key.clone(), log.entries().to_vec())
        };
        let signed = message(&nonce, &host_key, &key, &entries);
        fitting(Vouched {
            entries,
            by: self.host_key_text(),
            sig: URL_SAFE_NO_PAD.encode(self.sign(signed.as_bytes())),
        })
    }
}

/// `vouched`, where a door takes as much: said before the device asks
/// there, so its invitation is not used in vain.
fn fitting(vouched: Vouched) -> Result<Vouched, Refusal> {
    match serde_json::to_string(&vouched) {
        Ok(said) if said.len() <= VOUCHED_MOST => Ok(vouched),
        _ => Err(Refusal::conflict(
            "Your network is too large to bring to another machine.",
        )),
    }
}

/// The Person and the root the network `brought` says, to the device of
/// `key` that asks at the door of `host_key` on the connection the door
/// gave `nonce`: where its log reads whole, has `key` as a device, and a
/// machine that signs for it says so of this connection. None otherwise.
pub(crate) fn said(
    brought: Value,
    nonce: &str,
    host_key: &str,
    key: &str,
) -> Option<(PersonId, String)> {
    let Vouched { entries, by, sig } = serde_json::from_value(brought).ok()?;
    // Before the log is read, which is more work.
    let signed = message(nonce, host_key, key, &entries);
    if !banda_link::verify(&by, signed.as_bytes(), &sig) {
        return None;
    }
    let read = log::Log::brought(entries).ok()?;
    if !read.signs(&by) || !read.devices.iter().any(|one| one.stands(key)) {
        return None;
    }
    Some((read.begun?, read.root()?.to_owned()))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::invited::Owner;
    use serde_json::json;

    /// The nonce of the connection the tests' `asking` asks on.
    pub(crate) const NONCE: u8 = 200;

    /// 32 bytes of `byte`, as a nonce and a key are said.
    pub(crate) fn nonce(byte: u8) -> String {
        URL_SAFE_NO_PAD.encode([byte; 32])
    }

    /// `person`'s own machine, with the device of `byte`'s key in its
    /// network: the machine, and that device there.
    pub(crate) fn her_machine(person: PersonId, byte: u8) -> (Paired, DeviceId) {
        let state = tempfile::tempdir().unwrap();
        let hers = Paired::open(state.path(), person).unwrap();
        let laptop = crate::tests::add(&nonce(byte), "Ann's laptop");
        let laptop = hers.pair(Owner::machine(), laptop, None, false).unwrap();
        (hers, laptop.id)
    }

    /// What `hers` answers its `device` for the door of `host_key` on the
    /// connection of `nonce`, as the device sends it on.
    pub(crate) fn brought(hers: &Paired, device: DeviceId, nonce: &str, host_key: &str) -> Value {
        let (nonce, host_key) = (nonce.to_owned(), host_key.to_owned());
        json!(hers.vouch(Some(device), Vouch { nonce, host_key }).unwrap())
    }

    /// #2771: a network says who a device is only with the word of a
    /// machine that signs for it, over this connection's nonce, this
    /// door's host key and the device's own.
    #[test]
    fn a_network_is_read_only_with_a_word_for_this_door_connection_and_device() {
        let ann = PersonId::new();
        let (hers, laptop) = her_machine(ann, 1);
        let (door, key) = (nonce(9), nonce(1));
        let good = brought(&hers, laptop, &nonce(2), &door);
        let reads = |brought: &Value| said(brought.clone(), &nonce(2), &door, &key);
        assert_eq!(reads(&good), Some((ann, hers.host_key_text())));

        // For another connection, door or device: none.
        assert_eq!(said(good.clone(), &nonce(3), &door, &key), None);
        assert_eq!(said(good.clone(), &nonce(2), &nonce(8), &key), None);
        assert_eq!(said(good.clone(), &nonce(2), &door, &nonce(7)), None);
        // No word at all, or the log alone, as a door before this took it.
        let mut none = good.clone();
        none.as_object_mut().unwrap().remove("sig");
        assert_eq!(reads(&none), None);
        assert_eq!(reads(&good["entries"]), None);
        // By a machine that is none of this network's, whether it is said
        // to be its word or that of the network's own.
        let (other, there) = her_machine(ann, 1);
        let mut by_other = brought(&other, there, &nonce(2), &door);
        by_other["entries"] = good["entries"].clone();
        assert_eq!(reads(&by_other), None);
        by_other["by"] = good["by"].clone();
        assert_eq!(reads(&by_other), None);
        // The same log with an entry made unreadable, so it is passed over.
        let mut cut = good.clone();
        let last = cut["entries"].as_array_mut().unwrap().last_mut().unwrap();
        last["signature"] = json!("");
        assert_eq!(reads(&cut), None);
        // A longer log than a log may be.
        let mut long = good.clone();
        long["entries"] = json!(vec![good["entries"][0].clone(); 4097]);
        assert_eq!(reads(&long), None);
    }

    /// A machine the network removed vouches for none, by the log that
    /// says so; and one's word for its own network is none for the log of
    /// another it signs for too.
    #[test]
    fn a_word_is_for_the_log_it_is_said_with_by_a_machine_not_removed_in_it() {
        let ann = PersonId::new();
        let (hers, _) = her_machine(ann, 1);
        let (box_, on_box) = her_machine(PersonId::new(), 1);
        let at = box_.host_key_text();
        let (door, key) = (nonce(9), nonce(1));
        let reads = |brought: Value| said(brought, &nonce(2), &door, &key);
        let by_box = || {
            let word = message(&nonce(2), &door, &key, &hers.entries());
            let sig = URL_SAFE_NO_PAD.encode(box_.sign(word.as_bytes()));
            json!({ "entries": hers.entries(), "by": at, "sig": sig })
        };
        let (host_key, name) = (at.clone(), "box".to_owned());
        let admit = crate::Admit { host_key, name };
        hers.admit(Owner::machine(), admit, None).unwrap();
        assert!(reads(by_box()).is_some());
        let mut elsewhere = brought(&box_, on_box, &nonce(2), &door);
        assert!(reads(elsewhere.clone()).is_some());
        elsewhere["entries"] = json!(hers.entries());
        assert_eq!(reads(elsewhere), None);
        hers.remove_machine(Owner::machine(), &at, None).unwrap();
        assert_eq!(reads(by_box()), None);
    }

    /// A machine vouches for the device that asks, and only for one of its
    /// owner's network now: none for what is no device, or for one
    /// removed.
    #[test]
    fn a_machine_vouches_only_for_a_device_of_its_owner_s_network_now() {
        let (hers, laptop) = her_machine(PersonId::new(), 1);
        let door = nonce(9);
        let asks = |device: Option<DeviceId>, nonce: String| {
            let host_key = door.clone();
            hers.vouch(device, Vouch { nonce, host_key })
        };
        assert!(asks(Some(laptop), nonce(2)).is_ok());
        for none in [None, Some(DeviceId::new())] {
            let refused = asks(none, nonce(2)).unwrap_err();
            assert_eq!(refused.code, banda_kernel::Code::Forbidden);
        }
        let refused = asks(Some(laptop), "a\nb".to_owned()).unwrap_err();
        assert_eq!(refused.code, banda_kernel::Code::Invalid);
        hers.remove(Owner::machine(), laptop, None).unwrap();
        let refused = asks(Some(laptop), nonce(2)).unwrap_err();
        assert_eq!(refused.code, banda_kernel::Code::Forbidden);
    }

    /// A network larger than a door takes is refused by her own machine.
    #[test]
    fn a_network_larger_than_a_door_takes_is_refused_at_home() {
        let of = |body: usize| {
            let (body, signature) = ("x".repeat(body), String::new());
            let (by, sig) = (nonce(1), String::new());
            let entries = vec![Entry { body, signature }];
            fitting(Vouched { entries, by, sig })
        };
        assert!(of(VOUCHED_MOST - 200).is_ok());
        let refused = of(VOUCHED_MOST).unwrap_err();
        assert_eq!(refused.code, banda_kernel::Code::Conflict);
    }

    /// Writes [`ASKED_FROM`] beside the types ts-rs writes, so a window
    /// brings a network from the protocol a door asks for one.
    #[test]
    fn export_the_protocol_a_network_is_asked_from() {
        let Ok(dir) = std::env::var("TS_RS_EXPORT_DIR") else {
            return;
        };
        let file = std::path::Path::new(&dir).join("network/NETWORK_FROM.ts");
        let text = format!(
            "// Written by platform/network/engine/src/vouching.rs. Do not edit this file manually.\n\n\
             /** The protocol from which a door asks a member's device for its own\n \
             * network (#2771). */\n\
             export const NETWORK_FROM = {ASKED_FROM}\n"
        );
        if std::fs::read_to_string(&file).ok().as_deref() != Some(text.as_str()) {
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(&file, text).unwrap();
        }
    }
}
