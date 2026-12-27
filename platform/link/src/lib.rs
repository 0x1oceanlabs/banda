//! A device's link to a machine (ADR 0202, decisions 4 and 5): what the
//! phone's frame has in place of a browser's socket and its WebCrypto.
//!
//! It keeps the device's secret, dials a machine's door by its host key at
//! a relay (ADR 0177: directly where it can, through the relay where it
//! cannot), keeps one connection to a machine for every session of the
//! Device, opens a socket of text frames on it, names the origin every
//! session says, signs with the device's key, and checks a signature and
//! an invitation's proof.
//!
//! It reads no frame it carries. What is signed and when, a call sent
//! again, a lost answer and a subscription's place are the client's
//! (`sdk/contract`), which runs above it: `tests/words.rs` holds that this
//! crate names no method and no message of the contract.
//!
//! Beside the link, it makes the device's keys for pushes and opens a
//! push sealed to them ([`push_opened`]): the one thing it reads, and
//! none of it a frame.
//!
//! The dial's settings are written here once, and the engine's crate of
//! the network module reads them ([`ALPN`], [`endpoint`]): a door and
//! what dials it cannot differ.

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use futures::{SinkExt, StreamExt};
use iroh::endpoint::{
    Builder, Connection, IdleTimeout, PortmapperConfig, QuicTransportConfig, VarInt, presets,
};
use iroh::{Endpoint, EndpointAddr, PublicKey, RelayMap, RelayMode, RelayUrl, SecretKey, Watcher};
use ring::hkdf;
use std::collections::HashMap;
use std::sync::Arc;
#[cfg(test)]
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::sync::{Notify, mpsc};
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::http::HeaderValue;

pub mod process;
mod push;

pub use push::{push_keys, push_opened, push_record, push_release, push_says, vapid};

/// The one protocol the door speaks to a device that dials its key.
pub const ALPN: &[u8] = b"banda/door/1";

/// Streams a connection may open at once as it starts: enough to pair,
/// and for the page an invitation opens. The door raises a paired
/// device's once its key is known.
pub const STREAMS: u32 = 16;

/// How long a connection whose other side says nothing lives: iroh's
/// keep-alives hold one that is there, idle or not.
pub const IDLE_FOR: Duration = Duration::from_secs(30);

/// How long a dial waits for the machine to answer through the relay,
/// and a stream for the door to take it.
pub const ANSWERS_WITHIN: Duration = Duration::from_secs(15);

/// Where the door's socket is, on each stream: the kernel's `api::PATH`,
/// which a test here holds equal.
const DOOR_PATH: &str = "/ws";

/// Frames a socket holds in each direction before the other side took
/// them.
const FRAMES: usize = 1024;

/// The most random bytes one call gives.
const RANDOM_MOST: usize = 1024;

/// What the pass of an invitation is made from: its secret, by
/// HKDF-SHA256 with no salt and this info. A device reads the secret from
/// the invitation's link (`#<host key>.<secret>`) and makes the same.
const PASS_INFO: &[u8] = b"banda-relay-pass/1";

/// The seed of the pass key an invitation's `secret` makes: Ed25519's 32
/// bytes, as a device's seed is.
pub fn pass_seed(secret: &[u8; 32]) -> [u8; 32] {
    let made = hkdf::Salt::new(hkdf::HKDF_SHA256, &[]).extract(secret);
    let mut seed = [0; 32];
    // Neither fails: 32 bytes is one block of SHA-256.
    (made.expand(&[PASS_INFO], hkdf::HKDF_SHA256))
        .and_then(|okm| okm.fill(&mut seed))
        .expect("32 bytes of HKDF-SHA256");
    seed
}

/// The builder of an endpoint of the key `seed` at `relay` alone, on no
/// lookup service, that answers `alpns`: the door's, or none for one that
/// only dials. The one place an endpoint of Banda's is set.
pub fn endpoint(seed: &[u8; 32], relay: RelayUrl, alpns: Vec<Vec<u8>>) -> Builder {
    let transport = QuicTransportConfig::builder()
        .max_concurrent_bidi_streams(VarInt::from_u32(STREAMS))
        .max_concurrent_uni_streams(VarInt::from_u32(0))
        .datagram_receive_buffer_size(None)
        .max_idle_timeout(Some(IdleTimeout::try_from(IDLE_FOR).expect("30 s fits")))
        .build();
    Endpoint::builder(presets::Minimal)
        .secret_key(SecretKey::from_bytes(seed))
        .alpns(alpns)
        .transport_config(transport)
        .relay_mode(RelayMode::Custom(RelayMap::from_iter([relay])))
        // It asks no router to open a port: the machine opens none, and
        // the relay and hole punching reach it (ADR 0177, decision 3).
        .portmapper_config(PortmapperConfig::Disabled)
}

/// Why the link could not do what was asked, in words for a log.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum LinkError {
    /// The frame called before it started the link.
    #[error("the link is not started")]
    NotStarted,
    #[error("{reason}")]
    Failed { reason: String },
}

fn failed(said: impl std::fmt::Display) -> LinkError {
    LinkError::Failed {
        reason: said.to_string(),
    }
}

fn bytes_of(text: &str) -> Result<Vec<u8>, LinkError> {
    URL_SAFE_NO_PAD
        .decode(text.trim_end_matches('='))
        .map_err(|_| failed("not base64url"))
}

/// The Ed25519 public key `text` says in base64url, as a host key and a
/// device key are written.
pub fn key_of(text: &str) -> Result<PublicKey, LinkError> {
    let bytes: [u8; 32] = bytes_of(text)?
        .try_into()
        .map_err(|_| failed("not a key of 32 bytes"))?;
    PublicKey::from_bytes(&bytes).map_err(|_| failed("not an Ed25519 key"))
}

/// Where a machine is, read from the text [`machine`] and [`LOCAL`]
/// give. The text is opaque to whoever holds it: the frame and the page
/// keep it and hand it back.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Address {
    /// A machine dialled by its host key at its relay.
    Machine { host: PublicKey, relay: RelayUrl },
    /// An engine on the device itself. No Person has one yet (ADR 0202,
    /// decision 4): the kind is here so that an address never was a key
    /// alone, and a test opens a socket over a pipe of the process.
    Local,
}

/// The address of an engine on the device itself.
pub const LOCAL: &str = "local:";

/// The address of the machine of `host_key` (base64url) at `relay`, as
/// an invitation names them.
pub fn machine(host_key: &str, relay: &str) -> Result<String, LinkError> {
    let host = key_of(host_key)?;
    let relay: RelayUrl = relay.parse().map_err(|_| failed("not a relay's address"))?;
    Ok(format!(
        "machine:{}@{relay}",
        URL_SAFE_NO_PAD.encode(host.as_bytes())
    ))
}

impl Address {
    fn read(text: &str) -> Result<Self, LinkError> {
        if text == LOCAL {
            return Ok(Self::Local);
        }
        let (host, relay) = (text.strip_prefix("machine:"))
            .and_then(|rest| rest.split_once('@'))
            .ok_or_else(|| failed("not a machine's address"))?;
        Ok(Self::Machine {
            host: key_of(host)?,
            relay: relay.parse().map_err(|_| failed("not a relay's address"))?,
        })
    }
}

/// What a socket says to whoever opened it.
#[derive(Debug, PartialEq, Eq)]
pub enum Heard {
    /// It is open: the door's first frame follows. `road` says how the
    /// connection goes now, for a log.
    Open {
        road: String,
    },
    Text(String),
    /// It ended, with why where the link knows.
    Closed(String),
}

/// A temporary endpoint never goes in the pool. Release it even if the
/// dial is cancelled, or a native thread drops the socket after pairing.
struct Pass {
    endpoint: Endpoint,
    runtime: tokio::runtime::Handle,
}

impl Drop for Pass {
    fn drop(&mut self) {
        let endpoint = self.endpoint.clone();
        self.runtime.spawn(async move { endpoint.close().await });
    }
}

/// One socket of text frames to a machine's door.
pub struct Socket {
    to_door: mpsc::Sender<String>,
    ends: Arc<Notify>,
    // Only the invitation socket owns its temporary endpoint.
    pass: Option<Pass>,
}

impl Socket {
    /// Sends one frame. Where the door took none of the last [`FRAMES`],
    /// the socket ends instead, and says so as any end is said.
    pub fn send(&self, text: String) {
        if self.to_door.try_send(text).is_err() {
            self.close();
        }
    }

    pub fn close(&self) {
        self.ends.notify_one();
    }
}

/// A machine, by the relay it is reached through and its host key.
type Line = (RelayUrl, PublicKey);

/// A machine's connection, in a slot of its own: one being made holds its
/// machine's slot alone, so a dial to a machine that is off delays no
/// other machine's, nor a pause (`platform/network`'s dialler has the
/// same).
type Slot = Arc<tokio::sync::Mutex<Option<Connection>>>;

/// The device's link: its key, its origin, and one endpoint a relay and
/// one connection a machine, made at the first dial and again once ended.
pub struct Link {
    secret: SecretKey,
    origin: String,
    endpoints: tokio::sync::Mutex<HashMap<RelayUrl, Endpoint>>,
    connections: std::sync::Mutex<HashMap<Line, Slot>>,
    #[cfg(test)]
    dialled: AtomicU64,
}

impl Link {
    /// A link of the device whose secret is `seed`, Ed25519's 32 bytes,
    /// which the caller keeps (a phone's Keychain or Keystore). `origin`
    /// is what every session of the Device says and the door holds its
    /// key to (ADR 0202, decision 5).
    pub fn new(seed: &[u8; 32], origin: String) -> Result<Self, LinkError> {
        HeaderValue::from_str(&origin).map_err(|_| failed("not an origin"))?;
        Ok(Self {
            secret: SecretKey::from_bytes(seed),
            origin,
            endpoints: Default::default(),
            connections: Default::default(),
            #[cfg(test)]
            dialled: AtomicU64::new(0),
        })
    }

    /// The device's public key, base64url.
    pub fn public_key(&self) -> String {
        URL_SAFE_NO_PAD.encode(self.secret.public().as_bytes())
    }

    /// The device key's signature of `message`, base64url.
    pub fn sign(&self, message: &[u8]) -> String {
        URL_SAFE_NO_PAD.encode(self.secret.sign(message).to_bytes())
    }

    /// How many connections this link dialled so far: one a machine,
    /// however many sockets it carries.
    #[cfg(test)]
    fn dialled(&self) -> u64 {
        self.dialled.load(Ordering::Relaxed)
    }

    async fn endpoint(&self, relay: &RelayUrl) -> Result<Endpoint, LinkError> {
        let mut endpoints = self.endpoints.lock().await;
        if let Some(kept) = endpoints.get(relay).filter(|kept| !kept.is_closed()) {
            if Self::denied(kept).is_none() {
                return Ok(kept.clone());
            }
            // One its relay refused is made anew, closed first: iroh's
            // own asks the relay again only after a while, and until then
            // every dial would hear the refusal that stood, though the
            // relay lets the key in by now.
            kept.close().await;
        }
        let made = Self::bind(&self.secret.to_bytes(), relay).await?;
        endpoints.insert(relay.clone(), made.clone());
        Ok(made)
    }

    async fn bind(seed: &[u8; 32], relay: &RelayUrl) -> Result<Endpoint, LinkError> {
        let bound = endpoint(seed, relay.clone(), Vec::new());
        // A test's relay has a certificate of its own making.
        #[cfg(test)]
        let bound = bound.ca_tls_config(iroh::tls::CaTlsConfig::insecure_skip_verify());
        bound.bind().await.map_err(failed)
    }

    /// Ends once the relay refuses this key, with its reason; never,
    /// while it does not. The link waits for no word of the relay before
    /// it dials: the word comes only once iroh's report of the network is
    /// done, seconds where a probe goes unanswered, and a dial needs none
    /// of it. So a refusal is heard beside the dial.
    async fn refused(endpoint: &Endpoint) -> LinkError {
        let mut status = endpoint.home_relay_status();
        loop {
            if let Some(reason) = Self::denied(endpoint) {
                return failed(format!("the relay refuses this device ({reason})"));
            }
            if status.updated().await.is_err() {
                std::future::pending::<()>().await;
            }
        }
    }

    /// Why `endpoint`'s relay refuses this key, as it last said; none
    /// while it does not.
    fn denied(endpoint: &Endpoint) -> Option<String> {
        let now = endpoint.home_relay_status().get();
        (now.iter()).find_map(|one| one.auth_denied_reason().map(|reason| reason.to_string()))
    }

    /// The connection kept to the machine of `host` at `relay`, or a new
    /// one.
    async fn connection(&self, relay: &RelayUrl, host: PublicKey) -> Result<Connection, LinkError> {
        let endpoint = self.endpoint(relay).await?;
        let slot = {
            let mut connections = self.connections.lock().unwrap();
            connections
                .entry((relay.clone(), host))
                .or_default()
                .clone()
        };
        let mut kept = slot.lock().await;
        if let Some(kept) = (kept.as_ref()).filter(|kept| kept.close_reason().is_none()) {
            return Ok(kept.clone());
        }
        let dialled = tokio::select! {
            result = Self::dial(&endpoint, relay, host) => result?,
            refused = Self::refused(&endpoint) => return Err(refused),
        };
        #[cfg(test)]
        self.dialled.fetch_add(1, Ordering::Relaxed);
        *kept = Some(dialled.clone());
        Ok(dialled)
    }

    async fn dial(
        endpoint: &Endpoint,
        relay: &RelayUrl,
        host: PublicKey,
    ) -> Result<Connection, LinkError> {
        let at = EndpointAddr::new(host).with_relay_url(relay.clone());
        tokio::time::timeout(ANSWERS_WITHIN, endpoint.connect(at, ALPN))
            .await
            .map_err(|_| failed("the machine did not answer through its relay in time"))?
            .map_err(|error| failed(format!("the machine was not reached: {error}")))
    }

    /// Closes every connection and endpoint, as the app goes to the
    /// background: the next [`Link::open`] dials anew. It waits for no
    /// dial: one being made ends with its endpoint, which closes here.
    pub async fn pause(&self) {
        let slots: Vec<Slot> = (self.connections.lock().unwrap().drain())
            .map(|(_, slot)| slot)
            .collect();
        for slot in slots {
            if let Ok(mut kept) = slot.try_lock()
                && let Some(connection) = kept.take()
            {
                connection.close(VarInt::from_u32(0), b"paused");
            }
        }
        let endpoints: Vec<Endpoint> = (self.endpoints.lock().await.drain())
            .map(|(_, endpoint)| endpoint)
            .collect();
        for endpoint in endpoints {
            endpoint.close().await;
        }
    }

    /// Opens a socket on the device's connection to a machine.
    pub async fn open(
        &self,
        address: &str,
        heard: mpsc::Sender<Heard>,
    ) -> Result<Socket, LinkError> {
        self.open_with(address, None, heard).await
    }

    /// Opens a socket at `address`. Only the pairing socket dials by
    /// an invitation's secret (ADR 0214). Its endpoint and connection
    /// never enter the device's pool, even for the same machine.
    async fn open_with(
        &self,
        address: &str,
        invitation: Option<&str>,
        heard: mpsc::Sender<Heard>,
    ) -> Result<Socket, LinkError> {
        let (host, relay) = match Address::read(address)? {
            Address::Machine { host, relay } => (host, relay),
            Address::Local => return Err(failed("an engine on this device is not built yet")),
        };
        if let Some(secret) = invitation {
            let secret = bytes_of(secret)?
                .try_into()
                .map_err(|_| failed("not an invitation secret"))?;
            let pass = Pass {
                endpoint: Self::bind(&pass_seed(&secret), &relay).await?,
                runtime: tokio::runtime::Handle::current(),
            };
            tokio::select! {
                result = Self::dial(&pass.endpoint, &relay, host) => {
                    let mut socket = self.stream(result?, heard).await?;
                    socket.pass = Some(pass);
                    return Ok(socket);
                }
                // A relay with a hand list may know the device alone.
                // Only its explicit denial permits a second dial.
                _ = Self::refused(&pass.endpoint) => {}
            }
        }
        let connection = self.connection(&relay, host).await?;
        self.stream(connection, heard).await
    }

    async fn stream(
        &self,
        connection: Connection,
        heard: mpsc::Sender<Heard>,
    ) -> Result<Socket, LinkError> {
        // A stream waits only where the door lets no more in at once: the
        // connection is live, and the sockets on it stay.
        let (send, recv) = tokio::time::timeout(ANSWERS_WITHIN, connection.open_bi())
            .await
            .map_err(|_| failed("the door takes no more sockets from this device now"))?
            .map_err(failed)?;
        let opened = async {
            let ended = {
                let connection = connection.clone();
                move || connection.close_reason().map(|why| why.to_string())
            };
            let road = road_of(&connection);
            over(
                tokio::io::join(recv, send),
                &self.origin,
                road,
                heard,
                ended,
            )
            .await
        };
        match tokio::time::timeout(ANSWERS_WITHIN, opened).await {
            // The door answered, if to refuse this socket: the connection
            // is live, and the other sockets on it stay.
            Ok(answered) => answered,
            Err(_) => {
                // A stream not answered closes the connection, so the
                // next dials anew and waits out no dead road.
                connection.close(VarInt::from_u32(3), b"a stream was not answered");
                Err(failed("the door did not answer in time"))
            }
        }
    }
}

/// A socket of text frames to the door at the other end of `pipe`, said
/// to come from `origin`. The door is HTTP on each pipe, its socket at
/// [`DOOR_PATH`], and the `Origin` it hears is what it holds a device's
/// key to. `ended` says why the pipe's carrier ended, where it knows.
async fn over<P>(
    pipe: P,
    origin: &str,
    road: String,
    heard: mpsc::Sender<Heard>,
    ended: impl Fn() -> Option<String> + Send + 'static,
) -> Result<Socket, LinkError>
where
    P: AsyncRead + AsyncWrite + Unpin + Send + 'static,
{
    let mut request = format!("ws://door{DOOR_PATH}")
        .into_client_request()
        .map_err(failed)?;
    let origin = HeaderValue::from_str(origin).map_err(failed)?;
    request.headers_mut().insert("Origin", origin);
    let (socket, _) = tokio_tungstenite::client_async(request, pipe)
        .await
        .map_err(|error| failed(format!("the door did not take the socket: {error}")))?;
    let (to_door, mut from_client) = mpsc::channel::<String>(FRAMES);
    let ends = Arc::new(Notify::new());
    let closes = ends.clone();
    tokio::spawn(async move {
        if heard.send(Heard::Open { road }).await.is_err() {
            return;
        }
        let (mut sink, mut stream) = socket.split();
        let why = loop {
            tokio::select! {
                () = closes.notified() => {
                    let _ = sink.close().await;
                    break "closed here".to_owned();
                }
                said = from_client.recv() => match said {
                    Some(text) => {
                        if let Err(error) = sink.send(Message::text(text)).await {
                            break error.to_string();
                        }
                    }
                    None => {
                        let _ = sink.close().await;
                        break "closed here".to_owned();
                    }
                },
                frame = stream.next() => match frame {
                    Some(Ok(Message::Text(text))) => {
                        if heard.send(Heard::Text(text.to_string())).await.is_err() {
                            return;
                        }
                    }
                    Some(Ok(Message::Close(frame))) => {
                        break frame.map_or("the door closed it".to_owned(), |frame| {
                            format!("the door closed it: {} {}", frame.code, frame.reason)
                        });
                    }
                    Some(Ok(_)) => {}
                    Some(Err(error)) => break error.to_string(),
                    None => break match ended() {
                        Some(reason) => format!("the connection ended: {reason}"),
                        None => "the stream ended".to_owned(),
                    },
                },
            }
        };
        let _ = heard.send(Heard::Closed(why)).await;
    });
    Ok(Socket {
        to_door,
        ends,
        pass: None,
    })
}

/// Whether the connection goes directly or through the relay now, with
/// each road's round trip, in words for a log: `*` marks the one in use.
fn road_of(connection: &Connection) -> String {
    let said: Vec<String> = (connection.paths().iter())
        .map(|path| {
            format!(
                "{}{} {}ms",
                if path.is_relay() { "relay" } else { "direct" },
                if path.is_selected() { "*" } else { "" },
                path.rtt().as_millis()
            )
        })
        .collect();
    said.join(", ")
}

/// Whether `sig` is the Ed25519 signature of `message` by `key`, both
/// base64url.
pub fn verify(key: &str, message: &[u8], sig: &str) -> bool {
    let checked = || -> Result<bool, LinkError> {
        let key = key_of(key)?;
        let sig: [u8; 64] = (bytes_of(sig)?.try_into()).map_err(|_| failed("no signature"))?;
        Ok(key
            .verify(message, &iroh::Signature::from_bytes(&sig))
            .is_ok())
    };
    checked().unwrap_or(false)
}

/// The HMAC-SHA-256 of `message` under `secret`, base64url in and out: an
/// invitation's proof.
pub fn hmac(secret: &str, message: &[u8]) -> Result<String, LinkError> {
    let key = ring::hmac::Key::new(ring::hmac::HMAC_SHA256, &bytes_of(secret)?);
    Ok(URL_SAFE_NO_PAD.encode(ring::hmac::sign(&key, message)))
}

/// `length` random bytes, base64url.
pub fn random(length: usize) -> Result<String, LinkError> {
    if length > RANDOM_MOST {
        return Err(failed(format!(
            "no more than {RANDOM_MOST} random bytes a call"
        )));
    }
    let mut bytes = vec![0u8; length];
    ring::rand::SecureRandom::fill(&ring::rand::SystemRandom::new(), &mut bytes)
        .map_err(|_| failed("the system gave no random bytes"))?;
    Ok(URL_SAFE_NO_PAD.encode(bytes))
}

#[cfg(test)]
mod tests;
