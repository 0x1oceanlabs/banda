//! The door's bounds before a key is proved (#3376): what a connection
//! may send it until `admit` welcomes it, and how many sessions may wait
//! there unproved at once, in all and of one stranger. Each road comes to
//! the door through [`Pipes`], which says what it knows of a connection
//! as its connect info ([`Knock`]).

use super::Pipe;
use std::pin::Pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::task::{Context, Poll};
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};
use tokio::sync::mpsc;

/// Where the connections to the door come in: the pipes a road hands it
/// (ADR 0177, decision 2), or its TCP port (`From<TcpListener>`). The door
/// is served on each as on its loopback port, with what it knows of each
/// connection as its connect info ([`Knock`]), so each is held to the
/// door's bounds before a key is proved (#3376). A pipe the door takes is
/// not loopback, as one of the tailnet is not.
pub struct Pipes(Listening);

/// A pipe handed to the door, with the key of the stranger that brought
/// it, where its road knows one did.
type Handed = (Box<dyn Pipe>, Option<[u8; 32]>);

enum Listening {
    Handed(mpsc::Receiver<Handed>),
    Port(tokio::net::TcpListener),
}

/// A way to hand the door pipes, each with the key of the stranger that
/// brought it, where the road knows it brought by a key this machine has
/// not paired; and the listener the door is served on. Once every sender
/// is gone, the listener waits for none.
pub fn pipes() -> (mpsc::Sender<Handed>, Pipes) {
    let (to, from) = mpsc::channel(16);
    (to, Pipes(Listening::Handed(from)))
}

impl From<tokio::net::TcpListener> for Pipes {
    fn from(port: tokio::net::TcpListener) -> Self {
        Pipes(Listening::Port(port))
    }
}

impl axum::serve::Listener for Pipes {
    type Io = Box<dyn Pipe>;
    type Addr = Knock;

    async fn accept(&mut self) -> (Self::Io, Self::Addr) {
        match &mut self.0 {
            Listening::Handed(handed) => match handed.recv().await {
                Some((pipe, stranger)) => Budgeted::served(pipe, stranger),
                None => std::future::pending().await,
            },
            // axum's own listener passes over a connection that failed as
            // it came, and waits a while after anything else.
            Listening::Port(port) => {
                let (tcp, _) = axum::serve::Listener::accept(port).await;
                Budgeted::served(tcp, None)
            }
        }
    }

    fn local_addr(&self) -> std::io::Result<Self::Addr> {
        Ok(Knock::new(None))
    }
}

/// What the door knows of one connection [`Pipes`] took (#3376): the key
/// of the stranger that brought it, where the road says so, and how much
/// more it may send the door. The door reads it as the connection's
/// connect info.
#[derive(Clone, Debug)]
pub struct Knock {
    stranger: Option<[u8; 32]>,
    /// Bytes it may send yet; [`UNBOUNDED`] where nothing bounds it.
    left: Arc<AtomicU64>,
}

/// What a connection may send where the door bounds it not: a page's
/// files, an upload, and a session once `admit` welcomed it.
const UNBOUNDED: u64 = u64::MAX;

impl Knock {
    fn new(stranger: Option<[u8; 32]>) -> Self {
        let left = Arc::new(AtomicU64::new(UNBOUNDED));
        Knock { stranger, left }
    }

    /// It asked for the door's session: from its upgrade on, it may send
    /// [`FIRST_MOST`] until it is welcomed.
    pub(super) fn knocked(&self) {
        self.left.store(FIRST_MOST, Relaxed);
    }

    /// It proved an invitation that brings a member, and brings its own
    /// network: it may send [`NETWORK_MOST`] more (#2771).
    pub(super) fn brings_network(&self) {
        let raised = |left: u64| Some(left.saturating_add(NETWORK_MOST));
        let _ = self.left.try_update(Relaxed, Relaxed, raised);
    }
}

impl axum::extract::connect_info::Connected<axum::serve::IncomingStream<'_, Pipes>> for Knock {
    fn connect_info(stream: axum::serve::IncomingStream<'_, Pipes>) -> Self {
        stream.remote_addr().clone()
    }
}

/// How much a connection may send the door from its WebSocket upgrade
/// until `admit` welcomes it (#3376): its `hello` or `ask`, and the pings
/// that keep an asking connection alive while the Person decides. A
/// `hello` is under 1 KiB; past this the connection ends. The upgrade's
/// own head, and what the HTTP server read ahead with it, are bounded
/// before, by that server's buffer; and the door's
/// other routes, a page's files and an upload, by nothing of the door's.
const FIRST_MOST: u64 = 64 << 10;

/// How much more a device that proved an invitation may send as it
/// brings its own network (#2771): ten times the log of a Person with ten
/// machines and thirty devices, which is some 100 KB. Its entries are
/// bounded after by the network's own reader, before any is checked.
const NETWORK_MOST: u64 = 1 << 20;

/// A connection's bytes as the door reads them, cut where they pass what
/// its [`Knock`] says is left.
struct Budgeted<T> {
    io: T,
    left: Arc<AtomicU64>,
}

impl<T: Pipe + 'static> Budgeted<T> {
    /// `io`, which `stranger` brought where its road says so, as the door
    /// serves it, and what the door knows of it.
    fn served(io: T, stranger: Option<[u8; 32]>) -> (Box<dyn Pipe>, Knock) {
        let knock = Knock::new(stranger);
        let left = knock.left.clone();
        (Box::new(Budgeted { io, left }), knock)
    }
}

impl<T: AsyncRead + Unpin> AsyncRead for Budgeted<T> {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<std::io::Result<()>> {
        let before = buf.filled().len();
        let polled = Pin::new(&mut self.io).poll_read(cx, buf);
        let read = (buf.filled().len() - before) as u64;
        let left = self.left.load(Relaxed);
        if left != UNBOUNDED && read > 0 {
            if read > left {
                // What passed the bound is not handed on.
                buf.set_filled(before);
                let said = "a connection sent the door more than it may before it is welcomed";
                return Poll::Ready(Err(std::io::Error::other(said)));
            }
            // Only this connection's reads count down: a welcome that came
            // between leaves it all but unbounded still.
            self.left.fetch_sub(read, Relaxed);
        }
        polled
    }
}

impl<T: AsyncWrite + Unpin> AsyncWrite for Budgeted<T> {
    fn poll_write(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<std::io::Result<usize>> {
        Pin::new(&mut self.io).poll_write(cx, buf)
    }

    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<std::io::Result<()>> {
        Pin::new(&mut self.io).poll_flush(cx)
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<std::io::Result<()>> {
        Pin::new(&mut self.io).poll_shutdown(cx)
    }
}

/// How many sessions may be open at the door at once with no key proved
/// yet, by every road (#3376).
const UNPROVED_MOST: usize = 128;
/// How many of those one stranger may hold, where its road says who
/// brought them: pairing needs one.
const STRANGER_MOST: usize = 2;

/// The door's places for sessions that proved no key yet.
#[derive(Default)]
pub(super) struct Unproved(std::sync::Mutex<Held>);

#[derive(Default)]
struct Held {
    all: usize,
    strangers: std::collections::HashMap<[u8; 32], usize>,
}

impl Unproved {
    fn held(&self) -> std::sync::MutexGuard<'_, Held> {
        self.0.lock().unwrap_or_else(|held| held.into_inner())
    }

    /// A place for the session `knock` brought, while one is free, for it
    /// and for the stranger that brought it.
    pub(super) fn take(self: &Arc<Self>, knock: Option<Knock>) -> Option<Place> {
        let stranger = knock.as_ref().and_then(|knock| knock.stranger);
        let mut held = self.held();
        let theirs = stranger.map_or(0, |key| held.strangers.get(&key).copied().unwrap_or(0));
        if held.all >= UNPROVED_MOST || theirs >= STRANGER_MOST {
            return None;
        }
        held.all += 1;
        if let Some(key) = stranger {
            *held.strangers.entry(key).or_default() += 1;
        }
        Some(Place {
            unproved: self.clone(),
            knock,
        })
    }
}

/// One session's place among those that proved no key yet: given back as
/// it drops, however the session goes.
pub(super) struct Place {
    unproved: Arc<Unproved>,
    knock: Option<Knock>,
}

impl Place {
    /// Its session asks to be paired, which the engine bounds: it is given
    /// back, and what the connection may send stays bounded, as its
    /// [`Knock`] says.
    pub(super) fn asking(self) -> Option<Knock> {
        self.knock.clone()
    }

    /// `admit` welcomed its session: it is given back, and what the
    /// connection sends is bounded no more here.
    pub(super) fn welcomed(self) {
        if let Some(knock) = &self.knock {
            knock.left.store(UNBOUNDED, Relaxed);
        }
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        let mut held = self.unproved.held();
        held.all -= 1;
        if let Some(key) = self.knock.as_ref().and_then(|knock| knock.stranger)
            && let Some(theirs) = held.strangers.get_mut(&key)
        {
            *theirs -= 1;
            if *theirs == 0 {
                held.strangers.remove(&key);
            }
        }
    }
}
