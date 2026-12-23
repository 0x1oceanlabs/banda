//! What `apps.describe` says of an App: its methods, and the events its
//! commands say (ADR 0147, decision 4).

use banda_kernel::{App, Method};
use serde::Serialize;
use serde_json::Value;
use ts_rs::TS;

/// An App, the methods its engine part gives, none when it has no engine
/// part, and the events it says, as `apps.describe` answers.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "apps/")]
pub struct AppMethods {
    #[serde(flatten)]
    #[ts(flatten)]
    pub app: App,
    pub methods: Vec<Method>,
    /// The events an App from a folder declares, by name. Left out for one
    /// that declares none, and for Banda's own Apps, which publish none.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    #[ts(optional, as = "Option<Vec<AppEvent>>")]
    pub events: Vec<AppEvent>,
}

/// One event an App says with its commands (ADR 0147, decision 4),
/// checked. The log holds it as the App's `module`, with its name as the
/// `kind`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "apps/")]
pub struct AppEvent {
    /// Without the App's prefix: `added`.
    pub name: String,
    /// What happened, in words.
    pub about: String,
    /// The version it is written with: within one, its payload only adds.
    pub major: u32,
    /// The JSON Schema of its payload, an object's.
    #[ts(type = "unknown")]
    pub payload: Value,
    /// Whether another App may hear it (ADR 0082, decision 5). Nothing
    /// hears one yet.
    pub published: bool,
}
