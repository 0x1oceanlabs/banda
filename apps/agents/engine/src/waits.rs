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

use crate::model::{Body, Fact, Item, ItemId, Opener, ThreadId, TurnId, TurnState, WaitsOn, Wake};
use crate::notices::{post, put};
use crate::rules::Event;
use crate::rules::message::own_thread;
use crate::rules::title::{a_line, one_line, start};
use crate::rules::to_thread::IN_A_ROW;
use crate::{elsewhere, emit, laters, store, times, writer};
use banda_kernel::{AgentId, Call, Error, Participant, ProjectId, Refusal, Tx};
use rusqlite::Connection;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// How long a wait lasts with no news of its subject, in milliseconds:
/// a day (ADR 0168, decision 6).
pub const LASTS: i64 = 24 * HOUR;

/// An hour, in milliseconds.
const HOUR: i64 = 60 * 60 * 1000;

/// The longest a wait lasts where its App names a time: thirty days.
const LONGEST: i64 = 30 * LASTS;

/// How long news the Agent is told may be, in characters: a notice's
/// length, less the words that say one stays with the Person.
const NEWS: usize = 400;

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

/// `agent`'s own Task's waits, with its words (#3446): what an Agent
/// reads again after a summary of its conversation lost them.
pub async fn read(call: &Call, agent: AgentId) -> Result<Waiting, Refusal> {
    let waits = call.project().read(move |sql| {
        let thread = own_thread(store::thread_of(sql, agent)?)?;
        own(sql, thread)
    });
    Ok(Waiting {
        goes_on: false,
        at: None,
        waits: Some(waits.await?),
    })
}

/// `thread`'s waits, as its own Agent reads them.
fn own(sql: &Connection, thread: ThreadId) -> Result<Vec<OwnWait>, Error> {
    let waits = store::waits_up(sql, thread, i64::MAX)?.into_iter();
    let own = waits.map(|(on, _, until, to)| OwnWait {
        on: on.label,
        to,
        since: times::whole(on.since),
        ends: times::whole(until),
    });
    Ok(own.collect())
}

/// Sets what `agent` means to do, `to`, on the wait its own Task has that
/// is called `on`, as [`read`] names it, or whose subject that is, as a
/// pull request's address; with none, its words go. Answers the Task's
/// waits as they are then. It sets and ends no wait.
pub async fn worded(
    call: &Call,
    agent: AgentId,
    on: String,
    to: Option<String>,
) -> Result<Waiting, Refusal> {
    let waits = call.command(move |tx| {
        let thread = own_thread(store::thread_of(tx.sql(), agent)?)?;
        let all = store::waits(tx.sql(), thread)?;
        let mut named = all.iter().filter(|w| w.label == on || w.subject == on);
        let wait = match (named.next(), named.next()) {
            (Some(wait), None) => wait,
            (Some(_), Some(_)) => {
                return Err(Refusal::invalid(
                    "More than one of your Task's waits is called so: give its address in `on`.",
                )
                .into());
            }
            (None, _) => {
                let labels: Vec<&str> = all.iter().map(|w| w.label.as_str()).collect();
                return Err(Refusal::not_found(match labels.is_empty() {
                    true => "Your Task waits on nothing.".to_owned(),
                    false => format!(
                        "No wait of your Task is called so. It waits on: {}.",
                        labels.join(", ")
                    ),
                })
                .into());
            }
        };
        store::keep_words(
            tx.sql(),
            thread,
            (&wait.source, &wait.subject),
            to.as_deref(),
        )?;
        own(tx.sql(), thread)
    });
    Ok(Waiting {
        goes_on: false,
        at: None,
        waits: Some(waits.await?),
    })
}

/// What `wait` is asked.
#[derive(Deserialize, TS, JsonSchema)]
#[ts(export_to = "agents/")]
pub struct WaitAsk {
    /// The Task, as `tasks` lists it.
    #[serde(default, rename = "task", alias = "thread")]
    #[ts(optional, rename = "thread")]
    pub thread: Option<ThreadId>,
    /// Its Project, as `tasks` names it.
    #[serde(default)]
    #[ts(optional = nullable)]
    pub project: Option<ProjectId>,
    /// Or a moment: `09:00`, `2026-12-14 09:00` (this machine's time), or
    /// RFC 3339.
    #[serde(default)]
    #[ts(optional)]
    at: Option<String>,
    /// Or a while: `30m`, `2h`.
    #[serde(default)]
    #[ts(optional)]
    after: Option<String>,
    /// Then again each: `1d`.
    #[serde(default)]
    #[ts(optional)]
    every: Option<String>,
    /// Ends your times.
    #[serde(default)]
    #[ts(as = "Option<bool>", optional)]
    off: bool,
    /// Or a wait you have, as `#42`, to set its `to`.
    #[serde(default)]
    #[ts(optional)]
    on: Option<String>,
    /// What you'll do then, told back: one line, 200 chars at most.
    #[serde(default)]
    #[ts(optional)]
    to: Option<String>,
}

/// What `wait` asks, of the five it may.
pub enum Asked {
    /// A turn of that Task, of that Project or this one, and what its
    /// Agent means to do as it ends.
    Task(Option<ProjectId>, ThreadId, Option<String>),
    /// A time, and what its Agent means to do then, or with none, `off`:
    /// no time more.
    Time(Option<(times::Time, Option<String>)>),
    /// A wait its Task has, by its name, and the words it takes, or none.
    On(String, Option<String>),
    /// Nothing: what its Task waits on (#3446).
    Read,
}

/// How long the words of a wait may be, in characters (#3446).
const TO: usize = 200;

impl WaitAsk {
    /// What it asks at `now`: a Task, a time, or `off` alone; anything
    /// else is refused.
    pub fn asked(self, now: i64) -> Result<Asked, Refusal> {
        let Self {
            thread,
            project,
            at,
            after,
            every,
            off,
            on,
            to,
        } = self;
        // A field a Harness sends blank is none.
        let given = |text: Option<String>| text.filter(|text| !text.trim().is_empty());
        let (at, after, every) = (given(at), given(after), given(every));
        let (on, to) = (given(on), given(to));
        let to = (to.map(|to| a_line(&to, TO, "wait's `to`").map(one_line))).transpose()?;
        let timed = at.is_some() || after.is_some() || every.is_some();
        if let Some(on) = on {
            return match (thread, project, timed, off) {
                (None, None, false, false) => Ok(Asked::On(on.trim().to_owned(), to)),
                _ => Err(misasked()),
            };
        }
        match (thread, project, timed, off) {
            (Some(thread), project, false, false) => Ok(Asked::Task(project, thread, to)),
            (None, None, true, false) => {
                let (at, after, every) = (at.as_deref(), after.as_deref(), every.as_deref());
                Ok(Asked::Time(Some((
                    times::asked(now, at, after, every)?,
                    to,
                ))))
            }
            (None, None, false, true) if to.is_none() => Ok(Asked::Time(None)),
            (None, None, false, false) if to.is_none() => Ok(Asked::Read),
            _ => Err(misasked()),
        }
    }
}

/// What [`WaitAsk::asked`] says of what asks for none of the five.
fn misasked() -> Refusal {
    Refusal::invalid(
        "Give `task`, a time (`at`, `after`, `every`) or `on`, a wait you have, each with `to` \
         or not; `off` alone; or nothing, to read your waits.",
    )
}

/// What `wait` answers.
#[derive(Deserialize, Serialize, TS)]
#[ts(export_to = "agents/")]
pub struct Waiting {
    /// A turn of that Task runs or is queued now.
    pub goes_on: bool,
    /// When Banda tells you of a time, this machine's local one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub at: Option<String>,
    /// Asked nothing, or `on`: what your Task waits on, the first set first.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub waits: Option<Vec<OwnWait>>,
}

/// One wait of an Agent's own Task, as `wait` with nothing asked reads it
/// (#3446): never a card's or a list's, as its words are its Task's alone.
#[derive(Deserialize, Serialize, TS)]
#[ts(export_to = "agents/")]
pub struct OwnWait {
    /// What it is on, as the Task shows it: "#595", "09:00 every day", a
    /// Task's title.
    pub on: String,
    /// What you meant to do as it ends, in your words.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub to: Option<String>,
    /// When it was set, this machine's local time.
    pub since: String,
    /// When it ends with no news, or a time comes: this machine's local
    /// time.
    pub ends: String,
}

/// `agent` waits on `time` for its own Task, or with none on no time
/// more (#3300).
pub async fn timed(
    call: &Call,
    agent: AgentId,
    time: Option<(times::Time, Option<String>)>,
) -> Result<Waiting, Refusal> {
    let by = call.participant();
    let at = call.command(move |tx| on_time(tx, by, agent, time));
    Ok(Waiting {
        goes_on: false,
        at: at.await?,
        waits: None,
    })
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

/// `by` stopped `turn`: the Person's Stop of a turn a time opened ends
/// that time, which would open the next; the turn keeps its label as
/// news ([`came`]). The Stop of their own turn ends none: they stopped
/// their message, not the clock; nor does the Stop of a turn other news
/// opened, as an App's, or a Task's end. One that came once ended as it
/// came, so the labels matched are of times that come again, none of
/// which has ", " in it.
pub fn stopped(tx: &mut Tx<'_>, by: Participant, turn: &store::Turn) -> Result<(), Error> {
    if !matches!((by, turn.opener), (Participant::Person(_), Opener::Told)) {
        return Ok(());
    }
    let news = "SELECT news FROM agents_turns WHERE id = ?1";
    let news: Option<String> = tx.sql().query_row(news, [turn.id], |row| row.get(0))?;
    let Some(news) = news else {
        return Ok(());
    };
    let named = |on: &WaitsOn| on.source == TIME && news.split(", ").any(|l| l == on.label);
    off(tx, by, turn.thread, named).map(drop)
}

/// A turn of `on`, a Task of another Project, ended, or it went from
/// there, as `news` says; with none, its answer came by itself, or no
/// one watches there: `thread`, if it waits on it still, is told, and
/// waits on it no longer. Of a Task that is this Project's by
/// now, as one moved here, the word is late: its turns end here.
pub fn ended_elsewhere(
    tx: &mut Tx<'_>,
    by: Participant,
    thread: ThreadId,
    on: ThreadId,
    news: Option<&str>,
) -> Result<(), Error> {
    if store::thread(tx.sql(), on)?.is_some() {
        return Ok(());
    }
    let subject = on.to_string();
    let waiting = store::waiting(tx.sql(), TASK, &subject)?;
    let Some((.., to)) = waiting.into_iter().find(|(w, ..)| *w == thread) else {
        return Ok(());
    };
    let meant = meant(None, to.as_deref());
    match news {
        Some(news) => tell_news(tx, thread, news, &meant, None)?,
        // Its answer came by itself, or what it replied is left out: what
        // its Agent meant to do is told still.
        None if !meant.is_empty() => {
            let ended = format!("The watch on Task {on} ended.");
            tell_news(tx, thread, &ended, &meant, None)?;
        }
        None => {}
    }
    wait(tx, by, thread, (TASK, &subject, None), None)
}

/// `turn`, which ran, ended in `state`, for `reason`: each Task that
/// waits on its Task is told how, with its last reply, once, and waits on
/// it no longer. A message taken back or stopped before its turn began
/// ended no turn, and is the writer's to leave out. The Task that asked
/// for this turn gets its answer whole by itself, so its wait only ends.
/// Those of other Projects are told from the outbox.
pub fn turn_ended(
    tx: &mut Tx<'_>,
    by: Participant,
    turn: &store::Turn,
    state: TurnState,
    reason: Option<&str>,
) -> Result<(), Error> {
    let subject = turn.thread.to_string();
    let waiting = store::waiting(tx.sql(), TASK, &subject)?;
    let watching = store::take_watchers(tx.sql(), turn.thread)?;
    if waiting.is_empty() && watching.is_empty() {
        return Ok(());
    }
    let reply = store::last_reply(tx.sql(), turn.thread, turn.id, turn.agent)?;
    // Its reply is marked as its own, apart from Banda's words.
    let ended = match (state, reply) {
        (TurnState::Done, Some(reply)) => format!("Its last reply: {reply}"),
        (state, reply) => crate::rules::to_thread::answer_of(state, reason, reply),
    };
    // The watch's end goes first: a long reply is cut at its end.
    let news = format!(
        "{} {ended}",
        watch_ended(tx, turn.thread, "ended its turn")?
    );
    for (waiter, _, to) in waiting {
        let meant = meant(None, to.as_deref());
        match turn.answers() == Some(waiter) {
            false => tell_news(tx, waiter, &news, &meant, None)?,
            // Its answer comes whole by itself; what its Agent meant to do
            // is told beside it.
            true if !meant.is_empty() => {
                let answered = watch_ended(tx, turn.thread, "answered you")?;
                tell_news(tx, waiter, &answered, &meant, None)?;
            }
            true => {}
        }
        wait(tx, by, waiter, (TASK, &subject, None), None)?;
    }
    let asked = match turn.opener {
        Opener::Asked if !watching.is_empty() => {
            store::asker_of_turn(tx.sql(), turn.id)?.map(|asker| asker.place)
        }
        _ => None,
    };
    for watcher in watching {
        let news = (asked != Some(watcher)).then_some(news.as_str());
        elsewhere::end_watch(tx, turn.agent, turn.thread, watcher, news)?;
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
    let subject = thread.to_string();
    let waiting = store::waiting(tx.sql(), TASK, &subject)?;
    let watching = store::take_watchers(tx.sql(), thread)?;
    if waiting.is_empty() && watching.is_empty() {
        return Ok(());
    }
    let news = watch_ended(tx, thread, how)?;
    for (waiter, _, to) in waiting {
        if store::archived(tx.sql(), waiter)?.is_none() {
            tell_news(tx, waiter, &news, &meant(None, to.as_deref()), None)?;
        }
        wait(tx, by, waiter, (TASK, &subject, None), None)?;
    }
    if let Some(agent) = store::agent_of(tx.sql(), thread)? {
        for watcher in watching {
            elsewhere::end_watch(tx, agent, thread, watcher, Some(&news))?;
        }
    }
    Ok(())
}

/// Banda's words that the watch on `thread` ended, as it did `what`.
fn watch_ended(tx: &Tx<'_>, thread: ThreadId, what: &str) -> Result<String, Error> {
    let title = store::title(tx.sql(), thread)?.unwrap_or_default();
    let title = start(&one_line(&title), TITLE);
    Ok(format!(
        "Task \"{title}\" ({thread}) {what}, and the watch on it ended with that."
    ))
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
                tell_news(tx, thread, news, &meant, label.as_deref())?;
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
    if !store::keep_wait(tx.sql(), thread, (source, subject, label), ends, now)? && !waits {
        return Ok(());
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
        laters::wake_each(tx, by, thread, Wake::Waited)?;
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
    let meant = meant_each(
        up.iter()
            .map(|(on, .., to)| (on.label.as_str(), to.as_deref())),
    );
    let news = format!(
        "No news of {labels} for {hours} h: Banda no longer watches it for your Task. {rest}"
    );
    tell_news(tx, thread, &news, &meant, None)
}

/// [`tell`], of a wake no one asked for, for an Arc whose Person bounds
/// the turns Banda opens for it a day (`[arc] turns-a-day`, ADR 0185,
/// decision 8): once Banda opened `bound` of its turns since this
/// machine's midnight, those of the Arc's own waits among them, the line
/// is only posted, for the Agent's next turn. News the Arc waits on
/// asked for its turn, as its Person's message does: it counts, and is
/// not held. With no bound, as [`tell`].
pub(crate) fn tell_within(
    tx: &mut Tx<'_>,
    thread: ThreadId,
    says: &str,
    bound: Option<u32>,
) -> Result<(), Error> {
    let Some(most) = bound else {
        return tell(tx, thread, says);
    };
    // One taken back before it ran opened nothing.
    let told = "SELECT COUNT(*) FROM agents_turns WHERE thread = ?1 AND opener = ?2
                AND created_at >= ?3 AND state <> ?4";
    let (told_by, since) = (store::word(Opener::Told), midnight(tx.now()));
    let withdrawn = store::word(TurnState::Withdrawn);
    let today: u32 = (tx.sql()).query_row(
        told,
        rusqlite::params![thread, told_by, since, withdrawn],
        |row| row.get(0),
    )?;
    if today < most {
        return tell(tx, thread, says);
    }
    let Some((_, agent)) = store::title_and_agent(tx.sql(), thread)? else {
        return Ok(());
    };
    let held = format!(
        "{} It waits: Banda opened as many turns of this Arc today as its Person lets it ({most}).",
        short(says)
    );
    post(tx, Participant::Agent(agent), thread, &held)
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
/// as an App's does (#3307): an Arc it wakes says which time, and the
/// Person's Stop of it ends those ([`stopped`]).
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
    for (on, every, due, to) in up {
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
        let late = match now - due > LATE {
            true => format!(
                " It was due at {}: this machine slept, or Banda was off.",
                times::when(due)
            ),
            false => String::new(),
        };
        lines.push(format!("{line}{late}"));
        ended.push((on.label, to));
    }
    if lines.is_empty() {
        return Ok(());
    }
    let says = format!("Your time came: {}", lines.join(" "));
    let labels: Vec<&str> = ended.iter().map(|(label, _)| label.as_str()).collect();
    let meant = meant_each(
        ended
            .iter()
            .map(|(label, to)| (label.as_str(), to.as_deref())),
    );
    tell_news(tx, thread, &says, &meant, Some(&labels.join(", ")))
}

/// Tells `thread`'s Agent `says`: Banda's line in the Task, and a turn it
/// opens for it. While a told turn still waits, or once Banda opened
/// [`IN_A_ROW`], the line is only posted, for the Agent's next prompt.
/// Nothing in a Task that is not there. Banda's word of another
/// Project's Task goes so too (`sent::said`).
pub(crate) fn tell(tx: &mut Tx<'_>, thread: ThreadId, says: &str) -> Result<(), Error> {
    tell_news(tx, thread, says, "", None)
}

/// [`tell`], of news of a wait called `label`, an App's or a time's: the
/// turn it opens keeps that label, cut to [`TITLE`], so an Arc it wakes
/// says which news that turn was on, in the App's word or the time's and
/// none of the Task's (#3300).
/// News joined into a turn that waits leaves that turn's as it was.
/// What its Agent meant to do as the wait ended, `meant` ([`meant`]),
/// goes after `says` whole: `says` is cut, never its words.
fn tell_news(
    tx: &mut Tx<'_>,
    thread: ThreadId,
    says: &str,
    meant: &str,
    label: Option<&str>,
) -> Result<(), Error> {
    let says = &format!("{}{meant}", short(says));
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
        return put(tx, by, thread, says);
    }
    if stays(&openers) {
        let stays = format!(
            "{says} Banda told the Agent {IN_A_ROW} times in a row: this one stays with you."
        );
        return put(tx, by, thread, &stays);
    }
    let turn = store::Turn {
        id: TurnId::new(),
        thread,
        agent,
        message: ItemId::new(),
        state: TurnState::Queued,
        opener: Opener::Told,
        from_thread: None,
        stopping: false,
    };
    let item = Item {
        id: turn.message,
        turn: None,
        author: by,
        at: tx.now(),
        body: Body::Notice {
            text: says.to_owned(),
        },
    };
    store::insert_item(tx.sql(), thread, &item, None)?;
    let posted = Fact::NoticePosted {
        item: item.id,
        turn: Some(turn.id),
        text: says.to_owned(),
        sub: None,
    };
    emit(tx, by, thread, &posted)?;
    writer::make(tx, by, &turn, Event::Queue, None)?;
    if let Some(label) = label {
        let set = "UPDATE agents_turns SET news = ?2 WHERE id = ?1";
        tx.sql()
            .execute(set, rusqlite::params![turn.id, label_of(label)])?;
    }
    Ok(())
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
        .any(|&(opener, state)| opener == Opener::Told && state == TurnState::Queued)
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
        .any(|&(opener, state)| state == TurnState::Queued && !opener.by_person());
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
/// words `to` (#3446), as a sentence [`tell_news`] says after the news:
/// by its label where more than one ended at once; nothing with no words.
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
    fn a_move_leaves_out_the_waits_on_this_projects_tasks_by_their_source() {
        let tables = store::THREAD_TABLES.iter();
        let (_, carried) = tables
            .clone()
            .find(|(table, _)| *table == "agents_waits")
            .unwrap();
        assert!(carried.contains(&format!("source != '{TASK}'")));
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
