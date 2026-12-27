//! What a Harness does between a Thread's turns.
//!
//! Claude Code goes on by itself when a background task it started ends,
//! or when a wakeup fires, and its adapter says what it does then as it
//! says a turn's. Here that opens a turn of the Agent's own, whose message
//! is a notice from Banda. The turn ends when the Harness says what that
//! cost; when a turn's prompt goes to the session, which takes the prompt
//! into what it does; when a Person stops it; or after a minute in which it
//! says nothing and asks nothing.
//!
//! While it asks a Person, the turn does not end by what it cost either:
//! one Crew may end while another's agent asks, and the Question closes
//! with its turn (#3221). Answered, it ends at its next cost or after a
//! quiet minute; withdrawn after a cost, at once. A message for the Thread
//! waits for the answer meanwhile (`effects::after_questions`).
//!
//! While a command the session started still goes on in the background,
//! the Agent has more to go on with, so its turn does not end by what it
//! cost or by its silence: it waits, and the Thread stays at work and
//! calls no one, until none is left (Roma, 2026-12-03). A Thread whose
//! Agent checks on a build five times is done once, not five times. A
//! Person's stop ends it all the same, and so do [`PATIENCE`] quiet
//! minutes: a command that says nothing that long, as a server left
//! running, is nothing to wait for. Once the command ends, the turn has
//! one whole quiet more for what the Agent says of it.
//!
//! A Thread runs one turn at a time: what the Agent does by itself opens
//! its turn once the turn that ran has ended ([`Event::Open`]), and a turn
//! the outbox starts takes the Agent's own over. The writer (`writer.rs`)
//! makes and ends it.
//!
//! What the Harness used, and what it offers, are written at once between
//! turns too.

use crate::acp::{Between, Evidence, Said, Session, WeakSession};
use crate::doing::Doer;
use crate::drive::drive;
use crate::live::Live;
use crate::model::{Body, Fact, Failure, Item, ItemId, Opener, Settings, ThreadId, ToolStatus};
use crate::rules::{Ending, Event};
use crate::transcript::{self, Transcript};
use crate::{emit, held, laters, marks, plain, starters, store, writer};
use banda_kernel::{AgentId, Error, ModuleProject, Participant, PersonId, Tx};
use std::collections::HashSet;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::mpsc;
use tokio::time::Instant;

/// How long a turn the Agent went on with by itself waits for more before
/// it ends, unless a tool call of it still runs or it asks a Person.
pub const QUIET: Duration = Duration::from_secs(60);
/// How many [`QUIET`]s in a row a turn the Agent went on with waits on a
/// command in the background, with nothing said: half an hour.
pub const PATIENCE: u32 = 30;
/// How long what the Agent does by itself waits for the turn that ran to
/// be written as ended; and a sub-agent's lane, for where its start was
/// kept (`lanes.rs`).
pub const ENDING: Duration = Duration::from_secs(10);

/// Who hears a Thread's session between its turns.
pub struct Listener {
    pub live: Arc<Live>,
    pub project: ModuleProject,
    pub thread: ThreadId,
    pub agent: AgentId,
    /// The Agent's name and its Harness's, for plain words.
    pub name: String,
    pub harness: String,
}

impl Listener {
    /// Hears `session` from now on, unless someone already does. It stops
    /// when the Harness is gone, and never keeps one that is let go.
    pub fn hear(self, session: &Session) {
        let Some(hear) = session.between() else {
            return;
        };
        tokio::spawn(self.listen(session.downgrade(), hear));
    }

    async fn listen(self, session: WeakSession, mut hear: mpsc::UnboundedReceiver<Between>) {
        // The calls a Crew's agents made between turns, which are its own.
        let mut crew_calls = HashSet::new();
        while let Some(heard) = hear.recv().await {
            let Between::Said(said) = heard else {
                continue;
            };
            let Some(session) = session.upgrade() else {
                return;
            };
            session.touch();
            let Some(said) = to_crew(&session, &mut crew_calls, said) else {
                continue;
            };
            let (thread, agent) = (self.thread, Participant::Agent(self.agent));
            let written = match said {
                Said::Used { usage, .. } => self
                    .project
                    .write(move |tx| transcript::used(tx, agent, thread, usage))
                    .await
                    .map_err(plain),
                Said::Runs { ran, now } => {
                    let moved = transcript::Moved::of(&self.harness, &ran, &now);
                    self.project
                        .write(move |tx| {
                            transcript::runs(tx, agent, thread, None, &ran, &now, moved)
                        })
                        .await
                        .map_err(plain)
                }
                // Nothing it asked is open between turns, and a tool call
                // that changes now belongs to a turn that ended, which shows
                // how it went: Claude Code ends a command it sent to the
                // background so.
                Said::Withdrawn(_) | Said::ToolChanged { .. } => Ok(()),
                said => self.went_on(&session, said, &mut hear).await,
            };
            if let Err(error) = written {
                tracing::warn!(%error, "what a Harness said between turns could not be written");
            }
        }
    }

    /// The Harness went on by itself, starting with `first`: a turn of the
    /// Agent's own shows what it does, until it is done.
    async fn went_on(
        &self,
        session: &Session,
        first: Said,
        hear: &mut mpsc::UnboundedReceiver<Between>,
    ) -> Result<(), String> {
        let (turn, settings) = match self.open(session).await? {
            Opening::Turn(turn, settings) => (*turn, settings),
            Opening::Not => return Ok(()),
            // Nothing it does has a turn to show in, as in a closed Task.
            // Another member's turn may have the session by now (#5369).
            Opening::Rests => {
                let thread = self.thread;
                let runs = self.project.read(move |sql| store::running(sql, thread));
                if runs.await.map_err(plain)?.is_none() {
                    (self.live.forget_thread(self.project.id(), thread)).await;
                }
                return Ok(());
            }
        };
        let _kept = session.keep();
        let run = self.live.open(turn.id);
        run.begin(session.clone());
        let doer = Doer::new(
            self.live.doings().clone(),
            self.project.id(),
            self.thread,
            turn.id,
        );
        let transcript = Transcript::new(
            self.project.clone(),
            &turn,
            self.harness.clone(),
            settings,
            session.running(),
            self.live.touches(),
            doer,
        );
        let (to_writer, mut written) = mpsc::unbounded_channel();
        // The runs of the background tasks whose end it went on with.
        let origins = std::sync::Mutex::new(Vec::new());
        let went_on_with = &origins;
        let mut calls = Calls::default();
        calls.hear(&first);
        let _ = to_writer.send(first);
        // What it sent the writer, which a cost waits for it to write.
        let mut sent = 1;
        // Whether a cost came while it asked.
        let mut held = false;
        let (quiet, harness) = (self.live.quiet(), &self.harness);
        let (doings, project, thread) = (self.live.doings(), self.project.id(), self.thread);
        let asking = || run.asking();
        let mut wrote = transcript.written();
        // Whether it still has a command to go on with, which a Person's
        // stop does not wait for.
        let stopped = || run.stopped();
        let waits = || session.waits() && !stopped();
        let forward = async move {
            // How many quiets in a row it waited.
            let mut waited = 0;
            // Whether its command still ran when it last said something or
            // was quiet.
            let mut pending = session.waits();
            loop {
                tokio::select! {
                    next = hear.recv() => match next {
                        // The session's words are a turn's now, and the
                        // Harness takes that turn's prompt into what it does.
                        Some(Between::Prompted) => break Ending::done(),
                        Some(Between::Said(said)) => {
                            if !calls.hear(&said) {
                                continue;
                            }
                            waited = 0;
                            pending = session.waits();
                            if let Said::Used { origin: Some(run), .. } = &said {
                                went_on_with.lock().unwrap().push(run.clone());
                            }
                            // Each time it goes on, it ends with what that
                            // cost, unless it has more to go on with or asks.
                            let done = matches!(&said, Said::Used { usage, .. } if usage.cost.is_some())
                                || (held && matches!(&said, Said::Withdrawn(_)));
                            let _ = to_writer.send(said);
                            sent += 1;
                            if done && !waits() {
                                // A Question asked just before is held first.
                                let _ = wrote.wait_for(|wrote| *wrote >= sent).await;
                                if !asking() {
                                    break Ending::done();
                                }
                                held = true;
                            }
                        }
                        None => break Ending::failed(
                            format!("{harness} stopped while it worked."),
                            Some(Failure::HarnessStopped),
                        ),
                    },
                    // Stopped, a call it never ended keeps it no longer
                    // (ADR 0109, decision 4).
                    () = tokio::time::sleep(quiet) => if stopped() || (!calls.running() && !asking()) {
                        if waits() && waited < PATIENCE {
                            // It waits: its silence is not an Agent stuck.
                            waited += 1;
                            pending = true;
                            doings.waits(project, thread, turn.id);
                        } else if pending && !session.waits() && !stopped() {
                            // Its command ended since (#3263).
                            pending = false;
                        } else {
                            break Ending::done();
                        }
                    },
                }
            }
        };
        // A stop sends no prompt's cancel here: quiet ends it, so no grace
        // bounds it.
        let never = std::future::pending();
        let ending = drive(&run, transcript, &mut written, forward, never).await;
        // Memory lets go of the turn before its end is written. Stopped,
        // if a Person asked, however the Harness ended it: the rules read
        // that from the turn.
        drop(run);
        let runs = origins.into_inner().unwrap();
        let thread = self.thread;
        self.project
            .write(move |tx| {
                // A Crew whose end it went on with names this turn (ADR
                // 0103, decision 19).
                for run in &runs {
                    crate::crews::went_on(tx, thread, run, turn.id)?;
                }
                // Unless it ended already, as one a turn the outbox
                // started took over.
                let agent = Participant::Agent(turn.agent);
                writer::tell(tx, agent, &turn, Event::End(ending))
            })
            .await
            .map_err(plain)
    }
}

impl Listener {
    /// Opens a turn of the Agent's own, once the turn that ran is written
    /// as ended: the Harness may go on before Banda wrote how that turn
    /// ended. Not when the Thread is gone or holds `session` no longer,
    /// or a turn's prompt took the session over meanwhile, whose turn what
    /// it says now is.
    async fn open(&self, session: &Session) -> Result<Opening, String> {
        let (thread, agent) = (self.thread, self.agent);
        let given_up = Instant::now() + ENDING;
        // Following the Thread's turn endings before the first try, so the
        // end is not missed between the two.
        let mut ended = self.project.committed(thread, &[writer::ENDED]);
        let token_of = session.token_of();
        loop {
            let (text, its) = (format!("{} went on by itself.", self.name), session.clone());
            let asked = self.project.clone();
            let opening = self
                .project
                .write(move |tx| open(tx, &asked, (thread, &its), agent, token_of, text))
                .await;
            // Refused: another turn runs in the Thread, and nothing was
            // written.
            match opening {
                Err(Error::Refused(_)) if session.prompting() => return Ok(Opening::Not),
                // It tries again once a turn of the Thread is written as
                // ended.
                Err(Error::Refused(refused)) => {
                    if tokio::time::timeout_at(given_up, ended.next())
                        .await
                        .is_err()
                    {
                        return Err(refused.message);
                    }
                }
                opened => return opened.map_err(plain),
            }
        }
    }
}

/// Hands `said`, heard between turns, to the Crew at work when it is the
/// one Crew at work: a call it starts or a Question it asks, and what
/// changes of a call it started, are its agents' (ADR 0103, decision 28).
/// What is not the Crew's comes back.
fn to_crew(session: &Session, calls: &mut HashSet<String>, said: Said) -> Option<Said> {
    let call = match &said {
        Said::ToolStarted { call, .. } | Said::Asks { call, .. } => call.clone(),
        Said::ToolChanged { call, .. } if calls.contains(call) => call.clone(),
        _ => return Some(said),
    };
    let Some(task) = session.crew_alone() else {
        return Some(said);
    };
    match session.tell_crew(task, said) {
        Ok(()) => {
            calls.insert(call);
            None
        }
        Err(said) => Some(*said),
    }
}

/// The tool calls of a turn the Agent went on with by itself.
#[derive(Default)]
struct Calls {
    made: HashSet<String>,
    running: HashSet<String>,
}

impl Calls {
    /// Whether `said` belongs to the turn: a tool call changes in it only
    /// when it started in it.
    fn hear(&mut self, said: &Said) -> bool {
        match said {
            Said::ToolStarted { call, status, .. } => {
                self.made.insert(call.clone());
                self.track(call, *status);
            }
            Said::Asks { call, .. } => {
                self.made.insert(call.clone());
            }
            Said::ToolChanged { call, change, .. } => {
                if !self.made.contains(call) {
                    return false;
                }
                if let Some(status) = change.status {
                    self.track(call, status);
                }
            }
            _ => {}
        }
        true
    }

    fn track(&mut self, call: &str, status: ToolStatus) {
        match status {
            ToolStatus::Pending | ToolStatus::Running => self.running.insert(call.to_owned()),
            ToolStatus::Done | ToolStatus::Failed => self.running.remove(call),
        };
    }

    /// Whether one of them still runs.
    fn running(&self) -> bool {
        !self.running.is_empty()
    }
}

/// What came of opening a turn of the Agent's own.
enum Opening {
    /// It runs, by these settings.
    Turn(Box<store::Turn>, Settings),
    Not,
    /// What it goes on with is a removed member's, and starts none.
    Rests,
}

/// Opens a turn of the Agent's own in the Thread: its message is a notice
/// from Banda, and it runs from now, with the GitHub token its process
/// holds. Not when the Thread is gone, or holds no longer `session`,
/// the one that went on: as after its Person cleared it, when what that
/// one says is no longer the Thread's (#5034). Nor when it is
/// closed for everyone, which takes nothing until it is reopened (#3425).
fn open(
    tx: &mut Tx<'_>,
    project: &ModuleProject,
    (thread, session): (ThreadId, &Session),
    agent: AgentId,
    token_of: Option<PersonId>,
    text: String,
) -> Result<Opening, Error> {
    let held = store::evidence::<Evidence>(tx.sql(), thread)?;
    if !held.is_some_and(|held| session.kept_in(&held))
        || crate::marks::is_closed(tx.sql(), thread)?
    {
        return Ok(Opening::Not);
    }
    // One that runs goes to its end first.
    if store::running(tx.sql(), thread)?.is_none() && starters::rests(tx, project, thread, agent)? {
        return Ok(Opening::Rests);
    }
    let by = Participant::Agent(agent);
    let turn = store::Turn {
        person: starters::works_now(tx.sql(), thread)?,
        token_of,
        ..store::Turn::queued(thread, agent, ItemId::new(), Opener::ByItself)
    };
    let item = Item {
        id: turn.message,
        turn: None,
        author: by,
        at: tx.now(),
        body: Body::Notice {
            text: text.clone(),
            agent: None,
            task: None,
        },
    };
    store::insert_item(tx.sql(), thread, &item, None)?;
    let posted = Fact::NoticePosted {
        item: item.id,
        turn: Some(turn.id),
        text,
        sub: None,
        agent: None,
        task: None,
    };
    emit(tx, by, thread, &posted)?;
    let (settings, step) = writer::make(tx, by, &turn, Event::Open, None)?;
    let turn = store::Turn {
        state: step.state,
        ..turn
    };
    Ok(Opening::Turn(Box::new(turn), settings))
}

/// A restart is one event (ADR 0018, decision 3): each turn still running
/// was cut short. The outbox already settled the turns its effects ran,
/// and no effect has run since, so what runs now is the Agent's own.
pub fn cut_short(tx: &mut Tx<'_>) -> Result<(), Error> {
    for running in store::every_running(tx.sql())? {
        let agent = Participant::Agent(running.agent);
        writer::tell(tx, agent, &running, Event::CutShort)?;
    }
    Ok(())
}

/// The Project was restored from a file (ADR 0184, decision 6): every Task
/// of it is at rest, as after its Person's stop. What ran as the file was
/// made ends stopped, and every queue is held, so whatever comes to a
/// Task, a message on its way in the file, the news of a wait or of an
/// Arc, waits for its Person. As a `copy` of the Project, whose turns may
/// run on where the file was made, it lets no other Project hear of them.
/// Who wrote in its Tasks only the file says, so one not known may have.
pub fn restored(tx: &mut Tx<'_>, copy: bool) -> Result<(), Error> {
    if copy {
        store::answers_nobody(tx.sql())?;
        store::forget_unconfirmed(tx.sql())?;
        held::let_go_unsaid(tx)?;
    } else {
        store::begin_watch_series(tx.sql())?;
        store::renew_unconfirmed(tx.sql())?;
    }
    marks::rest_unmoved(tx.sql())?;
    store::all_from_file(tx.sql())?;
    let every = store::every_thread(tx.sql())?;
    // Before the ends, which would wake a Later that waits for one.
    for &(thread, agent) in &every {
        starters::wrote::from_a_file(tx.sql(), thread, agent)?;
        laters::rests(tx, Participant::Agent(agent), thread)?;
    }
    for &(thread, agent) in &every {
        let mut turns = store::queued(tx.sql(), thread)?;
        turns.extend(store::running(tx.sql(), thread)?);
        for turn in turns {
            writer::tell(tx, Participant::Agent(agent), &turn, Event::Restored)?;
        }
    }
    // After the ends: one may queue its answer to a Task of this Project.
    for (thread, agent) in every {
        writer::rest(tx, Participant::Agent(agent), thread)?;
    }
    Ok(())
}
