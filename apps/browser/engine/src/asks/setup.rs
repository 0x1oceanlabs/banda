//! The setup's Question (`setup.rs`): asked once in a Task, until the
//! engine restarts, and what its Agent is told of it.

use super::{Asks, Open, choice};
use crate::fact::{AskedSetup, Asking, Choice, Fact};
use crate::setup::Setups;
use banda_kernel::{Call, Refusal, WeakModuleProject};
use std::sync::Arc;
use uuid::Uuid;

/// The answers to the setup's Question.
const SETUP_CHOICES: [Choice; 2] = [
    choice("set_up", "Set up", true),
    choice("not_now", "Not now", false),
];

/// Where a Thread's Question on the setup is.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum SetupAsk {
    /// It waits for the Person.
    Waits,
    /// They said "Set up", and the setup runs.
    SetsUp,
    /// The Agent heard how it ended, or "Not now".
    Told,
}

impl Asks {
    /// Asks the Person, in the Thread `thread` of `call`'s pass, to set
    /// the browser up on this machine, which `setups` does: once, until
    /// the engine restarts. It answers the refusal of the call that came
    /// to it.
    pub(crate) async fn ask_setup(
        &self,
        call: &Call,
        thread: Uuid,
        setups: &Setups,
    ) -> Result<Refusal, Refusal> {
        let project = self
            .state()
            .projects
            .get(&call.project().id())
            .and_then(WeakModuleProject::upgrade)
            .ok_or_else(|| Refusal::app_unavailable("The browser is not open in this Project."))?;
        let ask = Uuid::now_v7().to_string();
        let before = {
            let mut state = self.state();
            let before = state.setups.get(&thread).copied();
            if before.is_none() {
                state.setups.insert(thread, SetupAsk::Waits);
                state.open.insert(ask.clone(), Open::Setup { thread });
            }
            before
        };
        let refusal = |asked| {
            Refusal::app_unavailable(match asked {
                SetupAsk::Waits => {
                    "Banda's browser for Agents is not set up on this machine yet: Banda asked \
                     your Person in your Task. End your turn, and their message says when it is \
                     ready."
                }
                SetupAsk::SetsUp => {
                    "Banda is setting up its browser for Agents, as your Person said. End your \
                     turn: their message says when it is ready."
                }
                SetupAsk::Told => {
                    "Banda's browser for Agents is not set up on this machine. Carry on without \
                     it: your Person sets it up in Settings → Browser."
                }
            })
        };
        if let Some(asked) = before {
            return Ok(refusal(asked));
        }
        let on = setups.on();
        let fetches = match setups.to_fetch() {
            Some(size) => format!("Banda downloads a Chromium for Agents ({size} MB). "),
            None => String::new(),
        };
        let asked = AskedSetup {
            thread: thread.to_string(),
            ask: ask.clone(),
            setup: true,
            title: format!("Set up the browser for this Task's Agent {on}?"),
            note: format!("{fetches}Ubuntu asks for your password once, to let it run safely."),
            choices: SETUP_CHOICES,
        };
        let by = call.participant();
        let emitted = project.write(move |tx| {
            let thread = asked.thread.clone();
            tx.say(&Fact::Asked(Asking::Setup(asked)), Some(&thread), by)?;
            Ok(())
        });
        match emitted.await {
            Ok(()) => Ok(refusal(SetupAsk::Waits)),
            Err(error) => {
                let mut state = self.state();
                state.open.remove(&ask);
                state.setups.remove(&thread);
                Err(Refusal::from(error))
            }
        }
    }
}

/// What the Agent is told of a setup that ended ready.
pub(super) const READY: &str = "Banda's browser is ready. Carry on.";

/// What the Agent is told of a setup that did not end ready, and `why`.
pub(super) fn not_set_up(why: &str) -> String {
    let why = why.trim_end_matches('.');
    format!("Banda's browser was not set up: {why}. Carry on without it, or ask your Person.")
}

/// Runs the setup with `setups`, or waits for the one that runs, and says
/// what the Agent is told once it ended.
pub(super) async fn set_up(setups: Option<&Arc<Setups>>) -> String {
    let Some(setups) = setups else {
        return not_set_up("this Banda does not carry it yet");
    };
    match setups.start() {
        Ok(_) => {}
        // One that runs already, as from Settings, is the one waited for.
        Err(refused) if refused.code == banda_kernel::Code::Conflict => {}
        Err(refused) => return not_set_up(&refused.message),
    }
    let ended = setups.ended().await;
    if ended.ready {
        return READY.to_owned();
    }
    let stopped = ended.steps.iter().find_map(|step| step.note.as_deref());
    match (stopped, ended.output.lines().last()) {
        // The command that does it in a terminal, for the Agent to pass on.
        (Some(why), Some(command)) => not_set_up(&format!(
            "{} (in a terminal {}, `{command}` does it)",
            why.trim_end_matches('.'),
            setups.on()
        )),
        (Some(why), None) => not_set_up(why),
        (None, _) => not_set_up("it was stopped"),
    }
}
