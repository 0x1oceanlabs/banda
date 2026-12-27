//! The link across UniFFI, for the phone's frame (ADR 0202, decision 4):
//! each function here is one call of `banda-link` and nothing more. The
//! TypeScript client runs above it and takes these as its ports: a socket
//! of text frames, the device key's signature, a check of a signature, an
//! invitation's proof, random bytes and the origin. Beside them, the
//! device's keys for pushes and the opening of one.
//!
//! This crate is the one place of the link that `unsafe` is allowed in,
//! since what UniFFI generates crosses to another language by pointers.
//! It holds no logic: `tests/glue.rs` refuses a branch, a loop, a state
//! or a function that is not an export, but the one `match` that says
//! the link's error in this crate's words.
#![allow(unsafe_code)]

use std::sync::Arc;

use banda_link::process;

#[cfg(target_os = "android")]
mod android;

uniffi::setup_scaffolding!();

/// Why the link could not do what was asked: `banda_link::LinkError`, as
/// the other language reads it.
#[derive(Debug, thiserror::Error, uniffi::Error)]
pub enum LinkError {
    #[error("the link is not started")]
    NotStarted,
    #[error("{reason}")]
    Failed { reason: String },
}

impl From<banda_link::LinkError> for LinkError {
    fn from(error: banda_link::LinkError) -> Self {
        match error {
            banda_link::LinkError::NotStarted => Self::NotStarted,
            banda_link::LinkError::Failed { reason } => Self::Failed { reason },
        }
    }
}

/// The frame's listener for what its sockets hear. `socket` is the number
/// it gave [`link_open`].
#[uniffi::export(with_foreign)]
pub trait Hears: Send + Sync {
    fn on_open(&self, socket: u64, road: String);
    fn on_text(&self, socket: u64, text: String);
    fn on_closed(&self, socket: u64, why: String);
}

/// The frame's listener, as the link takes one.
struct Told(Arc<dyn Hears>);

impl process::Hears for Told {
    fn on_open(&self, socket: u64, road: String) {
        self.0.on_open(socket, road);
    }
    fn on_text(&self, socket: u64, text: String) {
        self.0.on_text(socket, text);
    }
    fn on_closed(&self, socket: u64, why: String) {
        self.0.on_closed(socket, why);
    }
}

/// `banda_link::process::start`.
#[uniffi::export]
pub fn link_start(
    seed: Vec<u8>,
    origin: String,
    hears: Arc<dyn Hears>,
) -> Result<String, LinkError> {
    Ok(process::start(seed, origin, Arc::new(Told(hears)))?)
}

/// `banda_link::machine`: the address the frame keeps and hands to
/// [`link_open`].
#[uniffi::export]
pub fn link_machine(host_key: String, relay: String) -> Result<String, LinkError> {
    Ok(banda_link::machine(&host_key, &relay)?)
}

/// `banda_link::process::open`.
#[uniffi::export]
pub fn link_open(
    socket: u64,
    address: String,
    invitation: Option<String>,
) -> Result<(), LinkError> {
    Ok(process::open(socket, address, invitation)?)
}

/// `banda_link::process::send`.
#[uniffi::export]
pub fn link_send(socket: u64, text: String) {
    process::send(socket, text);
}

/// `banda_link::process::close`.
#[uniffi::export]
pub fn link_close(socket: u64) {
    process::close(socket);
}

/// `banda_link::process::sign`.
#[uniffi::export]
pub fn link_sign(message: String) -> Result<String, LinkError> {
    Ok(process::sign(message)?)
}

/// `banda_link::verify`.
#[uniffi::export]
pub fn link_verify(key: String, message: String, sig: String) -> bool {
    banda_link::verify(&key, message.as_bytes(), &sig)
}

/// `banda_link::hmac`.
#[uniffi::export]
pub fn link_hmac(secret: String, message: String) -> Result<String, LinkError> {
    Ok(banda_link::hmac(&secret, message.as_bytes())?)
}

/// `banda_link::random`.
#[uniffi::export]
pub fn link_random(length: u32) -> Result<String, LinkError> {
    Ok(banda_link::random(length as usize)?)
}

/// `banda_link::push_keys`.
#[uniffi::export]
pub fn link_push_keys() -> Result<String, LinkError> {
    Ok(banda_link::push_keys()?)
}

/// `banda_link::push_says`.
#[uniffi::export]
pub fn link_push_says(keys: String) -> Result<String, LinkError> {
    Ok(banda_link::push_says(&keys)?)
}

/// `banda_link::push_release`.
#[uniffi::export]
pub fn link_push_release(keys: String, gateway: String, now: i64) -> Result<String, LinkError> {
    Ok(banda_link::push_release(&keys, &gateway, now)?)
}

/// `banda_link::push_opened`.
#[uniffi::export]
pub fn link_push_opened(keys: String, sealed: String) -> Result<String, LinkError> {
    Ok(banda_link::push_opened(&keys, &sealed)?)
}

/// `banda_link::process::pause`.
#[uniffi::export]
pub fn link_pause() {
    process::pause();
}
