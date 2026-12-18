//! The link names no word of the contract (ADR 0202, decisions 4 and 9):
//! no message's `type` and no method. It carries frames as text, and what
//! they say is the client's, written once in `sdk/contract`.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// What stands between quotes on each line of `code`.
fn quoted(code: &str) -> impl Iterator<Item = &str> {
    code.lines()
        .flat_map(|line| line.split('"').skip(1).step_by(2))
}

/// The `type` each message of the door and of a session is told by, from
/// the types generated for the contract.
fn messages() -> BTreeSet<String> {
    let generated = repository().join("sdk/contract/src/generated");
    let mut found = BTreeSet::new();
    for frame in ["ClientFrame", "DeviceFrame", "DoorFrame", "EngineFrame"] {
        let text = std::fs::read_to_string(generated.join(format!("{frame}.ts"))).unwrap();
        let mut rest = text.as_str();
        while let Some(at) = rest.find("\"type\": \"") {
            rest = &rest[at + 9..];
            found.insert(rest[..rest.find('"').unwrap()].to_owned());
        }
    }
    assert!(
        found.len() > 10,
        "the contract's messages are read: {found:?}"
    );
    found
}

/// Whether `text` reads as a method of the contract: `module.verb`, in
/// small letters.
fn method(text: &str) -> bool {
    let word =
        |part: &str| !part.is_empty() && part.chars().all(|c| c.is_ascii_lowercase() || c == '_');
    text.split_once('.')
        .is_some_and(|(module, verb)| word(module) && verb.split('.').all(word))
}

#[test]
fn the_link_names_no_message_and_no_method_of_the_contract() {
    let messages = messages();
    // The link's sources, and those of the glue that exports it.
    let files = ["platform/link/src", "platform/link/ffi/src"]
        .into_iter()
        .flat_map(|src| std::fs::read_dir(repository().join(src)).unwrap());
    let mut read = 0;
    for file in files {
        let path = file.unwrap().path();
        // Its tests say frames of their own making to a door of their own.
        if path.file_name().unwrap() == "tests.rs" {
            continue;
        }
        let code = std::fs::read_to_string(&path).unwrap();
        for text in quoted(&code) {
            assert!(
                !messages.contains(text),
                "{} names the message {text:?}",
                path.display()
            );
            assert!(
                !method(text),
                "{} names the method {text:?}",
                path.display()
            );
        }
        read += 1;
    }
    assert!(read >= 4, "the link's sources are read");
}

#[test]
fn the_check_sees_a_message_and_a_method() {
    assert!(messages().contains("challenge"));
    assert!(method("agents.send") && method("workspaces.tasks.list"));
    assert!(!method("not base64url") && !method("0.1") && !method("local:"));
    let said: Vec<&str> = quoted("let a = \"hello\"; f(\"x.y\")").collect();
    assert_eq!(said, ["hello", "x.y"]);
}

/// The link is a leaf: the network module's engine crate reads the dial's
/// settings from it, and it takes no crate of Banda's (ADR 0202, decision
/// 9). The other direction would put the engine in a phone's build.
#[test]
fn the_link_takes_no_crate_of_bandas() {
    let manifest = std::fs::read_to_string(repository().join("platform/link/Cargo.toml")).unwrap();
    for line in manifest.lines().filter(|line| !line.starts_with('#')) {
        assert!(
            !line.starts_with("banda") && !line.contains("path ="),
            "platform/link/Cargo.toml takes a crate of the repository's: {line}"
        );
    }
}
