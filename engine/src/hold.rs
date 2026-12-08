//! The terminals' holder, as the engine's own program runs it and its
//! engine owns it (ADR 0175, decisions 1 and 3). The holder itself and
//! its protocol are `banda_environments::hold`.

#[cfg(target_os = "linux")]
use crate::places::Places;
#[cfg(target_os = "linux")]
use banda_environments::Fenced;
use std::path::Path;
use std::process::ExitCode;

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
/// own, as before. What the last engine left there is ended: a restart
/// does not hand its terminals over yet (ADR 0175, steps 2 and 3).
#[cfg(target_os = "linux")]
pub async fn held(
    environment: Fenced,
    places: &Places,
    banda: &Path,
    unit: Option<&str>,
) -> Fenced {
    match banda_environments::hold::start(banda, &socket(places), unit).await {
        Ok((holder, kept)) => {
            if !kept.is_empty() {
                tracing::info!(terminals = kept.len(), left = ?holder.left(), "the last engine's terminals are ended");
            }
            for mut terminal in kept {
                tokio::spawn(async move {
                    let _ = terminal.started.stop(GRACE).await;
                });
            }
            environment.held(holder)
        }
        Err(error) => {
            tracing::warn!(%error, "no holder started: a terminal ends with the engine");
            environment
        }
    }
}
