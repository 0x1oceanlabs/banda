//! What a Harness says, written into its Thread as it says it: the
//! Agent's replies and thoughts, gathered a moment so they are written
//! together; its tool calls and what their commands print; its Questions,
//! its plan and its notices; the sub-agents it starts, where it starts
//! them; and what it uses and offers, between turns too; and which file
//! its tool calls work on now, and what the turn does, which only memory
//! keeps (`touching.rs`, `doing.rs`). The turn's own state is the
//! writer's (`writer.rs`).
//!
//! A sub-agent's words are written the same way, by a Transcript of its
//! lane ([`Transcript::lane`]): its entries and their facts name the lane
//! by `sub`, and never touch the Thread. Its Questions are the Thread's
//! entries, which name the lane in their body, and are answered by the
//! Thread's mode as they come (ADR 0103, decisions 8 and 28).

mod content;
mod offer;
mod output;

use crate::acp::ToolPart;
use crate::acp::{Answer, Running, Said, ToolChange, unstarted};
use crate::doing::{Doer, Doings};
use crate::full_access::{Chosen, runs_supervised};
use crate::live::{CrewRun, LaneRun, TurnRun};
use crate::model::{
    Body, CrewId, Fact, Item, ItemId, Mode, PlanStep, Settings, SubagentId, ThreadId, ToolKind,
    ToolStatus, TurnId, Usage,
};
use crate::touching::{Place, Toucher, Touches, diffed};
use crate::{emit, lanes, plain, questions, store};
use banda_kernel::{AgentId, Error, ModuleProject, Participant, Tx};
pub use offer::offered;
pub(crate) use output::fit;
use output::{Piece, Pieces, Text};
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{mpsc, oneshot, watch};
use tokio::time::Instant;

/// How long pieces of a reply gather before they are written together.
const GATHER: Duration = Duration::from_millis(80);

/// Returns at `at`, or never without one.
pub async fn until(at: Option<Instant>) {
    match at {
        Some(at) => tokio::time::sleep_until(at).await,
        None => std::future::pending().await,
    }
}

/// Writes a line from Banda into the Thread.
pub fn notice(
    tx: &mut Tx<'_>,
    agent: Participant,
    thread: ThreadId,
    turn: Option<TurnId>,
    text: String,
) -> Result<ItemId, Error> {
    notice_for(tx, agent, thread, turn, text, None)
}

/// [`notice`] whose Agent reads `to_agent` in place of `text` (#4129).
pub fn notice_for(
    tx: &mut Tx<'_>,
    agent: Participant,
    thread: ThreadId,
    turn: Option<TurnId>,
    text: String,
    to_agent: Option<String>,
) -> Result<ItemId, Error> {
    let item = Item {
        id: ItemId::new(),
        turn,
        author: agent,
        at: tx.now(),
        body: Body::Notice {
            text: text.clone(),
            agent: to_agent.clone(),
        },
    };
    store::put(tx.sql(), thread, &item, None, None)?;
    let fact = Fact::NoticePosted {
        item: item.id,
        turn,
        text,
        sub: None,
        agent: to_agent,
    };
    emit(tx, agent, thread, &fact)?;
    Ok(item.id)
}

/// Writes what the Agent has used in the Thread, when that changed.
pub fn used(
    tx: &mut Tx<'_>,
    agent: Participant,
    thread: ThreadId,
    usage: Usage,
) -> Result<(), Error> {
    if store::usage(tx.sql(), thread)?.as_ref() == Some(&usage) {
        return Ok(());
    }
    store::set_usage(tx.sql(), thread, &usage)?;
    emit(tx, agent, thread, &Fact::ThreadUsed { thread, usage })
}

/// What the Harness did by itself, from what it ran to what it runs now:
/// started or left its plan, or moved to another of its own modes, which
/// is the Thread's then and says so (ADR 0200, decision 3).
pub(crate) struct Moved {
    planned: bool,
    notice: Option<String>,
}

impl Moved {
    pub(crate) fn of(harness: &str, ran: &Running, now: &Running) -> Moved {
        let planned = now.native && now.plan != ran.plan;
        let notice = (now.own.as_deref())
            .filter(|_| now.native && !planned && now.own != ran.own)
            .map(|own| {
                let named = (now.offer.modes.iter()).find(|mode| mode.id == own);
                let runs = named.map_or(own, |mode| &mode.name);
                format!("{harness} switched itself to {runs}.")
            });
        Moved { planned, notice }
    }

    fn any(&self) -> bool {
        self.planned || self.notice.is_some()
    }
}

/// What the Harness says it runs now, in `turn` or between turns: the
/// Thread's settings follow what it `moved` to by itself, a notice says a
/// mode it moved to, and its offer is kept.
pub(crate) fn runs(
    tx: &mut Tx<'_>,
    agent: Participant,
    thread: ThreadId,
    turn: Option<TurnId>,
    ran: &Running,
    now: &Running,
    moved: Moved,
) -> Result<(), Error> {
    let changed = moved.any() && switched(tx, agent, thread, ran, now)?;
    if let Some(text) = moved.notice.filter(|_| changed) {
        notice(tx, agent, thread, turn, text)?;
    }
    offered(tx, agent, thread, now)
}

/// The Harness started or left its plan, or moved to another of its own
/// modes, by itself, as Claude Code does when a plan is accepted: the
/// Thread's settings follow, its mode only if the Harness moved that too
/// (ADR 0200, decision 3). Full access the Harness moved to is
/// no Person's choice (ADR 0083): the fence keeps it, or the next turn
/// runs Supervised. Whether the settings changed.
fn switched(
    tx: &mut Tx<'_>,
    agent: Participant,
    thread: ThreadId,
    ran: &Running,
    now: &Running,
) -> Result<bool, Error> {
    let before = store::settings(tx.sql(), thread)?;
    let mut settings = before.clone();
    settings.plan = now.plan;
    if now.mode != ran.mode
        && let Some(mode) = now.mode
    {
        settings.mode = mode;
    }
    // Its own mode, which a plan it starts leaves as it was.
    if now.own != ran.own && now.own.is_some() {
        settings.own_mode = now.own.clone();
    }
    let settings = crate::full_access::own_mode_kept(&before, settings, &now.offer.modes);
    if settings == before {
        return Ok(false);
    }
    if settings.mode != before.mode {
        let chosen = (settings.mode == Mode::FullAccess).then_some(Chosen::Fenced);
        store::set_full_access(tx.sql(), thread, chosen)?;
    }
    store::set_settings(tx.sql(), thread, &settings)?;
    emit(
        tx,
        agent,
        thread,
        &Fact::ThreadConfigured {
            thread,
            settings,
            supervised: None,
        },
    )?;
    Ok(true)
}

/// Who holds what a Transcript hears, for its Questions: a turn that
/// runs, or a sub-agent's lane, held while it is at work.
#[derive(Clone, Copy)]
pub enum Holder<'a> {
    Turn(&'a TurnRun),
    /// None once the sub-agent ended: nobody waits on what it asks then.
    Lane(Option<&'a LaneRun>),
    /// A Crew at work, whose agents ask between turns; none once it ended.
    Crew(Option<&'a CrewRun>),
}

impl Holder<'_> {
    /// Holds a Question until a Person answers it; false, the Harness
    /// told at once, when nobody will.
    fn ask(self, item: ItemId, answer: oneshot::Sender<Answer>) -> bool {
        match self {
            Holder::Turn(run) => run.ask(item, answer),
            Holder::Lane(Some(run)) => run.ask(item, answer),
            Holder::Crew(Some(run)) => run.ask(item, answer),
            Holder::Lane(None) | Holder::Crew(None) => {
                let _ = answer.send(Answer::Cancelled);
                false
            }
        }
    }

    fn forget(self, item: ItemId) {
        match self {
            Holder::Turn(run) => run.forget(item),
            Holder::Lane(Some(run)) => run.forget(item),
            Holder::Crew(Some(run)) => run.forget(item),
            Holder::Lane(None) | Holder::Crew(None) => {}
        }
    }

    fn take_steered(self) -> bool {
        match self {
            Holder::Turn(run) => run.take_steered(),
            Holder::Lane(run) => run.is_some_and(LaneRun::take_steered),
            // No message goes into a Crew.
            Holder::Crew(_) => false,
        }
    }
}

/// A tool call the Thread shows.
struct Shown {
    item: ItemId,
    title: String,
    /// What it does in its Harness's words, which Claude Code says again
    /// with each part of its input.
    about: Option<String>,
    kind: ToolKind,
    printed: output::Printed,
}

/// Writes what the Harness says into the Thread, or what one of its
/// sub-agents says into its lane.
pub struct Transcript {
    project: ModuleProject,
    thread: ThreadId,
    /// The turn it writes in: a sub-agent's launch turn, for its lane.
    turn: TurnId,
    agent: AgentId,
    /// The sub-agent whose lane it writes; none for the Thread's own.
    sub: Option<SubagentId>,
    /// The Crew whose agents' calls and Questions it writes between turns,
    /// in the Crew's turn, as the Thread's entries (ADR 0103, decision 28).
    crew: Option<CrewId>,
    /// The Harness's name, for plain words.
    harness: String,
    /// What the turn started with, and what the session runs with now.
    settings: Settings,
    running: Running,
    pieces: Pieces,
    /// The tool calls the Thread shows, by the Harness's IDs.
    tools: HashMap<String, Shown>,
    /// The open Questions it asked, by the Harness's IDs for them.
    asked: HashMap<String, ItemId>,
    /// The item that shows the Agent's plan for this turn, once it made one.
    plan: Option<ItemId>,
    /// The messages to its sub-agents after their briefs, by the Harness's
    /// IDs for them: the item that shows each, and its words so far.
    messages: HashMap<String, (ItemId, Option<String>)>,
    /// The Harness's ID for the message it says now, when it gives one.
    message: Option<String>,
    due: Option<Instant>,
    /// When the account may be used again, if the Harness said it reached
    /// its limit.
    pub(crate) resets: Option<i64>,
    /// Which file its tool calls work on now; nothing once it is let go,
    /// and for a sub-agent nothing while it is not at work.
    toucher: Option<Toucher>,
    /// What the turn does now; nothing once it is let go, and none for a
    /// sub-agent, which adds no doing.
    doer: Option<Doer>,
    /// For a sub-agent, where its words move when the Thread last stepped
    /// (ADR 0103, decision 8).
    stepped: Option<Arc<Doings>>,
    /// How many things the Harness said it wrote, all once it ends
    /// ([`Transcript::written`]).
    written: watch::Sender<usize>,
}

impl Transcript {
    /// `doer` says what the turn does from its start, before its Harness
    /// says anything.
    pub fn new(
        project: ModuleProject,
        turn: &store::Turn,
        harness: String,
        settings: Settings,
        running: Running,
        touches: &Arc<Touches>,
        doer: Doer,
    ) -> Transcript {
        Transcript {
            toucher: Some(Toucher::new(touches.clone(), project.id(), turn.thread)),
            doer: Some(doer),
            stepped: None,
            project,
            thread: turn.thread,
            turn: turn.id,
            agent: turn.agent,
            sub: None,
            crew: None,
            harness,
            settings,
            running,
            pieces: Pieces::default(),
            tools: HashMap::new(),
            asked: HashMap::new(),
            plan: None,
            messages: HashMap::new(),
            message: None,
            due: None,
            resets: None,
            written: watch::Sender::new(0),
        }
    }

    /// Writes what sub-agent `sub`, started in `turn` of `thread`, says
    /// into its lane: `native` when its Thread's session keeps to the
    /// Thread's mode itself, as its Harness has modes of its own. Its words
    /// move when the Thread last stepped, in `doings`; it touches files
    /// only while it is at work ([`Transcript::set_toucher`]).
    #[expect(clippy::too_many_arguments, reason = "a lane's place and its Harness")]
    pub fn lane(
        project: ModuleProject,
        thread: ThreadId,
        agent: AgentId,
        turn: TurnId,
        sub: SubagentId,
        harness: String,
        running: Running,
        doings: Arc<Doings>,
    ) -> Transcript {
        Transcript {
            toucher: None,
            doer: None,
            stepped: Some(doings),
            project,
            thread,
            turn,
            agent,
            sub: Some(sub),
            crew: None,
            harness,
            settings: Settings::default(),
            running,
            pieces: Pieces::default(),
            tools: HashMap::new(),
            asked: HashMap::new(),
            plan: None,
            messages: HashMap::new(),
            message: None,
            due: None,
            resets: None,
            written: watch::Sender::new(0),
        }
    }

    /// Writes what the agents of Crew `crew`, started in `turn` of
    /// `thread`, do between turns: their calls and Questions, as the
    /// Thread's entries in that turn, which touch the Thread nowhere (ADR
    /// 0103, decision 28). Its Questions are answered as a sub-agent's,
    /// by the Thread's mode as they ask, unless its Harness keeps the mode.
    pub fn crew(
        project: ModuleProject,
        thread: ThreadId,
        agent: AgentId,
        turn: TurnId,
        crew: CrewId,
        harness: String,
        running: Running,
    ) -> Transcript {
        Transcript {
            toucher: None,
            doer: None,
            stepped: None,
            project,
            thread,
            turn,
            agent,
            sub: None,
            crew: Some(crew),
            harness,
            settings: Settings::default(),
            running,
            pieces: Pieces::default(),
            tools: HashMap::new(),
            asked: HashMap::new(),
            plan: None,
            messages: HashMap::new(),
            message: None,
            due: None,
            resets: None,
            written: watch::Sender::new(0),
        }
    }

    /// Which file a sub-agent's calls work on, while it is at work.
    pub fn set_toucher(&mut self, toucher: Option<Toucher>) {
        self.toucher = toucher;
    }

    /// How many things the Harness said it wrote, to wait on, as a cost
    /// waits for a Question asked just before (#3221): all, once it ends.
    pub fn written(&self) -> watch::Receiver<usize> {
        self.written.subscribe()
    }

    /// Writes what the Harness says until it ends the turn, or until `cut`
    /// comes while it still talks: what came on `hear` by then is written,
    /// and no more is heard.
    pub async fn listen(
        &mut self,
        holder: Holder<'_>,
        hear: &mut mpsc::UnboundedReceiver<Said>,
        cut: impl Future<Output = ()>,
    ) -> Result<(), String> {
        let listened = self.write_all(holder, hear, cut).await;
        self.written.send_replace(usize::MAX);
        listened
    }

    async fn write_all(
        &mut self,
        holder: Holder<'_>,
        hear: &mut mpsc::UnboundedReceiver<Said>,
        cut: impl Future<Output = ()>,
    ) -> Result<(), String> {
        let mut cut = std::pin::pin!(cut);
        let mut was_cut = false;
        loop {
            let due = self.due;
            let gathered = until(due);
            // Looked at first: a sub-agent's word that moves when the
            // Thread tires wakes the loop, which asks again when.
            let moved = self.doer.as_ref().map(Doer::moved);
            let saying = until(self.doer.as_ref().and_then(Doer::due));
            tokio::select! {
                biased;
                said = hear.recv() => match said {
                    Some(said) => {
                        self.hear(holder, said).await?;
                        self.written.send_modify(|written| *written += 1);
                    }
                    None => break,
                },
                // Between two things it said, so none is written in part:
                // what came by then is written, and no more comes.
                () = &mut cut, if !was_cut => {
                    was_cut = true;
                    hear.close();
                }
                () = gathered => self.write_gathered().await?,
                () = saying => if let Some(doer) = &mut self.doer {
                    doer.say();
                },
                () = async { match moved {
                    Some(moved) => moved.await,
                    None => std::future::pending().await,
                } } => {}
            }
        }
        self.close().await
    }

    /// When what is gathered is written, if anything is.
    pub fn due(&self) -> Option<Instant> {
        self.due
    }

    /// Writes one thing the Harness said.
    pub async fn hear(&mut self, holder: Holder<'_>, said: Said) -> Result<(), String> {
        match (&mut self.doer, &self.stepped) {
            (Some(doer), _) => doer.hear(&said),
            (None, Some(doings)) => {
                let at = banda_kernel::now_ms();
                doings.stepped(self.project.id(), self.thread, at);
            }
            (None, None) => {}
        }
        match said {
            Said::Reply { text, message } => {
                self.after_steer(holder).await?;
                self.next_message(message).await?;
                self.gather(Text::Reply, &text).await
            }
            Said::Thought { text, message } => {
                self.after_steer(holder).await?;
                self.next_message(message).await?;
                self.gather(Text::Thought, &text).await
            }
            Said::ToolStarted {
                call,
                title,
                about,
                tool,
                status,
                content,
                places,
                compacts,
            } => {
                self.close().await?;
                if compacts && self.sub.is_none() && !self.tools.contains_key(&call) {
                    self.compacted().await?;
                }
                self.start_tool(call, title, about, tool, status, content, &places)
                    .await
            }
            Said::ToolChanged {
                call,
                mut change,
                output,
                places,
            } => {
                // What the Agent says after a tool call moves on is a new
                // message; what the command prints is gathered still.
                self.end_text().await?;
                if !self.tools.contains_key(&call) {
                    let titled = change.title.take();
                    let (tool, title, status) = unstarted(titled.as_deref(), change.status.take());
                    let content = change.content.take().unwrap_or_default();
                    let about = change.about.take();
                    self.start_tool(
                        call.clone(),
                        title.to_owned(),
                        about,
                        tool,
                        status,
                        content,
                        &places,
                    )
                    .await?;
                } else {
                    // What it works on now, if it says.
                    let shown = change.content.iter().flatten();
                    let diff = diffed(shown.filter_map(ToolPart::shown));
                    if (!places.is_empty() || diff.is_some())
                        && let Some(toucher) = &self.toucher
                    {
                        toucher.tool(self.tools[&call].kind, &places, diff);
                    }
                }
                let shown = self.tools.get_mut(&call).expect("started above");
                if let Some(text) = output {
                    shown.printed.add(&text);
                    self.due.get_or_insert_with(|| Instant::now() + GATHER);
                }
                // Only a command is said by its purpose, and the same words
                // again change nothing.
                if shown.kind != ToolKind::Execute || change.about == shown.about {
                    change.about = None;
                }
                if change.is_empty() {
                    return Ok(());
                }
                if let Some(title) = &change.title {
                    shown.title.clone_from(title);
                }
                if change.about.is_some() {
                    shown.about.clone_from(&change.about);
                }
                let id = shown.item;
                // What it printed comes before how it ended.
                self.write_output().await?;
                self.change_tool(id, change).await
            }
            Said::Asks {
                call,
                title,
                tool,
                offered,
                form,
                plan,
                start,
                answer,
            } => {
                self.close().await?;
                let known = self.tools.get(&call);
                let tool = tool.or(known.map(|shown| shown.kind));
                let shown = known.map(|shown| shown.title.clone());
                // A sub-agent's permission says what its call says, as its
                // row does: Codex titles every one "Run command" (ADR 0103,
                // decision 28). The Agent's own keep the Harness's words.
                let called = shown.clone().filter(|said| {
                    self.sub.is_some()
                        && form.is_none()
                        && plan.is_none()
                        && !said.trim().is_empty()
                });
                let title = called.or(title).or(shown);
                let by_mode = match (self.sub, self.crew) {
                    // The Agent's own keep their turn's mode.
                    (None, None) => self
                        .running
                        .answers_by_mode(self.settings.mode, self.settings.own_mode.as_deref())
                        .then_some(self.settings.mode),
                    // A sub-agent, or a Crew's agent, may ask after its turn
                    // ended: by the Thread's mode as it asks (ADR 0103,
                    // decision 28).
                    _ => {
                        let (now, own) = self.mode_now().await?;
                        (self.running.answers_by_mode(now, own.as_deref())).then_some(now)
                    }
                };
                let tool = tool.unwrap_or(ToolKind::Other);
                let (sub, crew) = (self.sub, self.crew);
                let asker = self
                    .project
                    .read(move |sql| crate::listing::asker(sql, sub, crew))
                    .await
                    .map_err(plain)?;
                let whose = questions::Whose {
                    sub: self.sub,
                    asker,
                    crew: self.crew,
                    start: start.map(|start| *start),
                };
                let asked =
                    questions::ask(self.turn, by_mode, tool, title, offered, form, plan, whose);
                let (id, body, asked) = match asked {
                    Ok(questions::Asked::Open(opened)) => *opened,
                    Ok(questions::Asked::ByMode(once)) => {
                        let _ = answer.send(Answer::Chose(once));
                        return Ok(());
                    }
                    Err(error) => {
                        let _ = answer.send(Answer::Cancelled);
                        return Err(error);
                    }
                };
                // Held before it is written, so an answer finds it.
                if !holder.ask(id, answer) {
                    return Ok(());
                }
                let written = self.put(id, body, asked, None).await;
                if written.is_err() {
                    holder.forget(id);
                } else {
                    self.asked.insert(call, id);
                }
                written
            }
            Said::Withdrawn(call) => {
                let Some(id) = self.asked.remove(&call) else {
                    return Ok(());
                };
                holder.forget(id);
                let agent = Participant::Agent(self.agent);
                self.project
                    .write(move |tx| questions::withdrawn(tx, agent, id, None))
                    .await
                    .map_err(plain)
            }
            Said::Notice(text) => {
                self.close().await?;
                let id = ItemId::new();
                let posted = Fact::NoticePosted {
                    item: id,
                    turn: Some(self.turn),
                    text: text.clone(),
                    sub: self.sub,
                    agent: None,
                };
                let body = Body::Notice { text, agent: None };
                self.put(id, body, posted, None).await
            }
            Said::Steps(steps) => match self.plan {
                Some(id) => self.change_plan(id, steps).await,
                // A plan cleared before there was one shows nothing.
                None if steps.is_empty() => Ok(()),
                None => {
                    self.end_text().await?;
                    let id = ItemId::new();
                    self.plan = Some(id);
                    let made = Fact::PlanMade {
                        item: id,
                        turn: self.turn,
                        steps: steps.clone(),
                        sub: self.sub,
                    };
                    self.put(id, Body::Plan { steps }, made, None).await
                }
            },
            Said::Used { usage, resets, .. } => {
                if resets.is_some() {
                    self.resets = resets;
                }
                let (thread, agent) = (self.thread, Participant::Agent(self.agent));
                self.project
                    .write(move |tx| used(tx, agent, thread, usage))
                    .await
                    .map_err(plain)
            }
            Said::Runs { ran, now } => {
                self.running = (*now).clone();
                let moved = Moved::of(&self.harness, &ran, &now);
                // What it says after a switch reads after it; a new list of
                // options or slash commands leaves its text whole.
                if moved.any() {
                    self.close().await?;
                }
                let (thread, agent, turn) =
                    (self.thread, Participant::Agent(self.agent), self.turn);
                self.project
                    .write(move |tx| runs(tx, agent, thread, Some(turn), &ran, &now, moved))
                    .await
                    .map_err(plain)
            }
            // A sub-agent starts here, after what was said before it: its
            // lane, under this one's for a nested one, and in this turn,
            // its root's launch turn (ADR 0103, decision 7).
            Said::Subagent { announced, started } => {
                self.close().await?;
                let (thread, agent) = (self.thread, Participant::Agent(self.agent));
                let (turn, parent) = (self.turn, self.sub);
                let kept = self
                    .project
                    .write(move |tx| lanes::start(tx, agent, thread, &announced, turn, parent))
                    .await
                    .map_err(plain)?;
                let _ = started.send(kept);
                Ok(())
            }
            Said::Messaged {
                child,
                message,
                text,
            } => {
                self.close().await?;
                self.messaged(child, message, text).await
            }
        }
    }

    /// Writes a message to sub-agent `child` after its brief, `message`,
    /// with its words so far (ADR 0103, decision 25): where its parent
    /// sent it, that it went; in its own lane, what it said. The same
    /// message again is the same entry, with its words now. One to a child
    /// the Thread keeps no lane for shows nothing.
    async fn messaged(
        &mut self,
        child: String,
        message: String,
        text: Option<String>,
    ) -> Result<(), String> {
        let item = match self.messages.get(&message) {
            Some((_, said)) if *said == text => return Ok(()),
            Some((item, _)) => *item,
            None => ItemId::new(),
        };
        let thread = self.thread;
        let to = self
            .project
            .read(move |sql| store::lane_of_child(sql, thread, &child))
            .await
            .map_err(plain)?;
        let Some(subagent) = to else {
            return Ok(());
        };
        self.messages.insert(message, (item, text.clone()));
        let fact = Fact::SubagentMessaged {
            item,
            turn: self.turn,
            subagent,
            text: text.clone(),
            sub: self.sub,
        };
        self.put(item, Body::Messaged { subagent, text }, fact, None)
            .await
    }

    /// The mode a sub-agent's Question is answered by as it asks, and the
    /// Agent's own one: the Thread's now, Supervised and none where the
    /// fence does not keep its Full access, as a turn's start makes it.
    async fn mode_now(&self) -> Result<(Mode, Option<String>), String> {
        let (thread, fence) = (self.thread, self.project.environment().fence());
        self.project
            .read(move |sql| {
                let Settings { mode, own_mode, .. } = store::settings(sql, thread)?;
                let chosen = store::full_access(sql, thread)?;
                Ok(match runs_supervised(mode, chosen, &fence) {
                    Some(_) => (Mode::Supervised, None),
                    None => (mode, own_mode),
                })
            })
            .await
            .map_err(plain)
    }

    #[expect(clippy::too_many_arguments, reason = "a call as its Harness starts it")]
    async fn start_tool(
        &mut self,
        call: String,
        title: String,
        about: Option<String>,
        tool: ToolKind,
        status: ToolStatus,
        content: Vec<ToolPart>,
        places: &[Place],
    ) -> Result<(), String> {
        let id = ItemId::new();
        // Only a command is said by its purpose.
        let about = about.filter(|_| tool == ToolKind::Execute);
        let shown = Shown {
            item: id,
            title: title.clone(),
            about: about.clone(),
            kind: tool,
            printed: output::Printed::default(),
        };
        self.tools.insert(call, shown);
        let content = content::keep(&self.project, content).await?;
        if let Some(toucher) = &self.toucher {
            toucher.tool(tool, places, diffed(&content));
        }
        let started = Fact::ToolStarted {
            item: id,
            turn: self.turn,
            title: title.clone(),
            about: about.clone(),
            tool,
            status,
            content: content.clone(),
            sub: self.sub,
        };
        let body = Body::Tool {
            title,
            about,
            tool,
            status,
            content,
            output: None,
            more: false,
        };
        self.put(id, body, started, None).await
    }

    /// The Thread's divider where its Harness compacts its session
    /// (#3529): what was said above it, the Agent has only in summary.
    async fn compacted(&self) -> Result<(), String> {
        let (thread, turn, agent) = (self.thread, self.turn, Participant::Agent(self.agent));
        self.project
            .write(move |tx| crate::divider::compacted(tx, agent, thread, turn))
            .await
            .map_err(plain)
    }

    async fn change_tool(&self, id: ItemId, change: ToolChange) -> Result<(), String> {
        let (thread, agent) = (self.thread, Participant::Agent(self.agent));
        let ToolChange {
            title,
            about,
            status,
            content,
            exit,
        } = change;
        let content = match content {
            Some(parts) => Some(content::keep(&self.project, parts).await?),
            None => None,
        };
        self.project
            .write(move |tx| {
                if let Some((_, mut item)) = store::item(tx.sql(), id)?
                    && let Body::Tool {
                        title: shown,
                        about: said,
                        status: now,
                        content: shows,
                        output,
                        ..
                    } = &mut item.body
                {
                    if let Some(title) = &title {
                        shown.clone_from(title);
                    }
                    if about.is_some() {
                        said.clone_from(&about);
                    }
                    if let Some(status) = status {
                        *now = status;
                    }
                    if let Some(content) = &content {
                        store::tool_images(tx.sql(), content, id, agent, tx.now())?;
                        shows.clone_from(content);
                    }
                    if exit.is_some() {
                        output.get_or_insert_default().exit.clone_from(&exit);
                    }
                    store::set_body(tx.sql(), id, &item.body)?;
                }
                let changed = Fact::ToolChanged {
                    item: id,
                    title,
                    about,
                    status,
                    content,
                    exit,
                };
                emit(tx, agent, thread, &changed)
            })
            .await
            .map_err(plain)
    }

    async fn change_plan(&self, id: ItemId, steps: Vec<PlanStep>) -> Result<(), String> {
        let (thread, agent) = (self.thread, Participant::Agent(self.agent));
        self.project
            .write(move |tx| {
                store::set_body(
                    tx.sql(),
                    id,
                    &Body::Plan {
                        steps: steps.clone(),
                    },
                )?;
                emit(tx, agent, thread, &Fact::PlanChanged { item: id, steps })
            })
            .await
            .map_err(plain)
    }

    /// Writes what each command printed since the last time, as far as the
    /// Thread keeps it.
    async fn write_output(&mut self) -> Result<(), String> {
        let printed: Vec<_> = self
            .tools
            .values_mut()
            .filter_map(|shown| {
                let (text, cut) = shown.printed.take()?;
                Some((shown.item, text, cut))
            })
            .collect();
        if printed.is_empty() {
            return Ok(());
        }
        let (thread, agent) = (self.thread, Participant::Agent(self.agent));
        self.project
            .write(move |tx| {
                for (id, text, cut) in printed {
                    if let Some((_, mut item)) = store::item(tx.sql(), id)?
                        && let Body::Tool { output, .. } = &mut item.body
                    {
                        let output = output.get_or_insert_default();
                        output.text.push_str(&text);
                        output.cut |= cut;
                        store::set_body(tx.sql(), id, &item.body)?;
                    }
                    let fact = Fact::ToolOutput {
                        item: id,
                        text,
                        cut,
                    };
                    emit(tx, agent, thread, &fact)?;
                }
                Ok(())
            })
            .await
            .map_err(plain)
    }

    async fn gather(&mut self, kind: Text, text: &str) -> Result<(), String> {
        if let Some(ended) = self.pieces.add(kind, text, ItemId::new()) {
            self.write(ended).await?;
        }
        if self.due.is_none() {
            self.due = Some(Instant::now() + GATHER);
        }
        Ok(())
    }

    /// Writes what has gathered.
    pub async fn write_gathered(&mut self) -> Result<(), String> {
        self.due = None;
        if let Some(piece) = self.pieces.take() {
            self.write(piece).await?;
        }
        self.write_output().await
    }

    /// Writes what is gathered and ends the open item.
    pub async fn close(&mut self) -> Result<(), String> {
        self.due = None;
        self.end_text().await?;
        self.write_output().await
    }

    /// A message a Person sent into the turn ends what the Agent said
    /// before it, for a Harness that does not name its messages.
    async fn after_steer(&mut self, holder: Holder<'_>) -> Result<(), String> {
        if holder.take_steered() {
            self.end_text().await?;
        }
        Ok(())
    }

    /// A message the Harness names anew ends the one it said before.
    async fn next_message(&mut self, message: Option<String>) -> Result<(), String> {
        if message.is_none() {
            return Ok(());
        }
        if self.message.is_some() && message != self.message {
            self.end_text().await?;
        }
        self.message = message;
        Ok(())
    }

    /// Ends the open message or thought: what the Agent says next starts a
    /// new one.
    async fn end_text(&mut self) -> Result<(), String> {
        match self.pieces.close() {
            Some(piece) => self.write(piece).await,
            None => Ok(()),
        }
    }

    /// Writes a piece of a reply or a thought; a reply keeps the ID the
    /// Harness gave its message, which a fork goes to (ADR 0027).
    async fn write(&self, Piece { item, kind, text }: Piece) -> Result<(), String> {
        let grew = kind.grew(item, self.turn, text.clone(), self.sub);
        let named = match kind {
            Text::Reply => self.message.clone(),
            Text::Thought => None,
        };
        self.put(item, kind.body(text), grew, named).await
    }

    /// Writes an item, or a piece of one, and the fact of it; a reply
    /// with `named`, the ID the Harness gave its message. A sub-agent's
    /// goes into its lane, and neither it nor a Crew's touches the Thread;
    /// but a Question, whoever asks, is the Thread's (ADR 0103, decision 8).
    async fn put(
        &self,
        id: ItemId,
        body: Body,
        fact: Fact,
        named: Option<String>,
    ) -> Result<(), String> {
        let (thread, turn, agent) = (self.thread, self.turn, Participant::Agent(self.agent));
        let (sub, crew) = (self.sub, self.crew);
        let asks = matches!(body, Body::Question { .. });
        let lane = if asks { None } else { sub };
        self.project
            .write(move |tx| {
                let item = Item {
                    id,
                    turn: Some(turn),
                    author: agent,
                    at: tx.now(),
                    body,
                };
                store::put(tx.sql(), thread, &item, named.as_deref(), lane)?;
                if let Body::Tool { content, .. } = &item.body {
                    store::tool_images(tx.sql(), content, id, agent, tx.now())?;
                }
                if let Some(crew) = crew {
                    store::set_item_crew(tx.sql(), id, crew)?;
                }
                if asks || (sub.is_none() && crew.is_none()) {
                    crate::writer::touched(tx, agent, thread)?;
                }
                emit(tx, agent, thread, &fact)?;
                // Its agent asks while it is open (#1846).
                match (crew, &item.body) {
                    (Some(crew), Body::Question { .. }) => crate::crews::asks_moved(tx, crew),
                    _ => Ok(()),
                }
            })
            .await
            .map_err(plain)
    }
}
