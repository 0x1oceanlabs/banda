//! An Agent asks a Task of another Project, of this machine or another of
//! the Person's network, and its answer comes back (ADR 0166, decisions 3,
//! 6 and 7): all of that road is here. Which machine has the Project is
//! the kernel's to find (ADR 0164, decision 6): this module never names one.
//! A machine away does not refuse a message: it waits in the outbox
//! ([`ASK`]) for [`WAITS_FOR`], and its Agent is told how it went.
//!
//! - The asking Task's Agent calls `send` with the other Project. Its
//!   engine carries the message there ([`ModuleProject::deliver`]) at once,
//!   so a refusal is the Agent's answer: `asked` takes it.
//! - The asked turn keeps its [`Asker`]: where it came from, and the chain
//!   of Tasks that wait for its answer, here and elsewhere. A Task in that
//!   chain is asked by none of them: no circle, across Projects too.
//! - As the asked turn ends, its answer goes back from this Project's
//!   outbox ([`ANSWER`]), and `answered` takes it there.
//! - An Agent waits for a Task of another Project with `wait` and that
//!   Project ([`watch`]): `watched` keeps there who watches, and as a turn
//!   of it ends, or it leaves, the news goes back from its outbox
//!   ([`ENDED`]), and `ended` takes it here ([`crate::waits`]).
//! - A message from a Project its Person has not trusted is held
//!   ([`hold`], decision 3): the Task asks its Person, as an App asks
//!   (`asks.rs`), and their answer lets it in or refuses it
//!   ([`decided`]). The sender hears a refusal from the outbox
//!   ([`SAID`]), as Banda's word in its Task.
//!
//! What another Project's Agent writes runs with the rights it has here,
//! and is never its Person's word (ADR 0083).

use crate::counts;
use crate::model::{
    Body, Choice, FromTask, ItemId, ListedThread, Opener, TaskCard, ThreadId, TurnId,
};
use crate::rules;
use crate::rules::title::{one_line, start};
use crate::store;
use crate::talk::By;
use crate::{Message, Sent, Target, Waiting, waits};
use banda_kernel::{
    AgentId, Call, Code, CommandId, Effect, Error, Fence, ModuleProject, Outcome, Participant,
    ProjectId, Refusal, Tx, decode,
};
use futures::future::join_all;
use rusqlite::Connection;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

/// The Tasks of every other Project that `call`'s Person has, of this
/// machine and the others of their network, as cards, the latest first,
/// those archived left out (ADR 0166, decision 4). Each Project makes its
/// own (`agents.cards`), as `read_in` reaches them there, and
/// `read_on_machines` on the other machines, all at once; one that moves
/// or changes its Apps now, or whose machine is away, is left out. An Agent of a Project its Person has not trusted
/// gets none, as it is told of no turn of theirs ([`watched`]): it writes
/// to a Task whose ID its Person gave it.
pub async fn cards(call: &Call) -> Vec<TaskCard> {
    let here = call.project();
    let author = call.participant();
    if author.agent().is_some() && !here.trusted() {
        return Vec::new();
    }
    let reads = here
        .neighbours()
        .await
        .into_iter()
        .map(|(project, _)| async move {
            let read = here.read_in(project, "cards", author, Value::Null).await;
            read.and_then(decode::<Vec<TaskCard>>)
                .unwrap_or_else(|refusal| {
                    tracing::info!(%project, %refusal, "a Project gave no cards");
                    Vec::new()
                })
        });
    let far = here.read_on_machines("cards", author, Value::Null);
    let (near, far) = futures::join!(join_all(reads), far);
    let far = far.into_iter().filter_map(|read| {
        let read = (decode::<Vec<TaskCard>>(read))
            .inspect_err(|refusal| tracing::info!(%refusal, "a machine gave cards amiss"));
        // Each says it is of another machine, whatever that one said.
        let named = |card: TaskCard| {
            let machine = (card.machine.as_deref()).map(banda_kernel::clean_name);
            let machine = machine.filter(|name| !name.is_empty());
            let machine = machine.unwrap_or_else(|| ANOTHER.to_owned());
            TaskCard {
                machine: Some(machine),
                ..card
            }
        };
        Some(read.ok()?.into_iter().map(named).collect::<Vec<_>>())
    });
    let mut cards: Vec<_> = near.into_iter().chain(far).flatten().collect();
    cards.sort_by_key(|card| std::cmp::Reverse(card.updated_at));
    cards.truncate(CARDS);
    cards
}

/// What a card of another machine says of it, when that machine gave
/// itself no name.
const ANOTHER: &str = "another machine";

/// How many cards an Agent gets at most, the latest: it reads them all,
/// and each Task in No Project is a Project of its own.
pub const CARDS: usize = 50;

/// `threads`, the Tasks of `project`, named `name`, as their cards, the
/// latest `CARDS` of those not archived, at `now`; one whose Plan waits
/// for its Person is theirs once seen, where `holds` (`counts::counted`).
pub fn cards_of(
    project: ProjectId,
    name: &str,
    threads: &[ListedThread],
    now: i64,
    holds: bool,
) -> Vec<TaskCard> {
    let kept = threads.iter().filter(|task| !task.is_archived());
    let card = |task: &ListedThread| {
        let plan = crate::plans::stands(&task.thread.plan);
        TaskCard {
            task: task.thread.id,
            title: counts::shown_title(task).to_owned(),
            project,
            project_name: name.to_owned(),
            harness: task.thread.harness.clone(),
            stands: counts::counted(task, now, holds),
            plan: plan.map(|step| step.text.clone()),
            updated_at: task.thread.updated_at,
            machine: None,
        }
    };
    kept.take(CARDS).map(card).collect()
}

/// The effect that carries an asked turn's answer back to the Project of
/// the Task that asked.
pub const ANSWER: &str = "answer-elsewhere";

/// A Task of this machine, by its Project.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[ts(export_to = "agents/")]
pub struct Place {
    pub project: ProjectId,
    pub thread: ThreadId,
}

/// The Task of another Project that wrote a turn's message: the one that
/// asked, or the one that answers; their titles as they were; and, for
/// one that asked, the Tasks that wait for it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS, JsonSchema)]
#[ts(export_to = "agents/")]
pub struct Asker {
    pub place: Place,
    pub project_name: String,
    pub title: String,
    #[serde(default)]
    #[ts(optional, as = "Option<Vec<Place>>")]
    pub chain: Vec<Place>,
    /// For one that answers: the turn whose answer it is, kept once.
    #[serde(default)]
    #[ts(optional)]
    pub answers: Option<TurnId>,
    /// For one that asked from another machine of the Person's network:
    /// that machine's name, as it was.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub machine: Option<String>,
}

impl From<&Asker> for FromTask {
    fn from(by: &Asker) -> Self {
        FromTask {
            project: by.place.project,
            thread: by.place.thread,
            project_name: by.project_name.clone(),
            title: by.title.clone(),
        }
    }
}

/// What `asked` takes: the message for `thread`, from `asker`, and
/// whether the Person trusts the Project it comes from.
#[derive(Clone, Deserialize, Serialize, TS, JsonSchema)]
#[ts(export_to = "agents/")]
pub struct Asked {
    thread: ThreadId,
    text: String,
    asker: Asker,
    trusted: bool,
    /// It tells, and waits for no reply.
    #[serde(default)]
    #[ts(optional, as = "Option<bool>")]
    tells: bool,
}

/// What `answered` takes: the answer for `thread`, from `answerer`.
#[derive(Deserialize, Serialize, TS, JsonSchema)]
#[ts(export_to = "agents/")]
pub struct Answered {
    thread: ThreadId,
    text: String,
    answerer: Asker,
}

/// The [`ANSWER`] effect: `text`, the answer of this Project's Task
/// `thread`, titled `title`, which goes to `to`, by `agent`, under `id`.
#[derive(Deserialize, Serialize)]
struct Answer {
    id: CommandId,
    agent: AgentId,
    to: Place,
    turn: TurnId,
    thread: ThreadId,
    title: String,
    text: String,
}

/// The Agent of the call's Task asks `thread` of `project`, another
/// Project of this machine or another, or tells it, as `opener` says:
/// only with words, into a Task there is. `named` is this machine's name,
/// which a Project of another machine shows.
pub async fn write_to(
    call: &Call,
    agent: AgentId,
    (project, thread): (ProjectId, ThreadId),
    message: Message,
    opener: Opener,
    named: Option<String>,
) -> Result<Sent, Refusal> {
    if !message.images.is_empty() {
        return Err(Refusal::invalid(
            "A message to another Project's Task carries words only.",
        ));
    }
    let here = call.project();
    let id = here.id();
    let (from, title, chain) = here
        .read(move |sql| {
            let from = rules::to_thread::own_thread(store::thread_of(sql, agent)?)?;
            let title = store::title(sql, from)?.unwrap_or_default();
            // What it tells waits for nothing: no chain goes with it.
            let chain = match opener {
                Opener::Tell => Vec::new(),
                _ => chain_of(sql, id, from)?,
            };
            Ok((from, title, chain))
        })
        .await?;
    let asked = Asked {
        thread,
        text: message.text,
        asker: Asker {
            place: Place {
                project: id,
                thread: from,
            },
            project_name: here.name(),
            title,
            chain,
            answers: None,
            machine: named,
        },
        trusted: here.trusted(),
        tells: opener == Opener::Tell,
    };
    let params = serde_json::to_value(&asked).map_err(|_| Refusal::internal())?;
    let id = call.command_id()?;
    let sent = here.deliver(project, id, "asked", call.participant(), params);
    match sent.await {
        Ok(sent) => serde_json::from_value(sent).map_err(|_| Refusal::internal()),
        // Its machine does not answer now: the message waits here, and
        // goes as it does, or Banda tells the Agent it did not (ADR
        // 0166, decision 6).
        Err(refused) if refused == banda_kernel::machine_away() => {
            let key = format!("ask:{from}");
            let ask = Ask {
                id,
                agent,
                to: project,
                asked,
            };
            call.command(move |tx| tx.enqueue(ASK, &key, &ask)).await?;
            Ok(Sent {
                thread,
                turn: None,
                item: None,
                held: false,
                paused: Some(away()),
            })
        }
        Err(refused) => Err(refused),
    }
}

/// What an Agent is told of its message to a Task whose machine does not
/// answer now.
fn away() -> String {
    format!(
        "That Task's machine does not answer now: the message waits here up to {MINUTES} \
         minutes, and Banda tells you how it went."
    )
}

/// How long a message, an answer or Banda's word waits for the machine
/// of the Task it goes to (ADR 0166, decision 6; Roma, 2026-12-08: ten
/// minutes, as a move does), in minutes.
const MINUTES: u64 = 10;

/// That, as the outbox counts it.
pub const WAITS_FOR: std::time::Duration = std::time::Duration::from_secs(MINUTES * 60);

/// What goes to another Project's Task, carried from this one's outbox:
/// replayed after a restart, and tried for [`WAITS_FOR`].
pub const CARRIED: [&str; 4] = [ANSWER, ENDED, SAID, ASK];

/// The effect that carries an Agent's message to a Task whose machine did
/// not answer as it was sent.
pub const ASK: &str = "ask-elsewhere";

/// The [`ASK`] effect: `asked`, for the Project `to`, by `agent`, under
/// the command `id` it was sent with, so it arrives once.
#[derive(Deserialize, Serialize)]
struct Ask {
    id: CommandId,
    agent: AgentId,
    to: ProjectId,
    asked: Asked,
}

/// Carries a message that waits for its machine. As it arrives, or is
/// refused there, the Agent that wrote is told so in its Task. It goes
/// with its Project's trust as it stands now, under the command it was
/// sent with: one whose answer was lost on the way goes again under it,
/// and that machine keeps it once.
pub async fn carry_ask(project: ModuleProject, effect: &Effect) -> Outcome {
    let Ok(Ask {
        id,
        agent,
        to,
        mut asked,
    }) = serde_json::from_value(effect.payload.clone())
    else {
        return Outcome::Fail("a message for another machine's Task that reads amiss".into());
    };
    asked.trusted = project.trusted();
    let (thread, from) = (asked.thread, asked.asker.place.thread);
    let Ok(params) = serde_json::to_value(&asked) else {
        return Outcome::Fail("a message that cannot be written".into());
    };
    let carried = deliver_once_more(&project, to, (id, Some(id)), "asked", agent, params).await;
    let says = match carried {
        Ok(sent) => {
            let waits = match serde_json::from_value::<Sent>(sent) {
                Ok(Sent { held: true, .. }) => {
                    " It waits there for that Task's Person to let it in."
                }
                Ok(Sent {
                    paused: Some(_), ..
                }) => " That Task's queue is paused.",
                _ => "",
            };
            format!(
                "Your message to the Task {thread} was delivered: its machine answers again.{waits}"
            )
        }
        Err(refused) if refused.code == Code::MayHaveRun => format!(
            "Your message to the Task {thread} may not have been delivered: {}",
            refused.message
        ),
        Err(refused) if refused.code.is_final() => format!(
            "Your message to the Task {thread} was not delivered: {}",
            refused.message
        ),
        Err(refused) => return Outcome::Retry(refused.message),
    };
    match project.write(move |tx| waits::tell(tx, from, &says)).await {
        Ok(()) => Outcome::Done,
        Err(error) => Outcome::Retry(error.to_string()),
    }
}

/// Tells the Agent whose message waited for its machine past
/// [`WAITS_FOR`] that it was not delivered.
pub fn settle_ask(tx: &mut Tx<'_>, effect: &Effect) -> Result<(), Error> {
    let Ok(Ask { asked, .. }) = serde_json::from_value::<Ask>(effect.payload.clone()) else {
        return Ok(());
    };
    let says = format!(
        "Your message to the Task {} was not delivered: its machine did not answer within \
         {MINUTES} minutes.",
        asked.thread
    );
    waits::tell(tx, asked.asker.place.thread, &says)
}

/// What a Project does with a message from an Agent of a Project its
/// Person has not trusted (ADR 0166, decision 3).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[ts(export_to = "agents/")]
pub enum Inbound {
    /// It goes into the Task's queue.
    Accept,
    /// It waits in the Task for the Person's yes.
    Hold,
    /// Its sender hears at once that it was refused.
    Refuse,
}

/// What this Project does with messages from other Projects' Agents, as
/// `agents.inbound` answers.
#[derive(Serialize, TS)]
#[ts(export_to = "agents/")]
pub struct Inbounds {
    /// From every such Project it says nothing else of: `hold` unless
    /// set.
    pub untrusted: Inbound,
    /// From the Projects it says something of, as "always from this
    /// Project" does: that holds whether its Person trusts them or not.
    pub projects: Vec<InboundFrom>,
}

/// What a Project does with messages from one other Project.
#[derive(Serialize, TS)]
#[ts(export_to = "agents/")]
pub struct InboundFrom {
    pub project: ProjectId,
    /// Its name, when it is open on this machine.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub name: Option<String>,
    pub says: Inbound,
}

/// What `agents.set_inbound` takes.
#[derive(Deserialize, TS, JsonSchema)]
#[serde(deny_unknown_fields)]
#[ts(export_to = "agents/")]
pub struct SetInbound {
    /// The Project whose messages it is about; left out, every Project
    /// not trusted that nothing else is said of.
    #[serde(default)]
    #[ts(optional)]
    pub project: Option<ProjectId>,
    /// What to do with them; left out, what was said is forgotten, and
    /// the Project holds them again.
    #[serde(default)]
    #[ts(optional)]
    pub says: Option<Inbound>,
}

/// What this Project does with a message from `sender`, a Project its
/// Person trusts or not: what it says of that one goes first. With
/// nothing said of it, one they trust is taken, and any other goes by
/// what is said of them all, and waits for their yes when nothing is
/// (ADR 0166, decision 3).
fn says(sql: &Connection, sender: Option<ProjectId>, trusted: bool) -> Result<Inbound, Error> {
    let of_one = match sender {
        Some(sender) => store::inbound(sql, Some(sender))?,
        None => None,
    };
    Ok(match of_one {
        Some(says) => says,
        None if trusted => Inbound::Accept,
        None => store::inbound(sql, None)?.unwrap_or(Inbound::Hold),
    })
}

/// What this Project does with messages from Projects not trusted.
pub async fn inbound(call: &Call) -> Result<Inbounds, Refusal> {
    let here = call.project();
    let read = |sql: &Connection| Ok((says(sql, None, false)?, store::inbounds(sql)?));
    let (untrusted, said) = here.read(read).await?;
    let names: std::collections::HashMap<_, _> = here.neighbours().await.into_iter().collect();
    let projects = said.into_iter().map(|(project, says)| InboundFrom {
        project,
        name: names.get(&project).cloned(),
        says,
    });
    Ok(Inbounds {
        untrusted,
        projects: projects.collect(),
    })
}

/// Takes what another Project's Agent asks a Task of this one.
pub async fn asked(call: Call, mut asked: Asked) -> Result<Sent, Refusal> {
    // The machine it wrote from is said only of another machine, and
    // cleaned as a window cleans a machine's name.
    asked.asker.machine = (asked.asker.machine.take())
        .filter(|_| call.delivered_from_machine().is_some())
        .map(|name| banda_kernel::clean_name(&name))
        .filter(|name| !name.is_empty());
    let sender = asked.asker.place.project;
    let author = from_elsewhere(&call, Some(sender))?;
    let here = call.project().clone();
    call.command(
        move |tx| match says(tx.sql(), Some(sender), asked.trusted)? {
            Inbound::Accept => let_in(tx, author, asked),
            Inbound::Hold => hold(tx, author, asked),
            Inbound::Refuse => Err(Refusal::forbidden(format!(
                "The Project \"{}\" takes no message from your Project: its Person said so.",
                here.name()
            ))
            .into()),
        },
    )
    .await
}

/// Writes what `author`, another Project's Agent, asks or tells a Task of
/// this one, into its queue.
fn let_in(tx: &mut Tx<'_>, author: Participant, asked: Asked) -> Result<Sent, Error> {
    let Asked {
        thread,
        text,
        asker,
        tells,
        ..
    } = asked;
    // Whether it may is `send`'s to say, of the chain `asker` brought.
    let opener = match tells {
        true => Opener::Tell,
        false => Opener::Asked,
    };
    write(tx, author, thread, text, (opener, asker))
}

/// A message that waits for the Person's yes, and who wrote it.
#[derive(Deserialize, Serialize)]
pub struct Held {
    asked: Asked,
    author: Participant,
}

/// The App whose Question asks for a held message: this one, which acts
/// on the answer itself.
const APP: &str = "agents";

/// The answers that Question offers, by their IDs.
const IN: &str = "in";
/// And every message of its Project after it (`Inbound::Accept`).
const ALWAYS: &str = "always";
const REFUSE: &str = "refuse";

/// How much of the sender's title and of its Project's name the Question
/// says, and of its message in its quiet line, in characters: its title,
/// with the name of the machine it came from, and that line fit what an
/// App's Question may be (`asks.rs`).
const FROM: usize = 58;
const TEXT: usize = 299;

/// How much of the sender's Project's name the "always" answer says, so
/// its name fits what an App's answer may be (`asks.rs`).
const ALWAYS_FROM: usize = 12;

/// How many messages a Task holds at most, and one of each Task that
/// writes: the rest are refused at once, so no Agent fills a Task with
/// Questions.
const HELD: usize = 3;

/// The line a held message's card says under the word Held: its sender's
/// Task by its title, when it has one, and its words, on one line.
fn held_line(title: &str, text: &str) -> String {
    let line = match one_line(title) {
        title if title.is_empty() => one_line(text),
        title => format!("{title}: {}", one_line(text)),
    };
    start(&line, TEXT)
}

/// Holds what `author`, an Agent of a Project its Person has not trusted,
/// asks or tells a Task of this one: the Task asks its Person whether to
/// let it in, in the turn that runs or its latest.
fn hold(tx: &mut Tx<'_>, author: Participant, asked: Asked) -> Result<Sent, Error> {
    let thread = asked.thread;
    if store::thread(tx.sql(), thread)?.is_none() {
        return Err(Refusal::not_found("There is no such Task.").into());
    }
    let turn = match store::running(tx.sql(), thread)? {
        Some(running) => Some(running.id),
        None => store::latest_ended(tx.sql(), thread)?,
    };
    let Some(turn) = turn else {
        return Err(Refusal::conflict(
            "That Task has had no turn yet: it takes no message from a Project its Person has \
             not trusted.",
        )
        .into());
    };
    let from = &asked.asker;
    let held = store::held_of(tx.sql(), thread)?;
    if held.iter().any(|held| held.asked.asker.place == from.place) {
        return Err(Refusal::conflict(
            "Your earlier message to that Task still waits for its Person's yes: write to it \
             once they answered.",
        )
        .into());
    }
    if held.len() >= HELD {
        return Err(Refusal::conflict(format!(
            "That Task holds {HELD} messages for its Person's yes already: it takes no more \
             until they answer."
        ))
        .into());
    }
    let on = (from.machine.as_deref())
        .map(|machine| format!(" on {machine}"))
        .unwrap_or_default();
    let title = format!(
        "Let in a message from \"{}\" in {}{on}, a Project you have not trusted?",
        start(&one_line(&from.title), FROM),
        start(&one_line(&from.project_name), FROM),
    );
    let note = start(&one_line(&asked.text), TEXT);
    let answer = |id: &str, name: &str, allows| Choice {
        id: id.to_owned(),
        name: name.to_owned(),
        allows,
        always: id == ALWAYS,
    };
    let always = format!(
        "Let it in, and always from {}",
        start(&one_line(&from.project_name), ALWAYS_FROM)
    );
    let choices = vec![
        answer(IN, "Let it in", true),
        answer(ALWAYS, &always, true),
        answer(REFUSE, "Refuse", false),
    ];
    let item = ItemId::new();
    let question = (
        title,
        Some(note),
        choices,
        Some(held_line(&from.title, &asked.text)),
    );
    crate::asks::write(tx, author, thread, turn, item, question, APP.to_owned())?;
    store::keep_held(tx.sql(), item, thread, &Held { asked, author }, tx.now())?;
    Ok(Sent {
        thread,
        turn: Some(turn),
        item: Some(item),
        held: true,
        paused: crate::paused(tx.sql(), thread)?,
    })
}

/// The Person answered the Question `item` with `choice`: when it asks
/// for a held message, that goes into its Task's queue, by the rules as
/// they stand now, or its sender is told it was refused.
pub fn decided(tx: &mut Tx<'_>, item: ItemId, choice: &str) -> Result<(), Error> {
    let Some((thread, Held { asked, author })) = store::take_held(tx.sql(), item)? else {
        // The Question came with a Task that moved or was forked, and its
        // message stayed behind, refused: nothing is there to let in.
        let ours = |body| matches!(body, Body::Question { app: Some(app), .. } if app == APP);
        if choice != REFUSE && store::item(tx.sql(), item)?.is_some_and(|(_, item)| ours(item.body))
        {
            return Err(Refusal::conflict(
                "That message is held no longer: its Task moved or was copied since, and its \
                 sender was told it was not let in. Refuse it to close this.",
            )
            .into());
        }
        return Ok(());
    };
    match choice {
        IN => {}
        // "Always" lets in what its Project writes from now on, to any
        // Task of this one: it trusts nothing. What is held of it
        // already stays for its own answer.
        ALWAYS => {
            let from = Some(asked.asker.place.project);
            store::set_inbound(tx.sql(), from, Some(Inbound::Accept))?;
        }
        _ => return refused(tx, thread, &asked.asker, "was refused by its Person"),
    }
    take_in(
        tx,
        author,
        thread,
        asked,
        "was let in by its Person, but not taken",
    )
}

/// Lets a message that was held into `thread`'s queue. A rule that refuses
/// it now is the sender's to hear, as `how` it went and why, not the
/// Person's: their answer stands.
fn take_in(
    tx: &mut Tx<'_>,
    author: Participant,
    thread: ThreadId,
    asked: Asked,
    how: &str,
) -> Result<(), Error> {
    let sender = asked.asker.clone();
    match let_in(tx, author, asked) {
        Ok(_) => Ok(()),
        Err(Error::Refused(why)) => {
            let how = format!("{how}: {}", why.message);
            refused(tx, thread, &sender, how.trim_end_matches('.'))
        }
        Err(error) => Err(error),
    }
}

/// How long a message waits for the Person's yes, in milliseconds: a
/// day (ADR 0166, decision 3; Roma's call). Then it is let go.
pub const HELD_FOR: i64 = 24 * 60 * 60 * 1000;

/// The Questions whose held message has waited its day by `now`.
pub fn overdue(sql: &Connection, now: i64) -> Result<Vec<ItemId>, Error> {
    store::held_before(sql, now - HELD_FOR)
}

/// The message the Question `item` asks for waited a day with no answer:
/// it is held no longer and the Question closes, as the Task's own Agent's
/// act. One whose Project this one accepts by now, as "always" said for
/// another of its messages, goes in; any other is refused, and its sender
/// told. One answered meanwhile stays as it is.
pub fn let_go(tx: &mut Tx<'_>, item: ItemId) -> Result<(), Error> {
    let Some((thread, Held { asked, author })) = store::take_held(tx.sql(), item)? else {
        return Ok(());
    };
    let closer = store::agent_of(tx.sql(), thread)?.map_or(author, Participant::Agent);
    crate::questions::withdrawn(tx, closer, item)?;
    if says(tx.sql(), Some(asked.asker.place.project), false)? == Inbound::Accept {
        return take_in(tx, author, thread, asked, "was not taken");
    }
    let how = "was not let in: its Person did not answer within a day";
    refused(tx, thread, &asked.asker, how)
}

/// The messages held for `thread` are refused: all of them, as it leaves
/// this Project, deleted or moved; or with `gone`, those whose Question
/// went with the entries its Person took back.
pub fn left(tx: &mut Tx<'_>, thread: ThreadId, gone: bool) -> Result<(), Error> {
    for Held { asked, .. } in store::take_held_of(tx.sql(), thread, gone)? {
        refused(
            tx,
            thread,
            &asked.asker,
            "was not let in: its Task went on without it",
        )?;
    }
    Ok(())
}

/// The effect that carries Banda's word to a Task of another Project.
pub const SAID: &str = "said-elsewhere";

/// What `said` takes: Banda's word `says`, for `thread`'s Agent.
#[derive(Deserialize, Serialize, TS, JsonSchema)]
#[ts(export_to = "agents/")]
pub struct Noticed {
    thread: ThreadId,
    says: String,
}

/// The [`SAID`] effect: `said`, for a Task of the Project `to`, by
/// `agent`, under `id`.
#[derive(Deserialize, Serialize)]
struct Say {
    id: CommandId,
    agent: AgentId,
    to: ProjectId,
    said: Noticed,
}

/// Queues for `sender` that its message to `thread` came to nothing, as
/// `how` says.
fn refused(tx: &mut Tx<'_>, thread: ThreadId, sender: &Asker, how: &str) -> Result<(), Error> {
    let Some((title, agent)) = store::title_and_agent(tx.sql(), thread)? else {
        return Ok(());
    };
    let title = start(&one_line(&title), FROM);
    let say = Say {
        id: CommandId::new(),
        agent,
        to: sender.place.project,
        said: Noticed {
            thread: sender.place.thread,
            says: format!(
                "Your message to Task \"{title}\" {how}. Nothing more comes of it, and no \
                 watch is set."
            ),
        },
    };
    tx.enqueue(SAID, &format!("said:{}", sender.place.thread), &say)
}

/// Carries Banda's queued word to its Project.
pub async fn carry_said(project: ModuleProject, effect: &Effect) -> Outcome {
    let Ok(Say {
        id,
        agent,
        to,
        said,
    }) = serde_json::from_value(effect.payload.clone())
    else {
        return Outcome::Fail("Banda's word for another Project's Task that reads amiss".into());
    };
    let Ok(params) = serde_json::to_value(&said) else {
        return Outcome::Fail("Banda's word that cannot be written".into());
    };
    arrive(&project, to, id, "said", agent, params, false).await
}

/// Takes Banda's word of another Project's Task for one of this
/// Project's, and tells its Agent. A Task that went to another Project
/// of this machine meanwhile hears it there, as an answer does.
pub async fn said(call: Call, said: Noticed) -> Result<(), Refusal> {
    let author = from_elsewhere(&call, None)?;
    let (thread, says) = (said.thread, said.says.clone());
    let went = call
        .command(move |tx| {
            if store::thread(tx.sql(), thread)?.is_none() {
                return store::went_to(tx.sql(), thread);
            }
            waits::tell(tx, thread, &says)?;
            Ok(None)
        })
        .await?;
    if let Some(to) = went {
        let params = serde_json::to_value(&said).map_err(|_| Refusal::internal())?;
        let on = call
            .project()
            .deliver(to, CommandId::new(), "said", author, params);
        on.await?;
    }
    Ok(())
}

/// Takes the answer a Task of another Project gives one of this Project's
/// Tasks, which asked it, once. A Task that went to another Project of
/// this machine meanwhile gets it there; one deleted, none.
pub async fn answered(call: Call, answered: Answered) -> Result<(), Refusal> {
    // From an agents App alone, as `deliver` carries it, of this machine
    // or another: from the Project that answers, or on from one its Task
    // left.
    let author = from_elsewhere(&call, None)?;
    let Answered {
        thread,
        text,
        answerer,
    } = &answered;
    let (thread, text, answerer) = (*thread, text.clone(), answerer.clone());
    let went = call
        .command(move |tx| {
            if store::thread(tx.sql(), thread)?.is_none() {
                return store::went_to(tx.sql(), thread);
            }
            if let Some(turn) = answerer.answers
                && store::answer_kept(tx.sql(), turn)?
            {
                return Ok(None);
            }
            write(tx, author, thread, text, (Opener::Answered, answerer))?;
            Ok(None)
        })
        .await?;
    if let Some(to) = went {
        let params = serde_json::to_value(&answered).map_err(|_| Refusal::internal())?;
        let on = call
            .project()
            .deliver(to, CommandId::new(), "answered", author, params);
        on.await?;
    }
    Ok(())
}

/// Writes `text` into `thread` as from `author`, the Agent of `by`'s Task
/// of another Project, which asks or answers, and keeps who that is.
fn write(
    tx: &mut Tx<'_>,
    author: Participant,
    thread: ThreadId,
    text: String,
    (opener, by): (Opener, Asker),
) -> Result<Sent, Error> {
    let message = Message {
        text,
        images: Vec::new(),
    };
    let target = Target::Thread(thread);
    let from = By {
        opener,
        thread: by.place.thread,
        // A Task's ID is no other Project's: the chain is read by it.
        chain: by.chain.iter().map(|place| place.thread).collect(),
        elsewhere: Some(Box::new(FromTask::from(&by))),
    };
    let sent = crate::send(
        tx,
        author,
        target,
        message,
        None,
        false,
        Some(from),
        &Fence::not_built(),
    )?;
    if let Some(turn) = sent.turn {
        store::keep_asker(tx.sql(), turn, &by)?;
    }
    Ok(sent)
}

/// The Agent that writes, carried by `deliver` from another Project:
/// from `from`, when it names one.
fn from_elsewhere(call: &Call, from: Option<ProjectId>) -> Result<Participant, Refusal> {
    let author = call.participant();
    let carried = call.delivered_from();
    if author.agent().is_none() || carried.is_none() || from.is_some_and(|f| carried != Some(f)) {
        return Err(forbidden());
    }
    Ok(author)
}

fn forbidden() -> Refusal {
    Refusal::forbidden("Only an Agent's message from another Project arrives so.")
}

/// Queues `text`, the answer of `turn`, an asked turn that ended, when a
/// Task of another Project asked it.
pub fn answer(tx: &mut Tx<'_>, turn: &store::Turn, text: &str) -> Result<bool, Error> {
    let Some(asker) = store::asker_of_turn(tx.sql(), turn.id)? else {
        return Ok(false);
    };
    let title = store::title(tx.sql(), turn.thread)?.unwrap_or_default();
    let answer = Answer {
        id: CommandId::new(),
        agent: turn.agent,
        to: asker.place,
        turn: turn.id,
        thread: turn.thread,
        title,
        text: text.to_owned(),
    };
    tx.enqueue(ANSWER, &asker.place.thread.to_string(), &answer)?;
    Ok(true)
}

/// Carries a queued answer to its Project. One that cannot arrive, as to
/// a Project removed, is let go of; one that may yet, is tried again.
pub async fn carry(project: ModuleProject, effect: &Effect) -> Outcome {
    let Ok(Answer {
        id,
        agent,
        to,
        turn,
        thread,
        title,
        text,
    }) = serde_json::from_value(effect.payload.clone())
    else {
        return Outcome::Fail("an answer of another Project's Task that reads amiss".into());
    };
    let answered = Answered {
        thread: to.thread,
        text,
        answerer: Asker {
            place: Place {
                project: project.id(),
                thread,
            },
            project_name: project.name(),
            title,
            chain: Vec::new(),
            answers: Some(turn),
            machine: None,
        },
    };
    let Ok(params) = serde_json::to_value(&answered) else {
        return Outcome::Fail("an answer that cannot be written".into());
    };
    arrive(&project, to.project, id, "answered", agent, params, true).await
}

/// Carries `params` to `method` of `to` as `agent`'s, under `id`. What
/// cannot arrive, as in a Project removed, is let go of; what may yet, is
/// tried again.
async fn arrive(
    project: &ModuleProject,
    to: ProjectId,
    id: CommandId,
    method: &str,
    agent: AgentId,
    params: Value,
    once: bool,
) -> Outcome {
    // A run cut short left its receipt there unsure: what `answered` and
    // `ended` write is written whole or not at all, and each keeps what
    // it takes once, so it is carried again under a new command. What
    // is not taken `once`, as Banda's word, is let go of there: said
    // twice, it would open two turns.
    let again = once.then(CommandId::new);
    match deliver_once_more(project, to, (id, again), method, agent, params).await {
        Ok(_) => Outcome::Done,
        Err(refused) if refused.code.is_final() => {
            tracing::warn!(%refused, method, "nothing arrived in another Project's Task");
            Outcome::Done
        }
        Err(refused) => Outcome::Retry(refused.message),
    }
}

/// Delivers `params` to `method` of `to` as `agent`'s under the first
/// command of `ids`; one that may have run there and did not say goes
/// once more, at once, under the second, where there is one.
async fn deliver_once_more(
    project: &ModuleProject,
    to: ProjectId,
    (id, again): (CommandId, Option<CommandId>),
    method: &str,
    agent: AgentId,
    params: Value,
) -> Result<Value, Refusal> {
    let author = Participant::Agent(agent);
    let carried = (project.deliver(to, id, method, author, params.clone())).await;
    match (carried, again) {
        (Err(refused), Some(again)) if refused.code == Code::MayHaveRun => {
            project.deliver(to, again, method, author, params).await
        }
        (carried, _) => carried,
    }
}

/// The effect that carries to a Task of another Project that a turn of
/// the Task it waits for ended, or that it left.
pub const ENDED: &str = "ended-elsewhere";

/// What `watched` takes: `watcher` waits for a turn of `thread` to end,
/// and whether the Person trusts the Project it is of.
#[derive(Deserialize, Serialize, TS, JsonSchema)]
#[ts(export_to = "agents/")]
pub struct Watched {
    thread: ThreadId,
    watcher: Place,
    trusted: bool,
}

/// What `ended` takes: a turn of `on`, which `thread` waits for, ended,
/// as `news` says; with none, the wait only ends.
#[derive(Deserialize, Serialize, TS, JsonSchema)]
#[ts(export_to = "agents/")]
pub struct Ended {
    thread: ThreadId,
    on: ThreadId,
    #[serde(default)]
    #[ts(optional)]
    news: Option<String>,
}

/// The [`ENDED`] effect: `ended`, for a Task of the Project `to`, by
/// `agent`, the watched Task's, under `id`.
#[derive(Deserialize, Serialize)]
struct End {
    id: CommandId,
    agent: AgentId,
    to: ProjectId,
    ended: Ended,
}

/// The Agent of the call's Task, `agent`, waits for a turn of `thread`
/// of `project`, another Project of this machine, to end: that Project
/// keeps who watches, and this one that its Task waits.
pub async fn watch(
    call: &Call,
    agent: AgentId,
    project: ProjectId,
    thread: ThreadId,
) -> Result<Waiting, Refusal> {
    let here = call.project();
    let author = call.participant();
    // Kept here first: news of a wait this Project has not kept yet is
    // dropped as it arrives.
    let own = call
        .command(move |tx| {
            let own = rules::to_thread::own_thread(store::thread_of(tx.sql(), agent)?)?;
            waits::on_task_elsewhere(tx, author, own, thread)?;
            Ok(own)
        })
        .await?;
    let watched = Watched {
        thread,
        watcher: Place {
            project: here.id(),
            thread: own,
        },
        trusted: here.trusted(),
    };
    let params = serde_json::to_value(&watched).map_err(|_| Refusal::internal())?;
    let waiting = here
        .deliver(project, call.command_id()?, "watched", author, params)
        .await;
    match waiting {
        Ok(waiting) => serde_json::from_value(waiting).map_err(|_| Refusal::internal()),
        // No one watches there: it waits for nothing.
        Err(refused) => {
            here.write(move |tx| waits::ended_elsewhere(tx, author, own, thread, None))
                .await?;
            Err(refused)
        }
    }
}

/// Keeps that a Task of another Project waits for a turn of one of this
/// Project's to end, and says whether one goes on now.
pub async fn watched(call: Call, watched: Watched) -> Result<Waiting, Refusal> {
    let Watched {
        thread,
        watcher,
        trusted,
    } = watched;
    from_elsewhere(&call, Some(watcher.project))?;
    // Its news says what the Task replied: as for a message, not to a
    // Project its Person does not trust.
    if !trusted {
        return Err(Refusal::forbidden(format!(
            "The Project \"{}\" tells another Project's Agent of its Tasks only once its \
             Person trusts yours.",
            call.project().name()
        )));
    }
    call.command(move |tx| {
        if store::thread(tx.sql(), thread)?.is_none() {
            return Err(Refusal::not_found("There is no such Task.").into());
        }
        store::keep_watcher(tx.sql(), thread, watcher)?;
        let goes_on = store::goes_on(tx.sql(), thread)?;
        Ok(Waiting { goes_on })
    })
    .await
}

/// Queues for `watcher`, a Task of another Project, that a turn of
/// `thread`, whose Agent is `agent`, ended, or that it left, as `news`
/// says; with none, for the Task that asked for that turn, whose answer
/// is its news.
pub fn end_watch(
    tx: &mut Tx<'_>,
    agent: AgentId,
    thread: ThreadId,
    watcher: Place,
    news: Option<&str>,
) -> Result<(), Error> {
    let end = End {
        id: CommandId::new(),
        agent,
        to: watcher.project,
        ended: Ended {
            thread: watcher.thread,
            on: thread,
            news: news.map(str::to_owned),
        },
    };
    // In a line of its own: behind one that is tried again, no answer to
    // that Task waits.
    tx.enqueue(ENDED, &format!("watch:{}", watcher.thread), &end)
}

/// Carries a queued end of a watch to its Project.
pub async fn carry_end(project: ModuleProject, effect: &Effect) -> Outcome {
    let Ok(End {
        id,
        agent,
        to,
        ended,
    }) = serde_json::from_value(effect.payload.clone())
    else {
        return Outcome::Fail("the end of another Project's watch that reads amiss".into());
    };
    let Ok(params) = serde_json::to_value(&ended) else {
        return Outcome::Fail("the end of a watch that cannot be written".into());
    };
    arrive(&project, to, id, "ended", agent, params, true).await
}

/// Takes that a turn of another Project's Task ended, for one of this
/// Project's Tasks that waits for it: told once, while it waits still.
/// A Project its Person trusts no longer is told nothing of what that
/// Task replied: its wait only ends.
pub async fn ended(call: Call, ended: Ended) -> Result<(), Refusal> {
    let author = from_elsewhere(&call, None)?;
    let Ended { thread, on, news } = ended;
    let news = news.filter(|_| call.project().trusted());
    call.command(move |tx| waits::ended_elsewhere(tx, author, thread, on, news.as_deref()))
        .await
}

/// The Tasks that wait for `thread`'s answer, as Places: itself, those of
/// this Project up its chain, and the chains another Project's Tasks
/// brought each of them.
pub fn chain_of(sql: &Connection, here: ProjectId, thread: ThreadId) -> Result<Vec<Place>, Error> {
    let (local, mut chain) = waits(sql, thread)?;
    let local = local.into_iter().chain([thread]);
    chain.extend(local.map(|thread| Place {
        project: here,
        thread,
    }));
    chain.sort_by_key(|place| (place.project.to_string(), place.thread.to_string()));
    chain.dedup();
    Ok(chain)
}

/// The Tasks that wait for `thread`'s answer, of this Project and of
/// others, by their IDs, which no two Projects share: what a message from
/// `thread`'s Agent may not go to (ADR 0019, decision 4; ADR 0166,
/// decision 7).
pub fn waiting(sql: &Connection, thread: ThreadId) -> Result<Vec<ThreadId>, Error> {
    let (mut local, chain) = waits(sql, thread)?;
    local.extend(chain.into_iter().map(|place| place.thread));
    Ok(local)
}

/// Those that wait for `thread`'s answer: this Project's Tasks up its
/// chain of asked turns, and those of other Projects the asked turns of
/// it and of each of them brought.
fn waits(sql: &Connection, thread: ThreadId) -> Result<(Vec<ThreadId>, Vec<Place>), Error> {
    let mut local = store::waiting_for(sql, thread)?;
    let mut chain = Vec::new();
    for waiting in local.iter().copied().chain([thread]) {
        for asker in store::askers_waiting_on(sql, waiting)? {
            chain.push(asker.place);
            chain.extend(asker.chain);
        }
    }
    // A turn another Project asked names that Project's Task: it is no
    // Task of this one.
    local.retain(|thread| !chain.iter().any(|place| place.thread == *thread));
    Ok((local, chain))
}

/// Whether an asked turn of `thread` that a Task of another Project waits
/// for goes on: then it does not move (ADR 0098, decision 14).
pub fn awaited_elsewhere(sql: &Connection, thread: ThreadId) -> Result<bool, Error> {
    Ok(!store::askers_waiting_on(sql, thread)?.is_empty())
}
