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
use banda_kernel::{
    Bring, GATHERING, Gather, Gathered, Kernel, Machines, NotBrought, Older, ProjectId, Refusal,
    machine_away, no_project,
};
use banda_network::{Member, Paired};
use futures::StreamExt;
use futures::stream::FuturesUnordered;
use serde_json::Value;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

/// The network's machines, come to as this machine, with the one that
/// last answered for a Project a call was asked of: a file's next piece
/// goes to it first, not to every machine again.
pub struct Peers {
    paired: Paired,
    found: Mutex<HashMap<ProjectId, String>>,
    /// Told the version each machine says as it welcomes this one
    /// ([`crate::meet::at_member`]).
    kernel: Arc<Kernel>,
}

impl Peers {
    pub fn new(paired: Paired, kernel: Arc<Kernel>) -> Peers {
        Peers {
            paired,
            found: Mutex::default(),
            kernel,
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
    /// Its engine is older than a call asked of one Project, and asks a
    /// command's ID of it, whether it has the Project or not.
    Old,
    /// It has the Project, and its Banda is older than the command, which
    /// it refused as one it does not take: it is held for it.
    Older(Older),
    /// A call its session lost, or that it did not answer in time: it
    /// ran nothing kept, and another machine may have the Project.
    Cut(Refusal),
}

impl Peers {
    async fn at(&self, other: &Member, bring: &Bring) -> Came {
        let Ok(mut client) = crate::meet::at_member(&self.paired, &self.kernel, other).await else {
            return Came::Away;
        };
        let cut = || match bring.command {
            Some(_) => Refusal::may_have_run(
                "The machine of that Project took the message and did not say how it went: it \
                 may be there.",
            ),
            None => Refusal::app_unavailable(
                "The machine of that Project did not answer in time: nothing ran, ask again.",
            ),
        };
        match tokio::time::timeout(ANSWERING, client.bring(bring)).await {
            Ok(Ok(answer)) => Came::Answered(Ok(answer)),
            Ok(Err(Failure::Refused(refusal))) if refusal == no_project() => Came::NotHere,
            Ok(Err(Failure::Refused(refusal)))
                if bring.command.is_none() && asks_an_id(&refusal) =>
            {
                Came::Old
            }
            // Held only where it names what it does not take: a module
            // turned off there says none, and no newer Banda serves it.
            Ok(Err(Failure::Refused(refusal))) => match (refusal.unknown.as_ref())
                .and_then(|_| client.older(&other.host_key, &refusal, &bring.method))
            {
                Some(older) => Came::Older(older),
                None => Came::Answered(Err(refusal)),
            },
            Ok(Err(_)) | Err(_) if bring.command.is_none() => Came::Cut(cut()),
            Ok(Err(_)) | Err(_) => Came::Answered(Err(cut())),
        }
    }

    /// Brings `bring` to each of `others` at once: the answer of the one
    /// that has its Project, and which one it was.
    async fn first(
        &self,
        others: &[Member],
        bring: &Bring,
    ) -> (Result<Value, NotBrought>, Option<String>) {
        let mut came: FuturesUnordered<_> = (others.iter())
            .map(|one| async move { (self.at(one, bring).await, one.host_key.clone()) })
            .collect();
        let (mut away, mut old, mut lost) = (false, false, None);
        while let Some((one, host_key)) = came.next().await {
            match one {
                Came::Answered(answer) => return (answer.map_err(Into::into), Some(host_key)),
                Came::Older(older) => {
                    return (Err(NotBrought::Older(Box::new(older))), Some(host_key));
                }
                Came::NotHere => {}
                Came::Away => away = true,
                Came::Old => old = true,
                Came::Cut(refusal) => lost = Some(refusal),
            }
        }
        let refused = match (lost, away, old) {
            (Some(cut), _, _) => cut,
            (None, true, _) => machine_away(),
            (None, false, true) => Refusal::app_unavailable(
                "A machine of your Person's network runs a Banda too old to be asked this: \
                 update it.",
            ),
            (None, false, false) => no_project(),
        };
        (Err(refused.into()), None)
    }
}

/// What an engine from before a call asked of one Project says to one:
/// that it is a command and needs a command's ID, in an engine's words
/// before #3093 or since.
fn asks_an_id(refusal: &Refusal) -> bool {
    refusal.code == banda_kernel::Code::Invalid
        && (refusal.message.ends_with("needs a command ID.")
            || refusal
                .message
                .starts_with("This device's Banda is older than this machine's"))
}

#[async_trait::async_trait]
impl Machines for Peers {
    async fn bring(&self, bring: Bring) -> Result<Value, NotBrought> {
        let others = self.paired.others();
        // A call goes first to the machine that answered for its Project.
        let found = bring.command.is_none().then(|| {
            let found = self.found.lock().unwrap().get(&bring.to).cloned();
            (others.iter())
                .find(|one| Some(&one.host_key) == found.as_ref())
                .cloned()
        });
        // Its answer is final, but that it has the Project no more.
        if let Some(Some(one)) = found {
            match self.at(&one, &bring).await {
                Came::Answered(answer) => return answer.map_err(Into::into),
                Came::Older(older) => return Err(NotBrought::Older(Box::new(older))),
                Came::NotHere => drop(self.found.lock().unwrap().remove(&bring.to)),
                Came::Away | Came::Old | Came::Cut(_) => {}
            }
        }
        let (answer, from) = self.first(&others, &bring).await;
        if let (None, Some(host_key)) = (bring.command, from) {
            self.found.lock().unwrap().insert(bring.to, host_key);
        }
        answer
    }

    async fn gather(&self, gather: Gather) -> Vec<Gathered> {
        let others = self.paired.others();
        let read = others.iter().map(|other| async {
            let read = async {
                let mut client = crate::meet::at_member(&self.paired, &self.kernel, other)
                    .await
                    .ok()?;
                client.gather(&gather).await.ok()
            };
            let read = match tokio::time::timeout(GATHERING, read).await {
                Ok(Some(Value::Array(read))) => Some(read),
                _ => None,
            };
            // One the network names not is told apart by its key.
            let machine = (other.name.clone()).unwrap_or_else(|| other.host_key[..8].to_owned());
            Gathered { machine, read }
        });
        futures::future::join_all(read).await
    }
}
