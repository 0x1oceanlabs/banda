//! The terminals' holder (ADR 0175): a process apart from the engine that
//! owns each terminal's PTY, so a terminal outlives an engine restart. It
//! decides nothing: it starts a program as the engine's environment made
//! it, pumps its bytes, resizes it, keeps its last 1 MiB and waits for its
//! end. The engine stops a program by its session, as one of its own
//! (`Started::held`).
//!
//! - [`serve`] is the holder, which `banda hold` runs.
//! - [`Holder`] is the engine's side: it owns the holder, starts a
//!   program there, and meets what the last engine left ([`Kept`]).
//! - `wire.rs` is their private protocol.
//!
//! Unix's only: Windows' terminals come with ADR 0090's step 7.

mod client;
mod server;
mod wire;

pub use client::{Holder, Kept};
pub use server::serve;
pub use wire::Left;

/// How much of what a terminal printed the holder keeps, for an engine
/// that meets it after a crash (ADR 0175, decision 6).
pub const TAIL: usize = 1 << 20;
