//! A Task's history as ADR 0027 moves it: going back in it to before a
//! message, whether it may and doing it, and a fork of it at a turn's end.

use crate::handoff::{self, SideHistory};
use crate::model::{Fact, Moved, ThreadId, ThreadSummary, TurnId};
use crate::queue::turn_of;
use crate::rules::Event;
use crate::sending::{Starting, start_thread};
use crate::{Forked, acp, effects, emit, held, rules, starters, store};
use banda_kernel::{AgentId, Error, Participant, Refusal, Tx};
use rusqlite::Connection;

/// The Thread `turn` is of and the reply its session goes back to, none
/// before its first message, when it may go back to before `turn`'s
/// message; else why it may not.
pub(crate) fn rewinds_to(
    sql: &Connection,
    turn: TurnId,
) -> Result<(ThreadId, Option<String>), Error> {
    let found =
        store::turn(sql, turn)?.ok_or_else(|| Refusal::not_found("There is no such turn."))?;
    let thread = found.thread;
    let turns = store::turns(sql, thread)?;
    let lanes = store::lanes_at_work(sql, thread)?;
    let openers = store::openers(sql, thread)?;
    rules::may_go_from(Event::Rewind, turn, &turns, &openers, lanes)?;
    // A side chat rebuilds from its retained entries. Even an unnamed
    // reply can be kept, unlike a session forked at a reply by ID.
    if store::sides::of(sql, thread)?.is_some() {
        return Ok((thread, None));
    }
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

/// Normally a fork takes its context from the session. A new session
/// reads the same turns from the log, bounded at the tab's opening.
fn snapshot(sql: &Connection, task: ThreadId, at: TurnId) -> Result<SideHistory, Error> {
    Ok(SideHistory::of(&store::ended_items(sql, task, Some(at))?))
}

pub(crate) fn side_history(sql: &Connection, side: ThreadId) -> Result<Option<SideHistory>, Error> {
    use store::sides::Source;
    match store::sides::source(sql, side)? {
        None => Ok(None),
        Some(Source::Saved(history)) => Ok(Some(history)),
        Some(Source::Through(task, at)) => snapshot(sql, task, at).map(Some),
    }
}

/// Goes back to before `turn`'s message; the Thread it went back in.
pub(crate) fn rewind(
    tx: &mut Tx<'_>,
    author: Participant,
    turn: TurnId,
) -> Result<ThreadId, Error> {
    let (thread, reply) = rewinds_to(tx.sql(), turn)?;
    let evidence = store::evidence::<acp::Evidence>(tx.sql(), thread)?;
    if store::sides::of(tx.sql(), thread)?.is_some() {
        // Even a rewind past the /clear divider must leave the Task's
        // context forgotten, including in tabs from before ADR 0209's
        // fallback was available.
        let kept = store::ended_items(tx.sql(), thread, None)?;
        if handoff::after_clear(&kept).len() != kept.len() {
            store::sides::keep(tx.sql(), thread, &SideHistory::of(&[]))?;
        }
        // After a handoff, even a named reply can belong to a different
        // session. Rebuild from the original Task and surviving side
        // entries. Discard parked sessions and undelivered prompts even
        // when the new Harness failed before it opened a session.
        let fresh = evidence.map(|e| e.forked_at(acp::ForkAt { message: None }));
        let none = std::collections::BTreeMap::<String, acp::Evidence>::new();
        store::set_sessions(tx.sql(), thread, fresh.as_ref(), &none)?;
        store::set_arrival(tx.sql(), thread, None::<&crate::effects::Arrived>)?;
    } else {
        for (chat, at) in store::sides::losing(tx.sql(), thread, turn)? {
            let history = snapshot(tx.sql(), thread, at)?;
            store::sides::keep(tx.sql(), chat, &history)?;
        }
        if let Some(evidence) = evidence {
            let back = evidence.forked_at(acp::ForkAt { message: reply });
            store::set_evidence(tx.sql(), thread, &back)?;
        }
    }
    starters::wrote::keep_writers(tx.sql(), thread)?;
    store::rewind(tx.sql(), thread, turn, tx.now())?;
    store::sides::rewound(tx.sql(), thread, turn)?;
    // A held message whose Question went with those entries is refused.
    held::left(tx, thread, true)?;
    emit(tx, author, thread, &Fact::ThreadRewound { thread, turn })?;
    Ok(thread)
}

/// How the title of a fork ends. One deleted is known by that alone in a log
/// (`starters/wrote/logged.rs`), an older one too: another word joins it there.
pub(crate) const FORK: &str = " fork";

/// Forks the Thread of `turn`, an ended turn, at its end: a new Thread,
/// "<title> fork", on the same Harness and settings, with a copy of the
/// conversation to there, whose session is to be a fork of the Thread's at
/// the turn's last reply (ADR 0027).
pub(crate) fn fork(tx: &mut Tx<'_>, author: Participant, turn: TurnId) -> Result<Forked, Error> {
    let found = turn_of(tx, turn)?;
    let from = found.thread;
    let turns = store::turns(tx.sql(), from)?;
    let openers = store::openers(tx.sql(), from)?;
    let lanes = store::lanes_at_work(tx.sql(), from)?;
    rules::may_go_from(Event::Fork, turn, &turns, &openers, lanes)?;
    let source = store::thread(tx.sql(), from)?
        .ok_or_else(|| Refusal::not_found("There is no such Task."))?;
    let title = source.title.clone() + FORK;
    let (thread, agent) = forked(tx, author, (source, Some(turn)), &title, None)?;
    store::set_forked_from(tx.sql(), thread, from)?;
    starters::wrote::keep_forked(tx.sql(), thread, from)?;
    store::copy_turns(tx.sql(), (from, found.agent), turn, (thread, agent))?;
    Ok(Forked { thread, title })
}

/// A new Thread titled `title` whose session is to be a fork of `source`'s
/// at the last reply of `turn`, its ended turn, on the same Harness and
/// settings, in the same place: nothing said there is copied into it. With
/// `side_of`, the side chat of that Task (`store/sides.rs`), which can
/// instead take the history from the log when the reply is unnamed.
/// Before the first turn ends the new session starts empty.
fn forked(
    tx: &mut Tx<'_>,
    author: Participant,
    (source, turn): (ThreadSummary, Option<TurnId>),
    title: &str,
    side_of: Option<ThreadId>,
) -> Result<(ThreadId, AgentId), Error> {
    let from = source.id;
    let settings = store::settings(tx.sql(), from)?;
    // As its Thread's mode was chosen, so is the fork's.
    let chosen = store::full_access(tx.sql(), from)?;
    // A fork is no one's child, whoever forked it: it names its source.
    let of = Starting {
        id: ThreadId::new(),
        harness: source.harness.clone(),
        title: title.to_owned(),
        parent: None,
        // A fork works where its source does.
        copy: source.copy.as_deref(),
        side_of,
    };
    let (thread, agent) = start_thread(tx, author, of, &settings, chosen)?;
    store::keep_from_file(tx.sql(), thread, from)?;
    store::arc_talk::take(tx.sql(), thread, from)?;
    store::set_offer(tx.sql(), thread, &store::offer(tx.sql(), from)?)?;
    let Some(turn) = turn else {
        return Ok((thread, agent));
    };
    let evidence = store::evidence::<acp::Evidence>(tx.sql(), from)?;
    if side_of.is_some() && !side_can_fork(tx.sql(), &source, turn, evidence.as_ref())? {
        return Ok((thread, agent));
    }
    let at = store::last_named_reply(tx.sql(), from, turn)?
        .zip(evidence)
        .filter(|(_, evidence)| side_of.is_none() || !evidence.no_fork());
    let Some((message, evidence)) = at else {
        if side_of.is_none() {
            let why = "Its Agent named no reply of this turn to fork from.";
            return Err(Refusal::conflict(why).into());
        }
        // Take the bounded context now. The Person can rewind the Task
        // before writing in the side chat (ADR 0209).
        let history = snapshot(tx.sql(), from, turn)?;
        store::sides::keep(tx.sql(), thread, &history)?;
        return Ok((thread, agent));
    };
    // Its session goes on from its source's, told of what that was.
    let told = store::told_from(tx.sql(), from)?;
    store::set_told_from(tx.sql(), thread, told.as_ref())?;
    let forked = evidence.forked_at(acp::ForkAt {
        message: Some(message),
    });
    store::set_evidence(tx.sql(), thread, &forked)?;
    Ok((thread, agent))
}

/// The last ended turn can name a reply in a different session if the
/// first turn on a new Harness is running. A move can also keep the
/// session under a new account. Check both ends of that move.
fn side_can_fork(
    sql: &Connection,
    source: &ThreadSummary,
    turn: TurnId,
    session: Option<&acp::Evidence>,
) -> Result<bool, Error> {
    let (retained, ran) = store::sides::retained(sql, source.id, turn)?;
    if !retained {
        return Ok(false);
    }
    if ran.as_deref() == Some(source.harness.as_str()) {
        return Ok(true);
    }
    let Some(session) = session.filter(|e| e.harness() == source.harness) else {
        return Ok(false);
    };
    Ok(match ran {
        // Older copies made by Fork have no account on their turns.
        None => session.forks(),
        Some(ran) => store::arrival::<effects::Arrived>(sql, source.id)?.is_some_and(|arrival| {
            let (from, to, how) = arrival.divider;
            from == ran && to == source.harness && how == Moved::Same
        }),
    })
}

/// The side chat of `task` its Person opens: the latest, while the Task
/// went no further than that one knows, else a new one at its last ended
/// turn. Unlike Fork, this copies no entries or lanes and need not wait for
/// them. Never use a reply from a turn still running.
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
    let turn = store::latest_ended(tx.sql(), task)?;
    if turn.is_none() && store::running(tx.sql(), task)?.is_none() {
        return Err(Refusal::conflict("Its Agent has not replied yet.").into());
    }
    let latest = store::sides::latest(tx.sql(), task, turn)?;
    let thread = match latest {
        Some(latest) => latest,
        None => {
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
