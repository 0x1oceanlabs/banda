//! Files of the Person's own device given a page in a machine's tab
//! (#3618): a picture they paste there, a file they drop from their file
//! manager. Their bytes come from the window a piece at a time into a
//! folder of the tab's own, out of every Project, which this module alone
//! owns; it goes as the tab goes, and at the engine's start, as no tab
//! outlives the engine. That of a popup which closed itself goes with the
//! tab that opened it: a picker may hand its opener a file and close, and
//! the browser reads it from the disk only as the opener sends it (#5432).
//! Each watch of the tab says which are whole (#3678).
//!
//! The files an Agent gives a page (#4998) are copied there first, each
//! opened through no link: the browser runs outside the Agent's fence and
//! reads a file as the page sends it, long after its path was checked. No
//! watch says them, as they are not the Person's.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;

use crate::acting::said;
use crate::machine::Work;
use crate::{Act, Shown, told};
use banda_bytes::{Unpinned, pin};
use banda_kernel::{Call, Code, Reach, Refusal};
use banda_system::host::pieces::{self, PIECE};
use banda_system::host::{NewFile, remove_all, rename};
use serde::{Deserialize, Serialize};
use tokio::sync::watch;
use ts_rs::TS;

const MB: u64 = 1024 * 1024;
/// The most a file given a page may hold.
pub const FILE: u64 = 50 * MB;
/// The most the files given a tab's pages hold together.
pub const TAB: u64 = 200 * MB;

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
    /// its last part.
    pub name: String,
    /// The byte of the file the piece starts at: the first is 0, each
    /// next one where the one before ended.
    #[ts(type = "number")]
    pub at: u64,
    /// The piece, base64: 512 KiB at most.
    pub data: String,
    /// Whether it is the file's last: an input gives a page only a file
    /// whose last piece came, and a watch says only that one. Left out,
    /// as by a window older than #3678, each piece is taken for it.
    #[serde(default = "yes")]
    #[ts(as = "Option<bool>", optional)]
    pub last: bool,
}

fn yes() -> bool {
    true
}

/// What `browser.take_files` takes: files given a machine's tab that go,
/// as the files given with them failed, and no page is given them.
#[derive(Clone, Debug, Serialize, Deserialize, TS, schemars::JsonSchema)]
#[ts(export, export_to = "browser/")]
pub struct TakeFiles {
    pub tab: u32,
    /// Their jobs, as `put_file` named them.
    pub jobs: Vec<String>,
}

/// A file of the Person's device given a machine's tab, whole.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "browser/")]
pub struct GivenFile {
    pub name: String,
    /// Its whole path on the tab's machine.
    pub path: String,
}

/// The most files a page is given at once, as the driver holds a batch of
/// the Person's to.
const FILES: usize = 100;

/// How long the driver has to give a page files: besides what an act has,
/// it waits for what was done there before, and for the chooser.
const UPLOADING: Duration = Duration::from_secs(45);

/// Copies made for a page, by their whole paths, each in a folder of its
/// own: dropped, they go, unless a page may hold them.
#[derive(Default)]
struct Copies {
    paths: Vec<String>,
    held: bool,
}

impl Drop for Copies {
    fn drop(&mut self) {
        if !self.held {
            let folders = self.paths.iter().filter_map(|to| Path::new(to).parent());
            clear(folders.map(Path::to_owned));
        }
    }
}

/// Whether the driver refused files before a page's field held them. One
/// whose Agent was stopped (`Forbidden`) may have given them by then.
pub(crate) fn unheld(refused: &Refusal) -> bool {
    matches!(
        refused.code,
        Code::Invalid | Code::NotFound | Code::Conflict
    )
}

/// The folder of the files given each tab, and which file each job is.
#[derive(Default)]
pub(crate) struct Given {
    /// None in a Banda, or a test, that keeps no such files.
    folder: Option<PathBuf>,
    /// In the order their first pieces came.
    jobs: Mutex<Vec<Job>>,
    /// The jobs the window took back, by their tabs, until those go: a
    /// piece of one that comes late, as a command once may, is refused.
    /// Locked after `jobs`.
    taken: Mutex<HashMap<u32, HashSet<String>>>,
    /// The popups that closed themselves before the tab that opened them,
    /// each with that tab, the oldest first: their folders stay until it
    /// goes.
    left: Mutex<Vec<(u32, u32)>>,
    /// Counts each time a tab's whole files may be others than before.
    changed: watch::Sender<u64>,
}

/// A file given `tab`, by the window's name for it.
struct Job {
    tab: u32,
    job: String,
    path: PathBuf,
    /// Whether its last piece came.
    whole: bool,
    /// How many inputs offered it a page, or may have: none takes it
    /// back while one does (#4214).
    offered: u32,
}

impl Job {
    fn is(&self, tab: u32, job: &str) -> bool {
        self.tab == tab && self.job == job
    }
}

impl Given {
    /// The files given tabs in `folder`. What is there now is of tabs of
    /// an engine before this one, all gone: it goes.
    pub fn in_folder(folder: PathBuf) -> Given {
        remove(&folder);
        Given {
            folder: Some(folder),
            ..Given::default()
        }
    }

    /// The folder of the files given `tab`, which may not be there yet.
    fn of_tab(&self, tab: u32) -> Option<PathBuf> {
        Some(self.folder.as_ref()?.join(tab.to_string()))
    }

    /// Keeps a piece of the file `put.job` for the tab: its first makes
    /// the file under its own name in a folder of the job's in the tab's.
    /// Answers the file's whole path.
    pub async fn put(&self, put: PutFile) -> Result<String, Refusal> {
        use base64::Engine as _;
        let folder = (self.of_tab(put.tab)).ok_or_else(keeps_none)?;
        if !job_named(&put.job) {
            return Err(Refusal::invalid("A job is letters, digits and - only."));
        }
        let piece = (put.data.len() <= PIECE.div_ceil(3) * 4)
            .then(|| base64::engine::general_purpose::STANDARD.decode(&put.data))
            .ok_or_else(|| Refusal::invalid("A piece is 512 KiB at most."))?
            .map_err(|_| Refusal::invalid("A piece is base64."))?;
        let (tab, job) = (put.tab, put.job);
        let path = {
            let mut jobs = self.jobs.lock().unwrap();
            let taken = self.taken.lock().unwrap();
            if taken.get(&tab).is_some_and(|jobs| jobs.contains(&job)) {
                return Err(taken_back());
            }
            match jobs.iter().find(|of| of.is(tab, &job)) {
                Some(known) => known.path.clone(),
                None => {
                    let path = folder.join(&job).join(safe(&put.name)?);
                    jobs.push(Job {
                        tab,
                        job: job.clone(),
                        path: path.clone(),
                        whole: false,
                        offered: 0,
                    });
                    path
                }
            }
        };
        let file = path.clone();
        tokio::task::spawn_blocking(move || keep(&folder, &file, put.at, &piece))
            .await
            .map_err(|_| Refusal::internal())?
            // Refused, it goes: it is given again whole, under another job.
            .inspect_err(|_| _ = self.take(tab, std::slice::from_ref(&job)))?;
        // Taken back, or its tab gone, while the piece was written: the
        // file goes again.
        let kept = (self.jobs.lock().unwrap().iter_mut())
            .find(|of| of.is(tab, &job))
            .map(|of| of.whole |= put.last)
            .is_some();
        if !kept {
            clear(self.of_tab(tab).map(|folder| folder.join(&job)));
            return Err(taken_back());
        }
        if put.last {
            self.tell();
        }
        Ok(path.to_string_lossy().into_owned())
    }

    /// An input offers a page of `tab` the files `jobs`, or may: none is
    /// taken back while one does (#4214).
    pub fn offer(&self, tab: u32, jobs: &[String]) {
        self.count(tab, jobs, |offered| offered + 1);
    }

    /// The input that offered `jobs` of `tab` was refused before a page
    /// held them.
    pub fn unoffer(&self, tab: u32, jobs: &[String]) {
        self.count(tab, jobs, |offered| offered.saturating_sub(1));
    }

    fn count(&self, tab: u32, jobs: &[String], by: impl Fn(u32) -> u32) {
        if jobs.is_empty() {
            return;
        }
        let mut kept = self.jobs.lock().unwrap();
        for of in kept
            .iter_mut()
            .filter(|of| of.tab == tab && jobs.contains(&of.job))
        {
            of.offered = by(of.offered);
        }
    }

    /// The files `jobs` of `tab` go, whole or not, from what is said and
    /// from its folder; a piece of one that comes after is refused, as is
    /// one of a job not begun yet. One a page was offered stays. Answers
    /// how many there were.
    pub fn take(&self, tab: u32, jobs: &[String]) -> u32 {
        let (jobs, taken) = {
            let mut kept = self.jobs.lock().unwrap();
            let offered = |job: &str| kept.iter().any(|of| of.is(tab, job) && of.offered > 0);
            let jobs: Vec<&String> = (jobs.iter())
                .filter(|job| job_named(job) && !offered(job))
                .collect();
            let before = kept.len();
            kept.retain(|of| !(of.tab == tab && jobs.contains(&&of.job)));
            let mut taken = self.taken.lock().unwrap();
            (taken.entry(tab).or_default()).extend(jobs.iter().map(|job| (*job).clone()));
            (jobs, before - kept.len())
        };
        if taken > 0 {
            self.tell();
        }
        clear(
            jobs.iter()
                .filter_map(|job| Some(self.of_tab(tab)?.join(job))),
        );
        u32::try_from(taken).unwrap_or(u32::MAX)
    }

    fn tell(&self) {
        self.changed.send_modify(|changes| *changes += 1);
    }

    /// Tells of each time a tab's whole files may be others than before.
    pub fn changes(&self) -> watch::Receiver<u64> {
        self.changed.subscribe()
    }

    /// The files given `tab`, each whole, in their order.
    pub fn whole(&self, tab: u32) -> Vec<GivenFile> {
        let jobs = self.jobs.lock().unwrap();
        (jobs.iter().filter(|of| of.tab == tab && of.whole))
            .map(|Job { path, .. }| GivenFile {
                name: (path.file_name().unwrap_or_default().to_string_lossy()).into_owned(),
                path: path.to_string_lossy().into_owned(),
            })
            .collect()
    }

    /// The whole path of the file `job` gave `tab`, for its page.
    pub fn path(&self, tab: u32, job: &str) -> Result<String, Refusal> {
        let jobs = self.jobs.lock().unwrap();
        let given = (jobs.iter())
            .find(|of| of.is(tab, job) && of.whole)
            .ok_or_else(|| {
                Refusal::not_found("That file was not given this tab: give it again.")
            })?;
        Ok(given.path.to_string_lossy().into_owned())
    }

    /// The tabs `tabs` are gone: so are the files given them, and those of
    /// the popups that closed themselves before them.
    pub fn forget(&self, tabs: impl IntoIterator<Item = u32>) {
        let mut gone: Vec<u32> = tabs.into_iter().collect();
        self.unsay(&gone);
        let mut left = self.left.lock().unwrap();
        // The files of one that closed itself stay with its opener, though
        // a call that kept or took one of them ends after.
        gone.retain(|tab| !left.iter().any(|(popup, _)| popup == tab));
        let popups: Vec<u32> = (left.extract_if(.., |(_, opener)| gone.contains(opener)))
            .map(|(popup, _)| popup)
            .collect();
        gone.extend(popups);
        clear(gone.into_iter().filter_map(|tab| self.of_tab(tab)));
    }

    /// `tab`, a popup of `opener`'s, which is open still, closed itself:
    /// its files are given no page any more, and go with `opener`. Of those
    /// left `opener` the oldest go before, so that they hold `TAB` at most.
    pub fn leave(&self, tab: u32, opener: u32) {
        self.unsay(&[tab]);
        let mut left = self.left.lock().unwrap();
        // A popup's own go up with it.
        (left.iter_mut().filter(|(_, of)| *of == tab)).for_each(|(_, of)| *of = opener);
        // One given no file leaves none.
        if self.of_tab(tab).is_some_and(|folder| folder.exists()) {
            left.push((tab, opener));
        }
        let mut hold = 0;
        let over: Vec<u32> = (left.iter().rev().filter(|(_, of)| *of == opener))
            .map(|(popup, _)| *popup)
            .skip_while(|popup| {
                hold += self.of_tab(*popup).map_or(0, |folder| held(&folder));
                hold <= TAB
            })
            .collect();
        left.retain(|(popup, _)| !over.contains(popup));
        clear(over.into_iter().filter_map(|tab| self.of_tab(tab)));
    }

    /// The files given `tabs` are given no page and said no more.
    fn unsay(&self, tabs: &[u32]) {
        (self.jobs.lock().unwrap()).retain(|of| !tabs.contains(&of.tab));
        let mut taken = self.taken.lock().unwrap();
        tabs.iter().for_each(|tab| _ = taken.remove(tab));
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
        let tab = put.tab;
        self.actor(call, tab)?;
        let path = self.tabs.files.put(put).await;
        self.still(call, tab)?;
        path
    }

    /// The Person may still act on `tab`: where it is gone meanwhile,
    /// what was kept of it after its files went goes too.
    fn still(&self, call: &Call, tab: u32) -> Result<(), Refusal> {
        if let Err(refused) = self.actor(call, tab) {
            if refused.code == banda_kernel::Code::NotFound {
                self.tabs.files.forget([tab]);
            }
            return Err(refused);
        }
        Ok(())
    }

    /// Gives a page of a machine's tab files of the folder the call works
    /// in, as `act` says (#4998): the page gets the engine's own copies, so
    /// what was checked is what goes. In a tab of the Person's window the
    /// files are theirs to give. Answers `done`, or that none was given.
    pub(crate) async fn upload(
        &self,
        call: &Call,
        mut act: Act,
        done: &str,
    ) -> Result<String, Refusal> {
        let tab = act.tab;
        let theirs = "your Person gives its page files. Hand it to them with browser_handoff, \
                      and name the file in why";
        let driver = self.driver_of(call, tab, theirs)?;
        // Asked before a file is copied for nothing.
        self.may(&driver, call, tab, Work::Acts).await?;
        let asked = act.files.take().unwrap_or_default();
        let mut copies = self.copied(call, tab, asked).await?;
        act.files = Some(copies.paths.clone());
        let params = serde_json::to_value(&act).map_err(|_| Refusal::internal())?;
        // Again, as the Person may have stopped it while they were copied.
        let checked = self.may(&driver, call, tab, Work::Acts).await?;
        // From here a page may hold them, also where the call is let go of.
        copies.held = true;
        let answer = self
            .let_in(
                &driver,
                call,
                tab,
                "act",
                (params, checked),
                UPLOADING,
                Work::Acts,
            )
            .await;
        let no_chooser = answer.as_ref().is_ok_and(|did| did["no_chooser"] == true);
        copies.held = match &answer {
            Ok(_) => !no_chooser,
            Err(refused) => !unheld(refused),
        };
        let pressed = act.target.as_deref().unwrap_or_default();
        let none = format!("The page opened no file chooser for {pressed}: no file was given.");
        let done = if no_chooser { &none } else { done };
        let work = (Work::Acts, Some(done));
        let shown: Shown = match answer {
            Ok(answer) => self.landed(call, (tab, false), work, answer).await?,
            Err(refused) => {
                let on = (tab, Work::Acts);
                return Err(self.unlanded(&driver, call, on, refused).await);
            }
        };
        Ok(told(done, &shown, false))
    }

    /// Copies the files `asked` of the folder `call` works in for a page
    /// of its machine's tab `tab`: inside that folder, their links
    /// followed, for an Agent.
    async fn copied(&self, call: &Call, tab: u32, asked: Vec<String>) -> Result<Copies, Refusal> {
        if asked.len() > FILES {
            return Err(Refusal::invalid(format!(
                "A page is given {FILES} files at once at most."
            )));
        }
        let files = (asked.into_iter())
            .map(|asked| Ok((Reach::of(call, &asked)?.into_path(), asked)))
            .collect::<Result<Vec<_>, Refusal>>()?;
        let tab = self.tabs.files.of_tab(tab).ok_or_else(keeps_none)?;
        tokio::task::spawn_blocking(move || {
            let mut copies = Copies::default();
            for (path, asked) in &files {
                // Two of one name are apart, each in a folder of its own.
                let folder = tab.join(uuid::Uuid::now_v7().to_string());
                let to = folder.join(name(path, asked));
                copies.paths.push(said(to.clone())?);
                copy(&tab, &to, path, asked)?;
            }
            Ok(copies)
        })
        .await
        .map_err(|_| Refusal::internal())?
    }

    /// Takes back the files `take.jobs` the Person gave the machine's tab
    /// `take.tab`, as the files given with them failed: only the Person
    /// who may act there, never an Agent. Answers how many there were.
    pub(crate) fn take_files(&self, call: &Call, take: TakeFiles) -> Result<u32, Refusal> {
        self.actor(call, take.tab)?;
        let taken = self.tabs.files.take(take.tab, &take.jobs);
        self.still(call, take.tab)?;
        Ok(taken)
    }
}

/// Whether `job` is a name of a job: letters, digits and `-`.
fn job_named(job: &str) -> bool {
    !job.is_empty() && job.len() <= 64 && job.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
}

fn keeps_none() -> Refusal {
    Refusal::app_unavailable("This Banda keeps no files for a page.")
}

/// A piece of a file the window took back.
fn taken_back() -> Refusal {
    Refusal::conflict("That file was taken back: give it again.")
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
    match name {
        "" | "." | ".." => Err(Refusal::invalid("A file given a page has a name.")),
        _ => Ok(name.to_owned()),
    }
}

/// Keeps `piece` at byte `at` of `file`, in its tab's folder `tab`,
/// within both bounds.
fn keep(tab: &Path, file: &Path, at: u64, piece: &[u8]) -> Result<(), Refusal> {
    let end = at.saturating_add(piece.len() as u64);
    fits(tab, file, end, end.saturating_sub(size(file)))?;
    match pieces::keep(file, at, piece) {
        Ok(true) => Ok(()),
        Ok(false) => Err(Refusal::conflict(
            "That piece is not the next one: give the file again.",
        )),
        Err(error) => Err(unkept(&error)),
    }
}

fn unkept(error: &std::io::Error) -> Refusal {
    Refusal::new(
        Code::Internal,
        format!("The file could not be kept: {error}."),
    )
}

/// Refuses `file` of `whole` bytes, `more` of them new in its tab's
/// folder `tab`, past either bound.
fn fits(tab: &Path, file: &Path, whole: u64, more: u64) -> Result<(), Refusal> {
    if whole > FILE {
        let name = file.file_name().unwrap_or_default().to_string_lossy();
        return Err(Refusal::invalid(format!(
            "{name} is over {} MB: it goes to no page yet.",
            FILE / MB
        )));
    }
    if held(tab) + more > TAB {
        return Err(Refusal::invalid(format!(
            "With this, the tab would hold over {} MB of files given it. Give fewer, \
             or close it to free them.",
            TAB / MB
        )));
    }
    Ok(())
}

/// The name a page hears of the file `asked`, which the guard read as
/// `path`: a link's own, not that of the file it leads to.
fn name<'a>(path: &'a Path, asked: &'a str) -> &'a std::ffi::OsStr {
    let asked = Path::new(asked).file_name();
    asked.or(path.file_name()).unwrap_or_default()
}

/// Copies the file at `path`, as the guard read `asked`, to `to` in the
/// tab's folder `tab`, within both bounds. It is opened through no link,
/// so it is the one the guard saw the way to.
fn copy(tab: &Path, to: &Path, path: &Path, asked: &str) -> Result<(), Refusal> {
    use std::io::Read as _;
    let pinned = pin(path).map_err(|why| match why {
        Unpinned::Missing => Refusal::not_found(format!("{asked} is not there.")),
        Unpinned::NoFile => Refusal::invalid(format!("{asked} is no file: a page takes files.")),
        Unpinned::Moved => {
            Refusal::conflict(format!("{asked} changed as it was read: give it again."))
        }
        Unpinned::Io(error) => Refusal::invalid(format!("{asked} could not be read: {error}.")),
    })?;
    fits(tab, to, pinned.size, pinned.size)?;
    let made = || {
        // Under a short name first: what is added to it as it is written
        // would make a long one too long.
        let short = to.with_file_name("new");
        let new = NewFile::at(&short)?;
        // Where it ended as it was opened: one that grows is cut.
        std::io::copy(&mut pinned.file.take(pinned.size), &mut new.writer()?)?;
        new.keep()?;
        rename(&short, to)
    };
    made().map_err(|error| unkept(&error))
}

/// Removes `folders` in a thread of its own: Windows may hold one for
/// seconds, as a program that read it ends, and who lets go of a tab
/// waits for none.
fn clear(folders: impl IntoIterator<Item = PathBuf>) {
    let folders: Vec<PathBuf> = folders.into_iter().collect();
    if !folders.is_empty() {
        std::thread::spawn(move || folders.iter().for_each(|folder| remove(folder)));
    }
}

/// Removes `folder` and all in it, where it is there.
fn remove(folder: &Path) {
    if let Err(error) = remove_all(folder)
        && error.kind() != std::io::ErrorKind::NotFound
    {
        tracing::warn!("could not remove {}: {error}", folder.display());
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    /// Gives `tab` a file of `bytes` bytes; answers its path.
    fn gave(given: &Given, tab: u32, bytes: u64) -> PathBuf {
        let file = given.of_tab(tab).unwrap().join("j1/notes.txt");
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::File::create(&file)
            .and_then(|made| made.set_len(bytes))
            .unwrap();
        file
    }

    /// `file` goes, in a thread of its own.
    fn goes(file: &Path) {
        let within = std::time::Instant::now() + Duration::from_secs(10);
        while file.exists() {
            assert!(std::time::Instant::now() < within, "it stayed for 10 s");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// A popup may hand its opener a file and close (#5432): its files stay
    /// until the opener goes, the newest of them, 200 MB at most.
    #[test]
    fn a_closed_popup_s_files_stay_as_long_as_the_tab_that_opened_it() {
        let dir = tempfile::tempdir().unwrap();
        let given = Given::in_folder(dir.path().join("given"));
        // One popup of a popup, and one of the tab's own.
        let [inner, outer, other] = [3, 2, 9].map(|tab| gave(&given, tab, 5));
        given.leave(3, 2);
        given.leave(2, 1);
        given.forget([9]);
        goes(&other);
        assert!(inner.exists() && outer.exists());

        // More than a tab may hold: the oldest go first.
        let more = gave(&given, 4, TAB - 5);
        given.leave(4, 1);
        goes(&inner);
        assert!(outer.exists() && more.exists());
        given.forget([1]);
        goes(&outer);
        goes(&more);
    }
}
