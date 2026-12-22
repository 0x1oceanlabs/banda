//! Where each device of this engine stands at each machine, as its last
//! go there found it (#3045): the one state a go, a hold and the page
//! read, and the waits of a machine away.

use crate::going::PublicKey;
use crate::going::Reach;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;
use tokio::sync::watch;
use tokio::time::Instant;

/// The first wait before a machine away is dialled again; each away after
/// doubles it, to [`WAITS_MOST`].
pub const WAITS_FIRST: Duration = Duration::from_secs(1);
/// The longest wait: a machine away is dialled every 10 s at most, as
/// asking is cheap and a machine that wakes is reached soon.
pub const WAITS_MOST: Duration = Duration::from_secs(10);
/// How long a road holds before its end counts as the first away again:
/// one that ends sooner waits longer than the last, so a road that comes
/// and goes is dialled ever more slowly.
pub const HELD_LONG: Duration = Duration::from_secs(60);

/// A device's key and a machine's host key: whose state, and where.
pub(crate) type At = (PublicKey, PublicKey);

/// Who asks for a go. Only a fresh pairing has to prove a new device
/// in the network's log before it can replace an earlier refusal.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Attempt {
    Normal,
    Retry,
    Rejoin,
    /// The same go once more, by another pairing handed, as the door
    /// refused the last one (`Paired::goes_on`). That machine makes the
    /// IDs by its clock: whether this one is `newer`.
    Renewed {
        newer: bool,
    },
}

impl Attempt {
    pub(crate) fn of(retry: bool) -> Self {
        if retry { Self::Retry } else { Self::Normal }
    }
}

/// A state kept, and for one away, how many aways in a row and until
/// when it is not dialled; for one live, since when.
#[derive(Clone, Debug)]
struct State {
    reach: Reach,
    aways: u32,
    until: Option<Instant>,
    live_since: Option<Instant>,
}

/// The states of this engine's devices at other machines, and a count
/// that rises as one changes.
#[derive(Clone, Default)]
pub(crate) struct Reaches(Arc<Inner>);

#[derive(Default)]
struct Inner {
    held: Mutex<HashMap<At, State>>,
    changed: watch::Sender<u64>,
}

/// The wait after `aways` aways in a row.
fn wait(aways: u32) -> Duration {
    let doubled = WAITS_FIRST.saturating_mul(1 << aways.saturating_sub(1).min(16));
    doubled.min(WAITS_MOST)
}

/// The aways in a row `was` counts on: none after a road that held
/// [`HELD_LONG`].
fn aways_after(was: Option<&State>) -> u32 {
    match was {
        Some(was)
            if !was
                .live_since
                .is_some_and(|since| since.elapsed() >= HELD_LONG) =>
        {
            was.aways
        }
        _ => 0,
    }
}

impl Reaches {
    /// The state of the device of key `at.0` at the machine of `at.1`;
    /// none before a go there.
    pub(crate) fn of(&self, at: &At) -> Option<Reach> {
        (self.0.held.lock().unwrap().get(at)).map(|held| held.reach.clone())
    }

    /// Until when the machine of `at` waits, away, before it is dialled
    /// again; none where it does not wait.
    pub(crate) fn waits_until(&self, at: &At) -> Option<Instant> {
        (self.0.held.lock().unwrap().get(at)).and_then(|held| held.until)
    }

    /// Counts up as a state changes.
    pub(crate) fn changes(&self) -> watch::Receiver<u64> {
        self.0.changed.subscribe()
    }

    /// Keeps `reach` for `at`, and says so where it changed. An away
    /// waits longer than the last, unless a road held [`HELD_LONG`]
    /// between them; a welcome or a refusal ends the wait.
    pub(crate) fn set(&self, at: At, reach: Reach) -> Reach {
        self.keep(self.0.held.lock().unwrap(), at, reach)
    }

    /// The guard covers both checking the last word and replacing it.
    fn keep(&self, mut held: MutexGuard<'_, HashMap<At, State>>, at: At, reach: Reach) -> Reach {
        let was = held.get(&at).cloned();
        let (aways, until, live_since) = match reach {
            Reach::Away { .. } => {
                let aways = aways_after(was.as_ref()) + 1;
                (aways, Some(Instant::now() + wait(aways)), None)
            }
            // Since the road it is live on now: a move to another road
            // holds anew.
            Reach::Live { .. } => {
                let aways = was.as_ref().map_or(0, |was| was.aways);
                let same = was.as_ref().filter(|was| was.reach == reach);
                let since = same.and_then(|was| was.live_since);
                (aways, None, since.or_else(|| Some(Instant::now())))
            }
            // A go on by another pairing takes up its count of aways.
            _ => (aways_after(was.as_ref()), None, None),
        };
        let now = State {
            reach: reach.clone(),
            aways,
            until,
            live_since,
        };
        held.insert(at, now);
        drop(held);
        if was.is_none_or(|was| was.reach != reach) {
            self.0.changed.send_modify(|count| *count += 1);
        }
        reach
    }

    /// The hold's own dial has been dropped. A signed removal heard
    /// over its ssh forward also stops ordinary dials on the other
    /// roads. A cancelled dial can restore a welcome from before the
    /// hello. Leave another dial or a newer welcome alone.
    pub(crate) fn revoked_by_ssh(&self, at: At, asked: Instant, why: String) -> Option<Reach> {
        let held = self.0.held.lock().unwrap();
        if held.get(&at).is_some_and(|state| {
            matches!(state.reach, Reach::Connecting)
                || state.live_since.is_some_and(|since| since >= asked)
        }) {
            return None;
        }
        Some(self.keep(
            held,
            at,
            Reach::Refused {
                code: banda_kernel::Code::Revoked,
                why,
            },
        ))
    }

    /// A connection to `at` was closed with `GONE`: away, for `why`,
    /// unless the door refused this device or a new go has started.
    /// That go alone says how it ended, or puts the old state back.
    pub(crate) fn gone(&self, at: At, why: &str) {
        // Only where a go keeps a state: a dial no go made waits on none.
        let held = self.0.held.lock().unwrap();
        if held
            .get(&at)
            .is_some_and(|one| matches!(one.reach, Reach::Live { .. } | Reach::Away { .. }))
        {
            self.keep(
                held,
                at,
                Reach::Away {
                    why: why.to_owned(),
                },
            );
        }
    }

    /// A road live on `at` ended so, `reach`. The door's signed refusal
    /// stands even where its connection was already reported gone. A
    /// newer go or a refusal of its own still stands.
    ///
    /// Where the hold goes again at once (`anew`), a replacement hold
    /// for the same key can get there first. It inherits neither the
    /// old road nor a wait for it, even where it just said GONE.
    pub(crate) fn ended(&self, at: At, reach: Reach, anew: bool) -> Reach {
        let mut held = self.0.held.lock().unwrap();
        match held.get(&at).map(|one| &one.reach) {
            Some(Reach::Live { .. } | Reach::Away { .. })
                if anew && matches!(reach, Reach::Away { .. }) =>
            {
                held.remove(&at);
                drop(held);
                self.0.changed.send_modify(|count| *count += 1);
                reach
            }
            Some(Reach::Live { .. }) => self.keep(held, at, reach),
            Some(Reach::Away { .. }) if matches!(reach, Reach::Refused { .. }) => {
                self.keep(held, at, reach)
            }
            Some(now) => now.clone(),
            None => reach,
        }
    }

    /// A connection to `at` was made: the road is there again, and a
    /// dial waits no more. Its count of aways stands, so a road that
    /// comes and goes still waits longer each time it ends.
    pub(crate) fn opened(&self, at: &At) {
        let mut held = self.0.held.lock().unwrap();
        if let Some(held) = held.get_mut(at)
            && matches!(held.reach, Reach::Away { .. })
            && held.until.take().is_some()
        {
            self.0.changed.send_modify(|count| *count += 1);
        }
    }

    /// Puts back what `at` held before a go that ended with no answer,
    /// as its caller let go of it.
    fn undo(&self, at: At, was: Option<State>) {
        let mut held = self.0.held.lock().unwrap();
        if !matches!(
            held.get(&at),
            Some(State {
                reach: Reach::Connecting,
                ..
            })
        ) {
            return;
        }
        match was {
            Some(was) => held.insert(at, was),
            None => held.remove(&at),
        };
        drop(held);
        self.0.changed.send_modify(|count| *count += 1);
    }
}

impl Reaches {
    /// Starts a go to `at`, under one lock: `Connecting`, and what it held
    /// before, put back where the go is let go of before it ends. Else the
    /// state that holds the go back, with no dial: another go on its way
    /// there, a refusal, or an away still waiting. The Person asking
    /// again (`Retry`, `Rejoin`) and a go on by another pairing (`Renewed`)
    /// pass the last two; only the Person's starts the wait anew.
    pub(crate) fn going(&self, at: At, attempt: Attempt) -> Result<Going<'_>, Reach> {
        let passes = attempt != Attempt::Normal;
        let mut held = self.0.held.lock().unwrap();
        let was = held.get(&at).cloned();
        if let Some(was) = &was {
            let waits = was.until.is_some_and(|until| until > Instant::now());
            match was.reach {
                Reach::Connecting => return Err(Reach::Connecting),
                Reach::Refused { .. } if !passes => return Err(was.reach.clone()),
                Reach::Away { .. } if !passes && waits => return Err(was.reach.clone()),
                _ => {}
            }
        }
        let connecting = State {
            reach: Reach::Connecting,
            aways: match attempt {
                Attempt::Retry | Attempt::Rejoin => 0,
                Attempt::Normal | Attempt::Renewed { .. } => aways_after(was.as_ref()),
            },
            until: None,
            live_since: None,
        };
        held.insert(at, connecting);
        drop(held);
        self.0.changed.send_modify(|count| *count += 1);
        Ok(Going {
            reaches: self,
            at,
            was,
            attempt,
            ended: false,
        })
    }
}

/// A go on its way: what its machine held before, put back if it is let
/// go of before it ends.
pub(crate) struct Going<'a> {
    reaches: &'a Reaches,
    at: At,
    was: Option<State>,
    attempt: Attempt,
    ended: bool,
}

impl Going<'_> {
    /// An unconfirmed new pairing cannot undo the door's refusal. Another
    /// ID handed there, which the door does not take either (`unknown`),
    /// or an older one that did not get in, leaves what the last go came
    /// to, and its wait.
    pub(crate) fn end(mut self, reach: Reach, unknown: bool) -> Reach {
        if let Attempt::Renewed { newer } = self.attempt
            && (unknown || !newer)
            && !matches!(reach, Reach::Live { .. })
            && let Some(was) = &self.was
        {
            // Put back as this go is let go of.
            return was.reach.clone();
        }
        self.ended = true;
        let before = self.was.take().map(|one| one.reach);
        let reach = match (self.attempt, before, reach) {
            (Attempt::Rejoin, Some(kept @ Reach::Refused { .. }), Reach::Away { .. }) => kept,
            (_, _, now) => now,
        };
        self.reaches.set(self.at, reach)
    }
}

impl Drop for Going<'_> {
    fn drop(&mut self) {
        if !self.ended {
            self.reaches.undo(self.at, self.was.take());
        }
    }
}
