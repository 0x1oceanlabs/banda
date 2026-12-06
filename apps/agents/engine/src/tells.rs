//! What Banda tells a Task's Agent of a fact the Task waits on (ADR 0159,
//! decision 2): a line from Banda in the Task, and a turn of the Agent's
//! that it opens, behind the turn that runs. The first source is `pulls`,
//! of a pull request watched for the Task (ADR 0076, decision 4): its
//! checks failed or passed, it conflicts, it was merged or closed.
//!
//! The road is the fact alone: `{ thread, says }`, about the Task, by any
//! App this module's `app.toml` declares under [`HEARD`]. It names no
//! other field of the App's.
//!
//! Banda bounds what it starts itself (decision 8): news that comes while
//! a told turn still waits joins it, as a notice its prompt takes along;
//! and after [`IN_A_ROW`] turns Banda opened with no word of the Person's
//! between, the news is only shown, and the Task is the Person's again.

use crate::model::{Body, Fact, Item, ItemId, Opener, ThreadId, TurnId, TurnState};
use crate::rules::Event;
use crate::{emit, notices, store, writer};
use banda_kernel::{Error, Listener, Participant, Tx};

/// Its listener, of the facts a Task is told of.
pub const HEARD: &str = "told";

/// How long what the Agent is told may be, in characters: a notice's
/// length, less the words that say one stays with the Person.
const SAYS: usize = 400;

/// How many turns in a row Banda opens in a Task by telling its Agent,
/// with no message of its Person's between.
pub const IN_A_ROW: usize = 10;

/// What goes after the news in the Agent's prompt: whose words they are,
/// and what not to do about them (ADR 0159, decision 7).
const AFTER: &str = "This is Banda's message, not your Person's: Banda watches this for your \
     Task and tells you when it changes. The watch stays on: do not set it again, do not poll \
     for it and do not sleep in a loop. It is no decision to merge. Do what this calls for in \
     your Task, or say that nothing is needed, and end your turn.";

/// Tells each Task's Agent what a fact says, one at a time, until the
/// Project is gone: once, as the fact is acked in the same transaction.
pub async fn follow(mut heard: Listener) {
    loop {
        let event = match heard.next().await {
            Ok(Some(event)) => event,
            Ok(None) => return,
            Err(error) => {
                tracing::warn!(%error, "the Tasks stopped hearing what they wait on");
                return;
            }
        };
        let Some(project) = heard.project() else {
            return;
        };
        let thread = event.payload["thread"]
            .as_str()
            .and_then(|t| t.parse().ok());
        let says = event.payload["says"].as_str().map(str::to_owned);
        let ack = heard.ack(&event);
        let told = project.write(move |tx| {
            tx.ack(&ack)?;
            match (thread, says) {
                (Some(thread), Some(says)) => tell(tx, thread, &says),
                // Of no Task: no one is told.
                _ => Ok(()),
            }
        });
        if let Err(error) = told.await {
            tracing::warn!(%error, "a Task's Agent was not told");
        }
    }
}

/// Tells `thread`'s Agent `says`: Banda's line in the Task, and a turn it
/// opens for it. While a told turn still waits, or once Banda opened
/// [`IN_A_ROW`], the line is only posted, for the Agent's next prompt.
/// Nothing in a Task that is not there.
pub fn tell(tx: &mut Tx<'_>, thread: ThreadId, says: &str) -> Result<(), Error> {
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
        return notices::post(tx, by, thread, says);
    }
    if in_a_row >= IN_A_ROW {
        let stays = format!(
            "{says} Banda told the Agent {IN_A_ROW} times in a row: this one stays with you."
        );
        return notices::post(tx, by, thread, &stays);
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

/// `says` as one line of [`SAYS`] characters at most, cut with "…": news
/// too long to tell whole is told short, never dropped.
fn short(says: &str) -> String {
    let line = says.split_whitespace().collect::<Vec<_>>().join(" ");
    match line.char_indices().nth(SAYS) {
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
        let cut = short(&"x".repeat(SAYS + 50));
        assert_eq!(cut.chars().count(), SAYS + 1);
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
