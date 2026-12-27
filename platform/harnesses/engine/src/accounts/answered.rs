//! What an Account's Harness last answered of its sign-in, where its
//! folder says nothing of it (#4884): signed in or not, and when. Where a
//! new Task starts is read with no program run, so it goes by this, and
//! only while it is fresh: an old answer is no answer. In memory alone.

use crate::Harness;
use crate::kinds::Kind;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::time::Instant;

/// How long an answer holds: a sign-out by hand, in a terminal, tells
/// Banda nothing.
const FRESH: Duration = Duration::from_secs(15 * 60);

/// When one that is signed in is asked again, before its answer is old, so
/// where a new Task starts does not go back and forth.
const AGAIN: Duration = Duration::from_secs(10 * 60);

/// And one that is not, or did not say: a sign-in by hand tells nothing
/// either.
const SOON: Duration = Duration::from_secs(2 * 60);

/// How long a refusal of its use holds against its word that it is signed
/// in: the next read of its limits finds it again before, as a rule.
const REFUSED: Duration = Duration::from_secs(60 * 60);

/// Whether only the Harness itself says that `harness` is signed in, and
/// what it says was seen to be so: Antigravity by `agy login --status`.
/// Grok's word at its start was not seen on a real sign-in (#2546).
pub(super) fn only_asked(harness: &Harness) -> bool {
    Kind::of(harness) == Some(Kind::Antigravity)
}

/// Shared by who asks: the Accounts, and the limits' reads, which ask who
/// is signed in too.
#[derive(Clone, Default)]
pub(crate) struct Answered(Arc<Mutex<Kept>>);

#[derive(Default)]
struct Kept {
    last: HashMap<String, Last>,
    /// Checks can finish out of order, even within a single clock tick.
    serial: u64,
    /// Checks begun through this number belong to the previous sign-in.
    forgotten: u64,
}

struct Last {
    of: Harness,
    /// The latest probe, the latest definite answer and the latest
    /// usage result. A failed probe only identifies the program.
    probe: u64,
    check: u64,
    usage: u64,
    /// Whether it is signed in, and when it said so; none yet said.
    said: Option<(bool, Instant)>,
    /// Its use was refused for want of a sign-in, as of one that ended:
    /// this weighs more than its word that it is signed in.
    refused: bool,
    /// When it is asked again.
    again: Instant,
}

/// An answer that is asked for.
#[derive(Clone, Copy)]
pub(crate) struct Asking(u64);

impl Answered {
    /// Before the Harness is asked.
    pub(crate) fn asking(&self) -> Asking {
        let mut kept = self.0.lock().unwrap();
        kept.serial += 1;
        Asking(kept.serial)
    }

    /// Keeps what `harness` said, but where one was forgotten meanwhile;
    /// none where it did not start or did not say, and what it said before
    /// holds till it is old. Whether [`Answered::of`] is another now.
    pub(crate) fn keep(&self, asked: Asking, harness: &Harness, signed_in: Option<bool>) -> bool {
        let mut kept = self.0.lock().unwrap();
        let last = kept.last(harness);
        if kept.superseded(asked, harness, false) || last.is_some_and(Last::refuses) {
            return false;
        }
        let (was, now) = (kept.of(harness), Instant::now());
        // On a change of program, no answer from before the change
        // belongs here, even if the entry changes back.
        let prior = kept.last.get(&harness.id).map_or(0, |one| one.probe);
        let last = Last {
            of: harness.clone(),
            probe: last.map_or(asked.0, |one| one.probe.max(asked.0)),
            check: if signed_in.is_some() {
                asked.0
            } else {
                last.map_or(prior, |one| one.check)
            },
            usage: last.map_or(prior, |one| one.usage),
            said: signed_in.map(|is| (is, now)).or_else(|| last?.said),
            refused: false,
            again: now + if signed_in == Some(true) { AGAIN } else { SOON },
        };
        kept.last.insert(harness.id.clone(), last);
        kept.of(harness) != was
    }

    /// Keeps that `harness` was used, or `refused` for want of a sign-in:
    /// a refusal holds till it is used or signed in to, or is old.
    pub(crate) fn used(&self, asked: Asking, harness: &Harness, refused: bool) {
        let mut kept = self.0.lock().unwrap();
        // A usage refusal outranks a login report, even one asked for
        // later. Only newer usage of this same entry can disprove it.
        if kept.superseded(asked, harness, refused) {
            return;
        }
        let now = Instant::now();
        let last = kept.last(harness);
        let last = Last {
            of: harness.clone(),
            probe: last.map_or(asked.0, |one| one.probe.max(asked.0)),
            check: last.map_or(asked.0, |one| one.check.max(asked.0)),
            usage: asked.0,
            said: Some((!refused, now)),
            refused,
            again: now + if refused { REFUSED } else { AGAIN },
        };
        kept.last.insert(harness.id.clone(), last);
    }

    /// `harness` was signed in or out: what was said before says nothing
    /// now, of another entry of it neither, as they share the machine's one
    /// sign-in. Another Harness's takes nothing from it.
    pub(super) fn forget(&self, harness: &Harness) {
        if only_asked(harness) {
            let mut kept = self.0.lock().unwrap();
            kept.last.clear();
            kept.forgotten = kept.serial;
        }
    }

    /// Whether `harness` said that it is signed in, of late.
    pub(super) fn of(&self, harness: &Harness) -> Option<bool> {
        self.0.lock().unwrap().of(harness)
    }

    /// Whether `harness` is to be asked anew.
    pub(super) fn due(&self, harness: &Harness) -> bool {
        let kept = self.0.lock().unwrap();
        (kept.last(harness)).is_none_or(|last| Instant::now() >= last.again)
    }
}

impl Last {
    fn refuses(&self) -> bool {
        self.refused && Instant::now() < self.again
    }
}

impl Kept {
    fn superseded(&self, asked: Asking, harness: &Harness, refusal: bool) -> bool {
        if asked.0 <= self.forgotten {
            return true;
        }
        let Some(last) = self.last(harness) else {
            // Even a failed probe of another program supersedes this one.
            return self
                .last
                .get(&harness.id)
                .is_some_and(|one| one.probe > asked.0);
        };
        let latest = if refusal { last.usage } else { last.check };
        latest > asked.0
    }

    /// `harness`'s last: one that runs another thing since, or elsewhere,
    /// has none; one renamed has.
    fn last(&self, harness: &Harness) -> Option<&Last> {
        let runs = |one: &Last| {
            let of = &one.of;
            (&of.command, &of.args, &of.env, &of.cli)
                == (&harness.command, &harness.args, &harness.env, &harness.cli)
        };
        self.last.get(&harness.id).filter(|one| runs(one))
    }

    fn of(&self, harness: &Harness) -> Option<bool> {
        let (is, at) = self.last(harness)?.said?;
        (at.elapsed() < FRESH).then_some(is)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test(start_paused = true)]
    async fn a_failed_check_allows_an_earlier_answer_only_for_the_same_program() {
        let agy = crate::Harnesses::known().find("antigravity").unwrap();
        let answered = Answered::default();
        let mut other = agy.clone();
        other.command = "another".into();
        let old_program = answered.asking();
        let first = answered.asking();
        assert!(!answered.keep(answered.asking(), &agy, None));
        assert!(!answered.keep(old_program, &other, Some(true)));
        assert!(!answered.due(&agy));
        assert!(answered.keep(first, &agy, Some(true)));

        let late = answered.asking();
        let later = answered.asking();
        assert!(answered.keep(answered.asking(), &agy, Some(false)));
        assert!(!answered.keep(answered.asking(), &other, None));
        assert!(!answered.keep(late, &agy, Some(true)));
        assert_eq!(answered.of(&agy), None);
        assert!(!answered.due(&other));
        assert!(!answered.keep(answered.asking(), &agy, None));
        assert!(!answered.keep(later, &agy, Some(true)));
        assert_eq!(answered.of(&agy), None);
    }

    #[tokio::test(start_paused = true)]
    async fn a_usage_refusal_outweighs_a_newer_login_report_but_not_newer_usage() {
        let agy = crate::Harnesses::known().find("antigravity").unwrap();
        let answered = Answered::default();
        let refused = answered.asking();
        let other_check = answered.asking();
        let mut other = agy.clone();
        other.command = "another".into();
        assert!(answered.keep(answered.asking(), &agy, Some(true)));
        answered.used(refused, &agy, true);
        assert!(!answered.keep(other_check, &other, Some(true)));
        assert_eq!(answered.of(&agy), Some(false));

        let old = answered.asking();
        answered.used(answered.asking(), &agy, false);
        answered.keep(answered.asking(), &agy, Some(true));
        answered.used(old, &agy, true);
        assert_eq!(answered.of(&agy), Some(true));

        let removed = answered.asking();
        answered.forget(&agy);
        assert!(answered.keep(answered.asking(), &agy, Some(true)));
        answered.used(removed, &agy, true);
        assert_eq!(answered.of(&agy), Some(true));
    }

    #[tokio::test(start_paused = true)]
    async fn a_late_answer_cannot_restore_a_signed_out_fallback() {
        let agy = crate::Harnesses::known().find("antigravity").unwrap();
        let answered = Answered::default();
        let status = answered.asking();
        let usage = answered.asking();
        assert!(answered.keep(answered.asking(), &agy, Some(false)));
        answered.used(usage, &agy, false);
        assert_eq!(answered.of(&agy), Some(false));
        assert!(!answered.keep(status, &agy, Some(true)));
        assert_eq!(answered.of(&agy), Some(false));

        let old = answered.asking();
        answered.used(answered.asking(), &agy, false);
        assert!(!answered.keep(old, &agy, Some(false)));
        assert_eq!(answered.of(&agy), Some(true));
    }

    #[tokio::test(start_paused = true)]
    async fn an_answer_holds_while_it_is_fresh_and_of_the_sign_in_there_is() {
        let known = crate::Harnesses::known();
        let agy = known.find("antigravity").unwrap();
        assert!(only_asked(&agy) && !only_asked(&known.find("grok").unwrap()));
        let answered = Answered::default();
        let keep = |said| answered.keep(answered.asking(), &agy, said);
        assert!(answered.of(&agy).is_none() && answered.due(&agy));

        assert!(keep(Some(true)) && !keep(Some(true)));
        assert!(answered.of(&agy) == Some(true) && !answered.due(&agy));
        // Asked again while the last still holds; one that fails then takes
        // nothing from it, is soon tried again, and it is old in the end.
        tokio::time::advance(AGAIN).await;
        assert!(answered.of(&agy) == Some(true) && answered.due(&agy));
        assert!(!keep(None));
        assert!(answered.of(&agy) == Some(true) && !answered.due(&agy));
        tokio::time::advance(SOON).await;
        assert!(answered.of(&agy) == Some(true) && answered.due(&agy));
        tokio::time::advance(FRESH - AGAIN - SOON).await;
        assert_eq!(answered.of(&agy), None);

        // Renamed it is the same; with another program it is not.
        assert!(keep(Some(true)));
        let mut other = agy.clone();
        (other.name, other.named_at) = ("Work".into(), Some(1));
        assert!(answered.of(&other) == Some(true) && !answered.due(&other));
        other.command = "another".into();
        assert!(answered.of(&other).is_none() && answered.due(&other));

        // Signed out, it is soon asked again.
        assert!(keep(Some(false)) && !answered.due(&agy));
        tokio::time::advance(SOON).await;
        assert!(answered.of(&agy) == Some(false) && answered.due(&agy));

        // Refused, its word is not taken till it is used again, or for long.
        answered.used(answered.asking(), &agy, true);
        tokio::time::advance(FRESH).await;
        assert!(!answered.due(&agy) && !keep(Some(true)));
        assert_ne!(answered.of(&agy), Some(true));
        answered.used(answered.asking(), &agy, false);
        assert_eq!(answered.of(&agy), Some(true));
        answered.used(answered.asking(), &agy, true);
        tokio::time::advance(REFUSED).await;
        assert!(answered.due(&agy) && keep(Some(true)));
        assert!(keep(Some(false)));

        // A sign-in of it while it was asked, and one of another Harness.
        let before = answered.asking();
        answered.forget(&known.find("codex").unwrap());
        assert!(answered.keep(before, &agy, Some(true)));
        answered.forget(&agy);
        assert!(!answered.keep(before, &agy, Some(true)));
        assert!(answered.of(&agy).is_none() && answered.due(&agy));
    }
}
