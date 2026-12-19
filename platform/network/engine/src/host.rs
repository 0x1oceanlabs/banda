//! The machine's host key, kept in a file of its own: made there on first
//! use, and read with its private seed.

use std::path::Path;

use ring::rand::SystemRandom;
use ring::signature::Ed25519KeyPair;

/// The host key in `file`, made there on first use, with its private
/// seed where its layout is ring's own. One that does not read is put
/// aside and made again, so the engine starts all the same: the machine is
/// then another to its devices, which pair again. One that reads with no
/// seed found is kept: only the door by the key goes without it.
pub(crate) fn key(file: &Path) -> std::io::Result<(Ed25519KeyPair, Option<[u8; 32]>)> {
    let other = |error: &dyn std::fmt::Display| std::io::Error::other(error.to_string());
    let read = |bytes: &[u8]| {
        let key = Ed25519KeyPair::from_pkcs8(bytes).map_err(|error| other(&error))?;
        Ok((key, seed_of(bytes)))
    };
    match std::fs::read(file) {
        Ok(bytes) => match read(&bytes) {
            Ok(key) => return Ok(key),
            Err(error) => {
                tracing::warn!(%error, "the host key does not read: it is put aside, and made again");
                let _ = crate::files::set_aside(file, "unread");
            }
        },
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => return Err(error),
    }
    let made =
        Ed25519KeyPair::generate_pkcs8(&SystemRandom::new()).map_err(|error| other(&error))?;
    banda_system::host::write_private(file, made.as_ref())?;
    read(made.as_ref())
}

/// The private seed of `pkcs8`, an Ed25519 key as ring writes it: PKCS#8
/// v2, 83 bytes, the seed after a prefix of 16 and the public key after
/// it. None for another layout ring reads too, as an older ring's. A
/// `banda` CLI reads its own key's so (#3380).
pub fn seed_of(pkcs8: &[u8]) -> Option<[u8; 32]> {
    const PREFIX: [u8; 16] = [
        0x30, 0x51, 0x02, 0x01, 0x01, 0x30, 0x05, 0x06, 0x03, 0x2b, 0x65, 0x70, 0x04, 0x22, 0x04,
        0x20,
    ];
    if pkcs8.len() != 83 || pkcs8[..16] != PREFIX || pkcs8[48..51] != [0x81, 0x21, 0x00] {
        return None;
    }
    pkcs8[16..48].try_into().ok()
}
