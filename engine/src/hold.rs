//! The terminals' holder, as the engine's own program runs it and its
//! engine owns it (ADR 0175, decisions 1 and 3). The holder itself and
//! its protocol are `banda_environments::hold`.

#[cfg(target_os = "linux")]
use crate::places::Places;
#[cfg(target_os = "linux")]
use banda_environments::{Fenced, hold::Holder, hold::Left};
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

/// Where this engine's holder listens.
#[cfg(target_os = "linux")]
fn socket(places: &Places) -> std::path::PathBuf {
    places.state.join("hold.sock")
}

/// `environment` with this engine's holder, which `banda` runs: as the
/// unit `<folder>-hold` where the engine is a unit itself, else in a
/// session of its own. Where none starts, the terminals are the engine's
/// own, as before. The terminals the last engine handed over as it
/// restarted go to `handover`; what else it left there is ended, as after
/// a crash (ADR 0175, decision 5; step 3 draws those again).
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
            let ended = match holder.left() {
                Left::Handover => handover.handed(kept),
                _ => kept,
            };
            if !ended.is_empty() {
                tracing::info!(terminals = ended.len(), left = ?holder.left(), "the last engine's terminals are ended");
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

/// Hands this engine's open terminals to the next, as it stops for a
/// restart: each left with its program in the holder, then the holder
/// told. Where that fails, they end with this engine.
#[cfg(target_os = "linux")]
pub async fn hand_over(holder: Arc<Holder>, handover: Handover) {
    let handed = tokio::task::spawn_blocking(move || {
        let left = handover.leave();
        holder.handover().map(|()| left)
    })
    .await
    .unwrap_or_else(|error| Err(std::io::Error::other(error)));
    match handed {
        Ok(terminals) => tracing::info!(terminals, "the terminals are handed to the next engine"),
        Err(error) => {
            tracing::warn!(%error, "the terminals could not be handed over: they end with the engine");
        }
    }
}
