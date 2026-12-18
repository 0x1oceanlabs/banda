//! What an App asks the Person in a Task, and how the Task's Agent hears
//! what they chose. The road is two facts of the App's, about the Task,
//! and the App's `app.toml` and this module's name each other nowhere
//! else:
//!
//! - `<app>.asked` `{ thread, ask, title, note?, choices }`: the Task
//!   shows an ordinary Question, docked on the composer. `ask` is an ID
//!   the App makes, a UUID, and the Question's item takes it, so the App
//!   knows `question.answered { item, choice }` and `question.closed
//!   { item }` as its own by it.
//! - the Person answers (`agents.answer`, which needs `Decide`). No
//!   Harness waits for it: the App hears `question.answered`, and acts.
//! - `<app>.heard` `{ thread, ask, says }`, once the App acted, its
//!   author the Person who answered: `says` goes to the Agent as their
//!   message, which starts its next turn. So what the App did is in place
//!   before the Agent tries again.
//! - `<app>.unasked` `{ thread, ask }`: what the App asked of is gone
//!   before the Person answered, as a browser's tab that closed. Its
//!   Question closes unanswered, as a Harness's it took back does
//!   (`questions::withdrawn`), and the Task waits for the Person no more.
//!
//! The Question is asked in the turn that runs, or the latest: the Agent
//! ends its turn to wait, and the Question stays open past it
//! (`questions.rs`). A message the Person sends meanwhile answers it
//! nothing. What this module hears of which App, its `app.toml` declares
//! under [`HEARD`].

use crate::effects::Message;
use crate::model::{Body, Choice, Fact, Field, Item, ItemId, QuestionState, ThreadId, TurnId};
use crate::rules::title::a_line;
use crate::{emit, queue, store};
use banda_kernel::{Error, Event, Listener, Participant, Refusal, Tx};
use serde::Deserialize;

/// Its listener, of the Apps' `asked` and `heard`.
pub const HEARD: &str = "app-asks";

/// How long a Question's title and its quiet line may be, in characters,
/// and each answer's name; and how many answers it offers at most, which
/// the keys 1–9 pick.
pub(crate) const TITLE: usize = 200;
const NOTE: usize = 300;
const NAME: usize = 40;
const CHOICES: usize = 9;
/// How long what the Agent is told may be.
const SAYS: usize = 500;

/// `<app>.asked`, as its App says it.
#[derive(Deserialize)]
struct Asked {
    thread: ThreadId,
    ask: ItemId,
    title: String,
    #[serde(default)]
    note: Option<String>,
    choices: Vec<Choice>,
}

/// `<app>.unasked`, as its App says it.
#[derive(Deserialize)]
struct Unasked {
    thread: ThreadId,
    ask: ItemId,
}

/// `<app>.heard`, as its App says it.
#[derive(Deserialize)]
struct Heard {
    thread: ThreadId,
    ask: ItemId,
    says: String,
}

/// Asks each Question an App asks, and tells the Agent what each `heard`
/// says, one at a time, until the Project is gone: once, as the fact is
/// acked in the same transaction. One that does not fit is skipped.
pub async fn follow(mut heard: Listener) {
    loop {
        let event = match heard.next().await {
            Ok(Some(event)) => event,
            Ok(None) => return,
            Err(error) => {
                tracing::warn!(%error, "the Tasks stopped hearing what the Apps ask");
                return;
            }
        };
        let Some(project) = heard.project() else {
            return;
        };
        let ack = heard.ack(&event);
        let done = project.write(move |tx| {
            tx.ack(&ack)?;
            let skipped = if event.kind == format!("{}.asked", event.module) {
                ask(tx, &event)?
            } else if event.kind == format!("{}.unasked", event.module) {
                unask(tx, &event)?
            } else {
                tell(tx, &event)?
            };
            if let Some(why) = skipped {
                tracing::warn!(app = %event.module, kind = %event.kind, why, "an App's ask was skipped");
            }
            Ok(())
        });
        if let Err(error) = done.await {
            tracing::warn!(%error, "an App's ask was not written");
        }
    }
}

/// Writes the Question `event` asks, and its fact; or says why not, and
/// writes nothing.
fn ask(tx: &mut Tx<'_>, event: &Event) -> Result<Option<&'static str>, Error> {
    let Ok(asked) = serde_json::from_value::<Asked>(event.payload.clone()) else {
        return Ok(Some("it does not read"));
    };
    let Ok(title) = a_line(&asked.title, TITLE, "title") else {
        return Ok(Some("its title is not one short line"));
    };
    let note = match asked.note.as_deref().map(|n| a_line(n, NOTE, "note")) {
        Some(Ok(note)) => Some(note.to_owned()),
        Some(Err(_)) => return Ok(Some("its note is not one short line")),
        None => None,
    };
    let named = |choice: &Choice| a_line(&choice.name, NAME, "answer").is_ok();
    let own = |(at, choice): (usize, &Choice)| {
        !choice.id.is_empty() && asked.choices[..at].iter().all(|c| c.id != choice.id)
    };
    if asked.choices.is_empty()
        || asked.choices.len() > CHOICES
        || !asked.choices.iter().all(named)
        || !asked.choices.iter().enumerate().all(own)
    {
        return Ok(Some("its answers are none, too many, unnamed or twice"));
    }
    let Asked { thread, ask, .. } = asked;
    if store::thread(tx.sql(), thread)?.is_none() {
        return Ok(Some("there is no such Task"));
    }
    if store::item(tx.sql(), ask)?.is_some() {
        return Ok(Some("its ID names an entry already"));
    }
    let Some(turn) = turn_of(tx.sql(), thread)? else {
        return Ok(Some("its Task has had no turn"));
    };
    let asked = Ask {
        title: title.to_owned(),
        note,
        choices: asked.choices,
        ..Ask::default()
    };
    write(
        tx,
        event.author,
        (thread, turn, ask),
        asked,
        event.module.clone(),
    )?;
    Ok(None)
}

/// What a Question an App or the engine asks says: its title, its quiet
/// line, its answers, a form, a held message's line (`Asking::held`), the
/// account it moves Tasks to (`switch_asks.rs`), and what it is about
/// and what it decides (`own_asks.rs`).
#[derive(Default)]
pub(crate) struct Ask {
    pub title: String,
    pub note: Option<String>,
    pub choices: Vec<Choice>,
    pub form: Option<Vec<Field>>,
    pub held: Option<String>,
    pub moves_to: Option<String>,
    pub about: Option<String>,
    pub on: Option<String>,
}

/// One answer of such a Question: `always` when it holds for next time.
pub(crate) fn answer(id: &str, name: &str, allows: bool, always: bool) -> Choice {
    Choice {
        id: id.to_owned(),
        name: name.to_owned(),
        allows,
        always,
    }
}

/// Writes the Question `app` asks in `thread`, as the entry `ask` of
/// `turn`, and its fact.
pub(crate) fn write(
    tx: &mut Tx<'_>,
    author: banda_kernel::Participant,
    (thread, turn, ask): (ThreadId, crate::model::TurnId, ItemId),
    asked: Ask,
    app: String,
) -> Result<(), Error> {
    let Ask {
        title,
        note,
        choices,
        form,
        held,
        moves_to,
        about,
        on,
    } = asked;
    let app = Some(app);
    let fact = Fact::QuestionAsked {
        item: ask,
        turn,
        title: title.clone(),
        choices: choices.clone(),
        form: form.clone(),
        plan: None,
        sub: None,
        asker: None,
        held: held.clone(),
        crew: None,
        start: None,
        app: app.clone(),
        note: note.clone(),
        moves_to: moves_to.clone(),
        about: about.clone(),
        on: on.clone(),
    };
    let item = Item {
        id: ask,
        turn: Some(turn),
        author,
        at: tx.now(),
        body: Body::Question {
            title,
            choices,
            form,
            plan: None,
            state: QuestionState::Open,
            answer: None,
            values: None,
            sub: None,
            crew: None,
            start: None,
            app,
            note,
            held,
            moves_to,
            answered_by: None,
            answered_at: None,
            closed_by: None,
            closed_why: None,
            posted: None,
            private: None,
            about,
            on,
        },
    };
    store::insert_item(tx.sql(), thread, &item, None)?;
    crate::writer::touched(tx, author, thread)?;
    emit(tx, author, thread, &fact)?;
    Ok(())
}

/// Closes the Question `event` takes back, unanswered; or says why not.
/// Only an open Question of the App's own in that Task.
fn unask(tx: &mut Tx<'_>, event: &Event) -> Result<Option<&'static str>, Error> {
    let Ok(unasked) = serde_json::from_value::<Unasked>(event.payload.clone()) else {
        return Ok(Some("it does not read"));
    };
    let open = match store::item(tx.sql(), unasked.ask)? {
        Some((thread, item)) => {
            thread == unasked.thread
                && matches!(
                    &item.body,
                    Body::Question { app: Some(app), state: QuestionState::Open, .. }
                        if *app == event.module
                )
        }
        None => false,
    };
    if !open {
        return Ok(Some("it names no open Question of its App's"));
    }
    crate::questions::withdrawn(tx, event.author, unasked.ask, None)?;
    Ok(None)
}

/// Sends what `event` says to its Task's Agent, as the message of the
/// Person who answered; or says why not, and sends nothing. Only for a
/// Question of the App's own in that Task that has its answer.
fn tell(tx: &mut Tx<'_>, event: &Event) -> Result<Option<&'static str>, Error> {
    let Ok(heard) = serde_json::from_value::<Heard>(event.payload.clone()) else {
        return Ok(Some("it does not read"));
    };
    let Ok(says) = a_line(&heard.says, SAYS, "message") else {
        return Ok(Some("what it says is not one short line"));
    };
    let answered = match store::item(tx.sql(), heard.ask)? {
        Some((thread, item)) => {
            thread == heard.thread
                && matches!(
                    &item.body,
                    Body::Question { app: Some(app), state: QuestionState::Answered, .. }
                        if *app == event.module
                )
        }
        None => false,
    };
    if !answered {
        return Ok(Some("it names no answered Question of its App's"));
    }
    // Its App's own words: what came of the answer, not only the answer.
    told(tx, event.author, heard.thread, None, says.to_owned())?;
    Ok(None)
}

/// The turn a Question Banda keeps is written in: the one that runs, or
/// the Task's latest; none while it has had no turn.
pub(crate) fn turn_of(
    sql: &rusqlite::Connection,
    thread: ThreadId,
) -> Result<Option<TurnId>, Error> {
    Ok(match store::running(sql, thread)? {
        Some(running) => Some(running.id),
        None => store::latest_ended(sql, thread)?,
    })
}

/// Tells `thread`'s Agent `text` as the message of `author`, the Person
/// who answered. `question` is the one whose answer is all it says, so
/// that is not shown twice (#3439); none where it also says what came of
/// it. As the browser's Pane says the same of a tab of the window's: a
/// message of its own turn, never into the one that runs.
pub(crate) fn told(
    tx: &mut Tx<'_>,
    author: Participant,
    thread: ThreadId,
    question: Option<ItemId>,
    text: String,
) -> Result<(), Error> {
    let agent = store::agent_of(tx.sql(), thread)?
        .ok_or_else(|| Refusal::not_found("There is no such Task."))?;
    let message = Message {
        text,
        images: Vec::new(),
    };
    queue::post(
        tx,
        author,
        (thread, agent),
        message,
        false,
        None,
        question,
        None,
    )?;
    Ok(())
}
