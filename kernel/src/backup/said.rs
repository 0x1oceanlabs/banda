//! What a Project's file says it holds, read from its first entries, and
//! which of its names may land.

use super::{CONTENTS, Contents, DATA, FORMAT, Held, STORE, gone, laid, not_one, stays_out};
use crate::project::{Aside, DATABASE, MANIFEST, Manifest};
use crate::{Error, ProjectId, Refusal};
use banda_system::kernel::Dir;
use serde::Deserialize;
use std::io::{self, Read};
use std::path::{Component, Path};

/// The version a file's manifest says, read before the rest of it: a
/// newer format may say the rest otherwise.
#[derive(Deserialize)]
struct Version {
    format: u32,
    #[serde(default)]
    made_by: Option<String>,
}

/// When an opened file `from` was made, and its Project, as its first
/// entry says, and that Project's own manifest, the next one: the rest of
/// it is not read.
pub(crate) fn contents(from: impl Read) -> Result<(i64, Held, Manifest), Refusal> {
    let mut tar = tar::Archive::new(zstd::Decoder::new(from).map_err(not_one)?);
    let mut entries = tar.entries().map_err(not_one)?;
    let contents = said(&next(&mut entries, CONTENTS)?)?;
    let held = contents
        .projects
        .into_iter()
        .next()
        .ok_or_else(|| not_one(()))?;
    let own = own(&mut entries)?;
    Ok((contents.made_at, held, own))
}

/// The store of the opened file `from`, its third entry, which holds its
/// log: written aside in `projects`, to be read, and gone with the answer.
/// The rest of the file is not read.
pub(crate) fn log_in(from: impl Read, projects: &Path) -> Result<Aside, Error> {
    let mut tar = tar::Archive::new(zstd::Decoder::new(from).map_err(not_one)?);
    let mut entries = tar.entries().map_err(not_one)?;
    next(&mut entries, CONTENTS)?;
    let mut manifest = own(&mut entries)?;
    // Beside the Project it may be of.
    manifest.id = ProjectId::new();
    let mut entry = named(&mut entries, STORE)?;
    if entry.header().entry_type() != tar::EntryType::Regular {
        return Err(not_one(()).into());
    }
    Aside::write(projects, &manifest, |into| {
        laid(&mut entry, &into.join(DATABASE))
    })
}

/// The manifest of a file's Project, its next entry.
pub(super) fn own<R: Read>(entries: &mut tar::Entries<'_, R>) -> Result<Manifest, Refusal> {
    let own = next(entries, &format!("{DATA}/{MANIFEST}"))?;
    serde_json::from_slice(&own).map_err(not_one)
}

/// The next entry of a file, which is `name`, read whole.
pub(super) fn next<R: Read>(
    entries: &mut tar::Entries<'_, R>,
    name: &str,
) -> Result<Vec<u8>, Refusal> {
    let mut bytes = Vec::new();
    let mut entry = named(entries, name)?;
    entry.read_to_end(&mut bytes).map_err(not_one)?;
    Ok(bytes)
}

/// The next entry of a file, which is `name`.
fn named<'a, R: Read>(
    entries: &mut tar::Entries<'a, R>,
    name: &str,
) -> Result<tar::Entry<'a, R>, Refusal> {
    let entry = entries.next().transpose().map_err(not_one)?;
    let entry = entry.ok_or_else(|| not_one(()))?;
    match entry.path().is_ok_and(|path| path == Path::new(name)) {
        true => Ok(entry),
        false => Err(not_one(())),
    }
}

/// A file's first entry, `said`, as what it holds; refused where a newer
/// Banda wrote it.
pub(super) fn said(said: &[u8]) -> Result<Contents, Refusal> {
    let version: Version = serde_json::from_slice(said).map_err(not_one)?;
    if version.format > FORMAT {
        return Err(Refusal::invalid(format!(
            "This file was made by Banda {}, newer than this Banda's {}: update Banda here to read it.",
            version.made_by.as_deref().unwrap_or("?"),
            crate::version()
        )));
    }
    serde_json::from_slice(said).map_err(not_one)
}

/// Whether the first name of `inside`, a path in the data folder, stays
/// out of a Project's file.
pub(super) fn kept_out(inside: &Path, stays: &[String]) -> bool {
    let first = inside.components().next();
    first.is_some_and(|first| stays_out(&first.as_os_str().to_string_lossy(), stays))
}

/// Takes from `landed`, a Project's data as a file left it, what stays out of
/// one and is there still: by a name the disk made of another, as Windows
/// does of one with a dot at its end.
pub(super) fn let_out(landed: &Path, stays: &[String]) -> io::Result<()> {
    // All of them first: some disks pass one over as another goes.
    for name in Dir::root(landed)?.names()? {
        if stays_out(&name.to_string_lossy(), stays) {
            gone(&landed.join(name))?;
        }
    }
    Ok(())
}

/// Whether `path` names something inside the folder it is joined to, and
/// is not that folder.
pub(super) fn within(path: &Path) -> bool {
    let mut parts = path.components().peekable();
    parts.peek().is_some() && parts.all(|part| matches!(part, Component::Normal(_)))
}
