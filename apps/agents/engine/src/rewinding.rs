//! A Task's history as ADR 0027 moves it: going back in it to before a
//! message, whether it may and doing it, and a fork of it at a turn's end.

use crate::model::{Fact, ThreadId, ThreadSummary, TurnId};
use crate::queue::turn_of;
use crate::rules::Event;
use crate::sending::{Starting, start_thread};
use crate::{Forked, acp, emit, held, rules, store};
use banda_kernel::{AgentId, Error, Participant, Refusal, Tx};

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
    let openers = store::openers(sql, thread)?;
    rules::may_go_from(Event::Rewind, turn, &turns, &openers, lanes)?;
    // Its session goes back to the last reply before the message, or
    // starts anew before the first it holds.
    let reply = store::named_reply_before(sql, thread, found.message)?;
    let ran_before = (turns.iter().take_while(|one| one.id != turn))
        .any(|one| !one.state.withdrawn() && !one.forgotten);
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

/// Forks the Thread of `turn`, an ended turn, at its end: a new Thread,
/// "<title> fork", on the same Harness and settings, with a copy of the
/// conversation to there, whose session is to be a fork of the Thread's at
/// the turn's last reply (ADR 0027).
pub(crate) fn fork(tx: &mut Tx<'_>, author: Participant, turn: TurnId) -> Result<Forked, Error> {
    let found = turn_of(tx, turn)?;
    let from = found.thread;
    let source = store::thread(tx.sql(), from)?
        .ok_or_else(|| Refusal::not_found("There is no such Task."))?;
    let title = format!("{} fork", source.title);
    let (thread, agent) = forked(tx, author, (source, turn), &title, None)?;
    store::set_forked_from(tx.sql(), thread, from)?;
    store::copy_turns(tx.sql(), (from, found.agent), turn, (thread, agent))?;
    Ok(Forked { thread, title })
}

/// A new Thread titled `title` whose session is to be a fork of `source`'s
/// at the last reply of `turn`, its ended turn, on the same Harness and
/// settings, in the same place: nothing said there is copied into it. With
/// `side_of`, the side chat of that Task (`sides.rs`).
fn forked(
    tx: &mut Tx<'_>,
    author: Participant,
    (source, turn): (ThreadSummary, TurnId),
    title: &str,
    side_of: Option<ThreadId>,
) -> Result<(ThreadId, AgentId), Error> {
    let from = source.id;
    let turns = store::turns(tx.sql(), from)?;
    let openers = store::openers(tx.sql(), from)?;
    let lanes = store::lanes_at_work(tx.sql(), from)?;
    rules::may_go_from(Event::Fork, turn, &turns, &openers, lanes)?;
    let cannot = || Refusal::conflict("Its Agent named no reply of this turn to fork from.");
    let message = store::last_named_reply(tx.sql(), from, turn)?.ok_or_else(cannot)?;
    let evidence: acp::Evidence = store::evidence(tx.sql(), from)?.ok_or_else(cannot)?;
    let settings = store::settings(tx.sql(), from)?;
    // As its Thread's mode was chosen, so is the fork's.
    let chosen = store::full_access(tx.sql(), from)?;
    // A fork is no one's child, whoever forked it: it names its source.
    let of = Starting {
        id: ThreadId::new(),
        harness: source.harness,
        title: title.to_owned(),
        parent: None,
        // A fork works where its source does.
        copy: source.copy.as_deref(),
        side_of,
    };
    let (thread, agent) = start_thread(tx, author, of, &settings, chosen)?;
    store::set_offer(tx.sql(), thread, &store::offer(tx.sql(), from)?)?;
    // Its session goes on from its source's, told of what that was.
    let told = store::told_from(tx.sql(), from)?;
    store::set_told_from(tx.sql(), thread, told.as_ref())?;
    let forked = evidence.forked_at(acp::ForkAt {
        message: Some(message),
    });
    store::set_evidence(tx.sql(), thread, &forked)?;
    Ok((thread, agent))
}

/// The side chat of `task` its Person opens: the latest, while the Task
/// went no further than that one knows, else a new one at the Task's last
/// turn that may fork.
pub(crate) fn side_chat(
    tx: &mut Tx<'_>,
    author: Participant,
    task: ThreadId,
) -> Result<Forked, Error> {
    let source = store::thread(tx.sql(), task)?
        .ok_or_else(|| Refusal::not_found("There is no such Task."))?;
    if store::sides::of(tx.sql(), task)?.is_some() {
        return Err(Refusal::conflict("A side chat has none of its own.").into());
    }
    let turns = crate::queue::answer(tx.sql(), task)?.turns;
    // With none that may, the latest says why.
    let turn = (turns.iter().rfind(|turn| turn.can.fork))
        .or(turns.last())
        .map(|turn| turn.id)
        .ok_or_else(|| Refusal::conflict("Its Agent has not replied yet."))?;
    let latest = store::sides::latest(tx.sql(), task, turn)?;
    let thread = match latest {
        Some(latest) => latest,
        None => {
            if store::running(tx.sql(), task)?.is_some() {
                let works = "A side chat opens once the Task's turn ends.";
                return Err(Refusal::conflict(works).into());
            }
            let (made, _) = forked(tx, author, (source, turn), store::sides::TITLE, Some(task))?;
            store::sides::link(tx.sql(), made, task, turn)?;
            made
        }
    };
    Ok(Forked {
        thread,
        title: store::sides::TITLE.to_owned(),
    })
}
