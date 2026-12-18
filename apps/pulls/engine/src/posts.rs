//! The Person's answer to a Question, posted on the page it decides
//! (#3445, #4297). The Tasks say `question.posting` with the page and the
//! words, once the Person answered with its switch on; pulls posts the
//! words as they are, as the Person, with their own sign-in (ADR 0154,
//! decision 5), and says `answer.posted` with the comment's address, or
//! `answer.unposted` with why, which the Tasks keep on the Question.
//!
//! Before the Person answers, their card says whether the page is public
//! or private: pulls hears `question.asked` with a page, reads whether its
//! repository is private once a repository while the engine runs, and
//! says `page.read`. One it cannot read it says nothing of, and the card
//! shows no mark.

use crate::github::{self, Missed};
use crate::model::PullRef;
use crate::steps::{self, quoted};
use crate::store::VERSION;
use banda_kernel::{Event, Listener, Participant};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// The name of its listener of the Tasks' Questions on a page.
pub const POSTS: &str = "posts";

/// `question.asked`, of what pulls reads: its page, if it has one.
#[derive(Deserialize)]
struct Asked {
    item: String,
    on: Option<String>,
}

/// `question.posting`, as the Tasks say it.
#[derive(Deserialize)]
struct Posting {
    item: String,
    page: String,
    words: String,
}

/// Says whether each Question's page is private, and posts each answer
/// the Tasks ask to, once at most: it is acked before it goes, so an
/// engine that stops while it posts does not post it again as it starts;
/// the Person posts it again from its card.
pub async fn follow(mut heard: Listener, gh: PathBuf) {
    // Whether each repository is private, by its host and name.
    let mut private = HashMap::<(String, String), bool>::new();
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
        let said = if event.kind == "question.asked" {
            read(&gh, &mut private, &event).await
        } else {
            posted(&gh, &event).await
        };
        let Some((kind, said)) = said else {
            continue;
        };
        let (subject, author) = (event.subject, event.author);
        let told = project.write(move |tx| {
            tx.emit(kind, VERSION, subject.as_deref(), author, &said)?;
            Ok(())
        });
        if let Err(error) = told.await {
            tracing::warn!(%error, "pulls could not say what it read or posted");
        }
    }
}

/// `page.read` of the Question `event` asks, whether its page's
/// repository is private: nothing for one with no page, or one GitHub
/// does not say.
async fn read(
    gh: &Path,
    private: &mut HashMap<(String, String), bool>,
    event: &Event,
) -> Option<(&'static str, Value)> {
    let asked = serde_json::from_value::<Asked>(event.payload.clone()).ok()?;
    let page = banda_forge::parse_page(&asked.on?)?;
    let repository = (page.host.clone(), page.repo.clone());
    let is = match private.get(&repository) {
        Some(is) => *is,
        None => {
            let (owner, name) = github::owner_and_name(&page.repo)?;
            let query = format!(
                "query {{ repository(owner: \"{owner}\", name: \"{name}\") {{ isPrivate }} }}"
            );
            let answer = github::ask(gh, &page.host, &query).await.ok()?;
            let is = answer["data"]["repository"]["isPrivate"].as_bool()?;
            private.insert(repository, is);
            is
        }
    };
    Some(("page.read", json!({ "item": asked.item, "private": is })))
}

/// How the post `event` asks for went: nothing for one not the Person's.
async fn posted(gh: &Path, event: &Event) -> Option<(&'static str, Value)> {
    // Only the Person's own gesture posts as them (ADR 0083).
    let Participant::Person(_) = event.author else {
        return None;
    };
    let posting = serde_json::from_value::<Posting>(event.payload.clone()).ok()?;
    let posted = match banda_forge::parse_page(&posting.page) {
        Some(page) => post(gh, &page, &posting.words).await,
        None => Err(Missed::Failed(
            "Its page is no pull request's or issue's.".into(),
        )),
    };
    Some(match posted {
        Ok(url) => ("answer.posted", json!({ "item": posting.item, "url": url })),
        Err(missed) => (
            "answer.unposted",
            json!({ "item": posting.item, "why": missed.words() }),
        ),
    })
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
    let answer = github::ask(gh, &page.host, &steps::comment(&quoted(id), words)).await?;
    github::took(&answer)?;
    let url = answer["data"]["addComment"]["commentEdge"]["node"]["url"].as_str();
    Ok(url.map_or_else(|| page.url(), str::to_owned))
}
