//! An issue as its Pane shows it, and what the Person does to it there
//! (ADR 0154, decision 6): read from GitHub while the Pane is open, never
//! kept. A step acts as the Person, with the Person's `gh`: an Agent has
//! no tool for any.

use crate::github::{self, COMMENTS, Missed};
use crate::model::{IssuePage, IssueStep, PullRef};
use crate::steps::quoted;
use serde_json::Value;
use std::path::Path;

/// The issue `at`, with its words and conversation, at `now`. None where
/// GitHub has no such issue, as where the number is a pull request's.
pub async fn page(gh: &Path, at: &PullRef, now: i64) -> Result<Option<IssuePage>, Missed> {
    let fields = format!(
        "url title state body createdAt author {{ login }} \
         viewerCanClose viewerCanReopen {COMMENTS}"
    );
    let Some(query) = query(at, &fields) else {
        return Ok(None);
    };
    let answer = github::ask(gh, &at.host, &query).await?;
    Ok(parse(&answer, at, now))
}

/// Takes `step` on the issue `at` as the Person. What GitHub refuses
/// comes back in its words.
pub async fn act(gh: &Path, at: &PullRef, step: &IssueStep) -> Result<(), Missed> {
    let gone = || {
        Missed::Failed(format!(
            "GitHub has no issue #{} in {}.",
            at.number, at.repo
        ))
    };
    let ids = match query(at, "id") {
        Some(query) => github::ask(gh, &at.host, &query).await?,
        None => return Err(gone()),
    };
    let id = ids["data"]["repository"]["issue"]["id"]
        .as_str()
        .ok_or_else(gone)?;
    github::took(&github::ask(gh, &at.host, &mutation(step, id)).await?)
}

/// The query for `fields` of the issue `at`; none for a name GitHub would
/// not take.
fn query(at: &PullRef, fields: &str) -> Option<String> {
    let (owner, name) = github::owner_and_name(&at.repo)?;
    Some(format!(
        "query {{ repository(owner: \"{owner}\", name: \"{name}\") {{ \
         issue(number: {}) {{ {fields} }} }} }}",
        at.number
    ))
}

/// The mutation that takes `step` on the issue of GitHub's `id`.
fn mutation(step: &IssueStep, id: &str) -> String {
    let id = quoted(id);
    let on = |name: &str| {
        format!("mutation {{ {name}(input: {{ issueId: {id} }}) {{ clientMutationId }} }}")
    };
    match step {
        IssueStep::Close => on("closeIssue"),
        IssueStep::Reopen => on("reopenIssue"),
        IssueStep::Comment { body } => format!(
            "mutation {{ addComment(input: {{ subjectId: {id}, body: {} }}) {{ clientMutationId }} }}",
            quoted(body)
        ),
    }
}

fn parse(answer: &Value, at: &PullRef, now: i64) -> Option<IssuePage> {
    let node = &answer["data"]["repository"]["issue"];
    let title = node["title"].as_str()?.to_owned();
    let url = node["url"].as_str()?.to_owned();
    let open = node["state"].as_str() == Some("OPEN");
    let can = |field: &str| node[field].as_bool() == Some(true);
    let step = match open {
        true => can("viewerCanClose").then_some(IssueStep::Close),
        false => can("viewerCanReopen").then_some(IssueStep::Reopen),
    };
    Some(IssuePage {
        issue: at.clone(),
        work: format!(
            "Take the issue {url}, \u{201c}{title}\u{201d}. Read it and its comments, \
             then do what it asks."
        ),
        url,
        title,
        author: github::login(node),
        body: node["body"].as_str().unwrap_or_default().to_owned(),
        created_at: github::time(&node["createdAt"]).unwrap_or(now),
        open,
        comments: github::said(node, now),
        steps: step.into_iter().collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn at() -> PullRef {
        PullRef {
            host: "github.com".into(),
            repo: "o/r".into(),
            number: 7,
        }
    }

    #[test]
    fn an_issue_reads_with_its_words_its_conversation_and_the_step_github_lets() {
        let node = json!({
            "url": "https://github.com/o/r/issues/7", "title": "The bar is late",
            "state": "OPEN", "body": "It **lags**.", "createdAt": "2026-12-06T10:00:00Z",
            "author": {"login": "roma"}, "viewerCanClose": true, "viewerCanReopen": false,
            "comments": {"nodes": [
                {"body": "Seen too.", "createdAt": "2026-12-06T11:00:00Z", "author": {"login": "ann"}},
            ]},
        });
        let answer = json!({"data": {"repository": {"issue": node}}});
        let page = parse(&answer, &at(), 0).unwrap();
        assert_eq!((page.title.as_str(), page.open), ("The bar is late", true));
        assert_eq!(page.steps, [IssueStep::Close]);
        assert_eq!(page.comments[0].author, "ann");
        assert_eq!(
            page.work,
            "Take the issue https://github.com/o/r/issues/7, \u{201c}The bar is late\u{201d}. \
             Read it and its comments, then do what it asks."
        );

        // Closed, and not the Person's to open again: no step.
        let mut closed = node.clone();
        closed["state"] = json!("CLOSED");
        let answer = json!({"data": {"repository": {"issue": closed}}});
        let page = parse(&answer, &at(), 0).unwrap();
        assert!(!page.open && page.steps.is_empty());

        // A pull request's number, or none: GitHub has no such issue.
        let none = json!({"data": {"repository": {"issue": null}}, "errors": [{"message": "x"}]});
        assert_eq!(parse(&none, &at(), 0), None);
    }

    #[test]
    fn a_step_is_its_mutation_and_a_comment_one_string() {
        assert!(
            query(&at(), "id")
                .unwrap()
                .contains("issue(number: 7) { id }")
        );
        assert!(
            mutation(&IssueStep::Close, "I_1").contains(r#"closeIssue(input: { issueId: "I_1" })"#)
        );
        assert!(mutation(&IssueStep::Reopen, "I_1").contains("reopenIssue"));
        let body = "Done \"now\" }";
        let comment = mutation(&IssueStep::Comment { body: body.into() }, "I_1");
        assert!(comment.contains(r#"subjectId: "I_1", body: "Done \"now\" }""#));
    }
}
