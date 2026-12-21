//! `/clear` (#4733): a message that is the command alone asks its Harness
//! nothing. The turn drops the sessions its Task had, so its next message
//! goes to a new one, and says so with the Thread's divider. The log stays
//! as it is, and what the Task owes stays with it: its Plan and its waits.
//! It is Banda's own, for every Harness: one that clears by itself would
//! leave the Task's turns in a conversation it no longer holds, so Claude
//! Code's adapter refuses it. Sent while a turn runs, it waits for the
//! turn's end, and what is sent after it waits behind it ([`waits`]).

use crate::effects::Message;
use crate::model::{Body, ItemId, Offer, SlashCommand, ThreadId, TurnId};
use crate::rules::message::clears_by;
use crate::rules::{Ending, Event};
use crate::{divider, effects, store, transcript, writer};
use banda_kernel::{Error, Participant, Tx};
use rusqlite::{Connection, params};
use std::collections::BTreeMap;

/// The command's name, as the slash menu has it: its other names are
/// Claude Code's.
pub const NAME: &str = "clear";

/// The name `text` calls the command by, where it is that alone.
fn alone(text: &str) -> Option<&str> {
    let text = text.trim();
    clears_by(text).filter(|name| text.len() == name.len() + 1)
}

/// Whether `name`, one the command has, is a command or a skill of the
/// Task's own, which `offer` says: only Banda's own name never is. While
/// no session said any, as in a new Task with nothing to clear, it may be.
fn its_own(name: &str, offer: &Offer) -> bool {
    name != NAME
        && (offer.slash_commands.is_empty()
            || (offer.slash_commands.iter()).any(|one| one.name == name)
            || offer.skills.iter().any(|one| one.name == name))
}

/// Whether `message`, one of `thread`'s Person, clears its conversation:
/// the command alone, with no image.
pub fn asks(sql: &Connection, thread: ThreadId, message: &Message) -> Result<bool, Error> {
    match alone(&message.text).filter(|_| message.images.is_empty()) {
        Some(name) => Ok(!its_own(name, &store::offer(sql, thread)?)),
        None => Ok(false),
    }
}

/// Whether `message`, a turn's in `thread` that a Person opened or not,
/// clears its conversation: only in a Person's words, so neither one an
/// Agent wrote, tried again, nor one it changed while it waited.
pub fn clears(
    sql: &Connection,
    thread: ThreadId,
    message: ItemId,
    by_person: bool,
) -> Result<bool, Error> {
    let agents = |by: &Participant| matches!(by, Participant::Agent(_));
    let found = store::item(sql, message)?;
    let Some((_, item)) = found.filter(|(_, item)| by_person && !agents(&item.author)) else {
        return Ok(false);
    };
    let Body::Message {
        text,
        images,
        edited_by,
        ..
    } = item.body
    else {
        return Ok(false);
    };
    Ok(!edited_by.iter().any(agents) && asks(sql, thread, &Message { text, images })?)
}

/// Whether one of `thread`'s turns that wait, each its message and whether
/// a Person opened it, is to clear its conversation.
pub fn waits(
    sql: &Connection,
    thread: ThreadId,
    queued: impl IntoIterator<Item = (ItemId, bool)>,
) -> Result<bool, Error> {
    for (message, by_person) in queued {
        if clears(sql, thread, message, by_person)? {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Whether `turn` of `thread` cleared its conversation: it holds the
/// divider that says so ([`divider::cleared`]), written once as it began, so
/// what its Harness offers later changes nothing of it (#4733).
pub fn cleared(sql: &Connection, thread: ThreadId, turn: TurnId) -> Result<bool, Error> {
    let found = sql.query_row(
        "SELECT EXISTS (SELECT 1 FROM agents_items
           WHERE thread = ?1 AND turn = ?2
             AND json_extract(body, '$.kind') = 'moved'
             AND json_extract(body, '$.changed.cleared') = 1)",
        params![thread, turn],
        |row| row.get(0),
    )?;
    Ok(found)
}

/// `commands`, a Harness's, with Banda's own in place of one it names so.
pub fn offered(commands: &[SlashCommand]) -> Vec<SlashCommand> {
    let own = SlashCommand {
        name: NAME.to_owned(),
        description: "Forget what was said; the Task stays as it is".to_owned(),
        hint: None,
    };
    let others = commands.iter().filter(|one| one.name != NAME).cloned();
    others.chain([own]).collect()
}

/// Ends `turn`, a clear that waits to start, where it cannot clear now:
/// while its sub-agents work, or its Agent went on by itself, whose session
/// it is too: the outbox starts a Thread's turns one at a time, so the one
/// that runs is the Agent's own. It ends before it starts, so it takes over no
/// turn of the Agent's own, and what was sent after it, for a new session,
/// waits for its Person. In a held queue it waits, as any turn there.
/// Whether it ended so.
pub fn refused(tx: &mut Tx<'_>, turn: &store::Turn) -> Result<bool, Error> {
    let (thread, agent) = (turn.thread, Participant::Agent(turn.agent));
    let busy = match store::lanes_at_work(tx.sql(), thread)?.work {
        true => "The conversation can be cleared once its sub-agents end.",
        false if store::running(tx.sql(), thread)?.is_some() => {
            "Its Agent went on by itself. Stop it, or send /clear again once it ended."
        }
        false => return Ok(false),
    };
    if store::held(tx.sql(), thread)? {
        return Ok(false);
    }
    let end = Event::End(Ending::failed(busy, None));
    if writer::apply(tx, agent, turn, end)?.is_err() {
        return Ok(false);
    }
    if !store::queued(tx.sql(), thread)?.is_empty() {
        writer::hold(tx, agent, thread)?;
    }
    Ok(true)
}

/// Clears the conversation of `turn`'s Task, a turn that runs and ends
/// done, and writes the divider that says so.
pub fn clear(tx: &mut Tx<'_>, turn: &store::Turn) -> Result<(), Error> {
    let (thread, agent) = (turn.thread, Participant::Agent(turn.agent));
    // Moved here before it, by a turn that never said so or by none.
    let owed = store::arrival::<effects::Arrived>(tx.sql(), thread)?;
    let moved_from = match owed.filter(|owed| !owed.shown) {
        Some(owed) => Some(owed.divider.0),
        None => store::ran_before(tx.sql(), thread, turn.id)?,
    };
    let none = BTreeMap::<String, ()>::new();
    store::set_sessions(tx.sql(), thread, None::<&()>, &none)?;
    store::set_arrival(tx.sql(), thread, None::<&()>)?;
    // Each quotes a message that is forgotten.
    store::set_reactions_read(tx.sql(), thread, tx.now())?;
    if let Some(usage) = store::usage(tx.sql(), thread)? {
        let usage = crate::model::Usage { used: 0, ..usage };
        transcript::used(tx, agent, thread, usage)?;
    }
    divider::cleared(tx, agent, thread, turn.id, moved_from)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Skill;

    fn slash(name: &str) -> SlashCommand {
        SlashCommand {
            name: name.to_owned(),
            description: format!("The Harness's {name}"),
            hint: None,
        }
    }

    #[test]
    fn a_message_that_is_the_command_alone_clears_and_a_name_of_the_task_s_own_is_not_it() {
        for (text, name) in [
            ("/clear", "clear"),
            (" /clear\n", "clear"),
            ("/reset", "reset"),
        ] {
            assert_eq!(alone(text), Some(name), "{text}");
        }
        for text in ["/clear now", "/compact", "/", "clear", "/clear /clear"] {
            assert_eq!(alone(text), None, "{text}");
        }
        let mut offer = Offer {
            slash_commands: offered(&[slash("compact")]),
            ..Offer::default()
        };
        assert!(!its_own("reset", &offer) && !its_own("new", &offer));
        // A session that said no command of its own has only Banda's: its
        // other names clear there too (#5034).
        let banda = Offer {
            slash_commands: offered(&[]),
            ..Offer::default()
        };
        assert!(!its_own("reset", &banda) && !its_own("new", &banda));
        offer.slash_commands.push(slash("reset"));
        offer.skills.push(Skill {
            name: "new".to_owned(),
            description: String::new(),
        });
        assert!(its_own("reset", &offer) && its_own("new", &offer));
        assert!(!its_own("clear", &offer), "Banda's own name stays its own");
    }

    #[test]
    fn the_command_is_offered_once_in_bandas_words() {
        let list = offered(&[slash("clear"), slash("compact")]);
        let names: Vec<_> = list.iter().map(|one| one.name.as_str()).collect();
        assert_eq!(names, ["compact", "clear"]);
        assert!(!list[1].description.contains("Harness"));
        assert_eq!(offered(&list), list, "offered again, the same");
    }
}
