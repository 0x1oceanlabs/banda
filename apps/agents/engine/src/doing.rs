//! What each Thread's running turn does now (ADR 0099, decision 11),
//! folded from the turn's events as its Harness says them: a tool call of
//! its kind and what it works on, a thought, or the reply; when the turn
//! last said anything, a sub-agent's words too; whether its Harness
//! compacts the context; and when a usage limit it waits on lets it go on.
//!
//! Only memory holds it, as it holds the turns: a turn's goes as the turn
//! ends, and a restart forgets all. It is no fact, since at ten Agents a
//! fact a second would be some 36,000 rows an hour in the log.
//! `agents.doing` says it to a window: all of a Project's at once, then
//! each Thread's as it changes, no more than once a second, and
//! `agents.tasks` lists it with each Thread.
//!
//! What of it the Thread's Mark shows is said here, once (ADR 0169,
//! decision 1): [`shows`] is pure, what the turn does and the time in.
//! The clock is the engine's (decision 3): a turn that says nothing is
//! said stuck as its [`STUCK`] comes ([`Doings::tire`]), so a window
//! keeps no clock for it.

use crate::acp::{Said, ToolPart, unstarted};
use crate::model::{ThreadId, ToolKind, ToolStatus, TurnId};
use crate::touching::{ByProject, Place, diffed};
use banda_kernel::{ProjectId, Stream};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::watch;
use tokio::time::Instant;
use ts_rs::TS;

/// How often a Thread's doing is said at most, in milliseconds: a change
/// waits a second from the first one not yet said. A tool call is said
/// only once it ran that long, so one shorter is folded into what follows
/// it.
pub const EVERY: i64 = 1000;

/// What a running turn does: a tool call of its kind, thinking, or writing
/// its reply.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "agents/")]
pub enum DoingKind {
    Read,
    Edit,
    Delete,
    Move,
    Search,
    Execute,
    Think,
    Fetch,
    Other,
    Reply,
}

impl From<ToolKind> for DoingKind {
    fn from(kind: ToolKind) -> DoingKind {
        match kind {
            ToolKind::Read => DoingKind::Read,
            ToolKind::Edit => DoingKind::Edit,
            ToolKind::Delete => DoingKind::Delete,
            ToolKind::Move => DoingKind::Move,
            ToolKind::Search => DoingKind::Search,
            ToolKind::Execute => DoingKind::Execute,
            ToolKind::Think => DoingKind::Think,
            ToolKind::Fetch => DoingKind::Fetch,
            ToolKind::Other => DoingKind::Other,
        }
    }
}

/// How long a turn at work says nothing before its Thread's Mark shows it
/// stuck (ADR 0099, decision 2), in milliseconds.
pub const STUCK: i64 = 3 * 60 * 1000;

/// What a Thread at work shows of what it does (ADR 0169, decision 1),
/// the first that holds, in the order its card says them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "agents/")]
pub enum Shows {
    /// It waits on a usage limit, until `limit_until`.
    Limit,
    /// It said nothing for [`STUCK`], since `stepped`.
    Stuck,
    /// Its Harness compacts the context.
    Compacting,
    /// What its turn does now, `doing`; with none said yet, it only works.
    Doing,
}

/// What a Thread that does `now` shows at `at`, stuck after `stuck`
/// milliseconds of nothing said. None for one that says nothing of what
/// it does, as while its turn only waits on a command in the background.
pub fn shows(now: &DoingNow, at: i64, stuck: i64) -> Option<Shows> {
    if now.limit_until.is_some() {
        Some(Shows::Limit)
    } else if now.stepped.is_some_and(|stepped| at - stepped >= stuck) {
        Some(Shows::Stuck)
    } else if now.compacting {
        Some(Shows::Compacting)
    } else {
        (now.doing.is_some() || now.stepped.is_some()).then_some(Shows::Doing)
    }
}

/// What a Thread's running turn does now, and since when.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "agents/")]
pub struct Doing {
    pub what: DoingKind,
    /// What it works on, in a few words for its card: the command, the
    /// file's base name, the query or the host; else its tool's title. At
    /// most 60 characters. None while it thinks or writes its reply.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// When it began, in milliseconds since the epoch.
    #[ts(type = "number")]
    pub since: i64,
}

/// What a Thread does while a turn of its runs (ADR 0099, decision 11):
/// none of it while none runs.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "agents/")]
pub struct DoingNow {
    /// What its turn does now, and since when.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub doing: Option<Doing>,
    /// When its turn last said anything, a sub-agent's words too, in
    /// milliseconds since the epoch; the turn's start until it says
    /// something. A window tells by it that an Agent is stuck. None while
    /// a turn the Agent opened itself waits on a command in the background
    /// (`between.rs`): its silence is no Agent stuck.
    #[ts(optional, type = "number")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stepped: Option<i64>,
    /// Its Harness compacts the context now.
    #[ts(as = "Option<bool>", optional)]
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub compacting: bool,
    /// When a usage limit the turn waits on lets it go on, in
    /// milliseconds since the epoch. Only a turn that runs waits so: one
    /// that failed on its limit says it as it ended (`Failure`).
    #[ts(optional, type = "number")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit_until: Option<i64>,
    /// What of all this its Mark shows, by the engine's clock (ADR 0169):
    /// a window draws it, and works nothing out. None from an engine that
    /// does not say it, once its turn ended, and while it only waits on a
    /// command in the background.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shows: Option<Shows>,
}

/// One Thread's in `agents.doing`; nothing but its ID once its turn ended,
/// and while a turn the Agent opened itself only waits on a command in the
/// background.
#[derive(Debug, Serialize, TS)]
#[ts(export, export_to = "agents/")]
pub struct ThreadDoing {
    pub thread: ThreadId,
    #[serde(flatten)]
    pub now: DoingNow,
}

/// What `agents.doing` says: first what every Thread at work in the
/// Project does, then, as each changes, that Thread's.
#[derive(Debug, Serialize, TS)]
#[ts(export, export_to = "agents/")]
pub struct ThreadsDoing {
    /// Whether these are all the Threads at work, as in the first piece: a
    /// window forgets what it held of any other.
    pub all: bool,
    pub threads: Vec<ThreadDoing>,
}

/// One of a turn's events, as the fold takes it.
#[derive(Debug)]
pub enum Step<'a> {
    /// A piece of the Agent's reply.
    Reply,
    /// A piece of its thinking.
    Thought,
    /// A tool call started.
    Started(Started<'a>),
    /// A tool call changed: its title and status, when said, and the file
    /// it names now.
    Changed {
        call: &'a str,
        title: Option<&'a str>,
        status: Option<ToolStatus>,
        file: Option<&'a str>,
    },
    /// The Harness waits on a usage limit that lets it go on then.
    Limited(i64),
    /// Anything else it said: a Question, a plan, a notice, what it used.
    Said,
}

/// A tool call that started: its kind, title and status as its Harness
/// says them, and the file it names; `compacts` when it is the Harness
/// compacting the context, as Claude Code's adapter says it.
#[derive(Debug)]
pub struct Started<'a> {
    pub call: &'a str,
    pub kind: ToolKind,
    pub title: &'a str,
    pub file: Option<&'a str>,
    pub status: ToolStatus,
    pub compacts: bool,
}

/// `said` as the fold takes it.
pub fn step(said: &Said) -> Step<'_> {
    match said {
        Said::Reply { .. } => Step::Reply,
        Said::Thought { .. } => Step::Thought,
        Said::ToolStarted {
            call,
            title,
            tool,
            status,
            content,
            places,
            compacts,
            ..
        } => Step::Started(Started {
            call,
            kind: *tool,
            title,
            file: named(places, content),
            status: *status,
            compacts: *compacts,
        }),
        Said::ToolChanged {
            call,
            change,
            places,
            ..
        } => Step::Changed {
            call,
            title: change.title.as_deref(),
            status: change.status,
            file: named(places, change.content.as_deref().unwrap_or_default()),
        },
        Said::Used {
            resets: Some(until),
            ..
        } => Step::Limited(*until),
        _ => Step::Said,
    }
}

/// The file a tool call names first, else the file its diff changes.
fn named<'a>(places: &'a [Place], parts: &'a [ToolPart]) -> Option<&'a str> {
    let mut place = places.iter().map(|place| place.path.as_str());
    let diff = || diffed(parts.iter().filter_map(ToolPart::shown));
    place.find(|path| !path.is_empty()).or_else(diff)
}

/// What a tool call of `kind` titled `title`, naming `file`, works on, in
/// a few words (ADR 0098, decision 8): the file's base name for a read,
/// an edit, a delete or a move; the query of a search; the host of a
/// fetch, or the query of a web search; else its title, which is the
/// command of Claude Code's and Codex's commands. One line, cut as a
/// Thread's title is, to 60 characters; none when that says nothing.
pub fn target(kind: ToolKind, title: &str, file: Option<&str>) -> Option<String> {
    let said = match kind {
        ToolKind::Read | ToolKind::Edit | ToolKind::Delete | ToolKind::Move => file.map(base_name),
        ToolKind::Search => query(title),
        ToolKind::Fetch => host(title).or_else(|| query(title)),
        ToolKind::Execute | ToolKind::Think | ToolKind::Other => None,
    };
    let said = said.unwrap_or(title);
    (!said.trim().is_empty()).then(|| crate::rules::message::title(said, &[]))
}

/// The last part of `path`, by either kind of slash.
fn base_name(path: &str) -> &str {
    let mut parts = path.rsplit(['/', '\\']);
    parts.find(|part| !part.is_empty()).unwrap_or(path)
}

/// What a search looks for: the first text in double quotes, as Claude
/// Code's grep and web search title it, else the last in backticks, as its
/// glob does. Quotes right after a `=` hold an option's value, as grep's
/// `--include="*.rs"` before its pattern, so they are passed over.
fn query(title: &str) -> Option<&str> {
    let mut rest = title;
    let quoted = loop {
        let Some((before, after)) = rest.split_once('"') else {
            break None;
        };
        let Some((inside, next)) = after.split_once('"') else {
            break None;
        };
        if !before.ends_with('=') {
            break Some(inside);
        }
        rest = next;
    };
    let ticked = (title.rsplit_once('`')).and_then(|(rest, _)| rest.rsplit_once('`'));
    let found = quoted.or(ticked.map(|(_, query)| query));
    found.filter(|query| !query.trim().is_empty())
}

/// The host of the first address `title` names.
fn host(title: &str) -> Option<&str> {
    let (_, rest) = title.split_once("://")?;
    let host = rest.split(['/', '?', '#', ' ', ')']).next()?;
    (!host.is_empty()).then_some(host)
}

/// A tool call that runs, as the fold keeps it.
struct Call {
    id: String,
    kind: ToolKind,
    title: String,
    file: Option<String>,
    doing: Doing,
}

/// Whether a tool call of `status` still runs.
fn runs(status: ToolStatus) -> bool {
    matches!(status, ToolStatus::Pending | ToolStatus::Running)
}

/// One running turn's events, folded into what it does now, and what of
/// that is said, no more than once each [`EVERY`]. Times are in
/// milliseconds since the epoch, as each event comes.
pub struct Fold {
    now: DoingNow,
    said: DoingNow,
    /// When the first change not yet said came; none while what was said
    /// is what is so.
    waits: Option<i64>,
    /// The tool calls that run, the first started first.
    calls: Vec<Call>,
    /// Every tool call that started in the turn, by its Harness's ID.
    seen: HashSet<String>,
    /// The tool call shown as what it does; none while it thinks or
    /// writes its reply.
    shown: Option<String>,
    /// The tool call in which its Harness compacts the context, while it
    /// runs.
    compaction: Option<String>,
}

impl Fold {
    /// A turn that began at `at`, as said then.
    pub fn new(at: i64) -> Fold {
        let now = DoingNow {
            stepped: Some(at),
            ..DoingNow::default()
        };
        Fold {
            said: now.clone(),
            now,
            waits: None,
            calls: Vec::new(),
            seen: HashSet::new(),
            shown: None,
            compaction: None,
        }
    }

    /// What it does now, as its events say.
    pub fn now(&self) -> &DoingNow {
        &self.now
    }

    pub fn hear(&mut self, step: Step<'_>, at: i64) {
        self.now.stepped = Some(at);
        match step {
            Step::Reply => self.works(DoingKind::Reply, at),
            Step::Thought => self.works(DoingKind::Think, at),
            Step::Started(started) => self.started(started, at),
            Step::Changed {
                call,
                title,
                status,
                file,
            } => self.changed(call, title, status, file, at),
            Step::Limited(until) => self.now.limit_until = Some(until),
            Step::Said => {}
        }
        self.waits = (self.now != self.said).then(|| self.waits.unwrap_or(at));
    }

    /// What to say at `at`: what it does now, once a change waited its
    /// second; none before, or while nothing changed.
    pub fn say(&mut self, at: i64) -> Option<DoingNow> {
        let since = self.waits?;
        if at < since + EVERY {
            return None;
        }
        let mut said = self.now.clone();
        // A tool call that runs for less than its second yet is folded
        // into what follows it: what it does stays as it was said, the
        // rest is said now, and the call a second later if it still shows,
        // so changes stay a second apart.
        let young = self.shown.is_some()
            && (self.now.doing.as_ref()).is_some_and(|doing| at - doing.since < EVERY);
        if young {
            said.doing.clone_from(&self.said.doing);
        }
        self.waits = young.then_some(at);
        if said == self.said {
            return None;
        }
        self.said = said;
        Some(self.said.clone())
    }

    /// When the change that waits may be said; none while none waits.
    pub fn due(&self) -> Option<i64> {
        self.waits.map(|since| since + EVERY)
    }

    /// It thinks or writes its reply, which ends what it compacted or
    /// waited on.
    fn works(&mut self, what: DoingKind, at: i64) {
        self.shown = None;
        self.goes_on();
        self.show(Doing {
            what,
            title: None,
            since: at,
        });
    }

    fn started(&mut self, started: Started<'_>, at: i64) {
        let Started {
            call,
            kind,
            title,
            file,
            status,
            compacts,
        } = started;
        self.seen.insert(call.to_owned());
        if compacts {
            // A compaction is no doing of its own: the card says it above
            // the doing, which it leaves as it was.
            if runs(status) {
                self.compaction = Some(call.to_owned());
                self.now.compacting = true;
            }
            return;
        }
        let doing = Doing {
            what: kind.into(),
            title: target(kind, title, file),
            since: at,
        };
        if runs(status) {
            self.calls.push(Call {
                id: call.to_owned(),
                kind,
                title: title.to_owned(),
                file: file.map(str::to_owned),
                doing: doing.clone(),
            });
        }
        self.shown = Some(call.to_owned());
        self.goes_on();
        self.show(doing);
    }

    fn changed(
        &mut self,
        call: &str,
        title: Option<&str>,
        status: Option<ToolStatus>,
        file: Option<&str>,
        at: i64,
    ) {
        let ended = status.is_some_and(|status| !runs(status));
        if self.compaction.as_deref() == Some(call) {
            if ended {
                self.compaction = None;
                self.now.compacting = false;
            }
            return;
        }
        if !self.seen.contains(call) {
            // A call it never said started, as the Thread shows it.
            let (kind, title, status) = unstarted(title, status);
            let started = Started {
                call,
                kind,
                title,
                file,
                status,
                compacts: false,
            };
            self.started(started, at);
            return;
        }
        // What a command prints, or a call that moves on to running,
        // changes nothing it does.
        if title.is_none() && file.is_none() && !ended {
            return;
        }
        // One that ended already changes nothing it does.
        let Some(index) = self.calls.iter().position(|one| one.id == call) else {
            return;
        };
        let one = &mut self.calls[index];
        if let Some(title) = title {
            title.clone_into(&mut one.title);
        }
        if let Some(file) = file {
            one.file = Some(file.to_owned());
        }
        one.doing.title = target(one.kind, &one.title, one.file.as_deref());
        let shown = self.shown.as_deref() == Some(call);
        if shown {
            self.now.doing = Some(one.doing.clone());
        }
        if !ended {
            return;
        }
        self.calls.remove(index);
        if !shown {
            return;
        }
        // What it showed ended: it does the latest call that still runs,
        // else its model weighs what came back.
        match self.calls.last() {
            Some(last) => {
                self.shown = Some(last.id.clone());
                self.now.doing = Some(last.doing.clone());
            }
            None => {
                self.shown = None;
                self.show(Doing {
                    what: DoingKind::Think,
                    title: None,
                    since: at,
                });
            }
        }
    }

    /// It does `doing` now; the same kind on the same thing keeps the
    /// time it began.
    fn show(&mut self, doing: Doing) {
        let same = (self.now.doing.as_ref())
            .is_some_and(|now| now.what == doing.what && now.title == doing.title);
        if !same {
            self.now.doing = Some(doing);
        }
    }

    /// The Agent does something new: no compaction runs, and no limit
    /// holds it.
    fn goes_on(&mut self) {
        self.compaction = None;
        self.now.compacting = false;
        self.now.limit_until = None;
    }
}

/// The Threads of a Project at work, each with its running turn and what
/// that does as last said.
pub type AtWork = BTreeMap<ThreadId, (TurnId, DoingNow)>;

/// What every Project's running turns do now, as last said, and who hears
/// it.
pub struct Doings {
    projects: ByProject<AtWork>,
    /// How long a turn says nothing before it shows stuck, in
    /// milliseconds: [`STUCK`], but in a test.
    stuck: i64,
}

impl Default for Doings {
    fn default() -> Doings {
        Doings::stuck_after(Duration::from_millis(STUCK.unsigned_abs()))
    }
}

impl Doings {
    /// With a turn that says nothing shown stuck after `stuck`.
    pub fn stuck_after(stuck: Duration) -> Doings {
        Doings {
            projects: ByProject::default(),
            stuck: i64::try_from(stuck.as_millis()).unwrap_or(i64::MAX),
        }
    }

    /// `now` shows what it shows at `at`: said again after each change of
    /// what a Thread does.
    fn show(&self, now: &mut DoingNow, at: i64) {
        now.shows = shows(now, at, self.stuck);
    }

    /// `turn` of `thread` began: it is what the Thread does now, whatever
    /// turn of it ran before.
    pub fn set(&self, project: ProjectId, thread: ThreadId, turn: TurnId, mut now: DoingNow) {
        self.show(&mut now, banda_kernel::now_ms());
        self.projects.of(project).send_modify(|all| {
            all.insert(thread, (turn, now));
        });
    }

    /// `turn` of `thread` does `now`, unless its Thread's next turn began
    /// already: one handed over still says what it heard before it ends.
    /// When the Thread last stepped never goes back, as a sub-agent's words
    /// may have moved it since ([`Doings::stepped`]).
    pub fn update(&self, project: ProjectId, thread: ThreadId, turn: TurnId, now: DoingNow) {
        self.projects
            .of(project)
            .send_if_modified(|all| match all.get_mut(&thread) {
                Some((of, was)) if *of == turn => {
                    let stepped = was.stepped.max(now.stepped);
                    *was = DoingNow { stepped, ..now };
                    self.show(was, banda_kernel::now_ms());
                    true
                }
                _ => false,
            });
    }

    /// `turn` of `thread` waits on a command in the background: it does
    /// nothing now, and it last stepped never, so no silence of it reads as
    /// an Agent stuck. A limit it waits on and a compaction stay as said,
    /// and what it says next is said as ever.
    pub fn waits(&self, project: ProjectId, thread: ThreadId, turn: TurnId) {
        self.projects
            .of(project)
            .send_if_modified(|all| match all.get_mut(&thread) {
                Some((of, now))
                    if *of == turn && (now.doing.is_some() || now.stepped.is_some()) =>
                {
                    (now.doing, now.stepped) = (None, None);
                    self.show(now, banda_kernel::now_ms());
                    true
                }
                _ => false,
            });
    }

    /// One of `thread`'s sub-agents said something at `at`: the Thread
    /// stepped then, said at most once each [`EVERY`], while a turn of it
    /// is at work. A sub-agent adds no doing of its own (ADR 0103,
    /// decision 8).
    pub fn stepped(&self, project: ProjectId, thread: ThreadId, at: i64) {
        self.projects
            .of(project)
            .send_if_modified(|all| match all.get_mut(&thread) {
                Some((_, now)) if now.stepped.is_none_or(|was| at >= was + EVERY) => {
                    now.stepped = Some(at);
                    self.show(now, at);
                    true
                }
                _ => false,
            });
    }

    /// When the silence of `thread`, among `all` its Project's Threads at
    /// work, makes it stuck, in milliseconds since the epoch: none once
    /// that came, and while nothing of it says when it last stepped.
    fn tires_in(&self, all: &AtWork, thread: ThreadId) -> Option<i64> {
        let at = stepped_in(all, thread)?.saturating_add(self.stuck);
        (at > banda_kernel::now_ms()).then_some(at)
    }

    /// The time came: `turn` of `thread` shows what it shows now, stuck
    /// if it said nothing since ([`Doer::due`]), and is said so.
    pub fn tire(&self, project: ProjectId, thread: ThreadId, turn: TurnId) {
        let at = banda_kernel::now_ms();
        self.projects
            .of(project)
            .send_if_modified(|all| match all.get_mut(&thread) {
                Some((of, now)) if *of == turn => {
                    let was = now.shows;
                    self.show(now, at);
                    now.shows != was
                }
                _ => false,
            });
    }

    /// `turn` of `thread` ended: the Thread does nothing, unless its next
    /// turn began already.
    pub fn end(&self, project: ProjectId, thread: ThreadId, turn: TurnId) {
        self.projects.of(project).send_if_modified(|all| {
            let ended = all.get(&thread).is_some_and(|(of, _)| *of == turn);
            if ended {
                all.remove(&thread);
            }
            ended
        });
    }

    /// What each of `project`'s Threads at work does now, and in which
    /// turn.
    pub fn now(&self, project: ProjectId) -> AtWork {
        self.projects.of(project).borrow().clone()
    }

    /// What `project`'s Threads do now, then each Thread's again as it
    /// changes, until the one hearing lets go. One slow to hear skips to
    /// what is so when it hears again.
    pub fn hear(&self, project: ProjectId) -> Stream {
        // What this one was told, by Thread.
        let mut told = BTreeMap::new();
        let mut all = true;
        self.projects.hear(project, move |at_work| {
            let now: BTreeMap<_, _> = (at_work.iter())
                .map(|(thread, (_, now))| (*thread, now.clone()))
                .collect();
            let threads = news(&told, &now);
            let said = all || !threads.is_empty();
            let piece = said.then(|| serde_json::to_value(ThreadsDoing { all, threads }));
            (told, all) = (now, false);
            piece.and_then(Result::ok)
        })
    }
}

/// When `thread` last stepped, among `all` its Project's Threads at work.
fn stepped_in(all: &AtWork, thread: ThreadId) -> Option<i64> {
    all.get(&thread)?.1.stepped
}

/// What changed from `told` to `now`: each Thread that does something new,
/// then each whose turn ended, with nothing.
fn news(
    told: &BTreeMap<ThreadId, DoingNow>,
    now: &BTreeMap<ThreadId, DoingNow>,
) -> Vec<ThreadDoing> {
    let changed = (now.iter())
        .filter(|(thread, now)| told.get(thread) != Some(now))
        .map(|(thread, now)| ThreadDoing {
            thread: *thread,
            now: now.clone(),
        });
    let ended = (told.keys())
        .filter(|thread| !now.contains_key(thread))
        .map(|thread| ThreadDoing {
            thread: *thread,
            now: DoingNow::default(),
        });
    changed.chain(ended).collect()
}

/// What one running turn does, told to [`Doings`] as it begins and then as
/// it changes, no more than once each [`EVERY`]; let go as the turn ends,
/// its Thread does nothing.
pub struct Doer {
    doings: Arc<Doings>,
    project: ProjectId,
    thread: ThreadId,
    turn: TurnId,
    fold: Fold,
    /// What its Project's Threads do, as it last looked.
    heard: watch::Receiver<AtWork>,
}

impl Doer {
    pub fn new(doings: Arc<Doings>, project: ProjectId, thread: ThreadId, turn: TurnId) -> Doer {
        let fold = Fold::new(banda_kernel::now_ms());
        doings.set(project, thread, turn, fold.now().clone());
        let heard = doings.projects.of(project).subscribe();
        Doer {
            doings,
            project,
            thread,
            turn,
            fold,
            heard,
        }
    }

    /// What comes to an end as its Thread steps at another time than it
    /// last did now: a sub-agent's word moved it, from outside its turn's
    /// loop, so the Thread tires at another time. Asked before
    /// [`Doer::due`], so no step between the two is missed.
    pub fn moved(&self) -> impl Future<Output = ()> + Send + 'static {
        let (mut heard, thread) = (self.heard.clone(), self.thread);
        let was = stepped_in(&heard.borrow(), thread);
        async move {
            let moved = heard.wait_for(|all| stepped_in(all, thread) != was);
            // Never, once nothing says it any more.
            if moved.await.is_err() {
                std::future::pending::<()>().await;
            }
        }
    }

    /// The Harness said `said` in the turn.
    pub fn hear(&mut self, said: &Said) {
        let at = banda_kernel::now_ms();
        self.fold.hear(step(said), at);
        self.say_at(at);
    }

    /// When what waits may be said, or its silence makes its Thread
    /// stuck, whichever is first; none while neither waits.
    pub fn due(&self) -> Option<Instant> {
        let tires = (self.doings).tires_in(&self.heard.borrow(), self.thread);
        let at = self.fold.due().into_iter().chain(tires).min()?;
        let wait = at - banda_kernel::now_ms();
        let wait = Duration::from_millis(u64::try_from(wait).unwrap_or(0));
        Some(Instant::now() + wait)
    }

    /// Says what waits, once its second is up, and that its Thread is
    /// stuck, once it is.
    pub fn say(&mut self) {
        self.say_at(banda_kernel::now_ms());
        self.doings.tire(self.project, self.thread, self.turn);
    }

    fn say_at(&mut self, at: i64) {
        if let Some(now) = self.fold.say(at) {
            self.doings
                .update(self.project, self.thread, self.turn, now);
        }
    }
}

impl Drop for Doer {
    fn drop(&mut self) {
        self.doings.end(self.project, self.thread, self.turn);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    fn started<'a>(call: &'a str, kind: ToolKind, title: &'a str) -> Step<'a> {
        Step::Started(Started {
            call,
            kind,
            title,
            file: None,
            status: ToolStatus::Running,
            compacts: false,
        })
    }

    fn ended(call: &str) -> Step<'_> {
        Step::Changed {
            call,
            title: None,
            status: Some(ToolStatus::Done),
            file: None,
        }
    }

    fn doing(what: DoingKind, title: Option<&str>, since: i64) -> Option<Doing> {
        Some(Doing {
            what,
            title: title.map(str::to_owned),
            since,
        })
    }

    #[test]
    fn what_a_tool_call_works_on_is_its_file_command_query_or_host_in_a_few_words() {
        let cases = [
            (
                ToolKind::Read,
                "Read src/card.ts",
                Some("/w/src/card.ts"),
                Some("card.ts"),
            ),
            (
                ToolKind::Edit,
                "Edit",
                Some("C:\\w\\Row.tsx"),
                Some("Row.tsx"),
            ),
            // Without a file, its title.
            (ToolKind::Read, "List files", None, Some("List files")),
            (ToolKind::Execute, "pnpm test", None, Some("pnpm test")),
            (
                ToolKind::Execute,
                "cd w &&\n  pnpm  test",
                None,
                Some("cd w && pnpm test"),
            ),
            (
                ToolKind::Search,
                "grep -n \"standOf\" src",
                None,
                Some("standOf"),
            ),
            (
                ToolKind::Search,
                "grep -n --include=\"*.rs\" \"standOf\" src",
                None,
                Some("standOf"),
            ),
            (
                ToolKind::Search,
                "Find `src` `**/*.ts`",
                None,
                Some("**/*.ts"),
            ),
            (ToolKind::Search, "Search files", None, Some("Search files")),
            (
                ToolKind::Fetch,
                "Fetch https://docs.rs/tokio/latest",
                None,
                Some("docs.rs"),
            ),
            (
                ToolKind::Fetch,
                "Search \"tokio watch\"",
                None,
                Some("tokio watch"),
            ),
            (ToolKind::Fetch, "Fetch", None, Some("Fetch")),
            (
                ToolKind::Other,
                "Load skill: banda",
                None,
                Some("Load skill: banda"),
            ),
            (ToolKind::Other, "  ", None, None),
        ];
        for (kind, title, file, expected) in cases {
            assert_eq!(
                target(kind, title, file).as_deref(),
                expected,
                "{kind:?} {title}"
            );
        }
        let long = target(ToolKind::Execute, &"x".repeat(80), None).unwrap();
        assert_eq!(long.chars().count(), 60);
        assert!(long.ends_with('…'));
    }

    #[test]
    fn the_fold_says_what_the_turn_does_by_its_events() {
        let mut fold = Fold::new(0);
        let doing_at = |fold: &Fold| fold.now().doing.clone();
        assert_eq!(fold.now().stepped, Some(0), "its start, until it says");
        assert_eq!(doing_at(&fold), None);

        // Each piece of a thought is the same thinking.
        fold.hear(Step::Thought, 10);
        fold.hear(Step::Thought, 20);
        assert_eq!(doing_at(&fold), doing(DoingKind::Think, None, 10));
        assert_eq!(fold.now().stepped, Some(20));

        // A read names its file once its Harness says it, as Claude
        // Code's does, and keeps the time it began.
        fold.hear(started("r", ToolKind::Read, "Read File"), 30);
        let named = Step::Changed {
            call: "r",
            title: Some("Read notes.txt"),
            status: None,
            file: Some("/w/notes.txt"),
        };
        fold.hear(named, 40);
        assert_eq!(
            doing_at(&fold),
            doing(DoingKind::Read, Some("notes.txt"), 30)
        );

        // Two calls at once: the latest shows, and as it ends, the other.
        fold.hear(started("x", ToolKind::Execute, "pnpm test"), 50);
        fold.hear(started("g", ToolKind::Search, "grep \"standOf\""), 60);
        assert_eq!(
            doing_at(&fold),
            doing(DoingKind::Search, Some("standOf"), 60)
        );
        fold.hear(ended("g"), 70);
        assert_eq!(
            doing_at(&fold),
            doing(DoingKind::Execute, Some("pnpm test"), 50)
        );
        // One not shown ends unseen.
        fold.hear(ended("r"), 75);
        assert_eq!(
            doing_at(&fold),
            doing(DoingKind::Execute, Some("pnpm test"), 50)
        );
        // The last ends: its model weighs what came back.
        fold.hear(ended("x"), 80);
        assert_eq!(doing_at(&fold), doing(DoingKind::Think, None, 80));

        // A call that ended as it started is what it did last.
        let done = Step::Started(Started {
            call: "e",
            kind: ToolKind::Edit,
            title: "Edit Row.tsx",
            file: Some("/w/Row.tsx"),
            status: ToolStatus::Done,
            compacts: false,
        });
        fold.hear(done, 90);
        assert_eq!(doing_at(&fold), doing(DoingKind::Edit, Some("Row.tsx"), 90));

        // A call it never said started shows as the Thread shows it.
        let unknown = Step::Changed {
            call: "u",
            title: None,
            status: None,
            file: None,
        };
        fold.hear(unknown, 95);
        assert_eq!(doing_at(&fold), doing(DoingKind::Other, Some("A tool"), 95));
        fold.hear(ended("u"), 97);

        fold.hear(Step::Reply, 100);
        assert_eq!(doing_at(&fold), doing(DoingKind::Reply, None, 100));

        // Anything else it says moves only `stepped`.
        fold.hear(Step::Said, 110);
        assert_eq!(doing_at(&fold), doing(DoingKind::Reply, None, 100));
        assert_eq!(fold.now().stepped, Some(110));
    }

    #[test]
    fn a_compaction_and_a_usage_limit_hold_until_the_agent_goes_on() {
        let mut fold = Fold::new(0);
        fold.hear(started("x", ToolKind::Execute, "pnpm test"), 10);
        let compacts = Step::Started(Started {
            call: "c",
            kind: ToolKind::Think,
            title: "Compact conversation",
            file: None,
            status: ToolStatus::Running,
            compacts: true,
        });
        fold.hear(compacts, 20);
        assert!(fold.now().compacting);
        assert_eq!(
            fold.now().doing,
            doing(DoingKind::Execute, Some("pnpm test"), 10),
            "it leaves the doing as it was"
        );
        fold.hear(ended("c"), 30);
        assert!(!fold.now().compacting);

        // One its Harness never ends goes as the Agent goes on.
        fold.hear(compacts_at("d"), 40);
        fold.hear(Step::Thought, 50);
        assert!(!fold.now().compacting);
        // One that ended as it was said runs no more.
        let compacted = Step::Started(Started {
            call: "e",
            kind: ToolKind::Think,
            title: "Compact conversation",
            file: None,
            status: ToolStatus::Done,
            compacts: true,
        });
        fold.hear(compacted, 55);
        assert!(!fold.now().compacting);

        fold.hear(Step::Limited(9_000), 60);
        assert_eq!(fold.now().limit_until, Some(9_000));
        fold.hear(Step::Said, 70);
        assert_eq!(fold.now().limit_until, Some(9_000), "it still waits");
        fold.hear(Step::Reply, 80);
        assert_eq!(fold.now().limit_until, None, "it went on");
    }

    fn compacts_at(call: &str) -> Step<'_> {
        Step::Started(Started {
            call,
            kind: ToolKind::Think,
            title: "Compact conversation",
            file: None,
            status: ToolStatus::Running,
            compacts: true,
        })
    }

    #[test]
    fn a_change_is_said_a_second_after_the_first_not_yet_said_with_what_is_so_then() {
        let mut fold = Fold::new(0);
        assert_eq!(fold.say(5_000), None, "nothing changed");
        fold.hear(started("r", ToolKind::Read, "Read a.ts"), 100);
        assert_eq!(fold.due(), Some(1_100));
        assert_eq!(fold.say(1_099), None);
        // A read shorter than its second is folded into what follows.
        fold.hear(ended("r"), 300);
        fold.hear(Step::Thought, 400);
        assert_eq!(fold.due(), Some(1_100), "the first change sets the time");
        let said = fold.say(1_100).unwrap();
        assert_eq!(said.doing, doing(DoingKind::Think, None, 300));
        assert_eq!(said.stepped, Some(400));
        assert_eq!((fold.due(), fold.say(1_200)), (None, None));

        // The next change waits its own second, so changes are a second
        // apart at least.
        fold.hear(Step::Said, 1_500);
        assert_eq!(fold.due(), Some(2_500));
        assert_eq!(fold.say(2_499), None);
        assert_eq!(fold.say(2_500).unwrap().stepped, Some(1_500));
    }

    #[test]
    fn a_tool_call_is_said_only_once_it_ran_its_second() {
        let mut fold = Fold::new(0);
        // A read that starts just before a change is due, and ends just
        // after: the rest is said then, and the read never.
        fold.hear(Step::Thought, 1_500);
        fold.hear(started("r", ToolKind::Read, "Read a.ts"), 2_450);
        let said = fold.say(2_500).unwrap();
        assert_eq!(said.doing, None, "what it does stays as it was said");
        assert_eq!(said.stepped, Some(2_450));
        assert_eq!(fold.due(), Some(3_500), "a second after what was said");
        fold.hear(ended("r"), 2_550);
        assert_eq!(fold.say(3_499), None);
        let said = fold.say(3_500).unwrap();
        assert_eq!(said.doing, doing(DoingKind::Think, None, 2_550));

        // One that still runs a second later is said then.
        fold.hear(Step::Said, 4_000);
        fold.hear(started("x", ToolKind::Execute, "pnpm test"), 4_900);
        let said = fold.say(5_000).unwrap();
        assert_eq!(said.doing, doing(DoingKind::Think, None, 2_550));
        assert_eq!(fold.say(5_999), None);
        let said = fold.say(6_000).unwrap();
        assert_eq!(
            said.doing,
            doing(DoingKind::Execute, Some("pnpm test"), 4_900)
        );
        assert_eq!(fold.due(), None);

        // A short call over one that runs on leaves that one as said.
        fold.hear(started("g", ToolKind::Search, "grep \"a\""), 6_500);
        fold.hear(ended("g"), 6_600);
        assert_eq!(
            fold.say(7_500).unwrap().doing,
            doing(DoingKind::Execute, Some("pnpm test"), 4_900)
        );
    }

    async fn next(stream: &mut Stream) -> Value {
        tokio::time::timeout(std::time::Duration::from_secs(5), stream.recv())
            .await
            .expect("a piece in time")
            .expect("the stream goes on")
    }

    #[tokio::test]
    async fn the_stream_says_every_thread_at_once_then_each_change_and_each_end() {
        let doings = Arc::new(Doings::default());
        let project = ProjectId::new();
        let (one, two) = (ThreadId::new(), ThreadId::new());
        let first = Doer::new(doings.clone(), project, one, TurnId::new());

        // A window that comes now hears what is so, all of it.
        let mut heard = doings.hear(project);
        let piece = next(&mut heard).await;
        assert_eq!(piece["all"], json!(true));
        assert_eq!(piece["threads"][0]["thread"], json!(one));
        assert!(piece["threads"][0]["stepped"].is_i64());
        assert!(piece["threads"][0].get("doing").is_none());

        // Then each Thread's as it changes, alone.
        let mut second = Doer::new(doings.clone(), project, two, TurnId::new());
        let piece = next(&mut heard).await;
        assert_eq!(piece["all"], json!(false));
        assert_eq!(piece["threads"].as_array().unwrap().len(), 1);
        assert_eq!(piece["threads"][0]["thread"], json!(two));
        let reading = Step::Started(Started {
            call: "r",
            kind: ToolKind::Read,
            title: "Read a.ts",
            file: Some("/w/a.ts"),
            status: ToolStatus::Running,
            compacts: false,
        });
        second.fold.hear(reading, banda_kernel::now_ms() - EVERY);
        second.say();
        let piece = next(&mut heard).await;
        let said = &piece["threads"][0];
        assert_eq!(
            (&said["thread"], &said["doing"]["what"]),
            (&json!(two), &json!("read"))
        );
        assert_eq!(said["doing"]["title"], json!("a.ts"));
        assert_eq!(
            doings.now(project)[&two].1.doing.as_ref().unwrap().what,
            DoingKind::Read
        );

        // A turn let go: its Thread comes with nothing, and lists nothing.
        drop(first);
        let piece = next(&mut heard).await;
        assert_eq!(
            piece,
            json!({ "all": false, "threads": [{ "thread": one }] })
        );
        assert!(!doings.now(project).contains_key(&one));

        // A later window hears all of it at once again.
        let mut later = doings.hear(project);
        let piece = next(&mut later).await;
        assert_eq!(piece["all"], json!(true));
        assert_eq!(piece["threads"].as_array().unwrap().len(), 1);
        assert_eq!(piece["threads"][0]["doing"]["what"], json!("read"));

        // Another Project hears none of it.
        let mut elsewhere = doings.hear(ProjectId::new());
        assert_eq!(
            next(&mut elsewhere).await,
            json!({ "all": true, "threads": [] })
        );
    }

    #[test]
    fn a_turn_that_ends_after_its_threads_next_began_leaves_the_next_as_it_is() {
        let doings = Arc::new(Doings::default());
        let (project, thread) = (ProjectId::new(), ThreadId::new());
        let mut before = Doer::new(doings.clone(), project, thread, TurnId::new());
        let next = TurnId::new();
        let after = Doer::new(doings.clone(), project, thread, next);
        // What the turn handed over still says changes nothing of the next.
        before
            .fold
            .hear(Step::Thought, banda_kernel::now_ms() - EVERY);
        before.say();
        let now = || doings.now(project).get(&thread).cloned();
        let begun = DoingNow {
            shows: Some(Shows::Doing),
            ..after.fold.now().clone()
        };
        assert_eq!(now(), Some((next, begun.clone())));
        drop(before);
        assert_eq!(now(), Some((next, begun)));
        drop(after);
        assert!(doings.now(project).is_empty());
    }

    #[test]
    fn a_sub_agents_words_move_when_the_thread_stepped_once_a_second_and_never_back() {
        let doings = Arc::new(Doings::default());
        let (project, thread, turn) = (ProjectId::new(), ThreadId::new(), TurnId::new());
        let stepped = || doings.now(project)[&thread].1.stepped.unwrap();
        // No turn at work: nothing to move.
        doings.stepped(project, thread, 5);
        assert!(doings.now(project).is_empty());
        let begun = DoingNow {
            stepped: Some(1000),
            ..DoingNow::default()
        };
        doings.set(project, thread, turn, begun.clone());
        doings.stepped(project, thread, 1999);
        assert_eq!(stepped(), 1000, "within a second of the last");
        doings.stepped(project, thread, 2000);
        assert_eq!(stepped(), 2000);
        // The turn's own, said later from an older fold, keeps the newer.
        let said = DoingNow {
            doing: doing(DoingKind::Read, Some("a.ts"), 1500),
            stepped: Some(1500),
            ..DoingNow::default()
        };
        doings.update(project, thread, turn, said);
        let now = &doings.now(project)[&thread].1;
        assert_eq!(now.stepped, Some(2000));
        assert_eq!(now.doing, doing(DoingKind::Read, Some("a.ts"), 1500));
    }

    /// What a Thread at work shows is said once, the first that holds
    /// (ADR 0169, decision 1): a limit, then silence, then a compaction,
    /// then what its turn does.
    #[test]
    fn what_a_thread_at_work_shows_is_the_first_that_holds() {
        let all = DoingNow {
            doing: doing(DoingKind::Read, Some("a.ts"), 0),
            stepped: Some(0),
            compacting: true,
            limit_until: Some(9),
            shows: None,
        };
        assert_eq!(shows(&all, STUCK, STUCK), Some(Shows::Limit));
        let quiet = DoingNow {
            limit_until: None,
            ..all
        };
        assert_eq!(shows(&quiet, STUCK, STUCK), Some(Shows::Stuck));
        assert_eq!(shows(&quiet, STUCK - 1, STUCK), Some(Shows::Compacting));
        let works = DoingNow {
            compacting: false,
            ..quiet
        };
        assert_eq!(shows(&works, STUCK - 1, STUCK), Some(Shows::Doing));
        // One that waits on a command in the background last stepped
        // never: its silence is no Agent stuck.
        let waits = DoingNow {
            stepped: None,
            ..works
        };
        assert_eq!(shows(&waits, i64::MAX, STUCK), Some(Shows::Doing));
        // One that says nothing of what it does shows nothing.
        assert_eq!(shows(&DoingNow::default(), 0, STUCK), None);
    }

    /// The clock is the engine's (ADR 0169, decision 3): a Thread that
    /// says nothing is said stuck as its time comes, once, and works
    /// again as it says something.
    #[test]
    fn a_thread_that_says_nothing_is_said_stuck_as_its_time_comes() {
        let doings = Arc::new(Doings::default());
        let (project, thread, turn) = (ProjectId::new(), ThreadId::new(), TurnId::new());
        let shown = || doings.now(project)[&thread].1.shows;
        let tires = |doings: &Doings| doings.tires_in(&doings.now(project), thread);
        let mut heard = doings.projects.of(project).subscribe();
        let at = banda_kernel::now_ms();
        let begun = |stepped| DoingNow {
            stepped: Some(stepped),
            ..DoingNow::default()
        };
        doings.set(project, thread, turn, begun(at));
        assert_eq!(shown(), Some(Shows::Doing));
        assert_eq!(tires(&doings), Some(at + STUCK));
        // Before its time, and of a turn that is not its own: nothing.
        heard.borrow_and_update();
        doings.tire(project, thread, turn);
        doings.tire(project, thread, TurnId::new());
        assert!(!heard.has_changed().unwrap());

        // It stepped three minutes ago, less a margin a slow machine's
        // clock does not cross before it is read: once the margin is
        // gone, stuck, said once, with no time left to wait for (#2488).
        let margin = 500;
        doings.set(
            project,
            thread,
            turn,
            begun(banda_kernel::now_ms() - STUCK + margin),
        );
        assert_eq!(shown(), Some(Shows::Doing));
        heard.borrow_and_update();
        std::thread::sleep(Duration::from_millis(margin.unsigned_abs() + 5));
        assert_eq!(tires(&doings), None);
        doings.tire(project, thread, turn);
        assert_eq!(shown(), Some(Shows::Stuck));
        assert!(heard.has_changed().unwrap());
        heard.borrow_and_update();
        doings.tire(project, thread, turn);
        assert!(!heard.has_changed().unwrap());

        // A sub-agent's word, or its own, and it works again.
        doings.stepped(project, thread, banda_kernel::now_ms());
        assert_eq!(shown(), Some(Shows::Doing));
        assert!(tires(&doings).is_some());
        // Waiting on a command in the background, it never tires.
        doings.waits(project, thread, turn);
        assert_eq!(tires(&doings), None);
        assert_eq!(shown(), None);
        // A time too long to add up is never.
        let never = Doings::stuck_after(Duration::MAX);
        never.set(project, thread, turn, begun(at));
        assert_eq!(tires(&never), Some(i64::MAX));
    }

    /// A sub-agent's word moves when its Thread stepped from outside its
    /// turn's loop: the loop wakes by it, and waits for the new time.
    #[tokio::test]
    async fn a_turns_loop_wakes_as_a_sub_agents_word_moves_when_it_tires() {
        let doings = Arc::new(Doings::default());
        let (project, thread) = (ProjectId::new(), ThreadId::new());
        let doer = Doer::new(doings.clone(), project, thread, TurnId::new());
        let moved = doer.moved();
        let before = doer.due().unwrap();
        doings.stepped(project, thread, banda_kernel::now_ms() + EVERY);
        tokio::time::timeout(Duration::from_secs(1), moved)
            .await
            .expect("the loop wakes");
        // Looked at, it waits for the next change, and for the later time.
        let again = doer.moved();
        assert!(doer.due().unwrap() > before);
        let waits = tokio::time::timeout(Duration::from_millis(20), again).await;
        assert!(waits.is_err(), "it did not step since it looked");
        // What another Thread does wakes no one.
        let other = doer.moved();
        doings.set(project, ThreadId::new(), TurnId::new(), DoingNow::default());
        let waits = tokio::time::timeout(Duration::from_millis(20), other).await;
        assert!(waits.is_err(), "another Thread's doing is not its own");
    }
}
