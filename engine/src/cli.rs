//! Command-line arguments, subcommands and `--version` formatting for `banda`.

use crate::{account, app, apps, browser, build_id, client, devices, help, places, there};
use banda_kernel::{CommandId, ProjectId};
use clap::{CommandFactory, FromArgMatches, Parser, Subcommand};
use std::ffi::OsString;
use std::path::PathBuf;

#[derive(Parser)]
#[command(
    name = "banda",
    version = env!("BANDA_VERSION"),
    about = "Banda: a tiling workspace for working with Agents."
)]
pub(crate) struct Cli {
    /// Asks another machine of hosts.toml: status, call and follow
    ///
    /// This banda acts there as a device of its own, paired once with
    /// `banda pair`. Said in `banda --help` alone (`help.rs`).
    #[arg(long, global = true, value_name = "MACHINE", hide = true)]
    pub(crate) host: Option<String>,
    #[command(subcommand)]
    pub(crate) command: Command,
}

#[derive(Subcommand)]
pub(crate) enum Command {
    /// Runs the engine for this computer.
    Serve {
        /// The port on 127.0.0.1. 0 takes the one it listened on last when
        /// that is free, else any free one.
        #[arg(long, default_value_t = 0)]
        port: u16,
        /// For a window that starts the engine: prints where it listens on
        /// the first line, and stops when stdin closes.
        #[arg(long)]
        with_parent: bool,
        /// The engine's launchd job, started again by itself with the
        /// login shell's PATH (macOS): it says so, and nothing else does.
        #[arg(long, hide = true)]
        job: bool,
    },
    /// Starts the engine when it does not run, and says how it runs.
    ///
    /// Starts the engine as this session's service when it does not run,
    /// as every command that reaches it does, and says how it runs, as
    /// `banda status` does.
    Start {
        /// For a window: prints where the engine listens on the first
        /// line, and follows it until stdin closes, which leaves it
        /// running, or until it stops. Where the engine is the window's
        /// child, this serves it, and stops it when stdin closes; but for
        /// another machine's window, over ssh, where the engine would be
        /// its child off Linux, as on a Mac with nobody logged in at its
        /// screen, it only follows the one that runs there.
        #[arg(long)]
        with_parent: bool,
    },
    /// Says whether the engine runs, and who works and who waits on it.
    ///
    /// Says whether the engine runs, since when, and its build, what this
    /// machine is: its system, and its own name and icon; and who works
    /// and who waits on it; as one JSON line. It starts nothing.
    Status {
        /// Prints a line again on each change, the current one first: with
        /// no engine, it says so and waits for one.
        #[arg(long)]
        follow: bool,
        /// For a bar that follows it: stops when stdin closes.
        #[arg(long, requires = "follow")]
        with_parent: bool,
    },
    /// Quits Banda: the engine, its Agents and any window open on it.
    ///
    /// Quits Banda: stops the engine, its Agents, Harnesses and Terminals,
    /// and any window open on it. When Agents are working it asks first.
    Stop {
        /// Stops them without asking.
        #[arg(long)]
        force: bool,
    },
    /// Pairs this banda with another machine, for `--host`.
    ///
    /// Pairs this banda as a device on another machine of hosts.toml, by
    /// your ssh login there, for `banda --host <machine>`.
    Pair { machine: String },
    /// Calls one API method and prints its answer as JSON.
    Call {
        /// For example projects.list or agents.send.
        method: String,
        /// The method's parameters, as a JSON object: `banda call
        /// agents.task '{"task": "<id>"}'`. None is `{}`.
        #[arg(value_name = "PARAMS", conflicts_with = "params")]
        given: Option<String>,
        /// The Project it is called in, by its ID, as `projects.list`
        /// says it: a Project's method needs one. An Agent's own Project
        /// when left out.
        // `--space` before ADR 0069 (grace).
        #[arg(long, alias = "space")]
        project: Option<ProjectId>,
        /// A Copy of that Project, by its name, as `projects.copies` lists
        /// them: the method acts in the Copy's folder.
        #[arg(long, requires = "project")]
        copy: Option<String>,
        /// The same, by name, as a script may write it.
        #[arg(long)]
        params: Option<String>,
        /// Repeats an earlier command safely: it runs once per ID.
        #[arg(long)]
        command: Option<CommandId>,
        #[command(flatten)]
        until: client::Until,
    },
    /// Adds a Project, or moves one to another of your machines.
    // `banda space` before ADR 0069 (grace).
    #[command(alias = "space")]
    Project {
        #[command(subcommand)]
        what: ProjectCommand,
    },
    /// This machine's updates: what it runs, and what is ready.
    ///
    /// This machine's updates (ADR 0119): what it runs, the newest its
    /// channel has, what it takes and what is ready, as one JSON line.
    ///
    /// The engine moves onto a copy in place by itself once no Turn runs,
    /// no terminal it would end is open and no key reached one for ten
    /// minutes, as machine.toml's `updates` says ("when-idle", "ask" or "off").
    Update {
        /// Looks at the channel now, and takes the newest engine when it is
        /// newer, then says what it found.
        #[arg(long)]
        check: bool,
        /// Puts this version in place, an older one too, and keeps to it:
        /// the engine moves onto it as onto any new copy, and takes none
        /// above it. `newest` takes the newest again.
        #[arg(long, value_name = "VERSION")]
        version: Option<String>,
        /// Updates this machine now: restarts the engine on the copy in
        /// place, which hands its terminals over, and asks Banda's app
        /// there to restart into its version ready; while Agents work, it
        /// asks first, as Quit does.
        #[arg(long)]
        now: bool,
        /// With --now: restarts while Agents work, without asking.
        #[arg(long, requires = "now", conflicts_with = "wait")]
        force: bool,
        /// With --now: while Agents work, updates once they are done, and
        /// stops none of them.
        #[arg(long, requires = "now")]
        wait: bool,
        /// Drops an update that waits for the Agents.
        #[arg(long, conflicts_with = "now")]
        later: bool,
        /// Prints a line again on each change, the current one first.
        #[arg(long, conflicts_with_all = ["check", "version", "now", "later"])]
        follow: bool,
    },
    /// Prints what this machine is called and drawn by.
    ///
    /// Prints what this machine is called and drawn by, as every window
    /// shows it: its name, a tab, and its icon. machine.toml in
    /// ~/.config/banda names it; Settings → Machines writes that.
    Machine {
        /// One JSON object instead: {"name", "icon"}.
        #[arg(long)]
        json: bool,
    },
    /// Prints a Project's events, one JSON object per line.
    ///
    /// Prints a Project's events, one JSON object per line; with
    /// `--machine`, those of the machine's modules, as `harnesses`'.
    Follow {
        /// The Project; `$BANDA_PROJECT` when left out, as in a terminal
        /// Banda started. With `--host` it is named.
        // `--space` before ADR 0069 (grace).
        #[arg(long, alias = "space")]
        project: Option<ProjectId>,
        /// The machine's own log, instead of a Project's.
        #[arg(long, conflicts_with = "project")]
        machine: bool,
        /// Starts after this position in the Project's log, not past its end.
        #[arg(long, default_value_t = 0)]
        after: i64,
        #[arg(long)]
        module: Option<String>,
        #[arg(long)]
        subject: Option<String>,
        /// Only events of this kind; give it more than once for more kinds.
        #[arg(long = "kind")]
        kinds: Vec<String>,
        #[command(flatten)]
        until: client::Until,
    },
    /// Prints the window's look as JSON.
    ///
    /// Prints the window's look as JSON: CSS variables from Omarchy's
    /// theme, Hyprland's windows and ~/.config/banda/look.toml, the
    /// sidebar's arrangement from ~/.config/banda/sidebar.toml, and the
    /// browser's from ~/.config/banda/browser.toml.
    Look {
        #[command(subcommand)]
        what: Option<LookCommand>,
        /// Prints it again, one JSON object per line, each time a file it
        /// reads changes or Hyprland reloads.
        #[arg(long)]
        follow: bool,
    },
    /// The Apps installed on this machine from a folder.
    ///
    /// The Apps installed on this machine from a folder, which a Person's
    /// Agent writes: start a new one, install one, list them, remove one.
    App {
        #[command(subcommand)]
        what: app::AppCommand,
    },
    /// Prints what an App keeps in a Project, as lines anyone can read.
    ///
    /// Prints what an App keeps in a Project, as lines anyone can read:
    /// its ledger and its tables' CREATE, its events, then each table a
    /// row a line, each JSON line naming the file of the export it is of.
    /// It reads the data whether the App is installed or not.
    Export {
        /// The App's id, as `clients`, or one of Banda's own.
        #[arg(long)]
        app: String,
        /// The Project; `$BANDA_PROJECT` when left out, as in a terminal
        /// Banda started.
        #[arg(long)]
        project: Option<ProjectId>,
        /// Writes the export in this folder instead, as `<app>/app.json`,
        /// `<app>/events.ndjson`, a `<app>/<table>.ndjson` for each table
        /// and, once it is whole, `<app>/done.json`. The `<app>` folder is
        /// new or empty.
        #[arg(long)]
        to: Option<PathBuf>,
    },
    /// Connect and manage Accounts through the engine, as this caller.
    Account {
        #[command(subcommand)]
        what: account::AccountCommand,
    },
    /// Set a Harness up on this machine, through the engine (ADR 0140).
    Harness {
        #[command(subcommand)]
        what: account::HarnessCommand,
    },
    /// The browser this machine's Agents use with no window (ADR 0132).
    Browser {
        #[command(subcommand)]
        what: browser::BrowserCommand,
    },
    /// The devices this machine lets in: lists, pairs or removes one.
    ///
    /// The devices this machine lets in at its door, each by its own key:
    /// lists them, pairs one, or removes one.
    Devices {
        #[command(subcommand)]
        what: devices::DevicesCommand,
    },
    /// A gateway account's key, kept in this machine's keyring.
    ///
    /// A gateway account's key, kept in this machine's keyring (ADR 0078,
    /// decision 1).
    Secret {
        #[command(subcommand)]
        what: account::SecretCommand,
    },
    /// Banda's settings files: checks, reads and changes them.
    ///
    /// Banda's settings files, in its config folder: `schema` with no
    /// file lists them. Agents and people change them; this checks them,
    /// prints what each may hold, and sets, resets and renames a key.
    Settings {
        #[command(subcommand)]
        what: SettingsCommand,
    },
    /// Banda's keys: every action, and a key bound, freed or reset.
    ///
    /// Banda's keys (ADR 0071): every action with its keys in force and
    /// whose it is, and keys.toml's lines bound, freed and reset after the
    /// look's checks.
    /// With no command, the list.
    Keys {
        #[command(subcommand)]
        what: Option<KeysCommand>,
        /// The list as JSON, one action per line.
        #[arg(long)]
        json: bool,
    },
    /// Runs one of Banda's actions in the window, by its id.
    ///
    /// Runs one of Banda's actions in the window, by its id, as its key
    /// does: `banda act overview.toggle` shows the Overview. `banda keys`
    /// lists every action, what it takes and the scope it works in: an
    /// action of a scope runs for the Pane in focus. A verb of Banda's runs
    /// the action that answers it, as `banda act new.task@1` a New Task;
    /// `banda modules` says which answers each. It prints what the
    /// engine said as one JSON line, and says why on stderr, with the exit
    /// code of the refusal, for an
    /// action Banda has not, args it does not take, and a window that is
    /// not open or does not run it.
    Act {
        /// The action's id, as `overview.toggle` or `terminal.new`, or a
        /// verb of Banda's, as `new.task@1`.
        id: String,
        /// What the action takes, as JSON: `{"address":"https://…"}`.
        #[arg(long, value_parser = |json: &str| serde_json::from_str::<banda_look::keys::Args>(json))]
        args: Option<banda_look::keys::Args>,
    },
    /// Opens Files in Banda's window on a folder.
    ///
    /// Opens Files in Banda's window on a folder: PATH, or where this
    /// runs; a file opens its folder with it picked. It shows in the
    /// Project whose folder holds it, else in the first one. Run by an
    /// Agent, it shows a folder of its Project, in its Thread's Group.
    Files {
        /// The folder or the file: absolute, from ~, or from where this
        /// runs.
        path: Option<PathBuf>,
        /// The Project it shows in.
        #[arg(long)]
        project: Option<ProjectId>,
    },
    /// Opens the Banda menu in Banda's window.
    ///
    /// Opens the Banda menu in Banda's window, as Alt+Space does: at its
    /// root, or at ROUTE: `actions` (the key sheet), `views` (the
    /// sidebar's view), `project.add` ("Add Project"), `project.<name>` (a
    /// Project's Threads), or
    /// `settings.<section>.<row>` (the settings Pane there). Other
    /// words open it with them typed in.
    Menu { route: Option<String> },
    /// Prints the Banda skill, and its topics.
    ///
    /// Prints the Banda skill: what an Agent needs to know to work in
    /// Banda and to change it for its Person, then its topics.
    Skill {
        /// Prints this topic instead.
        topic: Option<String>,
        /// Writes the skill as an Agent Skills folder, SKILL.md and
        /// references/, for a Harness to load: in this folder if it is
        /// named banda, else in banda/ inside it. Prints where.
        #[arg(long, conflicts_with = "topic")]
        export: Option<PathBuf>,
    },
    /// Prints what each module offers, one JSON object per line.
    ///
    /// Prints what each module offers, one JSON object per line: its
    /// app.toml, its engine part's methods and its window part's
    /// Panes, actions and sources, each action with its keys by level
    /// and what it takes; the window's own, the tiling's, as `window`.
    Modules {
        /// Prints its unstable marks instead, the paths a module takes that
        /// are not in the contract yet, and how many against the ceiling.
        #[arg(long)]
        unstable: bool,
    },
    /// Lists what Banda can be asked, and says what a method takes.
    ///
    /// Lists what Banda can be asked with `banda call`, a line a method:
    /// its name, its kind, whether it reads or acts, its tool, and what
    /// it is about. With a module's name, as `agents`, that module's
    /// methods; with a method's or a tool's, as `agents.send` or `send`,
    /// what it is about, the JSON Schema of what it takes and a call to
    /// start from, as one JSON object.
    Methods {
        /// A module, a method or a tool.
        name: Option<String>,
        /// The list as JSON, one method per line. One method is one JSON
        /// object either way.
        #[arg(long)]
        json: bool,
    },
    /// Prints what broke in Banda itself, the newest first.
    ///
    /// Prints what broke in Banda itself, the newest first, one JSON object
    /// per line: each Problem by its fingerprint, how often and how it broke
    /// the last time.
    Problems {
        #[command(subcommand)]
        what: Option<ProblemsCommand>,
    },
    /// Speaks MCP on stdio for an Agent in a Task.
    ///
    /// Its tools are those of Banda's methods, with the Banda skill. The
    /// agents module starts it for each session, with BANDA_TOKEN and
    /// BANDA_ENGINE.
    Mcp {
        /// The session took Banda's facts as its system prompt (ADR 0165,
        /// decision 2): its instructions say only what Banda is.
        #[arg(long, hide = true)]
        prompted: bool,
    },
    /// Runs a program behind the fence (ADR 0083, decision 1): the engine
    /// starts it so, from its own program, with the spec on an fd.
    #[command(hide = true)]
    Fence {
        /// Prints whether the fence holds here as one JSON line: over the
        /// spec on --spec-fd, else over this Banda's own folders.
        #[arg(long)]
        probe: bool,
        /// The sealed memfd that holds the spec.
        #[arg(long)]
        spec_fd: Option<i32>,
        /// A pipe to say on whether the program started: it ends with
        /// nothing said once it runs.
        #[arg(long)]
        status_fd: Option<i32>,
        /// The program, by its path or name, and its arguments.
        #[arg(last = true)]
        program: Vec<OsString>,
    },
    /// Holds the terminals of the engine that owns the socket, so they
    /// outlive its restart (ADR 0175): the engine starts it.
    #[command(hide = true)]
    Hold {
        /// The socket its engine speaks to it on.
        socket: std::path::PathBuf,
    },
    /// A tool of an Agent's, by its name: `banda send --text hello` asks
    /// what the `send` tool asks, its flags the tool's fields, and prints
    /// the answer. `banda <tool> --help` lists the flags, and `banda
    /// methods` the tools (ADR 0171, decision 3).
    #[command(external_subcommand)]
    Tool(Vec<String>),
}

impl Command {
    /// What another machine's window, or its `banda pair`, runs here over
    /// ssh, and reads: it ends as it always did
    /// ([`crate::Failure::exit_on_the_wire`]).
    pub(crate) fn on_the_wire(&self) -> bool {
        matches!(
            self,
            Command::Start { .. }
                | Command::Status { .. }
                | Command::Stop { .. }
                | Command::Devices { .. }
        )
    }
}

#[derive(Subcommand)]
pub(crate) enum ProblemsCommand {
    /// Prints one Problem's report in Markdown: what broke and where,
    /// Banda's version and system, the workspaces by their Panes' kinds
    /// (not under an Agent's pass, which sees none), and the last lines of
    /// the logs.
    Report {
        /// Its fingerprint, or as much of it as names one.
        fingerprint: String,
    },
}

#[derive(Subcommand)]
pub(crate) enum ProjectCommand {
    /// Adds a folder as a Project and prints it. A folder that already is
    /// one prints that Project, back from the archive if it was there.
    Add {
        /// The folder: absolute, from ~, or from where this runs.
        path: PathBuf,
        /// The Project's name; the folder's name when none is given.
        #[arg(long)]
        name: Option<String>,
        /// Makes the folder first when it does not exist.
        #[arg(long)]
        create: bool,
        /// Whether the Project is trusted, `trusted` in `projects.list`:
        /// true or false. Not given, a folder that looks foreign is not
        /// (`projects.foreign`).
        #[arg(long)]
        trusted: Option<bool>,
    },
    /// Moves a Project to another machine of your network, of hosts.toml,
    /// paired with `banda pair`: its Tasks, its data and its folder go,
    /// sealed to that machine alone, and here it stays to read, fenced.
    Move(there::Moving),
}

#[derive(Subcommand)]
pub(crate) enum LookCommand {
    /// Checks look.toml, sidebar.toml, browser.toml, a theme's
    /// theme.toml, banda.toml or colors.toml, or with no files every
    /// settings file, as `banda settings check` does. Prints
    /// path:line:column: problem and exits 1 when anything is wrong; prints
    /// nothing when all is well.
    Check { files: Vec<PathBuf> },
    /// Lists the themes there are, one JSON object per line.
    Themes,
}

#[derive(Subcommand)]
pub(crate) enum KeysCommand {
    /// Binds KEY to ACTION, as `Alt+M column.maximize`. Refuses, saying
    /// why, an action Banda has not, args it does not take, and a key
    /// the window's fields would type.
    Bind {
        key: String,
        action: String,
        /// What the action takes, as JSON: `{"address":"https://…"}`.
        #[arg(long, value_parser = |json: &str| serde_json::from_str::<banda_look::keys::Args>(json))]
        args: Option<banda_look::keys::Args>,
        /// The scope's table for an action of a scope, as `composer`.
        #[arg(long)]
        scope: Option<String>,
    },
    /// Frees KEY: it goes to the Pane.
    Free {
        key: String,
        #[arg(long)]
        scope: Option<String>,
    },
    /// Takes the Person's line of KEY out, so Banda's own is back.
    Reset {
        key: String,
        #[arg(long)]
        scope: Option<String>,
    },
    /// Sets the mod, one or two of Alt, Ctrl and Super, as `Ctrl+Alt`, and
    /// moves the Person's lines with it.
    Mod { keys: String },
}

#[derive(Subcommand)]
pub(crate) enum SettingsCommand {
    /// Checks the files given, or with none every settings file there
    /// is. Prints path:line:column: problem and exits 1 when anything is
    /// wrong; prints nothing when all is well.
    Check { files: Vec<PathBuf> },
    /// Prints a file's JSON Schema: every key it may hold, with its type
    /// and what it does. With no file, the list of files.
    Schema {
        #[arg(value_parser = file_names())]
        file: Option<String>,
        /// Writes every file's schema into the config folder's schemas/
        /// instead, where the files' `#:schema` lines point an editor.
        /// `banda look --follow` does it as it starts.
        #[arg(long, conflicts_with = "file")]
        export: bool,
    },
    /// Sets one key, as the settings Pane does, and leaves every other
    /// line and comment as it was. VALUE is TOML (`3`, `true`,
    /// `["a", "b"]`), or else taken as a string. Refuses, saying why
    /// as `check` does, when the file would then be wrong.
    Set {
        #[arg(value_parser = file_names())]
        file: String,
        /// Dotted: `tile.border`.
        key: String,
        value: String,
    },
    /// Takes one key out of the file, so the layer under it shows again.
    Reset {
        #[arg(value_parser = file_names())]
        file: String,
        key: String,
    },
    /// Prints what a file says now, a key a line, with where each value
    /// comes from: your file and its line, the theme, or Banda's own.
    /// With KEY, that key, or the keys of that table (`sound`).
    Get {
        #[arg(value_parser = file_names())]
        file: String,
        key: Option<String>,
    },
    /// Names one key otherwise, where it is, its value and comments kept:
    /// `rename keys.toml 'binds."Alt+J"' Alt+Q` gives a line another key.
    Rename {
        #[arg(value_parser = file_names())]
        file: String,
        key: String,
        /// The key's new name, as is: `Alt+Q`.
        to: String,
    },
}

fn file_names() -> clap::builder::PossibleValuesParser {
    clap::builder::PossibleValuesParser::new(apps::SETTINGS.files().map(|file| file.name))
}

/// What `--version` says after its app's name. Its first line is the
/// version, the commit it was built from with its date, and the build id
/// last, as `0.761.0 (a1b2c3d, 2026-11-08) (build 16da2821…)`: the
/// window runs its copy of this program once with it, and runs the copy
/// only when it says what the program it copied says (ADR 0086, decision
/// 2). The three lines after are the contracts' numbers, all compiled in
/// (ADR 0092, decision 6): the protocol, the App API Banda's own Apps are
/// written to, and each engine part's migrations. What reads the version
/// reads the first line, and a window's Test of a machine keeps eight
/// lines of its probe, so no line is added here without it.
fn version_said(built: Option<&str>, build: Option<&str>, migrations: &[(&str, usize)]) -> String {
    let built = built.map(|built| format!(" ({built})"));
    let build = build.map(|build| format!(" (build {build})"));
    let steps: Vec<String> = (migrations.iter())
        .map(|(part, steps)| format!("{part} {steps}"))
        .collect();
    let contracts = format!(
        "\nprotocol {}\napp api {}\nmigrations {}",
        banda_kernel::devices::PROTOCOLS.max,
        apps::API,
        steps.join(", ")
    );
    [
        Some(env!("BANDA_VERSION").to_owned()),
        built,
        build,
        Some(contracts),
    ]
    .into_iter()
    .flatten()
    .collect()
}

/// The command line, with `--version` saying its app's name first, as
/// `Banda Dev 0.1763.0 (…)`: one line says which Banda answered (ADR 0141,
/// decision 4), and [`version_said`] the rest.
pub(crate) fn parse() -> Cli {
    let version = version_said(
        banda_kernel::built_said().as_deref(),
        build_id::own().as_deref(),
        apps::MIGRATIONS,
    );
    // clap takes a version that lives as long as the program.
    let version: &'static str = Box::leak(version.into_boxed_str());
    let command = Cli::command()
        .display_name(places::app_name())
        .version(version);
    let matches = help::grouped(command).get_matches();
    Cli::from_arg_matches(&matches).unwrap_or_else(|error| error.exit())
}

#[cfg(test)]
mod tests {
    use super::version_said;

    #[test]
    fn version_says_the_commit_and_the_build_on_its_first_line() {
        let version = env!("BANDA_VERSION");
        let said = version_said(
            Some("a1b2c3d, 2026-11-08"),
            Some("16da2821"),
            &[("agents", 31), ("files", 1)],
        );
        assert_eq!(
            said.lines().collect::<Vec<_>>(),
            [
                format!("{version} (a1b2c3d, 2026-11-08) (build 16da2821)"),
                format!("protocol {}", banda_kernel::devices::PROTOCOLS.max),
                format!("app api {}", crate::apps::API),
                "migrations agents 31, files 1".to_owned(),
            ]
        );
        // A build by hand is told no commit, and one with no build id
        // says none.
        assert_eq!(version_said(None, None, &[]).lines().next(), Some(version));
    }
}
