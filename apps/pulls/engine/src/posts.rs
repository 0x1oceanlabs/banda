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

mod recovery;

use crate::fact::{AnswerPosted, AnswerUnposted, Fact, PageRead};
use crate::github::{self, Missed};
use crate::model::PullRef;
use crate::steps::{self, quoted};
use banda_kernel::{
    Error, Event, Listener, ModuleProject, Participant, Refusal, Tx, WeakModuleProject,
};
use serde::Deserialize;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::mpsc;

/// The name of its listener of the Tasks' Questions on a page.
const POSTS: &str = "posts";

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
    attempt: Option<String>,
    page: String,
    words: String,
}

impl Posting {
    /// Only the Person's own gesture posts as them (ADR 0083).
    fn of(event: &Event) -> Option<Self> {
        if event.kind != "question.posting" || !matches!(event.author, Participant::Person(_)) {
            return None;
        }
        Self::deserialize(&event.payload).ok()
    }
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

/// The one listener that posts answers. Recover the previous run before
/// the first queued request can take its slot.
pub async fn start(project: &ModuleProject, gh: PathBuf) -> Result<(), Error> {
    let recovery = recovery::read(project).await?;
    let heard = project.listen(POSTS, project.hears(POSTS)?).await?;
    tokio::spawn(async move {
        if let Err(error) = follow(heard, gh, recovery).await {
            tracing::warn!(%error, "pulls stopped hearing what to post");
        }
    });
    Ok(())
}

async fn follow(
    mut heard: Listener,
    gh: PathBuf,
    recovery: recovery::Recovery,
) -> Result<(), Error> {
    // The first scan of an older Project can take time. Only this
    // listener waits for it, so the Person can already open the Project.
    recovery.settle(&heard).await?;
    let (to_read, wanted) = mpsc::channel(READS);
    tokio::spawn(reads(wanted, gh.clone()));
    while let Some(event) = heard.next().await? {
        let Some(project) = heard.project() else {
            break;
        };
        let post = Posting::of(&event);
        let seq = event.seq;
        let sending = post.is_some();
        let ack = heard.ack(&event);
        let project = save(project, move |tx| {
            tx.ack(&ack)?;
            if sending {
                move_slot(tx, None, Some(seq))?;
            }
            Ok(())
        })
        .await?;

        let (subject, author) = (event.subject.clone(), event.author);
        if let Some(post) = post {
            // Hold the Project through this one GitHub call and its
            // result. Only the local write can run again.
            let fact = posted(&gh, post).await;
            save(project, move |tx| {
                tx.say(&fact, subject.as_deref(), author)?;
                move_slot(tx, Some(seq), None)
            })
            .await?;
        } else if event.kind == "question.asked"
            && let Some((item, page)) = asked(&event)
        {
            let _ = to_read.try_send(ToRead {
                project: project.downgrade(),
                subject,
                author,
                item,
                page,
            });
        }
    }
    Ok(())
}

/// One sender. A mismatch rolls back the ack or the outcome with it.
fn move_slot(tx: &mut Tx<'_>, from: Option<i64>, to: Option<i64>) -> Result<(), Error> {
    let rows = tx.sql().execute(
        "UPDATE pulls_posts SET sending = ?2 WHERE sending IS ?1",
        [from, to],
    )?;
    if rows != 1 {
        return Err(Refusal::conflict("The post in progress changed.").into());
    }
    Ok(())
}

/// Keep the Project open between the ack and the outcome. Let it close
/// while waiting to retry a local write, so recovery can take over.
async fn save(
    mut project: ModuleProject,
    change: impl Fn(&mut Tx<'_>) -> Result<(), Error> + Send + Sync + 'static,
) -> Result<ModuleProject, Error> {
    let change = Arc::new(change);
    loop {
        let write = change.clone();
        match project.write(move |tx| write(tx)).await {
            Ok(()) => return Ok(project),
            Err(error @ (Error::Database(_) | Error::Io(_))) => {
                tracing::warn!(%error, "retrying a local post write");
                let weak = project.downgrade();
                drop(project);
                tokio::time::sleep(Duration::from_secs(1)).await;
                project = weak.upgrade().ok_or(Error::Closed)?;
            }
            Err(error) => return Err(error),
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
        tx.say(&fact, subject.as_deref(), author)?;
        Ok(())
    });
    if let Err(error) = told.await {
        tracing::warn!(%error, "pulls could not say what it read");
    }
}

/// A failure looking up the page is definite. Only the mutation can
/// leave the Person unsure whether there is already a comment.
async fn posted(gh: &Path, post: Posting) -> Fact {
    let Posting {
        item,
        attempt,
        page,
        words,
    } = post;
    let result = match banda_forge::parse_page(&page) {
        Some(page) => comment(gh, &page, &words).await,
        None => Err(Missed::Refused(
            "Its page is no pull request's or issue's.".into(),
        )),
    };
    match result {
        Ok(url) => Fact::AnswerPosted(AnswerPosted { item, attempt, url }),
        Err(missed) => Fact::AnswerUnposted(AnswerUnposted {
            item,
            attempt,
            why: why(&missed),
            uncertain: Some(matches!(missed, Missed::Failed(_))),
        }),
    }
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
        Missed::Failed(words) | Missed::Refused(words) => words.clone(),
    }
}

/// Posts `words` as they are on `page`, a pull request's or an issue's,
/// as the Person. Only a failure after sending the mutation can mean
/// GitHub wrote the comment but lost its reply.
async fn comment(gh: &Path, page: &PullRef, words: &str) -> Result<String, Missed> {
    let gone = || Missed::Refused(format!("GitHub has no #{} in {}.", page.number, page.repo));
    let (owner, name) = github::owner_and_name(&page.repo).ok_or_else(gone)?;
    let ids = format!(
        "query {{ repository(owner: \"{owner}\", name: \"{name}\") {{ \
         issueOrPullRequest(number: {}) {{ ... on Issue {{ id }} ... on PullRequest {{ id }} }} }} }}",
        page.number
    );
    let ids = github::ask(gh, &page.host, &ids)
        .await
        .map_err(|error| match error {
            Missed::Failed(words) => Missed::Refused(words),
            other => other,
        })?;
    let id = ids["data"]["repository"]["issueOrPullRequest"]["id"]
        .as_str()
        .ok_or_else(gone)?;
    let answer = github::ask(gh, &page.host, &steps::comment(&quoted(id), words)).await?;
    if let Some(url) = answer["data"]["addComment"]["commentEdge"]["node"]["url"].as_str()
        && !url.is_empty()
    {
        return Ok(url.to_owned());
    }
    github::took(&answer)?;
    Err(Missed::Failed(
        "GitHub did not confirm the comment.".to_owned(),
    ))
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
