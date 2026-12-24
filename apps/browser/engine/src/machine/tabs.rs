//! Which tabs are the machine's, each one's Project, owner and waits for
//! the Person, and how far their ids went: what the engine keeps of them
//! beside the driver, which knows their pages. Which tabs there are, the
//! driver's lines alone write ([`Keeps`], #2023); the engine's calls
//! write the rest of a tab it has. A watch reads their waits
//! (`watching.rs`), and those who follow a Project's tabs list them
//! (`following.rs`).

use super::{FIRST_TAB, LISTING, Listed, decoded};
use crate::acting::Handed;
use crate::asks::Asks;
use crate::driver::{Driver, Keeps};
use crate::watching::{self, Driving};
use crate::{SeenTab, TabPlace};
use banda_kernel::{AgentId, ProjectId, Refusal};
use banda_system::host::write_private;
use serde_json::json;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};
use std::time::Instant;
use tokio::sync::watch;

/// A machine's tab, as the engine keeps it.
pub(super) struct Kept {
    /// The Project whose Agents opened it.
    pub(super) project: ProjectId,
    /// The Agent that opened it, if one did: its tab, which closes as
    /// its Task leaves the machine (ADR 0150, decision 6).
    pub(super) opened: Option<AgentId>,
    /// The Task whose Agent opened it, if one did: it closes as that Task
    /// is deleted or archived (`life.rs`).
    pub(super) task: Option<uuid::Uuid>,
    /// The Agent whose call came to it last: the one the Person stops.
    pub(super) last: Option<AgentId>,
    /// The Agent the Person stopped there, until they let it drive again.
    pub(super) stopped: Option<AgentId>,
    /// The Agent that handed it to the Person, and for what, until they
    /// hand it back.
    pub(super) handed: Option<(AgentId, String)>,
    /// Each Agent that called on it, and whether the Person acted on it
    /// since that Agent's last snapshot, until the Agent hears so (ADR
    /// 0029, decision 5).
    pub(super) touched: HashMap<AgentId, bool>,
    /// When it was used last: opened, called on, or held by a Pane or a
    /// watch at the last sweep (`life.rs`).
    pub(super) used: Instant,
}

impl Kept {
    fn of(project: ProjectId) -> Kept {
        Kept {
            project,
            opened: None,
            task: None,
            last: None,
            stopped: None,
            handed: None,
            touched: HashMap::new(),
            used: Instant::now(),
        }
    }

    /// A call of `agent` comes to it.
    pub(super) fn called(&mut self, agent: AgentId) {
        self.last = Some(agent);
        self.used = Instant::now();
        self.touched.entry(agent).or_insert(false);
    }
}

#[derive(Default)]
pub(super) struct State {
    /// The driver, from its first start; one that ended stays until the
    /// next call sees it did.
    pub(super) driver: Option<Arc<Driver>>,
    /// Each machine's tab. They go with their driver.
    pub(super) tabs: HashMap<u32, Kept>,
    /// How far the ids went, from `FIRST_TAB`: the next driver counts on
    /// from there, so no id is given twice. Kept in `Tabs::counted` too,
    /// so an engine that starts again counts on as well (#2066): a Pane
    /// that kept an old tab's id never meets a new tab by it.
    pub(super) given: u32,
    /// Whether the driver had a tab: one that has none since is let go of
    /// (`life.rs`), but not one that never had any, as one that lays out
    /// a Visual.
    pub(super) tabbed: bool,
    /// Which start of the driver is the one that runs, or the last to
    /// begin: what another said of its tabs changes nothing.
    pub(super) run: u64,
}

/// Whose a tab is: the Agent that opened it, and that Agent's Task.
pub(super) type Owner = (AgentId, Option<uuid::Uuid>);

/// The machine's tabs, which a watch reads the waits of
/// (`watching.rs`), and which those who follow a Project's tabs list
/// (`following.rs`).
#[derive(Default)]
pub(crate) struct Tabs {
    pub(super) state: Mutex<State>,
    /// Counts each wait that began or ended, for those who watch a tab.
    changed: watch::Sender<u64>,
    /// Counts each time a list of the tabs may say another thing than
    /// before, for those who follow them: a tab kept or let go, an
    /// Agent's call that came to one, a wait that began or ended, the
    /// driver starting or ending, and what the driver says changed.
    listed: watch::Sender<u64>,
    /// Counts each time the driver says a tab closed, or it ended: a
    /// site's Question asked on one is taken back (`life.rs`).
    pub(super) closed: watch::Sender<u64>,
    /// The file that keeps how far the ids went, across the engine's
    /// runs: none in a test that keeps nothing.
    pub(super) counted: Option<PathBuf>,
    /// The files of the Person's device given each tab's pages (#3618).
    pub(crate) files: crate::given::Given,
}

/// Who waits in a tab, as its watchers hear it.
#[derive(Clone, Default, PartialEq, Eq)]
pub(crate) struct Waits {
    /// The Agent the Person stopped there, by its id.
    pub stopped: Option<String>,
    pub handed: Option<Handed>,
}

impl Tabs {
    /// The state, with a driver that ended let go of: its tabs went with
    /// it, and the next call that needs one starts another.
    pub(super) fn state(&self) -> MutexGuard<'_, State> {
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        if state.driver.as_ref().is_some_and(|driver| driver.ended()) {
            state.driver = None;
            self.files.forget(state.tabs.drain().map(|(tab, _)| tab));
        }
        state
    }

    /// Who waits in `tab` now.
    pub(crate) fn waits(&self, tab: u32) -> Waits {
        let state = self.state();
        let Some(kept) = state.tabs.get(&tab) else {
            return Waits::default();
        };
        Waits {
            stopped: kept.stopped.map(|agent| agent.to_string()),
            handed: kept.handed.as_ref().map(|(agent, why)| Handed {
                agent: agent.to_string(),
                why: why.clone(),
            }),
        }
    }

    /// Tells of each wait that begins or ends.
    pub(crate) fn changes(&self) -> watch::Receiver<u64> {
        self.changed.subscribe()
    }

    /// Tells of each time a list of the tabs may say another thing.
    pub(crate) fn lists(&self) -> watch::Receiver<u64> {
        self.listed.subscribe()
    }

    /// A list of the tabs may say another thing from now on.
    pub(super) fn relisted(&self) {
        self.listed.send_modify(|changes| *changes += 1);
    }

    /// Changes what is kept of `tab`, when it is a machine's still, and
    /// tells its watchers when a wait may have changed, and those who
    /// follow the tabs when a wait or the Agent that called last may have.
    pub(super) fn change<T>(
        &self,
        tab: u32,
        waits: bool,
        change: impl FnOnce(&mut Kept) -> T,
    ) -> Option<T> {
        let (changed, called) = {
            let mut state = self.state();
            let kept = state.tabs.get_mut(&tab)?;
            let last = kept.last;
            (change(kept), kept.last != last)
        };
        if waits {
            self.changed.send_modify(|changes| *changes += 1);
        }
        if waits || called {
            self.relisted();
        }
        Some(changed)
    }

    /// Keeps `tab` as a machine's tab of `project`: the driver of `run`
    /// said it opened there.
    fn keep(&self, run: u64, project: ProjectId, tab: u32) {
        let mut new = false;
        {
            let mut state = self.state();
            // Only of the driver that runs: one that ended took them with it.
            if state.driver.is_none() || state.run != run {
                return;
            }
            let was = state.given;
            state.tabs.entry(tab).or_insert_with(|| {
                new = true;
                Kept::of(project)
            });
            state.tabbed = true;
            state.given = state.given.max(tab.saturating_sub(FIRST_TAB) + 1);
            // Written under the lock, so a count never goes back.
            if state.given > was
                && let Some(counted) = &self.counted
                && let Err(error) = write_private(counted, state.given.to_string().as_bytes())
            {
                // Not written, an id is given again only after a restart,
                // as before the count was kept: the tab opens all the same.
                tracing::warn!("could not keep the count of the machine's tabs: {error}");
            }
        }
        if new {
            self.relisted();
        }
    }

    /// Says `tabs` are `owner`'s, an Agent's and its Task's, of those kept
    /// that have none yet: they close with them.
    pub(super) fn own(&self, (agent, task): Owner, tabs: impl IntoIterator<Item = u32>) {
        for tab in tabs {
            self.change(tab, false, |kept| {
                kept.opened.get_or_insert(agent);
                kept.task = kept.task.or(task);
            });
        }
    }

    /// Lets go of `tab`: the driver of `run` said it closed, or that its
    /// page closed itself, a popup of `opener`'s.
    fn forget(&self, run: u64, tab: u32, opener: Option<u32>) {
        let mut state = self.state();
        if state.run != run || state.tabs.remove(&tab).is_none() {
            return;
        }
        // Under the lock, so the opener does not go meanwhile.
        match opener.filter(|opener| state.tabs.contains_key(opener)) {
            Some(opener) => self.files.leave(tab, opener),
            None => self.files.forget([tab]),
        }
        drop(state);
        self.went();
    }

    /// A tab went, or every tab with the driver: a list may say another
    /// thing, and a site's Question on one is taken back (`life.rs`).
    fn went(&self) {
        self.closed.send_modify(|closes| *closes += 1);
        self.relisted();
    }

    /// Begins a start of the driver, which writes the map in place of any
    /// before it: the id its first tab gets, and what it says its tabs
    /// to.
    pub(super) fn begin(self: &Arc<Self>) -> (u32, Arc<Run>) {
        let mut state = self.state();
        state.run += 1;
        let first = FIRST_TAB.saturating_add(state.given);
        let tabs = Arc::downgrade(self);
        (
            first,
            Arc::new(Run {
                tabs,
                run: state.run,
            }),
        )
    }

    /// The machine's tabs whose profile is in `profile`, as the driver
    /// lists them. None while no driver runs: it starts for no
    /// list. With `asks`, the list is the Person's, and says of each tab
    /// what a watch of it says of who drives it and who waits there
    /// (`watching.rs`): an Agent's list says none of that.
    pub(crate) async fn list(
        &self,
        profile: &Path,
        asks: Option<&Asks>,
    ) -> Result<Vec<SeenTab>, Refusal> {
        let Some(driver) = self.state().driver.clone() else {
            return Ok(Vec::new());
        };
        // The pages' icons go to the Person's list alone (#4343).
        let params = json!({ "profile": profile.to_string_lossy(), "icons": asks.is_some() });
        let listed: Vec<Listed> = decoded(driver.ask("tabs", params, LISTING, false).await?)?;
        let seen = |tab: Listed| {
            let mut seen = SeenTab {
                id: tab.id,
                url: tab.url,
                title: tab.title,
                driven: false,
                lent: false,
                place: TabPlace::Machine,
                driving: None,
                here: None,
                icon: None,
                icon_key: None,
                asks: None,
                question: None,
                stopped: None,
                handed: None,
            };
            if let Some(asks) = asks {
                // Where its hands went is a watch's to say: a list that
                // said it would change with each move.
                seen.driving = tab.driver.map(|driver| Driving { at: None, ..driver });
                seen.here = seen.driving.is_some().then_some(tab.here);
                seen.icon = tab.icon;
                (seen.asks, seen.question) =
                    watching::asked_for(asks, (seen.id, seen.driving.as_ref()), &seen.url).unzip();
                Waits {
                    stopped: seen.stopped,
                    handed: seen.handed,
                } = self.waits(tab.id);
            }
            seen
        };
        Ok(listed.into_iter().map(seen).collect())
    }
}

/// What one start of the driver says of its tabs, to the map: it writes
/// it only while it is the driver that runs, so what an old one said late
/// changes nothing of the next one's.
pub(super) struct Run {
    tabs: Weak<Tabs>,
    run: u64,
}

impl Keeps for Run {
    fn changed(&self) {
        if let Some(tabs) = self.tabs.upgrade() {
            tabs.relisted();
        }
    }

    fn opened(&self, tab: u32, project: ProjectId) {
        if let Some(tabs) = self.tabs.upgrade() {
            tabs.keep(self.run, project, tab);
        }
    }

    fn closed(&self, tab: u32, opener: Option<u32>) {
        if let Some(tabs) = self.tabs.upgrade() {
            tabs.forget(self.run, tab, opener);
        }
    }

    fn ended(&self) {
        if let Some(tabs) = self.tabs.upgrade() {
            tabs.went();
        }
    }
}
