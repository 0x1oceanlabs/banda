//! The door by this machine's host key (ADR 0177, decisions 1 to 3): an
//! iroh endpoint whose secret is the host key, at the relay `relay` in
//! machine.toml names, so a device dials the machine by the key an
//! invitation carries, directly where it can and through the relay where
//! it cannot, with no tailnet and no open port. It speaks one ALPN,
//! `banda/door/1`, and each stream a device opens on it is one pipe to
//! the door ([`banda_kernel::devices::Pipes`]): the door does not know it
//! came this way. This crate and the link (`../link`), whose settings of
//! the dial it reads, are the two that name iroh.
//!
//! No lookup service: the endpoint publishes nowhere, and a device learns
//! the relay from its invitation, never from n0's DNS.
//!
//! The same endpoint dials the network's other machines by their keys
//! ([`Paired::by_key`]), as a second endpoint with the key would push it out of
//! the relay: a machine with no door is met so (#2828).
//!
//! The relay's list does not bound who dials: a direct path reaches the
//! endpoint as well. So the door holds a bounded number of connections, by
//! whose key dials (#2710): each [`Whose`] has a room of its own
//! ([`Bounds`]), so strangers who make keys at no cost lock out no device
//! and no one invited. A key not paired keeps its connection no longer than
//! pairing takes, unless it pairs on it. Handshakes not finished are held
//! apart, and a key the machine removes loses its connections at once.
//!
//! The endpoint tells its relay the keys of its network as it comes to it
//! and as they change ([`tells`]), so Banda's relay lets in whoever the
//! network vouches for (ADR 0177, decision 6, as amended 2026-12-21).

mod kept;

pub(crate) use kept::KeptDials;

use crate::pipe::Owned;
use crate::vouched::{self, Keys, Latest};
use crate::{Paired, key_bytes};
use banda_kernel::PersonId;
use banda_kernel::devices::Pipe;
use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use iroh::endpoint::{Connection, Incoming, IncomingAddr, RecvStream, SendStream, VarInt};
use iroh::{Endpoint, PublicKey, RelayUrl, Watcher as _};
use iroh_relay::client::{ClientBuilder, ConnectError};
use iroh_relay::protos::handshake;
use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::{mpsc, watch};

/// The one protocol the door speaks to a device that dials its key: the
/// link's, which a phone dials with (ADR 0202, decision 9).
pub(crate) use banda_link::ALPN;

/// Where each stream goes to the door, with the key that brought it and
/// the Person whose it is, none for a stranger's (`devices::pipes`).
pub(crate) type ToDoor = mpsc::Sender<(Box<dyn Pipe>, Option<([u8; 32], Option<PersonId>)>)>;

/// Where the endpoint hands each stream, whose devices it tells from
/// strangers, and how much it holds.
pub(crate) struct Door {
    pub(crate) pipes: ToDoor,
    pub(crate) paired: Paired,
    pub(crate) bounds: Bounds,
}

/// How much the door by the host key holds at once (#2710).
#[derive(Clone, Copy)]
pub(crate) struct Bounds {
    /// Connections of the devices paired, in all and of each key: of the
    /// owner's network, its machines with them, and apart from them of this
    /// machine's members, a few dozen people of two or three devices each.
    /// Neither takes the other's room.
    pub(crate) network_most: usize,
    pub(crate) members_most: usize,
    pub(crate) paired_each: usize,
    /// Connections of the keys not paired, in all and of each key: of the
    /// passes of this machine's own invitations, and apart from them of any
    /// other, so no stranger keeps out a device that was invited.
    pub(crate) invited_most: usize,
    pub(crate) strangers_most: usize,
    pub(crate) stranger_each: usize,
    /// How long a key not paired holds its connection: as long as an
    /// asking waits for its answer, or an invitation lasts, and a little
    /// more, so the door says its own end first.
    pub(crate) stranger_for: Duration,
    /// How long a pass keeps its connection once its invitation is gone,
    /// among the strangers where they have room: the door's last word on
    /// it goes first.
    pub(crate) uninvited_for: Duration,
    /// Connections in their handshake, whose key is not proved yet: held
    /// apart from the pools, so those that never finish take no room of
    /// the devices'; in all of each `Whose` the relay's word makes them,
    /// and of each key the relay names, so through it no other's keep a
    /// device of the owner's out. An address says nobody: those that come
    /// straight share the strangers' room, and wait where it is full.
    pub(crate) opening_most: usize,
    pub(crate) opening_each: usize,
    /// How long a connection may take to open.
    pub(crate) handshake_within: Duration,
}

impl Bounds {
    pub(crate) const DOOR: Bounds = Bounds {
        network_most: 256,
        members_most: 256,
        paired_each: 4,
        invited_most: 16,
        strangers_most: 16,
        stranger_each: 1,
        stranger_for: crate::PAIRING_TAKES.saturating_add(Duration::from_secs(30)),
        uninvited_for: DIALS_WITHIN,
        opening_most: 64,
        opening_each: 8,
        handshake_within: Duration::from_secs(5),
    };

    /// How many connections the keys that are `whose` have, in all and of
    /// each.
    fn room(&self, whose: Whose) -> (usize, usize) {
        match whose {
            Whose::Network => (self.network_most, self.paired_each),
            Whose::Member => (self.members_most, self.paired_each),
            Whose::Invited => (self.invited_most, self.stranger_each),
            Whose::Stranger => (self.strangers_most, self.stranger_each),
        }
    }
}

/// Whose a key that dials the door is, which says what room it has there.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Whose {
    /// A device of the owner's network, or another machine of it.
    Network,
    /// A device of another member of this machine.
    Member,
    /// None's yet: the pass of an invitation of this machine, still open.
    Invited,
    Stranger,
}

impl Whose {
    /// Whether the door takes the key for a device's.
    fn device(self) -> bool {
        matches!(self, Whose::Network | Whose::Member)
    }
}

/// Streams a device may open on one connection at once: main's dialler
/// carries each TCP connection of a window as one, its terminals' and
/// Panes' sockets with them. The door's `PAIRED_MOST` has room for them all.
const STREAMS_MOST: u32 = 128;

/// Keeps an endpoint of the host key `seed` bound while `relay` names a
/// relay, closes it as it names none and binds again as it changes, and
/// hands each stream to `door`; says in `bound` where it listens here.
/// One that does not bind, or stops taking connections, is bound again in
/// a while, sooner as `relay` changes. Ends once `relay`'s file is
/// followed no more or the door takes no more pipes.
pub(crate) async fn keep(
    seed: [u8; 32],
    mut relay: watch::Receiver<Option<String>>,
    door: Door,
    bound: watch::Sender<Vec<SocketAddr>>,
) {
    let mut wait = AGAIN;
    loop {
        let named = relay.borrow_and_update().clone();
        let endpoint = match named {
            Some(url) => bind(&seed, &url).await,
            None => None,
        };
        // Before it is said to listen: who hears that may dial by it.
        door.paired.0.endpoint.send_replace(endpoint.clone());
        bound.send_replace(
            endpoint
                .as_ref()
                .map(Endpoint::bound_sockets)
                .unwrap_or_default(),
        );
        let go_on = match &endpoint {
            Some(endpoint) => {
                wait = AGAIN;
                tokio::select! {
                    changed = relay.changed() => changed.is_ok(),
                    () = answer(endpoint, &door) => true,
                    // Once the relay is not to be told, the endpoint goes on.
                    () = async {
                        let told = &door.paired.0.invitations.told;
                        tells(endpoint, door.paired.vouching(), || door.paired.vouches(), told, Pace::RELAY).await;
                        std::future::pending().await
                    } => true,
                    () = door.pipes.closed() => false,
                }
            }
            None if relay.borrow().is_some() => {
                let again = tokio::time::sleep(wait);
                wait = (wait * 2).min(AGAIN_AT_MOST);
                tokio::select! {
                    changed = relay.changed() => changed.is_ok(),
                    () = again => true,
                    () = door.pipes.closed() => false,
                }
            }
            None => tokio::select! {
                changed = relay.changed() => changed.is_ok(),
                () = door.pipes.closed() => false,
            },
        };
        if let Some(endpoint) = endpoint {
            bound.send_replace(Vec::new());
            door.paired.0.endpoint.send_replace(None);
            door.paired.0.invitations.told.send_replace(Latest::Pending);
            endpoint.close().await;
            tracing::info!("the door by the host key is closed");
        }
        if !go_on {
            return;
        }
    }
}

/// How long an endpoint that did not bind waits to try again, at first;
/// each try after waits twice as long, up to [`AGAIN_AT_MOST`].
const AGAIN: Duration = Duration::from_secs(1);
const AGAIN_AT_MOST: Duration = Duration::from_secs(60);

/// An endpoint of the host key `seed` at the relay `url`; none, said in
/// the log, where `url` is no relay's or the endpoint does not bind.
async fn bind(seed: &[u8; 32], url: &str) -> Option<Endpoint> {
    let relay: RelayUrl = match url.parse() {
        Ok(relay) => relay,
        Err(error) => {
            tracing::warn!(%error, relay = url, "not a relay's address: the door is not served by the host key");
            return None;
        }
    };
    match endpoint(seed, relay, vec![ALPN.to_vec()]).await {
        Ok(endpoint) => {
            tracing::info!(relay = url, "the door is served by the host key");
            Some(endpoint)
        }
        Err(error) => {
            tracing::warn!(%error, relay = url, "the door is not served by the host key");
            None
        }
    }
}

/// An endpoint of the key `seed` at `relay` alone, on no lookup service,
/// that answers `alpns`: the door's, or none for one that only dials.
pub(crate) async fn endpoint(
    seed: &[u8; 32],
    relay: RelayUrl,
    alpns: Vec<Vec<u8>>,
) -> Result<Endpoint, iroh::endpoint::BindError> {
    // Its settings are the link's, written once for a door and what dials it.
    let bound = banda_link::endpoint(seed, relay, alpns);
    // A test's relay has a certificate of its own making.
    #[cfg(test)]
    let bound = bound.ca_tls_config(iroh::tls::CaTlsConfig::insecure_skip_verify());
    bound.bind().await
}

/// How long a dial of another machine of the network waits for it, and a
/// call there in all, whoever's dial it waits on.
pub(crate) const DIALS_WITHIN: Duration = Duration::from_secs(15);

/// A connection to the machine of `key` from `endpoint`, at `relay`.
async fn dial(endpoint: Endpoint, relay: RelayUrl, key: PublicKey) -> Option<Connection> {
    let at = iroh::EndpointAddr::new(key).with_relay_url(relay);
    let dialled = tokio::time::timeout(DIALS_WITHIN, endpoint.connect(at, ALPN)).await;
    dialled.ok()?.ok()
}

/// Who the door by the key holds as a device's, and the dial to another
/// machine by its key.
impl Paired {
    /// Why `other` was not met where none of its doors answered, nor its
    /// key at this machine's relay, in words that say what to do (#2831).
    pub(crate) fn unreached(&self, other: &crate::Member) -> String {
        let name = other.name.as_deref().unwrap_or("That machine");
        let doors = match other.doors.is_empty() {
            true => format!("{name} serves no door that answers"),
            false => format!("{name}'s doors do not answer"),
        };
        format!("{doors}; {}.", self.no_pipe_by_key(&other.host_key))
    }

    /// Why no pipe came by the key of the machine of `host_key` at this
    /// machine's relay, and what mends it, as a road of a go says it.
    /// Another relay of that machine's is said as a guess beside sleep: what
    /// the network's log says of it may be old.
    pub(crate) fn no_pipe_by_key(&self, host_key: &str) -> String {
        // Settings has no row for a relay: the step is the switch it has.
        let check = || {
            let name = (self.0.members.borrow().iter())
                .find(|one| one.host_key == host_key)
                .and_then(|one| crate::machine_name(one.name.clone(), &one.doors))
                .unwrap_or_else(|| "that machine".to_owned());
            format!(
                "Check on {name} that it is awake, and that Settings → Machines → \"Reach this \
                 machine from your other devices\" is on"
            )
        };
        let Some(relay) = self.0.relay.get().and_then(|relay| relay.borrow().clone()) else {
            return format!(
                "this machine has no relay set to reach it by instead. {}",
                check()
            );
        };
        if !self.is_other(host_key) {
            return "no relay goes to it, as it is no machine of this one's network".to_owned();
        }
        let Some(endpoint) = self.0.endpoint.borrow().clone() else {
            return format!(
                "this machine is not at its relay {relay}: it is no relay's address, or the relay does not answer"
            );
        };
        let url = relay.parse::<RelayUrl>().ok();
        let at = (url.as_ref().and_then(|url| url.host_str())).map_or(relay, str::to_owned);
        let status = iroh::Watcher::get(&mut endpoint.home_relay_status());
        if let Some(reason) = status.iter().find_map(|one| one.auth_denied_reason()) {
            let key = endpoint.id();
            let does = match url.is_some_and(|url| vouched::unknown(&url, reason)) {
                true => format!(
                    "a machine of the network it lets in tells it this one's key as it comes to it; the network's first machine is let in by hand, by its key {key}"
                ),
                false => format!("add {key} to the relay's list"),
            };
            return format!("{at} does not let this machine's host key in ({reason}): {does}");
        }
        format!(
            "it does not answer through {at} either: it may be asleep, or set to another relay. {}",
            check()
        )
    }

    /// Whether the door takes the key `key` dials it by as a device's:
    /// one paired, or another machine of the network, which comes by its
    /// host key to share the log and carry what a Task asks there.
    pub(crate) fn comes(&self, key: &[u8; 32]) -> bool {
        self.dials_as(key).device()
    }

    /// The Person whose device dials the door by `key`, or whose network
    /// has it for a machine; none for a key not paired here.
    fn person_of(&self, key: &[u8; 32]) -> Option<PersonId> {
        let text = URL_SAFE_NO_PAD.encode(key);
        if self.is_other(&text) {
            return Some(self.0.owner);
        }
        // A member's is paired here apart from the owner's network.
        (self.paired_by(&text)).map(|one| one.person.unwrap_or(self.0.owner))
    }

    /// Whose the key `key` that dials the door is.
    fn dials_as(&self, key: &[u8; 32]) -> Whose {
        match self.person_of(key) {
            Some(person) if person == self.0.owner => Whose::Network,
            Some(_) => Whose::Member,
            None if self.invites(key) => Whose::Invited,
            None => Whose::Stranger,
        }
    }

    /// Whether `host_key` is another machine's of the network.
    pub(crate) fn is_other(&self, host_key: &str) -> bool {
        (self.0.members.borrow().iter()).any(|one| !one.here && one.host_key == host_key)
    }

    /// The relay this machine goes by to the machine of `host_key`: the one
    /// machine.toml names, where that key is another machine's of the
    /// network, or one it removed that is told so now. It may reach it
    /// later where it does not now, as a machine that sleeps; with none,
    /// no relay will.
    pub fn relay_to(&self, host_key: &str) -> Option<String> {
        let told = || self.0.telling.lock().unwrap().contains(host_key);
        (self.0.relay.get()?.borrow().clone()).filter(|_| self.is_other(host_key) || told())
    }

    /// Where a connection that comes `from` there counts before its key is
    /// proved: a relay names the key, which it saw proved; an address says
    /// nobody.
    fn opens(&self, from: &IncomingAddr) -> Counted {
        let key = match from {
            IncomingAddr::Relay { endpoint_id, .. } => Some(*endpoint_id),
            _ => None,
        };
        let whose = key.map_or(Whose::Stranger, |key| self.dials_as(key.as_bytes()));
        Counted {
            opening: true,
            whose,
            key,
        }
    }

    /// This machine's endpoint by its key, as it binds and closes.
    pub(crate) fn keyed(&self) -> watch::Receiver<Option<Endpoint>> {
        self.0.endpoint.subscribe()
    }

    /// One pipe to the door of the network's machine of `host_key`, by
    /// this machine's own endpoint at the relay machine.toml names: the
    /// road to a machine that says no door that answers (#2828). Both
    /// are held at the same relay, as Banda offers one. None while this
    /// machine has no endpoint, or where that machine does not answer in
    /// time, and for a key that is no other machine of the network.
    pub async fn by_key(&self, host_key: &str) -> Option<Box<dyn Pipe>> {
        self.keyed_pipe(host_key, true).await
    }

    /// The same for a ping, which keeps nothing: on a connection of its
    /// own, closed as the pipe drops, never the one kept for that machine.
    pub(crate) async fn ping_by_key(&self, host_key: &str) -> Option<Box<dyn Pipe>> {
        self.keyed_pipe(host_key, false).await
    }

    /// One stream on the connection `kept` to that machine, dialled where
    /// none stands; or, not kept, on one of its own, as to a machine removed
    /// that is told so.
    async fn keyed_pipe(&self, host_key: &str, kept: bool) -> Option<Box<dyn Pipe>> {
        let key = PublicKey::from_bytes(&key_bytes(host_key)?).ok()?;
        let kept = kept && self.is_other(host_key);
        let goes = || {
            self.relay_to(host_key)
                .filter(|_| !kept || self.is_other(host_key))
        };
        // Each dial asks anew where that machine is reached.
        let dials = || {
            let endpoint = self.0.endpoint.borrow().clone();
            let relay = goes().and_then(|url| url.parse().ok());
            async move { dial(endpoint?, relay?, key).await }
        };
        let opens = async {
            let connection = match kept {
                true => self.0.dials.to(key, dials).await?,
                false => dials().await?,
            };
            // It may have stood, or been waited for: a machine removed
            // since is reached by it no more, closed yet or not.
            goes()?;
            let (send, recv) = connection.open_bi().await.ok()?;
            Some(Box::new(Owned {
                _by: (!kept).then(|| Closes(connection, None)),
                stream: piped(send, recv),
            }) as Box<dyn Pipe>)
        };
        let pipe = tokio::time::timeout(DIALS_WITHIN, opens)
            .await
            .ok()
            .flatten();
        if pipe.is_none() {
            tracing::debug!(machine = %key.fmt_short(), "a machine of the network did not answer by its key");
        }
        pipe
    }
}

/// The connection a stream is on, and the endpoint that made it where
/// that is its own: both close as it drops, so nothing is kept of them (a
/// ping's, `network.ping`, and the telling of a machine removed).
pub(crate) struct Closes(pub(crate) Connection, pub(crate) Option<Endpoint>);

impl Drop for Closes {
    fn drop(&mut self) {
        self.0.close(VarInt::from_u32(0), b"its one pipe ended");
        if let Some(endpoint) = self.1.take() {
            tokio::spawn(async move { endpoint.close().await });
        }
    }
}

/// One stream, both ways, as one pipe.
pub(crate) fn piped(send: SendStream, recv: RecvStream) -> impl Pipe {
    tokio::io::join(recv, send)
}

/// Takes each connection `endpoint` is dialled on, within `door`'s
/// bounds, and hands each stream a device opens on it to the door, until
/// the endpoint closes. A stream goes whole, both ways: the door answers
/// before either side ends it.
async fn answer(endpoint: &Endpoint, door: &Door) {
    let held = Arc::new(Mutex::new(Held::default()));
    while let Some(incoming) = endpoint.accept().await {
        let bounds = door.bounds;
        // Before the handshake no key is proved: those opening are held
        // apart from the pools.
        let peer = door.paired.opens(&incoming.remote_addr());
        let Some(mut holding) = Holding::open(&held, peer, &bounds) else {
            tracing::debug!("a connection by the host key was not taken: too many are opening");
            // One that came straight says nobody, and may be a device's
            // that dials by its relay too: refused, it would give up both.
            match peer.key {
                Some(_) => incoming.refuse(),
                None => incoming.ignore(),
            }
            continue;
        };
        let (pipes, paired) = (door.pipes.clone(), door.paired.clone());
        tokio::spawn(async move {
            let Some(connection) = opened(incoming, bounds.handshake_within).await else {
                return;
            };
            let key = connection.remote_id();
            let whose = paired.dials_as(key.as_bytes());
            let device = whose.device();
            if !holding.moves(whose, key, &bounds) {
                tracing::info!(from = %key.fmt_short(), device, "a connection by the host key was closed: its pool is full");
                connection.close(FULL, b"the door holds its most of these");
                return;
            }
            tracing::info!(from = %key.fmt_short(), device, "a connection by the host key is open");
            let _ended = Ended(connection.clone(), std::time::Instant::now());
            let as_device =
                || connection.set_max_concurrent_bi_streams(VarInt::from_u32(STREAMS_MOST));
            if device {
                as_device();
                // By its own key: a device an invitation let in heard so.
                paired.heard_in(&URL_SAFE_NO_PAD.encode(key.as_bytes()));
            }
            let streams = streams(&connection, &pipes, &paired);
            tokio::pin!(streams);
            let mut changes = paired.changes();
            if !device {
                // Its invitation went: it stays a while, so it hears the
                // door's last word, as the stranger it is now. Its place is
                // another's at once, but where the strangers have no room.
                let gone = async {
                    paired.uninvites(key.as_bytes()).await;
                    holding.moves(Whose::Stranger, key, &bounds);
                    tokio::time::sleep(bounds.uninvited_for).await;
                };
                tokio::select! {
                    () = &mut streams => return,
                    () = gone, if whose == Whose::Invited => {
                        connection.close(GONE, b"its invitation was dropped, or its time is out");
                        return;
                    }
                    () = tokio::time::sleep(bounds.stranger_for) => {
                        connection.close(GONE, b"a device not paired: dial again once paired");
                        return;
                    }
                    // It paired on this connection: a device's now.
                    () = turns(&paired, &mut changes, key, false) => {
                        if !holding.moves(paired.dials_as(key.as_bytes()), key, &bounds) {
                            connection.close(FULL, b"the door holds its most of these");
                            return;
                        }
                        as_device();
                    }
                }
            }
            tokio::select! {
                () = &mut streams => {}
                () = turns(&paired, &mut changes, key, true) => {
                    connection.close(GONE, b"this device was removed");
                }
            }
        });
    }
}

/// Says in the log, as the door lets a connection go, why it ended and
/// how long it lived.
struct Ended(Connection, std::time::Instant);

impl Drop for Ended {
    fn drop(&mut self) {
        let Self(connection, since) = self;
        let why = connection
            .close_reason()
            .map_or_else(|| "the door let it go".to_owned(), |why| why.to_string());
        tracing::info!(
            from = %connection.remote_id().fmt_short(),
            lived = ?since.elapsed(),
            %why,
            "a connection by the host key ended"
        );
    }
}

/// Why the door closed a connection: its pool was full, or its time or
/// its device is gone.
const FULL: VarInt = VarInt::from_u32(1);
pub(crate) const GONE: VarInt = VarInt::from_u32(2);

/// The connection `incoming` opens, if it opens within `within`.
async fn opened(incoming: Incoming, within: Duration) -> Option<Connection> {
    let accepting = match incoming.accept() {
        Ok(accepting) => accepting,
        Err(error) => {
            tracing::debug!(%error, "a connection by the host key was not taken");
            return None;
        }
    };
    match tokio::time::timeout(within, accepting).await {
        Ok(Ok(connection)) => Some(connection),
        Ok(Err(error)) => {
            tracing::debug!(%error, "a connection by the host key did not open");
            None
        }
        Err(_) => {
            tracing::debug!("a connection by the host key did not open in time");
            None
        }
    }
}

/// Hands each stream `connection` opens to `pipes`, until either ends.
async fn streams(connection: &Connection, pipes: &ToDoor, paired: &Paired) {
    let key = connection.remote_id();
    while let Ok((send, recv)) = connection.accept_bi().await {
        // The door bounds the sessions that prove no key yet by whose key
        // brought them (#3376).
        let brought = (*key.as_bytes(), paired.person_of(key.as_bytes()));
        if pipes
            .send((Box::new(piped(send, recv)), Some(brought)))
            .await
            .is_err()
        {
            return;
        }
    }
}

/// Ends once `key` is a device this machine has paired, where `device`
/// is false, or is one no more, where it is true.
async fn turns(paired: &Paired, changes: &mut watch::Receiver<u64>, key: PublicKey, device: bool) {
    while paired.comes(key.as_bytes()) == device {
        if changes.changed().await.is_err() {
            std::future::pending::<()>().await;
        }
    }
}

/// Where a connection counts: opening or open, whose, and of which key;
/// of none where it opens straight from an address.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct Counted {
    opening: bool,
    whose: Whose,
    key: Option<PublicKey>,
}

/// How many connections the door holds now, by where each counts.
#[derive(Default)]
struct Held(HashMap<Counted, usize>);

impl Held {
    /// Counts one more at `at`, unless its pool has `most`, or its key
    /// `each` there.
    fn takes(&mut self, at: Counted, (most, each): (usize, usize)) -> bool {
        let pool = |one: &Counted| (one.opening, one.whose) == (at.opening, at.whose);
        let theirs = self.0.iter().filter(|(one, _)| pool(one));
        let all: usize = theirs.map(|(_, has)| has).sum();
        let room = all < most && self.0.get(&at).copied().unwrap_or(0) < each;
        if room {
            *self.0.entry(at).or_default() += 1;
        }
        room
    }

    /// Counts one at `at` no more.
    fn gives_back(&mut self, at: Counted) {
        if let Some(has) = self.0.get_mut(&at) {
            *has -= 1;
            if *has == 0 {
                self.0.remove(&at);
            }
        }
    }
}

/// One connection the door counts while it holds it: opening, then in
/// its key's pool; it counts no more once dropped.
struct Holding {
    held: Arc<Mutex<Held>>,
    at: Counted,
}

impl Holding {
    /// Counts one more connection opening at `at` ([`Paired::opens`]),
    /// unless theirs or that key's have their most.
    fn open(held: &Arc<Mutex<Held>>, at: Counted, bounds: &Bounds) -> Option<Holding> {
        let most = bounds.opening_most;
        let each = at.key.map_or(most, |_| bounds.opening_each);
        let taken = held.lock().unwrap().takes(at, (most, each));
        taken.then(|| Holding {
            held: held.clone(),
            at,
        })
    }

    /// Counts it in the pool of `whose`, whose `key` is, as it opened or
    /// was paired since: false where that pool or the key has its most, and
    /// it counts where it did until it drops.
    fn moves(&mut self, whose: Whose, key: PublicKey, bounds: &Bounds) -> bool {
        let to = Counted {
            opening: false,
            whose,
            key: Some(key),
        };
        let mut now = self.held.lock().unwrap();
        let taken = now.takes(to, bounds.room(whose));
        if taken {
            now.gives_back(std::mem::replace(&mut self.at, to));
        }
        taken
    }
}

impl Drop for Holding {
    fn drop(&mut self) {
        let mut now = self.held.lock().unwrap_or_else(|held| held.into_inner());
        now.gives_back(self.at);
    }
}

/// How long a telling may take, and how long one not taken waits.
struct Pace {
    within: Duration,
    again: Duration,
    again_most: Duration,
}

impl Pace {
    /// As the endpoint dials and binds again.
    const RELAY: Pace = Pace {
        within: DIALS_WITHIN,
        again: AGAIN,
        again_most: AGAIN_AT_MOST,
    };
}

/// How long a list told stands before it is read again, though nothing
/// said it changed.
const LOOKS_AGAIN: Duration = Duration::from_secs(60 * 60);

/// What a telling was answered.
enum Told {
    /// Taken whole.
    Taken,
    /// Let in, or no common protocol: a relay with no check of Banda's.
    Stock,
    /// Refused for another reason, not answered, or not reached.
    NotTaken(String),
}

/// Tells the relay `endpoint` comes to, each time it comes, the keys
/// `keys` says, read anew as `changes` says, and says in `told` what it
/// took. Ends where the relay is not to be told: neither Banda's nor the
/// Person's own.
async fn tells(
    endpoint: &Endpoint,
    mut changes: watch::Receiver<u64>,
    keys: impl Fn() -> Keys,
    told: &watch::Sender<Latest>,
    pace: Pace,
) {
    let mut status = endpoint.home_relay_status();
    let (mut warned, mut left_said) = (false, false);
    let mut wait = pace.again;
    loop {
        // It tells as it comes to its relay: before, the relay may not
        // know it, and a list told would be refused. Each coming tells
        // anew, as the relay cuts a machine whose list it needs anew.
        // Away from its relay, what it took is not known: no ask waits
        // for it.
        told.send_replace(Latest::Pending);
        let url = loop {
            if let Some(one) = status.get().iter().find(|one| one.is_connected()) {
                break one.url().clone();
            }
            if status.updated().await.is_err() {
                return;
            }
        };
        let origin = url.origin().ascii_serialization();
        if !vouched::may_tell(&url) {
            told.send_replace(Latest::NoList(origin));
            tracing::warn!(
                relay = %url,
                "the relay is not told this network's keys: it is neither Banda's, reached by https, nor at a loopback or tailnet address"
            );
            return;
        }
        let mut taken = None::<Keys>;
        let mut ordinary_only = false;
        loop {
            changes.borrow_and_update();
            let mut now = keys().told_as(ordinary_only);
            if let Some(left) = now.left_said(&mut left_said) {
                tracing::warn!("{left}");
            }
            let answer = match now.too_large() {
                Some(why) => {
                    if !std::mem::replace(&mut warned, true) {
                        tracing::warn!("{why}");
                    }
                    // When the list fits again, tell it even if it is
                    // exactly the last one. Readers need its answer.
                    taken = None;
                    told.send_replace(Latest::Pending);
                    None
                }
                None => {
                    warned = false;
                    let again = taken.as_ref() != Some(&now);
                    match again {
                        true => Some(tell(endpoint, &url, &now, pace.within).await),
                        false => None,
                    }
                }
            };
            match answer {
                None => {}
                Some(Told::Taken) => {
                    tracing::info!(keys = now.count(), "the relay was told this network's keys");
                    told.send_replace(if ordinary_only {
                        Latest::Devices(origin.clone(), now.clone())
                    } else {
                        Latest::Taken(origin.clone(), now.clone())
                    });
                    (taken, wait) = (Some(now), pace.again);
                }
                Some(Told::Stock) => {
                    // Told again as the endpoint comes to it again, as to a
                    // relay that became Banda's at its address; no sooner
                    // than the longest wait, as the telling holds its key
                    // there for a moment beside the endpoint's.
                    tracing::info!(
                        "the relay has no check of Banda's: it is told this network's keys again as this machine comes to it again"
                    );
                    // It lets in any key: none waits to be told.
                    told.send_replace(Latest::NoList(origin.clone()));
                    let (left, ()) =
                        tokio::join!(status.updated(), tokio::time::sleep(pace.again_most));
                    match left {
                        Ok(_) => break,
                        Err(_) => return,
                    }
                }
                Some(Told::NotTaken(why)) => {
                    // Keep removals going on a relay from before passes.
                    // Try passes anew on the next connection.
                    if !now.passes.is_empty() && vouched::unread(&why) {
                        ordinary_only = true;
                        now = now.told_as(true);
                        tracing::warn!("this relay does not take invitation passes yet");
                    }
                    // It may have kept it, or kept it late: what it holds is
                    // not known, so the next list is told. No ask waits on
                    // it meanwhile, but where the last list stands.
                    taken = None;
                    let too_soon = vouched::too_soon(&why);
                    if too_soon {
                        // This relay accepts a list once a second. Changes
                        // inside that second go in the same next list.
                        wait = pace.again;
                    } else if ordinary_only {
                        told.send_replace(Latest::NoPasses(origin.clone()));
                    } else {
                        told.send_replace(Latest::Pending);
                    }
                    // A machine the relay takes for a device waits the
                    // longest, as another machine's word makes it one.
                    if vouched::not_a_machine(&why) {
                        wait = pace.again_most;
                    }
                    tracing::debug!(
                        why,
                        ?wait,
                        "the relay did not take this network's keys: told again"
                    );
                    // A new list can hurry a retry outside that second. The
                    // network's other news does not hurry it. No more
                    // once it leaves its relay.
                    let again = tokio::time::sleep(wait);
                    tokio::pin!(again);
                    let left = loop {
                        tokio::select! {
                            () = &mut again => break false,
                            changed = changes.changed(), if !too_soon => {
                                if changed.is_err() || keys().told_as(ordinary_only) != now {
                                    break false;
                                }
                            }
                            left = status.updated() => match left {
                                Ok(_) => break true,
                                Err(_) => return,
                            },
                        }
                    };
                    wait = (wait * 2).min(pace.again_most);
                    match left {
                        true => break,
                        false => continue,
                    }
                }
            }
            // Until the list changes, or the endpoint leaves its relay. Its
            // status says nothing new while it stays, so any word from it is
            // a leaving, though it may be back by the time it is read; and
            // only here is it read, so no leaving goes unseen. It looks
            // again in a while all the same, as what changes with time, a
            // machine removed long enough ago, says no change.
            tokio::select! {
                () = tokio::time::sleep(LOOKS_AGAIN) => {}
                changed = changes.changed() => if changed.is_err() {
                    return;
                },
                left = status.updated() => match left {
                    Ok(_) => break,
                    Err(_) => return,
                },
            }
        }
    }
}

/// Tells `keys` once at `url`, as `endpoint` reaches it: by its key, its
/// resolver and the certificates it trusts.
async fn tell(endpoint: &Endpoint, url: &RelayUrl, keys: &Keys, within: Duration) -> Told {
    let Ok(dns) = endpoint.dns_resolver() else {
        return Told::NotTaken("the endpoint is closed".to_owned());
    };
    let client = ClientBuilder::new(url.clone(), endpoint.secret_key().clone(), dns.clone())
        .tls_client_config(endpoint.tls_config().clone())
        .min_protocol_version(iroh::RelayProtocolVersion::V3)
        .auth_token(keys.token());
    match tokio::time::timeout(within, client.connect()).await {
        Err(_) => Told::NotTaken(format!("no answer in {within:?}")),
        // Let in, or an older relay, which speaks no protocol it is told by.
        Ok(
            Ok(_)
            | Err(
                ConnectError::NoCommonProtocolVersion { .. }
                | ConnectError::BadVersionHeader { .. },
            ),
        ) => Told::Stock,
        Ok(Err(ConnectError::Handshake {
            source: handshake::Error::ServerDeniedAuth { reason, .. },
            ..
        })) => match keys.taken(&reason) {
            true => Told::Taken,
            false => Told::NotTaken(reason),
        },
        Ok(Err(error)) => Told::NotTaken(error.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::kept::live;
    use super::*;
    use crate::DeviceKind;
    use crate::host;
    use crate::{Add, HOST_KEY};
    use banda_kernel::devices;
    use banda_kernel::devices::Devices;
    use base64::Engine;
    use base64::engine::general_purpose::URL_SAFE_NO_PAD;
    use iroh::EndpointAddr;
    use iroh::endpoint::ConnectionError;
    use iroh::endpoint::presets;
    use iroh::{RelayMode, SecretKey};
    use iroh_relay::server::{Access, AccessControl, ClientRequest};
    use ring::signature::KeyPair;
    use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};

    #[test]
    fn the_endpoint_is_the_host_key() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join(HOST_KEY);
        let (made, seed) = host::key(&file).unwrap();
        let seed = seed.expect("ring's own layout has a seed");
        let (read, again) = host::key(&file).unwrap();
        let again = again.unwrap();
        assert_eq!(seed, again, "the seed is the file's");
        assert_eq!(made.public_key().as_ref(), read.public_key().as_ref());
        let iroh = SecretKey::from_bytes(&seed).public();
        assert_eq!(iroh.as_bytes().as_slice(), made.public_key().as_ref());
    }

    /// A device dials the machine by its host key and reads what the door
    /// answers over one stream, the relay out of reach.
    #[tokio::test]
    async fn a_device_that_dials_the_host_key_reaches_the_door() {
        let dir = tempfile::tempdir().unwrap();
        let paired = Paired::open(dir.path(), PersonId::new()).unwrap();
        let (to_door, pipes) = devices::pipes();
        let door = axum::Router::new().route("/", axum::routing::get(|| async { "the door" }));
        tokio::spawn(async move { axum::serve(pipes, door).await });
        let (_relay, relay) = watch::channel(Some("http://127.0.0.1:9".to_owned()));
        let mut listens = paired.answer_at_key(relay, to_door);
        let wait = Duration::from_secs(10);
        let at = tokio::time::timeout(wait, listens.wait_for(|at| !at.is_empty()))
            .await
            .expect("the endpoint binds")
            .unwrap()
            .clone();

        let device = Endpoint::builder(presets::Minimal)
            .relay_mode(RelayMode::Disabled)
            .bind()
            .await
            .unwrap();
        let id = iroh::PublicKey::from_bytes(&paired.host_key()).unwrap();
        let mut addr = EndpointAddr::new(id);
        for at in at {
            let ip = if at.ip().is_unspecified() {
                match at {
                    SocketAddr::V4(_) => std::net::Ipv4Addr::LOCALHOST.into(),
                    SocketAddr::V6(_) => std::net::Ipv6Addr::LOCALHOST.into(),
                }
            } else {
                at.ip()
            };
            addr = addr.with_ip_addr(SocketAddr::new(ip, at.port()));
        }
        let answered = tokio::time::timeout(wait, async {
            let connection = device.connect(addr, ALPN).await.unwrap();
            let (mut send, mut recv) = connection.open_bi().await.unwrap();
            let asked = "GET / HTTP/1.1\r\nHost: door\r\nConnection: close\r\n\r\n";
            send.write_all(asked.as_bytes()).await.unwrap();
            let answer = recv.read_to_end(64 * 1024).await.unwrap();
            String::from_utf8(answer).unwrap()
        })
        .await
        .expect("the door answers");
        assert!(answered.starts_with("HTTP/1.1 200"), "{answered}");
        assert!(answered.ends_with("the door"), "{answered}");
        device.close().await;
    }

    /// A machine whose door, a page, is served by its key at `relay`.
    async fn at_relay(
        dir: &tempfile::TempDir,
        name: &str,
        relay: watch::Receiver<Option<String>>,
    ) -> Paired {
        let state = dir.path().join(name);
        std::fs::create_dir(&state).unwrap();
        let paired = Paired::open(&state, PersonId::new()).unwrap();
        let (to_door, pipes) = devices::pipes();
        let page =
            axum::Router::new().route("/", axum::routing::get(move || async move { "the door" }));
        tokio::spawn(async move { axum::serve(pipes, page).await });
        let mut listens = paired.answer_at_key(relay, to_door);
        // Binding the local sockets says nothing about whether the
        // relay can already reach this machine (#3720).
        let online = async {
            listens.wait_for(|at| !at.is_empty()).await.unwrap();
            let endpoint = paired.0.endpoint.borrow().clone().unwrap();
            endpoint.online().await;
        };
        tokio::time::timeout(Duration::from_secs(10), online)
            .await
            .unwrap_or_else(|_| panic!("{name} did not connect to the test relay"));
        paired
    }

    /// What the door at the end of `pipe` answers, if it does.
    async fn answer(mut pipe: Box<dyn Pipe>) -> Option<String> {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let asked = "GET / HTTP/1.1\r\nHost: door\r\nConnection: close\r\n\r\n";
        pipe.write_all(asked.as_bytes()).await.ok()?;
        let mut answer = String::new();
        pipe.read_to_string(&mut answer).await.ok()?;
        answer.ends_with("the door").then_some(answer)
    }

    /// Whether the door answers on `pipe`, which stays open.
    async fn hears(pipe: &mut Box<dyn Pipe>) -> bool {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let asked = b"GET / HTTP/1.1\r\nHost: door\r\n\r\n";
        pipe.write_all(asked).await.is_ok()
            && pipe.read(&mut [0; 1024]).await.is_ok_and(|read| read > 0)
    }

    /// Waits for `pipe` to end.
    async fn ends(pipe: &mut Box<dyn Pipe>) {
        let mut rest = Vec::new();
        let ended = tokio::io::AsyncReadExt::read_to_end(pipe, &mut rest);
        let ended = tokio::time::timeout(Duration::from_secs(20), ended).await;
        assert!(ended.is_ok(), "it ends");
    }

    /// A machine of the network reaches another's door by its key,
    /// through the relay both are dialled at, with no door on the
    /// tailnet (#2828), and comes as one of the network: not held as a
    /// stranger is.
    #[tokio::test(flavor = "multi_thread")]
    async fn a_machine_of_the_network_reaches_anothers_door_by_its_key_through_the_relay() {
        let (_, url, _relay) = iroh::test_utils::run_relay_server().await.unwrap();
        let dir = tempfile::tempdir().unwrap();
        let (_keep, relay) = watch::channel(Some(url.to_string()));
        let arc = at_relay(&dir, "arc", relay.clone()).await;
        let mac = at_relay(&dir, "mac", relay).await;
        let admit = crate::Admit {
            host_key: mac.host_key_text(),
            name: "m1pro".to_owned(),
        };
        let log = (arc.admit(crate::invited::Owner::machine(), admit, None)).unwrap();
        mac.join(crate::invited::Owner::machine(), log, None)
            .unwrap();
        assert!(arc.comes(&mac.host_key()) && mac.comes(&arc.host_key()));
        // Were the Mac not met, arc would say where it asked (#2831).
        let why = arc.unreached(&arc.others()[0]);
        assert!(
            why.starts_with("m1pro serves no door that answers; it does not answer through "),
            "{why}"
        );

        let (wait, arc_key) = (Duration::from_secs(20), arc.host_key_text());
        let pipe = tokio::time::timeout(wait, mac.by_key(&arc_key))
            .await
            .unwrap()
            .expect("arc answers by its key");
        assert!(answer(pipe).await.is_some(), "arc's door answers");

        // Removed from the network, the Mac is a stranger again at once:
        // the connection it held ends, and the door is not its any more.
        // The door answers first, so it holds the connection as a
        // device's before the removal.
        let mut held = mac.by_key(&arc_key).await.expect("held");
        assert!(hears(&mut held).await, "the door answers");
        arc.remove_machine(crate::invited::Owner::machine(), &mac.host_key_text(), None)
            .unwrap();
        assert!(!arc.comes(&mac.host_key()));
        ends(&mut held).await;
        // And the Mac, which still has arc as a member, dials anew.
        let again = mac.by_key(&arc_key).await.expect("dialled anew");
        assert!(
            answer(again).await.is_some(),
            "a stranger is let in to pair"
        );

        // A machine that is no member is not reached by a key no one dials.
        let stranger = URL_SAFE_NO_PAD.encode([9; 32]);
        let none = tokio::time::timeout(wait, mac.by_key(&stranger))
            .await
            .unwrap();
        assert!(none.is_none());
    }

    /// #5607: calls at once to a machine no connection stands to are streams
    /// on one, more of them than its door lets a key open; the dial goes on for
    /// the rest where the one it began for is let go of; and a machine removed
    /// here is reached no more by the connection that stands.
    #[tokio::test(flavor = "multi_thread")]
    async fn calls_at_once_to_a_machine_make_one_connection() {
        let (_, url, _relay) = iroh::test_utils::run_relay_server().await.unwrap();
        let dir = tempfile::tempdir().unwrap();
        let (at_arc, arcs) = watch::channel(Some(url.to_string()));
        let (_keep, macs) = watch::channel(Some(url.to_string()));
        let arc = at_relay(&dir, "arc", arcs).await;
        let mac = at_relay(&dir, "mac", macs).await;
        crate::joining::tests::pair(&arc, &mac);
        let key = arc.host_key_text();
        let opened = || {
            let endpoint = mac.0.endpoint.borrow().clone().unwrap();
            endpoint.metrics().socket.num_conns_opened.get()
        };
        let asks = async || answer(mac.by_key(&key).await?).await;
        // Arc leaves its relay, and has gone as this returns: one still closing
        // refuses a dial at once, where the test needs it left unanswered.
        let leaves = async || {
            let left = arc.0.endpoint.borrow().clone().unwrap();
            let stood = (mac.0.dials.0.lock().unwrap().values().next()).map(|one| one.dial.clone());
            at_arc.send(None).unwrap();
            stood.unwrap().await.unwrap().closed().await;
            while !left.is_closed() {
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        };

        let before = opened();
        let answers = futures::future::join_all((0..12).map(|_| asks())).await;
        assert!(answers.iter().all(Option::is_some), "{answers:?}");
        assert_eq!(opened() - before, 1, "each is a stream on the one");

        // The first dial's connection ends at once: who joined it dials anew.
        let (ends, dials) = (KeptDials::default(), AtomicUsize::new(0));
        let to = PublicKey::from_bytes(&key_bytes(&key).unwrap()).unwrap();
        let ended = || {
            let first = dials.fetch_add(1, SeqCst) == 0;
            let endpoint = mac.0.endpoint.borrow().clone().unwrap();
            let made = dial(endpoint, url.clone(), to);
            async move {
                made.await.inspect(|made| {
                    if first {
                        made.close(VarInt::from_u32(0), b"the test's");
                    }
                })
            }
        };
        let (_, joined) = tokio::join!(ends.to(to, ended), ends.to(to, ended));
        assert!(live(&joined));
        assert_eq!(dials.load(SeqCst), 2);

        // Arc is away, and the first to dial it is let go of.
        leaves().await;
        let first = tokio::time::timeout(Duration::from_secs(1), mac.by_key(&key));
        let next = async {
            tokio::time::sleep(Duration::from_millis(200)).await;
            asks().await
        };
        let back = async {
            tokio::time::sleep(Duration::from_secs(2)).await;
            at_arc.send(Some(url.to_string())).unwrap();
        };
        let (first, next, ()) = tokio::join!(first, next, back);
        assert!(first.is_err(), "it was let go of as it dialled");
        assert!(next.is_some(), "arc is back, and the same dial met it");

        // Arc is removed as a call waits for it, and then it is back.
        leaves().await;
        let back = async {
            tokio::time::sleep(Duration::from_millis(500)).await;
            mac.remove_machine(crate::invited::Owner::machine(), &key, None)
                .unwrap();
            at_arc.send(Some(url.to_string())).unwrap();
        };
        let (waited, ()) = tokio::join!(mac.by_key(&key), back);
        assert!(waited.is_none(), "it was removed as the call waited");
        assert!(mac.by_key(&key).await.is_none(), "it is removed here");
    }

    /// A machine this one removed is let go of here, though it has not heard:
    /// what is open to it ends, and what it opened here, no call goes to it,
    /// and its telling keeps nothing. Another machine's connection stands. As one of the network
    /// again it is dialled anew, and what ended stays so.
    #[tokio::test(flavor = "multi_thread")]
    async fn a_machine_removed_here_is_let_go_of_by_this_one() {
        let (_, url, _relay) = iroh::test_utils::run_relay_server().await.unwrap();
        let dir = tempfile::tempdir().unwrap();
        let (_keep, relay) = watch::channel(Some(url.to_string()));
        let mac = at_relay(&dir, "mac", relay.clone()).await;
        let arc = at_relay(&dir, "arc", relay.clone()).await;
        let lab = at_relay(&dir, "lab", relay).await;
        let owner = crate::invited::Owner::machine;
        crate::joining::tests::pair(&mac, &arc);
        crate::joining::tests::pair(&mac, &lab);
        let (arc_key, lab_key) = (arc.host_key_text(), lab.host_key_text());
        let mut to_arc = mac.by_key(&arc_key).await.expect("arc");
        let mut to_lab = mac.by_key(&lab_key).await.expect("lab");
        let mut from_arc = arc.by_key(&mac.host_key_text()).await.expect("the Mac");
        assert!(hears(&mut to_arc).await && hears(&mut to_lab).await && hears(&mut from_arc).await);
        let kept = || mac.0.dials.0.lock().unwrap().len();
        assert_eq!(kept(), 2);

        mac.remove_machine(owner(), &arc_key, None).unwrap();
        ends(&mut to_arc).await;
        ends(&mut from_arc).await;
        assert!(arc.comes(&mac.host_key()), "arc has not heard");
        assert!(mac.by_key(&arc_key).await.is_none(), "no call goes to it");
        assert!(hears(&mut to_lab).await, "the lab's stands");
        // It is told so by a connection of the telling's own.
        mac.0.telling.lock().unwrap().insert(arc_key.clone());
        let tells = mac.by_key(&arc_key).await.expect("it is told");
        assert!(answer(tells).await.is_some());
        assert_eq!(kept(), 1, "the lab's alone");
        mac.0.telling.lock().unwrap().clear();

        // The lab removes the Mac, which leaves that network, and Arc
        // hears it is out: the two are one network anew.
        lab.take(owner(), mac.entries()).unwrap();
        lab.remove_machine(owner(), &mac.host_key_text(), None)
            .unwrap();
        mac.take(owner(), lab.entries()).unwrap();
        ends(&mut to_lab).await;
        assert_eq!(kept(), 0);
        arc.take(owner(), lab.entries()).unwrap();
        crate::joining::tests::pair(&mac, &arc);
        let again = mac.by_key(&arc_key).await.expect("dialled anew");
        assert!(answer(again).await.is_some());
        assert!(!hears(&mut to_arc).await && !hears(&mut from_arc).await);
    }

    /// A dial under way as its machine is let go of makes no connection, and
    /// who waits for it hears so at once; another machine's goes on.
    #[tokio::test(start_paused = true)]
    async fn a_dial_let_go_of_goes_on_no_more() {
        let (kept, went) = (KeptDials::default(), Arc::new(AtomicUsize::new(0)));
        let key = |seed| SecretKey::from_bytes(&[seed; 32]).public();
        let slow = || {
            let went = went.clone();
            async move {
                tokio::time::sleep(Duration::from_secs(5)).await;
                went.fetch_add(1, SeqCst);
                None
            }
        };
        let stays = URL_SAFE_NO_PAD.encode(key(1).as_bytes());
        let lets_go = async {
            tokio::time::sleep(Duration::from_secs(1)).await;
            kept.keep_only(|one| one == stays);
            assert_eq!(kept.0.lock().unwrap().len(), 1);
        };
        let gone = async {
            let since = tokio::time::Instant::now();
            assert!(kept.to(key(2), slow).await.is_none());
            since.elapsed()
        };
        let (_, gone, ()) = tokio::join!(kept.to(key(1), slow), gone, lets_go);
        assert!(gone < Duration::from_secs(2), "{gone:?}");
        tokio::time::sleep(Duration::from_secs(5)).await;
        assert_eq!(went.load(SeqCst), 1, "the one that stays");
    }

    /// One that joins a dial which makes none dials once more, with the others
    /// that joined; one that began it does not. A dial that panics made none,
    /// and the next goes on.
    #[tokio::test]
    async fn who_joined_a_dial_that_made_none_dials_once_more() {
        let (kept, dials) = (KeptDials::default(), AtomicUsize::new(0));
        let key = |seed| SecretKey::from_bytes(&[seed; 32]).public();
        let none = || {
            dials.fetch_add(1, SeqCst);
            async {
                tokio::time::sleep(Duration::from_millis(50)).await;
                None
            }
        };
        assert!(kept.to(key(1), none).await.is_none());
        assert_eq!(dials.load(SeqCst), 1);
        futures::future::join_all((0..5).map(|_| kept.to(key(1), none))).await;
        assert_eq!(dials.load(SeqCst), 3, "one, and one for all who joined it");

        let panics = || async { panic!("a dial of the test's") };
        assert!(kept.to(key(2), panics).await.is_none());
        assert!(kept.to(key(2), none).await.is_none());
        assert_eq!(dials.load(SeqCst), 4);
    }

    /// A relay that lets in the keys `named` tells it, as Banda's does by
    /// what each machine told: anyone, until it is set.
    #[derive(Default)]
    struct ByList(std::sync::OnceLock<Paired>);

    impl std::fmt::Debug for ByList {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str("ByList")
        }
    }

    impl AccessControl for ByList {
        async fn on_connect(&self, request: &ClientRequest) -> Access {
            let Some(named) = self.0.get() else {
                return Access::Allow;
            };
            let (keys, key) = (named.vouches(), *request.endpoint_id().as_bytes());
            let why = match request.auth_token() {
                Some(_) => format!("keys1 taken {}", keys.count()),
                None if keys.machines.contains(&key) || keys.devices.contains(&key) => {
                    return Access::Allow;
                }
                None => vouched::UNKNOWN.to_owned(),
            };
            Access::Deny { reason: Some(why) }
        }
    }

    /// #5168: a member's device comes in at their machine's door through
    /// the relay, by the key that machine alone names. The relay lets the
    /// key dial the network's other machines too: there the door takes it
    /// for a stranger, and knows no such device.
    #[tokio::test(flavor = "multi_thread")]
    async fn a_members_device_is_let_in_by_its_machine_and_is_a_stranger_at_the_others() {
        use crate::tests::{asking, bare, holding};
        let list = Arc::new(ByList::default());
        let (_, url, _relay) = iroh::test_utils::run_relay_server_with_access(false, list.clone())
            .await
            .unwrap();
        let dir = tempfile::tempdir().unwrap();
        let (_keep, relay) = watch::channel(Some(url.to_string()));
        let arc = at_relay(&dir, "arc", relay.clone()).await;
        let mac = at_relay(&dir, "mac", relay).await;
        crate::joining::tests::pair(&arc, &mac);
        assert!(list.0.set(arc.clone()).is_ok());

        let seed = [5; 32];
        let key = *SecretKey::from_bytes(&seed).public().as_bytes();
        let role = Some(banda_kernel::access::Role::Member);
        let (_, secret, _) = arc
            .invite(None, arc.0.owner, role, Some("Ann".into()))
            .unwrap();
        let mut asks = asking(5, "Ann's phone", "AAAA-0005");
        asks.key = key;
        let ann = bare(arc.ask(holding(asks, &secret)))
            .await
            .unwrap()
            .unwrap();
        assert!(ann.member.is_some());
        arc.taken_in(ann.device);
        assert!(arc.vouches().devices.contains(&key));

        let phone = endpoint(&seed, url.clone(), vec![]).await.unwrap();
        let to = async |machine: &Paired| {
            let id = PublicKey::from_bytes(&machine.host_key()).unwrap();
            let at = EndpointAddr::new(id).with_relay_url(url.clone());
            let dialled = tokio::time::timeout(Duration::from_secs(20), phone.connect(at, ALPN));
            dialled.await.unwrap().unwrap()
        };
        let at_arc = to(&arc).await;
        assert_eq!(opens(&at_arc, 40).await, 40, "a device's at arc");
        assert!(arc.device(ann.device).is_some());

        let at_mac = to(&mac).await;
        let few = opens(&at_mac, 40).await;
        assert_eq!(few, banda_link::STREAMS as usize, "a stranger's at the Mac");
        assert!(!mac.comes(&key) && !mac.vouches().devices.contains(&key));
        assert!(mac.device(ann.device).is_none(), "its hello proves no one");

        arc.remove_apart(ann.device, None).unwrap();
        assert_eq!(closed_with(&at_arc).await, GONE);
        assert!(!arc.vouches().devices.contains(&key));
    }

    /// Bounds small enough to fill in a test.
    const SMALL: Bounds = Bounds {
        network_most: 2,
        members_most: 2,
        paired_each: 1,
        invited_most: 1,
        strangers_most: 2,
        stranger_each: 1,
        stranger_for: Duration::from_secs(30),
        uninvited_for: Duration::from_millis(500),
        opening_most: 4,
        opening_each: 4,
        handshake_within: Duration::from_secs(5),
    };

    /// A door of `bounds`, with a page that answers behind it, and where
    /// a device dials it.
    async fn door(bounds: Bounds) -> (tempfile::TempDir, Paired, EndpointAddr) {
        let dir = tempfile::tempdir().unwrap();
        let paired = Paired::open(dir.path(), PersonId::new()).unwrap();
        let (pipes, listener) = devices::pipes();
        let page = axum::Router::new().route("/", axum::routing::get(|| async { "the door" }));
        tokio::spawn(async move { axum::serve(listener, page).await });
        let (relay, follows) = watch::channel(Some("http://127.0.0.1:9".to_owned()));
        let (bound, mut listens) = watch::channel(Vec::new());
        let (_, seed) = host::key(&dir.path().join(HOST_KEY)).unwrap();
        let door = Door {
            pipes,
            paired: paired.clone(),
            bounds,
        };
        tokio::spawn(async move {
            keep(seed.unwrap(), follows, door, bound).await;
            drop(relay);
        });
        let at = tokio::time::timeout(
            Duration::from_secs(10),
            listens.wait_for(|at| !at.is_empty()),
        )
        .await
        .expect("the endpoint binds")
        .unwrap()
        .clone();
        let id = iroh::PublicKey::from_bytes(&paired.host_key()).unwrap();
        let mut addr = EndpointAddr::new(id);
        for at in at {
            let ip = match at {
                SocketAddr::V4(_) if at.ip().is_unspecified() => {
                    std::net::Ipv4Addr::LOCALHOST.into()
                }
                SocketAddr::V6(_) if at.ip().is_unspecified() => {
                    std::net::Ipv6Addr::LOCALHOST.into()
                }
                _ => at.ip(),
            };
            addr = addr.with_ip_addr(SocketAddr::new(ip, at.port()));
        }
        (dir, paired, addr)
    }

    /// An endpoint of `secret`'s key, with no relay.
    async fn bound(secret: SecretKey) -> Endpoint {
        Endpoint::builder(presets::Minimal)
            .secret_key(secret)
            .relay_mode(RelayMode::Disabled)
            .bind()
            .await
            .unwrap()
    }

    /// The key an invitation of `secret` is dialled by, its pass.
    fn pass_of(secret: &str) -> SecretKey {
        let secret = key_bytes(secret).unwrap();
        crate::dialled::Seed(crate::vouched::pass_seed(&secret)).secret()
    }

    /// A device of the key `seed`, which `paired` pairs where `pair`.
    async fn device(seed: u8, paired: &Paired, pair: bool) -> (Endpoint, banda_kernel::DeviceId) {
        let secret = SecretKey::from_bytes(&[seed; 32]);
        let key = URL_SAFE_NO_PAD.encode(secret.public().as_bytes());
        let id = match pair {
            true => {
                let add = Add {
                    key,
                    name: format!("device {seed}"),
                    kind: DeviceKind::Browser,
                    origin: None,
                    here: false,
                    again: false,
                };
                paired.add_as(add, None, paired.0.owner).unwrap().id
            }
            false => banda_kernel::DeviceId::new(),
        };
        let endpoint = bound(secret).await;
        (endpoint, id)
    }

    /// What the door answers over one stream of `connection`.
    async fn asks(connection: &Connection) -> String {
        let (mut send, mut recv) = connection.open_bi().await.unwrap();
        let asked = "GET / HTTP/1.1\r\nHost: door\r\nConnection: close\r\n\r\n";
        send.write_all(asked.as_bytes()).await.unwrap();
        String::from_utf8(recv.read_to_end(64 * 1024).await.unwrap()).unwrap()
    }

    /// The code the door closed `connection` with, once it does.
    async fn closed_with(connection: &Connection) -> VarInt {
        let closed = tokio::time::timeout(Duration::from_secs(10), connection.closed());
        match closed.await.expect("the door closes it") {
            ConnectionError::ApplicationClosed(close) => close.error_code,
            other => panic!("closed otherwise: {other}"),
        }
    }

    /// Strangers who fill their pool lock no paired device out, and the
    /// next stranger is refused, the devices not counted against it.
    #[tokio::test]
    async fn strangers_that_fill_their_pool_lock_no_paired_device_out() {
        let bounds = Bounds {
            network_most: 3,
            ..SMALL
        };
        let (_dir, paired, at) = door(bounds).await;
        let mut held = Vec::new();
        for seed in [1, 2] {
            let (device, _) = device(seed, &paired, true).await;
            let connection = device.connect(at.clone(), ALPN).await.unwrap();
            held.push((device, connection));
        }
        for seed in [10, 11] {
            let (stranger, _) = device(seed, &paired, false).await;
            let connection = stranger.connect(at.clone(), ALPN).await.unwrap();
            assert!(
                asks(&connection).await.ends_with("the door"),
                "a stranger may ask"
            );
            held.push((stranger, connection));
        }
        let (third, _) = device(12, &paired, false).await;
        let third = third.connect(at.clone(), ALPN).await.unwrap();
        assert_eq!(
            closed_with(&third).await,
            FULL,
            "the strangers' pool is full"
        );

        let (mac, _) = device(3, &paired, true).await;
        let mac = mac.connect(at.clone(), ALPN).await.unwrap();
        assert!(
            asks(&mac).await.ends_with("the door"),
            "a device still comes in"
        );
        for (_, connection) in &held {
            assert!(connection.close_reason().is_none());
        }

        let (late, _) = device(4, &paired, true).await;
        let late = late.connect(at, ALPN).await.unwrap();
        assert_eq!(closed_with(&late).await, FULL, "the devices' pool is full");
    }

    /// A key holds no more connections than its pool lets each.
    #[tokio::test]
    async fn a_stranger_holds_one_connection() {
        let (_dir, paired, at) = door(SMALL).await;
        let (stranger, _) = device(10, &paired, false).await;
        let first = stranger.connect(at.clone(), ALPN).await.unwrap();
        assert!(asks(&first).await.ends_with("the door"));
        let other = bound(SecretKey::from_bytes(&[10; 32])).await;
        let second = other.connect(at, ALPN).await.unwrap();
        assert_eq!(closed_with(&second).await, FULL);
    }

    /// Two devices that hold one invitation dial by one pass: the door
    /// holds one connection of it, a stranger's, as the pass is no device.
    #[tokio::test]
    async fn two_devices_on_one_invitation_hold_one_strangers_connection() {
        let bounds = Bounds {
            uninvited_for: Duration::from_secs(3),
            ..SMALL
        };
        let (_dir, paired, at) = door(bounds).await;
        let (id, secret, _) = paired.invite(None, paired.0.owner, None, None).unwrap();
        let pass = pass_of(&secret);
        assert!(
            !paired.comes(pass.public().as_bytes()),
            "the pass is no device"
        );
        let mut dialled = Vec::new();
        for _ in 0..2 {
            let one = bound(pass.clone()).await;
            let connection = one.connect(at.clone(), ALPN).await.unwrap();
            dialled.push((one, connection));
        }
        assert!(asks(&dialled[0].1).await.ends_with("the door"));
        assert_eq!(closed_with(&dialled[1].1).await, FULL);
        // Dropped, it still hears the door's word, but the place is another
        // invitation's at once.
        paired.uninvite(&id).unwrap();
        assert!(asks(&dialled[0].1).await.ends_with("the door"));
        let (_, secret, _) = paired.invite(None, paired.0.owner, None, None).unwrap();
        let next = bound(pass_of(&secret)).await;
        let next = next.connect(at, ALPN).await.unwrap();
        assert!(asks(&next).await.ends_with("the door"));
        assert!(dialled[0].1.close_reason().is_none());
        assert_eq!(closed_with(&dialled[0].1).await, GONE);
    }

    /// Strangers who fill their pool cut off no one whose invitation went
    /// before it heard the door's last word.
    #[tokio::test]
    async fn an_invitation_that_went_keeps_its_connection_a_while_among_full_strangers() {
        let bounds = Bounds {
            uninvited_for: Duration::from_secs(3),
            ..SMALL
        };
        let (_dir, paired, at) = door(bounds).await;
        let mut held = Vec::new();
        for seed in [10, 11] {
            let (stranger, _) = device(seed, &paired, false).await;
            let connection = stranger.connect(at.clone(), ALPN).await.unwrap();
            assert!(asks(&connection).await.ends_with("the door"));
            held.push((stranger, connection));
        }
        let (id, secret, _) = paired.invite(None, paired.0.owner, None, None).unwrap();
        let pass = bound(pass_of(&secret)).await;
        let invited = pass.connect(at, ALPN).await.unwrap();
        assert!(asks(&invited).await.ends_with("the door"));
        paired.uninvite(&id).unwrap();
        tokio::time::sleep(Duration::from_millis(500)).await;
        assert!(asks(&invited).await.ends_with("the door"));
        assert_eq!(closed_with(&invited).await, GONE);
    }

    /// A stranger's connection ends once pairing would have.
    #[tokio::test]
    async fn a_strangers_connection_ends_at_its_lifes_end() {
        let bounds = Bounds {
            stranger_for: Duration::from_millis(300),
            ..SMALL
        };
        let (_dir, paired, at) = door(bounds).await;
        let (stranger, _) = device(10, &paired, false).await;
        let connection = stranger.connect(at, ALPN).await.unwrap();
        assert_eq!(closed_with(&connection).await, GONE);
    }

    /// A stranger that pairs on its connection keeps it, as a device's.
    #[tokio::test]
    async fn a_stranger_that_pairs_keeps_its_connection() {
        let bounds = Bounds {
            stranger_for: Duration::from_millis(500),
            ..SMALL
        };
        let (_dir, paired, at) = door(bounds).await;
        let (stranger, _) = device(10, &paired, false).await;
        let connection = stranger.connect(at, ALPN).await.unwrap();
        let add = Add {
            key: URL_SAFE_NO_PAD.encode(SecretKey::from_bytes(&[10; 32]).public().as_bytes()),
            name: "the Mac".to_owned(),
            kind: DeviceKind::Browser,
            origin: None,
            here: false,
            again: false,
        };
        paired.add_as(add, None, paired.0.owner).unwrap();
        tokio::time::sleep(Duration::from_secs(1)).await;
        assert!(
            connection.close_reason().is_none(),
            "its life is a device's now"
        );
        assert!(asks(&connection).await.ends_with("the door"));
    }

    /// Handshakes that never finish take no room of the devices': they
    /// are held apart, and refused past their own most.
    #[tokio::test]
    async fn handshakes_are_held_apart_from_the_pools() {
        let bounds = Bounds {
            opening_each: 2,
            ..SMALL
        };
        let held = Arc::new(Mutex::new(Held::default()));
        let key = |n: u8| SecretKey::from_bytes(&[n; 32]).public();
        let opens = |whose: Whose, key: Option<PublicKey>| {
            let at = Counted {
                opening: true,
                whose,
                key,
            };
            Holding::open(&held, at, &bounds)
        };
        let open = |whose: Whose, n: u8| opens(whose, Some(key(n)));
        let has = |opening: bool| {
            let held = held.lock().unwrap();
            held.0.keys().filter(|at| at.opening == opening).count()
        };
        let mut opening = Vec::new();
        for n in [1, 2] {
            opening.extend([open(Whose::Stranger, n), open(Whose::Stranger, n)]);
            assert!(open(Whose::Stranger, n).is_none(), "one peer has its most");
        }
        assert!(opening.iter().all(Option::is_some));
        assert!(open(Whose::Stranger, 3).is_none(), "all of them have");
        assert!(opens(Whose::Stranger, None).is_none());
        // What others open takes no room of a device's of the owner's.
        let mut mac = open(Whose::Network, 4).expect("a device still opens");
        assert!(mac.moves(Whose::Network, key(4), &bounds));
        assert!(
            open(Whose::Invited, 5).is_some(),
            "and one by an invitation"
        );
        assert_eq!((has(true), has(false)), (2, 1), "it opens no more");
        drop(opening);
        assert_eq!((has(true), has(false)), (0, 1));
        drop(mac);
        assert_eq!((has(true), has(false)), (0, 0));
    }

    /// Whose a key is says what room it has: members' devices that fill
    /// theirs keep none of the owner's out, nor strangers a device that
    /// comes by an invitation; and one paired since counts as what it is.
    #[tokio::test]
    async fn members_and_strangers_take_no_room_of_the_owners_nor_of_an_invitation() {
        let (_dir, paired, _) = door(SMALL).await;
        let held = Arc::new(Mutex::new(Held::default()));
        let key = |n: u8| SecretKey::from_bytes(&[n; 32]).public();
        let comes = |key: PublicKey| {
            let relay = "http://127.0.0.1:9".parse().unwrap();
            let from = IncomingAddr::Relay {
                url: relay,
                endpoint_id: key,
            };
            let mut one = Holding::open(&held, paired.opens(&from), &SMALL)?;
            one.moves(paired.dials_as(key.as_bytes()), key, &SMALL)
                .then_some(one)
        };
        let pair = |n: u8, person: PersonId| {
            let key = URL_SAFE_NO_PAD.encode(key(n).as_bytes());
            paired
                .add_as(crate::tests::add(&key, "Phone"), None, person)
                .unwrap();
        };
        let ann = PersonId::new();
        for n in [1, 2, 3] {
            pair(n, ann);
        }
        pair(4, paired.0.owner);
        let (_, secret, _) = paired.invite(None, paired.0.owner, None, None).unwrap();
        let pass = crate::vouched::pass_key(&key_bytes(&secret).unwrap());
        let pass = PublicKey::from_bytes(&pass).unwrap();

        let mut all = vec![comes(key(1)), comes(key(2)), comes(key(10)), comes(key(11))];
        assert!(all.iter().all(Option::is_some));
        assert!(comes(key(3)).is_none(), "the members' room is full");
        assert!(comes(key(12)).is_none(), "the strangers' too");
        // The door is told whose each is.
        let whose = |key: PublicKey| paired.person_of(key.as_bytes());
        assert_eq!(
            (whose(key(1)), whose(key(4))),
            (Some(ann), Some(paired.0.owner))
        );
        assert_eq!((whose(key(10)), whose(pass)), (None, None));
        all.push(comes(key(4)));
        assert!(all[4].is_some(), "the owner's device comes in");
        all.push(comes(pass));
        assert!(all[5].is_some(), "and one by an invitation");

        // A stranger the owner paired since gives its place back.
        pair(10, paired.0.owner);
        let since = all[2].as_mut().unwrap();
        assert!(since.moves(paired.dials_as(key(10).as_bytes()), key(10), &SMALL));
        assert!(comes(key(12)).is_some());
        // A member's device the owner's network has too is the owner's.
        let mut as_owners = paired.0.members_devices.lock().unwrap()[0].clone();
        as_owners.person = None;
        paired.0.known.lock().unwrap().push(as_owners);
        assert_eq!(paired.dials_as(key(1).as_bytes()), Whose::Network);
    }

    /// A device the machine removes loses its connection at once.
    #[tokio::test]
    async fn a_device_removed_loses_its_connection() {
        let (_dir, paired, at) = door(SMALL).await;
        let (mac, id) = device(1, &paired, true).await;
        let connection = mac.connect(at, ALPN).await.unwrap();
        assert!(asks(&connection).await.ends_with("the door"));
        paired
            .remove(crate::invited::Owner::machine(), id, None)
            .unwrap();
        assert_eq!(closed_with(&connection).await, GONE);
    }

    /// How many of `many` streams `connection` opens at once.
    async fn opens(connection: &Connection, many: u32) -> usize {
        let mut open = Vec::new();
        for _ in 0..many {
            let opening = tokio::time::timeout(Duration::from_millis(500), connection.open_bi());
            let Ok(Ok((mut send, recv))) = opening.await else {
                break;
            };
            send.write_all(b"G").await.unwrap();
            open.push((send, recv));
        }
        open.len()
    }

    /// A stranger opens few streams at once, a device many.
    #[tokio::test]
    async fn a_stranger_opens_few_streams_a_device_many() {
        let (_dir, paired, at) = door(SMALL).await;
        let (stranger, _) = device(10, &paired, false).await;
        let stranger = stranger.connect(at.clone(), ALPN).await.unwrap();
        assert_eq!(opens(&stranger, 40).await, banda_link::STREAMS as usize);
        let (mac, _) = device(1, &paired, true).await;
        let mac = mac.connect(at, ALPN).await.unwrap();
        assert_eq!(opens(&mac, 40).await, 40);
    }

    mod tells {
        use super::super::*;
        use iroh_relay::server::{Access, AccessControl, ClientRequest};

        /// How a stand-in for Banda's relay answers a telling.
        #[derive(Debug)]
        enum Answers {
            Takes,
            OrdinaryOnly,
            /// Refuses the first so many, then takes.
            Refuses(usize),
            /// Refuses the one of that number alone, as one it kept late.
            RefusesThe(usize),
            /// Takes the one that tells for a device, as a machine removed.
            TakesForADevice,
            /// Does not answer the first, then takes.
            StallsFirst,
            /// Lets it in, as a relay with no check of Banda's.
            LetsIn,
        }

        /// A relay that lets everyone in, and answers a telling as `answers`
        /// says, keeping each list told.
        #[derive(Debug)]
        struct StandIn {
            answers: Answers,
            told: Mutex<Vec<(tokio::time::Instant, String)>>,
        }

        impl AccessControl for StandIn {
            async fn on_connect(&self, request: &ClientRequest) -> Access {
                let Some(token) = request.auth_token() else {
                    return Access::Allow;
                };
                let at = {
                    let mut told = self.told.lock().unwrap();
                    told.push((tokio::time::Instant::now(), token.clone()));
                    told.len()
                };
                let deny = |why: String| Access::Deny { reason: Some(why) };
                if let Answers::StallsFirst = self.answers
                    && at == 1
                {
                    tokio::time::sleep(Duration::from_secs(5)).await;
                }
                match self.answers {
                    Answers::Refuses(first) if at <= first => {
                        deny("told again too soon".to_owned())
                    }
                    Answers::RefusesThe(one) if at == one => {
                        deny("the relay could not keep it".to_owned())
                    }
                    Answers::OrdinaryOnly if at == 2 => deny("told again too soon".to_owned()),
                    Answers::OrdinaryOnly if token.starts_with("keys2.") => {
                        deny("not a word this relay reads".to_owned())
                    }
                    Answers::LetsIn => Access::Allow,
                    Answers::TakesForADevice => {
                        deny("only a machine tells its network's keys".to_owned())
                    }
                    _ => deny(format!("keys1 taken {}", Keys::read(&token).count())),
                }
            }
        }

        const QUICK: Pace = Pace {
            within: Duration::from_millis(1500),
            again: Duration::from_millis(100),
            again_most: Duration::from_millis(400),
        };

        struct Telling {
            stand_in: Arc<StandIn>,
            server: iroh_relay::server::Server,
            endpoint: Endpoint,
            keys: Arc<Mutex<Keys>>,
            changes: watch::Sender<u64>,
            latest: watch::Receiver<Latest>,
            task: tokio::task::JoinHandle<()>,
        }

        fn keys(devices: &[u8]) -> Keys {
            Keys {
                machines: vec![[1; 32]],
                devices: devices.iter().map(|n| [*n; 32]).collect(),
                passes: vec![],
                devices_left: 0,
                passes_left: 0,
            }
        }

        /// `keys` with its passes named by key alone.
        fn as_told(keys: Keys) -> Keys {
            let passes = keys.passes.iter().map(|(key, _)| (*key, 0)).collect();
            Keys { passes, ..keys }
        }

        async fn telling(answers: Answers, first: Keys) -> Telling {
            let stand_in = Arc::new(StandIn {
                answers,
                told: Mutex::default(),
            });
            let (_, url, server) =
                iroh::test_utils::run_relay_server_with_access(false, stand_in.clone())
                    .await
                    .unwrap();
            let seed = [1; 32];
            let endpoint = crate::relayed::endpoint(&seed, url.clone(), Vec::new())
                .await
                .unwrap();
            let keys = Arc::new(Mutex::new(first));
            let (changes, told) = watch::channel(0);
            let (at, now) = (endpoint.clone(), keys.clone());
            let now = move || now.lock().unwrap().clone();
            let (taken, latest) = watch::channel(Latest::Pending);
            let task = tokio::spawn(async move { tells(&at, told, now, &taken, QUICK).await });
            Telling {
                stand_in,
                server,
                endpoint,
                keys,
                changes,
                latest,
                task,
            }
        }

        impl Telling {
            /// Says the network's keys are `now`.
            fn set(&self, now: Keys) {
                *self.keys.lock().unwrap() = now;
                self.changes.send_modify(|changed| *changed += 1);
            }

            /// What the relay was told, a pass by its key: the time it has
            /// left moves on.
            fn told(&self) -> Vec<Keys> {
                let told = self.stand_in.told.lock().unwrap();
                told.iter()
                    .map(|(_, token)| as_told(Keys::read(token)))
                    .collect()
            }

            /// Waits until what the relay was told is as `it` says.
            async fn until_it(&self, it: impl Fn(&[Keys]) -> bool) -> Vec<Keys> {
                let so = async {
                    while !it(&self.told()) {
                        tokio::time::sleep(Duration::from_millis(20)).await;
                    }
                };
                tokio::time::timeout(Duration::from_secs(20), so)
                    .await
                    .unwrap_or_else(|_| panic!("told {:?}", self.told()));
                self.told()
            }

            /// Waits until the relay was told `n` lists.
            async fn until(&self, n: usize) -> Vec<Keys> {
                self.until_it(|told| told.len() >= n).await
            }

            /// Says that, a while on, still `n` lists were told.
            async fn stays(&self, n: usize) {
                tokio::time::sleep(QUIET).await;
                assert_eq!(self.told().len(), n);
            }

            /// Cuts the endpoint from its relay, which it comes to again.
            fn cut(&self) {
                let service = self.server.relay_service().unwrap();
                service.clients().disconnect(self.endpoint.id(), None);
            }

            async fn end(self) {
                self.task.abort();
                self.endpoint.close().await;
                self.server.shutdown().await.unwrap();
            }
        }

        /// A while in which nothing more should be told.
        const QUIET: Duration = Duration::from_millis(800);

        #[tokio::test(flavor = "multi_thread")]
        async fn it_tells_as_it_comes_to_its_relay_and_as_its_list_changes_and_no_more() {
            let telling = telling(Answers::Takes, keys(&[10, 11])).await;
            assert_eq!(telling.until(1).await, [keys(&[10, 11])]);
            // The same list said again is not told again.
            telling.set(keys(&[10, 11]));
            telling.stays(1).await;
            // A device removed leaves the list told.
            telling.set(keys(&[10]));
            assert_eq!(telling.until(2).await[1], keys(&[10]));
            // Cut by the relay, it comes again and tells again.
            telling.cut();
            assert_eq!(telling.until(3).await[2], keys(&[10]));
            telling.stays(3).await;
            telling.end().await;
        }

        /// While an invitation is open a relay from before still
        /// learns a device's removal, and gets no pass as a device.
        #[tokio::test(flavor = "multi_thread")]
        async fn an_older_relay_keeps_learning_the_ordinary_list() {
            let open = |devices: &[u8]| Keys {
                passes: vec![([30; 32], crate::now_ms() + 60_000)],
                ..keys(devices)
            };
            let told = |devices: &[u8]| as_told(open(devices));
            let telling = telling(Answers::OrdinaryOnly, open(&[10])).await;
            assert_eq!(
                telling.until(3).await,
                [told(&[10]), keys(&[10]), keys(&[10])]
            );
            telling.set(open(&[10]));
            telling.stays(3).await;
            telling.set(open(&[]));
            assert_eq!(telling.until(4).await[3], keys(&[]));
            telling.cut();
            let after = telling.until(6).await;
            assert_eq!(&after[4..], &[told(&[]), keys(&[])]);
            telling.end().await;
        }

        #[tokio::test(flavor = "multi_thread")]
        async fn changing_the_list_cannot_hurry_a_relay_that_said_too_soon() {
            let telling = telling(Answers::Refuses(1), keys(&[10])).await;
            telling.until(1).await;
            // A replacement and a removal before the next list is due.
            telling.set(keys(&[10, 11]));
            tokio::task::yield_now().await;
            telling.set(keys(&[11]));
            telling.until(2).await;
            let between = {
                let sent = telling.stand_in.told.lock().unwrap();
                sent[1].0 - sent[0].0
            };
            assert!(between >= QUICK.again, "told again after {between:?}");
            telling
                .until_it(|told| told.last() == Some(&keys(&[11])))
                .await;
            telling.end().await;
        }

        #[tokio::test(flavor = "multi_thread")]
        async fn a_list_not_taken_is_told_again_and_one_given_up_on_as_it_is_by_then() {
            let refused = telling(Answers::Refuses(2), keys(&[10])).await;
            assert_eq!(
                refused.until(3).await,
                [keys(&[10]), keys(&[10]), keys(&[10])]
            );
            refused.stays(3).await;
            refused.end().await;
            // One at a time: the list changed while one was not answered is
            // the one told after it.
            let stalls = telling(Answers::StallsFirst, keys(&[10, 11])).await;
            stalls.until(1).await;
            stalls.set(keys(&[10]));
            let told = stalls.until(2).await;
            assert_eq!(told, [keys(&[10, 11]), keys(&[10])]);
            stalls.stays(2).await;
            stalls.end().await;
        }

        #[tokio::test(flavor = "multi_thread")]
        async fn a_list_refused_leaves_what_the_relay_holds_unknown() {
            // The relay may have kept a list it refused: going back to the
            // list taken before it, the machine tells it all the same.
            let telling = telling(Answers::RefusesThe(2), keys(&[10])).await;
            telling.until(1).await;
            telling.set(keys(&[10, 11]));
            telling.until(2).await;
            telling.set(keys(&[10]));
            telling
                .until_it(|told| told[2..].contains(&keys(&[10])))
                .await;
            telling.end().await;
        }

        #[tokio::test(flavor = "multi_thread")]
        async fn a_relay_with_no_check_of_bandas_is_told_once_each_time_it_is_come_to() {
            let telling = telling(Answers::LetsIn, keys(&[10])).await;
            telling.until(1).await;
            telling.set(keys(&[11]));
            telling.stays(1).await;
            // Come to again, as to a relay that may be Banda's now.
            telling.cut();
            assert_eq!(telling.until(2).await[1], keys(&[11]));
            telling.stays(2).await;
            telling.end().await;
        }

        #[tokio::test(flavor = "multi_thread")]
        async fn a_machine_its_relay_takes_for_a_device_tells_again_at_the_longest_wait() {
            // Another machine's word may make it one: the same list is told
            // again, and a new one at once.
            let telling = telling(Answers::TakesForADevice, keys(&[10])).await;
            assert_eq!(telling.until(2).await, [keys(&[10]), keys(&[10])]);
            telling.set(keys(&[11]));
            telling.until_it(|told| told.contains(&keys(&[11]))).await;
            telling.end().await;
        }

        #[tokio::test(flavor = "multi_thread")]
        async fn a_network_too_large_for_its_relay_tells_it_nothing() {
            let made_up = |n: usize| {
                let mut key = [7; 32];
                key[..8].copy_from_slice(&n.to_be_bytes());
                key
            };
            let mut large = keys(&[]);
            large.devices = (0..=crate::vouched::DEVICES_MOST).map(made_up).collect();
            let telling = telling(Answers::Takes, large.clone()).await;
            telling.stays(0).await;
            // A smaller list might name a fresh pass. It still needs
            // an answer, unlike a list sent to a stock relay.
            assert!(matches!(*telling.latest.borrow(), Latest::Pending));
            // Smaller again, it is told.
            telling.set(keys(&[10]));
            assert_eq!(telling.until(1).await, [keys(&[10])]);
            // Going over and back to the same list also needs an answer.
            telling.set(large);
            telling.stays(1).await;
            assert!(matches!(*telling.latest.borrow(), Latest::Pending));
            telling.set(keys(&[10]));
            assert_eq!(telling.until(2).await, [keys(&[10]), keys(&[10])]);
            telling.end().await;
        }
    }
}
