//! Starting the holder apart from the engine (ADR 0175, decision 3): in a
//! systemd user unit of its own where the user manager answers, so the
//! engine's unit stopping does not stop it; else in a session of its own.

use super::Holder;
use banda_kernel::KeptTerminal;
use std::io;
use std::path::Path;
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

/// Owns the holder on `socket`, with what it kept; where none listens,
/// starts `banda hold` first, as the unit `unit` where there is a user
/// manager to ask.
pub async fn start(
    banda: &Path,
    socket: &Path,
    unit: Option<&str>,
) -> io::Result<(Holder, Vec<KeptTerminal>)> {
    // A Unix socket's path is short: said here, not as a holder that
    // never listens.
    if socket.as_os_str().len() > LONGEST {
        let why = format!("{} is too long a path for a socket", socket.display());
        return Err(io::Error::new(io::ErrorKind::InvalidInput, why));
    }
    if let Ok(met) = met(socket).await {
        return Ok(met);
    }
    let in_unit = match unit {
        Some(unit) => as_unit(banda, socket, unit).await,
        None => false,
    };
    let mut own = if in_unit {
        None
    } else {
        Some(apart(banda, socket)?)
    };
    let until = tokio::time::Instant::now() + WAITS;
    loop {
        match met(socket).await {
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
    let program = banda_kernel::host::system(name)
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, format!("no {name} here")))?;
    let mut command = Command::new(program);
    (command.stdin(Stdio::null()))
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    Ok(command)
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
    matches!(run.status().await, Ok(status) if status.success())
}

/// `banda hold` in a session of its own, where no user manager answers,
/// as behind the fence or in a trial: `setsid` becomes it, so it is the
/// engine's child still, and outlives it.
fn apart(banda: &Path, socket: &Path) -> io::Result<Child> {
    (quiet("setsid")?.arg(banda).arg("hold").arg(socket)).spawn()
}
