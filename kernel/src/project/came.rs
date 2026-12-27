//! The instructions a Project came with, from a file or from a machine
//! outside the network: another may have written them, so its Agents read
//! them only once its Person, shown them, says so (ADR 0165, decision 5).

use super::{Manifest, Project};
use crate::kernel::Entry;
use crate::projects::Own;
use crate::{Kernel, Refusal};

impl Manifest {
    /// The words it came with, to be its Agents' or to wait: those its
    /// Agents read where it was, or that waited there.
    pub(crate) fn came_with(&self) -> &str {
        match self.instructions.is_empty() {
            true => &self.instructions_waiting,
            false => &self.instructions,
        }
    }

    /// The words it came with, as a Person is shown them and then agrees to
    /// them: with nothing that does not show ([`crate::hidden`]) but the
    /// ends of its lines, its tabs, and one joiner after a letter or an
    /// emoji that it shapes ([`shapes`]).
    pub(crate) fn words_to_show(&self) -> String {
        let mut words = String::new();
        for c in self.came_with().replace("\r\n", "\n").chars() {
            match c {
                '\r' | '\u{2028}' | '\u{2029}' => words.push('\n'),
                '\n' | '\t' => words.push(c),
                c if !crate::hidden(c) || shapes(words.chars().next_back(), c) => words.push(c),
                _ => {}
            }
        }
        words.trim().to_owned()
    }

    /// The words it came with wait for its Person.
    pub(crate) fn words_wait(&mut self) -> Result<(), Refusal> {
        self.instructions_waiting = Project::words_of(&self.words_to_show())?.to_owned();
        self.instructions.clear();
        Ok(())
    }

    /// `words` are its Agents' now: those that waited go.
    pub(crate) fn say_words(&mut self, words: &str) {
        self.instructions = words.to_owned();
        self.instructions_waiting.clear();
    }

    /// The words that wait are its Agents' from now, where they are those
    /// its Person was `shown` and agreed to: any others wait on.
    pub(crate) fn use_words(&mut self, shown: Option<&str>) {
        if shown == Some(&*self.instructions_waiting) && shown != Some("") {
            self.instructions = std::mem::take(&mut self.instructions_waiting);
        }
    }
}

/// Whether `c`, of no width, shapes what it stands `after`: a joiner in
/// Persian or in an Indic script, or what makes one emoji of several. Two
/// in a row, or one in ASCII, shape nothing, and may hide what they spell.
fn shapes(after: Option<char>, c: char) -> bool {
    (after, c) == (Some('\u{FE0F}'), '\u{200D}')
        || matches!(c, '\u{200C}' | '\u{200D}' | '\u{FE0E}' | '\u{FE0F}')
            && after.is_some_and(|after| !after.is_ascii() && !crate::hidden(after))
}

impl Kernel {
    /// Refuses all but a Person the words of `entry`, to read or to write
    /// over, while they wait for theirs.
    pub(crate) fn words_to_agree(&self, ask: &Own<'_>, entry: &Entry) -> Result<(), Refusal> {
        if entry.summary().instructions_wait {
            self.persons(ask, "agrees to the instructions this Project came with")?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What shapes a word or an emoji comes along; what hides does not.
    #[test]
    fn the_words_shown_are_as_they_were_but_for_what_hides() {
        let shown = |words: &str| {
            let by = crate::Participant::Person(crate::PersonId::new());
            let came = serde_json::json!({
                "id": crate::ProjectId::new(), "name": "Shop", "author": by, "created_at": 1,
                "command": crate::CommandId::new(), "instructions": words,
            });
            let came: Manifest = serde_json::from_value(came).unwrap();
            came.words_to_show()
        };
        for same in [
            "می\u{200C}خواهم",
            "ക്\u{200D}ഷ",
            "\u{2764}\u{FE0F}\u{200D}\u{1F525} \u{1F468}\u{200D}\u{1F467}",
            "one\n\ttwo",
        ] {
            assert_eq!(shown(same), same);
        }
        assert_eq!(
            shown("one\r\ntwo\rthree\u{2028}four"),
            "one\ntwo\nthree\nfour"
        );
        assert_eq!(
            shown("push\u{200D}\u{200B} é\u{200D}\u{200C}\u{200D}t"),
            "push é\u{200D}t"
        );
        assert_eq!(shown("\u{1F3F4}\u{E0067}\u{E007F}\u{202E}"), "\u{1F3F4}");
    }
}
