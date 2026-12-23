//! Bounded journal reads. A partial final line is retried next time;
//! offsets and parser state are committed together with their records.
use super::journal::{Decoder, Record};
use crate::kinds::Journal;
use serde::{Deserialize, Serialize};
use std::fs::File;
use std::io::{self, BufRead, BufReader, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

const LINE: u64 = 16 * 1024 * 1024;
const BATCH: u64 = 32 * 1024 * 1024;
const ANCHOR: u64 = 128;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(super) struct Cursor {
    pub offset: u64,
    #[serde(flatten)]
    decoder: Decoder,
    #[serde(default)]
    rebuilt: bool,
    /// Whose sub-agent it is was looked for.
    #[serde(default)]
    rooted: bool,
    pub anchor: u64,
    pub prefix: u64,
    pub modified: u128,
    pub length: u64,
    #[serde(default)]
    pub skipped: usize,
}

impl Cursor {
    /// The journal's session and the one whose sub-agent it is, where it
    /// is one's.
    pub fn root(&self) -> Option<(&str, &str)> {
        self.decoder.root()
    }
}

#[derive(Default)]
pub(super) struct Batch {
    pub cursor: Cursor,
    pub records: Vec<Record>,
    pub reset: bool,
    /// More of the file can be read at once; a last line cut short is
    /// not, until the file grows.
    pub more: bool,
}

/// A journal as its folder lists it.
pub(super) struct Found {
    pub path: PathBuf,
    pub modified: u128,
    length: u64,
}

impl Found {
    /// Whether all of it was read. Its size and time say so with no look
    /// inside: a machine keeps tens of thousands, and few change.
    pub fn read_by(&self, cursor: &Cursor, format: Journal) -> bool {
        cursor.rebuilt
            && (cursor.rooted || format == Journal::Claude)
            && cursor.offset == self.length
            && cursor.length == self.length
            && cursor.modified == self.modified
    }
}

fn modified(metadata: &std::fs::Metadata) -> io::Result<u128> {
    Ok(metadata
        .modified()?
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos())
}

/// Symlink directories are not followed: no loops or accidental scans
/// outside the configured journal root. An explicitly selected root may
/// itself be a symlink and is canonicalized before this walk.
pub(super) fn discover(root: &Path) -> io::Result<Vec<Found>> {
    let mut pending = vec![root.to_owned()];
    let mut files = Vec::new();
    while let Some(folder) = pending.pop() {
        for entry in std::fs::read_dir(folder)? {
            let entry = entry?;
            let kind = entry.file_type()?;
            if kind.is_dir() {
                pending.push(entry.path());
            } else if kind.is_file() && entry.path().extension().is_some_and(|ext| ext == "jsonl") {
                // One that went since it was listed is not here.
                // Asked of the file, as Windows' listing can hold the size
                // it had when its writer opened it.
                if let Ok(metadata) = std::fs::metadata(entry.path()) {
                    files.push(Found {
                        path: entry.path(),
                        modified: modified(&metadata)?,
                        length: metadata.len(),
                    });
                }
            }
        }
    }
    Ok(files)
}

// Only fingerprints are saved; no journal text enters the store.
fn fingerprint(bytes: &[u8]) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hash = std::collections::hash_map::DefaultHasher::new();
    bytes.hash(&mut hash);
    hash.finish()
}

fn bytes(file: &mut File, offset: u64, size: u64) -> io::Result<Vec<u8>> {
    file.seek(SeekFrom::Start(offset))?;
    let mut out = Vec::new();
    file.take(size).read_to_end(&mut out)?;
    Ok(out)
}

type Done = (PathBuf, io::Result<Batch>);

/// Reads the last of `left`, a round's worth, and gives back the rest.
pub(super) fn round(
    mut left: Vec<(Found, Cursor)>,
    format: Journal,
) -> (Vec<(Found, Cursor)>, Vec<Done>) {
    let (mut bytes, mut done) = (0, Vec::new());
    while bytes < super::ROUND.0
        && done.len() < super::ROUND.1
        && let Some((file, cursor)) = left.pop()
    {
        let from = cursor.offset;
        let batch = read(&file.path, format, cursor);
        if let Ok(batch) = &batch {
            bytes += batch.cursor.offset.abs_diff(from);
        }
        let path = file.path.clone();
        if let Ok(batch) = &batch
            && batch.more
        {
            left.push((file, batch.cursor.clone()));
        }
        done.push((path, batch));
    }
    (left, done)
}

pub(super) fn read(path: &Path, format: Journal, mut cursor: Cursor) -> io::Result<Batch> {
    let mut file = File::open(path)?;
    let metadata = file.metadata()?;
    let length = metadata.len();
    let modified = modified(&metadata)?;
    let prefix = bytes(&mut file, 0, cursor.offset.min(ANCHOR))?;
    let anchor = bytes(
        &mut file,
        cursor.offset.saturating_sub(ANCHOR),
        cursor.offset.min(ANCHOR),
    )?;
    // A replacement discards old records. A decoder upgrade may do so
    // only when one transaction can replace every previously read line.
    // Resume larger journals at their old baseline, preserving history.
    let reset = cursor.offset > 0
        && ((!cursor.rebuilt && cursor.offset <= BATCH)
            || length < cursor.offset
            || fingerprint(&prefix) != cursor.prefix
            || fingerprint(&anchor) != cursor.anchor
            || (length == cursor.length && modified != cursor.modified));
    if reset {
        cursor = Cursor::default();
    }
    let fallback = path.file_stem().unwrap_or_default().to_string_lossy();
    cursor.rebuilt = true;
    let start = cursor.offset;
    if !std::mem::replace(&mut cursor.rooted, true) && start > 0 && format == Journal::Codex {
        file.seek(SeekFrom::Start(0))?;
        let mut first = Vec::new();
        BufReader::new((&mut file).take(LINE)).read_until(b'\n', &mut first)?;
        if let Ok(first) = serde_json::from_slice(&first) {
            cursor.decoder.rooted(&first);
        }
    }
    file.seek(SeekFrom::Start(start))?;
    let mut reader = BufReader::new(file);
    let mut records = Vec::new();
    let mut skipped = cursor.skipped;
    let mut more = false;
    loop {
        let mut line = Vec::new();
        // Bound allocations even for a damaged line without a newline.
        let count = reader
            .by_ref()
            .take(LINE + 1)
            .read_until(b'\n', &mut line)?;
        if count == 0 {
            break;
        }
        if count as u64 > LINE {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "journal line exceeds 16 MiB",
            ));
        }
        if line.last() != Some(&b'\n') {
            break;
        }
        let offset = cursor.offset;
        cursor.offset += count as u64;
        match serde_json::from_slice(&line) {
            Ok(value) => cursor
                .decoder
                .read(format, &value, offset, &fallback, &mut records),
            Err(_) => skipped = skipped.saturating_add(1),
        }
        if cursor.offset - start >= BATCH {
            more = cursor.offset < length;
            break;
        }
    }
    let mut file = reader.into_inner();
    cursor.anchor = fingerprint(&bytes(
        &mut file,
        cursor.offset.saturating_sub(ANCHOR),
        cursor.offset.min(ANCHOR),
    )?);
    cursor.prefix = fingerprint(&bytes(&mut file, 0, cursor.offset.min(ANCHOR))?);
    cursor.modified = modified;
    cursor.length = length;
    cursor.skipped = skipped;
    Ok(Batch {
        cursor,
        records,
        reset,
        more,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn large_legacy_journals_keep_their_baseline_and_prior_records() {
        use std::io::Write;
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("large.jsonl");
        let offset = BATCH + 1;
        let mut file = File::create(&path).unwrap();
        file.set_len(offset).unwrap();
        file.seek(SeekFrom::Start(offset)).unwrap();
        let line = r#"{"type":"event_msg","timestamp":"2026-12-01T04:05:06Z","payload":{"type":"token_count","info":{"total_token_usage":{"input_tokens":120,"output_tokens":5}}}}"#;
        writeln!(file, "{line}").unwrap();
        let anchor = fingerprint(&[0; ANCHOR as usize]);
        let old = serde_json::json!({"offset":offset,"anchor":anchor,"prefix":anchor,"length":offset,"modified":0,
            "codex":{"model":"gpt-5","session":"s","totals":{"input":100,"cache_read":0,"cache_write":0,"output":2}}});
        let batch = read(&path, Journal::Codex, serde_json::from_value(old).unwrap()).unwrap();
        assert!(!batch.reset);
        assert_eq!(batch.records.len(), 1);
        assert_eq!(batch.records[0].model, "gpt-5");
        assert_eq!(batch.records[0].tokens.input, 20);
    }

    /// A journal read before its root was kept gives it, and nothing twice.
    #[test]
    fn a_journal_read_before_names_its_root_with_no_record_again() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("sub.jsonl");
        let meta = r#"{"type":"session_meta","timestamp":"2026-12-01T04:05:00Z","payload":{"id":"sub","session_id":"top"}}"#;
        let line = r#"{"type":"token_usage_record","timestamp":"2026-12-01T04:05:06Z","payload":{"response_id":"r1","usage":{"input_tokens":10,"output_tokens":5}}}"#;
        std::fs::write(&path, format!("{meta}\n{line}\n")).unwrap();
        let first = read(&path, Journal::Codex, Cursor::default()).unwrap();
        assert_eq!(first.cursor.root(), Some(("sub", "top")));
        let mut old = serde_json::to_value(first.cursor).unwrap();
        old.as_object_mut().unwrap().remove("rooted");
        old["codex"].as_object_mut().unwrap().remove("root");
        let old: Cursor = serde_json::from_value(old).unwrap();
        let found = discover(folder.path()).unwrap();
        assert!(!found[0].read_by(&old, Journal::Codex));
        let again = read(&path, Journal::Codex, old).unwrap();
        assert!(!again.reset && again.records.is_empty());
        assert_eq!(again.cursor.root(), Some(("sub", "top")));
        assert!(found[0].read_by(&again.cursor, Journal::Codex));
    }

    #[test]
    fn pre_ledger_cursor_rereads_available_history_only_once() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("session.jsonl");
        let line = r#"{"type":"token_usage_record","timestamp":"2026-12-01T04:05:06Z","payload":{"response_id":"r1","usage":{"input_tokens":10,"output_tokens":5}}}"#;
        std::fs::write(&path, format!("{line}\n")).unwrap();
        let first = read(&path, Journal::Codex, Cursor::default()).unwrap();
        let mut old = serde_json::to_value(first.cursor).unwrap();
        old.as_object_mut().unwrap().remove("rebuilt");
        old["codex"] = serde_json::json!({"model":null,"totals":null,"session":""});
        let rebuilt = read(&path, Journal::Codex, serde_json::from_value(old).unwrap()).unwrap();
        assert!(rebuilt.reset);
        assert_eq!(rebuilt.records.len(), 1);
        let again = read(&path, Journal::Codex, rebuilt.cursor).unwrap();
        assert!(!again.reset);
        assert!(again.records.is_empty());
    }
}
