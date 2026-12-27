//! Running turns: each of the module's effects is here, and what the
//! Harness says while one runs is written by [`Transcript`]:
//!
//! - `turn.start`, keyed by the Thread, so a Thread's turns run one at a
//!   time and in order, while Threads run side by side: the outbox is each
//!   Thread's queue.
//! - `turn.stop`, keyed by the turn: it asks the Harness to stop.
//! - `question.reply`, a Person's answer: `questions.rs` runs it.
//! - `turn.steer`, keyed by the Thread's steering, so messages sent into a
//!   running turn reach it in order and never wait behind it. A message
//!   the turn cannot take waits for a turn of its own instead ([`requeue`]).
//!
//! A turn's state is the writer's to write (`writer.rs`): these effects
//! give it what happened. A Person's stop and a restart hold the Thread's
//! queue: its waiting turns start once a Person lets it go
//! ([`writer::resume`]), as in T3 Code.
//!
//! Each one dies with the Harness's process, so a restart abandons it and
//! [`settle`] writes what that means.
//!
//! A turn starts by setting the session's options to the Thread's settings.
//! A Harness with modes of its own enforces the mode; for any other, the
//! turn answers the Harness's Questions by the mode where the mode allows,
//! and asks the Person otherwise.

mod prompting;
pub mod ran;

use crate::acp::{self, KeptModel, Opened, Session, Steered};
use crate::between;
use crate::clearing;
use crate::crews;
use crate::doing::Doer;
use crate::drive::drive;
use crate::handoff;
use crate::kept;
use crate::live::{Live, TurnRun};
use crate::model::{
    Body, Fact, Failure, Image, Item, ItemId, Opener, OptionValue, QuestionState, Settings,
    ThreadId, TurnId, TurnState,
};
use crate::rules::{Ending, Event};
use crate::transcript::{Transcript, notice, offered, used};
use crate::{emit, lanes, plain, queue, starters, store, writer};
use banda_harnesses::{Harness, Harnesses, github};
use banda_kernel::{
    Effect, Error, ModuleProject, Outcome, Participant, PersonId, Refusal, Settled, Tx,
};
use prompting::{Whose, prompt_of, runs_command};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use std::time::Duration;

pub const START: &str = "turn.start";
pub const STOP: &str = "turn.stop";
pub const STEER: &str = "turn.steer";
/// The kernel's word that the Project was restored (`Module::settle`).
const RESTORED: &str = "project.restored";

/// What [`RESTORED`] says.
#[derive(Deserialize)]
struct Restored {
    /// Whether it is a new Project beside the one it was.
    anew: bool,
}

/// How long a message sent into a turn waits for the turn's Harness to
/// start and take its prompt.
const BEGINNING: Duration = Duration::from_secs(acp::STARTING.as_secs() + acp::OPENING.as_secs());

#[derive(Serialize, Deserialize)]
pub struct TurnEffect {
    pub turn: TurnId,
}

/// A message sent into a running turn.
#[derive(Serialize, Deserialize)]
pub struct SteerEffect {
    pub item: ItemId,
    pub turn: TurnId,
}

/// Keeps the model `kept` says as the Thread's, where its settings are
/// still those the turn ran with, `ran`: the word its session runs it by,
/// or what it runs in place of one it does not offer. The window shows
/// it, and the next turn asks for it as it is.
fn keep_model(
    tx: &mut Tx<'_>,
    agent: Participant,
    thread: ThreadId,
    ran: &Settings,
    kept: KeptModel,
) -> Result<(), Error> {
    let before = store::settings(tx.sql(), thread)?;
    if before.options.get(&kept.option) != ran.options.get(&kept.option) {
        return Ok(());
    }
    let mut settings = before;
    (settings.options).insert(kept.option, OptionValue::Choice(kept.value));
    store::set_settings(tx.sql(), thread, &settings)?;
    let configured = Fact::ThreadConfigured {
        thread,
        settings,
        supervised: None,
    };
    emit(tx, agent, thread, &configured)
}

/// Writes lines from Banda into the turn.
async fn notices(
    project: &ModuleProject,
    turn: &store::Turn,
    texts: Vec<String>,
) -> Result<(), Error> {
    if texts.is_empty() {
        return Ok(());
    }
    let (thread, id, agent) = (turn.thread, turn.id, Participant::Agent(turn.agent));
    project
        .write(move |tx| {
            for text in texts {
                notice(tx, agent, thread, Some(id), text)?;
            }
            Ok(())
        })
        .await
}

/// Writes what it means that one of the module's effects will not run to
/// its end.
pub fn settle(tx: &mut Tx<'_>, effect: &Effect, settled: &Settled) -> Result<(), Error> {
    match effect.kind.as_str() {
        RESTORED => {
            let Restored { anew } = serde_json::from_value(effect.payload.clone())?;
            between::restored(tx, anew)
        }
        START => {
            let start: TurnEffect = serde_json::from_value(effect.payload.clone())?;
            let Some(turn) = store::turn(tx.sql(), start.turn)? else {
                return Ok(());
            };
            let event = match settled {
                Settled::Abandoned => Event::CutShort,
                Settled::Failed(reason) => Event::End(Ending::failed(reason.clone(), None)),
            };
            writer::tell(tx, Participant::Agent(turn.agent), &turn, event)
        }
        // A message that never reached its turn is not lost.
        STEER => {
            let steer: SteerEffect = serde_json::from_value(effect.payload.clone())?;
            queue::requeue(tx, steer.item)
        }
        _ => Ok(()),
    }
}

/// Asks the Harness to stop a running turn.
pub async fn stop(live: &Live, project: ModuleProject, effect: &Effect) -> Outcome {
    let Ok(stop) = serde_json::from_value::<TurnEffect>(effect.payload.clone()) else {
        return Outcome::Fail("The stop could not be read.".to_owned());
    };
    let state = project
        .read(move |sql| Ok(store::turn(sql, stop.turn)?.map(|t| t.state)))
        .await;
    match state {
        Ok(Some(state)) if state.ongoing() => match live.stop(stop.turn) {
            Ok(()) => Outcome::Done,
            Err(error) => Outcome::Retry(error),
        },
        Ok(_) => Outcome::Done,
        Err(error) => Outcome::Retry(error.to_string()),
    }
}

/// The longest a turn waits for the modules reacting to its start.
const REACTED: Duration = Duration::from_secs(5);

/// Runs one turn to its end, and writes how it ended.
pub async fn start(
    live: &Arc<Live>,
    harnesses: &Harnesses,
    project: ModuleProject,
    effect: &Effect,
) -> Outcome {
    let Ok(start) = serde_json::from_value::<TurnEffect>(effect.payload.clone()) else {
        return Outcome::Fail("The turn could not be read.".to_owned());
    };
    // While the engine drains before a restart, the turn waits in its
    // Task's queue, and the Task's next turns behind it.
    live.undrained().await;
    // Memory holds the turn from now, a stop that comes while it starts
    // too, and lets go of it however this ends.
    let run = live.open(start.turn);
    if let Err(error) = after_questions(live, &project, start.turn).await {
        return Outcome::Retry(error.to_string());
    }
    let fence = project.environment().fence();
    // Banda keeps a Thread Supervised for its Person, not its Agent.
    let banda = Participant::Person(banda(&project));
    let (list, said) = (harnesses.clone(), project.trust_said());
    let asked = project.clone();
    let begun = project
        .write(move |tx| {
            let Some(mut turn) = store::turn(tx.sql(), start.turn)? else {
                return Ok(Begun::Not);
            };
            if writer::yields(tx, &turn)? || starters::stays(tx, &asked, &turn)? {
                return Ok(Begun::Not);
            }
            let person = starters::works_for(tx.sql(), turn.thread, turn.message)?;
            turn.token_of = github::holder(&list, said, person);
            let agent = Participant::Agent(turn.agent);
            // A turn stopped while it waited never runs; one in a held
            // queue waits until a Person lets the queue go. The outbox
            // starts a Thread's turns one at a time, so no turn but the
            // Agent's own runs beside it.
            // Its message clears the conversation: Banda does it, asking
            // the Harness nothing, and the turn ends as it began (#4733).
            let by_person = turn.opener.by_person();
            let clears = clearing::clears(tx.sql(), turn.thread, turn.message, by_person)?;
            if clears && clearing::refused(tx, &turn)? {
                return Ok(Begun::Not);
            }
            if let Err(refused) = writer::apply(tx, agent, &turn, Event::Start)? {
                if store::running(tx.sql(), turn.thread)?.is_some() {
                    tracing::warn!(%refused, "a turn did not start beside another");
                }
                return Ok(Begun::Not);
            }
            // A turn a restart cut goes on: its Agent is told so, and its
            // message stays where it ran.
            let goes_on = store::going_on(tx.sql(), turn.thread)? == Some(turn.id);
            // A message reads where its turn starts, after what came while
            // it waited; a message tried again stays where it was.
            if store::starts_last(tx.sql(), &turn)? {
                store::move_last(tx.sql(), turn.message)?;
            }
            if clears {
                clearing::clear(tx, &turn)?;
                writer::tell(tx, agent, &turn, Event::End(Ending::done()))?;
                return Ok(Begun::Cleared(turn.thread));
            }
            // A turn Banda opened by telling its Agent: its notice's
            // words, and whose they are.
            let told = match store::item(tx.sql(), turn.message)? {
                _ if goes_on => Some(writer::RESTARTED.to_owned()),
                Some((_, item)) if turn.opener == Opener::Told => {
                    crate::notices::agent_reads(&item.body).map(crate::waits::prompt)
                }
                _ => None,
            };
            let message = match told {
                Some(text) => Message {
                    text,
                    images: Vec::new(),
                },
                None => Message::read(tx.sql(), turn.message)?.unwrap_or(Message {
                    text: String::new(),
                    images: Vec::new(),
                }),
            };
            let mut settings = store::turn_settings(tx.sql(), &turn)?;
            // Full access the fence does not keep now runs Supervised,
            // unless its Person chose it so (ADR 0083).
            let chosen = store::full_access(tx.sql(), turn.thread)?;
            if let Some(why) = crate::full_access::runs_supervised(settings.mode, chosen, &fence) {
                settings.mode = crate::model::Mode::Supervised;
                // Nor any mode of the Agent's own, which may be freer.
                settings.own_mode = None;
                store::set_turn_settings(tx.sql(), turn.id, &settings)?;
                crate::full_access::supervised(tx, banda, turn.thread, &fence, why)?;
            }
            let works = (turn, message, settings, goes_on);
            Ok(Begun::Works(Box::new(works)))
        })
        .await;
    let (turn, message, settings, goes_on) = match begun {
        Ok(Begun::Works(works)) => *works,
        Ok(Begun::Not) => return Outcome::Done,
        // The session open here goes too, before the Task's next turn.
        Ok(Begun::Cleared(thread)) => {
            live.forget_thread(project.id(), thread).await;
            return Outcome::Done;
        }
        Err(error) => return Outcome::Retry(error.to_string()),
    };
    // A turn a restart cut is said as it goes on and as its Harness ends
    // it, after which it is no longer counted at work: an update that
    // moves between the two moved under it (#4441).
    if goes_on {
        tracing::info!(turn = %turn.id, "the turn a restart cut goes on");
    }
    // What reacts to the turn's start, as git keeping the work tree as it
    // began, does so before the Harness changes anything.
    if !project.reacted(REACTED).await {
        tracing::warn!(turn = %turn.id, "a turn started before all reacted to it");
    }
    // Memory lets go of the turn before its end is written.
    let ending = match work(live, run, harnesses, &project, &turn, message, settings).await {
        Ok(ending) | Err(ending) => ending,
    };
    if goes_on {
        tracing::info!(turn = %turn.id, "the turn a restart cut ended in its Harness");
    }
    // Written as the outbox records the turn's end, and tried again with
    // it. An ending that comes after the turn ended changes nothing.
    Outcome::done_writing(move |tx| {
        let agent = Participant::Agent(turn.agent);
        writer::tell(tx, agent, &turn, Event::End(ending.clone()))
    })
}

/// What became of a turn as the outbox started it.
enum Begun {
    /// It works: with its message, its settings, and whether it goes on
    /// after a restart.
    Works(Box<(store::Turn, Message, Settings, bool)>),
    /// It cleared its Thread's conversation, and ended.
    Cleared(ThreadId),
    /// It did not start, or ended as it did.
    Not,
}

/// The message a turn sends: its text and the images it carries.
pub struct Message {
    pub text: String,
    pub images: Vec<Image>,
}

/// Waits while the Agent asks a Person in a turn of its own in the Thread
/// of `turn`: the Harness takes a prompt into what it does, and the
/// Question would go unanswered.
async fn after_questions(live: &Live, project: &ModuleProject, turn: TurnId) -> Result<(), Error> {
    let own = project
        .read(move |sql| {
            let Some(turn) = store::turn(sql, turn)? else {
                return Ok(None);
            };
            let Some(running) = store::running(sql, turn.thread)? else {
                return Ok(None);
            };
            Ok(running.opener.by_itself().then_some(running.id))
        })
        .await?;
    if let Some(own) = own {
        live.answered(own).await;
    }
    Ok(())
}

/// Waits until the answers its Person gave `turn`'s Questions are handed
/// over, so the no a message says goes before the message (#4071): a
/// prompt the Harness takes first leaves the Question unanswered. A
/// Question with no answer holds nothing.
async fn after_answers(live: &Live, project: &ModuleProject, turn: TurnId) -> Result<(), Error> {
    let asked = live.questions_of(turn);
    if asked.is_empty() {
        return Ok(());
    }
    let answered = project
        .read(move |sql| {
            let mut answered = Vec::new();
            for item in asked {
                if let Some((_, Item { body, .. })) = store::item(sql, item)?
                    && let Body::Question {
                        state: QuestionState::Answered,
                        ..
                    } = body
                {
                    answered.push(item);
                }
            }
            Ok(answered)
        })
        .await?;
    live.handed(&answered).await;
    Ok(())
}

/// Sends a message into the turn it was sent to. A turn that cannot take
/// it leaves it to a turn of its own: one that ended or never began, one
/// whose Harness says no turn runs, and one whose Harness cannot take a
/// message while it works, which stops for it, as in T3 Code; and one that
/// holds another GitHub token than the message's own turn would (#2950).
pub async fn steer(
    live: &Live,
    harnesses: &Harnesses,
    project: ModuleProject,
    effect: &Effect,
) -> Outcome {
    let Ok(SteerEffect { item, turn }) = serde_json::from_value(effect.payload.clone()) else {
        return Outcome::Fail("The message could not be read.".to_owned());
    };
    let found = project
        .read(move |sql| {
            let Some(turn) = store::turn(sql, turn)? else {
                return Ok(None);
            };
            let person = starters::works_for(sql, turn.thread, item)?;
            Ok(Message::read(sql, item)?.map(|message| (turn, message, person)))
        })
        .await;
    let (turn, message, person) = match found {
        Ok(Some(found)) => found,
        Ok(None) => return Outcome::Done,
        Err(error) => return Outcome::Retry(error.to_string()),
    };
    // Written as the outbox records the effect's end, and tried again with it.
    let requeued = || Outcome::done_writing(move |tx| queue::requeue(tx, item));
    let Some(session) = begun(live, &project, &turn).await else {
        return requeued();
    };
    if let Err(error) = after_answers(live, &project, turn.id).await {
        return Outcome::Retry(error.to_string());
    }
    // A turn that is stopping takes nothing more, and none takes a removed
    // member's message, nor one of theirs another's.
    let id = turn.id;
    let asked = project.clone();
    let takes = project
        .read(move |sql| match store::turn(sql, id)? {
            Some(now) => {
                Ok(queue::joins(sql, &now)? && starters::may_join(sql, &asked, item, &now)?)
            }
            None => Ok(false),
        })
        .await;
    match takes {
        Ok(true) => {}
        Ok(false) => return requeued(),
        Err(error) => return Outcome::Retry(error.to_string()),
    }
    if session.token_of() != github::holder(harnesses, project.trust_said(), person) {
        return requeued();
    }
    if !session.steers() {
        let text = format!(
            "{} cannot take a message while it works, so Banda stopped it to send yours.",
            session.name()
        );
        let (thread, agent) = (turn.thread, Participant::Agent(turn.agent));
        let gave_way = project
            .write(move |tx| {
                let Some(now) = store::turn(tx.sql(), id)? else {
                    return Ok(());
                };
                if writer::apply(tx, agent, &now, Event::GiveWay)?.is_ok() {
                    notice(tx, agent, thread, Some(id), text)?;
                }
                Ok(())
            })
            .await;
        if let Err(error) = gave_way {
            return Outcome::Retry(error.to_string());
        }
        return requeued();
    }
    let running = session.running();
    let whose = Whose {
        thread: turn.thread,
        item,
        from: None,
    };
    let Ok((prompt, refused)) = prompt_of(&project, session.name(), &running, whose, message).await
    else {
        return requeued();
    };
    if let Err(error) = notices(&project, &turn, refused).await {
        return Outcome::Retry(error.to_string());
    }
    // Marked first: what the Agent says of the message reads after it.
    live.mark_steered(turn.id);
    match session.steer(&prompt).await {
        Ok(Steered::Joined) => Outcome::Done,
        Ok(Steered::NotNow) => requeued(),
        Err(error) => {
            tracing::warn!(%error, "a message could not join its turn");
            requeued()
        }
    }
}

/// The session of a turn that runs, once its prompt reached it, which
/// takes a while for a Harness that starts; `None` when the turn ended
/// first, or never began.
async fn begun(live: &Live, project: &ModuleProject, turn: &store::Turn) -> Option<Session> {
    // Following the Thread's turn endings before it reads, so an end
    // between the two is not missed.
    let mut ended = project.committed(turn.thread, &[writer::ENDED]);
    let id = turn.id;
    let ended = async {
        loop {
            let state = project
                .read(move |sql| Ok(store::turn(sql, id)?.map(|turn| turn.state)))
                .await;
            if !matches!(state, Ok(Some(TurnState::Running))) {
                return;
            }
            ended.next().await;
        }
    };
    tokio::select! {
        biased;
        begun = live.begun(id) => Some(begun),
        () = ended => None,
        () = tokio::time::sleep(BEGINNING) => None,
    }
}

/// The Project as a Thread in `copy` sees it: in its own Copy of the
/// folder, when it has one (ADR 0145), whose folder, when it was removed
/// by hand since, is made again from its branch, so the Task goes on;
/// else in its Project's folder, whatever Copy its caller works in.
pub(crate) async fn works_in(
    project: &ModuleProject,
    copy: Option<&str>,
) -> Result<ModuleProject, Refusal> {
    let Some(copy) = copy else {
        return Ok(project.outside_copy());
    };
    let there = project.in_copy(copy)?;
    if !there.folder().is_dir() {
        project.copy_again(copy).await.map_err(|refused| {
            Refusal::conflict(format!(
                "This Task's Copy {copy} is gone: its folder {} is not there. {}",
                there.folder().display(),
                refused.message
            ))
        })?;
    }
    Ok(there)
}

/// The Person Banda's own work is signed as, and whose marks those of a
/// Task that acts for no Person are (#3425): the machine's owner, until
/// Banda is a principal of its own (P3-3). The module's one door to them.
pub(crate) fn banda(project: &ModuleProject) -> PersonId {
    project.owner()
}

async fn work(
    live: &Arc<Live>,
    run: TurnRun,
    harnesses: &Harnesses,
    project: &ModuleProject,
    turn: &store::Turn,
    message: Message,
    settings: Settings,
) -> Result<Ending, Ending> {
    let unplanned = |reason: String| Ending::failed(reason, None);
    let thread = turn.thread;
    // What the turn does is said from its start, while its Harness starts
    // too, so one that never gets going shows as stuck.
    let doer = Doer::new(live.doings().clone(), project.id(), thread, turn.id);
    let (choices, here) = (harnesses.clone(), project.clone());
    let harness_id = project
        .write(move |tx| {
            crate::retirements::one(tx, &choices, thread)?;
            crate::switching::may_open(tx, &here, &choices, thread)?;
            store::thread(tx.sql(), thread)
        })
        .await
        .map_err(|e| unplanned(plain(e)))?
        .map(|summary| (summary.harness, summary.copy, !summary.kind.is_task()))
        .ok_or_else(|| unplanned("There is no such Task.".to_owned()))?;
    let (harness_id, copy, arc) = harness_id;
    let there =
        (works_in(project, copy.as_deref()).await).map_err(|refused| unplanned(refused.message))?;
    let folder = there.folder();
    let harness = match harness_id.as_str() {
        "" => Err(crate::GONE.to_owned()),
        id => harnesses.get(id),
    }
    .map_err(unplanned)?;
    // While it works, and once after, its account's limits are read with
    // no window open too (ADR 0043, decision 4).
    let mut at_work = harnesses.at_work(&harness.id);
    // The Agent has no name of its own: its Harness's is the one to show.
    let name = harness.name.clone();
    let connection = live
        .connection(project, harnesses, &harness, turn.token_of, Some(thread))
        .await
        .map_err(|failed| Ending::failed(failed.to_string(), Some(Failure::HarnessStopped)))?;
    // The process is not let go as idle while the turn opens its session
    // in it: a sub-agent the turn starts holds it only once announced.
    let opening = connection.keep(None);
    // Before another account readies the session, and once this one's home
    // is as its process has it.
    (crate::leaving::land(harnesses, project, thread, Some((&harness, turn.message))).await)
        .map_err(|refused| unplanned(refused.message))?;
    // The session the Thread had, and the account its turn before this
    // one ran on.
    let (turn_id, current) = (turn.id, turn.message);
    let forks = connection.forks();
    let entry = harness.id.clone();
    let (earlier, before, pending) = project
        .read(move |sql| {
            let before = store::ran_before(sql, thread, turn_id)?;
            let earlier = store::evidence::<acp::Evidence>(sql, thread)?;
            let pending = store::arrival::<Arrived>(sql, thread)?;
            // A side chat must never resume its Task's own session. The
            // Harness announces fork support only once it connects.
            let fresh = match &earlier {
                None => pending.is_none(),
                Some(e) => e.needs_fresh(forks && e.harness() == entry),
            };
            // A command or a failed prompt can leave the first handoff
            // owed when the Person picks another Harness.
            let owed = pending.as_ref().is_some_and(|p| p.divider.1 != entry);
            if (fresh || owed)
                && let Some(source) = crate::rewinding::side_history(sql, thread)?
            {
                let kept = store::before_prompt(sql, thread, current)?;
                let arrived = Arrived::beside(entry, source, &kept);
                let fresh = earlier.map(|e| e.forked_at(acp::ForkAt { message: None }));
                return Ok((fresh, before, Some(arrived)));
            }
            Ok((earlier, before, pending))
        })
        .await
        .map_err(|e| unplanned(plain(e)))?;
    // The Thread's session lives in this process alone: one another account
    // of it had goes (ADR 0078, decision 4), and one with another token.
    live.forget_elsewhere(project.id(), thread, &connection)
        .await;
    // Another account of the same Harness goes on with the same session.
    let kin = |other: &str| (harnesses.find(other)).is_some_and(|o| o.shares_sessions(&harness));
    // A failed process start records a turn on the new entry before it
    // ever opens a session. Its retry still owes the old session's history.
    let before = earlier
        .as_ref()
        .filter(|e| before.as_deref() == Some(&harness.id) && !kin(e.harness()))
        .map(|e| e.harness().to_owned())
        .or(before);
    let (earlier, arrived) = if let Some(pending) = pending.filter(|p| p.divider.1 == harness.id) {
        (earlier, Some(pending))
    } else {
        match before.filter(|before| *before != harness.id) {
            Some(before) => {
                let (earlier, arrived) =
                    arrive(project, harnesses, turn, &harness, &before, earlier).await?;
                (earlier, Some(arrived))
            }
            None => (earlier, None),
        }
    };
    // A session that opens reaches Banda with a pass of its own, which
    // names its Thread (ADR 0019; ADR 0083, decision 2).
    // In its Copy, the pass names the Copy too: what its tools ask of
    // Banda acts there (ADR 0145, decision 7).
    // It is told Banda's facts and where its Task is (ADR 0165).
    // What it was told, kept for its details once it opened (ADR 0165,
    // decision 6).
    // An Arc is told its Memory too, and has its folder as a root.
    // Its kept files' folder is a root, which its Harness reads through
    // the fence too (ADR 0083, decision 1).
    let mut roots = vec![kept::folder(project.data())];
    roots.extend(arc.then(|| crate::memory::hole(project.data())).flatten());
    let mut read = None;
    let banda = |prompted| {
        // Read only as a session opens: one that goes on was told it.
        let memory = arc.then(|| crate::memory::told(project.data(), thread));
        let (reach, told) = live.banda(
            &there,
            turn.agent,
            thread,
            &harness.id,
            prompted,
            memory.as_deref(),
        )?;
        read = Some(told);
        Some(reach)
    };
    let (session, opened) = connection
        .session(thread, &folder, &roots, earlier.as_ref(), &kin, banda)
        .await
        .inspect_err(|ending| crate::drive::tell(&at_work, ending, false))?;
    harnesses.ran(session.ran(project.id(), Some(thread)));
    // Kept as it opened, before anything of the turn may fail: the next
    // turn goes on in the session and tells it nothing again.
    if let Some((told, text)) = read {
        let agent = Participant::Agent(turn.agent);
        project
            .write(move |tx| {
                store::set_told(tx.sql(), thread, &told, &text)?;
                emit(tx, agent, thread, &Fact::ThreadTold { thread, told })
            })
            .await
            .map_err(|e| unplanned(plain(e)))?;
    }
    if let Opened::New {
        evidence,
        lost,
        forked,
    } = opened
    {
        // Before Banda sets the Task's options, a new session that is no
        // fork offers its Harness's own values ([`crate::offers`]).
        if let Some(own) = session.offered().filter(|_| !forked) {
            live.offers().keep(&harness.id, &own);
        }
        // It has none of what was said, nor is it handed it.
        let anew = !forked && (arrived.as_ref()).is_none_or(|a| a.history.is_none());
        let agent = Participant::Agent(turn.agent);
        // Keep the first prompt's history with its new session, even
        // across a restart before the prompt can run.
        let pending = arrived.clone();
        project
            .write(move |tx| {
                store::set_evidence(tx.sql(), thread, &evidence)?;
                if let Some(pending) = pending {
                    store::set_arrival(tx.sql(), thread, Some(&pending))?;
                }
                // A new session was told of no machine (ADR 0122).
                store::set_told_from(tx.sql(), thread, None)?;
                if lost || anew {
                    crate::divider::opened(tx.sql(), thread, turn_id, lost)?;
                }
                // The window hears at once which turns it holds nothing of.
                if lost {
                    queue::say(tx, agent, thread)?;
                }
                Ok(())
            })
            .await
            .map_err(|e| unplanned(plain(e)))?;
    }
    let (running, mut refused, model) = session.settle(&settings).await;
    let (mut prompt, left_out) =
        prompt_of(project, &harness.name, &running, Whose::of(turn), message)
            .await
            .map_err(unplanned)?;
    refused.extend(left_out);
    // A command runs as it is. Keep the handoff for the first ordinary
    // prompt that succeeds, including across a restart or retry.
    let command = runs_command(project, thread, &running, &prompt)
        .await
        .map_err(unplanned)?;
    let handed = arrived.is_some() && !command;
    let slash = command || prompt.text.starts_with('/');
    if let Some(history) = arrived.as_ref().and_then(|a| a.history.as_ref())
        && !command
    {
        prompt.text = history.clone() + &prompt.text;
    }
    let (id, agent, now) = (turn.id, Participant::Agent(turn.agent), running.clone());
    let ran = settings.clone();
    let (model_now, mode_now) = (running.model.clone(), running.in_effect(&settings));
    let runs = crate::divider::Ran::of(model_now, mode_now, live.machine());
    let missing = model.as_ref().and_then(|kept| kept.missing.clone());
    // What the Agent used, as it last said, between turns too.
    let usage = session.usage();
    project
        .write(move |tx| {
            let mut divider = None;
            if let Some(mut arrived) = arrived {
                if !arrived.shown {
                    divider = Some(arrived.divider.clone());
                    arrived.shown = true;
                }
                store::set_arrival(tx.sql(), thread, Some(&arrived))?;
            }
            crate::divider::at_start(tx, agent, thread, id, runs, missing, divider)?;
            let from_before = offered(tx, agent, thread, &now)?;
            // A newer model than this process knows is the next one's to run.
            if let Some(model) = model.filter(|_| !from_before) {
                keep_model(tx, agent, thread, &ran, model)?;
            }
            if let Some(usage) = usage {
                used(tx, agent, thread, usage)?;
            }
            for text in refused {
                notice(tx, agent, thread, Some(id), text)?;
            }
            Ok(())
        })
        .await
        .map_err(|e| unplanned(plain(e)))?;
    // What the session says once the turn ends is the Agent's own. Heard
    // before the prompt goes, so what follows its answer is heard in a
    // session's first turn too.
    let listener = between::Listener {
        live: live.clone(),
        project: project.clone(),
        thread,
        agent: turn.agent,
        name,
        harness: harness.name.clone(),
    };
    listener.hear(&session);
    // Its sub-agents are heard apart, in lanes of the Thread, from before
    // the prompt goes: a load's replay came before, and maps none.
    let lanes = lanes::Hearer {
        live: live.clone(),
        project: project.clone(),
        thread,
        agent: turn.agent,
        harness: harness.name.clone(),
    };
    lanes.hear(&session);
    // So are its Crews, from Claude's raw frames (ADR 0103, step 4).
    let crews = crews::Hearer {
        live: live.clone(),
        project: project.clone(),
        thread,
        agent: turn.agent,
        harness: harness.name.clone(),
    };
    crews.hear(&session);
    at_work.runs(session.model());
    let (mut hear, done) = session.prompt(&prompt);
    // The prompt holds it now.
    drop(opening);
    run.begin(session.clone());
    let transcript = Transcript::new(
        project.clone(),
        turn,
        harness.name.clone(),
        settings,
        running,
        live.touches(),
        doer,
    );
    let ended = async {
        done.await
            .unwrap_or_else(|_| unplanned("The turn's task ended.".to_owned()))
    };
    // A stopped turn always ends (ADR 0109, decision 4).
    let unanswered = live.unanswered(project.id(), thread, turn.id);
    let ending = drive(&run, transcript, &mut hear, ended, unanswered).await;
    at_work.runs(session.model());
    crate::drive::tell(&at_work, &ending, slash);
    if handed && ending.state == TurnState::Done {
        project
            .write(move |tx| store::set_arrival(tx.sql(), thread, None::<&Arrived>))
            .await
            .map_err(|e| unplanned(plain(e)))?;
    }
    // What it said while the turn began but heard nothing yet, such as
    // Claude Code's slash commands just after its session opened.
    // The turn ended as it did, whether or not this is written.
    let now = session.running();
    if let Err(error) = project
        .write(move |tx| offered(tx, agent, thread, &now))
        .await
    {
        tracing::warn!(%error, "what the Harness offers could not be written");
    }
    Ok(ending)
}

/// What a turn on a Thread that moved before it starts with (ADR 0078).
#[derive(Clone, Serialize, Deserialize)]
pub(crate) struct Arrived {
    /// The divider was written already, even if its prompt failed.
    pub(crate) shown: bool,
    /// The history it reads before the message, from another Harness, or
    /// from its own on another machine, whose session stayed there (ADR
    /// 0116, decision 5).
    pub(crate) history: Option<String>,
    /// The Thread's divider: from, to, and how.
    pub(crate) divider: (String, String, crate::model::Moved),
}

impl Arrived {
    /// The side tab already names the relationship. No move divider.
    fn beside(entry: String, source: handoff::SideHistory, kept: &[crate::model::Item]) -> Self {
        let history = handoff::beside(source, kept);
        let handed = history
            .as_ref()
            .map(|h| h.handed.clone())
            .unwrap_or_default();
        Self {
            shown: true,
            history: history.map(|h| h.text),
            divider: (
                entry.clone(),
                entry,
                crate::model::Moved::Handoff { handed },
            ),
        }
    }
}

/// Readies `turn`, the first of its Thread on `harness` since it ran on
/// the entry `before`, and the session it goes on with: the one the
/// Thread had, on another account of the Harness; one this Harness had
/// before; or none, for a session of its own.
///
/// - Another account of the same Harness goes on with the same session,
///   readied for it (decisions 3 and 4).
/// - Another Harness starts a session of its own and reads the Thread's
///   history from Banda's log, or, one the Thread ran on before, goes on
///   with its own session and reads what it missed (decision 5). The
///   session the Thread had is kept for when it comes back.
async fn arrive(
    project: &ModuleProject,
    harnesses: &Harnesses,
    turn: &store::Turn,
    harness: &Harness,
    before: &str,
    earlier: Option<acp::Evidence>,
) -> Result<(Option<acp::Evidence>, Arrived), Ending> {
    use crate::model::Moved;
    let unplanned = |e: Error| Ending::failed(plain(e), None);
    let from_entry = harnesses.find(before);
    let named = |entry: &Harness| match &entry.of {
        Some(of) => match harnesses.find(of) {
            Some(of) => format!("{} · {}", of.name, entry.name),
            None => entry.name.clone(),
        },
        None => entry.name.clone(),
    };
    let from = from_entry.as_ref().map_or_else(|| before.to_owned(), named);
    // Where an entry's sessions live: one gone from the list, its own.
    let store_of = |id: &str| {
        harnesses
            .find(id)
            .map_or_else(|| id.to_owned(), |h| h.sessions().to_owned())
    };
    let here = harness.sessions().to_owned();
    let divider = |how| (before.to_owned(), harness.id.clone(), how);
    if store_of(before) == here {
        if let (Some(from), Some(earlier)) = (&from_entry, &earlier)
            && let Err(error) = harness.take_session(from, earlier.session()).await
        {
            tracing::warn!(%error, "a moved session was not readied for its new account");
        }
        let arrived = Arrived {
            shown: false,
            history: None,
            divider: divider(Moved::Same),
        };
        return Ok((earlier, arrived));
    }
    let (thread, turn_id, message) = (turn.thread, turn.id, turn.message);
    let next = here.clone();
    let (mut sessions, items, ran, source) = project
        .read(move |sql| {
            let sessions = store::sessions::<acp::Evidence>(sql, thread)?;
            let items = store::before_prompt(sql, thread, message)?;
            let ran = store::turns_ran(sql, thread, turn_id)?;
            let source = if sessions.contains_key(&next) {
                None
            } else {
                crate::rewinding::side_history(sql, thread)?
            };
            Ok((sessions, items, ran, source))
        })
        .await
        .map_err(unplanned)?;
    if let Some(had) = earlier {
        sessions.insert(store_of(had.harness()), had);
    }
    let back = sessions.remove(&here);
    let (history, how) = match &back {
        Some(_) => {
            // What came after this Harness's last turn.
            let last = (ran.iter().rev())
                .find(|(entry, _)| store_of(entry) == here)
                .and_then(|(_, item)| *item);
            let after = last
                .and_then(|last| items.iter().position(|item| item.id == last))
                .map_or(0, |at| at + 1);
            let missed = handoff::missed(thread, &from, &items[after..]);
            let handed = missed
                .as_ref()
                .map(|m| m.handed.clone())
                .unwrap_or_default();
            (missed.map(|m| m.text), Moved::Back { handed })
        }
        None => {
            // The Task's context is not in the side chat's own log.
            let history = match source {
                Some(source) => handoff::beside(source, &items),
                None => handoff::handoff(thread, &from, &items),
            };
            let handed = history
                .as_ref()
                .map(|h| h.handed.clone())
                .unwrap_or_default();
            (history.map(|h| h.text), Moved::Handoff { handed })
        }
    };
    let now = back.clone();
    let arrived = Arrived {
        shown: false,
        history,
        divider: divider(how),
    };
    let pending = arrived.clone();
    project
        .write(move |tx| {
            store::set_sessions(tx.sql(), thread, now.as_ref(), &sessions)?;
            store::set_arrival(tx.sql(), thread, Some(&pending))
        })
        .await
        .map_err(unplanned)?;
    Ok((back, arrived))
}
