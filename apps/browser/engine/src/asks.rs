//! What the browser asks the Person in a Task. Two things, each with a
//! Question docked on the Task's composer, and the call that came to it
//! refused at once: nothing waits in a call, the Agent ends its turn, and
//! the Person's answer comes to it as their message.
//!
//! - **A site in a machine's tab** (ADR 0132, decision 5), or in a tab
//!   the Person lent from their window (#2573, B2): an Agent's call on a
//!   site with no rule asks once.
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
//!   (`apps/browser/pane/src/page-threads.ts`, `SAID`). The rule is in place
//!   before the Agent tries again. Of a setup, it comes once that ended;
//!   of a site whose tabs wait to load an address the Agent named, once
//!   the engine took them there (ADR 0029, decision 7, B, as amended on
//!   2026-12-09), and it says where each is.
//! - `browser.unasked`, about the Task, its author the Agent that asked:
//!   every tab the Question was asked on closed, or the engine started
//!   again and what it was asked on ended with the run before
//!   (`take_back_before`), and the Tasks' App closes it unanswered
//!   (#1949).

use crate::acting::Question;
use crate::fact::{Asked, AskedSetup, Asking, Choice, Fact, Heard, Unasked};
use crate::settings::{SiteRule, site_key};
use crate::setup::Setups;
use banda_kernel::{
    AgentId, Call, Error, Event, EventFilter, Listener, ModuleProject, Named, Participant,
    ProjectId, Refusal, WeakModuleProject,
};
use std::borrow::Cow;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use tokio::sync::watch;
use uuid::Uuid;

/// Its listener, of the answers to the Questions it asked.
pub(crate) const HEARD: &str = "site-answers";

/// Writes one key of this machine's `browser.toml`, as `banda settings
/// set` does: the engine hands it, with the one writer of the settings
/// files.
pub type Write = Arc<dyn Fn(&str, &str) -> Result<(), String> + Send + Sync>;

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
        id: Cow::Borrowed(id),
        name: Cow::Borrowed(name),
        allows,
        always: false,
    }
}

/// Takes a machine's tab to an address once the Person allowed its site:
/// the tab, the address and the Agent whose call waits for it; it answers
/// the line that says where the tab is then.
pub(crate) type Go = Arc<
    dyn Fn(u32, String, AgentId) -> Pin<Box<dyn Future<Output = Result<String, Refusal>> + Send>>
        + Send
        + Sync,
>;

/// How long after the Person answered a Question its Project, opening
/// again, still tells its Agent the answer was not done. An answer older than
/// that is from a run long gone, whose Task went on without it: told now,
/// it would only wake an Agent with nothing to do.
const TOLD_WITHIN: i64 = 24 * 60 * 60 * 1000;

/// The answers to the setup's Question.
const SETUP_CHOICES: [Choice; 2] = [
    choice("set_up", "Set up", true),
    choice("not_now", "Not now", false),
];

/// A Question that waits: whose call asked it, in which Thread, and of
/// which site, with the tabs it was asked on and the address each waits
/// to load; or the setup's, of a Thread. One of the Person's own tabs,
/// `yours`, is apart from one of the machine's: its tabs are the
/// window's, and its answer holds for those alone.
enum Open {
    Site {
        /// The Project of the Agent that asked, whose tabs these are.
        project: ProjectId,
        agent: AgentId,
        thread: String,
        site: String,
        yours: bool,
        tabs: BTreeMap<u32, Option<String>>,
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
    /// A preview comes from the Tasks App. Only the browser's own
    /// Project can write the browser.asked fact the Task listens for.
    projects: HashMap<ProjectId, WeakModuleProject>,
    /// What the Person answered each Agent of each site, in the
    /// machine's tabs or in their own, until the engine restarts: under
    /// `browser.toml`, which their Always and Deny also go to, and which
    /// may have changed since.
    answers: HashMap<(AgentId, String, bool), SiteRule>,
    /// The Questions that wait, each by its ask's ID, since the engine
    /// started: so each is asked once. One from before, its fact names.
    open: HashMap<String, Open>,
    /// The Threads asked to set the browser up since the engine started.
    setups: HashMap<Uuid, SetupAsk>,
    /// The Questions whose answer this run took, to say once its setup
    /// ended or its tabs loaded, by their asks' IDs, until that is said.
    took: HashMap<String, Took>,
}

/// Where an answer this run took stands.
enum Took {
    /// Its setup runs, or its tabs load.
    Running,
    /// Its words were not written: its Project says them as it opens again.
    Unsaid(String),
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

    pub(crate) fn opened(&self, project: &ModuleProject) {
        let mut state = self.state();
        state.projects.retain(|_, weak| weak.upgrade().is_some());
        state.projects.insert(project.id(), project.downgrade());
    }

    /// What the Person answered `agent` of `site` since the engine
    /// started, in their own tabs where `yours`, if they did.
    pub(crate) fn answered(&self, agent: AgentId, site: &str, yours: bool) -> Option<SiteRule> {
        let state = self.state();
        state.answers.get(&(agent, site.to_owned(), yours)).copied()
    }

    /// The Question in which the Agent whose id is `agent` waits for the
    /// Person's say on `site` in the machine's tabs, if it does.
    pub(crate) fn asking(&self, agent: &str, site: &str) -> Option<Question> {
        let state = self.state();
        state.open.iter().find_map(|(ask, open)| match open {
            Open::Site {
                agent: by,
                thread,
                site: of,
                yours: false,
                ..
            } if by.to_string() == agent && of == site => Some(Question {
                thread: thread.clone(),
                ask: ask.clone(),
            }),
            _ => None,
        })
    }

    /// The site the machine's tab `tab` waits to load an address on, and
    /// the Question that asks for it, if it does.
    pub(crate) fn waiting_on(&self, tab: u32) -> Option<(String, Question)> {
        let state = self.state();
        state.open.iter().find_map(|(ask, open)| match open {
            Open::Site {
                thread, site, tabs, ..
            } if tabs.get(&tab).is_some_and(Option::is_some) => Some((
                site.clone(),
                Question {
                    thread: thread.clone(),
                    ask: ask.clone(),
                },
            )),
            _ => None,
        })
    }

    /// Every machine's tab of `project` a site's Question is open on.
    pub(crate) fn asked_tabs(&self, project: ProjectId) -> HashSet<u32> {
        let state = self.state();
        let sites = state.open.values().filter_map(|open| match open {
            Open::Site {
                project: of,
                tabs,
                yours: false,
                ..
            } if *of == project => Some(tabs.keys()),
            _ => None,
        });
        sites.flatten().copied().collect()
    }

    /// Each tab the Person lent from their window in `project` on which a
    /// site's Question is open (#3027): the tab, the Agent that asked, the
    /// site and the Question, for the tab's pill to show; of two on one
    /// tab, the newer, as the page has most likely gone on to its site.
    pub(crate) fn lent_asking(&self, project: ProjectId) -> Vec<(u32, AgentId, String, Question)> {
        let state = self.state();
        let mut asking: Vec<_> = (state.open.iter())
            .filter_map(|(ask, open)| match open {
                Open::Site {
                    project: of,
                    agent,
                    thread,
                    site,
                    yours: true,
                    tabs,
                } if *of == project => Some(tabs.keys().map(move |tab| {
                    let question = Question {
                        thread: thread.clone(),
                        ask: ask.clone(),
                    };
                    (*tab, *agent, site.clone(), question)
                })),
                _ => None,
            })
            .flatten()
            .collect();
        // The newest last, an ask's ID being a v7 UUID, so it stays.
        asking.sort_by(|a, b| a.3.ask.cmp(&b.3.ask));
        let newest: BTreeMap<_, _> = asking.into_iter().map(|one| (one.0, one)).collect();
        newest.into_values().collect()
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
    /// once, while its Question waits, for every tab it is asked on. On
    /// the tab `tab` the address `load` waits to load until they allow
    /// it (ADR 0029, decision 7, B, as amended on 2026-12-09). `yours`
    /// is a tab of the Person's window, signed in as them, which the
    /// Question names so: it is asked apart from the machine's tabs.
    pub(crate) async fn ask(
        &self,
        call: &Call,
        (agent, thread): (AgentId, Uuid),
        (site, tab, load): (&str, u32, Option<String>),
        (named, yours): (Option<&watch::Receiver<Named>>, bool),
    ) -> Result<(), Refusal> {
        let ask = Uuid::now_v7().to_string();
        {
            let mut state = self.state();
            if load.is_some() {
                // One address waits on a tab: the last the Agent named.
                unload(&mut state, tab);
            }
            let asked = state.open.values_mut().find_map(|open| match open {
                Open::Site {
                    agent: by,
                    site: of,
                    yours: of_yours,
                    tabs,
                    ..
                } if *by == agent && of == site && *of_yours == yours => Some(tabs),
                _ => None,
            });
            if let Some(tabs) = asked {
                // Its Pane hears only of a tab or an address new to it.
                let new = !tabs.contains_key(&tab) || load.is_some();
                let waits = tabs.entry(tab).or_default();
                if load.is_some() {
                    *waits = load;
                }
                drop(state);
                if new {
                    self.changed();
                }
                return Ok(());
            }
            let (thread, site) = (thread.to_string(), site.to_owned());
            let open = Open::Site {
                project: call.project().id(),
                agent,
                thread,
                site,
                yours,
                tabs: BTreeMap::from([(tab, load)]),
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
            yours,
            title: if yours {
                format!("Let this Task use {site} in your tab?")
            } else {
                format!("Let this Task use {site} in its browser {on}?")
            },
            note: format!(
                "{}Once is for this Task, until Banda restarts. Always and Deny are for every \
                 Agent {on}.",
                if yours {
                    "Your tab is signed in as you. "
                } else {
                    ""
                }
            ),
            choices: CHOICES,
        };
        let by = call.participant();
        let emitted = call.project().write(move |tx| {
            let thread = asked.thread.clone();
            tx.say(&Fact::Asked(Asking::Site(asked)), Some(&thread), by)?;
            Ok(())
        });
        emitted.await.map_err(|error| {
            self.state().open.remove(&ask);
            self.changed();
            Refusal::from(error)
        })
    }

    /// The machine's tab `tab` went somewhere: no address waits to load
    /// there any more, and the Person's yes takes it nowhere.
    pub(crate) fn moved(&self, tab: u32) {
        if unload(&mut self.state(), tab) {
            self.changed();
        }
    }

    /// The machine's tab `tab` closed: a Question asked on it alone is
    /// taken back, and closes in its Task unanswered, so the Task waits for
    /// the Person no more (#1949). One asked on other tabs too waits on.
    pub(crate) async fn closed(&self, project: &ModuleProject, tab: u32) {
        let gone = |_: &str, yours: bool, tabs: &mut BTreeMap<u32, Option<String>>| {
            !yours && tabs.remove(&tab).is_some() && tabs.is_empty()
        };
        self.unask(project, gone).await;
    }

    /// The Person's tab lent to the Thread `thread` is theirs again, or
    /// closed: what it asked of their tabs is taken back, as of a
    /// machine's tab that closed.
    pub(crate) async fn lend_ended(&self, project: &ModuleProject, thread: &str) {
        let gone =
            |of: &str, yours: bool, _: &mut BTreeMap<u32, Option<String>>| yours && of == thread;
        self.unask(project, gone).await;
    }

    /// Takes back each site's Question `takes` says of, by its Thread,
    /// whether it is of the Person's own tabs, and its tabs, which it may
    /// change: each closes in its Task unanswered.
    async fn unask(
        &self,
        project: &ModuleProject,
        mut takes: impl FnMut(&str, bool, &mut BTreeMap<u32, Option<String>>) -> bool,
    ) {
        let gone: Vec<(AgentId, Unasked)> = {
            let mut state = self.state();
            let mut gone = Vec::new();
            state.open.retain(|ask, open| {
                let Open::Site {
                    agent,
                    thread,
                    yours,
                    tabs,
                    ..
                } = open
                else {
                    return true;
                };
                if !takes(thread, *yours, tabs) {
                    return true;
                }
                let (thread, ask) = (thread.clone(), ask.clone());
                gone.push((*agent, Unasked { thread, ask }));
                false
            });
            gone
        };
        if gone.is_empty() {
            return;
        }
        self.changed();
        let gone = gone
            .into_iter()
            .map(|(agent, unasked)| (Participant::Agent(agent), Fact::Unasked(unasked)));
        let why = "a Question on a site whose tabs went stays open";
        say_all(project, gone.collect(), why).await;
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

    /// Says `told` to its Agent in `project` once `says` is known, which no
    /// other answer waits for: in that Project as it is open then, which
    /// may have closed and opened again meanwhile.
    fn said_later(
        self: &Arc<Self>,
        project: &ModuleProject,
        by: Participant,
        told: Heard,
        says: impl Future<Output = String> + Send + 'static,
    ) {
        let ask = told.ask.clone();
        self.state().took.insert(ask.clone(), Took::Running);
        let (this, project) = (self.clone(), project.id());
        tokio::spawn(async move {
            let says = says.await;
            let open = this
                .state()
                .projects
                .get(&project)
                .and_then(|weak| weak.upgrade());
            let text = says.clone();
            let why = "an answer of the Person's was not said to its Agent";
            let said = match open {
                Some(project) => {
                    let told = Fact::Heard(Heard { says, ..told });
                    say_all(&project, vec![(by, told)], why).await
                }
                None => {
                    tracing::warn!("{why}: its Project closed");
                    false
                }
            };
            let mut state = this.state();
            if said {
                state.took.remove(&ask);
            } else {
                state.took.insert(ask, Took::Unsaid(text));
            }
        });
    }

    /// Takes back each Question its Project still asked the Person as the
    /// engine started (#1949): what it was asked on ended with the run
    /// before, the machine's tabs and what was kept of the Person's lent
    /// ones, and so did the Once answers. Its Task waits for the Person no
    /// more, and the Agent's next call asks again, once. One closed
    /// meanwhile is let be, and so is one this run asked, which it keeps.
    ///
    /// One answered and acked whose Agent was never told, as the run
    /// before ended while its setup ran or its tabs loaded, or its words
    /// were not written, is told Banda stopped before it was done (#1956),
    /// if that was within [`TOLD_WITHIN`]. Only an answer at or
    /// before `before`, the log's head before `heard` began, and not
    /// `late`, was acked: `heard` gives the others, to be run. One this
    /// run took it says itself, or, unwritten, says here in its own words.
    async fn take_back_before(&self, heard: &Listener, before: i64, setups: Option<&Setups>) {
        let Some(project) = heard.project() else {
            return;
        };
        let own = ["browser.asked", "browser.heard", "browser.unasked"];
        let Some(own) = every(&project, Some("browser"), &own, 0).await else {
            return;
        };
        let mut open = BTreeMap::new();
        for event in own {
            match (Fact::read(&event), event.subject) {
                (Some(Fact::Asked(asked)), Some(thread)) => {
                    let ask = asked.ask().to_owned();
                    // The site it asked of; none for the setup.
                    let site = match asked {
                        Asking::Site(asked) => Some(asked.site),
                        Asking::Setup(_) => None,
                    };
                    open.insert(ask, (event.seq, thread, event.author, site));
                }
                (Some(Fact::Heard(Heard { ask, .. }) | Fact::Unasked(Unasked { ask, .. })), _) => {
                    open.remove(&ask);
                }
                _ => {}
            }
        }
        // An answer or a close comes after its Question, from the App
        // that holds Questions, which this listener hears.
        let Some(first) = open.values().map(|(seq, ..)| *seq).min() else {
            return;
        };
        let kinds = ["question.answered", "question.closed"];
        let Some(closes) = every(&project, None, &kinds, first).await else {
            return;
        };
        let (mut said, now) = (Vec::new(), banda_kernel::now_ms());
        for event in closes {
            let item = event.payload["item"].as_str().unwrap_or_default();
            let Some((_, thread, _, site)) = open.remove(item) else {
                continue;
            };
            let acked = event.seq <= before && !heard.late(&event);
            let recent = now - event.at < TOLD_WITHIN;
            if event.kind != "question.answered" || !acked || !recent {
                continue;
            }
            let took = match self.state().took.get(item) {
                Some(Took::Running) => continue,
                Some(Took::Unsaid(says)) => Some(says.clone()),
                None => None,
            };
            let says = match (took, site, event.payload["choice"].as_str()) {
                (Some(says), ..) => says,
                (None, None, Some("set_up")) => {
                    // One that ended ready, its words unwritten, is ready.
                    if setups.is_some_and(|setups| setups.now().ready) {
                        READY.to_owned()
                    } else {
                        not_set_up("Banda stopped before the setup ended")
                    }
                }
                (None, Some(site), Some(choice @ ("once" | "always"))) => {
                    // Once ended with the run before.
                    let again = if choice == "once" {
                        ", and your Person is asked again"
                    } else {
                        ""
                    };
                    format!(
                        "{site}: Banda stopped before its tabs loaded the address. Call again{again}."
                    )
                }
                _ => continue,
            };
            let ask = item.to_owned();
            said.push((event.author, Fact::Heard(Heard { thread, ask, says })));
        }
        // Read last: a Question asked meanwhile is kept before its fact.
        {
            let state = self.state();
            open.retain(|ask, _| !state.open.contains_key(ask));
        }
        if !said.is_empty() {
            let why = "an Agent was not told that the engine restarted before its answer was done";
            say_all(&project, said, why).await;
        }
        if !open.is_empty() {
            let gone = open
                .into_iter()
                .map(|(ask, (_, thread, by, _))| (by, Fact::Unasked(Unasked { thread, ask })));
            let why = "the browser did not take back what it asked before";
            say_all(&project, gone.collect(), why).await;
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
        before: i64,
        write: Option<Write>,
        setups: Option<Arc<Setups>>,
        go: Go,
    ) {
        self.take_back_before(&heard, before, setups.as_deref())
            .await;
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
            let said = match (event.payload["choice"].as_str(), &event.subject) {
                (Some(choice), Some(thread)) => {
                    let asked = match waits {
                        Some(asked) => Some(asked),
                        None => match heard
                            .prepare(|project| asked_before(project, thread, item, event.seq))
                            .await
                        {
                            Ok(asked) => asked,
                            Err(error) => {
                                tracing::warn!(%error, "the browser could not look up its Question");
                                return;
                            }
                        },
                    };
                    let Some(project) = heard.project() else {
                        return;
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
                            // It is said once the setup ended, which no
                            // other answer waits for.
                            let says = async move {
                                let says = set_up(setups.as_ref()).await;
                                this.state().setups.insert(asked, SetupAsk::Told);
                                says
                            };
                            self.said_later(&project, event.author, heard(String::new()), says);
                            None
                        }
                        Some(Open::Setup { thread: asked }) => (choice == "not_now").then(|| {
                            self.state().setups.insert(asked, SetupAsk::Told);
                            heard("Not now: carry on without Banda's browser.".to_owned())
                        }),
                        Some(Open::Site {
                            agent,
                            site,
                            yours,
                            tabs,
                            ..
                        }) => match self.take((agent, site, yours), choice, write.as_ref()) {
                            Some((says, SiteRule::Allow)) if tabs.values().any(Option::is_some) => {
                                // The tabs load first, which no other
                                // answer waits for; then it is said.
                                let says = loaded(says, tabs, agent, go.clone());
                                self.said_later(&project, event.author, heard(String::new()), says);
                                None
                            }
                            Some((says, _)) => Some(heard(says)),
                            None => None,
                        },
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
            // A setup or a tab load already went its own way. Retry only
            // the cursor and, for an immediate answer, the matching fact.
            let answer = said.map(Fact::Heard);
            let acked = heard.react(event, move |tx, event| {
                if let Some(fact) = &answer {
                    tx.say(fact, event.subject.as_deref(), event.author)?;
                }
                Ok(())
            });
            if let Err(error) = acked.await {
                tracing::warn!(%error, "an answer on a site was not acked");
                return;
            }
        }
    }

    /// Keeps the Person's `choice` of `site`, which `agent`'s call asked
    /// of, in their own tabs where `yours`, and says what its Agent is
    /// told and the rule it holds to; nothing for a choice it did not
    /// offer.
    fn take(
        &self,
        (agent, site, yours): (AgentId, String, bool),
        choice: &str,
        write: Option<&Write>,
    ) -> Option<(String, SiteRule)> {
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
        self.state().answers.insert((agent, site, yours), rule);
        Some((says, rule))
    }
}

/// Lets go of the address that waits to load on `tab`, in every
/// Question; whether one did.
fn unload(state: &mut State, tab: u32) -> bool {
    let mut any = false;
    for open in state.open.values_mut() {
        if let Open::Site { tabs, .. } = open
            && let Some(load) = tabs.get_mut(&tab)
        {
            any |= load.take().is_some();
        }
    }
    any
}

/// What the Agent is told once the Person allowed a site: `says`, and
/// where each of `tabs` that waited to load an address went, which `go`
/// takes there first.
async fn loaded(
    says: String,
    tabs: BTreeMap<u32, Option<String>>,
    agent: AgentId,
    go: Go,
) -> String {
    let mut says = says;
    for (tab, url) in tabs {
        let Some(url) = url else {
            continue;
        };
        match go(tab, url, agent).await {
            Ok(line) => {
                says.push(' ');
                says.push_str(&line);
            }
            Err(refused) => {
                let why = refused.message.trim_end_matches('.');
                says.push_str(&format!(" Tab {tab} did not load it: {why}."));
            }
        }
    }
    says
}

/// What the Agent is told of a setup that ended ready.
const READY: &str = "Banda's browser is ready. Carry on.";

/// What the Agent is told of a setup that did not end ready, and `why`.
fn not_set_up(why: &str) -> String {
    let why = why.trim_end_matches('.');
    format!("Banda's browser was not set up: {why}. Carry on without it, or ask your Person.")
}

/// Runs the setup with `setups`, or waits for the one that runs, and says
/// what the Agent is told once it ended.
async fn set_up(setups: Option<&Arc<Setups>>) -> String {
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

/// The Question `item` of the Thread `thread`, as the browser's own fact
/// before `before` in the log says it asked it: none for a Question of
/// another's.
async fn asked_before(
    project: ModuleProject,
    thread: &str,
    item: &str,
    mut before: i64,
) -> Result<Option<Open>, Error> {
    let asked = EventFilter {
        module: Some("browser".to_owned()),
        subject: Some(thread.to_owned()),
        kinds: Some(vec!["browser.asked".to_owned()]),
    };
    while let Some(event) = project.event_before(before, asked.clone()).await? {
        if let Some(Fact::Asked(asked)) = Fact::read(&event)
            && asked.ask() == item
        {
            return Ok(match asked {
                Asking::Setup(_) => thread.parse().ok().map(|thread| Open::Setup { thread }),
                Asking::Site(asked) => event.author.agent().map(|agent| Open::Site {
                    project: project.id(),
                    agent,
                    thread: thread.to_owned(),
                    site: asked.site,
                    yours: asked.yours,
                    tabs: BTreeMap::new(),
                }),
            });
        }
        before = event.seq;
    }
    Ok(None)
}

/// Says each of `facts`, a `browser.heard` or `browser.unasked` about its
/// Thread, with its author, and whether they were written; `why` what
/// stays open when the log refuses.
async fn say_all(project: &ModuleProject, facts: Vec<(Participant, Fact)>, why: &str) -> bool {
    let said = project.write(move |tx| {
        for (by, fact) in facts {
            let thread = match &fact {
                Fact::Heard(Heard { thread, .. }) | Fact::Unasked(Unasked { thread, .. }) => {
                    Some(thread.clone())
                }
                _ => None,
            };
            tx.say(&fact, thread.as_deref(), by)?;
        }
        Ok(())
    });
    let said = said.await;
    if let Err(error) = &said {
        tracing::warn!(%error, "{why}");
    }
    said.is_ok()
}

/// Every fact of `project`'s log of `kinds`, of `module` when it names
/// one, after the position `after`, oldest first; none when
/// the log refuses, which is said.
async fn every(
    project: &ModuleProject,
    module: Option<&str>,
    kinds: &[&str],
    after: i64,
) -> Option<Vec<Event>> {
    let filter = EventFilter {
        module: module.map(str::to_owned),
        subject: None,
        kinds: Some(kinds.iter().map(|&kind| kind.to_owned()).collect()),
    };
    match project.events_after(after, filter, usize::MAX).await {
        Ok(all) => Some(all),
        Err(error) => {
            tracing::warn!(%error, "the browser did not read what it asked before");
            None
        }
    }
}
