//! The road to the Person's other machines (ADR 0166, decision 6): what
//! a module carries to a Project this machine does not have
//! ([`ModuleProject::deliver`](crate::ModuleProject::deliver)) goes by
//! it, to the machine that has it. The kernel only asks: the engine
//! knows the network, its machines' doors and this machine's key, and
//! fills the port ([`Kernel::reaches`](crate::Kernel::reaches)).

use crate::{Carried, CommandId, ProjectId, Refusal};
use serde_json::Value;
use std::sync::{Arc, OnceLock};
use std::time::Duration;

/// One command for a Project of another machine, an Agent's or the
/// machine's own (ADR 0182).
pub struct Bring {
    /// The Project it is for.
    pub to: ProjectId,
    /// The method, by its whole name: `agents.asked`.
    pub method: String,
    /// It runs once under it, however often it is brought.
    pub command: CommandId,
    /// The Project of this machine it comes from, and the Agent that
    /// wrote it.
    pub carried: Carried,
    pub params: Value,
}

/// How long a machine has to be come to and to answer a read of all its
/// Projects ([`Machines::gather`]): no read waits longer for one, as an
/// Agent waits for it.
pub const GATHERING: Duration = Duration::from_secs(5);

/// How long each Project of a machine has to answer such a read, within
/// [`GATHERING`]: one slow Project keeps the others' answers from none.
pub(crate) const EACH_READS: Duration = Duration::from_secs(3);

/// One read of every Project of the Person's other machines: `method`,
/// a call, by its whole name, as the Agent of `carried` makes it (ADR
/// 0166, decision 4).
pub struct Gather {
    pub method: String,
    pub carried: Carried,
    pub params: Value,
}

/// The port: brings a command to the machine of the Person's network
/// that has its Project, at its door, as this machine.
///
/// Its refusals say what a sender does next:
/// - [`no_project`](crate::no_project): no machine of the network that
///   answered has the Project, which is final;
/// - [`machine_away`](crate::machine_away): a machine did not let this
///   one in, so the Project may be there: it is brought again later;
/// - `may_have_run`: it went, and no answer came back: it may have run;
/// - any other is the receiving machine's own.
#[async_trait::async_trait]
pub trait Machines: Send + Sync + 'static {
    async fn bring(&self, bring: Bring) -> Result<Value, Refusal>;

    /// Reads at every other machine: what each of its Projects answered,
    /// all together. A machine away, or one that refuses, gives nothing.
    async fn gather(&self, gather: Gather) -> Vec<Value>;
}

/// The road, once the engine gave it.
#[derive(Default)]
pub(crate) struct Peers {
    road: OnceLock<Arc<dyn Machines>>,
}

impl Peers {
    pub(crate) fn by(&self, road: Arc<dyn Machines>) {
        let _ = self.road.set(road);
    }

    pub(crate) fn road(&self) -> Option<Arc<dyn Machines>> {
        self.road.get().cloned()
    }
}
