//! What the Person does to a pull request from its Pane (ADR 0154,
//! decision 5): the one next step and why, worked out here and not in the
//! window, and each step as the GitHub mutation that takes it. A step acts
//! as the Person, with the Person's `gh`: an Agent has no tool for any.

use crate::model::{
    AgentWork, Check, Next, PullRef, Ran, Review, Snapshot, State, Step, Way, Work,
};
use serde_json::Value;

/// What GitHub says of a pull request that the next step turns on, beside
/// what its snapshot holds.
pub struct Standing<'a> {
    /// Its page on GitHub, which an Agent's work names.
    pub url: &'a str,
    pub snapshot: &'a Snapshot,
    pub checks: &'a [Check],
    /// GitHub's `mergeStateStatus`: `CLEAN`, `BLOCKED`, `BEHIND`…
    pub merge_state: &'a str,
    /// The ways the repository lets it merge, GitHub's pick first; none
    /// where the Person may not merge it.
    pub ways: &'a [Way],
    /// What GitHub lets the Person do to it beside merging.
    pub may: May,
}

/// What GitHub says the Person may do to a pull request, each as its
/// `viewerCan…` says: a step it would refuse is never offered.
#[derive(Clone, Copy, Default)]
pub struct May {
    pub auto_merge: bool,
    pub cancel_auto_merge: bool,
    /// Its branch is still there, and theirs to delete.
    pub delete_branch: bool,
    pub reopen: bool,
    pub close: bool,
}

impl May {
    /// What `node`, a pull request read with [`FIELDS`], says.
    pub fn of(node: &Value) -> Self {
        let can = |field: &str| node[field].as_bool() == Some(true);
        Self {
            auto_merge: can("viewerCanEnableAutoMerge"),
            cancel_auto_merge: can("viewerCanDisableAutoMerge"),
            delete_branch: can("viewerCanDeleteHeadRef") && !node["headRef"].is_null(),
            reopen: can("viewerCanReopen"),
            close: can("viewerCanClose"),
        }
    }
}

/// The steps its `⋯` holds beside the button's own.
pub fn more(standing: &Standing<'_>, next: &Next) -> Vec<Step> {
    let pr = standing.snapshot;
    let may = standing.may;
    let mut steps = Vec::new();
    if pr.state == State::Open && !standing.ways.is_empty() {
        steps.push(if pr.draft { Step::Ready } else { Step::Draft });
    }
    if pr.state == State::Open && may.close {
        steps.push(Step::Close);
    }
    if pr.state == State::Closed && may.reopen {
        steps.push(Step::Reopen);
    }
    if pr.state != State::Open && may.delete_branch {
        steps.push(Step::DeleteBranch);
    }
    if pr.state == State::Open && pr.auto_merge && may.cancel_auto_merge {
        steps.push(Step::CancelAutoMerge);
    }
    // Merge anyway: a check failed that its branch does not require, so
    // GitHub lets it merge (`UNSTABLE`) while the button says Fix.
    let fix = next
        .agent
        .as_ref()
        .is_some_and(|work| work.kind == Work::Fix);
    let lets = pr.state == State::Open && !pr.draft && !pr.merges_itself();
    if let Some(&way) = standing.ways.first()
        && fix
        && lets
        && standing.merge_state == "UNSTABLE"
    {
        steps.push(Step::Merge { way });
    }
    steps.retain(|step| Some(step) != next.act.as_ref());
    steps
}

/// The one next step, and the words beside it.
pub fn next(standing: &Standing<'_>) -> Next {
    let pr = standing.snapshot;
    let say = |act: Option<Step>, why: String| Next {
        act,
        why,
        agent: None,
    };
    let work = |kind: Work, why: String, words: String| Next {
        act: None,
        why,
        agent: Some(AgentWork { kind, words }),
    };
    match pr.state {
        State::Merged if standing.may.delete_branch => {
            return say(Some(Step::DeleteBranch), "Merged.".into());
        }
        State::Merged => return say(None, "Merged.".into()),
        State::Closed if standing.may.reopen => {
            return say(Some(Step::Reopen), "Closed.".into());
        }
        State::Closed => return say(None, "Closed.".into()),
        State::Open => {}
    }
    let Some(&way) = standing.ways.first() else {
        return say(None, format!("You may not merge into {}.", pr.base));
    };
    if pr.draft {
        return say(
            Some(Step::Ready),
            "A draft is not asked to be merged.".into(),
        );
    }
    let url = standing.url;
    if pr.conflicts {
        let base = &pr.base;
        return work(
            Work::Resolve,
            format!("It conflicts with {base}."),
            format!(
                "The pull request {url} conflicts with {base}. Bring {base} into its \
                 branch, resolve the conflicts, run the checks and push."
            ),
        );
    }
    let failed: Vec<&str> = standing
        .checks
        .iter()
        .filter(|c| c.ran == Ran::Failed)
        .map(|c| c.name.as_str())
        .collect();
    // Armed or queued, with only checks failed that its branch does not require
    // (`UNSTABLE`), GitHub merges it: no work holds it.
    let merges = pr.merges_itself() && standing.merge_state == "UNSTABLE";
    if !failed.is_empty() && !merges {
        let (checks, these) = match failed.as_slice() {
            [one] => (format!("The check {one}"), "its log"),
            many => (format!("The checks {}", many.join(", ")), "their logs"),
        };
        return work(
            Work::Fix,
            format!("{} failed.", failed[0]),
            format!(
                "{checks} failed on the pull request {url}. Read {these}, fix what made \
                 it fail and push."
            ),
        );
    }
    if pr.review == Some(Review::ChangesRequested) && !merges {
        return work(
            Work::Answer,
            "Changes were asked for.".into(),
            format!(
                "A review asked for changes on the pull request {url}. Read it, make \
                 the changes, answer where you would not, and push."
            ),
        );
    }
    // Armed or queued, it waits: unless what is above holds it, which is
    // work first. Out of the queue is another call than the cancel.
    if pr.merges_itself() {
        let cancels = pr.auto_merge && standing.may.cancel_auto_merge;
        let cancel = cancels.then_some(Step::CancelAutoMerge);
        return say(cancel, "GitHub merges it once it may.".into());
    }
    let running = standing.checks.iter().filter(|c| c.ran == Ran::Running);
    let running = running.count();
    match standing.merge_state {
        "CLEAN" | "HAS_HOOKS" | "UNSTABLE" => say(
            Some(Step::Merge { way }),
            format!("{}, as this repository merges.", said(way)),
        ),
        "BLOCKED" if running > 0 => say(
            // Where the repository lets GitHub merge it itself.
            standing
                .may
                .auto_merge
                .then_some(Step::MergeWhenReady { way }),
            match running {
                1 => "A check still runs.".into(),
                n => format!("{n} checks still run."),
            },
        ),
        "BLOCKED" if pr.review == Some(Review::Required) => {
            say(None, "It waits for a review.".into())
        }
        "BLOCKED" => say(None, format!("{}'s rules hold it.", pr.base)),
        "BEHIND" => say(None, format!("It is behind {}.", pr.base)),
        _ => say(None, "GitHub is working out whether it merges.".into()),
    }
}

/// A way of merging, in words.
fn said(way: Way) -> &'static str {
    match way {
        Way::Squash => "Squash",
        Way::Rebase => "Rebase",
        Way::Merge => "A merge commit",
    }
}

/// The ways `repository` lets the Person merge, GitHub's pick for them
/// first; none where they may not write to it.
pub fn ways(repository: &Value) -> Vec<Way> {
    let writes = matches!(
        repository["viewerPermission"].as_str(),
        Some("ADMIN" | "MAINTAIN" | "WRITE")
    );
    if !writes {
        return Vec::new();
    }
    let mut ways: Vec<Way> = [
        ("squashMergeAllowed", Way::Squash),
        ("rebaseMergeAllowed", Way::Rebase),
        ("mergeCommitAllowed", Way::Merge),
    ]
    .into_iter()
    .filter(|(allowed, _)| repository[*allowed].as_bool() == Some(true))
    .map(|(_, way)| way)
    .collect();
    let picked = match repository["viewerDefaultMergeMethod"].as_str() {
        Some("SQUASH") => Some(Way::Squash),
        Some("REBASE") => Some(Way::Rebase),
        Some("MERGE") => Some(Way::Merge),
        _ => None,
    };
    if let Some(at) = picked.and_then(|picked| ways.iter().position(|w| *w == picked)) {
        let picked = ways.remove(at);
        ways.insert(0, picked);
    }
    ways
}

/// The fields the next step turns on, read with a pull request's page.
pub const FIELDS: &str = "id mergeStateStatus headRef { id } headRefOid \
viewerCanEnableAutoMerge viewerCanDisableAutoMerge viewerCanDeleteHeadRef \
viewerCanReopen viewerCanClose \
repository { viewerPermission viewerDefaultMergeMethod \
squashMergeAllowed rebaseMergeAllowed mergeCommitAllowed }";

/// The query that finds what a step acts on: the pull request's node and
/// its branch's.
pub fn ids_query(owner: &str, name: &str, pull: &PullRef) -> String {
    format!(
        "query {{ repository(owner: \"{owner}\", name: \"{name}\") {{ \
         pullRequest(number: {}) {{ id headRef {{ id }} }} }} }}",
        pull.number
    )
}

/// The mutation that takes `step` on the pull request `id`, whose branch
/// is `branch`; none for a branch already gone. A merge lands only the
/// commit `seen`, where the Person saw one: a push since is not merged
/// unseen.
pub fn mutation(step: &Step, id: &str, branch: Option<&str>, seen: Option<&str>) -> Option<String> {
    let seen = seen.map_or_else(String::new, |oid| {
        format!(", expectedHeadOid: {}", quoted(oid))
    });
    let id = quoted(id);
    let on = |name: &str, more: &str| {
        format!(
            "mutation {{ {name}(input: {{ pullRequestId: {id}{more} }}) {{ clientMutationId }} }}"
        )
    };
    Some(match step {
        Step::Merge { way } => on(
            "mergePullRequest",
            &format!(", mergeMethod: {}{seen}", method(*way)),
        ),
        Step::MergeWhenReady { way } => on(
            "enablePullRequestAutoMerge",
            &format!(", mergeMethod: {}{seen}", method(*way)),
        ),
        Step::CancelAutoMerge => on("disablePullRequestAutoMerge", ""),
        Step::Ready => on("markPullRequestReadyForReview", ""),
        Step::Draft => on("convertPullRequestToDraft", ""),
        Step::Close => on("closePullRequest", ""),
        Step::Reopen => on("reopenPullRequest", ""),
        Step::DeleteBranch => format!(
            "mutation {{ deleteRef(input: {{ refId: {} }}) {{ clientMutationId }} }}",
            quoted(branch?)
        ),
        Step::Comment { body } => comment(&id, body),
    })
}

/// The mutation that comments `body` on the pull request or issue of
/// GitHub's `id`, quoted already.
pub fn comment(id: &str, body: &str) -> String {
    format!(
        "mutation {{ addComment(input: {{ subjectId: {id}, body: {} }}) \
         {{ clientMutationId }} }}",
        quoted(body)
    )
}

/// GitHub's name of a way.
fn method(way: Way) -> &'static str {
    match way {
        Way::Squash => "SQUASH",
        Way::Rebase => "REBASE",
        Way::Merge => "MERGE",
    }
}

/// `text` as a GraphQL string: its escapes are JSON's.
pub(crate) fn quoted(text: &str) -> String {
    serde_json::to_string(text).unwrap_or_else(|_| "\"\"".into())
}

/// What GitHub said went wrong with a mutation, in its first error.
pub fn refused(answer: &Value) -> Option<String> {
    let error = answer["errors"].as_array()?.first()?;
    Some(
        error["message"]
            .as_str()
            .unwrap_or("GitHub did not take it.")
            .to_owned(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Counted;

    fn open() -> Snapshot {
        Snapshot {
            spoke: None,
            state: State::Open,
            draft: false,
            title: "A".into(),
            head: "feat/a".into(),
            commit: String::new(),
            failed: Vec::new(),
            base: "main".into(),
            checks: None,
            counted: Counted::default(),
            to_come: false,
            end_said: None,
            review: None,
            checks_due: None,
            asked_of_you: false,
            conflicts: false,
            auto_merge: false,
            queued: false,
            left_queue: None,
            additions: 1,
            deletions: 0,
            updated_at: 0,
            merged_at: None,
            closed_at: None,
            synced_at: 0,
        }
    }

    fn check(name: &str, ran: Ran) -> Check {
        Check {
            name: name.into(),
            ran,
            url: None,
            started_at: None,
            ended_at: None,
        }
    }

    const ALL: May = May {
        auto_merge: true,
        cancel_auto_merge: true,
        delete_branch: true,
        reopen: true,
        close: true,
    };

    fn standing<'a>(
        pr: &'a Snapshot,
        checks: &'a [Check],
        merge_state: &'a str,
        ways: &'a [Way],
    ) -> Standing<'a> {
        Standing {
            url: "https://github.com/o/r/pull/7",
            snapshot: pr,
            checks,
            merge_state,
            ways,
            may: ALL,
        }
    }

    fn next_of(pr: &Snapshot, checks: &[Check], merge_state: &str, ways: &[Way]) -> Next {
        next(&standing(pr, checks, merge_state, ways))
    }

    #[test]
    fn the_next_step_is_the_one_the_pull_request_stands_at() {
        let squash = [Way::Squash, Way::Merge];
        let pr = open();
        let ready = next_of(&pr, &[], "CLEAN", &squash);
        assert_eq!(ready.act, Some(Step::Merge { way: Way::Squash }));
        assert_eq!(ready.why, "Squash, as this repository merges.");

        let running = [check("ci/web", Ran::Running), check("ci/rust", Ran::Passed)];
        let waits = next_of(&pr, &running, "BLOCKED", &squash);
        assert_eq!(waits.act, Some(Step::MergeWhenReady { way: Way::Squash }));
        assert_eq!(waits.why, "A check still runs.");

        let failed = [check("ci/window", Ran::Failed)];
        let red = next_of(&pr, &failed, "UNSTABLE", &squash);
        assert_eq!((red.act, red.why.as_str()), (None, "ci/window failed."));

        let draft = Snapshot {
            draft: true,
            ..open()
        };
        assert_eq!(
            next_of(&draft, &[], "DRAFT", &squash).act,
            Some(Step::Ready)
        );

        let auto = Snapshot {
            auto_merge: true,
            ..open()
        };
        assert_eq!(
            next_of(&auto, &running, "BLOCKED", &squash).act,
            Some(Step::CancelAutoMerge)
        );

        // In the merge queue nothing is the Person's to do (#5787).
        let queued = Snapshot {
            queued: true,
            ..open()
        };
        for state in ["CLEAN", "BLOCKED", "UNKNOWN"] {
            let waits = next_of(&queued, &running, state, &squash);
            assert_eq!(
                (waits.act, waits.why.as_str()),
                (None, "GitHub merges it once it may."),
                "{state}"
            );
        }

        let theirs = next_of(&pr, &[], "CLEAN", &[]);
        assert_eq!(
            (theirs.act, theirs.why.as_str()),
            (None, "You may not merge into main.")
        );

        let merged = Snapshot {
            state: State::Merged,
            ..open()
        };
        assert_eq!(next_of(&merged, &[], "", &[]).act, Some(Step::DeleteBranch));
        let gone = next(&Standing {
            may: May::default(),
            ..standing(&merged, &[], "", &[])
        });
        assert_eq!(gone.act, None);
    }

    #[test]
    fn what_is_an_agents_work_asks_it_and_takes_no_step_of_the_persons() {
        let squash = [Way::Squash];
        let work = |next: Next| {
            assert_eq!(next.act, None);
            next.agent.expect("an Agent's work")
        };
        let failed = [
            check("ci/rust", Ran::Failed),
            check("ci/web", Ran::Passed),
            check("ci/window", Ran::Failed),
        ];
        let fix = work(next_of(&open(), &failed, "UNSTABLE", &squash));
        assert_eq!(fix.kind, Work::Fix);
        assert_eq!(
            fix.words,
            "The checks ci/rust, ci/window failed on the pull request \
             https://github.com/o/r/pull/7. Read their logs, fix what made it fail and push."
        );
        let conflicts = Snapshot {
            conflicts: true,
            ..open()
        };
        let resolve = work(next_of(&conflicts, &failed, "DIRTY", &squash));
        assert_eq!(resolve.kind, Work::Resolve);
        assert!(
            resolve
                .words
                .contains("conflicts with main. Bring main into")
        );
        let asked = Snapshot {
            review: Some(Review::ChangesRequested),
            ..open()
        };
        assert_eq!(
            work(next_of(&asked, &[], "BLOCKED", &squash)).kind,
            Work::Answer
        );
        assert_eq!(next_of(&open(), &[], "CLEAN", &squash).agent, None);
        // GitHub lets it merge though a check failed: Merge anyway waits
        // under `⋯`, and not where its rules hold it.
        let red = open();
        let lets = standing(&red, &failed, "UNSTABLE", &squash);
        assert!(more(&lets, &next(&lets)).contains(&Step::Merge { way: Way::Squash }));
        // Changes asked for are no failed check: nothing to merge past.
        let asked = Snapshot {
            review: Some(Review::ChangesRequested),
            ..open()
        };
        let answer = standing(&asked, &[], "UNSTABLE", &squash);
        assert!(!more(&answer, &next(&answer)).contains(&Step::Merge { way: Way::Squash }));
        let held = standing(&red, &failed, "BLOCKED", &squash);
        assert!(!more(&held, &next(&held)).contains(&Step::Merge { way: Way::Squash }));
        // Armed to merge, it merges only once fixed: the fix comes first,
        // and the way back waits under `⋯`.
        let armed = Snapshot {
            auto_merge: true,
            ..open()
        };
        let red = standing(&armed, &failed, "BLOCKED", &squash);
        let fix = next(&red);
        assert_eq!(fix.agent.as_ref().map(|work| work.kind), Some(Work::Fix));
        assert!(more(&red, &fix).contains(&Step::CancelAutoMerge));
        // A check its branch does not require: GitHub merges it anyway.
        let optional = next(&standing(&armed, &failed, "UNSTABLE", &squash));
        assert_eq!(
            (optional.agent, optional.act),
            (None, Some(Step::CancelAutoMerge))
        );
        let waits = standing(&armed, &[], "BLOCKED", &squash);
        assert!(!more(&waits, &next(&waits)).contains(&Step::CancelAutoMerge));
    }

    #[test]
    fn a_step_github_would_refuse_the_person_is_never_offered() {
        let none = |pr, checks, state| Standing {
            may: May::default(),
            ..standing(pr, checks, state, &[Way::Squash])
        };
        let pr = open();
        let running = [check("ci/web", Ran::Running)];
        // A repository that lets GitHub merge nothing itself.
        assert_eq!(next(&none(&pr, &running, "BLOCKED")).act, None);
        let closed = Snapshot {
            state: State::Closed,
            ..open()
        };
        let read = none(&closed, &[], "");
        assert_eq!(next(&read).act, None);
        assert!(more(&read, &next(&read)).is_empty());
        let theirs = none(&pr, &[], "CLEAN");
        assert_eq!(more(&theirs, &next(&theirs)), [Step::Draft]);
        let mine = standing(&closed, &[], "", &[Way::Squash]);
        assert_eq!(more(&mine, &next(&mine)), [Step::DeleteBranch]);
    }

    #[test]
    fn the_ways_are_the_repositorys_with_the_persons_pick_first() {
        let repository = serde_json::json!({
            "viewerPermission": "WRITE", "viewerDefaultMergeMethod": "REBASE",
            "squashMergeAllowed": true, "rebaseMergeAllowed": true, "mergeCommitAllowed": false,
        });
        assert_eq!(ways(&repository), [Way::Rebase, Way::Squash]);
        let read = serde_json::json!({ "viewerPermission": "READ", "squashMergeAllowed": true });
        assert!(ways(&read).is_empty());
    }

    #[test]
    fn a_comment_is_one_string_whatever_it_holds() {
        let body = "Done \"now\" }\n) { x";
        let asked = mutation(&Step::Comment { body: body.into() }, "PR_1", None, None).unwrap();
        assert!(asked.contains(r#"body: "Done \"now\" }\n) { x""#));
        assert_eq!(mutation(&Step::DeleteBranch, "PR_1", None, None), None);
        let merge = mutation(&Step::Merge { way: Way::Rebase }, "PR_1", None, Some("ab")).unwrap();
        assert!(merge.contains(
            r#"mergePullRequest(input: { pullRequestId: "PR_1", mergeMethod: REBASE, expectedHeadOid: "ab" })"#
        ));
    }
}
