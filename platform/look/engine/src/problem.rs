//! Problems found in a look or settings file, reading TOML one valid key at
//! a time, and checking `look.toml`, `theme.toml` and `colors.toml`.

use crate::settings::{Settings, ThemeFile};
use crate::{FILES, keyed};
use banda_theme::Wrong;
use banda_theme::color::{is_css_color, is_hex};
use banda_theme::palette::Palette;
use banda_theme::tokens;
use serde::Serialize;
use std::borrow::Cow;
use std::fmt;
use std::ops::Range;
use std::path::Path;
use toml::Spanned;
use ts_rs::TS;

/// Something wrong in a file, where it is: `path:line:column: message`, as
/// compilers say it, so editors can jump there.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "look/")]
pub struct Problem {
    pub path: String,
    #[ts(optional)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line: Option<u32>,
    #[ts(optional)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub column: Option<u32>,
    /// The dotted key it is about, `tile.border`, when it is at one: the
    /// settings Pane shows it at that key's row.
    #[ts(optional)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub key: Option<String>,
    pub message: String,
    /// The file it is in is left out whole, as TOML written wrong is, so
    /// `--follow` keeps the last good look.
    #[serde(skip)]
    #[ts(skip)]
    pub left_out: bool,
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match (self.line, self.column) {
            (Some(line), Some(column)) => {
                write!(f, "{}:{line}:{column}: {}", self.path, self.message)
            }
            _ => write!(f, "{}: {}", self.path, self.message),
        }
    }
}

impl Problem {
    pub fn at(
        path: &Path,
        text: &str,
        span: Option<Range<usize>>,
        message: impl Into<String>,
    ) -> Problem {
        let start = span.map(|span| span.start);
        let key = start.and_then(|start| keyed::key_at(text, start));
        Problem::placed(path, text, start, key, message)
    }

    /// A problem at `start` in `text`, about `key`.
    fn placed(
        path: &Path,
        text: &str,
        start: Option<usize>,
        key: Option<String>,
        message: impl Into<String>,
    ) -> Problem {
        let start = start.map(|start| start.min(text.len()));
        let (line, column) = start.map_or((None, None), |start| {
            let column = text[..start]
                .rsplit('\n')
                .next()
                .map_or(0, |l| l.chars().count())
                + 1;
            (Some(line_at(text, start)), Some(column as u32))
        });
        Problem {
            path: path.display().to_string(),
            line,
            column,
            key,
            message: message.into(),
            left_out: false,
        }
    }

    /// This problem, with the file it is in left out whole.
    pub fn left_out(self) -> Problem {
        Problem {
            left_out: true,
            ..self
        }
    }

    pub fn toml(path: &Path, text: &str, error: &toml::de::Error) -> Problem {
        Problem::at(path, text, error.span(), error.message().trim().to_owned())
    }

    /// A problem with the whole file, such as one that cannot be read.
    pub fn whole(path: &Path, message: impl Into<String>) -> Problem {
        Problem::at(path, "", None, message)
    }

    /// A problem with `key`, wherever in the file it is.
    pub fn of_key(path: &Path, key: &str, message: impl Into<String>) -> Problem {
        Problem {
            key: Some(key.to_owned()),
            ..Problem::whole(path, message)
        }
    }
}

/// Tells `problems`, at each place, where `text` still says a key of
/// `retired`, which is no longer read; and gives `text` without them, every
/// other place where it was, so the rest of the file still applies.
pub(crate) fn say_retired(
    path: &Path,
    text: &str,
    retired: &[keyed::Retired],
    problems: &mut Vec<Problem>,
) -> String {
    let (kept, said) = keyed::retired(text, retired);
    for (start, key, message) in said {
        problems.push(Problem::placed(path, text, Some(start), Some(key), message));
    }
    kept
}

/// Reads `text`, the file at `path`, as a `T`. A value that does not
/// read is named at its key and left out, so the rest of the file still
/// applies: its entry's bytes go blank, so every place stays where it
/// was, and the text is read again. `None`, with the problem left out
/// whole, when what is wrong is no key's, as TOML written wrong.
pub fn read<T: serde::de::DeserializeOwned>(
    path: &Path,
    text: &str,
    problems: &mut Vec<Problem>,
) -> Option<T> {
    let mut text = Cow::Borrowed(text);
    loop {
        let error = match toml::from_str(&text) {
            Ok(read) => return Some(read),
            Err(error) => error,
        };
        let start = error.span().map(|span| span.start);
        let message = error.message().trim().to_owned();
        // Each pass blanks a key, so the loop ends.
        let Some((key, entry)) = start.and_then(|start| keyed::entry_at(&text, start)) else {
            problems.push(Problem::placed(path, &text, start, None, message).left_out());
            return None;
        };
        problems.push(Problem::placed(path, &text, start, Some(key), message));
        text = Cow::Owned(keyed::blank(&text, entry));
    }
}

/// Reads a `look.toml` or a `banda.toml`, and checks what TOML alone does
/// not: sizes are not negative, colours are colours, as [`read`] reads a
/// file.
pub fn read_settings(path: &Path, text: &str, problems: &mut Vec<Problem>) -> Option<Settings> {
    let kept = say_retired(path, text, crate::columns::RETIRED, problems);
    let settings: Settings = read(path, &kept, problems)?;
    check_settings(path, text, &settings, problems);
    Some(settings)
}

/// Reads a theme's `theme.toml` as the layer its `[shape]`, `[font]` and
/// `[glass]` make, checked as [`read_settings`] checks one; its colours
/// and tokens are `banda_theme`'s to read.
pub(crate) fn read_theme_file(
    path: &Path,
    text: &str,
    problems: &mut Vec<Problem>,
) -> Option<Settings> {
    let settings = read::<ThemeFile>(path, text, problems)?.settings();
    check_settings(path, text, &settings, problems);
    Some(settings)
}

/// What TOML alone does not refuse in `settings`, read from `text`.
fn check_settings(path: &Path, text: &str, settings: &Settings, problems: &mut Vec<Problem>) {
    for key in settings.negative_sizes() {
        problems.push(Problem::of_key(
            path,
            key,
            format!("{key} cannot be negative"),
        ));
    }
    for key in settings.shares_out_of_range() {
        problems.push(Problem::of_key(path, key, format!("{key} is from 0 to 1")));
    }
    for (span, message) in settings.columns.problems() {
        problems.push(Problem::at(path, text, span, message));
    }
    for message in settings.font.problems() {
        problems.push(Problem::whole(path, message));
    }
    for (span, message) in settings.motion.problems() {
        problems.push(Problem::at(path, text, span, message));
    }
    if settings.sound.volume_wrong() {
        problems.push(Problem::of_key(
            path,
            "sound.volume",
            "sound.volume is from 0 to 1",
        ));
    }
    let named = |value: &Spanned<String>| {
        let v = value.get_ref();
        v.chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '-')
    };
    for (key, value) in &settings.colors {
        if !(is_hex(value.get_ref()) || named(value)) {
            problems.push(Problem::at(
                path,
                text,
                Some(value.span()),
                format!("colors.{key} is a palette name or hex, such as \"orange\" or \"#e07a3f\""),
            ));
        }
    }
    // A token by its name now (ADR 0100, decision 10).
    for (key, value) in &settings.tokens {
        let said = match tokens::set_by(key) {
            Ok((_, note)) => note,
            Err(said) => Some(said),
        };
        if let Some(said) = said {
            problems.push(Problem::at(path, text, Some(value.span()), said));
        }
    }
    let references = settings
        .tokens
        .iter()
        .map(|(key, value)| (format!("tokens.{key}"), value))
        .chain(
            settings
                .focus
                .border
                .iter()
                .map(|v| ("focus.border".to_owned(), v)),
        )
        .chain(
            settings
                .focus
                .inactive_border
                .iter()
                .map(|v| ("focus.inactive-border".to_owned(), v)),
        );
    for (key, value) in references {
        if !is_css_color(value.get_ref()) {
            problems.push(Problem::at(
                path,
                text,
                Some(value.span()),
                format!("{key} is a palette name, a token's name or a CSS colour"),
            ));
        }
    }
}

pub(crate) fn checked<T>(read: impl FnOnce(&mut Vec<Problem>) -> T) -> Vec<Problem> {
    let mut problems = Vec::new();
    let _ = read(&mut problems);
    problems
}

/// What is wrong in a theme's file, as a [`Problem`].
pub(crate) fn problem_of(wrong: Wrong) -> Problem {
    let problem = Problem::at(&wrong.path, &wrong.text, wrong.span, wrong.message);
    if wrong.left_out {
        problem.left_out()
    } else {
        problem
    }
}

/// The line, from 1, that byte `offset` of `text` is on.
pub(crate) fn line_at(text: &str, offset: usize) -> u32 {
    text[..offset.min(text.len())].matches('\n').count() as u32 + 1
}

/// Checks `text` as the file at `path` would be read: a `colors.toml` as
/// a palette, one of the look's [`FILES`] as that file, anything else as
/// `look.toml`.
pub fn check_text(path: &Path, text: &str) -> Vec<Problem> {
    let name = path.file_name();
    if name.is_some_and(|name| name == "colors.toml") {
        return check_palette(path, text);
    }
    if name.is_some_and(|name| name == "theme.toml") {
        let mut wrong = Vec::new();
        let colours = banda_theme::file::read(path, text, &mut wrong);
        let mut problems: Vec<Problem> = wrong.into_iter().map(problem_of).collect();
        if colours.is_some() {
            read_theme_file(path, text, &mut problems);
        }
        return problems;
    }
    match FILES
        .iter()
        .find(|file| name.is_some_and(|name| name == file.name))
    {
        Some(file) => file.check(path, text),
        None => checked(|problems| read_settings(path, text, problems)),
    }
}

fn check_palette(path: &Path, text: &str) -> Vec<Problem> {
    match Palette::parse(text) {
        Ok(palette) => {
            let said = palette.complete().not_hex_said();
            said.into_iter()
                .map(|said| Problem::whole(path, said))
                .collect()
        }
        Err(error) => vec![Problem::toml(path, text, &error)],
    }
}

#[cfg(test)]
mod reading {
    use super::*;
    use serde::Deserialize;
    use std::collections::BTreeMap;

    #[derive(Debug, Default, Deserialize, PartialEq)]
    #[serde(deny_unknown_fields)]
    struct File {
        a: Option<u32>,
        b: Option<String>,
        t: Option<BTreeMap<String, u32>>,
    }

    fn read_text(text: &str) -> (Option<File>, Vec<Option<String>>) {
        let mut problems = Vec::new();
        let read = read::<File>(Path::new("f.toml"), text, &mut problems);
        (read, problems.into_iter().map(|p| p.key).collect())
    }

    #[test]
    fn each_value_that_does_not_read_is_left_out_and_the_rest_applies() {
        let text = "a = \"x\"\nb = \"é\"\nc = 1\nt.one = \"no\"\nt.two = 2\n";
        let (read, keys) = read_text(text);
        let read = read.unwrap();
        assert_eq!((read.a, read.b.as_deref()), (None, Some("é")));
        assert_eq!(read.t, Some(BTreeMap::from([("two".to_owned(), 2)])));
        assert_eq!(
            keys,
            [
                Some("a".to_owned()),
                Some("c".to_owned()),
                Some("t.one".to_owned())
            ]
        );
    }

    #[test]
    fn an_inline_table_keeps_its_other_keys() {
        let (read, keys) = read_text("t = { one = \"no\", two = 2 }\nb = \"é\"\n");
        assert_eq!(keys, [Some("t.one".to_owned())]);
        let read = read.unwrap();
        assert_eq!(read.t, Some(BTreeMap::from([("two".to_owned(), 2)])));
        assert_eq!(read.b.as_deref(), Some("é"), "places after stay");
    }

    #[test]
    fn toml_written_wrong_is_no_key_s_and_reads_nothing() {
        let (read, keys) = read_text("a = \n");
        assert_eq!((read, keys), (None, vec![None]));
    }
}
