//! One list of Apps (ADR 0062, decision 11; ADR 0082, decision 2): every
//! App and platform part with a manifest, as `build.rs` scans them from
//! `apps/` and `platform/`, the Apps first, each bucket by its folders'
//! names. The scan writes the list; this file says what an entry holds,
//! and how this engine builds each engine part. `banda modules` and the
//! serving engine read the list, and its tests hold the lists still kept
//! by hand to it: the crates the `Cargo.toml` files name, and the
//! window's modules. They write the contract's list of methods. The
//! settings take each part's files and window part from it
//! ([`SETTINGS`]), and name no App.

use crate::places::{Places, channel, from_checkout};
use banda_agents::{Agents, Pipe};
use banda_apps::Apps;
use banda_browser::Browser;
use banda_bytes::Bytes;
use banda_files::Files;
use banda_git::Git;
use banda_harnesses::{Harnesses, HarnessesModule};
use banda_kernel::methods::MethodTable;
use banda_kernel::methods::{Takes, Tool};
use banda_kernel::{Hands, KernelBuilder, Method, Working};
use banda_keys::KeysModule;
use banda_look::module::LookModule;
use banda_machines::{Machine, Machines};
use banda_network::{NetworkModule, Paired};
use banda_notifications::Notifications;
use banda_problems::Problems;
use banda_pulls::Pulls;
use banda_screen::Screen;
use banda_settings::{Settings, SettingsModule};
use banda_sharing::{Never, Sharing};
use banda_terminal::Terminals;
use banda_updates::Updates;

/// The updater's program, beside the engine's (ADR 0131).
const UPDATER: &str = if cfg!(windows) {
    "banda-update.exe"
} else {
    "banda-update"
};
use banda_updates::restart::Restart;
use banda_workspaces::Workspaces;

/// One App or platform part, as the scan found it, or the window's own.
pub struct Part {
    /// Its id, which is its folder's name.
    pub id: &'static str,
    /// Its manifest, as written.
    pub manifest: &'static str,
    /// Its window part, as the window's tests copy it into `window.json`
    /// for the engine, which has no window; none when it has none.
    pub window: Option<&'static str>,
    /// Its engine part's `methods!` table; none when it has no engine part.
    pub methods: Option<fn() -> Vec<Method>>,
    /// Its table's tools, each with the schema of what it takes, by the
    /// module's name; none when it has no engine part.
    pub tools: Option<fn(&str) -> Vec<Tool>>,
    /// What each line of its table takes, by the line's name; none when
    /// it has no engine part.
    pub takes: Option<fn() -> Takes>,
}

/// The parts whose lines in the engine's log are other programs' words, by
/// their names there: an App's server and worker, the browser's download
/// and its driver, a Harness, ssh, another machine's banda, and the system
/// as it opens Banda's app. No Person is given one. It names them till they
/// log those words as a value, which [`Problems`] leaves out by itself.
const LOGS_OTHERS: [&str; 8] = [
    "banda::service::app",
    "banda_apps::server",
    "banda_apps::worker",
    "banda_browser::chromium",
    "banda_browser::driver",
    "banda_harnesses::acp",
    "banda_network::bringing",
    "banda_network::ssh",
];

/// What this engine builds the engine parts from: this host's places and
/// what its parts share (refactor.md's `HostContext`).
pub struct HostContext<'a> {
    pub places: &'a Places,
    /// The one list of Harnesses, which agents and harnesses both read
    /// again as its file changes.
    pub harnesses: &'a Harnesses,
    /// How each Thread's session reaches the engine: this program's
    /// `banda mcp` (ADR 0019).
    pub pipe: &'a Pipe,
    /// What the fence keeps read-only from Agents, where it holds: every
    /// Banda's config and gh's, and where the links in them lead
    /// (`banda_environments::Fenced::kept`).
    pub kept: &'a [std::path::PathBuf],
    /// What this machine is called and drawn by, which the machines
    /// module keeps current and the engine's `welcome` says.
    pub machine: &'a Machine,
    /// The count of the Turns that run, which each holds one of while it
    /// runs and the engine keeps its machine awake by (ADR 0097).
    pub working: &'a Working,
    /// The tokens the bytes module gives, which the routes beside the API
    /// serve (ADR 0106, step 4a).
    pub bytes: &'a Bytes,
    /// The terminals open and the Person's last key in one, which the
    /// terminal module tells and the updates module waits on (ADR 0119).
    pub hands: &'a Hands,
    /// How the updates module asks the engine to move onto a new copy.
    pub restart: &'a Restart,
    /// The apps module, over what this engine runs: Banda's own and the
    /// installed Apps it serves, which the engine takes as modules too.
    pub apps: &'a Apps,
    /// This machine's host key and the devices it paired, which the
    /// engine's door asks and the network module changes (ADR 0124).
    pub devices: &'a Paired,
    /// The windows that hear which Tasks to tell of, which the engine tells
    /// (ADR 0196).
    pub windows: &'a banda_notifications::Windows,
    /// The streams of what waits for each Person, which the engine opens
    /// once its kernel is (P4-5b).
    pub inboxes: &'a banda_calls::Inboxes,
    /// What the agents part's Tasks do now, which it says as it is built
    /// and each Person's inbox hears (P4-5b).
    pub doings: &'a banda_agents::HeardDoings,
    /// What the terminal part's terminals call for, which it says as it is
    /// built and each Person's inbox hears (P4-5b).
    pub calls: &'a banda_terminal::HeardCalls,
    /// Each Project's pull requests, which the pulls part keeps there and
    /// each Person's inbox hears (#5294).
    pub pulls: &'a banda_pulls::HeardPulls,
    /// The Node this host runs what Banda carries on, when it has one:
    /// the adapters, an App's worker and the browser's driver.
    pub node: Option<&'a banda_system::host::Node>,
    /// Who lays a Visual's page out on this machine: the browser's part
    /// says so as it is built, and the agents' asks it (ADR 0132,
    /// decision 7).
    pub lays: &'a banda_agents::laying::LaysOut,
    /// The roads a Task's move takes, which the engine says once its
    /// kernel is open (ADR 0125).
    pub carries: &'a banda_agents::moving::Carries,
    /// The terminals the engine before handed over as it restarted, and
    /// how this one hands its own to the next (ADR 0175, decision 5).
    #[cfg(unix)]
    pub handover: &'a banda_terminal::Handover,
}

include!(concat!(env!("OUT_DIR"), "/apps.rs"));

/// Banda's settings, over what each part of the list hands them (ADR
/// 0062, B2): its settings files and its window part, in the order the
/// scan writes them ([`HANDED`]).
pub const SETTINGS: Settings = Settings::over(HANDED);

/// The kinds of Pane an Agent may open, as each App that has one says,
/// with its own rule for their args: the workspaces take them as the
/// engine starts, and name no App for them (#1798, step 3).
pub(crate) fn agent_panes() -> Vec<banda_workspaces::AgentPane> {
    [
        &banda_agents::AGENT_PANES[..],
        &banda_browser::AGENT_PANES,
        &banda_files::AGENT_PANES,
        &banda_git::AGENT_PANES,
        &banda_pulls::AGENT_PANES,
        &banda_terminal::AGENT_PANES,
    ]
    .concat()
}

/// What makes a Project's Copies (ADR 0145, decision 8): git's worktree,
/// which the kernel takes as its port and names no App for.
pub(crate) fn copier() -> impl banda_kernel::Copier {
    banda_git::copy::Worktrees
}

/// What says who started a Task (ADR 0179, decision 21): the agents
/// module's rows, which the kernel takes as its port and names no App for.
pub(crate) fn starters() -> impl banda_kernel::Starters {
    banda_agents::starters::Starters
}

/// How many steps each engine part's ledger of migrations has, for the
/// parts that have one, as `banda --version` says them (ADR 0092,
/// decision 6). A part's ledger is its own to write, and is read only
/// from a part built on a host, which `--version` has none of: so a test
/// writes each length in `migrations.in`, and fails once when it changed.
pub const MIGRATIONS: &[(&str, usize)] = include!("migrations.in");

/// The lines of the `methods!` table of the part `build` makes.
const fn table_of<M: MethodTable>(_build: fn(&HostContext<'_>) -> M) -> fn() -> Vec<Method> {
    M::method_list
}

/// The tools of the `methods!` table of the part `build` makes.
const fn tools_of<M: MethodTable>(_build: fn(&HostContext<'_>) -> M) -> fn(&str) -> Vec<Tool> {
    M::tool_list
}

/// What each line of the `methods!` table of the part `build` makes takes.
const fn takes_of<M: MethodTable>(_build: fn(&HostContext<'_>) -> M) -> fn() -> Takes {
    M::takes_list
}

/// The TypeScript type a part's `methods!` table writes, its folder, and
/// the type of the facts it names with that type's folder.
#[cfg(test)]
type Typed = (
    &'static str,
    &'static str,
    Option<(&'static str, &'static str)>,
);

/// What the `methods!` table of the part `build` makes writes ([`Typed`]).
#[cfg(test)]
const fn typed<M: MethodTable>(_build: fn(&HostContext<'_>) -> M) -> Typed {
    (M::TS, M::DIR, M::FACTS)
}

/// How this engine builds each engine part, by its App's id. The list
/// serves one for each App with an engine part: an App with no builder
/// here fails the build, and a builder with no App is code nothing calls,
/// which clippy refuses.
/// The look's places on this machine, in this Banda's config folder, with
/// what the window writes of the system, for the theme (ADR 0100,
/// decision 1): `banda look` and the engine's look read the same.
pub fn look_places(places: &Places) -> banda_look::Places {
    banda_look::Places {
        device: Some(places.state.join("device.json")),
        ..banda_look::Places::from_env(places.config.clone())
    }
}

mod build {
    use super::*;

    /// Which devices at the door are this machine's own window, as it
    /// paired itself: the settings and the keys let it change what is the
    /// window's, as they let a program on the machine.
    fn own_window(host: &HostContext<'_>) -> banda_settings::module::OwnWindow {
        let devices = host.devices.clone();
        banda_settings::module::OwnWindow::new(
            move |device| devices.here(device),
            host.machine.named(),
        )
    }

    pub fn agents(host: &HostContext<'_>) -> Agents {
        let agents = Agents::new(host.harnesses.clone())
            .config_in(host.places.config.clone())
            .modes_chosen_in(host.places.modes_chosen())
            .offers_kept_in(host.places.state.join(banda_agents::offers::FILE))
            .piped(host.pipe.clone())
            .counted_in(host.working.clone())
            .served_by(host.bytes.clone())
            .laid_out_by(
                host.lays
                    .clone()
                    .looking(std::sync::Arc::new(look_of(host.places))),
            )
            .carried_by(host.carries.clone())
            // `BANDA_AUTO_TITLE=off` keeps the first message's titles, for
            // the end-to-end tests (ADR 0118).
            .names_new_threads(
                std::env::var("BANDA_AUTO_TITLE").map_or(true, |said| said != "off"),
            );
        // `BANDA_TEST_STUCK=<ms>` shows an Agent that says nothing stuck
        // that soon, for the end-to-end tests: its clock is the engine's
        // (ADR 0169, decision 3).
        let stuck = std::env::var("BANDA_TEST_STUCK").ok();
        let agents = match stuck.and_then(|ms| ms.parse().ok()) {
            Some(ms) => agents.stuck_after(std::time::Duration::from_millis(ms)),
            None => agents,
        };
        host.doings.by(&agents);
        agents
    }

    /// What this engine runs, and the Apps installed from a folder, in
    /// Banda's data (ADR 0126): the engine makes it first, to take the
    /// installed Apps it serves as modules.
    pub fn apps(host: &HostContext<'_>) -> Apps {
        host.apps.clone()
    }

    /// Its machine's tabs run in the Chromium fetched into Banda's data,
    /// which the driver Banda carries drives on the engine's Node, by
    /// what this machine's browser.toml lets Agents do (ADR 0132).
    pub fn browser(host: &HostContext<'_>) -> Browser {
        let program = std::env::current_exe().ok();
        let program = program.map(|at| dunce::canonicalize(&at).unwrap_or(at));
        let folders = banda_browser::driver::folders(program.as_deref(), from_checkout());
        let config = host.places.config.clone();
        let write = move |key: &str, value: &str| browser_set(&config, key, value);
        let browser = Browser::new()
            .chromium(banda_browser::chromium::Chromium::of(&host.places.data))
            .driven_by(host.node.cloned(), folders)
            .counts_in(host.places.data.join("browser-tabs"))
            .gives_in(host.places.data.join("browser-given"))
            .config_in(host.places.config.clone())
            .written_by(std::sync::Arc::new(write))
            .named(host.machine.named());
        host.lays.by(browser.laying());
        browser
    }

    /// How this machine looks now, as `banda look` says it, for a page
    /// its browser lays out: its look.toml and its theme, with the
    /// corners of the Hyprland the device names, read at each ask, so a
    /// change holds from the next.
    fn look_of(places: &Places) -> impl Fn() -> serde_json::Value + Send + Sync + use<> {
        let places = look_places(places);
        move || {
            let none = banda_look::keys::Manifests::default();
            let resolved = banda_look::resolve_for_service(&places, &[], &none);
            serde_json::to_value(resolved.look).unwrap_or_default()
        }
    }

    /// This machine's look, as `banda look` prints it, with every part's
    /// settings file and actions, for a device with no files of its own
    /// (ADR 0146, decision 2).
    pub fn look(host: &HostContext<'_>) -> LookModule {
        LookModule::new(
            look_places(host.places),
            SETTINGS.also(),
            SETTINGS.manifests(),
        )
    }

    /// Sets `key` of the `browser.toml` in `config`, as `banda settings
    /// set` does: where the Person's Always and Deny on a site go, which
    /// they answer in a Task (ADR 0132, decision 5).
    pub(super) fn browser_set(
        config: &std::path::Path,
        key: &str,
        value: &str,
    ) -> Result<(), String> {
        let set = SETTINGS.set(config, banda_browser::SETTINGS[0].name, key, value);
        set.map_err(|problems| {
            let said: Vec<String> = problems.iter().map(ToString::to_string).collect();
            said.join("\n")
        })
    }

    pub fn network(host: &HostContext<'_>) -> NetworkModule {
        NetworkModule::new(host.devices.clone(), crate::places::served_port())
    }

    /// What waits for each Person across this machine's Projects, as the
    /// engine reads it for them (P4-5b).
    pub fn calls(host: &HostContext<'_>) -> banda_calls::Calls {
        banda_calls::Calls::new(host.inboxes.clone())
    }

    /// Whom this machine tells of a Task that calls, over the devices the
    /// network module keeps (ADR 0196).
    pub fn notifications(host: &HostContext<'_>) -> Notifications {
        Notifications::new(host.devices.clone(), host.windows.clone())
    }

    /// Banda's settings are the settings Pane's to write (ADR 0073,
    /// decision 8), and what the fence keeps read-only no Agent writes
    /// through Files either; files' small pictures are kept in Banda's
    /// cache, and freedesktop's (step F6).
    pub fn files(host: &HostContext<'_>) -> Files {
        Files::new()
            .config_in(host.places.config.clone())
            .kept_from_agents(host.kept.to_vec())
            .thumbs_in(
                host.places.thumbnails(),
                banda_files::thumb::shared_from_env(),
            )
    }

    pub fn git(_: &HostContext<'_>) -> Git {
        Git::new()
    }

    pub fn pulls(host: &HostContext<'_>) -> Pulls {
        Pulls::new().heard_by(host.pulls)
    }

    pub fn terminal(host: &HostContext<'_>) -> Terminals {
        let terminals = Terminals::new();
        #[cfg(unix)]
        let terminals = terminals.handed_by(host.handover.clone());
        let terminals = terminals
            .held_in(host.hands.clone())
            .config_in(host.places.config.clone())
            .shells_in(host.places.state.join("shell"));
        host.calls.by(&terminals);
        terminals
    }

    /// The bytes module shares its tokens with the routes beside the API,
    /// which the engine serves with it.
    pub fn bytes(host: &HostContext<'_>) -> Bytes {
        host.bytes.clone()
    }

    pub fn harnesses(host: &HostContext<'_>) -> HarnessesModule {
        let accounts = host.places.accounts();
        let secrets =
            banda_harnesses::Secrets::new(accounts.service, accounts.secrets, accounts.marks);
        HarnessesModule::new(host.harnesses.clone())
            .with_accounts(
                accounts.folders,
                std::sync::Arc::new(banda_settings::accounts::Store::new(
                    SETTINGS,
                    host.places.config.clone(),
                )),
                secrets,
            )
            .with_network(host.devices.clone())
            .adopting_omarchy(&host.places.state.join("omarchy-adopted"))
    }

    /// Banda's keys, which an Agent binds for its Person (ADR 0071).
    pub fn keys(host: &HostContext<'_>) -> KeysModule {
        KeysModule::new(SETTINGS, host.places.config.clone()).own_window(own_window(host))
    }

    /// The settings an Agent and a window change through the engine,
    /// where the mode a Person sets for new Threads is kept as theirs
    /// (ADR 0083).
    pub fn settings(host: &HostContext<'_>) -> SettingsModule {
        let modes = host.places.modes_chosen();
        SettingsModule::new(SETTINGS, host.places.config.clone())
            .reading(look_places(host.places))
            .tells(std::sync::Arc::new(move |file, key, value| {
                banda_agents::chosen_modes::chose(&modes, file, key, value)
            }))
            .own_window(own_window(host))
    }

    /// This machine's name and icon, which the settings' `set` writes in
    /// machine.toml (ADR 0095).
    pub fn machines(host: &HostContext<'_>) -> Machines {
        Machines::new(host.machine.clone(), host.working.count(), host.hands.now())
    }

    /// What broke in Banda (ADR 0039), and, from a checkout's build, the
    /// checkout an Agent fixes it in.
    pub fn problems(host: &HostContext<'_>) -> Problems {
        // What `sharing` never sends, it is not handed (ADR 0172).
        let problems = Problems::new(host.places.problems(), host.places.logs())
            .without(&LOGS_OTHERS)
            .hands(never_shares().is_none());
        if from_checkout() {
            problems.from_checkout()
        } else {
            problems
        }
    }

    /// The screen of this machine, which the engine takes a picture of
    /// for an Agent (ADR 0155): on the session's display and compositor as
    /// the user manager says them now, where the engine started without.
    pub fn screen(host: &HostContext<'_>) -> Screen {
        Screen::new()
            .config_in(host.places.config.clone())
            .session(crate::service::session_now)
    }

    /// What reports to Banda's makers (ADR 0039, decision 4):
    /// never from a checkout's build, as in CI and the tests, nor with
    /// `BANDA_SHARING=0`.
    pub fn sharing(host: &HostContext<'_>) -> Sharing {
        let places = host.places;
        let sharing = Sharing::new(&places.config, &places.state)
            .channel(channel().word())
            .example_panes(crate::modules::pane_kinds().into_iter().take(2));
        match never_shares() {
            Some(why) => sharing.never(why),
            None => sharing,
        }
    }

    /// This machine's own updates (ADR 0119): its engine's copies are in
    /// the data folder's `engine/`, as the window keeps its own, and
    /// machine.toml says whether it takes them. It moves onto one once no
    /// Turn runs and the Person has nothing in hand.
    pub fn updates(host: &HostContext<'_>) -> Updates {
        let banda = banda_updates::Banda {
            channel: channel().word(),
            folder: crate::places::FOLDER,
            version: banda_system::version().to_owned(),
            program: std::env::current_exe().ok(),
            engine: host.places.data.join("engine"),
        };
        // `banda-update` beside the engine looks and takes, in a process
        // of its own (ADR 0131, decision 2), never in this one: a copy
        // that carries none takes no update, and says so.
        let helper = (banda.program.as_ref())
            .and_then(|program| program.parent())
            .map(|folder| folder.join(UPDATER))
            .filter(|helper| helper.is_file());
        let updates = Updates::new(banda, host.machine.updates()).restarts(
            host.restart.clone(),
            host.working.clone(),
            host.hands.now(),
        );
        // It runs as its own service beside the engine's, which looks
        // every hour and guards a move: a systemd user unit, or a launchd
        // job, of this Banda's name, apart as the engine's is.
        let service = banda_updates::daemon::Service {
            name: crate::service::update_service_of(host.places),
            state: host.places.state.clone(),
            config: host.places.config.clone(),
        };
        match helper {
            Some(helper) => updates.through(helper).serving(service),
            None => {
                tracing::warn!("no banda-update beside the engine: it takes no update");
                updates.lacking()
            }
        }
    }

    /// The Pane kinds that open as a Group of their own, those that stand
    /// on their Project's workspace and those that are lists, as the
    /// window parts say (ADR 0065, decision 7), and this machine's copy
    /// of the Tiling's file, its Flow, its widths and its rules by kind
    /// of Pane (ADR 0110,
    /// decision 5; ADR 0127, decision 4).
    /// The kinds of Pane an Agent may open are those each App says
    /// ([`agent_panes`](super::agent_panes)). Which device is this
    /// machine's own window the devices say: its arrangement is the one a
    /// program on the machine reaches too (ADR 0127, decision 3).
    pub fn workspaces(host: &HostContext<'_>) -> Workspaces {
        let config = host.places.config.clone();
        let devices = host.devices.clone();
        Workspaces::new()
            .grouped_kinds(crate::modules::grouped_kinds())
            .home_kinds(crate::modules::kinds_with(|pane| pane.home))
            .narrow_kinds(crate::modules::kinds_with(|pane| pane.narrow))
            .gone_kinds(crate::modules::kinds_with(|pane| pane.gone))
            .own_args(crate::modules::own_args())
            .elsewhere_kinds(crate::modules::kinds_with(|pane| pane.elsewhere))
            .agent_panes(super::agent_panes())
            .tiling(move || banda_workspaces::tiling::read(&config))
            .own_window(move |device| devices.here(device))
    }
}

/// Why this Banda never sends, if it never does: it runs from a
/// checkout, as in CI and the tests, or `BANDA_SHARING=0` turned it off.
/// `sharing` sends nothing then, and `problems` hands it no issue.
fn never_shares() -> Option<Never> {
    if from_checkout() {
        Some(Never::Checkout)
    } else if std::env::var_os("BANDA_SHARING").is_some_and(|off| off == "0") {
        Some(Never::Run)
    } else {
        None
    }
}

/// Runs `with` on a host of its own, in a folder that goes after it: for
/// the tests that build the engine parts (`scanned::parts`).
#[cfg(test)]
pub(crate) fn on_a_test_host<R>(with: impl FnOnce(&HostContext<'_>) -> R) -> R {
    let folder = tempfile::tempdir().unwrap();
    let places = Places::under(folder.path());
    let harnesses = Harnesses::default();
    let pipe = Pipe {
        program: folder.path().join("banda"),
        engine: "ws://127.0.0.1:1/ws".to_owned(),
        facts: banda_skill::brief(),
        named: None,
    };
    let named = banda_kernel::Named {
        name: "test".to_owned(),
        icon: "desktop".into(),
    };
    let machine = Machine::new(&places.config, named);
    let devices = Paired::open(&places.state, banda_kernel::PersonId::new()).unwrap();
    with(&HostContext {
        places: &places,
        harnesses: &harnesses,
        pipe: &pipe,
        kept: &[],
        machine: &machine,
        working: &Working::new(),
        bytes: &Bytes::new(),
        hands: &Hands::new(),
        restart: &Restart::new(banda_updates::restart::Moves::Itself),
        apps: &Apps::new(crate::modules::described(), places.installed()),
        devices: &devices,
        windows: &banda_notifications::Windows::default(),
        inboxes: &banda_calls::Inboxes::default(),
        doings: &banda_agents::HeardDoings::default(),
        calls: &banda_terminal::HeardCalls::default(),
        pulls: &banda_pulls::HeardPulls::default(),
        node: None,
        lays: &banda_agents::laying::LaysOut::new(),
        carries: &banda_agents::moving::Carries::new(),
        #[cfg(unix)]
        handover: &banda_terminal::Handover::default(),
    })
}

// Banda's settings whole, as the settings' and the keys' tests read it:
// its parts are held to the list here, and nothing reads them as settings.
#[cfg(test)]
#[expect(dead_code)]
#[path = "../../platform/settings/engine/tests/whole/mod.rs"]
mod whole;

#[cfg(test)]
mod tests {
    use super::*;
    use banda_kernel::{Does, Kind, Right};
    use std::collections::{BTreeMap, BTreeSet};
    use std::path::{Path, PathBuf};

    fn repository() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
    }

    fn read(path: &str) -> String {
        std::fs::read_to_string(repository().join(path))
            .unwrap_or_else(|error| panic!("{path}: {error}"))
    }

    fn cargo(path: &str) -> toml::Table {
        toml::from_str(&read(path)).unwrap_or_else(|error| panic!("{path}: {error}"))
    }

    /// A part moved or named anew would log others' words as Banda's own.
    #[test]
    fn each_part_that_logs_others_words_is_there() {
        for part in LOGS_OTHERS {
            let (krate, module) = part.split_once("::").unwrap();
            let file = format!("src/{}.rs", module.replace("::", "/"));
            let is = |(name, _): &&(String, String)| name.replace('-', "_") == krate;
            let crates = scanned_crates();
            let folder = match krate {
                "banda" => "engine",
                _ => &crates.iter().find(is).expect(part).1,
            };
            assert!(repository().join(folder).join(&file).is_file(), "{part}");
        }
    }

    /// The folder `path` names, from the repository's top, without `..`.
    fn tidy(from: &str, path: &str) -> String {
        let mut parts: Vec<&str> = from.split('/').filter(|p| !p.is_empty()).collect();
        for part in path.split('/') {
            match part {
                ".." => {
                    parts.pop();
                }
                "." | "" => {}
                part => parts.push(part),
            }
        }
        parts.join("/")
    }

    /// The crates a `Cargo.toml`'s `[dependencies]` reach by path, by name,
    /// each with its folder from the repository's top.
    fn path_deps(file: &str) -> Vec<(String, String)> {
        path_deps_of(file, "dependencies")
    }

    /// The same of `table`, as `dev-dependencies`.
    fn path_deps_of(file: &str, table: &str) -> Vec<(String, String)> {
        let from = file.trim_end_matches("Cargo.toml");
        let mut deps: Vec<(String, String)> = cargo(file)
            .get(table)
            .and_then(|deps| deps.as_table())
            .into_iter()
            .flatten()
            .filter_map(|(name, dep)| {
                let path = dep.get("path")?.as_str()?;
                Some((name.clone(), tidy(from, path)))
            })
            .collect();
        deps.sort();
        deps
    }

    /// Whether `folder` is in an App's folder, which is every folder of
    /// `apps/`, or in a platform part's, one of `platform/` with a
    /// manifest; the platform's crates with none, as the theme, are no part.
    fn in_a_part(folder: &str) -> bool {
        let mut parts = folder.split('/');
        match (parts.next(), parts.next()) {
            (Some("apps"), Some(_)) => true,
            (Some("platform"), Some(name)) => repository()
                .join("platform")
                .join(name)
                .join(MANIFEST)
                .is_file(),
            _ => false,
        }
    }

    fn scanned_crates() -> Vec<(String, String)> {
        let mut crates: Vec<(String, String)> = scanned::CRATES
            .iter()
            .map(|(_, name, folder)| (name.to_string(), folder.to_string()))
            .collect();
        crates.sort();
        crates
    }

    /// `migrations.in` says each engine part's ledger's length: written
    /// here from the parts themselves, and failed once when it changed.
    #[test]
    fn version_says_each_engine_parts_migrations() {
        let mut text = String::from(
            "// Written by `cargo test -p banda apps::tests` from each engine part's ledger\n\
             // of migrations: do not edit.\n&[\n",
        );
        for (id, part) in on_a_test_host(scanned::parts) {
            match part.migrations().len() {
                0 => {}
                steps => text.push_str(&format!("    ({id:?}, {steps}),\n")),
            }
        }
        text.push_str("]\n");
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/migrations.in");
        if std::fs::read_to_string(&path).ok().as_deref() != Some(text.as_str()) {
            std::fs::write(&path, &text).unwrap();
            panic!("{} was stale: written; commit it", path.display());
        }
    }

    /// Each builder makes the engine part of its App: the part says its
    /// App's id as its name, which the kernel serves it under.
    #[test]
    fn each_builder_makes_the_engine_part_its_app_names() {
        for (id, part) in on_a_test_host(scanned::parts) {
            let name = part.name();
            assert_eq!(id, name, "the engine part of {id} says it is {name}");
        }
    }

    /// Cargo's dependencies stay written out (ADR 0062, B1):
    /// engine/Cargo.toml names each engine part's crate, and no other crate
    /// in an App's or a platform part's folder, and the workspace has each
    /// as a member.
    #[test]
    fn cargo_names_each_engine_part_the_list_has() {
        let named: Vec<(String, String)> = path_deps("engine/Cargo.toml")
            .into_iter()
            .filter(|(_, folder)| in_a_part(folder))
            .collect();
        assert_eq!(
            named,
            scanned_crates(),
            "engine/Cargo.toml's crates in the Apps' and the platform's folders, and the list's engine parts"
        );
        let workspace = cargo("Cargo.toml");
        let mut members: Vec<String> = workspace["workspace"]["members"]
            .as_array()
            .unwrap()
            .iter()
            .map(|member| member.as_str().unwrap().to_owned())
            .filter(|member| in_a_part(member))
            .collect();
        members.sort();
        let mut folders: Vec<String> = scanned_crates().into_iter().map(|(_, f)| f).collect();
        folders.sort();
        assert_eq!(
            members, folders,
            "the workspace's members in the Apps' folders"
        );
    }

    /// The Apps' crates that only the tests of another part's crate take:
    /// Cargo keeps a dev-dependency from the code that ships, so this is
    /// no border crossed, and the list only falls. The settings' tests and
    /// the keys' read each part's settings files, the Apps' with them
    /// (platform/settings/engine/tests/whole).
    // list: engine-tests-take-an-app
    const TESTS_TAKE_AN_APP: [(&str, &str); 8] = [
        ("platform/keys/engine", "banda-agents"),
        ("platform/keys/engine", "banda-browser"),
        ("platform/keys/engine", "banda-files"),
        ("platform/keys/engine", "banda-terminal"),
        // From the list of what the code that ships takes, which it left
        // (#1798, step 2): its tests read agents.toml as the others'.
        ("platform/settings/engine", "banda-agents"),
        ("platform/settings/engine", "banda-browser"),
        ("platform/settings/engine", "banda-files"),
        ("platform/settings/engine", "banda-terminal"),
    ];

    /// Each crate of an App's or the platform's with the crates of another
    /// App's that `table` of its Cargo.toml names.
    fn takes_an_app(table: &str) -> Vec<(String, String)> {
        let app = |folder: &str| {
            folder
                .strip_prefix("apps/")?
                .split('/')
                .next()
                .map(str::to_owned)
        };
        let workspace = cargo("Cargo.toml");
        let mut takes = Vec::new();
        for member in workspace["workspace"]["members"].as_array().unwrap() {
            let member = member.as_str().unwrap();
            if !member.starts_with("apps/") && !member.starts_with("platform/") {
                continue;
            }
            for (name, folder) in path_deps_of(&format!("{member}/Cargo.toml"), table) {
                if app(&folder).is_some_and(|other| app(member) != Some(other)) {
                    takes.push((member.to_owned(), name));
                }
            }
        }
        takes.sort();
        takes
    }

    /// No crate of an App's, nor of the platform's, takes another App's
    /// crate: an App reaches another only by what that one publishes, and
    /// the platform names no App (ADR 0062). Cargo holds it from there, as
    /// the code that would name one does not build. What each part hands
    /// the settings, the engine hands them from the list ([`HANDED`]).
    #[test]
    fn no_crate_takes_an_apps_crate_but_in_its_tests() {
        assert_eq!(takes_an_app("dependencies"), []);
        let listed: Vec<(String, String)> = TESTS_TAKE_AN_APP
            .iter()
            .map(|(member, name)| (member.to_string(), name.to_string()))
            .collect();
        assert_eq!(
            takes_an_app("dev-dependencies"),
            listed,
            "in their tests alone"
        );
    }

    /// What the browser writes of the Person's Always or Deny on a site
    /// is a key `browser.toml` takes, and reads as that rule (ADR 0132,
    /// decision 5).
    #[test]
    fn the_persons_answer_on_a_site_is_written_as_browser_toml_reads_it() {
        on_a_test_host(|host| {
            let config = &host.places.config;
            build::browser_set(config, "agents.sites.\"github.com\"", "deny").unwrap();
            build::browser_set(config, "agents.sites.\"example.org\"", "allow").unwrap();
            let text = std::fs::read_to_string(config.join("browser.toml")).unwrap();
            let read: toml::Value = toml::from_str(&text).unwrap();
            let sites = &read["agents"]["sites"];
            assert_eq!(sites["github.com"].as_str(), Some("deny"), "{text}");
            assert_eq!(sites["example.org"].as_str(), Some("allow"), "{text}");
        });
    }

    /// The mode the Person sets for a Harness's new Threads through the
    /// engine, as the settings Pane does, is kept as their choice where
    /// the agents' part reads it (ADR 0083, F0-3): the settings module, as
    /// this engine builds it, tells the agents' part.
    #[test]
    fn a_mode_the_person_sets_through_the_engine_is_kept_as_chosen() {
        use banda_agents::chosen_modes::chosen;
        use banda_agents::model::Mode;
        on_a_test_host(|host| {
            let root = host.places.state.join("kernel");
            let owner = banda_kernel::PersonId::new();
            let person = banda_kernel::Participant::Person(owner);
            let set = serde_json::json!({
                "file": "agents.toml",
                "key": "start.claude.mode",
                "value": "\"full_access\"",
            });
            let runtime = tokio::runtime::Runtime::new().unwrap();
            runtime.block_on(async {
                let kernel =
                    banda_kernel::Kernel::builder(root.join("projects"), root.join("data"), owner)
                        .machine(root.join("machine"))
                        .module(build::settings(host))
                        .open()
                        .await
                        .unwrap();
                (kernel.call(
                    person,
                    "settings.set",
                    None,
                    Some(banda_kernel::CommandId::new()),
                    set,
                ))
                .await
                .unwrap();
            });
            let kept = chosen(&host.places.modes_chosen(), "claude");
            assert_eq!(kept, Some(Mode::FullAccess));
        });
    }

    /// What the settings' and the keys' tests read as Banda's settings
    /// whole is what this engine hands the settings: each part's files and
    /// its window part, in the same order.
    #[test]
    fn the_tests_whole_list_of_settings_is_the_one_the_engine_hands() {
        let said = |parts: &[banda_settings::Part]| -> Vec<(&str, Vec<&str>, bool)> {
            (parts.iter())
                .map(|part| {
                    let files = part.files.iter().map(|file| file.name).collect();
                    (part.id, files, part.window.is_some())
                })
                .collect()
        };
        assert_eq!(said(whole::PARTS), said(HANDED));
        let windows = |parts: &[banda_settings::Part]| -> Vec<Option<&str>> {
            parts.iter().map(|part| part.window).collect()
        };
        assert!(windows(whole::PARTS) == windows(HANDED), "a window part");
    }

    /// The packages of Banda's a client's file imports whose names end in
    /// `suffix`, each with the names it imports them by.
    fn imported(text: &str, suffix: &str) -> BTreeMap<String, Vec<String>> {
        let mut found = BTreeMap::new();
        let mut before = 0;
        for (at, _) in text.match_indices(" from \"") {
            let start = at + " from \"".len();
            let package = text[start..].split('"').next().unwrap_or_default();
            let statement = &text[before..at];
            before = start;
            if !package.starts_with("@banda/") || !package.ends_with(suffix) {
                continue;
            }
            let names = statement
                .rsplit_once("import")
                .and_then(|(_, names)| names.split_once('{'))
                .and_then(|(_, names)| names.split_once('}'))
                .map(|(names, _)| names)
                .unwrap_or_default();
            let names = names
                .split(',')
                .map(|name| name.trim())
                .filter(|name| !name.is_empty() && !name.starts_with("type "))
                .map(|name| name.rsplit(" as ").next().unwrap().to_owned())
                .collect();
            found.insert(package.to_owned(), names);
        }
        found
    }

    /// The words of `text`: each name it says.
    fn words(text: &str) -> BTreeSet<&str> {
        text.split(|c: char| !(c.is_alphanumeric() || c == '_' || c == '$'))
            .filter(|word| !word.is_empty())
            .collect()
    }

    /// A client's list of modules (`file`): it imports the package of each
    /// part the list has in its place (`packages`), and no other, and its
    /// exported `modules` names each import. Not which of its fields does:
    /// main's parts each give it different ones.
    fn holds_to_the_list(file: &str, suffix: &str, packages: BTreeSet<String>) {
        let text = read(file);
        let imports = imported(&text, suffix);
        let named: BTreeSet<String> = imports.keys().cloned().collect();
        assert_eq!(named, packages, "{file}'s packages, and the list's");
        let (_, exported) = text
            .split_once("export const modules")
            .unwrap_or_else(|| panic!("{file} exports its modules"));
        let exported = words(exported);
        for (package, names) in &imports {
            assert!(!names.is_empty(), "{file} imports {package} by a name");
            for name in names {
                assert!(
                    exported.contains(name.as_str()),
                    "{file} imports {name} from {package}, and its modules leave it out"
                );
            }
        }
    }

    /// The window lists its modules by hand (`client/web/src/modules.ts`,
    /// and main's `client/desktop/src/modules.ts`): each names every part
    /// the list has in its place, and no other.
    #[test]
    fn the_windows_lists_name_the_parts_the_list_has() {
        let panes = scanned::PANES.iter().map(|(_, p)| p.to_string()).collect();
        holds_to_the_list("client/web/src/modules.ts", "-pane", panes);
        let desktops = (scanned::DESKTOPS.iter())
            .map(|(_, p)| p.to_string())
            .collect();
        holds_to_the_list("client/desktop/src/modules.ts", "-desktop", desktops);
    }

    /// Where a generated file imports the type `ts` a part writes to `dir`.
    fn import_path(ts: &str, dir: &str) -> String {
        format!("./{}{ts}", dir.trim_start_matches("./"))
    }

    /// The contract's methods (`sdk/contract/src/generated/Methods.ts`):
    /// the kernel's own, then each engine part's, as the list has them,
    /// each by the type its `methods!` table writes.
    fn contract() -> String {
        let mut parts: Vec<(&str, &str, &str)> = banda_kernel::methods::own()
            .into_iter()
            .map(|(id, (ts, dir), ..)| (id, ts, dir))
            .collect();
        parts.extend(
            scanned::TYPES
                .iter()
                .map(|(id, (ts, dir, _))| (*id, *ts, *dir)),
        );
        let mut text = String::from(
            "// Written by banda's tests from the list of Apps (engine/src/apps.rs): do not edit.\n",
        );
        for (_, ts, dir) in &parts {
            let from = import_path(ts, dir);
            text.push_str(&format!("import type {{ {ts} }} from \"{from}\"\n"));
        }
        text.push_str(
            "\n/** A part's methods under its prefix: `send` becomes `agents.send`. */\n\
             type Prefixed<P extends string, M> = {\n  \
             [K in keyof M & string as `${P}.${K}`]: M[K]\n\
             }\n\n\
             /** A part's methods by the names they had in another's table:\n \
             * `set` was `keys.settings_set` (`was-methods`). */\n\
             type Moved<P extends string, M> = {\n  \
             [K in keyof M & string as `${P}${K}`]: M[K]\n\
             }\n\n\
             /** Every method of the engine: the kernel's own, then each engine\n \
             * part's, in the list of Apps (ADR 0062, decision 11). */\n\
             export type Methods = ",
        );
        // A part answers by the ids it had before too (ADR 0085,
        // decision 12), so a window from before a rename still types.
        let prefixed: Vec<String> = parts
            .iter()
            .flat_map(|(id, ts, _)| {
                let ids = std::iter::once((*id).to_owned()).chain(crate::modules::was(id));
                let moved = crate::modules::was_methods(id).into_iter();
                (ids.map(move |id| format!("Prefixed<\"{id}\", {ts}>")))
                    .chain(moved.map(move |was| format!("Moved<\"{was}\", {ts}>")))
            })
            .collect();
        text.push_str(&prefixed.join(" &\n  "));
        text.push('\n');
        text
    }

    /// Writes `text` at `file` of the contract's `generated/`, and fails
    /// the test when what was there was not it.
    fn written(file: &str, text: &str) {
        let path = repository().join("sdk/contract/src/generated").join(file);
        if std::fs::read_to_string(&path).ok().as_deref() != Some(text) {
            std::fs::write(&path, text).unwrap();
            panic!(
                "{} was stale: written; review it and run again",
                path.display()
            );
        }
    }

    #[test]
    fn the_contract_has_each_engine_parts_methods() {
        written("Methods.ts", &contract());
    }

    /// The contract's facts (`sdk/contract/src/generated/Facts.ts`): the
    /// kernel's own, then each engine part's that declares them (`facts!`),
    /// by the module the log names, each the type its declaration writes.
    fn facts() -> String {
        let own = (banda_kernel::methods::own().into_iter()).flat_map(|(_, _, facts, ..)| facts);
        let parts = (scanned::TYPES.iter())
            .filter_map(|(id, (.., facts))| facts.map(|(ts, dir)| (*id, ts, dir)));
        let parts: Vec<(&str, &str, &str)> = own.chain(parts).collect();
        let mut text = String::from(
            "// Written by banda's tests from the list of Apps (engine/src/apps.rs): do not edit.\n",
        );
        for (id, ts, dir) in &parts {
            let from = import_path(ts, dir);
            text.push_str(&format!(
                "import type {{ {ts} as {id}_facts }} from \"{from}\"\n"
            ));
        }
        text.push_str(
            "\n/** Every fact a part declares, by the module the log names: each\n \
             * kind with its payload (ADR 0082, decision 2). Who may hear one is\n \
             * its part's to say, as the kernel's readers of the machine's log. */\n\
             export type Facts = {\n",
        );
        for (id, ..) in &parts {
            text.push_str(&format!("  {id}: {id}_facts\n"));
        }
        text.push_str("}\n");
        text
    }

    #[test]
    fn the_contract_has_each_parts_facts() {
        written("Facts.ts", &facts());
    }

    /// Every method, `<prefix>.<name>`, with its line: the kernel's own,
    /// then each engine part's, as the contract's list of methods has
    /// them.
    fn every_method() -> Vec<(String, Method)> {
        let parts = APPS
            .iter()
            .filter_map(|part| Some((part.id, (part.methods?)())));
        banda_kernel::methods::own()
            .into_iter()
            .map(|(prefix, _, _, methods, _)| (prefix, methods))
            .chain(parts)
            .flat_map(|(prefix, methods)| {
                methods
                    .into_iter()
                    .map(move |method| (format!("{prefix}.{}", method.name), method))
            })
            .collect()
    }

    /// What each method does, for the window's client to know an act by
    /// (`sdk/contract/src/generated/does.ts`, ADR 0106, law 4).
    fn does() -> String {
        let mut text = String::from(
            "// Written by banda's tests from the list of Apps (engine/src/apps.rs): do not edit.\n\
             import type { MethodDoes } from \"./MethodDoes\"\n\
             import type { Methods } from \"./Methods\"\n\n\
             /** What a method does: it reads, or it acts (ADR 0106, law 4). */\n\
             export type Does = MethodDoes\n\n\
             /** What each method does, as its line in `methods!` says: a command\n \
             * acts; a call or a stream reads by its right `Read`, or by `read`,\n \
             * and acts otherwise. */\n\
             export const DOES = {\n",
        );
        for (name, method) in every_method() {
            let does = match method.does {
                Does::Read => "read",
                Does::Act => "act",
            };
            // By the ids its part had before too, as it answers by them.
            let (prefix, rest) = name.split_once('.').unwrap();
            for id in std::iter::once(prefix.to_owned()).chain(crate::modules::was(prefix)) {
                text.push_str(&format!("  \"{id}.{rest}\": \"{does}\",\n"));
            }
            // By the names its methods had in another's table too.
            for was in crate::modules::was_methods(prefix) {
                text.push_str(&format!("  \"{was}{rest}\": \"{does}\",\n"));
            }
        }
        text.push_str("} as const satisfies { readonly [M in keyof Methods]: Does }\n");
        text
    }

    #[test]
    fn the_contract_says_what_each_method_does() {
        written("does.ts", &does());
    }

    /// The machine's own methods ADR 0179 moved from `Manage` (decision
    /// 14), and who may call each before and after: nobody who could call
    /// one before is refused after. The owner is the machine's admin, who
    /// has every right, before and after. An Agent never reached one: each
    /// is of a module of the machine, no tool, and no pass reaches it, so
    /// the machine's wall refused an Agent before its right was asked, and
    /// `Administer` refuses it too. A guest machine of the network is the
    /// owner's, so an admin. Those that became `Read` say only where the
    /// asking device is or where a push reaches it; or are its own, as a
    /// guest's `leave`, and an invitation for a device of the caller's,
    /// which asks `Administer` to offer a role (decision 15).
    #[test]
    fn the_machines_methods_moved_to_administer_refuse_nobody_who_could_call() {
        use Right::{Administer, Manage, Read};
        // The method, its right before ADR 0179 being `Manage`, and now.
        let moved: &[(&str, Right)] = &[
            ("harnesses.account", Right::Write),
            ("harnesses.setup_start", Administer),
            ("harnesses.setup_cancel", Administer),
            ("harnesses.sign_in", Administer),
            ("harnesses.sign_out", Right::Write),
            ("harnesses.add_gateway", Administer),
            ("harnesses.set_key", Administer),
            ("harnesses.api_key", Administer),
            ("network.list", Administer),
            ("network.add", Administer),
            ("network.remove", Administer),
            ("network.log", Administer),
            ("network.vouch", Administer),
            ("network.admit", Administer),
            ("network.join", Administer),
            ("network.take", Administer),
            ("network.unite", Administer),
            ("network.meet", Administer),
            ("network.remove_machine", Administer),
            ("network.asking", Administer),
            ("network.allow", Administer),
            ("network.refuse", Administer),
            ("network.serving", Administer),
            ("network.nearby", Administer),
            ("network.invite", Read),
            ("network.let_in", Administer),
            ("network.hand", Administer),
            ("network.unhand", Administer),
            ("network.expect", Administer),
            ("network.leave", Read),
            ("network.dial", Administer),
            ("network.team_door", Administer),
            ("network.hold", Administer),
            ("network.bring", Administer),
            ("network.try_ssh", Administer),
            ("network.install", Administer),
            ("network.installing", Administer),
            ("network.cancel_install", Administer),
            ("network.stop_there", Administer),
            ("network.open_port", Administer),
            ("updates.restart", Administer),
            ("updates.app", Administer),
            ("updates.later", Administer),
            ("updates.take", Administer),
            ("apps.export", Administer),
            ("network.machines", Read),
            ("network.push_to", Read),
            ("network.push_try", Read),
            ("network.front", Read),
            ("network.elsewhere", Read),
        ];
        let machines = ["harnesses", "network", "updates", "apps"];
        let methods: BTreeMap<String, Method> = every_method().into_iter().collect();
        for (name, now) in moved {
            let method = &methods[*name];
            assert_eq!(method.right, *now, "{name} needs {now:?}");
            let module = name.split('.').next().unwrap();
            assert!(
                machines.contains(&module),
                "{name} is of a module of the machine"
            );
            assert_eq!(method.tool, None, "{name} is no Agent's tool");
            assert!(!method.pass, "{name} is reached by no pass");
        }
        // What starts this machine's ssh is for the Person's gesture here
        // alone (Roma's word on #3380, 2026-12-16): by a program on this
        // machine with no pass, and by no guest.
        let starts_ssh = [
            "network.bring",
            "network.try_ssh",
            "network.install",
            "network.installing",
            "network.cancel_install",
            "network.stop_there",
            "network.open_port",
        ];
        for name in starts_ssh {
            assert!(methods[name].here, "{name} is called on this machine alone");
            assert!(!methods[name].guest, "{name} is reached by no guest");
        }
        assert_eq!(methods["network.bring"].does, Does::Act);
        // Only `meet` and `leave` a guest machine reaches: `meet` the
        // owner's, `leave` its own.
        let guests: Vec<&str> = (moved.iter())
            .filter(|(name, _)| methods[*name].guest)
            .map(|(name, _)| *name)
            .collect();
        assert_eq!(guests, ["network.meet", "network.leave"]);
        // The Harnesses' accounts: an admin's, and their Agent's where
        // they trust its Project (Roma's word of 2026-12-09), and the one
        // kept for a member theirs alone (his word of 2026-12-20; ADR
        // 0179, decisions 14 and 21), as the module's `yours` asks. A tool
        // stays one, so its Agent lists it wherever it works, and is
        // refused at the call where it may not. A running sign-in is read
        // by who may run it (#3418), by the pass of an Agent of theirs too.
        let own = [
            "harnesses.account",
            "harnesses.connect_account",
            "harnesses.keep_login",
            "harnesses.login_account",
            "harnesses.login_status",
            "harnesses.login_input",
            "harnesses.login_cancel",
            "harnesses.login_finish",
            "harnesses.login_watch",
            "harnesses.update_account",
            "harnesses.remove_account",
            "harnesses.sign_out",
        ];
        for name in own {
            assert_eq!(methods[name].right, Right::Write, "{name}");
        }
        let watched = [
            "harnesses.account",
            "harnesses.login_watch",
            "harnesses.update_account",
            "harnesses.sign_out",
        ];
        for name in own.into_iter().filter(|name| !watched.contains(name)) {
            assert!(methods[name].tool.is_some(), "{name} is an Agent's tool");
        }
        // The machine's members are the kernel's own (`members.rs`).
        let members = [
            "members.free",
            "members.known",
            "members.name",
            "members.remove",
            "members.role",
        ];
        // A recovery phrase is its Person's own (ADR 0184): a member makes
        // theirs, kept on this machine, and the owner's, in the network's
        // log, is the owner's alone, as its handler holds (#3049).
        for name in ["network.phrase", "network.keep_phrase"] {
            assert_eq!(methods[name].right, Right::Write, "{name}");
        }
        // A ping is a go to another machine of the network, as `dial`'s
        // (#3043): an admin's, and their Agent's where they trust its
        // Project, which proves the network as they do (Roma's word on
        // #3043, central's ruling of 2026-12-13), by its pass.
        let pinged = "network.ping";
        assert!(methods[pinged].pass, "{pinged} is reached by a pass");
        // A Project's move fences it here and lands it there: an admin's,
        // and their Agent's where they trust its Project (#3064). What
        // lifts that fence with nothing heard there is an admin's too, a
        // Person's alone (Roma's word on #3578, 2026-12-16).
        let moving = ["projects.move_to", "projects.keep_here"];
        // The machine's settings the harnesses module writes, as
        // `settings.set` asks of them (#4202).
        let settings = ["harnesses.set_start", "harnesses.set_models"];
        // And no other method needs `Administer`.
        let administered: Vec<&String> = (methods.iter())
            .filter(|(_, method)| method.right == Administer)
            .map(|(name, _)| name)
            .collect();
        let listed: Vec<&str> = (moved.iter())
            .filter(|(_, now)| *now == Administer)
            .map(|(name, _)| *name)
            .chain(members)
            .chain(moving)
            .chain(settings)
            .chain([pinged])
            .collect();
        let mut listed = listed;
        listed.sort();
        assert_eq!(administered, listed, "the methods that need `Administer`");
        // No method of these modules of the machine keeps `Manage`: a
        // member has it, for a Project's work.
        let kept: Vec<&String> = (methods.iter())
            .filter(|(name, method)| {
                machines.contains(&name.split('.').next().unwrap()) && method.right == Manage
            })
            .map(|(name, _)| name)
            .collect();
        assert!(
            kept.is_empty(),
            "the machine's methods left at `Manage`: {kept:?}"
        );
    }

    /// `rights.tsv` says who may call each method, a row a method by its
    /// name, for a reviewer to read in a diff: its right, whether it acts
    /// or reads, its kind, its tool's name, and whether a pass and a guest
    /// reach it. Written here from every `methods!` line, and failed once
    /// when it changed.
    #[test]
    fn rights_tsv_says_each_methods_right() {
        let word = |value: serde_json::Value| value.as_str().unwrap().to_owned();
        let yes = |mark: bool| if mark { "yes" } else { "-" };
        let mut rows: Vec<String> = every_method()
            .into_iter()
            .map(|(name, method)| {
                let columns = [
                    name,
                    word(serde_json::json!(method.right)),
                    word(serde_json::json!(method.does)),
                    word(serde_json::json!(method.kind)),
                    method.tool.unwrap_or("-").to_owned(),
                    yes(method.pass).to_owned(),
                    yes(method.guest).to_owned(),
                    yes(method.here).to_owned(),
                ];
                columns.join("\t")
            })
            .collect();
        rows.sort();
        let text = format!(
            "# Written by `cargo test -p banda apps::tests` from every method's line: do not edit.\n\
             method\tright\tdoes\tkind\ttool\tpass\tguest\there\n{}\n",
            rows.join("\n")
        );
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/rights.tsv");
        if std::fs::read_to_string(&path).ok().as_deref() != Some(text.as_str()) {
            std::fs::write(&path, &text).unwrap();
            panic!("{} was stale: written; commit it", path.display());
        }
    }

    /// `viewer.tsv` says what each `Read` method answers a viewer, and
    /// which test holds a part that is not theirs (#3402).
    #[test]
    fn viewer_tsv_says_what_each_read_method_answers() {
        let mut told = BTreeMap::new();
        let rows = include_str!("viewer.tsv").lines();
        for row in rows.filter(|line| !line.starts_with('#')).skip(1) {
            let [method, answers, held_by] = row.split('\t').collect::<Vec<_>>()[..] else {
                panic!("three columns: {row:?}");
            };
            assert!(!answers.is_empty(), "{method}: what it answers");
            let twice = told.insert(method.to_owned(), held_by);
            assert!(twice.is_none(), "{method} twice");
        }
        let reads: BTreeSet<String> = (every_method().into_iter())
            .filter(|(_, method)| method.right == Right::Read)
            .map(|(name, _)| name)
            .collect();
        let listed: BTreeSet<String> = told.keys().cloned().collect();
        let untold: Vec<_> = reads.difference(&listed).collect();
        assert!(
            untold.is_empty(),
            "a viewer may call these: do as the head of viewer.tsv says: {untold:?}"
        );
        let gone: Vec<_> = listed.difference(&reads).collect();
        assert!(gone.is_empty(), "no `Read` method now: {gone:?}");
        for (method, held_by) in told.iter().filter(|(_, held_by)| **held_by != "-") {
            for one in held_by.split(' ') {
                let held = one
                    .split_once("::")
                    .is_some_and(|(file, test)| read(file).contains(&format!("fn {test}(")));
                assert!(held, "{method}: there is no test {one}");
            }
        }
    }

    /// A method reads or acts by its kind and its right, and the mark
    /// `read` alone turns that (ADR 0106, law 4): a command acts, a call or
    /// a stream whose right is `Read` reads, and one with another right
    /// acts unless it says `read`. Those that do are these alone, each
    /// with why it only reads: a mark taken in error would let an act wait
    /// for its machine and run later by itself, so a new one is added here
    /// with its reason.
    #[test]
    fn every_method_whose_right_is_not_read_acts_or_says_read() {
        let marked = [
            ("projects.browse", "it lists the folders a path names"),
            ("projects.foreign", "it looks at a folder for Add Project"),
            (
                "projects.sealed_to",
                "it reads the keys a Project's file is sealed to, for the Person alone",
            ),
            (
                "projects.peek",
                "it reads what a Project's file says it holds, for the Person alone",
            ),
            ("window.requests", "it listens for what to ask the window"),
            (
                "members.known",
                "it says what this machine knows an ID by, to an admin",
            ),
            (
                "agents.commands",
                "it says what a Harness takes in No Project, to who may start a Task there",
            ),
            (
                "agents.upload",
                "it gives a window a token to send bytes up by and keeps nothing: `attach` or `keep` acts as it takes them",
            ),
            (
                "agents.preview_visual",
                "it lays a page out and keeps nothing: not for one who only reads, as it opens what the page names (#3418)",
            ),
            (
                "agents.packed",
                "it reads a Task as it was packed for another machine",
            ),
            ("browser.snapshot", "it says what a page shows an Agent"),
            ("browser.screenshot", "it pictures what a page shows"),
            ("browser.wait_for", "it waits for what a page shows"),
            ("git.prompt", "it words a commit message for who writes one"),
            (
                "git.written",
                "it reads a commit message for who writes one",
            ),
            ("terminal.watch", "it says what a terminal shows"),
            (
                "terminal.calls",
                "it says what a Project's terminals call for, in their programs' words",
            ),
            (
                "apps.look",
                "it looks at an App before it is installed, and keeps nothing",
            ),
            ("apps.export", "it reads what an App keeps in a Project"),
            (
                "bytes.upload",
                "it gives a window a token to send a dropped file up by and keeps nothing: `keep` acts as it takes it",
            ),
            (
                "harnesses.account_profiles",
                "it says the folders of the owner's logins to who works here",
            ),
            ("harnesses.account", "it asks a Harness who is signed in"),
            (
                "harnesses.account_status",
                "it asks a Harness who is signed in",
            ),
            (
                "harnesses.login_status",
                "it reads a sign-in's link and code, for who may run it",
            ),
            (
                "harnesses.login_watch",
                "it reads a sign-in's link and code, for who may run it",
            ),
            ("harnesses.setup", "it finds how far a Harness's setup is"),
            (
                "harnesses.setup_watch",
                "it says how far a Harness's setup is",
            ),
            (
                "network.list",
                "it lists the devices, which only the Person may see",
            ),
            (
                "network.log",
                "it reads the network's log, for the Person alone to hand to another machine",
            ),
            (
                "network.vouch",
                "it says that the device that asks is of this network now, for one door's connection, keeping nothing",
            ),
            (
                "network.ping",
                "it goes to another machine of the network and says how, keeping nothing",
            ),
            (
                "network.hold",
                "it keeps this machine's window reached at another machine while it is heard, and says where: one hold for each, idempotent, which keeps no record",
            ),
            (
                "network.try_ssh",
                "it asks what is at an address and starts and changes nothing there",
            ),
            (
                "network.installing",
                "it says how an Install goes, which `install` began",
            ),
            (
                "network.open_port",
                "it keeps a port open here for as long as it is heard, and keeps no record here or there, as `hold` does",
            ),
            (
                "network.asking",
                "it says which devices ask to be paired, for the Person alone",
            ),
            (
                "network.serving",
                "it says where this machine is reached on the tailnet, for the Person alone",
            ),
            (
                "network.nearby",
                "it says which machines of the tailnet answer as Banda, for the Person alone",
            ),
            (
                "network.unmet",
                "it says which machines this one did not meet to who works on it",
            ),
            (
                "problems.find_issues",
                "it asks GitHub for Banda's issues, with the machine's own token",
            ),
            (
                "screen.windows",
                "it lists the desktop's windows, past Banda's own",
            ),
            (
                "sharing.state",
                "it reads what was sent of an issue, as its Person wrote it",
            ),
        ];
        let mut read_by_mark = Vec::new();
        for (name, method) in every_method() {
            let expected = match (method.kind, method.right) {
                (Kind::Command, _) => Does::Act,
                (_, Right::Read) => Does::Read,
                _ if method.does == Does::Read => {
                    read_by_mark.push(name.clone());
                    Does::Read
                }
                _ => Does::Act,
            };
            assert_eq!(method.does, expected, "{name}");
        }
        let listed: Vec<&str> = marked.iter().map(|(name, _)| *name).collect();
        assert_eq!(read_by_mark, listed, "the methods that say `read`");
    }

    /// A pass reaches a machine's method only as a tool, or by its line's
    /// `pass` (ADR 0078, decision 1): those that say it are these alone,
    /// each with why. A mark taken in error would hand every Agent's pass a
    /// way past the machine's wall, so a new one is added here with its
    /// reason, and its handler says whose pass it answers.
    #[test]
    fn only_these_methods_a_pass_reaches_that_are_no_tools() {
        let marked = [
            (
                "apps.describe",
                "an Agent reads what this machine's Apps give, as `banda call` and a window do",
            ),
            (
                "apps.installed",
                "an Agent's `banda app list` reads the Apps installed from a folder",
            ),
            (
                "apps.install",
                "an Agent installs the App it wrote, from its own Project's folder, or one from a git repository, with no click (ADR 0126, decision 5; ADR 0148, decision 1)",
            ),
            (
                "apps.remove",
                "an Agent takes back an App it installed (ADR 0126, decision 5)",
            ),
            (
                "harnesses.accounts",
                "an Agent's `banda account list` reads what `list` gives it as a tool",
            ),
            (
                "harnesses.starts_on",
                "an Agent's `banda account list` reads the account a new Task starts on (ADR 0167, decision 5)",
            ),
            (
                "harnesses.update_account",
                "an Agent of an admin, in a Project they trust, may rename an Account and turn it on or off (ADR 0104, decision 4)",
            ),
            (
                "harnesses.set_start",
                "an Agent of an admin, in a Project they trust, may choose the default and the fallback (ADR 0104, decision 4)",
            ),
            (
                "harnesses.login_watch",
                "an Agent's `banda account login` watches a sign-in by its ID, as the `login_status` tool reads one, where it may run it",
            ),
            (
                "harnesses.secret",
                "a gateway account's own Harness asks for its key",
            ),
            (
                "machines.get",
                "an Agent reads what this machine is, as its pass hears the name in the welcome and on `machine.named` (#843)",
            ),
            (
                "network.ping",
                "an Agent proves the network as its Person does, keeping nothing (#3043)",
            ),
            (
                "network.quiet",
                "an Agent sets its Person's Quiet, as they do with the bell: the kernel says whose (`Call::own`)",
            ),
            (
                "network.quieted",
                "an Agent reads its Person's Quiet, the one it sets",
            ),
        ];
        let passed: Vec<String> = (every_method().into_iter())
            .filter(|(_, method)| method.pass)
            .map(|(name, _)| name)
            .collect();
        let listed: Vec<&str> = marked.iter().map(|(name, _)| *name).collect();
        assert_eq!(passed, listed, "the methods that say `pass`");
        for (name, method) in every_method() {
            assert!(
                !(method.pass && method.tool.is_some()),
                "{name} is a tool already"
            );
        }
    }

    /// Why a method that acts is no tool of an Agent's (ADR 0173, decision
    /// 7).
    #[derive(Debug)]
    enum NoTool {
        /// The Person's alone: what only they do or decide.
        Persons,
        /// The window's own, or the engine's or another machine's: what a
        /// program says for itself, and no one's verb.
        Windows,
        /// An Agent's, but seldom: it calls it with `banda call` or a
        /// command of `banda`, and pays for no definition of it.
        Called,
    }

    /// Every method that acts says whether it is an Agent's verb (ADR
    /// 0173, decision 7): it is a tool, or a line here with why it is
    /// not. The list is of decisions, not of exceptions: a new method
    /// that acts is marked `tool` in its `methods!`, or written here with
    /// its reason, so none reaches an Agent, or misses it, by its
    /// author's memory.
    #[test]
    fn every_method_that_acts_is_a_tool_or_says_why_it_is_none() {
        use NoTool::{Called, Persons, Windows};
        let decided: &[(NoTool, &str, &[&str])] = &[
            (
                Persons,
                "only a Person says whether a Project is trusted",
                &["projects.trust"],
            ),
            (
                Persons,
                "a Person keeps a GitHub token of their own, and no Agent keeps it for them (ADR 0179, decision 21; #2950)",
                &["harnesses.github_keep", "harnesses.github_forget"],
            ),
            (
                Persons,
                "a reaction is a Person's gesture; an Agent answers in words, and reacting is a right Roma gives later (#4146)",
                &["agents.react"],
            ),
            (
                Persons,
                "a Person alone makes an Arc; an Agent offers it to them (ADR 0227, decision 3)",
                &["agents.make_arc", "agents.hear"],
            ),
            (
                Called,
                "an Agent of a Project its Person trusts manages Projects as they do, and seldom (ADR 0162): `banda project add`, `banda call`",
                &[
                    "projects.create",
                    "projects.add",
                    "projects.update",
                    "projects.locate",
                    "projects.remove",
                    "projects.find_sign",
                    "projects.copy",
                    "projects.uncopy",
                    "projects.move_to",
                    "agents.set_inbound",
                ],
            ),
            (
                Persons,
                "a Project's file carries its whole conversation past its wall: a Person's, until Roma's word on #2929",
                &["projects.backup", "projects.restore"],
            ),
            (
                Persons,
                "only a Person gives up on the machine a Project moved to (Roma's word on #3578)",
                &["projects.keep_here"],
            ),
            (
                Persons,
                "only a Person changes who is a member of the machine (ADR 0179, decision 21)",
                &[
                    "members.role",
                    "members.remove",
                    "members.name",
                    "members.free",
                ],
            ),
            (
                Windows,
                "the window answers what the engine asked of it",
                &["window.answer"],
            ),
            (
                Windows,
                "a device says its Person touched it, its own signal, of no use to an Agent",
                &["window.touched"],
            ),
            (
                Windows,
                "a short run of a Harness for a field of the window, which no Task shows",
                &["agents.write", "agents.suggest_title"],
            ),
            (
                Windows,
                "the engine carries it here from another Project's Task: it arrives from no one else",
                &[
                    "agents.asked",
                    "agents.answered",
                    "agents.watched",
                    "agents.ended",
                    "agents.said",
                    "agents.wake_arc",
                    "agents.warn_arc",
                    "agents.pointer_watch",
                    "agents.pointed_moved",
                ],
            ),
            (
                Persons,
                "the Person's own messages as they write, queue and send them: an Agent writes with `send`",
                &[
                    "agents.edit",
                    "agents.withdraw",
                    "agents.steer",
                    "agents.resume",
                    "agents.attach",
                    "agents.keep",
                ],
            ),
            (
                Persons,
                "a file the Person dropped, kept where every dropped file is: an Agent writes a file with `files.write`",
                &["bytes.keep"],
            ),
            (
                Persons,
                "a Person decides what an Agent asked, and how freely it acts",
                &[
                    "agents.configure",
                    "agents.answer",
                    "agents.post",
                    "agents.answer_issue",
                ],
            ),
            (
                Persons,
                "the Person's own marks of a Task, what they saw of it",
                &["agents.see_woke", "agents.read", "agents.unread"],
            ),
            (
                Windows,
                "a window hands the engine the marks it kept, once",
                &["agents.import_marks"],
            ),
            (
                Called,
                "a Task's turns, where it runs, its name, whether it is archived or pinned and where an Arc stands are its Person's to steer from the window; an Agent that manages Tasks as they do calls it (ADR 0162)",
                &[
                    "agents.stop",
                    "agents.retry",
                    "agents.fork",
                    "agents.side_chat",
                    "agents.rewind",
                    "agents.delete",
                    "agents.switch",
                    "agents.go_on",
                    "agents.move_task",
                    "agents.move_to",
                    "agents.cancel_move",
                    "agents.archive",
                    "agents.unarchive",
                    "agents.stop_waiting",
                    "agents.pin",
                    "agents.place_arc",
                    "agents.hand_on",
                    "agents.rename",
                ],
            ),
            (
                Windows,
                "a step of a Task's move between machines, which the engines take in their order",
                &[
                    "agents.pack_task",
                    "agents.take_piece",
                    "agents.unpack_task",
                    "agents.leave_task",
                    "agents.give_back",
                    "agents.moved_on",
                ],
            ),
            (
                Windows,
                "a step of a Project's move between machines, which the engines take in their order",
                &["projects.take_piece", "projects.arrive"],
            ),
            (
                Windows,
                "what the Person's window and the engine say of a tab the Person lent or watches",
                &[
                    "browser.lent",
                    "browser.input",
                    "browser.left",
                    "browser.put_file",
                    "browser.take_files",
                ],
            ),
            (
                Persons,
                "the Person sets the machine's browser up, with their password",
                &["browser.setup_start", "browser.setup_cancel"],
            ),
            (
                Persons,
                "the Person takes a tab from the Agent that drives it, and gives it back",
                &["browser.stop", "browser.let_drive", "browser.hand_back"],
            ),
            (
                Called,
                "an Agent works on files with its Harness's own tools; the Files Pane's are reached with `banda call`",
                &[
                    "files.write",
                    "files.make",
                    "files.rename",
                    "files.rename_all",
                    "files.move",
                    "files.copy",
                    "files.trash",
                    "files.restore",
                    "files.delete",
                    "files.empty",
                ],
            ),
            (
                Called,
                "an Agent brings a file of another Project with `banda call`, as it copies one here",
                &["files.bring"],
            ),
            (
                Windows,
                "what the Files Pane says of the Person's hand: a file opened, one carried from another machine, a job stopped",
                &[
                    "files.opened",
                    "files.take_piece",
                    "files.place",
                    "files.cancel",
                ],
            ),
            (
                Persons,
                "it runs git as the Person, from the Git Pane: an Agent runs git through its Harness",
                &[
                    "git.stage",
                    "git.unstage",
                    "git.revert",
                    "git.rewind",
                    "git.act",
                    "git.switch",
                    "git.branch",
                    "git.init",
                ],
            ),
            (
                Windows,
                "a step of a Task's move between machines, on its folder",
                &["git.pack_folder", "git.unpack_folder"],
            ),
            (
                Persons,
                "a step on a pull request or an issue with the Person's own sign-in, from its card: an Agent runs `gh` through its Harness",
                &["pulls.act", "pulls.act_issue"],
            ),
            (
                Persons,
                "the Person's switch in a pull request's Pane, of whether its Task's Agent is told: an Agent takes one up with `link_pull_request` and lets go of it with `unlink_pull_request`",
                &["pulls.tell"],
            ),
            (
                Persons,
                "the Person's terminal, what they type and see in it: an Agent runs programs through its Harness, and opens a terminal with `open_pane`",
                &[
                    "terminal.open",
                    "terminal.write",
                    "terminal.resize",
                    "terminal.close",
                    "terminal.stop_server",
                    "terminal.seen",
                ],
            ),
            (
                Called,
                "an Agent installs the App it wrote and takes it back, seldom: `banda app`",
                &["apps.install", "apps.remove"],
            ),
            (
                Persons,
                "an installed App's settings are the Person's own call",
                &["apps.set"],
            ),
            (
                Persons,
                "who and what comes in at this machine's door is the Person's",
                &[
                    "network.add",
                    "network.remove",
                    "network.remove_own",
                    "network.admit",
                    "network.join",
                    "network.unite",
                    "network.remove_machine",
                    "network.allow",
                    "network.refuse",
                    "network.invite",
                    "network.uninvite",
                    "network.let_in",
                    "network.hand",
                    "network.unhand",
                    "network.expect",
                ],
            ),
            (
                Persons,
                "a recovery phrase opens every Project's file: it is shown to the Person once and kept nowhere, never in a transcript (ADR 0184)",
                &["network.phrase", "network.keep_phrase"],
            ),
            (
                Called,
                "a Person's Quiet is theirs to set, from a window, a tab or the CLI, and their Agent's as they do with the bell, seldom: `banda call` (ADR 0181; ADR 0162)",
                &["network.quiet"],
            ),
            (
                Windows,
                "said by another of the Person's machines or devices for itself, at this machine's door",
                &[
                    "network.take",
                    "network.meet",
                    "network.leave",
                    "network.push_to",
                    "network.push_try",
                    "network.seal_key",
                ],
            ),
            (
                Windows,
                "the window's main dials another of the Person's machines by its host key, through its own engine, with this device's key, goes there as this device, and says it where it reached a team's machine at its door on the tailnet",
                &["network.dial", "network.team_door"],
            ),
            (
                Persons,
                "the engine starts this machine's ssh at the Person's gesture in its window alone, never for an Agent or a device at the door (Roma 2026-12-16, #3380)",
                &[
                    "network.bring",
                    "network.install",
                    "network.cancel_install",
                    "network.stop_there",
                ],
            ),
            (
                Windows,
                "the window asks which sign-ins end soon, to tell the Person once",
                &["harnesses.word_ahead"],
            ),
            (
                Called,
                "an Agent names an Account and chooses the default and the fallback, seldom: `banda account`",
                &["harnesses.update_account", "harnesses.set_start"],
            ),
            (
                Persons,
                "a Harness's setup, sign-in, keys and menu are the Person's, in Settings: an Agent starts a sign-in with `login_account`",
                &[
                    "harnesses.set_models",
                    "harnesses.setup_start",
                    "harnesses.setup_cancel",
                    "harnesses.sign_in",
                    "harnesses.sign_out",
                    "harnesses.add_gateway",
                    "harnesses.set_key",
                    "harnesses.api_key",
                ],
            ),
            (
                Windows,
                "a part of Banda keeps what broke in it",
                &["problems.record"],
            ),
            (
                Persons,
                "the Person sends an issue as they wrote it: an Agent drafts one with `draft_issue`",
                &["problems.send_issue"],
            ),
            (
                Persons,
                "what Banda shares, and under which ID, is the Person's",
                &["sharing.new_id"],
            ),
            (
                Persons,
                "when this machine's Banda updates is the Person's",
                &[
                    "updates.check",
                    "updates.restart",
                    "updates.later",
                    "updates.take",
                ],
            ),
            (
                Windows,
                "the app says what it does with its own update",
                &["updates.app"],
            ),
            (
                Windows,
                "another machine says where its Panes stand, by its own key (ADR 0182)",
                &["workspaces.stood"],
            ),
            (
                Windows,
                "the window's own hand on the Tiling: an Agent has `open_pane`, `move_pane`, `close_pane` and `act`",
                &[
                    "workspaces.open",
                    "workspaces.close",
                    "workspaces.reopen",
                    "workspaces.update",
                    "workspaces.name_pane",
                    "workspaces.move_pane",
                    "workspaces.move_column",
                    "workspaces.move_workspace",
                    "workspaces.size",
                    "workspaces.height",
                    "workspaces.tile_height",
                    "workspaces.even",
                    "workspaces.maximize",
                    "workspaces.display",
                    "workspaces.group",
                    "workspaces.regroup",
                    "workspaces.move_group",
                    "workspaces.fill",
                    "workspaces.tidy",
                    "workspaces.arrange",
                    "workspaces.follow",
                    "workspaces.take",
                    "workspaces.set_aside",
                    "workspaces.bring_back",
                    "workspaces.unarrange",
                    "workspaces.place_asked",
                ],
            ),
        ];
        let listed: Vec<&str> = (decided.iter())
            .flat_map(|(why, words, methods)| {
                assert!(!words.is_empty(), "{why:?}: a line says why");
                methods.iter().copied()
            })
            .collect();
        let acting: Vec<String> = (every_method().into_iter())
            .filter(|(_, method)| method.does == Does::Act && method.tool.is_none())
            .map(|(name, _)| name)
            .collect();
        let unsaid: Vec<&String> = (acting.iter())
            .filter(|name| !listed.contains(&name.as_str()))
            .collect();
        assert!(
            unsaid.is_empty(),
            "these act and are no tools: mark each `tool`, or write here why it is none: {unsaid:?}"
        );
        let gone: Vec<&&str> = (listed.iter())
            .filter(|name| !acting.iter().any(|acts| acts == *name))
            .collect();
        assert!(
            gone.is_empty(),
            "these are tools now, act no more or are gone: take each out of the list: {gone:?}"
        );
        assert_eq!(listed.len(), acting.len(), "a method is written twice");
    }

    /// A guest, a machine that brings a Task, reaches only the lines that
    /// say `guest` (ADR 0125, decision 4): these alone, each with why. A
    /// mark taken in error would let any machine the Person expects for
    /// one move do more here as the Person, so a new one is added here
    /// with its reason, and with the kinds of effect it queues.
    ///
    /// A guest's call stands as a member at most, and that cap goes with
    /// what it carries into another Project during the call, not with an
    /// effect run after it (#2859). So no method a guest reaches queues an
    /// effect that carries into another Project: those are the kinds named
    /// `*-elsewhere`.
    #[test]
    fn only_these_methods_a_guest_reaches() {
        let marked: [(&str, &str, &[&str]); 12] = [
            (
                "projects.landed",
                "it says whether the move of the Project it was expected for landed here: one \
                 boolean, of that Project alone",
                &[],
            ),
            (
                "projects.take_piece",
                "it carries the moved Project's file here, a piece at a time, for that Project alone",
                &[],
            ),
            (
                "projects.arrive",
                "it lands the Project it carried, by this machine's own key, as that Project alone",
                &[],
            ),
            (
                "agents.take_piece",
                "it carries the packed Task's files here, a piece at a time",
                &[],
            ),
            (
                "agents.unpack_task",
                "it has this machine unpack the Task it carried",
                &[],
            ),
            (
                "agents.give_back",
                "it takes its copy back out when the Task stayed where it was",
                &[],
            ),
            (
                "agents.keeps",
                "it asks how this machine keeps a Task, before it packs one for here",
                &[],
            ),
            (
                "agents.moved_on",
                "it sends the Person's message to the Task it brought, and to no other",
                &["turn.start", "turn.steer", "thread.title"],
            ),
            (
                "git.folder_for",
                "it asks whether this folder takes the folder's work, before it packs any",
                &[],
            ),
            (
                "git.unpack_folder",
                "it puts the folder's work the Task goes on with here, before the Task",
                &[],
            ),
            (
                "network.meet",
                "a machine of this network shares the network's log (ADR 0164, decision 6): \
                 the method refuses every guest that is no such machine",
                &[],
            ),
            (
                "network.leave",
                "it says its move ended, so this machine expects it no more",
                &[],
            ),
        ];
        let reached: Vec<String> = (every_method().into_iter())
            .filter(|(_, method)| method.guest)
            .map(|(name, _)| name)
            .collect();
        let listed: Vec<&str> = marked.iter().map(|(name, ..)| *name).collect();
        assert_eq!(reached, listed, "the methods that say `guest`");
        for (name, _, queues) in marked {
            let elsewhere: Vec<&&str> = queues
                .iter()
                .filter(|kind| kind.ends_with("-elsewhere"))
                .collect();
            assert!(
                elsewhere.is_empty(),
                "{name} is a guest's and queues an effect that carries into another Project, \
                 which would run without the guest's cap (#2859): {elsewhere:?}"
            );
        }
    }

    /// The workspace forbids `unsafe` (`[workspace.lints]`), and a crate
    /// is held to that only as it takes the workspace's lints. These do
    /// not: each denies it and allows it where its manifest says, with
    /// its reason.
    const OWN_LINTS: [&str; 5] = [
        // The Windows installer's card: a window made of Windows' calls.
        "client/desktop/setup",
        // The launcher's calls to the system, which Rust cannot make safe.
        "platform/fence",
        // The link's glue for the phone's frame: what UniFFI generates
        // crosses to another language by pointers, and Android's one JNI
        // function. It holds no logic (`platform/link/ffi/tests/glue.rs`),
        // and the link itself takes the workspace's lints.
        "platform/link/ffi",
        // The system's call that keeps a Mac awake.
        "platform/machines/engine",
        // The Tiling's model as a client loads it: bytes cross to
        // WebAssembly's host by a pointer and a length.
        "platform/tiling/wasm",
    ];

    #[test]
    fn every_crate_takes_the_workspaces_lints() {
        let workspace = cargo("Cargo.toml");
        for member in workspace["workspace"]["members"].as_array().unwrap() {
            let member = member.as_str().unwrap();
            let manifest = cargo(&format!("{member}/Cargo.toml"));
            let takes = manifest
                .get("lints")
                .and_then(|lints| lints.get("workspace"))
                .and_then(toml::Value::as_bool)
                == Some(true);
            assert_eq!(
                takes,
                !OWN_LINTS.contains(&member),
                "{member}/Cargo.toml: a crate takes the workspace's lints, which forbid \
                 unsafe code, and only those OWN_LINTS names do not"
            );
        }
    }

    /// A long file's ceiling (#2797, Roma 2026-12-12): its `lines` and at
    /// least `LONG_ROOM` more, rounded up to 50, so two PRs that each add
    /// a few lines to a file whose ceiling was just set cannot meet at it.
    /// `client/ui/src/testing/ceilings.ts`'s `longCeiling` is its twin.
    fn long_ceiling(lines: usize) -> usize {
        (lines + LONG_ROOM).div_ceil(50) * 50
    }

    /// No file grows past its size (the deep refactor plan's §7, check 9):
    /// each crate's source file over `LONG` lines, its tests cut, has a
    /// ceiling, `long_ceiling` of its lines. A file over its ceiling
    /// fails, and so does one whose ceiling is more than `LONG_SLACK`
    /// above that rule's, which then falls to it: a file has 50 lines or
    /// more to lose before then, so two PRs that each cut a few do not
    /// meet there. A file not listed fails once it passes `LONG`. What a
    /// long file gains goes into a module of its own.
    const LONG: usize = 1000;
    const LONG_ROOM: usize = 20;
    const LONG_SLACK: usize = 50;
    // list: rust-long-files
    const LONG_FILES: &[(&str, usize)] = &[
        ("apps/agents/engine/src/lib.rs", 2950),
        ("apps/agents/engine/src/to_machine.rs", 1100),
        ("apps/agents/engine/src/transcript.rs", 1100),
        ("engine/src/main.rs", 1550),
        ("kernel/src/project.rs", 1800),
        ("kernel/src/projects.rs", 1500),
        ("kernel/src/store.rs", 1250),
        ("platform/fence/src/linux/launch.rs", 1050),
        ("platform/harnesses/engine/src/accounts/mod.rs", 1300),
        ("platform/harnesses/engine/src/list.rs", 1350),
        ("platform/network/engine/src/lib.rs", 2000),
        ("tools/fake-agent/src/subagents.rs", 1100),
    ];

    /// The step of the deep refactor plan that cuts a listed file, where it
    /// names one: a failure says it.
    const LONG_CUT_BY: &[(&str, &str)] = &[("apps/agents/engine/src/lib.rs", "P5-3")];

    /// What is wrong with `name`'s `lines` against its `ceiling`: over it,
    /// with the `road` out; or more than `slack` above `long_ceiling` of
    /// its lines, or no multiple of 50, whose ceiling then falls to the
    /// rule's (#2797, #3168). `client/ui/src/testing/ceilings.ts`'s
    /// `againstCeiling` is its twin.
    fn against_ceiling(
        name: &str,
        lines: usize,
        ceiling: usize,
        slack: usize,
        road: &str,
    ) -> Option<String> {
        if lines > ceiling {
            Some(format!(
                "{name} has {lines} lines without its tests, over its ceiling {ceiling}: {road}"
            ))
        } else if ceiling > long_ceiling(lines) + slack || !ceiling.is_multiple_of(50) {
            Some(format!(
                "{name} has {lines} lines without its tests: its ceiling is {}, not {ceiling} (#2797)",
                long_ceiling(lines)
            ))
        } else {
            None
        }
    }

    /// Every `.rs` file under `folder`, skipping `generated` and, when
    /// `skip_tests` is true, any `tests` folder.
    fn rust_files(folder: &Path, skip_tests: bool, found: &mut Vec<PathBuf>) {
        let Ok(entries) = std::fs::read_dir(folder) else {
            return;
        };
        for entry in entries {
            let path = entry.unwrap().path();
            if path.is_dir() {
                if !path.ends_with("generated") && !(skip_tests && path.ends_with("tests")) {
                    rust_files(&path, skip_tests, found);
                }
            } else if path.extension().is_some_and(|e| e == "rs") {
                found.push(path);
            }
        }
    }

    /// Every `.rs` file under `folder`, but those of a `tests` or
    /// `generated` folder.
    fn rust_sources(folder: &Path, found: &mut Vec<PathBuf>) {
        rust_files(folder, true, found);
    }

    #[test]
    fn no_file_grows_past_its_size_and_a_ceiling_follows_its_file_down() {
        let workspace = cargo("Cargo.toml");
        let mut files = Vec::new();
        for member in workspace["workspace"]["members"].as_array().unwrap() {
            rust_sources(
                &repository().join(member.as_str().unwrap()).join("src"),
                &mut files,
            );
        }
        let mut ceilings: BTreeMap<&str, usize> = LONG_FILES.iter().copied().collect();
        let mut wrong = Vec::new();
        for file in files {
            let name = file
                .strip_prefix(repository())
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/");
            let lines = crate::cut::without_tests(&read(&name)).len();
            let ceiling = ceilings.remove(name.as_str());
            let step = LONG_CUT_BY.iter().find(|(each, _)| *each == name);
            let road = format!(
                "move a part out into a module of its own{}",
                step.map(|(_, step)| format!(" ({step} of the deep refactor plan)"))
                    .unwrap_or_default()
            );
            match ceiling {
                None if lines > LONG => wrong.push(format!(
                    "{name} has {lines} lines without its tests, over {LONG}: {road}"
                )),
                Some(ceiling) => {
                    wrong.extend(against_ceiling(&name, lines, ceiling, LONG_SLACK, &road))
                }
                None => {}
            }
        }
        assert_eq!(wrong, Vec::<String>::new());
        assert_eq!(
            ceilings.keys().collect::<Vec<_>>(),
            Vec::<&&str>::new(),
            "listed but not found: take it out"
        );
    }

    /// No Rust integration test file across the workspace grows past what
    /// one reads (`LONG_TEST`), matching `apps/agents/engine/tests/architecture.rs`:
    /// there is no list of longer ones.
    #[test]
    fn no_rust_test_file_grows_past_what_one_reads() {
        const LONG_TEST: usize = 3000;
        let workspace = cargo("Cargo.toml");
        let mut files = Vec::new();
        for member in workspace["workspace"]["members"].as_array().unwrap() {
            rust_files(
                &repository().join(member.as_str().unwrap()).join("tests"),
                false,
                &mut files,
            );
        }
        let mut wrong = Vec::new();
        for file in files {
            let name = file
                .strip_prefix(repository())
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/");
            let lines = read(&name).lines().count();
            if lines > LONG_TEST {
                wrong.push(format!(
                    "{name} has {lines} lines, over {LONG_TEST}: split its tests into subject submodules"
                ));
            }
        }
        assert_eq!(wrong, Vec::<String>::new());
    }

    /// The methods that act and are no command (R4-02), calls and streams:
    /// they have no command ID, so they leave no receipt and no record, and
    /// a phone sending one again acts twice. Those are these alone; a new
    /// method that acts is a command, and one made a command leaves the
    /// list.
    // list: acting-without-receipt
    const ACTING_WITHOUT_RECEIPT: &[&str] = &[
        "agents.write",
        "browser.act",
        "browser.close",
        "browser.hand_back",
        "browser.handoff",
        "browser.input",
        "browser.left",
        "browser.let_drive",
        "browser.navigate",
        "browser.open",
        "browser.setup_cancel",
        "browser.setup_start",
        "browser.stop",
        "files.bring",
        "files.copy",
        "files.move",
        "files.place",
        "git.act",
        "git.branch",
        "git.init",
        "git.pack_folder",
        "git.revert",
        "git.rewind",
        "git.stage",
        "git.switch",
        "git.unpack_folder",
        "git.unstage",
        "harnesses.login_account",
        "harnesses.login_cancel",
        "harnesses.login_input",
        "harnesses.setup_cancel",
        "harnesses.setup_start",
        "keys.act",
        "keys.bind",
        "keys.free",
        "keys.reset",
        "keys.set_mod",
        // Roma 2026-12-16 (#3380): it starts and pairs, then is heard for as
        // long as the machine is held, so it is a stream and no command.
        "network.bring",
        "network.dial",
        "network.meet",
        "network.phrase",
        "network.team_door",
        "projects.backup",
        "pulls.act",
        "pulls.act_issue",
        "screen.shot",
        "terminal.close",
        "terminal.open",
        "terminal.resize",
        "terminal.seen",
        "terminal.stop_server",
        "terminal.write",
        "updates.app",
        "updates.check",
        "updates.later",
        "updates.restart",
        "updates.take",
        "window.answer",
        // Roma 2026-12-14: a touch keeps nothing but the last one, in
        // memory, with no row and no fact (door.rs holds it), so a second
        // is the same as the first. A method that writes is no such case.
        "window.touched",
    ];

    #[test]
    fn a_method_that_acts_is_a_command_but_those_listed() {
        let acting: BTreeSet<String> = every_method()
            .into_iter()
            .filter(|(_, method)| method.does == Does::Act && method.kind != Kind::Command)
            .map(|(name, _)| name)
            .collect();
        let listed: BTreeSet<String> = ACTING_WITHOUT_RECEIPT
            .iter()
            .map(|name| name.to_string())
            .collect();
        let new: Vec<_> = acting.difference(&listed).collect();
        assert!(
            new.is_empty(),
            "{new:?} act and are no command: make each a command, which leaves a receipt (R4-02)"
        );
        let gone: Vec<_> = listed.difference(&acting).collect();
        assert!(
            gone.is_empty(),
            "{gone:?} are commands now, or act no more: take them out of ACTING_WITHOUT_RECEIPT"
        );
    }

    /// The kernel and the engine's crate say when they have grown much
    /// (R4-03): the lines of their sources without their tests, the
    /// kernel's with `kernel/base`'s and `kernel/system`'s (#3391, which
    /// moved, and shrank nothing), have a ceiling well above them. It
    /// is a signal and no budget (Roma 2026-12-14): a slice is not cut or
    /// pressed to fit under it, and none follows the lines down. What
    /// holds the kernel's shape is who imports whom and what each module
    /// shows (`kernel-pub-items`); a slice says why its lines are the
    /// kernel's. One over its ceiling fails. The ceiling is Roma's both
    /// ways: lowered to follow the lines, it is a budget again.
    // list: kernel-lines
    const KERNEL_LINES: usize = 40_000;
    // list: engine-lines
    const ENGINE_LINES: usize = 20_000;

    #[test]
    fn the_kernel_and_the_engine_crate_grow_by_no_more_than_their_ceilings() {
        let lines = |sources: &[&str]| -> usize {
            let mut files = Vec::new();
            for source in sources {
                rust_sources(&repository().join(source), &mut files);
            }
            (files.iter())
                .map(|file| {
                    let name = file.strip_prefix(repository()).unwrap().to_string_lossy();
                    crate::cut::without_tests(&read(&name)).len()
                })
                .sum()
        };
        let wrong: Vec<String> = [
            (
                "the kernel",
                lines(&["kernel/src", "kernel/base/src", "kernel/system/src"]),
                KERNEL_LINES,
            ),
            ("engine/src", lines(&["engine/src"]), ENGINE_LINES),
        ]
        .into_iter()
        .filter(|(_, lines, ceiling)| lines > ceiling)
        .map(|(part, lines, ceiling)| {
            format!(
                "{part} has {lines} lines without its tests, over its ceiling {ceiling}: \
                 move what is one App's own into its module, or say to Roma what grew \
                 and why it is here (R4-03)"
            )
        })
        .collect();
        assert_eq!(wrong, Vec::<String>::new());
    }
}
