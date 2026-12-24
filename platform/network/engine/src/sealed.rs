//! A Project's file sealed with age to the Person's keys (ADR 0184,
//! decision 5): [`Paired`] is the kernel's sealer, as it keeps the
//! network's log, which says the keys.
//!
//! The recovery phrase is 24 words (BIP 39, English): 256 bits Banda
//! draws, shown once by `network.phrase` and kept nowhere, which holds
//! once the Person says they kept it (`network.keep_phrase`). They give an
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
//! has said none is no recipient yet.
//!
//! A device opens a file by that key, which never leaves it: the engine
//! says the file's X25519 stanzas ([`Sealer::wrapped`]), the device's page
//! unwraps the file's key from the one sealed to it, as age does
//! (`client/web/src/devices/seal.ts`), and hands back that key alone
//! ([`Opening::Key`]), which age checks against the file's header.
//!
//! On a team's machine, a member's file is sealed to their own phrase and
//! devices, and to the admins' devices (#3049). A member's devices are
//! kept apart from the owner's log (ADR 0179, decision 15), each with its
//! seal key, and so is their phrase's public half, in
//! `members-keys.json`, which this machine alone keeps. The owner's file
//! is sealed as before, to the log's phrase and devices alone.
#![allow(deprecated)]

use crate::files::{keep_json, read_or_set_aside};
use crate::invited::person;
use crate::{NetworkModule, Owner, Paired, PairedDevice, internal, log};
use age::x25519;
use age_core::format::{FileKey, Stanza};
use banda_kernel::{Call, DeviceId, Opening, PersonId, Refusal, Sealer, Sealing, Wrapped, now_ms};
use base64::Engine as _;
use base64::engine::general_purpose::{STANDARD_NO_PAD, URL_SAFE_NO_PAD};
use bip39::Mnemonic;
use ring::hkdf;
use ring::rand::{SecureRandom, SystemRandom};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::io::{self, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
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

/// A new phrase of 24 words Banda draws, and its public half.
fn drawn() -> Result<Phrase, Refusal> {
    let mut entropy = Zeroizing::new([0u8; 32]);
    SystemRandom::new().fill(&mut *entropy).map_err(internal)?;
    let phrase = Mnemonic::from_entropy(&*entropy).map_err(internal)?;
    let recipient = identity(&phrase).to_public().to_string();
    let words = phrase.words().map(str::to_owned).collect();
    Ok(Phrase { words, recipient })
}

/// The age key the words of a phrase give.
fn identity(phrase: &Mnemonic) -> x25519::Identity {
    let entropy = Zeroizing::new(phrase.to_entropy());
    derived(&entropy, SALT, FOR)
}

/// The salt and the label of this machine's own seal key, made from its
/// host key's seed (ADR 0184, decision 7): no other key is made from the
/// seed by them. A new host key makes a new seal key; a move's file,
/// sealed to it, lives for minutes and is kept nowhere.
const MACHINE_SALT: &[u8] = b"banda/machine-seal/1";
const MACHINE_FOR: &[u8] = b"banda machine seal key";

/// The age key HKDF-SHA256 makes of `secret` by `salt` and `info`.
fn derived(secret: &[u8], salt: &[u8], info: &[u8]) -> x25519::Identity {
    let mut made = Zeroizing::new([0u8; 32]);
    let key = hkdf::Salt::new(hkdf::HKDF_SHA256, salt).extract(secret);
    (key.expand(&[info], hkdf::HKDF_SHA256))
        .and_then(|okm| okm.fill(&mut *made))
        .expect("32 bytes is SHA-256's length");
    let hrp = bech32::Hrp::parse("AGE-SECRET-KEY-").expect("age's prefix");
    let text = bech32::encode_upper::<bech32::Bech32>(hrp, &*made).expect("a short key");
    Zeroizing::new(text).parse().expect("age reads its own key")
}

/// What is written to `to` sealed to `recipients`.
fn sealed_to<'a>(
    recipients: impl Iterator<Item = &'a dyn age::Recipient>,
    to: Box<dyn Write + Send>,
) -> Result<Box<dyn Sealing>, Refusal> {
    let sealing = age::Encryptor::with_recipients(recipients).map_err(internal)?;
    Ok(Box::new(Sealed(sealing.wrap_output(to).map_err(internal)?)))
}

/// An age recipient's 32 bytes, as base64url, as Banda writes every key.
fn said(recipient: &x25519::Recipient) -> String {
    let (_, bytes) = bech32::decode(&recipient.to_string()).expect("age writes bech32");
    URL_SAFE_NO_PAD.encode(bytes)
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

/// What `network.phrase` is asked.
#[derive(Debug, Deserialize, JsonSchema, TS)]
#[ts(export, export_to = "network/")]
pub struct Phrasing {
    /// Makes a new one where a phrase is kept already, to seal the files
    /// made from then on. Without it, a phrase kept already is refused:
    /// it holds, and a second window never replaces it (#3231).
    #[serde(default)]
    #[ts(optional, as = "Option<bool>")]
    pub new: bool,
}

/// Each member's kept recovery phrase, its public half, as their file has
/// it, apart from the owner's log as their devices are (ADR 0179, decision
/// 15); and the phrase each was shown last and has not kept yet.
pub(crate) struct Apart {
    kept: Mutex<BTreeMap<PersonId, String>>,
    file: PathBuf,
    phrased: Mutex<BTreeMap<PersonId, String>>,
}

/// The file of the members' phrases, in the network's state.
const MEMBERS_KEYS: &str = "members-keys.json";

impl Apart {
    pub(crate) fn open(state: &Path) -> io::Result<Apart> {
        let file = state.join(MEMBERS_KEYS);
        let kept = read_or_set_aside(&file, "the members' phrases file")?.unwrap_or_default();
        Ok(Apart {
            kept: Mutex::new(kept),
            file,
            phrased: Mutex::default(),
        })
    }

    /// Keeps `recipient` as `person`'s phrase, written before it holds.
    fn keep(&self, person: PersonId, recipient: String) -> Result<(), Refusal> {
        let mut kept = self.kept.lock().unwrap();
        let mut changed = kept.clone();
        changed.insert(person, recipient);
        keep_json(&self.file, &changed).map_err(internal)?;
        *kept = changed;
        Ok(())
    }

    /// Lets go of the phrase of those who are no member of `members` now:
    /// one who has that ID after makes their own. The files sealed to it
    /// open by its words as before.
    pub(crate) fn members_now(&self, members: &BTreeSet<PersonId>) -> Result<(), Refusal> {
        (self.phrased.lock().unwrap()).retain(|person, _| members.contains(person));
        let mut kept = self.kept.lock().unwrap();
        kept.retain(|person, _| members.contains(person));
        if kept.is_empty() && !self.file.exists() {
            return Ok(());
        }
        // Each time: the file may name one it did not let go of before.
        keep_json(&self.file, &*kept).map_err(internal)
    }
}

fn kept_already() -> Refusal {
    Refusal::conflict(
        "A recovery phrase is kept already, and seals your files: ask for a new one, `new`, to replace it.",
    )
}

fn not_kept() -> Refusal {
    Refusal::conflict("Those words were not kept and open nothing: ask for a new phrase.")
}

/// The phrase the Person kept (`network.keep_phrase`).
#[derive(Debug, Deserialize, JsonSchema, TS)]
#[ts(export, export_to = "network/")]
pub struct KeepPhrase {
    /// Its public half, as `network.phrase` answered it.
    pub recipient: String,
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
    /// `network.phrase`: the owner's, in the network's log; a member's
    /// own, on this machine alone.
    pub(crate) async fn phrase(&self, call: Call, ask: Phrasing) -> Result<Phrase, Refusal> {
        let paired = self.paired.clone();
        match self.owners(&call) {
            Ok(owner) => crate::written(move || paired.new_phrase(owner, ask.new)).await,
            Err(_) => {
                let member = person(&call)?;
                crate::written(move || paired.member_phrase(member, ask.new)).await
            }
        }
    }

    /// `network.keep_phrase`: the caller's own, as `phrase` made it.
    pub(crate) async fn keep_phrase(&self, call: Call, kept: KeepPhrase) -> Result<(), Refusal> {
        let paired = self.paired.clone();
        match self.owners(&call) {
            Ok(owner) => crate::written(move || paired.keep_phrase(owner, kept.recipient)).await,
            Err(_) => {
                let member = person(&call)?;
                crate::written(move || paired.member_keeps(member, kept.recipient)).await
            }
        }
    }

    /// `network.seal_key`: said by a device of the network for itself.
    pub(crate) async fn seal_key(&self, call: Call, said: SealKey) -> Result<(), Refusal> {
        let device = crate::asks(&call)?;
        let paired = self.paired.clone();
        crate::written(move || paired.say_seal(device, said.seal)).await
    }
}

impl Paired {
    /// Makes a new recovery phrase, and holds its public half until the
    /// Person kept its words: one shown and not kept never seals a file.
    /// Where one is kept already, only as `new` asks.
    fn new_phrase(&self, _: Owner, new: bool) -> Result<Phrase, Refusal> {
        // Read once: a phrase kept after this read is the one `keep_phrase`
        // then holds against this one.
        let follows = self.recovery_made();
        if !new && follows.is_some() {
            return Err(kept_already());
        }
        let phrase = drawn()?;
        *self.0.phrased.lock().unwrap() = Some((phrase.recipient.clone(), follows));
        Ok(phrase)
    }

    /// A new recovery phrase of the member `person`'s own, as
    /// [`Self::new_phrase`] makes the owner's: it holds once they kept it.
    fn member_phrase(&self, person: PersonId, new: bool) -> Result<Phrase, Refusal> {
        let apart = &self.0.apart;
        if !new && apart.kept.lock().unwrap().contains_key(&person) {
            return Err(kept_already());
        }
        let phrase = drawn()?;
        (apart.phrased.lock().unwrap()).insert(person, phrase.recipient.clone());
        Ok(phrase)
    }

    /// Keeps the phrase the member `person` was shown last, `recipient`:
    /// their files made from now on are sealed to it.
    fn member_keeps(&self, person: PersonId, recipient: String) -> Result<(), Refusal> {
        let apart = &self.0.apart;
        let mut phrased = apart.phrased.lock().unwrap();
        if phrased.get(&person) != Some(&recipient) {
            return Err(not_kept());
        }
        apart.keep(person, recipient)?;
        phrased.remove(&person);
        Ok(())
    }

    /// Says the phrase shown last, `recipient`, in the network's log,
    /// `recovery`: the files made from now on are sealed to it, those
    /// made before to the one they were. Its `at` is past the one it
    /// follows, so it holds whatever this machine's clock says. One the
    /// network's log moved past since it showed, as another machine made
    /// one, is refused: that one holds.
    fn keep_phrase(&self, _: Owner, recipient: String) -> Result<(), Refusal> {
        let mut phrased = self.0.phrased.lock().unwrap();
        let mut log = self.0.log.lock().unwrap();
        let held = log.read().recovery.as_ref().map(|held| held.at);
        if !matches!(&*phrased, Some((shown, at)) if *shown == recipient && *at == held) {
            return Err(not_kept());
        }
        let now = now_ms();
        let at = held.map_or(now, |held| now.max(held.saturating_add(1)));
        let does = log::Does::Recovery { recipient };
        log.write(&self.0.host, at, None, does).map_err(internal)?;
        self.settled(&mut log, None)?;
        *phrased = None;
        Ok(())
    }

    /// When the recovery phrase that holds now was made, as its entry's
    /// `at`; none where none was made.
    pub(crate) fn recovery_made(&self) -> Option<i64> {
        (self.0.log.lock().unwrap().read().recovery.as_ref()).map(|held| held.at)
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
    /// device's page says it as it first reaches each machine. A member's
    /// device keeps it on its own record, apart, on this machine alone.
    fn say_seal(&self, device: DeviceId, seal: String) -> Result<(), Refusal> {
        recipient_of(&seal)
            .ok_or_else(|| Refusal::invalid("This is no X25519 key: 32 bytes, as base64url."))?;
        let members = self.listed_apart();
        if let Some(one) = members.iter().find(|one| one.id == device) {
            if one.seal.as_ref() != Some(&seal) {
                let said = |apart: &mut Vec<PairedDevice>| {
                    let one = apart.iter_mut().filter(|one| one.id == device);
                    one.for_each(|one| one.seal = Some(seal.clone()));
                };
                self.change_apart(|one| one.id == device, said)?;
            }
            return Ok(());
        }
        let _changing = self.0.changing.lock().unwrap();
        let mut log = self.0.log.lock().unwrap();
        let host_key = self.host_key_text();
        let Some(one) = (log.read().devices.iter())
            .find(|one| one.device.id == device && one.removed_for(&host_key).is_none())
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
        self.settled(&mut log, None)
    }

    /// Who a Project's file is sealed to now: the recovery phrase, and
    /// each device of the network that said its seal key.
    fn recipients(&self) -> Result<Vec<x25519::Recipient>, Refusal> {
        let log = self.0.log.lock().unwrap();
        let read = log.read();
        let recovery = (read.recovery.as_ref()).ok_or_else(|| {
            Refusal::invalid(
                "There is no recovery phrase to seal this file to yet: make one with network.phrase and keep it with network.keep_phrase first.",
            )
        })?;
        let phrase = recovery.recipient.parse().map_err(internal)?;
        Ok(std::iter::once(phrase).chain(self.sealing(read)).collect())
    }

    /// The seal keys of the network's devices `read` says, but removed
    /// ones: the owner's devices.
    fn sealing(&self, read: &log::Read) -> Vec<x25519::Recipient> {
        let host_key = self.host_key_text();
        (read.devices.iter())
            .filter(|one| one.removed_for(&host_key).is_none())
            .filter_map(|one| one.seal.as_ref())
            .filter_map(|seal| read_seal(&seal.recipient))
            .collect()
    }

    /// Who the member `whose`'s file is sealed to: their own phrase and
    /// devices, and each device of `admins`, the owner's in the log and
    /// another admin's kept apart.
    fn members_recipients(
        &self,
        whose: PersonId,
        admins: &[PersonId],
    ) -> Result<Vec<x25519::Recipient>, Refusal> {
        let recovery = self.0.apart.kept.lock().unwrap().get(&whose).cloned();
        let recovery = recovery.ok_or_else(|| {
            Refusal::invalid(
                "You have no recovery phrase to seal this file to yet: make one with network.phrase and keep it with network.keep_phrase first.",
            )
        })?;
        let mut sealed = vec![recovery.parse().map_err(internal)?];
        let theirs = |person: Option<PersonId>| {
            person.is_some_and(|person| person == whose || admins.contains(&person))
        };
        let devices = (self.listed_apart().into_iter())
            .filter(|one| theirs(one.person))
            .filter_map(|one| read_seal(one.seal.as_deref()?));
        sealed.extend(devices);
        if admins.contains(&self.0.owner) {
            sealed.extend(self.sealing(self.0.log.lock().unwrap().read()));
        }
        Ok(sealed)
    }

    /// This machine's own seal key, made from its host key's seed.
    fn machine_seal(&self) -> Result<x25519::Identity, Refusal> {
        let seed = (self.0.seed.as_ref()).ok_or_else(|| {
            Refusal::invalid(
                "This machine's host key is in a layout Banda did not make: it has no seal key of its own.",
            )
        })?;
        Ok(derived(seed, MACHINE_SALT, MACHINE_FOR))
    }
}

impl Sealer for Paired {
    /// The owner's file, to their phrase and devices; a member's, to
    /// theirs and the admins' devices (#3049).
    fn seal(
        &self,
        whose: PersonId,
        admins: &[PersonId],
        to: Box<dyn Write + Send>,
    ) -> Result<Box<dyn Sealing>, Refusal> {
        let recipients = match whose == self.0.owner {
            true => self.recipients()?,
            false => self.members_recipients(whose, admins)?,
        };
        sealed_to(recipients.iter().map(|one| one as &dyn age::Recipient), to)
    }

    fn host_key(&self) -> String {
        self.host_key_text()
    }

    fn machine_key(&self) -> Result<String, Refusal> {
        Ok(said(&self.machine_seal()?.to_public()))
    }

    fn seal_to(
        &self,
        machine: &str,
        to: Box<dyn Write + Send>,
    ) -> Result<Box<dyn Sealing>, Refusal> {
        let recipient = recipient_of(machine)
            .ok_or_else(|| Refusal::invalid("That is no machine's seal key Banda reads."))?;
        sealed_to([&recipient as &dyn age::Recipient].into_iter(), to)
    }

    fn open(
        &self,
        from: Box<dyn Read + Send>,
        by: &Opening,
    ) -> Result<Box<dyn Read + Send>, Refusal> {
        let key: Box<dyn age::Identity> = match by {
            Opening::Phrase(words) => Box::new(identity(&phrase_of(words)?)),
            Opening::Key(key) => Box::new(Handed(file_key(key)?)),
            Opening::Machine => Box::new(self.machine_seal()?),
        };
        let opening =
            age::Decryptor::new_buffered(BufReader::new(from)).map_err(|_| not_whole())?;
        match (opening.decrypt([&*key].into_iter()), by) {
            (Ok(opened), _) => Ok(Box::new(opened)),
            // A key handed in that is not the file's fails its header's
            // check, which says nothing else of the file.
            (Err(_), Opening::Key(_)) => Err(Refusal::forbidden(
                "This device's key does not open this file.",
            )),
            (Err(age::DecryptError::NoMatchingKeys), Opening::Phrase(_)) => {
                Err(Refusal::forbidden(
                    "This phrase does not open this file: it was sealed to another.",
                ))
            }
            (Err(age::DecryptError::NoMatchingKeys), Opening::Machine) => Err(Refusal::forbidden(
                "This file was sealed to another machine: it was not moved here.",
            )),
            (Err(_), Opening::Phrase(_) | Opening::Machine) => Err(not_whole()),
        }
    }

    fn wrapped(&self, from: Box<dyn Read + Send>) -> Result<Vec<Wrapped>, Refusal> {
        let opening =
            age::Decryptor::new_buffered(BufReader::new(from)).map_err(|_| not_whole())?;
        let listed = Listed::default();
        let _ = opening.decrypt([&listed as &dyn age::Identity].into_iter());
        Ok(listed.0.into_inner())
    }
}

/// A file's key as a device hands it: 16 bytes, as base64url.
fn file_key(said: &str) -> Result<Zeroizing<[u8; 16]>, Refusal> {
    let bytes = Zeroizing::new(URL_SAFE_NO_PAD.decode(said).unwrap_or_default());
    let key = <[u8; 16]>::try_from(bytes.as_slice());
    (key.map(Zeroizing::new))
        .map_err(|_| Refusal::invalid("A file's key is 16 bytes, as base64url."))
}

/// A device's seal key as a recipient; none, and said, for one this
/// Banda does not read, as a later one's kind: it is left out, not a
/// refusal of every file.
fn read_seal(seal: &str) -> Option<x25519::Recipient> {
    let recipient = recipient_of(seal);
    if recipient.is_none() {
        tracing::warn!("a device's seal key is not read: it is no recipient");
    }
    recipient
}

fn not_whole() -> Refusal {
    Refusal::invalid("This is not a Project's file from Banda, or not whole.")
}

/// A file's key a device handed in: what it answers for the file's
/// X25519 stanzas, which age then checks against the header.
struct Handed(Zeroizing<[u8; 16]>);

impl age::Identity for Handed {
    fn unwrap_stanza(&self, stanza: &Stanza) -> Option<Result<FileKey, age::DecryptError>> {
        (stanza.tag == "X25519").then(|| {
            let mut key = Box::new([0; 16]);
            key.copy_from_slice(&*self.0);
            Ok(FileKey::new(key))
        })
    }
}

/// Lists a file's X25519 stanzas as it is asked to open it, and opens
/// none.
#[derive(Default)]
struct Listed(RefCell<Vec<Wrapped>>);

impl age::Identity for Listed {
    fn unwrap_stanza(&self, stanza: &Stanza) -> Option<Result<FileKey, age::DecryptError>> {
        let share = (stanza.args.first())
            .filter(|_| stanza.tag == "X25519" && stanza.body.len() == 32)
            .and_then(|share| STANDARD_NO_PAD.decode(share).ok())
            .filter(|share| share.len() == 32);
        if let Some(share) = share {
            self.0.borrow_mut().push(Wrapped {
                share: URL_SAFE_NO_PAD.encode(share),
                key: URL_SAFE_NO_PAD.encode(&stanza.body),
            });
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Admit;
    use crate::invited::Owner;
    use banda_kernel::devices::Devices;
    use banda_kernel::{Code, PersonId};

    #[test]
    fn a_removed_members_phrase_is_gone_though_its_file_does_not_write() {
        let state = tempfile::tempdir().unwrap();
        let apart = Apart::open(state.path()).unwrap();
        let ann = PersonId::new();
        apart.keep(ann, "hers".into()).unwrap();
        // No file takes the place of a folder that holds one.
        std::fs::remove_file(&apart.file).unwrap();
        std::fs::create_dir(&apart.file).unwrap();
        std::fs::write(apart.file.join("held"), "").unwrap();
        assert!(apart.members_now(&BTreeSet::new()).is_err());
        assert!(apart.kept.lock().unwrap().is_empty());
        std::fs::remove_file(apart.file.join("held")).unwrap();
        std::fs::remove_dir(&apart.file).unwrap();
        // The file as it was, once it writes again.
        keep_json(&apart.file, &BTreeMap::from([(ann, "hers")])).unwrap();
        apart.members_now(&BTreeSet::from([ann])).unwrap();
        let opened = Apart::open(state.path()).unwrap();
        assert!(opened.kept.lock().unwrap().is_empty());
    }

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

    /// `inside`, sealed by `sealer` as its owner's.
    fn sealed(sealer: &Paired, inside: &[u8]) -> Vec<u8> {
        sealed_as(sealer, sealer.0.owner, &[sealer.0.owner], inside)
    }

    /// `inside`, sealed by `sealer` as `whose` file, `admins` its admins.
    fn sealed_as(sealer: &Paired, whose: PersonId, admins: &[PersonId], inside: &[u8]) -> Vec<u8> {
        let file = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let mut sealing = sealer
            .seal(whose, admins, Box::new(To(file.clone())))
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
        opened(paired, &sealed, &Opening::Phrase(words.to_owned()))
    }

    /// A new phrase on `paired`, kept by the Person.
    fn kept(paired: &Paired) -> Phrase {
        let phrase = paired.new_phrase(Owner::machine(), true).unwrap();
        (paired.keep_phrase(Owner::machine(), phrase.recipient.clone())).unwrap();
        phrase
    }

    /// A phrase shown holds once the Person kept it, and only the one
    /// shown last: one shown and not kept seals nothing (#3272).
    #[test]
    fn a_phrase_holds_once_kept_and_only_the_last_shown() {
        let at = tempfile::tempdir().unwrap();
        let paired = Paired::open(at.path(), PersonId::new()).unwrap();
        let held = || paired.0.log.lock().unwrap().read().recovery.clone();
        let keep = |recipient: &str| paired.keep_phrase(Owner::machine(), recipient.to_owned());
        let shown = paired.new_phrase(Owner::machine(), false).unwrap();
        assert!(held().is_none(), "shown, not kept");
        let last = paired.new_phrase(Owner::machine(), false).unwrap();
        assert_eq!(keep(&shown.recipient).unwrap_err().code, Code::Conflict);
        keep(&last.recipient).unwrap();
        assert_eq!(held().unwrap().recipient, last.recipient);
        assert_eq!(
            keep(&last.recipient).unwrap_err().code,
            Code::Conflict,
            "kept once"
        );
        // Kept, it holds: a new one is made only as asked (#3231).
        let refused = paired.new_phrase(Owner::machine(), false).unwrap_err();
        assert_eq!(refused.code, Code::Conflict);
        // Another machine's phrase, said in the log as this one showed.
        let late = paired.new_phrase(Owner::machine(), true).unwrap();
        let does = log::Does::Recovery {
            recipient: "age1elsewhere".to_owned(),
        };
        let mut log = paired.0.log.lock().unwrap();
        log.write(&paired.0.host, now_ms() + 1, None, does).unwrap();
        drop(log);
        let refused = keep(&late.recipient).unwrap_err();
        assert_eq!(refused.code, Code::Conflict, "the one made since holds");
        assert_eq!(held().unwrap().recipient, "age1elsewhere");
    }

    /// A phrase made on one machine is in the network's log: another
    /// machine of the Person seals to it, the phrase alone opens the file,
    /// and a new phrase is the one sealed to from then on.
    #[test]
    fn a_file_sealed_on_any_machine_of_the_network_opens_by_the_last_phrase() {
        let (at_arc, at_mac) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let arc = Paired::open(at_arc.path(), PersonId::new()).unwrap();
        let mac = Paired::open(at_mac.path(), PersonId::new()).unwrap();
        let none = mac
            .seal(mac.0.owner, &[], Box::new(io::sink()))
            .err()
            .unwrap();
        assert!(none.message.contains("network.phrase"), "{none:?}");
        let admit = Admit {
            host_key: mac.host_key_text(),
            name: "m1pro".to_owned(),
        };
        let first = kept(&mac);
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
        let next = kept(&mac);
        assert_ne!(next.recipient, first.recipient);
        arc.take(Owner::machine(), mac.entries()).unwrap();
        let old = round(&mac, &arc, &words, inside).unwrap_err();
        assert_eq!(old.code, Code::Forbidden, "{old:?}");
        let next = next.words.join(" ");
        assert_eq!(round(&mac, &arc, &next, inside).unwrap(), inside);

        let garbage = Opening::Phrase(next);
        let not = arc.open(Box::new(io::Cursor::new(b"not age".to_vec())), &garbage);
        assert_eq!(not.err().unwrap().code, Code::Invalid);

        // Out of the network, the Mac seals to that phrase still.
        let Opening::Phrase(next) = garbage else {
            unreachable!()
        };
        (arc.remove_machine(Owner::machine(), &mac.host_key_text(), None)).unwrap();
        mac.take(Owner::machine(), arc.entries()).unwrap();
        assert_eq!(mac.machines().len(), 1);
        assert_eq!(round(&mac, &mac, &next, inside).unwrap(), inside);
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
        said(&key.to_public())
    }

    /// Whether the file `paired` seals opens by `key` alone, as a device
    /// holding it opens it.
    fn opens_by(paired: &Paired, key: &x25519::Identity) -> bool {
        opens(&sealed(paired, b"inside"), key)
    }

    /// Each device of the network that says its seal key is sealed to,
    /// beside the phrase; one removed is not, and saying the same key
    /// again writes nothing.
    #[test]
    fn a_file_is_sealed_to_each_device_that_said_its_seal_key() {
        let state = tempfile::tempdir().unwrap();
        let paired = Paired::open(state.path(), PersonId::new()).unwrap();
        kept(&paired);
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

    /// Whether `file` opens by `key` alone, as a device holding it opens it.
    fn opens(file: &[u8], key: &x25519::Identity) -> bool {
        let opening = age::Decryptor::new_buffered(file).unwrap();
        (opening.decrypt([key as &dyn age::Identity].into_iter())).is_ok()
    }

    /// A member's file is sealed to their own phrase and devices and to
    /// each admin's devices: it opens by neither the owner's phrase nor
    /// another member's device. The owner's is sealed as before (#3049).
    #[test]
    fn a_members_file_opens_by_their_own_keys_and_the_admins_devices_alone() {
        let state = tempfile::tempdir().unwrap();
        let paired = Paired::open(state.path(), PersonId::new()).unwrap();
        let owner = paired.0.owner;
        let owners_words = kept(&paired).words.join(" ");
        let (laptop, _) = pair(&paired, 1);
        let (ann, bo, cy) = (PersonId::new(), PersonId::new(), PersonId::new());
        let device = |person, byte: u8| {
            let key = URL_SAFE_NO_PAD.encode([byte; 32]);
            let add = crate::tests::add(&key, &format!("device {byte}"));
            paired.add_as(add, None, person).unwrap().id
        };
        let (phone, bos, tablet) = (device(ann, 2), device(bo, 3), device(cy, 4));
        let keys: Vec<_> = (0..4).map(|_| x25519::Identity::generate()).collect();
        for (one, key) in [laptop, phone, bos, tablet].into_iter().zip(&keys) {
            paired.say_seal(one, raw(key)).unwrap();
        }
        let in_log = paired.0.log.lock().unwrap().read().devices.len();
        assert_eq!(in_log, 1, "a member's seal key is kept apart");
        // Cy is an admin, as the owner is; Bo a member like Ann.
        let admins = [owner, cy];

        let none = paired
            .seal(ann, &admins, Box::new(io::sink()))
            .err()
            .unwrap();
        assert!(none.message.contains("network.phrase"), "{none:?}");
        let shown = paired.member_phrase(ann, false).unwrap();
        let wrong = paired
            .member_keeps(ann, "age1other".to_owned())
            .unwrap_err();
        assert_eq!(wrong.code, Code::Conflict);
        paired.member_keeps(ann, shown.recipient.clone()).unwrap();
        let again = paired.member_phrase(ann, false).unwrap_err();
        assert_eq!(again.code, Code::Conflict, "kept, it holds");
        let held = || paired.0.log.lock().unwrap().read().recovery.clone();
        assert_ne!(
            held().unwrap().recipient,
            shown.recipient,
            "not the owner's"
        );

        let file = sealed_as(&paired, ann, &admins, b"Ann's");
        let [laptop, phone, bos, tablet] = &keys[..] else {
            unreachable!()
        };
        assert!(opens(&file, phone), "her device");
        assert!(opens(&file, laptop) && opens(&file, tablet), "the admins'");
        assert!(!opens(&file, bos), "not another member's");
        let by = |words: &str| opened(&paired, &file, &Opening::Phrase(words.to_owned()));
        assert_eq!(by(&shown.words.join(" ")).unwrap(), b"Ann's");
        assert_eq!(by(&owners_words).unwrap_err().code, Code::Forbidden);

        // The owner's file: their phrase and their devices, as before.
        let owners = sealed(&paired, b"the owner's");
        assert!(opens(&owners, laptop));
        assert!(!opens(&owners, phone) && !opens(&owners, tablet));
        let read = opened(&paired, &owners, &Opening::Phrase(owners_words));
        assert_eq!(read.unwrap(), b"the owner's");

        // Kept on this machine: read again as it starts.
        drop(paired);
        let again = Paired::open(state.path(), owner).unwrap();
        let file = sealed_as(&again, ann, &admins, b"Ann's");
        assert!(opens(&file, phone) && !opens(&file, bos));

        // Taken out, her phrase goes, here and on disk; what was sealed to
        // it opens by its words still.
        let unkept = again.member_phrase(bo, false).unwrap();
        Devices::members(
            &again,
            &BTreeMap::from([(owner, owner), (cy, cy)]),
            &BTreeMap::new(),
        );
        assert_eq!(
            again.member_keeps(bo, unkept.recipient).unwrap_err().code,
            Code::Conflict
        );
        let by = Opening::Phrase(shown.words.join(" "));
        assert_eq!(opened(&again, &file, &by).unwrap(), b"Ann's");
        drop(again);
        let again = Paired::open(state.path(), owner).unwrap();
        assert!(again.seal(ann, &admins, Box::new(io::sink())).is_err());
        assert!(again.member_phrase(ann, false).is_ok(), "one of her own");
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
        let made = kept(&paired);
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

    /// Opens a file as an X25519 key does, and keeps the file's key it
    /// unwrapped: what a device's page hands back.
    struct Recorded(x25519::Identity, RefCell<Option<[u8; 16]>>);

    impl age::Identity for Recorded {
        fn unwrap_stanza(&self, stanza: &Stanza) -> Option<Result<FileKey, age::DecryptError>> {
            use age::secrecy::ExposeSecret;
            Some(self.0.unwrap_stanza(stanza)?.map(|key| {
                let bytes = *key.expose_secret();
                *self.1.borrow_mut() = Some(bytes);
                FileKey::new(Box::new(bytes))
            }))
        }
    }

    /// The key of `file` as `key` unwraps it.
    fn file_key_of(file: &[u8], key: &x25519::Identity) -> [u8; 16] {
        let recorded = Recorded(key.clone(), RefCell::new(None));
        let opening = age::Decryptor::new_buffered(file).unwrap();
        let _ = opening.decrypt([&recorded as &dyn age::Identity].into_iter());
        recorded.1.into_inner().expect("sealed to it")
    }

    /// What `file` holds, opened `by` on `paired`.
    fn opened(paired: &Paired, file: &[u8], by: &Opening) -> Result<Vec<u8>, Refusal> {
        let mut opened = paired.open(Box::new(io::Cursor::new(file.to_vec())), by)?;
        let mut read = Vec::new();
        let cut = |error: io::Error| Refusal::invalid(error.to_string());
        opened.read_to_end(&mut read).map_err(cut)?;
        Ok(read)
    }

    /// A device opens a file by the key it unwrapped from the stanza
    /// sealed to it: the engine says them all, and opens by that key
    /// alone, which its header holds to.
    #[test]
    fn a_device_opens_a_file_by_the_key_it_unwraps_and_by_no_other() {
        let state = tempfile::tempdir().unwrap();
        let paired = Paired::open(state.path(), PersonId::new()).unwrap();
        kept(&paired);
        let (laptop, _) = pair(&paired, 1);
        let seal = x25519::Identity::generate();
        paired.say_seal(laptop, raw(&seal)).unwrap();
        let file = sealed(&paired, b"inside");

        let listed = paired.wrapped(Box::new(io::Cursor::new(file.clone())));
        let listed = listed.unwrap();
        assert_eq!(listed.len(), 2, "the phrase's and the laptop's");
        let key = |bytes: &[u8]| Opening::Key(Zeroizing::new(URL_SAFE_NO_PAD.encode(bytes)));
        let key = key(&file_key_of(&file, &seal));
        assert_eq!(opened(&paired, &file, &key).unwrap(), b"inside");
        let wrong = Opening::Key(Zeroizing::new(URL_SAFE_NO_PAD.encode([0; 16])));
        let wrong = opened(&paired, &file, &wrong).unwrap_err();
        assert_eq!(wrong.code, Code::Forbidden, "{wrong:?}");
        let cut = Opening::Key(Zeroizing::new("Bwc".to_owned()));
        let cut = opened(&paired, &file, &cut).unwrap_err();
        assert_eq!(cut.code, Code::Invalid, "a key cut short: {cut:?}");
        let short = &file[..file.len() - 8];
        assert!(opened(&paired, short, &key).is_err(), "a file cut short");
        let not = paired.wrapped(Box::new(io::Cursor::new(b"not age".to_vec())));
        assert_eq!(not.unwrap_err().code, Code::Invalid);
    }

    /// A machine's own seal key is made of its host key's seed by a label
    /// of its own, the same each time: a file a move seals to it opens by
    /// it alone, never by another machine's.
    #[test]
    fn a_move_s_file_opens_on_the_machine_it_was_sealed_to_alone() {
        let made = derived(&[7; 32], MACHINE_SALT, MACHINE_FOR).to_public();
        // Node's crypto (hkdfSync and X25519) makes the same of these.
        assert_eq!(said(&made), "gWpC0-uDJDc5BIZWRpWQfvRqmh5cEvbtpKWs4iSNmnY");
        let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let arc = Paired::open(a.path(), PersonId::new()).unwrap();
        let devbox = Paired::open(b.path(), PersonId::new()).unwrap();
        let key = devbox.machine_key().unwrap();
        assert_eq!(URL_SAFE_NO_PAD.decode(&key).unwrap().len(), 32);
        assert_ne!(key, arc.machine_key().unwrap(), "each machine's own");
        let again = Paired::open(b.path(), PersonId::new()).unwrap();
        assert_eq!(again.machine_key().unwrap(), key, "the same each time");
        let file = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let mut sealing = arc.seal_to(&key, Box::new(To(file.clone()))).unwrap();
        sealing.write_all(b"moved").unwrap();
        sealing.finish().unwrap();
        let file = file.lock().unwrap().clone();
        assert_eq!(opened(&devbox, &file, &Opening::Machine).unwrap(), b"moved");
        let refused = opened(&arc, &file, &Opening::Machine).unwrap_err();
        assert_eq!(refused.code, Code::Forbidden, "{refused:?}");
        let refused = arc.seal_to("not a key", Box::new(To(Default::default())));
        assert_eq!(refused.err().map(|r| r.code), Some(Code::Invalid));
    }

    /// The window's test of its half (`client/web/src/devices/seal.ts`)
    /// unwraps a file sealed here to a key it is given: made where there
    /// is none, which fails until it is committed, and held to what age
    /// opens here ever after.
    #[test]
    fn the_window_s_fixture_is_a_file_sealed_to_its_key() {
        use serde_json::{Value, json};
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../client/web/src/devices/seal.fixture.json");
        let state = tempfile::tempdir().unwrap();
        let paired = Paired::open(state.path(), PersonId::new()).unwrap();
        if !path.exists() {
            let seal = x25519::Identity::generate();
            let recipient = seal.to_public();
            let encryptor =
                age::Encryptor::with_recipients([&recipient as &dyn age::Recipient].into_iter())
                    .unwrap();
            let mut file = Vec::new();
            let mut writing = encryptor.wrap_output(&mut file).unwrap();
            writing.write_all(b"inside").unwrap();
            writing.finish().unwrap();
            use age::secrecy::ExposeSecret;
            let (_, secret) = bech32::decode(seal.to_string().expose_secret()).unwrap();
            let keys = paired.wrapped(Box::new(io::Cursor::new(file.clone())));
            let made = json!({
                "secret": URL_SAFE_NO_PAD.encode(secret),
                "public": raw(&seal),
                "keys": keys.unwrap(),
                "fileKey": URL_SAFE_NO_PAD.encode(file_key_of(&file, &seal)),
                "file": URL_SAFE_NO_PAD.encode(&file),
            });
            let made = serde_json::to_string_pretty(&made).unwrap();
            std::fs::write(&path, made + "\n").unwrap();
            panic!(
                "{} was missing and is written now: commit it",
                path.display()
            );
        }
        let fixture: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        let said = |name: &str| fixture[name].as_str().unwrap().to_owned();
        let file = URL_SAFE_NO_PAD.decode(said("file")).unwrap();
        let by = Opening::Key(Zeroizing::new(said("fileKey")));
        assert_eq!(opened(&paired, &file, &by).unwrap(), b"inside");
        let keys = paired.wrapped(Box::new(io::Cursor::new(file)));
        assert_eq!(json!(keys.unwrap()), fixture["keys"]);
    }
}
