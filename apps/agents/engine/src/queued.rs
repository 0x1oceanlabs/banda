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
//! the road together, as ever. One of a turn of a member who is removed as
//! it waits goes no more ([`stop`]; #5369).

use crate::elsewhere::{self, Asked, MINUTES};
use crate::model::{ItemId, ThreadId, WaitsFor};
use crate::sent::{SentState, SentWent, Whose};
use crate::{Sent, sent, starters, store};
use banda_kernel::{
    AgentId, Call, CommandId, Effect, Error, ModuleProject, Outcome, PersonId, ProjectId, Refusal,
    Settled, Tx, Undelivered,
};
use rusqlite::{Connection, OptionalExtension, params};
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
/// before it hold the next one back: the outbox carries a key in order, and
/// one behind a held one waits with it ([`carry`]), so an earlier row is of
/// an effect that never ran here, as a Project opened from its file drops
/// them; or of a held one that this one went past by itself, by [`carry`]'s
/// limit. Its row stays, under no key: it says whose it is, and whether it
/// was stopped.
fn gone(sql: &Connection, id: CommandId) -> Result<(), Error> {
    let id = id.to_string();
    sql.execute(
        "UPDATE agents_queued SET key = ''
         WHERE key = (SELECT key FROM agents_queued WHERE id = ?1)
            AND rowid < (SELECT rowid FROM agents_queued WHERE id = ?1)",
        params![id],
    )?;
    sql.execute("DELETE FROM agents_queued WHERE id = ?1", params![id])?;
    Ok(())
}

/// The messages `person`'s turns wrote that wait still go no more, though they
/// be a member again: the next try of each ends it ([`carry`]).
pub(crate) fn stop(sql: &Connection, person: PersonId) -> Result<(), Error> {
    sql.execute(
        "UPDATE agents_queued SET stopped = 1 WHERE person = ?1",
        params![person],
    )?;
    Ok(())
}

/// Whose turn wrote the message queued under the command `id`, none for one
/// kept before, and whether it was stopped.
fn row(sql: &Connection, id: CommandId) -> Result<(Option<PersonId>, bool), Error> {
    let row = sql.query_row(
        "SELECT person, stopped FROM agents_queued WHERE id = ?1",
        params![id.to_string()],
        |row| Ok((row.get(0)?, row.get(1)?)),
    );
    Ok(row.optional()?.unwrap_or_default())
}

/// Whose `asked` is, queued under the command `id`, and whether it was
/// stopped: whose turn wrote it, as was kept with it, else as its Task says
/// ([`sent::whose`]).
fn stands(sql: &Connection, id: CommandId, asked: &Asked) -> Result<(Whose, bool), Error> {
    let (person, stopped) = row(sql, id)?;
    let whose = match person {
        Some(_) => Whose::Of(person),
        None => {
            let from = (asked.asker.place.thread, asked.asker.sent);
            sent::whose(sql, from, asked.thread)?
        }
    };
    Ok((whose, stopped))
}

/// Queues `asked`, which `agent` sent a Task of `to` under the command
/// `id` and shows as `entry`, behind what its Task wrote that Task before, and answers what
/// its Agent is told: why it `waits`.
pub(crate) async fn keep(
    call: &Call,
    (id, agent, to): (CommandId, AgentId, ProjectId),
    (asked, entry): (Asked, ItemId),
    waits: String,
) -> Result<Sent, Refusal> {
    let thread = asked.thread;
    let key = key(asked.asker.place.thread, (to, thread));
    let ask = Ask {
        id,
        agent,
        to,
        asked,
    };
    call.command(move |tx| {
        let from = ask.asked.asker.place.thread;
        // Kept as it went, but where that could not be written.
        let person = sent::keep(tx.sql(), from, entry, thread)?;
        tx.sql().execute(
            "INSERT OR REPLACE INTO agents_queued (id, key, person, at) VALUES (?1, ?2, ?3, ?4)",
            params![id.to_string(), key, person, tx.now()],
        )?;
        // Said again, now that its list counts it as waiting (`waiting_by`).
        sent::again(tx, entry)?;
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
/// `id` was queued before it and waits still. One that was gone past is
/// under no key ([`gone`]), and behind no other.
fn after_another(sql: &Connection, id: CommandId) -> Result<bool, Error> {
    Ok(sql.query_row(
        "SELECT EXISTS (SELECT 1 FROM agents_queued this JOIN agents_queued earlier
           ON earlier.key = this.key AND earlier.rowid < this.rowid
           WHERE this.id = ?1 AND this.key <> '')",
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
    let read = asked.clone();
    let here = project.clone();
    let stands = project.read(move |sql| {
        let (whose, stopped) = stands(sql, id, &read)?;
        let over = |person| starters::gone::is_over(sql, &here, person);
        let over = whose.person().map(over).transpose()?;
        Ok((whose, stopped || over.unwrap_or_default()))
    });
    let (whose, stopped) = match stands.await {
        Ok(stands) => stands,
        Err(error) => return Outcome::Retry(error.to_string()),
    };
    let person = whose.person();
    if stopped {
        let ended = project.write(move |tx| {
            gone(tx.sql(), id)?;
            unsent(tx, &asked, agent)
        });
        return match ended.await {
            Ok(()) => Outcome::Done,
            Err(error) => Outcome::Retry(error.to_string()),
        };
    }
    asked.trusted = project.trusted();
    let thread = asked.thread;
    let Ok(params) = serde_json::to_value(&asked) else {
        return Outcome::Fail("a message that cannot be written".into());
    };
    let (ids, by) = ((id, Some(id)), (agent, person));
    let carried = elsewhere::deliver_once_more(&project, to, ids, "asked", by, params).await;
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
        let (_, stopped) = row(tx.sql(), id)?;
        gone(tx.sql(), id)?;
        // No news where its Person was removed as it went.
        let says = (!stopped).then_some(says.as_str());
        tell(tx, (&asked, agent, whose), went, says)
    };
    match project.write(told).await {
        Ok(()) => Outcome::Done,
        Err(error) => Outcome::Retry(error.to_string()),
    }
}

/// The entry of `asked`, which was stopped as its Person was removed, says
/// so. It is no news for its Agent: whose turn wrote it left.
fn unsent(tx: &mut Tx<'_>, asked: &Asked, agent: AgentId) -> Result<(), Error> {
    let went = SentWent::because(SentState::Undelivered, sent::LEFT);
    tell(tx, (asked, agent, Whose::Unsure), Some(went), None)
}

/// Tells `agent`, which sent `asked`, how it went: its entry moves as
/// `went` says, none where it is not known, and Banda `says` it in its
/// Task, none where that is no news. Where that Task left as its message
/// waited, the word goes after it (#3461). It is news for whose it is.
fn tell(
    tx: &mut Tx<'_>,
    (asked, agent, whose): (&Asked, AgentId, Whose),
    went: Option<SentWent>,
    says: Option<&str>,
) -> Result<(), Error> {
    if sent::went_on(tx, asked, agent, went)?
        && let Some(says) = says
    {
        sent::tell(tx, asked.asker.place.thread, whose, says)?;
    }
    Ok(())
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
    let (whose, stopped) = stands(tx.sql(), id, &asked)?;
    gone(tx.sql(), id)?;
    let from = asked.asker.place.thread;
    if *settled == Settled::Abandoned && store::thread(tx.sql(), from)?.is_none() {
        return Ok(());
    }
    if stopped {
        return unsent(tx, &asked, agent);
    }
    let why = sent::unanswered(settled, MINUTES);
    let was = match settled {
        Settled::Abandoned => "was not sent from here",
        Settled::Failed(_) => "was not delivered",
    };
    let says = format!("Your message to the Task {} {was}: {why}.", asked.thread);
    let went = SentWent::because(SentState::Undelivered, why);
    tell(tx, (&asked, agent, whose), Some(went), Some(&says))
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
        assert_eq!(waits_for(""), None);
    }

    /// One that went by itself past a held one leaves that one stopped and
    /// its Person's, and holds back nothing of the key (#5369).
    #[test]
    fn a_held_message_another_went_past_is_whose_it_was() {
        let sql = crate::starters::tests::migrated();
        let (from, to) = (ThreadId::new(), (ProjectId::new(), ThreadId::new()));
        let (held, past, ann) = (CommandId::new(), CommandId::new(), PersonId::new());
        for id in [held, past] {
            // The first ends before the next is sent.
            stop(&sql, ann).unwrap();
            let row = "INSERT INTO agents_queued (id, key, person, at) VALUES (?1, ?2, ?3, 1)";
            let row_of = params![id.to_string(), key(from, to), ann];
            sql.execute(row, row_of).unwrap();
        }
        gone(&sql, past).unwrap();
        assert_eq!(row(&sql, held).unwrap(), (Some(ann), true));
        assert_eq!(row(&sql, past).unwrap(), (None, false));
        assert!(!behind(&sql, from, to).unwrap());
        // Nor does it hold back one of another Task that was gone past.
        let (other, last) = (CommandId::new(), CommandId::new());
        let to = (ProjectId::new(), ThreadId::new());
        for id in [other, last] {
            let row = "INSERT INTO agents_queued (id, key, person, at) VALUES (?1, ?2, ?3, 2)";
            sql.execute(row, params![id.to_string(), key(from, to), ann])
                .unwrap();
        }
        assert!(after_another(&sql, last).unwrap());
        gone(&sql, last).unwrap();
        assert!(!after_another(&sql, other).unwrap());
    }
}
