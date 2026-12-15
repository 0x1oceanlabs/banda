//! Files of the Person's own device given a page in a machine's tab
//! (#3618): a picture they paste there, a file they drop from their file
//! manager. Their bytes come from the window a piece at a time into a
//! folder of the tab's own, out of every Project, which this module alone
//! writes; it goes as the tab goes, and at the engine's start, as no tab
//! outlives the engine.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use banda_kernel::{Call, Refusal};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

const MB: u64 = 1024 * 1024;
/// The most a file given a page may hold.
pub const FILE: u64 = 50 * MB;
/// The most the files given a tab's pages hold together.
pub const TAB: u64 = 200 * MB;
/// The most a piece carries, as Files' carry has it.
const PIECE: usize = 512 * 1024;

/// What `browser.put_file` takes: a piece of a file of the Person's
/// device for the pages of a machine's tab.
#[derive(Clone, Debug, Serialize, Deserialize, TS, schemars::JsonSchema)]
#[ts(export, export_to = "browser/")]
pub struct PutFile {
    pub tab: u32,
    /// The file's name in the window: letters, digits and `-`. An input
    /// gives the page the file by it (`given`).
    pub job: String,
    /// The file's own name, which the page hears: the engine keeps only
    /// its last part, and a name the tab has taken gets a number.
    pub name: String,
    /// The byte of the file the piece starts at: the first is 0, each
    /// next one where the one before ended.
    #[ts(type = "number")]
    pub at: u64,
    /// The piece, base64: 512 KiB at most.
    pub data: String,
}

/// The folder of the files given each tab, and which file each job is.
#[derive(Default)]
pub(crate) struct Given {
    /// None in a Banda, or a test, that keeps no such files.
    folder: Option<PathBuf>,
    jobs: Mutex<HashMap<(u32, String), PathBuf>>,
}

impl Given {
    /// The files given tabs in `folder`. What is there now is of tabs of
    /// an engine before this one, all gone: it goes.
    pub fn in_folder(folder: PathBuf) -> Given {
        if let Err(error) = std::fs::remove_dir_all(&folder)
            && error.kind() != std::io::ErrorKind::NotFound
        {
            tracing::warn!("could not empty {}: {error}", folder.display());
        }
        Given {
            folder: Some(folder),
            jobs: Mutex::default(),
        }
    }

    /// The folder of the files given `tab`, which may not be there yet.
    fn of_tab(&self, tab: u32) -> Option<PathBuf> {
        Some(self.folder.as_ref()?.join(tab.to_string()))
    }

    /// Keeps a piece of the file `put.job` for the tab: its first makes
    /// the file under its own name in a folder of the job's in the tab's.
    /// Answers the file's whole path. The rule is `files.take_piece`'s,
    /// and the shared piece keeper of #3597 is to take it over.
    pub async fn put(&self, put: PutFile) -> Result<String, Refusal> {
        use base64::Engine as _;
        let folder = (self.of_tab(put.tab))
            .ok_or_else(|| Refusal::app_unavailable("This Banda keeps no files for a page."))?;
        if put.job.is_empty()
            || put.job.len() > 64
            || !(put.job.chars()).all(|c| c.is_ascii_alphanumeric() || c == '-')
        {
            return Err(Refusal::invalid("A job is letters, digits and - only."));
        }
        let piece = (put.data.len() <= PIECE.div_ceil(3) * 4)
            .then(|| base64::engine::general_purpose::STANDARD.decode(&put.data))
            .ok_or_else(|| Refusal::invalid("A piece is 512 KiB at most."))?
            .map_err(|_| Refusal::invalid("A piece is base64."))?;
        let key = (put.tab, put.job.clone());
        let known = self.jobs.lock().unwrap().get(&key).cloned();
        let kept = tokio::task::spawn_blocking(move || {
            keep(&folder, &put.job, known, &put.name, put.at, &piece)
        })
        .await
        .map_err(|_| Refusal::internal())?;
        // A file refused is given again whole, under another job.
        let mut jobs = self.jobs.lock().unwrap();
        let kept = kept.inspect_err(|_| drop(jobs.remove(&key)))?;
        let path = kept.to_string_lossy().into_owned();
        jobs.insert(key, kept);
        Ok(path)
    }

    /// The whole path of the file `job` gave `tab`, for its page.
    pub fn path(&self, tab: u32, job: &str) -> Result<String, Refusal> {
        let jobs = self.jobs.lock().unwrap();
        let path = jobs.get(&(tab, job.to_owned())).ok_or_else(|| {
            Refusal::not_found("That file was not given this tab: give it again.")
        })?;
        Ok(path.to_string_lossy().into_owned())
    }

    /// The tabs `tabs` are gone: so are the files given them.
    pub fn forget(&self, tabs: impl IntoIterator<Item = u32>) {
        let tabs: Vec<u32> = tabs.into_iter().collect();
        self.jobs
            .lock()
            .unwrap()
            .retain(|(of, _), _| !tabs.contains(of));
        for tab in tabs {
            if let Some(folder) = self.of_tab(tab)
                && let Err(error) = std::fs::remove_dir_all(&folder)
                && error.kind() != std::io::ErrorKind::NotFound
            {
                tracing::warn!("could not remove {}: {error}", folder.display());
            }
        }
    }
}

impl crate::machine::Machine {
    /// Keeps the files given tabs in `folder`, while it is built.
    pub(crate) fn give_in(&mut self, folder: PathBuf) {
        let tabs = std::sync::Arc::get_mut(&mut self.tabs);
        tabs.expect("the browser is built before it is shared")
            .files = Given::in_folder(folder);
    }

    /// Keeps a piece of a file of the Person's device for the pages of
    /// the machine's tab `put.tab`: only the Person who may act there
    /// gives one, never an Agent. Answers the file's whole path there.
    pub(crate) async fn put_file(&self, call: &Call, put: PutFile) -> Result<String, Refusal> {
        self.actor(call, put.tab)?;
        self.tabs.files.put(put).await
    }
}

/// The last part of `name`, as a file of the tab's folder: one part,
/// and one this machine's system takes.
fn safe(name: &str) -> Result<String, Refusal> {
    let name: String = (name.rsplit(['/', '\\']).next().unwrap_or_default())
        .chars()
        .filter(|c| !c.is_control())
        .collect();
    let name = name.trim();
    if let Some(why) = banda_system::host::refused_name(name) {
        return Err(Refusal::invalid(why));
    }
    let mut parts = Path::new(name).components();
    match (parts.next(), parts.next()) {
        (Some(std::path::Component::Normal(_)), None) => Ok(name.to_owned()),
        _ => Err(Refusal::invalid("A file given a page has a name.")),
    }
}

/// Writes `piece` at `at` of the file `known` is, or, for the first
/// piece, of a new file named `name`, made safe, in the folder of `job`
/// in the tab's, `tab`; answers where it is. A piece kept already is
/// kept; one after the next is refused, and a file refused goes.
fn keep(
    tab: &Path,
    job: &str,
    known: Option<PathBuf>,
    name: &str,
    at: u64,
    piece: &[u8],
) -> Result<PathBuf, Refusal> {
    use std::io::Write as _;
    let failed = |error: std::io::Error| {
        Refusal::new(
            banda_kernel::Code::Internal,
            format!("The file could not be kept: {error}."),
        )
    };
    let gone = |file: &Path| std::fs::remove_dir_all(file.parent().unwrap_or(file));
    let grows = piece.len() as u64;
    let (file, mut open) = match (known, at) {
        (None, 0) => {
            let file = tab.join(job).join(safe(name)?);
            std::fs::create_dir_all(tab.join(job)).map_err(failed)?;
            let open = std::fs::OpenOptions::new()
                .append(true)
                .create_new(true)
                .open(&file);
            (file, open.map_err(failed)?)
        }
        (Some(file), at) if at + grows <= size(&file) => return Ok(file),
        (Some(file), at) if size(&file) == at => {
            let open = std::fs::OpenOptions::new().append(true).open(&file);
            (file, open.map_err(failed)?)
        }
        (known, _) => {
            known.as_deref().map(gone);
            return Err(Refusal::conflict(
                "That piece is not the next one: give the file again.",
            ));
        }
    };
    let named = file.file_name().unwrap_or_default().to_string_lossy();
    let written = if at + grows > FILE {
        Err(Refusal::invalid(format!(
            "{named} is over {} MB: it goes to no page yet.",
            FILE / MB
        )))
    } else if held(tab) + grows > TAB {
        Err(Refusal::invalid(format!(
            "This tab holds {} MB of your files already. Close it to free them.",
            TAB / MB
        )))
    } else {
        open.write_all(piece).map_err(failed)
    };
    if written.is_err() {
        let _ = gone(&file);
    }
    written.map(|()| file)
}

fn size(file: &Path) -> u64 {
    std::fs::metadata(file).map_or(0, |found| found.len())
}

/// What the files of a tab's folder hold together, each in its job's.
fn held(tab: &Path) -> u64 {
    let within = |folder: &Path| std::fs::read_dir(folder).into_iter().flatten().flatten();
    (within(tab).flat_map(|job| within(&job.path())))
        .map(|file| size(&file.path()))
        .sum()
}
