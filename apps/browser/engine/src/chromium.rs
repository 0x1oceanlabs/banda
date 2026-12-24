//! The Chromium a machine's tabs run in (ADR 0132, decision 2): Chrome for
//! Testing's headless shell, pinned by this Banda and fetched on first use.
//!
//! - **The pin** is `chromium.json`: the version, and each system's zip by
//!   its size and SHA-256. It is the version the driver's `playwright-core`
//!   is made for (its `browsers.json`), so the two move together.
//! - **The fetch** puts the zip's folder in `<data>/browser/<version>/`,
//!   whole or not at all: downloaded and unpacked beside it, then renamed
//!   into place. Other versions there are dropped. While it runs, a call is
//!   refused in words that say how much has come, so none waits past a
//!   Harness's limit.
//! - **The sandbox** is Chromium's own, always. Ubuntu's AppArmor keeps
//!   user namespaces from a program it has no profile for; there a call is
//!   refused until the Person allows it once, which needs root: in the
//!   system's own password dialog, as the setup asks (`setup.rs`), or with
//!   `banda browser setup` in a terminal, which asks for sudo.

use banda_kernel::Refusal;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, SystemTime};
use tokio::sync::watch;

/// How long the storage has to answer, and to send each next piece.
const ANSWERS: Duration = Duration::from_secs(30);

/// How old a fetch's leftovers are before another fetch drops them: one
/// that still runs, as `banda browser setup` beside the engine, is younger.
const STALE: Duration = Duration::from_secs(60 * 60);

/// Whether `name` is one Banda gives in its browser folder: a version
/// (`156.0.8078.4`), or a fetch's `.<version>.<pid>` and `.zip` beside it.
/// Nothing else there is Banda's to remove.
fn fetched_by_banda(name: &str) -> bool {
    let bare = name.strip_prefix('.').unwrap_or(name);
    let bare = bare.strip_suffix(".zip").unwrap_or(bare);
    bare.starts_with(|c: char| c.is_ascii_digit())
        && bare.chars().all(|c| c.is_ascii_digit() || c == '.')
}

/// Ubuntu's guard of user namespaces, as this machine has it; a test
/// names its own.
#[derive(Clone, Debug)]
pub struct AppArmor {
    /// The file that says whether it keeps user namespaces from programs
    /// with no profile.
    pub restricts: PathBuf,
    /// Its folder of profiles.
    pub profiles: PathBuf,
    /// What asks for the password in the system's own dialog, and runs a
    /// program as root.
    pub pkexec: PathBuf,
    /// What loads a profile.
    pub parser: PathBuf,
}

impl Default for AppArmor {
    fn default() -> Self {
        AppArmor {
            restricts: "/proc/sys/kernel/apparmor_restrict_unprivileged_userns".into(),
            profiles: "/etc/apparmor.d".into(),
            pkexec: "pkexec".into(),
            parser: "/usr/sbin/apparmor_parser".into(),
        }
    }
}

impl AppArmor {
    /// Whether this system keeps user namespaces from programs it has no
    /// profile for: only a Linux does, Ubuntu's.
    pub(crate) fn restricts(&self) -> bool {
        cfg!(target_os = "linux")
            && std::fs::read_to_string(&self.restricts).is_ok_and(|said| said.trim() == "1")
    }

    /// The profile `name`, which lets the program at `at`, a path or a
    /// glob, use user namespaces: its file and its text, headed by
    /// `about`, a comment.
    pub(crate) fn profile(&self, name: &str, at: &str, about: &str) -> (PathBuf, String) {
        let text = format!(
            "{about}\nabi <abi/4.0>,\ninclude <tunables/global>\n\n\
             profile {name} \"{at}\" flags=(unconfined) {{\n  userns,\n\n  \
             include if exists <local/{name}>\n}}\n"
        );
        (self.profiles.join(name), text)
    }

    /// When the profile `name` was put there, naming `at`; none where it
    /// was not.
    pub(crate) fn put(&self, name: &str, at: &str) -> Option<SystemTime> {
        let file = self.profiles.join(name);
        let text = std::fs::read_to_string(&file).ok()?;
        let written = || file.metadata().ok()?.modified().ok();
        text.contains(at).then(written)?
    }
}

/// Whether an AppArmor profile can name `path` between quotes, as it is:
/// one that would need more than that is refused, not quoted cleverly.
pub(crate) fn nameable(path: &Path) -> bool {
    let plain = |c: char| c.is_alphanumeric() || "/._-+ ".contains(c);
    path.to_str().is_some_and(|at| at.chars().all(plain))
}

/// All that runs as root once the Person gave their password, to the
/// system's dialog or to `sudo`: the profile's text, `$1`, written to its
/// file, `$2`, and loaded with the parser, `$3`; one the system does not
/// take is not left there. It reads no file an Agent or the Person's
/// account could change meanwhile: the three come as arguments, and the
/// shell and the parser are named by their whole paths.
const WRITES: &str = r#"umask 022 && printf '%s' "$1" > "$2" && chmod 0644 "$2" && "$3" -r "$2" || { rm -f "$2"; exit 1; }"#;
const SHELL: &str = "/bin/sh";

/// Why the system's dialog did not allow the sandbox.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum NotAllowed {
    /// No dialog could show: the machine has no `pkexec`, or polkit found
    /// no program to show it, as where there is no screen session.
    NoDialog,
    /// The Person closed it.
    Closed,
    /// Anything else, in words.
    Other(String),
}

/// The Chromium this Banda's Agents browse with.
#[derive(Clone, Debug, Deserialize)]
pub struct Pin {
    pub version: String,
    /// Where its zips are: `<from>/<version>/<system>/<name>-<system>.zip`.
    pub from: String,
    /// Each system's zip, by Chrome for Testing's name for the system.
    pub files: BTreeMap<String, File>,
}

/// One system's zip.
#[derive(Clone, Debug, Deserialize)]
pub struct File {
    pub size: u64,
    pub sha256: String,
}

impl Pin {
    /// The pin this Banda was built with.
    pub fn ours() -> Pin {
        serde_json::from_str(include_str!("../chromium.json")).expect("chromium.json is a pin")
    }
}

/// Chrome for Testing's name for the system this engine runs on, where it
/// has a headless shell for it.
pub fn system() -> Option<&'static str> {
    match (std::env::consts::OS, std::env::consts::ARCH) {
        ("linux", "x86_64") => Some("linux64"),
        ("linux", "aarch64") => Some("linux-arm64"),
        ("macos", "aarch64") => Some("mac-arm64"),
        ("macos", "x86_64") => Some("mac-x64"),
        ("windows", "x86_64") => Some("win64"),
        _ => None,
    }
}

/// The zip's one folder, and the program in it.
const NAME: &str = "chrome-headless-shell";

/// How a fetch goes.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) enum Fetch {
    #[default]
    Idle,
    /// It runs, and so many bytes of the zip came.
    Running(u64),
    /// The last one failed, and why.
    Failed(String),
}

/// This machine's Chromium for its tabs: where it is, and the fetch of it.
pub struct Chromium {
    /// `<data>/browser`.
    folder: PathBuf,
    pin: Pin,
    system: Option<&'static str>,
    apparmor: AppArmor,
    fetch: watch::Sender<Fetch>,
    /// The fetch the engine runs by itself, to stop it.
    fetching: Mutex<Option<tokio::task::AbortHandle>>,
    /// The program, when it was given and is not this one's to fetch.
    given: Option<PathBuf>,
}

impl Chromium {
    /// The Chromium in Banda's data folder `data`.
    pub fn of(data: &Path) -> Arc<Chromium> {
        Arc::new(Self::pinned(data, Pin::ours(), system()))
    }

    /// As [`Chromium::of`], with a pin and a system of a test's own.
    pub fn pinned(data: &Path, pin: Pin, system: Option<&'static str>) -> Chromium {
        Chromium {
            folder: data.join("browser"),
            pin,
            system,
            apparmor: AppArmor::default(),
            fetch: watch::Sender::default(),
            fetching: Mutex::default(),
            given: None,
        }
    }

    /// The file the driver keeps its blocker's lists in, beside the
    /// Chromium it fetched: none for one given, which is not this one's.
    pub(crate) fn lists(&self) -> Option<PathBuf> {
        self.given
            .is_none()
            .then(|| self.folder.join("blocker.bin"))
    }

    /// On a system whose guard of user namespaces is `apparmor`: a test's.
    pub fn guarded_by(self, apparmor: AppArmor) -> Chromium {
        Chromium { apparmor, ..self }
    }

    /// The Chromium that is `program`, there already: nothing is fetched,
    /// and the system is not asked whether it lets its sandbox be. A
    /// test's, with a driver of its own or a Chromium it names.
    pub fn at(program: PathBuf) -> Arc<Chromium> {
        Arc::new(Chromium {
            given: Some(program),
            ..Self::pinned(Path::new(""), Pin::ours(), system())
        })
    }

    /// The system's zip in the pin, or that Banda has none for it.
    fn file(&self) -> Result<(&'static str, &File), String> {
        let none = "Banda has no browser for Agents on this system yet.";
        let system = self.system.ok_or(none)?;
        Ok((system, self.pin.files.get(system).ok_or(none)?))
    }

    /// Where the program is once it is fetched.
    fn program(&self, system: &str) -> PathBuf {
        let exe = if system.starts_with("win") {
            ".exe"
        } else {
            ""
        };
        (self.folder.join(&self.pin.version))
            .join(format!("{NAME}-{system}"))
            .join(format!("{NAME}{exe}"))
    }

    /// The program, for a call that needs it now. While it is not here the
    /// call is refused, and a fetch runs: the words say how far it is. A
    /// system that keeps Chromium's sandbox from it refuses with the
    /// command that allows it.
    pub fn ready(self: &Arc<Self>) -> Result<PathBuf, Refusal> {
        if let Some(program) = &self.given {
            return Ok(program.clone());
        }
        let (system, file) = self.file().map_err(Refusal::app_unavailable)?;
        if let Some(why) = self.blocked() {
            return Err(Refusal::app_unavailable(why));
        }
        let program = self.program(system);
        if program.is_file() {
            return Ok(program);
        }
        let failed = match self.begin() {
            Fetch::Running(came) => return Err(Refusal::conflict(fetching(came, file.size))),
            Fetch::Failed(why) => format!(" The last try failed: {why}."),
            Fetch::Idle => String::new(),
        };
        Err(Refusal::conflict(format!(
            "{}{failed}",
            fetching(0, file.size)
        )))
    }

    /// Starts a fetch unless one runs, and answers how it went until now:
    /// the one that runs, or how the last ended. [`Chromium::fetches`]
    /// says how it goes on.
    pub(crate) fn begin(self: &Arc<Self>) -> Fetch {
        let mut was = Fetch::Idle;
        let begun = self.fetch.send_if_modified(|now| {
            was = now.clone();
            let free = !matches!(now, Fetch::Running(_));
            if free {
                *now = Fetch::Running(0);
            }
            free
        });
        if begun {
            let this = self.clone();
            let task = tokio::spawn(async move {
                let went = this.fetch(|came| this.say(Fetch::Running(came))).await;
                if let Err(why) = &went {
                    tracing::warn!("the browser for Agents was not fetched: {why}");
                }
                this.say(went.map_or_else(Fetch::Failed, |_| Fetch::Idle));
            });
            *self.fetching.lock().unwrap_or_else(PoisonError::into_inner) =
                Some(task.abort_handle());
        }
        was
    }

    /// The fetch the engine runs, as it goes.
    pub(crate) fn fetches(&self) -> watch::Receiver<Fetch> {
        self.fetch.subscribe()
    }

    /// Joins the fetch that refused a preview. The engine owns it, so
    /// a timeout leaves it running and a cancellation stays cancelled.
    pub(crate) async fn wait_for_fetch(&self, within: Duration) -> Result<(), Refusal> {
        let (system, file) = self.file().map_err(Refusal::app_unavailable)?;
        let mut fetch = self.fetches();
        let done = fetch.wait_for(|now| !matches!(now, Fetch::Running(_)));
        let _ = tokio::time::timeout(within, done).await;
        match &*fetch.borrow() {
            Fetch::Idle if self.program(system).is_file() => Ok(()),
            Fetch::Idle => Err(Refusal::app_unavailable("The browser download stopped.")),
            Fetch::Failed(why) => Err(Refusal::app_unavailable(format!(
                "Banda could not fetch its browser for Agents: {why}."
            ))),
            Fetch::Running(came) => Err(Refusal::conflict(fetching(*came, file.size))),
        }
    }

    /// Stops the fetch the engine runs, if one does. What it left, the
    /// next one drops.
    pub(crate) fn stop_fetch(&self) {
        let task = (self.fetching.lock())
            .unwrap_or_else(PoisonError::into_inner)
            .take();
        if let Some(task) = task {
            task.abort();
            self.fetch.send_if_modified(|now| {
                let ran = matches!(now, Fetch::Running(_));
                if ran {
                    *now = Fetch::Idle;
                }
                ran
            });
        }
    }

    fn say(&self, fetch: Fetch) {
        self.fetch.send_replace(fetch);
    }

    /// Where its setup stands, with nothing started: none on a system
    /// Banda has no Chromium for, in words.
    pub(crate) fn stands(&self) -> Result<Stands, String> {
        let version = self.pin.version.clone();
        if self.given.is_some() {
            return Ok(Stands {
                allowed: None,
                fetched: true,
                size: 0,
                version,
            });
        }
        let (system, file) = self.file()?;
        Ok(Stands {
            allowed: self.apparmor.restricts().then(|| self.profile().is_none()),
            fetched: self.program(system).is_file(),
            size: file.size,
            version,
        })
    }

    /// Whether this system keeps Chromium's sandbox from the program
    /// until the Person allows it.
    pub(crate) fn unallowed(&self) -> bool {
        self.given.is_none() && self.profile().is_some()
    }

    /// Fetches the program unless it is here, telling `came` the bytes of
    /// the zip so far, and answers where it is.
    pub async fn fetch(&self, mut came: impl FnMut(u64)) -> Result<PathBuf, String> {
        let (system, file) = self.file()?;
        let program = self.program(system);
        if program.is_file() {
            return Ok(program);
        }
        let folder = &self.folder;
        std::fs::create_dir_all(folder).map_err(|e| format!("{}: {e}", folder.display()))?;
        self.drop_others();
        let version = &self.pin.version;
        let nth = FETCHES.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let mine = format!(".{version}.{}.{nth}", std::process::id());
        let (zip, fresh) = (folder.join(format!("{mine}.zip")), folder.join(&mine));
        let url = format!("{}/{version}/{system}/{NAME}-{system}.zip", self.pin.from);
        let left = Leftovers([zip.clone(), fresh.clone()]);
        download(&url, file, &zip, &mut came).await?;
        // The unpacking runs on however the fetch ends, so it holds what
        // it leaves until it is done.
        let kept = folder.join(version);
        tokio::task::spawn_blocking(move || {
            let _left = left;
            unpack(&zip, &fresh)?;
            // Another fetch, `banda browser setup`'s or the engine's, may
            // have put it there meanwhile: theirs is the same one.
            match std::fs::rename(&fresh, &kept) {
                Err(e) if !program.is_file() => Err(format!("{}: {e}", kept.display())),
                _ => Ok(program),
            }
        })
        .await
        .map_err(|e| e.to_string())?
    }

    /// Drops what an older Banda fetched, and what a fetch that ended
    /// badly left: only what is named as Banda names it, a version or a
    /// fetch's `.<version>.<pid>` and its zip. The folder may be a link
    /// (a test's, a Person's), and one that reaches the wrong place must
    /// cost nothing: a link to `/` once took a home folder with it.
    fn drop_others(&self) {
        let Ok(entries) = std::fs::read_dir(&self.folder) else {
            return;
        };
        for entry in entries.flatten() {
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if *name == self.pin.version || !fetched_by_banda(&name) {
                continue;
            }
            let young = name.starts_with('.')
                && (entry.metadata().and_then(|m| m.modified()).ok())
                    .and_then(|at| SystemTime::now().duration_since(at).ok())
                    .is_none_or(|age| age < STALE);
            if young {
                continue;
            }
            let path = entry.path();
            // A link goes as a link: what it reaches stays.
            let folder = entry.file_type().is_ok_and(|kind| kind.is_dir());
            let _ = if folder {
                std::fs::remove_dir_all(&path)
            } else {
                std::fs::remove_file(&path)
            };
        }
    }

    /// Why this system keeps Chromium's sandbox from the program, where it
    /// does: the words an Agent gets.
    fn blocked(&self) -> Option<String> {
        self.profile().map(|_| {
            "This system keeps Chromium's sandbox from Banda's browser for Agents. Your Person \
             allows it once: `banda browser setup` in a terminal, which asks for sudo."
                .to_owned()
        })
    }

    /// The AppArmor profile this system needs for the program and lacks:
    /// its file and its text. None where the system restricts nothing, or
    /// the profile is there.
    fn profile(&self) -> Option<(PathBuf, String)> {
        if !self.apparmor.restricts() {
            return None;
        }
        let folder = self.real_folder();
        let at = format!("{}/*/{NAME}-*/{NAME}", folder.display());
        let about = "# Lets Banda's browser for Agents use user namespaces, which Chromium's\n\
                     # sandbox needs and this system keeps from programs it has no profile\n\
                     # for. Written by `banda browser setup`. Nothing else is changed.\n";
        let name = profile_name(&folder);
        let lacks = self.apparmor.put(&name, &at).is_none();
        lacks.then(|| self.apparmor.profile(&name, &at, about))
    }

    /// The browser folder as AppArmor knows the program in it, which the
    /// profile names: where its version folder really is, its links
    /// followed, as a data folder reached by one or a version a test lends
    /// (`lendChromium`); before the fetch, where it will be, so the profile
    /// `setup` writes first still names it after.
    fn real_folder(&self) -> PathBuf {
        let version = self.folder.join(&self.pin.version);
        banda_kernel::Reach::resolve(&version, &version, false)
            .ok()
            .and_then(|version| version.path().parent().map(Path::to_path_buf))
            .unwrap_or_else(|| self.folder.clone())
    }

    /// Refuses the browser folder where an AppArmor profile cannot name it
    /// ([`nameable`]). Both ways to write the profile ask, the dialog's and
    /// the terminal's (#1956).
    fn nameable(&self) -> Result<(), String> {
        let folder = self.real_folder();
        if nameable(&folder) {
            return Ok(());
        }
        Err(format!(
            "Banda's browser is in {}, which an AppArmor profile cannot name as it is.",
            folder.display()
        ))
    }

    /// Allows Chromium's sandbox where the system keeps it from the
    /// program, in the system's own password dialog (`pkexec`): Banda
    /// never sees the password. Done once the profile is there, however
    /// the dialog's program ended. Let go of, it closes the dialog.
    pub(crate) async fn allow_asked(&self) -> Result<(), NotAllowed> {
        let Some((file, text)) = self.profile() else {
            return Ok(());
        };
        self.nameable().map_err(NotAllowed::Other)?;
        let mut pkexec =
            banda_system::host::own(&self.apparmor.pkexec).map_err(|_| NotAllowed::NoDialog)?;
        // With no dialog to show, it asks on no terminal either.
        pkexec.args([
            "--disable-internal-agent",
            SHELL,
            "-c",
            WRITES,
            "banda-browser",
        ]);
        pkexec.arg(&text).arg(&file).arg(&self.apparmor.parser);
        pkexec.stdin(Stdio::null());
        let ended = banda_system::host::starting(|| pkexec.output()).await;
        if self.profile().is_none() {
            return Ok(());
        }
        let ended = match ended {
            Ok(ended) => ended,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return Err(NotAllowed::NoDialog);
            }
            Err(error) => return Err(NotAllowed::Other(format!("pkexec did not start: {error}."))),
        };
        // pkexec's own ends: 126 when the Person dismissed its dialog, 127
        // when it got no leave, with why in its words.
        let said = String::from_utf8_lossy(&ended.stderr);
        Err(match ended.status.code() {
            Some(126) => NotAllowed::Closed,
            Some(127) if said.contains("authentication agent") => NotAllowed::NoDialog,
            Some(127) => NotAllowed::Other(
                "Ubuntu did not take the password, or this account may not allow it.".to_owned(),
            ),
            _ => NotAllowed::Other(match said.lines().rfind(|line| !line.trim().is_empty()) {
                Some(line) => format!("The profile was not loaded: {}", line.trim()),
                None => "The profile was not written.".to_owned(),
            }),
        })
    }

    /// `banda browser setup`: allows Chromium's sandbox where the system
    /// keeps it from the program, with `sudo` on the Person's terminal, and
    /// fetches the program, so no Agent's first call waits for it. `say`
    /// gets each line for the Person.
    pub async fn setup(&self, mut say: impl FnMut(&str)) -> Result<PathBuf, String> {
        if let Some((file, text)) = self.profile() {
            self.nameable()?;
            say(&format!(
                "This system keeps Chromium's sandbox from programs it has no profile for. \
                 Banda writes one for its browser, {}, with sudo.",
                file.display()
            ));
            allow(&self.apparmor, &file, &text)?;
        }
        let size = self.file()?.1.size;
        let mut told = 0;
        self.fetch(|came| {
            // A line each tenth, not each piece.
            let tenth = came * 10 / size.max(1);
            if tenth > told {
                told = tenth;
                say(&fetching(came, size));
            }
        })
        .await
    }
}

/// The fetches this process began, which name their files apart: one
/// stopped may let go of its files after the next began.
static FETCHES: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// What a fetch puts in the folder until it is done, its zip and the folder
/// it unpacks into: gone however the fetch ends, a stopped one's too, as
/// its future is let go of (#1956). What a killed Banda left waits for
/// `drop_others`.
struct Leftovers([PathBuf; 2]);

impl Drop for Leftovers {
    fn drop(&mut self) {
        let [zip, folder] = &self.0;
        let _ = banda_system::host::remove_left(zip);
        let _ = banda_system::host::remove_all(folder);
    }
}

/// Where a Chromium's setup stands.
pub(crate) struct Stands {
    /// Whether the system lets its sandbox be; none where it keeps it
    /// from no program.
    pub allowed: Option<bool>,
    /// Whether the program is here.
    pub fetched: bool,
    /// The zip's bytes.
    pub size: u64,
    pub version: String,
}

const MB: u64 = 1_000_000;

/// `size` in megabytes, as a Person reads it: 126.
pub(crate) fn megabytes(size: u64) -> u64 {
    size.div_ceil(MB)
}

/// How much of a zip came: "62 of 126 MB".
pub(crate) fn came_of(came: u64, size: u64) -> String {
    format!("{} of {} MB", came / MB, megabytes(size))
}

/// The words of a fetch that runs.
fn fetching(came: u64, size: u64) -> String {
    format!(
        "Banda is fetching its browser for Agents: {}. Ask again in a moment.",
        came_of(came, size)
    )
}

/// Downloads `url` into `into`, telling `came` the bytes so far, and checks
/// its size and SHA-256 against `file`.
async fn download(
    url: &str,
    file: &File,
    into: &Path,
    came: &mut impl FnMut(u64),
) -> Result<(), String> {
    let slow = |_| format!("{url} did not answer in {} s", ANSWERS.as_secs());
    let cause = |e| format!("{url}: {}", banda_system::https::cause(&e));
    let asked = banda_system::https::client()?.get(url).send();
    let mut response = (tokio::time::timeout(ANSWERS, asked).await)
        .map_err(slow)?
        .map_err(cause)?;
    if !response.status().is_success() {
        return Err(format!("{url} answered {}", response.status()));
    }
    let on_disk = |e: std::io::Error| format!("{}: {e}", into.display());
    let mut out = std::fs::File::create(into).map_err(on_disk)?;
    let mut hash = Sha256::new();
    let mut got: u64 = 0;
    while let Some(piece) = (tokio::time::timeout(ANSWERS, response.chunk()).await)
        .map_err(slow)?
        .map_err(cause)?
    {
        got += piece.len() as u64;
        if got > file.size {
            return Err(format!("{url} is longer than Banda's pin says"));
        }
        hash.update(&piece);
        out.write_all(&piece).map_err(on_disk)?;
        came(got);
    }
    out.sync_all().map_err(on_disk)?;
    if got != file.size {
        return Err(format!("{url} came short: {got} of {} bytes", file.size));
    }
    if format!("{:x}", hash.finalize()) != file.sha256 {
        return Err(format!(
            "{url} is not the file Banda's pin names: its SHA-256 differs"
        ));
    }
    Ok(())
}

/// Unpacks the zip `from` into the folder `into`. The zip crate keeps
/// every entry inside it, and its modes, so the program runs.
fn unpack(from: &Path, into: &Path) -> Result<(), String> {
    let file = std::fs::File::open(from).map_err(|e| format!("{}: {e}", from.display()))?;
    let mut archive = zip::ZipArchive::new(file).map_err(|e| format!("{}: {e}", from.display()))?;
    let _ = std::fs::remove_dir_all(into);
    archive
        .extract(into)
        .map_err(|e| format!("{}: {e}", into.display()))
}

/// Puts the profile `text` at `file` and loads it, with the system's own
/// `sudo`, which asks for the password on the terminal.
pub(crate) fn allow(apparmor: &AppArmor, file: &Path, text: &str) -> Result<(), String> {
    let writes = |sudo: PathBuf| {
        banda_system::host::starting(|| {
            std::process::Command::new(sudo)
                .args([SHELL, "-c", WRITES, "banda-browser", text])
                .args([file, apparmor.parser.as_path()])
                .spawn()
        })
        .and_then(|mut sudo| sudo.wait())
        .is_ok_and(|status| status.success())
    };
    let done = banda_system::host::system("sudo").is_some_and(writes);
    done.then_some(()).ok_or_else(|| {
        format!(
            "Banda could not write it. As root, put this in {} and run `apparmor_parser -r {}`:\n\n{text}",
            file.display(),
            file.display()
        )
    })
}

/// A profile's name for the browser `folder`: its Banda's, as
/// `banda-dev-browser`; a data folder of another name, a trial's or a
/// test's, has its own by its path.
fn profile_name(folder: &Path) -> String {
    let data = folder.parent().unwrap_or(folder);
    match data.file_name().and_then(|name| name.to_str()) {
        Some(name) if name.starts_with("banda") && !name.contains(['*', ' ']) => {
            format!("{name}-browser")
        }
        _ => hashed("banda-browser", data.as_os_str().as_encoded_bytes()),
    }
}

/// A profile's name for the path `at`, by its hash.
pub(crate) fn hashed(prefix: &str, at: &[u8]) -> String {
    format!("{prefix}-{}", &format!("{:x}", Sha256::digest(at))[..8])
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use banda_kernel::Code;
    use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};

    /// A zip as Chrome for Testing's: one folder, with the program in it.
    pub(crate) fn zipped(system: &str) -> Vec<u8> {
        let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        let runs = zip::write::SimpleFileOptions::default().unix_permissions(0o755);
        zip.start_file(format!("{NAME}-{system}/{NAME}"), runs)
            .unwrap();
        zip.write_all(b"#!/bin/sh\necho headless\n").unwrap();
        zip.finish().unwrap().into_inner()
    }

    /// Serves `body` to every request, as the storage does, and answers
    /// where.
    pub(crate) async fn storage(body: Vec<u8>) -> String {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let at = format!("http://{}", listener.local_addr().unwrap());
        tokio::spawn(async move {
            while let Ok((mut socket, _)) = listener.accept().await {
                let body = body.clone();
                tokio::spawn(async move {
                    let mut asked = [0; 2048];
                    let _ = socket.read(&mut asked).await;
                    let head = format!(
                        "HTTP/1.1 200 OK\r\ncontent-length: {}\r\nconnection: close\r\n\r\n",
                        body.len()
                    );
                    let _ = socket.write_all(head.as_bytes()).await;
                    let _ = socket.write_all(&body).await;
                });
            }
        });
        at
    }

    #[cfg(unix)]
    #[test]
    fn only_what_banda_fetched_goes_even_through_a_link_to_someone_elses_folder() {
        // A test once linked `data/browser` to `/` (its Chromium was
        // `/usr/bin/chromium`, three folders up from which is the root),
        // and dropping the old versions took the Person's ~/.config.
        let theirs = tempfile::tempdir().unwrap();
        for folder in [".config/hypr", "home/someone", "1.0.0/old", ".9.9.9.42"] {
            std::fs::create_dir_all(theirs.path().join(folder)).unwrap();
        }
        for file in ["notes.txt", ".1.0.0.7.zip"] {
            std::fs::write(theirs.path().join(file), "x").unwrap();
        }
        let old = std::time::SystemTime::now() - 2 * STALE;
        for leftover in [".9.9.9.42", ".1.0.0.7.zip"] {
            let file = std::fs::File::options()
                .read(true)
                .open(theirs.path().join(leftover))
                .unwrap();
            file.set_modified(old).unwrap();
        }
        let data = tempfile::tempdir().unwrap();
        std::os::unix::fs::symlink(theirs.path(), data.path().join("browser")).unwrap();

        let body = zipped("linux64");
        let chromium = Chromium::pinned(data.path(), pin("http://nowhere".into(), &body), None);
        chromium.drop_others();

        let mut left: Vec<_> = std::fs::read_dir(theirs.path())
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        left.sort();
        assert_eq!(
            left,
            [".config", "home", "notes.txt"],
            "the old version and the stale fetch go, nothing else"
        );
        assert!(theirs.path().join(".config/hypr").is_dir());
    }

    #[test]
    fn banda_names_its_versions_and_fetches_so() {
        for ours in [
            "156.0.8078.4",
            ".156.0.8078.4.4242",
            ".156.0.8078.4.4242.zip",
            ".156.0.8078.4.4242.7",
            ".156.0.8078.4.4242.7.zip",
        ] {
            assert!(fetched_by_banda(ours), "{ours}");
        }
        for theirs in [
            ".config", "home", "etc", ".", "..", "", "zip", ".zip", "v1.2", "1.2-x",
        ] {
            assert!(!fetched_by_banda(theirs), "{theirs}");
        }
    }

    /// On a system that restricts nothing, whatever this one does.
    fn free(chromium: Chromium) -> Chromium {
        chromium.guarded_by(AppArmor {
            restricts: "/nowhere".into(),
            ..AppArmor::default()
        })
    }

    pub(crate) fn pin(from: String, body: &[u8]) -> Pin {
        let file = File {
            size: body.len() as u64,
            sha256: format!("{:x}", Sha256::digest(body)),
        };
        Pin {
            version: "1.2.3".to_owned(),
            from,
            files: BTreeMap::from([("linux64".to_owned(), file)]),
        }
    }

    #[test]
    fn the_pin_names_a_zip_for_every_system_banda_runs_on() {
        let pin = Pin::ours();
        for system in ["linux64", "linux-arm64", "mac-arm64", "mac-x64", "win64"] {
            let file = &pin.files[system];
            assert!(file.size > 50_000_000, "{system}");
            assert_eq!(file.sha256.len(), 64, "{system}");
        }
        assert!(pin.from.starts_with("https://"));
    }

    #[tokio::test]
    async fn the_first_call_starts_the_fetch_and_is_refused_until_the_program_is_whole() {
        let data = tempfile::tempdir().unwrap();
        let body = zipped("linux64");
        let pin = pin(storage(body.clone()).await, &body);
        let chromium = Arc::new(free(Chromium::pinned(data.path(), pin, Some("linux64"))));
        // What an older Banda fetched goes.
        std::fs::create_dir_all(data.path().join("browser/1.0.0")).unwrap();

        let refused = chromium.ready().unwrap_err();
        assert_eq!(refused.code, Code::Conflict);
        assert_eq!(
            refused.message,
            "Banda is fetching its browser for Agents: 0 of 1 MB. Ask again in a moment."
        );
        let program = loop {
            match chromium.ready() {
                Ok(program) => break program,
                Err(refused) => assert_eq!(refused.code, Code::Conflict, "{refused:?}"),
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        };
        assert_eq!(
            program,
            data.path()
                .join("browser/1.2.3/chrome-headless-shell-linux64/chrome-headless-shell")
        );
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            let mode = std::fs::metadata(&program).unwrap().permissions().mode();
            assert_eq!(mode & 0o111, 0o111, "the program runs");
        }
        // The program is there a moment before the fetch dropped its zip.
        (chromium.wait_for_fetch(Duration::from_secs(10)).await).unwrap();
        let left: Vec<_> = std::fs::read_dir(data.path().join("browser"))
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect();
        assert_eq!(left, ["1.2.3"], "only the pinned one stays");
    }

    #[tokio::test]
    async fn a_preview_waits_for_a_short_fetch_and_then_asks_the_driver() {
        let data = tempfile::tempdir().unwrap();
        let body = zipped("linux64");
        let pin = pin(storage(body.clone()).await, &body);
        let chromium = Arc::new(free(Chromium::pinned(data.path(), pin, Some("linux64"))));
        let node = banda_system::host::Node {
            program: banda_system::host::find("node", &banda_system::host::path()).unwrap(),
            electron: false,
        };
        std::fs::write(
            data.path().join(crate::driver::PROGRAM),
            include_str!("../tests/machine/driver.mjs"),
        )
        .unwrap();
        let browser = crate::Browser::new()
            .chromium(chromium.clone())
            .driven_by(Some(node), vec![data.path().to_owned()]);
        let lays = browser.laying();
        let within = Duration::from_secs(10);
        let page = serde_json::json!({"html":"<p>Hi</p>", "width":400});
        let answer = lays("lay_out", page, within, None).await.unwrap();
        assert_eq!(answer["height"], 200);
        assert!(chromium.ready().is_ok());
    }

    #[tokio::test]
    async fn a_slow_fetch_reports_progress_and_a_stopped_one_is_not_restarted() {
        let data = tempfile::tempdir().unwrap();
        let chromium = free(Chromium::pinned(
            data.path(),
            Pin::ours(),
            Some("mac-arm64"),
        ));
        chromium.say(Fetch::Running(2 * MB));
        let progress = chromium.wait_for_fetch(Duration::ZERO).await.unwrap_err();
        assert_eq!(progress.code, Code::Conflict);
        assert!(progress.message.contains("2 of "));
        assert!(matches!(*chromium.fetch.borrow(), Fetch::Running(_)));
        for state in [Fetch::Idle, Fetch::Failed("offline".into())] {
            chromium.say(state);
            let stopped = chromium.wait_for_fetch(Duration::ZERO).await.unwrap_err();
            assert_eq!(stopped.code, Code::AppUnavailable);
            assert!(!matches!(*chromium.fetch.borrow(), Fetch::Running(_)));
        }
    }

    #[tokio::test]
    async fn a_zip_that_is_not_the_pinned_one_is_not_kept_and_the_next_call_says_why() {
        let data = tempfile::tempdir().unwrap();
        let body = zipped("linux64");
        let mut pin = pin(storage(body.clone()).await, &body);
        pin.files.get_mut("linux64").unwrap().sha256 = "0".repeat(64);
        let chromium = Arc::new(free(Chromium::pinned(data.path(), pin, Some("linux64"))));

        let failed = chromium.fetch(|_| {}).await.unwrap_err();
        assert!(failed.ends_with("its SHA-256 differs"), "{failed}");
        let left = std::fs::read_dir(data.path().join("browser"))
            .unwrap()
            .count();
        assert_eq!(left, 0, "nothing of it stays");

        chromium.say(Fetch::Failed(failed));
        let refused = chromium.ready().unwrap_err();
        assert!(
            refused.message.contains("The last try failed: http://"),
            "{refused:?}"
        );
    }

    /// A fetch stopped halfway, as the setup's Cancel stops it, leaves
    /// nothing in the folder: not its zip for an hour (#1956).
    #[tokio::test]
    async fn a_fetch_stopped_halfway_leaves_nothing_in_the_folder() {
        let data = tempfile::tempdir().unwrap();
        let body = zipped("linux64");
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let at = format!("http://{}", listener.local_addr().unwrap());
        let (size, half) = (body.len(), body[..body.len() / 2].to_vec());
        tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let _ = socket.read(&mut [0; 2048]).await;
            let head = format!("HTTP/1.1 200 OK\r\ncontent-length: {size}\r\n\r\n");
            let _ = socket.write_all(head.as_bytes()).await;
            let _ = socket.write_all(&half).await;
            // The rest never comes.
            std::future::pending::<()>().await;
        });
        let chromium = Arc::new(free(Chromium::pinned(
            data.path(),
            pin(at, &body),
            Some("linux64"),
        )));
        let (came, mut got) = tokio::sync::watch::channel(0);
        let fetching = tokio::spawn({
            let chromium = chromium.clone();
            async move { chromium.fetch(move |bytes| _ = came.send(bytes)).await }
        });
        got.wait_for(|bytes| *bytes > 0).await.unwrap();
        let folder = data.path().join("browser");
        assert_ne!(std::fs::read_dir(&folder).unwrap().count(), 0);

        fetching.abort();
        let _ = fetching.await;
        assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 0);
    }

    /// What runs as root leaves a profile only once the system took it.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_profile_the_system_does_not_take_is_not_left_there() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("banda-browser");
        let runs = |parser: &str| {
            (std::process::Command::new(SHELL).args(["-c", WRITES, "banda-browser", "text"]))
                .args([file.as_path(), Path::new(parser)])
                .status()
                .unwrap()
                .success()
        };
        assert!(!runs("/bin/false"));
        assert!(!file.exists());
        assert!(runs("/bin/true"));
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "text");
    }

    /// The terminal's way, with `sudo`, refuses a folder a profile cannot
    /// name as the dialog's does, before it writes anything (#1956).
    #[cfg(target_os = "linux")]
    #[tokio::test]
    async fn the_terminal_s_setup_refuses_a_folder_a_profile_cannot_name() {
        let (data, system) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let (restricts, profiles) = (system.path().join("restricts"), system.path().join("d"));
        std::fs::create_dir_all(&profiles).unwrap();
        std::fs::write(&restricts, "1\n").unwrap();
        let odd = dunce::canonicalize(data.path()).unwrap().join("odd\"banda");
        let chromium = Chromium::pinned(&odd, Pin::ours(), Some("linux64")).guarded_by(AppArmor {
            restricts,
            profiles: profiles.clone(),
            ..AppArmor::default()
        });
        let refused = chromium.setup(|_| {}).await.unwrap_err();
        assert!(refused.ends_with("cannot name as it is."), "{refused}");
        assert_eq!(std::fs::read_dir(&profiles).unwrap().count(), 0);
    }

    #[test]
    fn a_system_banda_has_no_chromium_for_refuses_in_words() {
        let data = tempfile::tempdir().unwrap();
        let chromium = Arc::new(Chromium::pinned(data.path(), Pin::ours(), None));
        let refused = chromium.ready().unwrap_err();
        assert_eq!(refused.code, Code::AppUnavailable);
        assert_eq!(
            refused.message,
            "Banda has no browser for Agents on this system yet."
        );
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn where_the_system_keeps_user_namespaces_the_profile_is_asked_for_once() {
        let (data, system) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let (restricts, profiles) = (system.path().join("restricts"), system.path().join("d"));
        std::fs::create_dir_all(&profiles).unwrap();
        let on = |data: &Path| {
            Chromium::pinned(data, Pin::ours(), Some("linux64")).guarded_by(AppArmor {
                restricts: restricts.clone(),
                profiles: profiles.clone(),
                ..AppArmor::default()
            })
        };
        // Named whole, as a temporary folder may be reached by a link.
        let home = dunce::canonicalize(data.path()).unwrap().join("banda-dev");
        let chromium = on(&home);

        // A system that restricts nothing needs none.
        assert!(chromium.profile().is_none());
        std::fs::write(&restricts, "0\n").unwrap();
        assert!(chromium.profile().is_none());

        std::fs::write(&restricts, "1\n").unwrap();
        let (file, text) = chromium.profile().unwrap();
        assert_eq!(file, profiles.join("banda-dev-browser"));
        let at = format!(
            "profile banda-dev-browser \"{}/browser/*/chrome-headless-shell-*/chrome-headless-shell\" flags=(unconfined) {{",
            home.display()
        );
        assert!(text.contains(&at), "{text}");
        assert!(text.contains("  userns,\n"), "{text}");

        // Once it is there, for every version to come.
        std::fs::write(&file, &text).unwrap();
        assert!(chromium.profile().is_none());

        // A data folder of another name has a profile of its own.
        let (file, _) = on(&data.path().join("data")).profile().unwrap();
        let name = file.file_name().unwrap().to_str().unwrap();
        assert!(
            name.starts_with("banda-browser-") && name.len() == 22,
            "{name}"
        );

        // A test's, its version lent as a link to banda-dev's (the window's
        // tests' `lendChromium`), is that folder's: AppArmor knows the
        // program where it really is (#3606).
        let version = home.join("browser").join(Pin::ours().version);
        std::fs::create_dir_all(&version).unwrap();
        let lent = data.path().join("lent");
        std::fs::create_dir_all(lent.join("browser")).unwrap();
        std::os::unix::fs::symlink(&version, lent.join("browser").join(Pin::ours().version))
            .unwrap();
        assert!(on(&lent).profile().is_none());

        // One with no browser yet, reached by a link, names where it will
        // be, so the profile written before the fetch holds after it.
        let fresh = home.with_file_name("fresh");
        std::fs::create_dir_all(&fresh).unwrap();
        std::os::unix::fs::symlink(&fresh, home.with_file_name("linked")).unwrap();
        let (_, text) = on(&home.with_file_name("linked")).profile().unwrap();
        assert!(
            text.contains(&format!("\"{}/browser/*/", fresh.display())),
            "{text}"
        );
    }
}

#[cfg(test)]
mod live {
    /// The real fetch, by hand: `BANDA_LIVE=<folder> cargo test -p
    /// banda-browser live -- --ignored --nocapture`.
    #[tokio::test]
    #[ignore = "fetches 126 MB from Chrome for Testing"]
    async fn the_pinned_chromium_comes_whole_and_says_its_version() {
        let data = std::path::PathBuf::from(std::env::var("BANDA_LIVE").unwrap());
        let chromium = super::Chromium::of(&data);
        let program = chromium.fetch(|_| {}).await.unwrap();
        let said = std::process::Command::new(&program)
            .arg("--version")
            .output()
            .unwrap();
        let said = String::from_utf8_lossy(&said.stdout);
        assert!(said.contains(&super::Pin::ours().version), "{said}");
    }
}
