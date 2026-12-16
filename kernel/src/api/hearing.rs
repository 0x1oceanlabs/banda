//! What a session hears until it ends: a module's stream, and a Project's
//! log.

use super::{EngineFrame, Outgoing, result};
use crate::access::{Held, Stands};
use crate::cursors::Heard;
use crate::events::{self, EventFilter};
use crate::module::Stream;
use crate::{Code, Refusal};
use std::sync::Arc;
use tokio::sync::{mpsc, oneshot};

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

/// Answers stream `id` that it opened, then gives what hears it, for as
/// long as its caller may.
pub(super) async fn opened(
    id: u64,
    (pieces, held): (Stream, Held),
    out: mpsc::Sender<Outgoing>,
) -> impl Future<Output = ()> {
    // The answer goes out before the first piece.
    let ok = serde_json::json!({ "stream": id });
    let _ = out.send(result(id, Ok(ok))).await;
    while_held(id, held, out.clone(), hear(id, pieces, out))
}

/// What `opens` gives a caller it refused, once they may hear it: it is
/// asked again each time the role they `stand` by changed, while it is
/// `forbidden` still.
pub(super) async fn once_let(
    opens: impl AsyncFn() -> Result<(Stream, Held), Refusal>,
    mut stand: Stands,
) -> Result<(Stream, Held), Refusal> {
    loop {
        stand.changed().await;
        match opens().await {
            Err(still) if still.code == Code::Forbidden => {}
            then => return then,
        }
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
/// gap and no repeat (see `cursors::Heard`). A log that closed says nothing
/// while its Project is gone, as the Projects' list says that; `again` ends
/// once it is open anew, with another log, and the view is read again. An
/// event `told` does not give its caller is passed over, and not said later,
/// when their role is another: what they read then, they read anew.
pub(super) async fn follow(
    project: Arc<crate::Project>,
    again: impl Future<Output = ()>,
    subscription: u64,
    after: i64,
    filter: EventFilter,
    told: crate::router::Told,
    out: mpsc::Sender<Outgoing>,
) {
    let mut heard = Heard::new(&project, after, filter);
    let head = project.store().read(|sql| Ok(events::head(sql)?)).await;
    // It holds the Project only while it reads the log.
    drop(project);
    // A place past the head is of the log that was here before: a backup
    // landed over it while the client was away. Where the head cannot be
    // read, the log cannot either, and the loop says so.
    if head.is_ok_and(|head| head < after) {
        let _ = out.send(EngineFrame::Resync { subscription }.into()).await;
        return;
    }
    loop {
        let event = match heard.next().await {
            Ok(Some(event)) if told.is_told(&event) => event,
            Ok(Some(_)) => continue,
            Ok(None) => {
                // The closed log's buffer goes before the wait, not after.
                drop(heard);
                again.await;
                break;
            }
            Err(error) => {
                tracing::error!(%error, "a subscription could not read the log");
                break;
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
    let _ = out.send(EngineFrame::Resync { subscription }.into()).await;
}
