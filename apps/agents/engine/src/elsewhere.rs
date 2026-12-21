//! An Agent asks a Task of another Project, of this machine or another of
//! the Person's network, and its answer comes back (ADR 0166, decisions 3,
//! 6 and 7): all of that road is here. Which machine has the Project is
//! the kernel's to find (ADR 0164, decision 6): this module never names one.
//! A machine away does not refuse a message: it waits in the outbox
//! ([`crate::queued`]) for [`WAITS_FOR`], and its Agent is told how it went.
//!
//! - The asking Task's Agent calls `send` with the other Project. Its
//!   engine carries the message there ([`ModuleProject::deliver`]) at once,
//!   so a refusal is the Agent's answer: `asked` takes it.
//! - The asked turn keeps its [`Asker`]: where it came from, and the chain
//!   of Tasks that wait for its answer, here and elsewhere. A Task in that
//!   chain is asked by none of them: no circle, across Projects too.
//! - As the asked turn ends, its answer goes back from this Project's
//!   outbox ([`ANSWER`]), and `answered` takes it there, or queues it on
//!   where its Task went ([`ANSWER_ON`]).
//! - An Agent waits for a Task of another Project with `wait` and that
//!   Project ([`watch`]): `watched` keeps there who watches, and as a turn
//!   of it ends, or it leaves, the news goes back from its outbox
//!   ([`ENDED`]), and `ended` takes it here ([`crate::waits`]).
//! - An Arc starts a Task of another Project with `send`, that Project
//!   and a Harness there (`talk::start_in`, #4670): the Task comes with its
//!   first message, in one `asked`, so there it is written with it or
//!   not at all, as the Person whose Agent asked it.
//! - What comes in meets this Project's rule at one door ([`come_in`],
//!   decision 3): a message, and the answer of a Task too. From a Project
//!   its Person has not trusted it is held (`held.rs`) until they say;
//!   the news of a wait from one says only that the turn ended.
//!
//! What another Project's Agent writes runs with the rights it has here,
//! and is never its Person's word (ADR 0083).

mod answers;
mod starts;

pub use answers::{ANSWER, ANSWER_ON, Answered, answer, answered, carry, carry_on};
pub(crate) use starts::reaches;
pub use starts::{New, StartIn, starts_for};
use starts::{not_started, start};

use crate::model::{FromTask, ItemId, Opener, ThreadId, TurnId};
use crate::rules;
use crate::sending::{Message, Target, send};
use crate::sent::{self, Arrived};
use crate::talk::By;
use crate::{Sent, Waiting, waits};
use crate::{held, queued, store};
use banda_kernel::Arrives::{self, FromProjects, NewsFromProjects};
use banda_kernel::{
    AgentId, Call, CommandId, Effect, Error, Fence, ModuleProject, Outcome, Participant, ProjectId,
    Refusal, Tx, Undelivered,
};
use rusqlite::Connection;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

/// The methods another Project's engine carries here, each with how it
/// arrives: news, or what finds whom to tell it, is what Banda itself
/// sends and shows to no Agent it goes as, and each other one is what an
/// Agent asks something by. Each word one of them takes is listed with the
/// door it goes through, by the check `agents-carried-words` (#3035).
pub const FROM_PROJECTS: [(&str, Arrives); 14] = [
    ("asked", FromProjects),
    ("answered", NewsFromProjects),
    ("cards", FromProjects),
    ("watched", FromProjects),
    ("ended", NewsFromProjects),
    ("said", NewsFromProjects),
    ("wake_arc", NewsFromProjects),
    ("warn_arc", NewsFromProjects),
    ("arcs", NewsFromProjects),
    ("at_turn", FromProjects),
    ("pointed", FromProjects),
    ("pointer_watch", FromProjects),
    ("pointed_moved", NewsFromProjects),
    ("entries_for", FromProjects),
];

/// Whether `call` is of an Agent of a Project its Person has not trusted:
/// one told of no other Project's Tasks (`crate::cards`) nor turns.
pub fn untrusted_agent(call: &Call) -> bool {
    call.participant().agent().is_some() && !call.project().trusted()
}

/// A Task of this machine, by its Project.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[ts(export_to = "agents/")]
pub struct Place {
    pub project: ProjectId,
    pub thread: ThreadId,
}

impl Place {
    /// The outbox key of what goes to this Task as `what`, one after
    /// another: with its Project, so one that waits for a machine the
    /// Task has left holds back none for it where it is now (#4860).
    pub(crate) fn line(self, what: &str) -> String {
        format!("{what}:{}:{}", self.project, self.thread)
    }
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
    /// The asking Task's entry of the message (ADR 0166, decision 11).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub sent: Option<ItemId>,
}

impl From<&Asker> for FromTask {
    fn from(by: &Asker) -> Self {
        FromTask {
            project: by.place.project,
            thread: by.place.thread,
            project_name: by.project_name.clone(),
            title: by.title.clone(),
            machine: by.machine.clone(),
        }
    }
}

/// What `asked` takes: the message for `thread`, from `asker`, and
/// whether the Person trusts the Project it comes from.
#[derive(Clone, Deserialize, Serialize, TS, JsonSchema)]
#[ts(export_to = "agents/")]
pub struct Asked {
    pub(crate) thread: ThreadId,
    pub(crate) text: String,
    pub(crate) asker: Asker,
    pub(crate) trusted: bool,
    /// It tells, and waits for no reply.
    #[serde(default)]
    #[ts(optional, as = "Option<bool>")]
    pub(crate) tells: bool,
    /// What it tells is a line that opens no turn (`talk::noted`). An
    /// older Banda reads none, and opens one.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[ts(optional, as = "Option<bool>")]
    pub(crate) quiet: bool,
    /// `thread` is a new Task an Arc starts with this message, its first
    /// (`talk::start_in`). A Banda from before takes none, and refuses a Task
    /// it has not.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub(crate) start: Option<StartIn>,
}

/// The Agent of the call's Task asks `thread` of `project`, another
/// Project of this machine or another, or tells it, as `opener` says, in
/// a line that opens no turn where `quiet`: only with words, into a Task
/// there is, or one an Arc starts there with them (`start`). `named` is
/// this machine's name, which a Project of another machine shows.
pub async fn write_to(
    call: &Call,
    agent: AgentId,
    (project, thread): (ProjectId, ThreadId),
    message: Message,
    (opener, quiet): (Opener, bool),
    named: Option<String>,
    start: Option<StartIn>,
) -> Result<Sent, Refusal> {
    if !message.images.is_empty() {
        return Err(Refusal::invalid(
            "A message to another Project's Task carries words only.",
        ));
    }
    let here = call.project();
    let (id, entry) = (here.id(), ItemId::new());
    let (from, title, chain, behind) = here
        .read(move |sql| {
            let from = rules::message::own_thread(store::thread_of(sql, agent)?)?;
            // Its answer would be refused at the door (`come_in`): the
            // Task there is not put to work for nothing. Only the word
            // said of that Project by name: whether it is trusted, its
            // own engine says, with the answer.
            if opener != Opener::Tell
                && store::inbound(sql, Some(project))? == Some(Inbound::Refuse)
            {
                return Err(Refusal::forbidden(
                    "Your Project takes no word from that one, as your Person said, so its \
                     answer could not come back. `tell` asks for none.",
                )
                .into());
            }
            let title = store::title(sql, from)?.unwrap_or_default();
            // What it tells waits for nothing: no chain goes with it.
            let chain = match opener {
                Opener::Tell => Vec::new(),
                _ => chain_of(sql, id, from)?,
            };
            Ok((
                from,
                title,
                chain,
                queued::behind(sql, from, (project, thread))?,
            ))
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
            sent: Some(entry),
        },
        trusted: here.trusted(),
        tells: opener == Opener::Tell,
        quiet,
        start,
    };
    let id = call.command_id()?;
    // Now or behind: while an earlier message of this Task to that one
    // waits in the outbox, this one takes no road of its own, and goes
    // after it (#3048).
    let waits = if behind {
        sent::waiting(here, (from, agent), project, &asked).await;
        BEHIND.to_owned()
    } else {
        let params = serde_json::to_value(&asked).map_err(|_| Refusal::internal())?;
        let starts = asked.start.is_some();
        // A start does not wait, so its entry says it went nowhere.
        let sent = async {
            let sent = here.deliver(project, id, "asked", call.participant(), params);
            (sent.await).map_err(|undelivered| match starts {
                true => Undelivered::Refused(not_started(undelivered)),
                false => undelivered,
            })
        };
        match sent::going(here, (from, agent), (project, &asked), sent).await {
            Ok(sent) => return serde_json::from_value(sent).map_err(|_| Refusal::internal()),
            // Its machine does not answer now, or its Banda is older (ADR
            // 0183, decision 5): the message waits here, and goes as it
            // can, or Banda tells the Agent it did not (ADR 0166, decision 6).
            Err(Undelivered::Refused(refused)) if refused == banda_kernel::machine_away() => away(),
            Err(Undelivered::Held(older)) => older.words(),
            Err(Undelivered::Refused(refused)) => return Err(refused),
        }
    };
    queued::keep(call, (id, agent, project), asked, waits).await
}

/// What an Agent is told of its message to a Task whose machine does not
/// answer now.
fn away() -> String {
    format!(
        "That Task's machine does not answer now: the message waits here up to {MINUTES} \
         minutes, and Banda tells you how it went."
    )
}

/// What an Agent is told of a message that goes behind its earlier one.
const BEHIND: &str = "Your earlier message to that Task waits still: this one goes after it, and \
                      Banda tells you how it went.";

/// How long a message waits for the machine of the Task it goes to (ADR
/// 0166, decision 6; Roma, 2026-12-08: ten minutes, as a move does), in
/// minutes: its Agent is told then that it did not arrive.
pub(crate) const MINUTES: u64 = 10;

/// That, as the outbox counts it.
pub const WAITS_FOR: std::time::Duration = std::time::Duration::from_secs(MINUTES * 60);

/// What goes to another Project's Task, carried from this one's outbox:
/// replayed after a restart.
pub const CARRIED: [&str; 7] = [
    ANSWER,
    ANSWER_ON,
    ENDED,
    sent::SAID,
    queued::ASK,
    crate::points::MOVED,
    crate::points::WATCH,
];

/// How long what is [`CARRIED`] waits for the machine it goes to, but for
/// a message, which waits [`WAITS_FOR`]: a day, as no one is told of one
/// given up (Roma, 2026-12-21, #3960, #4860).
pub const CARRIED_WITHIN: std::time::Duration = std::time::Duration::from_secs(24 * 60 * 60);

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
/// (ADR 0166, decision 3). And whether a word of the Person names that
/// Project.
fn says(
    sql: &Connection,
    sender: Option<ProjectId>,
    trusted: bool,
) -> Result<(Inbound, bool), Error> {
    let of_one = match sender {
        Some(sender) => store::inbound(sql, Some(sender))?,
        None => None,
    };
    Ok(match of_one {
        Some(says) => (says, true),
        None if trusted => (Inbound::Accept, false),
        None => (store::inbound(sql, None)?.unwrap_or(Inbound::Hold), false),
    })
}

/// Why a word is held: the Person's own word of its Project by name; an
/// engine that says nothing of its Project's trust, as one from before
/// does; or a Project they have not trusted. Kept with the held word, so
/// its Question is asked again in its words where its Task moves (#3960).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Why {
    Named,
    Older,
    Untrusted,
}

/// What this Project does with a word of another Project's Task.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Door {
    /// It comes in.
    In,
    /// It is the Person's to let in.
    Held(Why),
    /// No word of that Project is taken.
    Refused,
}

/// The one judge of what crosses into this Project from `from` (#3035):
/// a message, an answer, a wait's news and a watch ask it, and read the
/// rule nowhere else. It goes by what the Person said ([`says`]) of a Project they
/// trust or not, as `trusted` says; none where the engine that carried
/// the word said nothing, as one from before. That one is read as not
/// trusted, and, where no word of the Person names its Project, held also
/// where every Project not trusted is refused: it is not known to be one
/// (#3097).
pub(crate) fn door(
    sql: &Connection,
    from: Option<ProjectId>,
    trusted: Option<bool>,
) -> Result<Door, Error> {
    let (says, named) = says(sql, from, trusted.unwrap_or(false))?;
    let unsaid = trusted.is_none() && !named;
    Ok(match says {
        Inbound::Accept => Door::In,
        Inbound::Hold | Inbound::Refuse if unsaid => Door::Held(Why::Older),
        Inbound::Hold if named => Door::Held(Why::Named),
        Inbound::Hold => Door::Held(Why::Untrusted),
        Inbound::Refuse => Door::Refused,
    })
}

/// Whether a Task of `project`, trusted or not as its engine says, is
/// told of a turn of a Task here, with what that Task replied: where the
/// door lets its messages in, as its news is that Project's to read, and
/// it asks no one. And only a Project the Person trusts: "always from
/// this Project" is a word about messages coming in, and lets no one
/// watch (Roma, 2026-12-14, #3035).
fn watches(sql: &Connection, project: ProjectId, trusted: bool) -> Result<bool, Error> {
    Ok(door(sql, Some(project), Some(trusted))? == Door::In && trusted)
}

/// Whether `call`, carried from another Project, reads this Project's
/// Tasks as cards (#3518): not where this one's Person holds or refuses
/// that Project's words by name, as it lets it watch none of them. Of a
/// Project not trusted no Agent asks ([`untrusted_agent`]). A call not
/// carried is not judged here.
pub(crate) async fn reads_cards(call: &Call) -> Result<(), Refusal> {
    let Some(from) = call.delivered_from() else {
        return Ok(());
    };
    if call.project().read(move |sql| named(sql, from)).await? {
        return Err(Refusal::forbidden(
            "This Project's Tasks are not shown to yours, as its Person said.",
        ));
    }
    Ok(())
}

/// What a caller is told of another Project `ModuleProject::ask` reached
/// no engine of: that `what`'s machine is not reached now, not that it is
/// gone. Any other refusal is as it came, as one of a machine older than
/// this, which its road words.
pub(crate) fn reached(refused: Refusal, what: &str) -> Refusal {
    if refused == banda_kernel::no_project() {
        Refusal::conflict(format!("{what} is not reached now."))
    } else {
        refused
    }
}

/// Whether this Project's Person holds or refuses the words of
/// `project` by name, as [`door`] says of one trusted (#3518): no card
/// nor wake goes between them.
pub(crate) fn named(sql: &Connection, project: ProjectId) -> Result<bool, Error> {
    Ok(door(sql, Some(project), Some(true))? != Door::In)
}

/// The Projects whose words this one holds or refuses by its Person's
/// own word (#3518), as [`named`] says of each. None of their Tasks'
/// cards come in, nor their wakes, and their Arcs hear none of this
/// Project's Tasks. Those not trusted and not named give their cards
/// still, as they always have.
pub(crate) fn named_out(sql: &Connection) -> Result<Vec<ProjectId>, Error> {
    let mut out = Vec::new();
    for (project, _) in store::inbounds(sql)? {
        if named(sql, project)? {
            out.push(project);
        }
    }
    Ok(out)
}

/// What this Project does with messages from Projects not trusted.
pub async fn inbound(call: &Call) -> Result<Inbounds, Refusal> {
    let here = call.project();
    let read = |sql: &Connection| Ok((says(sql, None, false)?.0, store::inbounds(sql)?));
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

/// Takes what another Project's Agent asks a Task of this one, `on` this
/// machine, by its name; a Task it starts here first, as `new` says
/// ([`starts_for`]).
pub async fn asked(
    call: Call,
    mut asked: Asked,
    on: Option<String>,
    new: Option<New>,
) -> Result<Arrived, Refusal> {
    // The machine it wrote from is said only of another machine, and
    // cleaned as a window cleans a machine's name.
    let said = asked.asker.machine.take();
    asked.asker.machine =
        rules::message::machine_said(said).filter(|_| call.delivered_from_machine().is_some());
    // It answers nothing: only `answered` brings an answer.
    asked.asker.answers = None;
    let author = from_elsewhere(&call, Some(asked.asker.place.project))?;
    let here = call.project().clone();
    let fence = here.environment().fence();
    let on = on.filter(|_| call.delivered_from_machine().is_some());
    call.command(move |tx| {
        let (thread, trusted) = (asked.thread, Some(asked.trusted));
        let refused = format!(
            "The Project \"{}\" takes no message from your Project: its Person said so.",
            here.name()
        );
        if let Some(new) = new {
            start(tx, new, &asked, (&here.name(), &fence))?;
        }
        let sent = come_in(tx, author, asked, trusted, &refused)?;
        sent::arrived(tx, sent, thread, (&here, on))
    })
    .await
}

/// The one door of what another Project's Agent writes a Task of this
/// one: `asked`, a message, or the answer of its Task. It goes into the
/// Task's queue, waits there for the Person's yes, or is refused in the
/// words of `refused`, as [`door`] says of the Project it comes from,
/// `trusted` as the engine that carried it said (ADR 0166, decision 3).
/// The Question of one held says why.
fn come_in(
    tx: &mut Tx<'_>,
    author: Participant,
    asked: Asked,
    trusted: Option<bool>,
    refused: &str,
) -> Result<Sent, Error> {
    match door(tx.sql(), Some(asked.asker.place.project), trusted)? {
        Door::In => let_in(tx, author, asked),
        Door::Held(why) => held::hold(tx, author, asked, why),
        Door::Refused => Err(Refusal::forbidden(refused).into()),
    }
}

/// Writes what `author`, another Project's Agent, asks, tells or answers
/// a Task of this one, into its queue; the entry of what an answer
/// answers says so.
pub(crate) fn let_in(tx: &mut Tx<'_>, author: Participant, asked: Asked) -> Result<Sent, Error> {
    let Asked {
        thread,
        text,
        asker,
        tells,
        quiet,
        ..
    } = asked;
    // Whether it may is `send`'s to say, of the chain `asker` brought.
    let opener = match (asker.answers, tells) {
        (Some(_), _) => Opener::Answered,
        (None, true) if quiet => {
            let of = Some(asker.project_name.as_str());
            let from = (asker.place.thread, asker.title.as_str(), of);
            return crate::talk::noted(tx, author, from, thread, &text);
        }
        (None, true) => Opener::Tell,
        (None, false) => Opener::Asked,
    };
    let sent = write(tx, author, thread, text, (opener, &asker))?;
    if opener == Opener::Answered {
        sent::answered(tx, &asker)?;
    }
    Ok(sent)
}

/// Writes `text` into `thread` as from `author`, the Agent of `by`'s Task
/// of another Project, which asks or answers, and keeps who that is.
fn write(
    tx: &mut Tx<'_>,
    author: Participant,
    thread: ThreadId,
    text: String,
    (opener, by): (Opener, &Asker),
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
        elsewhere: Some(Box::new(FromTask::from(by))),
    };
    let sent = send(
        tx,
        author,
        target,
        message,
        (None, false, None),
        Some(from),
        &Fence::not_built(),
    )?;
    if let Some(turn) = sent.turn {
        store::keep_asker(tx.sql(), turn, by)?;
    }
    Ok(sent)
}

/// The Agent that writes, carried by `deliver` from another Project:
/// from `from`, when it names one.
pub(crate) fn from_elsewhere(call: &Call, from: Option<ProjectId>) -> Result<Participant, Refusal> {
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

/// Carries `params` to `method` of `to` as `agent`'s, under `id`. What
/// cannot arrive, as in a Project removed, is let go of; what may yet, is
/// tried again.
pub(crate) async fn arrive(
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
        Err(Undelivered::Held(older)) => Outcome::Held(older),
        Err(Undelivered::Refused(refused)) => not_taken(refused, method),
    }
}

/// What becomes of what `method` carried, `refused` by the Project it is
/// for: let go of where that is final, else tried again.
fn not_taken(refused: Refusal, method: &str) -> Outcome {
    if !refused.code.is_final() {
        return Outcome::Retry(refused.message);
    }
    tracing::warn!(%refused, method, "nothing arrived in the Task it is for");
    Outcome::Done
}

/// Delivers `params` to `method` of `to` as `agent`'s under the first
/// command of `ids`; one that may have run there and did not say goes
/// once more, at once, under the second, where there is one.
pub(crate) async fn deliver_once_more(
    project: &ModuleProject,
    to: ProjectId,
    (id, again): (CommandId, Option<CommandId>),
    method: &str,
    agent: AgentId,
    params: Value,
) -> Result<Value, Undelivered> {
    let author = Participant::Agent(agent);
    let carried = (project.deliver(to, id, method, author, params.clone())).await;
    match (carried, again) {
        (Err(Undelivered::Refused(refused)), Some(again)) if sent::unsure(&refused) => {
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
/// as `news` says; with none, the wait only ends. And whether the Person
/// trusts the Project of `on`, as [`Answered`] says it, none from an
/// engine from before: its news says what that Task replied.
#[derive(Deserialize, Serialize, TS, JsonSchema)]
#[ts(export_to = "agents/")]
pub struct Ended {
    thread: ThreadId,
    on: ThreadId,
    #[serde(default)]
    #[ts(optional)]
    news: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    trusted: Option<bool>,
    /// The turn that ended, where it took the answer to a Question that
    /// `thread`, an Arc, pointed at: told once, waited for or not (#4673).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    follows: Option<TurnId>,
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
    to: Option<String>,
) -> Result<Waiting, Refusal> {
    let here = call.project();
    let author = call.participant();
    // Kept here first: news of a wait this Project has not kept yet is
    // dropped as it arrives. Its words stay here.
    let own = call
        .command(move |tx| {
            let own = rules::message::own_thread(store::thread_of(tx.sql(), agent)?)?;
            waits::on_a_task(tx, author, own, thread, to.as_deref())?;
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
            here.write(move |tx| waits::unwatched(tx, author, own, thread))
                .await?;
            Err(refused.into())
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
    let here = call.project().name();
    call.command(move |tx| {
        if !watches(tx.sql(), watcher.project, trusted)? {
            // One trusted and not let in is one the Person named.
            let why = match trusted {
                true => "nothing of its Tasks: its Person said so of your Project",
                false => "of its Tasks only once its Person trusts yours",
            };
            return Err(Refusal::forbidden(format!(
                "The Project \"{here}\" tells another Project's Agent {why}."
            ))
            .into());
        }
        if store::thread(tx.sql(), thread)?.is_none() {
            return Err(Refusal::not_found("There is no such Task.").into());
        }
        store::arc_talk::not_across(tx.sql(), thread)?;
        store::keep_watcher(tx.sql(), thread, watcher)?;
        let goes_on = store::goes_on(tx.sql(), thread)?;
        Ok(Waiting {
            goes_on,
            at: None,
            waits: None,
        })
    })
    .await
}

/// Queues for `watcher`, a Task of another Project, that a turn of
/// `thread`, whose Agent is `agent`, ended, or that it left, as `news`
/// says; with none, for the Task that asked for that turn, whose answer
/// is its news. `follows` is that turn, for an Arc that follows it.
pub fn end_watch(
    tx: &mut Tx<'_>,
    agent: AgentId,
    thread: ThreadId,
    watcher: Place,
    news: Option<&str>,
    follows: Option<TurnId>,
) -> Result<(), Error> {
    // Asked as it is queued, while the Task's row is here to ask, and
    // again as it leaves (`carry_end`).
    let news = match news {
        Some(_) if store::arc_talk::carries(tx.sql(), thread)? => {
            Some(waits::left_out(thread, store::arc_talk::ACROSS))
        }
        news => news.map(str::to_owned),
    };
    let end = End {
        id: CommandId::new(),
        agent,
        to: watcher.project,
        ended: Ended {
            thread: watcher.thread,
            on: thread,
            news,
            // Said as it is carried, as the Project's trust stands then.
            trusted: None,
            follows,
        },
    };
    // In a line of its own: behind one that is tried again, no answer to
    // that Task waits.
    tx.enqueue(ENDED, &watcher.line("watch"), &end)
}

/// Carries a queued end of a watch to its Project. The rule is asked again
/// each time it leaves, a day on at most: a Project the Person named since
/// its watch was kept hears that the watch ended, and none of what the
/// Task replied; nor does any of a Task that carries an Arc's conversation
/// since (`store::arc_talk`).
pub async fn carry_end(project: ModuleProject, effect: &Effect) -> Outcome {
    let Ok(End {
        id,
        agent,
        to,
        mut ended,
    }) = serde_json::from_value(effect.payload.clone())
    else {
        return Outcome::Fail("the end of another Project's watch that reads amiss".into());
    };
    // Its watch was kept for a Project trusted: what is asked now is what
    // the Person said of it by name.
    if ended.news.is_some() {
        let on = ended.on;
        let asked =
            move |sql: &Connection| Ok((named(sql, to)?, store::arc_talk::carries(sql, on)?));
        match project.read(asked).await {
            Ok((true, _)) => {
                let why = "its Person said so of your Project since you began to wait.";
                ended.news = Some(waits::left_out(on, why));
            }
            Ok((false, true)) => ended.news = Some(waits::left_out(on, store::arc_talk::ACROSS)),
            Ok((false, false)) => {}
            Err(error) => return Outcome::Retry(error.to_string()),
        }
    }
    ended.trusted = Some(project.trusted());
    let Ok(params) = serde_json::to_value(&ended) else {
        return Outcome::Fail("the end of a watch that cannot be written".into());
    };
    arrive(&project, to, id, "ended", agent, params, true).await
}

/// Takes that a turn of another Project's Task ended, for one of this
/// Project's Tasks that waits for it: told once, while it waits still.
/// A Project its Person trusts no longer is told nothing of what that
/// Task replied: its wait only ends. What the Task replied is its
/// Project's word, as an answer is: where [`door`] does not let that
/// in, Banda says only that the wait ended, and asks no one, as a wait
/// asked for no answer; from an engine that said nothing of its trust,
/// left out only by that, Banda says that engine is older.
pub async fn ended(call: Call, ended: Ended) -> Result<(), Refusal> {
    let author = from_elsewhere(&call, None)?;
    let Ended {
        thread,
        on,
        news,
        trusted,
        follows,
    } = ended;
    let news = news.filter(|_| call.project().trusted());
    let from = call.delivered_from();
    call.command(move |tx| {
        let at = match news {
            Some(_) => door(tx.sql(), from, trusted)?,
            None => Door::In,
        };
        let left_out = match at {
            Door::In => None,
            Door::Held(Why::Older) => Some(
                "Banda on that Task's machine is older and does not say whether its Project is \
                 trusted: update it there.",
            ),
            Door::Held(_) => Some(
                "what its Project says is your Person's to let in. `send` asks it, and they are \
                 asked of its answer.",
            ),
            Door::Refused => {
                Some("your Project takes no word from its Project, as your Person said.")
            }
        };
        let news = left_out.map(|why| waits::left_out(on, why)).or(news);
        waits::ended_elsewhere(tx, author, thread, on, news.as_deref(), follows)
    })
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
