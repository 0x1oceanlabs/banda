//! The one link of a process, as the phone's frame holds it: started once
//! with the device's secret, its sockets told by the numbers the frame
//! gave them, and what they hear handed to one listener. The glue that
//! carries these calls to another language (`platform/link/ffi`) adds
//! nothing to them.
//!
//! [`start`] may be called again in one process, as a reload of the
//! frame's JavaScript does: the second replaces the first, whose sockets
//! and threads go.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use tokio::runtime::{Builder, Handle, Runtime};
use tokio::sync::{mpsc, oneshot};

use crate::{Heard, Link, LinkError, Socket, failed};

/// The frame's listener for what its sockets hear. `socket` is the number
/// it gave [`open`].
pub trait Hears: Send + Sync {
    fn on_open(&self, socket: u64, road: String);
    fn on_text(&self, socket: u64, text: String);
    fn on_closed(&self, socket: u64, why: String);
}

/// Dropping an unfinished dial cancels it, including a temporary
/// invitation endpoint that the device's pool cannot close.
enum Active {
    Dialling(oneshot::Sender<()>),
    Open(Socket),
}
type Sockets = Arc<Mutex<HashMap<u64, Active>>>;

impl Active {
    fn close(self) {
        match self {
            Self::Dialling(stop) => {
                let _ = stop.send(());
            }
            Self::Open(socket) => socket.close(),
        }
    }
}

struct Started {
    link: Arc<Link>,
    runtime: Runtime,
    hears: Arc<dyn Hears>,
    sockets: Sockets,
}

impl Started {
    // Includes temporary invitation endpoints outside the device pool.
    fn close_sockets(&self) {
        for (_, socket) in self.sockets.lock().unwrap().drain() {
            socket.close();
        }
    }
}

static STARTED: Mutex<Option<Started>> = Mutex::new(None);

fn started() -> MutexGuard<'static, Option<Started>> {
    STARTED
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Starts the link of the device whose secret is `seed` (32 bytes, which
/// the frame keeps in the Keychain or under the Keystore) at `origin`, or
/// starts it again. Answers the device's public key, base64url.
pub fn start(seed: Vec<u8>, origin: String, hears: Arc<dyn Hears>) -> Result<String, LinkError> {
    let seed: [u8; 32] = seed
        .try_into()
        .map_err(|_| failed("not a seed of 32 bytes"))?;
    let link = Arc::new(Link::new(&seed, origin)?);
    let runtime = Builder::new_multi_thread()
        .worker_threads(2)
        .thread_name("banda-link")
        .enable_all()
        .build()
        .map_err(failed)?;
    let key = link.public_key();
    let before = started().replace(Started {
        link,
        runtime,
        hears,
        sockets: Sockets::default(),
    });
    // Outside the lock: a listener of the old one may be inside a call of
    // this library.
    // And on a thread of its own: closing the old one waits on the network,
    // and the caller is the frame's own thread.
    if let Some(before) = before {
        std::thread::spawn(move || {
            before.close_sockets();
            paused(&before.link, before.runtime.handle());
            before.runtime.shutdown_timeout(Duration::from_secs(5));
        });
    }
    Ok(key)
}

/// Opens the socket `socket` to the door of the machine at `address`. It
/// answers at once: the listener is told when it is open, each frame, and
/// its end, which is also how a dial that failed is told.
pub fn open(socket: u64, address: String, invitation: Option<String>) -> Result<(), LinkError> {
    let guard = started();
    let started = guard.as_ref().ok_or(LinkError::NotStarted)?;
    let (link, hears) = (started.link.clone(), started.hears.clone());
    let sockets = started.sockets.clone();
    let (stop, stopped) = oneshot::channel();
    sockets
        .lock()
        .unwrap()
        .insert(socket, Active::Dialling(stop));
    started.runtime.spawn(async move {
        let (says, mut heard) = mpsc::channel(64);
        let result = tokio::select! {
            biased;
            _ = stopped => Err(failed("closed here")),
            result = link.open_with(&address, invitation.as_deref(), says) => result,
        };
        drop(invitation);
        match result {
            Ok(opened) => {
                let mut slots = sockets.lock().unwrap();
                let Some(kept) = slots.get_mut(&socket) else {
                    // Pause or Cancel won after the dial. Discard its
                    // queued frames and notify outside the lock.
                    drop(slots);
                    opened.close();
                    return hears.on_closed(socket, "closed here".to_owned());
                };
                *kept = Active::Open(opened);
            }
            Err(error) => {
                sockets.lock().unwrap().remove(&socket);
                return hears.on_closed(socket, error.to_string());
            }
        }
        while let Some(said) = heard.recv().await {
            match said {
                Heard::Open { road } => hears.on_open(socket, road),
                Heard::Text(text) => hears.on_text(socket, text),
                Heard::Closed(why) => {
                    sockets.lock().unwrap().remove(&socket);
                    return hears.on_closed(socket, why);
                }
            }
        }
    });
    Ok(())
}

/// Sends one text frame on `socket`. A socket not open takes nothing.
pub fn send(socket: u64, text: String) {
    if let Some(started) = started().as_ref()
        && let Some(Active::Open(open)) = started.sockets.lock().unwrap().get(&socket)
    {
        open.send(text);
    }
}

/// Closes `socket`, open or still dialled.
pub fn close(socket: u64) {
    if let Some(started) = started().as_ref()
        && let Some(open) = started.sockets.lock().unwrap().remove(&socket)
    {
        open.close();
    }
}

/// The device key's signature of `message`, base64url.
pub fn sign(message: String) -> Result<String, LinkError> {
    let guard = started();
    let started = guard.as_ref().ok_or(LinkError::NotStarted)?;
    Ok(started.link.sign(message.as_bytes()))
}

/// Closes every connection, as the app goes to the background: the next
/// [`open`] dials anew. It holds its caller a second at most: what is not
/// closed by then ends with its idle time.
pub fn pause() {
    // The link is taken out of the lock: the pause waits on the network.
    let taken = (started().as_ref()).map(|one| {
        one.close_sockets();
        (one.link.clone(), one.runtime.handle().clone())
    });
    if let Some((link, runtime)) = taken {
        paused(&link, &runtime);
    }
}

/// Pauses `link` on `runtime`, where its timer is made, and waits a
/// second at most.
fn paused(link: &Link, runtime: &Handle) {
    runtime.block_on(async {
        let _ = tokio::time::timeout(Duration::from_secs(1), link.pause()).await;
    });
}
