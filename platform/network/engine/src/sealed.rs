//! A Project's file sealed with age to the Person's keys (ADR 0184,
//! decision 5): [`Paired`] is the kernel's sealer, as it keeps the
//! network's log, which says the keys.
//!
//! The recovery phrase is 24 words (BIP 39, English): 256 bits Banda
//! draws, shown once by `network.phrase` and kept nowhere. They give an
//! X25519 key by HKDF-SHA256, an ordinary age recipient, whose public half
//! is the log's `recovery` entry: the last by `at` is the one every
//! machine of the network seals to. Words that differ only in case or in
//! the spaces between them are the same phrase.
//!
//! The phrase's key is X25519, which age 0.13 calls classic: its
//! post-quantum recipients seal to none but their own kind, and a
//! browser's keys are X25519 at most, so the devices' keys could not stand
//! beside them.
//!
//! Each device of the network seals too, by a key of its own for that
//! alone, never the one it is known by (decision 5, amended): an X25519
//! key it makes, whose public half it says with `network.seal_key` as
//! its page first reaches each machine, and the log keeps as its `seal`
//! entry. A device that
//! has said none is no recipient yet. Not here yet: a device opening a
//! file, and a team's admins' devices.
#![allow(deprecated)]

use crate::{NetworkModule, Owner, Paired, internal, log};
use age::x25519;
use banda_kernel::methods::Nothing;
use banda_kernel::{Call, DeviceId, Opening, PersonId, Refusal, Sealer, Sealing, now_ms};
use bip39::Mnemonic;
use ring::hkdf;
use ring::rand::{SecureRandom, SystemRandom};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::io::{self, BufReader, Read, Write};
use ts_rs::TS;
use zeroize::Zeroizing;

/// What the phrase's key is drawn from it as: a new way is a new salt.
const SALT: &[u8] = b"banda/recovery/1";

/// What the phrase's key is for, beside its salt.
const FOR: &[u8] = b"age X25519 identity";

/// How long a device keeps its seal key before it may say another: an
/// hour, in ms.
const AGAIN: i64 = 60 * 60 * 1000;

/// A recovery phrase as `network.phrase` makes it: shown to the Person
/// once, then forgotten. The files sealed before it open by the phrase
/// they were sealed to alone.
#[derive(Debug, Serialize, JsonSchema, TS)]
#[ts(export, export_to = "network/")]
pub struct Phrase {
    /// Its 24 words, in order.
    pub words: Vec<String>,
    /// Its public half, as age writes a recipient: what the network's log
    /// says and the files made from now on are sealed to.
    pub recipient: String,
}

/// The age key the words of a phrase give.
fn identity(phrase: &Mnemonic) -> x25519::Identity {
    let mut secret = Zeroizing::new([0u8; 32]);
    let entropy = Zeroizing::new(phrase.to_entropy());
    let key = hkdf::Salt::new(hkdf::HKDF_SHA256, SALT).extract(&entropy);
    (key.expand(&[FOR], hkdf::HKDF_SHA256))
        .and_then(|okm| okm.fill(&mut *secret))
        .expect("32 bytes is SHA-256's length");
    let hrp = bech32::Hrp::parse("AGE-SECRET-KEY-").expect("age's prefix");
    let text = bech32::encode_upper::<bech32::Bech32>(hrp, &*secret).expect("a short key");
    Zeroizing::new(text).parse().expect("age reads its own key")
}

/// The age recipient of a device's seal key, 32 bytes as base64url;
/// none for what is no such key.
fn recipient_of(key: &str) -> Option<x25519::Recipient> {
    let key = crate::key_bytes(key)?;
    let hrp = bech32::Hrp::parse("age").expect("age's prefix");
    bech32::encode::<bech32::Bech32>(hrp, &key)
        .ok()?
        .parse()
        .ok()
}

/// The words `words` as a phrase Banda made, or why not in words.
fn phrase_of(words: &str) -> Result<Mnemonic, Refusal> {
    Mnemonic::parse_normalized(&Zeroizing::new(words.to_lowercase())).map_err(|_| {
        Refusal::invalid(
            "These words are not a recovery phrase Banda made: one is wrong or missing.",
        )
    })
}

/// The seal key a device says it seals with (`network.seal_key`).
#[derive(Debug, Deserialize, JsonSchema, TS)]
#[ts(export, export_to = "network/")]
pub struct SealKey {
    /// The public half of the X25519 key the device made for the seal
    /// alone: 32 bytes, as base64url, as Banda writes every key.
    pub seal: String,
}

impl NetworkModule {
    /// `network.phrase`: the owner's alone.
    pub(crate) async fn phrase(&self, call: Call, _: Nothing) -> Result<Phrase, Refusal> {
        let owner = self.owners(&call)?;
        let paired = self.paired.clone();
        crate::written(move || paired.new_phrase(owner)).await
    }

    /// `network.seal_key`: said by a device of the network for itself.
    pub(crate) async fn seal_key(&self, call: Call, said: SealKey) -> Result<(), Refusal> {
        let device = crate::asks(&call)?;
        let paired = self.paired.clone();
        crate::written(move || paired.say_seal(device, said.seal)).await
    }
}

impl Paired {
    /// Makes a new recovery phrase, and says its public half in the
    /// network's log, `recovery`: the files made from now on are sealed
    /// to it, those made before to the one they were. Its `at` is past
    /// the one it follows, so it holds whatever this machine's clock says.
    fn new_phrase(&self, _: Owner) -> Result<Phrase, Refusal> {
        let mut entropy = Zeroizing::new([0u8; 32]);
        SystemRandom::new().fill(&mut *entropy).map_err(internal)?;
        let phrase = Mnemonic::from_entropy(&*entropy).map_err(internal)?;
        let recipient = identity(&phrase).to_public().to_string();
        let mut log = self.0.log.lock().unwrap();
        let now = now_ms();
        let at =
            (log.read().recovery.as_ref()).map_or(now, |held| now.max(held.at.saturating_add(1)));
        let does = log::Does::Recovery {
            recipient: recipient.clone(),
        };
        log.write(&self.0.host, at, None, does).map_err(internal)?;
        self.settled(&mut log)?;
        let words = phrase.words().map(str::to_owned).collect();
        Ok(Phrase { words, recipient })
    }

    /// Carries the recovery phrase `from` says into `to`, a log this
    /// machine joins or begins anew, where `to` says none: the files it
    /// seals there still open by the phrase the Person holds.
    pub(crate) fn carry_recovery(&self, from: &log::Read, to: &mut log::Log) {
        if let Some(held) = &from.recovery
            && to.read().recovery.is_none()
            && to.has_room()
        {
            let does = log::Does::Recovery {
                recipient: held.recipient.clone(),
            };
            let _ = to.append(&self.0.host, held.at, None, does);
        }
    }
}

/// A file being sealed with age.
struct Sealed(age::stream::StreamWriter<Box<dyn Write + Send>>);

impl Write for Sealed {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0.write(bytes)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.0.flush()
    }
}

impl Sealing for Sealed {
    fn finish(self: Box<Self>) -> io::Result<()> {
        self.0.finish()?.flush()
    }
}

impl Paired {
    /// Says `seal` in the network's log as the seal key of `device`, one
    /// of the network's own, where it is not what the log says already: a
    /// device's page says it as it first reaches each machine.
    fn say_seal(&self, device: DeviceId, seal: String) -> Result<(), Refusal> {
        recipient_of(&seal)
            .ok_or_else(|| Refusal::invalid("This is no X25519 key: 32 bytes, as base64url."))?;
        let _changing = self.0.changing.lock().unwrap();
        let mut log = self.0.log.lock().unwrap();
        let Some(one) = (log.read().devices.iter())
            .find(|one| one.device.id == device && one.removed_at.is_none())
        else {
            return Err(Refusal::invalid(
                "This device is not in this machine's owner's network now: pair it here, or say it again once this machine has heard of it.",
            ));
        };
        let now = now_ms();
        // Past the one held, so it holds whatever this machine's clock says.
        let at = (one.seal.as_ref()).map_or(now, |held| now.max(held.at.saturating_add(1)));
        match &one.seal {
            Some(held) if held.recipient == seal => return Ok(()),
            // A device keeps its seal key: a new one an hour after the
            // last, at most, so no device fills the log.
            Some(held) if now.saturating_sub(held.at) < AGAIN => {
                return Err(Refusal::conflict(
                    "This device said another seal key less than an hour ago: say this one again later.",
                ));
            }
            _ => {}
        }
        if !log.has_room() {
            return Err(Refusal::conflict(
                "The network's log is half full: this device's seal key waits until it has room.",
            ));
        }
        let does = log::Does::Seal {
            key: one.device.key.clone(),
            seal,
        };
        log.write(&self.0.host, at, None, does).map_err(internal)?;
        self.settled(&mut log)
    }

    /// Who a Project's file is sealed to now: the recovery phrase, and
    /// each device of the network that said its seal key.
    fn recipients(&self) -> Result<Vec<x25519::Recipient>, Refusal> {
        let log = self.0.log.lock().unwrap();
        let read = log.read();
        let recovery = (read.recovery.as_ref()).ok_or_else(|| {
            Refusal::invalid(
                "There is no recovery phrase to seal this file to yet: make one with network.phrase first.",
            )
        })?;
        let phrase = recovery.recipient.parse().map_err(internal)?;
        // A seal key this Banda does not read, as a later one's kind, is
        // left out, not a refusal of every file.
        let devices = (read.devices.iter())
            .filter(|one| one.removed_at.is_none())
            .filter_map(|one| one.seal.as_ref())
            .filter_map(|seal| {
                let recipient = recipient_of(&seal.recipient);
                if recipient.is_none() {
                    tracing::warn!("a device's seal key is not read: it is no recipient");
                }
                recipient
            });
        Ok(std::iter::once(phrase).chain(devices).collect())
    }
}

impl Sealer for Paired {
    /// The owner's file, to their phrase and devices. A member's waits for
    /// keys of their own: sealed to the owner's, it would be the owner's
    /// to read and not theirs (#3049).
    fn seal(
        &self,
        whose: PersonId,
        to: Box<dyn Write + Send>,
    ) -> Result<Box<dyn Sealing>, Refusal> {
        if whose != self.0.owner {
            return Err(Refusal::forbidden(
                "A member's Project is not sealed to their own keys yet: only this machine's owner backs one up for now.",
            ));
        }
        let recipients = self.recipients()?;
        let recipients = recipients.iter().map(|one| one as &dyn age::Recipient);
        let sealing = age::Encryptor::with_recipients(recipients).map_err(internal)?;
        Ok(Box::new(Sealed(sealing.wrap_output(to).map_err(internal)?)))
    }

    fn host_key(&self) -> String {
        self.host_key_text()
    }

    fn open(
        &self,
        from: Box<dyn Read + Send>,
        by: &Opening,
    ) -> Result<Box<dyn Read + Send>, Refusal> {
        let Opening::Phrase(words) = by;
        let key = identity(&phrase_of(words)?);
        let opening = age::Decryptor::new_buffered(BufReader::new(from)).map_err(|_| {
            Refusal::invalid("This is not a Project's file from Banda, or not whole.")
        })?;
        match opening.decrypt([&key as &dyn age::Identity].into_iter()) {
            Ok(opened) => Ok(Box::new(opened)),
            Err(age::DecryptError::NoMatchingKeys) => Err(Refusal::forbidden(
                "This phrase does not open this file: it was sealed to another.",
            )),
            Err(_) => Err(Refusal::invalid(
                "This is not a Project's file from Banda, or not whole.",
            )),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Admit;
    use crate::invited::Owner;
    use banda_kernel::{Code, PersonId};

    /// Where a test's file is written.
    struct To(std::sync::Arc<std::sync::Mutex<Vec<u8>>>);

    impl Write for To {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            self.0.lock().unwrap().write(bytes)
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    /// `inside`, sealed by `sealer`.
    fn sealed(sealer: &Paired, inside: &[u8]) -> Vec<u8> {
        let file = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let mut sealing = sealer
            .seal(sealer.0.owner, Box::new(To(file.clone())))
            .unwrap();
        sealing.write_all(inside).unwrap();
        sealing.finish().unwrap();
        file.lock().unwrap().clone()
    }

    /// Seals `inside` by `sealer`, and opens it again by `words` on `paired`.
    fn round(
        paired: &Paired,
        sealer: &Paired,
        words: &str,
        inside: &[u8],
    ) -> Result<Vec<u8>, Refusal> {
        let sealed = sealed(sealer, inside);
        assert!(
            !sealed.windows(inside.len()).any(|at| at == inside),
            "sealed"
        );
        let by = Opening::Phrase(words.to_owned());
        let mut opened = paired.open(Box::new(io::Cursor::new(sealed)), &by)?;
        let mut read = Vec::new();
        opened.read_to_end(&mut read).unwrap();
        Ok(read)
    }

    /// A phrase made on one machine is in the network's log: another
    /// machine of the Person seals to it, the phrase alone opens the file,
    /// and a new phrase is the one sealed to from then on.
    #[test]
    fn a_file_sealed_on_any_machine_of_the_network_opens_by_the_last_phrase() {
        let (at_arc, at_mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let arc = Paired::open(at_arc.path(), PersonId::new()).unwrap();
        let mac = Paired::open(at_mac.path(), PersonId::new()).unwrap();
        let none = mac.seal(mac.0.owner, Box::new(io::sink())).err().unwrap();
        assert!(none.message.contains("network.phrase"), "{none:?}");
        let admit = Admit {
            host_key: mac.host_key_text(),
            name: "m1pro".to_owned(),
        };
        let first = mac.new_phrase(Owner::machine()).unwrap();
        assert_eq!(first.words.len(), 24);
        let admitted = arc.admit(Owner::machine(), admit, None).unwrap();
        let joining = mac.join(Owner::machine(), admitted, None).unwrap();
        arc.take(Owner::machine(), joining.entries).unwrap();
        let carried = arc.0.log.lock().unwrap().read().recovery.clone();
        assert_eq!(
            carried.unwrap().recipient,
            first.recipient,
            "carried as it joins"
        );
        let words = first.words.join(" ");
        let inside = b"a Project's file, whole";
        assert_eq!(round(&arc, &mac, &words, inside).unwrap(), inside);

        std::thread::sleep(std::time::Duration::from_millis(2));
        let next = mac.new_phrase(Owner::machine()).unwrap();
        assert_ne!(next.recipient, first.recipient);
        arc.take(Owner::machine(), mac.entries()).unwrap();
        let old = round(&mac, &arc, &words, inside).unwrap_err();
        assert_eq!(old.code, Code::Forbidden, "{old:?}");
        let next = next.words.join(" ");
        assert_eq!(round(&mac, &arc, &next, inside).unwrap(), inside);

        let garbage = Opening::Phrase(next);
        let not = arc.open(Box::new(io::Cursor::new(b"not age".to_vec())), &garbage);
        assert_eq!(not.err().unwrap().code, Code::Invalid);
    }

    /// Pairs a device of `byte`'s key on `paired`, as the Person allows
    /// it: its id, and its key as the log names it.
    fn pair(paired: &Paired, byte: u8) -> (DeviceId, String) {
        let code = format!("ABC{byte}-DEFG");
        let asking = crate::tests::asking(byte, &format!("device {byte}"), &code);
        // Held until it is answered: one no device waits on any more goes.
        let _waits = banda_kernel::devices::Devices::ask(paired, asking).unwrap();
        let device = paired.allow(&code, None, paired.0.owner).unwrap();
        (device.id, device.key)
    }

    /// The public half of `key` as a device says it: 32 bytes, base64url.
    fn raw(key: &x25519::Identity) -> String {
        use base64::Engine as _;
        let (_, bytes) = bech32::decode(&key.to_public().to_string()).unwrap();
        base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(bytes)
    }

    /// Whether the file `paired` seals opens by `key` alone, as a device
    /// holding it opens it.
    fn opens_by(paired: &Paired, key: &x25519::Identity) -> bool {
        let file = sealed(paired, b"inside");
        let opening = age::Decryptor::new_buffered(&file[..]).unwrap();
        opening
            .decrypt([key as &dyn age::Identity].into_iter())
            .is_ok()
    }

    /// Each device of the network that says its seal key is sealed to,
    /// beside the phrase; one removed is not, and saying the same key
    /// again writes nothing.
    #[test]
    fn a_file_is_sealed_to_each_device_that_said_its_seal_key() {
        let state = tempfile::tempdir().unwrap();
        let paired = Paired::open(state.path(), PersonId::new()).unwrap();
        paired.new_phrase(Owner::machine()).unwrap();
        let ((laptop, laptop_key), (phone, _)) = (pair(&paired, 1), pair(&paired, 2));
        let (laptop_s, phone_s) = (x25519::Identity::generate(), x25519::Identity::generate());
        assert!(!opens_by(&paired, &laptop_s), "said none yet");

        let say = |device, key: &x25519::Identity| paired.say_seal(device, raw(key));
        say(laptop, &laptop_s).unwrap();
        let had = paired.entries().len();
        say(laptop, &laptop_s).unwrap();
        assert_eq!(paired.entries().len(), had, "said once");
        say(phone, &phone_s).unwrap();
        assert!(opens_by(&paired, &laptop_s) && opens_by(&paired, &phone_s));
        assert_eq!(
            paired.recipients().unwrap().len(),
            3,
            "the phrase and two devices"
        );

        paired.remove(Owner::machine(), phone, None).unwrap();
        assert!(
            !opens_by(&paired, &phone_s),
            "a device removed seals no more"
        );
        assert!(opens_by(&paired, &laptop_s));

        // A new key within the hour waits; one said by `at` past the held
        // one holds, whatever order the log reads them in; one this Banda
        // does not read is left out, and the rest are sealed to.
        let again = say(laptop, &x25519::Identity::generate()).unwrap_err();
        assert_eq!(again.code, Code::Conflict, "{again:?}");
        let write = |at: i64, seal: &str| {
            let does = log::Does::Seal {
                key: laptop_key.clone(),
                seal: seal.to_owned(),
            };
            let mut log = paired.0.log.lock().unwrap();
            log.write(&paired.0.host, at, None, does).unwrap();
        };
        write(1, "age1older");
        assert!(opens_by(&paired, &laptop_s), "an older one holds not");
        write(now_ms() + 1000, "age1pq-of-a-later-banda");
        assert!(!opens_by(&paired, &laptop_s), "the later one holds");
        assert_eq!(paired.recipients().unwrap().len(), 1, "the phrase alone");

        let wrong = paired.say_seal(laptop, "not a key".to_owned()).unwrap_err();
        assert_eq!(wrong.code, Code::Invalid);
        let stranger = paired.say_seal(DeviceId::new(), raw(&laptop_s));
        assert_eq!(stranger.unwrap_err().code, Code::Invalid);
    }

    #[test]
    fn a_new_phrase_holds_over_one_said_by_a_clock_that_runs_ahead() {
        let state = tempfile::tempdir().unwrap();
        let paired = Paired::open(state.path(), PersonId::new()).unwrap();
        let ahead = now_ms() + 10 * 60 * 1000;
        let does = log::Does::Recovery {
            recipient: "age1ahead".to_owned(),
        };
        let mut log = paired.0.log.lock().unwrap();
        log.write(&paired.0.host, ahead, None, does).unwrap();
        drop(log);
        let made = paired.new_phrase(Owner::machine()).unwrap();
        let held = paired
            .0
            .log
            .lock()
            .unwrap()
            .read()
            .recovery
            .clone()
            .unwrap();
        assert_eq!((held.recipient, held.at), (made.recipient, ahead + 1));
    }

    #[test]
    fn the_same_words_give_the_same_key_whatever_their_case_and_spaces() {
        let phrase = Mnemonic::from_entropy(&[7; 32]).unwrap();
        let words: Vec<&str> = phrase.words().collect();
        assert_eq!(words.len(), 24);
        let typed = format!("  {} \n", words.join("   ").to_uppercase());
        let again = phrase_of(&typed).unwrap();
        let public = |phrase: &Mnemonic| identity(phrase).to_public().to_string();
        assert_eq!(public(&again), public(&phrase));
        assert!(public(&phrase).starts_with("age1"));
        let other = Mnemonic::from_entropy(&[8; 32]).unwrap();
        assert_ne!(public(&other), public(&phrase));
    }

    #[test]
    fn words_banda_did_not_make_are_refused_in_words() {
        let phrase = Mnemonic::from_entropy(&[7; 32]).unwrap();
        let mut words: Vec<&str> = phrase.words().collect();
        words.swap(0, 1);
        let refused = phrase_of(&words.join(" ")).unwrap_err();
        assert!(
            refused.message.contains("one is wrong or missing"),
            "{refused:?}"
        );
        assert!(phrase_of("hello world").is_err());
    }
}
