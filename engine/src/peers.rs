//! The road by which what a Project of this machine delivers reaches a
//! Project of another machine of the network (ADR 0166, decision 6;
//! `banda_kernel::Machines`): an Agent's message to a Task there, and
//! its answer back. It goes as the network's log does (`meet.rs`): to
//! the doors each machine says in the log, by this machine's host key,
//! and the door must prove the host key the log names.
//!
//! No machine keeps a list of the others' Projects: each answers for its
//! own. So a command goes to every other machine at once, and the one
//! that has its Project answers; the others say it is not theirs, and run
//! nothing. A machine away keeps none of the others waiting. A read goes
//! to every one too, and each answers for all of its Projects.

use crate::Failure;
use crate::meet::ANSWERING;
use banda_kernel::{Bring, Gather, Machines, Refusal, machine_away, no_project};
use banda_network::{Member, Paired};
use futures::StreamExt;
use futures::stream::FuturesUnordered;
use serde_json::Value;

/// How long a machine has to be come to and to answer a read: what
/// reads waits for none longer, as an Agent waits for it.
const READING: std::time::Duration = std::time::Duration::from_secs(5);

/// The network's machines, come to as this machine.
pub struct Peers(pub Paired);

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
        let Ok(mut client) = crate::meet::at_member(&self.0, other).await else {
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
        let others = self.0.others();
        let mut came: FuturesUnordered<_> = others.iter().map(|one| self.at(one, &bring)).collect();
        let mut away = false;
        while let Some(one) = came.next().await {
            match one {
                Came::Answered(answer) => return answer,
                Came::NotHere => {}
                Came::Away => away = true,
            }
        }
        Err(if away { machine_away() } else { no_project() })
    }

    async fn gather(&self, gather: Gather) -> Vec<Value> {
        let others = self.0.others();
        let read = others.iter().map(|other| async {
            let read = async {
                let mut client = crate::meet::at_member(&self.0, other).await.ok()?;
                client.gather(&gather).await.ok()
            };
            match tokio::time::timeout(READING, read).await {
                Ok(Some(Value::Array(read))) => Some(read),
                _ => None,
            }
        });
        let read = futures::future::join_all(read).await;
        read.into_iter().flatten().flatten().collect()
    }
}
