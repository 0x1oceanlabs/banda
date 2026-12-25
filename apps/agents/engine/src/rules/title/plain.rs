//! A message as it reads, without markdown's marks: where a list says
//! it, as a Task's title and what it was last asked, nothing draws them.

use pulldown_cmark::{CodeBlockKind, Event, Options, Parser, Tag, TagEnd};
use std::ops::Range;

/// How much of a text is read, in characters: a title and a line of a
/// list are far shorter, also where links' addresses go.
const READ: usize = 1000;

/// The start of `text` without the marks markdown draws it by: those of
/// bold, struck and code words, a link's or a picture's address, a
/// heading's and a quote's marks, a code block's fences, and the mark of
/// a list that starts the text. All else is as it is written, also one
/// star and what may be a name's or a pattern's ([`styles`]). A text of
/// marks alone is kept whole.
pub fn text(text: &str) -> String {
    let read: String = text.trim().chars().take(READ).collect();
    let mut cuts = marks(&read);
    cuts.sort_by_key(|cut| cut.start);
    let mut plain = String::new();
    let mut from = 0;
    for cut in cuts {
        // One mark may stand in another's, as a fence in a quote.
        plain.push_str(read.get(from..cut.start).unwrap_or_default());
        from = from.max(cut.end);
    }
    plain.push_str(&read[from..]);
    let plain = plain.trim();
    if plain.is_empty() { &read } else { plain }.to_owned()
}

/// Where the marks to cut are in `read`, in no order.
fn marks(read: &str) -> Vec<Range<usize>> {
    let mut cuts: Vec<Range<usize>> = Vec::new();
    // Where what came before ends: as a link closes, its words, and as a
    // code block does, its code.
    let mut last = 0;
    // How many quotes it is in.
    let mut deep = 0;
    let parsed = Parser::new_ext(read, Options::ENABLE_STRIKETHROUGH);
    for (event, Range { start, end }) in parsed.into_offset_iter() {
        let own = &read[start..end];
        // A run of `mark` it starts with, how long it is.
        let run = |mark: char| own.len() - own.trim_start_matches(mark).len();
        // A link's `[`, or a picture's `![`.
        let opened = start + if own.starts_with('!') { 2 } else { 1 };
        let before = std::mem::replace(&mut last, end);
        // Right after a name or a call, and not after another link, it is
        // code: `list[name](event)`.
        let called = read[..start]
            .ends_with(|c: char| c.is_ascii_alphanumeric() || ")]}".contains(c))
            && !cuts.iter().any(|cut| cut.end == start);
        match event {
            Event::Start(Tag::Strong | Tag::Strikethrough) if styles(read, start, own) => {
                cuts.extend([start..start + 2, end - 2..end]);
            }
            Event::Code(_) if !called => {
                cuts.extend([start..start + run('`'), end - run('`')..end])
            }
            Event::Start(Tag::Link { .. } | Tag::Image { .. }) => last = opened,
            Event::End(TagEnd::Link | TagEnd::Image)
                if !called && read[before..end].starts_with("](") =>
            {
                cuts.extend([start..opened, before..end]);
            }
            // One underlined may start with a `#` of its words: `#586`.
            Event::Start(Tag::Heading { .. })
                if own[run('#')..].starts_with(char::is_whitespace) =>
            {
                cuts.push(start..start + run('#'));
            }
            Event::Start(Tag::BlockQuote(_)) => {
                deep += 1;
                let mut line = start;
                for own in own.split_inclusive('\n') {
                    // It starts at its own mark, each next line at the first.
                    let marks = if line == start { 1 } else { deep };
                    cuts.extend(quoted(own, marks).map(|long| line..line + long));
                    line += own.len();
                }
            }
            Event::End(TagEnd::BlockQuote(_)) => deep -= 1,
            Event::Start(Tag::CodeBlock(CodeBlockKind::Fenced(language))) => {
                let first = own.find('\n').map_or(own.len(), |at| at + 1);
                // A language is a word: more is of the text.
                let fence = if language.contains(char::is_whitespace) {
                    run('`').max(run('~'))
                } else {
                    first
                };
                cuts.push(start..start + fence);
                last = start + first;
            }
            // Its closing fence; empty where the code goes on to the end.
            Event::End(TagEnd::CodeBlock) => cuts.push(before..end),
            Event::Start(Tag::Item) if start == 0 && own.starts_with(['-', '*', '+']) => {
                cuts.push(0..1);
            }
            _ => {}
        }
    }
    cuts
}

/// How long the marks of `deep` quotes are that `line` starts with, each
/// with a space after it; none where it has fewer.
fn quoted(line: &str, deep: usize) -> Option<usize> {
    let mut rest = line;
    for _ in 0..deep {
        rest = rest.trim_start_matches(' ').strip_prefix('>')?;
        // `>=` is of the text.
        if rest.starts_with(|c| !" \t\r\n>".contains(c)) {
            return None;
        }
        rest = rest.strip_prefix(' ').unwrap_or(rest);
    }
    Some(line.len() - rest.len())
}

/// Whether `own`, at `start` in `read`, is bold or struck words, and not
/// a name or a pattern with such marks in it: `__init__.py`, `2**3**4`,
/// `src/**/*.rs`, `~a~`. Those are ASCII: Chinese has no spaces between
/// its words, bold or not.
fn styles(read: &str, start: usize, own: &str) -> bool {
    let joined = |c: char| c.is_ascii_alphanumeric() || c == '/';
    (own.starts_with("**") || own.starts_with("~~"))
        && !read[..start].ends_with(|c| joined(c) || ".\\])}".contains(c))
        && !read[start + own.len()..].starts_with(joined)
        && !own.trim_end_matches(['*', '~']).ends_with('/')
}

#[cfg(test)]
mod tests {
    use super::text;

    /// Each text as it reads, all that read wrong said at once.
    fn read(cases: &[(&str, &str)]) {
        let wrong: Vec<_> = cases
            .iter()
            .map(|(written, reads)| (*written, text(written), *reads))
            .filter(|(_, read, reads)| read != reads)
            .collect();
        assert!(wrong.is_empty(), "{wrong:#?}");
    }

    #[test]
    fn the_marks_around_words_go_and_their_words_stay() {
        read(&[
            ("Call 7 is done: **part-7.rs**", "Call 7 is done: part-7.rs"),
            (
                "~~старе~~ «**нове**», ***обидва***.",
                "старе «нове», *обидва*.",
            ),
            ("**all ~~of~~ `it`**", "all of it"),
            (
                "**✅ Done**, **/clear** and **#586**",
                "✅ Done, /clear and #586",
            ),
            (
                "修复**登录**问题，请看[文档](https://x.org/a)吧",
                "修复登录问题，请看文档吧",
            ),
            ("[![CI](a.svg)](b)[![npm](c.svg)](d)[#1](u)", "CInpm#1"),
            ("pass **kwargs and **args**", "pass **kwargs and args"),
            ("Run `rm *.txt **` and ``a`b``", "Run rm *.txt ** and a`b"),
            ("it`s broken\n\nrun `foo`", "it`s broken\n\nrun foo"),
            (
                "See [the `plan`](docs/plan.md) and ![a bar](/shots/bar.png)",
                "See the plan and a bar",
            ),
            ("[a](https://x.org/X_(y)), **[b](a/(c)/d.ts)**", "a, b"),
            (
                "[[WIP] fix](https://x.org/1) and [!note](u)",
                "[WIP] fix and !note",
            ),
        ]);
    }

    #[test]
    fn the_marks_of_blocks_go_and_code_says_what_it_says() {
        read(&[
            ("# Goal\nShip it\n## How", "Goal\nShip it\n How"),
            ("> one\n>\n> > two\n\nwhy?", "one\n\ntwo\n\nwhy?"),
            ("- one\n- two", "one\n- two"),
            ("- Fix login\n  - on mobile", "Fix login\n  - on mobile"),
            ("1. one\n2. two", "1. one\n2. two"),
            (
                "Fix:\n```py\n# *a* `b`\n> out\n```\nnow",
                "Fix:\n# *a* `b`\n> out\n\nnow",
            ),
            ("> ```rs\n> let x;\n> ```\n\nwhy?", "let x;\n\n\nwhy?"),
            ("```fix``` please\nnow", "fix please\nnow"),
            ("```\nerror: x\n``` why?", "error: x\n``` why?"),
            ("```error: foo\nbar\n```", "error: foo\nbar"),
            ("a\n````\n```\n````\n\n    b", "a\n```\n\n\n    b"),
            ("a\n```\n```", "a"),
            (
                "> ```\n> >>> import a\n>     x\n> ```",
                ">>> import a\n    x",
            ),
            ("see\n> a\n    b\n>= 5", "see\na\n    b\n>= 5"),
            ("#586 is broken\n---\nlog", "#586 is broken\n---\nlog"),
        ]);
    }

    #[test]
    fn what_may_be_a_name_or_a_pattern_stays() {
        for written in [
            "rm *.txt a*, rm *test* and *tmp*",
            "cp src/*.rs lib/*.rs",
            "src/**/*.rs lib/**/*.rs, docs/**",
            "**/*.js,**/*.ts",
            "2 * 3 ** 4, 2*3*4, 2**3**4, x[0]*y*z",
            "COUNT(*) and SUM(*)",
            "grep '.*foo.*' and /*x*/",
            "Fix #586, #5",
            "tests/__init__.py and a_b and _x_",
            "~/code, ~5 and ~a~",
            r"C:\.cache\_x, \\_srv\x and del C:\logs\*.txt",
            r"\*not\* s/\[a\]/b/",
            "Vec<T> & <b>x</b>, &nbsp; and &amp;lt;",
            "handlers[name](event), get()[name](event)",
            "list[0], [ ] and [x] (y)",
            "use gql`query { a }`",
            "[WIP]: refactor\n\nplease",
            "hello! [not] a link, <https://x.org>",
            "****",
            "**",
            "```",
            "",
        ] {
            assert_eq!(text(written), written);
        }
    }

    #[test]
    fn a_long_text_is_read_by_its_start() {
        assert_eq!(text(&"**".repeat(100_000)).len(), super::READ);
        assert!(text(&"[`*я".repeat(100_000)).chars().count() <= super::READ);
        assert!(text(&"> ".repeat(100_000)).len() <= super::READ);
    }
}
