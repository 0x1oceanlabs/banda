//! Another machine's engine, for the CLI: `banda pair <machine>` and `banda
//! --host <machine> …` (ADR 0124, decisions 1 and 6; ADR 0081, decision
//! 13). The CLI is a device there, by a key of its own, as a window is.
//!
//! - The CLI is a device of this machine too, the Person's `banda` CLI
//!   (`network.add`, kind `cli`, from no page), and this machine's engine
//!   goes to the others for it as it goes for the window (#3380): it keeps
//!   the one record of each machine, and judges its host key alone.
//! - `banda pair <machine>` is `network.bring` of that row of `hosts.toml`
//!   by the CLI's key, heard until it is live there: this machine's engine
//!   starts Banda there by ssh where none runs, pairs the CLI by the ssh
//!   login, and keeps the host key the machine said and the device the CLI
//!   is there.
//! - `banda --host <machine>` is the same `network.bring`, which starts
//!   nothing that stopped there: the engine holds the CLI there, door
//!   first, then the relay, then ssh, and says where the door is reached
//!   from here. The CLI says hello there as that device, and the door must
//!   prove the host key the engine kept.
//! - `banda project move <project> --to <machine>` moves a Project there
//!   (#3584): that machine expects this one for the move
//!   (`network.expect`), and this machine's engine carries it there
//!   (`projects.move_to`), as the window's move asks.
//!
//! What a `banda` from before kept of each machine, in `cli-hosts.json`,
//! is read once and handed to the engine (`moved`), and written no more.
//!
//! The key is in `cli.key` in the state, readable by its owner alone. An
//! Agent's `banda` has neither: the fence hides the state, and `pair`,
//! `--host` and `network.bring` are refused under a pass.

use crate::client::{Client, Comes, Pass, Pipe};
use crate::places::{BANDAS, Places, app_name, own};
use crate::{Failure, status};
use banda_agents::moving::There;
use banda_kernel::api::EngineFrame;
use banda_kernel::{CommandId, DeviceId, ProjectId, Refusal};
use banda_network::ssh::{Here, Install, Row, Sits};
use banda_network::{Expected, Reach};
use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use ring::rand::SystemRandom;
use ring::signature::{Ed25519KeyPair, KeyPair};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::sync::OnceLock;
use std::time::Duration;

/// What a `banda` from before #3380 kept of each machine it paired at:
/// read once, and written no more.
const CLI_HOSTS: &str = "cli-hosts.json";

/// How long `banda pair` waits to be live there: Banda may start there
/// first.
const PAIRING: Duration = Duration::from_secs(120);

/// How long `banda --host` and a move wait to be live there.
const REACHING: Duration = Duration::from_secs(30);

/// How long a word that the machine is away stands before it is the
/// answer: the engine may be on its way by another road.
const AWAY_STANDS: Duration = Duration::from_secs(5);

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

/// What a device keeps of a machine it comes to at the door.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Kept {
    /// The host key it said, which its door must prove.
    pub host_key: String,
    /// The device this one is there.
    pub device: DeviceId,
}

/// What a `banda` from before #3380 kept of each machine it paired at, in
/// `cli-hosts.json`.
#[derive(Deserialize)]
struct Was {
    host_key: String,
    device: DeviceId,
    /// The port of its door on its loopback, reached by ssh's `-W`.
    door: u16,
}

fn invalid(words: impl Into<String>) -> Failure {
    Failure::Refused(Refusal::invalid(words))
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

/// This device's key, in `cli.key` in the state, made there on first use,
/// and its seed, which this machine's engine holds it there by. One that
/// does not read is refused, and never made again: it is this device's
/// at every machine it was paired at.
fn key(places: &Places) -> Result<(Ed25519KeyPair, String), Failure> {
    let file = places.state.join("cli.key");
    let bytes = match std::fs::read(&file) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            let made =
                Ed25519KeyPair::generate_pkcs8(&SystemRandom::new()).map_err(Failure::broken)?;
            banda_system::host::write_private(&file, made.as_ref()).map_err(Failure::broken)?;
            made.as_ref().to_vec()
        }
        Err(error) => return Err(Failure::broken(error)),
    };
    let unread = || Failure::broken("cli.key holds no key this banda reads.");
    let key = Ed25519KeyPair::from_pkcs8(&bytes).map_err(|_| unread())?;
    let seed = banda_network::host::seed_of(&bytes).ok_or_else(unread)?;
    Ok((key, URL_SAFE_NO_PAD.encode(seed)))
}

/// A name for this device: this machine's, and that it is the CLI.
async fn device_name(places: &Places) -> String {
    banda_network::ssh::cli_name(&status::named_here(places).await.name)
}

/// This machine's engine, as the owner, and this program a device of it:
/// the Person's `banda` CLI, by its own key (#3380).
struct AsCli {
    engine: Client,
    key: Ed25519KeyPair,
    seed: String,
}

/// This machine's engine, with this CLI paired there once, and what
/// `cli-hosts.json` kept handed to it once. None where that engine is
/// older than this banda, or says no version: one from before #3380's CLI
/// brings no machine for it, so it is asked nothing, and pairs nothing.
async fn as_cli(places: &Places) -> Result<Option<AsCli>, Failure> {
    let mut engine = crate::control::connect(places).await?;
    if engine.is_older() {
        return Ok(None);
    }
    let (key, seed) = key(places)?;
    let public = URL_SAFE_NO_PAD.encode(key.public_key().as_ref());
    crate::devices::pair_cli(&mut engine, &public, device_name(places)).await?;
    let mut cli = AsCli { engine, key, seed };
    if !moved(places, &mut cli).await? {
        return Ok(None);
    }
    Ok(Some(cli))
}

/// Whether `refusal` of the call `network.bring` itself, never a word of
/// its hold, is an engine's that has no such method.
fn older(refusal: &Refusal) -> bool {
    crate::methods::lacks(refusal, "network.bring")
}

/// What the CLI says where this machine's engine is from before #3380's
/// CLI, and so did `done`.
fn older_engine(done: &str) -> Failure {
    let app = app_name();
    Failure::Refused(Refusal::conflict(format!(
        "{app} on this machine is older than this banda and cannot connect a machine for it \
         yet. Restart {app} to update it, then run this again. {done}"
    )))
}

/// What a `banda` from before #3380 kept of each machine it paired at, by
/// name: read only, for the move to this machine's engine and for an
/// engine from before it.
fn was(places: &Places) -> BTreeMap<String, Was> {
    std::fs::read(places.state.join(CLI_HOSTS))
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

/// Hands what `cli-hosts.json` kept to this machine's engine, once: each
/// machine whose row `hosts.toml` still has is brought as it was paired,
/// so no ssh asks to pair this CLI again where its door answers.
/// `cli-hosts.moved` says it was done, and the file stays as it was, for a
/// Banda from before to find, once the engine took or refused each; a
/// row `hosts.toml` has no more is none to take. A machine the engine
/// refuses is paired again as `banda pair` asks. False where the engine
/// has no `network.bring`: it is asked again later.
async fn moved(places: &Places, cli: &mut AsCli) -> Result<bool, Failure> {
    let done = places.state.join("cli-hosts.moved");
    if done.exists() || !places.state.join(CLI_HOSTS).exists() {
        return Ok(true);
    }
    for (name, kept) in was(places) {
        if row(places, &name).is_err() {
            continue;
        }
        let was = json!({ "host_key": kept.host_key, "device": kept.device });
        let ask = json!({ "name": name, "seed": cli.seed, "was": was });
        let id = cli.engine.stream_with("network.bring", ask).await?;
        // Taken once it is answered; nothing is held there for it.
        match cli.engine.answered(id).await {
            Ok(_) => cli.engine.unsubscribe(id).await?,
            Err(Failure::Refused(refusal)) if older(&refusal) => return Ok(false),
            Err(Failure::Refused(_)) => {}
            Err(failure) => return Err(failure),
        }
    }
    banda_system::host::write_private(&done, b"").map_err(Failure::broken)?;
    Ok(true)
}

impl AsCli {
    /// Brings machine `name` for this device (`network.bring`), its Banda
    /// started where `start`, and waits until the device is live there,
    /// `within` at most: refused where its door refused it, or where it is
    /// away a while: its hold's stream, what its door must prove, and
    /// where it is reached from here. None where this machine's engine has
    /// no `network.bring`. The engine holds it there while it is heard.
    async fn bring(
        &mut self,
        name: &str,
        start: bool,
        within: Duration,
    ) -> Result<Option<(u64, Kept, String)>, Failure> {
        let ask = json!({ "name": name, "seed": self.seed, "start": start });
        let id = self.engine.stream_with("network.bring", ask).await?;
        let deadline = tokio::time::Instant::now() + within;
        let (mut until, mut away, mut signs_in) = (deadline, None, None);
        loop {
            let Ok(heard) = tokio::time::timeout_at(until, self.engine.heard()).await else {
                let why = away.unwrap_or_else(|| "it did not answer in time".to_owned());
                return Err(Failure::Away(format!("{name}: {why}.")));
            };
            let held = match heard? {
                EngineFrame::Result {
                    id: of,
                    error: Some(refusal),
                    ..
                } if of == id => {
                    return match older(&refusal) {
                        true => Ok(None),
                        false => Err(Failure::Refused(refusal)),
                    };
                }
                EngineFrame::Piece { stream, data } if stream == id => data,
                EngineFrame::Ended { stream } if stream == id => {
                    return Err(Failure::Away(format!("{name} is held there no more.")));
                }
                _ => continue,
            };
            let link = held["sign_in"].as_str().map(str::to_owned);
            if let Some(at) = link.as_deref().filter(|_| link != signs_in) {
                // What ssh waits on, while the Person can still give it.
                crate::said::aside(format!("{name}: ssh waits for you to sign in at {at}"));
                signs_in = link;
            }
            match serde_json::from_value(held["reach"].clone()) {
                Ok(Reach::Live { .. }) => {
                    let live = (held["host_key"].as_str(), held["address"].as_str());
                    let device = serde_json::from_value(held["device"].clone()).ok();
                    if let ((Some(host_key), Some(address)), Some(device)) = (live, device) {
                        let host_key = host_key.to_owned();
                        let kept = Kept { host_key, device };
                        return Ok(Some((id, kept, address.to_owned())));
                    }
                }
                Ok(Reach::Refused { code, why }) => {
                    let refused = Refusal::new(code, format!("{name}: {why}."));
                    return Err(Failure::Refused(refused));
                }
                Ok(Reach::Away { .. }) if held["stopped"] == true => {
                    return Err(Failure::Refused(Refusal::conflict(format!(
                        "{} is stopped on {name}. Run `banda pair {name}` to start it again.",
                        app_name()
                    ))));
                }
                Ok(Reach::Away { why }) if away.is_none() => {
                    until = deadline.min(tokio::time::Instant::now() + AWAY_STANDS);
                    away = Some(why);
                }
                Ok(Reach::Away { why }) => away = Some(why),
                // Away was a moment's word: the whole wait stands again.
                _ => (until, away) = (deadline, None),
            }
        }
    }
}

/// `banda pair <machine>`: pairs this device there by this machine's ssh
/// login, Banda started there where none runs, and prints what it is
/// there.
pub async fn pair(places: &Places, name: &str) -> Result<(), Failure> {
    if Pass::from_env()?.is_some() {
        return Err(Failure::Refused(Refusal::forbidden(
            "banda pair is the Person's: an Agent pairs no device.",
        )));
    }
    row(places, name)?;
    let older = || older_engine("Nothing was paired.");
    let mut cli = as_cli(places).await?.ok_or_else(older)?;
    let Some((_, kept, _)) = cli.bring(name, true, PAIRING).await? else {
        return Err(older());
    };
    crate::say!(
        "{}",
        json!({ "ok": { "machine": name, "device": kept.device, "host_key": kept.host_key } })
    );
    Ok(())
}

/// What `banda project move` is asked.
#[derive(clap::Args)]
pub struct Moving {
    /// The Project, as `banda call projects.list` lists them.
    project: ProjectId,
    /// The machine it goes to, by its name in hosts.toml.
    #[arg(long)]
    to: String,
    /// Where its folder goes there: absolute, or from ~ there.
    #[arg(long)]
    folder: String,
    /// Only says what a move would do now, and moves nothing.
    #[arg(long)]
    check: bool,
}

/// `banda project move`: moves `project` to the machine `to` of
/// `hosts.toml`, its folder to `folder` there; with `check`, only says
/// what a move would do now. A move checks first, then that machine
/// expects this one for it, for a day at most, and this machine's engine
/// carries the Project there, sealed to its key alone; it prints what
/// `projects.move_to` says.
pub async fn move_project(
    places: &Places,
    Moving {
        project,
        to,
        folder,
        check,
    }: Moving,
) -> Result<(), Failure> {
    let to = to.as_str();
    if Pass::from_env()?.is_some() {
        return Err(Failure::Refused(Refusal::forbidden(
            "Only the Person moves a Project to another machine: an Agent's banda acts on the \
             machine it runs on.",
        )));
    }
    if !folder.starts_with(['/', '~']) {
        return Err(invalid(format!(
            "Say where its folder goes on {to} whole: absolute, or from ~ there, quoted so this \
             shell keeps it: --folder '~/code/app'."
        )));
    }
    // It answers at its door, by the host key this machine's engine kept
    // of it.
    let (mut there, host_key) = reached(places, to).await?;
    let mut here = Client::connect(places).await?;
    let move_to = |check: bool, host_key: Value, seal: Value, door: Value| {
        json!({
            "project": project, "to": host_key, "name": to, "seal": seal, "door": door,
            "folder": folder, "check": check,
        })
    };
    // A check reads neither the seal nor the door, so it asks nothing
    // there, and leaves nothing expected.
    let checking = move_to(true, json!(host_key), json!(""), json!({}));
    let checked = here
        .call("projects.move_to", None, CommandId::new(), checking)
        .await?;
    if check {
        crate::say!("{}", json!({ "ok": checked }));
        return Ok(());
    }
    if let Some(held) = checked["held"].as_array().filter(|held| !held.is_empty()) {
        let held: Vec<&str> = held.iter().filter_map(Value::as_str).collect();
        return Err(Failure::Refused(Refusal::conflict(held.join(" "))));
    }
    let Some(key) = places.running()?.host_key else {
        return Err(Failure::broken("This engine says no host key: update it."));
    };
    let name = banda_network::ssh::name_there(&status::named_here(places).await.name, 64);
    let expect = json!({
        "key": key, "name": if name.is_empty() { app_name() } else { &name },
        "project": project, "moves": true,
    });
    let expected = there
        .call("network.expect", None, CommandId::new(), expect)
        .await?;
    drop(there);
    let expected: Expected = serde_json::from_value(expected).map_err(Failure::broken)?;
    let Some(seal) = expected.seal else {
        return Err(Failure::Refused(Refusal::conflict(format!(
            "{to} says no seal key, which a Project's move is sealed to: update {} there. \
             Nothing was moved.",
            app_name()
        ))));
    };
    // The road to it, as a Task's move goes there: its name here is the
    // one `hosts.toml` has it under.
    let door = There {
        machine: to.to_owned(),
        host: None,
        host_key: expected.host_key.clone(),
        device: expected.guest.id,
        project,
        doors: expected.doors,
        port: expected.port,
    };
    let door = serde_json::to_value(door).map_err(Failure::broken)?;
    let moving = move_to(false, json!(expected.host_key), json!(seal), door);
    let moved = here
        .call("projects.move_to", None, CommandId::new(), moving)
        .await?;
    crate::say!("{}", json!({ "ok": moved }));
    Ok(())
}

/// A client of `name`'s engine, at its door, as the device this one is
/// there.
pub async fn connect(places: &Places, name: &str) -> Result<Client, Failure> {
    reached(places, name).await.map(|(client, _)| client)
}

/// [`connect`], and the host key its door proved.
async fn reached(places: &Places, name: &str) -> Result<(Client, String), Failure> {
    if Pass::from_env()?.is_some() {
        return Err(Failure::Refused(Refusal::forbidden(
            "banda --host is the Person's: an Agent's banda acts on the machine it runs on.",
        )));
    }
    let row = row(places, name)?;
    let Some(mut cli) = as_cli(places).await? else {
        return by_ssh_as_before(places, name, &row).await;
    };
    // The whole reach, its door's answer too, within one bound.
    let until = tokio::time::Instant::now() + REACHING;
    let Some((holds, kept, address)) = cli.bring(name, false, REACHING).await? else {
        return by_ssh_as_before(places, name, &row).await;
    };
    let nowhere = format!("{name}'s door does not answer: its Banda may be stopped there.");
    let key = &cli.key;
    let sign = |said: &[u8]| key.sign(said).as_ref().to_vec();
    let at_door = async {
        let pipe = pipe_at(&address).await;
        let pipe = pipe.ok_or_else(|| Failure::Away(nowhere.clone()))?;
        Client::at_door(pipe, &kept, &sign, &nowhere, Comes::Hand).await
    };
    let at_door = tokio::time::timeout_at(until, at_door).await;
    let client = at_door.unwrap_or_else(|_| Err(Failure::Away(nowhere.clone())))?;
    // The engine holds this device there while it is heard: as long as
    // this program runs. Where the hold moves, as from the relay or ssh to
    // the door once it answers, the road this session went by is let go
    // of, and the Person reads why it broke off.
    let AsCli { mut engine, .. } = cli;
    let name = name.to_owned();
    tokio::spawn(async move {
        let mut told = false;
        while let Ok(heard) = engine.heard().await {
            if let EngineFrame::Piece { stream, data } = heard
                && stream == holds
                && !told
                && let Some(words) = moved_off(&name, &address, &data)
            {
                crate::said::aside(words);
                told = true;
            }
        }
    });
    Ok((client, kept.host_key))
}

/// The door of `name`, of `row`, through ssh (`-W`), as a `banda` from
/// before #3380 paired this device there, while this machine's engine is
/// from before it and holds none for the CLI.
async fn by_ssh_as_before(
    places: &Places,
    name: &str,
    row: &Row,
) -> Result<(Client, String), Failure> {
    let Some(was) = was(places).remove(name) else {
        return Err(older_engine("Nothing was asked there."));
    };
    let (key, _) = key(places)?;
    let pipe = (row.door(was.door, &Sits::Person)).map_err(Failure::Broken)?;
    let kept = Kept {
        host_key: was.host_key,
        device: was.device,
    };
    let nowhere = format!("{name}'s door does not answer through ssh: its Banda may be stopped.");
    let sign = |said: &[u8]| key.sign(said).as_ref().to_vec();
    let client = Client::at_door(pipe, &kept, &sign, &nowhere, Comes::Hand).await?;
    Ok((client, kept.host_key))
}

/// What the CLI says where its hold of `name`, whose session it came
/// through at `address`, now says `held`: none while it is live there
/// still; else that the connection changed, and what was asked there was
/// cut off.
fn moved_off(name: &str, address: &str, held: &Value) -> Option<String> {
    let live = matches!(
        serde_json::from_value(held["reach"].clone()),
        Ok(Reach::Live { .. })
    );
    (!live || held["address"].as_str() != Some(address)).then(|| {
        format!(
            "{name}: the connection to it changed while a command was still running there, so \
             that command was cut off. Run it again."
        )
    })
}

/// A connection to the door at `address`, as the engine said it: its door
/// on the tailnet, by TLS, or this machine's loopback, where the relay or
/// ssh carries it.
async fn pipe_at(address: &str) -> Option<Box<dyn Pipe>> {
    let (scheme, rest) = address.split_once("://")?;
    let at = rest.strip_suffix("/ws")?;
    match scheme {
        "wss" => crate::reach::tailnet(&format!("https://{at}")).await,
        "ws" if at.starts_with("127.0.0.1:") => crate::client::loopback(at).await.ok(),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_command_is_told_it_was_cut_off_only_as_its_hold_leaves_its_road() {
        let at = "ws://127.0.0.1:4000/ws";
        let held =
            |reach: Reach, address: Option<&str>| json!({ "reach": reach, "address": address });
        let live = || Reach::Live {
            road: banda_network::Road::Relay,
        };
        assert_eq!(moved_off("arc", at, &held(live(), Some(at))), None);
        let away = Reach::Away {
            why: "it stopped answering".to_owned(),
        };
        let door = held(live(), Some("wss://arc.example.ts.net/ws"));
        for moved in [door, held(away, None), held(Reach::Connecting, None)] {
            let words = moved_off("arc", at, &moved).unwrap();
            assert!(
                words.starts_with("arc: the connection to it changed"),
                "{words}"
            );
        }
    }

    #[tokio::test]
    async fn a_door_is_reached_only_where_the_engine_says_one_is() {
        for address in [
            "",
            "http://arc.example.ts.net/ws",
            "ws://arc.example.ts.net:443/ws",
            "wss://arc.example.ts.net",
            "ws://127.0.0.1:1/other",
        ] {
            assert!(pipe_at(address).await.is_none(), "{address}");
        }
    }
}
