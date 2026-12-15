//! The look's part in the engine (ADR 0146, decision 2): a machine's
//! engine serves its machine's look, to the desktop window on it
//! (decision 3) and to a device with no files of its own, as a browser
//! tab and the phone.
//!
//! `read` answers the [`Look`] as `banda look` prints it here, from this
//! machine's `look.toml`, its theme folders and what its system says of
//! itself (`device.json`); `themes` lists the themes it has; `changed`
//! says when the look reads otherwise, so a client reads it again and
//! asks on no timer.
//!
//! One follower reads the look for every client, as `banda look --follow`
//! does for one window: it reads again when a file the look was read from
//! changes, which the engine's one watcher tells it, and a file that does
//! not read keeps the last good look in force, with the new problems.
//!
//! A machine's service has no session, so no compositor's socket of its
//! own: on Hyprland the device names it in `device.json` (ADR 0146,
//! decision 3), and the look asks Hyprland through it, and reads again
//! when Hyprland reloads its config. With none named, or its socket
//! gone, `read` answers without the compositor's corners, border and
//! gaps.

use crate::keys::Manifests;
use crate::{Files, Hyprland, Listed, Look, Places, SettingsFile, kept};
use banda_kernel::{
    Call, Error, Kind, Module, ModuleProject, Nothing, Refusal, Right, Scope, Stream, Tool,
    WeakModuleProject,
};
use banda_system::Watch;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};
use tokio::sync::{Notify, mpsc, watch};
use ts_rs::TS;

/// The look reads otherwise now.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "look/")]
pub struct LookChanged {
    /// What tells this look from another: the same while `read` answers
    /// the same.
    pub rev: String,
}

/// What the look is read from on this machine.
struct Source {
    places: Places,
    /// The parts' settings files, which come with the look.
    also: Vec<SettingsFile>,
    /// Every part's actions and scopes, for the keys in force.
    manifests: Manifests,
}

impl Source {
    fn resolve(&self) -> crate::Resolved {
        crate::resolve_for_service(&self.places, &self.also, &self.manifests)
    }

    /// The Hyprland the device names in `device.json`, which the look
    /// reads and follows already; none while its socket is not there.
    fn hyprland(&self) -> Option<Hyprland> {
        crate::hyprland_named(&self.places)
    }
}

/// The look as it was last read, and its `rev`.
struct Now {
    look: Look,
    rev: String,
}

impl Now {
    fn of(look: Look) -> Now {
        let said = serde_json::to_vec(&look).expect("the look is plain data");
        let digest = Sha256::digest(said);
        Now {
            look,
            rev: format!("{digest:x}")[..16].to_owned(),
        }
    }
}

/// The follower's checks of its files, by number: a check finished says
/// `now` is the look of the files as they were when it started.
#[derive(Clone, Copy, Default)]
struct Checks {
    started: u64,
    finished: u64,
}

/// How `read` asks the follower to check its files now.
struct Asks {
    /// Wakes the follower for one check.
    asked: Arc<Notify>,
    /// The follower's checks; closed once the follower is gone.
    checks: watch::Receiver<Checks>,
}

/// The look module, over this machine's places.
pub struct LookModule {
    source: Arc<Source>,
    /// The look as the follower last read it; none until it has.
    now: Arc<watch::Sender<Option<Arc<Now>>>>,
    /// The follower's, once it is started.
    asks: OnceLock<Asks>,
}

impl LookModule {
    /// Over `places`, with the parts' settings files and every part's
    /// actions and scopes, as `banda look` is given them.
    pub fn new(places: Places, also: Vec<SettingsFile>, manifests: Manifests) -> Self {
        LookModule {
            source: Arc::new(Source {
                places,
                also,
                manifests,
            }),
            now: Arc::new(watch::Sender::new(None)),
            asks: OnceLock::new(),
        }
    }

    async fn read(&self, _: Call, _: Nothing) -> Result<Look, Refusal> {
        self.as_the_files_are().await
    }

    /// The look of the files as they are when it is asked: the follower
    /// checks them once more, and reads them again if they hold something
    /// else, before this answers what it keeps. A check that started
    /// before the ask may have read a file before it changed, so the ask
    /// waits for one that started after it; many asks share one.
    async fn as_the_files_are(&self) -> Result<Look, Refusal> {
        if let Some(asks) = self.asks.get() {
            let mut checks = asks.checks.clone();
            let before = checks.borrow().started;
            asks.asked.notify_one();
            // The follower gone, as with the watcher stopped, what is
            // kept is the answer.
            let _ = checks.wait_for(|checks| checks.finished > before).await;
        }
        let held = self.now.borrow().clone();
        if let Some(now) = held {
            return Ok(now.look.clone());
        }
        // No follower has read it.
        let source = self.source.clone();
        let read = tokio::task::spawn_blocking(move || source.resolve().look);
        read.await.map_err(|_| Refusal::internal())
    }

    async fn themes(&self, _: Call, _: Nothing) -> Result<Vec<Listed>, Refusal> {
        let source = self.source.clone();
        let listed = tokio::task::spawn_blocking(move || crate::themes(&source.places));
        listed.await.map_err(|_| Refusal::internal())
    }

    async fn changed(&self, _: Call, _: Nothing) -> Result<Stream, Refusal> {
        Ok(said(self.now.subscribe()))
    }
}

/// The look's `rev` as it is `now`, then again each time it is another.
fn said(mut now: watch::Receiver<Option<Arc<Now>>>) -> Stream {
    let (say, stream) = mpsc::channel(1);
    tokio::spawn(async move {
        loop {
            let rev = (now.borrow_and_update().as_ref()).map(|now| now.rev.clone());
            if let Some(rev) = rev {
                let Ok(piece) = serde_json::to_value(LookChanged { rev }) else {
                    return;
                };
                if say.send(piece).await.is_err() {
                    return;
                }
            }
            tokio::select! {
                changed = now.changed() => if changed.is_err() {
                    return;
                },
                () = say.closed() => return,
            }
        }
    });
    stream
}

/// Reads the look and keeps `now` current, until the engine's watcher
/// stops or the machine's store is closed: again each time a folder one
/// of its files is in changes, when the files hold something else then,
/// and each time the Hyprland the device names reloads its config, which
/// changes no file. It checks its files again each time `read` is
/// `asked`, and counts each check in `checks`. It keeps no store open.
async fn follow(
    source: Arc<Source>,
    now: Arc<watch::Sender<Option<Arc<Now>>>>,
    project: WeakModuleProject,
    asked: Arc<Notify>,
    checks: watch::Sender<Checks>,
) {
    let mut files = Files::default();
    let mut good: Option<Look> = None;
    let mut watch: Option<Watch> = None;
    let mut folders: Vec<PathBuf> = Vec::new();
    let reloaded = Arc::new(Notify::new());
    // The Hyprland whose reloads are heard, until its event socket closes.
    let mut heard: Option<Hyprland> = None;
    loop {
        let reads = source.clone();
        let read = move |files: &mut Files| (files.read(|| reads.resolve()), reads.hyprland());
        let Some((read, (look, hyprland))) = blocking(files, read).await else {
            return;
        };
        files = read;
        if let Some(hyprland) = hyprland.filter(|named| heard.as_ref() != Some(named)) {
            let reloaded = reloaded.clone();
            hyprland.on_reload(move || reloaded.notify_one());
            heard = Some(hyprland);
        }
        let wanted = folders_of(&files.watched, &files.followed);
        if wanted != folders {
            let Some(project) = project.upgrade() else {
                return;
            };
            watch = watched(&project, &wanted);
            folders = wanted;
        }
        let shown = kept(&mut good, look);
        now.send_if_modified(|held| {
            let same = held.as_ref().is_some_and(|held| held.look == shown);
            if !same {
                *held = Some(Arc::new(Now::of(shown)));
            }
            !same
        });
        // First with no change heard: one from before the folders were
        // watched is seen so.
        loop {
            checks.send_modify(|checks| checks.started += 1);
            let Some((read, changed)) = blocking(files, |files| files.changed()).await else {
                return;
            };
            files = read;
            if changed {
                break;
            }
            // `now` is the look of the files as this check found them.
            checks.send_modify(|checks| checks.finished = checks.started);
            let Some(watch) = &mut watch else {
                return;
            };
            tokio::select! {
                next = watch.next() => if next.is_none() {
                    return;
                },
                () = asked.notified() => {}
                () = reloaded.notified() => break,
            }
        }
    }
}

/// Runs `work` on `held` where it may read files, and gives `held` back.
async fn blocking<T, R>(
    mut held: T,
    work: impl FnOnce(&mut T) -> R + Send + 'static,
) -> Option<(T, R)>
where
    T: Send + 'static,
    R: Send + 'static,
{
    let done = tokio::task::spawn_blocking(move || {
        let made = work(&mut held);
        (held, made)
    });
    done.await.ok()
}

/// The engine's watch of `folders`; none, and said, when the system gives
/// no watcher.
fn watched(project: &ModuleProject, folders: &[PathBuf]) -> Option<Watch> {
    let watch = match project.watch(folders.iter().cloned()) {
        Ok(watch) => watch,
        Err(error) => {
            tracing::warn!(%error, "the look is not followed as its files change");
            return None;
        }
    };
    if let [folder, ..] = watch.limited() {
        tracing::warn!(
            folder = %folder.display(),
            "the system had no watch left for a folder of the look's, so the look is not \
             followed as its files change there: raise inotify's max_user_watches"
        );
    }
    Some(watch)
}

/// The folders whose changes tell that the look's files changed, as the
/// system names them. For a file or a folder `watched`: the folder it is
/// in, or the nearest one there is while it is not there yet, and that
/// folder's own, as a folder replaced whole, as Omarchy replaces its
/// current theme's, is a change in the folder it is in. For a link
/// `followed`: the folder it is in, and the one it leads to.
fn folders_of(watched: &[PathBuf], followed: &[PathBuf]) -> Vec<PathBuf> {
    let real = |folder: &Path| dunce::canonicalize(folder).unwrap_or_else(|_| folder.to_owned());
    let mut folders = BTreeSet::new();
    for path in watched {
        let Some(folder) = path.ancestors().find(|folder| folder.is_dir()) else {
            continue;
        };
        folders.insert(real(folder));
        if let Some(parent) = folder.parent().filter(|parent| parent.is_dir()) {
            folders.insert(real(parent));
        }
    }
    for link in followed {
        let named = link.parent().into_iter().flat_map(Path::ancestors);
        let leads = dunce::canonicalize(link).ok();
        let led = leads.as_deref().and_then(Path::parent);
        if let Some(folder) = named.chain(led).find(|folder| folder.is_dir()) {
            folders.insert(real(folder));
        }
        if let Some(folder) = led {
            folders.insert(folder.to_owned());
        }
    }
    folders.into_iter().collect()
}

banda_kernel::methods! {
    LookModule(Call) as "LookMethods" in "look/" {
        /// This machine's look, as `banda look` prints it here: its
        /// `look.toml`, its theme folders and what its system says of
        /// itself, resolved, with both schemes when the mode follows the
        /// system, so light or dark is picked where the screen is. A file
        /// that does not read keeps the last good look, with what is
        /// wrong in `problems`. On Hyprland it has the compositor's
        /// corners, border and gaps while the device names its socket
        /// (`device.json`) and the socket is there.
        call read(Nothing) -> Look, Read;
        /// The themes this machine has, as `banda look themes` lists
        /// them: each scheme of a theme of both by itself, with what its
        /// small picture is drawn with.
        call themes(Nothing) -> Vec<Listed>, Read;
        /// The look's `rev`: first as it is now, then again each time
        /// `read` answers otherwise, as a file it is read from changes.
        stream changed(Nothing) -> LookChanged, Read;
    }
}

#[async_trait::async_trait]
impl Module for LookModule {
    fn name(&self) -> &'static str {
        "look"
    }

    fn scope(&self) -> Scope {
        Scope::Machine
    }

    fn migrations(&self) -> &'static [&'static str] {
        &[]
    }

    fn right(&self, method: &str) -> Option<Right> {
        Self::method_right(method)
    }

    fn kind(&self, method: &str) -> Option<Kind> {
        Self::method_kind(method)
    }

    fn tools(&self) -> Vec<Tool> {
        Self::method_tools(self.name())
    }

    /// Starts the one follower of this machine's look.
    async fn opened(&self, project: ModuleProject) -> Result<(), Error> {
        let asked = Arc::new(Notify::new());
        let (checked, checks) = watch::channel(Checks::default());
        let asks = Asks {
            asked: asked.clone(),
            checks,
        };
        // Opened twice, the first follower is the one asked.
        let _ = self.asks.set(asks);
        tokio::spawn(follow(
            self.source.clone(),
            self.now.clone(),
            project.downgrade(),
            asked,
            checked,
        ));
        Ok(())
    }

    async fn call(&self, call: Call, method: &str, params: Value) -> Result<Value, Refusal> {
        self.dispatch(call, method, params).await
    }

    async fn stream(&self, call: Call, method: &str, params: Value) -> Result<Stream, Refusal> {
        self.dispatch_stream(call, method, params).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use banda_kernel::{Kernel, Participant, PersonId};
    use serde_json::json;
    use std::time::Duration;

    /// A machine with the look module alone, over a config folder of its
    /// own, and its Person.
    struct Machine {
        kernel: Arc<Kernel>,
        person: Participant,
        places: Places,
        _folder: tempfile::TempDir,
    }

    impl Machine {
        async fn open() -> Machine {
            let folder = tempfile::tempdir().unwrap();
            let config = folder.path().join("config");
            std::fs::create_dir_all(&config).unwrap();
            let mut places = Places::at(&config);
            places.device = Some(folder.path().join("state/device.json"));
            // Where a desktop keeps its wallpaper, for the test that
            // names one.
            places.home = Some(folder.path().to_owned());
            places.config_home = Some(folder.path().join("config-home"));
            let owner = PersonId::new();
            let root = folder.path().join("kernel");
            let kernel = Kernel::builder(root.join("projects"), root.join("data"), owner)
                .machine(root.join("machine"))
                .module(LookModule::new(
                    places.clone(),
                    Vec::new(),
                    Manifests::default(),
                ))
                .open()
                .await
                .unwrap();
            Machine {
                kernel,
                person: Participant::Person(owner),
                places,
                _folder: folder,
            }
        }

        async fn call(&self, method: &str) -> Value {
            let call = (self.kernel).call(self.person, method, None, None, Value::Null);
            call.await.unwrap()
        }

        /// What `banda look` prints over the same places.
        fn resolved(&self) -> Value {
            let none = Manifests::default();
            json!(crate::resolve(&self.places, &|| None, &[], &none).look)
        }
    }

    async fn next(stream: &mut Stream) -> LookChanged {
        let piece = tokio::time::timeout(Duration::from_secs(20), stream.recv())
            .await
            .expect("the look said nothing")
            .expect("the stream ended");
        serde_json::from_value(piece).unwrap()
    }

    #[tokio::test]
    async fn read_answers_what_banda_look_prints() {
        let machine = Machine::open().await;
        std::fs::write(machine.places.look_file(), "[tile]\nborder = 3\n").unwrap();
        let mut changed = (machine.kernel)
            .stream(machine.person, "look.changed", None, Value::Null)
            .await
            .unwrap();
        // The follower has read the file by the rev that is said of it.
        let mut read = machine.call("look.read").await;
        while read != machine.resolved() {
            next(&mut changed).await;
            read = machine.call("look.read").await;
        }
        assert_eq!(read["vars"]["--tile-border"], json!("3px"));
        assert_eq!(read["problems"], json!([]));
    }

    /// The engine's watcher tells of a change only once its folder has
    /// been quiet a moment, so each of these asks comes before it does.
    #[tokio::test]
    async fn read_answers_a_file_as_it_was_just_written() {
        let machine = Machine::open().await;
        let asked = async |method| {
            tokio::time::timeout(Duration::from_secs(20), machine.call(method))
                .await
                .expect("the look did not answer")
        };
        for border in 1..=12 {
            let said = format!("[tile]\nborder = {border}\n");
            std::fs::write(machine.places.look_file(), said).unwrap();
            let read = asked("look.read").await;
            assert_eq!(read["vars"]["--tile-border"], json!(format!("{border}px")));
        }
        // And what the device says, in a folder it makes as it writes.
        std::fs::write(machine.places.look_file(), "theme = \"macos\"\n").unwrap();
        let device = machine.places.device.clone().unwrap();
        std::fs::create_dir_all(device.parent().unwrap()).unwrap();
        for accent in ["#c2410c", "#0369a1", "#15803d"] {
            let facts = json!({ "accent": accent });
            std::fs::write(&device, facts.to_string()).unwrap();
            let read = asked("look.read").await;
            assert!(read["schemes"].to_string().contains(accent), "{accent}");
            assert_eq!(read, machine.resolved());
        }
        // Many asks at once all answer.
        std::fs::write(machine.places.look_file(), "[tile]\nborder = 7\n").unwrap();
        let (one, two, three) =
            tokio::join!(asked("look.read"), asked("look.read"), asked("look.read"));
        assert_eq!(one["vars"]["--tile-border"], json!("7px"));
        assert_eq!((&two, &three), (&one, &one));
    }

    #[tokio::test]
    async fn read_answers_with_the_follower_gone_or_never_started() {
        let folder = tempfile::tempdir().unwrap();
        let places = Places::at(folder.path());
        std::fs::write(places.look_file(), "[tile]\nborder = 3\n").unwrap();
        let module = LookModule::new(places, Vec::new(), Manifests::default());
        let read = async || {
            tokio::time::timeout(Duration::from_secs(20), module.as_the_files_are())
                .await
                .expect("the look did not answer")
                .unwrap()
        };
        // Never started, it reads the look itself.
        let kept = read().await;
        assert_eq!(kept.vars["--tile-border"], "3px");

        // Gone, as when the engine's watcher stopped: what it kept.
        let (checked, checks) = watch::channel(Checks::default());
        let asked = Arc::new(Notify::new());
        assert!(module.asks.set(Asks { asked, checks }).is_ok());
        module
            .now
            .send_replace(Some(Arc::new(Now::of(kept.clone()))));
        drop(checked);
        std::fs::write(module.source.places.look_file(), "[tile]\nborder = 9\n").unwrap();
        assert_eq!(read().await, kept);
    }

    #[tokio::test]
    async fn a_change_of_look_toml_is_said_and_a_file_that_does_not_read_keeps_the_look() {
        let machine = Machine::open().await;
        let mut changed = (machine.kernel)
            .stream(machine.person, "look.changed", None, Value::Null)
            .await
            .unwrap();
        let first = next(&mut changed).await;
        assert_eq!(first.rev.len(), 16);
        std::fs::write(machine.places.look_file(), "[tile]\nborder = 3\n").unwrap();
        let second = next(&mut changed).await;
        assert_ne!(second, first);
        let read = machine.call("look.read").await;
        assert_eq!(read["vars"]["--tile-border"], json!("3px"));
        assert_eq!(read, machine.resolved());

        // Written wrong, it is left out whole: the last good look stays,
        // with what is wrong.
        std::fs::write(machine.places.look_file(), "[tile\nborder = 9\n").unwrap();
        let third = next(&mut changed).await;
        assert_ne!(third, second);
        let read = machine.call("look.read").await;
        assert_eq!(read["vars"]["--tile-border"], json!("3px"));
        assert_eq!(read["problems"].as_array().map(Vec::len), Some(1));
    }

    #[tokio::test]
    async fn a_theme_written_later_is_followed_into_its_new_folder() {
        let machine = Machine::open().await;
        std::fs::write(machine.places.look_file(), "theme = \"sea\"\n").unwrap();
        let mut changed = (machine.kernel)
            .stream(machine.person, "look.changed", None, Value::Null)
            .await
            .unwrap();
        let mut read = machine.call("look.read").await;
        while read != machine.resolved() {
            next(&mut changed).await;
            read = machine.call("look.read").await;
        }
        assert_eq!(read["problems"].as_array().map(Vec::len), Some(1));

        // Its folder is not there yet, nor the folder of the themes.
        let theme = machine.places.own_themes().join("sea/theme.toml");
        std::fs::create_dir_all(theme.parent().unwrap()).unwrap();
        std::fs::write(&theme, "[colors]\naccent = \"#c2410c\"\n").unwrap();
        while read["problems"] != json!([]) {
            next(&mut changed).await;
            read = machine.call("look.read").await;
        }
        assert_eq!(read, machine.resolved());
        // And a change in the new folder is heard.
        std::fs::write(&theme, "[colors]\naccent = \"#0369a1\"\n").unwrap();
        let before = read;
        next(&mut changed).await;
        let read = machine.call("look.read").await;
        assert_ne!(read, before);
        assert_eq!(read, machine.resolved());
    }

    /// A Hyprland of a test's: its two sockets in a folder, as rounded
    /// as `rounding` says.
    #[cfg(target_os = "linux")]
    struct FakeHyprland {
        folder: PathBuf,
        rounding: Arc<std::sync::atomic::AtomicU32>,
        /// Who listens on its event socket.
        listeners: Arc<std::sync::Mutex<Vec<std::os::unix::net::UnixStream>>>,
    }

    #[cfg(target_os = "linux")]
    impl FakeHyprland {
        fn start(folder: PathBuf, rounding: u32) -> FakeHyprland {
            use std::io::{Read, Write};
            use std::os::unix::net::UnixListener;
            use std::sync::atomic::{AtomicU32, Ordering};
            std::fs::create_dir_all(&folder).unwrap();
            let rounding = Arc::new(AtomicU32::new(rounding));
            let asked = UnixListener::bind(folder.join(".socket.sock")).unwrap();
            let round = rounding.clone();
            std::thread::spawn(move || {
                for socket in asked.incoming() {
                    let Ok(mut socket) = socket else { return };
                    let mut request = [0; 256];
                    let read = socket.read(&mut request).unwrap_or(0);
                    let request = String::from_utf8_lossy(&request[..read]);
                    let answer = match request.trim_start_matches("j/getoption ") {
                        "decoration:rounding" => json!({ "int": round.load(Ordering::SeqCst) }),
                        "general:border_size" => json!({ "int": 2 }),
                        "general:gaps_in" => json!({ "custom": "5 5 5 5" }),
                        "animations:enabled" => json!({ "int": 1 }),
                        _ => json!({ "int": 0 }),
                    };
                    let _ = socket.write_all(answer.to_string().as_bytes());
                }
            });
            let events = UnixListener::bind(folder.join(".socket2.sock")).unwrap();
            let listeners = Arc::new(std::sync::Mutex::new(Vec::new()));
            let listening = listeners.clone();
            std::thread::spawn(move || {
                for socket in events.incoming().flatten() {
                    listening.lock().unwrap().push(socket);
                }
            });
            FakeHyprland {
                folder,
                rounding,
                listeners,
            }
        }

        /// Its config says `rounding` now, and it reloads it, once
        /// someone listens.
        async fn reload(&self, rounding: u32) {
            use std::io::Write;
            (self.rounding).store(rounding, std::sync::atomic::Ordering::SeqCst);
            while self.listeners.lock().unwrap().is_empty() {
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
            for listener in self.listeners.lock().unwrap().iter_mut() {
                listener.write_all(b"configreloaded>>\n").unwrap();
            }
        }
    }

    #[cfg(target_os = "linux")]
    #[tokio::test]
    async fn the_hyprland_the_device_names_is_asked_and_its_reload_heard() {
        let machine = Machine::open().await;
        let hyprland = FakeHyprland::start(machine._folder.path().join("hypr"), 12);
        let mut changed = (machine.kernel)
            .stream(machine.person, "look.changed", None, Value::Null)
            .await
            .unwrap();
        std::fs::write(
            machine.places.look_file(),
            "theme = \"banda\"\nhyprland = true\n",
        )
        .unwrap();
        // The window writes it, into a folder it makes.
        let device = machine.places.device.clone().unwrap();
        std::fs::create_dir_all(device.parent().unwrap()).unwrap();
        let facts = json!({ "hyprland": hyprland.folder });
        std::fs::write(&device, facts.to_string()).unwrap();
        let mut read = machine.call("look.read").await;
        while read["vars"]["--window-radius"] != json!("12px") {
            next(&mut changed).await;
            read = machine.call("look.read").await;
        }
        assert_eq!(read["vars"]["--tile-border"], json!("2px"));
        assert_eq!(read["vars"]["--gap-inner"], json!("5px"));
        assert_eq!(read["problems"], json!([]));

        // A reload changes no file.
        hyprland.reload(4).await;
        while read["vars"]["--window-radius"] != json!("4px") {
            next(&mut changed).await;
            read = machine.call("look.read").await;
        }

        // Its socket gone, the look is as with no Hyprland, and nothing
        // is wrong.
        std::fs::remove_file(hyprland.folder.join(".socket.sock")).unwrap();
        std::fs::write(
            machine.places.look_file(),
            "theme = \"banda\"\nhyprland = true\n\n[tile]\nborder = 3\n",
        )
        .unwrap();
        while read != machine.resolved() {
            next(&mut changed).await;
            read = machine.call("look.read").await;
        }
        assert_eq!(read["vars"]["--tile-border"], json!("3px"));
        assert_eq!(read["problems"], json!([]));
    }

    #[tokio::test]
    async fn the_desktop_the_device_names_gives_its_wallpaper() {
        let machine = Machine::open().await;
        let home = machine._folder.path().to_owned();
        let sea = home.join("Pictures/the sea.jpg");
        std::fs::create_dir_all(sea.parent().unwrap()).unwrap();
        std::fs::write(&sea, "a picture").unwrap();
        let hyprpaper = home.join("config-home/hypr/hyprpaper.conf");
        std::fs::create_dir_all(hyprpaper.parent().unwrap()).unwrap();
        std::fs::write(&hyprpaper, "wallpaper = DP-1, ~/Pictures/the sea.jpg\n").unwrap();
        let mut changed = (machine.kernel)
            .stream(machine.person, "look.changed", None, Value::Null)
            .await
            .unwrap();
        // A service's environment names no desktop: none named by the
        // device either, the desk is solid as before.
        next(&mut changed).await;
        let mut read = machine.call("look.read").await;
        assert_eq!(read["desk"]["wallpaper"], Value::Null);
        assert_eq!(read, machine.resolved());

        // The window writes it, into a folder it makes: here the folder
        // comes whole, so one change says both.
        let device = machine.places.device.clone().unwrap();
        let made = home.join("state.new");
        std::fs::create_dir_all(&made).unwrap();
        let facts = json!({ "desktop": "Hyprland:wlroots" });
        std::fs::write(made.join("device.json"), facts.to_string()).unwrap();
        std::fs::rename(&made, device.parent().unwrap()).unwrap();
        while read["desk"]["wallpaper"] == Value::Null {
            next(&mut changed).await;
            read = machine.call("look.read").await;
        }
        let found = dunce::canonicalize(&sea).unwrap();
        assert_eq!(read["desk"]["wallpaper"]["from"], json!("hyprpaper"));
        assert_eq!(
            read["desk"]["wallpaper"]["path"],
            json!(found.display().to_string())
        );
        assert_eq!(read["desk"]["glass"], json!(true));
        assert_eq!(read["problems"], json!([]));
    }

    #[tokio::test]
    async fn themes_lists_a_theme_folder() {
        let machine = Machine::open().await;
        let theme = machine.places.own_themes().join("sea/theme.toml");
        std::fs::create_dir_all(theme.parent().unwrap()).unwrap();
        std::fs::write(&theme, "[colors]\naccent = \"#c2410c\"\n").unwrap();
        let listed = machine.call("look.themes").await;
        assert_eq!(listed, json!(crate::themes(&machine.places)));
        let names: Vec<&str> = (listed.as_array().unwrap().iter())
            .filter_map(|theme| theme["name"].as_str())
            .collect();
        assert!(names.contains(&"sea-light"), "{names:?}");
        assert!(names.contains(&"sea-dark"), "{names:?}");
    }

    #[test]
    fn the_folders_watched_are_each_file_s_and_the_one_it_is_in() {
        let folder = tempfile::tempdir().unwrap();
        let root = dunce::canonicalize(folder.path()).unwrap();
        let config = root.join("config");
        std::fs::create_dir_all(config.join("themes")).unwrap();
        std::fs::create_dir_all(root.join("pictures")).unwrap();
        std::fs::write(root.join("pictures/sea.png"), "").unwrap();
        let watched = [
            config.join("look.toml"),
            // Not there yet: the nearest folder that is.
            config.join("themes/sea/theme.toml"),
        ];
        // A link that leads nowhere is watched where it would be.
        let followed = [root.join("pictures/sea.png"), config.join("background")];
        assert_eq!(
            folders_of(&watched, &followed),
            [
                root.clone(),
                config.clone(),
                config.join("themes"),
                root.join("pictures"),
            ]
        );
    }
}
