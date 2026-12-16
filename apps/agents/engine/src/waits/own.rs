//! What an Agent asks of its own Task's waits, by the tool `wait`: to
//! wait for a Task or a time, to set the words of a wait its Task has
//! ([`worded`]), or to read them all ([`read`]). What is asked is read
//! here ([`WaitAsk::asked`]); the waits are its parent's to keep.

use super::on_time;
use crate::model::{ThreadId, WaitsOn};
use crate::rules::message::own_thread;
use crate::rules::title::{a_line, one_line};
use crate::{store, times};
use banda_kernel::{AgentId, Call, Error, ProjectId, Refusal};
use rusqlite::Connection;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// What `wait` is asked.
#[derive(Deserialize, TS, JsonSchema)]
#[ts(export_to = "agents/")]
pub struct WaitAsk {
    /// The Task, as `tasks` lists it.
    #[serde(default, rename = "task", alias = "thread")]
    #[ts(optional, rename = "thread")]
    pub thread: Option<ThreadId>,
    /// Its Project, as `tasks` names it.
    #[serde(default)]
    #[ts(optional = nullable)]
    pub project: Option<ProjectId>,
    /// Or a moment: `09:00`, `2026-12-14 09:00` (local time), or RFC 3339.
    #[serde(default)]
    #[ts(optional)]
    at: Option<String>,
    /// Or a while: `30m`, `2h`.
    #[serde(default)]
    #[ts(optional)]
    after: Option<String>,
    /// Then again each: `1d`.
    #[serde(default)]
    #[ts(optional)]
    every: Option<String>,
    /// Ends your times.
    #[serde(default)]
    #[ts(as = "Option<bool>", optional)]
    off: bool,
    /// Or a wait you have, `#42`, to set its `to`.
    #[serde(default)]
    #[ts(optional)]
    on: Option<String>,
    /// What you'll do then, told back: one line, 200 chars at most.
    #[serde(default)]
    #[ts(optional)]
    to: Option<String>,
}

/// What `wait` asks, of the five it may.
pub enum Asked {
    /// A turn of that Task, of that Project or this one, and what its
    /// Agent means to do as it ends.
    Task(Option<ProjectId>, ThreadId, Option<String>),
    /// A time, and what its Agent means to do then, or with none, `off`:
    /// no time more.
    Time(Option<(times::Time, Option<String>)>),
    /// A wait its Task has, by its name, and the words it takes.
    On(String, String),
    /// Nothing: what its Task waits on (#3446).
    Read,
}

/// How long the words of a wait may be, in characters (#3446).
const TO: usize = 200;

impl WaitAsk {
    /// What it asks at `now`, one of the five [`Asked`] names; anything
    /// else is refused.
    pub fn asked(self, now: i64) -> Result<Asked, Refusal> {
        let Self {
            thread,
            project,
            at,
            after,
            every,
            off,
            on,
            to,
        } = self;
        // A field a Harness sends blank is none.
        let given = |text: Option<String>| text.filter(|text| !text.trim().is_empty());
        let (at, after, every) = (given(at), given(after), given(every));
        let (on, to) = (given(on), given(to));
        let to = (to.map(|to| a_line(&to, TO, "wait's `to`").map(one_line))).transpose()?;
        let timed = at.is_some() || after.is_some() || every.is_some();
        if let Some(on) = on {
            return match (thread, project, timed, off, to) {
                (None, None, false, false, Some(to)) => Ok(Asked::On(on.trim().to_owned(), to)),
                _ => Err(misasked()),
            };
        }
        match (thread, project, timed, off) {
            (Some(thread), project, false, false) => Ok(Asked::Task(project, thread, to)),
            (None, None, true, false) => {
                let (at, after, every) = (at.as_deref(), after.as_deref(), every.as_deref());
                Ok(Asked::Time(Some((
                    times::asked(now, at, after, every)?,
                    to,
                ))))
            }
            (None, None, false, true) if to.is_none() => Ok(Asked::Time(None)),
            (None, None, false, false) if to.is_none() => Ok(Asked::Read),
            _ => Err(misasked()),
        }
    }
}

/// What [`WaitAsk::asked`] says of what asks for none of the five.
fn misasked() -> Refusal {
    Refusal::invalid(
        "Give `task` or a time (`at`, `after`, `every`), each with `to` or not; `on`, a wait you \
         have, with the `to` to set; `off` alone; or nothing, to read your waits.",
    )
}

/// What `wait` answers.
#[derive(Deserialize, Serialize, TS)]
#[ts(export_to = "agents/")]
pub struct Waiting {
    /// Asked of a `task`: a turn of it runs or is queued now.
    pub goes_on: bool,
    /// When Banda tells you of a time, this machine's local one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub at: Option<String>,
    /// Asked nothing, or `on`: what your Task waits on, the first set first.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub waits: Option<Vec<OwnWait>>,
}

/// One wait of an Agent's own Task, as `wait` with nothing asked reads it
/// (#3446): never a card's or a list's, as its words are its Task's alone.
#[derive(Deserialize, Serialize, TS)]
#[ts(export_to = "agents/")]
pub struct OwnWait {
    /// What it is on, as the Task shows it: "#595", "09:00 every day", a
    /// Task's title.
    pub on: String,
    /// What you meant to do as it ends, in your words.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub to: Option<String>,
    /// When it was set, this machine's local time.
    pub since: String,
    /// When it ends with no news, or a time comes: this machine's local
    /// time.
    pub ends: String,
}

/// `agent`'s own Task's waits, with its words (#3446): what an Agent
/// reads again after a summary of its conversation lost them.
pub async fn read(call: &Call, agent: AgentId) -> Result<Waiting, Refusal> {
    let waits = call.project().read(move |sql| {
        let thread = own_thread(store::thread_of(sql, agent)?)?;
        own(sql, thread)
    });
    Ok(Waiting {
        goes_on: false,
        at: None,
        waits: Some(waits.await?),
    })
}

/// `thread`'s waits, as its own Agent reads them.
fn own(sql: &Connection, thread: ThreadId) -> Result<Vec<OwnWait>, Error> {
    let waits = store::waits_up(sql, thread, i64::MAX)?.into_iter();
    let own = waits.map(|(on, _, until, to)| OwnWait {
        on: on.label,
        to,
        since: times::whole(on.since),
        ends: times::whole(until),
    });
    Ok(own.collect())
}

/// Sets what `agent` means to do, `to`, on the wait its own Task has that
/// is called `on`, as [`read`] names it, or whose subject that is, as a
/// pull request's address. Answers the Task's waits as they are then. It
/// sets and ends no wait.
pub async fn worded(
    call: &Call,
    agent: AgentId,
    on: String,
    to: String,
) -> Result<Waiting, Refusal> {
    let waits = call.command(move |tx| {
        let thread = own_thread(store::thread_of(tx.sql(), agent)?)?;
        let all = store::waits(tx.sql(), thread)?;
        let named = all.iter().filter(|w| w.label == on || w.subject == on);
        let named: Vec<&WaitsOn> = named.collect();
        let [wait] = named[..] else {
            return Err(unnamed(&all, &named).into());
        };
        store::keep_words(tx.sql(), thread, (&wait.source, &wait.subject), Some(&to))?;
        own(tx.sql(), thread)
    });
    Ok(Waiting {
        goes_on: false,
        at: None,
        waits: Some(waits.await?),
    })
}

/// Why a name says no one wait of `all` a Task has: `named` are those it
/// fits, none or more than one. Each is said by its subject too, which
/// names one alone. A pull request's wait is kept a moment after it is
/// linked, as its App's fact is heard.
fn unnamed(all: &[WaitsOn], named: &[&WaitsOn]) -> Refusal {
    let said = |on: &WaitsOn| format!("{} ({})", on.label, on.subject);
    if !named.is_empty() {
        let named: Vec<String> = named.iter().map(|on| said(on)).collect();
        return Refusal::invalid(format!(
            "More than one wait of your Task is called so: give in `on` what is in brackets. {}.",
            named.join(", ")
        ));
    }
    let there = match all.is_empty() {
        true => "Your Task waits on nothing.".to_owned(),
        false => {
            let all: Vec<String> = all.iter().map(said).collect();
            format!(
                "No wait of your Task is called so. It waits on {}.",
                all.join(", ")
            )
        }
    };
    Refusal::not_found(format!(
        "{there} A pull request linked just now is there in a moment: ask again."
    ))
}

/// `agent` waits on `time` for its own Task, or with none on no time
/// more (#3300).
pub async fn timed(
    call: &Call,
    agent: AgentId,
    time: Option<(times::Time, Option<String>)>,
) -> Result<Waiting, Refusal> {
    let by = call.participant();
    let at = call.command(move |tx| on_time(tx, by, agent, time));
    Ok(Waiting {
        goes_on: false,
        at: at.await?,
        waits: None,
    })
}
