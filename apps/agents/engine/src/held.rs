//! What another Project's Agent writes a Task of this one, held for its
//! Person's yes (ADR 0166, decision 3): a message from a Project they
//! have not trusted, and the answer of a Task of one too, or of one
//! whose engine does not say (#3097). The Task asks
//! its Person, as an App asks (`asks.rs`), and their answer lets it in
//! or refuses it ([`decided`]); a day with no answer lets it go
//! ([`let_go`]), and so does its Task as it is deleted ([`left`]); one
//! that moves takes it along. Who hears
//! that it came to nothing is `sent.rs`'s to say: the sender of a
//! message, from the outbox, and for an answer the Agent that asked for
//! it, here, but one whose Task leaves.

use crate::elsewhere::{Asked, Asker, Door, Inbound, Why, door, let_in};
use crate::model::{Body, ItemId, ThreadId};
use crate::rules::title::{one_line, start};
use crate::sent::Reason;
use crate::{Sent, sent, store};
use banda_kernel::{Error, Participant, PersonId, Refusal, Tx};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};

/// A message, or an answer, that waits for the Person's yes, who wrote
/// it, and why it is held: none in a row of a Banda before #3960, whose
/// Question keeps its words where its Task moves.
#[derive(Deserialize, Serialize)]
struct Held {
    asked: Asked,
    author: Participant,
    /// Whose the message is, where it is known (#5369): a column of its own.
    #[serde(skip)]
    person: Option<PersonId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    why: Option<Why>,
}

/// The App whose Question asks for a held message: this one, which acts
/// on the answer itself.
const APP: &str = "agents";

/// The answers that Question offers, by their IDs.
const IN: &str = "in";
/// And every message of its Project after it (`Inbound::Accept`).
const ALWAYS: &str = "always";
const REFUSE: &str = "refuse";

/// How much of the sender's title and of its Project's name the Question
/// says, and of its message in its quiet line, in characters: its title,
/// with the name of the machine it came from, and that line fit what an
/// App's Question may be (`asks.rs`).
const FROM: usize = 58;
const TEXT: usize = 299;
/// And how much of the Project's name where the Question says the
/// answer's machine has an older Banda, which takes more words: its title
/// takes what is left.
const FROM_OLDER: usize = 29;

/// How much of the sender's Project's name the "always" answer says, so
/// its name fits what an App's answer may be (`asks.rs`).
const ALWAYS_FROM: usize = 12;

/// How many messages a Task holds at most, and one of each Task that
/// writes: the rest are refused at once, so no Agent fills a Task with
/// Questions.
const HELD: usize = 3;

/// The line a held message's card says under the word Held: its sender's
/// Task by its title, when it has one, and its words, on one line.
fn held_line(title: &str, text: &str) -> String {
    let line = match one_line(title) {
        title if title.is_empty() => one_line(text),
        title => format!("{title}: {}", one_line(text)),
    };
    start(&line, TEXT)
}

/// What the Question of a held message, or of a held answer, asks, by
/// `why` it is held (#3098). Of an engine that does not say, this machine
/// cannot know its Project's trust, and says that, not that the Project
/// is not trusted, and names the machine to update (ADR 0183, decision
/// 3). The title takes what the rest leaves, and is cut first, never the
/// machine. One that came on from a Project its Task left names no
/// machine, and says "its".
fn asks(from: &Asker, why: Why) -> String {
    let machine = from.machine.as_deref();
    let on = machine
        .map(|machine| format!(" on {machine}"))
        .unwrap_or_default();
    let what = match from.answers {
        Some(_) => "the answer of",
        None => "a message from",
    };
    // How much of the Project's name it says, and of the title at most.
    let (most, title_most, rest) = match why {
        Why::Named => (
            FROM,
            FROM,
            "? You set this Project's messages to wait for you.".to_owned(),
        ),
        Why::Older => {
            let older = match machine {
                Some(machine) => format!("Banda on {machine}"),
                None => "Its machine's Banda".to_owned(),
            };
            let rest = format!(
                "? {older} is older and does not say whether its Project is trusted: update it."
            );
            (FROM_OLDER, crate::asks::TITLE, rest)
        }
        Why::Untrusted => (FROM, FROM, ", a Project you have not trusted?".to_owned()),
    };
    let project = start(&one_line(&from.project_name), most);
    let asks = |title: &str| format!("Let in {what} \"{title}\" in {project}{on}{rest}");
    // The title takes what the rest leaves, "…" too, and no more than its
    // own most.
    let room = crate::asks::TITLE.saturating_sub(asks("").chars().count() + 1);
    asks(&start(&one_line(&from.title), room.min(title_most)))
}

/// What the Question of `held`, a held word's row, asks now, as its Task
/// has moved and the row names its sender anew; none for a row this
/// engine cannot read, or of a Banda that did not keep why it is held.
pub(crate) fn asks_again(held: &str) -> Option<String> {
    let held: Held = serde_json::from_str(held).ok()?;
    Some(asks(&held.asked.asker, held.why?))
}

/// Holds what `author`, an Agent of a Project its Person has not trusted,
/// asks, tells or answers a Task of this one: the Task asks its Person
/// whether to let it in, in the turn that runs or its latest. An answer
/// is counted as a message is, and what refuses it is said to the Agent
/// that asked for it. The Question says `why` it is held ([`asks`]), as
/// the door said.
pub(crate) fn hold(
    tx: &mut Tx<'_>,
    (author, person): (Participant, Option<PersonId>),
    asked: Asked,
    why: Why,
) -> Result<Sent, Error> {
    let thread = asked.thread;
    if store::thread(tx.sql(), thread)?.is_none() {
        return Err(Refusal::not_found("There is no such Task.").into());
    }
    let from = &asked.asker;
    let answers = from.answers.is_some();
    // Asking its Person takes a closed Task out of Archive, which only an
    // answer to its Agent may, not even a quiet word (#5077). The sender
    // hears so at once, as it hears below that a Task had no turn yet.
    crate::sending::may_take(tx.sql(), thread, answers)?;
    let Some(turn) = crate::asks::turn_of(tx.sql(), thread)? else {
        return Err(Refusal::conflict(match answers {
            true => "Your Task has no turn to ask your Person in: it holds no word for their yes.",
            false => "That Task has had no turn yet: it holds no message for its Person's yes.",
        })
        .into());
    };
    let held = held_of(tx.sql(), thread)?;
    if held.iter().any(|held| held.asked.asker.place == from.place) {
        return Err(Refusal::conflict(match answers {
            true => "A word of that Task waits for your Person's yes already.",
            false => {
                "Your earlier message to that Task still waits for its Person's yes: write to \
                 it once they answered."
            }
        })
        .into());
    }
    if held.len() >= HELD {
        return Err(Refusal::conflict(match answers {
            true => format!("Your Task holds {HELD} messages for your Person's yes already."),
            false => format!(
                "That Task holds {HELD} messages for its Person's yes already: it takes no \
                 more until they answer."
            ),
        })
        .into());
    }
    let title = asks(from, why);
    let note = start(&one_line(&asked.text), TEXT);
    let answer = |id: &str, name: &str, allows| crate::asks::answer(id, name, allows, id == ALWAYS);
    let always = format!(
        "Let it in, and always from {}",
        start(&one_line(&from.project_name), ALWAYS_FROM)
    );
    let choices = vec![
        answer(IN, "Let it in", true),
        answer(ALWAYS, &always, true),
        answer(REFUSE, "Refuse", false),
    ];
    let item = ItemId::new();
    let question = crate::asks::Ask {
        title,
        note: Some(note),
        choices,
        held: Some(held_line(&from.title, &asked.text)),
        ..Default::default()
    };
    crate::asks::write(tx, author, (thread, turn, item), question, APP.to_owned())?;
    let held = Held {
        asked,
        author,
        person,
        why: Some(why),
    };
    keep_held(tx.sql(), item, thread, &held, tx.now())?;
    Ok(Sent {
        thread,
        turn: Some(turn),
        item: Some(item),
        held: true,
        paused: crate::queue::paused(tx.sql(), thread)?,
    })
}

/// The Person answered the Question `item` with `choice`: when it asks
/// for a held message, that goes into its Task's queue, by the rules as
/// they stand now, or its sender is told it was refused.
pub fn decided(tx: &mut Tx<'_>, item: ItemId, choice: &str) -> Result<(), Error> {
    let Some((thread, held)) = take_held(tx.sql(), item)? else {
        // The Question came with a fork, whose source holds its message
        // still, or with a move from before a Task took what it holds
        // along, which refused it: nothing is here to let in.
        let ours = |body| matches!(body, Body::Question { app: Some(app), .. } if app == APP);
        if choice != REFUSE && store::item(tx.sql(), item)?.is_some_and(|(_, item)| ours(item.body))
        {
            return Err(Refusal::conflict(
                "Nothing is held here for that Question: it came with a fork, or with a move \
                 from an older Banda. Refuse it to close this.",
            )
            .into());
        }
        return Ok(());
    };
    let asker = &held.asked.asker;
    match choice {
        IN => {}
        // "Always" lets in what its Project writes from now on, to any
        // Task of this one: it trusts nothing. What is held of it
        // already stays for its own answer.
        ALWAYS => {
            let from = Some(asker.place.project);
            store::set_inbound(tx.sql(), from, Some(Inbound::Accept))?;
        }
        _ => return sent::refused(tx, thread, asker, Reason::ByPerson),
    }
    take_in(tx, thread, held)
}

/// Lets a message that was held into `thread`'s queue. A rule that refuses
/// it now is the sender's to hear, not the Person's: their answer stands.
/// The sender of a message hears that it was not taken, and none of the
/// rule's words, which are this Project's (#3035); the Agent that asked
/// for an answer is of this Project, and hears them.
fn take_in(tx: &mut Tx<'_>, thread: ThreadId, held: Held) -> Result<(), Error> {
    let sender = held.asked.asker.clone();
    // Only an Agent writes what is held: a row that names another, as a file
    // may, is no one's word.
    if !matches!(held.author, Participant::Agent(_)) {
        return dropped(tx, thread, &sender);
    }
    match let_in(tx, (held.author, held.person), held.asked) {
        Ok(_) => sent::let_in(tx, thread, &sender),
        Err(Error::Refused(why)) if sender.answers.is_some() => {
            let how = format!("was {}: {}", Reason::NotTaken.how("your"), why.message);
            sent::answer_refused(tx, thread, &sender, Some(how.trim_end_matches('.')))
        }
        Err(Error::Refused(_)) => sent::refused(tx, thread, &sender, Reason::NotTaken),
        Err(error) => Err(error),
    }
}

/// How long a message waits for the Person's yes, in milliseconds: a
/// day (ADR 0166, decision 3; Roma's call). Then it is let go.
pub const HELD_FOR: i64 = 24 * 60 * 60 * 1000;

/// The Questions whose held message has waited its day by `now`.
pub fn overdue(sql: &Connection, now: i64) -> Result<Vec<ItemId>, Error> {
    held_before(sql, now - HELD_FOR)
}

/// The message the Question `item` asks for waited a day with no answer:
/// it is held no longer and the Question closes, as the Task's own Agent's
/// act. One whose Project this one accepts by now, as "always" said for
/// another of its messages, goes in; any other is refused, and its sender
/// told. One answered meanwhile stays as it is.
pub fn let_go(tx: &mut Tx<'_>, item: ItemId) -> Result<(), Error> {
    let Some((thread, held)) = closed(tx, item)? else {
        return Ok(());
    };
    let from = held.asked.asker.place.project;
    if door(tx.sql(), Some(from), Some(false))? == Door::In {
        return take_in(tx, thread, held);
    }
    sent::refused(tx, thread, &held.asked.asker, Reason::NoAnswer)
}

/// The word the Question `item` asks for is of one who was removed from this
/// machine (#5369): it is held no longer and never goes in, though they be a
/// member again. The sender of a message hears that it was not let in; what
/// an answer was for ended with whose question it was.
pub(crate) fn stop(tx: &mut Tx<'_>, item: ItemId) -> Result<(), Error> {
    let Some((thread, held)) = closed(tx, item)? else {
        return Ok(());
    };
    dropped(tx, thread, &held.asked.asker)
}

/// What `sender` held for `thread` is dropped: the sender of a message hears
/// that it was not let in; of an answer, the entry of what it answers alone
/// says so.
fn dropped(tx: &mut Tx<'_>, thread: ThreadId, sender: &Asker) -> Result<(), Error> {
    match sender.answers {
        Some(_) => sent::answer_refused(tx, thread, sender, None),
        None => sent::refused(tx, thread, sender, Reason::TaskWentOn),
    }
}

/// Every word held for a yes whose Person is known: its Question, its Task,
/// and whose it is.
pub(crate) fn every(sql: &Connection) -> Result<Vec<(ItemId, ThreadId, PersonId)>, Error> {
    let mut statement =
        sql.prepare("SELECT item, thread, person FROM agents_held WHERE person IS NOT NULL")?;
    let rows = statement.query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// This Project is a copy of one that holds the same messages (ADR 0184,
/// decision 6), and its Person's answer there is the senders': they are
/// held here no longer, their Questions close, and no one is told.
pub fn let_go_unsaid(tx: &mut Tx<'_>) -> Result<(), Error> {
    for item in held_before(tx.sql(), i64::MAX)? {
        closed(tx, item)?;
    }
    Ok(())
}

/// Takes what the Question `item` asks for, held no longer, and closes
/// that Question, as the Task's own Agent's act.
fn closed(tx: &mut Tx<'_>, item: ItemId) -> Result<Option<(ThreadId, Held)>, Error> {
    let Some((thread, held)) = take_held(tx.sql(), item)? else {
        return Ok(None);
    };
    let closer = store::agent_of(tx.sql(), thread)?.map_or(held.author, Participant::Agent);
    crate::questions::withdrawn(tx, closer, item, None)?;
    Ok(Some((thread, held)))
}

/// The messages held for `thread` are refused: all of them, as it is
/// deleted; or with `gone`, those whose Question went with the entries its
/// Person took back. An answer held for it is let go of with them. A Task
/// that moves takes what it holds along (`store::THREAD_TABLES`).
pub fn left(tx: &mut Tx<'_>, thread: ThreadId, gone: bool) -> Result<(), Error> {
    for Held { asked, .. } in take_held_of(tx.sql(), thread, gone)? {
        // Its Task's Agent is told nothing of an answer: a Task deleted is
        // written no more, its entry neither, and one gone back runs no turn
        // for it.
        if gone || asked.asker.answers.is_none() {
            dropped(tx, thread, &asked.asker)?;
        }
    }
    Ok(())
}

/// Keeps `held`, a message for `thread` that waits for its Person's yes,
/// by the Question `item` that asks for it, and whose it is (#5369).
fn keep_held(
    sql: &Connection,
    item: ItemId,
    thread: ThreadId,
    held: &Held,
    now: i64,
) -> Result<(), Error> {
    sql.execute(
        "INSERT INTO agents_held (item, thread, held, at, person) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![item, thread, store::json(held)?, now, held.person],
    )?;
    Ok(())
}

/// The message the Question `item` asks for, and its Task, with whose the
/// message is, kept no longer. It asks the Task that held it, though what came
/// with a move names another.
fn take_held(sql: &Connection, item: ItemId) -> Result<Option<(ThreadId, Held)>, Error> {
    Ok(sql
        .query_row(
            "DELETE FROM agents_held WHERE item = ?1 RETURNING thread, person, held",
            params![item],
            |row| {
                let mut held: Held = store::column(row, 2)?;
                held.person = row.get(1)?;
                held.asked.thread = row.get(0)?;
                Ok((held.asked.thread, held))
            },
        )
        .optional()?)
}

/// The messages held for `thread`, kept no longer: all of them, or with
/// `gone` only those whose Question is no entry of it any more.
fn take_held_of(sql: &Connection, thread: ThreadId, gone: bool) -> Result<Vec<Held>, Error> {
    let mut statement = sql.prepare_cached(
        "DELETE FROM agents_held
         WHERE thread = ?1 AND (NOT ?2 OR item NOT IN (SELECT id FROM agents_items))
         RETURNING held",
    )?;
    let held = statement.query_map(params![thread, gone], |row| store::column(row, 0))?;
    Ok(held.collect::<Result<_, _>>()?)
}

/// The Questions that ask for a message held since before `before`.
fn held_before(sql: &Connection, before: i64) -> Result<Vec<ItemId>, Error> {
    let mut statement =
        sql.prepare_cached("SELECT item FROM agents_held WHERE at < ?1 ORDER BY at")?;
    let held = statement.query_map(params![before], |row| row.get(0))?;
    Ok(held.collect::<Result<_, _>>()?)
}

/// The messages held for `thread`.
fn held_of(sql: &Connection, thread: ThreadId) -> Result<Vec<Held>, Error> {
    let mut statement = sql.prepare_cached("SELECT held FROM agents_held WHERE thread = ?1")?;
    let held = statement.query_map(params![thread], |row| store::column(row, 0))?;
    Ok(held.collect::<Result<_, _>>()?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::elsewhere::Place;
    use crate::model::TurnId;
    use banda_kernel::{NAME_MOST, ProjectId};

    /// Each wording of the Question fits what a Question's title may be,
    /// with the longest names a Task, a Project and a machine have.
    #[test]
    fn the_question_of_what_is_held_fits_a_title_at_its_longest() {
        let long = |most| "w".repeat(most);
        let from = |answers| Asker {
            place: Place {
                project: ProjectId::new(),
                thread: ThreadId::new(),
            },
            project_name: long(200),
            title: long(200),
            chain: Vec::new(),
            answers,
            machine: Some(long(NAME_MOST)),
            sent: None,
        };
        let answer = Some(TurnId::new());
        for (from, why) in [
            (from(None), Why::Untrusted),
            (from(answer), Why::Untrusted),
            (from(None), Why::Named),
            (from(answer), Why::Named),
            (from(answer), Why::Older),
        ] {
            let title = asks(&from, why);
            let length = title.chars().count();
            assert!(length <= crate::asks::TITLE, "{length}: {title}");
        }
        // One held by the Person's own word says that, whole.
        let named = asks(&from(None), Why::Named);
        assert!(
            named.ends_with("? You set this Project's messages to wait for you."),
            "{named}"
        );
        assert!(!named.contains("not trusted"), "{named}");
        // The machine it names to update is whole, at its longest.
        let older = asks(&from(answer), Why::Older);
        let machine = long(NAME_MOST);
        assert!(older.ends_with(&format!(
            " on {machine}? Banda on {machine} is older and does not say whether its Project is \
             trusted: update it."
        )));
        assert!(!older.contains("not trusted"), "{older}");
        let moved = Asker {
            machine: None,
            ..from(answer)
        };
        assert!(asks(&moved, Why::Older).contains("? Its machine's Banda is older"));
    }
}
