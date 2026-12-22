//! The network module's internal borders (#3191): each file in `src/`
//! belongs to one bounded context (`core`, `membership`, `reach`,
//! `provision`, or `push`), and cross-context references stay within a
//! list that only falls.

#[path = "../../../../kernel/tests/cut/mod.rs"]
mod cut;

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// Every Rust file under `src/`, with its source text.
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
            if path.extension().is_some_and(|ext| ext == "rs") {
                let code = std::fs::read_to_string(&path).unwrap();
                found.push((path, code));
            }
        }
    }
    found
}

/// The module's bounded contexts: every top-level module of `src/` sits in
/// one. `core` holds shared primitives and the crate facade; files moving
/// into it would hide cross-context edges, so its list only falls.
const CONTEXTS: &[(&str, &[&str])] = &[
    (
        "core",
        // list: network-core-files
        &[
            "lib",     // crate facade, Paired, NetworkModule, methods!
            "host",    // host key and machine identity file
            "files",   // atomic JSON read/write/set-aside
            "address", // door URL normalization
            "keys",    // public key formatting and checks
            "printed", // fingerprint formatting
            "shown",   // network.shown read model
            "mine",    // this machine's own record helpers
            "went",    // removed / id_changed facts
        ],
    ),
    (
        "membership",
        &[
            "log", "guests", "pairing", "invited", "front", "meeting", "quiet", "sealed", "handed",
            "joining", "vouching", "waiting",
        ],
    ),
    (
        "reach",
        &[
            "pipe", "road", "vouched", "relayed", "dialled", "going", "reaches", "ssh", "listens",
            "served", "nearby", "carry", "holding",
        ],
    ),
    ("provision", &["bringing", "by_row", "trying"]),
    ("push", &["push"]),
];

/// Cross-context module edges, `core` left out: `(from_module, to_module)`
/// where the two modules sit in different contexts. Each entry is an
/// existing coupling; a new one asks for Roma's word, and one removed must
/// leave this list so it only falls.
// list: network-context-edges
const EDGES: &[(&str, &str)] = &[
    // membership -> reach
    ("handed", "going"),    // handed doors read going::PublicKey
    ("invited", "dialled"), // relay-opened invitations register with dialled
    ("invited", "going"),   // invitations carry and inspect reach addresses
    ("invited", "relayed"), // relay-opened invitations cross relayed
    ("invited", "ssh"),     // invitations check SSH road state
    ("invited", "vouched"), // invitations vouch keys at the relay
    ("joining", "dialled"), // network.unite talks to the peer through dialled
    ("joining", "going"),   // network.unite uses reach attempts and addresses
    ("joining", "holding"), // network.unite reuses the window's active hold
    // provision -> reach
    ("bringing", "dialled"), // remote bring-up dials the started door
    ("bringing", "going"),   // remote bring-up probes reach and hello
    ("bringing", "holding"), // remote bring-up reads and updates held rows
    ("bringing", "ssh"),     // remote bring-up installs and starts over SSH
    ("by_row", "going"),     // per-row state reads reach attempts and hello
    ("by_row", "holding"),   // per-row state updates the active hold
    ("by_row", "ssh"),       // per-row state drives SSH lines and signing
    ("trying", "ssh"),       // SSH probing speaks the SSH transport
    // reach -> membership
    ("carry", "quiet"),    // carries the Person's Quiet to team doors
    ("holding", "handed"), // hold reads handed row state
    ("vouched", "log"),    // vouched normalizes the relay URL via log::relay_said
    // reach -> provision
    ("holding", "by_row"), // hold coordinates per-row SSH/bring-up state
];

fn context_of(module: &str) -> Option<&'static str> {
    CONTEXTS
        .iter()
        .find(|(_, modules)| modules.contains(&module))
        .map(|(context, _)| *context)
}

fn known_module(name: &str) -> bool {
    name != "lib" && context_of(name).is_some()
}

/// Top-level module of `path` under `src/`, plus its nesting depth
/// (`0` for `src/foo.rs`, `1` for `src/foo/bar.rs`).
fn top_module(src: &Path, path: &Path) -> (String, usize) {
    let rel = path.strip_prefix(src).unwrap().with_extension("");
    let rel = rel.to_string_lossy().replace('\\', "/");
    let depth = rel.matches('/').count();
    let top = rel.split('/').next().unwrap().to_owned();
    (top, depth)
}

/// Top-level modules of this crate referenced by `code` (without tests,
/// comments, or strings). Catches `crate::…`, `super::…` (at depth 0, or
/// `super::super::…` at depth 1), and bare `<module>::` paths brought into
/// scope via `use super::*;`.
fn referenced(code: &str, depth: usize) -> BTreeSet<String> {
    let plain = cut::plain(code).join("\n");
    let mut found = BTreeSet::new();

    fn collect_group(text: &str, out: &mut BTreeSet<String>) -> usize {
        let mut at = text.len() - text.trim_start().len();
        if text[at..].starts_with('{') {
            at += 1;
            loop {
                at += collect_group(&text[at..], out);
                let rest = text[at..].trim_start();
                at = text.len() - rest.len();
                match rest.chars().next() {
                    Some(',') => at += 1,
                    Some('}') => return at + 1,
                    _ => return at,
                }
            }
        }
        let word = text[at..]
            .find(|c: char| !(c.is_alphanumeric() || c == '_'))
            .unwrap_or(text.len() - at);
        if word > 0 {
            let ident = &text[at..at + word];
            if known_module(ident) {
                out.insert(ident.to_owned());
            }
            at += word;
        }
        // Skip any remaining path tail (`::foo::bar`, `::{…}`, or `as alias`).
        loop {
            let rest = text[at..].trim_start();
            at = text.len() - rest.len();
            if let Some(after) = rest.strip_prefix("::") {
                at = text.len() - after.len();
                let rest = text[at..].trim_start();
                at = text.len() - rest.len();
                if rest.starts_with('{') {
                    let mut nested = 0usize;
                    for (off, ch) in rest.char_indices() {
                        match ch {
                            '{' => nested += 1,
                            '}' => {
                                nested -= 1;
                                if nested == 0 {
                                    at += off + 1;
                                    break;
                                }
                            }
                            _ => {}
                        }
                    }
                } else {
                    let w = rest
                        .find(|c: char| !(c.is_alphanumeric() || c == '_' || c == '*'))
                        .unwrap_or(rest.len());
                    at += w;
                }
            } else if let Some(after) = rest
                .strip_prefix("as")
                .filter(|r| r.starts_with(char::is_whitespace))
            {
                at = text.len() - after.len();
                let rest = text[at..].trim_start();
                at = text.len() - rest.len();
                let w = rest
                    .find(|c: char| !(c.is_alphanumeric() || c == '_'))
                    .unwrap_or(rest.len());
                at += w;
            } else {
                return at;
            }
        }
    }

    let bytes = plain.as_bytes();
    let ident_before = |at: usize| {
        at > 0 && {
            let b = bytes[at - 1];
            b.is_ascii_alphanumeric() || b == b'_' || b == b':' || b == b'.'
        }
    };

    // 1. `crate::…` anywhere, and `super::…` chains reaching the crate root.
    let prefixes = ["crate::".to_owned(), "super::".repeat(depth + 1)];
    for prefix in &prefixes {
        for (at, _) in plain.match_indices(prefix.as_str()) {
            if ident_before(at) {
                continue;
            }
            collect_group(&plain[at + prefix.len()..], &mut found);
        }
    }

    // 2. Bare `<module>::` (covers files using `use super::*;`).
    for (at, _) in plain.match_indices("::") {
        let mut start = at;
        while start > 0 {
            let b = bytes[start - 1];
            if b.is_ascii_alphanumeric() || b == b'_' {
                start -= 1;
            } else {
                break;
            }
        }
        if start == at || ident_before(start) {
            continue;
        }
        let ident = &plain[start..at];
        if known_module(ident) {
            found.insert(ident.to_owned());
        }
    }

    found
}

/// Every file in `src/` sits in one of `CONTEXTS`, every listed module
/// exists, and cross-context module references match `EDGES` exactly: new
/// couplings fail, and removed couplings must leave `EDGES` so it only
/// falls.
#[test]
fn the_contexts_reach_each_other_only_as_listed() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut seen_modules: BTreeSet<String> = BTreeSet::new();
    let mut found: BTreeSet<(String, String)> = BTreeSet::new();

    for (path, code) in code() {
        let (from_mod, depth) = top_module(&src, &path);
        let Some(from_ctx) = context_of(&from_mod) else {
            panic!("{from_mod} is in no context of CONTEXTS: put it in one");
        };
        seen_modules.insert(from_mod.clone());
        if from_ctx == "core" {
            continue;
        }
        for to_mod in referenced(&code, depth) {
            if to_mod == from_mod {
                continue;
            }
            let Some(to_ctx) = context_of(&to_mod) else {
                continue;
            };
            if to_ctx != "core" && from_ctx != to_ctx {
                found.insert((from_mod.clone(), to_mod));
            }
        }
    }

    let declared: BTreeSet<String> = CONTEXTS
        .iter()
        .flat_map(|(_, modules)| modules.iter().map(|m| (*m).to_owned()))
        .collect();
    let stale: Vec<_> = declared.difference(&seen_modules).collect();
    assert!(
        stale.is_empty(),
        "these modules are gone from src/: take them out of CONTEXTS: {stale:?}"
    );

    let listed: BTreeSet<(String, String)> = EDGES
        .iter()
        .map(|(a, b)| ((*a).to_owned(), (*b).to_owned()))
        .collect();
    let new: Vec<_> = found.difference(&listed).collect();
    assert!(
        new.is_empty(),
        "network contexts reach each other anew: {new:?}; keep contexts apart or ask Roma"
    );
    let gone: Vec<_> = listed.difference(&found).collect();
    assert!(
        gone.is_empty(),
        "these network context edges are gone: take them out of EDGES, which only falls: {gone:?}"
    );
}

/// The signed network log (`log.rs`) is pure membership state: it names no
/// other module of this crate. Web Push (`push.rs`) stays isolated from
/// `membership`, `reach`, and `provision`.
#[test]
fn the_network_log_and_push_depend_on_no_other_context() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");

    let log_code = std::fs::read_to_string(src.join("log.rs")).unwrap();
    let mut log_refs = referenced(&log_code, 0);
    log_refs.remove("log");
    assert!(
        log_refs.is_empty(),
        "log.rs names other network modules ({log_refs:?}): keep the signed log pure"
    );

    let push_code = std::fs::read_to_string(src.join("push.rs")).unwrap();
    let push_non_core: BTreeSet<_> = referenced(&push_code, 0)
        .into_iter()
        .filter(|m| m != "push" && context_of(m) != Some("core"))
        .collect();
    assert!(
        push_non_core.is_empty(),
        "push.rs reaches other contexts ({push_non_core:?}): keep push isolated"
    );
}

#[test]
fn referenced_catches_crate_super_and_bare_paths_without_tests_or_strings() {
    let sample = r#"
        use crate::{going::At, log, relayed::{ALPN, piped}};
        use super::ssh as transport;
        fn f() {
            let _ = dialled::Seed;
            let _ = banda_kernel::push::ignored;
            let _ = "vouched::in_string";
            // trying::in_comment
        }
        #[cfg(test)]
        mod tests {
            use crate::bringing::Not;
        }
    "#;
    let found = referenced(sample, 0);
    let expected: BTreeSet<String> = ["going", "log", "relayed", "ssh", "dialled"]
        .into_iter()
        .map(str::to_owned)
        .collect();
    assert_eq!(found, expected);

    let nested = r#"
        use super::super::quiet;
        fn g() {
            let _ = log::FILE;
        }
    "#;
    let nested_found = referenced(nested, 1);
    let nested_expected: BTreeSet<String> =
        ["quiet", "log"].into_iter().map(str::to_owned).collect();
    assert_eq!(nested_found, nested_expected);
}
