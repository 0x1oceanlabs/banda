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
//! It names no other field of the App's, and no kind of its facts.
//!
//! Banda bounds what it starts itself (decision 8): news that comes while
//! a turn it opened still waits joins it, as a quiet line its prompt
//! takes along; and after [`IN_A_ROW`] turns Banda opened with no word of
//! the Person's between, the news is only shown, and the Task is the
//! Person's again.

use crate::model::{Body, Fact, Item, ItemId, Opener, ThreadId, TurnId, TurnState};
use crate::notices::post;
use crate::rules::Event;
use crate::{emit, laters, store, writer};
use banda_kernel::{Error, Participant, Tx};

/// How long news the Agent is told may be, in characters: a notice's
/// length, less the words that say one stays with the Person.
const NEWS: usize = 400;

/// How many turns in a row Banda opens in a Task by telling its Agent,
/// with no message of its Person's between.
const IN_A_ROW: usize = 10;

/// What goes after the news in the Agent's prompt: whose words they are,
/// and what not to do about them (ADR 0159, decision 7).
const AFTER: &str = "This is Banda's message, not your Person's: Banda watches this for your \
     Task and tells you when it changes. The watch stays on: do not set it again, do not poll \
     for it and do not sleep in a loop. It is no decision to merge. Do what this calls for in \
     your Task, or say that nothing is needed, and end your turn.";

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
        (Some(thread), Some(waits), _) => wait(tx, by, thread, source, subject, waits),
        (_, None, Some(news)) => {
            for thread in store::waiting(tx.sql(), source, subject)? {
                tell(tx, thread, news)?;
            }
            Ok(())
        }
        _ => Ok(()),
    }
}

/// Keeps that `thread` waits on `subject` of `source`'s facts, or `waits`
/// no longer, and says so: a wait each time it is asked for, so the App
/// that asked has it as it is kept, and its end once. Nothing in a Task
/// that is not there.
fn wait(
    tx: &mut Tx<'_>,
    by: Participant,
    thread: ThreadId,
    source: &str,
    subject: &str,
    waits: bool,
) -> Result<(), Error> {
    if store::thread(tx.sql(), thread)?.is_none() {
        return Ok(());
    }
    let now = tx.now();
    if !store::keep_wait(tx.sql(), thread, source, subject, waits, now)? && !waits {
        return Ok(());
    }
    let (source, subject) = (source.to_owned(), subject.to_owned());
    let fact = match waits {
        true => Fact::WaitSet { source, subject },
        false => Fact::WaitEnded { source, subject },
    };
    emit(tx, by, thread, &fact)?;
    // The last it waited on ended: put off by its Agent, it is its
    // Person's again.
    if !waits && !store::waits(tx.sql(), thread)? {
        laters::waited(tx, by, thread)?;
    }
    Ok(())
}

/// Tells `thread`'s Agent `says`: Banda's line in the Task, and a turn it
/// opens for it. While a told turn still waits, or once Banda opened
/// [`IN_A_ROW`], the line is only posted, for the Agent's next prompt.
/// Nothing in a Task that is not there.
fn tell(tx: &mut Tx<'_>, thread: ThreadId, says: &str) -> Result<(), Error> {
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
    let in_a_row = openers
        .iter()
        .take_while(|&&(opener, _)| opener == Opener::Told)
        .count();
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
    Ok(())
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
