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
//!   else, comes back to its Person ([`crate::laters::waited`]).
//!
//! With a wait the App may give a `label`, what the wait is called where
//! a Task shows it, as "#595" (ADR 0168, decision 5); a wait on a Task
//! is called by that Task's title. It names no other field of the App's,
//! and no kind of its facts.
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
//! ([`crate::elsewhere`], which calls [`on_task_elsewhere`] and
//! [`ended_elsewhere`]).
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

use crate::model::{Body, Fact, Item, ItemId, Opener, ThreadId, TurnId, TurnState};
use crate::notices::post;
use crate::rules::Event;
use crate::rules::title::{one_line, start};
use crate::rules::to_thread::IN_A_ROW;
use crate::{elsewhere, emit, laters, store, writer};
use banda_kernel::{Error, Participant, Refusal, Tx};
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

/// What a wait on a Task of another Project is called where it shows:
/// its title is that Project's to say.
pub const ELSEWHERE: &str = "a Task of another Project";

/// How much of a Task's title its news says, in characters, so what it
/// replied fits after it.
const TITLE: usize = 80;

/// `thread`'s Agent waits for a turn of `on`, another Task of its Project,
/// to end (ADR 0166, decision 5). Says whether a turn of `on` goes on now.
pub fn on_task(
    tx: &mut Tx<'_>,
    by: Participant,
    thread: ThreadId,
    on: ThreadId,
) -> Result<bool, Error> {
    if on == thread {
        return Err(Refusal::invalid("This is your own Task: nothing to wait for.").into());
    }
    if store::thread(tx.sql(), on)?.is_none() {
        return Err(Refusal::not_found("There is no such Task in this Project.").into());
    }
    wait(tx, by, thread, (TASK, &on.to_string(), None), Some(LASTS))?;
    store::goes_on(tx.sql(), on)
}

/// `thread`'s Agent waits for a turn of `on`, a Task of another Project,
/// which keeps that it is watched and carries its news here.
pub fn on_task_elsewhere(
    tx: &mut Tx<'_>,
    by: Participant,
    thread: ThreadId,
    on: ThreadId,
) -> Result<(), Error> {
    wait(tx, by, thread, (TASK, &on.to_string(), None), Some(LASTS))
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
    let subject = on.to_string();
    let here = store::thread(tx.sql(), on)?.is_some();
    if here
        || !store::waiting(tx.sql(), TASK, &subject)?
            .iter()
            .any(|(w, _)| *w == thread)
    {
        return Ok(());
    }
    if let Some(news) = news {
        tell(tx, thread, news)?;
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
    for (waiter, _) in waiting {
        if turn.answers() != Some(waiter) {
            tell(tx, waiter, &news)?;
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
    for (waiter, _) in waiting {
        if store::archived(tx.sql(), waiter)?.is_none() {
            tell(tx, waiter, &news)?;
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
            for (thread, label) in store::waiting(tx.sql(), source, subject)? {
                tell_news(tx, thread, news, label.as_deref())?;
            }
            Ok(())
        }
        _ => Ok(()),
    }
}

/// Keeps that `thread` waits on `subject` of `source`'s facts, called
/// `label`, or `waits` no longer, and says so: a wait each time it is
/// asked for, so the App that asked has it as it is kept, and its end
/// once. Nothing in a Task that is not there.
fn wait(
    tx: &mut Tx<'_>,
    by: Participant,
    thread: ThreadId,
    (source, subject, label): (&str, &str, Option<&str>),
    lasts: Option<i64>,
) -> Result<(), Error> {
    if store::thread(tx.sql(), thread)?.is_none() {
        return Ok(());
    }
    let (now, waits) = (tx.now(), lasts.is_some());
    if !store::keep_wait(tx.sql(), thread, (source, subject, label), lasts, now)? && !waits {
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
    // Person's again.
    if !waits && store::waits(tx.sql(), thread)?.is_empty() {
        laters::waited(tx, by, thread)?;
    }
    Ok(())
}

/// The time of some of `thread`'s waits is up with no news (ADR 0168,
/// decision 6): each ends, and its Agent is told so, once for them all.
/// With nothing more to wait on, it is to report to its Person, and that
/// turn calls them as any other. With none whose time is up, as when
/// news came meanwhile: nothing.
pub fn overdue(tx: &mut Tx<'_>, thread: ThreadId) -> Result<(), Error> {
    let up = store::waits_up(tx.sql(), thread, tx.now())?;
    let Some(lasted) = up.iter().map(|&(_, lasted)| lasted).max() else {
        return Ok(());
    };
    let Some((_, agent)) = store::title_and_agent(tx.sql(), thread)? else {
        return Ok(());
    };
    for (on, _) in &up {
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
    let labels: Vec<&str> = up.iter().map(|(on, _)| on.label.as_str()).collect();
    let (labels, hours) = (labels.join(", "), (lasted / HOUR).max(1));
    let news = format!(
        "No news of {labels} for {hours} h: Banda no longer watches it for your Task. {rest}"
    );
    tell(tx, thread, &news)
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
/// midnight, or its first hour where a change of time skipped midnight;
/// a day before `now` where its clock knows neither.
fn midnight(now: i64) -> i64 {
    use chrono::{Local, TimeZone};
    let day = Local.timestamp_millis_opt(now).single();
    let began = day.map(|at| at.date_naive()).and_then(|day| {
        let at = |hour| {
            day.and_hms_opt(hour, 0, 0)?
                .and_local_timezone(Local)
                .earliest()
        };
        (0..3).find_map(at)
    });
    began.map_or(now - LASTS, |at| at.timestamp_millis())
}

/// Tells `thread`'s Agent `says`: Banda's line in the Task, and a turn it
/// opens for it. While a told turn still waits, or once Banda opened
/// [`IN_A_ROW`], the line is only posted, for the Agent's next prompt.
/// Nothing in a Task that is not there. Banda's word of another
/// Project's Task goes so too (`sent::said`).
pub(crate) fn tell(tx: &mut Tx<'_>, thread: ThreadId, says: &str) -> Result<(), Error> {
    tell_news(tx, thread, says, None)
}

/// [`tell`], of news of the App's wait called `label`: the turn it opens
/// keeps that label, cut to [`TITLE`], so an Arc it wakes says which news
/// that turn was on, in the App's word and none of the Task's (#3300).
/// News joined into a turn that waits leaves that turn's as it was.
fn tell_news(
    tx: &mut Tx<'_>,
    thread: ThreadId,
    says: &str,
    label: Option<&str>,
) -> Result<(), Error> {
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
    let waits = openers
        .iter()
        .any(|&(opener, state)| opener == Opener::Told && state == TurnState::Queued);
    let in_a_row = told_in_a_row(&openers);
    if waits {
        return post(tx, by, thread, says);
    }
    if in_a_row >= IN_A_ROW {
        let stays = format!(
            "{says} Banda told the Agent {IN_A_ROW} times in a row: this one stays with you."
        );
        return post(tx, by, thread, &stays);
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

/// What an App's wait is called, as a turn and a wake keep it: one line
/// of [`TITLE`] characters, and `…` if it was cut.
pub(crate) fn label_of(news: &str) -> String {
    start(&one_line(news), TITLE)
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
    let (thread, opener, waited, waits) = store::turn_waits(sql, turn)?;
    if opener.by_person() && !waited {
        return Ok(false);
    }
    let latest = store::latest_openers(sql, thread, IN_A_ROW)?;
    let behind = latest
        .iter()
        .any(|&(opener, state)| state == TurnState::Queued && !opener.by_person());
    if !(waits || behind) || told_in_a_row(&latest) >= IN_A_ROW {
        return Ok(false);
    }
    Ok(!store::person_joined(sql, thread, turn)?)
}

/// `says` as one line of [`NEWS`] characters at most, cut with "…": news
/// too long to tell whole is told short, never dropped.
fn short(says: &str) -> String {
    let line = says.split_whitespace().collect::<Vec<_>>().join(" ");
    match line.char_indices().nth(NEWS) {
        Some((at, _)) => format!("{}…", &line[..at]),
        None => line,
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
