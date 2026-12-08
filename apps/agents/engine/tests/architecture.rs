//! ACP is the first Harness adapter, not the module's language: its words
//! stop in `acp.rs` (docs/architecture.md, "Harnesses"). And Agents talk
//! through one door, `talk.rs` (ADR 0166).

use std::path::{Path, PathBuf};

/// Every file of the engine's code, with what it says.
fn code() -> Vec<(PathBuf, String)> {
    let mut found = Vec::new();
    let mut folders = vec![Path::new(env!("CARGO_MANIFEST_DIR")).join("src")];
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(&folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                folders.push(path);
                continue;
            }
            let code = std::fs::read_to_string(&path).unwrap();
            found.push((path, code));
        }
    }
    found
}

#[test]
fn only_the_acp_adapter_names_the_protocol() {
    for (path, code) in code() {
        if path.file_name().is_some_and(|name| name == "acp.rs")
            || path
                .parent()
                .is_some_and(|folder| folder.ends_with("src/acp"))
        {
            continue;
        }
        assert!(
            !code.contains("agent_client_protocol"),
            "{} names the ACP crate; only acp.rs and acp/ speak ACP",
            path.display()
        );
    }
}

/// What an Agent's ask, tell and wait, and the answer back, are made of:
/// the road to another Project, the wait a Task keeps, and the rules of
/// who may write. Only `talk.rs` puts them together, so a new way to
/// talk, as to a Task of another machine, is a branch in one place.
#[test]
fn agents_talk_through_one_door() {
    const INSIDE: [&str; 6] = [
        "elsewhere::write_to(",
        "elsewhere::watch(",
        "elsewhere::answer(",
        "waits::on_task(",
        "to_thread::may_write(",
        "to_thread::may_tell(",
    ];
    for (path, code) in code() {
        if path.file_name().is_some_and(|name| name == "talk.rs") {
            continue;
        }
        for call in INSIDE {
            assert!(
                !code.contains(call),
                "{} calls {call}..); an Agent talks through talk.rs",
                path.display()
            );
        }
    }
}
