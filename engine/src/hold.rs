//! The terminals' holder, as the engine's own program runs it and its
//! engine owns it (ADR 0175, decisions 1 and 3). The holder itself and
//! its protocol are `banda_environments::hold`.

#[cfg(target_os = "linux")]
use crate::places::Places;
#[cfg(target_os = "linux")]
use banda_environments::{Fenced, hold::Holder};
#[cfg(target_os = "linux")]
use banda_kernel::KeptTerminal;
#[cfg(target_os = "linux")]
use banda_terminal::Handover;
use std::path::Path;
use std::process::ExitCode;
#[cfg(target_os = "linux")]
use std::sync::Arc;

/// How long a terminal the last engine left is given to end.
#[cfg(target_os = "linux")]
const GRACE: std::time::Duration = std::time::Duration::from_secs(2);

/// `banda hold`: holds terminals for the engine that owns `socket`.
pub fn run(socket: &Path) -> ExitCode {
    // A terminal's shell has the engine's limit on open files, not a
    // unit's 1024.
    crate::serve::open_files();
    let held = tokio::runtime::Runtime::new()
        .and_then(|runtime| runtime.block_on(banda_environments::hold::serve(socket)));
    match held {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("banda hold: {error}");
            ExitCode::FAILURE
        }
    }
}

/// Where this engine's holder listens: named by its protocol's version,
/// so a holder of another, which an update left, is never met.
#[cfg(target_os = "linux")]
fn socket(places: &Places) -> std::path::PathBuf {
    let version = banda_environments::hold::VERSION;
    places.state.join(format!("hold-v{version}.sock"))
}

/// `environment` with this engine's holder, which `banda` runs: as the
/// unit `<folder>-hold-v<version>` where the engine is a unit itself, else in a
/// session of its own. Where none starts, the terminals are the engine's
/// own, as before. The terminals the last engine left there, as it
/// restarted or crashed, go to `handover` (ADR 0175, decisions 5 and 6);
/// those no engine of this build started are ended.
#[cfg(target_os = "linux")]
pub async fn held(
    environment: Fenced,
    places: &Places,
    banda: &Path,
    unit: Option<&str>,
    handover: &Handover,
) -> (Fenced, Option<Arc<Holder>>) {
    match banda_environments::hold::start(banda, &socket(places), unit).await {
        Ok((holder, kept)) => {
            if !kept.is_empty() {
                tracing::info!(terminals = kept.len(), left = ?holder.left(), "the last engine left terminals");
            }
            let ended = handover.handed(kept);
            if !ended.is_empty() {
                tracing::info!(
                    terminals = ended.len(),
                    "terminals no engine of this build started are ended"
                );
            }
            stop(ended);
            let holder = Arc::new(holder);
            (environment.held(holder.clone()), Some(holder))
        }
        Err(error) => {
            tracing::warn!(%error, "no holder started: a terminal ends with the engine");
            (environment, None)
        }
    }
}

/// Stops the programs of terminals no one takes up.
#[cfg(target_os = "linux")]
pub fn stop(terminals: Vec<KeptTerminal>) {
    for mut terminal in terminals {
        tokio::spawn(async move {
            let _ = terminal.started.stop(GRACE).await;
        });
    }
}

/// What becomes of this engine's terminals as it stops (ADR 0175): Quit,
/// `banda stop` or the window it is the child of closing, ends them, and
/// the holder with them (decision 9); any other stop, a restart or its
/// service's, leaves each with its program for the next engine, then
/// tells the holder (decision 5). Where that fails, the next one draws
/// them again, as after a crash.
#[cfg(target_os = "linux")]
pub async fn stopping(
    holder: Option<Arc<Holder>>,
    handover: Handover,
    places: &Places,
    with_parent: bool,
) {
    let Some(holder) = holder else {
        return;
    };
    let quit = crate::moving::onto().is_none() && (with_parent || crate::run::quit(places));
    let done = tokio::task::spawn_blocking(move || {
        if quit {
            holder.end().map(|()| 0)
        } else {
            let left = handover.leave();
            holder.handover().map(|()| left)
        }
    })
    .await
    .unwrap_or_else(|error| Err(std::io::Error::other(error)));
    match (quit, done) {
        (true, Ok(_)) => tracing::info!("the terminals end with Banda"),
        (false, Ok(terminals)) => {
            tracing::info!(terminals, "the terminals are handed to the next engine");
        }
        (_, Err(error)) => tracing::warn!(%error, quit, "the holder did not hear the engine stop"),
    }
}
