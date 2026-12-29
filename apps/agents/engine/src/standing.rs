//! Where a Task stands for its Person, and what of it calls them, said
//! once (ADR 0169, decision 1): its turn, open, at work, waiting on a
//! fact (ADR 0168), put off until Later, or archived. The bar's counts
//! read it (`counts.rs`), and the window makes a Task's mark of it and
//! reads where it stands (`markSaid` and `standOf` in its `status.ts`):
//! it keeps no rule of its own for a Task.
//! [`stands`] is pure: the caller brings the Task as listed, the time and
//! the setting.
//!
//! The engine says each change by `thread.stands` (decision 2):
//! [`watch`] hears what may move a Task, and once that change is kept it
//! says where the Task stands now, if elsewhere than it kept as said
//! last. After the change and not in it, so the change's own facts stay
//! the last of it, as a window that sent it waits for them.

use crate::doing::AtWork;
use crate::model::{
    Asking, Calls, Does, Fact, Failure, ListedThread, Stand, Stands, TaskCan, ThreadId, WaitsOn,
};
use crate::rings::Rings;
use crate::rules::later::{asleep, woke_by_itself};
use crate::starters::{self, By, Reader};
use crate::{counts, emit_in_project, listing, plans, sending, store, write_fact};
use banda_kernel::{AgentId, Error, EventFilter, Listener, ModuleProject, Participant, Tx, now_ms};
use banda_system::Watch;
use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::time::Duration;
use uuid::Uuid;

impl Stands {
    /// Its Person's turn, for `calls`.
    pub const fn turn(calls: Calls) -> Stands {
        Stands {
            stand: Stand::Turn,
            calls: Some(calls),
            since: None,
            by: None,
            does: None,
            quiet: false,
        }
    }

    /// At `stand`, where nothing calls its Person.
    pub const fn at(stand: Stand) -> Stands {
        Stands {
            stand,
            calls: None,
            since: None,
            by: None,
            does: None,
            quiet: false,
        }
    }

    /// What calls is `by`, which began to at `since`.
    pub const fn from(self, by: Option<Uuid>, since: Option<i64>) -> Stands {
        Stands { by, since, ..self }
    }

    /// Calling its reader for nothing where `quiet`.
    const fn quiet(self, quiet: bool) -> Stands {
        Stands { quiet, ..self }
    }
}

/// Where a Task none was said of stands.
const OPEN: Stands = Stands::at(Stand::Open);

/// Where `thread` stands at `now`; `holds` is whether `agents.toml` keeps
/// a Task whose Plan waits for its Person theirs. A Later comes first:
/// one put off calls no one while it sleeps. Then the Archive, which
/// holds only what neither works nor asks; then what it asks, its work,
/// its latest turn unseen, a wake, and a step that waits; and with none
/// of these, it waits on what it waits on, if anything (ADR 0168,
/// decision 1). What it asks, its latest turn unseen and a step that
/// waits are the turn of one it rings, and, `quiet`, of another who wrote
/// in it, who sees them unread with no call (`rings.rs`, #4574); one who
/// never wrote sees none of them.
///
/// What calls says which it is, and since when (#3715): since the Question asked first, or
/// since the Task came to rest after its turn ([`LatestTurn::rested`]),
/// and no earlier than a wake by itself. It is read of what is kept, so a
/// call is as old after the Archive, a mark unread or a move as before.
pub fn stands(thread: &ListedThread, now: i64, holds: bool) -> Stands {
    stands_for(thread, now, holds, thread.rung.reaches())
}

/// Where `thread` stands as [`stands`] says it, but that what it asks, its
/// latest turn unseen and a step that waits are its reader's turn only
/// where it calls them: for the bar's counts, which follow whom a Task
/// calls and count its work where it calls them for nothing (#4574).
pub fn calling(thread: &ListedThread, now: i64, holds: bool) -> Stands {
    stands_for(thread, now, holds, thread.rung.rings())
}

/// Where `thread` stands, its calls its reader's turn where `theirs`.
fn stands_for(thread: &ListedThread, now: i64, holds: bool, theirs: bool) -> Stands {
    let unrung = !thread.rung.rings();
    if (thread.later.as_ref()).is_some_and(|later| asleep(later, now)) {
        let does = match thread.asking.is_empty() {
            false => Some(Does::Asking),
            true => thread.works().then_some(Does::Working),
        };
        return Stands {
            does,
            ..Stands::at(Stand::Later)
        };
    }
    if thread.is_archived() {
        return Stands::at(Stand::Archived);
    }
    // A wake by itself calls them, and comes before what only marks it
    // unread for them.
    let woken = woke_at(thread, now).map(|_| (Calls::Woke, false));
    if let Some(first) = thread.asking.first()
        && theirs
        && !(unrung && woken.is_some())
    {
        return Stands::turn(Calls::Asking)
            .from(Some(first.item.into()), asked_since(thread, first, now))
            .quiet(unrung);
    }
    // A sub-agent at work after its turn ended keeps the Task at work
    // (ADR 0103, decision 19).
    if thread.works() {
        return Stands::at(Stand::Working);
    }
    let waits = thread.waits.iter().any(WaitsOn::holds);
    let quiet = if waits { Stand::WaitsOn } else { Stand::Open };
    let ended = ended(thread, theirs).map(|calls| (calls, unrung));
    (if unrung {
        woken.or(ended)
    } else {
        ended.or(woken)
    })
    .or_else(|| {
        // Not while their answer is on its way to the Agent (#5322).
        let held =
            holds && theirs && !thread.starting && plans::waits(&thread.thread.plan).is_some();
        held.then_some((Calls::Held, unrung))
    })
    .map_or(Stands::at(quiet), |(calls, unrung)| {
        let latest = thread.latest.as_ref();
        let rested = latest.and_then(|latest| latest.rested);
        Stands::turn(calls)
            .from(
                latest.map(|latest| latest.turn.into()),
                rested.max(woke(thread, now)),
            )
            .quiet(unrung)
    })
}

/// Since when `asks`, which `thread` asks, calls its Person: anew from when
/// the Task woke by itself, whichever of its Questions it is.
pub fn asked_since(thread: &ListedThread, asks: &Asking, now: i64) -> Option<i64> {
    asks.asked.max(woke(thread, now))
}

/// What `thread`'s latest turn that ended calls its Person for, while
/// they have not seen it. One they stopped tells them nothing, and
/// neither does one that failed while a turn of theirs, or one that goes on
/// with it, is on its way (#5609), nor one that went into a wait (ADR 0168,
/// decision 1), unless a step of its Plan waits for them. One whose Harness declined its
/// Person's command ended as asked, broken nothing: it calls as done.
fn ended(thread: &ListedThread, theirs: bool) -> Option<Calls> {
    let latest = thread.latest.as_ref()?;
    if thread.seen == Some(latest.turn) || !theirs {
        return None;
    }
    let state = latest.state;
    if state.done() || latest.failure == Some(Failure::REFUSED) {
        // It ended into a wait, with no step of its Plan for its Person.
        let quiet = latest.into_wait && plans::waits(&thread.thread.plan).is_none();
        (!quiet).then_some(Calls::Done)
    } else {
        // It goes on by itself, as a Later that has yet to wake says, or its
        // next is on its way.
        let goes_on = thread.starting
            || (thread.later.as_ref())
                .is_some_and(|later| later.woke.is_none() && later.resume == Some(latest.turn));
        (state.went_wrong() && !goes_on).then_some(Calls::Failed)
    }
}

/// When `thread` woke from its Later by itself, at `now`, while its
/// Person has not seen it wake; none otherwise (`wokeAt` in the window).
pub fn woke_at(thread: &ListedThread, now: i64) -> Option<i64> {
    let seen = thread.later.as_ref()?.woke_seen.is_some();
    (!seen).then(|| woke(thread, now)).flatten()
}

/// When `thread` woke from its Later by itself, at `now`, seen or not.
fn woke(thread: &ListedThread, now: i64) -> Option<i64> {
    let later = (thread.later.as_ref()).filter(|later| woke_by_itself(later, now))?;
    later.woke.map_or(later.until, |woke| Some(woke.at))
}

/// The name of the listener that says where Tasks stand.
pub const LISTENER: &str = "stands";

/// The facts after which a Task may stand elsewhere, or its row say
/// something else, beside those the bar counts again on
/// (`counts::KINDS`): a sub-agent's or a Crew's, whose work keeps it at
/// work, those that bring a Task out of the Archive as something happens
/// in it, and those that change only its row (P4-5). What a turn only
/// streams moves none.
const MORE: [&str; 18] = [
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
    "thread.configured",
    "crew.progressed",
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

/// Says that where the Tasks of `project` stand may have moved for
/// whoever reads them, as whom they call is chosen anew; whether it was
/// said. Heard back, it has the Tasks looked at again, as each list.
async fn anew(project: &ModuleProject) -> bool {
    let owner = Participant::Person(crate::effects::banda(project));
    let said = project.write(move |tx| emit_in_project(tx, owner, &Fact::MarksMoved {}));
    (said.await)
        .inspect_err(|error| tracing::warn!(%error, "a list may show whom a Task called before"))
        .is_ok()
}

/// Which Tasks to look at again.
#[derive(Clone, PartialEq)]
enum Which {
    All,
    Some(Vec<ThreadId>),
}

/// The marks of its Person's that `thread.stands` always answers, even
/// where the Task stood (ADR 0169, decision 4): whoever sent one may draw
/// the Task ahead, as the window does, and take the answer as what holds.
const ANSWERED: [&str; 5] = [
    "thread.seen",
    "thread.unseen",
    "thread.archived",
    "thread.unarchived",
    "thread.later",
];

/// Whether the `last` word said of `task` comes after the mark at `seq` in
/// the log, and so answers it: the facts of one change may be heard apart,
/// a mark after the word that knew of it (#3204).
fn answered(last: &HashMap<ThreadId, i64>, task: ThreadId, seq: i64) -> bool {
    last.get(&task).is_some_and(|word| *word > seq)
}

/// Says where the Project's Tasks stand as they move (ADR 0169, decision
/// 2). After each change that may move one, once it is kept, it works out
/// where the Tasks that change was about stand, and says those that moved
/// since it last said: a change of several facts says the Task once, as
/// it stands after it. As it starts, and when `agents.toml` in `config`
/// changes what holds a Task or whom it calls, it looks at them all. With
/// no folder, an engine that keeps no settings, a Plan that waits holds.
/// It stops with its Project. A Task its Person marked is said again
/// though it stands where it stood ([`ANSWERED`]).
pub async fn watch(mut heard: Listener, config: Option<PathBuf>) {
    // What holds a Task its Person's, and whom it calls (`rings.rs`).
    let chosen_now = || {
        let holds = config.as_deref().is_none_or(sending::waits_in_inbox);
        (holds, sending::rings(config.as_deref()))
    };
    let mut settings = match (heard.project(), config.as_deref()) {
        (Some(project), Some(config)) => follow(&project, config),
        _ => None,
    };
    let mut chosen = chosen_now();
    let mut which = Which::All;
    let mut again: Vec<ThreadId> = Vec::new();
    // Each Task's last word, by its place in the log.
    let mut last: HashMap<ThreadId, i64> = HashMap::new();
    let mut through: Option<i64> = None;
    loop {
        let Some(project) = heard.project() else {
            return;
        };
        // Read first: most changes move no Task, and then nothing is
        // written; and with no Task to look at, nothing is read.
        let said = if which == Which::Some(Vec::new()) {
            Ok(Vec::new())
        } else {
            let (now, look, marked) = (now_ms(), which.clone(), again.clone());
            let by = By {
                person: None,
                owner: crate::effects::banda(&project),
            };
            let read = move |sql: &Connection| moved(sql, &look, &marked, (now, chosen), by);
            match project.read(read).await {
                Ok(moved) if moved.is_empty() => Ok(Vec::new()),
                Ok(moved) => {
                    // Those that moved are looked at again as it writes,
                    // and no other: most changes move a row now (P4-5).
                    let which = Which::Some(moved.iter().map(|moved| moved.thread).collect());
                    let again = again.clone();
                    let say = move |tx: &mut Tx<'_>| say(tx, &which, &again, chosen, by);
                    project.write(say).await
                }
                Err(error) => Err(error),
            }
        };
        drop(project);
        // Not said: the same Tasks are looked at again, and the facts
        // that moved them are not acked, so none stays said wrongly.
        match said {
            Ok(said) => last.extend(said),
            Err(error) => {
                tracing::warn!(%error, "where the Tasks stand was not said");
                tokio::time::sleep(AGAIN).await;
                continue;
            }
        }
        if let Some(seq) = through.take()
            && let Err(error) = heard.ack_through(seq).await
        {
            tracing::warn!(%error, "the place in the log of where Tasks stand was not kept");
        }
        // Until the next change, and all that came with it, or a change
        // of the settings: one of what holds a Task may move them all.
        let mut about = Vec::new();
        again.clear();
        let mut next = tokio::select! {
            next = heard.next() => Ok(next),
            () = changed(&mut settings) => Err(()),
        };
        if next.is_err() {
            let now = chosen_now();
            which = if now == chosen {
                Which::Some(Vec::new())
            } else {
                // Of any reader, and no Task itself moved: each list is
                // read again whole, and the Tasks are as it is heard.
                match heard.project() {
                    Some(project) if anew(&project).await => Which::Some(Vec::new()),
                    _ => Which::All,
                }
            };
            chosen = now;
            continue;
        }
        loop {
            match next {
                Ok(Ok(Some(event))) => {
                    through = Some(event.seq);
                    if ANSWERED.contains(&event.kind.as_str())
                        && let Some(task) = event.subject.as_deref()
                        && let Ok(task) = task.parse()
                        && !answered(&last, task, event.seq)
                    {
                        again.push(task);
                    }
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

/// What is said of a Task that moved: where it stands, if that moved or
/// a mark asks it again, and its row, if that changed (P4-5); and all of
/// it, as it is kept.
struct Moved {
    thread: ThreadId,
    agent: AgentId,
    stands: bool,
    row: bool,
    /// Whether its row says the Task itself moved ([`Fact::ThreadListed`]).
    itself: bool,
    now: Said,
}

/// The Tasks of `which` that stand at `now` elsewhere than was last said
/// of them, or whose row says something else, and those of `again`
/// wherever they stand, each with its Agent and what is said. One none
/// was said of is open, so a new Task is none of them until it moves; its
/// row is said once. Where a Task stands is read by the marks `by` reads.
/// A Task whose row was never kept is one too, to keep it, said or not.
fn moved(
    sql: &Connection,
    which: &Which,
    again: &[ThreadId],
    (now, (holds, rings)): (i64, (bool, Rings)),
    by: By,
) -> Result<Vec<Moved>, Error> {
    let none = AtWork::new();
    // No one calls here: each Task's Person's marks (#3425).
    let each = (by, Reader::EachOwn, rings);
    let listed = match which {
        Which::All => listing::listed(sql, &none, (None, None), each)?,
        Which::Some(tasks) => {
            let mut listed = Vec::new();
            // What moves a side chat may move its Task's Questions (ADR 0209).
            let tasks = (tasks.iter())
                .map(|task| Ok(store::sides::of(sql, *task)?.unwrap_or(*task)))
                .collect::<Result<BTreeSet<ThreadId>, Error>>()?;
            for task in &tasks {
                listed.extend(listing::listed(sql, &none, (Some(*task), None), each)?);
            }
            listed
        }
    };
    let mut moved = Vec::new();
    for listed in listed {
        let (thread, agent) = (listed.thread.id, listed.agent);
        let shared = crate::rings::closes_shared(sql, &listed)?;
        let saying = Said {
            stands: stands(&listed, now, holds),
            can: Some(listed.can(true, shared)),
            row: Some(Box::new(listed.shared())),
        };
        // What may be done with it moves as it does, and where it stands
        // not always (a Question that rings no one); one
        // kept before it was is not said again for it.
        let was = said(sql, thread)?;
        let can = was.as_ref().and_then(|was| was.can);
        // A row none was said of is said once; but one kept by an engine
        // before rows were said is only kept, with no word: a list of
        // this engine reads it whole (`rows`), and one of before folds.
        let kept = was.as_ref().map(|was| &was.row);
        let changed = kept != Some(&saying.row);
        let row = changed && kept != Some(&None);
        // Where the Task moved for whoever reads it: of what is the
        // Task's alone, so no mark of its Person's says it did.
        let shared = |row: Option<&ListedThread>| row.map(|row| stands(row, now, holds));
        let itself = row
            && shared(was.as_ref().and_then(|was| was.row.as_deref()))
                != shared(saying.row.as_deref());
        let stood = was.map_or(OPEN, |was| was.stands);
        let stands = again.contains(&thread)
            || stood != saying.stands
            || can.is_some_and(|can| Some(can) != saying.can);
        if stands || changed {
            moved.push(Moved {
                thread,
                agent,
                stands,
                row,
                itself,
                now: saying,
            });
        }
    }
    Ok(moved)
}

/// Says each Task of `which` that moved, and each of `again`, and keeps
/// what it said: where it stands, naming whose marks it was read with,
/// then its row where that changed. It answers each Task whose stand it
/// said, with that word's place in the log.
fn say(
    tx: &mut Tx<'_>,
    which: &Which,
    again: &[ThreadId],
    chosen: (bool, Rings),
    by: By,
) -> Result<Vec<(ThreadId, i64)>, Error> {
    let mut said = Vec::new();
    for moved in moved(tx.sql(), which, again, (tx.now(), chosen), by)? {
        let Moved {
            thread,
            agent,
            stands,
            row,
            itself,
            now,
        } = moved;
        tx.sql().execute(
            "UPDATE agents_threads SET stands = ?2 WHERE id = ?1",
            params![thread, store::json(&now)?],
        )?;
        let author = Participant::Agent(agent);
        let said_for = stands || (row && itself);
        let person = (said_for.then(|| starters::whose(tx.sql(), by, thread))).transpose()?;
        if stands {
            let fact = Fact::ThreadStands {
                thread,
                stands: now.stands,
                person,
                can: now.can,
            };
            let at = write_fact(tx, author, Some(thread), &fact)?;
            said.push((thread, at));
        }
        if row && let Some(row) = now.row {
            let moved_for = person.filter(|_| itself);
            let fact = Fact::ThreadListed { row, moved_for };
            write_fact(tx, author, Some(thread), &fact)?;
        }
    }
    Ok(said)
}

/// What was last said of a Task: where it stands, what one who holds
/// `Manage` may do with it (P1-11), and its row (P4-5), kept as one JSON
/// that a reader of [`Stands`] reads as before. None of `can` or `row`
/// where it was kept before.
#[derive(Serialize, Deserialize)]
struct Said {
    #[serde(flatten)]
    stands: Stands,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    can: Option<TaskCan>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    row: Option<Box<ListedThread>>,
}

/// Where `thread` stands, as last said.
pub fn kept(sql: &Connection, thread: ThreadId) -> Result<Option<Stands>, Error> {
    Ok(said(sql, thread)?.map(|said| said.stands))
}

/// What was last said of `thread`; none for one none was said of, or
/// said in a shape this engine does not read.
fn said(sql: &Connection, thread: ThreadId) -> Result<Option<Said>, Error> {
    let text: Option<String> = sql.query_row(
        "SELECT stands FROM agents_threads WHERE id = ?1",
        params![thread],
        |row| row.get(0),
    )?;
    Ok(text.and_then(|text| serde_json::from_str(&text).ok()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_word_answers_the_marks_before_it_and_none_after() {
        let (one, other) = (ThreadId::new(), ThreadId::new());
        let last = HashMap::from([(one, 12)]);
        assert!(answered(&last, one, 11), "of the change it was said of");
        assert!(!answered(&last, one, 13), "a mark since");
        assert!(!answered(&last, other, 11));
    }
}
