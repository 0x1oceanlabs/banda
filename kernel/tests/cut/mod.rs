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
    let mut kept = Vec::new();
    let mut inside = Inside::Code;
    let mut lines = code.lines();
    while let Some(line) = lines.next() {
        let attribute = line.trim_start();
        let gated =
            attribute.starts_with("#[cfg(test)]") || attribute.starts_with("#[cfg(all(test,");
        if inside != Inside::Code || !gated {
            scan(line, &mut inside);
            kept.push(line);
            continue;
        }
        let (mut depth, mut brackets, mut opened, mut signed) = (0isize, 0isize, false, false);
        for line in std::iter::once(line).chain(lines.by_ref()) {
            // A comment's `;` or `,` ends nothing.
            if inside == Inside::Code && line.trim_start().starts_with("//") {
                continue;
            }
            signed |= signs(line);
            let said = scan(line, &mut inside);
            depth += said.opens as isize - said.closes as isize;
            brackets += said.brackets;
            opened |= said.opens > 0;
            // The brace of the block around it: that line is not the item's.
            if !opened && depth < 0 {
                kept.push(line);
                break;
            }
            // What a comment after the code says ends nothing either.
            let end = line[..said.code].trim_end();
            let ends = end.ends_with(';') || (!signed && end.ends_with(','));
            if inside == Inside::Code
                && ((opened && depth <= 0) || (!opened && brackets <= 0 && ends))
            {
                break;
            }
        }
    }
    kept
}

/// The lines of `code` as it runs: without its tests, as
/// [`without_tests`] cuts them, nor its comments' lines; a string's line
/// that starts so is kept.
pub fn code(code: &str) -> Vec<&str> {
    let mut inside = Inside::Code;
    (without_tests(code).into_iter())
        .filter(|line| {
            let comment = inside == Inside::Code && line.trim_start().starts_with("//");
            scan(line, &mut inside);
            !comment
        })
        .collect()
}

/// Whether `line` starts a signature, whose `,` ends no item: a `fn`, an
/// `impl` or its `where`, its visibility and its qualifiers left.
fn signs(line: &str) -> bool {
    let mut rest = line.trim_start();
    for prefix in [
        "pub(crate) ",
        "pub(super) ",
        "pub ",
        "const ",
        "async ",
        "unsafe ",
    ] {
        rest = rest.strip_prefix(prefix).unwrap_or(rest);
    }
    ["fn ", "impl", "where"]
        .iter()
        .any(|word| rest.starts_with(word))
}

/// How many braces `line` opens and closes, but those in a string, a
/// character or a comment: `"{"` and `'}'` are none.
pub fn braces(line: &str) -> (usize, usize) {
    let said = scan(line, &mut Inside::Code);
    (said.opens, said.closes)
}

/// Where a line of Rust leaves off: in code, in a string, or in a raw
/// string closed by `"` and that many `#`.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Inside {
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
                        }
                    } else if let Some(c) = rest.chars().next()
                        && rest[c.len_utf8()..].starts_with('\'')
                    {
                        at += c.len_utf8() + 1;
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
    }
    said
}
