//! What changed of a pull request between two reads, as facts others hear
//! (ADR 0159, decision 3): its checks failed or all passed on its head, a
//! new conflict, a comment or a review of someone else than the Person's
//! account, merged, closed, and no check 15 minutes after a new head
//! where the one before had some. Each is said once: the read it came in
//! is kept in the same transaction as its fact. A pull request's first
//! read is its baseline, and says nothing: what was red before it was
//! watched wakes no one. A new head starts its checks again.

use crate::model::{Checks, How, PullRef, Snapshot, Spoke, State};
use serde::Serialize;

/// How far this machine's clock may be ahead of GitHub's, in ms.
const SKEW: i64 = 60_000;

/// How long after a new head its checks are missed, in ms.
const DUE: i64 = 15 * 60_000;

/// One change, by the kind of its fact.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum News {
    /// Checks of its head failed that had not, by their names.
    Failed(Vec<String>),
    /// Every check of its head settled, and none failed.
    Passed,
    /// No check came for its head in the time the head before had some.
    Missing,
    /// It conflicts with its base now.
    Conflict,
    /// Someone else than the Person's account commented on it or
    /// reviewed it: the last of what is new.
    Spoke(Spoke),
    Merged,
    Closed,
}

impl News {
    /// The kind of its fact: `pulls.<kind>@1`.
    pub fn kind(&self) -> &'static str {
        match self {
            News::Failed(_) => "checks.failed",
            News::Passed => "checks.passed",
            News::Missing => "checks.missing",
            News::Conflict => "conflict.found",
            News::Spoke(spoke) if spoke.how == How::Commented => "comment.added",
            News::Spoke(_) => "review.added",
            News::Merged => "pull.merged",
            News::Closed => "pull.closed",
        }
    }

    /// What it says, in a line: "Update on #2245: 1 check failed on
    /// 4fb04e1: check (window)."
    pub fn says(&self, pull: &PullRef, read: &Snapshot) -> String {
        let at = format!("#{}", pull.number);
        let on = match read.commit.get(..7) {
            Some(short) => format!(" on {short}"),
            None => String::new(),
        };
        match self {
            News::Failed(names) => {
                let checks = match names.len() {
                    1 => "1 check".to_owned(),
                    n => format!("{n} checks"),
                };
                format!("Update on {at}: {checks} failed{on}: {}.", names.join(", "))
            }
            News::Passed => format!("Update on {at}: every check passed{on}."),
            News::Missing => format!("Update on {at}: no check started{on} in 15 minutes."),
            News::Conflict => format!("Update on {at}: it conflicts with {} now.", read.base),
            News::Spoke(Spoke { by, how, .. }) => {
                let did = match how {
                    How::Commented => "commented",
                    How::Reviewed => "reviewed it",
                    How::Approved => "approved it",
                    How::ChangesRequested => "asked for changes",
                };
                format!("Update on {at}: {by} {did}.")
            }
            News::Merged => format!("Update on {at}: merged."),
            News::Closed => format!("Update on {at}: closed without merge."),
        }
    }
}

/// What changed from `was` to `now`; nothing on a first read.
pub fn news(was: Option<&Snapshot>, now: &Snapshot) -> Vec<News> {
    let Some(was) = was else {
        return Vec::new();
    };
    let mut news = Vec::new();
    // A read kept before Banda kept the head's commit is the checks'
    // baseline: what they said then is not known.
    let known = !was.commit.is_empty();
    let same_head = was.commit == now.commit;
    // What failed before on this head was said before.
    let fresh: Vec<String> = now
        .failed
        .iter()
        .filter(|name| !same_head || !was.failed.contains(name))
        .cloned()
        .collect();
    if known && now.checks == Some(Checks::Failing) && !fresh.is_empty() {
        news.push(News::Failed(fresh));
    }
    if known
        && now.checks == Some(Checks::Passing)
        && (!same_head || was.checks != Some(Checks::Passing))
    {
        news.push(News::Passed);
    }
    let due = was.checks_due.filter(|_| same_head);
    if now.checks.is_none()
        && now.state == State::Open
        && due.is_some_and(|due| now.synced_at >= due)
    {
        news.push(News::Missing);
    }
    if now.conflicts && !was.conflicts {
        news.push(News::Conflict);
    }
    // What was said since the last read: after the word kept then, or,
    // when none was kept, after that read, so one kept before Banda read
    // who spoke says nothing of what was said long ago. That read's time
    // is this machine's and a word's is GitHub's: a minute is left for
    // clocks that differ, so a first word is not lost.
    let since = (was.spoke.as_ref()).map_or(was.synced_at - SKEW, |spoke| spoke.at);
    if let Some(spoke) = now.spoke.as_ref().filter(|spoke| spoke.at > since) {
        news.push(News::Spoke(spoke.clone()));
    }
    if was.state == State::Open {
        match now.state {
            State::Merged => news.push(News::Merged),
            State::Closed => news.push(News::Closed),
            State::Open => {}
        }
    }
    news
}

/// When `now`'s checks are missed, to keep with it: set as a new head
/// is first read, where the head before had checks or was waited on
/// for some; kept while none came; none once one came, it was said
/// ([`news`]), or it is open no more.
pub fn due(was: Option<&Snapshot>, now: &Snapshot) -> Option<i64> {
    let was = was?;
    if now.checks.is_some() || now.state != State::Open {
        return None;
    }
    if was.commit != now.commit {
        let had = !was.commit.is_empty() && (was.checks.is_some() || was.checks_due.is_some());
        return had.then_some(now.synced_at + DUE);
    }
    was.checks_due.filter(|&due| now.synced_at < due)
}

/// A change's fact about the pull request, its subject by its URL, as
/// others hear it: the Tasks tell each that waits on it.
#[derive(Serialize)]
pub struct Changed<'a> {
    pub pull: &'a PullRef,
    pub url: String,
    /// Its head's commit.
    pub commit: &'a str,
    /// The checks that failed, for `checks.failed`.
    #[serde(skip_serializing_if = "<[String]>::is_empty")]
    pub failed: &'a [String],
    /// What it says, in a line: the notice its Task's Agent is told
    /// (`apps/agents/engine/src/notices.rs`).
    pub notice: String,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Counted;

    fn read(commit: &str, checks: Option<Checks>, failed: &[&str]) -> Snapshot {
        Snapshot {
            spoke: None,
            state: State::Open,
            draft: false,
            title: "t".into(),
            head: "feat/a".into(),
            commit: commit.into(),
            base: "main".into(),
            checks,
            counted: Counted::default(),
            failed: failed.iter().map(|&name| name.to_owned()).collect(),
            review: None,
            checks_due: None,
            asked_of_you: false,
            conflicts: false,
            auto_merge: false,
            additions: 0,
            deletions: 0,
            updated_at: 0,
            merged_at: None,
            closed_at: None,
            synced_at: 0,
        }
    }

    const RUNS: Option<Checks> = Some(Checks::Running);
    const FAILS: Option<Checks> = Some(Checks::Failing);
    const PASSES: Option<Checks> = Some(Checks::Passing);

    #[test]
    fn a_first_read_is_the_baseline() {
        assert!(news(None, &read("a", FAILS, &["ci/test"])).is_empty());
    }

    #[test]
    fn a_read_kept_with_no_commit_is_the_checks_baseline() {
        let old = read("", FAILS, &[]);
        assert!(news(Some(&old), &read("a", FAILS, &["ci/test"])).is_empty());
        assert!(news(Some(&old), &read("a", PASSES, &[])).is_empty());
        let merged = Snapshot {
            state: State::Merged,
            ..read("a", PASSES, &[])
        };
        assert_eq!(news(Some(&old), &merged), [News::Merged]);
    }

    #[test]
    fn checks_are_told_once_a_head() {
        let running = read("a", RUNS, &[]);
        let failed = read("a", FAILS, &["ci/test"]);
        assert_eq!(
            news(Some(&running), &failed),
            [News::Failed(vec!["ci/test".into()])]
        );
        // Read again, the same failure says nothing.
        assert!(news(Some(&failed), &failed).is_empty());
        // Another check fails on the same head: only it is new.
        let more = read("a", FAILS, &["ci/test", "ci/lint"]);
        assert_eq!(
            news(Some(&failed), &more),
            [News::Failed(vec!["ci/lint".into()])]
        );
        // A new head starts again: the same name failing is news.
        let again = read("b", FAILS, &["ci/test"]);
        assert_eq!(
            news(Some(&more), &again),
            [News::Failed(vec!["ci/test".into()])]
        );
        let passed = read("c", PASSES, &[]);
        assert_eq!(news(Some(&again), &passed), [News::Passed]);
        assert!(news(Some(&passed), &passed).is_empty());
        assert_eq!(news(Some(&passed), &read("d", PASSES, &[])), [News::Passed]);
    }

    #[test]
    fn a_conflict_a_merge_and_a_close_are_told_as_they_come() {
        let open = read("a", PASSES, &[]);
        let conflicts = Snapshot {
            conflicts: true,
            ..open.clone()
        };
        assert_eq!(news(Some(&open), &conflicts), [News::Conflict]);
        assert!(news(Some(&conflicts), &conflicts).is_empty());
        let merged = Snapshot {
            state: State::Merged,
            ..open.clone()
        };
        assert_eq!(news(Some(&open), &merged), [News::Merged]);
        assert!(news(Some(&merged), &merged).is_empty());
        let closed = Snapshot {
            state: State::Closed,
            ..open.clone()
        };
        assert_eq!(news(Some(&open), &closed), [News::Closed]);
    }

    #[test]
    fn someone_elses_word_is_news_once_and_what_was_said_before_banda_read_is_not() {
        let spoke = |by: &str, how, at| {
            let by = by.to_owned();
            Some(Spoke { by, how, at })
        };
        let quiet = read("aaaaaaa1", None, &[]);
        let said = |spoke| Snapshot {
            spoke,
            ..quiet.clone()
        };
        let first = said(spoke("octo", How::Commented, quiet.synced_at + 5));
        assert_eq!(
            news(Some(&quiet), &first),
            [News::Spoke(first.spoke.clone().unwrap())]
        );
        // Read again, it says nothing; a newer word does.
        assert!(news(Some(&first), &first).is_empty());
        let asked = said(spoke("octo", How::ChangesRequested, quiet.synced_at + 9));
        let told = news(Some(&first), &asked);
        assert_eq!(told[0].kind(), "review.added");
        let pull = PullRef {
            host: "github.com".into(),
            repo: "o/r".into(),
            number: 7,
        };
        assert_eq!(
            told[0].says(&pull, &asked),
            "Update on #7: octo asked for changes."
        );
        assert_eq!(
            news(Some(&quiet), &first)[0].says(&pull, &first),
            "Update on #7: octo commented."
        );
        // Said before the read that kept no word of anyone: old, so not
        // news, as in a read kept before Banda read who spoke.
        let old = said(spoke("octo", How::Approved, quiet.synced_at - SKEW - 5));
        assert!(news(Some(&quiet), &old).is_empty());
        // The first read is the baseline.
        assert!(news(None, &first).is_empty());
    }

    #[test]
    fn says_what_changed_on_which_commit() {
        let pull = PullRef {
            host: "github.com".into(),
            repo: "o/r".into(),
            number: 2245,
        };
        let failed = read("4fb04e1aa", FAILS, &["check (window)"]);
        assert_eq!(
            News::Failed(vec!["check (window)".into()]).says(&pull, &failed),
            "Update on #2245: 1 check failed on 4fb04e1: check (window)."
        );
        assert_eq!(
            News::Closed.says(&pull, &read("", None, &[])),
            "Update on #2245: closed without merge."
        );
    }

    /// No check 15 minutes after a new head, where the head before had
    /// some, is said once; a first head, a check that came and a pull
    /// request with no checks ever say nothing.
    #[test]
    fn checks_missed_after_a_new_head_are_said_once() {
        let at = |mut read: Snapshot, synced_at, due| {
            read.synced_at = synced_at;
            read.checks_due = due;
            read
        };
        let green = at(read("a1", Some(Checks::Passing), &[]), 0, None);
        // A new head with no check yet: due in 15 minutes, nothing said.
        let pushed = at(read("b2", None, &[]), 1000, None);
        assert_eq!(news(Some(&green), &pushed), []);
        let due = due(Some(&green), &pushed);
        assert_eq!(due, Some(1000 + DUE));
        let pushed = at(pushed, 1000, due);
        // Still none a minute on: kept, nothing said.
        let waiting = at(read("b2", None, &[]), 61_000, None);
        assert_eq!(news(Some(&pushed), &waiting), []);
        assert_eq!(super::due(Some(&pushed), &waiting), due);
        // None when it is due: said, and kept no more.
        let late = at(read("b2", None, &[]), 1000 + DUE, None);
        assert_eq!(news(Some(&pushed), &late), [News::Missing]);
        assert_eq!(super::due(Some(&pushed), &late), None);
        assert_eq!(news(Some(&late), &at(late.clone(), 2000 + DUE, None)), []);
        // A check that came in time: nothing is missed.
        let running = at(read("b2", Some(Checks::Running), &[]), 61_000, None);
        assert_eq!(super::due(Some(&pushed), &running), None);
        assert_eq!(news(Some(&pushed), &running), []);
        // A head pushed over one still waited on is waited on too.
        let again = at(read("c3", None, &[]), 61_000, None);
        assert_eq!(super::due(Some(&pushed), &again), Some(61_000 + DUE));
        // One that never had a check is not waited on, nor a first read.
        let bare = at(read("a1", None, &[]), 0, None);
        assert_eq!(
            super::due(Some(&bare), &at(read("b2", None, &[]), 1000, None)),
            None
        );
        assert_eq!(super::due(None, &pushed), None);
    }
}
