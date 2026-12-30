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

use crate::acting::{Acts, Handed, Input};
use crate::asks::{Asks, Load, Write};
use crate::chromium::Chromium;
use crate::driver::{Driver, PROGRAM};
use crate::given::{TakeFiles, unheld};
use crate::setup::Setups;
use crate::watching::{self, Driving, Seen, Watch};
use crate::{Following, LISTING, MOVING, READING, SeenTab, following, readers};
use banda_kernel::{AgentId, Call, Can, Code, ModuleProject, Participant, Refusal, Stream};
use banda_system::host::Node;
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, MutexGuard, OnceLock, PoisonError};
use std::time::Duration;
use tokio::sync::{mpsc, watch};

mod gate;
mod life;
mod tabs;

pub(crate) use life::{ENDS, PANES};
use tabs::{Kept, State};
pub(crate) use tabs::{Tabs, Waits};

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
    pub(crate) tabs: Arc<Tabs>,
    /// The tabs a Pane or a watch holds, which do not close idle.
    held: Arc<life::Held>,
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
    params["by"] = json!(by.id());
    // A machine is no Person: it is held as an Agent is (ADR 0182).
    if !matches!(by, Participant::Person(_)) {
        params["agent"] = json!(true);
    }
}

/// Where the machine's tabs of `call`'s Project keep their profile: one
/// per Project, under its data on this machine (ADR 0132, decision 4).
fn profile_of(project: &ModuleProject) -> PathBuf {
    project.data().join("browser").join("profile")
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
    /// Whether the Agent that drives it is in it now: its own call came
    /// here last of the machine's tabs (#4257).
    #[serde(default)]
    here: bool,
    /// Its page's icon, as a `data:` image (#4343).
    #[serde(default)]
    icon: Option<String>,
}

/// Where a tab is, as the driver or the window says it.
#[derive(Deserialize)]
pub(super) struct Where {
    pub url: String,
    /// Why its page shows nothing, where a move's load failed.
    #[serde(default)]
    pub failed: Option<String>,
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

    /// Asks `driver` `method` of the machine's tab `tab`, and decodes its
    /// answer. A question that waits in `project` on a tab the driver has
    /// not is taken back; that it is no machine's tab, the driver says.
    #[expect(clippy::too_many_arguments)]
    async fn asked<T: DeserializeOwned>(
        &self,
        project: Option<&ModuleProject>,
        driver: &Driver,
        tab: u32,
        method: &str,
        params: Value,
        within: Duration,
        writes: bool,
    ) -> Result<T, Refusal> {
        let answer = driver.ask(method, params, within, writes).await;
        if matches!(&answer, Err(refused) if refused.code == banda_kernel::Code::NotFound)
            && let Some(project) = project
        {
            self.asks.closed(project, tab).await;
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
    /// profile. Heights are only a hint. A preview asks for setup in its
    /// Task as a tab does.
    pub(crate) async fn lay(
        &self,
        what: &str,
        params: Value,
        within: Duration,
        call: Option<Call>,
    ) -> Result<Value, Refusal> {
        if what == "heights" && !self.set_up() {
            return Err(Refusal::app_unavailable(
                "Banda's browser for Agents is not set up on this machine.",
            ));
        }
        let driver = match self.started(call.as_ref()).await {
            // Only a fetch returns Conflict here. Wait outside the
            // driver's start lock so other calls can see its progress.
            Err(why) if what == "lay_out" && why.code == Code::Conflict => {
                let chromium = self.chromium.as_ref().ok_or_else(not_carried)?;
                chromium.wait_for_fetch(Duration::from_secs(5)).await?;
                self.started(call.as_ref()).await?
            }
            result => result?,
        };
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
        let lists = chromium.lists();
        let chromium = chromium.ready()?;
        let (first, keeps) = self.tabs.begin();
        let start = Driver::start(node, &program, &chromium, lists.as_deref(), first, keeps);
        let driver = start.map_err(|error| {
            Refusal::app_unavailable(format!(
                "Banda's browser for Agents did not start: {error}."
            ))
        })?;
        let driver = Arc::new(driver);
        {
            let mut state = self.state();
            state.driver = Some(driver.clone());
            state.tabbed = false;
        }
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
            (None, _)
                if call
                    .project()
                    .window_open(Can::Browser, Some(&call.participant())) =>
            {
                Ok(Place::Window)
            }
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
        // An Agent's address on a site it may not use yet loads nothing
        // until the Person allows it: the tab opens blank and waits.
        let unsaid = match (by.agent(), &open.url) {
            (Some(agent), Some(url)) => self
                .unsaid(agent, url, false)?
                .map(|site| (agent, site, url)),
            _ => None,
        };
        let driver = self.started(Some(call)).await?;
        let mut params = json!({
            "profile": profile_of(call.project()).to_string_lossy(),
            "downloads": downloads_of(call).to_string_lossy(),
            "project": call.project().id().to_string(),
            "blocker": self.settings().agents_blocker,
        });
        named(&mut params, by);
        if let (Some(url), None) = (&open.url, &unsaid) {
            params["url"] = json!(url);
        }
        let answer = driver.ask("open", params, within, true).await?;
        let opened = self.own_named(call, &answer, true);
        let tab = opened.ok_or_else(Refusal::internal)?;
        if let Some(agent) = by.agent() {
            self.tabs.change(tab, false, |kept| kept.called(agent));
        }
        if let Some((agent, site, url)) = unsaid {
            let stays = "opened with nothing in it";
            let load = Load {
                url: url.clone(),
                from: None,
            };
            let asked = self.ask_ahead(call, (agent, &site), (tab, load), stays);
            let mut answer = answer;
            answer["asked"] = json!(asked.await?);
            return decoded(answer);
        }
        // A redirect may have taken it to a site the Person denied.
        let done = format!("Opened tab {tab}.");
        let work = (Work::Moves, Some(done.as_str()));
        self.landed(call, (tab, false), work, answer).await
    }

    /// Answers the tab `answer` names, and says whose the tabs it opened
    /// are, which the driver said it keeps before it answered: one a page
    /// of an Agent's call opened is that Agent's, and its Task's, as the
    /// tab it opened from is, and closes with them. The tab named is
    /// theirs only where the call `opens` it.
    fn own_named(&self, call: &Call, answer: &Value, opens: bool) -> Option<u32> {
        let named = Named::deserialize(answer).ok()?;
        if let Some(agent) = call.participant().agent() {
            let opened = named.opened.iter().map(|tab| tab.id);
            let tabs = named.tab.filter(|_| opens).into_iter().chain(opened);
            self.tabs.own((agent, call.thread()), tabs);
        }
        named.tab
    }

    /// Refuses `work` of `call` in the machine's tab `tab` where its
    /// caller may not do it now: the tools are off, the tab is the
    /// Person's for a while, or its site is not allowed. Answers the host
    /// it checked the site of, where it checked one.
    pub(crate) async fn may(
        &self,
        driver: &Driver,
        call: &Call,
        tab: u32,
        work: Work,
    ) -> Result<Option<String>, Refusal> {
        self.access(call.participant(), work == Work::Pictures)?;
        self.waiting(call, tab)?;
        if work != Work::Moves
            && let Some(agent) = call.participant().agent()
        {
            return self.gated(driver, call, (agent, tab)).await.map(Some);
        }
        Ok(None)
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
        let checked = self.may(driver, call, tab, work).await?;
        // An Agent's address on a site it may not use yet loads nothing
        // until the Person allows it; back, forward and reload ask as a
        // read does, once the page is there.
        if let (Work::Moves, Some(agent)) = (work, by.agent())
            && let Some((site, load)) = self.ahead(agent, &params, None)?
        {
            return self.stays(call, (agent, &site), tab, load).await;
        }
        let answer = self.let_in(driver, call, tab, what, (params, checked), within, work);
        match answer.await {
            Ok(answer) => self.landed(call, (tab, false), (work, None), answer).await,
            Err(refused) => Err(self.unlanded(driver, call, (tab, work), refused).await),
        }
    }

    /// [`Machine::in_tab`], once `call` was let in there, on a site whose
    /// host was `checked`: from here the driver may do it, whatever comes
    /// back. An action is done only while the page is at that host, as in
    /// the window (#5737). Where it ended is its caller's to look at
    /// ([`Machine::landed`], [`Machine::unlanded`]).
    #[expect(clippy::too_many_arguments)]
    pub(crate) async fn let_in(
        &self,
        driver: &Driver,
        call: &Call,
        tab: u32,
        what: &str,
        (mut params, checked): (Value, Option<String>),
        within: Duration,
        work: Work,
    ) -> Result<Value, Refusal> {
        let by = call.participant();
        // Looked at once at first, as one may have begun since the check.
        let mut waits = self.tabs.changes();
        waits.mark_changed();
        named(&mut params, by);
        // A read says where it was read, which is looked at then.
        if let (Work::Acts, Some(host)) = (work, checked) {
            params["checked"] = host.into();
        }
        let writes = matches!(work, Work::Acts | Work::Moves);
        if let Some(agent) = by.agent() {
            self.tabs.change(tab, false, |kept| kept.called(agent));
        }
        let asked = self.asked(
            Some(call.project()),
            driver,
            tab,
            what,
            params,
            within,
            writes,
        );
        let mut asked = Box::pin(asked);
        // A wait that begins while the call runs ends it at once, as the
        // window ends its own: a wait for a text or a slow load does not
        // keep the tab from the Person who stopped it. The call let go
        // of is cancelled in the driver, which ends what it began, so the
        // tab's turn goes on and no click follows (#2023).
        let answer: Value = loop {
            tokio::select! {
                answer = &mut asked => break answer?,
                Ok(()) = waits.changed() => self.waiting(call, tab)?,
            }
        };
        // A tab its caller moved has no load to wait on any more.
        if work == Work::Moves {
            self.asks.moved(tab);
        }
        match by.agent() {
            // The Person's own call that changes the page touches it.
            None if writes => self.touched(tab),
            _ => {}
        }
        self.own_named(call, &answer, false);
        if work == Work::Pictures {
            // No picture leaves once the Person took their yes back.
            self.access(by, true)?;
        }
        Ok(answer)
    }

    /// The machine's tabs of `call`'s Project, as the driver lists its
    /// profile's. None while no driver runs: it starts for no list. The
    /// Person's list says who drives each and who waits there; an Agent's
    /// does not.
    pub(crate) async fn tabs(&self, call: &Call) -> Result<Vec<SeenTab>, Refusal> {
        let by = call.participant();
        self.access(by, false)?;
        let asks = by.agent().is_none().then_some(&*self.asks);
        let tabs = self.tabs.list(&profile_of(call.project()), asks).await?;
        Ok(readers::shown(call, tabs).await)
    }

    /// The machine's tabs of `call`'s Project as they change, for the
    /// Person's Pane (`following.rs`).
    pub(crate) fn following(&self, call: Call, how: Following) -> Result<Stream, Refusal> {
        if call.participant().agent().is_some() {
            return Err(Refusal::forbidden(
                "Only your Person follows a Project's tabs. browser_tabs lists them for you.",
            ));
        }
        let profile = profile_of(call.project());
        let tabs = self.tabs.clone();
        Ok(following::start(
            call,
            profile,
            tabs,
            self.asks.clone(),
            how,
        ))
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
        self.driver_of(call, tab, windows)
    }

    /// The driver of the machine's tab `tab`: a window's is refused with
    /// what `windows` says of it, and one there is not as such.
    pub(crate) fn driver_of(
        &self,
        call: &Call,
        tab: u32,
        windows: &str,
    ) -> Result<Arc<Driver>, Refusal> {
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
    pub(crate) fn actor(&self, call: &Call, tab: u32) -> Result<Arc<Driver>, Refusal> {
        self.persons(
            call,
            tab,
            "Only your Person acts in a tab from their Pane. browser_act acts in it for you.",
            "your Person acts in it there",
        )
    }

    /// Says in `answer` whether the Person acted on `tab` since `agent`'s
    /// last snapshot, once it may hear the answer: said once, and a
    /// snapshot is new.
    fn say_touched(&self, agent: AgentId, tab: u32, answer: &mut Value) {
        let touched = self.tabs.change(tab, false, |kept| {
            kept.touched.insert(agent, false).unwrap_or(false)
        });
        if let Some(said) = answer.get_mut("touched") {
            *said = json!(touched.unwrap_or(false));
        }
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
    pub(crate) async fn input(&self, call: &Call, mut acts: Acts) -> Result<(), Refusal> {
        let driver = self.actor(call, acts.tab)?;
        if acts.inputs.is_empty() {
            return Ok(());
        }
        let (tab, given) = (acts.tab, acts.given());
        let chooser = matches!(acts.inputs.as_slice(), [Input::Files { .. }]);
        self.tabs.files.offer(tab, &given);
        // An input refused before a page held its files offers them no
        // more: the engine's refusal, or the driver's of a chooser answered
        // alone, which comes before it sets them. Such a chooser gives them
        // back (#4214). A field gone after, or a paste or a drop the page
        // may read after it refused, keeps them offered, until the tab
        // closes.
        let back = |refused: &Refusal, sent: bool| {
            let before = !sent || (chooser && unheld(refused));
            if !before {
                return;
            }
            self.tabs.files.unoffer(tab, &given);
            if chooser {
                _ = self.take_files(
                    call,
                    TakeFiles {
                        tab,
                        jobs: given.clone(),
                    },
                );
            }
        };
        let params = (acts.reach(call, &self.tabs.files))
            .and_then(|()| serde_json::to_value(&acts).map_err(|_| Refusal::internal()))
            .inspect_err(|refused| back(refused, false))?;
        let project = Some(call.project());
        // Its answer is not read, so none is taken for a refusal.
        let asked = self.asked::<Value>(project, &driver, tab, "input", params, LISTING, true);
        asked.await.inspect_err(|refused| back(refused, true))?;
        if acts.inputs.iter().any(Input::touches) {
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
        let driver = self.driver_of(call, tab, "your Person closes it there")?;
        self.access(call.participant(), false)?;
        self.waiting(call, tab)?;
        let params = json!({ "tab": tab });
        let () = self
            .asked(
                Some(call.project()),
                &driver,
                tab,
                "close",
                params,
                LISTING,
                true,
            )
            .await?;
        self.asks.closed(call.project(), tab).await;
        Ok(())
    }

    /// What the machine's tab `watch` names shows from now on, for the
    /// Person's Pane: no switch of `browser.toml` and no site's rule is
    /// asked, which are for Agents.
    pub(crate) async fn watch(&self, call: Call, watch: &Watch) -> Result<Stream, Refusal> {
        let sizes = [watch.width, watch.height, watch.scale];
        if !sizes.iter().all(|size| size.is_finite() && *size > 0.0) {
            return Err(Refusal::invalid(
                "A watch names its Pane's width and height, in CSS pixels, and its screen's scale.",
            ));
        }
        let tab = watch.tab;
        let driver = self.watcher(&call, tab)?;
        let looks = readers::watching(&call, &self.tabs, tab).await?;
        let id = WATCHES.fetch_add(1, Ordering::Relaxed);
        let told = driver.watch(id).ok_or_else(|| no_tab(tab))?;
        let mut params = serde_json::to_value(watch).map_err(|_| Refusal::internal())?;
        params["watch"] = json!(id);
        params["looks"] = json!(looks);
        let (hears, stream) = mpsc::channel(1);
        let (asks, tabs) = (self.asks.clone(), self.tabs.clone());
        let held = self.held.clone();
        let project = call.project().clone();
        // In a task of its own: a call dropped while the driver begins
        // still has its watch followed, and so stopped.
        let began = tokio::spawn(async move {
            match driver.ask("watch", params, READING, false).await {
                Ok(_) => {
                    let follow = watching::follow((id, tab), call, told, driver, asks, tabs, hears);
                    // The tab is held while one who works here watches it.
                    let watched = (!looks).then(|| held.watched(tab));
                    tokio::spawn(async move {
                        let _watched = watched;
                        follow.await;
                    });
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
            self.asks.closed(&project, tab).await;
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

/// The address a move's `params` go to: none for back, forward and reload.
fn going(params: &Value) -> Option<&str> {
    let to = params.get("to").and_then(Value::as_str);
    to.filter(|to| !matches!(*to, "back" | "forward" | "reload"))
}

/// The driver's answer as a `T`; one that is none is refused, as the
/// window's is.
fn decoded<T: DeserializeOwned>(answer: Value) -> Result<T, Refusal> {
    serde_json::from_value(answer)
        .map_err(|e| Refusal::invalid(format!("Banda's browser answered amiss: {e}.")))
}
