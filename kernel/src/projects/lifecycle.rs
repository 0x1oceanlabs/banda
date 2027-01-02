//! Project listing, folder browsing, location/opening, removal, and
//! `projects.*` wire types & facts.

use super::Own;
use super::folders::{folder_found, folder_to_be, from_home, subfolders};
use crate::access;
use crate::cursors;
use crate::foreign::{self, Foreign};
use crate::kernel::{Entry, Kernel, ProjectSummary, no_project};
use crate::methods::{Nothing, Tool};
use crate::project::{self, Manifest, Said, SaidBy};
use crate::{Error, ProjectId, Refusal};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use ts_rs::TS;

#[derive(Deserialize, TS, schemars::JsonSchema)]
pub(super) struct Browse {
    /// The path as typed: absolute, or from the home folder. One that ends
    /// in `/` lists that folder; another lists the folders beside it whose
    /// names start with its last part.
    partial: String,
    /// Lists the files whose names end in `.` and this beside the folders,
    /// as `banda` for a Project's file; none lists folders alone.
    #[serde(default)]
    #[ts(optional)]
    ending: Option<String>,
}

#[derive(Serialize, TS)]
#[ts(export)]
pub struct Browsed {
    /// The folder the entries are in.
    pub parent: String,
    /// Whether the path as typed is a folder already: "Add" it, or else
    /// "Create & Add".
    pub exists: bool,
    /// Its subfolders that match, by name, and its files of the ending
    /// asked. Hidden ones only once a dot is typed.
    pub entries: Vec<BrowsedFolder>,
}

#[derive(Serialize, TS)]
#[ts(export)]
pub struct BrowsedFolder {
    pub name: String,
    pub path: String,
    /// A file's size in bytes; none for a folder.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "number")]
    pub(crate) size: Option<u64>,
    /// When a file last changed, in ms since the epoch; none for a folder.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "number")]
    pub(crate) modified: Option<i64>,
}

/// The most characters a Project's words to its Agents hold (ADR 0165,
/// decision 5).
pub const WORDS_MOST: usize = 16_000;

/// Words to Agents, the Person's or a Project's, as Banda keeps them
/// (ADR 0165, decisions 4 and 5): with no blank ends, up to
/// [`WORDS_MOST`] characters; `None` when they hold more.
pub fn words(text: &str) -> Option<&str> {
    let words = text.trim();
    (words.chars().count() <= WORDS_MOST).then_some(words)
}

#[derive(Deserialize, TS, schemars::JsonSchema)]
pub(super) struct LocateProject {
    project: ProjectId,
    /// Where its folder is now: absolute, or from the home folder.
    folder: String,
}

#[derive(Deserialize, TS, schemars::JsonSchema)]
pub(super) struct OneProject {
    pub(super) project: ProjectId,
}

#[derive(Deserialize, TS, schemars::JsonSchema)]
pub(super) struct OneFolder {
    /// Absolute, or from the home folder.
    folder: String,
}

/// This machine's Projects as of its log's position `at`: a client
/// follows that log after it, and reads this again on each fact
/// `changed` of `projects`.
#[derive(Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ProjectList {
    /// 0 from a kernel with no log of the machine's, which says no fact.
    #[ts(type = "number")]
    pub at: i64,
    /// Every Project, as `projects.list` gives them.
    pub projects: Vec<ProjectSummary>,
}

/// What the kernel writes its facts of the Projects as, in this machine's
/// log: the prefix of its own methods, which no module takes.
pub(crate) const PROJECTS: &str = "projects";

/// The kernel's one fact of this machine's Projects (ADR 0127): one for
/// each Project whose line in `projects.list` reads otherwise than the
/// log last said, written as `projects` in this machine's log, its
/// subject the Project's ID and its payload a [`ProjectChanged`].
pub const PROJECT_CHANGED: &str = "changed";

crate::facts! {
    /// What the kernel writes of this machine's Projects, as `projects`.
    pub(crate) enum ProjectsFact in "./", version 1 {
        /// A Project's line in `projects.list` reads otherwise.
        #[serde(rename = "changed")]
        Changed(ProjectChanged),
    }
}

/// What the fact `changed` says: which Project, and what happened to it.
/// It is no copy of the Project: `projects.list` says how it reads now.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ProjectChanged {
    pub project: ProjectId,
    pub change: ProjectChange,
}

/// What happened to a Project of this machine.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum ProjectChange {
    /// It is one of this machine's Projects now: made, or its folder added.
    Added,
    /// Its line in the list reads otherwise: its name, pin, archive,
    /// trust or sign, what its Agents see, or a scratch one made a Project.
    Updated,
    /// Its missing folder was found: it is open again.
    Located,
    /// It was forgotten.
    Removed,
}

/// Refuses where another Banda holds the Project's data, as one closed
/// may be: its data is not this one's to write. Held, none takes it.
pub(super) fn free(data: &Path) -> Result<std::fs::File, Error> {
    crate::project::locked(&data.join(crate::project::LOCK))
}

/// What the list `now` says otherwise than `was`, a fact for each Project.
pub(super) fn changes(was: &[ProjectSummary], now: &[ProjectSummary]) -> Vec<ProjectChanged> {
    let said = |project, change| ProjectChanged { project, change };
    let removed = (was.iter())
        .filter(|one| now.iter().all(|other| other.id != one.id))
        .map(|one| said(one.id, ProjectChange::Removed));
    let rest = now.iter().filter_map(|one| {
        let change = match was.iter().find(|other| other.id == one.id) {
            None => ProjectChange::Added,
            Some(before) if before == one => return None,
            Some(before) if before.missing && !one.missing => ProjectChange::Located,
            Some(_) => ProjectChange::Updated,
        };
        Some(said(one.id, change))
    });
    removed.chain(rest).collect()
}

/// A new Project's folder that is there already, and is not its command's.
pub(super) fn taken(name: &str) -> Refusal {
    Refusal::conflict(format!(
        "A folder named \"{name}\" already exists in this place."
    ))
}

pub(super) fn only_a_person() -> Refusal {
    Refusal::forbidden("Only a Person says whether a Project is trusted.")
}

/// The Person says now whether they trust it: trusting it is saying so,
/// and not trusting it unsays it.
pub(crate) fn say_trust(manifest: &mut Manifest, trusted: bool) {
    manifest.untrusted = !trusted;
    manifest.trust_said = trusted;
    manifest.said = trusted.then(|| Said::now(SaidBy::Person));
}

impl Kernel {
    pub(super) async fn list(
        &self,
        ask: Own<'_>,
        _: Nothing,
    ) -> Result<Vec<ProjectSummary>, Refusal> {
        let mut projects = self.projects().await;
        // A pass sees only its own Project (ADR 0019, decision 2).
        projects.retain(|summary| access::within(ask.only, Some(summary.id)).is_ok());
        Ok(projects)
    }

    pub(super) async fn listed(
        &self,
        ask: Own<'_>,
        nothing: Nothing,
    ) -> Result<ProjectList, Refusal> {
        // Its place first: a change made meanwhile is heard after it.
        let at = match &self.machine {
            Some(machine) => machine.module(PROJECTS).at().await?,
            None => 0,
        };
        let projects = self.list(ask, nothing).await?;
        Ok(ProjectList { at, projects })
    }

    pub(super) async fn tools(&self, _: Own<'_>, _: Nothing) -> Result<Vec<Tool>, Refusal> {
        Ok(self.runs().tools.to_vec())
    }

    /// The Project whose folder is `folder`, absolute and resolved: open, or
    /// missing it.
    pub(crate) async fn at(&self, folder: &Path) -> Option<Entry> {
        let projects = self.projects.read().await;
        (projects.values())
            .find(|s| crate::host::same(&s.folder(), folder))
            .cloned()
    }

    /// The Projects here, each with where its data is.
    pub(crate) async fn placed(&self) -> Vec<(ProjectId, PathBuf)> {
        let projects = self.projects.read().await;
        let placed = projects.iter().map(|(id, entry)| (*id, entry.data()));
        placed.collect()
    }

    /// Makes the data of a new Project, whose folder exists, opens it and
    /// lists it.
    pub(super) async fn place_project(
        &self,
        manifest: Manifest,
    ) -> Result<ProjectSummary, Refusal> {
        let data = project::Aside::write(&self.projects_data, &manifest, |_| Ok(()))?.place()?;
        self.open_placed(data, manifest).await
    }

    /// [`Kernel::open_placed`], but one whose folder is gone, or that does
    /// not open, is listed closed, with its why.
    pub(crate) async fn open_or_closed(&self, data: PathBuf, manifest: Manifest) -> ProjectSummary {
        let why = if manifest.folder.is_dir() {
            match self.open_project(data.clone(), manifest.clone()).await {
                Ok(project) => return self.enlist(Entry::Open(project)).await,
                Err(error) => {
                    tracing::error!(data = %data.display(), %error, "a Project did not open");
                    Some(crate::kernel::said(&error).into())
                }
            }
        } else {
            tracing::warn!(
                folder = %manifest.folder.display(),
                "a Project's folder is gone; it waits to be located"
            );
            None
        };
        let manifest = Box::new(manifest);
        let closed = Entry::Closed {
            data,
            manifest,
            why,
        };
        self.enlist(closed).await
    }

    /// Lists the Project `entry` is.
    pub(super) async fn enlist(&self, entry: Entry) -> ProjectSummary {
        let summary = entry.summary();
        self.projects.write().await.insert(summary.id, entry);
        self.opened.send_replace(());
        summary
    }

    /// Opens the missing Project `id` at `folder`, written into its
    /// `project.json`; as it was if it does not open.
    pub(super) async fn open_missing(
        &self,
        id: ProjectId,
        folder: &Path,
    ) -> Result<ProjectSummary, Refusal> {
        let entry = self.projects.read().await.get(&id).cloned();
        let Some(Entry::Closed { data, manifest, .. }) = entry else {
            self.project(id).await?;
            return Err(Refusal::conflict("The Project's folder is not missing."));
        };
        // Tried again where it was, it reads what another Banda that held
        // it wrote, and writes nothing; located elsewhere, only if free.
        let moved = folder != manifest.folder;
        let found = if moved {
            let mut found = (*manifest).clone();
            found.folder = folder.to_owned();
            free(&data).and_then(|_held| found.write(&data))?;
            found
        } else {
            Manifest::read(&data)?
        };
        let project = match self.open_project(data.clone(), found).await {
            Ok(project) => project,
            Err(error) => {
                // Tried where it was, what it says now is its why (#2820).
                let said = crate::kernel::said(&error);
                if moved {
                    let _ = manifest.write(&data);
                } else if let Some(Entry::Closed { why, .. }) =
                    self.projects.write().await.get_mut(&id)
                {
                    *why = Some(said.into());
                }
                let refused = format!("\"{}\" did not open. {said}", manifest.name);
                return Err(Refusal::conflict(refused));
            }
        };
        let summary = project.summary();
        let mut projects = self.projects.write().await;
        // Removed while it opened: it stays removed.
        if !matches!(projects.get(&id), Some(Entry::Closed { .. })) {
            return Err(no_project());
        }
        projects.insert(id, Entry::Open(project));
        self.opened.send_replace(());
        Ok(summary)
    }

    pub(super) async fn browse(
        &self,
        _: Own<'_>,
        Browse { partial, ending }: Browse,
    ) -> Result<Browsed, Refusal> {
        // By the text: a path ends its `.` and `..` as it reads, not as typed.
        let partial = partial.trim();
        let (parent, prefix) = match partial.rsplit_once('/') {
            Some(("", prefix)) => ("/", prefix),
            Some(split) => split,
            None => (partial, ""),
        };
        let (parent, prefix) = (from_home(parent)?, prefix.to_owned());
        let typed = from_home(partial)?;
        let parent_shown = parent.display().to_string();
        let (exists, entries) = tokio::task::spawn_blocking(move || {
            (
                typed.is_dir(),
                subfolders(&parent, &prefix, ending.as_deref()),
            )
        })
        .await
        .map_err(|_| Error::Closed)?;
        Ok(Browsed {
            parent: parent_shown,
            exists,
            entries,
        })
    }

    pub(super) async fn foreign(
        &self,
        ask: Own<'_>,
        OneFolder { folder }: OneFolder,
    ) -> Result<Foreign, Refusal> {
        let folder = folder_to_be(&from_home(&folder)?)?;
        let mut foreign = foreign::look(&folder).await;
        // A Project past the caller's wall stays unnamed.
        foreign.project = (self.at(&folder).await)
            .map(|entry| entry.summary().id)
            .filter(|id| access::within(ask.only, Some(*id)).is_ok());
        Ok(foreign)
    }

    pub(super) async fn instructions(
        &self,
        ask: Own<'_>,
        OneProject { project }: OneProject,
    ) -> Result<String, Refusal> {
        access::within(ask.only, Some(project))?;
        let projects = self.projects.read().await;
        let entry = projects.get(&project).ok_or_else(no_project)?;
        self.words_to_agree(&ask, entry)?;
        Ok(entry.came_with())
    }

    /// Refuses `resolved` when it is one of Banda's own folders, or in
    /// one: its modules would read and write Banda's data, state or
    /// config as a Project's work, from the engine (#2273). A folder that
    /// holds one, as the home folder, is not refused: it may be a Project.
    pub(crate) fn not_bandas(&self, resolved: &Path) -> Result<(), Refusal> {
        let own = |own: &PathBuf| dunce::canonicalize(own).unwrap_or_else(|_| own.clone());
        let bandas = |folder: &PathBuf| crate::host::within(resolved, &own(folder));
        match self.own.iter().any(bandas) {
            true => Err(Refusal::invalid(format!(
                "{} is Banda's own: it keeps Banda's data, state or settings, so it is no Project.",
                resolved.display()
            ))),
            false => Ok(()),
        }
    }

    /// Opens a missing Project at the folder its work is in now, written
    /// into its `project.json`. A folder that already is another Project is
    /// refused.
    pub(super) async fn locate(
        &self,
        ask: Own<'_>,
        locate: LocateProject,
    ) -> Result<ProjectSummary, Refusal> {
        access::within(ask.only, Some(locate.project))?;
        let _adding = self.adding.lock().await;
        let folder = folder_found(&from_home(&locate.folder)?)?;
        self.not_bandas(&folder)?;
        if let Some(other) = self.at(&folder).await
            && other.summary().id != locate.project
        {
            let name = other.summary().name;
            access::within(ask.only, Some(other.summary().id))?;
            return Err(Refusal::conflict(format!(
                "{} already is the Project \"{name}\".",
                folder.display()
            )));
        }
        let located = self.open_missing(locate.project, &folder).await?;
        self.find_sign_now(located).await
    }

    /// Takes the Project out of the list at once, and its data out of the
    /// engine's sight: `<id>.gone`, deleted once nothing holds the Project,
    /// or else on the next start. Its modules stop what runs there first,
    /// and their places in this machine's log go.
    /// A Project that is already gone is what was asked for.
    pub(super) async fn remove(
        &self,
        ask: Own<'_>,
        OneProject { project }: OneProject,
    ) -> Result<(), Refusal> {
        access::within(ask.only, Some(project))?;
        self.forget(project).await
    }

    /// Lets go of `project`, none of whose data in `data` is open: what
    /// acts for it stops reaching Banda, and its data goes.
    pub(crate) async fn closed_goes(&self, project: ProjectId, data: &Path) {
        self.forget_places(project).await;
        self.passes.revoke_project(project);
        let (away, hold) = self.put_away(project, data);
        tokio::task::spawn_blocking(move || {
            let _hold = hold;
            crate::host::remove_all(&away)
        });
    }

    /// Lets go of the places `project`'s modules kept in the machine's log.
    async fn forget_places(&self, project: ProjectId) {
        if let Some(machine) = &self.machine
            && let Err(error) = cursors::forget(machine, project).await
        {
            tracing::warn!(%error, "a removed Project's places in the machine's log stayed");
        }
    }

    /// Takes the Project out of the list and its data out of sight, as
    /// `projects.remove` does: refused where its Copies or another Banda
    /// would lose it.
    pub(crate) async fn forget(&self, project: ProjectId) -> Result<(), Refusal> {
        self.may_go(project).await?;
        self.goes(project).await;
        Ok(())
    }

    /// [`Kernel::forget`], once [`Kernel::may_go`] let it.
    pub(crate) async fn goes(&self, project: ProjectId) {
        // Till its modules closed, which know it by its ID alone.
        let _closing = self.going.holds(project);
        // Taken first, so no list waits for what follows.
        let entry = self.projects.write().await.remove(&project);
        let project = match entry {
            None => return,
            Some(Entry::Closed { data, .. }) => return self.closed_goes(project, &data).await,
            Some(Entry::Open(project)) => project,
        };
        self.forget_places(project.id()).await;
        // A call that reaches it from another Project lands what it brings
        // first, and finds it removed after.
        let reached = project.reached.write().await;
        let (away, in_place) = self.put_away(project.id(), project.data());
        project.delete_when_closed(away, in_place);
        drop(reached);
        // What acts for it stops reaching Banda.
        self.passes.revoke_project(project.id());
        for module in project.modules().iter() {
            module.closing(project.module(module.name())).await;
        }
    }
}
