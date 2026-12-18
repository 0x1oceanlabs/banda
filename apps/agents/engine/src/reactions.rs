//! A Person's reactions to the messages of a Task (#2742, rows 68 and 81;
//! design #4146): a field of the message, `reactions`, which
//! `item.reacted` changes, and no entry of its own. A reaction opens no
//! turn and wakes nothing; the Agent reads those set since it last read
//! them as its next prompt is built ([`read`]). Only a Person reacts: an
//! Agent answers in words, and letting it react is a right of its own
//! (ADR 0173), Roma's to give.

use crate::model::{Body, Fact, ItemId, REACTIONS, Reaction, ThreadId};
use crate::rules::message::first_line;
use crate::{emit, store};
use banda_kernel::{Error, Participant, Refusal, Tx};
use schemars::JsonSchema;
use serde::Deserialize;
use ts_rs::TS;

/// What `agents.react` is asked: a message of a Task, the emoji, and
/// whether it is set or taken back.
#[derive(Deserialize, TS, JsonSchema)]
#[ts(export_to = "agents/")]
pub struct React {
    pub thread: ThreadId,
    pub item: ItemId,
    /// One of 👍 ❤️ 😂 🎉 👀 ✅.
    pub emoji: String,
    /// Set it, or take it back with `false`.
    #[serde(default = "set")]
    #[ts(as = "Option<bool>", optional)]
    pub on: bool,
}

fn set() -> bool {
    true
}

/// What an Agent that reacts is told.
pub const AN_AGENT: &str = "A reaction is a Person's gesture; an Agent answers in words.";

/// Sets `author`'s `emoji` on the message `item` of `thread`, or takes it
/// back, and says so in the Task's facts; what it was already, it stays.
pub fn react(tx: &mut Tx<'_>, author: Participant, ask: React) -> Result<(), Error> {
    let React {
        thread,
        item,
        emoji,
        on,
    } = ask;
    if !matches!(author, Participant::Person(_)) {
        return Err(Refusal::forbidden(AN_AGENT).into());
    }
    if !REACTIONS.contains(&emoji.as_str()) {
        let six = REACTIONS.join(" ");
        return Err(Refusal::invalid(format!("A reaction is one of {six}.")).into());
    }
    let found = store::item(tx.sql(), item)?.filter(|(of, _)| *of == thread);
    let Some((_, mut found)) = found else {
        return Err(Refusal::not_found("There is no such message in this Task.").into());
    };
    let Body::Message { reactions, .. } = &mut found.body else {
        return Err(Refusal::invalid("A reaction is to a message.").into());
    };
    let had = (reactions.iter()).position(|one| one.by == author && one.emoji == emoji);
    match (had, on) {
        (Some(_), true) | (None, false) => return Ok(()),
        (None, true) => reactions.push(Reaction {
            by: author,
            emoji: emoji.clone(),
            at: tx.now(),
        }),
        (Some(at), false) => drop(reactions.remove(at)),
    }
    store::set_body(tx.sql(), item, &found.body)?;
    emit(tx, author, thread, &Fact::ItemReacted { item, emoji, on })
}

/// The message `text` of `thread` as its Agent reads it: the reactions
/// its Person set since it last read them first, each once, oldest first.
/// They are read as a prompt says them, so a turn that runs a command
/// leaves them for the next; one taken back meanwhile is not there.
pub fn read(tx: &mut Tx<'_>, thread: ThreadId, text: &str) -> Result<String, Error> {
    let last = store::reactions_read(tx.sql(), thread)?;
    let mut new: Vec<_> = (store::reacted(tx.sql(), thread)?.into_iter())
        .filter(|(at, ..)| last.is_none_or(|last| *at > last))
        .collect();
    if new.is_empty() {
        return Ok(text.to_owned());
    }
    store::set_reactions_read(tx.sql(), thread, tx.now())?;
    new.sort_by_key(|(at, ..)| *at);
    Ok(before(&new, text))
}

/// What the Agent reads of `reactions`, each when, which and on what
/// words, before `text`.
pub fn before(reactions: &[(i64, String, String)], text: &str) -> String {
    if reactions.is_empty() {
        return text.to_owned();
    }
    let lines: Vec<String> = (reactions.iter())
        .map(|(_, emoji, words)| format!("- {emoji} to: {}", first_line(words)))
        .collect();
    format!(
        "Your Person reacted to messages of this Task since you last read their reactions. It is no request:\n{}\n\n{text}",
        lines.join("\n")
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reactions_go_before_the_message_and_none_leave_it_as_it_is() {
        assert_eq!(before(&[], "go on"), "go on");
        let said = before(
            &[(1, "👍".into(), "The plan: seats\nand more".into())],
            "go on",
        );
        assert_eq!(
            said,
            "Your Person reacted to messages of this Task since you last read their reactions. It is no request:\n- 👍 to: The plan: seats\n\ngo on"
        );
    }
}
