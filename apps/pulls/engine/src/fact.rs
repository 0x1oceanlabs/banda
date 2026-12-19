//! What pulls writes to the machine's log, declared once ([`Fact`]), and
//! what each says.

use crate::model::{Linked, PullRef};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

banda_kernel::facts! {
    /// What the pulls module writes: a link and its letting go, of the
    /// Task; who should wait on a pull request, and each change GitHub
    /// says of it, of the pull request by its URL; and a Question's page
    /// read or its answer posted, of the Task that asked it.
    pub enum Fact in "pulls/", version 1 {
        /// A pull request was linked to a Task.
        #[serde(rename = "pull.linked")]
        Linked(Linked),
        /// A pull request was let go of.
        #[serde(rename = "pull.unlinked")]
        Unlinked(Linked),
        /// The Tasks are asked that a Task wait on the pull request.
        #[serde(rename = "watch.asked")]
        WatchAsked(Watched),
        /// The Tasks are asked that a Task wait on it no more.
        #[serde(rename = "watch.ended")]
        WatchEnded(Watched),
        /// Whether a Question's page is private, as GitHub says.
        #[serde(rename = "page.read")]
        PageRead(PageRead),
        /// The Person's answer was posted on the Question's page.
        #[serde(rename = "answer.posted")]
        AnswerPosted(AnswerPosted),
        /// No confirmation of a post, and whether it may have gone through.
        #[serde(rename = "answer.unposted")]
        AnswerUnposted(AnswerUnposted),
        /// Checks of its head failed that had not.
        #[serde(rename = "checks.failed")]
        ChecksFailed(Changed),
        /// Every check of its head settled, and none failed.
        #[serde(rename = "checks.passed")]
        ChecksPassed(Changed),
        /// No check came for its head in the time the head before had some.
        #[serde(rename = "checks.missing")]
        ChecksMissing(Changed),
        /// It conflicts with its base now.
        #[serde(rename = "conflict.found")]
        ConflictFound(Changed),
        /// Someone else than the Person's account commented on it.
        #[serde(rename = "comment.added")]
        CommentAdded(Changed),
        /// Someone else than the Person's account reviewed it.
        #[serde(rename = "review.added")]
        ReviewAdded(Changed),
        /// It was merged.
        #[serde(rename = "pull.merged")]
        PullMerged(Changed),
        /// It was closed, not merged.
        #[serde(rename = "pull.closed")]
        PullClosed(Changed),
    }
}

/// `watch.asked` or `watch.ended`: which Task, and what it calls the wait
/// where it shows it (ADR 0168).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "pulls/")]
pub struct Watched {
    pub thread: String,
    /// What its kind says too: the Tasks read this (`apps/agents`).
    pub waits: bool,
    pub label: String,
}

/// `page.read`: the Question, and whether its page's repository is
/// private.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "pulls/")]
pub struct PageRead {
    pub item: String,
    pub private: bool,
}

/// `answer.posted`: the Question, and its comment's address.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "pulls/")]
pub struct AnswerPosted {
    pub item: String,
    pub url: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub attempt: Option<String>,
}

/// `answer.unposted`: the Question, and why, in the Person's words.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "pulls/")]
pub struct AnswerUnposted {
    pub item: String,
    pub why: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub attempt: Option<String>,
    /// False only when we know the comment did not go through.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub uncertain: Option<bool>,
}

/// A change's fact about the pull request, its subject by its URL, as
/// others hear it: the Tasks tell each that waits on it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "pulls/")]
pub struct Changed {
    pub pull: PullRef,
    pub url: String,
    /// Its head's commit.
    pub commit: String,
    /// The checks that failed, for `checks.failed`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<String>>", optional)]
    pub failed: Vec<String>,
    /// What it says, in a line: the notice its Task's Agent is told
    /// (`apps/agents/engine/src/notices.rs`).
    pub notice: String,
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// The Tasks read a change by its fields (`apps/agents`), and
    /// `failed` only where checks failed.
    #[test]
    fn what_the_tasks_read_keeps_its_shape() {
        let changed = Changed {
            pull: PullRef {
                host: "github.com".into(),
                repo: "o/r".into(),
                number: 7,
            },
            url: "https://github.com/o/r/pull/7".into(),
            commit: "abc".into(),
            failed: Vec::new(),
            notice: "Update on #7.".into(),
        };
        let pull = json!({ "host": "github.com", "repo": "o/r", "number": 7 });
        let said = |fact: &Fact| serde_json::to_value(fact).unwrap();
        assert_eq!(
            said(&Fact::ChecksPassed(changed.clone())),
            json!({ "kind": "checks.passed", "payload": {
                "pull": pull, "url": "https://github.com/o/r/pull/7",
                "commit": "abc", "notice": "Update on #7." } })
        );
        let failed = Fact::ChecksFailed(Changed {
            failed: vec!["ci".into()],
            ..changed
        });
        assert_eq!(said(&failed)["payload"]["failed"], json!(["ci"]));
    }
}
