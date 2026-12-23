//! The one place this engine's program starts `ssh` (#3380): the road to
//! a machine the Person wrote in `hosts.toml`, for the CLI (`banda pair`,
//! `banda --host`) and for an engine that comes there itself, as a Task's
//! move does.
//!
//! It gives two things at a machine of that file: what a `banda` there
//! says ([`Row::said`]), and a pipe to its door ([`Row::door`]: `ssh -W`,
//! the door's bytes on ssh's own pipes, so no port opens here). Where ssh
//! goes is read from that file alone, by the machine's name, and never
//! taken from a call: no device makes this machine start an ssh to a
//! place the Person did not write there.
//!
//! For the window's machines (`bringing.rs`) it gives two things more: what
//! a command there printed with nobody at it ([`Row::ran`]), and a line to a
//! port there ([`Row::line`]: `ssh -N -L`), which many connections share.
//! Each says Tailscale's sign-in link ([`Signs`]) while its ssh waits for it.
//!
//! What the other machine prints is not trusted: each line is read to
//! [`LINE_MOST`] bytes, and logged short, with no control characters.
//!
//! What the Person's gestures in Settings ask of a machine, Test, Install
//! and Stop Banda, and a port of one opened here go by the same two
//! (`trying.rs`). The window's main starts no ssh: it makes the arguments
//! of one the Person sits at in a Terminal (`client/desktop/src/ssh.ts`),
//! which `fixtures/ssh.json`, read by both in their tests, holds to these
//! options.

use crate::listens::listens;
use crate::pipe::Owned;
use banda_kernel::devices::Pipe;
use banda_kernel::{Refusal, SSH_AGENT};
use serde::Deserialize;
use std::net::{Ipv4Addr, TcpListener};
use std::path::Path;
use std::process::{ExitStatus, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use tokio::io::{AsyncRead, AsyncReadExt};
use tokio::process::{Child, ChildStderr, Command};
use tokio::sync::watch;
use tokio::time::Instant;

pub(crate) mod followed;

/// The names a Banda is found by at another machine.
#[derive(Clone, Copy, Debug)]
pub struct Banda {
    /// Its program on PATH and its data folder: `banda-dev`.
    pub folder: &'static str,
    /// Its app: `Banda Dev`.
    pub name: &'static str,
}

/// Who waits for an ssh.
pub enum Sits {
    /// The Person at a terminal: ssh says what it has to say there, may
    /// ask, as a passphrase, and may share a connection of theirs.
    Person,
    /// Nobody: ssh asks nothing. With the session's ssh agent, where this
    /// process has none of its own, as an engine started at login.
    Nobody { agent: Option<String> },
}

/// Why a `banda` there said nothing.
pub enum Unsaid {
    /// Its own refusal.
    Refused(Refusal),
    /// It could not be asked, or not do its part: in the Person's words.
    Broken(String),
}

/// One machine of `hosts.toml` that ssh reaches.
#[derive(Debug)]
pub struct Row {
    name: String,
    ssh: String,
    banda: Option<String>,
}

/// One machine of `hosts.toml`, as the file has it: one joined at its
/// door or through its relay has no `ssh` (ADR 0152, decision 2).
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub(crate) struct Listed {
    pub(crate) name: String,
    pub(crate) ssh: Option<String>,
    pub(crate) door: Option<String>,
    /// None too where it is no text: one odd row, which the window leaves
    /// out, keeps no other from being read.
    #[serde(default, deserialize_with = "text_or_none")]
    pub(crate) relay: Option<String>,
    banda: Option<String>,
}

fn text_or_none<'de, D: serde::Deserializer<'de>>(said: D) -> Result<Option<String>, D::Error> {
    let said = toml::Value::deserialize(said)?;
    Ok(said.as_str().map(str::to_owned))
}

#[derive(Deserialize)]
struct Hosts {
    #[serde(default)]
    hosts: Vec<Listed>,
}

/// The machines of the `hosts.toml` in `config`, none where there is no such
/// file; or that it does not read, as while the Person writes it: no word of
/// which machines there are.
pub(crate) fn rows(config: &Path) -> Result<Vec<Listed>, Refusal> {
    match std::fs::read_to_string(config.join("hosts.toml")) {
        Ok(text) => rows_in(&text),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(error) => Err(unread(&error)),
    }
}

fn rows_in(text: &str) -> Result<Vec<Listed>, Refusal> {
    let hosts: Hosts = toml::from_str(text).map_err(|error| unread(&error))?;
    Ok(hosts.hosts)
}

fn unread(error: &dyn std::fmt::Display) -> Refusal {
    Refusal::invalid(format!("hosts.toml does not read: {error}"))
}

/// Where Tailscale's sign-in link is said while an ssh waits for it; none
/// once that ssh is in.
pub(crate) type Signs = watch::Sender<Option<String>>;

/// That ssh waits for the Person to sign in by `url`: it has until then.
fn asks_in(signs: &Signs, url: &str, until: &mut Instant) {
    *until = (*until).max(Instant::now() + SIGN_IN);
    signs.send_replace(Some(url.to_owned()));
}

/// That ssh is in: no link waits for the Person.
fn is_in(signs: &Signs) {
    signs.send_if_modified(|link| link.take().is_some());
}

/// What every ssh is given: no terminal, no agent, no X11, no tunnel and no
/// command of the config's own, the log level that shows Tailscale's
/// sign-in link, and a machine that does not answer in 10 s given up.
const OPTIONS: [&str; 15] = [
    "-T",
    "-a",
    "-x",
    "-o",
    "RemoteCommand=none",
    "-o",
    "Tunnel=no",
    "-o",
    "LogLevel=INFO",
    "-o",
    "ForwardAgent=no",
    "-o",
    "ForwardX11=no",
    "-o",
    "ConnectTimeout=10",
];

/// What each but a line is given besides: no forward of the config's own.
/// A line's would go with them, so a machine whose config has any is not
/// brought ([`Row::forwards`]); a port the Person opens may stand beside
/// them.
const NO_FORWARDS: [&str; 2] = ["-o", "ClearAllForwardings=yes"];

/// What an ssh that may wait for Tailscale's sign-in is given: it asks the
/// machine every 15 s whether it is there, which keeps the link open
/// through a router, and gives up after some 12 minutes of silence, longer
/// than the Person is given ([`SIGN_IN`]). A brought machine's line too:
/// once live, its hold ends it, by its own pings (#824); a connection that
/// dies before is noticed only as that time is over.
const PATIENT: [&str; 4] = [
    "-o",
    "ServerAliveInterval=15",
    "-o",
    "ServerAliveCountMax=48",
];

/// What a line no hold pings is given, as a port the Person opens: it ends
/// after some 15 s of silence, also while the machine waits for a sign-in.
const QUICK: [&str; 4] = ["-o", "ServerAliveInterval=5", "-o", "ServerAliveCountMax=3"];

/// How long a command there has to answer.
pub(crate) const ANSWER: Duration = Duration::from_secs(60);
/// How long the Person has to sign in to Tailscale, from its link.
pub(crate) const SIGN_IN: Duration = Duration::from_secs(10 * 60);
/// How long what an ssh that ended printed and said last is read.
const REST: Duration = Duration::from_millis(500);
/// The most bytes of a line from ssh that are read: the rest of a longer
/// one is dropped, so no machine makes this one keep a line with no end.
const LINE_MOST: usize = 4096;
/// How many lines of what a command there prints are kept.
const LINES_KEPT: usize = 8;
/// How many ports a line tries here, as another program may take the one
/// picked before ssh listens on it.
const PORT_TRIES: usize = 3;
/// The first wait before ssh is asked whether it listens on it, each next
/// one as much longer, to the longest, which it is while the Person signs in.
const LISTENS_FIRST: Duration = Duration::from_millis(100);
const LISTENS_MOST: Duration = Duration::from_secs(1);

/// What one nobody sits at is given besides: no question, and no
/// connection shared with another ssh, whose end would be this one's.
const ALONE: [&str; 6] = [
    "-o",
    "BatchMode=yes",
    "-o",
    "ControlPath=none",
    "-o",
    "ControlMaster=no",
];

impl Row {
    /// Machine `name` of the `hosts.toml` in `config`.
    pub fn of(config: &Path, name: &str) -> Result<Row, Refusal> {
        Row::among(rows(config)?, name)
    }

    /// Machine `name` of `rows`.
    pub(crate) fn among(rows: Vec<Listed>, name: &str) -> Result<Row, Refusal> {
        let Some(found) = rows.into_iter().find(|one| one.name == name) else {
            return Err(Refusal::invalid(format!(
                "There is no machine \"{name}\" in hosts.toml: add it in Settings → Machines, or \
                 there, as [[hosts]] with name and ssh."
            )));
        };
        let Some(ssh) = found.ssh else {
            return Err(Refusal::invalid(format!(
                "{name} is reached at its door alone: it has no ssh in hosts.toml, which \
                 this command goes by. Add its ssh address in Settings → Machines."
            )));
        };
        let row = Row {
            name: found.name,
            ssh,
            banda: found.banda,
        };
        if !row.plain() {
            return Err(Refusal::invalid(format!(
                "hosts.toml's {name} has an ssh or a banda that Banda does not take."
            )));
        }
        Ok(row)
    }

    /// The machine at the address `ssh` the Person typed, before it has a
    /// row, as Test and Install ask there: held to the characters a row
    /// is, so it is never an option of ssh's, nor holds one.
    pub(crate) fn typed(ssh: String, banda: Option<String>) -> Result<Row, Refusal> {
        let row = Row {
            name: ssh.clone(),
            ssh,
            banda,
        };
        if !row.ssh_fits() {
            return Err(Refusal::invalid(
                "Banda cannot use that address: it is not a machine's.",
            ));
        }
        if !row.banda_fits() {
            return Err(Refusal::invalid(
                "Banda cannot use that path to Banda on the machine. Write the whole path, from /.",
            ));
        }
        Ok(row)
    }

    /// Whether where ssh goes, and the `banda` there, are in characters no
    /// shell takes for its own, as the window takes them
    /// (`client/desktop/src/hosts.ts`).
    fn plain(&self) -> bool {
        self.ssh_fits() && self.banda_fits()
    }

    fn ssh_fits(&self) -> bool {
        let destination = |c: char| c.is_ascii_alphanumeric() || "._@:[]/-".contains(c);
        !self.ssh.is_empty() && !self.ssh.starts_with('-') && self.ssh.chars().all(destination)
    }

    fn banda_fits(&self) -> bool {
        let path = |c: char| c.is_ascii_alphanumeric() || "._/~-".contains(c);
        self.banda.as_deref().is_none_or(|banda| {
            let from = banda.strip_prefix("~/").or(banda.strip_prefix('/'));
            from.is_some_and(|rest| !rest.is_empty() && rest.chars().all(path))
        })
    }

    /// What `banda <words>` printed there, the Person at a terminal: the
    /// row's own `banda`, else `own`, as it is found there; where it is
    /// not, each other of `every` there is said.
    pub async fn said(&self, own: Banda, every: &[Banda], words: &str) -> Result<String, Unsaid> {
        // `output()` would take what ssh says there from the Person: its
        // reason, or Tailscale's sign-in link it waits on.
        let mut ssh = started(&Sits::Person);
        ssh.args(NO_FORWARDS)
            .arg("--")
            .arg(&self.ssh)
            .arg(remote(self.banda.as_deref(), own, every, words))
            .stdin(Stdio::null())
            .stdout(Stdio::piped());
        let ran = spawned(ssh).map_err(Unsaid::Broken)?;
        let output = (ran.wait_with_output().await)
            .map_err(|error| Unsaid::Broken(format!("ssh did not end: {error}")))?;
        let printed = String::from_utf8_lossy(&output.stdout).trim().to_owned();
        match output.status.code() {
            Some(0) => Ok(printed),
            Some(255) => Err(Unsaid::Broken(format!("ssh could not reach {}.", self.ssh))),
            Some(127) => Err(Unsaid::Broken(format!(
                "No {} found on {}: install it there, or set banda in hosts.toml.",
                own.name, self.name
            ))),
            // Its own refusal, as it printed it.
            _ => match serde_json::from_str::<serde_json::Value>(&printed) {
                Ok(refused) if refused.get("error").is_some() => {
                    let refusal = serde_json::from_value(refused["error"].clone());
                    Err(refusal
                        .map_or_else(|error| Unsaid::Broken(error.to_string()), Unsaid::Refused))
                }
                _ => Err(Unsaid::Broken(format!(
                    "banda on {} could not do its part.",
                    self.name
                ))),
            },
        }
    }

    /// The door on loopback `port` there, its bytes on the pipes of an
    /// `ssh -W` to it, which ends as they close, or at once where nobody
    /// sits at it; or why ssh did not start.
    pub fn door(&self, port: u16, sits: &Sits) -> Result<Box<dyn Pipe>, String> {
        let mut ssh = started(sits);
        ssh.args(NO_FORWARDS)
            .arg("-W")
            .arg(format!("127.0.0.1:{port}"))
            .arg("--")
            .arg(&self.ssh)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped());
        let mut ssh = spawned(ssh)?;
        let (Some(to), Some(from)) = (ssh.stdin.take(), ssh.stdout.take()) else {
            return Err("ssh gave no pipe.".to_owned());
        };
        Ok(Box::new(Owned {
            _by: ssh,
            stream: tokio::io::join(from, to),
        }))
    }

    /// Its name in `hosts.toml`.
    pub(crate) fn name(&self) -> &str {
        &self.name
    }

    /// Where its ssh goes.
    pub(crate) fn ssh(&self) -> &str {
        &self.ssh
    }

    /// The `banda` it names there.
    pub(crate) fn banda(&self) -> Option<&str> {
        self.banda.as_deref()
    }

    /// The command that runs `banda <words>` there, as [`Row::said`] finds
    /// it.
    pub(crate) fn command(&self, here: &Here, words: &str) -> String {
        remote(self.banda(), here.own, here.every, words)
    }

    /// The command that runs there what `run` makes of the `banda` found
    /// there.
    pub(crate) fn there(&self, here: &Here, run: impl Fn(&str) -> String) -> String {
        through_sh(self.banda(), here.own, here.every, run)
    }

    /// What `command` came to there with nobody at it, `within` so long, or
    /// longer once ssh showed Tailscale's sign-in link, which `signs`
    /// hears; `prints` hears each line it prints as it comes.
    pub(crate) async fn ran(
        &self,
        here: &Here,
        command: &str,
        within: Duration,
        signs: &Signs,
        prints: &(dyn Fn(&str) + Sync),
    ) -> Result<Ran, String> {
        let mut ssh = started(&here.nobody().await);
        ssh.args(PATIENT)
            .args(NO_FORWARDS)
            .arg("--")
            .arg(&self.ssh)
            .arg(command)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let mut ssh = spawned(ssh)?;
        let mut printed = Lines::of(ssh.stdout.take());
        let mut said = Said::of(&mut ssh, &self.name);
        let (mut lines, mut errors) = (Vec::new(), Vec::new());
        let mut until = Instant::now() + within;
        let keeps = |line: String, lines: &mut Vec<String>| {
            prints(&line);
            if lines.len() < LINES_KEPT {
                lines.push(line);
            }
        };
        // Its end is ssh's own: a helper its config started may hold its
        // pipes open long after, and on macOS another program that started
        // beside it (#3934).
        let code = loop {
            tokio::select! {
                line = printed.next(), if !printed.ended => {
                    if let Some(line) = line {
                        keeps(line, &mut lines);
                    }
                }
                line = said.next(), if !said.lines.ended => {
                    // Once it printed, ssh is in: a link is that machine's.
                    let url = line.as_deref().and_then(sign_in_of);
                    if let Some(url) = url.filter(|_| lines.is_empty()) {
                        asks_in(signs, url, &mut until);
                    }
                    errors.extend(line);
                    errors.drain(..errors.len().saturating_sub(LINES_KEPT));
                }
                code = ssh.wait() => break code.ok().and_then(|status| status.code()),
                () = tokio::time::sleep_until(until) => return Ok(Ran::Late),
            }
        };
        let rest = async {
            while let Some(line) = printed.next().await {
                keeps(line, &mut lines);
            }
        };
        let (_, rest) = tokio::join!(tokio::time::timeout(REST, rest), said.rest());
        errors.extend(rest);
        errors.drain(..errors.len().saturating_sub(LINES_KEPT));
        is_in(signs);
        Ok(Ran::Ended {
            lines,
            errors,
            code,
        })
    }

    /// Why no line goes by this row, as its ssh config forwards ports of
    /// its own, which a line could not drop and keep its own; none where it
    /// forwards none. Or that the config could not be read.
    pub(crate) async fn forwards(&self) -> Option<String> {
        let mut ssh = Command::new("ssh");
        ssh.args(["-G", "--", &self.ssh])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .kill_on_drop(true);
        let ssh = match spawned(ssh) {
            Ok(ssh) => printed_by(ssh),
            Err(why) => return Some(why),
        };
        let printed = match tokio::time::timeout(Duration::from_secs(10), ssh).await {
            Ok(Ok((status, printed))) if status.success() => printed,
            Ok(Ok((status, _))) => {
                let code = status.code().unwrap_or(-1);
                return Some(format!("ssh -G ended with code {code}"));
            }
            Ok(Err(error)) => return Some(format!("ssh -G did not end: {error}")),
            Err(_) => return Some("ssh -G did not end".to_owned()),
        };
        let found = forwards_in(&String::from_utf8_lossy(&printed));
        (!found.is_empty()).then(|| {
            format!(
                "ssh's config forwards ports for {} ({}), which Banda would have to drop with \
                 its own",
                self.ssh,
                found.join(", ")
            )
        })
    }

    /// A line to loopback `port` there, from a port of this machine's
    /// loopback that is free, or why none. `signs` hears Tailscale's sign-in
    /// link, where it asks for one for each ssh.
    pub(crate) async fn line(&self, here: &Here, port: u16, signs: &Signs) -> Result<Line, String> {
        for _ in 0..PORT_TRIES {
            let free = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).and_then(|at| at.local_addr());
            let from = free.map_err(|error| format!("no port is free here: {error}"))?;
            match self.line_from(here, from.port(), port, Some(signs)).await {
                Ok(line) => return Ok(line),
                Err(NoLine::Taken) => {}
                Err(NoLine::Broken(why)) => return Err(why),
            }
        }
        Err(format!("the forward to {} could not listen", self.ssh))
    }

    /// A line from `from`, a port of this machine's loopback, to loopback
    /// `port` there, once that ssh itself listens on it. A program that took
    /// the port first is not it, though it answers there. `signs` hears
    /// Tailscale's sign-in link, and who gives it ends the line of a machine
    /// gone silent, as a hold does; with none, nobody is waited for.
    pub(crate) async fn line_from(
        &self,
        here: &Here,
        from: u16,
        port: u16,
        signs: Option<&Signs>,
    ) -> Result<Line, NoLine> {
        let mut ssh = started(&here.nobody().await);
        ssh.arg("-N")
            .args(signs.map_or(QUICK, |_| PATIENT))
            // Ends at once where it cannot listen.
            .args(["-o", "ExitOnForwardFailure=yes"])
            .arg("-L")
            .arg(format!("127.0.0.1:{from}:127.0.0.1:{port}"))
            .arg("--")
            .arg(&self.ssh)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped());
        let mut ssh = spawned(ssh).map_err(NoLine::Broken)?;
        let mut said = Said::of(&mut ssh, &self.name);
        let mut taken = false;
        let mut until = Instant::now() + ANSWER;
        let pid = ssh.id();
        // To ask who listens starts a program, but on Linux: less often
        // the longer ssh is on its way.
        let mut wait = LISTENS_FIRST;
        let code = loop {
            tokio::select! {
                line = said.next(), if !said.lines.ended => {
                    let Some(line) = line else { continue };
                    taken |= no_listen(&line, from);
                    if let Some((signs, url)) = signs.zip(sign_in_of(&line)) {
                        asks_in(signs, url, &mut until);
                        wait = LISTENS_MOST;
                    }
                }
                () = tokio::time::sleep(wait) => {
                    if let Some(pid) = pid && listens(pid, from).await {
                        if let Some(signs) = signs {
                            is_in(signs);
                        }
                        return Ok(Line::of(from, ssh, said));
                    }
                    if cfg!(not(target_os = "linux")) {
                        wait = (wait + LISTENS_FIRST).min(LISTENS_MOST);
                    }
                }
                ended = ssh.wait() => {
                    taken |= said.rest().await.iter().any(|line| no_listen(line, from));
                    break ended.ok().and_then(|status| status.code()).unwrap_or(-1);
                }
                () = tokio::time::sleep_until(until) => {
                    let why = format!("the forward to {} did not answer in time", self.ssh);
                    return Err(NoLine::Broken(why));
                }
            }
        };
        // Only a port another program holds is a reason for another.
        Err(match taken {
            true => NoLine::Taken,
            false => NoLine::Broken(format!(
                "the forward to {} ended before it answered (code {code})",
                self.ssh
            )),
        })
    }
}

/// Why no line listens on a port of this machine's loopback.
pub(crate) enum NoLine {
    /// Another program has that port.
    Taken,
    /// Its ssh, in the Person's words.
    Broken(String),
}

/// `text` as one word of a line offered to the Person to run in a shell:
/// in single quotes, whatever it holds (#4646).
pub(crate) fn for_shell(text: &str) -> String {
    format!("'{}'", text.replace('\'', r"'\''"))
}

/// `name` in what a command there carries, inside double quotes: letters,
/// digits, spaces and `.`, `_`, `-`, `most` of them; none of it may be left.
pub fn name_there(name: &str, most: usize) -> String {
    let plain = |c: &char| c.is_alphanumeric() || " ._-".contains(*c);
    let name: String = name.chars().filter(plain).take(most).collect();
    name.trim().to_owned()
}

/// What a `banda` CLI is called at a machine it is paired at, of the name
/// of the machine it runs on: `arc CLI`, or `banda CLI` where none is left
/// of that name.
pub fn cli_name(name: &str) -> String {
    match name_there(name, 48) {
        none if none.is_empty() => "banda CLI".to_owned(),
        name => format!("{name} CLI"),
    }
}

/// What this machine starts an ssh of its own with, lent once by the
/// engine's program ([`crate::Paired::by_ssh`]).
#[derive(Clone)]
pub struct Here {
    /// Where `hosts.toml` is.
    pub config: std::path::PathBuf,
    /// This Banda, as it is found at another machine, and every one.
    pub own: Banda,
    pub every: &'static [Banda],
    /// Finds the session's ssh agent, where this process has none of its
    /// own.
    pub agent: fn() -> Option<String>,
    /// What this device is called at another machine.
    pub name: String,
    /// What Install puts on another machine, and by what; none where this
    /// Banda installs none, as on Windows.
    pub install: Option<Install>,
}

/// Install's own (ADR 0119, decision 8): this Banda's `install.sh`, whose
/// channel it takes there, and this Banda's version.
#[derive(Clone, Copy)]
pub struct Install {
    pub script: &'static str,
    pub channel: &'static str,
    pub version: &'static str,
}

impl Here {
    async fn nobody(&self) -> Sits {
        nobody(self.agent).await
    }
}

/// Nobody at an ssh, with the session's agent as `agent` finds it.
async fn nobody(agent: fn() -> Option<String>) -> Sits {
    let agent = tokio::task::spawn_blocking(agent).await;
    Sits::Nobody {
        agent: agent.ok().flatten(),
    }
}

/// What came of a command there.
pub(crate) enum Ran {
    /// The first lines it printed, the last it said on its stderr, and the
    /// code it ended with; none where its ssh was killed.
    Ended {
        lines: Vec<String>,
        errors: Vec<String>,
        code: Option<i32>,
    },
    /// It did not end in time.
    Late,
}

/// A line to a port of another machine's loopback: every connection to
/// [`Line::port`] here goes there by one ssh, which ends with it.
pub(crate) struct Line {
    pub(crate) port: u16,
    /// Waits for that ssh, reading what it says: what it ended with.
    ended: tokio::task::JoinHandle<Option<i32>>,
}

impl Line {
    fn of(port: u16, mut ssh: Child, mut said: Said) -> Line {
        let ended = tokio::spawn(async move {
            loop {
                tokio::select! {
                    _ = said.next(), if !said.lines.ended => {}
                    ended = ssh.wait() => {
                        said.rest().await;
                        return ended.ok()?.code();
                    }
                }
            }
        });
        Line { port, ended }
    }

    /// A line that stands with no ssh, for a test of what goes by one.
    #[cfg(test)]
    pub(crate) fn stands(port: u16) -> Line {
        let ended = tokio::spawn(std::future::pending());
        Line { port, ended }
    }

    /// Waits until its ssh ends: the code it ended with.
    pub(crate) async fn ends(&mut self) -> i32 {
        ((&mut self.ended).await.ok().flatten()).unwrap_or(-1)
    }
}

impl Drop for Line {
    fn drop(&mut self) {
        // The task owns the ssh, which is killed as it drops.
        self.ended.abort();
    }
}

/// `from` line by line, each cut at [`LINE_MOST`] bytes.
struct Lines<R> {
    from: Option<R>,
    /// Read, and not looked at yet.
    got: Vec<u8>,
    line: Vec<u8>,
    ended: bool,
}

impl<R: AsyncRead + Unpin> Lines<R> {
    fn of(from: Option<R>) -> Self {
        Self {
            ended: from.is_none(),
            from,
            got: Vec::new(),
            line: Vec::new(),
        }
    }

    /// The next line; none once, as it ends. Let go of midway, it loses
    /// nothing.
    async fn next(&mut self) -> Option<String> {
        loop {
            let end = self.got.iter().position(|byte| *byte == b'\n');
            let piece = end.unwrap_or(self.got.len());
            let room = LINE_MOST.saturating_sub(self.line.len());
            self.line.extend_from_slice(&self.got[..piece.min(room)]);
            self.got.drain(..end.map_or(piece, |end| end + 1));
            if end.is_some() || (self.ended && !self.line.is_empty()) {
                let line = std::mem::take(&mut self.line);
                let line = String::from_utf8_lossy(&line);
                return Some(line.strip_suffix('\r').unwrap_or(&line).to_owned());
            }
            let mut chunk = [0; 1024];
            let read = match &mut self.from {
                Some(from) if !self.ended => from.read(&mut chunk).await.unwrap_or(0),
                _ => return None,
            };
            self.ended = read == 0;
            self.got.extend_from_slice(&chunk[..read]);
            if self.ended && self.line.is_empty() {
                return None;
            }
        }
    }
}

/// What an ssh to machine `name` says on its stderr, each line in the log
/// as it is read.
struct Said {
    name: String,
    lines: Lines<ChildStderr>,
    heard: Heard,
}

impl Said {
    fn of(ssh: &mut Child, name: &str) -> Said {
        Said {
            name: name.to_owned(),
            lines: Lines::of(ssh.stderr.take()),
            heard: Heard::default(),
        }
    }

    /// As [`Lines::next`].
    async fn next(&mut self) -> Option<String> {
        let line = self.lines.next().await?;
        self.heard.log(&self.name, &line);
        Some(line)
    }

    /// The lines left once that ssh ended: those in the pipe, and not what
    /// a program that outlives it there may say for ever.
    async fn rest(&mut self) -> Vec<String> {
        let mut lines = Vec::new();
        let reads = async {
            while !self.lines.ended && lines.len() < Heard::MOST {
                lines.extend(self.next().await);
            }
        };
        let _ = tokio::time::timeout(REST, reads).await;
        lines
    }
}

/// What the log took of one ssh: [`Heard::MOST`] lines at most.
#[derive(Default)]
struct Heard(usize);

impl Heard {
    const MOST: usize = 20;

    fn log(&mut self, machine: &str, line: &str) {
        let line = plain(line);
        if line.is_empty() || self.0 > Self::MOST {
            return;
        }
        self.0 += 1;
        match self.0 > Self::MOST {
            true => tracing::info!(machine, "ssh says more; the log takes no more of it"),
            false => tracing::info!(machine, "ssh said: {line}"),
        }
    }
}

/// A line from the other machine as the log takes it: no control
/// characters, cut short.
pub(crate) fn plain(line: &str) -> String {
    let seen = |c| if banda_kernel::hidden(c) { ' ' } else { c };
    let line: String = line.chars().map(seen).collect();
    line.trim().chars().take(300).collect()
}

/// Tailscale's sign-in link in a line ssh printed, as Tailscale SSH's
/// check mode prints it and waits; no other link, nor one inside another.
fn sign_in_of(line: &str) -> Option<&str> {
    let plain = |c: char| c.is_ascii_alphanumeric() || "._~/?=&%+-".contains(c);
    (line.split_whitespace()).find_map(|word| {
        let path = word.strip_prefix("https://login.tailscale.com/")?;
        let end = path.find(|c| !plain(c)).unwrap_or(path.len());
        let whole = &word[..word.len() - path.len() + end];
        (whole.len() <= 300).then_some(whole)
    })
}

/// The forwards `ssh -G` says a config gives a host.
fn forwards_in(said: &str) -> Vec<String> {
    let mut found: Vec<String> = (said.lines())
        .filter_map(|line| line.split_whitespace().next())
        .map(str::to_lowercase)
        .filter(|key| ["localforward", "remoteforward", "dynamicforward"].contains(&&**key))
        .collect();
    found.dedup();
    found
}

/// Whether ssh says by `line` that it could not listen on this machine's
/// `port`: another program holds it. Another port it says so of is one the
/// Person's own ssh config forwards.
fn no_listen(line: &str, port: u16) -> bool {
    let says = |before: &str| {
        let (_, after) = line.split_once(before)?;
        let digits = after.split(|c: char| !c.is_ascii_digit()).next()?;
        digits.parse::<u16>().ok()
    };
    let of = says("bind [127.0.0.1]:").or_else(|| says("cannot listen to port: "));
    of == Some(port)
}

/// This machine's own ssh to another, as a road of the one go
/// (`going.rs`): by each of `rows` in order, to the door on `port` of its
/// loopback. A [`Row`] is made from `hosts.toml` alone, so no name a call
/// carries is a place ssh goes.
pub struct BySsh {
    rows: Vec<Row>,
    port: u16,
    agent: fn() -> Option<String>,
    started: AtomicBool,
}

impl BySsh {
    /// For one go, by each of `names` that has a row in the `hosts.toml` in
    /// `config`; none where none has. Nobody sits at it: `agent` finds the
    /// session's ssh agent, as [`Sits::Nobody`] has it, and is asked only
    /// as an ssh starts.
    pub fn of(
        config: &Path,
        names: &[&str],
        port: u16,
        agent: fn() -> Option<String>,
    ) -> Option<Self> {
        let mut rows: Vec<Row> = Vec::new();
        for name in names {
            let known = rows.iter().any(|row| row.name == *name);
            rows.extend((!known).then(|| Row::of(config, name).ok()).flatten());
        }
        (!rows.is_empty()).then(|| Self {
            rows,
            port,
            agent,
            started: AtomicBool::new(false),
        })
    }

    /// Whether an ssh started at all: where none can, as on a machine with
    /// no ssh, going again changes nothing.
    pub fn started(&self) -> bool {
        self.started.load(Ordering::Relaxed)
    }

    /// The rows it goes by, by name.
    pub(crate) fn names(&self) -> impl Iterator<Item = &str> {
        self.rows.iter().map(|row| row.name.as_str())
    }

    /// The door there by the row of `name`, or why ssh did not start.
    pub(crate) async fn door(&self, name: &str) -> Result<Box<dyn Pipe>, String> {
        let row = (self.rows.iter().find(|row| row.name == name))
            .ok_or_else(|| crate::going::NO_SSH.to_owned())?;
        let pipe = row.door(self.port, &nobody(self.agent).await)?;
        self.started.store(true, Ordering::Relaxed);
        Ok(pipe)
    }
}

/// An ssh for who `sits` at it, its destination and what it does there
/// still to say.
fn started(sits: &Sits) -> Command {
    let mut ssh = Command::new("ssh");
    ssh.args(OPTIONS);
    match sits {
        Sits::Person => {
            ssh.args(["-o", "BatchMode=no"]).stderr(Stdio::inherit());
        }
        Sits::Nobody { agent } => {
            // One that waits, as for an agent, ends with its go.
            ssh.args(ALONE).stderr(Stdio::null()).kill_on_drop(true);
            if let Some(agent) = agent {
                ssh.env(SSH_AGENT, agent);
            }
        }
    }
    ssh
}

/// The one place an ssh of Banda's starts, or why it did not.
fn spawned(mut ssh: Command) -> Result<Child, String> {
    ssh.spawn()
        .map_err(|error| format!("ssh did not start: {error}"))
}

/// How `ssh` ended, and what it printed: by its own end, as [`Row::ran`]
/// has it, and not its stdout's.
async fn printed_by(mut ssh: Child) -> std::io::Result<(ExitStatus, Vec<u8>)> {
    let mut stdout = ssh.stdout.take().expect("its stdout is piped");
    let (mut printed, mut open) = (Vec::new(), true);
    let status = loop {
        tokio::select! {
            read = stdout.read_buf(&mut printed), if open => open = read? > 0,
            status = ssh.wait() => break status?,
        }
    };
    // Late is no failure: another program holds the pipe.
    if let Ok(read) = tokio::time::timeout(REST, stdout.read_to_end(&mut printed)).await {
        read?;
    }
    Ok((status, printed))
}

/// The session's runtime folder, where ssh set none, so systemd's user
/// manager answers there, and that it is run over ssh.
const RUNTIME: &str =
    r#"env XDG_RUNTIME_DIR="${XDG_RUNTIME_DIR:-/run/user/$(id -u)}" BANDA_OVER_SSH=1"#;

/// What the shell there becomes: `banda <words>`.
pub(crate) fn becomes(banda: &str, words: &str) -> String {
    format!("exec {RUNTIME} {banda} {words}")
}

/// What runs `banda <words>` there ([`through_sh`]).
fn remote(banda: Option<&str>, own: Banda, every: &[Banda], words: &str) -> String {
    through_sh(banda, own, every, |banda| becomes(banda, words))
}

/// What runs there, through `sh` whatever the login shell is, the lines
/// `run` makes of a `banda`: the one of `hosts.toml`, else the first of
/// `own` it finds there: on PATH, the newest copy in its data folder, or
/// macOS's app; with none, it says which other of `every` is there and
/// where, and exits 127. None of them is run in its place: which one the
/// row means is the Person's to say (ADR 0141).
fn through_sh(
    banda: Option<&str>,
    own: Banda,
    every: &[Banda],
    run: impl Fn(&str) -> String,
) -> String {
    let Banda { folder, name } = own;
    // `var` there is the program of `folder`'s Banda, where it is.
    let find = |var: &str, folder: &str| {
        format!(
            r#"{var}=$(command -v {folder}) || {var}=$(ls -1d "$d"/{folder}/engine/*/banda 2>/dev/null | sort -V | tail -n 1)"#
        )
    };
    let lines = match banda {
        Some(banda) => vec![run(banda)],
        None => {
            let there: String = (every.iter())
                .filter(|one| one.folder != folder)
                .map(|Banda { folder, name }| {
                    let found = find("o", folder);
                    format!(r#"{found}; [ -x "$o" ] && echo "{name} is there: $o" >&2; "#)
                })
                .collect();
            vec![
                r#"case $(uname) in Darwin) d="$HOME/Library/Application Support" ;; *) d="${XDG_DATA_HOME:-$HOME/.local/share}" ;; esac"#.to_owned(),
                find("b", folder),
                format!(r#"[ -x "$b" ] || b="/Applications/{name}.app/Contents/Resources/banda""#),
                format!(r#"[ -x "$b" ] || {{ echo "no {name} here" >&2; {there}exit 127; }}"#),
                run(r#""$b""#),
            ]
        }
    };
    format!("sh -c '{}'", lines.join("; "))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn a_word_offered_to_run_is_one_word_to_the_shell_whatever_it_holds() {
        assert_eq!(for_shell("arc CLI"), "'arc CLI'");
        let odd = r#"Roma's "Pro" $(touch x) `y`"#;
        assert_eq!(for_shell(odd), r#"'Roma'\''s "Pro" $(touch x) `y`'"#);
    }

    const TOML: &str = "[[hosts]]\nname = \"arc\"\nssh = \"roma@arc\"\n\n[[hosts]]\nname = \"mac\"\n\
                        ssh = \"m1\"\nbanda = \"~/bin/banda-dev\"\n\n[[hosts]]\nname = \"evil\"\n\
                        ssh = \"-oProxyCommand=x\"\n";

    fn in_text(text: &str, name: &str) -> Result<Row, Refusal> {
        Row::among(rows_in(text)?, name)
    }

    const DEV: Banda = Banda {
        folder: "banda-dev",
        name: "Banda Dev",
    };
    const EVERY: [Banda; 3] = [
        DEV,
        Banda {
            folder: "banda",
            name: "Banda",
        },
        Banda {
            folder: "banda-local",
            name: "Banda Local",
        },
    ];

    /// What this file and the window's main both hold to
    /// (`client/desktop/src/hosts.test.ts`).
    #[derive(Deserialize)]
    struct Fixture {
        /// What an ssh nobody sits at is given, in any order.
        options: BTreeSet<String>,
        /// What an `ssh` of `hosts.toml` may be, and a `banda`.
        addresses: Rule,
        bandas: Rule,
    }

    #[derive(Deserialize)]
    struct Rule {
        taken: Vec<String>,
        refused: Vec<String>,
    }

    fn fixture() -> Fixture {
        serde_json::from_str(include_str!("../fixtures/ssh.json")).unwrap()
    }

    #[test]
    fn a_relay_that_is_no_text_is_none_and_keeps_no_other_row_from_being_read() {
        let odd = "[[hosts]]\nname = \"odd\"\nrelay = [\"https://relay.example.net\"]\n";
        let arc =
            "[[hosts]]\nname = \"arc\"\nssh = \"arc\"\nrelay = \"https://relay.example.net\"\n";
        let rows = rows_in(&format!("{odd}{arc}")).unwrap();
        assert_eq!(rows[0].relay, None);
        assert_eq!(rows[1].relay.as_deref(), Some("https://relay.example.net"));
    }

    #[test]
    fn a_machine_is_one_of_hosts_toml_by_its_name() {
        let arc = in_text(TOML, "arc").unwrap();
        assert_eq!((arc.ssh.as_str(), arc.banda), ("roma@arc", None));
        let mac = in_text(TOML, "mac").unwrap();
        assert_eq!(mac.banda.as_deref(), Some("~/bin/banda-dev"));
        // An option is no place ssh goes.
        assert!(in_text(TOML, "evil").is_err());
        // One joined at its door, with no ssh, is no machine to go to by
        // ssh, and takes no other machine's road away.
        let beside = format!(
            "{TOML}\n[[hosts]]\nname = \"harbor\"\ndoor = \"https://harbor.tail1.ts.net\"\n"
        );
        assert_eq!(in_text(&beside, "arc").unwrap().ssh, "roma@arc");
        let alone = in_text(&beside, "harbor").unwrap_err();
        assert!(alone.message.contains("at its door alone"), "{alone:?}");
        assert!(in_text(TOML, "nowhere").is_err());
        assert!(in_text("", "arc").is_err());
        assert!(in_text("[[hosts", "arc").is_err());
    }

    /// The window writes no row this file refuses, and refuses none it takes.
    #[test]
    fn an_address_and_a_banda_are_taken_as_the_window_takes_them() {
        let Fixture {
            addresses, bandas, ..
        } = fixture();
        let ssh = |one: &String| Row::typed(one.clone(), None).is_ok();
        assert!(addresses.taken.iter().all(ssh));
        assert!(!addresses.refused.iter().any(ssh));
        let banda = |one: &String| Row::typed("arc".to_owned(), Some(one.clone())).is_ok();
        assert!(bandas.taken.iter().all(banda));
        assert!(!bandas.refused.iter().any(banda));
        // Which of the two it is, is said.
        let why = |ssh: &str, banda: &str| {
            let row = Row::typed(ssh.to_owned(), Some(banda.to_owned()));
            row.unwrap_err().message
        };
        assert!(why("-oProxyCommand=x", "/banda").contains("that address"));
        assert!(why("arc", "banda").contains("that path to Banda"));
    }

    #[test]
    fn the_command_there_runs_the_banda_named_or_finds_this_one() {
        let named = remote(Some("~/bin/banda-dev"), DEV, &EVERY, "start");
        let runs = becomes("~/bin/banda-dev", "start");
        assert_eq!(named, format!("sh -c '{runs}'"));
        assert!(runs.starts_with("exec env XDG_RUNTIME_DIR="), "{runs}");
        let found = remote(None, DEV, &EVERY, "start");
        // Nothing ends sh's quotes.
        assert!(!found[7..found.len() - 1].contains('\''));
    }

    /// What the script that finds this Banda there comes to as `sh` runs it,
    /// at a home that has nothing but what `has` says of each `banda`.
    #[cfg(unix)]
    fn finds(system: &str, has: &[&str], data: Option<&str>) -> (Option<i32>, String, String) {
        use std::os::unix::fs::PermissionsExt;
        const FINDME: Banda = Banda {
            folder: "banda-findme",
            name: "Banda Findme",
        };
        let home = tempfile::tempdir().unwrap();
        let put = |path: &str, script: &str| {
            let path = home.path().join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, script).unwrap();
            std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
        };
        put("bin/uname", &format!("#!/bin/sh\necho {system}\n"));
        for one in has {
            put(one, "#!/bin/sh\necho \"$0 $*\"\n");
        }
        let at = home.path().display().to_string();
        let mut sh = std::process::Command::new("/bin/sh");
        sh.args(["-c", &remote(None, FINDME, &EVERY, "stop")])
            .env_clear()
            .env("HOME", &at)
            .env("PATH", format!("{at}/bin:/usr/bin:/bin"));
        if let Some(data) = data {
            sh.env("XDG_DATA_HOME", format!("{at}/{data}"));
        }
        let ran = sh.output().unwrap();
        let said = |bytes: &[u8]| String::from_utf8_lossy(bytes).replace(&format!("{at}/"), "");
        (ran.status.code(), said(&ran.stdout), said(&ran.stderr))
    }

    #[cfg(unix)]
    #[test]
    fn this_banda_is_found_there_on_path_then_its_newest_copy_and_no_other_runs_in_its_place() {
        let (code, out, erred) = finds("Linux", &[], None);
        assert_eq!((code, out.as_str()), (Some(127), ""));
        assert!(erred.starts_with("no Banda Findme here\n"), "{erred}");
        // Another Banda there is named, with where it is, and not run.
        let other = [
            "bin/banda-dev",
            ".local/share/banda-local/engine/0.3.0/banda",
        ];
        let (code, out, erred) = finds("Linux", &other, None);
        assert_eq!((code, out.as_str()), (Some(127), ""));
        for said in [
            "Banda Dev is there: bin/banda-dev\n",
            "Banda Local is there: .local/share/banda-local/engine/0.3.0/banda\n",
        ] {
            assert!(erred.contains(said), "{erred}");
        }
        // The newest copy, as versions sort and not as text, and not one
        // half written; in the data folder that system has.
        let linux = ".local/share/banda-findme/engine";
        let mac = "Library/Application Support/banda-findme/engine";
        for (system, data) in [("Linux", linux), ("Darwin", mac)] {
            let copies = [
                "0.1.0-dev.42",
                "0.1.0-dev.418",
                "0.1.0-dev.9",
                ".0.1.0-dev.500-x1",
            ]
            .map(|version| format!("{data}/{version}/banda"));
            let mut has: Vec<&str> = copies.iter().map(String::as_str).collect();
            let newest = format!("{data}/0.1.0-dev.418/banda stop\n");
            assert_eq!(finds(system, &has, None).1, newest);
            let another = if system == "Linux" { "Darwin" } else { "Linux" };
            assert_eq!(finds(another, &has, None).0, Some(127));
            // On PATH first.
            has.push("bin/banda-findme");
            assert_eq!(finds(system, &has, None).1, "bin/banda-findme stop\n");
        }
        // XDG_DATA_HOME moves it, but not a Mac's.
        let moved = ["data/banda-findme/engine/0.1.0/banda"];
        let found = format!("{} stop\n", moved[0]);
        assert_eq!(finds("Linux", &moved, Some("data")).1, found);
        assert_eq!(finds("Darwin", &moved, Some("data")).0, Some(127));
    }

    fn given(sits: &Sits) -> BTreeSet<String> {
        let ssh = started(sits);
        let given = ssh.as_std().get_args();
        given.map(|one| one.to_str().unwrap().to_owned()).collect()
    }

    #[test]
    fn an_ssh_nobody_sits_at_is_the_window_s_own_and_a_person_s_may_ask() {
        let alone = given(&Sits::Nobody { agent: None });
        let mut whole = alone.clone();
        whole.extend(NO_FORWARDS.map(str::to_owned));
        assert_eq!(whole, fixture().options);
        let person = given(&Sits::Person);
        assert!(person.contains("BatchMode=no"), "{person:?}");
        let asks: Vec<_> = alone.difference(&person).map(String::as_str).collect();
        assert_eq!(
            asks,
            ["BatchMode=yes", "ControlMaster=no", "ControlPath=none"]
        );
    }

    #[test]
    fn an_ssh_nobody_sits_at_is_lent_the_session_s_agent() {
        let agent = |sits: &Sits| {
            let ssh = started(sits);
            let found = (ssh.as_std().get_envs()).find(|(name, _)| *name == SSH_AGENT);
            found.and_then(|(_, at)| at.map(|at| at.to_str().unwrap().to_owned()))
        };
        let lent = Some("/run/user/1000/agent".to_owned());
        let nobody = Sits::Nobody {
            agent: lent.clone(),
        };
        assert_eq!(agent(&nobody), lent);
        assert_eq!(agent(&Sits::Nobody { agent: None }), None);
    }

    /// A go that gives up on it leaves no ssh behind, as one that waits
    /// for an agent; a Person's may share its connection with others.
    #[test]
    fn an_ssh_nobody_sits_at_ends_with_its_pipe() {
        assert!(started(&Sits::Nobody { agent: None }).get_kill_on_drop());
        assert!(!started(&Sits::Person).get_kill_on_drop());
    }

    /// A sign-in link gives its ssh the whole time the Person has, and
    /// never less than it had.
    #[tokio::test(start_paused = true)]
    async fn a_sign_in_link_gives_its_ssh_the_person_s_time() {
        let signs = Signs::new(None);
        let began = Instant::now();
        let mut until = began + ANSWER;
        asks_in(&signs, "https://login.tailscale.com/a/1", &mut until);
        assert_eq!(until, began + SIGN_IN);
        let link = signs.borrow().clone();
        assert_eq!(link.as_deref(), Some("https://login.tailscale.com/a/1"));
        until = began + SIGN_IN * 2;
        asks_in(&signs, "https://login.tailscale.com/a/2", &mut until);
        assert_eq!(until, began + SIGN_IN * 2);
    }

    /// A go that waits gives the Person longer than they have to sign in.
    #[test]
    fn an_ssh_that_may_wait_for_a_sign_in_outlasts_it() {
        let said = |key: &str| -> u64 {
            let one = PATIENT.iter().find_map(|one| one.strip_prefix(key));
            one.unwrap().parse().unwrap()
        };
        let waits = said("ServerAliveInterval=") * said("ServerAliveCountMax=");
        assert!(Duration::from_secs(waits) > SIGN_IN);
    }

    #[tokio::test]
    async fn what_another_machine_prints_is_read_line_by_line_and_cut() {
        let long = "x".repeat(LINE_MOST * 3);
        let said = format!("one\r\n{long}\n\nlast");
        let mut lines = Lines::of(Some(said.as_bytes()));
        assert_eq!(lines.next().await.as_deref(), Some("one"));
        assert_eq!(lines.next().await.map(|line| line.len()), Some(LINE_MOST));
        assert_eq!(lines.next().await.as_deref(), Some(""));
        assert_eq!(lines.next().await.as_deref(), Some("last"));
        assert_eq!(lines.next().await, None);
        assert!(lines.ended);
        assert!(Lines::of(None::<&[u8]>).ended);
        // In the log: no control characters, and short.
        assert_eq!(plain("\u{1b}[31mred\u{202e}"), "[31mred");
        assert_eq!(plain(&long).len(), 300);
    }

    #[test]
    fn a_sign_in_link_is_tailscale_s_own_alone() {
        let line = "# To authenticate, visit: https://login.tailscale.com/a/1bc2d3\"";
        let url = "https://login.tailscale.com/a/1bc2d3";
        assert_eq!(sign_in_of(line), Some(url));
        for no in [
            "https://login.tailscale.com.evil.example/a/1",
            "https://evil.example/?https://login.tailscale.com/a/1",
            "http://login.tailscale.com/a/1",
            "nothing",
        ] {
            assert_eq!(sign_in_of(no), None, "{no}");
        }
        let long = format!("https://login.tailscale.com/{}", "a".repeat(400));
        assert_eq!(sign_in_of(&long), None);
    }

    #[test]
    fn a_config_s_own_forwards_are_found_and_a_port_taken_is_told() {
        let said = "user roma\nlocalforward 8080 [127.0.0.1]:80\nLocalForward 1 a:2\n\
                    dynamicforward 1080\nclearallforwardings no\n";
        assert_eq!(forwards_in(said), ["localforward", "dynamicforward"]);
        assert_eq!(forwards_in("user roma\nport 22\n"), Vec::<String>::new());
        for taken in [
            "bind [127.0.0.1]:40001: Address already in use",
            "channel_setup_fwd_listener_tcpip: cannot listen to port: 40001",
        ] {
            assert!(no_listen(taken, 40001), "{taken}");
            // Another port the config forwards, and no beginning of one.
            assert!(!no_listen(taken, 4000), "{taken}");
        }
        assert!(!no_listen("Connection closed by 10.0.0.1 port 22", 22));
    }
}
