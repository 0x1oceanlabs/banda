//! Where the engine keeps things on this machine, and the file that tells a
//! client where the running engine listens.
//!
//! | Place | Default | Holds |
//! |---|---|---|
//! | root | `~/Banda` | where a new Project's folder goes |
//! | data | `~/.local/share/banda` | each Project's data, in `projects/<id>/` (ADR 0026); the window's copy of `banda`, in `engine/<version>/` (ADR 0086) |
//! | state | `~/.local/state/banda` | the owner's ID, the lock, `engine.json`, how the last run went (`run.json`), the passes (`passes.sqlite3`), this machine's scope (`machine/`), the window's profile (`window/`), the logs (`logs/`), the engine's last panics (`problems/`) |
//! | config | `~/.config/banda` | `harnesses.toml`, `agents.toml` and the look's files |
//! | cache | `~/.cache/banda` | what can be made again: Files' small pictures (`thumbnails/`) |
//!
//! `banda` is Banda's folder: Banda Dev keeps its things in `banda-dev`, and
//! a build from a checkout in `banda-local` ([`FOLDER`], ADR 0033). The root is theirs together. `BANDA_ROOT`, `BANDA_DATA`,
//! `BANDA_STATE`, `BANDA_CONFIG` and `BANDA_CACHE` move each one, so a
//! test or a trial window runs beside the real engine.
//!
//! On Windows the four are folders of Banda's folder in `%LOCALAPPDATA%`,
//! `data`, `state`, `config` and `cache`, and none is in Roaming, which a
//! company's roaming profile copies to other machines. The root is
//! `%USERPROFILE%\Banda`. A variable moves a place there only within the
//! Person's profile (`places/windows.rs`, ADR 0090, decision 3).

use crate::Failure;
use banda_kernel::{Channel, PersonId, api};
use banda_network::ssh::Banda;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[cfg(windows)]
mod windows;

/// The engine listens on this machine only.
pub const HOST: &str = "127.0.0.1";

#[derive(Clone)]
pub struct Places {
    pub root: PathBuf,
    pub data: PathBuf,
    pub state: PathBuf,
    pub config: PathBuf,
    pub cache: PathBuf,
}

/// What a client needs to reach the running engine, and what `banda
/// status` says of it. Only this machine's user can read the file that
/// holds it.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Running {
    /// The newest protocol it speaks.
    pub protocol: u32,
    /// The protocols it speaks, oldest and newest: a client picks within
    /// them as the engine does (ADR 0183, decision 1). An engine from
    /// before says only `protocol`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub protocols: Option<banda_kernel::devices::Protocols>,
    pub port: u16,
    /// Whoever holds it is the owner, until the engine stops.
    pub secret: String,
    /// The engine's build id, so a client knows whether the engine is its
    /// own build, even of the same version (ADR 0086, decision 2).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub build: Option<String>,
    /// Its version, as `banda --version` says it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    /// Which Banda it is ([`channel`]); one this build does not know reads
    /// as none.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "Channel::lenient"
    )]
    pub channel: Option<Channel>,
    /// When it began to serve, in ms since the epoch.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub since: Option<i64>,
    /// Its process.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pid: Option<u32>,
    /// The systemd user unit it runs as, when it is the session's service
    /// (ADR 0086, decision 1), or on macOS its launchd job's label; none
    /// as a window's child, or a `banda serve` in a shell, even one inside
    /// that unit (`service::own_unit`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unit: Option<String>,
    /// Why it runs as the window's child where it is not the session's
    /// service, as launchd or systemd did not start it, in plain words.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub child: Option<String>,
    /// The PID namespace its process runs in, by its inode: its `pid`
    /// names it only there.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pid_ns: Option<u64>,
    /// The port of its door on 127.0.0.1, where a device comes in by its
    /// own key, and the host key it proves there, as base64url (ADR 0124).
    /// None from an engine older than the door.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub door: Option<u16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub host_key: Option<String>,
}

/// The PID namespace this process runs in, by its inode.
pub fn pid_ns() -> Option<u64> {
    #[cfg(target_os = "linux")]
    {
        use std::os::unix::fs::MetadataExt;
        std::fs::metadata("/proc/self/ns/pid")
            .ok()
            .map(|found| found.ino())
    }
    #[cfg(not(target_os = "linux"))]
    None
}

impl Running {
    pub fn url(&self) -> String {
        format!("ws://{HOST}:{}{}", self.port, api::PATH)
    }
}

/// The port this Banda's door asks for first (ADR 0124): one for each
/// channel, as Banda and Banda Dev run side by side (ADR 0033), so a pipe
/// set up to it, as `tailscale serve`, finds it there after a restart.
/// Taken, the door listens on any, and `engine.json` says which. A build
/// from a checkout asks for none: its tests and trials run many at once.
pub fn door_port() -> u16 {
    match channel() {
        Channel::Stable => 22632,
        Channel::Dev => 22633,
        Channel::Local => 0,
    }
}

/// The port of the tailnet's HTTPS this Banda serves its door on, as
/// `serve-door` in machine.toml asks (ADR 0152, decision 4): Banda's on
/// 443 and Banda Dev's on 8443, so both serve on one machine; a build from
/// a checkout on 9443.
pub fn served_port() -> u16 {
    match channel() {
        Channel::Stable => 443,
        Channel::Dev => 8443,
        Channel::Local => 9443,
    }
}

/// Which Banda this is (ADR 0033, decision 1), fixed when it is built by
/// `BANDA_CHANNEL` (build.rs): the folder Banda, Banda Dev or a build from
/// a checkout keeps its things in, so they never share a data, state or
/// config folder, a lock or a socket. The window names the same
/// (`client/desktop/src/channel.ts`).
pub const FOLDER: &str = env!("BANDA_FOLDER");

/// Puts `banda-dev` beside `program`, Banda Dev's own, as a link to it,
/// so in its Panes and its Agents' shells both names are the Banda one
/// is in (ADR 0141, decision 4). Banda's own name is `banda` already, and
/// a checkout's has no command. Only beside a copy the app keeps in
/// `data` (`engine/<version>/`), which is made once and never written
/// again: never in a package manager's folder, nor in a signed app.
///
/// On Unix it is a link by name, `banda-dev -> banda`, which says what
/// it is. Not on Windows yet (#1978): a link by name needs a right
/// there, and a hard link is a second name of a running program, which
/// the window's removal of an old copy does not expect (`program.ts`).
pub fn also_named(program: &Path, data: &Path) {
    also_named_in(FOLDER, program, data);
}

/// [`also_named`], for the Banda that keeps its things in `folder`.
#[cfg(unix)]
fn also_named_in(folder: &str, program: &Path, data: &Path) {
    if folder != "banda-dev" {
        return;
    }
    let copies = dunce::canonicalize(data.join("engine")).ok();
    let kept = program.parent().and_then(Path::parent);
    if kept.is_none() || kept != copies.as_deref() {
        return;
    }
    let named = program.with_file_name(folder);
    if named.symlink_metadata().is_ok() {
        return;
    }
    if let Err(error) = std::os::unix::fs::symlink("banda", &named) {
        tracing::warn!(named = %named.display(), %error, "Banda Dev's program is not there as banda-dev too");
    }
}

/// Not on Windows yet (#1978).
#[cfg(not(unix))]
fn also_named_in(_folder: &str, _program: &Path, _data: &Path) {}

/// The app's bundle ID on macOS, as the window's `channel.ts` names it:
/// `so.banda.app`, `so.banda.dev` or `so.banda.local` (build.rs).
pub const APP_ID: &str = env!("BANDA_APP_ID");

/// Every Banda's folder: Stable's, Dev's and a checkout's. The fence hides
/// them all (`fence.rs`), on Linux so far, and none is a Project's
/// ([`Places::own`]).
pub const FOLDERS: [&str; 3] = [BANDAS[0].folder, BANDAS[1].folder, BANDAS[2].folder];

/// Every Banda by its folder and its app's name, as the window names them
/// (`client/desktop/src/channel.ts`).
pub const BANDAS: [Banda; 3] = [
    Banda {
        folder: "banda",
        name: "Banda",
    },
    Banda {
        folder: "banda-dev",
        name: "Banda Dev",
    },
    Banda {
        folder: "banda-local",
        name: "Banda Local",
    },
];

/// Whether this Banda was built from a checkout, not released: its own
/// folder, `banda-local`.
pub fn from_checkout() -> bool {
    FOLDER == "banda-local"
}

/// Where the machine's Accounts are ([`Places::accounts`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AccountPlaces {
    /// The `harnesses.toml` they are listed in.
    pub list: PathBuf,
    /// Where Banda makes an Account's folder.
    pub folders: PathBuf,
    /// Where this Banda made them before it shared Banda's: they stay
    /// where they are, and the fence opens them still.
    pub before: Option<PathBuf>,
    /// The name of their keys in the keyring, and their folder.
    pub service: &'static str,
    pub secrets: PathBuf,
    /// Where this Banda marks the keys it is to forget: its own.
    pub marks: PathBuf,
}

impl AccountPlaces {
    /// Every folder Banda makes Account folders in.
    pub fn roots(&self) -> Vec<PathBuf> {
        std::iter::once(self.folders.clone())
            .chain(self.before.clone())
            .collect()
    }
}

/// Banda's own place beside `place`, Banda Dev's (`folder`): none for
/// another Banda, or for a place a variable moved elsewhere.
fn shared_place(folder: &str, place: &Path) -> Option<PathBuf> {
    (folder == "banda-dev" && place.file_name()? == "banda-dev")
        .then(|| place.with_file_name("banda"))
}

/// Which Banda this is, by the folder build.rs made of `BANDA_CHANNEL`.
pub fn channel() -> Channel {
    match FOLDER {
        "banda" => Channel::Stable,
        "banda-dev" => Channel::Dev,
        _ => Channel::Local,
    }
}

/// This Banda, of them all.
pub fn own() -> Banda {
    let own = BANDAS.into_iter().find(|one| one.folder == FOLDER);
    own.unwrap_or(BANDAS[2])
}

/// This Banda's name, as its app is called: what `banda --version` says
/// first and `banda status` says in `app` (ADR 0141, decision 4).
pub fn app_name() -> &'static str {
    own().name
}

const RUNNING: &str = "engine.json";
/// The secret an engine keeps for the copy it moves onto, in its own
/// process (ADR 0119, decision 3).
const MOVING: &str = "moving.json";

/// What [`MOVING`] holds: the process the secret is for, and the secret.
#[derive(Serialize, Deserialize)]
struct Moving {
    pid: u32,
    secret: String,
}
const OWNER: &str = "owner.json";

#[derive(Serialize, Deserialize)]
struct Owner {
    person: PersonId,
}

/// The variable that moves the state's place, where `engine.json` says
/// where the engine listens.
const STATE: &str = "BANDA_STATE";

/// The variables that move each place, as [`Places::variables`] names
/// them.
pub const VARIABLES: [&str; 5] = [
    "BANDA_ROOT",
    "BANDA_DATA",
    STATE,
    "BANDA_CONFIG",
    "BANDA_CACHE",
];

/// Whether `BANDA_STATE` names the state's place, as a test or a trial
/// names its own engine's.
pub fn state_named() -> bool {
    named(STATE).is_some()
}

/// What the state's place is under when no variable moves it.
#[cfg(not(windows))]
pub fn state_base() -> Option<PathBuf> {
    dirs::state_dir().or_else(dirs::data_local_dir)
}

/// The state's place when no variable moves it.
pub fn default_state() -> Option<PathBuf> {
    let [_, state, ..] = defaults();
    state
}

/// The data, state, config and cache places when no variable moves them:
/// Banda's folder in each of the system's own, as XDG names them on Linux;
/// on Windows a folder of each in Banda's folder in `%LOCALAPPDATA%`.
fn defaults() -> [Option<PathBuf>; 4] {
    #[cfg(windows)]
    return dirs::data_local_dir().map_or_else(Default::default, |local| {
        windows::defaults_in(&local, FOLDER).map(Some)
    });
    #[cfg(not(windows))]
    [
        dirs::data_dir(),
        state_base(),
        dirs::config_dir(),
        dirs::cache_dir(),
    ]
    .map(|base| base.map(|base| base.join(FOLDER)))
}

/// The variable `variable`'s place, when it is set.
fn named(variable: &str) -> Option<PathBuf> {
    std::env::var_os(variable)
        .filter(|set| !set.is_empty())
        .map(PathBuf::from)
}

fn place(variable: &str, default: Option<PathBuf>) -> Result<PathBuf, Failure> {
    named(variable).or(default).ok_or_else(|| {
        Failure::broken(format!(
            "Set {variable}: this system has no default place for it."
        ))
    })
}

impl Places {
    /// Banda's own folders, every Banda's on this machine, but this one's
    /// data, which the kernel knows: this one's state, config and cache,
    /// wherever a variable moved them, and each Banda's folder in the
    /// system's own places. The kernel makes a Project of none of them
    /// (#2273).
    pub fn own(&self) -> Vec<PathBuf> {
        #[cfg(windows)]
        let bases = [dirs::data_local_dir()];
        #[cfg(not(windows))]
        let bases = [
            dirs::data_dir(),
            state_base(),
            dirs::config_dir(),
            dirs::cache_dir(),
        ];
        let every = bases.into_iter().flatten();
        let every = every.flat_map(|base| FOLDERS.map(|folder| base.join(folder)));
        [&self.state, &self.config, &self.cache]
            .map(PathBuf::clone)
            .into_iter()
            .chain(every)
            .collect()
    }

    pub fn from_env() -> Result<Places, Failure> {
        let [root, data, state, config, cache] = VARIABLES;
        let [data_at, state_at, config_at, cache_at] = defaults();
        let places = Places {
            root: place(root, dirs::home_dir().map(|home| home.join("Banda")))?,
            data: place(data, data_at)?,
            state: place(state, state_at)?,
            config: place(config, config_at)?,
            cache: place(cache, cache_at)?,
        };
        #[cfg(windows)]
        windows::in_the_profile(&places, |variable| named(variable).is_some())?;
        Ok(places)
    }

    /// Every place under `base`, by its name: for tests.
    #[cfg(test)]
    pub fn under(base: &Path) -> Places {
        let at = |name: &str| base.join(name);
        Places {
            root: at("root"),
            data: at("data"),
            state: at("state"),
            config: at("config"),
            cache: at("cache"),
        }
    }

    /// Each place by the variable that moves it, so an engine started
    /// apart, as the session's service, keeps its things where its
    /// starter finds them.
    pub fn variables(&self) -> [(&'static str, &Path); 5] {
        let [root, data, state, config, cache] = VARIABLES;
        [
            (root, &self.root),
            (data, &self.data),
            (state, &self.state),
            (config, &self.config),
            (cache, &self.cache),
        ]
    }

    pub fn harnesses(&self) -> PathBuf {
        self.config.join("harnesses.toml")
    }

    /// Where the machine's Accounts are (ADR 0158, decision 4): Banda's,
    /// for Banda and Banda Dev both, so the two read one list, make
    /// folders in one place and keep keys under one name. A build from a
    /// checkout, a place a variable moved, and Windows yet, keep their own.
    pub fn accounts(&self) -> AccountPlaces {
        let own = AccountPlaces {
            list: self.harnesses(),
            folders: self.data.join("accounts"),
            before: None,
            service: FOLDER,
            secrets: self.state.join("secrets"),
            marks: self.state.join("keys-to-forget"),
        };
        let shared = |place: &Path| shared_place(FOLDER, place).filter(|_| cfg!(unix));
        match (
            shared(&self.config),
            shared(&self.data),
            shared(&self.state),
        ) {
            (Some(config), Some(data), Some(state)) => AccountPlaces {
                list: config.join("harnesses.toml"),
                folders: data.join("accounts"),
                before: Some(own.folders),
                service: "banda",
                secrets: state.join("secrets"),
                marks: own.marks,
            },
            _ => own,
        }
    }

    /// Where Files keeps files' small pictures (ADR 0073, step F6).
    pub fn thumbnails(&self) -> PathBuf {
        self.cache.join("thumbnails")
    }

    /// The Apps installed on this machine from a folder, each a copy of
    /// the folder it came from (ADR 0126, decision 5).
    pub fn installed(&self) -> PathBuf {
        self.data.join("apps")
    }

    /// This machine's scope: the store and log of its modules, as the
    /// workspaces (ADR 0025, decision 1). It is laid out as a Project's data
    /// is (ADR 0026): the manifest, the store and the lock.
    pub fn machine(&self) -> PathBuf {
        self.state.join("machine")
    }

    /// Where the engine and the window write their logs (ADR 0039,
    /// decision 1).
    pub fn logs(&self) -> PathBuf {
        self.state.join("logs")
    }

    /// Where the engine's panic hook leaves its panics for the problems
    /// module (ADR 0039, decision 1).
    pub fn problems(&self) -> PathBuf {
        self.state.join("problems")
    }

    /// Where the window listens for `banda menu` while it is open: a
    /// socket in the state folder, or on Windows a pipe named for it
    /// (window.rs).
    pub fn window(&self) -> PathBuf {
        crate::window::place(&self.state)
    }

    /// Held by the engine while it runs: one engine per state folder.
    pub fn lock(&self) -> PathBuf {
        self.state.join("engine.lock")
    }

    /// How the engine's last run went: since when, where it listened, and
    /// how it left (`run.rs`).
    pub fn run(&self) -> PathBuf {
        self.state.join("run.json")
    }

    /// This host's passes, hashed (ADR 0083, decision 2).
    pub fn passes(&self) -> PathBuf {
        self.state.join("passes.sqlite3")
    }

    /// The modes the Person chose for each Harness's new Threads in
    /// Settings, which only Full access the Person chose there counts by
    /// where the fence does not hold (ADR 0083, F0-3).
    pub fn modes_chosen(&self) -> PathBuf {
        self.state.join(banda_agents::chosen_modes::FILE)
    }

    /// The Person who owns this machine's Projects, made on first use.
    pub fn owner(&self) -> std::io::Result<PersonId> {
        let path = self.state.join(OWNER);
        match std::fs::read(&path) {
            Ok(bytes) => serde_json::from_slice::<Owner>(&bytes)
                .map(|o| o.person)
                .map_err(std::io::Error::other),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                let person = PersonId::new();
                write_private(&path, &serde_json::to_vec(&Owner { person })?)?;
                Ok(person)
            }
            Err(error) => Err(error),
        }
    }

    /// Where the running engine listens.
    pub fn running(&self) -> Result<Running, Failure> {
        let path = self.state.join(RUNNING);
        let bytes = std::fs::read(&path).map_err(|_| {
            Failure::Away("Banda's engine is not running. Start it with: banda serve".to_owned())
        })?;
        serde_json::from_slice(&bytes)
            .map_err(|e| Failure::broken(format!("{} does not parse: {e}", path.display())))
    }

    /// Tells clients where the engine listens.
    pub fn announce(&self, running: &Running) -> std::io::Result<()> {
        write_private(
            &self.state.join(RUNNING),
            &serde_json::to_vec_pretty(running)?,
        )
    }

    /// The engine no longer listens.
    pub fn withdraw(&self) {
        let _ = std::fs::remove_file(self.state.join(RUNNING));
    }

    /// Keeps this run's `secret` for the copy the engine moves onto in its
    /// own process: its windows' clients reconnect with the secret they
    /// have, and nothing they follow sees a new engine.
    pub fn keep_secret(&self, secret: &str) -> std::io::Result<()> {
        let moving = Moving {
            pid: std::process::id(),
            secret: secret.to_owned(),
        };
        write_private(&self.state.join(MOVING), &serde_json::to_vec(&moving)?)
    }

    /// The secret the engine kept as it moved onto this copy, in this
    /// process; taken once. One kept for another process, as a move that
    /// could not run its copy left it, is gone and gives none.
    pub fn kept_secret(&self) -> Option<String> {
        let path = self.state.join(MOVING);
        let bytes = std::fs::read(&path).ok()?;
        let _ = std::fs::remove_file(&path);
        let moving: Moving = serde_json::from_slice(&bytes).ok()?;
        (moving.pid == std::process::id()).then_some(moving.secret)
    }
}

/// Writes a file only this user can read, whole or not at all.
pub fn write_private(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    banda_system::host::write_private(path, bytes)
}

/// [`write_private`], not waited for on the disk: for a file that matters
/// only until the system starts again, which an OS crash may leave as it
/// was or empty.
#[cfg(any(target_os = "macos", all(test, unix)))]
pub fn write_private_unsynced(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    banda_system::host::write_private_unsynced(path, bytes)
}

#[cfg(test)]
mod moving_tests {
    use super::*;

    #[cfg(unix)]
    #[test]
    fn banda_dev_s_copy_is_there_as_banda_dev_too_and_no_other_program_is() {
        let base = tempfile::tempdir().unwrap();
        let data = dunce::canonicalize(base.path()).unwrap();
        let program = |at: &str| {
            let program = data.join(at).join("banda");
            std::fs::create_dir_all(program.parent().unwrap()).unwrap();
            std::fs::write(&program, "the program").unwrap();
            program
        };
        let copy = program("engine/0.1763.0");
        also_named_in("banda-dev", &copy, &data);
        also_named_in("banda-dev", &copy, &data);
        let named = copy.with_file_name("banda-dev");
        assert_eq!(std::fs::read_link(&named).unwrap(), Path::new("banda"));
        assert_eq!(std::fs::read_to_string(named).unwrap(), "the program");
        // Banda's is `banda` already; a checkout's has no command.
        for folder in ["banda", "banda-local"] {
            let copy = program(&format!("engine/of-{folder}"));
            also_named_in(folder, &copy, &data);
            let beside = std::fs::read_dir(copy.parent().unwrap()).unwrap();
            assert_eq!(beside.count(), 1, "{folder}");
        }
        // Only beside a copy the app keeps: not where it was packed.
        let packed = program("app/resources");
        also_named_in("banda-dev", &packed, &data);
        assert!(!packed.with_file_name("banda-dev").exists());
    }

    #[test]
    fn a_secret_kept_for_a_move_is_taken_once_and_only_by_its_own_process() {
        let base = tempfile::tempdir().unwrap();
        let places = Places::under(base.path());
        std::fs::create_dir_all(&places.state).unwrap();
        places.keep_secret("kept").unwrap();
        assert_eq!(places.kept_secret().as_deref(), Some("kept"));
        assert_eq!(places.kept_secret(), None, "taken once");
        // One a move of another process left behind gives none.
        let other = Moving {
            pid: std::process::id().wrapping_add(1),
            secret: "theirs".into(),
        };
        write_private(
            &places.state.join(MOVING),
            &serde_json::to_vec(&other).unwrap(),
        )
        .unwrap();
        assert_eq!(places.kept_secret(), None);
        assert!(!places.state.join(MOVING).exists());
    }

    #[test]
    fn banda_dev_finds_banda_s_accounts_beside_its_own_places() {
        let home = Path::new("/home/p/.config/banda-dev");
        assert_eq!(
            shared_place("banda-dev", home),
            Some(PathBuf::from("/home/p/.config/banda"))
        );
        assert_eq!(
            shared_place("banda-dev", Path::new("/tmp/trial/config")),
            None
        );
        assert_eq!(
            shared_place("banda", Path::new("/home/p/.config/banda")),
            None
        );
        assert_eq!(
            shared_place("banda-local", Path::new("/home/p/.config/banda-local")),
            None
        );
    }
}
