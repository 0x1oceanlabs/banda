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
//! The window's main starts its own yet (`client/desktop/src/ssh.ts`),
//! until #3380 moves it here: `fixtures/ssh.json`, which both read in
//! their tests, holds the two to the same options and command.

use crate::pipe::Owned;
use banda_kernel::devices::Pipe;
use banda_kernel::{Refusal, SSH_AGENT};
use serde::Deserialize;
use std::path::Path;
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use tokio::process::Command;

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
/// door has no `ssh` (ADR 0152, decision 2).
#[derive(Deserialize)]
struct Listed {
    name: String,
    ssh: Option<String>,
    banda: Option<String>,
}

#[derive(Deserialize)]
struct Hosts {
    #[serde(default)]
    hosts: Vec<Listed>,
}

/// What every ssh is given: no terminal, no agent, no X11, no tunnel, no
/// forward and no command of the config's own, the log level that shows
/// Tailscale's sign-in link, and a machine that does not answer in 10 s
/// given up.
const OPTIONS: [&str; 17] = [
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
    "-o",
    "ClearAllForwardings=yes",
];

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
        let text = std::fs::read_to_string(config.join("hosts.toml")).unwrap_or_default();
        Row::in_text(&text, name)
    }

    fn in_text(text: &str, name: &str) -> Result<Row, Refusal> {
        let hosts: Hosts = toml::from_str(text)
            .map_err(|error| Refusal::invalid(format!("hosts.toml does not read: {error}")))?;
        let Some(found) = hosts.hosts.into_iter().find(|one| one.name == name) else {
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

    /// Whether where ssh goes, and the `banda` there, are in characters no
    /// shell takes for its own, as the window takes them
    /// (`client/desktop/src/hosts.ts`).
    fn plain(&self) -> bool {
        let destination = |c: char| c.is_ascii_alphanumeric() || "._@:[]/-".contains(c);
        let path = |c: char| c.is_ascii_alphanumeric() || "._/~-".contains(c);
        !self.ssh.is_empty()
            && !self.ssh.starts_with('-')
            && self.ssh.chars().all(destination)
            && self.banda.as_deref().is_none_or(|banda| {
                (banda.starts_with('/') || banda.starts_with("~/")) && banda.chars().all(path)
            })
    }

    /// What `banda <words>` printed there, the Person at a terminal: the
    /// row's own `banda`, else `own`, as it is found there; where it is
    /// not, each other of `every` there is said.
    pub async fn said(&self, own: Banda, every: &[Banda], words: &str) -> Result<String, Unsaid> {
        // `output()` would take what ssh says there from the Person: its
        // reason, or Tailscale's sign-in link it waits on.
        let ran = started(&Sits::Person)
            .arg("--")
            .arg(&self.ssh)
            .arg(remote(self.banda.as_deref(), own, every, words))
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .spawn()
            .map_err(|error| Unsaid::Broken(format!("ssh did not start: {error}")))?;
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
        let mut ssh = started(sits)
            .arg("-W")
            .arg(format!("127.0.0.1:{port}"))
            .arg("--")
            .arg(&self.ssh)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .map_err(|error| format!("ssh did not start: {error}"))?;
        let (Some(to), Some(from)) = (ssh.stdin.take(), ssh.stdout.take()) else {
            return Err("ssh gave no pipe.".to_owned());
        };
        Ok(Box::new(Owned {
            _by: ssh,
            stream: tokio::io::join(from, to),
        }))
    }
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
        let agent = tokio::task::spawn_blocking(self.agent).await;
        let agent = agent.ok().flatten();
        let pipe = row.door(self.port, &Sits::Nobody { agent })?;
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

/// What runs `banda <words>` there through `sh`, whatever the login shell
/// is: the `banda` of `hosts.toml`, else the first of `own` it finds there:
/// on PATH, the newest copy in its data folder, or macOS's app; with none,
/// it says which other of `every` is there and where, and exits 127. None of
/// them is run in its place: which one the row means is the Person's to
/// say (ADR 0141).
fn remote(banda: Option<&str>, own: Banda, every: &[Banda], words: &str) -> String {
    let runtime =
        r#"env XDG_RUNTIME_DIR="${XDG_RUNTIME_DIR:-/run/user/$(id -u)}" BANDA_OVER_SSH=1"#;
    let Banda { folder, name } = own;
    // `var` there is the program of `folder`'s Banda, where it is.
    let find = |var: &str, folder: &str| {
        format!(
            r#"{var}=$(command -v {folder}) || {var}=$(ls -1d "$d"/{folder}/engine/*/banda 2>/dev/null | sort -V | tail -n 1)"#
        )
    };
    let lines = match banda {
        Some(banda) => vec![format!("exec {runtime} {banda} {words}")],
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
                format!(r#"exec {runtime} "$b" {words}"#),
            ]
        }
    };
    format!("sh -c '{}'", lines.join("; "))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    const TOML: &str = "[[hosts]]\nname = \"arc\"\nssh = \"roma@arc\"\n\n[[hosts]]\nname = \"mac\"\n\
                        ssh = \"m1\"\nbanda = \"~/bin/banda-dev\"\n\n[[hosts]]\nname = \"evil\"\n\
                        ssh = \"-oProxyCommand=x\"\n";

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

    /// What the window's main and this file both hold to
    /// (`client/desktop/src/hosts.test.ts`).
    #[derive(Deserialize)]
    struct Fixture {
        /// What an ssh nobody sits at is given, in any order.
        options: BTreeSet<String>,
        /// `banda start` there by the row's own `banda`, and by none.
        named: String,
        found: String,
    }

    fn fixture() -> Fixture {
        serde_json::from_str(include_str!("../fixtures/ssh.json")).unwrap()
    }

    #[test]
    fn a_machine_is_one_of_hosts_toml_by_its_name() {
        let arc = Row::in_text(TOML, "arc").unwrap();
        assert_eq!((arc.ssh.as_str(), arc.banda), ("roma@arc", None));
        let mac = Row::in_text(TOML, "mac").unwrap();
        assert_eq!(mac.banda.as_deref(), Some("~/bin/banda-dev"));
        // An option is no place ssh goes.
        assert!(Row::in_text(TOML, "evil").is_err());
        // One joined at its door, with no ssh, is no machine to go to by
        // ssh, and takes no other machine's road away.
        let beside = format!(
            "{TOML}\n[[hosts]]\nname = \"harbor\"\ndoor = \"https://harbor.tail1.ts.net\"\n"
        );
        assert_eq!(Row::in_text(&beside, "arc").unwrap().ssh, "roma@arc");
        let alone = Row::in_text(&beside, "harbor").unwrap_err();
        assert!(alone.message.contains("at its door alone"), "{alone:?}");
        assert!(Row::in_text(TOML, "nowhere").is_err());
        assert!(Row::in_text("", "arc").is_err());
        assert!(Row::in_text("[[hosts", "arc").is_err());
    }

    #[test]
    fn the_command_there_runs_the_banda_named_or_finds_this_one_as_the_window_does() {
        let fixture = fixture();
        let named = remote(Some("~/bin/banda-dev"), DEV, &EVERY, "start");
        assert_eq!(named, fixture.named);
        let found = remote(None, DEV, &EVERY, "start");
        assert_eq!(found, fixture.found);
        // Nothing ends sh's quotes.
        assert!(!found[7..found.len() - 1].contains('\''));
    }

    fn given(sits: &Sits) -> BTreeSet<String> {
        let ssh = started(sits);
        let given = ssh.as_std().get_args();
        given.map(|one| one.to_str().unwrap().to_owned()).collect()
    }

    #[test]
    fn an_ssh_nobody_sits_at_is_the_window_s_own_and_a_person_s_may_ask() {
        let alone = given(&Sits::Nobody { agent: None });
        assert_eq!(alone, fixture().options);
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
}
