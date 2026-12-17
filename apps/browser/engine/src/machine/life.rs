//! How a machine's tab ends by itself, with no call that closes it: as
//! the Task whose Agent opened it leaves the machine (ADR 0150, decision
//! 6), or is deleted or archived, and once it is idle (#2764). One the
//! Agent handed to the Person stays, theirs until they close it.
//!
//! Idle is the machine's `browser.toml` minutes (`agents.idle-minutes`)
//! with no Agent's call and nothing that holds it: a Pane here whose
//! browser keeps the tab (`pane.shown`, `pane.left`, of the arrangements
//! this machine keeps), or a watch from any device. A sweep each minute
//! closes what is idle, so one closes up to a minute past its time, and
//! lets go of a driver whose tabs all went, its Chromium with it (#1953):
//! the next call starts another. What holds a tab is kept in memory
//! alone: the tabs end with the engine's run, as its driver does.

use super::{Kept, LISTING, Listed, Machine, Tabs, decoded, profile_of};
use banda_kernel::{AgentId, Call, DeviceId, Listener, ModuleProject, ProjectId, Refusal};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};
use uuid::Uuid;

/// The listener of where the Panes stand: `pane.shown` and `pane.left`
/// from the workspaces (`app.toml`).
pub(crate) const PANES: &str = "panes";

/// How often the idle tabs are looked for.
const SWEEP: Duration = Duration::from_secs(60);

/// The tabs held: by each Pane here whose browser keeps them, by its
/// [`Place`], and by each watch.
#[derive(Default)]
pub(crate) struct Held(Mutex<HeldBy>);

/// Where a Pane stands. Its Project is in it, as a Pane that went to
/// another is shown in one and left in the other, each heard apart; and
/// the machine whose arrangement it is, if another, so one lets go only
/// of its own (ADR 0182, decision 4).
#[derive(Deserialize, PartialEq, Eq, Hash)]
struct Place {
    project: ProjectId,
    #[serde(default)]
    machine: Option<DeviceId>,
    device: Option<DeviceId>,
    pane: String,
}

#[derive(Default)]
struct HeldBy {
    panes: HashMap<Place, Vec<u32>>,
    watches: HashMap<u32, usize>,
}

impl Held {
    fn by(&self) -> std::sync::MutexGuard<'_, HeldBy> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The tab is held while what this answers is.
    pub(crate) fn watched(self: &Arc<Self>, tab: u32) -> Watched {
        *self.by().watches.entry(tab).or_default() += 1;
        Watched(self.clone(), tab)
    }

    /// Keeps what the Pane of `stood` holds, as `kind` says it stands or
    /// left. One that left, or shows another kind now, holds none.
    fn heard(&self, kind: &str, stood: Stood) {
        let tabs: Vec<u32> = match kind {
            "pane.shown" if stood.kind == crate::PANE => crate::machine_tabs(&stood.args)
                .map(|(_, tab)| tab)
                .collect(),
            _ => Vec::new(),
        };
        let mut by = self.by();
        if tabs.is_empty() {
            by.panes.remove(&stood.place);
        } else {
            by.panes.insert(stood.place, tabs);
        }
    }

    /// Every tab held now.
    fn tabs(&self) -> HashSet<u32> {
        let by = self.by();
        let panes = by.panes.values().flatten();
        panes.chain(by.watches.keys()).copied().collect()
    }
}

/// A watch that holds its tab until it is dropped.
pub(crate) struct Watched(Arc<Held>, u32);

impl Drop for Watched {
    fn drop(&mut self) {
        let mut by = self.0.by();
        if let Some(count) = by.watches.get_mut(&self.1) {
            *count -= 1;
            if *count == 0 {
                by.watches.remove(&self.1);
            }
        }
    }
}

/// What the workspaces say of a Pane: whose arrangement, which Pane, and
/// what it shows, as the terminal reads it too (#2806).
#[derive(Deserialize)]
struct Stood {
    #[serde(flatten)]
    place: Place,
    kind: String,
    #[serde(default)]
    args: Value,
}

impl Tabs {
    /// What the driver lists of the tabs in `profile`, kept or not, and
    /// keeping none: none while no driver runs.
    pub(super) async fn listing(&self, profile: &Path) -> Result<Vec<Listed>, Refusal> {
        let Some(driver) = self.state().driver.clone() else {
            return Ok(Vec::new());
        };
        let params = json!({ "profile": profile.to_string_lossy() });
        decoded(driver.ask("tabs", params, LISTING, false).await?)
    }

    /// Lets go of a driver whose tabs all went, that no call or watch
    /// holds now.
    fn let_go_bare(&self) {
        let let_go = {
            let mut state = self.state();
            let bare = state.tabbed
                && state.tabs.is_empty()
                && (state.driver.as_ref()).is_some_and(|driver| Arc::strong_count(driver) == 1);
            if bare {
                state.driver = None;
            }
            bare
        };
        if let_go {
            self.relisted();
        }
    }
}

/// The listener of the Tasks' ends: `thread.deleted` and
/// `thread.archived` from the agents App (`app.toml`).
pub(crate) const ENDS: &str = "task-ends";

impl Machine {
    /// From now on, a Task that `heard` says is deleted or archived closes
    /// the machine's tabs its Agent opened.
    pub(crate) async fn follow_ends(self: Arc<Self>, mut heard: Listener) {
        loop {
            let event = match heard.next().await {
                Ok(Some(event)) => event,
                Ok(None) => return,
                Err(error) => {
                    tracing::warn!(%error, "the browser stopped hearing the Tasks' ends");
                    return;
                }
            };
            let Some(project) = heard.project() else {
                return;
            };
            let task = event
                .subject
                .as_deref()
                .and_then(|it| Uuid::parse_str(it).ok());
            if let Some(task) = task {
                self.ended(&project, task).await;
            }
            if let Err(error) = heard.ack_through(event.seq).await {
                tracing::warn!(%error, "a Task's end was not acked");
            }
        }
    }

    /// From now on, keeps which tabs the Panes of `heard`'s Project hold,
    /// closes the Project's idle tabs each minute, and forgets a tab the
    /// driver has no more, with a site's Question asked on it
    /// (`forget_gone`), until it closes.
    pub(crate) async fn follow_panes(self: Arc<Self>, mut heard: Listener) {
        let mut sweep = tokio::time::interval(SWEEP);
        sweep.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        // The driver says so when a tab closed, and when it ended. A list
        // it refused is asked again at the next sweep.
        let (mut closes, mut unlisted) = (self.tabs.closed.subscribe(), false);
        loop {
            let next = tokio::select! {
                next = heard.next() => next,
                _ = sweep.tick() => {
                    let Some(project) = heard.project() else { return };
                    if unlisted {
                        unlisted = !self.forget_gone(&project).await;
                    }
                    self.idle(&project).await;
                    continue;
                }
                Ok(()) = closes.changed() => {
                    let Some(project) = heard.project() else { return };
                    unlisted = !self.forget_gone(&project).await;
                    continue;
                }
            };
            let event = match next {
                Ok(Some(event)) => event,
                Ok(None) => return,
                Err(error) => {
                    tracing::warn!(%error, "the browser stopped hearing where the Panes stand");
                    return;
                }
            };
            let Some(project) = heard.project() else {
                return;
            };
            if let Ok(stood) = Stood::deserialize(&event.payload)
                && stood.place.project == project.id()
            {
                self.held.heard(&event.kind, stood);
            }
            if let Err(error) = heard.ack_through(event.seq).await {
                tracing::warn!(%error, "a Pane's place was not acked");
            }
        }
    }

    /// Closes the tabs of `project` an Agent opened that are idle for the
    /// machine's minutes, then lets go of a driver whose tabs all went.
    /// One that waits for the Person, stopped or with a site's Question
    /// open on it, stays: their say is still to come.
    async fn idle(&self, project: &ModuleProject) {
        let (held, now) = (self.held.tabs(), Instant::now());
        let some = {
            let mut state = self.state();
            let ours = (state.tabs.iter_mut())
                .filter(|(_, kept)| kept.project == project.id() && kept.opened.is_some());
            let mut some = false;
            for (tab, kept) in ours {
                some = true;
                if held.contains(tab) {
                    kept.used = now;
                }
            }
            some
        };
        if some {
            let after = Duration::from_secs(60 * u64::from(self.settings().idle_minutes));
            // Asked apart from the tabs' lock, which `closing` holds.
            let asked = self.asks.asked_tabs(project.id());
            let idle = |tab: u32, kept: &Kept| {
                kept.opened.is_some()
                    && kept.stopped.is_none()
                    && !asked.contains(&tab)
                    && now.duration_since(kept.used) >= after
            };
            self.closing(project, idle).await;
        }
        self.tabs.let_go_bare();
    }

    /// Forgets each machine's tab of `project` its driver has no more,
    /// and takes back a site's Question asked on one: a tab its page
    /// closed (#2023), every tab of a driver that ended, and those of a
    /// profile whose Chromium went (#2781). The driver is asked only while
    /// the Project keeps a tab or such a Question waits. Whether it knows
    /// what went: not when the driver refused the list.
    async fn forget_gone(&self, project: &ModuleProject) -> bool {
        let mut kept = self.asks.asked_tabs(project.id());
        // Read before the list is asked: a tab opened meanwhile is kept
        // once its answer came, after the list's, and is not gone.
        let ours = self
            .tabs
            .state()
            .tabs
            .iter()
            .filter(|(_, it)| it.project == project.id())
            .map(|(tab, _)| *tab)
            .collect::<Vec<_>>();
        kept.extend(ours);
        if kept.is_empty() {
            return true;
        }
        // A list that keeps what it lists would keep a tab that closes
        // meanwhile. A driver that ended lists none.
        let listed = match self.tabs.listing(&profile_of(project)).await {
            Ok(listed) => listed,
            Err(refused) => {
                tracing::warn!(%refused, "the browser's driver did not list its tabs");
                return false;
            }
        };
        let alive: HashSet<u32> = listed.iter().map(|tab| tab.id).collect();
        for tab in kept.difference(&alive) {
            self.gone(Some(project), *tab).await;
        }
        true
    }

    /// Closes the machine's tabs `agent` opened in `call`'s Project, as
    /// its Task left this machine: that browser is this machine's, and
    /// its Agent works on another now. It answers how many closed; a
    /// browser that does not run has none.
    pub(crate) async fn left(&self, call: &Call, agent: AgentId) -> u32 {
        self.closing(call.project(), |_, kept| kept.opened == Some(agent))
            .await
    }

    /// Closes the machine's tabs of `project` that the Task `task`'s
    /// Agent opened, as the Task is deleted or archived: a turn that
    /// ends closes none.
    pub(crate) async fn ended(&self, project: &ModuleProject, task: Uuid) {
        self.closing(project, |_, kept| kept.task == Some(task))
            .await;
    }

    /// Closes the machine's tabs of `project` that `which` names, but one
    /// handed to the Person; how many closed.
    async fn closing(&self, project: &ModuleProject, which: impl Fn(u32, &Kept) -> bool) -> u32 {
        let (driver, tabs) = {
            let state = self.tabs.state();
            let Some(driver) = state.driver.clone() else {
                return 0;
            };
            let its = state.tabs.iter().filter(|(tab, kept)| {
                kept.project == project.id() && kept.handed.is_none() && which(**tab, kept)
            });
            let mut tabs: Vec<u32> = its.map(|(tab, _)| *tab).collect();
            tabs.sort_unstable();
            (driver, tabs)
        };
        let mut closed = 0;
        for tab in tabs {
            let params = json!({ "tab": tab });
            let asked =
                self.asked::<()>(Some(project), &driver, tab, "close", params, LISTING, true);
            match asked.await {
                Ok(()) => {
                    self.gone(Some(project), tab).await;
                    closed += 1;
                }
                Err(refusal) => tracing::warn!(%refusal, tab, "a tab that was to close stays"),
            }
        }
        closed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A browser's Pane keeps a machine's tab as `machine` in a tab of its
    /// args; its own tabs, and args of another shape, name none.
    #[test]
    fn a_pane_holds_the_machine_s_tabs_its_args_name() {
        let tabs = |args: Value| crate::machine_tabs(&args).collect::<Vec<_>>();
        let args =
            json!({"tabs": [{"id": "a", "url": "x"}, {"id": "b", "machine": 100_002}], "shown": 0});
        assert_eq!(tabs(args), vec![(1, 100_002)]);
        assert!(tabs(json!({"url": "https://example.com"})).is_empty());
    }

    /// A tab watched twice is held until both watches went.
    #[test]
    fn a_tab_is_held_while_any_watch_of_it_is() {
        let held = Arc::new(Held::default());
        let (one, two) = (held.watched(7), held.watched(7));
        drop(one);
        assert_eq!(held.tabs(), HashSet::from([7]));
        drop(two);
        assert!(held.tabs().is_empty());
    }

    /// What the workspaces say of one Pane, in `project`, showing `tab`.
    fn stood(project: ProjectId, machine: Option<DeviceId>, tab: u32) -> Stood {
        let args = json!({"tabs": [{"id": "a", "machine": tab}]});
        let said = json!({"machine": machine, "device": null, "pane": "p",
            "project": project, "kind": crate::PANE, "args": args});
        Stood::deserialize(&said).unwrap()
    }

    /// A Pane that went to another Project holds its tab there, whichever
    /// Project's word is heard last.
    #[test]
    fn a_pane_that_left_one_project_holds_its_tab_in_another() {
        let (from, to) = (ProjectId::new(), ProjectId::new());
        let mut said = [("pane.shown", to, 2), ("pane.left", from, 1)];
        for _ in 0..2 {
            let held = Held::default();
            held.heard("pane.shown", stood(from, None, 1));
            for (kind, project, tab) in said {
                held.heard(kind, stood(project, None, tab));
            }
            assert_eq!(held.tabs(), HashSet::from([2]));
            said.reverse();
        }
    }

    /// One Pane drawn on two machines holds its tab until both let go.
    #[test]
    fn a_machine_lets_go_only_of_its_own_panes() {
        let (project, theirs) = (ProjectId::new(), Some(DeviceId::new()));
        let held = Held::default();
        held.heard("pane.shown", stood(project, None, 1));
        held.heard("pane.shown", stood(project, theirs, 1));
        held.heard("pane.left", stood(project, theirs, 1));
        assert_eq!(held.tabs(), HashSet::from([1]));
        held.heard("pane.left", stood(project, None, 1));
        assert!(held.tabs().is_empty());
    }
}
