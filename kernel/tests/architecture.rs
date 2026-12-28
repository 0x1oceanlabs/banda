//! The kernel and the modules stay apart (ADR 0001, decision 3), and the
//! platform's Rust and each App's name an App no more than they do today
//! (ADR 0062). Which crate depends on which is the engine's to hold
//! (`engine/src/apps.rs`).

mod cut;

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
/// The kernel's Rust, by folder from the repository's root: its own, its
/// words that run without it (`base`), and the system layer under it.
const KERNEL_SOURCES: [&str; 3] = ["kernel/src", "kernel/base/src", "kernel/system/src"];

#[test]
fn the_kernel_names_no_module() {
    let mut files = Vec::new();
    for folder in KERNEL_SOURCES {
        sources(&repository().join(folder), &mut files);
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

/// The words of the product, plural too: what the kernel would know of the
/// work its Apps do, where it gives mechanisms and no rule of the product
/// (ADR 0189, decision 7).
const PRODUCT_WORDS: [&str; 18] = [
    "thread",
    "threads",
    "task",
    "tasks",
    "turn",
    "turns",
    "harness",
    "harnesses",
    "copy",
    "copies",
    "pane",
    "panes",
    "browser",
    "browsers",
    "terminal",
    "terminals",
    "claude",
    "codex",
];

/// What Rust and the kernel's libraries call so, which names no part of
/// Banda.
const NOT_THE_PRODUCT: [&str; 11] = [
    "std::thread",
    "thread_local!",
    // A `JoinHandle`'s.
    ".thread()",
    // A step of the Windows process wrapper's start, as it names it.
    "resume_threads",
    "tokio::task",
    // Rust's own, for a byte stream polled by hand.
    "std::task",
    "fs::copy",
    // The trait, as a bound.
    ": Copy",
    "+ Copy",
    "Copy +",
    // sysinfo's, for a process's threads.
    "without_tasks",
];

/// How often `code` says a word of the product as it runs: each part of
/// a name (`ProjectCopy`, `in_thread`, `PANE_VARIABLE`) and each word of
/// a string, not a comment's, nor a `#[derive(…)]`'s `Copy`.
fn product_words(code: &str) -> usize {
    let mut whole = cut::spoken(code).join("\n");
    while let Some(at) = whole.find("#[derive(") {
        let end = whole[at..]
            .find(")]")
            .map_or(whole.len(), |end| at + end + 2);
        whole.replace_range(at..end, " ");
    }
    for name in NOT_THE_PRODUCT {
        whole = whole.replace(name, " ");
    }
    (whole.split(|c: char| !c.is_alphanumeric()))
        .flat_map(parts)
        .filter(|part| PRODUCT_WORDS.contains(&part.to_lowercase().as_str()))
        .count()
}

/// The words of a name in camel case: `ProjectCopy` is `Project` and
/// `Copy`, `HTTPServer` `HTTP` and `Server`.
fn parts(name: &str) -> Vec<String> {
    let chars: Vec<char> = name.chars().collect();
    let mut parts = Vec::new();
    let mut start = 0;
    for at in 1..chars.len() {
        let (before, here) = (chars[at - 1], chars[at]);
        let next_lower = chars.get(at + 1).is_some_and(|c| c.is_lowercase());
        let starts = here.is_uppercase()
            && (!before.is_uppercase() || next_lower)
            && before.is_alphanumeric();
        if starts {
            parts.push(chars[start..at].iter().collect());
            start = at;
        }
    }
    parts.push(chars[start..].iter().collect());
    parts
}

/// Where the kernel's code says a word of the product, by file and how
/// often. A list that only falls: a word leaves as its rule leaves the
/// kernel for the module that owns it (ADR 0189, decision 8).
// list: kernel-product-words
const PRODUCT_WORDS_SAID: &[(&str, usize)] = &[
    // The Thread and the Copy a caller acts in, and a Harness's and a
    // Task's caller.
    ("kernel/src/access.rs", 12),
    // The Copy a call and a stream act in; and a subscription's tokio
    // task, no Task.
    ("kernel/src/api.rs", 14),
    // A Project's Copies, carried in its file and placed where it lands
    // (ADR 0184, decision 2).
    ("kernel/src/backup.rs", 43),
    // A Task's Copy (ADR 0145): made, named and found, and laid from a
    // Project's file (ADR 0184, decision 2).
    ("kernel/src/copies.rs", 24),
    // A Task a machine brings, in a refusal.
    ("kernel/src/devices.rs", 1),
    // Whose a process is: a Harness's, its probe's or a terminal's.
    ("kernel/src/environment.rs", 14),
    // A Harness's own folders, which a box keeps foreign.
    ("kernel/src/foreign.rs", 2),
    // A Project kept on two machines, in a refusal: "keep one copy", no
    // Copy.
    ("kernel/src/handed.rs", 1),
    // The terminals a machine keeps running.
    ("kernel/src/hands.rs", 7),
    // A file's copy, made beneath a folder: no Task's Copy.
    ("kernel/system/src/host.rs", 1),
    ("kernel/system/src/host/beneath.rs", 17),
    // The Copies a Project keeps, and the Thread a pass acts for.
    ("kernel/src/kernel.rs", 13),
    // A Pane's variable, a Copy's names and a terminal, at the crate's
    // door.
    ("kernel/src/lib.rs", 12),
    // The Thread and the Copy a module's call comes from.
    ("kernel/src/module.rs", 10),
    // The Thread and the Copy a pass is for.
    ("kernel/src/passes.rs", 24),
    // A Project's Copies: made, kept, landed from its file, removed and
    // their work counted; and the Thread that starts in one.
    ("kernel/src/project.rs", 117),
    // A Project's Copies and a Task in No Project, in its refusals; a Pane
    // in another Project's.
    ("kernel/src/projects.rs", 53),
    // A terminal kept running.
    ("kernel/src/pty.rs", 3),
    // The Copy and the Thread a call is routed in, and a Task's refusals.
    ("kernel/src/router.rs", 45),
    // The Copies of a Project's scope.
    ("kernel/src/scopes.rs", 10),
    // A process started on a terminal.
    ("kernel/system/src/started.rs", 2),
    ("kernel/system/src/started/unix.rs", 5),
    // The copy of a database a store's change starts from: no Copy.
    ("kernel/src/store.rs", 4),
    ("kernel/src/store/before.rs", 10),
    // A window's hold that lets it drive the browser.
    ("kernel/src/window.rs", 2),
];

#[test]
fn the_kernel_says_the_products_words_only_where_the_list_holds() {
    let kernel = KERNEL_SOURCES.map(|folder| repository().join(folder));
    let found = counted(&kernel, |_, _, code| product_words(code));
    falls(
        found,
        PRODUCT_WORDS_SAID,
        "where the kernel says the product's words",
    );
}

#[test]
fn the_count_sees_the_products_words_in_names_and_strings_alone() {
    assert_eq!(parts("ProjectCopy"), ["Project", "Copy"]);
    assert_eq!(parts("HTTPServer"), ["HTTP", "Server"]);
    assert_eq!(product_words("let a = in_thread(PANE_VARIABLE);"), 2);
    assert_eq!(product_words(r#"let a = "A Task works in its Copy.";"#), 2);
    assert_eq!(
        product_words("let threads = return_turn(); let b = TurnedOff;"),
        2
    );
    // A word is counted lower too.
    assert_eq!(product_words("let own_copy = COPIES.join(copies);"), 3);
    // A comment after code says nothing; a string's `//` is no comment.
    assert_eq!(product_words(r#"let a = 1; // a Thread"#), 0);
    assert_eq!(product_words(r#"let a = "https://a/Pane";"#), 1);
    let rust = "thread_local! {}\nlet a = writer.thread().id();\n#[derive(\n    Clone,\n    Copy,\n)]\nstruct A;\nstd::thread::spawn(f);\ntokio::task::spawn_blocking(g);\nstd::fs::copy(a, b);\nfn f<T: Copy + Eq>() {}";
    assert_eq!(product_words(rust), 0);
    let quiet = "// a Thread\nlet a = 1;\n#[cfg(test)]\nmod tests {\n    fn t() { \"Task\"; }\n}";
    assert_eq!(product_words(quiet), 0);
}

/// A module writes its own tables only: the event log, the receipts and the
/// outbox are the kernel's, reached through `Tx::say` and `Tx::enqueue`.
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

/// Where a part declares a fact by hand (`Declared for`, or the trait
/// under another name), by file and how often, outside the kernel and the
/// tests: a part writes its facts by their declaration (`facts!`, ADR
/// 0082, decision 2), which the contract lists (P4-4 of #2571), and no
/// part reaches the kernel's write by a kind's string. A list that only
/// falls, named for the `tx.emit(` it counted before.
// list: emit-undeclared
const DECLARED_BY_HAND: &[(&str, usize)] = &[
    // An installed App's own events: their kinds are its methods.json's,
    // known at run time alone, and each is held to it before the write.
    ("platform/apps/engine/src/served.rs", 1),
];

#[test]
fn a_part_writes_its_facts_by_their_declaration() {
    let found = counted(&[repository()], |name, _, code| match name {
        name if name.starts_with("kernel/") => 0,
        _ => undeclared(code),
    });
    falls(
        found,
        DECLARED_BY_HAND,
        "Where a part declares a fact by hand",
    );
}

/// Where the kernel writes a fact of its own other than by its
/// declaration, by file and how often: declared by hand, outside
/// `facts!`. The kernel declares its facts as a part does, and has no
/// write by a kind's string. A list that only falls, and is none.
// list: kernel-emit-undeclared
const KERNEL_EMIT_UNDECLARED: &[(&str, usize)] = &[];

#[test]
fn the_kernel_writes_its_facts_by_their_declaration() {
    let found = counted(&[repository().join("kernel/src")], |_, _, code| {
        undeclared(code)
    });
    falls(
        found,
        KERNEL_EMIT_UNDECLARED,
        "Where the kernel writes a fact undeclared",
    );
}

/// How often `code` declares a fact by hand, in the code that runs:
/// `Declared for`, or the trait under another name, but `facts!`'s own
/// (`$crate::Declared for`, which only a macro writes). As one line, so
/// an `impl` rustfmt breaks is counted too.
fn undeclared(code: &str) -> usize {
    let code = cut::plain(code).join(" ");
    let words = [code.split_whitespace().collect::<Vec<_>>().join(" ")];
    holds(&words, &["Declared for ", "Declared as "]) - holds(&words, &["$crate::Declared for "])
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

/// How often `lines`, code as [`cut::code`] reads it, name `app`: its id
/// as a string of its own (`"git"`), the start of a method's, a fact's, a
/// Pane kind's or a settings file's name (`"git.diff"`), its crate
/// (`banda_git::`) and its folder (`apps/git/`).
///
/// It reads names as written, so it would count a word that only looks
/// like an App's: `but` holds those of this file, which are not counted.
fn names(lines: &[&str], app: &str, but: &[&str]) -> usize {
    let needles = [
        format!("\"{app}\""),
        format!("\"{app}."),
        format!("banda_{app}::"),
        format!("apps/{app}/"),
    ]
    .into_iter()
    .filter(|needle| !but.contains(&needle.as_str()))
    .collect::<Vec<_>>();
    let needles: Vec<&str> = needles.iter().map(String::as_str).collect();
    holds(lines, &needles)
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
        let lines = cut::code(code);
        apps.iter()
            .filter(|app| **app != id(folder))
            .map(|app| names(&lines, app, &but))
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
    // A folder named files, in the Project's data: where a dropped file
    // is kept.
    ("platform/bytes/engine/src/kept.rs", "\"files\""),
    // browser.toml's own table for Agents, and its sites.
    ("apps/browser/engine/src/settings.rs", "\"agents\""),
    ("apps/browser/engine/src/settings.rs", "\"agents."),
];

/// Where the platform's Rust still names an App, and how often.
// list: kernel-platform-app-names
const PLATFORM_NAMES: &[(&str, usize)] = &[
    // Two widgets of the Bar by their ids.
    ("platform/look/engine/src/settings.rs", 2),
    // agents.toml, the file of the account a new Thread starts with, by
    // its name: the writer names each file it writes (ADR 0186, decision 3).
    ("platform/settings/engine/src/accounts.rs", 1),
    // A Thread's Pane kind, for the words an Agent's Pane never keeps.
    ("platform/workspaces/engine/src/agent.rs", 1),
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

/// The parts that hear what any installed App publishes, `published = true`
/// in an `app.toml` (ADR 0217, the one exception to ADR 0082's decisions 2
/// and 5): the Agents' alone, whose Tasks wait on it. Each other part names
/// the part it hears. A list that only falls.
// list: hears-what-is-published
const HEARS_PUBLISHED: &[&str] = &["agents"];

#[test]
fn only_the_agents_hear_what_any_app_publishes() {
    let hears = |folder: &PathBuf| {
        let text = std::fs::read_to_string(folder.join("app.toml")).unwrap();
        let read: toml::Table = text.parse().unwrap();
        let listens = read.get("needs").and_then(|needs| needs.get("listens"));
        (listens.and_then(|listens| listens.as_table()))
            .is_some_and(|all| all.values().any(|one| one.get("published").is_some()))
    };
    let found: Vec<String> = modules()
        .iter()
        .filter(|m| hears(m))
        .map(|m| id(m))
        .collect();
    assert!(
        found.iter().all(|name| HEARS_PUBLISHED.contains(&&**name)),
        "{found:?} hear what is published: name the part each hears in its [needs.listens]"
    );
}

/// Where Rust outside the kernel asks an installed App's method by a name
/// it was given, `ask_app` (ADR 0226, one more exception to ADR 0082's
/// decision 2, of the kind ADR 0217 made): the Agents' wait on a change in
/// what an App answers, alone. Each other part names what it calls. A list
/// that only falls.
// list: asks-an-app
const ASKS_AN_APP: &[(&str, usize)] = &[("apps/agents/engine/src/waits/calls.rs", 2)];

#[test]
fn only_the_agents_ask_an_app_by_a_name_they_are_given() {
    let found = counted(&[repository()], |name, _, code| match name {
        name if name.starts_with("kernel/") => 0,
        _ => holds(&cut::code(code), &[".ask_app("]),
    });
    falls(found, ASKS_AN_APP, "what asks an App by a name it is given");
}

#[test]
fn the_count_sees_each_way_code_names_an_app_and_no_comment_nor_test() {
    let names = |code, app, but: &[&str]| names(&cut::code(code), app, but);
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
    assert_eq!(
        names("#[cfg(test)]\nfn t() {}\nlet a = \"git\";", "git", &[]),
        1
    );
}

/// Where Rust outside `kernel/src/access.rs` asks who the machine's owner
/// is, `owner()`, by file and how often (ADR 0179, decision 20): who may
/// do what is asked of the members (`access::Members`), and a Person is
/// compared with the owner nowhere else. A list that only falls. The
/// owner a part was handed as it was built (the API's secret, the
/// network's log, the engine's reach) is no call, and is P3-9's.
// list: kernel-owner-asked
const OWNER_ASKED: &[(&str, usize)] = &[
    // The doors to the owner the members hold, for those below:
    // `Kernel::owner`, `Project::owner` and `ModuleProject::owner`.
    ("kernel/src/kernel.rs", 1),
    ("kernel/src/project.rs", 2),
    // The machine mints its owner as it first starts (P3-9).
    ("engine/src/serve.rs", 1),
    // Banda's own work, signed as the owner, until it is a principal of
    // its own (P3-3).
    ("kernel/src/projects.rs", 1),
    ("apps/agents/engine/src/effects.rs", 1),
    ("apps/pulls/engine/src/reader.rs", 1),
    ("platform/harnesses/engine/src/limits.rs", 1),
    ("platform/harnesses/engine/src/accounts/mod.rs", 1),
    ("platform/harnesses/engine/src/usage/store.rs", 1),
    ("platform/problems/engine/src/lib.rs", 1),
];

#[test]
fn no_person_is_compared_with_the_owner_but_in_access() {
    let found = counted(&[repository()], |name, _, code| match name {
        "kernel/src/access.rs" => 0,
        _ => holds(&cut::code(code), &[".owner()"]),
    });
    let what = "who asks for the owner (ask `access::Members` instead)";
    falls(found, OWNER_ASKED, what);
}

/// Where a handler asks by hand whether its caller is an Agent, by file
/// and how often: `.agent().is_some()`, `.agent().is_none()`, a `let`
/// that refuses in its `else`, a `match` on `.agent()`, or a refusing arm
/// of `Participant::Agent(`. Who may do what is the method's right, which
/// `access::decide` reads, and nothing else says it (ADR 0162, decision
/// 8). A list that only falls, as #2929's slice 3 takes each into a right.
// list: agent-asked-by-hand
const AGENT_ASKED: &[(&str, usize)] = &[
    // What only a Person does, by hand still: a Task's move to another
    // machine and the words that go with one, its steps there, a Later
    // that goes on by itself, what they saw, how freely an Agent acts,
    // their words to every Agent, a switch of account.
    ("apps/agents/engine/src/elsewhere.rs", 2),
    ("apps/agents/engine/src/laters.rs", 1),
    // What only a Task's Agent does: it tells a Task, writes across
    // Projects, drafts an issue, tells its Person, keeps its Plan, waits
    // for a Task and shows a Visual.
    ("apps/agents/engine/src/lib.rs", 7),
    ("apps/agents/engine/src/marks.rs", 1),
    ("apps/agents/engine/src/moving.rs", 1),
    ("apps/agents/engine/src/moving/rows.rs", 1),
    ("apps/agents/engine/src/rules/later.rs", 3),
    ("apps/agents/engine/src/rules/message.rs", 1),
    ("apps/agents/engine/src/switch_asks.rs", 1),
    ("apps/agents/engine/src/switching.rs", 1),
    ("apps/agents/engine/src/to_machine.rs", 1),
    // The Person's own gestures in their tabs, beside the Agent's tools.
    ("apps/browser/engine/src/lib.rs", 1),
    ("apps/browser/engine/src/machine.rs", 7),
    ("apps/browser/engine/src/machine/gate.rs", 3),
    // Carrying a file and a Task's folder between machines.
    ("apps/files/engine/src/carried.rs", 1),
    ("apps/git/engine/src/folder.rs", 1),
    // A pull request linked to the Task of the Agent that asks.
    ("apps/pulls/engine/src/lib.rs", 1),
    // The kernel's own: whose Quiet an Agent's call is, an Agent's ask of
    // another Project, its trust, and its members.
    ("kernel/src/module.rs", 1),
    ("kernel/src/peers.rs", 1),
    ("kernel/src/projects.rs", 4),
    ("kernel/src/router.rs", 1),
    // A window's token for a file's bytes, an account's key for its own
    // Harness alone, a key that acts as the Person, and a setting only the
    // Person changes.
    ("platform/bytes/engine/src/lib.rs", 1),
    ("platform/harnesses/engine/src/accounts/mod.rs", 1),
    ("platform/keys/engine/src/lib.rs", 1),
    ("platform/settings/engine/src/module.rs", 1),
    // A Person's Quiet, the screen an Agent looks at, and a Pane of its
    // own.
    ("platform/network/engine/src/quiet.rs", 1),
    ("platform/screen/engine/src/lib.rs", 1),
    ("platform/workspaces/engine/src/agent.rs", 1),
];

/// How often `code` asks by hand whether its caller is an Agent, read by
/// statement: a chain rustfmt broke before a `.`, a `?` or a `let`'s
/// `else` is joined again, and a refusal is read to the end of its arm or its `let … else`,
/// so a break counts as no line does.
fn asks_for_an_agent(code: &str) -> usize {
    let mut text = String::new();
    for line in cut::plain(code) {
        let line = line.trim();
        if line.starts_with("else") {
            text.push(' ');
        } else if !line.starts_with('.') && !line.starts_with('?') {
            text.push('\n');
        }
        text.push_str(line);
    }
    let asked = holds(
        &[&text],
        &[".agent().is_some()", ".agent().is_none()", ".agent() else"],
    );
    let matched = (text.match_indices("match "))
        .filter(|(at, _)| {
            // A word of its own, not the end of `is_match`.
            let word = !(text[..*at].ends_with(|c: char| c.is_alphanumeric() || c == '_'));
            let rest = &text[at + "match ".len()..];
            word && rest
                .split('{')
                .next()
                .unwrap_or_default()
                .contains(".agent()")
        })
        .count();
    let refused = (text.match_indices("Participant::Agent("))
        .filter(|(at, _)| {
            // From its statement's start: past the `}` of a block that ends
            // before an `else if let`.
            let line = &text[text[..*at].rfind('\n').map_or(0, |n| n + 1)..];
            refuses(line.trim_start_matches(|c: char| c == '}' || c.is_whitespace()))
        })
        .count();
    asked + matched + refused
}

/// Whether the arm or the `let … else` on the line `text` starts with
/// refuses: an `Err(` but a `let`'s, before the `,` or `;` that ends it,
/// or the bracket it is in. `text` is plain code ([`cut::plain`]): no
/// string's nor comment's `,` is in it.
fn refuses(text: &str) -> bool {
    let mut depth = 0isize;
    for (at, c) in text.char_indices() {
        match c {
            '(' | '[' | '{' => depth += 1,
            // Out of the bracket it is in, or past the end of its arm's
            // or its block's body, with no refusal.
            ')' | ']' | '}' => {
                depth -= 1;
                if depth < 0 || (c == '}' && depth == 0) {
                    return false;
                }
            }
            ',' | ';' if depth == 0 => return false,
            _ => {}
        }
        if text[at..].starts_with("Err(") && !text[..at].ends_with("let ") {
            return true;
        }
    }
    false
}

#[test]
fn no_handler_asks_whether_its_caller_is_an_agent_but_those_the_list_holds() {
    let found = counted(&[repository()], |name, _, code| match name {
        "kernel/src/access.rs" => 0,
        _ => asks_for_an_agent(code),
    });
    let what = "who asks by hand whether its caller is an Agent (give the method its right)";
    falls(found, AGENT_ASKED, what);
}

#[test]
fn the_count_sees_an_agent_asked_for_and_no_comment_nor_test() {
    let code = "fn a(c: &Call) {\n    if c.participant().agent().is_some() {}\n    \
        match c.participant().agent() {}\n    let Some(a) = c.agent() else {};\n    \
        Participant::Agent(_) => Err(no()),\n    // x.agent().is_none()\n}\n\
        #[cfg(test)]\nmod tests {\n    fn b() { y.agent().is_some(); }\n}\n";
    assert_eq!(asks_for_an_agent(code), 4);
    // As rustfmt breaks them: a `let … else` whose refusal is on the next
    // line, an arm's, a chain broken before its `.`; an arm that refuses
    // nothing, and a `matches!`, are none.
    let broken = "fn b(call: &Call) {\n    let Participant::Agent(agent) = call.participant() else {\n        \
        return Err(Refusal::forbidden(\"An Agent's.\"));\n    };\n    \
        match who {\n        Participant::Agent(_) => {\n            return Err(no());\n        }\n        \
        Participant::Agent(a) => a,\n        _ => return Err(no()),\n    }\n    \
        if call\n        .participant()\n        .agent()\n        .is_none()\n    {}\n    \
        let a = matches!(who, Participant::Agent(_));\n    Err(no())\n}";
    assert_eq!(asks_for_an_agent(broken), 3);
    // A refusal after the block that held the Agent is another's.
    let after = "if let Participant::Agent(_) = who {\n    log();\n}\nErr(no())\n\
        match who {\n    Participant::Agent(a) => {\n        handle(a)\n    }\n    \
        Participant::Person => Err(no()),\n}";
    assert_eq!(asks_for_an_agent(after), 0);
    // An `else if let`'s, a `let … else` whose `else` rustfmt put on a
    // line of its own, and an arm whose comment and string hold a `,`;
    // `is_match` is no `match`, only its `.is_some()` asks.
    let more = "if x {\n    y()\n} else if let Participant::Agent(_) = who {\n    \
        return Err(no());\n}\nlet Some(agent) = call\n    .participant()\n    .agent()\n\
        else {\n    return Err(no());\n};\nmatch who {\n    \
        Participant::Agent(_) => // no, never\n        Err(no()),\n    \
        Participant::Agent(a) if a.name() == \"x,y\" => Err(no()),\n}\n\
        let is_match = call.agent().is_some();";
    assert_eq!(asks_for_an_agent(more), 5);
}

/// Whether `value`, a part of a Cargo.toml, names a crate of `family`
/// (`iroh`, `iroh-relay`): as a dependency's key, or as the `package` a
/// dependency of another name takes, in whichever table of dependencies
/// it is.
fn names_crate(value: &toml::Value, family: &str) -> bool {
    let of = |name: &str| {
        name == family
            || name
                .strip_prefix(family)
                .is_some_and(|rest| rest.starts_with('-'))
    };
    match value {
        toml::Value::Table(table) => table.iter().any(|(key, value)| {
            of(key)
                || (key == "package" && value.as_str().is_some_and(of))
                || names_crate(value, family)
        }),
        _ => false,
    }
}

/// The crates of the workspace whose Cargo.toml names a crate of `family`.
fn naming_crate(family: &str) -> Vec<String> {
    let root: toml::Table = std::fs::read_to_string(repository().join("Cargo.toml"))
        .unwrap()
        .parse()
        .unwrap();
    let members = root["workspace"]["members"].as_array().unwrap();
    assert!(!members.is_empty(), "the workspace lists its crates");
    (members.iter())
        .map(|member| member.as_str().unwrap())
        .filter(|member| {
            let manifest = repository().join(member).join("Cargo.toml");
            let manifest: toml::Table = std::fs::read_to_string(manifest).unwrap().parse().unwrap();
            names_crate(&toml::Value::Table(manifest), family)
        })
        .map(str::to_owned)
        .collect()
}

/// The kernel holds only what every module needs (R4-03): the crates it
/// and `kernel/base` build with, on every system, are these alone, by
/// their packages' names. A new one is a module's, or Roma's word; one
/// they drop leaves the list.
// list: kernel-dependencies
const KERNEL_DEPENDENCIES: &[&str] = &[
    "async-trait",
    "axum",
    "banda-base",
    "banda-system",
    "base64",
    "dirs",
    "dunce",
    "futures",
    "getrandom",
    "ring",
    "rusqlite",
    "rustix",
    "schemars",
    "serde",
    "serde_ignored",
    "serde_json",
    "sha2",
    "sysinfo",
    "tar",
    "thiserror",
    "tokio",
    "toml",
    "tracing",
    "ts-rs",
    "uuid",
    "zeroize",
    "zstd",
];

/// The crates the system layer builds with (#3391), on every system, by
/// their packages' names: what the kernel built with for the files that
/// came out of it, and none of Banda's, which
/// `the_system_layer_depends_on_no_crate_of_banda` holds. A list that only
/// falls.
// list: system-dependencies
const SYSTEM_DEPENDENCIES: &[&str] = &[
    "dirs",
    "dunce",
    "notify-debouncer-full",
    "process-wrap",
    "reqwest",
    "rustix",
    "sysinfo",
    "tokio",
    "tracing",
    "uuid",
    "windows",
    "windows-registry",
    "zbus",
];

/// The crates the manifests of `crates` build with, on every system, by
/// their packages' names, sorted and once each.
fn built_with(crates: &[&str]) -> Vec<String> {
    // The crates a table of dependencies names, by package.
    let names = |table: Option<&toml::Value>| -> Vec<String> {
        (table.and_then(toml::Value::as_table).into_iter())
            .flatten()
            .map(|(key, value)| {
                let package = value.get("package").and_then(toml::Value::as_str);
                package.unwrap_or(key).to_owned()
            })
            .collect()
    };
    let mut found = Vec::new();
    for crate_ in crates {
        let manifest = repository().join(crate_).join("Cargo.toml");
        let manifest =
            toml::Value::Table(std::fs::read_to_string(manifest).unwrap().parse().unwrap());
        let targets = (manifest.get("target").and_then(toml::Value::as_table))
            .into_iter()
            .flat_map(|targets| targets.values());
        for table in std::iter::once(&manifest).chain(targets) {
            for kind in ["dependencies", "build-dependencies"] {
                found.extend(names(table.get(kind)));
            }
        }
    }
    found.sort();
    found.dedup();
    found
}

#[test]
fn the_kernel_builds_with_the_crates_listed_alone() {
    assert_eq!(
        built_with(&["kernel", "kernel/base"]),
        KERNEL_DEPENDENCIES,
        "a crate the kernel takes on is a module's first, or Roma's word; one it drops leaves the list"
    );
}

#[test]
fn the_system_layer_builds_with_the_crates_listed_alone() {
    assert_eq!(
        built_with(&["kernel/system"]),
        SYSTEM_DEPENDENCIES,
        "a crate the system layer takes on is Roma's word; one it drops leaves the list"
    );
}

/// The system layer is beneath every crate of Banda's (#3391): it takes
/// none, its tests' included. The kernel and these crates take it
/// themselves (#3553), each with what it takes, and what
/// `banda_system::kernel` holds is the kernel's alone: no file outside
/// `kernel/` names it.
// list: system-takers
const SYSTEM_TAKERS: &[(&str, &str)] = &[
    (
        "apps/agents/engine",
        "host's paths and writes, the Watch of a Task's files",
    ),
    (
        "apps/browser/engine",
        "host's paths, the HTTPS client of a page's fetch",
    ),
    (
        "apps/files/engine",
        "host's paths and writes, what Changed in a folder",
    ),
    (
        "apps/git/engine",
        "gh's sign-in, host's paths, git as Started",
    ),
    (
        "apps/pulls/engine",
        "gh's sign-in, host's paths, the HTTPS client of GitHub's API",
    ),
    ("apps/terminal/engine", "host's paths, a shell as Started"),
    (
        "engine",
        "the engine's own: version, BANDA_VARIABLE, processes, gh, host, Started",
    ),
    ("kernel", "the kernel's own, and its door"),
    (
        "platform/apps/engine",
        "host's paths, an App's program as Started",
    ),
    ("platform/bytes/engine", "host's paths and writes"),
    (
        "platform/environments",
        "host's paths and starts, what a program Started hands back",
    ),
    ("platform/git-cli", "host's paths, git as Started"),
    (
        "platform/harnesses/engine",
        "gh, host, the HTTPS client, version, a Harness as Started",
    ),
    ("platform/look/engine", "the Watch of the look's files"),
    ("platform/machines/engine", "host's paths"),
    (
        "platform/network/engine",
        "host's paths, the HTTPS client of the relay",
    ),
    (
        "platform/problems/engine",
        "gh, host, the HTTPS client of an issue, version",
    ),
    ("platform/screen/engine", "host's paths"),
    ("platform/settings/engine", "host's whole writes"),
    (
        "platform/sharing/engine",
        "the HTTPS client of what is shared, version",
    ),
    ("platform/theme", "host's paths"),
    (
        "platform/updates/engine",
        "host's paths and writes, the HTTPS client of a download",
    ),
];

/// Whether `code` names the kernel's door of the system layer: a path
/// `banda_system::kernel`, or `kernel` in a `banda_system::{…}` group.
fn names_the_kernels_door(code: &str) -> bool {
    fn words(text: &str) -> impl Iterator<Item = &str> {
        text.split(|c: char| !(c.is_alphanumeric() || c == '_'))
    }
    if !code.contains("banda_system::") {
        return false;
    }
    let code = cut::spoken(code).join("\n");
    code.match_indices("banda_system::").any(|(at, path)| {
        let rest = &code[at + path.len()..];
        match rest.strip_prefix('{') {
            Some(group) => {
                words(&group[..group.find(';').unwrap_or(group.len())]).any(|word| word == "kernel")
            }
            None => words(rest).next() == Some("kernel"),
        }
    })
}

#[test]
fn the_system_layer_is_beneath_banda_and_its_kernel_door_the_kernels() {
    let system = naming_crate("banda").contains(&"kernel/system".to_owned());
    assert!(!system, "kernel/system/Cargo.toml names a crate of Banda's");
    let mut takers = naming_crate("banda-system");
    takers.sort();
    let listed: Vec<_> = SYSTEM_TAKERS.iter().map(|(taker, _)| *taker).collect();
    assert_eq!(takers, listed, "the crates that take banda-system");
    let (mut found, kernel) = (Vec::new(), repository().join("kernel"));
    sources(&repository(), &mut found);
    let outside: Vec<_> = (found.into_iter())
        .filter(|path| !path.starts_with(&kernel))
        .filter(|path| {
            std::fs::read_to_string(path).is_ok_and(|code| names_the_kernels_door(&code))
        })
        .collect();
    assert_eq!(outside, Vec::<PathBuf>::new(), "names banda_system::kernel");
}

#[test]
fn the_count_sees_the_kernels_door_in_a_path_and_a_group_and_no_comment() {
    assert!(names_the_kernels_door(
        "use banda_system::kernel::folder_made;"
    ));
    assert!(names_the_kernels_door(
        "use banda_system::{host, kernel::{Dir, Found}};"
    ));
    assert!(names_the_kernels_door(
        "let w = banda_system::kernel::watch(d);"
    ));
    assert!(!names_the_kernels_door(
        "use banda_system::{host, Started};"
    ));
    assert!(!names_the_kernels_door(
        "use banda_system::host::kernel_path;"
    ));
    assert!(!names_the_kernels_door(
        "// banda_system::kernel is the kernel's"
    ));
    assert!(!names_the_kernels_door(
        "use banda_system::host; let kernel = 1;"
    ));
}

/// Only the network module's engine crate and the link depend on iroh.
/// The engine crate holds the host key, and the door's other pipes come
/// from it through the kernel's port, which names no transport (ADR 0177,
/// decision 2). The link (`platform/link`) is what a phone dials that
/// door with, and where the dial's settings are written once for both
/// (ADR 0202, decisions 4 and 9). The second crate is Roma's word of
/// 2026-12-18, "one crate":
/// https://github.com/0x1oceanlabs/banda/issues/4307#issuecomment-7850721623
#[test]
fn only_the_network_module_names_iroh() {
    assert_eq!(
        naming_crate("iroh"),
        ["platform/link", "platform/network/engine"]
    );
}

/// Only the network module's engine crate depends on age (ADR 0184,
/// decision 5): its log says the Person's keys, and it seals a Project's
/// file through the kernel's port, which names no cipher and no key.
#[test]
fn only_the_network_module_names_age() {
    assert_eq!(naming_crate("age"), ["platform/network/engine"]);
}

#[test]
fn the_count_sees_a_crate_of_a_family_and_none_that_only_begins_so() {
    let manifest: toml::Value = "[dependencies]\nage.workspace = true\nagent = \"1\"\n\
        [target.'cfg(unix)'.dependencies]\nseal = { package = \"age-core\" }\n"
        .parse::<toml::Table>()
        .map(toml::Value::Table)
        .unwrap();
    assert!(names_crate(&manifest, "age"));
    let none: toml::Value = "[dependencies]\nagent = \"1\"\nimage = \"1\"\n"
        .parse::<toml::Table>()
        .map(toml::Value::Table)
        .unwrap();
    assert!(!names_crate(&none, "age"));
}

/// How often `lines` hold any of `needles`.
fn holds(lines: &[impl AsRef<str>], needles: &[&str]) -> usize {
    (lines.iter().map(AsRef::as_ref))
        .flat_map(|line| needles.iter().map(|needle| line.matches(needle).count()))
        .sum()
}

#[test]
fn a_test_item_is_cut_to_its_end_and_what_follows_it_is_kept() {
    let code = "fn a() {}\n// fn b() {}\n#[cfg(test)]\nfn c() {\n    let s = \"}\";\n}\nfn d() {}\n#[cfg(test)]\nmod tests;\nfn e() {}";
    assert_eq!(cut::code(code), ["fn a() {}", "fn d() {}", "fn e() {}"]);
    let braces = cut::plain(r#"let a = '{'; let b = "{"; fn f<'a>() {"#);
    assert_eq!(holds(&braces, &["{"]), 1);
    // The one cutter keeps comments, and a comment's `;` ends no item;
    // `all(test, …)` is a test's too.
    let gated = "#[cfg(all(test, unix))]\n// a note;\nfn g() {\n}\nfn h() {}\n// kept";
    assert_eq!(cut::without_tests(gated), ["fn h() {}", "// kept"]);
    // A signature over many lines is cut whole, at its body's end.
    let long = "#[cfg(test)]\nfn at<'a>(\n    a: u8,\n    b: u8,\n) -> u8 {\n    a\n}\nfn i() {}";
    assert_eq!(cut::without_tests(long), ["fn i() {}"]);
    // A brace in a string over many lines, or in a raw string with `"`
    // in it, is none.
    let text = "#[cfg(test)]\nmod t {\n    const J: &str = \"{\n  }}\";\n    const R: &str = r#\"\"{\"\"#;\n}\nfn j() {}";
    assert_eq!(cut::without_tests(text), ["fn j() {}"]);
    // A `#[cfg(test)]` in a string is the string's, not an item's.
    let said = "let s = \"\n#[cfg(test)]\nmod m {\";\nfn m() {}";
    assert_eq!(cut::without_tests(said).len(), 4);
    // A wide character is one, and the brace after it is none.
    let wide = "#[cfg(test)]\nfn w() {\n    let _ = ['é', '}'];\n}\nfn l() {}";
    assert_eq!(cut::without_tests(wide), ["fn l() {}"]);
    // A comment after an item's `;` ends it all the same.
    let noted = "#[cfg(test)]\nuse std::fs; // for tests\nfn real() {\n    w();\n}";
    assert_eq!(cut::without_tests(noted), ["fn real() {", "    w();", "}"]);
    // A `where`'s `,` is the signature's, not the item's end.
    let bound = "#[cfg(test)]\nfn h<T>(x: T)\nwhere\n    T: Clone,\n{\n    w();\n}\nfn n() {}";
    assert_eq!(cut::without_tests(bound), ["fn n() {}"]);
    // A field is no item for a word it starts with: `implied`'s `,` ends it.
    let field = "S {\n    #[cfg(test)]\n    implied: bool,\n    b: u8,\n}";
    assert_eq!(cut::without_tests(field), ["S {", "    b: u8,", "}"]);
    // An escaped quote is a character, and the brace after it none.
    let quote = "#[cfg(test)]\nfn q() {\n    let p = ('\\'', '{');\n}\nfn o() {}";
    assert_eq!(cut::without_tests(quote), ["fn o() {}"]);
    // A string's line that starts as a comment does is the string's.
    let said = "let s = \"\n// not a comment\n\";\n// a comment";
    assert_eq!(cut::code(said).len(), 3);
    // A field or an arm on its attribute's line ends at its own `,`.
    let field = "S {\n    #[cfg(test)] a: u8,\n    b: u8,\n}";
    assert_eq!(cut::without_tests(field), ["S {", "    b: u8,", "}"]);
    let arm = "match x {\n    #[cfg(test)] A => 1,\n    B => 2,\n}";
    assert_eq!(cut::without_tests(arm), ["match x {", "    B => 2,", "}"]);
    // A last field with no comma ends at the brace around it, kept.
    let field = "S {\n    a: 1,\n    #[cfg(test)]\n    b: 2\n}\nfn k() {}";
    assert_eq!(
        cut::without_tests(field),
        ["S {", "    a: 1,", "}", "fn k() {}"]
    );
    // A visibility says nothing of what an item is, however narrow.
    let narrow = "#[cfg(test)]\npub(in crate::a) fn p(\n    a: u8,\n) {}\nfn r() {}";
    assert_eq!(cut::without_tests(narrow), ["fn r() {}"]);
}

#[test]
fn a_block_comment_is_a_comment_and_a_c_string_a_string() {
    // Over lines, one in another, with an odd `"`, a brace and a
    // `#[cfg(test)]` that are its own.
    let over = "fn a() {}\n/* a \"{ /* b */\n#[cfg(test)]\n// it's */\nfn c() {}";
    assert_eq!(cut::code(over), ["fn a() {}", "fn c() {}"]);
    assert_eq!(cut::without_tests(over).len(), 5);
    // Beside code, the code stays where it is, with its strings or not.
    let beside = "a(); /* w(\n w( */ b(\"/* s\"); /* w( */ c(); // w(";
    assert_eq!(
        cut::spoken(beside),
        ["a();      ", "       b(\"/* s\");          c(); "]
    );
    assert_eq!(
        cut::plain(beside),
        ["a();      ", "       b(\"     );          c(); "]
    );
    // What it says ends no test's item, before its code or after.
    let gated = "#[cfg(test)]\n/* a;\n b, */ fn d(\n    a: u8, /* { */\n) {\n} /* e */\nfn f() {}";
    assert_eq!(cut::without_tests(gated), ["fn f() {}"]);
    let used = "#[cfg(test)]\nuse a::b; /* for tests */\nfn g() {}";
    assert_eq!(cut::without_tests(used), ["fn g() {}"]);
    // A comment that begins where the item ends, and goes on, takes
    // nothing of what follows; one before the attribute hides it not.
    for item in ["fn d() {\n}", "use a::b;", "mod m;"] {
        let on = format!("#[cfg(test)]\n{item} /* e\n\n e */\nfn h() {{\n}}");
        assert_eq!(cut::code(&on), ["fn h() {", "}"]);
        let after = format!("/* e\n e */ #[cfg(test)]\n{item}\nfn h() {{}}");
        assert_eq!(cut::code(&after), ["fn h() {}"]);
    }
    // A block's depth is its code's, though a comment ends on its line.
    let block = "trait T {\n    /* {\n    */\n    fn h();\n}\nfn i() {}";
    assert_eq!(methods(block, "trait T", false), 1);
    // `cr"…"` takes no escape, and `#` closes it; a name that ends so is
    // none.
    let raw = "#[cfg(test)]\nfn j() {\n    k(cr\"\\\", cr#\"\"{\"#);\n}\nfn l() {}";
    assert_eq!(cut::without_tests(raw), ["fn l() {}"]);
    assert_eq!(cut::plain("xcr\"\\\"{\""), ["xcr\"    "]);
}

/// How often `code` makes a channel with no bound: tokio's
/// `unbounded_channel`, and std's `mpsc::channel`, which takes no
/// capacity, each with its type written out or not (#3377). A bounded
/// one, `mpsc::channel(16)` or `mpsc::channel::<T>(16)`, is not counted.
fn unbounded(code: &str) -> usize {
    // Read whole, as a type rustfmt wraps spans lines, and plain, so a
    // string or a comment after code says no call. In code rustfmt keeps,
    // `>(` is where a turbofish's type ends at its call: `>()` takes no
    // capacity.
    let whole = cut::plain(code).join("\n");
    // A file that takes std's `channel` by its bare name, or all of
    // `mpsc`, calls it so.
    let bare = (whole.match_indices("use std::"))
        .filter_map(|(at, _)| whole[at..].split(';').next()?.split_once("mpsc"))
        .any(|(_, after)| {
            after.starts_with("::*")
                || (after.split(|c: char| !(c.is_alphanumeric() || c == '_')))
                    .any(|w| w == "channel")
        });
    let calls = whole.match_indices("channel").filter(|&(at, word)| {
        let (before, after) = (&whole[..at], &whole[at + word.len()..]);
        let named = before.ends_with("mpsc::")
            || bare && !before.ends_with(|c: char| c.is_alphanumeric() || "_:.".contains(c));
        let typed = || {
            after.starts_with("::<")
                && (after.split_once(">(")).is_some_and(|(_, rest)| rest.starts_with(')'))
        };
        named && (after.starts_with("()") || typed())
    });
    holds(&[&whole], &["unbounded_channel(", "unbounded_channel::<"]) + calls.count()
}

/// Where Rust outside a `tests/` makes a channel with no bound, by file
/// and how often (the deep refactor plan's §7, row 2): a sender that
/// outruns its reader grows the engine's memory with no end, where a
/// bounded one waits. A list that only falls.
// list: kernel-unbounded-channels
const UNBOUNDED_CHANNELS: &[(&str, usize)] = &[
    // A turn's words, its crews', its lanes' and those between turns,
    // routed from the Harness's ACP connection to who hears them.
    ("apps/agents/engine/src/acp/routes.rs", 4),
    // What a turn between turns says, to the writer that keeps it.
    ("apps/agents/engine/src/between.rs", 1),
    // What a sub-agent's lane says, to the task that keeps it.
    ("apps/agents/engine/src/lanes.rs", 1),
    // What the browser's driver tells of a watch, to its watcher.
    ("apps/browser/engine/src/driver.rs", 1),
    // git's trace lines as it runs, read as they come.
    ("apps/git/engine/src/act.rs", 1),
    // `banda mcp`'s asks, the engine's answers and its Apps' changes.
    ("engine/src/mcp.rs", 3),
    // One answer from a thread, waited for with a timeout (std's).
    ("engine/src/service.rs", 2),
    ("engine/src/window/windows.rs", 1),
    // The store's write jobs, to its one writer thread: each is a call
    // that awaits its answer, so the queue is as long as the calls that
    // wait. A bound would hold an async task on a thread's queue (#3377).
    ("kernel/src/store.rs", 1),
    // What a watch of folders hears changed, to its hearer.
    ("kernel/system/src/watching.rs", 1),
    // The lines to an App's server's stdin: an ask that awaits its
    // answer, a tell, or an answer to the server's own ask. A bound would
    // make the stdout reader wait on a full queue while the child waits
    // on its stdout (#3377).
    ("platform/apps/engine/src/server.rs", 1),
    // An App worker's lines for one call, to that call; and the lines to
    // the worker's stdin, each a call that awaits its answer or an answer
    // to a read the worker awaits, unbounded for the server's reason.
    ("platform/apps/engine/src/worker.rs", 2),
    // The terminal holder's frames out and what is typed into a terminal.
    ("platform/environments/src/hold/client.rs", 2),
    ("platform/environments/src/hold/server.rs", 2),
    // The fake agent's steers of a running turn: a test's tool.
    ("tools/fake-agent/src/main.rs", 1),
];

#[test]
fn no_channel_is_unbounded_but_those_the_list_holds() {
    let found = counted(&[repository()], |_, _, code| unbounded(code));
    falls(found, UNBOUNDED_CHANNELS, "what makes an unbounded channel");
}

#[test]
fn the_count_sees_an_unbounded_channel_and_no_comment_nor_test() {
    assert_eq!(unbounded("let (a, b) = mpsc::unbounded_channel();"), 1);
    assert_eq!(unbounded("let (a, b) = std::sync::mpsc::channel();"), 1);
    assert_eq!(unbounded("let (a, b) = mpsc::channel(16);"), 0);
    // With its type written out, as with none (#3377).
    assert_eq!(
        unbounded("let (a, b) = mpsc::unbounded_channel::<String>();"),
        1
    );
    assert_eq!(
        unbounded("let (a, b) = std::sync::mpsc::channel::<()>();"),
        1
    );
    assert_eq!(unbounded("let (a, b) = mpsc::channel::<Vec<u8>>();"), 1);
    assert_eq!(
        unbounded("let (a, b) = mpsc::channel::<Outgoing>(1024);"),
        0
    );
    // A type with an `->`, and one rustfmt wrapped over lines.
    assert_eq!(
        unbounded("let (a, b) = mpsc::channel::<Box<dyn Fn() -> u8>>();"),
        1
    );
    assert_eq!(
        unbounded("let (a, b) = mpsc::channel::<\n    Long<T>,\n>();"),
        1
    );
    // std's `channel` taken by its bare name (#3397), and no other's.
    let bare = "use std::sync::mpsc::{\n    Sender,\n    channel,\n};\nlet (a, b) = channel::<Piece>();\nlet (c, d) = channel();\nlet (e, f) = oneshot::channel();\nlet (g, h) = sync_channel(1);";
    assert_eq!(unbounded(bare), 2);
    let grouped = "use std::sync::{Mutex, mpsc::channel};\nlet (a, b) = channel();";
    assert_eq!(unbounded(grouped), 1);
    assert_eq!(
        unbounded("use std::sync::mpsc::*;\nlet (a, b) = channel();"),
        1
    );
    let said = "use std::sync::mpsc::{SyncSender, channel};\nlet a = \"channel()\"; // channel()";
    assert_eq!(unbounded(said), 0);
    assert_eq!(
        unbounded("use tokio::sync::oneshot::channel;\nlet (a, b) = channel();"),
        0
    );
    let code = "// mpsc::unbounded_channel()\n#[cfg(test)]\nmod tests {\n    fn t() { mpsc::channel(); }\n}\nlet (a, b) = mpsc::channel();";
    assert_eq!(unbounded(code), 1);
}

/// How often `code` opens a connection out of the machine: a TCP stream
/// or a UDP socket, a WebSocket it dials, an HTTP client it builds or
/// takes (the kernel's one, `banda_system::https::client`, once on each
/// line that names it), and iroh's endpoint, counted by
/// `Endpoint::builder`. A local socket is no way out, and is not counted:
/// a Unix socket, or a `TcpListener::bind` that serves.
fn connects(code: &str) -> usize {
    let needles = [
        "TcpStream::connect",
        "UdpSocket::bind",
        "tokio_tungstenite::connect",
        "Client::builder(",
        "Client::new(",
        "reqwest::get(",
        "ureq::",
        "Endpoint::builder",
    ];
    let lines = cut::code(code);
    let kernels = lines
        .iter()
        .filter(|line| line.contains("https::") && line.contains("client"))
        .count();
    kernels + holds(&lines, &needles)
}

/// Where Rust outside a `tests/` opens a connection out, by file and how
/// often (the deep refactor plan's §7, row 4): what leaves the machine
/// leaves from these parts alone. iroh's endpoint is counted by
/// `Endpoint::builder`, and only the network module names iroh
/// (`only_the_network_module_names_iroh`). A local
/// socket (a Unix socket, a `TcpListener::bind` that serves) is no way
/// out and is not listed. What Banda asks of the network by itself is told
/// to the Person in `platform/sharing/engine/src/network.md`: a part added
/// here has its row there. A list that only falls.
// list: kernel-connections-out
const CONNECTIONS_OUT: &[(&str, usize)] = &[
    // The engine's one HTTPS client, which the rest take.
    ("kernel/system/src/https.rs", 1),
    // The Chromium the browser module downloads.
    ("apps/browser/engine/src/chromium.rs", 1),
    // GitHub's GraphQL API, for pull requests.
    ("apps/pulls/engine/src/github.rs", 1),
    // `banda`'s connection to an engine at its door.
    ("engine/src/client.rs", 1),
    // Another machine's door, by TLS, to carry a Task's move.
    ("engine/src/reach.rs", 1),
    // Claude Code's limits, from Anthropic's API.
    ("platform/harnesses/engine/src/limits/claude.rs", 1),
    // A client of its own to the tailnet's doors, with no proxy.
    ("platform/network/engine/src/nearby.rs", 1),
    // A Web Push to a device's push service.
    ("platform/network/engine/src/push.rs", 1),
    // The iroh endpoint that dials a relay and binds UDP (#2708): the
    // one builder the door's crate and a phone's link both take.
    ("platform/link/src/lib.rs", 1),
    // GitHub's issues: searched for a problem, and one opened.
    ("platform/problems/engine/src/found.rs", 1),
    ("platform/problems/engine/src/issue.rs", 1),
    // What sharing sends, to PostHog.
    ("platform/sharing/engine/src/post.rs", 1),
    // Banda's releases on GitHub, and their files.
    ("platform/updates/engine/src/lib.rs", 2),
    ("platform/updates/engine/src/take.rs", 1),
];

#[test]
fn only_the_listed_parts_open_a_connection_out() {
    let found = counted(&[repository()], |_, _, code| connects(code));
    falls(found, CONNECTIONS_OUT, "what opens a connection out");
}

#[test]
fn the_count_sees_a_connection_out_and_no_comment_nor_test() {
    assert_eq!(connects("let s = TcpStream::connect(at).await?;"), 1);
    assert_eq!(connects("let c = banda_system::https::client()?;"), 1);
    assert_eq!(connects("use banda_system::https::{cause, client};"), 1);
    assert_eq!(connects("let e = banda_system::https::cause(&e);"), 0);
    assert_eq!(connects("let l = TcpListener::bind(at).await?;"), 0);
    assert_eq!(connects("let e = Endpoint::builder().bind().await?;"), 1);
    let code = "// TcpStream::connect(at)\n#[cfg(test)]\nmod tests {\n    fn t() { TcpStream::connect(at); }\n}\nTcpStream::connect(at);";
    assert_eq!(connects(code), 1);
}

/// The lines of each block `header` opens in `code`, the trait, `impl`
/// or struct whose first line starts so, at its own depth: what a nested
/// body holds is left out, as are comments and tests. None when no line
/// starts so: a block renamed counts naught, which its ceiling fails.
fn blocks(code: &str, header: &str) -> Vec<String> {
    let (mut depth, mut kept) = (0isize, Vec::new());
    for line in cut::plain(code) {
        let starts = line.trim_start().starts_with(header);
        if depth == 1 {
            kept.push(line.trim().to_owned());
        }
        if depth > 0 || starts {
            depth += line.matches('{').count() as isize - line.matches('}').count() as isize;
        }
    }
    kept
}

/// How many methods the blocks `header` opens in `code` have, each
/// `impl` of a type counted: every `fn` of a trait, or the public ones of
/// an `impl` when `public` says so. Naught when none opens.
fn methods(code: &str, header: &str, public: bool) -> usize {
    (blocks(code, header).iter())
        .map(|line| cut::unveiled(line))
        .filter(|(open, _)| *open || !public)
        .filter(|(_, rest)| {
            let rest = rest.strip_prefix("async ").unwrap_or(rest);
            rest.starts_with("fn ")
        })
        .count()
}

/// How many fields the struct `header` opens in `code` has.
fn fields(code: &str, header: &str) -> usize {
    (blocks(code, header).iter())
        .filter(|line| {
            let (_, rest) = cut::unveiled(line);
            let name = rest.split(':').next().unwrap_or_default();
            !name.is_empty()
                && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
                && rest[name.len()..].starts_with(": ")
        })
        .count()
}

/// What a module's author faces (the deep refactor plan's §7, row 6): the
/// methods of the trait `Module` and the public ones of `ModuleProject`,
/// in each of its `impl`s in the kernel, and the fields of `Call` and
/// `Caller`. Each is held at its ceiling, so a fall fails too and lowers
/// it. A widening rises only by a commit's
/// trailer `List-Raise: <name>, <Roma's word>`. Where a standing ADR Roma
/// accepted asks for it (as ADR 0179's members and role may widen
/// `Caller`), the ADR is that word: `List-Raise: <name>, ADR <n>,
/// accepted by Roma <date>`. A widening no accepted ADR asks for needs
/// Roma's own word.
// list: kernel-module-methods
const MODULE_METHODS: usize = 26;
// list: kernel-module-project-methods
const MODULE_PROJECT_METHODS: usize = 51;
// list: kernel-call-fields
const CALL_FIELDS: usize = 12;
// list: kernel-caller-fields
const CALLER_FIELDS: usize = 9;

#[test]
fn what_a_modules_author_faces_does_not_widen() {
    let source = |file: &str| std::fs::read_to_string(repository().join(file)).unwrap();
    let (module, access) = (
        source("kernel/src/module.rs"),
        source("kernel/src/access.rs"),
    );
    let project: usize = counted(&[repository().join("kernel/src")], |_, _, code| {
        methods(code, "impl ModuleProject {", true)
    })
    .values()
    .sum();
    for (name, counted, ceiling) in [
        (
            "kernel-module-methods",
            methods(&module, "pub trait Module:", false),
            MODULE_METHODS,
        ),
        (
            "kernel-module-project-methods",
            project,
            MODULE_PROJECT_METHODS,
        ),
        (
            "kernel-call-fields",
            fields(&module, "pub struct Call {"),
            CALL_FIELDS,
        ),
        (
            "kernel-caller-fields",
            fields(&access, "pub struct Caller {"),
            CALLER_FIELDS,
        ),
    ] {
        assert!(
            counted <= ceiling,
            "{name} is {counted}, over its ceiling {ceiling}: raise it, and a \
             commit's trailer says `List-Raise: {name}, <Roma's word>`"
        );
        assert_eq!(
            counted, ceiling,
            "{name} fell to {counted}: lower its ceiling to that"
        );
    }
}

#[test]
fn the_width_counts_a_blocks_own_members_and_no_comment_nor_test() {
    let code = "pub trait Module: Send {\n    /// fn said(&self);\n    fn name(&self) -> &str;\n    async fn call(&self) {\n        fn inner() {}\n    }\n    #[cfg(test)]\n    fn tried(&self);\n}\nimpl Module {\n    pub fn open(&self) {}\n    fn shut(&self) {}\n    pub(crate) fn kept(&self) {}\n}\npub struct Call {\n    a: u8,\n    /// b: u8,\n    pub c: Option<String>,\n    #[cfg(test)]\n    d: u8,\n}";
    assert_eq!(methods(code, "pub trait Module:", false), 2);
    assert_eq!(methods(code, "impl Module {", true), 1);
    assert_eq!(fields(code, "pub struct Call {"), 2);
    // A second `impl` of the type widens it too.
    let more = format!("{code}\nimpl Module {{\n    pub fn more(&self) {{}}\n}}");
    assert_eq!(methods(&more, "impl Module {", true), 2);
}

/// How many names `code` shows outside its tests, comments and strings:
/// each item, method, field or module written `pub `, wherever on its
/// line, and each name a `pub use` re-exports, one by one in a group. A
/// re-export of the file's own child module (`self::`, or a `mod` it
/// declares) is not counted again, as the child's own items are. A
/// macro's items count once, where the macro is written. `pub(crate)`, `pub(super)` and `pub(in …)` stay
/// inside the crate, and are not counted. A `pub` item of a private
/// module no one re-exports counts too: the count is what a module could
/// show, an upper bound, which suits a list that only falls.
fn pub_items(code: &str) -> usize {
    let lines = cut::plain(code);
    let children: Vec<&str> = (lines.iter())
        .filter_map(|line| {
            let (_, line) = cut::unveiled(cut::after_attributes(line));
            let name = line.strip_prefix("mod ")?;
            Some(name.trim_end_matches([';', '{', ' ']))
        })
        .collect();
    let text = lines.join("\n");
    let mut shown = 0;
    for (at, _) in text.match_indices("pub") {
        let after = &text[at + 3..];
        if text[..at].ends_with(|c: char| c.is_alphanumeric() || c == '_')
            || !after.starts_with(char::is_whitespace)
        {
            continue;
        }
        let Some(used) = after.trim_start().strip_prefix("use ") else {
            shown += 1;
            continue;
        };
        let path = used.split(';').next().unwrap_or_default();
        let first = path.split("::").next().unwrap_or_default().trim();
        if first == "self" || children.contains(&first) {
            continue;
        }
        shown += (path.split(['{', '}', ',']))
            .map(str::trim)
            .filter(|leaf| !leaf.is_empty() && !leaf.ends_with("::"))
            .count();
    }
    shown
}

/// Each kernel module's surface, by module and the names it shows
/// (#3168, Roma 2026-12-13): a module grows deeper, behind what it shows,
/// not wider. A module is a file of `kernel/src` or `kernel/base/src` with
/// the folder of its children, so a split that shows no more leaves it
/// alone, and one that shows more rises it. A list that only falls.
// list: kernel-pub-items
const PUB_ITEMS: &[(&str, usize)] = &[
    ("kernel/base/src/ids", 4),
    ("kernel/base/src/lib", 3),
    ("kernel/base/src/refusal", 20),
    ("kernel/src/access", 34),
    ("kernel/src/api", 14),
    ("kernel/src/apps", 4),
    ("kernel/src/backup", 29),
    ("kernel/src/copies", 32),
    ("kernel/src/cursors", 8),
    ("kernel/src/devices", 57),
    ("kernel/src/environment", 25),
    ("kernel/src/error", 4),
    ("kernel/src/events", 17),
    ("kernel/src/export", 1),
    ("kernel/src/fence", 8),
    ("kernel/src/foreign", 5),
    ("kernel/src/handed", 6),
    ("kernel/src/hands", 10),
    ("kernel/src/held", 1),
    ("kernel/src/ids", 10),
    ("kernel/src/kernel", 37),
    ("kernel/src/lib", 30),
    ("kernel/src/listens", 5),
    ("kernel/src/members", 17),
    ("kernel/src/methods", 52),
    ("kernel/src/module", 32),
    ("kernel/src/named", 7),
    ("kernel/src/outbox", 22),
    ("kernel/src/passes", 4),
    ("kernel/src/peers", 25),
    ("kernel/src/project", 116),
    ("kernel/src/projects", 18),
    ("kernel/src/pty", 16),
    ("kernel/src/reach", 8),
    ("kernel/src/registry", 8),
    ("kernel/src/router", 10),
    ("kernel/src/scopes", 20),
    ("kernel/src/sign", 16),
    ("kernel/src/store", 15),
    ("kernel/src/tables", 5),
    ("kernel/src/window", 8),
    ("kernel/src/working", 10),
];

/// The system layer's surface (#3391), by module as the kernel's is: it
/// came out of the kernel whole, so it starts at what it showed there,
/// and only falls.
// list: system-pub-items
const SYSTEM_PUB_ITEMS: &[(&str, usize)] = &[
    ("kernel/system/src/gh", 5),
    ("kernel/system/src/host", 65),
    ("kernel/system/src/https", 2),
    ("kernel/system/src/lib", 14),
    ("kernel/system/src/processes", 6),
    ("kernel/system/src/started", 15),
    ("kernel/system/src/watching", 9),
];

/// The names each module of `folders` shows, by module: a file with the
/// folder of its children.
fn shown(folders: &[&str]) -> BTreeMap<String, usize> {
    let folders: Vec<PathBuf> = folders
        .iter()
        .map(|folder| repository().join(folder))
        .collect();
    let mut found = BTreeMap::new();
    for (file, shown) in counted(&folders, |_, _, code| pub_items(code)) {
        let (folder, rest) = file.split_at(file.find("/src/").unwrap() + 5);
        let module = rest.split(['/', '.']).next().unwrap();
        *found.entry(format!("{folder}{module}")).or_default() += shown;
    }
    found
}

#[test]
fn the_kernels_modules_show_no_more_than_the_list_holds() {
    let found = shown(&["kernel/src", "kernel/base/src"]);
    falls(found, PUB_ITEMS, "the names the kernel's modules show");
}

#[test]
fn the_system_layers_modules_show_no_more_than_the_list_holds() {
    let found = shown(&["kernel/system/src"]);
    falls(
        found,
        SYSTEM_PUB_ITEMS,
        "the names the system layer's modules show",
    );
}

#[test]
fn a_pub_item_counts_once_and_no_narrower_one_nor_test() {
    let code = "pub struct Open {\n    pub name: String,\n    pub(crate) kept: u8,\n    #[serde(default)] pub said: bool,\n}\nimpl Open {\n    pub fn new() -> Self {}\n    pub(super) fn inner() {}\n    fn own() {}\n}\npub use crate::Other;\n// pub fn said() {}\nconst TEXT: &str = \"\n pub fn not() {}\n\";\n#[cfg(test)]\nmod tests {\n    pub fn tried() {}\n}";
    assert_eq!(pub_items(code), 5);
    // Each name of a group, and each `pub` of a line.
    let group = "pub use backup::{\n    Contents, FORMAT,\n    held::{Held, Kept},\n};\nstruct Two { pub a: u8, pub b: u8 }";
    assert_eq!(pub_items(group), 6);
    // A child's re-export is the child's own count.
    let split = "mod kept;\npub mod open;\npub use kept::{a, b};\npub use self::open::c;";
    assert_eq!(pub_items(split), 1);
    // A word that holds `pub`, and `pub` with no space after it.
    assert_eq!(pub_items("fn publish() {}\nlet republic = 1;"), 0);
}

/// How often `code` writes to the file system: it writes, makes, removes,
/// renames or copies a file or a folder, by std's `fs::` or tokio's, opens
/// one to write (`File::create`, `OpenOptions`, `File::options`), or
/// links one (`symlink`, but not `is_symlink`); or by a crate that does
/// so: tar unpacks (not a type's own `unpack`), SQLite opens a database
/// to write, rustix makes, renames, links or unlinks by a folder's
/// handle, tempfile makes a file or a folder or puts one in its place,
/// trash moves, restores or empties. Each needle is a call, so each place
/// counts once. Its `.keep()` is none: a file kept counts where it is
/// made, and a connection is kept so too.
fn writes(code: &str) -> usize {
    let needles = [
        "fs::write(",
        "fs::create_dir(",
        "fs::create_dir_all(",
        "fs::remove_file(",
        "fs::remove_dir(",
        "fs::remove_dir_all(",
        "fs::rename(",
        "fs::copy(",
        "File::create(",
        "File::create_new(",
        "File::options(",
        "OpenOptions::new(",
        "DirBuilder::new(",
        "symlink(",
        "symlink_file(",
        "symlink_dir(",
        ".unpack(",
        ".unpack_in(",
        "Connection::open(",
        "VACUUM INTO",
        "mkdirat(",
        "renameat(",
        "renameat_with(",
        "fs::linkat(",
        "unlinkat(",
        "tempdir(",
        "tempdir_in(",
        "TempDir::new(",
        "TempDir::new_in(",
        "TempDir::with_",
        "tempfile(",
        "tempfile_in(",
        "NamedTempFile::new(",
        "NamedTempFile::new_in(",
        ".persist(",
        ".persist_noclobber(",
        "trash::delete(",
        "trash::delete_all(",
        "os_limited::restore_all(",
        "os_limited::purge_all(",
    ];
    let lines = cut::code(code);
    holds(&lines, &needles) - holds(&lines, &["is_symlink(", "self.unpack("])
}

/// Where Rust outside a `tests/` writes files, by file and how often (the
/// deep refactor plan's §7, row 1): a module writes only under the folder
/// the kernel gave it, and these are where each writes today, with one
/// reason for each folder. A list that only falls.
// list: kernel-file-writes
const FILE_WRITES: &[(&str, usize)] = &[
    // The agents module: in its data and config, a Thread's images, offers,
    // modes and titles, and a Task carried to another machine.
    ("apps/agents/engine/src/chosen_modes.rs", 2),
    ("apps/agents/engine/src/images.rs", 3),
    ("apps/agents/engine/src/offers.rs", 2),
    ("apps/agents/engine/src/standing.rs", 1),
    ("apps/agents/engine/src/titles.rs", 1),
    ("apps/agents/engine/src/to_machine.rs", 13),
    // The browser module: the Chromium it downloads and unpacks.
    ("apps/browser/engine/src/chromium.rs", 6),
    // The files module: the Person's own files, as they ask, written whole
    // or not at all, and to the Trash and back, what is carried from
    // another machine, and its small pictures.
    ("apps/files/engine/src/carried.rs", 3),
    ("apps/files/engine/src/lib.rs", 1),
    ("apps/files/engine/src/ops.rs", 11),
    ("apps/files/engine/src/thumb.rs", 4),
    ("apps/files/engine/src/trashcan.rs", 3),
    ("apps/files/engine/src/write.rs", 7),
    // The git module: a Project's work tree, its Copies and its index, as
    // git would, and a message's file for git to read.
    ("apps/git/engine/src/copy.rs", 5),
    ("apps/git/engine/src/folder.rs", 2),
    ("apps/git/engine/src/index.rs", 2),
    ("apps/git/engine/src/repo.rs", 1),
    ("apps/git/engine/src/rewind.rs", 3),
    ("apps/git/engine/src/stage.rs", 1),
    // The terminal module: its shell integration's files.
    ("apps/terminal/engine/src/shell.rs", 2),
    // The engine's build: the list of its parts, in Cargo's `OUT_DIR`.
    ("engine/build.rs", 1),
    // The engine: its state (the lock, its runs, its children, `banda`'s
    // link), its service's unit, `banda export`'s and `banda app`'s
    // folders, the fence's folders and the window's pipe.
    ("engine/src/app.rs", 1),
    ("engine/src/children.rs", 1),
    ("engine/src/control.rs", 1),
    ("engine/src/export.rs", 2),
    ("engine/src/fence.rs", 1),
    ("engine/src/places.rs", 3),
    ("engine/src/run.rs", 1),
    ("engine/src/serve.rs", 2),
    ("engine/src/service/launchd.rs", 7),
    ("engine/src/service/unit_file.rs", 4),
    ("engine/src/window/windows.rs", 1),
    // The kernel: the folders it gives each Project and module, a
    // Project's database, its file unpacked, the passes, older engines'
    // data moved once, a store as it was before an update's steps
    // (#3215), and the host's writes the rest take.
    ("kernel/src/backup.rs", 2),
    ("kernel/system/src/host.rs", 9),
    ("kernel/system/src/host/beneath.rs", 5),
    // The pieces of a file another machine sends here: a Project's move, a
    // Task's carry, a file's copy (#3597).
    ("kernel/system/src/host/pieces.rs", 1),
    ("kernel/src/old.rs", 5),
    ("kernel/src/passes.rs", 4),
    ("kernel/src/project.rs", 8),
    ("kernel/src/projects.rs", 5),
    ("kernel/src/scopes.rs", 4),
    ("kernel/src/sign.rs", 1),
    ("kernel/src/store.rs", 3),
    // The apps module: the Apps installed from a folder or a repository,
    // and a new App's folder.
    ("platform/apps/engine/src/installed.rs", 9),
    ("platform/apps/engine/src/new.rs", 2),
    // The environments: a Project's holes made before the fence, and the
    // terminals' holder's socket.
    ("platform/environments/src/fenced.rs", 1),
    ("platform/environments/src/hold/server.rs", 2),
    ("platform/environments/src/hold/start.rs", 1),
    // The fence: the folders and files it mounts over.
    ("platform/fence/src/linux/launch.rs", 4),
    // git's own: a shadow repository and the files it is run with.
    ("platform/git-cli/src/lib.rs", 9),
    // The Harnesses: their accounts' homes, secrets and shadows, and a
    // turn's recording.
    // With the marker that Omarchy's Accounts were adopted, moved from
    // engine/src/serve.rs (ADR 0158, decision 2).
    ("platform/harnesses/engine/src/accounts/mod.rs", 2),
    ("platform/harnesses/engine/src/accounts/profiles.rs", 8),
    ("platform/harnesses/engine/src/accounts/secrets.rs", 5),
    ("platform/harnesses/engine/src/record.rs", 2),
    ("platform/harnesses/engine/src/shadow.rs", 13),
    // The machines module: machine.toml.
    ("platform/machines/engine/src/lib.rs", 1),
    // The network module: its log's copy as a network is left, a push
    // not read, and the file that says where its door is served.
    ("platform/network/engine/src/joining.rs", 1),
    ("platform/network/engine/src/push.rs", 1),
    ("platform/network/engine/src/served.rs", 1),
    // The problems module: the engine's last panics.
    ("platform/problems/engine/src/panics.rs", 4),
    // The screen module: a picture of the screen, kept.
    ("platform/screen/engine/src/lib.rs", 3),
    ("platform/screen/engine/src/portal.rs", 1),
    // The settings: each part's settings file.
    ("platform/settings/engine/src/accounts.rs", 3),
    ("platform/settings/engine/src/lib.rs", 2),
    ("platform/settings/engine/src/module.rs", 1),
    ("platform/settings/engine/src/write.rs", 5),
    // The sharing module: this machine's ID for what it sends.
    ("platform/sharing/engine/src/lib.rs", 3),
    // The Banda skill, written for an Agent to read.
    ("platform/skill/build.rs", 2),
    ("platform/skill/src/lib.rs", 3),
    // The updates module: a release taken, and what `banda-update` keeps
    // beside the engine's copies.
    ("platform/updates/engine/src/guard.rs", 2),
    ("platform/updates/engine/src/lib.rs", 6),
    ("platform/updates/engine/src/take.rs", 11),
    // The fake agent's files: a test's tool.
    ("tools/fake-agent/src/crew.rs", 2),
    ("tools/fake-agent/src/main.rs", 11),
    ("tools/fake-agent/src/subagents.rs", 3),
];

#[test]
fn only_the_listed_parts_write_files() {
    let found = counted(&[repository()], |_, _, code| writes(code));
    falls(found, FILE_WRITES, "what writes files");
}

#[test]
fn the_count_sees_a_write_and_no_comment_nor_test() {
    assert_eq!(writes("std::fs::write(&path, text)?;"), 1);
    assert_eq!(writes("tokio::fs::rename(&a, &b).await?;"), 1);
    assert_eq!(
        writes("fs::create_dir_all(&dir)?; fs::create_dir(&dir)?;"),
        2
    );
    assert_eq!(
        writes("let f = OpenOptions::new().append(true).open(p)?;"),
        1
    );
    assert_eq!(writes("std::os::unix::fs::symlink(&a, &b)?;"), 1);
    assert_eq!(writes("if path.is_symlink() {}"), 0);
    assert_eq!(writes("let text = std::fs::read_to_string(&path)?;"), 0);
    // A crate's writes: tar's, SQLite's, rustix's, tempfile's and trash's.
    assert_eq!(writes("entry.unpack(&to)?; self.unpack(file).await?;"), 1);
    assert_eq!(writes("let sql = Connection::open(path)?;"), 1);
    assert_eq!(writes("renameat_with(CWD, a, CWD, b, flags)?;"), 1);
    assert_eq!(
        writes("fs::linkat(&d, &a, &d, b, f)?; fs::unlinkat(&d, &a, f)?;"),
        2
    );
    assert_eq!(
        writes("let new = NamedTempFile::new_in(dir)?; new.persist(p)?;"),
        2
    );
    assert_eq!(writes("new.persist_noclobber(path)?;"), 1);
    assert_eq!(
        writes("TempDir::new()?; TempDir::new_in(d)?; TempDir::with_prefix(p)?;"),
        3
    );
    assert_eq!(writes("trash::delete(path)?;"), 1);
    let code = "// fs::write(p, t)\n#[cfg(test)]\nmod tests {\n    fn t() { fs::write(p, t); }\n}\nfs::remove_file(p);";
    assert_eq!(writes(code), 1);
}

/// How many lines of `code` read the home or the user's folders: by the
/// `dirs` crate, or by the variables `HOME` and `USERPROFILE`. A line is a
/// place, so `dirs::home_dir()` counts once.
fn reads_home(code: &str) -> usize {
    let needles = [
        "dirs::",
        "home_dir",
        "var(\"HOME\")",
        "var_os(\"HOME\")",
        "\"USERPROFILE\"",
    ];
    cut::code(code)
        .into_iter()
        .filter(|line| holds(&[line], &needles) > 0)
        .count()
}

/// The places port, `engine/src/places.rs` and its `places/`: where the
/// engine keeps things on this machine, found from the home and the
/// user's folders. It reads them; the rest asks it.
const PLACES_PORT: [&str; 2] = ["engine/src/places.rs", "engine/src/places/"];

/// Where Rust outside a `tests/` and [`PLACES_PORT`] reads the home or the
/// user's folders still, by file and how many lines (the deep refactor
/// plan's §7, row 3), with one reason for each folder. A list that only
/// falls.
// list: kernel-home-readers
const HOME_READERS: &[(&str, usize)] = &[
    // The agents module: a skill in the home's folder, among a session's
    // commands.
    ("apps/agents/engine/src/acp/options.rs", 1),
    // The browser module: the Person's Downloads, where a download goes.
    ("apps/browser/engine/src/machine.rs", 2),
    // The files module: the Person's home, Desktop and Downloads, where
    // a search looks, and the cache its small pictures go to.
    ("apps/files/engine/src/lib.rs", 1),
    ("apps/files/engine/src/places.rs", 2),
    ("apps/files/engine/src/thumb.rs", 1),
    // The terminal module: the home a terminal starts in.
    ("apps/terminal/engine/src/front.rs", 1),
    // The engine: the fence's view of the home, `~` in a path it is given,
    // and where launchd's and systemd's units go.
    ("engine/src/fence.rs", 4),
    ("engine/src/files.rs", 1),
    ("engine/src/service/launchd.rs", 1),
    ("engine/src/service/unit_file.rs", 1),
    // The kernel: `~` in a new Project's path, and gh's config, which
    // says whose a folder's code is.
    ("kernel/src/foreign.rs", 1),
    ("kernel/system/src/gh.rs", 1),
    ("kernel/src/projects/folders.rs", 1),
    // The Harnesses: each one's home, CLI and journals in the Person's.
    ("platform/harnesses/engine/src/accounts/omarchy.rs", 1),
    ("platform/harnesses/engine/src/accounts/profiles.rs", 2),
    ("platform/harnesses/engine/src/accounts/sign_ins.rs", 1),
    ("platform/harnesses/engine/src/cli.rs", 2),
    ("platform/harnesses/engine/src/limits/claude.rs", 1),
    ("platform/harnesses/engine/src/shadow.rs", 1),
    ("platform/harnesses/engine/src/usage.rs", 1),
    // The theme: the system's own theme files, in the home's config.
    ("platform/theme/src/theme.rs", 1),
];

#[test]
fn only_the_places_port_reads_the_home_but_the_listed_parts() {
    let found = counted(&[repository()], |name, _, code| {
        match PLACES_PORT.iter().any(|port| name.starts_with(port)) {
            true => 0,
            false => reads_home(code),
        }
    });
    falls(found, HOME_READERS, "what reads the home");
}

#[test]
fn the_count_sees_the_home_read_and_no_comment_nor_test() {
    assert_eq!(reads_home("let home = dirs::home_dir()?;"), 1);
    assert_eq!(reads_home("let d = dirs::download_dir();"), 1);
    assert_eq!(reads_home("let h = std::env::var_os(\"HOME\");"), 1);
    assert_eq!(reads_home("let h = env::var(\"USERPROFILE\");"), 1);
    assert_eq!(reads_home("let h = places.root.join(\"x\");"), 0);
    let code = "// dirs::home_dir()\n#[cfg(test)]\nmod tests {\n    fn t() { dirs::home_dir(); }\n}\nlet h = dirs::home_dir();";
    assert_eq!(reads_home(code), 1);
}

/// How often `code` tells something by a message's words: what a refusal
/// is, as what else, is told by its code and its fields (P4-3, #3387).
fn reads_words(code: &str) -> usize {
    holds(
        &cut::code(code),
        &[
            ".message.starts_with(",
            ".message.ends_with(",
            ".message.contains(",
        ],
    )
}

/// Where Rust outside a `tests/` tells a message by its words, by file and
/// how often: each a fallback for a Stable that does not say the field,
/// marked `fallback: Stable <version>`, which `scripts/fallbacks.mjs`
/// says to remove once a newer Stable is out. A list that only falls.
// list: kernel-message-words
const MESSAGE_WORDS: &[(&str, usize)] = &[];

#[test]
fn nothing_is_told_by_a_messages_words_but_what_the_list_holds() {
    let found = counted(&[repository()], |_, _, code| reads_words(code));
    falls(found, MESSAGE_WORDS, "what tells a message by its words");
}

#[test]
fn the_count_sees_a_message_read_and_no_comment_nor_test() {
    assert_eq!(reads_words("if r.message.starts_with(\"No\") {}"), 1);
    assert_eq!(
        reads_words("r.message.ends_with(\".\") || r.message.contains(\"x\")"),
        2
    );
    assert_eq!(reads_words("if r.unknown.as_deref() == Some(\"x\") {}"), 0);
    let code = "// r.message.contains(\"x\")\n#[cfg(test)]\nmod tests {\n    fn t() { r.message.contains(\"x\"); }\n}\nr.message.contains(\"x\");";
    assert_eq!(reads_words(code), 1);
}

/// The Harnesses' registry, where each Harness Banda knows is a row.
const HARNESS_ROWS: &str = "platform/harnesses/engine/src/kinds.rs";

/// The IDs of the rows `code` holds: each `Row`'s field `id: "<id>",` on
/// a line of its own, read as text, its tests cut.
fn row_ids(code: &str) -> Vec<&str> {
    cut::code(code)
        .into_iter()
        .filter_map(|line| line.trim().strip_prefix("id: \"")?.strip_suffix("\","))
        .collect()
}

/// Each Harness's ID, read from its row in [`HARNESS_ROWS`]. Finding none
/// fails, so a row renamed cannot leave the check checking nothing.
fn harness_ids() -> Vec<String> {
    let rows = std::fs::read_to_string(repository().join(HARNESS_ROWS)).unwrap();
    let ids: Vec<String> = row_ids(&rows).into_iter().map(str::to_owned).collect();
    assert!(!ids.is_empty(), "{HARNESS_ROWS} has no row's `id`");
    ids
}

/// How often `code` names one of `ids` as a string of its own: `"<id>"`.
fn names_a_harness(code: &str, ids: &[String]) -> usize {
    let needles: Vec<String> = ids.iter().map(|id| format!("\"{id}\"")).collect();
    let needles: Vec<&str> = needles.iter().map(String::as_str).collect();
    holds(&cut::code(code), &needles)
}

/// Where a Harness may be named: the Harnesses' registry, the module
/// `platform/harnesses` whose rows say what differs between them, and
/// the adapter that speaks to each, `apps/agents/engine/src/acp.rs` and
/// its `acp/`.
const HARNESS_PLACES: [&str; 3] = [
    "platform/harnesses/",
    "apps/agents/engine/src/acp.rs",
    "apps/agents/engine/src/acp/",
];

/// Where Rust outside a `tests/` and [`HARNESS_PLACES`] names a Harness
/// by its ID, by file and how often (the deep refactor plan's §7, row 5):
/// the rest asks the registry, so a Harness added is a row and not a hunt.
/// A list that only falls.
// list: kernel-harness-names
const HARNESS_NAMES: &[(&str, usize)] = &[
    // Codex keeps every MCP tool, known by the name its client says in
    // `initialize`.
    ("engine/src/mcp.rs", 1),
    // The sample of what sharing sends: Threads counted by Harness.
    ("platform/sharing/engine/src/events.rs", 2),
    // The fake agent's words for a sub-agent: a test's tool.
    ("tools/fake-agent/src/subagents.rs", 2),
];

#[test]
fn a_harness_is_named_only_in_its_registry_and_adapter_but_the_listed_parts() {
    let ids = harness_ids();
    let found = counted(&[repository()], |name, _, code| {
        match HARNESS_PLACES.iter().any(|place| name.starts_with(place)) {
            true => 0,
            false => names_a_harness(code, &ids),
        }
    });
    falls(found, HARNESS_NAMES, "what names a Harness");
}

#[test]
fn the_count_sees_a_harness_named_and_no_comment_nor_test() {
    let ids = ["ant".to_owned(), "bee".to_owned()];
    assert_eq!(
        names_a_harness(r#"if id == "ant" || id == "bee" {}"#, &ids),
        2
    );
    assert_eq!(
        names_a_harness(r#"let a = "ant-2"; let b = "beetle";"#, &ids),
        0
    );
    let code =
        "// \"ant\"\n#[cfg(test)]\nmod tests {\n    fn t() { \"bee\"; }\n}\nlet a = \"ant\";";
    assert_eq!(names_a_harness(code, &ids), 1);
    let rows = "const A: Row = Row {\n    id: \"ant\",\n    home: \"ANT_HOME\",\n};";
    assert_eq!(row_ids(rows), ["ant"]);
}

/// The modules `lib` declares, as files, sorted, against the lines of
/// the "Its files" table of `readme`, in order, and no other.
fn has_its_line(lib: &str, readme: &str, least: usize) {
    let read = |name: &str| std::fs::read_to_string(repository().join(name)).unwrap();
    let mut modules: Vec<String> = read(lib)
        .lines()
        .filter_map(|line| cut::unveiled(line).1.strip_prefix("mod "))
        .filter_map(|rest| rest.strip_suffix(';'))
        .map(|name| format!("{name}.rs"))
        .collect();
    let page = read(readme);
    let (_, files) = page.split_once("\n## Its files\n").unwrap();
    let files = files.split("\n## ").next().unwrap();
    let lines: Vec<String> = files
        .lines()
        .filter_map(|line| line.strip_prefix("| `")?.split_once('`'))
        .map(|(name, _)| name.to_owned())
        .collect();
    assert!(modules.len() >= least, "{lib} declares its modules");
    modules.sort();
    assert_eq!(
        lines, modules,
        "{readme}'s \"Its files\" has a line for each module of {lib}, in order, and no other"
    );
}

/// Each module of `kernel/src/` has its line in `kernel/README.md`'s
/// "Its files", and each line there a module (R4-08): what a file of the
/// kernel holds is said in one place, so the map stays short. So for the
/// system layer's, in its own page.
#[test]
fn each_file_of_the_kernel_has_its_line() {
    has_its_line("kernel/src/lib.rs", "kernel/README.md", 35);
    has_its_line("kernel/system/src/lib.rs", "kernel/system/README.md", 6);
}

/// How often `code` implements a trait of the network module's crate:
/// by its path (`impl banda_network::…`), or by a name the file takes
/// from it (`use banda_network::…`, an alias too), but the one hello the
/// engine lends (`Hello`) and the session it answers (`Welcomed`).
fn implements_network(code: &str) -> usize {
    let lines = cut::code(code);
    let whole = lines.join("\n");
    let taken: Vec<&str> = (whole.split("use banda_network").skip(1))
        .flat_map(|rest| {
            rest.split(';')
                .next()
                .unwrap_or_default()
                .split(|c: char| !(c.is_alphanumeric() || c == '_'))
        })
        .filter(|name| !name.is_empty())
        .collect();
    // Each `impl` header whole, up to its body, as rustfmt may break it.
    let headers: Vec<String> = (whole.match_indices("impl"))
        .filter(|(at, _)| whole[..*at].ends_with(['\n', ' ']) || *at == 0)
        .map(|(at, _)| {
            let header = whole[at..].split('{').next().unwrap_or_default();
            header.split_whitespace().collect::<Vec<_>>().join(" ")
        })
        .collect();
    (headers.iter())
        .filter_map(|line| {
            let line = line.strip_prefix("impl")?;
            let line = line.strip_prefix(|c: char| c == ' ' || c == '<')?;
            let (named, _) = line.split_once(" for ")?;
            let named = named.rsplit_once("> ").map_or(named, |(_, after)| after);
            let named = (named.strip_prefix("banda_network::"))
                .or_else(|| taken.contains(&named.split("::").next()?).then_some(named))?;
            (!["Hello", "Welcomed"].contains(&named)).then_some(named)
        })
        .count()
}

/// Where the engine implements a trait of the network module's other than
/// the hello it lends (#3045, 3b-2): the network module goes to other
/// machines by its one go, and the engine lends it only how to say hello.
/// A list that only falls.
// list: network-traits-in-engine
const NETWORK_TRAITS_IN_ENGINE: &[(&str, usize)] = &[
    // The network's log between its machines, which tells the kernel too
    // who the others are: it meets them by the one go already.
    ("engine/src/meet.rs", 1),
];

#[test]
fn the_engine_lends_the_network_module_its_hello_alone() {
    let engine = [repository().join("engine/src")];
    let found = counted(&engine, |_, _, code| implements_network(code));
    falls(
        found,
        NETWORK_TRAITS_IN_ENGINE,
        "what implements the network's traits",
    );
}

#[test]
fn the_count_sees_a_network_trait_implemented_and_not_the_hello() {
    let path = "impl banda_network::meeting::Doors for Doors {";
    assert_eq!(implements_network(path), 1);
    assert_eq!(
        implements_network("impl banda_network::Hello for Lent {"),
        0
    );
    let used = "use banda_network::{Coming, Hello, Welcomed};\nimpl Welcomed for Door {\nimpl Hello for Lent {";
    assert_eq!(implements_network(used), 0);
    let taken = "use banda_network::meeting;\nimpl meeting::Doors for X {";
    assert_eq!(implements_network(taken), 1);
    let alias = "use banda_network::{\n    meeting::Doors as Meets,\n};\nimpl Meets for X {";
    assert_eq!(implements_network(alias), 1);
    assert_eq!(
        implements_network("impl Doors for X {"),
        0,
        "not the network's"
    );
    let split = "impl<T: Send + Sync + 'static> banda_network::meeting::Doors\n    for Doors<T>\n{";
    assert_eq!(implements_network(split), 1);
    let test = "#[cfg(test)]\nmod tests {\n    impl banda_network::meeting::Doors for X {}\n}";
    assert_eq!(implements_network(test), 0);
}

/// Where the engine's Rust names a pull request's or an issue's path on a
/// forge, outside `platform/forge`, by file and how often (#3484): that
/// crate alone reads and writes their one form, so two spellings of one
/// subject never meet. A grep of a page's path, so it holds the plain
/// roads, not GitHub's API's. A list that only falls.
// list: forge-path-elsewhere
const FORGE_PATH_ELSEWHERE: &[(&str, usize)] = &[
    // `"pull"` is git's own command, which they run.
    ("apps/git/engine/src/act.rs", 1),
    ("apps/git/engine/src/run.rs", 1),
    // Banda's own issues, by GitHub's API and its new-issue page: Banda's
    // repository, never a Project's reference.
    ("platform/problems/engine/src/found.rs", 1),
    ("platform/problems/engine/src/issue.rs", 3),
];

#[test]
fn only_the_forge_crate_names_a_pull_request_s_or_an_issue_s_path() {
    let roots = (["apps", "platform", "engine/src"]
        .iter()
        .chain(&KERNEL_SOURCES))
    .map(|root| repository().join(root))
    .collect::<Vec<_>>();
    let parts = ["/pull/", "/issues", "\"pull\"", "\"issues\""];
    let found = counted(&roots, |name, _, code| {
        match name.starts_with("platform/forge/") {
            true => 0,
            false => holds(&cut::spoken(code), &parts),
        }
    });
    falls(
        found,
        FORGE_PATH_ELSEWHERE,
        "what names a forge page's path outside platform/forge",
    );
}

/// Where the engine's Rust names `cli-hosts.json`, by file and how often
/// (#3380, E): what a `banda` from before kept of each machine it paired
/// at, which this machine's engine keeps now, as it keeps the window's. It
/// is read once, to hand it to the engine, and by `--host` on an engine
/// from before E, and written no more. A list that only falls, to none
/// once no Banda from before E is gone back to.
// list: cli-hosts-named
const CLI_HOSTS_NAMED: &[(&str, usize)] = &[
    // The move to the engine, and the door through ssh an engine from
    // before E leaves the CLI.
    ("engine/src/there.rs", 1),
];

#[test]
fn only_the_cli_s_move_names_cli_hosts_json() {
    let roots = (["apps", "platform", "engine/src"]
        .iter()
        .chain(&KERNEL_SOURCES))
    .map(|root| repository().join(root))
    .collect::<Vec<_>>();
    let found = counted(&roots, |_, _, code| {
        holds(&cut::spoken(code), &["cli-hosts.json"])
    });
    falls(found, CLI_HOSTS_NAMED, "what names cli-hosts.json");
}

/// Where the network module's crate names iroh outside its relay's
/// adapter (`dialled.rs`, `relayed.rs`), by file and how often (#3045,
/// 3b-2): what crosses the relay is a pipe, and a key is the kernel's
/// bytes. A list that only falls.
// list: iroh-outside-adapter
const IROH_OUTSIDE_ADAPTER: &[(&str, usize)] = &[
    // The key a device's go keeps its state by.
    ("platform/network/engine/src/going.rs", 1),
    // The relay's endpoint, kept on `Paired`.
    ("platform/network/engine/src/lib.rs", 1),
    // A relay's address, read as iroh reads one.
    ("platform/network/engine/src/log.rs", 1),
];

#[test]
fn only_the_relay_s_adapter_names_iroh_in_the_network_module() {
    let network = [repository().join("platform/network/engine/src")];
    let adapter = ["dialled.rs", "relayed.rs"];
    let found = counted(&network, |name, _, code| {
        match adapter.iter().any(|file| name.ends_with(file)) {
            true => 0,
            false => holds(&cut::code(code), &["iroh::", "iroh_relay::"]),
        }
    });
    falls(
        found,
        IROH_OUTSIDE_ADAPTER,
        "what names iroh outside the relay's adapter",
    );
}

/// The one file of the engine's program that starts `ssh` (#3380): its
/// options, its script and where it goes are written once. What the
/// window's main starts yet is its own list, `starts-ssh`
/// (`client/desktop/src/architecture.test.ts`).
#[test]
fn only_the_network_s_ssh_rs_starts_ssh() {
    let roots = (["apps", "platform", "engine/src"]
        .iter()
        .chain(&KERNEL_SOURCES))
    .map(|root| repository().join(root))
    .collect::<Vec<_>>();
    let found = counted(&roots, |name, _, code| {
        match name == "platform/network/engine/src/ssh.rs" {
            true => 0,
            false => holds(&cut::spoken(code), &["Command::new(\"ssh\")"]),
        }
    });
    falls(found, &[], "what starts ssh outside the network's ssh.rs");
}
