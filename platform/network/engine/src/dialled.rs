//! The other end of the door by the host key (ADR 0177, decision 4): this
//! machine's window dials another machine by its host key, through its
//! own engine, as main cannot speak iroh itself. Main says which machine,
//! at which relay, and hands the seed of its device key (`network.dial`):
//! the engine answers a port of its loopback, the one for that machine
//! for the rest of its run, and carries each TCP connection made there as
//! one stream to that machine's door, so the page reaches it as it
//! reaches a door through ssh's forward.
//!
//! The dialler's iroh key is the device key, not this machine's host key:
//! a relay that lets in a team's devices knows them by it (decision 6),
//! and this machine's own door, at the same relay by its host key, is not
//! pushed out by a second endpoint of the same key. One endpoint is kept
//! for each device key and relay, made at the first dial, with the last
//! word its relay said of it: a dial is refused where the relay refuses
//! that key, and made anew at the next, so a key its list took in since
//! is let in at once. One QUIC connection is kept for each machine. A
//! dial replaces an idle connection, leaving one carrying streams alone
//! (#2773). A road held through the relay has a [`Lease`] on it: it closes
//! as the last of those goes, and nothing outside this module closes it.
//! A stream that gets no answer in time still closes it: a road that died
//! is not waited out until QUIC's idle timeout.
//!
//! An invitation gets its own port until pairing ends, including when
//! the relay admits the device's key alone (see [`invitation`]).
//!
//! The seed is held in memory alone, for the engine's run: never written,
//! never logged, and [`Seed`] prints nothing of itself.
//!
//! A machine dialled with the device this window is there, a machine of a
//! team where the Person is a member, is a [`TeamDoor`]: this engine
//! comes to its door as that device, by the seed's key, to carry the
//! Person's Quiet there (#2867). So is one main says it reached at its
//! door on the tailnet (`network.team_door`, [`TeamAt`]): the same record,
//! by the same writer, with that door beside its relay. Only those main
//! said in this run are.

mod invitation;
mod slot;

pub(crate) use slot::Lease;

use crate::going::{Reach, Reaches};
use crate::key_bytes;
use crate::pipe::Owned;
use crate::relayed::{ALPN, Closes, GONE, endpoint, piped};
use banda_kernel::devices::Pipe;
use banda_kernel::{Code, DeviceId, Refusal};
use banda_link::ANSWERS_WITHIN;
use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use iroh::endpoint::Connection;
use iroh::{Endpoint, EndpointAddr, PublicKey, RelayUrl, SecretKey, Watcher};
use schemars::JsonSchema;
use serde::{Deserialize, Deserializer, Serialize};
use slot::Slot;
use std::collections::HashMap;
use std::fmt;
use std::net::{Ipv4Addr, SocketAddr};
use std::sync::Arc;
use std::time::Duration;
use tokio::net::TcpListener;
use tokio::sync::{Mutex, watch};
use ts_rs::TS;

/// A machine to dial by its host key (`network.dial`).
#[derive(Debug, Deserialize, JsonSchema, TS)]
#[ts(export, export_to = "network/")]
pub struct Dial {
    /// The machine's host key, public: Ed25519, as base64url.
    pub(crate) host_key: String,
    /// The relay it is reached through, as its `hosts.toml` entry names
    /// it: `https://relay.banda.so`. None for the device's go (#3045):
    /// by the roads its record gives, the door on the tailnet first, and
    /// with the state it is left in there (`reach`).
    #[serde(default)]
    #[ts(optional)]
    pub(crate) relay: Option<String>,
    /// The seed of the device key this window dials by: Ed25519's 32
    /// bytes, as base64url. Held in memory alone, for this run.
    #[schemars(with = "String")]
    #[ts(type = "string")]
    pub(crate) seed: Seed,
    /// The device this window is at that machine, where it is a machine
    /// of a team the Person is a member of, and the name the window calls
    /// it by: this engine comes to its door as that device, to carry the
    /// Person's Quiet there (#2867). None where it is not, or not known yet.
    #[serde(default)]
    #[ts(optional)]
    pub(crate) team: Option<DialledTeam>,
    /// With no relay, the Person asks again: a machine that refused this
    /// device, or one away and waiting, is dialled now. Only a Person's
    /// gesture says it, or a window that paired this device there anew,
    /// as what refused it may have changed.
    #[serde(default)]
    #[ts(as = "Option<bool>", optional)]
    pub(crate) retry: bool,
    /// The secret of the invitation this dial goes by, as base64url, where
    /// the device is not paired there yet: it dials by the pass key the
    /// secret makes, which the machine names to its relay while the
    /// invitation is open, in place of `seed`'s (#4960); refused there,
    /// by `seed`'s, as a relay that keeps its own list may hold it. None
    /// for any other dial.
    #[serde(default)]
    #[schemars(with = "Option<String>")]
    #[ts(optional, as = "Option<String>")]
    pub(crate) pass: Option<Pass>,
}

/// A machine dialled as a machine of a team (`Dial::team`).
#[derive(Debug, Deserialize, JsonSchema, TS)]
#[ts(export, export_to = "network/")]
pub struct DialledTeam {
    pub(crate) device: DeviceId,
    pub(crate) name: String,
}

/// A team's machine the window reached at its door on the tailnet
/// (`network.team_door`), as main says it: where the window is that
/// device, by its key, so this engine comes to that door too.
#[derive(Debug, Deserialize, JsonSchema, TS)]
#[ts(export, export_to = "network/")]
pub struct TeamAt {
    /// The machine's host key, public: Ed25519, as base64url.
    pub(crate) host_key: String,
    /// Its door on the tailnet, as this device keeps it:
    /// `https://<name>.<tailnet>.ts.net`.
    pub(crate) door: String,
    /// The seed of the device key this window comes there by, as with a
    /// dial: held in memory alone, for this run.
    #[schemars(with = "String")]
    #[ts(type = "string")]
    pub(crate) seed: Seed,
    pub(crate) team: DialledTeam,
}

/// Where a machine dialled is reached here.
#[derive(Debug, Serialize, JsonSchema, TS)]
#[ts(export, export_to = "network/")]
pub struct Dialled {
    /// The port of this machine's loopback that carries each connection
    /// to its door: always with a relay; with none, where the go reached
    /// it through its relay.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub(crate) port: Option<u16>,
    /// With no relay, where the go left the device at that machine.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub(crate) reach: Option<Reach>,
}

/// The seed of a device's key, Ed25519's 32 bytes, as main hands it with
/// a dial: base64url on the wire, and nothing of it in any print.
#[derive(Clone)]
pub struct Seed(pub(crate) [u8; 32]);

impl Seed {
    /// The device's key, of this seed.
    pub(crate) fn secret(&self) -> SecretKey {
        SecretKey::from_bytes(&self.0)
    }

    /// The device's public key, as base64url.
    pub(crate) fn public_text(&self) -> String {
        URL_SAFE_NO_PAD.encode(self.secret().public().as_bytes())
    }

    /// What signs as the device of this seed's key.
    pub(crate) fn signer(&self) -> Signer {
        let key = self.secret();
        Box::new(move |said| key.sign(said).to_bytes().to_vec())
    }
}

impl fmt::Debug for Seed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Seed(…)")
    }
}

impl<'de> Deserialize<'de> for Seed {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        secret_bytes(deserializer, "seed").map(Seed)
    }
}

/// 32 secret bytes `what` is handed as, in base64url: its error says what
/// it is, never what was sent.
fn secret_bytes<'de, D: Deserializer<'de>>(
    deserializer: D,
    what: &str,
) -> Result<[u8; 32], D::Error> {
    key_bytes(&String::deserialize(deserializer)?)
        .ok_or_else(|| serde::de::Error::custom(format!("`{what}` is not 32 bytes in base64url")))
}

/// An invitation's secret, as a dial is handed it: the seed of the pass
/// it makes is dialled by, and nothing of it is in any print.
#[derive(Clone)]
pub struct Pass([u8; 32]);

impl Pass {
    /// The seed of the pass key this secret makes.
    pub(crate) fn seed(&self) -> Seed {
        Seed(crate::vouched::pass_seed(&self.0))
    }
}

impl fmt::Debug for Pass {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Pass(…)")
    }
}

impl<'de> Deserialize<'de> for Pass {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        secret_bytes(deserializer, "pass").map(Pass)
    }
}

/// A machine dialled: whose device key dials, the machine's host key and
/// the relay it is reached through.
type Line = (PublicKey, PublicKey, RelayUrl);

/// The ports, endpoints and connections this engine dials other machines
/// on, for its run.
#[derive(Default)]
pub(crate) struct Dialler {
    /// How long a dial waits for the relay's word: [`STATUS_WITHIN`]
    /// unless a test sets it.
    status_within: Option<Duration>,
    /// How long a stream waits for the machine: [`ANSWERS_WITHIN`]
    /// unless a test sets it.
    answers_within: Option<Duration>,
    ports: Mutex<HashMap<Line, u16>>,
    endpoints: Mutex<HashMap<(PublicKey, RelayUrl), Kept>>,
    /// Each machine's connection, in a slot of its own: one being made
    /// holds its machine's slot alone.
    connections: Mutex<HashMap<Line, Arc<Slot>>>,
    /// The machines dialled, or reached at their door on the tailnet,
    /// with the device this window is there, by their host keys: the seed
    /// of its key, and the line a stream to their door through their
    /// relay takes, where one was dialled.
    teams: std::sync::Mutex<HashMap<PublicKey, (Seed, Option<Line>)>>,
    /// The same, as this engine's carrier of the Quiet reads them.
    team_doors: watch::Sender<Vec<TeamDoor>>,
    /// Where each device of this engine stands at each machine, as its
    /// last go there found it (#3045): a line refused, or away and
    /// waiting, opens no connection.
    pub(crate) reaches: Reaches,
    /// The seed of the key this machine's window last dialled or went by,
    /// for a ping as that window (`network.ping`): in memory alone.
    window: std::sync::Mutex<Option<Seed>>,
    /// The lines dialled by an invitation's pass (#4960).
    passes: std::sync::Mutex<Passes>,
    /// Taken by a dial by a pass and by its letting go, one at a time.
    pass_turn: Mutex<()>,
    /// A test's: the addresses the machine is found at besides its relay.
    #[cfg(test)]
    near: std::sync::Mutex<Vec<SocketAddr>>,
}

/// The lines dialled by invitations' passes (#4960).
#[derive(Default)]
struct Passes {
    /// Each line, with when it goes: as long as pairing takes after its
    /// last dial, by when its invitation is used or out of time. Its
    /// endpoint and port go then.
    lines: HashMap<Line, invitation::Waiting>,
    /// Every key dialled by as a pass this run.
    keys: std::collections::HashSet<PublicKey>,
}

impl Passes {
    /// Whether a line still goes by the pass `key` at `relay`.
    fn go_by(&self, key: &PublicKey, relay: &RelayUrl) -> bool {
        (self.lines.keys()).any(|one| one.0 == *key && one.2 == *relay)
    }
}

/// A machine dialled with the device this window is there: a machine of a
/// team where the Person is a member (#2867), which this engine comes to
/// as that device.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TeamDoor {
    /// Its host key, base64url, as its door proves it.
    pub host_key: String,
    /// The device this window is there.
    pub device: DeviceId,
    /// Its name, as this machine's window calls it.
    pub name: String,
    /// Its door on the tailnet, where main last said the window reached
    /// it there.
    pub door: Option<String>,
    /// How many connections to it were made in this run, through its
    /// relay or as main said at its door: one more each time it is
    /// reached again.
    pub reached: u64,
}

/// What signs as the device a [`TeamDoor`] names, by its key.
pub type Signer = Box<dyn Fn(&[u8]) -> Vec<u8> + Send + Sync>;

/// The last word a relay said of an endpoint: none yet, let in, or
/// refused with its reason. Kept, as iroh's own status forgets a refusal
/// while it tries again.
type Word = Option<Result<(), String>>;

/// An endpoint kept, the last word its relay said of it, and the refusal
/// its relay said of the one it was made anew for: it stands until this
/// one's relay says a word.
type Kept = (Endpoint, watch::Receiver<Word>, Option<String>);

/// Follows what the relay says of `endpoint` into `word`, until it closes.
async fn follow(endpoint: Endpoint, word: watch::Sender<Word>) {
    let mut status = endpoint.home_relay_status();
    loop {
        let now = status.get();
        if let Some(reason) = now.iter().find_map(|one| one.auth_denied_reason()) {
            word.send_replace(Some(Err(reason.to_owned())));
        } else if now.iter().any(|one| one.is_connected()) {
            word.send_replace(Some(Ok(())));
        }
        tokio::select! {
            changed = status.updated() => if changed.is_err() { return },
            () = endpoint.closed() => return,
        }
    }
}

/// A new endpoint of `seed`'s key at `relay`, and what its relay says of
/// it, followed until it closes.
async fn made(seed: &Seed, relay: &RelayUrl) -> Result<(Endpoint, watch::Receiver<Word>), String> {
    let made = endpoint(&seed.0, relay.clone(), Vec::new())
        .await
        .map_err(|error| error.to_string())?;
    let (said, word) = watch::channel(None);
    tokio::spawn(follow(made.clone(), said));
    Ok((made, word))
}

/// What the relay says of the endpoint `word` follows: at once where it
/// said it already, or what it says within `within`; none if nothing by
/// then.
async fn said(mut word: watch::Receiver<Word>, within: Duration) -> Word {
    let _ = tokio::time::timeout(within, word.wait_for(Option::is_some)).await;
    word.borrow().clone()
}

/// The words iroh-relay's own list refuses a key in.
const NOT_AUTHORIZED: &str = "not authorized";

/// How a device goes to a machine, which says what it is told where
/// Banda's relay does not know it ([`refused`]).
#[derive(Clone, Copy)]
enum Goes {
    /// By its own key, as one that may not be paired there yet.
    New,
    /// By its own key, to a machine outside its own network (handed,
    /// brought over ssh, or a team's): it has an id there already.
    Apart,
    /// By an invitation, whose link does not say whom it is for.
    Invited,
}

impl Goes {
    /// By its own key, to a machine `apart` from its own network or not.
    fn by_key(apart: bool) -> Self {
        if apart { Self::Apart } else { Self::New }
    }
}

/// The relay at `relay` refuses this device for `reason`, in words that
/// say what to do. Where Banda's relay does not know it, a new one is
/// paired first, after which its network vouches for it (ADR 0177,
/// decision 6). One that `goes` apart from its own network may be a
/// member's device there, which no engine here knows (ADR 0179, decision
/// 15): its machine names it while it is paired there (#5168), so it was
/// removed, or that machine cannot name it: its Banda is from before it
/// did, or it has no place left. A new invitation pairs it again, in its
/// row (#5166). An invitation is refused as one that is not there, with no
/// key to put in a list. A tailnet is the way that is left for both. Where
/// iroh-relay's own list refused it, the key is put in that list by hand.
fn refused(relay: &RelayUrl, reason: &str, goes: Goes) -> Refusal {
    let at = relay.host_str().unwrap_or("The relay");
    if crate::vouched::unknown(relay, reason) {
        return match goes {
            Goes::New => Refusal::forbidden(
                "That machine does not let this device in over the internet yet. If this device \
                 is new, pair it by a new invitation from that machine, or over your tailnet.",
            ),
            Goes::Apart => Refusal::forbidden(
                "That machine does not let this device in over the internet. It may have been \
                 removed there: an admin of that machine sees in its Settings → Devices whether \
                 it is still paired. If it is not, ask for a new invitation. If it is, come in \
                 over a tailnet the two share.",
            ),
            Goes::Invited => Refusal::not_found(
                "That machine does not take this invitation over the internet. It may be used \
                 already or out of time: ask for a new one, or make one if the machine is yours. \
                 If a new one is refused too, open it over a tailnet you share with that machine.",
            ),
        };
    }
    Refusal::forbidden(match reason {
        NOT_AUTHORIZED => {
            format!("{at} refuses this device: its key is not in the relay's list ({reason})")
        }
        _ => format!("{at} refuses this device ({reason})"),
    })
}

/// The machine `host_key` (base64url) names.
pub(crate) fn host_of(host_key: &str) -> Result<PublicKey, Refusal> {
    banda_link::key_of(host_key)
        .map_err(|_| Refusal::invalid("`host_key` is not an Ed25519 key in base64url."))
}

/// Why a connection is closed for the next stream to dial anew: the
/// window dialled again, or a stream on it was not answered.
const AGAIN: iroh::endpoint::VarInt = iroh::endpoint::VarInt::from_u32(3);

/// How long a dial waits for the relay to let this device in, or refuse
/// it, before it answers the port.
const STATUS_WITHIN: Duration = Duration::from_secs(5);

/// The line `seed`'s key dials the machine of `host_key` (base64url) on,
/// at `relay`.
fn line(seed: &Seed, host_key: &str, relay: &str) -> Result<Line, Refusal> {
    let host = host_of(host_key)?;
    let relay: RelayUrl = relay
        .parse()
        .map_err(|_| Refusal::invalid("`relay` is not a relay's address."))?;
    Ok((seed.secret().public(), host, relay))
}

impl Dialler {
    /// Keeps `seed` as the key this machine's window goes by.
    pub(crate) fn handed(&self, seed: &Seed) {
        *self.window.lock().unwrap() = Some(seed.clone());
    }

    /// The seed of the key this machine's window last went by in this
    /// run, if it went.
    pub(crate) fn window_seed(&self) -> Option<Seed> {
        self.window.lock().unwrap().clone()
    }

    /// The loopback port that carries each connection to the door of the
    /// machine of `host_key` (base64url), at `relay`, dialled by `seed`'s
    /// key: the one it had, or a new one. Nothing is dialled yet: the
    /// first connection to the port dials. A `team`'s machine comes with
    /// whether this device reaches it apart from its network ([`refused`]).
    pub(crate) async fn port(
        self: &Arc<Self>,
        seed: Seed,
        host_key: &str,
        relay: &str,
        team: Option<(DialledTeam, bool)>,
    ) -> Result<u16, Refusal> {
        let line = line(&seed, host_key, relay)?;
        let apart = match team {
            Some((team, apart)) => {
                self.team(&line, &seed, host_key, team);
                apart
            }
            None => false,
        };
        self.port_of(seed, line, Goes::by_key(apart)).await
    }

    /// The port of `line`, dialled by `seed`'s key, which `goes` so.
    async fn port_of(self: &Arc<Self>, seed: Seed, line: Line, goes: Goes) -> Result<u16, Refusal> {
        self.start_dial(&seed, &line, goes).await?;
        self.bind(seed, line).await
    }

    async fn start_dial(&self, seed: &Seed, line: &Line, goes: Goes) -> Result<(), Refusal> {
        // Asked at each dial: one it refused after the last dial answered
        // is told now, and where it refused the key, it is asked again by
        // an endpoint made anew, as a key its list took in since is let in.
        let (_, word, before) = (self.endpoint(seed, line, true).await).map_err(crate::internal)?;
        // A port it has answers at once, unless the relay refused since;
        // a new one, or a relay asked again, waits a moment for its word.
        let within = if before.is_none() && self.ports.lock().await.contains_key(line) {
            Duration::ZERO
        } else {
            self.status_within.unwrap_or(STATUS_WITHIN)
        };
        self.relay_word(line, word, before, within, goes).await?;
        // A dial may be another caller's while the window is still live.
        self.forget(line, b"dialled again", true).await;
        Ok(())
    }

    /// The loopback port of the machine of `host_key` at `relay`, dialled
    /// by `seed`'s key. It dials nothing: the connection a go just made
    /// there carries its first stream.
    pub(crate) async fn port_kept(
        self: &Arc<Self>,
        seed: Seed,
        host_key: &str,
        relay: &str,
    ) -> Result<u16, Refusal> {
        let line = line(&seed, host_key, relay)?;
        self.bind(seed, line).await
    }

    /// The same for a road held there as `team`, kept as a [`TeamDoor`]
    /// too, as [`Dialler::port`] keeps it: the connection is kept for as
    /// long as the [`Lease`] is.
    pub(crate) async fn port_held(
        self: &Arc<Self>,
        seed: Seed,
        host_key: &str,
        relay: &str,
        team: DialledTeam,
    ) -> Result<(u16, Lease), Refusal> {
        let line = line(&seed, host_key, relay)?;
        self.team(&line, &seed, host_key, team);
        let lease = Lease::of(self.slot(&line).await);
        Ok((self.bind(seed, line).await?, lease))
    }

    /// The port that carries `line`'s connections: the one it had, or a
    /// new one.
    async fn bind(self: &Arc<Self>, seed: Seed, line: Line) -> Result<u16, Refusal> {
        let mut ports = self.ports.lock().await;
        if let Some(port) = ports.get(&line) {
            return Ok(*port);
        }
        let listener = TcpListener::bind(SocketAddr::from((Ipv4Addr::LOCALHOST, 0)))
            .await
            .map_err(crate::internal)?;
        let port = listener.local_addr().map_err(crate::internal)?.port();
        ports.insert(line.clone(), port);
        tracing::info!(machine = %line.1.fmt_short(), relay = %line.2, port, "a machine is dialled by its host key from this port");
        let carrier = tokio::spawn(self.clone().carry(listener, seed, line.clone()));
        {
            let mut passes = self.passes.lock().unwrap();
            if let Some(waiting) = passes.lines.get_mut(&line) {
                waiting.carrier = Some(carrier.abort_handle());
            }
        }
        Ok(port)
    }

    /// What `line`'s relay said of this key, `word`, within `within`: a
    /// relay asked again that says nothing in time refuses as `before`.
    async fn relay_word(
        &self,
        line: &Line,
        word: watch::Receiver<Word>,
        before: Option<String>,
        within: Duration,
        goes: Goes,
    ) -> Result<(), Refusal> {
        match (said(word, within).await, before) {
            (Some(Err(reason)), _) | (None, Some(reason)) => Err(refused(&line.2, &reason, goes)),
            _ => Ok(()),
        }
    }

    /// A pipe to the door of the machine of `host_key` through `relay`,
    /// dialled by `seed`'s key, for a go; else why not, in the relay's
    /// words where it refuses this device ([`refused`]).
    pub(crate) async fn relay_pipe(
        &self,
        seed: &Seed,
        host_key: &str,
        relay: &str,
        apart: bool,
    ) -> Result<Box<dyn Pipe>, String> {
        let line = line(seed, host_key, relay).map_err(|refusal| refusal.message)?;
        let (_, word, before) = self.endpoint(seed, &line, true).await?;
        let within = self.status_within.unwrap_or(STATUS_WITHIN);
        (self
            .relay_word(&line, word, before, within, Goes::by_key(apart))
            .await)
            .map_err(|refusal| refusal.message)?;
        Ok(Box::new(self.answered(self.stream(seed, &line)).await?))
    }

    /// What `opened` gives within the time a stream waits for the machine;
    /// else why not, in the words a go says it.
    async fn answered<T>(
        &self,
        opened: impl Future<Output = Result<T, String>>,
    ) -> Result<T, String> {
        let within = self.answers_within.unwrap_or(ANSWERS_WITHIN);
        match tokio::time::timeout(within, opened).await {
            Ok(Ok(opened)) => Ok(opened),
            Ok(Err(why)) => Err(format!("its relay carried nothing to it: {why}")),
            Err(_) => Err("it did not answer through its relay in time".to_owned()),
        }
    }

    /// Where `line`'s machine is found: its relay, and in a test the
    /// addresses it sets.
    fn at(&self, line: &Line) -> EndpointAddr {
        let at = EndpointAddr::new(line.1).with_relay_url(line.2.clone());
        #[cfg(test)]
        let at = (self.near.lock().unwrap().iter()).fold(at, |at, near| at.with_ip_addr(*near));
        at
    }

    /// A pipe to the door of the machine of `host_key` through `relay`,
    /// dialled by `seed`'s key for a ping, which keeps nothing: on a
    /// connection of its own, closed as the pipe drops, from the endpoint
    /// kept for that key where its relay lets it in now, else from one of
    /// its own, asked anew and closed with it. No connection, endpoint,
    /// reach or count kept here changes; else why not, as
    /// [`Self::relay_pipe`] says it.
    ///
    /// The relay carries for the newest client of a key, and for the one
    /// before again as that one leaves (iroh-relay's `Clients`): one kept
    /// that the relay lets in later than the ping's own carries in its
    /// place, and the ping ends unanswered, never the window's go.
    pub(crate) async fn ping_pipe(
        &self,
        seed: &Seed,
        host_key: &str,
        relay: &str,
        apart: bool,
    ) -> Result<Box<dyn Pipe>, String> {
        let line = line(seed, host_key, relay).map_err(|refusal| refusal.message)?;
        let (device, _, relay) = &line;
        let kept = (self.endpoints.lock().await.get(&(*device, relay.clone())))
            .filter(|(kept, word, _)| !kept.is_closed() && *word.borrow() == Some(Ok(())))
            .map(|(kept, word, _)| (kept.clone(), word.clone()));
        let (endpoint, word, made) = match kept {
            Some((kept, word)) => (kept, word, None),
            None => {
                let (made, word) = made(seed, relay).await?;
                (made.clone(), word, Some(made))
            }
        };
        let went = async {
            let within = self.status_within.unwrap_or(STATUS_WITHIN);
            (self
                .relay_word(&line, word, None, within, Goes::by_key(apart))
                .await)
                .map_err(|refusal| refusal.message)?;
            self.answered(async {
                let connection = (endpoint.connect(self.at(&line), ALPN).await)
                    .map_err(|error| error.to_string())?;
                let (send, recv) =
                    (connection.open_bi().await).map_err(|error| error.to_string())?;
                Ok((connection, send, recv))
            })
            .await
        };
        match went.await {
            Ok((connection, send, recv)) => Ok(Box::new(Owned {
                _by: Closes(connection, made),
                stream: piped(send, recv),
            })),
            Err(why) => {
                if let Some(made) = made {
                    made.close().await;
                }
                Err(why)
            }
        }
    }

    /// Carries each connection `listener` takes to the door of `line`'s
    /// machine, one stream each.
    async fn carry(self: Arc<Self>, listener: TcpListener, seed: Seed, line: Line) {
        while let Ok((tcp, _)) = listener.accept().await {
            let (dialler, seed, line) = (self.clone(), seed.clone(), line.clone());
            tokio::spawn(async move {
                let within = dialler.answers_within.unwrap_or(ANSWERS_WITHIN);
                let stream = tokio::time::timeout(within, dialler.stream(&seed, &line));
                match stream
                    .await
                    .unwrap_or_else(|_| Err("not in time".to_owned()))
                {
                    Ok(mut pipe) => {
                        let mut tcp = tcp;
                        let _ = tokio::io::copy_bidirectional(&mut tcp, &mut pipe).await;
                    }
                    Err(error) => {
                        tracing::info!(%error, machine = %line.1.fmt_short(), "a machine dialled by its host key did not answer");
                        // One that carried no stream may carry nothing more
                        // yet not have closed: the next stream dials anew.
                        dialler.forget(&line, b"did not answer", false).await;
                    }
                }
            });
        }
    }

    /// Keeps `line`'s machine as a [`TeamDoor`], dialled with `seed` as
    /// `device`, by `name`.
    fn team(&self, line: &Line, seed: &Seed, host_key: &str, team: DialledTeam) {
        (self.teams.lock().unwrap()).insert(line.1, (seed.clone(), Some(line.clone())));
        self.said(host_key, team, None);
    }

    /// Keeps the machine main says the window reached at its door on the
    /// tailnet as a [`TeamDoor`] there, reached once more, and its relay's
    /// line where it was dialled. Refused for what is no host key or no
    /// door's address.
    pub(crate) fn team_at(&self, at: TeamAt) -> Result<(), Refusal> {
        let TeamAt {
            host_key,
            door,
            seed,
            team,
        } = at;
        let host = host_of(&host_key)?;
        if crate::door_at(&door).is_none() {
            return Err(Refusal::invalid(
                "`door` is no door's address: https://<name>.<tailnet>.ts.net.",
            ));
        }
        (self.teams.lock().unwrap().entry(host))
            .and_modify(|(was, _)| *was = seed.clone())
            .or_insert((seed, None));
        self.said(&host_key, team, Some(door));
        Ok(())
    }

    /// Keeps `host_key`'s machine as a [`TeamDoor`] where the window is
    /// `team`'s device, with the door on the tailnet main is live `at`
    /// now: reached once more there, or none where main dialled its relay,
    /// as it does once that door is silent. Dialled again as it was, as
    /// each go of the window's is, it wakes no one.
    fn said(&self, host_key: &str, team: DialledTeam, at: Option<String>) {
        let DialledTeam { device, name } = team;
        let reached = u64::from(at.is_some());
        self.team_doors.send_if_modified(|doors| {
            match doors.iter_mut().find(|door| door.host_key == host_key) {
                Some(door) => {
                    let was = door.clone();
                    (door.device, door.name, door.door) = (device, name, at);
                    door.reached += reached;
                    *door != was
                }
                None => {
                    doors.push(TeamDoor {
                        host_key: host_key.to_owned(),
                        device,
                        name,
                        door: at,
                        reached,
                    });
                    true
                }
            }
        });
    }

    /// The machines dialled with the device this window is there, now and
    /// as they change.
    pub(crate) fn team_doors(&self) -> watch::Receiver<Vec<TeamDoor>> {
        self.team_doors.subscribe()
    }

    /// What signs as the device of the [`TeamDoor`] of `host_key`, by its
    /// key, and that key at that machine; none for a machine main said
    /// nothing of.
    pub(crate) fn team_signer(&self, host_key: &str) -> Option<(Signer, crate::going::At)> {
        let host = host_of(host_key).ok()?;
        let (seed, _) = self.teams.lock().unwrap().get(&host).cloned()?;
        Some((seed.signer(), (seed.secret().public(), host)))
    }

    /// One pipe to the door of the [`TeamDoor`] of `host_key` through its
    /// relay, on the connection kept for it. None for a machine not
    /// dialled so, or that does not answer in time.
    pub(crate) async fn to_team(&self, host_key: &str) -> Option<Box<dyn Pipe>> {
        let host = host_of(host_key).ok()?;
        let (seed, line) = self.teams.lock().unwrap().get(&host).cloned()?;
        let line = line?;
        let within = self.answers_within.unwrap_or(ANSWERS_WITHIN);
        let stream = tokio::time::timeout(within, self.stream(&seed, &line));
        Some(Box::new(stream.await.ok()?.ok()?))
    }

    /// A new stream to `line`'s machine, on its connection, made where
    /// there is none or it ended.
    async fn stream(&self, seed: &Seed, line: &Line) -> Result<impl Pipe + use<>, String> {
        let connection = {
            let slot = self.slot(line).await;
            // Read as it is asked, before it waits for a dial under way.
            let let_go = slot.now().let_go;
            let _dialling = slot.dialling.lock().await;
            // The door may have refused a live session on another
            // road. Even a cached connection is then no way in.
            if let Some(Reach::Refused { why, .. }) = self.reaches.of(&(line.0, line.1)) {
                return Err(why);
            }
            let live = slot.now().take(let_go);
            match live {
                Some(live) => live,
                None => {
                    let made = Arc::new(self.connect(seed, line).await?);
                    slot.now().keep(&made, let_go);
                    made
                }
            }
        };
        Self::stream_on(connection).await
    }

    async fn stream_on(connection: Arc<Connection>) -> Result<impl Pipe, String> {
        let (send, recv) = connection
            .open_bi()
            .await
            .map_err(|error| error.to_string())?;
        Ok(Owned {
            _by: connection,
            stream: piped(send, recv),
        })
    }

    /// Closes the connection to `line`'s machine, for `why`, so the next
    /// stream dials anew ([`slot::Connections::close`]). One being made is
    /// new already, and is left to be made.
    async fn forget(&self, line: &Line, why: &[u8], only_idle: bool) {
        let slot = self.connections.lock().await.get(line).cloned();
        if let Some(slot) = slot {
            slot.now().close(why, only_idle);
        }
    }

    /// Closes every connection kept of the device `at.0` to the machine
    /// `at.1`, by whatever relay, as that machine's door refused it: one
    /// being made too, and none dials again while it is refused
    /// (`stream`). Its key is a stranger's there, whose connection holds
    /// its key's one place in the door's pool (#3234).
    pub(crate) async fn refused(&self, at: &crate::going::At) {
        let slots: Vec<Arc<Slot>> = (self.connections.lock().await.iter())
            .filter(|(line, _)| (line.0, line.1) == *at)
            .map(|(_, slot)| slot.clone())
            .collect();
        for slot in slots {
            let _dialling = slot.dialling.lock().await;
            slot.now().close(b"refused", false);
        }
    }

    /// The slot of `line`'s machine's connection.
    async fn slot(&self, line: &Line) -> Arc<Slot> {
        let mut connections = self.connections.lock().await;
        connections.entry(line.clone()).or_default().clone()
    }

    /// The endpoint of `seed`'s key at `line`'s relay, made where there is
    /// none or it closed, the last word the relay said of it, and the
    /// refusal that still stands. A dial (`again`) makes anew one its
    /// relay refused, closed first, as iroh's own tries again only after
    /// a backoff: a key the relay's list took in since would be refused
    /// still at the Person's next Connect.
    async fn endpoint(&self, seed: &Seed, line: &Line, again: bool) -> Result<Kept, String> {
        let (device, _, relay) = line;
        let mut endpoints = self.endpoints.lock().await;
        // A pass let go makes none again, as a stream under way would:
        // looked at under `endpoints`, which its letting go takes after.
        let let_go = {
            let passes = self.passes.lock().unwrap();
            passes.keys.contains(device) && !passes.go_by(device, relay)
        };
        if let_go {
            return Err("its pass was let go".to_owned());
        }
        let key = (*device, relay.clone());
        let mut before = None;
        if let Some((kept, word, was)) = endpoints.get(&key) {
            let refused = matches!(&*word.borrow(), Some(Err(_)));
            before = match word.borrow().clone() {
                Some(Err(reason)) => Some(reason),
                Some(Ok(())) => None,
                None => was.clone(),
            };
            if !kept.is_closed() && !(again && refused) {
                return Ok((kept.clone(), word.clone(), before));
            }
            kept.close().await;
        }
        let (made, word) = made(seed, relay).await?;
        endpoints.insert(key, (made.clone(), word.clone(), before.clone()));
        Ok((made, word, before))
    }

    /// One connection from the device's endpoint, with no change to
    /// the device's reach or to a team's count of connections.
    async fn open_connection(&self, seed: &Seed, line: &Line) -> Result<Connection, String> {
        let (endpoint, _, _) = self.endpoint(seed, line, false).await?;
        endpoint
            .connect(self.at(line), ALPN)
            .await
            .map_err(|error| error.to_string())
    }

    /// The connection kept for ordinary streams to the machine.
    async fn connect(&self, seed: &Seed, line: &Line) -> Result<Connection, String> {
        let host = &line.1;
        let connection = self.open_connection(seed, line).await?;
        let machine = host.fmt_short();
        tracing::info!(%machine, "a connection to a machine by its host key is open");
        self.reaches.opened(&(line.0, line.1));
        if self.teams.lock().unwrap().contains_key(host) {
            let key = URL_SAFE_NO_PAD.encode(host.as_bytes());
            self.team_doors.send_modify(|doors| {
                for door in doors.iter_mut().filter(|door| door.host_key == key) {
                    door.reached += 1;
                }
            });
        }
        // Said as it ends, with why and how long it lived: the next
        // stream dials again. Watched by a weak handle, which keeps none
        // open that nothing else holds.
        let (closed, since) = (connection.weak_handle().closed(), std::time::Instant::now());
        let (reaches, at) = (self.reaches.clone(), (line.0, line.1));
        tokio::spawn(async move {
            let Some(iroh::endpoint::Closed { reason: why, .. }) = closed.await else {
                return;
            };
            tracing::info!(%machine, lived = ?since.elapsed(), %why, "a connection to a machine by its host key ended");
            // Closed as gone: away, and only a go's hello says more.
            if let iroh::endpoint::ConnectionError::ApplicationClosed(closed) = &why
                && closed.error_code == GONE
            {
                let said = String::from_utf8_lossy(&closed.reason);
                reaches.gone(at, &format!("it closed the connection: {said}"));
            }
        });
        Ok(connection)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::Paired;
    use banda_kernel::PersonId;
    use banda_kernel::devices::{self, Devices};
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpStream;
    use tokio::sync::watch;

    /// What the door says to a GET through the dial's `port`.
    pub(crate) async fn get(port: u16) -> String {
        read_port(port).await.unwrap()
    }

    /// The door answers at the dial's `port`, in time.
    pub(crate) async fn answers(port: u16) {
        let got = tokio::time::timeout(Duration::from_secs(20), get(port)).await;
        let got = got.expect("the door answers in time");
        assert!(got.ends_with("the door"), "no answer on port {port}: {got}");
    }

    async fn read_port(port: u16) -> std::io::Result<String> {
        let mut tcp = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).await?;
        tcp.write_all(b"GET / HTTP/1.1\r\nHost: door\r\nConnection: close\r\n\r\n")
            .await?;
        let mut answer = String::new();
        tcp.read_to_string(&mut answer).await?;
        Ok(answer)
    }

    #[test]
    fn a_seed_prints_nothing_of_itself() {
        let seed = Seed([7; 32]);
        let said = URL_SAFE_NO_PAD.encode([7u8; 32]);
        assert_eq!(format!("{seed:?}"), "Seed(…)");
        let bad = serde_json::from_value::<Seed>(serde_json::json!("not-a-seed")).unwrap_err();
        assert!(!bad.to_string().contains("not-a-seed"), "{bad}");
        let read: Seed = serde_json::from_value(serde_json::json!(said)).unwrap();
        assert_eq!(read.0, [7; 32]);
    }

    /// Main's dial: a port of the loopback that carries a TCP connection
    /// to the other machine's door, by its host key, through a relay; here
    /// a relay out of reach and the machine's address given, as iroh
    /// finds it on one machine.
    /// A machine whose door serves "the door" at its key, behind a relay
    /// out of reach, and a dialler that finds it on this machine, its
    /// state's folder and relay, the machine and its host key.
    pub(crate) async fn a_door_near() -> (Held, Paired, Arc<Dialler>, String) {
        let dir = tempfile::tempdir().unwrap();
        let paired = Paired::open(dir.path(), PersonId::new()).unwrap();
        let (to_door, pipes) = devices::pipes();
        let door = axum::Router::new().route("/", axum::routing::get(|| async { "the door" }));
        tokio::spawn(async move { axum::serve(pipes, door).await });
        let relay = "http://127.0.0.1:9";
        let (_relay, follows) = watch::channel(Some(relay.to_owned()));
        let mut listens = paired.answer_at_key(follows, to_door);
        let wait = Duration::from_secs(10);
        let bound = tokio::time::timeout(wait, listens.wait_for(|at| !at.is_empty()))
            .await
            .expect("the door binds")
            .unwrap()
            .clone();

        let dialler = Arc::new(Dialler {
            // The relay is out of reach: no word comes from it.
            status_within: Some(Duration::from_millis(10)),
            answers_within: Some(Duration::from_secs(2)),
            ..Dialler::default()
        });
        *dialler.near.lock().unwrap() = (bound.into_iter())
            .filter(SocketAddr::is_ipv4)
            .map(|at| match at.ip().is_unspecified() {
                true => SocketAddr::new(Ipv4Addr::LOCALHOST.into(), at.port()),
                false => at,
            })
            .collect();
        let host_key = URL_SAFE_NO_PAD.encode(paired.host_key());
        (Held { _dir: dir, _relay }, paired, dialler, host_key)
    }

    /// This machine's own engine, its dialler finding the door near as
    /// `near` does, and its state's folder.
    pub(crate) fn near_here(near: &Dialler) -> (tempfile::TempDir, Paired) {
        let dir = tempfile::tempdir().unwrap();
        let mut here = Paired::open(dir.path(), PersonId::new()).unwrap();
        // The relay is out of reach: no word comes from it.
        let dialler = Arc::get_mut(&mut here.0).and_then(|kept| Arc::get_mut(&mut kept.dialler));
        dialler
            .expect("nothing holds the dialler yet")
            .status_within = near.status_within;
        *here.0.dialler.near.lock().unwrap() = near.near.lock().unwrap().clone();
        (dir, here)
    }

    /// How many connections `dialler` keeps open.
    pub(crate) async fn kept(dialler: &Dialler) -> usize {
        let slots = dialler.connections.lock().await;
        (slots.values())
            .filter(|slot| slot.now().kept.is_some())
            .count()
    }

    /// A door that answers every hello: this device was removed here.
    pub(crate) struct Revokes;

    #[async_trait::async_trait]
    impl crate::going::Hello for Revokes {
        async fn tailnet(&self, _: &str) -> Option<Box<dyn Pipe>> {
            None
        }
        async fn hello(
            &self,
            _: Box<dyn Pipe>,
            _: &str,
            _: crate::going::Coming,
        ) -> Result<Box<dyn crate::going::Welcomed>, Option<Refusal>> {
            let removed = "This device was removed from this machine.";
            Err(Some(Refusal::new(banda_kernel::Code::Revoked, removed)))
        }
    }

    /// The machine near, held on its relay's line, with the connection
    /// kept for it.
    async fn a_road_held(
        dialler: &Arc<Dialler>,
        host_key: &str,
    ) -> (u16, Lease, Arc<Slot>, Arc<Connection>) {
        let (port, lease) = hold(dialler, host_key).await;
        answers(port).await;
        let slot = lease.0.clone();
        let made = slot.now().kept.clone().expect("a connection is kept");
        (port, lease, slot, made)
    }

    async fn hold(dialler: &Arc<Dialler>, host_key: &str) -> (u16, Lease) {
        let team = DialledTeam {
            device: DeviceId::new(),
            name: "arc".to_owned(),
        };
        let held = dialler.port_held(Seed([9; 32]), host_key, "http://127.0.0.1:9", team);
        held.await.unwrap()
    }

    /// #3275: the last lease of a line closes its connection as it goes,
    /// at once, with the slot busy or not; one gone before another came
    /// closes nothing of the later one's.
    #[tokio::test]
    async fn the_last_lease_of_a_line_closes_its_connection_though_the_slot_is_busy() {
        let (_held, _door, dialler, host_key) = a_door_near().await;
        let (port, first, slot, made) = a_road_held(&dialler, &host_key).await;
        let (_, second) = hold(&dialler, &host_key).await;
        drop(first);
        assert!(made.close_reason().is_none(), "the second keeps it");
        let busy = slot.dialling.lock().await;
        drop(second);
        assert!(made.close_reason().is_some(), "closed while busy");
        assert_eq!(kept(&dialler).await, 0);
        drop(busy);
        // Dialled anew, the next road's own stands.
        let (_, third) = hold(&dialler, &host_key).await;
        answers(port).await;
        assert_eq!(kept(&dialler).await, 1);
        drop(third);
        assert_eq!(kept(&dialler).await, 0);
    }

    /// #3275: a connection still being made as the last lease goes answers
    /// both streams that wait for it, and closes with the last of them: the
    /// door has its key's one place again. One a new road holds by then is
    /// kept; and a door's refusal closes either.
    #[tokio::test]
    async fn a_connection_made_as_the_last_lease_goes_is_kept_only_for_a_new_road() {
        for held_again in [false, true] {
            let (_held, _door, dialler, host_key) = a_door_near().await;
            let (port, lease) = hold(&dialler, &host_key).await;
            let slot = lease.0.clone();
            let line = line(&Seed([9; 32]), &host_key, "http://127.0.0.1:9").unwrap();
            let ask = || {
                let (dialler, line) = (dialler.clone(), line.clone());
                tokio::spawn(async move { dialler.stream(&Seed([9; 32]), &line).await })
            };
            let asked = [ask(), ask()];
            while slot.dialling.try_lock().is_ok() {
                tokio::task::yield_now().await;
            }
            // The second is asked too, and waits behind the first.
            tokio::task::yield_now().await;
            assert!(slot.now().kept.is_none(), "still being made");
            drop(lease);
            let again = match held_again {
                true => Some(hold(&dialler, &host_key).await),
                false => None,
            };
            let mut streams = Vec::new();
            for asked in asked {
                let came = tokio::time::timeout(Duration::from_secs(20), asked);
                let came = came.await.expect("said in time").unwrap();
                streams.push(came.unwrap_or_else(|why| panic!("{why}")));
            }
            assert_eq!(kept(&dialler).await, usize::from(held_again));
            let loose = slot.now().loose.clone();
            assert_eq!(loose.upgrade().is_none(), held_again, "one for both");
            streams.pop();
            assert_eq!(loose.upgrade().is_none(), held_again, "the first has it");
            let for_invitation = slot.now().for_invitation();
            assert!(for_invitation.is_some(), "an invitation dials no second");
            drop(for_invitation);
            drop(streams);
            assert!(loose.upgrade().is_none(), "gone with the last");
            answers(port).await;
            drop(again);
        }
    }

    /// #3234, #3275: what a door refuses is closed at once, and what does not
    /// answer a stream, one no road keeps too; a new dial leaves that one be.
    #[tokio::test]
    async fn what_is_refused_or_does_not_answer_closes_one_only_its_streams_hold() {
        for refused in [true, false] {
            let (_held, _door, dialler, host_key) = a_door_near().await;
            let (_, lease, slot, made) = a_road_held(&dialler, &host_key).await;
            let let_go = slot.now().let_go;
            // As made for a road that ended meanwhile.
            slot.now().kept = None;
            drop(lease);
            slot.now().keep(&made, let_go);
            assert_eq!(kept(&dialler).await, 0);
            let line = line(&Seed([9; 32]), &host_key, "http://127.0.0.1:9").unwrap();
            dialler.forget(&line, b"dialled again", true).await;
            assert!(made.close_reason().is_none(), "a stream is on it");
            match refused {
                true => dialler.refused(&(line.0, line.1)).await,
                false => dialler.forget(&line, b"did not answer", false).await,
            }
            assert!(made.close_reason().is_some());
        }
    }

    /// What a door near holds while it serves.
    pub(crate) struct Held {
        _dir: tempfile::TempDir,
        _relay: watch::Sender<Option<String>>,
    }

    /// A ping's pipe through the relay keeps nothing: no connection,
    /// endpoint or reach is kept for the line it took.
    #[tokio::test]
    async fn a_ping_through_the_relay_keeps_nothing() {
        let (_dir, paired, dialler, host_key) = a_door_near().await;
        let relay = "http://127.0.0.1:9";
        let seed = Seed([9; 32]);
        let mut pipe = (dialler.ping_pipe(&seed, &host_key, relay, false).await).unwrap();
        pipe.write_all(b"GET / HTTP/1.1\r\nHost: door\r\nConnection: close\r\n\r\n")
            .await
            .unwrap();
        let mut answered = String::new();
        let read = pipe.read_to_string(&mut answered);
        tokio::time::timeout(Duration::from_secs(20), read)
            .await
            .expect("the door answers the ping")
            .unwrap();
        assert!(answered.ends_with("the door"), "{answered}");
        drop(pipe);
        assert!(dialler.connections.lock().await.is_empty(), "no connection");
        assert!(dialler.endpoints.lock().await.is_empty(), "no endpoint");
        let at = (
            seed.secret().public(),
            PublicKey::from_bytes(&paired.host_key()).unwrap(),
        );
        assert_eq!(dialler.reaches.of(&at), None, "no reach");
    }

    /// A pass's endpoint and port go once pairing would have, after its
    /// last dial (#4960).
    #[tokio::test]
    async fn a_pass_goes_once_pairing_would_have_after_its_last_dial() {
        let (_dir, _paired, dialler, host_key) = a_door_near().await;
        let relay = "http://127.0.0.1:9";
        let pass = Pass([5; 32]);
        let port = (dialler
            .port_by_pass(&pass, Seed([6; 32]), &host_key, relay)
            .await)
            .unwrap();
        let by_pass = (pass.seed().secret().public(), relay.parse().unwrap());
        assert!(dialler.endpoints.lock().await.contains_key(&by_pass));
        tokio::time::pause();
        tokio::time::sleep(crate::PAIRING_TAKES / 2).await;
        (dialler
            .port_by_pass(&pass, Seed([6; 32]), &host_key, relay)
            .await)
            .unwrap();
        tokio::time::sleep(crate::PAIRING_TAKES / 2 + Duration::from_secs(1)).await;
        assert!(
            dialler.endpoints.lock().await.contains_key(&by_pass),
            "dialled again, it stays as long again"
        );
        tokio::time::sleep(crate::PAIRING_TAKES).await;
        assert!(!dialler.endpoints.lock().await.contains_key(&by_pass));
        assert!(dialler.passes.lock().unwrap().lines.is_empty());
        assert_eq!(dialler.ports.lock().await.len(), 0, "its port too");
        tokio::time::sleep(Duration::from_millis(10)).await;
        let at = tokio::net::TcpStream::connect((Ipv4Addr::LOCALHOST, port));
        assert!(at.await.is_err(), "nothing listens there");
    }

    /// A relay that admits only the keys on its own list.
    #[derive(Debug)]
    struct Lists(Vec<PublicKey>);

    impl iroh_relay::server::AccessControl for Lists {
        async fn on_connect(
            &self,
            request: &iroh_relay::server::ClientRequest,
        ) -> iroh_relay::server::Access {
            match self.0.contains(&request.endpoint_id()) {
                true => iroh_relay::server::Access::Allow,
                false => iroh_relay::server::Access::Deny {
                    reason: Some(NOT_AUTHORIZED.to_owned()),
                },
            }
        }
    }

    /// A pass the relay refuses, the device dials by its own key, which a
    /// relay that keeps its own list may hold; refused by that too, the
    /// relay's word is the own key's dial (#4960).
    #[tokio::test]
    async fn a_pass_refused_goes_by_the_devices_own_key() {
        let own = Seed([4; 32]);
        let (_, url, _relay) = iroh::test_utils::run_relay_server_with_access(
            false,
            Arc::new(Lists(vec![own.secret().public()])),
        )
        .await
        .unwrap();
        let dialler = Arc::new(Dialler::default());
        let pass = Pass([5; 32]);
        (dialler
            .port_by_pass(&pass, own, &a_host_key(), url.as_str())
            .await)
            .unwrap();
        let (_, url, _relay) = iroh::test_utils::run_relay_server_with_access(
            false,
            Arc::new(Refuses(Duration::ZERO, NOT_AUTHORIZED)),
        )
        .await
        .unwrap();
        let refused = (dialler.port_by_pass(&pass, Seed([4; 32]), &a_host_key(), url.as_str()))
            .await
            .unwrap_err();
        assert_eq!(refused.code, banda_kernel::Code::Forbidden, "{refused:?}");
    }

    /// #5168: Banda's relay, which knows neither the pass nor the device,
    /// refuses the invitation and not the key: there is none to put in a
    /// list.
    #[tokio::test]
    async fn an_invitation_bandas_relay_does_not_know_is_refused_as_not_there() {
        let (_, url, _relay) = iroh::test_utils::run_relay_server_with_access(
            false,
            Arc::new(Refuses(Duration::ZERO, crate::vouched::UNKNOWN)),
        )
        .await
        .unwrap();
        let dialler = Arc::new(Dialler::default());
        let host = a_host_key();
        let own = Seed([4; 32]);
        let at = (own.secret().public(), host_of(&host).unwrap());
        for removed in [false, true] {
            if removed {
                dialler.reaches.set(at, removed_here());
            }
            let refused = dialler
                .port_by_pass(&Pass([5; 32]), own.clone(), &host, url.as_str())
                .await
                .unwrap_err();
            assert_eq!(refused.code, Code::NotFound, "{refused:?}");
            assert!(
                refused.message.contains("does not take this invitation"),
                "{refused:?}"
            );
            assert_eq!(dialler.reaches.of(&at), removed.then(removed_here));
        }
    }

    fn removed_here() -> Reach {
        Reach::Refused {
            code: Code::Revoked,
            why: "This device was removed from this machine.".to_owned(),
        }
    }

    /// One byte proves the stream is open. Leave it open for another GET.
    async fn reading(port: u16) -> TcpStream {
        let mut tcp = TcpStream::connect((Ipv4Addr::LOCALHOST, port))
            .await
            .unwrap();
        tcp.write_all(b"GET / HTTP/1.1\r\nHost: door\r\n\r\n")
            .await
            .unwrap();
        tokio::time::timeout(Duration::from_secs(10), tcp.read_u8())
            .await
            .unwrap()
            .unwrap();
        tcp
    }

    async fn read_again(mut busy: TcpStream) {
        busy.write_all(b"GET / HTTP/1.1\r\nHost: door\r\nConnection: close\r\n\r\n")
            .await
            .unwrap();
        let mut both = String::new();
        tokio::time::timeout(Duration::from_secs(10), busy.read_to_string(&mut both))
            .await
            .unwrap()
            .unwrap();
        assert_eq!(both.matches("the door").count(), 2);
    }

    /// The machine decides who takes the link. A second device dialing
    /// the same link must not take down the first one's open stream.
    #[tokio::test]
    async fn two_listed_devices_can_present_the_same_invitation() {
        let (_dir, _machine, near, host) = a_door_near().await;
        let (one, two) = (Seed([4; 32]), Seed([6; 32]));
        let pass = Pass([5; 32]);
        let listed = Lists(vec![one.secret().public(), two.secret().public()]);
        let (_, url, _relay) =
            iroh::test_utils::run_relay_server_with_access(false, Arc::new(listed))
                .await
                .unwrap();
        let dialler = Arc::new(Dialler::default());
        *dialler.near.lock().unwrap() = near.near.lock().unwrap().clone();
        let dial = |seed| dialler.port_by_pass(&pass, seed, &host, url.as_str());
        let first = dial(one).await.unwrap();
        let busy = reading(first).await;
        let second = dial(two).await.unwrap();
        assert_ne!(first, second);
        assert!(get(second).await.ends_with("the door"));
        read_again(busy).await;
    }

    /// A relay may list the device itself or admit the invitation.
    /// Both can carry the invitation to the door. Only the door can pair it.
    #[tokio::test]
    async fn a_second_invitation_reaches_the_door_but_the_old_port_stays_refused() {
        use tokio::time::timeout;

        const WAIT: Duration = Duration::from_secs(10);
        for lists_own in [false, true] {
            let (_dir, _machine, near, host) = a_door_near().await;
            let own = Seed([4; 32]);
            let pass = Pass([5; 32]);
            let allowed = if lists_own {
                own.secret().public()
            } else {
                pass.seed().secret().public()
            };
            let (_, url, _relay) = iroh::test_utils::run_relay_server_with_access(
                false,
                Arc::new(Lists(vec![allowed])),
            )
            .await
            .unwrap();
            let dialler = Arc::new(Dialler::default());
            *dialler.near.lock().unwrap() = near.near.lock().unwrap().clone();
            let line = line(&own, &host, url.as_str()).unwrap();
            let at = (line.0, line.1);
            let retry = || dialler.port_by_pass(&pass, own.clone(), &host, url.as_str());
            let first = dialler
                .port_kept(own.clone(), &host, url.as_str())
                .await
                .unwrap();
            if lists_own {
                // A busy connection is also the only one this key can
                // open at the door. An invitation leaves it in use.
                let busy = reading(first).await;
                let other = dialler
                    .port_by_pass(&Pass([7; 32]), own.clone(), &host, url.as_str())
                    .await
                    .unwrap();
                answers(other).await;
                read_again(busy).await;
            }
            dialler.reaches.set(at, removed_here());
            dialler.refused(&at).await;
            // The window can take an invitation while a retry is
            // connecting. Cancelling it restores the prior refusal.
            let going = dialler
                .reaches
                .going(at, crate::going::Attempt::Retry)
                .unwrap();
            if lists_own {
                answers(first).await;
            }
            let port = retry().await.unwrap();
            drop(going);
            // The window can still hold the GET for the machine's name
            // when it opens a second stream to ask to join.
            let mut first_get = reading(port).await;
            answers(port).await;
            if lists_own {
                // A cancelled link can leave the GET open when the
                // Person pastes a new link to the same machine.
                let next = dialler
                    .port_by_pass(&Pass([6; 32]), own.clone(), &host, url.as_str())
                    .await
                    .unwrap();
                assert_ne!(next, first);
                assert_ne!(next, port);
                answers(next).await;
            }
            assert_ne!(first, port, "the old port must stay closed to streams");
            let old = timeout(WAIT, read_port(first)).await.unwrap();
            assert!(old.unwrap_or_default().is_empty(), "the old port answered");
            assert_eq!(retry().await.unwrap(), port);
            answers(port).await;
            assert_eq!(dialler.reaches.of(&at), Some(removed_here()));
            assert!(dialler.stream(&own, &line).await.is_err());
            tokio::time::pause();
            tokio::time::sleep(crate::PAIRING_TAKES + Duration::from_secs(1)).await;
            assert!(
                TcpStream::connect((Ipv4Addr::LOCALHOST, port))
                    .await
                    .is_err(),
                "the invitation still listens"
            );
            let mut rest = String::new();
            let closed = timeout(WAIT, first_get.read_to_string(&mut rest)).await;
            assert!(closed.is_ok(), "an open stream outlived its invitation");
            assert_eq!(dialler.ports.lock().await.get(&line), Some(&first));
            tokio::time::resume();
        }
    }

    /// #3234: a go its door refuses through the relay keeps no connection
    /// there. The key is a stranger's then, and one kept would hold its
    /// key's one place in the door's pool for as long as pairing takes, so
    /// no ping by it would reach the hello that says it was removed.
    #[tokio::test]
    async fn a_go_refused_through_the_relay_keeps_no_connection_there() {
        let (_held, _door, near, host_key) = a_door_near().await;
        let (_dir, here) = near_here(&near);
        let relay = "http://127.0.0.1:9";
        let machine = crate::Machine {
            name: "devbox".to_owned(),
            host_key: host_key.clone(),
            door: None,
            relay: Some(relay.to_owned()),
            device: DeviceId::new(),
        };
        let seed = Seed([9; 32]);
        let ((reach, _), _) = here
            .go_as(
                &Revokes,
                &machine,
                &seed,
                false,
                crate::going::Attempt::Normal,
            )
            .await
            .unwrap();
        assert!(matches!(reach, Reach::Refused { .. }), "{reach:?}");
        // The door holds one connection of a key it does not know: the
        // ping by that key is let in, as none of the go's is held.
        let mut pipe = (near.ping_pipe(&seed, &host_key, relay, false).await).unwrap();
        pipe.write_all(b"GET / HTTP/1.1\r\nHost: door\r\nConnection: close\r\n\r\n")
            .await
            .unwrap();
        let mut answered = String::new();
        let read = pipe.read_to_string(&mut answered);
        tokio::time::timeout(Duration::from_secs(20), read)
            .await
            .expect("the ping reaches the door")
            .unwrap();
        assert!(answered.ends_with("the door"), "{answered}");
    }

    /// #2773: asking for a port again leaves the page's connection
    /// and the engine's own session on it alone.
    #[tokio::test]
    async fn another_dial_leaves_the_streams_in_use_alone() {
        let (_dir, _paired, dialler, host) = a_door_near().await;
        let relay = "http://127.0.0.1:9";
        let seed = Seed([9; 32]);
        let dial = || dialler.port(seed.clone(), &host, relay, None);
        let port = dial().await.unwrap();
        let across_a_dial = async |mut pipe: Box<dyn Pipe>| {
            // One byte of a reply proves the stream is open. Leave it
            // open for another request across the second dial.
            pipe.write_all(b"GET / HTTP/1.1\r\nHost: door\r\n\r\n")
                .await
                .unwrap();
            pipe.read_u8().await.unwrap();
            assert_eq!(dial().await.unwrap(), port);
            pipe.write_all(b"GET / HTTP/1.1\r\nHost: door\r\nConnection: close\r\n\r\n")
                .await
                .unwrap();
            let mut answers = String::new();
            pipe.read_to_string(&mut answers).await.unwrap();
            assert_eq!(answers.matches("the door").count(), 2, "{answers}");
        };
        let within = Duration::from_secs(20);
        let page = TcpStream::connect((Ipv4Addr::LOCALHOST, port))
            .await
            .unwrap();
        tokio::time::timeout(within, across_a_dial(Box::new(page)))
            .await
            .expect("the page still reads");
        let held = dialler
            .relay_pipe(&seed, &host, relay, false)
            .await
            .unwrap();
        tokio::time::timeout(within, across_a_dial(held))
            .await
            .expect("the hold still reads");
    }

    #[tokio::test]
    async fn a_dial_carries_a_connection_to_the_door() {
        let (_dir, paired, dialler, host_key) = a_door_near().await;
        let relay = "http://127.0.0.1:9";
        let port = dialler
            .port(Seed([9; 32]), &host_key, relay, None)
            .await
            .unwrap();
        let again = dialler
            .port(Seed([9; 32]), &host_key, relay, None)
            .await
            .unwrap();
        assert_eq!(port, again, "one port for a machine, for the run");
        // On one machine iroh finds the door's own addresses: no relay.
        let answered = tokio::time::timeout(Duration::from_secs(20), get(port))
            .await
            .expect("the door answers through the dial");
        assert!(answered.starts_with("HTTP/1.1 200"), "{answered}");
        assert!(answered.ends_with("the door"), "{answered}");
        // Each connection's stream ends with it, answered or dropped before
        // its answer: more of them than a stranger's 16 streams go through
        // one after another (C1's drops, #2569).
        for n in 0..20 {
            let got = tokio::time::timeout(Duration::from_secs(5), get(port)).await;
            assert!(got.is_ok(), "connection {n} did not answer");
        }
        for _ in 0..20 {
            let mut tcp = TcpStream::connect((Ipv4Addr::LOCALHOST, port))
                .await
                .unwrap();
            tcp.write_all(b"GET / HTTP/1.1\r\nHost: door\r\n\r\n")
                .await
                .unwrap();
            drop(tcp);
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
        let got = tokio::time::timeout(Duration::from_secs(5), get(port)).await;
        assert!(got.is_ok(), "the door answers after those dropped");
        // A dial again, the window's next go, closes the connection kept,
        // which may carry nothing more without having closed, and the
        // next stream dials a new one.
        let line = (
            SecretKey::from_bytes(&[9; 32]).public(),
            PublicKey::from_bytes(&paired.host_key()).unwrap(),
            relay.parse::<RelayUrl>().unwrap(),
        );
        // The client has seen EOF. Let the carrier see its end too.
        let slot = dialler.slot(&line).await;
        let kept = tokio::time::timeout(Duration::from_secs(5), async {
            loop {
                if let Some(idle) = slot.now().kept.as_mut().and_then(Arc::get_mut) {
                    break idle.clone();
                }
                tokio::task::yield_now().await;
            }
        })
        .await
        .expect("the connection is idle");
        assert_eq!(
            dialler
                .port(Seed([9; 32]), &host_key, relay, None)
                .await
                .unwrap(),
            port
        );
        assert!(
            kept.close_reason().is_some(),
            "the old connection is closed"
        );
        let got = tokio::time::timeout(Duration::from_secs(10), get(port)).await;
        assert!(
            got.is_ok_and(|answer| answer.ends_with("the door")),
            "a new connection answers"
        );
        // A stream the machine does not take in time, here beyond the 16
        // a stranger has open at once, closes the connection that did not
        // carry it, and the next stream dials anew.
        let mut held = Vec::new();
        for _ in 0..16 {
            let mut tcp = TcpStream::connect((Ipv4Addr::LOCALHOST, port))
                .await
                .unwrap();
            tcp.write_all(b"GET / HTTP/1.1\r\nHost: door\r\n\r\n")
                .await
                .unwrap();
            held.push(tcp);
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
        let kept = dialler.slot(&line).await.now().kept.clone();
        let kept = kept.expect("a connection is kept for the machine");
        let unanswered = TcpStream::connect((Ipv4Addr::LOCALHOST, port))
            .await
            .unwrap();
        tokio::time::sleep(Duration::from_secs(3)).await;
        assert!(
            kept.close_reason().is_some(),
            "the connection that did not answer is closed"
        );
        drop((held, unanswered));
        let got = tokio::time::timeout(Duration::from_secs(10), get(port)).await;
        assert!(
            got.is_ok_and(|answer| answer.ends_with("the door")),
            "a new connection answers after one that did not"
        );
        // Its door refused this device: no connection is made there
        // again, for the page or the Quiet, until a go says otherwise.
        let refused = Reach::Refused {
            code: banda_kernel::Code::Revoked,
            why: "This device was removed from this machine.".to_owned(),
        };
        let at = (line.0, line.1);
        dialler.reaches.set(at, refused);
        let still_refused = async || {
            let Err(why) = dialler.stream(&Seed([9; 32]), &line).await else {
                panic!("a new stream after removal")
            };
            assert!(why.contains("removed"), "{why}");
        };
        // The cached connection is no exception while it is being closed.
        still_refused().await;
        dialler.refused(&at).await;
        assert!(dialler.slot(&line).await.now().kept.is_none());
        still_refused().await;
    }

    /// #2867: a machine dialled as a team's is a team door, which this
    /// engine reaches on the connection kept for it, signing as the
    /// window's device; each connection made to it again is counted.
    #[tokio::test]
    async fn a_team_s_machine_dialled_is_reached_as_the_window_s_device() {
        let dir = tempfile::tempdir().unwrap();
        let paired = Paired::open(dir.path(), PersonId::new()).unwrap();
        let (to_door, pipes) = devices::pipes();
        let door = axum::Router::new().route("/", axum::routing::get(|| async { "the door" }));
        tokio::spawn(async move { axum::serve(pipes, door).await });
        let relay = "http://127.0.0.1:9";
        let (_relay, follows) = watch::channel(Some(relay.to_owned()));
        let mut listens = paired.answer_at_key(follows, to_door);
        let wait = Duration::from_secs(10);
        let bound = tokio::time::timeout(wait, listens.wait_for(|at| !at.is_empty()))
            .await
            .expect("the door binds")
            .unwrap()
            .clone();
        let dialler = Arc::new(Dialler {
            status_within: Some(Duration::from_millis(10)),
            answers_within: Some(Duration::from_secs(5)),
            ..Dialler::default()
        });
        *dialler.near.lock().unwrap() = (bound.into_iter())
            .filter(SocketAddr::is_ipv4)
            .map(|at| match at.ip().is_unspecified() {
                true => SocketAddr::new(Ipv4Addr::LOCALHOST.into(), at.port()),
                false => at,
            })
            .collect();
        let host_key = URL_SAFE_NO_PAD.encode(paired.host_key());
        assert!(
            dialler.to_team(&host_key).await.is_none(),
            "not dialled yet"
        );
        let device = banda_kernel::DeviceId::new();
        let team = DialledTeam {
            device,
            name: "team".to_owned(),
        };
        dialler
            .port(Seed([8; 32]), &host_key, relay, Some((team, false)))
            .await
            .unwrap();
        let doors = dialler.team_doors();
        let said = doors.borrow().clone();
        assert_eq!(said.len(), 1);
        assert_eq!((said[0].device, said[0].name.as_str()), (device, "team"));
        assert_eq!(said[0].reached, 0);

        let mut pipe = dialler.to_team(&host_key).await.expect("its door answers");
        let sign = dialler.team_signer(&host_key).expect("its device signs").0;
        pipe.write_all(b"GET / HTTP/1.1\r\nHost: door\r\nConnection: close\r\n\r\n")
            .await
            .unwrap();
        let mut answer = String::new();
        pipe.read_to_string(&mut answer).await.unwrap();
        assert!(answer.ends_with("the door"), "{answer}");
        assert_eq!(
            doors.borrow()[0].reached,
            1,
            "the connection made is counted"
        );
        // It signs as the device whose seed the window handed.
        let public = SecretKey::from_bytes(&[8; 32]).public();
        let door_reads =
            ring::signature::UnparsedPublicKey::new(&ring::signature::ED25519, public.as_bytes());
        assert!(door_reads.verify(b"hello", &sign(b"hello")).is_ok());
    }

    #[test]
    fn a_team_s_machine_main_reached_on_the_tailnet_is_kept_with_that_door_and_reached_each_go() {
        let dialler = Dialler::default();
        let host_key = URL_SAFE_NO_PAD.encode(SecretKey::from_bytes(&[3; 32]).public().as_bytes());
        let device = banda_kernel::DeviceId::new();
        let at = |door: &str| TeamAt {
            host_key: host_key.clone(),
            door: door.to_owned(),
            seed: Seed([9; 32]),
            team: DialledTeam {
                device,
                name: "team".to_owned(),
            },
        };
        assert!(dialler.team_signer(&host_key).is_none(), "said nothing yet");
        let door = "https://team.example.ts.net";
        dialler.team_at(at(door)).unwrap();
        dialler.team_at(at(door)).unwrap();
        let said = dialler.team_doors().borrow().clone();
        assert_eq!(said.len(), 1, "one record");
        assert_eq!(said[0].door.as_deref(), Some(door));
        assert_eq!(said[0].reached, 2, "each go live there counts");
        // It signs as the device whose seed main handed, and has no relay
        // line to dial.
        let sign = dialler.team_signer(&host_key).expect("its device signs").0;
        let public = SecretKey::from_bytes(&[9; 32]).public();
        let door_reads =
            ring::signature::UnparsedPublicKey::new(&ring::signature::ED25519, public.as_bytes());
        assert!(door_reads.verify(b"hello", &sign(b"hello")).is_ok());
        // Main dials its relay once that door is silent: the door is
        // forgotten, so no carry waits on it, and the seed stays.
        dialler.said(&host_key, at(door).team, None);
        let said = dialler.team_doors().borrow().clone();
        assert_eq!((said[0].door.as_deref(), said[0].reached), (None, 2));
        assert!(dialler.team_signer(&host_key).is_some());
        dialler.team_at(at(door)).unwrap();

        // What is no door, or no host key, is refused, and what it was
        // handed is in no word of it.
        let refused = dialler.team_at(at("http://team.example")).unwrap_err();
        assert_eq!(refused.code, banda_kernel::Code::Invalid);
        let bad = TeamAt {
            host_key: "nope".to_owned(),
            ..at(door)
        };
        assert!(!format!("{bad:?}").contains("9, 9"), "{bad:?}");
        assert_eq!(
            dialler.team_at(bad).unwrap_err().code,
            banda_kernel::Code::Invalid
        );
        assert_eq!(dialler.team_doors().borrow().len(), 1);
    }

    #[tokio::test]
    async fn a_dial_says_what_is_wrong_and_echoes_nothing() {
        let dialler = Arc::new(Dialler::default());
        let bad = dialler
            .port(Seed([1; 32]), "nope", "https://relay.example", None)
            .await
            .unwrap_err();
        assert!(!format!("{bad:?}").contains("nope"));
        let key = URL_SAFE_NO_PAD.encode(SecretKey::from_bytes(&[2; 32]).public().as_bytes());
        assert!(
            dialler
                .port(Seed([1; 32]), &key, "not a url", None)
                .await
                .is_err()
        );
    }

    /// A relay that refuses every key, after the time and with the words
    /// it is given.
    #[derive(Debug)]
    struct Refuses(Duration, &'static str);

    impl iroh_relay::server::AccessControl for Refuses {
        async fn on_connect(
            &self,
            _: &iroh_relay::server::ClientRequest,
        ) -> iroh_relay::server::Access {
            tokio::time::sleep(self.0).await;
            iroh_relay::server::Access::Deny {
                reason: Some(self.1.to_owned()),
            }
        }
    }

    fn a_host_key() -> String {
        URL_SAFE_NO_PAD.encode(SecretKey::from_bytes(&[3; 32]).public().as_bytes())
    }

    /// A relay that refuses this device is told at the dial, in words that
    /// say what to do, with the relay's own reason after.
    #[tokio::test]
    async fn a_relay_that_refuses_the_device_refuses_the_dial() {
        let (_, url, _relay) = iroh::test_utils::run_relay_server_with_access(
            false,
            Arc::new(Refuses(Duration::ZERO, NOT_AUTHORIZED)),
        )
        .await
        .unwrap();
        let dialler = Arc::new(Dialler::default());
        let refused = dialler
            .port(Seed([4; 32]), &a_host_key(), url.as_str(), None)
            .await
            .unwrap_err();
        assert_eq!(refused.code, banda_kernel::Code::Forbidden, "{refused:?}");
        assert_eq!(
            refused.message,
            "127.0.0.1 refuses this device: its key is not in the relay's list (not authorized)"
        );
    }

    /// #4970: a go to a machine handed to this device, outside its own
    /// network, is not told to pair as a new one where Banda's relay does
    /// not know it.
    #[tokio::test]
    async fn a_device_paired_apart_is_not_told_to_pair_again() {
        let (_, url, _relay) = iroh::test_utils::run_relay_server_with_access(
            false,
            Arc::new(Refuses(Duration::ZERO, crate::vouched::UNKNOWN)),
        )
        .await
        .unwrap();
        let dir = tempfile::tempdir().unwrap();
        let here = Paired::open(dir.path(), PersonId::new()).unwrap();
        let machine = crate::Machine {
            name: "Ann's laptop".to_owned(),
            host_key: a_host_key(),
            door: None,
            relay: Some(url.to_string()),
            device: DeviceId::new(),
        };
        let ((reach, _), _) = here
            .go_as(
                &Revokes,
                &machine,
                &Seed([4; 32]),
                false,
                crate::going::Attempt::Normal,
            )
            .await
            .unwrap();
        let Reach::Away { why } = reach else {
            panic!("{reach:?}");
        };
        assert!(why.contains("whether it is still paired"), "{why}");
        assert!(!why.contains("If this device is new"), "{why}");
    }

    /// #4970: a team's dial told that its machine is apart from this
    /// network is not told to pair as a new one either.
    #[tokio::test]
    async fn a_team_s_machine_is_dialled_as_a_device_paired_apart() {
        let (_, url, _relay) = iroh::test_utils::run_relay_server_with_access(
            false,
            Arc::new(Refuses(Duration::ZERO, crate::vouched::UNKNOWN)),
        )
        .await
        .unwrap();
        let dialler = Arc::new(Dialler::default());
        let team = DialledTeam {
            device: DeviceId::new(),
            name: "Ann's laptop".to_owned(),
        };
        let refused = dialler
            .port(
                Seed([4; 32]),
                &a_host_key(),
                url.as_str(),
                Some((team, true)),
            )
            .await
            .unwrap_err();
        assert_eq!(refused.code, banda_kernel::Code::Forbidden, "{refused:?}");
        assert!(
            refused.message.contains("whether it is still paired"),
            "{refused:?}"
        );
        assert!(
            !refused.message.contains("If this device is new"),
            "{refused:?}"
        );
    }

    /// A device Banda's relay does not know is told what to do in plain
    /// words: to pair where it may be new, and what one paired apart from
    /// its network can do (#5168); another relay's refusal keeps its own.
    #[test]
    fn a_device_not_paired_is_told_to_pair_where_its_machine_is() {
        let url: RelayUrl = "https://relay.banda.so".parse().unwrap();
        let unknown = refused(&url, crate::vouched::UNKNOWN, Goes::New).message;
        assert!(unknown.starts_with("That machine does not let this device in"));
        assert!(
            unknown.contains("If this device is new, pair it"),
            "{unknown}"
        );
        let apart = refused(&url, crate::vouched::UNKNOWN, Goes::Apart).message;
        assert!(apart.contains("whether it is still paired"), "{apart}");
        assert!(!apart.contains("If this device is new"), "{apart}");
        let invited = refused(&url, crate::vouched::UNKNOWN, Goes::Invited).message;
        for said in [&unknown, &apart, &invited] {
            assert!(said.contains(" over the internet"), "{said}");
            assert!(said.contains(" tailnet"), "the way that is left: {said}");
            assert!(!said.contains("relay") && !said.contains("key"), "{said}");
        }
        let theirs: RelayUrl = "https://relay.team.example".parse().unwrap();
        let elsewhere = refused(&theirs, crate::vouched::UNKNOWN, Goes::Invited).message;
        assert_eq!(
            elsewhere,
            "relay.team.example refuses this device (this relay does not know this key)"
        );
        let other = refused(&url, "told again too soon", Goes::Apart).message;
        assert_eq!(
            other,
            "relay.banda.so refuses this device (told again too soon)"
        );
    }

    /// A relay that refuses only after a dial answered its port: the next
    /// dial is refused, and the one after it too, as the relay asked again
    /// says nothing new in time.
    #[tokio::test]
    async fn a_refusal_after_the_wait_is_told_at_the_next_dial() {
        let late = Duration::from_millis(600);
        let (_, url, _relay) = iroh::test_utils::run_relay_server_with_access(
            false,
            Arc::new(Refuses(late, NOT_AUTHORIZED)),
        )
        .await
        .unwrap();
        let dialler = Arc::new(Dialler {
            status_within: Some(Duration::from_millis(100)),
            ..Dialler::default()
        });
        let first = dialler
            .port(Seed([5; 32]), &a_host_key(), url.as_str(), None)
            .await;
        assert!(first.is_ok(), "still trying: the port, {first:?}");
        // Dialled again as the window does, until the relay's refusal
        // came: each dial after it is refused, the relay asked again.
        let mut refused = false;
        for _ in 0..40 {
            tokio::time::sleep(Duration::from_millis(250)).await;
            let again = dialler
                .port(Seed([5; 32]), &a_host_key(), url.as_str(), None)
                .await;
            if let Err(refusal) = again {
                assert_eq!(refusal.code, banda_kernel::Code::Forbidden);
                refused = true;
                break;
            }
        }
        assert!(refused, "the relay's refusal came and was told");
        let next = dialler
            .port(Seed([5; 32]), &a_host_key(), url.as_str(), None)
            .await;
        assert_eq!(next.unwrap_err().code, banda_kernel::Code::Forbidden);
    }

    /// A relay whose list refuses this device until it lets it in.
    #[derive(Debug)]
    struct Listed(Arc<std::sync::atomic::AtomicBool>);

    impl iroh_relay::server::AccessControl for Listed {
        async fn on_connect(
            &self,
            _: &iroh_relay::server::ClientRequest,
        ) -> iroh_relay::server::Access {
            if self.0.load(std::sync::atomic::Ordering::SeqCst) {
                iroh_relay::server::Access::Allow
            } else {
                iroh_relay::server::Access::Deny {
                    reason: Some(NOT_AUTHORIZED.to_owned()),
                }
            }
        }
    }

    /// A key the relay's list takes in after a dial it refused is let in
    /// at the next dial, the Person's next Connect, not after iroh's own
    /// backoff.
    #[tokio::test]
    async fn a_key_the_relay_lists_after_a_refusal_is_let_in_at_the_next_dial() {
        let listed = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let (_, url, _relay) =
            iroh::test_utils::run_relay_server_with_access(false, Arc::new(Listed(listed.clone())))
                .await
                .unwrap();
        let dialler = Arc::new(Dialler::default());
        let first = dialler
            .port(Seed([6; 32]), &a_host_key(), url.as_str(), None)
            .await;
        assert_eq!(first.unwrap_err().code, banda_kernel::Code::Forbidden);
        listed.store(true, std::sync::atomic::Ordering::SeqCst);
        let next = dialler
            .port(Seed([6; 32]), &a_host_key(), url.as_str(), None)
            .await;
        assert!(next.is_ok(), "{next:?}");
    }
}
