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
//! for each device key and relay, made at the first connection, and one
//! QUIC connection for each machine, made again once it ends.
//!
//! The seed is held in memory alone, for the engine's run: never written,
//! never logged, and [`Seed`] prints nothing of itself.

use crate::key_bytes;
use crate::relayed::{ALPN, endpoint, piped};
use banda_kernel::Refusal;
use iroh::endpoint::Connection;
use iroh::{Endpoint, EndpointAddr, PublicKey, RelayUrl, SecretKey};
use serde::{Deserialize, Deserializer};
use std::collections::HashMap;
use std::fmt;
use std::net::{Ipv4Addr, SocketAddr};
use std::sync::Arc;
use std::time::Duration;
use tokio::net::TcpListener;
use tokio::sync::Mutex;

/// The seed of a device's key, Ed25519's 32 bytes, as main hands it with
/// a dial: base64url on the wire, and nothing of it in any print.
#[derive(Clone)]
pub struct Seed([u8; 32]);

impl fmt::Debug for Seed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Seed(…)")
    }
}

impl<'de> Deserialize<'de> for Seed {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        // Its error says what a seed is, never what was sent.
        key_bytes(&String::deserialize(deserializer)?)
            .map(Seed)
            .ok_or_else(|| serde::de::Error::custom("`seed` is not 32 bytes in base64url"))
    }
}

/// A machine dialled: whose device key dials, the machine's host key and
/// the relay it is reached through.
type Line = (PublicKey, PublicKey, RelayUrl);

/// The ports, endpoints and connections this engine dials other machines
/// on, for its run.
#[derive(Default)]
pub(crate) struct Dialler {
    ports: Mutex<HashMap<Line, u16>>,
    endpoints: Mutex<HashMap<(PublicKey, RelayUrl), Endpoint>>,
    connections: Mutex<HashMap<Line, Connection>>,
    /// A test's: the addresses the machine is found at besides its relay.
    #[cfg(test)]
    near: std::sync::Mutex<Vec<SocketAddr>>,
}

/// How long a dial waits for the machine to answer through the relay.
const ANSWERS_WITHIN: Duration = Duration::from_secs(15);

impl Dialler {
    /// The loopback port that carries each connection to the door of the
    /// machine of `host_key` (base64url), at `relay`, dialled by `seed`'s
    /// key: the one it had, or a new one. Nothing is dialled yet: the
    /// first connection to the port dials.
    pub(crate) async fn port(
        self: &Arc<Self>,
        seed: Seed,
        host_key: &str,
        relay: &str,
    ) -> Result<u16, Refusal> {
        let host = key_bytes(host_key)
            .and_then(|bytes| PublicKey::from_bytes(&bytes).ok())
            .ok_or_else(|| Refusal::invalid("`host_key` is not an Ed25519 key in base64url."))?;
        let relay: RelayUrl = relay
            .parse()
            .map_err(|_| Refusal::invalid("`relay` is not a relay's address."))?;
        let line = (SecretKey::from_bytes(&seed.0).public(), host, relay);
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
        tokio::spawn(self.clone().carry(listener, seed, line));
        Ok(port)
    }

    /// Carries each connection `listener` takes to the door of `line`'s
    /// machine, one stream each.
    async fn carry(self: Arc<Self>, listener: TcpListener, seed: Seed, line: Line) {
        while let Ok((tcp, _)) = listener.accept().await {
            let (dialler, seed, line) = (self.clone(), seed.clone(), line.clone());
            tokio::spawn(async move {
                let stream = tokio::time::timeout(ANSWERS_WITHIN, dialler.stream(&seed, &line));
                match stream
                    .await
                    .unwrap_or_else(|_| Err("not in time".to_owned()))
                {
                    Ok((send, recv)) => {
                        let mut tcp = tcp;
                        let _ =
                            tokio::io::copy_bidirectional(&mut tcp, &mut piped(send, recv)).await;
                    }
                    Err(error) => {
                        tracing::debug!(%error, machine = %line.1.fmt_short(), "a machine dialled by its host key did not answer")
                    }
                }
            });
        }
    }

    /// A new stream to `line`'s machine, on its connection, made where
    /// there is none or it ended.
    async fn stream(
        &self,
        seed: &Seed,
        line: &Line,
    ) -> Result<(iroh::endpoint::SendStream, iroh::endpoint::RecvStream), String> {
        let connection = {
            let mut connections = self.connections.lock().await;
            match connections
                .get(line)
                .filter(|one| one.close_reason().is_none())
            {
                Some(live) => live.clone(),
                None => {
                    let made = self.connect(seed, line).await?;
                    connections.insert(line.clone(), made.clone());
                    made
                }
            }
        };
        connection
            .open_bi()
            .await
            .map_err(|error| error.to_string())
    }

    /// A connection to `line`'s machine, from the endpoint of `seed`'s key
    /// at its relay, made where there is none.
    async fn connect(&self, seed: &Seed, line: &Line) -> Result<Connection, String> {
        let (device, host, relay) = line;
        let endpoint = {
            let mut endpoints = self.endpoints.lock().await;
            match endpoints
                .get(&(*device, relay.clone()))
                .filter(|one| !one.is_closed())
            {
                Some(endpoint) => endpoint.clone(),
                None => {
                    let made = endpoint(&seed.0, relay.clone(), Vec::new())
                        .await
                        .map_err(|error| error.to_string())?;
                    endpoints.insert((*device, relay.clone()), made.clone());
                    made
                }
            }
        };
        let at = EndpointAddr::new(*host).with_relay_url(relay.clone());
        #[cfg(test)]
        let at = (self.near.lock().unwrap().iter()).fold(at, |at, near| at.with_ip_addr(*near));
        endpoint
            .connect(at, ALPN)
            .await
            .map_err(|error| error.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Paired;
    use banda_kernel::PersonId;
    use banda_kernel::devices::{self, Devices};
    use base64::Engine as _;
    use base64::engine::general_purpose::URL_SAFE_NO_PAD;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpStream;
    use tokio::sync::watch;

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
    #[tokio::test]
    async fn a_dial_carries_a_connection_to_the_door() {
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

        let dialler = Arc::new(Dialler::default());
        *dialler.near.lock().unwrap() = (bound.into_iter())
            .filter(SocketAddr::is_ipv4)
            .map(|at| match at.ip().is_unspecified() {
                true => SocketAddr::new(Ipv4Addr::LOCALHOST.into(), at.port()),
                false => at,
            })
            .collect();
        let host_key = URL_SAFE_NO_PAD.encode(paired.host_key());
        let port = dialler.port(Seed([9; 32]), &host_key, relay).await.unwrap();
        let again = dialler.port(Seed([9; 32]), &host_key, relay).await.unwrap();
        assert_eq!(port, again, "one port for a machine, for the run");
        // On one machine iroh finds the door's own addresses: no relay.
        let answered = tokio::time::timeout(Duration::from_secs(20), async {
            let mut tcp = TcpStream::connect((Ipv4Addr::LOCALHOST, port))
                .await
                .unwrap();
            tcp.write_all(b"GET / HTTP/1.1\r\nHost: door\r\nConnection: close\r\n\r\n")
                .await
                .unwrap();
            let mut answer = String::new();
            tcp.read_to_string(&mut answer).await.unwrap();
            answer
        })
        .await
        .expect("the door answers through the dial");
        assert!(answered.starts_with("HTTP/1.1 200"), "{answered}");
        assert!(answered.ends_with("the door"), "{answered}");
    }

    #[tokio::test]
    async fn a_dial_says_what_is_wrong_and_echoes_nothing() {
        let dialler = Arc::new(Dialler::default());
        let bad = dialler
            .port(Seed([1; 32]), "nope", "https://relay.example")
            .await
            .unwrap_err();
        assert!(!format!("{bad:?}").contains("nope"));
        let key = URL_SAFE_NO_PAD.encode(SecretKey::from_bytes(&[2; 32]).public().as_bytes());
        assert!(
            dialler
                .port(Seed([1; 32]), &key, "not a url")
                .await
                .is_err()
        );
    }
}
