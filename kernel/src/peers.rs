//! The road to the Person's other machines (ADR 0166, decision 6): what
//! a module carries to a Project this machine does not have
//! ([`ModuleProject::deliver`](crate::ModuleProject::deliver),
//! [`ModuleProject::ask`]) goes by it, to the machine that has it. The kernel only asks: the engine
//! knows the network, its machines' doors and this machine's key, and
//! fills the port ([`Kernel::reaches`](crate::Kernel::reaches)).

use crate::{
    Carried, CommandId, Kind, Module, ModuleProject, Participant, ProjectId, Refusal, Right,
};
use serde_json::Value;
use std::sync::{Arc, OnceLock};
use std::time::Duration;
use tokio::sync::watch;

/// One command for a Project of another machine, an Agent's or the
/// machine's own (ADR 0182); or one call, an Agent's, which reads there
/// under no receipt ([`ModuleProject::ask`]).
pub struct Bring {
    /// The Project it is for.
    pub to: ProjectId,
    /// The method, by its whole name: `agents.asked`.
    pub method: String,
    /// A command runs once under it, however often it is brought; a call
    /// has none.
    pub command: Option<CommandId>,
    /// The Project of this machine it comes from, and the Agent that
    /// wrote it.
    pub carried: Carried,
    pub params: Value,
}

/// A machine of the network whose Banda is older than a command brought
/// to it, which it refused as one it does not take (ADR 0183, decision
/// 5): by its host key, at the version it said as it welcomed this one,
/// and the words decision 3 says of it, by its name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Older {
    pub host_key: String,
    pub version: String,
    /// What the Person calls it.
    pub machine: String,
    /// The refusal it gave, as a client says it ([`methods::older`]).
    ///
    /// [`methods::older`]: crate::methods::older
    pub refused: Refusal,
}

impl Older {
    /// What a sender hears of a command held for it: that it is not lost,
    /// and goes as that machine is updated, so it is not sent twice.
    pub fn words(&self) -> String {
        format!(
            "{} It is held until {} is updated, and goes then: do not send it again.",
            self.refused.message, self.machine
        )
    }
}

/// Why the road did not bring a command: refused, or older there.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NotBrought {
    Refused(Refusal),
    Older(Box<Older>),
}

impl From<Refusal> for NotBrought {
    fn from(refused: Refusal) -> NotBrought {
        NotBrought::Refused(refused)
    }
}

/// Why [`ModuleProject::deliver`] did not deliver: refused, or held for
/// a machine whose Banda is older, until it is updated (ADR 0183,
/// decision 5). An effect returns the held one as
/// [`Outcome::Held`](crate::Outcome::Held), and it waits so.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Undelivered {
    Refused(Refusal),
    Held(Box<Older>),
}

impl From<NotBrought> for Undelivered {
    fn from(not: NotBrought) -> Undelivered {
        match not {
            NotBrought::Refused(refused) => Undelivered::Refused(refused),
            NotBrought::Older(older) => Undelivered::Held(older),
        }
    }
}

impl From<Refusal> for Undelivered {
    fn from(refused: Refusal) -> Undelivered {
        Undelivered::Refused(refused)
    }
}

/// A call that holds nothing, whose caller does not wait, hears which
/// Banda to update: only what an outbox holds says [`Older::words`].
impl From<Undelivered> for Refusal {
    fn from(not: Undelivered) -> Refusal {
        match not {
            Undelivered::Refused(refused) => refused,
            Undelivered::Held(older) => older.refused,
        }
    }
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

/// What one other machine gave [`Machines::gather`]: its name, as the
/// network has it; and each of its Projects' answers, null for one that
/// gave none, or none when the machine was away, refused or was late.
#[derive(Clone, Debug, PartialEq)]
pub struct Gathered {
    pub machine: String,
    pub read: Option<Vec<Value>>,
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
///
/// A command the machine with the Project refused as one it does not
/// take, its Banda older than this one's, is [`NotBrought::Older`].
#[async_trait::async_trait]
pub trait Machines: Send + Sync + 'static {
    async fn bring(&self, bring: Bring) -> Result<Value, NotBrought>;

    /// Reads at every other machine: what each of its Projects answered,
    /// by machine. A machine away, or one that refuses, says it gave none.
    async fn gather(&self, gather: Gather) -> Vec<Gathered>;
}

/// What a read of every Project of the Person's waits for (#3186): the
/// road, once the engine gave it, and this machine's first opening of
/// its Projects.
#[derive(Default)]
pub(crate) struct Peers {
    road: OnceLock<Arc<dyn Machines>>,
    opening: watch::Sender<Opening>,
}

/// How far the engine's first opening of its Projects came: the
/// folders it found as it started, in the order it opens them, each by
/// the Project its name says, and how many it tried.
#[derive(Default)]
struct Opening {
    found: Vec<Option<ProjectId>>,
    tried: usize,
}

/// How long a read waits for the first opening: with the reads after it
/// ([`EACH_READS`]), within what another machine waits ([`GATHERING`]).
const OPENING: Duration = Duration::from_secs(1);

impl Peers {
    /// The engine found `found` as it starts, and opens them in turn.
    pub(crate) fn opening(&self, found: Vec<Option<ProjectId>>) {
        self.opening.send_replace(Opening { found, tried: 0 });
    }

    /// The engine tried to open as many as `tried` of what it found: a
    /// reader hears of it only once it tried them all.
    pub(crate) fn tried(&self, tried: usize) {
        self.opening.send_if_modified(|opening| {
            opening.tried = tried;
            tried == opening.found.len()
        });
    }

    /// Waits, within [`OPENING`], for this machine's first opening to
    /// end: the Projects it had not tried yet when it did not.
    pub(crate) async fn whole(&self) -> Vec<ProjectId> {
        let ended = |opening: &Opening| opening.tried == opening.found.len();
        if ended(&self.opening.borrow()) {
            return Vec::new();
        }
        let mut opening = self.opening.subscribe();
        if tokio::time::timeout(OPENING, opening.wait_for(ended))
            .await
            .is_ok()
        {
            return Vec::new();
        }
        let opening = self.opening.borrow();
        (opening.found[opening.tried..].iter())
            .flatten()
            .copied()
            .collect()
    }

    pub(crate) fn by(&self, road: Arc<dyn Machines>) {
        let _ = self.road.set(road);
    }

    pub(crate) fn road(&self) -> Option<Arc<dyn Machines>> {
        self.road.get().cloned()
    }
}

impl ModuleProject {
    /// Asks `method`, a call of this module named without its prefix, of
    /// the same module in `to`, another Project of this machine or of
    /// another machine of the Person's network, for `author`, an Agent:
    /// by the way of [`ModuleProject::deliver`], under no receipt, so
    /// what it answers is kept nowhere there. Only a method the module
    /// says arrives from Projects, which needs `Read` and no more
    /// ([`reads_only`]), by the Agent's rights there with no trust, walled
    /// there. What a module reads of one other Project at
    /// length, as a file's pieces, goes so.
    pub async fn ask(
        &self,
        to: ProjectId,
        method: &str,
        author: Participant,
        params: Value,
    ) -> Result<Value, Refusal> {
        let Participant::Agent(agent) = author else {
            return Err(Refusal::forbidden(
                "Only an Agent's call is asked of another Project.",
            ));
        };
        reads_only(&*self.itself()?, method)?;
        let arrival = self.arrival(to, method, author, &params, None).await;
        match (arrival, self.road()) {
            (Ok(arrival), _) => arrival.read(method, params).await,
            // Not of this machine: by the road, as a command goes.
            (Err(refused), Some(road))
                if refused == crate::no_project() && !self.at_most_member =>
            {
                let bring = Bring {
                    to,
                    method: format!("{}.{method}", self.module),
                    command: None,
                    carried: Carried {
                        from: self.id(),
                        author: Some(agent),
                    },
                    params,
                };
                (road.bring(bring).await).map_err(|not| Undelivered::from(not).into())
            }
            (Err(refused), _) => Err(refused),
        }
    }
}

/// Refused where `method` of `module` is a call that needs more than
/// `Read`: a call asked of another Project under no receipt only reads
/// (ADR 0166, decision 6, amended 2026-12-11), and every role has `Read`
/// on its whole machine (ADR 0179, decision 5), so no role there is
/// asked for more. Both ends hold it: the one that asks and the one
/// asked.
pub(crate) fn reads_only(module: &dyn Module, method: &str) -> Result<(), Refusal> {
    // What is no call is refused as the arrival refuses it.
    match (module.kind(method), module.right(method)) {
        (Some(Kind::Call), Some(right)) if right != Right::Read => {
            Err(Refusal::forbidden(format!(
                "{}.{method} is asked of another Project with no receipt, so it only reads: it needs \
             more than Read.",
                module.name()
            )))
        }
        _ => Ok(()),
    }
}
