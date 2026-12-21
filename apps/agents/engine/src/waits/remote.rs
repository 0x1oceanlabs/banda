//! Both ends of a wait on another Project's Task (ADR 0212). The
//! waiting Project numbers requests in commit order. A command ID
//! identifies a retry, but says nothing about that order.

use super::{TASK, Waiting, meant, of_task, on_a_task, tell_both, wait};
use crate::elsewhere::{self, Place, RemoteWatch};
use crate::model::{ThreadId, TurnId};
use crate::rules::message::own_thread;
use crate::{store, wakes};
use banda_kernel::{AgentId, Call, Code, Error, Participant, Refusal, Tx};

/// Keep the wait before asking across the network. Even the news that
/// completes it can come back before the registration's answer.
pub async fn watch(
    call: &Call,
    agent: AgentId,
    on: Place,
    to: Option<String>,
) -> Result<Waiting, Refusal> {
    let by = call.participant();
    let (thread, request) = call
        .command(move |tx| {
            let thread = own_thread(store::thread_of(tx.sql(), agent)?)?;
            on_a_task(tx, by, thread, on.thread, to.as_deref())?;
            let request = store::begin_watch(tx.sql(), thread, on)?;
            Ok((thread, request))
        })
        .await?;
    let reply = elsewhere::register(call, thread, on, request).await;
    let agreed = reply.as_ref().ok().map(|answer| answer.watch.is_some());
    call.project()
        .write(move |tx| {
            if let Some(numbered) = agreed {
                return store::watch_agreed(tx.sql(), request, numbered);
            }
            // A refusal undoes only what this call wrote. A later request
            // may already have succeeded, even for this same pair of Tasks.
            let latest = store::remote_wait(tx.sql(), thread, on.thread)?.and_then(|w| w.latest);
            if latest.is_some_and(|w| w.watch == request) {
                wait(tx, by, thread, (TASK, &on.thread.to_string(), None), None)?;
            } else {
                store::take_earlier_watch(tx.sql(), thread, on, request)?;
            }
            Ok(())
        })
        .await?;
    Ok(Waiting {
        goes_on: reply?.goes_on,
        at: None,
        waits: None,
    })
}

/// Resolve the request and write its notice in the same transaction.
/// Ending or cancelling the wait forgets its earlier requests too.
/// An Arc also hears the turn that took an answer it pointed at, once,
/// even without a matching wait (#4673).
pub fn ended_elsewhere(
    tx: &mut Tx<'_>,
    by: Participant,
    thread: ThreadId,
    on: Place,
    watch: Option<RemoteWatch>,
    news: Option<&str>,
    follows: Option<TurnId>,
) -> Result<(), Error> {
    let waiting = store::remote_wait(tx.sql(), thread, on.thread)?;
    let latest = waiting.as_ref().and_then(|w| w.latest.as_ref());
    // A Task lands here before its old Project sends news of the move.
    // That news still ends the remote wait. An explicit local wait has
    // already discarded its remote requests in `on_task`.
    if latest.is_none() && store::thread(tx.sql(), on.thread)?.is_some() {
        return Ok(());
    }
    let first = match follows {
        Some(turn) => wakes::first_of_answer(tx, thread, on.thread, turn)?,
        None => false,
    };
    let current = match (latest, watch) {
        (Some(current), _) if current.project != on.project => None,
        (Some(current), Some(received)) if current.watch == received => waiting.as_ref(),
        // An older engine may send news before it answers. Let its
        // outbox retry after the answer tells us which rule to use.
        (Some(current), None) if current.numbered.is_none() => {
            return Err(Refusal::new(
                Code::Busy,
                "The other Project has yet to confirm this watch.",
            )
            .into());
        }
        (Some(current), None) if current.numbered == Some(false) => waiting.as_ref(),
        (None, None) => waiting.as_ref(), // A wait kept before engines numbered them.
        _ => None,
    };
    let says = of_task("ended its turn or left");
    let Some(current) = current else {
        // The same turn can be both an earlier watch and an answer
        // the Arc follows. Consume both, but tell it only once.
        let earlier = match (latest, watch) {
            (Some(current), Some(received)) if received.number < current.watch.number => {
                store::take_earlier_watch(tx.sql(), thread, on, received)?
            }
            _ => false,
        };
        if (earlier || first)
            && let Some(news) = news
        {
            let reads = if earlier {
                format!("Your current watch stays on. News of an earlier watch follows.\n\n{news}")
            } else if waiting.is_some() {
                format!(
                    "Your current watch stays on. News of a Question you pointed at follows.\n\n{news}"
                )
            } else {
                news.to_owned()
            };
            tell_both(tx, thread, &says, Some(&reads), Some(on.thread), "", None)?;
        }
        return Ok(());
    };
    // A direct answer travels by itself. Still tell the Agent what it
    // meant to do, in its Task alone.
    let meant = meant(None, current.words.as_deref());
    let ended = format!("The watch on Task {} ended.", on.thread);
    if let Some(reads) = news.or((!meant.is_empty()).then_some(ended.as_str())) {
        tell_both(
            tx,
            thread,
            &says,
            Some(reads),
            Some(on.thread),
            &meant,
            None,
        )?;
    }
    wait(tx, by, thread, (TASK, &on.thread.to_string(), None), None)
}
