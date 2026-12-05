//! The goldens of App API 1 (ADR 0147, decision 1): the Apps in
//! `tests/folders/` are what an App written to `api = 1` is, and they
//! install and answer as they are. Within `api = 1` Banda only adds, so
//! none of them ever has to change for a test to pass.
//!
//! This check names each folder with a digest of its files. A folder
//! that differs from its line fails here, and so does one with no line.

use sha2::{Digest, Sha256};
use std::fmt::Write as _;
use std::path::Path;

/// Each golden, with the digest of its files as API 1 was frozen, or as
/// it last gained something.
///
/// A line here is changed only with its folder, and its PR says which it
/// is: the folder gained what API 1 gained (a new key, node or kind,
/// shown), or Banda changed so that the folder had to, which is a break
/// of API 1 and Roma's call first.
const GOLDENS: [(&str, &str); 4] = [
    (
        "clients",
        "2d126625d41f740cfd578c9eeee958f6148c5ad9ba66d15e156344129f5c08ac",
    ),
    (
        "deals",
        "7ef4bc761452af839e9acce38cc5198a1f26dd1aa9a7c00bc2ed398e4cfda05b",
    ),
    (
        "echo",
        "f98c5f3eb468b96c5846c528c9681fc78b9a92a0a8083a95abc8e6dd36e2a9ee",
    ),
    (
        "trouble",
        "4551555b9263281dc03e3e7a33596086a199e428888c3d0fd75b58a2a955db8c",
    ),
];

/// The files beneath `folder`, by their path from it with `/` between,
/// in order.
fn files(folder: &Path, under: &str, found: &mut Vec<String>) {
    let mut names: Vec<String> = std::fs::read_dir(folder.join(under))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    for name in names {
        let path = match under {
            "" => name,
            under => format!("{under}/{name}"),
        };
        if folder.join(&path).is_dir() {
            files(folder, &path, found);
        } else {
            found.push(path);
        }
    }
}

/// The digest of an App's folder: each file's path and what it holds.
fn digest(folder: &Path) -> String {
    let mut found = Vec::new();
    files(folder, "", &mut found);
    let mut all = Sha256::new();
    for file in found {
        let holds = std::fs::read(folder.join(&file)).unwrap();
        all.update(file.as_bytes());
        all.update([0]);
        all.update((holds.len() as u64).to_be_bytes());
        all.update(&holds);
    }
    all.finalize().iter().fold(String::new(), |mut hex, byte| {
        write!(hex, "{byte:02x}").unwrap();
        hex
    })
}

#[test]
fn the_tests_folders_are_as_app_api_1_froze_them() {
    let folders = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/folders");
    let mut there: Vec<String> = std::fs::read_dir(&folders)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    there.sort();
    let named: Vec<&str> = GOLDENS.iter().map(|(name, _)| *name).collect();
    assert_eq!(
        there, named,
        "tests/folders holds the goldens of App API 1, each named in GOLDENS."
    );
    for (name, frozen) in GOLDENS {
        let now = digest(&folders.join(name));
        assert_eq!(
            now, frozen,
            "tests/folders/{name} is not as App API 1 froze it. If Banda changed so that this App had to, that is a break of API 1 (ADR 0147, decision 1): stop, it is Roma's call. If the App only gained what the API gained, write its digest in GOLDENS and say so in the PR."
        );
    }
}
