//! Where a Task stands for its Person, and what of it calls them, said
//! once (ADR 0169, decision 1): its turn, open, at work, waiting on a
//! fact (ADR 0168), put off until Later, or archived. The bar's counts
//! read it (`counts.rs`); the window reads it of a Task at rest and works
//! out the rest by its own rule (`standOf` in its `status.ts`), which
//! `apps/agents/counted.json` holds equal to this one until it goes.
//! [`stands`] is pure: the caller brings the Task as listed, the time and
//! the setting.
//!
//! The engine says each change by `thread.stands` (decision 2):
//! [`watch`] hears what may move a Task, and once that change is kept it
//! says where the Task stands now, if elsewhere than it kept as said
//! last. After the change and not in it, so the change's own facts stay
//! the last of it, as a window that sent it waits for them.

use crate::doing::AtWork;
use crate::model::{Fact, ListedThread, ThreadId, TurnState};
use crate::rules::later::{asleep, woke_by_itself};
use crate::{counts, plans, sending, store, write_fact};
use banda_kernel::{
    AgentId, Error, EventFilter, Listener, ModuleProject, Participant, Tx, Watch, now_ms,
};
use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::time::Duration;
use ts_rs::TS;

/// Where a Task stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "agents/")]
pub enum Stand {
    /// It calls its Person, or is held theirs: `Stands::calls` says why.
    Turn,
    /// Nothing runs in it and nothing calls.
    Open,
    /// Its Agent is at work.
    Working,
    /// Its Agent waits on a fact Banda watches for it, a pull request or
    /// another Task's turn, and nothing calls its Person (ADR 0168).
    WaitsOn,
    /// Put off, it sleeps (ADR 0074).
    Later,
    /// Its Person put it away (ADR 0096).
    Archived,
}

/// Why a Task is its Person's turn, the loudest first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "agents/")]
pub enum Calls {
    /// A Question waits for its answer.
    Asking,
    /// Its latest turn failed, or Banda stopped while it ran, and its
    /// Person has not seen it.
    Failed,
    /// Its latest turn ended well, and its Person has not seen it.
    Done,
    /// It woke from Later by itself, and its Person has not seen it wake.
    Woke,
    /// A step of its Plan waits for its Person, who saw it, and
    /// `agents.toml` keeps such a Task theirs (ADR 0163, decision 6): it
    /// calls no one.
    Held,
}

/// Where a Task stands, and why when it is its Person's turn.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "agents/")]
pub struct Stands {
    pub stand: Stand,
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub calls: Option<Calls>,
}

/// Where a Task none was said of stands.
const OPEN: Stands = Stands {
    stand: Stand::Open,
    calls: None,
};

/// Where `thread` stands at `now`; `holds` is whether `agents.toml` keeps
/// a Task whose Plan waits for its Person theirs. A Later comes first:
/// one put off calls no one while it sleeps. Then the Archive, which
/// holds only what neither works nor asks; then what it asks, its work,
/// its latest turn unseen, a wake, and a step that waits; and with none
/// of these, what it waits on.
pub fn stands(thread: &ListedThread, now: i64, holds: bool) -> Stands {
    let at = |stand| Stands { stand, calls: None };
    if (thread.later.as_ref()).is_some_and(|later| asleep(later, now)) {
        return at(Stand::Later);
    }
    if thread.is_archived() {
        return at(Stand::Archived);
    }
    if !thread.asking.is_empty() {
        return turn(Calls::Asking);
    }
    // A sub-agent at work after its turn ended keeps the Task at work
    // (ADR 0103, decision 19).
    if thread.works() {
        return at(Stand::Working);
    }
    let quiet = match waits_on(thread) {
        true => Stand::WaitsOn,
        false => Stand::Open,
    };
    (ended(thread).or_else(|| woke_at(thread, now).map(|_| Calls::Woke)))
        .or_else(|| (holds && plans::waits(&thread.thread.plan).is_some()).then_some(Calls::Held))
        .map_or(at(quiet), turn)
}

/// Whether `thread` may stand Waits on (ADR 0168, decision 1): it waits
/// on a fact, no step of its Plan waits for its Person, and its latest
/// turn did not fail. What asks, works or calls comes first, as
/// [`stands`] has it (`waitsOn` in the agents Pane's `marks.ts`).
fn waits_on(thread: &ListedThread) -> bool {
    let failed = (thread.latest.as_ref())
        .is_some_and(|latest| matches!(latest.state, TurnState::Failed | TurnState::Interrupted));
    !thread.waits.is_empty() && plans::waits(&thread.thread.plan).is_none() && !failed
}

fn turn(calls: Calls) -> Stands {
    Stands {
        stand: Stand::Turn,
        calls: Some(calls),
    }
}

/// What `thread`'s latest turn that ended calls its Person for, while
/// they have not seen it. One they stopped tells them nothing, and
/// neither does one that went into a wait (ADR 0168, decision 1), unless
/// a step of its Plan waits for them.
fn ended(thread: &ListedThread) -> Option<Calls> {
    let latest = thread.latest.as_ref()?;
    if thread.seen == Some(latest.turn) {
        return None;
    }
    match latest.state {
        TurnState::Done if latest.into_wait && plans::waits(&thread.thread.plan).is_none() => None,
        TurnState::Done => Some(Calls::Done),
        TurnState::Failed | TurnState::Interrupted => Some(Calls::Failed),
        _ => None,
    }
}

/// When `thread` woke from its Later by itself, at `now`, while its
/// Person has not seen it wake; none otherwise (`wokeAt` in the window).
pub fn woke_at(thread: &ListedThread, now: i64) -> Option<i64> {
    let later = thread.later.as_ref()?;
    if later.woke_seen.is_some() || !woke_by_itself(later, now) {
        return None;
    }
    later.woke.map_or(later.until, |woke| Some(woke.at))
}

/// The name of the listener that says where Tasks stand.
pub const LISTENER: &str = "stands";

/// The facts after which a Task may stand elsewhere, beside those the bar
/// counts again on (`counts::KINDS`): a sub-agent's or a Crew's, whose
/// work keeps it at work, and those that bring a Task out of the Archive
/// as something happens in it. What a turn only streams moves none.
const MORE: [&str; 16] = [
    "subagent.started",
    "subagent.changed",
    "subagent.ended",
    "crew.started",
    "crew.ended",
    "message.steered",
    "message.edited",
    "turn.queued",
    "thread.held",
    "thread.switched",
    "thread.moved",
    "notice.posted",
    "issue.drafted",
    "issue.answered",
    "wait.set",
    "wait.ended",
];

/// The facts [`watch`] hears.
pub fn moves() -> EventFilter {
    let counted = counts::KINDS
        .iter()
        .filter(|kind| **kind != "thread.stands");
    EventFilter {
        module: Some("agents".into()),
        subject: None,
        kinds: Some(
            counted
                .chain(&MORE)
                .map(|kind| (*kind).to_owned())
                .collect(),
        ),
    }
}

/// How long after a failure the engine tries to say it again.
const AGAIN: Duration = Duration::from_secs(1);

/// Follows the folder of settings `config`, so a change of `agents.toml`
/// by hand is heard at once: none where the system gives no watcher.
fn follow(project: &ModuleProject, config: &Path) -> Option<Watch> {
    // Made, so a file written there later is heard.
    if let Err(error) = std::fs::create_dir_all(config) {
        tracing::warn!(%error, "the config folder was not made: agents.toml is not followed");
    }
    // Resolved, as the system names what changed by the real path.
    let config = dunce::canonicalize(config).unwrap_or_else(|_| config.to_owned());
    (project.watch([config]))
        .inspect_err(|error| tracing::warn!(%error, "agents.toml is not followed as it changes"))
        .ok()
}

/// The next change in the folder `settings` follows: never, with none
/// followed, and once more as the engine's watcher stops.
async fn changed(settings: &mut Option<Watch>) {
    match settings {
        Some(watch) => {
            if watch.next().await.is_none() {
                *settings = None;
            }
        }
        None => std::future::pending().await,
    }
}

/// Which Tasks to look at again.
#[derive(Clone, PartialEq)]
enum Which {
    All,
    Some(Vec<ThreadId>),
}

/// Says where the Project's Tasks stand as they move (ADR 0169, decision
/// 2). After each change that may move one, once it is kept, it works out
/// where the Tasks that change was about stand, and says those that moved
/// since it last said: a change of several facts says the Task once, as
/// it stands after it. As it starts, and when `agents.toml` in `config`
/// changes what holds a Task, it looks at them all. With no folder, an
/// engine that keeps no settings, a Plan that waits holds. It stops with
/// its Project.
pub async fn watch(mut heard: Listener, config: Option<PathBuf>) {
    let holds_now = || config.as_deref().is_none_or(sending::waits_in_inbox);
    let mut settings = match (heard.project(), config.as_deref()) {
        (Some(project), Some(config)) => follow(&project, config),
        _ => None,
    };
    let mut holds = holds_now();
    let mut which = Which::All;
    let mut through: Option<i64> = None;
    loop {
        let Some(project) = heard.project() else {
            return;
        };
        // Read first: most changes move no Task, and then nothing is
        // written; and with no Task to look at, nothing is read.
        let said = if which == Which::Some(Vec::new()) {
            Ok(())
        } else {
            let (now, look) = (now_ms(), which.clone());
            match project.read(move |sql| moved(sql, &look, now, holds)).await {
                Ok(moved) if moved.is_empty() => Ok(()),
                Ok(_) => {
                    let which = which.clone();
                    project.write(move |tx| say(tx, &which, holds)).await
                }
                Err(error) => Err(error),
            }
        };
        drop(project);
        // Not said: the same Tasks are looked at again, and the facts
        // that moved them are not acked, so none stays said wrongly.
        if let Err(error) = said {
            tracing::warn!(%error, "where the Tasks stand was not said");
            tokio::time::sleep(AGAIN).await;
            continue;
        }
        if let Some(seq) = through.take()
            && let Err(error) = heard.ack_through(seq).await
        {
            tracing::warn!(%error, "the place in the log of where Tasks stand was not kept");
        }
        // Until the next change, and all that came with it, or a change
        // of the settings: one of what holds a Task may move them all.
        let mut about = Vec::new();
        let mut next = tokio::select! {
            next = heard.next() => Ok(next),
            () = changed(&mut settings) => Err(()),
        };
        if next.is_err() {
            let now = holds_now();
            which = if now == holds {
                Which::Some(Vec::new())
            } else {
                Which::All
            };
            holds = now;
            continue;
        }
        loop {
            match next {
                Ok(Ok(Some(event))) => {
                    through = Some(event.seq);
                    about.push(event.subject);
                }
                Ok(Ok(None) | Err(_)) => return,
                Err(()) => break,
            }
            next = (tokio::time::timeout(Duration::ZERO, heard.next()).await).map_err(|_| ());
        }
        // A fact about no one Task, as marks that moved, may move any.
        let tasks: Option<BTreeSet<ThreadId>> = (about.into_iter())
            .map(|subject| subject?.parse().ok())
            .collect();
        which = tasks.map_or(Which::All, |tasks| Which::Some(tasks.into_iter().collect()));
    }
}

/// The Tasks of `which` that stand at `now` elsewhere than was last said
/// of them, each with its Agent and where it stands. One none was said of
/// is open, so a new Task is none of them until it moves.
fn moved(
    sql: &Connection,
    which: &Which,
    now: i64,
    holds: bool,
) -> Result<Vec<(ThreadId, AgentId, Stands)>, Error> {
    let none = AtWork::new();
    let listed = match which {
        Which::All => store::listed(sql, &none, None)?,
        Which::Some(tasks) => {
            let mut listed = Vec::new();
            for task in tasks {
                listed.extend(store::listed(sql, &none, Some(*task))?);
            }
            listed
        }
    };
    let mut moved = Vec::new();
    for thread in listed {
        let id = thread.thread.id;
        let stands = stands(&thread, now, holds);
        if said(sql, id)?.unwrap_or(OPEN) != stands {
            moved.push((id, thread.agent, stands));
        }
    }
    Ok(moved)
}

/// Says each Task of `which` that moved, and keeps what it said.
fn say(tx: &mut Tx<'_>, which: &Which, holds: bool) -> Result<(), Error> {
    for (thread, agent, stands) in moved(tx.sql(), which, tx.now(), holds)? {
        tx.sql().execute(
            "UPDATE agents_threads SET stands = ?2 WHERE id = ?1",
            params![thread, store::json(&stands)?],
        )?;
        let fact = Fact::ThreadStands { thread, stands };
        write_fact(tx, Participant::Agent(agent), Some(thread), &fact)?;
    }
    Ok(())
}

/// Where `thread` stands as last said; none for one none was said of, or
/// said in a shape this engine does not read.
fn said(sql: &Connection, thread: ThreadId) -> Result<Option<Stands>, Error> {
    let text: Option<String> = sql.query_row(
        "SELECT stands FROM agents_threads WHERE id = ?1",
        params![thread],
        |row| row.get(0),
    )?;
    Ok(text.and_then(|text| serde_json::from_str(&text).ok()))
}
