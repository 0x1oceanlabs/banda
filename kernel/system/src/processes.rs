//! This user's processes as the system says, each known by its number and
//! when it started: a process of that number that started otherwise is
//! another's. What stops a terminal's session ([`crate::Started`]) and
//! what a crashed engine left (the engine's `children.rs`) both stop
//! processes through it, so a number another took is never signalled.

use rustix::process::{Pid, Signal, kill_process};
use std::collections::{BTreeMap, HashMap};
use std::time::Duration;
use sysinfo::{ProcessRefreshKind, ProcessStatus, ProcessesToUpdate, System};

/// How often [`ended_within`] looks whether they ended.
pub const LOOKS_EVERY: Duration = Duration::from_millis(50);

/// When each of `pids` started, in seconds since the epoch, and whether it
/// still runs.
pub fn starts(pids: impl IntoIterator<Item = u32>) -> HashMap<u32, (u64, bool)> {
    let Ok(mut system) = System::new() else {
        return HashMap::new();
    };
    let pids: Vec<sysinfo::Pid> = pids.into_iter().map(sysinfo::Pid::from_u32).collect();
    system.refresh_processes_specifics(
        ProcessesToUpdate::Some(&pids),
        true,
        ProcessRefreshKind::nothing().without_tasks(),
    );
    (system.processes().iter())
        .map(|(pid, process)| (pid.as_u32(), (process.start_time(), runs(process))))
        .collect()
}

/// Whether `process` runs: it neither ended nor waits to be waited for.
pub fn runs(process: &sysinfo::Process) -> bool {
    !matches!(
        process.status(),
        ProcessStatus::Zombie | ProcessStatus::Dead
    )
}

/// Those of `processes`, by number and start, that still run as the ones
/// found: of the same number, started at the same time.
pub fn still(processes: &BTreeMap<u32, u64>) -> BTreeMap<u32, u64> {
    let starts = starts(processes.keys().copied());
    (processes.iter())
        .filter(|&(pid, &started)| starts.get(pid) == Some(&(started, true)))
        .map(|(&pid, &started)| (pid, started))
        .collect()
}

/// Sends each of `signals` to each of `processes` that is still the one it
/// was found as; never to the system's first process.
pub fn send(processes: &BTreeMap<u32, u64>, signals: &[Signal]) {
    for pid in still(processes).into_keys().filter(|&pid| pid > 1) {
        let Some(process) = i32::try_from(pid).ok().and_then(Pid::from_raw) else {
            continue;
        };
        for &signal in signals {
            let _ = kill_process(process, signal);
        }
    }
}

/// Waits up to `within` for each of `processes` to end; returns those that
/// still run.
pub async fn ended_within(processes: &BTreeMap<u32, u64>, within: Duration) -> BTreeMap<u32, u64> {
    let began = tokio::time::Instant::now();
    loop {
        let running = still(processes);
        if running.is_empty() || began.elapsed() >= within {
            return running;
        }
        tokio::time::sleep(LOOKS_EVERY).await;
    }
}
