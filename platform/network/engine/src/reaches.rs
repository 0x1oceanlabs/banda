//! Where each device of this engine stands at each machine, as its last
//! go there found it (#3045): the one state a go, a hold and the page
//! read, and the waits of a machine away.

use crate::going::Reach;
use iroh::PublicKey;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::watch;
use tokio::time::Instant;

/// The first wait before a machine away is dialled again; each away after
/// doubles it, to [`WAITS_MOST`].
pub const WAITS_FIRST: Duration = Duration::from_secs(1);
/// The longest wait: a machine away is dialled once a minute at most.
pub const WAITS_MOST: Duration = Duration::from_secs(60);
/// How long a road holds before its end counts as the first away again:
/// one that ends sooner waits longer than the last, so a road that comes
/// and goes is dialled ever more slowly.
pub const HELD_LONG: Duration = Duration::from_secs(60);

/// A device's key and a machine's host key: whose state, and where.
pub(crate) type At = (PublicKey, PublicKey);

/// A state kept, and for one away, how many aways in a row and until
/// when it is not dialled; for one live, since when.
#[derive(Clone, Debug)]
struct Held {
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
    held: Mutex<HashMap<At, Held>>,
    changed: watch::Sender<u64>,
}

/// The wait after `aways` aways in a row.
fn wait(aways: u32) -> Duration {
    let doubled = WAITS_FIRST.saturating_mul(1 << aways.saturating_sub(1).min(16));
    doubled.min(WAITS_MOST)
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
        let mut held = self.0.held.lock().unwrap();
        let was = held.get(&at).cloned();
        let aways = was.as_ref().map_or(0, |was| was.aways);
        let live_since = was.as_ref().and_then(|was| was.live_since);
        let (aways, until, live_since) = match reach {
            Reach::Away { .. } => {
                let held_long = live_since.is_some_and(|since| since.elapsed() >= HELD_LONG);
                let aways = if held_long { 1 } else { aways + 1 };
                (aways, Some(Instant::now() + wait(aways)), None)
            }
            // Since the road it is live on now: a move to another road
            // holds anew.
            Reach::Live { .. } => {
                let same = was.as_ref().is_some_and(|was| was.reach == reach);
                let since = live_since.filter(|_| same);
                (aways, None, since.or_else(|| Some(Instant::now())))
            }
            _ => (0, None, None),
        };
        let now = Held {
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

    /// A connection to `at` was closed with `GONE`: away, for `why`,
    /// unless its door refused it already. Only a go's hello says refused.
    pub(crate) fn gone(&self, at: At, why: &str) {
        // Only where a go keeps a state: a dial no go made waits on none.
        let kept = self.of(&at);
        if kept.is_some_and(|kept| !matches!(kept, Reach::Refused { .. })) {
            self.set(
                at,
                Reach::Away {
                    why: why.to_owned(),
                },
            );
        }
    }

    /// A road live on `at` ended so, `reach`: kept only while it is still
    /// live there, as another go, a refusal or a connection closed as
    /// gone may have said more since. What `at` holds now.
    pub(crate) fn ended(&self, at: At, reach: Reach) -> Option<Reach> {
        match self.of(&at) {
            Some(Reach::Live { .. }) => Some(self.set(at, reach)),
            now => now,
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

    /// Starts a go to `at`, under one lock: `Connecting`, and what it held
    /// before, to put back where the go ends with no answer. Else the
    /// state that holds the go back, with no dial: another go on its way
    /// there, a refusal, or an away still waiting. The Person asking
    /// again (`retry`) passes the last two, and the wait starts anew.
    fn start(&self, at: At, retry: bool) -> Result<Option<Held>, Reach> {
        let mut held = self.0.held.lock().unwrap();
        let was = held.get(&at).cloned();
        if let Some(was) = &was {
            let waits = was.until.is_some_and(|until| until > Instant::now());
            match was.reach {
                Reach::Connecting => return Err(Reach::Connecting),
                Reach::Refused { .. } if !retry => return Err(was.reach.clone()),
                Reach::Away { .. } if !retry && waits => return Err(was.reach.clone()),
                _ => {}
            }
        }
        let aways = match retry {
            true => 0,
            false => was.as_ref().map_or(0, |was| was.aways),
        };
        let connecting = Held {
            reach: Reach::Connecting,
            aways,
            until: None,
            live_since: None,
        };
        held.insert(at, connecting);
        drop(held);
        self.0.changed.send_modify(|count| *count += 1);
        Ok(was)
    }

    /// Puts back what `at` held before a go that ended with no answer,
    /// as its caller let go of it.
    fn undo(&self, at: At, was: Option<Held>) {
        let mut held = self.0.held.lock().unwrap();
        if !matches!(
            held.get(&at),
            Some(Held {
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
    /// Starts a go to `at` (see `start`), which puts back what was where
    /// it is let go of before it ends; else the state that holds it back.
    pub(crate) fn going(&self, at: At, retry: bool) -> Result<Going<'_>, Reach> {
        let was = self.start(at, retry)?;
        Ok(Going {
            reaches: self,
            at,
            was,
            ended: false,
        })
    }
}

/// A go on its way: what its machine held before, put back if it is let
/// go of before it ends.
pub(crate) struct Going<'a> {
    reaches: &'a Reaches,
    at: At,
    was: Option<Held>,
    ended: bool,
}

impl Going<'_> {
    /// Ends the go with `reach`, kept.
    pub(crate) fn end(mut self, reach: Reach) -> Reach {
        self.ended = true;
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
