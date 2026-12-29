//! What changed of a pull request between two reads, as facts others hear
//! (ADR 0159, decision 3): its checks failed, all passed, or ended with
//! one still red on its head, it left its merge queue unmerged, a new
//! conflict, a comment or a review of someone else than the Person's
//! account, merged, closed, and no check 15 minutes after a new head where
//! the one before had some. Each is said once: the read it came in is kept
//! in the same transaction as its fact. A pull request's first read is its
//! baseline, and says nothing: what was red before it was watched wakes no
//! one. A new head starts its checks again.

use crate::fact::{Changed, Fact};
use crate::model::{Checks, How, LeftQueue, PullRef, Snapshot, Spoke, State};

/// How far this machine's clock may be ahead of GitHub's, in ms.
const SKEW: i64 = 60_000;

/// How long after a new head its checks are missed, in ms.
const DUE: i64 = 15 * 60_000;

/// One change, by the kind of its fact.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum News {
    /// Checks of its head failed that had not, by their names.
    Failed(Vec<String>),
    /// The rest of its head's checks ended, and none failed that had not
    /// before: those still red, by their names.
    Ended(Vec<String>),
    /// Every check of its head settled, and none failed.
    Passed,
    /// No check came for its head in the time the head before had some.
    Missing,
    /// It left its merge queue, not merged.
    LeftQueue(LeftQueue),
    /// It conflicts with its base now.
    Conflict,
    /// Someone else than the Person's account commented on it or
    /// reviewed it: the last of what is new.
    Spoke(Spoke),
    Merged,
    Closed,
}

impl News {
    /// Its fact about `pull` at `url`, as `now` read it: its kind, with
    /// what it says in a line.
    pub fn fact(self, pull: &PullRef, url: &str, now: &Snapshot) -> Fact {
        let changed = Changed {
            pull: pull.clone(),
            url: url.to_owned(),
            commit: now.commit.clone(),
            notice: self.says(pull, now),
            failed: Vec::new(),
        };
        match self {
            News::Failed(failed) => Fact::ChecksFailed(Changed { failed, ..changed }),
            News::Ended(failed) => Fact::ChecksEnded(Changed { failed, ..changed }),
            News::Passed => Fact::ChecksPassed(changed),
            News::Missing => Fact::ChecksMissing(changed),
            News::LeftQueue(LeftQueue { failed, .. }) => {
                Fact::QueueLeft(Changed { failed, ..changed })
            }
            News::Conflict => Fact::ConflictFound(changed),
            News::Spoke(spoke) if spoke.how == How::Commented => Fact::CommentAdded(changed),
            News::Spoke(_) => Fact::ReviewAdded(changed),
            News::Merged => Fact::PullMerged(changed),
            News::Closed => Fact::PullClosed(changed),
        }
    }

    /// What it says, in a line: "Update on #2245: 1 check failed on
    /// 4fb04e1: check (window)."
    fn says(&self, pull: &PullRef, read: &Snapshot) -> String {
        let at = format!("#{}", pull.number);
        let on = on(&read.commit);
        match self {
            News::Failed(names) => {
                let checks = match names.len() {
                    1 => "1 check".to_owned(),
                    n => format!("{n} checks"),
                };
                let ended = if read.ended() {
                    ", and every check has ended"
                } else {
                    ""
                };
                let names = names.join(", ");
                format!("Update on {at}: {checks} failed{on}{ended}: {names}.")
            }
            News::Ended(red) => {
                let red = red.join(", ");
                format!("Update on {at}: every check has ended{on}; still red: {red}.")
            }
            News::Passed => format!("Update on {at}: every check passed{on}."),
            News::Missing => format!("Update on {at}: no check started{on} in 15 minutes."),
            News::LeftQueue(left) => left_queue(&at, left, read),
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

/// " on 4fb04e1", or nothing where the commit is not known.
fn on(commit: &str) -> String {
    let short = commit.get(..7);
    short.map(|it| format!(" on {it}")).unwrap_or_default()
}

/// Why the pull request called `at` left its merge queue, and whether it
/// still merges by itself, as `read` has it.
fn left_queue(at: &str, left: &LeftQueue, read: &Snapshot) -> String {
    let mut why = left.why(&read.base);
    if left.why == "failed_checks" {
        why.push_str(&on(&left.commit));
        if !left.failed.is_empty() {
            why.push_str(&format!(": {}", left.failed.join(", ")));
        }
    }
    // Before why: a long list of checks is cut at its end.
    let then = if read.queued {
        " and is in it again"
    } else if read.auto_merge {
        ""
    } else {
        " and will not merge by itself now"
    };
    format!("Update on {at}: it left the merge queue{then}: {why}.")
}

/// The checks that failed on `now`'s head and had not before.
fn fresh(was: &Snapshot, now: &Snapshot) -> Vec<String> {
    let said = |name: &String| was.commit == now.commit && was.failed.contains(name);
    now.failed
        .iter()
        .filter(|name| !said(name))
        .cloned()
        .collect()
}

/// The end `read`'s checks came to with one red, by how many passed and
/// failed; none while they go on, or where none failed.
fn end(read: &Snapshot) -> Option<(u32, u32)> {
    let red = read.checks == Some(Checks::Failing) && read.ended();
    red.then_some((read.counted.passed, read.counted.failed))
}

/// The end that was said of `was`'s head: one that had come before Banda
/// kept this was its baseline.
fn said(was: &Snapshot) -> Option<(u32, u32)> {
    was.end_said.or(end(was))
}

/// The end of `now`'s checks that is said by now, to keep with it: this
/// read's; else the one said before on the same head, until another
/// check of it fails, whose end is said in its turn.
pub fn end_said(was: Option<&Snapshot>, now: &Snapshot) -> Option<(u32, u32)> {
    let before = |was: &&Snapshot| was.commit == now.commit && fresh(was, now).is_empty();
    end(now).or_else(|| said(was.filter(before)?))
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
    let fresh = fresh(was, now);
    match now.checks {
        _ if !known => {}
        Some(Checks::Failing) if !fresh.is_empty() => news.push(News::Failed(fresh)),
        Some(Checks::Failing) if now.ended() && said(was) != end(now) => {
            news.push(News::Ended(now.failed.clone()));
        }
        Some(Checks::Passing)
            if now.ended()
                && (!same_head || was.checks != Some(Checks::Passing) || !was.ended()) =>
        {
            news.push(News::Passed);
        }
        _ => {}
    }
    let due = was.checks_due.filter(|_| same_head);
    if now.checks.is_none()
        && now.state == State::Open
        && due.is_some_and(|due| now.synced_at >= due)
    {
        news.push(News::Missing);
    }
    // What GitHub dates is new after the one kept then, or, when none was
    // kept, after that read, so a read kept before Banda read such a thing
    // says nothing of what came long ago. That read's time is this
    // machine's and the other is GitHub's: a minute is left for clocks that
    // differ, so a first one is not lost.
    let before = was.synced_at - SKEW;
    let after = match &was.left_queue {
        Some(left) => left.at,
        // In the queue with none kept, it had left none: the first is new,
        // whatever the clocks say.
        None if was.queued => i64::MIN,
        None => before,
    };
    // Merged or closed says enough by itself.
    if let Some(left) = now.left_queue.as_ref().filter(|left| left.at > after)
        && now.state == State::Open
    {
        news.push(News::LeftQueue(left.clone()));
    }
    if now.conflicts && !was.conflicts {
        news.push(News::Conflict);
    }
    let after = was.spoke.as_ref().map_or(before, |spoke| spoke.at);
    if let Some(spoke) = now.spoke.as_ref().filter(|spoke| spoke.at > after) {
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

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::model::Counted;

    pub(crate) fn read(commit: &str, checks: Option<Checks>, failed: &[&str]) -> Snapshot {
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
            to_come: false,
            end_said: None,
            failed: failed.iter().map(|&name| name.to_owned()).collect(),
            review: None,
            checks_due: None,
            asked_of_you: false,
            conflicts: false,
            auto_merge: false,
            queued: false,
            left_queue: None,
            additions: 0,
            deletions: 0,
            updated_at: 0,
            merged_at: None,
            closed_at: None,
            synced_at: 0,
        }
    }

    /// A read of one head with `red` checks failed, `passed` and `running`
    /// others.
    pub(crate) fn counts(passed: u32, red: &[&str], running: u32) -> Snapshot {
        let failed = red.len() as u32;
        Snapshot {
            counted: Counted {
                passed,
                failed,
                running,
                total: passed + failed + running,
            },
            ..read("548c734a", if red.is_empty() { PASSES } else { FAILS }, red)
        }
    }

    fn names(names: &[&str]) -> Vec<String> {
        names.iter().map(|&name| name.to_owned()).collect()
    }

    fn failed(red: &[&str]) -> News {
        News::Failed(names(red))
    }

    fn ended(red: &[&str]) -> News {
        News::Ended(names(red))
    }

    pub(crate) const RUNS: Option<Checks> = Some(Checks::Running);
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
        let red = read("a", FAILS, &["ci/test"]);
        assert_eq!(news(Some(&running), &red), [failed(&["ci/test"])]);
        // Read again, the same failure says nothing.
        assert!(news(Some(&red), &red).is_empty());
        // Another check fails on the same head: only it is new.
        let more = read("a", FAILS, &["ci/test", "ci/lint"]);
        assert_eq!(news(Some(&red), &more), [failed(&["ci/lint"])]);
        // A new head starts again: the same name failing is news.
        let again = read("b", FAILS, &["ci/test"]);
        assert_eq!(news(Some(&more), &again), [failed(&["ci/test"])]);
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

    fn left(why: &str, at: i64) -> LeftQueue {
        LeftQueue {
            at,
            why: why.into(),
            by: "octo".into(),
            commit: "6a6c8a82".into(),
            failed: names(&["ci/window", "ci/ci"]),
        }
    }

    /// Its own checks stay green as it falls out of the merge queue: said
    /// once each time, by the checks of the queue's commit (#5781).
    #[test]
    fn each_leaving_of_the_merge_queue_is_told_once() {
        let out = |left| Snapshot {
            left_queue: Some(left),
            ..counts(3, &[], 0)
        };
        let queued = Snapshot {
            queued: true,
            ..counts(3, &[], 0)
        };
        let first = out(left("failed_checks", 5));
        assert_eq!(
            news(Some(&queued), &first),
            [News::LeftQueue(left("failed_checks", 5))]
        );
        assert!(news(Some(&first), &first).is_empty());
        // This machine's clock is far ahead of GitHub's.
        let ahead = Snapshot {
            synced_at: 5 + 10 * SKEW,
            ..queued.clone()
        };
        assert_eq!(news(Some(&ahead), &first).len(), 1);
        // In again, and out once more.
        let again = Snapshot {
            queued: true,
            ..first.clone()
        };
        assert!(news(Some(&first), &again).is_empty());
        let second = out(left("failed_checks", 9));
        assert_eq!(news(Some(&again), &second).len(), 1);
        // One from before a read that kept none is old; one that merged
        // since says only that.
        let before = counts(3, &[], 0);
        assert!(news(Some(&before), &out(left("manual", -SKEW - 5))).is_empty());
        let merged = Snapshot {
            state: State::Merged,
            ..second
        };
        assert_eq!(news(Some(&again), &merged), [News::Merged]);
    }

    #[test]
    fn a_leaving_says_why_and_whether_it_still_merges() {
        let first = counts(3, &[], 0);
        let again = Snapshot {
            queued: true,
            ..first.clone()
        };
        let says = |why: &str, read: &Snapshot| left_queue("#7", &left(why, 5), read);
        assert_eq!(
            says("failed_checks", &first),
            "Update on #7: it left the merge queue and will not merge by itself now: \
             checks failed there on 6a6c8a8: ci/window, ci/ci."
        );
        assert_eq!(
            says("manual", &again),
            "Update on #7: it left the merge queue and is in it again: taken out by octo."
        );
        let armed = Snapshot {
            auto_merge: true,
            ..first
        };
        assert_eq!(
            says("merge_conflict", &armed),
            "Update on #7: it left the merge queue: it conflicts with main there."
        );
        assert_eq!(
            says("invalid_merge_commit", &armed),
            "Update on #7: it left the merge queue: GitHub says invalid merge commit."
        );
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
        let pull = PullRef {
            host: "github.com".into(),
            repo: "o/r".into(),
            number: 7,
        };
        assert!(matches!(
            told[0].clone().fact(&pull, &pull.url(), &asked),
            Fact::ReviewAdded(_)
        ));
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
        let says = |news: News, read: &Snapshot| news.says(&pull, read);
        assert_eq!(
            says(
                failed(&["check (window)"]),
                &counts(3, &["check (window)"], 1)
            ),
            "Update on #2245: 1 check failed on 548c734: check (window)."
        );
        // The last to end is the one that failed: one word, which says so.
        assert_eq!(
            says(failed(&["ci"]), &counts(3, &["ci", "waits"], 0)),
            "Update on #2245: 1 check failed on 548c734, and every check has ended: ci."
        );
        assert_eq!(
            says(ended(&["waits"]), &counts(3, &["waits"], 0)),
            "Update on #2245: every check has ended on 548c734; still red: waits."
        );
        assert_eq!(
            News::Closed.says(&pull, &read("", None, &[])),
            "Update on #2245: closed without merge."
        );
    }

    /// A check that is red from the start by design hides from no one that
    /// the others have ended (#5775).
    #[test]
    fn the_checks_end_is_told_where_one_stays_red() {
        let red = counts(0, &["waits"], 2);
        let running = counts(1, &["waits"], 1);
        let done = counts(2, &["waits"], 0);
        assert!(news(Some(&red), &running).is_empty());
        assert_eq!(news(Some(&running), &done), [ended(&["waits"])]);
        assert!(news(Some(&done), &done).is_empty());
        // The red one was alone as it was read, and the others came and
        // ended before the next read.
        let alone = counts(0, &["waits"], 0);
        assert_eq!(news(Some(&alone), &done), [ended(&["waits"])]);
        // The last to end failed: no second word.
        let last = counts(1, &["waits", "ci"], 0);
        assert_eq!(news(Some(&running), &last), [failed(&["ci"])]);
        // The red one run again and passed: every check passed.
        assert_eq!(news(Some(&done), &counts(3, &[], 0)), [News::Passed]);
    }

    #[test]
    fn an_end_is_said_once_though_a_check_runs_again() {
        let done = counts(2, &["waits"], 0);
        let mut again = counts(1, &["waits"], 1);
        again.end_said = end_said(Some(&done), &again);
        assert!(news(Some(&done), &again).is_empty());
        assert!(news(Some(&again), &done).is_empty());
        // With one more that passed, it is another end.
        assert_eq!(
            news(Some(&again), &counts(3, &["waits"], 0)),
            [ended(&["waits"])]
        );
        // So it is with one red fewer, as many having passed.
        let two = counts(2, &["waits", "deploy"], 0);
        again.end_said = end_said(Some(&two), &again);
        assert_eq!(news(Some(&again), &done), [ended(&["waits"])]);
        // All run again, and one failed first: the same end is news.
        let mut all = counts(0, &[], 3);
        all.checks = RUNS;
        all.end_said = end_said(Some(&done), &all);
        let mut first = counts(0, &["waits"], 2);
        first.end_said = end_said(Some(&all), &first);
        assert_eq!(news(Some(&all), &first), [failed(&["waits"])]);
        assert_eq!(news(Some(&first), &done), [ended(&["waits"])]);
        // A new head has said none.
        let mut pushed = counts(0, &["waits"], 2);
        pushed.commit = "c0ffee00".into();
        assert_eq!(end_said(Some(&done), &pushed), None);
    }

    /// Between two jobs of a workflow nothing runs, and it goes on.
    #[test]
    fn checks_have_not_ended_while_one_is_to_come() {
        let to_come = |read| Snapshot {
            to_come: true,
            ..read
        };
        let (red, green) = (counts(1, &["waits"], 0), counts(1, &[], 0));
        let running = counts(0, &["waits"], 1);
        let between = to_come(red.clone());
        assert!(news(Some(&running), &between).is_empty());
        assert_eq!(news(Some(&between), &red), [ended(&["waits"])]);
        let begun = read("548c734a", RUNS, &[]);
        let between = to_come(green.clone());
        assert!(news(Some(&begun), &between).is_empty());
        assert_eq!(news(Some(&between), &green), [News::Passed]);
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
