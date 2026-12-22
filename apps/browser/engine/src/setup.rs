//! The setup of this machine's browser for Agents (ADR 0132, decision 2),
//! in the shape of a Harness's (ADR 0140): the steps that take it from
//! not set up to ready, and the engine running them to their end, with
//! no window watching. A step is done when the engine finds it so, never
//! because its program ended well.
//!
//! - **Allow**, only where the system keeps Chromium's sandbox from the
//!   program (Ubuntu): the system asks the Person for their password in a
//!   dialog of its own, and Banda never sees it. On a machine with no
//!   screen session none can show: the step stops, and says the command
//!   that does it in a terminal, `banda browser setup`.
//! - **Download**: the fetch of `chromium.rs`, which an Agent's call
//!   starts by itself where nothing needs allowing.
//!
//! Its types say what a Harness's do, in the same JSON, so the window
//! draws both with one sheet. They are the browser's own: no crate both
//! Apps take has a place for them.

use crate::chromium::{Chromium, Fetch, NotAllowed, came_of, megabytes};
use banda_kernel::{Named, Refusal, Stream};
use serde::Serialize;
use std::sync::{Arc, Mutex, PoisonError};
use tokio::sync::{Notify, watch};
use ts_rs::TS;

/// The setup now: its steps in order, and what the one that stopped
/// leaves the Person to do.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "browser/")]
pub struct Setup {
    /// What it sets up, with its version: "Chromium 156".
    pub name: String,
    /// None on a system Banda has no Chromium for.
    pub steps: Vec<SetupStep>,
    /// Whether the engine runs it now.
    pub running: bool,
    /// Whether an Agent's page can open in it.
    pub ready: bool,
    /// What the step that stopped leaves the Person to do: the command to
    /// run in a terminal.
    pub output: String,
}

/// One step of the setup, in words for a Person.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "browser/")]
pub struct SetupStep {
    /// `allow` or `download`.
    pub id: String,
    pub name: String,
    /// What it is for, in one line.
    pub says: String,
    pub state: StepState,
    /// Why it stopped.
    #[ts(optional)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    /// What it says of itself in place of its state's word: "Allowed",
    /// "62 of 126 MB".
    #[ts(optional)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub word: Option<String>,
    /// How far it is while it runs, out of 100.
    #[ts(optional)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub share: Option<u8>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "browser/")]
pub enum StepState {
    /// Not done, and not its turn.
    Waiting,
    /// The engine does it now.
    Running,
    /// It waits for the Person: their password, in the system's dialog.
    Asks,
    Done,
    Failed,
}

const ALLOW: &str = "allow";
const DOWNLOAD: &str = "download";

/// Why a setup ended early: what its step says, and what is left for the
/// Person to do; or none when the Person stopped it.
type Ended = Result<(), Option<(String, String)>>;

/// What a step that was stopped says, as the harnesses' setup does.
const STOPPED: &str = "It was stopped.";

/// What Allow says where no password window could show. polkit says the
/// same of a machine with no screen session and of a desktop that runs no
/// program to show its window, and so does a machine with no `pkexec`.
const NO_DIALOG: &str = "Ubuntu showed no password window: this computer has no screen \
                         session, or nothing on its screen can show that window.";

/// This machine's one setup of its browser for Agents.
pub(crate) struct Setups {
    chromium: Arc<Chromium>,
    /// What this machine is called, for the words that send the Person to
    /// its terminal.
    named: Option<watch::Receiver<Named>>,
    state: watch::Sender<Setup>,
    /// What stops the run there is: each run has its own, so a stop asked
    /// of one stops none after it.
    stop: Mutex<Arc<Notify>>,
}

impl Setups {
    pub(crate) fn of(chromium: Arc<Chromium>, named: Option<watch::Receiver<Named>>) -> Self {
        Setups {
            chromium,
            named,
            state: watch::Sender::default(),
            stop: Mutex::default(),
        }
    }

    /// "on devbox", as a Question and a step's words say where.
    pub(crate) fn on(&self) -> String {
        match &self.named {
            Some(named) => format!("on {}", named.borrow().name),
            None => "on this machine".to_owned(),
        }
    }

    /// The megabytes its download has to fetch; none once the program
    /// is here.
    pub(crate) fn to_fetch(&self) -> Option<u64> {
        let stands = self.chromium.stands().ok()?;
        (!stands.fetched).then(|| megabytes(stands.size))
    }

    /// The setup now: the one that runs, else as the engine finds each
    /// step this moment.
    pub(crate) fn now(&self) -> Setup {
        let mut found = look(&self.chromium);
        self.state.send_if_modified(|now| {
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
        self.state.borrow().clone()
    }

    /// Runs what is not done of the setup, in order, and answers at once:
    /// [`Setups::watch`] says how it goes.
    pub(crate) fn start(self: &Arc<Self>) -> Result<Setup, Refusal> {
        let mut setup = look(&self.chromium);
        if setup.steps.is_empty() {
            return Err(Refusal::app_unavailable(none_here()));
        }
        setup.running = !setup.ready;
        let stop = Arc::new(Notify::new());
        {
            let mut held = self.stop.lock().unwrap_or_else(PoisonError::into_inner);
            let taken = self.state.send_if_modified(|now| {
                let free = !now.running;
                if free {
                    *now = setup;
                }
                free
            });
            if !taken {
                return Err(Refusal::conflict(
                    "The browser for Agents is being set up already.",
                ));
            }
            *held = stop.clone();
        }
        if !self.state.borrow().running {
            return Ok(self.state.borrow().clone());
        }
        let this = self.clone();
        tokio::spawn(async move {
            let ended = tokio::select! {
                ended = this.run() => ended,
                () = stop.notified() => {
                    this.chromium.stop_fetch();
                    Err(None)
                }
            };
            this.state.send_modify(|now| {
                now.running = false;
                let at = now
                    .steps
                    .iter_mut()
                    .find(|step| matches!(step.state, StepState::Running | StepState::Asks));
                match (at, ended) {
                    (Some(step), Err(Some((why, left)))) => {
                        (step.state, step.note) = (StepState::Failed, Some(why));
                        (step.word, step.share) = (None, None);
                        now.output = left;
                    }
                    // Stopped, the step did not finish, and says so (#3378).
                    (Some(step), Err(None)) => {
                        (step.state, step.note) = (StepState::Failed, Some(STOPPED.to_owned()));
                        (step.word, step.share) = (None, None);
                    }
                    (Some(step), Ok(())) => {
                        (step.state, step.word, step.share) = (StepState::Waiting, None, None);
                    }
                    (None, _) => {}
                }
            });
        });
        Ok(self.state.borrow().clone())
    }

    /// The setup as it changes, until its watcher goes: as the engine
    /// finds it now first.
    pub(crate) fn watch(&self) -> Stream {
        self.now();
        banda_kernel::watching(self.state.subscribe())
    }

    /// Stops the setup, if it runs.
    pub(crate) fn cancel(&self) {
        let stop = self.stop.lock().unwrap_or_else(PoisonError::into_inner);
        if self.state.borrow().running {
            stop.notify_one();
        }
    }

    /// The setup once it runs no more.
    pub(crate) async fn ended(&self) -> Setup {
        let mut state = self.state.subscribe();
        match state.wait_for(|now| !now.running).await {
            Ok(now) => now.clone(),
            Err(_) => self.state.borrow().clone(),
        }
    }

    /// Sets the step `id`, with what it says of itself.
    fn set(&self, id: &str, to: StepState, word: Option<String>, share: Option<u8>) {
        self.state.send_if_modified(|now| {
            let Some(step) = now.steps.iter_mut().find(|step| step.id == id) else {
                return false;
            };
            let next = (to, None, word, share);
            let changed = (step.state, step.note.clone(), step.word.clone(), step.share) != next;
            if changed {
                (step.state, step.note, step.word, step.share) = next;
                now.output.clear();
                now.ready = now.steps.iter().all(|step| step.state == StepState::Done);
            }
            changed
        });
    }

    async fn run(&self) -> Ended {
        let left = |id: &str| {
            let now = self.state.borrow();
            (now.steps.iter()).any(|step| step.id == id && step.state != StepState::Done)
        };
        if left(ALLOW) {
            self.set(ALLOW, StepState::Asks, None, None);
            let in_a_terminal = || {
                format!(
                    "Run this in a terminal {}, then try again:\nbanda browser setup",
                    self.on()
                )
            };
            (self.chromium.allow_asked().await).map_err(|why| {
                Some(match why {
                    NotAllowed::NoDialog => (NO_DIALOG.to_owned(), in_a_terminal()),
                    NotAllowed::Closed => {
                        ("You closed the password window.".to_owned(), String::new())
                    }
                    NotAllowed::Other(why) => (why, in_a_terminal()),
                })
            })?;
            self.set(ALLOW, StepState::Done, Some(ALLOWED.to_owned()), None);
        }
        if left(DOWNLOAD) {
            let size = (self.chromium.stands()).map_or(0, |stands| stands.size);
            let mut fetch = self.chromium.fetches();
            self.chromium.begin();
            loop {
                let now = fetch.borrow_and_update().clone();
                match now {
                    Fetch::Running(came) => {
                        let share = (came * 100).checked_div(size).unwrap_or(0).min(100) as u8;
                        let word = came_of(came, size);
                        self.set(DOWNLOAD, StepState::Running, Some(word), Some(share));
                    }
                    Fetch::Failed(why) => return Err(Some((format!("{why}."), String::new()))),
                    Fetch::Idle => break,
                }
                if fetch.changed().await.is_err() {
                    break;
                }
            }
            if !(self.chromium.stands()).is_ok_and(|stands| stands.fetched) {
                let why = "The download ended, and the Chromium is still not on this computer.";
                return Err(Some((why.to_owned(), String::new())));
            }
            self.set(DOWNLOAD, StepState::Done, None, None);
        }
        Ok(())
    }
}

const ALLOWED: &str = "Allowed";

fn none_here() -> &'static str {
    "Banda has no browser for Agents on this system yet."
}

/// The steps as the engine finds them now, none running.
fn look(chromium: &Chromium) -> Setup {
    let Ok(stands) = chromium.stands() else {
        return Setup::default();
    };
    let step = |id: &str, name: &str, says: String, done: bool, word: Option<&str>| SetupStep {
        id: id.to_owned(),
        name: name.to_owned(),
        says,
        state: if done {
            StepState::Done
        } else {
            StepState::Waiting
        },
        note: None,
        word: word.filter(|_| done).map(str::to_owned),
        share: None,
    };
    let mut steps = Vec::new();
    if let Some(allowed) = stands.allowed {
        let says = "Lets it run in Chromium's sandbox on Ubuntu".to_owned();
        steps.push(step(ALLOW, "Allow", says, allowed, Some(ALLOWED)));
    }
    let says = format!("A Chromium with no window, {} MB", megabytes(stands.size));
    steps.push(step(DOWNLOAD, "Download", says, stands.fetched, None));
    let major = stands.version.split('.').next().unwrap_or_default();
    Setup {
        name: format!("Chromium {major}"),
        ready: steps.iter().all(|step| step.state == StepState::Done),
        steps,
        ..Setup::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chromium::tests::{pin, storage, zipped};
    use crate::chromium::{AppArmor, Pin};
    use std::path::Path;

    /// A program of a test's own at `at`, which runs `body` in a shell.
    /// Another process writes it, so no test's process holds it open as
    /// another starts one. Only a Linux has the step that runs it.
    fn program(at: &Path, body: &str) {
        if !cfg!(target_os = "linux") {
            return;
        }
        let written = std::process::Command::new("sh")
            .args([
                "-c",
                r#"printf '%s\n' '#!/bin/sh' "$2" > "$1" && chmod +x "$1""#,
            ])
            .arg("sh")
            .arg(at)
            .arg(body)
            .status()
            .unwrap();
        assert!(written.success());
    }

    /// A machine of a test's own: its data, and a system that keeps user
    /// namespaces from programs with no profile unless it is `free`, whose
    /// password dialog is `pkexec`, a shell's lines.
    struct Machine {
        root: tempfile::TempDir,
        setups: Arc<Setups>,
    }

    impl Machine {
        async fn new(pkexec: &str, free: bool) -> Machine {
            let root = tempfile::tempdir().unwrap();
            let at = |name: &str| root.path().join(name);
            std::fs::create_dir_all(at("profiles")).unwrap();
            std::fs::write(at("restricts"), if free { "0\n" } else { "1\n" }).unwrap();
            program(&at("pkexec"), pkexec);
            let body = zipped("linux64");
            let pin = pin(storage(body.clone()).await, &body);
            let chromium =
                Chromium::pinned(&at("banda-dev"), pin, Some("linux64")).guarded_by(AppArmor {
                    restricts: at("restricts"),
                    profiles: at("profiles"),
                    pkexec: at("pkexec"),
                    parser: "/bin/true".into(),
                });
            let setups = Arc::new(Setups::of(Arc::new(chromium), None));
            Machine { root, setups }
        }

        #[cfg(target_os = "linux")]
        fn profile(&self) -> std::path::PathBuf {
            self.root.path().join("profiles/banda-dev-browser")
        }
    }

    /// Each step's id, state and what it says of itself.
    fn steps(setup: &Setup) -> Vec<(&str, StepState, Option<&str>)> {
        (setup.steps.iter())
            .map(|step| (step.id.as_str(), step.state, step.word.as_deref()))
            .collect()
    }

    /// As the system's dialog once the Person gave their password: it
    /// runs what it was given.
    #[cfg(target_os = "linux")]
    const ALLOWS: &str = r#"[ "$1" = --disable-internal-agent ] && shift && exec "$@""#;

    #[cfg(target_os = "linux")]
    #[tokio::test]
    async fn allowed_in_the_system_s_dialog_it_downloads_and_is_ready() {
        let machine = Machine::new(ALLOWS, false).await;
        let before = machine.setups.now();
        assert_eq!(before.name, "Chromium 1");
        assert!(!before.ready && !before.running);
        assert_eq!(
            steps(&before),
            [
                ("allow", StepState::Waiting, None),
                ("download", StepState::Waiting, None)
            ]
        );
        assert_eq!(
            before.steps[0].says,
            "Lets it run in Chromium's sandbox on Ubuntu"
        );
        assert_eq!(before.steps[1].says, "A Chromium with no window, 1 MB");

        assert!(machine.setups.start().unwrap().running);
        let again = machine.setups.start().unwrap_err();
        assert_eq!(again.code, banda_kernel::Code::Conflict);
        let ended = machine.setups.ended().await;
        assert!(ended.ready, "{ended:?}");
        assert_eq!(
            steps(&ended),
            [
                ("allow", StepState::Done, Some("Allowed")),
                ("download", StepState::Done, None)
            ]
        );
        // What ran as root wrote the profile as it is, and nothing else.
        let profile = std::fs::read_to_string(machine.profile()).unwrap();
        assert!(
            profile.contains("profile banda-dev-browser \""),
            "{profile}"
        );
        assert!(profile.ends_with("include if exists <local/banda-dev-browser>\n}\n"));
        assert!(
            (machine.root.path())
                .join("banda-dev/browser/1.2.3/chrome-headless-shell-linux64/chrome-headless-shell")
                .is_file()
        );
        // Found so again, by one that asks later.
        assert_eq!(machine.setups.now(), ended);
        assert!(!machine.setups.start().unwrap().running);
    }

    #[cfg(target_os = "linux")]
    #[tokio::test]
    async fn with_no_dialog_to_show_it_stops_with_the_command_for_a_terminal() {
        let no_agent = "echo 'Error executing command as another user: No authentication agent \
                        found.' >&2; exit 127";
        for pkexec in [no_agent, ""] {
            let machine = Machine::new(pkexec, false).await;
            if pkexec.is_empty() {
                // A machine with no pkexec at all.
                std::fs::remove_file(machine.root.path().join("pkexec")).unwrap();
            }
            machine.setups.start().unwrap();
            let ended = machine.setups.ended().await;
            assert!(!ended.ready && !ended.running);
            assert_eq!(
                steps(&ended),
                [
                    ("allow", StepState::Failed, None),
                    ("download", StepState::Waiting, None)
                ]
            );
            assert_eq!(ended.steps[0].note.as_deref(), Some(NO_DIALOG));
            assert_eq!(
                ended.output,
                "Run this in a terminal on this machine, then try again:\nbanda browser setup"
            );
            assert!(!machine.profile().exists());
            // It stays said until it is run again.
            assert_eq!(machine.setups.now(), ended);
        }
    }

    #[cfg(target_os = "linux")]
    #[tokio::test]
    async fn a_dialog_the_person_closed_or_that_gave_no_leave_says_so() {
        let closed = Machine::new("exit 126", false).await;
        closed.setups.start().unwrap();
        let ended = closed.setups.ended().await;
        assert_eq!(
            ended.steps[0].note.as_deref(),
            Some("You closed the password window.")
        );
        assert_eq!(ended.output, "");

        let refused = Machine::new("echo 'Not authorized' >&2; exit 127", false).await;
        refused.setups.start().unwrap();
        let ended = refused.setups.ended().await;
        assert_eq!(
            ended.steps[0].note.as_deref(),
            Some("Ubuntu did not take the password, or this account may not allow it.")
        );
        assert!(ended.output.ends_with("\nbanda browser setup"));
    }

    /// The step is done when the profile is there, whatever its program's
    /// end (ADR 0140, decision 3).
    #[cfg(target_os = "linux")]
    #[tokio::test]
    async fn a_dialog_that_ends_badly_once_the_profile_is_there_is_done() {
        let pkexec = r#"shift; "$@"; exit 1"#;
        let machine = Machine::new(pkexec, false).await;
        machine.setups.start().unwrap();
        assert!(machine.setups.ended().await.ready);
    }

    #[cfg(target_os = "linux")]
    #[tokio::test]
    async fn stopped_it_closes_the_dialog_and_says_so_until_run_again() {
        let machine = Machine::new("sleep 30", false).await;
        machine.setups.start().unwrap();
        let mut watched = machine.setups.state.subscribe();
        let asks = |now: &Setup| now.steps[0].state == StepState::Asks;
        watched.wait_for(asks).await.unwrap();
        machine.setups.cancel();
        let ended = machine.setups.ended().await;
        assert_eq!(
            steps(&ended),
            [
                ("allow", StepState::Failed, None),
                ("download", StepState::Waiting, None)
            ]
        );
        assert_eq!(ended.steps[0].note.as_deref(), Some(STOPPED));
        // A stop asked of that run stops none after it.
        machine.setups.cancel();
        machine.setups.start().unwrap();
        watched.wait_for(asks).await.unwrap();
        machine.setups.cancel();
        machine.setups.ended().await;
    }

    #[tokio::test]
    async fn a_system_that_keeps_nothing_from_it_has_the_one_step() {
        let machine = Machine::new("exit 1", true).await;
        let before = machine.setups.now();
        assert_eq!(steps(&before), [("download", StepState::Waiting, None)]);
        machine.setups.start().unwrap();
        let ended = machine.setups.ended().await;
        assert!(ended.ready, "{ended:?}");
        assert_eq!(steps(&ended), [("download", StepState::Done, None)]);
    }

    #[tokio::test]
    async fn a_download_that_fails_stops_with_why_and_a_system_with_no_chromium_has_no_steps() {
        let machine = Machine::new("exit 1", true).await;
        // Nothing answers where its zip is.
        let pin = Pin {
            from: "http://127.0.0.1:1".to_owned(),
            ..pin(String::new(), &zipped("linux64"))
        };
        let chromium = Chromium::pinned(&machine.root.path().join("other"), pin, Some("linux64"))
            .guarded_by(AppArmor {
                restricts: "/nowhere".into(),
                ..AppArmor::default()
            });
        let setups = Arc::new(Setups::of(Arc::new(chromium), None));
        setups.start().unwrap();
        let ended = setups.ended().await;
        assert_eq!(steps(&ended), [("download", StepState::Failed, None)]);
        let why = ended.steps[0].note.as_deref().unwrap();
        assert!(
            why.starts_with("http://127.0.0.1:1/1.2.3/linux64/"),
            "{why}"
        );

        let none = Chromium::pinned(machine.root.path(), Pin::ours(), None);
        let setups = Arc::new(Setups::of(Arc::new(none), None));
        assert_eq!(setups.now(), Setup::default());
        assert_eq!(
            setups.start().unwrap_err().message,
            "Banda has no browser for Agents on this system yet."
        );
    }
}
