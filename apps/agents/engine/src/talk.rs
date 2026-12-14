//! How Agents talk (ADR 0019; ADR 0166): the door for an Agent that
//! asks or tells another Task, waits for one, and for the answer that
//! goes back by itself. Whether that Task is of this Project or of
//! another is a branch in here, so who calls says only what is wanted.
//! `agents.send`, which starts Tasks and takes a Person's message too,
//! says who writes by [`By`], and `By` says whether it may. The road
//! between Projects is `elsewhere.rs`, what a wait keeps is `waits.rs`,
//! and the rules are `rules/to_thread.rs`: only this file puts them
//! together, which the engine's architecture test holds.

use crate::model::{FromTask, ItemId, Opener, ThreadId, TurnState};
use crate::rules::message::own_thread;
use crate::rules::title::{a_line, one_line, start};
use crate::rules::to_thread;
use crate::{Message, Sent, Target, Waiting, elsewhere, notices, send, sent, store, waits};
use banda_kernel::{AgentId, Call, Error, Fence, Participant, ProjectId, Refusal, Tx};

/// How another Task's Agent writes a message: as what, from which Task,
/// and whose that Task is when it is another Project's, which the
/// message then says (`Body::Message::from`). `chain`: the Tasks that
/// wait for the answer of a Task of another Project, as its Project knows
/// them; none for a Task of this one, whose chain is read here.
pub struct By {
    pub opener: Opener,
    pub thread: ThreadId,
    pub chain: Vec<ThreadId>,
    pub elsewhere: Option<Box<FromTask>>,
}

impl By {
    /// From `agent`'s own Task, of this Project.
    pub fn of(tx: &Tx<'_>, agent: AgentId, opener: Opener) -> Result<By, Error> {
        let own = own_thread(store::thread_of(tx.sql(), agent)?)?;
        Ok(By::here(opener, own))
    }

    /// From `thread`, a Task of this Project.
    pub fn here(opener: Opener, thread: ThreadId) -> By {
        By {
            opener,
            thread,
            chain: Vec::new(),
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
                let asks = crate::own_asks::asks_otherwise(tx.sql(), to)?;
                // Another Project's Task brought its chain: this
                // Project's tables know nothing of who waits for it.
                let read;
                let waiting: &[ThreadId] = match self.elsewhere {
                    Some(_) => &self.chain,
                    None => {
                        read = elsewhere::waiting(tx.sql(), from)?;
                        &read
                    }
                };
                to_thread::may_write(from, to, title, asks, waiting)?;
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
/// its own Project: in words alone, from its own Task, of the machine
/// `named`.
pub async fn write(
    call: &Call,
    agent: AgentId,
    (project, thread): (Option<ProjectId>, ThreadId),
    message: Message,
    opener: Opener,
    named: Option<String>,
) -> Result<Sent, Refusal> {
    if let Some(project) = other(call, project) {
        let to = (project, thread);
        return elsewhere::write_to(call, agent, to, message, (opener, false), named).await;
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

/// How long what a quiet tell says may be, and how much of its sender's
/// title goes before it, in characters: together one notice
/// ([`notices::NOTICE`]).
pub const QUIET: usize = 300;
const FROM: usize = 120;

/// `agent` tells the Task `thread`, of `project` or of its own Project,
/// one line that opens no turn there ([`noted`]), from its own Task, of
/// the machine `named`. Its own Task shows it as it does a tell.
pub async fn note(
    call: &Call,
    agent: AgentId,
    (project, thread): (Option<ProjectId>, ThreadId),
    text: String,
    named: Option<String>,
) -> Result<Sent, Refusal> {
    let text = a_line(&text, QUIET, "quiet tell")?.to_owned();
    if let Some(project) = other(call, project) {
        let (to, images) = ((project, thread), Vec::new());
        let message = Message { text, images };
        return elsewhere::write_to(call, agent, to, message, (Opener::Tell, true), named).await;
    }
    let author = call.participant();
    call.command(move |tx| {
        let own = own_thread(store::thread_of(tx.sql(), agent)?)?;
        let from = store::title(tx.sql(), own)?.unwrap_or_default();
        let told = noted(tx, author, (own, &from), thread, &text)?;
        let to = sent::SentTo::of(thread, store::title(tx.sql(), thread)?.unwrap_or_default());
        let (entry, went) = (ItemId::new(), sent::SentState::Delivered);
        sent::write(tx, (own, agent), entry, to, (text, true), went)?;
        Ok(told)
    })
    .await
}

/// Posts in the Task `to` the one line `text` that the Agent `author` of
/// the Task `from`, by its ID and title, tells it quietly: shown there at
/// once, read by its Agent before the next message it gets
/// ([`notices::post`]), and no turn. So nothing of it counts toward
/// [`to_thread::IN_A_ROW`], and a Task at that bound takes it. One's own
/// Task and no Task are refused.
pub(crate) fn noted(
    tx: &mut Tx<'_>,
    author: Participant,
    (from, title): (ThreadId, &str),
    to: ThreadId,
    text: &str,
) -> Result<Sent, Error> {
    let Some(of) = store::title(tx.sql(), to)? else {
        return Err(Refusal::not_found("There is no such Task.").into());
    };
    to_thread::may_tell(from, to, &of, &[])?;
    let title = start(&one_line(title), FROM);
    notices::post(
        tx,
        author,
        to,
        &format!("Task \"{title}\" tells you: {text}"),
    )?;
    Ok(Sent {
        thread: to,
        turn: None,
        item: None,
        held: false,
        paused: None,
    })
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
        let own = own_thread(store::thread_of(tx.sql(), agent)?)?;
        let goes_on = waits::on_task(tx, author, own, thread)?;
        Ok(Waiting { goes_on, at: None })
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
    sent::answered_here(tx, turn)?;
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
