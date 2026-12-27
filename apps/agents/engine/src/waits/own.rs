//! What an Agent asks of its own Task's waits, by the tool `wait`: to
//! wait for a Task, a time, an App's event or a change in what an App
//! answers, to set the words of a wait its Task has ([`worded`]), or to
//! read them all ([`read`]). What is asked is read
//! here ([`WaitAsk::asked`]); the waits are its parent's to keep.

use super::tasks::{self, Asks, TasksOf};
use super::{calls, on_time};
use crate::model::{TaskStep, TaskStepState, ThreadId, WaitsOn};
use crate::rules::message::own_thread;
use crate::rules::title::{a_line, one_line};
use crate::{store, times};
use banda_kernel::{AgentId, Call, Error, ProjectId, Refusal};
use rusqlite::Connection;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// What `stop_waiting` is asked: a Task, and one of its waits or none. A
/// field it does not know is refused: misnamed, it would end them all.
#[derive(Deserialize, TS, JsonSchema)]
#[serde(deny_unknown_fields)]
#[ts(export_to = "agents/")]
pub struct StopWaiting {
    /// The Task's ID, as `tasks` lists it.
    #[serde(rename = "task", alias = "thread")]
    #[ts(rename = "thread")]
    pub thread: ThreadId,
    /// One wait alone, by its `source` and `subject` as the Task's `waits`
    /// say them: with neither, all of them.
    #[serde(default)]
    #[ts(optional)]
    pub source: Option<String>,
    #[serde(default)]
    #[ts(optional)]
    pub subject: Option<String>,
}

// What `wait` is asked: no doc of it, as each Agent would pay for it.
#[derive(Deserialize, TS, JsonSchema)]
#[ts(export_to = "agents/")]
pub struct WaitAsk {
    /// The Task, as `tasks` lists it.
    #[serde(rename = "task", alias = "thread")]
    #[ts(optional, rename = "thread")]
    pub thread: Option<ThreadId>,
    /// Its Project, as `tasks` names it.
    #[ts(optional = nullable)]
    pub project: Option<ProjectId>,
    /// Or, an Arc's: those you started, `project`'s, or your Person's.
    #[ts(optional)]
    tasks: Option<TasksOf>,
    /// Or a moment: `09:00`, `2026-12-14 09:00` (local), or RFC 3339.
    #[ts(optional)]
    at: Option<String>,
    /// Or a while: `30m`, `2h`.
    #[ts(optional)]
    after: Option<String>,
    /// Then again each: `1d`.
    #[ts(optional)]
    every: Option<String>,
    /// Or an App's event, `basket.wanted@1`.
    #[ts(optional)]
    fact: Option<String>,
    /// Only of this subject.
    #[ts(optional)]
    subject: Option<String>,
    /// Or an App's call, `prices.now`, asked each `every`: told as its
    /// answer changes.
    #[ts(optional)]
    call: Option<String>,
    /// Its params. `off` with none ends all of it.
    #[ts(optional)]
    #[schemars(with = "Option<serde_json::Map<String, serde_json::Value>>")]
    params: Option<serde_json::Value>,
    /// Ends your times, or `fact`'s, `call`'s or `tasks`' wait.
    #[serde(default)]
    #[ts(as = "Option<bool>", optional)]
    off: bool,
    /// Or a wait you have, `#42`, to set its `to`.
    #[ts(optional)]
    on: Option<String>,
    /// What you'll do then, told back: a line, 200 chars at most.
    #[ts(optional)]
    to: Option<String>,
}

/// What `wait` asks, of the eleven it may.
pub enum Asked {
    /// A turn of that Task, of that Project or this one, and what its
    /// Agent means to do as it ends.
    Task(Option<ProjectId>, ThreadId, Option<String>),
    /// A time, and what its Agent means to do then, or with none, `off`:
    /// no time more.
    Time(Option<(times::Time, Option<String>)>),
    /// What an installed App publishes, by its name, of a subject or any,
    /// and what its Agent means to do at each.
    Fact((String, Option<String>), Option<String>),
    /// No more of that.
    FactOff((String, Option<String>)),
    /// A change in what an installed App's call answers (ADR 0226), asked
    /// each so long, and what its Agent means to do at each.
    Call(calls::Asked, times::Time, Option<String>),
    /// No more of that.
    CallOff(calls::Asked),
    /// Other Tasks, all of a kind (ADR 0220), and what its Agent means to do
    /// at each.
    Tasks(Asks, Option<String>),
    /// No more of those.
    TasksOff(Asks),
    /// A wait its Task has, by its name, and the words it takes.
    On(String, String),
    /// Nothing: what its Task waits on (#3446).
    Read,
}

/// How long the words of a wait may be, in characters (#3446).
const TO: usize = 200;

impl WaitAsk {
    /// What it asks at `now`, one of those [`Asked`] names; anything
    /// else is refused.
    pub fn asked(self, now: i64) -> Result<Asked, Refusal> {
        let Self {
            thread,
            project,
            tasks,
            at,
            after,
            every,
            fact,
            subject,
            call,
            params,
            off,
            on,
            to,
        } = self;
        // A field a Harness sends blank is none.
        let given = |text: Option<String>| text.filter(|text| !text.trim().is_empty());
        let (at, after, every) = (given(at), given(after), given(every));
        let (on, to) = (given(on), given(to));
        let to = (to.map(|to| a_line(&to, TO, "wait's `to`").map(one_line))).transpose()?;
        // One a Harness sends empty is none.
        let empty = |params: &serde_json::Value| match params {
            serde_json::Value::Object(held) => held.is_empty(),
            serde_json::Value::String(text) => text.trim().is_empty(),
            params => params.is_null(),
        };
        let params = params.filter(|params| !empty(params));
        if let Some(method) = given(call) {
            let asked = calls::Asked { method, params };
            let alone = tasks.is_none() && thread.is_none() && project.is_none();
            let alone = alone && given(fact).or(given(subject)).or(on).is_none();
            return match (alone && at.is_none() && after.is_none(), every, off, to) {
                (true, Some(every), false, to) => {
                    let every = times::asked(now, None, None, Some(&every))?;
                    Ok(Asked::Call(asked, every, to))
                }
                (true, None, true, None) => Ok(Asked::CallOff(asked)),
                (true, None, false, _) => Err(Refusal::invalid(
                    "A `call` is asked each `every`, a minute at least: give `every`, as \"10m\".",
                )),
                _ => Err(misasked()),
            };
        }
        if params.is_some() {
            return Err(misasked());
        }
        let timed = at.is_some() || after.is_some() || every.is_some();
        if let Some(which) = tasks {
            let asks = (which, project);
            let of_one = project.is_none() || which == TasksOf::Project;
            let alone = on.is_none() && thread.is_none() && !timed && of_one;
            return match (given(fact).or(given(subject)), alone, off, to) {
                (None, true, false, to) => Ok(Asked::Tasks(asks, to)),
                (None, true, true, None) => Ok(Asked::TasksOff(asks)),
                _ => Err(misasked()),
            };
        }
        if let Some(fact) = given(fact) {
            let fact = (fact, given(subject));
            return match (on, thread, project, timed, off, to) {
                (None, None, None, false, false, to) => Ok(Asked::Fact(fact, to)),
                (None, None, None, false, true, None) => Ok(Asked::FactOff(fact)),
                _ => Err(misasked()),
            };
        }
        if given(subject).is_some() {
            return Err(misasked());
        }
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
            _ => Err(misasked()),
        }
    }
}

/// The refusal for what is none of those [`Asked`] names.
fn misasked() -> Refusal {
    Refusal::invalid(
        "Give `task`, a time (`at`, `after`, `every`), a `fact` with its `subject` or not, a \
         `call` with `every` and its `params` or not, or, as an Arc, `tasks`, each with `to` or \
         not; `on`, a wait you have, with the `to` to set; `off` alone or with the `fact`, \
         `call` or `tasks` to end; or nothing, to read your waits.",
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
    /// Asked of a `call`: what it answers now, which the next is compared
    /// with.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub answer: Option<serde_json::Value>,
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
    /// time. On an App's event, in words: no time ends it.
    pub ends: String,
}

/// What an Agent asks of the waits of its own Task: one more, one less, or
/// what they are.
pub async fn answer(call: &Call, agent: AgentId, wait: WaitAsk) -> Result<Waiting, Refusal> {
    match wait.asked(banda_kernel::now_ms())? {
        Asked::Task(project, thread, to) => {
            crate::talk::wait(call, agent, (project, thread, to)).await
        }
        Asked::Time(time) => timed(call, agent, time).await,
        Asked::Fact(fact, to) => super::on_fact(call, agent, fact, to).await,
        Asked::FactOff(fact) => super::off_fact(call, agent, fact).await,
        Asked::Call(asked, every, to) => calls::on_call(call, agent, asked, every, to).await,
        Asked::CallOff(asked) => calls::off_call(call, agent, asked).await,
        Asked::Tasks(asks, to) => tasks::ask(call, agent, asks, to).await,
        Asked::TasksOff(asks) => tasks::ask_no_more(call, agent, asks).await,
        Asked::On(on, to) => worded(call, agent, on, to).await,
        Asked::Read => read(call, agent).await,
    }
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

/// What `thread`'s Task still owes, as its Agent reads it before the next
/// message once it lost its conversation, to a summary or a session lost
/// (#4233, #4236; `divider::Forgot`): its waits, with its words, and its
/// Plan's steps not done; none where it owes nothing.
pub fn owed(sql: &Connection, thread: ThreadId) -> Result<Option<String>, Error> {
    let waits = own(sql, thread)?.waits.unwrap_or_default();
    let plan = store::thread(sql, thread)?.map_or_else(Vec::new, |summary| summary.plan);
    Ok(owes(&waits, &plan))
}

/// The line of what a Task owes, by its `waits`, each by its label and
/// with its Agent's words as its news says them ([`super::meant`]), and
/// its `plan`: none where it owes nothing.
fn owes(waits: &[OwnWait], plan: &[TaskStep]) -> Option<String> {
    let mut parts = Vec::new();
    if !waits.is_empty() {
        let on: Vec<&str> = waits.iter().map(|wait| wait.on.as_str()).collect();
        parts.push(format!("You wait on {}.", on.join("; ")));
        let meant = |wait: &OwnWait| super::meant(Some(&wait.on), wait.to.as_deref());
        parts.extend(waits.iter().map(meant).filter(|said| !said.is_empty()));
    }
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
    if !steps.is_empty() {
        parts.push(format!(
            " Your Plan's steps not done: {}.",
            steps.join("; ")
        ));
    }
    let owes = "What your Task still owes, as Banda keeps it.";
    (!parts.is_empty()).then(|| format!("{owes} {}", parts.concat().trim_start()))
}

/// `thread`'s waits, as its own Agent reads them.
pub(super) fn own(sql: &Connection, thread: ThreadId) -> Result<Waiting, Error> {
    let waits = store::waits_up(sql, thread, i64::MAX)?.into_iter();
    let own = waits.map(|(on, _, until, _)| OwnWait {
        since: on
            .since_here()
            .map_or("it came to this machine".to_owned(), times::whole),
        ends: match until {
            _ if on.source == super::TASKS => tasks::ends(&on.subject),
            until if on.source == super::CALL => {
                format!(
                    "with `call` and `off`, or as its App goes; asked next at {}",
                    times::whole(until)
                )
            }
            super::FOR_GOOD => {
                "with `fact` and `off`, or as its App goes; what is changed past the App says none"
                    .to_owned()
            }
            until => times::whole(until),
        },
        on: on.label,
        to: on.words,
    });
    Ok(Waiting {
        goes_on: false,
        at: None,
        waits: Some(own.collect()),
        answer: None,
    })
}

/// Sets what `agent` means to do, `to`, on the wait its own Task has that
/// is called `on`, as [`read`] names it, or whose subject that is, as a
/// pull request's address, in whatever case it is written: its wait is by
/// the one the Project first linked it by (#3819). Answers the Task's waits
/// as they are then. It sets and ends no wait.
pub async fn worded(
    call: &Call,
    agent: AgentId,
    on: String,
    to: String,
) -> Result<Waiting, Refusal> {
    let waits = call.command(move |tx| {
        let thread = own_thread(store::thread_of(tx.sql(), agent)?)?;
        let all = store::waits(tx.sql(), thread)?;
        let exact = all.iter().filter(|w| w.label == on || w.subject == on);
        let mut named: Vec<&WaitsOn> = exact.collect();
        if named.is_empty()
            && let Some(pull) = banda_forge::parse_url(&on).map(|pull| pull.url())
        {
            let same = |w: &&WaitsOn| w.subject.eq_ignore_ascii_case(&pull);
            named = all.iter().filter(same).collect();
        }
        let [wait] = named[..] else {
            let all: Vec<_> = all.iter().collect();
            return Err(unnamed(&all, &named, "give in `on` what is in brackets").into());
        };
        store::keep_words(tx.sql(), thread, (&wait.source, &wait.subject), Some(&to))?;
        own(tx.sql(), thread)
    });
    waits.await
}

/// Why a name says no one wait of `all` a Task has: `named` are those it
/// fits, none or more than one. Each is said by its subject too, which
/// names one alone, and `how` says where to give it. An App's wait is kept
/// a moment after it is asked for, as its fact is heard, so one not there
/// yet may be soon.
pub(super) fn unnamed(all: &[&WaitsOn], named: &[&WaitsOn], how: &str) -> Refusal {
    let list = |waits: &[&WaitsOn]| {
        let waits = waits
            .iter()
            .map(|on| format!("{} ({})", on.label, on.subject));
        waits.collect::<Vec<_>>().join(", ")
    };
    if !named.is_empty() {
        return Refusal::invalid(format!(
            "More than one wait of your Task is called so: {how}. {}.",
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
        answer: None,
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

    fn wait(on: &str, to: Option<&str>) -> OwnWait {
        OwnWait {
            on: on.to_owned(),
            to: to.map(str::to_owned),
            since: String::new(),
            ends: String::new(),
        }
    }

    #[test]
    fn what_a_task_owes_is_said_by_its_waits_words_and_its_steps_not_done() {
        let waits = [
            wait("#3831", Some("show Roma the pictures.")),
            wait("09:00 every day", None),
        ];
        let plan = [
            step("the card is merged", TaskStepState::Done),
            step("answer the ground lead", TaskStepState::InProgress),
            step("Roma picks a look", TaskStepState::Waits),
            step("send the report", TaskStepState::Pending),
        ];
        assert_eq!(
            owes(&waits, &plan).unwrap(),
            "What your Task still owes, as Banda keeps it. \
             You wait on #3831; 09:00 every day. On #3831, you meant to: show Roma the pictures. \
             Your Plan's steps not done: answer the ground lead (doing now); Roma picks a look \
             (waits for your Person); send the report (to do)."
        );
        // Steps alone, or waits alone, say only theirs.
        let line = owes(&[], &plan[1..2]).unwrap();
        assert!(
            line.ends_with("it. Your Plan's steps not done: answer the ground lead (doing now).")
        );
        let line = owes(&waits[1..], &[]).unwrap();
        assert!(line.ends_with("it. You wait on 09:00 every day."));
        // Nothing owed says nothing.
        assert_eq!(owes(&[], &plan[..1]), None);
    }
}
