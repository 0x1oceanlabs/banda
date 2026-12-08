//! The holder itself (ADR 0175, decision 1): it starts a program on a
//! terminal as its owner asks, pumps its bytes, resizes it, keeps its
//! tail and waits for its end. It parses nothing and decides nothing.

use super::TAIL;
use super::wire::{self, Frame, Held, Hello, Kind, Left, Spawn, Spawned, VERSION, Welcome};
use banda_kernel::{Pty, PtyControl, PtySize, Started};
use std::collections::{HashMap, VecDeque};
use std::io;
use std::os::unix::process::ExitStatusExt;
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt, BufReader};
use tokio::net::{UnixListener, UnixStream};
use tokio::sync::{Notify, OwnedSemaphorePermit, Semaphore, mpsc};

/// How many bytes of output may wait for an owner who reads slowly before
/// a program's next output waits too, as it would on its own terminal.
const ROOM: usize = 4 << 20;

/// How much a terminal's reader takes at once.
const CHUNK: usize = 16 << 10;

/// Holds terminals for the owner who says hello on `socket`, until it is
/// told to drain and holds none, or its owner went and it holds none.
pub async fn serve(socket: &Path) -> io::Result<()> {
    let listener = listen(socket)?;
    let holder = Arc::new(Holder::default());
    loop {
        tokio::select! {
            accepted = listener.accept() => match accepted {
                Ok((stream, _)) => {
                    tokio::spawn(holder.clone().meet(stream));
                }
                // Out of files a moment, or a caller that went: its
                // terminals live on, and the next caller is heard.
                Err(_) => tokio::time::sleep(std::time::Duration::from_millis(100)).await,
            },
            () = holder.idle.notified() => {
                if holder.done() {
                    let _ = std::fs::remove_file(socket);
                    return Ok(());
                }
            }
        }
    }
}

/// The socket at `path`, for this user alone: one left by a holder that
/// went is taken over, and one another holder listens on refused.
fn listen(path: &Path) -> io::Result<UnixListener> {
    if std::os::unix::net::UnixStream::connect(path).is_ok() {
        return Err(io::Error::new(
            io::ErrorKind::AddrInUse,
            format!("a holder listens on {} already", path.display()),
        ));
    }
    let _ = std::fs::remove_file(path);
    let listener = UnixListener::bind(path)?;
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))?;
    Ok(listener)
}

#[derive(Default)]
struct Holder {
    state: Mutex<State>,
    /// Told as a terminal goes or the owner does: the holder may be done.
    idle: Notify,
}

#[derive(Default)]
struct State {
    terminals: HashMap<u32, Terminal>,
    owner: Option<Owner>,
    left: Option<Left>,
    draining: bool,
}

/// The engine that owns the holder now, by what goes to it; one owner is
/// told from another by its room.
#[derive(Clone)]
struct Owner {
    to: mpsc::UnboundedSender<Out>,
    /// The bytes of output it may still be sent before a reader waits;
    /// closed once it owns the holder no more, so no reader waits on it.
    room: Arc<Semaphore>,
}

/// A frame on its way to the owner, with the room its output took, given
/// back once it is written.
struct Out {
    frame: Frame,
    _room: Option<OwnedSemaphorePermit>,
}

impl Owner {
    fn send(&self, frame: Frame) {
        let _ = self.to.send(Out { frame, _room: None });
    }

    fn is(&self, room: &Arc<Semaphore>) -> bool {
        Arc::ptr_eq(&self.room, room)
    }
}

impl AsRef<Frame> for Out {
    fn as_ref(&self) -> &Frame {
        &self.frame
    }
}

struct Terminal {
    pid: u32,
    meta: String,
    size: PtySize,
    typed: mpsc::UnboundedSender<Vec<u8>>,
    control: Arc<dyn PtyControl>,
    tail: VecDeque<u8>,
    front: u32,
    ended: Option<i32>,
    closed: bool,
}

impl Holder {
    fn state(&self) -> MutexGuard<'_, State> {
        self.state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Whether it holds nothing and nothing will come: told to drain, or
    /// left by its owner.
    fn done(&self) -> bool {
        let state = self.state();
        state.terminals.is_empty() && (state.draining || state.owner.is_none())
    }

    /// Reads what a connection asks first: a hello, or a spawn.
    async fn meet(self: Arc<Self>, mut stream: UnixStream) {
        let Ok(Some(first)) = wire::read(&mut stream).await else {
            return;
        };
        match first.kind {
            Kind::Hello => self.own(stream, first).await,
            Kind::Spawn => {
                let answer = self.spawn(&first).unwrap_or_else(|error| {
                    Frame::new(
                        Kind::Refused,
                        first.terminal,
                        error.to_string().into_bytes(),
                    )
                });
                let _ = wire::write(&mut stream, &answer).await;
            }
            _ => {}
        }
    }

    /// Serves `stream` as the owner, the newest hello's: the last one is
    /// told it owns the holder no more.
    async fn own(self: Arc<Self>, stream: UnixStream, hello: Frame) {
        let (from, mut to) = stream.into_split();
        let mut from = BufReader::new(from);
        match hello.read::<Hello>() {
            Ok(hello) if hello.version == VERSION => {}
            _ => {
                let why = format!("this holder speaks version {VERSION}");
                let _ = wire::write(&mut to, &Frame::new(Kind::Bye, 0, why.into_bytes())).await;
                return;
            }
        }
        let (sender, frames) = mpsc::unbounded_channel();
        let room = Arc::new(Semaphore::new(ROOM));
        {
            let mut state = self.state();
            let owner = Owner {
                to: sender,
                room: room.clone(),
            };
            if let Some(last) = state.owner.replace(owner.clone()) {
                let why = b"another engine owns this holder now".to_vec();
                last.send(Frame::new(Kind::Bye, 0, why));
                last.room.close();
            }
            let left = state.left.replace(Left::Crash).unwrap_or(Left::None);
            welcome(&state, left, &owner);
        }
        let writing = tokio::spawn(wire::write_each(to, frames));
        while let Ok(Some(frame)) = wire::read(&mut from).await {
            if !self.heard(&room, frame) {
                break;
            }
        }
        writing.abort();
        room.close();
        let mut state = self.state();
        if state.owner.as_ref().is_some_and(|owner| owner.is(&room)) {
            state.owner = None;
        }
        drop(state);
        self.idle.notify_one();
    }

    /// Does what the owner of `room` said; false once it should be heard
    /// no more.
    fn heard(&self, room: &Arc<Semaphore>, frame: Frame) -> bool {
        let mut state = self.state();
        if state.owner.as_ref().is_none_or(|owner| !owner.is(room)) {
            return false;
        }
        let terminal = frame.terminal;
        match frame.kind {
            Kind::Input => {
                if let Some(it) = state.terminals.get(&terminal) {
                    let _ = it.typed.send(frame.payload);
                }
            }
            Kind::Resize => {
                if let (Some(it), &[r0, r1, c0, c1]) =
                    (state.terminals.get_mut(&terminal), &frame.payload[..])
                {
                    let size = PtySize {
                        rows: u16::from_le_bytes([r0, r1]),
                        cols: u16::from_le_bytes([c0, c1]),
                    };
                    if it.control.resize(size).is_ok() {
                        it.size = size;
                    }
                }
            }
            Kind::Forget => {
                if state.terminals.remove(&terminal).is_some() {
                    drop(state);
                    self.idle.notify_one();
                }
            }
            Kind::Drain => {
                state.draining = true;
                drop(state);
                self.idle.notify_one();
            }
            Kind::Handover => state.left = Some(Left::Handover),
            _ => {}
        }
        true
    }

    /// Starts what `frame` asks on a terminal of its own; its answer.
    fn spawn(self: &Arc<Self>, frame: &Frame) -> io::Result<Frame> {
        let asked: Spawn = frame.read()?;
        let terminal = frame.terminal;
        {
            let state = self.state();
            if state.draining {
                return Err(io::Error::other("this holder takes no new terminal"));
            }
            if state.terminals.contains_key(&terminal) {
                return Err(io::Error::other(format!(
                    "terminal {terminal} is held already"
                )));
            }
        }
        let size = PtySize {
            rows: asked.rows,
            cols: asked.cols,
        };
        let (started, pty) = crate::pty::start(&asked.program, size)?;
        let pid = started.id().unwrap_or_default();
        let Pty {
            output,
            input,
            control,
        } = pty;
        let (typed, typing) = mpsc::unbounded_channel();
        let front = control.front().unwrap_or_default();
        self.state().terminals.insert(
            terminal,
            Terminal {
                pid,
                meta: asked.meta,
                size,
                typed,
                control,
                tail: VecDeque::new(),
                front,
                ended: None,
                closed: false,
            },
        );
        tokio::spawn(type_into(input, typing));
        tokio::spawn(self.clone().pump(terminal, output));
        tokio::spawn(self.clone().reap(terminal, started));
        Ok(Frame::json(
            Kind::Spawned,
            terminal,
            &Spawned { pid, front },
        ))
    }

    /// Reads what `terminal` prints into its tail and on to the owner,
    /// till nothing more comes.
    async fn pump(self: Arc<Self>, terminal: u32, mut output: Box<dyn AsyncRead + Send + Unpin>) {
        let mut chunk = vec![0; CHUNK];
        loop {
            let read = match output.read(&mut chunk).await {
                Ok(0) | Err(_) => break,
                Ok(read) => read,
            };
            let bytes = chunk[..read].to_vec();
            // Room first, outside the lock: a slow owner holds the program
            // back, as its own terminal would.
            let room = self.state().owner.clone();
            let permit = match room {
                Some(owner) => (owner.room.clone().acquire_many_owned(read as u32).await)
                    .ok()
                    .map(|permit| (owner, permit)),
                None => None,
            };
            let mut state = self.state();
            let owner = state.owner.clone();
            let Some(it) = state.terminals.get_mut(&terminal) else {
                return;
            };
            it.tail.extend(&bytes);
            let over = it.tail.len().saturating_sub(TAIL);
            it.tail.drain(..over);
            let front = it.control.front().unwrap_or_default();
            let moved = std::mem::replace(&mut it.front, front) != front;
            if let Some(owner) = owner {
                // Room taken of an owner gone is given back to it alone.
                let room = permit
                    .filter(|(taken, _)| owner.is(&taken.room))
                    .map(|(_, permit)| permit);
                let frame = Frame::new(Kind::Output, terminal, bytes);
                let _ = owner.to.send(Out { frame, _room: room });
                if moved {
                    owner.send(Frame::new(
                        Kind::Front,
                        terminal,
                        front.to_le_bytes().to_vec(),
                    ));
                }
            }
        }
        let mut state = self.state();
        if let Some(it) = state.terminals.get_mut(&terminal) {
            it.closed = true;
        }
        if let Some(owner) = &state.owner {
            owner.send(Frame::new(Kind::Closed, terminal, Vec::new()));
        }
    }

    /// Waits for `terminal`'s program to end, and tells the owner how.
    async fn reap(self: Arc<Self>, terminal: u32, mut started: Started) {
        let status = match started.wait().await {
            Ok(status) => status.into_raw(),
            Err(_) => return,
        };
        let mut state = self.state();
        if let Some(it) = state.terminals.get_mut(&terminal) {
            it.ended = Some(status);
        }
        if let Some(owner) = &state.owner {
            owner.send(Frame::new(
                Kind::Exited,
                terminal,
                status.to_le_bytes().to_vec(),
            ));
        }
    }
}

/// Tells a new `owner` how the last one `left` and what the holder holds,
/// with each terminal's tail.
fn welcome(state: &State, left: Left, owner: &Owner) {
    let mut terminals: Vec<_> = state.terminals.iter().collect();
    terminals.sort_by_key(|(terminal, _)| **terminal);
    let held = terminals
        .iter()
        .map(|(terminal, it)| Held {
            terminal: **terminal,
            pid: it.pid,
            meta: it.meta.clone(),
            rows: it.size.rows,
            cols: it.size.cols,
            ended: it.ended,
            closed: it.closed,
            front: it.front,
        })
        .collect();
    let welcome = Welcome {
        version: VERSION,
        left,
        terminals: held,
    };
    owner.send(Frame::json(Kind::Welcome, 0, &welcome));
    for (terminal, it) in terminals {
        let (first, then) = it.tail.as_slices();
        let tail = [first, then].concat();
        owner.send(Frame::new(Kind::Tail, *terminal, tail));
    }
}

/// Types what comes for a terminal into it, in order.
async fn type_into(
    mut input: Box<dyn AsyncWrite + Send + Unpin>,
    mut typing: mpsc::UnboundedReceiver<Vec<u8>>,
) {
    while let Some(bytes) = typing.recv().await {
        if input.write_all(&bytes).await.is_err() {
            return;
        }
    }
}
