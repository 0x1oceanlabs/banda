//! What two engines exchange to move a Task (ADR 0116 and ADR 0125).
//! The engines agree on the version and shape first. Each side can then
//! send pieces of the archive and the optional Git bundle by move ID.
//! Only the parent module interprets the archive and writes the Task.

use super::person_only;
use crate::BASE64;
use crate::images::blocking;
use crate::model::ThreadId;
use crate::rules::to_project::may_go_to;
use banda_harnesses::{Harness, Harnesses};
use banda_kernel::{Call, Error, ProjectId, Refusal};
use banda_system::host::pieces::{self, PIECE};
use base64::Engine as _;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use ts_rs::TS;
use uuid::Uuid;

/// How a move is carried and what its steps are asked: two machines
/// that say the same may move a Thread between them (`agents.keeps`).
/// 2: a Thread works in a Copy where it arrives (ADR 0150).
/// 3: the turns that wait in it go with it, and `moved_on` starts them.
/// 4: a Task and all its side chats travel as one (ADR 0209).
/// 5: what an Arc asked to be told of other Tasks goes with it (ADR 0220).
pub(super) const CARRIED: u32 = 5;

/// What `agents.leave_task` is asked: the move, and the Project the
/// Thread went to, as its machine names it.
#[derive(Deserialize, TS, schemars::JsonSchema)]
#[ts(export_to = "agents/")]
pub struct Leave {
    #[serde(rename = "move")]
    pub id: String,
    pub project: ProjectId,
    /// The name of the machine that Project is on, as the window shows
    /// it. None where it is on this one, and is asked who wrote in the Task.
    #[serde(default)]
    #[ts(optional)]
    pub machine: Option<String>,
    /// Whether the folder's work went with it: the Copy it worked in
    /// here is removed then (ADR 0150, decision 3).
    #[serde(default)]
    #[ts(optional)]
    pub folder: Option<bool>,
    /// Whether its Person's words for the move landed with it there
    /// (`Unpacked::words`): they are not said again.
    #[serde(default)]
    #[ts(optional, as = "Option<bool>")]
    pub words: bool,
}

/// What `agents.give_back` is asked: the move whose copy goes.
#[derive(Deserialize, TS, schemars::JsonSchema)]
#[ts(export_to = "agents/")]
pub struct OneMove {
    #[serde(rename = "move")]
    pub id: String,
}

/// What `agents.keeps` answers: how this engine keeps a Task.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "agents/")]
pub struct Keeps {
    /// The version of the facts' payloads.
    pub version: u32,
    /// The SHA-256, in hex, of the tables and columns a Task's rows are
    /// in.
    pub shape: String,
}

/// What `agents.moved_on` is asked: the move that brought the Task, and
/// the Person's words for its Agent, where they did not land with it, as
/// from an engine before #4779 (grace).
#[derive(Deserialize, TS, schemars::JsonSchema)]
#[ts(export_to = "agents/")]
pub struct MovedOn {
    #[serde(rename = "move")]
    pub id: String,
    #[serde(default)]
    #[ts(optional)]
    pub text: Option<String>,
}

/// The largest artefact an engine takes.
const MOST: u64 = 8 * 1024 * 1024 * 1024;

/// What `agents.pack_task` answers: the move, and its artefact's size
/// and SHA-256, in hex, which `unpack_task` is given.
#[derive(Clone, Debug, Serialize, Deserialize, TS)]
#[ts(export, export_to = "agents/")]
pub struct Packed {
    #[serde(rename = "move")]
    pub id: String,
    pub thread: ThreadId,
    #[ts(type = "number")]
    pub size: u64,
    pub sha256: String,
    /// The account it runs on here, for the window to ask the other
    /// machine for one of the same Harness before it carries anything.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub harness: Option<Ran>,
    /// The Copy it works in here: its work is packed there, and it works
    /// in a Copy where it arrives (ADR 0150, decision 2).
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub copy: Option<String>,
    /// A name for the Copy it gets where it arrives, if it gets one: the
    /// one it works in here, else one from its title.
    pub copy_as: String,
    /// Its Agent here: what that Agent left on this machine, as its
    /// browser's tabs, goes once the Task did (ADR 0150, decision 6).
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent: Option<String>,
    /// Agents of its side chats. Their browser tabs close at the same
    /// departure as the Task's own (ADR 0150, decision 6).
    #[ts(optional, as = "Option<Vec<String>>")]
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub side_agents: Vec<String>,
}

/// The account a Thread runs on, as its machine has it: the entry's ID,
/// where its sessions live, which another machine's account of the same
/// Harness shares (`claude`, or a Codex Harness's ID), and the Harness's
/// name.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "agents/")]
pub struct Ran {
    pub entry: String,
    pub sessions: String,
    pub name: String,
    /// The login the entry was signed in as, where Banda kept it (ADR
    /// 0158, decision 1): the machine it goes to takes its entry of the
    /// same login. None from a Banda before.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub login: Option<banda_harnesses::accounts::Login>,
}

/// Which of a move's files a piece is of: the Thread's artefact, or the
/// bundle of its folder's work, which the Git App writes beside it and
/// reads there (ADR 0116, decision 8).
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema,
)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "agents/")]
pub enum Part {
    #[default]
    Thread,
    Folder,
}

impl Part {
    fn extension(self) -> &'static str {
        match self {
            Part::Thread => "tar",
            Part::Folder => "bundle",
        }
    }
}

/// What `agents.packed` and `agents.take_piece` name: one of a move's
/// files from byte `at`.
#[derive(Deserialize, TS, schemars::JsonSchema)]
#[ts(export_to = "agents/")]
pub struct PieceAsk {
    #[serde(rename = "move")]
    pub id: String,
    #[serde(default)]
    #[ts(optional)]
    pub part: Option<Part>,
    #[ts(type = "number")]
    pub at: u64,
}

/// A piece of an artefact, in base64, and whether more comes after it.
#[derive(Clone, Debug, Serialize, Deserialize, TS)]
#[ts(export, export_to = "agents/")]
pub struct Piece {
    pub data: String,
    pub more: bool,
}

/// What `agents.take_piece` is given: a piece for byte `at`.
#[derive(Deserialize, TS, schemars::JsonSchema)]
#[ts(export_to = "agents/")]
pub struct TakePiece {
    #[serde(rename = "move")]
    pub id: String,
    #[serde(default)]
    #[ts(optional)]
    pub part: Option<Part>,
    #[ts(type = "number")]
    pub at: u64,
    pub data: String,
}

/// What `agents.unpack_task` is asked: the move, and the SHA-256 its
/// artefact was packed with.
#[derive(Deserialize, TS, schemars::JsonSchema)]
#[ts(export_to = "agents/")]
pub struct Unpack {
    #[serde(rename = "move")]
    pub id: String,
    pub sha256: String,
    /// The name of the machine it comes from, and of this one, as the
    /// window shows them: what the Thread's line says of its move. With no
    /// name to come from, a Project of this machine packed it.
    #[serde(default)]
    #[ts(optional)]
    pub from: Option<String>,
    #[serde(default)]
    #[ts(optional)]
    pub on: Option<String>,
    /// Whether the folder's work that was not committed was unpacked
    /// here before it (`git.unpack_folder`), which the line says too.
    #[serde(default)]
    #[ts(optional)]
    pub folder: Option<bool>,
    /// The Copy of this Project's folder it works in from now on, as
    /// `git.unpack_folder` made it; none for the folder itself.
    #[serde(default)]
    #[ts(optional)]
    pub copy: Option<String>,
    /// The servers an Agent had started in the Project it comes from,
    /// which its line names: they do not run here (ADR 0150, decision
    /// 10).
    #[serde(default)]
    #[ts(optional, as = "Option<Vec<Listening>>")]
    pub listening: Vec<Listening>,
    /// Its Person's words for its Agent here, which wait in it, held by
    /// the move, until it left where it was (#4779).
    #[serde(default)]
    #[ts(optional)]
    pub message: Option<String>,
}

/// A server that listened where a Thread comes from: its port, and its
/// program in a few words, `pnpm dev`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
#[ts(export, export_to = "agents/")]
pub struct Listening {
    pub port: u16,
    pub program: String,
}

/// What `agents.unpack_task` answers: the Thread that came, and whether
/// its Person's words for the move wait in it here.
#[derive(Clone, Debug, Serialize, Deserialize, TS)]
#[ts(export, export_to = "agents/")]
pub struct Unpacked {
    pub thread: ThreadId,
    /// None from an engine before #4779, which takes no words: they are
    /// said once the Task left, as before (`agents.moved_on`'s `text`).
    #[serde(default)]
    pub words: bool,
}

/// Where the moves of the Project whose data is in `data` keep their files.
pub(crate) fn moves(data: &Path) -> PathBuf {
    data.join("moves")
}

pub(super) fn artefact(data: &Path, id: Uuid) -> PathBuf {
    packed_file(data, id, Part::Thread)
}

pub(super) fn part(data: &Path, id: Uuid) -> PathBuf {
    carried_file(data, id, Part::Thread)
}

/// One of a move's files as it was packed here.
pub(super) fn packed_file(data: &Path, id: Uuid, part: Part) -> PathBuf {
    moves(data).join(format!("{id}.{}", part.extension()))
}

/// One of a move's files as it is carried here, piece by piece.
fn carried_file(data: &Path, id: Uuid, part: Part) -> PathBuf {
    moves(data).join(format!("{id}.{}.part", part.extension()))
}

pub(super) fn staging(data: &Path, id: Uuid) -> PathBuf {
    moves(data).join(id.to_string())
}

/// A move's ID as its files are named: a UUID as it is written, so never
/// a path.
pub(super) fn named(id: &str) -> Result<Uuid, Refusal> {
    Uuid::try_parse(id)
        .ok()
        .filter(|named| named.to_string() == id)
        .ok_or_else(|| Refusal::invalid("That is no move's ID."))
}

pub(super) fn no_move() -> Refusal {
    Refusal::not_found("There is no such move: pack the Task again.")
}

/// A machine's name as a window gave it: one short line, or none.
pub(super) fn machine(name: Option<String>) -> Option<String> {
    let name = name?.trim().to_owned();
    let short = !name.is_empty() && name.chars().count() <= 32;
    (short && !name.chars().any(char::is_control)).then_some(name)
}

/// The account entry `id` is, as another machine reads it.
pub(super) fn ran(harnesses: &Harnesses, id: &str) -> Ran {
    let Some(entry) = harnesses.find(id) else {
        return Ran {
            entry: id.to_owned(),
            sessions: id.to_owned(),
            name: id.to_owned(),
            login: None,
        };
    };
    let of = (entry.of.as_deref()).and_then(|of| harnesses.find(of));
    Ran {
        entry: entry.id.clone(),
        sessions: entry.sessions().to_owned(),
        name: of.map_or_else(|| entry.name.clone(), |of| of.name),
        login: entry.login.clone(),
    }
}

impl Ran {
    /// Match the account before installing any journal. A side chat may
    /// have moved to another Harness independently of its Task.
    pub(super) fn account(
        &self,
        harnesses: &Harnesses,
        on: Option<&str>,
        task: bool,
    ) -> Result<Harness, Refusal> {
        harnesses
            .matching(&self.sessions, &self.entry, self.login.as_ref())
            .ok_or_else(|| {
                let here = on.unwrap_or("This machine");
                let what = if task { "Task" } else { "side chat" };
                Refusal::conflict(format!(
                    "{here} has no {}: add it there, or move the {what} to another Agent first.",
                    self.name
                ))
            })
    }
}

/// The piece of a packed move's artefact from byte `at`.
pub async fn packed(call: &Call, PieceAsk { id, part, at }: PieceAsk) -> Result<Piece, Refusal> {
    person_only(call)?;
    let of = part.unwrap_or_default();
    let path = packed_file(call.project().data(), named(&id)?, of);
    let read = blocking(move || pieces::read(&path, at));
    let (piece, more) = read.await.map_err(|_| no_move())?;
    Ok(Piece {
        data: BASE64.encode(piece),
        more,
    })
}

/// Keeps a piece of a move's artefact in this Project's data, at byte
/// `at`: the next one, or one kept already, as a piece sent again.
pub async fn take_piece(
    call: &Call,
    TakePiece { id, part, at, data }: TakePiece,
) -> Result<(), Refusal> {
    let of = part.unwrap_or_default();
    person_only(call)?;
    let here = call.project();
    may_go_to(here.scratch())?;
    let piece = (BASE64.decode(data)).map_err(|_| Refusal::invalid("A piece is base64."))?;
    if piece.len() > PIECE {
        return Err(Refusal::invalid("A piece is 512 KiB at most."));
    }
    let (data, id) = (here.data().to_owned(), named(&id)?);
    let kept = blocking(move || {
        if at == 0 {
            pieces::sweep(&moves(&data));
        }
        if at.saturating_add(piece.len() as u64) > MOST {
            return Ok(false);
        }
        pieces::keep(&carried_file(&data, id, of), at, &piece)
    });
    match kept.await.map_err(Error::from)? {
        true => Ok(()),
        false => Err(Refusal::conflict(
            "That piece is not the next one: carry the Task again.",
        )),
    }
}
