//! What a Person's Stop ends of a Task's waits: their "Stop waiting", of
//! all of them or of one they name, and their Stop of a turn a wait opened.

use super::{CALL, TIME, note, off};
use crate::model::{Opener, ThreadId, WaitsOn};
use crate::store;
use banda_kernel::{Error, Participant, Refusal, Tx};
use schemars::JsonSchema;
use serde::Deserialize;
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

/// Its Person stops `thread` waiting (#3323), or an Agent of a trusted
/// Project as they do: each wait ends, of a fact and of a time, or the
/// `one` they name by its source and subject alone, and its Agent reads it
/// in Banda's line, with no turn.
/// A Task that waits on nothing, or not on that one, is refused, so the
/// Person never thinks something ended that was not there.
pub fn stop_waiting(tx: &mut Tx<'_>, by: Participant, ask: StopWaiting) -> Result<(), Error> {
    let thread = ask.thread;
    let one = match (ask.source, ask.subject) {
        (Some(source), Some(subject)) => Some((source, subject)),
        (None, None) => None,
        _ => {
            let both = "Name one wait by both its `source` and `subject`.";
            return Err(Refusal::invalid(both).into());
        }
    };
    let Some(agent) = store::agent_of(tx.sql(), thread)? else {
        return Err(Refusal::not_found("There is no such Task.").into());
    };
    let named = |on: &WaitsOn| {
        one.as_ref()
            .is_none_or(|(source, subject)| (&on.source, &on.subject) == (source, subject))
    };
    let ended = off(tx, by, thread, named)?;
    if ended.is_empty() {
        let none = match one {
            Some(_) => "This Task does not wait on that.",
            None => "This Task waits on nothing.",
        };
        return Err(Refusal::invalid(none).into());
    }
    let labels: Vec<&str> = ended.iter().map(|on| on.label.as_str()).collect();
    let says = format!("Stopped waiting on {}.", labels.join(", "));
    note(tx, Participant::Agent(agent), thread, &says)
}

/// `by` stopped `turn`: the Person's Stop of a turn times opened ends
/// those times, which would open the next, by the words the turn keeps
/// of them ([`super::came`], #4153), and no other of the same label; and so the
/// wait on a call whose change opened it ([`super::calls`]). The Stop
/// of their own turn ends none: they stopped their message, not the
/// clock; nor does the Stop of a turn other news opened, as an App's, or
/// a Task's end. One that came once ended as it came.
pub fn stopped(tx: &mut Tx<'_>, by: Participant, turn: &store::Turn) -> Result<(), Error> {
    if !matches!((by, turn.opener), (Participant::Person(_), Opener::Told)) {
        return Ok(());
    }
    let named = |on: &WaitsOn| {
        [TIME, CALL].contains(&on.source.as_str()) && turn.times.contains(&on.subject)
    };
    off(tx, by, turn.thread, named).map(drop)
}
