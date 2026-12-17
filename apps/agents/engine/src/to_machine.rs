//! A Thread moves to a Project on another machine (ADR 0116), in steps
//! that whoever carries it takes in order: this machine packs the Thread
//! into one artefact ([`pack`]), the carrier reads it in pieces
//! ([`packed`]) and writes each to the other machine's engine
//! ([`take_piece`]), which unpacks it into its Project ([`unpack`]); then
//! the Thread leaves here ([`leave`]). If it does not, the other machine
//! gives its copy back ([`give_back`]). The carrier is this engine's job
//! ([`crate::moving`], ADR 0125), which comes to the other machine as its
//! guest; a window of before ADR 0125 carries it the same way.
//!
//! It goes as it does to another Project of this machine
//! ([`crate::to_project`]), whose rules and writes these are: only a
//! Thread at rest, its rows and the files they name, the copy first and
//! the leave second, which writes nothing if the Thread changed since it
//! was packed. Cut short between the two, the Thread is in both Projects
//! and nothing of it is lost.
//!
//! An artefact is a tar in the Project's data, `moves/<move>.tar`:
//! `thread.json`, what [`Carried`] says, and each file beneath `data/` as
//! it is named beneath a Project's data. Beside it, `moves/<move>/` keeps
//! what the next step reads: here the rows as they were packed, there the
//! files until they land. Both go as the move ends, and what a move left
//! behind goes after a day ([`pieces::sweep`]). How the Thread came is kept
//! there in the store ([`came`]). `moves/<move>.copy`, which the Git App
//! writes as it makes a Copy for the move's folder, names that Copy until a
//! Task lands as it: a move given back first takes it along.
//!
//! Only a Person packs, carries, unpacks, leaves and gives back: the
//! artefact holds the whole conversation, and takes it across the wall
//! between Projects and machines.

use crate::effects::Arrived;
use crate::handoff;
use crate::images::blocking;
use crate::kept;
use crate::live::{Hold, Live};
use crate::memory;
use crate::model::Moved;
use crate::model::{Fact, ThreadId};
use crate::moving::came;
use crate::moving::rows::{Came, ImageRow, ThreadRows};
use crate::notices::NOTICE;
use crate::rules::to_project::{may_go_to, notice, notice_across};
use crate::store;
use crate::to_project::{self, Files, Leaving};
use crate::{BASE64, emit};
use banda_harnesses::{Harnesses, claude_sessions};
use banda_kernel::{Call, Code, Error, ProjectId, Refusal};
use banda_system::host::pieces::{self, PIECE};
use base64::Engine as _;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Component, Path, PathBuf};
use ts_rs::TS;
use uuid::Uuid;

/// The largest artefact an engine takes.
const MOST: u64 = 8 * 1024 * 1024 * 1024;

/// Where an artefact holds a session's journal, beneath its `data`.
const JOURNALS: &str = "journals";

/// The session a Thread's rows say it goes on with.
fn session_of(rows: &ThreadRows) -> Option<String> {
    let evidence: Value = serde_json::from_str(rows.own("evidence")?).ok()?;
    Some(evidence.get("session")?.as_str()?.to_owned())
}

/// The account a Thread that ran on `ran` on another machine goes on
/// with here: the one signed in as its login, else one of its Harness
/// ([`Harnesses::matching`], ADR 0167, decision 4).
fn entry_here(harnesses: &Harnesses, ran: &Ran) -> Option<banda_harnesses::Harness> {
    harnesses.matching(&ran.sessions, &ran.entry, ran.login.as_ref())
}

/// How a move is carried and what its steps are asked: two machines
/// that say the same may move a Thread between them (`agents.keeps`).
/// 2: a Thread works in a Copy where it arrives (ADR 0150).
/// 3: the turns that wait in it go with it, and `moved_on` starts them.
const CARRIED: u32 = 3;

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
    /// window shows them: what the Thread's line says of its move.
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
}

/// A server that listened where a Thread comes from: its port, and its
/// program in a few words, `pnpm dev`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
#[ts(export, export_to = "agents/")]
pub struct Listening {
    pub port: u16,
    pub program: String,
}

/// What `agents.unpack_task` answers: the Thread that came.
#[derive(Clone, Debug, Serialize, Deserialize, TS)]
#[ts(export, export_to = "agents/")]
pub struct Unpacked {
    pub thread: ThreadId,
}

/// What `agents.leave_task` is asked: the move, and the Project the
/// Thread went to, as its machine names it.
#[derive(Deserialize, TS, schemars::JsonSchema)]
#[ts(export_to = "agents/")]
pub struct Leave {
    #[serde(rename = "move")]
    pub id: String,
    pub project: ProjectId,
    /// The name of the machine that Project is on, as the window shows
    /// it.
    #[serde(default)]
    #[ts(optional)]
    pub machine: Option<String>,
    /// Whether the folder's work went with it: the Copy it worked in
    /// here is removed then (ADR 0150, decision 3).
    #[serde(default)]
    #[ts(optional)]
    pub folder: Option<bool>,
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
/// the Person's words for its Agent, if they wrote any.
#[derive(Deserialize, TS, schemars::JsonSchema)]
#[ts(export_to = "agents/")]
pub struct MovedOn {
    #[serde(rename = "move")]
    pub id: String,
    #[serde(default)]
    #[ts(optional)]
    pub text: Option<String>,
}

/// A Thread as its artefact carries it.
#[derive(Serialize, Deserialize)]
struct Carried {
    /// The version of the facts' payloads there, and the tables and
    /// columns a Thread's rows are in: only an engine that keeps a Thread
    /// the same way takes it.
    version: u32,
    shape: Vec<(String, Vec<String>)>,
    thread: ThreadId,
    from: From,
    rows: ThreadRows,
    images: Vec<ImageRow>,
    files: Files,
    earlier: Option<String>,
    /// The account it ran on there.
    #[serde(default)]
    ran: Option<Ran>,
}

/// The Project a Thread comes from, as its machine has it.
#[derive(Clone, Serialize, Deserialize)]
struct From {
    project: ProjectId,
    name: String,
    folder: String,
    data: String,
}

fn person_only(call: &Call) -> Result<(), Refusal> {
    if call.participant().agent().is_some() {
        return Err(Refusal::forbidden(
            "Only a Person moves a Task to another machine: ask your Person to move it.",
        ));
    }
    Ok(())
}

/// A move's ID as its files are named: a UUID as it is written, so never
/// a path.
fn named(id: &str) -> Result<Uuid, Refusal> {
    Uuid::try_parse(id)
        .ok()
        .filter(|named| named.to_string() == id)
        .ok_or_else(|| Refusal::invalid("That is no move's ID."))
}

/// Where the moves of the Project whose data is in `data` keep their files.
pub(crate) fn moves(data: &Path) -> PathBuf {
    data.join("moves")
}

fn artefact(data: &Path, id: Uuid) -> PathBuf {
    packed_file(data, id, Part::Thread)
}

fn part(data: &Path, id: Uuid) -> PathBuf {
    carried_file(data, id, Part::Thread)
}

/// One of a move's files as it was packed here.
fn packed_file(data: &Path, id: Uuid, part: Part) -> PathBuf {
    moves(data).join(format!("{id}.{}", part.extension()))
}

/// One of a move's files as it is carried here, piece by piece.
fn carried_file(data: &Path, id: Uuid, part: Part) -> PathBuf {
    moves(data).join(format!("{id}.{}.part", part.extension()))
}

/// The name of the Copy `git.unpack_folder` made here for move `id`, kept
/// there until a Task lands as it.
fn made_copy(data: &Path, id: Uuid) -> PathBuf {
    moves(data).join(format!("{id}.copy"))
}

fn staging(data: &Path, id: Uuid) -> PathBuf {
    moves(data).join(id.to_string())
}

/// The folder `id` of its own beneath [`moves`], made.
pub(crate) fn made(data: &Path, id: Uuid) -> io::Result<PathBuf> {
    let folder = staging(data, id);
    fs::create_dir_all(&folder)?;
    Ok(folder)
}

fn no_move() -> Refusal {
    Refusal::not_found("There is no such move: pack the Task again.")
}

/// A machine's name as a window gave it: one short line, or none.
fn machine(name: Option<String>) -> Option<String> {
    let name = name?.trim().to_owned();
    let short = !name.is_empty() && name.chars().count() <= 32;
    (short && !name.chars().any(char::is_control)).then_some(name)
}

/// The account entry `id` is, as another machine reads it.
fn ran(harnesses: &Harnesses, id: &str) -> Ran {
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

/// Packs `thread`, at rest, into an artefact in this Project's data.
pub async fn pack(
    live: &Live,
    harnesses: &Harnesses,
    call: &Call,
    thread: ThreadId,
) -> Result<Packed, Refusal> {
    person_only(call)?;
    let here = call.project();
    let _held = live.hold(thread, Hold::Moving).map_err(Hold::refused)?;
    let (leaving, shape, on) = here
        .read(move |sql| {
            let leaving = to_project::leaving(sql, thread, true)?;
            let on = store::thread(sql, thread)?.map(|found| found.harness);
            Ok((leaving, ThreadRows::shape(sql)?, on))
        })
        .await?;
    let on = on.filter(|id| !id.is_empty());
    let ran = on.as_deref().map(|id| ran(harnesses, id));
    let Leaving {
        rows,
        images,
        mut files,
        earlier,
    } = leaving;
    files.kept = rows.kept_in(&kept::folder(here.data()));
    // Its session's journal, where its Harness keeps it in its own home
    // and not in the Project, as Codex: it goes along (ADR 0150, decision
    // 9). One that cannot be read stays, and its history is handed there.
    let journal = match (on.and_then(|id| harnesses.find(&id)), session_of(&rows)) {
        (Some(entry), Some(session)) => entry.journal(&session).await.unwrap_or_else(|error| {
            tracing::warn!(%error, "a session's journal does not go with its Task");
            None
        }),
        _ => None,
    };
    files.journal = (journal.as_ref()).map(|(_, at)| {
        let parts = at
            .components()
            .map(|part| part.as_os_str().to_string_lossy());
        parts.collect::<Vec<_>>().join("/")
    });
    let journal = journal.map(|(file, _)| file);
    // Where it works: its Copy's folder, which its line names there.
    let copy = rows.own("copy").map(str::to_owned);
    let folder = match &copy {
        Some(name) => here.in_copy(name)?.folder(),
        None => here.folder(),
    };
    let copy_as = match &copy {
        Some(name) => name.clone(),
        None => {
            banda_kernel::copy_named(rows.own("title").unwrap_or_default(), &thread.to_string())
        }
    };
    let carried = Carried {
        version: CARRIED,
        shape,
        thread,
        from: From {
            project: here.id(),
            name: here.name(),
            folder: folder.display().to_string(),
            data: here.data().display().to_string(),
        },
        rows,
        images,
        files,
        earlier,
        ran: ran.clone(),
    };
    let agent = carried.rows.own("agent").map(str::to_owned);
    let (data, id) = (here.data().to_owned(), Uuid::new_v4());
    let mut carried = carried;
    let (size, sha256) =
        blocking(move || write_artefact(&data, id, &mut carried, journal.as_deref()))
            .await
            .map_err(to_project::refusal)?;
    Ok(Packed {
        id: id.to_string(),
        thread,
        size,
        sha256,
        harness: ran,
        copy,
        copy_as,
        agent,
    })
}

/// What a Thread from another machine goes on with here, written with
/// its rows: the account it came from and the one it runs on now, and the
/// Harness whose history it is handed, when its session stayed there.
struct Pending {
    from: String,
    to: String,
    hand: Option<String>,
}

/// `rows`, a Thread's that ran on `ran` on another machine, as it goes on
/// here (ADR 0116, decision 5), on `here`'s name for a refusal: on the
/// account of the same ID and Harness, else on one of that Harness that
/// is on; its session the same where `carried` says it came along, as
/// Claude Code's, and none where it stayed there, as Codex's, whose
/// history its next turn is handed.
fn settled(
    harnesses: &Harnesses,
    mut rows: ThreadRows,
    ran: &Ran,
    carried: &dyn Fn(&str) -> bool,
    here: &str,
) -> Result<(ThreadRows, Option<Pending>), Refusal> {
    let entry = entry_here(harnesses, ran).ok_or_else(|| {
        Refusal::conflict(format!(
            "{here} has no {}: add it there, or move the Task to another Agent first.",
            ran.name
        ))
    })?;
    if entry.id != ran.entry {
        rows = rows.with_own("harness", entry.id.clone());
    }
    let session = |evidence: &Value| {
        evidence
            .get("session")
            .and_then(Value::as_str)
            .map(str::to_owned)
    };
    let mut hand = false;
    let evidence = rows.own("evidence").map(serde_json::from_str::<Value>);
    if let Some(Ok(mut evidence)) = evidence {
        if session(&evidence).is_some_and(|id| carried(&id)) {
            // An account of another ID here goes on with it as its own.
            if evidence.get("harness").and_then(Value::as_str) == Some(&ran.entry) {
                evidence["harness"] = entry.id.clone().into();
            }
            rows = rows.with_own("evidence", evidence.to_string());
        } else {
            rows = rows.with_own_or_none("evidence", None);
            hand = true;
        }
    }
    // The sessions of the Harnesses it ran on before: only those that
    // came, each the account's here that keeps its Harness's sessions.
    let earlier = rows.own("sessions").map(serde_json::from_str::<Value>);
    if let Some(Ok(Value::Object(earlier))) = earlier {
        let came = earlier.into_iter().filter_map(|(sessions, mut evidence)| {
            session(&evidence).filter(|id| carried(id))?;
            if let Some(keeps) = harnesses.keeping(&sessions) {
                evidence["harness"] = keeps.id.into();
            }
            Some((sessions, evidence))
        });
        rows = rows.with_own("sessions", Value::Object(came.collect()).to_string());
    }
    let pending = (hand || entry.id != ran.entry).then(|| Pending {
        from: ran.entry.clone(),
        to: entry.id,
        hand: hand.then(|| ran.name.clone()),
    });
    Ok((rows, pending))
}

/// Writes what `pending` says a Thread's next turn starts with: its
/// history, when it is handed any, and its divider.
fn arrive_there(
    tx: &mut banda_kernel::Tx<'_>,
    thread: ThreadId,
    pending: Pending,
) -> Result<String, Error> {
    let history = match &pending.hand {
        Some(name) => handoff::handoff(thread, name, &store::items(tx.sql(), thread)?),
        None => None,
    };
    let how = match (&pending.hand, &history) {
        (None, _) => Moved::Same,
        (Some(_), history) => Moved::Handoff {
            handed: history
                .as_ref()
                .map(|h| h.handed.clone())
                .unwrap_or_default(),
        },
    };
    let arrived = Arrived {
        shown: false,
        history: history.map(|h| h.text),
        divider: (pending.from, pending.to, how),
    };
    store::set_arrival(tx.sql(), thread, Some(&arrived))?;
    Ok(serde_json::to_string(&arrived)?)
}

/// Writes `carried` and its files as move `id`'s artefact beneath `data`,
/// and answers its size and SHA-256. Its files are copied through no link
/// into a folder of the move's own first, so the tar holds plain files
/// only.
fn write_artefact(
    data: &Path,
    id: Uuid,
    carried: &mut Carried,
    journal: Option<&Path>,
) -> io::Result<(u64, String)> {
    pieces::sweep(&moves(data));
    let staged = staging(data, id);
    fs::create_dir_all(staged.join("data"))?;
    let arc = to_project::arc(carried.thread, &carried.rows);
    to_project::copy_all(data, &staged.join("data"), &carried.files, arc)?;
    // Its journal, from its Harness's home, beside what the Project keeps.
    // One that cannot be read stays, and its history is handed there.
    if let (Some(file), Some(at)) = (journal, &carried.files.journal) {
        let to = staged.join("data").join(JOURNALS).join(at);
        let made = to.parent().map_or(Ok(()), fs::create_dir_all);
        if let Err(error) = made.and_then(|()| fs::copy(file, &to)) {
            tracing::warn!(%error, "a session's journal does not go with its Task");
            let _ = fs::remove_file(&to);
            carried.files.journal = None;
        }
    }
    let said = serde_json::to_vec(carried).map_err(io::Error::other)?;
    fs::write(staged.join("thread.json"), &said)?;
    let path = artefact(data, id);
    let mut tar = tar::Builder::new(File::create(&path)?);
    tar.mode(tar::HeaderMode::Deterministic);
    let mut header = tar::Header::new_gnu();
    header.set_size(said.len() as u64);
    header.set_mode(0o600);
    header.set_cksum();
    tar.append_data(&mut header, "thread.json", said.as_slice())?;
    append_files(&mut tar, &staged.join("data"), Path::new("data"))?;
    tar.into_inner()?.sync_all()?;
    fs::remove_dir_all(staged.join("data"))?;
    let size = fs::metadata(&path)?.len();
    Ok((size, sha256(&path)?))
}

/// Appends each plain file beneath `folder` to `tar`, named beneath
/// `name`, in the order of their names.
fn append_files(tar: &mut tar::Builder<File>, folder: &Path, name: &Path) -> io::Result<()> {
    let mut entries = fs::read_dir(folder)?.collect::<io::Result<Vec<_>>>()?;
    entries.sort_by_key(fs::DirEntry::file_name);
    for entry in entries {
        let (path, name) = (entry.path(), name.join(entry.file_name()));
        let found = fs::symlink_metadata(&path)?;
        if found.is_dir() {
            append_files(tar, &path, &name)?;
        } else if found.is_file() {
            let mut header = tar::Header::new_gnu();
            header.set_size(found.len());
            header.set_mode(0o600);
            header.set_cksum();
            tar.append_data(&mut header, &name, File::open(&path)?)?;
        }
    }
    Ok(())
}

fn sha256(path: &Path) -> io::Result<String> {
    let (mut file, mut hash) = (File::open(path)?, Sha256::new());
    io::copy(&mut file, &mut hash)?;
    Ok(hash
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect())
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

/// Unpacks the artefact carried here as move `id` into this Project: the
/// Thread whole, as it comes from another Project.
pub async fn unpack(
    live: &Live,
    harnesses: &Harnesses,
    call: &Call,
    ask: Unpack,
) -> Result<Unpacked, Refusal> {
    let Unpack {
        id,
        sha256,
        from: from_machine,
        on,
        folder,
        copy,
        listening,
    } = ask;
    person_only(call)?;
    let here = call.project();
    may_go_to(here.scratch())?;
    // Where it works from now on: the Copy made for it, or the folder.
    let works_in = match &copy {
        Some(name) => here.in_copy(name)?.folder(),
        None => here.folder(),
    };
    let (author, id) = (call.participant(), named(&id)?);
    let data = here.data().to_owned();
    let opened = blocking(move || open_artefact(&data, id, &sha256)).await;
    let carried = opened.map_err(|error| match error.kind() {
        io::ErrorKind::NotFound => no_move(),
        io::ErrorKind::InvalidData => {
            Refusal::conflict("The Task did not come whole: carry it again.")
        }
        _ => to_project::refusal(error).into(),
    })?;
    let Carried {
        version,
        shape,
        thread,
        from,
        rows,
        images,
        files,
        earlier,
        ran,
    } = carried;
    let ours = here.read(ThreadRows::shape).await?;
    if version != CARRIED || shape != ours {
        return Err(Refusal::conflict(
            "This machine keeps a Task another way than the one it comes from: update Banda \
             on both, then move the Task.",
        ));
    }
    let _held = live.hold(thread, Hold::Moving).map_err(Hold::refused)?;
    // The Copy made for it is no other Task's: a move names none that
    // one works in, so giving it back takes none from under one.
    if let Some(name) = copy.clone() {
        let taken = here.read(move |sql| store::threads_in_copy(sql, &name));
        if taken.await? > 0 {
            return Err(Refusal::conflict(
                "Another Task works in that Copy here: the Task that comes gets one of its own.",
            ));
        }
    }
    let theirs = kept::folder(Path::new(&from.data));
    let mut came = rows
        .kept_moved(&theirs, &kept::folder(here.data()), &files.kept)
        .with_own_or_none("copy", copy.clone());
    if let Some(earlier) = earlier {
        came = came.with_own("sessions", earlier);
    }
    // The turns that wait in it start here once it left where it was
    // (`moved_on`).
    let (mut came, _) = came.held_while_carried();
    let (staged, data) = (staging(here.data(), id), here.data().to_owned());
    let copied = staged.join("data");
    // From a Project that is none of this machine's, it comes from
    // another machine: its Person is this one's here, and its account and
    // session are this machine's to say.
    let elsewhere = from.project != here.id() && call.other(from.project).await.is_err();
    let (from_machine, on) = (machine(from_machine), machine(on));
    let mut images = images;
    let mut pending = None;
    if elsewhere {
        came = (came.persons_as(author)?).held_seen_from(from_machine.as_deref(), on.as_deref())?;
        images = (images.into_iter())
            .map(|image| image.persons_as(author))
            .collect::<Result<_, _>>()?;
        if let Some(ran) = &ran {
            // Its journal goes into the home of the account it goes on
            // with here, where its Harness keeps sessions there: Codex's.
            // One that does not land is as one that did not come.
            let mut landed = None;
            if let (Some(at), Some(session), Some(entry)) = (
                &files.journal,
                session_of(&came),
                entry_here(harnesses, ran),
            ) {
                let from = copied.join(JOURNALS).join(at);
                match entry.take_journal(Path::new(at), &from, &session).await {
                    Ok(()) => landed = Some(session),
                    Err(error) => {
                        tracing::warn!(%error, "a session's journal did not land: its history is handed");
                    }
                }
            }
            let sessions = claude_sessions(&copied);
            let carried = |session: &str| {
                landed.as_deref() == Some(session)
                    || (banda_kernel::plain_name(session) == Some(session)
                        && sessions.join(format!("{session}.jsonl")).is_file())
            };
            let here = on.as_deref().unwrap_or("This machine");
            (came, pending) = settled(harnesses, came, ran, &carried, here)?;
        }
    }
    let arc = to_project::arc(thread, &came);
    let found = came.clone();
    here.read(move |sql| to_project::already(sql, thread, &found))
        .await?;
    blocking(move || {
        if copied.is_dir() {
            to_project::copy_all(&copied, &data, &files, arc)?;
        }
        Ok(())
    })
    .await
    .map_err(to_project::refusal)?;
    let said = match elsewhere {
        true => notice_across(
            (
                &from.name,
                from_machine
                    .as_deref()
                    .unwrap_or(crate::rules::message::ANOTHER),
                Path::new(&from.folder),
            ),
            (on.as_deref().unwrap_or("this machine"), &works_in),
            copy.is_some(),
            folder.unwrap_or(false),
            &listening
                .iter()
                .map(|server| (server.port, server.program.clone()))
                .collect::<Vec<_>>(),
            NOTICE,
        ),
        false => notice(&from.name, Path::new(&from.folder), &works_in, NOTICE),
    };
    let home = (from.project, from_machine.filter(|_| elsewhere));
    call.command(move |tx| {
        to_project::arrive(tx, author, thread, &came, &images, home, &said)?;
        // As it came, with what its next turn starts with: its copy is
        // given back only while it is still so.
        if let Some(pending) = pending {
            came = came.with_own("arrival", arrive_there(tx, thread, pending)?);
        }
        let (from, rows) = (from.project, came);
        came::keep(tx, id, thread, Some(&Came { from, rows }))
    })
    .await?;
    let data = here.data().to_owned();
    let tidied = blocking(move || {
        // The Copy made for it is the Task's now: a move given back
        // takes it no more.
        let _ = fs::remove_file(made_copy(&data, id));
        fs::remove_dir_all(staged)?;
        fs::remove_file(part(&data, id))
    });
    if let Err(error) = tidied.await {
        tracing::warn!(%error, "what a move carried here could not be tidied");
    }
    Ok(Unpacked { thread })
}

/// Opens the artefact carried here as move `id`, if it is `sha256`'s,
/// into the move's own folder, and answers what it carries. Only plain
/// files beneath `data/` and `thread.json` come out of it.
fn open_artefact(data: &Path, id: Uuid, sha: &str) -> io::Result<Carried> {
    let path = part(data, id);
    pieces::plain(&path)?;
    if !sha256(&path)?.eq_ignore_ascii_case(sha) {
        return Err(bad("another hash"));
    }
    let staged = staging(data, id);
    if fs::symlink_metadata(&staged).is_ok() {
        fs::remove_dir_all(&staged)?;
    }
    made(data, id)?;
    let mut tar = tar::Archive::new(File::open(&path)?);
    let mut landing = memory::Landing::default();
    for entry in tar.entries()? {
        let mut entry = entry?;
        // As the other machine wrote it: this one's system may read a name
        // an Arc's Agent gave as another, or not at all.
        let written = entry.path_bytes().into_owned();
        let mut put = || put_entry(&staged, &mut entry);
        match written.strip_prefix(b"data/") {
            Some(file) => landing.put(&staged.join("data"), file, put)?,
            None => put()?,
        }
    }
    let said = fs::read(staged.join("thread.json")).map_err(|_| bad("no thread.json"))?;
    serde_json::from_slice(&said).map_err(|_| bad("thread.json of another shape"))
}

/// What an artefact that is none is refused with.
fn bad(why: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, why)
}

/// Writes `entry` of an artefact beneath `staged`, if an artefact has such.
fn put_entry(staged: &Path, entry: &mut tar::Entry<'_, impl Read>) -> io::Result<()> {
    let name = entry.path()?.into_owned();
    let within = name
        .components()
        .all(|part| matches!(part, Component::Normal(_)));
    let ours = name == Path::new("thread.json") || name.starts_with("data");
    if !within || !ours || entry.header().entry_type() != tar::EntryType::Regular {
        return Err(bad("an entry no artefact has"));
    }
    let to = staged.join(name);
    if let Some(folder) = to.parent() {
        fs::create_dir_all(folder)?;
    }
    io::copy(entry, &mut File::create_new(&to)?).map(drop)
}

/// Takes the Thread packed as move `id` out of this Project, for the
/// `project` it went to, if it is still as it was packed and at rest.
pub async fn leave(live: &Live, call: &Call, ask: Leave) -> Result<(), Refusal> {
    let Leave {
        id,
        project,
        machine: to,
        folder: went,
    } = ask;
    let to = (project, machine(to));
    person_only(call)?;
    let here = call.project();
    let (author, id) = (call.participant(), named(&id)?);
    let staged = staging(here.data(), id);
    let said = staged.join("thread.json");
    let carried: Carried = blocking(move || {
        pieces::plain(&said)?;
        serde_json::from_slice(&fs::read(&said)?).map_err(io::Error::other)
    })
    .await
    .map_err(|_| no_move())?;
    let (thread, rows) = (carried.thread, carried.rows);
    let copy = rows.own("copy").map(str::to_owned);
    let _held = live.hold(thread, Hold::Moving).map_err(Hold::refused)?;
    // Its Copy went with it, all but ignored files: nothing is left
    // here to keep it for (ADR 0150, decision 3). But a fork works where
    // its source does: the Copy stays while one does.
    let lone = call
        .command(move |tx| {
            crate::waits::task_gone(tx, author, thread, "moved to another machine")?;
            crate::moving::left(tx, thread, project, id, false)?;
            to_project::leave(tx, author, thread, &rows, to)?;
            Ok(match &copy {
                Some(name) if store::threads_in_copy(tx.sql(), name)? == 0 => {
                    // Gone with it or left here, it is no Task's to
                    // settle any more (`deleting::sweep_copies`).
                    store::forget_copy(tx.sql(), name)?;
                    copy
                }
                _ => None,
            })
        })
        .await?;
    live.forget_thread(here.id(), thread).await;
    if let (Some(name), Some(true)) = (lone, went)
        && let Err(refusal) = here.remove_copy(&name, true).await
    {
        tracing::warn!(%refusal, "the Copy a moved Task left stays");
    }
    let path = artefact(here.data(), id);
    let folder = packed_file(here.data(), id, Part::Folder);
    let tidied = blocking(move || {
        // Its folder's work, where the Git App packed any.
        let _ = fs::remove_file(&folder);
        fs::remove_dir_all(&staged)?;
        fs::remove_file(&path)
    });
    if let Err(error) = tidied.await {
        tracing::warn!(%error, "a move's artefact could not be taken away");
    }
    Ok(())
}

/// How this engine keeps a Thread, for another machine to compare with
/// its own before it packs one for here.
pub async fn keeps(call: &Call) -> Result<Keeps, Refusal> {
    person_only(call)?;
    let shape = call.project().read(ThreadRows::shape).await?;
    let said = serde_json::to_vec(&shape).map_err(Error::from)?;
    let shape = (Sha256::digest(said).iter())
        .map(|byte| format!("{byte:02x}"))
        .collect();
    Ok(Keeps {
        version: CARRIED,
        shape,
    })
}

/// The Thread move `id` brought into this Project, while that is kept: a
/// day.
pub async fn brought(call: &Call, id: &str) -> Result<ThreadId, Refusal> {
    person_only(call)?;
    let id = named(id)?;
    let came = call.project().read(move |sql| came::of(sql, id));
    came.await?.ok_or_else(no_move)
}

/// Takes away the Copy `git.unpack_folder` made here for move `id`, given
/// back before a Task landed as it (#3938): only while no Task works in it
/// and nothing in its folder changed since its work was laid, so it holds
/// nothing but what the move carried, which is still where it came from.
async fn copy_goes(here: &banda_kernel::ModuleProject, id: Uuid) -> Result<(), Refusal> {
    let made = made_copy(here.data(), id);
    let read = made.clone();
    let Ok(name) = blocking(move || fs::read_to_string(read)).await else {
        return Ok(());
    };
    let of = name.clone();
    let works = here.read(move |sql| store::threads_in_copy(sql, &of));
    let copy = here.copies().into_iter().find(|one| one.name == name);
    if works.await? == 0
        && let Some(copy) = copy
    {
        let laid = made.clone();
        let untouched = blocking(move || unchanged_since(&copy.folder, &laid));
        if untouched.await.map_err(Error::from)? {
            here.remove_copy(&name, true).await?;
        }
    }
    // Gone, or the Person's from now on.
    blocking(move || fs::remove_file(made))
        .await
        .map_err(Error::from)?;
    Ok(())
}

/// Whether nothing in `folder`, but git's own, changed after `mark` was
/// written.
fn unchanged_since(folder: &Path, mark: &Path) -> io::Result<bool> {
    let at = fs::metadata(mark)?.modified()?;
    let mut left = vec![folder.to_owned()];
    while let Some(path) = left.pop() {
        let found = fs::symlink_metadata(&path)?;
        if found.modified()? > at {
            return Ok(false);
        }
        if found.is_dir() {
            for entry in fs::read_dir(&path)? {
                let entry = entry?;
                if entry.file_name() != ".git" {
                    left.push(entry.path());
                }
            }
        }
    }
    Ok(true)
}

/// Takes the copy move `id` wrote here back out, as the Thread stayed
/// where it was: only while the copy is as it came, so nothing done with
/// it here since is lost. A copy that is gone leaves nothing to do, and one
/// that has not landed yet lands no more, and the Copy made for its folder
/// goes; one held meanwhile is asked for again.
pub async fn give_back(live: &Live, call: &Call, OneMove { id }: OneMove) -> Result<(), Refusal> {
    person_only(call)?;
    let here = call.project();
    let (author, id) = (call.participant(), named(&id)?);
    let came = here.write(move |tx| came::give_back(tx, id));
    let Some(thread) = came.await? else {
        return copy_goes(here, id).await;
    };
    let held = live.hold(thread, Hold::Moving);
    let _held = held.map_err(|held| Refusal::new(Code::Busy, held.refused().message))?;
    let made = call.command(move |tx| {
        // As it is kept now: it may have come by a later move meanwhile.
        let Some(Came { from, rows }) = came::kept(tx.sql(), id)? else {
            return Ok(None);
        };
        let there = ThreadRows::read(tx.sql(), thread)?;
        if !there.is_some_and(|there| there.came_with(&rows)) {
            let went_on = "The Task went on here since it came, so its copy stays.";
            return Err(Refusal::conflict(went_on).into());
        }
        crate::waits::task_gone(tx, author, thread, "left this Project")?;
        store::forget_thread(tx.sql(), thread, tx.now())?;
        store::keep_left(tx.sql(), thread, (from, None), tx.now())?;
        let left = Fact::ThreadLeft {
            thread,
            to: from,
            machine: None,
        };
        emit(tx, author, thread, &left)?;
        Ok(Some(rows.own("copy").map(str::to_owned)))
    });
    let Some(made) = made.await? else {
        return Ok(());
    };
    live.forget_thread(here.id(), thread).await;
    // The Copy made for it here goes with it.
    if let Some(name) = made
        && let Err(refusal) = here.remove_copy(&name, true).await
    {
        tracing::warn!(%refusal, "the Copy made for a Task that stayed where it was stays");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What opening an artefact fails with that has a file by each of
    /// `names`, and no Task.
    fn opened(names: &[&[u8]]) -> io::Error {
        let root = tempfile::tempdir().unwrap();
        let (data, id) = (root.path(), Uuid::new_v4());
        made(data, id).unwrap();
        let mut tar = tar::Builder::new(File::create_new(part(data, id)).unwrap());
        for name in names {
            let mut header = tar::Header::new_gnu();
            // As bytes: `append_data` reads a path as this system does.
            header.as_old_mut().name[..name.len()].copy_from_slice(name);
            header.set_size(1);
            header.set_mode(0o600);
            header.set_cksum();
            tar.append(&header, &b"x"[..]).unwrap();
        }
        tar.finish().unwrap();
        drop(tar);
        let sha = sha256(&part(data, id)).unwrap();
        open_artefact(data, id, &sha).err().unwrap()
    }

    #[test]
    fn a_memorys_name_this_machine_cannot_hold_is_refused_by_that_name() {
        // The same name twice: what a Mac makes of two that differ in case.
        let memory = opened(&[&b"data/memory/arcs/a/Notes.md"[..]; 2]);
        let named = "cannot hold the file `memory/arcs/a/Notes.md`";
        assert!(memory.to_string().contains(named), "{memory}");
        // Any other file of a Task is as it was.
        let other = opened(&[&b"data/files/a/Notes.md"[..]; 2]);
        assert_eq!(other.kind(), io::ErrorKind::AlreadyExists);
    }

    #[test]
    fn a_memorys_name_is_read_as_the_other_machine_wrote_it() {
        let back = opened(&[br"data/memory/arcs/a/one\two.md"]);
        let bytes = opened(&[b"data/memory/arcs/a/\xff.md"]);
        // Where it lands, the artefact goes on to what this one lacks.
        let lacks = |error: &io::Error| error.to_string() == "no thread.json";
        match cfg!(windows) {
            true => assert!(back.to_string().contains(r"one\two.md"), "{back}"),
            false => assert!(lacks(&back), "{back}"),
        }
        match cfg!(target_os = "linux") {
            true => assert!(lacks(&bytes), "{bytes}"),
            false => assert!(
                bytes.to_string().contains("cannot hold the file"),
                "{bytes}"
            ),
        }
    }
}
