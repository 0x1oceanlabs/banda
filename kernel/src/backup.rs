//! A Project's file (ADR 0184): its backup and its move, one tar stream
//! compressed with zstd, sealed by the [`Sealer`] the engine gives, which
//! knows the Person's keys. This is the kernel's part, the Project's data:
//!
//! ```text
//! manifest.json      the file's: its format, when, which Banda, the host
//!                    key, and the Project's id, name, epoch and log head
//! data/project.json  the Project's own manifest, first of its data
//! store.sqlite3      its store, by SQLite's online backup: one moment's
//! data/…             the rest of its data folder, as its Apps keep it,
//!                    and what they keep elsewhere of it
//! ```
//!
//! - `data/` holds all of `projects/<id>/` but what a module's `app.toml`
//!   says in `stays` it keeps for its machine alone, the store's own
//!   files, its lock, and what is written half there (a move's journal, a
//!   file aside). A file of it is read up to the size it had as it was met:
//!   one an App goes on writing comes as it was then. What an App keeps
//!   of the Project outside it, it copies for the file as it is asked to
//!   ([`packing`]).
//! - Only files and folders go in, and only those come out: no link, and
//!   no name that leaves the folder it lands in.
//! - Its folder goes as `folder.bundle`, which the `Copier` port writes and
//!   reads (git's, `apps/git`), made in a folder of the backup's own in
//!   the data's [`BUNDLING`]. Each of its Copies goes in it too, its work
//!   not committed as a snapshot of its own ([`Held::copies`]), and lands in
//!   this machine's Copies' folder; one that cannot be made there keeps
//!   its work on a branch, and its Task's next turn makes it again. Not
//!   here yet: a folder that is no repository, and making the paths its
//!   messages name this machine's, which [`Held::data`] says the old of.

use crate::access::Role;
use crate::kernel::Kernel;
use crate::moves::MovedBy;
use crate::project::{Aside, DATABASE, LOCK, MANIFEST, Manifest, Project, UNFINISHED};
use crate::projects::{Own, folder_to_be, from_home};
use crate::projects::{SCRATCH_TRUSTED, folder_found, say_trust};
use crate::tables::Tables;
use crate::{Bundled, LeftOut};
use crate::{CommandId, Error, Participant, PersonId, ProjectId, ProjectSummary, Refusal, now_ms};
use rusqlite::{Connection, OpenFlags};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fs::File;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use ts_rs::TS;

mod packing;
mod said;
pub(crate) use said::{contents, log_in};
use said::{kept_out, let_out, next, own, said, within};
mod written;
use written::write;

/// The major version of the format this Banda writes, and the newest it
/// reads (ADR 0184, decision 4): 2 since a file holds its folder.
pub const FORMAT: u32 = 2;

/// The file's own manifest, its first entry.
const CONTENTS: &str = "manifest.json";
/// The store, in the file.
const STORE: &str = "store.sqlite3";
/// What stayed out of a Project's file: its folder whole, where it went
/// unbundled (`held` none), or what its bundle left of it; each Copy that
/// did not go, and what each that went left of it, by its path there.
/// `held` is unknown where the file is not made yet: a check says then
/// whether its folder goes, and its Copies with it.
pub(crate) fn left_out(project: &Project, held: Option<Option<&Held>>) -> Vec<LeftOut> {
    let mut left_out = match held.map(|held| held.and_then(|held| held.folder.as_ref())) {
        Some(Some(folder)) => folder.left_out.clone(),
        Some(None) => vec![LeftOut {
            path: project.folder().display().to_string(),
            why: crate::Left::Folder,
        }],
        None => Vec::new(),
    };
    let carried = held.flatten().map_or(&[][..], |held| &held.copies[..]);
    for copy in project.copies() {
        match carried.iter().find(|(name, _)| *name == copy.name) {
            Some((_, bundled)) => left_out.extend(bundled.left_out.iter().map(|left| LeftOut {
                path: copy.folder.join(&left.path).display().to_string(),
                why: left.why,
            })),
            None if held.is_some() || !copy.folder.is_dir() => left_out.push(LeftOut {
                path: copy.name,
                why: crate::Left::Copy,
            }),
            None => {}
        }
    }
    left_out
}

/// The data folder, in the file.
const DATA: &str = "data";
/// The Project's folder, as its Copier bundles it, in the file and, as a
/// file lands, in its data until the folder is made of it.
const BUNDLE: &str = "folder.bundle";
/// The names of a Project's data folder that stay out of its file, but
/// those its modules keep for this machine ([`stays`]).
const LEFT: [&str; 5] = [LOCK, "move.json", "move.pending", BUNDLING, BUNDLE];
/// Where a Project's folder is bundled, in its data, as its file is made.
pub(crate) const BUNDLING: &str = "bundling";

/// A backup's own folder in [`BUNDLING`], taken away as it is dropped, the
/// backup done or not; one an engine that died left goes as the next
/// starts (`scopes.rs`).
struct Bundling(PathBuf);

impl Bundling {
    fn made(data: &Path) -> Result<Bundling, Refusal> {
        let own = data.join(BUNDLING).join(ProjectId::new().to_string());
        banda_system::kernel::folder_made(&own).map_err(Error::from)?;
        Ok(Bundling(own))
    }
}

impl Drop for Bundling {
    fn drop(&mut self) {
        let _ = crate::host::remove_all(&self.0);
    }
}

/// What a file holds, as its first entry says.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Contents {
    /// [`FORMAT`] of the Banda that made it.
    pub format: u32,
    /// When, in ms since the epoch.
    pub made_at: i64,
    /// The version of the Banda that made it.
    pub made_by: String,
    /// The public host key of the machine that made it.
    pub host: String,
    /// Its Projects: one, for now.
    pub projects: Vec<Held>,
}

/// One Project of a file.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Held {
    pub id: ProjectId,
    pub name: String,
    /// How many times it was handed to another machine, as its log says.
    pub epoch: u64,
    /// The head of its log in the file.
    pub head: i64,
    /// Where its data was on the machine that made it: what its messages
    /// name a kept file by.
    pub data: PathBuf,
    /// Its folder, as [`BUNDLE`] holds it; none where it is not in the
    /// file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub folder: Option<Bundled>,
    /// Its Copies [`BUNDLE`] holds, each by its name, at the commit it was
    /// on with a snapshot of its work not committed.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) copies: Vec<(String, Bundled)>,
}

/// Where a Project from a file lands.
pub struct Landing {
    /// Its folder on this machine, which is there.
    pub folder: PathBuf,
    /// As a new Project, with an id of its own, beside the one that may
    /// still be held somewhere: a Person's restore "as a copy". Without
    /// it, the Project comes back under its id, which no Project here may
    /// have.
    pub anew: bool,
    /// The Person says, as they restore it here, that they trust it: as
    /// `projects.add` takes it. A file says nothing of trust here.
    pub trusted: bool,
    /// Who lands it: what its log says arrived it, where it was handed
    /// here.
    pub by: Participant,
}

/// What seals a Project's file to the Person's keys, and opens it again
/// (ADR 0184, decision 5): the module that keeps those keys gives it. The
/// kernel names no cipher and no key: it writes and reads what is inside.
pub trait Sealer: Send + Sync + 'static {
    /// What is written to the answer is sealed into `to`, to the keys the
    /// Person `whose` has now, and on a team's machine to those of its
    /// `admins` too; refused, in words, where they have none to seal to.
    fn seal(
        &self,
        whose: PersonId,
        admins: &[PersonId],
        to: Box<dyn Write + Send>,
    ) -> Result<Box<dyn Sealing>, Refusal>;

    /// This machine's public host key, as a file says the machine that
    /// made it.
    fn host_key(&self) -> String;

    /// Opens `from`, a file [`Sealer::seal`] sealed, by `by`: answers what
    /// is inside, read as it is opened. A file `by` does not open, or one
    /// not sealed so, is refused in words.
    fn open(
        &self,
        from: Box<dyn Read + Send>,
        by: &Opening,
    ) -> Result<Box<dyn Read + Send>, Refusal>;

    /// The keys `from`, a file [`Sealer::seal`] sealed, says its own key
    /// is wrapped to, as a device unwraps one with its seal key; refused
    /// in words for what is no such file.
    fn wrapped(&self, from: Box<dyn Read + Send>) -> Result<Vec<Wrapped>, Refusal>;

    /// This machine's own seal key, its public half, as the sealer writes
    /// it: what another machine seals a Project it moves here to.
    fn machine_key(&self) -> Result<String, Refusal>;

    /// As [`Sealer::seal`], to the machine whose seal key is `machine`
    /// alone, which opens it by [`Opening::Machine`]: a move's file.
    fn seal_to(
        &self,
        machine: &str,
        to: Box<dyn Write + Send>,
    ) -> Result<Box<dyn Sealing>, Refusal>;
}

/// What carries a Project's move to another machine of the Person's
/// network and asks it there (ADR 0184, decision 7; #3064): the engine
/// gives it, on the one road it reaches other machines by. The kernel
/// names no road: `door` is the engine's own word for the machine, as
/// `projects.move_to` was given it, passed through.
#[async_trait::async_trait]
pub trait Mover: Send + Sync + 'static {
    /// Carries the file `file` to the machine `door` names as the move
    /// `id`, in pieces through its `projects.take_piece`, then lands it
    /// there by `projects.arrive`, asked `arrive` but for its `asks`: the method
    /// and the params that machine is asked by, where it refuses, whether it
    /// landed all the same. Answers once it landed, with whether that
    /// machine says it is trusted there; refused in words where it did not,
    /// or where that is not known, with whether it may be there: not where
    /// `projects.arrive` was never asked, nor where `asks` is answered false.
    async fn carry(
        &self,
        door: &Value,
        id: &str,
        file: &Path,
        arrive: Value,
    ) -> Result<bool, (Refusal, bool)>;

    /// Asks the machine `door` names `method` with `params`: a move asks
    /// whether it landed (`projects.landed`).
    async fn ask(&self, door: &Value, method: &str, params: Value) -> Result<Value, Refusal>;
}

/// Whom a Project's file is sealed to.
pub enum SealedFor {
    /// The keys of the Person whose file it is: a backup.
    Person(PersonId),
    /// The machine whose seal key this is, alone: a move.
    Machine(String),
}

/// A file's own key as one key it was sealed to wraps it: what a device
/// unwraps with its seal key, and hands back as [`Opening::Key`]. Both
/// are the sealer's text, as base64url; nothing in it is secret.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS, schemars::JsonSchema)]
#[ts(export)]
pub struct Wrapped {
    /// What it was wrapped with, for this file alone.
    pub share: String,
    /// The file's key, wrapped.
    pub key: String,
}

/// A file being sealed: written whole, then finished, or it is not whole.
pub trait Sealing: Write + Send {
    /// Writes the end of the seal.
    fn finish(self: Box<Self>) -> io::Result<()>;
}

/// What opens a Project's file. Held in memory only, for one opening,
/// and never written.
pub enum Opening {
    /// The recovery phrase the Person was shown, its words as they typed
    /// them.
    Phrase(String),
    /// The file's own key, as a device of the Person's unwrapped it from
    /// one of its [`Wrapped`] keys, in the sealer's text.
    Key(zeroize::Zeroizing<String>),
    /// This machine's own seal key: a file moved here.
    Machine,
}

impl Kernel {
    /// Writes the file of the Project `id` to `to`, sealed `sealed`, and
    /// answers what it holds. Writes to the Project go on as it is made:
    /// its store is one moment's.
    pub async fn pack(
        &self,
        id: ProjectId,
        sealed: SealedFor,
        to: impl Write + Send + 'static,
    ) -> Result<Contents, Refusal> {
        let project = self.project(id).await?;
        let data = project.data().to_owned();
        let manifest = project.manifest.lock().unwrap().clone();
        let stays = self.stays()?;
        let sealer = self.sealer()?;
        let host = sealer.host_key();
        // Its folder first, in a folder of this backup's own in its data,
        // where no file of it goes: gone however the file went, with what a
        // git stopped left.
        let bundling = Bundling::made(&data)?;
        let bundle = bundling.0.join(BUNDLE);
        let (of, environment) = (project.folder(), project.environment.clone());
        // A Copy whose folder is gone goes as its branch alone.
        let copies: Vec<_> = (project.copies().into_iter())
            .filter(|copy| copy.folder.is_dir())
            .collect();
        let (folder, copies) = match (&self.copier, self.bundles(&project).await) {
            (Some(copier), true) => {
                let (folder, copies) = copier.bundle(&of, environment, &bundle, &copies).await?;
                (Some(folder), copies)
            }
            _ => (None, Vec::new()),
        };
        let bundled = folder.is_some().then(|| bundle.clone());
        let admins: Vec<PersonId> = (project.members().every().into_iter())
            .filter_map(|(person, role)| (role == Role::Admin).then_some(person))
            .collect();
        let database = data.join(DATABASE);
        let copied = tokio::task::spawn_blocking(move || {
            // Refused before the store is copied, where nothing seals it.
            let sealing = match &sealed {
                SealedFor::Person(whose) => sealer.seal(*whose, &admins, Box::new(to))?,
                SealedFor::Machine(machine) => sealer.seal_to(machine, Box::new(to))?,
            };
            fits(&database, 22, ("Packing", "pack"))?;
            let (head, store) = copy(&database)?;
            // A move's file holds a log that handed the Project on.
            let fence = crate::handed::fence_of(&store)?;
            if matches!(sealed, SealedFor::Machine(_)) && fence.is_none_or(|fence| fence.doubled) {
                return Err(Refusal::conflict(crate::handed::NOT_HANDED).into());
            }
            let epoch = crate::handed::epoch_of(&store)?;
            Ok::<_, Error>((sealing, head, store, epoch))
        });
        let copied = copied.await.map_err(|_| Error::Closed)?;
        let (mut sealing, head, store, epoch) = copied?;
        // After the store: what its rows name is there to be copied.
        let elsewhere = packing::of_modules(&project, &bundling.0).await?;
        let packed = tokio::task::spawn_blocking(move || {
            let contents = Contents {
                format: FORMAT,
                made_at: now_ms(),
                made_by: crate::version().to_owned(),
                host,
                projects: vec![Held {
                    id,
                    name: manifest.name.clone(),
                    epoch,
                    head,
                    data: data.clone(),
                    folder,
                    copies,
                }],
            };
            let bundle = bundled.as_deref();
            write(
                &contents,
                &manifest,
                store,
                [&elsewhere, &data],
                bundle,
                &stays,
                &mut sealing,
            )?;
            sealing.finish()?;
            Ok::<_, Error>(contents)
        });
        let packed = packed.await.map_err(|_| Error::Closed);
        drop(bundling);
        Ok(packed??)
    }

    /// What seals the Projects' files, or why none is made here.
    pub(crate) fn sealer(&self) -> Result<Arc<dyn Sealer>, Refusal> {
        (self.sealer.clone())
            .ok_or_else(|| Refusal::invalid("This machine seals and opens no Project's file."))
    }

    /// Whether the Project's folder goes in its file: its Copier takes it.
    pub(crate) async fn bundles(&self, project: &Project) -> bool {
        let Some(copier) = &self.copier else {
            return false;
        };
        let environment = project.environment.clone();
        copier.takes(&project.folder(), environment).await.is_ok()
    }

    /// What every module this engine has, run in a Project or not, keeps
    /// in a Project's data for its machine alone.
    pub(crate) fn stays(&self) -> Result<Vec<String>, Refusal> {
        let modules = self.runs().modules.clone();
        let stays = modules
            .iter()
            .map(|module| crate::listens::stays(&**module));
        Ok(stays.collect::<Result<Vec<_>, _>>()?.concat())
    }

    /// Places the Project of the file `from`, opened `by`, on this machine
    /// as `landing` says, opens it and lists it; answers what the file held and the
    /// Project as it is here. Its Tasks are at rest, as the file has them,
    /// and it is trusted only as `landing` says.
    pub async fn unpack(
        &self,
        from: impl Read + Send + 'static,
        by: Opening,
        landing: Landing,
    ) -> Result<(Contents, ProjectSummary), Refusal> {
        self.unpack_of(from, by, (landing, None), None).await
    }

    /// [`Kernel::unpack`], its Agents reading the words it came with where
    /// its Person was `shown` them; of a move's file, it lands only as the
    /// Project its guest was expected for.
    pub(crate) async fn unpack_of(
        &self,
        from: impl Read + Send + 'static,
        by: Opening,
        (landing, shown): (Landing, Option<String>),
        moved_by: Option<MovedBy>,
    ) -> Result<(Contents, ProjectSummary), Refusal> {
        let sealer = self.sealer()?;
        let folder = folder_to_be(&landing.folder)?;
        self.not_bandas(&folder)?;
        let _adding = self.adding.lock().await;
        let made = !folder.exists();
        if !made
            && std::fs::read_dir(&folder)
                .map_err(Error::from)?
                .next()
                .is_some()
        {
            return Err(Refusal::conflict(format!(
                "{} has files in it: name an empty folder, or one not made yet.",
                folder.display()
            )));
        }
        banda_system::kernel::folder_made(&folder).map_err(Error::from)?;
        // What it lands is taken away again where it does not land whole.
        let landed = (self.land(&folder, sealer, from, by, (landing, shown), moved_by)).await;
        if landed.is_err() {
            match made {
                true => drop(crate::host::remove_all(&folder)),
                false => emptied(&folder),
            }
        }
        landed
    }

    /// [`Kernel::unpack`]'s work once its folder is there, empty: the
    /// Project's data written aside, its folder unbundled into it, and only
    /// then put in place, and opened. What it wrote goes again where it
    /// fails, and as the next start comes where the engine ends in it.
    async fn land(
        &self,
        folder: &Path,
        sealer: Arc<dyn Sealer>,
        from: impl Read + Send + 'static,
        by: Opening,
        (landing, shown): (Landing, Option<String>),
        moved_by: Option<MovedBy>,
    ) -> Result<(Contents, ProjectSummary), Refusal> {
        let folder = folder_found(folder)?;
        self.not_bandas(&folder)?;
        if let Some(there) = self.at(&folder).await {
            let name = there.summary().name;
            return Err(Refusal::conflict(format!(
                "{} is the Project {name}'s folder already.",
                folder.display()
            )));
        }
        let projects = self.projects_data.clone();
        let held = self.placed().await;
        let stays = self.stays()?;
        let modules = self.runs().in_projects.clone();
        let into = folder.clone();
        let (here, by_whom) = (sealer.host_key(), landing.by);
        let going = self.going.clone();
        let moved = matches!(by, Opening::Machine);
        let only = moved_by.as_ref().map(|by| by.project);
        // Who made a Person's backup is not known here either.
        let known = moved && moved_by.as_ref().is_none_or(|by| by.known);
        // Read in the task that asks: no blocking thread sees the call's.
        let source = crate::events::current();
        let read = tokio::task::spawn_blocking(move || {
            let from = sealer.open(Box::new(from), &by)?;
            // A file of a Project here lands beside it first, under an id of
            // its own, till their logs say which is whose (#3064).
            let mut meets = None;
            let read = read(from, &projects, &stays, |manifest| {
                if only.is_some_and(|only| only != manifest.id) {
                    return Err(Refusal::forbidden(
                        "This file is of another Project than the one its move was expected for.",
                    ));
                }
                if landing.anew {
                    manifest.id = ProjectId::new();
                    manifest.command = CommandId::new();
                } else if let Some((id, there)) = held.iter().find(|(id, _)| *id == manifest.id) {
                    meets = Some((*id, there.clone()));
                    manifest.id = ProjectId::new();
                } else if !going.ended(manifest.id) {
                    return Err(Refusal::conflict(
                        "This Project is still being removed: try again in a moment.",
                    ));
                }
                // One that did not open as the engine started: it is the
                // Person's, and never written over.
                let place = projects.join(manifest.id.to_string());
                if place.exists() {
                    return Err(Refusal::conflict(format!(
                        "Banda has older data of this Project, which its list does not \
                         show: move {} away, then try again.",
                        place.display()
                    )));
                }
                manifest.folder = into;
                // Trusted here only as the Person says here (ADR 0083,
                // decision 5).
                if manifest.scratch && !landing.trusted {
                    return Err(Refusal::invalid(SCRATCH_TRUSTED));
                }
                say_trust(manifest, landing.trusted);
                // So what its Agents see (ADR 0032), but as a Person moved it
                // from where they let them.
                manifest.sees_others &= moved && landing.trusted;
                if !known {
                    manifest.words_wait()?;
                    manifest.use_words(shown.as_deref());
                }
                manifest.version = crate::project::VERSION;
                Ok(())
            })?;
            // A move's file lands only where it was handed (ADR 0184,
            // decision 7); it, or a Person's backup, says there it arrived.
            let (_, manifest, aside) = &read;
            let store = aside.path().join(DATABASE);
            let met = store_in(&store, (!known).then_some(&*modules)).and_then(|sql| {
                if !known {
                    crate::outbox::restored(&sql, landing.anew)?;
                }
                let before = crate::handed::last(&sql)?.map(|(id, ..)| id);
                crate::handed::landed(&sql, &here, moved, by_whom, source, &manifest.name)?;
                let Some((id, there)) = &meets else {
                    return Ok(None);
                };
                let there = crate::handed::log_of(there)?;
                let older = crate::handed::meets(&there, &sql, before.as_deref())?;
                Ok(Some((*id, older, crate::handed::epoch_of(&sql)?)))
            });
            met.map(|met| (read, met)).map_err(Refusal::from)
        })
        .await
        .map_err(|_| Error::Closed)??;
        let ((contents, mut manifest, aside), met) = read;
        if let Some((id, false, epoch)) = met {
            if !known {
                return Err(crate::handed::apart(moved));
            }
            let from = (contents.host, epoch);
            return Err(self.met_apart(id, from, moved_by.as_ref(), by_whom).await?);
        }
        // The older copy here, whose place it takes.
        let older = met.map(|(id, ..)| id);
        let one = contents.projects.first();
        let carried = one.map_or(&[][..], |one| &one.copies[..]);
        let held = one.and_then(|one| one.folder.as_ref());
        if let Some(held) = held {
            let none = || Refusal::invalid(crate::copies::UNBUNDLES_NONE);
            let copier = self.copier.as_ref().ok_or_else(none)?;
            let (from, environment) = (aside.path().join(BUNDLE), self.environment.clone());
            let made = copier.unbundle(&from, &folder, environment, held, carried);
            made.await?;
            let _ = crate::host::remove_left(&from);
        }
        // The file takes the Project's own id, its data the folder it was
        // written for, and is whole now: put in place once its store opens
        // here, and only then the older copy here goes, as a removal takes
        // it. Where the engine ends between, the next start tells them apart
        // (`handed::replaced`).
        if let Some(id) = older {
            manifest.id = id;
        }
        self.copies_placed(&mut manifest, held.is_some());
        manifest.write(aside.path())?;
        let modules = self.runs().in_projects.clone();
        let back_from = self.back_from.clone();
        let landed = tokio::task::spawn_blocking(move || {
            aside.landed(&folder, &modules, back_from.as_deref())
        });
        let aside = landed.await.map_err(|_| Error::Closed)??;
        // Asked after that wait, which may be long: a Copy made meanwhile
        // keeps the older copy, and nothing lands.
        if let Some(id) = older {
            self.may_go(id).await?;
        }
        // The last thing before the Project is put in place.
        if let Some(by) = &moved_by {
            self.still_comes(by)?;
        }
        let placed = tokio::task::spawn_blocking(move || aside.place_whole());
        let data = placed.await.map_err(|_| Error::Closed)??;
        if let Some(id) = older {
            self.goes(id).await;
        }
        // With no older copy to go back to, one that does not open stays.
        let summary = match older {
            Some(_) => self.open_or_closed(data, manifest).await,
            None => self.open_placed(data, manifest).await?,
        };
        // Made once the Project stands, so a landing that fails leaves none;
        // till then their work is on branches in its folder.
        if let Ok(project) = self.project(summary.id).await {
            project.copies_landed(carried).await;
            // Restore discovers the source with the sign. A move ends
            // here, so start following its folder on this machine now.
            if moved {
                Project::find_source(&Arc::downgrade(&project), self.sources.clone()).await;
                return Ok((contents, project.summary()));
            }
        }
        Ok((contents, summary))
    }
}

impl Kernel {
    /// The Copies of a Project landed in its folder, each placed in this
    /// machine's Copies' folder under its own id; none where its folder did
    /// not come, nor one whose name no Copy may have.
    fn copies_placed(&self, manifest: &mut Manifest, folder_came: bool) {
        if !folder_came {
            manifest.copies.clear();
            return;
        }
        let root = self.root.join(crate::copies::COPIES);
        let home = crate::copies::home(&root, &manifest.folder, &manifest.id.to_string());
        manifest
            .copies
            .retain(|copy| crate::copies::checked(&copy.name).is_ok());
        for copy in &mut manifest.copies {
            copy.folder = home.join(&copy.name);
        }
    }
}

/// `projects.backup`'s ask.
#[derive(Deserialize, TS, schemars::JsonSchema)]
pub(crate) struct BackupProject {
    project: ProjectId,
    /// Where the file is written on this machine: absolute, or from the
    /// home folder, `~/backups/app.banda`. Nothing is there yet.
    to: String,
}

/// What `projects.backup` made.
#[derive(Serialize, TS, schemars::JsonSchema)]
pub(crate) struct Backed {
    /// What stayed out of the file, each by its path and why: said to the
    /// Person as the file is made.
    left_out: Vec<LeftOut>,
    /// The file's size, in bytes.
    #[ts(type = "number")]
    size: u64,
}

/// `projects.restore`'s ask.
#[derive(Deserialize, TS, schemars::JsonSchema)]
pub(crate) struct RestoreProject {
    /// The file, on this machine: absolute, or from the home folder.
    from: String,
    /// The recovery phrase it was sealed to, its words as they are typed;
    /// or else `key`.
    #[serde(default)]
    #[ts(optional)]
    phrase: Option<String>,
    /// The file's own key, as a device of the Person's unwrapped it
    /// (`projects.sealed_to`). It goes no further than this opening.
    #[serde(default)]
    #[ts(optional)]
    key: Option<String>,
    /// The folder the Project's work is in here, which is there already:
    /// absolute, or from the home folder.
    folder: String,
    /// Lands it as a new Project, with an ID of its own, where the one it
    /// was is on this machine or another still.
    #[serde(default)]
    #[ts(optional)]
    copy: Option<bool>,
    /// Whether it is trusted here; not, unless the Person says so.
    #[serde(default)]
    #[ts(optional)]
    trusted: Option<bool>,
    /// The instructions it comes with as the Person was shown them
    /// (`projects.peek`): trusting it, they let its Agents read them. Left
    /// out, or not those that land, they wait.
    #[serde(default)]
    #[ts(optional)]
    instructions: Option<String>,
}

impl Kernel {
    /// The Person who asks, as this machine names them, or a refusal for
    /// an Agent, which says that only a Person does `what`: a Project's
    /// file holds the whole of its conversation, and goes past its wall.
    pub(crate) fn persons(&self, ask: &Own<'_>, what: &str) -> Result<PersonId, Refusal> {
        match ask.participant {
            Participant::Person(person) => Ok(self.members.named(person)),
            _ => Err(Refusal::forbidden(format!(
                "Only a Person {what}: ask your Person to."
            ))),
        }
    }

    /// `projects.backup`: writes the Project's file at `to`, its folder
    /// made where it is not, beside it until it is whole and on the disk,
    /// so a file cut short is never one that looks whole, and never over a
    /// file there.
    pub(crate) async fn backup(
        &self,
        ask: Own<'_>,
        backup: BackupProject,
    ) -> Result<Backed, Refusal> {
        crate::access::within(ask.only, Some(backup.project))?;
        let whose = self.persons(&ask, "makes a Project's file")?;
        let to = from_home(&backup.to)?;
        let there = || {
            Refusal::conflict(format!(
                "{} is there already: name a file that is not.",
                to.display()
            ))
        };
        if std::fs::symlink_metadata(&to).is_ok() {
            return Err(there());
        }
        self.not_bandas(&folder_to_be(&to)?).map_err(|_| {
            Refusal::invalid(format!(
                "{} is in Banda's own folders: write it elsewhere.",
                to.display()
            ))
        })?;
        let unwritten = |error: io::Error| {
            Refusal::invalid(format!("{} cannot be written: {error}.", to.display()))
        };
        let new = crate::host::NewFile::at(&to).map_err(unwritten)?;
        let file = new.writer().map_err(unwritten)?;
        let contents = self
            .pack(backup.project, SealedFor::Person(whose), file)
            .await?;
        let size = tokio::task::spawn_blocking(move || new.keep())
            .await
            .map_err(|_| Error::Closed)?
            .map_err(|error| match error.kind() {
                io::ErrorKind::AlreadyExists => there(),
                _ => Error::from(error).into(),
            })?;
        let project = self.project(backup.project).await?;
        let held = contents.projects.into_iter().next();
        let left_out = left_out(&project, Some(held.as_ref()));
        Ok(Backed { left_out, size })
    }

    /// `projects.restore`: lands the Project of the file `from` here.
    pub(crate) async fn restore(
        &self,
        ask: Own<'_>,
        restore: RestoreProject,
    ) -> Result<ProjectSummary, Refusal> {
        self.persons(&ask, "restores a Project's file")?;
        let by_whom = ask.participant;
        let by = opening(restore.phrase, restore.key)?;
        let file = opened(&restore.from)?;
        let landing = Landing {
            folder: from_home(&restore.folder)?,
            anew: restore.copy == Some(true),
            trusted: restore.trusted == Some(true),
            by: by_whom,
        };
        let shown = restore.instructions.filter(|_| landing.trusted);
        let file = io::BufReader::new(file);
        let (_, summary) = (self.unpack_of(file, by, (landing, shown), None)).await?;
        self.find_sign_now(summary).await
    }
}

/// How a file is opened, by the phrase or a device's key: one of them.
pub(crate) fn opening(phrase: Option<String>, key: Option<String>) -> Result<Opening, Refusal> {
    match (phrase, key) {
        (Some(words), None) => Ok(Opening::Phrase(words)),
        (None, Some(key)) => Ok(Opening::Key(zeroize::Zeroizing::new(key))),
        _ => Err(Refusal::invalid(
            "Open a Project's file by its recovery phrase or by a device's key: one of them.",
        )),
    }
}

/// The file at `from`, absolute or from the home folder, opened to be
/// read; or why not in words.
pub(crate) fn opened(from: &str) -> Result<File, Refusal> {
    let from = from_home(from)?;
    File::open(&from).map_err(|error| match error.kind() {
        io::ErrorKind::NotFound => {
            Refusal::not_found(format!("There is no file at {}.", from.display()))
        }
        _ => Refusal::invalid(format!("{} cannot be read: {error}.", from.display())),
    })
}

/// The store at `path` that came in a file, opened. Of one whose maker is not
/// known here, its rows alone, in the tables of Banda's `modules`: nothing its
/// maker wrote runs.
pub(crate) fn store_in(
    path: &Path,
    modules: Option<&[Arc<dyn crate::Module>]>,
) -> Result<Connection, Error> {
    let mut sql = Connection::open(path)?;
    if let Some(modules) = modules {
        fits(path, 13, ("Restoring", "restore"))?;
        let tables: Vec<_> = modules.iter().map(|m| Tables::of(&**m)).collect();
        crate::store::remade::remade(&mut sql, &tables)?;
    }
    Ok(sql)
}

/// Refuses, in words, a store at `path` whose copy in memory would not fit
/// in what this machine has free: packing one takes about twice its size
/// (measured: 100 MB took 227 MB, 400 MB took 864 MB), restoring one about its
/// size (254 MB took 290 MB), rather than the engine running out of memory:
/// `tenths` of it. Where the free memory is not read, it goes on.
fn fits(path: &Path, tenths: u64, (does, again): (&str, &str)) -> Result<(), Refusal> {
    let size = |path: &Path| std::fs::metadata(path).map_or(0, |found| found.len());
    let mut wal = path.as_os_str().to_owned();
    wal.push("-wal");
    let needs = (size(path) + size(Path::new(&wal))) * tenths / 10;
    let Ok(mut system) = sysinfo::System::new() else {
        return Ok(());
    };
    system.refresh_memory();
    let free = system.available_memory();
    if needs <= free {
        return Ok(());
    }
    let (needs, free) = (needs >> 20, free >> 20);
    let full = format!(
        "{does} this Project takes about {needs} MB of memory, and this machine has {free} MB free: free some, then {again} it again."
    );
    Err(Refusal::new(crate::Code::Busy, full))
}

/// Copies the whole store at `path` into a database in memory by SQLite's
/// online backup, one moment's in one read transaction of a connection of
/// its own, so the Project's reads and writes go on beside it, with every
/// module's tables; answers it with the log's head it holds (ADR 0184,
/// decision 2). No copy is left on disk. What its outbox had not run is
/// abandoned in it: it runs where it was queued, and never again from the
/// file (decision 6).
fn copy(path: &Path) -> Result<(i64, Connection), Error> {
    let sql = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    sql.busy_timeout(std::time::Duration::from_secs(5))?;
    let snapshot = sql.unchecked_transaction()?;
    let head = crate::events::head(&snapshot)?;
    let mut copy = Connection::open_in_memory()?;
    rusqlite::backup::Backup::new(&snapshot, &mut copy)?.run_to_completion(
        i32::MAX,
        std::time::Duration::ZERO,
        None,
    )?;
    crate::outbox::abandon_carried(&copy)?;
    Ok((head, copy))
}

/// Whether the name `name` in a Project's data folder stays out of its
/// file: the kernel's own there, what is written half, or what a module
/// keeps for its machine alone (`stays`), in any case of letters, as some
/// disks tell none apart. What a file holds by such a name does not land.
fn stays_out(name: &str, stays: &[String]) -> bool {
    // Up and down: what is small in two ways is big in one. And some disks
    // pass over marks that are no letter.
    let plain = |name: &str| {
        let name = name.to_uppercase().to_lowercase();
        name.replace(|one: char| !one.is_ascii() && !one.is_alphanumeric(), "")
    };
    let name = &*plain(name);
    LEFT.contains(&name)
        || stays.iter().any(|stays| plain(stays) == name)
        || name == MANIFEST
        || name.starts_with(DATABASE)
        || name.ends_with(UNFINISHED)
}

/// Takes away what is in `folder`, as a file that did not land left it:
/// the folder was empty before.
fn emptied(folder: &Path) {
    for one in std::fs::read_dir(folder).into_iter().flatten().flatten() {
        let _ = gone(&one.path());
    }
}

/// Removes `path`, a file or a folder with all in it.
fn gone(path: &Path) -> io::Result<()> {
    match std::fs::symlink_metadata(path)?.is_dir() {
        true => crate::host::remove_all(path),
        false => crate::host::remove_left(path),
    }
}

/// What is not a Project's file, or not one whole, whatever was wrong.
pub(crate) fn not_one<E>(_: E) -> Refusal {
    Refusal::invalid("This is not a Project's file from Banda, or not whole.")
}

/// Writes an entry of a file `to` this machine: the one place that does. It
/// fails as this machine does where it could not write, and else the file is
/// refused, as one cut short.
fn laid(entry: &mut tar::Entry<'_, impl Read>, to: &Path) -> Result<(), Error> {
    entry
        .unpack(to)
        .map(drop)
        .map_err(|error| match error.kind() {
            io::ErrorKind::StorageFull
            | io::ErrorKind::PermissionDenied
            | io::ErrorKind::ReadOnlyFilesystem
            | io::ErrorKind::QuotaExceeded => error.into(),
            _ => not_one(error).into(),
        })
}

/// Reads a file from `from` into `projects/`: its Project's manifest as
/// `land` makes it this machine's, its store and its data, aside till they
/// are put in place. Answers what it held, the manifest and that. What
/// is not such a file, or not whole, is refused as invalid: one without
/// its store, or with a name that leaves its folder. What its data would keep
/// out ([`stays_out`]) does not land, as an older Banda packed more.
fn read(
    from: impl Read,
    projects: &Path,
    stays: &[String],
    land: impl FnOnce(&mut Manifest) -> Result<(), Refusal>,
) -> Result<(Contents, Manifest, Aside), Error> {
    let mut tar = tar::Archive::new(zstd::Decoder::new(from).map_err(not_one)?);
    let mut entries = tar.entries().map_err(not_one)?;
    let contents = said(&next(&mut entries, CONTENTS)?)?;
    let mut manifest = own(&mut entries)?;
    if contents.projects.iter().all(|held| held.id != manifest.id) {
        return Err(not_one(()).into());
    }
    land(&mut manifest)?;
    let mut stored = false;
    let mut bundled = false;
    let wants_bundle = contents.projects.iter().any(|held| held.folder.is_some());
    // Its store and its folder's bundle take their names last, over what else
    // it holds: till then by names no file knows.
    let [store, bundle] = [(); 2].map(|()| ProjectId::new().to_string());
    let aside = Aside::write(projects, &manifest, |into| {
        for entry in entries {
            let mut entry = entry.map_err(not_one)?;
            let path = entry.path().map_err(not_one)?.into_owned();
            let to = match path.strip_prefix(DATA) {
                _ if path == Path::new(STORE) && !stored => {
                    stored = true;
                    into.join(&store)
                }
                _ if path == Path::new(BUNDLE) && wants_bundle && !bundled => {
                    bundled = true;
                    into.join(&bundle)
                }
                Ok(inside) if within(inside) && kept_out(inside, stays) => continue,
                Ok(inside) if within(inside) => into.join(inside),
                _ => return Err(not_one(()).into()),
            };
            // A folder comes before what it holds, as the file is written.
            let kind = entry.header().entry_type();
            if !matches!(kind, tar::EntryType::Directory | tar::EntryType::Regular) {
                return Err(not_one(()).into());
            }
            laid(&mut entry, &to)?;
        }
        if !stored || bundled != wants_bundle {
            return Err(not_one(()).into());
        }
        let_out(into, stays)?;
        crate::host::rename(&into.join(store), &into.join(DATABASE))?;
        if bundled {
            crate::host::rename(&into.join(bundle), &into.join(BUNDLE))?;
        }
        Ok(())
    })?;
    Ok((contents, manifest, aside))
}

#[cfg(test)]
mod tests {
    use super::written::entry;
    use super::*;

    #[test]
    fn only_a_name_inside_its_folder_lands() {
        assert!(within(Path::new("files/a/notes.md")));
        assert!(!within(Path::new("")));
        assert!(!within(Path::new("../x")));
        assert!(!within(Path::new("files/../../x")));
        assert!(!within(Path::new("/etc/passwd")));
    }

    /// It says nothing of the file: it may be asked again.
    #[test]
    fn a_store_this_machine_has_no_room_for_is_refused_as_busy() {
        let store = tempfile::NamedTempFile::new().unwrap();
        store.as_file().set_len(4096).unwrap();
        let fits = |tenths| fits(store.path(), tenths, ("Restoring", "restore"));
        assert!(fits(13).is_ok());
        assert_eq!(fits(1 << 50).unwrap_err().code, crate::Code::Busy);
    }

    #[test]
    fn what_the_outbox_had_not_run_is_abandoned_in_the_copy_and_the_store_is_untouched() {
        use crate::store::{KERNEL, KERNEL_MIGRATIONS, migrate};
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join(DATABASE);
        let mut sql = Connection::open(&path).unwrap();
        migrate(&mut sql, KERNEL, KERNEL_MIGRATIONS).unwrap();
        for state in ["pending", "running", "done"] {
            sql.execute(
                "INSERT INTO kernel_outbox (module, kind, key, payload, state, next_at, created_at)
                 VALUES ('notes', 'publish', 'feed', '{}', ?1, 0, 0)",
                [state],
            )
            .unwrap();
        }
        let states = |sql: &Connection| -> Vec<String> {
            let mut read = sql
                .prepare("SELECT state FROM kernel_outbox ORDER BY id")
                .unwrap();
            let rows = read.query_map([], |row| row.get(0)).unwrap();
            rows.map(Result::unwrap).collect()
        };
        let (_, copied) = copy(&path).unwrap();
        assert_eq!(states(&copied), ["abandoned", "abandoned", "done"]);
        // Unsettled: its module hears it where the file opens (#3555).
        let unsettled: i64 = copied
            .query_row(
            "SELECT COUNT(*) FROM kernel_outbox WHERE state = 'abandoned' AND settled_at IS NULL",
            [],
            |row| row.get(0),
            )
            .unwrap();
        assert_eq!(unsettled, 2);
        assert_eq!(states(&sql), ["pending", "running", "done"]);
    }

    fn made(contents: &[u8], rest: &[(&str, &[u8])]) -> Vec<u8> {
        let mut tar = tar::Builder::new(zstd::Encoder::new(Vec::new(), 0).unwrap());
        entry(&mut tar, Path::new(CONTENTS), contents).unwrap();
        for (name, bytes) in rest {
            // By its bytes: the builder refuses a name that leaves.
            let mut header = tar::Header::new_gnu();
            header.as_gnu_mut().unwrap().name[..name.len()].copy_from_slice(name.as_bytes());
            header.set_mode(0o644);
            header.set_size(bytes.len() as u64);
            header.set_cksum();
            tar.append(&header, *bytes).unwrap();
        }
        tar.into_inner().unwrap().finish().unwrap()
    }

    fn read_in(projects: &Path, bytes: Vec<u8>) -> Result<Contents, Refusal> {
        let read = read(io::Cursor::new(bytes), projects, &[], |_| Ok(()));
        Ok(read?.0)
    }

    #[test]
    fn a_file_of_a_newer_format_or_none_of_banda_s_is_refused_and_lands_nothing() {
        let projects = tempfile::tempdir().unwrap();
        let newer = serde_json::json!({
            "format": FORMAT + 1, "made_at": 0, "made_by": "9.0.0", "host": "", "projects": [],
        });
        let refused = read_in(projects.path(), made(newer.to_string().as_bytes(), &[]));
        let refused = refused.unwrap_err();
        let both = format!("Banda 9.0.0, newer than this Banda's {}", crate::version());
        assert!(refused.message.contains(&both), "{refused:?}");
        assert!(refused.message.contains("update Banda here"), "{refused:?}");
        let other = read_in(projects.path(), made(b"{}", &[]));
        assert_eq!(other.unwrap_err().code, crate::Code::Invalid);
        let garbage = read_in(projects.path(), b"not zstd".to_vec());
        assert!(garbage.is_err());
        assert_eq!(std::fs::read_dir(projects.path()).unwrap().count(), 0);
    }

    #[test]
    fn a_name_that_leaves_or_no_store_lands_nothing_and_one_its_data_keeps_out_stays_out() {
        let projects = tempfile::tempdir().unwrap();
        let id = ProjectId::new();
        let held = Held {
            id,
            name: "x".into(),
            epoch: 0,
            head: 0,
            data: PathBuf::new(),
            folder: None,
            copies: Vec::new(),
        };
        let contents = Contents {
            format: FORMAT,
            made_at: 0,
            made_by: String::new(),
            host: String::new(),
            projects: vec![held],
        };
        let mut manifest = serde_json::to_value(Manifest::new(
            projects.path(),
            "x",
            crate::Participant::Person(crate::PersonId::new()),
            CommandId::new(),
        ))
        .unwrap();
        manifest["id"] = serde_json::json!(id);
        let (contents, manifest) = (
            serde_json::to_vec(&contents).unwrap(),
            serde_json::to_vec(&manifest).unwrap(),
        );
        let wrong: [&[(&str, &[u8])]; 3] = [
            &[("store.sqlite3", b""), ("data/../../escaped", b"x")],
            &[("store.sqlite3", b""), ("store.sqlite3", b"")],
            &[("data/files", b"")],
        ];
        for rest in wrong {
            let mut entries = vec![("data/project.json", &manifest[..])];
            entries.extend_from_slice(rest);
            let refused = read_in(projects.path(), made(&contents, &entries));
            assert_eq!(refused.unwrap_err().code, crate::Code::Invalid, "{rest:?}");
            assert_eq!(std::fs::read_dir(projects.path()).unwrap().count(), 0);
        }
        assert!(!projects.path().parent().unwrap().join("escaped").exists());
        let kept = [
            "move.json",
            "Move.JSON",
            "mov\u{200c}e.pending",
            "move.json::$DATA",
            "move.json. ",
            "Project.sqlite3",
            "project.sqlite3-wal",
            "Project.sqlite3.Before-update-WAL",
            "Project.json.NEW",
            "PROJECT.json",
            "folder.bundle",
            "kept-here",
            "Kept-Here",
        ];
        let named = kept.iter().chain(&["else.txt", "заметки"]);
        let named: Vec<_> = named.map(|name| format!("data/{name}")).collect();
        let mut entries = vec![("data/project.json", &manifest[..]), ("store.sqlite3", b"")];
        entries.extend(named.iter().map(|name| (&**name, &b"{}"[..])));
        let file = io::Cursor::new(made(&contents, &entries));
        let stays = ["kept-here", "кэш"].map(str::to_owned);
        let (.., aside) = read(file, projects.path(), &stays, |_| Ok(())).unwrap();
        let names = std::fs::read_dir(aside.path()).unwrap();
        let mut names: Vec<_> = names.map(|one| one.unwrap().file_name()).collect();
        names.sort();
        // What is no name of them but on Windows stays as it is elsewhere.
        names.retain(|name| cfg!(windows) || !name.to_string_lossy().starts_with("move.json"));
        assert_eq!(names, ["else.txt", MANIFEST, DATABASE, "заметки"]);
        // The kernel's own, and the file's store, not what is named as they.
        for own in [MANIFEST, DATABASE] {
            let own = std::fs::read(aside.path().join(own)).unwrap();
            assert_ne!(own, b"{}");
        }
    }
}
