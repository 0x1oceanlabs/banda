//! Going back in a Task to before a message (ADR 0027): whether it may,
//! and doing it.

use crate::model::{Fact, ThreadId, TurnId, TurnState};
use crate::{acp, emit, held, rules, store};
use banda_kernel::{Error, Participant, Refusal, Tx};

/// The Thread `turn` is of and the reply its session goes back to, none
/// before its first message, when it may go back to before `turn`'s
/// message; else why it may not.
pub(crate) fn rewinds_to(
    sql: &rusqlite::Connection,
    turn: TurnId,
) -> Result<(ThreadId, Option<String>), Error> {
    let found =
        store::turn(sql, turn)?.ok_or_else(|| Refusal::not_found("There is no such turn."))?;
    let thread = found.thread;
    let turns = store::turns(sql, thread)?;
    let lanes = store::lanes_at_work(sql, thread)?;
    rules::may_rewind(turn, &turns, &store::openers(sql, thread)?, lanes)?;
    // Its session goes back to the last reply before the message, or
    // starts anew before the first.
    let reply = store::named_reply_before(sql, thread, found.message)?;
    let ran_before = (turns.iter().take_while(|one| one.id != turn))
        .any(|one| one.state != TurnState::Withdrawn);
    if reply.is_none() && ran_before {
        let cannot = "Its Agent named no reply before this message to go back to.";
        return Err(Refusal::conflict(cannot).into());
    }
    Ok((thread, reply))
}

/// Goes back to before `turn`'s message; the Thread it went back in.
pub(crate) fn rewind(
    tx: &mut Tx<'_>,
    author: Participant,
    turn: TurnId,
) -> Result<ThreadId, Error> {
    let (thread, reply) = rewinds_to(tx.sql(), turn)?;
    if let Some(evidence) = store::evidence::<acp::Evidence>(tx.sql(), thread)? {
        let back = evidence.forked_at(acp::ForkAt { message: reply });
        store::set_evidence(tx.sql(), thread, &back)?;
    }
    store::rewind(tx.sql(), thread, turn, tx.now())?;
    // A held message whose Question went with those entries is refused.
    held::left(tx, thread, true)?;
    emit(tx, author, thread, &Fact::ThreadRewound { thread, turn })?;
    Ok(thread)
}
