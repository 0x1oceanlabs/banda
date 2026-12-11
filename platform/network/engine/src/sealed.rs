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
//! The phrase is the one recipient for now: ADR 0184, decision 5, seals
//! to each device's key and a team's admins' devices too, which wait
//! (#2949).
#![allow(deprecated)]

use crate::{NetworkModule, Owner, Paired, internal, log};
use age::x25519;
use banda_kernel::{Call, Opening, Refusal, Sealer, Sealing, now_ms};
use bip39::Mnemonic;
use ring::hkdf;
use ring::rand::{SecureRandom, SystemRandom};
use schemars::JsonSchema;
use serde::Serialize;
use std::io::{self, BufReader, Read, Write};
use ts_rs::TS;
use zeroize::Zeroizing;

/// What the phrase's key is drawn from it as: a new way is a new salt.
const SALT: &[u8] = b"banda/recovery/1";

/// What the phrase's key is for, beside its salt.
const FOR: &[u8] = b"age X25519 identity";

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

/// The words `words` as a phrase Banda made, or why not in words.
fn phrase_of(words: &str) -> Result<Mnemonic, Refusal> {
    Mnemonic::parse_normalized(&Zeroizing::new(words.to_lowercase())).map_err(|_| {
        Refusal::invalid(
            "These words are not a recovery phrase Banda made: one is wrong or missing.",
        )
    })
}

impl NetworkModule {
    /// `network.phrase`: the owner's alone.
    pub(crate) async fn phrase_for(&self, call: &Call) -> Result<Phrase, Refusal> {
        let owner = self.owners(call)?;
        let paired = self.paired.clone();
        crate::written(move || paired.new_phrase(owner)).await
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

impl Sealer for Paired {
    fn seal(&self, to: Box<dyn Write + Send>) -> Result<Box<dyn Sealing>, Refusal> {
        let recovery = (self.0.log.lock().unwrap().read().recovery.clone()).ok_or_else(|| {
            Refusal::invalid(
                "There is no recovery phrase to seal this file to yet: make one with network.phrase first.",
            )
        })?;
        let recipient: x25519::Recipient = recovery.recipient.parse().map_err(internal)?;
        let recipients = [&recipient as &dyn age::Recipient];
        let sealing = age::Encryptor::with_recipients(recipients.into_iter()).map_err(internal)?;
        Ok(Box::new(Sealed(sealing.wrap_output(to).map_err(internal)?)))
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

    /// Seals `inside` by `paired`, and opens it again by `words`.
    fn round(
        paired: &Paired,
        sealer: &Paired,
        words: &str,
        inside: &[u8],
    ) -> Result<Vec<u8>, Refusal> {
        let file = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        struct To(std::sync::Arc<std::sync::Mutex<Vec<u8>>>);
        impl Write for To {
            fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
                self.0.lock().unwrap().write(bytes)
            }
            fn flush(&mut self) -> io::Result<()> {
                Ok(())
            }
        }
        let mut sealing = sealer.seal(Box::new(To(file.clone())))?;
        sealing.write_all(inside).unwrap();
        sealing.finish().unwrap();
        let sealed = file.lock().unwrap().clone();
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
        let none = mac.seal(Box::new(io::sink())).err().unwrap();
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
