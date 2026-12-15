//! The system layer under the kernel (#3391): the machine's ways where the
//! engine needs them alike on every system. It knows no Project and no
//! module; the kernel depends on it, never the other way.
//!
//! - [`host`] is the host system's ways: the PATH a program is found on,
//!   how paths compare, the names Windows refuses, a file renamed into
//!   place (ADR 0090, decision 3).
//! - [`Started`] is the handle that stops what a program started, its
//!   children too ([`processes`] finds them).
//! - [`Watch`] watches folders (ADR 0073, decision 14).
//! - [`https`] is the one client for the requests the engine makes itself.
//! - [`gh`] reads gh's sign-in where gh keeps it, with no program run.

pub mod gh;
pub mod host;
pub mod https;
#[cfg(unix)]
pub mod processes;
mod started;
mod watching;

pub use started::Started;
pub use watching::{Changed, Watch};

/// What the kernel alone takes of this layer, and shows no module again
/// (#3391): a folder read beneath Banda's own through no link, a folder
/// made, and the one watcher's folders. They were the kernel's own before
/// the move. Other crates take the rest of the layer (#3553); none names
/// this door (`the_system_layer_is_beneath_banda_and_its_kernel_door_the_kernels`).
pub mod kernel {
    pub use crate::host::beneath::{Dir, Found};
    pub use crate::host::made::folder_made;
    pub use crate::watching::{Released, let_go_under, watch};
}

/// The variable that names this Banda's own `banda` to what the engine
/// starts, a terminal's program or a Harness's process, which all they
/// start inherits: a Banda's command among the Person's runs it when it is
/// called as `banda`, so inside a Banda `banda` is the Banda one is in
/// even where a shell put another first on its PATH (ADR 0141, decision
/// 4; [`host::inside`]).
pub const BANDA_VARIABLE: &str = "BANDA_BIN";

static VERSION: std::sync::OnceLock<&'static str> = std::sync::OnceLock::new();

/// Banda's version, as its app says it (ADR 0033, decision 2): the one
/// the engine was built with (`engine/build.rs`), told as it starts, so a
/// new version rebuilds the engine alone. The workspace's until then.
pub fn version() -> &'static str {
    VERSION.get().copied().unwrap_or(env!("CARGO_PKG_VERSION"))
}

/// Tells the modules Banda's version; the engine does, once, as it starts.
pub fn set_version(version: &'static str) {
    let _ = VERSION.set(version);
}
