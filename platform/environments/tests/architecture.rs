//! Every program Banda runs for a Project starts in its environment (ADR
//! 0084, decision 4): no code of the engine but this crate starts a
//! process. What keeps Banda's books, or asks the host about itself, runs
//! on the host and executes nothing of a Project's; each file that starts
//! one is named here, with how many places start one and why, in a list
//! that only falls. The places counted are the starts, not the commands'
//! constructors: a command one function makes starts in every file that
//! runs it. A new one is either that, and named here, or it goes through
//! the Project's environment.
//!
//! And every program says whose it is where it is made (ADR 0083, decision
//! 1): a Harness's and its CLI's are ones to start behind the fence, the
//! Person's terminal and git act outside it. Each place that makes one is
//! named here with whose it makes ([`WHOSE`]).

#[path = "../../../kernel/tests/cut/mod.rs"]
mod cut;

use std::path::{Path, PathBuf};

/// What starts a process, as Rust's source says it: a command's own
/// starts, std's, tokio's and `async-process`'s (`spawn`, `output`,
/// `status`, and `exec` on Unix, each called with nothing, or `exec` by
/// its trait's path), the system layer's `Started::spawn`, which starts the
/// command it is given, and ACP's agent that starts its own. Counted where
/// a program starts, not where its command is made: a command one place
/// makes, as git's bookkeeping (`banda_git_cli::bookkeeping`), starts in
/// each file that runs it. A program on a terminal starts on `pts`, the
/// end of the terminal that is its own.
const STARTS: [&str; 9] = [
    ".spawn()",
    ".output()",
    ".status()",
    ".exec()",
    "CommandExt::exec(",
    "Started::spawn(",
    "AcpAgent",
    "pty_process::open",
    ".spawn(pts)",
];

/// What else has a `status()`, which starts nothing: an HTTP answer's, and
/// a process's that the host lists, by the names the engine gives them.
const STATUS_OF: [&str; 4] = ["response", "answer", "sent", "process"];

/// Where the engine starts a process on the host for no Project's
/// program: the file and how many places in it start one, each with why
/// above it.
// list: environments-program-starts
const ON_THE_HOST: [(&str, usize); 30] = [
    // Runs the engine's new copy in the engine's own place, with exec, once
    // it stopped to move onto it (ADR 0119, decision 3).
    ("engine/src/moving.rs", 1),
    // Runs a new copy of the engine it took, by its own path, with
    // --version, to check it says the version its feed named before it goes
    // into place (ADR 0119, decision 5).
    ("platform/updates/engine/src/take.rs", 1),
    // Runs banda-update, the updater's own program beside the engine's, to
    // look and take for the engine (ADR 0131, decision 2).
    ("platform/updates/engine/src/lib.rs", 1),
    // Starts banda-update as its own systemd unit or launchd job beside the
    // engine's, with systemctl, systemd-run or launchctl, and asks them
    // whether it is there still; resets the engine's unit that gave up, and
    // stops and starts the engine's copy before again where the new one did
    // not start (ADR 0131, decision 2).
    ("platform/updates/engine/src/daemon.rs", 6),
    // Asks the host's tailscale where it serves this machine's door, which
    // only this machine knows, for a window to hand that address to a device
    // it lets in (ADR 0124, decision 4), and the system which process
    // listens on a port here, so a line by ssh is that ssh's own (#3380).
    ("platform/network/engine/src/printed.rs", 1),
    // Runs the host's grim to take the picture of this machine's screen,
    // which is no Project's, for an Agent that asked to see it (ADR 0155,
    // decision 4; Roma, 2026-12-04).
    ("platform/screen/engine/src/take.rs", 1),
    // The one start under the system layer's `Started::spawn`, on Unix, which
    // every environment's program and Banda's bookkeeping git go through: a
    // process group of its own (ADR 0090, decision 3).
    ("kernel/system/src/started/unix.rs", 1),
    // The one start under the system layer's `Started::spawn`, on Windows: a Job
    // Object of its own (ADR 0090, decision 3).
    ("kernel/system/src/started/windows.rs", 1),
    // Starts and stops the engine itself as the session's systemd user unit,
    // and asks the login shell its PATH for it, as a client does before any
    // engine runs and as macOS's launchd job does as it starts (ADR 0086,
    // decision 1).
    ("engine/src/service.rs", 3),
    // Loads, asks after and stops the engine itself as macOS's launchd job
    // with the system's launchctl, and starts the job again in its own place
    // with the login shell's PATH (ADR 0086, decision 1).
    ("engine/src/service/launchd.rs", 2),
    // Reads a gateway's key the Person kept as a reference through their
    // password manager, 1Password's `op` or `pass`, as the Harness asks for
    // it (ADR 0078, decision 1).
    ("platform/harnesses/engine/src/accounts/secrets.rs", 1),
    // Opens Banda's own app, hidden, with the system's open, when the
    // engine's launchd job has none (ADR 0086, decision 4).
    ("engine/src/service/app.rs", 1),
    // Runs sudo on the Person's terminal for `banda browser setup`, and
    // pkexec for the setup the Person starts in the window, which asks in
    // the system's own dialog, to write the AppArmor profile Chromium's
    // sandbox needs: no Project's program, and never under an Agent's pass
    // (ADR 0132, decision 2).
    ("apps/browser/engine/src/chromium.rs", 2),
    // Starts the browser's driver, which Banda carries, on the engine's
    // Node, for the machine's tabs of every Project: Banda's own program,
    // which holds each Project's profile, its sign-ins, where no Agent's
    // program reaches them (ADR 0132, decisions 3 and 4).
    ("apps/browser/engine/src/driver.rs", 1),
    // Runs the Person's own ssh for their CLI, to pair it on another of
    // their machines and to carry that machine's door, for the CLI, for
    // the engine that brings a Task there as a guest and for the one that
    // brings the machine itself at the Person's gesture: no Project's
    // program, and never under an Agent's pass (ADR 0124, decision 6; ADR
    // 0125, decision 5; #3380).
    ("platform/network/engine/src/ssh.rs", 1),
    // Banda's own git bookkeeping, which runs no program a repository names
    // (ADR 0083, decision 5), behind the fence where it holds: asks git
    // whether it takes GIT_NO_LAZY_FETCH and reads the repository's config
    // before any bookkeeping git starts. An act the Person asks for is a
    // Program for the Project's environment.
    ("platform/git-cli/src/lib.rs", 2),
    // Starts the git module's bookkeeping git (`banda_git_cli`), on pipes,
    // for every git it runs as Banda's own (ADR 0083, decision 5).
    ("apps/git/engine/src/run.rs", 1),
    // Runs bookkeeping git (`banda_git_cli`) for what Files shows of a
    // file: its last commit (ADR 0083, decision 5).
    ("apps/files/engine/src/info.rs", 1),
    // Runs bookkeeping git (`banda_git_cli`) to ask which files a
    // repository ignores, for a folder's list (ADR 0083, decision 5).
    ("apps/files/engine/src/list.rs", 1),
    // Runs bookkeeping git (`banda_git_cli`) to read a repository's
    // remotes, for its pull requests (ADR 0083, decision 5).
    ("apps/pulls/engine/src/lib.rs", 1),
    // Runs bookkeeping git (`banda_git_cli`) to fetch an App from its
    // repository into a folder of its own (ADR 0083, decision 5).
    ("platform/apps/engine/src/fetched.rs", 1),
    // Reads the Person's GitHub token with their `gh` on macOS and Windows,
    // where Banda has no fence yet; on Linux the engine reads it where gh
    // keeps it, and runs no `gh` (ADR 0083).
    ("kernel/system/src/gh.rs", 1),
    // Reads pull requests from GitHub with the Person's `gh`, whose sign-in
    // stays on the host, where the fence does not hold; where it holds, it
    // asks GitHub's API itself (ADR 0084, decision 8; ADR 0083).
    ("apps/pulls/engine/src/github.rs", 1),
    // Lists the host's processes and what listens, on macOS, with `ps` and
    // `lsof`, to find the servers started in Banda (ADR 0044).
    ("apps/terminal/engine/src/servers.rs", 1),
    // Asks a Node on the host its version, for the adapters Banda carries,
    // which run on the host (ADR 0084, decision 5); where the fence holds,
    // only a Node only root changes is asked, and the adapters run behind
    // the fence (ADR 0083).
    ("platform/harnesses/engine/src/carried.rs", 1),
    // Reads Claude Code's sign-in from the macOS Keychain, for an account's
    // limits (ADR 0043).
    ("platform/harnesses/engine/src/limits/claude.rs", 1),
    // Asks the host what it is, once as the engine starts, for the
    // machine's own name and icon: `systemd-detect-virt` on Linux,
    // `scutil`, `pmset` and `sysctl` on macOS.
    ("platform/machines/engine/src/found.rs", 1),
    // Files a Problem in Banda's own repository with the Person's `gh`.
    ("platform/problems/engine/src/issue.rs", 1),
    // Asks fontconfig which font a family is.
    ("platform/theme/src/fonts.rs", 1),
    // Asks the desktop which wallpaper it shows.
    ("platform/theme/src/wallpaper.rs", 1),
];

/// This crate, the one place a Project's program starts.
const ENVIRONMENTS: &str = "platform/environments/src";

/// The kernel's constructors of a program, one for each `Whose`: only
/// these make one, and each gives it holes in the fence exactly when it is
/// one to start behind it.
const MADE_BY: [&str; 5] = ["harness", "harness_probe", "terminal", "act", "worker"];

/// What else code reaches through a program's type, which makes none.
const READ_BY: [&str; 2] = ["whose", "holes"];

/// The kernel's port, where each constructor is.
const PORT: &str = "kernel/src/environment.rs";

/// Where the engine makes a program, and whose: the file, the constructor
/// it calls there, how many places, and why. A Harness's process is one to
/// start behind the fence with its Project's holes, and its CLI asked
/// about itself with none; a terminal the Person opened and a git act they
/// asked for, outside it (ADR 0083, decision 1).
const WHOSE: [(&str, &str, usize, &str); 11] = [
    (
        "platform/apps/engine/src/worker.rs",
        "worker",
        1,
        "a program of an App from a folder, its worker or its MCP server: its code is an Agent's or another author's, so it starts behind the fence, with holes to read its own copy and, a worker, Banda's loop (ADR 0126, decision 3; ADR 0148, decision 5)",
    ),
    (
        "platform/harnesses/engine/src/accounts/mod.rs",
        "terminal",
        1,
        "Codex's and Grok's fixed device-code sign-in, initiated through the bounded Account contract and completed by the Person (ADR 0104)",
    ),
    (
        "platform/harnesses/engine/src/accounts/mod.rs",
        "act",
        1,
        "Codex's sign-in with the API key the Person typed, which it reads on its input (ADR 0078, decision 1)",
    ),
    (
        "apps/agents/engine/src/lib.rs",
        "harness",
        1,
        "`banda mcp`, which a Harness's process starts behind its own fence",
    ),
    (
        "apps/terminal/engine/src/terminal.rs",
        "terminal",
        1,
        "a terminal the Person opened",
    ),
    (
        "platform/git-cli/src/lib.rs",
        "act",
        1,
        "a git act the Person asked for, which runs the repository's hooks",
    ),
    (
        "platform/harnesses/engine/src/kinds.rs",
        "act",
        1,
        "a setup's installer, a Harness's vendor's own or Git's, which the Person asked for with Set up: it writes into the Person's folders or asks the system, which the fence would refuse (ADR 0140, decisions 3 and 5)",
    ),
    (
        "platform/harnesses/engine/src/cli.rs",
        "harness_probe",
        1,
        "asks a Harness's CLI its version",
    ),
    (
        "platform/harnesses/engine/src/limits/codex.rs",
        "harness_probe",
        1,
        "asks Codex's app-server an account's limits",
    ),
    (
        "platform/harnesses/engine/src/list.rs",
        "harness",
        1,
        "a Harness's process: a trusted Project's in its folder, each Project's with its holes, \
         the machine's with none",
    ),
    (
        "platform/harnesses/engine/src/list.rs",
        "terminal",
        1,
        "a Harness's sign-in, which the Person runs in a terminal",
    ),
];

fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The engine's Rust, by its path in the repository: every crate's
/// sources, but its tests and build scripts.
fn sources() -> Vec<String> {
    let root = repository();
    let mut folders: Vec<PathBuf> = ["kernel", "engine", "apps", "platform"]
        .iter()
        .map(|folder| root.join(folder))
        .collect();
    let mut found = Vec::new();
    while let Some(folder) = folders.pop() {
        let Ok(entries) = std::fs::read_dir(&folder) else {
            continue;
        };
        for entry in entries {
            let path = entry.unwrap().path();
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            if path.is_dir() {
                if !["tests", "node_modules", "target"].contains(&name.as_str()) {
                    folders.push(path);
                }
            } else if name.ends_with(".rs") && name != "build.rs" {
                let shown = path.strip_prefix(&root).unwrap();
                found.push(shown.to_string_lossy().into_owned());
            }
        }
    }
    found.sort();
    found
}

/// `code` as it runs, as the one cutter reads it, each line trimmed.
fn running(code: &str) -> String {
    (cut::code(code).into_iter())
        .map(str::trim)
        .flat_map(|line| [line, "\n"])
        .collect()
}

/// Whether `code` holds `name` at `at` as a name of its own, not as the
/// end of a longer one (`AvailableCommand::new(` is no command).
fn whole(code: &str, at: usize) -> bool {
    let before = code[..at].chars().next_back();
    !before.is_some_and(|c| c.is_alphanumeric() || c == '_')
}

/// Each place `code` starts a process, and where: one of [`STARTS`]. A
/// method's call follows whatever it is called on; a path or a type is a
/// name of its own.
fn places(code: &str) -> Vec<(usize, &'static str)> {
    let mut found = Vec::new();
    for start in STARTS {
        let places = (code.match_indices(start)).filter(|(at, _)| {
            let called = start.starts_with('.');
            (called || whole(code, *at)) && !(start == ".status()" && status_of(code, *at))
        });
        found.extend(places.map(|(at, _)| (at, start)));
    }
    found
}

/// What starts a process in `code`, each as [`places`] finds it.
fn starts(code: &str) -> Vec<&'static str> {
    (places(code).into_iter()).map(|(_, start)| start).collect()
}

/// Whether the `.status()` at `at` in `code` reads one of [`STATUS_OF`].
fn status_of(code: &str, at: usize) -> bool {
    STATUS_OF
        .iter()
        .any(|name| (code[..at].strip_suffix(name)).is_some_and(|before| whole(code, before.len())))
}

/// Whether what is at `place` in `code` is in the parentheses of a call of
/// `starting`, however deep.
fn at_the_door(code: &str, place: usize) -> bool {
    let mut closed = 0_usize;
    for (at, c) in code[..place].char_indices().rev() {
        match c {
            ')' => closed += 1,
            '(' if closed > 0 => closed -= 1,
            '(' if (code[..at].strip_suffix("starting"))
                .is_some_and(|before| whole(code, before.len())) =>
            {
                return true;
            }
            _ => {}
        }
    }
    false
}

/// Each start in `code`, a source's code with its strings blanked, on the
/// wrong side of the one door, `banda_system::host::starting`: outside it,
/// or a `Started::spawn(` in it, which goes through it itself and would wait
/// for itself. An `exec` takes this process's place, and starts none beside.
fn past_the_door(code: &str) -> Vec<&'static str> {
    (places(code).into_iter())
        .filter(|(_, start)| !start.contains("exec("))
        .filter(|&(at, start)| at_the_door(code, at) == (start == "Started::spawn("))
        .map(|(_, start)| start)
        .collect()
}

/// Whether `code` imports a command under another name, which this check
/// would not see make a process.
fn renames_a_command(code: &str) -> bool {
    renames(code, "Command")
}

/// Whether `code` calls `name` another: `use … name as …`, or
/// `type … = name`.
fn renames(code: &str, name: &str) -> bool {
    let imported = format!("{name} as ");
    let imports = (code.match_indices(&imported)).any(|(at, _)| whole(code, at));
    let aliases = code.lines().any(|line| {
        let typed = line.match_indices("type ").find(|(at, _)| whole(line, *at));
        typed.is_some_and(|(at, _)| {
            let aliased = line[at..].split_once('=').map(|(_, aliased)| aliased);
            aliased.is_some_and(|aliased| names(aliased, name))
        })
    });
    imports || aliases
}

/// Whether `code` says `name` as a whole name of its own.
fn names(code: &str, name: &str) -> bool {
    (code.match_indices(name)).any(|(at, _)| whole(code, at) && ends(code, at + name.len()))
}

/// Whether a name in `code` ends at `at`, as no name goes on there.
fn ends(code: &str, at: usize) -> bool {
    let next = code[at..].chars().next();
    !next.is_some_and(|c| c.is_alphanumeric() || c == '_')
}

/// Each name `code` reaches through a program's type, `Program::name` or
/// `<Program>::name`, called or not.
fn through_program(code: &str) -> Vec<&str> {
    let mut reached = Vec::new();
    for path in ["Program::", "<Program>::"] {
        for (at, _) in code.match_indices(path).filter(|(at, _)| whole(code, *at)) {
            let rest = &code[at + path.len()..];
            let end = (rest.char_indices())
                .find(|&(at, _)| ends(rest, at))
                .map_or(rest.len(), |(at, _)| at);
            reached.push(&rest[..end]);
        }
    }
    reached
}

#[test]
#[cfg_attr(
    windows,
    ignore = "it reads the sources by their Unix paths, the same on every platform: Linux checks them"
)]
fn only_an_environment_starts_a_projects_program() {
    let root = repository();
    let files = sources();
    assert!(files.iter().any(|file| file.starts_with(ENVIRONMENTS)));
    for file in &files {
        if file.starts_with(ENVIRONMENTS) {
            continue;
        }
        let code = running(&std::fs::read_to_string(root.join(file)).unwrap());
        assert!(
            !renames_a_command(&code),
            "{file} imports a command under another name: name it as it is, so this check sees \
             where a process is made"
        );
        let started = starts(&code);
        let named = ON_THE_HOST
            .iter()
            .find(|(on_the_host, _)| on_the_host == file);
        let allowed = named.map_or(0, |(_, places)| *places);
        assert!(
            started.len() <= allowed,
            "{file} starts a process ({started:?}) in {} places, {allowed} named: a program for \
             a Project starts through its environment (ModuleProject::environment, ADR 0084); \
             one on the host for Banda's own books is named in ON_THE_HOST, with why, and that \
             list only falls",
            started.len()
        );
    }
}

/// No two programs start at once on macOS, where one would take a copy of
/// a pipe made for the other and hold its end up (#5351): each start of the
/// engine's, `banda-environments`' too, is in `starting(…)`.
#[test]
fn each_program_starts_through_the_one_door() {
    let root = repository();
    for file in sources() {
        let code = std::fs::read_to_string(root.join(&file)).unwrap();
        // Few hold any, and cutting them all takes long.
        if places(&code).is_empty() {
            continue;
        }
        let past = past_the_door(&cut::plain(&code).join("\n"));
        assert!(
            past.is_empty(),
            "{file} starts a program past the one door ({past:?}): start it in \
             `banda_system::host::starting(|| …)` and wait for it outside. `Started::spawn` goes \
             through it itself, and stands in none"
        );
    }
}

/// A place named that no longer starts as many is named anew, so the list
/// falls with it.
#[test]
fn each_place_on_the_host_still_starts_what_it_names() {
    let root = repository();
    for (file, places) in ON_THE_HOST {
        let code = std::fs::read_to_string(root.join(file))
            .unwrap_or_else(|_| panic!("{file} is gone: take it from ON_THE_HOST"));
        let started = starts(&running(&code)).len();
        assert_eq!(
            started, places,
            "{file} starts a process in {started} places now, not {places}: say so in \
             ON_THE_HOST, or take it from there"
        );
    }
}

/// Each place a program is made says whose it is, as named in [`WHOSE`]:
/// a new one is named there, with whose it makes and why.
#[test]
#[cfg_attr(
    windows,
    ignore = "it reads the sources by their Unix paths, the same on every platform: Linux checks them"
)]
fn each_program_says_whose_it_is_where_it_is_made() {
    let root = repository();
    let files = sources();
    assert!(files.iter().any(|file| file == PORT));
    for file in files.iter().filter(|file| *file != PORT) {
        let code = running(&std::fs::read_to_string(root.join(file)).unwrap());
        assert!(
            !renames(&code, "Program"),
            "{file} calls Program another name: name it as it is, so this check sees whose \
             program it makes"
        );
        let reached = through_program(&code);
        for name in &reached {
            assert!(
                MADE_BY.contains(name) || READ_BY.contains(name),
                "{file} reaches Program::{name}, which neither makes a program as MADE_BY names \
                 nor reads one as READ_BY does: a program is made for whose it is, and only by \
                 its constructor (ADR 0083, decision 1)"
            );
        }
        for made_by in MADE_BY {
            let made = reached.iter().filter(|name| **name == made_by).count();
            let named = WHOSE
                .iter()
                .find(|(whose, by, ..)| whose == file && *by == made_by);
            let allowed = named.map_or(0, |(_, _, places, _)| *places);
            assert!(
                made <= allowed,
                "{file} makes a program by Program::{made_by} in {made} places, {allowed} named: \
                 say whose it is in WHOSE, with why. A Harness's is one to start behind the \
                 fence, the Person's own outside it (ADR 0083, decision 1)"
            );
        }
    }
}

/// A place named that no longer makes as many is named anew.
#[test]
fn each_place_that_makes_a_program_still_makes_what_it_names() {
    let root = repository();
    for (file, made_by, places, why) in WHOSE {
        assert!(MADE_BY.contains(&made_by), "Program::{made_by} makes none");
        let code = std::fs::read_to_string(root.join(file))
            .unwrap_or_else(|_| panic!("{file} is gone: take it from WHOSE"));
        let code = running(&code);
        let made = (through_program(&code).iter())
            .filter(|name| **name == made_by)
            .count();
        assert_eq!(
            made, places,
            "{file} makes a program by Program::{made_by} in {made} places now, not {places} \
             ({why}): say so in WHOSE, or take it from there"
        );
    }
}

#[test]
fn the_check_reads_rust_as_it_is_written() {
    assert!(starts("let c = tokio::process::Command::new(\"git\");").is_empty());
    let made = "let git = bookkeeping(dir, args).await?;\nlet out = git.output().await?;";
    assert_eq!(starts(made), [".output()"], "a start, not a constructor");
    let chained = "Command::new(\"ps\")\n.arg(\"-A\")\n.spawn()?;";
    assert_eq!(starts(chained), [".spawn()"]);
    assert_eq!(starts("run.status().await"), [".status()"]);
    assert_eq!(starts("command.exec()"), [".exec()"]);
    let in_place = "std::os::unix::process::CommandExt::exec(&mut command)";
    assert_eq!(starts(in_place), ["CommandExt::exec("]);
    assert_eq!(starts("Started::spawn(git)?"), ["Started::spawn("]);
    assert!(starts("NotStarted::spawn(git)").is_empty());
    assert_eq!(starts("let agent = AcpAgent::new(config);"), ["AcpAgent"]);
    assert_eq!(starts("a.output().await;\nb.output().await;").len(), 2);
    assert!(starts("tokio::spawn(async {});\nscope.spawn(|| a());").is_empty());
    assert!(starts("environment.spawn(&program, Input::Null)").is_empty());
    assert!(starts("if !response.status().is_success() {").is_empty());
    assert!(starts("let status = answer.status().as_u16();").is_empty());
    assert!(starts("let status = sent.status();").is_empty());
    assert_eq!(starts("let s = unsent.status();"), [".status()"]);

    let said = "/// Not `git.output()` but its doc.\nfn a() {}\n";
    assert!(starts(&running(said)).is_empty());
    let tested = "fn a() {}\n#[cfg(test)]\nmod tests {\n    fn t() { x.spawn(); }\n}\n";
    assert!(starts(&running(tested)).is_empty());
    let after = format!("{tested}fn b() {{ y.spawn(); }}\n");
    assert_eq!(starts(&running(&after)).len(), 1, "what follows counts");
    let declared = "#[cfg(test)]\nmod helpers;\nfn b() { y.spawn(); }\n";
    assert_eq!(starts(&running(declared)).len(), 1);
    let gated = "#[cfg(test)]\nfn helper() {}\nfn b() { y.spawn(); }\n";
    assert_eq!(starts(&running(gated)).len(), 1);

    assert_eq!(past_the_door("git.output().await?"), [".output()"]);
    assert!(past_the_door("host::starting(|| git.output()).await?").is_empty());
    let deep = "starting(|| {\n(git.args([a(), b]))\n.spawn()\n})?.wait()";
    assert!(past_the_door(deep).is_empty(), "however deep");
    let after = "starting(|| a.spawn()).map(f);\nb.spawn()?;";
    assert_eq!(past_the_door(after), [".spawn()"], "past its end");
    assert_eq!(past_the_door("restarting(|| a.spawn())"), [".spawn()"]);
    assert!(past_the_door("Started::spawn(git)?").is_empty());
    let twice = "starting(|| Started::spawn(git))?";
    assert_eq!(
        past_the_door(twice),
        ["Started::spawn("],
        "waits for itself"
    );
    assert_eq!(past_the_door("command.spawn(pts)"), [".spawn(pts)"]);
    assert!(past_the_door("response.status().is_success()").is_empty());
    assert!(past_the_door("CommandExt::exec(&mut again)").is_empty());

    assert!(renames_a_command("use tokio::process::Command as Cmd;"));
    assert!(renames_a_command(
        "use std::process::{Command as Run, Stdio};"
    ));
    assert!(!renames_a_command("use tokio::process::Command;"));
    assert!(!renames_a_command(
        "use crate::AvailableCommand as Offered;"
    ));

    let made = "let p = banda_kernel::Program::harness(\"a\", vec![], holes);";
    assert_eq!(through_program(made), ["harness"]);
    let probed = "Program::harness_probe(p, a);\nlet w = program.whose();";
    assert_eq!(through_program(probed), ["harness_probe"]);
    assert_eq!(through_program("args.map(Program::terminal)"), ["terminal"]);
    assert_eq!(through_program("let make = <Program>::act;"), ["act"]);
    assert_eq!(through_program("let w = Program::whose(&p);"), ["whose"]);
    assert!(through_program("let p = MyProgram::act(x);").is_empty());
    assert!(through_program("fn of(p: Option<Program>) -> Program {").is_empty());
    assert!(renames("use banda_kernel::{Program as Run};", "Program"));
    assert!(renames("type Run = banda_kernel::Program;", "Program"));
    assert!(renames("pub(crate) type Run<'a> = &'a Program;", "Program"));
    assert!(!renames(
        "use banda_kernel::ProgramAsked as Asked;",
        "Program"
    ));
    assert!(!renames("type Asked = ProgramAsked;", "Program"));
    assert!(!renames("let p: Program = told;", "Program"));
}
