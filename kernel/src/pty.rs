//! The terminal a program runs on, as the environment port hands it back
//! (ADR 0090, decision 3): a module reads what the program prints on it,
//! types into it, resizes it and asks what runs in front, and holds no
//! system's own terminal. The `local` environment's is a PTY on Unix; on
//! Windows a ConPTY comes with ADR 0090's step 7.

use std::fmt;
use std::io;
use std::sync::Arc;
use tokio::io::{AsyncRead, AsyncWrite};

/// A terminal's size, in cells.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PtySize {
    pub rows: u16,
    pub cols: u16,
}

/// A program's terminal, in parts a module holds apart: one task reads
/// it, another types, and the terminal itself is shared.
pub struct Pty {
    /// What the program prints, which reads an end or an error once
    /// nothing holds the terminal open.
    pub output: Box<dyn AsyncRead + Send + Unpin>,
    /// What is typed to it.
    pub input: Box<dyn AsyncWrite + Send + Unpin>,
    /// The terminal itself.
    pub control: Arc<dyn PtyControl>,
}

impl fmt::Debug for Pty {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Pty").finish_non_exhaustive()
    }
}

/// A terminal itself: its size, and what runs in front on it.
pub trait PtyControl: Send + Sync {
    /// Gives it `size`, which what runs on it hears.
    fn resize(&self, size: PtySize) -> io::Result<()>;

    /// The process in front, which what is typed reaches: on Unix the
    /// leader of the terminal's foreground process group.
    fn front(&self) -> Option<u32>;

    /// Leaves `record` with the terminal, for the engine after this one
    /// alone, where the terminal outlives the engine (ADR 0175, decision
    /// 5). Unsupported where it does not.
    fn keep(&self, _record: &str) -> io::Result<()> {
        Err(io::ErrorKind::Unsupported.into())
    }

    /// Whether the terminal outlives the engine, in a holder (ADR 0175):
    /// a restart hands it over rather than end it.
    fn outlives(&self) -> bool {
        false
    }
}

/// A terminal that outlived the engine before this one, as its holder
/// kept it (ADR 0175): what it was started with, what that engine left
/// with it, how to hold it, and the last of what it printed.
pub struct KeptTerminal {
    /// What its module started it with (`Program::outliving`).
    pub meta: String,
    /// What the engine before left with it as it handed over
    /// ([`PtyControl::keep`]); empty after a crash.
    pub record: String,
    pub size: PtySize,
    pub started: crate::Started,
    pub pty: Pty,
    /// What it printed last, up to 1 MiB, before what `pty` reads.
    pub tail: Vec<u8>,
    /// How many bytes it printed in all, of which `tail` is the last: an
    /// engine that read so many takes only the rest.
    pub printed: u64,
}

impl fmt::Debug for KeptTerminal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        (f.debug_struct("KeptTerminal"))
            .field("size", &self.size)
            .field("printed", &self.printed)
            .finish_non_exhaustive()
    }
}
