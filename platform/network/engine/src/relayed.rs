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

use banda_kernel::devices::Pipe;
use iroh::endpoint::{PortmapperConfig, presets};
use iroh::{Endpoint, RelayMap, RelayMode, RelayUrl, SecretKey};
use std::net::SocketAddr;
use std::time::Duration;
use tokio::sync::{mpsc, watch};

/// The one protocol the door speaks to a device that dials its key.
pub(crate) const ALPN: &[u8] = b"banda/door/1";

/// Keeps an endpoint of the host key `seed` bound while `relay` names a
/// relay, closes it as it names none and binds again as it changes, and
/// hands each stream to `pipes`; says in `bound` where it listens here.
/// One that does not bind, or stops taking connections, is bound again in
/// a while, sooner as `relay` changes. Ends once `relay`'s file is
/// followed no more or the door takes no more pipes.
pub(crate) async fn keep(
    seed: [u8; 32],
    mut relay: watch::Receiver<Option<String>>,
    pipes: mpsc::Sender<Box<dyn Pipe>>,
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
        let go_on = match &endpoint {
            Some(endpoint) => {
                wait = AGAIN;
                tokio::select! {
                    changed = relay.changed() => changed.is_ok(),
                    () = answer(endpoint, &pipes) => true,
                    () = pipes.closed() => false,
                }
            }
            None if relay.borrow().is_some() => {
                let again = tokio::time::sleep(wait);
                wait = (wait * 2).min(AGAIN_AT_MOST);
                tokio::select! {
                    changed = relay.changed() => changed.is_ok(),
                    () = again => true,
                    () = pipes.closed() => false,
                }
            }
            None => tokio::select! {
                changed = relay.changed() => changed.is_ok(),
                () = pipes.closed() => false,
            },
        };
        if let Some(endpoint) = endpoint {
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
    let bound = Endpoint::builder(presets::Minimal)
        .secret_key(SecretKey::from_bytes(seed))
        .alpns(alpns)
        .relay_mode(RelayMode::Custom(RelayMap::from_iter([relay])))
        // It asks no router to open a port: the machine opens none, and
        // the relay and hole punching reach it (ADR 0177, decision 3).
        .portmapper_config(PortmapperConfig::Disabled);
    // A test's relay has a certificate of its own making.
    #[cfg(test)]
    let bound = bound.ca_tls_config(iroh::tls::CaTlsConfig::insecure_skip_verify());
    bound.bind().await
}

/// One stream, both ways, as one pipe.
pub(crate) fn piped(
    send: iroh::endpoint::SendStream,
    recv: iroh::endpoint::RecvStream,
) -> impl Pipe {
    tokio::io::join(recv, send)
}

/// Takes each connection `endpoint` is dialled on, and hands each stream
/// a device opens on it to `pipes`, until the endpoint closes. A stream
/// goes whole, both ways: the door answers before either side ends it.
async fn answer(endpoint: &Endpoint, pipes: &mpsc::Sender<Box<dyn Pipe>>) {
    while let Some(incoming) = endpoint.accept().await {
        let pipes = pipes.clone();
        tokio::spawn(async move {
            let connection = match incoming.accept() {
                Ok(accepting) => accepting.await,
                Err(error) => {
                    tracing::debug!(%error, "a connection by the host key was not taken");
                    return;
                }
            };
            let connection = match connection {
                Ok(connection) => connection,
                Err(error) => {
                    tracing::debug!(%error, "a connection by the host key did not open");
                    return;
                }
            };
            let from = connection.remote_id().fmt_short().to_string();
            tracing::debug!(%from, "a connection by the host key");
            while let Ok((send, recv)) = connection.accept_bi().await {
                if pipes.send(Box::new(piped(send, recv))).await.is_err() {
                    return;
                }
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{HOST_KEY, Paired, host_key};
    use banda_kernel::PersonId;
    use banda_kernel::devices::{self, Devices};
    use iroh::EndpointAddr;
    use ring::signature::KeyPair;
    use std::time::Duration;

    #[test]
    fn the_endpoint_is_the_host_key() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join(HOST_KEY);
        let (made, seed) = host_key(&file).unwrap();
        let seed = seed.expect("ring's own layout has a seed");
        let (read, again) = host_key(&file).unwrap();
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
}
