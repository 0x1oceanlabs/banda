//! What a Thread keeps of what a Harness says: a tool's content within
//! bounds, what a command prints, and a reply's pieces gathered into items.

use crate::model::{Body, Fact, ItemId, SubagentId, ToolContent, TurnId};
use crate::rules::message::silence;

/// The most of one command's output, one text or one diff (its texts
/// before and after together) a Thread keeps, in bytes. The Thread keeps
/// everything the Harness says; only a runaway command reaches this.
const KEPT: usize = 4 * 1024 * 1024;

/// The start of `text` that fits in `room` bytes, ending where a character
/// ends.
pub(crate) fn fit(text: &str, room: usize) -> &str {
    if text.len() <= room {
        return text;
    }
    let mut end = room;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    &text[..end]
}

/// A tool call's content as a Thread keeps it: a long text is cut, and a
/// diff too large to keep says so instead.
pub fn bound(content: Vec<ToolContent>) -> Vec<ToolContent> {
    content
        .into_iter()
        .map(|shown| match shown {
            ToolContent::Text { text } if text.len() > KEPT => ToolContent::Text {
                text: format!("{}…", fit(&text, KEPT)),
            },
            ToolContent::Diff { path, old, new }
                if old.as_ref().map_or(0, String::len) + new.len() > KEPT =>
            {
                ToolContent::Text {
                    text: format!("{path} changed too much to show here."),
                }
            }
            shown => shown,
        })
        .collect()
}

/// One command's output on its way into the Thread: what it printed that
/// is not written yet, within what the Thread keeps.
#[derive(Debug, Default)]
pub struct Printed {
    /// What the Thread holds of it already.
    kept: usize,
    waiting: String,
    /// It printed more than the Thread keeps; `told` once the Thread knows.
    cut: bool,
    told: bool,
}

impl Printed {
    /// Adds what the command printed since.
    pub fn add(&mut self, text: &str) {
        let fits = fit(text, KEPT - self.kept - self.waiting.len());
        self.waiting.push_str(fits);
        self.cut |= fits.len() < text.len();
    }

    /// What to write now, and whether the Thread keeps no more after it;
    /// none when there is nothing new.
    pub fn take(&mut self) -> Option<(String, bool)> {
        if self.waiting.is_empty() && self.cut == self.told {
            return None;
        }
        let text = std::mem::take(&mut self.waiting);
        self.kept += text.len();
        self.told = self.cut;
        Some((text, self.cut))
    }
}

/// The two kinds of text an Agent sends in pieces.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Text {
    Reply,
    Thought,
}

impl Text {
    pub fn body(self, text: String) -> Body {
        match self {
            Text::Reply => Body::Message {
                text,
                images: Vec::new(),
                answers: false,
                tells: false,
                from: None,
                question: None,
                replies: None,
                draft: None,
                reactions: Vec::new(),
                edited_by: Vec::new(),
                points: None,
            },
            Text::Thought => Body::Thought { text },
        }
    }

    /// The fact of a piece of it, of the lane of `sub` when one says it.
    pub fn grew(self, item: ItemId, turn: TurnId, text: String, sub: Option<SubagentId>) -> Fact {
        match self {
            Text::Reply => Fact::ReplyGrew {
                item,
                turn,
                text,
                sub,
                points: None,
            },
            Text::Thought => Fact::ThoughtGrew {
                item,
                turn,
                text,
                sub,
            },
        }
    }
}

/// Text that arrives in pieces: pieces of one kind in a row make one item,
/// and they are written in batches. Where they may be silent, a reply
/// that is the one word for that (`rules::message::silence`) is never given out.
#[derive(Default)]
pub struct Pieces {
    open: Option<Piece>,
    /// Whether the open item was given out in part.
    begun: bool,
    may_be_silent: bool,
    /// Whether the last reply that ended was silence.
    silent: bool,
}

/// Text of one item not yet written.
#[derive(Debug, PartialEq)]
pub struct Piece {
    pub item: ItemId,
    pub kind: Text,
    pub text: String,
}

impl Pieces {
    pub fn new(may_be_silent: bool) -> Pieces {
        Pieces {
            may_be_silent,
            ..Pieces::default()
        }
    }

    /// Adds text. Text of another kind ends the open item, which comes back
    /// with whatever of it is not yet written. `fresh` names the item that
    /// text of a new kind starts.
    pub fn add(&mut self, kind: Text, text: &str, fresh: ItemId) -> Option<Piece> {
        if let Some(open) = &mut self.open
            && open.kind == kind
        {
            open.text.push_str(text);
            return None;
        }
        let ended = self.close();
        self.open = Some(Piece {
            item: fresh,
            kind,
            text: text.to_owned(),
        });
        ended
    }

    /// The text not yet written, unless it may still become silence. The
    /// item stays open for more.
    pub fn take(&mut self) -> Option<Piece> {
        if self.may_become_silence() {
            return None;
        }
        let open = self.open.as_mut()?;
        if open.text.is_empty() {
            return None;
        }
        self.begun = true;
        Some(Piece {
            item: open.item,
            kind: open.kind,
            text: std::mem::take(&mut open.text),
        })
    }

    /// Ends the open item: what of it is not yet written. Of silence it is
    /// the item with no text.
    pub fn close(&mut self) -> Option<Piece> {
        let silent = self.whole().is_some_and(silence::is);
        let begun = std::mem::take(&mut self.begun);
        let mut ended = self.open.take()?;
        // A blank one after it says nothing either.
        if ended.kind == Text::Reply && (begun || !ended.text.trim().is_empty()) {
            self.silent = silent;
        }
        if silent {
            ended.text.clear();
        }
        Some(ended).filter(|ended| silent || !ended.text.is_empty())
    }

    /// Whether the last reply that ended was silence.
    pub fn silent(&self) -> bool {
        self.silent
    }

    /// A message came into the turn: what ended before it answers it no more.
    pub fn steered(&mut self) {
        self.silent = false;
    }

    /// Whether the open reply, none of it given out, may still be silence.
    fn may_become_silence(&self) -> bool {
        self.whole().is_some_and(silence::may_become)
    }

    /// Whether the open reply is that word begun and not yet all of it, or
    /// goes on as it with `next`.
    pub fn midst_of_silence(&self, next: &str) -> bool {
        self.whole().is_some_and(|whole| {
            let goes_on = silence::may_become(&format!("{whole}{next}"));
            silence::begun(whole) && goes_on && (!next.is_empty() || !silence::is(whole))
        })
    }

    /// The open reply, where none of it was given out and it may be
    /// silence.
    fn whole(&self) -> Option<&str> {
        let open = self.open.as_ref()?;
        let whole = self.may_be_silent && !self.begun && open.kind == Text::Reply;
        whole.then_some(open.text.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What is given out of a reply said in `parts`, each batch written as
    /// it comes, and its end.
    fn given(may_be_silent: bool, kind: Text, parts: &[&str]) -> Vec<String> {
        let mut pieces = Pieces::new(may_be_silent);
        let mut out = Vec::new();
        for part in parts {
            out.extend(pieces.add(kind, part, ItemId::new()));
            out.extend(pieces.take());
        }
        out.extend(pieces.close());
        out.into_iter().map(|piece| piece.text).collect()
    }

    #[test]
    fn a_reply_that_is_the_one_word_for_silence_is_never_given_out() {
        let reply = |parts: &[&str]| given(true, Text::Reply, parts);
        assert_eq!(reply(&["SILENT"]), [""]);
        assert_eq!(reply(&["\n", "SIL", "ENT", "\n"]), [""]);
        // Longer words come out whole, as soon as they are others.
        assert_eq!(reply(&["S", "ILENTLY, ", "yes"]), ["SILENTLY, ", "yes"]);
        assert_eq!(
            reply(&["Sold out", ".", " SILENT"]),
            ["Sold out", ".", " SILENT"]
        );
        // Cut short, it is what was said.
        assert_eq!(reply(&["SIL"]), ["SIL"]);
        assert_eq!(reply(&["\u{1f44d}"]), ["\u{1f44d}"]);
        // A thought is none, nor is a reply its Person or a Task waits on.
        assert_eq!(given(true, Text::Thought, &["SILENT"]), ["SILENT"]);
        assert_eq!(given(false, Text::Reply, &["SIL", "ENT"]), ["SIL", "ENT"]);
    }

    /// What its Person writes into the turn ends the reply before it, but
    /// not in the middle of the word.
    #[test]
    fn only_a_word_begun_is_the_midst_of_silence() {
        let midst = |said: &str, next: &str| {
            let mut pieces = Pieces::new(true);
            pieces.add(Text::Reply, said, ItemId::new());
            pieces.midst_of_silence(next)
        };
        assert!(midst("SIL", "ENT") && midst("\nSIL", ""));
        assert!(midst("SILENT", ".") && !midst("SILENT", "Sure") && !midst("Sold out", "."));
        assert!(
            !midst("SILENT", ""),
            "it is said: what comes next is another"
        );
        // Nor a reply that only starts as it does, or says nothing yet.
        assert!(!midst("S", "ure") && !midst("\n", "Sure"));
    }

    #[test]
    fn silence_is_asked_of_each_reply_anew() {
        let mut pieces = Pieces::new(true);
        let text = |piece: Option<Piece>| piece.map(|piece| piece.text);
        assert_eq!(pieces.add(Text::Reply, "I look.", ItemId::new()), None);
        assert_eq!(text(pieces.take()).as_deref(), Some("I look."));
        assert_eq!(pieces.close(), None);
        assert!(!pieces.silent());
        assert_eq!(pieces.add(Text::Reply, "SILENT", ItemId::new()), None);
        assert_eq!(text(pieces.take()), None);
        assert_eq!(text(pieces.close()).as_deref(), Some(""));
        // A thought after it says nothing either; a word does.
        pieces.add(Text::Thought, "Done.", ItemId::new());
        pieces.close();
        assert!(pieces.silent());
        pieces.add(Text::Reply, "One more thing.", ItemId::new());
        pieces.close();
        assert!(!pieces.silent());
        // Nor is one said before a message that came into the turn an answer.
        pieces.add(Text::Reply, "SILENT", ItemId::new());
        pieces.close();
        pieces.steered();
        assert!(!pieces.silent());
    }

    #[test]
    fn a_thread_keeps_tool_content_within_bounds() {
        assert_eq!(fit("héllo", 2), "h", "never half a character");
        assert_eq!(fit("hello", 9), "hello");
        let big = "x".repeat(KEPT);
        let content = bound(vec![
            ToolContent::Diff {
                path: "a.rs".into(),
                old: Some("a".into()),
                new: big,
            },
            ToolContent::Text { text: "ok".into() },
        ]);
        assert_eq!(
            content,
            [
                ToolContent::Text {
                    text: "a.rs changed too much to show here.".into()
                },
                ToolContent::Text { text: "ok".into() },
            ]
        );
    }

    #[test]
    fn a_thread_keeps_a_commands_output_up_to_a_runaway() {
        let mut printed = Printed::default();
        assert_eq!(printed.take(), None);
        printed.add("one\n");
        printed.add("two\n");
        assert_eq!(printed.take(), Some(("one\ntwo\n".into(), false)));
        assert_eq!(printed.take(), None, "written once");

        printed.add(&"x".repeat(KEPT));
        let (text, cut) = printed.take().expect("the rest that fits");
        assert_eq!((text.len(), cut), (KEPT - 8, true));
        printed.add("more");
        assert_eq!(printed.take(), None, "nothing past the limit");

        let mut exact = Printed::default();
        exact.add(&"x".repeat(KEPT));
        assert_eq!(exact.take().map(|(_, cut)| cut), Some(false));
        exact.add("more");
        assert_eq!(exact.take(), Some((String::new(), true)), "told it is cut");
    }

    #[test]
    fn pieces_of_one_kind_make_one_item_and_another_kind_ends_it() {
        let (reply, thought) = (ItemId::new(), ItemId::new());
        let mut pieces = Pieces::default();
        assert_eq!(pieces.add(Text::Reply, "Hel", reply), None);
        assert_eq!(pieces.add(Text::Reply, "lo", ItemId::new()), None);
        assert_eq!(pieces.take().unwrap().text, "Hello");
        assert_eq!(pieces.take(), None, "nothing new to write");
        pieces.add(Text::Reply, "!", ItemId::new());
        assert_eq!(
            pieces.take().unwrap().item,
            reply,
            "the reply goes on in the same item"
        );

        pieces.add(Text::Reply, " Bye", ItemId::new());
        let ended = pieces.add(Text::Thought, "hmm", thought).unwrap();
        assert_eq!((ended.item, ended.text.as_str()), (reply, " Bye"));
        assert_eq!(pieces.close().unwrap().item, thought);
        assert_eq!(pieces.close(), None);
    }
}
