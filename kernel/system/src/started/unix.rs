//! A program on Unix: the leader of a process group of its own, stopped
//! by signals to that group; one on a terminal, of a session of its own,
//! stopped by signals to all in it (#464). What left the session, as
//! `setsid` does, a daemon, tmux or an editor's window, lives on.

use super::Pipes;
use crate::processes::{LOOKS_EVERY, runs, send, starts, still};
use rustix::process::{Pid, Signal, kill_process_group};
use std::collections::BTreeMap;
use std::io;
use std::process::ExitStatus;
use std::time::Duration;
use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System};
use tokio::process::{Child, Command};
use tokio::sync::oneshot;

/// How long [`Process::emptied`] waits at most between its looks: each
/// waits twice the last, as a job may run on for hours.
const LOOKS_AT_MOST: Duration = Duration::from_secs(2);

/// A program on Unix, and the group it leads.
#[derive(Debug)]
pub(super) struct Process {
    child: Kid,
    /// The process group it leads, by its number as it started: a signal
    /// to it reaches what the program started too.
    group: Option<Pid>,
    /// It leads a session on a terminal, and hears its hangup.
    terminal: bool,
    /// When it started on a terminal, in seconds since the epoch, as the
    /// system says: a process in a session of its number that started
    /// before is another's. None where the system said not: then its
    /// session is not looked in, and its group alone is signalled.
    since: Option<u64>,
}

impl Process {
    /// Starts `command` as the leader of a process group of its own,
    /// killed once let go of.
    pub(super) fn spawn(mut command: Command) -> io::Result<Process> {
        let child = crate::host::starting(|| command.process_group(0).kill_on_drop(true).spawn())?;
        Ok(Process::of(Kid::Own(child), false))
    }

    pub(super) fn on_terminal(child: Child) -> Process {
        Process::of_session(Kid::Own(child))
    }

    pub(super) fn held(pid: u32, ended: oneshot::Receiver<io::Result<ExitStatus>>) -> Process {
        Process::of_session(Kid::Held { pid, ended })
    }

    /// `child`, the leader of a session on a terminal.
    fn of_session(child: Kid) -> Process {
        let leader = child.id();
        let since = leader.and_then(|leader| Some(starts([leader]).get(&leader)?.0));
        Process {
            since,
            ..Process::of(child, true)
        }
    }

    fn of(child: Kid, terminal: bool) -> Process {
        let leader = child.id().and_then(|id| i32::try_from(id).ok());
        Process {
            group: leader.and_then(Pid::from_raw),
            child,
            terminal,
            since: None,
        }
    }

    pub(super) fn pipes(&mut self) -> Pipes {
        match &mut self.child {
            Kid::Own(child) => (child.stdin.take(), child.stdout.take(), child.stderr.take()),
            Kid::Held { .. } => (None, None, None),
        }
    }

    pub(super) fn id(&self) -> Option<u32> {
        self.child.id()
    }

    pub(super) async fn wait(&mut self) -> io::Result<ExitStatus> {
        self.child.wait().await
    }

    /// TERM to its group, with HUP before it on a terminal, while it runs.
    /// On a terminal whose start the system said, to all in its session
    /// instead, with CONT for one stopped by job control, even once it
    /// ended.
    pub(super) fn ask_to_stop(&mut self) {
        if self.since.is_some() {
            return send(&self.session(), &[Signal::HUP, Signal::TERM, Signal::CONT]);
        }
        if self.child.id().is_none() {
            return;
        }
        if self.group.is_none() {
            self.child.start_kill();
            return;
        }
        if self.terminal {
            self.signal(Signal::HUP);
        }
        self.signal(Signal::TERM);
    }

    /// KILL to its group, and to it, should it have left the group; on a
    /// terminal whose start the system said, to all in its session
    /// instead: once its session is gone, its group's number may be
    /// another's.
    pub(super) fn kill(&mut self) {
        if self.since.is_some() {
            send(&self.session(), &[Signal::KILL]);
        } else {
            self.signal(Signal::KILL);
        }
        self.child.start_kill();
    }

    /// Waits till nothing runs in its session: at once for a program not
    /// on a terminal. What joins it meanwhile is waited for too.
    pub(super) async fn emptied(&self) {
        let mut every = LOOKS_EVERY;
        loop {
            let mut in_it = self.session();
            while !in_it.is_empty() {
                tokio::time::sleep(every).await;
                every = (every * 2).min(LOOKS_AT_MOST);
                in_it = still(&in_it);
            }
            if self.session().is_empty() {
                return;
            }
        }
    }

    /// What runs in the session it leads on a terminal, by number and
    /// start: none for a program not on a terminal, or whose start the
    /// system said not.
    fn session(&self) -> BTreeMap<u32, u64> {
        let (Some(leader), Some(since)) = (self.group, self.since) else {
            return BTreeMap::new();
        };
        let Ok(mut system) = System::new() else {
            return BTreeMap::new();
        };
        system.refresh_processes_specifics(
            ProcessesToUpdate::All,
            true,
            ProcessRefreshKind::nothing().without_tasks(),
        );
        let leader = u32::try_from(leader.as_raw_pid())
            .ok()
            .map(sysinfo::Pid::from_u32);
        (system.processes().iter())
            .filter(|(_, process)| {
                runs(process) && process.start_time() >= since && process.session_id() == leader
            })
            .map(|(pid, process)| (pid.as_u32(), process.start_time()))
            .collect()
    }

    /// Sends `signal` to each process in its group; a group already gone
    /// stays so.
    fn signal(&self, signal: Signal) {
        if let Some(group) = self.group {
            let _ = kill_process_group(group, signal);
        }
    }
}

/// The program itself: the engine's own child, or one another process
/// started and waits for, as the terminals' holder does (ADR 0175), which
/// says how it ended.
#[derive(Debug)]
enum Kid {
    Own(Child),
    Held {
        pid: u32,
        /// How it ended, as its holder says; an error if the holder went.
        ended: oneshot::Receiver<io::Result<ExitStatus>>,
    },
}

impl Kid {
    fn id(&self) -> Option<u32> {
        match self {
            Kid::Own(child) => child.id(),
            // Its number is another's once its holder reaped it, as a
            // child's is once it was waited for.
            Kid::Held { pid, ended } => {
                (ended.is_empty() && !ended.is_terminated()).then_some(*pid)
            }
        }
    }

    async fn wait(&mut self) -> io::Result<ExitStatus> {
        match self {
            Kid::Own(child) => child.wait().await,
            // Waited for in place, so a wait let go of is taken up again.
            Kid::Held { ended, .. } => {
                if ended.is_terminated() {
                    return Err(io::Error::other("it was waited for already"));
                }
                ended
                    .await
                    .unwrap_or_else(|_| Err(io::Error::other("its holder went")))
            }
        }
    }

    /// Kills it alone, as its own child; one held elsewhere is reached by
    /// its group and session only.
    fn start_kill(&mut self) {
        if let Kid::Own(child) = self {
            let _ = child.start_kill();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::process::ExitStatusExt;

    #[tokio::test]
    async fn a_held_wait_let_go_of_is_taken_up_again_and_its_number_goes_with_its_end() {
        let (tell, ended) = oneshot::channel();
        let mut held = Process::held(u32::MAX, ended);
        assert_eq!(held.id(), Some(u32::MAX));
        let waited = tokio::time::timeout(Duration::from_millis(10), held.wait()).await;
        assert!(waited.is_err());
        tell.send(Ok(ExitStatus::from_raw(3 << 8))).unwrap();
        assert_eq!(held.id(), None);
        assert_eq!(held.wait().await.unwrap().code(), Some(3));
        assert!(held.wait().await.is_err());
    }
}
