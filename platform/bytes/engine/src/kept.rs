//! The files Banda keeps for a Person's drop (ADR 0015, decision 5;
//! #4600): a file dropped on a Thread or on a terminal, or a long text
//! pasted, is copied into the Project's data as
//! `projects/<id>/files/<ID>/<name>` (ADR 0026), out of the Project's
//! folder and so out of git, and named by its absolute path: a message
//! writes it as `@path`, a terminal types it. A Thread's session has that
//! folder as an extra root, so its Agent reads it as it reads any file of
//! the Project, only as far as it needs to.
//!
//! One place keeps them, whatever the file was dropped on: `bytes.keep`.
//! Nothing removes a kept file but its Project's removal; a move of a
//! Task carries the ones its messages name.

use crate::{Bytes, Issued};
use banda_kernel::{Call, Refusal};
use base64::Engine;
use base64::engine::general_purpose::STANDARD as BASE64;
use serde::{Deserialize, Serialize};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use ts_rs::TS;

/// The use a ticket for a kept file's bytes is for.
const KEEP: &str = "keep";

const MB: usize = 1024 * 1024;

/// The largest file Banda keeps.
const LARGEST: usize = 20 * MB;

/// The folder of the kept files of the Project whose data is in `data`.
pub fn folder(data: &Path) -> PathBuf {
    data.join("files")
}

/// Whether a file of `size` bytes may be kept.
fn may_keep(size: u64) -> Result<(), Refusal> {
    if size > LARGEST as u64 {
        return Err(Refusal::invalid(format!(
            "A file can be at most {} MB.",
            LARGEST / MB
        )));
    }
    Ok(())
}

/// The name a kept file is given, from the name it came with: its last
/// part, with no letter a Windows name may not hold, its spaces dashes,
/// so `@` reads its path back whole and it stays in its folder; refused
/// if it has no name left.
pub fn kept_name(name: &str) -> Result<String, Refusal> {
    let last = name.rsplit(['/', '\\']).next().unwrap_or_default();
    let kept: String = last
        .chars()
        // No letter a Windows name may not hold: `C:x` joined would leave
        // the folder for a path of its own.
        .filter(|c| !c.is_control() && !"@:<>\"|?*".contains(*c))
        .map(|c| if c.is_whitespace() { '-' } else { c })
        .take(120)
        .collect();
    if kept.trim_matches('.').is_empty() {
        return Err(Refusal::invalid("A file needs a name."));
    }
    Ok(kept)
}

/// Keeps `bytes` as a file named `name` for the Project whose data is in
/// `data`, whole or not at all; answers its absolute path.
pub async fn keep(data: &Path, name: String, bytes: Vec<u8>) -> io::Result<String> {
    let path = folder(data)
        .join(uuid::Uuid::now_v7().to_string())
        .join(name);
    let written = path.clone();
    tokio::task::spawn_blocking(move || {
        if let Some(folder) = written.parent() {
            std::fs::create_dir_all(folder)?;
        }
        let new = banda_system::host::NewFile::at(&written)?;
        new.writer()?.write_all(&bytes)?;
        new.keep().map(drop)
    })
    .await
    .map_err(io::Error::other)??;
    Ok(path.display().to_string())
}

/// What `bytes.upload` is asked: how many bytes a file to keep has.
#[derive(Deserialize, TS, schemars::JsonSchema)]
#[ts(export, export_to = "bytes/")]
pub struct Upload {
    #[ts(type = "number")]
    pub size: u64,
}

/// What `bytes.keep` is asked: the file's name, and its bytes in base64
/// as `data` or sent up by the token `bytes`: one of them.
#[derive(Deserialize, TS, schemars::JsonSchema)]
#[ts(export, export_to = "bytes/")]
pub struct Keep {
    pub name: String,
    #[serde(default)]
    #[ts(optional)]
    pub data: Option<String>,
    #[serde(default)]
    #[ts(optional)]
    pub bytes: Option<String>,
}

/// Where a kept file is: its absolute path on the machine, which a
/// message writes as `@path` and a terminal types.
#[derive(Clone, Debug, Serialize, Deserialize, TS)]
#[ts(export, export_to = "bytes/")]
pub struct Kept {
    pub path: String,
}

impl Bytes {
    /// A ticket for `call`'s window to send up a file of `size` bytes for
    /// `bytes.keep`, at most what it keeps.
    pub async fn keep_ticket(&self, call: &Call, size: u64) -> Result<Issued, Refusal> {
        may_keep(size)?;
        self.ticket(call, KEEP, size).await
    }

    pub(crate) async fn upload(
        &self,
        call: Call,
        Upload { size }: Upload,
    ) -> Result<Issued, Refusal> {
        self.keep_ticket(&call, size).await
    }

    /// Keeps the file `call` sends in its Project's data, whatever it was
    /// dropped on, and answers its path.
    pub async fn keep(
        &self,
        call: Call,
        Keep { name, data, bytes }: Keep,
    ) -> Result<Kept, Refusal> {
        // Refused before bytes sent up are taken, so they are not lost.
        let name = kept_name(&name)?;
        let bytes = match (data, bytes) {
            (Some(data), None) => BASE64
                .decode(data.as_bytes())
                .map_err(|_| Refusal::invalid("The file's bytes are not base64."))?,
            (None, Some(token)) => self.take(&call, &token, KEEP).await?,
            _ => {
                return Err(Refusal::invalid(
                    "The bytes come in base64 as `data`, or sent up as `bytes`: one of them.",
                ));
            }
        };
        may_keep(bytes.len() as u64)?;
        let path = keep(call.project().data(), name, bytes)
            .await
            .map_err(banda_kernel::Error::from)?;
        Ok(Kept { path })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn a_kept_file_is_in_the_projects_data_by_its_name() {
        let data = tempfile::tempdir().unwrap();
        let path = keep(data.path(), "notes.md".into(), b"# hi".to_vec())
            .await
            .unwrap();
        assert!(Path::new(&path).starts_with(folder(data.path())));
        assert!(Path::new(&path).ends_with("notes.md"));
        let folder = PathBuf::from(&path);
        assert_eq!(std::fs::read(&folder).unwrap(), b"# hi");
        let parent = folder.parent().unwrap();
        assert_eq!(std::fs::read_dir(parent).unwrap().count(), 1);
    }

    #[test]
    fn a_kept_file_is_named_so_its_path_reads_back_whole() {
        let name = kept_name;
        assert_eq!(name("notes.md").unwrap(), "notes.md");
        assert_eq!(name("/home/me/My Notes.txt").unwrap(), "My-Notes.txt");
        assert_eq!(name("C:\\work\\a@b.rs").unwrap(), "ab.rs");
        assert_eq!(name("C:x.txt").unwrap(), "Cx.txt");
        assert_eq!(name("a<b>|c?*\"d.md").unwrap(), "abcd.md");
        assert!(name(":").is_err());
        assert!(name("..").is_err());
        assert!(name("dir/").is_err());
        assert!(may_keep(LARGEST as u64).is_ok());
        assert!(may_keep(LARGEST as u64 + 1).is_err());
    }
}
