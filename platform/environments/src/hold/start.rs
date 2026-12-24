//! Starting the holder apart from the engine (ADR 0175, decision 3): in a
//! systemd user unit of its own where the user manager answers, so the
//! engine's unit stopping does not stop it; else as the engine's child,
//! which `banda hold` takes out of the engine's session.
//! Each holder listens at a name of its own in the engine's folder,
//! `hold-v<version>.<when>.sock`, so one that drains and the next live at
//! once (decision 7).

use super::Holder;
use super::wire::VERSION;
use banda_kernel::KeptTerminal;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;
use tokio::process::{Child, Command};

/// How long a holder just started is waited for, and how often it is
/// asked.
const WAITS: Duration = Duration::from_secs(5);
const ASKS_EVERY: Duration = Duration::from_millis(50);

/// How long a holder that listens is given to welcome its engine.
const ANSWERS_WITHIN: Duration = Duration::from_secs(2);

/// The longest path a Unix socket takes on every system Banda runs on.
const LONGEST: usize = 100;

/// The holders an engine owns: the one of its build, which takes its new
/// terminals, those that drain, and what they all kept.
#[derive(Debug)]
pub struct Holders {
    /// None where none of its build started: new terminals are the
    /// engine's own, and those that drain go on.
    pub own: Option<Holder>,
    pub draining: Vec<Holder>,
    pub kept: Vec<KeptTerminal>,
}

/// Owns every holder in `folder`, with what they kept, all met at once.
/// One of `build` that does not drain takes new terminals; every other
/// drains: its terminals go on in it, and it takes no new one (ADR 0175,
/// decision 7). Where none of `build` is left, starts `banda hold` first,
/// as a unit named `unit` and when it started where there is a user
/// manager to ask.
pub async fn start(
    banda: &Path,
    folder: &Path,
    unit: Option<&str>,
    build: &str,
) -> io::Result<Holders> {
    let mut meeting = tokio::task::JoinSet::new();
    for socket in sockets(folder) {
        meeting.spawn(async move { (met(&socket).await, socket) });
    }
    let mut met_all: Vec<_> = meeting.join_all().await;
    met_all.sort_by_key(|(_, socket)| when(socket));
    let mut own = None;
    let mut draining = Vec::new();
    let mut kept = Vec::new();
    for (met, socket) in met_all {
        match met {
            Ok((holder, theirs)) => {
                kept.extend(theirs);
                if own.is_none() && holder.build() == build && !holder.draining() {
                    own = Some(holder);
                } else {
                    holder.drain();
                    draining.push(holder);
                }
            }
            // One killed left its socket.
            Err(error) if error.kind() == io::ErrorKind::ConnectionRefused => {
                let _ = std::fs::remove_file(socket);
            }
            Err(_) => {}
        }
    }
    if own.is_none() {
        match started(banda, folder, unit).await {
            Ok((holder, theirs)) => {
                kept.extend(theirs);
                own = Some(holder);
            }
            // Those that drain go on all the same.
            Err(error) if draining.is_empty() => return Err(error),
            Err(_) => {}
        }
    }
    Ok(Holders {
        own,
        draining,
        kept,
    })
}

/// The holders' sockets in `folder`, of this protocol's version.
fn sockets(folder: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return Vec::new();
    };
    (entries.flatten())
        .map(|entry| entry.path())
        .filter(|path| when(path).is_some())
        .collect()
}

/// When the holder at `socket` started, by its name,
/// `hold-v<version>.<when>.sock`; none for a name of another.
fn when(socket: &Path) -> Option<u64> {
    let prefix = format!("hold-v{VERSION}.");
    let name = socket.file_name()?.to_str()?;
    name.strip_prefix(&prefix)?
        .strip_suffix(".sock")?
        .parse()
        .ok()
}

/// Starts `banda hold` at a name of its own in `folder`, as the unit
/// `unit` and when it started where there is a user manager to ask, and
/// owns it once it listens.
async fn started(
    banda: &Path,
    folder: &Path,
    unit: Option<&str>,
) -> io::Result<(Holder, Vec<KeptTerminal>)> {
    let when = banda_kernel::now_ms();
    let socket = folder.join(format!("hold-v{VERSION}.{when}.sock"));
    // A Unix socket's path is short: said here, not as a holder that
    // never listens.
    if socket.as_os_str().len() > LONGEST {
        let why = format!("{} is too long a path for a socket", socket.display());
        return Err(io::Error::new(io::ErrorKind::InvalidInput, why));
    }
    let in_unit = match unit {
        Some(unit) => as_unit(banda, &socket, &format!("{unit}-{when}")).await,
        None => false,
    };
    let mut own = if in_unit {
        None
    } else {
        Some(apart(banda, &socket)?)
    };
    let until = tokio::time::Instant::now() + WAITS;
    loop {
        match met(&socket).await {
            Ok(met) => return Ok(met),
            Err(error) if tokio::time::Instant::now() >= until => return Err(error),
            Err(_) => {}
        }
        if let Some(Ok(Some(status))) = own.as_mut().map(Child::try_wait) {
            return Err(io::Error::other(format!("the holder ended: {status}")));
        }
        tokio::time::sleep(ASKS_EVERY).await;
    }
}

/// [`Holder::connect`], for a holder that answers: one that listens and
/// says nothing, as one stopped, is no holder.
async fn met(socket: &Path) -> io::Result<(Holder, Vec<KeptTerminal>)> {
    (tokio::time::timeout(ANSWERS_WITHIN, Holder::connect(socket)).await)
        .unwrap_or_else(|_| Err(io::Error::other("the holder does not answer")))
}

/// The system's own program `name`, saying nothing: never one of its
/// name an Agent could have put first on the PATH.
fn quiet(name: &str) -> io::Result<Command> {
    let program = banda_system::host::system(name)
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, format!("no {name} here")))?;
    Ok(silent(program))
}

/// `program`, saying nothing and reading nothing.
fn silent(program: impl AsRef<std::ffi::OsStr>) -> Command {
    let mut command = Command::new(program);
    (command.stdin(Stdio::null()))
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    command
}

/// `banda hold` as the user manager's transient unit `unit`: only its own
/// process is stopped with it, and it goes on when one terminal's program
/// dies for want of memory.
async fn as_unit(banda: &Path, socket: &Path, unit: &str) -> bool {
    let Ok(mut run) = quiet("systemd-run") else {
        return false;
    };
    run.args(["--user", "--collect", "--quiet"])
        .arg(format!("--unit={unit}"))
        .args([
            "--property=KillMode=process",
            "--property=OOMPolicy=continue",
        ])
        .arg(banda)
        .arg("hold")
        .arg(socket);
    matches!(banda_system::host::starting(|| run.status()).await, Ok(status) if status.success())
}

/// `banda hold` as the engine's child, where no user manager answers:
/// behind the fence, in a trial, and on macOS. It leaves the engine's
/// session as it starts, and outlives it.
fn apart(banda: &Path, socket: &Path) -> io::Result<Child> {
    banda_system::host::starting(|| silent(banda).arg("hold").arg(socket).spawn())
}
