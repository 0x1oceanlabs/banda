//! How a pull request stands, in a few words the Tasks keep beside a wait
//! on it (#5776): "checks ended, 1 red (waits/not waiting for Roma)". One
//! who leads a Task that waits reads them on its card and asks GitHub
//! nothing. They are said as a fact, `pull.stands`, only while a Task
//! waits on it and only as they change, so they say no number that moves
//! with each read, as how many checks run.

use crate::fact::{Fact, Stands};
use crate::model::{Checks, PullRef, Review, Snapshot, State};
use crate::store;
use banda_kernel::{Error, Participant, Tx};

/// How many red checks are named.
const NAMED: usize = 3;

/// Says how `pull`, kept as `read`, stands, where it is open and that was
/// not the last said of it, or where a wait on it is `new` and has none of
/// what was said. Merged or closed, no Task waits on it.
pub fn say(
    tx: &mut Tx<'_>,
    author: Participant,
    pull: &PullRef,
    read: &Snapshot,
    new: bool,
) -> Result<(), Error> {
    if read.state != State::Open {
        return Ok(());
    }
    let stands = words(read);
    if !store::stood(tx.sql(), pull, &stands)? && !new {
        return Ok(());
    }
    let fact = Fact::PullStands(Stands { stands });
    tx.say(&fact, Some(&pull.url()), author)?;
    Ok(())
}

/// How `read` stands: its merge queue, what else holds it up and its
/// checks.
fn words(read: &Snapshot) -> String {
    let queue = match &read.left_queue {
        _ if read.queued => Some("in the merge queue".to_owned()),
        // Armed again, it is on its way there.
        Some(left) if !read.auto_merge => {
            Some(format!("out of the merge queue: {}", left.why(&read.base)))
        }
        _ => None,
    };
    let conflict = (read.conflicts).then(|| format!("conflicts with {}", read.base));
    let review = match read.review {
        Some(Review::ChangesRequested) => Some("changes requested".to_owned()),
        Some(Review::Required) => Some("waits for a review".to_owned()),
        Some(Review::Approved) | None => None,
    };
    let draft = read.draft.then(|| "a draft".to_owned());
    let parts = [queue, conflict, review, draft, Some(checks(read))];
    parts.into_iter().flatten().collect::<Vec<_>>().join("; ")
}

fn checks(read: &Snapshot) -> String {
    let go_on = if read.ended() { "ended" } else { "running" };
    match read.checks {
        None => "no checks".into(),
        Some(Checks::Passing) if read.ended() => "every check passed".into(),
        Some(Checks::Passing | Checks::Running) => "checks running".into(),
        Some(Checks::Failing) => {
            let red = read.failed.len();
            let mut named = read.failed[..red.min(NAMED)].join(", ");
            if red > NAMED {
                named.push_str(&format!(" and {} more", red - NAMED));
            }
            format!("checks {go_on}, {red} red ({named})")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::LeftQueue;
    use crate::news::tests::{RUNS, counts, read};

    #[test]
    fn says_its_checks_its_queue_and_a_conflict_in_a_few_words() {
        let said = |passed, red: &[&str], running| words(&counts(passed, red, running));
        assert_eq!(said(3, &["waits"], 0), "checks ended, 1 red (waits)");
        assert_eq!(said(3, &["waits"], 2), "checks running, 1 red (waits)");
        assert_eq!(
            said(0, &["a", "b", "c", "d", "e"], 0),
            "checks ended, 5 red (a, b, c and 2 more)"
        );
        assert_eq!(said(3, &[], 0), "every check passed");
        assert_eq!(words(&read("a", RUNS, &[])), "checks running");
        assert_eq!(words(&read("a", None, &[])), "no checks");

        let mut out = counts(3, &[], 0);
        out.left_queue = Some(LeftQueue {
            at: 0,
            why: "failed_checks".into(),
            by: String::new(),
            commit: String::new(),
            failed: Vec::new(),
        });
        assert_eq!(
            words(&out),
            "out of the merge queue: checks failed there; every check passed"
        );
        out.conflicts = true;
        out.auto_merge = true;
        assert_eq!(words(&out), "conflicts with main; every check passed");
        let mut held = counts(3, &[], 0);
        held.review = Some(Review::Required);
        assert_eq!(words(&held), "waits for a review; every check passed");
        held.review = Some(Review::ChangesRequested);
        held.draft = true;
        assert_eq!(
            words(&held),
            "changes requested; a draft; every check passed"
        );
        let queued = Snapshot {
            queued: true,
            ..counts(3, &[], 0)
        };
        assert_eq!(words(&queued), "in the merge queue; every check passed");
    }
}
