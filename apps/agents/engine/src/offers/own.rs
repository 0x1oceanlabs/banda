//! An entry's own commands and skills: its Person's and its Harness's, no
//! Project's (#2289). A Task in No Project starts with these alone, and a
//! Harness does not say of each whose it is. So it is asked in a session
//! with no message, in an empty folder of Banda's: what it names there is
//! no Project's. Its process is no Project's either: it holds no GitHub
//! token, and goes once it answered.
//!
//! A read answers what is kept, and has the entry asked behind it where
//! that is old. In memory, by what the entry runs, till its account
//! changes. One that wants a sign-in first answers nothing, and is asked
//! for none.

use super::Offers;
use crate::acp::{Commands, Connection};
use crate::model::{Fact, Skill, SlashCommand};
use crate::{Agents, OneHarness, clearing, effects, emit_in_project};
use banda_harnesses::hosts::Host;
use banda_harnesses::{Harness, Harnesses, github};
use banda_kernel::{
    Call, Environment, Error, ModuleProject, Participant, ProjectId, Refusal, WeakModuleProject,
};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::task::AbortHandle;
use ts_rs::TS;

/// The folder it is asked in, in the engine's state folder.
const FOLDER: &str = "no-project";

/// How long after it was asked an entry is asked again, as a read comes: a
/// skill its Person wrote since shows then.
const AGAIN: Duration = Duration::from_secs(10 * 60);

/// The same of one that could not be asked, which may pass.
const SOON: Duration = Duration::from_secs(60);

/// How long its session has to say them all, once it is open: Claude Code
/// and Codex say them at once.
const SAYS: Duration = Duration::from_secs(20);

/// What a Task in No Project on a Harness entry can ask it to run, with
/// Banda's own command. `at` is where the log of the Project it was read in
/// stood: `harness.offered` after it says that it reads otherwise.
#[derive(Clone, Debug, Serialize, Deserialize, TS)]
#[ts(export, export_to = "agents/")]
pub(crate) struct OwnCommands {
    #[ts(type = "number")]
    pub at: i64,
    pub slash_commands: Vec<SlashCommand>,
    pub skills: Vec<Skill>,
}

/// What each entry said, by its ID.
#[derive(Default)]
pub(crate) struct Own(Mutex<HashMap<String, Said>>);

#[derive(Default)]
struct Said {
    /// The entry it was asked as, what it said, or none, and when it is to
    /// be asked again.
    last: Option<(Harness, Option<Commands>, Instant)>,
    /// The entry it is asked as, by the task that asks, while that runs.
    asking: Option<(Harness, AbortHandle)>,
    /// Where the machine's log said last that its account changed.
    changed: i64,
    /// The Projects it was read in, whose windows hear that it reads
    /// otherwise.
    read_in: HashMap<ProjectId, WeakModuleProject>,
}

impl Said {
    /// Ends the task that asks, and the process it asks.
    fn give_up(&mut self) {
        if let Some((_, asking)) = self.asking.take() {
            asking.abort();
        }
    }
}

impl Own {
    fn of(&self, entry: &Harness) -> Option<Commands> {
        let said = self.0.lock().unwrap();
        let (of, commands, _) = said.get(&entry.id)?.last.as_ref()?;
        commands.clone().filter(|_| of == entry)
    }

    /// Has `entry`, read in `project`, asked by the task `ask` starts, where
    /// it is time and none asks it: it is given where the account changed
    /// last. One that asks an entry it is no more is given up.
    fn asks(&self, entry: &Harness, project: &ModuleProject, ask: impl FnOnce(i64) -> AbortHandle) {
        let mut said = self.0.lock().unwrap();
        let said = said.entry(entry.id.clone()).or_default();
        said.read_in.insert(project.id(), project.downgrade());
        let asked =
            (said.asking.as_ref()).is_some_and(|(of, asking)| of == entry && !asking.is_finished());
        let fresh = (said.last.as_ref())
            .is_some_and(|(of, _, until)| of == entry && Instant::now() < *until);
        if !asked && !fresh {
            said.give_up();
            said.asking = Some((entry.clone(), ask(said.changed)));
        }
    }

    /// Keeps what `entry` said, asked while its account changed last at
    /// `changed`; one that did not say this time keeps what it said before.
    /// Answers the Projects where it reads otherwise now: none for an
    /// account or an entry it is no more.
    fn keep(
        &self,
        entry: &Harness,
        changed: i64,
        answer: Result<Option<Commands>, String>,
    ) -> Vec<WeakModuleProject> {
        let before = self.of(entry);
        let mut said = self.0.lock().unwrap();
        let said = said.entry(entry.id.clone()).or_default();
        let its = (said.asking.as_ref()).is_some_and(|(of, _)| of == entry);
        if !its || said.changed != changed {
            return Vec::new();
        }
        let again = if answer.is_ok() { AGAIN } else { SOON };
        let now = answer.ok().flatten().or_else(|| before.clone());
        let news = now != before;
        said.last = Some((entry.clone(), now, Instant::now() + again));
        match news {
            true => said.read_in.values().cloned().collect(),
            false => Vec::new(),
        }
    }

    /// The account of entry `harness` changed, at `seq` of the machine's
    /// log, which each Project hears: what it said is of the one before,
    /// and a process that still asks goes with it. Answers the Projects it
    /// was read in, to the first that says so.
    fn changed(&self, harness: &str, seq: i64) -> Vec<WeakModuleProject> {
        let mut said = self.0.lock().unwrap();
        match said.get_mut(harness).filter(|said| said.changed < seq) {
            Some(said) => {
                said.give_up();
                (said.changed, said.last) = (seq, None);
                said.read_in.values().cloned().collect()
            }
            None => Vec::new(),
        }
    }
}

/// Banda's folder that entry `id` is asked in, beside `file`, the offers':
/// made anew, without what its Harness left there. One for each entry,
/// always the same, as a Harness may keep a record of each it ran in.
fn empty_folder(file: &Path, id: &str) -> std::io::Result<PathBuf> {
    let name = id.replace(|c: char| !c.is_alphanumeric() && c != '-', "_");
    let folder = file.with_file_name(FOLDER).join(name);
    match banda_system::host::remove_all(&folder) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => return Err(error),
        _ => super::make(&folder)?,
    }
    Ok(folder)
}

/// Asks `entry` its own commands, in a process of its own that ends with
/// this: none where its Harness says none before a message.
async fn ask(
    offers: &Offers,
    environment: Arc<dyn Environment>,
    harnesses: &Harnesses,
    entry: &Harness,
) -> Result<Option<Commands>, String> {
    let file = offers.file.as_deref().ok_or("no folder to ask it in")?;
    let folder = &empty_folder(file, &entry.id).map_err(|error| error.to_string())?;
    let credentials = github::credentials(harnesses, false, None).await;
    let harness = entry.apart(folder, credentials.map_err(|refused| refused.message)?);
    // As its Tasks start: with its own home where it cannot be shadowed.
    if let Err(error) = harness.make_shadow().await {
        tracing::warn!(%error, harness = %harness.id, "an account's home does not shadow its Harness's");
    }
    let started = Connection::start(environment, &harness).await;
    let connection = started.map_err(|failed| failed.to_string())?;
    let session = (connection.aside(folder).await).map_err(|ending| format!("{ending:?}"))?;
    let commands = session.commands(SAYS).await;
    if !connection.alive() {
        return Err("it ended while it was asked".to_owned());
    }
    session.close().await;
    Ok(commands)
}

impl Agents {
    /// An entry's own commands, as kept, asked for behind this where they
    /// are old: never of an Account kept for another Person.
    pub(crate) async fn commands(
        &self,
        call: Call,
        OneHarness { harness }: OneHarness,
    ) -> Result<OwnCommands, Refusal> {
        let entry = self.harness(&harness)?;
        // Before what it says is read: news of it is told after this.
        let at = call.project().at().await?;
        let mut said = Commands::default();
        if entry.person.is_none() || entry.person == call.person() {
            // First, so one that says them meanwhile tells this Project.
            self.look_at_own(call.project(), entry.clone());
            said = self.offers.own.of(&entry).unwrap_or_default();
        }
        Ok(OwnCommands {
            at,
            slash_commands: clearing::offered(&said.slash_commands),
            skills: said.skills,
        })
    }

    fn look_at_own(&self, project: &ModuleProject, entry: Harness) {
        let (offers, harnesses) = (self.offers.clone(), self.harnesses.clone());
        let environment = project.environment();
        let asked = entry.clone();
        self.offers.own.asks(&entry, project, |changed| {
            let asking = async move {
                // One that fails is asked once more by itself, for who waits.
                for more in [true, false] {
                    let said = ask(&offers, environment.clone(), &harnesses, &asked).await;
                    if let Err(why) = &said {
                        tracing::info!(why, harness = asked.id, "was not asked its own commands");
                    }
                    let failed = said.is_err();
                    tell(offers.own.keep(&asked, changed, said), &asked.id).await;
                    if !(failed && more) {
                        return;
                    }
                    tokio::time::sleep(SOON).await;
                }
            };
            tokio::spawn(asking).abort_handle()
        });
    }
}

/// Forgets what entry `harness` said, as its account changed at `seq` of
/// the machine's log.
pub(crate) async fn account_changed(offers: &Offers, harness: &str, seq: i64) {
    tell(offers.own.changed(harness, seq), harness).await;
}

/// Has the windows on `projects` read what `harness` offers again.
async fn tell(projects: Vec<WeakModuleProject>, harness: &str) {
    for project in projects.iter().filter_map(WeakModuleProject::upgrade) {
        let banda = Participant::Person(effects::banda(&project));
        let fact = Fact::HarnessOffered {
            harness: harness.to_owned(),
        };
        let written: Result<(), Error> = project
            .write(move |tx| emit_in_project(tx, banda, &fact))
            .await;
        if let Err(error) = written {
            tracing::warn!(%error, "what a Harness offers in No Project was not told");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_entry_is_asked_in_an_empty_folder_of_its_own() {
        let state = tempfile::tempdir().unwrap();
        let file = state.path().join(super::super::FILE);
        std::fs::write(&file, "{}").unwrap();
        let folder = empty_folder(&file, "claude").unwrap();
        std::fs::create_dir_all(folder.join(".claude/commands")).unwrap();
        std::fs::write(folder.join("left"), "").unwrap();
        let other = empty_folder(&file, "../work").unwrap();
        assert_eq!(other.parent(), folder.parent(), "beside it");
        assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 2, "not its");
        assert_eq!(empty_folder(&file, "claude").unwrap(), folder);
        assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 0);
        assert!(file.is_file());
    }

    #[tokio::test]
    async fn only_what_the_entry_and_the_account_of_now_said_is_kept() {
        let entry = Harnesses::known().get("claude").unwrap();
        let other = Harness {
            name: "Home".to_owned(),
            ..entry.clone()
        };
        let own = Own::default();
        let said = Commands {
            slashed: vec!["mine".to_owned()],
            ..Commands::default()
        };
        let asks = |entry: &Harness| {
            let asking = tokio::spawn(std::future::pending::<()>()).abort_handle();
            let mut kept = own.0.lock().unwrap();
            let kept = kept.entry(entry.id.clone()).or_default();
            kept.asking = Some((entry.clone(), asking.clone()));
            asking
        };
        asks(&entry);
        own.keep(&entry, 0, Ok(Some(said.clone())));
        own.keep(&entry, 0, Err("stopped".to_owned()));
        assert_eq!(own.of(&entry), Some(said.clone()), "one that failed later");
        let until = own.0.lock().unwrap()[&entry.id].last.as_ref().unwrap().2;
        assert!(until < Instant::now() + AGAIN / 2, "asked again soon");

        asks(&other);
        own.keep(&entry, 0, Ok(Some(Commands::default())));
        assert_eq!(own.of(&entry), Some(said.clone()), "of the entry before");

        let asking = asks(&entry);
        own.changed(&entry.id, 7);
        tokio::task::yield_now().await;
        assert!(asking.is_finished(), "its process goes with the account");
        assert_eq!(own.of(&entry), None);
        asks(&entry);
        own.keep(&entry, 0, Ok(Some(said)));
        assert_eq!(own.of(&entry), None, "of the account before");
    }
}
