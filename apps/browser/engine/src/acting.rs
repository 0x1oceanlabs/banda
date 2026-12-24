//! The Person acts in a machine's tab (ADR 0132, decision 6, slice 3):
//! `browser.input`, what their Pane heard of their pointer, keys and
//! fingers over the page's picture, in order. The driver does each by
//! CDP's `Input` domain, apart from an Agent's calls
//! (`apps/browser/driver/src/input.ts`): nothing locks, and both may act.
//!
//! A place is in the page's CSS pixels from its top left corner, as a
//! frame's `width` and `height` are. `mods` are the keys held meanwhile,
//! in CDP's bits: Alt 1, Ctrl 2, Meta 4, Shift 8.

use crate::given::Given;
use banda_kernel::{Call, Reach, Refusal};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use ts_rs::TS;

/// What the Person did in a tab they watch, for `browser.input`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS, schemars::JsonSchema)]
#[ts(export, export_to = "browser/")]
pub struct Acts {
    /// A machine's tab, as `browser.tabs` lists it.
    pub tab: u32,
    /// The Pane's own watch of that tab, as its frames name it: the page
    /// is laid out for the one who acted last.
    pub watch: u32,
    /// What they did, in order: 256 at most, with 64 KB of text.
    pub inputs: Vec<Input>,
}

/// One thing the Person did in a page.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS, schemars::JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[ts(export, export_to = "browser/")]
pub enum Input {
    /// The pointer moved, or a button of it went down or up.
    Pointer {
        what: PointerDid,
        x: f64,
        y: f64,
        /// The button that went down or up; none for a move.
        button: Button,
        /// The buttons held meanwhile, as DOM's `MouseEvent.buttons`.
        buttons: u8,
        /// Which click in a row it is: 2 for a double click's second.
        count: u8,
        mods: u8,
    },
    /// The wheel turned over a place, by `dx` and `dy` CSS pixels.
    Wheel {
        x: f64,
        y: f64,
        dx: f64,
        dy: f64,
        mods: u8,
    },
    /// A key went down or up: `key` and `code` as DOM's `KeyboardEvent`
    /// has them. The driver types a printable key's text itself.
    Key {
        what: KeyDid,
        key: String,
        code: String,
        mods: u8,
        /// Whether it is held, and comes again.
        repeat: bool,
    },
    /// Text typed, pasted or composed, put in where the caret is: in
    /// place of an input method's draft, while there is one.
    Text { text: String },
    /// An input method's draft, as it composes it now (#2023): the page
    /// draws it where its caret is, underlined, and hears it composed,
    /// until `Text` puts what was composed in its place, or a draft with
    /// no `text` ends it with nothing. `start` and `end` are the
    /// selection in it, in UTF-16 units, as the page's are.
    Draft { text: String, start: u32, end: u32 },
    /// The Person's answer to the page's dialog `dialog`, by its id as
    /// the watch told it: OK (`accept`), with a prompt's `text`, or
    /// Cancel. Refused when that dialog is no longer open (#3502).
    Dialog {
        dialog: String,
        accept: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        text: Option<String>,
    },
    /// The Person's answer to the page's file chooser `chooser`, by its
    /// id as the watch told it: the machine's `files`, which the engine
    /// reads as Files does for them, and the files of the Person's device
    /// `given` the tab, by their jobs (#3678); or none, which cancels it
    /// (#3559). `files` is left out where there are only `given` ones, so
    /// an engine that knows none refuses it rather than cancels.
    Files {
        chooser: String,
        #[serde(default)]
        #[ts(as = "Option<Vec<String>>", optional)]
        files: Vec<String>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        #[ts(as = "Option<Vec<String>>", optional)]
        given: Vec<String>,
    },
    /// The machine's `files`, dropped on the page at a place: the page
    /// hears them dropped there, as from its own system. The engine reads
    /// them as Files does for them, as a chooser's (#3610), and adds the
    /// files of the Person's device `given` the tab, by their jobs
    /// (#3618).
    Drop {
        x: f64,
        y: f64,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        #[ts(as = "Option<Vec<String>>", optional)]
        files: Vec<String>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        #[ts(as = "Option<Vec<String>>", optional)]
        given: Vec<String>,
    },
    /// Files of the Person's device `given` the tab, by their jobs,
    /// pasted where the page's focus is (#3618): the driver has them in
    /// `files`, as the engine found them.
    Paste {
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        #[ts(as = "Option<Vec<String>>", optional)]
        files: Vec<String>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        #[ts(as = "Option<Vec<String>>", optional)]
        given: Vec<String>,
    },
    /// Fingers on a phone's page. `points` are those on it after this,
    /// as DOM's `TouchEvent.touches`: none once the last one lifted.
    Touch {
        what: TouchDid,
        points: Vec<TouchPoint>,
    },
}

/// What a pointer did.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "browser/")]
pub enum PointerDid {
    Move,
    Down,
    Up,
}

/// A pointer's button.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "browser/")]
pub enum Button {
    None,
    Left,
    Middle,
    Right,
}

/// What a key did.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "browser/")]
pub enum KeyDid {
    Down,
    Up,
}

/// What fingers did.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "browser/")]
pub enum TouchDid {
    Start,
    Move,
    End,
    Cancel,
}

/// A finger on a page: `id` is its own while it stays down.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, TS, schemars::JsonSchema)]
#[ts(export, export_to = "browser/")]
pub struct TouchPoint {
    pub id: u32,
    pub x: f64,
    pub y: f64,
}

/// `path` as the driver is told it.
pub(crate) fn said(path: PathBuf) -> Result<String, Refusal> {
    (path.into_os_string().into_string())
        .map_err(|_| Refusal::invalid("A file whose name is not UTF-8 goes to no page yet."))
}

impl Acts {
    /// The jobs of the files given the tab that its inputs name.
    pub(crate) fn given(&self) -> Vec<String> {
        let jobs = (self.inputs.iter()).flat_map(|input| match input {
            Input::Files { given, .. } | Input::Drop { given, .. } | Input::Paste { given, .. } => {
                given.as_slice()
            }
            _ => &[],
        });
        jobs.cloned().collect()
    }

    /// Reads the files a page's chooser is given, or dropped on it, as
    /// Files reads them for the Person who calls (#3559, #3610): inside
    /// the Project's folder, but for an admin, and whole. Those of their
    /// device `given` the tab are its own files', found by their jobs
    /// (#3618).
    pub(crate) fn reach(&mut self, call: &Call, of: &Given) -> Result<(), Refusal> {
        for input in &mut self.inputs {
            let (files, given) = match input {
                Input::Files { files, given, .. }
                | Input::Drop { files, given, .. }
                | Input::Paste { files, given } => (files, std::mem::take(given)),
                _ => continue,
            };
            for file in files.iter_mut() {
                *file = said(Reach::of(call, &*file)?.into_path())?;
            }
            for job in given {
                files.push(of.path(self.tab, &job)?);
            }
        }
        Ok(())
    }
}

impl Input {
    /// Whether it changes the page, so an Agent's refs may be stale
    /// (ADR 0029, decision 5): all but the pointer moving.
    pub(crate) fn touches(&self) -> bool {
        !matches!(
            self,
            Input::Pointer {
                what: PointerDid::Move,
                ..
            }
        )
    }
}

/// A tab handed to the Person: by which Agent, and for what.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "browser/")]
pub struct Handed {
    /// The Agent's id.
    pub agent: String,
    /// What the Person does there, as the Agent said it.
    pub why: String,
}

/// A Question in a Task, which `agents.answer` answers.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "browser/")]
pub struct Question {
    /// The Task's Thread.
    pub thread: String,
    /// The Question's item there.
    pub ask: String,
}
