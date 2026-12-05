//! What a shell's marks say (OSC 133), as the terminal reads what its
//! program prints (#1833): where a prompt stands, and when a command ran
//! and ended, with its status. Banda's shell integration writes them
//! ([`crate::shell`]); a shell that writes its own is read alike. Only
//! the mark's letter and a command's status are read: the rest of what a
//! mark carries is left as it is, for the screen.

use std::time::{Duration, Instant};

/// How a mark starts.
const START: &str = "\x1b]133;";
/// The most a mark may hold: one longer is no mark of a shell's.
const LONGEST: usize = 256;

/// What the marks said so far.
#[derive(Debug, Default)]
pub struct Marks {
    /// The start of a mark the last read cut, read with the next.
    rest: String,
    /// A mark came.
    pub said: bool,
    /// The shell stands at its prompt: a prompt started, and no command
    /// since.
    pub prompt: bool,
    /// When the command that runs now started.
    pub running: Option<Instant>,
    /// The last command that ended: its status, and how long it ran.
    pub last: Option<Ran>,
}

/// A command that ran to its end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ran {
    /// Its status, when the shell said it.
    pub code: Option<i32>,
    pub took: Duration,
}

impl Marks {
    /// Reads the marks in `text`, what the program printed next; a mark
    /// cut at its end is read with what comes after.
    pub fn read(&mut self, text: &str) {
        let joined;
        let text = if self.rest.is_empty() {
            text
        } else {
            joined = std::mem::take(&mut self.rest) + text;
            &joined
        };
        let mut from = 0;
        while let Some(at) = text[from..].find(START) {
            let body = from + at + START.len();
            let Some((len, end)) = ended(&text[body..]) else {
                if text.len() - body <= LONGEST {
                    self.rest = text[from + at..].to_owned();
                }
                return;
            };
            if len <= LONGEST {
                self.mark(&text[body..body + len]);
            }
            from = body + len + end;
        }
        // A mark's start cut at the end, as `ESC ] 1`: in its last few
        // bytes only.
        let mut last = text.len().saturating_sub(START.len()).max(from);
        while !text.is_char_boundary(last) {
            last += 1;
        }
        let tail = &text[last..];
        if let Some(at) = tail.rfind('\x1b')
            && START.starts_with(&tail[at..])
        {
            self.rest = tail[at..].to_owned();
        }
    }

    fn mark(&mut self, body: &str) {
        self.said = true;
        let mut parts = body.split(';');
        match parts.next() {
            Some("A" | "B") => {
                self.prompt = true;
                self.running = None;
            }
            Some("C") => {
                self.prompt = false;
                self.running = Some(Instant::now());
            }
            // An end with no start, as at the first prompt or an Enter
            // on nothing, is no command's.
            Some("D") => {
                if let Some(started) = self.running.take() {
                    self.last = Some(Ran {
                        code: parts.next().and_then(|code| code.parse().ok()),
                        took: started.elapsed(),
                    });
                }
            }
            _ => {}
        }
    }
}

/// Where a mark's body ends in `text`, and how long its end is: BEL, or
/// ESC `\`. Looked for no further than a mark may be long: past that the
/// body is said to end there, too long to be read.
fn ended(text: &str) -> Option<(usize, usize)> {
    let Some(at) = (text.bytes().take(LONGEST + 2)).position(|byte| byte == 0x07 || byte == 0x1b)
    else {
        return (text.len() > LONGEST + 1).then_some((LONGEST + 1, 0));
    };
    match &text[at..] {
        rest if rest.starts_with('\x07') => Some((at, 1)),
        rest if rest.starts_with("\x1b\\") => Some((at, 2)),
        // ESC alone at the end: its `\` may come next.
        "\x1b" => None,
        // Another sequence cut this one short.
        _ => Some((at, 0)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_prompt_then_a_command_that_ended_with_its_status() {
        let mut marks = Marks::default();
        marks.read("plain words");
        assert!(!marks.said);
        marks.read("\x1b]133;D;0\x07\x1b]133;A\x07$ \x1b]133;B\x07");
        assert!(marks.said && marks.prompt);
        assert_eq!(marks.last, None, "an end with no start is no command's");
        marks.read("make\r\n\x1b]133;C\x1b\\building");
        assert!(!marks.prompt && marks.running.is_some());
        marks.read("\x1b]133;D;2;aid=7\x07\x1b]133;A\x07$ ");
        assert!(marks.prompt && marks.running.is_none());
        assert_eq!(marks.last.map(|ran| ran.code), Some(Some(2)));
    }

    #[test]
    fn a_mark_cut_between_two_reads_is_read_whole() {
        for cut in 1.."\x1b]133;D;130\x07".len() {
            let mut marks = Marks::default();
            marks.read("\x1b]133;C\x07");
            let whole = "out\x1b]133;D;130\x07";
            let (one, two) = whole.split_at(3 + cut.min(whole.len() - 3));
            marks.read(one);
            marks.read(two);
            assert_eq!(
                marks.last.and_then(|ran| ran.code),
                Some(130),
                "cut at {cut}"
            );
        }
    }

    #[test]
    fn other_sequences_and_a_mark_never_ended_are_left_alone() {
        let mut marks = Marks::default();
        marks.read("\x1b]0;title\x07\x1b]1337;x\x07\x1b[31mred");
        assert!(!marks.said);
        marks.read("\x1b]133;");
        marks.read(&"x".repeat(LONGEST + 10));
        marks.read("\x07\x1b]133;A\x07");
        assert!(marks.prompt);
    }
}
