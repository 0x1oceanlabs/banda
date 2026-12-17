//! The terminal module's words on the wire.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use ts_rs::TS;
use uuid::Uuid;

banda_kernel::id!(
    /// A terminal. The window chooses it, so a Pane names its terminal
    /// before the engine answers.
    TerminalId,
    export_to = "terminal/"
);

banda_kernel::id!(
    /// One run of a terminal: a terminal opened again under its ID is
    /// another run, whose output is numbered anew.
    RunId,
    export_to = "terminal/"
);

/// A terminal's size, in cells.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
#[ts(export, export_to = "terminal/")]
pub struct Size {
    pub cols: u16,
    pub rows: u16,
}

impl Default for Size {
    fn default() -> Self {
        Size { cols: 80, rows: 24 }
    }
}

impl Size {
    /// Whether a PTY can have it.
    pub fn fits(&self) -> bool {
        (1..=1000).contains(&self.cols) && (1..=500).contains(&self.rows)
    }

    pub fn pty(self) -> banda_kernel::PtySize {
        banda_kernel::PtySize {
            rows: self.rows,
            cols: self.cols,
        }
    }
}

/// What `terminal.open` starts: a program with its arguments, never a
/// shell line, or the Person's shell when it names none. It runs in the
/// Project's folder, with the engine's environment and `env` on top.
#[derive(Clone, Debug, Deserialize, Serialize, TS, schemars::JsonSchema)]
#[ts(export, export_to = "terminal/")]
pub struct Open {
    pub terminal: TerminalId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub program: Option<String>,
    #[serde(default)]
    #[ts(as = "Option<Vec<String>>", optional)]
    pub args: Vec<String>,
    #[serde(default)]
    #[ts(as = "Option<BTreeMap<String, String>>", optional)]
    pub env: BTreeMap<String, String>,
    #[serde(default)]
    #[ts(as = "Option<Size>", optional)]
    pub size: Size,
    /// The workspaces' Pane that shows it, which what runs in it is told
    /// in `BANDA_PANE`, so `banda` opens a Pane from there (ADR 0134,
    /// decision 4). None where no Pane does, as a dialog's terminal.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(as = "Option<String>", optional)]
    pub pane: Option<Uuid>,
    /// A line typed at the prompt of the shell this open starts, with no
    /// Enter: one an Agent wrote, which its Person runs (ADR 0151). Typed
    /// once the shell stands at its prompt, by the open that starts it:
    /// one that finds it running types nothing, so two windows that show
    /// its Pane type it once.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub line: Option<String>,
}

/// How a terminal's program ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "terminal/")]
pub struct Ended {
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<i32>,
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signal: Option<i32>,
}

/// The terminal to watch, and what its window drew of it already.
#[derive(Deserialize, TS, schemars::JsonSchema)]
#[ts(export, export_to = "terminal/")]
pub struct Watch {
    pub terminal: TerminalId,
    /// What the window drew before its connection broke, as the pieces it
    /// heard said: the watch goes on from there, with no screen again. Left
    /// out, or no longer kept, the watch starts with the whole screen.
    #[ts(optional)]
    #[serde(default)]
    pub after: Option<Drawn>,
}

/// How much of a terminal's output a window has drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
#[ts(export, export_to = "terminal/")]
pub struct Drawn {
    /// Which run of the terminal.
    pub run: RunId,
    /// How many pieces of its output, from the first.
    #[ts(type = "number")]
    pub at: u64,
}

/// What `terminal.watch` says: the screen first, then what the program
/// prints, the size a window gives it, and that it ended.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[ts(export, export_to = "terminal/")]
pub enum Piece {
    /// Everything it keeps: show this, from a clear screen.
    Snapshot {
        history: String,
        size: Size,
        #[ts(optional)]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        ended: Option<Ended>,
        /// The engine runs a session's writes and sizes to this terminal
        /// in the order it sent them, so its client sends each key as it
        /// is typed, before the last one's answer. An engine older than
        /// that order says nothing here, and runs them side by side: its
        /// client sends one at a time.
        #[ts(optional, as = "Option<bool>")]
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        in_order: bool,
        /// How much this is, to watch on from after a reconnect
        /// (`Watch.after`). An engine older than that says nothing here.
        #[ts(optional)]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        drawn: Option<Drawn>,
        /// It was drawn again from the last of what the program printed,
        /// which its terminals' holder kept, after Banda's engine crashed:
        /// what came before is gone (ADR 0175, decision 6).
        #[ts(optional, as = "Option<bool>")]
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        redrawn: bool,
    },
    /// The watch goes on from what the window said it drew
    /// (`Watch.after`): no screen again, only what it `missed`, which may
    /// be nothing. Its size and its end are as a snapshot says them. What
    /// it missed is old: its window draws it and answers no query in it,
    /// as it does a snapshot's.
    Resumed {
        missed: String,
        /// How many pieces of output the window has drawn with this
        /// (`Drawn.at`).
        #[ts(type = "number")]
        at: u64,
        size: Size,
        #[ts(optional)]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        ended: Option<Ended>,
        #[ts(optional, as = "Option<bool>")]
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        in_order: bool,
    },
    Output {
        text: String,
        /// How many pieces of output the window has drawn with this one
        /// (`Drawn.at`).
        #[ts(optional, type = "number")]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        at: Option<u64>,
    },
    /// A window made it this size.
    Resized {
        size: Size,
    },
    Exited {
        ended: Ended,
    },
    /// Another program runs in front, or in another folder.
    Titled {
        title: Title,
    },
}

/// What runs in front in a terminal, and in which folder: what its Pane's
/// header says, as `pnpm dev` in `~/code/banda`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "terminal/")]
pub struct Title {
    /// The program and its arguments; a script's name stands for the
    /// program that runs it, as `pnpm dev` for `node /usr/bin/pnpm dev`.
    pub program: String,
    /// Its folder, with `~` for the home folder.
    pub folder: String,
    /// Its folder in full: where the paths it prints start.
    pub path: String,
    /// The home folder, which `~` names; none where the system has none.
    pub home: Option<String>,
    /// Whether a program the shell started runs in front, as `running`
    /// counts it: a shell that waits for what is typed runs none, and
    /// its Pane may be put again elsewhere (ADR 0150, decision 6). An
    /// engine older than this says nothing.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runs: Option<bool>,
}

/// How many of a Project's terminals run a program in front: one their
/// shell started, or the program a terminal was opened with, until it
/// ends. A shell that waits for what is typed runs none. It is there so
/// a machine's update can wait while one does, as it waits for a Turn
/// (ADR 0106, decision 4).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "terminal/")]
pub struct Running {
    pub terminals: u32,
}

/// A Project's servers, in the order they came (ADR 0044, decision 4).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "terminal/")]
pub struct Servers {
    pub servers: Vec<Server>,
}

/// A program started in Banda that listens on a loopback or wildcard
/// address (ADR 0044, decision 1).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "terminal/")]
pub struct Server {
    pub port: u16,
    /// Its process, which `stop_server` names.
    pub process: u32,
    /// Its command line in a few words, as a terminal's header names a
    /// program: `pnpm dev`; to a viewer, its name alone: `pnpm` (#3418).
    pub program: String,
    pub by: StartedBy,
}

/// What started a server: a terminal, or an Agent through its Harness.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "terminal/")]
pub enum StartedBy {
    Terminal,
    Agent,
}

/// How a terminal calls its Person, as an Agent's Task does (ADR 0161,
/// decision 1): its look is the Mark's.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "terminal/")]
pub enum Look {
    Done,
    Failed,
    Asking,
}

/// What a terminal calls its Person for, until they see it or a new call
/// replaces it (ADR 0161, decisions 2–4): a long command that ended, the
/// bell, a program's notice, or the state a program says.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "terminal/")]
pub struct Called {
    pub look: Look,
    /// What called, as its header named it then: the command that ended,
    /// as `cargo test`, or the program in front.
    pub name: String,
    /// Its words: "exit 101 · ran 2m 14s", "rang the bell", or what the
    /// program said.
    pub words: String,
    /// When it called, in milliseconds since the epoch.
    #[ts(type = "number")]
    pub since: i64,
}

/// What a program in a terminal says it does while it works (OSC 7501
/// `working`, ADR 0161, decision 4).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "terminal/")]
pub struct Works {
    /// How far it is, 0 to 100.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub progress: Option<u8>,
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub words: Option<String>,
}

/// One of a Project's terminals that calls, whose program says it
/// works, or whose shell runs a command.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "terminal/")]
pub struct Calling {
    pub terminal: TerminalId,
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub called: Option<Called>,
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub works: Option<Works>,
    /// Since when the command its shell runs has run, in ms since the
    /// epoch, where its shell marks its commands (ADR 0161, decision 5).
    #[ts(optional, type = "number")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runs: Option<i64>,
}

/// What `terminal.calls` says: a Project's terminals that call or work,
/// in no order of meaning.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "terminal/")]
pub struct Calls {
    pub terminals: Vec<Calling>,
}
