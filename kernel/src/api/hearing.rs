//! What a session hears until it ends: a module's stream, and a Project's
//! log.

use super::{EngineFrame, Outgoing, result};
use crate::access::Held;
use crate::cursors::Heard;
use crate::events::EventFilter;
use crate::module::Stream;
use std::sync::Arc;
use tokio::sync::{mpsc, oneshot};

/// Forwards a stream's pieces, then says that it ended, or why its caller
/// hears it no more, once they lost the right they `held` it by.
pub(super) async fn hear(stream: u64, pieces: Stream, held: Held, out: mpsc::Sender<Outgoing>) {
    let last = tokio::select! {
        biased;
        why = held.lost() => result(stream, Err(why)),
        whole = forward(stream, pieces, &out) => match whole {
            true => EngineFrame::Ended { stream }.into(),
            false => return,
        },
    };
    let _ = out.send(last).await;
}

/// Forwards a stream's pieces until it ends; `false` when the connection
/// does first.
async fn forward(stream: u64, mut pieces: Stream, out: &mpsc::Sender<Outgoing>) -> bool {
    while let Some(data) = pieces.recv().await {
        let (written, sent) = oneshot::channel();
        let piece = Outgoing {
            frame: EngineFrame::Piece { stream, data },
            written: Some(written),
        };
        if out.send(piece).await.is_err() || sent.await.is_err() {
            return false;
        }
    }
    true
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
