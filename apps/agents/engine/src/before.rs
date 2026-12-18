//! What an Agent reads before a message, from what Banda keeps of its
//! Task, each once: what the message answers ([`crate::queue::replying`]);
//! after a summary of its conversation, what its Task still owes
//! ([`crate::waits::owed`], #4233), or else its Plan where its last turn
//! ended without it ([`crate::plans::reminder`]); and the reactions its
//! Person set since ([`crate::reactions::read`], #2742). Only the Agent
//! reads them: the message stays as written.

use crate::model::{ItemId, ThreadId};
use banda_kernel::{Error, Tx};

/// The message `item`'s `text`, of `thread`, as its Agent reads it.
pub fn message(
    tx: &mut Tx<'_>,
    thread: ThreadId,
    item: ItemId,
    text: &str,
) -> Result<String, Error> {
    let text = crate::queue::replying(tx.sql(), item, text)?;
    // What it owes says its Plan's steps: the Plan's own line is kept
    // as said, and not said again.
    let reminded = crate::plans::reminder(tx, thread, &text)?;
    let text = match crate::waits::owed(tx.sql(), thread)? {
        Some(owed) => format!("{owed}\n\n{text}"),
        None => reminded,
    };
    crate::reactions::read(tx, thread, &text)
}
