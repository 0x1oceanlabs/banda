//! The engine's one go to another machine (#3045): its doors on the
//! tailnet first, then its relay, then, for a move or a row of
//! `hosts.toml` (`bringing.rs`), this machine's own ssh (`ssh.rs`,
//! #3380), over the hello the engine lends
//! ([`Hello`]), as this crate speaks no client.
//!
//! A device goes by its key, as the window's page would, with the app's
//! origin (PR 3b). This machine goes by its host key, to the machines of
//! its network or a Task's move, and keeps no state (PR 3b-2). One state
//! is kept for each device at each machine, by the device's key and the
//! machine's host key: whoever asks for that device reads the same.
//!
//! Only the door's own answer to a proved hello makes a device `refused`
//! there: a goodbye `revoked`, signed by its host key over the hello it
//! answers. Any other refusal of its, as `forbidden` for a Person who is
//! no member there yet, may pass, and waits as an away does. A relay that refuses,
//! a connection closed with `GONE`, a road with no answer, or a door that
//! does not prove its key make it `away`, as none of them is that
//! machine's word.
//!
//! A refused device is dialled there no more until the Person asks again
//! (`retry`): no timer here knocks at a door that refused the key. One
//! away is dialled again only after a wait that doubles from one second
//! to ten, however often it is asked.

use crate::dialled::{Dial, Dialled, Seed, Signer};
pub(crate) use crate::reaches::{At, Attempt, Reaches};
pub use crate::reaches::{HELD_LONG, WAITS_FIRST, WAITS_MOST};
use crate::road::Road;
use crate::ssh::BySsh;
use crate::{Machine, Paired, door_at};
use async_trait::async_trait;
use banda_kernel::devices::{Devices, Pipe};
use banda_kernel::{Call, Code, DeviceId, Refusal};
use banda_kernel::{Stream, watching_as};
use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
pub(crate) use iroh::PublicKey;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::watch;
use tokio::time::{Instant, timeout};
use ts_rs::TS;

/// Where this device stands at another machine, as the engine's last go
/// there found it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(tag = "state", rename_all = "snake_case")]
#[ts(export, export_to = "network/")]
pub enum Reach {
    /// A go is on its way there now.
    Connecting,
    /// Its door said welcome, by this road.
    Live {
        #[serde(flatten)]
        #[ts(flatten)]
        road: Road,
    },
    /// No road answered with that machine's own word, and why.
    Away { why: String },
    /// Its door refused this device, in its own words: dialled no more
    /// until the Person asks again.
    Refused { code: Code, why: String },
}

/// One step of a go, said as it happens, as a ping hears it: a road tried,
/// and how it ended, in the milliseconds since it was tried; then where
/// the go left this device there.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(tag = "step", rename_all = "snake_case")]
#[ts(export, export_to = "network/")]
pub enum Step {
    /// A road is tried: its door on the tailnet at that address, or its
    /// key at that relay.
    Trying {
        #[serde(flatten)]
        #[ts(flatten)]
        road: Road,
        by: String,
    },
    /// Its door said welcome by it.
    Welcome {
        #[serde(flatten)]
        #[ts(flatten)]
        road: Road,
        #[ts(type = "number")]
        ms: u64,
    },
    /// Its door refused, in its own words.
    Refused {
        #[serde(flatten)]
        #[ts(flatten)]
        road: Road,
        code: Code,
        why: String,
        #[ts(type = "number")]
        ms: u64,
    },
    /// No answer of that machine's own came by it, and why.
    Unanswered {
        #[serde(flatten)]
        #[ts(flatten)]
        road: Road,
        why: String,
        #[ts(type = "number")]
        ms: u64,
    },
    /// The go ended: where it left the one that went.
    Ended { reach: Reach },
}

/// The doors of other machines, which the engine says hello at: the one
/// hello this crate is lent, as it speaks no client.
#[async_trait]
pub trait Hello: Send + Sync {
    /// A pipe to the door on the tailnet at `door`'s address, by TLS;
    /// none where it does not take a connection.
    async fn tailnet(&self, door: &str) -> Option<Box<dyn Pipe>>;

    /// A pipe to what listens `at` on this machine's loopback, as a line to
    /// a door does (`ssh::Line`); none where it takes no connection, or
    /// this goes by no line.
    async fn line(&self, at: &str) -> Option<Box<dyn Pipe>> {
        let _ = at;
        None
    }

    /// The door of the machine of `host_key`, over `pipe`, after it said
    /// welcome to `coming`'s hello: or the door's own refusal, said after
    /// it proved `host_key` and signed by it; or none where no such answer
    /// came, as from a door that did not prove that key. It takes as long
    /// as that door does: the go bounds it, by its road.
    async fn hello(
        &self,
        pipe: Box<dyn Pipe>,
        host_key: &str,
        coming: Coming,
    ) -> Result<Box<dyn Welcomed>, Option<Refusal>>;
}

/// Who comes to a door, and how its hello says it.
pub struct Coming {
    /// The device it comes as there.
    pub device: DeviceId,
    /// Signs its hello by that device's key.
    pub sign: Signer,
    /// Who says hello there, and so how.
    pub comes: ComesAs,
}

/// Who comes to a door.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ComesAs {
    /// The window's page: with the app's origin, which the door holds a
    /// device paired from a page to, and a parameter a method does not
    /// take refused.
    Page,
    /// The Person's `banda` CLI: as the page, from no origin (#3380).
    Cli,
    /// This machine, by its host key, to the machines of its network.
    Machine,
}

/// A door that said welcome: what its methods answer there. The engine
/// that lent the hello takes its own session back from it, as `Any`.
#[async_trait]
pub trait Welcomed: std::any::Any + Send {
    /// What `method` answers there, or its refusal, or none where it did
    /// not answer.
    async fn ask(&mut self, method: &str, params: Value) -> Result<Value, Option<Refusal>>;

    /// Whether the door still answers on this session: its `pong` to a
    /// `ping` within `within`. The ping is sent whole first, so one
    /// answered late leaves the session whole.
    async fn ping(&mut self, within: Duration) -> Pinged;

    /// A goodbye signed by this door over the hello of this live
    /// session. Either an ask or a ping can be reading when it comes.
    fn revoked(&self) -> Option<Refusal> {
        None
    }
}

/// How a session answered a ping.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pinged {
    Answered,
    /// No `pong` came in time.
    Silent,
    /// The session ended.
    Closed,
}

/// A machine a device reaches, and where its last go left it there: none
/// before a go of its own (`network.machines`).
#[derive(Clone, Debug, PartialEq, Serialize, JsonSchema, TS)]
#[ts(export, export_to = "network/")]
pub struct Reached {
    #[serde(flatten)]
    #[ts(flatten)]
    pub machine: Machine,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub reach: Option<Reach>,
}

impl crate::NetworkModule {
    /// Dials the machine of `host_key` (`network.dial`): through a relay
    /// it names, the port as before; with none, the device of the seed's
    /// key goes there by its record's roads. A device that calls goes as
    /// itself alone.
    pub(crate) async fn dial(&self, call: Call, dial: Dial) -> Result<Dialled, Refusal> {
        let Dial {
            host_key,
            relay,
            seed,
            team,
            retry,
            pass,
        } = dial;
        // This machine's own window, not another device: its key, paired
        // here from Banda's own origin, is the one a ping goes by.
        if call.device().is_none() && self.paired.window_device(&seed).is_some() {
            self.paired.0.dialler.handed(&seed);
        }
        let Some(relay) = relay else {
            if team.is_some() || pass.is_some() {
                return Err(Refusal::invalid(
                    "`team` and `pass` are for a dial through a relay.",
                ));
            }
            return self.paired.go(call.device(), host_key, seed, retry).await;
        };
        if retry {
            return Err(Refusal::invalid("`retry` is for a go, with no relay."));
        }
        // A device not paired there yet dials by its invitation's pass,
        // which the machine names to its relay while the invitation is
        // open (#4960): only a stranger at its door, it asks to join there
        // by its own key.
        let dialler = &self.paired.0.dialler;
        let port = match (pass, team) {
            (Some(_), Some(_)) => {
                return Err(Refusal::invalid(
                    "`pass` is for a device not paired there: no `team` with it.",
                ));
            }
            (Some(pass), None) => (dialler.port_by_pass(&pass, seed, &host_key, &relay).await)?,
            (None, team) => {
                // A team's machine outside this network paired this device
                // apart from it, as a member's (#4970); a dial with no team
                // may be a new device's.
                let apart = !self.paired.is_other(&host_key);
                let team = team.map(|team| (team, apart));
                (dialler.port(seed, &host_key, &relay, team).await)?
            }
        };
        Ok(Dialled {
            port: Some(port),
            reach: None,
        })
    }
}

/// What a ping asks: the machine, and whose go.
#[derive(Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, export_to = "network/")]
pub struct Ping {
    /// The machine, by its host key or its name.
    pub(crate) machine: String,
    /// This machine goes there by its host key, as its log and the Quiet
    /// do, in place of its window's device.
    #[serde(default)]
    #[ts(as = "Option<bool>", optional)]
    pub(crate) as_machine: bool,
}

impl crate::NetworkModule {
    /// Goes to `ping`'s machine now, saying each step as it happens and
    /// then where the go left the one that went (`network.ping`): as the
    /// device of the window's key this engine was handed in this run, or
    /// as this machine.
    pub(crate) async fn ping(&self, call: Call, ping: Ping) -> Result<Stream, Refusal> {
        // Asked on this machine alone, as a go is: another device goes
        // as itself, by its own dial.
        if call.device().is_some() {
            return Err(Refusal::forbidden("A ping is asked on this machine alone."));
        }
        let (told, steps) = tokio::sync::mpsc::channel(32);
        let paired = self.paired.clone();
        let named = |host_key: &str, name: Option<&str>| {
            ping.machine == host_key || name == Some(ping.machine.as_str())
        };
        if ping.as_machine {
            // One with no road known here is pinged too, and is away.
            let other = (paired.0.members.borrow().iter())
                .find(|one| {
                    let name = crate::machine_name(one.name.clone(), &one.doors);
                    !one.here && named(&one.host_key, name.as_deref())
                })
                .cloned()
                .ok_or_else(|| {
                    Refusal::not_found("No other machine of this network is called so.")
                })?;
            let device = DeviceId::of_machine(&paired.host_key_text());
            let pinged = Some(told.clone());
            heard(told, async move {
                let went =
                    paired.as_machine_told(&other.host_key, device, &other.doors, None, pinged);
                went.await.map(|(road, _)| road)
            });
            return Ok(steps);
        }
        let seed = paired.0.dialler.window_seed().ok_or_else(|| {
            Refusal::conflict(
                "This machine's window has gone to no other machine since Banda started: open it, \
                 or ping as this machine with `\"as_machine\": true`.",
            )
        })?;
        let device = (paired.window_device(&seed))
            .ok_or_else(|| Refusal::conflict("This machine's window is paired here no more."))?;
        let machine = (paired.reached(Some(device)).into_iter())
            .find(|machine| named(&machine.host_key, Some(&machine.name)))
            .ok_or_else(|| {
                Refusal::not_found("This machine's window reaches no machine called so.")
            })?;
        let doors = paired.doors()?;
        let pinged = Some(told.clone());
        heard(told, async move {
            // Kept by nothing: its relay connection is its own, and where
            // the window stands there is not written.
            let mut by = AsDevice {
                device,
                comes: ComesAs::Page,
                told: pinged,
                ..paired.as_device(doors.as_ref(), &machine, &seed)
            };
            let went = first_road(&Where::of(&machine).roads(), &mut by).await;
            went.map(|(road, _)| road)
        });
        Ok(steps)
    }
}

/// Goes a ping's go, `went`, and says where it ended to `told`; a ping
/// nobody hears any more goes no further.
fn heard(told: Told, went: impl Future<Output = Result<Road, Gone>> + Send + 'static) {
    tokio::spawn(async move {
        tokio::select! {
            went = went => tell(Some(&told), || Step::Ended { reach: reach_of(went) }),
            () = told.closed() => {}
        }
    });
}

impl Paired {
    /// The machines `device` reaches, each with where it stands there, by
    /// its key: none before a go of its own. Said again as what it was
    /// handed changes, and as its state somewhere does. The device is
    /// followed by its key: a join may give it another id here.
    pub(crate) fn machines_of(&self, device: Option<DeviceId>) -> Stream {
        let paired = self.clone();
        let mut key = device.and_then(|id| self.key_of(id));
        let (said, says) = watch::channel(self.reached_with_reach(key.as_ref()));
        let (mut kept, mut reaches) = (self.0.kept.subscribe(), self.0.dialler.reaches.changes());
        let mut members = self.0.members.subscribe();
        tokio::spawn(async move {
            loop {
                tokio::select! {
                    Ok(()) = kept.changed() => {}
                    Ok(()) = reaches.changed() => {}
                    Ok(()) = members.changed() => {}
                    () = said.closed() => break,
                    else => break,
                }
                // Said again only where it changed: another device's go,
                // or a change of the record that is not its machines,
                // says nothing here. One the log did not say yet is
                // followed from when it does.
                key = key.or_else(|| paired.key_of(device?));
                let now = paired.reached_with_reach(key.as_ref());
                said.send_if_modified(|was| (*was != now).then(|| *was = now).is_some());
            }
        });
        watching_as(says, |now| serde_json::to_value(now).ok())
    }

    fn reached_with_reach(&self, key: Option<&PublicKey>) -> Vec<Reached> {
        let Some(key) = key else {
            return Vec::new();
        };
        let reaches = &self.0.dialler.reaches;
        (self.reached_by(key).into_iter())
            .map(|machine| {
                let host = crate::dialled::host_of(&machine.host_key).ok();
                let reach = host.and_then(|host| reaches.of(&(*key, host)));
                Reached { machine, reach }
            })
            .collect()
    }

    /// The doors of other machines this engine says hello at, once lent.
    pub(crate) fn doors(&self) -> Result<Arc<dyn Hello>, Refusal> {
        (self.0.hello.get().cloned())
            .ok_or_else(|| Refusal::app_unavailable("This engine goes to no machine yet."))
    }

    /// The go by `seed`'s key to `machine`, as the device it knows there:
    /// from Banda's own page, but a `banda` CLI of the Person's from none.
    fn as_device<'a>(
        &'a self,
        doors: &'a dyn Hello,
        machine: &'a Machine,
        seed: &'a Seed,
    ) -> AsDevice<'a> {
        AsDevice {
            doors,
            dialler: &self.0.dialler,
            host_key: &machine.host_key,
            device: machine.device,
            catching_up: None,
            seed,
            comes: self.comes_as(seed),
            told: None,
            apart: !self.is_other(&machine.host_key),
        }
    }

    /// How the device of `seed`'s key comes to a door: the Person's
    /// `banda` CLI from no page, any other as the window's page.
    pub(crate) fn comes_as(&self, seed: &Seed) -> ComesAs {
        match self.bringer(seed) {
            Some(one) if one.origin.is_none() => ComesAs::Cli,
            _ => ComesAs::Page,
        }
    }

    /// The machine of `host_key` the device of `seed`'s key reaches, the
    /// calling one where a device calls: what its go starts from, or why
    /// it may not go.
    pub(crate) fn going_as(
        &self,
        caller: Option<DeviceId>,
        host_key: &str,
        seed: &Seed,
    ) -> Result<Machine, Refusal> {
        let by = seed.secret().public();
        let key = URL_SAFE_NO_PAD.encode(by.as_bytes());
        (self.paired_as(&key, None))
            .filter(|device| caller.is_none_or(|caller| caller == *device))
            .ok_or_else(|| {
                Refusal::forbidden("That seed is not the key of a device paired here.")
            })?;
        (self.reached_by(&by).into_iter())
            .find(|one| one.host_key == host_key)
            .ok_or_else(|| Refusal::not_found("This device reaches no such machine."))
    }

    /// The go, by `seed`'s key, to `machine` as the device it knows there
    /// (`Machine::device`), by the roads its record gives, but its door on
    /// the tailnet where `door` is false: where it left the device, and the
    /// session its hello made.
    pub(crate) async fn go_as(
        &self,
        doors: &dyn Hello,
        machine: &Machine,
        seed: &Seed,
        door: bool,
        attempt: Attempt,
    ) -> Result<(Reach, Option<Box<dyn Welcomed>>), Refusal> {
        let dialler = &self.0.dialler;
        let mut there = Where::of(machine);
        there.door = there.door.filter(|_| door);
        let mut by = self.as_device(doors, machine, seed);
        by.catching_up = (attempt == Attempt::Rejoin || self.awaiting_log(machine)).then_some(self);
        let went = self::go(by, &dialler.reaches, there, seed, attempt).await?;
        if let Reach::Refused { .. } = went.0 {
            let host = crate::dialled::host_of(&machine.host_key)?;
            dialler.refused(&(seed.secret().public(), host)).await;
        }
        Ok(went)
    }

    /// A session at `machine`'s door on the tailnet, as the device it
    /// knows there, by `seed`'s key, by the one go's door road: or why
    /// none, its door's refusal among them.
    pub(crate) async fn door_as(
        &self,
        doors: &dyn Hello,
        machine: &Machine,
        seed: &Seed,
    ) -> Result<Box<dyn Welcomed>, Gone> {
        let door = (machine.door.as_deref()).ok_or_else(|| Gone::Away {
            why: "it has no door on the tailnet".to_owned(),
            last: None,
        })?;
        let mut by = self.as_device(doors, machine, seed);
        let (_, welcomed) = first_road(&[(Road::Door, door)], &mut by).await?;
        Ok(welcomed)
    }

    /// A session at `machine`'s door, as the device it knows there, by
    /// `seed`'s key, over the line this machine's ssh holds there on
    /// loopback `port` (`ssh::Line`): or why none.
    pub(crate) async fn line_as(
        &self,
        doors: &dyn Hello,
        machine: &Machine,
        seed: &Seed,
        port: u16,
    ) -> Result<Box<dyn Welcomed>, Gone> {
        let mut by = self.as_device(doors, machine, seed);
        // A login can learn the new ID before this member has its log.
        by.catching_up = self.awaiting_log(machine).then_some(self);
        let at = format!("127.0.0.1:{port}");
        let roads = [(Road::Ssh, at.as_str())];
        let went = first_road(&roads, &mut by);
        // The line is there: only the door has to answer.
        match timeout(DOOR_WITHIN, went).await {
            Ok(went) => went.map(|(_, welcomed)| welcomed),
            Err(_) => Err(Gone::Away {
                why: "its door took too long".to_owned(),
                last: None,
            }),
        }
    }

    /// The device of `seed`'s key goes to the machine of `host_key`, by
    /// the roads its record gives (a dial with no relay, `network.dial`):
    /// refused for a seed that is no paired device's key, or not the
    /// calling device's own, and for a
    /// machine that device does not reach. `retry` dials one that refused
    /// it, or one away and waiting, now. Where that device's hold is live
    /// there by its door or its relay, the go answers the hold's road and
    /// dials nothing, `retry` or not: the hold keeps its state (#3274).
    pub(crate) async fn go(
        &self,
        caller: Option<DeviceId>,
        host_key: String,
        seed: Seed,
        retry: bool,
    ) -> Result<Dialled, Refusal> {
        let mut machine = self.going_as(caller, &host_key, &seed)?;
        let at = (seed.secret().public(), crate::dialled::host_of(&host_key)?);
        // A hold live there keeps its state: a go of its own would start
        // it anew, or say away over it (#3274).
        let (reach, held) = match self.held_live(&at) {
            Some(live) => (live, true),
            None => {
                let doors = self.doors()?;
                // The session its hello made is no one's here: it closes.
                let attempt = self.attempt(&at, &mut machine, retry);
                let go = self.go_as(doors.as_ref(), &machine, &seed, true, attempt);
                (go.await?.0, false)
            }
        };
        let dialler = &self.0.dialler;
        let port = match (&reach, machine.relay) {
            // The connection the go made is the page's: it is kept.
            (Reach::Live { road: Road::Relay }, Some(relay)) => {
                match dialler
                    .port_kept(seed.clone(), &host_key, &relay, None)
                    .await
                {
                    Ok(port) => Some(port),
                    // The hold's road stands: what failed is this port.
                    Err(refusal) if held => return Err(refusal),
                    Err(refusal) => {
                        let away = Reach::Away {
                            why: refusal.message,
                        };
                        let reach = (dialler.reaches).set(at, away);
                        return Ok(Dialled {
                            port: None,
                            reach: Some(reach),
                        });
                    }
                }
            }
            _ => None,
        };
        Ok(Dialled {
            port,
            reach: Some(reach),
        })
    }

    /// This machine goes to the machine of `host_key` as `device`, the
    /// one its host key makes it or the one a move's `network.expect`
    /// named, signed by its host key: by `doors` on the tailnet, then its
    /// key at this machine's relay, then by `ssh`, where a move has one. It
    /// keeps no state: the session the engine lent, or why none, where an
    /// away's `last` is the last refusal any road said, as no road after
    /// it answered.
    pub async fn as_machine(
        &self,
        host_key: &str,
        device: DeviceId,
        doors: &[String],
        ssh: Option<&BySsh>,
    ) -> Result<Box<dyn Welcomed>, Gone> {
        let welcomed = (self.as_machine_told(host_key, device, doors, ssh, None)).await;
        welcomed.map(|(_, welcomed)| welcomed)
    }

    /// The same, saying each step to `told` as it happens.
    pub(crate) async fn as_machine_told(
        &self,
        host_key: &str,
        device: DeviceId,
        doors: &[String],
        ssh: Option<&BySsh>,
        told: Option<Told>,
    ) -> Result<(Road, Box<dyn Welcomed>), Gone> {
        let Some(lent) = self.0.hello.get() else {
            let why = "this engine goes to no machine yet".to_owned();
            return Err(Gone::Away { why, last: None });
        };
        // A ping hears its relay by its address, where it has one.
        let relay = (self.0.relay.get())
            .filter(|_| told.is_some())
            .and_then(|relay| relay.borrow().clone());
        let relay = relay.as_deref().unwrap_or("this machine's relay");
        let roads: Vec<(Road, &str)> = (doors.iter())
            .map(|door| (Road::Door, door.as_str()))
            .chain([(Road::Relay, relay)])
            .chain((ssh.into_iter().flat_map(BySsh::names)).map(|name| (Road::Ssh, name)))
            .collect();
        let mut by = AsMachine {
            paired: self,
            hello: lent.as_ref(),
            host_key,
            device,
            ssh,
            said: None,
            told,
        };
        match first_road(&roads, &mut by).await {
            Ok(went) => Ok(went),
            Err(Gone::Away { why, .. }) => Err(Gone::Away { why, last: by.said }),
            Err(refused) => Err(refused),
        }
    }

    /// Signs by this machine's host key, as its hello at another's door.
    pub fn signer(&self) -> Signer {
        let paired = self.clone();
        Box::new(move |said| paired.sign(said).to_vec())
    }
}

/// A machine to go to, as the device's record has it.
pub(crate) struct Where<'a> {
    pub host_key: &'a str,
    pub door: Option<&'a str>,
    pub relay: Option<&'a str>,
}

impl<'a> Where<'a> {
    /// Where `machine` is, by the roads its record gives.
    fn of(machine: &'a Machine) -> Where<'a> {
        Where {
            host_key: &machine.host_key,
            door: machine.door.as_deref(),
            relay: machine.relay.as_deref(),
        }
    }

    /// The roads to it in order, those it has: its door on the tailnet,
    /// then its key at its relay.
    fn roads(&self) -> Vec<(Road, &'a str)> {
        let roads = [(Road::Door, self.door), (Road::Relay, self.relay)];
        (roads.into_iter())
            .filter_map(|(road, by)| Some((road, by?)))
            .collect()
    }
}

/// The device of `seed`'s key goes to the machine `there` by `ways`, and
/// its state there is kept in `reaches`; the state kept is answered with
/// no dial where it is refused, or away and waiting, unless the Person
/// asks again (`retry`).
pub(crate) async fn go<W: Ways>(
    mut ways: W,
    reaches: &Reaches,
    there: Where<'_>,
    seed: &Seed,
    attempt: Attempt,
) -> Result<(Reach, Option<W::Welcome>), Refusal> {
    let host = crate::dialled::host_of(there.host_key)?;
    let at = (seed.secret().public(), host);
    // A go its caller lets go of puts back what was, and leaves no
    // `connecting` behind.
    let going = match reaches.going(at, attempt) {
        Ok(going) => going,
        Err(kept) => return Ok((kept, None)),
    };
    let (went, welcome) = match first_road(&there.roads(), &mut ways).await {
        Ok((road, welcome)) => (Ok(road), Some(welcome)),
        Err(gone) => (Err(gone), None),
    };
    Ok((going.end(reach_of(went)), welcome))
}

/// Where a go that ended so leaves the one that went.
pub(crate) fn reach_of(went: Result<Road, Gone>) -> Reach {
    match went {
        Ok(road) => Reach::Live { road },
        // Removed there: for good, until the Person asks again.
        Err(Gone::Refused(refusal)) => Reach::Refused {
            code: refusal.code,
            why: refusal.message,
        },
        Err(Gone::Away { why, .. }) => Reach::Away { why },
    }
}

/// Why the one go to a machine reached it by no road.
#[derive(Debug)]
pub enum Gone {
    /// Its door refused the caller in a goodbye `revoked`, which a hello
    /// takes only signed by the machine's host key.
    Refused(Refusal),
    /// No road ended in a welcome: why, road by road, and the last road's
    /// own refusal, where it said one.
    Away { why: String, last: Option<Refusal> },
}

impl Gone {
    /// The refusal it ends in, the door's or the last road's; else why
    /// no road answered.
    pub fn refusal(self) -> Result<Refusal, String> {
        match self {
            Gone::Refused(refusal)
            | Gone::Away {
                last: Some(refusal),
                ..
            } => Ok(refusal),
            Gone::Away { why, last: None } => Err(why),
        }
    }
}

/// The roads of one go, as its caller makes them: a pipe on each, and
/// the hello said over it.
#[async_trait]
pub(crate) trait Ways: Send {
    /// What a welcome there gives the caller.
    type Welcome: Send;

    /// A pipe by `road` at `by`, its address; else why not.
    async fn pipe(&mut self, road: Road, by: &str) -> Result<Box<dyn Pipe>, String>;

    /// The door's welcome over `pipe`, its own refusal said after it
    /// proved the machine's host key, or none where no such answer came.
    async fn hello(&mut self, pipe: Box<dyn Pipe>) -> Result<Self::Welcome, Option<Refusal>>;

    /// Hears each step of the go as it happens; a go nobody watches says
    /// them to no one.
    fn said(&mut self, _step: impl FnOnce() -> Step) {}
}

/// A device's go, by its key of `seed`: the door on the tailnet and the
/// hello by `doors`, the relay by `dialler`.
struct AsDevice<'a> {
    doors: &'a dyn Hello,
    dialler: &'a crate::dialled::Dialler,
    host_key: &'a str,
    device: DeviceId,
    /// A new pairing with a member must catch up on the signed log
    /// before the go says it is live, even after a restart.
    catching_up: Option<&'a Paired>,
    seed: &'a Seed,
    /// As the window's page, from Banda's own origin, or as the `banda`
    /// CLI, from none, as `banda --host` comes after it.
    comes: ComesAs,
    /// Where a ping hears its steps: its go keeps nothing.
    told: Option<Told>,
    /// The machine is no other of this device's network, but one it reaches
    /// apart from it: its relay refuses in words of a device not new there
    /// (`dialled::refused`, #4970).
    apart: bool,
}

/// Where a go says its steps, as a ping streams them.
pub(crate) type Told = tokio::sync::mpsc::Sender<Value>;

/// Says `step` to `told`, where a ping hears it.
fn tell(told: Option<&Told>, step: impl FnOnce() -> Step) {
    if let Some(told) = told
        && let Ok(step) = serde_json::to_value(step())
    {
        // A ping no longer heard loses its step, never the go.
        let _ = told.try_send(step);
    }
}

#[async_trait]
impl Ways for AsDevice<'_> {
    type Welcome = Box<dyn Welcomed>;

    async fn pipe(&mut self, road: Road, by: &str) -> Result<Box<dyn Pipe>, String> {
        match road {
            Road::Door => door_pipe(self.doors, by).await,
            // A ping's go keeps nothing: its relay connection is its own.
            Road::Relay if self.told.is_some() => {
                (self
                    .dialler
                    .ping_pipe(self.seed, self.host_key, by, self.apart))
                .await
            }
            Road::Relay => {
                (self
                    .dialler
                    .relay_pipe(self.seed, self.host_key, by, self.apart))
                .await
            }
            // By a line that is there already (`Paired::line_as`): its
            // record names no ssh (`Where::roads`).
            Road::Ssh => {
                let pipe = self.doors.line(by).await;
                pipe.ok_or_else(|| "the line to it takes nothing".to_owned())
            }
        }
    }

    async fn hello(&mut self, pipe: Box<dyn Pipe>) -> Result<Self::Welcome, Option<Refusal>> {
        let coming = Coming {
            device: self.device,
            sign: self.seed.signer(),
            comes: self.comes,
        };
        let mut session = self.doors.hello(pipe, self.host_key, coming).await?;
        if let Some(here) = self.catching_up {
            let key = self.seed.secret().public();
            here.confirmed_pairing(session.as_mut(), self.host_key, self.device, key)
                .await?;
        }
        Ok(session)
    }

    fn said(&mut self, step: impl FnOnce() -> Step) {
        tell(self.told.as_ref(), step);
    }
}

/// This machine's go, by its host key, as `device`: the door on the
/// tailnet and the hello by `doors`, its relay by its key, and `ssh`.
struct AsMachine<'a> {
    paired: &'a Paired,
    hello: &'a dyn Hello,
    host_key: &'a str,
    device: DeviceId,
    ssh: Option<&'a BySsh>,
    /// The last refusal a road said.
    said: Option<Refusal>,
    told: Option<Told>,
}

#[async_trait]
impl Ways for AsMachine<'_> {
    type Welcome = Box<dyn Welcomed>;

    async fn pipe(&mut self, road: Road, by: &str) -> Result<Box<dyn Pipe>, String> {
        match road {
            Road::Door => door_pipe(self.hello, by).await,
            Road::Relay => {
                // A ping's go keeps nothing: its relay connection is its own.
                let pipe = match self.told {
                    Some(_) => self.paired.ping_by_key(self.host_key).await,
                    None => self.paired.by_key(self.host_key).await,
                };
                pipe.ok_or_else(|| self.paired.no_pipe_by_key(self.host_key))
            }
            Road::Ssh => match self.ssh {
                Some(ssh) => ssh.door(by).await,
                None => Err(NO_SSH.to_owned()),
            },
        }
    }

    async fn hello(&mut self, pipe: Box<dyn Pipe>) -> Result<Self::Welcome, Option<Refusal>> {
        let coming = Coming {
            device: self.device,
            sign: self.paired.signer(),
            comes: ComesAs::Machine,
        };
        let welcomed = self.hello.hello(pipe, self.host_key, coming).await;
        if let Err(Some(refusal)) = &welcomed {
            self.said = Some(refusal.clone());
        }
        welcomed
    }

    fn said(&mut self, step: impl FnOnce() -> Step) {
        tell(self.told.as_ref(), step);
    }
}

/// A pipe to the door on the tailnet at `by`, as `doors` connects there;
/// else why not.
pub(crate) async fn door_pipe(doors: &dyn Hello, by: &str) -> Result<Box<dyn Pipe>, String> {
    if door_at(by).is_none() {
        return Err(format!("{by} is no door's address"));
    }
    (doors.tailnet(by).await)
        .ok_or_else(|| format!("its door on the tailnet, {by}, does not answer"))
}

/// Why a go with no ssh goes by none.
pub(crate) const NO_SSH: &str = "no ssh to it is known here";

/// How long a door on the tailnet has, from the connection to its
/// answer, before the go takes the relay; and a door through the relay to
/// answer the hello, as the relay bounds its own dial. What a caller's
/// hello asks there with it, as the Quiet's call, is in that time too.
pub(crate) const DOOR_WITHIN: Duration = Duration::from_secs(10);

/// How long ssh has, from its start to the door's answer: the Person may
/// have to answer the agent that holds their key.
const SSH_WITHIN: Duration = Duration::from_secs(120);

/// The one go to another machine (#3045; the architecture review of
/// 2026-12-12, card 2): each of `roads` in order, its doors on the
/// tailnet first, then its key at its relay, then ssh, by a pipe `pipe`
/// makes and a hello `hello` says over it, each in its road's time. The
/// first welcome is the go's, with what the hello answered.
///
/// Only a goodbye `revoked` ends it as refused: that machine's own word,
/// which a hello takes only signed by its host key. Any other answer goes
/// on to the next road: no answer, `forbidden`, a goodbye that is not
/// signed, or another machine's word at a stale name. With none left, it
/// is away.
pub(crate) async fn first_road<W: Ways>(
    roads: &[(Road, &str)],
    ways: &mut W,
) -> Result<(Road, W::Welcome), Gone> {
    let (mut why, mut last) = (Vec::new(), None);
    for &(road, by) in roads {
        ways.said(|| Step::Trying {
            road,
            by: by.to_owned(),
        });
        let began = Instant::now();
        // Its pipe's failure, or the hello's.
        let tried = async {
            let pipe = ways.pipe(road, by).await.map_err(Err)?;
            let hello = ways.hello(pipe);
            let said = match road {
                Road::Relay => (timeout(DOOR_WITHIN, hello).await).unwrap_or(Err(None)),
                Road::Door | Road::Ssh => hello.await,
            };
            said.map_err(Ok)
        };
        let tried = match road {
            Road::Door => (timeout(DOOR_WITHIN, tried).await).unwrap_or(Err(Err(format!(
                "its door on the tailnet, {by}, took too long"
            )))),
            Road::Relay => tried.await,
            Road::Ssh => (timeout(SSH_WITHIN, tried).await)
                .unwrap_or(Err(Err(format!("ssh to {by} took too long")))),
        };
        let ms = u64::try_from(began.elapsed().as_millis()).unwrap_or(u64::MAX);
        let unanswered = match tried {
            Ok(welcome) => {
                ways.said(|| Step::Welcome { road, ms });
                return Ok((road, welcome));
            }
            Err(Ok(Some(refusal))) => {
                ways.said(|| Step::Refused {
                    road,
                    code: refusal.code.clone(),
                    why: refusal.message.clone(),
                    ms,
                });
                if refusal.code == Code::Revoked {
                    return Err(Gone::Refused(refusal));
                }
                why.push(refusal.message.clone());
                last = Some(refusal);
                continue;
            }
            // The last road's own word stands, not a door's before it.
            Err(Ok(None)) => match road {
                Road::Door => format!("its door on the tailnet, {by}, said nothing"),
                Road::Relay => "it said nothing through its relay".to_owned(),
                Road::Ssh => format!("its door does not answer through ssh to {by}"),
            },
            Err(Err(not)) => not,
        };
        ways.said(|| Step::Unanswered {
            road,
            why: unanswered.clone(),
            ms,
        });
        why.push(unanswered);
        last = None;
    }
    if why.is_empty() {
        why.push("no road to it is known here".to_owned());
    }
    let why = why.join("; ");
    Err(Gone::Away { why, last })
}

#[cfg(test)]
mod tests {
    use super::*;
    use iroh::SecretKey;
    use std::sync::Mutex;

    /// A go's end, its session let go.
    async fn go<W: Ways>(
        ways: W,
        reaches: &Reaches,
        there: Where<'_>,
        seed: &Seed,
        retry: bool,
    ) -> Result<Reach, Refusal> {
        let went = super::go(ways, reaches, there, seed, Attempt::of(retry)).await;
        went.map(|(reach, _)| reach)
    }

    /// Roads that answer as set, and count the dials.
    #[derive(Default)]
    struct Fake {
        door: Mutex<Option<Result<(), Option<Refusal>>>>,
        relay: Mutex<Option<Result<(), Option<Refusal>>>>,
        dials: Mutex<Vec<Road>>,
        /// The door on the tailnet takes its time, for ever.
        slow: bool,
    }

    /// A pipe that carries nothing: the fake answers without it.
    fn pipe() -> Box<dyn Pipe> {
        Box::new(tokio::io::duplex(8).0)
    }

    #[async_trait]
    impl Ways for &Fake {
        type Welcome = ();

        async fn pipe(&mut self, road: Road, _: &str) -> Result<Box<dyn Pipe>, String> {
            self.dials.lock().unwrap().push(road);
            match road {
                Road::Door => {
                    if self.slow {
                        std::future::pending::<()>().await;
                    }
                    (self.door.lock().unwrap().is_some().then(pipe))
                        .ok_or_else(|| "its door on the tailnet does not answer".to_owned())
                }
                Road::Relay => match self.relay.lock().unwrap().is_some() {
                    true => Ok(pipe()),
                    false => Err("the relay refuses this device: not on its list".to_owned()),
                },
                Road::Ssh => unreachable!("a record names no ssh"),
            }
        }

        async fn hello(&mut self, _: Box<dyn Pipe>) -> Result<(), Option<Refusal>> {
            let last = *self.dials.lock().unwrap().last().unwrap();
            let answer = match last {
                Road::Door => self.door.lock().unwrap().clone(),
                Road::Relay => self.relay.lock().unwrap().clone(),
                Road::Ssh => unreachable!("a record names no ssh"),
            };
            answer.unwrap()
        }
    }

    /// One answer at each road, and the roads tried.
    struct Said {
        door: Result<(), Option<Refusal>>,
        relay: Result<(), Option<Refusal>>,
        /// The door on the tailnet, and ssh, take their time, for ever.
        slow: bool,
        tried: Vec<Road>,
        /// The steps the go said, in order.
        steps: Vec<Step>,
    }

    impl Said {
        /// A machine whose door answers `door`, in time or never (`slow`),
        /// and whose relay says welcome.
        fn new(door: Result<(), Option<Refusal>>, slow: bool) -> Self {
            Self {
                door,
                relay: Ok(()),
                slow,
                tried: Vec::new(),
                steps: Vec::new(),
            }
        }
    }

    #[async_trait]
    impl Ways for Said {
        type Welcome = ();

        async fn pipe(&mut self, road: Road, _: &str) -> Result<Box<dyn Pipe>, String> {
            self.tried.push(road);
            if road != Road::Relay && self.slow {
                std::future::pending::<()>().await;
            }
            Ok(pipe())
        }

        async fn hello(&mut self, _: Box<dyn Pipe>) -> Result<(), Option<Refusal>> {
            match self.tried.last() {
                Some(Road::Door) => self.door.clone(),
                _ => self.relay.clone(),
            }
        }

        fn said(&mut self, step: impl FnOnce() -> Step) {
            self.steps.push(step());
        }
    }

    /// A ping hears the go road by road, as it happens (#3043): each road
    /// tried, then its door's welcome, its refusal by code and words, or
    /// why no answer came, each in the milliseconds it took.
    #[tokio::test(start_paused = true)]
    async fn a_go_says_each_road_as_it_is_tried_and_how_it_ended() {
        let (door, relay) = ("https://arc.example.ts.net", "https://relay.example.net");
        let roads = [(Road::Door, door), (Road::Relay, relay)];
        let trying = |road, by: &str| Step::Trying {
            road,
            by: by.to_owned(),
        };
        let said = Said::new;
        let forbidden = Refusal::forbidden("You are no member here yet.");
        let mut by = said(Err(Some(forbidden.clone())), false);
        first_road(&roads, &mut by).await.unwrap();
        let refused = Step::Refused {
            road: Road::Door,
            code: Code::Forbidden,
            why: forbidden.message,
            ms: 0,
        };
        let welcome = Step::Welcome {
            road: Road::Relay,
            ms: 0,
        };
        let steps = [
            trying(Road::Door, door),
            refused,
            trying(Road::Relay, relay),
            welcome.clone(),
        ];
        assert_eq!(by.steps, steps);
        // A door that takes too long says so, in the time it was given.
        let mut by = said(Ok(()), true);
        first_road(&roads, &mut by).await.unwrap();
        let slow = Step::Unanswered {
            road: Road::Door,
            why: format!("its door on the tailnet, {door}, took too long"),
            ms: u64::try_from(DOOR_WITHIN.as_millis()).unwrap(),
        };
        let steps = [
            trying(Road::Door, door),
            slow,
            trying(Road::Relay, relay),
            welcome,
        ];
        assert_eq!(by.steps, steps);
        // Removed there: its word is the last step, and no relay is tried.
        let removed = Refusal::new(Code::Revoked, "This device was removed from this machine.");
        let mut by = said(Err(Some(removed.clone())), false);
        first_road(&roads, &mut by).await.unwrap_err();
        let refused = Step::Refused {
            road: Road::Door,
            code: Code::Revoked,
            why: removed.message,
            ms: 0,
        };
        assert_eq!(by.steps, [trying(Road::Door, door), refused]);
    }

    /// An ssh that waits for ever, as for an agent nobody answers, ends
    /// with its go: a move goes on, and says why (#3380).
    #[tokio::test(start_paused = true)]
    async fn an_ssh_that_never_comes_to_the_door_is_given_up() {
        let mut by = Said::new(Err(None), true);
        let began = Instant::now();
        let gone = first_road(&[(Road::Ssh, "devbox")], &mut by).await;
        assert_eq!(began.elapsed(), SSH_WITHIN);
        let Err(Gone::Away { why, last: None }) = gone else {
            panic!("{gone:?}");
        };
        assert_eq!(why, "ssh to devbox took too long");
    }

    /// The one rule of a go (#3045, card 2 of the review of 2026-12-12):
    /// only a `revoked` the door said ends it; every other word, or none,
    /// or a door that takes too long, goes on to the relay.
    #[tokio::test(start_paused = true)]
    async fn only_a_door_s_revoked_ends_a_go_and_any_other_word_goes_on_to_the_relay() {
        let roads = [
            (Road::Door, "https://arc.example.ts.net"),
            (Road::Relay, "https://relay.example.net"),
        ];
        let said = Said::new;
        let forbidden = Refusal::forbidden("You are no member here yet.");
        // A Person who is no member there yet, a goodbye no host key
        // signed or another machine's at a stale name, and a door that
        // takes too long: the relay is tried, and welcomes.
        for (door, slow) in [
            (Err(Some(forbidden.clone())), false),
            (Err(None), false),
            (Ok(()), true),
        ] {
            let mut by = said(door, slow);
            let (road, ()) = first_road(&roads, &mut by).await.unwrap();
            assert_eq!(road, Road::Relay);
            assert_eq!(by.tried, [Road::Door, Road::Relay]);
        }
        // Removed there, in its own word: refused, and no relay tried.
        let removed = Refusal::new(Code::Revoked, "This device was removed from this machine.");
        let mut by = said(Err(Some(removed)), false);
        let gone = first_road(&roads, &mut by).await.unwrap_err();
        assert!(matches!(gone, Gone::Refused(refusal) if refusal.code == Code::Revoked));
        assert_eq!(by.tried, [Road::Door]);
        // Neither: away, with the door's own refusal kept for its caller.
        let mut by = said(Err(Some(forbidden)), false);
        by.relay = Err(None);
        let Err(Gone::Away { why, last }) = first_road(&roads, &mut by).await else {
            panic!("away");
        };
        assert!(why.contains("no member") && why.contains("relay"), "{why}");
        assert_eq!(
            last, None,
            "the last road said nothing: a door's word before it stands not"
        );
        by.tried.clear();
        by.relay = Err(Some(Refusal::forbidden("Not on this relay's list.")));
        let Err(Gone::Away { last, .. }) = first_road(&roads, &mut by).await else {
            panic!("away");
        };
        assert_eq!(
            last.map(|last| last.message),
            Some("Not on this relay's list.".to_owned())
        );
    }

    /// A Person's retry that its caller lets go of puts the refusal back,
    /// and leaves no `connecting` that holds every go after it.
    #[tokio::test(start_paused = true)]
    async fn a_retry_let_go_of_puts_the_refusal_back() {
        let (roads, reaches, host) = (Fake::default(), Reaches::default(), host());
        let seed = Seed([1; 32]);
        let removed = Refusal::new(Code::Revoked, "This device was removed from this machine.");
        *roads.door.lock().unwrap() = Some(Err(Some(removed)));
        let refused = go(&roads, &reaches, there(&host), &seed, false);
        let refused = refused.await.unwrap();
        assert!(matches!(refused, Reach::Refused { .. }));
        // Its door takes its time: the retry is let go of on its way.
        let slow = Fake {
            slow: true,
            ..Fake::default()
        };
        let retry = go(&slow, &reaches, there(&host), &seed, true);
        assert!(
            tokio::time::timeout(Duration::from_secs(1), retry)
                .await
                .is_err()
        );
        let again = go(&roads, &reaches, there(&host), &seed, false);
        assert_eq!(again.await.unwrap(), refused);
    }

    fn host() -> String {
        URL_SAFE_NO_PAD.encode(SecretKey::from_bytes(&[2; 32]).public().as_bytes())
    }

    fn there(host: &str) -> Where<'_> {
        Where {
            host_key: host,
            door: Some("https://arc.example.ts.net"),
            relay: Some("https://relay.example.net"),
        }
    }

    #[tokio::test(start_paused = true)]
    async fn a_go_tries_the_door_then_the_relay_and_only_the_door_s_answer_refuses() {
        let (roads, reaches, host) = (Fake::default(), Reaches::default(), host());
        let seed = Seed([1; 32]);
        let go = |retry| go(&roads, &reaches, there(&host), &seed, retry);
        // The door on the tailnet answers nothing; the relay's door says
        // welcome.
        *roads.relay.lock().unwrap() = Some(Ok(()));
        let live = Reach::Live { road: Road::Relay };
        assert_eq!(go(false).await.unwrap(), live);
        assert_eq!(*roads.dials.lock().unwrap(), [Road::Door, Road::Relay]);
        // A door that answers says welcome first.
        *roads.door.lock().unwrap() = Some(Ok(()));
        let live = Reach::Live { road: Road::Door };
        assert_eq!(go(false).await.unwrap(), live);
        // Its own refusal after a proved hello refuses, in its words.
        let removed = Refusal::new(Code::Revoked, "This device was removed from this machine.");
        *roads.door.lock().unwrap() = Some(Err(Some(removed)));
        let refused = go(false).await.unwrap();
        assert!(
            matches!(&refused, Reach::Refused { code: Code::Revoked, why } if why.contains("removed"))
        );
        // Refused, it is dialled no more, however often asked, until the
        // Person asks again.
        roads.dials.lock().unwrap().clear();
        for _ in 0..3 {
            tokio::time::advance(WAITS_MOST * 2).await;
            assert_eq!(go(false).await.unwrap(), refused);
        }
        assert!(roads.dials.lock().unwrap().is_empty());
        *roads.door.lock().unwrap() = Some(Ok(()));
        assert_eq!(go(true).await.unwrap(), live);
        assert_eq!(*roads.dials.lock().unwrap(), [Road::Door]);
    }

    #[tokio::test(start_paused = true)]
    async fn an_ordinary_retry_still_hears_a_different_answer_from_the_door() {
        let (roads, reaches, host) = (Fake::default(), Reaches::default(), host());
        let seed = Seed([1; 32]);
        let go = |retry| {
            go(
                &roads,
                &reaches,
                Where {
                    relay: None,
                    ..there(&host)
                },
                &seed,
                retry,
            )
        };
        *roads.door.lock().unwrap() = Some(Err(Some(Refusal::new(Code::Revoked, "Removed."))));
        assert!(matches!(go(false).await.unwrap(), Reach::Refused { .. }));
        *roads.door.lock().unwrap() = Some(Err(Some(Refusal::forbidden("No membership."))));
        assert!(
            matches!(go(true).await.unwrap(), Reach::Away { why } if why.contains("No membership."))
        );
        *roads.door.lock().unwrap() = Some(Ok(()));
        tokio::time::advance(WAITS_MOST).await;
        assert_eq!(go(false).await.unwrap(), Reach::Live { road: Road::Door });
    }

    #[tokio::test(start_paused = true)]
    async fn a_road_ended_writes_over_no_newer_word_and_one_that_held_short_waits_longer() {
        let reaches = Reaches::default();
        let at = (
            SecretKey::from_bytes(&[1; 32]).public(),
            SecretKey::from_bytes(&[2; 32]).public(),
        );
        let away = || Reach::Away {
            why: "it stopped answering".to_owned(),
        };
        let waits = |secs| Some(Instant::now() + Duration::from_secs(secs));
        let (relay, door) = (
            Reach::Live { road: Road::Relay },
            Reach::Live { road: Road::Door },
        );
        reaches.set(at, relay.clone());
        tokio::time::advance(Duration::from_secs(5)).await;
        assert_eq!(reaches.ended(at, away(), false), away());
        assert_eq!(reaches.waits_until(&at), waits(1));
        // A connection made there ends the wait, and its count stands.
        reaches.opened(&at);
        assert_eq!(reaches.waits_until(&at), None);
        reaches.set(at, relay.clone());
        tokio::time::advance(Duration::from_secs(5)).await;
        reaches.ended(at, away(), false);
        assert_eq!(reaches.waits_until(&at), waits(2), "held short twice");
        // A move to another road holds anew: the door that drops soon
        // after a relay that held a minute still counts on.
        reaches.set(at, relay);
        tokio::time::advance(HELD_LONG).await;
        reaches.set(at, door.clone());
        tokio::time::advance(Duration::from_secs(5)).await;
        reaches.ended(at, away(), false);
        assert_eq!(reaches.waits_until(&at), waits(4));
        // A go from a road that held a minute counts anew.
        reaches.set(at, Reach::Live { road: Road::Relay });
        tokio::time::advance(HELD_LONG).await;
        reaches.going(at, Attempt::Normal).unwrap().end(away());
        assert_eq!(reaches.waits_until(&at), waits(1));
        // A refusal said meanwhile stands over a road's end.
        reaches.set(at, door);
        let refused = Reach::Refused {
            code: Code::Revoked,
            why: "This device was removed from this machine.".to_owned(),
        };
        reaches.set(at, refused.clone());
        assert_eq!(reaches.ended(at, away(), false), refused);
        assert_eq!(reaches.ended(at, away(), true), refused);
        // A transport closing may be heard on either side of the
        // door's own signed goodbye. It never replaces that refusal.
        reaches.gone(at, "closed");
        assert_eq!(reaches.of(&at), Some(refused.clone()));
        // A late GONE from that connection cannot end another go,
        // even one cancelled before it heard the door's answer.
        let trial = reaches.going(at, Attempt::Rejoin).unwrap();
        reaches.gone(at, "closed");
        assert_eq!(reaches.of(&at), Some(Reach::Connecting));
        drop(trial);
        assert_eq!(reaches.of(&at), Some(refused.clone()));
        assert_eq!(reaches.waits_until(&at), None);
        reaches.set(at, Reach::Live { road: Road::Relay });
        reaches.gone(at, "closed");
        assert_eq!(reaches.ended(at, refused.clone(), false), refused);
        assert_eq!(reaches.waits_until(&at), None);
    }

    #[tokio::test(start_paused = true)]
    async fn a_machine_away_is_dialled_again_after_a_wait_that_doubles_to_ten_seconds() {
        let (roads, reaches, host) = (Fake::default(), Reaches::default(), host());
        let seed = Seed([1; 32]);
        let go = || go(&roads, &reaches, there(&host), &seed, false);
        let dials = || roads.dials.lock().unwrap().len();
        // Neither road answers: away, with why, the relay's in its words.
        let away = go().await.unwrap();
        assert!(
            matches!(&away, Reach::Away { why } if why.contains("does not answer") && why.contains("not on its list"))
        );
        assert_eq!(dials(), 2);
        // Asked again within the wait, it answers what it found.
        assert_eq!(go().await.unwrap(), away);
        assert_eq!(dials(), 2);
        let mut waited = Vec::new();
        for _ in 0..6 {
            let before = dials();
            let mut after = Duration::ZERO;
            while dials() == before {
                tokio::time::advance(Duration::from_millis(500)).await;
                after += Duration::from_millis(500);
                go().await.unwrap();
            }
            waited.push(after.as_secs());
        }
        assert_eq!(waited, [1, 2, 4, 8, 10, 10]);
        // A road a relay or the network says is gone is away, never
        // refused: no relay can shut a device out of a machine.
        let at = (
            SecretKey::from_bytes(&seed.0).public(),
            crate::dialled::host_of(&host).unwrap(),
        );
        reaches.gone(at, "the connection was closed: this device was removed");
        assert!(matches!(reaches.of(&at), Some(Reach::Away { .. })));
    }

    #[tokio::test(start_paused = true)]
    async fn a_refusal_other_than_a_removal_waits_as_an_away_and_a_go_let_go_of_leaves_none() {
        let (roads, reaches, host) = (Fake::default(), Reaches::default(), host());
        let seed = Seed([1; 32]);
        let at = (
            SecretKey::from_bytes(&seed.0).public(),
            crate::dialled::host_of(&host).unwrap(),
        );
        // A connection closed as gone where no go keeps a state is no
        // state: the window's own dials wait on nothing.
        reaches.gone(at, "it closed the connection: this device was removed");
        assert_eq!(reaches.of(&at), None);
        // Forbidden, as a Person who is no member there yet: away.
        let no_member = Refusal::new(
            Code::Forbidden,
            "The Person of this device is no member here.",
        );
        *roads.door.lock().unwrap() = Some(Err(Some(no_member)));
        let went = go(&roads, &reaches, there(&host), &seed, false);
        let went = went.await.unwrap();
        assert!(
            matches!(&went, Reach::Away { why } if why.contains("no member")),
            "{went:?}"
        );
        // A go whose caller lets go of it puts back what was there.
        let slow = Fake {
            slow: true,
            ..Fake::default()
        };
        tokio::time::advance(WAITS_MOST).await;
        let going = go(&slow, &reaches, there(&host), &seed, false);
        let cut = tokio::time::timeout(Duration::from_secs(1), going).await;
        assert!(cut.is_err());
        assert_eq!(reaches.of(&at), Some(went));
    }

    #[tokio::test]
    async fn each_device_has_its_own_state_at_a_machine() {
        let (roads, reaches, host) = (Fake::default(), Reaches::default(), host());
        let (window, tab) = (Seed([1; 32]), Seed([3; 32]));
        *roads.door.lock().unwrap() = Some(Ok(()));
        go(&roads, &reaches, there(&host), &window, false)
            .await
            .unwrap();
        let at = |seed: &Seed| {
            let device = SecretKey::from_bytes(&seed.0).public();
            (device, crate::dialled::host_of(&host).unwrap())
        };
        assert_eq!(
            reaches.of(&at(&window)),
            Some(Reach::Live { road: Road::Door })
        );
        assert_eq!(reaches.of(&at(&tab)), None, "no go of its own: nothing");
        let removed = Refusal::new(Code::Revoked, "This device was removed from this machine.");
        *roads.door.lock().unwrap() = Some(Err(Some(removed)));
        go(&roads, &reaches, there(&host), &tab, false)
            .await
            .unwrap();
        assert!(matches!(reaches.of(&at(&tab)), Some(Reach::Refused { .. })));
        assert_eq!(
            reaches.of(&at(&window)),
            Some(Reach::Live { road: Road::Door })
        );
    }

    /// The engine's roads, as a test has them: a door that says welcome,
    /// and the doors asked.
    #[derive(Default)]
    struct Doors(Mutex<Vec<String>>);

    #[async_trait]
    impl super::Hello for Doors {
        async fn tailnet(&self, door: &str) -> Option<Box<dyn Pipe>> {
            self.0.lock().unwrap().push(door.to_owned());
            Some(pipe())
        }

        async fn hello(
            &self,
            _: Box<dyn Pipe>,
            _: &str,
            coming: Coming,
        ) -> Result<Box<dyn Welcomed>, Option<Refusal>> {
            Ok(Box::new(Welcome(coming.comes == ComesAs::Page)))
        }
    }

    /// A door that said welcome, which a go asks nothing; whether it came
    /// as a page.
    struct Welcome(bool);

    #[async_trait]
    impl Welcomed for Welcome {
        async fn ask(&mut self, _: &str, _: Value) -> Result<Value, Option<Refusal>> {
            unreachable!("a go asks nothing")
        }
        async fn ping(&mut self, _: Duration) -> Pinged {
            Pinged::Answered
        }
    }

    #[tokio::test]
    async fn a_go_is_by_a_device_s_own_key_to_a_machine_it_reaches_by_its_record_s_roads() {
        let dir = tempfile::tempdir().unwrap();
        let paired = Paired::open(dir.path(), banda_kernel::PersonId::new()).unwrap();
        let doors = Arc::new(Doors::default());
        paired.goes_by(doors.clone());
        let public = |seed: u8| {
            URL_SAFE_NO_PAD.encode(SecretKey::from_bytes(&[seed; 32]).public().as_bytes())
        };
        let device = |seed: u8, name: &str| {
            (paired.add_as(crate::tests::add(&public(seed), name), None, paired.0.owner))
                .unwrap()
                .id
        };
        let (window, tab) = (device(1, "window"), device(3, "tab"));
        let machine = Machine {
            name: "arc".to_owned(),
            host_key: host(),
            door: Some("https://arc.example.ts.net".to_owned()),
            relay: None,
            device: DeviceId::new(),
        };
        for one in [window, tab] {
            (paired.hand(crate::invited::Owner::machine(), one, vec![machine.clone()])).unwrap();
        }
        // A dial with no relay is the go of the device of its seed's key,
        // by its record's roads: the door here, so no port.
        let go = |seed: u8, host_key: String| paired.go(None, host_key, Seed([seed; 32]), false);
        let went = go(1, host()).await.unwrap();
        assert_eq!(went.reach, Some(Reach::Live { road: Road::Door }));
        assert_eq!(went.port, None);
        assert_eq!(*doors.0.lock().unwrap(), ["https://arc.example.ts.net"]);
        // A seed that is no paired device's key proves no one.
        assert_eq!(go(5, host()).await.unwrap_err().code, Code::Forbidden);
        // A device that calls goes as itself alone.
        let as_tab = paired.go(Some(tab), host(), Seed([1; 32]), false).await;
        assert_eq!(as_tab.unwrap_err().code, Code::Forbidden);
        // A machine it does not reach is no go's.
        let other = URL_SAFE_NO_PAD.encode(SecretKey::from_bytes(&[9; 32]).public().as_bytes());
        assert_eq!(go(1, other).await.unwrap_err().code, Code::NotFound);
        // Each device reads its own state there, and none before a go.
        let reached = |device| paired.reached_with_reach(paired.key_of(device).as_ref());
        let reach = |device| reached(device)[0].reach.clone();
        assert_eq!(reach(window), Some(Reach::Live { road: Road::Door }));
        assert_eq!(reach(tab), None);
        let read = serde_json::to_value(reached(tab)).unwrap();
        assert!(read[0].get("reach").is_none(), "{read}");
        assert_eq!(read[0]["door"], "https://arc.example.ts.net");
        // A removed device's seed proves no one any more.
        (paired.remove(crate::invited::Owner::machine(), tab, None)).unwrap();
        assert_eq!(go(3, host()).await.unwrap_err().code, Code::Forbidden);
    }

    struct Entries(Option<Value>);
    #[async_trait]
    impl Welcomed for Entries {
        async fn ask(&mut self, method: &str, _: Value) -> Result<Value, Option<Refusal>> {
            assert_eq!(method, "network.log");
            self.0.take().ok_or(None)
        }

        async fn ping(&mut self, _: Duration) -> Pinged {
            Pinged::Answered
        }
    }

    /// Between admit and join the other machine still has a network
    /// of its own. The session that will carry the join can end here.
    #[tokio::test]
    async fn a_first_pairing_can_reopen_between_admit_and_join() {
        use crate::invited::Owner;
        use crate::joining::tests::machine;
        use crate::tests::add;

        let (state, here) = machine();
        let (_there, there) = machine();
        let owner = Owner::machine();
        let host = there.host_key_text();
        let key = Seed([1; 32]).secret().public();
        let text = URL_SAFE_NO_PAD.encode(key.as_bytes());
        let local = here
            .add_as(add(&text, "Window"), None, here.0.owner)
            .unwrap()
            .id;
        let remote = there
            .add_as(add(&text, "Window"), None, there.0.owner)
            .unwrap()
            .id;
        assert_ne!(local, remote);
        // A second key is paired here too. Only the first one was
        // ever paired under that ID there.
        let wrong = Seed([2; 32]).secret().public();
        let other = URL_SAFE_NO_PAD.encode(wrong.as_bytes());
        here.add_as(add(&other, "Other"), None, here.0.owner)
            .unwrap();
        let handed = Machine {
            name: "studio".to_owned(),
            host_key: host.clone(),
            device: remote,
            door: Some("https://studio.example".to_owned()),
            relay: None,
        };
        here.hand(owner, local, vec![handed.clone()]).unwrap();
        let entries = here
            .admit(
                owner,
                crate::Admit {
                    host_key: host.clone(),
                    name: handed.name.clone(),
                },
                None,
            )
            .unwrap();
        let here = crate::Paired::open(state.path(), here.0.owner).unwrap();
        assert!(here.awaiting_log(&handed));
        let before = there.entries();
        let said = || Entries(Some(serde_json::json!(&before)));
        assert!(
            here.confirmed_pairing(&mut Entries(None), &host, remote, key)
                .await
                .is_err()
        );
        assert!(
            here.confirmed_pairing(&mut said(), &host, remote, wrong)
                .await
                .is_err()
        );
        assert!(
            here.confirmed_pairing(&mut said(), &host, DeviceId::new(), key)
                .await
                .is_err()
        );
        here.confirmed_pairing(&mut said(), &host, remote, key)
            .await
            .unwrap();
        assert_eq!(here.entries(), entries, "no entry imported before join");
        assert_eq!(here.paired_as(&text, None), Some(local));
        let joined = there.join(owner, entries, None).unwrap();
        // A cut after network.join loses the answer. The next hello
        // still says the ID there, now an alias of the ID here.
        let mut current = Entries(Some(serde_json::json!(&joined.entries)));
        here.confirmed_pairing(&mut current, &host, remote, key)
            .await
            .unwrap();
        assert!(!here.awaiting_log(&handed));
        // The old answer cannot confirm another ID after they have joined.
        assert!(
            here.confirmed_pairing(&mut said(), &host, remote, key)
                .await
                .is_err()
        );
    }

    /// One member still has the old device in its log after the other
    /// let the same key in by a second invitation.
    #[tokio::test]
    async fn a_retry_after_pairing_again_learns_the_new_device_from_the_member() {
        use crate::invited::Owner;
        use crate::joining::tests::{machine, pair};
        use crate::tests::{add, back};

        #[derive(Default)]
        struct Again {
            came: Mutex<Vec<DeviceId>>,
            log: Mutex<Option<Value>>,
            restarted: bool,
        }

        #[async_trait]
        impl super::Hello for Again {
            async fn line(&self, _: &str) -> Option<Box<dyn Pipe>> {
                Some(pipe())
            }

            async fn tailnet(&self, by: &str) -> Option<Box<dyn Pipe>> {
                // The door that answered the new invitation changed.
                let at = if !self.restarted && self.came.lock().unwrap().is_empty() {
                    "https://studio.example"
                } else {
                    "https://new.example"
                };
                (by == at).then(pipe)
            }

            async fn hello(
                &self,
                _: Box<dyn Pipe>,
                _: &str,
                coming: Coming,
            ) -> Result<Box<dyn Welcomed>, Option<Refusal>> {
                self.came.lock().unwrap().push(coming.device);
                Ok(Box::new(Entries(self.log.lock().unwrap().clone())))
            }
        }

        for (signed, reboot, ssh) in [
            (false, false, false),
            (true, false, false),
            (false, true, false),
            (true, true, false),
            (true, false, true),
        ] {
            let (state, here) = machine();
            let (_there, there) = machine();
            let owner = Owner::machine();
            let host = there.host_key_text();
            let seed = Seed([1; 32]);
            let key = URL_SAFE_NO_PAD.encode(seed.secret().public().as_bytes());
            let at = (
                seed.secret().public(),
                crate::dialled::host_of(&host).unwrap(),
            );
            let (_third, third) = machine();
            pair(&here, &third);
            pair(&here, &there);
            if signed {
                there.served_at(vec!["https://studio.example".to_owned()]);
                there.say_doors().unwrap();
            }
            let old = there
                .add_as(add(&key, "Window"), None, there.0.owner)
                .unwrap()
                .id;
            here.take(owner, there.entries()).unwrap();
            let stale = serde_json::json!(there.entries());
            if signed {
                there.served_at(vec!["https://new.example".to_owned()]);
                there.say_doors().unwrap();
            }
            there.remove(owner, old, None).unwrap();
            let new = there
                .add_as(back(add(&key, "Window")), None, there.0.owner)
                .unwrap()
                .id;
            assert_ne!(old, new);
            // The member might never have announced a road. The hand
            // then names the device there, not the one in our own log.
            if !signed {
                here.hand(
                    owner,
                    old,
                    vec![Machine {
                        name: "studio".to_owned(),
                        host_key: host.clone(),
                        device: old,
                        door: Some("https://studio.example".to_owned()),
                        relay: None,
                    }],
                )
                .unwrap();
            }
            let mut handed = here.going_as(None, &host, &seed).unwrap();
            assert_eq!(handed.device, old);
            handed.device = new;
            handed.door = Some("https://new.example".to_owned());
            handed.name = "renamed".to_owned();

            let refused = Reach::Refused {
                code: Code::Revoked,
                why: "removed".to_owned(),
            };
            let doors = Arc::new(Again::default());
            here.goes_by(doors.clone());
            let go = |retry| here.go(None, host.clone(), seed.clone(), retry);
            let word = &here.0.dialler.reaches;
            // Where the member did sign a road, a hand alone never
            // replaces the log, even before a refusal.
            if signed {
                here.hand(owner, old, vec![handed.clone()]).unwrap();
            }
            go(true).await.unwrap();
            assert_eq!(*doors.came.lock().unwrap(), [old]);
            word.set(at, refused.clone());
            let other = Machine {
                host_key: third.host_key_text(),
                ..handed.clone()
            };
            here.hand(owner, old, vec![handed.clone(), other]).unwrap();
            assert_eq!(go(false).await.unwrap().reach, Some(refused.clone()));
            assert_eq!(*doors.came.lock().unwrap(), [old]);
            // A retry can prove the new id to catch up, never go live on
            // its own word if it cannot get the log.
            let tried = go(true).await.unwrap();
            assert_eq!(*doors.came.lock().unwrap(), [old, new]);
            assert_eq!(
                tried.reach,
                Some(refused.clone()),
                "no answer to network.log"
            );
            // Even a signed log with no new pairing proves nothing.
            *doors.log.lock().unwrap() = Some(stale);
            assert_eq!(go(true).await.unwrap().reach, Some(refused.clone()));
            assert_eq!(here.paired_as(&key, None), Some(old));
            assert_eq!(go(false).await.unwrap().reach, Some(refused));
            let (active, doors) = if reboot {
                // A restart loses the refusal. With no signed road the
                // first go uses the hand, but still needs the log. With
                // one, it tries that old address first, now silent.
                let restarted = crate::Paired::open(state.path(), here.0.owner).unwrap();
                let retry = Arc::new(Again {
                    restarted: true,
                    ..Again::default()
                });
                restarted.goes_by(retry.clone());
                let first = restarted
                    .go(None, host.clone(), seed.clone(), false)
                    .await
                    .unwrap();
                assert!(matches!(first.reach, Some(Reach::Away { .. })));
                let expected = if signed { vec![] } else { vec![new] };
                assert_eq!(*retry.came.lock().unwrap(), expected);
                assert_eq!(restarted.paired_as(&key, None), Some(old));
                (restarted, retry)
            } else {
                (here, doors)
            };
            if !reboot {
                handed.relay = Some("https://relay.example".to_owned());
                active.hand(owner, old, vec![handed.clone()]).unwrap();
            }
            let line = || active.line_as(doors.as_ref(), &handed, &seed, 9);
            if ssh {
                // The SSH login knows the new ID. The stale log
                // cannot yet confirm that it belongs to this key.
                assert!(line().await.is_err());
                assert_eq!(active.paired_as(&key, None), Some(old));
            }
            *doors.log.lock().unwrap() = Some(serde_json::json!(there.entries()));
            if ssh {
                assert!(line().await.is_ok());
            } else {
                let tried = active
                    .go(None, host.clone(), seed.clone(), true)
                    .await
                    .unwrap();
                assert_eq!(tried.reach, Some(Reach::Live { road: Road::Door }));
            }
            assert_eq!(active.paired_as(&key, None), Some(new));
            assert_eq!(doors.came.lock().unwrap().last(), Some(&new));
            // Only the hand naming the new id at a member comes back.
            // Its name and second road survive the change and a restart.
            let opened = crate::Paired::open(state.path(), active.0.owner).unwrap();
            for paired in [&active, &opened] {
                assert_eq!(paired.paired_now(new).unwrap().machines, [handed.clone()]);
                assert_eq!(paired.going_as(None, &host, &seed).unwrap(), handed);
            }
        }
    }

    /// Doors that answer each hello in turn as set, and the doors asked.
    #[derive(Default)]
    struct Answers {
        said: Mutex<Vec<Result<(), Option<Refusal>>>>,
        asked: Mutex<Vec<String>>,
    }

    #[async_trait]
    impl super::Hello for Answers {
        async fn tailnet(&self, door: &str) -> Option<Box<dyn Pipe>> {
            self.asked.lock().unwrap().push(door.to_owned());
            Some(pipe())
        }

        async fn hello(
            &self,
            _: Box<dyn Pipe>,
            _: &str,
            coming: Coming,
        ) -> Result<Box<dyn Welcomed>, Option<Refusal>> {
            // This machine signs by its host key, as no page.
            assert!(coming.comes == ComesAs::Machine && (coming.sign)(b"hello").len() == 64);
            self.said.lock().unwrap().remove(0)?;
            Ok(Box::new(Welcome(false)))
        }
    }

    #[tokio::test]
    async fn this_machine_goes_by_the_one_rule_and_a_door_s_refusal_hides_no_road_after_it() {
        let dir = tempfile::tempdir().unwrap();
        let paired = Paired::open(dir.path(), banda_kernel::PersonId::new()).unwrap();
        let device = DeviceId::of_machine(&paired.host_key_text());
        let doors = |doors: &[&str]| {
            doors
                .iter()
                .map(|door| door.to_string())
                .collect::<Vec<_>>()
        };
        let go = |doors: Vec<String>| {
            let paired = paired.clone();
            async move { paired.as_machine(&host(), device, &doors, None).await }
        };
        // No hello lent yet: away, and nothing dialled.
        let Err(Gone::Away { why, .. }) = go(doors(&["https://arc"])).await else {
            panic!("not away")
        };
        assert_eq!(why, "this engine goes to no machine yet");
        let answers = Arc::new(Answers::default());
        paired.goes_by(answers.clone());
        // A stale name's door refuses, unsigned or `forbidden`: the next
        // door is asked, and its welcome is the go's.
        let forbidden = Refusal::forbidden("Not a member here.");
        *answers.said.lock().unwrap() = vec![Err(Some(forbidden.clone())), Err(None), Ok(())];
        let welcomed = go(doors(&["https://stale", "https://old", "https://arc"])).await;
        let welcomed: Box<dyn std::any::Any> = welcomed.unwrap();
        let welcomed = welcomed.downcast::<Welcome>().unwrap();
        assert!(!welcomed.0, "this machine comes as no page");
        let asked = std::mem::take(&mut *answers.asked.lock().unwrap());
        assert_eq!(asked, ["https://stale", "https://old", "https://arc"]);
        // A `revoked` the host key signed ends it: no road after it.
        let revoked = Refusal::new(Code::Revoked, "This device was removed from this machine.");
        *answers.said.lock().unwrap() = vec![Err(Some(revoked))];
        let gone = go(doors(&["https://arc", "https://arc2"])).await;
        assert!(matches!(gone, Err(Gone::Refused(refused)) if refused.code == Code::Revoked));
        assert_eq!(answers.asked.lock().unwrap().len(), 1);
        // A door's `forbidden` goes on to the relay, which this machine
        // has none of here: away, with every road's word.
        *answers.said.lock().unwrap() = vec![Err(Some(forbidden))];
        let Err(Gone::Away { why, last }) = go(doors(&["https://arc"])).await else {
            panic!("not away")
        };
        assert_eq!(
            why,
            "Not a member here.; this machine names no relay to reach it by its key: name the same one in both machines' machine.toml"
        );
        let last = last.map(|last| last.message);
        assert_eq!(
            last.as_deref(),
            Some("Not a member here."),
            "the door's word stands"
        );
    }
}
