//! A Task points at another Task's Question in its own Thread (ADR 0191,
//! decision 4; #3493): an Arc, or any Task that leads others, shows its
//! Person the Question where it stands in its reply, and never retells it.
//!
//! - The pointer is an entry of the pointing Agent's turn, a message of
//!   its own whose `points` names the Question by its ids alone
//!   ([`Pointer`]). No word of the Question is copied: a window reads it
//!   in its own Task and draws it in place, open or answered.
//! - The message's `text` is the line a window from before `points` says
//!   instead (ADR 0183, decision 7): it names the Task, not the Question.
//! - A Question of this Project is checked here: one asked with `ask`
//!   (`own_asks.rs`), of that Task, that waits; never a Harness's own,
//!   whose words are its turn's. One of another Project is read only where it is: a window
//!   that finds it gone says so.
//! - The Person answers it by the one door, `agents.answer`, in the
//!   asker's Project (ADR 0191, decisions 5 and 6).

use crate::model::{Body, Fact, ItemId, Pointer, QuestionState, ThreadId, UNTITLED};
use crate::own_asks;
use crate::store;
use banda_kernel::{Error, Participant, ProjectId, Refusal, Tx};
use schemars::JsonSchema;
use serde::Deserialize;
use ts_rs::TS;

/// Which Question to point at.
#[derive(Deserialize, TS, JsonSchema)]
#[ts(export_to = "agents/")]
pub struct Point {
    /// The Task that asks, as `tasks` lists it.
    pub task: ThreadId,
    /// Its Question, by its entry, as `tasks` or `read` names it.
    pub entry: ItemId,
    /// That Task's Project, where it is another than yours, as `tasks`
    /// names it.
    #[ts(optional)]
    #[serde(default)]
    pub project: Option<ProjectId>,
}

const ONLY_AGENTS: &str = "Only a Task's Agent points at a Question, from its own Task.";

/// Points the turn of `author`, a Task's Agent, at the Question `point`
/// names, in Project `here` unless it names another; what the tool answers.
pub fn point(
    tx: &mut Tx<'_>,
    author: Participant,
    here: ProjectId,
    point: Point,
) -> Result<String, Error> {
    let Point {
        task,
        entry: item,
        project,
    } = point;
    let project = project.unwrap_or(here);
    // Only a Task's Agent points, from its own Task: a Person's or a
    // machine's call has none.
    let mine = match author {
        Participant::Agent(agent) => store::thread_of(tx.sql(), agent)?.map(|own| (agent, own)),
        Participant::Person(_) | Participant::Machine(_) => None,
    };
    let (agent, own) = mine.ok_or_else(|| Refusal::forbidden(ONLY_AGENTS))?;
    if project == here && own == task {
        return Err(Refusal::invalid("Your own Question shows in your Task already.").into());
    }
    let text = if project == here {
        let title = waiting(tx, task, item)?;
        format!("{title} asks you a Question: answer it there.")
    } else {
        "A Task of another Project asks you a Question: answer it there.".to_owned()
    };
    let points = Some(Box::new(Pointer {
        project,
        task,
        item,
    }));
    let body = Body::Message {
        text: text.clone(),
        images: Vec::new(),
        answers: false,
        tells: false,
        from: None,
        question: None,
        edited_by: Vec::new(),
        points: points.clone(),
    };
    let refused = "A Question is pointed at in a turn that runs.";
    let (thread, entry, turn) = crate::agent_item(tx, agent, refused, body)?;
    let fact = Fact::ReplyGrew {
        item: entry.id,
        turn,
        text,
        sub: None,
        points,
    };
    crate::emit(tx, Participant::Agent(agent), thread, &fact)?;
    Ok("Your Person sees that Question here, and answers it here or in its Task.".to_owned())
}

/// The title of Task `task` of this Project, whose Question `item` waits;
/// refused for anything else.
fn waiting(tx: &mut Tx<'_>, task: ThreadId, item: ItemId) -> Result<String, Error> {
    let Some(asker) = store::thread(tx.sql(), task)? else {
        return Err(Refusal::not_found("There is no such Task in this Project.").into());
    };
    let found = store::item(tx.sql(), item)?.filter(|(of, _)| *of == task);
    match found.map(|(_, item)| item.body) {
        Some(Body::Question { app, state, .. }) if app.as_deref() == Some(own_asks::APP) => {
            if state != QuestionState::Open {
                let ended = "That Question is no longer asked: its Task shows how it ended.";
                return Err(Refusal::conflict(ended).into());
            }
            Ok(if asker.title.is_empty() {
                UNTITLED.to_owned()
            } else {
                asker.title
            })
        }
        Some(Body::Question { .. }) => {
            Err(Refusal::invalid("Only a Question asked with `ask` is pointed at.").into())
        }
        Some(_) => Err(Refusal::invalid("That entry is no Question.").into()),
        None => Err(Refusal::not_found("That Task has no such entry.").into()),
    }
}
