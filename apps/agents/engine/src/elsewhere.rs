//! An Agent asks a Task of another Project of this machine, and its answer
//! comes back (ADR 0166, decisions 3, 6 and 7): all of that road is here.
//!
//! - The asking Task's Agent calls `send` with the other Project. Its
//!   engine carries the message there ([`ModuleProject::deliver`]) at once,
//!   so a refusal is the Agent's answer: `asked` takes it.
//! - The asked turn keeps its [`Asker`]: where it came from, and the chain
//!   of Tasks that wait for its answer, here and elsewhere. A Task in that
//!   chain is asked by none of them: no circle, across Projects too.
//! - As the asked turn ends, its answer goes back from this Project's
//!   outbox ([`ANSWER`]), and `answered` takes it there.
//!
//! What another Project's Agent writes runs with the rights it has here,
//! and is never its Person's word (ADR 0083).

use crate::model::{ItemId, Opener, ThreadId, TurnId, TurnState};
use crate::rules;
use crate::store;
use crate::{Message, Sent, Target};
use banda_kernel::{
    Call, CommandId, Effect, Error, Fence, ModuleProject, Outcome, Participant, ProjectId, Refusal,
    Tx,
};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// The effect that carries an asked turn's answer back to the Project of
/// the Task that asked.
pub const ANSWER: &str = "answer-elsewhere";

/// A Task of this machine, by its Project.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export_to = "agents/")]
pub struct Place {
    pub project: ProjectId,
    pub thread: ThreadId,
}

/// The Task of another Project that wrote a turn's message: the one that
/// asked, or the one that answers; their titles as they were; and, for
/// one that asked, the Tasks that wait for it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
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
}

/// What `asked` takes: the message for `thread`, from `asker`, and
/// whether the Person trusts the Project it comes from.
#[derive(Deserialize, Serialize, TS)]
#[ts(export_to = "agents/")]
pub struct Asked {
    thread: ThreadId,
    text: String,
    asker: Asker,
    trusted: bool,
}

/// What `answered` takes: the answer for `thread`, from `answerer`.
#[derive(Deserialize, Serialize, TS)]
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
    agent: banda_kernel::AgentId,
    to: Place,
    turn: TurnId,
    thread: ThreadId,
    title: String,
    text: String,
}

/// The Agent of the call's Task asks `thread` of `project`, another
/// Project of this machine: only with words, into a Task there is.
pub async fn ask(
    call: &Call,
    project: ProjectId,
    thread: ThreadId,
    message: Message,
) -> Result<Sent, Refusal> {
    let Participant::Agent(agent) = call.participant() else {
        return Err(Refusal::invalid(
            "A Person writes in a Task of another Project from that Project.",
        ));
    };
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
            let title = store::thread(sql, from)?
                .map(|t| t.title)
                .unwrap_or_default();
            Ok((from, title, chain_of(sql, id, from)?))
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
        },
        trusted: here.trusted(),
    };
    let params = serde_json::to_value(&asked).map_err(|_| Refusal::internal())?;
    let sent = here
        .deliver(
            project,
            call.command_id()?,
            "asked",
            call.participant(),
            params,
        )
        .await?;
    serde_json::from_value(sent).map_err(|_| Refusal::internal())
}

/// Takes what another Project's Agent asks a Task of this one.
pub async fn asked(call: Call, asked: Asked) -> Result<Sent, Refusal> {
    let Asked {
        thread,
        text,
        asker,
        trusted,
    } = asked;
    let author = from_elsewhere(&call, &asker)?;
    // Until its Person can hold such a message to say yes to (ADR 0166,
    // decision 3), one from a Project they do not trust is refused.
    if !trusted {
        return Err(Refusal::forbidden(format!(
            "The Project \"{}\" takes a message from another Project's Agent only once its \
             Person trusts yours.",
            call.project().name()
        )));
    }
    call.command(move |tx| {
        let title = store::thread(tx.sql(), thread)?
            .map(|t| t.title)
            .ok_or_else(|| Refusal::not_found("There is no such Task."))?;
        // A Task's ID is no other Project's: the chain is read by it.
        let waiting: Vec<ThreadId> = asker.chain.iter().map(|place| place.thread).collect();
        let asks = store::asks(tx.sql(), thread)?;
        rules::to_thread::may_write(asker.place.thread, thread, &title, asks, &waiting)?;
        let by = Some((Opener::Asked, asker.place.thread));
        let message = Message {
            text,
            images: Vec::new(),
        };
        let sent = crate::send(
            tx,
            author,
            Target::Thread(thread),
            message,
            None,
            false,
            by,
            &Fence::not_built(),
        )?;
        keep(tx.sql(), sent.turn, &asker)?;
        Ok(sent)
    })
    .await
}

/// Takes the answer a Task of another Project gives one of this Project's
/// Tasks, which asked it, once. A Task that went to another Project of
/// this machine meanwhile gets it there; one deleted, none.
pub async fn answered(call: Call, answered: Answered) -> Result<(), Refusal> {
    let author = call.participant();
    // From this machine's agents alone, as `deliver` carries it: from the
    // Project that answers, or on from one its Task left.
    if author.agent().is_none() || call.delivered_from().is_none() {
        return Err(forbidden());
    }
    let params = serde_json::to_value(&answered).map_err(|_| Refusal::internal())?;
    let Answered {
        thread,
        text,
        answerer,
    } = answered;
    let went = call
        .command(move |tx| {
            if store::thread(tx.sql(), thread)?.is_none() {
                let went = store::left(tx.sql())?.into_iter();
                let went = went.filter(|went| went.thread == thread && went.machine.is_none());
                return Ok(went.map(|went| went.to).next_back());
            }
            if answerer.answers.is_some() && kept_answer(tx.sql(), &answerer)? {
                return Ok(None);
            }
            let by = Some((Opener::Answered, answerer.place.thread));
            let message = Message {
                text,
                images: Vec::new(),
            };
            let target = Target::Thread(thread);
            let fence = Fence::not_built();
            let sent = crate::send(tx, author, target, message, None, false, by, &fence)?;
            keep(tx.sql(), sent.turn, &answerer)?;
            Ok(None)
        })
        .await?;
    if let Some(to) = went {
        let on = call
            .project()
            .deliver(to, CommandId::new(), "answered", author, params);
        on.await?;
    }
    Ok(())
}

/// The Agent that writes, carried from the Project `from` names, and from
/// no other.
fn from_elsewhere(call: &Call, from: &Asker) -> Result<Participant, Refusal> {
    let author = call.participant();
    if author.agent().is_none() || call.delivered_from() != Some(from.place.project) {
        return Err(forbidden());
    }
    Ok(author)
}

fn forbidden() -> Refusal {
    Refusal::forbidden("Only an Agent's message from another Project arrives so.")
}

/// Queues `text`, the answer of `turn`, which a Task of another Project
/// asked for, as it ended, if one did.
pub fn answer(tx: &mut Tx<'_>, turn: &store::Turn, text: &str) -> Result<bool, Error> {
    let Some(asker) = turn
        .answers()
        .map(|_| of_turn(tx.sql(), turn.id))
        .transpose()?
        .flatten()
    else {
        return Ok(false);
    };
    let title = (store::thread(tx.sql(), turn.thread)?)
        .map(|t| t.title)
        .unwrap_or_default();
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
        },
    };
    let Ok(params) = serde_json::to_value(&answered) else {
        return Outcome::Fail("an answer that cannot be written".into());
    };
    let author = Participant::Agent(agent);
    let mut carried = (project.deliver(to.project, id, "answered", author, params.clone())).await;
    // A run cut short left its receipt there unsure: what `answered` writes
    // is written whole or not at all, and it keeps an answer once, so it
    // is carried again under a new command.
    if carried
        .as_ref()
        .is_err_and(|refused| refused.code == banda_kernel::Code::MayHaveRun)
    {
        let again = CommandId::new();
        carried = (project.deliver(to.project, again, "answered", author, params)).await;
    }
    match carried {
        Ok(_) => Outcome::Done,
        Err(refused) if refused.code.is_final() => {
            tracing::warn!(%refused, "an answer to another Project's Task did not arrive");
            Outcome::Done
        }
        Err(refused) => Outcome::Retry(refused.message),
    }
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
        for asker in askers_waiting_on(sql, waiting)? {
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
    Ok(!askers_waiting_on(sql, thread)?.is_empty())
}

/// Whether the answer `answerer` gives was kept already.
fn kept_answer(sql: &Connection, answerer: &Asker) -> Result<bool, Error> {
    Ok(sql.query_row(
        "SELECT EXISTS (SELECT 1 FROM agents_askers WHERE json_extract(asker, '$.answers') = ?1)",
        params![answerer.answers],
        |row| row.get(0),
    )?)
}

/// The Askers of another Project whose asked turns of `thread` go on.
fn askers_waiting_on(sql: &Connection, thread: ThreadId) -> Result<Vec<Asker>, Error> {
    let mut statement = sql.prepare(
        "SELECT a.asker FROM agents_askers a JOIN agents_turns t ON t.id = a.turn
         WHERE t.thread = ?1 AND t.opener != ?2 AND t.state IN (?3, ?4)",
    )?;
    let words = (
        store::word(Opener::Answered),
        store::word(TurnState::Queued),
        store::word(TurnState::Running),
    );
    let rows = statement.query_map(params![thread, words.0, words.1, words.2], |row| {
        row.get::<_, String>(0)
    })?;
    let mut askers = Vec::new();
    for row in rows {
        askers.push(serde_json::from_str(&row?)?);
    }
    Ok(askers)
}

/// Keeps who of another Project wrote `turn`'s message.
pub fn keep(sql: &Connection, turn: TurnId, asker: &Asker) -> Result<(), Error> {
    sql.execute(
        "INSERT OR REPLACE INTO agents_askers (turn, asker) VALUES (?1, ?2)",
        params![turn, serde_json::to_string(asker)?],
    )?;
    Ok(())
}

/// Who of another Project wrote `turn`'s message, if one did.
pub fn of_turn(sql: &Connection, turn: TurnId) -> Result<Option<Asker>, Error> {
    let found: Option<String> = sql
        .query_row(
            "SELECT asker FROM agents_askers WHERE turn = ?1",
            params![turn],
            |row| row.get(0),
        )
        .optional()?;
    Ok(found.map(|text| serde_json::from_str(&text)).transpose()?)
}

/// Who of another Project wrote the message `item`, if one did.
pub fn of_item(sql: &Connection, item: ItemId) -> Result<Option<Asker>, Error> {
    let found: Option<String> = sql
        .query_row(
            "SELECT a.asker FROM agents_askers a JOIN agents_turns t ON t.id = a.turn
             WHERE t.message = ?1 LIMIT 1",
            params![item],
            |row| row.get(0),
        )
        .optional()?;
    Ok(found.map(|text| serde_json::from_str(&text)).transpose()?)
}
