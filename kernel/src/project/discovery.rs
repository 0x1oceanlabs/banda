//! What a Project discovers in its folder when it opens or is refreshed.

use super::Project;
use crate::sign::{self, Kept, Picked};
use crate::{Error, Kernel, ProjectId, ProjectSummary};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Weak};
use std::time::SystemTime;
use tokio::sync::{oneshot, watch};

/// Directory events include unrelated work. Only a change to an input
/// justifies another adapter read. For a directory entry, its presence
/// matters, not every write to something inside it.
#[derive(PartialEq)]
enum Stamp {
    Directory(Option<SystemTime>),
    File(Option<SystemTime>, u64),
}

fn stamp(file: &Path) -> Option<Stamp> {
    let about = file.metadata().ok()?;
    Some(if about.is_dir() {
        Stamp::Directory(about.created().ok())
    } else {
        Stamp::File(about.modified().ok(), about.len())
    })
}

struct Inputs {
    watch: crate::Watch,
    files: Vec<(PathBuf, Option<Stamp>)>,
}

impl Inputs {
    fn new(paths: Vec<PathBuf>) -> Option<Self> {
        if paths.is_empty() {
            return None;
        }
        let dirs = paths.iter().filter_map(|p| p.parent().map(Path::to_owned));
        let watch = banda_system::kernel::watch(dirs).ok()?;
        if watch.watched().is_empty() {
            return None;
        }
        let files = paths
            .into_iter()
            .map(|path| {
                let before = stamp(&path);
                (path, before)
            })
            .collect();
        Some(Self { watch, files })
    }

    // Let the watch go before the next read registers its paths. An
    // input directory replaced at the same path can have a new inode.
    async fn changed(mut self) -> bool {
        while let Some(event) = self.watch.next().await {
            if matches!(event, banda_system::Changed::Again(_))
                || self
                    .files
                    .iter()
                    .any(|(path, before)| stamp(path) != *before)
            {
                return true;
            }
        }
        false
    }
}

struct Source {
    project: Weak<Project>,
    adapter: Arc<dyn crate::Copier>,
    folder: PathBuf,
    closed: oneshot::Receiver<()>,
}

impl Source {
    fn start(project: &Weak<Project>) -> Option<Self> {
        let open = project.upgrade()?;
        let adapter = open.copier().ok()?.clone();
        let mut active = open.source_watch.lock().unwrap();
        let manifest = open.manifest.lock().unwrap();
        if manifest.scratch {
            return None;
        }
        let (cancel, closed) = oneshot::channel();
        *active = Some(cancel);
        Some(Self {
            project: project.clone(),
            adapter,
            folder: manifest.folder.clone(),
            closed,
        })
    }

    async fn read(&mut self, notify: Option<&watch::Sender<()>>) -> Option<Inputs> {
        let inputs = Inputs::new(self.adapter.source_files(&self.folder));
        let key = self.adapter.source(&self.folder).await;
        let open = self.project.upgrade()?;
        // A refresh or a move during the read invalidates its answer.
        let _active = open.source_watch.lock().unwrap();
        if !matches!(
            self.closed.try_recv(),
            Err(oneshot::error::TryRecvError::Empty)
        ) {
            return None;
        }
        let mut manifest = open.manifest.lock().unwrap();
        if manifest.folder != self.folder {
            return None;
        }
        if manifest.source != key {
            manifest.source = key;
            if let Some(notify) = notify {
                notify.send_replace(());
            }
        }
        inputs
    }

    async fn follow(mut self, mut inputs: Inputs, changed: watch::Sender<()>) {
        loop {
            tokio::select! {
                _ = &mut self.closed => return,
                more = inputs.changed() => if !more { return; },
            }
            let Some(next) = self.read(Some(&changed)).await else {
                return;
            };
            inputs = next;
        }
    }
}

impl Kernel {
    /// Start following an open Project as soon as it is added or
    /// created. Even a new empty folder can acquire a source later.
    pub(crate) async fn discover_source(&self, id: ProjectId) -> Option<Arc<Project>> {
        let project = self.project(id).await.ok()?;
        Project::find_source(&Arc::downgrade(&project), self.sources.clone()).await;
        Some(project)
    }
}

impl Project {
    /// Discover a source beside the sign. Watch before reading, even
    /// when the folder has no source yet. A watch holds neither the
    /// Project's store lock nor the kernel open.
    pub(crate) async fn find_source(project: &Weak<Self>, changed: watch::Sender<()>) {
        if let Some(mut source) = Source::start(project)
            && let Some(inputs) = source.read(None).await
        {
            tokio::spawn(source.follow(inputs, changed));
        }
    }

    /// Looks in its folder for its sign's picture again (ADR 0070, decision
    /// 2), and keeps what it finds, or lets go of what it found before.
    pub(crate) fn find_sign(&self) -> Result<ProjectSummary, Error> {
        match self.sign_wanted() {
            Some((folder, name)) => self.keep_sign(sign::find(&folder, &name)),
            None => Ok(self.summary()),
        }
    }

    /// Where to look for its sign's picture, and for which name; none when
    /// it is not looked for: a picture the Person picked stays, and No
    /// Project's has none.
    pub(crate) fn sign_wanted(&self) -> Option<(PathBuf, String)> {
        let manifest = self.manifest.lock().unwrap();
        let picked = matches!(manifest.sign, Some(Picked::Picture { .. }));
        (!manifest.scratch && !picked).then(|| (manifest.folder.clone(), manifest.name.clone()))
    }

    /// Keeps `found` as its sign's picture, or lets go of the one found
    /// before; nothing is written when it is the same.
    pub(crate) fn keep_sign(&self, found: Option<sign::Found>) -> Result<ProjectSummary, Error> {
        let before = self.manifest.lock().unwrap().picture.clone();
        let same = |found: &sign::Found| {
            before.as_ref().is_some_and(|kept| {
                kept.found.as_deref() == Some(&found.path)
                    && kept.version == sign::version(&found.bytes)
            })
        };
        let kept = match found {
            Some(found) if same(&found) => return Ok(self.summary()),
            Some(found) => Some(sign::keep(
                &self.data,
                found.kind,
                &found.bytes,
                Some(found.path),
            )?),
            None if before.as_ref().is_none_or(|kept| kept.found.is_none()) => {
                return Ok(self.summary());
            }
            None => {
                sign::forget(&self.data);
                None
            }
        };
        self.change(|manifest| manifest.picture = kept)
    }

    /// The picture its sign keeps, found or picked.
    pub(crate) fn picture(&self) -> Option<Kept> {
        self.manifest.lock().unwrap().picture.clone()
    }
}
