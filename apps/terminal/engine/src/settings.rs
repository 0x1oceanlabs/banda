//! How the terminal writes (ADR 0047, decision 2): the Person's
//! `~/.config/banda/terminal.toml`, over Banda's defaults. It is this
//! machine's, as the look is: the look resolves it, as
//! `files["terminal.toml"]`, and the window draws what it says. A font or
//! a size left out is the look's.

use banda_look::{OneFile, Problem};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::path::Path;
use ts_rs::TS;

/// The file as Banda writes it first, every default named.
pub const TEMPLATE: &str = include_str!("../terminal.toml");

/// The sizes the terminal writes at, in pixels: the window's terminal
/// takes no other (`client/ghostty/src/t3/surface.ts`).
pub const SIZES: std::ops::RangeInclusive<f64> = 6.0..=32.0;

/// How many rows a screen keeps above what it shows.
pub const SCROLLBACKS: std::ops::RangeInclusive<i64> = 1_000..=100_000;

/// The cursor's shape.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize, TS, JsonSchema)]
#[serde(rename_all = "lowercase")]
#[ts(export, export_to = "terminal/")]
pub enum CursorStyle {
    /// The whole cell.
    #[default]
    Block,
    /// A line before the cell.
    Bar,
    /// A line under the cell.
    Underline,
}

/// Whether a letter typed over a slow link is drawn before its machine
/// sends it back.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize, TS, JsonSchema)]
#[serde(rename_all = "lowercase")]
#[ts(export, export_to = "terminal/")]
pub enum Echo {
    /// Only while the machine's answer takes long enough to feel.
    #[default]
    Auto,
    /// Never: each letter shows as its machine sends it back.
    Off,
}

/// The cursor, until a program asks for another.
#[derive(Debug, Default, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
pub struct CursorSettings {
    /// Its shape: the whole cell, a line before it, or a line under it.
    #[schemars(title = "Cursor", extend("x-person" = true))]
    pub style: Option<CursorStyle>,
    /// Whether it blinks.
    #[schemars(title = "Blinking cursor", extend("x-person" = true))]
    pub blink: Option<bool>,
}

/// How Banda's terminal writes: its font, size and ligatures, its echo
/// over a slow link, and its cursor. Every key is optional.
#[derive(Debug, Default, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
pub struct TerminalSettings {
    /// The font: a font's name, or a CSS list of them. Left out, the
    /// look's mono font.
    #[schemars(extend("x-person" = true))]
    pub font: Option<String>,
    /// The text's size, in pixels. Left out, three quarters of the look's
    /// text size.
    #[schemars(range(min = 6, max = 32), extend("multipleOf" = 0.5), extend("x-person" = true))]
    pub size: Option<f64>,
    /// Whether -> => != and the like are drawn as one sign, as the font
    /// draws them.
    #[schemars(extend("x-person" = true))]
    pub ligatures: Option<bool>,
    /// Whether a letter typed over a slow link is drawn, underlined,
    /// before its machine sends it back: "auto" or "off".
    pub echo: Option<Echo>,
    /// Whether Banda marks the shell's prompts and commands (OSC 133), in
    /// bash, zsh and fish, read as each shell starts.
    #[schemars(title = "Shell integration", extend("x-person" = true))]
    pub shell_integration: Option<bool>,
    /// How many seconds a command runs before Banda tells you it ended,
    /// as it tells you an Agent's work did; 0 for never.
    #[schemars(title = "Tell when a command ends after", range(min = 0), extend("x-person" = true))]
    pub notify_after: Option<f64>,
    /// How many rows a terminal keeps above what it shows, read as each
    /// screen is drawn.
    #[schemars(title = "Scrollback rows", range(min = 1000, max = 100000), extend("x-person" = true))]
    pub scrollback: Option<i64>,
    /// The cursor, until a program asks for another.
    #[serde(default)]
    pub cursor: CursorSettings,
}

impl CursorSettings {
    fn over(self, under: Self) -> Self {
        CursorSettings {
            style: self.style.or(under.style),
            blink: self.blink.or(under.blink),
        }
    }
}

/// How the terminal writes, every key resolved: a font or a size that is
/// `None` is the look's.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[ts(export, export_to = "terminal/")]
pub struct Writing {
    pub font: Option<String>,
    pub size: Option<f64>,
    pub ligatures: bool,
    pub echo: Echo,
    pub cursor: CursorStyle,
    pub blink: bool,
    pub scrollback: u32,
}

impl OneFile for TerminalSettings {
    const NAME: &'static str = "terminal.toml";
    const TEMPLATE: &'static str = TEMPLATE;
    type Resolved = Writing;

    fn defaults() -> Self {
        TerminalSettings {
            font: None,
            size: None,
            ligatures: Some(true),
            echo: Some(Echo::Auto),
            shell_integration: Some(true),
            notify_after: Some(10.0),
            scrollback: Some(10_000),
            cursor: CursorSettings {
                style: Some(CursorStyle::Block),
                blink: Some(true),
            },
        }
    }

    fn over(self, under: Self) -> Self {
        TerminalSettings {
            font: self.font.or(under.font),
            size: self.size.or(under.size),
            ligatures: self.ligatures.or(under.ligatures),
            echo: self.echo.or(under.echo),
            shell_integration: self.shell_integration.or(under.shell_integration),
            notify_after: self.notify_after.or(under.notify_after),
            scrollback: self.scrollback.or(under.scrollback),
            cursor: self.cursor.over(under.cursor),
        }
    }

    fn resolved(self) -> Writing {
        let cursor = self.cursor;
        Writing {
            font: self.font,
            size: self.size,
            ligatures: self.ligatures.unwrap_or(true),
            echo: self.echo.unwrap_or_default(),
            cursor: cursor.style.unwrap_or_default(),
            blink: cursor.blink.unwrap_or(true),
            // Checked to be in SCROLLBACKS.
            scrollback: self.scrollback.map_or(10_000, |rows| rows as u32),
        }
    }

    /// A font names one, the size is from 6 to 32 pixels, and the
    /// scrollback from 1000 to 100000 rows.
    fn check(&mut self, path: &Path, _text: &str, problems: &mut Vec<Problem>) {
        if self
            .font
            .as_deref()
            .is_some_and(|font| font.trim().is_empty())
        {
            problems.push(Problem::of_key(path, "font", "font names a font"));
            self.font = None;
        }
        if self
            .notify_after
            .is_some_and(|seconds| !(seconds.is_finite() && seconds >= 0.0))
        {
            problems.push(Problem::of_key(
                path,
                "notify-after",
                "notify-after is a number of seconds, 0 for never",
            ));
            self.notify_after = None;
        }
        if self.size.is_some_and(|size| !SIZES.contains(&size)) {
            problems.push(Problem::of_key(
                path,
                "size",
                format!("size is from {} to {} pixels", SIZES.start(), SIZES.end()),
            ));
            self.size = None;
        }
        if self
            .scrollback
            .is_some_and(|rows| !SCROLLBACKS.contains(&rows))
        {
            problems.push(Problem::of_key(
                path,
                "scrollback",
                format!(
                    "scrollback is from {} to {} rows",
                    SCROLLBACKS.start(),
                    SCROLLBACKS.end()
                ),
            ));
            self.scrollback = None;
        }
    }
}

/// Whether the `terminal.toml` at `file` lets Banda mark the shell's
/// prompts and commands: read as each shell starts, so a change shows at
/// the next one. A file that is not there, or says nothing, lets it.
pub fn shell_integration(file: &std::path::Path) -> bool {
    let read = banda_look::file::read_at::<TerminalSettings>(file);
    (read.and_then(|settings| settings.shell_integration))
        .or(TerminalSettings::defaults().shell_integration)
        .unwrap_or_default()
}

/// How many seconds a command runs before its end calls, as the
/// `terminal.toml` at `file` says: read as each terminal opens. A file
/// that is not there, says nothing or says what is no number of seconds,
/// is Banda's default.
pub fn notify_after(file: Option<&std::path::Path>) -> std::time::Duration {
    let read = file.and_then(banda_look::file::read_at::<TerminalSettings>);
    (read.and_then(|settings| settings.notify_after))
        .filter(|seconds| *seconds >= 0.0)
        .or(TerminalSettings::defaults().notify_after)
        // Seconds past what a Duration holds are never.
        .and_then(|seconds| std::time::Duration::try_from_secs_f64(seconds).ok())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use banda_look::Places;

    fn resolved(text: Option<&str>) -> (Writing, Vec<Problem>) {
        let folder = tempfile::tempdir().unwrap();
        if let Some(text) = text {
            std::fs::write(folder.path().join("terminal.toml"), text).unwrap();
        }
        let mut problems = Vec::new();
        let (writing, _) = banda_look::file::resolve::<TerminalSettings>(
            &Places::at(folder.path()),
            &mut problems,
            &mut Vec::new(),
        );
        (writing, problems)
    }

    const BANDA: Writing = Writing {
        font: None,
        size: None,
        ligatures: true,
        echo: Echo::Auto,
        cursor: CursorStyle::Block,
        blink: true,
        scrollback: 10_000,
    };

    #[test]
    fn no_file_is_the_looks_font_with_ligatures_and_a_blinking_block() {
        assert_eq!(resolved(None), (BANDA, vec![]));
    }

    #[test]
    fn the_template_is_the_defaults() {
        assert_eq!(resolved(Some(TEMPLATE)), (BANDA, vec![]));
    }

    #[test]
    fn the_file_chooses_each_key_and_keeps_the_rest() {
        let (writing, problems) = resolved(Some(
            "font = \"Iosevka\"\nsize = 13.5\nligatures = false\necho = \"off\"\nscrollback = 50000\n[cursor]\nstyle = \"bar\"\n",
        ));
        assert!(problems.is_empty());
        assert_eq!(
            writing,
            Writing {
                font: Some("Iosevka".to_owned()),
                size: Some(13.5),
                ligatures: false,
                echo: Echo::Off,
                cursor: CursorStyle::Bar,
                blink: true,
                scrollback: 50_000,
            }
        );
    }

    #[test]
    fn an_empty_font_or_a_size_or_scrollback_out_of_range_is_a_problem_and_left_out() {
        let (writing, problems) = resolved(Some("font = \" \"\nsize = 64\nscrollback = 10\n"));
        assert_eq!(writing, BANDA);
        assert_eq!(problems.len(), 3);
        let (_, problems) = resolved(Some("[cursor]\nstyle = \"beam\"\n"));
        assert_eq!(problems.len(), 1);
    }
}
