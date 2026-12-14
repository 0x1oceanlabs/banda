//! What the Person decided, read by any Task of the Project (#3445): each
//! Question an Agent asked with `ask` (`own_asks.rs`), open or answered,
//! read where its Task keeps it (ADR 0191, decision 4). No copy is kept
//! and no second table: an answer is read where it was given, and only
//! `questions.rs` and `asks.rs` write it.

use crate::model::{Body, ItemId, QuestionState, ThreadId};
use crate::{own_asks, store};
use banda_kernel::{Error, Participant};
use rusqlite::Connection;
use serde::Serialize;
use ts_rs::TS;

/// How many it reads, the latest.
const MOST: u32 = 50;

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
    /// The answers it offered, by name.
    pub answers: Vec<String>,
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

/// Every Question asked with `ask` in this Project.
pub fn read(sql: &Connection) -> Result<Decisions, Error> {
    let asked = store::asked_by(sql, own_asks::APP, MOST)?;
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
                ..
            } = item.body
            else {
                return None;
            };
            let form = form.unwrap_or_default();
            let answers = (own_asks::rows(&form).unwrap_or_default().iter())
                .map(|row| row.name.clone())
                .collect();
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
                answers,
                state,
                answer: chosen.map(str::to_owned),
                words: words.map(str::to_owned),
                by: answered_by,
                answered: answered_at,
                asked: item.at,
            })
        })
        .collect();
    Ok(Decisions { decisions })
}
