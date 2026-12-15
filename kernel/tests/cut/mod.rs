//! Code without its tests, as every check of the shape reads Rust: the
//! one cutter, which each crate's check takes in by `#[path]` (card 5 of
//! the server-side review, 2026-12-12). Its own cases are in
//! `kernel/tests/architecture.rs`. Each crate takes what it reads with,
//! so what one leaves is no dead code.
#![allow(dead_code)]

/// The lines of `code` without its tests: each item under `#[cfg(test)]`
/// or `#[cfg(all(test, …))]`, a test module or a function, method, field
/// or statement only a test has, is cut to its end. That is the brace
/// that closes its first, or, when it opens none, its `;` outside any
/// bracket (or its `,`, but in a signature: a `fn`'s, an `impl`'s, its
/// `where`), or the brace of the block around it, which it leaves.
/// What follows a test-only item is kept, and so are comments. A string
/// is read across lines, raw ones too, so a brace or a `#[cfg(test)]`
/// in one is none.
pub fn without_tests(code: &str) -> Vec<&str> {
    walk(code).into_iter().map(|(line, ..)| line).collect()
}

/// The lines of `code` as it runs: without its tests, as
/// [`without_tests`] cuts them, nor its comments' lines, `//` or
/// `/* … */`; a string's line that starts so is kept.
pub fn code(code: &str) -> Vec<&str> {
    running(code).map(|(line, ..)| line).collect()
}

/// The lines of [`code`], each without the comments beside its code: what
/// runs, with its strings whole.
pub fn spoken(code: &str) -> Vec<String> {
    running(code).map(|(_, text, _)| text).collect()
}

/// The lines of [`spoken`], each with what a string or a character holds
/// blanked too: what is left is code alone, byte for byte where
/// [`spoken`] has it.
pub fn plain(code: &str) -> Vec<String> {
    running(code)
        .map(|(line, _, mut at)| read(line, &mut at, false).0)
        .collect()
}

/// Each line of [`walk`] that is no comment's alone.
fn running(code: &str) -> impl Iterator<Item = (&str, String, Inside)> {
    walk(code)
        .into_iter()
        .filter(|(line, text, at)| !comment(line, text, *at))
}

/// Whether `line`, which starts `at` and reads as `text`, is a comment's
/// alone: a blank one is if it starts in a comment.
fn comment(line: &str, text: &str, at: Inside) -> bool {
    text.trim().is_empty() && (matches!(at, Inside::Comment(_)) || !line.trim().is_empty())
}

/// Each line [`without_tests`] keeps, with its text as [`spoken`] has it
/// and where it starts, in code, a string or a comment.
fn walk(code: &str) -> Vec<(&str, String, Inside)> {
    let mut kept = Vec::new();
    let mut inside = Inside::Code;
    let mut lines = code.lines();
    while let Some(line) = lines.next() {
        let before = inside;
        let (text, _) = read(line, &mut inside, true);
        let attribute = text.trim_start();
        let gated =
            attribute.starts_with("#[cfg(test)]") || attribute.starts_with("#[cfg(all(test,");
        if before.a_string() || !gated {
            kept.push((line, text, before));
            continue;
        }
        // Read again, as the item's first line.
        inside = before;
        let (mut depth, mut brackets, mut opened) = (0isize, 0isize, false);
        // Whether it is an item, whose `,` (a signature's, a `where`'s)
        // ends nothing: read from its first line but attributes.
        let mut item = None;
        for line in std::iter::once(line).chain(lines.by_ref()) {
            let before = inside;
            let (text, said) = read(line, &mut inside, true);
            // A comment's `;` or `,` ends nothing.
            if comment(line, &text, before) {
                continue;
            }
            let code = after_attributes(&text);
            if item.is_none() && !code.is_empty() {
                item = Some(starts_an_item(code));
            }
            depth += said.opens as isize - said.closes as isize;
            brackets += said.brackets;
            opened |= said.opens > 0;
            // The brace of the block around it: that line is not the item's.
            if !opened && depth < 0 {
                kept.push((line, text, before));
                break;
            }
            let end = text.trim_end();
            let ends = end.ends_with(';') || (item == Some(false) && end.ends_with(','));
            // A comment that goes on after it is none of the item.
            if !inside.a_string() && ((opened && depth <= 0) || (!opened && brackets <= 0 && ends))
            {
                break;
            }
        }
    }
    kept
}

/// What `line` holds after its attributes, `#[…]` each: a field or an
/// arm may follow its `#[cfg(test)]` on the same line.
pub fn after_attributes(line: &str) -> &str {
    let mut rest = line.trim_start();
    while let Some(attribute) = rest.strip_prefix("#[") {
        let mut depth = 1;
        let Some(end) = attribute.find(|c| {
            depth += match c {
                '[' => 1,
                ']' => -1,
                _ => 0,
            };
            depth == 0
        }) else {
            return "";
        };
        rest = attribute[end + 1..].trim_start();
    }
    rest
}

/// The text of an item or a field with its visibility taken off: `pub fn
/// a` is `fn a`, `pub(in crate::x) b: u8` is `b: u8`. Whether it was
/// public, `pub` and no less, too.
pub fn unveiled(line: &str) -> (bool, &str) {
    if let Some(rest) = line.strip_prefix("pub ") {
        return (true, rest.trim_start());
    }
    let scoped = (line.strip_prefix("pub(")).and_then(|rest| rest.split_once(") "));
    (false, scoped.map_or(line, |(_, rest)| rest.trim_start()))
}

/// Whether `line` starts an item, a `fn`, an `impl`, a `mod`, a type and
/// the like, as its first word says once its visibility is left: not a
/// field, an arm or a statement.
fn starts_an_item(line: &str) -> bool {
    let (_, rest) = unveiled(line.trim_start());
    let word = rest
        .split(|c: char| !c.is_alphanumeric() && c != '_')
        .next()
        .unwrap_or_default();
    [
        "fn",
        "async",
        "unsafe",
        "extern",
        "const",
        "static",
        "impl",
        "trait",
        "mod",
        "struct",
        "enum",
        "union",
        "type",
        "use",
        "macro_rules",
    ]
    .contains(&word)
}

/// Where a line of Rust leaves off: in code, in a string, in a raw
/// string closed by `"` and that many `#`, or that many `/*` deep in a
/// comment, as one holds another.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Inside {
    Code,
    Text,
    Raw(usize),
    Comment(usize),
}

impl Inside {
    fn a_string(self) -> bool {
        matches!(self, Inside::Text | Inside::Raw(_))
    }
}

/// What a line holds in code: the braces it opens and closes, and the
/// parentheses and square brackets it opens less those it closes.
#[derive(Default)]
struct Said {
    opens: usize,
    closes: usize,
    brackets: isize,
}

/// Reads `line` from where the line before left `inside`, and leaves it
/// where this one ends: its text up to a `//`, its other comments blanked,
/// and what a string or a character holds too unless `strings` stay. Each
/// mark it looks for is ASCII, so it reads bytes: a byte of a wider
/// character is never one.
fn read(line: &str, inside: &mut Inside, strings: bool) -> (String, Said) {
    let (mut text, mut said) = (Vec::with_capacity(line.len()), Said::default());
    let bytes = line.as_bytes();
    let word =
        |at: usize| bytes[at].is_ascii_alphanumeric() || bytes[at] == b'_' || bytes[at] >= 0x80;
    let mut at = 0;
    while at < bytes.len() {
        let (b, next) = (bytes[at], bytes.get(at + 1));
        // Where this step starts, and whether it reads a character.
        let (begin, was, mut character) = (at, *inside, false);
        match *inside {
            Inside::Text => match b {
                b'\\' => at += 1,
                b'"' => *inside = Inside::Code,
                _ => {}
            },
            Inside::Raw(hashes) => {
                let closes = b == b'"' && (1..=hashes).all(|n| bytes.get(at + n) == Some(&b'#'));
                if closes {
                    at += hashes;
                    *inside = Inside::Code;
                }
            }
            Inside::Comment(depth) => match (b, next) {
                (b'/', Some(b'*')) => {
                    at += 1;
                    *inside = Inside::Comment(depth + 1);
                }
                (b'*', Some(b'/')) => {
                    at += 1;
                    *inside = match depth {
                        1 => Inside::Code,
                        _ => Inside::Comment(depth - 1),
                    };
                }
                _ => {}
            },
            Inside::Code => match b {
                b'"' => *inside = Inside::Text,
                // `r"…"`, `r#"…"#`, `br"…"`, `cr"…"`: a raw string, not a
                // name's last letter.
                b'r' if at == 0
                    || !word(at - 1)
                    || (matches!(bytes[at - 1], b'b' | b'c') && (at < 2 || !word(at - 2))) =>
                {
                    let hashes = bytes[at + 1..].iter().take_while(|b| **b == b'#').count();
                    if bytes.get(at + 1 + hashes) == Some(&b'"') {
                        at += 1 + hashes;
                        *inside = Inside::Raw(hashes);
                    }
                }
                // A character, `'{'`, `'\\n'` or `'é'`; a lifetime, `'a`, is
                // left.
                b'\'' => {
                    let rest = &line[at + 1..];
                    if let Some(escaped) = rest.strip_prefix('\\') {
                        // Past the escaped character, which may be `'`.
                        if let Some(end) = escaped.get(1..).and_then(|after| after.find('\'')) {
                            at += 3 + end;
                            character = true;
                        }
                    } else if let Some(c) = rest.chars().next()
                        && rest[c.len_utf8()..].starts_with('\'')
                    {
                        at += c.len_utf8() + 1;
                        character = true;
                    }
                }
                b'/' if next == Some(&b'/') => break,
                b'/' if next == Some(&b'*') => {
                    at += 1;
                    *inside = Inside::Comment(1);
                }
                b'{' => said.opens += 1,
                b'}' => said.closes += 1,
                b'(' | b'[' => said.brackets += 1,
                b')' | b']' => said.brackets -= 1,
                _ => {}
            },
        }
        at += 1;
        let step = &bytes[begin..at.min(bytes.len())];
        let comment = matches!(was, Inside::Comment(_)) || matches!(inside, Inside::Comment(_));
        if !comment && (strings || (was == Inside::Code && !character)) {
            text.extend_from_slice(step);
        } else {
            text.extend(std::iter::repeat_n(b' ', step.len()));
        }
    }
    (String::from_utf8(text).unwrap(), said)
}
