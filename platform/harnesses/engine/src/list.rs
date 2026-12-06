//! The Harness list is a text file of the machine (ADR 0002, decision 1):
//! `harnesses.toml` says which agent programs this computer can start, and
//! how. What a Thread on one starts with is the agents module's own, in
//! `agents.toml` (ADR 0040, decision 6).

use crate::carried::Carried;
use crate::kinds::{CLAUDE, CODEX, Kind};
use crate::model::{AccountKind, HarnessView, Icon, LimitsLook};
use crate::shadow;
use banda_kernel::{Holes, Program, ProjectId, SSH_AGENT, project_env};
use banda_look::Problem;
use schemars::JsonSchema;
use serde::Deserialize;
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// The folder of a Project's Claude Code sessions in its `data`, which
/// every Claude account's process reads and writes (ADR 0078, decision 3),
/// and which a Thread's go with it to another Project.
pub fn claude_sessions(data: &Path) -> PathBuf {
    sessions_in(data, CLAUDE.id)
}

/// The folder in a Project's `data` of the sessions of the Harness `id`,
/// when its row keeps them there ([`crate::kinds::Row::sessions`]).
fn sessions_in(data: &Path, id: &str) -> PathBuf {
    data.join("sessions").join(id)
}

/// Where a Harness's process for a Project starts, all that
/// [`Harness::launch`] takes besides the entry.
pub struct Place<'a> {
    pub project: ProjectId,
    /// The Project's own folder of Banda's, where Banda keeps its data.
    pub data: &'a Path,
    /// The Project's folder.
    pub folder: &'a Path,
    /// The holes the Project has in the fence.
    pub holes: Holes,
    /// The variables the shells its Agents run commands in get, which hand
    /// their `banda` a pass (ADR 0019).
    pub shells: &'a BTreeMap<String, String>,
    /// Whether the Person trusts the Project's folder (ADR 0083, decision 5).
    pub trusted: bool,
    /// Whether the Person said they trust the Project, and the credentials
    /// that gives ([`crate::github::credentials`]; ADR 0083, F0-3).
    pub said: bool,
    pub credentials: Credentials,
}

/// Whether a Project's Harness process may load what the Project's folder
/// names (ADR 0083, decision 5): `1` when the Person has not trusted it,
/// else empty. Every process of a Project is told, whatever the engine's
/// own environment says. The adapters Banda carries read it: Codex's marks
/// no session's folder trusted (`platform/harnesses/adapters/patches/`), and
/// Claude Code's resolves only the Person's own settings (`claude-sdk.mjs`).
pub const UNTRUSTED_VARIABLE: &str = "BANDA_UNTRUSTED";

/// An agent program and how to start it. It speaks ACP on its stdio.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Harness {
    /// How Banda names it: `claude`, `codex`.
    pub id: String,
    /// What the Person reads: `Claude Code`.
    pub name: String,
    /// What a sentence calls it, when shorter than its name: `Claude`.
    pub short: Option<String>,
    /// The program that speaks ACP: its name on PATH, or its path.
    pub command: String,
    /// Whether it is on: one turned off starts nothing new.
    pub enabled: bool,
    /// Removed from choices, with session provenance retained.
    pub retired: Option<crate::accounts::Retirement>,
    /// The program's arguments.
    pub args: Vec<String>,
    /// Variables over the environment it starts in.
    pub env: BTreeMap<String, String>,
    /// The Person's own CLI the program runs, when it runs one.
    pub cli: Option<Cli>,
    /// The Harness it is an account of, by its ID, when it is one: a
    /// second Claude Code account says `claude` (ADR 0078, decision 1).
    pub of: Option<String>,
    /// How the account pays.
    pub kind: AccountKind,
    /// A gateway account's address, where its Harness sends its requests,
    /// when Banda keeps its key ([`HarnessEntry::url`]).
    pub url: Option<String>,
    /// The login it was signed in as, as its entry keeps it (ADR 0158,
    /// decision 1).
    pub login: Option<crate::accounts::Login>,
    /// The letters of its mark, when its entry names them (decision 9).
    pub mark: Option<String>,
    /// The icon of its emblem, when its entry names one (ADR 0093).
    pub icon: Option<Icon>,
    /// Its colour, 0 its Harness's own or 1 to 4, when its entry names
    /// one (ADR 0093, decision 3).
    pub colour: Option<u8>,
    /// For a Codex account with a home of its own, the Harness's home, which
    /// its own shadows (ADR 0078, decision 3; [`crate::shadow`]).
    pub shadows: Option<PathBuf>,
    /// The file of the adapter Banda carries: only Banda's own entries
    /// have one. When the engine found the adapters and a Node on its
    /// host, the list starts the entry through it, on that Node, in place
    /// of the `command` and `args` it names (ADR 0059; [`Harnesses::carry`]).
    pub carried: Option<String>,
    /// A folder where each start of the program writes what Banda and
    /// the Harness say to each other, one ACP frame per line, for tests to
    /// replay. Only a test sets it, never a Harness list: a recording holds
    /// everything said, a secret typed into a form too.
    pub record: Option<PathBuf>,
    /// The folder its process starts in: a trusted Project's, as
    /// [`Harness::launch`] says; else the engine's own.
    pub cwd: Option<PathBuf>,
    /// The holes its process has in the fence (ADR 0083, decision 1): its
    /// Project's, as [`Harness::launch`] says; none for the machine's.
    pub holes: Holes,
    /// The Person's credentials its process gets, and those it must not.
    pub credentials: Credentials,
}

/// The Person's credentials a Harness's process gets, and those it must
/// not (ADR 0083): the GitHub token Banda read for a Project the Person
/// said they trust, and in any other every GitHub token and the SSH
/// agent's socket taken out of the environment it starts in
/// ([`Harness::launch`]). They make no other process: a process
/// started with others goes on, so a token that changes reaches the next
/// start, and whether the Person trusts the Project lets its processes go
/// anyway; one started without a token the Project now gets goes once it
/// is quiet ([`Credentials::lacks_what`]). Its `Debug` shows no value.
#[derive(Clone, Default)]
pub struct Credentials {
    /// The variables it gets.
    pub set: BTreeMap<String, String>,
    /// The variables it starts without.
    pub unset: Vec<String>,
}

impl PartialEq for Credentials {
    /// Any are as good as any other: they make no other process.
    fn eq(&self, _: &Credentials) -> bool {
        true
    }
}

impl Eq for Credentials {}

impl Credentials {
    /// Whether these lack a variable `now` sets: a host started with these
    /// goes once it is quiet, so its next start has it.
    pub fn lacks_what(&self, now: &Credentials) -> bool {
        now.set.keys().any(|name| !self.set.contains_key(name))
    }
}

impl std::fmt::Debug for Credentials {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Credentials")
            .field("set", &self.set.keys().collect::<Vec<_>>())
            .field("unset", &self.unset)
            .finish()
    }
}

/// A CLI the Person installed, which an adapter runs in place of a copy
/// of its own (ADR 0003, decision 3).
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, JsonSchema)]
pub struct Cli {
    /// Its name on PATH, or its path.
    pub program: String,
    /// The variable that tells the adapter where it is: Claude Code's
    /// `CLAUDE_CODE_EXECUTABLE`, Codex's `CODEX_PATH`.
    pub variable: String,
    /// The oldest version the adapter supports: the one it was built for.
    /// An older CLI still runs, with a warning.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub minimum: Option<String>,
}

impl Harness {
    /// The Harness it is, or is an account of: `claude` for Claude Code
    /// and for each of its accounts.
    pub fn harness(&self) -> &str {
        self.of.as_deref().unwrap_or(&self.id)
    }

    /// What the Harness it runs does its own way, when Banda knows it
    /// ([`Kind::of`]).
    pub(crate) fn row(&self) -> Option<&'static crate::kinds::Row> {
        Kind::of(self).map(Kind::row)
    }

    /// Whether it has modes of its own, and keeps a Thread's mode itself:
    /// a Harness Banda knows, or an account of one, on the adapter Banda
    /// carries for it. For any other the engine answers what it asks by
    /// the mode, and there Auto never asks (ADR 0144).
    pub fn own_modes(&self) -> bool {
        self.row().is_some() && self.carried.is_some()
    }

    /// The entry's own program with `args` after its arguments and `env`
    /// over its environment, as a Harness's sign-in in a terminal runs: the
    /// Person runs it, outside the fence.
    pub fn program(&self, args: &[String], env: &HashMap<String, String>) -> Program {
        let args = self.args.iter().chain(args).cloned().collect();
        let mut program = Program::terminal(&self.command, args);
        program.env = self.env.clone().into_iter().chain(env.clone()).collect();
        program
    }

    /// How its process starts: its `command` and `args`, with its `env`
    /// and its `credentials`, in its `cwd`: a Harness's, to start behind
    /// the fence with its `holes` in it. Shells that do not inherit its
    /// environment get the credentials as they get a pass
    /// ([`Harness::launch`]).
    pub fn start(&self) -> Program {
        let mut program = Program::harness(&self.command, self.args.clone(), self.holes.clone());
        program.env = self.env.clone();
        let set = &self.credentials.set;
        program.env.extend(set.clone());
        if let Some(variable) = self.row().and_then(|row| row.shells)
            && !set.is_empty()
            && let Some(config) = codex_config(self.env.get(variable).map(String::as_str), set)
        {
            program.env.insert(variable.to_owned(), config);
        }
        program.unset = self.credentials.unset.clone();
        program.cwd = self.cwd.clone();
        program
    }

    /// The entry as it starts on this host: through the adapter Banda
    /// carries, on the Node `carried` names, when it is one of Banda's own
    /// and the engine found them (ADR 0059); else as it is.
    fn carried_by(self, carried: Option<&Carried>) -> Harness {
        let (Some(file), Some(Carried { adapters, node })) = (&self.carried, carried) else {
            return self;
        };
        let mut env = self.env;
        if node.electron {
            env.insert("ELECTRON_RUN_AS_NODE".to_owned(), "1".to_owned());
        }
        Harness {
            command: node.program.display().to_string(),
            args: vec![adapters.join(file).display().to_string()],
            env,
            ..self
        }
    }

    /// Whether its process may load what the Project's folder names: not
    /// when [`Harness::launch`] started it for a Project the Person has
    /// not trusted.
    pub fn trusted(&self) -> bool {
        self.env
            .get(UNTRUSTED_VARIABLE)
            .is_none_or(String::is_empty)
    }

    /// Whether `other`'s process goes on with this entry's sessions: the
    /// same entry; two Claude Code accounts, whose sessions both live in
    /// the Project's folder; or a Codex Harness and its accounts, whose
    /// homes shadow its own (ADR 0078, decision 3).
    pub fn shares_sessions(&self, other: &Harness) -> bool {
        self.sessions() == other.sessions()
    }

    /// Where its sessions live, as [`Harness::shares_sessions`] tells two
    /// entries apart: its Harness's ID for every account of one that keeps
    /// them in the Project (Claude Code); for one whose homes shadow
    /// another's (Codex) the Harness it is or is an account of, where a
    /// home can shadow; else its own ID.
    pub fn sessions(&self) -> &str {
        match self.row() {
            Some(row) if row.sessions.is_some() => row.id,
            Some(row) if row.shadows && (self.shadows.is_none() || shadow::LINKS) => self.harness(),
            _ => &self.id,
        }
    }

    /// Makes its home a shadow of its Harness's, when it is a Codex account
    /// with a home of its own, before its process starts.
    /// None where links need the Person's leave ([`shadow::LINKS`]).
    pub async fn make_shadow(&self) -> std::io::Result<()> {
        #[cfg(unix)]
        if let (Some(shared), Some(home)) = (self.shadows.clone(), shadow::home(&self.env)) {
            tokio::task::spawn_blocking(move || shadow::make(&home, &shared)).await??;
        }
        Ok(())
    }

    /// Readies `session` to go on here, as it moves from the entry `from`,
    /// another account of its Harness: a Codex session forgets the hidden
    /// reasoning `from` sealed for itself, which this one cannot read
    /// (ADR 0078, decision 3). Nothing for the same entry, nor for another
    /// Harness's.
    pub async fn take_session(&self, from: &Harness, session: &str) -> std::io::Result<()> {
        if from.id == self.id || !self.row().is_some_and(|row| row.shadows) {
            return Ok(());
        }
        // An account's own home reaches the shared sessions through its shadow.
        let Some(home) = shadow::home(&self.env) else {
            return Ok(());
        };
        let session = session.to_owned();
        tokio::task::spawn_blocking(move || shadow::forget_reasoning(&home, &session).map(drop))
            .await?
    }

    /// The journal of `session` in its home, for a Harness that keeps
    /// its sessions there and not in the Project, as Codex: the file,
    /// and its place beneath the home's sessions, by which it goes to
    /// another machine (ADR 0150, decision 9). None for any other, and
    /// where there is none.
    pub async fn journal(&self, session: &str) -> std::io::Result<Option<(PathBuf, PathBuf)>> {
        let Some(home) = self.journals_home() else {
            return Ok(None);
        };
        let session = session.to_owned();
        tokio::task::spawn_blocking(move || shadow::journal(&home, &session)).await?
    }

    /// Takes the journal `from`, carried from another machine, to `at`
    /// in its home, so `session` goes on here ([`shadow::take_journal`]).
    /// Refused by a Harness that keeps no session in its home.
    pub async fn take_journal(&self, at: &Path, from: &Path, session: &str) -> std::io::Result<()> {
        let Some(home) = self.journals_home() else {
            return Err(std::io::Error::other("its sessions are not in its home"));
        };
        let (at, from, session) = (at.to_owned(), from.to_owned(), session.to_owned());
        tokio::task::spawn_blocking(move || shadow::take_journal(&home, &at, &from, &session))
            .await?
    }

    /// Its home, where its sessions stay in it: Codex's.
    fn journals_home(&self) -> Option<PathBuf> {
        let stays = self
            .row()
            .is_some_and(|row| row.sessions.is_none() && row.shadows);
        stays.then(|| shadow::home(&self.env)).flatten()
    }

    /// The entry as its process for a Project starts, from the entry and
    /// its [`Place`] alone (ADR 0108, decision 6): it, and every program
    /// it starts, an Agent's server too, carries the Project (ADR 0044,
    /// decision 2). Its process for the machine carries none.
    ///
    /// The shells its Agents run commands in get the [`Place::shells`]
    /// variables: from its environment, which a shell inherits, and, where
    /// its row names a configuration that sets them (Codex's
    /// `CODEX_CONFIG`), as `shell_environment_policy.set` there, which
    /// Codex sets in each shell after its policy's excludes.
    ///
    /// A Harness whose row keeps its sessions in the Project (Claude Code)
    /// gets their folder in the Project's `data`, one for every account,
    /// so any of them goes on with a Thread's session (ADR 0078, decision
    /// 3), and writes there (ADR 0083, decision 1).
    ///
    /// [`UNTRUSTED_VARIABLE`] says whether the Project is `trusted`, so a
    /// process started under the other trust is not this entry.
    ///
    /// It has the `holes` its Project has in the fence. It starts in the
    /// Project's `folder` once the Person trusts it; until then where the
    /// engine runs, as nothing of a folder not trusted is for a process to
    /// read as it starts (decision 5). Where the Person said they trust
    /// it, it gets their GitHub token and their SSH agent, whose socket its
    /// environment binds behind the fence; in any other, every GitHub
    /// token and `SSH_AUTH_SOCK` are taken out of the environment it
    /// starts in (F0-3).
    pub fn launch(&self, place: Place) -> Harness {
        let mut harness = self.clone();
        let mut holes = place.holes;
        (harness.env).extend(project_env(place.project).map(|(key, id)| (key.to_owned(), id)));
        (harness.env).extend(place.shells.clone());
        let untrusted = if place.trusted { "" } else { "1" };
        (harness.env).insert(UNTRUSTED_VARIABLE.to_owned(), untrusted.to_owned());
        let row = self.row();
        if let Some(variable) = row.and_then(|row| row.shells)
            && !place.shells.is_empty()
        {
            // The entry's own, else the one the engine runs with.
            let before = (self.env.get(variable).cloned()).or_else(|| std::env::var(variable).ok());
            if let Some(config) = codex_config(before.as_deref(), place.shells) {
                (harness.env).insert(variable.to_owned(), config);
            }
        }
        if let Some(row) = row
            && let Some(variable) = row.sessions
        {
            let sessions = sessions_in(place.data, row.id);
            (harness.env).insert(variable.to_owned(), sessions.display().to_string());
            holes.writes.push(sessions);
        }
        harness.cwd = place.trusted.then(|| place.folder.to_owned());
        holes.writes.extend(self.holes.writes.iter().cloned());
        holes.ssh_agent = place.said;
        harness.holes = holes;
        harness.credentials = place.credentials;
        if !place.said {
            harness.credentials.unset.push(SSH_AGENT.to_owned());
        }
        harness
    }
}

/// `before`, a `CODEX_CONFIG`, with `variables` set in Codex's shells and
/// all it said kept. They go inside the `shell_environment_policy`, or its
/// `set`, that it holds as an object, which Codex could otherwise apply
/// after them and over them; else as dotted keys. `None` when `before` is
/// not a JSON object, the adapter's form: it is left as it is.
fn codex_config(before: Option<&str>, variables: &BTreeMap<String, String>) -> Option<String> {
    use serde_json::{Map, Value};
    let mut config = match before.map(serde_json::from_str) {
        None => Map::new(),
        Some(Ok(Value::Object(config))) => config,
        Some(_) => return None,
    };
    let values = variables
        .iter()
        .map(|(name, value)| (name.clone(), Value::from(value.as_str())));
    let object =
        |config: &Map<String, Value>, key: &str| config.get(key).is_some_and(Value::is_object);
    let set = if object(&config, "shell_environment_policy.set") {
        config.get_mut("shell_environment_policy.set")
    } else if object(&config, "shell_environment_policy") {
        let policy = config
            .get_mut("shell_environment_policy")?
            .as_object_mut()?;
        Some(
            policy
                .entry("set")
                .or_insert_with(|| Value::Object(Map::new())),
        )
    } else {
        None
    };
    match set.and_then(Value::as_object_mut) {
        Some(set) => set.extend(values),
        None => config.extend(
            values.map(|(name, value)| (format!("shell_environment_policy.set.{name}"), value)),
        ),
    }
    Some(Value::Object(config).to_string())
}

/// A [`Place`] for a test: a Project the Person said they trust, with no
/// credentials.
#[cfg(test)]
pub(crate) fn at<'a>(
    project: ProjectId,
    data: &'a Path,
    folder: &'a Path,
    holes: Holes,
    shells: &'a BTreeMap<String, String>,
    trusted: bool,
) -> Place<'a> {
    Place {
        project,
        data,
        folder,
        holes,
        shells,
        trusted,
        said: true,
        credentials: Credentials::default(),
    }
}

/// The Harnesses this machine can start. Read from a file, they follow
/// it: each look at them reads it again once it changed (ADR 0016), so a
/// Harness the settings Pane or the Person's editor changed starts its
/// next process as the file now says.
#[derive(Clone, Debug, Default)]
pub struct Harnesses(Arc<Mutex<List>>);

#[derive(Debug, Default)]
struct List {
    /// The entries as they start on this host ([`Harness::carried_by`]).
    harnesses: Arc<[Harness]>,
    /// The entries as the file, or the list made in code, names them.
    listed: Vec<Harness>,
    limits: LimitsSettings,
    usage: UsageSettings,
    /// The file the list follows, and its text when last read: none when
    /// it was not there. The text, not its time and size, tells a change,
    /// as the look's files do: two quick saves of one length share both.
    file: Option<(PathBuf, Option<String>)>,
    /// Where this host keeps the adapters Banda carries and their Node,
    /// as the engine found them.
    carried: Option<Carried>,
    /// The engine's own Account folders, never supplied by an Agent.
    accounts: Option<PathBuf>,
    omarchy: Option<crate::accounts::Omarchy>,
    discover_omarchy: bool,
    excluded_omarchy: Vec<String>,
}

impl List {
    /// Starts each of `listed` as it starts on this host.
    fn list(&mut self, listed: Vec<Harness>) {
        let carried = self.carried.as_ref();
        let resolved = match &self.omarchy {
            Some(omarchy) if self.discover_omarchy => omarchy
                .merge(listed.clone())
                .into_iter()
                .filter(|h| {
                    !self.excluded_omarchy.contains(&h.id)
                        || listed.iter().any(|own| own.id == h.id)
                })
                .collect(),
            _ => listed.clone(),
        };
        self.harnesses = resolved
            .into_iter()
            .map(|harness| {
                let mut harness = harness.carried_by(carried);
                if let Some(root) = &self.accounts {
                    let variable = (harness.of.as_deref())
                        .and_then(Kind::named)
                        .map(|kind| kind.row().home);
                    let home = variable
                        .and_then(|key| harness.env.get(key))
                        .and_then(|p| dunce::canonicalize(p).ok());
                    // Exactly this Account's direct child of the engine's
                    // folder: a symlink elsewhere opens no hole.
                    if let (Ok(root), Some(home)) = (dunce::canonicalize(root), home)
                        && home.parent() == Some(root.as_path())
                        && home
                            .file_name()
                            .is_some_and(|name| name == harness.id.as_str())
                    {
                        harness.holes.writes.push(home);
                    }
                }
                harness
            })
            .collect();
        self.listed = listed;
    }
}

/// `harnesses.toml` as the settings know it (ADR 0016): its schema, the
/// text it starts as, and its check. The Harnesses a machine runs are its
/// own (ADR 0101, decision 3).
pub const FILE: banda_look::SettingsFile =
    banda_look::SettingsFile::new::<HarnessFile>("harnesses.toml", template, check)
        .class(banda_look::Class::Machine, &[]);

/// The Harnesses this machine can start, in this order.
/// Without the file, Banda starts Claude Code and Codex, each with the
/// Person's own CLI.
#[derive(Deserialize, JsonSchema)]
struct HarnessFile {
    /// One `[[harness]]` table per agent program.
    #[serde(default)]
    #[schemars(with = "Vec<HarnessEntry>")]
    harness: Vec<toml::Spanned<HarnessEntry>>,
    /// How Banda reads the usage limits of each Harness's account (ADR
    /// 0043).
    #[serde(default)]
    limits: LimitsEntry,
    /// Whether local session journals are counted (ADR 0043).
    #[serde(default)]
    usage: UsageSettings,
    #[serde(default)]
    omarchy: OmarchySettings,
}

/// Automatic discovery on Omarchy. Explicit Harness entries take priority.
#[derive(Clone, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
struct OmarchySettings {
    /// Discover installed ACP Harnesses and Accounts from Omarchy's registry.
    #[schemars(extend("default" = true))]
    enabled: bool,
    /// Discovered entries removed in Banda. Explicit entries still win.
    excluded: Vec<String>,
}
impl Default for OmarchySettings {
    fn default() -> Self {
        Self {
            enabled: true,
            excluded: vec![],
        }
    }
}

/// Local journal collection. Turning it off preserves saved totals but reads no files.
#[derive(Clone, Copy, Debug, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct UsageSettings {
    /// Read Claude Code and Codex session journals on this computer.
    #[schemars(extend("default" = true))]
    pub read: bool,
}

impl Default for UsageSettings {
    fn default() -> Self {
        Self { read: true }
    }
}

/// The `[limits]` table. Every key is optional.
#[derive(Default, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct LimitsEntry {
    /// Whether Banda reads them: off, it reads no Harness's sign-in and
    /// asks for no limits.
    #[schemars(extend("default" = true))]
    read: Option<bool>,
    /// How often it reads them while a window is open, such as `"15m"` or
    /// `"1h"`: 5 minutes or more.
    #[schemars(extend("default" = "15m"))]
    #[schemars(with = "Option<String>")]
    every: Option<toml::Spanned<String>>,
    /// The share spent, out of 100, from which the bar's widget warns.
    #[schemars(extend("default" = 80), range(min = 1, max = 100))]
    warn: Option<u8>,
    /// How the bar's widget shows the room left.
    #[schemars(extend("default" = "icon"))]
    #[schemars(with = "Option<LimitsLook>")]
    look: Option<toml::Spanned<String>>,
}

/// How Banda reads the limits, every key of `[limits]` resolved.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LimitsSettings {
    pub read: bool,
    pub every: Duration,
    pub warn: u8,
    pub look: LimitsLook,
}

impl Default for LimitsSettings {
    fn default() -> Self {
        Self {
            read: true,
            every: Duration::from_secs(15 * 60),
            warn: 80,
            look: LimitsLook::default(),
        }
    }
}

/// The least `every`: Anthropic answers a closer read with 429.
const LEAST_EVERY: Duration = Duration::from_secs(5 * 60);

/// A time such as `"15m"`: a whole number of seconds, minutes or hours.
fn every(text: &str) -> Option<Duration> {
    let text = text.trim();
    let (number, unit) = text.split_at(text.find(|c: char| !c.is_ascii_digit())?);
    let seconds = match unit.trim() {
        "s" => 1,
        "m" => 60,
        "h" => 60 * 60,
        _ => return None,
    };
    let every = Duration::from_secs(number.parse::<u64>().ok()?.checked_mul(seconds)?);
    (every >= LEAST_EVERY).then_some(every)
}

impl LimitsEntry {
    fn limits(self, path: &Path, text: &str) -> Result<LimitsSettings, Problem> {
        let base = LimitsSettings::default();
        let every = match self.every {
            None => base.every,
            Some(said) => every(said.get_ref()).ok_or_else(|| {
                let message = "`every` is a time such as \"15m\" or \"1h\", of 5 minutes or more";
                Problem::at(path, text, Some(said.span()), message.to_owned())
            })?,
        };
        let look = match self.look {
            None => base.look,
            Some(said) => LimitsLook::named(said.get_ref()).ok_or_else(|| {
                let message = "`look` is \"icon\", \"meter\", \"number\" or \"providers\"";
                Problem::at(path, text, Some(said.span()), message.to_owned())
            })?,
        };
        Ok(LimitsSettings {
            read: self.read.unwrap_or(base.read),
            every,
            warn: self.warn.unwrap_or(base.warn).clamp(1, 100),
            look,
        })
    }
}

/// One `[[harness]]` table. An entry with the ID of a Harness Banda
/// knows, `claude` or `codex`, takes each key it leaves out from Banda:
/// so a Banda that moves an adapter to a newer version moves this
/// machine's too. Any other ID needs a `name` and a `command`.
#[derive(Deserialize, JsonSchema)]
struct HarnessEntry {
    /// How Banda names it: `claude`, `codex`.
    id: String,
    /// What the Person reads: `Claude Code`.
    name: Option<String>,
    /// What a sentence calls it, when shorter than its name: `Claude`.
    short: Option<String>,
    /// The program that speaks ACP: its name on PATH, or its path.
    command: Option<String>,
    /// Whether it is on. One turned off stays in the list, with how it
    /// starts, for when it is turned on again.
    #[schemars(extend("default" = true))]
    enabled: Option<bool>,
    /// Written by the bounded Account removal operation.
    retired: Option<crate::accounts::Retirement>,
    /// The program's arguments.
    args: Option<Vec<String>>,
    /// Variables over the environment it starts in.
    env: Option<BTreeMap<String, String>>,
    /// The Person's own CLI the program runs, when it runs one.
    cli: Option<Cli>,
    /// The Harness this entry is an account of, by its ID: `claude`,
    /// `codex`, or an entry above it. An account takes that Harness's
    /// program, adapter and CLI, and adds its own name and variables, such
    /// as its `CLAUDE_CONFIG_DIR` or `CODEX_HOME` (ADR 0078, decision 1).
    of: Option<String>,
    /// How the account pays: `subscription`, `api` or `gateway`.
    #[schemars(extend("default" = "subscription"))]
    kind: Option<AccountKind>,
    /// A gateway's address, where its Harness sends its requests: Anthropic's
    /// API for Claude Code, such as `https://openrouter.ai/api`; OpenAI's
    /// Responses API for Codex, such as `https://openrouter.ai/api/v1`. Only
    /// a gateway takes one, and Banda keeps its key, in the machine's
    /// keyring, never here (ADR 0078, decision 1). A gateway with none
    /// says in its `env` how it is reached.
    url: Option<String>,
    /// The login it was signed in as: the vendor's account ID and its
    /// address. Banda writes it as a sign-in ends well, or when the Person
    /// keeps the login its folder holds, and says when the folder holds
    /// another (ADR 0158, decision 1).
    login: Option<crate::accounts::Login>,
    /// The letters of its mark, one or two: by default the first of its
    /// name, two when another account of its Harness starts the same. The
    /// emblem of a Harness Banda has no icons for shows them.
    mark: Option<String>,
    /// The icon of its emblem (ADR 0093, decision 2): `claude-code` or
    /// `claude` for Claude Code's accounts, `codex` or `chatgpt` for
    /// Codex's, or for any account `work`, `personal`, `team`, `client`,
    /// `spare`, `experiments`, `key`, `gateway`, `cloud`, `local` or `box`.
    /// By default its kind's: its Harness's program's for a subscription,
    /// `key` for an API key, `gateway` for a gateway.
    icon: Option<Icon>,
    /// Its colour: 0 its Harness's own (Claude's orange, Codex's the
    /// text's), 1 violet, 2 rose, 3 green, 4 graphite. By default a
    /// Harness's own entry takes its own, and its accounts 1 to 4 in turn.
    #[schemars(range(min = 0, max = 4))]
    colour: Option<u8>,
}

/// How many colours the accounts take in turn, after their Harness's own
/// (ADR 0093, decision 3).
pub const COLOURS: usize = 4;

impl HarnessEntry {
    /// The entry over its Harness: Banda's own of its ID, or for an
    /// account the Harness it names, from Banda or from `earlier` in the
    /// file. Banda's arguments and CLI go with Banda's command: an entry
    /// that names another command says its own.
    fn harness(mut self, earlier: &[Harness]) -> Result<Harness, String> {
        let (command, args) = (self.command.as_deref(), self.args.as_deref());
        // An entry from before accounts, Banda's adapter started from npm
        // under an ID of its own, is an account of that adapter's Harness.
        if self.of.is_none() && ADAPTERS.iter().all(|a| a.id != self.id) {
            let adapter = ADAPTERS.iter().find(|a| a.was(command, args));
            self.of = adapter.map(|a| a.id.to_owned());
        }
        let harness = self.of.clone().unwrap_or_else(|| self.id.clone());
        if ADAPTERS
            .iter()
            .any(|a| a.id == harness && a.was(command, args))
        {
            (self.command, self.args) = (None, None);
        }
        let mut base = match &self.of {
            None => known().into_iter().find(|known| known.id == self.id),
            Some(of) => Some(account_of(of, &self.id, earlier)?),
        };
        if let (Some(base), Some(command)) = (&mut base, &self.command)
            && *command != base.command
        {
            base.args.clear();
            base.cli = None;
            base.carried = None;
        }
        // The carried adapter starts only for Banda's own start: an entry
        // that names its own arguments runs them.
        if let Some(base) = &mut base
            && self.args.as_ref().is_some_and(|args| *args != base.args)
        {
            base.carried = None;
        }
        let account = self.of.is_some();
        // Banda's short name goes with Banda's name; an account keeps its
        // Harness's, as a sentence calls it Claude still.
        let short = match &self.name {
            Some(_) if !account => self.short,
            _ => self.short.or_else(|| base.as_ref()?.short.clone()),
        };
        let name = match account {
            true => self.name.or_else(|| Some(self.id.clone())),
            false => self.name.or_else(|| base.as_ref().map(|b| b.name.clone())),
        };
        let command = self
            .command
            .or_else(|| base.as_ref().map(|b| b.command.clone()));
        let (Some(name), Some(command)) = (name, command) else {
            return Err(format!(
                "Banda does not know a Harness {:?}: its entry needs a name and a command",
                self.id
            ));
        };
        if let Some(mark) = &self.mark
            && !(1..=2).contains(&mark.chars().count())
        {
            return Err(format!("`mark` is one or two letters, not {mark:?}"));
        }
        if let Some(colour) = self.colour
            && colour > COLOURS as u8
        {
            return Err(format!("`colour` is 0 to {COLOURS}, not {colour}"));
        }
        let kind = self.kind.unwrap_or_default();
        if self.url.is_some() && (kind != AccountKind::Gateway || !account) {
            return Err("only a gateway's account, `of` a Harness, takes a `url`".to_owned());
        }
        // An account is of a Harness, never of another account.
        let of = self.of.as_deref().unwrap_or(&self.id);
        if let Some(icon) = self.icon
            && let Some(owner) = icon.harness()
            && owner != of
        {
            let icon = serde_json::to_string(&icon).unwrap_or_default();
            return Err(format!(
                "`icon` {icon} is {owner}'s: an account of {of} takes its own or a neutral one"
            ));
        }
        let base = base.map(|b| (b.args, b.env, b.cli, b.carried));
        let (args, base_env, cli, carried) = base.unwrap_or_default();
        let shared_home = shadow::home(&base_env);
        let own_home = (self.env.as_ref()).and_then(|own| own.get(shadow::VARIABLE).cloned());
        // An account's variables go over its Harness's; an entry of a
        // Harness says all of its own.
        let env = match (self.env, account) {
            (Some(own), true) => base_env.into_iter().chain(own).collect(),
            (own, _) => own.unwrap_or(base_env),
        };
        let mut harness = Harness {
            id: self.id,
            name,
            short,
            command,
            enabled: self.enabled.unwrap_or(true) && self.retired.is_none(),
            retired: self.retired,
            args: self.args.unwrap_or(args),
            env,
            cli: self.cli.or(cli),
            of: self.of,
            kind,
            url: self.url,
            login: self.login,
            mark: self.mark,
            icon: self.icon,
            colour: self.colour,
            shadows: None,
            carried,
            record: None,
            cwd: None,
            holes: Holes::default(),
            credentials: Credentials::default(),
        };
        // An account that signs in in a home of its own shadows its
        // Harness's, where its row says so (Codex; ADR 0078, decision 3).
        if account
            && own_home.is_some_and(|home| !home.is_empty())
            && harness.row().is_some_and(|row| row.shadows)
        {
            harness.shadows = shared_home;
        }
        // A gateway's account sends its requests there (ADR 0078, decision 1).
        if let Some(url) = harness.url.clone() {
            let kind = Kind::of(&harness)
                .ok_or_else(|| "a gateway is an account of Claude Code or Codex".to_owned())?;
            kind.gateway(&mut harness, &url)?;
        }
        Ok(harness)
    }
}

/// The Harness `of` that the entry `id` is an account of: one above it in
/// the file, else Banda's own. It must be a Harness, not an account.
fn account_of(of: &str, id: &str, earlier: &[Harness]) -> Result<Harness, String> {
    if of == id {
        return Err(format!("{id:?} cannot be an account of itself"));
    }
    let found = (earlier.iter().find(|h| h.id == of).cloned())
        .or_else(|| known().into_iter().find(|known| known.id == of));
    match found {
        Some(harness) if harness.of.is_some() => Err(format!(
            "`of` names {of:?}, an account: an account is of a Harness"
        )),
        Some(harness) => Ok(harness),
        None => Err(format!(
            "`of` names {of:?}: no Harness Banda knows, nor one above in this file"
        )),
    }
}

/// Each entry's mark and colour among the others (ADR 0078, decisions 9
/// and 10). The mark is the first letter of its name; where another
/// account of the same Harness starts with that letter too, the first
/// two; where those match as well, the letter and its count. A Harness's
/// own entry takes its own colour, 0, and its accounts the four in turn
/// (ADR 0093, decision 3). What an entry names wins, and is taken from the
/// turn of those that name none.
fn looks(list: &[Harness]) -> Vec<(String, u8)> {
    let letters = |name: &str, n: usize| -> String {
        let mut chars = name.chars().filter(|c| c.is_alphanumeric());
        let first: String = chars
            .next()
            .into_iter()
            .flat_map(char::to_uppercase)
            .collect();
        let rest: String = chars.take(n - 1).flat_map(char::to_lowercase).collect();
        first + &rest
    };
    // Each entry's mark with one letter, and with two: what it names, else
    // its name's.
    let marks = |n| -> Vec<String> {
        (list.iter())
            .map(|h| h.mark.clone().unwrap_or_else(|| letters(&h.name, n)))
            .collect()
    };
    let (ones, twos) = (marks(1), marks(2));
    // Whether another account of the same Harness has the mark `place` has.
    let shared = |marks: &[String], place: usize| {
        (list.iter().enumerate()).any(|(at, other)| {
            at != place && other.harness() == list[place].harness() && marks[at] == marks[place]
        })
    };
    // The colours a Harness's accounts name are theirs: one that names
    // none takes, in turn, the four the others left, so an account added
    // before it repaints nothing that names its own. All four named, it
    // takes them all in turn.
    let mut named: std::collections::HashMap<&str, Vec<u8>> = Default::default();
    for one in list.iter().filter(|one| one.of.is_some()) {
        let colours = named.entry(one.harness()).or_default();
        colours.extend(
            one.colour
                .filter(|colour| (1..=COLOURS as u8).contains(colour)),
        );
    }
    let free: std::collections::HashMap<&str, Vec<u8>> = (list.iter())
        .map(|one| {
            let taken = named.get(one.harness()).map_or(&[][..], Vec::as_slice);
            let left: Vec<u8> = (1..=COLOURS as u8).filter(|c| !taken.contains(c)).collect();
            let left = if left.is_empty() {
                (1..=COLOURS as u8).collect()
            } else {
                left
            };
            (one.harness(), left)
        })
        .collect();
    (list.iter().enumerate())
        .map(|(place, harness)| {
            let unnamed_before = (list[..place].iter())
                .filter(|other| {
                    other.of.is_some()
                        && other.colour.is_none()
                        && other.harness() == harness.harness()
                })
                .count();
            let colour = harness.colour.unwrap_or(match harness.of {
                None => 0,
                Some(_) => {
                    let free = &free[harness.harness()];
                    free[unnamed_before % free.len()]
                }
            });
            let mark = if harness.mark.is_some() || !shared(&ones, place) {
                ones[place].clone()
            } else if !shared(&twos, place) {
                twos[place].clone()
            } else {
                let before = (0..place).filter(|&at| {
                    list[at].harness() == harness.harness() && twos[at] == twos[place]
                });
                format!("{}{}", ones[place], before.count() + 1)
            };
            (mark, colour)
        })
        .collect()
}

impl Harnesses {
    pub fn new(harnesses: Vec<Harness>) -> Self {
        let limits = LimitsSettings::default();
        Self::with(
            Read {
                harnesses,
                limits,
                usage: UsageSettings::default(),
                omarchy: OmarchySettings::default(),
            },
            None,
        )
    }

    fn with(read: Read, file: Option<(PathBuf, Option<String>)>) -> Self {
        let Read {
            harnesses,
            limits,
            usage,
            omarchy,
        } = read;
        let mut list = List {
            limits,
            usage,
            file,
            discover_omarchy: omarchy.enabled,
            excluded_omarchy: omarchy.excluded,
            ..List::default()
        };
        list.list(harnesses);
        Self(Arc::new(Mutex::new(list)))
    }

    /// Starts Banda's own entries through the adapters Banda carries, on
    /// the Node `carried` names, as the engine found them on its host
    /// (ADR 0059), from now on and after each read of the file; with none,
    /// as their `command` and `args` say. Every clone of the list follows.
    pub fn carry(&self, carried: Option<Carried>) {
        let mut list = self.0.lock().unwrap();
        list.carried = carried;
        let listed = std::mem::take(&mut list.listed);
        list.list(listed);
    }

    /// Gives only a created Account its own profile behind the fence.
    /// The engine sets this root, not the settings or the caller.
    pub fn accounts_in(&self, root: PathBuf) {
        let mut list = self.0.lock().unwrap();
        list.accounts = Some(root);
        let listed = std::mem::take(&mut list.listed);
        list.list(listed);
    }

    /// The Harnesses Banda starts when a machine names none: the ACP
    /// adapters for Claude Code and Codex, at versions we checked, each
    /// running the Person's own CLI. Each one signs in on its own; Banda
    /// holds no model provider's credentials.
    pub fn known() -> Self {
        Self::new(known())
    }

    /// The machine's Harness list in `path`, followed from then on. A
    /// machine with no list gets the [`known`](Self::known) Harnesses.
    pub fn load(path: &Path) -> Result<Self, String> {
        let text = read(path)?;
        let read = listed(path, text.as_deref())?;
        let result = Self::with(read, Some((path.to_owned(), text)));
        {
            let mut list = result.0.lock().unwrap();
            list.omarchy = crate::accounts::Omarchy::on_host();
            let listed = list.listed.clone();
            list.list(listed);
        }
        Ok(result)
    }

    /// The folders whose files make the list: its file's, which holds
    /// `agents.toml` too, and Omarchy's accounts', where it finds them;
    /// each resolved, as the system names what changed by the real path.
    pub(crate) fn folders(&self) -> Vec<PathBuf> {
        let list = self.0.lock().unwrap();
        let file = (list.file.as_ref()).and_then(|(path, _)| path.parent().map(Path::to_path_buf));
        let omarchy = (list.omarchy.as_ref()).map(|omarchy| omarchy.folder().to_path_buf());
        (file.into_iter().chain(omarchy))
            .map(|folder| dunce::canonicalize(&folder).unwrap_or(folder))
            .collect()
    }

    /// The list as its file says now. A file that changed into one that
    /// does not read is logged, and the list before it stays.
    fn now(&self) -> Arc<[Harness]> {
        self.followed().0
    }

    /// The list and `[limits]` as the file says now, in one read.
    pub(crate) fn followed(&self) -> (Arc<[Harness]>, LimitsSettings) {
        let mut list = self.0.lock().unwrap();
        if let Some((path, was)) = list.file.take() {
            let now = match read(&path) {
                Ok(text) if text != was => {
                    match listed(&path, text.as_deref()) {
                        Ok(read) => {
                            list.limits = read.limits;
                            list.usage = read.usage;
                            list.discover_omarchy = read.omarchy.enabled;
                            list.excluded_omarchy = read.omarchy.excluded;
                            list.list(read.harnesses);
                        }
                        Err(error) => tracing::warn!(%error, "the Harness list does not read"),
                    }
                    text
                }
                Ok(_) => was,
                Err(error) => {
                    tracing::warn!(%error, "the Harness list cannot be read");
                    was
                }
            };
            list.file = Some((path, now));
        }
        if list.omarchy.is_some() {
            let listed = list.listed.clone();
            list.list(listed);
        }
        (list.harnesses.clone(), list.limits)
    }

    pub(crate) fn usage(&self) -> (Arc<[Harness]>, UsageSettings) {
        let (harnesses, _) = self.followed();
        (harnesses, self.0.lock().unwrap().usage)
    }

    /// Whether removing this entry would reveal an Omarchy entry underneath.
    /// Built-in primary Accounts retain the normal settings reset behaviour.
    pub fn from_omarchy(&self, id: &str) -> bool {
        let list = self.0.lock().unwrap();
        list.discover_omarchy
            && list.omarchy.as_ref().is_some_and(|omarchy| {
                omarchy.merge(known()).iter().any(|h| h.id == id)
                    && !known().iter().any(|h| h.id == id)
            })
    }

    /// An entry supplied by host discovery rather than the settings file.
    /// The settings writer materializes it before its first explicit edit.
    pub fn discovered(&self, id: &str) -> Option<Harness> {
        self.followed();
        let list = self.0.lock().unwrap();
        if list.listed.iter().any(|h| h.id == id) {
            return None;
        }
        list.harnesses.iter().find(|h| h.id == id).cloned()
    }

    pub fn find(&self, id: &str) -> Option<Harness> {
        self.now().iter().find(|h| h.id == id).cloned()
    }

    /// Entry `id`, when it is on.
    pub fn get(&self, id: &str) -> Result<Harness, String> {
        match self.find(id) {
            Some(harness) if harness.enabled && harness.retired.is_none() => Ok(harness),
            Some(harness) => Err(format!("{} is turned off in harnesses.toml.", harness.name)),
            None => Err(format!("This computer has no Harness named \"{id}\".")),
        }
    }

    /// The entry that is on whose sessions live in `sessions`
    /// ([`Harness::sessions`]), for a Thread that comes from another
    /// machine, where its account had another ID (ADR 0116, decision 5):
    /// the Harness itself before an account of it, then as the file lists
    /// them.
    pub fn keeping(&self, sessions: &str) -> Option<Harness> {
        let list = self.now();
        let on = |h: &&Harness| h.enabled && h.retired.is_none() && h.sessions() == sessions;
        (list.iter().filter(on).find(|h| h.of.is_none()))
            .or_else(|| list.iter().find(on))
            .cloned()
    }

    /// Removed Accounts keep their source metadata for old sessions.
    pub fn retired(&self) -> Vec<Harness> {
        self.now()
            .iter()
            .filter(|h| h.retired.is_some())
            .cloned()
            .collect()
    }

    /// Follow later removals too, refusing a malformed cycle or destination.
    pub fn replacement(
        &self,
        id: &str,
    ) -> Result<Option<(String, banda_kernel::Participant)>, String> {
        let mut seen = std::collections::HashSet::new();
        let mut next = id.to_owned();
        let mut by = None;
        loop {
            if !seen.insert(next.clone()) {
                return Err("Account removal destinations form a cycle.".into());
            }
            let harness = self
                .find(&next)
                .ok_or_else(|| format!("Account {next} is missing."))?;
            if let Some(retired) = harness.retired {
                by.get_or_insert(retired.by);
                next = retired.to;
            } else {
                return match by {
                    Some(_) if !harness.enabled => Err(format!(
                        "Account {next} is turned off; enable it to finish moving Tasks."
                    )),
                    Some(by) => Ok(Some((next, by))),
                    None => Ok(None),
                };
            }
        }
    }

    pub fn views(&self) -> Vec<HarnessView> {
        let list = self.now();
        let looks = looks(&list);
        (list.iter().zip(looks))
            .filter(|(harness, _)| harness.retired.is_none())
            .map(|(harness, (mark, colour))| HarnessView::of(harness, mark, colour))
            .collect()
    }
}

/// An ACP adapter Banda carries (ADR 0059): the Harness it is, its npm
/// package and version (`platform/harnesses/adapters/package.json` pins
/// the same), and the Person's CLI it runs.
struct Adapter {
    id: &'static str,
    name: &'static str,
    short: &'static str,
    package: &'static str,
    version: &'static str,
    cli: (&'static str, &'static str, &'static str),
}

const ADAPTERS: [Adapter; 2] = [
    Adapter {
        id: CLAUDE.id,
        name: "Claude Code",
        short: "Claude",
        package: "@agentclientprotocol/claude-agent-acp",
        version: "0.99.1",
        // The adapter's Agent SDK 0.3.312 was built for Claude Code
        // 2.1.312 (its `claudeCodeVersion`).
        cli: ("claude", CLAUDE.cli, "2.1.312"),
    },
    Adapter {
        id: CODEX.id,
        name: "Codex",
        short: "Codex",
        package: "@agentclientprotocol/codex-acp",
        version: "2.5.0",
        // The adapter depends on `@openai/codex` ^0.165.0.
        cli: ("codex", CODEX.cli, "0.165.0"),
    },
];

/// The name of Banda's own Harness `id`, `Claude Code` for `claude`, as
/// its program is called whatever its entry is renamed to.
pub(crate) fn program(id: &str) -> Option<&'static str> {
    ADAPTERS.iter().find(|a| a.id == id).map(|a| a.name)
}

/// Each adapter as Banda starts it: from npm, as `npx` downloads it,
/// without the vendors' CLIs it never runs; or the copy Banda carries,
/// when the engine found it and a Node on its host (`Harness::start`).
pub(super) fn known() -> Vec<Harness> {
    ADAPTERS
        .iter()
        .map(|adapter| {
            let (program, variable, minimum) = adapter.cli;
            Harness {
                id: adapter.id.to_owned(),
                name: adapter.name.to_owned(),
                short: Some(adapter.short.to_owned()),
                command: "npx".to_owned(),
                args: vec!["-y".to_owned(), adapter.npm()],
                enabled: true,
                retired: None,
                env: BTreeMap::from([("npm_config_omit".to_owned(), "optional".to_owned())]),
                cli: Some(Cli {
                    program: program.to_owned(),
                    variable: variable.to_owned(),
                    minimum: Some(minimum.to_owned()),
                }),
                of: None,
                kind: AccountKind::default(),
                url: None,
                login: None,
                mark: None,
                icon: None,
                colour: None,
                shadows: None,
                carried: Some(adapter.file()),
                record: None,
                cwd: None,
                holes: Holes::default(),
                credentials: Credentials::default(),
            }
        })
        .collect()
}

impl Adapter {
    /// What `npx` names it by.
    fn npm(&self) -> String {
        format!("{}@{}", self.package, self.version)
    }

    /// The file Banda carries it as: its package's name, bundled
    /// (`platform/harnesses/adapters/build.mjs`).
    fn file(&self) -> String {
        let name = self.package.rsplit('/').next().unwrap_or(self.package);
        format!("{name}.mjs")
    }

    /// Whether `command` and `args` are how Banda started this adapter
    /// before it carried it, `npx -y <package>@<any version>`: a file that
    /// wrote that down moves to the carried one (ADR 0059, decision 9).
    fn was(&self, command: Option<&str>, args: Option<&[String]>) -> bool {
        let at = format!("{}@", self.package);
        matches!(
            (command, args),
            (Some("npx"), Some([yes, package])) if yes == "-y" && package.starts_with(&at)
        )
    }
}

/// What a `harnesses.toml` says.
struct Read {
    harnesses: Vec<Harness>,
    limits: LimitsSettings,
    usage: UsageSettings,
    omarchy: OmarchySettings,
}

fn parse(path: &Path, text: &str) -> Result<Read, Problem> {
    let file = toml::from_str::<HarnessFile>(text).map_err(|e| Problem::toml(path, text, &e))?;
    let mut harnesses = Vec::new();
    for entry in file.harness {
        let span = entry.span();
        let wrong = |message| Problem::at(path, text, Some(span), message);
        let harness = entry.into_inner().harness(&harnesses).map_err(wrong)?;
        harnesses.push(harness);
    }
    let limits = file.limits.limits(path, text)?;
    Ok(Read {
        harnesses,
        limits,
        usage: file.usage,
        omarchy: file.omarchy,
    })
}

/// The file's text; none when it is not there.
fn read(path: &Path) -> Result<Option<String>, String> {
    match std::fs::read_to_string(path) {
        Ok(text) => Ok(Some(text)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(format!("{}: {error}", path.display())),
    }
}

/// What `text` says, or the known list when there is no file.
fn listed(path: &Path, text: Option<&str>) -> Result<Read, String> {
    match text {
        Some(text) => parse(path, text).map_err(|problem| problem.to_string()),
        None => Ok(Read {
            harnesses: known(),
            limits: LimitsSettings::default(),
            usage: UsageSettings::default(),
            omarchy: OmarchySettings::default(),
        }),
    }
}

/// What is wrong in `text`, a `harnesses.toml` at `path`: what does not
/// read, and an entry's `start` from before ADR 0040, which no one reads
/// here now. That one is a hint for a file from then, to go once such
/// files are gone, not a word of the agents module's.
fn check(path: &Path, text: &str) -> Vec<Problem> {
    if let Err(problem) = parse(path, text) {
        return vec![problem];
    }
    #[derive(Deserialize)]
    struct Old {
        #[serde(default)]
        harness: Vec<OldEntry>,
    }
    #[derive(Deserialize)]
    struct OldEntry {
        id: String,
        start: Option<toml::Spanned<toml::Value>>,
    }
    let old = toml::from_str::<Old>(text)
        .map(|old| old.harness)
        .unwrap_or_default();
    old.into_iter()
        .filter_map(|entry| Some((entry.id, entry.start?.span())))
        .map(|(id, span)| {
            let moved = format!(
                "What a new Task starts with is agents.toml's now: move this to its [start.{id}]"
            );
            Problem::at(path, text, Some(span), moved)
        })
        .collect()
}

/// What `harnesses.toml` starts as when the settings Pane first writes
/// it: the known Harnesses by their IDs alone, so a change to one keeps
/// the others, and each takes how it starts from Banda.
fn template() -> String {
    let ids: String = known()
        .iter()
        .map(|harness| format!("\n[[harness]]\nid = {:?}\n", harness.id))
        .collect();
    format!(
        "#:schema ./schemas/harnesses.schema.json\n\
         # The Harnesses Banda can start, in this order. Without\n\
         # this file, the ones below. An entry with the ID of one Banda knows\n\
         # takes each key it leaves out from Banda, the adapter's version too;\n\
         # any other ID needs a name and a command. A second account of one\n\
         # is an entry with `of = \"claude\"`, its own name and its own\n\
         # CLAUDE_CONFIG_DIR (or CODEX_HOME). Check a change with:\n\
         # banda settings check\n\n[usage]\nread = true\n{ids}"
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kinds::CODEX_CONFIG;

    #[test]
    fn omarchy_accounts_follow_metadata_and_explicit_removal() {
        let root = tempfile::tempdir().unwrap();
        let home = root.path().join("home");
        let state = root.path().join("accounts");
        std::fs::create_dir_all(home.join(".claude")).unwrap();
        std::fs::create_dir_all(state.join("claude/c2")).unwrap();
        let registry = state.join("claude.json");
        std::fs::write(&registry, r#"{"accounts":[{"id":"c2","label":"C2"}]}"#).unwrap();
        let list = Harnesses::known();
        list.0.lock().unwrap().omarchy = Some(crate::accounts::Omarchy::fixture(home, state));
        let account = list.find("omarchy-claude-c2").unwrap();
        assert!(list.from_omarchy(&account.id));
        assert!(list.discovered(&account.id).is_some());
        list.0
            .lock()
            .unwrap()
            .excluded_omarchy
            .push(account.id.clone());
        assert!(list.find(&account.id).is_none());
        list.0.lock().unwrap().listed.push(account.clone());
        assert!(
            list.find(&account.id).is_some(),
            "an explicit entry overrides exclusion"
        );
        list.0.lock().unwrap().listed.pop();
        list.0.lock().unwrap().excluded_omarchy.clear();
        list.0.lock().unwrap().discover_omarchy = false;
        assert!(list.find(&account.id).is_none());
        list.0.lock().unwrap().discover_omarchy = true;
        std::fs::write(&registry, r#"{"accounts":[]}"#).unwrap();
        assert!(list.find(&account.id).is_none());
        assert!(!root.path().join("harnesses.toml").exists());
    }

    #[test]
    fn omarchy_discovery_can_be_disabled_and_rejects_unknown_options() {
        let path = Path::new("harnesses.toml");
        assert!(parse(path, "").unwrap().omarchy.enabled);
        assert!(
            !parse(path, "[omarchy]\nenabled = false")
                .unwrap()
                .omarchy
                .enabled
        );
        assert!(parse(path, "[omarchy]\ncommand = 'other'").is_err());
    }

    /// The folder of a test's Project.
    fn work() -> &'static Path {
        Path::new("/work")
    }

    fn listed_in(path: &Path, text: &str) -> Result<Vec<Harness>, Problem> {
        parse(path, text).map(|read| read.harnesses)
    }

    #[test]
    fn limits_read_from_their_table() {
        let path = Path::new("h");
        let read = |text: &str| parse(path, text).map(|read| read.limits);
        assert_eq!(read("").unwrap(), LimitsSettings::default());
        let set = read("[limits]\nread = false\nevery = \"1h\"\nwarn = 90\nlook = \"meter\"\n");
        assert_eq!(
            set.unwrap(),
            LimitsSettings {
                read: false,
                every: Duration::from_secs(3600),
                warn: 90,
                look: LimitsLook::Meter,
            }
        );
        let problem = read("[limits]\nwarn = 90\nlook = \"ring\"\n").unwrap_err();
        assert_eq!(problem.line, Some(3), "{problem}");
        assert!(problem.message.contains("`look`"), "{problem}");
        for wrong in ["\"1m\"", "\"15\"", "\"m\"", "\"15 days\""] {
            let problem = read(&format!("[limits]\nevery = {wrong}\n")).unwrap_err();
            assert_eq!(problem.line, Some(2), "{wrong}: {problem}");
        }
        assert!(read("[limits]\nnever = 1\n").is_err(), "an unknown key");
    }

    #[test]
    fn a_harness_list_reads_from_text() {
        let list = listed_in(
            Path::new("harnesses.toml"),
            r#"
            [[harness]]
            id = "fake"
            name = "Fake"
            command = "/bin/fake"
            args = ["--quiet"]
            "#,
        )
        .map(Harnesses::new)
        .unwrap();
        let fake = list.find("fake").unwrap();
        assert_eq!(fake.args, ["--quiet"]);
        assert!(list.find("claude").is_none());
        assert!(listed_in(Path::new("h"), "harness = 3").is_err());
    }

    #[test]
    fn the_list_follows_its_file() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("harnesses.toml");
        let list = Harnesses::load(&path).unwrap();
        assert!(list.find("claude").is_some(), "no file: the known ones");
        let fake = "[[harness]]\nid = \"fake\"\nname = \"Fake\"\ncommand = \"fake\"\n";
        std::fs::write(&path, fake).unwrap();
        assert!(list.find("claude").is_none());
        assert_eq!(list.get("fake").unwrap().command, "fake");
        std::fs::write(&path, format!("{fake}enabled = false\n")).unwrap();
        assert_eq!(
            list.get("fake").unwrap_err(),
            "Fake is turned off in harnesses.toml."
        );
        assert!(!list.views()[0].enabled, "a list shows it still");
        std::fs::write(&path, "harness = 3").unwrap();
        assert!(
            list.find("fake").is_some(),
            "a file that does not read changes nothing"
        );
    }

    #[test]
    fn the_template_reads_as_the_known_harnesses() {
        assert_eq!(listed_in(Path::new("h"), &template()).unwrap(), known());
        assert!(
            !template().contains("@agentclientprotocol"),
            "no version is written down"
        );
    }

    #[test]
    fn a_known_id_takes_what_its_entry_leaves_out_from_banda() {
        let list = listed_in(
            Path::new("h"),
            "[[harness]]\nid = \"codex\"\nenabled = false\n",
        )
        .unwrap();
        let codex = known().into_iter().find(|h| h.id == "codex").unwrap();
        assert_eq!(
            list,
            vec![Harness {
                enabled: false,
                ..codex
            }]
        );
        assert!(
            list.iter().all(|h| h.id != "claude"),
            "the file is the list"
        );

        let own = listed_in(
            Path::new("h"),
            "[[harness]]\nid = \"claude\"\ncommand = \"my-acp\"\n",
        )
        .unwrap();
        assert_eq!(own[0].name, "Claude Code");
        assert_eq!(own[0].short.as_deref(), Some("Claude"));
        // A name of the entry's own takes its own short name, or none.
        let named = "[[harness]]\nid = \"claude\"\nname = \"Work\"\n\
                     [[harness]]\nid = \"codex\"\nname = \"Team Codex\"\nshort = \"Team\"\n";
        let named = listed_in(Path::new("h"), named).unwrap();
        let shorts: Vec<_> = named.iter().map(|h| h.short.as_deref()).collect();
        assert_eq!(shorts, [None, Some("Team")]);
        assert_eq!(
            (own[0].args.len(), own[0].cli.is_none()),
            (0, true),
            "Banda's arguments go with Banda's command"
        );
        let flag = "[[harness]]\nid = \"claude\"\ncommand = \"npx\"\nargs = [\"x\"]\n";
        let flag = listed_in(Path::new("h"), flag).unwrap();
        assert!(
            flag[0].cli.is_some(),
            "Banda's command still runs the Person's CLI"
        );
    }

    #[test]
    fn a_carried_adapter_runs_on_the_node_the_engine_found() {
        use crate::carried::Node;
        let electron = Carried {
            node: Node {
                program: "/app/banda".into(),
                electron: true,
            },
            adapters: "/app/resources/adapters".into(),
        };
        let list = Harnesses::new(known());
        list.carry(Some(electron));
        let start = list.find("claude").unwrap().start();
        // An adapter's path is joined as the host joins one.
        let adapter = |folder: &str, name: &str| Path::new(folder).join(name).display().to_string();
        assert_eq!(start.program, "/app/banda");
        assert_eq!(
            start.args,
            [adapter("/app/resources/adapters", "claude-agent-acp.mjs")]
        );
        assert_eq!(start.env["ELECTRON_RUN_AS_NODE"], "1");
        let node = Carried {
            node: Node {
                program: "/usr/bin/node".into(),
                electron: false,
            },
            adapters: "/srv/banda/adapters".into(),
        };
        list.carry(Some(node));
        let start = list.find("codex").unwrap().start();
        assert_eq!(
            (start.program.as_str(), start.args.as_slice()),
            (
                "/usr/bin/node",
                [adapter("/srv/banda/adapters", "codex-acp.mjs")].as_slice()
            )
        );
        assert!(
            !start.env.contains_key("ELECTRON_RUN_AS_NODE"),
            "nothing for an Agent's programs to inherit"
        );
        list.carry(None);
        let npx = list.find("claude").unwrap().start();
        assert_eq!(
            (npx.program.as_str(), npx.args.as_slice()),
            ("npx", ["-y".to_owned(), ADAPTERS[0].npm()].as_slice())
        );
        assert_eq!(npx.env["npm_config_omit"], "optional", "no vendor's CLI");
    }

    #[test]
    fn what_the_engine_found_holds_as_the_list_follows_its_file() {
        use crate::carried::Node;
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("harnesses.toml");
        let carried = Carried {
            node: Node {
                program: "/usr/bin/node".into(),
                electron: false,
            },
            adapters: "/a".into(),
        };
        let list = Harnesses::load(&path).unwrap();
        list.carry(Some(carried));
        assert_eq!(
            list.find("claude").unwrap().start().program,
            "/usr/bin/node"
        );
        std::fs::write(&path, "[[harness]]\nid = \"claude\"\nname = \"Work\"\n").unwrap();
        let claude = list.find("claude").unwrap();
        assert_eq!(
            (claude.name.as_str(), claude.start().program.as_str()),
            ("Work", "/usr/bin/node")
        );
        std::fs::write(
            &path,
            "[[harness]]\nid = \"claude\"\ncommand = \"my-acp\"\n",
        )
        .unwrap();
        assert_eq!(
            list.find("claude").unwrap().start().program,
            "my-acp",
            "its own command"
        );
    }

    #[test]
    fn a_file_with_the_old_npx_start_moves_to_banda_s() {
        let old = "[[harness]]\nid = \"claude\"\ncommand = \"npx\"\n\
                   args = [\"-y\", \"@agentclientprotocol/claude-agent-acp@0.31.0\"]\n";
        let claude = known().remove(0);
        assert_eq!(listed_in(Path::new("h"), old).unwrap(), vec![claude]);
        let pinned = "[[harness]]\nid = \"claude\"\ncommand = \"npx\"\n\
                      args = [\"-y\", \"my-fork@1\"]\n";
        let pinned = listed_in(Path::new("h"), pinned).unwrap().remove(0);
        assert_eq!(pinned.args, ["-y", "my-fork@1"]);
        assert_eq!(pinned.carried, None, "its own arguments run");
        let own = "[[harness]]\nid = \"claude\"\ncommand = \"my-acp\"\n";
        assert_eq!(listed_in(Path::new("h"), own).unwrap()[0].carried, None);
    }

    #[test]
    fn the_carried_versions_are_the_host_packages() {
        let package = include_str!("../../adapters/package.json");
        for adapter in &ADAPTERS {
            let pin = format!("\"{}\": \"{}\"", adapter.package, adapter.version);
            assert!(
                package.contains(&pin),
                "{pin} in the harnesses' host package"
            );
        }
    }

    #[test]
    fn an_entrys_start_from_before_is_named() {
        let text = "[[harness]]\nid = \"claude\"\n\n[harness.start]\nmode = \"auto\"\n";
        let problems = check(Path::new("h"), text);
        assert_eq!(problems.len(), 1);
        assert!(
            problems[0].message.contains("[start.claude]"),
            "{}",
            problems[0]
        );
        assert!(check(Path::new("h"), &template()).is_empty());
    }

    #[test]
    fn a_managed_profile_opens_only_its_own_folder_in_the_fence() {
        let root = tempfile::tempdir().unwrap();
        let owned = root.path().join("accounts");
        let folder = owned.join("work");
        std::fs::create_dir_all(&folder).unwrap();
        let folder = dunce::canonicalize(folder).unwrap();
        let mut harness = known().remove(0);
        harness.id = "work".into();
        harness.of = Some("claude".into());
        harness.env.insert(
            "CLAUDE_CONFIG_DIR".into(),
            folder.to_string_lossy().into_owned(),
        );
        let mut wrong = harness.clone();
        wrong.id = "other".into();
        let list = Harnesses::new(vec![harness, wrong]);
        list.accounts_in(owned.clone());
        let work = list.get("work").unwrap();
        assert_eq!(work.holes.writes, vec![folder.clone()]);
        assert!(list.get("other").unwrap().holes.writes.is_empty());
        let in_project = work.launch(at(
            ProjectId::new(),
            root.path(),
            root.path(),
            Holes::default(),
            &BTreeMap::new(),
            false,
        ));
        assert!(in_project.holes.writes.contains(&folder));
        assert!(!in_project.holes.writes.contains(&owned));
        #[cfg(unix)]
        {
            let outside = root.path().join("outside");
            std::fs::create_dir(&outside).unwrap();
            std::fs::remove_dir(&folder).unwrap();
            std::os::unix::fs::symlink(&outside, &folder).unwrap();
            list.accounts_in(owned);
            assert!(
                list.get("work").unwrap().holes.writes.is_empty(),
                "a link outside the owned root opens no hole"
            );
        }
    }

    #[test]
    fn accounts_of_a_harness_share_their_sessions() {
        let list = known();
        let (claude, codex) = (&list[0], &list[1]);
        let second = "[[harness]]\nid = \"work\"\nname = \"Work\"\ncommand = \"acp\"\n\
                      cli = { program = \"claude\", variable = \"CLAUDE_CODE_EXECUTABLE\" }\n";
        let work = listed_in(Path::new("h"), second).unwrap().remove(0);
        assert!(claude.shares_sessions(&work) && work.shares_sessions(claude));
        let personal = "[[harness]]\nid = \"personal\"\nof = \"claude\"\n";
        let personal = listed_in(Path::new("h"), personal).unwrap().remove(0);
        assert!(
            claude.shares_sessions(&personal),
            "an account `of` Claude Code"
        );
        assert!(codex.shares_sessions(codex), "an entry its own");
        assert!(!claude.shares_sessions(codex));
        let codex_2 = Harness {
            id: "codex-2".into(),
            ..codex.clone()
        };
        assert!(
            !codex.shares_sessions(&codex_2),
            "another Codex Harness, not an account"
        );
        let work = "[[harness]]\nid = \"work\"\nof = \"codex\"\nenv = { CODEX_HOME = \"/h/.codex_work\" }\n";
        let work = listed_in(Path::new("h"), work).unwrap().remove(0);
        assert_eq!(work.shadows, shadow::home(&codex.env));
        assert_eq!(codex.shares_sessions(&work), cfg!(unix), "a Codex account");
        let alias = "[[harness]]\nid = \"alias\"\nof = \"codex\"\n";
        let alias = listed_in(Path::new("h"), alias).unwrap().remove(0);
        assert_eq!(alias.shadows, None, "the Harness's own home");
        assert!(codex.shares_sessions(&alias));
    }

    #[test]
    fn an_account_takes_its_harness_s_start_and_adds_its_own() {
        let text = "[[harness]]\nid = \"claude\"\n\n\
                    [[harness]]\nid = \"claude-personal\"\nof = \"claude\"\nname = \"Personal\"\n\
                    env = { CLAUDE_CONFIG_DIR = \"/home/a/.claude_second\" }\n";
        let list = listed_in(Path::new("h"), text).unwrap();
        let (claude, personal) = (&list[0], &list[1]);
        assert_eq!(personal.harness(), "claude");
        assert_eq!(claude.harness(), "claude", "a Harness is its own");
        assert_eq!(
            (
                &personal.command,
                &personal.args,
                &personal.cli,
                &personal.carried
            ),
            (&claude.command, &claude.args, &claude.cli, &claude.carried),
            "it starts as its Harness does, the carried adapter too"
        );
        assert_eq!(personal.env["CLAUDE_CONFIG_DIR"], "/home/a/.claude_second");
        assert_eq!(
            personal.env["npm_config_omit"], "optional",
            "over its Harness's"
        );
        assert_eq!(personal.name, "Personal");
        assert_eq!(
            personal.short.as_deref(),
            Some("Claude"),
            "a sentence says Claude"
        );
        assert_eq!(personal.kind, AccountKind::Subscription);
        assert_eq!(Kind::of(personal), Some(Kind::Claude));

        // An account of Banda's Harness needs no entry for the Harness.
        let alone = "[[harness]]\nid = \"api\"\nof = \"claude\"\nkind = \"api\"\n";
        let alone = listed_in(Path::new("h"), alone).unwrap().remove(0);
        assert_eq!((alone.name.as_str(), alone.kind), ("api", AccountKind::Api));
        assert_eq!(alone.carried, claude.carried);
        // One with a command of its own is still its Harness's.
        let own = "[[harness]]\nid = \"x\"\nof = \"codex\"\ncommand = \"my-acp\"\n";
        let own = listed_in(Path::new("h"), own).unwrap().remove(0);
        assert_eq!(
            (own.command.as_str(), own.carried.as_deref()),
            ("my-acp", None)
        );
        assert_eq!(Kind::of(&own), Some(Kind::Codex));
    }

    #[test]
    fn an_agents_shell_gets_the_variables_its_process_starts_with() {
        let shells = BTreeMap::from([
            ("BANDA_TOKEN".to_owned(), "f00d".to_owned()),
            (
                "BANDA_ENGINE".to_owned(),
                "ws://127.0.0.1:4000/ws".to_owned(),
            ),
        ]);
        let (project, data) = (ProjectId::new(), Path::new("/state/projects/p"));
        let listed = |text: &str| listed_in(Path::new("h"), text).unwrap().remove(0);
        let config = |harness: &Harness| -> serde_json::Value {
            serde_json::from_str(&harness.env[CODEX_CONFIG]).unwrap()
        };
        for harness in known() {
            let started =
                harness.launch(at(project, data, work(), Holes::default(), &shells, true));
            assert_eq!(started.env["BANDA_TOKEN"], "f00d", "{}", harness.id);
        }

        let own = listed(
            "[[harness]]\nid = \"codex\"\nname = \"Codex\"\ncommand = \"codex-acp\"\n\
             env = { CODEX_CONFIG = '{\"model\":\"o3\"}' }\n",
        );
        let config =
            config(&own.launch(at(project, data, work(), Holes::default(), &shells, true)));
        assert_eq!(config["model"], "o3", "the entry's own stays");
        assert_eq!(
            config["shell_environment_policy.set.BANDA_TOKEN"], "f00d",
            "set by Codex in each shell, over its policy"
        );

        let other =
            listed("[[harness]]\nid = \"gemini\"\nname = \"Gemini\"\ncommand = \"gemini\"\n");
        let started = other.launch(at(project, data, work(), Holes::default(), &shells, true));
        assert_eq!(started.env["BANDA_ENGINE"], "ws://127.0.0.1:4000/ws");
        assert_eq!(started.env.get(CODEX_CONFIG), None, "Codex's alone");
        let none = own.launch(at(
            project,
            data,
            work(),
            Holes::default(),
            &BTreeMap::new(),
            true,
        ));
        assert_eq!(none.env.get("BANDA_TOKEN"), None);
        assert_eq!(none.env[CODEX_CONFIG], r#"{"model":"o3"}"#, "as it was");
    }

    #[test]
    fn codex_s_shells_are_set_in_its_configuration_with_all_it_held() {
        let shells = BTreeMap::from([("BANDA_TOKEN".to_owned(), "f00d".to_owned())]);
        let config = |before: Option<&str>| -> serde_json::Value {
            serde_json::from_str(&codex_config(before, &shells).unwrap()).unwrap()
        };
        assert_eq!(
            config(None),
            serde_json::json!({ "shell_environment_policy.set.BANDA_TOKEN": "f00d" })
        );
        assert_eq!(
            config(Some(r#"{"model":"o3"}"#)),
            serde_json::json!({ "model": "o3", "shell_environment_policy.set.BANDA_TOKEN": "f00d" })
        );
        assert_eq!(
            config(Some(
                r#"{"shell_environment_policy":{"inherit":"core","set":{"A":"1"}}}"#
            )),
            serde_json::json!({ "shell_environment_policy": {
                "inherit": "core", "set": { "A": "1", "BANDA_TOKEN": "f00d" }
            } }),
            "inside the policy it holds, which would go over a dotted key"
        );
        assert_eq!(
            config(Some(r#"{"shell_environment_policy":{"inherit":"core"}}"#)),
            serde_json::json!({ "shell_environment_policy": {
                "inherit": "core", "set": { "BANDA_TOKEN": "f00d" }
            } })
        );
        assert_eq!(
            config(Some(r#"{"shell_environment_policy.set":{"A":"1"}}"#)),
            serde_json::json!({ "shell_environment_policy.set": { "A": "1", "BANDA_TOKEN": "f00d" } })
        );
        assert_eq!(codex_config(Some("model = 'o3'"), &shells), None);
    }

    #[test]
    fn every_process_of_a_project_says_whether_it_is_trusted() {
        let (project, data) = (ProjectId::new(), Path::new("/state/projects/p"));
        for harness in known() {
            let trusted = harness.launch(at(
                project,
                data,
                work(),
                Holes::default(),
                &BTreeMap::new(),
                true,
            ));
            assert!(trusted.trusted(), "{}", harness.id);
            // Said even when trusted, over what the engine's own
            // environment says.
            assert_eq!(
                trusted.start().env[UNTRUSTED_VARIABLE],
                "",
                "{}",
                harness.id
            );
            let not = harness.launch(at(
                project,
                data,
                work(),
                Holes::default(),
                &BTreeMap::new(),
                false,
            ));
            assert!(!not.trusted(), "{}", harness.id);
            assert_eq!(not.start().env[UNTRUSTED_VARIABLE], "1", "{}", harness.id);
            assert_ne!(not, trusted, "a process of the other trust is another");
            // It starts in the folder only once the Person trusts it, and
            // has the same holes in the fence either way.
            assert_eq!(
                trusted.start().cwd.as_deref(),
                Some(work()),
                "{}",
                harness.id
            );
            assert_eq!(not.start().cwd, None, "{}", harness.id);
            assert_eq!(
                not.start().holes(),
                trusted.start().holes(),
                "{}",
                harness.id
            );
        }
    }

    /// A Project the Person said they trust gives its Harness's process
    /// their GitHub token and their SSH agent; any other, neither: not even
    /// what the engine's own environment names (ADR 0083, F0-3).
    #[tokio::test]
    async fn only_a_project_said_trusted_gives_the_github_token_and_the_ssh_agent() {
        crate::github::keep(Some("t".to_owned()));
        let harness = known()[0].clone();
        let shells = BTreeMap::new();
        let launch = |said: bool, credentials| {
            let place = Place {
                said,
                credentials,
                ..at(
                    ProjectId::new(),
                    work(),
                    work(),
                    Holes::default(),
                    &shells,
                    true,
                )
            };
            harness.launch(place).start()
        };
        let started = launch(true, crate::github::credentials(true).await);
        assert_eq!(started.env.get("GH_TOKEN").map(String::as_str), Some("t"));
        assert!(started.holes().unwrap().ssh_agent);
        assert!(started.unset.is_empty());

        let started = launch(false, crate::github::credentials(false).await);
        assert!(!started.env.contains_key("GH_TOKEN"));
        assert!(!started.holes().unwrap().ssh_agent);
        for variable in ["GH_TOKEN", "GITHUB_TOKEN", SSH_AGENT] {
            assert!(
                started.unset.iter().any(|unset| unset == variable),
                "{variable}"
            );
        }
    }

    #[test]
    fn claude_s_sessions_go_in_the_project_s_folder() {
        let project = ProjectId::new();
        let data = Path::new("/state/projects/p");
        let list = known();
        let kept = Holes {
            reads: vec![data.join("files")],
            ..Holes::default()
        };
        let in_project = |harness: &Harness| {
            harness.launch(at(
                project,
                data,
                work(),
                kept.clone(),
                &BTreeMap::new(),
                true,
            ))
        };
        let claude = in_project(&list[0]);
        // Joined as the host joins a path.
        let sessions = data.join("sessions").join("claude");
        assert_eq!(
            claude.env[CLAUDE.sessions.unwrap()],
            sessions.display().to_string()
        );
        // Its process writes them behind the fence, and reads what it was
        // given to.
        let started = claude.start();
        let holes = started.holes().unwrap();
        assert_eq!(
            (&holes.writes, &holes.reads),
            (&vec![sessions], &kept.reads)
        );
        assert_eq!(started.cwd.as_deref(), Some(work()));
        let codex = in_project(&list[1]);
        assert!(
            !codex.env.contains_key(CLAUDE.sessions.unwrap()),
            "Codex keeps its own"
        );
        let said = Holes {
            ssh_agent: true,
            ..kept.clone()
        };
        assert_eq!(codex.start().holes(), Some(&said), "nor writes Claude's");
        let second = "[[harness]]\nid = \"work\"\nname = \"Work\"\ncommand = \"acp\"\n\
                      cli = { program = \"claude\", variable = \"CLAUDE_CODE_EXECUTABLE\" }\n";
        let second = listed_in(Path::new("h"), second).unwrap().remove(0);
        assert_eq!(
            second
                .launch(at(
                    project,
                    data,
                    work(),
                    Holes::default(),
                    &BTreeMap::new(),
                    true
                ))
                .env[CLAUDE.sessions.unwrap()],
            claude.env[CLAUDE.sessions.unwrap()],
            "every Claude account, one folder"
        );
    }

    #[test]
    fn a_second_entry_from_before_is_an_account() {
        let text = "[[harness]]\nid = \"claude-2\"\nname = \"Claude 2\"\ncommand = \"npx\"\n\
                    args = [\"-y\", \"@agentclientprotocol/claude-agent-acp@0.31.0\"]\n\
                    env = { CLAUDE_CONFIG_DIR = \"/home/a/.claude_second\" }\n";
        let second = listed_in(Path::new("h"), text).unwrap().remove(0);
        let claude = known().remove(0);
        assert_eq!(second.of.as_deref(), Some("claude"));
        assert_eq!(
            second.carried, claude.carried,
            "it moves to the carried adapter"
        );
        assert_eq!(second.cli, claude.cli);
        assert_eq!(second.name, "Claude 2");
        let fork = "[[harness]]\nid = \"mine\"\nname = \"Mine\"\ncommand = \"npx\"\nargs = [\"-y\", \"my-fork@1\"]\n";
        assert_eq!(
            listed_in(Path::new("h"), fork).unwrap()[0].of,
            None,
            "a fork is its own"
        );
    }

    #[test]
    fn of_names_a_harness_above_or_banda_s() {
        let wrong = |text: &str| listed_in(Path::new("h"), text).unwrap_err().message;
        assert!(wrong("[[harness]]\nid = \"a\"\nof = \"gemini\"\n").contains("no Harness"));
        assert!(wrong("[[harness]]\nid = \"claude\"\nof = \"claude\"\n").contains("itself"));
        let chained =
            "[[harness]]\nid = \"a\"\nof = \"claude\"\n[[harness]]\nid = \"b\"\nof = \"a\"\n";
        assert!(wrong(chained).contains("an account is of a Harness"));
        let mine = "[[harness]]\nid = \"gemini\"\nname = \"Gemini\"\ncommand = \"gemini-acp\"\n\
                    [[harness]]\nid = \"g2\"\nof = \"gemini\"\nname = \"Work\"\n";
        let mine = listed_in(Path::new("h"), mine).unwrap();
        assert_eq!(
            (mine[1].command.as_str(), mine[1].harness()),
            ("gemini-acp", "gemini")
        );
        assert!(
            wrong("[[harness]]\nid = \"a\"\nof = \"claude\"\nmark = \"ABC\"\n").contains("`mark`")
        );
        assert!(
            wrong("[[harness]]\nid = \"a\"\nof = \"claude\"\ncolour = 5\n").contains("`colour`")
        );
        assert!(
            wrong("[[harness]]\nid = \"a\"\nof = \"claude\"\nkind = \"free\"\n")
                .contains("`subscription`")
        );
    }

    #[test]
    fn an_account_that_names_its_colour_repaints_none_of_the_others() {
        let colours = |text: &str| -> Vec<u8> {
            let list = Harnesses::new(listed_in(Path::new("h"), text).unwrap());
            (list.views().into_iter()).map(|view| view.colour).collect()
        };
        let found = "[[harness]]\nid = \"c2\"\nof = \"claude\"\n\
                     [[harness]]\nid = \"c3\"\nof = \"claude\"\n";
        let before = colours(&format!("[[harness]]\nid = \"claude\"\n{found}"));
        // Added in the window, which names its colour, before the found two.
        let after = colours(&format!(
            "[[harness]]\nid = \"claude\"\n\
             [[harness]]\nid = \"c4\"\nof = \"claude\"\ncolour = 3\n{found}"
        ));
        assert_eq!(before, [0, 1, 2]);
        assert_eq!(after, [0, 3, 1, 2]);
    }

    #[test]
    fn marks_are_first_letters_and_accounts_take_the_four_colours_in_turn() {
        let entry = |id: &str, of: &str, name: &str| {
            format!("[[harness]]\nid = {id:?}\nof = {of:?}\nname = {name:?}\n")
        };
        let text = [
            "[[harness]]\nid = \"claude\"\n".to_owned(),
            entry("work", "claude", "Work"),
            entry("wild", "claude", "wild one"),
            "[[harness]]\nid = \"codex\"\n".to_owned(),
            entry("api", "claude", "API"),
            entry("work-2", "codex", "Work"),
            entry("again", "claude", "Wild"),
            entry("fifth", "claude", "Fifth"),
            "[[harness]]\nid = \"own\"\nof = \"claude\"\nname = \"Ж\"\nmark = \"Я\"\ncolour = 2\n"
                .to_owned(),
        ]
        .concat();
        let list = Harnesses::new(listed_in(Path::new("h"), &text).unwrap());
        let looks: Vec<_> = (list.views().into_iter())
            .map(|view| (view.mark, view.colour))
            .collect();
        assert_eq!(
            looks,
            [
                ("C".into(), 0),  // Claude Code's own entry: its own colour
                ("Wo".into(), 1), // Work and wild one share W
                ("W1".into(), 3), // wild one and Wild share Wi too; 2 is Я's
                ("C".into(), 0),  // Codex's own entry
                ("A".into(), 4),  // Claude's third account, whatever lies between
                ("W".into(), 1),  // Codex's first account: alone among Codex's
                ("W2".into(), 1), // the three free colours begin again
                ("F".into(), 3),
                ("Я".into(), 2), // what its entry names
            ]
        );
        let views = list.views();
        assert_eq!(views[1].harness, "claude");
        assert_eq!(views[0].harness, "claude");
        assert_eq!(views[5].harness, "codex");
    }

    #[test]
    fn an_account_takes_its_kinds_icon_unless_its_entry_names_one() {
        let text = concat!(
            "[[harness]]\nid = \"claude\"\n",
            "[[harness]]\nid = \"api\"\nof = \"claude\"\nkind = \"api\"\n",
            "[[harness]]\nid = \"router\"\nof = \"codex\"\nkind = \"gateway\"\n",
            "[[harness]]\nid = \"codex\"\n",
            "[[harness]]\nid = \"work\"\nof = \"codex\"\nicon = \"chatgpt\"\ncolour = 0\n",
            "[[harness]]\nid = \"home\"\nof = \"codex\"\nicon = \"personal\"\n",
            "[[harness]]\nid = \"other\"\nname = \"Other\"\ncommand = \"other-acp\"\n",
        );
        let list = Harnesses::new(listed_in(Path::new("h"), text).unwrap());
        let icons: Vec<_> = (list.views().into_iter())
            .map(|view| (view.icon, view.colour))
            .collect();
        assert_eq!(
            icons,
            [
                (Some(Icon::ClaudeCode), 0),
                (Some(Icon::Key), 1),
                (Some(Icon::Gateway), 1), // a gateway's models may be anyone's
                (Some(Icon::Codex), 0),
                (Some(Icon::Chatgpt), 0),
                (Some(Icon::Personal), 2), // the second of Codex's that name no colour
                (None, 0),                 // no icons for it: its letters
            ]
        );
    }

    #[test]
    fn an_icon_of_another_harness_or_a_sixth_colour_is_refused() {
        let wrong = |text: &str| listed_in(Path::new("h"), text).unwrap_err().message;
        let codex_on_claude = "[[harness]]\nid = \"a\"\nof = \"claude\"\nicon = \"codex\"\n";
        assert!(wrong(codex_on_claude).contains("`icon` \"codex\" is codex's"));
        let claude_on_other =
            "[[harness]]\nid = \"o\"\nname = \"O\"\ncommand = \"o\"\nicon = \"claude\"\n";
        assert!(wrong(claude_on_other).contains("`icon`"));
        let pony = wrong("[[harness]]\nid = \"a\"\nof = \"claude\"\nicon = \"pony\"\n");
        assert!(
            pony.contains("`pony`, expected one of `claude-code`"),
            "{pony}"
        );
        assert!(wrong("[[harness]]\nid = \"a\"\nof = \"claude\"\ncolour = 5\n").contains("0 to 4"));
    }

    #[test]
    fn a_new_id_needs_a_name_and_a_command_and_says_where() {
        let text =
            "[[harness]]\nid = \"claude\"\n\n[[harness]]\nid = \"gemini\"\nname = \"Gemini\"\n";
        let problem = listed_in(Path::new("h"), text).unwrap_err();
        assert!(
            problem.message.contains("needs a name and a command"),
            "{problem}"
        );
        assert_eq!(problem.line, Some(4), "{problem}");
    }

    /// What each kind of entry starts as, pinned before ADR 0108 step 5
    /// moves what differs between Harnesses into one table: the program,
    /// its arguments and folder, its environment, what it starts without,
    /// the holes in its fence, its sessions and its shadow. `BANDA_BLESS=1`
    /// writes it again. Unix paths: Windows joins them its own way.
    #[cfg(unix)]
    #[test]
    fn what_each_kind_of_entry_starts_as_stays_as_it_was() {
        use crate::carried::Node;
        let text = "\
[[harness]]
id = \"claude\"
[[harness]]
id = \"codex\"
[[harness]]
id = \"work\"
of = \"claude\"
name = \"Work\"
env = { CLAUDE_CONFIG_DIR = \"/data/accounts/work\" }
[[harness]]
id = \"team\"
of = \"codex\"
name = \"Team\"
env = { CODEX_HOME = \"/data/accounts/team\" }
[[harness]]
id = \"api\"
of = \"claude\"
kind = \"api\"
[[harness]]
id = \"router\"
of = \"claude\"
kind = \"gateway\"
url = \"https://openrouter.ai/api\"
env = { CLAUDE_CONFIG_DIR = \"/data/accounts/router\" }
[[harness]]
id = \"kimi\"
of = \"codex\"
kind = \"gateway\"
url = \"https://gateway.example/v1\"
env = { CODEX_HOME = \"/data/accounts/kimi\" }
[[harness]]
id = \"pi\"
name = \"Pi\"
command = \"pi\"
args = [\"acp\"]
";
        let list = Harnesses::new(listed_in(Path::new("h"), text).unwrap());
        list.carry(Some(Carried {
            node: Node {
                program: "/usr/bin/node".into(),
                electron: false,
            },
            adapters: "/srv/banda/adapters".into(),
        }));
        let shells = BTreeMap::from([("BANDA_TOKEN".to_owned(), "f00d".to_owned())]);
        let (project, data) = (ProjectId::new(), Path::new("/state/projects/p"));
        let mut said = String::new();
        // Each entry in a Project the Person trusts; Codex also in one they
        // do not, and with the credentials a trusted Project gives.
        let mut runs: Vec<(Harness, bool, bool)> = (list.now().iter())
            .map(|h| (h.clone(), true, false))
            .collect();
        let codex = list.find("codex").unwrap();
        runs.extend([(codex.clone(), false, false), (codex, true, true)]);
        for (harness, trusted, credentials) in runs {
            let mut started = harness.launch(at(
                project,
                data,
                work(),
                Holes::default(),
                &shells,
                trusted,
            ));
            if credentials {
                (started.credentials.set).insert("GH_TOKEN".to_owned(), "ghp".to_owned());
                (started.credentials.unset).push("SSH_AUTH_SOCK".to_owned());
            }
            let start = started.start();
            let env: BTreeMap<_, _> = start.env.iter().collect();
            said += &format!(
                "== {}{}{} (of {}, sessions {}, shadows {:?})\n{} {:?} in {:?}\n",
                harness.id,
                if trusted { "" } else { ", not trusted" },
                if credentials {
                    ", with credentials"
                } else {
                    ""
                },
                harness.harness(),
                harness.sessions(),
                harness.shadows,
                start.program,
                start.args,
                start.cwd,
            );
            for (key, value) in env {
                said += &format!("  {key}={value}\n");
            }
            said += &format!(
                "  unset {:?}\n  writes {:?}\n",
                start.unset, started.holes.writes
            );
        }
        let mut said = said.replace(&project.to_string(), "<project>");
        // The Person's home, where a shadow's shared home is; a home of
        // `/` would match every path.
        if let Some(home) = dirs::home_dir().filter(|home| home.components().count() > 1) {
            said = said.replace(&home.display().to_string(), "~");
        }
        let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/launch.txt");
        if std::env::var_os("BANDA_BLESS").is_some() {
            std::fs::write(&file, &said).unwrap();
        }
        let pinned = std::fs::read_to_string(&file).unwrap_or_default();
        assert_eq!(pinned, said, "a launch changed: BANDA_BLESS=1 writes it");
    }
}
