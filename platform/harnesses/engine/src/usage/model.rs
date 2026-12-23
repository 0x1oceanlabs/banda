use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Token categories do not overlap: cache reads are not included in input.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "harnesses/")]
pub struct UsageTokens {
    #[ts(type = "number")]
    pub input: u64,
    #[ts(type = "number")]
    pub cache_read: u64,
    #[ts(type = "number")]
    pub cache_write: u64,
    #[ts(type = "number")]
    pub output: u64,
}

/// Costs are USD API estimates using the shipped price snapshot. A
/// journal's explicit cost takes precedence. Unpriced requests are counted
/// separately; zero known cost never means that unknown usage was free.
#[derive(Clone, Debug, Default, Serialize, TS)]
#[ts(export, export_to = "harnesses/")]
pub struct UsageTotal {
    pub tokens: UsageTokens,
    #[ts(type = "number")]
    pub sessions: u64,
    #[ts(type = "number")]
    pub prompts: u64,
    #[ts(type = "number")]
    pub requests: u64,
    pub cost_usd: f64,
    #[ts(type = "number")]
    pub unpriced: u64,
}

/// Sums the counters. `sessions` is no sum: who adds rows counts them.
impl std::ops::AddAssign<&UsageTotal> for UsageTotal {
    fn add_assign(&mut self, more: &UsageTotal) {
        let (sum, t) = (&mut self.tokens, &more.tokens);
        sum.input = sum.input.saturating_add(t.input);
        sum.cache_read = sum.cache_read.saturating_add(t.cache_read);
        sum.cache_write = sum.cache_write.saturating_add(t.cache_write);
        sum.output = sum.output.saturating_add(t.output);
        self.prompts += more.prompts;
        self.requests += more.requests;
        self.cost_usd += more.cost_usd;
        self.unpriced += more.unpriced;
    }
}

/// One UTC day's usage by Harness entry and model. Session counts across
/// rows overlap: use the overall total for a distinct session count.
/// Only split_sessions gives the opaque session key, and when asked
/// for that session, a record key per prompt or request.
#[derive(Clone, Debug, Serialize, TS)]
#[ts(export, export_to = "harnesses/")]
pub struct UsageRow {
    /// UTC midnight, in milliseconds since 1970.
    #[ts(type = "number")]
    pub day: i64,
    /// The entry it was used on. With `outside`, one of those whose folder
    /// it is in.
    pub harness: String,
    /// Several entries keep their journals in this folder, and Banda did
    /// not run the session: which of them it was is not known.
    #[ts(as = "Option<bool>", optional)]
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub outside: bool,
    /// The Task it was used for, when asked by Task or by session. None of
    /// what Banda did not run.
    #[ts(optional)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub task: Option<UsageTask>,
    pub model: String,
    #[ts(optional)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub session: Option<String>,
    #[ts(optional)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub record: Option<String>,
    pub total: UsageTotal,
}

/// A Task on this machine, or with no ID, a Project's run of no Task.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, TS)]
#[ts(export, export_to = "harnesses/")]
pub struct UsageTask {
    pub project: String,
    #[ts(optional)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
}

/// An entry's journals, which it can share with another.
#[derive(Clone, Debug, Serialize, TS)]
#[ts(export, export_to = "harnesses/")]
pub struct UsageRead {
    pub harness: String,
    pub name: String,
    #[ts(type = "number | null")]
    pub read_at: Option<i64>,
    /// A partial scan or inaccessible journal is visible, not a zero total.
    pub problems: Vec<String>,
}

/// The machine's local journal usage, including sessions outside Banda.
#[derive(Debug, Serialize, TS)]
#[ts(export, export_to = "harnesses/")]
pub struct UsageNow {
    #[ts(type = "number")]
    pub at: i64,
    pub reading: bool,
    /// Journals are still being counted, as on a machine's first read: the
    /// totals grow, and `usage_changed` says when.
    pub counting: bool,
    #[ts(type = "number")]
    pub since: i64,
    #[ts(type = "number")]
    pub until: i64,
    pub price_revision: String,
    pub total: UsageTotal,
    pub rows: Vec<UsageRow>,
    pub reads: Vec<UsageRead>,
}
