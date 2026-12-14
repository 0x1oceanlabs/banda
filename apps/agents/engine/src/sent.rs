//! What an Agent sent another Task, as Banda shows it in the sender's
//! own Task (ADR 0166, decision 11): an entry of its turn that says to
//! whom, what, and how it stands, which only goes on. The entry's ID
//! goes with the message, so the answer, the refusal and the delivery
//! name it; for a Task of this Project, the turn it asked for keeps it.
//! Here too is Banda's word of it to the sender's Project, which carries
//! how the entry stands.

use crate::elsewhere::{Asked, Asker, arrive, from_elsewhere};
use crate::held::FROM;
use crate::model::{Body, Fact, FromTask, Item, ItemId, Opener, ThreadId, TurnId};
use crate::rules::title::{one_line, start};
use crate::{Sent, emit, store, waits};
use banda_kernel::{
    AgentId, Call, Code, CommandId, Effect, Error, ModuleProject, Outcome, Participant, ProjectId,
    Refusal, Settled, Tx, Undelivered,
};
use rusqlite::{Connection, OptionalExtension, params};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

/// What an Agent asked or told another Task, as its entry shows it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "agents/")]
pub struct SentBody {
    pub to: SentTo,
    pub text: String,
    /// It tells, and waits for no reply.
    #[ts(as = "Option<bool>", optional)]
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub tells: bool,
    pub state: SentState,
    /// Why it came to nothing, in Banda's words, where it did.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
}

/// The Task a message went to, as it was as it went.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "agents/")]
pub struct SentTo {
    pub thread: ThreadId,
    pub title: String,
    /// Another Project's, named as it was; none for one of this Project.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub project: Option<ProjectId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub project_name: Option<String>,
    /// For a Task of another machine of the Person's network: that
    /// machine's name, as it was.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub machine: Option<String>,
}

impl SentTo {
    /// `thread`, titled `title`, of no other Project or machine yet.
    pub fn of(thread: ThreadId, title: String) -> SentTo {
        SentTo {
            thread,
            title,
            project: None,
            project_name: None,
            machine: None,
        }
    }
}

impl From<&Asker> for SentTo {
    /// The Task of another Project that `asker` says.
    fn from(asker: &Asker) -> SentTo {
        SentTo {
            project: Some(asker.place.project),
            project_name: Some(asker.project_name.clone()),
            machine: asker.machine.clone(),
            ..SentTo::of(asker.place.thread, asker.title.clone())
        }
    }
}

/// How a message an Agent sent another Task stands (ADR 0166, decision
/// 11). It only goes on: waits or held, then delivered, then one of the
/// three ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "agents/")]
pub enum SentState {
    /// It waits for that Task's machine, which does not answer now, or
    /// behind an earlier message to that Task that does.
    Waits,
    /// It waits there for that Task's Person to let it in.
    Held,
    Delivered,
    /// That Task's answer came back.
    Answered,
    /// That Task's Person refused it, or did not let it in in time; or
    /// its answer was not let in here.
    Refused,
    /// It never got there: its machine did not answer in time.
    Undelivered,
}

impl SentState {
    /// How far it went: a message never goes back.
    pub fn step(self) -> u8 {
        match self {
            SentState::Waits => 0,
            SentState::Held => 1,
            SentState::Delivered => 2,
            SentState::Answered | SentState::Refused | SentState::Undelivered => 3,
        }
    }
}

/// How a message went on: how it stands now, why it came to nothing
/// where it did, and its Task as that Task's Project names it, once it
/// says.
#[derive(Clone, Debug, Deserialize, Serialize, TS, JsonSchema)]
#[ts(export_to = "agents/")]
pub struct SentWent {
    pub state: SentState,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub why: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    #[schemars(skip)]
    pub named: Option<SentTo>,
}

impl SentWent {
    /// It stands as `state`, with nothing more said.
    pub fn to(state: SentState) -> SentWent {
        SentWent {
            state,
            why: None,
            named: None,
        }
    }

    /// It came to nothing as `state`, for `why`.
    pub fn because(state: SentState, why: impl Into<String>) -> SentWent {
        SentWent {
            why: Some(why.into()),
            ..SentWent::to(state)
        }
    }
}

/// Shows what an Agent asked or told `turn`, a turn of this Project, in
/// its own Task, delivered, and keeps it for `turn`, so its answer names
/// it. What `author`, no Agent, writes, an answer, and what another
/// Project's Agent writes, `from` it, which shows in its own Task, are
/// shown nowhere here.
pub fn here(
    tx: &mut Tx<'_>,
    author: Participant,
    turn: &store::Turn,
    (text, from): (&str, &Option<Box<FromTask>>),
) -> Result<(), Error> {
    let (Participant::Agent(agent), Some(asking), None) = (author, turn.from_thread, from) else {
        return Ok(());
    };
    if turn.opener == Opener::Answered {
        return Ok(());
    }
    let title = store::title(tx.sql(), turn.thread)?.unwrap_or_default();
    let entry = ItemId::new();
    let said = (text.to_owned(), turn.opener == Opener::Tell);
    let to = SentTo::of(turn.thread, title);
    write(tx, (asking, agent), entry, to, said, SentState::Delivered)?;
    tx.sql().execute(
        "INSERT OR REPLACE INTO agents_sent (turn, item) VALUES (?1, ?2)",
        params![turn.id, entry],
    )?;
    Ok(())
}

/// The entry of the asking Task that shows what asked or told `turn`.
fn sent_of(sql: &Connection, turn: TurnId) -> Result<Option<ItemId>, Error> {
    let found = sql.query_row(
        "SELECT item FROM agents_sent WHERE turn = ?1",
        params![turn],
        |row| row.get(0),
    );
    Ok(found.optional()?)
}

/// Writes, in `thread`, what its Agent `agent` sent `to`, standing as
/// `state`, under `id`: in its turn that runs, or the turn of its newest
/// sub-agent at work. With neither, nothing shows it.
pub fn write(
    tx: &mut Tx<'_>,
    (thread, agent): (ThreadId, AgentId),
    id: ItemId,
    to: SentTo,
    (text, tells): (String, bool),
    state: SentState,
) -> Result<(), Error> {
    let turn = match store::running(tx.sql(), thread)? {
        Some(running) => running.id,
        None => match store::newest_lane_at_work(tx.sql(), thread)? {
            Some(lane) => lane.turn,
            None => return Ok(()),
        },
    };
    let item = Item {
        id,
        turn: Some(turn),
        author: Participant::Agent(agent),
        at: tx.now(),
        body: Body::Sent {
            sent: SentBody {
                to,
                text,
                tells,
                state,
                why: None,
            },
        },
    };
    store::insert_item(tx.sql(), thread, &item, None)?;
    shows(tx, thread, item)
}

/// The message the entry `id` shows, sent to the Task `of`, went on as
/// `went` says: its state where that is further than it
/// went, as a word that comes late moves it nowhere, and its Task's name
/// where it had none. An entry of no message to `of`, or none, as of one
/// sent while no turn ran, is passed by.
pub fn stands(tx: &mut Tx<'_>, id: ItemId, of: ThreadId, went: SentWent) -> Result<(), Error> {
    let Some((thread, mut item)) = store::item(tx.sql(), id)? else {
        return Ok(());
    };
    let Body::Sent {
        sent: SentBody { to, state, why, .. },
    } = &mut item.body
    else {
        return Ok(());
    };
    if to.thread != of {
        return Ok(());
    }
    let mut changed = false;
    if went.state.step() > state.step() {
        (*state, *why, changed) = (went.state, went.why, true);
    }
    if let Some(named) = went.named.filter(|named| named.thread == of) {
        changed |= name(to, named);
    }
    if !changed {
        return Ok(());
    }
    store::set_body(tx.sql(), id, &item.body)?;
    shows(tx, thread, item)
}

/// `to` with what `named` says of it that it did not: its title, its
/// Project's name and its machine. Whether it said anything more.
fn name(to: &mut SentTo, named: SentTo) -> bool {
    let before = to.clone();
    if to.title.is_empty() {
        to.title = named.title;
    }
    to.project_name = to.project_name.take().or(named.project_name);
    to.machine = to.machine.take().or(named.machine);
    *to != before
}

/// Says `item`, an entry of what was sent, as it stands now.
fn shows(tx: &mut Tx<'_>, thread: ThreadId, item: Item) -> Result<(), Error> {
    let (Some(turn), Body::Sent { sent }) = (item.turn, item.body) else {
        return Ok(());
    };
    let fact = Fact::MessageSent {
        item: item.id,
        turn,
        sent,
    };
    emit(tx, item.author, thread, &fact)
}

/// Its answer came back for the turn `turn` of this Project asked.
pub fn answered_here(tx: &mut Tx<'_>, turn: &store::Turn) -> Result<(), Error> {
    match sent_of(tx.sql(), turn.id)? {
        Some(entry) => stands(tx, entry, turn.thread, SentWent::to(SentState::Answered)),
        None => Ok(()),
    }
}

/// The answer of `answerer`, a Task of another Project, came back: its
/// entry, which it names, says so.
pub fn answered(tx: &mut Tx<'_>, answerer: &Asker) -> Result<(), Error> {
    let Some(entry) = answerer.sent else {
        return Ok(());
    };
    let went = SentWent {
        named: Some(SentTo::from(answerer)),
        ..SentWent::to(SentState::Answered)
    };
    stands(tx, entry, answerer.place.thread, went)
}

/// What `asked` answers another Project: what became of the message, and
/// the Task it went to as this Project names it, for the sender's entry.
#[derive(Clone, Debug, Serialize, Deserialize, TS)]
#[ts(export, export_to = "agents/")]
pub struct Arrived {
    #[serde(flatten)]
    #[ts(flatten)]
    pub sent: Sent,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub to: Option<SentTo>,
}

/// `sent`, what `thread` of `here` did with a message, as `asked` answers
/// it, with that Task named, `on` this machine: its title only once it is
/// let in, as a Project its Person did not trust learns no more of the
/// Task than its ID before their yes.
pub fn arrived(
    tx: &mut Tx<'_>,
    sent: Sent,
    thread: ThreadId,
    (here, on): (&ModuleProject, Option<String>),
) -> Result<Arrived, Error> {
    let title = if sent.held {
        String::new()
    } else {
        store::title(tx.sql(), thread)?.unwrap_or_default()
    };
    let to = SentTo {
        project: Some(here.id()),
        project_name: Some(here.name()),
        machine: on,
        ..SentTo::of(thread, title)
    };
    Ok(Arrived { sent, to: Some(to) })
}

/// Shows `asked`, a message `from` sends a Task of `project`, in the
/// sender's Task as it waits, in a change of its own: one whose entry
/// cannot be written goes all the same. One that names no entry shows
/// nowhere.
pub(crate) async fn waiting(
    here: &ModuleProject,
    from: (ThreadId, AgentId),
    project: ProjectId,
    asked: &Asked,
) {
    let Some(entry) = asked.asker.sent else {
        return;
    };
    let to = SentTo {
        project: Some(project),
        ..SentTo::of(asked.thread, String::new())
    };
    let said = (asked.text.clone(), asked.tells);
    shown(
        here.write(move |tx| write(tx, from, entry, to, said, SentState::Waits))
            .await,
    );
}

/// Delivers `asked` to `project` by `delivering`, shown in the sender's
/// Task `from` as it goes: written before, so its answer, however soon it
/// comes, finds it there, then as it arrived or did not. One whose machine
/// does not answer now still waits for it.
pub async fn going(
    here: &ModuleProject,
    from: (ThreadId, AgentId),
    (project, asked): (ProjectId, &Asked),
    delivering: impl Future<Output = Result<Value, Undelivered>>,
) -> Result<Value, Undelivered> {
    waiting(here, from, project, asked).await;
    let sent = delivering.await;
    if let (Some(entry), Some(went)) = (asked.asker.sent, went(&sent)) {
        let thread = asked.thread;
        shown(here.write(move |tx| stands(tx, entry, thread, went)).await);
    }
    sent
}

/// How a message went on, as its Project answered: held or delivered,
/// and its Task named as that Project names it; refused, where it said
/// no; else not delivered, as it said why. One that may have arrived,
/// whose machine does not answer now, or which is held until its machine
/// is updated, stands as it did.
pub fn went(sent: &Result<Value, Undelivered>) -> Option<SentWent> {
    match sent {
        Err(Undelivered::Held(_)) => None,
        Ok(sent) => {
            let Arrived { sent, to } = Arrived::deserialize(sent).ok()?;
            let state = if sent.held {
                SentState::Held
            } else {
                SentState::Delivered
            };
            Some(SentWent {
                named: to,
                ..SentWent::to(state)
            })
        }
        Err(Undelivered::Refused(refused)) if refused.code == Code::MayHaveRun => None,
        Err(Undelivered::Refused(refused)) if *refused == banda_kernel::machine_away() => None,
        Err(Undelivered::Refused(refused)) => {
            let state = match refused.code {
                Code::Forbidden => SentState::Refused,
                _ => SentState::Undelivered,
            };
            Some(SentWent::because(
                state,
                refused.message.trim_end_matches('.'),
            ))
        }
    }
}

/// What an entry could not be written: the message goes all the same,
/// and it shows nowhere.
fn shown(written: Result<(), Error>) {
    if let Err(error) = written {
        tracing::warn!(%error, "what an Agent sent shows nowhere");
    }
}

/// `asked` did not arrive, as `settled` says: its machine left the
/// network while it was held for it (ADR 0183, decision 5), or did not
/// answer within `minutes`. Its entry says it was not delivered, and why,
/// which this answers.
pub fn unanswered(
    tx: &mut Tx<'_>,
    asked: &Asked,
    settled: &Settled,
    minutes: u64,
) -> Result<String, Error> {
    let why = match settled {
        Settled::Failed(why) if why == banda_kernel::LEFT => why.clone(),
        _ => format!("its machine did not answer within {minutes} minutes"),
    };
    let went = SentWent::because(SentState::Undelivered, why.clone());
    if let Some(entry) = asked.asker.sent {
        stands(tx, entry, asked.thread, went)?;
    }
    Ok(why)
}

/// The effect that carries Banda's word to a Task of another Project.
pub const SAID: &str = "said-elsewhere";

/// What `said` takes: Banda's word `says`, for `thread`'s Agent, and how
/// the entry of that Task that shows the message stands now.
#[derive(Deserialize, Serialize, TS, JsonSchema)]
#[ts(export_to = "agents/")]
pub struct Noticed {
    thread: ThreadId,
    says: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    stands: Option<SentStands>,
}

/// The entry `entry`, which shows what its Task sent `of`, stands as
/// `went` says.
#[derive(Clone, Deserialize, Serialize, TS, JsonSchema)]
#[ts(export_to = "agents/")]
pub struct SentStands {
    entry: ItemId,
    of: ThreadId,
    went: SentWent,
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
/// `how` says. For an answer, `sender` gave it and asked for nothing:
/// `thread`, which asked for it, hears ([`answer_refused`]).
pub fn refused(tx: &mut Tx<'_>, thread: ThreadId, sender: &Asker, how: &str) -> Result<(), Error> {
    if sender.answers.is_some() {
        return answer_refused(tx, thread, sender, Some(how));
    }
    let Some((title, agent)) = store::title_and_agent(tx.sql(), thread)? else {
        return Ok(());
    };
    let title = start(&one_line(&title), FROM);
    let says = format!(
        "Your message to Task \"{title}\" {how}. Nothing more comes of it, and no watch is set."
    );
    let why = how.strip_prefix("was ").unwrap_or(how);
    let went = SentWent::because(SentState::Refused, why);
    say(tx, (thread, agent), sender, says, went)
}

/// The answer of `answerer` for `thread`, the Task of this Project that
/// asked for it, was not let in: the entry of what it asked says so, and
/// with `how` it went, its Agent is told, once. By that Task's ID: its
/// title is its Project's word, which was not let in.
pub fn answer_refused(
    tx: &mut Tx<'_>,
    thread: ThreadId,
    answerer: &Asker,
    how: Option<&str>,
) -> Result<(), Error> {
    let of = answerer.place.thread;
    if let Some(entry) = answerer.sent {
        let went = SentWent::because(SentState::Refused, "its answer was not let in");
        stands(tx, entry, of, went)?;
    }
    match how {
        Some(how) => {
            let says = format!("The answer of Task {of} {how}. Nothing more comes of it.");
            waits::tell(tx, thread, &says)
        }
        None => Ok(()),
    }
}

/// Queues for `sender` that its message, held, was let into `thread`,
/// which its entry names now.
pub fn let_in(tx: &mut Tx<'_>, thread: ThreadId, sender: &Asker) -> Result<(), Error> {
    // An answer has no entry there: the one here said so as it came in.
    if sender.answers.is_some() {
        return Ok(());
    }
    let Some((title, agent)) = store::title_and_agent(tx.sql(), thread)? else {
        return Ok(());
    };
    let went = SentWent {
        named: Some(SentTo::of(thread, title)),
        ..SentWent::to(SentState::Delivered)
    };
    say(tx, (thread, agent), sender, String::new(), went)
}

/// Queues Banda's word `says` for `sender`, by `agent`, of its message to
/// `thread`, which went on as `went` says: with no word, its Agent is told
/// nothing, and its entry alone moves.
fn say(
    tx: &mut Tx<'_>,
    (thread, agent): (ThreadId, AgentId),
    sender: &Asker,
    says: String,
    went: SentWent,
) -> Result<(), Error> {
    let stands = sender.sent.map(|entry| SentStands {
        entry,
        of: thread,
        went,
    });
    if says.is_empty() && stands.is_none() {
        return Ok(());
    }
    let say = Say {
        id: CommandId::new(),
        agent,
        to: sender.place.project,
        said: Noticed {
            thread: sender.place.thread,
            says,
            stands,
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
/// Project's: moves the entry it names, and tells its Agent, where there
/// is a word. A Task that went to another Project of this machine
/// meanwhile hears it there, as an answer does.
pub async fn said(call: Call, said: Noticed) -> Result<(), Refusal> {
    let author = from_elsewhere(&call, None)?;
    let (thread, says, stands) = (said.thread, said.says.clone(), said.stands.clone());
    let went = call
        .command(move |tx| {
            if store::thread(tx.sql(), thread)?.is_none() {
                return store::went_to(tx.sql(), thread);
            }
            if let Some(SentStands { entry, of, went }) = stands {
                self::stands(tx, entry, of, went)?;
            }
            if !says.is_empty() {
                waits::tell(tx, thread, &says)?;
            }
            Ok(None)
        })
        .await?;
    if let Some(to) = went {
        let params = serde_json::to_value(&said).map_err(|_| Refusal::internal())?;
        let on = call
            .project()
            .deliver(to, CommandId::new(), "said", author, params);
        on.await.map_err(Refusal::from)?;
    }
    Ok(())
}
