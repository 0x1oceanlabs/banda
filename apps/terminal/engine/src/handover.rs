//! How a terminal outlives a planned restart (ADR 0175, decision 5): the
//! engine that stops leaves each open terminal's record with its program
//! in the terminals' holder, and the engine after it takes each up as its
//! Project opens, from what that engine had read on. A window that drew
//! the terminal goes on watching it from where it was. The record stays
//! in the holder's memory, never on the disk.

use crate::calls::Calls;
use crate::history::History;
use crate::model::{Size, TerminalId, Title};
use crate::terminal::Terminal;
use banda_kernel::{KeptTerminal, ProjectId};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

/// The open terminals of the module a handover is given to.
pub(crate) type Open = Arc<Mutex<HashMap<TerminalId, Arc<Terminal>>>>;

/// Where in a `tail` of `tail` bytes, the last of `printed`, what an
/// engine that `read` so many has not read starts; none where it printed
/// more since than the tail keeps.
pub(crate) fn unread_from(read: u64, tail: usize, printed: u64) -> Option<usize> {
    let tail_from = printed.checked_sub(tail as u64)?;
    (read.checked_sub(tail_from))
        .and_then(|from| usize::try_from(from).ok())
        .filter(|&from| from <= tail)
}

/// One terminal as the engine that stops left it.
#[derive(Serialize, Deserialize)]
pub(crate) struct Record {
    pub terminal: TerminalId,
    pub project: ProjectId,
    pub history: History,
    /// How many bytes of its program's output `history` holds.
    pub read: u64,
    pub size: Size,
    pub prompt: Option<bool>,
    /// How long its shell's command has run, in milliseconds.
    pub running: Option<u64>,
    pub calls: Calls,
    pub title: Option<Title>,
    pub program: bool,
    pub marked: bool,
    pub follows: bool,
    /// In milliseconds.
    pub notify_after: u64,
    pub opened: Option<String>,
}

/// The terminals handed from one engine to the next: the one that stops
/// leaves them, the next takes them up. Clones share it.
#[derive(Clone, Default)]
pub struct Handover(Arc<Inner>);

#[derive(Default)]
struct Inner {
    /// The terminal module's open terminals, once it is built.
    open: OnceLock<Open>,
    /// Those the engine before handed over, till their Project opens.
    waiting: Mutex<Vec<(Record, KeptTerminal)>>,
}

impl Handover {
    /// Leaves each open terminal whose program runs with that program,
    /// for the next engine. How many were left.
    pub fn leave(&self) -> usize {
        let open: Vec<_> = match self.0.open.get() {
            Some(open) => (open.lock().unwrap().iter())
                .map(|(id, terminal)| (*id, terminal.clone()))
                .collect(),
            None => Vec::new(),
        };
        let mut left = 0;
        for (id, terminal) in open {
            match terminal.leave(id) {
                Ok(true) => left += 1,
                Ok(false) => {}
                Err(error) => tracing::warn!(%error, %id, "a terminal could not be handed over"),
            }
        }
        left
    }

    /// Takes up what the engine before handed over: each terminal its
    /// holder `kept` waits for its Project to open. Answers those that
    /// engine left nothing with, to stop.
    pub fn handed(&self, kept: Vec<KeptTerminal>) -> Vec<KeptTerminal> {
        let mut waiting = self.0.waiting.lock().unwrap();
        let mut unknown = Vec::new();
        for it in kept {
            match serde_json::from_str::<Record>(&it.meta) {
                Ok(record) => waiting.push((record, it)),
                Err(_) => unknown.push(it),
            }
        }
        unknown
    }

    /// The terminals handed over whose Project did not open, to stop.
    pub fn leftovers(&self) -> Vec<KeptTerminal> {
        let waiting = std::mem::take(&mut *self.0.waiting.lock().unwrap());
        waiting.into_iter().map(|(_, it)| it).collect()
    }

    /// Where the terminal module keeps its open terminals.
    pub(crate) fn given(&self, open: Open) {
        let _ = self.0.open.set(open);
    }

    /// The terminals handed over in `project`, taken.
    pub(crate) fn take(&self, project: ProjectId) -> Vec<(Record, KeptTerminal)> {
        self.0
            .waiting
            .lock()
            .unwrap()
            .extract_if(.., |(record, _)| record.project == project)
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
            let _ = runtime.block_on(hold::serve(&serving));
        });
        for _ in 0..100 {
            if socket.exists() {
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

    #[tokio::test(flavor = "multi_thread")]
    async fn a_terminal_handed_over_goes_on_with_each_byte_once() {
        let (_folder, socket) = holder();
        let (first, _) = Holder::connect(&socket).await.unwrap();
        let (terminal, project) = (TerminalId::new(), ProjectId::new());
        let mut program = Program::terminal("sh", Vec::new());
        program.env.insert("PS1".into(), "$ ".into());
        let size = Size::default();
        let (started, pty) = (first.spawn(&program, size.pty(), &terminal.to_string())).unwrap();
        let record = Record {
            terminal,
            project,
            history: History::default(),
            read: 0,
            size,
            prompt: None,
            running: None,
            calls: Calls::default(),
            title: None,
            program: false,
            marked: false,
            follows: false,
            notify_after: 0,
            opened: None,
        };
        let adopted = KeptTerminal {
            meta: String::new(),
            size: size.pty(),
            started,
            pty,
            tail: Vec::new(),
            printed: 0,
        };
        let fronts = watch::Sender::new(());
        let before = Terminal::adopt(record, adopted, fronts.clone());
        before.write("printf 'A%sB\\n' 1\n").await.unwrap();
        shows(&before, "A1B").await;

        // The engine leaves it with its holder and stops; what its
        // program prints meanwhile its holder keeps.
        let handing = Handover::default();
        handing.given(Arc::new(Mutex::new(HashMap::from([(
            terminal,
            before.clone(),
        )]))));
        assert_eq!(handing.leave(), 1);
        let (_, drawn) = before.shown();
        before
            .write("sleep 0.3; printf 'A%sB\\n' 2\n")
            .await
            .unwrap();
        first.handover().unwrap();
        tokio::time::sleep(Duration::from_millis(600)).await;
        drop(first);

        let (next, kept) = Holder::connect(&socket).await.unwrap();
        assert_eq!(next.left(), Left::Handover);
        let taking = Handover::default();
        let unknown = taking.handed(kept);
        assert!(unknown.is_empty());
        assert!(taking.take(ProjectId::new()).is_empty());
        let [(record, adopted)] = <[_; 1]>::try_from(taking.take(project)).ok().unwrap();
        let after = Terminal::adopt(record, adopted, fronts);
        after.write("printf 'A%sB\\n' 3\n").await.unwrap();
        let (all, _) = shows(&after, "A3B").await;
        for each in ["A1B", "A2B", "A3B"] {
            assert_eq!(all.matches(each).count(), 1, "{each} in {all:?}");
        }
        // A window that drew the first engine's goes on from there.
        let mut watching = after.watch(Some(drawn));
        let resumed = watching.recv().await.unwrap();
        let Ok(Piece::Resumed { missed, .. }) = serde_json::from_value(resumed) else {
            panic!("no resume")
        };
        assert!(
            missed.contains("A2B") && !missed.contains("A1B"),
            "{missed:?}"
        );
        assert!(taking.leftovers().is_empty());
    }
}
