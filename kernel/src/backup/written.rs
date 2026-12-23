//! A Project's file as it is written: its entries, in the order a restore
//! reads them.

use super::{BUNDLE, CONTENTS, Contents, DATA, STORE, stays_out};
use crate::project::{MANIFEST, Manifest};
use crate::{Error, now_ms};
use banda_system::kernel::{Dir, Found};
use rusqlite::{Connection, MAIN_DB};
use std::collections::HashSet;
use std::fs::File;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

/// Writes a Project's file to `to`, unsealed: `contents` first, then the
/// Project's manifest, its store, its folder's bundle, and its `data`: what
/// its modules keep of it elsewhere, and its own folder, of which a file
/// the first has too stays out.
pub(super) fn write(
    contents: &Contents,
    manifest: &Manifest,
    mut store: Connection,
    data: [&Path; 2],
    bundle: Option<&Path>,
    stays: &[String],
    to: impl Write,
) -> Result<(), Error> {
    let mut tar = tar::Builder::new(zstd::Encoder::new(to, 0)?);
    let said = serde_json::to_vec(contents)?;
    entry(&mut tar, Path::new(CONTENTS), &said)?;
    let own = Path::new(DATA).join(MANIFEST);
    entry(&mut tar, &own, &serde_json::to_vec_pretty(manifest)?)?;
    entry(&mut tar, Path::new(STORE), &store.serialize(MAIN_DB)?)?;
    drop(store);
    if let Some(bundle) = bundle {
        file(&mut tar, Path::new(BUNDLE), File::open(bundle)?)?;
    }
    let mut had = HashSet::new();
    for data in data {
        let data = Dir::root(data)?;
        for name in data.names()? {
            if !stays_out(&name.to_string_lossy(), stays) {
                let at = Path::new(DATA).join(&name);
                walk(&mut tar, &at, data.found(&name)?, &mut had)?;
            }
        }
    }
    tar.into_inner()?.finish()?.flush()?;
    Ok(())
}

/// Adds what was `found` as `name`: a folder with what it holds, or a
/// file. Each name is opened from its folder through no link, and never
/// waits on what is no file (`host::Dir`): an Agent writes in a Project's
/// data. What is gone as it is met is passed over, as is a link: an App
/// goes on removing what it keeps as the file is made. So is a file the
/// tar `had` already.
fn walk<W: Write>(
    tar: &mut tar::Builder<W>,
    name: &Path,
    found: Option<Found>,
    had: &mut HashSet<PathBuf>,
) -> io::Result<()> {
    match found {
        None => Ok(()),
        Some(Found::File(opened)) => match had.insert(name.to_owned()) {
            true => file(tar, name, opened),
            false => Ok(()),
        },
        Some(Found::Folder(folder)) => {
            let mut header = tar::Header::new_gnu();
            header.set_entry_type(tar::EntryType::Directory);
            header.set_mode(0o755);
            header.set_size(0);
            tar.append_data(&mut header, name, io::empty())?;
            for inside in folder.names()? {
                walk(tar, &name.join(&inside), folder.found(&inside)?, had)?;
            }
            Ok(())
        }
    }
}

/// Adds the file `opened` as `name`, as long as it was when it was
/// opened: what is written to it after is not in it, and what it lost is
/// zeros.
fn file<W: Write>(tar: &mut tar::Builder<W>, name: &Path, opened: File) -> io::Result<()> {
    let found = opened.metadata()?;
    let mut header = tar::Header::new_gnu();
    header.set_metadata_in_mode(&found, tar::HeaderMode::Complete);
    let size = found.len();
    let bytes = opened.take(size).chain(io::repeat(0)).take(size);
    tar.append_data(&mut header, name, bytes)
}

/// Adds `bytes` as `name`.
pub(super) fn entry<W: Write>(
    tar: &mut tar::Builder<W>,
    name: &Path,
    bytes: &[u8],
) -> io::Result<()> {
    let mut header = tar::Header::new_gnu();
    header.set_mode(0o644);
    header.set_size(bytes.len() as u64);
    header.set_mtime(u64::try_from(now_ms() / 1000).unwrap_or_default());
    tar.append_data(&mut header, name, bytes)
}
