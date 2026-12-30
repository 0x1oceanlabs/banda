//! What a Person may do in a Thread, said once (ADR 0170): with each of
//! its turns, and what a message they send now does. A Thread as read
//! carries [`answer`], and [`heard`] says it again by `thread.can`
//! whenever a fact changed it, so no window works it out.
//!
//! The fact says what is the queue's: stop, try again, change, take back
//! and send now. Whether a turn forks or is gone back to (ADR 0027) turns
//! for every turn of a Thread at once, as its work starts and ends, so a
//! fact of it would grow with the Thread: a window works those two out
//! from what it has, and the checkpoints hold it to this.
//!
//! Its commands are here too (ADR 0170, decision 5): a message goes into
//! the turn that runs or waits for a turn of its own ([`post`]), a waiting
//! one is changed, taken back or sent now, and one its turn could not take
//! goes back to wait ([`requeue`]). Each asks the one rule whether a
//! message sent now joins the turn that runs ([`joins`]). A turn is
//! stopped ([`stop`]) or tried again ([`retry`]) here too.

use crate::effects::{Message, STEER, SteerEffect};
use crate::model::{
    Body, Can, Fact, ImageId, Item, ItemId, Now, Opener, SideDraft, ThreadId, TurnCan, TurnId,
    TurnView,
};
use crate::rules::Event;
use crate::{Error, Sent, clearing, emit, rules, search, sent, store, talk, waits, writer};
use banda_kernel::{AgentId, ModuleProject, Participant, Refusal, Tx, Working};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// What a Person may do in a Thread now.
pub struct Answer {
    /// Its turns, each with what may be done with it.
    pub turns: Vec<TurnView>,
    /// What a message sent now does.
    pub now: Now,
}

/// What a Person may do in `thread` now, in one read.
pub fn answer(sql: &Connection, thread: ThreadId) -> Result<Answer, Error> {
    let mut turns = store::turns(sql, thread)?;
    let openers = store::openers(sql, thread)?;
    let holds = crate::writer::holds(sql, thread)?;
    // Closed, or a side chat of a Task that is, it takes nothing new: its
    // turns are not run again, reached nor cut back.
    let shut = crate::marks::shut(sql, thread)?;
    let lanes = store::lanes_at_work(sql, thread)?;
    let now = match store::running(sql, thread)? {
        Some(running) => {
            // Only the Agent's own turn waits for its answer.
            let asks =
                running.opener.by_itself() && !store::open_questions(sql, running.id)?.is_empty();
            let known = rules::known(
                &turns,
                &openers,
                holds,
                lanes,
                running.id,
                running.opener,
                running.stopping,
            );
            rules::now(Some(&known), asks)
        }
        None => rules::now(None, false),
    };
    let now = match now {
        // It waits behind one that clears the conversation ([`joined`]).
        Now::Joins if clearing::waits(sql, thread, queued(&turns))? => Now::Stopping,
        now => restarts(sql, now)?,
    };
    rules::can(&mut turns, &openers, (holds, shut), lanes, now);
    Ok(Answer { turns, now })
}

/// What was last said of a Thread, as its row keeps it: of its turns,
/// those a Person may do something with.
#[derive(Default, PartialEq, Serialize, Deserialize)]
struct Said {
    now: Option<Now>,
    /// Those its session does not hold.
    #[serde(default)]
    forgotten: Vec<TurnId>,
    turns: HashMap<TurnId, Can>,
}

/// What the fact says of a turn: all but fork and rewind.
fn queues(can: Can) -> Can {
    Can {
        fork: false,
        rewind: false,
        ..can
    }
}

/// Says what a Person may do in `thread` if `fact`, which `author` just
/// wrote, changed it: every fact of the module passes here. It names the
/// turns it changed for, and says nothing when nothing changed.
pub fn heard(
    tx: &mut Tx<'_>,
    author: Participant,
    thread: ThreadId,
    fact: &Fact,
) -> Result<(), Error> {
    if !moves(fact) {
        return Ok(());
    }
    say(tx, author, thread)
}

/// Says again what a Person may do in `thread` and in each of its side
/// chats, as it was closed for everyone or reopened (#3425): its side
/// chats take nothing while it is closed (`marks::shut`). Only a Close or a
/// Reopen asks it: an ordinary Archive leaves it to the message that
/// brings the Task back (#5150).
pub fn say_with_sides(tx: &mut Tx<'_>, author: Participant, thread: ThreadId) -> Result<(), Error> {
    say(tx, author, thread)?;
    for side in store::sides::beside(tx.sql(), thread)? {
        say(tx, author, side)?;
    }
    Ok(())
}

/// Says what a Person may do in `thread`, as [`heard`] does, when it
/// changed since it was last said: also as the engine starts or stops
/// draining before a restart ([`follow_drains`]).
pub fn say(tx: &mut Tx<'_>, author: Participant, thread: ThreadId) -> Result<(), Error> {
    // None of a Thread that is gone.
    let Some(before) = said(tx.sql(), thread)? else {
        return Ok(());
    };
    let Answer { turns, now } = answer(tx.sql(), thread)?;
    let gone = turns.iter().filter(|turn| turn.forgotten);
    let forgotten: Vec<TurnId> = gone.map(|turn| turn.id).collect();
    let nothing = Can::default();
    let changed: Vec<TurnCan> = turns
        .iter()
        .filter(|turn| *before.turns.get(&turn.id).unwrap_or(&nothing) != queues(turn.can))
        .map(|turn| TurnCan {
            turn: turn.id,
            can: turn.can,
        })
        .collect();
    let forgot = before.forgotten != forgotten;
    if changed.is_empty() && before.now == Some(now) && !forgot {
        return Ok(());
    }
    let said = Said {
        now: Some(now),
        forgotten: forgotten.clone(),
        turns: (turns.iter())
            .map(|turn| (turn.id, queues(turn.can)))
            .filter(|(_, can)| *can != nothing)
            .collect(),
    };
    tx.sql().execute(
        "UPDATE agents_threads SET said = ?2 WHERE id = ?1",
        params![thread, store::json(&said)?],
    )?;
    let can = Fact::ThreadCan {
        thread,
        now,
        turns: changed,
        forgotten: if forgot { forgotten } else { Vec::new() },
    };
    crate::write_fact(tx, author, Some(thread), &can).map(drop)
}

/// What was last said of `thread`: nothing yet, for one none was said of
/// or said in a shape this engine does not read; `None` for no such Thread.
fn said(sql: &Connection, thread: ThreadId) -> Result<Option<Said>, Error> {
    let kept: Option<Option<String>> = sql
        .query_row(
            "SELECT said FROM agents_threads WHERE id = ?1",
            params![thread],
            |row| row.get(0),
        )
        .optional()?;
    Ok(kept.map(|text| {
        text.and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default()
    }))
}

/// Whether `fact` may change what a Person may do: one of a turn, the
/// hold or a Question, or one that makes or takes away turns. What an Agent says as it works changes none of it.
fn moves(fact: &Fact) -> bool {
    matches!(
        fact,
        Fact::MessagePosted { .. }
            // One that waits may clear the conversation now, or no more.
            | Fact::MessageEdited { .. }
            | Fact::MessageSteered { .. }
            | Fact::NoticePosted { .. }
            | Fact::TurnQueued { .. }
            | Fact::TurnStarted { .. }
            | Fact::TurnEnded { .. }
            | Fact::ThreadHeld { .. }
            | Fact::ThreadRewound { .. }
            | Fact::QuestionAsked { .. }
            | Fact::QuestionAnswered { .. }
            | Fact::QuestionClosed { .. }
    )
}

/// What a message sent now does, `now` as the turns say it: while the
/// engine drains before a restart no turn starts (ADR 0086, decision 6),
/// so one that would start a turn waits for the restart.
fn restarts(sql: &Connection, now: Now) -> Result<Now, Error> {
    let starts = matches!(now, Now::Starts | Now::TakesOver);
    Ok(match starts && drains(sql)? {
        true => Now::Restarts,
        false => now,
    })
}

/// Whether the engine drained when the Project last heard.
fn drains(sql: &Connection) -> Result<bool, Error> {
    let drains = sql.query_row("SELECT EXISTS (SELECT 1 FROM agents_drains)", [], |row| {
        row.get(0)
    })?;
    Ok(drains)
}

/// Keeps the Project's row of the engine's drain, which is the engine's
/// and in memory, in step with it from as the Project opens until it is
/// let go, so what is said in a write reads it ([`restarts`]); and says
/// again each Task a drain changes ([`drained`]).
pub fn follow_drains(project: &ModuleProject, working: &Working) {
    let (project, mut drains) = (project.downgrade(), working.drains());
    // As it opens, the Project's own write says the drain as it is then.
    let mut was = *drains.borrow_and_update() > 0;
    tokio::spawn(async move {
        // The engine's `Working` keeps the sender: it never closes.
        while drains.changed().await.is_ok() {
            let draining = *drains.borrow_and_update() > 0;
            if draining == was {
                continue;
            }
            let Some(project) = project.upgrade() else {
                return;
            };
            match project.write(move |tx| drained(tx, draining)).await {
                Ok(()) => was = draining,
                Err(error) => tracing::warn!(%error, "the queue could not say the restart"),
            }
        }
    });
}

/// The row as `draining` says, and said again, by its Agent, each Task
/// it changes, if it changed: one with a turn that waits or runs, or that
/// was said to wait for a restart. The others are said as they next move,
/// so a drain writes no fact for every Task of the Project. A row an
/// engine that ended left goes as the Project opens.
pub fn drained(tx: &mut Tx<'_>, draining: bool) -> Result<(), Error> {
    if drains(tx.sql())? == draining {
        return Ok(());
    }
    match draining {
        true => tx.sql().execute(
            "INSERT INTO agents_drains (since) VALUES (?1)",
            params![tx.now()],
        )?,
        false => tx.sql().execute("DELETE FROM agents_drains", [])?,
    };
    let mut threads = store::ongoing_threads(tx.sql())?;
    let restarting: Vec<(ThreadId, AgentId)> = tx
        .sql()
        .prepare(
            "SELECT id, agent FROM agents_threads WHERE json_extract(said, '$.now') = 'restarts'",
        )?
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<Result<_, _>>()?;
    for one in restarting {
        if !threads.contains(&one) {
            threads.push(one);
        }
    }
    for (thread, agent) in threads {
        say(tx, Participant::Agent(agent), thread)?;
    }
    Ok(())
}

/// The Thread's turn `message`, sent now, goes into, if it joins one: one
/// that runs, unless it is stopping, or is the Agent's own, which takes
/// a message as a turn of its own. One that clears the conversation waits
/// for the turn's end, and every one sent after it for its (#4733).
fn joined(
    sql: &Connection,
    thread: ThreadId,
    message: &Message,
) -> Result<Option<store::Turn>, Error> {
    let Some(running) = store::running(sql, thread)? else {
        return Ok(None);
    };
    let waits = || -> Result<bool, Error> {
        let turns = store::queued(sql, thread)?;
        let each = turns
            .iter()
            .map(|turn| (turn.message, turn.opener.by_person()));
        clearing::waits(sql, thread, each)
    };
    if clearing::asks(sql, thread, message)? || waits()? {
        return Ok(None);
    }
    Ok(joins(sql, &running)?.then_some(running))
}

/// Each of `turns` that waits: its message, and whether a Person opened it.
fn queued(turns: &[TurnView]) -> impl Iterator<Item = (ItemId, bool)> + '_ {
    let waiting = turns.iter().filter(|turn| turn.state.queued());
    waiting.map(|turn| (turn.message, turn.by_person))
}

/// Whether a message sent now joins `turn`, as the database has it now
/// ([`Now::Joins`]): the outbox asks it again before it hands one over.
pub fn joins(sql: &Connection, turn: &store::Turn) -> Result<bool, Error> {
    // Whether its Agent asks says only why a message cannot join, so it is
    // not read here.
    Ok(rules::now(Some(&writer::known(sql, turn)?), false) == Now::Joins)
}

/// Where a message goes in its Thread.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Goes {
    /// Into the turn that runs, where that turn takes it.
    Steers,
    /// In a turn of its own that waits behind the Thread's earlier turns.
    Waits,
    /// So, and held with the queue it waits in: the Person's words for a
    /// move, which start once the Task left where it was (#4779).
    Held,
}

/// What a message refers to, kept as it enters the queue.
#[derive(Default)]
pub(crate) struct Links {
    /// The Question whose answer is all it tells.
    pub question: Option<ItemId>,
    /// The message of this Thread it answers.
    pub replies: Option<ItemId>,
    /// The Question of its Task a side chat is discussing.
    pub discusses: Option<ItemId>,
    /// What its Person asks it to draft.
    pub draft: Option<SideDraft>,
}

/// A message in `thread`, whose Agent is `agent`, where `goes` says. `by`
/// says how another Thread's Agent wrote it, and from which Thread.
/// Only a Person's word joins the turn that runs or lets a held queue go on.
pub fn post(
    tx: &mut Tx<'_>,
    author: Participant,
    (thread, agent): (ThreadId, AgentId),
    message: Message,
    goes: Goes,
    by: Option<talk::By>,
    Links {
        question,
        replies,
        discusses,
        draft,
    }: Links,
) -> Result<Sent, Error> {
    let now = tx.now();
    let (opener, from_thread, person) = match &by {
        Some(by) => (by.opener, Some(by.thread), by.person),
        None => (Opener::Person, None, None),
    };
    let (answers, tells) = (opener == Opener::Answered, opener == Opener::Tell);
    let by_person = opener.by_person();
    let from = by.and_then(|by| by.elsewhere);
    let running = match goes == Goes::Steers && by_person {
        true => joined(tx.sql(), thread, &message)?,
        false => None,
    };
    let Message { text, images } = message;
    let item = Item {
        id: ItemId::new(),
        turn: running.as_ref().map(|running| running.id),
        author,
        at: now,
        body: Body::Message {
            text: text.clone(),
            images: images.clone(),
            answers,
            tells,
            from: from.clone(),
            question,
            replies,
            draft,
            reactions: Vec::new(),
            edited_by: Vec::new(),
            points: None,
        },
    };
    store::insert_item(tx.sql(), thread, &item, None)?;
    store::keep_said_by_file(tx.sql(), item.id, &author)?;
    if discusses.is_some() || draft.is_some() {
        let card = store::sides::discuss(tx.sql(), thread, item.id, discusses)?;
        if let Some(SideDraft::Answer { field }) = draft
            && card
                .as_ref()
                .and_then(|q| rules::message::draft_field(q, field))
                .is_none()
        {
            return Err(Refusal::invalid("Choose a field that takes a written answer.").into());
        }
    }
    store::carry_images(tx.sql(), &images, item.id)?;
    if let Some(running) = running {
        writer::touched(tx, author, thread)?;
        steer_into(tx, author, &running, item.id, Message { text, images })?;
        let sent = Sent {
            thread,
            turn: Some(running.id),
            item: Some(item.id),
            held: false,
            paused: None,
        };
        return Ok(sent);
    }
    if by_person && goes != Goes::Held {
        writer::resume(tx, author, thread)?;
    }
    let turn = store::Turn {
        from_thread,
        person,
        ..store::Turn::queued(thread, agent, item.id, opener)
    };
    sent::here(tx, author, &turn, (&text, &from))?;
    let posted = Fact::MessagePosted {
        item: item.id,
        turn: turn.id,
        text,
        images,
        answers,
        tells,
        from,
        question,
        replies,
        draft,
        by_person,
    };
    writer::make(tx, author, &turn, Event::Queue, Some(posted))?;
    Ok(Sent {
        thread,
        turn: Some(turn.id),
        item: Some(item.id),
        held: false,
        // A Person's word let it go on, above: only another's waits.
        paused: paused(tx.sql(), thread)?,
    })
}

/// What an Agent that wrote into `thread` is told when its queue is held,
/// since a stop, a Harness that ended or a restart: its message waits
/// for that Task's Person.
pub fn paused(sql: &Connection, thread: ThreadId) -> Result<Option<String>, Error> {
    const PAUSED: &str = "That Task's queue is paused: the message waits there until its Person \
                          lets it go on.";
    Ok(store::held(sql, thread)?.then(|| PAUSED.to_owned()))
}

/// The turn that waits for `turn`, as the commands that change it need it.
fn waiting(tx: &mut Tx<'_>, turn: TurnId) -> Result<store::Turn, Error> {
    let found = turn_of(tx, turn)?;
    rules::waits(found.state)?;
    Ok(found)
}

/// Changes the text of the message that waits for `turn`. Its images stay.
pub fn edit(tx: &mut Tx<'_>, author: Participant, turn: TurnId, text: String) -> Result<(), Error> {
    let found = waiting(tx, turn)?;
    let turns = store::turns(tx.sql(), found.thread)?;
    rules::may_change(rules::position(&turns, found.id).first)?;
    let item = found.message;
    let Some((thread, mut message)) = store::item(tx.sql(), item)? else {
        return Err(Refusal::not_found("There is no such message.").into());
    };
    let Body::Message {
        text: was,
        images,
        question,
        draft,
        edited_by,
        ..
    } = &mut message.body
    else {
        return Err(Refusal::invalid("Only a message can be changed.").into());
    };
    let carried: Vec<ImageId> = images.iter().map(|image| image.id).collect();
    rules::message::may_send(&text, &carried)?;
    if *was == text {
        return Ok(());
    }
    was.clone_from(&text);
    // The editor's words replace the answer or draft request.
    *question = None;
    *draft = None;
    // The editor's words are for its Agent: it counts them as a writer
    // (#3407), for good, though the message be taken back, as a standing
    // only falls.
    if author != message.author && !edited_by.contains(&author) {
        edited_by.push(author);
    }
    let edited_by = edited_by.clone();
    store::set_body(tx.sql(), item, &message.body)?;
    store::keep_said_by_file(tx.sql(), item, &author)?;
    // And the turn is the editor's now (#5369), but one of another Task's
    // Agent: that stays whose it was, as its answer is theirs.
    if found.from_thread.is_none() {
        store::set_person(tx.sql(), turn, crate::starters::behind(tx.sql(), author)?)?;
    }
    crate::starters::rewritten(tx.sql(), author, turn)?;
    let edited = Fact::MessageEdited {
        item,
        text,
        edited_by,
    };
    emit(tx, author, thread, &edited)?;
    Ok(())
}

/// Takes a waiting message back: its turn never runs, and the Thread no
/// longer shows it.
pub fn withdraw(tx: &mut Tx<'_>, author: Participant, turn: TurnId) -> Result<(), Error> {
    let found = turn_of(tx, turn)?;
    writer::apply(tx, author, &found, Event::Withdraw)??;
    // Once taken back before any turn ran it, the message shows nowhere in
    // its Thread, so it is found nowhere either (ADR 0098, decision 17).
    search::index(tx.sql(), found.message)?;
    crate::laters::left_waiting(tx, found.thread)
}

/// Sends a waiting message now: into the turn that runs, whose Harness
/// takes it as it works. With no turn that can take it, as one a Person
/// stopped, it waits its turn, and a held queue goes on.
pub fn send_now(tx: &mut Tx<'_>, author: Participant, turn: TurnId) -> Result<(), Error> {
    let found = waiting(tx, turn)?;
    // Nor does a closed Task's, until it is reopened (#3425).
    crate::marks::open(tx.sql(), found.thread)?;
    let message = Message::read(tx.sql(), found.message)?
        .ok_or_else(|| Refusal::invalid("Only a message can be sent."))?;
    crate::starters::made_anew(tx.sql(), author, &found)?;
    // One that is over ends as its turn would start: it joins none. Asked
    // before it moves, as its place in the log is what says so.
    let over = crate::starters::is_from_before(tx.sql(), &found)?;
    let running = joined(tx.sql(), found.thread, &message)?;
    let Some(running) = running.filter(|_| !over) else {
        writer::resume(tx, author, found.thread)?;
        return Ok(());
    };
    writer::apply(tx, author, &found, Event::Withdraw)??;
    store::set_item_turn(tx.sql(), found.message, Some(running.id))?;
    store::move_last(tx.sql(), found.message)?;
    steer_into(tx, author, &running, found.message, message)?;
    Ok(())
}

/// Sends a message into the turn that runs: the Thread shows it there, and
/// the outbox hands it to the Harness. The message's item is written.
fn steer_into(
    tx: &mut Tx<'_>,
    author: Participant,
    running: &store::Turn,
    item: ItemId,
    Message { text, images }: Message,
) -> Result<(), Error> {
    let steered = Fact::MessageSteered {
        item,
        turn: running.id,
        text,
        images,
        replies: replies(tx.sql(), item)?,
    };
    emit(tx, author, running.thread, &steered)?;
    let key = format!("{}/steer", running.thread);
    let steer = SteerEffect {
        item,
        turn: running.id,
    };
    tx.enqueue(STEER, &key, &steer)?;
    Ok(())
}

/// The message of its Thread that the message `item` answers, if any.
pub fn replies(sql: &Connection, item: ItemId) -> Result<Option<ItemId>, Error> {
    Ok(match store::item(sql, item)? {
        Some((
            _,
            Item {
                body: Body::Message { replies, .. },
                ..
            },
        )) => replies,
        _ => None,
    })
}

/// What the message `item` answers, as its Harness reads it: the first
/// line of that message's words, cut to [`QUOTED`] characters, or that it
/// was images.
fn quoted(sql: &Connection, item: ItemId) -> Result<Option<String>, Error> {
    let Some(answered) = replies(sql, item)? else {
        return Ok(None);
    };
    Ok(match store::item(sql, answered)? {
        Some((
            _,
            Item {
                body: Body::Message { text, images, .. },
                ..
            },
        )) if !text.trim().is_empty() || !images.is_empty() => {
            let line = crate::rules::message::first_line(&text);
            Some(line.chars().take(QUOTED).collect())
        }
        _ => None,
    })
}

/// The message `item`'s `text`, of `thread`, as its Agent reads it, each
/// said once: what it answers first, if it is a reply (#2742, row 68);
/// after a summary of its conversation or a session lost, what it lost
/// and what its Task still owes ([`crate::divider::Forgot`], #4233,
/// #4236), or else its Plan where its last turn
/// ended without it ([`crate::plans::reminder`]); and the reactions its
/// Person set since ([`crate::reactions::read`]). Only the Agent reads
/// them: the message stays as written.
pub fn read_by_agent(
    tx: &mut Tx<'_>,
    thread: ThreadId,
    item: ItemId,
    text: &str,
) -> Result<String, Error> {
    let quoted = quoted(tx.sql(), item)?;
    let text = crate::rules::message::replying(quoted.as_deref(), text);
    // What it owes says its Plan's steps: its Plan's line is not said too.
    let reminded = crate::plans::reminder(tx, thread, &text)?;
    let said = match crate::divider::forgot(tx.sql(), thread)? {
        Some(forgot) => forgot.said(thread, crate::waits::owed(tx.sql(), thread)?),
        None => None,
    };
    let text = match said {
        Some(said) => format!("{said}\n\n{text}"),
        None => reminded,
    };
    crate::reactions::read(tx, thread, &text)
}

/// What a reply that names no message of its Task is told.
pub const NOT_A_REPLY: &str = "A reply answers a message of the same Task.";

/// Refuses a reply in `thread` to `item`, unless it is a message there.
pub fn may_reply(sql: &Connection, thread: ThreadId, item: ItemId) -> Result<(), Error> {
    match store::item(sql, item)? {
        Some((
            of,
            Item {
                body: Body::Message { .. },
                ..
            },
        )) if of == thread => Ok(()),
        _ => Err(Refusal::invalid(NOT_A_REPLY).into()),
    }
}

/// How much of the message it answers a reply quotes to its Harness.
const QUOTED: usize = 200;

/// A message its turn could not take waits for a turn of its own, once.
pub fn requeue(tx: &mut Tx<'_>, item: ItemId) -> Result<(), Error> {
    let Some((thread, found)) = store::item(tx.sql(), item)? else {
        return Ok(());
    };
    if !store::turns_of(tx.sql(), item)?.is_empty() {
        return Ok(());
    }
    let Some(agent) = store::agent_of(tx.sql(), thread)? else {
        return Ok(());
    };
    store::set_item_turn(tx.sql(), item, None)?;
    // One of a restored file had no turn yet.
    store::keep_said_by_file(tx.sql(), item, &found.author)?;
    // A message another Thread's Agent wrote never joins a turn.
    let turn = store::Turn {
        person: store::person_of_message(tx.sql(), item)?,
        ..store::Turn::queued(thread, agent, item, Opener::Requeue)
    };
    writer::make(tx, found.author, &turn, Event::Queue, None)?;
    Ok(())
}

/// Stops a turn: at once if it waits, through the Harness if it runs. A
/// stop of the turn that runs holds the queue behind it. A turn that ended
/// already stays as it ended.
pub(crate) fn stop(tx: &mut Tx<'_>, author: Participant, turn: TurnId) -> Result<(), Error> {
    let found = turn_of(tx, turn)?;
    writer::tell(tx, author, &found, Event::Stop)?;
    waits::stopped(tx, author, &found)
}

pub(crate) fn turn_of(tx: &mut Tx<'_>, turn: TurnId) -> Result<store::Turn, Error> {
    Ok(store::turn(tx.sql(), turn)?.ok_or_else(|| Refusal::not_found("There is no such turn."))?)
}

/// Tries a failed turn's message again, in a new turn with the Thread's
/// settings now; a held queue goes on after it. The failed turn stays as
/// it ended.
pub(crate) fn retry(
    tx: &mut Tx<'_>,
    author: Participant,
    turn: TurnId,
) -> Result<Option<Sent>, Error> {
    let found = turn_of(tx, turn)?;
    // A closed Task runs nothing again until it is reopened (#3425).
    crate::marks::open(tx.sql(), found.thread)?;
    let turns = store::turns(tx.sql(), found.thread)?;
    if !rules::retry(&turns, found.id, found.opener)? {
        return Ok(None);
    }
    // One another Thread's Agent asked for still answers that Thread, and
    // one of Banda's news stays that.
    let told = found.opener == Opener::Told;
    let opener = if told { Opener::Told } else { Opener::Retry };
    let again = store::Turn {
        from_thread: found.answers(),
        person: found.person,
        news: found.news.clone(),
        times: found.times.clone(),
        ..store::Turn::queued(found.thread, found.agent, found.message, opener)
    };
    writer::make(tx, author, &again, Event::Queue, None)?;
    if again.from_thread.is_some()
        && let Some(asker) = store::asker_of_turn(tx.sql(), found.id)?
    {
        store::keep_asker(tx.sql(), again.id, &asker)?;
    }
    crate::sent::tried_again(tx.sql(), found.id, again.id)?;
    // It goes before what waited behind the turn that failed
    // (`store::queued`).
    writer::resume(tx, author, found.thread)?;
    Ok(Some(Sent {
        thread: found.thread,
        turn: Some(again.id),
        item: Some(found.message),
        held: false,
        paused: None,
    }))
}
