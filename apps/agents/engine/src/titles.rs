//! A Thread's title is its Person's (ADR 0077). `agents.rename` names a
//! Thread, called by its Person or, where they trust its Project, by its
//! Agent (ADR 0162, decision 6), and a new Arc's Person names it as they
//! start it; nothing else names it: not the engine as the work moves on.
//! `agents.suggest_title` asks the Thread's Harness for a name in a short
//! run apart from the Thread ([`crate::aside`]), on its small model, in an
//! empty folder of the engine's ([`folder`]), and renames nothing: the
//! window does, with what comes back.
//!
//! Once, as a Thread's first turn ends done, the engine names it with
//! what the small model suggests, quietly, unless its Person named it
//! before, or kept the title it had (ADR 0118): [`after_first`] queues it,
//! [`auto`] writes it.

use crate::images::blocking;
use crate::model::{Fact, Settings, ThreadId, TurnId};
use crate::rules::{message, title};
use crate::{clearing, emit, store};
use banda_kernel::{Error, Participant, Refusal, Tx};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// The effect that names a Thread after its first turn (ADR 0118).
pub const AUTO: &str = "thread.title";

/// What [`AUTO`] names.
#[derive(Serialize, Deserialize)]
pub struct AutoTitle {
    pub thread: ThreadId,
}

/// Queues [`AUTO`] for `thread` as its first turn, `ended`, ends done,
/// once: none for a Thread its Person named, nor after a later turn; one
/// that cleared the conversation is none, and its end queues nothing
/// (#4733, #5034). Its key is its own, so the Thread's next turn does not
/// wait for it.
pub fn after_first(tx: &mut Tx<'_>, thread: ThreadId, ended: TurnId) -> Result<(), Error> {
    let settled = store::title_settled(tx.sql(), thread)?;
    if settled || clearing::cleared(tx.sql(), thread, ended)? {
        return Ok(());
    }
    for turn in store::turns(tx.sql(), thread)? {
        let another = turn.id != ended && turn.state.done();
        if another && !clearing::cleared(tx.sql(), thread, turn.id)? {
            return Ok(());
        }
    }
    tx.enqueue(AUTO, &format!("title:{thread}"), &AutoTitle { thread })
}

/// Names `thread` `title`, for its Person, unless it was named since
/// its first turn ended: a title the Person gave is never taken over.
pub fn auto(
    tx: &mut Tx<'_>,
    person: Participant,
    thread: ThreadId,
    title: String,
) -> Result<(), Error> {
    let Some(summary) = store::thread(tx.sql(), thread)? else {
        return Ok(());
    };
    if summary.title == title || store::title_settled(tx.sql(), thread)? {
        return Ok(());
    }
    keep(tx, person, thread, title, summary.title)
}

/// Writes `title` for `thread`, which was called `was`.
fn keep(
    tx: &mut Tx<'_>,
    author: Participant,
    thread: ThreadId,
    title: String,
    was: String,
) -> Result<(), Error> {
    store::rename(tx.sql(), thread, &title, &was)?;
    let renamed = Fact::ThreadRenamed { thread, title, was };
    emit(tx, author, thread, &renamed)
}

/// Renames `thread` to `title`, or, with none or a blank one, to its
/// first message's title again. A title it has already is kept: nothing
/// is written but that it is settled.
pub fn rename(
    tx: &mut Tx<'_>,
    author: Participant,
    thread: ThreadId,
    title: Option<String>,
) -> Result<(), Error> {
    let (was, agent) = store::title_and_agent(tx.sql(), thread)?
        .ok_or_else(|| Refusal::not_found("There is no such Task."))?;
    // Also one the engine gave it that is longer than a Person's may be.
    if title
        .as_deref()
        .is_some_and(|kept| title::one_line(kept) == was)
    {
        return store::settle_title(tx.sql(), thread);
    }
    let title = match title::named(title.as_deref())? {
        Some(title) => title,
        None => {
            let (text, images) = store::first_message(tx.sql(), thread, agent)?
                .ok_or_else(|| Refusal::conflict("This Task has no message to name it by."))?;
            message::title(&text, &images)
        }
    };
    if title == was {
        return Ok(());
    }
    keep(tx, author, thread, title, was)
}

/// What a title for `thread` is asked of: its Harness, its settings, and
/// the prompt, from what the Thread says lately; none for no such Thread.
pub fn asking(
    sql: &rusqlite::Connection,
    thread: ThreadId,
) -> Result<Option<(String, Settings, String)>, Error> {
    let Some(summary) = store::thread(sql, thread)? else {
        return Ok(None);
    };
    let Some(agent) = store::agent_of(sql, thread)? else {
        return Ok(None);
    };
    let messages = store::latest_messages(sql, thread, agent, title::MESSAGES)?;
    let reply = store::latest_reply(sql, thread, agent)?;
    let plan = store::latest_plan(sql, thread)?;
    let prompt = title::prompt(&messages, reply.as_deref(), &plan, &summary.title);
    Ok(Some((
        summary.harness,
        store::settings(sql, thread)?,
        prompt,
    )))
}

/// The folder a title is written in, made if need be: one of its own in
/// the Project's data, never the Project's folder, so a Harness reads nothing
/// of the Project's there, as Claude Code reads its `CLAUDE.md`. The
/// prompt holds all the run needs.
pub async fn folder(data: &Path) -> std::io::Result<PathBuf> {
    let folder = data.join("titles");
    let made = folder.clone();
    blocking(move || std::fs::create_dir_all(made)).await?;
    Ok(folder)
}
