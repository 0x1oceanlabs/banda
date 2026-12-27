//! Both ends of a wait on another Project's Task (ADR 0212). The
//! waiting Project numbers requests in commit order. A command ID
//! identifies a retry, but says nothing about that order.

use super::{
    ELSEWHERE, TASK, Waiting, asked_by, meant, of_task, on_a_task, tell_both, tell_watchers,
    turn_news, wait,
};
use crate::elsewhere::{self, Place, RemoteWatch};
use crate::model::{ThreadId, TurnId};
use crate::rules::message::own_thread;
use crate::{sent, store, wakes};
use banda_kernel::{
    AgentId, Call, Code, CommandId, Effect, Error, ModuleProject, Outcome, Participant, Refusal,
    Tx, Undelivered,
};

/// The effect that finishes a registration cut short, by its number: the
/// engine restarted, or its caller went away, before its answer was kept
/// (#4952).
pub const WATCH: &str = "watch-elsewhere";

/// A registration whose answer is not kept yet, of the Task of `agent` on
/// `on`. Dropped so, as its caller went away, it is finished from the
/// outbox.
struct Asking {
    project: Option<ModuleProject>,
    agent: AgentId,
    on: ThreadId,
}

impl Drop for Asking {
    fn drop(&mut self) {
        let (Some(project), Ok(runtime)) =
            (self.project.take(), tokio::runtime::Handle::try_current())
        else {
            return;
        };
        let (agent, on) = (self.agent, self.on);
        runtime.spawn(async move {
            // Behind the write of the wait, which may go on with no caller.
            let queued = project.write(move |tx| {
                let thread = store::thread_of(tx.sql(), agent)?;
                ask_again(tx, |one| Some(one.thread) == thread && one.on.thread == on)
            });
            // Unwritten, it is found as the Project opens next.
            if let Err(error) = queued.await {
                tracing::warn!(%error, "a watch cut short is not finished yet");
            }
        });
    }
}

/// Keep the wait before asking across the network. Even the news that
/// completes it can come back before the registration's answer.
pub async fn watch(
    call: &Call,
    agent: AgentId,
    on: Place,
    to: Option<String>,
) -> Result<Waiting, Refusal> {
    let by = call.participant();
    let mut asking = Asking {
        project: Some(call.project().clone()),
        agent,
        on: on.thread,
    };
    let (thread, request) = call
        .command(move |tx| {
            let thread = own_thread(store::thread_of(tx.sql(), agent)?)?;
            on_a_task(tx, by, thread, on.thread, to.as_deref())?;
            let request = store::begin_watch(tx.sql(), thread, on)?;
            Ok((thread, request))
        })
        .await?;
    let id = call.command_id()?;
    let (task, to) = ((thread, agent, None), (on, request));
    let reply = elsewhere::register(call.project(), id, task, to, None)
        .await
        .map_err(Refusal::from);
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
    asking.project = None;
    Ok(Waiting {
        goes_on: reply?.goes_on,
        at: None,
        waits: None,
        answer: None,
    })
}

/// Queues each registration the last run of the engine left with no answer
/// (#4952), as the Project opens, when no call is asking.
pub fn unfinished(tx: &mut Tx<'_>) -> Result<(), Error> {
    ask_again(tx, |_| true)
}

/// Queues the registrations cut short that `which` says.
fn ask_again(tx: &mut Tx<'_>, which: impl Fn(&store::Unconfirmed) -> bool) -> Result<(), Error> {
    for one in store::unconfirmed(tx.sql())?.into_iter().filter(which) {
        // One wait's go in order: the next finds what the last one did.
        let key = format!("{}:{}", one.on.line("register"), one.thread);
        tx.enqueue(WATCH, &key, &one.watch)?;
    }
    Ok(())
}

/// The wait that `watch` asks for, if it still waits for its answer, with
/// its Agent: not one that ended, was asked anew or was confirmed meanwhile.
fn still_asking(
    sql: &rusqlite::Connection,
    watch: RemoteWatch,
) -> Result<Option<(store::Unconfirmed, AgentId)>, Error> {
    let mut asking = store::unconfirmed(sql)?.into_iter();
    let Some(one) = asking.find(|one| one.watch == watch) else {
        return Ok(None);
    };
    Ok(store::agent_of(sql, one.thread)?.map(|agent| (one, agent)))
}

/// Finishes a registration cut short: the same request under its number,
/// so the other Project takes it once (ADR 0212), and how long ago it was
/// asked, so a turn that ended since is told. Refused, the wait ends and
/// its Agent is told why, as no call of its waits for the answer.
pub async fn finish(project: ModuleProject, effect: &Effect) -> Outcome {
    let Ok(watch) = serde_json::from_value::<RemoteWatch>(effect.payload.clone()) else {
        return Outcome::Fail("a watch to finish that reads amiss".into());
    };
    let (one, agent) = match project.read(move |sql| still_asking(sql, watch)).await {
        Ok(Some(asking)) => asking,
        Ok(None) => return Outcome::Done,
        Err(error) => return Outcome::Retry(error.to_string()),
    };
    // Each try by a command of its own, as each says another time: the
    // number has the other Project take them as one.
    let id = CommandId::new();
    let (task, to) = ((one.thread, agent, one.person), (one.on, watch));
    let answer = match elsewhere::register(&project, id, task, to, Some(one.asked)).await {
        Ok(answer) => Ok(answer.watch.is_some()),
        Err(Undelivered::Held(older)) => return Outcome::Held(older),
        Err(Undelivered::Refused(refused))
            if sent::unsure(&refused) || !refused.code.is_final() =>
        {
            return Outcome::Retry(refused.message);
        }
        Err(Undelivered::Refused(refused)) => Err(refused),
    };
    let kept = project.write(move |tx| match answer {
        Ok(numbered) => store::watch_agreed(tx.sql(), watch, numbered),
        Err(refused) => not_set(tx, watch, &refused),
    });
    match kept.await {
        Ok(()) => Outcome::Done,
        Err(error) => Outcome::Retry(error.to_string()),
    }
}

/// The other Project `refused` the request `watch` sent again: its wait
/// ends, if it is still that one's, and its Agent reads why and what it
/// meant to do. An archived Task only waits no longer, as in
/// [`super::tasks_gone`].
fn not_set(tx: &mut Tx<'_>, watch: RemoteWatch, refused: &Refusal) -> Result<(), Error> {
    let Some((store::Unconfirmed { thread, on, .. }, agent)) = still_asking(tx.sql(), watch)?
    else {
        return Ok(());
    };
    let on = on.thread;
    if store::archived(tx.sql(), thread)?.is_none() {
        let waiting = store::remote_wait(tx.sql(), thread, on)?;
        let (words, person) = waiting.map_or((None, None), |w| (w.words, w.person));
        let meant = meant(None, words.as_deref());
        let says = format!("Stopped waiting on {ELSEWHERE}.");
        let reads = format!(
            "The watch you asked for on Task {on} was cut short, and could not be set again: {} \
             It is off.",
            refused.message
        );
        let whose = (thread, person);
        tell_both(tx, whose, &says, Some(&reads), Some(on), &meant, None)?;
    }
    let (by, on) = (Participant::Agent(agent), on.to_string());
    wait(tx, by, thread, (TASK, &on, None), None)
}

/// How much earlier than a late request of another machine seems asked its
/// Agent may have asked: its age is counted back from when it came, and the
/// road took some time. Between two Projects of one machine the moment itself
/// is said.
const ON_ITS_WAY: i64 = 5000;

/// `watcher`'s watch on `thread` was set late, `asked` at that time or, from
/// `far`, a little before ([`ON_ITS_WAY`]): the first turn that ended since
/// is its news, and ends it, as if it had come in time; or, where none did,
/// the last that ended in that little. Not one it was told of already, by an
/// earlier watch or as an Arc that follows an answer, nor one whose answer
/// it may have had before it asked.
pub fn ended_meanwhile(
    tx: &mut Tx<'_>,
    thread: ThreadId,
    (watcher, watch): (Place, RemoteWatch),
    (asked, far): (i64, bool),
) -> Result<(), Error> {
    let since = if far { asked - ON_ITS_WAY } else { asked };
    let told = store::watcher_told(tx.sql(), thread, watcher)?;
    let ended = store::ended_since(tx.sql(), thread, since, told)?;
    let early = ended.partition_point(|(_, at, _)| *at < asked);
    let Some((turn, at, reason)) = ended.into_iter().take(early + 1).next_back() else {
        return Ok(());
    };
    let Some(turn) = store::turn(tx.sql(), turn)? else {
        return Ok(());
    };
    if at < asked && asked_by(tx.sql(), &turn)? == Some(watcher) {
        return Ok(());
    }
    let title = store::title(tx.sql(), thread)?.unwrap_or_default();
    let news = turn_news(tx.sql(), &turn, &title, turn.state, reason.as_deref())?;
    store::take_watcher(tx.sql(), thread, watcher, turn.id)?;
    tell_watchers(tx, &turn, vec![(watcher, Some(watch))], &news, &[])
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
            // A Question it pointed at is of no wait here.
            let wait = waiting.as_ref().filter(|_| earlier);
            let whose = (thread, wait.and_then(|w| w.person));
            tell_both(tx, whose, &says, Some(&reads), Some(on.thread), "", None)?;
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
            (thread, current.person),
            &says,
            Some(reads),
            Some(on.thread),
            &meant,
            None,
        )?;
    }
    wait(tx, by, thread, (TASK, &on.thread.to_string(), None), None)
}
