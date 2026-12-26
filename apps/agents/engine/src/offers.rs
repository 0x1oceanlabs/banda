//! What each Harness entry offers on this machine, its models and their
//! efforts, as its last new session (no fork) offered them before Banda
//! set any, in whichever Project (ADR 0114, decision 5): their values are
//! the Harness's own, never a Task's choice. A new Task offers them before
//! its first turn, and shows them for what its `[start]` leaves out. They
//! keep no commands or skills, which are a Project's; an entry's own, which
//! are no Project's, are asked for apart ([`own`]).
//!
//! An entry's offer is of one version of its CLI. As a Task on it is read,
//! or what a new one starts with, and another version is installed by then,
//! Banda asks that one in a session with no prompt ([`now`]), once; so a
//! new model shows in every Task, not only where one started since (#5162).
//!
//! Kept in the engine's state folder, so they outlast a restart. A file
//! lost or unread only means a new Task waits for its first turn to
//! offer them, as before.

pub(crate) mod own;

use crate::live::Live;
use crate::model::{Fact, Offer, ThreadId};
use crate::{Agents, effects, emit_in_project, transcript};
use banda_harnesses::Harnesses;
use banda_kernel::{Call, Error, ModuleProject, Participant, PersonId, ProjectId};
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Its file, in the engine's state folder.
pub const FILE: &str = "offers.json";

/// How long before a CLI that did not answer is asked again.
const AGAIN: Duration = Duration::from_secs(10 * 60);

#[derive(Default)]
pub struct Offers {
    /// Where they are kept; none in a test that gives none.
    file: Option<PathBuf>,
    known: Mutex<BTreeMap<String, Offer>>,
    /// What came of asking each entry's updated CLI.
    asked: Mutex<HashMap<String, Arc<tokio::sync::Mutex<Asked>>>>,
    /// What each said of its own commands.
    pub(crate) own: own::Own,
}

/// The CLI's version an entry was last asked at in each Project, and when:
/// one that did not answer there is not asked again at each read. Held while
/// it is asked, so who waits finds the answer.
type Asked = HashMap<ProjectId, (String, Instant)>;

impl Offers {
    /// The offers `file` keeps, read once.
    pub fn kept_in(file: PathBuf) -> Self {
        let bytes = std::fs::read(&file).unwrap_or_default();
        Self {
            known: Mutex::new(serde_json::from_slice(&bytes).unwrap_or_default()),
            file: Some(file),
            asked: Default::default(),
            own: Default::default(),
        }
    }

    /// What entry `harness` offers here on its own, if it ran.
    pub fn of(&self, harness: &str) -> Option<Offer> {
        self.known.lock().unwrap().get(harness).cloned()
    }

    /// Keeps `offer` as entry `harness`'s, without the Project's commands
    /// and skills; the file is written only when it changed.
    pub fn keep(&self, harness: &str, offer: &Offer) {
        let offer = Offer {
            slash_commands: Vec::new(),
            skills: Vec::new(),
            own: None,
            ..offer.clone()
        };
        let mut known = self.known.lock().unwrap();
        if known.get(harness) == Some(&offer) {
            return;
        }
        known.insert(harness.to_owned(), offer);
        if let Some(file) = &self.file
            && let Err(error) = write(file, &known)
        {
            tracing::warn!(%error, "what a Harness offers could not be kept");
        }
    }
}

/// What entry `harness` offers with its CLI as installed now, for a read by
/// `person`: as kept, or asked first where another version offered that.
/// None for an entry that never ran here, which shows another's; for
/// another Person's own; and where the CLI says no version or its Harness
/// does not answer.
async fn now(
    live: &Live,
    harnesses: &Harnesses,
    project: &ModuleProject,
    harness: &str,
    person: Option<PersonId>,
) -> Option<Offer> {
    let offers = live.offers();
    offers.of(harness)?;
    let entry = harnesses.get(harness).ok()?;
    if entry.person.is_some() && entry.person != person {
        return None;
    }
    let version = banda_harnesses::cli::installed(&*project.environment(), &entry).await?;
    let kept = || {
        offers
            .of(harness)
            .filter(|o| o.cli.as_ref() == Some(&version))
    };
    if let Some(kept) = kept() {
        return Some(kept);
    }
    let entrys = (offers.asked.lock().unwrap().entry(harness.to_owned()))
        .or_default()
        .clone();
    let mut asked = entrys.lock().await;
    if let Some(kept) = kept() {
        return Some(kept);
    }
    let here = project.id();
    if (asked.get(&here)).is_some_and(|(at, when)| *at == version && when.elapsed() < AGAIN) {
        return None;
    }
    asked.insert(here, (version.clone(), Instant::now()));
    let connection = match live
        .connection(project, harnesses, &entry, None, None)
        .await
    {
        Ok(connection) => connection,
        Err(error) => {
            tracing::info!(%error, harness, "an updated CLI was not asked what it offers");
            return None;
        }
    };
    let _held = connection.keep(None);
    let session = match connection.aside(&project.outside_copy().folder()).await {
        Ok(session) => session,
        Err(ending) => {
            let why = ending.reason;
            tracing::info!(?why, harness, "an updated CLI did not say what it offers");
            return None;
        }
    };
    let offered = session.offered();
    session.close().await;
    offers.keep(harness, &offered?);
    kept()
}

/// Looks, apart from the read that asks, whether entry `harness` offers
/// something else since its CLI was updated: `project` hears it, for its new
/// Tasks, and `thread`, which runs on the entry and offers what the version
/// beside it did, offers its models too.
fn look(
    live: Arc<Live>,
    harnesses: Harnesses,
    project: ModuleProject,
    harness: String,
    person: Option<PersonId>,
    thread: Option<(ThreadId, Option<String>)>,
) {
    // What the read answers, whichever Project's has the CLI asked.
    let read = live.offers().of(&harness);
    tokio::spawn(async move {
        let Some(offer) = now(&live, &harnesses, &project, &harness, person).await else {
            return;
        };
        let news = read.as_ref() != Some(&offer);
        let thread = thread.filter(|(_, cli)| *cli != offer.cli);
        if !news && thread.is_none() {
            return;
        }
        let banda = Participant::Person(effects::banda(&project));
        let written: Result<(), Error> = project
            .write(move |tx| {
                if let Some((thread, _)) = thread {
                    transcript::takes_models(tx, thread, &harness, &offer)?;
                }
                if !news {
                    return Ok(());
                }
                emit_in_project(tx, banda, &Fact::HarnessOffered { harness })
            })
            .await;
        if let Err(error) = written {
            tracing::warn!(%error, "what an updated CLI offers could not be written");
        }
    });
}

impl Agents {
    /// Looks whether `harness` offers other models since its CLI was updated,
    /// for whoever `call` answers ([`look`]).
    pub(crate) fn look_at_offer(
        &self,
        call: &Call,
        harness: String,
        thread: Option<(ThreadId, Option<String>)>,
    ) {
        let (live, harnesses) = (self.live.clone(), self.harnesses.clone());
        let project = call.project().clone();
        look(live, harnesses, project, harness, call.person(), thread);
    }
}

/// Makes `folder`, the engine's state folder or one in it.
fn make(folder: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(folder)
}

/// Writes `known` whole or not at all: beside the file first, then
/// renamed over it.
fn write(file: &Path, known: &BTreeMap<String, Offer>) -> std::io::Result<()> {
    if let Some(folder) = file.parent() {
        make(folder)?;
    }
    let mut aside = file.as_os_str().to_owned();
    aside.push(".new");
    let aside = Path::new(&aside);
    std::fs::write(aside, serde_json::to_vec(known)?)?;
    banda_system::host::rename(aside, file)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_offer_is_kept_without_its_projects_commands_and_read_again() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join(FILE);
        let offer = Offer {
            plans: true,
            options: vec![crate::model::HarnessOption {
                id: "fast".into(),
                name: "Fast".into(),
                description: None,
                category: None,
                value: crate::model::OptionValue::Toggle(false),
                choices: Vec::new(),
            }],
            skills: vec![crate::model::Skill {
                name: "review".into(),
                description: String::new(),
            }],
            ..Offer::default()
        };
        Offers::kept_in(file.clone()).keep("claude", &offer);
        let again = Offers::kept_in(file).of("claude").unwrap();
        assert!(again.plans);
        assert_eq!(again.options, offer.options);
        assert!(again.skills.is_empty(), "a Project's own");
        assert_eq!(Offers::default().of("claude"), None);
    }
}
