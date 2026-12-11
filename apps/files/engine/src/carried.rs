//! A file that comes from another machine (ADR 0120, decision 4). No
//! engine talks to another, so the Person's window carries it: it reads
//! the file from the machine that has it and writes each piece to this
//! one ([`take`]), which then puts the file in its folder ([`plan`],
//! [`land`]), as a move from the Project's data does, by the rule a copy
//! keeps for a name taken.
//!
//! A copy on its way is a folder of the Project's data, `copies/<job>/`:
//! its pieces as `part`, then, as it is placed, under the file's own
//! name. It goes as the copy lands or is cancelled
//! ([`forget`]), and what a copy left behind goes after a day ([`sweep`]).
//!
//! Only a Person's window carries so, as for a Thread's move (ADR 0116,
//! decision 4). An Agent brings one itself, where its Person trusts its
//! Project (ADR 0162, decision 7): this engine asks the other Project
//! for each piece ([`piece`]), walled there, by the Agent's rights, and
//! keeps and places it here the same way.

use crate::model::{BringAsk, Clash, Clashing, Done, Job, Piece, PieceAsk, PieceAt, PlaceAsk};
use crate::ops::{self, Plan, Run};
use crate::{
    Files, Stream, amiss, blocking, failed, reaching, reaching_in, send, walled_in, walls,
};
use banda_kernel::{Call, CommandId, Participant, ProjectId, Reach, Refusal, WeakModuleProject};
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

/// The most bytes one piece carries, as a piece of a Thread's move.
pub const PIECE: usize = 512 * 1024;
/// How long a copy that never landed keeps its pieces.
const DAY: Duration = Duration::from_secs(24 * 60 * 60);
/// The pieces of a copy, in its folder.
const PART: &str = "part";

pub fn person_only(call: &Call) -> Result<(), Refusal> {
    if call.participant().agent().is_some() {
        return Err(Refusal::forbidden(
            "Only a Person copies a file from another machine.",
        ));
    }
    Ok(())
}

/// The folder of copy `job` in the Project's data: the job's name is one
/// a window gives, letters, digits and `-`, so never a path.
pub fn folder(data: &Path, job: &str) -> Result<PathBuf, Refusal> {
    let plain = |c: char| c.is_ascii_alphanumeric() || c == '-';
    if job.is_empty() || job.len() > 64 || !job.chars().all(plain) {
        return Err(Refusal::invalid("That is no copy's job."));
    }
    Ok(copies(data).join(job))
}

fn copies(data: &Path) -> PathBuf {
    data.join("copies")
}

/// Up to [`PIECE`] bytes of the file at `path` from byte `at`, with its
/// whole size and its stamp: its size and the time it changed, which
/// another piece's must match, or the file changed meanwhile. Walled in
/// `folder`, it is opened beneath it on Linux, as `files.read` opens one,
/// so a link put there meanwhile leads nowhere outside.
pub fn piece(folder: Option<&Path>, path: &Path, at: u64) -> io::Result<(Vec<u8>, u64, String)> {
    use std::io::{Read, Seek, SeekFrom};
    let mut file = match folder {
        #[cfg(target_os = "linux")]
        Some(folder) => {
            use rustix::fs::{Mode, OFlags};
            let beneath = crate::beneath::Beneath::open(folder)?;
            File::from(beneath.file(path, OFlags::RDONLY, Mode::empty())?)
        }
        _ => File::open(path)?,
    };
    let found = file.metadata()?;
    if found.is_dir() {
        return Err(io::ErrorKind::IsADirectory.into());
    }
    let changed = (found.modified().ok())
        .and_then(crate::ms)
        .unwrap_or_default();
    let stamp = format!("{} {changed}", found.len());
    file.seek(SeekFrom::Start(at))?;
    let mut bytes = Vec::new();
    file.take(PIECE as u64).read_to_end(&mut bytes)?;
    Ok((bytes, found.len(), stamp))
}

/// Keeps a piece of a copy at byte `at`: the next one, or the first,
/// which begins the copy anew. `false` for any other.
pub fn take(folder: &Path, at: u64, piece: &[u8]) -> io::Result<bool> {
    if at == 0 {
        folder.parent().map(sweep);
        forget(folder);
    }
    fs::create_dir_all(folder)?;
    let mut file = File::options()
        .create(true)
        .append(true)
        .open(folder.join(PART))?;
    let size = file.metadata()?.len();
    if at != size {
        return Ok(false);
    }
    // A piece is kept whole or not at all, so the same one may come again.
    file.write_all(piece).inspect_err(|_| {
        let _ = file.set_len(size);
    })?;
    Ok(true)
}

/// What puts the file carried into `folder` in `dir` as `name`, when all
/// `size` bytes of it came: a move from the copy's folder, undone as a
/// copy is; or the name taken, to ask about.
pub fn plan(
    folder: &Path,
    dir: &Path,
    name: &str,
    size: u64,
    taken: Clash,
) -> Result<Result<Plan, Vec<Clashing>>, Refusal> {
    let again = || Refusal::conflict(format!("{name} did not come whole: copy it again."));
    let from = named(folder, name, size).map_err(|_| again())?;
    let came = fs::symlink_metadata(&from).ok();
    if came.is_none_or(|found| found.len() != size) {
        forget(folder);
        return Err(again());
    }
    let sources = [(name.to_owned(), from)];
    let plan = ops::plan(&sources, dir, false, taken, &BTreeMap::new());
    Ok(plan.map(|plan| Plan {
        arrives: true,
        ..plan
    }))
}

/// Runs `plan`, and removes what the copy kept once the file landed or
/// was skipped: stopped or refused by the disk, it stays for the next
/// try, a cancel or the sweep.
pub fn land(folder: &Path, plan: Plan, run: &mut Run<'_>) -> Done {
    let done = ops::run(plan, false, run);
    if done.failed.is_none() && !done.stopped {
        forget(folder);
    }
    done
}

/// The copy's pieces under the file's own name, in the copy's folder, so
/// they go from there as any file does: there already where a name taken
/// was asked about. A file of no bytes has no piece.
fn named(folder: &Path, name: &str, size: u64) -> io::Result<PathBuf> {
    let (part, named) = (folder.join(PART), folder.join(name));
    if size == 0 && !ops::there(&part) && !ops::there(&named) {
        fs::create_dir_all(folder)?;
        File::create_new(&part)?;
    }
    if ops::there(&part) {
        fs::rename(&part, &named)?;
    }
    Ok(named)
}

/// Removes what copy `folder` kept.
pub fn forget(folder: &Path) {
    ops::remove(folder);
}

/// Removes the copies nothing was written to for a day.
fn sweep(copies: &Path) {
    let Ok(entries) = fs::read_dir(copies) else {
        return;
    };
    let old = |path: &Path| {
        (fs::symlink_metadata(path).and_then(|found| found.modified()))
            .is_ok_and(|at| at.elapsed().is_ok_and(|since| since > DAY))
    };
    for entry in entries.flatten() {
        let folder = entry.path();
        let mut inside = fs::read_dir(&folder).into_iter().flatten().flatten();
        if old(&folder) && inside.all(|kept| old(&kept.path())) {
            forget(&folder);
        }
    }
}

impl Files {
    pub(crate) async fn take_piece(&self, call: Call, ask: PieceAsk) -> Result<(), Refusal> {
        use base64::Engine as _;
        person_only(&call)?;
        let folder = folder(call.project().data(), &ask.job)?;
        let piece = (base64::engine::general_purpose::STANDARD.decode(ask.data))
            .map_err(|_| Refusal::invalid("A piece is base64."))?;
        if piece.len() > PIECE {
            return Err(Refusal::invalid("A piece is 512 KiB at most."));
        }
        let kept = blocking(move || take(&folder, ask.at, &piece)).await?;
        match kept.map_err(|error| failed(format!("The piece could not be kept: {error}.")))? {
            true => Ok(()),
            false => Err(Refusal::conflict(
                "That piece is not the next one: copy the file again.",
            )),
        }
    }

    pub(crate) async fn place(&self, call: Call, ask: PlaceAsk) -> Result<Stream, Refusal> {
        person_only(&call)?;
        if let Some(why) = ops::misnamed(&ask.name) {
            return Err(Refusal::invalid(why));
        }
        let folder = folder(call.project().data(), &ask.job)?;
        let dir = Reach::of(&call, &ask.into)?.into_path();
        self.fence(&call, &dir.join(&ask.name), &ask.name, false)?;
        let planned = blocking({
            let (folder, name, into) = (folder.clone(), ask.name, ask.into);
            move || {
                if !dir.is_dir() {
                    return Err(Refusal::not_found(format!("{into} is not a folder there.")));
                }
                plan(&folder, &dir, &name, ask.size, ask.taken)
            }
        });
        let planned = planned.await??;
        let (say, heard) = tokio::sync::mpsc::channel(16);
        match planned {
            Ok(plan) => self.run(&call, Some(ask.job), say, move |run| {
                land(&folder, plan, run)
            })?,
            Err(clashes) => {
                let _ = send(&say, &Job::Clashes { clashes }).await;
            }
        }
        Ok(heard)
    }

    /// Copies the file `ask.path` of the Project `ask.project` into a
    /// folder here, for `call`'s Agent: the first piece at once, so what
    /// cannot be read there is refused here; the rest as the job goes,
    /// kept as the window's pieces are, then placed as `place` does.
    pub(crate) async fn bring(&self, call: Call, ask: BringAsk) -> Result<Stream, Refusal> {
        let name = match ask.name.clone() {
            Some(name) => name,
            None => (Path::new(&ask.path).file_name())
                .map(|name| name.to_string_lossy().into_owned())
                .ok_or_else(|| Refusal::invalid(format!("{} names no file.", ask.path)))?,
        };
        if let Some(why) = ops::misnamed(&name) {
            return Err(Refusal::invalid(why));
        }
        let job = ask
            .job
            .clone()
            .unwrap_or_else(|| CommandId::new().to_string());
        // Its pieces apart from a window's carry of the same name.
        folder(call.project().data(), &job)?;
        let folder = folder(call.project().data(), &format!("bring-{job}"))?;
        let dir = Reach::of(&call, &ask.into)?.into_path();
        self.fence(&call, &dir.join(&name), &name, false)?;
        let is_dir = reaching(&call, {
            let dir = dir.clone();
            move || dir.is_dir()
        });
        if !is_dir.await? {
            return Err(Refusal::not_found(format!(
                "{} is not a folder here.",
                ask.into
            )));
        }
        // Held weakly: a Project let go of while its file comes stops it.
        // No call that stands as a member at most reaches `bring`, which
        // no guest's list holds, so its weak hold loses nothing of it.
        let asking = Asking {
            project: call.project().downgrade(),
            to: ask.project,
            path: ask.path.clone(),
            author: call.participant(),
        };
        let first = asking.piece(0).await?;
        let stop = self.claim(&call, &job)?;
        let (say, heard) = tokio::sync::mpsc::channel(16);
        let jobs = self.jobs.clone();
        let key = (call.project().id(), job);
        let landing = Landing {
            folder,
            dir,
            name,
            taken: ask.taken,
            walls: walls(&call),
        };
        tokio::spawn(async move {
            let done = brought(&asking, first, landing, stop, &say).await;
            jobs.lock().unwrap().remove(&key);
            if let Some(done) = done {
                send(&say, &Job::Done(done)).await;
            }
        });
        Ok(heard)
    }

    /// A piece of a file of this Project, for `bring` in another: only
    /// as one asks it, walled here by its Agent's rights.
    pub(crate) async fn piece(&self, call: Call, ask: PieceAt) -> Result<Piece, Refusal> {
        use base64::Engine as _;
        if call.delivered_from().is_none() {
            return Err(Refusal::forbidden(
                "files.piece is what files.bring asks of another Project: read a file here \
                 with files.read.",
            ));
        }
        let path = Reach::of(&call, &ask.path)?.into_path();
        let walled = walled_in(&call);
        let read = reaching(&call, move || piece(walled.as_deref(), &path, ask.at)).await?;
        let (bytes, size, stamp) = read.map_err(|error| amiss(&ask.path, &error))?;
        let data = base64::engine::general_purpose::STANDARD.encode(bytes);
        Ok(Piece { data, size, stamp })
    }

    /// Keeps `job` as running in `call`'s Project, until it ends: refused
    /// where one of that name runs.
    fn claim(&self, call: &Call, job: &str) -> Result<Arc<AtomicBool>, Refusal> {
        let mut running = self.jobs.lock().unwrap();
        let key = (call.project().id(), job.to_owned());
        if running.contains_key(&key) {
            return Err(Refusal::conflict(
                "A job of that name runs in this Project already.",
            ));
        }
        let stop = Arc::new(AtomicBool::new(false));
        running.insert(key, stop.clone());
        Ok(stop)
    }
}

/// Where `bring` asks for a file's pieces, and as whom.
struct Asking {
    project: WeakModuleProject,
    to: ProjectId,
    path: String,
    author: Participant,
}

impl Asking {
    /// The piece of the file from byte `at`, as that Project answers it.
    async fn piece(&self, at: u64) -> Result<(Vec<u8>, Piece), Refusal> {
        use base64::Engine as _;
        let params = serde_json::to_value(PieceAt {
            path: self.path.clone(),
            at,
        })
        .map_err(|_| Refusal::internal())?;
        let project = (self.project.upgrade())
            .ok_or_else(|| Refusal::app_unavailable("Its Project was let go of."))?;
        let answer = project.ask(self.to, "piece", self.author, params).await?;
        let piece: Piece = banda_kernel::decode(answer)?;
        let bytes = (base64::engine::general_purpose::STANDARD.decode(&piece.data))
            .map_err(|_| Refusal::invalid("A piece came that is not base64."))?;
        if bytes.len() > PIECE {
            return Err(Refusal::invalid("A piece came longer than 512 KiB."));
        }
        Ok((bytes, piece))
    }
}

/// Removes what copy `folder` kept, off the engine's threads.
async fn forget_off(folder: &Path) {
    let folder = folder.to_path_buf();
    let _ = blocking(move || forget(&folder)).await;
}

/// Where `bring` places what came, and the walls it does so in.
struct Landing {
    folder: PathBuf,
    dir: PathBuf,
    name: String,
    taken: Clash,
    /// Those of the Agent's call; with the copies' folder besides, once
    /// a piece made it, so its landing reads the pieces and removes theirs.
    walls: Option<Vec<PathBuf>>,
}

/// Brings every piece after `first` and places the file: what it did, or
/// none where it said the names taken, as `place` does. What it kept goes
/// however it ended but landed.
async fn brought(
    asking: &Asking,
    first: (Vec<u8>, Piece),
    landing: Landing,
    stop: Arc<AtomicBool>,
    say: &tokio::sync::mpsc::Sender<serde_json::Value>,
) -> Option<Done> {
    let Landing {
        folder,
        dir,
        name,
        taken,
        walls,
    } = landing;
    let failed = |why: String| Done {
        failed: Some(why),
        ..Done::default()
    };
    let (size, stamp) = (first.1.size, first.1.stamp.clone());
    let mut next = Some(first);
    let mut at = 0;
    loop {
        let (bytes, piece) = match next.take() {
            Some(piece) => piece,
            None => match asking.piece(at).await {
                Ok(piece) => piece,
                Err(refused) => {
                    forget_off(&folder).await;
                    return Some(failed(refused.message));
                }
            },
        };
        if stop.load(Ordering::Relaxed) || say.is_closed() {
            forget_off(&folder).await;
            return Some(Done {
                stopped: true,
                ..Done::default()
            });
        }
        if piece.stamp != stamp {
            forget_off(&folder).await;
            return Some(failed(format!("{name} changed while it was copied.")));
        }
        let len = bytes.len() as u64;
        let kept = blocking({
            let folder = folder.clone();
            move || take(&folder, at, &bytes)
        });
        match kept.await {
            Ok(Ok(true)) => {}
            _ => {
                forget_off(&folder).await;
                return Some(match stop.load(Ordering::Relaxed) {
                    true => Done {
                        stopped: true,
                        ..Done::default()
                    },
                    false => failed(format!("{name} could not be kept here.")),
                });
            }
        }
        at += len;
        let progress = Job::Progress {
            done: at,
            of: size,
            name: name.clone(),
        };
        send(say, &progress).await;
        if len == 0 || at >= size {
            break;
        }
    }
    let copies = folder
        .parent()
        .and_then(|copies| dunce::canonicalize(copies).ok());
    let walls = walls.map(|walls| walls.into_iter().chain(copies).collect::<Vec<_>>());
    let planned = reaching_in(walls.clone(), {
        let (folder, dir, name) = (folder.clone(), dir.clone(), name.clone());
        move || plan(&folder, &dir, &name, size, taken)
    });
    let plan = match planned.await {
        Ok(Ok(Ok(plan))) => plan,
        Ok(Ok(Err(clashes))) => {
            forget_off(&folder).await;
            send(say, &Job::Clashes { clashes }).await;
            return None;
        }
        Ok(Err(refused)) | Err(refused) => {
            forget_off(&folder).await;
            return Some(failed(refused.message));
        }
    };
    let (say, kept) = (say.clone(), folder.clone());
    let landed = reaching_in(walls, move || {
        let mut tell = |piece: Job| {
            if let Ok(piece) = serde_json::to_value(piece) {
                let _ = say.blocking_send(piece);
            }
        };
        let stopped = || stop.load(Ordering::Relaxed) || say.is_closed();
        let mut run = Run {
            stop: &stopped,
            tell: &mut tell,
        };
        land(&folder, plan, &mut run)
    });
    let done = landed
        .await
        .unwrap_or_else(|refused| failed(refused.message));
    // Stopped or refused by the disk, it is not tried again: its pieces go.
    if done.stopped || done.failed.is_some() {
        forget_off(&kept).await;
    }
    Some(done)
}

// Unix only: Windows opens no folder to age it.
#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::time::SystemTime;

    #[test]
    fn a_copy_nothing_was_written_to_for_a_day_goes_with_the_next_piece() {
        let data = tempfile::tempdir().unwrap();
        let data = data.path();
        let aged = |path: &Path| {
            let then = SystemTime::now() - DAY - Duration::from_secs(60);
            File::open(path).unwrap().set_modified(then).unwrap();
        };
        let job = |name: &str| folder(data, name).unwrap();
        for name in ["left", "slow"] {
            assert!(take(&job(name), 0, b"abc").unwrap());
            aged(&job(name));
        }
        // Left a day ago, and one begun then that a piece still came to.
        aged(&job("left").join(PART));
        assert!(take(&job("new"), 0, b"abc").unwrap());
        assert!(!job("left").exists());
        assert!(job("slow").join(PART).exists() && job("new").join(PART).exists());
    }
}
