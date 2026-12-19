//! The Person's answer to a Question, posted on the page it decides
//! (#3445, #4297). The Tasks say `question.posting` with the page and the
//! words, once the Person answered with its switch on; pulls posts the
//! words as they are, as the Person, with their own sign-in (ADR 0154,
//! decision 5), and says `answer.posted` with the comment's address, or
//! `answer.unposted` with why, which the Tasks keep on the Question.
//!
//! Before the Person answers, their card says whether the page is public
//! or private: pulls hears `question.asked` with a page, reads whether its
//! repository is private, and says `page.read`. It reads beside the
//! listener's loop, so a GitHub slow to answer holds neither a turn nor a
//! post; once a repository, its name in any case, while the Project is
//! open, a read holding ten minutes. One it cannot read, or heard before
//! the engine stopped, it says nothing of, and the card shows no mark.

use crate::fact::{AnswerPosted, AnswerUnposted, Fact, PageRead};
use crate::github::{self, Missed};
use crate::model::PullRef;
use crate::steps::{self, quoted};
use banda_kernel::{Event, Listener, ModuleProject, Participant, WeakModuleProject};
use serde::Deserialize;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use tokio::sync::mpsc;

/// The name of its listener of the Tasks' Questions on a page.
pub const POSTS: &str = "posts";

/// How long a repository's read holds.
const HOLDS: Duration = Duration::from_secs(600);

/// How many pages wait to be read at most.
const READS: usize = 64;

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

/// A Question's page to read, and where to say it: the Project is held
/// weakly, so one closed is not kept open while its reads wait.
struct ToRead {
    project: WeakModuleProject,
    subject: Option<String>,
    author: Participant,
    item: String,
    page: PullRef,
}

/// Says whether each Question's page is private, and posts each answer
/// the Tasks ask to, once at most: it is acked before it goes, so an
/// engine that stops while it posts does not post it again as it starts;
/// the Person posts it again from its card.
pub async fn follow(mut heard: Listener, gh: PathBuf) {
    // Questions on a page come at a Person's pace: one more than this
    // waiting is said nothing of, and its card shows no mark.
    let (to_read, wanted) = mpsc::channel(READS);
    tokio::spawn(reads(wanted, gh.clone()));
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
        let (subject, author) = (event.subject.clone(), event.author);
        if event.kind == "question.asked" {
            if let Some((item, page)) = asked(&event) {
                let read = ToRead {
                    project: project.downgrade(),
                    subject,
                    author,
                    item,
                    page,
                };
                let _ = to_read.try_send(read);
            }
            continue;
        }
        if let Some(fact) = posted(&gh, &event).await {
            say(&project, subject, author, fact).await;
        }
    }
}

/// The Question `event` asks and its page, if it names one.
fn asked(event: &Event) -> Option<(String, PullRef)> {
    let asked = Asked::deserialize(&event.payload).ok()?;
    Some((asked.item, banda_forge::parse_page(&asked.on?)?))
}

/// Says `page.read` of each Question `wanted`, one after another; one
/// GitHub does not say is said nothing of, and read again for the next.
async fn reads(mut wanted: mpsc::Receiver<ToRead>, gh: PathBuf) {
    let mut known = HashMap::<(String, String), (bool, Instant)>::new();
    while let Some(read) = wanted.recv().await {
        let Some(project) = read.project.upgrade() else {
            continue;
        };
        let page = &read.page;
        let repository = (page.host.to_lowercase(), page.repo.to_lowercase());
        let is = match known.get(&repository) {
            Some((is, at)) if at.elapsed() < HOLDS => *is,
            _ => {
                let Some(is) = private(&gh, page).await else {
                    continue;
                };
                known.insert(repository, (is, Instant::now()));
                is
            }
        };
        let said = Fact::PageRead(PageRead {
            item: read.item,
            private: is,
        });
        say(&project, read.subject, read.author, said).await;
    }
}

/// Whether `page`'s repository is private, as GitHub says.
async fn private(gh: &Path, page: &PullRef) -> Option<bool> {
    let (owner, name) = github::owner_and_name(&page.repo)?;
    let query =
        format!("query {{ repository(owner: \"{owner}\", name: \"{name}\") {{ isPrivate }} }}");
    let answer = github::ask(gh, &page.host, &query).await.ok()?;
    answer["data"]["repository"]["isPrivate"].as_bool()
}

/// Says `fact` of the Task `subject`, as `author` asked it.
async fn say(project: &ModuleProject, subject: Option<String>, author: Participant, fact: Fact) {
    let told = project.write(move |tx| {
        fact.emit(tx, subject.as_deref(), author)?;
        Ok(())
    });
    if let Err(error) = told.await {
        tracing::warn!(%error, "pulls could not say what it read or posted");
    }
}

/// How the post `event` asks for went: nothing for one not the Person's.
async fn posted(gh: &Path, event: &Event) -> Option<Fact> {
    // Only the Person's own gesture posts as them (ADR 0083).
    let Participant::Person(_) = event.author else {
        return None;
    };
    let posting = Posting::deserialize(&event.payload).ok()?;
    let posted = match banda_forge::parse_page(&posting.page) {
        Some(page) => post(gh, &page, &posting.words).await,
        None => Err(Missed::Failed(
            "Its page is no pull request's or issue's.".into(),
        )),
    };
    Some(match posted {
        Ok(url) => Fact::AnswerPosted(AnswerPosted {
            item: posting.item,
            url,
        }),
        Err(missed) => Fact::AnswerUnposted(AnswerUnposted {
            item: posting.item,
            why: why(&missed),
        }),
    })
}

/// Why an answer was not posted, in the Person's words: a post's own,
/// where `Missed::words` says a read's.
fn why(missed: &Missed) -> String {
    match missed {
        Missed::NoGh => "Banda posts with the GitHub CLI, gh, which is not installed.".into(),
        Missed::SignedOut => {
            "GitHub took no sign-in from Banda on this machine: none, or one expired.".into()
        }
        Missed::Locked => "Your GitHub sign-in is in this machine's keyring, which is \
                           locked: unlock it, then post again."
            .into(),
        Missed::Unread => "Banda could not read your GitHub sign-in on this machine.".into(),
        Missed::RateLimited => "GitHub asks Banda to wait before posting again.".into(),
        Missed::Failed(words) => words.clone(),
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
    let answer = github::ask(gh, &page.host, &steps::comment(&quoted(id), words)).await?;
    github::took(&answer)?;
    let url = answer["data"]["addComment"]["commentEdge"]["node"]["url"].as_str();
    Ok(url.map_or_else(|| page.url(), str::to_owned))
}

#[cfg(test)]
mod tests {
    use super::why;
    use crate::github::unsigned;
    use std::collections::BTreeSet;
    use std::io::{Error, ErrorKind};

    /// Each case gh's sign-in gives no token in, by the kind of
    /// `banda_system::gh::token`'s error, reaches the Person in words of its
    /// own, a read's and a post's, none the same: a locked keyring is
    /// unlocked, not signed in to again (#4396).
    #[test]
    fn each_case_of_no_sign_in_has_words_of_its_own() {
        let said = [
            Error::from(ErrorKind::NotFound),
            Error::from(ErrorKind::PermissionDenied),
            Error::other("the keyring took too long to answer"),
        ]
        .map(unsigned)
        .map(|missed| (missed.words(), why(&missed)));
        let all: BTreeSet<&String> = said.iter().flat_map(|(read, post)| [read, post]).collect();
        assert_eq!(all.len(), 6, "{said:#?}");
        let [out, locked, _] = &said;
        assert!(out.0.contains("gh auth login"));
        for words in [&locked.0, &locked.1] {
            assert!(words.contains("keyring, which is locked") && words.contains("unlock it"));
            assert!(!words.contains("gh auth login"));
        }
    }
}
