//! The road to the Person's other machines (ADR 0166, decision 6): what
//! a module carries to a Project this machine does not have
//! ([`ModuleProject::deliver`](crate::ModuleProject::deliver)) goes by
//! it, to the machine that has it. The kernel only asks: the engine
//! knows the network, its machines' doors and this machine's key, and
//! fills the port ([`Kernel::reaches`](crate::Kernel::reaches)).

use crate::{Carried, CommandId, DeviceId, ProjectId, Refusal};
use serde_json::Value;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

/// One command for a Project of another machine.
pub struct Bring {
    /// The Project it is for.
    pub to: ProjectId,
    /// The machine that Project was last heard from, by the device its
    /// host key makes it ([`DeviceId::of_machine`]); none when it never
    /// was. It is tried first, and the network's others after.
    pub at: Option<DeviceId>,
    /// The method, by its whole name: `agents.asked`.
    pub method: String,
    /// It runs once under it, however often it is brought.
    pub command: CommandId,
    /// The Project of this machine it comes from, and the Agent that
    /// wrote it.
    pub carried: Carried,
    pub params: Value,
}

/// The port: brings a command to the machine of the Person's network
/// that has its Project, at its door, as this machine.
///
/// Its refusals say what a sender does next:
/// - `not_found`: no machine of the network that answered has the
///   Project, which is final;
/// - `app_unavailable`: a machine did not let this one in, so the
///   Project may be there: it is brought again later;
/// - `may_have_run`: it went, and no answer came back: it may have run;
/// - any other is the receiving machine's own.
#[async_trait::async_trait]
pub trait Machines: Send + Sync + 'static {
    async fn bring(&self, bring: Bring) -> Result<Value, Refusal>;
}

/// The road, once the engine gave it, and where each Project of another
/// machine was last heard from.
#[derive(Default)]
pub(crate) struct Peers {
    road: OnceLock<Arc<dyn Machines>>,
    heard: Mutex<HashMap<ProjectId, DeviceId>>,
}

impl Peers {
    pub(crate) fn by(&self, road: Arc<dyn Machines>) {
        let _ = self.road.set(road);
    }

    pub(crate) fn road(&self) -> Option<Arc<dyn Machines>> {
        self.road.get().cloned()
    }

    /// `project` is on `machine`: a command of its came from there.
    pub(crate) fn heard(&self, project: ProjectId, machine: DeviceId) {
        self.heard.lock().unwrap().insert(project, machine);
    }

    pub(crate) fn last_heard(&self, project: ProjectId) -> Option<DeviceId> {
        self.heard.lock().unwrap().get(&project).copied()
    }
}
