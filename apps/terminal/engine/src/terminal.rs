//! One terminal: a program on a PTY, what it printed, and who watches it.
//!
//! The program starts in its Project's environment (ADR 0084), which hands
//! back the terminal and the handle that stops the program and what it
//! started: on Unix the session and the process group it leads. A close
//! asks all in its session to stop, a hangup and a request on Unix, then
//! kills what runs a second later (#464). Once the program ended, it is
//! held till its session is empty or the terminal closes, so a job it left
//! stops with the close too. When the engine stops, the PTY closes and the
//! program hears the hangup; where the terminals' holder runs it, the
//! engine after a planned restart takes it up instead, as it was
//! ([`crate::handover`], ADR 0175).

use crate::Start;
use crate::calls::Calls;
use crate::front::{Front, program_of};
use crate::handover::{Record, unread_from};
use crate::history::{Decoder, History, Since};
use crate::marks::{Heard, Marks};
use crate::model::{Calling, Drawn, Ended, Piece, Size, TerminalId, Title};
use crate::servers::TERMINAL_VARIABLE;
use banda_kernel::{
    KeptTerminal, ModuleProject, PANE_VARIABLE, Program, ProjectId, PtyControl, Started, Stream,
    project_env,
};
use std::collections::BTreeMap;
use std::os::unix::process::ExitStatusExt;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};

/// What a terminal's program prints, as the terminal reads it.
type Output = Box<dyn AsyncRead + Send + Unpin>;
use tokio::sync::{Notify, mpsc, watch};
use tokio::task::JoinHandle;

/// How long a closed program has to stop before it is killed.
const GRACE: Duration = Duration::from_secs(1);
/// How long what a program printed may still come after it ended: a
/// program it started may hold the PTY open.
const LAST_WORDS: Duration = Duration::from_millis(200);
/// How long typing may wait for a program that does not read.
const TYPING: Duration = Duration::from_secs(5);
/// When, after a shell printed, its terminal looks what runs in front: a
/// command typed has mostly started at the first, and one whose shell is
/// slow to start it at the second.
const LOOKS: [Duration; 2] = [Duration::from_millis(250), Duration::from_secs(1)];

/// How long a command runs before its terminal says it runs: one as short
/// as `ls` moves nothing in a window.
const RUNS_AFTER_MS: i64 = 1000;

/// How long a program prints nothing before its prompt is taken to stand.
const QUIET: Duration = Duration::from_millis(150);
/// How long a line waits for a prompt at most.
const PROMPT: Duration = Duration::from_secs(3);
/// How long a shell Banda marks has to say its first mark: one that says
/// none by then, as one whose files started another shell, is taken as
/// one that marks nothing.
const MARKS_WITHIN: Duration = Duration::from_secs(1);

pub struct Terminal {
    pub project: ProjectId,
    /// Its program's number, as it started: the engine's child, or its
    /// holder's (ADR 0175).
    pub program: Option<u32>,
    input: tokio::sync::Mutex<Box<dyn AsyncWrite + Send + Unpin>>,
    control: Arc<dyn PtyControl>,
    /// Asks the program to stop: what waits for it stops it.
    closing: Notify,
    now: Mutex<Now>,
    /// Ticks at every change, so watchers look again.
    changed: watch::Sender<()>,
    /// The module's, shared by every terminal: ticks as a program comes
    /// to the front or leaves it, as what it calls for changes, and as
    /// the terminal ends or closes, so `running` and `calls` say again.
    fronts: watch::Sender<()>,
    /// Its shell was started to mark its prompts (OSC 133).
    marked: bool,
    /// Its header follows what runs in front: a shell's, the Person's or
    /// one Banda marks.
    follows: bool,
    /// How long a command runs before its end calls (ADR 0161, decision
    /// 2); zero for never.
    notify_after: Duration,
    /// The program it was opened with, as a header names it: what its
    /// calls are said about while no look names another.
    opened: Option<String>,
}

#[derive(Default)]
struct Now {
    history: History,
    /// Whether its shell stands at its prompt, once its marks said
    /// (OSC 133).
    prompt: Option<bool>,
    /// What it calls its Person for (ADR 0161).
    calls: Calls,
    size: Size,
    ended: Option<Ended>,
    title: Option<Title>,
    /// Whether a program runs in front: the one it was opened with, or
    /// one its shell started, as the shell's last look saw.
    program: bool,
    closed: bool,
    /// How many bytes of its program's output are in `history`.
    read: u64,
    /// Since when its shell's command runs, as its marks said.
    running: Option<Instant>,
}

impl Terminal {
    /// Starts `open.program`, or the Person's shell, in `project`'s
    /// folder and environment. It ticks `fronts` as a program comes to its
    /// front or leaves it, and as it ends or closes.
    pub fn start(
        project: &ModuleProject,
        Start {
            open,
            folder,
            integration,
            notify_after,
        }: Start<'_>,
        fronts: watch::Sender<()>,
    ) -> Result<Arc<Terminal>, String> {
        let mut env = BTreeMap::from([
            ("TERM".to_owned(), "xterm-256color".to_owned()),
            ("COLORTERM".to_owned(), "truecolor".to_owned()),
        ]);
        // What it carries tells its servers (ADR 0044, decision 2).
        env.extend(open.env.clone());
        env.extend(project_env(project.id()).map(|(key, id)| (key.to_owned(), id)));
        env.insert(TERMINAL_VARIABLE.to_owned(), open.terminal.to_string());
        if let Some(pane) = open.pane {
            env.insert(PANE_VARIABLE.to_owned(), pane.to_string());
        }
        // The Person's, outside the fence (ADR 0083, decision 1).
        let shell_or_program = open.program.clone().unwrap_or_else(shell);
        let mut program = Program::terminal(shell_or_program, open.args.clone()).outliving();
        program.env = env;
        // What Electron tells its own children is not for a Person's
        // program, nor the Pane of another Banda's terminal the engine
        // was started in.
        program.unset = (std::env::vars_os())
            .filter_map(|(key, _)| key.into_string().ok())
            .filter(|key| key.starts_with("ELECTRON_"))
            .chain([PANE_VARIABLE.to_owned()])
            .collect();
        // A bash, zsh or fish with no arguments: the Person's own shell,
        // or one asked for by name.
        let marked = integration.is_some_and(|integration| integration.set_up(&mut program));
        program.cwd = Some(folder.unwrap_or_else(|| project.folder()));
        let (started, pty) = (project.environment().pty(&program, open.size.pty()))
            .map_err(|e| format!("{} could not start: {e}.", program.program))?;
        let terminal = Arc::new(Terminal {
            project: project.id(),
            program: started.id(),
            input: tokio::sync::Mutex::new(pty.input),
            control: pty.control,
            closing: Notify::new(),
            now: Mutex::new(Now {
                size: open.size,
                // A shell runs none until its look says so.
                program: open.program.is_some(),
                ..Now::default()
            }),
            marked,
            // A shell's header says what runs in it, the Person's or one
            // Banda marks; another program's keeps the title it was opened
            // with.
            follows: open.program.is_none() || marked,
            notify_after,
            opened: (open.program.as_ref()).and_then(|program| {
                program_of(&[std::slice::from_ref(program), &open.args[..]].concat())
            }),
            changed: watch::Sender::new(()),
            fronts,
        });
        terminal.clone().run(started, pty.output);
        Ok(terminal)
    }

    /// Takes up a terminal the engine before this one handed over (ADR
    /// 0175, decision 5): its history goes on from what that engine had
    /// read, with what its holder kept after.
    pub(crate) fn adopt(
        record: Record,
        kept: KeptTerminal,
        fronts: watch::Sender<()>,
    ) -> Arc<Terminal> {
        let KeptTerminal {
            started,
            pty,
            tail,
            printed,
            ..
        } = kept;
        // Where it printed more since than its tail keeps, its screen is
        // drawn again from the tail, in a new run.
        let (history, read, unread) = match unread_from(record.read, tail.len(), printed) {
            Some(from) => (record.history, record.read, tail[from..].to_vec()),
            None => (
                History::default(),
                printed.saturating_sub(tail.len() as u64),
                tail,
            ),
        };
        let terminal = Arc::new(Terminal {
            project: record.project,
            program: started.id(),
            input: tokio::sync::Mutex::new(pty.input),
            control: pty.control,
            closing: Notify::new(),
            now: Mutex::new(Now {
                history,
                prompt: record.prompt,
                running: (record.running)
                    .and_then(|ran| Instant::now().checked_sub(Duration::from_millis(ran))),
                calls: record.calls,
                size: record.size,
                title: record.title,
                program: record.program,
                read,
                ..Now::default()
            }),
            marked: record.marked,
            follows: record.follows,
            notify_after: Duration::from_millis(record.notify_after),
            opened: record.opened,
            changed: watch::Sender::new(()),
            fronts,
        });
        let output: Output = Box::new(std::io::Cursor::new(unread).chain(pty.output));
        terminal.clone().run(started, output);
        terminal
    }

    /// Leaves what the engine after this one takes it, `terminal`, up by
    /// with its program, while that runs and it is open. Whether it did.
    pub(crate) fn leave(&self, terminal: TerminalId) -> std::io::Result<bool> {
        let record = {
            let now = self.now.lock().unwrap();
            if now.ended.is_some() || now.closed {
                return Ok(false);
            }
            serde_json::to_string(&self.record(terminal, &now))?
        };
        self.control.keep(&record).map(|()| true)
    }

    fn record(&self, terminal: TerminalId, now: &Now) -> Record {
        Record {
            terminal,
            project: self.project,
            history: now.history.clone(),
            read: now.read,
            size: now.size,
            prompt: now.prompt,
            running: (now.running)
                .map(|since| u64::try_from(since.elapsed().as_millis()).unwrap_or(u64::MAX)),
            calls: now.calls.clone(),
            title: now.title.clone(),
            program: now.program,
            marked: self.marked,
            follows: self.follows,
            notify_after: u64::try_from(self.notify_after.as_millis()).unwrap_or(u64::MAX),
            opened: self.opened.clone(),
        }
    }

    /// Reads what its program prints, follows what runs in front where its
    /// header does, and waits for it to end.
    fn run(self: Arc<Self>, started: Started, output: Output) {
        let reading = tokio::spawn(self.clone().read(output));
        if self.follows {
            let front = Front::new(self.control.clone(), started.id());
            tokio::spawn(self.clone().title(front));
        }
        tokio::spawn(self.wait(started, reading));
    }

    async fn read(self: Arc<Self>, mut output: Output) {
        let mut decoder = Decoder::default();
        // What its program says to the terminal: its shell's marks, the
        // bell, notices, its state.
        let (mut marks, mut read_all) = {
            let now = self.now.lock().unwrap();
            (Marks::again(now.prompt, now.running), now.read)
        };
        let mut buffer = vec![0; 16 * 1024];
        // A PTY whose program ended reads as an error.
        while let Ok(read @ 1..) = output.read(&mut buffer).await {
            read_all += read as u64;
            let text = decoder.decode(&buffer[..read]);
            if !text.is_empty() {
                marks.read(&text);
                let mut now = self.now.lock().unwrap();
                now.read = read_all - decoder.carried() as u64;
                now.prompt = marks.said.then_some(marks.prompt);
                now.running = marks.running();
                let called = self.called(&mut now, std::mem::take(&mut marks.heard));
                now.history.add(text);
                drop(now);
                self.changed.send_replace(());
                if called {
                    self.fronts.send_replace(());
                }
            }
        }
    }

    /// Follows what runs in front of a shell until it ends: a shell
    /// prints as a command starts and as it ends, so it looks a moment
    /// after something changed, and at most that often.
    async fn title(self: Arc<Self>, mut front: Front) {
        let mut changed = self.changed.subscribe();
        // A shell may print its prompt before this listens, and an idle one
        // prints nothing after it: it looks once as it starts too (#2429).
        changed.mark_changed();
        while changed.changed().await.is_ok() {
            for wait in LOOKS {
                tokio::time::sleep(wait).await;
                if self.ended() {
                    return;
                }
                let program = front.program();
                let title = front.look().map(|title| Title {
                    runs: Some(program),
                    ..title
                });
                let mut now = self.now.lock().unwrap();
                let came_or_left = std::mem::replace(&mut now.program, program) != program;
                // A command that has run a while is said to run.
                let runs_long = runs_long(now.calls.runs);
                let titled = match title {
                    Some(title) if now.title.as_ref() != Some(&title) => {
                        if program {
                            now.calls.ran = Some(title.program.clone());
                        }
                        now.title = Some(title);
                        true
                    }
                    _ => false,
                };
                drop(now);
                if came_or_left || runs_long {
                    self.fronts.send_replace(());
                }
                if titled {
                    self.changed.send_replace(());
                }
            }
        }
    }

    /// Waits for the program to end, and stops it once the terminal is
    /// closed, with all in its session: asked first, killed if it has not
    /// ended a moment after. A program that ended is held till then, or
    /// till its session is empty, so what it left there, a job in the
    /// background or under `nohup`, stops as the terminal closes too
    /// (#464).
    async fn wait(self: Arc<Self>, mut started: Started, reading: JoinHandle<()>) {
        let (status, closed) = tokio::select! {
            status = started.wait() => (status, false),
            () = self.closing.notified() => (started.stop(GRACE).await, true),
        };
        let ended = match status {
            Ok(status) => Ended {
                code: status.code(),
                signal: status.signal(),
            },
            Err(_) => Ended {
                code: None,
                signal: None,
            },
        };
        // Everything it printed comes before that it ended.
        let _ = tokio::time::timeout(LAST_WORDS, reading).await;
        {
            let mut now = self.now.lock().unwrap();
            now.ended = Some(ended);
            // What its program said it does is over with it.
            now.calls.over();
        }
        self.changed.send_replace(());
        self.fronts.send_replace(());
        if !closed {
            tokio::select! {
                () = started.emptied() => {}
                () = self.closing.notified() => {
                    let _ = started.stop(GRACE).await;
                }
            }
        }
    }

    /// What its program said since it was last read, made into what the
    /// terminal calls for. Whether that changed.
    fn called(&self, now: &mut Now, heard: Vec<Heard>) -> bool {
        if heard.is_empty() {
            return false;
        }
        let Now { title, calls, .. } = now;
        let front = (title.as_ref().map(|title| title.program.as_str()))
            .or(self.opened.as_deref())
            .unwrap_or("terminal");
        let at = banda_kernel::now_ms();
        let mut changed = false;
        for heard in heard {
            changed |= calls.heard(heard, front, self.notify_after, at);
        }
        changed
    }

    /// What it, `terminal`, calls its Person for, what its program says
    /// it does, and since when its shell's command has run a while, while
    /// the terminal does; none where it does none of them.
    pub fn calling(&self, terminal: TerminalId) -> Option<Calling> {
        let now = self.now.lock().unwrap();
        let runs = (now.calls.runs).filter(|&at| now.ended.is_none() && runs_long(Some(at)));
        let Calls { called, works, .. } = &now.calls;
        (called.is_some() || works.is_some() || runs.is_some()).then(|| Calling {
            terminal,
            called: called.clone(),
            works: works.clone(),
            runs,
        })
    }

    /// Its Person saw it: its call is taken back.
    pub fn seen(&self) {
        if self.now.lock().unwrap().calls.seen() {
            self.fronts.send_replace(());
        }
    }

    /// The folder its shell was in, as its last look saw: one still
    /// there.
    pub fn folder(&self) -> Option<PathBuf> {
        let now = self.now.lock().unwrap();
        let path = PathBuf::from(&now.title.as_ref()?.path);
        path.is_dir().then_some(path)
    }

    /// Everything it keeps, and how far that is.
    #[cfg(test)]
    pub(crate) fn shown(&self) -> (String, Drawn) {
        let now = self.now.lock().unwrap();
        (now.history.all(), now.history.place())
    }

    pub fn ended(&self) -> bool {
        self.now.lock().unwrap().ended.is_some()
    }

    /// Whether a program runs in front: the one it was opened with, or one
    /// its shell started, until the terminal ends or is closed.
    pub fn runs_a_program(&self) -> bool {
        let now = self.now.lock().unwrap();
        now.program && now.ended.is_none() && !now.closed
    }

    /// Types `data` into the program.
    pub async fn write(&self, data: &str) -> Result<(), String> {
        let mut input = self.input.lock().await;
        match tokio::time::timeout(TYPING, input.write_all(data.as_bytes())).await {
            Ok(written) => written.map_err(plain),
            Err(_) => Err("The program in this terminal does not read what you type.".to_owned()),
        }
    }

    /// Types `line` once the program stands at its prompt, so the line
    /// shows there alone: typed ahead of the prompt, the terminal would
    /// echo it once before the shell draws it again. A shell Banda marks
    /// says where its prompt starts (OSC 133, #1833); of another, a prompt
    /// is taken to stand once it printed. Either way the line waits till
    /// the program printed nothing for [`QUIET`], as a prompt may draw a
    /// part after its mark; one that says no prompt gets the line after
    /// [`PROMPT`].
    pub async fn type_at_prompt(self: Arc<Self>, line: String) {
        let mut changed = self.changed.subscribe();
        // How much it printed: a size or a title ticks `changed` too.
        let began = tokio::time::Instant::now();
        let stands = || {
            let now = self.now.lock().unwrap();
            now.prompt.unwrap_or_else(|| {
                now.history.place().at > 0 && (!self.marked || began.elapsed() >= MARKS_WITHIN)
            })
        };
        let prompt = async {
            loop {
                match tokio::time::timeout(QUIET, changed.changed()).await {
                    Ok(Err(_)) => return,
                    Err(_) if stands() => return,
                    _ => {}
                }
            }
        };
        let _ = tokio::time::timeout(PROMPT, prompt).await;
        if !self.ended() {
            let _ = self.write(&line).await;
        }
    }

    pub async fn resize(&self, size: Size) -> Result<(), String> {
        self.control.resize(size.pty()).map_err(plain)?;
        self.now.lock().unwrap().size = size;
        self.changed.send_replace(());
        Ok(())
    }

    /// Stops the program and everything it started, and ends every watch.
    pub fn close(&self) {
        self.now.lock().unwrap().closed = true;
        self.changed.send_replace(());
        self.fronts.send_replace(());
        self.closing.notify_one();
    }

    /// What the terminal shows, then what it prints and whether it ended,
    /// until it is closed. A watcher that falls behind gets the whole
    /// screen again. One that says what it drew `after` goes on from
    /// there, while the terminal still keeps it.
    pub fn watch(self: &Arc<Self>, after: Option<Drawn>) -> Stream {
        // One piece waits at a time; what comes meanwhile goes in the next.
        let (say, heard) = mpsc::channel(1);
        let terminal = self.clone();
        let mut changed = self.changed.subscribe();
        tokio::spawn(async move {
            // From what its window drew, while that is a place in what
            // the terminal keeps of this run.
            let up_to = after.and_then(|drawn| terminal.now.lock().unwrap().history.after(drawn));
            let mut told = Told {
                up_to,
                ..Told::default()
            };
            loop {
                changed.mark_unchanged();
                let Some(pieces) = terminal.since(&mut told) else {
                    return;
                };
                for piece in pieces {
                    let Ok(piece) = serde_json::to_value(piece) else {
                        return;
                    };
                    if say.send(piece).await.is_err() {
                        return;
                    }
                }
                // A watcher the window let go of ends now, not at the next
                // output.
                tokio::select! {
                    changed = changed.changed() => if changed.is_err() {
                        return;
                    },
                    () = say.closed() => return,
                }
            }
        });
        heard
    }

    /// What a watcher that was `told` this much has not heard yet; `None`
    /// once the terminal is closed.
    fn since(&self, told: &mut Told) -> Option<Vec<Piece>> {
        let now = self.now.lock().unwrap();
        if now.closed {
            return None;
        }
        let output = told.up_to.map(|from| now.history.since(from));
        let place = now.history.place();
        told.up_to = Some(place.at);
        let mut pieces = Vec::new();
        match output {
            None | Some(Since::Gone) => {
                told.size = Some(now.size);
                told.end = now.ended.is_some();
                // Its title, if it has one, comes next.
                pieces.push(Piece::Snapshot {
                    history: now.history.all(),
                    size: now.size,
                    ended: now.ended,
                    // As `Terminals::in_order` tells the router.
                    in_order: true,
                    drawn: Some(place),
                });
            }
            // The first answer to a window that said what it drew: no
            // screen, only what it missed, and its size and its end as a
            // snapshot says them.
            Some(Since::Pieces(texts)) if told.size.is_none() => {
                told.size = Some(now.size);
                told.end = now.ended.is_some();
                pieces.push(Piece::Resumed {
                    missed: texts.concat(),
                    at: place.at,
                    size: now.size,
                    ended: now.ended,
                    in_order: true,
                });
            }
            Some(Since::Pieces(texts)) if !texts.is_empty() => pieces.push(Piece::Output {
                text: texts.concat(),
                at: Some(place.at),
            }),
            Some(Since::Pieces(_)) => {}
        }
        if told.size != Some(now.size) {
            told.size = Some(now.size);
            pieces.push(Piece::Resized { size: now.size });
        }
        if told.title != now.title
            && let Some(title) = now.title.clone()
        {
            told.title = Some(title.clone());
            pieces.push(Piece::Titled { title });
        }
        if let Some(ended) = now.ended
            && !told.end
        {
            told.end = true;
            pieces.push(Piece::Exited { ended });
        }
        Some(pieces)
    }
}

/// What a watcher has heard so far.
#[derive(Default)]
struct Told {
    /// The number of the first piece of output it has not heard.
    up_to: Option<u64>,
    size: Option<Size>,
    title: Option<Title>,
    end: bool,
}

/// The Person's shell.
fn shell() -> String {
    std::env::var("SHELL")
        .ok()
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "/bin/sh".to_owned())
}

fn plain(error: impl std::fmt::Display) -> String {
    error.to_string()
}

/// Whether a command that started at `runs` has run a while.
fn runs_long(runs: Option<i64>) -> bool {
    runs.is_some_and(|at| banda_kernel::now_ms() - at >= RUNS_AFTER_MS)
}
