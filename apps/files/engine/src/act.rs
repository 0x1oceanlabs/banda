//! Disk mutations, copy/move jobs, Trash, search, thumbnails, file info and
//! folder sizing handlers for [`Files`].

use crate::entry::entry;
use crate::model::{
    CancelAsk, Done, Info, InfoAsk, ItemsAsk, Job, MakeAsk, Making, MoveAsk, RenameAsk, SearchAsk,
    Searched, SizeAsk, Step, Thumb, ThumbAsk, TrashAsk, Trashcan,
};
use crate::{
    Files, amiss, blocking, carried, fence_of, info, ops, reached, reaching, renames, search, send,
    shown, started, thumb, trashcan, unchanged,
};
use banda_kernel::{Call, Nothing, Reach, Refusal, Stream};
use banda_system::host;
use serde_json::Value;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

impl Files {
    pub(crate) async fn make(&self, call: Call, ask: MakeAsk) -> Result<Done, Refusal> {
        if let Some(why) = ops::misnamed(&ask.name) {
            return Err(Refusal::invalid(why));
        }
        let path = Reach::of(&call, &ask.dir)?.into_path().join(&ask.name);
        let named = shown(&path);
        self.fence(&call, &path, &named, false)?;
        let folder = ask.kind == Making::Folder;
        let made = reaching(&call, {
            let path = path.clone();
            move || ops::make(&path, folder)
        });
        made.await?.map_err(|e| unchanged(&named, &e))?;
        Ok(Done {
            paths: vec![named.clone()],
            undo: vec![Step::Trash { paths: vec![named] }],
            ..Done::default()
        })
    }

    pub(crate) async fn rename(&self, call: Call, ask: RenameAsk) -> Result<Done, Refusal> {
        self.renamed(&call, ask).await
    }

    /// Renames what `ask` names: `files.rename`, and each of `rename_all`.
    pub(crate) async fn renamed(&self, call: &Call, ask: RenameAsk) -> Result<Done, Refusal> {
        if let Some(why) = ops::misnamed(&ask.name) {
            return Err(Refusal::invalid(why));
        }
        let from = entry(call, &ask.path)?;
        let to = from.with_file_name(&ask.name);
        self.fence(call, &from, &ask.path, true)?;
        self.fence(call, &to, &ask.name, false)?;
        let was = renames::name_of(&shown(&from));
        let renamed = reaching(call, {
            let (from, to) = (from.clone(), to.clone());
            move || ops::rename(&from, &to)
        });
        renamed.await?.map_err(|e| match e.kind() {
            std::io::ErrorKind::AlreadyExists => unchanged(&ask.name, &e),
            _ => unchanged(&ask.path, &e),
        })?;
        let now = shown(&to);
        let undo = if from == to {
            Vec::new()
        } else {
            vec![Step::Rename {
                path: now.clone(),
                name: was,
            }]
        };
        Ok(Done {
            paths: vec![now],
            undo,
            ..Done::default()
        })
    }

    pub(crate) async fn r#move(&self, call: Call, ask: MoveAsk) -> Result<Stream, Refusal> {
        self.job(call, ask, false).await
    }

    pub(crate) async fn copy(&self, call: Call, ask: MoveAsk) -> Result<Stream, Refusal> {
        self.job(call, ask, true).await
    }

    /// A move or a copy: checked and planned before it is heard, then run
    /// off the engine's threads, saying how far it is.
    async fn job(&self, call: Call, ask: MoveAsk, copy: bool) -> Result<Stream, Refusal> {
        let dir = Reach::of(&call, &ask.dir)?.into_path();
        self.fence(&call, &dir, &ask.dir, false)?;
        let mut sources = Vec::new();
        for asked in &ask.paths {
            let from = entry(&call, asked)?;
            // What a copy takes is only read.
            if !copy {
                self.fence(&call, &from, asked, true)?;
            }
            sources.push((asked.clone(), from));
        }
        let planned = reaching(&call, {
            let (dir, asked_dir) = (dir.clone(), ask.dir.clone());
            let (clash, answers) = (ask.clash, ask.answers.clone());
            move || -> Result<_, Refusal> {
                if !dir.is_dir() {
                    return Err(Refusal::not_found(format!(
                        "{asked_dir} is not a folder there."
                    )));
                }
                for (asked, from) in &sources {
                    if !ops::there(from) {
                        return Err(Refusal::not_found(format!("{asked} is not there.")));
                    }
                    if !from.is_symlink() && from.is_dir() && host::within(&dir, from) {
                        return Err(Refusal::invalid(format!("{asked} cannot go into itself.")));
                    }
                }
                Ok(ops::plan(&sources, &dir, copy, clash, &answers))
            }
        });
        let planned = planned.await??;
        let (say, heard) = tokio::sync::mpsc::channel(16);
        let plan = match planned {
            Ok(plan) => plan,
            Err(clashes) => {
                let _ = send(&say, &Job::Clashes { clashes }).await;
                return Ok(heard);
            }
        };
        self.run(&call, ask.job, say, move |run| ops::run(plan, copy, run))?;
        Ok(heard)
    }

    /// Runs `work`, a job planned, off the engine's threads: it says how
    /// far it is and ends with what it did, and stops when the caller
    /// lets go or, named, when `files.cancel` says.
    pub(crate) fn run(
        &self,
        call: &Call,
        job: Option<String>,
        say: tokio::sync::mpsc::Sender<Value>,
        work: impl FnOnce(&mut ops::Run<'_>) -> Done + Send + 'static,
    ) -> Result<(), Refusal> {
        let stop = Arc::new(AtomicBool::new(false));
        let jobs = self.jobs.clone();
        let job = job.map(|job| (call.project().id(), job));
        if let Some(job) = &job {
            let mut running = jobs.lock().unwrap();
            if running.contains_key(job) {
                return Err(Refusal::conflict(
                    "A job of that name runs in this Project already.",
                ));
            }
            running.insert(job.clone(), stop.clone());
        }
        let named = job.clone();
        let started = started(call, move || {
            let mut tell = |piece: Job| {
                if let Ok(piece) = serde_json::to_value(piece) {
                    let _ = say.blocking_send(piece);
                }
            };
            let stopped = || stop.load(Ordering::Relaxed) || say.is_closed();
            let mut run = ops::Run {
                stop: &stopped,
                tell: &mut tell,
            };
            let done = work(&mut run);
            if let Some(job) = job {
                jobs.lock().unwrap().remove(&job);
            }
            tell(Job::Done(done));
        });
        // One that never started leaves its name free.
        if started.is_err()
            && let Some(job) = named
        {
            self.jobs.lock().unwrap().remove(&job);
        }
        started
    }

    pub(crate) async fn cancel(&self, call: Call, ask: CancelAsk) -> Result<(), Refusal> {
        let job = (call.project().id(), ask.job.clone());
        if let Some(stop) = self.jobs.lock().unwrap().get(&job) {
            stop.store(true, Ordering::Relaxed);
        }
        if carried::person_only(&call).is_ok()
            && let Ok(folder) = carried::folder(call.project().data(), &ask.job)
        {
            blocking(move || carried::forget(&folder)).await?;
        }
        Ok(())
    }

    pub(crate) async fn trash(&self, call: Call, ask: TrashAsk) -> Result<Done, Refusal> {
        let mut paths = Vec::new();
        for asked in &ask.paths {
            let path = entry(&call, asked)?;
            self.fence(&call, &path, asked, true)?;
            paths.push(path);
        }
        let put = blocking(move || {
            if let Some(gone) = paths.iter().find(|path| !ops::there(path)) {
                return Err(Refusal::not_found(format!("{} is not there.", shown(gone))));
            }
            let since = trashcan::now();
            let put = trashcan::put(&paths);
            Ok((trashcan::ids(&paths[..put.went], since), put))
        });
        let (ids, put) = put.await??;
        if put.went == 0
            && let Some(why) = put.failed
        {
            return Err(Refusal::conflict(why));
        }
        let undo = if ids.is_empty() {
            Vec::new()
        } else {
            vec![Step::Restore { items: ids }]
        };
        Ok(Done {
            undo,
            failed: put.failed,
            ..Done::default()
        })
    }

    pub(crate) async fn trashed(&self, call: Call, _: Nothing) -> Result<Trashcan, Refusal> {
        let reached = reached(&call);
        let items = blocking(move || trashcan::list(reached)).await?;
        let items =
            items.map_err(|why| Refusal::conflict(format!("The Trash cannot be read: {why}")))?;
        Ok(Trashcan { items })
    }

    pub(crate) async fn restore(&self, call: Call, ask: ItemsAsk) -> Result<Done, Refusal> {
        let reached = reached(&call);
        // Each goes back only where the caller may write, as Files writes:
        // where its place really is, its links followed.
        let (config, kept) = (self.config.clone(), self.kept_from(&call));
        let fence = move |path: &Path| {
            let real = Reach::of(&call, path)?.into_path();
            fence_of(config.as_deref(), &kept, &real, &shown(path), true)
        };
        let back = blocking(move || trashcan::restore(&ask.items, reached, fence)).await?;
        let back: Vec<String> = back?.iter().map(|path| shown(path)).collect();
        Ok(Done {
            undo: vec![Step::Trash {
                paths: back.clone(),
            }],
            paths: back,
            ..Done::default()
        })
    }

    pub(crate) async fn delete(&self, call: Call, ask: ItemsAsk) -> Result<u32, Refusal> {
        let reached = reached(&call);
        let gone = blocking(move || trashcan::purge(Some(&ask.items), reached)).await?;
        Ok(u32::try_from(gone.map_err(Refusal::conflict)?).unwrap_or(u32::MAX))
    }

    pub(crate) async fn empty(&self, call: Call, _: Nothing) -> Result<u32, Refusal> {
        let reached = reached(&call);
        let gone = blocking(move || trashcan::purge(None, reached)).await?;
        Ok(u32::try_from(gone.map_err(Refusal::conflict)?).unwrap_or(u32::MAX))
    }

    pub(crate) async fn search(&self, call: Call, ask: SearchAsk) -> Result<Stream, Refusal> {
        let asked = ask.dir.clone().unwrap_or_default();
        let dir = Reach::of(&call, &asked)?.into_path();
        if !dir.is_dir() {
            return Err(Refusal::not_found(format!(
                "{asked} is not a folder there."
            )));
        }
        if ask.query.is_empty() {
            return Err(Refusal::invalid("Search for what?"));
        }
        let matcher = search::matcher(&ask)
            .map_err(|why| Refusal::invalid(format!("The pattern does not read: {why}")))?;
        let limit = ask.limit.unwrap_or(search::LIMIT).clamp(1, search::MOST) as usize;
        let (say, heard) = tokio::sync::mpsc::channel(16);
        started(&call, move || {
            search::search(&dir, &matcher, limit, &mut |piece: Searched| {
                serde_json::to_value(piece).is_ok_and(|piece| say.blocking_send(piece).is_ok())
            });
        })?;
        Ok(heard)
    }

    pub(crate) async fn thumb(&self, call: Call, ask: ThumbAsk) -> Result<Option<Thumb>, Refusal> {
        let path = Reach::of(&call, &ask.path)?.into_path();
        let size = thumb::made_at(ask.size);
        let thumbs = self.thumbs.clone();
        let looked = blocking({
            let thumbs = thumbs.clone();
            move || thumbs.look(&path, size)
        });
        let file = match looked.await? {
            thumb::Looked::Done(png) => return Ok(png.map(thumb::Png::answer)),
            thumb::Looked::Make(file) => file,
        };
        let _turn = (thumbs.decoding.acquire().await).map_err(|_| Refusal::internal())?;
        let made = blocking({
            let thumbs = thumbs.clone();
            move || thumbs.make(&file, size)
        });
        Ok(made.await?.map(thumb::Png::answer))
    }

    pub(crate) async fn info(&self, call: Call, ask: InfoAsk) -> Result<Info, Refusal> {
        let own = entry(&call, &ask.path)?;
        let real = Reach::of(&call, &ask.path)?.into_path();
        let facts = blocking({
            let (own, real) = (own.clone(), real.clone());
            move || info::facts(&own, &real)
        });
        // The disk's facts and git's last commit, side by side.
        let (facts, commit) = tokio::join!(facts, info::last_commit(&real));
        let mut info = facts?.map_err(|e| amiss(&ask.path, &e))?;
        info.commit = commit.filter(|_| !info.dangling);
        Ok(info)
    }

    pub(crate) async fn size(&self, call: Call, ask: SizeAsk) -> Result<Stream, Refusal> {
        let dir = Reach::of(&call, &ask.path)?.into_path();
        if !dir.is_dir() {
            return Err(Refusal::invalid(format!("{} is not a folder.", ask.path)));
        }
        let (say, heard) = tokio::sync::mpsc::channel(4);
        started(&call, move || {
            info::count(&dir, &mut |counted| {
                serde_json::to_value(counted).is_ok_and(|piece| say.blocking_send(piece).is_ok())
            });
        })?;
        Ok(heard)
    }
}
