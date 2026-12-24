//! What a program of this host prints, as the network asks one for its own
//! books: `tailscale` (`served.rs`), and who listens on a port
//! (`listens.rs`).

use std::process::{Output, Stdio};
use std::time::Duration;

/// Why a program printed nothing.
pub(crate) enum Unprinted {
    /// It is not on this host.
    Missing,
    Broken(std::io::Error),
    Late,
}

/// What `program args` printed and ended with, given `within`.
pub(crate) async fn printed(
    program: &str,
    args: &[&str],
    within: Duration,
) -> Result<Output, Unprinted> {
    let mut asked = banda_system::host::command(program).map_err(|_| Unprinted::Missing)?;
    let asked = banda_system::host::starting(|| asked.args(args).stdin(Stdio::null()).output());
    match tokio::time::timeout(within, asked).await {
        Ok(said) => said.map_err(Unprinted::Broken),
        Err(_) => Err(Unprinted::Late),
    }
}
