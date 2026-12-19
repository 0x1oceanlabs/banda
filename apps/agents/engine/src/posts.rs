//! The Person's answer to their Agent's Question, posted as their comment
//! on the page it decides (#3445, #4297). The words are made here alone,
//! of the question and the answer and nothing else of the Task: not what
//! its Agent wrote it is about, nor the Task's title, which may hold what
//! is private. `pulls` hears `question.posting`, posts them as the Person
//! and says how it went, which the Question keeps.

use crate::model::{Body, Fact, Field, ItemId, ThreadId, Values};
use crate::{emit, own_asks, store};
use banda_kernel::{CommandId, Error, Event, Listener, Participant, Refusal, Tx};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Its listener, of what `pulls` says of each post.
pub const HEARD: &str = "posted";

/// The Person's answer, posted as their comment on the page its Question
/// decides (#4297): `pulls` posts it, and says how it went.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "state", rename_all = "snake_case")]
#[ts(export, export_to = "agents/")]
pub enum Posted {
    /// Asked, and not said yet.
    Posting {
        /// The command that asked to post. Absent on an older Question.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        attempt: Option<String>,
    },
    /// Posted, at `url`.
    Posted { url: String },
    /// No confirmation. Only an explicit refusal rules out a comment.
    NotPosted {
        why: String,
        /// Pass this back to `agents.post` to retry this attempt alone.
        #[serde(default = "legacy_attempt")]
        #[ts(optional)]
        attempt: Option<String>,
        /// Older records kept words alone and cannot rule out a post.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        uncertain: Option<bool>,
    },
}

/// One pre-upgrade outcome per Question. Its next attempt, like every
/// new one, is named by a command ID and cannot match this name.
fn legacy_attempt() -> Option<String> {
    Some("legacy".to_owned())
}

/// What `agents.post` is asked: the Question whose answer goes again.
#[derive(Deserialize, TS, JsonSchema)]
#[ts(export_to = "agents/")]
pub struct PostAgain {
    pub item: ItemId,
    /// The attempt the Person saw. Required if the comment may already exist.
    #[serde(default)]
    #[ts(optional)]
    pub attempt: Option<String>,
}

/// The words that go: the question in bold, the Person's answer as they
/// gave it, and where they gave it. The title is the Agent's, and goes
/// as `plain`.
pub fn words(title: &str, answer: &str) -> String {
    let title = plain(title);
    format!("**{title}**\n{answer}\n\n<sub>Answered in Banda.</sub>")
}

/// The Agent's `text` as it reads, with nothing in it that acts in the
/// Person's name (#4355): each ASCII mark is escaped, so no markup or
/// HTML works, and an empty comment follows each of `@#/-`, which GitHub
/// would still take into a mention or a reference past the escape, as
/// `#12`, `GH-12` or a page's address.
fn plain(text: &str) -> String {
    let mut plain = String::with_capacity(text.len() * 2);
    for mark in text.chars() {
        if mark.is_ascii_punctuation() {
            plain.push('\\');
        }
        plain.push(mark);
        if matches!(mark, '@' | '#' | '/' | '-') {
            plain.push_str("<!-- -->");
        }
    }
    plain
}

/// `name`, ended as a sentence: its own mark where it has one.
fn ended(name: &str) -> String {
    if name.ends_with(['.', '?', '!']) {
        name.to_owned()
    } else {
        format!("{name}.")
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
    answer_in(form, answer, values.as_ref(), plain)
}

/// The answer `answer` with `values` to such a Question's `form`, the
/// choice's name as `named` writes it: the name is the Agent's, and is
/// posted as `plain`; the Person's own words go as they wrote them.
fn answer_in(
    form: &[Field],
    answer: &str,
    values: Option<&Values>,
    named: fn(&str) -> String,
) -> Option<String> {
    let (chosen, own) = own_asks::chosen(form, answer, values);
    let chosen = chosen.map(|chosen| named(&ended(chosen)));
    match (chosen, own) {
        (Some(chosen), Some(own)) => Some(format!("{chosen} {own}")),
        (chosen, None) => chosen,
        (None, Some(own)) => Some(own.to_owned()),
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
    command: CommandId,
) -> Result<(), Error> {
    let Some(answer) = answer_of(body) else {
        return Ok(());
    };
    let attempt = Some(command.to_string());
    let fact = match body {
        Body::Question {
            app,
            title,
            on: Some(page),
            ..
        } if own_asks::asked_with_ask(app.as_deref()) => Fact::QuestionPosting {
            item,
            page: page.clone(),
            words: words(title, &answer),
            attempt: attempt.clone(),
        },
        _ => return Err(Refusal::invalid("This Question names no page to post on.").into()),
    };
    keep(tx, author, item, Kept::Posting(attempt))?;
    emit(tx, author, *thread, &fact)
}

/// Check the card and start the next attempt in the same transaction.
/// An old client that cannot name the attempt can retry a refusal only.
pub fn again(
    tx: &mut Tx<'_>,
    author: Participant,
    PostAgain {
        item,
        attempt: seen,
    }: PostAgain,
    command: CommandId,
) -> Result<(), Error> {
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
    if *answered_by != Some(author) {
        return Err(Refusal::forbidden("Only the one who answered posts their answer.").into());
    }
    match posted {
        Some(Posted::Posting { .. }) => {
            Err(Refusal::conflict("This answer is already being posted.").into())
        }
        Some(Posted::NotPosted {
            attempt, uncertain, ..
        }) => {
            if seen.is_none() && *uncertain != Some(false) {
                return Err(Refusal::conflict(
                    "Your comment may already be on GitHub. Update Banda to check before posting again, or pass the current attempt to agents.post.",
                ).into());
            }
            if seen.is_some() && &seen != attempt {
                return Err(Refusal::conflict(
                    "This answer has a newer attempt. Check its status before posting again.",
                )
                .into());
            }
            post(tx, author, item, &(thread, found.body), command)
        }
        Some(Posted::Posted { .. }) => Err(Refusal::conflict("Its answer is posted.").into()),
        None => Err(Refusal::invalid("Its answer was not posted.").into()),
    }
}

/// What the Question keeps of its page: how its answer's post stands, or
/// whether the page is private.
enum Kept {
    Posting(Option<String>),
    Outcome {
        attempt: Option<String>,
        now: Posted,
    },
    Private(bool),
}

/// Keeps `kept` on `item`'s Question, and says it to the window, but for
/// a post that goes, which the answer's own fact says.
fn keep(tx: &mut Tx<'_>, author: Participant, item: ItemId, kept: Kept) -> Result<(), Error> {
    let Some((thread, mut found)) = store::item(tx.sql(), item)? else {
        return Ok(());
    };
    let Body::Question {
        posted,
        private,
        answered_by,
        ..
    } = &mut found.body
    else {
        return Ok(());
    };
    let fact = match kept {
        Kept::Posting(attempt) => {
            *posted = Some(Posted::Posting { attempt });
            None
        }
        Kept::Outcome { attempt, now } => {
            let Some(Posted::Posting { attempt: waiting }) = posted else {
                return Ok(());
            };
            if *answered_by != Some(author) || *waiting != attempt {
                return Ok(());
            }
            *posted = Some(now.clone());
            Some(Fact::QuestionPosted { item, posted: now })
        }
        Kept::Private(is) => {
            *private = Some(is);
            Some(Fact::QuestionPrivate { item, private: is })
        }
    };
    store::set_body(tx.sql(), item, &found.body)?;
    match fact {
        Some(fact) => emit(tx, author, thread, &fact),
        None => Ok(()),
    }
}

/// `answer.posted`, `answer.unposted` or `page.read`, as `pulls` says it.
#[derive(Deserialize)]
struct Said {
    item: ItemId,
    attempt: Option<String>,
    uncertain: Option<bool>,
    url: Option<String>,
    why: Option<String>,
    private: Option<bool>,
}

/// Keeps what `pulls` says of each post, and of each page, on its
/// Question, once, as the fact is acked in the same transaction. One that
/// does not fit is skipped.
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
        // Never advance past a result that failed to reach its Question.
        loop {
            let Some(project) = heard.project() else {
                return;
            };
            let ack = heard.ack(&event);
            let event = event.clone();
            let done = project.write(move |tx| {
                tx.ack(&ack)?;
                said(tx, &event)
            });
            match done.await {
                Ok(()) => break,
                Err(Error::Closed) => return,
                Err(error @ (Error::Database(_) | Error::Io(_))) => {
                    tracing::warn!(%error, "retrying the Question's post result");
                }
                Err(error) => {
                    tracing::warn!(%error, "the Tasks could not keep the post result");
                    return;
                }
            }
            drop(project);
            tokio::time::sleep(std::time::Duration::from_secs(1)).await;
        }
    }
}

/// Keeps what `event` says of a post, or of a page, on its Question.
fn said(tx: &mut Tx<'_>, event: &Event) -> Result<(), Error> {
    let Ok(said) = Said::deserialize(&event.payload) else {
        return Ok(());
    };
    let attempt = said.attempt;
    let kept = match event.kind.as_str() {
        "answer.posted" => said.url.map(|url| Kept::Outcome {
            attempt,
            now: Posted::Posted { url },
        }),
        "answer.unposted" => said.why.map(|why| Kept::Outcome {
            now: Posted::NotPosted {
                why,
                attempt: attempt.clone().or_else(legacy_attempt),
                uncertain: said.uncertain,
            },
            attempt,
        }),
        "page.read" => said.private.map(Kept::Private),
        _ => None,
    };
    if let Some(kept) = kept {
        keep(tx, event.author, said.item, kept)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{Field, Values, answer_in, plain, words};
    use serde_json::{Value, json};

    /// Each answer as it reads, which the card shows before it goes, and
    /// the words it goes out in: written for the pane's `post-answer.test.ts`,
    /// which makes the answer too and is held equal to it (#4297).
    #[test]
    fn the_cards_words_are_the_engines() {
        let choices = json!([
            { "value": "1", "name": "One list" },
            { "value": "2", "name": "Two lists? Ask @octocat, see #12, GH-12, https://github.com/o/r/issues/4 and <b>o/r#3</b>" },
        ]);
        let form: Vec<Field> = serde_json::from_value(json!([{
            "id": "answer", "title": "Answer", "required": false, "secret": false,
            "input": { "kind": "choice", "choices": choices, "default": "1" },
            "other": "answer_custom",
        }]))
        .unwrap();
        let title = "Merge the *sidebar*'s lists, @org/team? [See](https://x.y) `#4`";
        let cases: Vec<Value> = [
            json!({ "answer": "1" }),
            json!({ "answer": "2" }),
            json!({ "answer": "1", "answer_custom": "  Keep two till the phone lands. " }),
            json!({ "answer_custom": "Neither, @octocat: *mine* as written." }),
            json!({}),
        ]
        .into_iter()
        .map(|values| {
            let read: Values = serde_json::from_value(values.clone()).unwrap();
            let answer = answer_in(&form, "accept", Some(&read), str::to_owned);
            let posted = answer_in(&form, "accept", Some(&read), plain);
            let words = posted.map(|posted| words(title, &posted));
            json!({ "title": title, "form": form, "values": values, "answer": answer, "words": words })
        })
        .collect();
        let written = serde_json::to_string_pretty(&cases).unwrap() + "\n";
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../pane/src/asking/post-answer.cases.json");
        if std::fs::read_to_string(&path).ok().as_deref() != Some(written.as_str()) {
            std::fs::write(&path, written).unwrap();
            panic!(
                "{} was stale: written; review it and run again",
                path.display()
            );
        }
    }
}
