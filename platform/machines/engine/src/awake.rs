//! Keeps this machine from idle sleep while its Agents work, while the
//! Person keeps it awake by hand, and while it is on power when they say so
//! (ADR 0097, decisions 1 to 4, and "By hand"). The
//! engine takes one hold at a time, by its system's own means, named
//! "Banda" with why: macOS's power assertion, as `caffeinate -i` makes
//! one, and logind's `idle` and `sleep` locks on Linux. Windows takes
//! none yet (ADR 0090), so it says no why.
//!
//! Only idle sleep: the display still sleeps, and the Person's own Sleep,
//! a closed lid and a low battery still sleep the machine. Banda never
//! changes the system's power settings. The system lets the hold go as
//! the engine ends, however it ends.
//!
//! [`why`] is the rule, a plain function. [`keep`] follows the count of
//! running Turns, `machine.toml` and the power source, and holds the
//! machine as the rule says, through a [`System`]: the tests give it one
//! of their own. A hold the system did not answer for in full, as when
//! its bus went, is taken again in a while, the reason the same. What the
//! rule says now, [`Keeping::why`], `machine.power` says to other
//! machines' windows (`power.rs`).

use serde::{Deserialize, Serialize};
use std::time::Duration;
use tokio::sync::watch;
use tokio::time::Instant;
use ts_rs::TS;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;

/// How long the machine stays awake after the last Turn ended, so the
/// Person's next message, sent from another machine, finds it awake.
pub const TAIL: Duration = Duration::from_secs(10 * 60);

/// How often the power source is read, while it matters.
const POWER_EVERY: Duration = Duration::from_secs(30);

/// How soon a hold the system did not answer for in full is taken again.
const AGAIN_AFTER: Duration = Duration::from_secs(30);

/// How often the clock is read while the machine is kept awake by hand
/// until a time, so a machine that slept meanwhile lets go soon after it
/// wakes: what waits here counts no sleep.
const CLOCK_EVERY: Duration = Duration::from_secs(60);

/// When this machine stays awake, as its `machine.toml` says.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "machines/")]
pub struct Awake {
    /// While its Agents work, and for 10 minutes after ([`TAIL`]).
    pub while_working: bool,
    /// While it is on power, Agents or none.
    pub plugged_in: bool,
    /// By the Person's hand, until when. The engine's alone: a window reads
    /// it in the file, as it writes it.
    #[serde(skip)]
    #[ts(skip)]
    pub by_hand: Option<Until>,
}

/// Until when the Person keeps the machine awake by hand.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Until {
    /// Until they turn it off.
    TurnedOff,
    /// Until this time, in Unix milliseconds; past it, it holds nothing.
    At(i64),
}

impl Until {
    /// What `text`, `awake-until` in `machine.toml`, says; none where it is
    /// empty. The error says what it takes.
    pub(crate) fn read(text: &str) -> Result<Option<Until>, String> {
        match text {
            "" => Ok(None),
            "turned-off" => Ok(Some(Until::TurnedOff)),
            at => chrono::DateTime::parse_from_rfc3339(at)
                .map(|at| Some(Until::At(at.timestamp_millis())))
                .map_err(|_| {
                    "awake-until is \"turned-off\", or a time, as 2026-12-17T18:00:00Z".to_owned()
                }),
        }
    }

    /// How long it holds yet at `now`, in Unix milliseconds: none once its
    /// time is past.
    fn left(self, now: i64) -> Option<Duration> {
        match self {
            Until::TurnedOff => Some(Duration::MAX),
            Until::At(end) => u64::try_from(end.saturating_sub(now))
                .ok()
                .filter(|left| *left > 0)
                .map(Duration::from_millis),
        }
    }
}

/// Why the machine is held awake.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "kebab-case")]
#[ts(export, export_to = "machines/", rename = "AwakeWhy")]
pub enum Why {
    /// A Turn runs here, or one ended less than [`TAIL`] ago.
    Working,
    /// The Person keeps it awake by hand, until a time or until they turn
    /// it off.
    ByHand,
    /// It is on power, and the Person said to stay awake then.
    PluggedIn,
}

impl Why {
    /// What the hold says, after "Banda".
    pub fn words(self) -> &'static str {
        match self {
            Why::Working => "Agents work",
            Why::ByHand => "Kept awake by hand",
            Why::PluggedIn => "Plugged in",
        }
    }
}

/// Why the machine is held awake now, if it is: while Agents work, as
/// `awake` allows, `working` Turns running or the last one ended less than
/// `tail` ago (`since_ended`); else while the Person keeps it awake by
/// hand, at `now`, in Unix milliseconds; else while plugged in, as it
/// allows, and `on_power`. Agents at work say why first. The engine's tail
/// is [`TAIL`].
pub fn why(
    awake: Awake,
    working: usize,
    since_ended: Option<Duration>,
    tail: Duration,
    on_power: bool,
    now: i64,
) -> Option<Why> {
    let in_tail = since_ended.is_some_and(|since| since < tail);
    if awake.while_working && (working > 0 || in_tail) {
        Some(Why::Working)
    } else if awake.by_hand.and_then(|until| until.left(now)).is_some() {
        Some(Why::ByHand)
    } else if awake.plugged_in && on_power {
        Some(Why::PluggedIn)
    } else {
        None
    }
}

/// What holds a machine awake, and reads its power source: the system's
/// own, or a test's.
#[async_trait::async_trait]
pub(crate) trait System: Send + 'static {
    /// Whether it holds the machine at all: where it holds nothing, as on
    /// Windows yet, no hold is taken and no why is said.
    const HOLDS: bool = true;

    /// The hold: while it is kept, the machine does not idle-sleep; dropped,
    /// it lets go.
    type Held: Send;

    /// Takes a hold named "Banda" that says `why`. What the system refuses
    /// is said in the log, once, and the hold is what it granted. What it
    /// did not answer for leaves the hold short: a refusal stands, but a
    /// system that did not answer may later.
    async fn take(&mut self, why: Why) -> Taken<Self::Held>;

    /// Whether the machine is on power now: one with no battery always is.
    async fn on_power(&mut self) -> bool;
}

/// A hold as the system granted it.
pub(crate) struct Taken<H> {
    held: H,
    /// Whether the system did not answer for some of it, so it is taken
    /// again in a while.
    short: bool,
}

/// The hold [`keep`] keeps: let go as it drops, as the engine stops.
pub struct Keeping {
    following: tokio::task::JoinHandle<()>,
    why: watch::Receiver<Option<Why>>,
}

impl Keeping {
    /// Why the machine is held awake now, kept current; none while it may
    /// idle-sleep, where nothing holds it, and once the hold went.
    pub fn why(&self) -> watch::Receiver<Option<Why>> {
        self.why.clone()
    }
}

impl Drop for Keeping {
    fn drop(&mut self) {
        self.following.abort();
    }
}

/// Holds this machine awake as [`why`] says, from now until the returned
/// [`Keeping`] drops: `working` counts the running Turns, and `awake` is
/// what `machine.toml` says.
pub fn keep(working: watch::Receiver<usize>, awake: watch::Receiver<Awake>) -> Keeping {
    let times = Times {
        tail: TAIL,
        power_every: POWER_EVERY,
        again_after: AGAIN_AFTER,
        clock_every: CLOCK_EVERY,
    };
    let (told, why) = watch::channel(None);
    let following = tokio::spawn(follow(this_system(), working, awake, times, told));
    Keeping { following, why }
}

#[cfg(target_os = "linux")]
fn this_system() -> impl System {
    linux::Logind::default()
}

#[cfg(target_os = "macos")]
fn this_system() -> impl System {
    macos::Assertions::default()
}

#[cfg(not(any(target_os = "linux", target_os = "macos")))]
fn this_system() -> impl System {
    Nothing
}

/// Windows holds `ES_SYSTEM_REQUIRED` with ADR 0090; until then, and on
/// any other system, nothing holds the machine.
#[cfg(not(any(target_os = "linux", target_os = "macos")))]
struct Nothing;

#[cfg(not(any(target_os = "linux", target_os = "macos")))]
#[async_trait::async_trait]
impl System for Nothing {
    const HOLDS: bool = false;

    type Held = ();

    async fn take(&mut self, _: Why) -> Taken<()> {
        Taken {
            held: (),
            short: false,
        }
    }

    async fn on_power(&mut self) -> bool {
        true
    }
}

/// How long the tail is, how often the power source is read, how soon a
/// short hold is taken again, and how often the clock is read while a time
/// ends a hold: the tests' are short.
#[derive(Clone, Copy, Debug)]
struct Times {
    tail: Duration,
    power_every: Duration,
    again_after: Duration,
    clock_every: Duration,
}

/// Follows the count of running Turns, `awake` and, while `awake` says it
/// matters, the power source, and holds the machine through `system` as
/// the rule says, and tells `told` why; where it holds nothing, nothing.
/// One hold at a time: one for another reason, or one taken again as the
/// last was short, is taken before the last is let go, so the machine is
/// never let go between. It ends, letting go, as either watch's sender
/// goes.
async fn follow<S: System>(
    mut system: S,
    mut working: watch::Receiver<usize>,
    mut awake: watch::Receiver<Awake>,
    times: Times,
    told: watch::Sender<Option<Why>>,
) {
    let mut held = None;
    let mut ended = None;
    // What the power source said last, and when.
    let mut power: Option<(bool, Instant)> = None;
    // Whether the count changed since it was read last: a change to
    // nothing is a Turn that ended, even one that started and ended in
    // between. Waking on it marks it seen, hence the flag.
    let mut moved = false;
    loop {
        moved |= working.has_changed().unwrap_or(false);
        let count = *working.borrow_and_update();
        let said = *awake.borrow_and_update();
        if count == 0 && moved {
            ended = Some(Instant::now());
        }
        moved = false;
        if !said.plugged_in {
            power = None;
        } else if power.is_none_or(|(_, read)| read.elapsed() >= times.power_every) {
            power = Some((system.on_power().await, Instant::now()));
        }
        let now = Instant::now();
        let on_power = power.is_some_and(|(on, _)| on);
        let since_ended = ended.map(|ended| now.saturating_duration_since(ended));
        let clock = banda_kernel::now_ms();
        let wanted =
            why(said, count, since_ended, times.tail, on_power, clock).filter(|_| S::HOLDS);
        // Why the rule holds it, said before the system is asked: what it
        // grants is not waited for, a refusal is the log's to say, once,
        // and a short hold is taken again.
        told.send_if_modified(|told| std::mem::replace(told, wanted) != wanted);
        held = settle(&mut system, held, wanted, times.again_after).await;
        // What to look again at, besides a change.
        let tail_ends = (ended.map(|ended| ended + times.tail))
            .filter(|end| said.while_working && count == 0 && *end > now);
        let read_again = power.map(|(_, read)| read + times.power_every);
        let hand_ends = (said.by_hand.filter(|until| *until != Until::TurnedOff))
            .and_then(|until| until.left(clock))
            .map(|left| now + left.min(times.clock_every));
        let take_again = held.as_ref().and_then(|kept| kept.again);
        tokio::select! {
            changed = working.changed() => match changed {
                Ok(()) => moved = true,
                Err(_) => break,
            },
            changed = awake.changed() => if changed.is_err() { break },
            () = until(tail_ends) => {}
            () = until(read_again) => {}
            () = until(hand_ends) => {}
            () = until(take_again) => {}
        }
    }
    drop(held);
    told.send_replace(None);
}

/// A hold kept, and why: when it was short, it is taken again `again`.
struct Kept<H> {
    why: Why,
    #[expect(dead_code, reason = "only dropped")]
    held: H,
    again: Option<Instant>,
}

/// Keeps `held` when it is for `wanted`, unless it was short and its time
/// to be taken again came; else takes a hold for `wanted`, short ones
/// again `again_after` from now, then lets `held` go, or only lets it go
/// when nothing is wanted.
async fn settle<S: System>(
    system: &mut S,
    held: Option<Kept<S::Held>>,
    wanted: Option<Why>,
    again_after: Duration,
) -> Option<Kept<S::Held>> {
    match (held, wanted) {
        (Some(kept), Some(wanted))
            if kept.why == wanted && kept.again.is_none_or(|again| Instant::now() < again) =>
        {
            Some(kept)
        }
        (before, Some(wanted)) => {
            let taken = system.take(wanted).await;
            if before.as_ref().is_none_or(|kept| kept.why != wanted) {
                tracing::info!(why = wanted.words(), "the machine is kept awake");
            }
            drop(before);
            Some(Kept {
                why: wanted,
                held: taken.held,
                again: taken.short.then(|| Instant::now() + again_after),
            })
        }
        (Some(_), None) => {
            tracing::info!("the machine may sleep again");
            None
        }
        (None, None) => None,
    }
}

/// Returns at `at`; never with none.
async fn until(at: Option<Instant>) {
    match at {
        Some(at) => tokio::time::sleep_until(at).await,
        None => std::future::pending().await,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{Arc, Mutex};

    const WORKING: Awake = Awake {
        while_working: true,
        plugged_in: false,
        by_hand: None,
    };

    /// A time, in Unix milliseconds.
    const NOW: i64 = 1_797_000_000_000;

    fn minutes(minutes: u64) -> Option<Duration> {
        Some(Duration::from_secs(minutes * 60))
    }

    #[test]
    fn it_holds_while_agents_work_and_for_the_tail_after() {
        let rule = |working, since_ended| why(WORKING, working, since_ended, TAIL, true, NOW);
        assert_eq!(TAIL, minutes(10).unwrap());
        assert_eq!(rule(0, None), None, "no Turn yet");
        assert_eq!(rule(1, None), Some(Why::Working));
        assert_eq!(rule(3, minutes(60)), Some(Why::Working));
        assert_eq!(rule(0, minutes(9)), Some(Why::Working));
        assert_eq!(rule(0, minutes(10)), None, "the tail ran out");
        let off = Awake {
            while_working: false,
            plugged_in: false,
            by_hand: None,
        };
        assert_eq!(
            why(off, 2, minutes(1), TAIL, true, NOW),
            None,
            "the Person said not"
        );
    }

    #[test]
    fn plugged_in_it_holds_on_power_only_and_agents_at_work_say_why_first() {
        let plugged = Awake {
            while_working: true,
            plugged_in: true,
            by_hand: None,
        };
        let rule = |awake, working, on_power| why(awake, working, None, TAIL, on_power, NOW);
        assert_eq!(rule(plugged, 0, true), Some(Why::PluggedIn));
        assert_eq!(rule(plugged, 0, false), None, "on battery");
        assert_eq!(rule(plugged, 1, true), Some(Why::Working));
        assert_eq!(rule(plugged, 1, false), Some(Why::Working));
        assert_eq!(
            why(plugged, 0, minutes(20), TAIL, true, NOW),
            Some(Why::PluggedIn),
            "after the tail"
        );
        let only_plugged = Awake {
            while_working: false,
            plugged_in: true,
            by_hand: None,
        };
        assert_eq!(rule(only_plugged, 2, true), Some(Why::PluggedIn));
        assert_eq!(rule(only_plugged, 2, false), None);
        assert_eq!(Why::Working.words(), "Agents work");
        assert_eq!(Why::PluggedIn.words(), "Plugged in");
    }

    #[test]
    fn by_hand_it_holds_until_its_time_or_until_turned_off_after_agents_at_work() {
        let rule = |by_hand, working, plugged_in| {
            let awake = Awake {
                while_working: true,
                plugged_in,
                by_hand,
            };
            why(awake, working, None, TAIL, true, NOW)
        };
        assert_eq!(rule(None, 0, false), None);
        assert_eq!(rule(Some(Until::TurnedOff), 0, false), Some(Why::ByHand));
        assert_eq!(rule(Some(Until::At(NOW + 1)), 0, false), Some(Why::ByHand));
        assert_eq!(rule(Some(Until::At(NOW)), 0, false), None, "its time came");
        assert_eq!(rule(Some(Until::At(0)), 0, true), Some(Why::PluggedIn));
        assert_eq!(rule(Some(Until::TurnedOff), 0, true), Some(Why::ByHand));
        assert_eq!(rule(Some(Until::TurnedOff), 1, true), Some(Why::Working));
        assert_eq!(Why::ByHand.words(), "Kept awake by hand");
    }

    #[test]
    fn until_when_is_turned_off_or_a_time_with_its_offset() {
        assert_eq!(Until::read(""), Ok(None));
        assert_eq!(Until::read("turned-off"), Ok(Some(Until::TurnedOff)));
        let at = Ok(Some(Until::At(1_797_530_400_000)));
        assert_eq!(Until::read("2026-12-17T18:00:00Z"), at);
        assert_eq!(Until::read("2026-12-17T10:00:00.000-08:00"), at);
        for wrong in ["18:00", "2026-12-17", "2026-12-17T18:00:00", "forever"] {
            assert!(Until::read(wrong).is_err(), "{wrong}");
        }
    }

    #[test]
    fn a_turn_that_ends_as_another_starts_keeps_the_same_reason() {
        let just = Some(Duration::ZERO);
        // One ends: the count is nothing, and the tail begins at once.
        assert_eq!(why(WORKING, 0, just, TAIL, false, NOW), Some(Why::Working));
        // The next starts: the same reason, so the same hold.
        assert_eq!(why(WORKING, 1, just, TAIL, false, NOW), Some(Why::Working));
    }

    /// What a test's system was asked: each hold taken, and each let go.
    #[derive(Clone, Default)]
    struct Asked(Arc<Mutex<Vec<String>>>);

    impl Asked {
        fn said(&self) -> Vec<String> {
            self.0.lock().unwrap().clone()
        }

        fn add(&self, said: String) {
            self.0.lock().unwrap().push(said);
        }
    }

    struct Hold(Why, Asked);

    impl Drop for Hold {
        fn drop(&mut self) {
            self.1.add(format!("let go: {}", self.0.words()));
        }
    }

    /// A system whose power source is `power`, and whose next `short`
    /// holds come short, as from a bus that did not answer.
    struct Fake {
        asked: Asked,
        power: watch::Receiver<bool>,
        short: Arc<AtomicUsize>,
    }

    #[async_trait::async_trait]
    impl System for Fake {
        type Held = Hold;

        async fn take(&mut self, why: Why) -> Taken<Hold> {
            self.asked.add(format!("take: {}", why.words()));
            let short = self
                .short
                .try_update(Ordering::Relaxed, Ordering::Relaxed, |n| n.checked_sub(1))
                .is_ok();
            Taken {
                held: Hold(why, self.asked.clone()),
                short,
            }
        }

        async fn on_power(&mut self) -> bool {
            *self.power.borrow()
        }
    }

    /// The same system, holding nothing, as Windows yet.
    struct Unheld(Fake);

    #[async_trait::async_trait]
    impl System for Unheld {
        const HOLDS: bool = false;

        type Held = Hold;

        async fn take(&mut self, why: Why) -> Taken<Hold> {
            self.0.take(why).await
        }

        async fn on_power(&mut self) -> bool {
            self.0.on_power().await
        }
    }

    struct Test {
        working: banda_kernel::Working,
        awake: watch::Sender<Awake>,
        power: watch::Sender<bool>,
        short: Arc<AtomicUsize>,
        asked: Asked,
        keeping: tokio::task::JoinHandle<()>,
        why: watch::Receiver<Option<Why>>,
    }

    impl Test {
        fn new(awake: Awake, times: Times) -> Test {
            Test::with(awake, times, true)
        }

        /// On a system that holds nothing.
        fn unheld(awake: Awake, times: Times) -> Test {
            Test::with(awake, times, false)
        }

        fn with(awake: Awake, times: Times, holds: bool) -> Test {
            let working = banda_kernel::Working::new();
            let (awake, awake_now) = watch::channel(awake);
            let (power, power_now) = watch::channel(true);
            let asked = Asked::default();
            let short = Arc::default();
            let system = Fake {
                asked: asked.clone(),
                power: power_now,
                short: Arc::clone(&short),
            };
            let (told, why) = watch::channel(None);
            let count = working.count();
            let keeping = if holds {
                tokio::spawn(follow(system, count, awake_now, times, told))
            } else {
                tokio::spawn(follow(Unheld(system), count, awake_now, times, told))
            };
            Test {
                working,
                awake,
                power,
                short,
                asked,
                keeping,
                why,
            }
        }

        /// Waits up to five seconds for the follower to say it is held
        /// awake for `why`.
        async fn until_why(&mut self, why: Option<Why>) {
            let said = tokio::time::timeout(
                Duration::from_secs(5),
                self.why.wait_for(|said| *said == why),
            );
            assert!(said.await.is_ok_and(|said| said.is_ok()), "{why:?}");
        }

        /// Waits up to five seconds for the system to have been asked
        /// `said`.
        async fn until(&self, said: &[&str]) {
            for _ in 0..500 {
                if self.asked.said() == said {
                    return;
                }
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
            assert_eq!(self.asked.said(), said);
        }
    }

    const SHORT: Times = Times {
        tail: Duration::from_millis(300),
        power_every: Duration::from_millis(50),
        again_after: Duration::from_millis(50),
        clock_every: Duration::from_millis(50),
    };

    #[tokio::test]
    async fn by_hand_it_is_held_until_its_time_and_let_go_then() {
        let mut test = Test::new(WORKING, SHORT);
        let by_hand = |until| move |awake: &mut Awake| awake.by_hand = until;
        let soon = banda_kernel::now_ms() + 1_500;
        test.awake.send_modify(by_hand(Some(Until::At(soon))));
        test.until_why(Some(Why::ByHand)).await;
        test.until_why(None).await;
        assert!(banda_kernel::now_ms() >= soon, "not before its time");
        test.until(&["take: Kept awake by hand", "let go: Kept awake by hand"])
            .await;
        // Until turned off, it is held till then.
        test.awake.send_modify(by_hand(Some(Until::TurnedOff)));
        test.until_why(Some(Why::ByHand)).await;
        test.awake.send_modify(by_hand(None));
        test.until_why(None).await;
    }

    #[tokio::test]
    async fn one_hold_while_turns_run_back_to_back_let_go_after_the_tail() {
        let test = Test::new(WORKING, SHORT);
        let first = test.working.hold();
        test.until(&["take: Agents work"]).await;
        // One ends as another starts, and one more ends after it: still
        // the one hold.
        let second = test.working.hold();
        drop(first);
        tokio::time::sleep(Duration::from_millis(20)).await;
        let third = test.working.hold();
        drop(second);
        drop(third);
        tokio::time::sleep(Duration::from_millis(100)).await;
        assert_eq!(test.asked.said(), ["take: Agents work"], "within the tail");
        test.until(&["take: Agents work", "let go: Agents work"])
            .await;
    }

    #[tokio::test]
    async fn a_turn_that_started_and_ended_between_two_reads_starts_the_tail() {
        let test = Test::new(WORKING, SHORT);
        // Before the follower first reads the count.
        drop(test.working.hold());
        test.until(&["take: Agents work"]).await;
        test.until(&["take: Agents work", "let go: Agents work"])
            .await;
    }

    #[tokio::test]
    async fn a_short_hold_is_taken_again_while_the_reason_stays_and_a_whole_one_is_kept() {
        let test = Test::new(WORKING, SHORT);
        // The system does not answer for the first two in full.
        test.short.store(2, Ordering::Relaxed);
        let turn = test.working.hold();
        let again = [
            "take: Agents work",
            "take: Agents work",
            "let go: Agents work",
            "take: Agents work",
            "let go: Agents work",
        ];
        test.until(&again).await;
        tokio::time::sleep(Duration::from_millis(150)).await;
        assert_eq!(test.asked.said(), again, "the whole one is kept");
        drop(turn);
        let mut after = again.to_vec();
        after.push("let go: Agents work");
        test.until(&after).await;
    }

    #[tokio::test]
    async fn plugged_in_it_holds_on_power_and_a_turn_takes_its_own_before_that_goes() {
        let plugged = Awake {
            while_working: true,
            plugged_in: true,
            by_hand: None,
        };
        let test = Test::new(plugged, SHORT);
        test.until(&["take: Plugged in"]).await;
        let turn = test.working.hold();
        test.until(&[
            "take: Plugged in",
            "take: Agents work",
            "let go: Plugged in",
        ])
        .await;
        drop(turn);
        // After the tail, on power still: plugged in again.
        test.until(&[
            "take: Plugged in",
            "take: Agents work",
            "let go: Plugged in",
            "take: Plugged in",
            "let go: Agents work",
        ])
        .await;
        // On battery, read at its next turn.
        test.power.send(false).unwrap();
        test.until(&[
            "take: Plugged in",
            "take: Agents work",
            "let go: Plugged in",
            "take: Plugged in",
            "let go: Agents work",
            "let go: Plugged in",
        ])
        .await;
    }

    #[tokio::test]
    async fn the_setting_turned_off_lets_go_and_the_hold_goes_as_its_count_does() {
        let test = Test::new(WORKING, SHORT);
        let turn = test.working.hold();
        test.until(&["take: Agents work"]).await;
        test.awake.send_modify(|awake| awake.while_working = false);
        test.until(&["take: Agents work", "let go: Agents work"])
            .await;
        test.awake.send_modify(|awake| awake.while_working = true);
        test.until(&[
            "take: Agents work",
            "let go: Agents work",
            "take: Agents work",
        ])
        .await;

        // The engine stops: its count goes, and the hold with it.
        let Test {
            working,
            asked,
            keeping,
            ..
        } = test;
        drop(turn);
        drop(working);
        keeping.await.unwrap();
        assert_eq!(asked.said().last().unwrap(), "let go: Agents work");
    }

    #[tokio::test]
    async fn why_the_machine_is_held_is_said_as_the_rule_says_whatever_the_system_granted() {
        let plugged = Awake {
            while_working: true,
            plugged_in: true,
            by_hand: None,
        };
        let mut test = Test::new(plugged, SHORT);
        test.until_why(Some(Why::PluggedIn)).await;
        // The system does not answer for it in full: the rule still holds.
        test.short.store(1, Ordering::Relaxed);
        let turn = test.working.hold();
        test.until_why(Some(Why::Working)).await;
        drop(turn);
        test.until_why(Some(Why::PluggedIn)).await;
        test.power.send(false).unwrap();
        test.until_why(None).await;
        test.power.send(true).unwrap();
        test.until_why(Some(Why::PluggedIn)).await;

        // The engine stops: none, as the hold went.
        let Test {
            working,
            keeping,
            mut why,
            ..
        } = test;
        drop(working);
        keeping.await.unwrap();
        assert_eq!(*why.borrow_and_update(), None);
        assert!(why.changed().await.is_err(), "nothing more is said");
    }

    #[tokio::test]
    async fn a_system_that_holds_nothing_takes_nothing_and_says_no_why() {
        let plugged = Awake {
            while_working: true,
            plugged_in: true,
            by_hand: None,
        };
        let test = Test::unheld(plugged, SHORT);
        let turn = test.working.hold();
        tokio::time::sleep(Duration::from_millis(150)).await;
        drop(turn);
        tokio::time::sleep(Duration::from_millis(100)).await;
        assert!(test.asked.said().is_empty(), "{:?}", test.asked.said());
        assert_eq!(*test.why.borrow(), None);
        assert!(!test.why.has_changed().unwrap(), "nothing was said");
    }
}
