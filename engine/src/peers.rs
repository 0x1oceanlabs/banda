//! The road by which what a Project of this machine delivers reaches a
//! Project of another machine of the network (ADR 0166, decision 6;
//! `banda_kernel::Machines`): an Agent's message to a Task there, and
//! its answer back. It goes as the network's log does (`meet.rs`): to
//! the doors each machine says in the log, by this machine's host key,
//! and the door must prove the host key the log names.
//!
//! No machine keeps a list of the others' Projects: each answers for its
//! own. So a command goes to the machine its Project was last heard
//! from, then to the others in turn, until one has the Project.

use crate::Failure;
use crate::there::Kept;
use banda_devices::{Member, Paired};
use banda_kernel::{Bring, Code, DeviceId, Machines, Refusal, no_project};
use serde_json::Value;
use std::time::Duration;

/// How long a machine has to answer one command: a write into a Task,
/// under the minute it lets a machine of the network stay.
const ANSWERING: Duration = Duration::from_secs(30);

/// The network's machines, come to as this machine.
pub struct Peers(pub Paired);

/// What one machine made of a command brought to it.
enum Came {
    /// It ran there, or was refused there for good: the answer is its.
    Answered(Result<Value, Refusal>),
    /// It has no such Project: another machine may.
    NotHere,
    /// None of its doors answered, or not in time: the Project may be
    /// there.
    Away,
}

impl Peers {
    async fn at(&self, other: &Member, bring: &Bring) -> Came {
        let kept = Kept {
            host_key: other.host_key.clone(),
            device: DeviceId::of_machine(&self.0.host_key_text()),
            door: 0,
        };
        let mut client = match crate::reach::at_doors(&self.0, &other.doors, &kept).await {
            Ok(client) => client,
            // A door that refuses this machine is no door of the network's
            // for it now: as one that does not answer.
            Err(_) => return Came::Away,
        };
        match tokio::time::timeout(ANSWERING, client.bring(bring)).await {
            Ok(Ok(answer)) => Came::Answered(Ok(answer)),
            Ok(Err(Failure::Refused(refusal))) if refusal == no_project() => Came::NotHere,
            Ok(Err(Failure::Refused(refusal))) => Came::Answered(Err(refusal)),
            Ok(Err(_)) | Err(_) => Came::Away,
        }
    }
}

#[async_trait::async_trait]
impl Machines for Peers {
    async fn bring(&self, bring: Bring) -> Result<Value, Refusal> {
        let mut others = self.0.others();
        // The machine it was last heard from first.
        others.sort_by_key(|one| Some(DeviceId::of_machine(&one.host_key)) != bring.at);
        let mut away = false;
        for other in &others {
            match self.at(other, &bring).await {
                Came::Answered(answer) => return answer,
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
