//! What a terminal calls its Person for (ADR 0161): the terminal says
//! what calls, and the window says where, as for an Agent's Task. Pure,
//! fed what its program said ([`Heard`]), so plain tests cover it.
//!
//! - A command that ran longer than `notify-after` calls as it ends:
//!   `done` for status 0, `failed` for another, but 130 (Ctrl+C) and 141
//!   (a broken pipe), which the Person ended, call no one (decision 2).
//! - The bell and a program's notice call `asking` (decision 3).
//! - A program's own state (OSC 7501) calls, or says it works; a new
//!   prompt, or the program's end, takes back `working` and `blocked`
//!   (decision 4).
//! - A call stays until the Person sees it, or a new one replaces it; the
//!   same call again is no news.

use crate::marks::{Heard, Ran, State, Status};
use crate::model::{Called, Look, Works};
use std::time::Duration;

/// The statuses the Person ended a command with: they call no one.
const STOPPED: [i32; 2] = [130, 141];

/// What a terminal calls for now, and what its program says it does.
#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct Calls {
    pub called: Option<Called>,
    /// The call is a program's own `blocked` (OSC 7501), which a new
    /// prompt takes back.
    blocked: bool,
    pub works: Option<Works>,
    /// The program its shell runs, as the terminal's look named it since
    /// the command started: what a command's end is said about.
    pub ran: Option<String>,
    /// Since when the command its shell runs has run, in ms: from the
    /// mark of its start to its end's, or the next prompt. It is no news
    /// as it starts: the terminal says it once it ran a while.
    pub runs: Option<i64>,
}

impl Calls {
    /// What `heard` makes of the call, a command's that ran at least
    /// `after`, at `now` in ms; `front` is the program in front. Whether
    /// anything changed.
    pub fn heard(&mut self, heard: Heard, front: &str, after: Duration, now: i64) -> bool {
        let front = front.to_owned();
        match heard {
            Heard::Prompt => {
                let ran = self.runs.take().is_some();
                self.over() || ran
            }
            // A new command: its own look names it.
            Heard::Command => {
                self.ran = None;
                self.runs = Some(now);
                false
            }
            Heard::Ended(Ran { code, took }) => {
                let ran = self.runs.take().is_some();
                if after.is_zero() || took < after || code.is_some_and(|c| STOPPED.contains(&c)) {
                    return ran;
                }
                let name = self.ran.clone().unwrap_or(front);
                let (look, words) = match code {
                    Some(0) | None => (Look::Done, format!("ran {}", spoken(took))),
                    Some(code) => (Look::Failed, format!("exit {code} · ran {}", spoken(took))),
                };
                self.call(look, name, words, now, false) || ran
            }
            Heard::Bell => self.call(Look::Asking, front, "rang the bell".to_owned(), now, false),
            Heard::Notice(words) => self.call(Look::Asking, front, words, now, false),
            Heard::Status(Status {
                state,
                progress,
                words,
            }) => {
                let said = |default: &str| words.clone().unwrap_or_else(|| default.to_owned());
                let (look, words, blocked) = match state {
                    // It goes on: what it was blocked on is over.
                    State::Working => {
                        let unblocked = self.unblock();
                        let works = Some(Works { progress, words });
                        let changed = self.works != works;
                        self.works = works;
                        return unblocked || changed;
                    }
                    State::Idle | State::Clear => return self.over(),
                    State::Blocked => (Look::Asking, said("waits for you"), true),
                    State::Error => (Look::Failed, said("failed"), false),
                    State::Done => (Look::Done, said("done"), false),
                };
                let worked = self.works.take().is_some();
                self.call(look, front, words, now, blocked) || worked
            }
        }
    }

    /// Its program ended, or a new prompt came: what it said it does, and
    /// its own `blocked`, are over.
    pub fn over(&mut self) -> bool {
        let worked = self.works.take().is_some();
        self.unblock() || worked
    }

    /// The Person saw the terminal: its call is taken back.
    pub fn seen(&mut self) -> bool {
        self.blocked = false;
        self.called.take().is_some()
    }

    /// Takes back the program's own `blocked`.
    fn unblock(&mut self) -> bool {
        std::mem::take(&mut self.blocked) && self.called.take().is_some()
    }

    fn call(&mut self, look: Look, name: String, words: String, now: i64, blocked: bool) -> bool {
        let same = self.called.as_ref().is_some_and(|called| {
            called.look == look && called.name == name && called.words == words
        });
        self.blocked = blocked;
        if same {
            return false;
        }
        self.called = Some(Called {
            look,
            name,
            words,
            since: now,
        });
        true
    }
}

/// How long something ran, as a Person says it: `14s`, `2m 14s`, `1h 3m`.
fn spoken(took: Duration) -> String {
    let seconds = took.as_secs();
    match (seconds / 3600, seconds / 60 % 60, seconds % 60) {
        (0, 0, s) => format!("{s}s"),
        (0, m, s) => format!("{m}m {s}s"),
        (h, m, _) => format!("{h}h {m}m"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const AFTER: Duration = Duration::from_secs(10);
    const FRONT: &str = "zsh";

    fn ran() -> Calls {
        Calls {
            ran: Some("cargo test".into()),
            ..Calls::default()
        }
    }

    fn ended(code: i32, seconds: u64) -> Heard {
        Heard::Ended(Ran {
            code: Some(code),
            took: Duration::from_secs(seconds),
        })
    }

    fn status(state: State) -> Heard {
        Heard::Status(Status {
            state,
            progress: None,
            words: None,
        })
    }

    #[test]
    fn a_long_command_calls_as_it_ends_and_a_short_or_stopped_one_does_not() {
        let mut calls = ran();
        assert!(!calls.heard(ended(1, 9), FRONT, AFTER, 1));
        assert!(!calls.heard(ended(130, 60), FRONT, AFTER, 1), "Ctrl+C");
        assert!(!calls.heard(ended(0, 60), FRONT, Duration::ZERO, 1), "off");
        assert!(calls.heard(ended(101, 134), FRONT, AFTER, 2));
        let called = calls.called.clone().unwrap();
        assert_eq!(
            (called.look, called.name.as_str(), called.words.as_str()),
            (Look::Failed, "cargo test", "exit 101 · ran 2m 14s")
        );
        calls.heard(ended(0, 3700), FRONT, AFTER, 3);
        assert_eq!(calls.called.as_ref().unwrap().words, "ran 1h 1m");
        assert!(calls.seen());
        assert!(calls.called.is_none() && !calls.seen());
        // A new command forgets the last one's name till its look names it.
        calls.heard(Heard::Command, FRONT, AFTER, 4);
        calls.heard(ended(0, 60), FRONT, AFTER, 5);
        assert_eq!(calls.called.unwrap().name, FRONT);
    }

    #[test]
    fn the_bell_asks_once_until_it_is_seen() {
        let mut calls = ran();
        assert!(calls.heard(Heard::Bell, FRONT, AFTER, 1));
        assert!(!calls.heard(Heard::Bell, FRONT, AFTER, 2), "no news");
        let called = calls.called.clone().unwrap();
        assert_eq!(
            (called.look, called.name.as_str(), called.since),
            (Look::Asking, "zsh", 1)
        );
        assert!(calls.heard(Heard::Notice("Approve?".into()), FRONT, AFTER, 3));
        assert_eq!(calls.called.unwrap().words, "Approve?");
    }

    #[test]
    fn a_programs_state_works_asks_and_a_prompt_takes_back_working_and_blocked() {
        let mut calls = ran();
        assert!(calls.heard(status(State::Working), FRONT, AFTER, 1));
        assert!(
            !calls.heard(status(State::Working), FRONT, AFTER, 1),
            "no news"
        );
        assert!(calls.works.is_some());
        assert!(calls.heard(status(State::Blocked), FRONT, AFTER, 2));
        assert!(calls.works.is_none());
        assert_eq!(calls.called.as_ref().unwrap().words, "waits for you");
        assert!(calls.heard(Heard::Prompt, FRONT, AFTER, 3));
        assert!(calls.called.is_none(), "blocked is taken back");
        // Working again takes back the program's own blocked.
        calls.heard(status(State::Blocked), FRONT, AFTER, 3);
        assert!(calls.heard(status(State::Working), FRONT, AFTER, 3));
        assert!(calls.called.is_none() && calls.works.is_some());
        calls.over();
        // Error and done stay past a prompt.
        calls.heard(status(State::Error), FRONT, AFTER, 4);
        assert!(!calls.heard(Heard::Prompt, FRONT, AFTER, 5));
        assert_eq!(calls.called.as_ref().unwrap().look, Look::Failed);
        // Clear takes back only its own blocked.
        assert!(!calls.heard(status(State::Clear), FRONT, AFTER, 6));
        calls.heard(status(State::Blocked), FRONT, AFTER, 7);
        assert!(calls.over() && calls.called.is_none());
    }

    #[test]
    fn a_command_says_since_when_it_runs_until_it_ends_or_a_prompt_comes() {
        let mut calls = Calls::default();
        assert!(!calls.heard(Heard::Command, FRONT, AFTER, 5), "no news yet");
        assert_eq!(calls.runs, Some(5));
        // A short one ends: it calls no one, and runs no more.
        assert!(calls.heard(ended(0, 1), FRONT, AFTER, 6));
        assert!(calls.runs.is_none() && calls.called.is_none());
        // One whose end its shell marks nowhere ends at the next prompt.
        calls.heard(Heard::Command, FRONT, AFTER, 7);
        // What its program says of itself ends no command.
        calls.heard(status(State::Idle), FRONT, AFTER, 7);
        assert_eq!(calls.runs, Some(7));
        assert!(calls.heard(Heard::Prompt, FRONT, AFTER, 8));
        assert_eq!(calls.runs, None);
        assert!(!calls.heard(Heard::Prompt, FRONT, AFTER, 9), "no news");
    }
}
