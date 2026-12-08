//! The terminals' holder (ADR 0175): a process apart from the engine that
//! owns each terminal's PTY, so a terminal outlives an engine restart. It
//! decides nothing: it starts a program as the engine's environment made
//! it, pumps its bytes, resizes it, keeps its last 1 MiB and waits for its
//! end. The engine stops a program by its session, as one of its own
//! (`Started::held`).
//!
//! - [`serve`] is the holder, which `banda hold` runs.
//! - [`Holder`] is the engine's side: it owns the holder, starts a
//!   program there, and meets what the last engine left (`KeptTerminal`).
//! - [`start`] owns the holder for an engine, starting one apart from it
//!   where none listens.
//! - `wire.rs` is their private protocol.
//!
//! Only a handover keeps them: an engine that stops to restart leaves a
//! record with each terminal (`PtyControl::keep`) and says so
//! ([`Holder::handover`]), and the next one meets each terminal with that
//! record, once, and how many bytes it printed in all. A holder whose owner went with none
//! ends, and its terminals hang up, as they did with the engine; so does
//! one whose owner handed over and no next came in a minute.
//!
//! Unix's only: Windows' terminals come with ADR 0090's step 7.

mod client;
mod server;
mod start;
mod wire;

pub use client::Holder;
pub use server::serve;
pub use start::start;
pub use wire::Left;

/// How much of what a terminal printed the holder keeps, for an engine
/// that meets it after a crash (ADR 0175, decision 6).
pub const TAIL: usize = 1 << 20;
