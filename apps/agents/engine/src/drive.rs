//! A turn while its Harness works, whichever kind of turn it is: one the
//! outbox started (`effects.rs`) and one the Agent went on with by itself
//! (`between.rs`) run the same way. What the session says is written into the Thread, and the turn ends as its Harness says;
//! when what it says cannot be written, the turn stops and fails.

use crate::acp::Said;
use crate::live::TurnRun;
use crate::model::Failure;
use crate::rules::Ending;
use crate::transcript::{Holder, Transcript};
use banda_harnesses::AtWork;
use std::future::Future;
use std::time::Duration;
use tokio::sync::mpsc;

/// How long a Harness may take to stop a turn that cannot go on.
const STOPPING: Duration = Duration::from_secs(10);

/// Tells what a turn that ended as `ending` says of its account's limits, by
/// which its Harnesses know where a new Task starts. A `slash` command that
/// went through may have asked no model, so it says nothing, also one the
/// session does not offer.
pub fn tell(at_work: &AtWork, ending: &Ending, slash: bool) {
    if let Some(Failure::UsageLimit { until, .. }) = ending.failure {
        at_work.refused(ending.limit.clone(), until);
    } else if ending.state.done() && !slash {
        at_work.went();
    }
}

/// Runs `run`, which its session holds: what comes on `hear` is written
/// by `transcript`, and `ended` says how the Harness ended the turn.
/// `unanswered` runs beside them, and gives the turn up if its Harness
/// does not end it a grace after a stop: its prompt is abandoned, so `hear`
/// and `ended` end as they would, what it said stays as written, and the
/// turn ends [`Ending::unanswered`].
pub async fn drive(
    run: &TurnRun,
    mut transcript: Transcript,
    hear: &mut mpsc::UnboundedReceiver<Said>,
    ended: impl Future<Output = Ending>,
    unanswered: impl Future<Output = ()>,
) -> Ending {
    let (mut ended, mut unanswered) = (std::pin::pin!(ended), std::pin::pin!(unanswered));
    // Both at once: what says how the turn ended may be what feeds `hear`.
    let (mut ending, mut timed) = (None, false);
    let listened = {
        let mut listening = std::pin::pin!(transcript.listen(Holder::Turn(run), hear));
        loop {
            tokio::select! {
                listened = &mut listening => break listened,
                done = &mut ended, if ending.is_none() => ending = Some(done),
                () = &mut unanswered, if !timed => timed = true,
            }
        }
    };
    if run.given_up() {
        // Ended once its session is let go, so its Thread's next turn
        // starts in none that is closing.
        if !timed {
            unanswered.await;
        }
        if let Err(error) = listened {
            tracing::warn!(%error, "what a turn the Harness did not end said was not all written");
        }
        return Ending::unanswered().resets(transcript.resets);
    }
    if let Err(reason) = listened {
        // What the Harness says cannot be written: the turn stops and
        // fails, unless the session already went on with another turn.
        if let Err(error) = run.stop() {
            tracing::warn!(%error, "a turn that could not be written could not be stopped");
        }
        if ending.is_none() {
            let _ = tokio::time::timeout(STOPPING, ended).await;
        }
        return Ending::failed(reason, None);
    }
    let ending = match ending {
        Some(ending) => ending,
        None => ended.await,
    };
    match transcript.ends_silent().await {
        Ok(silent) => Ending {
            silent,
            ..ending.resets(transcript.resets)
        },
        Err(reason) => Ending::failed(reason, None),
    }
}
