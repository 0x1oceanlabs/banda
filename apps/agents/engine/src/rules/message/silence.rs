//! How an Agent leaves its Person no word (#5390). A Harness ends each
//! turn with a reply, and asked for none it says that nothing is needed.
//! So a turn no Person opened and no Task waits on is offered one word,
//! which as a whole reply is none: Banda neither shows nor keeps it.

use crate::model::Opener;

/// The word.
const WORD: &str = "SILENT";

/// What it says where its reader is owed a reply after all, some below what
/// the turn showed them.
pub const IN_WORDS: &str = "Nothing more to report.";

/// What goes last in the prompt of a turn that [`may`] end so.
pub const OFFER: &str = "Where this leaves nothing your Person or another Task needs to read, reply \
     with the one word SILENT and nothing else: Banda shows no reply then.";

/// What takes the offer back, last in what its Person writes into such a
/// turn: from then on they wait for a reply.
pub const TAKEN_BACK: &str = "Your Person wrote this just now: reply to them in words.";

/// Whether a turn may end with no word: Banda opened it to tell its Agent
/// news, another Task's Agent did and waits for no reply, or its own Agent
/// went on by itself, as a command it left running ended.
pub fn may(opener: Opener) -> bool {
    matches!(opener, Opener::Told | Opener::ByItself) || Opener::NO_REPLY.contains(&opener)
}

/// Whether `reply`, all of it, is the word: as it is, or marked, quoted or
/// ended as a sentence.
pub fn is(reply: &str) -> bool {
    bare(reply) == WORD
}

/// Whether `reply`, all that was said so far, may still become the word.
pub fn may_become(reply: &str) -> bool {
    WORD.starts_with(bare(reply))
}

/// Whether `reply`, all that was said so far, is the word or its beginning.
pub fn begun(reply: &str) -> bool {
    !bare(reply).is_empty() && may_become(reply)
}

fn bare(reply: &str) -> &str {
    reply.trim_matches(|c: char| !c.is_alphanumeric())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_one_word_alone_is_silence() {
        assert!(OFFER.contains(&format!("word {WORD} ")));
        for said in ["SILENT", " SILENT\n", "**SILENT**", "`SILENT`", "SILENT."] {
            assert!(is(said) && may_become(said), "{said}");
        }
        for so_far in ["", "\n", "**", "S", "SILEN"] {
            assert!(!is(so_far) && may_become(so_far), "{so_far}");
        }
        for said in [
            "Silent",
            "SILENT: no news.",
            "Sold out.",
            "SILENTLY",
            "I. SILENT",
        ] {
            assert!(!is(said) && !may_become(said), "{said}");
        }
        // Words with no letter are a reply still, once they end.
        assert!(!is("👍"));
    }

    #[test]
    fn a_turn_someone_waits_on_is_never_silent() {
        let all = [
            Opener::Person,
            Opener::Retry,
            Opener::Requeue,
            Opener::ByItself,
            Opener::Asked,
            Opener::Answered,
            Opener::Tell,
            Opener::Told,
        ];
        let silent: Vec<_> = all.into_iter().filter(|&opener| may(opener)).collect();
        let none_waits = [Opener::ByItself, Opener::Answered, Opener::Tell];
        assert_eq!(silent, [&none_waits[..], &[Opener::Told]].concat());
    }
}
