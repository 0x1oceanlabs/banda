//! Another machine's engine, for the CLI: `banda pair <machine>` and `banda
//! --host <machine> …` (ADR 0124, decisions 1 and 6; ADR 0081, decision
//! 13). The CLI is a device there, by a key of its own, as a window is.
//!
//! - The machines are those of `hosts.toml`, the file the window reads,
//!   and ssh to them is the network module's (`banda_network::ssh`).
//! - `banda pair <machine>` pairs this device by its ssh login, which gives
//!   what the login already gives: it starts that machine's engine where
//!   none runs (`banda start` there), pairs this key (`banda devices add`),
//!   and keeps the host key the machine said, the device this one is and
//!   the door's port, in `cli-hosts.json` in the state.
//! - `banda --host <machine>` reaches that door through ssh (`ssh -W`, the
//!   door's bytes on its stdin and stdout, so no port opens here), and
//!   says hello as that device. The door must prove the host key kept; a
//!   machine that says another's host key is refused as it pairs, as this
//!   device has one key at every door, and a machine that named another's
//!   could carry its hello on to that door.
//!
//! The key is in `cli.key` in the state, readable by its owner alone. An
//! Agent's `banda` has neither: the fence hides the state, and `--host` is
//! refused under a pass.

use crate::client::{Client, Comes, Pass};
use crate::places::{BANDAS, Places, app_name, own};
use crate::{Failure, status};
use banda_kernel::{DeviceId, Refusal};
use banda_network::ssh::{Here, Install, Row, Sits, Unsaid};
use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use ring::rand::SystemRandom;
use ring::signature::{Ed25519KeyPair, KeyPair};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::BTreeMap;
use std::sync::OnceLock;

/// The machine `--host` names, for every command of this run.
static HOST: OnceLock<String> = OnceLock::new();

/// Says that this run's commands go to `machine`.
pub fn set(machine: String) {
    let _ = HOST.set(machine);
}

/// The machine this run's commands go to; none for this one.
pub fn named() -> Option<&'static str> {
    HOST.get().map(String::as_str)
}

/// What this device keeps of a machine it paired at.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct Kept {
    /// The host key it said over ssh, which its door must prove.
    pub host_key: String,
    /// The device this one is there.
    pub device: DeviceId,
    /// The port of its door on its loopback.
    pub door: u16,
}

fn invalid(words: impl Into<String>) -> Failure {
    Failure::Refused(Refusal::invalid(words))
}

impl From<Unsaid> for Failure {
    fn from(unsaid: Unsaid) -> Failure {
        match unsaid {
            Unsaid::Refused(refusal) => Failure::Refused(refusal),
            Unsaid::Broken(words) => Failure::Broken(words),
        }
    }
}

/// Machine `name` of this Banda's `hosts.toml`.
fn row(places: &Places, name: &str) -> Result<Row, Failure> {
    Row::of(&places.config, name).map_err(Failure::Refused)
}

/// What this engine starts an ssh of its own with, for the machines its
/// window brings (`network.bring`): the session's ssh agent, this machine's
/// hostname for what it is called there, and what Install puts there. Its
/// `install.sh` is of this build, and takes this Banda's own channel, so a
/// Banda puts Banda's engine there and never Banda Dev's; a checkout, which
/// has no engine of its own to install, Banda Dev's. A Banda on Windows
/// offers none yet (ADR 0090).
pub fn here(places: &Places) -> Here {
    let channel = match own().folder {
        "banda" => "stable",
        _ => "dev",
    };
    Here {
        install: cfg!(unix).then_some(Install {
            script: include_str!("../../scripts/install.sh"),
            channel,
            version: env!("BANDA_VERSION"),
        }),
        config: places.config.clone(),
        own: own(),
        every: &BANDAS,
        agent: crate::service::agent,
        name: sysinfo::System::host_name().unwrap_or_default(),
        relays: true,
    }
}

/// What `banda <words>` printed on `row`'s machine, over ssh.
async fn said(row: &Row, words: &str) -> Result<String, Failure> {
    Ok(row.said(own(), &BANDAS, words).await?)
}

/// This device's key, in `cli.key` in the state, made there on first use.
fn key(places: &Places) -> Result<Ed25519KeyPair, Failure> {
    let file = places.state.join("cli.key");
    let read = |bytes: &[u8]| Ed25519KeyPair::from_pkcs8(bytes).map_err(Failure::broken);
    if let Ok(bytes) = std::fs::read(&file) {
        return read(&bytes);
    }
    let made = Ed25519KeyPair::generate_pkcs8(&SystemRandom::new()).map_err(Failure::broken)?;
    banda_system::host::write_private(&file, made.as_ref()).map_err(Failure::broken)?;
    read(made.as_ref())
}

/// The machines this device paired at, by name.
fn kept(places: &Places) -> BTreeMap<String, Kept> {
    std::fs::read(places.state.join("cli-hosts.json"))
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

/// `kept` with `name` held to `now`; refused where another machine of
/// those kept said that host key first.
fn held(
    mut kept: BTreeMap<String, Kept>,
    name: &str,
    now: Kept,
) -> Result<BTreeMap<String, Kept>, Failure> {
    if let Some((other, _)) =
        (kept.iter()).find(|(other, one)| *other != name && one.host_key == now.host_key)
    {
        return Err(invalid(format!(
            "{name} says the host key that {other} proved: it is not paired. If {other} is this \
             machine under another name, remove one."
        )));
    }
    kept.insert(name.to_owned(), now);
    Ok(kept)
}

/// A name for this device there: this machine's, and that it is the CLI,
/// in what a command there carries.
async fn device_name(places: &Places) -> String {
    let machine = banda_machines::Machine::new(&places.config, banda_machines::found().await);
    let host = machine.named().borrow().name.clone();
    match &*banda_network::ssh::name_there(&host, 48) {
        "" => "banda CLI".to_owned(),
        host => format!("{host} CLI"),
    }
}

/// `banda pair <machine>`: pairs this device there by its ssh login, and
/// prints what it is there.
pub async fn pair(places: &Places, name: &str) -> Result<(), Failure> {
    if Pass::from_env()?.is_some() {
        return Err(Failure::Refused(Refusal::forbidden(
            "banda pair is the Person's: an Agent pairs no device.",
        )));
    }
    let row = row(places, name)?;
    // It starts the engine where none runs, and says how it runs.
    let running: status::Status = serde_json::from_str(&said(&row, "start").await?)
        .map_err(|_| Failure::broken(format!("banda on {name} said something unexpected.")))?;
    let (Some(door), Some(host_key)) = (running.door, running.host_key) else {
        return Err(Failure::broken(format!(
            "{} on {name} is older than its door: update it there.",
            app_name()
        )));
    };
    let key = key(places)?;
    let public = URL_SAFE_NO_PAD.encode(key.public_key().as_ref());
    let words = format!(
        "devices add --key {public} --name \"{}\" --kind cli",
        device_name(places).await
    );
    let added: serde_json::Value = serde_json::from_str(&said(&row, &words).await?)
        .map_err(|_| Failure::broken(format!("banda on {name} said something unexpected.")))?;
    let device: DeviceId = serde_json::from_value(added["ok"]["id"].clone())
        .map_err(|_| Failure::broken(format!("{name} did not pair this device.")))?;
    let now = Kept {
        host_key,
        device,
        door,
    };
    let all = held(kept(places), name, now.clone())?;
    let bytes = serde_json::to_vec_pretty(&all).map_err(Failure::broken)?;
    banda_system::host::write_private(&places.state.join("cli-hosts.json"), &bytes)
        .map_err(Failure::broken)?;
    crate::say!(
        "{}",
        json!({ "ok": { "machine": name, "device": now.device, "host_key": now.host_key } })
    );
    Ok(())
}

/// A client of `name`'s engine, at its door, as the device this one is
/// there.
pub async fn connect(places: &Places, name: &str) -> Result<Client, Failure> {
    if Pass::from_env()?.is_some() {
        return Err(Failure::Refused(Refusal::forbidden(
            "banda --host is the Person's: an Agent's banda acts on the machine it runs on.",
        )));
    }
    let row = row(places, name)?;
    let Some(kept) = kept(places).remove(name) else {
        return Err(invalid(format!(
            "This device is not paired on {name}. Pair it once: banda pair {name}"
        )));
    };
    let pipe = (row.door(kept.door, &Sits::Person)).map_err(Failure::Broken)?;
    let nowhere = format!(
        "{name}'s door does not answer through ssh: its Banda may be stopped. Start it there, \
         or pair again: banda pair {name}"
    );
    let key = key(places)?;
    let sign = |said: &[u8]| key.sign(said).as_ref().to_vec();
    Client::at_door(pipe, &kept, &sign, &nowhere, Comes::Hand).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_machine_that_says_another_s_host_key_is_not_paired() {
        let one = |key: &str| Kept {
            host_key: key.to_owned(),
            device: DeviceId::new(),
            door: 22_633,
        };
        let kept = held(BTreeMap::new(), "arc", one("A")).ok().unwrap();
        // Paired again, it is held to what it says now.
        let kept = held(kept, "arc", one("B")).ok().unwrap();
        assert_eq!(kept["arc"].host_key, "B");
        assert!(matches!(
            held(kept.clone(), "devbox", one("B")),
            Err(Failure::Refused(_))
        ));
        assert_eq!(held(kept, "devbox", one("C")).ok().unwrap().len(), 2);
    }
}
