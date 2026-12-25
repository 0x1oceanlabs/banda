//! Harnesses' CLIs that are `sh` scripts, which run by their exec bit.

use super::*;

/// A CLI in `folder` that says it is 9.9.9.
pub fn fake_cli(folder: &Path) -> PathBuf {
    let cli = folder.join("fake-cli");
    install_cli(&cli, "9.9.9");
    cli
}

pub fn install_cli(cli: &Path, version: &str) {
    install_program(cli, &format!("#!/bin/sh\necho '{version} (Fake CLI)'\n"));
}

pub fn install_program(path: &Path, script: &str) {
    use std::os::unix::fs::PermissionsExt as _;
    let next = path.with_extension("new");
    std::fs::write(&next, script).unwrap();
    std::fs::set_permissions(&next, std::fs::Permissions::from_mode(0o755)).unwrap();
    std::fs::rename(next, path).unwrap();
}

/// The fake agent as two accounts of Claude Code, `claude-a` and
/// `claude-b`, which share their sessions, and one of another Harness.
pub fn two_claude_accounts(cli: &Path) -> Agents {
    claude_accounts(cli, &["claude-a", "claude-b"])
}

/// The fake agent as accounts of Claude Code, each named by its ID, which
/// share their sessions, and one of another Harness, `other`.
pub fn claude_accounts(cli: &Path, accounts: &[&str]) -> Agents {
    claude_accounts_of(cli, accounts, None)
}

/// The same, each account of the Harness `of` when it names one, as a
/// second Claude Code account says `claude`.
pub fn claude_accounts_of(cli: &Path, accounts: &[&str], of: Option<&str>) -> Agents {
    Agents::new(Harnesses::new(claude_entries(cli, accounts, of)))
}

/// The entries [`claude_accounts_of`] lists, to change one before.
pub fn claude_entries(cli: &Path, accounts: &[&str], of: Option<&str>) -> Vec<Harness> {
    let entry = |id: &str, cli: Option<Cli>| Harness {
        id: id.into(),
        name: id.into(),
        short: None,
        command: fake_agent().display().to_string(),
        enabled: true,
        retired: None,
        login: None,
        named_at: None,
        args: Vec::new(),
        env: Default::default(),
        of: cli.as_ref().and(of).map(str::to_owned),
        cli,
        kind: Default::default(),
        person: None,
        url: None,
        mark: None,
        icon: None,
        colour: None,
        shadows: None,
        carried: None,
        record: None,
        cwd: None,
        holes: Holes::default(),
        credentials: Default::default(),
    };
    let claude = || {
        Some(Cli {
            program: cli.display().to_string(),
            variable: "CLAUDE_CODE_EXECUTABLE".to_owned(),
            minimum: None,
        })
    };
    let mut list: Vec<Harness> = (accounts.iter()).map(|id| entry(id, claude())).collect();
    list.push(entry("other", None));
    list
}

/// Two accounts of Codex, the fake agent each: `codex`, whose home is
/// `codex` under `root`, and `work`, which signs in in `work` and shadows
/// it (ADR 0078, decision 3).
pub fn two_codex_accounts(root: &Path, cli: &Path) -> Agents {
    let entry = |id: &str, of: Option<&str>, home: &str| Harness {
        id: id.into(),
        name: id.into(),
        cli: Some(Cli {
            program: cli.display().to_string(),
            variable: "CODEX_PATH".to_owned(),
            minimum: None,
        }),
        of: of.map(Into::into),
        shadows: of.map(|_| root.join("codex")),
        // A test's two processes can open the same fake journal.
        ..fake_with(&[
            ("CODEX_HOME", root.join(home).to_str().unwrap()),
            (
                "FAKE_AGENT_SESSIONS",
                cli.with_extension("sessions").to_str().unwrap(),
            ),
        ])
    };
    Agents::new(Harnesses::new(vec![
        entry("codex", None, "codex"),
        entry("work", Some("codex"), "work"),
    ]))
}
