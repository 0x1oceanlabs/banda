//! The terminal module: programs a Person runs in a terminal, such as a
//! shell or a Harness's sign-in (ADR 0004).
//!
//! The engine runs each program on a PTY in the Project's folder, keeps what
//! it printed in memory, and lets windows watch it as a stream: none of it
//! goes to the event log, which keeps the work, and a restart ends every
//! terminal. Only a Person runs a terminal (the `Run` right): an Agent runs
//! programs through its Harness, under its Thread's mode.
//!
//! Windows has neither terminals nor servers yet (ADR 0090): a ConPTY comes
//! with its step 7, and Windows' own tables of sockets and processes with
//! its step 8. Until then `open`, `ports` and `stop_server` refuse there
//! and say so.

mod agent_pane;
#[cfg(unix)]
mod calls;
pub mod model;
pub use agent_pane::AGENT_PANES;
pub mod settings;

#[cfg(unix)]
mod front;
#[cfg(unix)]
mod handover;
#[cfg(unix)]
pub use handover::Handover;
#[cfg(unix)]
mod history;
#[cfg(unix)]
mod marks;
#[cfg(unix)]
mod servers;
mod shell;
mod shown;
#[cfg(unix)]
mod terminal;
#[cfg(not(unix))]
mod windows;
#[cfg(not(unix))]
pub use windows::{NO_SERVERS, NO_TERMINALS};

use banda_kernel::{
    Call, Hands, Kind, Module, ModuleProject, Nothing, ProjectId, Refusal, Right, Stream,
};
use banda_look::OneFile;
use model::{Calls, Open, Piece, Running, Servers, Size, TerminalId, Watch};
use serde::{Deserialize, Serialize};
use serde_json::Value;
#[cfg(unix)]
use servers::Scanner;
use std::collections::hash_map::Entry;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock};
#[cfg(unix)]
use terminal::Terminal;
use tokio::sync::{mpsc, watch};
use ts_rs::TS;
use uuid::Uuid;
#[cfg(not(unix))]
use windows::Terminal;

/// What a terminal starts with: what its window asked, where, and Banda's
/// shell integration when its settings let it.
#[cfg_attr(
    not(unix),
    expect(dead_code, reason = "Windows starts no terminal yet (ADR 0090)")
)]
pub(crate) struct Start<'a> {
    pub open: Open,
    /// Its folder, where it is not the Project's.
    pub folder: Option<PathBuf>,
    pub integration: Option<&'a shell::Integration>,
    /// How long a command runs before its end calls; zero for never.
    pub notify_after: std::time::Duration,
}

/// The module's settings file in `~/.config/banda` (ADR 0016): how the
/// terminal writes, which the look resolves for the window (ADR 0047).
/// How a terminal is drawn is the device's (ADR 0101, decision 3).
pub const SETTINGS: [banda_look::SettingsFile; 1] =
    [banda_look::SettingsFile::of::<settings::TerminalSettings>()
        .class(banda_look::Class::Device, &[])];

/// The most a window types at once.
const AT_ONCE: usize = 64 * 1024;

#[derive(Default)]
pub struct Terminals {
    /// Every Project's open terminals: each Project's `running` counts
    /// its own.
    open: Opened,
    /// The terminals a line was typed into, each once while the engine
    /// runs: a window that still holds the line, as another device's that
    /// shows the Pane later, types it into no second shell (ADR 0151).
    lines: Mutex<HashSet<TerminalId>>,
    /// Ticks as a terminal opens or closes, or a program comes to its
    /// front or leaves it, so each Project's `running` counts again.
    fronts: watch::Sender<()>,
    /// The servers started in Banda, a terminal's or an Agent's (ADR 0044).
    #[cfg(unix)]
    servers: Arc<Scanner>,
    /// Told how many terminals are open and when a key reached one, so
    /// the engine restarts on a new copy only with none (ADR 0119,
    /// decision 3).
    hands: Hands,
    /// The folder of its settings files, `~/.config/banda`; none in a
    /// test, whose shells start as Banda's defaults say.
    config: Option<PathBuf>,
    /// Banda's shell integration, once its files are written.
    integration: Option<shell::Integration>,
    /// The terminals the engine before handed over, and how this one
    /// hands its own to the next (ADR 0175, decision 5).
    #[cfg(unix)]
    handover: Option<Handover>,
}

impl Terminals {
    pub fn new() -> Self {
        Self::default()
    }

    /// Tells `hands` how many terminals are open and how many run a
    /// command, on each change, and when a key reaches one. Counted from the runtime it is built in.
    pub fn held_in(mut self, hands: Hands) -> Self {
        self.hands = hands.clone();
        let open = self.open.clone();
        let mut fronts = self.fronts.subscribe();
        if let Ok(runtime) = tokio::runtime::Handle::try_current() {
            runtime.spawn(async move {
                loop {
                    let (open_now, running) = in_hand(&open.lock().unwrap());
                    hands.terminals(open_now, running);
                    if fronts.changed().await.is_err() {
                        return;
                    }
                }
            });
        }
        self
    }

    /// Takes up, as each Project opens, the terminals `handover` brings
    /// from the engine before, and gives it the open ones for the next.
    #[cfg(unix)]
    pub fn handed_by(mut self, handover: Handover) -> Self {
        handover.given(self.open.clone());
        self.handover = Some(handover);
        self
    }

    /// Reads its settings files in `config`, `~/.config/banda`: each new
    /// shell reads `terminal.toml` as it starts.
    pub fn config_in(self, config: PathBuf) -> Self {
        Self {
            config: Some(config),
            ..self
        }
    }

    /// Writes Banda's shell integration into `folder`, for each shell the
    /// settings let it mark (#1833). Where they cannot be written, shells
    /// start as they would, and the log says why.
    pub fn shells_in(self, folder: PathBuf) -> Self {
        let integration = shell::Integration::written_in(folder)
            .inspect_err(
                |error| tracing::warn!(%error, "the shell integration could not be written"),
            )
            .ok();
        Self {
            integration,
            ..self
        }
    }

    /// This machine's `terminal.toml`, for an engine that keeps settings.
    fn terminal_file(&self) -> Option<PathBuf> {
        (self.config.as_ref()).map(|config| config.join(settings::TerminalSettings::NAME))
    }

    /// The shell integration, while `terminal.toml` lets it.
    fn integration(&self) -> Option<&shell::Integration> {
        let on = (self.terminal_file()).is_none_or(|file| settings::shell_integration(&file));
        self.integration.as_ref().filter(|_| on)
    }

    /// How long a command runs before its end calls (ADR 0161, decision
    /// 2), as `terminal.toml` says now.
    fn notify_after(&self) -> std::time::Duration {
        settings::notify_after(self.terminal_file().as_deref())
    }

    fn find(&self, project: ProjectId, id: TerminalId) -> Result<Arc<Terminal>, Refusal> {
        self.open
            .lock()
            .unwrap()
            .get(&id)
            .filter(|t| t.project() == project)
            .cloned()
            .ok_or_else(|| {
                Refusal::not_found("This terminal is gone: it was closed, or Banda stopped.")
            })
    }
}

banda_kernel::methods! {
    Terminals(Call) as "TerminalMethods" in "terminal/" {
        /// Starts a program on a PTY, or again once it ended; one that runs
        /// stays as it is.
        call open(Open) -> (), Run;
        /// What the Person types. A session's writes and sizes to one
        /// terminal run in the order it sent them, so it sends the next
        /// before the last answers, once the terminal's `watch` said so
        /// (`in_order`).
        call write(Write) -> (), Run;
        /// The size a window gives it, in its order among the writes.
        call resize(Resize) -> (), Run;
        /// Stops the program and what it started.
        call close(One) -> (), Run;
        /// The screen so far, then what it prints, then how it ended.
        /// A window that says what it drew `after` a reconnect hears
        /// only what came since, while the terminal keeps it. Watching
        /// shows what a Person types, such as a sign-in's code.
        // It needs Run, for what the screen shows, and only reads it.
        stream watch(Watch) -> Piece, Run, read;
        /// The Project's servers, then their list again each time it
        /// changes: what a terminal or an Agent started that listens on
        /// this computer (ADR 0044). One who only reads, a viewer, is
        /// told each program by its name alone (#3418).
        stream ports(Nothing) -> Servers, Read;
        /// The Project's servers now, said once, as `ports` says them.
        call servers(Nothing) -> Servers, Read;
        /// Stops a server of the Project's, and what it started.
        call stop_server(StopServer) -> (), Run;
        /// How many of the Project's terminals run a program in front,
        /// then that again each time it changes, so a machine's update can
        /// wait while one does (ADR 0106, decision 4).
        stream running(Nothing) -> Running, Read;
        /// The Project's terminals that call their Person or say they
        /// work, then that again each time it changes (ADR 0161): what the
        /// window tells the Person of, as it does an Agent's call. A call's
        /// words are what a program printed, so it needs Run, as `watch`.
        stream calls(Nothing) -> Calls, Run, read;
        /// The Person saw this terminal: its call is taken back.
        call seen(One) -> (), Run;
    }
}

#[derive(Deserialize, TS, schemars::JsonSchema)]
#[ts(export_to = "terminal/")]
struct One {
    terminal: TerminalId,
}

#[derive(Deserialize, TS, schemars::JsonSchema)]
#[ts(export_to = "terminal/")]
struct Write {
    terminal: TerminalId,
    data: String,
}

#[derive(Deserialize, TS, schemars::JsonSchema)]
#[ts(export_to = "terminal/")]
// Windows refuses it unread (ADR 0090, step 8).
#[cfg_attr(not(unix), allow(dead_code))]
struct StopServer {
    port: u16,
    process: u32,
}

#[derive(Deserialize, TS, schemars::JsonSchema)]
#[ts(export_to = "terminal/")]
struct Resize {
    terminal: TerminalId,
    size: Size,
}

/// What `now` makes of `changes`, then that again each time they tick and
/// it differs, until the window lets go. One answer waits at a time; a
/// newer one follows it.
fn follow<V, T>(
    mut changes: watch::Receiver<V>,
    mut now: impl FnMut(&V) -> T + Send + 'static,
) -> Stream
where
    V: Clone + Send + Sync + 'static,
    T: Serialize + PartialEq + Send + 'static,
{
    let (say, heard) = mpsc::channel(1);
    tokio::spawn(async move {
        let mut told = None;
        loop {
            // A copy, so the watch is not held while `now` takes its locks.
            let value = changes.borrow_and_update().clone();
            let answer = now(&value);
            if told.as_ref() != Some(&answer) {
                let Ok(said) = serde_json::to_value(&answer) else {
                    return;
                };
                if say.send(said).await.is_err() {
                    return;
                }
                told = Some(answer);
            }
            tokio::select! {
                changed = changes.changed() => if changed.is_err() {
                    return;
                },
                () = say.closed() => return,
            }
        }
    });
    heard
}

/// What the Person has in hand, in every Project: how many terminals are
/// open whose program has not ended and would end with the engine (a
/// holder's go on), and how many run a command in front, held ones too,
/// which Quit asks about (ADR 0175, decision 9).
/// Takes `terminal` out of those open, when it is `project`'s.
fn taken(
    open: &Mutex<HashMap<TerminalId, Arc<Terminal>>>,
    project: ProjectId,
    terminal: TerminalId,
) -> Option<Arc<Terminal>> {
    match open.lock().unwrap().entry(terminal) {
        Entry::Occupied(found) if found.get().project() == project => Some(found.remove()),
        _ => None,
    }
}

fn in_hand(open: &HashMap<TerminalId, Arc<Terminal>>) -> (usize, usize) {
    (open.values()).fold((0, 0), |(open, running), terminal| {
        let ends = !terminal.ended() && !terminal.outlives();
        (
            open + usize::from(ends),
            running + usize::from(terminal.runs_a_program()),
        )
    })
}

/// How many of `project`'s terminals run a program in front.
fn count(open: &HashMap<TerminalId, Arc<Terminal>>, project: ProjectId) -> Running {
    let terminals = (open.values())
        .filter(|terminal| terminal.project() == project && terminal.runs_a_program())
        .count();
    Running {
        terminals: u32::try_from(terminals).unwrap_or(u32::MAX),
    }
}

/// What `project`'s terminals call for, as `terminal.calls` says it: now,
/// then again each time it changes.
fn calls_of(open: Opened, fronts: watch::Receiver<()>, project: ProjectId) -> Stream {
    follow(fronts, move |()| calling(&open.lock().unwrap(), project))
}

/// What each Project's terminals call for, as `terminal.calls` says it,
/// for each Person's inbox in the engine's own process (P4-5b): the
/// terminal part says where it keeps them as it is built.
#[derive(Clone, Default)]
pub struct HeardCalls(Arc<OnceLock<(Opened, watch::Receiver<()>)>>);

/// Every Project's open terminals, by their IDs.
type Opened = Arc<Mutex<HashMap<TerminalId, Arc<Terminal>>>>;

impl HeardCalls {
    /// Hears what `terminals` keeps. The first holds: an engine builds one.
    pub fn by(&self, terminals: &Terminals) {
        let _ = (self.0).set((terminals.open.clone(), terminals.fronts.subscribe()));
    }

    /// What `project`'s terminals call for, as [`Terminals`] says it in
    /// `terminal.calls`; none before the part is built.
    pub fn hear(&self, project: ProjectId) -> Option<Stream> {
        let (open, fronts) = self.0.get()?;
        Some(calls_of(open.clone(), fronts.clone(), project))
    }
}

/// `project`'s terminals that call, work or run a command, in the order
/// of their IDs.
fn calling(open: &HashMap<TerminalId, Arc<Terminal>>, project: ProjectId) -> Calls {
    let mut terminals: Vec<_> = (open.iter())
        .filter(|(_, terminal)| terminal.project() == project)
        .filter_map(|(id, terminal)| terminal.calling(*id))
        .collect();
    terminals.sort_by_key(|calling| calling.terminal);
    Calls { terminals }
}

fn allowed(size: Size) -> Result<(), Refusal> {
    match size.fits() {
        true => Ok(()),
        false => Err(Refusal::invalid(
            "A terminal has 1 to 1000 columns and 1 to 500 rows.",
        )),
    }
}

#[async_trait::async_trait]
impl Module for Terminals {
    fn name(&self) -> &'static str {
        "terminal"
    }

    fn manifest(&self) -> &'static str {
        include_str!("../../app.toml")
    }

    fn migrations(&self) -> &'static [&'static str] {
        &[shown::MIGRATION, shown::STOPPING]
    }

    fn right(&self, method: &str) -> Option<Right> {
        Self::method_right(method)
    }

    fn kind(&self, method: &str) -> Option<Kind> {
        Self::method_kind(method)
    }

    /// What the Person types into one terminal lands in the order typed,
    /// and a size among it where it was given; each open terminal's apart,
    /// so a program that reads nothing holds up no other terminal's keys.
    /// A terminal's `watch` says so (`Piece::Snapshot`'s `in_order`).
    fn in_order(&self, method: &str, params: &Value) -> Option<Uuid> {
        if !matches!(method, "write" | "resize") {
            return None;
        }
        let terminal = TerminalId::deserialize(params.get("terminal")?).ok()?;
        let open = self.open.lock().unwrap().contains_key(&terminal);
        open.then(|| terminal.into())
    }

    async fn call(&self, call: Call, method: &str, params: Value) -> Result<Value, Refusal> {
        self.dispatch(call, method, params).await
    }

    async fn stream(&self, call: Call, method: &str, params: Value) -> Result<Stream, Refusal> {
        self.dispatch_stream(call, method, params).await
    }

    /// The Project's terminals the engine before handed over run on here,
    /// and a terminal no Pane shows any more stops (`shown`).
    async fn opened(&self, project: ModuleProject) -> Result<(), banda_kernel::Error> {
        let open = self.open.clone();
        let fronts = self.fronts.clone();
        let stop = move |project: ProjectId, terminal: TerminalId| {
            if let Some(gone) = taken(&open, project, terminal) {
                gone.close();
                fronts.send_replace(());
            }
        };
        self.adopt(&project);
        let filter = project.hears(shown::HEARD)?;
        if let Some(heard) = project.listen_to_machine(shown::HEARD, filter).await? {
            tokio::spawn(shown::follow(heard, stop));
        }
        Ok(())
    }

    async fn can_move(&self, project: ModuleProject) -> Result<(), Refusal> {
        if self
            .open
            .lock()
            .unwrap()
            .values()
            .any(|terminal| terminal.project() == project.id())
        {
            return Err(Refusal::conflict(
                "Close the open terminals in this Project before moving its folder.",
            ));
        }
        Ok(())
    }

    /// A removed Project's programs stop, as `close` stops one.
    async fn closing(&self, project: ModuleProject) {
        let closed: Vec<_> = (self.open.lock().unwrap())
            .extract_if(|_, terminal| terminal.project() == project.id())
            .map(|(_, terminal)| terminal)
            .collect();
        for terminal in closed {
            terminal.close();
        }
    }
}

impl Terminals {
    /// The Project's terminals the engine before handed over run on here.
    #[cfg(unix)]
    fn adopt(&self, project: &ModuleProject) {
        let Some(handover) = &self.handover else {
            return;
        };
        let handed = handover.take(project.id());
        if handed.is_empty() {
            return;
        }
        let mut open = self.open.lock().unwrap();
        for handed in handed {
            let id = handed.identity.terminal;
            open.insert(id, Terminal::adopt(handed, self.fronts.clone()));
        }
        drop(open);
        self.fronts.send_replace(());
    }

    #[cfg(not(unix))]
    fn adopt(&self, _: &ModuleProject) {}

    async fn open(&self, call: Call, mut open: Open) -> Result<(), Refusal> {
        allowed(open.size)?;
        let project = call.project();
        // A line to type is a new shell's, and one it only shows: the
        // Enter is the Person's (ADR 0151, decision 2).
        let line = open.line.take();
        if let Some(line) = &line {
            agent_pane::plain(line)?;
        }
        let integration = self.integration();
        let notify_after = self.notify_after();
        let mut open_now = self.open.lock().unwrap();
        let ended = match open_now.get(&open.terminal) {
            Some(found) if found.project() != project.id() => {
                return Err(Refusal::conflict(
                    "That terminal ID is taken: open a new terminal.",
                ));
            }
            Some(found) if !found.ended() => return Ok(()),
            found => found.cloned(),
        };
        let id = open.terminal;
        // A new shell here starts where the one that ended was (#1479).
        let folder = ended.as_ref().and_then(|ended| ended.folder());
        let start = Start {
            open,
            folder,
            integration,
            notify_after,
        };
        let started =
            Terminal::start(project, start, self.fronts.clone()).map_err(Refusal::invalid)?;
        open_now.insert(id, started.clone());
        drop(open_now);
        // A program opened as a terminal's own runs in front from now.
        self.fronts.send_replace(());
        if let Some(ended) = ended {
            ended.close();
        }
        if let Some(line) = line
            && self.lines.lock().unwrap().insert(id)
        {
            tokio::spawn(started.type_at_prompt(line));
        }
        Ok(())
    }

    async fn write(&self, call: Call, Write { terminal, data }: Write) -> Result<(), Refusal> {
        if data.len() > AT_ONCE {
            return Err(Refusal::invalid("Type at most 64 KB at once."));
        }
        let terminal = self.find(call.project().id(), terminal)?;
        self.hands.typed(banda_kernel::now_ms());
        terminal.write(&data).await.map_err(Refusal::conflict)
    }

    async fn resize(&self, call: Call, Resize { terminal, size }: Resize) -> Result<(), Refusal> {
        allowed(size)?;
        let terminal = self.find(call.project().id(), terminal)?;
        terminal.resize(size).await.map_err(Refusal::conflict)
    }

    async fn close(&self, call: Call, One { terminal }: One) -> Result<(), Refusal> {
        if let Some(closed) = taken(&self.open, call.project().id(), terminal) {
            closed.close();
        }
        Ok(())
    }

    async fn watch(&self, call: Call, watch: Watch) -> Result<Stream, Refusal> {
        let terminal = self.find(call.project().id(), watch.terminal)?;
        Ok(terminal.watch(watch.after))
    }

    async fn running(&self, call: Call, _: Nothing) -> Result<Stream, Refusal> {
        let project = call.project().id();
        let open = self.open.clone();
        let fronts = self.fronts.subscribe();
        Ok(follow(fronts, move |()| {
            count(&open.lock().unwrap(), project)
        }))
    }

    async fn calls(&self, call: Call, _: Nothing) -> Result<Stream, Refusal> {
        let project = call.project().id();
        Ok(calls_of(
            self.open.clone(),
            self.fronts.subscribe(),
            project,
        ))
    }

    async fn seen(&self, call: Call, One { terminal }: One) -> Result<(), Refusal> {
        self.find(call.project().id(), terminal)?.seen();
        Ok(())
    }

    #[cfg(unix)]
    async fn ports(&self, call: Call, _: Nothing) -> Result<Stream, Refusal> {
        // Asked as it opens: the stream keeps no hold of the Project.
        let whole = call.allowed(Right::Write).await.is_ok();
        Ok(self.servers.stream(call.project().id(), whole))
    }

    #[cfg(not(unix))]
    async fn ports(&self, _: Call, _: Nothing) -> Result<Stream, Refusal> {
        Err(Refusal::invalid(windows::NO_SERVERS))
    }

    #[cfg(unix)]
    async fn servers(&self, call: Call, _: Nothing) -> Result<Servers, Refusal> {
        let whole = call.allowed(Right::Write).await.is_ok();
        Ok(servers::now(call.project().id(), whole).await)
    }

    #[cfg(not(unix))]
    async fn servers(&self, _: Call, _: Nothing) -> Result<Servers, Refusal> {
        Err(Refusal::invalid(windows::NO_SERVERS))
    }

    #[cfg(unix)]
    async fn stop_server(
        &self,
        call: Call,
        StopServer { port, process }: StopServer,
    ) -> Result<(), Refusal> {
        let project = call.project().id();
        // It may have ended since, and its number name another process.
        let still = (servers::look().await).into_iter().any(|found| {
            found.project == project && found.server.port == port && found.server.process == process
        });
        if !still {
            return Err(Refusal::not_found("This server is no longer running."));
        }
        let terminals: Vec<u32> = (self.open.lock().unwrap().values())
            .filter_map(|terminal| terminal.program)
            .collect();
        servers::stop(process, &terminals).await;
        Ok(())
    }

    #[cfg(not(unix))]
    async fn stop_server(&self, _: Call, _: StopServer) -> Result<(), Refusal> {
        Err(Refusal::invalid(windows::NO_SERVERS))
    }
}
