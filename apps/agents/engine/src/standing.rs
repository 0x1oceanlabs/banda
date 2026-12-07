//! Where a Task stands for its Person, and what of it calls them, said
//! once (ADR 0169, decision 1): its turn, open, at work, waiting on a
//! fact (ADR 0168), put off until Later, or archived. The bar's counts read it (`counts.rs`); the
//! window still works out the same by its own rule (`standOf` in its
//! `status.ts`), and `apps/agents/counted.json` holds the two equal until
//! it reads this one.
//! Pure: the caller brings the Task as listed, the time and the setting.

use crate::model::{ListedThread, TurnState};
use crate::plans;
use crate::rules::later::{asleep, woke_by_itself};

/// Where a Task stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stands {
    pub stand: Stand,
    pub calls: Option<Calls>,
}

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
