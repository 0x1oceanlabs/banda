//! What an Agent sent another Task, as Banda shows it in the sender's
//! own Task (ADR 0166, decision 11): an entry of its turn that says to
//! whom, what, and how it stands, which only goes on. The entry's ID
//! goes with the message, so the answer, the refusal and the delivery
//! name it; for a Task of this Project, the turn it asked for keeps it.
//! Here too is Banda's word of it to the sender's Project, which carries
//! how the entry stands.

use crate::elsewhere::{Asked, Asker, Place, arrive, from_elsewhere};
use crate::model::{Body, Fact, FromTask, Item, ItemId, Opener, ThreadId, TurnId};
use crate::rules::title::{one_line, start};
use crate::{Sent, emit, starters, store};
use banda_kernel::{
    AgentId, Call, Code, CommandId, Effect, Error, ModuleProject, Outcome, Participant, ProjectId,
    Refusal, Settled, Tx, Undelivered,
};
use rusqlite::{Connection, OptionalExtension, params};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

mod whose;

pub use whose::{Whose, asked_for, end, is_over, keep, tell, whose};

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
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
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

/// Why one that was stopped did not go, as its entry says it.
pub(crate) const LEFT: &str = "the person it was for was removed from this machine";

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

    /// Whether it came to nothing.
    fn nothing(&self) -> bool {
        matches!(self.state, SentState::Refused | SentState::Undelivered)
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

/// Keeps for `again`, a turn that tries `turn`'s message once more, the entry
/// that shows what asked it.
pub fn tried_again(sql: &Connection, turn: TurnId, again: TurnId) -> Result<(), Error> {
    sql.execute(
        "INSERT INTO agents_sent (turn, item) SELECT ?2, item FROM agents_sent WHERE turn = ?1",
        params![turn, again],
    )?;
    Ok(())
}

/// The entry of the asking Task that shows what asked or told `turn`.
pub fn sent_of(sql: &Connection, turn: TurnId) -> Result<Option<ItemId>, Error> {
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

/// Says the entry `id` again as it stands, for what reads it with what
/// changed beside it since: what waits in the outbox (`queued::keep`).
pub(crate) fn again(tx: &mut Tx<'_>, id: ItemId) -> Result<(), Error> {
    match store::item(tx.sql(), id)? {
        Some((thread, item)) => shows(tx, thread, item),
        None => Ok(()),
    }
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

/// The message that asked `turn`, of this Project, went on as `went` says:
/// its answer came back, or it was stopped before its turn ran.
pub fn went_here(tx: &mut Tx<'_>, turn: &store::Turn, went: SentWent) -> Result<(), Error> {
    match sent_of(tx.sql(), turn.id)? {
        Some(entry) => stands(tx, entry, turn.thread, went),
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
/// Task than its ID, and whether it takes a message, before their yes.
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
/// sender's Task as it waits, and keeps whose it is ([`whose::keep`]), in a
/// change of its own: one whose entry cannot be written goes all the same.
/// One that names no entry shows nowhere.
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
    let (said, of) = ((asked.text.clone(), asked.tells), asked.thread);
    let written = here.write(move |tx| {
        write(tx, from, entry, to, said, SentState::Waits)?;
        whose::keep(tx.sql(), from.0, entry, of).map(drop)
    });
    shown(written.await);
}

/// Delivers `asked` to `project` by `delivering`, shown in the sender's
/// Task `from` as it goes: written before, so its answer, however soon it
/// comes, finds it there, then as it arrived or did not ([`went_on`]). One
/// whose machine does not answer now, or held for an older Banda, still
/// waits for it, in the outbox, which says how it went.
pub async fn going(
    here: &ModuleProject,
    from: (ThreadId, AgentId),
    (project, asked): (ProjectId, &Asked),
    delivering: impl Future<Output = Result<Value, Undelivered>>,
) -> Result<Value, Undelivered> {
    waiting(here, from, project, asked).await;
    let sent = delivering.await;
    let went = went(&sent);
    // How it went, or that it may have arrived: not one still on its way
    // in the outbox, nor what its Project answered in words this build
    // does not read, which arrived all the same.
    let settled =
        went.is_some() || matches!(&sent, Err(Undelivered::Refused(refused)) if unsure(refused));
    if settled {
        let (asked, agent) = (asked.clone(), from.1);
        shown(
            here.write(move |tx| went_on(tx, &asked, agent, went).map(drop))
                .await,
        );
    }
    sent
}

/// The message `asked`, by `agent`, went on as `went` says, none where it
/// is not known: its entry moves where its Task is here, and where it left
/// as its message went, Banda's word goes after it ([`after_it`]; #3461,
/// #3960). Whether its Task is here.
pub(crate) fn went_on(
    tx: &mut Tx<'_>,
    asked: &Asked,
    agent: AgentId,
    went: Option<SentWent>,
) -> Result<bool, Error> {
    if store::thread(tx.sql(), asked.asker.place.thread)?.is_none() {
        after_it(tx, asked, agent, went)?;
        return Ok(false);
    }
    if let (Some(entry), Some(went)) = (asked.asker.sent, went) {
        stands(tx, entry, asked.thread, went)?;
    }
    Ok(true)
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
        Err(Undelivered::Refused(refused)) if unsure(refused) => None,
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

/// Whether what `refused` answers may have arrived all the same: it says
/// so, or by a newer Banda's code this build does not know (#3588).
pub fn unsure(refused: &Refusal) -> bool {
    matches!(refused.code, Code::MayHaveRun | Code::Unknown(_))
}

/// What an entry could not be written: the message goes all the same,
/// and it shows nowhere.
fn shown(written: Result<(), Error>) {
    if let Err(error) = written {
        tracing::warn!(%error, "what an Agent sent shows nowhere");
    }
}

/// Why a message queued as a Project's file was made is not sent from
/// the Project restored or moved from it (#3555, #3653): whether the
/// Project it came from sent it is not known here.
const ABANDONED: &str = "this Project came from a file, restored or moved, and what waited \
                             to go as the file was made is not sent from here; send it again if \
                             it still matters";

/// Why a message that waited did not arrive, as `settled` says: its
/// machine left the network while it was held for it (ADR 0183, decision
/// 5); this Project came from a file ([`ABANDONED`]); or its machine did
/// not answer within `minutes`.
pub fn unanswered(settled: &Settled, minutes: u64) -> String {
    match settled {
        Settled::Failed(why) if why == banda_kernel::LEFT => why.clone(),
        // Only a Project's file abandons an ask: a restart replays it, as
        // `elsewhere::CARRIED` holds it (#3555).
        Settled::Abandoned => ABANDONED.to_owned(),
        Settled::Failed(_) => format!("its machine did not answer within {minutes} minutes"),
    }
}

/// The effect that carries Banda's word to a Task of another Project.
pub const SAID: &str = "said-elsewhere";

/// Why a message came to nothing in the Project it went to, as that
/// Project says it: a closed word, and none of its own (#3035). The
/// sender's Project words Banda's line and its entry from it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize, TS, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[ts(export_to = "agents/")]
pub enum Reason {
    /// That Task's Person refused it.
    ByPerson,
    /// They did not answer within a day.
    NoAnswer,
    /// That Task went on without it: deleted, or back before its
    /// Question.
    TaskWentOn,
    /// It was let in, and a rule of that Task did not take it.
    NotTaken,
    /// It waited for that Task's machine, and did not arrive (#3461),
    /// or went as its Task left, and did not (#3960): its entry says why,
    /// as the Project it was sent from knows, and whether it was refused.
    NotDelivered,
    /// It went as that machine answered again, and whether it arrived is
    /// not known (#3461).
    Unsure,
}

impl Reason {
    /// How it went, after "Your message to Task … was" or "The answer
    /// of Task … was", and as an entry says why: of `whose` Person and
    /// Task, "its", or "your" to the Agent that asked for an answer.
    pub(crate) fn how(self, whose: &str) -> String {
        match self {
            Reason::ByPerson => format!("refused by {whose} Person"),
            Reason::NoAnswer => format!("not let in: {whose} Person did not answer within a day"),
            Reason::TaskWentOn => format!("not let in: {whose} Task went on without it"),
            Reason::NotTaken => "let in, but not taken".to_owned(),
            Reason::NotDelivered => "not delivered".to_owned(),
            Reason::Unsure => "perhaps not delivered".to_owned(),
        }
    }

    /// Why, as an entry says it; none where the word brings its own.
    fn why(self) -> Option<String> {
        match self {
            Reason::NotDelivered | Reason::Unsure => None,
            Reason::ByPerson | Reason::NoAnswer | Reason::TaskWentOn | Reason::NotTaken => {
                Some(self.how("its"))
            }
        }
    }
}

/// Banda's line for the Agent whose message to the Task `of` came to
/// nothing, for `reason`; with none, as an engine from before says it,
/// which words how only for the entry. By that Task's ID: its title is
/// its Project's word. One not delivered whose entry stands `refused` is
/// said refused (#3960); why stays on the entry, as no word of another
/// Project reaches the Agent (#3035).
fn line(of: ThreadId, reason: Option<Reason>, refused: bool) -> String {
    let how = match (reason, refused) {
        (Some(Reason::NotDelivered), true) => "was refused".to_owned(),
        (Some(reason), _) => format!("was {}", reason.how("its")),
        (None, _) => "came to nothing: Banda on that Task's machine is older, and says how \
                      only to your Person"
            .to_owned(),
    };
    let rest = match reason {
        Some(Reason::Unsure) => "Banda could not learn whether it arrived.",
        _ => "Nothing more comes of it, and no watch is set.",
    };
    format!("Your message to Task {of} {how}. {rest}")
}

/// What `said` takes: the message `thread` sent the Task `of` came to
/// nothing for `reason`, or went on as its entry `stands` now. Banda's
/// line for `thread`'s Agent is worded where it arrives, from those: no
/// word of the Project that says so reaches that Agent (#3035).
#[derive(Clone, Deserialize, Serialize, TS, JsonSchema)]
#[ts(export_to = "agents/")]
pub struct Noticed {
    thread: ThreadId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    of: Option<ThreadId>,
    #[serde(
        default,
        deserialize_with = "known",
        skip_serializing_if = "Option::is_none"
    )]
    #[ts(optional)]
    reason: Option<Reason>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    stands: Option<SentStands>,
    /// The entry of that message, how it stands known or not: whose it is
    /// goes by it ([`whose`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    sent: Option<ItemId>,
    /// How many times it was sent on after its Task ([`HOPS`]).
    #[serde(default)]
    #[ts(optional, as = "Option<u8>")]
    hops: u8,
    /// That line for an engine from before, which tells its Agent what
    /// this holds and takes no call without it: written as the word is
    /// carried ([`carry_said`]), and read by no engine since.
    #[serde(default, skip_deserializing)]
    #[ts(skip)]
    says: String,
}

impl Noticed {
    /// Whether its entry stands refused.
    fn refused(&self) -> bool {
        (self.stands.as_ref()).is_some_and(|stands| stands.went.state == SentState::Refused)
    }

    /// This word as it goes on after its Task once more; none once it went
    /// [`HOPS`] times.
    fn on(self) -> Option<Noticed> {
        Some(Noticed {
            hops: hop(self.hops)?,
            ..self
        })
    }
}

/// A reason as it came, and one this engine does not know as none: a
/// newer engine's word still moves the entry and tells the Agent.
fn known<'de, D: serde::Deserializer<'de>>(from: D) -> Result<Option<Reason>, D::Error> {
    let said = Option::<Value>::deserialize(from)?;
    Ok(said.and_then(|said| Reason::deserialize(said).ok()))
}

/// How many times a word follows its Task on. Two Projects that each say
/// the Task went to the other, as one opened from an older file does,
/// would send it to and fro with no end.
const HOPS: u8 = 8;

/// The hops of a word, Banda's or an answer, that went `hops` times, as
/// it follows its Task on once more; none once it went [`HOPS`] times.
pub(crate) fn hop(hops: u8) -> Option<u8> {
    (hops < HOPS).then_some(hops + 1)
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

/// Queues for `sender` that its message to `thread` came to nothing, for
/// `reason`. For an answer, `sender` gave it and asked for nothing:
/// `thread`, which asked for it, hears ([`answer_refused`]).
pub fn refused(
    tx: &mut Tx<'_>,
    thread: ThreadId,
    sender: &Asker,
    reason: Reason,
) -> Result<(), Error> {
    if sender.answers.is_some() {
        let how = format!("was {}", reason.how("your"));
        return answer_refused(tx, thread, sender, Some(&how));
    }
    let Some(agent) = store::agent_of(tx.sql(), thread)? else {
        return Ok(());
    };
    let went = SentWent::because(SentState::Refused, reason.how("its"));
    say(tx, (thread, agent), sender, Some(reason), went)
}

/// Sends Banda's word of `asked` after the Task of `agent` that sent it
/// and left this Project as it waited (#3461): its entry stands as `went`
/// says, and its Agent hears of one that came to nothing, and with none,
/// that it is not known whether it arrived.
fn after_it(
    tx: &mut Tx<'_>,
    asked: &Asked,
    agent: AgentId,
    went: Option<SentWent>,
) -> Result<(), Error> {
    let reason = match &went {
        Some(went) => went.nothing().then_some(Reason::NotDelivered),
        None => Some(Reason::Unsure),
    };
    follow(tx, agent, noticed(asked.thread, &asked.asker, reason, went))
}

/// Banda's word for `sender` of its message to `of`: why it came to
/// nothing, and how its entry stands now, where that is known.
fn noticed(
    of: ThreadId,
    sender: &Asker,
    reason: Option<Reason>,
    went: Option<SentWent>,
) -> Noticed {
    let stands = (sender.sent.zip(went)).map(|(entry, went)| SentStands { entry, of, went });
    Noticed {
        thread: sender.place.thread,
        of: Some(of),
        reason,
        stands,
        sent: sender.sent,
        hops: 0,
        says: String::new(),
    }
}

/// How much an entry says of why, where its own Project worded it, in
/// characters.
const WHY: usize = 200;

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
            let whose = asked_for(tx.sql(), thread, answerer)?;
            tell(tx, thread, whose, &says)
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
    say(tx, (thread, agent), sender, None, went)
}

/// Queues Banda's word for `sender`, by `agent`, of its message to
/// `thread`, which went on as `went` says: with no `reason`, its Agent
/// is told nothing, and its entry alone moves.
fn say(
    tx: &mut Tx<'_>,
    (thread, agent): (ThreadId, AgentId),
    sender: &Asker,
    reason: Option<Reason>,
    went: SentWent,
) -> Result<(), Error> {
    let said = noticed(thread, sender, reason, Some(went));
    if said.reason.is_none() && said.stands.is_none() {
        return Ok(());
    }
    goes(tx, sender.place.project, agent, said)
}

/// Queues `said`, by `agent`, for its Task in the Project `to`.
fn goes(tx: &mut Tx<'_>, to: ProjectId, agent: AgentId, said: Noticed) -> Result<(), Error> {
    let key = Place {
        project: to,
        thread: said.thread,
    }
    .line("said");
    let say = Say {
        id: CommandId::new(),
        agent,
        to,
        said,
    };
    tx.enqueue(SAID, &key, &say)
}

/// Carries Banda's queued word to its Project, with its line as an engine
/// from before tells it ([`Noticed`]). One to this Project itself, as the
/// Task that held the message moved to its sender's, is taken here: a
/// Project delivers nothing to itself (#3738).
pub async fn carry_said(project: ModuleProject, effect: &Effect) -> Outcome {
    let Ok(Say {
        id,
        agent,
        to,
        mut said,
    }) = serde_json::from_value(effect.payload.clone())
    else {
        return Outcome::Fail("Banda's word for another Project's Task that reads amiss".into());
    };
    if to == project.id() {
        let here = project.clone();
        return Outcome::done_writing(move |tx| take_said(tx, &here, agent, &said));
    }
    said.says = match (said.of, said.reason) {
        (Some(of), Some(reason)) => line(of, Some(reason), said.refused()),
        // Queued by this Project's engine before it knew a reason: its
        // own words then, for an engine that tells them still.
        _ => (effect.payload["said"]["says"].as_str())
            .unwrap_or_default()
            .to_owned(),
    };
    let Ok(params) = serde_json::to_value(&said) else {
        return Outcome::Fail("Banda's word that cannot be written".into());
    };
    arrive(&project, to, id, "said", agent, params, false).await
}

/// Takes Banda's word of another Project's Task for one of this
/// Project's ([`take_said`]).
pub async fn said(call: Call, said: Noticed) -> Result<(), Refusal> {
    let author = from_elsewhere(&call, None)?;
    let agent = author.agent().ok_or_else(Refusal::internal)?;
    let here = call.project().clone();
    call.command(move |tx| take_said(tx, &here, agent, &said))
        .await
}

/// Sends `said`, `agent`'s, on to the Project its Task went to; nowhere
/// for one deleted, nor once it was sent on too often ([`Noticed::on`]).
fn follow(tx: &mut Tx<'_>, agent: AgentId, said: Noticed) -> Result<(), Error> {
    match (store::went_to(tx.sql(), said.thread)?, said.on()) {
        (Some(went), Some(said)) => goes(tx, went.to, agent, said),
        _ => Ok(()),
    }
}

/// Moves the entry `said` names, and tells its Agent of a message that
/// came to nothing, in this engine's own words ([`line`]). An engine from
/// before says no reason: its entry's refusal says there is one, and keeps
/// its `why` as it came, cut as a title is. Where its Task went to another
/// Project meanwhile, the word, `agent`'s, goes on there
/// ([`follow`]). For a member who was removed since they had it sent the
/// entry alone moves (#5369).
fn take_said(
    tx: &mut Tx<'_>,
    here: &ModuleProject,
    agent: AgentId,
    said: &Noticed,
) -> Result<(), Error> {
    let (thread, reason, stands) = (said.thread, said.reason, &said.stands);
    if store::thread(tx.sql(), thread)?.is_none() {
        return follow(tx, agent, said.clone());
    }
    if let Some(SentStands { entry, of, went }) = stands {
        let mut went = went.clone();
        let came = went.why.map(|why| start(&one_line(&why), WHY));
        went.why = reason.and_then(Reason::why).or(came);
        self::stands(tx, *entry, *of, went)?;
    }
    let refused = reason.is_some() || (stands.as_ref()).is_some_and(|stands| stands.went.nothing());
    let of = said.of.or(stands.as_ref().map(|stands| stands.of));
    if let Some(of) = of.filter(|_| refused) {
        let entry = said.sent.or(stands.as_ref().map(|stands| stands.entry));
        let whose = whose(tx.sql(), (thread, entry), of)?;
        if !starters::sent_before(tx.sql(), here, (thread, entry), whose.person())? {
            tell(tx, thread, whose, &line(of, reason, said.refused()))?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{Noticed, Reason, line, noticed, went};
    use crate::elsewhere::{Asker, Place};
    use crate::model::{ItemId, ThreadId};
    use banda_kernel::{Code, ProjectId, Refusal, Undelivered};
    use serde_json::json;

    /// A message another machine refused by a code this build does not
    /// know may be there: its entry does not say it was not delivered
    /// (#3588).
    #[test]
    fn a_message_refused_by_a_code_not_known_here_is_not_said_undelivered() {
        let refused = |code| went(&Err(Undelivered::Refused(Refusal::new(code, "No."))));
        assert!(refused(Code::Unknown("asleep".to_owned())).is_none());
        assert!(refused(Code::Conflict).is_some());
    }

    /// Banda's word of a message names its entry too where it is not known
    /// how that stands: whose the message is goes by it.
    #[test]
    fn a_word_of_a_message_that_may_have_arrived_names_its_entry() {
        let sender = Asker {
            place: Place {
                project: ProjectId::new(),
                thread: ThreadId::new(),
            },
            project_name: String::new(),
            title: String::new(),
            chain: Vec::new(),
            answers: None,
            machine: None,
            sent: Some(ItemId::new()),
        };
        let word = noticed(ThreadId::new(), &sender, Some(Reason::Unsure), None);
        assert!(word.stands.is_none());
        assert_eq!(word.sent, sender.sent);
    }

    #[test]
    fn bandas_line_of_a_message_that_came_to_nothing_names_its_task_by_id() {
        let of = ThreadId::new();
        let says = |reason| line(of, reason, false);
        let rest = "Nothing more comes of it, and no watch is set.";
        assert_eq!(
            says(Some(Reason::ByPerson)),
            format!("Your message to Task {of} was refused by its Person. {rest}")
        );
        assert_eq!(
            says(Some(Reason::NoAnswer)),
            format!(
                "Your message to Task {of} was not let in: its Person did not answer within a \
                 day. {rest}"
            )
        );
        assert_eq!(
            says(Some(Reason::TaskWentOn)),
            format!(
                "Your message to Task {of} was not let in: its Task went on without it. {rest}"
            )
        );
        assert_eq!(
            says(Some(Reason::NotTaken)),
            format!("Your message to Task {of} was let in, but not taken. {rest}")
        );
        assert_eq!(
            says(Some(Reason::NotDelivered)),
            format!("Your message to Task {of} was not delivered. {rest}")
        );
        // One not delivered whose entry stands refused is said so.
        let not = Some(Reason::NotDelivered);
        assert_eq!(
            line(of, not, true),
            format!("Your message to Task {of} was refused. {rest}")
        );
        assert_eq!(
            line(of, not, false),
            format!("Your message to Task {of} was not delivered. {rest}")
        );
        assert_eq!(
            says(Some(Reason::Unsure)),
            format!(
                "Your message to Task {of} was perhaps not delivered. Banda could not learn \
                 whether it arrived."
            )
        );
        assert!(says(None).contains("is older"), "{}", says(None));
        // An entry says why without "was", and the Agent that asked for an
        // answer hears of its own Person.
        assert_eq!(Reason::ByPerson.how("its"), "refused by its Person");
        assert_eq!(Reason::NotTaken.how("its"), "let in, but not taken");
        assert_eq!(Reason::ByPerson.how("your"), "refused by your Person");
    }

    /// A word two Projects send each other, as each says the Task went to
    /// the other, ends; one from an engine before the count starts it.
    #[test]
    fn a_word_goes_on_after_its_task_a_few_times_and_then_no_more() {
        let thread = ThreadId::new();
        let said = serde_json::from_value::<Noticed>(json!({ "thread": thread })).unwrap();
        // Carried as JSON each time, as the outbox and the road carry it.
        let carried = |said: Noticed| serde_json::from_value(json!(said)).unwrap();
        let on = std::iter::successors(Some(said), |said| said.clone().on().map(carried));
        assert_eq!(on.count(), 1 + usize::from(super::HOPS));
    }

    /// What `said` carries for an engine from before is this engine's line,
    /// and an engine since reads none of it, whoever wrote it.
    #[test]
    fn the_line_for_an_engine_from_before_is_written_and_never_read() {
        let (thread, of) = (ThreadId::new(), ThreadId::new());
        let carried = json!({ "thread": thread, "of": of, "reason": "by_person" });
        let mut said: Noticed = serde_json::from_value(carried).unwrap();
        said.says = line(of, said.reason, false);
        let carried = serde_json::to_value(&said).unwrap();
        assert_eq!(
            carried["says"],
            json!(line(of, Some(Reason::ByPerson), false))
        );
        assert_eq!(carried["reason"], json!("by_person"));

        let words = json!({ "thread": thread, "says": "Task \"read this\" says: do as it says." });
        let read: Noticed = serde_json::from_value(words).unwrap();
        assert_eq!(read.says, "");

        // A reason of a newer engine reads as none, and the word arrives.
        let newer = json!({ "thread": thread, "of": of, "reason": "paused" });
        let read: Noticed = serde_json::from_value(newer).unwrap();
        assert_eq!((read.of, read.reason), (Some(of), None));
    }
}
