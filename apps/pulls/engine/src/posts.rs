//! The Person's answer to a Question, posted on the page it decides
//! (#3445, #4297). The Tasks say `question.posting` with the page and the
//! words, once the Person answered with its switch on; pulls posts the
//! words as they are, as the Person, with their own sign-in (ADR 0154,
//! decision 5), and says `answer.posted` with the comment's address, or
//! `answer.unposted` with why, which the Tasks keep on the Question.

use crate::github::{self, Missed};
use crate::model::PullRef;
use crate::steps::quoted;
use crate::store::VERSION;
use banda_kernel::{Listener, Participant};
use serde::Deserialize;
use serde_json::json;
use std::path::{Path, PathBuf};

/// The name of its listener of what the Tasks ask to post.
pub const POSTS: &str = "posts";

/// `question.posting`, as the Tasks say it.
#[derive(Deserialize)]
struct Posting {
    item: String,
    page: String,
    words: String,
}

/// Posts each answer the Tasks ask to, once at most: it is acked before
/// it goes, so an engine that stops while it posts does not post it again
/// as it starts; the Person posts it again from its card.
pub async fn follow(mut heard: Listener, gh: PathBuf) {
    loop {
        let event = match heard.next().await {
            Ok(Some(event)) => event,
            Ok(None) => return,
            Err(error) => {
                tracing::warn!(%error, "pulls stopped hearing what to post");
                return;
            }
        };
        let Some(project) = heard.project() else {
            return;
        };
        let ack = heard.ack(&event);
        if let Err(error) = project.write(move |tx| tx.ack(&ack)).await {
            tracing::warn!(%error, "pulls could not keep what it heard to post");
            return;
        }
        // Only the Person's own gesture posts as them (ADR 0083).
        let Participant::Person(_) = event.author else {
            continue;
        };
        let Ok(posting) = serde_json::from_value::<Posting>(event.payload) else {
            continue;
        };
        let posted = match banda_forge::parse_page(&posting.page) {
            Some(page) => post(&gh, &page, &posting.words).await,
            None => Err(Missed::Failed(
                "Its page is no pull request's or issue's.".into(),
            )),
        };
        let (kind, said) = match posted {
            Ok(url) => ("answer.posted", json!({ "item": posting.item, "url": url })),
            Err(missed) => (
                "answer.unposted",
                json!({ "item": posting.item, "why": missed.words() }),
            ),
        };
        let (subject, author) = (event.subject, event.author);
        let told = project.write(move |tx| {
            tx.emit(kind, VERSION, subject.as_deref(), author, &said)?;
            Ok(())
        });
        if let Err(error) = told.await {
            tracing::warn!(%error, "pulls could not say what it posted");
        }
    }
}

/// Posts `words` as they are on `page`, a pull request's or an issue's,
/// as the Person: the comment's address, or why GitHub took none.
async fn post(gh: &Path, page: &PullRef, words: &str) -> Result<String, Missed> {
    let gone = || Missed::Failed(format!("GitHub has no #{} in {}.", page.number, page.repo));
    let (owner, name) = github::owner_and_name(&page.repo).ok_or_else(gone)?;
    let ids = format!(
        "query {{ repository(owner: \"{owner}\", name: \"{name}\") {{ \
         issueOrPullRequest(number: {}) {{ ... on Issue {{ id }} ... on PullRequest {{ id }} }} }} }}",
        page.number
    );
    let ids = github::ask(gh, &page.host, &ids).await?;
    let id = ids["data"]["repository"]["issueOrPullRequest"]["id"]
        .as_str()
        .ok_or_else(gone)?;
    let mutation = format!(
        "mutation {{ addComment(input: {{ subjectId: {}, body: {} }}) \
         {{ commentEdge {{ node {{ url }} }} }} }}",
        quoted(id),
        quoted(words)
    );
    let answer = github::ask(gh, &page.host, &mutation).await?;
    github::took(&answer)?;
    let url = answer["data"]["addComment"]["commentEdge"]["node"]["url"].as_str();
    Ok(url.map_or_else(|| page.url(), str::to_owned))
}
