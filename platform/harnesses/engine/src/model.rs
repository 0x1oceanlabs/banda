//! What the window reads of a Harness, written once in Rust for
//! TypeScript too (ADR 0014).

use crate::kinds::Kind;
use banda_kernel::Program;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// A Harness this machine can run, as `harnesses.toml` has it: a
/// Harness, or an account of one (ADR 0078, decision 1).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "harnesses/")]
pub struct HarnessView {
    pub id: String,
    pub name: String,
    /// What a sentence calls it: `Claude` for Claude Code; its name when
    /// it has no shorter one.
    pub short: String,
    /// Whether it is on.
    pub enabled: bool,
    /// How it starts: its program, then its arguments.
    pub command: Vec<String>,
    /// The names of the variables it starts with. Their values may be
    /// secrets, so they stay in the file.
    pub env: Vec<String>,
    /// The Harness it is an account of, by its ID: its own ID when it is
    /// a Harness, `claude` for a second Claude Code account.
    pub harness: String,
    /// How the account pays.
    pub kind: AccountKind,
    /// The letters of its mark: the first of its name, or two where
    /// another account of its Harness starts with the same. Its emblem
    /// shows them when it has no icon (ADR 0093, decision 2).
    pub mark: String,
    /// The icon of its emblem: what its entry names, else its kind's.
    /// None for a Harness Banda has no icons for, whose emblem is its
    /// letters (ADR 0093, decision 2).
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<Icon>,
    /// Its colour: 0 its Harness's own, then 1 violet, 2 rose, 3 green,
    /// 4 graphite (ADR 0093, decision 3).
    pub colour: u8,
    /// Where its sessions live: a Thread moves to another entry with the
    /// same and goes on with its session, as every Claude Code account's
    /// is `claude` (ADR 0078, decision 3). Else its own ID.
    pub sessions: String,
    /// Whether the engine runs its sign-in, by `login_account`: Claude's
    /// or Codex's, not a gateway (ADR 0186, decision 1). An older engine
    /// says nothing, and its window signs in by its ways.
    #[serde(default)]
    pub signs_in: bool,
    /// The Person it is kept for, a member's own sign-in whose Tasks alone
    /// run on it (ADR 0179, decision 18). None for the machine's, as an
    /// older engine says of every entry.
    #[ts(optional, type = "string")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub person: Option<banda_kernel::PersonId>,
}

/// How an account pays.
// ADR 0078, decision 1.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "harnesses/")]
pub enum AccountKind {
    /// A plan, signed in through the Harness's own sign-in.
    #[default]
    Subscription,
    /// Billed by the token, signed in through the Harness's own API
    /// sign-in, such as Anthropic Console or `codex login --with-api-key`.
    Api,
    /// A gateway's base URL and key, such as OpenRouter's.
    Gateway,
}

impl AccountKind {
    /// Its name in a Harness list.
    pub fn as_str(self) -> &'static str {
        match self {
            AccountKind::Subscription => "subscription",
            AccountKind::Api => "api",
            AccountKind::Gateway => "gateway",
        }
    }
}

/// Why an account takes no turn, where its Harness said that it is none of
/// its limits: no reset ends it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "harnesses/")]
pub enum AccountStop {
    /// Its provider put it on hold.
    OnHold,
    /// Its billing has an issue, which the Harness does not name.
    Billing,
}

/// The icon of an account's emblem: two of its Harness's own for Claude
/// Code and Codex, and the neutral ones any account may take.
// ADR 0093, decision 2.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "kebab-case")]
#[ts(export, export_to = "harnesses/")]
pub enum Icon {
    /// Claude Code's character, from the block characters its CLI prints.
    ClaudeCode,
    /// Claude's spark.
    Claude,
    /// Codex's mark: a filled shape with `>_` cut out.
    Codex,
    /// OpenAI's knot.
    Chatgpt,
    /// Antigravity's mark: a bold arch.
    Antigravity,
    /// Gemini's four-point star.
    Gemini,
    /// A briefcase: the work account.
    Work,
    /// A house: one's own.
    Personal,
    /// People: a team's plan.
    Team,
    /// A building: a client's or an employer's.
    Client,
    /// A life buoy: kept for when the others are out.
    Spare,
    /// A flask: trying models and settings.
    Experiments,
    /// A key: an API key, billed by use.
    Key,
    /// Two paths joining: a gateway, such as OpenRouter or LiteLLM.
    Gateway,
    /// A cloud: Bedrock, Vertex.
    Cloud,
    /// A chip: a local model, such as Ollama or LM Studio.
    Local,
    /// A box: an environment sign-in.
    // ADR 0084.
    Box,
}

impl Icon {
    /// Its word in `harnesses.toml`.
    pub fn word(self) -> String {
        match serde_json::to_value(self) {
            Ok(serde_json::Value::String(word)) => word,
            _ => unreachable!("an Icon is a unit variant, a string"),
        }
    }

    /// The Harness whose own icon it is, by its ID; None for a neutral one.
    pub fn harness(self) -> Option<&'static str> {
        match self {
            Self::ClaudeCode | Self::Claude => Some("claude"),
            Self::Codex | Self::Chatgpt => Some("codex"),
            Self::Antigravity | Self::Gemini => Some("antigravity"),
            _ => None,
        }
    }

    /// The icon an account of `harness` takes by default for its `kind`:
    /// its Harness's program's for a subscription, a key for an API key, a
    /// gateway's for a gateway. None when Banda has no icons for the
    /// Harness of a subscription: its emblem is its letters.
    pub fn of(harness: &str, kind: AccountKind) -> Option<Self> {
        match (kind, harness) {
            (AccountKind::Subscription, "claude") => Some(Self::ClaudeCode),
            (AccountKind::Subscription, "codex") => Some(Self::Codex),
            (AccountKind::Subscription, "antigravity") => Some(Self::Antigravity),
            (AccountKind::Subscription, _) => None,
            (AccountKind::Api, _) => Some(Self::Key),
            (AccountKind::Gateway, _) => Some(Self::Gateway),
        }
    }
}

impl HarnessView {
    /// `harness` as the window reads it, with the mark and colour the list
    /// gave it among the others.
    pub(crate) fn of(harness: &crate::Harness, mark: String, colour: u8) -> Self {
        let icon = (harness.icon).or_else(|| Icon::of(harness.harness(), harness.kind));
        let start = harness.start();
        Self {
            id: harness.id.clone(),
            name: harness.name.clone(),
            short: (harness.short.clone()).unwrap_or_else(|| harness.name.clone()),
            enabled: harness.enabled,
            command: [start.program].into_iter().chain(start.args).collect(),
            env: start.env.into_keys().collect(),
            harness: harness.harness().to_owned(),
            kind: harness.kind,
            mark,
            icon,
            colour,
            sessions: harness.sessions().to_owned(),
            signs_in: harness.engine_signs_in(),
            person: harness.person,
        }
    }
}

/// The Person's own CLI that a Harness runs, where it was found and the
/// version it says.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "harnesses/")]
pub struct CliView {
    pub path: String,
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    /// In plain words, that the version is older than the Harness
    /// supports.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outdated: Option<String>,
}

/// Who is signed in to a Harness: a Harness entry on this computer as its
/// process says when it starts, and how a Person signs in to it.
#[derive(Clone, Debug, Serialize, Deserialize, TS)]
#[ts(export, export_to = "harnesses/")]
pub struct Account {
    pub ways: Vec<SignInWay>,
    /// What runs, as it names itself.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub adapter: Option<Adapter>,
    /// The Person's own CLI it runs, when it runs one.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cli: Option<CliView>,
    /// Who it says is signed in; `None` when it does not say.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signed_in_as: Option<SignedInAs>,
    /// Signing out from Banda ends its sign-in: it declares ACP's logout,
    /// and an account is signed in. A key in its environment outlives a
    /// logout.
    pub signs_out: bool,
}

/// A Harness's program, as it names itself when it starts: for Claude
/// Code and Codex, their ACP adapter.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "harnesses/")]
pub struct Adapter {
    pub name: String,
    pub version: String,
}

/// Who a Harness says is signed in, in its own words: a plan such as
/// "Claude Max" with its email, an API key, a gateway, or no one. An
/// email known to be a different account's is not given, nor its
/// organization: a Harness may still keep those of a sign-in before.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "harnesses/")]
pub struct SignedInAs {
    /// Whether anyone is: `false` when the Harness says no one is.
    pub signed_in: bool,
    pub label: String,
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub email: Option<String>,
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub organization: Option<String>,
    /// The Harness said the email of a different account, known by its ID,
    /// so it is not given.
    #[ts(optional, as = "Option<bool>")]
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub email_of_another: bool,
}

/// A way to sign in to a Harness, as the Harness offers it. Banda runs
/// it and holds none of the account's credentials: the Harness keeps them.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "harnesses/")]
pub struct SignInWay {
    pub id: String,
    pub name: String,
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// The program a Person signs in with, in a terminal: it ends with
    /// code 0 when that worked. Without one the Harness signs in by itself,
    /// as Codex does in the browser.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub terminal: Option<Program>,
    /// Whether it is for a Person at another machine's window alone (ADR
    /// 0120, decision 3): on its own machine a way the Harness does by
    /// itself signs in the same account, in the browser there. An engine
    /// before ADR 0186's decision 1 sends them; this one signs in another
    /// machine's window by `login_account` instead, and sends none.
    #[serde(default)]
    pub elsewhere: bool,
}

/// How much of a Harness account's usage limits is spent, as Banda last
/// read it (ADR 0043, decision 1). It is a Harness entry's: a second
/// account is a second entry.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "harnesses/")]
pub struct Limits {
    pub harness: String,
    /// The entry's name, which names the account: `Claude Code`, `Work`.
    pub name: String,
    /// Which Harness the account is of, by the ID Banda knows it by:
    /// `claude`, `codex`. Two accounts of one Harness have the same, as
    /// the bar's widget counts the room of each Harness (ADR 0055,
    /// decision 2).
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    /// What its Harness's accounts are grouped under, `Claude Code`: the
    /// program's name, as the list of Accounts takes it first (ADR 0167,
    /// decision 3), never one account's name. None for a Harness Banda
    /// does not know.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// The account's plan, as the Harness names it: `Max 20x`, `Plus`.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plan: Option<String>,
    /// The address the account is signed in with, when the Harness says
    /// it (ADR 0055, decision 1).
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub email: Option<String>,
    /// The subscription the limits are of, when its sign-in names it: what
    /// two readings are joined by, and nothing else (ADR 0221).
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subscription: Option<SubscriptionId>,
    /// The other entries signed in to the same subscription: they share
    /// its limits, so only the first is listed.
    #[ts(as = "Option<Vec<String>>", optional)]
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub also: Vec<String>,
    /// Each limit's window, the account's own first. None when the
    /// account has no limits, as one signed in with an API key.
    pub windows: Vec<LimitWindow>,
    /// While some of its models are out and others have room, what is known
    /// of each its entry offers (#5570). One not known, as one that runs
    /// now this and now that model, is not there.
    #[ts(as = "Option<Vec<ModelRoom>>", optional)]
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub models: Vec<ModelRoom>,
    /// When they were read, in milliseconds since 1970: none before the
    /// first read.
    #[ts(optional, type = "number")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub read_at: Option<i64>,
    /// Why there are no windows, in plain words: no one is signed in, or
    /// an API key is, which has no limits.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    /// Signed in with what has no limits, as an API key: it always has
    /// room (ADR 0223, decision 2).
    #[ts(optional, as = "Option<bool>")]
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub unlimited: bool,
    /// Its Harness does not say that it may be used, though it says that of
    /// others: what its windows show is then no room.
    #[ts(as = "Option<bool>", optional)]
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub shut: bool,
    /// Why the last read failed, when it did: the windows are the read
    /// before it.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub failed: Option<LimitsFailed>,
}

/// A read of the limits that failed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "harnesses/")]
pub struct LimitsFailed {
    /// When, in milliseconds since 1970.
    #[ts(type = "number")]
    pub at: i64,
    pub why: String,
}

banda_kernel::id!(
    /// A subscription, for its limits alone: the same ID from every entry
    /// and machine whose sign-in names it. It proves no right, no sign-in
    /// and no copy of one (ADR 0221, decision 6).
    SubscriptionId,
    export_to = "harnesses/"
);

impl SubscriptionId {
    /// The subscription a sign-in to the Harness `kind` names by `parts`,
    /// all that Harness has to tell one from another.
    pub(crate) fn of(kind: Kind, parts: [&str; 2]) -> SubscriptionId {
        /// The namespace of these IDs: it never changes.
        const SUBSCRIPTIONS: uuid::Uuid = uuid::uuid!("7f0f3c5e-52a1-4c0e-9a4b-3f8b1d6a2c97");
        let [one, other] = parts;
        let text = format!("{}\n{one}\n{other}", kind.id());
        SubscriptionId(uuid::Uuid::new_v5(&SUBSCRIPTIONS, text.as_bytes()))
    }
}

banda_kernel::id!(
    /// One window of one account's limit, from when it starts to when it
    /// starts anew: the same ID from every entry and machine the account
    /// is signed in on, so a Person is told of it once (#3449).
    LimitId,
    export_to = "harnesses/"
);

impl LimitId {
    /// The window `window` of `account`, which starts again at `resets_at`:
    /// to the nearest ten minutes, as two reads say it some moments apart.
    pub(crate) fn of(account: &str, window: &str, resets_at: Option<i64>) -> LimitId {
        /// The namespace of these IDs: it never changes.
        const LIMITS: uuid::Uuid = uuid::uuid!("24db9043-e06f-4945-9505-9c5d200b6be0");
        const APART: i64 = 10 * 60 * 1000;
        let resets = resets_at.map(|at| (at + APART / 2).div_euclid(APART));
        let text = format!("{account}\n{window}\n{resets:?}");
        LimitId(uuid::Uuid::new_v5(&LIMITS, text.as_bytes()))
    }
}

/// One window of a limit: what is spent of it, and when it starts again.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "harnesses/")]
pub struct LimitWindow {
    /// What names it among the account's windows: `five_hour`.
    pub id: String,
    pub kind: WindowKind,
    /// What the Person reads: `Session`, `Weekly`, and with ` · ` the
    /// models it is for, where it is not for all: `Weekly · Fable`.
    pub label: String,
    /// The share spent, from 0 to 100. A window whose reset passed has
    /// 0, till the next read.
    pub used: f64,
    /// When it starts again, in milliseconds since 1970.
    #[ts(optional, type = "number")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resets_at: Option<i64>,
    /// How long it lasts, in milliseconds.
    #[ts(optional, type = "number")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lasts: Option<i64>,
}

impl LimitWindow {
    /// The models it is for, as its label names them, where it is not for
    /// all of the account's.
    pub(crate) fn models(&self) -> Option<&str> {
        self.label.split_once(" · ").map(|(_, models)| models)
    }
}

/// Whether an account's limits leave room for one of its models.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[ts(export, export_to = "harnesses/")]
pub struct ModelRoom {
    /// Its value, as the entry offers it.
    pub model: String,
    /// Which model that is on this account, as `Opus 5.5` of a default.
    pub name: String,
    /// It has none: a turn on it would be refused.
    pub out: bool,
    /// The spent windows that count for it, by their IDs; none where only a
    /// turn it was refused says that it is out.
    #[ts(as = "Option<Vec<String>>", optional)]
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub spent: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "harnesses/")]
pub enum WindowKind {
    Session,
    Weekly,
    Monthly,
    Other,
}

/// How the bar's widget shows the room left: `[limits] look` (ADR 0055,
/// decision 2; ADR 0223).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "harnesses/")]
pub enum LimitsLook {
    /// A ring that fills with the share.
    #[default]
    #[schemars(title = "Ring")]
    Ring,
    /// A gauge, which says no share.
    #[schemars(title = "Gauge")]
    Icon,
    /// A thin bar and the share.
    #[schemars(title = "Meter and share")]
    Meter,
    /// The share alone.
    #[schemars(title = "Share")]
    Number,
    /// Each Harness's share: `Claude 74% · Codex 12%`.
    #[schemars(title = "Share of each Agent")]
    Providers,
}

impl LimitsLook {
    /// The look named `name`, as the file writes it.
    pub(crate) fn named(name: &str) -> Option<Self> {
        match name {
            "ring" => Some(Self::Ring),
            "icon" => Some(Self::Icon),
            "meter" => Some(Self::Meter),
            "number" => Some(Self::Number),
            "providers" => Some(Self::Providers),
            _ => None,
        }
    }
}
