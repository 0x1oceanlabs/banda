//! Carry a watch between Projects (ADR 0166, decision 5, and ADR 0212).
//! This Project checks what may cross each way, including on a retry.
//! [`crate::waits`] decides which request the news ends.

use super::{Door, Place, Why, arrive, door, forbidden, from_elsewhere, named};
use crate::model::{ThreadId, TurnId};
use crate::{store, waits};
use banda_kernel::{
    AgentId, Call, CommandId, Effect, Error, ModuleProject, Outcome, Participant, PersonId,
    ProjectId, Refusal, Tx, Undelivered,
};
use rusqlite::Connection;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// The effect that carries to a Task of another Project that a turn of
/// the Task it waits for ended, or that it left.
pub const ENDED: &str = "ended-elsewhere";

banda_kernel::id!(
    /// One series of request numbers issued by the waiting Project.
    WatchSeriesId,
    export_to = "agents/"
);

/// A request in the waiting Project's store (ADR 0212). A restore from
/// an earlier backup can reuse a number, so it starts a distinct series.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize, TS, JsonSchema)]
#[ts(export_to = "agents/")]
pub struct RemoteWatch {
    #[ts(type = "number")]
    pub number: i64,
    pub series: WatchSeriesId,
}

/// What `watched` takes: `watcher` waits for a turn of `thread` to end,
/// and whether the Person trusts the Project it is of.
#[derive(Deserialize, Serialize, TS, JsonSchema)]
#[ts(export_to = "agents/")]
pub struct Watched {
    thread: ThreadId,
    watcher: Place,
    trusted: bool,
    /// The waiting Project's request number (ADR 0212).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    watch: Option<RemoteWatch>,
    /// How many milliseconds ago it was asked, where a registration cut
    /// short is sent again: a turn that ended since is told at once
    /// (#4952). By the asking machine's clock alone, as the two need not
    /// agree. An older Banda reads none, and only registers.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "number")]
    asked_ago: Option<i64>,
    /// When it was asked, by the same clock. Used within one machine, as
    /// `asked_ago` leaves out the time on its way (#5389).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "number")]
    asked_at: Option<i64>,
}

/// What `watched` answers. An older engine gives only `goes_on`.
#[derive(Deserialize, Serialize, TS)]
#[ts(export_to = "agents/")]
pub struct Watching {
    pub goes_on: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub watch: Option<RemoteWatch>,
}

/// A turn of `on` ended or the Task left. Its Project sends `thread`
/// the news and whether the Person trusts it, as in [`super::Answered`].
/// A direct answer travels separately, leaving `news` empty.
#[derive(Deserialize, Serialize, TS, JsonSchema)]
#[ts(export_to = "agents/")]
pub struct Ended {
    thread: ThreadId,
    on: ThreadId,
    /// Which request's news this is. Absent for an Arc following an
    /// answer alone, or a watch from before ADR 0212.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    watch: Option<RemoteWatch>,
    #[serde(default)]
    #[ts(optional)]
    news: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    trusted: Option<bool>,
    /// The turn that ended, where it took the answer to a Question that
    /// `thread`, an Arc, pointed at: told once, waited for or not (#4673).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    follows: Option<TurnId>,
}

/// The [`ENDED`] effect: `ended`, for a Task of the Project `to`, by
/// `agent`, the watched Task's, under `id`.
#[derive(Deserialize, Serialize)]
struct End {
    id: CommandId,
    agent: AgentId,
    to: ProjectId,
    ended: Ended,
}

/// Ask the other Project, by the command `id`, to register this watch of
/// `agent`'s Task `thread`, `asked` then and `whose` it is, where
/// it is sent again. Its acknowledgement says whether the peer carries numbers. The Agent's words
/// stay here.
pub async fn register(
    here: &ModuleProject,
    id: CommandId,
    (thread, agent, whose): (ThreadId, AgentId, Option<PersonId>),
    (on, watch): (Place, RemoteWatch),
    asked: Option<i64>,
) -> Result<Watching, Undelivered> {
    let ago = |asked| banda_kernel::now_ms().saturating_sub(asked).max(0);
    let watched = Watched {
        thread: on.thread,
        watcher: Place {
            project: here.id(),
            thread,
        },
        trusted: here.trusted(),
        watch: Some(watch),
        asked_ago: asked.map(ago),
        asked_at: asked,
    };
    let params = serde_json::to_value(&watched).map_err(|_| Refusal::internal())?;
    let agent = Participant::Agent(agent);
    let reply = here
        .deliver(on.project, id, "watched", agent, whose, params)
        .await?;
    let answer: Watching = serde_json::from_value(reply).map_err(|_| Refusal::internal())?;
    if answer.watch.is_some_and(|echo| echo != watch) {
        return Err(Refusal::invalid("The other Project answered a different watch.").into());
    }
    Ok(answer)
}

/// Whether a Task of `project`, trusted or not as its engine says, is
/// told of a turn of a Task here, with what that Task replied: where the
/// door lets its messages in, as its news is that Project's to read, and
/// it asks no one. And only a Project the Person trusts: "always from
/// this Project" is a word about messages coming in, and lets no one
/// watch (Roma, 2026-12-14, #3035).
fn may_watch(sql: &Connection, project: ProjectId, trusted: bool) -> Result<bool, Error> {
    Ok(door(sql, Some(project), Some(trusted))? == Door::In && trusted)
}

impl crate::Agents {
    pub(crate) async fn watched(&self, call: Call, ask: Watched) -> Result<Watching, Refusal> {
        watched(call, ask).await
    }
}

/// Keeps that a Task of another Project waits for a turn of one of this
/// Project's to end, and says whether one goes on now. One that comes
/// late hears at once of a turn that ended since it was asked (#4952).
async fn watched(call: Call, watched: Watched) -> Result<Watching, Refusal> {
    let Watched {
        thread,
        watcher,
        trusted,
        watch,
        asked_ago,
        asked_at,
    } = watched;
    from_elsewhere(&call, Some(watcher.project))?;
    if watch.is_some_and(|w| w.number <= 0) {
        return Err(Refusal::invalid("A watch number must be positive."));
    }
    let here = call.project().name();
    let far = call.delivered_from_machine().is_some();
    call.command(move |tx| {
        if !may_watch(tx.sql(), watcher.project, trusted)? {
            // One trusted and not let in is one the Person named.
            let why = match trusted {
                true => "nothing of its Tasks: its Person said so of your Project",
                false => "of its Tasks only once its Person trusts yours",
            };
            return Err(Refusal::forbidden(format!(
                "The Project \"{here}\" tells another Project's Agent {why}."
            ))
            .into());
        }
        if store::thread(tx.sql(), thread)?.is_none() {
            return Err(Refusal::not_found("There is no such Task.").into());
        }
        store::arc_talk::not_across(tx.sql(), thread)?;
        let set = store::keep_watcher(tx.sql(), thread, watcher, watch)?;
        // One that stood already missed no turn: it would have ended it.
        if let (true, Some(watch), Some(ago)) = (set, watch, asked_ago) {
            let asked = match asked_at {
                Some(at) if !far => at,
                _ => tx.now().saturating_sub(ago.max(0)),
            };
            waits::ended_meanwhile(tx, thread, (watcher, watch), (asked, far))?;
        }
        Ok(Watching {
            goes_on: store::goes_on(tx.sql(), thread)?,
            watch,
        })
    })
    .await
}

/// Queues for `watcher`, a Task of another Project, that a turn of
/// `thread`, whose Agent is `agent`, ended, or that it left, as `news`
/// says; with none, for the Task that asked for that turn, whose answer
/// is its news. `follows` is that turn, for an Arc that follows it.
pub fn end_watch(
    tx: &mut Tx<'_>,
    agent: AgentId,
    thread: ThreadId,
    (watcher, watch): (Place, Option<RemoteWatch>),
    news: Option<&str>,
    follows: Option<TurnId>,
) -> Result<(), Error> {
    // Asked as it is queued, while the Task's row is here to ask, and
    // again as it leaves (`carry_end`).
    let news = match news {
        Some(_) if store::arc_talk::carries(tx.sql(), thread)? => {
            Some(waits::left_out(thread, store::arc_talk::ACROSS))
        }
        news => news.map(str::to_owned),
    };
    let end = End {
        id: CommandId::new(),
        agent,
        to: watcher.project,
        ended: Ended {
            thread: watcher.thread,
            on: thread,
            watch,
            news,
            // Said as it is carried, as the Project's trust stands then.
            trusted: None,
            follows,
        },
    };
    // In a line of its own: behind one that is tried again, no answer to
    // that Task waits.
    tx.enqueue(ENDED, &watcher.line("watch"), &end)
}

/// Carries a queued end of a watch to its Project. The rule is asked again
/// each time it leaves, a day on at most: a Project the Person named since
/// its watch was kept hears that the watch ended, and none of what the
/// Task replied; nor does any of a Task that carries an Arc's conversation
/// since (`store::arc_talk`).
pub async fn carry_end(project: ModuleProject, effect: &Effect) -> Outcome {
    let Ok(End {
        id,
        agent,
        to,
        ended,
    }) = serde_json::from_value(effect.payload.clone())
    else {
        return Outcome::Fail("the end of another Project's watch that reads amiss".into());
    };
    arrive(&project, to, id, "ended", agent, ended, true).await
}

impl super::Payload for Ended {
    async fn params(
        &mut self,
        project: &ModuleProject,
        to: ProjectId,
    ) -> Result<serde_json::Value, Refusal> {
        if self.news.is_some() {
            let on = self.on;
            let asked =
                move |sql: &Connection| Ok((named(sql, to)?, store::arc_talk::carries(sql, on)?));
            let why = match project.read(asked).await {
                Ok((true, _)) => {
                    Some("its Person said so of your Project since you began to wait.")
                }
                Ok((false, carries)) => carries.then_some(store::arc_talk::ACROSS),
                Err(_) => return Err(Refusal::internal()),
            };
            if let Some(why) = why {
                self.news = Some(waits::left_out(on, why));
            }
        }
        self.trusted = Some(project.trusted());
        serde_json::to_value(self).map_err(|_| Refusal::internal())
    }
}

/// Takes the end of a turn for a Task waiting on it or an Arc
/// following the answer to a Question it pointed at.
/// A Project its Person trusts no longer is told nothing of what that
/// Task replied: its wait only ends. What the Task replied is its
/// Project's word, as an answer is: where [`door`] does not let that
/// in, Banda says only that the wait ended, and asks no one, as a wait
/// asked for no answer; from an engine that said nothing of its trust,
/// left out only by that, Banda says that engine is older.
pub async fn ended(call: Call, ended: Ended) -> Result<(), Refusal> {
    let author = from_elsewhere(&call, None)?;
    let Ended {
        thread,
        on,
        watch,
        news,
        trusted,
        follows,
    } = ended;
    let news = news.filter(|_| call.project().trusted());
    let from = call.delivered_from().ok_or_else(forbidden)?;
    call.command(move |tx| {
        let at = match news {
            Some(_) => door(tx.sql(), Some(from), trusted)?,
            None => Door::In,
        };
        let left_out = match at {
            Door::In => None,
            Door::Held(Why::Older) => Some(
                "Banda on that Task's machine is older and does not say whether its Project is \
                 trusted: update it there.",
            ),
            Door::Held(_) => Some(
                "what its Project says is your Person's to let in. `send` asks it, and they are \
                 asked of its answer.",
            ),
            Door::Refused => {
                Some("your Project takes no word from its Project, as your Person said.")
            }
        };
        let news = left_out.map(|why| waits::left_out(on, why)).or(news);
        let task = Place {
            project: from,
            thread: on,
        };
        waits::ended_elsewhere(tx, author, thread, task, watch, news.as_deref(), follows)
    })
    .await
}
