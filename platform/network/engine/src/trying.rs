//! What the Person's gestures ask of another machine by this machine's own
//! ssh, but to bring it (`bringing.rs`): Test, Install and Stop Banda in
//! Settings → Machines (ADR 0119, decision 8), and a port of it opened here
//! by a click (ADR 0120, decision 2). #3380.
//!
//! - Test and Install are asked before the machine has a row, so these take
//!   the address the Person typed, held to the characters a row is
//!   ([`Row::typed`]). Nothing else takes one: Stop Banda and a port go by
//!   the row's name.
//! - Test starts nothing there. Install runs this Banda's own `install.sh`
//!   there for this Banda's own version: neither is the call's to say.
//! - An Install goes on whoever hears it, one at an address, until it ends
//!   or is cancelled; an ssh cut short takes the script there with it, which
//!   leaves nothing half put in place.
//! - A port is open while it is heard, as a hold is there
//!   (`network.hold`).
//!
//! What that machine prints is not trusted: it is cut as `ssh.rs` cuts it,
//! and what is shown of it has no character that hides.

use crate::bringing::{Not, Status, There, UNEXPECTED};
use crate::ssh::{ANSWER, Banda, Here, Install, NoLine, Row, becomes, plain};
use crate::{NetworkModule, Paired};
use banda_kernel::{Call, Code, MachineIcon, Named, Refusal, Stream, clean_name, hidden, watching};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::io::ErrorKind;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::time::Duration;
use tokio::net::TcpSocket;
use tokio::sync::watch;
use tokio::task::AbortHandle;
use ts_rs::TS;

/// How long Test has there.
const TEST: Duration = Duration::from_secs(30);
/// How long Install has there: a download of some 50 MB, over a slow link
/// too.
const INSTALL: Duration = Duration::from_secs(10 * 60);
/// How many lines of an Install are kept: it says a few.
const LINES_MOST: usize = 64;
/// How many ports are tried here for one of another machine, from its own
/// number on.
const PORTS: u16 = 10;
/// How long a port is open here at its own number alone: a sign-in's time.
const SAME_MOST: Duration = Duration::from_secs(10 * 60);

/// A machine the Person typed the address of.
#[derive(Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, export_to = "network/")]
pub struct TrySsh {
    /// Where ssh goes, as a row's `ssh`.
    ssh: String,
    /// The `banda` to ask there, as a row's; with none, this build's own is
    /// looked for.
    #[serde(default)]
    #[ts(optional)]
    banda: Option<String>,
}

/// The address an Install goes to.
#[derive(Clone, Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, export_to = "network/")]
pub struct InstallAt {
    /// Where ssh goes, as a row's `ssh`.
    ssh: String,
}

/// A build of Banda there, as far as it said one.
#[derive(Debug, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "network/")]
pub struct BuildThere {
    build: Option<String>,
    version: Option<String>,
}

/// The engine that runs there.
#[derive(Debug, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "network/")]
pub struct EngineThere {
    #[serde(flatten)]
    said: BuildThere,
    /// Whether this Banda speaks with it.
    speaks: bool,
}

/// What Test found at an address.
#[derive(Debug, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "state", rename_all = "lowercase")]
#[ts(export, export_to = "network/")]
pub enum Tried {
    /// A Banda there.
    Found {
        /// As its `banda status` says it, "Arch Linux", "macOS 26.1"; from a
        /// Banda before that, "Linux" or "macOS", as its `uname` says; none
        /// when neither does. Plain text, cut short.
        system: Option<String>,
        /// Its own name and icon (ADR 0095, decisions 2 and 3), cleaned as
        /// the page cleans a Welcome's; none from a Banda before them.
        named: Option<Named>,
        /// The `banda` found there.
        banda: BuildThere,
        /// Its engine, where one runs.
        engine: Option<EngineThere>,
    },
    /// Reachable, with no Banda there: what Install would put there, by what
    /// `install.sh --check` says of it: its system, as found, and `arch`,
    /// "x86_64" or "arm64".
    Missing {
        system: Option<String>,
        arch: String,
        version: String,
    },
    /// ssh waits for the Person to sign in to Tailscale at `url`: Test is
    /// asked again once they have.
    SignIn { url: String },
    /// It was not reached.
    Away { why: String },
    /// What is wrong there, which asking again does not change.
    Refused { why: String },
}

/// An Install on its way, or as it ended.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "network/")]
pub struct Installing {
    /// What its `install.sh` said there so far, a line each.
    lines: Vec<String>,
    /// How it ended; none while it goes.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    ended: Option<InstallEnded>,
}

/// How an Install ended.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "state", rename_all = "lowercase")]
#[ts(export, export_to = "network/")]
pub enum InstallEnded {
    /// The version in place there, and its folder.
    Installed { version: String, path: String },
    /// Nothing is in place, and why.
    Failed { why: String },
}

/// An Install the engine keeps.
pub(crate) struct KeptInstall {
    said: watch::Sender<Installing>,
    task: AbortHandle,
}

/// Which machine's Banda to stop.
#[derive(Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, export_to = "network/")]
pub struct StopThere {
    /// The machine by its name in this machine's `hosts.toml`.
    name: String,
    /// Whether it stops though Agents work there.
    #[serde(default)]
    #[ts(as = "Option<bool>", optional)]
    force: bool,
}

/// What Stop Banda came to.
#[derive(Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export, export_to = "network/")]
pub enum StoppedThere {
    Stopped,
    /// Agents work there, and nothing was stopped.
    Working,
}

/// A port of another machine to open here.
#[derive(Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, export_to = "network/")]
pub struct OpenPort {
    /// The machine by its name in this machine's `hosts.toml`.
    name: String,
    /// Its port, on its loopback.
    port: std::num::NonZeroU16,
    /// Only at the same port here, which a page that answers to it names, as
    /// a sign-in's does, and for a sign-in's time.
    #[serde(default)]
    #[ts(as = "Option<bool>", optional)]
    same: bool,
}

/// How a port of another machine stands here.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "state", rename_all = "lowercase")]
#[ts(export, export_to = "network/")]
pub enum PortHere {
    Opening,
    /// It is `port` of this machine's loopback, until the stream ends.
    Open {
        port: u16,
    },
    /// This machine has that port for another.
    Taken,
    Refused {
        why: String,
    },
}

/// Why a command there came to nothing.
enum Fell {
    /// ssh waits for the Person to sign in to Tailscale by this link, which
    /// ends it: they ask again once they have.
    SignIn(String),
    Not(Not),
}

impl Fell {
    /// Its words for `row`'s machine, the Person's.
    fn why(&self, row: &Row) -> String {
        match self {
            Fell::SignIn(_) => format!("sign in to Tailscale to reach {} first", row.ssh()),
            Fell::Not(not) => not.why(),
        }
    }
}

impl From<Fell> for Tried {
    fn from(fell: Fell) -> Tried {
        match fell {
            Fell::SignIn(url) => Tried::SignIn { url },
            Fell::Not(Not::Refused(why) | Not::NoBanda(why)) => Tried::Refused { why },
            Fell::Not(not) => Tried::Away { why: not.why() },
        }
    }
}

/// What `command` comes to at `row`'s machine, `within` so long.
async fn came(
    row: &Row,
    here: &Here,
    command: &str,
    within: Duration,
    prints: &(dyn Fn(&str) + Sync),
) -> Result<There, Fell> {
    let (signs, mut link) = watch::channel(None);
    tokio::select! {
        there = row.comes(here, command, within, &signs, prints) => there.map_err(Fell::Not),
        Ok(()) = link.changed() =>
            Err(Fell::SignIn(link.borrow_and_update().clone().unwrap_or_default())),
    }
}

/// Text another machine wrote of itself, as a window may show it.
fn cleaned(said: &Value, most: usize) -> Option<String> {
    let text: String = (said.as_str()?.chars())
        .filter(|c| !hidden(*c))
        .take(most)
        .collect();
    Some(text.trim().to_owned()).filter(|text| !text.is_empty())
}

/// A machine's name and icon as its `banda status` says them; an icon it
/// cannot read is `desktop`.
fn named(said: &Value) -> Option<Named> {
    let name = clean_name(said["name"].as_str()?);
    (!name.is_empty()).then(|| Named {
        name,
        icon: MachineIcon::deserialize(said).unwrap_or_default(),
    })
}

impl BuildThere {
    /// A build and a version as they may be shown: plain, or none.
    fn of(build: Option<&str>, version: Option<&str>) -> BuildThere {
        let hex = |one: &&str| one.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
        let plain = |one: &&str| {
            one.starts_with(|c: char| c.is_ascii_alphanumeric())
                && (one.chars()).all(|c| c.is_ascii_alphanumeric() || ".+_-".contains(c))
        };
        BuildThere {
            build: build
                .filter(|one| (1..=128).contains(&one.len()))
                .filter(hex)
                .map(str::to_owned),
            version: version
                .filter(|one| one.len() <= 64)
                .filter(plain)
                .map(str::to_owned),
        }
    }

    /// What the first line of `banda --version` says: its app's name, one of
    /// `every`, or
    /// `banda` from one before that, its version, which begins with a digit,
    /// and its build last (`version_said` in the engine's program).
    fn in_line(line: &str, every: &[Banda]) -> Option<BuildThere> {
        let mut names = every.iter().map(|one| one.name).chain(["banda"]);
        let said = names.find_map(|name| {
            let said = line.strip_prefix(name)?.strip_prefix(' ')?;
            said.starts_with(|c: char| c.is_ascii_digit())
                .then_some(said)
        })?;
        let version = said.split_whitespace().next()?;
        let build = said
            .rsplit_once("(build ")
            .and_then(|(_, build)| build.split(')').next());
        Some(BuildThere::of(build, Some(version)))
    }
}

/// What Test found, from what its probe printed there: `uname -s`, what
/// `banda --version` says, some lines of it, and `banda status`.
fn found(there: &There, every: &[Banda]) -> Tried {
    let line = |at: usize| there.lines.get(at).map_or("", String::as_str);
    let Some(banda) = BuildThere::in_line(line(1), every) else {
        return Tried::Away {
            why: UNEXPECTED.to_owned(),
        };
    };
    let status = there.lines.get(2..).and_then(<[String]>::last);
    let status = status.and_then(|last| serde_json::from_str::<Status>(last).ok());
    let Some(status) = status.filter(|_| there.code == 0) else {
        let code = there.code;
        return Tried::Refused {
            why: format!("banda there could not say whether its engine runs (code {code})"),
        };
    };
    let uname = match line(0) {
        "Linux" => Some("Linux"),
        "Darwin" => Some("macOS"),
        _ => None,
    };
    Tried::Found {
        system: cleaned(&status.system, 40).or(uname.map(str::to_owned)),
        named: named(&status.named),
        banda,
        engine: status.running.then(|| EngineThere {
            said: BuildThere::of(status.build.as_deref(), status.version.as_deref()),
            speaks: status.unspoken().is_none(),
        }),
    }
}

/// Why `install.sh` failed, as its last `failed <why>` says it.
fn failed(there: &There) -> Option<String> {
    let mut last = there.errors.iter().rev();
    let why = last.find_map(|line| line.strip_prefix("failed "))?;
    Some(plain(why))
}

impl Install {
    /// What runs there: `install.sh`, through `sh` whatever the login shell
    /// is, for this Banda's version (ADR 0119, decision 8). The script goes
    /// in the command itself, in base64, which every shell takes as it is,
    /// fish's quotes too; so ssh needs no stdin.
    fn command(&self, check: bool) -> String {
        format!(
            "echo {} | base64 -d | sh -s -- --channel {}{} {}",
            STANDARD.encode(self.script),
            self.channel,
            if check { " --check" } else { "" },
            self.version
        )
    }
}

impl From<Not> for Refusal {
    fn from(not: Not) -> Refusal {
        Refusal::conflict(not.why())
    }
}

/// Whether `port` is taken on this machine: ssh could not listen on it, or
/// a program listens on the other loopback, which `localhost` names too and
/// a dev server may hold alone. Elsewhere than on Linux, one that listens
/// on every address leaves each alone free to take, so those are looked at
/// too.
fn taken(port: u16) -> bool {
    let binds = |at: IpAddr| {
        let socket = match at {
            IpAddr::V4(_) => TcpSocket::new_v4(),
            IpAddr::V6(_) => TcpSocket::new_v6(),
        }?;
        // Past what an ended connection leaves, which on Windows would take
        // the port from who has it.
        #[cfg(unix)]
        socket.set_reuseaddr(true)?;
        socket.bind((at, port).into())
    };
    let held = |at: IpAddr| binds(at).is_err_and(|error| error.kind() == ErrorKind::AddrInUse);
    binds(Ipv4Addr::LOCALHOST.into()).is_err()
        || held(Ipv6Addr::LOCALHOST.into())
        || cfg!(not(target_os = "linux"))
            && (held(Ipv4Addr::UNSPECIFIED.into()) || held(Ipv6Addr::UNSPECIFIED.into()))
}

impl Paired {
    /// Test: what is at the address, starting nothing there (#837).
    pub async fn try_ssh(&self, TrySsh { ssh, banda }: TrySsh) -> Result<Tried, Refusal> {
        let row = Row::typed(ssh, banda)?;
        let here = self.ssh_here()?;
        if let Some(why) = row.forwards().await {
            return Ok(Tried::Refused { why });
        }
        let command = row.there(here, |banda| {
            let status = becomes(banda, "status");
            format!("uname -s; {banda} --version && {status}")
        });
        Ok(match came(&row, here, &command, TEST, &|_| {}).await {
            Ok(there) => found(&there, here.every),
            // A row that names a `banda` is refused: the Person said where.
            Err(Fell::Not(Not::NoBanda(why))) if row.banda().is_none() => {
                missing(&row, here, why).await
            }
            Err(fell) => fell.into(),
        })
    }

    /// Begins an Install at the address: one there at a time.
    pub fn install(&self, InstallAt { ssh }: InstallAt) -> Result<(), Refusal> {
        let row = Row::typed(ssh.clone(), None)?;
        let here = self.ssh_here()?.clone();
        let mut installs = self.0.installs.lock().unwrap();
        let goes = |one: &KeptInstall| one.said.borrow().ended.is_none();
        if installs.get(&ssh).is_some_and(goes) {
            return Err(Refusal::conflict(format!(
                "Banda is being installed on {ssh} already"
            )));
        }
        let said = watch::Sender::new(Installing::default());
        let says = said.clone();
        let task = tokio::spawn(async move {
            let ended = match installs_there(&row, &here, &says).await {
                Ok(installed) => installed,
                Err(why) => InstallEnded::Failed { why },
            };
            ends(&says, ended);
        });
        let task = task.abort_handle();
        // The last at this address, and those that go at others.
        installs.retain(|_, one| goes(one));
        installs.insert(ssh, KeptInstall { said, task });
        Ok(())
    }

    /// The Install at the address, from its first line until it ended.
    pub fn installing(&self, InstallAt { ssh }: InstallAt) -> Result<Stream, Refusal> {
        let installs = self.0.installs.lock().unwrap();
        let Some(one) = installs.get(&ssh) else {
            return Err(Refusal::invalid("No Banda is being installed there."));
        };
        Ok(watching(one.said.subscribe()))
    }

    /// Ends the Install at the address, its ssh and the script there; one
    /// that ended, or is none, is left as it is.
    pub fn cancel_install(&self, InstallAt { ssh }: &InstallAt) {
        if let Some(one) = self.0.installs.lock().unwrap().get(ssh) {
            one.task.abort();
            let why = "Install was cancelled".to_owned();
            ends(&one.said, InstallEnded::Failed { why });
        }
    }

    /// Stop Banda: its own `banda stop` there, which refuses while Agents
    /// work, unless `force`.
    pub async fn stop_there(&self, ask: StopThere) -> Result<StoppedThere, Refusal> {
        let here = self.ssh_here()?;
        let row = Row::of(&here.config, &ask.name)?;
        let command = row.command(here, if ask.force { "stop --force" } else { "stop" });
        let there = came(&row, here, &command, ANSWER, &|_| {}).await;
        let there = there.map_err(|fell| {
            Refusal::conflict(match fell {
                Fell::Not(Not::Late(_)) => "Banda there did not stop in time".to_owned(),
                fell => fell.why(&row),
            })
        })?;
        if there.code == 0 {
            return Ok(StoppedThere::Stopped);
        }
        match row.refusal(&there) {
            Some((Code::Conflict, _)) if !ask.force => Ok(StoppedThere::Working),
            Some((_, why)) => Err(Refusal::conflict(why)),
            None => Err(Refusal::conflict(format!(
                "Banda there did not stop (code {})",
                there.code
            ))),
        }
    }

    /// Opens a port of the row's machine on this machine's loopback while it
    /// is heard: at the same number where that is free, else the next free
    /// one, so a page that names its own address, a dev server's socket and
    /// a sign-in's callback work unchanged.
    pub fn open_port(&self, ask: OpenPort) -> Result<Stream, Refusal> {
        let here = self.ssh_here()?.clone();
        let row = Row::of(&here.config, &ask.name)?;
        let (said, hears) = watch::channel(PortHere::Opening);
        tokio::spawn(async move {
            tokio::select! {
                () = said.closed() => {}
                () = opens(&row, &here, &ask, &said) => {}
            }
        });
        Ok(watching(hears))
    }
}

/// A machine where Test found no Banda of this build: what Install would
/// put there, as `install.sh --check` says it there, or why not; `why` where
/// that could not be asked.
async fn missing(row: &Row, here: &Here, why: String) -> Tried {
    let Some(install) = &here.install else {
        return Tried::Refused { why };
    };
    let Ok(there) = came(row, here, &install.command(true), TEST, &|_| {}).await else {
        return Tried::Refused { why };
    };
    let machine = there.lines.iter().find_map(|line| {
        let (_os, rest) = line.strip_prefix("machine ")?.split_once(' ')?;
        Some(rest.split_once(' ').unwrap_or((rest, "")))
    });
    match machine.filter(|_| there.code == 0) {
        Some((arch, system)) => Tried::Missing {
            system: cleaned(&system.into(), 40),
            arch: plain(arch),
            version: install.version.to_owned(),
        },
        None => Tried::Refused {
            why: failed(&there).unwrap_or(why),
        },
    }
}

/// Runs the Install at `row`'s machine, each line it says kept in `says`.
async fn installs_there(
    row: &Row,
    here: &Here,
    says: &watch::Sender<Installing>,
) -> Result<InstallEnded, String> {
    let prints = |line: &str| {
        says.send_if_modified(|now| {
            let room = now.lines.len() < LINES_MOST;
            now.lines.extend(room.then(|| plain(line)));
            room
        });
    };
    let Some(install) = &here.install else {
        return Err("This build of Banda cannot install Banda on another machine yet.".to_owned());
    };
    let there = came(row, here, &install.command(false), INSTALL, &prints).await;
    let there = there.map_err(|fell| match fell {
        Fell::Not(Not::Late(_)) => format!("{} did not finish in time", row.ssh()),
        fell => fell.why(row),
    })?;
    // Its last word, though it warned of much before.
    let installed = says.borrow().lines.iter().rev().find_map(|line| {
        let said = (line.strip_prefix("installed ")).or_else(|| line.strip_prefix("present "))?;
        let (version, path) = said.split_once(' ')?;
        Some(InstallEnded::Installed {
            version: version.to_owned(),
            path: path.to_owned(),
        })
    });
    installed.filter(|_| there.code == 0).ok_or_else(|| {
        failed(&there).unwrap_or_else(|| format!("install.sh there ended with code {}", there.code))
    })
}

/// Says how an Install ended, once.
fn ends(said: &watch::Sender<Installing>, ended: InstallEnded) {
    said.send_if_modified(|now| {
        let first = now.ended.is_none();
        if first {
            now.ended = Some(ended);
        }
        first
    });
}

/// Opens the port `ask` asks for, and returns as it is open no more, or
/// never was, which `said` says.
async fn opens(row: &Row, here: &Here, ask: &OpenPort, said: &watch::Sender<PortHere>) {
    let port = ask.port.get();
    let last = if ask.same {
        port
    } else {
        port.saturating_add(PORTS - 1)
    };
    let says = |now| {
        said.send_replace(now);
    };
    for from in port..=last {
        if taken(from) {
            continue;
        }
        let mut line = match row.line_from(here, from, port, None).await {
            Ok(line) => line,
            Err(NoLine::Taken) => continue,
            Err(NoLine::Broken(why)) => {
                let machine = row.name();
                tracing::info!(machine, port, why, "its port is not open here");
                let why = format!("ssh to {machine} did not open its port {port}.");
                return says(PortHere::Refused { why });
            }
        };
        says(PortHere::Open { port: from });
        // A sign-in's port is one programs of this machine want too, as a
        // sign-in of their own, so it is not held for longer than one.
        let most = if ask.same { SAME_MOST } else { Duration::MAX };
        let _ = tokio::time::timeout(most, line.ends()).await;
        return;
    }
    says(if ask.same {
        PortHere::Taken
    } else {
        let why = format!("No port from {port} on is free here.");
        PortHere::Refused { why }
    });
}

impl NetworkModule {
    pub(crate) async fn try_ssh(&self, _: Call, ask: TrySsh) -> Result<Tried, Refusal> {
        self.paired.try_ssh(ask).await
    }

    pub(crate) async fn install(&self, _: Call, at: InstallAt) -> Result<(), Refusal> {
        self.paired.install(at)
    }

    pub(crate) async fn installing(&self, _: Call, at: InstallAt) -> Result<Stream, Refusal> {
        self.paired.installing(at)
    }

    pub(crate) async fn cancel_install(&self, _: Call, at: InstallAt) -> Result<(), Refusal> {
        self.paired.cancel_install(&at);
        Ok(())
    }

    pub(crate) async fn stop_there(
        &self,
        _: Call,
        ask: StopThere,
    ) -> Result<StoppedThere, Refusal> {
        self.paired.stop_there(ask).await
    }

    pub(crate) async fn open_port(&self, _: Call, ask: OpenPort) -> Result<Stream, Refusal> {
        self.paired.open_port(ask)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::net::TcpListener;

    const fn banda(folder: &'static str, name: &'static str) -> Banda {
        Banda { folder, name }
    }
    const EVERY: [Banda; 3] = [
        banda("banda", "Banda"),
        banda("banda-dev", "Banda Dev"),
        banda("banda-local", "Banda Local"),
    ];

    #[test]
    fn a_build_there_is_what_the_first_line_of_its_version_says() {
        let build = |build: Option<&str>, version: Option<&str>| BuildThere {
            build: build.map(str::to_owned),
            version: version.map(str::to_owned),
        };
        let whole = build(Some("1d72"), Some("0.1763.0"));
        for name in ["banda", "Banda", "Banda Dev", "Banda Local"] {
            let line = format!("{name} 0.1763.0 (a1b2c3d, 2026-12-01) (build 1d72)");
            assert_eq!(
                BuildThere::in_line(&line, &EVERY).as_ref(),
                Some(&whole),
                "{line}"
            );
        }
        for (line, said) in [
            ("banda 0.0.0-local", build(None, Some("0.0.0-local"))),
            // What is not a build or a version is not shown.
            ("banda 1.0 (build <b>)", build(None, Some("1.0"))),
            ("banda 1<b> (build 1d72)", build(Some("1d72"), None)),
        ] {
            assert_eq!(BuildThere::in_line(line, &EVERY), Some(said), "{line}");
        }
        for line in ["Welcome!", "banda", "banda dev", "Banda  ", ""] {
            assert_eq!(BuildThere::in_line(line, &EVERY), None, "{line}");
        }
    }

    #[test]
    fn a_machine_s_name_and_system_are_cleaned_as_a_welcome_s_are() {
        let said = named(&json!({
            "name": "\u{200b}Roma's\u{7} MacBook\u{2028} Pro 14-inch", "icon": "A toaster",
        }));
        let said = said.unwrap();
        assert_eq!(said.name, "Roma's MacBook P");
        assert_eq!(said.icon, "desktop".into());
        let server = named(&json!({ "name": "arc", "icon": "server" })).unwrap();
        assert_eq!(server.icon, "server".into());
        let custom = named(&json!({"name":"arc","icon":"desktop","lucide":"tree-pine"})).unwrap();
        assert_eq!(custom.icon, "tree-pine".into());
        for none in [
            json!(null),
            json!("arc"),
            json!({}),
            json!({ "name": " \u{200b} " }),
        ] {
            assert_eq!(named(&none), None, "{none}");
        }
        let system = |said: Value| cleaned(&said, 40);
        assert_eq!(
            system(json!("macOS\u{202e} 26.1\n")).as_deref(),
            Some("macOS 26.1")
        );
        assert_eq!(system(json!("x".repeat(100))), Some("x".repeat(40)));
        assert_eq!((system(json!(3)), system(json!(" "))), (None, None));
    }

    /// The script goes whole through whatever shell the login has there.
    #[cfg(unix)]
    #[test]
    fn install_s_command_runs_the_script_through_sh_quotes_and_backslashes_kept() {
        let install = Install {
            script: "printf '%s|' \"$@\"; echo \"it's \\\\ $(printf '\\101')\"",
            channel: "stable",
            version: "0.1.0-dev.660",
        };
        for shell in ["sh", "bash", "zsh", "fish"] {
            let mut run = std::process::Command::new(shell);
            // One this machine has not is passed over.
            let Ok(ran) = run.args(["-c", &install.command(true)]).output() else {
                continue;
            };
            let said = String::from_utf8_lossy(&ran.stdout);
            let whole = "--channel|stable|--check|0.1.0-dev.660|it's \\ A\n";
            assert_eq!(said, whole, "{shell}");
        }
    }

    #[test]
    fn a_port_is_taken_by_a_program_on_either_loopback_or_on_every_address() {
        let addresses = [
            std::net::IpAddr::from(Ipv4Addr::LOCALHOST),
            Ipv6Addr::LOCALHOST.into(),
            Ipv4Addr::UNSPECIFIED.into(),
        ];
        for at in addresses {
            // A machine with no IPv6 has no other loopback.
            let Ok(held) = TcpListener::bind((at, 0)) else {
                assert!(at.is_ipv6(), "{at}");
                continue;
            };
            assert!(taken(held.local_addr().unwrap().port()), "{at}");
        }
        // Let go of, a number is free, but where another test's connection
        // was given it that moment (#3945): a few go.
        let freed = |_| {
            let held = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
            let port = held.local_addr().unwrap().port();
            drop(held);
            !taken(port)
        };
        assert!((0..5).any(freed), "a number let go of is free");
    }
}
