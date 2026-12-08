//! The road by which what a Project of this machine delivers reaches a
//! Project of another machine of the network (ADR 0166, decision 6;
//! `banda_kernel::Machines`): an Agent's message to a Task there, and
//! its answer back. It goes as the network's log does (`meet.rs`): to
//! the doors each machine says in the log, by this machine's host key,
//! and the door must prove the host key the log names.
//!
//! No machine keeps a list of the others' Projects: each answers for its
//! own. So a command goes to the machine that last answered for its
//! Project, or that it was last heard from, then to the others in turn,
//! until one has the Project. A machine with no door is asked nothing.

use crate::Failure;
use banda_kernel::{Bring, Code, DeviceId, Machines, ProjectId, Refusal, no_project};
use banda_network::{Member, Paired};
use serde_json::Value;
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::Duration;

/// How long a machine has to answer one command: a write into a Task,
/// under the minute it lets a machine of the network stay.
const ANSWERING: Duration = Duration::from_secs(30);

/// The network's machines, come to as this machine, and which of them
/// last answered for each Project of theirs.
pub struct Peers {
    paired: Paired,
    answered: Mutex<HashMap<ProjectId, DeviceId>>,
}

impl Peers {
    pub fn new(paired: Paired) -> Peers {
        Peers {
            paired,
            answered: Default::default(),
        }
    }
}

/// What one machine made of a command brought to it.
enum Came {
    /// It ran there, or was refused there: the answer is its. A session
    /// that broke, or an answer that did not come in time, after the
    /// command went is `may_have_run`, which is final too.
    Answered(Result<Value, Refusal>),
    /// It has no such Project: another machine may.
    NotHere,
    /// None of its doors let this machine in: the Project may be there.
    Away,
}

impl Peers {
    async fn at(&self, other: &Member, bring: &Bring) -> Came {
        let Ok(mut client) = crate::meet::at_member(&self.paired, other).await else {
            return Came::Away;
        };
        let cut = || {
            Refusal::may_have_run(
                "The machine of that Project took the message and did not say how it went: it \
                 may be there.",
            )
        };
        match tokio::time::timeout(ANSWERING, client.bring(bring)).await {
            Ok(Ok(answer)) => Came::Answered(Ok(answer)),
            Ok(Err(Failure::Refused(refusal))) if refusal == no_project() => Came::NotHere,
            Ok(Err(Failure::Refused(refusal))) => Came::Answered(Err(refusal)),
            Ok(Err(_)) | Err(_) => Came::Answered(Err(cut())),
        }
    }
}

#[async_trait::async_trait]
impl Machines for Peers {
    async fn bring(&self, bring: Bring) -> Result<Value, Refusal> {
        // A machine with no door is reached by none: it says nothing of
        // what it has, and keeps nothing from being found elsewhere.
        let mut others: Vec<Member> = (self.paired.others().into_iter())
            .filter(|one| !one.doors.is_empty())
            .collect();
        // The machine that last answered for it first, else the one it was
        // last heard from.
        let first = (self.answered.lock().unwrap().get(&bring.to).copied()).or(bring.at);
        others.sort_by_key(|one| Some(DeviceId::of_machine(&one.host_key)) != first);
        let mut away = false;
        for other in &others {
            match self.at(other, &bring).await {
                Came::Answered(answer) => {
                    let device = DeviceId::of_machine(&other.host_key);
                    self.answered.lock().unwrap().insert(bring.to, device);
                    return answer;
                }
                Came::NotHere => {}
                Came::Away => away = true,
            }
        }
        Err(match away {
            true => Refusal::new(
                Code::AppUnavailable,
                "A machine of your Person's network does not answer now: the Project may be \
                 there.",
            ),
            false => no_project(),
        })
    }
}
