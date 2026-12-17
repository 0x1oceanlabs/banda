//! The answer a Task gives a Task of another Project that asked it (ADR
//! 0166): queued as the asked turn ends, carried from this Project's
//! outbox, and taken there, once. Where a move brought the two together,
//! it is taken here, as one Task of a Project answers another (#3738).

use super::{Asked, Asker, Place, arrive, come_in, from_elsewhere, not_taken};
use crate::model::{ItemId, ThreadId, TurnId};
use crate::{rules, sent, store};
use banda_kernel::{
    AgentId, Call, CommandId, Effect, Error, ModuleProject, Outcome, Participant, ProjectId,
    Refusal, Tx,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// The effect that carries an asked turn's answer back to the Project of
/// the Task that asked.
pub const ANSWER: &str = "answer-elsewhere";

/// What `answered` takes: the answer for `thread`, from `answerer`, and
/// whether the Person trusts the Project it comes from, as the engine
/// that carries it says, as it does of a message ([`Asked`]); one from
/// before says nothing: unless the Person spoke of its Project by name,
/// it is let in or held, with a Question that says its Banda is older.
#[derive(Deserialize, Serialize, TS, JsonSchema)]
#[ts(export_to = "agents/")]
pub struct Answered {
    thread: ThreadId,
    text: String,
    answerer: Asker,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    trusted: Option<bool>,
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
    #[serde(default)]
    sent: Option<ItemId>,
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
        sent: asker.sent,
    };
    // Not by its Task's ID alone, as its turns are keyed: one that works
    // in this Project too would keep its answer until its turn ends.
    let key = format!("answer:{}", asker.place.thread);
    tx.enqueue(ANSWER, &key, &answer)?;
    Ok(true)
}

/// Carries a queued answer to its Project, saying `named`, this
/// machine's name, for a Project of another machine to show. One that
/// cannot arrive, as to a Project removed, is let go of; one that may yet,
/// is tried again. One to this Project itself is taken here
/// ([`take_answer`]).
pub async fn carry(project: ModuleProject, effect: &Effect, named: Option<String>) -> Outcome {
    let Ok(Answer {
        id,
        agent,
        to,
        turn,
        thread,
        title,
        text,
        sent,
    }) = serde_json::from_value(effect.payload.clone())
    else {
        return Outcome::Fail("an answer of another Project's Task that reads amiss".into());
    };
    let here = project.id();
    let answered = Answered {
        thread: to.thread,
        text,
        answerer: Asker {
            place: Place {
                project: here,
                thread,
            },
            project_name: project.name(),
            title,
            chain: Vec::new(),
            answers: Some(turn),
            machine: named,
            sent,
        },
        trusted: Some(project.trusted()),
    };
    let (to, answered) = if to.project == here {
        let author = Participant::Agent(agent);
        let taken = project.write(move |tx| take_answer(tx, author, answered, here));
        match taken.await {
            Ok(None) => return Outcome::Done,
            Ok(Some(went)) => went,
            Err(error) => return not_taken(error.into(), "answered"),
        }
    } else {
        (to.project, answered)
    };
    let Ok(params) = serde_json::to_value(&answered) else {
        return Outcome::Fail("an answer that cannot be written".into());
    };
    arrive(&project, to, id, "answered", agent, params, true).await
}

/// Takes the answer a Task of another Project gives one of this Project's
/// Tasks, which asked it ([`take_answer`]), or carries it on where that
/// one went.
pub async fn answered(call: Call, mut answered: Answered) -> Result<(), Refusal> {
    // As `asked` takes the machine it was asked from.
    let said = answered.answerer.machine.take();
    answered.answerer.machine =
        rules::message::machine_said(said).filter(|_| call.delivered_from_machine().is_some());
    // From an agents App alone, as `deliver` carries it, of this machine
    // or another: from the Project that answers, or on from one its Task
    // left.
    let author = from_elsewhere(&call, None)?;
    let here = call.project().id();
    let went = call
        .command(move |tx| take_answer(tx, author, answered, here))
        .await?;
    if let Some((to, answered)) = went {
        let params = serde_json::to_value(&answered).map_err(|_| Refusal::internal())?;
        let on = call
            .project()
            .deliver(to, CommandId::new(), "answered", author, params);
        on.await.map_err(Refusal::from)?;
    }
    Ok(())
}

/// Writes `answered`, `author`'s answer, into the Task of this Project,
/// `here`, that asked, once, by the door a message comes in by
/// ([`come_in`]). What that refuses, the Agent that asked hears, once,
/// and the Task that answered nothing: it asked for nothing. An answer of
/// a Task of `here` is no word from outside, and meets no door. A Task
/// that went to another Project of this machine gets it there, by that
/// Project's rule: where, and the answer, for the caller to carry on; one
/// deleted, none.
fn take_answer(
    tx: &mut Tx<'_>,
    author: Participant,
    answered: Answered,
    here: ProjectId,
) -> Result<Option<(ProjectId, Answered)>, Error> {
    let Some(answers) = answered.answerer.answers else {
        return Err(Refusal::invalid("An answer names the turn it answers.").into());
    };
    if store::thread(tx.sql(), answered.thread)?.is_none() {
        let went = store::went_to(tx.sql(), answered.thread)?;
        // None follows its Task to another machine yet (#3960).
        let went = went.filter(|went| went.machine.is_none());
        return Ok(went.map(|went| (went.to, answered)));
    }
    let Answered {
        thread,
        text,
        answerer,
        trusted,
    } = answered;
    if !store::keep_answer(tx.sql(), answers, thread)? {
        return Ok(None);
    }
    if answerer.place.project == here {
        // Of this machine, so it names none.
        let answerer = Asker {
            machine: None,
            ..answerer
        };
        sent::answered(tx, &answerer)?;
        crate::talk::answer_here(tx, author, answerer.place.thread, thread, text)?;
        return Ok(None);
    }
    let asked = Asked {
        thread,
        text,
        asker: answerer.clone(),
        trusted: trusted.unwrap_or(false),
        tells: false,
        quiet: false,
    };
    let refused = "Your Project takes no word from that Task's Project: your Person said so.";
    match come_in(tx, author, asked, trusted, refused) {
        Err(Error::Refused(why)) if why.code.is_final() => {
            let how = format!("was not let in: {}", why.message);
            let how = Some(how.trim_end_matches('.'));
            sent::answer_refused(tx, thread, &answerer, how)?;
        }
        came => _ = came?,
    }
    Ok(None)
}
