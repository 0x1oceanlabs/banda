//! `banda modules`: what each module offers, for a Person, an Agent and
//! the skill's reference (ADR 0022, decision 1). A module says it in three
//! places, and this puts them together, for each part in the list of Apps
//! (`apps.rs`), then the window's own:
//!
//! - its manifest: its id, kind, name, version, the App API it is written
//!   to, the settings files it owns, what it needs, and its unstable marks;
//! - its engine part's `methods!` table, when it has one;
//! - its window part's `defineModule`, when it has one, which the window's
//!   tests copy into `window.json` beside the manifest, as the engine
//!   has no window.
//!
//! The serving engine reads from here which Pane kinds open as a Group
//! of their own, for the workspaces (ADR 0065, decision 7); the keys read
//! the actions and their scopes through `banda_settings` (ADR 0071,
//! decision 2).

use crate::apps::{APPS, MANIFEST, Part, WINDOW};
use banda_apps::described::AppMethods;
use banda_kernel::methods::{Takes, Tool};
use banda_kernel::{App, Method};
use banda_look::keys::{Action, Scope};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

/// How many unstable marks the modules hold (ADR 0022, decision 6). A
/// mark more fails the tests until a PR raises this and says why; a mark
/// fewer fails them until it is lowered, so the count only falls.
// list: engine-unstable-marks-ceiling
pub const CEILING: usize = 1;

/// What a manifest holds: only what no code says.
#[derive(Serialize, Deserialize)]
#[serde(
    rename_all(serialize = "camelCase", deserialize = "kebab-case"),
    deny_unknown_fields
)]
struct Manifest {
    id: String,
    /// An App's or the platform's; none for the window's own, a client's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    kind: Option<Whose>,
    name: String,
    about: String,
    version: String,
    /// The major of the App API it is written to (ADR 0062, decision 11;
    /// ADR 0082, decision 14); none for the window's own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    api: Option<u32>,
    from_banda: bool,
    /// The settings files it owns, in `~/.config/banda`.
    #[serde(default)]
    settings: Vec<String>,
    /// What it keeps in each Project's data folder for this machine alone,
    /// by name: the kernel leaves it out of the Project's file (ADR 0184,
    /// decision 2).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    stays: Vec<String>,
    /// The prefixes its tables kept from an id it had before (ADR 0085,
    /// decision 12), which its SQL reaches beside its own: its engine part
    /// tells the kernel them (`Module::legacy_prefixes`), and the tests
    /// hold the two alike.
    #[serde(default)]
    legacy_prefixes: Vec<String>,
    /// The ids it had before, the oldest first (ADR 0085, decision 12):
    /// its methods answer by one too, and what a log holds under one
    /// reads as its own. Its engine part tells the kernel them
    /// (`Module::was`), and the tests hold the two alike.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    was: Vec<String>,
    /// The names its methods had in another part's table, each the start
    /// of an old name, which the method's own name ends: `keys.settings_`
    /// for `set` that was `keys.settings_set`. Its methods answer by those
    /// too; its engine part tells the kernel them (`Module::was_methods`),
    /// and the tests hold the two alike.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    was_methods: Vec<String>,
    /// What it needs of Banda (ADR 0082, decision 2); none for the
    /// window's own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    needs: Option<Needs>,
    /// What one who only reads the machine hears of its facts (#3418):
    /// the kernel, which holds it, reads and checks the table.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    readers: BTreeMap<String, Value>,
    /// Which of its facts are one Person's own (#3425): the kernel reads
    /// and checks the table.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    own: BTreeMap<String, Value>,
    /// The paths it takes that the contract lacks yet, each with why.
    #[serde(default)]
    unstable: BTreeMap<String, String>,
}

/// Whose a part is, its manifest's `kind` (ADR 0062, decision 11): an
/// App's, in `apps/`, or the platform's, in `platform/`, which may hold
/// rights no App gets.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Whose {
    App,
    Platform,
}

/// What a part needs of Banda, as it declares it (ADR 0082, decision 2):
/// the facts it hears, and, to come, the methods and intents it calls,
/// its capabilities and what it asks of a device. Those are not built
/// yet, and a need of them is refused.
#[derive(Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Needs {
    /// What each of its listeners hears of another part, by the
    /// listener's name: the kernel refuses it one it does not declare
    /// (`ModuleProject::hears`).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    listens: BTreeMap<String, banda_kernel::Listens>,
}

/// One module, as `banda modules` prints it.
#[derive(Serialize)]
pub struct Offer {
    #[serde(flatten)]
    manifest: Manifest,
    /// Its engine part's methods; none when it has no engine part.
    engine: Option<Vec<Method>>,
    /// Its window part: its Panes, actions, sources, Watches and widgets,
    /// or, for the workspaces, the Tiling's actions alone (ADR 0087,
    /// decision 13); none when it has no part in the window.
    window: Option<Window>,
}

/// What a module's `defineModule` offers, as `window.json` copies it.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Window {
    #[serde(default)]
    panes: Vec<PaneKind>,
    actions: Vec<Action>,
    /// The scopes its actions' keys work in (ADR 0071, decision 1).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    scopes: Vec<Scope>,
    #[serde(default)]
    sources: Vec<Value>,
    #[serde(default)]
    watches: usize,
    /// Its widgets on the bar, which the look's `[bar]` places by id.
    #[serde(default)]
    bar: Vec<Widget>,
}

/// A kind of Pane a window part offers (`PaneKind`), with what the host
/// needs of it (ADR 0087, decision 13).
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct PaneKind {
    kind: String,
    /// Its icon, by the name lucide gives it, as `FileDiff`: what
    /// every client draws it by, not the page alone (ADR 0143, decision 5).
    icon: String,
    /// It opens as a Group of its own, as a Thread does (`PaneKind.grouped`;
    /// ADR 0065, decision 7).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    grouped: bool,
    /// It stands on its Project's workspace, as a Thread does
    /// (`PaneKind.home`; ADR 0065, decision 9).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(crate) home: bool,
    /// It is a list beside other Panes: its new column opens at the
    /// narrowest of the Tiling's widths (`PaneKind.narrow`; ADR 0127,
    /// decision 4).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(crate) narrow: bool,
    /// Its close ends what it shows, as a terminal's ends its program: a
    /// closed Pane of it does not come back (`PaneKind.gone`).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(crate) gone: bool,
    /// The args that make it the one Pane it is, where others change as
    /// it is used, as a Diff's scope does (`PaneKind.own`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    own: Option<Vec<String>>,
    /// This build shows it for a Project of another machine
    /// (`PaneKind.elsewhere`; ADR 0120, decision 6).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(crate) elsewhere: bool,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Widget {
    id: String,
    about: String,
}

/// The ids the part `id` had before, as its manifest says them (`was`),
/// the oldest first; none for a part the list of Apps has not.
#[cfg(test)]
pub(crate) fn was(id: &str) -> Vec<String> {
    let part = offers().into_iter().find(|offer| offer.manifest.id == id);
    part.map(|offer| offer.manifest.was).unwrap_or_default()
}

/// The names the methods of the part `id` had in another part's table, as
/// its manifest says them (`was-methods`); none for a part the list of
/// Apps has not.
#[cfg(test)]
pub(crate) fn was_methods(id: &str) -> Vec<String> {
    let part = offers().into_iter().find(|offer| offer.manifest.id == id);
    part.map(|offer| offer.manifest.was_methods)
        .unwrap_or_default()
}

/// Every part in the list of Apps, then the window's own. The files are
/// Banda's own, so a wrong one is a bug the tests catch.
pub fn offers() -> Vec<Offer> {
    APPS.iter().chain([&WINDOW]).map(offer).collect()
}

/// The Apps installed from a folder in `apps`, Banda's data's, as `banda
/// modules` prints them after Banda's own: each with its methods, as its
/// `methods.json` declares them and its MCP server lists them, and no
/// window part (ADR 0126, ADR 0148).
pub fn installed(apps: &std::path::Path) -> Vec<Offer> {
    let installed = banda_apps::installed::Installed::in_folder(apps);
    let offer = |banda_apps::installed::Install { app, tools, .. }| Offer {
        engine: Some(banda_apps::served::described(&app, &tools)),
        window: None,
        manifest: Manifest {
            id: app.id,
            kind: Some(Whose::App),
            name: app.name,
            about: app.about,
            version: app.version,
            api: Some(app.api),
            from_banda: false,
            settings: Vec::new(),
            stays: Vec::new(),
            legacy_prefixes: Vec::new(),
            was: Vec::new(),
            was_methods: Vec::new(),
            needs: Some(Needs::default()),
            readers: BTreeMap::new(),
            own: BTreeMap::new(),
            unstable: BTreeMap::new(),
        },
    };
    installed.list().into_iter().map(offer).collect()
}

/// One module's `methods!` table, as `banda methods` reads it: its name,
/// its lines, its tools, and what each line takes, where the table keeps
/// it.
pub type Table = (String, Vec<Method>, Vec<Tool>, Option<fn() -> Takes>);

/// Each engine part's `methods!` table: its module's name, its lines, and
/// its tools, and what each line takes, made when asked, for `banda
/// methods`.
pub fn tables() -> Vec<Table> {
    let table = |part: &Part| {
        let tools = part.tools.map(|tools| tools(part.id)).unwrap_or_default();
        Some((part.id.to_owned(), (part.methods?)(), tools, part.takes))
    };
    APPS.iter().filter_map(table).collect()
}

/// The same, of the Apps installed from a folder in `apps`.
pub fn installed_tables(apps: &std::path::Path) -> Vec<Table> {
    let installed = banda_apps::installed::Installed::in_folder(apps);
    let table = |banda_apps::installed::Install { app, tools, .. }| {
        let lines = banda_apps::served::described(&app, &tools);
        let tools = banda_apps::served::tools(&app, &tools);
        // An App from a folder says what a tool of its takes alone.
        (app.id, lines, tools, None)
    };
    installed.list().into_iter().map(table).collect()
}

fn offer(part: &Part) -> Offer {
    let id = part.id;
    Offer {
        manifest: toml::from_str(part.manifest)
            .unwrap_or_else(|error| panic!("{id}'s {MANIFEST}: {error}")),
        engine: part.methods.map(|methods| methods()),
        window: part.window.map(|window| {
            serde_json::from_str(window)
                .unwrap_or_else(|error| panic!("{id}'s window.json: {error}"))
        }),
    }
}

/// Each App and platform part in the list of Apps, with its version, the
/// major of the App API it is written to, and its engine part's methods:
/// what the engine's `welcome` lists and `apps.describe` answers (ADR
/// 0082, decisions 2 and 14). The window's own part is a client's, and no
/// App. The manifests are Banda's own, and the build checks each.
pub fn described() -> Vec<AppMethods> {
    APPS.iter()
        .map(|part| {
            let id = part.id;
            let manifest: Manifest = toml::from_str(part.manifest)
                .unwrap_or_else(|error| panic!("{id}'s {MANIFEST}: {error}"));
            AppMethods {
                app: App {
                    api: (manifest.api).unwrap_or_else(|| panic!("{id}'s {MANIFEST} has an api")),
                    id: manifest.id,
                    version: manifest.version,
                },
                methods: part.methods.map(|methods| methods()).unwrap_or_default(),
                events: Vec::new(),
            }
        })
        .collect()
}

/// The Pane kinds that open as a Group of their own, as the window parts
/// in the list of Apps say: the workspaces take them as the engine
/// starts. A window part that does not read is logged and left out, and
/// its kinds open in no Group, nor is a Thread's Pane found by its Thread
/// for an Agent's Panes: where a Pane opens never stops the engine, and
/// its tests catch the wrong file.
pub fn grouped_kinds() -> BTreeSet<String> {
    grouped_in(APPS)
}

/// The kinds of Pane a fact holds for (`home`, `narrow`, `gone`,
/// `elsewhere`), as the window parts in the list of Apps say; read as
/// `grouped_kinds` is.
pub(crate) fn kinds_with(fact: impl Fn(&PaneKind) -> bool) -> BTreeSet<String> {
    kinds_in(APPS, fact)
}

/// Every kind of Pane the window parts in the list of Apps have; read as
/// `grouped_kinds` is.
pub fn pane_kinds() -> BTreeSet<String> {
    kinds_in(APPS, |_| true)
}

fn grouped_in(parts: &[Part]) -> BTreeSet<String> {
    kinds_in(parts, |pane| pane.grouped)
}

/// The args each kind calls its own (`PaneKind.own`), by its kind, for
/// those that say them; read as `grouped_kinds` is.
pub(crate) fn own_args() -> BTreeMap<String, Vec<String>> {
    (panes_in(APPS).into_iter())
        .filter_map(|pane| Some((pane.kind, pane.own?)))
        .collect()
}

fn kinds_in(parts: &[Part], wanted: impl Fn(&PaneKind) -> bool) -> BTreeSet<String> {
    (panes_in(parts).into_iter())
        .filter(|pane| wanted(pane))
        .map(|pane| pane.kind)
        .collect()
}

fn panes_in(parts: &[Part]) -> Vec<PaneKind> {
    let mut panes = Vec::new();
    for part in parts {
        let Some(window) = part.window else {
            continue;
        };
        match serde_json::from_str::<Window>(window) {
            Ok(window) => panes.extend(window.panes),
            Err(error) => tracing::error!(
                %error,
                app = part.id,
                "a window.json does not read: its Panes open in no Group of their own"
            ),
        }
    }
    panes
}

/// The unstable marks: `module.mark`, and why.
pub fn marks(offers: &[Offer]) -> Vec<(String, &str)> {
    offers
        .iter()
        .flat_map(|offer| {
            let id = &offer.manifest.id;
            offer
                .manifest
                .unstable
                .iter()
                .map(move |(mark, why)| (format!("{id}.{mark}"), why.as_str()))
        })
        .collect()
}

/// The skill's `modules` topic: each module, the files it owns, its
/// actions and keys, and what an Agent may call (ADR 0022, step 5). The
/// tests write it to `engine/skill/`, where the skill gathers its topics.
#[cfg(test)]
fn topic(offers: &[Offer]) -> String {
    use std::fmt::Write as _;

    let mut text = format!(
        "---\n\
         name: modules\n\
         description: Banda's modules - what each is, the settings files it owns, its actions and their keys, and what an Agent may call.\n\
         ---\n\n\
         # Modules\n\n\
         <!-- Written by banda's tests from each module's {MANIFEST} and code: do not edit. -->\n\n\
         Banda's work is done by modules. `banda modules` prints all of this \
         as JSON, one line per module; `banda modules --unstable` lists the \
         paths a module takes that are not in the contract yet. `banda \
         methods` lists what you can ask with `banda call`, a line a method, \
         `banda methods <module>` one module's, and `banda methods <method>`, \
         or a tool's name, says what it takes, with a call to start from. A \
         tool is a command too, by its name: `banda tasks --scope person`, \
         its flags the tool's fields, which `banda <tool> --help` lists.\n",
    );
    for offer in offers {
        let Manifest {
            id,
            name,
            about,
            settings,
            ..
        } = &offer.manifest;
        write!(text, "\n## {name} (`{id}`)\n\n{about}\n").unwrap();
        if !settings.is_empty() {
            let files: Vec<String> = settings.iter().map(|f| format!("`{f}`")).collect();
            write!(text, "\nIts settings: {}.\n", files.join(", ")).unwrap();
        }
        let actions: Vec<&Action> = offer
            .window
            .iter()
            .flat_map(|window| &window.actions)
            .filter(|a| !a.unlisted)
            .collect();
        if !actions.is_empty() {
            text.push_str(
                "\nIts actions, which `keys.toml` binds by id, with their keys \
                 under Banda's own mod, Alt; `keys.toml`'s `mod` moves them:\n\n",
            );
            for action in actions {
                writeln!(text, "{}", line_of(action)).unwrap();
            }
        }
        let scopes: Vec<String> = (offer.window.iter().flat_map(|w| &w.scopes))
            .map(|scope| {
                let field = if scope.field { ", a field" } else { "" };
                let held = if scope.mod_held {
                    ", whose keys work with the mod still held too"
                } else {
                    ""
                };
                format!("`{}` (the {}{field}{held})", scope.id, scope.title)
            })
            .collect();
        if !scopes.is_empty() {
            write!(
                text,
                "\nIts scopes, whose actions' keys work while the focus is in \
                 them and are bound in their own table of `keys.toml`: {}.\n",
                scopes.join(", ")
            )
            .unwrap();
        }
        let widgets: Vec<&Widget> = offer.window.iter().flat_map(|w| &w.bar).collect();
        if !widgets.is_empty() {
            text.push_str("\nIts widgets on the bar, which `[bar]` in look.toml places by id:\n\n");
            for widget in widgets {
                writeln!(text, "- `{}`: {}", widget.id, widget.about).unwrap();
            }
        }
        let Some(methods) = &offer.engine else {
            continue;
        };
        let names: Vec<String> = methods.iter().map(|m| format!("`{}`", m.name)).collect();
        write!(
            text,
            "\nIts methods, `banda call {id}.<method>`: {}.\n",
            names.join(", ")
        )
        .unwrap();
        // A tool an Agent does seldom is a command of `banda` alone (ADR
        // 0173, decision 4).
        let said = [
            (
                false,
                "\nWhat an Agent in a Task may call as a tool of `banda mcp`:\n\n",
            ),
            (
                true,
                "\nWhat an Agent does seldom, each a command by its name, `banda <name> --help`, \
                 and a tool in Codex alone:\n\n",
            ),
        ];
        for (seldom, head) in said {
            let tools = (methods.iter())
                .filter(|m| m.seldom == seldom)
                .filter_map(|m| Some((m.tool?, m)));
            for (at, (tool, method)) in tools.enumerate() {
                if at == 0 {
                    text.push_str(head);
                }
                writeln!(text, "- `{tool}`: {}", method.about).unwrap();
            }
        }
    }
    text
}

/// An action's line in the skill's topic: its title, its id, the keys
/// it takes with Alt the mod, and what it takes.
#[cfg(test)]
fn line_of(action: &Action) -> String {
    let mut line = format!("- {} (`{}`)", action.title, action.id);
    if !action.keys.is_empty() {
        let keys: Vec<String> = action
            .keys
            .iter()
            .map(|key| {
                let text = key.real(banda_look::keys::Mod::default()).text();
                // What the key gives its action, as the launcher's T its kind.
                match &key.args {
                    Some(args) => {
                        let given: Vec<String> = args
                            .values()
                            .map(|value| {
                                value
                                    .as_str()
                                    .map_or_else(|| value.to_string(), str::to_owned)
                            })
                            .collect();
                        format!("{text} for {}", given.join(", "))
                    }
                    None => text,
                }
            })
            .collect();
        line.push_str(&format!(", {}", keys.join(" or ")));
    }
    if let Some(scope) = &action.scope {
        line.push_str(&format!(", `{}`", banda_look::keys::table_of(Some(scope))));
    }
    if let Some(verb) = &action.answers {
        line.push_str(&format!("; answers Banda's verb `{verb}`"));
    }
    let takes = action.takes();
    if !takes.is_empty() {
        let args: Vec<String> = takes
            .iter()
            .map(|(name, about)| format!("`{name}` ({about})"))
            .collect();
        line.push_str(&format!("; takes {}", args.join(", ")));
    }
    line
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn each_module_is_named_once() {
        let offers = offers();
        let ids: Vec<&str> = offers.iter().map(|o| o.manifest.id.as_str()).collect();
        let named: std::collections::BTreeSet<&str> = ids.iter().copied().collect();
        assert_eq!(named.len(), ids.len(), "{ids:?}");
        for offer in &offers {
            let Manifest {
                id,
                name,
                about,
                version,
                ..
            } = &offer.manifest;
            assert!(
                !name.is_empty() && !about.is_empty() && !version.is_empty(),
                "{id}'s {MANIFEST}"
            );
        }
    }

    /// The glossary's table of modules is the modules there are, each by
    /// its id and the name its `app.toml` gives it (ADR 0189, decisions 5
    /// and 7). The build holds each id to its folder, and a method's
    /// prefix is its part's id.
    #[test]
    fn the_glossary_names_each_module_as_its_manifest_does() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../GLOSSARY.md");
        let text = (std::fs::read_to_string(&path))
            .unwrap_or_else(|error| panic!("{}: {error}", path.display()));
        let rows = (text.lines())
            .skip_while(|line| !line.starts_with("<!-- The table of modules:"))
            .skip(4)
            .take_while(|line| line.starts_with('|'));
        let table: BTreeMap<String, String> = rows
            .map(|row| {
                let cells: Vec<&str> = row.split('|').map(str::trim).collect();
                match cells[..] {
                    ["", id, name, _, ""] => (id.trim_matches('`').to_owned(), name.to_owned()),
                    _ => {
                        panic!("GLOSSARY.md's table of modules: a row of three cells, not {row:?}")
                    }
                }
            })
            .collect();
        let modules: BTreeMap<String, String> = (offers().into_iter())
            .map(|offer| (offer.manifest.id, offer.manifest.name))
            .collect();
        assert_eq!(
            table, modules,
            "GLOSSARY.md's table of modules, and their app.toml"
        );
    }

    /// The kernel lets a module's SQL reach the legacy prefixes its engine
    /// part tells it, and reads its log and answers its methods by the
    /// ids it tells it, so its manifest says the same (ADR 0085, decision
    /// 12); a module with no engine part has neither. Each engine part
    /// as the list of Apps builds it.
    #[test]
    fn a_module_s_legacy_prefixes_and_ids_before_are_the_ones_its_engine_part_tells() {
        let parts = crate::apps::on_a_test_host(crate::apps::scanned::parts);
        for offer in offers() {
            let Manifest {
                id,
                legacy_prefixes,
                was,
                was_methods,
                ..
            } = &offer.manifest;
            let part = parts.iter().find(|(_, part)| part.name() == id);
            let reached = part.map_or(&[][..], |(_, part)| part.legacy_prefixes());
            assert_eq!(legacy_prefixes, reached, "{id}'s {MANIFEST}");
            let told = part.map_or(&[][..], |(_, part)| part.was());
            assert_eq!(was, told, "{id}'s {MANIFEST}");
            let moved = part.map_or(&[][..], |(_, part)| part.was_methods());
            assert_eq!(was_methods, moved, "{id}'s {MANIFEST}");
            // An old name is another module's: `keys.settings_`, not a
            // whole module's prefix nor its own.
            for was in was_methods {
                let (of, rest) = was.split_once('.').unwrap_or_default();
                assert!(
                    !of.is_empty() && !rest.is_empty() && of != id,
                    "{id}: {was}"
                );
            }
        }
    }

    /// The manifest an engine part hands the kernel, which reads in it
    /// what the part may hear of another (ADR 0082, decision 2), what it
    /// gives readers of the machine's log and what is a Person's own, is
    /// its `app.toml` and no other text; one that says none of them may
    /// hand none. Only a part of the machine writes in that log.
    #[test]
    fn the_manifest_an_engine_part_hands_the_kernel_is_its_app_toml() {
        let parts = crate::apps::on_a_test_host(crate::apps::scanned::parts);
        for (offer, listed) in offers().iter().zip(APPS) {
            let id = &offer.manifest.id;
            let Some((_, part)) = parts.iter().find(|(_, part)| part.name() == id) else {
                continue;
            };
            let hears = (offer.manifest.needs.as_ref()).is_some_and(|n| !n.listens.is_empty());
            let gives = !offer.manifest.readers.is_empty();
            let owns = !offer.manifest.own.is_empty();
            let handed = part.manifest();
            assert!(
                handed == listed.manifest || (handed.is_empty() && !hears && !gives && !owns),
                "{id}'s Module::manifest is its {MANIFEST}"
            );
            let machines = part.scope() == banda_kernel::Scope::Machine;
            assert!(machines || !gives, "{id} has no facts in the machine's log");
        }
    }

    /// The field `[own]` says names whose a fact is, and the kinds it
    /// leaves open, are ones the part's facts have: misspelt, a Person's
    /// own would be told to all.
    #[test]
    fn what_a_part_says_is_a_persons_own_is_in_its_facts() {
        let mut says = 0;
        for offer in offers()
            .iter()
            .filter(|offer| !offer.manifest.own.is_empty())
        {
            let (id, own) = (&offer.manifest.id, &offer.manifest.own);
            let generated = "../sdk/contract/src/generated";
            let facts = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join(format!("{generated}/{id}/Fact.ts"));
            let facts = std::fs::read_to_string(facts).unwrap();
            let whose = own["whose"].as_str().unwrap();
            let fields = [format!("{whose}:"), format!("{whose}?:")];
            let names = |fact: &&str| {
                let words: Vec<&str> = fact.split_whitespace().collect();
                (words.windows(2))
                    .any(|two| fields.iter().any(|f| f == two[0]) && two[1] == "PersonId,")
            };
            let named: Vec<&str> = (facts.split("\"kind\": \"").skip(1).filter(names))
                .map(|fact| fact.split('"').next().unwrap())
                .collect();
            let open: Vec<&str> = (own.get("open").and_then(Value::as_array).into_iter())
                .flatten()
                .map(|kind| kind.as_str().unwrap())
                .collect();
            for kind in &open {
                assert!(named.contains(kind), "{id}: {kind} names no {whose}");
            }
            assert!(named.len() > open.len(), "{id}: no fact is a Person's own");
            says += 1;
        }
        assert!(says > 0, "the agents App says one");
    }

    /// What the workspaces open as a Group of its own is what the window's
    /// code says, through the files its tests write: a Thread's Pane alone
    /// (ADR 0065, decision 7).
    /// The welcome lists every App and platform part in the list, the
    /// window's own not, each with its manifest's version and API, and
    /// `apps.describe` gives each its engine part's methods.
    #[test]
    fn the_apps_described_are_the_list_s_with_their_methods() {
        let described = described();
        let ids: Vec<&str> = described.iter().map(|d| d.app.id.as_str()).collect();
        let listed: Vec<&str> = APPS.iter().map(|part| part.id).collect();
        assert_eq!(ids, listed);
        for (app, part) in described.iter().zip(APPS) {
            let manifest: toml::Table = toml::from_str(part.manifest).unwrap();
            assert_eq!(Some(app.app.version.as_str()), manifest["version"].as_str());
            assert_eq!(Some(i64::from(app.app.api)), manifest["api"].as_integer());
            let methods = part.methods.map(|methods| methods()).unwrap_or_default();
            assert_eq!(app.methods, methods, "{}", part.id);
        }
        let terminal = described.iter().find(|d| d.app.id == "terminal").unwrap();
        assert!(terminal.methods.iter().any(|m| m.name == "open"));
    }

    #[test]
    fn a_threads_pane_alone_opens_as_a_group_of_its_own() {
        assert_eq!(grouped_kinds(), BTreeSet::from(["agents.task".to_owned()]));
    }

    /// What stands on its Project's workspace is what the window's code
    /// says: a Thread's Pane alone (ADR 0065, decision 9).
    #[test]
    fn a_threads_pane_alone_stands_on_its_projects_workspace() {
        assert_eq!(
            kinds_with(|pane| pane.home),
            BTreeSet::from(["agents.task".to_owned()])
        );
    }

    /// What this build shows for a Project of another machine is what the
    /// window's code says, and a browser is not of them yet: it loads
    /// from this device, where another machine's own addresses are not
    /// (ADR 0120, decision 6).
    #[test]
    fn the_kinds_shown_for_another_machines_project_are_those_the_window_says() {
        let kinds = kinds_with(|pane| pane.elsewhere);
        for kind in ["agents.task", "git.diff", "files.file", "apps.view"] {
            assert!(kinds.contains(kind), "{kind}");
        }
        assert!(!kinds.contains("browser.browser"));
    }

    /// The files of `engine/src` that name a kind of Pane outside their
    /// tests, and the kind. `banda files` opens the files App's tree by its
    /// kind, until that App says it (#3629). The list only falls.
    // list: engine-pane-kinds
    const NAMES_A_KIND: &[(&str, &str)] = &[("files.rs", "files.tree")];

    /// The engine names no kind of Pane outside its tests: what a Pane is,
    /// and which one a tap on a Task's call opens, are its App's to say
    /// (`counts.rs` in the agents module, #2745).
    #[test]
    fn the_engine_names_no_kind_of_pane() {
        let kinds = pane_kinds();
        let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        fn sources(folder: &Path, found: &mut Vec<std::path::PathBuf>) {
            for entry in std::fs::read_dir(folder).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    sources(&path, found);
                } else if path.extension().is_some_and(|rs| rs == "rs") {
                    found.push(path);
                }
            }
        }
        let mut found = Vec::new();
        sources(&src, &mut found);
        let quoted: Vec<(String, &String)> = (kinds.iter())
            .map(|kind| (format!("\"{kind}\""), kind))
            .collect();
        let mut named = BTreeSet::new();
        for path in found {
            let text = std::fs::read_to_string(&path).unwrap();
            let file = path.strip_prefix(&src).unwrap().display().to_string();
            // What runs: no test, nor a comment.
            for line in crate::cut::spoken(&text) {
                for (said, kind) in &quoted {
                    if line.contains(said.as_str()) {
                        named.insert((file.clone(), (*kind).clone()));
                    }
                }
            }
        }
        let listed: BTreeSet<(String, String)> = (NAMES_A_KIND.iter())
            .map(|(file, kind)| ((*file).to_owned(), (*kind).to_owned()))
            .collect();
        assert_eq!(named, listed, "ask the App that has the Pane");
    }

    /// A kind of Pane an Agent may open is one a window part offers, and
    /// each is handed once: a name that is no Pane's would open nothing.
    #[test]
    fn each_kind_an_agent_may_open_is_a_pane_a_window_part_offers() {
        let offered = kinds_in(APPS, |_| true);
        let handed: Vec<&str> = (crate::apps::agent_panes().iter())
            .map(|pane| pane.kind)
            .collect();
        for kind in &handed {
            assert!(offered.contains(*kind), "{kind}");
        }
        assert_eq!(
            handed,
            [
                "agents.task",
                "browser.browser",
                // Opens none, and is seen without where its page stands
                // (#4890).
                "browser.site",
                "files.file",
                "files.tree",
                "git.diff",
                // Shows a pull request (ADR 0154, decision 8).
                "pulls.pull",
                // Shows an issue (ADR 0154, decision 8).
                "pulls.issue",
                // With a line typed and not run alone (ADR 0151).
                "terminal.terminal"
            ]
        );
        // A browser's tabs are the Person's but those the Project's Agents
        // opened: its kind says what an Agent sees of it, or the wall
        // would show them whole (ADR 0083, decision 4).
        let browser = crate::apps::agent_panes()[1];
        assert!(browser.seen.is_some());
    }

    /// What opens at the narrowest of the Tiling's widths is what the
    /// window's code says: Files alone.
    #[test]
    fn files_alone_is_a_list_beside_other_panes() {
        assert_eq!(
            kinds_with(|pane| pane.narrow),
            BTreeSet::from(["files.tree".to_owned()])
        );
    }

    /// What does not come back once closed is what the window's code
    /// says: a terminal alone, whose close ended its program.
    #[test]
    fn a_terminal_alone_is_gone_once_closed() {
        let gone = BTreeSet::from(["terminal.terminal".to_owned()]);
        assert_eq!(kinds_with(|pane| pane.gone), gone);
    }

    /// A Diff and Files are told by the folder alone, as the window's code
    /// says, so two arrangements that join show the Person one.
    #[test]
    fn a_diff_and_files_are_one_for_each_folder() {
        let own = own_args();
        let copy = Some(vec!["copy".to_owned()]);
        assert_eq!(own.get("git.diff"), copy.as_ref());
        assert_eq!(own.get("files.tree"), copy.as_ref());
        // One with no Thread yet is told by all its args.
        assert_eq!(own.get("agents.task"), None);
    }

    /// A window part that does not read groups nothing, and the engine
    /// still starts; the others' kinds still count.
    #[test]
    fn a_window_part_that_does_not_read_is_left_out_of_the_grouped_kinds() {
        let part = |id, window| Part {
            id,
            manifest: "",
            window: Some(window),
            methods: None,
            tools: None,
            takes: None,
        };
        let parts = [
            part("broken", "{"),
            part(
                "other",
                r#"{ "panes": [{ "kind": "broken.pane", "icon": "Bot", "grouped": 1 }], "actions": [] }"#,
            ),
            part(
                "a",
                r#"{ "panes": [{ "kind": "a.one", "icon": "Bot", "grouped": true }, { "kind": "a.two", "icon": "Bot" }], "actions": [] }"#,
            ),
        ];
        assert_eq!(grouped_in(&parts), BTreeSet::from(["a.one".to_owned()]));
    }

    #[test]
    fn a_module_owns_the_settings_files_its_crate_describes() {
        let mut said: Vec<(String, Vec<String>)> = offers()
            .into_iter()
            .filter(|offer| !offer.manifest.settings.is_empty())
            .map(|offer| (offer.manifest.id, offer.manifest.settings))
            .collect();
        let mut described: Vec<(String, Vec<String>)> = (crate::apps::HANDED.iter())
            .filter(|part| !part.files.is_empty())
            .map(|part| {
                let names = part.files.iter().map(|file| file.name.to_owned()).collect();
                (part.id.to_owned(), names)
            })
            .collect();
        said.sort();
        described.sort();
        assert_eq!(said, described, "each {MANIFEST}'s settings, its crate's");
    }

    #[test]
    fn each_unstable_mark_says_why_and_the_count_holds_its_ceiling() {
        let offers = offers();
        let marks = marks(&offers);
        for (mark, why) in &marks {
            assert!(!why.trim().is_empty(), "{mark}: an unstable mark says why");
        }
        assert_eq!(
            marks.len(),
            CEILING,
            "{} unstable marks, ceiling {CEILING}: lower it as they fall; a PR that raises it says why",
            marks.len()
        );
    }

    #[test]
    fn the_skill_lists_the_modules() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("skill/modules.md");
        let text = topic(&offers());
        if std::fs::read_to_string(&path).ok().as_deref() != Some(text.as_str()) {
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, &text).unwrap();
            panic!(
                "{} was stale: written; review it and run again",
                path.display()
            );
        }
    }
}
