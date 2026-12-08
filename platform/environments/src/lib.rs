//! Where a Project's programs run: the adapters of the kernel's
//! environment port ([`banda_kernel::Environment`], ADR 0084). This crate
//! is the one place a program Banda runs for a Project starts; an
//! architecture test keeps every other crate from starting one
//! (`tests/architecture.rs`).
//!
//! - [`Local`] runs it on the host, as the Person's own programs run:
//!   their environment, their files, their network.
//! - [`Fenced`] is `Local` with the fence (ADR 0083, decision 1): a
//!   Harness's programs start behind `banda fence` where it holds, with
//!   their Project's holes in it.
//! - [`Recorded`] writes down what it is asked to start, and whose program
//!   it is, before another adapter starts it, so a test sees that a program
//!   went through its Project's environment, and whose.
//! - [`hold`] is the terminals' holder (ADR 0175), on Unix: a process of
//!   its own that keeps a terminal's program and its tail while the engine
//!   restarts, and the engine's side of it.
//!
//! The `container` and `sandbox` adapters (ADR 0084) come here too. The
//! architecture test names each place a program is made, and whose it is.

mod fenced;
#[cfg(unix)]
pub mod hold;
mod local;
mod pty;
mod recorded;

#[cfg(target_os = "linux")]
pub use fenced::probe;
pub use fenced::{Fenced, Session, SshAgents};
pub use local::Local;
pub use recorded::{Asked, Asks, How, Recorded};
