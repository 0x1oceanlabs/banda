//! What pulls writes to the machine's log, declared once ([`Fact`]), and
//! what each says.

use crate::model::{Linked, PullRef};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

banda_kernel::facts! {
    /// What the pulls module writes: a link and its letting go, of the
    /// Task; and who should wait on a pull request, and each change GitHub
    /// says of it, of the pull request by its URL.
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
        /// An older log's, as the two below: nothing writes them, now that
        /// no answer is posted on its Question's page (#4297). They go once
        /// `PROTOCOLS`' min has passed v0.5341.0's max.
        #[serde(rename = "page.read")]
        PageRead(PageRead),
        #[serde(rename = "answer.posted")]
        AnswerPosted(AnswerPosted),
        #[serde(rename = "answer.unposted")]
        AnswerUnposted(AnswerUnposted),
        /// How a pull request a Task waits on stands now, otherwise than it
        /// was last said.
        #[serde(rename = "pull.stands")]
        PullStands(Stands),
        /// Checks of its head failed that had not.
        #[serde(rename = "checks.failed")]
        ChecksFailed(Changed),
        /// The rest of its head's checks ended, with one red that was said.
        #[serde(rename = "checks.ended")]
        ChecksEnded(Changed),
        /// Every check of its head settled, and none failed.
        #[serde(rename = "checks.passed")]
        ChecksPassed(Changed),
        /// No check came for its head in the time the head before had some.
        #[serde(rename = "checks.missing")]
        ChecksMissing(Changed),
        /// It left its merge queue, not merged.
        #[serde(rename = "queue.left")]
        QueueLeft(Changed),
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

/// `pull.stands`: how it stands, in a few words the Tasks keep beside
/// each wait on it (`apps/agents`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "pulls/")]
pub struct Stands {
    pub stands: String,
}

/// `page.read`, as an older log says it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "pulls/")]
pub struct PageRead {
    pub item: String,
    pub private: bool,
}

/// `answer.posted`, as an older log says it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "pulls/")]
pub struct AnswerPosted {
    pub item: String,
    pub url: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub attempt: Option<String>,
}

/// `answer.unposted`, as an older log says it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "pulls/")]
pub struct AnswerUnposted {
    pub item: String,
    pub why: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub attempt: Option<String>,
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
    /// The checks that failed, for `checks.failed`, and those still red,
    /// for `checks.ended`; those of the merge queue's commit, for
    /// `queue.left`.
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
