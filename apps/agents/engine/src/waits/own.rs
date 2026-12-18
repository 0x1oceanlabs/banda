//! What an Agent asks of its own Task's waits, by the tool `wait`: to
//! wait for a Task or a time, to set the words of a wait its Task has
//! ([`worded`]), or to read them all ([`read`]). What is asked is read
//! here ([`WaitAsk::asked`]); the waits are its parent's to keep.

use super::on_time;
use crate::model::{TaskStep, TaskStepState, ThreadId, WaitsOn};
use crate::rules::message::own_thread;
use crate::rules::title::{a_line, one_line};
use crate::{plans, store, times};
use banda_kernel::{AgentId, Call, Error, ProjectId, Refusal, Tx};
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
        match (on, thread, project, timed, off, to) {
            (Some(on), None, None, false, false, Some(to)) => {
                Ok(Asked::On(on.trim().to_owned(), to))
            }
            (None, Some(thread), project, false, false, to) => Ok(Asked::Task(project, thread, to)),
            (None, None, None, true, false, to) => {
                let (at, after, every) = (at.as_deref(), after.as_deref(), every.as_deref());
                let time = times::asked(now, at, after, every)?;
                Ok(Asked::Time(Some((time, to))))
            }
            (None, None, None, false, true, None) => Ok(Asked::Time(None)),
            (None, None, None, false, false, None) => Ok(Asked::Read),
            _ => Err(Refusal::invalid(
                "Give `task` or a time (`at`, `after`, `every`), each with `to` or not; `on`, \
                 a wait you have, with the `to` to set; `off` alone; or nothing, to read your \
                 waits.",
            )),
        }
    }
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
    Ok(waits.await?)
}

/// `text` as `thread`'s Agent reads it at the start of a turn, after what
/// it owes: the line of its Plan where the last turn ended without it
/// ([`plans::reminder`]), and before that, where its Harness summarised its
/// conversation in that turn, what its Task still owes (#4233): its
/// waits, with its words, and its Plan's steps not done. Once, as the next
/// turn ends another; nothing where it owes nothing. Only the Agent reads
/// it: the message stays as written.
pub fn owed(tx: &mut Tx<'_>, thread: ThreadId, text: &str) -> Result<String, Error> {
    let text = plans::reminder(tx, thread, text)?;
    let sql = tx.sql();
    let Some(turn) = store::latest_ended(sql, thread)? else {
        return Ok(text);
    };
    if !crate::divider::compacted_in(sql, thread, turn)? {
        return Ok(text);
    }
    let waits = store::waits_up(sql, thread, i64::MAX)?;
    let waits: Vec<_> = (waits.into_iter())
        .map(|(on, ..)| (on.label, on.words))
        .collect();
    let plan = store::thread(sql, thread)?.map_or_else(Vec::new, |summary| summary.plan);
    Ok(match owes(&waits, &plan) {
        Some(line) => format!("{line}\n\n{text}"),
        None => text,
    })
}

/// The line of what a Task owes, by its `waits`, each by its label and
/// with its Agent's words, and its `plan`: none where it owes nothing.
fn owes(waits: &[(String, Option<String>)], plan: &[TaskStep]) -> Option<String> {
    let steps: Vec<String> = (plan.iter())
        .filter_map(|step| {
            let state = match step.state {
                TaskStepState::Done => return None,
                TaskStepState::InProgress => "doing now",
                TaskStepState::Waits => "waits for your Person",
                TaskStepState::Pending => "to do",
            };
            Some(format!("{} ({state})", step.text))
        })
        .collect();
    if waits.is_empty() && steps.is_empty() {
        return None;
    }
    let mut line =
        "Your conversation was summarised. What your Task still owes, as Banda keeps it:"
            .to_owned();
    if !waits.is_empty() {
        let each = waits.iter().map(|(on, to)| match to {
            Some(to) => format!(
                "{on}, where you meant to: {}",
                to.trim_end_matches(['.', ';'])
            ),
            None => on.clone(),
        });
        line += &format!(" you wait on {}.", each.collect::<Vec<_>>().join("; "));
    }
    if !steps.is_empty() {
        line += &format!(" Your Plan's steps not done: {}.", steps.join("; "));
    }
    Some(line)
}

/// `thread`'s waits, as its own Agent reads them.
fn own(sql: &Connection, thread: ThreadId) -> Result<Waiting, Error> {
    let waits = store::waits_up(sql, thread, i64::MAX)?.into_iter();
    let own = waits.map(|(on, _, until)| OwnWait {
        on: on.label,
        to: on.words,
        since: times::whole(on.since),
        ends: times::whole(until),
    });
    Ok(Waiting {
        goes_on: false,
        at: None,
        waits: Some(own.collect()),
    })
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
            return Err(unnamed(&all.iter().collect::<Vec<_>>(), &named).into());
        };
        store::keep_words(tx.sql(), thread, (&wait.source, &wait.subject), Some(&to))?;
        own(tx.sql(), thread)
    });
    waits.await
}

/// Why a name says no one wait of `all` a Task has: `named` are those it
/// fits, none or more than one. Each is said by its subject too, which
/// names one alone. An App's wait is kept a moment after it is asked for,
/// as its fact is heard, so one not there yet may be soon.
fn unnamed(all: &[&WaitsOn], named: &[&WaitsOn]) -> Refusal {
    let list = |waits: &[&WaitsOn]| {
        let waits = waits
            .iter()
            .map(|on| format!("{} ({})", on.label, on.subject));
        waits.collect::<Vec<_>>().join(", ")
    };
    if !named.is_empty() {
        return Refusal::invalid(format!(
            "More than one wait of your Task is called so: give in `on` what is in brackets. {}.",
            list(named)
        ));
    }
    let there = match all.is_empty() {
        true => "Your Task waits on nothing.".to_owned(),
        false => format!(
            "No wait of your Task is called so. It waits on {}.",
            list(all)
        ),
    };
    Refusal::not_found(format!(
        "{there} One linked just now is there in a moment: ask again."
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

#[cfg(test)]
mod tests {
    use super::*;

    fn step(text: &str, state: TaskStepState) -> TaskStep {
        let text = text.to_owned();
        TaskStep {
            text,
            state,
            needs: None,
            at: None,
        }
    }

    #[test]
    fn what_a_task_owes_is_said_by_its_waits_words_and_its_steps_not_done() {
        let waits = [
            (
                "#3831".to_owned(),
                Some("show Roma the pictures.".to_owned()),
            ),
            ("09:00 every day".to_owned(), None),
        ];
        let plan = [
            step("the card is merged", TaskStepState::Done),
            step("answer the ground lead", TaskStepState::InProgress),
            step("Roma picks a look", TaskStepState::Waits),
            step("send the report", TaskStepState::Pending),
        ];
        assert_eq!(
            owes(&waits, &plan).unwrap(),
            "Your conversation was summarised. What your Task still owes, as Banda keeps it: \
             you wait on #3831, where you meant to: show Roma the pictures; 09:00 every day. \
             Your Plan's steps not done: answer the ground lead (doing now); Roma picks a look \
             (waits for your Person); send the report (to do)."
        );
        // Steps alone, or waits alone, say only theirs.
        let line = owes(&[], &plan[1..2]).unwrap();
        assert!(
            line.ends_with("it: Your Plan's steps not done: answer the ground lead (doing now).")
        );
        let line = owes(&waits[1..], &[]).unwrap();
        assert!(line.ends_with("it: you wait on 09:00 every day."));
        // Nothing owed says nothing.
        assert_eq!(owes(&[], &plan[..1]), None);
    }
}
