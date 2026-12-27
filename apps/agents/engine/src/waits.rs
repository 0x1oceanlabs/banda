//! What a Task waits on, and what Banda tells its Agent of it (ADR
//! 0159): the whole of it is here. Another App says three things about a
//! subject of its own, as `pulls` about a pull request by its URL, as
//! facts this module's `app.toml` declares under `told`, heard in order
//! ([`heard`]):
//!
//! - `{ thread, waits: true }`: the Task waits on the subject. Kept in
//!   `agents_waits`, the one record of who waits on what, and said as
//!   the fact `wait.set`, each time it is asked for.
//! - `{ notice }`: news of the subject. Every Task that waits on it is
//!   told: Banda's line in the Task, and a turn of its Agent's that it
//!   opens, behind the turn that runs, put off or not.
//! - `{ thread, waits: false }`: it waits no longer, said once as
//!   `wait.ended`. A Task its Agent put off, which waits on nothing
//!   else, comes back to its Person ([`crate::laters::wake_each`]).
//!   A Task that leaves the Project, deleted or moved, says it too for
//!   each App's subject it waited on, which it does not take along
//!   ([`tasks_gone`], #2297).
//!
//! With a wait the App may give a `label`, what the wait is called where
//! a Task shows it, as "#595" (ADR 0168, decision 5); a wait on a Task
//! is called by that Task's title. It names no other field of the App's,
//! and no kind of its facts.
//!
//! With a wait on a Task or a time its Agent may give words, `to`, what
//! it means to do as the wait ends (#3446): kept on the wait's row, and
//! said back whole after Banda's news of it ("You meant to: …",
//! [`meant`]), even where the end brings no news of its own. Only that
//! line, in that Task, carries them: no wait's fact, label, card or other
//! Task's news. A wait its Task has already, as an App's on a pull
//! request, takes them by its name, `on` ([`worded`]): they go from the
//! Agent to its Task's own row, past the App that set the wait. `wait`
//! with nothing asked reads the Task's waits with them ([`read`]), as its
//! Agent does after a summary of its conversation.
//!
//! A Task that waits on something, and that nothing calls its Person
//! for, stands Waits on (ADR 0168): [`crate::counts::counted`] says when.
//!
//! A Task waits on another Task of its Project the same way, with no fact
//! between (ADR 0166, decision 5): its Agent asks with `wait`
//! ([`on_task`]), the subject is that Task's ID under the source
//! [`TASK`], and as a turn of it ends its Agent is told how, once
//! ([`turn_ended`]). A Task of another Project of this machine is waited
//! on so too: its Project keeps who watches it and carries the news here
//! ([`watch`] and [`ended_elsewhere`], ADR 0212).
//!
//! A Task waits on a time so too (#3300): its Agent asks with `wait`
//! ([`on_time`]), the subject is the wait's words under the source
//! [`TIME`], as "at 09:00" or "every 1d at 09:00" ([`crate::times`]), and
//! as its moment comes its Agent is told, in a turn of its own
//! ([`overdue`]). One that comes again moves to its next moment, and the
//! moments missed while the machine slept are told once. Its Agent ends
//! it (`off`), its Person's Stop of a turn a time opened ends it too
//! ([`stopped`]), and so does the Task's deletion; in Archive, one that
//! comes once ends as it comes, with no turn.
//!
//! A wait lasts a day with no news of its subject ([`LASTS`]; ADR 0168,
//! decision 6): then it ends, and the Agent is told so, to report to its
//! Person where things stand ([`overdue`], on the clock of
//! [`crate::time_comes`]). Banda says no "nothing happened" of its own:
//! the Agent knows what it waited for.
//!
//! A wait may be on what an installed App publishes, by an `app.toml` line
//! that names no App ([`facts`], ADR 0217), or on a change in what one
//! answers, asked each so long ([`calls`], ADR 0226). And an Arc's may be
//! on other Tasks, all of a kind at once ([`tasks`], ADR 0220).
//!
//! A turn Banda opened that a usage limit stopped goes on as the limit
//! resets, once, or as its Person sends it on; else the next one is told of
//! it ([`limited`], #5609).
//!
//! Banda bounds what it starts itself (decision 8): news that comes while
//! a turn it opened still waits joins it, as a quiet line its prompt
//! takes along; and after [`IN_A_ROW`] turns in a row that Banda opened
//! within a day, with no other turn between, the news is only shown, and
//! the Task is the Person's again, until the first of them is a day old.

mod calls;
mod facts;
pub(crate) mod limited;
mod own;
mod remote;
pub mod tasks;
mod within;
mod words;

pub use calls::Looking;
pub use facts::listen;
use facts::{off_fact, on_fact};
pub use own::{StopWaiting, WaitAsk, Waiting, answer, owed};
pub use remote::{WATCH, ended_elsewhere, ended_meanwhile, finish, unfinished, watch};
pub(crate) use within::tell_within;
use words::{
    called, came_to_person, meant, meant_each, of_task, prompt, several, short, titled, watch_ended,
};

use crate::elsewhere::{Place, RemoteWatch};
use crate::model::{
    Body, Fact, Item, ItemId, Opener, TaskKind, ThreadId, TurnId, TurnState, WaitsOn, Wake,
};
use crate::notices::{post, put};
use crate::rules::Event;
use crate::rules::message::{own_thread, silence};
use crate::rules::title::{one_line, start};
use crate::rules::to_thread::IN_A_ROW;
use crate::{elsewhere, emit, emit_at, laters, starters, store, times, wakes, writer};
use banda_kernel::{AgentId, Error, Participant, PersonId, Refusal, Tx, now_ms};
use rusqlite::Connection;
use std::ops::Range;

/// How long a wait lasts with no news of its subject, in milliseconds:
/// a day (ADR 0168, decision 6).
pub const LASTS: i64 = 24 * HOUR;

/// An hour, in milliseconds.
const HOUR: i64 = 60 * 60 * 1000;

/// The longest a wait lasts where its App names a time: thirty days.
const LONGEST: i64 = 30 * LASTS;

/// Until when a wait lasts that ends by no time: what an App publishes may
/// be long in coming ([`facts`]).
const FOR_GOOD: i64 = i64::MAX;

/// How long news the Agent is told may be, in characters: a notice's
/// length, less the words that say one stays with the Person.
pub(crate) const NEWS: usize = 400;

/// The source of a wait on a Task of this Project: its subject is that
/// Task's ID.
pub const TASK: &str = "agents";

/// The source of a wait on a time, which no module can be called: its
/// subject is its words, as "at 09:00", its label its moment, its time
/// until that moment, and how long it lasts its period, none for one
/// that comes once.
pub const TIME: &str = "agents.time";

/// The source of a wait on a change in what an App's call answers, which
/// no module can be called ([`calls`]): its subject is the method and its
/// params, its time until its next moment, and how long it lasts its
/// period.
pub const CALL: &str = "agents.call";

/// The source of what an Arc asked to be told of other Tasks, which no
/// module can be called ([`tasks`]).
pub const TASKS: &str = "agents.tasks";

/// The waits that go with a Task as it moves, as `store::THREAD_TABLES` has
/// them: the others end where it leaves.
pub const TRAVEL: [&str; 3] = [TIME, TASKS, CALL];

/// How late a moment may come and its line not say so: the clock looks
/// once a minute at least.
const LATE: i64 = 2 * times::MINUTE;

/// What a wait on a Task of another Project is called where it shows:
/// its title is that Project's to say.
pub const ELSEWHERE: &str = "a Task of another Project";

/// How much of a Task's title its news says, in characters, so what it
/// replied fits after it.
const TITLE: usize = 80;

/// `thread`'s Agent waits for a turn of `on`, another Task of its Project,
/// to end (ADR 0166, decision 5), to do what `to` says then, if it says.
/// Says whether a turn of `on` goes on now.
pub fn on_task(
    tx: &mut Tx<'_>,
    by: Participant,
    thread: ThreadId,
    on: ThreadId,
    to: Option<&str>,
) -> Result<bool, Error> {
    if on == thread {
        return Err(Refusal::invalid("This is your own Task: nothing to wait for.").into());
    }
    if store::thread(tx.sql(), on)?.is_none() {
        return Err(Refusal::not_found("There is no such Task in this Project.").into());
    }
    store::forget_watches(tx.sql(), thread, &on.to_string())?;
    on_a_task(tx, by, thread, on, to)?;
    store::goes_on(tx.sql(), on)
}

/// `thread`'s Agent waits for a turn of `on`, a Task of this Project or
/// of another, which keeps that it is watched and carries its news here;
/// what it means to do then, `to`, stays here.
fn on_a_task(
    tx: &mut Tx<'_>,
    by: Participant,
    thread: ThreadId,
    on: ThreadId,
    to: Option<&str>,
) -> Result<(), Error> {
    let subject = on.to_string();
    wait(tx, by, thread, (TASK, &subject, None), Some(LASTS))?;
    store::keep_words(tx.sql(), thread, (TASK, &subject), to)
}

/// `agent` waits on `time` for its own Task, to do what its words say
/// then, if it gave some: as its moment comes it is told, in a turn of
/// its own. Says when that is, in this machine's local time. The same
/// time asked again keeps one wait, from its new moment. With no time,
/// its Task waits on none more.
fn on_time(
    tx: &mut Tx<'_>,
    by: Participant,
    agent: AgentId,
    time: Option<(times::Time, Option<String>)>,
) -> Result<Option<String>, Error> {
    let thread = own_thread(store::thread_of(tx.sql(), agent)?)?;
    let Some((time, to)) = time else {
        off(tx, by, thread, |on| on.source == TIME)?;
        return Ok(None);
    };
    let on = (TIME, time.subject.as_str(), Some(time.label.as_str()));
    let ends = Some((time.every.unwrap_or(0), time.next));
    keep(tx, by, thread, on, ends, None)?;
    store::keep_words(tx.sql(), thread, (TIME, &time.subject), to.as_deref())?;
    Ok(Some(times::whole(time.next)))
}

/// `thread` waits on none of those `named` says, which it gives back:
/// its Agent's `off` of its times, its Person's Stop of a turn one opened
/// ([`stopped`]), or their Stop waiting ([`stop_waiting`]).
fn off(
    tx: &mut Tx<'_>,
    by: Participant,
    thread: ThreadId,
    named: impl Fn(&WaitsOn) -> bool,
) -> Result<Vec<WaitsOn>, Error> {
    let ended: Vec<WaitsOn> = store::waits(tx.sql(), thread)?
        .into_iter()
        .filter(named)
        .collect();
    for on in &ended {
        wait(tx, by, thread, (&on.source, &on.subject, None), None)?;
    }
    Ok(ended)
}

/// Its Person stops `thread` waiting (#3323), or an Agent of a trusted
/// Project as they do: each wait ends, of a fact and of a time, or the
/// `one` they name by its source and subject alone, and its Agent reads it
/// in Banda's line, with no turn.
/// A Task that waits on nothing, or not on that one, is refused, so the
/// Person never thinks something ended that was not there.
pub fn stop_waiting(tx: &mut Tx<'_>, by: Participant, ask: StopWaiting) -> Result<(), Error> {
    let thread = ask.thread;
    let one = match (ask.source, ask.subject) {
        (Some(source), Some(subject)) => Some((source, subject)),
        (None, None) => None,
        _ => {
            let both = "Name one wait by both its `source` and `subject`.";
            return Err(Refusal::invalid(both).into());
        }
    };
    let Some(agent) = store::agent_of(tx.sql(), thread)? else {
        return Err(Refusal::not_found("There is no such Task.").into());
    };
    let named = |on: &WaitsOn| {
        one.as_ref()
            .is_none_or(|(source, subject)| (&on.source, &on.subject) == (source, subject))
    };
    let ended = off(tx, by, thread, named)?;
    if ended.is_empty() {
        let none = match one {
            Some(_) => "This Task does not wait on that.",
            None => "This Task waits on nothing.",
        };
        return Err(Refusal::invalid(none).into());
    }
    let labels: Vec<&str> = ended.iter().map(|on| on.label.as_str()).collect();
    let says = format!("Stopped waiting on {}.", labels.join(", "));
    note(tx, Participant::Agent(agent), thread, &says)
}

/// Banda's line `says`, as [`tell`] cuts it, by `thread`'s Agent, which it
/// reads before its next message, with no turn.
pub(crate) fn note(
    tx: &mut Tx<'_>,
    agent: Participant,
    thread: ThreadId,
    says: &str,
) -> Result<(), Error> {
    post(tx, agent, thread, &short(says))
}

/// `by` stopped `turn`: the Person's Stop of a turn times opened ends
/// those times, which would open the next, by the words the turn keeps
/// of them ([`came`], #4153), and no other of the same label; and so the
/// wait on a call whose change opened it ([`calls`]). The Stop
/// of their own turn ends none: they stopped their message, not the
/// clock; nor does the Stop of a turn other news opened, as an App's, or
/// a Task's end. One that came once ended as it came.
pub fn stopped(tx: &mut Tx<'_>, by: Participant, turn: &store::Turn) -> Result<(), Error> {
    if !matches!((by, turn.opener), (Participant::Person(_), Opener::Told)) {
        return Ok(());
    }
    let named = |on: &WaitsOn| {
        [TIME, CALL].contains(&on.source.as_str()) && turn.times.contains(&on.subject)
    };
    off(tx, by, turn.thread, named).map(drop)
}

/// `turn`, which ran, ended in `state`, for `reason`: each Task that
/// waits on its Task is told how, with its last reply, once, and waits on
/// it no longer. A message taken back or stopped before its turn began
/// ended no turn, and is the writer's to leave out. The Task that asked
/// for this turn gets its answer whole by itself, so its wait only ends.
/// Those of other Projects are told from the outbox. An Arc that pointed
/// its Person at a Question whose answer this turn took is told the same,
/// waiting or not (#4673).
pub fn turn_ended(
    tx: &mut Tx<'_>,
    by: Participant,
    turn: &store::Turn,
    state: TurnState,
    reason: Option<&str>,
) -> Result<(), Error> {
    let subject = turn.thread.to_string();
    let mut waiting: Vec<_> = store::waiting(tx.sql(), TASK, &subject)?
        .into_iter()
        .map(|(waiter, _, to, person)| ((waiter, person), to, true))
        .collect();
    let mut watching = store::take_watchers(tx.sql(), turn.thread, Some(turn.id))?;
    // The Arcs that follow its answer; another Project's are told from
    // the outbox as its watchers.
    let mut follows = Vec::new();
    for arc in store::take_followers(tx.sql(), turn)? {
        if store::thread(tx.sql(), arc.thread)?.is_none() {
            if !watching.iter().any(|(watcher, _)| *watcher == arc) {
                store::take_watcher(tx.sql(), turn.thread, arc, turn.id)?;
                watching.push((arc, None));
            }
            follows.push(arc);
        } else if wakes::first_of_answer(tx, arc.thread, turn.thread, turn.id)?
            && !waiting
                .iter()
                .any(|((waiter, _), ..)| *waiter == arc.thread)
        {
            // The Arc follows this answer without a local wait. Leave
            // any remote request for news from the old Project.
            waiting.push(((arc.thread, None), None, false));
        }
    }
    if waiting.is_empty() && watching.is_empty() {
        return Ok(());
    }
    let title = store::title(tx.sql(), turn.thread)?.unwrap_or_default();
    let news = turn_news(tx.sql(), turn, &title, state, reason)?;
    let told = (of_task(crate::rules::to_thread::ended_how(state)), news);
    let answered = (
        of_task("answered it"),
        watch_ended(&title, turn.thread, "answered you"),
    );
    for (whose, to, ends_wait) in waiting {
        let (waiter, _) = whose;
        let meant = meant(None, to.as_deref());
        // Its answer comes whole by itself; what its Agent meant to do is
        // told beside it.
        let answers = turn.answers() == Some(waiter);
        let (says, reads) = if answers { &answered } else { &told };
        if !answers || !meant.is_empty() {
            tell_both(
                tx,
                whose,
                says,
                Some(reads),
                Some(turn.thread),
                &meant,
                None,
            )?;
        }
        if ends_wait {
            wait(tx, by, waiter, (TASK, &subject, None), None)?;
        }
    }
    tell_watchers(tx, turn, watching, &told.1, &follows)
}

/// What the Agents that wait on `turn`'s Task, called `title`, read of its
/// end in `state`, for `reason`.
fn turn_news(
    sql: &Connection,
    turn: &store::Turn,
    title: &str,
    state: TurnState,
    reason: Option<&str>,
) -> Result<String, Error> {
    let reply = store::last_reply(sql, turn.thread, turn.id, turn.agent)?;
    // Its reply is marked as its own, apart from Banda's words.
    let ended = match (state, reply) {
        (state, Some(reply)) if state.done() => format!("Its last reply: {reply}"),
        (state, reply) => crate::rules::to_thread::answer_of(state, reason, reply),
    };
    // The watch's end goes first: a long reply is cut at its end.
    let ended_its_turn = watch_ended(title, turn.thread, "ended its turn");
    Ok(format!("{ended_its_turn} {ended}"))
}

/// Queues the `news` of `turn`'s end for the Tasks of other Projects that
/// were `watching`. The one that asked for the turn hears its answer
/// apart, and those in `follows`, Arcs, which turn it was.
fn tell_watchers(
    tx: &mut Tx<'_>,
    turn: &store::Turn,
    watching: Vec<(Place, Option<RemoteWatch>)>,
    news: &str,
    follows: &[Place],
) -> Result<(), Error> {
    let asked = match watching.is_empty() {
        true => None,
        false => asked_by(tx.sql(), turn)?,
    };
    for (watcher, watch) in watching {
        let news = (asked != Some(watcher)).then_some(news);
        let follows = follows.contains(&watcher).then_some(turn.id);
        elsewhere::end_watch(tx, turn.agent, turn.thread, (watcher, watch), news, follows)?;
    }
    Ok(())
}

/// The Task of another Project that asked for `turn`, if one did.
fn asked_by(sql: &Connection, turn: &store::Turn) -> Result<Option<Place>, Error> {
    Ok(match turn.opener {
        Opener::Asked => store::asker_of_turn(sql, turn.id)?.map(|asker| asker.place),
        _ => None,
    })
}

/// Threads leave this Project together, deleted or moved. Tell the Tasks
/// that waited on them, across Projects by the outbox. An archived Task
/// stops waiting without waking. A wait between two departing Threads
/// leaves with their rows, so no turn starts in the middle of a move.
pub fn tasks_gone(
    tx: &mut Tx<'_>,
    by: Participant,
    threads: &[ThreadId],
    how: &str,
) -> Result<(), Error> {
    for &thread in threads {
        own_waits_end(tx, by, thread)?;
        let subject = thread.to_string();
        let waiting = store::waiting(tx.sql(), TASK, &subject)?;
        let watching = store::take_watchers(tx.sql(), thread, None)?;
        if waiting.is_empty() && watching.is_empty() {
            continue;
        }
        let title = store::title(tx.sql(), thread)?.unwrap_or_default();
        let news = watch_ended(&title, thread, how);
        // By its title, a Task of this Project its Person had: gone, the
        // window reads it no more.
        let says = format!("A Task this Agent waited on, {}, {how}.", titled(&title));
        for (waiter, _, to, person) in waiting {
            if threads.contains(&waiter) {
                continue;
            }
            if store::archived(tx.sql(), waiter)?.is_none() {
                let meant = meant(None, to.as_deref());
                let whose = (waiter, person);
                tell_both(tx, whose, &says, Some(&news), None, &meant, None)?;
            }
            wait(tx, by, waiter, (TASK, &subject, None), None)?;
        }
        if let Some(agent) = store::agent_of(tx.sql(), thread)? {
            for watcher in watching {
                elsewhere::end_watch(tx, agent, thread, watcher, Some(&news), None)?;
            }
        }
    }
    Ok(())
}

/// `thread`, going from this Project, waits on no other App's subject
/// here any more: each App hears `wait.ended` for it, once (#2297), so
/// `pulls` reads a pull request for it no longer. Not through [`keep`]:
/// its rows go with it, and its Later is not woken, as it is not its
/// Person's again but leaves.
fn own_waits_end(tx: &mut Tx<'_>, by: Participant, thread: ThreadId) -> Result<(), Error> {
    let waits = store::waits(tx.sql(), thread)?.into_iter();
    for on in waits.filter(|on| on.source != TASK && !TRAVEL.contains(&on.source.as_str())) {
        let (source, subject) = (on.source, on.subject);
        emit(tx, by, thread, &Fact::WaitEnded { source, subject })?;
    }
    Ok(())
}

/// Banda's words that the watch on `on`, a Task of another Project,
/// ended, with what that Task replied left out, for `why`: by its ID, as
/// its title is its Project's word too.
pub(crate) fn left_out(on: ThreadId, why: &str) -> String {
    format!(
        "Task {on} ended a turn or left its Project, and the watch on it ended with that. \
         Banda leaves out what it replied: {why}"
    )
}

/// Hears one fact of an App about a subject of its own: a wait it asks
/// for or ends, or news, told every Task that waits on the subject.
/// About nothing, or of no Task: nothing.
pub fn heard(tx: &mut Tx<'_>, event: &banda_kernel::Event) -> Result<(), Error> {
    let Some(subject) = event.subject.as_deref() else {
        return Ok(());
    };
    let (by, source) = (event.author, event.module.as_str());
    let thread = event.payload["thread"]
        .as_str()
        .and_then(|t| t.parse().ok());
    let waits = event.payload["waits"].as_bool();
    match (thread, waits, event.payload["notice"].as_str()) {
        (Some(thread), Some(waits), _) => {
            let label = event.payload["label"].as_str();
            // As long as its App says, or a day.
            let asked = event.payload["lasts"].as_i64().unwrap_or(LASTS);
            let lasts = waits.then(|| asked.clamp(1, LONGEST));
            let ends = until(lasts, tx.now());
            keep(
                tx,
                by,
                thread,
                (source, subject, label),
                ends,
                Some(event.at),
            )
            .map(drop)
        }
        (_, None, Some(news)) => {
            store::renew_waits(tx.sql(), source, subject, tx.now())?;
            for (thread, label, to, person) in store::waiting(tx.sql(), source, subject)? {
                let meant = meant(None, to.as_deref());
                // An App's word is bounded here.
                let label = label.as_deref().map(label_of);
                let label = label.as_deref().map(|label| (label, Vec::new()));
                tell_both(tx, (thread, person), news, None, None, &meant, label)?;
            }
            Ok(())
        }
        _ => Ok(()),
    }
}

/// Keeps that `thread` waits on `subject` of `source`'s facts, called
/// `label`, for `lasts` with no news, or no longer.
pub(crate) fn wait(
    tx: &mut Tx<'_>,
    by: Participant,
    thread: ThreadId,
    on: (&str, &str, Option<&str>),
    lasts: Option<i64>,
) -> Result<(), Error> {
    let ends = until(lasts, tx.now());
    keep(tx, by, thread, on, ends, None).map(drop)
}

/// A wait that `lasts`, how long and until when, from `now`.
fn until(lasts: Option<i64>, now: i64) -> Option<(i64, i64)> {
    lasts.map(|lasts| (lasts, now.saturating_add(lasts)))
}

/// Keeps that `thread` waits on `subject` of `source`'s facts, called
/// `label`, as `ends` says, how long and until when, or no longer, and
/// says so: a wait each time it is asked for, so the App that asked has
/// it as it is kept, and its end once. One an App asked for is heard after
/// it was `asked`: it is theirs whose turn ran then. Answers where in the log it said
/// so; 0 where it said nothing, as in a Task that is not there.
fn keep(
    tx: &mut Tx<'_>,
    by: Participant,
    thread: ThreadId,
    (source, subject, label): (&str, &str, Option<&str>),
    ends: Option<(i64, i64)>,
    asked: Option<i64>,
) -> Result<i64, Error> {
    if store::thread(tx.sql(), thread)?.is_none() {
        return Ok(0);
    }
    let (now, waits) = (tx.now(), ends.is_some());
    let went = match waits {
        true => None,
        false => went_into_wait(tx.sql(), thread)?,
    };
    // Whose turn it is asked in goes on with it then (#5369). What an Arc
    // asks to be told of other Tasks is the Arc's own Person's.
    let person = match (waits && source != TASKS, asked) {
        (true, Some(at)) => starters::behind_at(tx.sql(), by, at)?,
        (true, None) => starters::behind(tx.sql(), by)?,
        (false, _) => None,
    };
    let on = (source, subject, label);
    if !store::keep_wait(tx.sql(), thread, on, ends, person, now)? && !waits {
        return Ok(0);
    }
    // The wait its latest turn went into ended, and no turn is behind it:
    // that turn's end calls its Person from now on.
    if let Some(turn) = went
        && !into_wait(tx.sql(), turn)?
    {
        store::set_calls_from(tx.sql(), turn, now)?;
    }
    let ended_one = !waits && source != TASKS;
    let (source, subject) = (source.to_owned(), subject.to_owned());
    let label = label.map(str::to_owned);
    let fact = match waits {
        true => Fact::WaitSet {
            source,
            subject,
            label,
        },
        false => Fact::WaitEnded { source, subject },
    };
    let place = emit_at(tx, by, thread, &fact)?;
    // The last it waited on ended: put off by its Agent, it is its
    // Person's again; one its Person put off sleeps on, as a Person's
    // Later is stronger than an Agent's (ADR 0159, decision 8).
    if ended_one && !store::waits_on(tx.sql(), thread)? {
        laters::wake_each(tx, by, (thread, None), Wake::Waited)?;
    }
    Ok(place)
}

/// The time of some of `thread`'s waits is up with no news (ADR 0168,
/// decision 6): each ends, and its Agent is told so, once for them all.
/// With nothing more to wait on, it is to report to its Person, and that
/// turn calls them as any other. With none whose time is up, as when
/// news came meanwhile: nothing. A wait on a time whose moment came is
/// told apart ([`came`]), and each Person's apart, as what it opens is
/// theirs (#5369). A wait on a call whose moment came ends none and tells
/// nothing here: it moves on, and is given back to be asked ([`calls`]).
pub fn overdue(tx: &mut Tx<'_>, thread: ThreadId) -> Result<Vec<calls::Look>, Error> {
    let up = store::waits_up(tx.sql(), thread, tx.now())?;
    let (asked, mut up): (Vec<_>, Vec<_>) = up.into_iter().partition(|(on, ..)| on.source == CALL);
    let looks = match store::agent_of(tx.sql(), thread)? {
        Some(agent) if !asked.is_empty() => calls::due(tx, (thread, agent), asked)?,
        _ => Vec::new(),
    };
    for (.., person) in &mut up {
        *person = starters::or_began(tx.sql(), thread, *person)?;
    }
    while let Some(&(.., person)) = up.first() {
        let (theirs, rest) = up.into_iter().partition(|&(.., whose)| whose == person);
        overdue_of(tx, (thread, person), theirs)?;
        up = rest;
    }
    Ok(looks)
}

/// [`overdue`], of the waits of one Person, `up`.
fn overdue_of(
    tx: &mut Tx<'_>,
    whose: (ThreadId, Option<PersonId>),
    up: Vec<store::Wait>,
) -> Result<(), Error> {
    let (thread, _) = whose;
    let (came_now, up): (Vec<_>, Vec<_>) = up.into_iter().partition(|(on, ..)| on.source == TIME);
    let Some((_, agent)) = store::title_and_agent(tx.sql(), thread)? else {
        return Ok(());
    };
    came(tx, Participant::Agent(agent), whose, came_now)?;
    let Some(lasted) = up.iter().map(|&(_, lasted, ..)| lasted).max() else {
        return Ok(());
    };
    for (on, ..) in &up {
        let ends = (on.source.as_str(), on.subject.as_str(), None);
        wait(tx, Participant::Agent(agent), thread, ends, None)?;
    }
    let rest = match store::waits_on(tx.sql(), thread)? {
        true => "Your Task still waits on the rest.",
        false => {
            "Your Task waits on nothing more: tell your Person where things stand, what was \
             done and what you need of them."
        }
    };
    let labels: Vec<&str> = up.iter().map(|(on, ..)| on.label.as_str()).collect();
    let (labels, hours) = (labels.join(", "), (lasted / HOUR).max(1));
    // One Task alone is named beside the line, as where its turn ended.
    let (task, named) = match &up[..] {
        [(on, ..)] if on.source == TASK => {
            let here = on.label != ELSEWHERE;
            let named = if here { "a Task" } else { ELSEWHERE };
            (on.subject.parse().ok(), named.to_owned())
        }
        up => (
            None,
            several(up.iter().map(|(on, ..)| called(on)).collect()),
        ),
    };
    let meant = meant_each(
        up.iter()
            .map(|(on, ..)| (on.label.as_str(), on.words.as_deref())),
    );
    let news = format!(
        "No news of {labels} for {hours} h: Banda no longer watches it for your Task. {rest}"
    );
    let says = format!("Banda stopped watching {named} for this Agent: no news for {hours} h.");
    tell_both(tx, whose, &says, Some(&news), task, &meant, None)
}

/// The moments of `thread`'s waits on a time came, each as `due` at first,
/// `every` so long or once: its Agent is told, once for them all, that
/// they came, and how late where the machine slept. One that comes again
/// moves to its next moment after now, those missed skipped; one that came
/// once ends. A moment that comes again while a turn Banda opened for that
/// Person still waits is no news: that turn runs anyway, so it only moves on, and a
/// short period opens no line on each moment; so too once Banda opened
/// [`IN_A_ROW`] within a day ([`stops`]). A Task in Archive is told
/// nothing: what comes again waits, and what came once ends. In one closed
/// for everyone, or a side chat of it, what came once is a line for its
/// Agent to read once it is reopened ([`tell_both`]). The turn it opens
/// keeps the labels of what came as its news, as an App's does (#3307), so
/// an Arc it wakes says which time, and their words, so the Person's Stop
/// of it ends those ([`stopped`], #4153).
fn came(
    tx: &mut Tx<'_>,
    by: Participant,
    whose: (ThreadId, Option<PersonId>),
    up: Vec<store::Wait>,
) -> Result<(), Error> {
    let (thread, person) = whose;
    if up.is_empty() {
        return Ok(());
    }
    let now = tx.now();
    let openers = store::latest_openers(tx.sql(), thread, IN_A_ROW)?;
    let shut = crate::marks::shut(tx.sql(), thread)?;
    let archived = !shut && store::archived(tx.sql(), thread)?.is_some();
    let quiet = stays(&openers, now) || archived || shut || told_waits(tx.sql(), thread, person)?;
    let (mut lines, mut ended) = (Vec::new(), Vec::new());
    let mut was_late = None;
    // In an Arc's chat the line of what opened a turn says when it did, so a
    // time set once is not said twice (#5644).
    let arc = store::thread(tx.sql(), thread)?.is_some_and(|task| task.kind == TaskKind::Arc);
    let mut dated = arc && !quiet;
    for (on, every, due, _) in up {
        dated &= every == 0;
        let line = match every {
            0 => {
                wait(tx, by, thread, (TIME, &on.subject, None), None)?;
                if archived {
                    continue;
                }
                format!("{}, and Banda waits on it no more.", on.label)
            }
            every => {
                let next = times::next(due, every, now);
                let on_it = (TIME, on.subject.as_str(), None);
                store::keep_wait(tx.sql(), thread, on_it, Some((every, next)), None, now)?;
                if quiet {
                    continue;
                }
                format!("{}; next at {}.", on.label, times::when(next))
            }
        };
        let was = (now - due > LATE).then(|| times::when(due));
        let late = was
            .as_ref()
            .map(|due| format!(" It was due at {due}: this machine slept, or Banda was off."))
            .unwrap_or_default();
        // A time set once is its own label: its moment is said already.
        was_late = was
            .map(|due| match every {
                0 => "It is late:".to_owned(),
                _ => format!("It was due at {due}, but"),
            })
            .or(was_late);
        lines.push(format!("{line}{late}"));
        ended.push((on.label, on.words, on.subject));
    }
    if lines.is_empty() {
        return Ok(());
    }
    let reads = format!("Your time came: {}", lines.join(" "));
    let meant = meant_each(
        ended
            .iter()
            .map(|(label, to, _)| (label.as_str(), to.as_deref())),
    );
    let ended = ended.into_iter();
    let (came, times): (Vec<String>, Vec<String>) =
        ended.map(|(label, _, subject)| (label, subject)).unzip();
    let labels = came.join(", ");
    let says = came_to_person(came, dated, was_late.as_deref());
    let news = Some((labels.as_str(), times));
    tell_both(tx, whose, &says, Some(&reads), None, &meant, news)
}

/// Tells `thread`'s Agent `says`: Banda's line in the Task, and a turn it
/// opens for it. While a told turn of theirs still waits, or once Banda opened
/// [`IN_A_ROW`] within a day, the line is only posted, for the Agent's
/// next prompt, and stays with its Person ([`stops`]).
/// Nothing in a Task that is not there. Banda's word of another
/// Project's Task goes so too (`sent::said`). It is `person`'s, whose turn
/// it is about; with none, theirs whose the Task is.
pub(crate) fn tell(
    tx: &mut Tx<'_>,
    whose: (ThreadId, Option<PersonId>),
    says: &str,
) -> Result<(), Error> {
    tell_both(tx, whose, says, None, None, "", None)
}

/// [`tell`], of news of a wait called `label`, and of the `times` that
/// came, by their words: the turn it opens keeps both, so the Person's
/// Stop of it ends those times ([`stopped`], #4153), and an Arc it wakes
/// says which news that turn was on, in the App's word or the time's and
/// none of the Task's (#3300). `heard` cuts an App's label.
/// News joined into a turn that waits leaves that turn's as it was.
/// Where `reads` is given, the Agent reads it in place of `says` (#4129,
/// #4581); a line of one Task says which, `task` (#4613). What its Agent
/// meant to do as the wait ended, `meant` ([`meant`]), is its own note:
/// it goes after the Agent's line whole, never the Person's (#4731). The
/// line is cut, never its words. The turn is `person`'s, whose wait it was;
/// with none, theirs whose the Task is (`starters::whose_turn`).
fn tell_both(
    tx: &mut Tx<'_>,
    (thread, person): (ThreadId, Option<PersonId>),
    says: &str,
    reads: Option<&str>,
    task: Option<ThreadId>,
    meant: &str,
    news: Option<(&str, Vec<String>)>,
) -> Result<(), Error> {
    let reads = (reads.is_some() || !meant.is_empty())
        .then(|| format!("{}{meant}", short(reads.unwrap_or(says))));
    let says = &short(says);
    let Some((_, agent)) = store::title_and_agent(tx.sql(), thread)? else {
        return Ok(());
    };
    if says.is_empty() {
        return Ok(());
    }
    // Banda's line is the Agent's to read, as a turn of its own is: no
    // one's message, so no one edits it or goes back to it.
    let by = Participant::Agent(agent);
    let openers = store::latest_openers(tx.sql(), thread, IN_A_ROW)?;
    // A closed Task runs nothing (#3425), nor does a side chat of it
    // (#5077): its Agent reads the line once it is reopened.
    if crate::marks::shut(tx.sql(), thread)? || told_waits(tx.sql(), thread, person)? {
        return put(tx, by, thread, says, reads, task);
    }
    if stays(&openers, tx.now()) {
        let stays = |says: &str| {
            format!(
                "{says} Banda told the Agent {IN_A_ROW} times in a row within a day: this one \
                 stays with you. The next goes to the Agent again a day after the first."
            )
        };
        let reads = reads.as_deref().map(stays);
        return put(tx, by, thread, &stays(says), reads, task);
    }
    let turn = store::Turn {
        news: news.as_ref().map(|(label, _)| (*label).to_owned()),
        times: news.map(|(_, times)| times).unwrap_or_default(),
        person,
        ..store::Turn::queued(thread, agent, ItemId::new(), Opener::Told)
    };
    let item = Item {
        id: turn.message,
        turn: None,
        author: by,
        at: tx.now(),
        body: Body::Notice {
            text: says.to_owned(),
            agent: reads.clone(),
            task,
        },
    };
    store::insert_item(tx.sql(), thread, &item, None)?;
    let posted = Fact::NoticePosted {
        item: item.id,
        turn: Some(turn.id),
        text: says.to_owned(),
        sub: None,
        agent: reads,
        task,
    };
    emit(tx, by, thread, &posted)?;
    writer::make(tx, by, &turn, Event::Queue, None).map(drop)
}

/// What a wait is called, as a turn and a wake keep it: one line
/// of [`TITLE`] characters, and `…` if it was cut.
pub(crate) fn label_of(news: &str) -> String {
    start(&one_line(news), TITLE)
}

/// Whether a turn Banda opened in `thread` for `person`, or, with none,
/// theirs whose the Task is, waits to run. One of another's is no place for
/// their news: it may end with them (#5369).
fn told_waits(sql: &Connection, thread: ThreadId, person: Option<PersonId>) -> Result<bool, Error> {
    let person = starters::or_began(sql, thread, person)?;
    for turn in store::queued(sql, thread)? {
        if turn.opener == Opener::Told {
            let whose = starters::whose_turn(sql, &turn)?;
            if starters::or_began(sql, thread, whose)? == person {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

/// The day in which Banda opens a Task no turn more for news, if it stopped
/// at its `latest`: it opened [`IN_A_ROW`] by telling its Agent news, with
/// none of another kind between, as its Person's word or a Task's message,
/// and all within that day. So a loop stops, and an Agent woken now and then
/// for years does not. Where that would be for less than an hour it does
/// not stop: a stop calls its Person. Nor by a first turn timed after the
/// others, on a machine whose clock is ahead (#5128). The one rule of the
/// bound, for what tells and what says so.
fn stops(latest: &[store::Opened]) -> Option<Range<i64>> {
    let mut row = latest.iter().take_while(|turn| turn.opener == Opener::Told);
    let first = row.nth(IN_A_ROW - 1)?.at;
    let until = first + times::DAY;
    (first..until - HOUR)
        .contains(&latest[0].at)
        .then_some(first..until)
}

/// Whether news at `at` is only posted, as [`stops`] says.
fn stays(latest: &[store::Opened], at: i64) -> bool {
    stops(latest).is_some_and(|day| day.contains(&at))
}

/// Whether `turn` ends [`IN_A_ROW`] turns within a day whose others were all
/// silent: that may be a loop no one sees, so this one comes to its Person
/// whatever it leaves them, and the count begins anew.
fn ends_silence(sql: &Connection, turn: TurnId) -> Result<bool, Error> {
    store::after_silence(sql, turn, IN_A_ROW - 1, times::DAY)
}

/// Whether `turn` may end with no word (#5390): it is offered that, and what
/// it says is held to it. No one waits for one: who opened it does not
/// ([`silence::may`]), nor its Person, who wrote into it or saw the one before
/// go wrong, nor another Task. And it neither ends a long silence nor is
/// the last Banda tells of news.
pub fn may_be_silent(sql: &Connection, turn: TurnId) -> Result<bool, Error> {
    let Some(turn) = store::turn(sql, turn)?.filter(|turn| silence::may(turn.opener)) else {
        return Ok(false);
    };
    let (thread, turn) = (turn.thread, turn.id);
    Ok(!store::person_joined(sql, thread, turn)?
        && !store::follows_failure(sql, thread, turn)?
        && !store::is_waited_on(sql, thread)?
        && stops(&store::latest_openers(sql, thread, IN_A_ROW)?).is_none()
        && !ends_silence(sql, turn)?)
}

/// `turn` of `thread` ended silent: the end of the one before it, which its
/// Person could not see as this one waited or ran, calls them from now on.
pub fn hand_back(sql: &Connection, thread: ThreadId, turn: TurnId, now: i64) -> Result<(), Error> {
    if let Some(before) = store::latest_told(sql, thread)?
        && before.turn != turn
        && store::hidden_by(sql, before.turn, turn)?
        && !into_wait(sql, before.turn)?
    {
        store::set_calls_from(sql, before.turn, now)?;
    }
    Ok(())
}

/// Whether `turn` calls no one as it ends: it left its Person nothing
/// ([`TurnView::silent`](crate::model::TurnView)), or went into a wait (ADR
/// 0168, decision 1). It did when its Person did not open it, or what its
/// Task waits on was set since it began, and the wait goes on: its Task
/// waits still, or a turn that is not its Person's waits behind it, as
/// the news that ends a wait does. It did not when its Person wrote into
/// it, or when it is the last of the [`IN_A_ROW`] turns Banda tells
/// without them ([`stops`]) or that were silent ([`ends_silence`]): that one
/// comes back to its Person.
/// The list says it of a Task's latest turn, and a turn's end says it.
pub fn into_wait(sql: &Connection, turn: TurnId) -> Result<bool, Error> {
    Ok(of_latest(sql, turn)?.0)
}

/// `thread`'s latest turn, past those that ended silent, if it went into a
/// wait ([`into_wait`]).
fn went_into_wait(sql: &Connection, thread: ThreadId) -> Result<Option<TurnId>, Error> {
    let Some(latest) = store::latest_told(sql, thread)? else {
        return Ok(None);
    };
    Ok(into_wait(sql, latest.turn)?.then_some(latest.turn))
}

/// What a list says of `turn`, a Task's latest: whether it went into a
/// wait ([`into_wait`]), and whether Banda tells its Task no news now
/// ([`stays`], `LatestTurn::quiet`). One read of its Task's openers says
/// both.
pub fn of_latest(sql: &Connection, turn: TurnId) -> Result<(bool, bool), Error> {
    let (thread, opener, waited, waits) = store::turn_waits(sql, turn)?;
    if opener.by_person() && !waited {
        return Ok((false, false));
    }
    let latest = store::latest_openers(sql, thread, IN_A_ROW)?;
    let quiet = stays(&latest, now_ms());
    let behind = latest
        .iter()
        .any(|turn| turn.state.queued() && !turn.opener.by_person());
    let into = (waits || behind || store::silent(sql, turn)?)
        && stops(&latest).is_none()
        && !ends_silence(sql, turn)?
        && !store::person_joined(sql, thread, turn)?;
    Ok((into, quiet))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::times::{DAY, MINUTE};

    /// A hundred turns, the newest first and at `at`, `apart` each, all
    /// opened to tell the Agent news.
    fn told(at: i64, apart: i64) -> Vec<store::Opened> {
        let turn = |n| store::Opened {
            opener: Opener::Told,
            state: TurnState::Done,
            at: at - n * apart,
        };
        (0..IN_A_ROW as i64).map(turn).collect()
    }

    #[test]
    fn only_a_hundred_turns_within_a_day_stop_the_news_and_for_that_day_alone() {
        let now = 100 * DAY;
        // A loop, a turn a minute: it stops until the first is a day old.
        let row = told(now, MINUTE);
        let first = row.last().unwrap().at;
        let until = first + DAY;
        assert_eq!(stops(&row), Some(first..until));
        assert!(stays(&row, now) && stays(&row, until - 1) && !stays(&row, until));
        // One less, or a turn of another kind among them, is no row.
        assert_eq!(stops(&row[1..]), None);
        let mut asked = told(now, MINUTE);
        asked[50].opener = Opener::Person;
        assert_eq!(stops(&asked), None);
        // Woken each day, or each half hour, it never stops.
        assert_eq!(stops(&told(now, DAY)), None);
        assert_eq!(stops(&told(now, HOUR / 2)), None);
        // Nor where the first is a day old within the hour.
        assert_eq!(stops(&told(now, DAY / IN_A_ROW as i64)), None);
        // Nor by turns of a machine whose clock was ahead: the first alone,
        // or all of them.
        let mut ahead = told(now, DAY);
        ahead.last_mut().unwrap().at = now + 30 * DAY;
        assert_eq!(stops(&ahead), None);
        assert!(!stays(&told(now + 30 * DAY, MINUTE), now));
    }

    #[test]
    fn the_person_reads_the_times_that_came_in_a_sentence_of_their_own() {
        let once = |dated| came_to_person(vec!["Dec 21, 09:00".into()], dated, None);
        assert_eq!(
            once(false),
            "The time this Agent waited for has come: Dec 21, 09:00."
        );
        assert_eq!(once(true), "The time this Agent waited for has come.");
        let late = came_to_person(vec!["Dec 21, 09:00".into()], true, Some("It is late:"));
        assert_eq!(
            late,
            "The time this Agent waited for has come: Dec 21, 09:00. It is late: this machine \
             was asleep or Banda was off."
        );
        let late = came_to_person(
            vec!["every 1 h".into()],
            false,
            Some("It was due at Dec 21, 08:00, but"),
        );
        assert_eq!(
            late,
            "The time this Agent waited for has come: every 1 h. It was due at Dec 21, 08:00, \
             but this machine was asleep or Banda was off."
        );
        let two = vec!["Dec 21, 09:00".into(), "every 1 h".into()];
        assert_eq!(
            came_to_person(two, false, Some("It is late:")),
            "The times this Agent waited for have come: Dec 21, 09:00 and every 1 h. At least \
             one was late: this machine was asleep or Banda was off."
        );
    }

    #[test]
    fn a_shared_wait_says_no_moment_that_a_look_moves() {
        let call = || WaitsOn {
            source: CALL.into(),
            subject: "prices.now {\"item\":\"gpu\"}".into(),
            ..Default::default()
        };
        let mut on = WaitsOn {
            looked: Some(3),
            changed: Some(2),
            ..call()
        };
        on.timed(60_000, 5, 1);
        assert_eq!(on.app.as_deref(), Some("prices"));
        assert_eq!(
            (on.next, on.looked, on.changed),
            (Some(5), Some(3), Some(2))
        );
        assert_eq!(on.silent_since, Some(3), "since it answered last");
        let shared = WaitsOn {
            every: Some(60_000),
            app: Some("prices".into()),
            changed: Some(2),
            silent_since: Some(3),
            ..call()
        };
        assert_eq!(on.shared(), shared);
        // A time's next moves as it comes, which its Task's list says.
        let mut time = WaitsOn {
            source: TIME.into(),
            ..Default::default()
        };
        time.timed(60_000, 5, 0);
        assert_eq!(time.clone().shared().next, Some(5));
        // Another wait's time is how long it lasts: no moment of it is said.
        let mut pull = WaitsOn::default();
        pull.timed(86_400_000, 9, 0);
        assert_eq!(pull, WaitsOn::default());
    }

    #[test]
    fn what_a_wait_was_on_is_said_as_its_person_knows_it() {
        let on = |source: &str, label: &str| WaitsOn {
            source: source.into(),
            subject: String::new(),
            label: label.into(),
            ..Default::default()
        };
        let names = |on: &[WaitsOn]| several(on.iter().map(called).collect());
        let pull = on("pulls", "#7");
        let task = on(TASK, "Fix \"Save\"");
        let other = on(TASK, ELSEWHERE);
        assert_eq!(names(&[other]), "a Task of another Project");
        // No character that turns the line's end around, or cuts it off.
        assert_eq!(titled("Fix\n\u{202e}the bar"), "\"Fix the bar\"");
        assert!(names(&[on("app", &"x".repeat(500))]).len() < 100);
        assert_eq!(names(&[pull.clone(), task]), "#7 and \"Fix \"Save\"\"");
        assert_eq!(names(&vec![pull; 5]), "#7, #7, #7 and 2 more");
    }

    #[test]
    fn a_move_takes_along_its_times_and_what_it_asked_of_tasks_alone() {
        let tables = store::THREAD_TABLES.iter();
        let (_, carried) = tables
            .clone()
            .find(|(table, _)| *table == "agents_waits")
            .unwrap();
        let [time, tasks, call] = TRAVEL;
        assert!(carried.contains(&format!("source IN ('{time}', '{tasks}', '{call}')")));
    }

    #[test]
    fn long_news_is_cut_to_one_short_line() {
        assert_eq!(short(" a\n b "), "a b");
        let cut = short(&"x".repeat(NEWS + 50));
        assert_eq!(cut.chars().count(), NEWS + 1);
        assert!(cut.ends_with('…'));
    }

    #[test]
    fn the_prompt_says_the_news_then_whose_words_they_are() {
        let said = prompt("Update on #7: 1 check failed on bbbbbbb: CI/e2e.");
        assert!(said.starts_with("Update on #7: 1 check failed on bbbbbbb: CI/e2e.\n\n"));
        assert!(said.contains("not your Person's"));
        assert!(said.contains("do not poll"));
    }
}
