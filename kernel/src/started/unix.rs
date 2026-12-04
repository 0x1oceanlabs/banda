//! A program on Unix: the leader of a process group of its own, stopped
//! by signals to that group; one on a terminal, of a session of its own,
//! stopped by signals to all in it (#464). What left the session, as
//! `setsid` does, a daemon, tmux or an editor's window, lives on.

use super::Pipes;
use rustix::process::{Pid, Signal, kill_process, kill_process_group};
use std::collections::BTreeMap;
use std::io;
use std::process::ExitStatus;
use std::time::Duration;
use sysinfo::{ProcessRefreshKind, ProcessStatus, ProcessesToUpdate, System};
use tokio::process::{Child, Command};

/// How often it first looks whether its session is empty, and at most:
/// each look waits twice the last, as a job may run on for hours.
const LOOKS_EVERY: Duration = Duration::from_millis(50);
const LOOKS_AT_MOST: Duration = Duration::from_secs(2);

/// A program on Unix, and the group it leads.
#[derive(Debug)]
pub(super) struct Process {
    child: Child,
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
        let child = command.process_group(0).kill_on_drop(true).spawn()?;
        Ok(Process::of(child, false))
    }

    pub(super) fn on_terminal(child: Child) -> Process {
        let mut process = Process::of(child, true);
        if let Some(leader) = process.child.id() {
            process.since = starts([leader]).get(&leader).copied();
        }
        process
    }

    fn of(child: Child, terminal: bool) -> Process {
        let leader = child.id().and_then(|id| i32::try_from(id).ok());
        Process {
            group: leader.and_then(Pid::from_raw),
            child,
            terminal,
            since: None,
        }
    }

    pub(super) fn pipes(&mut self) -> Pipes {
        let child = &mut self.child;
        (child.stdin.take(), child.stdout.take(), child.stderr.take())
    }

    pub(super) fn id(&self) -> Option<u32> {
        self.child.id()
    }

    pub(super) async fn wait(&mut self) -> io::Result<ExitStatus> {
        self.child.wait().await
    }

    /// TERM to its group, with HUP before it on a terminal, while it runs;
    /// and on a terminal to all in its session, with CONT for one stopped
    /// by job control, even once it ended.
    pub(super) fn ask_to_stop(&mut self) {
        if self.child.id().is_some() {
            if self.group.is_none() {
                let _ = self.child.start_kill();
            } else {
                if self.terminal {
                    self.signal(Signal::HUP);
                }
                self.signal(Signal::TERM);
            }
        }
        self.send(&[Signal::HUP, Signal::TERM, Signal::CONT]);
    }

    /// KILL to its group, and to it, should it have left the group. On a
    /// terminal, to all in its session, and to its group only while it
    /// runs: once its session is gone, its number may be another's.
    pub(super) fn kill(&mut self) {
        if !self.terminal || self.child.id().is_some() {
            self.signal(Signal::KILL);
        }
        self.send(&[Signal::KILL]);
        let _ = self.child.start_kill();
    }

    /// Waits till nothing runs in its session: at once for a program not
    /// on a terminal. What joins it meanwhile is waited for too.
    pub(super) async fn emptied(&self) {
        let mut every = LOOKS_EVERY;
        loop {
            let in_it = self.session();
            if in_it.is_empty() {
                return;
            }
            loop {
                let starts = starts(in_it.keys().copied());
                let running = |(pid, started): (&u32, &u64)| starts.get(pid) == Some(started);
                if !in_it.iter().any(running) {
                    break;
                }
                tokio::time::sleep(every).await;
                every = (every * 2).min(LOOKS_AT_MOST);
            }
        }
    }

    /// What runs in the session it leads on a terminal, by number and
    /// start: none for a program not on a terminal.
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

    /// Sends each of `signals` to each process in its session on a
    /// terminal.
    fn send(&self, signals: &[Signal]) {
        for pid in self.session().into_keys() {
            let Some(pid) = i32::try_from(pid).ok().and_then(Pid::from_raw) else {
                continue;
            };
            for &signal in signals {
                let _ = kill_process(pid, signal);
            }
        }
    }

    /// Sends `signal` to each process in its group; a group already gone
    /// stays so.
    fn signal(&self, signal: Signal) {
        if let Some(group) = self.group {
            let _ = kill_process_group(group, signal);
        }
    }
}

/// When each of `pids` that runs started, in seconds since the epoch.
fn starts(pids: impl IntoIterator<Item = u32>) -> BTreeMap<u32, u64> {
    let Ok(mut system) = System::new() else {
        return BTreeMap::new();
    };
    let pids: Vec<sysinfo::Pid> = pids.into_iter().map(sysinfo::Pid::from_u32).collect();
    system.refresh_processes_specifics(
        ProcessesToUpdate::Some(&pids),
        true,
        ProcessRefreshKind::nothing().without_tasks(),
    );
    (system.processes().iter())
        .filter(|(_, process)| runs(process))
        .map(|(pid, process)| (pid.as_u32(), process.start_time()))
        .collect()
}

/// Whether `process` runs: it neither ended nor waits to be waited for.
fn runs(process: &sysinfo::Process) -> bool {
    !matches!(
        process.status(),
        ProcessStatus::Zombie | ProcessStatus::Dead
    )
}
