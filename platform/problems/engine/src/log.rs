//! The last lines of the engine's log, for a Person who administers the
//! machine (ADR 0234): those in the shape Banda writes, cleaned. The shape
//! is no proof that Banda wrote one.

use std::path::Path;

/// How many lines, at most.
const TAIL: usize = 100;

/// The last lines of the log at `path` that may go further. `others` are
/// the parts of Banda whose lines are other programs' words. The log is
/// read whole, as the engine starts it again past a few MiB: others' words
/// may fill its end. What follows its last line's end is a line still being
/// written, and is left out.
pub fn tail(path: &Path, others: &[&str]) -> std::io::Result<Vec<String>> {
    let bytes = std::fs::read(path)?;
    let text = String::from_utf8_lossy(&bytes);
    let whole = text.rfind('\n').map_or("", |end| &text[..end]);
    let own = |one| line(one, others);
    let mut lines: Vec<String> = whole.lines().rev().filter_map(own).take(TAIL).collect();
    lines.reverse();
    Ok(lines)
}

/// A line of the log as it may leave the file, or none. It is one in the
/// shape Banda writes, whole: its time, its level, the part of Banda, what
/// that says and the values with it. A line that starts otherwise is the
/// rest of another program's words, and one with a git's arguments or
/// stderr is from before Banda left them out (ADR 0234). `others` are the
/// parts whose lines are other programs' words. Of the values, those up to
/// the first that is not one plain word go on: past it, nothing says where
/// one ends.
///
/// The shape is no proof of who wrote it: words with a line's end in them,
/// logged as a value, may look like a line of Banda's. So it is cleaned
/// all the same, and what is left out where it is logged is safer.
fn line(line: &str, others: &[&str]) -> Option<String> {
    let (time, rest) = line.split_once(' ')?;
    let (level, rest) = rest.trim_start().split_once(' ')?;
    let (part, said) = rest.split_once(": ")?;
    let timed = time.ends_with('Z') && time.starts_with(|c: char| c.is_ascii_digit());
    let levels = ["ERROR", "WARN", "INFO", "DEBUG", "TRACE"];
    let own = part == "banda" || part.starts_with("banda::") || part.starts_with("banda_");
    let whole = part
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | ':'));
    if !(timed && levels.contains(&level) && own && whole)
        || others.iter().any(|other| part.starts_with(other))
        || said.contains(" stderr=")
        || said.contains(" args=")
    {
        return None;
    }
    let mut out = Vec::new();
    let mut words = said.split(' ').peekable();
    while let Some(word) = words.next() {
        // What follows a value is the next one, or more of this one.
        if let Some((name, value)) = field(word)
            && !(plain(value) && words.peek().is_none_or(|next| field(next).is_some()))
        {
            out.push(format!("{name}=…"));
            break;
        }
        out.push(word.to_owned());
    }
    let said = crate::clean::line(&out.join(" "))?;
    Some(format!("{time} {level} {part}: {said}"))
}

/// The name and the value `word` gives, if it gives one.
fn field(word: &str) -> Option<(&str, &str)> {
    let named =
        |name: &str| !name.is_empty() && name.chars().all(|c| c.is_ascii_lowercase() || c == '_');
    word.split_once('=').filter(|(name, _)| named(name))
}

/// A number, a yes or no, or one short word. A dot stands in a number
/// only: with letters after it, it may name a site or a file.
fn plain(value: &str) -> bool {
    let digit = |part: &str| part.starts_with(|c: char| c.is_ascii_digit());
    value.len() <= 24
        && value.split('.').skip(1).all(digit)
        && value
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_still_being_written_is_none_till_its_end() {
        let folder = tempfile::tempdir().unwrap();
        let log = folder.path().join("engine.log");
        let whole = "2026-12-27T11:41:09.524163Z INFO banda::serve: it is up n=1";
        let begun = "2026-12-27T11:41:10.524163Z INFO banda::serve: it is up n=2";
        let read = |text: String| {
            std::fs::write(&log, text).unwrap();
            tail(&log, &[]).unwrap()
        };
        assert_eq!(read(begun.to_owned()), [""; 0]);
        assert_eq!(read(format!("{whole}\n{begun}")), [whole]);
        assert_eq!(read(format!("{whole}\n{begun}\n")), [whole, begun]);
    }

    /// Every secret here is made up.
    #[test]
    fn a_log_line_goes_on_only_in_the_shape_banda_writes() {
        let at = "2026-12-27T11:41:09.524163Z";
        let others = ["banda_apps::server", "banda_one::driver"];
        let said = |text: &str| line(&format!("{at} {text}"), &others);
        assert_eq!(
            said(" INFO banda::serve: the engine moves onto the copy ready idle=true turns=2"),
            Some(format!(
                "{at} INFO banda::serve: the engine moves onto the copy ready idle=true turns=2"
            ))
        );
        // A value that is no plain word ends the line, whatever is after it.
        assert_eq!(
            said(" WARN banda_git::run: git failed git=fetch reason=Other why=fatal: made up"),
            Some(format!(
                "{at} WARN banda_git::run: git failed git=fetch reason=Other why=…"
            ))
        );
        // Nor does one of several words, the first of them plain.
        assert_eq!(
            said(" WARN banda_one::two: it did not list n=1 refused=Cannot open made up more=2"),
            Some(format!(
                "{at} WARN banda_one::two: it did not list n=1 refused=…"
            ))
        );
        // A site or a file is none, a number and a version are.
        assert_eq!(
            said(" INFO banda_one::two: it asked v=0.6109.0 took=1.5s site=host.example n=1"),
            Some(format!(
                "{at} INFO banda_one::two: it asked v=0.6109.0 took=1.5s site=…"
            ))
        );
        assert_eq!(
            said("ERROR banda_apps::installed: read /home/ann/app.toml n=1"),
            Some(format!("{at} ERROR banda_apps::installed: read <path> n=1"))
        );
        for other in [
            " INFO banda_apps::server: a server's own words app=one",
            " WARN banda_one::driver: a driver's own words",
            " WARN banda_git::run: git failed args=fetch reason=Other stderr=fatal: x",
            " INFO banda_git::run: git is stopped args=fetch made-up",
            " INFO iroh::magicsock: another crate's",
            " WARN banda::serve: the password is made-up",
            "made up of banda::serve: x",
        ] {
            assert_eq!(said(other), None, "{other}");
        }
        for rest in ["", "remote: made-up", "    at made-up (made-up.js:1)"] {
            assert_eq!(line(rest, &others), None, "{rest}");
        }
    }
}
