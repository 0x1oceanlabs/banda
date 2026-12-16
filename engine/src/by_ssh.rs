//! `banda by-ssh`: the machines of `hosts.toml` brought by this machine's
//! ssh for a window whose engine is older than `network.bring` (#3380). An
//! update replaces the window at once, and the engine as it next restarts:
//! in between, the window's main runs this, the program that engine
//! restarts into, as one child for all its machines.
//!
//! It is the engine's own `network.bring` and what else the Person asks of
//! a machine by ssh ([`Ask`]), with nothing of the engine's record: what it
//! keeps, it keeps in the folder `kept`, which main made for it and which
//! goes with it. It reads a line of JSON for each ask, `{"id", "method",
//! "params"}`, and for each one nobody hears any more, `{"id"}`; it prints
//! one for each thing said to it, `{"id", "said"}`, and one as it is over,
//! `{"id", "refused"}` or `{"id", "ended": true}`. It ends as its stdin
//! does.

use crate::client::Pass;
use crate::places::Places;
use crate::{Failure, hello, there};
use banda_kernel::{PersonId, Refusal, Stream};
use banda_network::ssh::Here;
use banda_network::{Bring, InstallAt, OpenPort, Paired, StopThere, TrySsh};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::sync::mpsc;

/// What the window's main asks, a line each.
#[derive(Deserialize)]
struct Asked {
    id: u64,
    /// An [`Ask`]; nothing where that ask is heard no more.
    #[serde(flatten)]
    ask: serde_json::Map<String, Value>,
}

/// The engine's methods that start this machine's ssh at the Person's
/// gesture, each by the name `network` has it by; but an Install is heard by the ask that
/// begins it, as this child ends with the last of them.
#[derive(Deserialize)]
#[serde(tag = "method", content = "params", rename_all = "snake_case")]
enum Ask {
    Bring(Bring),
    TrySsh(TrySsh),
    Install(InstallAt),
    CancelInstall(InstallAt),
    StopThere(StopThere),
    OpenPort(OpenPort),
}

/// What an ask is answered with: one thing, or more until it ends.
enum Answer {
    One(Value),
    Many(Stream),
}

pub async fn run(places: &Places, kept: &Path) -> Result<(), Failure> {
    if Pass::from_env()?.is_some() {
        return Err(Failure::Refused(Refusal::forbidden(
            "banda by-ssh is the window's: an Agent has Banda start no ssh.",
        )));
    }
    let paired = Paired::open(kept, PersonId::new()).map_err(Failure::broken)?;
    paired.goes_by(Arc::new(hello::Lent));
    // That engine holds the window's other machines through their relays.
    paired.by_ssh(Here {
        relays: false,
        ..there::here(places)
    });

    let mut asks = BufReader::new(tokio::io::stdin()).lines();
    let (tells, mut told) = mpsc::channel::<Value>(32);
    let mut asked = HashMap::new();
    loop {
        tokio::select! {
            line = asks.next_line() => {
                let Some(line) = line.map_err(Failure::broken)? else {
                    return Ok(());
                };
                // What it sent has a key's seed: none of it is said.
                let Asked { id, ask } = serde_json::from_str(&line).map_err(|_| {
                    Failure::broken("banda by-ssh was asked something unexpected.")
                })?;
                if ask.is_empty() {
                    drop(asked.remove(&id));
                    continue;
                }
                let ask = serde_json::from_value(Value::Object(ask));
                let one = tokio::spawn(answered(paired.clone(), id, ask, tells.clone()));
                asked.insert(id, Ends(one));
            }
            Some(said) = told.recv() => {
                // Not `say!`, which ends the program here and now: the ssh
                // of each ask ends with this function.
                crate::said::told(said).map_err(Failure::broken)?;
            }
        }
    }
}

/// An ask on its way, which ends as it drops.
struct Ends(tokio::task::JoinHandle<()>);

impl Drop for Ends {
    fn drop(&mut self) {
        self.0.abort();
    }
}

/// Says what `ask` comes to to `tells`, as `id`'s.
async fn answered(
    paired: Paired,
    id: u64,
    ask: serde_json::Result<Ask>,
    tells: mpsc::Sender<Value>,
) {
    let says = async |said: Value| {
        let _ = tells.send(json!({ "id": id, "said": said })).await;
    };
    let over = match comes_to(&paired, ask).await {
        Ok(Answer::One(said)) => {
            says(said).await;
            json!({ "id": id, "ended": true })
        }
        Ok(Answer::Many(mut all)) => {
            while let Some(said) = all.recv().await {
                says(said).await;
            }
            json!({ "id": id, "ended": true })
        }
        Err(refusal) => json!({ "id": id, "refused": refusal }),
    };
    let _ = tells.send(over).await;
}

async fn comes_to(paired: &Paired, ask: serde_json::Result<Ask>) -> Result<Answer, Refusal> {
    let ask = ask.map_err(|_| Refusal::invalid("banda by-ssh does not read what it was asked."))?;
    let one = |said| Ok(Answer::One(said));
    match ask {
        Ask::Bring(bring) => paired.bring_for(bring).map(Answer::Many),
        Ask::TrySsh(at) => one(json!(paired.try_ssh(at).await?)),
        Ask::Install(at) => {
            paired.install(at.clone())?;
            paired.installing(at).map(Answer::Many)
        }
        Ask::CancelInstall(at) => one(json!(paired.cancel_install(&at))),
        Ask::StopThere(ask) => one(json!(paired.stop_there(ask).await?)),
        Ask::OpenPort(ask) => paired.open_port(ask).map(Answer::Many),
    }
}
