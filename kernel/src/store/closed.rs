//! What runs once a store's connections have all closed: see
//! [`Store::close`](super::Store::close).

use super::Store;
use std::sync::Mutex;

/// Each owner of one of a store's connections holds it, and the last to
/// let go runs what waits.
#[derive(Default)]
pub(super) struct Closed(Mutex<Option<Box<dyn FnOnce() + Send>>>);

impl Closed {
    /// Runs `then` once the store's connections have all closed.
    pub(super) fn then(&self, then: impl FnOnce() + Send + 'static) {
        *self.0.lock().unwrap_or_else(|p| p.into_inner()) = Some(Box::new(then));
    }
}

impl Drop for Closed {
    fn drop(&mut self) {
        let then = self.0.get_mut().unwrap_or_else(|p| p.into_inner());
        if let Some(then) = then.take() {
            then();
        }
    }
}

impl Store {
    /// Closes both connections, then runs `then`, so what waits for the
    /// database to be let go of whole, its log put back in it, comes after:
    /// before it returns, or once the job that closes it ends, on the
    /// writer or the reader, or a read under way. What is asked of it
    /// after is refused as closed.
    pub(crate) fn close(&mut self, then: impl FnOnce() + Send + 'static) {
        self.closed.then(then);
        self.shut();
    }

    fn shut(&mut self) {
        self.jobs = None;
        if let Some(writer) = self.writer.take()
            && writer.thread().id() != std::thread::current().id()
        {
            let _ = writer.join();
        }
        if let Ok(mut reader) = self.reader.try_lock() {
            reader.take();
        }
        drop(std::mem::take(&mut self.closed));
    }
}

impl Drop for Store {
    fn drop(&mut self) {
        self.shut();
    }
}
