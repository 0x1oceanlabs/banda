//! The holder itself (ADR 0175, decision 1): it starts a program on a
//! terminal as its owner asks, pumps its bytes, resizes it, keeps its
//! tail and waits for its end. It parses nothing and decides nothing.

use super::TAIL;
use super::wire::{self, Frame, Held, Hello, Kind, Left, Spawn, Spawned, VERSION, Welcome};
use banda_kernel::{Pty, PtyControl, PtySize};
use banda_system::Started;
use std::collections::{HashMap, VecDeque};
use std::io;
use std::os::unix::process::ExitStatusExt;
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt, BufReader};
use tokio::net::{UnixListener, UnixStream};
use tokio::sync::{Notify, OwnedSemaphorePermit, Semaphore, mpsc, oneshot};

/// How many bytes of output may wait for an owner who reads slowly before
/// a program's next output waits too, as it would on its own terminal.
const ROOM: usize = 4 << 20;

/// How often it looks whether its socket is still there.
const LOOKS_EVERY: std::time::Duration = std::time::Duration::from_secs(5);

/// How long a terminal's program is given to end once it is asked to, as
/// the holder itself ends.
const GRACE: std::time::Duration = std::time::Duration::from_secs(2);

/// When a terminal is looked at again after it printed, for what runs in
/// front since: a shell prints its line's end before it starts the
/// program, and the engine asks a quarter of a second and a second after
/// (the terminal App's own looks).
const LOOKS_AFTER: [std::time::Duration; 2] = [
    std::time::Duration::from_millis(100),
    std::time::Duration::from_millis(800),
];

/// How long a holder whose engine went, as it restarted, stopped or
/// crashed, waits for the next one: then it ends, and its terminals hang
/// up.
const WAITS_FOR_NEXT: std::time::Duration = std::time::Duration::from_secs(5 * 60);

/// How much a terminal's reader takes at once.
const CHUNK: usize = 16 << 10;

/// Holds terminals for the owner who says hello on `socket`, and for the
/// next once it went, until it is told to end (Quit), no next came in
/// [`WAITS_FOR_NEXT`], or it holds none and is told to drain or has no
/// owner: then what is left hangs up. It says it runs Banda's `build`.
pub async fn serve(socket: &Path, build: &str) -> io::Result<()> {
    let listener = listen(socket)?;
    let holder = Arc::new(Holder {
        build: build.to_owned(),
        ..Holder::default()
    });
    let mut looks = tokio::time::interval(LOOKS_EVERY);
    loop {
        tokio::select! {
            // Its socket taken away, as a test's or a trial's folder is: no
            // engine finds it again, so it ends, and its terminals hang up.
            _ = looks.tick() => {
                if !socket.exists() {
                    holder.end().await;
                    return Ok(());
                }
            }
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
                    holder.end().await;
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
    /// The build of Banda it runs.
    build: String,
}

#[derive(Default)]
struct State {
    terminals: HashMap<u32, Terminal>,
    owner: Option<Owner>,
    left: Option<Left>,
    draining: bool,
    /// Its owner said to end: its terminals hang up now.
    ending: bool,
    /// Since when it has had no owner.
    alone: Option<tokio::time::Instant>,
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

impl Terminal {
    /// The engine holds it no more: its PTY closes, and with `stop` its
    /// program is stopped too.
    fn let_go(self, stop: bool) {
        for pump in &self.pumps {
            pump.abort();
        }
        if stop {
            let _ = self.stop.send(());
        }
    }
}

struct Terminal {
    pid: u32,
    /// What its engine started it with, for every engine after.
    meta: String,
    /// What the last engine left with it as it handed over, for the next
    /// one alone.
    record: String,
    size: PtySize,
    typed: mpsc::UnboundedSender<Vec<u8>>,
    control: Arc<dyn PtyControl>,
    /// Its reader and its writer, which hold its PTY open: stopped once
    /// the engine let go of it, so the PTY closes.
    pumps: [tokio::task::AbortHandle; 2],
    /// Stops its program, and what waits for it to end.
    stop: oneshot::Sender<()>,
    reaping: tokio::task::JoinHandle<()>,
    tail: VecDeque<u8>,
    /// How many bytes it printed in all: its tail is the last of them.
    printed: u64,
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

    /// Whether it ends: told to by its owner, or it holds nothing and
    /// nothing will come, told to drain or left by its owner. An owner
    /// that went with no word, as a crash, leaves its terminals for the
    /// next (ADR 0175, decision 6).
    fn done(&self) -> bool {
        let state = self.state();
        state.ending || state.terminals.is_empty() && (state.draining || state.owner.is_none())
    }

    /// Reads what a connection asks first: a hello, or a spawn.
    async fn meet(self: Arc<Self>, mut stream: UnixStream) {
        let Ok(Some(first)) = wire::read(&mut stream).await else {
            return;
        };
        match first.kind {
            Kind::Hello => self.own(stream, first).await,
            // Each said on a connection of its own, and answered, so the
            // engine knows it was heard before it ends; heard only while
            // an engine owns the holder. One that drains hands over too:
            // its terminals go on.
            Kind::Handover => {
                let heard = {
                    let mut state = self.state();
                    let heard = state.owner.is_some();
                    if heard {
                        state.left = Some(Left::Handover);
                    }
                    heard
                };
                if heard {
                    let answer = Frame::new(Kind::Handover, 0, Vec::new());
                    let _ = wire::write(&mut stream, &answer).await;
                }
            }
            // Quit: every terminal hangs up, and the holder ends.
            Kind::End => {
                self.state().ending = true;
                let answer = Frame::new(Kind::End, 0, Vec::new());
                let _ = wire::write(&mut stream, &answer).await;
                self.idle.notify_one();
            }
            Kind::Keep => {
                let heard = {
                    let mut state = self.state();
                    let owned = state.owner.is_some();
                    let record = String::from_utf8(first.payload).ok();
                    match (state.terminals.get_mut(&first.terminal), record) {
                        (Some(it), Some(record)) if owned => {
                            it.record = record;
                            true
                        }
                        _ => false,
                    }
                };
                if heard {
                    let answer = Frame::new(Kind::Keep, first.terminal, Vec::new());
                    let _ = wire::write(&mut stream, &answer).await;
                }
            }
            Kind::Spawn => {
                let answer = self.spawn(&first).unwrap_or_else(|error| {
                    Frame::new(
                        Kind::Refused,
                        first.terminal,
                        error.to_string().into_bytes(),
                    )
                });
                // An engine that asked and went is not there to hold it.
                if wire::write(&mut stream, &answer).await.is_err() {
                    let gone = self.state().terminals.remove(&first.terminal);
                    if let Some(gone) = gone {
                        gone.let_go(true);
                    }
                    self.idle.notify_one();
                }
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
            state.alone = None;
            welcome(&mut state, &self.build, left, &owner);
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
            let since = tokio::time::Instant::now();
            state.alone = Some(since);
            tokio::spawn(self.clone().wait_for_next(since));
        }
        drop(state);
        self.idle.notify_one();
    }

    /// Ends once it has had no owner since `since` for [`WAITS_FOR_NEXT`]:
    /// an engine that is not coming back.
    async fn wait_for_next(self: Arc<Self>, since: tokio::time::Instant) {
        tokio::time::sleep(WAITS_FOR_NEXT).await;
        let mut state = self.state();
        if state.alone == Some(since) {
            state.ending = true;
            drop(state);
            self.idle.notify_one();
        }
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
            // An engine that handed over lets go of nothing as it ends.
            Kind::Forget if state.left == Some(Left::Handover) => {}
            Kind::Forget => {
                if let Some(gone) = state.terminals.remove(&terminal) {
                    drop(state);
                    gone.let_go(false);
                    self.idle.notify_one();
                }
            }
            Kind::Drain => {
                state.draining = true;
                drop(state);
                self.idle.notify_one();
            }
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
        let (started, pty) = crate::pty::start_bare(&asked.program, size)?;
        let pid = started.id().unwrap_or_default();
        let Pty {
            output,
            input,
            control,
        } = pty;
        let (typed, typing) = mpsc::unbounded_channel();
        let front = control.front().unwrap_or_default();
        let (stop, stopped) = oneshot::channel();
        // The lock is held till it is in the table: its tasks find it.
        let mut state = self.state();
        let pumps = [
            tokio::spawn(type_into(input, typing)).abort_handle(),
            tokio::spawn(self.clone().pump(terminal, output)).abort_handle(),
        ];
        let reaping = tokio::spawn(self.clone().reap(terminal, started, stopped));
        state.terminals.insert(
            terminal,
            Terminal {
                pid,
                meta: asked.meta,
                record: String::new(),
                size,
                typed,
                control,
                tail: VecDeque::new(),
                printed: 0,
                front,
                ended: None,
                closed: false,
                pumps,
                stop,
                reaping,
            },
        );
        drop(state);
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
        let mut printed = tokio::time::Instant::now();
        let mut looks = LOOKS_AFTER.iter();
        let mut next = looks.next();
        loop {
            let look = async {
                match next {
                    Some(after) => tokio::time::sleep_until(printed + *after).await,
                    None => std::future::pending().await,
                }
            };
            let read = tokio::select! {
                read = output.read(&mut chunk) => read,
                () = look => {
                    self.look(terminal);
                    next = looks.next();
                    continue;
                }
            };
            let read = match read {
                Ok(0) | Err(_) => break,
                Ok(read) => read,
            };
            printed = tokio::time::Instant::now();
            looks = LOOKS_AFTER.iter();
            next = looks.next();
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
            it.printed += bytes.len() as u64;
            let over = it.tail.len().saturating_sub(TAIL);
            it.tail.drain(..over);
            if let Some(owner) = owner {
                // Room taken of an owner gone is given back to it alone.
                let room = permit
                    .filter(|(taken, _)| owner.is(&taken.room))
                    .map(|(_, permit)| permit);
                let frame = Frame::new(Kind::Output, terminal, bytes);
                let _ = owner.to.send(Out { frame, _room: room });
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

    /// Says what runs in front on `terminal` now, where it changed.
    fn look(&self, terminal: u32) {
        let mut state = self.state();
        let owner = state.owner.clone();
        let Some(it) = state.terminals.get_mut(&terminal) else {
            return;
        };
        let front = it.control.front().unwrap_or_default();
        if std::mem::replace(&mut it.front, front) != front
            && let Some(owner) = owner
        {
            owner.send(Frame::new(
                Kind::Front,
                terminal,
                front.to_le_bytes().to_vec(),
            ));
        }
    }

    /// Asks every terminal's program to stop, and waits till each ended:
    /// the holder ends, and what ignores a hangup does not outlive it.
    async fn end(&self) {
        let terminals = std::mem::take(&mut self.state().terminals);
        let reaping: Vec<_> = (terminals.into_values())
            .map(|it| {
                let _ = it.stop.send(());
                it.reaping
            })
            .collect();
        for reaping in reaping {
            let _ = reaping.await;
        }
    }

    /// Waits for `terminal`'s program to end, and tells the owner how;
    /// stops it first once `stopped` says so.
    async fn reap(
        self: Arc<Self>,
        terminal: u32,
        mut started: Started,
        mut stopped: oneshot::Receiver<()>,
    ) {
        let ended = tokio::select! {
            ended = started.wait() => ended,
            asked = &mut stopped => match asked {
                Ok(()) => started.stop(GRACE).await,
                // Let go of, not stopped: its engine stops it itself.
                Err(_) => started.wait().await,
            },
        };
        let status = match ended {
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
fn welcome(state: &mut State, build: &str, left: Left, owner: &Owner) {
    let mut terminals: Vec<_> = state.terminals.iter_mut().collect();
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
            printed: it.printed,
        })
        .collect();
    let welcome = Welcome {
        version: VERSION,
        build: build.to_owned(),
        draining: state.draining,
        left,
        terminals: held,
    };
    owner.send(Frame::json(Kind::Welcome, 0, &welcome));
    // What the last engine left is for the next one alone.
    for (terminal, it) in terminals {
        let record = std::mem::take(&mut it.record).into_bytes();
        owner.send(Frame::new(Kind::Record, *terminal, record));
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
