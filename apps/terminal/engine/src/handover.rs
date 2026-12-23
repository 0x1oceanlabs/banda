//! How a terminal outlives its engine (ADR 0175, decisions 5 and 6). A
//! terminal is started in the terminals' holder with what every engine
//! after knows it by ([`Identity`]). An engine that stops for a restart
//! leaves each open terminal's [`Record`] with it there, and the engine
//! after it takes each up as its Project opens, from what that engine had
//! read on: a window that drew it goes on from where it was. After a
//! crash there is no record: its screen is drawn again from what the
//! holder kept, in a new run, and it says so. Both stay in the holder's
//! memory, never on the disk.

use crate::calls::Calls;
use crate::history::History;
use crate::marks::Marks;
use crate::model::{Size, TerminalId, Title};
use crate::terminal::Terminal;
use banda_kernel::{KeptTerminal, ProjectId};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

/// The open terminals of the module a handover is given to.
pub(crate) type Open = Arc<Mutex<HashMap<TerminalId, Arc<Terminal>>>>;

/// What a terminal leaves with its holder as it closes: an engine after
/// its own stops it, should it still run.
pub(crate) const CLOSED: &str = "closed";

/// Where in a `tail` of `tail` bytes, the last of `printed`, what an
/// engine that `read` so many has not read starts; none where it printed
/// more since than the tail keeps.
pub(crate) fn unread_from(read: u64, tail: usize, printed: u64) -> Option<usize> {
    let tail_from = printed.checked_sub(tail as u64)?;
    (read.checked_sub(tail_from))
        .and_then(|from| usize::try_from(from).ok())
        .filter(|&from| from <= tail)
}

/// What a terminal is started with, which every engine after knows it by.
#[derive(Serialize, Deserialize)]
pub(crate) struct Identity {
    pub terminal: TerminalId,
    pub project: ProjectId,
    pub marked: bool,
    pub follows: bool,
    /// In milliseconds.
    pub notify_after: u64,
    pub opened: Option<String>,
}

/// Where a terminal stood as the engine that stopped left it.
#[derive(Serialize, Deserialize)]
pub(crate) struct Record {
    pub history: History,
    /// How many bytes of its program's output `history` holds.
    pub read: u64,
    pub size: Size,
    pub marks: Marks,
    pub calls: Calls,
    pub title: Option<Title>,
    pub program: bool,
}

/// A terminal the engine before left, as this one takes it up.
pub(crate) struct Handed {
    pub identity: Identity,
    /// None after a crash.
    pub record: Option<Record>,
    pub kept: KeptTerminal,
}

/// The terminals handed from one engine to the next: the one that stops
/// leaves them, the next takes them up. Clones share it.
#[derive(Clone, Default)]
pub struct Handover(Arc<Inner>);

#[derive(Default)]
struct Inner {
    /// The terminal module's open terminals, once it is built.
    open: OnceLock<Open>,
    /// Those the engine before left, till their Project opens.
    waiting: Mutex<Vec<Handed>>,
}

impl Handover {
    /// Leaves each open terminal whose program runs with that program,
    /// for the next engine, all at once. How many were left.
    pub fn leave(&self) -> usize {
        let Some(open) = self.0.open.get() else {
            return 0;
        };
        let terminals: Vec<_> = open.lock().unwrap().values().cloned().collect();
        std::thread::scope(|scope| {
            let leaving: Vec<_> = (terminals.iter())
                .map(|terminal| scope.spawn(|| terminal.leave()))
                .collect();
            (leaving.into_iter())
                .map(|leaving| match leaving.join() {
                    Ok(Ok(left)) => left,
                    Ok(Err(error)) => {
                        tracing::warn!(%error, "a terminal could not be handed over");
                        false
                    }
                    Err(_) => false,
                })
                .filter(|left| *left)
                .count()
        })
    }

    /// Takes up what the engine before left: each terminal its holder
    /// `kept` waits for its Project to open. Answers those no engine of
    /// this build started, and those it closed, to stop.
    pub fn handed(&self, kept: Vec<KeptTerminal>) -> Vec<KeptTerminal> {
        let mut waiting = self.0.waiting.lock().unwrap();
        let mut unknown = Vec::new();
        for kept in kept {
            match serde_json::from_str::<Identity>(&kept.meta) {
                Ok(_) if kept.record == CLOSED => unknown.push(kept),
                Ok(identity) => waiting.push(Handed {
                    identity,
                    record: serde_json::from_str(&kept.record).ok(),
                    kept,
                }),
                Err(_) => unknown.push(kept),
            }
        }
        unknown
    }

    /// The terminals left whose Project did not open, to stop.
    pub fn leftovers(&self) -> Vec<KeptTerminal> {
        let waiting = std::mem::take(&mut *self.0.waiting.lock().unwrap());
        waiting.into_iter().map(|handed| handed.kept).collect()
    }

    /// Where the terminal module keeps its open terminals.
    pub(crate) fn given(&self, open: Open) {
        let _ = self.0.open.set(open);
    }

    /// The terminals left in `project`, taken.
    pub(crate) fn take(&self, project: ProjectId) -> Vec<Handed> {
        self.0
            .waiting
            .lock()
            .unwrap()
            .extract_if(.., |handed| handed.identity.project == project)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Drawn, Piece};
    use banda_environments::hold::{self, Holder, Left};
    use banda_kernel::Program;
    use std::path::PathBuf;
    use std::time::Duration;
    use tokio::sync::watch;

    /// A holder in a runtime of its own, as `banda hold` is a process of
    /// its own.
    fn holder() -> (tempfile::TempDir, PathBuf) {
        let folder = tempfile::tempdir().unwrap();
        let socket = folder.path().join("hold.sock");
        let serving = socket.clone();
        std::thread::spawn(move || {
            let runtime = tokio::runtime::Runtime::new().unwrap();
            let _ = runtime.block_on(hold::serve(&serving, "a"));
        });
        // Its file is there a moment before it listens (#5284's macOS run).
        for _ in 0..100 {
            if std::os::unix::net::UnixStream::connect(&socket).is_ok() {
                break;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        (folder, socket)
    }

    /// What `terminal` keeps, once it holds `wanted`, and how far it is.
    async fn shows(terminal: &Terminal, wanted: &str) -> (String, Drawn) {
        let shown = async {
            loop {
                let (all, drawn) = terminal.shown();
                if all.contains(wanted) {
                    return (all, drawn);
                }
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        };
        tokio::time::timeout(Duration::from_secs(10), shown)
            .await
            .unwrap_or_else(|_| panic!("no {wanted:?} in {:?}", terminal.shown().0))
    }

    #[test]
    fn what_was_read_is_skipped_and_a_gap_wider_than_the_tail_is_no_place() {
        assert_eq!(unread_from(0, 0, 0), Some(0));
        // It read 70 of 100, of which the tail keeps the last 50.
        assert_eq!(unread_from(70, 50, 100), Some(20));
        assert_eq!(unread_from(100, 50, 100), Some(50));
        assert_eq!(unread_from(40, 50, 100), None);
        assert_eq!(unread_from(120, 50, 100), None);
        // A holder that counted nothing.
        assert_eq!(unread_from(70, 50, 0), None);
    }

    /// A shell in the holder `first` owns, as `Terminal::start` starts
    /// one, taken up as the engine does.
    fn started(first: &Holder, project: ProjectId) -> (TerminalId, Arc<Terminal>) {
        let terminal = TerminalId::new();
        let identity = Identity {
            terminal,
            project,
            marked: false,
            follows: false,
            notify_after: 0,
            opened: None,
        };
        let mut program = Program::terminal("sh", Vec::new());
        program.env.insert("PS1".into(), "$ ".into());
        let size = Size::default();
        let meta = serde_json::to_string(&identity).unwrap();
        let (started, pty) = first.spawn(&program, size.pty(), &meta).unwrap();
        let record = Record {
            history: History::default(),
            read: 0,
            size,
            marks: Marks::default(),
            calls: Calls::default(),
            title: None,
            program: false,
        };
        let kept = KeptTerminal {
            meta,
            record: String::new(),
            size: size.pty(),
            started,
            pty,
            tail: Vec::new(),
            printed: 0,
        };
        let handed = Handed {
            identity,
            record: Some(record),
            kept,
        };
        (terminal, Terminal::adopt(handed, watch::Sender::new(())))
    }

    /// The one terminal the engine before left in `project`, taken up.
    async fn taken_up(socket: &std::path::Path, left: Left, project: ProjectId) -> Arc<Terminal> {
        let (next, kept) = Holder::connect(socket).await.unwrap();
        assert_eq!(next.left(), left);
        std::mem::forget(next);
        let taking = Handover::default();
        assert!(taking.handed(kept).is_empty());
        assert!(taking.take(ProjectId::new()).is_empty());
        let [handed] = <[_; 1]>::try_from(taking.take(project)).ok().unwrap();
        assert!(taking.leftovers().is_empty());
        Terminal::adopt(handed, watch::Sender::new(()))
    }

    /// What a window hears first that drew `drawn` of `terminal`.
    async fn first_heard(terminal: &Arc<Terminal>, drawn: Drawn) -> Piece {
        let heard = terminal.watch(Some(drawn)).recv().await.unwrap();
        serde_json::from_value(heard).unwrap()
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_terminal_handed_over_goes_on_with_each_byte_once() {
        let (_folder, socket) = holder();
        let (first, _) = Holder::connect(&socket).await.unwrap();
        let project = ProjectId::new();
        let (terminal, before) = started(&first, project);
        // A restart ends it not: no update waits for it (decision 10).
        assert!(before.outlives());
        before.write("printf 'A%sB\\n' 1\n").await.unwrap();
        shows(&before, "A1B").await;

        // The engine leaves it with its holder and stops; what its
        // program prints meanwhile its holder keeps.
        let handing = Handover::default();
        let open = HashMap::from([(terminal, before.clone())]);
        handing.given(Arc::new(Mutex::new(open)));
        assert_eq!(handing.leave(), 1);
        let (_, drawn) = before.shown();
        before
            .write("sleep 0.3; printf 'A%sB\\n' 2\n")
            .await
            .unwrap();
        first.handover().unwrap();
        tokio::time::sleep(Duration::from_millis(600)).await;
        drop(first);

        let after = taken_up(&socket, Left::Handover, project).await;
        after.write("printf 'A%sB\\n' 3\n").await.unwrap();
        let (all, _) = shows(&after, "A3B").await;
        for each in ["A1B", "A2B", "A3B"] {
            assert_eq!(all.matches(each).count(), 1, "{each} in {all:?}");
        }
        // A window that drew the first engine's goes on from there.
        let Piece::Resumed { missed, .. } = first_heard(&after, drawn).await else {
            panic!("no resume")
        };
        assert!(
            missed.contains("A2B") && !missed.contains("A1B"),
            "{missed:?}"
        );
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn after_a_crash_a_terminal_is_drawn_again_from_its_tail_and_says_so() {
        let (_folder, socket) = holder();
        let (first, _) = Holder::connect(&socket).await.unwrap();
        let project = ProjectId::new();
        let (_, before) = started(&first, project);
        before.write("printf 'A%sB\\n' 1\n").await.unwrap();
        let (_, drawn) = shows(&before, "A1B").await;
        // Gone with no word.
        drop(first);
        tokio::time::sleep(Duration::from_millis(200)).await;

        let after = taken_up(&socket, Left::Crash, project).await;
        let (all, _) = shows(&after, "A1B").await;
        assert_eq!(all.matches("A1B").count(), 1, "{all:?}");
        // Its window draws the whole screen again, and says why.
        let Piece::Snapshot { redrawn, .. } = first_heard(&after, drawn).await else {
            panic!("no snapshot")
        };
        assert!(redrawn);
        after.write("printf 'A%sB\\n' 2\n").await.unwrap();
        shows(&after, "A2B").await;
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_terminal_closed_and_still_stopping_is_left_for_the_next_to_stop() {
        let (_folder, socket) = holder();
        let (first, _) = Holder::connect(&socket).await.unwrap();
        let (_, closed) = started(&first, ProjectId::new());
        // Deaf to being asked, so it stops only once killed.
        closed.write("trap '' HUP TERM; echo deaf\n").await.unwrap();
        shows(&closed, "deaf").await;
        closed.close();
        // It is told, then its program asked to stop.
        tokio::time::sleep(Duration::from_millis(300)).await;
        first.handover().unwrap();
        drop(first);

        let (next, kept) = Holder::connect(&socket).await.unwrap();
        assert_eq!(next.left(), Left::Handover);
        let taking = Handover::default();
        let [stopped] = <[_; 1]>::try_from(taking.handed(kept)).ok().unwrap();
        assert_eq!(stopped.record, CLOSED);
        assert!(taking.leftovers().is_empty());
    }
}
