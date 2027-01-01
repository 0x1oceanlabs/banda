//! `harnesses.toml` schema, parsing, validation, template, and Banda's
//! built-in Harness entries (`known`, `program`, carried ACP adapters).

use super::limits::{LimitsEntry, LimitsSettings};
use super::native;
use super::{Cli, Credentials, Harness};
use crate::accounts::entries;
use crate::kinds::{CLAUDE, CODEX, Kind};
use crate::model::{AccountKind, Icon};
use crate::shadow;
use banda_kernel::{Holes, PersonId};
use banda_look::Problem;
use schemars::JsonSchema;
use serde::Deserialize;
use std::collections::BTreeMap;
use std::path::Path;

/// `harnesses.toml` as the settings know it (ADR 0016): its schema, the
/// text it starts as, and its check. The Harnesses a machine runs are its
/// own (ADR 0101, decision 3).
pub const FILE: banda_look::SettingsFile =
    banda_look::SettingsFile::new::<HarnessFile>("harnesses.toml", template, check)
        .class(banda_look::Class::Machine, &[])
        .only_the_person(only_the_person);

/// The keys of a `[[harness]]` entry that change what runs, or where the
/// engine writes for it: which entry it is, its program and arguments, its
/// environment, its CLI, the Harness it is an account of, the adapter
/// Banda carries for it, and its recording's folder.
const RUNS: [&str; 9] = [
    "id", "command", "args", "env", "cli", "of", "carried", "record", "retired",
];

/// The keys of a `[[harness]]` entry that say how an Account shows and
/// whether it is offered: they change through `harnesses`' commands, the
/// one door to an Account (ADR 0108, decision 1).
const ACCOUNT: [&str; 4] = ["name", "icon", "colour", "enabled"];

const RUNS_WORDS: &str = "Only your Person changes which program a Harness runs, with what, and \
                          where Banda writes for it. Give them the line, to set it themselves.";

/// Why only the Person changes the key of `parts` of harnesses.toml (ADR
/// 0083): what runs, and an Account, which its own commands change.
fn only_the_person(parts: &[&str], value: Option<&str>) -> Option<&'static str> {
    // An entry's key of `keys`, or a whole entry set at once that names
    // one of them.
    let touches = |keys: &[&str]| match parts {
        ["harness", _] => banda_look::file::names(value, keys),
        ["harness", _, leaf, ..] => keys.contains(leaf),
        _ => false,
    };
    match parts {
        ["harness"] => Some(RUNS_WORDS),
        ["harness", _] if value.is_none() => Some(RUNS_WORDS),
        _ if touches(&RUNS) => Some(RUNS_WORDS),
        _ if touches(&ACCOUNT) => Some(crate::accounts::BY_ITS_COMMANDS),
        _ => None,
    }
}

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
pub(super) struct OmarchySettings {
    /// Discover installed ACP Harnesses and Accounts from Omarchy's registry.
    #[schemars(extend("default" = true))]
    pub(super) enabled: bool,
    /// Discovered entries removed in Banda. Explicit entries still win.
    pub(super) excluded: Vec<String>,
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
    /// The Person it is kept for, a member's own sign-in whose Tasks alone
    /// run on it. None, as every entry before it: the machine's.
    person: Option<PersonId>,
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
    /// When the Person gave it its name and icon, in ms since the epoch.
    /// Banda writes it as they name it, here or on another machine that
    /// holds its login: the last naming is its name on all of them (ADR
    /// 0174, decision 5).
    named_at: Option<i64>,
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
            Some(of) => Some(entries::account_of(of, &self.id, earlier)?),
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
        let kind = self.kind.unwrap_or_default();
        entries::checked(entries::Keys {
            id: &self.id,
            of: self.of.as_deref(),
            kind,
            url: self.url.as_deref(),
            mark: self.mark.as_deref(),
            colour: self.colour,
            icon: self.icon,
        })?;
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
            person: self.person,
            url: self.url,
            login: self.login,
            named_at: self.named_at,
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

/// An ACP adapter Banda carries (ADR 0059): the Harness it is, its npm
/// package and version (`platform/harnesses/adapters/package.json` pins
/// the same), and the Person's CLI it runs.
pub(super) struct Adapter {
    id: &'static str,
    name: &'static str,
    short: &'static str,
    pub(super) package: &'static str,
    pub(super) version: &'static str,
    cli: (&'static str, &'static str, &'static str),
}

pub(super) const ADAPTERS: [Adapter; 2] = [
    Adapter {
        id: CLAUDE.id,
        name: "Claude Code",
        short: "Claude",
        package: "@agentclientprotocol/claude-agent-acp",
        version: "0.118.1",
        // The oldest Claude Code the adapter runs on: it hands a session's
        // MCP servers and settings over stdin, which Claude Code reads from
        // 2.1.327 on, and refuses an older one (#4723).
        cli: ("claude", CLAUDE.cli.unwrap(), "2.1.327"),
    },
    Adapter {
        id: CODEX.id,
        name: "Codex",
        short: "Codex",
        package: "@agentclientprotocol/codex-acp",
        version: "2.5.0",
        // The adapter depends on `@openai/codex` ^0.165.0.
        cli: ("codex", CODEX.cli.unwrap(), "0.165.0"),
    },
];

/// The name of Banda's own Harness `id`, `Claude Code` for `claude`, as
/// its program is called whatever its entry is renamed to.
pub(crate) fn program(id: &str) -> Option<&'static str> {
    if let Some(native) = native::NATIVE.iter().find(|native| native.row.id == id) {
        return Some(native.name);
    }
    ADAPTERS.iter().find(|a| a.id == id).map(|a| a.name)
}

pub(super) fn built_in(
    id: &str,
    name: &str,
    short: &str,
    command: &str,
    args: Vec<String>,
) -> Harness {
    Harness {
        id: id.to_owned(),
        name: name.to_owned(),
        short: Some(short.to_owned()),
        command: command.to_owned(),
        args,
        enabled: true,
        retired: None,
        env: BTreeMap::new(),
        cli: None,
        of: None,
        kind: AccountKind::default(),
        person: None,
        url: None,
        login: None,
        named_at: None,
        mark: None,
        icon: None,
        colour: None,
        shadows: None,
        carried: None,
        record: None,
        cwd: None,
        holes: Holes::default(),
        credentials: Credentials::default(),
    }
}

/// Each built-in Harness as Banda starts it: the carried ACP adapters for
/// Claude Code and Codex, then the CLIs with native ACP support.
pub(crate) fn known() -> Vec<Harness> {
    let mut list: Vec<Harness> = ADAPTERS
        .iter()
        .map(|adapter| {
            let (program, variable, minimum) = adapter.cli;
            Harness {
                env: BTreeMap::from([("npm_config_omit".to_owned(), "optional".to_owned())]),
                cli: Some(Cli {
                    program: program.to_owned(),
                    variable: variable.to_owned(),
                    minimum: Some(minimum.to_owned()),
                }),
                carried: Some(adapter.file()),
                ..built_in(
                    adapter.id,
                    adapter.name,
                    adapter.short,
                    "npx",
                    vec!["-y".to_owned(), adapter.npm()],
                )
            }
        })
        .collect();
    list.extend(native::NATIVE.iter().map(native::Native::entry));
    list
}

impl Adapter {
    /// What `npx` names it by.
    pub(super) fn npm(&self) -> String {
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
pub(super) struct Read {
    pub(super) harnesses: Vec<Harness>,
    pub(super) limits: LimitsSettings,
    pub(super) usage: UsageSettings,
    pub(super) omarchy: OmarchySettings,
}

pub(super) fn parse(path: &Path, text: &str) -> Result<Read, Problem> {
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
pub(super) fn read(path: &Path) -> Result<Option<String>, String> {
    banda_look::file::text(path).map_err(|error| format!("{}: {error}", path.display()))
}

/// What `text` says, or the known list when there is no file.
pub(super) fn listed(path: &Path, text: Option<&str>) -> Result<Read, String> {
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
pub(super) fn check(path: &Path, text: &str) -> Vec<Problem> {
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
pub(super) fn template() -> String {
    let ids: String = known()
        .iter()
        .map(|harness| {
            let mut entry = format!("\n[[harness]]\nid = {:?}\n", harness.id);
            // Stable and Dev share this file. Older engines need a complete ACP entry.
            if matches!(
                Kind::named(&harness.id),
                Some(Kind::Grok | Kind::OpenCode | Kind::Goose)
            ) {
                entry.push_str(&format!(
                    "name = {:?}\nshort = {:?}\ncommand = {:?}\nargs = {:?}\n",
                    harness.name,
                    harness.short.as_deref().unwrap_or(&harness.name),
                    harness.command,
                    harness.args
                ));
            }
            entry
        })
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

/// The entries `text` lists, for a test.
#[cfg(test)]
pub(crate) fn listed_in(path: &Path, text: &str) -> Result<Vec<Harness>, Problem> {
    parse(path, text).map(|read| read.harnesses)
}
