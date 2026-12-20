//! A copy from beneath one of Banda's folders to beneath another, where a
//! fenced Agent may write on either side: a Project's Claude Code
//! sessions are a hole in the fence (ADR 0078, decision 3; ADR 0083,
//! decision 1), and the engine copies them outside it. Each name on the
//! way is opened from the folder before it, through no link: on the side
//! copied from, a link is passed over, so the copy never reads what the
//! fence hides; on the side copied to, a link refuses the copy, so it
//! never writes where the fence hides. A file is read from the handle
//! that was checked, and written beside its place, then put in place, in
//! the folder opened so.
//!
//! The same road reads one file beneath one folder, and writes one there
//! whole ([`read_beneath`], [`write_beneath`]), as an Arc's Memory is
//! (#3626).
//!
//! On Unix it goes by folder handles (`openat` with `O_NOFOLLOW`). Where
//! there is no fence, as on Windows, it goes by paths, a link passed over
//! or refused as it is seen.

use std::ffi::{OsStr, OsString};
use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::{Component, Path, PathBuf};

/// Copies each of `paths`, plain names beneath the folder `from`, to the
/// same place beneath `to`: a file whole, a folder with all in it, to
/// [`DEEPEST`] folders deep. What is not there, is a link, or is deeper,
/// copies nothing. A file already at its place is replaced only by one
/// that goes on from it, as a log or a transcript grows; one that is the
/// same, or goes on past the copy, stays. One that went another way
/// refuses the copy as `AlreadyExists`; a link, or what is neither a file
/// nor a folder, on the way to a place refuses it as `PermissionDenied`.
/// Each is looked at first, so nothing is written then, unless what it
/// copies from changes between the look and the copy. A failure says
/// with it where beneath `from` the copy was refused to open or list a
/// name, if there (#3812): none where it failed otherwise, as on the side
/// it copies to, out of handles, or reading a file that opened.
pub fn copy_beneath(
    from: &Path,
    to: &Path,
    paths: &[PathBuf],
) -> Result<(), (io::Error, Option<PathBuf>)> {
    let copied = || -> Result<(), Failed> {
        let (from, to) = (Dir::root(from)?, Dir::root(to)?);
        let paths: Vec<Vec<&OsStr>> = (paths.iter().map(PathBuf::as_path))
            .map(names)
            .collect::<Result<_, _>>()?;
        for write in [false, true] {
            for names in &paths {
                copy_path(&from, &to, names, write)?;
            }
        }
        Ok(())
    };
    copied().map_err(|Failed(error, at)| (error, at))
}

/// The file `path`, plain names beneath the folder `root`, read `most`
/// bytes at most: none when it, or a folder on the way, is not there. A
/// link, or what is no plain file or folder, on the way refuses it, and a
/// pipe in its place is never waited on.
pub fn read_beneath(root: &Path, path: &Path, most: u64) -> io::Result<Option<Vec<u8>>> {
    let names = names(path)?;
    let Some((last, before)) = names.split_last() else {
        return Err(io::Error::from(io::ErrorKind::InvalidInput));
    };
    let mut here = Dir::root(root)?;
    for name in before {
        match here.folder(name, false)? {
            Some(folder) => here = folder,
            None => return Ok(None),
        }
    }
    let Some(file) = here.file(last)? else {
        return Ok(None);
    };
    let mut bytes = Vec::new();
    file.take(most).read_to_end(&mut bytes)?;
    Ok(Some(bytes))
}

/// Writes `bytes` whole as the file `path`, plain names beneath the folder
/// `root`, its folders made: beside its place first, then put there. A
/// link, or what is no plain folder, on the way refuses it, so it never
/// writes where a link leads.
pub fn write_beneath(root: &Path, path: &Path, bytes: &[u8]) -> io::Result<()> {
    let names = names(path)?;
    let Some((last, before)) = names.split_last() else {
        return Err(io::Error::from(io::ErrorKind::InvalidInput));
    };
    let mut here = Dir::root(root)?;
    for name in before {
        here = (here.folder(name, true)?).ok_or_else(|| not_plain(name))?;
    }
    here.put(last, &mut io::Cursor::new(bytes))
}

/// The plain names of `path`, which leads nowhere else.
fn names(path: &Path) -> io::Result<Vec<&OsStr>> {
    (path.components())
        .map(|part| match part {
            Component::Normal(name) => Ok(name),
            _ => Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("{} is no path beneath a folder", path.display()),
            )),
        })
        .collect()
}

/// Copies what `names` leads to beneath `from` to the same place beneath
/// `to`, its folders made there when it `write`s; else it only looks.
fn copy_path(from: &Dir, to: &Dir, names: &[&OsStr], write: bool) -> Result<(), Failed> {
    let Some((last, before)) = names.split_last() else {
        return Ok(());
    };
    let (mut here, mut at): (Option<Dir>, PathBuf) = (None, PathBuf::new());
    for name in before {
        at.push(name);
        match (here.as_ref().unwrap_or(from).found(name)).map_err(unread(&at))? {
            Some(Found::Folder(folder)) => here = Some(folder),
            _ => return Ok(()),
        }
    }
    at.push(last);
    let found = here.as_ref().unwrap_or(from).found(last);
    let Some(found) = found.map_err(unread(&at))? else {
        return Ok(());
    };
    let (mut there, mut whole): (Option<Dir>, bool) = (None, true);
    for name in before {
        match there.as_ref().unwrap_or(to).folder(name, write)? {
            Some(folder) => there = Some(folder),
            // Nothing there yet: all of it is new, and looked at all the
            // same, so what cannot be read refuses it before any write.
            None => {
                whole = false;
                break;
            }
        }
    }
    let into = whole.then(|| there.as_ref().unwrap_or(to));
    copy_found(found, at, into, last, write)
}

/// How many folders deep a folder copied whole goes, it counted: Claude
/// Code keeps a session's sub-agents a level or two beneath it. A folder
/// deeper copies nothing, so a chain of folders an Agent made, one in
/// another, never holds the copy long, nor a handle open for each.
const DEEPEST: usize = 8;

/// Copies `found`, at `at` beneath the folder copied from, as `name` in
/// the folder `to`: a folder by walking it, each folder on the way down
/// held open while the names in it are copied, [`DEEPEST`] at most. With
/// no folder `to`, as it only looks where nothing is there yet, it walks
/// all the same, opening and listing what it would copy (#4231).
fn copy_found(
    found: Found,
    at: PathBuf,
    to: Option<&Dir>,
    name: &OsStr,
    write: bool,
) -> Result<(), Failed> {
    let folder = match found {
        Found::File(file) => return Ok(copy_file(file, to, name, write)?),
        Found::Folder(folder) => folder,
    };
    let into = folder_in(to, name, write)?;
    // Each folder on the way down: the names in it still to copy, it,
    // where it is, and where they go.
    let names = folder.names().map_err(unread(&at))?;
    let mut open = vec![(names, folder, at, into)];
    loop {
        let deep = open.len();
        let Some((names, folder, at, into)) = open.last_mut() else {
            return Ok(());
        };
        let Some(name) = names.pop() else {
            open.pop();
            continue;
        };
        let at = at.join(&name);
        let inner = match folder.found(&name).map_err(unread(&at))? {
            Some(Found::File(file)) => {
                copy_file(file, into.as_ref(), &name, write)?;
                continue;
            }
            Some(Found::Folder(inner)) if deep < DEEPEST => inner,
            _ => continue,
        };
        let inside = folder_in(into.as_ref(), &name, write)?;
        let names = inner.names().map_err(unread(&at))?;
        open.push((names, inner, at, inside));
    }
}

/// The folder `name` in `to`, made there when it `write`s; none with no
/// folder `to`.
fn folder_in(to: Option<&Dir>, name: &OsStr, write: bool) -> io::Result<Option<Dir>> {
    match to {
        Some(to) => to.folder(name, write),
        None => Ok(None),
    }
}

/// Copies the file `copy` as `name` in the folder `to`, when it goes in
/// place of the one there ([`replaces`]); with no folder `to`, it was
/// opened, which is all it looks at.
fn copy_file(mut copy: File, to: Option<&Dir>, name: &OsStr, write: bool) -> io::Result<()> {
    let Some(to) = to else {
        return Ok(());
    };
    if replaces(&mut copy, to.file(name)?)? && write {
        to.put(name, &mut copy)?;
    }
    Ok(())
}

/// Whether `copy` goes in place of `held`, the file at its place: when
/// there is none, or `held` stops short of it. Not when `held` is the
/// same, or goes on past it; and one that went another way is refused.
fn replaces(copy: &mut File, held: Option<File>) -> io::Result<bool> {
    let Some(mut held) = held else {
        return Ok(true);
    };
    let (long, short) = (copy.metadata()?.len(), held.metadata()?.len());
    if !same_start(copy, &mut held, long.min(short))? {
        return Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            "a file where the copy goes went another way",
        ));
    }
    Ok(short < long)
}

/// Whether the first `length` bytes of `a` and `b` are the same.
fn same_start(a: &mut File, b: &mut File, length: u64) -> io::Result<bool> {
    const CHUNK: usize = 64 * 1024;
    a.seek(SeekFrom::Start(0))?;
    b.seek(SeekFrom::Start(0))?;
    let (mut x, mut y) = (vec![0; CHUNK], vec![0; CHUNK]);
    let mut left = length;
    while left > 0 {
        let n = CHUNK.min(usize::try_from(left).unwrap_or(CHUNK));
        a.read_exact(&mut x[..n])?;
        b.read_exact(&mut y[..n])?;
        if x[..n] != y[..n] {
            return Ok(false);
        }
        left -= n as u64;
    }
    Ok(true)
}

/// A copy's failure, and where beneath the folder it copies from it
/// could not open or list a name, if there.
struct Failed(io::Error, Option<PathBuf>);

impl From<io::Error> for Failed {
    fn from(error: io::Error) -> Self {
        Self(error, None)
    }
}

/// A failure of opening or listing `path` beneath the folder copied from:
/// its, where the system refused it; else no file's, as of a system out
/// of handles.
fn unread(path: &Path) -> impl FnOnce(io::Error) -> Failed + '_ {
    move |error| {
        let refused = error.kind() == io::ErrorKind::PermissionDenied;
        Failed(error, refused.then(|| path.to_owned()))
    }
}

/// What a name in a folder is, opened.
pub enum Found {
    File(File),
    Folder(Dir),
}

/// A name for a file written beside its place, before it is put there:
/// one of its own, so two copies that write the same file at once, as a
/// fork's move and its source's, never write or take away each other's.
pub(super) fn part() -> OsString {
    format!(".{}.part", uuid::Uuid::new_v4()).into()
}

/// A link, or what is neither a file nor a folder, where the copy goes.
fn not_plain(name: &OsStr) -> io::Error {
    io::Error::new(
        io::ErrorKind::PermissionDenied,
        format!("{} is a link or no plain file or folder", name.display()),
    )
}

#[cfg(unix)]
pub use unix::Dir;

#[cfg(unix)]
mod unix {
    use super::{Found, not_plain, part};
    use rustix::fs::{AtFlags, Mode, OFlags};
    use rustix::io::Errno;
    use std::ffi::{OsStr, OsString};
    use std::fs::File;
    use std::io;
    use std::os::fd::OwnedFd;
    use std::os::unix::ffi::OsStrExt;
    use std::path::Path;

    /// How a name is opened to be read: through no link, and never
    /// waiting, as on a pipe put in a file's place.
    const READ: OFlags = OFlags::RDONLY
        .union(OFlags::NOFOLLOW)
        .union(OFlags::NONBLOCK)
        .union(OFlags::CLOEXEC);
    const FOLDER: OFlags = READ.union(OFlags::DIRECTORY);

    /// A folder, opened once: each name in it is opened from here.
    pub struct Dir(OwnedFd);

    impl Dir {
        /// The folder at `path`, one of Banda's own.
        pub fn root(path: &Path) -> io::Result<Dir> {
            let flags = OFlags::RDONLY | OFlags::DIRECTORY | OFlags::CLOEXEC;
            Ok(Dir(rustix::fs::open(path, flags, Mode::empty())?))
        }

        /// `name` in it, a file or a folder; none when it is not there,
        /// or is a link or neither.
        pub fn found(&self, name: &OsStr) -> io::Result<Option<Found>> {
            let opened = match rustix::fs::openat(&self.0, name, READ, Mode::empty()) {
                Err(Errno::NOENT | Errno::LOOP | Errno::NXIO) => return Ok(None),
                opened => File::from(opened?),
            };
            let kind = opened.metadata()?.file_type();
            Ok(if kind.is_dir() {
                Some(Found::Folder(Dir(OwnedFd::from(opened))))
            } else if kind.is_file() {
                Some(Found::File(opened))
            } else {
                None
            })
        }

        /// The folder `name` in it, made first when it `make`s; none when
        /// it is not there and is not made. A link or a file in its place
        /// is refused.
        pub fn folder(&self, name: &OsStr, make: bool) -> io::Result<Option<Dir>> {
            match rustix::fs::openat(&self.0, name, FOLDER, Mode::empty()) {
                Ok(folder) => return Ok(Some(Dir(folder))),
                Err(Errno::NOENT) if make => {}
                Err(Errno::NOENT) => return Ok(None),
                Err(Errno::LOOP | Errno::NOTDIR) => return Err(not_plain(name)),
                Err(error) => return Err(error.into()),
            }
            let mode = Mode::RWXU | Mode::RWXG | Mode::RWXO;
            match rustix::fs::mkdirat(&self.0, name, mode) {
                Ok(()) | Err(Errno::EXIST) => {}
                Err(error) => return Err(error.into()),
            }
            match rustix::fs::openat(&self.0, name, FOLDER, Mode::empty()) {
                Err(Errno::LOOP | Errno::NOTDIR) => Err(not_plain(name)),
                opened => Ok(Some(Dir(opened?))),
            }
        }

        /// The file `name` in it, if one is there. A link or a folder in
        /// its place is refused.
        pub fn file(&self, name: &OsStr) -> io::Result<Option<File>> {
            let opened = match rustix::fs::openat(&self.0, name, READ, Mode::empty()) {
                Err(Errno::NOENT) => return Ok(None),
                Err(Errno::LOOP | Errno::NXIO) => return Err(not_plain(name)),
                opened => File::from(opened?),
            };
            match opened.metadata()?.is_file() {
                true => Ok(Some(opened)),
                false => Err(not_plain(name)),
            }
        }

        /// The names in it.
        pub fn names(&self) -> io::Result<Vec<OsString>> {
            let mut names = Vec::new();
            for entry in rustix::fs::Dir::read_from(&self.0)? {
                let name = OsStr::from_bytes(entry?.file_name().to_bytes()).to_owned();
                if name != "." && name != ".." {
                    names.push(name);
                }
            }
            Ok(names)
        }

        /// Writes `from` whole as `name` in it: made beside its place, by a
        /// name of its own made there alone, then put in place.
        pub fn put(&self, name: &OsStr, from: &mut (impl io::Read + io::Seek)) -> io::Result<()> {
            let part = part();
            let flags =
                OFlags::WRONLY | OFlags::CREATE | OFlags::EXCL | OFlags::NOFOLLOW | OFlags::CLOEXEC;
            let mode = Mode::RUSR | Mode::WUSR | Mode::RGRP | Mode::WGRP | Mode::ROTH | Mode::WOTH;
            let mut file = File::from(rustix::fs::openat(&self.0, &part, flags, mode)?);
            let put = (|| {
                from.seek(io::SeekFrom::Start(0))?;
                io::copy(from, &mut file)?;
                Ok(rustix::fs::renameat(&self.0, &part, &self.0, name)?)
            })();
            if put.is_err() {
                let _ = rustix::fs::unlinkat(&self.0, &part, AtFlags::empty());
            }
            put
        }
    }
}

#[cfg(not(unix))]
pub use paths::Dir;

#[cfg(not(unix))]
mod paths {
    use super::{Found, not_plain, part};
    use std::ffi::{OsStr, OsString};
    use std::fs::File;
    use std::io;
    use std::path::{Path, PathBuf};

    /// A folder, by its path.
    pub struct Dir(PathBuf);

    impl Dir {
        pub fn root(path: &Path) -> io::Result<Dir> {
            match std::fs::metadata(path)?.is_dir() {
                true => Ok(Dir(path.to_owned())),
                false => Err(io::Error::from(io::ErrorKind::NotADirectory)),
            }
        }

        pub fn found(&self, name: &OsStr) -> io::Result<Option<Found>> {
            let path = self.0.join(name);
            let kind = match std::fs::symlink_metadata(&path) {
                Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
                found => found?.file_type(),
            };
            Ok(if kind.is_dir() {
                Some(Found::Folder(Dir(path)))
            } else if kind.is_file() {
                Some(Found::File(File::open(path)?))
            } else {
                None
            })
        }

        pub fn folder(&self, name: &OsStr, make: bool) -> io::Result<Option<Dir>> {
            let path = self.0.join(name);
            match std::fs::symlink_metadata(&path) {
                Ok(found) if found.is_dir() => Ok(Some(Dir(path))),
                Ok(_) => Err(not_plain(name)),
                Err(e) if e.kind() == io::ErrorKind::NotFound && make => {
                    std::fs::create_dir(&path)?;
                    Ok(Some(Dir(path)))
                }
                Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
                Err(e) => Err(e),
            }
        }

        pub fn file(&self, name: &OsStr) -> io::Result<Option<File>> {
            let path = self.0.join(name);
            match std::fs::symlink_metadata(&path) {
                Ok(found) if found.is_file() => Ok(Some(File::open(path)?)),
                Ok(_) => Err(not_plain(name)),
                Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
                Err(e) => Err(e),
            }
        }

        pub fn names(&self) -> io::Result<Vec<OsString>> {
            std::fs::read_dir(&self.0)?
                .map(|entry| entry.map(|entry| entry.file_name()))
                .collect()
        }

        pub fn put(&self, name: &OsStr, from: &mut (impl io::Read + io::Seek)) -> io::Result<()> {
            let part = self.0.join(part());
            let mut file = File::create_new(&part)?;
            let put = (|| {
                from.seek(io::SeekFrom::Start(0))?;
                io::copy(from, &mut file)?;
                drop(file);
                super::super::rename(&part, &self.0.join(name))
            })();
            if put.is_err() {
                let _ = super::super::remove_left(&part);
            }
            put
        }
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::os::unix::fs::symlink;

    /// Two of Banda's folders, and one beside them the fence hides.
    fn places() -> (tempfile::TempDir, PathBuf, PathBuf, PathBuf) {
        let t = tempfile::tempdir().unwrap();
        let [from, to, hidden] = ["from", "to", "hidden"].map(|name| t.path().join(name));
        for folder in [&from, &to, &hidden] {
            std::fs::create_dir(folder).unwrap();
        }
        std::fs::write(hidden.join("secret"), "secret").unwrap();
        (t, from, to, hidden)
    }

    fn write(path: PathBuf, text: &str) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    fn read(path: PathBuf) -> String {
        std::fs::read_to_string(path).unwrap()
    }

    fn paths(names: &[&str]) -> Vec<PathBuf> {
        names.iter().map(PathBuf::from).collect()
    }

    #[test]
    fn a_file_and_a_folder_go_whole_and_a_file_there_is_replaced_only_by_one_that_goes_on_from_it()
    {
        let (_t, from, to, _) = places();
        write(from.join("s/a.jsonl"), "one\ntwo\n");
        write(from.join("s/b/c.jsonl"), "sub\n");
        write(from.join("grown"), "one\ntwo\n");
        write(to.join("grown"), "one\n");
        write(from.join("past"), "one\n");
        write(to.join("past"), "one\ntwo\n");
        let copied = paths(&["s", "grown", "past", "gone/x"]);
        copy_beneath(&from, &to, &copied).unwrap();
        assert_eq!(read(to.join("s/a.jsonl")), "one\ntwo\n");
        assert_eq!(read(to.join("s/b/c.jsonl")), "sub\n");
        assert_eq!(read(to.join("grown")), "one\ntwo\n", "it went on here");
        assert_eq!(read(to.join("past")), "one\ntwo\n", "it went on there");
        assert!(!to.join("gone").exists(), "nothing for what is not there");
        for left in std::fs::read_dir(&to).unwrap() {
            let name = left.unwrap().file_name().into_string().unwrap();
            assert!(!name.ends_with(".part"), "{name} is left");
        }

        // One that went another way refuses the copy before any is written.
        write(from.join("new"), "new\n");
        write(from.join("apart"), "one\nthree\n");
        write(to.join("apart"), "one\ntwo\n");
        let (refused, _) = copy_beneath(&from, &to, &paths(&["new", "apart"])).unwrap_err();
        assert_eq!(refused.kind(), io::ErrorKind::AlreadyExists);
        assert!(!to.join("new").exists());
        assert_eq!(read(to.join("apart")), "one\ntwo\n");
        assert!(copy_beneath(&from, &to, &paths(&["../x"])).is_err());
    }

    /// A name it cannot open where it copies from is said, beneath that
    /// folder, before anything is written, where none of it is yet too
    /// (#4231); a failure where it copies to says none (#3812).
    #[test]
    fn a_copy_says_what_it_could_not_read_and_nothing_of_where_it_writes() {
        use std::os::unix::fs::PermissionsExt as _;
        let (_t, from, to, _) = places();
        let mode = std::fs::Permissions::from_mode;
        write(from.join("s/b/shut"), "no one reads it");
        std::fs::set_permissions(from.join("s/b/shut"), mode(0o000)).unwrap();
        if std::fs::read(from.join("s/b/shut")).is_ok() {
            return; // Root reads all.
        }
        let unread =
            |copied: &[&str], to: &Path| copy_beneath(&from, to, &paths(copied)).unwrap_err();
        let (refused, at) = unread(&["s"], &to);
        assert_eq!(refused.kind(), io::ErrorKind::PermissionDenied);
        assert_eq!(at.as_deref(), Some(Path::new("s/b/shut")));
        // Looked at first, though none of it is there yet: nothing is
        // written (#4231).
        assert!(!to.join("s").exists());
        let (_, at) = unread(&["s/b/shut"], &to);
        assert_eq!(at.as_deref(), Some(Path::new("s/b/shut")));
        let (_, at) = unread(&["s/b"], &to);
        assert_eq!(at.as_deref(), Some(Path::new("s/b/shut")));
        assert!(!to.join("s").exists());
        std::fs::set_permissions(from.join("s/b/shut"), mode(0o600)).unwrap();
        std::fs::set_permissions(from.join("s/b"), mode(0o000)).unwrap();
        let (_, at) = unread(&["s"], &to);
        std::fs::set_permissions(from.join("s/b"), mode(0o700)).unwrap();
        assert_eq!(at.as_deref(), Some(Path::new("s/b")));

        write(from.join("f"), "mine");
        std::fs::create_dir(to.join("in")).unwrap();
        std::fs::set_permissions(to.join("in"), mode(0o500)).unwrap();
        let (_, at) = unread(&["f"], &to.join("in"));
        std::fs::set_permissions(to.join("in"), mode(0o700)).unwrap();
        assert_eq!(at, None);
    }

    #[test]
    fn a_link_where_it_copies_from_is_passed_over_and_never_read() {
        let (_t, from, to, hidden) = places();
        symlink(hidden.join("secret"), from.join("file")).unwrap();
        symlink(&hidden, from.join("folder")).unwrap();
        std::fs::create_dir(from.join("s")).unwrap();
        symlink(hidden.join("secret"), from.join("s/inside")).unwrap();
        write(from.join("s/kept"), "kept");
        let copied = paths(&["file", "folder/secret", "folder", "s"]);
        copy_beneath(&from, &to, &copied).unwrap();
        assert!(!to.join("file").exists());
        assert!(!to.join("folder").exists());
        assert!(!to.join("s/inside").exists());
        assert_eq!(read(to.join("s/kept")), "kept");
    }

    #[test]
    fn a_link_where_it_copies_to_refuses_the_copy_and_nothing_lands_beyond_it() {
        let (_t, from, to, hidden) = places();
        write(from.join("s/a"), "mine");
        write(from.join("f"), "mine");
        let planted = [
            ("s", hidden.clone()),
            ("f", hidden.join("secret")),
            ("f.part", hidden.join("secret")),
        ];
        for (name, target) in planted {
            symlink(&target, to.join(name)).unwrap();
            let copied = paths(&[if name == "s" { "s/a" } else { "f" }]);
            let refused = copy_beneath(&from, &to, &copied);
            if name == "f.part" {
                // The part has a name of its own, and the link is let be.
                refused.unwrap();
                assert_eq!(read(to.join("f")), "mine");
                assert!(to.join("f.part").is_symlink());
                std::fs::remove_file(to.join("f")).unwrap();
            } else {
                assert!(refused.is_err(), "{name}");
                std::fs::remove_file(to.join(name)).unwrap();
            }
            assert_eq!(read(hidden.join("secret")), "secret", "{name}");
            assert!(!hidden.join("a").exists(), "{name}");
        }
    }

    #[test]
    fn a_folder_goes_only_as_deep_as_a_sessions_and_what_is_deeper_copies_nothing() {
        let (_t, from, to, _) = places();
        // A chain of folders one in another, past the deepest a copy goes.
        let deep = |levels: usize| -> PathBuf { std::iter::repeat_n("a", levels).collect() };
        write(from.join("s").join(deep(DEEPEST - 1)).join("f"), "kept");
        write(from.join("s").join(deep(DEEPEST + 2)).join("f"), "deep");
        copy_beneath(&from, &to, &paths(&["s"])).unwrap();
        assert_eq!(read(to.join("s").join(deep(DEEPEST - 1)).join("f")), "kept");
        assert!(!to.join("s").join(deep(DEEPEST)).exists());
    }

    #[test]
    fn one_file_is_read_and_written_beneath_a_folder_through_no_link() {
        let (_t, from, _, hidden) = places();
        let at = Path::new("a/b/f.md");
        write_beneath(&from, at, b"first").unwrap();
        write_beneath(&from, at, b"second").unwrap();
        assert_eq!(read(from.join(at)), "second");
        let most = read_beneath(&from, at, 3).unwrap();
        assert_eq!(most.as_deref(), Some(&b"sec"[..]), "no more than asked");
        assert_eq!(read_beneath(&from, Path::new("a/none"), 9).unwrap(), None);
        // A link to what the fence hides refuses a read, on the way or in
        // the file's place, and a write on the way.
        symlink(&hidden, from.join("a/out")).unwrap();
        symlink(hidden.join("secret"), from.join("a/b/s")).unwrap();
        assert!(read_beneath(&from, Path::new("a/out/secret"), 9).is_err());
        assert!(read_beneath(&from, Path::new("a/b/s"), 9).is_err());
        assert!(write_beneath(&from, Path::new("a/out/new"), b"x").is_err());
        write_beneath(&from, Path::new("a/b/s"), b"x").unwrap();
        assert_eq!(
            read(hidden.join("secret")),
            "secret",
            "the link was replaced"
        );
        assert!(!hidden.join("new").exists());
        assert!(write_beneath(&from, Path::new("../x"), b"x").is_err());
    }
}
