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
use crate::sending::{Message, Target, send};
use crate::sent::{self, SentState, SentWent};
use crate::{Sent, Waiting, elsewhere, notices, starters, store, waits, writer};
use banda_kernel::{AgentId, Call, Error, Fence, Participant, PersonId, ProjectId, Refusal, Tx};
use schemars::JsonSchema;
use serde::Deserialize;
use ts_rs::TS;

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
    /// Whom that Agent works for as it writes, whose the turn it opens is
    /// (`starters::whose_turn`).
    pub person: Option<PersonId>,
}

impl By {
    /// From `agent`'s own Task, of this Project.
    pub fn of(tx: &Tx<'_>, agent: AgentId, opener: Opener) -> Result<By, Error> {
        let own = own_thread(store::thread_of(tx.sql(), agent)?)?;
        let person = starters::works_now(tx.sql(), own)?;
        Ok(By::here(opener, own, person))
    }

    /// From `thread`, a Task of this Project, for `person`.
    pub fn here(opener: Opener, thread: ThreadId, person: Option<PersonId>) -> By {
        By {
            opener,
            thread,
            chain: Vec::new(),
            elsewhere: None,
            person,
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
                let latest: Vec<_> = latest.into_iter().map(|turn| turn.opener).collect();
                to_thread::may_tell(from, to, title, &latest)?;
            }
            _ => {}
        }
        Ok(())
    }
}

/// The Project `project` names when it is another than `call`'s.
pub(crate) fn other(call: &Call, project: Option<ProjectId>) -> Option<ProjectId> {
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
        let how = (opener, false);
        return elsewhere::write_to(call, agent, to, message, how, named, None).await;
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
            Default::default(),
            Some(by),
            &fence,
        )
    })
    .await
}

/// The Arc of the call's Task, `agent`'s, starts a Task in `project`,
/// another Project of this machine or another, on `harness` there, with
/// `message` as its first (#4670; Roma, 2026-12-21: «Только Arc»). The
/// Task's ID is made here, so its entry shows in the Arc's Task as the
/// message goes. Nothing waits in the outbox: a machine away, or a Banda
/// there from before, starts no Task, and the Arc is told so at once.
pub async fn start_in(
    call: &Call,
    agent: AgentId,
    (project, harness): (ProjectId, String),
    message: Message,
    named: Option<String>,
) -> Result<Sent, Refusal> {
    elsewhere::reaches(call, project, ONLY_AN_ARC_STARTS).await?;
    let to = (project, ThreadId::new());
    let start = Some(elsewhere::StartIn { harness });
    elsewhere::write_to(
        call,
        agent,
        to,
        message,
        (Opener::Asked, false),
        named,
        start,
    )
    .await
}

/// The refusal for an Agent that starts a Task in another Project and is
/// no Arc.
const ONLY_AN_ARC_STARTS: &str = "Only an Arc starts a Task in another Project, of those it hears \
                                  (ADR 0207). Ask a Task there with `send`, by its `task` as \
                                  `tasks` lists it.";

// What an Agent tells a Task, with no reply asked. No doc: each Agent would
// pay for it.
#[derive(Deserialize, TS, JsonSchema)]
#[ts(export_to = "agents/")]
pub struct Tell {
    /// The Task to tell, as `tasks` lists it.
    #[serde(rename = "task", alias = "thread")]
    #[ts(rename = "thread")]
    thread: ThreadId,
    /// That Task's Project, as `tasks` names it.
    #[serde(default)]
    #[ts(optional = nullable)]
    project: Option<ProjectId>,
    /// What you tell it.
    text: String,
    /// One short line, and no turn: "noted".
    #[serde(default)]
    #[ts(optional, as = "Option<bool>")]
    quiet: bool,
}

/// `agent` tells a Task something, of the machine `named`: in a turn of
/// its own there ([`write`]), or quietly ([`note`]).
pub async fn tell(
    call: &Call,
    agent: AgentId,
    tell: Tell,
    named: Option<String>,
) -> Result<Sent, Refusal> {
    let Tell {
        thread,
        project,
        text,
        quiet,
    } = tell;
    let to = (project, thread);
    if quiet {
        return note(call, agent, to, text, named).await;
    }
    crate::rules::message::may_send(&text, &[])?;
    let images = Vec::new();
    write(
        call,
        agent,
        to,
        Message { text, images },
        Opener::Tell,
        named,
    )
    .await
}

/// How long what a quiet tell says may be, as much as a Question shows
/// of one held for the Person's yes, and how much of its sender's title
/// and of its Project's name go before it, in characters: with the 72
/// of the line's own words and the sender's ID, one notice.
const QUIET: usize = 299;
const FROM: usize = 80;
const PROJECT: usize = 40;
const _: () = assert!(72 + FROM + PROJECT + QUIET <= notices::NOTICE);

/// What a quiet tell says, when it is one line of [`QUIET`] characters
/// with no break of any kind in it: it goes into a list of lines.
fn quiet_line(text: &str) -> Result<&str, Refusal> {
    let text = a_line(text, QUIET, "quiet tell")?;
    let breaks = |c: char| c.is_control() || matches!(c, '\u{2028}' | '\u{2029}');
    if text.chars().any(breaks) {
        return Err(Refusal::invalid("A quiet tell is one line of text."));
    }
    Ok(text)
}

/// `agent` tells the Task `thread`, of `project` or of its own Project,
/// one line that opens no turn there ([`noted`]), from its own Task, of
/// the machine `named`. Its own Task shows it as it does a tell.
async fn note(
    call: &Call,
    agent: AgentId,
    (project, thread): (Option<ProjectId>, ThreadId),
    text: String,
    named: Option<String>,
) -> Result<Sent, Refusal> {
    if let Some(project) = other(call, project) {
        let text = quiet_line(&text)?.to_owned();
        let (to, images) = ((project, thread), Vec::new());
        let message = Message { text, images };
        let how = (Opener::Tell, true);
        return elsewhere::write_to(call, agent, to, message, how, named, None).await;
    }
    let author = call.participant();
    call.command(move |tx| {
        let own = own_thread(store::thread_of(tx.sql(), agent)?)?;
        let from = store::title(tx.sql(), own)?.unwrap_or_default();
        let told = noted(tx, author, (own, &from, None), thread, &text)?;
        let to = sent::SentTo::of(thread, store::title(tx.sql(), thread)?.unwrap_or_default());
        let (entry, went) = (ItemId::new(), sent::SentState::Delivered);
        sent::write(tx, (own, agent), entry, to, (text, true), went)?;
        Ok(told)
    })
    .await
}

/// Posts in the Task `to` the one line `text` ([`quiet_line`]) that the
/// Agent `author` of the Task `from` tells it quietly, named by its
/// title, its ID and, of another Project, that Project's name: shown
/// there at once, read by its Agent before the next message it gets
/// ([`notices::post`]), and no turn. So nothing of it counts toward the
/// turns in a row, and a Task at that bound takes it; its own bound is
/// [`to_thread::may_note`]'s. No Task is refused.
pub(crate) fn noted(
    tx: &mut Tx<'_>,
    author: Participant,
    (from, title, project): (ThreadId, &str, Option<&str>),
    to: ThreadId,
    text: &str,
) -> Result<Sent, Error> {
    let text = quiet_line(text)?;
    let Some(of) = store::title(tx.sql(), to)? else {
        return Err(Refusal::not_found("There is no such Task.").into());
    };
    to_thread::may_note(from, to, &of, store::untaken_notices(tx.sql(), to)?)?;
    notices::post(tx, author, to, &tells((from, title, project), text))?;
    Ok(posted(to))
}

/// Posts in `thread` the answer `text` of `answerer`, a Task `elsewhere` or
/// of this Project, which it asked for one of several, and for whom is not
/// known ([`sent::Whose::Unsure`]). It opens no turn: its Agent reads it whole
/// before the next message, as no word of whoever writes that
/// ([`notices::before`]); the Person reads its start, as of a quiet tell. As
/// with a turn, the Task leaves Archive and moves in the lists, so it is seen
/// to have come. One limit: the history another Harness is handed has no such line.
pub(crate) fn answer_noted(
    tx: &mut Tx<'_>,
    author: Participant,
    (answerer, elsewhere): (&elsewhere::Asker, bool),
    thread: ThreadId,
    text: &str,
) -> Result<Sent, Error> {
    let (from, title) = (answerer.place.thread, answerer.title.as_str());
    let of = elsewhere.then_some((answerer.project_name.as_str(), answerer.place.project));
    let line = tells(
        (from, title, of.map(|(name, _)| name)),
        &start(&one_line(text), QUIET),
    );
    let reads = to_thread::from_agent(to_thread::Wrote::Answers, from, title, of, text);
    starters::wrote::heard(tx.sql(), thread, author)?;
    writer::touched_by_line(tx, author, thread)?;
    notices::put(tx, author, thread, &line, Some(reads), None)?;
    Ok(posted(thread))
}

/// The line that says what the Task `from`, titled so and of `project` where
/// that is another, tells: `text`.
fn tells((from, title, project): (ThreadId, &str, Option<&str>), text: &str) -> String {
    let title = start(&one_line(title), FROM);
    let project =
        project.map(|name| format!(" of Project \"{}\"", start(&one_line(name), PROJECT)));
    let project = project.unwrap_or_default();
    format!("Task \"{title}\" ({from}){project} tells you: {text}")
}

/// What was posted in `thread` opened no turn.
fn posted(thread: ThreadId) -> Sent {
    Sent {
        thread,
        turn: None,
        item: None,
        held: false,
        paused: None,
    }
}

/// `agent` waits for a turn of the Task `thread`, of `project` or of its
/// own Project, to end (ADR 0166, decision 5), to do what `to` says then.
pub async fn wait(
    call: &Call,
    agent: AgentId,
    (project, thread, to): (Option<ProjectId>, ThreadId, Option<String>),
) -> Result<Waiting, Refusal> {
    if let Some(project) = other(call, project) {
        let on = elsewhere::Place { project, thread };
        return waits::watch(call, agent, on, to).await;
    }
    let author = call.participant();
    call.command(move |tx| {
        let own = own_thread(store::thread_of(tx.sql(), agent)?)?;
        let goes_on = waits::on_task(tx, author, own, thread, to.as_deref())?;
        Ok(Waiting {
            goes_on,
            at: None,
            waits: None,
            answer: None,
        })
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
    sent::went_here(tx, turn, SentWent::to(SentState::Answered))?;
    // Theirs who asked, whoever's turn ran there since.
    let person = starters::whose_turn(tx.sql(), turn)?;
    let entry = (asking, sent::sent_of(tx.sql(), turn.id)?);
    // One who was removed since has no turn for it (#5369), a member again too.
    if starters::asked_before(tx.sql(), entry, person)? {
        return Ok(());
    }
    answer_here(
        tx,
        Participant::Agent(turn.agent),
        (turn.thread, person),
        asking,
        text,
    )
    .map(drop)
}

/// Writes `text`, what `author` answers in the Task `answers`, to the Task
/// `asking`, which asked it for `person`, both of this Project.
pub(crate) fn answer_here(
    tx: &mut Tx<'_>,
    author: Participant,
    (answers, person): (ThreadId, Option<PersonId>),
    asking: ThreadId,
    text: String,
) -> Result<Sent, Error> {
    let message = Message {
        text,
        images: Vec::new(),
    };
    // It writes to a Thread that is there, so no new Thread's mode
    // follows the fence.
    send(
        tx,
        author,
        Target::Thread(asking),
        message,
        Default::default(),
        Some(By::here(Opener::Answered, answers, person)),
        &Fence::not_built(),
    )
}
