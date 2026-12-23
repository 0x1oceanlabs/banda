//! `banda status`: whether this machine's engine runs, since when, its
//! build, its Apps and their versions, and who works and who waits on
//! this machine, as one JSON line.
//! It starts nothing. `--follow` prints a line again on each change, the
//! current one first, for the bar outside the window: the menu bar on
//! macOS and Omarchy's shell plugin read it, so both show the same (ADR
//! 0086, decision 4).
//!
//! Who works and who waits are this machine's Threads alone, counted by
//! the agents module's rule (`banda_agents::counts`) over every Project
//! the window shows: what the engine lists of them, read again on each
//! fact that may change a count, and at rest not at all.
//!
//! With no engine, `--follow` says so and waits for one, looking each
//! second, and an engine that goes is said the same way: a widget then
//! shows no icon, and picks Banda up as it starts, with one process for
//! its whole life. It ends as its reader goes, or with `--with-parent` as
//! its stdin closes, as the window's children do.

use crate::client::{Client, Pass};
use crate::control::{ANSWERS_WITHIN, NOWHERE, answering};
use crate::places::{Places, Running, app_name};
use crate::run::{self, Before};
use crate::service::launchd::{Launchctl, Launchd};
use crate::{Failure, parent};
use banda_agents::counts::{self, AgentCounts, ProjectThreads};
use banda_agents::model::{ListedThread, ThreadList};
use banda_kernel::api::EngineFrame;
use banda_kernel::{
    App, Code, CommandId, EventFilter, Fence, Named, PROJECT_CHANGED, ProjectId, ProjectList,
    ProjectSummary, Refusal,
};
use banda_machines::Machine;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::io::Write;
use std::time::Duration;
use tokio::time::Instant;
use ts_rs::TS;

/// What `banda status` prints, one JSON object a line. Each field but
/// `running` is there only where it is known.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, rename = "EngineStatus")]
pub struct Status {
    /// Whether this machine's engine runs. With none, the line says only
    /// what this machine is.
    pub running: bool,
    /// The newest protocol it speaks.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub protocol: Option<u32>,
    /// The protocols it speaks, oldest and newest (ADR 0183, decision 1):
    /// a window that speaks one of them may open a session.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub protocols: Option<banda_kernel::devices::Protocols>,
    /// Its version, as `banda --version` says it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub version: Option<String>,
    /// Its build id (ADR 0086, decision 2).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub build: Option<String>,
    /// Which Banda it is; one this build does not know, as another
    /// machine's newer Banda may say, reads as none.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "banda_kernel::Channel::lenient"
    )]
    #[ts(optional)]
    pub channel: Option<banda_kernel::Channel>,
    /// Which Banda this is, as its app is called: `Banda`, `Banda Dev` or
    /// `Banda Local`, as `banda --version` says first (ADR 0141, decision
    /// 4). None under an Agent's pass or of another machine, where the
    /// line is what an engine said in its welcome, nor from a Banda older
    /// than this word.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub app: Option<String>,
    /// When it began to serve, in milliseconds since the epoch.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "number")]
    pub since: Option<i64>,
    /// Its process.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub pid: Option<u32>,
    /// The systemd user unit, or launchd job, it runs as.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub unit: Option<String>,
    /// Why it runs as the window's child, in plain words.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub child: Option<String>,
    /// The port of its door on 127.0.0.1, where a device comes in by its
    /// own key, and the host key it proves there (ADR 0124); none from an
    /// engine older than the door.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub door: Option<u16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub host_key: Option<String>,
    /// With no engine running: whether it stopped as it was asked to, by
    /// Quit Banda or `banda stop`, so that another machine's window
    /// starts it only when its Person says; none while one runs, and from
    /// a Banda older than this word.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub stopped: Option<bool>,
    /// Whether the fence around its Harnesses holds, as it said in its
    /// welcome (ADR 0083).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub fence: Option<Fence>,
    /// The system this machine runs; none of another machine's (`--host`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub system: Option<String>,
    /// This machine's own name and icon (ADR 0095).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub named: Option<Named>,
    /// Who works and who waits on this machine: none under an Agent's
    /// pass, nor while this program cannot read what the engine lists, as
    /// one of another build may say it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub agents: Option<AgentCounts>,
    /// Each App its engine runs, and each part of the platform, with its
    /// version and the major of the App API it is written to, as the
    /// engine said them in its welcome (ADR 0082, decision 14): none from
    /// an engine older than the list, nor with no engine.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(optional, as = "Option<Vec<App>>")]
    pub apps: Vec<App>,
}

/// One line, its fields in their order: `running` first.
impl std::fmt::Display for Status {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let line = serde_json::to_string(self).map_err(|_| std::fmt::Error)?;
        f.write_str(&line)
    }
}

/// `banda status`, or with `follow` `banda status --follow`, which with
/// `with_parent` ends as its stdin closes. Under an Agent's pass it says,
/// once, what the engine that gave the pass says: behind the fence the
/// file that names where an engine runs, and since when, is hidden, and
/// so may `machine.toml` be.
pub async fn status(places: &Places, follow: bool, with_parent: bool) -> Result<(), Failure> {
    // Another machine's is said as its engine says it, as under a pass.
    let pass = Pass::from_env()?.is_some() || crate::there::named().is_some();
    if follow && Pass::from_env()?.is_some() {
        return Err(Failure::Refused(Refusal::forbidden(
            "banda status --follow is for the Person's bar: under an Agent's pass, banda status \
             says it once.",
        )));
    }
    if follow {
        return follow_status(places, with_parent).await;
    }
    crate::say!("{}", status_line(places, pass).await?);
    Ok(())
}

/// What `banda status` says once, under an Agent's pass (`pass`) or not:
/// it says what this machine is too, for another machine's Test (ADR 0095,
/// decision 9): its own name and icon, as the engine said them in its
/// welcome, else as `machine.toml` says them over what Banda finds here,
/// and the system it runs, where it is this machine (no `--host`).
async fn status_line(places: &Places, pass: bool) -> Result<Status, Failure> {
    let (line, named) = if pass {
        // Another machine's is reached within the CLI's own bound there
        // (`there.rs`), and one not reached says why.
        let reached = match crate::there::named() {
            Some(_) => Some(Client::connect(places).await?),
            None => match tokio::time::timeout(ANSWERS_WITHIN, Client::connect(places)).await {
                Ok(Ok(client)) => Some(client),
                Ok(Err(refused @ Failure::Refused(_))) => return Err(refused),
                _ => None,
            },
        };
        match reached {
            Some(client) => {
                let line = Status {
                    running: true,
                    protocol: Some(banda_kernel::devices::PROTOCOLS.max),
                    ..Status::default()
                };
                (welcomed(line, &client), client.named().cloned())
            }
            None => (Status::default(), None),
        }
    } else {
        match answering(places).await {
            Ok((running, mut client)) => {
                let named = client.named().cloned();
                let mut line = welcomed(said(&running), &client);
                // An engine that broke off as it was read still runs, as
                // far as it said.
                let mut lists = Lists::new(client.machine());
                if lists.catch_up(&mut client).await.is_ok() {
                    line.agents = lists.counts(banda_kernel::now_ms(), holds(places));
                }
                (line, named)
            }
            Err(Failure::Refused(refusal)) if refusal.code == Code::Protocol => {
                (said(&places.running()?), None)
            }
            Err(refused @ Failure::Refused(_)) => return Err(refused),
            Err(_) => (
                Status {
                    stopped: Some(stopped_as_asked(places, || Launchctl.session())),
                    ..no_engine()
                },
                None,
            ),
        }
    };
    let named = match named {
        None if !pass => Some(named_here(places).await),
        named => named,
    };
    Ok(this_machine(line, system(), named))
}

/// Whether the engine that ran here last stopped as it was asked to. On a
/// Mac launchd stops its job as the Person logs out at the screen too:
/// with nobody logged in there (`session`), it was not the Person's stop,
/// and it starts again as they log in.
fn stopped_as_asked(places: &Places, session: impl Fn() -> bool) -> bool {
    matches!(run::before(places).0, Before::Left(_)) && (!cfg!(target_os = "macos") || session())
}

/// What `banda status` says with no engine of this Banda's: which Banda
/// this program is.
fn no_engine() -> Status {
    Status {
        app: Some(app_name().to_owned()),
        ..Status::default()
    }
}

/// What `banda status` says of a running engine, as `engine.json` says it:
/// this Banda's own, as its folders are this program's.
pub fn said(running: &Running) -> Status {
    Status {
        running: true,
        protocol: Some(running.protocol),
        protocols: running.protocols,
        version: running.version.clone(),
        build: running.build.clone(),
        channel: running.channel,
        since: running.since,
        pid: running.pid,
        unit: running.unit.clone(),
        child: running.child.clone(),
        door: running.door,
        host_key: running.host_key.clone(),
        ..no_engine()
    }
}

/// This machine's name and icon as `machine.toml` says them over what
/// Banda finds here, as its engine would, starting none.
pub(crate) async fn named_here(places: &Places) -> Named {
    let machine = Machine::new(&places.config, banda_machines::found().await);
    machine.named().borrow().clone()
}

/// The system this machine runs, where the line is of this machine.
fn system() -> Option<String> {
    // Another machine's engine says none in its welcome (#3761).
    if crate::there::named().is_some() {
        return None;
    }
    banda_machines::about().system
}

/// `line`, with what this machine is: the `system` it runs, and its own
/// name and icon, `named`, each where there is one.
fn this_machine(line: Status, system: Option<String>, named: Option<Named>) -> Status {
    Status {
        system,
        named,
        ..line
    }
}

/// `line`, with the fence and the Apps as the engine said them in its
/// welcome, never as a file says.
fn welcomed(line: Status, client: &Client) -> Status {
    Status {
        fence: client.fence().cloned(),
        apps: client.apps().to_vec(),
        ..line
    }
}

/// Whether a Task whose Plan waits for its Person stays in Your turn, as
/// `agents.toml` says (ADR 0163, decision 6).
pub(crate) fn holds(places: &Places) -> bool {
    banda_agents::sending::waits_in_inbox(&places.config)
}

/// Whether the bar counts `project`'s Threads: the window shows it, as it
/// is not archived, and its folder is there.
fn counts_its_threads(project: &ProjectSummary) -> bool {
    !project.archived && !project.missing
}

/// `project`'s name, as the sidebar shows it.
fn shown(project: &ProjectSummary) -> String {
    match project.scratch {
        true => "No Project".to_owned(),
        false => project.name.clone(),
    }
}

/// A Project the bar counts the Threads of: the name its rows show, and
/// its Threads as the engine listed them last; none while this program
/// cannot read them.
struct Counted {
    name: String,
    list: Option<ThreadList>,
}

/// The Projects the bar counts, by their IDs, and what of them is to be
/// read again: what a fact says moved, and nothing while none does.
pub(crate) struct Lists {
    projects: BTreeMap<ProjectId, Counted>,
    /// This machine's log, whose facts say a Project changed, and where the
    /// list of them stands in it, once it is read.
    machine: Option<ProjectId>,
    at: Option<i64>,
    /// When that list is read next: at once at first and as a fact moves
    /// it, in a moment where something was not read, at rest never.
    due: Option<Instant>,
    /// The Projects whose Threads a fact moved.
    moved: BTreeSet<ProjectId>,
    /// Those the engine lists and the bar does not count.
    away: Vec<ProjectId>,
    /// Those it reads, as the engine listed them last: one whose Threads
    /// it could not read this time stays one.
    listed: BTreeSet<ProjectId>,
    /// Those whose Threads are refused, each tried as the Projects are
    /// read. One that is for now says since when it is, in a row, and when
    /// last: for [`LATER_FOR`] it is tried each moment, and where it
    /// `waits`, keeps the list read before and stays listed. Any other goes
    /// until it is read, and is tried in a moment, then each
    /// [`REFUSED_AGAIN`].
    refused: BTreeMap<ProjectId, Option<(Instant, Instant)>>,
    /// The engine listed its Projects in words this program does not read.
    unread: bool,
    /// Which Projects it reads the Threads of.
    keeps: fn(&ProjectSummary) -> bool,
    /// The facts in a Project's log after which it reads its Threads again.
    heard: fn() -> EventFilter,
    /// Whether a list refused for now is kept a while, as a Person's inbox
    /// keeps what it said, or goes at once, as the bar's counts do.
    waits: bool,
}

impl Lists {
    /// None read yet, of the machine whose log is `machine`: the Threads
    /// of the Projects the bar counts.
    pub(crate) fn new(machine: Option<ProjectId>) -> Lists {
        Lists {
            projects: BTreeMap::new(),
            machine,
            at: None,
            due: Some(Instant::now()),
            moved: BTreeSet::new(),
            away: Vec::new(),
            listed: BTreeSet::new(),
            refused: BTreeMap::new(),
            unread: false,
            keeps: counts_its_threads,
            heard: counts::heard,
            waits: false,
        }
    }

    /// None read yet, as [`Lists::new`]: the Threads of every Project
    /// whose folder is there, archived too, as the window lists them
    /// (`openProjects`), read again on whatever moves a row of them.
    pub(crate) fn open(machine: Option<ProjectId>) -> Lists {
        Lists {
            keeps: |project| !project.missing,
            heard: counts::listed,
            waits: true,
            ..Lists::new(machine)
        }
    }

    /// Whether the Projects were read, and the Threads of each it reads.
    pub(crate) fn whole(&self) -> bool {
        self.at.is_some() && self.projects.values().all(|counted| counted.list.is_some())
    }

    /// Each Project's Threads as the engine listed them last, of those it
    /// reads.
    pub(crate) fn lists(&self) -> impl Iterator<Item = (ProjectId, &ThreadList)> {
        (self.projects.iter())
            .filter_map(|(project, counted)| Some((*project, counted.list.as_ref()?)))
    }

    /// The Projects whose Threads it reads, as the engine listed them last,
    /// whether it could read their Threads this time or not.
    pub(crate) fn listed(&self) -> &BTreeSet<ProjectId> {
        &self.listed
    }

    /// The Projects whose Threads are refused, for now or for good.
    pub(crate) fn refused(&self) -> impl Iterator<Item = ProjectId> {
        self.refused.keys().copied()
    }

    /// A fact in `log`, one of [`Lists::logs`], says what it lists may read
    /// otherwise.
    pub(crate) fn moved(&mut self, log: ProjectId) {
        if Some(log) == self.machine {
            self.due = Some(Instant::now());
        } else {
            self.moved.insert(log);
        }
    }

    /// Something was not read, or is not heard: the Projects are read again
    /// in a moment.
    pub(crate) fn unheard(&mut self) {
        self.looks_by(Instant::now() + AGAIN);
    }

    /// The Projects are read again at `at`, or before.
    fn looks_by(&mut self, at: Instant) {
        self.due = Some(self.due.map_or(at, |due| due.min(at)));
    }

    /// Reads what moved since the last time, the first time all. What the
    /// engine refused is tried again until it is read: in a moment, but a
    /// Project that stays refused each [`REFUSED_AGAIN`]. So is what it said
    /// in words this program does not read, each [`UNREAD_AGAIN`].
    pub(crate) async fn catch_up(&mut self, reader: &mut impl Reads) -> Result<(), Failure> {
        if self.due.is_some_and(|at| at <= Instant::now()) {
            self.due = None;
            self.read(reader).await?;
            // One refused for now that keeps its list is read again with
            // them, and goes once refused past a while.
            self.moved.extend(self.refused.keys());
        }
        for project in std::mem::take(&mut self.moved) {
            if self.projects.contains_key(&project) {
                let listing = threads(reader, project).await?;
                self.take(project, None, listing);
            }
        }
        Ok(())
    }

    /// Reads the Projects the bar counts, and the Threads of each it has
    /// not read yet; those gone or archived go. A Project whose Threads
    /// the engine does not list is left out.
    async fn read(&mut self, reader: &mut impl Reads) -> Result<(), Failure> {
        let said = match reader.read(Listed::Projects).await {
            Ok(said) => said,
            Err(Failure::Refused(_)) => {
                self.unheard();
                return Ok(());
            }
            Err(broken) => return Err(broken),
        };
        let listed: Vec<ProjectSummary> = match serde_json::from_value::<ProjectList>(said) {
            Ok(list) => {
                self.at = Some(list.at);
                list.projects
            }
            Err(error) => {
                if !self.unread {
                    tracing::warn!(%error, "the engine's Projects are not read: no counts");
                }
                self.unread = true;
                self.looks_by(Instant::now() + UNREAD_AGAIN);
                return Ok(());
            }
        };
        self.unread = false;
        // With no log to say a change, only the clock does.
        if self.machine.is_none() {
            self.unheard();
        }
        let (counted, away): (Vec<_>, Vec<_>) = listed.into_iter().partition(self.keeps);
        self.away = away.iter().map(|project| project.id).collect();
        self.listed = counted.iter().map(|project| project.id).collect();
        (self.refused).retain(|id, _| self.listed.contains(id));
        (self.projects).retain(|id, _| self.listed.contains(id));
        for project in counted {
            match self.projects.get_mut(&project.id) {
                Some(known) if known.list.is_some() => known.name = shown(&project),
                _ => {
                    let listing = threads(reader, project.id).await?;
                    self.take(project.id, Some(shown(&project)), listing);
                }
            }
        }
        Ok(())
    }

    /// Keeps what the engine listed of `project`'s Threads, under `name`
    /// where it is new to the bar. One it refused goes; one this program
    /// cannot read stays, its counts not known.
    fn take(&mut self, project: ProjectId, name: Option<String>, listing: Listing) {
        let list = match listing {
            Listing::Read(list) => Some(*list),
            Listing::Unread(error) => {
                let known = self.projects.get(&project);
                if known.is_none_or(|known| known.list.is_some()) {
                    tracing::warn!(%project, %error, "a Project's Tasks are not read: no counts");
                }
                self.looks_by(Instant::now() + UNREAD_AGAIN);
                None
            }
            Listing::Refused => {
                // The first may be a fault that passes.
                let stays = self.refused.insert(project, None) == Some(None);
                self.leave_out(project);
                self.looks_by(Instant::now() + if stays { REFUSED_AGAIN } else { AGAIN });
                return;
            }
            Listing::Later => {
                let now = Instant::now();
                let since = match self.refused.get(&project) {
                    Some(Some((since, last))) if now - *last <= LATER_GAP => *since,
                    _ => now,
                };
                self.refused.insert(project, Some((since, now)));
                let starts = now - since < LATER_FOR;
                // One read before keeps its list; one not yet is not
                // counted, as a refused one is not, but stays listed.
                if !(starts && self.waits) {
                    self.leave_out(project);
                }
                self.looks_by(now + if starts { AGAIN } else { REFUSED_AGAIN });
                return;
            }
        };
        self.refused.remove(&project);
        match (self.projects.get_mut(&project), name) {
            (Some(known), name) => {
                known.list = list;
                if let Some(name) = name {
                    known.name = name;
                }
            }
            (None, Some(name)) => {
                self.projects.insert(project, Counted { name, list });
            }
            (None, None) => {}
        }
    }

    /// Where each Project's list stands in its log.
    pub(crate) fn at(&self) -> impl Iterator<Item = (ProjectId, i64)> {
        self.lists().map(|(project, list)| (project, list.at))
    }

    /// The Projects whose Threads it does not count: archived, or with no
    /// folder there.
    pub(crate) fn away(&self) -> &[ProjectId] {
        &self.away
    }

    /// The logs to follow, each after where its list stands.
    pub(crate) fn logs(&self) -> impl Iterator<Item = (ProjectId, i64)> {
        self.machine.zip(self.at).into_iter().chain(self.at())
    }

    /// The facts that move what `log`, one of [`Lists::logs`], lists.
    pub(crate) fn moves(&self, log: ProjectId) -> EventFilter {
        if Some(log) != self.machine {
            return (self.heard)();
        }
        EventFilter {
            module: Some("projects".to_owned()),
            subject: None,
            kinds: Some(vec![PROJECT_CHANGED.to_owned()]),
        }
    }

    /// Leaves `log` out until the Projects are read again, in a moment.
    fn forget(&mut self, log: ProjectId) {
        if Some(log) == self.machine {
            self.at = None;
        }
        self.leave_out(log);
        self.unheard();
    }

    fn leave_out(&mut self, project: ProjectId) {
        self.projects.remove(&project);
        self.listed.remove(&project);
    }

    fn threads(&self) -> impl Iterator<Item = &ListedThread> {
        (self.projects.values())
            .filter_map(|counted| counted.list.as_ref())
            .flat_map(|list| &list.threads)
    }

    /// Returns when to count them again, as counted at `ms`, though no fact
    /// comes: at once where one came already, as a Later's time comes, or
    /// as what was not read is tried again; else never.
    pub(crate) async fn looks_next(&self, ms: i64) {
        if !self.moved.is_empty() {
            return;
        }
        let due = async {
            match self.due {
                Some(at) => tokio::time::sleep_until(at).await,
                None => std::future::pending().await,
            }
        };
        tokio::select! {
            () = due => {}
            () = comes(counts::wakes_next(self.threads(), ms)) => {}
        }
    }

    /// Who works and who waits at `now`, a Task whose Plan waits for its
    /// Person kept theirs where `holds`; nothing while a list is not read.
    pub(crate) fn counts(&self, now: i64, holds: bool) -> Option<AgentCounts> {
        if self.unread {
            return None;
        }
        let projects = self.projects.iter().map(|(project, counted)| {
            let list = counted.list.as_ref()?;
            Some(ProjectThreads {
                project: *project,
                name: &counted.name,
                threads: &list.threads,
            })
        });
        Some(AgentCounts::of(
            projects.collect::<Option<Vec<_>>>()?,
            now,
            holds,
        ))
    }
}

/// Returns a moment after `at`, a time on the wall clock; never for none.
/// It looks again at that clock: a timer stops while the machine sleeps.
async fn comes(at: Option<i64>) {
    let Some(at) = at else {
        return std::future::pending().await;
    };
    loop {
        let left = at - banda_kernel::now_ms();
        if left <= 0 {
            return tokio::time::sleep(GATHER).await;
        }
        tokio::time::sleep(Duration::from_millis(left.unsigned_abs()).min(CLOCK_EVERY)).await;
    }
}

/// A Project's Threads as the engine lists them.
enum Listing {
    Read(Box<ThreadList>),
    /// In words this program does not read, as an engine of another build
    /// may say them.
    Unread(serde_json::Error),
    /// It refused, as for a Project that went.
    Refused,
    /// It refused for now, as an App that starts or is busy: what was read
    /// stays, and is read again in a moment, for a while.
    Later,
}

/// What the lists are read from: two reads, and nothing that acts.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Listed {
    Projects,
    /// A Project's Threads.
    Threads(ProjectId),
}

impl Listed {
    /// The method that lists it, and in which Project.
    pub(crate) fn method(self) -> (&'static str, Option<ProjectId>) {
        match self {
            Listed::Projects => ("projects.listed", None),
            Listed::Threads(project) => ("agents.tasks", Some(project)),
        }
    }
}

/// Who reads the lists: by a connection as its caller, or in the engine's
/// own process as each Person (`calling.rs`).
pub(crate) trait Reads {
    fn read(&mut self, what: Listed) -> impl Future<Output = Result<Value, Failure>> + Send;
}

impl Reads for Client {
    async fn read(&mut self, what: Listed) -> Result<Value, Failure> {
        let (method, project) = what.method();
        (self.ask(method, project, CommandId::new(), json!({}))).await
    }
}

/// `project`'s Threads as the engine lists them.
async fn threads(reader: &mut impl Reads, project: ProjectId) -> Result<Listing, Failure> {
    match reader.read(Listed::Threads(project)).await {
        Ok(list) => Ok(serde_json::from_value(list)
            .map_or_else(Listing::Unread, |list| Listing::Read(Box::new(list)))),
        Err(Failure::Refused(refusal)) => Ok(match refusal.code {
            Code::AppUnavailable | Code::Busy => Listing::Later,
            _ => Listing::Refused,
        }),
        Err(broken) => Err(broken),
    }
}

/// How often `--follow` looks for an engine while none runs.
const LOOKS_EVERY: Duration = Duration::from_secs(1);

/// How often it looks again at an engine of another build, which it
/// cannot follow.
const OTHER_BUILD_EVERY: Duration = Duration::from_secs(5);

/// How long what was refused, or is not heard, waits to be tried again.
const AGAIN: Duration = Duration::from_secs(2);

/// How long a Project that stays refused waits to be tried again: what ends
/// that, as an App turned on or a role, says no fact the lists follow
/// (#5030). Each who follows them waits by itself, and a window keeps a
/// word of a call for 10 s until its inbox lists that call (`WAITS` of the
/// notifications' `words.ts`): one who reads later than another a Project
/// that answers again has two tries within those.
const REFUSED_AGAIN: Duration = Duration::from_secs(4);

/// How long what the engine said in words this program does not read waits
/// to be read again: as a rule only an update of this program ends that,
/// and until then the counts are not known (#5171).
const UNREAD_AGAIN: Duration = Duration::from_secs(10);

/// How long a list refused for now is kept, as an App that starts or
/// brings its tables up to date after an update; one turned off goes after.
const LATER_FOR: Duration = Duration::from_secs(60);

/// How long after the last a refusal for now starts a while of its own: a
/// few reads again missed.
const LATER_GAP: Duration = REFUSED_AGAIN.saturating_mul(3);

/// How long the wait for a Later goes at most without a look at the clock.
const CLOCK_EVERY: Duration = Duration::from_secs(2);

/// How long it lets facts gather before it reads their Projects again:
/// a turn that ends comes with a few.
pub(crate) const GATHER: Duration = Duration::from_millis(50);

/// The reader of `--follow` went: nothing more to print.
struct ReaderGone;

/// Prints a line to `out`, stdout, when it differs from the one printed
/// before.
struct Lines {
    out: Box<dyn Write>,
    last: Option<String>,
}

impl Lines {
    fn new(out: impl Write + 'static) -> Lines {
        Lines {
            out: Box::new(out),
            last: None,
        }
    }

    fn print(&mut self, line: &Status) -> Result<(), ReaderGone> {
        let line = line.to_string();
        if self.last.as_ref() == Some(&line) {
            return Ok(());
        }
        writeln!(self.out, "{line}")
            .and_then(|()| self.out.flush())
            .map_err(|_| ReaderGone)?;
        self.last = Some(line);
        Ok(())
    }
}

/// `banda status --follow`: a line now, and one each time it changes,
/// until the reader goes, or with `with_parent` until stdin closes.
async fn follow_status(places: &Places, with_parent: bool) -> Result<(), Failure> {
    let parent_gone = async {
        if !with_parent {
            return std::future::pending().await;
        }
        let (gone, stdin_gone) = tokio::sync::oneshot::channel::<()>();
        parent::on_gone(move || {
            let _ = gone.send(());
        });
        let _ = stdin_gone.await;
    };
    let mut lines = Lines::new(std::io::stdout());
    tokio::select! {
        () = parent_gone => {}
        _ = watch(places, &mut lines, system()) => {}
    }
    Ok(())
}

/// Follows the engine while one runs, and looks for one while none does.
async fn watch(places: &Places, lines: &mut Lines, system: Option<String>) -> ReaderGone {
    // What this machine is with no engine: read once each time none runs.
    let mut idle = None;
    loop {
        match answering(places).await {
            Ok((running, client)) => {
                idle = None;
                if let Err(gone) = follow_engine(places, &running, client, lines, &system).await {
                    return gone;
                }
                // It went, or broke off: looked for again in a moment.
                tokio::time::sleep(LOOKS_EVERY).await;
            }
            Err(Failure::Refused(refusal)) if refusal.code == Code::Protocol => {
                if let Ok(running) = places.running() {
                    let line = this_machine(said(&running), system.clone(), None);
                    if let Err(gone) = lines.print(&line) {
                        return gone;
                    }
                }
                tokio::time::sleep(OTHER_BUILD_EVERY).await;
            }
            Err(_) => {
                let line = match idle.take() {
                    Some(line) => line,
                    None => {
                        let named = named_here(places).await;
                        this_machine(no_engine(), system.clone(), Some(named))
                    }
                };
                let printed = lines.print(&line);
                idle = Some(line);
                if let Err(gone) = printed {
                    return gone;
                }
                tokio::time::sleep(LOOKS_EVERY).await;
            }
        }
    }
}

/// What a second connection follows: the logs of [`Lists::logs`] by their
/// subscription, and this machine's name and icon by their stream.
#[derive(Default)]
struct Heard {
    logs: HashMap<u64, ProjectId>,
    named: Option<u64>,
}

/// Prints the running engine's line, then again on each change, until it
/// goes. A second connection hears the facts, so none is lost while the
/// first reads a list.
async fn follow_engine(
    places: &Places,
    running: &Running,
    mut reader: Client,
    lines: &mut Lines,
    system: &Option<String>,
) -> Result<(), ReaderGone> {
    let Ok(mut events) = Client::hello(&running.url(), running.secret.clone(), NOWHERE, true).await
    else {
        return Ok(());
    };
    let line = welcomed(said(running), &reader);
    let mut named = reader.named().cloned();
    let mut heard = Heard {
        // The kernel's stream of this machine's name and icon (ADR 0095).
        named: events.stream("machine.named").await.ok(),
        ..Heard::default()
    };
    let mut lists = Lists::new(reader.machine());
    loop {
        let read = async {
            lists.catch_up(&mut reader).await?;
            followed(&mut events, &mut heard, &lists).await
        };
        // The engine went, or broke off.
        if read.await.is_err() {
            return Ok(());
        }
        let ms = banda_kernel::now_ms();
        let status = Status {
            agents: lists.counts(ms, holds(places)),
            ..this_machine(line.clone(), system.clone(), named.clone())
        };
        lines.print(&status)?;
        tokio::select! {
            frame = events.heard() => {
                let Ok(frame) = frame else { return Ok(()) };
                heard_one(frame, &mut heard, &mut lists, &mut named);
                // Let what comes with it come too.
                let gathered = Instant::now() + GATHER;
                loop {
                    tokio::select! {
                        frame = events.heard() => {
                            let Ok(frame) = frame else { return Ok(()) };
                            heard_one(frame, &mut heard, &mut lists, &mut named);
                        }
                        () = tokio::time::sleep_until(gathered) => break,
                    }
                }
            }
            () = lists.looks_next(ms) => {}
        }
    }
}

/// Follows each of [`Lists::logs`], after where its list stands, and stops
/// following those no longer of them.
async fn followed(events: &mut Client, heard: &mut Heard, lists: &Lists) -> Result<(), Failure> {
    let logs: HashMap<ProjectId, i64> = lists.logs().collect();
    let gone: Vec<u64> = (heard.logs.iter())
        .filter(|(_, log)| !logs.contains_key(log))
        .map(|(subscription, _)| *subscription)
        .collect();
    for subscription in gone {
        heard.logs.remove(&subscription);
        events.unsubscribe(subscription).await?;
    }
    for (log, at) in logs {
        if heard.logs.values().any(|followed| *followed == log) {
            continue;
        }
        // A list is read again on a `resync`.
        let subscription = events
            .subscribe(log, at, lists.moves(log), true, false)
            .await?;
        heard.logs.insert(subscription, log);
    }
    Ok(())
}

/// Takes in one `frame`: a fact marks what its log lists to be read again,
/// as does a subscription the engine could not go on with; one it refused
/// leaves its log out until the Projects are read again; a new name for this
/// machine is kept.
fn heard_one(frame: EngineFrame, heard: &mut Heard, lists: &mut Lists, named: &mut Option<Named>) {
    match frame {
        EngineFrame::Event { subscription, .. } => {
            if let Some(log) = heard.logs.get(&subscription) {
                lists.moved(*log);
            }
        }
        // It catches up from a fresh read; its subscription has ended.
        EngineFrame::Resync { subscription } => {
            if let Some(log) = heard.logs.remove(&subscription) {
                lists.moved(log);
            }
        }
        EngineFrame::Result {
            id, error: Some(_), ..
        } => {
            if let Some(log) = heard.logs.remove(&id) {
                lists.forget(log);
            }
        }
        EngineFrame::Piece { stream, data } if Some(stream) == heard.named => {
            if let Ok(now) = serde_json::from_value::<Named>(data) {
                *named = Some(now);
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_says_what_the_engine_says_of_itself() {
        let running = Running {
            protocol: 1,
            port: 4100,
            secret: "never said".into(),
            build: Some("16da2821".into()),
            version: Some("0.3.0".into()),
            channel: Some(banda_kernel::Channel::Dev),
            since: Some(1_794_000_000_000),
            pid: Some(42),
            unit: Some("banda-engine".into()),
            ..Running::default()
        };
        let line = json!(said(&running));
        assert_eq!(
            line,
            json!({
                "running": true, "protocol": 1, "version": "0.3.0", "build": "16da2821",
                "channel": "dev", "app": app_name(), "since": 1_794_000_000_000_i64,
                "pid": 42, "unit": "banda-engine",
            })
        );
        assert!(!line.to_string().contains("never said"), "no secret");
        let bare = json!(said(&Running::default()));
        assert_eq!(
            bare,
            json!({ "running": true, "protocol": 0, "app": app_name() })
        );
        // A window's child where launchd or systemd did not start it says
        // why.
        let child = Running {
            child: Some("launchd did not start Banda's engine".into()),
            ..Running::default()
        };
        assert_eq!(
            json!(said(&child))["child"],
            "launchd did not start Banda's engine"
        );
    }

    #[tokio::test]
    async fn status_says_what_this_machine_is_and_its_own_name_with_no_engine() {
        let base = tempfile::tempdir().unwrap();
        let places = Places::under(base.path());
        std::fs::create_dir_all(&places.config).unwrap();
        std::fs::write(
            places.config.join("machine.toml"),
            "name = \"studio\"\nicon = \"tower\"\n",
        )
        .unwrap();
        let Ok(line) = status_line(&places, false).await else {
            panic!("status should say");
        };
        let line = json!(line);
        assert_eq!(line["running"], false);
        assert_eq!(line["named"], json!({ "name": "studio", "icon": "tower" }));
        assert_eq!(line["system"], json!(banda_machines::about().system));
        assert!(line["system"].is_string(), "{line}");
        assert!(line.get("agents").is_none(), "nobody works with no engine");
        assert_eq!(line["stopped"], false, "none ran here, so none was stopped");
        // It started nothing: no engine's state was written.
        assert!(!base.path().join("state").exists());
    }

    #[test]
    fn an_engine_stopped_as_asked_says_so_and_one_that_crashed_does_not() {
        let base = tempfile::tempdir().unwrap();
        let places = Places::under(base.path());
        std::fs::create_dir_all(&places.state).unwrap();
        let logged_in = || true;
        assert!(!stopped_as_asked(&places, logged_in), "none ran here");
        let ran = run::Run::began(&places, 4100);
        assert!(
            !stopped_as_asked(&places, logged_in),
            "it never said it left"
        );
        ran.left(run::Left::Stopped);
        assert!(stopped_as_asked(&places, logged_in));
        // On a Mac with nobody logged in, launchd stopped it, not the Person.
        assert_eq!(
            stopped_as_asked(&places, || false),
            !cfg!(target_os = "macos")
        );
    }

    #[test]
    fn what_this_machine_is_goes_in_only_where_it_is_known() {
        let named = Named {
            name: "arc".into(),
            icon: "server".into(),
        };
        let running = Status {
            running: true,
            ..Status::default()
        };
        let line = this_machine(running, Some("Arch Linux".into()), Some(named));
        assert_eq!(
            json!(line),
            json!({
                "running": true, "system": "Arch Linux",
                "named": { "name": "arc", "icon": "server" },
            })
        );
        let bare = this_machine(Status::default(), None, None);
        assert_eq!(
            json!(bare),
            json!({ "running": false }),
            "older readers parse it as before"
        );
    }

    #[test]
    fn a_line_says_who_works_and_who_waits_in_plain_words() {
        let line = Status {
            agents: Some(AgentCounts::default()),
            ..said(&Running::default())
        };
        let said: Value = json!(line);
        assert_eq!(
            said["agents"],
            json!({
                "working": 0, "waiting": 0, "asking": 0, "failed": 0, "done": 0, "waits_on": 0,
                "threads": [],
            })
        );
        // What a reader of the contract's type decodes is the same.
        let back: Status = serde_json::from_value(said).unwrap();
        assert_eq!(back, line);
    }

    /// A Project as the engine lists it.
    fn listed(archived: bool, missing: bool, scratch: bool) -> ProjectSummary {
        serde_json::from_value(json!({
            "id": ProjectId::new(),
            "name": if scratch { "" } else { "banda" },
            "folder": "/home/r/code/banda",
            "pinned": false,
            "archived": archived,
            "sees_others": false,
            "scratch": scratch,
            "missing": missing,
            "sign": { "kind": "letters", "text": "B", "picked": false },
            "trusted": true,
        }))
        .unwrap()
    }

    /// An engine that lists `projects`, each with no Task, and refuses the
    /// Threads of one, and those of another as its App starts.
    #[derive(Default)]
    struct Engine {
        projects: Vec<ProjectSummary>,
        refuses: BTreeSet<ProjectId>,
        starts: Option<ProjectId>,
        /// It refuses the Projects themselves.
        away: bool,
        /// It says what is read by this method in newer words.
        newer: Option<&'static str>,
        asked: Vec<&'static str>,
    }
    impl Reads for Engine {
        async fn read(&mut self, what: Listed) -> Result<Value, Failure> {
            self.asked.push(what.method().0);
            match what {
                what if self.newer == Some(what.method().0) => Ok(json!({ "at": 5 })),
                Listed::Projects if self.away => {
                    Err(Failure::Refused(Refusal::app_unavailable("It starts.")))
                }
                Listed::Projects => Ok(json!({ "at": 3, "projects": self.projects })),
                Listed::Threads(project) if self.refuses.contains(&project) => {
                    Err(Failure::Refused(Refusal::not_found("Not here.")))
                }
                Listed::Threads(project) if Some(project) == self.starts => {
                    Err(Failure::Refused(Refusal::app_unavailable("It starts.")))
                }
                Listed::Threads(_) => Ok(json!({ "threads": [], "at": 7 })),
            }
        }
    }

    /// The Projects the bar does not count are said apart from one whose
    /// Threads are refused, which is said nowhere.
    #[tokio::test]
    async fn the_projects_out_of_sight_are_away_and_one_refused_is_not() {
        let projects = [
            listed(false, false, false),
            listed(true, false, false),
            listed(false, true, false),
            listed(false, false, false),
        ];
        let [read, archived, missing, refused] = projects.each_ref().map(|one| one.id);
        let machine = ProjectId::new();
        let mut lists = Lists::new(Some(machine));
        let mut engine = Engine {
            projects: projects.into(),
            refuses: [refused].into(),
            ..Engine::default()
        };
        assert!(lists.catch_up(&mut engine).await.is_ok());
        assert_eq!(lists.logs().collect::<Vec<_>>(), [(machine, 3), (read, 7)]);
        assert_eq!(lists.away(), [archived, missing]);
    }

    /// A Project refused for now, as its App starts, keeps the list read
    /// before, so a Person's inbox says nothing went, and is read again as
    /// the lists are; refused a few times more, it goes, and one refused
    /// for good goes at once, from what the engine listed too.
    #[tokio::test(start_paused = true)]
    async fn a_list_its_app_cannot_answer_yet_stays_a_while_and_one_refused_goes() {
        let project = listed(false, false, false);
        let mut engine = engine_of(&project);
        engine.starts = Some(project.id);
        let mut lists = Lists::open(Some(ProjectId::new()));
        let said = |lists: &Lists| lists.lists().map(|(id, _)| id).collect::<Vec<_>>();
        // Its App starts as it is first read: listed, and not counted yet.
        assert!(lists.catch_up(&mut engine).await.is_ok());
        assert!(lists.listed().contains(&project.id));
        assert!(said(&lists).is_empty());
        assert!(lists.whole(), "one not read yet holds no count back");
        engine.starts = None;
        tokio::time::advance(AGAIN).await;
        assert!(lists.catch_up(&mut engine).await.is_ok());
        assert_eq!(said(&lists), [project.id]);
        assert!(lists.whole());

        // It starts again: kept, and read again with the lists.
        engine.starts = Some(project.id);
        lists.moved(project.id);
        assert!(lists.catch_up(&mut engine).await.is_ok());
        assert_eq!(said(&lists), [project.id], "its App starts: it stays");
        assert!(lists.whole());
        engine.starts = None;
        engine.asked.clear();
        tokio::time::advance(AGAIN).await;
        assert!(lists.catch_up(&mut engine).await.is_ok());
        assert!(
            engine.asked.contains(&"agents.tasks"),
            "read again once it answers"
        );
        assert_eq!(said(&lists), [project.id]);

        // Many facts in a moment keep it; refused on past a while, it goes.
        engine.starts = Some(project.id);
        for _ in 0..5 {
            lists.moved(project.id);
            assert!(lists.catch_up(&mut engine).await.is_ok());
        }
        assert_eq!(said(&lists), [project.id], "a burst is one moment");
        tokio::time::advance(AGAIN).await;
        assert!(lists.catch_up(&mut engine).await.is_ok());
        assert_eq!(said(&lists), [project.id], "a while: it stays");
        // Read again each moment, as the lists are, until it goes.
        for _ in 0..LATER_FOR.as_secs() / 2 {
            waited(&mut lists, &mut engine).await;
        }
        assert!(said(&lists).is_empty(), "refused on: it goes");

        // It answers again: read as its own time comes.
        engine.starts = None;
        waited(&mut lists, &mut engine).await;
        assert_eq!(said(&lists), [project.id]);
        // Refused for good: gone at once.
        engine.refuses.insert(project.id);
        lists.moved(project.id);
        assert!(lists.catch_up(&mut engine).await.is_ok());
        assert!(said(&lists).is_empty(), "refused: it goes");
        assert!(lists.listed().is_empty());
    }

    /// The bar's counts keep no list refused for now: it goes at once, as
    /// before the inbox kept one.
    #[tokio::test]
    async fn the_bars_lists_keep_none_refused_for_now() {
        let project = listed(false, false, false);
        let mut engine = engine_of(&project);
        let mut lists = Lists::new(Some(ProjectId::new()));
        assert!(lists.catch_up(&mut engine).await.is_ok());
        assert_eq!(lists.lists().count(), 1);
        engine.starts = Some(project.id);
        lists.moved(project.id);
        assert!(lists.catch_up(&mut engine).await.is_ok());
        assert_eq!(lists.lists().count(), 0);
    }

    /// At rest nothing is read, however long: only what a fact moved is,
    /// once, and what was refused, until it is read. Both who follow the
    /// lists, `--follow` and `calling.rs`, read them so alone.
    #[tokio::test(start_paused = true)]
    async fn what_no_fact_moved_is_read_no_more() {
        /// What is read as `lists` next looks, within a day.
        async fn next(lists: &mut Lists, engine: &mut Engine) -> Option<Vec<&'static str>> {
            let day = Duration::from_secs(24 * 60 * 60);
            let looks = lists.looks_next(0);
            tokio::time::timeout(day, looks).await.ok()?;
            assert!(lists.catch_up(engine).await.is_ok());
            Some(std::mem::take(&mut engine.asked))
        }
        let (projects, tasks) = ("projects.listed", "agents.tasks");
        let (one, other) = (listed(false, false, false), listed(false, false, false));
        let mut engine = Engine {
            projects: vec![one.clone(), other.clone()],
            ..Engine::default()
        };
        let machine = ProjectId::new();
        let mut lists = Lists::new(Some(machine));
        let first = next(&mut lists, &mut engine).await;
        assert_eq!(first, Some(vec![projects, tasks, tasks]), "all, at first");
        assert_eq!(next(&mut lists, &mut engine).await, None, "then nothing");

        lists.moved(one.id);
        lists.moved(one.id);
        assert_eq!(next(&mut lists, &mut engine).await, Some(vec![tasks]));
        lists.moved(machine);
        assert_eq!(next(&mut lists, &mut engine).await, Some(vec![projects]));
        assert_eq!(next(&mut lists, &mut engine).await, None);

        // The machine's log, which it would not let follow, is asked for
        // again as the Projects are read once more.
        lists.forget(machine);
        assert!(lists.logs().all(|(log, _)| log != machine));
        assert_eq!(next(&mut lists, &mut engine).await, Some(vec![projects]));
        assert_eq!(lists.logs().next(), Some((machine, 3)));
        assert_eq!(next(&mut lists, &mut engine).await, None);

        // One it refused is tried again until it is read, then no more.
        engine.refuses.insert(other.id);
        lists.moved(other.id);
        assert_eq!(next(&mut lists, &mut engine).await, Some(vec![tasks]));
        let tried = Some(vec![projects, tasks]);
        assert_eq!(next(&mut lists, &mut engine).await, tried);
        engine.refuses.clear();
        assert_eq!(next(&mut lists, &mut engine).await, tried);
        assert_eq!(next(&mut lists, &mut engine).await, None);
    }

    /// An engine that lists `project` alone.
    fn engine_of(project: &ProjectSummary) -> Engine {
        Engine {
            projects: vec![project.clone()],
            ..Engine::default()
        }
    }

    /// Reads as `lists` next looks, and says after how long, in s.
    async fn waited(lists: &mut Lists, engine: &mut Engine) -> u64 {
        let began = Instant::now();
        lists.looks_next(0).await;
        let waited = began.elapsed().as_secs();
        assert!(lists.catch_up(engine).await.is_ok());
        waited
    }

    /// One refused is tried again in a moment, as a fault may pass, then
    /// each [`REFUSED_AGAIN`], not each moment for as long as it is refused
    /// (#5030), and at once as the Projects change.
    #[tokio::test(start_paused = true)]
    async fn a_refused_project_is_not_tried_again_each_moment() {
        let project = listed(false, false, false);
        let machine = ProjectId::new();
        let mut lists = Lists::open(Some(machine));
        let mut engine = engine_of(&project);
        engine.refuses.insert(project.id);
        assert!(lists.catch_up(&mut engine).await.is_ok());
        assert!(lists.listed().is_empty());
        assert_eq!(lists.refused().collect::<Vec<_>>(), [project.id]);
        for wait in [2, 4, 4, 4] {
            assert_eq!(waited(&mut lists, &mut engine).await, wait);
        }
        engine.asked.clear();
        lists.moved(machine);
        assert_eq!(waited(&mut lists, &mut engine).await, 0);
        assert_eq!(engine.asked, ["projects.listed", "agents.tasks"]);

        // What is not heard, or the Projects not read as its time comes,
        // are looked at in a moment, neither at once nor as it waits.
        lists.unheard();
        assert_eq!(waited(&mut lists, &mut engine).await, 2);
        engine.away = true;
        assert_eq!(waited(&mut lists, &mut engine).await, 4);
        assert_eq!(waited(&mut lists, &mut engine).await, 2);
        engine.away = false;

        // Its App starts: a while, as any that does. Then it is read.
        engine.refuses.clear();
        engine.starts = Some(project.id);
        lists.moved(machine);
        assert_eq!(waited(&mut lists, &mut engine).await, 0);
        assert!(lists.listed().contains(&project.id));
        assert_eq!(waited(&mut lists, &mut engine).await, 2);
        // Refused once as it starts: tried in a moment, as a first one is.
        engine.refuses.insert(project.id);
        assert_eq!(waited(&mut lists, &mut engine).await, 2);
        engine.refuses.clear();
        engine.starts = None;
        assert_eq!(waited(&mut lists, &mut engine).await, 2);
        assert_eq!(lists.lists().count(), 1);
        assert_eq!(lists.refused().count(), 0);
    }

    /// What a newer engine says in words this program does not read is read
    /// again each [`UNREAD_AGAIN`], not each moment (#5171). Meanwhile
    /// nothing is counted, rather than nobody.
    #[tokio::test(start_paused = true)]
    async fn what_is_said_in_newer_words_is_not_read_again_each_moment() {
        for newer in ["projects.listed", "agents.tasks"] {
            let mut lists = Lists::new(Some(ProjectId::new()));
            let mut engine = engine_of(&listed(false, false, false));
            engine.newer = Some(newer);
            assert!(lists.catch_up(&mut engine).await.is_ok());
            for _ in 0..2 {
                assert_eq!(waited(&mut lists, &mut engine).await, 10);
                assert_eq!(lists.counts(0, true), None);
            }
            engine.newer = None;
            assert_eq!(waited(&mut lists, &mut engine).await, 10);
            assert!(lists.counts(0, true).is_some());
        }
    }

    /// One whose App is turned off is tried each moment for a while, as one
    /// that starts, then as one refused, and a change of the Projects gives
    /// it no while anew.
    #[tokio::test(start_paused = true)]
    async fn one_whose_app_is_off_is_tried_as_one_refused_after_a_while() {
        let project = listed(false, false, false);
        let machine = ProjectId::new();
        for mut lists in [Lists::new(Some(machine)), Lists::open(Some(machine))] {
            let mut engine = engine_of(&project);
            engine.starts = Some(project.id);
            assert!(lists.catch_up(&mut engine).await.is_ok());
            for _ in 0..LATER_FOR.as_secs() / 2 {
                assert_eq!(waited(&mut lists, &mut engine).await, 2);
            }
            assert!(lists.listed().is_empty());
            for _ in 0..3 {
                assert_eq!(waited(&mut lists, &mut engine).await, 4);
            }
            lists.moved(machine);
            assert_eq!(waited(&mut lists, &mut engine).await, 0);
            assert!(lists.listed().is_empty());
            assert_eq!(waited(&mut lists, &mut engine).await, 4);
        }
    }

    /// Many refused, each since another moment, come to be tried by one
    /// reading of the Projects, not each by one of its own.
    #[tokio::test(start_paused = true)]
    async fn many_refused_are_tried_together() {
        let machine = ProjectId::new();
        let mut lists = Lists::new(Some(machine));
        let mut engine = Engine::default();
        for _ in 0..10 {
            let project = listed(false, false, false);
            engine.refuses.insert(project.id);
            engine.projects.push(project);
            lists.moved(machine);
            assert!(lists.catch_up(&mut engine).await.is_ok());
            tokio::time::advance(Duration::from_millis(700)).await;
        }
        waited(&mut lists, &mut engine).await;
        engine.asked.clear();
        assert_eq!(waited(&mut lists, &mut engine).await, 4);
        assert_eq!(engine.asked.len(), 11, "the Projects once, and each");
    }

    /// The wall clock says when a Later's time comes, not a timer: the one
    /// stopped as the machine slept through that time.
    #[tokio::test(start_paused = true)]
    async fn a_time_that_passed_as_the_machine_slept_is_noticed_as_it_wakes() {
        let long_past = banda_kernel::now_ms() - 1;
        let began = Instant::now();
        comes(Some(long_past)).await;
        assert_eq!(began.elapsed(), GATHER);
        let never = tokio::time::timeout(Duration::from_secs(60), comes(None));
        assert!(never.await.is_err());
    }

    #[test]
    fn the_bar_counts_the_projects_the_window_shows_and_names_no_project() {
        assert!(counts_its_threads(&listed(false, false, false)));
        assert!(
            counts_its_threads(&listed(false, false, true)),
            "one Task's own"
        );
        assert!(!counts_its_threads(&listed(true, false, false)), "archived");
        assert!(
            !counts_its_threads(&listed(false, true, false)),
            "its folder is gone"
        );
        assert_eq!(shown(&listed(false, false, true)), "No Project");
        assert_eq!(shown(&listed(false, false, false)), "banda");
    }

    #[test]
    fn a_list_this_program_cannot_read_leaves_the_counts_out_and_never_says_none() {
        let list = |threads: Value| -> ThreadList {
            serde_json::from_value(json!({ "threads": threads, "at": 7 })).unwrap()
        };
        let (project, other) = (ProjectId::new(), ProjectId::new());
        let mut lists = Lists::new(None);
        lists.take(
            project,
            Some("banda".into()),
            Listing::Read(Box::new(list(json!([])))),
        );
        assert_eq!(lists.counts(0, true), Some(AgentCounts::default()));
        // Another build lists it in words this one does not read: say
        // nothing rather than that nobody works.
        let unread = serde_json::from_value::<ThreadList>(json!({ "threads": [{ "kind": 1 }] }));
        lists.take(
            other,
            Some("notes".into()),
            Listing::Unread(unread.unwrap_err()),
        );
        assert_eq!(lists.counts(0, true), None);
        assert_eq!(lists.at().collect::<Vec<_>>(), [(project, 7)], "followed");
        // Read once more, it counts again.
        lists.take(other, None, Listing::Read(Box::new(list(json!([])))));
        assert_eq!(lists.counts(0, true), Some(AgentCounts::default()));
        // A Project the engine no longer lists goes.
        lists.take(other, None, Listing::Refused);
        assert_eq!(lists.at().count(), 1);
        // Nor are the Projects read.
        lists.unread = true;
        assert_eq!(lists.counts(0, true), None);
    }

    #[test]
    fn a_follower_prints_a_line_only_when_it_changed() {
        /// What the follower printed, shared with the test.
        #[derive(Clone, Default)]
        struct Out(std::rc::Rc<std::cell::RefCell<Vec<u8>>>);
        impl Write for Out {
            fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
                self.0.borrow_mut().write(bytes)
            }
            fn flush(&mut self) -> std::io::Result<()> {
                Ok(())
            }
        }
        let out = Out::default();
        let mut lines = Lines::new(out.clone());
        let running = said(&Running::default());
        for line in [&Status::default(), &Status::default(), &running] {
            assert!(lines.print(line).is_ok());
        }
        let printed = String::from_utf8(out.0.borrow().clone()).unwrap();
        assert_eq!(
            printed,
            format!("{{\"running\":false}}\n{running}\n"),
            "the same line again is not printed"
        );
        let mut heard = Heard::default();
        let project = ProjectId::new();
        heard.logs.insert(7, project);
        let (mut lists, mut named) = (Lists::new(None), None);
        let resync = EngineFrame::Resync { subscription: 7 };
        heard_one(resync, &mut heard, &mut lists, &mut named);
        assert!(lists.moved.contains(&project), "read again after a resync");
        assert!(heard.logs.is_empty(), "its subscription ended");
    }
}
