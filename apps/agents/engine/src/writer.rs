//! The one writer of a turn's life (ADR 0018, decision 2). A turn is made
//! here, whoever opens it, and every move of one goes through [`apply`],
//! whoever asks: a Person's command, the outbox, or the Harness between
//! turns. It reads what the engine knows of the turn, asks
//! [`rules::next`], and writes the [`Step`] in the caller's transaction:
//! the turn's state, its facts, the hold, and what the step sets going.
//! What an Agent's tool shows in its turn that runs is written here too,
//! by [`agent_item`].
//!
//! A move `next` refuses writes nothing, and comes back as the inner
//! `Err`: a command hands it to the Person; the outbox and the Harness
//! [`tell`] the turn, since a late ending of a turn that ended changes
//! nothing.

use crate::effects::{START, STOP, TurnEffect};
use crate::model::{Body, Fact, Item, ItemId, Opener, Settings, ThreadId, TurnId, TurnState};
use crate::rules::{self, Ending, Event, Step, Then, TurnFacts};
use crate::waits::limited;
use crate::{changes, emit, marks, questions, store, wakes};
use banda_kernel::{AgentId, Error, Participant, Refusal, Tx};
use rusqlite::Connection;

/// The kind of [`Fact::TurnEnded`]: what waits for a turn to be written
/// as ended follows it (`ModuleProject::committed`).
pub const ENDED: &str = "turn.ended";

/// Something happened in `thread` now, by `author`: it moves in the lists,
/// and leaves Archive if it was there, as a reply brings a letter back.
/// The one door to a Task's time, so `archived` is kept only of one in
/// Archive, a read asks no more, and what keeps the Project's Arcs hears
/// of one back (#3197).
pub fn touched(tx: &mut Tx<'_>, author: Participant, thread: ThreadId) -> Result<(), Error> {
    marks::back(tx, author, thread)?;
    store::touch_thread(tx.sql(), thread, tx.now())
}

/// [`touched`], of a line that came to `thread` in place of a turn: a Task
/// that takes nothing ([`marks::shut`]) stays as it was.
pub fn touched_by_line(
    tx: &mut Tx<'_>,
    author: Participant,
    thread: ThreadId,
) -> Result<(), Error> {
    match marks::shut(tx.sql(), thread)? {
        true => Ok(()),
        false => touched(tx, author, thread),
    }
}

/// Makes `turn`, new and waiting, and gives it `event`: [`Event::Queue`]
/// for one the outbox starts, [`Event::Open`] for one the Agent opens by
/// itself. The Thread hears of it by `posted`, a message's fact that
/// queues it too, or else by [`Fact::TurnQueued`]. It runs with the
/// settings its Thread has now, which it answers. A refusal comes back as
/// [`Error::Refused`], so the caller's transaction writes nothing.
pub fn make(
    tx: &mut Tx<'_>,
    author: Participant,
    turn: &store::Turn,
    event: Event,
    posted: Option<Fact>,
) -> Result<(Settings, Step), Error> {
    debug_assert_eq!(turn.state, TurnState::Queued, "a turn is made waiting");
    let step = rules::next(&known(tx.sql(), turn)?, event)?;
    let now = tx.now();
    let settings = store::settings(tx.sql(), turn.thread)?;
    store::insert_turn(tx.sql(), turn, author, now, &settings)?;
    touched(tx, author, turn.thread)?;
    let posted = posted.unwrap_or_else(|| queued(turn, false));
    emit(tx, author, turn.thread, &posted)?;
    write(tx, author, turn, TurnState::Queued, &step)?;
    Ok((settings, step))
}

/// Gives `event` to `turn`, as the database has it now: what `author`
/// brought about is written, or nothing is, when [`rules::next`] refuses.
pub fn apply(
    tx: &mut Tx<'_>,
    author: Participant,
    turn: &store::Turn,
    event: Event,
) -> Result<Result<Step, Refusal>, Error> {
    let mut known = known(tx.sql(), turn)?;
    if known.restarted && matches!(event, Event::CutShort) {
        known.closed = marks::is_closed(tx.sql(), turn.thread)?;
        known.completed_calls = store::completed_calls(tx.sql(), turn.id)?;
    }
    let step = match rules::next(&known, event) {
        Ok(step) => step,
        Err(refused) => return Ok(Err(refused)),
    };
    write(tx, author, turn, known.state, &step)?;
    Ok(Ok(step))
}

/// Tells `turn` what happened, as the outbox and the Harness do: an event
/// that comes too late, as an ending of a turn that ended, changes
/// nothing.
pub fn tell(
    tx: &mut Tx<'_>,
    author: Participant,
    turn: &store::Turn,
    event: Event,
) -> Result<(), Error> {
    apply(tx, author, turn, event).map(drop)
}

/// Whether `thread`'s queue is held for the rules: held, or its Task closed,
/// as a stopped one's, whatever came into it, an answer or what an Agent
/// told it, until it is reopened (#3425).
pub fn holds(sql: &Connection, thread: ThreadId) -> Result<bool, Error> {
    Ok(store::held(sql, thread)? || marks::is_closed(sql, thread)?)
}

/// What the rules know of `turn` among its Thread's turns now.
pub fn known(sql: &Connection, turn: &store::Turn) -> Result<TurnFacts, Error> {
    let held = holds(sql, turn.thread)?;
    let turns = store::turns(sql, turn.thread)?;
    let openers = store::openers(sql, turn.thread)?;
    let lanes = store::lanes_at_work(sql, turn.thread)?;
    // Read anew: the turn a caller holds may be as it was when it began.
    let stopping = store::turn(sql, turn.id)?.is_some_and(|now| now.stopping);
    let going = store::going_on(sql, turn.thread)?;
    let known = rules::known(
        &turns,
        &openers,
        held,
        lanes,
        turn.id,
        turn.opener,
        stopping,
    );
    Ok(TurnFacts {
        restarted: going == Some(turn.id),
        plan_declined: store::plan_declined(sql, turn)?,
        ..known
    })
}

/// Writes `step`, which moves `turn` from `was`.
/// The fact that `turn` waits, where no message's fact says it; `began`
/// when it ran before, so its Agent has read its message.
fn queued(turn: &store::Turn, began: bool) -> Fact {
    Fact::TurnQueued {
        turn: turn.id,
        message: turn.message,
        by_person: turn.opener.by_person(),
        requeued: turn.opener == Opener::Requeue && !began,
    }
}

fn write(
    tx: &mut Tx<'_>,
    author: Participant,
    turn: &store::Turn,
    was: TurnState,
    step: &Step,
) -> Result<(), Error> {
    // Marked first: what a Person may do is said with the step's facts
    // (`queue::heard`), and a turn that is stopping takes no message.
    if step.then == Some(Then::AskStop) {
        store::set_stopping(tx.sql(), turn.id)?;
    }
    if step.held {
        hold(tx, author, turn.thread)?;
    }
    // The Agent's own turn ends before this one runs: a Thread runs one.
    if step.then == Some(Then::HandOver)
        && let Some(own) = store::running(tx.sql(), turn.thread)?
    {
        let done = Event::End(Ending::done());
        apply(tx, Participant::Agent(own.agent), &own, done)??;
    }
    match &step.ending {
        Some(ending) => {
            let went_on = store::going_on(tx.sql(), turn.thread)? == Some(turn.id);
            // One a restart cut ran, though it waits to go on.
            let ran = went_on || was == TurnState::Running;
            end(tx, author, turn, ran, ending)?;
            // The queue a turn that went on after a restart held goes on,
            // unless this end holds it for a Person.
            if went_on && !step.held {
                resume(tx, author, turn.thread)?;
            }
        }
        None if (was, step.state) == (TurnState::Queued, TurnState::Running) => {
            limited::over(tx, turn.thread)?;
            store::waiting_behind(tx.sql(), turn)?;
            store::set_turn(tx.sql(), turn.id, step.state, None, None, tx.now())?;
            let harness = store::run_on(tx.sql(), turn.id)?;
            let started = Fact::TurnStarted {
                turn: turn.id,
                harness,
                token_of: turn.token_of,
            };
            emit(tx, author, turn.thread, &started)?;
        }
        // A turn a restart cut waits again, to go on.
        None if (was, step.state) == (TurnState::Running, TurnState::Queued) => {
            store::set_turn(tx.sql(), turn.id, step.state, None, None, tx.now())?;
            emit(tx, author, turn.thread, &queued(turn, true))?;
        }
        None => {}
    }
    match step.then {
        Some(Then::Start) => start_later(tx, turn.thread, turn.id)?,
        Some(Then::AskStop) => {
            let stop = TurnEffect { turn: turn.id };
            tx.enqueue(STOP, &turn.id.to_string(), &stop)?;
        }
        Some(Then::GoOn) => go_on(tx, author, turn)?,
        Some(Then::HandOver) | None => {}
    }
    Ok(())
}

/// What Banda tells an Agent whose turn a restart cut.
pub const RESTARTED: &str = "A restart of Banda cut your turn short: go on where you left off.";

/// Goes on with `turn`, which a restart cut: marking it as such; with
/// Banda's line in the Task; first, as its queue is held until it ended
/// (ADR 0018, decision 4, amended).
fn go_on(tx: &mut Tx<'_>, author: Participant, turn: &store::Turn) -> Result<(), Error> {
    store::set_restarted(tx.sql(), turn.id)?;
    hold(tx, author, turn.thread)?;
    // What it asked, its Harness can no longer hear answered.
    questions::close_unanswered(tx, author, turn.thread, turn.id)?;
    let line = "A restart cut this turn short: Banda went on with it.";
    crate::notices::post(tx, author, turn.thread, line)?;
    start_later(tx, turn.thread, turn.id)
}

/// Asks the outbox to start `turn`, behind the starts asked for in its
/// Thread before; which turn runs first is [`yields`]' word.
fn start_later(tx: &mut Tx<'_>, thread: ThreadId, turn: TurnId) -> Result<(), Error> {
    tx.enqueue(START, &thread.to_string(), &TurnEffect { turn })
        .map(drop)
}

/// Ends a turn, which `ran` or was still queued: its state, its
/// Questions that never got an answer, the fact that it ended, which
/// `author` brought about, and the answer back to the Thread that asked
/// for it.
fn end(
    tx: &mut Tx<'_>,
    author: Participant,
    turn: &store::Turn,
    ran: bool,
    ending: &Ending,
) -> Result<(), Error> {
    let Ending {
        state,
        reason,
        failure,
        ..
    } = ending.clone();
    questions::close_unanswered(tx, author, turn.thread, turn.id)?;
    store::set_turn(
        tx.sql(),
        turn.id,
        state,
        reason.as_deref(),
        failure,
        tx.now(),
    )?;
    // One Banda stops unrun, of a member who left, is nothing that happened.
    if ran || state != TurnState::Stopped || author != Participant::Agent(turn.agent) {
        touched(tx, author, turn.thread)?;
    }
    // What it changed in lines, with its sub-agents' edits so far, is
    // counted once, as it ends, and kept with it, so the list says it and
    // never reads its diffs again (ADR 0098, decision 8). An edit a
    // sub-agent makes after the turn ended is not in it (ADR 0103, plan
    // E3).
    let (own, edits) = store::turn_calls(tx.sql(), turn.thread, turn.id)?;
    let changed_lines = changes::lines_of(&own, &edits);
    if let Some(task) = store::sides::of(tx.sql(), turn.thread)?
        && let Some(line) = changes::side_notice(&own, &edits)
    {
        crate::notices::post(tx, author, task, &line)?;
    }
    store::set_changed_lines(tx.sql(), turn.id, changed_lines)?;
    // One stopped, failed or cut off says that itself.
    let said_none = ending.silent && state.done() && reason.is_none();
    let silent = said_none
        && crate::waits::may_be_silent(tx.sql(), turn.id)?
        && !crate::plans::waits_since(tx.sql(), turn.thread, turn.id)?
        && store::set_silent(tx.sql(), turn)?;
    if silent {
        crate::waits::hand_back(tx.sql(), turn.thread, turn.id, tx.now())?;
    } else if said_none {
        crate::transcript::in_words(tx, turn)?;
    }
    let into_wait = crate::waits::into_wait(tx.sql(), turn.id)?;
    store::set_into_wait(tx.sql(), turn.id, into_wait)?;
    let ended = Fact::TurnEnded {
        turn: turn.id,
        state,
        reason: reason.clone(),
        failure,
        note: store::note(tx.sql(), turn.id)?,
        changed_lines,
        into_wait,
        silent,
    };
    // A step of its Plan that waits for its Person calls them on.
    let goes_on = match crate::plans::has_waiting(tx.sql(), turn.thread)? {
        true => None,
        false => limited::resets(tx, turn, failure)?,
    };
    emit(tx, author, turn.thread, &ended)?;
    if let Some(at_its) = goes_on {
        limited::goes_on(tx, turn, at_its)?;
    }
    crate::memory::ended(tx, turn, state)?;
    if state == TurnState::Done {
        crate::titles::after_first(tx, turn.thread, turn.id)?;
    }
    // The Tasks that wait for this one are told (ADR 0166, decision 5): not
    // of a clear, in which its Agent did nothing (#4733).
    if ran && !store::turn_cleared(tx.sql(), turn.thread, turn.id)? {
        let goes_on = goes_on.map_or("", |_| limited::GOES_ON);
        let why = reason.as_ref().map(|why| format!("{why}{goes_on}"));
        crate::waits::turn_ended(tx, author, turn, state, why.as_deref())?;
    }
    // One that was to take an Arc's news along may have taken none; a message
    // taken back may be on its way into the turn that runs (`queue::send_now`).
    if !state.withdrawn() {
        crate::laters::left_waiting(tx, turn.thread)?;
    }
    // The answer goes back by itself to the Task whose Agent asked.
    crate::talk::answer_back(tx, turn, state, reason.as_deref())
}

/// Holds the Thread's queue: its waiting turns start once a Person lets
/// it go. Whether it was not held before.
pub fn hold(tx: &mut Tx<'_>, author: Participant, thread: ThreadId) -> Result<bool, Error> {
    held_to(tx, author, thread, true)
}

/// Holds the queue of a Thread at rest, as its Person's stop does, one its
/// move held too: [`arrived`] lets it go no more.
pub fn rest(tx: &mut Tx<'_>, author: Participant, thread: ThreadId) -> Result<(), Error> {
    hold(tx, author, thread)?;
    store::set_held(tx.sql(), thread, true)
}

/// Lets a held queue go on: its waiting turns start in their order. In a
/// closed Task the hold goes, and they wait until it is reopened (#3425):
/// what lets them go writes on, the end of a turn or a move that lands, and
/// its Person's Go on is refused at its door.
pub fn resume(tx: &mut Tx<'_>, author: Participant, thread: ThreadId) -> Result<(), Error> {
    if !held_to(tx, author, thread, false)? || marks::is_closed(tx.sql(), thread)? {
        return Ok(());
    }
    start_waiting(tx, thread)
}

/// `thread`, reopened (#3425): what waited in it while it was closed
/// starts, unless its queue is held for its own reason.
pub fn reopened(tx: &mut Tx<'_>, thread: ThreadId) -> Result<(), Error> {
    if store::held(tx.sql(), thread)? {
        return Ok(());
    }
    start_waiting(tx, thread)
}

/// The outbox starts each turn that waits in `thread`, in their order. One
/// queued while the queue was held has no start but this ([`rules::next`],
/// #5448).
fn start_waiting(tx: &mut Tx<'_>, thread: ThreadId) -> Result<(), Error> {
    for waiting in store::queued(tx.sql(), thread)? {
        start_later(tx, thread, waiting.id)?;
    }
    Ok(())
}

/// Whether `turn`, whose start the outbox came to, lets another go first:
/// the first that waits, whose own start may stand behind, as one a restart
/// cut does (#5450). Both are started again then, that one ahead. In a held
/// queue none does, as what lets it go starts them all; nor does one yield
/// to a turn that would not start now: the two would only go round.
pub fn yields(tx: &mut Tx<'_>, turn: &store::Turn) -> Result<bool, Error> {
    if !turn.state.queued() || holds(tx.sql(), turn.thread)? {
        return Ok(false);
    }
    let waiting = store::queued(tx.sql(), turn.thread)?;
    let Some(first) = waiting.first().filter(|first| first.id != turn.id) else {
        return Ok(false);
    };
    if rules::next(&known(tx.sql(), first)?, Event::Start).is_err() {
        return Ok(false);
    }
    start_later(tx, turn.thread, first.id)?;
    start_later(tx, turn.thread, turn.id)?;
    Ok(true)
}

/// The Thread left where it was: its queue goes on, where only its move
/// held it. A hold made since, as by its Person's stop, stays. An Arc
/// catches up here.
pub fn arrived(tx: &mut Tx<'_>, author: Participant, thread: ThreadId) -> Result<(), Error> {
    for member in std::iter::once(thread).chain(store::sides::beside(tx.sql(), thread)?) {
        if store::held_by_move(tx.sql(), member)? {
            resume(tx, author, member)?;
        }
    }
    wakes::moved(tx, thread)
}

/// Whether the Thread's queue was not `held` before.
fn held_to(
    tx: &mut Tx<'_>,
    author: Participant,
    thread: ThreadId,
    held: bool,
) -> Result<bool, Error> {
    if store::held(tx.sql(), thread)? == held {
        return Ok(false);
    }
    store::set_held(tx.sql(), thread, held)?;
    emit(tx, author, thread, &Fact::ThreadHeld { thread, held })?;
    Ok(true)
}

/// Writes `body` by the Agent into its own Thread, in its turn that runs,
/// or refuses with `refused` while none runs: an item an Agent's tool
/// shows its Person, which the caller then says. While no turn runs but
/// a sub-agent works, its tool shows it: the item is the Thread's, in the
/// launch turn of the newest at work, and moves the Thread nowhere (ADR
/// 0103, decision 8).
pub fn agent_item(
    tx: &mut Tx<'_>,
    agent: AgentId,
    refused: &str,
    body: Body,
) -> Result<(ThreadId, Item, TurnId), Error> {
    let thread = rules::message::own_thread(store::thread_of(tx.sql(), agent)?)?;
    let (turn, by_lane) = match store::running(tx.sql(), thread)? {
        Some(running) => (running.id, false),
        None => {
            let lane = store::newest_lane_at_work(tx.sql(), thread)?;
            (lane.ok_or_else(|| Refusal::conflict(refused))?.turn, true)
        }
    };
    let item = Item {
        id: ItemId::new(),
        turn: Some(turn),
        author: Participant::Agent(agent),
        at: tx.now(),
        body,
    };
    store::insert_item(tx.sql(), thread, &item, None)?;
    if !by_lane {
        touched(tx, item.author, thread)?;
    }
    Ok((thread, item, turn))
}
