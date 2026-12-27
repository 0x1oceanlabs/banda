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
mod follow;
pub mod keyed;
pub mod keys;
pub mod later;
mod measure;
pub mod module;
pub mod motion;
pub mod notify;
mod problem;
pub mod settings;
pub mod sidebar;
pub mod sound;
mod vars;

pub use banda_theme::hyprland::{Hyprland, Windows};
use banda_theme::palette::Palette;
use banda_theme::readable::Under;
use banda_theme::{
    Found, Mode, Picked, Preview, SystemFacts, Theme, fonts, thousandths, tokens, wallpaper,
};
pub use banda_theme::{Listed, Origin, Places, path_of};
pub use file::{Class, OneFile, SettingsFile};
pub use follow::follow;
use follow::{Files, kept};
use motion::Motion;
pub use problem::{Problem, check_text, read, read_settings};
use problem::{checked, problem_of, read_theme_file};
pub(crate) use problem::{line_at, say_retired};
use serde::Serialize;
use settings::{MacMaterial, Material, ModeChoice, Settings, SidebarStyle, ThemeChoice};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use toml::Spanned;
use ts_rs::TS;
use vars::{corners, vars};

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
    /// Widget IDs for the Edit bar tray ([`settings::off_of`]). The clock
    /// starts there. Update, problems and connection stay in any part
    /// that lists them, including the default right. Omitted when empty.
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
        settings = read.unwrap_or_default().over(settings);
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
