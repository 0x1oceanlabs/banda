//! When the engine moves onto a copy in place (ADR 0119, decision 3): the
//! policy, one pure function of what holds now ([`next`], and [`now`] for
//! the Person's Update), apart from the mechanism, which is the
//! engine's ([`Restart`]: the module asks, the engine stops as a TERM
//! stops it and runs the new copy in its place).
//!
//! Nothing runs means no Turn runs, no terminal a restart would end is
//! open (one outside a holder: a held one is handed over, ADR 0175,
//! decision 10), and no key reached one in the last
//! [`QUIET_MS`]: the keys the Person types into this machine's terminals,
//! the one input the engine itself receives. A Thread's composer is the
//! window's, and a Turn it sends holds the restart anyway.

use banda_kernel::InHand;
use banda_machines::TakeUpdates;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::Arc;
use tokio::sync::watch;
use ts_rs::TS;

/// How long after a key the engine still waits: it never restarts under
/// the Person's hands.
pub const QUIET_MS: i64 = 10 * 60 * 1000;

/// How long a drain holds new Turns at most (ADR 0086, decision 6): with
/// Turns that still run it closes then, with no restart, whoever opened
/// it (ADR 0215).
pub const DRAIN_MS: i64 = 10 * 60 * 1000;

/// How long an update waits for a moment with no Turn before the engine
/// drains by itself, and again after a drain that did not end them, the
/// Person's Update too.
pub const DRAIN_AFTER: i64 = 60 * 60 * 1000;

/// How many drains in a row may end with Turns that still run before the
/// engine opens no more (ADR 0222): where Agents never pause, each only
/// held their next Turns.
pub const DRAINS: u32 = 3;

/// How this engine can move onto another copy, as it was started.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Moves {
    /// It runs the new copy in its own place: the session's service,
    /// macOS's launchd job, or an engine started in a shell.
    Itself,
    /// It cannot, and why, in words: the window's child moves as Banda
    /// restarts.
    Never(String),
}

/// What holds now, for [`next`] and [`now`].
#[derive(Clone, Debug)]
pub struct Facts<'a> {
    /// Whether a copy waits in place to be moved onto.
    pub ready: bool,
    /// What machine.toml says of updates.
    pub take: TakeUpdates,
    pub moves: &'a Moves,
    /// The Turns that run on this machine.
    pub turns: usize,
    pub in_hand: InHand,
    /// Now, in ms since the epoch.
    pub now: i64,
}

/// What a copy in place waits for before the engine moves onto it, as
/// `updates.state` says it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "updates/")]
pub struct Waits {
    /// The Turns that run.
    #[serde(default)]
    pub turns: u32,
    /// The terminals open that a restart would end: none in a holder.
    #[serde(default)]
    pub terminals: u32,
    /// Until when the Person's last key holds it, in ms since the epoch.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "number")]
    pub typed_until: Option<i64>,
    /// The Person: machine.toml says `updates = "ask"`.
    #[serde(default)]
    pub person: bool,
    /// Why this engine does not move by itself, in words: it moves as
    /// Banda restarts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub restart: Option<String>,
    /// Until when no new Turn starts, as the engine drains, in ms since
    /// the epoch: those that run end, and the engine moves.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "number")]
    pub drains_until: Option<i64>,
    /// [`DRAINS`] drains ended none of the Turns, and no more open: it
    /// moves once none runs, or as the Person stops them.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub gave_up: bool,
}

impl Waits {
    /// It waits for Turns alone: nothing a drain cannot end.
    pub(crate) fn turns_alone(&self) -> bool {
        self.turns > 0
            && *self
                == (Waits {
                    turns: self.turns,
                    ..Waits::default()
                })
    }
}

/// What the engine does with a copy in place.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Next {
    /// There is none, or machine.toml says `updates = "off"`.
    Nothing,
    /// Nothing runs: it moves now.
    Move,
    /// It waits for what [`Waits`] says.
    Wait(Waits),
}

/// What the engine does by itself, by what holds now.
pub fn next(facts: &Facts<'_>) -> Next {
    if !facts.ready || facts.take == TakeUpdates::Off {
        return Next::Nothing;
    }
    if let Moves::Never(why) = facts.moves {
        return Next::Wait(Waits {
            restart: Some(why.clone()),
            ..Waits::default()
        });
    }
    let turns = u32::try_from(facts.turns).unwrap_or(u32::MAX);
    if facts.take == TakeUpdates::Ask {
        // The Person's Update waits for the Turns: they are told before it.
        return Next::Wait(Waits {
            turns,
            person: true,
            ..Waits::default()
        });
    }
    let typed_until = (facts.in_hand.typed)
        .map(|typed| typed + QUIET_MS)
        .filter(|until| *until > facts.now);
    let waits = Waits {
        turns,
        terminals: u32::try_from(facts.in_hand.terminals).unwrap_or(u32::MAX),
        typed_until,
        ..Waits::default()
    };
    if waits == Waits::default() {
        Next::Move
    } else {
        Next::Wait(waits)
    }
}

/// What the Person's Update does at once (ADR 0137, decisions 3 and 4).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Does {
    /// The engine moves onto the copy in place.
    pub engine: bool,
    /// The app is asked to restart into its version ready.
    pub app: bool,
    /// The rest waits until no Turn runs.
    pub held: bool,
}

/// What the Person's Update does now, or why nothing, in words: the
/// engine moves where a copy is ready and it moves by itself, and the
/// app restarts where it has a version ready (`app`). While Turns run
/// that this would end, it refuses, unless `force`, as the Person said
/// to stop them; or holds what ends them until none runs, with `wait`.
/// Open terminals and keys hold it not: the Person asks.
pub fn now(facts: &Facts<'_>, app: bool, force: bool, wait: bool) -> Result<Does, Refused> {
    let itself = matches!(facts.moves, Moves::Itself);
    let engine = facts.ready && itself;
    if !engine && !app {
        return Err(match facts.moves {
            Moves::Never(why) if facts.ready => Refused::Never(why.clone()),
            _ => Refused::Nothing,
        });
    }
    // What ends the Turns: the engine's move, or the app's restart where
    // the engine stops with the app.
    let stops = engine || !itself;
    if stops && facts.turns > 0 && !force {
        if !wait {
            return Err(Refused::Working(facts.turns));
        }
        // An app's restart beside an engine that goes on ends nothing.
        return Ok(Does {
            engine: false,
            app: app && itself,
            held: true,
        });
    }
    Ok(Does {
        engine,
        app,
        held: false,
    })
}

/// A drain open (ADR 0086, decision 6): no new Turn starts until
/// `until`, in ms since the epoch, while those that run end. The
/// Person's Update opened it, or the engine did; either way it closes
/// with no restart while one still runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Drain {
    pub until: i64,
    pub person: bool,
}

/// What [`drain`] says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Drained {
    /// No drain.
    Shut,
    /// It holds new Turns.
    Open(Drain),
    /// The drain is over with Turns that run: it closes, and another opens
    /// no sooner than [`DRAIN_AFTER`], or none after [`DRAINS`] of them.
    Missed,
}

/// What the drain does now: `open` is the one that holds, `held` whether
/// the Person's Update waits for the Turns, `next` what [`next`] says, and
/// `since` since when it has waited for Turns, or none where a drain opens
/// at once. It cuts no Turn (ADR 0215).
fn drain(open: Option<Drain>, held: bool, next: &Next, since: Option<i64>, now: i64) -> Drained {
    let alone = matches!(next, Next::Wait(waits) if waits.turns_alone());
    if !held && !alone {
        return Drained::Shut;
    }
    match open.filter(|open| open.person == held) {
        Some(open) if now >= open.until => Drained::Missed,
        Some(open) => Drained::Open(open),
        None if since.is_none_or(|since| now - since >= DRAIN_AFTER) => Drained::Open(Drain {
            until: now + DRAIN_MS,
            person: held,
        }),
        None => Drained::Shut,
    }
}

/// What the engine keeps of its drain between looks: the one open, since
/// when the copy has waited for Turns, whether the Person's Update was
/// held at the last look, and how many drains in a row closed with Turns
/// that ran.
#[derive(Clone, Copy, Debug, Default)]
pub struct Draining {
    open: Option<Drain>,
    since: Option<i64>,
    held: bool,
    missed: u32,
}

impl Draining {
    /// What the drain does now, and keeps it. The engine drains by itself
    /// once it waited [`DRAIN_AFTER`] for Turns alone, the Person's Update
    /// at once. One over with Turns that run, or the Person's taken back,
    /// lets the next open no sooner than [`DRAIN_AFTER`] on; after
    /// [`DRAINS`] of them none opens, until none of the `turns` runs or
    /// an Update of the Person's is held anew. One a key or a terminal
    /// closed held Turns for nothing too, and counts.
    pub fn step(&mut self, held: bool, next: &Next, turns: usize, now: i64) -> Drained {
        let at_once = held && !self.held;
        let taken_back = self.held && !held;
        self.held = held;
        if at_once || turns == 0 {
            self.missed = 0;
        }
        self.since = match next {
            _ if taken_back => Some(now),
            Next::Wait(waits) if waits.turns_alone() => self.since.or(Some(now)),
            _ if held => self.since.or(Some(now)),
            _ => None,
        };
        let since = self.since.filter(|_| !at_once);
        let drained = if self.gave_up() {
            Drained::Shut
        } else {
            drain(self.open, held, next, since, now)
        };
        self.open = match drained {
            Drained::Open(open) => Some(open),
            Drained::Missed => {
                self.missed += 1;
                tracing::info!(
                    missed = self.missed,
                    of = DRAINS,
                    "the drain is over with Turns that run: no restart"
                );
                self.since = Some(now);
                None
            }
            Drained::Shut => {
                if self.open.is_some() && turns > 0 && !taken_back {
                    self.missed += 1;
                }
                None
            }
        };
        drained
    }

    /// Whether no drain opens any more: [`DRAINS`] ended none of the Turns.
    fn gave_up(&self) -> bool {
        self.missed >= DRAINS
    }

    /// What the copy waits for, with until when the drain open holds, or
    /// that none opens any more: though the engine would not move by
    /// itself, the Person's Update waits all the same, for the `turns`
    /// that run.
    pub fn says(&self, waits: Option<Waits>, turns: usize) -> Option<Waits> {
        let gave_up = self.gave_up() && turns > 0;
        if self.open.is_none() && !(self.held && turns > 0) {
            return waits.map(|waits| Waits { gave_up, ..waits });
        }
        Some(Waits {
            turns: u32::try_from(turns).unwrap_or(u32::MAX),
            drains_until: self.open.map(|open| open.until),
            gave_up,
            ..waits.unwrap_or_default()
        })
    }

    /// When it would change by itself: the drain open is over, or the
    /// engine would open one.
    pub fn looks(&self) -> Option<i64> {
        match self.open {
            Some(open) => Some(open.until),
            None if self.gave_up() => None,
            None => self.since.map(|since| since + DRAIN_AFTER),
        }
    }
}

/// Why an Update did nothing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refused {
    /// No copy waits: this one is the newest in place.
    Nothing,
    /// This engine does not move by itself, and why.
    Never(String),
    /// This many Turns run, and the Person has not said to stop them.
    Working(usize),
}

/// How the updates module asks the engine to move onto a copy: the
/// engine stops as asked to, then runs the program in its own place.
#[derive(Clone, Debug)]
pub struct Restart(Arc<Asked>);

#[derive(Debug)]
struct Asked {
    moves: Moves,
    to: watch::Sender<Option<PathBuf>>,
}

impl Restart {
    /// A restart of an engine that moves as `moves` says.
    pub fn new(moves: Moves) -> Restart {
        Restart(Arc::new(Asked {
            moves,
            to: watch::Sender::new(None),
        }))
    }

    pub fn moves(&self) -> &Moves {
        &self.0.moves
    }

    /// Asks the engine to stop and run `program` in its place; the first
    /// asked holds.
    pub fn ask(&self, program: PathBuf) {
        self.0.to.send_if_modified(|to| {
            let first = to.is_none();
            if first {
                *to = Some(program);
            }
            first
        });
    }

    /// Whether it was asked already: the engine stops, and moves.
    pub fn moving(&self) -> bool {
        self.0.to.borrow().is_some()
    }

    /// The program to run in this one's place, once asked.
    pub async fn asked(&self) -> PathBuf {
        let mut to = self.0.to.subscribe();
        loop {
            if let Some(program) = to.borrow_and_update().clone() {
                return program;
            }
            if to.changed().await.is_err() {
                return std::future::pending().await;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: i64 = 1_000_000_000;

    fn idle(moves: &Moves) -> Facts<'_> {
        Facts {
            ready: true,
            take: TakeUpdates::WhenIdle,
            moves,
            turns: 0,
            in_hand: InHand::default(),
            now: NOW,
        }
    }

    #[test]
    fn the_engine_drains_by_itself_after_an_hour_and_never_cuts() {
        let turns = Next::Wait(Waits {
            turns: 2,
            ..Waits::default()
        });
        let typed = Next::Wait(Waits {
            turns: 2,
            typed_until: Some(NOW + 1),
            ..Waits::default()
        });
        let early = Some(NOW - DRAIN_AFTER + 1);
        let late = Some(NOW - DRAIN_AFTER);
        assert_eq!(drain(None, false, &turns, early, NOW), Drained::Shut);
        let open = Drain {
            until: NOW + DRAIN_MS,
            person: false,
        };
        assert_eq!(drain(None, false, &turns, late, NOW), Drained::Open(open));
        assert_eq!(
            drain(None, false, &typed, late, NOW),
            Drained::Shut,
            "a key or a terminal is no drain's to end"
        );
        assert_eq!(
            drain(Some(open), false, &turns, late, NOW + 1),
            Drained::Open(open)
        );
        assert_eq!(
            drain(Some(open), false, &turns, late, open.until),
            Drained::Missed,
            "over, it closes and cuts nothing"
        );
        assert_eq!(
            drain(Some(open), false, &Next::Move, late, NOW),
            Drained::Shut
        );
    }

    #[test]
    fn a_drain_over_opens_none_again_for_an_hour() {
        let turns = Next::Wait(Waits {
            turns: 1,
            ..Waits::default()
        });
        let mut draining = Draining::default();
        assert_eq!(draining.step(false, &turns, 1, NOW), Drained::Shut);
        assert_eq!(draining.looks(), Some(NOW + DRAIN_AFTER));
        let later = NOW + DRAIN_AFTER;
        assert!(matches!(
            draining.step(false, &turns, 1, later),
            Drained::Open(_)
        ));
        let over = later + DRAIN_MS;
        assert_eq!(draining.step(false, &turns, 1, over), Drained::Missed);
        assert_eq!(draining.step(false, &turns, 1, over + 1), Drained::Shut);
        assert_eq!(draining.looks(), Some(over + DRAIN_AFTER));
    }

    /// Steps `draining` through drains that miss, from `at`, until it gave
    /// up; the moment the last was over.
    fn miss_all(draining: &mut Draining, held: bool, next: &Next, mut at: i64) -> i64 {
        for missed in 1..=DRAINS {
            assert!(matches!(draining.step(held, next, 1, at), Drained::Open(_)));
            at += DRAIN_MS;
            assert_eq!(draining.step(held, next, 1, at), Drained::Missed);
            let said = draining.says(None, 1).or_else(|| match next {
                Next::Wait(waits) => draining.says(Some(waits.clone()), 1),
                _ => None,
            });
            assert_eq!(said.unwrap().gave_up, missed == DRAINS);
            if missed < DRAINS {
                at += DRAIN_AFTER;
            }
        }
        at
    }

    #[test]
    fn where_turns_never_pause_it_gives_up_draining_until_none_runs() {
        let turns = Next::Wait(Waits {
            turns: 1,
            ..Waits::default()
        });
        let typed = Next::Wait(Waits {
            turns: 1,
            typed_until: Some(NOW),
            ..Waits::default()
        });
        let mut draining = Draining::default();
        draining.step(false, &turns, 1, NOW);
        let over = miss_all(&mut draining, false, &turns, NOW + DRAIN_AFTER);
        // Whatever time goes by, or key is typed, no Turn is held again.
        for (next, days) in [(&turns, 1), (&typed, 2), (&turns, 3)] {
            let at = over + days * 24 * DRAIN_AFTER;
            assert_eq!(draining.step(false, next, 1, at), Drained::Shut);
            assert_eq!(draining.looks(), None);
        }
        // None ran for a moment, though a terminal held the move: anew.
        let paused = over + 90 * DRAIN_AFTER;
        let terminal = Next::Wait(Waits {
            terminals: 1,
            ..Waits::default()
        });
        assert_eq!(draining.step(false, &terminal, 0, paused), Drained::Shut);
        assert_eq!(draining.step(false, &turns, 1, paused + 1), Drained::Shut);
        assert!(!draining.says(Some(Waits::default()), 1).unwrap().gave_up);
        assert_eq!(draining.looks(), Some(paused + 1 + DRAIN_AFTER));
    }

    #[test]
    fn a_drain_a_key_closed_held_turns_for_nothing_too() {
        let wait = |typed_until| {
            Next::Wait(Waits {
                turns: 1,
                typed_until,
                ..Waits::default()
            })
        };
        let mut draining = Draining::default();
        let mut at = NOW;
        for _ in 0..DRAINS {
            draining.step(false, &wait(None), 1, at);
            at += DRAIN_AFTER;
            let drained = draining.step(false, &wait(None), 1, at);
            assert!(matches!(drained, Drained::Open(_)));
            at += 1;
            let typed = wait(Some(at + QUIET_MS));
            assert_eq!(draining.step(false, &typed, 1, at), Drained::Shut);
            at += QUIET_MS;
        }
        at += 2 * DRAIN_AFTER;
        assert_eq!(draining.step(false, &wait(None), 1, at), Drained::Shut);
        assert_eq!(draining.looks(), None);
    }

    #[test]
    fn an_update_held_with_no_turn_left_counts_anew() {
        // As while the app downloads a newer version: it stays held.
        let mut draining = Draining::default();
        let over = miss_all(&mut draining, true, &Next::Nothing, NOW);
        let later = over + 24 * DRAIN_AFTER;
        draining.step(true, &Next::Nothing, 0, later);
        assert!(!draining.says(None, 1).unwrap().gave_up);
    }

    #[test]
    fn the_persons_update_gives_up_too_and_said_anew_drains_again() {
        let turns = Next::Wait(Waits {
            turns: 1,
            ..Waits::default()
        });
        // Whatever the engine would do by itself, as one set to ask.
        for next in [&turns, &Next::Nothing] {
            let mut draining = Draining::default();
            let over = miss_all(&mut draining, true, next, NOW);
            let later = over + 24 * DRAIN_AFTER;
            assert_eq!(draining.step(true, next, 1, later), Drained::Shut);
            assert_eq!(draining.looks(), None);
            draining.step(false, next, 1, later + 1);
            assert!(matches!(
                draining.step(true, next, 1, later + 2),
                Drained::Open(Drain { person: true, .. })
            ));
            assert!(!draining.says(None, 1).unwrap().gave_up);
        }
    }

    #[test]
    fn the_persons_update_drains_at_once_and_cuts_none() {
        let turns = Next::Wait(Waits {
            turns: 1,
            ..Waits::default()
        });
        let open = |at| {
            Drained::Open(Drain {
                until: at + DRAIN_MS,
                person: true,
            })
        };
        // Whatever the engine would do by itself, as one set to ask.
        for next in [&turns, &Next::Nothing] {
            let mut draining = Draining::default();
            assert_eq!(draining.step(false, next, 1, NOW), Drained::Shut);
            assert_eq!(draining.step(true, next, 1, NOW), open(NOW));
            assert_eq!(draining.step(true, next, 1, NOW + 1), open(NOW));
            // Over, it lets new Turns start, and tries again in an hour.
            let over = NOW + DRAIN_MS;
            assert_eq!(draining.step(true, next, 1, over), Drained::Missed);
            assert_eq!(draining.step(true, next, 1, over + 1), Drained::Shut);
            assert_eq!(draining.looks(), Some(over + DRAIN_AFTER));
            // It says still for how many it waits.
            let said = draining.says(None, 1).unwrap();
            assert_eq!((said.turns, said.drains_until), (1, None));
            let again = over + DRAIN_AFTER;
            assert_eq!(draining.step(true, next, 1, again), open(again));
            // Taken back, it shuts, and none opens at once after it.
            assert_eq!(draining.step(false, next, 1, again + 1), Drained::Shut);
            assert_eq!(draining.step(false, next, 1, again + 2), Drained::Shut);
            // Said anew, it drains at once.
            let anew = again + 3;
            assert_eq!(draining.step(true, next, 1, anew), open(anew));
        }
    }

    #[test]
    fn the_persons_update_starts_its_own_time_over_the_engines_drain() {
        let turns = Next::Wait(Waits {
            turns: 1,
            ..Waits::default()
        });
        let mut draining = Draining::default();
        draining.step(false, &turns, 1, NOW);
        let engines = NOW + DRAIN_AFTER;
        assert!(matches!(
            draining.step(false, &turns, 1, engines),
            Drained::Open(Drain { person: false, .. })
        ));
        assert_eq!(
            draining.step(true, &turns, 1, engines + 5),
            Drained::Open(Drain {
                until: engines + 5 + DRAIN_MS,
                person: true,
            })
        );
    }

    #[test]
    fn it_moves_by_itself_once_nothing_runs() {
        let itself = Moves::Itself;
        let child = Moves::Never("The window's child moves as Banda restarts".to_owned());
        let typed = |ago| InHand {
            typed: Some(NOW - ago),
            ..InHand::default()
        };
        let wait = |waits| Next::Wait(waits);
        let table: Vec<(&str, Facts<'_>, Next)> = vec![
            ("idle", idle(&itself), Next::Move),
            (
                "no copy waits",
                Facts {
                    ready: false,
                    ..idle(&itself)
                },
                Next::Nothing,
            ),
            (
                "off",
                Facts {
                    take: TakeUpdates::Off,
                    turns: 2,
                    ..idle(&itself)
                },
                Next::Nothing,
            ),
            (
                "ask",
                Facts {
                    take: TakeUpdates::Ask,
                    turns: 2,
                    ..idle(&itself)
                },
                wait(Waits {
                    turns: 2,
                    person: true,
                    ..Waits::default()
                }),
            ),
            (
                "the window's child",
                idle(&child),
                wait(Waits {
                    restart: Some("The window's child moves as Banda restarts".to_owned()),
                    ..Waits::default()
                }),
            ),
            (
                "Turns run",
                Facts {
                    turns: 2,
                    ..idle(&itself)
                },
                wait(Waits {
                    turns: 2,
                    ..Waits::default()
                }),
            ),
            (
                "a terminal is open",
                Facts {
                    in_hand: InHand {
                        terminals: 1,
                        running: 0,
                        typed: None,
                    },
                    ..idle(&itself)
                },
                wait(Waits {
                    terminals: 1,
                    ..Waits::default()
                }),
            ),
            (
                "a key a minute ago",
                Facts {
                    in_hand: typed(60_000),
                    ..idle(&itself)
                },
                wait(Waits {
                    typed_until: Some(NOW - 60_000 + QUIET_MS),
                    ..Waits::default()
                }),
            ),
            (
                "a key ten minutes ago",
                Facts {
                    in_hand: typed(QUIET_MS),
                    ..idle(&itself)
                },
                Next::Move,
            ),
            (
                "all at once",
                Facts {
                    turns: 1,
                    in_hand: InHand {
                        terminals: 3,
                        running: 0,
                        typed: Some(NOW),
                    },
                    ..idle(&itself)
                },
                wait(Waits {
                    turns: 1,
                    terminals: 3,
                    typed_until: Some(NOW + QUIET_MS),
                    ..Waits::default()
                }),
            ),
        ];
        for (what, facts, expected) in table {
            assert_eq!(next(&facts), expected, "{what}");
        }
    }

    #[test]
    fn an_update_warns_only_while_turns_run() {
        let itself = Moves::Itself;
        let engine = Does {
            engine: true,
            app: false,
            held: false,
        };
        let busy = Facts {
            turns: 2,
            in_hand: InHand {
                terminals: 1,
                running: 0,
                typed: Some(NOW),
            },
            take: TakeUpdates::Off,
            ..idle(&itself)
        };
        assert_eq!(now(&busy, false, false, false), Err(Refused::Working(2)));
        assert_eq!(
            now(&busy, false, true, false),
            Ok(engine),
            "the Person said to"
        );
        let no_turns = Facts { turns: 0, ..busy };
        assert_eq!(
            now(&no_turns, false, false, false),
            Ok(engine),
            "terminals and keys hold it not"
        );
        let none = Facts {
            ready: false,
            ..idle(&itself)
        };
        assert_eq!(now(&none, false, true, false), Err(Refused::Nothing));
        let child = Moves::Never("why".to_owned());
        assert_eq!(
            now(&idle(&child), false, true, false),
            Err(Refused::Never("why".to_owned()))
        );
    }

    #[test]
    fn one_update_takes_the_engine_and_the_app_and_waits_only_for_what_it_would_stop() {
        let itself = Moves::Itself;
        let child = Moves::Never("why".to_owned());
        let does = |engine, app, held| Ok(Does { engine, app, held });
        // Nothing runs: both go, each where it has something ready.
        assert_eq!(
            now(&idle(&itself), true, false, false),
            does(true, true, false)
        );
        let none = Facts {
            ready: false,
            ..idle(&itself)
        };
        assert_eq!(now(&none, true, false, false), does(false, true, false));
        assert_eq!(
            now(&idle(&child), true, false, false),
            does(false, true, false)
        );
        // Agents work. An engine that goes on is not stopped by its app's
        // restart; one that moves, or stops with the app, is.
        let busy = |moves| Facts {
            turns: 1,
            ..idle(moves)
        };
        let app_only = Facts {
            ready: false,
            ..busy(&itself)
        };
        assert_eq!(now(&app_only, true, false, false), does(false, true, false));
        assert_eq!(
            now(&busy(&itself), true, false, false),
            Err(Refused::Working(1))
        );
        assert_eq!(
            now(&busy(&child), true, false, false),
            Err(Refused::Working(1))
        );
        // Waiting: the app restarts now where that ends nothing, and the
        // rest is held.
        assert_eq!(
            now(&busy(&itself), true, false, true),
            does(false, true, true)
        );
        assert_eq!(
            now(&busy(&child), true, false, true),
            does(false, false, true)
        );
        assert_eq!(
            now(&busy(&child), true, true, false),
            does(false, true, false)
        );
    }

    #[tokio::test]
    async fn the_first_program_asked_holds() {
        let restart = Restart::new(Moves::Itself);
        let heard = restart.clone();
        let asked = tokio::spawn(async move { heard.asked().await });
        restart.ask(PathBuf::from("/a/banda"));
        restart.ask(PathBuf::from("/b/banda"));
        assert_eq!(asked.await.unwrap(), PathBuf::from("/a/banda"));
        assert_eq!(
            restart.asked().await,
            PathBuf::from("/a/banda"),
            "asked later too"
        );
    }
}
