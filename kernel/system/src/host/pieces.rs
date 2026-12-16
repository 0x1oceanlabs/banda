//! A file that comes or goes in pieces (#3597): a Project's move, a
//! Task's carry, a file's copy from another machine. The rule of a piece
//! is here alone; its folder, its bound, who may send it and its words
//! are each caller's.

use super::{made, remove_all, remove_left};
use std::fs::{self, File};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::Path;
use std::time::{Duration, SystemTime};

/// The most bytes one piece carries.
pub const PIECE: usize = 512 * 1024;

/// How long what nothing is written to waits for its rest.
const DAY: Duration = Duration::from_secs(24 * 60 * 60);

/// Keeps `piece` at byte `at` of the file `path`, which its first piece
/// makes, with its folder: the next one, or one kept already, as a piece
/// sent again. `false` for any other, which changes nothing. A piece is kept whole or not at all, so one the disk refused
/// may come again; and through no link ([`plain`]).
pub fn keep(path: &Path, at: u64, piece: &[u8]) -> io::Result<bool> {
    plain(path)?;
    if at == 0
        && let Some(folder) = path.parent()
    {
        made::folder_made(folder)?;
    }
    // Not opened to append: Windows cuts no file short through such a
    // handle.
    let opened = File::options()
        .write(true)
        .create(at == 0)
        .truncate(false)
        .open(path);
    let mut file = match opened {
        Err(error) if at > 0 && error.kind() == io::ErrorKind::NotFound => return Ok(false),
        opened => opened?,
    };
    let size = file.metadata()?.len();
    if at != size {
        let end = at.checked_add(piece.len() as u64);
        return Ok(end.is_some_and(|end| end <= size));
    }
    file.seek(SeekFrom::Start(size))?;
    file.write_all(piece).inspect_err(|_| {
        let _ = file.set_len(size);
    })?;
    Ok(true)
}

/// The piece of the file `path` from byte `at`, none past its end, and the
/// file's whole size; through no link ([`plain`]).
pub fn read(path: &Path, at: u64) -> io::Result<(Vec<u8>, u64)> {
    plain(path)?;
    let mut file = File::open(path)?;
    let size = file.metadata()?.len();
    file.seek(SeekFrom::Start(at.min(size)))?;
    let mut piece = Vec::with_capacity(PIECE);
    file.take(PIECE as u64).read_to_end(&mut piece)?;
    Ok((piece, size))
}

/// Refuses `path` where it, or the folder it is in, is a link. One not
/// there yet is none.
pub fn plain(path: &Path) -> io::Result<()> {
    for path in [path.parent(), Some(path)].into_iter().flatten() {
        match fs::symlink_metadata(path) {
            Ok(found) if found.file_type().is_symlink() => {
                return Err(io::Error::new(io::ErrorKind::InvalidInput, "a link"));
            }
            Ok(_) => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(error),
        }
    }
    Ok(())
}

/// Removes each file and folder of `folder` that nothing was written to
/// for a day, a folder by what is in it too; but `but`.
pub fn sweep(folder: &Path, but: Option<&Path>) {
    sweep_at(folder, but, SystemTime::now());
}

fn sweep_at(folder: &Path, but: Option<&Path>, now: SystemTime) {
    let inside = |folder: &Path| fs::read_dir(folder).into_iter().flatten().flatten();
    let old = |path: &Path| {
        (fs::symlink_metadata(path).and_then(|found| found.modified()))
            .is_ok_and(|at| now.duration_since(at).is_ok_and(|since| since >= DAY))
    };
    for entry in inside(folder) {
        let path = entry.path();
        if but == Some(path.as_path()) || !old(&path) {
            continue;
        }
        // Of the entry itself: a link to a folder is no folder.
        let is_folder = entry.file_type().is_ok_and(|kind| kind.is_dir());
        let gone = match is_folder {
            true if !inside(&path).all(|kept| old(&kept.path())) => continue,
            true => remove_all(&path),
            false => remove_left(&path),
        };
        // Two sweeps of one folder may meet at the same entry.
        if let Err(error) = gone
            && error.kind() != io::ErrorKind::NotFound
        {
            tracing::warn!(%error, "what a carry left behind could not be removed");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The next piece is kept, one sent again is kept once, and one ahead
    /// or past what is kept is refused and changes nothing.
    #[test]
    fn a_piece_is_the_next_one_or_one_kept_already() {
        let data = tempfile::tempdir().unwrap();
        let path = data.path().join("moves/one.part");
        assert!(!keep(&path, 4, b"ef").unwrap(), "none before it");
        assert!(!data.path().join("moves").exists(), "and nothing is made");
        assert!(keep(&path, 0, b"abcd").unwrap(), "its folder is made");
        assert!(keep(&path, 4, b"ef").unwrap());
        assert!(keep(&path, 4, b"ef").unwrap(), "sent again");
        assert!(keep(&path, 0, b"abcd").unwrap(), "an earlier one again");
        assert!(!keep(&path, 7, b"x").unwrap(), "ahead");
        assert!(!keep(&path, 4, b"efg").unwrap(), "past what is kept");
        assert!(!keep(&path, u64::MAX, b"x").unwrap());
        assert_eq!(fs::read(&path).unwrap(), b"abcdef");
    }

    /// Pieces read one after the other are the file, and none is past it.
    #[test]
    fn a_file_is_read_in_pieces_to_its_end() {
        let data = tempfile::tempdir().unwrap();
        let path = data.path().join("whole");
        let bytes: Vec<u8> = (0..PIECE + 7).map(|n| (n % 251) as u8).collect();
        fs::write(&path, &bytes).unwrap();
        let size = bytes.len() as u64;
        let (first, whole) = read(&path, 0).unwrap();
        assert_eq!((first.len(), whole), (PIECE, size));
        assert_eq!(read(&path, PIECE as u64).unwrap().0, bytes[PIECE..]);
        assert_eq!(read(&path, size + 9).unwrap(), (Vec::new(), size));
    }

    /// A link at the file, or at the folder it is in, is neither written
    /// through nor read through.
    #[cfg(unix)]
    #[test]
    fn a_link_is_refused_both_ways() {
        let data = tempfile::tempdir().unwrap();
        let theirs = data.path().join("theirs");
        fs::create_dir(&theirs).unwrap();
        fs::write(theirs.join("file"), b"ab").unwrap();
        let links = data.path().join("links");
        fs::create_dir(&links).unwrap();
        std::os::unix::fs::symlink(theirs.join("file"), links.join("file")).unwrap();
        std::os::unix::fs::symlink(&theirs, data.path().join("folder")).unwrap();
        for path in [links.join("file"), data.path().join("folder/file")] {
            assert!(keep(&path, 2, b"c").is_err(), "{}", path.display());
            assert!(read(&path, 0).is_err(), "{}", path.display());
        }
        assert_eq!(fs::read(theirs.join("file")).unwrap(), b"ab");
    }

    /// What waited a day goes, a folder only as all in it did; what is
    /// younger and what is named to stay stay.
    #[test]
    fn what_waited_a_day_goes_but_what_is_named() {
        let data = tempfile::tempdir().unwrap();
        let at = |name: &str| data.path().join(name);
        for name in ["file", "copy/part", "out/file"] {
            keep(&at(name), 0, b"ab").unwrap();
        }
        let now = SystemTime::now();
        sweep_at(data.path(), None, now + DAY - Duration::from_secs(60));
        assert!(at("file").exists() && at("copy/part").exists(), "younger");
        // A folder whose file is written to still is in use.
        let young = File::options().write(true).open(at("copy/part")).unwrap();
        young.set_modified(now + DAY).unwrap();
        sweep_at(data.path(), Some(&at("out")), now + DAY);
        assert!(!at("file").exists());
        assert!(at("copy/part").exists() && at("out/file").exists());
        young.set_modified(now).unwrap();
        drop(young);
        sweep_at(data.path(), Some(&at("out")), now + DAY);
        assert!(!at("copy").exists());
    }
}
