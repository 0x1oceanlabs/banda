//! The machine's tabs (ADR 0132, decision 1): the tabs an Agent's
//! `browser_open` opens with no window open, in the Chromium of its
//! Project's machine, through the driver. The engine keeps which tabs
//! they are and each one's Project, and checks for them what the window
//! checks for its own (`apps/browser/desktop/src/drive.ts`): the switches
//! of `browser.toml`, and the Person's say on each site, which `asks.rs`
//! asks for in the Agent's Task. Where the Chromium is not set up, and
//! the system wants the Person's leave for it, the Task asks that too.
//!
//! A tab stays where it opened: a call that names a machine's tab asks
//! the driver, and any other asks the window, as before.
//!
//! The Person acts in a machine's tab from their Pane (`acting.rs`), and
//! says who else may (ADR 0132, decision 5): they stop the Agent that
//! drives it, and an Agent hands it to them for a step of theirs. Both
//! waits are kept here with the tab, and an Agent's call that meets one
//! is refused in the window's words for it.

use crate::acting::{Acts, Handed};
use crate::asks::{Asks, Write};
use crate::chromium::Chromium;
use crate::driver::{Driver, PROGRAM};
use crate::settings::{self, BrowserSettings, SiteRule};
use crate::setup::Setups;
use crate::watching::{self, Driving, Seen, Watch};
use crate::{LISTING, READING, SeenTab, TabPlace, following, site};
use banda_kernel::host::{Node, write_private};
use banda_kernel::{AgentId, Call, Participant, ProjectId, Refusal, Stream};
use banda_look::OneFile as _;
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::Duration;
use tokio::sync::{mpsc, watch};

/// The id of the first machine's tab: far above any the window gives its
/// own, which are its pages' and count up from 1, so no id names both.
const FIRST_TAB: u32 = 100_001;

/// The id of the next watch of a tab: none is given twice while the
/// engine runs, so an ack that comes late names no other watch.
static WATCHES: AtomicU32 = AtomicU32::new(1);

/// Where a tab a call names is.
pub(crate) enum Place {
    /// In the window, or nowhere: the window says which.
    Window,
    /// In the machine's Chromium, which this driver drives.
    Machine(Arc<Driver>),
}

/// What a call does in a machine's tab, which says what is checked first
/// and what a driver that ended may have done of it.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Work {
    /// Reads the page: on a site the Agent may use.
    Reads,
    /// Pictures the page: as a read, where the Person lets Agents take
    /// pictures.
    Pictures,
    /// Acts in the page: on a site the Agent may use.
    Acts,
    /// Takes the tab elsewhere, whatever its page: it reads nothing of it.
    Moves,
}

/// A machine's tab, as the engine keeps it.
struct Kept {
    /// The Project whose Agents opened it.
    project: ProjectId,
    /// The Agent that opened it, if one did: its tab, which closes as
    /// its Task leaves the machine (ADR 0150, decision 6).
    opened: Option<AgentId>,
    /// The Agent whose call came to it last: the one the Person stops.
    last: Option<AgentId>,
    /// The Agent the Person stopped there, until they let it drive again.
    stopped: Option<AgentId>,
    /// The Agent that handed it to the Person, and for what, until they
    /// hand it back.
    handed: Option<(AgentId, String)>,
    /// Each Agent that called on it, and whether the Person acted on it
    /// since that Agent's last snapshot, until the Agent hears so (ADR
    /// 0029, decision 5).
    touched: HashMap<AgentId, bool>,
}

impl Kept {
    fn of(project: ProjectId) -> Kept {
        Kept {
            project,
            opened: None,
            last: None,
            stopped: None,
            handed: None,
            touched: HashMap::new(),
        }
    }

    /// A call of `agent` comes to it.
    fn called(&mut self, agent: AgentId) {
        self.last = Some(agent);
        self.touched.entry(agent).or_insert(false);
    }
}

#[derive(Default)]
struct State {
    /// The driver, from its first start; one that ended stays until the
    /// next call sees it did.
    driver: Option<Arc<Driver>>,
    /// Each machine's tab. They go with their driver.
    tabs: HashMap<u32, Kept>,
    /// How far the ids went, from `FIRST_TAB`: the next driver counts on
    /// from there, so no id is given twice. Kept in `Tabs::counted` too,
    /// so an engine that starts again counts on as well (#2066): a Pane
    /// that kept an old tab's id never meets a new tab by it.
    given: u32,
}

/// The machine's tabs, which a watch reads the waits of
/// (`watching.rs`), and which those who follow a Project's tabs list
/// (`following.rs`).
#[derive(Default)]
pub(crate) struct Tabs {
    state: Mutex<State>,
    /// Counts each wait that began or ended, for those who watch a tab.
    changed: watch::Sender<u64>,
    /// Counts each time a list of the tabs may say another thing than
    /// before, for those who follow them: a tab kept or let go, an
    /// Agent's call that came to one, a wait that began or ended, the
    /// driver starting or ending, and what the driver says changed.
    listed: watch::Sender<u64>,
    /// The file that keeps how far the ids went, across the engine's
    /// runs: none in a test that keeps nothing.
    counted: Option<PathBuf>,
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
    fn state(&self) -> MutexGuard<'_, State> {
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        if state.driver.as_ref().is_some_and(|driver| driver.ended()) {
            state.driver = None;
            state.tabs.clear();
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
    fn relisted(&self) {
        self.listed.send_modify(|changes| *changes += 1);
    }

    /// Changes what is kept of `tab`, when it is a machine's still, and
    /// tells its watchers when a wait may have changed, and those who
    /// follow the tabs when a wait or the Agent that called last may have.
    fn change<T>(&self, tab: u32, waits: bool, change: impl FnOnce(&mut Kept) -> T) -> Option<T> {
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

    /// Keeps `tabs` as machine's tabs of `project`.
    fn keep(&self, project: ProjectId, tabs: impl IntoIterator<Item = u32>) {
        let mut new = false;
        {
            let mut state = self.state();
            // Only of a driver that runs: one that ended took them with it.
            if state.driver.is_none() {
                return;
            }
            let was = state.given;
            for tab in tabs {
                state.tabs.entry(tab).or_insert_with(|| {
                    new = true;
                    Kept::of(project)
                });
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
    fn forget(&self, tab: u32) {
        if self.state().tabs.remove(&tab).is_some() {
            self.relisted();
        }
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
        let Some(driver) = self.state().driver.clone() else {
            return Ok(Vec::new());
        };
        let params = json!({ "profile": profile.to_string_lossy() });
        let listed: Vec<Listed> = decoded(driver.ask("tabs", params, LISTING, false).await?)?;
        self.keep(project, listed.iter().map(|tab| tab.id));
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
                    watching::asked_for(asks, seen.driving.as_ref(), &seen.url).unzip();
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

/// The machine's tabs, and what runs them.
#[derive(Default)]
pub(crate) struct Machine {
    pub chromium: Option<Arc<Chromium>>,
    /// The Node the driver runs on, and the folders it may be in.
    pub node: Option<Node>,
    pub folders: Vec<PathBuf>,
    /// The folder of the machine's `browser.toml`.
    pub config: Option<PathBuf>,
    /// What writes a key of that file, for the Person's Always and Deny.
    pub write: Option<Write>,
    /// What this machine is called, as a Question says where it asks.
    pub named: Option<watch::Receiver<banda_kernel::Named>>,
    /// What the Person said of each site and of the setup, and what they
    /// are still asked.
    pub asks: Arc<Asks>,
    /// The Chromium's setup, from the first that asks for it.
    setups: OnceLock<Option<Arc<Setups>>>,
    tabs: Arc<Tabs>,
    /// Held while the driver starts: one starts at a time.
    starting: tokio::sync::Mutex<()>,
}

/// A tab no call may name: one there is not, or one of another Project,
/// in the window's words for it (`noTab`).
pub(crate) fn no_tab(tab: u32) -> Refusal {
    Refusal::not_found(format!("There is no tab {tab}: browser_tabs lists them."))
}

/// A window's tab, named where only a machine's is meant: `does` says
/// what is done with it in the window.
fn in_window(tab: u32, does: &str) -> Refusal {
    Refusal::conflict(format!("Tab {tab} is in the window: {does}."))
}

fn not_carried() -> Refusal {
    Refusal::app_unavailable("This Banda does not carry its browser for Agents yet.")
}

/// Says in `params` who asks, as the driver hears it: by its id, and
/// whether it is an Agent, whose steps a tab's watchers see.
fn named(params: &mut Value, by: Participant) {
    match by {
        Participant::Person(id) => params["by"] = json!(id.to_string()),
        Participant::Agent(id) => {
            params["by"] = json!(id.to_string());
            params["agent"] = json!(true);
        }
    }
}

/// Where the machine's tabs of `call`'s Project keep their profile: one
/// per Project, under its data on this machine (ADR 0132, decision 4).
fn profile_of(call: &Call) -> PathBuf {
    call.project().data().join("browser").join("profile")
}

/// Where a machine's tab saves what it downloads: the Person's Downloads,
/// as the system names it, else the folder of that name in their home.
/// A machine with no home keeps them with the Project's profile.
fn downloads_of(call: &Call) -> PathBuf {
    dirs::download_dir()
        .or_else(|| Some(dirs::home_dir()?.join("Downloads")))
        .unwrap_or_else(|| call.project().data().join("browser").join("downloads"))
}

/// The tabs an answer names: the one it is about, and those it opened.
#[derive(Deserialize)]
struct Named {
    tab: Option<u32>,
    #[serde(default)]
    opened: Vec<Listed>,
}

/// A tab as the driver lists it.
#[derive(Deserialize)]
struct Listed {
    id: u32,
    #[serde(default)]
    url: String,
    #[serde(default)]
    title: String,
    /// The Agent whose call came to it last, and its step.
    #[serde(default)]
    driver: Option<Driving>,
}

/// Where a tab is, as the driver says it.
#[derive(Deserialize)]
struct Where {
    url: String,
}

impl Machine {
    /// The setup of this machine's Chromium; none where this Banda
    /// carries no browser for Agents.
    pub(crate) fn setups(&self) -> Option<Arc<Setups>> {
        let made = || {
            let chromium = self.chromium.clone()?;
            Some(Arc::new(Setups::of(chromium, self.named.clone())))
        };
        self.setups.get_or_init(made).clone()
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.tabs.state()
    }

    /// The machine's `browser.toml` as it is now, over Banda's defaults.
    fn settings(&self) -> settings::Browser {
        match &self.config {
            Some(config) => banda_look::file::resolved_at::<BrowserSettings>(
                &config.join(BrowserSettings::NAME),
            ),
            None => BrowserSettings::defaults().resolved(),
        }
    }

    /// Refuses `by` the browser's tools where the Person turned them off
    /// for Agents, and a picture where they did not turn pictures on, in
    /// the window's words for both.
    fn access(&self, by: Participant, picture: bool) -> Result<(), Refusal> {
        let settings = self.settings();
        if by.agent().is_some() && !settings.tools {
            return Err(Refusal::forbidden(
                "Banda's browser tools are disabled in Settings → Browser.",
            ));
        }
        if picture && !settings.screenshots {
            return Err(Refusal::forbidden(
                "Page screenshots are disabled. The Person can enable agents.screenshots in \
                 Settings → Browser.",
            ));
        }
        Ok(())
    }

    /// Refuses a read or an action of `call`'s Agent in the machine's tab
    /// `tab` on a site it may not use (ADR 0029, decision 7, B): one the
    /// Person denied, or one they have not said of yet, which its Thread
    /// then asks them (ADR 0132, decision 5). `browser.toml` says first,
    /// then what they answered this Agent since the engine started. The
    /// page is at `at`, or where the driver says the tab is now. Its own
    /// computer's pages never ask, and the Person is never asked.
    async fn gated(
        &self,
        driver: &Driver,
        call: &Call,
        tab: u32,
        at: Option<&str>,
    ) -> Result<(), Refusal> {
        let Some(agent) = call.participant().agent() else {
            return Ok(());
        };
        let url = match at {
            Some(url) => url.to_owned(),
            None => {
                let at: Where = self
                    .asked(driver, tab, "where", json!({ "tab": tab }), LISTING, false)
                    .await?;
                at.url
            }
        };
        let Some(at) = site::at(&url) else {
            return Ok(());
        };
        let site = &at.site;
        let rule = site::rule(&self.settings().sites, &at);
        match rule.or_else(|| self.asks.answered(agent, site)) {
            Some(SiteRule::Allow) => Ok(()),
            Some(SiteRule::Deny) => Err(Refusal::forbidden(format!(
                "The Person lets no Agent use {site}. Do not use it: carry on without it, or \
                 tell them why you need it."
            ))),
            None => {
                // A pass that names no Thread has none to ask in.
                let Some(thread) = call.thread() else {
                    return Err(Refusal::forbidden(format!(
                        "Tab {tab} is on {site}, which you may not use yet. Your Person allows \
                         it in Settings → Browser, or with `banda settings set browser.toml \
                         'agents.sites.\"{site}\"' allow`: tell them why you need it."
                    )));
                };
                let named = self.named.as_ref();
                (self.asks.ask(call, agent, thread, site, named)).await?;
                Err(Refusal::forbidden(format!(
                    "Tab {tab} is on {site}, which you may not use yet: Banda asked your \
                     Person in your Task. End your turn, and their message says what they chose."
                )))
            }
        }
    }

    /// Refuses a call of `call`'s Agent on the machine's tab `tab` where
    /// the Person stopped it, and every Agent's while the tab is handed to
    /// the Person, in the window's words (`drive.ts`, `waitRefused`).
    fn waiting(&self, call: &Call, tab: u32) -> Result<(), Refusal> {
        let Some(agent) = call.participant().agent() else {
            return Ok(());
        };
        let state = self.state();
        let Some(kept) = state.tabs.get(&tab) else {
            return Ok(());
        };
        if kept.stopped == Some(agent) {
            return Err(Refusal::forbidden(format!(
                "The Person stopped you on tab {tab}. Do not use it until they let you drive \
                 again: say where you stopped and end your turn, and they will tell you."
            )));
        }
        match &kept.handed {
            Some((by, why)) if *by == agent => Err(Refusal::forbidden(format!(
                "You handed tab {tab} to the Person: \"{why}\". Do not use it until they hand \
                 it back: end your turn, and their message says when."
            ))),
            Some(_) => Err(Refusal::forbidden(format!(
                "Tab {tab} is the Person's now, for a step of theirs. Do not use it until they \
                 hand it back."
            ))),
            None => Ok(()),
        }
    }

    /// Asks `driver` `method` of the machine's tab `tab`, and decodes its
    /// answer. A tab the driver has not is no machine's tab any more.
    async fn asked<T: DeserializeOwned>(
        &self,
        driver: &Driver,
        tab: u32,
        method: &str,
        params: Value,
        within: Duration,
        writes: bool,
    ) -> Result<T, Refusal> {
        let answer = driver.ask(method, params, within, writes).await;
        if matches!(&answer, Err(refused) if refused.code == banda_kernel::Code::NotFound) {
            self.tabs.forget(tab);
        }
        decoded(answer?)
    }

    /// Whether the machine's browser runs a page now, with nothing to
    /// fetch and nothing to ask the Person: its driver runs, or this Banda
    /// carries one with a Node to run it on and its Chromium is here and
    /// allowed. Nothing is started to tell.
    fn set_up(&self) -> bool {
        if self.state().driver.is_some() {
            return true;
        }
        let carried = self.node.is_some()
            && (self.folders.iter()).any(|folder| folder.join(PROGRAM).is_file());
        let here = (self.chromium.as_ref())
            .and_then(|chromium| chromium.stands().ok())
            .is_some_and(|stands| stands.fetched && stands.allowed != Some(false));
        carried && here
    }

    /// Asks the driver `what` of a Visual's page, `heights` or `lay_out`
    /// (ADR 0132, decision 7): it lays the page out in a Chromium with no
    /// profile. A `hint` is asked only where the machine's browser is set
    /// up, and starts nothing. Another ask starts the driver, and the
    /// fetch of its Chromium where it is not here, as a tab's does; where
    /// the system wants the Person's leave first, it is refused with the
    /// way to it, as it has no part in a Task to ask them in.
    pub(crate) async fn lay(
        &self,
        what: &str,
        params: Value,
        within: Duration,
        hint: bool,
    ) -> Result<Value, Refusal> {
        if hint && !self.set_up() {
            return Err(Refusal::app_unavailable(
                "Banda's browser for Agents is not set up on this machine.",
            ));
        }
        if self.chromium.as_ref().is_some_and(|it| it.unallowed()) {
            return Err(Refusal::app_unavailable(
                "Banda's browser for Agents is not set up on this machine, and it lays a \
                 Visual's page out. Open any page with browser_open: Banda then asks your \
                 Person to set it up. Or show the Visual unchecked.",
            ));
        }
        let driver = self.started(None).await?;
        driver.ask(what, params, within, false).await
    }

    /// The driver, started unless it runs: refused where this Banda
    /// carries none, or has no Node to run it on, and while the Chromium
    /// is not ready (`Chromium::ready`). Where the system wants the
    /// Person's leave for it first, an Agent's Thread asks them to set it
    /// up, and a pass that names none is refused with the command.
    async fn started(&self, call: Option<&Call>) -> Result<Arc<Driver>, Refusal> {
        let _one = self.starting.lock().await;
        if let Some(driver) = self.state().driver.clone() {
            return Ok(driver);
        }
        let node = self.node.as_ref().ok_or_else(not_carried)?;
        let program = (self.folders.iter())
            .map(|folder| folder.join(PROGRAM))
            .find(|program| program.is_file())
            .ok_or_else(not_carried)?;
        let chromium = self.chromium.as_ref().ok_or_else(not_carried)?;
        if chromium.unallowed()
            && let Some(call) = call
            && call.participant().agent().is_some()
            && let (Some(thread), Some(setups)) = (call.thread(), self.setups())
        {
            return Err(self.asks.ask_setup(call, thread, &setups).await?);
        }
        let chromium = chromium.ready()?;
        let first = FIRST_TAB.saturating_add(self.tabs.state().given);
        let changed = self.tabs.listed.clone();
        let driver = Driver::start(node, &program, &chromium, first, changed).map_err(|error| {
            Refusal::app_unavailable(format!(
                "Banda's browser for Agents did not start: {error}."
            ))
        })?;
        let driver = Arc::new(driver);
        self.state().driver = Some(driver.clone());
        self.tabs.relisted();
        Ok(driver)
    }

    /// Keeps the count of the tabs' ids in `counted`, while it is built,
    /// and counts on from what it says. A count there that cannot be read
    /// is left as it is, and none is kept this run: one written over with
    /// a smaller one would give its ids again.
    pub(crate) fn count_in(&mut self, counted: PathBuf) {
        let tabs = Arc::get_mut(&mut self.tabs).expect("the browser is built before it is shared");
        let before = match std::fs::read_to_string(&counted) {
            Ok(said) => said
                .trim()
                .parse::<u32>()
                .map_err(|error| error.to_string()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(0),
            Err(error) => Err(error.to_string()),
        };
        match before {
            Ok(given) => {
                tabs.state
                    .get_mut()
                    .unwrap_or_else(PoisonError::into_inner)
                    .given = given;
                tabs.counted = Some(counted);
            }
            Err(error) => tracing::warn!(
                "the count of the machine's tabs in {} is not read: {error}",
                counted.display()
            ),
        }
    }

    /// Where the tab `tab` is for `call`. A machine's tab of another
    /// Project is refused as one there is not (ADR 0083, decision 4), and
    /// so is a tab that is no machine's while no window is open, which
    /// has none.
    pub(crate) fn place(&self, call: &Call, tab: u32) -> Result<Place, Refusal> {
        let state = self.state();
        match (state.tabs.get(&tab), &state.driver) {
            (Some(kept), Some(driver)) if kept.project == call.project().id() => {
                Ok(Place::Machine(driver.clone()))
            }
            (Some(_), _) => Err(no_tab(tab)),
            (None, _) if call.project().window_open() => Ok(Place::Window),
            (None, _) => Err(no_tab(tab)),
        }
    }

    /// A new machine's tab for `call`, as `open` says: in its Project's
    /// profile, whose downloads go to the machine's Downloads.
    pub(crate) async fn open<T: DeserializeOwned>(
        &self,
        call: &Call,
        open: &crate::Open,
        within: Duration,
    ) -> Result<T, Refusal> {
        let by = call.participant();
        self.access(by, false)?;
        let driver = self.started(Some(call)).await?;
        let mut params = json!({
            "profile": profile_of(call).to_string_lossy(),
            "downloads": downloads_of(call).to_string_lossy(),
        });
        named(&mut params, by);
        if let Some(url) = &open.url {
            params["url"] = json!(url);
        }
        let answer = driver.ask("open", params, within, true).await?;
        self.keep_named(call, &answer);
        if let (Some(agent), Ok(Named { tab: Some(tab), .. })) =
            (by.agent(), Named::deserialize(&answer))
        {
            self.tabs.change(tab, false, |kept| {
                kept.opened.get_or_insert(agent);
                kept.called(agent);
            });
        }
        decoded(answer)
    }

    /// Keeps the tabs `answer` names as machine's tabs of `call`'s
    /// Project: a page opens its tabs in its own profile.
    fn keep_named(&self, call: &Call, answer: &Value) {
        if let Ok(named) = Named::deserialize(answer) {
            let opened = named.opened.iter().map(|tab| tab.id);
            (self.tabs).keep(call.project().id(), named.tab.into_iter().chain(opened));
        }
    }

    /// Asks `driver` `what` of the machine's tab `tab` for `call`, once
    /// what the window checks for a tab of its own is checked here.
    #[expect(clippy::too_many_arguments)]
    pub(crate) async fn in_tab<T: DeserializeOwned>(
        &self,
        driver: &Driver,
        call: &Call,
        tab: u32,
        what: &str,
        params: Value,
        within: Duration,
        work: Work,
    ) -> Result<T, Refusal> {
        let by = call.participant();
        let picture = work == Work::Pictures;
        self.access(by, picture)?;
        // Heard from before the check, so that no wait is missed.
        let mut waits = self.tabs.changes();
        self.waiting(call, tab)?;
        if work != Work::Moves {
            self.gated(driver, call, tab, None).await?;
        }
        let mut params = params;
        named(&mut params, by);
        let writes = matches!(work, Work::Acts | Work::Moves);
        if let Some(agent) = by.agent() {
            self.tabs.change(tab, false, |kept| kept.called(agent));
        }
        let asked = self.asked(driver, tab, what, params, within, writes);
        tokio::pin!(asked);
        // A wait that begins while the call runs cuts it at once, as the
        // window cuts its own: a wait for a text or a slow load does not
        // keep the tab from the Person who stopped it. What the driver
        // began, it ends by itself, and its answer is let go.
        let mut answer: Value = loop {
            tokio::select! {
                answer = &mut asked => break answer?,
                Ok(()) = waits.changed() => self.waiting(call, tab)?,
            }
        };
        match by.agent() {
            // Whether the Person acted since its last snapshot: said
            // once, and a snapshot is new.
            Some(agent) => {
                let said = answer.get("touched").is_some();
                let touched = self.tabs.change(tab, false, |kept| {
                    kept.touched.insert(agent, false).unwrap_or(false)
                });
                if said {
                    answer["touched"] = json!(touched.unwrap_or(false));
                }
            }
            // The Person's own call that changes the page touches it.
            None if writes => self.touched(tab),
            None => {}
        }
        if picture {
            // No picture leaves once the Person took their yes back, or
            // of a site the page went to meanwhile.
            self.access(by, true)?;
            let at = answer.get("url").and_then(Value::as_str);
            self.gated(driver, call, tab, Some(at.unwrap_or_default()))
                .await?;
        }
        self.keep_named(call, &answer);
        decoded(answer)
    }

    /// The machine's tabs of `call`'s Project, as the driver lists its
    /// profile's. None while no driver runs: it starts for no list. The
    /// Person's list says who drives each and who waits there; an Agent's
    /// does not.
    pub(crate) async fn tabs(&self, call: &Call) -> Result<Vec<SeenTab>, Refusal> {
        let by = call.participant();
        self.access(by, false)?;
        let asks = by.agent().is_none().then_some(&*self.asks);
        let (project, profile) = (call.project().id(), profile_of(call));
        self.tabs.list(project, &profile, asks).await
    }

    /// The machine's tabs of `call`'s Project as they change, for the
    /// Person's Pane (`following.rs`). An Agent follows none: it lists
    /// them.
    pub(crate) fn following(&self, call: &Call) -> Result<Stream, Refusal> {
        if call.participant().agent().is_some() {
            return Err(Refusal::forbidden(
                "Only your Person follows a Project's tabs. browser_tabs lists them for you.",
            ));
        }
        let (hears, stream) = mpsc::channel(1);
        let (project, profile) = (call.project().id(), profile_of(call));
        let (tabs, asks) = (self.tabs.clone(), self.asks.clone());
        tokio::spawn(following::follow(project, profile, tabs, asks, hears));
        Ok(stream)
    }

    /// The driver of the machine's tab `tab`, for what only the Person
    /// does there: an Agent is refused with `agents`, and a window's tab
    /// with what `windows` says of it.
    fn persons(
        &self,
        call: &Call,
        tab: u32,
        agents: &str,
        windows: &str,
    ) -> Result<Arc<Driver>, Refusal> {
        if call.participant().agent().is_some() {
            return Err(Refusal::forbidden(agents));
        }
        match self.place(call, tab)? {
            Place::Machine(driver) => Ok(driver),
            Place::Window if tab < FIRST_TAB => Err(in_window(tab, windows)),
            Place::Window => Err(no_tab(tab)),
        }
    }

    /// The driver of the machine's tab `tab`, for the Person who watches
    /// it. An Agent watches none; a window's tab shows itself.
    fn watcher(&self, call: &Call, tab: u32) -> Result<Arc<Driver>, Refusal> {
        self.persons(
            call,
            tab,
            "Only your Person watches a tab. browser_screenshot shows you its page.",
            "it shows itself",
        )
    }

    /// The driver of the machine's tab `tab`, for the Person who acts in
    /// it, or says who else may. No Agent does either; in a window's tab
    /// the Person does both in the window.
    fn actor(&self, call: &Call, tab: u32) -> Result<Arc<Driver>, Refusal> {
        self.persons(
            call,
            tab,
            "Only your Person acts in a tab from their Pane. browser_act acts in it for you.",
            "your Person acts in it there",
        )
    }

    /// The Person acted on `tab`: each Agent that called on it hears so
    /// in its next answer.
    fn touched(&self, tab: u32) {
        self.tabs.change(tab, false, |kept| {
            kept.touched
                .values_mut()
                .for_each(|touched| *touched = true);
        });
    }

    /// The Person's acts in the machine's tab `acts` names, which the
    /// driver does in order, laying the page out for their watch first:
    /// no switch of `browser.toml` and no site's rule is asked, which are
    /// for Agents.
    pub(crate) async fn input(&self, call: &Call, acts: &Acts) -> Result<(), Refusal> {
        let driver = self.actor(call, acts.tab)?;
        if acts.inputs.is_empty() {
            return Ok(());
        }
        let params = serde_json::to_value(acts).map_err(|_| Refusal::internal())?;
        let () = self
            .asked(&driver, acts.tab, "input", params, LISTING, true)
            .await?;
        if acts.inputs.iter().any(crate::acting::Input::touches) {
            self.touched(acts.tab);
        }
        Ok(())
    }

    /// The Person stops the Agent that drives the machine's tab `tab`,
    /// the one whose call came to it last, or lets the one they stopped
    /// drive again. With none to stop, nothing changes.
    pub(crate) fn stop(&self, call: &Call, tab: u32, stopped: bool) -> Result<(), Refusal> {
        self.actor(call, tab)?;
        self.tabs.change(tab, true, |kept| {
            kept.stopped = if stopped { kept.last } else { None };
        });
        Ok(())
    }

    /// An Agent hands the machine's tab `tab` to the Person, for `why`:
    /// no Agent uses it until they hand it back.
    pub(crate) fn handoff(&self, call: &Call, tab: u32, why: &str) -> Result<(), Refusal> {
        let by = call.participant();
        self.access(by, false)?;
        // An Agent that waits there already hands nothing over.
        self.waiting(call, tab)?;
        let Some(agent) = by.agent() else {
            return Err(Refusal::conflict("Only an Agent hands a tab over."));
        };
        let handed = self.tabs.change(tab, true, |kept| {
            kept.called(agent);
            kept.handed = Some((agent, why.to_owned()));
        });
        handed.ok_or_else(|| no_tab(tab))
    }

    /// The Person hands the machine's tab `tab` back: by which Agent it
    /// was handed over, and for what, for their Pane to tell that Agent.
    pub(crate) fn hand_back(&self, call: &Call, tab: u32) -> Result<Handed, Refusal> {
        self.actor(call, tab)?;
        let handed = self.tabs.change(tab, true, |kept| kept.handed.take());
        let (agent, why) = handed
            .flatten()
            .ok_or_else(|| Refusal::conflict(format!("Tab {tab} is not handed over.")))?;
        Ok(Handed {
            agent: agent.to_string(),
            why,
        })
    }

    /// Closes the machine's tab `tab` for everyone: its watches end. An
    /// Agent closes its Project's, where the browser's tools are on and
    /// it does not wait for the Person there; a window's tab is the
    /// Person's to close in the window.
    pub(crate) async fn close(&self, call: &Call, tab: u32) -> Result<(), Refusal> {
        let driver = match self.place(call, tab)? {
            Place::Machine(driver) => driver,
            Place::Window if tab < FIRST_TAB => {
                return Err(in_window(tab, "your Person closes it there"));
            }
            Place::Window => return Err(no_tab(tab)),
        };
        self.access(call.participant(), false)?;
        self.waiting(call, tab)?;
        let params = json!({ "tab": tab });
        let () = self
            .asked(&driver, tab, "close", params, LISTING, true)
            .await?;
        self.tabs.forget(tab);
        Ok(())
    }

    /// Closes the machine's tabs `agent` opened in `call`'s Project, as
    /// its Task left this machine: that browser is this machine's, and
    /// its Agent works on another now (ADR 0150, decision 6). One it
    /// handed to the Person stays, theirs until they close it. It answers
    /// how many closed; a browser that does not run has none.
    pub(crate) async fn left(&self, call: &Call, agent: AgentId) -> u32 {
        let (driver, tabs) = {
            let state = self.tabs.state();
            let Some(driver) = state.driver.clone() else {
                return 0;
            };
            let project = call.project().id();
            let its = state.tabs.iter().filter(|(_, kept)| {
                kept.project == project && kept.opened == Some(agent) && kept.handed.is_none()
            });
            let mut tabs: Vec<u32> = its.map(|(tab, _)| *tab).collect();
            tabs.sort_unstable();
            (driver, tabs)
        };
        let mut closed = 0;
        for tab in tabs {
            let params = json!({ "tab": tab });
            match self
                .asked::<()>(&driver, tab, "close", params, LISTING, true)
                .await
            {
                Ok(()) => {
                    self.tabs.forget(tab);
                    closed += 1;
                }
                Err(refusal) => tracing::warn!(%refusal, tab, "a tab of a Task that left stays"),
            }
        }
        closed
    }

    /// What the machine's tab `watch` names shows from now on, for the
    /// Person's Pane: no switch of `browser.toml` and no site's rule is
    /// asked, which are for Agents.
    pub(crate) async fn watch(&self, call: &Call, watch: &Watch) -> Result<Stream, Refusal> {
        let sizes = [watch.width, watch.height, watch.scale];
        if !sizes.iter().all(|size| size.is_finite() && *size > 0.0) {
            return Err(Refusal::invalid(
                "A watch names its Pane's width and height, in CSS pixels, and its screen's scale.",
            ));
        }
        let tab = watch.tab;
        let driver = self.watcher(call, tab)?;
        let id = WATCHES.fetch_add(1, Ordering::Relaxed);
        let told = driver.watch(id).ok_or_else(|| no_tab(tab))?;
        let mut params = serde_json::to_value(watch).map_err(|_| Refusal::internal())?;
        params["watch"] = json!(id);
        let (hears, stream) = mpsc::channel(1);
        let (asks, tabs) = (self.asks.clone(), self.tabs.clone());
        // In a task of its own: a call dropped while the driver begins
        // still has its watch followed, and so stopped.
        let began = tokio::spawn(async move {
            match driver.ask("watch", params, READING, false).await {
                Ok(_) => {
                    let follow = watching::follow(id, tab, told, driver, asks, tabs, hears);
                    tokio::spawn(follow);
                    Ok(())
                }
                Err(refused) => {
                    driver.unwatch(id);
                    Err(refused)
                }
            }
        });
        let began = began.await.map_err(|_| Refusal::internal())?;
        if matches!(&began, Err(refused) if refused.code == banda_kernel::Code::NotFound) {
            self.tabs.forget(tab);
        }
        began.map(|()| stream)
    }

    /// The Person's Pane drew a frame of its watch: its next may come.
    pub(crate) async fn watched(&self, call: &Call, seen: &Seen) -> Result<(), Refusal> {
        let driver = self.watcher(call, seen.tab)?;
        let params = serde_json::to_value(seen).map_err(|_| Refusal::internal())?;
        driver.ask("watched", params, LISTING, false).await?;
        Ok(())
    }
}

/// The driver's answer as a `T`; one that is none is refused, as the
/// window's is.
fn decoded<T: DeserializeOwned>(answer: Value) -> Result<T, Refusal> {
    serde_json::from_value(answer)
        .map_err(|e| Refusal::invalid(format!("Banda's browser answered amiss: {e}.")))
}
