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
//! - A window reads a Question of this machine's Projects in its own
//!   Task; of another machine, by `pointed` (below). The tool's answer
//!   tells the Agent which, as a window or a machine from before draws
//!   the line there.
//! - A window counts those of a Task's latest pointers that wait by
//!   `pointing` (#4102), for one pointed at before the first page it
//!   holds.
//! - The Person answers it by the one door, `agents.answer`, in the
//!   asker's Project (ADR 0191, decisions 5 and 6).
//! - A window that cannot read another machine's Project asks `pointed`
//!   of its own engine with the entry that points (#4091), for the
//!   Person that Task works for alone. That engine asks the asker's
//!   Project, by its own `ask`, as the Agent that pointed, from a Project
//!   trusted. There it answers for a Question asked with `ask` alone, not
//!   to a Project its Person holds out by name, and without what the
//!   Person typed in a secret field.

use crate::cards::{self, CardsOf};
use crate::elsewhere::Place;
use crate::model::{
    Body, Fact, Item, ItemId, Pointer, QuestionState, Scope, ThreadId, ThreadSummary, UNTITLED,
};
use crate::own_asks;
use crate::starters;
use crate::store;
use banda_kernel::{
    AgentId, Call, CommandId, Effect, Error, EventFilter, Listener, ModuleProject, Outcome,
    Participant, ProjectId, Refusal, Tx,
};
use rusqlite::{Connection, params};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Which Question to point at.
#[derive(Deserialize, TS, JsonSchema)]
#[ts(export_to = "agents/")]
pub struct Point {
    /// The Task that asks, as `tasks` lists it.
    pub task: ThreadId,
    /// Its Question, by its entry: `stands.by` on the card `tasks` gives
    /// of a Task that `calls: asking`; or, in your Project, as `tasks` or
    /// `read` names it. One its Harness asked, not `ask`, is none to point
    /// at.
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
    let away = asker.as_ref().is_some_and(|asker| asker.away);
    let (project, task, item) = (point.project.unwrap_or(here), point.task, point.entry);
    let (said, at) = (call.command(move |tx| write(tx, author, here, point, asker))).await?;
    // Of a Project not trusted no Agent hears another's Questions move,
    // as none reads them (`away`).
    if away && call.project().trusted() {
        follow(call, project, PointerWatch { task, item, at }).await;
    }
    Ok(said)
}

/// The doors of pointing, which `methods!` names in `lib.rs`.
impl crate::Agents {
    pub(crate) async fn point(&self, call: Call, asked: Point) -> Result<String, Refusal> {
        point(&call, asked).await
    }

    pub(crate) async fn pointed(&self, call: Call, ask: PointedAsk) -> Result<Pointed, Refusal> {
        pointed(&call, ask, self.machine_named()).await
    }

    pub(crate) async fn pointing(
        &self,
        call: Call,
        ask: PointingAsk,
    ) -> Result<Vec<PointerWaits>, Refusal> {
        pointing(&call, ask).await
    }

    pub(crate) async fn pointer_watch(
        &self,
        call: Call,
        watch: PointerWatch,
    ) -> Result<(), Refusal> {
        pointer_watch(call, watch).await
    }

    pub(crate) async fn pointed_moved(
        &self,
        call: Call,
        moved: PointedMove,
    ) -> Result<(), Refusal> {
        pointed_moved(call, moved).await
    }
}

/// Asks the asking Project, of another machine, to say when the Question
/// `watch` points at moves (#4096). One that does not keep it, as an
/// engine from before, leaves the card to read it again by itself.
async fn follow(call: &Call, project: ProjectId, watch: PointerWatch) {
    let Ok(params) = serde_json::to_value(&watch) else {
        return;
    };
    let Ok(id) = call.command_id() else {
        return;
    };
    let author = call.participant();
    let kept = (call.project())
        .deliver(project, id, "pointer_watch", author, params)
        .await;
    if let Err(error) = kept {
        tracing::info!(
            ?error,
            "a pointed Question of another machine is read again by its card alone"
        );
    }
}

/// What `pointer_watch` takes: the pointer `at.entry` of Task `at.at`
/// points at Question `item` of this Project's Task `task`.
#[derive(Deserialize, Serialize, TS, JsonSchema)]
#[ts(export_to = "agents/")]
pub struct PointerWatch {
    task: ThreadId,
    item: ItemId,
    at: Pointing,
}

/// A pointer, by its Task and its entry.
#[derive(Clone, Copy, Deserialize, Serialize, TS, JsonSchema)]
#[ts(export_to = "agents/")]
pub struct Pointing {
    at: Place,
    entry: ItemId,
}

/// Keeps that a pointer of another machine's Task points at a Question of
/// this Project that waits, to tell it once as the Question moves.
pub async fn pointer_watch(call: Call, watch: PointerWatch) -> Result<(), Refusal> {
    let PointerWatch { task, item, at } = watch;
    crate::elsewhere::from_elsewhere(&call, Some(at.at.project))?;
    crate::elsewhere::reads_cards(&call).await?;
    call.command(move |tx| {
        waiting(tx, task, item)?;
        store::keep_pointer(tx.sql(), item, task, at.at, at.entry)
    })
    .await
}

/// The listener of the Questions another machine's Task points at.
pub const LISTENER: &str = "pointed-moves";

/// The effect that carries to a pointer of another machine that its
/// Question moved.
pub const MOVED: &str = "pointed-moved";

/// The facts [`moves`] hears: a Question answered or closed.
pub fn moves() -> EventFilter {
    EventFilter {
        module: Some("agents".into()),
        subject: None,
        kinds: Some(vec!["question.answered".into(), "question.closed".into()]),
    }
}

/// The Question a fact [`moves`] hears is of.
#[derive(Deserialize)]
struct Of {
    item: ItemId,
}

/// Queues, for each pointer kept at a Question answered or closed, that it
/// moved, once: its ack is written with it.
pub async fn moved(mut heard: Listener) {
    loop {
        let event = match heard.next().await {
            Ok(Some(event)) => event,
            Ok(None) => return,
            Err(error) => {
                tracing::warn!(%error, "the pointers of other machines stopped hearing their Questions");
                return;
            }
        };
        let Some(project) = heard.project() else {
            return;
        };
        let ack = heard.ack(&event);
        let of = Of::deserialize(&event.payload).ok();
        let write = move |tx: &mut Tx<'_>| {
            tx.ack(&ack)?;
            of.map_or(Ok(()), |of| tell(tx, of.item))
        };
        if let Err(error) = project.write(write).await {
            tracing::warn!(%error, "a pointer of another machine was not told its Question moved");
        }
    }
}

/// The [`MOVED`] effect: `moved`, for a Task of Project `to`, under `id`,
/// by `agent`, the asking Task's.
#[derive(Deserialize, Serialize)]
struct Move {
    id: CommandId,
    agent: AgentId,
    to: ProjectId,
    moved: PointedMove,
}

/// What `pointed_moved` takes: the Question `entry`, a pointer of `thread`,
/// points at moved.
#[derive(Deserialize, Serialize, TS, JsonSchema)]
#[ts(export_to = "agents/")]
pub struct PointedMove {
    thread: ThreadId,
    entry: ItemId,
}

/// Queues for each pointer kept at Question `item` that it moved.
fn tell(tx: &mut Tx<'_>, item: ItemId) -> Result<(), Error> {
    let pointers = store::take_pointers(tx.sql(), item)?;
    if pointers.is_empty() {
        return Ok(());
    }
    let Some((task, _)) = store::item(tx.sql(), item)? else {
        return Ok(());
    };
    let Some(agent) = store::agent_of(tx.sql(), task)? else {
        return Ok(());
    };
    for (at, entry) in pointers {
        let moved = Move {
            id: CommandId::new(),
            agent,
            to: at.project,
            moved: PointedMove {
                thread: at.thread,
                entry,
            },
        };
        tx.enqueue(MOVED, &format!("pointed:{entry}"), &moved)?;
    }
    Ok(())
}

/// Carries a queued [`MOVED`] to its Project.
pub async fn carry_moved(project: ModuleProject, effect: &Effect) -> Outcome {
    let Ok(Move {
        id,
        agent,
        to,
        moved,
    }) = serde_json::from_value(effect.payload.clone())
    else {
        return Outcome::Fail("a pointed Question's move that reads amiss".into());
    };
    let Ok(params) = serde_json::to_value(&moved) else {
        return Outcome::Fail("a pointed Question's move that cannot be written".into());
    };
    crate::elsewhere::arrive(&project, to, id, "pointed_moved", agent, params, false).await
}

/// Takes that the Question a pointer of this Project points at, on another
/// machine, moved: its window reads it again. Nothing else is written,
/// and nothing of a pointer at another Project's Question than the one it
/// came from.
pub async fn pointed_moved(call: Call, moved: PointedMove) -> Result<(), Refusal> {
    let author = crate::elsewhere::from_elsewhere(&call, None)?;
    let from = call.delivered_from();
    let PointedMove { thread, entry } = moved;
    call.command(move |tx| {
        let pointer = store::item(tx.sql(), entry)?.filter(|(of, item)| {
            *of == thread
                && matches!(
                    &item.body,
                    Body::Message {
                        points: Some(pointer),
                        ..
                    } if Some(pointer.project) == from
                )
        });
        match pointer {
            Some(_) => crate::emit(tx, author, thread, &Fact::PointedMoved { entry }),
            None => Ok(()),
        }
    })
    .await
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
) -> Result<(String, Pointing), Error> {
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
        replies: None,
        reactions: Vec::new(),
        edited_by: Vec::new(),
        points: points.clone(),
    };
    let refused = "A Question is pointed at in a turn that runs.";
    let (thread, entry, turn) = crate::writer::agent_item(tx, agent, refused, body)?;
    let fact = Fact::ReplyGrew {
        item: entry.id,
        turn,
        text,
        sub: None,
        points,
    };
    crate::emit(tx, Participant::Agent(agent), thread, &fact)?;
    let at = Pointing {
        at: Place {
            project: here,
            thread,
        },
        entry: entry.id,
    };
    Ok((said.to_owned(), at))
}

/// What the tool answers where the window draws the Question in place.
const HERE: &str = "Your Person sees that Question here, and answers it here or in its Task.";
/// What it answers where the Question is of no open Project of this
/// machine, so of another machine's, read by `pointed`.
const AWAY: &str = "Your Person sees that Question here, read from its machine, and answers \
     it here or in its Task; a window or a machine from before shows a line about it instead.";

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

/// What a carried `pointed` leaves behind of its Question: what was
/// decided before on its page is read there; the card says the answer
/// chosen; where it was posted, which names its page, and whether that
/// page is private go neither (#4297). A secret field's value is kept
/// masked already (`questions::Filled`).
fn withhold(question: &mut Item) {
    if let Body::Question {
        on,
        posted,
        private,
        ..
    } = &mut question.body
    {
        *on = None;
        *posted = None;
        *private = None;
    }
}

/// The title of Task `task` of this Project, whose Question `item` waits;
/// refused for anything else.
fn waiting(tx: &mut Tx<'_>, task: ThreadId, item: ItemId) -> Result<String, Error> {
    let (asker, question) = asked(tx.sql(), task, item)?;
    if !open(&question) {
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
    let Some((_, item)) = found else {
        return Err(Refusal::not_found("That Task has no such entry.").into());
    };
    match &item.body {
        Body::Question { app, .. } if app.as_deref() == Some(own_asks::APP) => {}
        Body::Question { .. } => {
            let only = "Only a Question asked with `ask` is pointed at.";
            return Err(Refusal::invalid(only).into());
        }
        _ => return Err(Refusal::invalid("That entry is no Question.").into()),
    }
    Ok((asker, item))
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
            let (asker, mut question) = read(task, ask.entry).await?;
            withhold(&mut question);
            (asker, question)
        }
        (None, None) => {
            let (entry, caller) = (ask.entry, call.participant());
            let (author, pointer) = here.read(move |sql| pointer(sql, entry, caller)).await?;
            return shows(call, author, pointer).await.map_err(reached);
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

/// What `pointer`, written by `author`, shows a window: its Question,
/// read here where it is of this Project, else asked where it is.
async fn shows(call: &Call, author: AgentId, pointer: Pointer) -> Result<Pointed, Refusal> {
    let here = call.project();
    if pointer.project != here.id() {
        return away(call, author, pointer).await;
    }
    let Pointer { task, item, .. } = pointer;
    let (asker, question) = here.read(move |sql| asked(sql, task, item)).await?;
    Ok(Pointed {
        title: titled(asker.title),
        harness: asker.harness,
        question,
        machine: None,
    })
}

/// How many of a Task's latest pointers `pointing` reads.
const LATEST: usize = 20;

/// A pointer of a Task whose Question waits, as `pointing` answers it.
#[derive(Serialize, Deserialize, TS)]
#[ts(export, export_to = "agents/")]
pub struct PointerWaits {
    /// The entry that points.
    pub entry: ItemId,
    /// The Project of the Task that asks.
    pub project: ProjectId,
    /// What its card shows.
    pub pointed: Pointed,
}

/// What `pointing` is asked.
#[derive(Deserialize, TS, JsonSchema)]
#[ts(export_to = "agents/")]
pub struct PointingAsk {
    /// The Task, as `tasks` lists it.
    #[serde(alias = "task")]
    pub thread: ThreadId,
    /// The first entry a window holds of it: only pointers before it, and
    /// none at a Question one after it points at too. None: all.
    #[ts(optional)]
    #[serde(default)]
    pub before: Option<ItemId>,
}

/// The pointers of a Task before its entry `before` whose Question waits,
/// the latest first, of the latest [`LATEST`] (#4102): so a window counts
/// one pointed at before the first page it holds. A Question an entry it
/// holds points at too is left to that entry's card, and each counts
/// once. Each is read as `pointed` reads it. Where the machine of another
/// Project is not reached now, the others of that Project are left out
/// too, so an away machine costs one wait.
pub async fn pointing(call: &Call, ask: PointingAsk) -> Result<Vec<PointerWaits>, Refusal> {
    let (caller, PointingAsk { thread, before }) = (call.participant(), ask);
    let early = call
        .project()
        .read(move |sql| {
            if !theirs(sql, thread, caller)? {
                return Err(Refusal::forbidden(ONLY_THEIRS).into());
            }
            // The latest first: those the window holds name their
            // Questions before any older one is taken, each Question once.
            let (mut named, mut early) = (Vec::new(), Vec::new());
            for (item, older) in pointers(sql, thread, before)? {
                let Some((author, pointer)) = pointer_of(&item) else {
                    continue;
                };
                let question = (pointer.project, pointer.item);
                if named.contains(&question) {
                    continue;
                }
                named.push(question);
                if older && early.len() < LATEST {
                    early.push((item.id, author, pointer));
                }
            }
            Ok(early)
        })
        .await?;
    let (mut waiting, mut away) = (Vec::new(), Vec::new());
    for (entry, author, pointer) in early {
        let project = pointer.project;
        if away.contains(&project) {
            continue;
        }
        match shows(call, author, pointer).await {
            Ok(pointed) if open(&pointed.question) => waiting.push(PointerWaits {
                entry,
                project,
                pointed,
            }),
            Err(refused) if refused == banda_kernel::no_project() => away.push(project),
            Ok(_) | Err(_) => {}
        }
    }
    Ok(waiting)
}

/// Whether `question` waits for its answer.
fn open(question: &Item) -> bool {
    matches!(
        question.body,
        Body::Question {
            state: QuestionState::Open,
            ..
        }
    )
}

/// The Question `pointer` names in another Project, asked there by
/// `ask`: as the calling Agent, by its own rights, or for a Person as
/// `author`, the Agent that pointed, who knows its ids. Of a Project not
/// trusted none, as it reads no card of another; one not reached now
/// says so, not that it is gone.
async fn away(call: &Call, author: AgentId, pointer: Pointer) -> Result<Pointed, Refusal> {
    let here = call.project();
    if !here.trusted() {
        let not = "This Project is not trusted: no Question of another is read here.";
        return Err(Refusal::forbidden(not));
    }
    let by = Participant::Agent(call.participant().agent().unwrap_or(author));
    let asked = PointedAsk {
        entry: pointer.item,
        task: Some(pointer.task),
    };
    let params = serde_json::to_value(asked).map_err(|_| Refusal::internal())?;
    banda_kernel::decode(here.ask(pointer.project, "pointed", by, params).await?)
}

/// What a window is told of a Project not reached now: that its machine
/// is not, not that its Question is gone.
fn reached(refused: Refusal) -> Refusal {
    if refused == banda_kernel::no_project() {
        Refusal::conflict("The machine of that Question is not reached now.")
    } else {
        refused
    }
}

/// The pointer entry `entry` of this Project holds, and the Agent that
/// wrote it, for `caller`: an Agent, or the Person its Task works for
/// alone, who reads what that Agent pointed at by its rights.
fn pointer(
    sql: &Connection,
    entry: ItemId,
    caller: Participant,
) -> Result<(AgentId, Pointer), Error> {
    let found = store::item(sql, entry)?;
    let Some((thread, (agent, points))) =
        found.and_then(|(thread, item)| Some((thread, pointer_of(&item)?)))
    else {
        return Err(Refusal::not_found("That entry points at no Question.").into());
    };
    if !theirs(sql, thread, caller)? {
        return Err(Refusal::forbidden(ONLY_THEIRS).into());
    }
    Ok((agent, points))
}

/// The entries of Thread `thread` that point at a Question (#4102), the
/// latest first, each with whether it comes before its entry `before`,
/// as each does where it says none.
fn pointers(
    sql: &Connection,
    thread: ThreadId,
    before: Option<ItemId>,
) -> Result<Vec<(Item, bool)>, Error> {
    let mut statement = sql.prepare(
        "SELECT id, turn, author, at, body, thread,
         ?2 IS NULL OR rowid < (SELECT rowid FROM agents_items WHERE id = ?2)
         FROM agents_items WHERE thread = ?1 AND sub IS NULL
         AND json_extract(body, '$.points') IS NOT NULL ORDER BY rowid DESC",
    )?;
    let rows = statement.query_map(params![thread, before], |row| {
        Ok((
            store::read_item(row)?,
            row.get::<_, Option<bool>>(6)?.unwrap_or(false),
        ))
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// The Agent that wrote entry `item` and the Question it points at, where
/// it is a pointer.
fn pointer_of(item: &Item) -> Option<(AgentId, Pointer)> {
    match item {
        Item {
            author: Participant::Agent(agent),
            body:
                Body::Message {
                    points: Some(points),
                    ..
                },
            ..
        } => Some((*agent, (**points).clone())),
        _ => None,
    }
}

/// Whether `caller` reads what Task `thread`'s Agent pointed at: an
/// Agent, by its rights, or the Person that Task works for alone.
fn theirs(sql: &Connection, thread: ThreadId, caller: Participant) -> Result<bool, Error> {
    Ok(match caller {
        Participant::Agent(_) => true,
        Participant::Person(person) => starters::own(sql, thread, Some(person))?,
        Participant::Machine(_) => false,
    })
}

const ONLY_THEIRS: &str =
    "Only the Person this Task works for reads the Question its Agent pointed at.";
