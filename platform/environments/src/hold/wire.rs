//! The holder's private protocol (ADR 0175, decision 4): frames of
//! `[kind u8][terminal u32][len u32][payload]`, little-endian, on a Unix
//! socket only the engine and its holder speak. A JSON payload is UTF-8;
//! the rest are bytes.

use serde::{Deserialize, Serialize};
use std::io;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};

/// The protocol's version: a holder and an engine of others do not speak,
/// and never meet, as each names its socket by it. Raised, it ends at the
/// update that brings it every terminal in a holder before: that update
/// does not wait for them (decision 10), so raise it only with a reason.
/// 4: each holder says its build, and whether it drains.
pub const VERSION: u32 = 4;

/// The longest payload a frame carries.
const MOST: usize = 16 << 20;

/// What a frame says. The engine's first: its hello as the owner, or a
/// spawn on a connection of its own. Then, on the owner's connection:
/// what is typed, a size, what it forgets, and how it leaves. The
/// holder's: its welcome, each terminal's tail, a spawn's answer, and
/// what a terminal prints, runs in front and ends with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub(crate) enum Kind {
    /// JSON [`Hello`]: the engine owns the holder from now.
    Hello = 1,
    /// JSON [`Spawn`], on a connection of its own.
    Spawn = 2,
    /// Bytes typed to a terminal.
    Input = 3,
    /// A terminal's new size: rows and columns, each a u16.
    Resize = 4,
    /// Take no new terminal, and end once the last one has (ADR 0175,
    /// decision 7); its terminals are handed over as any holder's.
    Drain = 5,
    /// The engine stops on purpose: its next one hands over exactly. On a
    /// connection of its own, answered with the same.
    Handover = 6,
    /// The engine heard a terminal end: the holder forgets it.
    Forget = 7,
    /// What the engine leaves with a terminal for the next one, as it
    /// hands over. On a connection of its own, answered with the same.
    Keep = 8,
    /// Quit: every terminal hangs up, and the holder ends. On a
    /// connection of its own, answered with the same.
    End = 9,
    /// JSON [`Welcome`], then a [`Kind::Record`] and a [`Kind::Tail`] for
    /// each terminal in it.
    Welcome = 101,
    /// What a terminal printed last, up to [`super::TAIL`].
    Tail = 102,
    /// JSON [`Spawned`]: the program runs, by its number.
    Spawned = 103,
    /// Words: why the program did not start.
    Refused = 104,
    /// Bytes a terminal printed.
    Output = 105,
    /// What runs in front: a process group's number, a u32; 0 for none.
    Front = 106,
    /// How the program ended: its wait status, an i32.
    Exited = 107,
    /// Words: this engine owns the holder no more.
    Bye = 108,
    /// Nothing more is printed on the terminal.
    Closed = 109,
    /// What the last engine left with a terminal as it handed over
    /// ([`Kind::Keep`]); empty where it left nothing.
    Record = 110,
}

impl Kind {
    fn of(byte: u8) -> Option<Kind> {
        use Kind::*;
        [
            Hello, Spawn, Input, Resize, Drain, Handover, Forget, Keep, End, Welcome, Tail,
            Spawned, Refused, Output, Front, Exited, Bye, Closed, Record,
        ]
        .into_iter()
        .find(|kind| *kind as u8 == byte)
    }
}

/// One frame: what it says, of which terminal (0 for none), and its
/// payload.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Frame {
    pub kind: Kind,
    pub terminal: u32,
    pub payload: Vec<u8>,
}

impl Frame {
    pub fn new(kind: Kind, terminal: u32, payload: Vec<u8>) -> Frame {
        Frame {
            kind,
            terminal,
            payload,
        }
    }

    /// A frame of `value` as JSON.
    pub fn json(kind: Kind, terminal: u32, value: &impl Serialize) -> Frame {
        Frame::new(
            kind,
            terminal,
            serde_json::to_vec(value).unwrap_or_default(),
        )
    }

    /// Its payload, read as JSON.
    pub fn read<T: for<'a> Deserialize<'a>>(&self) -> io::Result<T> {
        serde_json::from_slice(&self.payload).map_err(io::Error::other)
    }

    fn head(&self) -> io::Result<[u8; 9]> {
        let len = u32::try_from(self.payload.len())
            .ok()
            .filter(|len| *len as usize <= MOST)
            .ok_or_else(|| io::Error::other("a frame too long"))?;
        let mut head = [0; 9];
        head[0] = self.kind as u8;
        head[1..5].copy_from_slice(&self.terminal.to_le_bytes());
        head[5..9].copy_from_slice(&len.to_le_bytes());
        Ok(head)
    }

    /// Head and payload, in one piece: one write of each frame.
    fn bytes(&self) -> io::Result<Vec<u8>> {
        let mut bytes = Vec::with_capacity(9 + self.payload.len());
        bytes.extend(self.head()?);
        bytes.extend(&self.payload);
        Ok(bytes)
    }
}

impl AsRef<Frame> for Frame {
    fn as_ref(&self) -> &Frame {
        self
    }
}

/// What a frame's head says: its kind, its terminal, and its payload's
/// length, which must not pass [`MOST`].
fn parse(head: &[u8; 9]) -> io::Result<(Kind, u32, usize)> {
    let kind = Kind::of(head[0]).ok_or_else(|| io::Error::other("a frame of no kind"))?;
    let terminal = u32::from_le_bytes([head[1], head[2], head[3], head[4]]);
    let len = u32::from_le_bytes([head[5], head[6], head[7], head[8]]) as usize;
    if len > MOST {
        return Err(io::Error::other("a frame too long"));
    }
    Ok((kind, terminal, len))
}

/// The next frame; none once the other end closed between two.
pub(crate) async fn read(from: &mut (impl AsyncRead + Unpin)) -> io::Result<Option<Frame>> {
    let mut head = [0; 9];
    match from.read_exact(&mut head).await {
        Ok(_) => {}
        Err(error) if error.kind() == io::ErrorKind::UnexpectedEof => return Ok(None),
        Err(error) => return Err(error),
    }
    let (kind, terminal, len) = parse(&head)?;
    let mut payload = vec![0; len];
    from.read_exact(&mut payload).await?;
    Ok(Some(Frame::new(kind, terminal, payload)))
}

pub(crate) async fn write(to: &mut (impl AsyncWrite + Unpin), frame: &Frame) -> io::Result<()> {
    to.write_all(&frame.bytes()?).await
}

/// Writes each frame that comes, till they stop or the other end went.
pub(crate) async fn write_each<F: AsRef<Frame>>(
    mut to: impl AsyncWrite + Unpin,
    mut frames: tokio::sync::mpsc::UnboundedReceiver<F>,
) {
    while let Some(frame) = frames.recv().await {
        if write(&mut to, frame.as_ref()).await.is_err() {
            return;
        }
    }
}

/// [`read`], on a blocking stream: a spawn's own connection.
pub(crate) fn read_now(from: &mut impl io::Read) -> io::Result<Frame> {
    let mut head = [0; 9];
    from.read_exact(&mut head)?;
    let (kind, terminal, len) = parse(&head)?;
    let mut payload = vec![0; len];
    from.read_exact(&mut payload)?;
    Ok(Frame::new(kind, terminal, payload))
}

/// [`write`], on a blocking stream.
pub(crate) fn write_now(to: &mut impl io::Write, frame: &Frame) -> io::Result<()> {
    to.write_all(&frame.bytes()?)
}

/// The engine's hello, which makes it the holder's owner.
#[derive(Debug, Serialize, Deserialize)]
pub(crate) struct Hello {
    pub version: u32,
}

/// A program to start on a terminal of its own, as the engine's
/// environment made it, and what the engine keeps with it.
#[derive(Debug, Serialize, Deserialize)]
pub(crate) struct Spawn {
    pub program: banda_kernel::Program,
    pub rows: u16,
    pub cols: u16,
    pub meta: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub(crate) struct Spawned {
    pub pid: u32,
    /// What runs in front as it starts; 0 for none.
    pub front: u32,
}

/// How the last owner left: the first owner meets none.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Left {
    /// There was none before it.
    None,
    /// It said it stopped on purpose ([`Kind::Handover`]).
    Handover,
    /// It went without a word, as a crash does.
    Crash,
}

/// What a new owner meets.
#[derive(Debug, Serialize, Deserialize)]
pub(crate) struct Welcome {
    pub version: u32,
    /// The build of Banda it runs: one of another is drained.
    pub build: String,
    /// It was told to drain: it takes no new terminal.
    pub draining: bool,
    pub left: Left,
    pub terminals: Vec<Held>,
}

/// A terminal the holder holds, as a new owner meets it.
#[derive(Debug, Serialize, Deserialize)]
pub(crate) struct Held {
    pub terminal: u32,
    pub pid: u32,
    /// What its engine started it with.
    pub meta: String,
    pub rows: u16,
    pub cols: u16,
    /// Its program's wait status, once it ended.
    pub ended: Option<i32>,
    /// Whether nothing more is printed on it.
    pub closed: bool,
    pub front: u32,
    /// How many bytes it printed in all, of which its tail is the last.
    pub printed: u64,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn a_frame_reads_back_as_it_was_written() {
        let frame = Frame::new(Kind::Output, 7, b"hello".to_vec());
        let mut written = Vec::new();
        write(&mut written, &frame).await.unwrap();
        assert_eq!(written.len(), 9 + 5);
        let mut from = written.as_slice();
        assert_eq!(read(&mut from).await.unwrap(), Some(frame));
        assert_eq!(read(&mut from).await.unwrap(), None);
    }

    #[test]
    fn a_frame_too_long_or_of_no_kind_is_refused() {
        let mut head = [0u8; 9];
        head[0] = Kind::Output as u8;
        head[5..9].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(read_now(&mut head.as_slice()).is_err());
        head[0] = 250;
        head[5..9].copy_from_slice(&0u32.to_le_bytes());
        assert!(read_now(&mut head.as_slice()).is_err());
    }
}
