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
use crate::model::{DEFAULT_MODEL, Fact, HarnessOption, Offer, OptionValue, ThreadId};
use crate::{Agents, effects, emit_in_project, sending, transcript};
use banda_harnesses::{Harness, Harnesses, PickedModel, Runs};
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

    /// What a new Task on entry `id` runs, as the `agents.toml` at `file`
    /// and what the entry offers say; none where that is not known. One that
    /// offered nothing yet runs what the file names, by the names another
    /// account of its Harness offers. A model `picked` on an account of its
    /// Harness goes before the file's, where this one has it too.
    pub(crate) fn starting(
        &self,
        harnesses: &Harnesses,
        file: Option<&Path>,
        id: &str,
        picked: Option<&PickedModel>,
    ) -> Option<Runs> {
        let entry = harnesses.find(id)?;
        let start = file.map_or_else(Default::default, |file| sending::start(file, id));
        let own = self.of(id);
        // Its mode has no part in it.
        let mut chosen = start.over(own.as_ref(), Default::default()).options;
        let is_own = own.is_some();
        let offer = self.known_of(harnesses, &entry)?;
        let model = &offer.options[HarnessOption::model_among(&offer.options)?];
        let picked = picked.filter(|one| harnesses.alike(&one.harness, id));
        let word = picked.and_then(|one| self.word_on(harnesses, model, id, one));
        let instead = picked.is_some() && word.is_none();
        if let Some(word) = word {
            chosen.insert(model.id.clone(), OptionValue::Choice(word));
        }
        let mut runs = offer.runs(&chosen)?;
        // What another's own default is says nothing of this one's.
        let own_default = OptionValue::Choice(DEFAULT_MODEL.to_owned());
        if !is_own {
            if chosen.get(&model.id).is_none_or(|one| *one == own_default) {
                runs.model = None;
            }
            runs.guessed = Some(DEFAULT_MODEL.to_owned());
        }
        runs.instead = instead;
        Some(runs)
    }

    /// What `entry` offered, else what an account like it did.
    fn known_of(&self, harnesses: &Harnesses, entry: &Harness) -> Option<Offer> {
        self.of(&entry.id).or_else(|| {
            Some(Offer {
                options: self.borrowed(harnesses, entry)?,
                ..Offer::default()
            })
        })
    }

    /// The word entry `id` has among its models, `offered`, for the one
    /// `picked`, which may be of another account; none where it has no such
    /// model, and then a Task there runs what it would without the pick.
    fn word_on(
        &self,
        harnesses: &Harnesses,
        offered: &HarnessOption,
        id: &str,
        picked: &PickedModel,
    ) -> Option<String> {
        if picked.harness == id {
            return Some(picked.model.clone());
        }
        let there = self.known_of(harnesses, &harnesses.find(&picked.harness)?)?;
        let there = &there.options[HarnessOption::model_among(&there.options)?];
        match there.model(&picked.model) {
            Some(model) => offered.word_for(&model).map(str::to_owned),
            // A default that does not say what it stands for may be another
            // here; one that is no one model, as `best`, is the same word.
            None if picked.model == DEFAULT_MODEL => None,
            None => (offered.choices.iter().any(|one| one.value == picked.model))
                .then(|| picked.model.clone()),
        }
    }

    /// The options an account like `harness` offers on this machine: one
    /// of its Harness and its kind that is on, the Harness's first entry
    /// before its other accounts. Its models and their efforts are the
    /// Harness's; what else an offer says is each entry's own.
    pub(crate) fn borrowed(
        &self,
        harnesses: &Harnesses,
        harness: &Harness,
    ) -> Option<Vec<HarnessOption>> {
        let mut alike = harnesses.views();
        alike.retain(|one| {
            one.enabled
                && one.id != harness.id
                && one.harness == harness.harness()
                && one.kind == harness.kind
        });
        alike.sort_by_key(|one| one.id != one.harness);
        let own = alike.iter().find_map(|one| self.of(&one.id))?;
        Some(own.options)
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

    /// A model picked on one account is asked of another by that one's word,
    /// and one it has not leaves it on its own (#5570).
    #[test]
    fn a_picked_model_is_each_accounts_by_its_own_word() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("harnesses.toml");
        let entry = |id: &str| format!("[[harness]]\nid = \"{id}\"\nof = \"claude\"\n");
        let entries: String = ["work", "home", "fresh"].map(entry).concat();
        std::fs::write(&file, entries).unwrap();
        let harnesses = Harnesses::load(&file).unwrap();
        let offers = Offers::default();
        let offer = |default: &str, others: &[(&str, &str)]| {
            let choice = |value: &str, name: &str, says: Option<&str>| crate::model::OptionChoice {
                value: value.into(),
                name: name.into(),
                description: says.map(Into::into),
                preview: None,
            };
            let own = choice(DEFAULT_MODEL, "Default (recommended)", Some(default));
            let others = others.iter().map(|(value, name)| choice(value, name, None));
            Offer {
                options: vec![HarnessOption {
                    id: "model".into(),
                    name: "Model".into(),
                    description: None,
                    category: Some("model".into()),
                    value: OptionValue::Choice(DEFAULT_MODEL.into()),
                    choices: std::iter::once(own).chain(others).collect(),
                }],
                ..Offer::default()
            }
        };
        let fable = ("claude-fable-5-2", "Fable 5.2");
        offers.keep("work", &offer("Opus 5.5", &[fable, ("best", "Best")]));
        offers.keep(
            "home",
            &offer(
                "Sonnet 5.6",
                &[("opus", "Opus 5.5"), ("fable", "Fable 5.2")],
            ),
        );
        let runs = |id: &str, on: &str, model: &str| {
            let picked = PickedModel {
                harness: on.to_owned(),
                model: model.to_owned(),
            };
            let runs = offers.starting(&harnesses, None, id, Some(&picked));
            let runs = runs.unwrap();
            let how = if runs.instead { " instead" } else { "" };
            runs.model.map(|model| model.value + how)
        };
        let is = |value: &str| Some(value.to_owned());
        assert_eq!(runs("work", "work", fable.0), is(fable.0));
        assert_eq!(runs("home", "work", fable.0), is("fable"));
        // Work's default is Home's Opus; Home's Sonnet is none of Work's.
        assert_eq!(runs("home", "work", "default"), is("opus"));
        assert_eq!(runs("work", "home", "default"), is("default instead"));
        assert_eq!(runs("work", "home", "opus"), is("default"));
        // No one model is none anywhere.
        assert_eq!(runs("work", "work", "best"), None);
        assert_eq!(runs("home", "work", "best"), is("default instead"));
        assert_eq!(runs("fresh", "work", "best"), None);
        // A default that does not say what it is is no other's.
        offers.keep("work", &offer("The recommended model", &[fable]));
        assert_eq!(runs("home", "work", "default"), is("default instead"));
        offers.keep("work", &offer("Opus 5.5", &[fable, ("best", "Best")]));
        // One that offered nothing yet goes by the names of Work, both ways,
        // but for its default, which it has not said.
        assert_eq!(runs("fresh", "home", "fable"), is(fable.0));
        let guessed = |id: &str| offers.starting(&harnesses, None, id, None).unwrap().guessed;
        assert_eq!((guessed("work"), guessed("fresh")), (None, is("default")));
        assert_eq!(runs("home", "fresh", fable.0), is("fable"));
    }
}
