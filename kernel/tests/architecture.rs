//! The kernel and the modules stay apart (ADR 0001, decision 3), and the
//! platform's Rust and each App's name an App no more than they do today
//! (ADR 0062). Which crate depends on which is the engine's to hold
//! (`engine/src/apps.rs`).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

fn sources(dir: &Path, found: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries {
        let path = entry.unwrap().path();
        // pnpm's packages hold no Rust of Banda's, and are most of the
        // tree; what cargo builds is no source.
        if path.ends_with("node_modules") || path == repository().join("target") {
            continue;
        }
        if path.is_dir() {
            sources(&path, found);
        } else if path.extension().is_some_and(|e| e == "rs") {
            found.push(path);
        }
    }
}

fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

/// Each module's folder, with its `app.toml`: an App's under `apps/`,
/// the platform's under `platform/` (ADR 0062, decision 11). Finding none
/// fails, so a manifest renamed cannot leave these tests checking nothing.
fn modules() -> Vec<PathBuf> {
    let found: Vec<PathBuf> = ["apps", "platform"]
        .iter()
        .filter_map(|bucket| std::fs::read_dir(repository().join(bucket)).ok())
        .flatten()
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|path| path.join("app.toml").exists())
        .collect();
    assert!(
        !found.is_empty(),
        "no folder of apps/ or platform/ has an app.toml"
    );
    found
}

/// Where the kernel's source holds a module's name and means something
/// else, by file and what it holds, each with its reason.
const NOT_THE_MODULE: [(&str, &str); 1] = [
    // A monorepo's own `apps/` folder, where a Project's sign is looked
    // for (ADR 0070): no App of Banda's.
    ("sign.rs", "\"apps\""),
];

/// Every module's folder is a name the kernel's source must not contain:
/// the kernel reaches modules only through the Module trait.
#[test]
fn the_kernel_names_no_module() {
    let mut files = Vec::new();
    // `base` is the kernel's too: its words that run without it.
    for part in ["src", "base/src"] {
        sources(
            &Path::new(env!("CARGO_MANIFEST_DIR")).join(part),
            &mut files,
        );
    }
    for file in files {
        let code = std::fs::read_to_string(&file).unwrap();
        for folder in modules() {
            let module = folder.file_name().unwrap().to_string_lossy();
            for needle in [
                format!("\"{module}\""),
                format!("\"{module}."),
                format!("{module}_"),
            ] {
                let name = file.file_name().unwrap().to_string_lossy();
                if NOT_THE_MODULE.contains(&(&*name, &*needle)) {
                    continue;
                }
                assert!(
                    !code.contains(&needle),
                    "{} names the module {module}",
                    file.display()
                );
            }
        }
    }
}

/// A module writes its own tables only: the event log, the receipts and the
/// outbox are the kernel's, reached through `Tx::emit` and `Tx::enqueue`.
/// The kernel's authorizer holds a module's SQL to that as it runs
/// (`kernel/src/tables.rs`); this keeps a module's Rust from naming them
/// too, as in SQL it would run on a connection of its own.
#[test]
fn no_module_touches_the_kernels_tables() {
    // The Tiling's model is the workspaces module's code in a crate of its
    // own, with no `app.toml`.
    let model = repository().join("platform/tiling");
    for folder in modules().into_iter().chain([model]) {
        let mut files = Vec::new();
        sources(&folder, &mut files);
        for file in files {
            let code = std::fs::read_to_string(&file).unwrap();
            assert!(
                !code.contains("kernel_"),
                "{} reaches into the kernel's tables",
                file.display()
            );
        }
    }
}

/// Each App's folder in `apps/`, whose name is the App's id.
fn apps() -> Vec<PathBuf> {
    modules()
        .into_iter()
        .filter(|folder| folder.parent().is_some_and(|p| p.ends_with("apps")))
        .collect()
}

/// Every folder of `platform/`: a part with no `app.toml`, as `settings`
/// and `theme`, is the platform's too.
fn platform() -> Vec<PathBuf> {
    let found: Vec<PathBuf> = std::fs::read_dir(repository().join("platform"))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.is_dir())
        .collect();
    assert!(!found.is_empty(), "platform/ has no folder");
    found
}

fn id(folder: &Path) -> String {
    folder.file_name().unwrap().to_string_lossy().into_owned()
}

/// A path from the repository's root, with `/` on every system.
fn named(path: &Path) -> String {
    let path = path.strip_prefix(repository()).unwrap();
    path.to_string_lossy().replace('\\', "/")
}

/// The lines of a file's code: comment lines are left out, and all from
/// the file's first `#[cfg(test)]`, as the tests of a file end it.
fn code_of(code: &str) -> impl Iterator<Item = &str> {
    code.lines()
        .take_while(|line| !(line.contains("#[cfg(") && line.contains("test")))
        .filter(|line| !line.trim_start().starts_with("//"))
}

/// How often `code` names `app`: its id as a string of its own (`"git"`),
/// the start of a method's, a fact's, a Pane kind's or a settings file's
/// name (`"git.diff"`), its crate (`banda_git::`) and its folder
/// (`apps/git/`). Comment lines are left out, and all from the file's
/// first `#[cfg(test)]`, as the tests of a file end it.
///
/// It reads names as written, so it would count a word that only looks
/// like an App's: `but` holds those of this file, which are not counted.
fn names(code: &str, app: &str, but: &[&str]) -> usize {
    let needles = [
        format!("\"{app}\""),
        format!("\"{app}."),
        format!("banda_{app}::"),
        format!("apps/{app}/"),
    ]
    .into_iter()
    .filter(|needle| !but.contains(&needle.as_str()))
    .collect::<Vec<_>>();
    code_of(code)
        .map(|line| {
            needles
                .iter()
                .map(|needle| line.matches(needle.as_str()).count())
                .sum::<usize>()
        })
        .sum()
}

/// Each file of `folders`, but those of a `tests/`, where `count` finds
/// something, with how often.
fn counted(
    folders: &[PathBuf],
    count: impl Fn(&str, &Path, &str) -> usize,
) -> BTreeMap<String, usize> {
    let mut found = BTreeMap::new();
    for folder in folders {
        let mut files = Vec::new();
        sources(folder, &mut files);
        for file in files {
            let name = named(&file);
            if name.contains("/tests/") {
                continue;
            }
            let code = std::fs::read_to_string(&file).unwrap();
            let count = count(&name, folder, &code);
            if count > 0 {
                found.insert(name, count);
            }
        }
    }
    found
}

/// Each file of `folders`, but those of a `tests/`, that names an App
/// other than its folder's own, with how often.
fn naming(folders: &[PathBuf]) -> BTreeMap<String, usize> {
    let apps: Vec<String> = apps().iter().map(|app| id(app)).collect();
    counted(folders, |name, folder, code| {
        let but: Vec<&str> = NOT_AN_APP
            .iter()
            .filter(|(at, _)| *at == name)
            .map(|(_, needle)| *needle)
            .collect();
        apps.iter()
            .filter(|app| **app != id(folder))
            .map(|app| names(code, app, &but))
            .sum()
    })
}

/// A list that only falls: a file that names one more takes it through
/// the registry, a fact or an intent instead; one that names fewer lowers
/// its count, and one that names none leaves.
fn falls(found: BTreeMap<String, usize>, list: &[(&str, usize)], what: &str) {
    let list: BTreeMap<String, usize> = list
        .iter()
        .map(|(file, count)| ((*file).to_owned(), *count))
        .collect();
    assert_eq!(found, list, "{what}, and what the list holds");
}

/// Where the platform's or an App's Rust holds an App's name and means
/// something else, by file and what it holds, each with its reason.
const NOT_AN_APP: [(&str, &str); 5] = [
    // The program git.
    ("platform/git-cli/src/lib.rs", "\"git\""),
    // The theme's group of tokens for a terminal's colours.
    ("platform/theme/src/tokens.rs", "\"terminal\""),
    // A folder named files, in the agents module's own data.
    ("apps/agents/engine/src/kept.rs", "\"files\""),
    // browser.toml's own table for Agents, and its sites; and the key of
    // a tab that names the Project whose Agents opened it.
    ("apps/browser/engine/src/lib.rs", "\"agents\""),
    ("apps/browser/engine/src/settings.rs", "\"agents."),
];

/// Where the platform's Rust still names an App, and how often.
// list: kernel-platform-app-names
const PLATFORM_NAMES: &[(&str, usize)] = &[
    // Two widgets of the Bar by their ids.
    ("platform/look/engine/src/settings.rs", 2),
    // agents.toml, for the account a new Thread starts with.
    ("platform/settings/engine/src/accounts.rs", 6),
    // A Thread's Pane kind, for the words an Agent's Pane never keeps.
    ("platform/workspaces/engine/src/lib.rs", 1),
    // The old agents.diff made git.diff.
    ("platform/tiling/src/model.rs", 2),
];

#[test]
fn the_platform_names_an_app_no_more_than_the_list_holds() {
    falls(naming(&platform()), PLATFORM_NAMES, "what names an App");
}

/// No App's Rust names another App: what one hears of another, its
/// `app.toml` declares (`[needs.listens]`), and the kernel refuses a
/// listener it does not (`kernel/src/listens.rs`).
#[test]
fn no_app_names_another() {
    falls(naming(&apps()), &[], "what names an App");
}

#[test]
fn the_count_sees_each_way_code_names_an_app_and_no_comment_nor_test() {
    assert_eq!(names(r#"hear("git", "git.acted")"#, "git", &[]), 2);
    assert_eq!(names("use banda_git::status;", "git", &[]), 1);
    assert_eq!(
        names(r#"include_str!("../apps/git/window.json")"#, "git", &[]),
        1
    );
    assert_eq!(names(r#"let digit = "gitlab";"#, "git", &[]), 0);
    let but = ["\"git\""];
    assert_eq!(names(r#"hear("git", "git.acted")"#, "git", &but), 1);
    assert_eq!(
        names("// \"git\"\n#[cfg(test)]\nlet a = \"git\";", "git", &[]),
        0
    );
}

/// Where Rust outside `kernel/src/access.rs` asks who the machine's owner
/// is, `owner()`, by file and how often (ADR 0179, decision 20): who may
/// do what is asked of the members (`access::Members`), and a Person is
/// compared with the owner nowhere else. A list that only falls. The
/// owner a part was handed as it was built (the API's secret, the
/// network's log, the engine's reach) is no call, and is P3-9's.
const OWNER_ASKED: &[(&str, usize)] = &[
    // The doors to the owner the members hold, for those below:
    // `Kernel::owner`, `Project::owner` and `ModuleProject::owner`.
    ("kernel/src/kernel.rs", 1),
    ("kernel/src/project.rs", 2),
    // The machine mints its owner as it first starts (P3-9).
    ("engine/src/serve.rs", 1),
    // Banda's own work, signed as the owner, until it is a principal of
    // its own (P3-3).
    ("kernel/src/projects.rs", 2),
    ("apps/agents/engine/src/effects.rs", 1),
    ("apps/agents/engine/src/lib.rs", 1),
    ("apps/pulls/engine/src/reader.rs", 1),
    ("platform/harnesses/engine/src/limits.rs", 1),
    ("platform/harnesses/engine/src/accounts/mod.rs", 1),
    ("platform/harnesses/engine/src/usage/store.rs", 2),
    ("platform/problems/engine/src/lib.rs", 1),
];

#[test]
fn no_person_is_compared_with_the_owner_but_in_access() {
    let found = counted(&[repository()], |name, _, code| match name {
        "kernel/src/access.rs" => 0,
        _ => code_of(code)
            .map(|line| line.matches(".owner()").count())
            .sum(),
    });
    let what = "who asks for the owner (ask `access::Members` instead)";
    falls(found, OWNER_ASKED, what);
}

/// Whether `value`, a part of a Cargo.toml, names an iroh crate: as a
/// dependency's key, or as the `package` a dependency of another name
/// takes, in whichever table of dependencies it is.
fn names_iroh(value: &toml::Value) -> bool {
    let iroh = |name: &str| name == "iroh" || name.starts_with("iroh-");
    match value {
        toml::Value::Table(table) => table.iter().any(|(key, value)| {
            iroh(key) || (key == "package" && value.as_str().is_some_and(iroh)) || names_iroh(value)
        }),
        _ => false,
    }
}

/// Only the network module's engine crate depends on iroh (ADR 0177,
/// decision 2): it holds the host key, and the door's other pipes come
/// from it through the kernel's port, which names no transport.
#[test]
fn only_the_network_module_names_iroh() {
    let root: toml::Table = std::fs::read_to_string(repository().join("Cargo.toml"))
        .unwrap()
        .parse()
        .unwrap();
    let members = root["workspace"]["members"].as_array().unwrap();
    assert!(!members.is_empty(), "the workspace lists its crates");
    let naming: Vec<&str> = members
        .iter()
        .map(|member| member.as_str().unwrap())
        .filter(|member| {
            let manifest = repository().join(member).join("Cargo.toml");
            let manifest: toml::Table = std::fs::read_to_string(manifest).unwrap().parse().unwrap();
            names_iroh(&toml::Value::Table(manifest))
        })
        .collect();
    assert_eq!(naming, ["platform/network/engine"]);
}
