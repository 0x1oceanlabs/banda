//! What the engine says to a client, each frame of it
//! ([`EngineFrame`]); what a client says is [`ClientFrame`](super::ClientFrame).

use crate::devices::Proved;
use crate::events::Event;
use crate::{ProjectId, Refusal};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

#[derive(Clone, Debug, Deserialize, Serialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
#[ts(export)]
pub enum EngineFrame {
    Welcome {
        protocol: u32,
        engine: String,
        /// The modules this engine runs.
        modules: Vec<String>,
        /// What this machine's modules are followed and streamed by, as a
        /// Project is (ADR 0025, decision 1); none while no module is.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        machine: Option<ProjectId>,
        /// This boot of the engine: another once it restarted, and every
        /// session of the last ended with it.
        #[serde(default)]
        boot: String,
        /// Whether the fence around its Harnesses' programs holds (ADR
        /// 0083, decision 1). An engine that says none has none.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        fence: Option<crate::Fence>,
        /// What this host is called and drawn by, as every window shows
        /// it; `machine.named` streams each change (ADR 0095). An engine
        /// that says none names itself nothing. A client older than the
        /// engine draws an icon it has not as `desktop`, so a new icon is
        /// additive too.
        #[serde(
            default,
            skip_serializing_if = "Option::is_none",
            deserialize_with = "crate::named::lenient"
        )]
        #[ts(optional)]
        named: Option<crate::Named>,
        /// Banda's version this engine was built as, and its build id
        /// (ADR 0119, decision 6). A window of another build still
        /// attaches while it speaks this protocol, and does without what
        /// this engine lacks. An engine that says none is older than both.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        version: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        build: Option<String>,
        /// Which Banda this engine is: the window wears its sign (ADR 0141,
        /// decision 5). An engine that says none is older than the word,
        /// and one this build does not know reads as none.
        #[serde(
            default,
            skip_serializing_if = "Option::is_none",
            deserialize_with = "crate::Channel::lenient"
        )]
        #[ts(optional)]
        channel: Option<crate::Channel>,
        /// Each App this engine runs, and each part of the platform, with
        /// its version and the major of the App API it is written to (ADR
        /// 0082, decision 14); `apps.describe` says their methods. An
        /// engine that says none is older than the list.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        #[ts(optional, as = "Option<Vec<crate::App>>")]
        apps: Vec<crate::App>,
        /// At the door (`crate::devices`, ADR 0124, decision 3): who the
        /// two ends proved to be. The API says none.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        door: Option<Proved>,
    },
    Result {
        #[ts(type = "number")]
        id: u64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        ok: Option<Value>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        error: Option<Refusal>,
        /// A command's place in the log of its scope (ADR 0082, decision
        /// 4): the last fact it wrote. A view current there shows what it
        /// did. The same for a resend; none for a command that wrote no
        /// fact, which leaves nothing to wait to hear (#880), for a
        /// refusal, or for a call.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional, type = "number")]
        at: Option<i64>,
        /// When the engine answered, by its machine's clock: what a read
        /// said was so as of then (ADR 0082, decision 3). Every answer
        /// with `ok` carries it; an engine from before it says none.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        as_of: Option<AsOf>,
    },
    Event {
        #[ts(type = "number")]
        subscription: u64,
        event: Event,
    },
    /// Every event up to `at` that the subscription hears was said: it
    /// may follow on from `at`. Only to one that asked (`passed`).
    Passed {
        #[ts(type = "number")]
        subscription: u64,
        #[ts(type = "number")]
        at: i64,
    },
    /// The subscription ended, as the engine could not go on with it or its
    /// Project has another log now: read the view again, and follow from
    /// its place, never from the old one.
    Resync {
        #[ts(type = "number")]
        subscription: u64,
    },
    /// One piece of a stream.
    Piece {
        #[ts(type = "number")]
        stream: u64,
        data: Value,
    },
    /// The module ended the stream.
    Ended {
        #[ts(type = "number")]
        stream: u64,
    },
    Goodbye {
        reason: Refusal,
        /// At the door, once it read a `hello`: the host key's signature
        /// over that `hello` as the door heard it and the reason
        /// (`crate::devices::goodbye_message`), so a device knows the
        /// machine itself said it to what the device sent, and no pipe on
        /// the way. None from the API, and none to what said no `hello`
        /// the door could read.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        sig: Option<String>,
    },
    /// The answer to a `ping`: this machine's time, in ms since the epoch.
    Pong {
        #[ts(type = "number")]
        id: u64,
        #[ts(type = "number")]
        time: i64,
    },
}

/// When an answer was so, by the engine's machine's clock (ADR 0082,
/// decision 3). With a client's offset from that clock, as its `pong`s
/// say it, the client says "as of 14:02" by its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize, TS)]
#[ts(export)]
pub struct AsOf {
    /// In ms since the epoch.
    #[ts(type = "number")]
    pub at: i64,
}
