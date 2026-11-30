//! The Person's say on a site in a machine's tab, asked in the Task (ADR
//! 0132, decision 5): an Agent's call on a site with no rule asks its
//! Person once, with a Question docked on its Task's composer, and is
//! refused at once, as the window refuses one on a tab of its own
//! (`apps/browser/desktop/src/drive.ts`, `gated`). Nothing waits in a
//! call: the Agent ends its turn, and the Person's answer comes to it as
//! their message.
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
//!   before the Agent tries again.

use crate::settings::{SiteRule, site_key};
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

/// A Question that waits: whose call asked it, and of which site.
struct Open {
    agent: AgentId,
    site: String,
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
}

/// What the Person said of the sites in the machine's tabs, and what they
/// are still asked.
#[derive(Default)]
pub(crate) struct Sites {
    state: Mutex<State>,
}

impl Sites {
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// What the Person answered `agent` of `site` since the engine
    /// started, if they did.
    pub(crate) fn answered(&self, agent: AgentId, site: &str) -> Option<SiteRule> {
        let state = self.state();
        state.answers.get(&(agent, site.to_owned())).copied()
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
            let asked = |open: &Open| open.agent == agent && open.site == site;
            if state.open.values().any(asked) {
                return Ok(());
            }
            let site = site.to_owned();
            state.open.insert(ask.clone(), Open { agent, site });
        }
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
            Refusal::from(error)
        })
    }

    /// Takes each answer to a Question of its own, one at a time, until
    /// the Project is gone: keeps it, writes Always and Deny with `write`,
    /// and then says `browser.heard`. A Question that closed is let go
    /// of, and one that is not its own is no matter of its. One it asked
    /// before the engine last started, it knows by its fact.
    pub(crate) async fn follow(self: Arc<Self>, mut heard: Listener, write: Option<Write>) {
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
            let Some(project) = heard.project() else {
                return;
            };
            let said = match (event.payload["choice"].as_str(), &event.subject) {
                (Some(choice), Some(thread)) => {
                    let asked = match waits {
                        Some(asked) => Some(asked),
                        None => asked_before(&project, thread, item, event.seq).await,
                    };
                    let says = asked.and_then(|asked| self.take(asked, choice, write.as_ref()));
                    says.map(|says| Heard {
                        thread: thread.clone(),
                        ask: item.to_owned(),
                        says,
                    })
                }
                _ => None,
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

    /// Keeps the Person's `choice` of the site `asked` asked of, and says
    /// what its Agent is told; nothing for a choice it did not offer.
    fn take(&self, asked: Open, choice: &str, write: Option<&Write>) -> Option<String> {
        let Open { agent, site } = asked;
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
            return Some(Open {
                agent: event.author.agent()?,
                site: event.payload["site"].as_str()?.to_owned(),
            });
        }
        before = event.seq;
    }
    None
}
