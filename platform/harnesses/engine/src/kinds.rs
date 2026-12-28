//! What differs between the Harnesses Banda knows, one row each (ADR 0108,
//! decision 6): where an account keeps its sign-in, where its sessions
//! and journals are, how it reaches a gateway, and how it signs in. The
//! rest of the module asks the row, never a Harness's name.

use crate::Harness;
use crate::accounts::secrets::GETTING;
use serde_json::{Map, Value};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// What Codex's adapter takes as Codex's configuration for each of its
/// sessions: a JSON object, whose keys may be dotted paths, as Codex's
/// `-c` takes them.
pub(crate) const CODEX_CONFIG: &str = "CODEX_CONFIG";

/// The provider a Codex gateway account names for itself.
pub(crate) const CODEX_PROVIDER: &str = "banda-gateway";

/// How long Codex waits for `banda secret get`: for the keyring, then for
/// the password manager a reference names, each to be unlocked (ADR 0078,
/// decision 1), and to hear why where one was not.
pub(crate) const SECRET_WAIT_MS: u64 = GETTING.as_millis() as u64 + 5_000;

/// A Harness Banda knows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Claude,
    Codex,
    Antigravity,
    Grok,
    OpenCode,
    Goose,
}

/// A journal folder always names the decoder that can read it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Journal {
    Claude,
    Codex,
}

/// What a Harness Banda knows does its own way.
pub(crate) struct Row {
    /// Its ID, as its built-in entry's.
    pub id: &'static str,
    /// The CLI binary name it runs (`claude`, `codex`, `agy`).
    pub program: &'static str,
    /// The variable that names an account's home, where it keeps its
    /// sign-in, when the Harness supports separate profile folders via env.
    pub home: Option<&'static str>,
    pub default_home: &'static str,
    /// The variable that tells its adapter where its CLI is; `None` when
    /// the CLI itself speaks ACP natively.
    pub cli: Option<&'static str>,
    /// The folder of its home its JSONL usage journals are in, if any.
    pub journals: Option<(&'static str, Journal)>,
    /// The way a Person signs in to their own plan at this machine, in
    /// their browser: the one a setup takes for a subscription (ADR 0140),
    /// whatever its place among the ways its adapter lists.
    pub own_way: &'static str,
    /// The flag its own way's sign-in takes an address with, filled in so
    /// the Person signs in as the Account's login (ADR 0158, decision 2).
    pub email: Option<&'static str>,
    /// The way that signs in an account billed by the token (ADR 0078,
    /// decision 1), when its Harness has one; else its CLI takes the key
    /// itself, on stdin.
    pub api_way: Option<&'static str>,
    /// Whether this Harness supports Banda-managed gateway accounts.
    pub gateways: bool,
    /// Whether a gateway account asks Banda for its key with a helper its
    /// home's settings name, as Claude Code's `apiKeyHelper`; else its
    /// gateway's configuration says how ([`Kind::gateway`]).
    pub key_helper: bool,
    /// Whether its CLI's `login` signs in by itself in a terminal: on a
    /// page it names, or with a code shown on another computer.
    pub device_code: bool,
    /// The variable that names to its adapter the folder in a Project's
    /// `data` its sessions go in, one for every account of it, so any of
    /// them goes on with a Thread's session (ADR 0078, decision 3); else
    /// they stay in each account's home.
    pub sessions: Option<&'static str>,
    /// The variable of its configuration that sets what its shells get,
    /// which its shells do not inherit from its own environment.
    pub shells: Option<&'static str>,
    /// Whether an account's home of its own shadows its Harness's, to share
    /// its sessions ([`crate::shadow`]; ADR 0078, decision 3).
    pub shadows: bool,
    /// Who makes it, as a setup's step says: "from Anthropic".
    pub vendor: &'static str,
    /// What a Person signs in to it with, as a setup's step says: "your
    /// Claude account".
    pub account: &'static str,
    /// Its vendor's own installer, which puts its CLI in the Person's
    /// folders with no administrator's right (ADR 0140, decision 3).
    pub install: Install,
}

/// A vendor's installer, as one line of the system's shell: `sh` on Linux
/// and macOS, PowerShell on Windows.
pub(crate) struct Install {
    pub unix: &'static str,
    pub windows: &'static str,
}

impl Install {
    /// The line for this system.
    pub(crate) const fn here(&self) -> &'static str {
        if cfg!(windows) {
            self.windows
        } else {
            self.unix
        }
    }
}

/// The program that runs `line`, an installer's, in this system's shell:
/// the Person's own, outside the fence, as they asked for it.
pub(crate) fn installer(line: &str) -> banda_kernel::Program {
    let (shell, args): (&str, &[&str]) = if cfg!(windows) {
        (
            "powershell.exe",
            &["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command"],
        )
    } else {
        ("sh", &["-c"])
    };
    let args = args.iter().copied().chain([line]).map(str::to_owned);
    banda_kernel::Program::act(shell, args.collect())
}

impl Row {
    /// The home `env` names: its variable, else the engine's own, else its
    /// folder in `person`'s home.
    pub(crate) fn home(
        &self,
        env: &BTreeMap<String, String>,
        person: Option<&Path>,
    ) -> Option<PathBuf> {
        let named = |home: Option<String>| home.filter(|home| !home.is_empty()).map(PathBuf::from);
        self.home
            .and_then(|var| named(env.get(var).cloned()).or_else(|| named(std::env::var(var).ok())))
            .or_else(|| Some(person?.join(self.default_home)))
    }
}

pub(crate) const CLAUDE: Row = Row {
    id: "claude",
    program: "claude",
    home: Some("CLAUDE_CONFIG_DIR"),
    default_home: ".claude",
    cli: Some("CLAUDE_CODE_EXECUTABLE"),
    journals: Some(("projects", Journal::Claude)),
    own_way: "claude-ai-login",
    email: Some("--email"),
    api_way: Some("console-login"),
    gateways: true,
    key_helper: true,
    device_code: false,
    sessions: Some("BANDA_CLAUDE_SESSIONS"),
    shells: None,
    shadows: false,
    vendor: "Anthropic",
    account: "Claude",
    install: Install {
        unix: "curl -fsSL https://claude.ai/install.sh | bash",
        windows: "irm https://claude.ai/install.ps1 | iex",
    },
};

pub(crate) const CODEX: Row = Row {
    id: "codex",
    program: "codex",
    home: Some("CODEX_HOME"),
    default_home: ".codex",
    cli: Some("CODEX_PATH"),
    journals: Some(("sessions", Journal::Codex)),
    own_way: "chat-gpt",
    email: None,
    api_way: None,
    gateways: true,
    key_helper: false,
    device_code: true,
    sessions: None,
    shells: Some(CODEX_CONFIG),
    shadows: true,
    vendor: "OpenAI",
    account: "ChatGPT",
    install: Install {
        unix: "curl -fsSL https://chatgpt.com/codex/install.sh | sh",
        windows: "irm https://chatgpt.com/codex/install.ps1 | iex",
    },
};

pub(crate) const ANTIGRAVITY: Row = Row {
    id: "antigravity",
    program: "agy",
    home: None,
    default_home: ".gemini/antigravity-cli",
    cli: None,
    journals: None,
    own_way: "terminal-login",
    email: None,
    api_way: Some("gemini-api-key"),
    gateways: false,
    key_helper: false,
    device_code: false,
    sessions: None,
    shells: None,
    shadows: false,
    vendor: "Google",
    account: "Google",
    install: Install {
        unix: "curl -fsSL https://antigravity.google/cli/install.sh | sh",
        windows: "irm https://antigravity.google/cli/install.ps1 | iex",
    },
};

pub(crate) const GROK: Row = Row {
    id: "grok",
    program: "grok",
    home: None,
    default_home: ".grok",
    cli: None,
    journals: None,
    own_way: "grok.com",
    email: None,
    api_way: None,
    gateways: false,
    key_helper: false,
    device_code: false,
    sessions: None,
    shells: None,
    shadows: false,
    vendor: "xAI",
    account: "Grok",
    install: Install {
        unix: "curl -fsSL https://x.ai/cli/unified/install.sh | bash",
        windows: "irm https://x.ai/cli/unified/install.ps1 | iex",
    },
};

pub(crate) const OPENCODE: Row = Row {
    id: "opencode",
    program: "opencode",
    home: None,
    default_home: ".local/share/opencode",
    cli: None,
    journals: None,
    own_way: "opencode-login",
    email: None,
    api_way: None,
    gateways: false,
    key_helper: false,
    device_code: false,
    sessions: None,
    shells: None,
    shadows: false,
    vendor: "OpenCode",
    account: "OpenCode",
    install: Install {
        unix: "curl -fsSL https://opencode.ai/v2/install | bash",
        windows: "npm.cmd install -g @opencode/cli",
    },
};

pub(crate) const GOOSE: Row = Row {
    id: "goose",
    program: "goose",
    home: None,
    default_home: ".config/goose",
    cli: None,
    journals: None,
    own_way: "goose-provider",
    email: None,
    api_way: None,
    gateways: false,
    key_helper: false,
    device_code: false,
    sessions: None,
    shells: None,
    shadows: false,
    vendor: "Goose",
    account: "Goose",
    install: Install {
        // Both vendor scripts write an archive into the working directory.
        unix: r#"set -e
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
cd "$work"
curl -fsSL https://github.com/aaif-goose/goose/releases/download/stable/download_cli.sh -o install.sh
CONFIGURE=false bash install.sh"#,
        windows: r#"$ErrorActionPreference='Stop'
$work = Join-Path $env:TEMP ([guid]::NewGuid())
New-Item -ItemType Directory -Path $work | Out-Null
Push-Location $work
try {
    $env:CONFIGURE='false'
    irm https://raw.githubusercontent.com/aaif-goose/goose/v1.64.0/download_cli.ps1 | iex
} finally {
    Pop-Location
    Remove-Item -LiteralPath $work -Recurse -Force
}"#,
    },
};

impl Kind {
    /// Every Harness Banda knows.
    pub(crate) const ALL: [Kind; 6] = [
        Kind::Claude,
        Kind::Codex,
        Kind::Antigravity,
        Kind::Grok,
        Kind::OpenCode,
        Kind::Goose,
    ];

    /// Its row.
    pub(crate) const fn row(self) -> &'static Row {
        match self {
            Kind::Claude => &CLAUDE,
            Kind::Codex => &CODEX,
            Kind::Antigravity => &ANTIGRAVITY,
            Kind::Grok => &GROK,
            Kind::OpenCode => &OPENCODE,
            Kind::Goose => &GOOSE,
        }
    }

    /// The Harness whose ID is `id`.
    pub(crate) fn named(id: &str) -> Option<Kind> {
        Kind::ALL.into_iter().find(|kind| kind.row().id == id)
    }

    /// What `harness` runs: the Harness it is an account of (ADR 0078),
    /// else the CLI its adapter or native binary runs, by the variable or
    /// the program's name, else its ID. So a second account, an entry of
    /// its own with Claude Code's adapter, is Claude Code's.
    pub(crate) fn of(harness: &Harness) -> Option<Kind> {
        if let Some(kind) = harness.of.as_deref().and_then(Kind::named) {
            return Some(kind);
        }
        let Some(cli) = &harness.cli else {
            return Kind::named(&harness.id);
        };
        let told = (!cli.variable.is_empty())
            .then(|| {
                Kind::ALL
                    .into_iter()
                    .find(|kind| kind.row().cli == Some(cli.variable.as_str()))
            })
            .flatten();
        let program = std::path::Path::new(&cli.program)
            .file_stem()
            .and_then(|s| s.to_str());
        told.or_else(|| {
            let program = program?;
            Kind::ALL
                .into_iter()
                .find(|kind| kind.row().program == program || kind.row().id == program)
        })
        .or_else(|| Kind::named(&harness.id))
    }

    /// The ID Banda knows it by, as its built-in entry's.
    pub(crate) fn id(self) -> &'static str {
        self.row().id
    }

    /// Sends `harness`'s requests to the gateway at `url` (ADR 0078,
    /// decision 1): Claude Code there, asking for its key with the
    /// `apiKeyHelper` its folder's settings name; Codex through a provider
    /// of its own there, over its entry's `CODEX_CONFIG`, chosen for its
    /// sessions, whose token it asks `banda secret get <id>` for. Neither
    /// gets the key.
    pub(crate) fn gateway(self, harness: &mut Harness, url: &str) -> Result<(), String> {
        match self {
            Kind::Claude => {
                (harness.env).insert("ANTHROPIC_BASE_URL".to_owned(), url.to_owned());
            }
            Kind::Codex => {
                let mut config = match harness
                    .env
                    .get(CODEX_CONFIG)
                    .map(|c| serde_json::from_str(c))
                {
                    None => Map::new(),
                    Some(Ok(Value::Object(config))) => config,
                    Some(_) => {
                        return Err("a gateway's `CODEX_CONFIG` is a JSON object".to_owned());
                    }
                };
                let key = |k: &str| format!("model_providers.{CODEX_PROVIDER}.{k}");
                config.insert("model_provider".to_owned(), CODEX_PROVIDER.into());
                config.insert(key("name"), harness.name.as_str().into());
                config.insert(key("base_url"), url.into());
                config.insert(key("wire_api"), "responses".into());
                config.insert(key("auth.command"), "banda".into());
                config.insert(
                    key("auth.args"),
                    serde_json::json!(["secret", "get", harness.id]),
                );
                config.insert(key("auth.timeout_ms"), SECRET_WAIT_MS.into());
                (harness.env).insert(CODEX_CONFIG.to_owned(), Value::Object(config).to_string());
                // What Codex's adapter starts its sessions with.
                (harness.env).insert("MODEL_PROVIDER".to_owned(), CODEX_PROVIDER.to_owned());
            }
            Kind::Antigravity | Kind::Grok | Kind::OpenCode | Kind::Goose => {
                return Err("a gateway is an account of Claude Code or Codex".to_owned());
            }
        }
        Ok(())
    }
}

impl Row {
    /// Whether its way `id` works from another computer (ADR 0186,
    /// decision 1): each runs in a terminal, whose link opens anywhere and
    /// whose code is typed back, but a CLI whose page calls back to the
    /// machine it runs on, as Codex's, works there by its device code alone.
    pub fn takes_far(&self, id: &str) -> bool {
        !self.device_code || id == crate::accounts::DEVICE_CODE
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn another_computer_signs_in_by_a_terminal_s_link_or_codex_s_device_code() {
        let far = |kind: Kind, way| kind.row().takes_far(way);
        assert!(far(Kind::Claude, "claude-ai-login"));
        assert!(far(Kind::Antigravity, "terminal-login"));
        // Codex's page calls back to the machine it runs on.
        assert!(!far(Kind::Codex, "chatgpt"));
        assert!(far(Kind::Codex, crate::accounts::DEVICE_CODE));
    }

    #[test]
    fn a_harness_is_named_by_its_id() {
        assert_eq!(Kind::named("claude"), Some(Kind::Claude));
        assert_eq!(Kind::named("antigravity"), Some(Kind::Antigravity));
        assert_eq!(Kind::named("CODEX_PATH"), None, "a variable is no ID");
        assert_eq!(Kind::named("pi"), None);
        for kind in Kind::ALL {
            assert_eq!(Kind::named(kind.id()), Some(kind));
        }
    }
}
