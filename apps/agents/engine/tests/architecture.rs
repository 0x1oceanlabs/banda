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
/// what sends over the road to another Project, what starts a wait on a
/// Task, and the rules of who may write with what they read. Only
/// `talk.rs` puts them together, so a new way to talk, as to a Task of
/// another machine, is a branch in one place. Neither a call by its
/// module nor an import of the name passes.
#[test]
fn agents_talk_through_one_door() {
    const INSIDE: [(&str, &str); 7] = [
        ("elsewhere", "write_to"),
        ("elsewhere", "watch"),
        ("elsewhere", "answer"),
        ("elsewhere", "waiting"),
        ("waits", "on_task"),
        ("to_thread", "may_write"),
        ("to_thread", "may_tell"),
    ];
    let door = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/talk.rs");
    for (path, code) in code() {
        if path == door {
            continue;
        }
        let imports: Vec<&str> = code
            .split(';')
            .filter_map(|statement| statement.rsplit_once("\nuse ").map(|(_, names)| names))
            .collect();
        for (module, name) in INSIDE {
            assert!(
                !code.contains(&format!("{module}::{name}(")),
                "{} calls {module}::{name}; an Agent talks through talk.rs",
                path.display()
            );
            let named = |names: &&str| {
                names.contains(module)
                    && names
                        .split(|c: char| !c.is_alphanumeric() && c != '_')
                        .any(|word| word == name)
            };
            assert!(
                !imports.iter().any(named),
                "{} imports {module}::{name}; an Agent talks through talk.rs",
                path.display()
            );
        }
    }
}
