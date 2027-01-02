//! The PID namespace, its init, signal forwarding, and exec of the fenced
//! program.

use super::launch::Failed;
use super::sys::{self, Forked, Signals};
use rustix::fd::OwnedFd;
use rustix::fs::{Mode, OFlags};
use rustix::mount::MountFlags;
use rustix::process::{Pid, Signal, WaitOptions};
use rustix::thread::UnshareFlags;
use std::ffi::{CString, OsStr, OsString};
use std::io;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};

/// How the launcher exits when the fence was not set up: it ran nothing.
pub(crate) const UNSET: i32 = crate::UNSET as i32;
/// How it exits when the program inside could not start: not found, or
/// found and refused.
const NOT_FOUND: i32 = 127;
const NOT_RUN: i32 = 126;

/// The signals the launcher and the init pass on to what they started;
/// SIGKILL needs none, since each dies with the one above it.
const PASSED_ON: [i32; 6] = [
    libc::SIGTERM,
    libc::SIGINT,
    libc::SIGHUP,
    libc::SIGQUIT,
    libc::SIGUSR1,
    libc::SIGUSR2,
];

/// How often the launcher looks whether its starter is still there.
const WATCHED_EVERY: std::time::Duration = std::time::Duration::from_secs(1);

/// The program to run, made ready before any fork, so the process that
/// runs it only changes folder and execs.
pub(crate) struct Exec {
    /// What it is called, for what is said of it.
    name: String,
    /// Where it may be, in order: its own path when it names one, else
    /// its name in each folder on `PATH`, looked for inside the fence.
    candidates: Vec<CString>,
    argv: Vec<CString>,
    envp: Vec<CString>,
    /// The folder it starts in, and whether that one was asked for.
    cwd: CString,
    asked: bool,
}

impl Exec {
    /// `program` and its arguments, with this process's environment, in
    /// `cwd`, else in the folder this process started in.
    pub(crate) fn new(program: &[OsString], cwd: Option<&Path>) -> Result<Exec, Failed> {
        let Some(name) = program.first() else {
            return Err(Failed::setup("there is no program to run"));
        };
        let argv = program.iter().map(|arg| c(arg)).collect::<Result<_, _>>()?;
        let envp = (std::env::vars_os())
            .filter_map(|(key, value)| {
                let mut pair = key.into_encoded_bytes();
                pair.push(b'=');
                pair.extend(value.into_encoded_bytes());
                CString::new(pair).ok()
            })
            .collect();
        let candidates = if name.as_bytes().contains(&b'/') {
            vec![c(name)?]
        } else {
            let path =
                std::env::var_os("PATH").unwrap_or_else(|| "/usr/local/bin:/usr/bin:/bin".into());
            (std::env::split_paths(&path))
                .filter(|folder| folder.is_absolute())
                .map(|folder| c(folder.join(name).as_os_str()))
                .collect::<Result<_, _>>()?
        };
        let (cwd, asked) = match cwd {
            Some(cwd) => (cwd.to_path_buf(), true),
            None => (
                std::env::current_dir().unwrap_or_else(|_| PathBuf::from("/")),
                false,
            ),
        };
        Ok(Exec {
            name: name.to_string_lossy().into_owned(),
            candidates,
            argv,
            envp,
            cwd: c(cwd.as_os_str())?,
            asked,
        })
    }
}

/// `text` as C takes it.
fn c(text: &OsStr) -> Result<CString, Failed> {
    CString::new(text.as_bytes())
        .map_err(|_| Failed::setup(format!("{} holds a NUL", text.to_string_lossy())))
}

/// Starts `exec` in a PID namespace of its own, under an init that passes
/// signals on and reaps. This process stays outside, as the one its
/// starter holds, until the program ends; then it exits as the program
/// did, a signal `n` as `128 + n`, or once `starter` ended. It returns only
/// when it could not.
///
/// `report` hears a failure inside, instead of stderr. Each process lets
/// go of it once it started the next, and the program as it starts, so
/// its reader hears it end as the program runs.
pub(crate) fn start(exec: Exec, starter: OwnedFd, report: &mut Option<OwnedFd>) -> Failed {
    let mut handled = PASSED_ON.to_vec();
    handled.push(libc::SIGCHLD);
    let signals = Signals::of(&handled);
    if let Err(error) = signals.block() {
        return Failed::step("holding signals back", error);
    }
    if let Err(error) = sys::unshare(UnshareFlags::NEWPID) {
        return Failed::step("making the PID namespace", error);
    }
    let launcher = match rustix::process::pidfd_open(
        rustix::process::getpid(),
        rustix::process::PidfdFlags::empty(),
    ) {
        Ok(launcher) => launcher,
        Err(error) => return Failed::step("opening the launcher's pidfd", error),
    };
    match sys::fork() {
        Err(error) => Failed::step("starting the init", error),
        Ok(Forked::Child) => {
            drop(starter);
            init(exec, launcher, report, &signals)
        }
        Ok(Forked::Parent(init)) => {
            drop(launcher);
            drop(report.take());
            quiet();
            supervise(init, &signals, Some(&starter))
        }
    }
}

/// The PID namespace's first process: it mounts the namespace's own
/// `/proc`, starts the program, and reaps until the program ends, when it
/// exits as the program did and the namespace goes with it.
fn init(exec: Exec, launcher: OwnedFd, report: &mut Option<OwnedFd>, signals: &Signals) -> ! {
    let tied = rustix::process::set_parent_process_death_signal(Some(Signal::KILL));
    if tied.is_err() || gone(&launcher) {
        std::process::exit(UNSET);
    }
    drop(launcher);
    let proc = rustix::mount::mount(
        "proc",
        "/proc",
        "proc",
        MountFlags::NOSUID | MountFlags::NODEV | MountFlags::NOEXEC,
        None,
    );
    if let Err(error) = proc {
        tell(
            report.as_ref(),
            &Failed::mount("mounting the namespace's /proc", error),
        );
        std::process::exit(UNSET);
    }
    match sys::fork() {
        Err(error) => {
            tell(
                report.as_ref(),
                &Failed::step("starting the program", error),
            );
            std::process::exit(UNSET)
        }
        Ok(Forked::Child) => run(exec, report.as_ref()),
        Ok(Forked::Parent(program)) => {
            drop(report.take());
            quiet();
            supervise(program, signals, None)
        }
    }
}

/// Whether the process `pidfd` names has ended.
pub(crate) fn gone(pidfd: &OwnedFd) -> bool {
    let mut polled = [rustix::event::PollFd::new(
        pidfd,
        rustix::event::PollFlags::IN,
    )];
    let now = rustix::event::Timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    match rustix::event::poll(&mut polled, Some(&now)) {
        Ok(_) => !polled[0].revents().is_empty(),
        Err(_) => true,
    }
}

/// The program, in its folder, with every fd but its three streams
/// closed as it starts.
fn run(exec: Exec, report: Option<&OwnedFd>) -> ! {
    if rustix::process::set_parent_process_death_signal(Some(Signal::KILL)).is_err() {
        std::process::exit(UNSET);
    }
    let ready = sys::signals_as_at_start()
        .map_err(|error| Failed::step("setting signals as a program starts with them", error))
        .and_then(|()| enter(&exec))
        .and_then(|()| {
            sys::close_on_exec_from(3)
                .map_err(|error| Failed::step("closing what the program is not given", error))
        });
    if let Err(failed) = ready {
        tell(report, &failed);
        std::process::exit(UNSET);
    }
    let mut last: Option<io::Error> = None;
    for candidate in &exec.candidates {
        let error = sys::exec(candidate, &exec.argv, &exec.envp);
        match error.raw_os_error() {
            Some(libc::ENOENT | libc::ENOTDIR) => {}
            Some(libc::EACCES) => last = Some(error),
            _ => {
                last = Some(error);
                break;
            }
        }
    }
    let (code, error) = match last {
        Some(error) => (NOT_RUN, error),
        None => (NOT_FOUND, io::Error::from(io::ErrorKind::NotFound)),
    };
    let failed = Failed::step(format!("{} could not start", exec.name), error);
    tell(report, &failed);
    std::process::exit(code)
}

/// Goes into the program's folder by its path, so a folder the launcher
/// started in under what the fence covers is not kept open: the one asked
/// for, else the launcher's own, else the root.
fn enter(exec: &Exec) -> Result<(), Failed> {
    match rustix::process::chdir(exec.cwd.as_c_str()) {
        Ok(()) => Ok(()),
        Err(error) if exec.asked => Err(Failed::step(
            format!("going into {}", exec.cwd.to_string_lossy()),
            error,
        )),
        Err(_) => rustix::process::chdir("/").map_err(|error| Failed::step("going into /", error)),
    }
}

/// Says `failed` where it is heard: on `report`, else on stderr. Never on
/// stdout, which is the program's.
pub(crate) fn tell(report: Option<&OwnedFd>, failed: &Failed) {
    match report {
        Some(report) => super::probe::said(report, failed),
        None => eprintln!("banda fence: {}", failed.words),
    }
}

/// Points this process's stdin and stdout at `/dev/null`, so what reads
/// or writes the program's streams sees them end with it.
pub(crate) fn quiet() {
    if let Ok(null) = rustix::fs::open("/dev/null", OFlags::RDWR | OFlags::CLOEXEC, Mode::empty()) {
        let _ = rustix::stdio::dup2_stdin(&null);
        let _ = rustix::stdio::dup2_stdout(&null);
    }
}

/// Waits on `child`, passing signals of [`PASSED_ON`] on, and exits as it
/// does. The init (no `starter`) reaps every process that ends under it
/// too. The launcher (watching its `starter`) exits once its starter ended,
/// and the namespace goes with it.
///
/// The program shares the launcher's process group, so a signal to the
/// whole group reaches it once already. The launcher passes on what was
/// sent to it, marked, but not what the kernel sent the group (a
/// terminal's); the init passes on only what the launcher marked, never
/// its own copy of the group's.
fn supervise(child: Pid, signals: &Signals, starter: Option<&OwnedFd>) -> ! {
    let init = starter.is_none();
    let waited = if init { None } else { Some(child) };
    loop {
        if starter.is_some_and(gone) {
            std::process::exit(UNSET);
        }
        let caught = match signals.wait(starter.map(|_| WATCHED_EVERY)) {
            Ok(Some(caught)) => caught,
            Ok(None) => continue,
            Err(_) => std::process::exit(UNSET),
        };
        if caught.number != libc::SIGCHLD {
            if init && caught.passed {
                if let Some(signal) = Signal::from_named_raw(caught.number) {
                    let _ = rustix::process::kill_process(child, signal);
                }
            } else if !init && !caught.from_kernel {
                let _ = sys::pass_on(child, caught.number);
            }
            continue;
        }
        while let Ok(Some((ended, status))) = rustix::process::waitpid(waited, WaitOptions::NOHANG)
        {
            if ended == child {
                std::process::exit(code(status));
            }
        }
    }
}

/// How a process that ended so says it, as a shell does: its code, or
/// `128 + n` for the signal `n` that ended it.
fn code(status: rustix::process::WaitStatus) -> i32 {
    match (status.exit_status(), status.terminating_signal()) {
        (Some(code), _) => code,
        (None, Some(signal)) => 128 + signal,
        (None, None) => 1,
    }
}
