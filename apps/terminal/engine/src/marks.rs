//! What a program says to its terminal, as the terminal reads what it
//! prints (#1833, ADR 0161):
//!
//! - a shell's marks (OSC 133): where a prompt stands, and when a command
//!   ran and ended, with its status. Banda's shell integration writes them
//!   ([`crate::shell`]); a shell that writes its own is read alike;
//! - the bell (BEL), outside any sequence;
//! - a notice (OSC 9, OSC 777 `notify`, OSC 99), as Codex and Claude Code
//!   send one;
//! - its own state (OSC 7501, the Program Status Protocol).
//!
//! It reads the output as it comes, a sequence cut between two reads
//! whole, and leaves the rest as it is, for the screen. Every word a
//! program says is a stranger's: one with control characters has them
//! cut, and a sequence longer than [`LONGEST`] is dropped.

use base64::Engine;
use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};

/// The most a sequence may hold: one longer is dropped (OSC 7501's
/// limit).
const LONGEST: usize = 4096;
/// The most a program's words may be, in characters.
const WORDS: usize = 2048;

const ESC: u8 = 0x1b;
const BEL: u8 = 0x07;
/// The OSCs read here, by their number.
const READ: [&[u8]; 5] = [b"133", b"9", b"777", b"99", b"7501"];

/// What the program said so far: written down whole as its engine hands
/// the terminal over, so the next reads on inside a sequence.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Marks {
    /// Where the reading stands in a sequence.
    at: At,
    /// The body of the OSC being read, its buffer kept for the next.
    body: Vec<u8>,
    /// A shell's mark came.
    pub said: bool,
    /// The shell stands at its prompt: a prompt started, and no command
    /// since.
    pub prompt: bool,
    /// When the command that runs now started.
    #[serde(with = "since")]
    running: Option<Instant>,
    /// What it said since the terminal last took it, in order.
    #[serde(skip)]
    pub heard: Vec<Heard>,
    /// A kitty notice that comes in parts (OSC 99 `d=0`): its id and what
    /// came of it so far.
    parts: Option<(String, Notice)>,
}

/// Where the reading stands.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
enum At {
    #[default]
    Text,
    /// After ESC.
    Escape,
    /// In an OSC: `kept` while it is one read here and not too long.
    Osc {
        kept: bool,
    },
    /// An ESC in an OSC: `\` ends it.
    OscEscape {
        kept: bool,
    },
    /// In another string sequence (DCS, APC, PM, SOS), which ends with ST.
    Other,
    OtherEscape,
}

/// One thing a program said.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Heard {
    /// A prompt started (OSC 133 A).
    Prompt,
    /// A command started (OSC 133 C).
    Command,
    /// A command ran to its end.
    Ended(Ran),
    /// The bell rang.
    Bell,
    /// A notice, in its words.
    Notice(String),
    /// Its own state (OSC 7501).
    Status(Status),
}

/// A command that ran to its end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ran {
    /// Its status, when the shell said it.
    pub code: Option<i32>,
    pub took: Duration,
}

/// What a program says of itself (OSC 7501).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Status {
    pub state: State,
    /// How far it is, 0 to 100.
    pub progress: Option<u8>,
    /// Its words: its `msg`, else its `title`.
    pub words: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Idle,
    Working,
    Done,
    Blocked,
    Error,
    Clear,
}

/// A kitty notice's title and body.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct Notice {
    title: String,
    body: String,
}

/// An instant as how long ago it was, in milliseconds: what an engine
/// after this one can read.
mod since {
    use serde::{Deserialize, Deserializer, Serialize, Serializer};
    use std::time::{Duration, Instant};

    pub fn serialize<S: Serializer>(at: &Option<Instant>, to: S) -> Result<S::Ok, S::Error> {
        let ago = at.map(|at| u64::try_from(at.elapsed().as_millis()).unwrap_or(u64::MAX));
        ago.serialize(to)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(from: D) -> Result<Option<Instant>, D::Error> {
        let ago = Option::<u64>::deserialize(from)?;
        Ok(ago.and_then(|ago| Instant::now().checked_sub(Duration::from_millis(ago))))
    }
}

impl Marks {
    /// Whether its shell stands at its prompt, once its marks said.
    pub fn at_prompt(&self) -> Option<bool> {
        self.said.then_some(self.prompt)
    }

    /// Reads what the program printed next. All it says here is ASCII, so
    /// it reads bytes, and passes over plain text to the next ESC or BEL
    /// at once.
    pub fn read(&mut self, text: &str) {
        let bytes = text.as_bytes();
        let mut at = 0;
        while at < bytes.len() {
            let rest = &bytes[at..];
            let next = match self.at {
                At::Text => rest.iter().position(|&b| b == ESC || b == BEL),
                At::Other => rest.iter().position(|&b| b == ESC),
                At::Osc { kept } => {
                    let end = rest.iter().position(|&b| b == ESC || b == BEL);
                    let kept = kept && self.keep(&rest[..end.unwrap_or(rest.len())]);
                    self.at = At::Osc { kept };
                    end
                }
                _ => Some(0),
            };
            let Some(next) = next else { return };
            at += next;
            self.step(bytes[at]);
            at += 1;
        }
    }

    /// Keeps `more` of an OSC's body; whether it is still one read here,
    /// and not too long.
    fn keep(&mut self, more: &[u8]) -> bool {
        self.body.extend_from_slice(more);
        if self.body.len() > LONGEST {
            return false;
        }
        // The number is at most four bytes, so this looks at five.
        match self.body.iter().take(5).position(|&b| b == b';') {
            Some(number) => READ.contains(&&self.body[..number]),
            None => self.body.len() <= 4,
        }
    }

    /// An ESC, a BEL, or the byte after an ESC.
    fn step(&mut self, byte: u8) {
        self.at = match (self.at, byte) {
            // After a lone ESC too.
            (At::Text | At::Escape, BEL) => {
                self.heard.push(Heard::Bell);
                At::Text
            }
            (At::Text | At::Escape, ESC) => At::Escape,
            (At::Escape, b']') => {
                self.body.clear();
                At::Osc { kept: true }
            }
            (At::Escape, b'P' | b'X' | b'^' | b'_') => At::Other,
            (At::Osc { kept, .. }, BEL) => {
                self.osc(kept);
                At::Text
            }
            (At::Osc { kept, .. }, ESC) => At::OscEscape { kept },
            (At::OscEscape { kept }, b'\\') => {
                self.osc(kept);
                At::Text
            }
            (At::Other, ESC) => At::OtherEscape,
            (At::OtherEscape, b'\\') => At::Text,
            // Another sequence cut this one short.
            (At::OscEscape { .. } | At::OtherEscape, byte) => {
                self.at = At::Escape;
                return self.step(byte);
            }
            (At::Escape, _) => At::Text,
            (at, _) => at,
        };
    }

    /// An OSC's body, read whole, when it was kept.
    fn osc(&mut self, kept: bool) {
        if !kept {
            return;
        }
        let body = String::from_utf8_lossy(&self.body).into_owned();
        let (number, rest) = body.split_once(';').unwrap_or((&body, ""));
        match number {
            "133" => self.mark(rest),
            "9" => self.nine(rest),
            "777" => self.rxvt(rest),
            "99" => self.kitty(rest),
            "7501" => self.status(rest),
            _ => {}
        }
    }

    fn mark(&mut self, body: &str) {
        self.said = true;
        let mut parts = body.split(';');
        match parts.next() {
            Some(letter @ ("A" | "B")) => {
                self.prompt = true;
                self.running = None;
                if letter == "A" {
                    self.heard.push(Heard::Prompt);
                }
            }
            Some("C") => {
                self.prompt = false;
                self.running = Some(Instant::now());
                self.heard.push(Heard::Command);
            }
            // An end with no start, as at the first prompt or an Enter
            // on nothing, is no command's.
            Some("D") => {
                if let Some(started) = self.running.take() {
                    self.heard.push(Heard::Ended(Ran {
                        code: parts.next().and_then(|code| code.parse().ok()),
                        took: started.elapsed(),
                    }));
                }
            }
            _ => {}
        }
    }

    /// OSC 777, rxvt's: `notify;title;body`.
    fn rxvt(&mut self, body: &str) {
        let mut parts = body.splitn(3, ';');
        if parts.next() == Some("notify") {
            let title = parts.next().unwrap_or_default();
            let body = parts.next().unwrap_or_default();
            self.notice(&joined(title, body));
        }
    }

    /// OSC 9: a notice in its words, as iTerm2's; ConEmu's `9;<number>;…`,
    /// as its progress, is none.
    fn nine(&mut self, body: &str) {
        let (first, _) = body.split_once(';').unwrap_or((body, ""));
        if first.is_empty() || first.bytes().all(|byte| byte.is_ascii_digit()) {
            return;
        }
        self.notice(body);
    }

    /// OSC 99, kitty's: `key=value:…;payload`. Its title and body may come
    /// apart, each `d=0` until the last; `e=1` says the payload is base64.
    fn kitty(&mut self, body: &str) {
        let (meta, payload) = body.split_once(';').unwrap_or((body, ""));
        let mut id = "";
        let mut done = true;
        let mut part = "title";
        let mut encoded = false;
        for pair in meta.split(':') {
            match pair.split_once('=') {
                Some(("i", value)) => id = value,
                Some(("d", value)) => done = value != "0",
                Some(("p", value)) => part = value,
                Some(("e", value)) => encoded = value == "1",
                _ => {}
            }
        }
        // A query, a close, an icon: no words of a notice.
        if !matches!(part, "title" | "body") {
            return;
        }
        let payload = match encoded {
            true => decoded(payload).unwrap_or_default(),
            false => payload.to_owned(),
        };
        let mut notice = match self.parts.take() {
            Some((kept, notice)) if kept == id => notice,
            _ => Notice::default(),
        };
        match part {
            "title" => notice.title.push_str(&payload),
            _ => notice.body.push_str(&payload),
        }
        if done {
            self.notice(&joined(&notice.title, &notice.body));
        } else {
            self.parts = Some((id.to_owned(), notice));
        }
    }

    /// OSC 7501: `key=value:…`, its `title` and `msg` in base64. `?`, the
    /// question whether the terminal reads it, has no answer yet.
    fn status(&mut self, body: &str) {
        let mut state = None;
        let mut progress = None;
        let mut msg = None;
        let mut title = None;
        for pair in body.split(':') {
            match pair.split_once('=') {
                Some(("state", value)) => {
                    state = Some(match value {
                        "idle" => State::Idle,
                        "working" => State::Working,
                        "done" => State::Done,
                        "blocked" => State::Blocked,
                        "error" => State::Error,
                        "clear" => State::Clear,
                        _ => return,
                    })
                }
                Some(("progress", value)) => {
                    progress = value.parse::<u8>().ok().filter(|done| *done <= 100)
                }
                Some(("msg", value)) => msg = decoded(value).map(|words| clean(&words)),
                Some(("title", value)) => title = decoded(value).map(|words| clean(&words)),
                _ => {}
            }
        }
        let Some(state) = state else { return };
        let words = [msg, title].into_iter().flatten().find(|w| !w.is_empty());
        self.heard.push(Heard::Status(Status {
            state,
            progress,
            words,
        }));
    }

    fn notice(&mut self, words: &str) {
        let words = clean(words);
        if !words.is_empty() {
            self.heard.push(Heard::Notice(words));
        }
    }
}

/// A title and a body as one line.
fn joined(title: &str, body: &str) -> String {
    match (title.trim(), body.trim()) {
        ("", body) => body.to_owned(),
        (title, "") => title.to_owned(),
        (title, body) => format!("{title}: {body}"),
    }
}

/// Base64 that is text.
fn decoded(value: &str) -> Option<String> {
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(value.trim())
        .ok()?;
    String::from_utf8(bytes).ok()
}

/// A stranger's words as one plain line: what does not show as itself cut
/// ([`banda_kernel::hidden`]), spaces made one, at most [`WORDS`]
/// characters.
fn clean(words: &str) -> String {
    let plain: String = (words.chars())
        .map(|char| {
            if banda_kernel::hidden(char) {
                ' '
            } else {
                char
            }
        })
        .collect();
    let line = plain.split_whitespace().collect::<Vec<_>>().join(" ");
    match line.char_indices().nth(WORDS) {
        Some((at, _)) => line[..at].to_owned(),
        None => line,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn heard(text: &str) -> Vec<Heard> {
        let mut marks = Marks::default();
        marks.read(text);
        marks.heard
    }

    #[test]
    fn a_prompt_then_a_command_that_ended_with_its_status() {
        let mut marks = Marks::default();
        marks.read("plain words");
        assert!(!marks.said);
        marks.read("\x1b]133;D;0\x07\x1b]133;A\x07$ \x1b]133;B\x07");
        assert!(marks.said && marks.prompt);
        assert_eq!(
            marks.heard,
            [Heard::Prompt],
            "an end with no start is no command's"
        );
        marks.heard.clear();
        marks.read("make\r\n\x1b]133;C\x1b\\building");
        assert!(!marks.prompt && marks.running.is_some());
        assert_eq!(marks.heard, [Heard::Command]);
        marks.heard.clear();
        marks.read("\x1b]133;D;2;aid=7\x07\x1b]133;A\x07$ ");
        assert!(marks.prompt && marks.running.is_none());
        assert!(matches!(
            marks.heard[..],
            [Heard::Ended(Ran { code: Some(2), .. }), Heard::Prompt]
        ));
    }

    #[test]
    fn a_sequence_cut_between_two_reads_is_read_whole() {
        let whole = "out\x1b]133;D;130\x07\x1b]9;build done\x1b\\";
        for cut in 1..whole.len() {
            let mut marks = Marks::default();
            marks.read("\x1b]133;C\x07");
            marks.heard.clear();
            let (one, two) = whole.split_at(cut);
            marks.read(one);
            marks.read(two);
            assert!(
                matches!(
                    &marks.heard[..],
                    [Heard::Ended(Ran { code: Some(130), .. }), Heard::Notice(words)]
                        if words == "build done"
                ),
                "cut at {cut}: {:?}",
                marks.heard
            );
        }
    }

    #[test]
    fn the_bell_rings_only_outside_a_sequence() {
        // A title and a hyperlink end with BEL: no bell.
        assert_eq!(heard("\x1b]0;title\x07\x1b]8;;http://x\x07link"), []);
        assert_eq!(heard("\x1bP+q\x07\x1b\\"), [], "a DCS holds no bell");
        assert_eq!(
            heard(&format!(
                "\x1b]1337;File={}\x07\x07",
                "x".repeat(LONGEST * 2)
            )),
            [Heard::Bell],
            "an OSC not read here is passed over, however long"
        );
        assert_eq!(heard("no match\x07"), [Heard::Bell]);
        assert_eq!(
            heard("\x1b\x07"),
            [Heard::Bell],
            "a lone ESC, then the bell"
        );
    }

    #[test]
    fn notices_of_iterm_rxvt_and_kitty_are_read_and_conemus_progress_is_not() {
        assert_eq!(
            heard("\x1b]9;Approve running cargo test?\x07"),
            [Heard::Notice("Approve running cargo test?".into())]
        );
        assert_eq!(heard("\x1b]9;4;1;50\x07"), []);
        assert_eq!(
            heard("\x1b]777;notify;Codex;Approve the edit\x07"),
            [Heard::Notice("Codex: Approve the edit".into())]
        );
        assert_eq!(
            heard("\x1b]99;i=1:d=0;Claude\x1b\\\x1b]99;i=1:p=body:e=1;V2FpdHMgZm9yIHlvdQ==\x1b\\"),
            [Heard::Notice("Claude: Waits for you".into())]
        );
        assert_eq!(
            heard(
                "\x1b]99;i=2:d=0;Build\x07\x1b]99;i=2:d=0:p=icon;x\x07\x1b]99;i=2:p=body;done\x07"
            ),
            [Heard::Notice("Build: done".into())],
            "an icon between its parts keeps its title"
        );
    }

    #[test]
    fn a_program_says_its_state_and_its_words_are_made_plain() {
        let msg = base64::engine::general_purpose::STANDARD.encode("Allow edit?\x1b[31m");
        assert_eq!(
            heard(&format!(
                "\x1b]7501;state=blocked:kind=permission:msg={msg}\x07"
            )),
            [Heard::Status(Status {
                state: State::Blocked,
                progress: None,
                words: Some("Allow edit? [31m".into()),
            })]
        );
        assert_eq!(
            heard("\x1b]7501;state=working:progress=42\x07\x1b]7501;?\x07\x1b]7501;state=odd\x07"),
            [Heard::Status(Status {
                state: State::Working,
                progress: Some(42),
                words: None,
            })]
        );
    }

    #[test]
    fn a_sequence_too_long_is_dropped_and_what_follows_is_read() {
        let long = format!("\x1b]9;{}\x07", "x".repeat(LONGEST + 10));
        assert_eq!(heard(&format!("{long}\x1b]133;A\x07")), [Heard::Prompt]);
        assert_eq!(
            heard("\x1b]9;a\u{202E}b\x07"),
            [Heard::Notice("a b".into())],
            "what turns the text is cut"
        );
        let words = "y".repeat(WORDS + 10);
        assert_eq!(
            heard(&format!("\x1b]9;{words}\x07")),
            [Heard::Notice("y".repeat(WORDS))]
        );
    }
}
