//! An Agent asks its Person to decide (ADR 0191): a Question that says
//! what it is about, and waits past the turn that asked.
//!
//! - The Agent calls `ask` with a title, what it is about and the answers.
//!   What it is about is required: it is written for a Person who read
//!   nothing else of the Task, as markdown a reply is drawn with.
//! - Its Task asks one Question, as an App asks (`asks.rs`): a form of
//!   one choice, with the Person's own words beside it. No Harness waits
//!   for it, so the end of the turn and a restart of the engine leave it
//!   open, and the Task takes other turns while it waits.
//! - The Person's answer ([`decided`]) is told to the Task's Agent as
//!   their message, which starts its next turn.
//! - Its Agent takes back one that needs no answer any more ([`unask`]),
//!   as when a plan its Person approved answers it: it closes, and is
//!   never recorded as the Person's answer (ADR 0191, decision 5).
//!
//! A Harness's own questions and permissions are not these: they are held
//! by the Harness's wait (`questions.rs`, `live.rs`), and say nothing of
//! what they are about.

use crate::asks::{self, Ask};
use crate::decisions;
use crate::model::{
    Asking, Body, Field, FieldValue, Input, ItemId, OptionChoice, ThreadId, Values,
};
use crate::questions;
use crate::rules::message::own_thread;
use crate::rules::title::a_line;
use crate::store;
use banda_kernel::{Error, Participant, Refusal, Tx};
use schemars::JsonSchema;
use serde::Deserialize;
use ts_rs::TS;

/// Who asks such a Question: this module, which tells the answer.
pub(crate) const APP: &str = "agents.asks";

/// Whether a Question of `app` was asked with `ask`: the one Banda tells
/// the answer of, and another Task points at.
pub(crate) fn asked_with_ask(app: Option<&str>) -> bool {
    app == Some(APP)
}
/// The answers of its form: the Person's, and none.
const SUBMIT: &str = "accept";
const SKIP: &str = "decline";
/// The form's field of the answers, and of the Person's own words.
const ANSWER: &str = "answer";
const OWN: &str = "answer_custom";

/// How long what it is about may be, in characters, and what an answer
/// looks like: a long reply's.
const LONG: usize = 20_000;
/// How long an answer's quiet line may be.
const NOTE: usize = 200;
/// How long an answer's name may be, and how many answers it offers: the
/// keys 1–9 pick them, and the Person's own words take the next.
const NAME: usize = 80;
const FEWEST: usize = 2;
const MOST: usize = 8;
/// How long the Person's own words may be.
const WORDS: u32 = 4_000;

/// What the Agent is told as it asked.
pub const ASKED: &str = "Your Person sees the Question in your Task, wherever they look. \
     End your turn now: it stays open past it, and their answer comes to you as a message \
     that starts your next turn. Say nothing of it again in your reply. If it needs no answer \
     any more, take it back with `banda unask`.";

/// A decision an Agent asks its Person for.
#[derive(Deserialize, TS, JsonSchema)]
#[ts(export_to = "agents/")]
pub struct AskPerson {
    /// The Task that asks, if a Person asks: an Agent's is its own.
    pub task: Option<ThreadId>,
    /// The question, in one line.
    pub title: String,
    /// What it is about, for one who read nothing of your Task: what is
    /// decided, what each answer leads to. Markdown: a table, a picture by
    /// its path, a `mermaid` block.
    pub about: String,
    /// Two to eight answers. Your Person may always answer in their own
    /// words.
    pub choices: Vec<AskChoice>,
    /// Its PR's or issue's page.
    #[ts(optional)]
    pub on: Option<String>,
}

/// One answer an Agent offers.
#[derive(Deserialize, TS, JsonSchema)]
#[ts(export_to = "agents/")]
pub struct AskChoice {
    /// Its name, a few words.
    pub name: String,
    /// One line under it: what it leads to.
    pub note: Option<String>,
    /// What it looks like, in markdown: a mock's picture, a table.
    pub preview: Option<String>,
    /// The one you would choose; at most one.
    #[serde(default)]
    pub pick: bool,
}

/// Asks the Person of `author`'s own Task to decide: an Agent's Question
/// is its own Task's, whatever it names, as only the Task that knows asks
/// (ADR 0191, decision 1). A Person names the Task they ask for.
///
/// Asked `on` what was answered before in the Project, it is asked all
/// the same, and says that answer: the latest stands (#3445).
pub fn ask(tx: &mut Tx<'_>, author: Participant, ask: AskPerson) -> Result<String, Error> {
    let thread = match (author, ask.task) {
        (Participant::Agent(agent), _) => own_thread(store::thread_of(tx.sql(), agent)?)?,
        (Participant::Person(_) | Participant::Machine(_), Some(task)) => task,
        (Participant::Person(_) | Participant::Machine(_), None) => {
            return Err(Refusal::invalid("Name the Task that asks.").into());
        }
    };
    if store::thread(tx.sql(), thread)?.is_none() {
        return Err(Refusal::not_found(format!("There is no Task {thread}.")).into());
    }
    let title = a_line(&ask.title, asks::TITLE, "question")?.to_owned();
    let about = text(&ask.about, LONG, "What it is about")?.ok_or_else(|| {
        Refusal::invalid(
            "Say what it is about: what your Person needs to know to decide, as if they had \
             read nothing else of your Task.",
        )
    })?;
    if !(FEWEST..=MOST).contains(&ask.choices.len()) {
        return Err(Refusal::invalid(format!("Offer {FEWEST} to {MOST} answers.")).into());
    }
    if ask.choices.iter().filter(|choice| choice.pick).count() > 1 {
        return Err(Refusal::invalid("Only one answer is your pick.").into());
    }
    let on = ask.on.as_deref().map(decisions::subject).transpose()?;
    let before = (on
        .as_deref()
        .map(|on| decisions::answered_before(tx.sql(), on)))
    .transpose()?
    .flatten();
    // Its place names an answer: the names are the Agent's words, and
    // may change in none of what the Thread keeps.
    let place = |at: usize| (at + 1).to_string();
    let pick = ask.choices.iter().position(|choice| choice.pick).map(place);
    let mut rows: Vec<OptionChoice> = Vec::new();
    for (at, choice) in ask.choices.into_iter().enumerate() {
        let name = a_line(&choice.name, NAME, "name of an answer")?.to_owned();
        if rows.iter().any(|row| row.name == name) {
            return Err(Refusal::invalid(format!("\"{name}\" is offered twice.")).into());
        }
        let note = line(choice.note.as_deref(), NOTE, "note of an answer")?;
        let preview = match choice.preview.as_deref() {
            Some(preview) => text(preview, LONG, "What an answer looks like")?,
            None => None,
        };
        rows.push(OptionChoice {
            value: place(at),
            name,
            description: note,
            preview,
        });
    }
    let turn = asks::turn_of(tx.sql(), thread)?
        .ok_or_else(|| Refusal::conflict("The Task has had no turn yet."))?;
    let answers = Field {
        id: ANSWER.to_owned(),
        // The Question's title asks already: the form's one field has no
        // label of its own.
        title: String::new(),
        description: None,
        required: true,
        secret: false,
        input: Input::Choice {
            choices: rows,
            default: pick,
        },
        other: Some(OWN.to_owned()),
    };
    let own = Field {
        id: OWN.to_owned(),
        title: "Other".to_owned(),
        description: None,
        required: false,
        secret: false,
        input: Input::Text {
            default: None,
            shortest: None,
            longest: Some(WORDS),
            format: None,
        },
        other: None,
    };
    let question = Ask {
        title,
        choices: vec![
            asks::answer(SUBMIT, "Submit", true, false),
            asks::answer(SKIP, "Skip", false, false),
        ],
        form: Some(vec![answers, own]),
        about: Some(about),
        on,
        ..Ask::default()
    };
    asks::write(
        tx,
        author,
        (thread, turn, ItemId::new()),
        question,
        APP.to_owned(),
    )?;
    Ok(match before {
        Some(before) => format!("{before} {ASKED}"),
        None => ASKED.to_owned(),
    })
}

/// Which of its open Questions an Agent takes back.
#[derive(Deserialize, TS, JsonSchema)]
#[ts(export_to = "agents/")]
pub struct Unask {
    /// The Question, by its entry, when your Task has several open.
    #[ts(optional)]
    pub question: Option<ItemId>,
    /// Why it needs no answer any more, in one line: kept with the
    /// Question, for your Person to read beside it.
    #[ts(optional)]
    pub why: Option<String>,
}

/// Takes back an open Question that `author`'s own Task asked with `ask`:
/// the asker's alone, as only the one that asked knows it needs no answer.
/// A Person has no Task of their own, so none is theirs to take back: they
/// skip one, with the door every answer has.
pub fn unask(tx: &mut Tx<'_>, author: Participant, unask: Unask) -> Result<String, Error> {
    let why = line(unask.why.as_deref(), NOTE, "why")?;
    let own = match author {
        Participant::Agent(agent) => store::thread_of(tx.sql(), agent)?,
        Participant::Person(_) | Participant::Machine(_) => None,
    };
    let asked = own.map(|task| store::asking_rows(tx.sql(), task));
    let mut open = Vec::new();
    for (asking, _) in asked.transpose()?.unwrap_or_default() {
        // One a Person asked for the Task is theirs.
        if matches!(
            who_asked(tx.sql(), asking.item)?,
            Some(Participant::Agent(_))
        ) {
            open.push(asking);
        }
    }
    let named = match unask.question {
        Some(item) => open.iter().find(|asking| asking.item == item),
        None if open.len() > 1 => {
            let each = open
                .iter()
                .map(|one| format!("\"{}\" ({})", one.title, one.item));
            return Err(Refusal::conflict(format!(
                "Your Task has {} Questions open, so name one: {}.",
                open.len(),
                each.collect::<Vec<_>>().join(", ")
            ))
            .into());
        }
        None => open.first(),
    };
    let Some(Asking { item, title, .. }) = named else {
        return Err(Refusal::not_found(
            "Your Task has no such Question open: it was answered or taken back, or it was not \
             asked with `ask`.",
        )
        .into());
    };
    questions::withdrawn(tx, author, *item, why)?;
    Ok(format!(
        "Taken back: \"{title}\". Your Person sees it is no longer asked."
    ))
}

/// Who asked the Question `item` with `ask`; none for any other entry.
fn who_asked(sql: &rusqlite::Connection, item: ItemId) -> Result<Option<Participant>, Error> {
    Ok(store::item(sql, item)?.and_then(|(_, item)| {
        let ours =
            matches!(&item.body, Body::Question { app, .. } if asked_with_ask(app.as_deref()));
        ours.then_some(item.author)
    }))
}

/// Whether `thread`'s Agent asks its Person other than with `ask`: a
/// Question of those open is neither one of these, which holds no turn so
/// that the Task takes others while it waits, nor Banda's own for a held
/// message.
pub fn asks_otherwise(sql: &rusqlite::Connection, thread: ThreadId) -> Result<bool, Error> {
    let rows = store::asking_rows(sql, thread)?;
    Ok(rows
        .iter()
        .any(|(asking, _)| asking.held.is_none() && !asking.ask))
}

/// `given` as one line, trimmed, or none when it is blank or not given.
fn line(given: Option<&str>, most: usize, what: &str) -> Result<Option<String>, Refusal> {
    let given = given.map(str::trim).filter(|given| !given.is_empty());
    Ok(given
        .map(|given| a_line(given, most, what))
        .transpose()?
        .map(str::to_owned))
}

/// `given` trimmed, or none when it is blank; why a `what` is too long.
fn text(given: &str, most: usize, what: &str) -> Result<Option<String>, Refusal> {
    let given = given.trim();
    if given.chars().count() > most {
        return Err(Refusal::invalid(format!(
            "{what} is at most {most} characters."
        )));
    }
    Ok((!given.is_empty()).then(|| given.to_owned()))
}

/// The Person answered `item`, a Question of `asker`'s: when it is one its
/// Agent asked with `ask`, the Agent is told, as their message, what they
/// chose and what they wrote in their own words, or that they skipped it.
pub fn decided(
    tx: &mut Tx<'_>,
    author: Participant,
    item: ItemId,
    (asker, body): &(ThreadId, Body),
) -> Result<(), Error> {
    let Body::Question {
        app: Some(app),
        title,
        form: Some(form),
        answer: Some(answer),
        values,
        ..
    } = body
    else {
        return Ok(());
    };
    if app != APP {
        return Ok(());
    }
    let says = says(title, form, answer, values.as_ref());
    asks::told(tx, author, *asker, Some(item), says)
}

/// What the Person answered such a Question: the answer they chose, by
/// its name, and their own words; neither when they skipped it.
pub(crate) fn chosen<'a>(
    form: &'a [Field],
    answer: &str,
    values: Option<&'a Values>,
) -> (Option<&'a str>, Option<&'a str>) {
    if answer != SUBMIT {
        return (None, None);
    }
    let filled = |id: &str| match values.and_then(|values| values.get(id)) {
        Some(FieldValue::Text(text)) => Some(text.trim()).filter(|text| !text.is_empty()),
        _ => None,
    };
    let chosen = filled(ANSWER).map(|value| {
        let row = rows(form).and_then(|(rows, _)| rows.iter().find(|row| row.value == value));
        row.map_or(value, |row| row.name.as_str())
    });
    (chosen, filled(OWN))
}

/// The Person's answer to such a Question, as a page of a Task's entries
/// says it.
pub(crate) fn said(form: &[Field], answer: &str, values: Option<&Values>) -> String {
    match chosen(form, answer, values) {
        (Some(chosen), Some(own)) => format!("{chosen}. They added: {own}"),
        (Some(chosen), None) => chosen.to_owned(),
        (None, Some(own)) => format!("in their own words: {own}"),
        (None, None) => "skipped".to_owned(),
    }
}

/// What a Question asked with `ask` offers: each answer by its name, and
/// the one its Agent would choose.
pub(crate) struct Offered {
    pub answers: Vec<String>,
    pub pick: Option<String>,
}

/// What the Question of `app` with this `form` offers; none for one that
/// was not asked with `ask`.
pub(crate) fn offered(app: Option<&str>, form: &[Field]) -> Option<Offered> {
    if !asked_with_ask(app) {
        return None;
    }
    let (rows, pick) = rows(form)?;
    let pick = rows.iter().find(|row| Some(&row.value) == pick);
    Some(Offered {
        answers: rows.iter().map(|row| row.name.clone()).collect(),
        pick: pick.map(|row| row.name.clone()),
    })
}

/// The answers such a Question's form offers, and the place of the pick.
fn rows(form: &[Field]) -> Option<(&[OptionChoice], Option<&String>)> {
    match &form.iter().find(|field| field.id == ANSWER)?.input {
        Input::Choice { choices, default } => Some((choices, default.as_ref())),
        _ => None,
    }
}

/// What the Agent is told of an answer to the Question `title`.
fn says(title: &str, form: &[Field], answer: &str, values: Option<&Values>) -> String {
    let (chosen, own) = chosen(form, answer, values);
    answered(title, chosen, own).unwrap_or_else(|| {
        format!(
            "Your Person skipped \"{title}\" and chose none of its answers: go on as you judge \
             best, or ask them another way."
        )
    })
}

/// How the Person answered the Question `title`, as an Agent is told it,
/// by the answer they chose and their own words; none when they skipped
/// it.
pub(crate) fn answered(title: &str, chosen: Option<&str>, own: Option<&str>) -> Option<String> {
    Some(match (chosen, own) {
        (Some(chosen), Some(own)) => {
            format!("Your Person answered \"{title}\": {chosen}. They added: {own}")
        }
        (Some(chosen), None) => format!("Your Person answered \"{title}\": {chosen}."),
        (None, Some(own)) => format!("Your Person answered \"{title}\" in their own words: {own}"),
        (None, None) => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn form() -> Vec<Field> {
        let row = |value: &str, name: &str| OptionChoice {
            value: value.to_owned(),
            name: name.to_owned(),
            description: None,
            preview: None,
        };
        vec![Field {
            id: ANSWER.to_owned(),
            title: String::new(),
            description: None,
            required: true,
            secret: false,
            input: Input::Choice {
                choices: vec![row("1", "Two plans"), row("2", "Three columns")],
                default: None,
            },
            other: Some(OWN.to_owned()),
        }]
    }

    fn values(given: &[(&str, &str)]) -> Values {
        given
            .iter()
            .map(|(id, text)| ((*id).to_owned(), FieldValue::Text((*text).to_owned())))
            .collect()
    }

    #[test]
    fn the_agent_is_told_the_answer_by_its_name_and_the_persons_own_words() {
        let chose = values(&[(ANSWER, "2")]);
        assert_eq!(
            says("Which layout?", &form(), SUBMIT, Some(&chose)),
            "Your Person answered \"Which layout?\": Three columns."
        );
        let both = values(&[(ANSWER, "1"), (OWN, "but keep the old copy")]);
        assert_eq!(
            says("Which layout?", &form(), SUBMIT, Some(&both)),
            "Your Person answered \"Which layout?\": Two plans. They added: but keep the old copy"
        );
        let own = values(&[(OWN, "neither, a slider")]);
        assert_eq!(
            says("Which layout?", &form(), SUBMIT, Some(&own)),
            "Your Person answered \"Which layout?\" in their own words: neither, a slider"
        );
    }

    #[test]
    fn a_skipped_question_is_told_as_skipped() {
        let told = says("Which layout?", &form(), SKIP, None);
        assert!(told.starts_with("Your Person skipped \"Which layout?\""));
    }

    #[test]
    fn what_it_is_about_is_trimmed_and_blank_is_none() {
        assert_eq!(
            text("  two lines\nof it  ", 100, "It").unwrap().as_deref(),
            Some("two lines\nof it")
        );
        assert_eq!(text(" \n ", 100, "It").unwrap(), None);
        assert_eq!(
            text("four", 3, "What it is about").unwrap_err().message,
            "What it is about is at most 3 characters."
        );
    }
}
