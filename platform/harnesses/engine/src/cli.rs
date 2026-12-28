//! The Person's own CLI that a Harness's adapter runs instead of a copy of
//! its own (ADR 0003, decision 3): Claude Code's `claude`, Codex's `codex`.
//! Each time the Harness starts, the engine finds the CLI and asks its
//! version, in the environment the Harness starts in (ADR 0084, decision
//! 5); a CLI that is not there stops the start, so Banda never runs a
//! bundled one in its place. A CLI older than the entry's `minimum` runs,
//! with a warning (ADR 0003, decision 3).
//!
//! It is looked for on the host's PATH as it is now ([`host::path`]), so
//! one installed while the engine runs is found. On Windows it is looked
//! for in its vendor's own folder first, where Claude Code's installer
//! puts it on no PATH; a program is taken before a `.cmd` or a `.bat` in
//! any folder of the PATH, as npm puts beside one, which Node starts only
//! through a shell; a program in `WindowsApps` is never one; and a
//! `claude` that does not say it is Claude Code is passed over, as an old
//! Claude Desktop's alias (ADR 0090, decision 3). Claude Code's adapter
//! starts its CLI with no shell, so npm's `claude.cmd` is handed to it as
//! what the `.cmd` runs ([`handed`]).

use crate::model::CliView;
use crate::{Failed, Harness};
use banda_kernel::{Environment, Input, Program};
use banda_system::host;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime};
use tokio::time::timeout;

/// How long a CLI may take to say its version.
const ASKING: Duration = Duration::from_secs(5);
/// A launcher can stay put while the CLI behind it changes.
const RECHECK: Duration = Duration::from_secs(60);

/// The version each CLI said, by its path, at the latest look: a fact of
/// this computer, whichever process looked. So a Person who updated it and
/// checked again sees every Thread on it stop warning.
static SAID: Mutex<BTreeMap<String, Option<String>>> = Mutex::new(BTreeMap::new());

/// Each CLI as installed, by the program its entry names, at the latest look
/// ([`installed`]).
static INSTALLED: Mutex<BTreeMap<String, Installed>> = Mutex::new(BTreeMap::new());

#[derive(Clone)]
struct Installed {
    /// Where it was found; none while it never was.
    path: Option<String>,
    /// The version last heard.
    version: Option<String>,
    at: Instant,
    /// Its file then: none while an installer has it away.
    file: Option<(SystemTime, u64)>,
}

/// The version of `harness`'s CLI as it is installed now, for one who asks
/// often: asked of the CLI again on a changed file, or occasionally through
/// an unchanged launcher. A look that fails leaves the version heard
/// before. None for an entry with no CLI, or one that said no version yet.
pub async fn installed(environment: &dyn Environment, harness: &Harness) -> Option<String> {
    let cli = harness.cli.as_ref()?;
    let before = INSTALLED.lock().unwrap().get(&cli.program).cloned();
    let (path, version, was) = before.map_or((None, None, None), |one| {
        (one.path, one.version, Some((one.at, one.file)))
    });
    let file = path.as_deref().and_then(stamp);
    if was.is_some_and(|(at, was)| was == file && at.elapsed() < RECHECK) {
        return version;
    }
    // An installer can briefly remove the old file. Give it time before
    // considering another installation on PATH.
    let away = file.is_none() && was.is_some_and(|(_, was)| was.is_some());
    if !away && let Ok((path, Some(version))) = lookup(environment, harness, cli).await {
        heard(&cli.program, path, version.clone());
        return Some(version);
    }
    let now = Installed {
        path,
        version: version.clone(),
        at: Instant::now(),
        file,
    };
    INSTALLED.lock().unwrap().insert(cli.program.clone(), now);
    version
}

/// Keeps that the CLI `program`, at `path`, said `version` now, for who asks
/// what is installed and for the warnings of what runs.
fn heard(program: &str, path: String, version: String) {
    let now = Installed {
        file: stamp(&path),
        path: Some(path.clone()),
        version: Some(version.clone()),
        at: Instant::now(),
    };
    INSTALLED.lock().unwrap().insert(program.to_owned(), now);
    SAID.lock().unwrap().insert(path, Some(version));
}

/// What the process started with. A later account check can change the
/// warning in SAID without changing the version this process runs.
pub struct Located {
    pub path: String,
    minimum: Option<String>,
    version: Option<String>,
}

fn stamp(path: &str) -> Option<(SystemTime, u64)> {
    let file = std::fs::metadata(path).ok()?;
    Some((file.modified().ok()?, file.len()))
}

impl Located {
    pub(crate) fn new(cli: CliView, harness: &Harness) -> Self {
        let minimum = harness.cli.as_ref().and_then(|cli| cli.minimum.clone());
        Self {
            path: cli.path,
            version: cli.version,
            minimum,
        }
    }

    /// Whether another version than its process started with is installed.
    pub(crate) async fn changed(&self, environment: &dyn Environment, harness: &Harness) -> bool {
        self.version.is_some() && installed(environment, harness).await != self.version
    }

    /// The version its process started with.
    pub fn version(&self) -> Option<&str> {
        self.version.as_deref()
    }

    /// The version it said at the latest look.
    fn said(&self) -> Option<String> {
        SAID.lock().unwrap().get(&self.path).cloned()?
    }

    /// The `minimum` it is older than, as the latest look found.
    pub fn older_than(&self) -> Option<&str> {
        let minimum = self.minimum.as_deref()?;
        older(&self.said()?, minimum).then_some(minimum)
    }

    /// Why it is old, for the Harness `name`, as the latest look found.
    pub fn outdated(&self, name: &str) -> Option<String> {
        warning(name, &self.path, &self.said()?, self.minimum.as_deref()?)
    }
}

/// What a Harness's CLI at `path` that says `version` warns, when it is
/// older than `minimum`.
fn warning(name: &str, path: &str, version: &str, minimum: &str) -> Option<String> {
    older(version, minimum).then(|| {
        let program = Path::new(path).file_name().unwrap_or_default();
        format!(
            "{} {version} is older than {minimum}, the oldest Banda's {name} adapter \
             supports. It may not start, or not work in full, until you update it.",
            program.display(),
        )
    })
}

/// Resolve and probe without updating the shared warning on a failed recheck.
async fn lookup(
    environment: &dyn Environment,
    harness: &Harness,
    cli: &crate::Cli,
) -> Result<(String, Option<String>), Failed> {
    let mut unstartable = None;
    for candidate in candidates(&cli.program) {
        let path = candidate.display().to_string();
        let Some(handed) = handed(&cli.program, &candidate) else {
            tracing::warn!(cli = %path, "its adapter cannot start this script, and it is passed over");
            unstartable.get_or_insert(path);
            continue;
        };
        let said = said_by(environment, &path, harness).await;
        if said
            .as_ref()
            .is_some_and(|(text, _)| !claims(&cli.program, text))
        {
            tracing::warn!(cli = %path, "this is not the CLI its name says, and is passed over");
            continue;
        }
        let handed = handed.display().to_string();
        let version = said
            .filter(|(_, ok)| *ok)
            .and_then(|(text, _)| version_in(&text));
        return Ok((handed, version));
    }
    match unstartable {
        Some(script) => Err(Failed::Lasting(format!(
            "{} runs `{}`, which is on this computer only as {script}, a script its \
             adapter cannot start on Windows: install its own build, then check again.",
            harness.name, cli.program
        ))),
        None => Err(Failed::Lasting(format!(
            "{} runs `{}`, which is not installed on this computer: install it, then check again.",
            harness.name, cli.program
        ))),
    }
}

/// Finds the CLI `harness` names, and the version it says in
/// `environment`. The entry it returns sets the adapter's variable to the
/// CLI's path. A CLI that is not installed stays so until the Person
/// installs it.
pub async fn find(
    environment: &dyn Environment,
    harness: &Harness,
) -> Result<(Harness, Option<CliView>), Failed> {
    let Some(cli) = &harness.cli else {
        return Ok((harness.clone(), None));
    };
    let (path, version) = lookup(environment, harness, cli).await?;
    match version.clone() {
        Some(version) => heard(&cli.program, path.clone(), version),
        None => drop(SAID.lock().unwrap().insert(path.clone(), None)),
    }
    let outdated = version
        .as_deref()
        .and_then(|version| warning(&harness.name, &path, version, cli.minimum.as_deref()?));
    let mut started = harness.clone();
    if cli.variable.is_empty() {
        if started.command == cli.program {
            started.command = path.clone();
        }
    } else {
        started.env.insert(cli.variable.clone(), path.clone());
    }
    let view = CliView {
        path,
        version,
        outdated,
    };
    Ok((started, Some(view)))
}

/// `program` itself when it is a path, or the first of that name on the
/// host's PATH; its vendor's folder first.
pub(crate) fn located(program: &str) -> Option<PathBuf> {
    candidates(program).next()
}

/// Where `program` may be, in the order it is looked for: on Windows its
/// vendor's folder, then the host's PATH, a `.cmd` or a `.bat` last;
/// elsewhere its vendor's folder after the PATH.
fn candidates(program: &str) -> impl Iterator<Item = PathBuf> + use<> {
    let on_path = scripts_last(host::programs(Path::new(program), &host::path()));
    let home = dirs::home_dir();
    let vendor = vendors(program, home.as_deref());
    // Elsewhere the PATH comes first: a Person's own choice of it stands.
    let (first, last) = match cfg!(windows) {
        true => (vendor, Vec::new()),
        false => (Vec::new(), vendor),
    };
    let mise = home
        .filter(|_| program == "opencode")
        .map(|home| home.join(".local/share/mise"));
    let installed = mise
        .as_ref()
        .map(|root| root.join("installs/opencode/latest/node_modules/.bin/opencode"))
        .filter(|path| host::runnable(path));
    let shims = mise.map(|root| root.join("shims"));
    // A lazy mise shim alone does not mean OpenCode is installed.
    installed
        .into_iter()
        .chain(first)
        .chain(on_path.filter(move |path| !shims.as_ref().is_some_and(|dir| path.starts_with(dir))))
        .chain(last)
}

/// `found` in its order, but each `.cmd` and `.bat`, which runs through
/// `cmd.exe` on Windows, after every program.
fn scripts_last(found: impl Iterator<Item = PathBuf>) -> impl Iterator<Item = PathBuf> {
    let (scripts, programs): (Vec<_>, Vec<_>) = found.partition(|path| script(path));
    programs.into_iter().chain(scripts)
}

/// Whether `path` is a `.cmd` or a `.bat`, which runs through `cmd.exe`:
/// on Windows; elsewhere none is.
fn script(path: &Path) -> bool {
    let extension = path.extension().and_then(|extension| extension.to_str());
    cfg!(windows)
        && extension
            .is_some_and(|it| it.eq_ignore_ascii_case("cmd") || it.eq_ignore_ascii_case("bat"))
}

/// What the CLI `program`, found at `found`, is handed to its adapter as:
/// itself, but on Windows npm's `claude.cmd` as what it runs. Claude
/// Code's adapter starts its CLI with Node's spawn and no shell, which
/// starts no `.cmd` or `.bat` (Node's fix for CVE-2024-27980), and runs a
/// `.js` with node. None when what it runs is not found: the adapter
/// could not start it.
fn handed(program: &str, found: &Path) -> Option<PathBuf> {
    match program == "claude" && script(found) {
        true => npm_runs(found),
        false => Some(found.to_owned()),
    }
}

/// The program or the script npm's shim `shim` runs, from beside it: the
/// last `"%dp0%\…"` it names that is not Node, as
/// `node_modules\@anthropic-ai\claude-code\bin\claude.exe`, or an older
/// release's `cli.js`. None when it names none, or that is not there.
fn npm_runs(shim: &Path) -> Option<PathBuf> {
    let text = std::fs::read_to_string(shim).ok()?;
    let named = (text.split('"'))
        .filter_map(|quoted| {
            (quoted.strip_prefix("%dp0%\\")).or_else(|| quoted.strip_prefix("%~dp0\\"))
        })
        .rfind(|named| !named.eq_ignore_ascii_case("node.exe"))?;
    let runs =
        (named.split(['\\', '/'])).fold(shim.parent()?.to_owned(), |path, part| path.join(part));
    let extension = runs.extension().and_then(|extension| extension.to_str());
    let startable = extension.is_some_and(|it| {
        ["exe", "js", "mjs", "cjs"]
            .iter()
            .any(|known| it.eq_ignore_ascii_case(known))
    });
    (startable && runs.is_file()).then_some(runs)
}

/// Where a CLI's vendor installs it, by its name, which no PATH may
/// name: Claude Code's installer in `.local/bin` of the Person's home on
/// every system, Codex's there too but on Windows in
/// `%LOCALAPPDATA%\Programs\OpenAI\Codex\bin`, and Antigravity's there too
/// but on Windows in `%LOCALAPPDATA%\agy\bin`. So a CLI a setup just
/// installed is found with no new login (ADR 0140, decision 3).
fn vendors(program: &str, home: Option<&Path>) -> Vec<PathBuf> {
    let local = || home.map(|home| home.join(".local").join("bin"));
    let data_local = dirs::data_local_dir;
    let folder = match program {
        "claude" | "grok" | "goose" => local(),
        "opencode" => home.map(|home| home.join(".opencode/bin")),
        "codex" if !cfg!(windows) => local(),
        "codex" => data_local().map(|local| {
            local
                .join("Programs")
                .join("OpenAI")
                .join("Codex")
                .join("bin")
        }),
        "agy" if !cfg!(windows) => local(),
        "agy" => data_local().map(|local| local.join("agy").join("bin")),
        _ => None,
    };
    folder.map_or_else(Vec::new, |folder| {
        host::programs(Path::new(program), folder.as_os_str()).collect()
    })
}

/// Whether what the CLI `program` said of its version says it is that
/// CLI: on Windows a `claude` says "(Claude Code)", where an old Claude
/// Desktop's `Claude.exe` would be another program. Elsewhere any is.
fn claims(program: &str, said: &str) -> bool {
    !cfg!(windows) || program != "claude" || said.contains("(Claude Code)")
}

/// Runs `path` with `args` as a Harness CLI probe in `environment`, under
/// `harness`'s environment, waiting at most `wait`.
pub(crate) async fn probe(
    environment: &dyn Environment,
    path: &str,
    args: Vec<String>,
    harness: &Harness,
    wait: Duration,
) -> Option<std::process::Output> {
    let mut asking = Program::harness_probe(path, args);
    asking.env = harness.env.clone();
    let asked = environment.spawn(&asking, Input::Null).ok()?;
    timeout(wait, asked.wait_with_output()).await.ok()?.ok()
}

/// What the CLI at `path` says to `--version`, in `environment`; none when
/// it did not start, or said nothing within [`ASKING`]: then it cannot
/// tell, which is not "not installed" (ADR 0059, decision 3).
async fn said_by(
    environment: &dyn Environment,
    path: &str,
    harness: &Harness,
) -> Option<(String, bool)> {
    let said = probe(
        environment,
        path,
        vec!["--version".to_owned()],
        harness,
        ASKING,
    )
    .await?;
    Some((
        String::from_utf8_lossy(&said.stdout).into_owned(),
        said.status.success(),
    ))
}

/// The first word of `said` that reads as a version: `2.1.316` in
/// "2.1.316 (Claude Code)", `0.166.0` in "codex-cli 0.166.0".
fn version_in(said: &str) -> Option<String> {
    said.split_whitespace()
        .map(|word| word.trim_start_matches('v'))
        .find(|word| {
            word.starts_with(|c: char| c.is_ascii_digit())
                && word.contains('.')
                && word
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || ".-+".contains(c))
        })
        .map(str::to_owned)
}

/// Whether `version` comes before `minimum`, number by number: 2.1.99
/// before 2.1.312, 2.1 the same as 2.1.0. A leading `v` and what follows
/// `-` or `+`, as in `0.165.0-alpha.3`, are not compared.
pub fn older(version: &str, minimum: &str) -> bool {
    let numbers = |version: &str| -> Vec<u64> {
        let version = version.trim_start_matches('v');
        let release = version.split(['-', '+']).next().unwrap_or_default();
        release
            .split('.')
            .map(|part| {
                let digits = part
                    .find(|c: char| !c.is_ascii_digit())
                    .unwrap_or(part.len());
                part[..digits].parse().unwrap_or(0)
            })
            .collect()
    };
    let (version, minimum) = (numbers(version), numbers(minimum));
    let at = |numbers: &[u64], i: usize| numbers.get(i).copied().unwrap_or(0);
    (0..version.len().max(minimum.len()))
        .map(|i| at(&version, i).cmp(&at(&minimum, i)))
        .find(|order| order.is_ne())
        .is_some_and(std::cmp::Ordering::is_lt)
}

#[cfg(test)]
mod tests {
    use super::{claims, older, version_in};

    #[cfg(unix)]
    #[tokio::test]
    async fn an_unchanged_launcher_can_start_a_new_cli() {
        let folder = tempfile::tempdir().unwrap();
        let [written, launcher, release] =
            ["written", "launcher", "release"].map(|name| folder.path().join(name));
        std::fs::write(&written, "#!/bin/sh\n. \"${0%/*}/release\"\n").unwrap();
        // Another process writes it: written here, a program a test beside
        // this one starts may hold it open, and it is "Text file busy".
        let mut install = std::process::Command::new("install");
        install.args(["-m", "755"]).arg(&written).arg(&launcher);
        assert!(install.status().unwrap().success(), "it is put in place");
        let mut harness = crate::Harnesses::known().find("codex").unwrap();
        harness.cli.as_mut().unwrap().program = launcher.display().to_string();
        let env = &banda_environments::Local;
        std::fs::write(&release, "echo 1.0").unwrap();
        let (_, cli) = super::find(env, &harness).await.unwrap();
        let started = super::Located::new(cli.unwrap(), &harness);
        let program = launcher.display().to_string();
        let a_minute_on = || {
            let mut installed = super::INSTALLED.lock().unwrap();
            installed.get_mut(&program).unwrap().at -= super::RECHECK;
        };
        std::fs::write(&release, "echo 2.0\nexit 1").unwrap();
        a_minute_on();
        assert!(!started.changed(env, &harness).await, "failed probe");
        std::fs::write(&release, "echo 2.0").unwrap();
        assert!(
            !started.changed(env, &harness).await,
            "too soon to ask again"
        );
        a_minute_on();
        assert!(started.changed(env, &harness).await, "same launcher");

        let again = super::installed(env, &harness).await;
        assert_eq!(again.as_deref(), Some("2.0"));
        let away = folder.path().join("away");
        std::fs::rename(&launcher, &away).unwrap();
        let gone = super::installed(env, &harness).await;
        assert_eq!(gone.as_deref(), Some("2.0"), "an installer has it away");
        std::fs::write(&release, "echo 3.0").unwrap();
        std::fs::rename(&away, &launcher).unwrap();
        let back = super::installed(env, &harness).await;
        assert_eq!(back.as_deref(), Some("3.0"), "asked once it is back");
    }

    /// A CLI as npm installs one on Windows, a `.cmd`, found by its name
    /// and asked its version through the environment a Harness's starts
    /// in, as `banda call` asks it.
    #[cfg(windows)]
    #[tokio::test]
    async fn on_windows_a_cli_that_is_a_cmd_is_found_and_says_its_version() {
        use banda_system::host;
        let folder = tempfile::tempdir().unwrap();
        let apps = folder.path().join("WindowsApps");
        std::fs::create_dir(&apps).unwrap();
        // A Store alias first on PATH, which is never run.
        std::fs::write(apps.join("claude.exe"), "").unwrap();
        let cmd = "@echo off\r\necho 2.1.316 (Claude Code)\r\n";
        std::fs::write(folder.path().join("claude.cmd"), cmd).unwrap();
        let path = std::env::join_paths([apps.as_path(), folder.path()]).unwrap();
        let found = host::find("claude", &path).unwrap();
        assert_eq!(found, folder.path().join("claude.cmd"));
        let harness = crate::Harnesses::known().find("claude").unwrap();
        let path = found.display().to_string();
        let said = super::said_by(&banda_environments::Local, &path, &harness).await;
        let (said, ok) = said.expect("it said its version");
        assert!(ok);
        assert!(claims("claude", &said), "{said}");
        assert_eq!(version_in(&said).as_deref(), Some("2.1.316"));
    }

    /// npm's `claude.cmd` on the PATH before the folder of a `claude.exe`.
    #[cfg(windows)]
    #[test]
    fn on_windows_a_program_is_taken_before_a_cmd_on_any_folder_of_the_path() {
        use banda_system::host;
        let (npm, own) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        std::fs::write(npm.path().join("claude.cmd"), "").unwrap();
        std::fs::write(own.path().join("claude.exe"), "").unwrap();
        let path = std::env::join_paths([npm.path(), own.path()]).unwrap();
        let found = host::programs(std::path::Path::new("claude"), &path);
        let found: Vec<_> = super::scripts_last(found).collect();
        let first = [own.path().join("claude.exe"), npm.path().join("claude.cmd")];
        assert_eq!(found, first);
    }

    /// npm's shims, as `npm install -g` writes them on Windows: for a
    /// program, and for a script Node runs.
    const NPM_EXE: &str = "@ECHO off\r\nGOTO start\r\n:find_dp0\r\nSET dp0=%~dp0\r\nEXIT /b\r\n\
        :start\r\nSETLOCAL\r\nCALL :find_dp0\r\n\
        \"%dp0%\\node_modules\\@anthropic-ai\\claude-code\\bin\\claude.exe\"   %*\r\n";
    const NPM_JS: &str = "@ECHO off\r\nSETLOCAL\r\nCALL :find_dp0\r\n\
        IF EXIST \"%dp0%\\node.exe\" (\r\n  SET \"_prog=%dp0%\\node.exe\"\r\n) ELSE (\r\n\
        \x20 SET \"_prog=node\"\r\n)\r\n\
        endLocal & goto #_undefined_# 2>NUL || title %COMSPEC% & \"%_prog%\"  \
        \"%dp0%\\node_modules\\@anthropic-ai\\claude-code\\cli.js\" %*\r\n";

    #[test]
    fn npm_s_shim_is_read_for_the_program_or_script_it_runs() {
        use super::npm_runs;
        let folder = tempfile::tempdir().unwrap();
        let package = folder.path().join("node_modules/@anthropic-ai/claude-code");
        std::fs::create_dir_all(package.join("bin")).unwrap();
        let shim = folder.path().join("claude.cmd");
        std::fs::write(&shim, NPM_EXE).unwrap();
        assert_eq!(npm_runs(&shim), None, "its program is not there");
        let program = package.join("bin").join("claude.exe");
        std::fs::write(&program, "").unwrap();
        let runs = npm_runs(&shim).unwrap();
        assert!(runs.ends_with("node_modules/@anthropic-ai/claude-code/bin/claude.exe"));
        std::fs::write(package.join("cli.js"), "").unwrap();
        std::fs::write(&shim, NPM_JS).unwrap();
        let runs = npm_runs(&shim).unwrap();
        assert!(runs.ends_with("node_modules/@anthropic-ai/claude-code/cli.js"));
        std::fs::write(&shim, "@echo off\r\nnode \"%~dp0\\..\\x\" %*\r\n").unwrap();
        assert_eq!(npm_runs(&shim), None, "what it names is not there");
    }

    /// On Windows, Claude Code's adapter is never handed a `.cmd`, which
    /// Node starts only through a shell: npm's is handed as what it runs.
    #[test]
    fn claude_s_adapter_is_handed_no_cmd_on_windows() {
        use super::handed;
        let folder = tempfile::tempdir().unwrap();
        let shim = folder.path().join("claude.cmd");
        std::fs::write(&shim, NPM_EXE).unwrap();
        let program = folder
            .path()
            .join("node_modules/@anthropic-ai/claude-code/bin/claude.exe");
        let unstartable = if cfg!(windows) {
            None
        } else {
            Some(shim.clone())
        };
        assert_eq!(
            handed("claude", &shim),
            unstartable,
            "what it runs is not there"
        );
        std::fs::create_dir_all(program.parent().unwrap()).unwrap();
        std::fs::write(&program, "").unwrap();
        let handed_as = handed("claude", &shim).unwrap();
        assert_eq!(handed_as.ends_with("claude.exe"), cfg!(windows));
        let codex = folder.path().join("codex.cmd");
        assert_eq!(handed("codex", &codex), Some(codex.clone()));
    }

    #[test]
    fn on_windows_only_a_claude_that_says_it_is_claude_code_is_one() {
        assert!(claims("claude", "2.1.316 (Claude Code)\n"));
        assert_eq!(claims("claude", "Claude 1.0.0\n"), !cfg!(windows));
        assert!(claims("codex", "codex-cli 0.166.0"));
    }

    #[test]
    fn a_version_is_older_number_by_number() {
        assert!(older("2.1.99", "2.1.312"));
        assert!(older("0.164.9", "0.165.0"));
        assert!(!older("2.1", "2.1.0"));
        assert!(older("2.1", "2.1.1"));
        assert!(!older("2.1.312", "2.1.312"));
        assert!(!older("0.165.0-alpha.3", "0.165.0"));
        assert!(older("2.1.311", "v2.1.312"));
        assert!(!older("2.1.316", "2.1.312"));
        assert!(!older("0.166.0", "0.165.0"));
        assert!(!older("3.0.0-beta", "2.9.9"));
    }

    #[test]
    fn a_version_is_the_first_word_that_reads_as_one() {
        assert_eq!(
            version_in("2.1.316 (Claude Code)\n").as_deref(),
            Some("2.1.316")
        );
        assert_eq!(version_in("codex-cli 0.166.0").as_deref(), Some("0.166.0"));
        assert_eq!(version_in("tool v1.2").as_deref(), Some("1.2"));
        assert_eq!(version_in("no version here"), None);
    }
}
