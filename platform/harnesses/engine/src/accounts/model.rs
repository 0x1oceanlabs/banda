use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "harnesses/")]
pub struct AccountProfile {
    pub harness: String,
    /// An existing folder; the Harness must still check its sign-in.
    pub folder: String,
    /// The Account already using this folder, if any.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub account: Option<String>,
}

#[derive(Clone, Deserialize, TS, JsonSchema)]
#[serde(deny_unknown_fields)]
#[ts(export_to = "harnesses/")]
pub struct ConnectAccount {
    /// The registered Harness: claude or codex.
    pub harness: String,
    /// Stable Account ID: lowercase letters, digits and hyphens.
    pub id: String,
    /// Its display name. When omitted, the next of its Harness's numbered
    /// names, `C4` after C1 to C3, else `Claude Code 2`.
    #[ts(optional)]
    pub name: Option<String>,
    /// Its colour: 0 its Harness's own, 1 to 4 the accounts'. When
    /// omitted, the one its Harness's accounts use least.
    #[ts(optional)]
    pub colour: Option<u8>,
    /// Its emblem. When omitted, the one of its Harness and how it pays.
    #[ts(optional)]
    pub icon: Option<crate::model::Icon>,
    /// How it pays: `subscription`, or `api` for the Harness's own API
    /// sign-in. A gateway, which needs a key, is added by the Person only
    /// (`add_gateway`).
    #[ts(optional)]
    pub kind: Option<crate::model::AccountKind>,
    /// Adopt an existing folder; one Banda made gives its own name as the
    /// ID. Omitted: create an empty private folder.
    #[ts(optional)]
    pub folder: Option<String>,
    /// The login it is for, held on another machine or in Omarchy: its
    /// sign-in starts with its address, and says another login it lands
    /// on (ADR 0158, decision 1).
    /// The window's: no Agent's tool lists it.
    #[ts(optional)]
    #[serde(default)]
    #[schemars(skip)]
    pub login: Option<super::Login>,
    /// The member it is kept for, as the engine finds who connects it
    /// (ADR 0179, decision 18): no caller names it.
    #[ts(skip)]
    #[serde(skip)]
    #[schemars(skip)]
    pub person: Option<banda_kernel::PersonId>,
}

#[derive(Deserialize, TS, JsonSchema)]
#[serde(deny_unknown_fields)]
#[ts(export_to = "harnesses/")]
pub struct RemoveAccount {
    pub harness: String,
    /// If supplied, refuse when the default changed since confirmation.
    #[ts(optional)]
    pub to: Option<String>,
}

/// Kept with the old entry so a resumed session still knows its source.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Retirement {
    pub to: String,
    pub by: banda_kernel::Participant,
}

/// A settings file an Account's keys are kept in; the settings writer
/// knows each by its name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccountFile {
    /// `harnesses.toml`: each Account's entry.
    Harnesses,
    /// `agents.toml`: its `[start]` and `[models]`.
    Agents,
}

/// The one settings writer's door, injected by the engine (ADR 0016): a
/// key of a settings file, read and written as the writer keeps the file,
/// its comments and order with it. It knows nothing of Accounts: which
/// keys an entry has, and what each holds, is said in `keys.rs` alone
/// (ADR 0186, decision 3). A key is dotted, an entry of `[[harness]]` by
/// its id, and a value is TOML.
pub trait AccountStore: Send + Sync {
    /// The file's text, empty when it is not there; none when it does not
    /// read, as its own check says.
    fn read(&self, _file: AccountFile) -> Option<String> {
        None
    }
    /// Writes `value` at `key`; the problems the writer found, in words.
    fn set(&self, _file: AccountFile, _key: &str, _value: &str) -> Result<(), String> {
        Err("Changing an Account is not configured.".into())
    }
    /// Takes `key` out, so it is as the file says when it says nothing.
    fn reset(&self, _file: AccountFile, _key: &str) -> Result<(), String> {
        Err("Changing an Account is not configured.".into())
    }
}

/// A validated connection prepared by Accounts, for its entry's keys.
/// No caller-supplied program or arbitrary environment is written.
pub(super) struct ConnectedAccount {
    pub(super) id: String,
    pub(super) name: String,
    /// Its colour: the one asked for, else the one its Harness's
    /// accounts use least.
    pub(super) colour: u8,
    /// Its emblem, when one was chosen.
    pub(super) icon: Option<crate::model::Icon>,
    pub(super) harness: String,
    pub(super) variable: &'static str,
    pub(super) folder: std::path::PathBuf,
    /// How it pays.
    pub(super) kind: crate::model::AccountKind,
    /// A gateway's address; never its key.
    pub(super) url: Option<String>,
    /// The member it is kept for; none for the machine's.
    pub(super) person: Option<banda_kernel::PersonId>,
}
/// A provider's report without the sign-in program's environment.
#[derive(Serialize, TS)]
#[ts(export, export_to = "harnesses/")]
pub struct AccountStatus {
    pub harness: String,
    pub ways: Vec<AccountWay>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub signed_in_as: Option<crate::model::SignedInAs>,
    /// The sign-in that runs for it now, by any way: the Person's window
    /// that comes back to it, as after a reload, watches it on by
    /// `login_watch` (ADR 0186). Only the Person's: an Agent reads a
    /// sign-in's output, a code or a link, only by the login it started.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub login: Option<RunningLogin>,
}

/// Which sign-in runs, and by which way; what it says is `login_watch`'s.
#[derive(Serialize, TS)]
#[ts(export, export_to = "harnesses/")]
pub struct RunningLogin {
    pub login: String,
    pub way: String,
}

/// A sign-in choice without its program or environment.
#[derive(Serialize, TS)]
#[ts(export, export_to = "harnesses/")]
pub struct AccountWay {
    pub id: String,
    pub name: String,
    /// Whether it works from another computer: its link opens and its
    /// code is typed there, so another machine's window offers it (ADR
    /// 0186, decision 1).
    pub anywhere: bool,
}

#[derive(Deserialize, TS, JsonSchema)]
#[serde(deny_unknown_fields)]
#[ts(export_to = "harnesses/")]
pub struct LoginAccount {
    pub harness: String,
    /// From account_status.ways; the sole way when omitted.
    #[ts(optional)]
    pub way: Option<String>,
}

#[derive(Deserialize, TS, JsonSchema)]
#[serde(deny_unknown_fields)]
#[ts(export_to = "harnesses/")]
pub struct LoginId {
    pub login: String,
}

#[derive(Deserialize, TS, JsonSchema)]
#[serde(deny_unknown_fields)]
#[ts(export_to = "harnesses/")]
pub struct LoginInput {
    pub login: String,
    /// Terminal input, including a newline when submitting a code.
    pub text: String,
}

#[derive(Clone, Serialize, TS)]
#[ts(export, export_to = "harnesses/")]
pub struct LoginStatus {
    pub login: String,
    pub harness: String,
    /// The way it signs in by; none for an install, which runs here too.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub way: Option<String>,
    /// The CLI displays a code to enter on the provider's page.
    /// No reply to the terminal is needed.
    #[ts(optional, as = "Option<bool>")]
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub device_login: bool,
    /// The last 64 KiB of terminal output. A device sign-in discards
    /// its prompt on completion. No credential files are read.
    pub output: String,
    /// How many bytes of output there were in all, the cut ones too: a
    /// watcher that saw `seen` of them prints the last `written - seen`.
    #[ts(type = "number")]
    pub written: u64,
    pub done: bool,
    /// Set only when done, once the engine read the Account again. Ask
    /// account_status to confirm who signed in; a successful exit alone
    /// is not proof.
    #[ts(optional)]
    pub succeeded: Option<bool>,
}

/// A gateway account the Person adds (ADR 0078, decision 1): a Harness
/// that sends its requests to `url`, with a key Banda keeps in the
/// machine's secrets and the Harness asks for with `banda secret get`.
#[derive(Deserialize, TS, JsonSchema)]
#[serde(deny_unknown_fields)]
#[ts(export, export_to = "harnesses/")]
pub struct AddGateway {
    /// The registered Harness: claude or codex.
    pub harness: String,
    /// Stable Account ID: lowercase letters, digits and hyphens. When
    /// omitted, the first free of its name's, `openrouter`,
    /// `openrouter-2`… Only ASCII letters and digits are kept of the
    /// name, and one with none gives `gateway`.
    #[ts(optional)]
    #[serde(default)]
    pub id: Option<String>,
    #[ts(optional)]
    pub name: Option<String>,
    #[ts(optional)]
    pub colour: Option<u8>,
    #[ts(optional)]
    pub icon: Option<crate::model::Icon>,
    /// Its address: Anthropic's API for Claude Code, such as
    /// `https://openrouter.ai/api`; OpenAI's Responses API for Codex, such
    /// as `https://openrouter.ai/api/v1`.
    pub url: String,
    /// The key, or a reference to it: `op://…` or `pass:<name>`.
    pub key: String,
}

/// What changes of an entry of the list (ADR 0108, decision 1): its
/// name, its emblem, or whether it is offered. What it leaves out stays,
/// and what a Harness runs is not among them (ADR 0104, decision 4).
#[derive(Deserialize, TS, JsonSchema)]
#[serde(deny_unknown_fields)]
#[ts(export, export_to = "harnesses/")]
pub struct UpdateAccount {
    pub harness: String,
    #[ts(optional)]
    pub name: Option<String>,
    #[ts(optional)]
    pub icon: Option<crate::model::Icon>,
    /// 0 its Harness's own, 1 to 4 the accounts'.
    #[ts(optional)]
    pub colour: Option<u8>,
    #[ts(optional)]
    pub enabled: Option<bool>,
}

/// Which account a new Task starts on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "lowercase")]
#[ts(export, export_to = "harnesses/")]
pub enum StartRole {
    /// Where a new Task starts.
    Account,
    /// Where it starts while the default is out of its limits.
    Fallback,
}

/// Chooses the account of `role`; with none, takes the choice back.
#[derive(Deserialize, TS, JsonSchema)]
#[serde(deny_unknown_fields)]
#[ts(export, export_to = "harnesses/")]
pub struct SetStart {
    pub role: StartRole,
    #[ts(optional)]
    pub harness: Option<String>,
}

/// Sets the models in a Harness's menu (ADR 0114, decision 7), by their
/// values in its offer, in the order the menu shows them; with none, the
/// menu is the Harness's first three models again.
#[derive(Deserialize, TS, JsonSchema)]
#[serde(deny_unknown_fields)]
#[ts(export, export_to = "harnesses/")]
pub struct SetModels {
    /// The Harness's ID, as its accounts' `harness` says it: `claude`.
    pub harness: String,
    pub models: Vec<String>,
}

/// A key for an account: a gateway's new one, which Banda keeps, or an
/// API key for an account of Codex, which `codex login --with-api-key`
/// takes and keeps while Banda forgets it. The window never reads one back.
#[derive(Deserialize, TS, JsonSchema)]
#[serde(deny_unknown_fields)]
#[ts(export, export_to = "harnesses/")]
pub struct AccountKey {
    pub harness: String,
    pub key: String,
}

/// A gateway account added, and where its key went.
#[derive(Serialize, TS)]
#[ts(export, export_to = "harnesses/")]
pub struct GatewayAdded {
    pub account: crate::model::HarnessView,
    pub kept: super::secrets::Kept,
}
