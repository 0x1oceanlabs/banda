//! Code without its tests, as every check of the shape reads Rust: the
//! one cutter, which each crate's check takes in by `#[path]` (card 5 of
//! the server-side review, 2026-12-12). Its own cases are in
//! `kernel/tests/architecture.rs`.

/// The lines of `code` without its tests: each item under `#[cfg(test)]`
/// or `#[cfg(all(test, …))]`, a test module or a function, method, field
/// or statement only a test has, is cut to its end. That is the brace
/// that closes its first, or, when it opens none, its `;` or `,` outside
/// any bracket, or the brace of the block around it, which it leaves.
/// What follows a test-only item is kept, and so are comments. A string
/// is read on its line, raw ones too, so a brace in one is none.
pub fn without_tests(code: &str) -> Vec<&str> {
    let mut kept = Vec::new();
    let mut lines = code.lines();
    while let Some(line) = lines.next() {
        let attribute = line.trim_start();
        let gated =
            attribute.starts_with("#[cfg(test)]") || attribute.starts_with("#[cfg(all(test,");
        if !gated {
            kept.push(line);
            continue;
        }
        let (mut depth, mut brackets, mut opened) = (0isize, 0isize, false);
        for line in std::iter::once(line).chain(lines.by_ref()) {
            // A comment's `;` or `,` ends nothing.
            if line.trim_start().starts_with("//") {
                continue;
            }
            let said = scan(line);
            depth += said.opens as isize - said.closes as isize;
            brackets += said.brackets;
            opened |= said.opens > 0;
            // The brace of the block around it: that line is not the item's.
            if !opened && depth < 0 {
                kept.push(line);
                break;
            }
            let end = line.trim_end();
            let ends = end.ends_with(';') || end.ends_with(',');
            if (opened && depth <= 0) || (!opened && brackets <= 0 && ends) {
                break;
            }
        }
    }
    kept
}

/// How many braces `line` opens and closes, but those in a string, a
/// character or a comment: `"{"` and `'}'` are none.
// Only the kernel's check counts braces; the other crates take the cutter.
#[allow(dead_code)]
pub fn braces(line: &str) -> (usize, usize) {
    let said = scan(line);
    (said.opens, said.closes)
}

/// Where a line of Rust is: in code, in a string, or in a raw string
/// closed by `"` and that many `#`.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Inside {
    Code,
    Text,
    Raw(usize),
}

/// What a line holds in code: the braces it opens and closes, and the
/// parentheses and square brackets it opens less those it closes.
struct Said {
    opens: usize,
    closes: usize,
    brackets: isize,
}

/// Reads `line` from code.
fn scan(line: &str) -> Said {
    let inside = &mut Inside::Code;
    let mut said = Said {
        opens: 0,
        closes: 0,
        brackets: 0,
    };
    let chars: Vec<char> = line.chars().collect();
    let word = |at: usize| chars[at].is_alphanumeric() || chars[at] == '_';
    let mut at = 0;
    while at < chars.len() {
        let c = chars[at];
        match *inside {
            Inside::Text => match c {
                '\\' => at += 1,
                '"' => *inside = Inside::Code,
                _ => {}
            },
            Inside::Raw(hashes) => {
                let closes = c == '"' && (1..=hashes).all(|n| chars.get(at + n) == Some(&'#'));
                if closes {
                    at += hashes;
                    *inside = Inside::Code;
                }
            }
            Inside::Code => match c {
                '"' => *inside = Inside::Text,
                // `r"…"`, `r#"…"#`, `br"…"`: a raw string, not a name's
                // last letter.
                'r' if at == 0
                    || !word(at - 1)
                    || (chars[at - 1] == 'b' && (at < 2 || !word(at - 2))) =>
                {
                    let hashes = chars[at + 1..].iter().take_while(|c| **c == '#').count();
                    if chars.get(at + 1 + hashes) == Some(&'"') {
                        at += 1 + hashes;
                        *inside = Inside::Raw(hashes);
                    }
                }
                // A character, `'{'` or `'\n'`; a lifetime, `'a`, is left.
                '\'' => {
                    if chars.get(at + 1) == Some(&'\\') {
                        if let Some(end) = chars[at + 2..].iter().position(|c| *c == '\'') {
                            at += 2 + end;
                        }
                    } else if chars.get(at + 2) == Some(&'\'') {
                        at += 2;
                    }
                }
                '/' if chars.get(at + 1) == Some(&'/') => break,
                '{' => said.opens += 1,
                '}' => said.closes += 1,
                '(' | '[' => said.brackets += 1,
                ')' | ']' => said.brackets -= 1,
                _ => {}
            },
        }
        at += 1;
    }
    said
}
