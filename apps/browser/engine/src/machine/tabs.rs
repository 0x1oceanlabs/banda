//! Which tabs are the machine's, each one's Project, owner and waits for
//! the Person, and how far their ids went: what the engine keeps of them
//! beside the driver, which knows their pages. A watch reads their waits
//! (`watching.rs`), and those who follow a Project's tabs list them
//! (`following.rs`).

use super::{FIRST_TAB, Listed};
use crate::acting::Handed;
use crate::asks::Asks;
use crate::driver::Driver;
use crate::watching::{self, Driving};
use crate::{SeenTab, TabPlace};
use banda_kernel::{AgentId, ProjectId, Refusal};
use banda_system::host::write_private;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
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
    pub(super) listed: watch::Sender<u64>,
    /// Counts each time the driver says a tab closed, or it ended: those
    /// who keep the tabs look for what went (`life.rs`).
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

    /// Keeps `tabs` as machine's tabs of `project`, each `owner`'s, an
    /// Agent's and its Task's, when it has none yet.
    pub(super) fn keep(
        &self,
        project: ProjectId,
        owner: Option<Owner>,
        tabs: impl IntoIterator<Item = u32>,
    ) {
        let mut new = false;
        {
            let mut state = self.state();
            // Only of a driver that runs: one that ended took them with it.
            if state.driver.is_none() {
                return;
            }
            let was = state.given;
            for tab in tabs {
                let kept = state.tabs.entry(tab).or_insert_with(|| {
                    new = true;
                    Kept::of(project)
                });
                if let Some((agent, task)) = owner {
                    kept.opened.get_or_insert(agent);
                    kept.task = kept.task.or(task);
                }
                state.tabbed = true;
                state.given = state.given.max(tab.saturating_sub(FIRST_TAB) + 1);
            }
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

    /// Lets go of `tab`: it is no machine's tab any more.
    pub(super) fn forget(&self, tab: u32) {
        if self.state().tabs.remove(&tab).is_some() {
            self.relisted();
        }
        self.files.forget([tab]);
    }

    /// The machine's tabs of `project`, whose profile is in `profile`, as
    /// the driver lists them. None while no driver runs: it starts for no
    /// list. With `asks`, the list is the Person's, and says of each tab
    /// what a watch of it says of who drives it and who waits there
    /// (`watching.rs`): an Agent's list says none of that.
    pub(crate) async fn list(
        &self,
        project: ProjectId,
        profile: &Path,
        asks: Option<&Asks>,
    ) -> Result<Vec<SeenTab>, Refusal> {
        // A list asked before a tab closed may come after the engine
        // forgot it: one that crossed a close keeps nothing, and the next
        // keeps what the driver opened by itself meanwhile.
        let closes = *self.closed.borrow();
        let listed = self.listing(profile).await?;
        if *self.closed.borrow() == closes {
            self.keep(project, None, listed.iter().map(|tab| tab.id));
        }
        let seen = |tab: Listed| {
            let mut seen = SeenTab {
                id: tab.id,
                url: tab.url,
                title: tab.title,
                driven: false,
                lent: false,
                place: TabPlace::Machine,
                driving: None,
                asks: None,
                question: None,
                stopped: None,
                handed: None,
            };
            if let Some(asks) = asks {
                // Where its hands went is a watch's to say: a list that
                // said it would change with each move.
                seen.driving = tab.driver.map(|driver| Driving { at: None, ..driver });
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
