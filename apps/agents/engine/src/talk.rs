//! How Agents talk (ADR 0019; ADR 0166): the door for an Agent that
//! tells another Task or asks one of another Project, waits for one, and
//! for the answer that goes back by itself. Whether that Task is of this
//! Project or of another is a branch in here, so who calls says only what
//! is wanted. An ask in its own Project is `agents.send` itself, which
//! starts Tasks and takes a Person's message too: it says who writes by
//! `By`. The road between Projects is `elsewhere.rs`, what a wait keeps
//! is `waits.rs`, and what may be written is `rules/to_thread.rs`.

use crate::model::{FromTask, Opener, ThreadId, TurnState};
use crate::rules::to_thread;
use crate::{Message, Sent, Target, Waiting, elsewhere, send, store, waits};
use banda_kernel::{AgentId, Call, Error, Fence, Participant, ProjectId, Refusal, Tx};

/// How another Task's Agent writes a message: as what, from which Task,
/// and whose that Task is when it is another Project's, which the
/// message then says (`Body::Message::from`).
pub struct By {
    pub opener: Opener,
    pub thread: ThreadId,
    pub elsewhere: Option<Box<FromTask>>,
}

impl By {
    /// From `agent`'s own Task, of this Project.
    pub fn of(tx: &Tx<'_>, agent: AgentId, opener: Opener) -> Result<By, Error> {
        let own = to_thread::own_thread(store::thread_of(tx.sql(), agent)?)?;
        Ok(By::here(opener, own))
    }

    /// From `thread`, a Task of this Project.
    pub fn here(opener: Opener, thread: ThreadId) -> By {
        By {
            opener,
            thread,
            elsewhere: None,
        }
    }

    /// Whether it may write to the Task `to`, titled `title`: an ask by
    /// ADR 0019's decision 4 ([`to_thread::may_write`]), a tell by ADR
    /// 0166's decision 7 ([`to_thread::may_tell`]). An answer goes back
    /// whatever its Task does.
    pub fn may_write(&self, tx: &Tx<'_>, to: ThreadId, title: &str) -> Result<(), Error> {
        let from = self.thread;
        match self.opener {
            Opener::Asked => {
                let asks = store::asks(tx.sql(), to)?;
                let waiting = elsewhere::waiting(tx.sql(), from)?;
                to_thread::may_write(from, to, title, asks, &waiting)?;
            }
            Opener::Tell => {
                let latest = store::latest_openers(tx.sql(), to, to_thread::IN_A_ROW)?;
                let latest: Vec<_> = latest.into_iter().map(|(opener, _)| opener).collect();
                to_thread::may_tell(from, to, title, &latest)?;
            }
            _ => {}
        }
        Ok(())
    }
}

/// The Project `project` names when it is another than `call`'s.
fn other(call: &Call, project: Option<ProjectId>) -> Option<ProjectId> {
    project.filter(|project| *project != call.project().id())
}

/// `agent` asks or tells (`opener`) the Task `thread`, of `project` or of
/// its own Project: in words alone, from its own Task.
pub async fn write(
    call: &Call,
    agent: AgentId,
    (project, thread): (Option<ProjectId>, ThreadId),
    message: Message,
    opener: Opener,
) -> Result<Sent, Refusal> {
    if let Some(project) = other(call, project) {
        return elsewhere::write_to(call, agent, (project, thread), message, opener).await;
    }
    let author = call.participant();
    let fence = call.project().environment().fence();
    call.command(move |tx| {
        let by = By::of(tx, agent, opener)?;
        send(
            tx,
            author,
            Target::Thread(thread),
            message,
            None,
            false,
            Some(by),
            &fence,
        )
    })
    .await
}

/// `agent` waits for a turn of the Task `thread`, of `project` or of its
/// own Project, to end (ADR 0166, decision 5).
pub async fn wait(
    call: &Call,
    agent: AgentId,
    (project, thread): (Option<ProjectId>, ThreadId),
) -> Result<Waiting, Refusal> {
    if let Some(project) = other(call, project) {
        return elsewhere::watch(call, agent, project, thread).await;
    }
    let author = call.participant();
    call.command(move |tx| {
        let own = to_thread::own_thread(store::thread_of(tx.sql(), agent)?)?;
        let goes_on = waits::on_task(tx, author, own, thread)?;
        Ok(Waiting { goes_on })
    })
    .await
}

/// `turn`, which another Task's Agent asked for, ended in `state`: its
/// answer goes back by itself, as a message from this Task's Agent that
/// waits its turn there (ADR 0019), unless that Task is gone; to a Task
/// of another Project, from the outbox (ADR 0166). A turn no Agent asked
/// for answers no one.
pub fn answer_back(
    tx: &mut Tx<'_>,
    turn: &store::Turn,
    state: TurnState,
    reason: Option<&str>,
) -> Result<(), Error> {
    let Some(asking) = turn.answers() else {
        return Ok(());
    };
    let reply = store::last_reply(tx.sql(), turn.thread, turn.id, turn.agent)?;
    let text = to_thread::answer_of(state, reason, reply);
    if elsewhere::answer(tx, turn, &text)? || store::thread(tx.sql(), asking)?.is_none() {
        return Ok(());
    }
    let message = Message {
        text,
        images: Vec::new(),
    };
    // It writes to a Thread that is there, so no new Thread's mode
    // follows the fence.
    send(
        tx,
        Participant::Agent(turn.agent),
        Target::Thread(asking),
        message,
        None,
        false,
        Some(By::here(Opener::Answered, turn.thread)),
        &Fence::not_built(),
    )?;
    Ok(())
}
