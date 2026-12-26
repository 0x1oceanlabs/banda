//! The answer a Task gives a Task of another Project that asked it (ADR
//! 0166): queued as the asked turn ends, carried from this Project's
//! outbox, and taken there, once. Where a move brought the two together,
//! it is taken here, as one Task of a Project answers another (#3738).
//! Where the Task that asked left the Project it is carried to, that
//! Project queues it on to where it went, of any machine, as Banda's word
//! goes after its Task ([`sent`]): never inside the call that brought it,
//! which a hop across machines could outlast (#3960).

use super::{Asked, Asker, Place, arrive, come_in, from_elsewhere, not_taken, write};
use crate::model::{ItemId, Opener, ThreadId, TurnId};
use crate::sent::Whose;
use crate::{Sent, rules, sent, starters, store, talk};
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
    /// How many times it was sent on after its Task ([`sent::hop`]).
    #[serde(default)]
    #[ts(optional, as = "Option<u8>")]
    hops: u8,
}

/// The effect that carries an answer on, from a Project the Task that
/// asked for it left, to where it went.
pub const ANSWER_ON: &str = "answer-on";

/// The [`ANSWER_ON`] effect: `answered`, for the Project `to`, by
/// `agent`, the answering Task's Agent, under `id`.
#[derive(Deserialize, Serialize)]
struct On {
    id: CommandId,
    agent: AgentId,
    to: ProjectId,
    answered: Answered,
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
    tx.enqueue(ANSWER, &key(asker.place), &answer)?;
    Ok(true)
}

/// The outbox key of an answer for the Task `to`, carried or carried on.
/// Not its Task's ID alone, as its turns are keyed: one that works in this
/// Project too would keep its answer until its turn ends.
fn key(to: Place) -> String {
    to.line("answer")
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
        hops: 0,
    };
    if to.project == here {
        let author = Participant::Agent(agent);
        let of = project.clone();
        let taken = project.write(move |tx| take_answer(tx, author, answered, (&of, false), None));
        return match taken.await {
            Ok(()) => Outcome::Done,
            Err(error) => not_taken(error.into(), "answered"),
        };
    }
    goes(&project, to.project, id, agent, &answered).await
}

/// Carries on an answer queued for a Task that left this Project
/// ([`ANSWER_ON`]), naming the machine it was given on still.
pub async fn carry_on(project: ModuleProject, effect: &Effect) -> Outcome {
    let Ok(On {
        id,
        agent,
        to,
        answered,
    }) = serde_json::from_value(effect.payload.clone())
    else {
        return Outcome::Fail("an answer carried on that reads amiss".into());
    };
    goes(&project, to, id, agent, &answered).await
}

/// Carries `answered`, `agent`'s, to the Project `to` under `id`.
async fn goes(
    project: &ModuleProject,
    to: ProjectId,
    id: CommandId,
    agent: AgentId,
    answered: &Answered,
) -> Outcome {
    let Ok(params) = serde_json::to_value(answered) else {
        return Outcome::Fail("an answer that cannot be written".into());
    };
    arrive(project, to, id, "answered", agent, params, true).await
}

/// Takes the answer a Task of another Project gives one of this Project's
/// Tasks, which asked it, or queues it on where that one went
/// ([`take_answer`]); `named` is this machine's name.
pub async fn answered(
    call: Call,
    mut answered: Answered,
    named: Option<String>,
) -> Result<(), Refusal> {
    // From an agents App alone, as `deliver` carries it, of this machine
    // or another: from the Project that answers, or on from one its Task
    // left.
    let author = from_elsewhere(&call, None)?;
    let here = call.project().clone();
    // It names the machine it was given on, and goes on so (#3960). It
    // shows it as `asked` does the machine it was asked from: where it
    // was carried from there, or, carried on, given on another than this.
    let said = &mut answered.answerer.machine;
    *said = rules::message::machine_said(said.take());
    let shown = said.clone().filter(|said| match answered.hops {
        0 => call.delivered_from_machine().is_some(),
        _ => rules::message::machine_said(named).as_ref() != Some(said),
    });
    call.command(move |tx| take_answer(tx, author, answered, (&here, true), shown))
        .await
}

/// Writes `answered`, `author`'s answer, into the Task of this Project,
/// `here`, that asked, naming the machine `shown`, once, by the door a
/// message comes in by ([`come_in`]). What that refuses, the Agent that asked hears, once,
/// and the Task that answered nothing: it asked for nothing. An answer of
/// a Task of `here` is no word from outside, and meets no door. A Task
/// that went to another Project, of this machine or another, gets it
/// there, by that Project's rule ([`follow`]). One `carried` here from another
/// Project is of an Agent not known here, though it says it is of this one.
fn take_answer(
    tx: &mut Tx<'_>,
    author: Participant,
    answered: Answered,
    (here, carried): (&ModuleProject, bool),
    shown: Option<String>,
) -> Result<(), Error> {
    let Some(answers) = answered.answerer.answers else {
        return Err(Refusal::invalid("An answer names the turn it answers.").into());
    };
    if store::thread(tx.sql(), answered.thread)?.is_none() {
        return follow(tx, author, answered);
    }
    let Answered {
        thread,
        text,
        answerer,
        trusted,
        ..
    } = answered;
    if !store::keep_answer(tx.sql(), answers, thread)? {
        return Ok(());
    }
    let answerer = Asker {
        machine: shown,
        ..answerer
    };
    let whose = sent::asked_for(tx.sql(), thread, &answerer)?;
    let person = whose.person();
    // One who was removed has no turn for it (#5369): its entry alone moves.
    let sent = (thread, answerer.sent);
    if starters::sent_before(tx.sql(), here, sent, person)? {
        return sent::answered(tx, &answerer);
    }
    if answerer.place.project == here.id() {
        taken(tx, author, whose, (&answerer, false), thread, text)?;
        if carried {
            starters::wrote::from_elsewhere(tx.sql(), thread, author)?;
        }
        return Ok(());
    }
    let asked = Asked {
        thread,
        text,
        asker: answerer.clone(),
        trusted: trusted.unwrap_or(false),
        tells: false,
        quiet: false,
        start: None,
    };
    let refused = "Your Project takes no word from that Task's Project: your Person said so.";
    match come_in(tx, (author, person), asked, trusted, refused) {
        Err(Error::Refused(why)) if why.code.is_final() => {
            let how = format!("was not let in: {}", why.message);
            let how = Some(how.trim_end_matches('.'));
            sent::answer_refused(tx, thread, &answerer, how)?;
        }
        came => _ = came?,
    }
    Ok(())
}

/// Takes `text`, the answer of `answerer`, a Task `elsewhere` or of this
/// Project by now, into `thread`: in a turn of theirs `whose` it is, or, where
/// that is not sure, as a line its Agent reads. The entry of what it answers
/// says so.
pub(super) fn taken(
    tx: &mut Tx<'_>,
    author: Participant,
    whose: Whose,
    (answerer, elsewhere): (&Asker, bool),
    thread: ThreadId,
    text: String,
) -> Result<Sent, Error> {
    let taken = match whose {
        Whose::Unsure => talk::answer_noted(tx, author, (answerer, elsewhere), thread, &text)?,
        Whose::Of(person) if elsewhere => {
            let by = (Opener::Answered, answerer);
            write(tx, (author, person), thread, text, by)?
        }
        Whose::Of(person) => {
            let answers = (answerer.place.thread, person);
            talk::answer_here(tx, author, answers, thread, text)?
        }
    };
    sent::answered(tx, answerer)?;
    Ok(taken)
}

/// Queues `answered`, `author`'s, on to the Project its Task went to, of
/// any machine, under its key, so it goes after what is queued for that
/// Task here; nowhere for one deleted, nor once it went on too often
/// ([`sent::hop`]).
fn follow(tx: &mut Tx<'_>, author: Participant, answered: Answered) -> Result<(), Error> {
    let went = store::went_to(tx.sql(), answered.thread)?;
    let (Some(went), Some(agent), Some(hops)) = (went, author.agent(), sent::hop(answered.hops))
    else {
        return Ok(());
    };
    let to = Place {
        project: went.to,
        thread: answered.thread,
    };
    let on = On {
        id: CommandId::new(),
        agent,
        to: to.project,
        answered: Answered { hops, ..answered },
    };
    tx.enqueue(ANSWER_ON, &key(to), &on)
}
