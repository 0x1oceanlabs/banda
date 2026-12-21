//! What every test of the `banda` program shares.
// Each test file uses some of these.
#![allow(dead_code)]

use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

/// Makes `root` its repository's top, so whether a Project in it looks
/// foreign never depends on what is in the shared temp folder (#3699).
pub fn own_top(root: &Path) {
    std::fs::create_dir_all(root.join(".git")).unwrap();
}

/// Runs git in `folder`, as a Person with a name would.
pub fn git(folder: &Path, args: &[&str]) -> String {
    let ran = Command::new("git")
        .current_dir(folder)
        .args(["-c", "user.name=Roma", "-c", "user.email=roma@banda.so"])
        .args(args)
        .env_remove("GIT_DIR")
        .output()
        .unwrap();
    assert!(ran.status.success(), "git {args:?}: {ran:?}");
    String::from_utf8(ran.stdout).unwrap()
}

/// Runs `banda` on `config` alone: no Omarchy, no system fonts, no
/// Hyprland, so a test never reads the Person's own settings.
pub fn banda(config: &Path, args: &[&str]) -> Output {
    on(config).args(args).output().expect("banda runs")
}

/// `banda` with `args` on `config` alone, as [`banda`] runs it, with its
/// state in `state`.
pub fn banda_in(config: &Path, state: &Path, args: &[&str]) -> Output {
    on(config)
        .args(args)
        .env("BANDA_STATE", state)
        .output()
        .expect("banda runs")
}

/// `banda` on `config` alone, to run as the test likes.
pub fn on(config: &Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_banda"));
    command
        .env("BANDA_CONFIG", config)
        .env("BANDA_OMARCHY", "")
        .env("XDG_CURRENT_DESKTOP", "")
        .env("BANDA_FONTCONFIG", "")
        // A key a test keeps goes in a file of its own, never in the
        // machine's keyring.
        .env("BANDA_KEYRING", "off")
        .env_remove("HYPRLAND_INSTANCE_SIGNATURE");
    // The test's own files, as their owner, wherever the tests run: in an
    // Agent's shell too, which hands `banda` a pass and names its Project.
    // With them, `banda settings set` goes to that Agent's engine and
    // changes its Person's own settings, not the test's (#2060).
    for variable in AGENTS {
        command.env_remove(variable);
    }
    command
}

/// What an Agent's shell hands `banda`: its pass, the engine that gave it,
/// and its Project by either name.
pub const AGENTS: [&str; 4] = [
    "BANDA_TOKEN",
    "BANDA_ENGINE",
    "BANDA_PROJECT",
    "BANDA_SPACE",
];

/// Builds the fake agent once, where cargo says it put it: a test's own
/// binary is no longer beside it since cargo 1.100's build directory.
pub fn fake_agent() -> PathBuf {
    static BUILT: OnceLock<PathBuf> = OnceLock::new();
    BUILT
        .get_or_init(|| {
            let built = Command::new(env!("CARGO"))
                .args([
                    "build",
                    "-q",
                    "-p",
                    "banda-fake-agent",
                    "--message-format=json-render-diagnostics",
                ])
                .output()
                .expect("cargo runs");
            let said = String::from_utf8_lossy(&built.stderr);
            assert!(built.status.success(), "the fake agent builds: {said}");
            String::from_utf8_lossy(&built.stdout)
                .lines()
                .filter_map(|line| serde_json::from_str::<Value>(line).ok())
                .filter(|message| message["target"]["name"] == "banda-fake-agent")
                .find_map(|message| message["executable"].as_str().map(PathBuf::from))
                .expect("cargo says where the fake agent is")
        })
        .clone()
}

/// Lists the fake agent as the one Harness in `config`: it writes what
/// the shell of the last session it opened is handed in `shells`, and,
/// where `mcp` names a file, the MCP servers it was given there.
pub fn fake_harness(config: &Path, shells: &Path, mcp: Option<&Path>) {
    let mut env = format!("FAKE_AGENT_SHELLS = {:?}", shells.display().to_string());
    if let Some(mcp) = mcp {
        env = format!("FAKE_AGENT_MCP = {:?}, {env}", mcp.display().to_string());
    }
    let list = format!(
        "[[harness]]\nid = \"fake\"\nname = \"Fake\"\ncommand = {:?}\nenv = {{ {env} }}\n",
        fake_agent().display().to_string(),
    );
    std::fs::create_dir_all(config).unwrap();
    std::fs::write(config.join("harnesses.toml"), list).unwrap();
}

/// What `found` finds, asked every ten milliseconds until `within` passes.
pub fn wait_for<T>(within: Duration, mut found: impl FnMut() -> Option<T>) -> Option<T> {
    let until = Instant::now() + within;
    while Instant::now() < until {
        if let Some(found) = found() {
            return Some(found);
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    None
}

/// `ssh -L 127.0.0.1:<here>:127.0.0.1:<there>`, for a test's fake `ssh`: one
/// process that listens, as the engine asks which one does, and one for
/// each connection, which ends with it.
pub const CARRIES: &str = r#"use IO::Socket::INET; use IO::Select;
my (undef, $from, undef, $to) = split /:/, $ARGV[0]; $SIG{CHLD} = "IGNORE";
my $at = IO::Socket::INET->new(LocalAddr => "127.0.0.1", LocalPort => $from,
  Listen => 9, ReuseAddr => 1) or exit 255;
my $up = getppid();
while (my $one = $at->accept) {
  next if fork; close $at; my $parent = getppid();
  my $two = IO::Socket::INET->new(PeerAddr => "127.0.0.1", PeerPort => $to) or exit;
  my $both = IO::Select->new($one, $two);
  while (getppid() == $parent) {
    for my $read ($both->can_read(0.2)) {
      sysread($read, my $got, 65536) or exit;
      syswrite($read == $one ? $two : $one, $got);
    }
  }
  exit;
}"#;
