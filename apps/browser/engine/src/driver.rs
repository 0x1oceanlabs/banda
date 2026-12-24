//! The driver's process, as the engine part runs it (ADR 0132, decision
//! 3): `apps/browser/driver`'s program on the engine's Node, one for every
//! Project, started on the first call that needs it. A request is a line
//! of JSON on its input and its answer a line on its output, and one the
//! engine gave up on, late or dropped, it cancels by a line of its own,
//! `{"cancel": id}` (#2023). What a watch
//! of a tab is told is a line with the watch's id and no answer's (ADR
//! 0132, decision 6), and that something of its tabs changed is a line
//! that says only so, `{"changed": "tabs"}`. Which tabs it has it says
//! as each opens and closes, before any answer names it: `{"opened": id,
//! "project"}` and `{"closed": id}`, which the one who [`Keeps`] them
//! hears in that order (#2023). What it says besides goes to
//! the engine's log. It ends when the engine lets go of it, and a driver
//! that ended by itself refuses what waited for it.
//!
//! Where Banda carries it: the folder [`VARIABLE`] names when set; else
//! [`FOLDER`] beside the engine's program; else, for a build from a
//! checkout, what the driver's package built in it
//! (`apps/browser/driver/dist`), as the adapters are found
//! (`platform/harnesses/engine/src/carried.rs`).

use banda_kernel::{Code, ProjectId, Refusal};
use banda_system::host::Node;
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;
use tokio::io::{AsyncBufReadExt as _, AsyncWriteExt as _, BufReader};
use tokio::process::Child;
use tokio::sync::{mpsc, oneshot};

/// The variable that names the driver's folder, over where the engine
/// looks: a test's or a trial's.
pub const VARIABLE: &str = "BANDA_BROWSER_DRIVER";

/// The driver's folder beside the engine's program.
pub const FOLDER: &str = "browser-driver";

/// The driver's program in its folder, with Playwright beside it.
pub const PROGRAM: &str = "browser-driver.mjs";

/// The folders the driver may be in on this host, the first that has it
/// first: for an engine whose program is `program`, built from a checkout
/// or not.
pub fn folders(program: Option<&Path>, checkout: bool) -> Vec<PathBuf> {
    if let Some(named) = std::env::var_os(VARIABLE).filter(|named| !named.is_empty()) {
        return vec![named.into()];
    }
    let beside = program
        .and_then(Path::parent)
        .map(|folder| folder.join(FOLDER));
    let built = checkout.then(|| {
        let dist = Path::new(env!("CARGO_MANIFEST_DIR")).join("../driver/dist");
        dunce::canonicalize(&dist).unwrap_or(dist)
    });
    beside.into_iter().chain(built).collect()
}

type Answered = oneshot::Sender<Result<Value, Refusal>>;

/// How many lines wait to be written to the driver at most: a request
/// waits for room within its time, and a cancel that finds none is let
/// go, as the driver reads nothing then.
const QUEUED: usize = 64;

/// What the driver was asked and has not answered, and the watches that
/// hear it. `asked` is none once the driver ended: what waited then hears
/// its answer will not come, and each watch that nothing more does.
struct Waiting {
    next: u64,
    asked: Option<HashMap<u64, Answered>>,
    watches: HashMap<u32, mpsc::UnboundedSender<Value>>,
}

impl Waiting {
    /// The driver ended: each asker hears, as its sender goes, that no
    /// answer comes, and each watch that it is over.
    fn end(&mut self) {
        self.asked = None;
        self.watches.clear();
    }
}

/// A driver that runs, or ran.
pub(crate) struct Driver {
    /// The lines for its input, which one task writes whole, in the order
    /// they were sent: a request, or that one is cancelled.
    lines: mpsc::Sender<Value>,
    waiting: Arc<Mutex<Waiting>>,
    /// Killed once the engine lets go of it.
    _process: Child,
}

/// Who keeps the driver's tabs: told what it says of them, in the order
/// it said it, and of its end. The driver's lines are what writes which
/// tabs there are.
pub(crate) trait Keeps: Send + Sync {
    /// Something of its tabs changed: a list may say another thing.
    fn changed(&self);
    /// The tab `tab` opened, in the profile of the Project `project`.
    fn opened(&self, tab: u32, project: ProjectId);
    /// The tab `tab` closed: by its own page, which one of the tab `opener`
    /// opened, where that is said.
    fn closed(&self, tab: u32, opener: Option<u32>);
    /// It ended, and its tabs went with it.
    fn ended(&self);
}

/// A line of the driver's output: the answer to the request `id`, what
/// the watch `watch` is told, that something of its tabs changed, or
/// that a tab opened or closed.
#[derive(Deserialize)]
struct Said {
    id: Option<u64>,
    #[serde(default)]
    ok: Value,
    refused: Option<Value>,
    watch: Option<u32>,
    #[serde(default)]
    event: Value,
    changed: Option<String>,
    opened: Option<u32>,
    project: Option<ProjectId>,
    closed: Option<u32>,
    opener: Option<u32>,
}

impl Driver {
    /// Starts `program`, the driver, on `node`, for the Chromium at
    /// `chromium`, keeping its blocker's lists in `lists`; the first tab it
    /// opens is `first_tab`. What it says of its tabs, and its end, `keeps`
    /// hears while it is there.
    pub(crate) fn start(
        node: &Node,
        program: &Path,
        chromium: &Path,
        lists: Option<&Path>,
        first_tab: u32,
        keeps: Arc<dyn Keeps>,
    ) -> std::io::Result<Driver> {
        let mut command = banda_system::host::command(&node.program)?;
        command
            .arg(program)
            .arg("--chromium")
            .arg(chromium)
            .args(["--first-tab", &first_tab.to_string()])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            // Its Chromiums go with it, as its input closes.
            .kill_on_drop(true);
        if let Some(lists) = lists {
            command.arg("--lists").arg(lists);
        }
        if node.electron {
            command.env("ELECTRON_RUN_AS_NODE", "1");
        }
        let mut process = banda_system::host::starting(|| command.spawn())?;
        let pipes = (
            process.stdin.take(),
            process.stdout.take(),
            process.stderr.take(),
        );
        let (Some(mut input), Some(output), Some(errors)) = pipes else {
            return Err(std::io::Error::other("it started with no pipes"));
        };
        let waiting = Arc::new(Mutex::new(Waiting {
            next: 1,
            asked: Some(HashMap::new()),
            watches: HashMap::new(),
        }));
        let (lines, mut written) = mpsc::channel::<Value>(QUEUED);
        let writer = waiting.clone();
        tokio::spawn(async move {
            while let Some(line) = written.recv().await {
                let sent = input.write_all(format!("{line}\n").as_bytes()).await;
                if sent.is_err() || input.flush().await.is_err() {
                    // A driver that reads no more is one that ended: what
                    // waits hears so at once, and the next call starts
                    // another. The reader tells of its tabs as it goes.
                    (writer.lock().unwrap_or_else(PoisonError::into_inner)).end();
                    break;
                }
            }
        });
        tokio::spawn(async move {
            let mut lines = BufReader::new(errors).lines();
            while let Ok(Some(line)) = lines.next_line().await {
                tracing::warn!("the browser's driver: {line}");
            }
        });
        let heard = waiting.clone();
        tokio::spawn(async move {
            let mut lines = BufReader::new(output).lines();
            while let Ok(Some(line)) = lines.next_line().await {
                let said = serde_json::from_str::<Said>(&line);
                // What keeps the tabs is told with no lock of the
                // driver's held: it asks the driver whether it ended.
                match said {
                    Ok(Said {
                        id: Some(id),
                        ok,
                        refused,
                        ..
                    }) => {
                        let mut waiting = heard.lock().unwrap_or_else(PoisonError::into_inner);
                        let asked = waiting.asked.as_mut();
                        if let Some(answered) = asked.and_then(|asked| asked.remove(&id)) {
                            let _ = answered.send(match refused {
                                Some(refused) => Err(refusal(refused)),
                                None => Ok(ok),
                            });
                        }
                    }
                    // A watch that went hears nothing.
                    Ok(Said {
                        watch: Some(watch),
                        event,
                        ..
                    }) => {
                        let waiting = heard.lock().unwrap_or_else(PoisonError::into_inner);
                        if let Some(told) = waiting.watches.get(&watch) {
                            let _ = told.send(event);
                        }
                    }
                    Ok(Said {
                        opened: Some(tab),
                        project: Some(project),
                        ..
                    }) => keeps.opened(tab, project),
                    Ok(Said {
                        closed: Some(tab),
                        opener,
                        ..
                    }) => keeps.closed(tab, opener),
                    // What changed, the list of its tabs says.
                    Ok(Said {
                        changed: Some(_), ..
                    }) => keeps.changed(),
                    _ => {
                        let line = &line[..line.floor_char_boundary(200)];
                        tracing::warn!("the browser's driver said what is no answer: {line}");
                    }
                }
            }
            tracing::warn!("the browser's driver ended");
            (heard.lock().unwrap_or_else(PoisonError::into_inner)).end();
            keeps.ended();
        });
        Ok(Driver {
            lines,
            waiting,
            _process: process,
        })
    }

    /// Whether it ended: its tabs went with it.
    pub(crate) fn ended(&self) -> bool {
        let waiting = self.waiting.lock().unwrap_or_else(PoisonError::into_inner);
        waiting.asked.is_none()
    }

    /// What the watch `watch` is told from now on, until the driver ends
    /// or [`Driver::unwatch`]: taken before the driver is asked for the
    /// watch, so nothing it says of it is missed. None of a driver that
    /// ended.
    pub(crate) fn watch(&self, watch: u32) -> Option<mpsc::UnboundedReceiver<Value>> {
        let mut waiting = self.waiting.lock().unwrap_or_else(PoisonError::into_inner);
        waiting.asked.as_ref()?;
        let (told, hears) = mpsc::unbounded_channel();
        waiting.watches.insert(watch, told);
        Some(hears)
    }

    /// The watch `watch` hears no more.
    pub(crate) fn unwatch(&self, watch: u32) {
        let mut waiting = self.waiting.lock().unwrap_or_else(PoisonError::into_inner);
        waiting.watches.remove(&watch);
    }

    /// Asks it `method` with `params`, and waits for its answer at most
    /// `within`. A driver that ends first, or answers too late, refuses:
    /// what `writes` may then have been done. An Agent's request given up
    /// on, late or dropped, is cancelled in the driver, which stops what
    /// it does of it where it can; a Person's runs on, as in their own
    /// browser: a page they load loads as long as it takes. Their `input`
    /// is cancelled too: the driver gives the page no file and no answer
    /// of it then, and does the rest (#5454).
    pub(crate) async fn ask(
        &self,
        method: &str,
        params: Value,
        within: Duration,
        writes: bool,
    ) -> Result<Value, Refusal> {
        let (id, answer) = {
            let mut waiting = self.waiting.lock().unwrap_or_else(PoisonError::into_inner);
            let id = waiting.next;
            waiting.next += 1;
            let (answered, answer) = oneshot::channel();
            // Nothing of it ran in a driver that ended before it was asked.
            let asked = waiting.asked.as_mut().ok_or_else(|| stopped(false))?;
            asked.insert(id, answered);
            (id, answer)
        };
        let cancels = params["agent"] == true || method == "input";
        let _unanswered = Unanswered {
            driver: self,
            id,
            cancels,
        };
        let line = json!({ "id": id, "method": method, "params": params });
        let asked = async {
            if self.lines.send(line).await.is_err() {
                return Err(stopped(false));
            }
            answer.await.unwrap_or_else(|_| Err(stopped(writes)))
        };
        let answered = tokio::time::timeout(within, asked).await;
        answered.unwrap_or_else(|_| Err(late(within)))
    }
}

/// The request `id`, while its answer has not come: dropped so, as its
/// asker gave up on it, the driver hears it is cancelled when it
/// `cancels`.
struct Unanswered<'a> {
    driver: &'a Driver,
    id: u64,
    cancels: bool,
}

impl Drop for Unanswered<'_> {
    fn drop(&mut self) {
        let mut waiting = (self.driver.waiting.lock()).unwrap_or_else(PoisonError::into_inner);
        let asked = waiting.asked.as_mut();
        if asked.and_then(|asked| asked.remove(&self.id)).is_some() && self.cancels {
            let _ = self.driver.lines.try_send(json!({ "cancel": self.id }));
        }
    }
}

/// What the driver refused, as it said it by the engine's codes; what is
/// no refusal of the engine's is the driver's own fault.
fn refusal(said: Value) -> Refusal {
    serde_json::from_value(said.clone()).unwrap_or_else(|_| {
        let message = said.get("message").and_then(Value::as_str);
        Refusal::new(
            Code::Internal,
            message.unwrap_or("Banda's browser refused, and did not say why."),
        )
    })
}

/// What a watch hears of a driver that ended.
pub(crate) const STOPPED_WATCHED: &str = "Banda's browser stopped, and its tabs closed with it.";

/// The driver ended before it answered. A call that changes nothing ran
/// nothing to look for; one that does may have been done.
fn stopped(may_have_run: bool) -> Refusal {
    const STOPPED: &str =
        "Banda's browser stopped before it answered, and its tabs closed with it.";
    if may_have_run {
        Refusal::may_have_run(format!("{STOPPED} What was asked may have been done."))
    } else {
        Refusal::conflict(format!("{STOPPED} Open a tab again."))
    }
}

/// No answer came in time, as the window's road says it of the window.
fn late(within: Duration) -> Refusal {
    Refusal::may_have_run(format!(
        "Banda's browser did not answer within {} s. What was asked may have been done.",
        within.as_secs_f64()
    ))
}
