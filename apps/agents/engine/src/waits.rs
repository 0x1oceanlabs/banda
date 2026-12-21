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
//!   ([`task_gone`], #2297).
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
//! ([`crate::elsewhere`], which calls [`on_a_task`] and
//! [`ended_elsewhere`]).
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
//! Banda bounds what it starts itself (decision 8): news that comes while
//! a turn it opened still waits joins it, as a quiet line its prompt
//! takes along; and after [`IN_A_ROW`] turns in a row that Banda opened,
//! with no other turn between, the news is only shown, and the Task is
//! the Person's again.

mod own;

pub use own::{Asked, WaitAsk, Waiting, owed, read, timed, worded};

use crate::model::{Body, Fact, Item, ItemId, Opener, ThreadId, TurnId, TurnState, WaitsOn, Wake};
use crate::notices::{post, put};
use crate::rules::Event;
use crate::rules::message::own_thread;
use crate::rules::title::{one_line, start};
use crate::rules::to_thread::IN_A_ROW;
use crate::{elsewhere, emit, laters, store, times, wakes, writer};
use banda_kernel::{AgentId, Error, Participant, Refusal, Tx, hidden};
use rusqlite::Connection;

/// How long a wait lasts with no news of its subject, in milliseconds:
/// a day (ADR 0168, decision 6).
pub const LASTS: i64 = 24 * HOUR;

/// An hour, in milliseconds.
const HOUR: i64 = 60 * 60 * 1000;

/// The longest a wait lasts where its App names a time: thirty days.
const LONGEST: i64 = 30 * LASTS;

/// How long news the Agent is told may be, in characters: a notice's
/// length, less the words that say one stays with the Person.
pub(crate) const NEWS: usize = 400;

/// What goes after the news in the Agent's prompt: whose words they are,
/// and what not to do about them (ADR 0159, decision 7).
const AFTER: &str = "This is Banda's message, not your Person's, and no decision of theirs, as \
     one to merge. A watch it is about stays on unless it says that watch ended: do not set it \
     again, do not poll for it and do not sleep in a loop. Do what this calls for in your Task, \
     or say that nothing is needed, and end your turn.";

/// The source of a wait on a Task of this Project: its subject is that
/// Task's ID.
pub const TASK: &str = "agents";

/// The source of a wait on a time, which no module can be called: its
/// subject is its words, as "at 09:00", its label its moment, its time
/// until that moment, and how long it lasts its period, none for one
/// that comes once.
pub const TIME: &str = "agents.time";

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
    on_a_task(tx, by, thread, on, to)?;
    store::goes_on(tx.sql(), on)
}

/// `thread`'s Agent waits for a turn of `on`, a Task of this Project or
/// of another, which keeps that it is watched and carries its news here;
/// what it means to do then, `to`, stays here.
pub fn on_a_task(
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

/// `thread` waits on `on`, a Task of another Project, no more, and is
/// told nothing: [`ended_elsewhere`] without its line, as no one watches
/// there and the refusal its Agent gets says so.
pub fn unwatched(
    tx: &mut Tx<'_>,
    by: Participant,
    thread: ThreadId,
    on: ThreadId,
) -> Result<(), Error> {
    wait(tx, by, thread, (TASK, &on.to_string(), None), None)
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
    keep(
        tx,
        by,
        thread,
        on,
        Some((time.every.unwrap_or(0), time.next)),
    )?;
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
/// Project as they do: each wait ends, of a fact and of a time, and its
/// Agent reads it in Banda's line, with no turn.
/// A Task that waits on nothing is refused, so the Person never thinks
/// something ended that was not there.
pub fn stop_waiting(tx: &mut Tx<'_>, by: Participant, thread: ThreadId) -> Result<(), Error> {
    let Some(agent) = store::agent_of(tx.sql(), thread)? else {
        return Err(Refusal::not_found("There is no such Task.").into());
    };
    let ended = off(tx, by, thread, |_| true)?;
    if ended.is_empty() {
        return Err(Refusal::invalid("This Task waits on nothing.").into());
    }
    let labels: Vec<&str> = ended.iter().map(|on| on.label.as_str()).collect();
    let says = format!("Stopped waiting on {}.", labels.join(", "));
    post(tx, Participant::Agent(agent), thread, &short(&says))
}

/// `by` stopped `turn`: the Person's Stop of a turn times opened ends
/// those times, which would open the next, by the words the turn keeps
/// of them ([`came`], #4153), and no other of the same label. The Stop
/// of their own turn ends none: they stopped their message, not the
/// clock; nor does the Stop of a turn other news opened, as an App's, or
/// a Task's end. One that came once ended as it came.
pub fn stopped(tx: &mut Tx<'_>, by: Participant, turn: &store::Turn) -> Result<(), Error> {
    if !matches!((by, turn.opener), (Participant::Person(_), Opener::Told)) {
        return Ok(());
    }
    let named = |on: &WaitsOn| on.source == TIME && turn.times.contains(&on.subject);
    off(tx, by, turn.thread, named).map(drop)
}

/// A turn of `on`, a Task of another Project, ended, or it went from
/// there, as `news` says; with none, its answer came by itself, or no
/// one watches there: `thread`, if it waits on it still, is told, and
/// waits on it no longer. Of a Task that is this Project's by
/// now, as one moved here, the word is late: its turns end here. An Arc
/// that pointed at the Question whose answer that turn took, `follows`, is
/// told though it waits on nothing, once for the turn (#4673).
pub fn ended_elsewhere(
    tx: &mut Tx<'_>,
    by: Participant,
    thread: ThreadId,
    on: ThreadId,
    news: Option<&str>,
    follows: Option<TurnId>,
) -> Result<(), Error> {
    if store::thread(tx.sql(), on)?.is_some() {
        return Ok(());
    }
    let first = match follows {
        Some(turn) => wakes::first_of_answer(tx, thread, on, turn)?,
        None => false,
    };
    let subject = on.to_string();
    let waiting = store::waiting(tx.sql(), TASK, &subject)?;
    let to = match waiting.into_iter().find(|(w, ..)| *w == thread) {
        Some((.., to)) => to,
        None if first => None,
        None => return Ok(()),
    };
    let meant = meant(None, to.as_deref());
    // Its answer came by itself, or what it replied is left out: what its
    // Agent meant to do is told still.
    let ended = format!("The watch on Task {on} ended.");
    if let Some(reads) = news.or((!meant.is_empty()).then_some(ended.as_str())) {
        // Its Person reads the same whatever came: what came is that
        // Project's word, or was left out.
        let says = of_task("ended its turn or left");
        tell_both(tx, thread, &says, Some(reads), Some(on), &meant, None)?;
    }
    wait(tx, by, thread, (TASK, &subject, None), None)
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
    let mut waiting = store::waiting(tx.sql(), TASK, &subject)?;
    let mut watching = store::take_watchers(tx.sql(), turn.thread)?;
    // The Arcs that follow its answer; another Project's are told from
    // the outbox as its watchers.
    let mut follows = Vec::new();
    for arc in store::take_followers(tx.sql(), turn)? {
        if store::thread(tx.sql(), arc.thread)?.is_none() {
            if !watching.contains(&arc) {
                watching.push(arc);
            }
            follows.push(arc);
        } else if wakes::first_of_answer(tx, arc.thread, turn.thread, turn.id)?
            && !waiting.iter().any(|(waiter, ..)| *waiter == arc.thread)
        {
            waiting.push((arc.thread, None, None));
        }
    }
    if waiting.is_empty() && watching.is_empty() {
        return Ok(());
    }
    let reply = store::last_reply(tx.sql(), turn.thread, turn.id, turn.agent)?;
    // Its reply is marked as its own, apart from Banda's words.
    let ended = match (state, reply) {
        (state, Some(reply)) if state.done() => format!("Its last reply: {reply}"),
        (state, reply) => crate::rules::to_thread::answer_of(state, reason, reply),
    };
    let title = store::title(tx.sql(), turn.thread)?.unwrap_or_default();
    // The watch's end goes first: a long reply is cut at its end.
    let ended_its_turn = watch_ended(&title, turn.thread, "ended its turn");
    let news = format!("{ended_its_turn} {ended}");
    let told = (of_task(crate::rules::to_thread::ended_how(state)), news);
    let answered = (
        of_task("answered it"),
        watch_ended(&title, turn.thread, "answered you"),
    );
    for (waiter, _, to) in waiting {
        let meant = meant(None, to.as_deref());
        // Its answer comes whole by itself; what its Agent meant to do is
        // told beside it.
        let answers = turn.answers() == Some(waiter);
        let (says, reads) = if answers { &answered } else { &told };
        if !answers || !meant.is_empty() {
            tell_both(
                tx,
                waiter,
                says,
                Some(reads),
                Some(turn.thread),
                &meant,
                None,
            )?;
        }
        wait(tx, by, waiter, (TASK, &subject, None), None)?;
    }
    let news = told.1;
    let asked = match turn.opener {
        Opener::Asked if !watching.is_empty() => {
            store::asker_of_turn(tx.sql(), turn.id)?.map(|asker| asker.place)
        }
        _ => None,
    };
    for watcher in watching {
        let news = (asked != Some(watcher)).then_some(news.as_str());
        let follows = follows.contains(&watcher).then_some(turn.id);
        elsewhere::end_watch(tx, turn.agent, turn.thread, watcher, news, follows)?;
    }
    Ok(())
}

/// `thread` goes from this Project, as `how` says, "was deleted" or where
/// it moved: the Tasks that wait on it are told so and wait no longer,
/// those of other Projects from the outbox. One its Person archived only
/// waits no longer: this is no reason to bring it back and run its Agent.
pub fn task_gone(
    tx: &mut Tx<'_>,
    by: Participant,
    thread: ThreadId,
    how: &str,
) -> Result<(), Error> {
    tasks_gone(tx, by, &[thread], how)
}

/// Threads that leave in one move tell those staying behind. A wait
/// between two moving Threads ends with the old Project's rows and
/// cannot start a turn in the middle of their own departure.
pub fn tasks_gone(
    tx: &mut Tx<'_>,
    by: Participant,
    threads: &[ThreadId],
    how: &str,
) -> Result<(), Error> {
    for &thread in threads {
        own_waits_end(tx, by, thread)?;
        tell_left(tx, by, thread, how, threads)?;
    }
    Ok(())
}

fn tell_left(
    tx: &mut Tx<'_>,
    by: Participant,
    thread: ThreadId,
    how: &str,
    leaving: &[ThreadId],
) -> Result<(), Error> {
    let subject = thread.to_string();
    let waiting = store::waiting(tx.sql(), TASK, &subject)?;
    let watching = store::take_watchers(tx.sql(), thread)?;
    if waiting.is_empty() && watching.is_empty() {
        return Ok(());
    }
    let title = store::title(tx.sql(), thread)?.unwrap_or_default();
    let news = watch_ended(&title, thread, how);
    // By its title, a Task of this Project its Person had: gone, the
    // window reads it no more.
    let says = format!("A Task this Agent waited on, {}, {how}.", titled(&title));
    for (waiter, _, to) in waiting {
        if leaving.contains(&waiter) {
            continue;
        }
        if store::archived(tx.sql(), waiter)?.is_none() {
            let meant = meant(None, to.as_deref());
            tell_both(tx, waiter, &says, Some(&news), None, &meant, None)?;
        }
        wait(tx, by, waiter, (TASK, &subject, None), None)?;
    }
    if let Some(agent) = store::agent_of(tx.sql(), thread)? {
        for watcher in watching {
            elsewhere::end_watch(tx, agent, thread, watcher, Some(&news), None)?;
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
    for on in waits.filter(|on| ![TASK, TIME].contains(&on.source.as_str())) {
        let (source, subject) = (on.source, on.subject);
        emit(tx, by, thread, &Fact::WaitEnded { source, subject })?;
    }
    Ok(())
}

/// What a Person reads where the wait on a Task ended as it did `what`:
/// a sentence of their own, read cold, where its Agent reads
/// [`watch_ended`]'s; the Task by its ID beside it, while it is there
/// (#4731).
fn of_task(what: &str) -> String {
    format!("A Task this Agent waited on {what}.")
}

/// Banda's words that the watch on `thread`, called `title`, ended, as it
/// did `what`.
fn watch_ended(title: &str, thread: ThreadId, what: &str) -> String {
    let title = title_quoted(title);
    format!("Task {title} ({thread}) {what}, and the watch on it ended with that.")
}

/// A Task's `title` as its Person reads it in a line: in quotes, one line
/// of [`TITLE`] characters, with none that does not show as itself.
fn titled(title: &str) -> String {
    let line = label_of(title);
    let shown: String = line.chars().filter(|&c| !hidden(c)).collect();
    format!("\"{shown}\"")
}

/// The same as an Agent reads it, no quote of its own ending it.
fn title_quoted(title: &str) -> String {
    crate::rules::prompt::quoted(&label_of(title))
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
            wait(tx, by, thread, (source, subject, label), lasts)
        }
        (_, None, Some(news)) => {
            store::renew_waits(tx.sql(), source, subject, tx.now())?;
            for (thread, label, to) in store::waiting(tx.sql(), source, subject)? {
                let meant = meant(None, to.as_deref());
                // An App's word is bounded here.
                let label = label.as_deref().map(label_of);
                let label = label.as_deref().map(|label| (label, Vec::new()));
                tell_both(tx, thread, news, None, None, &meant, label)?;
            }
            Ok(())
        }
        _ => Ok(()),
    }
}

/// Keeps that `thread` waits on `subject` of `source`'s facts, called
/// `label`, for `lasts` with no news, or no longer.
fn wait(
    tx: &mut Tx<'_>,
    by: Participant,
    thread: ThreadId,
    on: (&str, &str, Option<&str>),
    lasts: Option<i64>,
) -> Result<(), Error> {
    let now = tx.now();
    keep(
        tx,
        by,
        thread,
        on,
        lasts.map(|lasts| (lasts, now.saturating_add(lasts))),
    )
}

/// Keeps that `thread` waits on `subject` of `source`'s facts, called
/// `label`, as `ends` says, how long and until when, or no longer, and
/// says so: a wait each time it is asked for, so the App that asked has
/// it as it is kept, and its end once. Nothing in a Task that is not
/// there.
fn keep(
    tx: &mut Tx<'_>,
    by: Participant,
    thread: ThreadId,
    (source, subject, label): (&str, &str, Option<&str>),
    ends: Option<(i64, i64)>,
) -> Result<(), Error> {
    if store::thread(tx.sql(), thread)?.is_none() {
        return Ok(());
    }
    let (now, waits) = (tx.now(), ends.is_some());
    let went = match waits {
        true => None,
        false => went_into_wait(tx.sql(), thread)?,
    };
    if !store::keep_wait(tx.sql(), thread, (source, subject, label), ends, now)? && !waits {
        return Ok(());
    }
    // The wait its latest turn went into ended, and no turn is behind it:
    // that turn's end calls its Person from now on.
    if let Some(turn) = went
        && !into_wait(tx.sql(), turn)?
    {
        store::set_calls_from(tx.sql(), turn, now)?;
    }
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
    emit(tx, by, thread, &fact)?;
    // The last it waited on ended: put off by its Agent, it is its
    // Person's again; one its Person put off sleeps on, as a Person's
    // Later is stronger than an Agent's (ADR 0159, decision 8).
    if !waits && store::waits(tx.sql(), thread)?.is_empty() {
        laters::wake_each(tx, by, (thread, None), Wake::Waited)?;
    }
    Ok(())
}

/// The time of some of `thread`'s waits is up with no news (ADR 0168,
/// decision 6): each ends, and its Agent is told so, once for them all.
/// With nothing more to wait on, it is to report to its Person, and that
/// turn calls them as any other. With none whose time is up, as when
/// news came meanwhile: nothing. A wait on a time whose moment came is
/// told apart ([`came`]).
pub fn overdue(tx: &mut Tx<'_>, thread: ThreadId) -> Result<(), Error> {
    let up = store::waits_up(tx.sql(), thread, tx.now())?;
    let (came_now, up): (Vec<_>, Vec<_>) = up.into_iter().partition(|(on, ..)| on.source == TIME);
    let Some((_, agent)) = store::title_and_agent(tx.sql(), thread)? else {
        return Ok(());
    };
    came(tx, Participant::Agent(agent), thread, came_now)?;
    let Some(lasted) = up.iter().map(|&(_, lasted, ..)| lasted).max() else {
        return Ok(());
    };
    for (on, ..) in &up {
        let ends = (on.source.as_str(), on.subject.as_str(), None);
        wait(tx, Participant::Agent(agent), thread, ends, None)?;
    }
    let rest = match store::waits(tx.sql(), thread)?.is_empty() {
        true => {
            "Your Task waits on nothing more: tell your Person where things stand, what was \
             done and what you need of them."
        }
        false => "Your Task still waits on the rest.",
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
    tell_both(tx, thread, &says, Some(&news), task, &meant, None)
}

/// What a wait is on, as its Person knows it: a Task of this Project by
/// its title in quotes, one of another as [`ELSEWHERE`] says, and else
/// what its App calls it.
fn called(on: &WaitsOn) -> String {
    match on.source == TASK && on.label != ELSEWHERE {
        true => titled(&on.label),
        false => label_of(&on.label),
    }
}

/// `names` as a Person reads them in a line, "a, b and c": three at most,
/// and how many more, so what the line says after them is not cut.
fn several(mut names: Vec<String>) -> String {
    const NAMED: usize = 3;
    let more = names.len().saturating_sub(NAMED);
    if more > 0 {
        names.truncate(NAMED);
        names.push(format!("{more} more"));
    }
    let last = names.pop().unwrap_or_default();
    match names.is_empty() {
        true => last,
        false => format!("{} and {last}", names.join(", ")),
    }
}

/// [`tell`], of a wake no one asked for, for an Arc whose Person bounds
/// the turns Banda opens for it a day (`[arc] turns-a-day`, ADR 0185,
/// decision 8): once Banda opened `bound` of its turns since this
/// machine's midnight, those of the Arc's own waits among them, the line
/// is only posted, for the Agent's next turn. News the Arc waits on
/// asked for its turn, as its Person's message does: it counts, and is
/// not held. With no bound, as [`tell`]. The Person reads `says`, the
/// Agent `reads` (#4581); a line of one Task says which, `task` (#4613).
pub(crate) fn tell_within(
    tx: &mut Tx<'_>,
    thread: ThreadId,
    (says, reads): (&str, &str),
    task: Option<ThreadId>,
    bound: Option<u32>,
) -> Result<(), Error> {
    let most = match bound {
        Some(most) if store::told_since(tx.sql(), thread, midnight(tx.now()))? >= most => most,
        _ => return tell_both(tx, thread, says, Some(reads), task, "", None),
    };
    let Some((_, by)) = store::title_and_agent(tx.sql(), thread)? else {
        return Ok(());
    };
    let held = |line: &str, whom: &str| {
        format!(
            "{} It waits: Banda opened as many turns of this Arc today as {whom} ({most}).",
            short(line)
        )
    };
    let (says, reads) = (held(says, "you let it"), held(reads, "its Person lets it"));
    put(tx, Participant::Agent(by), thread, &says, Some(reads), task)
}

/// When `now`'s day began on this machine's clock, both in ms: its
/// midnight, or the hour after where a change of time skipped it
/// ([`times::local`]); a day before `now` where its clock knows neither.
fn midnight(now: i64) -> i64 {
    use chrono::{Local, NaiveTime, TimeZone};
    let day = Local.timestamp_millis_opt(now).single();
    let began = day.and_then(|at| times::local(&Local, at.date_naive().and_time(NaiveTime::MIN)));
    began.unwrap_or(now - LASTS)
}

/// The moments of `thread`'s waits on a time came, each as `due` at
/// first, `every` so long or once: its Agent is told, once for them all,
/// that they came, and how late where the machine slept. One that comes
/// again moves to its next moment after now, those missed skipped; one
/// that came once ends. A moment that comes again while a turn Banda
/// opened still waits is no news: that turn runs anyway, so it only
/// moves on, and a short period opens no line on each moment; so too
/// once Banda opened [`IN_A_ROW`], until its Person writes. A Task in
/// Archive is told nothing: what comes again waits, and what came once
/// ends. The turn it opens keeps the labels of what came as its news,
/// as an App's does (#3307), so an Arc it wakes says which time, and
/// their words, so the Person's Stop of it ends those ([`stopped`],
/// #4153).
fn came(
    tx: &mut Tx<'_>,
    by: Participant,
    thread: ThreadId,
    up: Vec<store::Wait>,
) -> Result<(), Error> {
    if up.is_empty() {
        return Ok(());
    }
    let now = tx.now();
    let openers = store::latest_openers(tx.sql(), thread, IN_A_ROW)?;
    let archived = store::archived(tx.sql(), thread)?.is_some();
    let quiet = told_waits(&openers) || stays(&openers) || archived;
    let (mut lines, mut ended) = (Vec::new(), Vec::new());
    let mut was_late = None;
    for (on, every, due) in up {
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
                store::keep_wait(tx.sql(), thread, on_it, Some((every, next)), now)?;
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
    let says = came_to_person(came, was_late.as_deref());
    let news = Some((labels.as_str(), times));
    tell_both(tx, thread, &says, Some(&reads), None, &meant, news)
}

/// What a Person reads as the times an Agent waited for came, by their
/// `labels` (#4743), and that it `was_late`, in the words that open it.
fn came_to_person(labels: Vec<String>, was_late: Option<&str>) -> String {
    let off = "this machine was asleep or Banda was off.";
    let (many, labels) = (labels.len() > 1, several(labels));
    let came = match many {
        true => format!("The times this Agent waited for have come: {labels}."),
        false => format!("The time this Agent waited for has come: {labels}."),
    };
    match was_late {
        None => came,
        Some(_) if many => format!("{came} At least one was late: {off}"),
        Some(late) => format!("{came} {late} {off}"),
    }
}

/// Tells `thread`'s Agent `says`: Banda's line in the Task, and a turn it
/// opens for it. While a told turn still waits, or once Banda opened
/// [`IN_A_ROW`], the line is only posted, for the Agent's next prompt.
/// Nothing in a Task that is not there. Banda's word of another
/// Project's Task goes so too (`sent::said`).
pub(crate) fn tell(tx: &mut Tx<'_>, thread: ThreadId, says: &str) -> Result<(), Error> {
    tell_both(tx, thread, says, None, None, "", None)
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
/// line is cut, never its words.
fn tell_both(
    tx: &mut Tx<'_>,
    thread: ThreadId,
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
    if told_waits(&openers) {
        return put(tx, by, thread, says, reads, task);
    }
    if stays(&openers) {
        let stays = |says: &str| {
            format!(
                "{says} Banda told the Agent {IN_A_ROW} times in a row: this one stays with you."
            )
        };
        let reads = reads.as_deref().map(stays);
        return put(tx, by, thread, &stays(says), reads, task);
    }
    let turn = store::Turn {
        news: news.as_ref().map(|(label, _)| (*label).to_owned()),
        times: news.map(|(_, times)| times).unwrap_or_default(),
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

/// Whether a turn Banda opened among a Task's `latest` waits to run.
fn told_waits(latest: &[(Opener, TurnState)]) -> bool {
    latest
        .iter()
        .any(|&(opener, state)| opener == Opener::Told && state.queued())
}

/// Whether Banda opens a Task no turn more for news: it opened its
/// `latest` [`IN_A_ROW`] by telling its Agent news, and only posts the
/// next until a turn of another kind comes, as its Person's word or a
/// Task's message. The one rule of the bound, for what tells and what
/// says so.
fn stays(latest: &[(Opener, TurnState)]) -> bool {
    told_in_a_row(latest) >= IN_A_ROW
}

/// How many of a Task's `latest` turns, the newest first, Banda opened
/// in a row by telling its Agent news.
fn told_in_a_row(latest: &[(Opener, TurnState)]) -> usize {
    let told = latest
        .iter()
        .take_while(|&&(opener, _)| opener == Opener::Told);
    told.count()
}

/// Whether `turn` went into a wait, and so calls no one as it ends (ADR
/// 0168, decision 1). It did when its Person did not open it, or what its
/// Task waits on was set since it began, and the wait goes on: its Task
/// waits still, or a turn that is not its Person's waits behind it, as
/// the news that ends a wait does. It did not when its Person wrote into
/// it, or when it is the last of the [`IN_A_ROW`] turns Banda tells
/// without them: that one comes back to its Person.
/// The list says it of a Task's latest turn, and a turn's end says it.
pub fn into_wait(sql: &Connection, turn: TurnId) -> Result<bool, Error> {
    Ok(of_latest(sql, turn)?.0)
}

/// `thread`'s latest turn, if it went into a wait ([`into_wait`]).
fn went_into_wait(sql: &Connection, thread: ThreadId) -> Result<Option<TurnId>, Error> {
    let Some(latest) = store::last_begun(sql, thread)? else {
        return Ok(None);
    };
    Ok(into_wait(sql, latest.turn)?.then_some(latest.turn))
}

/// What a list says of `turn`, a Task's latest: whether it went into a
/// wait ([`into_wait`]), and whether it is the last of the [`IN_A_ROW`]
/// Banda tells in a row, so its Task is quiet until another writes
/// (`LatestTurn::quiet`). One read of its Task's openers says both.
pub fn of_latest(sql: &Connection, turn: TurnId) -> Result<(bool, bool), Error> {
    let (thread, opener, waited, waits) = store::turn_waits(sql, turn)?;
    if opener.by_person() && !waited {
        return Ok((false, false));
    }
    let latest = store::latest_openers(sql, thread, IN_A_ROW)?;
    let quiet = stays(&latest);
    let behind = latest
        .iter()
        .any(|&(opener, state)| state.queued() && !opener.by_person());
    if !(waits || behind) || quiet {
        return Ok((false, quiet));
    }
    Ok((!store::person_joined(sql, thread, turn)?, false))
}

/// `says` as one line of [`NEWS`] characters at most, cut with "…": news
/// too long to tell whole is told short, never dropped.
fn short(says: &str) -> String {
    start(&one_line(says), NEWS)
}

/// [`meant`] of each wait that `ended` at once, by its label and words:
/// by its label where more than one did.
fn meant_each<'a>(ended: impl ExactSizeIterator<Item = (&'a str, Option<&'a str>)>) -> String {
    let many = ended.len() > 1;
    ended
        .map(|(label, to)| meant(many.then_some(label), to))
        .collect()
}

/// What an Agent meant to do as its wait called `label` ended, in its
/// words `to` (#3446), as a sentence [`tell_both`] says after the
/// Agent's line alone (#4731): by its label where more than one ended at
/// once; nothing with no words.
fn meant(label: Option<&str>, to: Option<&str>) -> String {
    let Some(to) = to else {
        return String::new();
    };
    let stop = if to.ends_with(['.', '!', '?', '…']) {
        ""
    } else {
        "."
    };
    match label {
        Some(label) => format!(" On {label}, you meant to: {to}{stop}"),
        None => format!(" You meant to: {to}{stop}"),
    }
}

/// What the Harness reads for the line `says` of a turn Banda opened.
pub fn prompt(says: &str) -> String {
    format!("{says}\n\n{AFTER}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_person_reads_the_times_that_came_in_a_sentence_of_their_own() {
        let once = came_to_person(vec!["Dec 21, 09:00".into()], None);
        assert_eq!(
            once,
            "The time this Agent waited for has come: Dec 21, 09:00."
        );
        let late = came_to_person(
            vec!["every 1 h".into()],
            Some("It was due at Dec 21, 08:00, but"),
        );
        assert_eq!(
            late,
            "The time this Agent waited for has come: every 1 h. It was due at Dec 21, 08:00, \
             but this machine was asleep or Banda was off."
        );
        let two = vec!["Dec 21, 09:00".into(), "every 1 h".into()];
        assert_eq!(
            came_to_person(two, Some("It is late:")),
            "The times this Agent waited for have come: Dec 21, 09:00 and every 1 h. At least \
             one was late: this machine was asleep or Banda was off."
        );
    }

    #[test]
    fn what_a_wait_was_on_is_said_as_its_person_knows_it() {
        let on = |source: &str, label: &str| WaitsOn {
            source: source.into(),
            subject: String::new(),
            label: label.into(),
            since: 0,
            words: None,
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
    fn a_move_takes_along_its_times_alone_by_their_source() {
        let tables = store::THREAD_TABLES.iter();
        let (_, carried) = tables
            .clone()
            .find(|(table, _)| *table == "agents_waits")
            .unwrap();
        assert!(carried.contains(&format!("source = '{TIME}'")));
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
