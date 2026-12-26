//! The `banda` program as a window and a script use it: `serve` with a
//! parent, then `call` and `follow` over the API; `banda mcp` as a Harness
//! starts it for an Agent; and `banda` as an Agent runs it in its shell,
//! under its pass. The Harness is the fake agent from `tools/fake-agent`.

#[path = "../common/mod.rs"]
mod common;

mod apps;
mod backup;
mod cli;
#[cfg(unix)]
mod lifecycle;
mod mcp;
#[cfg(unix)]
mod moves;
mod pass;

use banda_harnesses::carried::{ADAPTERS_VARIABLE, NODE_VARIABLE};
use common::{fake_harness, wait_for};
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Output, Stdio};
use std::sync::mpsc;
use std::time::Duration;

/// `shells`.
struct Places {
    _dir: tempfile::TempDir,
    root: PathBuf,
    state: PathBuf,
    config: PathBuf,
    mcp: PathBuf,
    shells: PathBuf,
}

impl Places {
    fn new() -> Places {
        let dir = tempfile::tempdir().unwrap();
        common::own_top(dir.path());
        let (root, state, config) = (
            dir.path().join("root"),
            dir.path().join("state"),
            dir.path().join("config"),
        );
        let (mcp, shells) = (dir.path().join("mcp.json"), dir.path().join("shells.json"));
        fake_harness(&config, &shells, Some(&mcp));
        Places {
            _dir: dir,
            root,
            state,
            config,
            mcp,
            shells,
        }
    }

    fn banda(&self, args: &[&str]) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_banda"));
        command
            .args(args)
            .env("BANDA_ROOT", &self.root)
            .env("BANDA_DATA", self._dir.path().join("data"))
            .env("BANDA_STATE", &self.state)
            .env("BANDA_CONFIG", &self.config)
            .env("BANDA_CACHE", self._dir.path().join("cache"))
            .env("BANDA_THUMBNAILS", "")
            .env("BANDA_LOG", "warn")
            // A title's run would open a session of its own, whose MCP
            // servers and shells these tests read (ADR 0118).
            .env("BANDA_AUTO_TITLE", "off")
            // The test's own engine, as its owner, wherever the tests run:
            // in an Agent's shell too, which hands `banda` a pass and names
            // its Project.
            // A checkout's engine is the window's child, or a `banda
            // serve` of the test's own: never the session's service.
            .env_remove("BANDA_ENGINE_AS")
            // No window started it: no Node nor adapters named, as for a
            // `banda serve` run in a shell.
            .env_remove(NODE_VARIABLE)
            .env_remove(ADAPTERS_VARIABLE)
            .env_remove("ELECTRON_RUN_AS_NODE");
        for variable in common::AGENTS {
            command.env_remove(variable);
        }
        command
    }

    /// `banda` as an Agent runs it in its shell, with the variables its
    /// session or its Harness's process hands it.
    fn agent(&self, variables: &Value, args: &[&str]) -> Command {
        let mut command = self.banda(args);
        for name in ["BANDA_TOKEN", "BANDA_ENGINE"] {
            command.env(name, text(&variables[name]));
        }
        command
    }

    fn as_agent(&self, variables: &Value, args: &[&str]) -> Output {
        self.agent(variables, args).output().unwrap()
    }

    /// Starts `banda serve --with-parent` and reads the line that says
    /// where it listens.
    fn serve(&self) -> (Child, ChildStdin, Value) {
        self.serve_with(&[])
    }

    /// [`Places::serve`], with `variables` in the engine's own environment.
    fn serve_with(&self, variables: &[(&str, &str)]) -> (Child, ChildStdin, Value) {
        let mut engine = self
            .banda(&["serve", "--with-parent"])
            .envs(variables.iter().copied())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let stdin = engine.stdin.take().unwrap();
        let mut line = String::new();
        BufReader::new(engine.stdout.take().unwrap())
            .read_line(&mut line)
            .unwrap();
        (engine, stdin, serde_json::from_str(&line).unwrap())
    }

    fn call(&self, method: &str, project: Option<&str>, params: Value) -> Output {
        let params = params.to_string();
        let mut args = vec!["call", method, &params];
        if let Some(project) = project {
            args.extend(["--project", project]);
        }
        self.banda(&args).output().unwrap()
    }

    /// Calls a method that must succeed, and returns what it answered.
    fn ok(&self, method: &str, project: Option<&str>, params: Value) -> Value {
        let output = self.call(method, project, params);
        assert!(output.status.success(), "{method}: {output:?}");
        let answer: Value = serde_json::from_slice(&output.stdout).unwrap();
        answer["ok"].clone()
    }
}

fn text(value: &Value) -> &str {
    value.as_str().unwrap()
}

/// What `start`, `status` or `stop` said as it was refused: on stdout, with
/// exit 1, as another machine's window reads it (ADR 0171, decision 5).
fn on_the_wire(output: &Output) -> Value {
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    serde_json::from_slice(&output.stdout).unwrap()
}

/// What a command that was refused said: its one line of JSON on stderr.
fn refused(output: &Output) -> Value {
    let said = String::from_utf8_lossy(&output.stderr);
    let line = said.lines().rev().find(|line| line.starts_with('{'));
    serde_json::from_str(line.unwrap_or_else(|| panic!("{output:?}"))).unwrap()
}

/// The code of a refusal: on stderr, stdout left empty, and the exit code
/// its own (ADR 0171, decisions 5 and 6).
fn refusal(output: &Output) -> String {
    assert!(output.stdout.is_empty(), "{output:?}");
    let answer = refused(output);
    let code = text(&answer["error"]["code"]).to_owned();
    let exit = match code.as_str() {
        "not_found" => 4,
        "forbidden" => 5,
        "conflict" => 6,
        "may_have_run" => 7,
        _ => 1,
    };
    assert_eq!(output.status.code(), Some(exit), "{output:?}");
    code
}

/// What the engine at `port` answers `GET path`, asked with `headers`:
/// its status line, its headers, and what follows them.
fn get(port: u64, path: &str, headers: &[&str]) -> (String, String, String) {
    use std::io::Read;
    let port = u16::try_from(port).unwrap();
    let mut socket = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
    let more: String = headers
        .iter()
        .map(|header| format!("{header}\r\n"))
        .collect();
    let asked =
        format!("GET {path} HTTP/1.1\r\nHost: 127.0.0.1\r\n{more}Connection: close\r\n\r\n");
    socket.write_all(asked.as_bytes()).unwrap();
    let mut answer = String::new();
    socket.read_to_string(&mut answer).unwrap();
    let (head, body) = answer.split_once("\r\n\r\n").unwrap();
    let (status, head) = head.split_once("\r\n").unwrap_or((head, ""));
    (status.to_owned(), head.to_lowercase(), body.to_owned())
}

/// The first `node` on this test's PATH.
#[cfg(unix)]
fn node() -> PathBuf {
    let path = std::env::var_os("PATH").unwrap_or_default();
    (std::env::split_paths(&path).map(|folder| folder.join("node")))
        .find(|node| node.is_file())
        .expect("a node on PATH")
}

/// A process the test started, killed once the test is over.
#[cfg(unix)]
struct Ends(Child);

#[cfg(unix)]
impl Drop for Ends {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// `banda mcp` as a Harness runs it: the command, arguments and
/// environment a session was given. The fake agent takes a system prompt,
/// so its sessions' `banda mcp` starts as one that took Banda's facts (ADR 0165).
struct Mcp {
    child: Child,
    stdin: ChildStdin,
    stdout: BufReader<ChildStdout>,
}

impl Mcp {
    fn start(server: &Value) -> Mcp {
        assert_eq!(server["name"], "banda");
        assert_eq!(server["args"], json!(["mcp", "--prompted"]));
        let mut command = Command::new(text(&server["command"]));
        command.args(["mcp", "--prompted"]).env("BANDA_LOG", "warn");
        for variable in server["env"].as_array().unwrap() {
            command.env(text(&variable["name"]), text(&variable["value"]));
        }
        let mut child = command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let (stdin, stdout) = (child.stdin.take().unwrap(), child.stdout.take().unwrap());
        Mcp {
            child,
            stdin,
            stdout: BufReader::new(stdout),
        }
    }

    fn tell(&mut self, message: Value) {
        writeln!(self.stdin, "{message}").unwrap();
    }

    /// Sends a request and reads its answer, which must carry its ID.
    fn ask(&mut self, id: u64, method: &str, params: Value) -> Value {
        self.tell(json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params }));
        let mut line = String::new();
        self.stdout.read_line(&mut line).unwrap();
        let answer: Value = serde_json::from_str(&line).unwrap();
        assert_eq!(answer["id"], id, "{answer}");
        answer
    }

    /// What it says next by itself: a notification.
    #[cfg(unix)]
    fn hears(&mut self) -> Value {
        let mut line = String::new();
        self.stdout.read_line(&mut line).unwrap();
        serde_json::from_str(&line).unwrap()
    }

    /// Calls a tool: whether it was an error, and its text.
    fn call(&mut self, id: u64, tool: &str, arguments: Value) -> (bool, String) {
        let params = json!({ "name": tool, "arguments": arguments });
        let result = self.ask(id, "tools/call", params)["result"].clone();
        let said = text(&result["content"][0]["text"]).to_owned();
        (result["isError"].as_bool().unwrap(), said)
    }

    fn end(mut self) {
        drop(self.stdin);
        assert!(self.child.wait().unwrap().success());
    }
}
