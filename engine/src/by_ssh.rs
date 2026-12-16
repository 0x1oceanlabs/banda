//! `banda by-ssh`: the machines of `hosts.toml` brought by this machine's
//! ssh for a window whose engine is older than `network.bring` (#3380). An
//! update replaces the window at once, and the engine as it next restarts:
//! in between, the window's main runs this, the program that engine
//! restarts into, as one child for all its machines.
//!
//! It is the engine's own `network.bring`, with nothing of the engine's
//! record: what it keeps, it keeps in the folder `kept`, which main made
//! for it and which goes with it. It reads a line of JSON for each ask, `{"id", "bring"}`, and for
//! each one nobody hears any more, `{"id"}`; it prints one for each word of
//! a machine, `{"id", "held"}`, and one as it brings it no more,
//! `{"id", "refused"}`. It ends as its stdin does.

use crate::client::Pass;
use crate::places::Places;
use crate::{Failure, hello, there};
use banda_kernel::{PersonId, Refusal};
use banda_network::ssh::Here;
use banda_network::{Bring, Paired};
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
    /// None where that ask is heard no more.
    bring: Option<Bring>,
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
    let mut brings = HashMap::new();
    loop {
        tokio::select! {
            line = asks.next_line() => {
                let Some(line) = line.map_err(Failure::broken)? else {
                    return Ok(());
                };
                // What it sent has a key's seed: none of it is said.
                let Asked { id, bring } = serde_json::from_str(&line).map_err(|_| {
                    Failure::broken("banda by-ssh was asked something unexpected.")
                })?;
                match bring {
                    Some(bring) => {
                        let one = tokio::spawn(brought(paired.clone(), id, bring, tells.clone()));
                        brings.insert(id, Ends(one));
                    }
                    None => drop(brings.remove(&id)),
                }
            }
            Some(said) = told.recv() => {
                // Not `say!`, which ends the program here and now: the ssh
                // of each bring ends with this function.
                crate::said::told(said).map_err(Failure::broken)?;
            }
        }
    }
}

/// A bring on its way, which ends as it drops.
struct Ends(tokio::task::JoinHandle<()>);

impl Drop for Ends {
    fn drop(&mut self) {
        self.0.abort();
    }
}

/// Says each word of the machine `bring` names to `tells`, as `id`'s.
async fn brought(paired: Paired, id: u64, bring: Bring, tells: mpsc::Sender<Value>) {
    match paired.bring_for(bring) {
        Ok(mut held) => {
            while let Some(held) = held.recv().await {
                let _ = tells.send(json!({ "id": id, "held": held })).await;
            }
        }
        Err(refusal) => {
            let _ = tells.send(json!({ "id": id, "refused": refusal })).await;
        }
    }
}
