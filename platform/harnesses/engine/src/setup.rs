//! A Harness's setup (ADR 0140): the steps that take it from not on this
//! computer to ready, install then sign in, and the engine running them to
//! their end. The steps of a Harness Banda knows come from its row of
//! [`crate::kinds`]; one it does not know has none. A step is done when
//! the engine finds it so, never because its program ended well.

use crate::accounts::{Accounts, LoginAccount, LoginStatus};
use crate::{Harness, Harnesses};
use banda_kernel::{Call, ModuleProject, Participant, Refusal, Stream, WeakModuleProject};
use serde::Serialize;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use tokio::sync::{Notify, watch};
use ts_rs::TS;

/// A Harness's setup now: its steps in order, and what the one that runs
/// printed.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "harnesses/")]
pub struct Setup {
    pub harness: String,
    /// The Harness's name, as a sheet's title says it.
    pub name: String,
    /// None for a Harness that says no steps: Banda cannot set it up.
    pub steps: Vec<SetupStep>,
    /// Whether the engine runs it now.
    pub running: bool,
    /// Installed and confirmed signed in, or the Person's own Harness
    /// with no setup steps. Git is no part of it.
    pub ready: bool,
    /// The CLI is installed but its sign-in could not be checked.
    #[ts(optional, as = "Option<bool>")]
    pub sign_in_unknown: bool,
    /// The last of what the step that runs, or the one that failed,
    /// printed: an installer's lines, a sign-in's link.
    pub output: String,
    /// The CLI displays a code to enter on the provider's page.
    /// No reply to the terminal is needed.
    #[ts(optional, as = "Option<bool>")]
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub device_login: bool,
    /// The running sign-in. Only an interactive prompt takes `login_input`.
    #[ts(optional)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub login: Option<String>,
}

/// One step of a setup, in words for a Person.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "harnesses/")]
pub struct SetupStep {
    /// `install` or `sign_in`.
    pub id: String,
    pub name: String,
    /// What it is for, in one line.
    pub says: String,
    pub state: StepState,
    /// What it says of where it is: why it failed, or what the Person
    /// does for it, as the history's step says before it runs and while
    /// it does.
    #[ts(optional)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "harnesses/")]
pub enum StepState {
    /// Not done, and not its turn.
    Waiting,
    /// The engine does it now.
    Running,
    /// It waits for the Person: a sign-in in their browser.
    Asks,
    Done,
    Failed,
}

const GIT: usize = 0;
const INSTALL: usize = 1;
const SIGN_IN: usize = 2;

/// The Git step, named by what the Person gets (#3359): its name and its
/// line on every system.
const HISTORY: &str = "A history of your files";
const HISTORY_SAYS: &str = "After each turn, Banda saves what the Agent changed in your files. \
                            You can see each change and undo it.";

/// What the history's step says of Git on one system, written once for
/// each: the step says [`History::HERE`]'s.
struct History {
    /// Before it runs: how Git comes, and what the system will ask.
    how: &'static str,
    /// While it runs or asks: what the Person does.
    doing: &'static str,
    /// Once it failed: why, and what it means. What runs it again says
    /// what it does as it runs.
    refused: &'static str,
}

impl History {
    const MACOS: History = History {
        how: "It keeps it with Git, which Apple gives free with its “command line developer \
              tools”. Apple will ask to install them: choose Install.",
        doing: "In Apple’s window, choose Install. It may take a while.",
        refused: "Apple’s window was closed. The Agent works without it; you cannot undo its \
                  changes yet.",
    };
    const WINDOWS: History = History {
        how: "It keeps it with Git, a free tool. Banda installs Git for Windows, and Windows \
              asks once to allow it.",
        doing: "Banda installs Git for Windows. If Windows asks, allow it. It may take a while.",
        refused: "Git for Windows was not installed. The Agent works without it; you cannot \
                  undo its changes yet.",
    };
    const LINUX: History = History {
        how: "It keeps it with Git, a free tool. Banda installs it from your system’s packages, \
              and your system asks for your password once.",
        doing: "Your system asks for your password to install Git. It may take a while.",
        refused: "Your system did not install Git. The Agent works without it; you cannot undo \
                  its changes yet.",
    };
    /// This system's.
    const HERE: History = if cfg!(windows) {
        History::WINDOWS
    } else if cfg!(target_os = "macos") {
        History::MACOS
    } else {
        History::LINUX
    };
}

/// What a test names in place of a Harness, for Git's installer and for
/// where Git is looked for.
const GIT_LINE: &str = banda_git_cli::NAME;
const GIT_AT: &str = "git-at";

/// The machine's setups: one per Harness at a time.
#[derive(Default)]
pub(crate) struct Setups {
    all: Mutex<HashMap<String, Run>>,
    /// The installer's line a test runs for a Harness, in place of its
    /// vendor's.
    stand_ins: Mutex<HashMap<String, String>>,
}

/// Git's installer, and where a test looks for Git in place of the host.
#[derive(Clone)]
struct Git {
    line: String,
    at: Option<std::path::PathBuf>,
}

impl Git {
    fn found(&self) -> bool {
        match &self.at {
            Some(at) => at.is_file(),
            None => banda_git_cli::found().is_some(),
        }
    }
}

struct Run {
    state: watch::Sender<Setup>,
    stop: Arc<Notify>,
}

impl Setup {
    /// Says [`Setup::ready`] once its steps make it so: a step is done
    /// only where this is called after, and none is undone in a run.
    fn tell(&mut self) {
        self.ready = self
            .steps
            .iter()
            .skip(INSTALL)
            .all(|step| step.state == StepState::Done);
    }

    /// Without a prompt to answer, a sign-in goes on by itself for
    /// this reader, including while its result is being checked.
    fn dismiss_login(&mut self) {
        self.login = None;
        if self.device_login {
            self.device_login = false;
            self.output.clear();
        }
        if let Some(step) = self.steps.get_mut(SIGN_IN)
            && step.state == StepState::Asks
        {
            step.state = StepState::Running;
        }
    }

    /// The setup as the caller of `call` reads it: what a step printed,
    /// as a sign-in's link, why one failed, which may quote it, and the
    /// sign-in itself are for the machine's admin, who alone runs one.
    pub(crate) fn told_to(mut self, call: &Call) -> Setup {
        if !call.reaches_whole() {
            self.dismiss_login();
            self.output.clear();
            let failed = |step: &&mut SetupStep| step.state == StepState::Failed;
            for step in self.steps.iter_mut().filter(failed) {
                step.note = None;
            }
        }
        self
    }
}

impl Setups {
    /// Installs `harness` with `line`: only a test does.
    pub(crate) fn installing_with(&self, harness: &str, line: &str) {
        let mut lines = self.stand_ins.lock().unwrap();
        lines.insert(harness.to_owned(), line.to_owned());
    }

    fn line(&self, harness: &Harness) -> Option<String> {
        let lines = self.stand_ins.lock().unwrap();
        (lines.get(&harness.id).cloned()).or_else(|| Some(harness.row()?.install.here().to_owned()))
    }

    /// How Git is installed and found here: a test's stand-ins, else the
    /// system's.
    fn git(&self) -> Git {
        let lines = self.stand_ins.lock().unwrap();
        Git {
            line: (lines.get(GIT_LINE).cloned())
                .unwrap_or_else(|| banda_git_cli::INSTALL.to_owned()),
            at: lines.get(GIT_AT).map(std::path::PathBuf::from),
        }
    }

    /// `harness`'s setup and what stops it; with `anew`, a stop of its
    /// own, so one asked of the run before stops none after it.
    fn run(&self, harness: &str, anew: bool) -> (watch::Sender<Setup>, Arc<Notify>) {
        let mut all = self.all.lock().unwrap();
        let run = all.entry(harness.to_owned()).or_insert_with(|| Run {
            state: watch::Sender::new(Setup::default()),
            stop: Arc::default(),
        });
        if anew {
            run.stop = Arc::default();
        }
        (run.state.clone(), run.stop.clone())
    }

    /// `harness`'s setup now: the one that runs, else as the engine finds
    /// each step this moment.
    pub(crate) async fn now(
        &self,
        accounts: &Accounts,
        harnesses: &Harnesses,
        project: &ModuleProject,
        harness: &str,
    ) -> Result<Setup, Refusal> {
        let entry = harnesses.get(harness).map_err(Refusal::invalid)?;
        let (state, _) = self.run(harness, false);
        Self::refresh(accounts, project, &entry, &self.git(), &state).await;
        Ok(state.borrow().clone())
    }

    async fn refresh(
        accounts: &Accounts,
        project: &ModuleProject,
        entry: &Harness,
        git: &Git,
        state: &watch::Sender<Setup>,
    ) {
        let recheck = {
            let previous = state.borrow();
            if previous.running {
                return;
            }
            !previous.ready
                && previous
                    .steps
                    .get(INSTALL)
                    .is_some_and(|s| s.state == StepState::Done)
        };
        if recheck {
            accounts.refresh_sign_in(project, &entry.id).await;
        }
        let mut found = look(accounts, project, entry, git).await;
        // One that started meanwhile is the newer.
        state.send_if_modified(|now| {
            if now.running {
                return false;
            }
            // What stopped it stays said until the step is done or run again.
            for (step, old) in found.steps.iter_mut().zip(&now.steps) {
                if old.state == StepState::Failed && step.state != StepState::Done {
                    (step.state, step.note) = (StepState::Failed, old.note.clone());
                    found.output.clone_from(&now.output);
                }
            }
            let changed = *now != found;
            if changed {
                *now = std::mem::take(&mut found);
            }
            changed
        });
    }

    /// Runs what is not done of `harness`'s setup, in order, and answers
    /// at once: [`Setups::watch`] says how it goes.
    pub(crate) async fn start(
        &self,
        accounts: Arc<Accounts>,
        harnesses: &Harnesses,
        call: &Call,
        harness: &str,
    ) -> Result<Setup, Refusal> {
        let entry = harnesses.get(harness).map_err(Refusal::invalid)?;
        let project = call.project();
        let Some(line) = self.line(&entry) else {
            return Err(Refusal::invalid(format!(
                "Banda does not know how {} is set up: install it and sign in to it yourself.",
                entry.name
            )));
        };
        let git = self.git();
        let mut setup = look(&accounts, project, &entry, &git).await;
        setup.running = true;
        let (state, _) = self.run(harness, false);
        let taken = state.send_if_modified(|now| {
            let free = !now.running;
            if free {
                *now = setup;
            }
            free
        });
        let (_, stop) = self.run(harness, taken);
        if !taken {
            return Err(Refusal::conflict(format!(
                "{} is being set up already.",
                entry.name
            )));
        }
        let going = Going {
            remote: accounts.remote(call),
            accounts,
            project: project.downgrade(),
            by: call.participant(),
            harness: entry,
            line,
            git,
            state: state.clone(),
            stop,
        };
        tokio::spawn(async move {
            let ended = going.run().await;
            going.state.send_modify(|now| {
                now.running = false;
                now.login = None;
                let at = now
                    .steps
                    .iter_mut()
                    .find(|step| matches!(step.state, StepState::Running | StepState::Asks));
                match (at, ended) {
                    // Stopped, it did not finish either, and says so.
                    (Some(step), Err(why)) => {
                        let why = why.unwrap_or_else(|| STOPPED.to_owned());
                        (step.state, step.note) = (StepState::Failed, Some(why));
                    }
                    (Some(step), Ok(())) => step.state = StepState::Waiting,
                    (None, Err(Some(why))) => {
                        let left = now.steps.iter_mut().find(|s| s.state != StepState::Done);
                        if let Some(step) = left {
                            (step.state, step.note) = (StepState::Failed, Some(why));
                        }
                    }
                    (None, _) => {}
                }
            });
        });
        Ok(state.borrow().clone())
    }

    /// `harness`'s setup as it changes, until its watcher goes: as the
    /// engine finds it now first.
    pub(crate) fn watch(
        &self,
        accounts: Arc<Accounts>,
        harnesses: &Harnesses,
        call: Call,
        harness: &str,
    ) -> Result<Stream, Refusal> {
        let entry = harnesses.get(harness).map_err(Refusal::invalid)?;
        let (state, _) = self.run(harness, false);
        let git = self.git();
        // Open the stream before probing. The connection must be free
        // to open the other Agents' streams while this CLI starts.
        let (send, stream) = tokio::sync::mpsc::channel(1);
        tokio::spawn(async move {
            if send.is_closed() || call.allowed(banda_kernel::Right::Write).await.is_err() {
                return;
            }
            Self::refresh(&accounts, call.project(), &entry, &git, &state).await;
            let mut watched = state.subscribe();
            drop(state);
            loop {
                // Check the current role on every update.
                if call.allowed(banda_kernel::Right::Write).await.is_err() {
                    return;
                }
                let setup = watched.borrow_and_update().clone().told_to(&call);
                let Ok(piece) = serde_json::to_value(setup) else {
                    return;
                };
                if send.send(piece).await.is_err() {
                    return;
                }
                tokio::select! {
                    changed = watched.changed() => if changed.is_err() { return; },
                    () = send.closed() => return,
                }
            }
        });
        Ok(stream)
    }

    /// Stops `harness`'s setup, if one runs.
    pub(crate) fn cancel(&self, harness: &str) {
        let (state, stop) = self.run(harness, false);
        if state.borrow().running {
            stop.notify_one();
        }
    }
}

/// `harness`'s steps as the engine finds them now, none running.
async fn look(accounts: &Accounts, project: &ModuleProject, harness: &Harness, git: &Git) -> Setup {
    let mut setup = Setup {
        harness: harness.id.clone(),
        name: harness.name.clone(),
        ..Setup::default()
    };
    let Some(row) = harness.row() else {
        setup.tell();
        return setup;
    };
    let step = |id: &str, name: &str, says: String, done: bool| SetupStep {
        id: id.to_owned(),
        name: name.to_owned(),
        says,
        state: if done {
            StepState::Done
        } else {
            StepState::Waiting
        },
        note: None,
    };
    let installed = installed(project, harness).await;
    // OpenCode can run local models. Provider credentials are optional,
    // and ACP has no single signed-in state for all its providers.
    let needs_login = row.id != crate::kinds::OPENCODE.id;
    let signed_in = if needs_login && installed {
        signed_in(accounts, project, harness).await
    } else {
        Some(false)
    };
    setup.sign_in_unknown = signed_in.is_none();
    setup.steps = vec![
        step(
            banda_git_cli::NAME,
            HISTORY,
            HISTORY_SAYS.to_owned(),
            git.found(),
        ),
        step(
            "install",
            &harness.name,
            format!("The Agent itself, from {}", row.vendor),
            installed,
        ),
    ];
    if needs_login {
        setup.steps.push(step(
            "sign_in",
            "Sign in",
            format!("With your {} account, in the browser", row.account),
            signed_in == Some(true),
        ));
    }
    if let Some(git) = setup.steps.get_mut(GIT)
        && git.state != StepState::Done
    {
        git.note = Some(History::HERE.how.to_owned());
    }
    setup.tell();
    setup
}

/// Whether `harness`'s CLI is on this computer.
async fn installed(project: &ModuleProject, harness: &Harness) -> bool {
    (crate::cli::find(&*project.environment(), harness).await).is_ok()
}

/// Whether `harness` says someone is signed in to it; none when it does
/// not say, or does not start.
async fn signed_in(
    accounts: &Accounts,
    project: &ModuleProject,
    harness: &Harness,
) -> Option<bool> {
    let account = accounts.account_in(project, harness.id.clone()).await;
    Some(account.ok()?.account.signed_in_as?.signed_in)
}

/// A setup the engine runs.
struct Going {
    accounts: Arc<Accounts>,
    /// Held weakly: a strong hold keeps the machine's Project open after
    /// the engine lets it go.
    project: WeakModuleProject,
    by: Participant,
    remote: bool,
    harness: Harness,
    line: String,
    git: Git,
    state: watch::Sender<Setup>,
    stop: Arc<Notify>,
}

/// Why a setup ended early: in words, or none when the Person stopped it.
type Ended = Result<(), Option<String>>;

/// What a step the Person stopped says: it did not finish, and the
/// sheet draws it so, calm (#3378), until it is run again.
const STOPPED: &str = "It was stopped.";

impl Going {
    fn project(&self) -> Result<ModuleProject, Option<String>> {
        (self.project.upgrade()).ok_or_else(|| Some("Banda's engine is stopping.".to_owned()))
    }

    fn set(&self, step: usize, to: StepState) {
        self.set_saying(step, to, None);
    }

    /// Sets `step` to `to`, saying `note` of it.
    fn set_saying(&self, step: usize, to: StepState, note: Option<&str>) {
        self.state.send_modify(|now| {
            if let Some(step) = now.steps.get_mut(step) {
                (step.state, step.note) = (to, note.map(str::to_owned));
            }
            now.tell();
        });
    }

    async fn run(&self) -> Ended {
        let name = &self.harness.name;
        let done = |step: usize| {
            let now = self.state.borrow();
            now.steps.get(step).map(|step| step.state) == Some(StepState::Done)
        };
        if !done(GIT) {
            // Git holds back no other step: a Harness runs without it.
            match self.git().await {
                Err(None) => return Err(None),
                Err(Some(why)) => self.set_saying(GIT, StepState::Failed, Some(&why)),
                Ok(()) => self.set(GIT, StepState::Done),
            }
        }
        if !done(INSTALL) {
            self.set(INSTALL, StepState::Running);
            let job = {
                let project = self.project()?;
                (self.accounts).install(&project, self.by, &self.harness.id, &self.line)
            };
            self.follow(job.map_err(|refused| Some(refused.message))?)
                .await?;
            if !installed(&self.project()?, &self.harness).await {
                return Err(Some(format!(
                    "Its installer ended, and {name} is still not on this computer."
                )));
            }
            self.set(INSTALL, StepState::Done);
        }
        if self.state.borrow().ready {
            return Ok(());
        }
        let project = self.project()?;
        self.set(SIGN_IN, StepState::Running);
        let asked = self
            .accounts
            .account_in(&project, self.harness.id.clone())
            .await
            .map_err(|refused| {
                self.state.send_modify(|now| now.sign_in_unknown = true);
                Some(refused.message)
            })?;
        if self.checked(asked.account.signed_in_as.as_ref().map(|s| s.signed_in))? {
            self.set(SIGN_IN, StepState::Done);
            return Ok(());
        }
        let way = asked.account.setup_way(&self.harness, self.remote);
        let way = way.ok_or_else(|| Some(format!("{name} offers no way to sign in.")))?;
        let login = LoginAccount {
            harness: self.harness.id.clone(),
            way: Some(way.id),
        };
        let job = self
            .accounts
            .login_in(&project, self.by, self.remote, login)
            .await;
        drop(project);
        let job = job.map_err(|refused| Some(refused.message))?;
        self.state.send_modify(|now| {
            now.output.clear();
            now.device_login = job.device_login;
            now.login = Some(job.login.clone());
            if let Some(step) = now.steps.get_mut(SIGN_IN) {
                step.state = StepState::Asks;
            }
        });
        let ended = self.follow(job).await;
        // A stopped or expired code must not survive in Details or a retry.
        self.state.send_modify(Setup::dismiss_login);
        ended?;
        let status = signed_in(&self.accounts, &self.project()?, &self.harness).await;
        if !self.checked(status)? {
            return Err(Some(format!("No one is signed in to {name} yet.")));
        }
        self.set(SIGN_IN, StepState::Done);
        Ok(())
    }

    /// An unanswered check must not start a sign-in or claim it failed.
    fn checked(&self, status: Option<bool>) -> Result<bool, Option<String>> {
        self.state
            .send_modify(|now| now.sign_in_unknown = status.is_none());
        status.ok_or_else(|| {
            Some(format!(
                "Could not check the sign-in to {}.",
                self.harness.name
            ))
        })
    }

    /// Installs Git. Off Windows the system asks the Person in a dialog of
    /// its own, so the step asks. Its words are [`History::HERE`]'s: what
    /// to do as it runs, and once its installer ended with no Git, as when
    /// the Person closed the system's window, why and what it means.
    async fn git(&self) -> Ended {
        let asks = if cfg!(windows) {
            StepState::Running
        } else {
            StepState::Asks
        };
        let here = History::HERE;
        self.set_saying(GIT, asks, Some(here.doing));
        let job = {
            let project = self.project()?;
            (self.accounts).install(&project, self.by, &self.harness.id, &self.git.line)
        };
        let job = job.map_err(|refused| Some(refused.message))?;
        let ended = self.follow(job).await;
        // Stopped, it waits as it did before it ran: nothing went on
        // without it, so it is not off.
        if ended == Err(None) {
            self.set_saying(GIT, StepState::Waiting, Some(here.how));
            return Err(None);
        }
        if ended.is_err() || !self.git.found() {
            return Err(Some(here.refused.to_owned()));
        }
        Ok(())
    }

    /// Waits for `job`, an install or a sign-in, to end, saying what it
    /// prints as it does; stopped, it stops the job.
    async fn follow(&self, job: LoginStatus) -> Ended {
        let words = |refused: Refusal| Some(refused.message);
        let mut status = self.accounts.job(&job.login).map_err(words)?;
        loop {
            let (output, done, succeeded) = {
                let now = status.borrow_and_update();
                (now.output.clone(), now.done, now.succeeded)
            };
            self.state.send_if_modified(|now| {
                let changed = now.output != output;
                if changed {
                    now.output = output;
                }
                changed
            });
            if done {
                self.accounts.forget_job(&job.login);
                return match succeeded {
                    Some(true) => Ok(()),
                    _ => Err(Some("It ended before it was done.".to_owned())),
                };
            }
            tokio::select! {
                changed = status.changed() => if changed.is_err() {
                    return Err(Some("It ended before it was done.".to_owned()));
                },
                () = self.stop.notified() => {
                    // Its slot is free once it ended: the next run takes it.
                    self.accounts.cancel_job(&job.login);
                    let _ = status.wait_for(|job| job.done).await;
                    self.accounts.forget_job(&job.login);
                    return Err(None);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The history's step speaks of Apple on macOS alone, where Apple's
    /// window comes (#3359).
    #[test]
    fn the_history_step_says_apple_on_macos_alone() {
        let systems = [
            (History::MACOS, true),
            (History::WINDOWS, false),
            (History::LINUX, false),
        ];
        for (history, apple) in systems {
            for said in [history.how, history.doing, history.refused] {
                assert_eq!(said.contains("Apple"), apple, "{said}");
            }
        }
        assert!(!format!("{HISTORY} {HISTORY_SAYS}").contains("Apple"));
    }
}
