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
    Older(Box<Older>),
    /// A call its session lost, or that it did not answer in time: it
    /// ran nothing kept, and another machine may have the Project.
    Cut(Refusal),
    /// It speaks a protocol older than the one this needs, and was not
    /// asked: it may have the Project. By the name the network gives it.
    Below(String),
}

impl Peers {
    /// A session with `other`, where one of its doors lets this machine
    /// in and it speaks `speaks` at least.
    async fn client(&self, other: &Member, speaks: u32) -> Result<crate::client::Client, Came> {
        let Ok(client) = crate::meet::at_member(&self.paired, &self.kernel, other).await else {
            return Err(Came::Away);
        };
        match client.protocol() < speaks {
            true => Err(Came::Below(named(other))),
            false => Ok(client),
        }
    }

    async fn at(&self, other: &Member, bring: &Bring, speaks: u32) -> Came {
        let mut client = match self.client(other, speaks).await {
            Ok(client) => client,
            Err(came) => return came,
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
                Some(older) => Came::Older(Box::new(older)),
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
        speaks: u32,
    ) -> (Result<Value, NotBrought>, Option<String>) {
        let mut came: FuturesUnordered<_> = (others.iter())
            .map(|one| async move { (self.at(one, bring, speaks).await, one.host_key.clone()) })
            .collect();
        let (mut away, mut old, mut lost, mut below) = (false, false, None, Vec::new());
        while let Some((one, host_key)) = came.next().await {
            match one {
                Came::Answered(answer) => return (answer.map_err(Into::into), Some(host_key)),
                Came::Older(older) => {
                    return (Err(NotBrought::Older(older)), Some(host_key));
                }
                Came::NotHere => {}
                Came::Away => away = true,
                Came::Old => old = true,
                Came::Cut(refusal) => lost = Some(refusal),
                Came::Below(machine) => below.push(machine),
            }
        }
        let refused = if let Some(cut) = lost {
            cut
        } else if away {
            machine_away()
        } else if !below.is_empty() {
            cannot_judge(&below)
        } else if old {
            Refusal::app_unavailable(
                "A machine of your Person's network runs a Banda too old to be asked this: \
                 update it.",
            )
        } else {
            no_project()
        };
        (Err(refused.into()), None)
    }
}

/// The name the network gives `other`, or its key's first letters.
fn named(other: &Member) -> String {
    (other.name.clone()).unwrap_or_else(|| other.host_key[..8].to_owned())
}

/// Why a word that names the Persons its Agent's Task is for was brought
/// to no machine: those of `below`, which may have its Project, run a
/// Banda that cannot judge them, as decision 3 of ADR 0183 says it. Final,
/// so nothing waits for them: the Agent sends it again once they are
/// updated.
fn cannot_judge(below: &[String]) -> Refusal {
    let machines = below.join(", ");
    Refusal::forbidden(format!(
        "Banda on {machines} is older, and cannot judge whom this Agent works for: update \
         Banda on {machines}, then send again."
    ))
}

/// What an engine asked a call of one Project says where it is a command
/// there and needs a command's ID.
fn asks_an_id(refusal: &Refusal) -> bool {
    refusal.code == banda_kernel::Code::Invalid
        && refusal.wants == Some(banda_kernel::Wants::Command)
}

#[async_trait::async_trait]
impl Machines for Peers {
    async fn bring(&self, bring: Bring, speaks: u32) -> Result<Value, NotBrought> {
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
            match self.at(&one, &bring, speaks).await {
                Came::Answered(answer) => return answer.map_err(Into::into),
                Came::Older(older) => return Err(NotBrought::Older(older)),
                Came::NotHere => drop(self.found.lock().unwrap().remove(&bring.to)),
                Came::Away | Came::Old | Came::Cut(_) | Came::Below(_) => {}
            }
        }
        let (answer, from) = self.first(&others, &bring, speaks).await;
        if let (None, Some(host_key)) = (bring.command, from) {
            self.found.lock().unwrap().insert(bring.to, host_key);
        }
        answer
    }

    async fn gather(&self, gather: Gather, speaks: u32) -> Vec<Gathered> {
        let others = self.paired.others();
        let read = others.iter().map(|other| async {
            // One that speaks less is not asked, and gave none, so no
            // reader takes it for one with nothing there.
            let read = async {
                self.client(other, speaks)
                    .await
                    .ok()?
                    .gather(&gather)
                    .await
                    .ok()
            };
            let read = match tokio::time::timeout(GATHERING, read).await {
                Ok(Some(Value::Array(read))) => Some(read),
                _ => None,
            };
            // One the network names not is told apart by its key.
            let machine = named(other);
            Gathered { machine, read }
        });
        futures::future::join_all(read).await
    }

    fn leads(&self) -> bool {
        !self.paired.others().is_empty()
    }

    fn name_of(&self, key: &str) -> Option<String> {
        let others = self.paired.others();
        others.into_iter().find(|one| one.host_key == key)?.name
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use banda_kernel::devices::{self, Pipe};
    use banda_kernel::{Carried, Participant, PersonId};
    use banda_network::{Coming, NetworkModule, Welcomed};
    use serde_json::json;
    use tokio::sync::mpsc;

    /// Where a pipe goes to a door, with none said to have brought it.
    type ToDoor = mpsc::Sender<(Box<dyn Pipe>, Option<([u8; 32], Option<PersonId>)>)>;

    /// A machine of the test's own: its kernel, its network, and its
    /// door served on the pipes handed to it.
    pub(crate) struct Machine {
        _dir: tempfile::TempDir,
        kernel: Arc<Kernel>,
        pub(crate) paired: Paired,
        owner: PersonId,
        pub(crate) door: ToDoor,
    }

    pub(crate) async fn machine(owner: PersonId) -> Machine {
        let dir = tempfile::tempdir().unwrap();
        let paired = Paired::open(&dir.path().join("state"), owner).unwrap();
        let root = dir.path().join("kernel");
        let kernel = Kernel::builder(root.join("projects"), root.join("data"), owner)
            .machine(root.join("machine"))
            .module(NetworkModule::new(paired.clone(), 0))
            .open()
            .await
            .unwrap();
        let (door, pipes) = devices::pipes();
        let router = devices::router(kernel.clone(), paired.clone(), "test");
        tokio::spawn(async move { axum::serve(pipes, router).await });
        Machine {
            _dir: dir,
            kernel,
            paired,
            owner,
            door,
        }
    }

    impl Machine {
        pub(crate) async fn call(&self, method: &str, params: Value) -> Value {
            let person = Participant::Person(self.owner);
            let command = Some(banda_kernel::CommandId::new());
            (self.kernel.call(person, method, None, command, params))
                .await
                .unwrap()
        }

        /// The files of the moves that wait here.
        pub(crate) fn moves(&self) -> Vec<std::path::PathBuf> {
            let waiting = std::fs::read_dir(self._dir.path().join("kernel/data/moves"));
            let waiting = waiting.into_iter().flatten().flatten();
            waiting.map(|one| one.path()).collect()
        }

        /// Makes this machine, named arc, and `devbox` one network.
        pub(crate) async fn joins(&self, devbox: &Machine) {
            let admit = json!({ "host_key": self.paired.host_key_text(), "name": "arc" });
            let log = devbox.call("network.admit", admit).await;
            let joined = self.call("network.join", json!({ "entries": log })).await;
            let taken = json!({ "entries": joined["entries"] });
            devbox.call("network.take", taken).await;
        }

        /// This machine as another of the network sees it, with a door on
        /// the tailnet.
        fn member(&self) -> Member {
            Member {
                host_key: self.paired.host_key_text(),
                name: Some("devbox".to_owned()),
                here: false,
                added_at: 1,
                doors: vec!["https://devbox.example.ts.net".to_owned()],
                relay: None,
            }
        }
    }

    /// The engine's own hello, its door on the tailnet a pipe in memory
    /// to the other machine's door.
    pub(crate) struct InMemory(pub(crate) ToDoor);

    #[async_trait::async_trait]
    impl banda_network::Hello for InMemory {
        async fn tailnet(&self, _: &str) -> Option<Box<dyn Pipe>> {
            let (here, there) = tokio::io::duplex(1 << 16);
            self.0.send((Box::new(there), None)).await.ok()?;
            Some(Box::new(here))
        }

        async fn hello(
            &self,
            pipe: Box<dyn Pipe>,
            host_key: &str,
            coming: Coming,
        ) -> Result<Box<dyn Welcomed>, Option<Refusal>> {
            let lent = crate::hello::Lent;
            banda_network::Hello::hello(&lent, pipe, host_key, coming).await
        }
    }

    /// Two machines meet over a pipe in memory, by the network module's
    /// one go, as this machine: let in once they are one network, and the
    /// other answers what is brought for its Projects.
    #[tokio::test]
    async fn two_machines_of_one_network_meet_by_the_one_go_and_one_answers_for_its_projects() {
        let owner = PersonId::new();
        let (arc, devbox) = (machine(owner).await, machine(owner).await);
        arc.paired.goes_by(Arc::new(InMemory(devbox.door.clone())));
        let peers = Peers::new(arc.paired.clone(), arc.kernel.clone());
        let bring = Bring {
            to: ProjectId::new(),
            method: "agents.asked".to_owned(),
            command: None,
            carried: serde_json::from_value::<Carried>(json!({
                "from": ProjectId::new(),
                "author": banda_kernel::AgentId::new(),
            }))
            .unwrap(),
            params: json!({}),
        };
        // Not of one network yet: devbox's door lets arc's key in to
        // nothing, and no road is left after it.
        assert!(matches!(
            peers.at(&devbox.member(), &bring, 1).await,
            Came::Away
        ));

        arc.joins(&devbox).await;
        // One network: devbox proves its host key, lets arc in as the
        // machine it is, and says it has no such Project.
        assert!(matches!(
            peers.at(&devbox.member(), &bring, 1).await,
            Came::NotHere
        ));
    }
}
