//! Where a Task stands for its Person, and what of it calls them, said
//! once (ADR 0169, decision 1): its turn, open, at work, put off until
//! Later, or archived. The bar's counts read it (`counts.rs`); the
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
/// its latest turn unseen, a wake, and a step that waits.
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
    (ended(thread).or_else(|| woke_at(thread, now).map(|_| Calls::Woke)))
        .or_else(|| (holds && plans::waits(&thread.thread.plan).is_some()).then_some(Calls::Held))
        .map_or(at(Stand::Open), turn)
}

fn turn(calls: Calls) -> Stands {
    Stands {
        stand: Stand::Turn,
        calls: Some(calls),
    }
}

/// What `thread`'s latest turn that ended calls its Person for, while
/// they have not seen it. One they stopped tells them nothing.
fn ended(thread: &ListedThread) -> Option<Calls> {
    let latest = thread.latest.as_ref()?;
    if thread.seen == Some(latest.turn) {
        return None;
    }
    match latest.state {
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
