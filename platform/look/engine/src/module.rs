//! The look's part in the engine (ADR 0146, decision 2): a machine's
//! engine serves its machine's look, for a device with no files of its
//! own, as a browser tab and the phone.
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
//! It asks no Hyprland: a machine's service has no session, so no
//! compositor's socket. On a Hyprland machine `read` answers without the
//! compositor's corners, border and gaps, until the device names the
//! socket (ADR 0146, decision 3).

use crate::keys::Manifests;
use crate::{Files, Listed, Look, Places, SettingsFile, kept};
use banda_kernel::{
    Call, Error, Kind, Module, ModuleProject, Nothing, Refusal, Right, Scope, Stream, Tool, Watch,
    WeakModuleProject,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tokio::sync::{mpsc, watch};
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
        crate::resolve(&self.places, &|| None, &self.also, &self.manifests)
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

/// The look module, over this machine's places.
pub struct LookModule {
    source: Arc<Source>,
    /// The look as the follower last read it; none until it has.
    now: Arc<watch::Sender<Option<Arc<Now>>>>,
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
        }
    }

    async fn read(&self, _: Call, _: Nothing) -> Result<Look, Refusal> {
        let held = self.now.borrow().clone();
        if let Some(now) = held {
            return Ok(now.look.clone());
        }
        // Asked before the follower read it once.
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
/// of its files is in changes, when the files hold something else then.
/// It keeps no store open.
async fn follow(
    source: Arc<Source>,
    now: Arc<watch::Sender<Option<Arc<Now>>>>,
    project: WeakModuleProject,
) {
    let mut files = Files::default();
    let mut good: Option<Look> = None;
    let mut watch: Option<Watch> = None;
    let mut folders: Vec<PathBuf> = Vec::new();
    loop {
        let reads = source.clone();
        let Some((read, look)) = blocking(files, move |files| files.read(|| reads.resolve())).await
        else {
            return;
        };
        files = read;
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
            let Some((read, changed)) = blocking(files, |files| files.changed()).await else {
                return;
            };
            files = read;
            if changed {
                break;
            }
            let Some(watch) = &mut watch else {
                return;
            };
            if watch.next().await.is_none() {
                return;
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
        /// wrong in `problems`. It asks no Hyprland, so on a Hyprland
        /// machine the compositor's corners, border and gaps are not in
        /// it.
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
        tokio::spawn(follow(
            self.source.clone(),
            self.now.clone(),
            project.downgrade(),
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
            let places = Places::at(&config);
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
