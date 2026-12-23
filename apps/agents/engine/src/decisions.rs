//! What the Person decided, read by any Task of the Project (#3445): each
//! Question an Agent asked with `ask` (`own_asks.rs`), open or answered,
//! read where its Task keeps it (ADR 0191, decision 4). No copy is kept
//! and no second table: an answer is read where it was given, and only
//! `questions.rs` and `asks.rs` write it.

use crate::model::{Body, ItemId, QuestionState, ThreadId};
use crate::own_asks::{self, Offered};
use crate::store;
use banda_kernel::{Error, Participant, Refusal};
use rusqlite::Connection;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// How many a page holds.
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
    /// An answer's `earlier`: the page before it, with the same `on` and
    /// `answered`.
    #[ts(optional)]
    #[serde(default)]
    pub before: Option<ItemId>,
}

/// A page of a Project's decisions, the latest asked first.
#[derive(Serialize, TS)]
#[ts(export_to = "agents/")]
pub struct Decisions {
    pub decisions: Vec<Decision>,
    /// More came before: what to pass as `before` to read them.
    #[ts(optional)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub earlier: Option<ItemId>,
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
    /// What it is about, in the asking Agent's words: only where `on`
    /// was asked for, as it is long. `read` has any, its `item` as `entry`.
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
}

/// A page of the Questions asked with `ask` in this Project; with `on`,
/// made whole by [`subject`], those that decide it; `answered`, only those
/// answered, the latest answered first; `before`, those after that one.
pub fn read(
    sql: &Connection,
    on: Option<&str>,
    answered: bool,
    before: Option<ItemId>,
) -> Result<Decisions, Error> {
    if let Some(before) = before
        && store::item(sql, before)?.is_none()
    {
        return Err(Refusal::not_found(
            "The Question `before` names is gone: read the latest again, with no `before`.",
        )
        .into());
    }
    read_most(sql, on, answered, before, MOST)
}

/// [`read`], at most `most` of them.
fn read_most(
    sql: &Connection,
    on: Option<&str>,
    answered: bool,
    before: Option<ItemId>,
    most: u32,
) -> Result<Decisions, Error> {
    // One past the page says whether more came before.
    let mut asked = store::asked_by(sql, own_asks::APP, on, answered, before, most + 1)?;
    let more = asked.len() > most as usize;
    asked.truncate(most as usize);
    let earlier = (asked.last().filter(|_| more)).map(|(_, _, item)| item.id);
    // A list is for finding one: what each is about would be most of it.
    let one_subject = on.is_some();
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
                about: about.filter(|_| one_subject),
                on,
                answers,
                pick,
                state,
                answer: chosen.map(str::to_owned),
                words: words.map(str::to_owned),
                by: answered_by,
                answered: answered_at,
                asked: item.at,
            })
        })
        .collect();
    Ok(Decisions { decisions, earlier })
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
    let Some(last) = read_most(sql, Some(on), true, None, 1)?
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
