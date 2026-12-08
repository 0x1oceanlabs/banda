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
//!   where none listens, and those that drain.
//! - `wire.rs` is their private protocol.
//!
//! Each terminal starts with what its engine knows it by, its meta. An
//! engine that stops leaves a record with each terminal
//! (`PtyControl::keep`) and says so ([`Holder::handover`]); one that
//! crashed leaves none. The next one meets each terminal with its meta,
//! that record once, its tail and how many bytes it printed in all. Quit
//! ends every terminal and the holder ([`Holder::end`]), and so does a
//! holder no owner came back to in 5 minutes. Holders of two versions
//! never meet: each listens on a socket named by its [`VERSION`], so one
//! an update left ends by its own rules. Each holder listens at a name of
//! its own, `hold-v4.<when>.sock`: an engine owns every one in its folder,
//! and tells each but one of its own build to drain (decision 7). One
//! that drains takes no new terminal and ends with its last.
//!
//! Unix's only: Windows' terminals come with ADR 0090's step 7.

mod client;
mod server;
mod start;
mod wire;

pub use client::Holder;
pub use server::serve;
pub use start::{Holders, start};
pub use wire::{Left, VERSION};

/// How much of what a terminal printed the holder keeps, for an engine
/// that meets it after a crash (ADR 0175, decision 6).
pub const TAIL: usize = 1 << 20;
