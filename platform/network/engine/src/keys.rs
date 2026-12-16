//! What fits as a key, and as a machine's name beside its host key.

use crate::NAME_MOST;
use banda_kernel::Refusal;
use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;

/// A machine's `name`, as it is kept, where it and its `host_key` fit.
pub(crate) fn machine_named<'a>(name: &'a str, host_key: &str) -> Result<&'a str, Refusal> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > NAME_MOST {
        return Err(Refusal::invalid(format!(
            "A machine's name has 1 to {NAME_MOST} characters."
        )));
    }
    host_key_fits(host_key)?;
    Ok(name)
}

/// Refuses `host_key` unless it is an Ed25519 public key, as a machine's is.
pub(crate) fn host_key_fits(host_key: &str) -> Result<(), Refusal> {
    if !is_key(host_key) {
        return Err(Refusal::invalid(
            "A machine's host key is an Ed25519 public key: 32 bytes, as base64url.",
        ));
    }
    Ok(())
}

/// Whether `text` is an Ed25519 public key, as base64url says one.
pub(crate) fn is_key(text: &str) -> bool {
    key_bytes(text).is_some()
}

/// A key's 32 bytes, as base64url says them; none for anything else.
pub(crate) fn key_bytes(text: &str) -> Option<[u8; 32]> {
    URL_SAFE_NO_PAD.decode(text).ok()?.try_into().ok()
}
