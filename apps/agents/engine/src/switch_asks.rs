//! An Agent asks its Person to move Tasks to another account (#2866), as
//! one that read `limits` sees its account near its end. It moves nothing
//! by itself: `switch` refuses an Agent, and so does every door that
//! moves a Task. Its Person's yes moves them, as their own gesture.
//!
//! - The Agent calls `ask_switch` with the Tasks and the account, by its
//!   ID as `limits` names it. It may ask for its own Task and the Tasks
//!   it started, each to another account of the Harness it runs on.
//! - Its Task asks its Person one Question, as an App asks (`asks.rs`):
//!   a form with a row for each Task, all ticked, and `moves_to`, which
//!   the window reads to show both accounts' limits beside it.
//! - The Person's yes ([`decided`]) moves each Task still ticked, by
//!   [`switching::switch`], the move `switch` makes: the turn that runs
//!   ends on its account, the next opens on the new one. The Agent is
//!   told, as their message, what moved and what stayed.

use crate::asks::{self, Ask};
use crate::model::{Body, Field, FieldValue, Input, OptionChoice, ThreadId, UNTITLED, Values};
use crate::rules::message::one_line;
use crate::{Message, Target, send, store, switching};
use banda_harnesses::{Harness, Harnesses};
use banda_kernel::{Error, Fence, Participant, Refusal, Tx};
use schemars::JsonSchema;
use serde::Deserialize;
use ts_rs::TS;

/// Who asks such a Question: this module, which acts on the answer, by a
/// tag apart from the held messages' (`elsewhere.rs`).
const APP: &str = "agents.moves";
/// The answer that moves them, and the form's field of their rows.
const MOVE: &str = "move";
const TASKS: &str = "tasks";
/// How many Tasks one Question asks for at most.
const MOST: usize = 20;
/// How long the line that says why may be, in characters.
const WHY: usize = 300;

/// The Tasks an Agent asks to move, and where.
#[derive(Deserialize, TS, JsonSchema)]
#[ts(export_to = "agents/")]
pub struct AskSwitch {
    /// As `tasks` lists them.
    pub tasks: Vec<ThreadId>,
    /// The account, by its `harness` in `limits`.
    pub harness: String,
    /// One line your Person reads.
    #[serde(default)]
    pub why: Option<String>,
}

/// What the Agent is told as it asked.
pub const ASKED: &str = "Your Person sees the Question in your Task, with both accounts' limits. \
     Nothing moves until they answer; their answer comes to you as a message.";

/// Asks `author`'s Person in its own Task to move `ask.tasks` to `to`.
pub fn ask(
    tx: &mut Tx<'_>,
    harnesses: &Harnesses,
    author: Participant,
    to: &Harness,
    ask: AskSwitch,
) -> Result<(), Error> {
    let Some(agent) = author.agent() else {
        return Err(Refusal::forbidden(
            "An Agent asks this: a Person moves a Task from its account picker.",
        )
        .into());
    };
    let own = store::thread_of(tx.sql(), agent)?
        .ok_or_else(|| Refusal::forbidden("An Agent asks from its own Task."))?;
    let why = (ask.why.as_deref())
        .map(|why| one_line(why, WHY, "reason").map(str::to_owned))
        .transpose()?;
    if ask.tasks.is_empty() || ask.tasks.len() > MOST {
        let most = format!("Ask for one Task to {MOST} at a time.");
        return Err(Refusal::invalid(most).into());
    }
    let named: std::collections::HashSet<_> = ask.tasks.iter().collect();
    if named.len() < ask.tasks.len() {
        return Err(Refusal::invalid("A Task is named twice.").into());
    }
    let mut rows: Vec<OptionChoice> = Vec::new();
    let mut from: Vec<String> = Vec::new();
    for thread in ask.tasks {
        let (task, (_, parent), _) = (store::thread_rows(tx.sql(), Some(thread), None)?)
            .pop()
            .ok_or_else(|| Refusal::not_found(format!("There is no Task {thread}.")))?;
        let title = if task.title.is_empty() {
            UNTITLED
        } else {
            &task.title
        };
        if thread != own && parent != Some(own) {
            return Err(Refusal::forbidden(format!(
                "\"{title}\" is neither your Task nor one you started: ask only for those."
            ))
            .into());
        }
        let on = harnesses.find(&task.harness);
        if task.harness == to.id {
            let already = format!("\"{title}\" runs on {} already.", to.name);
            return Err(Refusal::invalid(already).into());
        }
        if on.is_none() || !switching::same_harness(harnesses, &task.harness, &to.id) {
            return Err(Refusal::invalid(format!(
                "\"{title}\" runs on another Harness than {}: ask only for another account of \
                 its own.",
                to.name
            ))
            .into());
        }
        let name = on.map_or(task.harness.clone(), |on| on.name);
        if !from.contains(&name) {
            from.push(name);
        }
        rows.push(OptionChoice {
            value: thread.to_string(),
            name: title.to_owned(),
            description: Some(task.harness),
            preview: None,
        });
    }
    let count = match rows.len() {
        1 => "1 Task".to_owned(),
        n => format!("{n} Tasks"),
    };
    let title = match from.as_slice() {
        [one] => format!("Move {count} from {one} to {}?", to.name),
        _ => format!("Move {count} to {}?", to.name),
    };
    let turn = match store::running(tx.sql(), own)? {
        Some(running) => Some(running.id),
        None => store::latest_ended(tx.sql(), own)?,
    };
    let turn = turn.ok_or_else(|| Refusal::conflict("Your Task has had no turn yet."))?;
    let field = Field {
        id: TASKS.to_owned(),
        title: "Tasks".to_owned(),
        description: None,
        required: true,
        secret: false,
        input: Input::Choices {
            default: rows.iter().map(|row| row.value.clone()).collect(),
            choices: rows,
            fewest: Some(1),
            most: None,
        },
        other: None,
    };
    let question = Ask {
        title,
        note: why,
        choices: vec![
            asks::answer(MOVE, &format!("Move to {}", to.name), true, false),
            asks::answer("no", "No", false, false),
        ],
        form: Some(vec![field]),
        moves_to: Some(to.id.clone()),
        ..Ask::default()
    };
    asks::write(
        tx,
        author,
        (own, turn, crate::model::ItemId::new()),
        question,
        APP.to_owned(),
    )
}

/// The Person answered a Question of `asker`'s: when it asks to move
/// Tasks, each they ticked moves to its account, as `switch` moves one,
/// and its Agent is told, as their message, what moved, what they kept
/// where it was, and what could move no more; or that they said no.
pub fn decided(
    tx: &mut Tx<'_>,
    harnesses: &Harnesses,
    fence: &Fence,
    author: Participant,
    (asker, body): (ThreadId, Body),
) -> Result<(), Error> {
    let Body::Question {
        app: Some(app),
        moves_to: Some(to),
        answer: Some(answer),
        form: Some(form),
        values,
        ..
    } = body
    else {
        return Ok(());
    };
    if app != APP {
        return Ok(());
    }
    let says = if answer != MOVE {
        "Your Person said no: your Tasks stay where they are.".to_owned()
    } else {
        match harnesses.get(&to) {
            Ok(to) => moved(tx, harnesses, author, &to, form, values.as_ref())?,
            // Turned off since it asked: the answer stands, and nothing moves.
            Err(why) => format!("Your Person said yes, but nothing moved: {why}"),
        }
    };
    let message = Message {
        text: says,
        images: Vec::new(),
    };
    let target = Target::Thread(asker);
    send(tx, author, target, message, None, false, None, fence)?;
    Ok(())
}

/// Moves each Task of `form` its Person ticked in `values` to `to`, and
/// says what moved, what they kept and what could not move.
fn moved(
    tx: &mut Tx<'_>,
    harnesses: &Harnesses,
    author: Participant,
    to: &Harness,
    form: Vec<Field>,
    values: Option<&Values>,
) -> Result<String, Error> {
    let ticked = match values.and_then(|values| values.get(TASKS)) {
        Some(FieldValue::Choices(ticked)) => ticked.clone(),
        _ => Vec::new(),
    };
    let rows = form.into_iter().find(|field| field.id == TASKS);
    let rows = match rows.map(|field| field.input) {
        Some(Input::Choices { choices, .. }) => choices,
        _ => Vec::new(),
    };
    let (mut moved, mut kept, mut gone) = (Vec::new(), Vec::new(), Vec::new());
    for row in rows {
        let name = format!("\"{}\"", row.name);
        if !ticked.contains(&row.value) {
            kept.push(name);
            continue;
        }
        let Ok(thread) = row.value.parse::<ThreadId>() else {
            gone.push(name);
            continue;
        };
        match store::thread(tx.sql(), thread)? {
            Some(task) if switching::same_harness(harnesses, &task.harness, &to.id) => {
                switching::switch(tx, author, thread, task.harness, to.id.clone(), None)?;
                moved.push(name);
            }
            // Deleted since, or on another Harness by now.
            _ => gone.push(name),
        }
    }
    let mut says = Vec::new();
    if !moved.is_empty() {
        says.push(format!(
            "Your Person moved to {}: {}.",
            to.name,
            moved.join(", ")
        ));
    }
    if !kept.is_empty() {
        says.push(format!("They kept where they were: {}.", kept.join(", ")));
    }
    if !gone.is_empty() {
        says.push(format!(
            "These were gone or on another Harness by then, and did not move: {}.",
            gone.join(", ")
        ));
    }
    Ok(says.join(" "))
}
