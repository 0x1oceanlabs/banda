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

/// How many braces `line` opens and closes, but those in a string or a
/// character: `"{"` and `'}'` are none.
fn braces(line: &str) -> (usize, usize) {
    let (mut opens, mut closes) = (0, 0);
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' => {
                while let Some(c) = chars.next() {
                    match c {
                        '\\' => _ = chars.next(),
                        '"' => break,
                        _ => {}
                    }
                }
            }
            // A character, `'{'` or `'\n'`; a lifetime, `'a`, is left.
            '\'' => {
                let mut ahead = chars.clone();
                let quoted = match ahead.next() {
                    Some('\\') => ahead.find(|c| *c == '\'').is_some(),
                    Some(_) => ahead.next() == Some('\''),
                    None => false,
                };
                if quoted {
                    chars = ahead;
                }
            }
            '{' => opens += 1,
            '}' => closes += 1,
            _ => {}
        }
    }
    (opens, closes)
}

/// The lines of a file's code: comment lines are left out, and each item
/// under `#[cfg(test)]` or `#[cfg(all(test, …))]`, a test module or a
/// method or field only a test has, to its end. Unlike [`code_of`], what
/// follows a test-only item in the file is kept.
fn without_tests(code: &str) -> Vec<&str> {
    let mut kept = Vec::new();
    let mut lines = code
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"));
    while let Some(line) = lines.next() {
        let attribute = line.trim_start();
        if !(attribute.starts_with("#[cfg(test)]") || attribute.starts_with("#[cfg(all(test,")) {
            kept.push(line);
            continue;
        }
        // The item runs to the brace that closes its first, or to its
        // `;` or `,` when it opens none.
        let mut depth = 0;
        let mut opened = false;
        for line in std::iter::once(line).chain(lines.by_ref()) {
            let (opens, closes) = braces(line);
            depth += opens as isize - closes as isize;
            opened |= opens > 0;
            let end = line.trim_end();
            if (opened && depth <= 0) || (!opened && (end.ends_with(';') || end.ends_with(','))) {
                break;
            }
        }
    }
    kept
}

/// How often `lines` hold any of `needles`.
fn holds(lines: &[&str], needles: &[&str]) -> usize {
    lines
        .iter()
        .flat_map(|line| needles.iter().map(|needle| line.matches(needle).count()))
        .sum()
}

#[test]
fn a_test_item_is_cut_to_its_end_and_what_follows_it_is_kept() {
    let code = "fn a() {}\n// fn b() {}\n#[cfg(test)]\nfn c() {\n    let s = \"}\";\n}\nfn d() {}\n#[cfg(test)]\nmod tests;\nfn e() {}";
    assert_eq!(without_tests(code), ["fn a() {}", "fn d() {}", "fn e() {}"]);
    assert_eq!(braces(r#"let a = '{'; let b = "{"; fn f<'a>() {"#), (1, 0));
}

/// How often `code` makes a channel with no bound: tokio's
/// `unbounded_channel(` and std's `mpsc::channel()`, which takes no
/// capacity. A bounded one, `mpsc::channel(16)`, is not counted.
fn unbounded(code: &str) -> usize {
    holds(
        &without_tests(code),
        &["unbounded_channel(", "mpsc::channel()"],
    )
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
    // Each queue's commands, run one at a time, until P2-4.
    ("kernel/src/api.rs", 1),
    // What a watch of folders hears changed, to its hearer.
    ("kernel/src/watching.rs", 1),
    // An App worker's lines for one call, to that call.
    ("platform/apps/engine/src/worker.rs", 1),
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
    let code = "// mpsc::unbounded_channel()\n#[cfg(test)]\nmod tests {\n    fn t() { mpsc::channel(); }\n}\nlet (a, b) = mpsc::channel();";
    assert_eq!(unbounded(code), 1);
}

/// How often `code` opens a connection out of the machine: a TCP stream
/// or a UDP socket, a WebSocket it dials, an HTTP client it builds or
/// takes (the kernel's one, `banda_kernel::https::client`, once on each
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
    let lines = without_tests(code);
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
/// out and is not listed. A list that only falls.
// list: kernel-connections-out
const CONNECTIONS_OUT: &[(&str, usize)] = &[
    // The engine's one HTTPS client, which the rest take.
    ("kernel/src/https.rs", 1),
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
    // The iroh endpoint that dials a relay and binds UDP (#2708).
    ("platform/network/engine/src/relayed.rs", 1),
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
    assert_eq!(connects("let c = banda_kernel::https::client()?;"), 1);
    assert_eq!(connects("use banda_kernel::https::{cause, client};"), 1);
    assert_eq!(connects("let e = banda_kernel::https::cause(&e);"), 0);
    assert_eq!(connects("let l = TcpListener::bind(at).await?;"), 0);
    assert_eq!(connects("let e = Endpoint::builder().bind().await?;"), 1);
    let code = "// TcpStream::connect(at)\n#[cfg(test)]\nmod tests {\n    fn t() { TcpStream::connect(at); }\n}\nTcpStream::connect(at);";
    assert_eq!(connects(code), 1);
}

/// The lines of the block `header` opens in `code`, the trait, `impl` or
/// struct whose first line starts so, at its own depth: what a nested
/// body holds is left out, as are comments and tests. None when no line
/// starts so, so a block renamed fails the count.
fn block<'a>(code: &'a str, header: &str) -> Option<Vec<&'a str>> {
    let mut lines = without_tests(code).into_iter();
    let first = lines.find(|line| line.trim_start().starts_with(header))?;
    let (opens, closes) = braces(first);
    let mut depth = opens as isize - closes as isize;
    let mut kept = Vec::new();
    for line in lines {
        if depth <= 0 {
            break;
        }
        if depth == 1 {
            kept.push(line.trim());
        }
        let (opens, closes) = braces(line);
        depth += opens as isize - closes as isize;
    }
    Some(kept)
}

/// The text of a member with its visibility taken off: `pub fn a` is
/// `fn a`, `pub(crate) b: u8` is `b: u8`. Whether it was public, too.
fn unveiled(line: &str) -> (bool, &str) {
    for prefix in ["pub(crate) ", "pub(super) ", "pub "] {
        if let Some(rest) = line.strip_prefix(prefix) {
            return (prefix == "pub ", rest);
        }
    }
    (false, line)
}

/// How many methods the block `header` opens in `code` has: every `fn`
/// of a trait, or the public ones of an `impl` when `public` says so.
fn methods(code: &str, header: &str, public: bool) -> usize {
    let lines = block(code, header).unwrap_or_else(|| panic!("no `{header}`"));
    lines
        .iter()
        .map(|line| unveiled(line))
        .filter(|(open, _)| *open || !public)
        .filter(|(_, rest)| {
            let rest = rest.strip_prefix("async ").unwrap_or(rest);
            rest.starts_with("fn ")
        })
        .count()
}

/// How many fields the struct `header` opens in `code` has.
fn fields(code: &str, header: &str) -> usize {
    let lines = block(code, header).unwrap_or_else(|| panic!("no `{header}`"));
    lines
        .iter()
        .filter(|line| {
            let (_, rest) = unveiled(line);
            let name = rest.split(':').next().unwrap_or_default();
            !name.is_empty()
                && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
                && rest[name.len()..].starts_with(": ")
        })
        .count()
}

/// What a module's author faces (the deep refactor plan's §7, row 6): the
/// methods of the trait `Module` and the public ones of `ModuleProject`,
/// and the fields of `Call` and `Caller`. Each is held at its ceiling, so
/// a fall fails too and lowers it. A widening rises only by a commit's
/// trailer `List-Raise: <name>, <Roma's word>`. Where a standing ADR Roma
/// accepted asks for it (as ADR 0179's members and role may widen
/// `Caller`), the ADR is that word: `List-Raise: <name>, ADR <n>,
/// accepted by Roma <date>`. A widening no accepted ADR asks for needs
/// Roma's own word.
// list: kernel-module-methods
const MODULE_METHODS: usize = 26;
// list: kernel-module-project-methods
const MODULE_PROJECT_METHODS: usize = 47;
// list: kernel-call-fields
const CALL_FIELDS: usize = 13;
// list: kernel-caller-fields
const CALLER_FIELDS: usize = 10;

#[test]
fn what_a_modules_author_faces_does_not_widen() {
    let source = |file: &str| std::fs::read_to_string(repository().join(file)).unwrap();
    let (module, project, access) = (
        source("kernel/src/module.rs"),
        source("kernel/src/project.rs"),
        source("kernel/src/access.rs"),
    );
    for (name, counted, ceiling) in [
        (
            "kernel-module-methods",
            methods(&module, "pub trait Module:", false),
            MODULE_METHODS,
        ),
        (
            "kernel-module-project-methods",
            methods(&project, "impl ModuleProject {", true),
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
}
