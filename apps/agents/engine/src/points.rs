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
//!   that finds it gone says so. Its Task's title and machine are what
//!   the Agent's `tasks` reads of it, where it reads it.
//! - A window draws a Question of this machine's Projects in place; of
//!   another machine, it says the line (ADR 0106, law 3), and the tool's
//!   answer tells the Agent which.
//! - The Person answers it by the one door, `agents.answer`, in the
//!   asker's Project (ADR 0191, decisions 5 and 6).
//! - A window that cannot read another machine's Project asks `pointed`
//!   of its own engine with the entry that points (#4091). That engine
//!   asks the asker's Project, by its own `ask`, as the Agent that pointed,
//!   who reads that Question with `read` already: no right is made. There
//!   it answers for a Question asked with `ask` alone, and not to a
//!   Project its Person holds out by name.

use crate::cards::{self, CardsOf};
use crate::model::{
    Body, Fact, Item, ItemId, Pointer, QuestionState, Scope, ThreadId, ThreadSummary, UNTITLED,
};
use crate::own_asks;
use crate::store;
use banda_kernel::{AgentId, Call, Error, Participant, ProjectId, Refusal, Tx};
use rusqlite::Connection;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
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

/// What this engine knows of the asking Task where it is of another
/// Project: its title and its machine, as `tasks` reads them, and whether
/// that Project is none of this machine's open ones.
struct Asker {
    named: Option<(String, Option<String>)>,
    away: bool,
}

/// Points the turn of `call`'s Agent at the Question `point` names; what
/// the tool answers.
pub async fn point(call: &Call, point: Point) -> Result<String, Refusal> {
    let (author, here) = (call.participant(), call.project().id());
    let asker = match point.project.filter(|project| *project != here) {
        Some(project) => Some(asker(call, project, point.task).await),
        None => None,
    };
    (call.command(move |tx| write(tx, author, here, point, asker))).await
}

/// The asking Task of Project `project`, another than this one.
async fn asker(call: &Call, project: ProjectId, task: ThreadId) -> Asker {
    let one = CardsOf {
        task: Some(task),
        ..CardsOf::default()
    };
    let (found, open) = tokio::join!(
        cards::everywhere(call, Scope::Person, one),
        call.project().neighbours(),
    );
    let card = (found.cards.into_iter()).find(|card| card.project == project && card.task == task);
    Asker {
        named: card.map(|card| (titled(card.title), card.machine)),
        away: !open.iter().any(|(open, _)| *open == project),
    }
}

/// Writes the pointer of `author`, a Task's Agent, in Project `here`.
fn write(
    tx: &mut Tx<'_>,
    author: Participant,
    here: ProjectId,
    point: Point,
    asker: Option<Asker>,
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
    let (text, said) = match asker {
        None => (asks(&waiting(tx, task, item)?, None), HERE),
        Some(Asker { named, away }) => (
            named.map_or_else(
                || "A Task of another Project asks you a Question: answer it there.".to_owned(),
                |(title, machine)| asks(&title, machine.as_deref()),
            ),
            if away { AWAY } else { HERE },
        ),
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
    Ok(said.to_owned())
}

/// What the tool answers where the window draws the Question in place.
const HERE: &str = "Your Person sees that Question here, and answers it here or in its Task.";
/// What it answers where the window draws a line instead: the Question is
/// of no open Project of this machine, so of another machine's (ADR 0106,
/// law 3).
const AWAY: &str = "Your Person sees a line here about that Question, not the Question \
     itself, and answers it in its Task.";

/// The line a window from before `points` says: Task `title`, on
/// `machine` where it is another's.
fn asks(title: &str, machine: Option<&str>) -> String {
    match machine {
        Some(machine) => {
            format!("{title} on {machine} asks you a Question: answer it in its Task.")
        }
        None => format!("{title} asks you a Question: answer it there."),
    }
}

/// A Task's title, or what one with none is called.
fn titled(title: String) -> String {
    if title.is_empty() {
        UNTITLED.to_owned()
    } else {
        title
    }
}

/// The title of Task `task` of this Project, whose Question `item` waits;
/// refused for anything else.
fn waiting(tx: &mut Tx<'_>, task: ThreadId, item: ItemId) -> Result<String, Error> {
    let (asker, question) = asked(tx.sql(), task, item)?;
    if !matches!(
        question.body,
        Body::Question {
            state: QuestionState::Open,
            ..
        }
    ) {
        let ended = "That Question is no longer asked: its Task shows how it ended.";
        return Err(Refusal::conflict(ended).into());
    }
    Ok(titled(asker.title))
}

/// Task `task` of this Project and its Question `item`, one asked with
/// `ask`; refused for anything else.
fn asked(sql: &Connection, task: ThreadId, item: ItemId) -> Result<(ThreadSummary, Item), Error> {
    let Some(asker) = store::thread(sql, task)? else {
        return Err(Refusal::not_found("There is no such Task in this Project.").into());
    };
    let found = store::item(sql, item)?.filter(|(of, _)| *of == task);
    match found.map(|(_, item)| item) {
        Some(
            item @ Item {
                body: Body::Question {
                    app: Some(ref app), ..
                },
                ..
            },
        ) if app == own_asks::APP => Ok((asker, item)),
        Some(Item {
            body: Body::Question { .. },
            ..
        }) => Err(Refusal::invalid("Only a Question asked with `ask` is pointed at.").into()),
        Some(_) => Err(Refusal::invalid("That entry is no Question.").into()),
        None => Err(Refusal::not_found("That Task has no such entry.").into()),
    }
}

/// What `pointed` is asked.
#[derive(Serialize, Deserialize, TS, JsonSchema)]
#[ts(export_to = "agents/")]
pub struct PointedAsk {
    /// A window's: the entry of this Project that points. Carried from
    /// the pointing Project, with `task`: the Question.
    pub entry: ItemId,
    /// Carried alone: the Task that asks.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub task: Option<ThreadId>,
}

/// A pointed Question as its own Project reads it, for a card to draw:
/// its Task's title and Harness, and the Question, open or answered.
#[derive(Serialize, Deserialize, TS)]
#[ts(export, export_to = "agents/")]
pub struct Pointed {
    pub title: String,
    pub harness: String,
    pub question: Item,
    /// Read from another machine: the name that machine gives itself.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub machine: Option<String>,
}

/// What a pointer of this Project shows, asked by a window with its
/// entry; or, carried from the pointing Project, its Question here, which
/// says `machine`, this one's name, where it was carried from another.
pub async fn pointed(
    call: &Call,
    ask: PointedAsk,
    machine: Option<String>,
) -> Result<Pointed, Refusal> {
    let here = call.project();
    let read = |task, item| here.read(move |sql| asked(sql, task, item));
    let (asker, question) = match (ask.task, call.delivered_from()) {
        (Some(task), Some(_)) => {
            crate::elsewhere::reads_cards(call).await?;
            read(task, ask.entry).await?
        }
        (None, None) => {
            let entry = ask.entry;
            let (author, pointer) = here.read(move |sql| pointer(sql, entry)).await?;
            if pointer.project == here.id() {
                read(pointer.task, pointer.item).await?
            } else {
                // An Agent reads by its own rights, a Person by those of
                // the Agent that pointed.
                let by = Participant::Agent(call.participant().agent().unwrap_or(author));
                let asked = PointedAsk {
                    entry: pointer.item,
                    task: Some(pointer.task),
                };
                let params = serde_json::to_value(asked).map_err(|_| Refusal::internal())?;
                let read = here.ask(pointer.project, "pointed", by, params).await?;
                return banda_kernel::decode(read);
            }
        }
        _ => {
            let only = "A window asks `pointed` with the entry that points; another Project, \
                        with the Task too.";
            return Err(Refusal::invalid(only));
        }
    };
    Ok(Pointed {
        title: titled(asker.title),
        harness: asker.harness,
        question,
        machine: machine.filter(|_| call.delivered_from_machine().is_some()),
    })
}

/// The pointer entry `entry` of this Project holds, and the Agent that
/// wrote it.
fn pointer(sql: &Connection, entry: ItemId) -> Result<(AgentId, Pointer), Error> {
    let found = store::item(sql, entry)?.map(|(_, item)| (item.author, item.body));
    match found {
        Some((
            Participant::Agent(agent),
            Body::Message {
                points: Some(points),
                ..
            },
        )) => Ok((agent, *points)),
        _ => Err(Refusal::not_found("That entry points at no Question.").into()),
    }
}

/// The line a window from before `points` says: Task `title`, on
/// `machine` where it is another's.
fn asks(title: &str, machine: Option<&str>) -> String {
    match machine {
        Some(machine) => {
            format!("{title} on {machine} asks you a Question: answer it in its Task.")
        }
        None => format!("{title} asks you a Question: answer it there."),
    }
}

/// A Task's title, or what one with none is called.
fn titled(title: String) -> String {
    if title.is_empty() {
        UNTITLED.to_owned()
    } else {
        title
    }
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
            Ok(titled(asker.title))
        }
        Some(Body::Question { .. }) => {
            Err(Refusal::invalid("Only a Question asked with `ask` is pointed at.").into())
        }
        Some(_) => Err(Refusal::invalid("That entry is no Question.").into()),
        None => Err(Refusal::not_found("That Task has no such entry.").into()),
    }
}
