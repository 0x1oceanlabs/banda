//! A message to another Project's Task that waits in this Project's
//! outbox (ADR 0166, decision 6): its machine does not answer now, its
//! Banda is older (ADR 0183, decision 5), or an earlier message of its
//! Task to that one waits still (#3048). Those of one Task to another go
//! under one key, so the outbox carries them in the order they were
//! written; as one arrives, or does not within [`elsewhere::WAITS_FOR`],
//! its Agent is told. `agents_queued` says which wait, written and cleared
//! here alone: by it the next one goes now or behind ([`behind`]). The
//! outbox holds back nothing for one held for an older Banda, so the one
//! behind it asks to wait as it does ([`carry`], `Outcome::Behind`). The
//! order is of messages sent one after another: two sent at once take
//! the road together, as ever.

use crate::elsewhere::{self, Asked, MINUTES};
use crate::model::{ThreadId, WaitsFor};
use crate::sent::{SentState, SentWent};
use crate::{Sent, sent, store, waits};
use banda_kernel::{
    AgentId, Call, CommandId, Effect, Error, ModuleProject, Outcome, ProjectId, Refusal, Settled,
    Tx, Undelivered,
};
use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};

/// The effect that carries an Agent's message to a Task whose machine did
/// not answer as it was sent.
pub(crate) const ASK: &str = "ask-elsewhere";

/// The [`ASK`] effect: `asked`, for the Project `to`, by `agent`, under
/// the command `id` it was sent with, so it arrives once.
#[derive(Deserialize, Serialize)]
struct Ask {
    id: CommandId,
    agent: AgentId,
    to: ProjectId,
    asked: Asked,
}

/// The outbox key of what the Task `from` wrote `to`, a Task as its
/// Project names it.
fn key(from: ThreadId, (project, to): (ProjectId, ThreadId)) -> String {
    format!("ask:{from}:{project}:{to}")
}

/// The Task a message queued under `key` waits for, which ends it.
fn waits_for(key: &str) -> Option<ThreadId> {
    key.rsplit(':').next()?.parse().ok()
}

/// Whether a message the Task `from` sent `to`, a Task as its Project
/// names it, waits in the outbox still: the next one to it goes behind
/// it, never before (#3048). One on the road waits nowhere, and one to
/// another Task, or of another Task, holds nothing back.
pub(crate) fn behind(
    sql: &Connection,
    from: ThreadId,
    to: (ProjectId, ThreadId),
) -> Result<bool, Error> {
    Ok(sql.query_row(
        "SELECT EXISTS (SELECT 1 FROM agents_queued WHERE key = ?1)",
        params![key(from, to)],
        |row| row.get(0),
    )?)
}

/// How many messages wait in this Project's outbox, by the Task they wait
/// for, the most first: its list's `arcs.waiting` (#3188).
pub(crate) fn waiting_by(sql: &Connection) -> Result<Vec<WaitsFor>, Error> {
    let mut keys = sql.prepare("SELECT key FROM agents_queued")?;
    let mut by = std::collections::BTreeMap::<ThreadId, u32>::new();
    // One of a key that names no Task counts for none, and fails no list.
    for key in keys.query_map([], |row| row.get::<_, String>(0))? {
        if let Some(thread) = waits_for(&key?) {
            *by.entry(thread).or_default() += 1;
        }
    }
    let mut waiting: Vec<_> = (by.into_iter())
        .map(|(thread, count)| WaitsFor { thread, count })
        .collect();
    waiting.sort_by_key(|one| std::cmp::Reverse(one.count));
    Ok(waiting)
}

/// The message queued under the command `id` waits no more: it was
/// carried, or came to nothing. Nor does what was queued under its key
/// before it: the outbox carries a key in order, and one behind a held
/// one waits with it ([`carry`]), so an earlier row is of an effect that
/// never ran here, as a Project opened from its file drops them. Where
/// one went by itself past a held one, by [`carry`]'s limit, that one's
/// row goes too, and the next takes the road.
fn gone(tx: &mut Tx<'_>, id: CommandId) -> Result<(), Error> {
    tx.sql().execute(
        "DELETE FROM agents_queued WHERE key = (SELECT key FROM agents_queued WHERE id = ?1)
            AND rowid <= (SELECT rowid FROM agents_queued WHERE id = ?1)",
        params![id.to_string()],
    )?;
    Ok(())
}

/// Queues `asked`, which `agent` sent a Task of `to` under the command
/// `id`, behind what its Task wrote that Task before, and answers what
/// its Agent is told: why it `waits`.
pub(crate) async fn keep(
    call: &Call,
    (id, agent, to): (CommandId, AgentId, ProjectId),
    asked: Asked,
    waits: String,
) -> Result<Sent, Refusal> {
    let (thread, entry) = (asked.thread, asked.asker.sent);
    let key = key(asked.asker.place.thread, (to, thread));
    let ask = Ask {
        id,
        agent,
        to,
        asked,
    };
    call.command(move |tx| {
        tx.sql().execute(
            "INSERT OR REPLACE INTO agents_queued (id, key) VALUES (?1, ?2)",
            params![id.to_string(), key],
        )?;
        // Said again, now that its list counts it as waiting (`waiting_by`).
        if let Some(entry) = entry {
            sent::again(tx, entry)?;
        }
        tx.enqueue(ASK, &key, &ask)
    })
    .await?;
    Ok(Sent {
        thread,
        turn: None,
        item: None,
        held: false,
        paused: Some(waits),
    })
}

/// Whether a message of the key of the one queued under the command
/// `id` was queued before it and waits still.
fn after_another(sql: &Connection, id: CommandId) -> Result<bool, Error> {
    Ok(sql.query_row(
        "SELECT EXISTS (SELECT 1 FROM agents_queued this JOIN agents_queued earlier
           ON earlier.key = this.key AND earlier.rowid < this.rowid
           WHERE this.id = ?1)",
        params![id.to_string()],
        |row| row.get(0),
    )?)
}

/// Carries a message that waits for its machine. As it arrives, or is
/// refused there, the Agent that wrote is told so in its Task. It goes
/// with its Project's trust as it stands now, under the command it was
/// sent with: one whose answer was lost on the way goes again under it,
/// and that machine keeps it once.
///
/// One with an earlier message of its key waiting still carries nothing
/// and waits behind it (#3048). The outbox runs a key in order, so that
/// earlier one is held for an older Banda, which may be updated by now
/// and not have said so: this one would arrive first. It asks at its
/// first try only. With none held before it the kernel counts a try and
/// runs it again, and then it goes: so a row an effect that never ran
/// here left, as in a Project opened from its file, holds back nothing.
/// A read that fails asks too: the kernel holds it only behind one that
/// is held. One limit: a try is counted too for a run cut short, and for
/// one whose held message woke as it ran. So one the engine restarted
/// under as it asked, or whose earlier one woke then and was held again,
/// goes by itself.
pub(crate) async fn carry(project: ModuleProject, effect: &Effect) -> Outcome {
    let Ok(Ask {
        id,
        agent,
        to,
        mut asked,
    }) = serde_json::from_value(effect.payload.clone())
    else {
        return Outcome::Fail("a message for another machine's Task that reads amiss".into());
    };
    let earlier = project.read(move |sql| after_another(sql, id));
    if effect.attempts == 0 && earlier.await.unwrap_or(true) {
        return Outcome::Behind;
    }
    asked.trusted = project.trusted();
    let thread = asked.thread;
    let Ok(params) = serde_json::to_value(&asked) else {
        return Outcome::Fail("a message that cannot be written".into());
    };
    let carried =
        elsewhere::deliver_once_more(&project, to, (id, Some(id)), "asked", agent, params).await;
    let went = sent::went(&carried);
    let says = match carried {
        Ok(sent) => {
            let waits = match serde_json::from_value::<Sent>(sent) {
                Ok(Sent { held: true, .. }) => {
                    " It waits there for that Task's Person to let it in."
                }
                Ok(Sent {
                    paused: Some(_), ..
                }) => " That Task's queue is paused.",
                _ => "",
            };
            format!(
                "Your message to the Task {thread} was delivered: its machine answers again.{waits}"
            )
        }
        Err(Undelivered::Held(older)) => return Outcome::Held(older),
        Err(Undelivered::Refused(refused)) if sent::unsure(&refused) => format!(
            "Your message to the Task {thread} may not have been delivered: {}",
            refused.message
        ),
        Err(Undelivered::Refused(refused)) if refused.code.is_final() => format!(
            "Your message to the Task {thread} was not delivered: {}",
            refused.message
        ),
        Err(Undelivered::Refused(refused)) => return Outcome::Retry(refused.message),
    };
    let told = move |tx: &mut Tx<'_>| {
        gone(tx, id)?;
        tell(tx, (&asked, agent), went, &says)
    };
    match project.write(told).await {
        Ok(()) => Outcome::Done,
        Err(error) => Outcome::Retry(error.to_string()),
    }
}

/// Tells `agent`, which sent `asked`, how it went: its entry moves as
/// `went` says, none where it is not known, and Banda `says` it in its
/// Task. Where that Task left as its message waited, the word goes after
/// it (#3461).
fn tell(
    tx: &mut Tx<'_>,
    (asked, agent): (&Asked, AgentId),
    went: Option<SentWent>,
    says: &str,
) -> Result<(), Error> {
    let from = asked.asker.place.thread;
    if store::thread(tx.sql(), from)?.is_none() {
        return sent::after_it(tx, asked, agent, went);
    }
    if let (Some(entry), Some(went)) = (asked.asker.sent, went) {
        sent::stands(tx, entry, asked.thread, went)?;
    }
    waits::tell(tx, from, says)
}

/// Tells the Agent whose message did not arrive, past
/// [`elsewhere::WAITS_FOR`], held for a machine that left the network, or
/// left behind as its Project came from a file, that it was not delivered.
/// A Task that had left by then hears nothing of the file's: the Project
/// it was made of, where that still runs, says how its message went.
pub(crate) fn settle(tx: &mut Tx<'_>, effect: &Effect, settled: &Settled) -> Result<(), Error> {
    let Ok(Ask {
        id, agent, asked, ..
    }) = serde_json::from_value(effect.payload.clone())
    else {
        return Ok(());
    };
    gone(tx, id)?;
    let from = asked.asker.place.thread;
    if *settled == Settled::Abandoned && store::thread(tx.sql(), from)?.is_none() {
        return Ok(());
    }
    let why = sent::unanswered(settled, MINUTES);
    let was = match settled {
        Settled::Abandoned => "was not sent from here",
        Settled::Failed(_) => "was not delivered",
    };
    let says = format!("Your message to the Task {} {was}: {why}.", asked.thread);
    let went = SentWent::because(SentState::Undelivered, why);
    tell(tx, (&asked, agent), Some(went), &says)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The Task a key waits for is read back from the key, and a key that
    /// names none counts for none.
    #[test]
    fn a_key_says_the_task_it_waits_for() {
        let (from, to) = (ThreadId::new(), ThreadId::new());
        assert_eq!(waits_for(&key(from, (ProjectId::new(), to))), Some(to));
        assert_eq!(waits_for("ask:not-a-task"), None);
    }
}
