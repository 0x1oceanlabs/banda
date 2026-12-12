use banda_kernel::Refusal;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;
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
    /// Adopt an existing folder. Omitted: create an empty private folder.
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

/// The one settings writer, injected by the engine to avoid making the
/// Harness module depend on every module whose settings it describes.
pub trait AccountStore: Send + Sync {
    fn selection(&self) -> Result<(Option<String>, Option<String>), Refusal> {
        Err(Refusal::conflict("Account removal is not configured."))
    }
    fn retire(&self, _retirement: &PreparedRetirement) -> Result<(), Refusal> {
        Err(Refusal::conflict("Account removal is not configured."))
    }
    fn save(&self, account: &ConnectedAccount) -> Result<(), Refusal>;
    /// Writes what `change` names of its entry, and with it when it was
    /// named, where the change names it anew (ADR 0174, decision 5).
    fn update(&self, _change: &UpdateAccount, _named_at: Option<i64>) -> Result<(), Refusal> {
        Err(Refusal::conflict("Changing an Account is not configured."))
    }
    /// Writes the login `harness` was signed in as (ADR 0158, decision 1).
    fn keep_login(&self, _harness: &str, _login: &crate::accounts::Login) -> Result<(), Refusal> {
        Err(Refusal::conflict("Changing an Account is not configured."))
    }
    /// Writes `folder` as the one `harness` keeps its sign-in in, under
    /// its Harness's `variable` (ADR 0158, decision 2).
    fn set_home(&self, _harness: &str, _variable: &str, _folder: &Path) -> Result<(), Refusal> {
        Err(Refusal::conflict("Changing an Account is not configured."))
    }
    /// Writes the account of `role`, or takes it out.
    fn set_start(&self, _role: StartRole, _harness: Option<&str>) -> Result<(), Refusal> {
        Err(Refusal::conflict("Changing an Account is not configured."))
    }
    /// The accounts `agents.toml`'s `[start]` names, the default's and the
    /// fallback's, as they are written: none when it names none, or does
    /// not read.
    fn start(&self) -> (Option<String>, Option<String>) {
        self.selection().unwrap_or_default()
    }
    /// Each Harness's menu of models as `agents.toml`'s `[models]` names
    /// it, by the Harness's ID: none when it names none, or does not read
    /// (ADR 0114, decision 7).
    fn models(&self) -> BTreeMap<String, Vec<String>> {
        BTreeMap::new()
    }
    /// Writes the menu of models of `harness`; with none, takes it out, so
    /// the menu is the Harness's first three again.
    fn set_models(&self, _harness: &str, _models: &[String]) -> Result<(), Refusal> {
        Err(Refusal::conflict(
            "Changing the menu of models is not configured.",
        ))
    }
}

/// A validated connection prepared by Accounts for the settings writer.
/// No caller-supplied program or arbitrary environment crosses this boundary.
pub struct ConnectedAccount {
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
}
impl ConnectedAccount {
    pub fn id(&self) -> &str {
        &self.id
    }
    pub fn name(&self) -> &str {
        &self.name
    }
    pub fn colour(&self) -> u8 {
        self.colour
    }
    pub fn icon(&self) -> Option<crate::model::Icon> {
        self.icon
    }
    pub fn harness(&self) -> &str {
        &self.harness
    }
    pub fn profile(&self) -> (&'static str, &std::path::Path) {
        (self.variable, &self.folder)
    }
    pub fn kind(&self) -> crate::model::AccountKind {
        self.kind
    }
    pub fn url(&self) -> Option<&str> {
        self.url.as_deref()
    }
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
}

/// A sign-in choice without its program or environment.
#[derive(Serialize, TS)]
#[ts(export, export_to = "harnesses/")]
pub struct AccountWay {
    pub id: String,
    pub name: String,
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
    /// The last 64 KiB of terminal output. No credential files are read.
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

/// A retirement validated by Accounts, ready for the settings writer.
pub struct PreparedRetirement {
    pub(super) id: String,
    pub(super) to: String,
    pub(super) by: banda_kernel::Participant,
    pub(super) clear_fallback: bool,
}
impl PreparedRetirement {
    pub fn entry(&self) -> (&str, &str, banda_kernel::Participant, bool) {
        (&self.id, &self.to, self.by, self.clear_fallback)
    }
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
    /// omitted, the first of its name's, `openrouter`, `openrouter-2`…,
    /// that no entry has, a removed one's too. Only ASCII letters and
    /// digits are kept of the name, and one with none gives `gateway`.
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
