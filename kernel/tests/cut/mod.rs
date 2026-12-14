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
    walk(code).into_iter().map(|(line, _)| line).collect()
}

/// The lines of `code` as it runs: without its tests, as
/// [`without_tests`] cuts them, nor its comments' lines; a string's line
/// that starts so is kept.
pub fn code(code: &str) -> Vec<&str> {
    (walk(code).into_iter())
        .filter(|(line, at)| !(*at == Inside::Code && comment(line)))
        .map(|(line, _)| line)
        .collect()
}

/// The lines of [`code`], each without a comment after its code: what
/// runs, with its strings whole.
pub fn spoken(code: &str) -> Vec<&str> {
    let mut kept = Vec::new();
    for (line, at) in walk(code) {
        if !(at == Inside::Code && comment(line)) {
            let mut inside = at;
            kept.push(&line[..scan(line, &mut inside).code]);
        }
    }
    kept
}

/// The lines of [`code`], each with what a string or a character holds
/// and a comment after its code blanked: what is left is code alone.
pub fn plain(code: &str) -> Vec<String> {
    let mut kept = Vec::new();
    for (line, at) in walk(code) {
        let mut inside = at;
        let mut blanked = Vec::with_capacity(line.len());
        scan_into(line, &mut inside, Some(&mut blanked));
        if !(at == Inside::Code && comment(line)) {
            kept.push(String::from_utf8(blanked).unwrap());
        }
    }
    kept
}

/// Braces read across lines, each line from where the one before left a
/// string: what it opens and closes in code, so `"{"` and `'}'` are none.
#[derive(Default)]
pub struct Reader(Inside);

impl Reader {
    /// Whether the next line starts in code, not in a string.
    pub fn in_code(&self) -> bool {
        self.0 == Inside::Code
    }

    /// How many braces `line` opens and closes in code.
    pub fn braces(&mut self, line: &str) -> (usize, usize) {
        let said = scan(line, &mut self.0);
        (said.opens, said.closes)
    }
}

/// Each line [`without_tests`] keeps, with where it starts: in code or in
/// a string.
fn walk(code: &str) -> Vec<(&str, Inside)> {
    let mut kept = Vec::new();
    let mut inside = Inside::Code;
    let mut lines = code.lines();
    while let Some(line) = lines.next() {
        let attribute = line.trim_start();
        let gated =
            attribute.starts_with("#[cfg(test)]") || attribute.starts_with("#[cfg(all(test,");
        if inside != Inside::Code || !gated {
            kept.push((line, inside));
            scan(line, &mut inside);
            continue;
        }
        let (mut depth, mut brackets, mut opened) = (0isize, 0isize, false);
        // Whether it is an item, whose `,` (a signature's, a `where`'s)
        // ends nothing: read from its first line but attributes.
        let mut item = None;
        for line in std::iter::once(line).chain(lines.by_ref()) {
            // A comment's `;` or `,` ends nothing.
            if inside == Inside::Code && comment(line) {
                continue;
            }
            let code = after_attributes(line);
            if item.is_none() && !code.is_empty() {
                item = Some(starts_an_item(code));
            }
            let before = inside;
            let said = scan(line, &mut inside);
            depth += said.opens as isize - said.closes as isize;
            brackets += said.brackets;
            opened |= said.opens > 0;
            // The brace of the block around it: that line is not the item's.
            if !opened && depth < 0 {
                kept.push((line, before));
                break;
            }
            // What a comment after the code says ends nothing either.
            let end = line[..said.code].trim_end();
            let ends = end.ends_with(';') || (item == Some(false) && end.ends_with(','));
            if inside == Inside::Code
                && ((opened && depth <= 0) || (!opened && brackets <= 0 && ends))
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

/// Whether `line`, in code, is a comment's.
fn comment(line: &str) -> bool {
    line.trim_start().starts_with("//")
}

/// Whether `line` starts an item, a `fn`, an `impl`, a `mod`, a type and
/// the like, as its first word says once its visibility is left: not a
/// field, an arm or a statement.
fn starts_an_item(line: &str) -> bool {
    let mut rest = line.trim_start();
    if let Some(after) = rest.strip_prefix("pub")
        && (after.starts_with(' ') || after.starts_with('('))
    {
        rest = match after.strip_prefix('(') {
            Some(scoped) => scoped.split_once(')').map_or("", |(_, rest)| rest),
            None => after,
        }
        .trim_start();
    }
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

/// Where a line of Rust leaves off: in code, in a string, or in a raw
/// string closed by `"` and that many `#`.
#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum Inside {
    #[default]
    Code,
    Text,
    Raw(usize),
}

/// What a line holds in code: the braces it opens and closes, the
/// parentheses and square brackets it opens less those it closes, and
/// where its code ends, at a comment or the line's end.
struct Said {
    opens: usize,
    closes: usize,
    brackets: isize,
    code: usize,
}

/// Reads `line` from where the line before left `inside`, and leaves it
/// where this one ends. Each mark it looks for is ASCII, so it reads
/// bytes: a byte of a wider character is never one.
fn scan(line: &str, inside: &mut Inside) -> Said {
    scan_into(line, inside, None)
}

/// [`scan`], writing into `plain` each byte of `line` in code as it is,
/// and each of a string or a character as a space, up to its comment.
fn scan_into(line: &str, inside: &mut Inside, mut plain: Option<&mut Vec<u8>>) -> Said {
    let mut said = Said {
        opens: 0,
        closes: 0,
        brackets: 0,
        code: line.len(),
    };
    let bytes = line.as_bytes();
    let word =
        |at: usize| bytes[at].is_ascii_alphanumeric() || bytes[at] == b'_' || bytes[at] >= 0x80;
    let mut at = 0;
    while at < bytes.len() {
        let b = bytes[at];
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
            Inside::Code => match b {
                b'"' => *inside = Inside::Text,
                // `r"…"`, `r#"…"#`, `br"…"`: a raw string, not a name's
                // last letter.
                b'r' if at == 0
                    || !word(at - 1)
                    || (bytes[at - 1] == b'b' && (at < 2 || !word(at - 2))) =>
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
                b'/' if bytes.get(at + 1) == Some(&b'/') => {
                    said.code = at;
                    break;
                }
                b'{' => said.opens += 1,
                b'}' => said.closes += 1,
                b'(' | b'[' => said.brackets += 1,
                b')' | b']' => said.brackets -= 1,
                _ => {}
            },
        }
        at += 1;
        if let Some(plain) = plain.as_deref_mut() {
            let read = &bytes[begin..at.min(bytes.len())];
            if was == Inside::Code && !character {
                plain.extend_from_slice(read);
            } else {
                plain.extend(std::iter::repeat_n(b' ', read.len()));
            }
        }
    }
    said
}
