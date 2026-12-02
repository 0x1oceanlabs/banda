//! What the browser asks the Person in a Task. Two things, each with a
//! Question docked on the Task's composer, and the call that came to it
//! refused at once: nothing waits in a call, the Agent ends its turn, and
//! the Person's answer comes to it as their message.
//!
//! - **A site in a machine's tab** (ADR 0132, decision 5): an Agent's
//!   call on a site with no rule asks once, as the window refuses one on a
//!   tab of its own (`apps/browser/desktop/src/drive.ts`, `gated`).
//! - **The setup** (`setup.rs`): an Agent's call on a machine whose
//!   system keeps Chromium's sandbox from the browser asks once in its
//!   Task, until the engine restarts. "Set up" runs the setup there, and
//!   the Agent hears how it ended; after "Not now", and after a setup that
//!   stopped, that Task's calls are refused with no new Question.
//!
//! The road is facts, the one an App has to another (`[needs.listens]`):
//!
//! - `browser.asked`, about the Task: the Tasks' App shows the Question,
//!   whose item takes the ask's ID;
//! - its `question.answered`, which this hears: Once is kept here until
//!   the engine restarts, for that Agent; Always and Deny are written to
//!   the machine's `browser.toml`, for every Agent;
//! - `browser.heard`, once that is done, its author the Person who
//!   answered: what the Agent is told, in the window's words
//!   (`apps/browser/pane/src/threads.ts`, `SAID`). The rule is in place
//!   before the Agent tries again. Of a setup, it comes once that ended.

use crate::acting::Question;
use crate::settings::{SiteRule, site_key};
use crate::setup::Setups;
use banda_kernel::{AgentId, Call, EventFilter, Listener, ModuleProject, Named, Refusal};
use serde::Serialize;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use tokio::sync::watch;
use uuid::Uuid;

/// Its listener, of the answers to the Questions it asked.
pub(crate) const HEARD: &str = "site-answers";

/// Writes one key of this machine's `browser.toml`, as `banda settings
/// set` does: the engine hands it, with the one writer of the settings
/// files.
pub type Write = Arc<dyn Fn(&str, &str) -> Result<(), String> + Send + Sync>;

/// One answer `browser.asked` offers.
#[derive(Serialize)]
struct Choice {
    id: &'static str,
    name: &'static str,
    allows: bool,
    always: bool,
}

/// The answers, as the window's bar on a tab of its own offers them. None
/// is marked `always`, though two are kept: a Question's drawer puts
/// those under "More", and here each is a main answer, with its key.
const CHOICES: [Choice; 3] = [
    choice("once", "Once", true),
    choice("always", "Always", true),
    choice("deny", "Deny", false),
];

const fn choice(id: &'static str, name: &'static str, allows: bool) -> Choice {
    Choice {
        id,
        name,
        allows,
        always: false,
    }
}

/// The fact `browser.asked`, about a Thread: its Agent's call came to
/// `site`, which the Person has not said of, and the Thread asks them.
/// `ask` is the ID its Question's item takes.
#[derive(Serialize)]
struct Asked {
    thread: String,
    ask: String,
    site: String,
    title: String,
    note: String,
    choices: [Choice; 3],
}

/// The fact `browser.heard`, about a Thread: the Person's answer to
/// `ask` holds now, and `says` is what its Agent is told.
#[derive(Serialize)]
struct Heard {
    thread: String,
    ask: String,
    says: String,
}

/// The answers to the setup's Question.
const SETUP_CHOICES: [Choice; 2] = [
    choice("set_up", "Set up", true),
    choice("not_now", "Not now", false),
];

/// The fact `browser.asked`, about a Thread whose Agent's call found the
/// browser not set up: `setup` says it is that Question.
#[derive(Serialize)]
struct AskedSetup {
    thread: String,
    ask: String,
    setup: bool,
    title: String,
    note: String,
    choices: [Choice; 2],
}

/// A Question that waits: whose call asked it, in which Thread, and of
/// which site; or the setup's, of a Thread.
enum Open {
    Site {
        agent: AgentId,
        thread: String,
        site: String,
    },
    Setup {
        thread: Uuid,
    },
}

/// Where a Thread's Question on the setup is.
#[derive(Clone, Copy, PartialEq, Eq)]
enum SetupAsk {
    /// It waits for the Person.
    Waits,
    /// They said "Set up", and the setup runs.
    SetsUp,
    /// The Agent heard how it ended, or "Not now".
    Told,
}

#[derive(Default)]
struct State {
    /// What the Person answered each Agent of each site, until the engine
    /// restarts: under `browser.toml`, which their Always and Deny also
    /// go to, and which may have changed since.
    answers: HashMap<(AgentId, String), SiteRule>,
    /// The Questions that wait, each by its ask's ID, since the engine
    /// started: so each is asked once. One from before, its fact names.
    open: HashMap<String, Open>,
    /// The Threads asked to set the browser up since the engine started.
    setups: HashMap<Uuid, SetupAsk>,
}

/// What the Person said of the sites in the machine's tabs and of the
/// setup, and what they are still asked.
#[derive(Default)]
pub(crate) struct Asks {
    state: Mutex<State>,
    /// Counts each Question that began to wait or stopped, for those who
    /// watch a tab (`watching.rs`).
    changed: watch::Sender<u64>,
}

impl Asks {
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// What the Person answered `agent` of `site` since the engine
    /// started, if they did.
    pub(crate) fn answered(&self, agent: AgentId, site: &str) -> Option<SiteRule> {
        let state = self.state();
        state.answers.get(&(agent, site.to_owned())).copied()
    }

    /// The Question in which the Agent whose id is `agent` waits for the
    /// Person's say on `site`, if it does.
    pub(crate) fn asking(&self, agent: &str, site: &str) -> Option<Question> {
        let state = self.state();
        state.open.iter().find_map(|(ask, open)| match open {
            Open::Site {
                agent: by,
                thread,
                site: of,
            } if by.to_string() == agent && of == site => Some(Question {
                thread: thread.clone(),
                ask: ask.clone(),
            }),
            _ => None,
        })
    }

    /// Tells of each Question that begins to wait, or stops.
    pub(crate) fn changes(&self) -> watch::Receiver<u64> {
        self.changed.subscribe()
    }

    fn changed(&self) {
        self.changed.send_modify(|changes| *changes += 1);
    }

    /// Asks the Person, in the Thread `thread` of `call`'s pass, whether
    /// its Agent `agent` may use `site`, on the machine `named` names:
    /// once, while its Question waits.
    pub(crate) async fn ask(
        &self,
        call: &Call,
        agent: AgentId,
        thread: Uuid,
        site: &str,
        named: Option<&watch::Receiver<Named>>,
    ) -> Result<(), Refusal> {
        let ask = Uuid::now_v7().to_string();
        {
            let mut state = self.state();
            let asked = |open: &Open| matches!(open, Open::Site { agent: by, site: of, .. } if *by == agent && of == site);
            if state.open.values().any(asked) {
                return Ok(());
            }
            let (thread, site) = (thread.to_string(), site.to_owned());
            let open = Open::Site {
                agent,
                thread,
                site,
            };
            state.open.insert(ask.clone(), open);
        }
        self.changed();
        let on = match named {
            Some(named) => format!("on {}", named.borrow().name),
            None => "on this machine".to_owned(),
        };
        let asked = Asked {
            thread: thread.to_string(),
            ask: ask.clone(),
            site: site.to_owned(),
            title: format!("Let this Task use {site} in its browser {on}?"),
            note: format!(
                "Once is for this Task, until Banda restarts. Always and Deny are for every \
                 Agent {on}."
            ),
            choices: CHOICES,
        };
        let by = call.participant();
        let emitted = call.project().write(move |tx| {
            tx.emit("browser.asked", 1, Some(&asked.thread), by, &asked)?;
            Ok(())
        });
        emitted.await.map_err(|error| {
            self.state().open.remove(&ask);
            self.changed();
            Refusal::from(error)
        })
    }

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
        let emitted = call.project().write(move |tx| {
            tx.emit("browser.asked", 1, Some(&asked.thread), by, &asked)?;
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

    /// Takes each answer to a Question of its own, one at a time, until
    /// the Project is gone: keeps it, writes Always and Deny with `write`,
    /// and then says `browser.heard`; "Set up" runs the setup with
    /// `setups`, and says it once that ended. A Question that closed is
    /// let go of, and one that is not its own is no matter of its. One it
    /// asked before the engine last started, it knows by its fact.
    pub(crate) async fn follow(
        self: Arc<Self>,
        mut heard: Listener,
        write: Option<Write>,
        setups: Option<Arc<Setups>>,
    ) {
        loop {
            let event = match heard.next().await {
                Ok(Some(event)) => event,
                Ok(None) => return,
                Err(error) => {
                    tracing::warn!(%error, "the browser stopped hearing the answers on sites");
                    return;
                }
            };
            let item = event.payload["item"].as_str().unwrap_or_default();
            let waits = self.state().open.remove(item);
            if waits.is_some() {
                self.changed();
            }
            let Some(project) = heard.project() else {
                return;
            };
            let said = match (event.payload["choice"].as_str(), &event.subject) {
                (Some(choice), Some(thread)) => {
                    let asked = match waits {
                        Some(asked) => Some(asked),
                        None => asked_before(&project, thread, item, event.seq).await,
                    };
                    let heard = |says| Heard {
                        thread: thread.clone(),
                        ask: item.to_owned(),
                        says,
                    };
                    match asked {
                        Some(Open::Setup { thread: asked }) if choice == "set_up" => {
                            self.state().setups.insert(asked, SetupAsk::SetsUp);
                            let (this, setups) = (self.clone(), setups.clone());
                            let (project, by) = (project.downgrade(), event.author);
                            let told = heard(String::new());
                            // It is said once the setup ended, which no
                            // other answer waits for.
                            tokio::spawn(async move {
                                let says = set_up(setups.as_ref()).await;
                                this.state().setups.insert(asked, SetupAsk::Told);
                                let Some(project) = project.upgrade() else {
                                    return;
                                };
                                let told = Heard { says, ..told };
                                let said = project.write(move |tx| {
                                    tx.emit("browser.heard", 1, Some(&told.thread), by, &told)?;
                                    Ok(())
                                });
                                if let Err(error) = said.await {
                                    tracing::warn!(%error, "how the browser's setup ended was not said");
                                }
                            });
                            None
                        }
                        Some(Open::Setup { thread: asked }) => (choice == "not_now").then(|| {
                            self.state().setups.insert(asked, SetupAsk::Told);
                            heard("Not now: carry on without Banda's browser.".to_owned())
                        }),
                        Some(Open::Site { agent, site, .. }) => {
                            (self.take(agent, site, choice, write.as_ref())).map(heard)
                        }
                        None => None,
                    }
                }
                _ => {
                    // The setup's Question closed unanswered: its Thread
                    // may be asked again.
                    if let Some(Open::Setup { thread }) = waits {
                        self.state().setups.remove(&thread);
                    }
                    None
                }
            };
            let acked = match said {
                Some(told) => {
                    let (ack, by) = (heard.ack(&event), event.author);
                    let write = project.write(move |tx| {
                        tx.ack(&ack)?;
                        tx.emit("browser.heard", 1, Some(&told.thread), by, &told)?;
                        Ok(())
                    });
                    write.await
                }
                _ => heard.ack_through(event.seq).await,
            };
            if let Err(error) = acked {
                tracing::warn!(%error, "an answer on a site was not acked");
            }
        }
    }

    /// Keeps the Person's `choice` of `site`, which `agent`'s call asked
    /// of, and says what its Agent is told; nothing for a choice it did
    /// not offer.
    fn take(
        &self,
        agent: AgentId,
        site: String,
        choice: &str,
        write: Option<&Write>,
    ) -> Option<String> {
        let (rule, word, said) = match choice {
            "once" => (SiteRule::Allow, "allow", "allowed once. Carry on."),
            "always" => (SiteRule::Allow, "allow", "always allowed. Carry on."),
            "deny" => (SiteRule::Deny, "deny", "denied. Carry on without it."),
            _ => return None,
        };
        if choice != "once" {
            let key = site_key(&site);
            let written = match write {
                Some(write) => write(&key, word),
                None => Err("this Banda writes no settings".to_owned()),
            };
            // It holds here all the same, until the engine restarts.
            if let Err(error) = written {
                tracing::warn!(%site, %error, "the Person's answer on a site was not written to browser.toml");
            }
        }
        let says = format!("{site}: {said}");
        self.state().answers.insert((agent, site), rule);
        Some(says)
    }
}

/// Runs the setup with `setups`, or waits for the one that runs, and says
/// what the Agent is told once it ended.
async fn set_up(setups: Option<&Arc<Setups>>) -> String {
    let not = |why: &str| {
        let why = why.trim_end_matches('.');
        format!("Banda's browser was not set up: {why}. Carry on without it, or ask your Person.")
    };
    let Some(setups) = setups else {
        return not("this Banda does not carry it yet");
    };
    match setups.start() {
        Ok(_) => {}
        // One that runs already, as from Settings, is the one waited for.
        Err(refused) if refused.code == banda_kernel::Code::Conflict => {}
        Err(refused) => return not(&refused.message),
    }
    let ended = setups.ended().await;
    if ended.ready {
        return "Banda's browser is ready. Carry on.".to_owned();
    }
    let stopped = ended.steps.iter().find_map(|step| step.note.as_deref());
    match (stopped, ended.output.lines().last()) {
        // The command that does it in a terminal, for the Agent to pass on.
        (Some(why), Some(command)) => not(&format!(
            "{} (in a terminal {}, `{command}` does it)",
            why.trim_end_matches('.'),
            setups.on()
        )),
        (Some(why), None) => not(why),
        (None, _) => not("it was stopped"),
    }
}

/// The Question `item` of the Thread `thread`, as the browser's own fact
/// before `before` in the log says it asked it: none for a Question of
/// another's.
async fn asked_before(
    project: &ModuleProject,
    thread: &str,
    item: &str,
    mut before: i64,
) -> Option<Open> {
    let asked = EventFilter {
        module: Some("browser".to_owned()),
        subject: Some(thread.to_owned()),
        kinds: Some(vec!["browser.asked".to_owned()]),
    };
    while let Ok(Some(event)) = project.event_before(before, asked.clone()).await {
        if event.payload["ask"] == item {
            if event.payload["setup"] == true {
                let thread = thread.parse().ok()?;
                return Some(Open::Setup { thread });
            }
            return Some(Open::Site {
                agent: event.author.agent()?,
                thread: thread.to_owned(),
                site: event.payload["site"].as_str()?.to_owned(),
            });
        }
        before = event.seq;
    }
    None
}
