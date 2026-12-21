//! A Task's side chats (ADR 0209, #4909): a Thread beside a Task where its
//! Person talks with an Agent that knows it, and the Task hears none of
//! it. Its session is a fork of the Task's (`rewinding::forked`), so it is
//! told nothing of what was said there, and no entry is copied. It is a
//! Thread as any other, but no Task of the Project's: the store's list
//! leaves it out (`store::thread_rows`), what it asks its Person stands
//! with its Task's Questions (`listing::asking`), and it is deleted with
//! its Task. Which Task it is of, and the turn it knows it to, only this
//! file writes.

use crate::model::{Fact, ThreadId};
use crate::{Forked, emit, queue, rewinding, store};
use banda_kernel::{Error, Participant, ProjectId, Refusal, Tx};
use rusqlite::{Connection, OptionalExtension, params};

/// What a side chat is called, in its tab and where it asks.
pub(crate) const TITLE: &str = "Side chat";

/// What its Agent reads before each message there: its session is a copy
/// of the Task's, and knows nothing else of where it is. Before the
/// message and not in the system prompt, which stays the Task's, so the
/// fork reads the prompt cache the Task wrote.
const TOLD: &str = "This is a side chat of your Task: your Person talks with you beside it, \
    and the Task's own conversation hears none of this. Answer what they ask here, and read \
    and search as you need. Do not go on with the Task's work, and change files or anything \
    else only when they ask for it here. What the Task asked them, they answer there.";

/// `text`, written to a side chat, as its Agent reads it.
pub(crate) fn told(text: &str) -> String {
    format!("{TOLD}\n\n{text}")
}

/// The Task `thread` is a side chat of, if it is one.
pub(crate) fn of(sql: &Connection, thread: ThreadId) -> Result<Option<ThreadId>, Error> {
    Ok(sql
        .prepare_cached("SELECT side_of FROM agents_threads WHERE id = ?1")?
        .query_row(params![thread], |row| row.get(0))
        .optional()?
        .flatten())
}

/// The side chats of `task`, the first made first.
pub(crate) fn beside(sql: &Connection, task: ThreadId) -> Result<Vec<ThreadId>, Error> {
    let mut read = sql
        .prepare_cached("SELECT id FROM agents_threads WHERE side_of = ?1 ORDER BY created_at, id")?;
    let sides = read.query_map(params![task], |row| row.get(0))?;
    Ok(sides.collect::<rusqlite::Result<_>>()?)
}

/// The side chat of `task` its Person opens: the latest, while the Task
/// went no further than that one knows, else a new one at the Task's last
/// turn that may fork.
pub(crate) fn open(
    tx: &mut Tx<'_>,
    author: Participant,
    task: ThreadId,
) -> Result<Forked, Error> {
    let source = store::thread(tx.sql(), task)?
        .ok_or_else(|| Refusal::not_found("There is no such Task."))?;
    if of(tx.sql(), task)?.is_some() {
        return Err(Refusal::conflict("A side chat has none of its own.").into());
    }
    let turns = queue::answer(tx.sql(), task)?.turns;
    // With none that may, the latest says why.
    let turn = (turns.iter().rfind(|turn| turn.can.fork))
        .or(turns.last())
        .map(|turn| turn.id)
        .ok_or_else(|| Refusal::conflict("Its Agent has not replied yet."))?;
    let latest: Option<ThreadId> = (tx.sql())
        .query_row(
            "SELECT id FROM agents_threads WHERE side_of = ?1 AND side_at = ?2
             ORDER BY created_at DESC, id DESC LIMIT 1",
            params![task, turn],
            |row| row.get(0),
        )
        .optional()?;
    let thread = match latest {
        Some(latest) => latest,
        None => {
            if store::running(tx.sql(), task)?.is_some() {
                let works = "A side chat opens once the Task's turn ends.";
                return Err(Refusal::conflict(works).into());
            }
            let (made, _) = rewinding::forked(tx, author, (source, turn), TITLE, Some(task))?;
            tx.sql().execute(
                "UPDATE agents_threads SET side_of = ?2, side_at = ?3 WHERE id = ?1",
                params![made, task, turn],
            )?;
            made
        }
    };
    Ok(Forked {
        thread,
        title: TITLE.to_owned(),
    })
}

/// The Task of `task` left the Project `here` for another place: its side
/// chats stay, as Tasks of their own, so what was said in them is found.
pub(crate) fn left(
    tx: &mut Tx<'_>,
    author: Participant,
    task: ThreadId,
    here: ProjectId,
) -> Result<(), Error> {
    let title = store::title(tx.sql(), task)?.unwrap_or_default();
    for side in beside(tx.sql(), task)? {
        tx.sql().execute(
            "UPDATE agents_threads SET side_of = NULL, side_at = NULL, title = ?2 WHERE id = ?1",
            params![side, format!("{TITLE}: {title}")],
        )?;
        // Every list reads itself again.
        let arrived = Fact::ThreadArrived {
            thread: side,
            from: here,
            machine: None,
        };
        emit(tx, author, side, &arrived)?;
    }
    Ok(())
}
