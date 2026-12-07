//! What a Person may do in a Thread, said once (ADR 0170): with each of
//! its turns, and what a message they send now does. A Thread as read
//! carries [`answer`], and [`heard`] says it again by `thread.can`
//! whenever a fact changed it, so no window works it out.
//!
//! The fact says what is the queue's: stop, try again, change, take back
//! and send now. Whether a turn forks or is gone back to (ADR 0027) turns
//! for every turn of a Thread at once, as its work starts and ends, so a
//! fact of it would grow with the Thread: a window works those two out
//! from what it has, and the checkpoints hold it to this.

use crate::model::{Can, Fact, Now, ThreadId, TurnCan, TurnId, TurnView};
use crate::{Error, rules, store};
use banda_kernel::{Participant, Tx};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// What a Person may do in a Thread now.
pub struct Answer {
    /// Its turns, each with what may be done with it.
    pub turns: Vec<TurnView>,
    /// What a message sent now does.
    pub now: Now,
    /// Its queue waits for a Person.
    pub held: bool,
}

/// What a Person may do in `thread` now, in one read.
pub fn answer(sql: &Connection, thread: ThreadId) -> Result<Answer, Error> {
    let mut turns = store::turns(sql, thread)?;
    let openers = store::openers(sql, thread)?;
    let held = store::held(sql, thread)?;
    let lanes = store::lanes_at_work(sql, thread)?;
    let now = match store::running(sql, thread)? {
        Some(running) => {
            // Only the Agent's own turn waits for its answer.
            let asks =
                running.opener.by_itself() && !store::open_questions(sql, running.id)?.is_empty();
            let known = rules::known(
                &turns,
                &openers,
                held,
                lanes,
                running.id,
                running.opener,
                running.stopping,
            );
            rules::now(Some(&known), asks)
        }
        None => rules::now(None, false),
    };
    rules::can(&mut turns, &openers, held, lanes, now);
    Ok(Answer { turns, now, held })
}

/// What was last said of a Thread, as its row keeps it: of its turns,
/// those a Person may do something with.
#[derive(Default, PartialEq, Serialize, Deserialize)]
struct Said {
    now: Option<Now>,
    turns: HashMap<TurnId, Can>,
}

/// What the fact says of a turn: all but fork and rewind.
fn queues(can: Can) -> Can {
    Can {
        fork: false,
        rewind: false,
        ..can
    }
}

/// Says what a Person may do in `thread` if `fact`, which `author` just
/// wrote, changed it: every fact of the module passes here. It names the
/// turns it changed for, and says nothing when nothing changed.
pub fn heard(
    tx: &mut Tx<'_>,
    author: Participant,
    thread: ThreadId,
    fact: &Fact,
) -> Result<(), Error> {
    if !moves(fact) {
        return Ok(());
    }
    // None of a Thread that is gone.
    let Some(before) = said(tx.sql(), thread)? else {
        return Ok(());
    };
    let Answer { turns, now, .. } = answer(tx.sql(), thread)?;
    let nothing = Can::default();
    let changed: Vec<TurnCan> = turns
        .iter()
        .filter(|turn| *before.turns.get(&turn.id).unwrap_or(&nothing) != queues(turn.can))
        .map(|turn| TurnCan {
            turn: turn.id,
            can: turn.can,
        })
        .collect();
    if changed.is_empty() && before.now == Some(now) {
        return Ok(());
    }
    let said = Said {
        now: Some(now),
        turns: (turns.iter())
            .map(|turn| (turn.id, queues(turn.can)))
            .filter(|(_, can)| *can != nothing)
            .collect(),
    };
    tx.sql().execute(
        "UPDATE agents_threads SET said = ?2 WHERE id = ?1",
        params![thread, store::json(&said)?],
    )?;
    let can = Fact::ThreadCan {
        thread,
        now,
        turns: changed,
    };
    crate::write_fact(tx, author, Some(thread), &can)
}

/// What was last said of `thread`: nothing yet, for one none was said of
/// or said in a shape this engine does not read; `None` for no such Thread.
fn said(sql: &Connection, thread: ThreadId) -> Result<Option<Said>, Error> {
    let kept: Option<Option<String>> = sql
        .query_row(
            "SELECT said FROM agents_threads WHERE id = ?1",
            params![thread],
            |row| row.get(0),
        )
        .optional()?;
    Ok(kept.map(|text| {
        text.and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default()
    }))
}

/// Whether `fact` may change what a Person may do: one of a turn, the
/// hold or a Question, or one that makes or takes away turns. What an Agent says as it works changes none of it.
fn moves(fact: &Fact) -> bool {
    matches!(
        fact,
        Fact::MessagePosted { .. }
            | Fact::MessageSteered { .. }
            | Fact::NoticePosted { .. }
            | Fact::TurnQueued { .. }
            | Fact::TurnStarted { .. }
            | Fact::TurnEnded { .. }
            | Fact::ThreadHeld { .. }
            | Fact::ThreadRewound { .. }
            | Fact::QuestionAsked { .. }
            | Fact::QuestionAnswered { .. }
            | Fact::QuestionClosed { .. }
    )
}
