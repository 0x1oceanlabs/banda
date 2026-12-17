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
use banda_kernel::{Error, Participant, Refusal, Tx};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};

/// A message, or an answer, that waits for the Person's yes, and who
/// wrote it.
#[derive(Deserialize, Serialize)]
struct Held {
    asked: Asked,
    author: Participant,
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

/// Holds what `author`, an Agent of a Project its Person has not trusted,
/// asks, tells or answers a Task of this one: the Task asks its Person
/// whether to let it in, in the turn that runs or its latest. An answer
/// is counted as a message is, and what refuses it is said to the Agent
/// that asked for it. The Question says `why` it is held ([`asks`]), as
/// the door said.
pub(crate) fn hold(
    tx: &mut Tx<'_>,
    author: Participant,
    asked: Asked,
    why: Why,
) -> Result<Sent, Error> {
    let thread = asked.thread;
    if store::thread(tx.sql(), thread)?.is_none() {
        return Err(Refusal::not_found("There is no such Task.").into());
    }
    let from = &asked.asker;
    let answers = from.answers.is_some();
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
    keep_held(tx.sql(), item, thread, &Held { asked, author }, tx.now())?;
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
    let Some((thread, Held { asked, author })) = take_held(tx.sql(), item)? else {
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
    match choice {
        IN => {}
        // "Always" lets in what its Project writes from now on, to any
        // Task of this one: it trusts nothing. What is held of it
        // already stays for its own answer.
        ALWAYS => {
            let from = Some(asked.asker.place.project);
            store::set_inbound(tx.sql(), from, Some(Inbound::Accept))?;
        }
        _ => return sent::refused(tx, thread, &asked.asker, Reason::ByPerson),
    }
    take_in(tx, author, thread, asked)
}

/// Lets a message that was held into `thread`'s queue. A rule that refuses
/// it now is the sender's to hear, not the Person's: their answer stands.
/// The sender of a message hears that it was not taken, and none of the
/// rule's words, which are this Project's (#3035); the Agent that asked
/// for an answer is of this Project, and hears them.
fn take_in(
    tx: &mut Tx<'_>,
    author: Participant,
    thread: ThreadId,
    asked: Asked,
) -> Result<(), Error> {
    let sender = asked.asker.clone();
    match let_in(tx, author, asked) {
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
    let Some((thread, Held { asked, author })) = take_held(tx.sql(), item)? else {
        return Ok(());
    };
    let closer = store::agent_of(tx.sql(), thread)?.map_or(author, Participant::Agent);
    crate::questions::withdrawn(tx, closer, item, None)?;
    if door(tx.sql(), Some(asked.asker.place.project), Some(false))? == Door::In {
        return take_in(tx, author, thread, asked);
    }
    sent::refused(tx, thread, &asked.asker, Reason::NoAnswer)
}

/// The messages held for `thread` are refused: all of them, as it is
/// deleted; or with `gone`, those whose Question went with the entries its
/// Person took back. An answer held for it is let go of with them. A Task
/// that moves takes what it holds along (`store::THREAD_TABLES`).
pub fn left(tx: &mut Tx<'_>, thread: ThreadId, gone: bool) -> Result<(), Error> {
    for Held { asked, .. } in take_held_of(tx.sql(), thread, gone)? {
        // An answer is dropped, and its Task's Agent told nothing: a
        // Task deleted is written no more, and one gone back runs no turn
        // for it. Where it stays, its entry says so.
        match asked.asker.answers {
            Some(_) if gone => sent::answer_refused(tx, thread, &asked.asker, None)?,
            Some(_) => {}
            None => sent::refused(tx, thread, &asked.asker, Reason::TaskWentOn)?,
        }
    }
    Ok(())
}

/// `held`, a word held as a row of a Task come from another machine
/// keeps it, as this machine says it: its sender's machine, when that is
/// the one it came `from`, named so, and none when it is this one, named
/// `here` there. Another stays named as it was.
pub(crate) fn seen_from(
    held: &str,
    from: Option<&str>,
    here: Option<&str>,
) -> Result<String, Error> {
    let mut held: Held = serde_json::from_str(held)?;
    let machine = &mut held.asked.asker.machine;
    match machine.as_deref() {
        None => *machine = from.map(str::to_owned),
        Some(name) if Some(name) == here => *machine = None,
        Some(_) => {}
    }
    store::json(&held)
}

/// Keeps `held`, a message for `thread` that waits for its Person's yes,
/// by the Question `item` that asks for it.
fn keep_held(
    sql: &Connection,
    item: ItemId,
    thread: ThreadId,
    held: &Held,
    now: i64,
) -> Result<(), Error> {
    sql.execute(
        "INSERT INTO agents_held (item, thread, held, at) VALUES (?1, ?2, ?3, ?4)",
        params![item, thread, store::json(held)?, now],
    )?;
    Ok(())
}

/// The message the Question `item` asks for, and its Task, kept no longer.
fn take_held(sql: &Connection, item: ItemId) -> Result<Option<(ThreadId, Held)>, Error> {
    Ok(sql
        .query_row(
            "DELETE FROM agents_held WHERE item = ?1 RETURNING thread, held",
            params![item],
            |row| Ok((row.get(0)?, store::column(row, 1)?)),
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

    /// A word held names its sender's machine as the machine its Task
    /// lands on says it: the machine it left by its name, that one by
    /// none, and a third as it was.
    #[test]
    fn a_word_held_names_its_senders_machine_as_the_one_its_task_lands_on_says_it() {
        let held = |machine: Option<&str>| {
            let asker = Asker {
                place: Place {
                    project: ProjectId::new(),
                    thread: ThreadId::new(),
                },
                project_name: "Home".into(),
                title: "hello".into(),
                chain: Vec::new(),
                answers: None,
                machine: machine.map(str::to_owned),
                sent: None,
            };
            let asked = serde_json::json!({
                "thread": ThreadId::new(), "text": "count", "asker": asker, "trusted": false,
            });
            let author = Participant::Person(banda_kernel::PersonId::new());
            let held = Held {
                asked: serde_json::from_value(asked).unwrap(),
                author,
            };
            store::json(&held).unwrap()
        };
        let seen = |machine, from, here| {
            let seen = seen_from(&held(machine), from, here).unwrap();
            let held: Held = serde_json::from_str(&seen).unwrap();
            held.asked.asker.machine
        };
        let (arc, mac) = (Some("arc"), Some("m1pro"));
        assert_eq!(seen(None, mac, arc).as_deref(), mac);
        assert_eq!(seen(arc, mac, arc), None);
        assert_eq!(seen(Some("devbox"), mac, arc).as_deref(), Some("devbox"));
    }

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
