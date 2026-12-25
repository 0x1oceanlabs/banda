//! What a session hears until it ends: a module's stream, and a Project's
//! log.

use super::{EngineFrame, Outgoing, result};
use crate::access::{Held, Stands};
use crate::cursors::{Heard, Step};
use crate::events::{self, EventFilter};
use crate::gates::Gate;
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
    let road = Road::new(&out, &held);
    while_held(id, held, out, hear(id, pieces, road))
}

/// The road of what one stream or subscription hears to its session's
/// socket, past the gate of an Agent's ([`crate::gates`]).
pub(super) struct Road {
    out: mpsc::Sender<Outgoing>,
    gate: Option<Arc<Gate>>,
}

impl Road {
    pub(super) fn new(out: &mpsc::Sender<Outgoing>, held: &Held) -> Road {
        Road {
            out: out.clone(),
            gate: held.gate(),
        }
    }

    /// Queues `frame`, which goes at once where nothing stands before it,
    /// as an Agent's does not. Whether the session goes on.
    async fn queue(&self, frame: EngineFrame) -> bool {
        match self.gate {
            Some(_) => self.write(frame).await,
            None => self.out.send(frame.into()).await.is_ok(),
        }
    }

    /// Queues what tells the follower of a log to read anew. It says nothing
    /// of the log, so no gate stands before it.
    async fn resync(&self, subscription: u64) {
        let _ = (self.out.send(EngineFrame::Resync { subscription }.into())).await;
    }

    /// Queues `frame`, and waits until it is written: whether it was. One
    /// its gate held back goes once that opens, and waits for ever where it
    /// is over: what holds the gate ends it then ([`while_held`]). One of a
    /// log that closed meanwhile is let go: its follower says `resync`.
    async fn write(&self, mut frame: EngineFrame) -> bool {
        loop {
            if let Some(gate) = &self.gate
                && !gate.opens().await
            {
                return true;
            }
            let (written, sent) = oneshot::channel();
            let next = Outgoing {
                frame,
                written: Some(written),
                gate: self.gate.clone(),
            };
            if self.out.send(next).await.is_err() {
                return false;
            }
            match sent.await {
                Ok(None) => return true,
                Ok(Some(back)) => frame = back,
                Err(_) => return false,
            }
        }
    }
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
async fn hear(stream: u64, mut pieces: Stream, road: Road) {
    while let Some(data) = pieces.recv().await {
        if !road.write(EngineFrame::Piece { stream, data }).await {
            return;
        }
    }
    road.queue(EngineFrame::Ended { stream }).await;
}

/// How far behind a follower of a view is told `resync`, in the events it
/// would hear: reading a view again takes about what replaying a few
/// thousand does, and a night away is tens of thousands (#4826).
const FAR: i64 = 5_000;

/// Replays the stored events after `after`, then forwards live ones, with no
/// gap and no repeat (see `cursors::Heard`). A follower of a `view` with
/// more than [`FAR`] to hear is told `resync` instead, and reads the view
/// again: it follows on from where that view stands, so it is not told
/// twice. A log
/// that closed says nothing while its Project is gone, as the Projects'
/// list says that; `again` ends once it is open anew, with another log, and
/// the view is read again. An event `told` does not give its caller is
/// passed over, and not said later, when their role is another: what they
/// read then, they read anew. One that asked `passed` is told how far it
/// passed the log as `Heard` says it, the same whatever `told` holds back.
#[expect(
    clippy::too_many_arguments,
    reason = "one subscription's frame and what the session holds for it"
)]
pub(super) async fn follow(
    project: Arc<crate::Project>,
    again: impl Future<Output = ()>,
    subscription: u64,
    after: i64,
    view: bool,
    passed: bool,
    filter: EventFilter,
    told: crate::router::Told,
    road: Road,
) {
    let viewed = view.then(|| (project.store().renamed(), filter.clone()));
    let mut heard = Heard::new(&project, after, filter).passing(passed);
    let anew = project.store().read(move |sql| {
        let head = events::head(sql)?;
        // A place past the head is of the log that was here before: a
        // backup landed over it while the client was away. A view counts
        // what its filter would hear only where the log is that far on.
        let far = match viewed {
            Some((renamed, filter)) if head.saturating_sub(after) > FAR => {
                events::beyond(sql, after, &filter, FAR, &renamed)?
            }
            _ => false,
        };
        Ok(head < after || far)
    });
    let anew = anew.await;
    // It holds the Project only while it reads the log.
    drop(project);
    // Where the log cannot be read, the loop says so.
    if matches!(anew, Ok(true)) {
        road.resync(subscription).await;
        return;
    }
    loop {
        let frame = match heard.step().await {
            Ok(Some(Step::Event(event))) => match told.is_told(&event).await {
                Ok(true) => EngineFrame::Event {
                    subscription,
                    event,
                },
                Ok(false) => continue,
                // Not known whether it is theirs: they read anew.
                Err(_) => break,
            },
            Ok(Some(Step::Passed(at))) => EngineFrame::Passed { subscription, at },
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
        if !road.queue(frame).await {
            return;
        }
    }
    road.resync(subscription).await;
}

/// What ends once `project`, whose log closed, is open again: as a backup of
/// it landed over it, under its own id.
pub(super) fn open_again(
    kernel: &crate::Kernel,
    project: crate::ProjectId,
) -> impl Future<Output = ()> + use<> {
    // Weak, so a follower its session left behind keeps no Projects.
    let (projects, mut opened) = (Arc::downgrade(&kernel.projects), kernel.opened.subscribe());
    async move {
        while let Some(projects) = projects.upgrade()
            && crate::kernel::open_in(&projects, project).await.is_err()
        {
            drop(projects);
            if opened.changed().await.is_err() {
                return;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gates::{Gates, tests as gates};

    /// As the log it follows closes, a frame that waits for the gate of an
    /// Agent's subscription is let go, and the word to read anew goes.
    #[tokio::test]
    async fn what_follows_a_log_that_closed_says_so_past_its_gate() {
        let (store, task) = (Gates::default(), uuid::Uuid::now_v7());
        let opened = gates::opened(&store, task, true);
        let (out, mut frames) = mpsc::channel(4);
        let road = Road {
            out,
            gate: Some(opened.gate().clone()),
        };
        drop(store);
        let passed = EngineFrame::Passed {
            subscription: 1,
            at: 7,
        };
        assert!(road.queue(passed).await, "its follower goes on");
        road.resync(1).await;
        let said = frames.recv().await.unwrap();
        assert!(matches!(
            said.frame,
            EngineFrame::Resync { subscription: 1 }
        ));
        assert!(frames.try_recv().is_err());
    }
}
