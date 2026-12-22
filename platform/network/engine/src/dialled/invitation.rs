//! A dial by invitation lives only as long as pairing takes. The
//! relay may admit the pass or the device's key (ADR 0214, decision 5).

use super::{Code, Dialler, Goes, Line, Pass, PublicKey, Refusal, Seed, line};
use banda_kernel::devices::Pipe;
use std::collections::HashMap;
use std::net::{Ipv4Addr, SocketAddr};
use std::sync::Arc;
use tokio::net::TcpListener;
use tokio::task::{AbortHandle, JoinHandle, JoinSet};
use tokio::time::Instant;

pub(super) struct Waiting {
    until: Instant,
    pub(super) carrier: Option<AbortHandle>,
    /// Two devices can present the same link. The door decides which
    /// one takes it, so neither dial may close the other's streams.
    listed: HashMap<PublicKey, ListedPort>,
}

impl Drop for Waiting {
    fn drop(&mut self) {
        if let Some(carrier) = self.carrier.take() {
            carrier.abort();
        }
    }
}

struct ListedPort {
    port: u16,
    task: JoinHandle<()>,
}

impl Drop for ListedPort {
    fn drop(&mut self) {
        self.task.abort();
    }
}

impl Dialler {
    /// [`Dialler::port`], dialled by the key `pass` makes, for a device
    /// not paired there yet (#4960). Refused there, by the device's `own`
    /// key, as a relay that keeps its own list may hold that one, and the
    /// relay's word is that dial's. iroh-relay says a refusal at its
    /// handshake; a relay that says nothing in time is taken at its
    /// silence, as [`Dialler::port`] takes it, and nothing more is tried.
    /// Banda's relay, which knows neither key, is a refusal of the
    /// invitation ([`Goes::Invited`]).
    pub(crate) async fn port_by_pass(
        self: &Arc<Self>,
        pass: &Pass,
        own: Seed,
        host_key: &str,
        relay: &str,
    ) -> Result<u16, Refusal> {
        let seed = pass.seed();
        let invited = line(&seed, host_key, relay)?;
        let _turn = self.pass_turn.lock().await;
        let until = Instant::now() + crate::PAIRING_TAKES;
        {
            let mut passes = self.passes.lock().unwrap();
            passes.keys.insert(invited.0);
            let waiting = passes.lines.entry(invited.clone()).or_insert_with(|| {
                let (dialler, line) = (self.clone(), invited.clone());
                tokio::spawn(async move { dialler.let_pass_go(line).await });
                Waiting {
                    until,
                    carrier: None,
                    listed: HashMap::new(),
                }
            });
            waiting.until = until;
        }
        match self.port_of(seed, invited.clone(), Goes::Invited).await {
            Err(Refusal {
                code: Code::Forbidden | Code::NotFound,
                ..
            }) => {
                let listed = line(&own, host_key, relay)?;
                self.start_dial(&own, &listed, Goes::Invited).await?;
                self.listed_port(&invited, own, listed).await
            }
            port => port,
        }
    }

    /// The ordinary port can be refused between the dial and the
    /// window's request, for example when a retry ends. Give the
    /// invitation a port of its own. Only the door can pair the device.
    async fn listed_port(
        self: &Arc<Self>,
        invited: &Line,
        seed: Seed,
        line: Line,
    ) -> Result<u16, Refusal> {
        let device = line.0;
        if let Some(port) = self.passes.lock().unwrap().lines[invited]
            .listed
            .get(&device)
            && !port.task.is_finished()
        {
            return Ok(port.port);
        }
        let listener = TcpListener::bind(SocketAddr::from((Ipv4Addr::LOCALHOST, 0)))
            .await
            .map_err(crate::internal)?;
        let port = listener.local_addr().map_err(crate::internal)?.port();
        let task = tokio::spawn(self.clone().carry_invitation(listener, seed, line));
        let mut passes = self.passes.lock().unwrap();
        let waiting = passes
            .lines
            .get_mut(invited)
            .expect("a dial holds pass_turn");
        waiting.listed.insert(device, ListedPort { port, task });
        Ok(port)
    }

    /// Lets go of the pass `line` once its time is out, dialled again or
    /// not since: its port carries nothing more, and its endpoint closes
    /// where no other line goes by it.
    async fn let_pass_go(&self, line: Line) {
        let (key, _, relay) = &line;
        // Looked at and let go under one lock: a dial by it after makes
        // its line anew, with a time of its own.
        let (used, _turn) = loop {
            let turn = self.pass_turn.lock().await;
            let goes = {
                let mut passes = self.passes.lock().unwrap();
                match passes.lines.get(&line) {
                    Some(waiting) if waiting.until > Instant::now() => waiting.until,
                    _ => {
                        passes.lines.remove(&line);
                        break (passes.go_by(key, relay), turn);
                    }
                }
            };
            drop(turn);
            tokio::time::sleep_until(goes).await;
        };
        self.ports.lock().await.remove(&line);
        self.forget(&line, b"its pass is let go", false).await;
        self.connections.lock().await.remove(&line);
        if !used {
            let kept = self.endpoints.lock().await.remove(&(*key, relay.clone()));
            if let Some((endpoint, _, _)) = kept {
                endpoint.close().await;
            }
        }
    }
    /// Dropping the listener on expiry also ends the streams it took.
    async fn carry_invitation(self: Arc<Self>, listener: TcpListener, seed: Seed, line: Line) {
        let mut pipes = JoinSet::new();
        loop {
            tokio::select! {
                accepted = listener.accept() => {
                    let Ok((mut tcp, _)) = accepted else { return };
                    let (dialler, seed, line) = (self.clone(), seed.clone(), line.clone());
                    pipes.spawn(async move {
                        let stream = dialler.invited_stream(&seed, &line);
                        if let Ok(mut pipe) = dialler.answered(stream).await {
                            let _ = tokio::io::copy_bidirectional(&mut tcp, &mut pipe).await;
                        }
                    });
                }
                _ = pipes.join_next(), if !pipes.is_empty() => {}
            }
        }
    }

    /// The window can still hold the GET for a machine's name when
    /// it opens a second stream to pair. A stranger has one connection
    /// at the door (#3234). Use it if busy, otherwise only the invitation
    /// streams hold the new connection. Ordinary streams never take it.
    async fn invited_stream(&self, seed: &Seed, line: &Line) -> Result<impl Pipe, String> {
        let connection = {
            let slot = self.slot(line).await;
            let mut connections = slot.lock().await;
            let invited = || {
                connections
                    .invited
                    .upgrade()
                    .filter(|one| one.close_reason().is_none())
            };
            match connections.live().or_else(invited) {
                Some(live) => live,
                None => {
                    let made = Arc::new(self.open_connection(seed, line).await?);
                    connections.invited = Arc::downgrade(&made);
                    made
                }
            }
        };
        Self::stream_on(connection).await
    }
}
