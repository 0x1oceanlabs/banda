//! The terminals' holder, as the engine's own program runs it and its
//! engine owns it (ADR 0175, decisions 1 and 3). The holder itself and
//! its protocol are `banda_environments::hold`.

use crate::places::Places;
use banda_environments::{
    Fenced,
    hold::{Holder, Holders},
};
use banda_kernel::KeptTerminal;
use banda_terminal::Handover;
use std::path::Path;
use std::process::ExitCode;
use std::sync::Arc;

/// How long a terminal the last engine left is given to end.
const GRACE: std::time::Duration = std::time::Duration::from_secs(2);

/// The build this `banda` is, as the kernel was told, by its build id,
/// else its version: a holder of another build drains (ADR 0175, decision
/// 7).
fn build() -> &'static str {
    banda_kernel::build().unwrap_or(banda_kernel::version())
}

/// `banda hold`: holds terminals for the engine that owns `socket`.
pub fn run(socket: &Path) -> ExitCode {
    // Apart from the engine that started it, in a session and so a process
    // group of its own: neither the engine's hangup nor launchd's stop of
    // the engine's group reaches it (ADR 0175, decision 3). A unit's main
    // process leads its own session already, and keeps it.
    let _ = rustix::process::setsid();
    banda_kernel::set_build(crate::build_id::own());
    // A terminal's shell has the engine's limit on open files, not a
    // unit's 1024.
    crate::serve::open_files();
    let held = tokio::runtime::Runtime::new()
        .and_then(|runtime| runtime.block_on(banda_environments::hold::serve(socket, build())));
    match held {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("banda hold: {error}");
            ExitCode::FAILURE
        }
    }
}

/// `environment` with this engine's holder, which `banda` runs: as the
/// unit `<folder>-hold-v<version>-<when>` where the engine is a unit
/// itself, else as its child, in a session of its own. Where none starts, the terminals are the engine's
/// own, as before. The terminals the last engine left there, as it
/// restarted or crashed, go to `handover` (ADR 0175, decisions 5 and 6);
/// those no engine of this build started are ended. A holder of another
/// build drains: its terminals go on there, and new ones start in this
/// build's (decision 7). Every holder it owns, its own first.
pub async fn held(
    environment: Fenced,
    places: &Places,
    banda: &Path,
    unit: Option<&str>,
    handover: &Handover,
) -> (Fenced, Vec<Arc<Holder>>) {
    match banda_environments::hold::start(banda, &places.state, unit, build()).await {
        Ok(Holders {
            own,
            draining,
            kept,
        }) => {
            if !kept.is_empty() {
                tracing::info!(terminals = kept.len(), "the last engine left terminals");
            }
            if own.is_none() {
                tracing::warn!(
                    "no holder of this build started: a new terminal ends with the engine"
                );
            }
            if !draining.is_empty() {
                tracing::info!(holders = draining.len(), "holders of another build drain");
            }
            let ended = handover.handed(kept);
            if !ended.is_empty() {
                tracing::info!(
                    terminals = ended.len(),
                    "terminals no engine of this build started are ended"
                );
            }
            stop(ended);
            let own = own.map(Arc::new);
            let environment = match &own {
                Some(own) => environment.held(own.clone()),
                None => environment,
            };
            let holders = (own.into_iter())
                .chain(draining.into_iter().map(Arc::new))
                .collect();
            (environment, holders)
        }
        Err(error) => {
            tracing::warn!(%error, "no holder started: a terminal ends with the engine");
            (environment, Vec::new())
        }
    }
}

/// Stops the programs of terminals no one takes up.
pub fn stop(terminals: Vec<KeptTerminal>) {
    for mut terminal in terminals {
        tokio::spawn(async move {
            let _ = terminal.started.stop(GRACE).await;
        });
    }
}

/// What becomes of this engine's terminals as it stops (ADR 0175): Quit,
/// `banda stop` or the window it is the child of closing, ends them, and
/// every holder with them (decision 9); any other stop, a restart or its
/// service's, leaves each with its program for the next engine, then
/// tells each holder (decision 5). Where that fails, the next one draws
/// them again, as after a crash.
pub async fn stopping(
    holders: Vec<Arc<Holder>>,
    handover: Handover,
    places: &Places,
    with_parent: bool,
) {
    if holders.is_empty() {
        return;
    }
    let quit = crate::moving::onto().is_none() && (with_parent || crate::run::quit(places));
    let done = tokio::task::spawn_blocking(move || {
        // Each is told at once, whatever another answered.
        let each = |tell: fn(&Holder) -> std::io::Result<()>| {
            std::thread::scope(|scope| {
                let telling: Vec<_> = (holders.iter())
                    .map(|holder| scope.spawn(move || tell(holder)))
                    .collect();
                (telling.into_iter())
                    .map(|told| {
                        told.join()
                            .unwrap_or_else(|_| Err(std::io::Error::other("panicked")))
                    })
                    .fold(Ok(()), Result::and)
            })
        };
        if quit {
            each(Holder::end).map(|()| 0)
        } else {
            let left = handover.leave();
            each(Holder::handover).map(|()| left)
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
