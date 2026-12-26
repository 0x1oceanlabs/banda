//! The hash of an archive's bytes, of the very ones that are read.

use sha2::{Digest, Sha256};
use std::io::{self, Read};

/// Bytes hashed as they are read, so what is told of them is of those read.
pub(super) struct Hashed<R> {
    from: R,
    hash: Sha256,
}

impl<R: Read> Hashed<R> {
    pub(super) fn new(from: R) -> Hashed<R> {
        let hash = Sha256::new();
        Hashed { from, hash }
    }

    /// The SHA-256 of them all, in hex, read to their end.
    pub(super) fn whole(mut self) -> io::Result<String> {
        io::copy(&mut self, &mut io::sink())?;
        Ok(format!("{:x}", self.hash.finalize()))
    }
}

impl<R: Read> Read for Hashed<R> {
    fn read(&mut self, into: &mut [u8]) -> io::Result<usize> {
        let read = self.from.read(into)?;
        self.hash.update(&into[..read]);
        Ok(read)
    }
}
