//! The engine's side of the holder (ADR 0175, decisions 2 and 4): it owns
//! the holder on one connection, starts a program on a terminal there on
//! a connection of its own, and hands back the port's own [`Started`] and
//! [`Pty`], so a module holds a terminal in the holder as it holds one of
//! its own.

use super::wire::{self, Frame, Hello, Kind, Left, Spawn, Spawned, VERSION, Welcome};
use banda_kernel::{KeptTerminal, Program, Pty, PtyControl, PtySize};
use banda_system::Started;
use std::collections::HashMap;
use std::io;
use std::os::unix::process::ExitStatusExt;
use std::path::Path;
use std::pin::Pin;
use std::process::ExitStatus;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::task::{Context, Poll};
use std::time::Duration;
use tokio::io::{AsyncRead, AsyncWrite, BufReader, ReadBuf};
use tokio::net::UnixStream;
use tokio::sync::{mpsc, oneshot};

/// How long a spawn waits for the holder's answer.
const SPAWN_WAITS: Duration = Duration::from_secs(5);

/// The holder, as its owner holds it.
pub struct Holder {
    socket: Arc<Path>,
    /// The build of Banda it runs.
    build: String,
    /// It was told to drain before.
    draining: bool,
    to: mpsc::UnboundedSender<Frame>,
    /// None once the holder is heard no more: it went, or another engine
    /// owns it.
    routes: Arc<Mutex<Option<Routes>>>,
    next: AtomicU32,
    left: Left,
}

impl std::fmt::Debug for Holder {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Holder")
            .field("socket", &self.socket)
            .finish_non_exhaustive()
    }
}

type Routes = HashMap<u32, Route>;

/// Where a terminal's frames go in the engine. What it prints waits for
/// its reader without holding the others back: the holder's own room holds
/// back a program whose engine reads slowly.
struct Route {
    output: Option<mpsc::UnboundedSender<Vec<u8>>>,
    front: Arc<AtomicU32>,
    ended: Option<oneshot::Sender<io::Result<ExitStatus>>>,
}

impl Route {
    fn new() -> (
        Route,
        mpsc::UnboundedReceiver<Vec<u8>>,
        oneshot::Receiver<io::Result<ExitStatus>>,
    ) {
        let (output, reads) = mpsc::unbounded_channel();
        let (ended, waits) = oneshot::channel();
        let route = Route {
            output: Some(output),
            front: Arc::new(AtomicU32::new(0)),
            ended: Some(ended),
        };
        (route, reads, waits)
    }

    /// Its program ended with the wait status `status`.
    fn end(&mut self, status: i32) {
        if let Some(ended) = self.ended.take() {
            let _ = ended.send(Ok(ExitStatus::from_raw(status)));
        }
    }

    /// Whether its program ended and nothing more is printed: then the
    /// holder is told to forget it.
    fn done(&self, terminal: u32, to: &mpsc::UnboundedSender<Frame>) -> bool {
        let done = self.output.is_none() && self.ended.is_none();
        if done {
            let _ = to.send(Frame::new(Kind::Forget, terminal, Vec::new()));
        }
        done
    }
}

fn locked(routes: &Mutex<Option<Routes>>) -> MutexGuard<'_, Option<Routes>> {
    routes
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

impl Holder {
    /// Owns the holder on `socket`, with the terminals it kept from the
    /// last owner.
    pub async fn connect(socket: &Path) -> io::Result<(Holder, Vec<KeptTerminal>)> {
        let stream = UnixStream::connect(socket).await?;
        let (from, mut to) = stream.into_split();
        let mut from = BufReader::new(from);
        let hello = Frame::json(Kind::Hello, 0, &Hello { version: VERSION });
        wire::write(&mut to, &hello).await?;
        let first = wire::read(&mut from).await?.ok_or_else(gone)?;
        if first.kind != Kind::Welcome {
            let why = String::from_utf8_lossy(&first.payload).into_owned();
            return Err(io::Error::other(format!(
                "the holder did not welcome: {why}"
            )));
        }
        let welcome: Welcome = first.read()?;
        let (sender, frames) = mpsc::unbounded_channel();
        let routes = Arc::new(Mutex::new(Some(Routes::new())));
        let mut kept = Vec::new();
        let mut next = 1;
        let socket: Arc<Path> = socket.into();
        for held in welcome.terminals {
            let record = wire::read(&mut from).await?.ok_or_else(gone)?;
            let tail = wire::read(&mut from).await?.ok_or_else(gone)?;
            let (mut route, reads, waits) = Route::new();
            route.front.store(held.front, Ordering::Relaxed);
            if let Some(status) = held.ended {
                route.end(status);
            }
            if held.closed {
                route.output = None;
            }
            let size = PtySize {
                rows: held.rows,
                cols: held.cols,
            };
            let front = route.front.clone();
            let pty = pty_of(held.terminal, reads, &sender, front, &routes, &socket);
            kept.push(KeptTerminal {
                meta: held.meta,
                record: String::from_utf8_lossy(&record.payload).into_owned(),
                size,
                started: Started::held(held.pid, waits),
                pty,
                tail: tail.payload,
                printed: held.printed,
            });
            next = next.max(held.terminal + 1);
            if !route.done(held.terminal, &sender)
                && let Some(routes) = locked(&routes).as_mut()
            {
                routes.insert(held.terminal, route);
            }
        }
        tokio::spawn(wire::write_each(to, frames));
        tokio::spawn(hear(from, routes.clone(), sender.clone()));
        let holder = Holder {
            socket,
            build: welcome.build,
            draining: welcome.draining,
            to: sender,
            routes,
            next: AtomicU32::new(next),
            left: welcome.left,
        };
        Ok((holder, kept))
    }

    /// How the last owner left.
    pub fn left(&self) -> Left {
        self.left
    }

    /// The build of Banda it runs.
    pub fn build(&self) -> &str {
        &self.build
    }

    /// Whether it was told to drain before: it takes no new terminal.
    pub fn draining(&self) -> bool {
        self.draining
    }

    /// Starts `program` on a terminal of `size` in the holder, with `meta`
    /// kept beside it for the next owner. It blocks till the holder
    /// answers, as a fork does: briefly. An error of the kind
    /// `NotConnected` says the holder was never asked: any other may have
    /// started the program.
    pub fn spawn(
        &self,
        program: &Program,
        size: PtySize,
        meta: &str,
    ) -> io::Result<(Started, Pty)> {
        let terminal = self.next.fetch_add(1, Ordering::Relaxed);
        let (route, reads, waits) = Route::new();
        let front = route.front.clone();
        (locked(&self.routes).as_mut())
            .ok_or_else(|| not_there("this engine owns the holder no more"))?
            .insert(terminal, route);
        let asked = Spawn {
            program: whole(program),
            rows: size.rows,
            cols: size.cols,
            meta: meta.to_owned(),
        };
        let answer = ask(&self.socket, &Frame::json(Kind::Spawn, terminal, &asked));
        let spawned = match answer {
            Ok(frame) if frame.kind == Kind::Spawned => frame.read::<Spawned>(),
            Ok(frame) => Err(io::Error::other(
                String::from_utf8_lossy(&frame.payload).into_owned(),
            )),
            Err(error) => Err(error),
        };
        let spawned = spawned.inspect_err(|_| forget(&self.routes, terminal))?;
        front.store(spawned.front, Ordering::Relaxed);
        let pty = pty_of(terminal, reads, &self.to, front, &self.routes, &self.socket);
        Ok((Started::held(spawned.pid, waits), pty))
    }

    /// Quit: tells the holder to end every terminal and itself, and
    /// returns once it heard (ADR 0175, decision 9).
    pub fn end(&self) -> io::Result<()> {
        self.heard(Kind::End, "end")
    }

    /// Tells the holder this engine stops on purpose, and returns once it
    /// heard: the next engine meets [`Left::Handover`], and each terminal
    /// as it was. One gone has nothing to hear.
    pub fn handover(&self) -> io::Result<()> {
        self.heard(Kind::Handover, "handover")
    }

    /// Tells the holder `kind`, and returns once it heard. One that
    /// listens no more, as one that drained and ended, has nothing to
    /// hear. It is asked, not judged by its owner's stream: one alive
    /// whose stream broke still hears.
    fn heard(&self, kind: Kind, what: &str) -> io::Result<()> {
        match told(&self.socket, Frame::new(kind, 0, Vec::new()), what) {
            Err(error) if error.kind() == io::ErrorKind::NotConnected => Ok(()),
            told => told,
        }
    }

    /// Tells the holder to take no new terminal and end once its last one
    /// has (ADR 0175, decision 7): its terminals go on.
    pub fn drain(&self) {
        let _ = self.to.send(Frame::new(Kind::Drain, 0, Vec::new()));
    }
}

fn forget(routes: &Mutex<Option<Routes>>, terminal: u32) {
    if let Some(routes) = locked(routes).as_mut() {
        routes.remove(&terminal);
    }
}

/// `program` with all it starts with said: the engine's own environment
/// under what it adds and without what it takes away, and the engine's
/// folder where it names none. The holder starts it in nothing of its own.
fn whole(program: &Program) -> Program {
    let mut whole = program.clone();
    for (name, value) in std::env::vars_os() {
        let (Ok(name), Ok(value)) = (name.into_string(), value.into_string()) else {
            continue;
        };
        if !whole.unset.contains(&name) {
            whole.env.entry(name).or_insert(value);
        }
    }
    whole.unset.clear();
    if whole.cwd.is_none() {
        whole.cwd = std::env::current_dir().ok();
    }
    whole
}

/// The holder was never asked.
fn not_there(why: &str) -> io::Error {
    io::Error::new(io::ErrorKind::NotConnected, why.to_owned())
}

fn gone() -> io::Error {
    io::Error::new(io::ErrorKind::UnexpectedEof, "the holder went")
}

/// Tells the holder `frame` on a connection of its own, and returns once
/// it heard: it answers with the same kind.
fn told(socket: &Path, frame: Frame, what: &str) -> io::Result<()> {
    match ask(socket, &frame)?.kind {
        kind if kind == frame.kind => Ok(()),
        _ => Err(io::Error::other(format!(
            "the holder did not hear the {what}"
        ))),
    }
}

/// Asks the holder on a connection of its own, and waits for its answer.
fn ask(socket: &Path, frame: &Frame) -> io::Result<Frame> {
    let mut stream = std::os::unix::net::UnixStream::connect(socket)
        .map_err(|error| not_there(&format!("the holder does not listen: {error}")))?;
    stream.set_read_timeout(Some(SPAWN_WAITS))?;
    wire::write_now(&mut stream, frame)?;
    wire::read_now(&mut stream)
}

fn pty_of(
    terminal: u32,
    reads: mpsc::UnboundedReceiver<Vec<u8>>,
    to: &mpsc::UnboundedSender<Frame>,
    front: Arc<AtomicU32>,
    routes: &Arc<Mutex<Option<Routes>>>,
    socket: &Arc<Path>,
) -> Pty {
    Pty {
        output: Box::new(Output {
            reads,
            piece: Vec::new(),
            at: 0,
            terminal,
            to: to.clone(),
            routes: routes.clone(),
        }),
        input: Box::new(Input {
            terminal,
            to: to.clone(),
        }),
        control: Arc::new(Control {
            terminal,
            to: to.clone(),
            front,
            socket: socket.clone(),
        }),
    }
}

/// Hands each frame the holder sends to its terminal's route, till the
/// holder goes or another engine owns it: then every terminal reads its
/// end, and its wait says the holder went.
async fn hear(
    mut from: impl tokio::io::AsyncRead + Unpin,
    routes: Arc<Mutex<Option<Routes>>>,
    to: mpsc::UnboundedSender<Frame>,
) {
    while let Ok(Some(frame)) = wire::read(&mut from).await {
        let terminal = frame.terminal;
        match frame.kind {
            Kind::Output => {
                if let Some(output) = (locked(&routes).as_ref())
                    .and_then(|routes| routes.get(&terminal)?.output.as_ref())
                {
                    let _ = output.send(frame.payload);
                }
            }
            Kind::Front => {
                if let (Some(route), Ok(front)) = (
                    locked(&routes)
                        .as_ref()
                        .and_then(|routes| routes.get(&terminal)),
                    <[u8; 4]>::try_from(&frame.payload[..]),
                ) {
                    route
                        .front
                        .store(u32::from_le_bytes(front), Ordering::Relaxed);
                }
            }
            Kind::Exited | Kind::Closed => {
                let mut routes = locked(&routes);
                let Some(routes) = routes.as_mut() else {
                    continue;
                };
                let Some(route) = routes.get_mut(&terminal) else {
                    continue;
                };
                if frame.kind == Kind::Closed {
                    route.output = None;
                } else if let Ok(status) = <[u8; 4]>::try_from(&frame.payload[..]) {
                    route.end(i32::from_le_bytes(status));
                }
                if route.done(terminal, &to) {
                    routes.remove(&terminal);
                }
            }
            Kind::Bye => break,
            _ => {}
        }
    }
    *locked(&routes) = None;
}

/// What a terminal in the holder prints, as the engine reads it.
struct Output {
    reads: mpsc::UnboundedReceiver<Vec<u8>>,
    piece: Vec<u8>,
    at: usize,
    terminal: u32,
    to: mpsc::UnboundedSender<Frame>,
    routes: Arc<Mutex<Option<Routes>>>,
}

/// The engine reads it no more: nothing more it prints goes anywhere. Once
/// its program's end is known too, the holder forgets it and closes its
/// PTY, as the engine's own closes once let go of; until then its end
/// still comes, as a program read to its last byte ends a moment after.
impl Drop for Output {
    fn drop(&mut self) {
        let mut routes = locked(&self.routes);
        let Some(routes) = routes.as_mut() else {
            return;
        };
        let Some(route) = routes.get_mut(&self.terminal) else {
            return;
        };
        route.output = None;
        if route.done(self.terminal, &self.to) {
            routes.remove(&self.terminal);
        }
    }
}

impl AsyncRead for Output {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        if self.at == self.piece.len() {
            match self.reads.poll_recv(cx) {
                Poll::Ready(Some(piece)) => {
                    self.piece = piece;
                    self.at = 0;
                }
                Poll::Ready(None) => return Poll::Ready(Ok(())),
                Poll::Pending => return Poll::Pending,
            }
        }
        let this = &mut *self;
        let some = (this.piece.len() - this.at).min(buf.remaining());
        buf.put_slice(&this.piece[this.at..this.at + some]);
        this.at += some;
        Poll::Ready(Ok(()))
    }
}

/// What is typed to a terminal in the holder.
struct Input {
    terminal: u32,
    to: mpsc::UnboundedSender<Frame>,
}

impl AsyncWrite for Input {
    fn poll_write(
        self: Pin<&mut Self>,
        _: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<io::Result<usize>> {
        let frame = Frame::new(Kind::Input, self.terminal, buf.to_vec());
        Poll::Ready(match self.to.send(frame) {
            Ok(()) => Ok(buf.len()),
            Err(_) => Err(io::Error::new(io::ErrorKind::BrokenPipe, "the holder went")),
        })
    }

    fn poll_flush(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<io::Result<()>> {
        Poll::Ready(Ok(()))
    }

    fn poll_shutdown(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<io::Result<()>> {
        Poll::Ready(Ok(()))
    }
}

/// A terminal in the holder itself: its size goes there, and what runs in
/// front is as the holder last said.
struct Control {
    terminal: u32,
    to: mpsc::UnboundedSender<Frame>,
    front: Arc<AtomicU32>,
    socket: Arc<Path>,
}

impl PtyControl for Control {
    fn outlives(&self) -> bool {
        true
    }

    fn resize(&self, size: PtySize) -> io::Result<()> {
        let mut payload = size.rows.to_le_bytes().to_vec();
        payload.extend(size.cols.to_le_bytes());
        (self
            .to
            .send(Frame::new(Kind::Resize, self.terminal, payload)))
        .map_err(|_| io::Error::new(io::ErrorKind::BrokenPipe, "the holder went"))
    }

    fn front(&self) -> Option<u32> {
        Some(self.front.load(Ordering::Relaxed)).filter(|front| *front != 0)
    }

    /// Asked on a connection of its own, and returns once the holder
    /// heard: before the engine hands over ([`Holder::handover`]).
    fn keep(&self, record: &str) -> io::Result<()> {
        let keep = Frame::new(Kind::Keep, self.terminal, record.as_bytes().to_vec());
        told(&self.socket, keep, "record")
    }
}
