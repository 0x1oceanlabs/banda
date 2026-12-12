//! Code without its tests, as every check of the shape reads Rust: the
//! one cutter, which each crate's check takes in by `#[path]` (card 5 of
//! the server-side review, 2026-12-12). Its own cases are in
//! `kernel/tests/architecture.rs`.

/// The lines of `code` without its tests: each item under `#[cfg(test)]`
/// or `#[cfg(all(test, …))]`, a test module or a function, method or
/// field only a test has, is cut to its end, the brace that closes its
/// first or its `;` or `,` when it opens none. What follows a test-only
/// item is kept, and so are comments.
pub fn without_tests(code: &str) -> Vec<&str> {
    let mut kept = Vec::new();
    let mut lines = code.lines();
    while let Some(line) = lines.next() {
        let attribute = line.trim_start();
        if !(attribute.starts_with("#[cfg(test)]") || attribute.starts_with("#[cfg(all(test,")) {
            kept.push(line);
            continue;
        }
        let (mut depth, mut opened) = (0isize, false);
        for line in std::iter::once(line).chain(lines.by_ref()) {
            // A comment's `;` or `,` ends nothing.
            if line.trim_start().starts_with("//") {
                continue;
            }
            let (opens, closes) = braces(line);
            depth += opens as isize - closes as isize;
            opened |= opens > 0;
            let end = line.trim_end();
            if (opened && depth <= 0) || (!opened && (end.ends_with(';') || end.ends_with(','))) {
                break;
            }
        }
    }
    kept
}

/// How many braces `line` opens and closes, but those in a string, a
/// character or a comment: `"{"` and `'}'` are none.
pub fn braces(line: &str) -> (usize, usize) {
    let (mut opens, mut closes) = (0, 0);
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' => {
                while let Some(c) = chars.next() {
                    match c {
                        '\\' => _ = chars.next(),
                        '"' => break,
                        _ => {}
                    }
                }
            }
            // A character, `'{'` or `'\n'`; a lifetime, `'a`, is left.
            '\'' => {
                let mut ahead = chars.clone();
                let quoted = match ahead.next() {
                    Some('\\') => ahead.any(|c| c == '\''),
                    Some(_) => ahead.next() == Some('\''),
                    None => false,
                };
                if quoted {
                    chars = ahead;
                }
            }
            '/' if chars.peek() == Some(&'/') => break,
            '{' => opens += 1,
            '}' => closes += 1,
            _ => {}
        }
    }
    (opens, closes)
}
