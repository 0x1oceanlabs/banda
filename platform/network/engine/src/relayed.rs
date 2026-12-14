//! The door by this machine's host key (ADR 0177, decisions 1 to 3): an
//! iroh endpoint whose secret is the host key, at the relay `relay` in
//! machine.toml names, so a device dials the machine by the key an
//! invitation carries, directly where it can and through the relay where
//! it cannot, with no tailnet and no open port. It speaks one ALPN,
//! `banda/door/1`, and each stream a device opens on it is one pipe to
//! the door ([`banda_kernel::devices::Pipes`]): the door does not know it
//! came this way. This is the one crate that names iroh.
//!
//! No lookup service: the endpoint publishes nowhere, and a device learns
//! the relay from its invitation, never from n0's DNS.
//!
//! The same endpoint dials the network's other machines by their keys
//! ([`Paired::by_key`]), as a second endpoint with the key would push it out of
//! the relay: a machine with no door is met so (#2828).
//!
//! The relay's list does not bound who dials: a direct path reaches the
//! endpoint as well. So the door holds a bounded number of connections,
//! by whose key dials (#2710): a device this machine has paired, or
//! another machine of the network while it is one, from a pool of its own, so strangers who make keys at no cost cannot lock it
//! out; any other key, as one that comes to ask or with an invitation,
//! from a small pool, one connection a key, for no longer than pairing
//! takes, unless it pairs on it. Handshakes not finished are held apart,
//! and a key the machine removes loses its connections at once.

use crate::{Paired, key_bytes};
use banda_kernel::devices::Pipe;
use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use iroh::endpoint::{
    Connection, IdleTimeout, Incoming, PortmapperConfig, QuicTransportConfig, RecvStream,
    SendStream, VarInt, presets,
};
use iroh::{Endpoint, PublicKey, RelayMap, RelayMode, RelayUrl, SecretKey};
use std::collections::HashMap;
use std::net::SocketAddr;
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll};
use std::time::Duration;
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};
use tokio::sync::{mpsc, watch};

/// The one protocol the door speaks to a device that dials its key.
pub(crate) const ALPN: &[u8] = b"banda/door/1";

/// Where each stream goes to the door, with the key of the stranger that
/// brought it, where one did (`devices::pipes`).
pub(crate) type ToDoor = mpsc::Sender<(Box<dyn Pipe>, Option<[u8; 32]>)>;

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
    /// Connections of the devices paired, in all and of each key: a
    /// team's machine, a few dozen people of two or three devices each.
    pub(crate) paired_most: usize,
    pub(crate) paired_each: usize,
    /// Connections of the keys not paired, in all and of each key.
    pub(crate) strangers_most: usize,
    pub(crate) stranger_each: usize,
    /// How long a key not paired holds its connection: as long as an
    /// asking waits for its answer, or an invitation lasts, and a little
    /// more, so the door says its own end first.
    pub(crate) stranger_for: Duration,
    /// Connections in their handshake, whose key is not known yet: held
    /// apart from both pools, so those that never finish take no room of
    /// the devices'.
    pub(crate) opening_most: usize,
    /// How long a connection may take to open.
    pub(crate) handshake_within: Duration,
}

impl Bounds {
    pub(crate) const DOOR: Bounds = Bounds {
        paired_most: 256,
        paired_each: 4,
        strangers_most: 16,
        stranger_each: 1,
        stranger_for: crate::PAIRING_TAKES.saturating_add(Duration::from_secs(30)),
        opening_most: 64,
        handshake_within: Duration::from_secs(5),
    };
}

/// Streams a device may open on one connection at once: main's dialler
/// carries each TCP connection of a window as one, its terminals' and
/// Panes' sockets with them.
const STREAMS_MOST: u32 = 128;

/// Streams a key not paired may open at once: enough to pair, and for
/// the page an invitation opens. Every connection starts so, and a
/// device's is raised to [`STREAMS_MOST`] once its key is known.
const STRANGER_STREAMS: u32 = 16;

/// How long a connection whose other side says nothing lives: iroh's
/// keep-alives hold one that is there, idle or not.
const IDLE_FOR: Duration = Duration::from_secs(30);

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
        bound.send_replace(
            endpoint
                .as_ref()
                .map(Endpoint::bound_sockets)
                .unwrap_or_default(),
        );
        door.paired.0.endpoint.send_replace(endpoint.clone());
        let go_on = match &endpoint {
            Some(endpoint) => {
                wait = AGAIN;
                tokio::select! {
                    changed = relay.changed() => changed.is_ok(),
                    () = answer(endpoint, &door) => true,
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
            door.paired.0.endpoint.send_replace(None);
            endpoint.close().await;
            bound.send_replace(Vec::new());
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
    let transport = QuicTransportConfig::builder()
        .max_concurrent_bidi_streams(VarInt::from_u32(STRANGER_STREAMS))
        .max_concurrent_uni_streams(VarInt::from_u32(0))
        .datagram_receive_buffer_size(None)
        .max_idle_timeout(Some(IdleTimeout::try_from(IDLE_FOR).expect("30 s fits")))
        .build();
    let bound = Endpoint::builder(presets::Minimal)
        .secret_key(SecretKey::from_bytes(seed))
        .alpns(alpns)
        .transport_config(transport)
        .relay_mode(RelayMode::Custom(RelayMap::from_iter([relay])))
        // It asks no router to open a port: the machine opens none, and
        // the relay and hole punching reach it (ADR 0177, decision 3).
        .portmapper_config(PortmapperConfig::Disabled);
    // A test's relay has a certificate of its own making.
    #[cfg(test)]
    let bound = bound.ca_tls_config(iroh::tls::CaTlsConfig::insecure_skip_verify());
    bound.bind().await
}

/// How long a dial of another machine of the network waits for it.
const DIALS_WITHIN: Duration = Duration::from_secs(15);

/// One pipe to the door of the machine of `host`, dialled from
/// `endpoint` at `relay`: one stream on the connection `held` keeps to
/// that machine, dialled anew once it ended, so a meeting and the calls
/// of Tasks beside it hold one connection of the door's pool, not one
/// each. With none held, a ping's: on a connection of its own, closed as
/// the pipe drops.
async fn dial(
    endpoint: &Endpoint,
    relay: &str,
    host: &[u8; 32],
    held: Option<&Mutex<HashMap<PublicKey, Connection>>>,
) -> Option<Box<dyn Pipe>> {
    let key = PublicKey::from_bytes(host).ok()?;
    let live = |one: &&Connection| one.close_reason().is_none();
    let kept = held.and_then(|held| held.lock().unwrap().get(&key).filter(live).cloned());
    let dialled = async {
        let connection = match kept {
            Some(connection) => connection,
            None => {
                let at = iroh::EndpointAddr::new(key).with_relay_url(relay.parse().ok()?);
                let dialled = endpoint.connect(at, ALPN).await.ok()?;
                let Some(held) = held else {
                    let (send, recv) = dialled.open_bi().await.ok()?;
                    return Some(Box::new(Owned::new(dialled, send, recv, None)) as Box<dyn Pipe>);
                };
                // Dialled beside another call: the one kept first stays.
                let mut held = held.lock().unwrap();
                match held.get(&key).filter(live) {
                    Some(first) => {
                        dialled.close(VarInt::from_u32(0), b"dialled twice");
                        first.clone()
                    }
                    None => {
                        held.insert(key, dialled.clone());
                        dialled
                    }
                }
            }
        };
        let (send, recv) = connection.open_bi().await.ok()?;
        Some(Box::new(piped(send, recv)) as Box<dyn Pipe>)
    };
    let dialled = tokio::time::timeout(DIALS_WITHIN, dialled)
        .await
        .ok()
        .flatten();
    if dialled.is_none() {
        tracing::debug!(machine = %key.fmt_short(), "a machine of the network did not answer by its key");
    }
    dialled
}

/// Who the door by the key holds as a device's, and the dial to another
/// machine by its key.
impl Paired {
    /// Why `other` was not met where none of its doors answered, nor its
    /// key at this machine's relay, in words that say what to do (#2831).
    /// The network's log does not say another machine's relay, so a
    /// different one is said as a guess beside sleep.
    pub(crate) fn unreached(&self, other: &crate::Member) -> String {
        let name = other.name.as_deref().unwrap_or("That machine");
        let doors = match other.doors.is_empty() {
            true => format!("{name} serves no door that answers"),
            false => format!("{name}'s doors do not answer"),
        };
        let Some(relay) = self.0.relay.get().and_then(|relay| relay.borrow().clone()) else {
            return format!(
                "{doors}, and this machine names no relay to reach it by its key. Name the same relay in both machines' machine.toml."
            );
        };
        let Some(endpoint) = self.0.endpoint.borrow().clone() else {
            return format!(
                "{doors}, and this machine is not at its relay {relay}: it is no relay's address, or the relay does not answer."
            );
        };
        let at = (relay.parse::<RelayUrl>().ok())
            .and_then(|url| url.host_str().map(str::to_owned))
            .unwrap_or(relay);
        let status = iroh::Watcher::get(&mut endpoint.home_relay_status());
        if let Some(reason) = status.iter().find_map(|one| one.auth_denied_reason()) {
            return format!(
                "{doors}, and {at} does not let this machine's host key in ({reason}). Add it to the relay's list: {}",
                endpoint.id()
            );
        }
        format!(
            "{doors}, nor does it answer by its key at {at}: it is asleep, or at another relay. Name the same relay in both machines' machine.toml."
        )
    }

    /// Whether the door takes the key `key` dials it by as a device's:
    /// one paired, or another machine of the network, which comes by its
    /// host key to share the log and carry what a Task asks there.
    pub(crate) fn comes(&self, key: &[u8; 32]) -> bool {
        self.pairs(key) || self.is_other(&URL_SAFE_NO_PAD.encode(key))
    }

    /// Whether `host_key` is another machine's of the network.
    pub(crate) fn is_other(&self, host_key: &str) -> bool {
        (self.0.members.borrow().iter()).any(|one| !one.here && one.host_key == host_key)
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

    async fn keyed_pipe(&self, host_key: &str, kept: bool) -> Option<Box<dyn Pipe>> {
        if !self.is_other(host_key) {
            return None;
        }
        let endpoint = self.0.endpoint.borrow().clone()?;
        let relay = self.0.relay.get()?.borrow().clone()?;
        let held = kept.then_some(&self.0.dialled);
        dial(&endpoint, &relay, &key_bytes(host_key)?, held).await
    }
}

/// One stream, both ways, as one pipe, that owns the connection it is
/// on and the endpoint that made it where that is its own: both close as
/// it drops, so nothing is kept of it (a ping's, `network.ping`).
pub(crate) struct Owned {
    stream: tokio::io::Join<RecvStream, SendStream>,
    connection: Connection,
    endpoint: Option<Endpoint>,
}

impl Owned {
    pub(crate) fn new(
        connection: Connection,
        send: SendStream,
        recv: RecvStream,
        endpoint: Option<Endpoint>,
    ) -> Self {
        let stream = tokio::io::join(recv, send);
        Self {
            stream,
            connection,
            endpoint,
        }
    }
}

impl Drop for Owned {
    fn drop(&mut self) {
        self.connection.close(VarInt::from_u32(0), b"a ping ended");
        if let Some(endpoint) = self.endpoint.take() {
            tokio::spawn(async move { endpoint.close().await });
        }
    }
}

impl AsyncRead for Owned {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<std::io::Result<()>> {
        Pin::new(&mut self.stream).poll_read(cx, buf)
    }
}

impl AsyncWrite for Owned {
    fn poll_write(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<std::io::Result<usize>> {
        Pin::new(&mut self.stream).poll_write(cx, buf)
    }

    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<std::io::Result<()>> {
        Pin::new(&mut self.stream).poll_flush(cx)
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<std::io::Result<()>> {
        Pin::new(&mut self.stream).poll_shutdown(cx)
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
        // Before the handshake no key is known: those opening are held
        // apart from the pools.
        let Some(opening) = Holding::open(&held, bounds.opening_most) else {
            tracing::debug!("a connection by the host key was refused: too many are opening");
            incoming.refuse();
            continue;
        };
        let (pipes, paired) = (door.pipes.clone(), door.paired.clone());
        tokio::spawn(async move {
            let Some(connection) = opened(incoming, bounds.handshake_within).await else {
                return;
            };
            let key = connection.remote_id();
            let device = paired.comes(key.as_bytes());
            let Some(mut holding) = opening.of(key, device, &bounds) else {
                tracing::info!(from = %key.fmt_short(), device, "a connection by the host key was closed: its pool is full");
                connection.close(FULL, b"the door holds its most of these");
                return;
            };
            tracing::info!(from = %key.fmt_short(), device, "a connection by the host key is open");
            let _ended = Ended(connection.clone(), std::time::Instant::now());
            let as_device =
                || connection.set_max_concurrent_bi_streams(VarInt::from_u32(STREAMS_MOST));
            if device {
                as_device();
            }
            let streams = streams(&connection, &pipes, &paired);
            tokio::pin!(streams);
            let mut changes = paired.changes();
            if !device {
                tokio::select! {
                    () = &mut streams => return,
                    () = tokio::time::sleep(bounds.stranger_for) => {
                        connection.close(GONE, b"a device not paired: dial again once paired");
                        return;
                    }
                    // It paired on this connection: a device's now.
                    () = turns(&paired, &mut changes, key, false) => {
                        if !holding.paired(&bounds) {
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
        // Brought by a key not paired here: the door holds few of its
        // sessions before one proves a key (#3376).
        let stranger = (!paired.comes(key.as_bytes())).then(|| *key.as_bytes());
        if pipes
            .send((Box::new(piped(send, recv)), stranger))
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

/// The connections the door holds now: opening, of each device, and of
/// each key not paired.
#[derive(Default)]
struct Held {
    opening: usize,
    devices: HashMap<PublicKey, usize>,
    strangers: HashMap<PublicKey, usize>,
}

impl Held {
    fn pool(&mut self, device: bool) -> &mut HashMap<PublicKey, usize> {
        match device {
            true => &mut self.devices,
            false => &mut self.strangers,
        }
    }

    /// Counts one more of `key`'s in its pool, unless the pool or the key
    /// holds its most.
    fn take(&mut self, key: PublicKey, device: bool, bounds: &Bounds) -> bool {
        let (most, each) = match device {
            true => (bounds.paired_most, bounds.paired_each),
            false => (bounds.strangers_most, bounds.stranger_each),
        };
        let pool = self.pool(device);
        if pool.get(&key).copied().unwrap_or(0) >= each || pool.values().sum::<usize>() >= most {
            return false;
        }
        *pool.entry(key).or_default() += 1;
        true
    }

    fn give_back(&mut self, key: PublicKey, device: bool) {
        let pool = self.pool(device);
        if let Some(has) = pool.get_mut(&key) {
            *has -= 1;
            if *has == 0 {
                pool.remove(&key);
            }
        }
    }
}

/// One connection the door counts while it holds it: opening, then in
/// its key's pool; it counts no more once dropped.
struct Holding {
    held: Arc<Mutex<Held>>,
    of: Option<(PublicKey, bool)>,
}

impl Holding {
    /// Counts one more connection opening, unless `most` are.
    fn open(held: &Arc<Mutex<Held>>, most: usize) -> Option<Holding> {
        let mut now = held.lock().unwrap();
        if now.opening >= most {
            return None;
        }
        now.opening += 1;
        Some(Holding {
            held: held.clone(),
            of: None,
        })
    }

    /// Counts it, opened, as `key`'s, a device's or not, unless its pool
    /// or its key holds its most.
    fn of(mut self, key: PublicKey, device: bool, bounds: &Bounds) -> Option<Holding> {
        let mut now = self.held.lock().unwrap();
        // One refused counts as opening until it drops.
        if !now.take(key, device, bounds) {
            return None;
        }
        now.opening -= 1;
        drop(now);
        self.of = Some((key, device));
        Some(self)
    }

    /// Moves a stranger's connection, whose key is paired now, to the
    /// devices' pool, where it has room; false where it has none.
    fn paired(&mut self, bounds: &Bounds) -> bool {
        let Some((key, false)) = self.of else {
            return true;
        };
        let mut now = self.held.lock().unwrap();
        if !now.take(key, true, bounds) {
            return false;
        }
        now.give_back(key, false);
        self.of = Some((key, true));
        true
    }
}

impl Drop for Holding {
    fn drop(&mut self) {
        let mut now = self.held.lock().unwrap_or_else(|held| held.into_inner());
        match self.of {
            Some((key, device)) => now.give_back(key, device),
            None => now.opening -= 1,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::DeviceKind;
    use crate::host;
    use crate::{Add, HOST_KEY};
    use banda_kernel::PersonId;
    use banda_kernel::devices;
    use banda_kernel::devices::Devices;
    use base64::Engine;
    use base64::engine::general_purpose::URL_SAFE_NO_PAD;
    use iroh::EndpointAddr;
    use iroh::endpoint::ConnectionError;
    use ring::signature::KeyPair;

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
    async fn at_relay(dir: &tempfile::TempDir, name: &str, relay: &str) -> Paired {
        let state = dir.path().join(name);
        std::fs::create_dir(&state).unwrap();
        let paired = Paired::open(&state, PersonId::new()).unwrap();
        let (to_door, pipes) = devices::pipes();
        let page =
            axum::Router::new().route("/", axum::routing::get(move || async move { "the door" }));
        tokio::spawn(async move { axum::serve(pipes, page).await });
        let (keep_relay, relay) = watch::channel(Some(relay.to_owned()));
        std::mem::forget(keep_relay);
        let mut listens = paired.answer_at_key(relay, to_door);
        let binds = listens.wait_for(|at| !at.is_empty());
        tokio::time::timeout(Duration::from_secs(10), binds)
            .await
            .unwrap()
            .unwrap();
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

    /// A machine of the network reaches another's door by its key,
    /// through the relay both are dialled at, with no door on the
    /// tailnet (#2828), and comes as one of the network: not held as a
    /// stranger is.
    #[tokio::test(flavor = "multi_thread")]
    async fn a_machine_of_the_network_reaches_anothers_door_by_its_key_through_the_relay() {
        let (_, url, _relay) = iroh::test_utils::run_relay_server().await.unwrap();
        let dir = tempfile::tempdir().unwrap();
        let arc = at_relay(&dir, "arc", url.as_str()).await;
        let mac = at_relay(&dir, "mac", url.as_str()).await;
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
            why.starts_with("m1pro serves no door that answers, nor does it answer by its key at "),
            "{why}"
        );

        let (wait, arc_key) = (Duration::from_secs(20), arc.host_key_text());
        let pipe = tokio::time::timeout(wait, mac.by_key(&arc_key))
            .await
            .unwrap()
            .expect("arc answers by its key");
        assert!(answer(pipe).await.is_some(), "arc's door answers");
        // Two at once, as a meeting beside a Task's call: two streams on
        // the one connection kept to arc.
        let (one, two) = tokio::join!(mac.by_key(&arc_key), mac.by_key(&arc_key));
        let (one, two) = (one.expect("one"), two.expect("two"));
        let (one, two) = tokio::join!(answer(one), answer(two));
        assert!(one.is_some() && two.is_some(), "{one:?} {two:?}");

        // Removed from the network, the Mac is a stranger again at once:
        // the connection it held ends, and the door is not its any more.
        // The door answers first, so it holds the connection as a
        // device's before the removal.
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let mut held = mac.by_key(&arc_key).await.expect("held");
        let keeps = "GET / HTTP/1.1\r\nHost: door\r\n\r\n";
        held.write_all(keeps.as_bytes()).await.unwrap();
        assert!(
            held.read(&mut [0; 64]).await.unwrap() > 0,
            "the door answers"
        );
        arc.remove_machine(crate::invited::Owner::machine(), &mac.host_key_text(), None)
            .unwrap();
        assert!(!arc.comes(&mac.host_key()));
        let ended = tokio::time::timeout(wait, held.read_to_end(&mut Vec::new())).await;
        assert!(ended.is_ok(), "the held connection ends");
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

    /// Bounds small enough to fill in a test.
    const SMALL: Bounds = Bounds {
        paired_most: 2,
        paired_each: 1,
        strangers_most: 2,
        stranger_each: 1,
        stranger_for: Duration::from_secs(30),
        opening_most: 4,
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
                };
                paired.add_as(add, None, paired.0.owner).unwrap().id
            }
            false => banda_kernel::DeviceId::new(),
        };
        let endpoint = Endpoint::builder(presets::Minimal)
            .secret_key(secret)
            .relay_mode(RelayMode::Disabled)
            .bind()
            .await
            .unwrap();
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
            paired_most: 3,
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
        let other = Endpoint::builder(presets::Minimal)
            .secret_key(SecretKey::from_bytes(&[10; 32]))
            .relay_mode(RelayMode::Disabled)
            .bind()
            .await
            .unwrap();
        let second = other.connect(at, ALPN).await.unwrap();
        assert_eq!(closed_with(&second).await, FULL);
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
        let held = Arc::new(Mutex::new(Held::default()));
        let opening: Vec<_> = (0..SMALL.opening_most)
            .map(|_| Holding::open(&held, SMALL.opening_most).unwrap())
            .collect();
        assert!(Holding::open(&held, SMALL.opening_most).is_none());
        let mac = SecretKey::from_bytes(&[1; 32]).public();
        let mut opening = opening.into_iter();
        let one = opening.next().unwrap().of(mac, true, &SMALL);
        assert!(one.is_some(), "an opened device is counted in its pool");
        assert!(
            Holding::open(&held, SMALL.opening_most).is_some(),
            "and opening no more"
        );
        drop(opening);
        assert_eq!(held.lock().unwrap().opening, 0);
        drop(one);
        assert!(held.lock().unwrap().devices.is_empty());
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

    /// A stranger opens few streams at once, a device many.
    #[tokio::test]
    async fn a_stranger_opens_few_streams_a_device_many() {
        let (_dir, paired, at) = door(SMALL).await;
        let opens = |connection: Connection, many: u32| async move {
            let mut open = Vec::new();
            for _ in 0..many {
                let opening =
                    tokio::time::timeout(Duration::from_millis(500), connection.open_bi());
                let Ok(Ok((mut send, recv))) = opening.await else {
                    return open.len();
                };
                send.write_all(b"G").await.unwrap();
                open.push((send, recv));
            }
            open.len()
        };
        let (stranger, _) = device(10, &paired, false).await;
        let stranger = stranger.connect(at.clone(), ALPN).await.unwrap();
        assert_eq!(opens(stranger, 40).await, STRANGER_STREAMS as usize);
        let (mac, _) = device(1, &paired, true).await;
        let mac = mac.connect(at, ALPN).await.unwrap();
        assert_eq!(opens(mac, 40).await, 40);
    }
}
