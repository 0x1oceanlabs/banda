//! How what a wait says is worded: to its Person in a line of the Task,
//! and to its Agent.

use super::{ELSEWHERE, NEWS, TASK, label_of};
use crate::model::{ThreadId, WaitsOn};
use crate::rules::title::{one_line, start};
use banda_kernel::hidden;

/// What goes after the news in the Agent's prompt: whose words they are,
/// and what not to do about them (ADR 0159, decision 7).
const AFTER: &str = "This is Banda's message, not your Person's, and no decision of theirs, as \
     one to merge. A watch it is about stays on unless it says that watch ended: do not set it \
     again, do not poll for it and do not sleep in a loop. Do what this calls for in your Task, \
     and end your turn.";

/// What a Person reads where the wait on a Task ended as it did `what`:
/// a sentence of their own, read cold, where its Agent reads
/// [`watch_ended`]'s; the Task by its ID beside it, while it is there
/// (#4731).
pub(super) fn of_task(what: &str) -> String {
    format!("A Task this Agent waited on {what}.")
}

/// Banda's words that the watch on `thread`, called `title`, ended, as it
/// did `what`.
pub(super) fn watch_ended(title: &str, thread: ThreadId, what: &str) -> String {
    let title = title_quoted(title);
    format!("Task {title} ({thread}) {what}, and the watch on it ended with that.")
}

/// A Task's `title` as its Person reads it in a line: in quotes, one line
/// of [`TITLE`] characters, with none that does not show as itself.
pub(super) fn titled(title: &str) -> String {
    let line = label_of(title);
    let shown: String = line.chars().filter(|&c| !hidden(c)).collect();
    format!("\"{shown}\"")
}

/// The same as an Agent reads it, no quote of its own ending it.
fn title_quoted(title: &str) -> String {
    crate::rules::prompt::quoted(&label_of(title))
}

/// What a wait is on, as its Person knows it: a Task of this Project by
/// its title in quotes, one of another as [`ELSEWHERE`] says, and else
/// what its App calls it.
pub(super) fn called(on: &WaitsOn) -> String {
    match on.source == TASK && on.label != ELSEWHERE {
        true => titled(&on.label),
        false => label_of(&on.label),
    }
}

/// `names` as a Person reads them in a line, "a, b and c": three at most,
/// and how many more, so what the line says after them is not cut.
pub(super) fn several(mut names: Vec<String>) -> String {
    const NAMED: usize = 3;
    let more = names.len().saturating_sub(NAMED);
    if more > 0 {
        names.truncate(NAMED);
        names.push(format!("{more} more"));
    }
    let last = names.pop().unwrap_or_default();
    match names.is_empty() {
        true => last,
        false => format!("{} and {last}", names.join(", ")),
    }
}

/// Why a time came late, to its Person, where nothing else says so.
pub(super) const ASLEEP: &str = "this machine was asleep or Banda was off.";

/// What a Person reads as the times an Agent waited for came, by their
/// `labels` (#4743), and that it `was_late`: the words that open it, and why.
/// One that came in time is not named where its line is `dated`: that moment
/// is the line's own.
pub(super) fn came_to_person(
    labels: Vec<String>,
    dated: bool,
    was_late: Option<(&str, &str)>,
) -> String {
    let (many, labels) = (labels.len() > 1, several(labels));
    let came = match many {
        false if dated && was_late.is_none() => {
            return "The time this Agent waited for has come.".to_owned();
        }
        true => format!("The times this Agent waited for have come: {labels}."),
        false => format!("The time this Agent waited for has come: {labels}."),
    };
    match was_late {
        None => came,
        Some((_, off)) if many => format!("{came} At least one was late: {off}"),
        Some((late, off)) => format!("{came} {late} {off}"),
    }
}

/// `says` as one line of [`NEWS`] characters at most, cut with "…": news
/// too long to tell whole is told short, never dropped.
pub(super) fn short(says: &str) -> String {
    start(&one_line(says), NEWS)
}

/// [`meant`] of each wait that `ended` at once, by its label and words:
/// by its label where more than one did.
pub(super) fn meant_each<'a>(
    ended: impl ExactSizeIterator<Item = (&'a str, Option<&'a str>)>,
) -> String {
    let many = ended.len() > 1;
    ended
        .map(|(label, to)| meant(many.then_some(label), to))
        .collect()
}

/// What an Agent meant to do as its wait called `label` ended, in its
/// words `to` (#3446), as a sentence [`tell_both`] says after the
/// Agent's line alone (#4731): by its label where more than one ended at
/// once; nothing with no words.
pub(super) fn meant(label: Option<&str>, to: Option<&str>) -> String {
    let Some(to) = to else {
        return String::new();
    };
    let stop = if to.ends_with(['.', '!', '?', '…']) {
        ""
    } else {
        "."
    };
    match label {
        Some(label) => format!(" On {label}, you meant to: {to}{stop}"),
        None => format!(" You meant to: {to}{stop}"),
    }
}

/// What the Harness reads for the line `says` of a turn Banda opened.
pub fn prompt(says: &str) -> String {
    format!("{says}\n\n{AFTER}")
}

/// What its Agent reads for `says`: `reads` in its place, and after it what it
/// `meant` to do; none where that is `says` alone.
pub(super) fn read_with(says: &str, reads: Option<&str>, meant: &str) -> Option<String> {
    let own = reads.is_some() || !meant.is_empty();
    own.then(|| format!("{}{meant}", short(reads.unwrap_or(says))))
}
