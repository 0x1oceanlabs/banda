//! The window's look (ADR 0007), resolved from text files into CSS
//! variables.
//!
//! The look comes from four layers, each over the one before: Banda's
//! defaults, the theme's `banda.toml`, Hyprland's own window settings and
//! the Person's `~/.config/banda/look.toml`. The theme is
//! [`banda_theme`]'s: it finds the theme, and turns its Omarchy palette
//! into shadcn/ui's tokens; this crate lays its `banda.toml` and the
//! Person's settings over it (ADR 0100, decision 1).
//!
//! It is its machine's, not a Project's: `banda look` prints it with no
//! engine, and `banda look --follow` prints it again on every change. The
//! machine's engine serves it ([`module`], ADR 0146, decisions 2 and 3):
//! to the desktop window on that machine, which applies what it reads,
//! and to a device with no files of its own.
//! The sidebar's `sidebar.toml` (ADR 0008) is this machine's too, so it
//! comes with the look: [`sidebar`]; so do its keys, [`keys`]. A module's
//! own file the window reads, as the browser's `browser.toml`, comes in
//! [`Look::files`], by its name ([`file`]); the module describes it.

pub mod columns;
pub mod file;
pub mod keyed;
pub mod keys;
pub mod later;
mod measure;
pub mod module;
pub mod motion;
pub mod notify;
pub mod settings;
pub mod sidebar;
pub mod sound;

use banda_theme::color::{is_css_color, is_hex};
pub use banda_theme::hyprland::{Hyprland, Windows};
use banda_theme::palette::Palette;
use banda_theme::readable::Under;
use banda_theme::{
    Found, Mode, Picked, Preview, SystemFacts, Theme, Wrong, elevation, fonts, thousandths, tokens,
    wallpaper,
};
pub use banda_theme::{Listed, Origin, Places, path_of};
pub use file::{Class, OneFile, SettingsFile};
use motion::Motion;
use serde::Serialize;
use settings::{
    Corner, MacMaterial, Material, ModeChoice, Settings, SidebarStyle, ThemeChoice, ThemeFile,
};
use std::borrow::Cow;
use std::collections::BTreeMap;
use std::fmt;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::time::Duration;
use toml::Spanned;
use ts_rs::TS;

/// Which scheme the window shows: one, or the system's choice.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export, export_to = "look/")]
pub enum Shown {
    System,
    Light,
    Dark,
}

/// Everything the window applies, already resolved: CSS variables by
/// their names, `--` included.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[ts(export, export_to = "look/")]
pub struct Look {
    pub mode: Shown,
    /// The colours of each scheme the theme has: one, or both when the
    /// window follows the system.
    pub schemes: Schemes,
    /// Sizes, the same in light and dark.
    pub vars: BTreeMap<String, String>,
    /// Whether the desk is glass, what of, and how the sidebar sits on it
    /// (ADR 0023).
    pub desk: Desk,
    /// How each event moves, already slowed down or turned off.
    pub motion: Motion,
    /// The widths columns take, and where the focused one scrolls to.
    pub columns: columns::Columns,
    /// The bar, besides its height.
    pub bar: Bar,
    /// The drawer, a quick Thread over the workspace (ADR 0025, decision 8).
    pub drawer: Drawer,
    /// The overview of every workspace (ADR 0025, decision 7).
    pub overview: Overview,
    /// How a Group of columns shows (ADR 0065).
    pub groups: Groups,
    /// The layers it came from, bottom first.
    pub sources: Vec<Source>,
    /// What is wrong in the files. The look still applies: a value that
    /// does not read is left out; a file that does not read at all is left
    /// out whole, and `--follow` keeps the last good look.
    pub problems: Vec<Problem>,
    /// Banda's sounds, which the window plays (ADR 0009).
    pub sound: sound::Sound,
    /// How the sidebar arranges its Threads, from `sidebar.toml` (ADR 0008).
    pub sidebar: sidebar::Sidebar,
    /// How the window tells its Person of a call (ADR 0011).
    pub notify: notify::Notify,
    /// The keys the Person bound in `keys.toml` (ADR 0005, decision 11).
    pub keys: keys::Keys,
    /// Each key of each settings file, by file: its value, and where it
    /// comes from (ADR 0016).
    pub settings: BTreeMap<String, keyed::Keyed>,
    /// Each module's settings file that the window reads, resolved, by its
    /// name, as `browser.toml` and `agents.toml`. Its module's types say
    /// what it holds.
    pub files: BTreeMap<String, serde_json::Value>,
    /// The folder the settings files are in: `~/.config/banda`.
    pub config: String,
}

/// The desk as the window makes it (ADR 0023). Its opacities are CSS
/// variables, with the sizes.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[ts(export, export_to = "look/")]
pub struct Desk {
    /// The desk is glass: there is a wallpaper for Banda's, or the system
    /// makes it.
    pub glass: bool,
    pub material: Material,
    pub sidebar: SidebarStyle,
    /// Which of macOS's materials the system's glass is there.
    pub mac_material: MacMaterial,
    /// The picture Banda's glass is made of: when the desktop's wallpaper
    /// changes, so does this.
    #[ts(optional)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wallpaper: Option<Wallpaper>,
    /// The picture for when Banda is dark, when it is another.
    #[ts(optional)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wallpaper_dark: Option<Wallpaper>,
}

/// The bar as the window draws it; its height is a CSS variable.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[ts(export, export_to = "look/")]
pub struct Bar {
    /// The widgets of each part, by id, in order (ADR 0024, decision 4):
    /// on the left after the Mark, in the middle, and on the right (ADR 0064).
    pub left: Vec<String>,
    pub center: Vec<String>,
    pub right: Vec<String>,
    /// What the new window keeps in Edit bar's tray, off its Bar, though
    /// a part lists it ([`settings::off_of`]): Banda's own the Person took
    /// off it, which then stands last on the right by itself no more (ADR
    /// 0064, decision 3), and by default the clock (#2742, row 57), which
    /// the lists keep for the old window. None is said where none is.
    #[ts(optional)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub off: Option<Vec<String>>,
}

/// The drawer, a quick Thread over the workspace (ADR 0025, decision 8).
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[ts(export, export_to = "look/")]
pub struct Drawer {
    /// How far down it drops: a share of the room under the bar.
    pub height: f64,
    /// The Harness its Thread starts on; this computer's first one when
    /// `None`.
    #[ts(optional)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub harness: Option<String>,
}

/// The overview of every workspace (ADR 0025, decision 7).
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[ts(export, export_to = "look/")]
pub struct Overview {
    /// How far it zooms the workspaces out, at most: 0.5 is half.
    pub zoom: f64,
}

/// How a Group of columns shows (ADR 0065).
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[ts(export, export_to = "look/")]
pub struct Groups {
    /// A handle on its top edge under the pointer, that carries it; off
    /// unless set.
    pub handle: bool,
    /// How its plate moves while its Agent works.
    pub working: settings::GroupWorking,
    /// How its plate calls when its Agent asks.
    pub asking: settings::GroupAsking,
    /// How strong the colours on its plate are.
    pub saturation: settings::GroupSaturation,
}

/// A picture Banda's glass is made of (ADR 0030).
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[ts(export, export_to = "look/")]
pub struct Wallpaper {
    /// The file itself, links followed.
    pub path: String,
    /// When it was last written, in milliseconds since 1970: in the page's
    /// address, so a picture rewritten in place is drawn again.
    #[ts(type = "number")]
    pub modified: u64,
    /// Where the look found it: `look.toml`, `Omarchy`, or the desktop
    /// (`GNOME`, `KDE`, …).
    pub from: &'static str,
}

/// The theme's colours, each scheme it has as CSS variables: solid, and
/// over glass while the desk is glass (ADR 0100, decision 4).
#[derive(Clone, Debug, Default, PartialEq, Serialize, TS)]
#[ts(export, export_to = "look/")]
pub struct Schemes {
    #[ts(optional)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub light: Option<BTreeMap<String, String>>,
    #[ts(optional)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dark: Option<BTreeMap<String, String>>,
    /// Light over glass: the surfaces, and shadcn's fills, lines and quiet
    /// text, thinned from light's (ADR 0036), under the theme's
    /// `[glass.tokens]`.
    #[ts(optional)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub light_glass: Option<BTreeMap<String, String>>,
    /// Dark over glass, the same way.
    #[ts(optional)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dark_glass: Option<BTreeMap<String, String>>,
}

/// One layer of the look.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[ts(export, export_to = "look/")]
pub struct Source {
    /// `defaults`, `theme`, `hyprland` or `look.toml`.
    pub layer: String,
    #[ts(optional)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[ts(optional)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub origin: Option<Origin>,
    #[ts(optional)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
}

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
    let settings: Settings = read(path, text, problems)?;
    check_settings(path, text, &settings, problems);
    Some(settings)
}

/// Reads a theme's `theme.toml` as the layer its `[shape]`, `[font]` and
/// `[glass]` make, checked as [`read_settings`] checks one; its colours
/// and tokens are `banda_theme`'s to read.
fn read_theme_file(path: &Path, text: &str, problems: &mut Vec<Problem>) -> Option<Settings> {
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

/// What `look.toml` can say, every key with its default and commented
/// out: the Banda skill's reference shows it, and it is an example too.
pub const TEMPLATE: &str = include_str!("../../look.toml");

/// One resolution: the look, and every file it read or looked for, so a
/// follower knows what to watch.
pub struct Resolved {
    pub look: Look,
    pub watched: Vec<PathBuf>,
    /// Files followed by where their links go, their size and their
    /// time, not their bytes: the wallpaper, which may be large and is
    /// named by where it goes.
    pub followed: Vec<PathBuf>,
}

/// The files the look reads: its own, the sidebar's and the keys' (ADR
/// 0016). How Banda looks is the device's but for `[notify]`, which the
/// Person means everywhere, as the sidebar and the keys bound; the mod is
/// held by the hand at this device (ADR 0101, decisions 3 and 4).
pub const FILES: [SettingsFile; 3] = [
    SettingsFile::new::<Settings>(
        "look.toml",
        || TEMPLATE.to_owned(),
        |path, text| checked(|problems| read_settings(path, text, problems)),
    )
    .class(Class::Device, &[("notify", Class::Shared)]),
    SettingsFile::of::<sidebar::SidebarSettings>().class(Class::Shared, &[]),
    SettingsFile::new::<keys::KeysSettings>(
        "keys.toml",
        || keys::TEMPLATE.to_owned(),
        |path, text| checked(|problems| keys::read_keys(path, text, problems)),
    )
    .class(Class::Shared, &[("mod", Class::Device)])
    // A key is bound with `banda keys bind`, which checks what it binds.
    .only_the_person(|_, _| {
        Some("A key is bound with banda keys bind, which says which keys only your Person binds.")
    }),
];

/// The problems `read` finds.
fn checked<T>(read: impl FnOnce(&mut Vec<Problem>) -> T) -> Vec<Problem> {
    let mut problems = Vec::new();
    read(&mut problems);
    problems
}

/// The Hyprland the device names in `device.json`, for a program with no
/// session of its own (ADR 0146, decision 3); none while its socket is
/// not there.
pub fn hyprland_named(places: &Places) -> Option<Hyprland> {
    SystemFacts::read(places.device.as_deref()?).hyprland()
}

/// Resolves the look as a machine's service does, which has no session:
/// [`resolve`], asking the Hyprland the device names.
pub fn resolve_for_service(
    places: &Places,
    also: &[SettingsFile],
    manifests: &keys::Manifests,
) -> Resolved {
    let windows = || hyprland_named(places)?.windows().ok();
    resolve(places, &windows, also, manifests)
}

/// Resolves the look on this machine. `windows` asks Hyprland for its
/// window settings, and is asked only when `look.toml` lets it. The
/// files in `also`, the modules', are watched and resolved too, into
/// [`Look::files`], or, when the look only checks them, their keys by
/// their schemas and their problems. With every manifest's actions and scopes, it makes the keys in force
/// (ADR 0071, decision 4).
pub fn resolve(
    places: &Places,
    windows: &dyn Fn() -> Option<Windows>,
    also: &[SettingsFile],
    manifests: &keys::Manifests,
) -> Resolved {
    let mut problems = Vec::new();
    let mut watched = Vec::new();
    let mut followed = Vec::new();

    let look_file = places.look_file();
    watched.push(look_file.clone());
    let mine_file = std::fs::read_to_string(&look_file)
        .ok()
        .map(|text| (look_file.clone(), text));
    let mine = mine_file
        .as_ref()
        .and_then(|(path, text)| read_settings(path, text, &mut problems));
    let mine_read = mine.is_some();
    let mine = mine.unwrap_or_default();

    // Each device starts on its own theme, "platform" (ADR 0100, decision
    // 2).
    let choice = mine
        .theme
        .as_ref()
        .map(|t| t.get_ref().clone())
        .unwrap_or_else(|| ThemeChoice::One("platform".to_owned()));

    // A theme that is not there, or whose file did not read: what was
    // wrong in it is named already.
    let missing = |name: &str, problems: &mut Vec<Problem>, before: usize| {
        let words = if problems.len() > before {
            format!("theme = \"{name}\" does not read; Banda's own shows")
        } else if name == "omarchy" {
            "theme = \"omarchy\", but Omarchy's current theme is not here; Banda's own shows"
                .to_owned()
        } else {
            format!(
                "there is no theme \"{name}\"; Banda's own shows (banda look themes lists them)"
            )
        };
        problems.push(Problem::whole(&look_file, words));
    };
    // Banda's own, light and dark, where a theme named is not there.
    let banda = |problems: &mut Vec<Problem>| match pick(places, "banda", problems, &mut Vec::new())
    {
        Some(Picked::Both(light, dark)) => (Some(light), Some(dark)),
        _ => (None, None),
    };

    // The themes of each scheme, and which scheme shows.
    let wanted = mine.mode.unwrap_or(ModeChoice::System);
    let before = problems.len();
    let (light, dark, shown) = match choice {
        ThemeChoice::One(name) => match pick(places, &name, &mut problems, &mut watched) {
            Some(Picked::Both(light, dark)) => (Some(light), Some(dark), shown_of(wanted)),
            Some(Picked::One(theme)) => match theme.palette.mode() {
                Mode::Light => (Some(theme), None, Shown::Light),
                Mode::Dark => (None, Some(theme), Shown::Dark),
            },
            None => {
                missing(&name, &mut problems, before);
                let (light, dark) = banda(&mut problems);
                (light, dark, shown_of(wanted))
            }
        },
        ThemeChoice::Pair { light, dark } => {
            // Each takes its own scheme of a theme of both, or the one a
            // theme of one has.
            let mut side = |name: &str, mode: Mode| {
                let before = problems.len();
                let picked = pick(places, name, &mut problems, &mut watched);
                if picked.is_none() {
                    missing(name, &mut problems, before);
                }
                picked.map(|picked| picked.of(mode))
            };
            let (light, dark) = match (side(&light, Mode::Light), side(&dark, Mode::Dark)) {
                (Some(light), Some(dark)) => (Some(light), Some(dark)),
                (light, dark) => {
                    let (banda_light, banda_dark) = banda(&mut problems);
                    (light.or(banda_light), dark.or(banda_dark))
                }
            };
            (light, dark, shown_of(wanted))
        }
    };

    // Sizes come from one theme: the one that shows, or the light one when
    // the system chooses.
    let sizing = match shown {
        Shown::Dark => dark.as_ref().or(light.as_ref()),
        _ => light.as_ref().or(dark.as_ref()),
    };
    let mut sources = vec![Source {
        layer: "defaults".to_owned(),
        name: None,
        origin: None,
        path: None,
    }];
    for theme in [&light, &dark].into_iter().flatten() {
        sources.push(Source {
            layer: "theme".to_owned(),
            name: Some(theme.name.clone()),
            origin: Some(theme.origin),
            path: theme.folder.as_ref().map(|f| f.display().to_string()),
        });
    }
    // Who makes the glass is known before the defaults are: it decides the
    // desk's own tint, denser over Banda's wallpaper than over the system's
    // material, which is tinted already (ADR 0030, decision 1).
    let material = mine
        .desk
        .material
        .or_else(|| sizing.and_then(|theme| theme.settings.desk.material))
        .unwrap_or(places.material);
    let mut layers = Settings::defaults(material);
    let mut keyed_layers = vec![keyed::Layer::new("defaults", &layers, None)];
    if let Some(theme) = sizing {
        let file = theme.file.as_ref();
        keyed_layers.push(keyed::Layer::new("theme", &theme.settings, file));
        layers = theme.settings.clone().over(layers);
    }
    // What the system says of itself: its accent (ADR 0100,
    // decision 1), and whether it reduces transparency or raises contrast,
    // which turns glass off while it does (ADR 0100, decision 4); and its
    // desktop's names, where this program has no session to read them in
    // (ADR 0146, decision 3).
    let device = places
        .device
        .as_ref()
        .map_or_else(SystemFacts::default, |path| {
            watched.push(path.clone());
            SystemFacts::read(path)
        });
    // The desk, which Hyprland leaves alone: glass when there is a picture
    // to make Banda's of, or when the system makes it.
    let desk = mine.desk.clone().over(layers.desk.clone());
    let wanted = desk.glass.unwrap_or(true);
    let (wallpaper, wallpaper_dark) = if wanted && material == Material::Banda {
        wallpapers(
            places,
            &desk,
            &device,
            &look_file,
            &mut problems,
            &mut followed,
        )
    } else {
        (None, None)
    };
    let glass = wanted
        && !device.plain()
        && (material == Material::System || wallpaper.is_some() || wallpaper_dark.is_some());
    // Hyprland's settings are the omarchy theme's shape (ADR 0075, decision
    // 3), and the glass changes the background, never the shape: Hyprland's
    // gaps hold, glass or not.
    if mine.hyprland.or(layers.hyprland) == Some(true)
        && let Some(found) = windows()
    {
        let found = Settings::of_hyprland(found);
        keyed_layers.push(keyed::Layer::new("hyprland", &found, None));
        layers = found.over(layers);
        sources.push(Source {
            layer: "hyprland".to_owned(),
            name: None,
            origin: None,
            path: None,
        });
    }
    if mine_read {
        sources.push(Source {
            layer: "look.toml".to_owned(),
            name: None,
            origin: None,
            path: Some(look_file.display().to_string()),
        });
    }
    keyed_layers.push(keyed::Layer::new("file", &mine, mine_file.as_ref()));
    let all = mine.clone().over(layers);

    // How solid the desk and the tiles are over glass, when it is, and
    // over Banda's the picture each scheme draws, measured as the page
    // draws it (ADR 0111): the dark one when Banda is dark.
    let over = glass.then(|| {
        let desk = share(all.desk.opacity, material.tint());
        (desk, share(all.tile.opacity, 1.0))
    });
    let one = |theme: &Option<Laid>, glass| {
        (theme.as_ref()).map(|theme| scheme(theme, &mine, &all, &device, glass))
    };
    // As `vars` gives them to the page.
    let frost =
        |value: Option<f64>, none| value.filter(|v| v.is_finite() && *v >= 0.0).unwrap_or(none);
    let (blur, saturation) = (frost(all.desk.blur, 0.0), frost(all.desk.saturation, 1.0));
    let over_glass = |theme: &Option<Laid>, picture: Option<&Wallpaper>| {
        let (desk, tile) = over?;
        let theme = theme.as_ref()?;
        let colours;
        let under = match material {
            Material::Banda => {
                colours = picture.and_then(|picture| measure::colours(picture, blur, saturation));
                Under::Wallpaper(colours.as_deref())
            }
            Material::System => Under::Ground,
        };
        Some(scheme(
            theme,
            &mine,
            &all,
            &device,
            Some((desk, tile, under)),
        ))
    };
    let schemes = Schemes {
        light: one(&light, None),
        dark: one(&dark, None),
        light_glass: over_glass(&light, wallpaper.as_ref().or(wallpaper_dark.as_ref())),
        dark_glass: over_glass(&dark, wallpaper_dark.as_ref().or(wallpaper.as_ref())),
    };

    let (sidebar, sidebar_keys) = sidebar::resolve(places, &mut problems, &mut watched);
    let (keys, keys_keys) = keys::resolve(places, manifests, &mut problems, &mut watched);
    let mut settings = BTreeMap::from([
        ("look.toml".to_owned(), keyed::keyed(&all, &keyed_layers)),
        ("sidebar.toml".to_owned(), sidebar_keys),
        ("keys.toml".to_owned(), keys_keys),
    ]);
    let mut files = BTreeMap::new();
    for file in also {
        let (value, keyed) = file.resolve(places, &mut problems, &mut watched);
        if let Some(value) = value {
            files.insert(file.name.to_owned(), value);
        }
        settings.insert(file.name.to_owned(), keyed);
    }
    let mut vars = vars(&all);
    let system = |generic: &str| {
        places
            .fontconfig
            .as_deref()
            .and_then(|folder| fonts::fc_match(generic, folder))
    };
    for (name, value) in all.font.vars(&system) {
        vars.insert(format!("--{name}"), value);
    }
    if let Some(folder) = &places.fontconfig
        && all.font.asks_the_system()
    {
        watched.push(folder.join("fonts.conf"));
    }
    Resolved {
        look: Look {
            mode: shown,
            schemes,
            vars,
            desk: Desk {
                glass,
                material,
                sidebar: desk.sidebar.unwrap_or(SidebarStyle::Panel),
                mac_material: desk.mac_material.unwrap_or(MacMaterial::Sidebar),
                wallpaper,
                wallpaper_dark,
            },
            motion: all.motion.resolve(),
            columns: all.columns.resolve(),
            bar: Bar {
                left: all
                    .bar
                    .left
                    .clone()
                    .unwrap_or_else(|| settings::owned(settings::BAR_LEFT)),
                center: all
                    .bar
                    .center
                    .clone()
                    .unwrap_or_else(|| settings::owned(settings::BAR_CENTER)),
                right: all
                    .bar
                    .right
                    .clone()
                    .unwrap_or_else(|| settings::owned(settings::BAR_RIGHT)),
                off: settings::off_of(&all.bar, &mine.bar),
            },
            drawer: Drawer {
                height: all.drawer.height.unwrap_or(0.6),
                harness: all.drawer.harness.clone(),
            },
            overview: Overview {
                zoom: all.overview.zoom.unwrap_or(0.35),
            },
            groups: Groups {
                handle: all.groups.handle.unwrap_or(false),
                working: all.groups.working.unwrap_or(settings::GroupWorking::Breath),
                asking: all.groups.asking.unwrap_or(settings::GroupAsking::Twice),
                saturation: all
                    .groups
                    .saturation
                    .unwrap_or(settings::GroupSaturation::Normal),
            },
            sources,
            problems,
            sound: all.sound.resolved(),
            sidebar,
            notify: all.notify.resolved(),
            keys,
            settings,
            files,
            config: places.config.display().to_string(),
        },
        watched,
        followed,
    }
}

/// The pictures the page draws, by their names' endings.
/// JPEG XL too: GNOME's own wallpapers are, and Electron draws it.
const DRAWN: [&str; 9] = [
    "jpg", "jpeg", "png", "webp", "avif", "jxl", "gif", "bmp", "svg",
];

/// The pictures Banda's glass is made of, light and dark: the keys, from
/// home or the config folder, else the desktop's own (ADR 0030). `None`
/// when there is none, the page could not draw it, or the dark one is the
/// light one.
fn wallpapers(
    places: &Places,
    desk: &settings::Desk,
    device: &SystemFacts,
    look_file: &Path,
    problems: &mut Vec<Problem>,
    followed: &mut Vec<PathBuf>,
) -> (Option<Wallpaper>, Option<Wallpaper>) {
    let keyed = desk.wallpaper.is_some() || desk.wallpaper_dark.is_some();
    let (light, dark, from) = if keyed {
        let named = |key: &Option<String>| {
            let named = key.as_deref()?;
            Some(match named.strip_prefix("~/") {
                Some(rest) => places.home.as_ref()?.join(rest),
                None => places.config.join(named),
            })
        };
        (
            named(&desk.wallpaper),
            named(&desk.wallpaper_dark),
            "look.toml",
        )
    } else {
        match wallpaper::of_desktop(places, device, followed) {
            Some(found) => (Some(found.light), found.dark, found.from),
            None => return (None, None),
        }
    };
    let mut picture = |path: PathBuf, dark: bool| {
        let (key, what) = if dark {
            ("desk.wallpaper-dark", "dark wallpaper")
        } else {
            ("desk.wallpaper", "wallpaper")
        };
        followed.push(path.clone());
        let unseen =
            |why: String| Problem::whole(look_file, format!("{key}: {why}, so the desk is solid"));
        let found = dunce::canonicalize(&path).ok();
        let meta = found
            .as_ref()
            .and_then(|found| std::fs::metadata(found).ok())
            .filter(|meta| meta.is_file());
        let (Some(found), Some(meta)) = (found, meta) else {
            if keyed {
                problems.push(unseen(format!("there is no picture at {}", path.display())));
            }
            return None;
        };
        let drawn = found
            .extension()
            .and_then(|ending| ending.to_str())
            .is_some_and(|ending| DRAWN.iter().any(|one| ending.eq_ignore_ascii_case(one)));
        if !drawn {
            problems.push(unseen(format!(
                "{from}'s {what} {} is not a picture Banda draws (JPEG, PNG, WebP, AVIF, JPEG XL, GIF, BMP or SVG)",
                found.display()
            )));
            return None;
        }
        let modified = meta
            .modified()
            .ok()
            .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
            .map_or(0, |since| since.as_millis() as u64);
        Some(Wallpaper {
            path: found.display().to_string(),
            modified,
            from,
        })
    };
    let light = light.and_then(|path| picture(path, false));
    let dark = dark
        .and_then(|path| picture(path, true))
        .filter(|dark| light.as_ref().is_none_or(|light| light.path != dark.path));
    (light, dark)
}

fn shown_of(wanted: ModeChoice) -> Shown {
    match wanted {
        ModeChoice::System => Shown::System,
        ModeChoice::Light => Shown::Light,
        ModeChoice::Dark => Shown::Dark,
    }
}

/// One theme's colours as CSS variables: its palette under the colours
/// an old `banda.toml` and `look.toml` replace, derived into tokens,
/// under the tokens the theme and `look.toml` set ([`tokens::scheme`]).
/// With `glass`, how solid the desk and the tiles are over it and what is
/// under it: the scheme over glass.
fn scheme(
    theme: &Laid,
    mine: &Settings,
    all: &Settings,
    device: &SystemFacts,
    glass: Option<(f64, f64, Under)>,
) -> BTreeMap<String, String> {
    fn named<'a>((key, value): (&'a String, &'a Spanned<String>)) -> (&'a str, &'a str) {
        (key, value.get_ref())
    }
    fn focus(value: &Option<Spanned<String>>) -> Option<&str> {
        value.as_ref().map(|v| v.get_ref().as_str())
    }
    tokens::scheme(
        &theme.palette,
        theme.settings.colors.iter().chain(&mine.colors).map(named),
        theme.settings.tokens.iter().chain(&mine.tokens).map(named),
        focus(&all.focus.border),
        focus(&all.focus.inactive_border),
        device,
        glass.map(|(desk, tile, under)| tokens::Glass {
            desk,
            tile,
            under,
            tokens: &theme.glass,
        }),
    )
}

/// A share as the page gets it, to the thousandth of a percent ([`vars`]);
/// `fallback` when it is none, or not from 0 to 1, which the file's
/// problems name.
fn share(value: Option<f64>, fallback: f64) -> f64 {
    value
        .filter(|v| settings::is_share(*v))
        .map_or(fallback, |v| thousandths(v * 100.0) / 100.0)
}

/// One scheme's theme, read: its palette, and what its files say of it,
/// a layer in `look.toml`'s schema.
struct Laid {
    name: String,
    origin: Origin,
    folder: Option<PathBuf>,
    palette: Palette,
    settings: Settings,
    /// The tokens its `[glass.tokens]` corrects over glass.
    glass: BTreeMap<String, String>,
    /// The theme's own file its settings were read from, so each key is
    /// known by its line; none for Banda's own.
    file: Option<(PathBuf, String)>,
}

/// The theme `name`, both schemes or the one it has, its files read;
/// what is wrong in them goes to `problems`.
fn pick(
    places: &Places,
    name: &str,
    problems: &mut Vec<Problem>,
    watched: &mut Vec<PathBuf>,
) -> Option<Picked<Laid>> {
    let mut wrong = Vec::new();
    let picked = places.theme(name, watched, &mut wrong);
    problems.extend(wrong.into_iter().map(problem_of));
    Some(laid(picked?, problems))
}

/// Reads the files of `picked`, the theme's and those of the themes it
/// extends, into its layer; problems in them go to `problems`.
fn laid(picked: Picked, problems: &mut Vec<Problem>) -> Picked<Laid> {
    // Both schemes of a theme are of the same files: read once.
    let (Picked::Both(first, _) | Picked::One(first)) = &picked;
    let mut settings = Settings::default();
    for layer in &first.layers {
        let path = layer.path.as_deref().unwrap_or(Path::new("theme.toml"));
        let read = if layer.theme_toml {
            read_theme_file(path, &layer.text, problems)
        } else {
            read_settings(path, &layer.text, problems)
        };
        let read = read.unwrap_or_default();
        // A theme that says its own window, tile or control works its
        // card and chip out of them, unless it says them too: not the
        // numbers of the theme it extends, made for another ladder.
        let (shape, tile) = (&read.shape, read.tile.radius.is_some());
        let own = tile || shape.window.is_some() || shape.control.is_some();
        let (card, small) = (shape.card.is_none(), shape.small.is_none());
        settings = read.over(settings);
        if own && card {
            settings.shape.card = None;
        }
        if own && small {
            settings.shape.small = None;
        }
    }
    let file = (first.layers.iter().rev())
        .find_map(|layer| Some((layer.path.clone()?, layer.text.to_string())));
    let with = |theme: Theme| {
        let mut settings = settings.clone();
        // Its `theme.toml`'s tokens, under an old `banda.toml`'s, as the
        // look's keys.
        for (key, value) in theme.tokens {
            (settings.tokens)
                .entry(key)
                .or_insert_with(|| Spanned::new(0..0, value));
        }
        Laid {
            name: theme.name,
            origin: theme.origin,
            folder: theme.folder,
            palette: theme.palette,
            settings,
            glass: theme.glass,
            file: file.clone(),
        }
    };
    picked.map(with)
}

/// Every theme there is, as `banda look themes` lists them: each scheme
/// of a theme of both by itself, as `<theme>-light` and `<theme>-dark`,
/// and with each what its small picture is drawn with ([`Preview`]): the
/// theme alone, solid, under nothing of `look.toml`'s.
pub fn themes(places: &Places) -> Vec<Listed> {
    let device = (places.device.as_deref()).map_or_else(SystemFacts::default, SystemFacts::read);
    let mine = Settings::default();
    let mut listed = Vec::new();
    for Found { theme, platform } in places.every_theme() {
        let schemes = match laid(theme, &mut Vec::new()) {
            Picked::Both(light, dark) => vec![light, dark],
            Picked::One(one) => vec![one],
        };
        for theme in schemes {
            let material = theme.settings.desk.material.unwrap_or(places.material);
            let all = (theme.settings.clone()).over(Settings::defaults(material));
            let colours = scheme(&theme, &mine, &all, &device, None);
            let colour = |name: &str| colours.get(name).cloned().unwrap_or_default();
            let [_, (_, tile_radius), _, (_, control_radius), _] = corners(&all);
            listed.push(Listed {
                mode: theme.palette.mode(),
                origin: theme.origin,
                folder: (theme.folder.as_ref()).map(|folder| folder.display().to_string()),
                platform,
                preview: Some(Preview {
                    desk: colour("--desk"),
                    panel: colour("--panel"),
                    tile: colour("--tile"),
                    foreground: colour("--foreground"),
                    focus: colour("--focus"),
                    primary: colour("--primary"),
                    border: colour("--border"),
                    tile_radius: thousandths(tile_radius),
                    control_radius: thousandths(control_radius),
                }),
                name: theme.name,
            });
        }
    }
    listed
}

/// What is wrong in a theme's file, as a [`Problem`].
fn problem_of(wrong: Wrong) -> Problem {
    let problem = Problem::at(&wrong.path, &wrong.text, wrong.span, wrong.message);
    if wrong.left_out {
        problem.left_out()
    } else {
        problem
    }
}

/// A pill's corner: past half of any side, so its ends are round.
const PILL: f64 = 9999.0;

/// The room inside a tile, between its edge and a card in it, as the
/// window lays them out (docs/design): a card's corner is the tile's
/// less it, so the two are concentric while that is no less than a
/// control's.
const PADDING: f64 = 8.0;

/// The five corners (ADR 0080, decision 6), in pixels: the window's and
/// a control's as the layers say them, times `[shape] roundness`; a
/// tile's the window's less the outer gap, unless `[tile] radius` says
/// it; a card's the tile's less its padding, or what `[shape] card`
/// says, and either way never below a control's, so a card holds its
/// controls (Roma, 2026-11-10); a chip's 0.6 of a control's, in whole
/// pixels, so its edge is sharp, or what `[shape] small` says but never
/// above a control's. None is below 0. With `[shape] pill`,
/// controls and chips are pills; a card's floor is still the control's
/// number.
fn corners(all: &Settings) -> [(&'static str, f64); 5] {
    let shape = &all.shape;
    let roundness = shape.roundness.unwrap_or(1.0);
    let window = shape.window.unwrap_or(0.0) * roundness;
    let control = shape.control.unwrap_or(0.0) * roundness;
    let tile = match all.tile.radius {
        Some(Corner::Step(step)) => control * step.factor(),
        Some(Corner::Pixels(px)) => px * roundness,
        None => window - all.gaps.outer.unwrap_or(0.0),
    }
    .max(0.0);
    let card = match shape.card {
        Some(card) => card * roundness,
        None => tile - PADDING,
    }
    .max(control)
    .max(0.0);
    let (control, small) = if shape.pill == Some(true) {
        (PILL, PILL)
    } else {
        let small = shape
            .small
            .map_or((control * 0.6).round(), |small| small * roundness);
        (control, small.min(control).max(0.0))
    };
    [
        ("window-radius", window),
        ("tile-radius", tile),
        ("card-radius", card),
        ("control-radius", control),
        ("small-radius", small),
    ]
}

/// The sizes as CSS variables, in pixels.
fn vars(all: &Settings) -> BTreeMap<String, String> {
    let mut vars = BTreeMap::new();
    let mut put = |name: &str, value: Option<f64>, unit: &str| {
        if let Some(value) = value.filter(|v| v.is_finite() && *v >= 0.0) {
            vars.insert(format!("--{name}"), format!("{}{unit}", thousandths(value)));
        }
    };
    for (name, corner) in corners(all) {
        put(name, Some(corner), "px");
    }
    put("tile-border", all.tile.border, "px");
    put("gap-inner", all.gaps.inner, "px");
    put("gap-outer", all.gaps.outer, "px");
    put("bar-height", all.bar.height, "px");
    put("focus-ring", all.focus.ring, "px");
    // Banda's glass: how frosted, and how vivid the wallpaper under it.
    put("desk-blur", all.desk.blur, "px");
    put("desk-saturation", all.desk.saturation, "");
    let mut put_share = |name: &str, value: Option<f64>, percent: bool| {
        if let Some(value) = value.filter(|v| settings::is_share(*v)) {
            let value = if percent {
                format!("{}%", thousandths(value * 100.0))
            } else {
                thousandths(value).to_string()
            };
            vars.insert(format!("--{name}"), value);
        }
    };
    put_share("tile-dim", all.tile.dim_inactive, false);
    // How solid the desk and the tiles are over glass, as percents for
    // color-mix(); the page uses them only where its window is glass
    // (ADR 0023).
    put_share("desk-opacity", all.desk.opacity, true);
    put_share("tile-opacity", all.tile.opacity, true);
    // How dark the shadows over glass are: a tile's, and the sidebar's.
    put_share("tile-shadow-strength", all.tile.shadow, false);
    put_share("sidebar-shadow-strength", all.desk.sidebar_shadow, false);
    // The focused tile's, glass or not (ADR 0075, decision 5).
    put_share("focus-shadow-strength", all.focus.shadow, false);
    put_share("desk-grain", all.desk.grain, false);
    // The elevations, each its shadows at the strength the theme says
    // (ADR 0113, decision 4).
    for (name, shadows, strength) in [
        ("float-shadow", elevation::FLOAT, all.shadow.float),
        ("lift-shadow", elevation::LIFT, all.shadow.lift),
    ] {
        if let Some(strength) = strength.filter(|v| settings::is_share(*v)) {
            vars.insert(format!("--{name}"), elevation::css(shadows, strength));
        }
    }
    vars
}

/// The file `file` on this machine alone, one of the look's [`FILES`] or
/// another: each of its keys, and what is wrong. `look.toml` lies over
/// its theme, so it is the look resolved, and what is wrong is anywhere
/// the look reads; `keys.toml` takes the manifests' actions.
pub fn resolve_file(
    places: &Places,
    file: &SettingsFile,
    manifests: &keys::Manifests,
) -> (keyed::Keyed, Vec<Problem>) {
    let mut problems = Vec::new();
    let keyed = match file.name {
        "look.toml" => {
            let mut look = resolve(places, &|| None, &[], manifests).look;
            problems = look.problems;
            look.settings.remove(file.name).unwrap_or_default()
        }
        "keys.toml" => keys::resolve(places, manifests, &mut problems, &mut Vec::new()).1,
        _ => file.resolve(places, &mut problems, &mut Vec::new()).1,
    };
    (keyed, problems)
}

/// Prints the look, then again each time a file it reads, or one in
/// `also`, changes or Hyprland reloads, until `emit` says to stop. A
/// broken file keeps the last good look in force, with the new problems.
pub fn follow(
    places: &Places,
    hyprland: Option<Hyprland>,
    also: &[SettingsFile],
    manifests: &keys::Manifests,
    mut emit: impl FnMut(&Look) -> bool,
) {
    // One reload waiting is as good as many: the look is read once.
    let (tell, changes) = std::sync::mpsc::sync_channel(1);
    if let Some(hyprland) = &hyprland {
        hyprland.on_reload(move || {
            let _ = tell.try_send(());
        });
    }
    let windows = || hyprland.as_ref().and_then(|h| h.windows().ok());
    let mut good: Option<Look> = None;
    let mut last: Option<Look> = None;
    let mut files = Files::default();
    loop {
        let look = files.read(|| resolve(places, &windows, also, manifests));
        let shown = kept(&mut good, look);
        if last.as_ref() != Some(&shown) {
            if !emit(&shown) {
                return;
            }
            last = Some(shown);
        }
        loop {
            match changes.recv_timeout(Duration::from_millis(250)) {
                Ok(()) => break,
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
                // No Hyprland: only the files can change.
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
                    std::thread::sleep(Duration::from_millis(250))
                }
            }
            if files.changed() {
                break;
            }
        }
    }
}

/// The files a follower last read the look from, and what they held then.
#[derive(Default)]
struct Files {
    watched: Vec<PathBuf>,
    followed: Vec<PathBuf>,
    seen: State,
}

impl Files {
    /// The look `resolve` reads now, and its files kept as they were
    /// before they were read: a save while they are read, or before the
    /// look is out, is still a change to come. Files it did not know
    /// before are kept as never seen, so they are read once more: what
    /// they held is known only after this read, which a save may have
    /// come in the midst of.
    fn read(&mut self, resolve: impl FnOnce() -> Resolved) -> Look {
        let before = state(&self.watched, &self.followed);
        let resolved = resolve();
        self.seen = if resolved.watched == self.watched && resolved.followed == self.followed {
            before
        } else {
            State::default()
        };
        self.watched = resolved.watched;
        self.followed = resolved.followed;
        resolved.look
    }

    /// Whether they hold something else than as they were read.
    fn changed(&self) -> bool {
        state(&self.watched, &self.followed) != self.seen
    }
}

/// What a follower shows of `look`: a value that does not read is left
/// out and the rest applies; a file left out whole keeps `good`, the last
/// good look, with the new problems.
fn kept(good: &mut Option<Look>, look: Look) -> Look {
    let whole = look.problems.iter().any(|problem| problem.left_out);
    match (&*good, whole) {
        (Some(good), true) => Look {
            problems: look.problems,
            ..good.clone()
        },
        _ => {
            *good = Some(look.clone());
            look
        }
    }
}

/// What tells the files a look was read from changed: those `watched` by
/// what they hold ([`fingerprint`]), those `followed` by where they lead
/// ([`targets`]).
type State = (
    Vec<Option<u64>>,
    Vec<Option<(PathBuf, u64, Option<std::time::SystemTime>)>>,
);

fn state(watched: &[PathBuf], followed: &[PathBuf]) -> State {
    (fingerprint(watched), targets(followed))
}

/// What tells a file changed: its bytes, or for a folder the names in it,
/// hashed; none if it is not there. Not its time and size: two quick saves
/// of the same length can share both. Reading a few small files costs
/// nothing, and survives editors that save by renaming and Omarchy
/// replacing its whole theme folder.
fn fingerprint(paths: &[PathBuf]) -> Vec<Option<u64>> {
    use std::hash::{Hash, Hasher};
    paths
        .iter()
        .map(|path| {
            let mut hash = std::collections::hash_map::DefaultHasher::new();
            if path.is_dir() {
                let mut names: Vec<_> = std::fs::read_dir(path)
                    .ok()?
                    .filter_map(|entry| entry.ok().map(|entry| entry.file_name()))
                    .collect();
                names.sort();
                names.hash(&mut hash);
            } else {
                std::fs::read(path).ok()?.hash(&mut hash);
            }
            Some(hash.finish())
        })
        .collect()
}

/// Where each link goes, links followed, and that file's size and time;
/// none if it goes nowhere. A picture rewritten in place is a change too.
fn targets(links: &[PathBuf]) -> Vec<Option<(PathBuf, u64, Option<std::time::SystemTime>)>> {
    links
        .iter()
        .map(|link| {
            let target = dunce::canonicalize(link).ok()?;
            let meta = std::fs::metadata(&target).ok()?;
            Some((target, meta.len(), meta.modified().ok()))
        })
        .collect()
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
