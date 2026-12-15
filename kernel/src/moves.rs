//! A Project's move to another machine of the Person's network (ADR 0184,
//! decision 7; #3064), both of its ends, as the kernel holds the Project
//! and its fence:
//!
//! - here, `projects.move_to`: what stays and whether each App may move
//!   now, then the fence ([`Kernel::hand_off`]), the file sealed to the
//!   target alone, and the engine's [`Mover`] to carry it and land it;
//!   where the target says it never landed, the fence is lifted
//!   ([`Kernel::take_back`]), and where it says nothing, it stays;
//! - there, `projects.take_piece`, `projects.arrive` and
//!   `projects.landed`, the only methods of the kernel's a guest reaches,
//!   and only one expected for the Project's move (#3596), held to the
//!   Project it was expected for: the file's pieces wait in `moves/` of the engine's data, bound
//!   by [`MOST`] bytes and a [`DAY`], and land by this machine's own key.
use crate::backup::{Landing, Mover, Opening, SealedFor};
use crate::kernel::Kernel;
use crate::project::Project;
use crate::projects::{Own, from_home};
use crate::{Error, LeftOut, Participant, ProjectId, ProjectSummary, Refusal};
use base64::Engine as _;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::fs::File;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, SystemTime};
use ts_rs::TS;

/// The most a piece holds, as the Task's carry sends them.
const PIECE: usize = 512 * 1024;

/// The most a move's file holds here: past it, a move is refused.
const MOST: u64 = 32 * 1024 * 1024 * 1024;

/// How long a move's pieces wait for the rest: past it, a move that never
/// arrived is dropped, as its source asks and hears it never landed.
const DAY: Duration = Duration::from_secs(24 * 60 * 60);

/// `projects.move_to`'s ask.
#[derive(Deserialize, TS, schemars::JsonSchema)]
pub(crate) struct MoveTo {
    project: ProjectId,
    /// The public host key of the machine it goes to.
    to: String,
    /// That machine's name, as this one shows it: what a refused write
    /// says of where the Project went.
    name: String,
    /// That machine's seal key, as its `network.expect` answered it: the
    /// file is sealed to it alone.
    seal: String,
    /// How the engine reaches that machine, its own word, passed through.
    #[schemars(with = "serde_json::Value")]
    door: Value,
    /// Where its folder goes there: absolute, or from the home folder.
    folder: String,
    /// Only says what a move would do now, and moves nothing.
    #[serde(default)]
    #[ts(optional)]
    check: Option<bool>,
}

/// What `projects.move_to` says.
#[derive(Serialize, TS, schemars::JsonSchema)]
pub(crate) struct Moved {
    /// What stays on this machine: each App's data kept for the machine
    /// alone.
    stays: Vec<String>,
    /// Why it may not move now, each App's words; empty where it may.
    held: Vec<String>,
    /// What its file leaves here: its folder, where no Copier bundles it,
    /// or what its bundle left of it; and its Copies. A check knows only
    /// whether its folder goes.
    left_out: Vec<LeftOut>,
    /// Whether it lands trusted there: as it is here, where a Person
    /// moves it; never where an Agent does, which says so.
    trusted: bool,
    /// The move's epoch, where it moved; none for a check.
    #[ts(type = "number | null")]
    epoch: Option<u64>,
}

/// `projects.take_piece`'s ask: a piece of the move `id`'s file, at byte
/// `at`, in base64.
#[derive(Deserialize, TS, schemars::JsonSchema)]
pub(crate) struct TakePiece {
    project: ProjectId,
    #[serde(rename = "move")]
    id: String,
    #[ts(type = "number")]
    at: u64,
    data: String,
}

/// `projects.arrive`'s ask: lands the move `id`'s file, whole as its
/// SHA-256 says, its folder in `folder`.
#[derive(Deserialize, TS, schemars::JsonSchema)]
pub(crate) struct Arrive {
    project: ProjectId,
    #[serde(rename = "move")]
    id: String,
    sha256: String,
    folder: String,
    /// Trusted there as it was where it comes from, by a Person's move.
    trusted: bool,
}

impl Kernel {
    /// `projects.move_to`.
    pub(crate) async fn move_to(&self, ask: Own<'_>, to: MoveTo) -> Result<Moved, Refusal> {
        crate::access::within(ask.only, Some(to.project))?;
        let by = ask.participant;
        let mover = self.mover()?;
        let project = self.project(to.project).await?;
        let mut held = Vec::new();
        for module in project.modules().iter() {
            if let Err(refused) = module.can_move(project.module(module.name())).await {
                held.push(refused.message);
            }
        }
        let summary = project.summary();
        let trusted = matches!(by, Participant::Person(_)) && summary.trusted;
        if summary.scratch && !trusted {
            held.push(crate::projects::SCRATCH_TRUSTED.to_owned());
        }
        let mut moved = Moved {
            stays: self.stays()?,
            held,
            left_out: Vec::new(),
            trusted,
            epoch: None,
        };
        if to.check == Some(true) {
            moved.left_out = self.would_leave(&project).await;
            return Ok(moved);
        }
        if !moved.held.is_empty() {
            return Err(Refusal::conflict(moved.held.join(" ")));
        }
        let _moving = self.moving.lock().await;
        // A move before to the same machine that was not heard of is
        // settled first, by asking it there.
        let fence = project.store().read(crate::handed::fence_of).await?;
        if let Some(fence) = fence.filter(|fence| !fence.doubled && fence.to == to.to) {
            match self.landed_there(&*mover, &to, fence.epoch).await {
                Ok(true) => {
                    moved.epoch = Some(fence.epoch);
                    moved.left_out = self.would_leave(&project).await;
                    return Ok(moved);
                }
                Ok(false) => self.take_back(to.project, fence.epoch, by).await?,
                Err(asked) => return Err(unheard(&to, None, &asked)),
            }
        }
        let epoch = (self.hand_off(to.project, to.to.clone(), to.name.clone(), by)).await?;
        moved.epoch = Some(epoch);
        let id = uuid::Uuid::new_v4().to_string();
        let file = self.outgoing()?.join(format!("{id}.banda"));
        let carried = match self.packed(&to, &project, trusted, (&id, &file)).await {
            Ok((arrive, left_out)) => {
                moved.left_out = left_out;
                mover.carry(&to.door, &id, &file, arrive).await
            }
            Err(refused) => Err((refused, false)),
        };
        let _ = crate::host::remove_left(&file);
        let cut = match carried {
            Ok(()) => return Ok(moved),
            // Never asked to land, it is not there: the fence is lifted.
            Err((cut, false)) => {
                self.take_back(to.project, epoch, by).await?;
                return Err(Refusal::conflict(format!(
                    "The Project did not leave for {} ({}): it is here as it was.",
                    to.name, cut.message
                )));
            }
            Err((cut, true)) => cut,
        };
        match self.landed_there(&*mover, &to, epoch).await {
            Ok(true) => Ok(moved),
            Ok(false) => {
                self.take_back(to.project, epoch, by).await?;
                tracing::warn!(
                    project = %to.project, machine = %to.name, %cut,
                    "a Project's move was refused there, and taken back here"
                );
                Err(Refusal::conflict(format!(
                    "{} did not take the Project ({}): it is here as it was.",
                    to.name, cut.message
                )))
            }
            Err(asked) => Err(unheard(&to, Some(&cut), &asked)),
        }
    }

    /// What a move of `project` would leave here, before its file is
    /// made: only whether its folder goes.
    async fn would_leave(&self, project: &Project) -> Vec<LeftOut> {
        let folder = match self.bundles(project).await {
            true => None,
            false => Some(None),
        };
        crate::backup::left_out(project, folder)
    }

    /// The move's file, sealed to the target alone; what lands it there,
    /// and what it left out.
    async fn packed(
        &self,
        to: &MoveTo,
        project: &Project,
        trusted: bool,
        (id, file): (&str, &Path),
    ) -> Result<(Value, Vec<LeftOut>), Refusal> {
        let new = crate::host::NewFile::at(file).map_err(Error::from)?;
        let made = new.writer().map_err(Error::from)?;
        let sealed = SealedFor::Machine(to.seal.clone());
        let contents = self.pack(to.project, sealed, made).await?;
        let folder = contents
            .projects
            .into_iter()
            .next()
            .and_then(|held| held.folder);
        let left_out = crate::backup::left_out(project, Some(folder));
        let path = file.to_owned();
        let sha256 = tokio::task::spawn_blocking(move || {
            new.keep()?;
            sha256_of(&path)
        });
        let sha256 = sha256
            .await
            .map_err(|_| Error::Closed)?
            .map_err(Error::from)?;
        let arrive = json!({
            "project": to.project,
            "move": id,
            "sha256": sha256,
            "folder": to.folder,
            "trusted": trusted,
        });
        Ok((arrive, left_out))
    }

    /// Whether the target says the move of `epoch` landed there.
    async fn landed_there(
        &self,
        mover: &dyn Mover,
        to: &MoveTo,
        epoch: u64,
    ) -> Result<bool, Refusal> {
        let ask = json!({ "project": to.project, "epoch": epoch });
        let landed = mover.ask(&to.door, "projects.landed", ask).await?;
        landed
            .as_bool()
            .ok_or_else(|| Refusal::invalid("projects.landed answers true or false."))
    }

    /// `projects.take_piece`: keeps the piece at byte `at` of the move
    /// `id`'s file, the next one, or one kept already, as a piece sent
    /// again.
    pub(crate) async fn take_piece(&self, ask: Own<'_>, piece: TakePiece) -> Result<(), Refusal> {
        guests_alone(&ask)?;
        crate::access::within(ask.only, Some(piece.project))?;
        let (moves, id, at) = (self.moves(), named(&piece.id)?, piece.at);
        let kept = tokio::task::spawn_blocking(move || {
            let data = base64::engine::general_purpose::STANDARD.decode(&piece.data);
            let data = data.map_err(|_| Refusal::invalid("A piece is base64."))?;
            if data.len() > PIECE {
                return Err(Refusal::invalid("A piece is 512 KiB at most."));
            }
            keep(&moves, (piece.project, &id), at, &data, MOST)
        });
        kept.await.map_err(|_| Error::Closed)?
    }

    /// `projects.arrive`: lands the move `id`'s file as the Project its
    /// guest was expected for, by this machine's own key; the file goes,
    /// landed or not.
    pub(crate) async fn arrive(
        &self,
        ask: Own<'_>,
        arrive: Arrive,
    ) -> Result<ProjectSummary, Refusal> {
        guests_alone(&ask)?;
        crate::access::within(ask.only, Some(arrive.project))?;
        let _arriving = self.arriving.lock().await;
        let file = waiting(&self.moves(), arrive.project, &named(&arrive.id)?);
        let path = file.clone();
        let sha256 = tokio::task::spawn_blocking(move || sha256_of(&path));
        let sha256 = match sha256.await.map_err(|_| Error::Closed)? {
            Ok(sha256) => sha256,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                return Err(Refusal::not_found(
                    "No such move waits here: carry the Project again.",
                ));
            }
            Err(error) => return Err(Error::from(error).into()),
        };
        if sha256 != arrive.sha256 {
            let _ = crate::host::remove_left(&file);
            return Err(Refusal::conflict(
                "The Project's file did not come whole: move it again.",
            ));
        }
        let landing = Landing {
            folder: from_home(&arrive.folder)?,
            anew: false,
            trusted: arrive.trusted,
            by: ask.participant,
        };
        let opened = File::open(&file).map_err(Error::from)?;
        let from = io::BufReader::new(opened);
        let landed = self.unpack_of(from, Opening::Machine, landing, Some(arrive.project));
        let landed = landed.await;
        let _ = crate::host::remove_left(&file);
        Ok(landed?.1)
    }

    /// Where a move's file waits: `moves/` beside `projects/` in the
    /// engine's data.
    fn moves(&self) -> PathBuf {
        self.projects_data.with_file_name("moves")
    }

    /// Where the file of a move from here is made, emptied of what a move
    /// before left: one move goes from here at a time (`moving`), and
    /// what comes here waits apart, so neither's sweep takes the other's.
    fn outgoing(&self) -> Result<PathBuf, Refusal> {
        let out = self.moves().join("out");
        let _ = crate::host::remove_all(&out);
        banda_system::kernel::folder_made(&out).map_err(Error::from)?;
        Ok(out)
    }

    /// Drops what waits here of a move of `project`: its target said it
    /// never landed, so it never will.
    pub(crate) async fn unwaited(&self, project: ProjectId) {
        let moves = self.moves();
        let _ = tokio::task::spawn_blocking(move || others(&moves, project, None)).await;
    }

    /// What carries a move, or why none is made here.
    fn mover(&self) -> Result<Arc<dyn Mover>, Refusal> {
        (self.mover.clone())
            .ok_or_else(|| Refusal::invalid("This machine moves no Project to another."))
    }
}

/// Why a Project stays fenced: its move's target said nothing of whether
/// it arrived, asked after the carry was `cut` or before a move again.
/// Said in the engine's log too, apart from a move refused there, which
/// is taken back.
fn unheard(to: &MoveTo, cut: Option<&Refusal>, asked: &Refusal) -> Refusal {
    tracing::warn!(
        project = %to.project, machine = %to.name, ?cut, %asked,
        "a Project's move was not heard of there: it stays fenced here"
    );
    let cut = cut.map_or(String::new(), |cut| format!("{}; ", cut.message));
    Refusal::conflict(format!(
        "The Project was handed to {name}, and {name} has not said whether it arrived \
         ({cut}asked, it said: {}). It stays fenced here: move it to {name} again once \
         {name} answers, and Banda asks it first.",
        asked.message,
        name = to.name
    ))
}

/// `projects.take_piece` and `projects.arrive` are a moving machine's
/// alone: a member here lands a Project by `projects.restore`.
fn guests_alone(ask: &Own<'_>) -> Result<(), Refusal> {
    match ask.guest {
        true => Ok(()),
        false => Err(Refusal::forbidden(format!(
            "{} is for a machine that moves a Project here.",
            ask.method
        ))),
    }
}

/// Where the move `id` of `project` waits in `moves`.
fn waiting(moves: &Path, project: ProjectId, id: &str) -> PathBuf {
    moves.join(format!("{project}-{id}.banda"))
}

/// Drops the moves of `project` waiting in `moves`, but the file `but`: a
/// Project waits on one move at a time.
fn others(moves: &Path, project: ProjectId, but: Option<&Path>) {
    let Ok(entries) = std::fs::read_dir(moves) else {
        return;
    };
    let of = format!("{project}-");
    for entry in entries.flatten() {
        let path = entry.path();
        let named = entry.file_name().to_string_lossy().starts_with(&of);
        if named && but != Some(path.as_path()) {
            let _ = crate::host::remove_left(&path);
        }
    }
}

/// A move's id, as a file's name: a UUID.
fn named(id: &str) -> Result<String, Refusal> {
    let id = uuid::Uuid::parse_str(id).map_err(|_| Refusal::invalid("A move's id is a UUID."))?;
    Ok(id.to_string())
}

/// Keeps `piece` at byte `at` of the move `id` of `project` in `moves`:
/// the next one, or one kept already. A file past `most`, or one that
/// waited a [`DAY`] for its rest, is no more: as a move's first piece
/// comes, what waits longer, and another move of its Project, go.
fn keep(
    moves: &Path,
    (project, id): (ProjectId, &str),
    at: u64,
    piece: &[u8],
    most: u64,
) -> Result<(), Refusal> {
    let path = &waiting(moves, project, id);
    if at == 0 {
        sweep(moves, SystemTime::now());
        banda_system::kernel::folder_made(moves).map_err(Error::from)?;
        others(moves, project, Some(path));
    }
    let mut file = (File::options().create(true).append(true).open(path)).map_err(Error::from)?;
    let size = file.metadata().map_err(Error::from)?.len();
    let end = at.saturating_add(piece.len() as u64);
    if end > most {
        drop(file);
        let _ = crate::host::remove_left(path);
        return Err(Refusal::conflict(format!(
            "A Project's move carries {} GiB at most, and this one is more: back the Project \
             up, and restore its file there instead.",
            most >> 30
        )));
    }
    if at == size {
        return file
            .write_all(piece)
            .map_err(|error| Error::from(error).into());
    }
    match end <= size {
        true => Ok(()),
        false => Err(Refusal::conflict(
            "That piece is not the next one: move the Project again.",
        )),
    }
}

/// Drops the moves in `moves` whose file was last written a [`DAY`] or
/// more before `now`: they never arrived.
fn sweep(moves: &Path, now: SystemTime) {
    let Ok(entries) = std::fs::read_dir(moves) else {
        return;
    };
    for entry in entries.flatten() {
        // A move from here is made apart, in a folder.
        if !entry.file_type().is_ok_and(|kind| kind.is_file()) {
            continue;
        }
        let written = entry.metadata().and_then(|meta| meta.modified());
        let old = written.is_ok_and(|at| now.duration_since(at).unwrap_or_default() >= DAY);
        if old {
            let _ = crate::host::remove_left(&entry.path());
        }
    }
}

/// The SHA-256 of the file at `path`, in hex.
fn sha256_of(path: &Path) -> io::Result<String> {
    let mut file = File::open(path)?;
    let (mut hash, mut buffer) = (Sha256::new(), vec![0; 64 * 1024]);
    loop {
        match file.read(&mut buffer)? {
            0 => return Ok(format!("{:x}", hash.finalize())),
            n => hash.update(&buffer[..n]),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: &str = "0190c9f0-0000-7000-8000-000000000001";

    fn p() -> ProjectId {
        ID.parse().unwrap()
    }

    /// A move's pieces fill it to its bound, and the piece past it is
    /// refused in words that say what to do, its file gone.
    #[test]
    fn a_move_past_its_bound_is_refused_and_its_pieces_go() {
        let moves = tempfile::tempdir().unwrap();
        let piece = vec![7; 1024];
        for at in [0, 1024, 2048, 3072] {
            keep(moves.path(), (p(), ID), at, &piece, 4096).unwrap();
        }
        let refused = keep(moves.path(), (p(), ID), 4096, &piece, 4096).unwrap_err();
        assert!(
            refused.message.contains("back the Project up"),
            "{refused:?}"
        );
        assert!(!waiting(moves.path(), p(), ID).exists());
    }

    /// A piece sent again is kept once; one past the next is refused.
    #[test]
    fn a_piece_sent_again_is_kept_once_and_one_ahead_is_refused() {
        let moves = tempfile::tempdir().unwrap();
        keep(moves.path(), (p(), ID), 0, b"ab", MOST).unwrap();
        keep(moves.path(), (p(), ID), 0, b"ab", MOST).unwrap();
        let file = waiting(moves.path(), p(), ID);
        assert_eq!(std::fs::read(&file).unwrap(), b"ab");
        assert!(keep(moves.path(), (p(), ID), 5, b"cd", MOST).is_err());
    }

    /// A move that waited a day for its rest is dropped as the next
    /// piece of any move comes; a younger one stays.
    #[test]
    fn a_move_that_never_arrived_is_dropped_after_a_day() {
        let moves = tempfile::tempdir().unwrap();
        keep(moves.path(), (p(), ID), 0, b"ab", MOST).unwrap();
        let file = waiting(moves.path(), p(), ID);
        let now = SystemTime::now();
        sweep(moves.path(), now + DAY - Duration::from_secs(60));
        assert!(file.exists(), "a younger move stays");
        sweep(moves.path(), now + DAY);
        assert!(!file.exists(), "it never arrived");
    }

    /// A Project waits on one move at a time: a new one drops the one
    /// before, and its target's "never landed" drops the last.
    #[test]
    fn a_project_waits_on_one_move_at_a_time() {
        let moves = tempfile::tempdir().unwrap();
        let other = "0190c9f0-0000-7000-8000-000000000002";
        keep(moves.path(), (p(), ID), 0, b"ab", MOST).unwrap();
        keep(moves.path(), (p(), other), 0, b"cd", MOST).unwrap();
        assert!(
            !waiting(moves.path(), p(), ID).exists(),
            "the move before goes"
        );
        assert!(waiting(moves.path(), p(), other).exists());
        others(moves.path(), p(), None);
        assert!(
            !waiting(moves.path(), p(), other).exists(),
            "it never landed"
        );
    }

    /// A move's id names a file of `moves/` alone.
    #[test]
    fn a_moves_id_is_a_uuid() {
        assert!(named("../project").is_err());
        assert_eq!(named(ID).unwrap(), ID);
    }
}
