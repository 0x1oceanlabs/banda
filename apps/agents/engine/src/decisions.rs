//! What the Person decided, read by any Task of the Project (#3445): each
//! Question an Agent asked with `ask` (`own_asks.rs`), open or answered,
//! read where its Task keeps it (ADR 0191, decision 4). No copy is kept
//! and no second table: an answer is read where it was given, and only
//! `questions.rs` and `asks.rs` write it; where it was posted, `posts.rs`
//! (#4297).

use crate::model::{Body, ItemId, Posted, QuestionState, ThreadId};
use crate::own_asks::{self, Offered};
use crate::store;
use banda_kernel::{Error, Participant, Refusal};
use rusqlite::Connection;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// How many it reads, the latest.
const MOST: u32 = 50;

/// Which decisions to read.
#[derive(Deserialize, TS, JsonSchema)]
#[ts(export_to = "agents/")]
pub struct DecisionsAsk {
    /// Only those on this pull request's or issue's page.
    #[ts(optional)]
    #[serde(default)]
    pub on: Option<String>,
    /// Only those answered, the latest answered first.
    #[ts(optional, as = "Option<bool>")]
    #[serde(default)]
    pub answered: bool,
}

/// The decisions of a Project, the latest asked first.
#[derive(Serialize, TS)]
#[ts(export_to = "agents/")]
pub struct Decisions {
    pub decisions: Vec<Decision>,
}

/// One Question an Agent asked its Person, and how it stands.
#[derive(Serialize, TS)]
#[ts(export_to = "agents/")]
pub struct Decision {
    /// The Task that asked, and its title.
    pub task: ThreadId,
    pub task_title: String,
    /// The Question, as `answer` names it.
    pub item: ItemId,
    pub title: String,
    /// What it is about, in the asking Agent's words.
    #[ts(optional)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub about: Option<String>,
    /// What it decides: a pull request's or an issue's page.
    #[ts(optional)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub on: Option<String>,
    /// The answers it offered, by name.
    pub answers: Vec<String>,
    /// The one its Agent would choose.
    #[ts(optional)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pick: Option<String>,
    /// Open, answered, or closed unanswered.
    pub state: QuestionState,
    /// The answer the Person chose, by its name.
    #[ts(optional)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub answer: Option<String>,
    /// What the Person wrote in their own words. Answered with neither,
    /// they skipped it.
    #[ts(optional)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub words: Option<String>,
    /// Who answered. One answered before Banda kept it says none.
    #[ts(optional)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub by: Option<Participant>,
    /// When it was answered, in milliseconds; none so too.
    #[ts(optional, type = "number")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub answered: Option<i64>,
    /// When it was asked, in milliseconds.
    #[ts(type = "number")]
    pub asked: i64,
    /// Where the answer went as the Person's comment on `on`, if they
    /// posted it (#4297).
    #[ts(optional)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub posted: Option<Posted>,
    /// Whether the page's repository is private, once `pulls` read it
    /// (#4297).
    #[ts(optional)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub private: Option<bool>,
}

/// Every Question asked with `ask` in this Project; with `on`, made whole
/// by [`subject`], those that decide it; `answered`, only those answered,
/// the latest answered first.
pub fn read(sql: &Connection, on: Option<&str>, answered: bool) -> Result<Decisions, Error> {
    read_most(sql, on, answered, MOST)
}

/// [`read`], the latest `most` of them.
fn read_most(
    sql: &Connection,
    on: Option<&str>,
    answered: bool,
    most: u32,
) -> Result<Decisions, Error> {
    let asked = store::asked_by(sql, own_asks::APP, on, answered, most)?;
    let decisions = (asked.into_iter())
        .filter_map(|(task, task_title, item)| {
            let Body::Question {
                title,
                form,
                state,
                answer,
                values,
                answered_by,
                answered_at,
                about,
                on,
                app,
                posted,
                private,
                ..
            } = item.body
            else {
                return None;
            };
            let form = form.unwrap_or_default();
            let Offered { answers, pick } = own_asks::offered(app.as_deref(), &form)?;
            let (chosen, words) = match answer.as_deref() {
                Some(answer) => own_asks::chosen(&form, answer, values.as_ref()),
                None => (None, None),
            };
            Some(Decision {
                task,
                task_title,
                item: item.id,
                title,
                about,
                on,
                answers,
                pick,
                state,
                answer: chosen.map(str::to_owned),
                words: words.map(str::to_owned),
                by: answered_by,
                answered: answered_at,
                posted,
                private,
                asked: item.at,
            })
        })
        .collect();
    Ok(Decisions { decisions })
}

/// What a decision is on, in its one form, `PullRef::url`: a pull
/// request's or an issue's page, which two Tasks write alike, an issue's
/// as a pull request's, which GitHub opens as the issue. A bare `#42`
/// names no repository, so it is refused.
pub fn subject(on: &str) -> Result<String, Refusal> {
    let page = banda_forge::parse_page(on).map(|subject| subject.url());
    page.ok_or_else(|| {
        Refusal::invalid(format!(
            "\"{}\" is no pull request's or issue's page: give its whole address, as \
             GitHub shows it.",
            on.trim()
        ))
    })
}

/// The latest answer the Person gave on `on` in this Project, by when
/// they gave it, as a line that tells it, or none: what an Agent that
/// asks again is told.
pub fn answered_before(sql: &Connection, on: &str) -> Result<Option<String>, Error> {
    let Some(last) = read_most(sql, Some(on), true, 1)?
        .decisions
        .into_iter()
        .next()
    else {
        return Ok(None);
    };
    let (title, task) = (&last.title, &last.task_title);
    let answer = own_asks::answered(title, last.answer.as_deref(), last.words.as_deref())
        .unwrap_or_else(|| format!("Your Person skipped \"{title}\"."));
    Ok(Some(format!(
        "Asked before in the Task \"{task}\": {answer} The latest answer stands."
    )))
}
