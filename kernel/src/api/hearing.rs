//! What a session hears until it ends: a module's stream, and a Project's
//! log.

use super::{EngineFrame, Outgoing, result};
use crate::access::Held;
use crate::cursors::Heard;
use crate::events::EventFilter;
use crate::module::Stream;
use crate::{Code, Refusal};
use std::sync::Arc;
use tokio::sync::{mpsc, oneshot, watch};

/// Runs `hears`, which forwards what subscription or stream `id` hears,
/// until it ends or its caller loses the right they `held` it by: then it
/// says why, and forwards no more.
pub(super) async fn while_held(
    id: u64,
    held: Held,
    out: mpsc::Sender<Outgoing>,
    hears: impl Future<Output = ()>,
) {
    let why = tokio::select! {
        biased;
        why = held.lost() => why,
        () = hears => return,
    };
    let _ = out.send(result(id, Err(why))).await;
}

/// Opens stream `id`, refused its caller, once it may hear it: `opens` is
/// asked again at each of the machine's members' `changes`, and says
/// nothing while it is `forbidden` still. Opened, it is answered and heard
/// as any other.
pub(super) async fn once_let<T>(
    id: u64,
    opens: impl AsyncFn() -> Result<(Stream, Held), Refusal>,
    mut changes: watch::Receiver<T>,
    out: mpsc::Sender<Outgoing>,
) {
    while changes.changed().await.is_ok() {
        let (pieces, held) = match opens().await {
            Ok(opened) => opened,
            Err(still) if still.code == Code::Forbidden => continue,
            Err(refusal) => {
                let _ = out.send(result(id, Err(refusal))).await;
                return;
            }
        };
        let ok = serde_json::json!({ "stream": id });
        let _ = out.send(result(id, Ok(ok))).await;
        return while_held(id, held, out.clone(), hear(id, pieces, out)).await;
    }
}

/// Forwards a stream's pieces, then says that it ended.
pub(super) async fn hear(stream: u64, mut pieces: Stream, out: mpsc::Sender<Outgoing>) {
    while let Some(data) = pieces.recv().await {
        let (written, sent) = oneshot::channel();
        let piece = Outgoing {
            frame: EngineFrame::Piece { stream, data },
            written: Some(written),
        };
        if out.send(piece).await.is_err() || sent.await.is_err() {
            return;
        }
    }
    let _ = out.send(EngineFrame::Ended { stream }.into()).await;
}

/// Replays the stored events after `after`, then forwards live ones, with no
/// gap and no repeat (see `cursors::Heard`).
pub(super) async fn follow(
    project: Arc<crate::Project>,
    subscription: u64,
    after: i64,
    filter: EventFilter,
    out: mpsc::Sender<Outgoing>,
) {
    let mut heard = Heard::new(&project, after, filter);
    // It holds the Project only while it reads the log.
    drop(project);
    loop {
        let event = match heard.next().await {
            Ok(Some(event)) => event,
            Ok(None) => return,
            Err(error) => {
                tracing::error!(%error, "a subscription could not read the log");
                let _ = out.send(EngineFrame::Resync { subscription }.into()).await;
                return;
            }
        };
        let frame = EngineFrame::Event {
            subscription,
            event,
        };
        if out.send(frame.into()).await.is_err() {
            return;
        }
    }
}
