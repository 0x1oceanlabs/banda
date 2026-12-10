//! The files the network module keeps in the engine's state, as it
//! writes and reads them: whole, for this machine's user alone, and one
//! that does not read put aside, never written over unseen.

use serde::Serialize;
use std::path::Path;

/// Puts `file` aside, as its name with the extension `as_`, where it is.
pub(crate) fn set_aside(file: &Path, as_: &str) -> std::io::Result<()> {
    match banda_kernel::host::rename(file, &file.with_extension(as_)) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

/// Writes `value` to `file` as JSON, whole, for this machine's user alone.
pub(crate) fn keep_json(file: &Path, value: &impl Serialize) -> std::io::Result<()> {
    let bytes = serde_json::to_vec_pretty(value).map_err(std::io::Error::other)?;
    banda_kernel::host::write_private(file, &bytes)
}

/// What `file` holds; none where it is missing, or where it does not
/// read: then it is put aside, as `.unread`, and said in the log as
/// `what`, so no write that follows takes its place unseen.
pub(crate) fn read_or_set_aside<T: serde::de::DeserializeOwned>(
    file: &Path,
    what: &str,
) -> std::io::Result<Option<T>> {
    let bytes = match std::fs::read(file) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error),
    };
    match serde_json::from_slice(&bytes) {
        Ok(read) => Ok(Some(read)),
        Err(error) => {
            tracing::warn!(%error, "{what} does not read: it is put aside");
            set_aside(file, "unread")?;
            Ok(None)
        }
    }
}

/// What `file` holds; none where it is missing or does not read.
pub(crate) fn read_or_none<T: serde::de::DeserializeOwned + Default>(file: &Path) -> T {
    (std::fs::read(file).ok())
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}
