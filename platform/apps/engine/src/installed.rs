//! The Apps installed on this machine from a folder (ADR 0126, decision
//! 5), in Banda's own data:
//!
//! ```text
//! <data>/apps/
//!   clients/
//!     installed.json    who installed it, from where and when, and its copy
//!     settings.json     what its Person gave it, for their user alone to read
//!     1794588292418/    the folder, as it was copied at that install
//! ```
//!
//! An install copies the folder, so what runs is what was installed, and a
//! change to the folder it came from changes nothing until it is installed
//! again. It goes in three steps, so the engine never runs a copy it did
//! not take: the copy is made in a folder of its own ([`Installed::stage`]),
//! the engine takes the App from there, and only then does
//! `installed.json` name it ([`Installed::commit`]). One the engine
//! refused is taken away ([`Installed::discard`]), and the App goes on from
//! the copy it had. The copy an install put another in the place of goes
//! once the new one is kept ([`Installed::tidy`]), or as the engine next
//! starts ([`Installed::sweep`]) when a worker still holds it.
//!
//! `installed.json` is what says an App is installed. Removing one goes
//! the other way round: the file goes first ([`Installed::remove`]), the
//! engine lets go of the App, and its copies go last, by the same rule:
//! what no record names goes.

use crate::folder::Folder;
use crate::folder::is_id;
use crate::server::Listed;
use banda_kernel::{Participant, ProjectId, Refusal};
use banda_system::host;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use ts_rs::TS;

/// Who installed it and which copy runs, beside the copies.
const KEPT: &str = "installed.json";
/// What the Person gave an App as it was installed, by name, beside its
/// copies: not in a copy, so an install put in another's place keeps it.
const SETTINGS: &str = "settings.json";
/// The copy's folder in an install from before each had its own.
const FIRST_COPY: &str = "app";
/// Where repositories are fetched to, each in a folder of its own, for
/// the time of its install. No App's id has a dot.
const FETCHED: &str = ".fetched";

/// The most an App's folder holds: its files, and their bytes together.
const FILES_MOST: usize = 2000;
const BYTES_MOST: u64 = 32 * 1024 * 1024;

/// Who installed an App, from where and when: what Banda keeps beside
/// the copy, and says of each installed App.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "apps/")]
pub struct InstalledFrom {
    /// The folder it was copied from: on this machine, or in the
    /// repository `git` names, from its root.
    #[ts(type = "string")]
    pub from: PathBuf,
    /// The repository it was fetched from; none when it was copied from a
    /// folder on this machine.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub git: Option<Repository>,
    /// Who installed it.
    pub by: Participant,
    /// The Project its installer worked in; none when the Person
    /// installed it by their own call.
    #[ts(optional, type = "string")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project: Option<ProjectId>,
    /// When, in ms since the epoch.
    pub at: i64,
}

/// The git repository an App was fetched from (ADR 0148, decision 1).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "apps/")]
pub struct Repository {
    /// Its address, as git takes it.
    pub address: String,
    /// The branch, tag or commit that was asked for; none for what the
    /// repository calls HEAD. An update follows it.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rev: Option<String>,
    /// The commit that is installed.
    pub commit: String,
}

/// What the Person gave an App for one of its settings.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Given {
    pub value: String,
    /// Whether the App asked for it as a secret then: one given as a
    /// secret is never said, whatever the App installed later asks.
    pub secret: bool,
}

/// What `installed.json` holds.
#[derive(Serialize, Deserialize)]
struct Kept {
    #[serde(flatten)]
    from: InstalledFrom,
    /// The folder of the copy that runs, beside it.
    #[serde(default = "first_copy")]
    copy: String,
    /// The tools its MCP server listed as it was installed.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    tools: Vec<Listed>,
}

fn first_copy() -> String {
    FIRST_COPY.to_owned()
}

/// An App installed: as its copy reads, who installed it, and its copy.
pub struct Install {
    pub app: Folder,
    pub from: InstalledFrom,
    pub copy: PathBuf,
    /// The tools its MCP server listed as it was installed.
    pub tools: Vec<Listed>,
}

/// Where this machine keeps its installed Apps: `<data>/apps`.
#[derive(Clone, Debug)]
pub struct Installed {
    root: PathBuf,
}

fn broke(what: &str, error: std::io::Error) -> Refusal {
    tracing::error!(%error, "{what}");
    Refusal::internal()
}

impl Installed {
    pub fn in_folder(root: impl Into<PathBuf>) -> Installed {
        Installed { root: root.into() }
    }

    /// Banda's loop for a worker on Node, as a file beside the Apps,
    /// written when it is not there as this engine has it. No App's id has
    /// a dot, so it is taken for none.
    pub fn runner(&self) -> PathBuf {
        let file = self.root.join(".runner.mjs");
        let same = std::fs::read_to_string(&file).is_ok_and(|kept| kept == crate::worker::RUNNER);
        if !same {
            let written = std::fs::create_dir_all(&self.root)
                .and_then(|()| std::fs::write(&file, crate::worker::RUNNER));
            if let Err(error) = written {
                tracing::error!(%error, "Banda's loop for workers was not written: no App runs");
            }
        }
        file
    }

    /// Every installed App, by id, as its copy reads now. One whose copy
    /// does not read is logged and left out: it runs nothing until it is
    /// installed again.
    pub fn list(&self) -> Vec<Install> {
        // A folder with no record is not an install: a copy staged and
        // not taken yet, or what a removed App left.
        let mut ids: Vec<String> = (self.ids().filter(|id| self.record(id).is_file())).collect();
        ids.sort();
        ids.iter().filter_map(|id| self.read(id)).collect()
    }

    /// The ids that have a folder here, installed or not.
    fn ids(&self) -> impl Iterator<Item = String> {
        let entries = std::fs::read_dir(&self.root)
            .into_iter()
            .flatten()
            .flatten();
        entries
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .filter(|name| is_id(name))
    }

    /// The file that says the App `id` is installed, and which copy runs.
    fn record(&self, id: &str) -> PathBuf {
        self.root.join(id).join(KEPT)
    }

    fn kept(&self, id: &str) -> Option<Kept> {
        let bytes = std::fs::read(self.record(id)).ok()?;
        serde_json::from_slice(&bytes).ok()
    }

    fn read(&self, id: &str) -> Option<Install> {
        let Some(Kept { from, copy, tools }) = self.kept(id) else {
            tracing::error!(id, "an installed App does not say who installed it");
            return None;
        };
        let copy = self.root.join(id).join(copy);
        match Folder::read(&copy) {
            Ok(app) if app.id == id => Some(Install {
                app,
                from,
                copy,
                tools,
            }),
            Ok(app) => {
                tracing::error!(id, named = app.id, "an installed App names another id");
                None
            }
            Err(refusal) => {
                tracing::error!(id, why = %refusal.message, "an installed App does not read");
                None
            }
        }
    }

    /// A new, empty folder to fetch a repository to at `at`, which no
    /// other fetch has. Whoever asked takes it away; one left behind goes
    /// as the engine starts ([`Installed::sweep`]).
    pub fn fetching(&self, at: i64) -> Result<PathBuf, Refusal> {
        let place = self.root.join(FETCHED);
        let made = std::fs::create_dir_all(&place).and_then(|()| {
            loop {
                let folder = not_taken(&place, at);
                match std::fs::create_dir(&folder) {
                    Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {}
                    made => return made.map(|()| folder),
                }
            }
        });
        made.map_err(|e| broke("a folder to fetch a repository to was not made", e))
    }

    /// Copies `app`, read from the folder `source` at `at`, into a folder
    /// of its own beside the copy that runs: where the copy is, for the
    /// engine to take the App from.
    pub fn stage(&self, app: &Folder, source: &Path, at: i64) -> Result<PathBuf, Refusal> {
        let copy = not_taken(&self.root.join(&app.id), at);
        let mut copied = Copied::default();
        if let Err(refusal) = copy_folder(source, &copy, &mut copied) {
            self.discard(&copy);
            return Err(refusal);
        }
        Ok(copy)
    }

    /// Names `copy`, staged and taken by the engine, as the App's that
    /// runs, installed as `from` says, with the `tools` its MCP server
    /// listed.
    pub fn commit(
        &self,
        app: &Folder,
        from: &InstalledFrom,
        copy: &Path,
        tools: &[Listed],
    ) -> Result<(), Refusal> {
        let kept = Kept {
            tools: tools.to_vec(),
            from: from.clone(),
            copy: (copy.file_name().unwrap_or_default().to_string_lossy()).into_owned(),
        };
        let place = self.root.join(&app.id);
        let written = || -> std::io::Result<()> {
            let new = place.join(format!("{KEPT}.new"));
            std::fs::write(&new, serde_json::to_vec_pretty(&kept)?)?;
            host::rename(&new, &self.record(&app.id))
        };
        written().map_err(|e| broke("an install was not kept", e))
    }

    /// What the Person gave the App `id`, by name; nothing when it asks
    /// for nothing or is not installed.
    pub fn settings(&self, id: &str) -> BTreeMap<String, Given> {
        let kept = std::fs::read(self.root.join(id).join(SETTINGS)).ok();
        kept.and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default()
    }

    /// Keeps `settings` as what the Person gave the installed App `id`,
    /// for their user alone to read: a key may be among them.
    pub fn keep_settings(
        &self,
        id: &str,
        settings: &BTreeMap<String, Given>,
    ) -> Result<(), Refusal> {
        let file = self.root.join(id).join(SETTINGS);
        let written = serde_json::to_vec_pretty(settings)
            .map_err(std::io::Error::other)
            .and_then(|bytes| host::write_private(&file, &bytes));
        written.map_err(|e| broke("an App's settings were not kept", e))
    }

    /// Takes away `copy`, staged and not taken: its App is as it was, and
    /// one never installed before is not installed.
    pub fn discard(&self, copy: &Path) {
        let _ = host::remove_all(copy);
        if let Some(place) = copy.parent() {
            // Only when nothing else is in it.
            let _ = std::fs::remove_dir(place);
        }
    }

    /// Takes away what no record of `id` names: the copies beside the one
    /// that is installed, left by an install put in another's place or
    /// cut short, and every copy of one that is installed no more. Called
    /// once the engine let go of them; a copy a worker still holds a
    /// moment, which Windows refuses to remove meanwhile, stays until the
    /// engine starts. A record that does not read keeps its copies.
    pub fn tidy(&self, id: &str) {
        let place = self.root.join(id);
        let gone = |path: &Path| {
            if let Err(error) = host::remove_all(path) {
                tracing::warn!(id, %error, "an App's copy stays until the engine starts");
            }
        };
        if !self.record(id).is_file() {
            return gone(&place);
        }
        let Some(Install { copy, .. }) = self.read(id) else {
            return;
        };
        let others = std::fs::read_dir(&place).into_iter().flatten().flatten();
        for other in others.map(|entry| entry.path()) {
            if other.is_dir() && other != copy {
                gone(&other);
            }
        }
    }

    /// [`Installed::tidy`] of every App with a folder here, as the engine
    /// starts, when no worker reads a copy.
    pub fn sweep(&self) {
        let _ = host::remove_all(&self.root.join(FETCHED));
        for id in self.ids().collect::<Vec<_>>() {
            self.tidy(&id);
        }
    }

    /// The App `id` as it is installed, or that none is.
    pub fn get(&self, id: &str) -> Result<Install, Refusal> {
        let installed = is_id(id) && self.record(id).is_file();
        (installed.then(|| self.read(id)).flatten()).ok_or_else(|| not_installed(id))
    }

    /// Says the App `id` is installed no more: its record goes, and its
    /// copies stay for [`Installed::tidy`]. Its data stays in each Project (ADR 0085,
    /// decision 6).
    pub fn remove(&self, id: &str) -> Result<(), Refusal> {
        let record = self.record(id);
        if !is_id(id) || !record.is_file() {
            return Err(not_installed(id));
        }
        host::tried(|| std::fs::remove_file(&record))
            .map_err(|e| broke("an installed App was not removed", e))
    }
}

/// A folder in `place` named by `at`, and apart from one made that
/// moment.
fn not_taken(place: &Path, at: i64) -> PathBuf {
    (0..)
        .map(|again| place.join(format!("{at}{}", "-".repeat(again))))
        .find(|folder| !folder.exists())
        .expect("a name not taken")
}

fn not_installed(id: &str) -> Refusal {
    Refusal::not_found(format!("No App named {id} is installed on this machine."))
}

/// How much of a folder was copied so far.
#[derive(Default)]
struct Copied {
    files: usize,
    bytes: u64,
}

/// Copies the folder `from` to `to`: its files and its folders, but git's
/// own. A link is refused: an App's folder holds its own files.
fn copy_folder(from: &Path, to: &Path, copied: &mut Copied) -> Result<(), Refusal> {
    let unread = |error: std::io::Error| {
        Refusal::invalid(format!("{} could not be read: {error}.", from.display()))
    };
    std::fs::create_dir_all(to).map_err(|e| broke("an App's copy was not made", e))?;
    for entry in std::fs::read_dir(from).map_err(unread)? {
        let entry = entry.map_err(unread)?;
        let (path, name) = (entry.path(), entry.file_name());
        let kind = entry.file_type().map_err(unread)?;
        if kind.is_symlink() {
            return Err(Refusal::invalid(format!(
                "{} is a link: an App's folder holds its own files.",
                path.display()
            )));
        }
        if kind.is_dir() {
            if name != ".git" {
                copy_folder(&path, &to.join(&name), copied)?;
            }
            continue;
        }
        if !kind.is_file() {
            continue;
        }
        copied.files += 1;
        copied.bytes += entry.metadata().map_err(unread)?.len();
        if copied.files > FILES_MOST || copied.bytes > BYTES_MOST {
            return Err(Refusal::invalid(format!(
                "An App's folder holds at most {FILES_MOST} files and {} MB.",
                BYTES_MOST / (1024 * 1024)
            )));
        }
        std::fs::copy(&path, to.join(&name)).map_err(unread)?;
    }
    Ok(())
}
