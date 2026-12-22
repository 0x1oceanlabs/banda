//! The calls module's engine part: what waits for a Person on this machine,
//! across its Projects, said to a window or a phone of theirs in one stream
//! (P4-5b, #4967; the architecture vision's `calls.inbox`), where the window
//! read each Project's list for each App itself before.
//!
//! What it says is read by whoever reads the Person's lists for them
//! ([`Inboxes::open_with`]): the engine, in its own process, as that Person,
//! in the words of the App whose list it is. This part names no App.

use banda_kernel::{
    Call, Kind, Module, Nothing, PersonId, ProjectId, Refusal, Right, Scope, Stream,
};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::sync::{Arc, OnceLock};
use ts_rs::TS;

/// What opens a Person's stream: the engine says it once its kernel is open.
type Opens = Box<dyn Fn(Reader) -> Stream + Send + Sync>;

/// Whose stream it is, and what they may hear in it beside their lists, as
/// the kernel decides it for the call they opened it by. That call is the
/// machine's, as this module is, so what it holds the kernel holds while
/// it runs.
pub struct Reader {
    pub person: PersonId,
    call: Call,
}

impl Reader {
    /// Whether they may run programs here now (`Right::Run`), which what a
    /// terminal calls for asks, as its words are what a program printed. A
    /// role is the machine's (#2567): asked again as theirs changes.
    pub async fn runs(&self) -> bool {
        self.call.allowed(Right::Run).await.is_ok()
    }
}

/// The streams of what waits for each Person, which the engine opens as it
/// reads their lists.
#[derive(Clone, Default)]
pub struct Inboxes(Arc<OnceLock<Opens>>);

impl Inboxes {
    /// Says how a Person's stream is opened. Said once: one said after is
    /// let go.
    pub fn open_with(&self, opens: impl Fn(Reader) -> Stream + Send + Sync + 'static) {
        let _ = self.0.set(Box::new(opens));
    }

    fn open(&self, reader: Reader) -> Result<Stream, Refusal> {
        let opens = self.0.get().ok_or_else(|| {
            Refusal::app_unavailable("The engine is still starting: ask again in a moment.")
        })?;
        Ok(opens(reader))
    }
}

/// The calls' engine part.
pub struct Calls {
    inboxes: Inboxes,
}

impl Calls {
    /// Over `inboxes`, which the engine opens.
    pub fn new(inboxes: Inboxes) -> Self {
        Self { inboxes }
    }

    async fn inbox(&self, call: Call, _: Nothing) -> Result<Stream, Refusal> {
        // Whose marks a list carries is read for its caller alone, and an
        // Agent's across Projects are its cards (`agents.tasks` with
        // `scope: person`).
        let person = call.person().ok_or_else(|| {
            Refusal::invalid("Only a Person's window or phone hears its inbox: an Agent reads its Tasks with `tasks`.")
        })?;
        self.inboxes.open(Reader { person, call })
    }
}

/// One piece of what waits for a Person, in one of this machine's
/// Projects, in the words of the App whose list it is (`module`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
#[ts(export, export_to = "calls/")]
pub enum Inbox {
    /// A Project's list whole, as its App answers it: first, and again
    /// only where it cannot be said as what changed.
    Listed {
        project: ProjectId,
        module: String,
        list: Value,
        /// The Apps whose lists the stream says, on each list and on
        /// `whole`. A reader takes the others' from their own Watches, and
        /// from an inbox that does not say this, one from before, agents'
        /// alone.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        takes: Option<Vec<String>>,
    },
    /// What changed in a Project's list since the stream said it last,
    /// each part only where it changed: its rows whole, by their `id`;
    /// those gone; and the list's other fields, with where it stands in
    /// its log (`at`), which says the change.
    Moved {
        project: ProjectId,
        module: String,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        #[ts(as = "Option<Vec<Value>>", optional)]
        rows: Vec<Value>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        #[ts(as = "Option<Vec<String>>", optional)]
        gone: Vec<String>,
        #[serde(default, skip_serializing_if = "Map::is_empty")]
        #[ts(as = "Option<std::collections::HashMap<String, Value>>", optional)]
        head: Map<String, Value>,
    },
    /// A piece of what the Project's work does now, as its App's stream
    /// says it.
    Doing {
        project: ProjectId,
        module: String,
        piece: Value,
    },
    /// The Project is no more in the list of what may wait: its folder
    /// gone, or no longer theirs.
    Gone { project: ProjectId },
    /// Every Project's list was said once, each by a [`Inbox::Listed`]:
    /// these are all there are. Said once, after them: a list a reader
    /// kept of another Project, from before the stream began, goes then.
    Whole {
        projects: Vec<ProjectId>,
        /// The Apps whose lists the stream says, on each list and on
        /// `whole`. A reader takes the others' from their own Watches, and
        /// from an inbox that does not say this, one from before, agents'
        /// alone.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        takes: Option<Vec<String>>,
    },
}

banda_kernel::methods! {
    Calls(Call) as "CallsMethods" in "calls/" {
        /// What waits for you on this machine, across its Projects: each
        /// Project's list as you read it yourself, then what changes in
        /// it, and nothing that is not yours. A Person's alone: an Agent
        /// reads its Tasks with `tasks`.
        stream inbox(Nothing) -> Inbox, Read;
    }
}

#[async_trait::async_trait]
impl Module for Calls {
    fn name(&self) -> &'static str {
        "calls"
    }

    /// The machine's, as its Projects are.
    fn scope(&self) -> Scope {
        Scope::Machine
    }

    fn migrations(&self) -> &'static [&'static str] {
        &[]
    }

    fn right(&self, method: &str) -> Option<Right> {
        Self::method_right(method)
    }

    fn kind(&self, method: &str) -> Option<Kind> {
        Self::method_kind(method)
    }

    async fn call(&self, call: Call, method: &str, params: Value) -> Result<Value, Refusal> {
        self.dispatch(call, method, params).await
    }

    async fn stream(&self, call: Call, method: &str, params: Value) -> Result<Stream, Refusal> {
        self.dispatch_stream(call, method, params).await
    }
}
