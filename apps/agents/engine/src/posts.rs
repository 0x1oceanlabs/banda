//! The Person's answer to their Agent's Question, posted as their comment
//! on the page it decides (#3445, #4297). The words are made here alone,
//! of the question and the answer and nothing else of the Task: not what
//! its Agent wrote it is about, nor the Task's title, which may hold what
//! is private. `pulls` hears `question.posting`, posts them as the Person
//! and says how it went, which the Question keeps.

use crate::model::{Body, Fact, ItemId, Posted, ThreadId};
use crate::own_asks::{self, APP};
use crate::{emit, store};
use banda_kernel::{Error, Event, Listener, Participant, Refusal, Tx};
use schemars::JsonSchema;
use serde::Deserialize;
use ts_rs::TS;

/// Its listener, of what `pulls` says of each post.
pub const HEARD: &str = "posted";

/// What `agents.post` is asked: the Question whose answer goes again.
#[derive(Deserialize, TS, JsonSchema)]
#[ts(export_to = "agents/")]
pub struct PostAgain {
    pub item: ItemId,
}

/// The words that go: the question in bold, the Person's answer as they
/// gave it, and where they gave it. A title is one line already; its
/// stars are written as stars, so the bold holds.
pub fn words(title: &str, answer: &str) -> String {
    let title = title.replace('*', "\\*");
    format!("**{title}**\n{answer}\n\n<sub>Answered in Banda.</sub>")
}

/// `name`, ended as a sentence: its own mark where it has one.
fn ended(name: &str) -> String {
    match name.ends_with(['.', '?', '!']) {
        true => name.to_owned(),
        false => format!("{name}."),
    }
}

/// The Person's answer to such a Question, as it is posted: the answer
/// they chose, their own words as written, or both; none when they
/// skipped it.
fn answer_of(body: &Body) -> Option<String> {
    let Body::Question {
        form: Some(form),
        answer: Some(answer),
        values,
        ..
    } = body
    else {
        return None;
    };
    match own_asks::chosen(form, answer, values.as_ref()) {
        (Some(chosen), Some(own)) => Some(format!("{} {own}", ended(chosen))),
        (Some(chosen), None) => Some(ended(chosen)),
        (None, Some(own)) => Some(own.to_owned()),
        (None, None) => None,
    }
}

/// The Person answered `item` with its switch on, or asks again that it
/// go: its words go to `pulls` to post on the Question's page, and the
/// Question says it posts. Nothing for one they skipped; refused for a
/// Question that is no Agent's `ask` with a page.
pub fn post(
    tx: &mut Tx<'_>,
    author: Participant,
    item: ItemId,
    (thread, body): &(ThreadId, Body),
) -> Result<(), Error> {
    let Some(answer) = answer_of(body) else {
        return Ok(());
    };
    let Body::Question {
        app: Some(app),
        title,
        on: Some(page),
        ..
    } = body
    else {
        return Err(Refusal::invalid("This Question names no page to post on.").into());
    };
    if app != APP {
        return Err(Refusal::invalid("This Question names no page to post on.").into());
    }
    let fact = Fact::QuestionPosting {
        item,
        page: page.clone(),
        words: words(title, &answer),
    };
    keep(tx, author, *thread, item, Posted::Posting)?;
    emit(tx, author, *thread, &fact)
}

/// The Question `item`, answered with its switch on and not posted yet,
/// as its answer did not go or nothing came back of it: it goes again, as
/// its one who answered alone asks, under their own sign-in.
pub fn again(tx: &mut Tx<'_>, author: Participant, item: ItemId) -> Result<(), Error> {
    let (thread, found) = store::item(tx.sql(), item)?
        .ok_or_else(|| Refusal::not_found("There is no such Question."))?;
    let Body::Question {
        posted,
        answered_by,
        ..
    } = &found.body
    else {
        return Err(Refusal::not_found("There is no such Question.").into());
    };
    match posted {
        _ if *answered_by != Some(author) => {
            Err(Refusal::forbidden("Only the one who answered posts their answer.").into())
        }
        Some(Posted::NotPosted { .. } | Posted::Posting) => {
            post(tx, author, item, &(thread, found.body))
        }
        Some(Posted::Posted { .. }) => Err(Refusal::conflict("Its answer is posted.").into()),
        None => Err(Refusal::invalid("Its answer was not posted.").into()),
    }
}

/// Keeps how the post of `item`'s answer stands on its Question.
fn keep(
    tx: &mut Tx<'_>,
    author: Participant,
    thread: ThreadId,
    item: ItemId,
    now: Posted,
) -> Result<(), Error> {
    let Some((_, mut found)) = store::item(tx.sql(), item)? else {
        return Ok(());
    };
    let Body::Question { posted, .. } = &mut found.body else {
        return Ok(());
    };
    *posted = Some(now.clone());
    store::set_body(tx.sql(), item, &found.body)?;
    if now != Posted::Posting {
        emit(
            tx,
            author,
            thread,
            &Fact::QuestionPosted { item, posted: now },
        )?;
    }
    Ok(())
}

/// `answer.posted` or `answer.unposted`, as `pulls` says it.
#[derive(Deserialize)]
struct Said {
    item: ItemId,
    #[serde(default)]
    url: Option<String>,
    #[serde(default)]
    why: Option<String>,
}

/// Keeps what `pulls` says of each post on its Question, once, as the fact
/// is acked in the same transaction. One that does not fit is skipped.
pub async fn follow(mut heard: Listener) {
    loop {
        let event = match heard.next().await {
            Ok(Some(event)) => event,
            Ok(None) => return,
            Err(error) => {
                tracing::warn!(%error, "the Tasks stopped hearing what was posted");
                return;
            }
        };
        let Some(project) = heard.project() else {
            return;
        };
        let ack = heard.ack(&event);
        let done = project.write(move |tx| {
            tx.ack(&ack)?;
            said(tx, &event)
        });
        if let Err(error) = done.await {
            tracing::warn!(%error, "what was posted was not kept");
        }
    }
}

/// Keeps what `event` says of a post on its Question.
fn said(tx: &mut Tx<'_>, event: &Event) -> Result<(), Error> {
    let Ok(said) = serde_json::from_value::<Said>(event.payload.clone()) else {
        return Ok(());
    };
    let now = match (event.kind.as_str(), said.url, said.why) {
        ("answer.posted", Some(url), _) => Posted::Posted { url },
        ("answer.unposted", _, Some(why)) => Posted::NotPosted { why },
        _ => return Ok(()),
    };
    let Some((thread, _)) = store::item(tx.sql(), said.item)? else {
        return Ok(());
    };
    keep(tx, event.author, thread, said.item, now)
}
