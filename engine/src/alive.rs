//! A pipe to another machine's door, which breaks off once that machine is
//! gone (#3768). One that sleeps, or loses its network, ends no connection:
//! what was asked of it would be awaited for ever.
//!
//! Its door pings each 20 s (`PING`, `kernel/src/api.rs`), also while it
//! works on an answer, so from a machine that is there a byte comes within
//! [`SILENT`], however slow the way or long the work. A byte counts, not a
//! whole frame: a large one may take minutes to come or to go.

use crate::client::Pipe;
use std::pin::Pin;
use std::task::{Context, Poll, ready};
use std::time::Duration;
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};
use tokio::time::{Sleep, sleep};

/// How long no byte moves while it is waited for, till that machine is
/// taken for gone: as long as its door gives a device.
const SILENT: Duration = Duration::from_secs(60);

/// `pipe`, which breaks off once a read or a write of it waited for
/// [`SILENT`] and nothing moved. Not before that machine's first byte: an
/// ssh on its way there may wait for the Person.
pub(crate) fn over(pipe: Box<dyn Pipe>) -> Box<dyn Pipe> {
    Box::new(Alive {
        pipe,
        heard: false,
        reads: Waits(None),
        writes: Waits(None),
    })
}

struct Alive {
    pipe: Box<dyn Pipe>,
    heard: bool,
    reads: Waits,
    writes: Waits,
}

/// How long a read, or a write, has waited for a byte to move.
struct Waits(Option<Pin<Box<Sleep>>>);

impl Waits {
    /// `came`, the answer of the pipe, or that it waited too long: no wait
    /// is, before that machine was `heard`.
    fn or_gone<T>(
        &mut self,
        heard: bool,
        cx: &mut Context<'_>,
        came: Poll<std::io::Result<T>>,
    ) -> Poll<std::io::Result<T>> {
        if !heard || came.is_ready() {
            self.0 = None;
            return came;
        }
        let waits = self.0.get_or_insert_with(|| Box::pin(sleep(SILENT)));
        ready!(waits.as_mut().poll(cx));
        Poll::Ready(Err(std::io::Error::new(
            std::io::ErrorKind::TimedOut,
            "it says nothing any more",
        )))
    }
}

impl AsyncRead for Alive {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        into: &mut ReadBuf<'_>,
    ) -> Poll<std::io::Result<()>> {
        let came = Pin::new(&mut self.pipe).poll_read(cx, into);
        self.heard |= came.is_ready();
        let heard = self.heard;
        self.reads.or_gone(heard, cx, came)
    }
}

impl AsyncWrite for Alive {
    fn poll_write(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        from: &[u8],
    ) -> Poll<std::io::Result<usize>> {
        let took = Pin::new(&mut self.pipe).poll_write(cx, from);
        let heard = self.heard;
        self.writes.or_gone(heard, cx, took)
    }

    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<std::io::Result<()>> {
        let gone = Pin::new(&mut self.pipe).poll_flush(cx);
        let heard = self.heard;
        self.writes.or_gone(heard, cx, gone)
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<std::io::Result<()>> {
        Pin::new(&mut self.pipe).poll_shutdown(cx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::ErrorKind::TimedOut;
    use tokio::io::{AsyncReadExt, AsyncWriteExt, DuplexStream};
    use tokio::time::Instant;

    /// Both ends of a pipe, over which the other's first byte came.
    async fn pipe() -> (Box<dyn Pipe>, DuplexStream) {
        let (here, mut there) = tokio::io::duplex(1 << 10);
        let mut here = over(Box::new(here));
        // However long the way there takes.
        let first = async {
            sleep(SILENT * 5).await;
            there.write_all(b"w").await.unwrap();
        };
        assert_eq!(tokio::join!(here.read_u8(), first).0.unwrap(), b'w');
        (here, there)
    }

    /// A read waits while bytes come, as a door's pings or the parts of a
    /// long answer do, and a minute more. A silence nobody waited in is
    /// none.
    #[tokio::test(start_paused = true)]
    async fn a_read_waits_only_while_that_machine_is_heard() {
        let (mut here, mut there) = pipe().await;
        sleep(SILENT * 2).await;
        let began = Instant::now();
        let comes = async {
            for _ in 0..30 {
                sleep(Duration::from_secs(20)).await;
                there.write_all(b"p").await.unwrap();
            }
        };
        let mut all = [0; 30];
        let (came, ()) = tokio::join!(here.read_exact(&mut all), comes);
        came.unwrap();
        assert_eq!(began.elapsed().as_secs(), 600);
        // Gone, with no end of the connection.
        assert_eq!(here.read_u8().await.unwrap_err().kind(), TimedOut);
        assert_eq!(began.elapsed().as_secs(), 660);
    }

    /// A piece goes for as long as the other end takes of it, and a minute
    /// more.
    #[tokio::test(start_paused = true)]
    async fn a_piece_goes_only_while_some_of_it_is_taken() {
        let (mut here, mut there) = pipe().await;
        let began = Instant::now();
        let takes = async {
            for _ in 0..10 {
                sleep(Duration::from_secs(50)).await;
                there.read_exact(&mut [0; 1 << 10]).await.unwrap();
            }
        };
        let piece = [0; 1 << 14];
        let (sent, ()) = tokio::join!(here.write_all(&piece), takes);
        assert_eq!(sent.unwrap_err().kind(), TimedOut);
        assert_eq!(began.elapsed().as_secs(), 560);
    }
}
