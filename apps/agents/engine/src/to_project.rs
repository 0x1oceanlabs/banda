//! A Thread moves to another Project of this machine (ADR 0098, decision
//! 14: the card's "Move to Project…"). It goes whole: its rows in the
//! module's tables, with its Person's marks, its Later, the parent it
//! names, what its turns changed in lines and its sub-agents' lanes (ADR
//! 0103); the images its items name, a fork's of its source too (ADR
//! 0027); and the files they name in the Project's data, its images, its
//! Visuals' pages, the files kept for its Person's messages (ADR 0026),
//! which its messages name in the new Project's data from then on, and its
//! Claude Code sessions with their sub-agents' (ADR 0078, decision 3). An
//! Arc takes its Memory (#3627). A Task takes its side chats in the
//! same move and the same two writes, one per Project (ADR 0209).
//! Its messages are found in the new Project's search, and no more in the old
//! one's. Its session goes on there from its next turn, in the new
//! Project's folder, and the Thread says so in a notice its Agent reads
//! before its next message. What its Agent changed stays in the old
//! folder. A Thread that works in a Copy does not move here: its Copy is
//! of its Project's folder, and another Project's is another (ADR 0150,
//! decision 4). The old Project's log keeps
//! what the Thread said there, and a Thread whose parent it is, or that
//! is its parent, names it still.
//!
//! Only a Thread at rest moves ([`may_move`]), so no turn, sub-agent,
//! Question or answer from another Thread is left behind, and only one
//! move of it at a time, and no delete of it meanwhile ([`Live::hold`]).
//! Its session here closes only once the Thread left. A turn or sub-agent
//! that begins here while it moves changes it, so the old Project refuses
//! to let it go, and that work goes on here: a move that does not happen
//! cuts nothing off.
//! Its files go first, each through no link, as either Project's Agent may
//! write its sessions ([`banda_system::host::copy_beneath`]): a session
//! file there already is replaced only by one that goes on from it, so a
//! fork that names its source's session never takes back what the source
//! said since. Then its rows go into the new Project, then out of the old
//! one in the command itself, which writes nothing there if anything of
//! the Thread changed meanwhile, or it is at rest no more: the copy is
//! then taken back, while the Thread is still here and its copy as it was
//! written, and the Person is asked to try again. Cut short between the
//! two writes, as by a crash, the Thread is in both Projects, and nothing
//! of it is lost; moved again from where it was, the move goes on, while
//! its copy is as it came.

use crate::acp::Evidence;
use crate::images::{Images, blocking};
use crate::kept;
use crate::live::{Hold, Holding, Live};
use crate::memory;
use crate::model::{Fact, ImageId, ThreadId, VisualId};
use crate::moving::rows::{self, ImageRow, ThreadRows};
use crate::notices::{self, NOTICE};
use crate::rules::to_project::{Stands, may_go_to, may_move, moves_here, notice};
use crate::search;
use crate::starters::wrote::{self, Wrote};
use crate::starters::{gone, names};
use crate::store;
use crate::to_machine::{made, moves};
use crate::visuals::Visuals;
use crate::{effects, emit, queue, wakes};
use banda_harnesses::{Harnesses, claude_sessions};
use banda_kernel::{Call, Code, Error, ModuleProject, Participant, ProjectId, Refusal, Right, Tx};
use banda_system::host::pieces;
use rusqlite::Connection;
use serde::Deserialize;
use std::collections::HashSet;
use std::io;
use std::path::{Path, PathBuf};
use ts_rs::TS;
use uuid::Uuid;

/// Said of a move whose asker no Task here has.
const NO_ONE_S: &str = "Banda can't tell who requested this move. This machine has or had \
                        another member, so you'll need to move the Task yourself.";

/// Said of a move whose asker's own Task went as it was asked.
const LEFT: &str = "The Agent that requested this move has left the Project. Try moving the \
                    Task again.";

/// Said to one who only ends a move, of which nothing landed.
pub(crate) const NOT_THERE: &str = "The Task is not there yet.";

/// What `agents.move_task` is asked: the Thread, and the Project it
/// moves to.
#[derive(Deserialize, TS, schemars::JsonSchema)]
#[ts(export_to = "agents/")]
pub struct MoveThread {
    /// The Thread's ID, as `threads` lists it.
    pub thread: ThreadId,
    /// The Project it moves to, another of this machine's.
    pub project: ProjectId,
    /// Its Person's words for its Agent there, which wait in it, held by
    /// the move, until it left here (#4779).
    #[serde(default)]
    #[ts(optional)]
    pub message: Option<String>,
}

/// Moves `thread` from the call's Project to `project`, for the one
/// who calls. One there already stays as it is.
pub async fn move_task(
    live: &Live,
    harnesses: &Harnesses,
    call: &Call,
    MoveThread {
        thread,
        project,
        message,
    }: MoveThread,
) -> Result<(), Refusal> {
    let mut author = call.participant();
    let here = call.project();
    if project == here.id() {
        return Ok(());
    }
    let mut message = crate::moving::words(author, message)?;
    // Of an Agent no Task here has, as a Harness process's shells or one
    // whose Task left, nothing says for whom it works: it moves one where
    // this machine never had more than the one member.
    if let Some(agent) = author.agent()
        && here
            .read(move |sql| Ok(store::thread_of(sql, agent)?.is_none()))
            .await?
    {
        // Its Task left as it asked, and what it may do was read by it.
        if call.thread().is_some() {
            return Err(Refusal::conflict(LEFT));
        }
        call.own(Right::Read)
            .await
            .map_err(|refused| match refused.code {
                Code::Forbidden => Refusal::forbidden(NO_ONE_S),
                _ => refused,
            })?;
    }
    // One move of it at a time, and no delete meanwhile.
    let _held = live.hold(thread, Hold::Moving).map_err(Hold::refused)?;
    let there = call.other(project).await?;
    may_go_to(there.scratch())?;
    crate::leaving::ready(harnesses, here, thread).await?;
    wrote::logged::read(&there).await?; // Or it would take what comes for older.
    let (members, wrote, begun, had_told) = here
        .read(move |sql| {
            let members = group(sql, thread, false)?;
            let ids: Vec<_> = members.iter().map(|(member, _)| *member).collect();
            let begun = crate::moving::begun(sql, thread, project)?;
            let had_told = wakes::had(sql, thread)?;
            Ok((members, wrote::of_each(sql, &ids)?, begun, had_told))
        })
        .await?;
    let mut originals = Vec::new();
    let mut arriving = Vec::new();
    let mut files = Vec::new();
    let mut waits = false;
    let ours = kept::folder(here.data());
    let theirs = kept::folder(there.data());
    let words = message.is_some();
    let (home, id) = (
        here.id(),
        begun
            .as_ref()
            .and_then(|one| one.id)
            .unwrap_or_else(Uuid::new_v4),
    );
    let gone: Vec<_> = members.iter().map(|(member, _)| *member).collect();
    let _sides = hold(live, gone.iter().skip(1)).map_err(Hold::refused)?;
    // Each tab takes its own rows, queue, attachments and sessions.
    // The move has just one landing and one last word for all of them.
    for (member, mut one) in members {
        one.files.kept = one.rows.kept_in(&ours);
        let mut came = one.rows.clone().kept_moved(&ours, &theirs, &one.files.kept);
        if let Some(earlier) = one.earlier {
            came = came.with_own("sessions", earlier);
        }
        if one.fresh {
            came = came.with_own_or_none("evidence", None);
        }
        let came = came.in_project((home, &here.name()), project, &gone);
        // The Person addressed the Task alone, never its other tabs.
        let note = if member == thread {
            message.take()
        } else {
            None
        };
        let (came, queued) = came.held_while_carried(note.is_some());
        let arc = arc(member, &one.rows);
        waits |= queued || arc.is_some(); // An Arc catches up there.
        files.push((one.files, arc));
        originals.push((member, one.rows));
        arriving.push((member, came, one.images, note));
    }
    // A copy that went on there refuses the whole move before any file
    // is copied. A crash between arrival and departure can be retried.
    let (arriving, had, landed, stands) = there
        .read(move |sql| {
            let mut stands = 0;
            for (member, rows, _, note) in &arriving {
                stands += usize::from(already(sql, *member, rows, note.as_deref())?.is_some());
            }
            let whole = stands == arriving.len();
            let landed = whole && crate::moving::came::of(sql, id)? == Some(thread);
            Ok((arriving, had(sql)?, landed, stands > 0))
        })
        .await?;
    // Another than its asker only ends it, as theirs, once it landed, also
    // where the asker's own step was refused just now.
    if let Some(by) = begun.and_then(|one| one.by)
        && by != author
    {
        if !landed {
            return Err(Refusal::conflict(match stands {
                true => "A copy of the Task is there already.",
                false => NOT_THERE,
            }));
        }
        author = by;
    }
    let (from, to) = (here.data().to_owned(), there.data().to_owned());
    let copied = blocking(move || {
        pieces::sweep(&moves(&to));
        // The Arc's Memory is replaced last, after all plain copies.
        for (files, arc) in files.into_iter().rev() {
            copy_all(&from, &to, &files, arc, &had)?;
        }
        Ok(())
    });
    copied.await.map_err(refusal)?;
    let said = notice(&here.name(), &here.folder(), &there.folder(), NOTICE);
    let whose = there.clone();
    let went = wrote.clone();
    here.write(move |tx| crate::moving::begins(tx.sql(), thread, project, id))
        .await?;
    let arrived = there
        .write(move |tx| {
            crate::moving::came::keep(tx, id, thread, None)?;
            let mut arrived = Vec::new();
            for (member, rows, images, note) in arriving {
                arrive(
                    tx,
                    author,
                    member,
                    (&rows, &images),
                    (home, None),
                    &said,
                    note,
                )?;
                arrived.push(member);
            }
            wrote::came(tx.sql(), &went)?;
            wakes::came(tx.sql(), thread, had_told)?;
            same_sides(tx.sql(), thread, arrived.iter().skip(1).copied())?;
            named(tx, &whose, arrived)
        })
        .await;
    // Where this is not kept, the Task's line says to look for a copy.
    let nothing_there =
        here.write(move |tx| crate::moving::nothing_there(tx.sql(), thread, project));
    let arrived = match arrived {
        Ok(arrived) => arrived,
        Err(refused) => {
            // What landed before is there still, and a write that broke off
            // may be.
            if !stands && matches!(refused, Error::Refused(_)) {
                let _ = nothing_there.await;
            }
            return Err(refused.into());
        }
    };
    let left = call
        .command(move |tx| {
            writers_leave(tx.sql(), &gone, &wrote)?;
            let how = format!("moved to the Project {project}");
            crate::waits::tasks_gone(tx, author, &gone, &how)?;
            crate::moving::left(tx, thread, project, id, waits, words)?;
            leave_together(tx, author, thread, originals, (project, None))
        })
        .await;
    match &left {
        Ok(()) => {
            for (member, _) in arrived {
                live.forget_thread(home, member).await;
            }
        }
        Err(_) if take_back(here, &there, author, thread, arrived).await => {
            let _ = nothing_there.await;
        }
        Err(_) => {}
    }
    left
}

/// One snapshot for the Task and all the tabs travelling beside it.
pub(crate) fn group(
    sql: &Connection,
    thread: ThreadId,
    across: bool,
) -> Result<Vec<(ThreadId, Leaving)>, Error> {
    if store::sides::of(sql, thread)?.is_some() {
        return Err(Refusal::conflict("A side chat stays beside its Task.").into());
    }
    let mut group = vec![(thread, taking(sql, thread, across)?)];
    for side in store::sides::beside(sql, thread)? {
        group.push((side, taking(sql, side, across)?));
    }
    Ok(group)
}

/// Keep every member in place for one step. A hold is released on return
/// even if a later member was busy.
pub(crate) fn hold<'a, 'b>(
    live: &'a Live,
    members: impl IntoIterator<Item = &'b ThreadId>,
) -> Result<Vec<Holding<'a>>, Hold> {
    members
        .into_iter()
        .map(|&id| live.hold(id, Hold::Moving))
        .collect()
}

/// What `arrived` in `project`, once the owner's other IDs in it are
/// learned: whose it is reads right from the first, and it is given as it
/// is then, which a copy taken back out is held to.
pub(crate) fn named(
    tx: &mut Tx<'_>,
    project: &ModuleProject,
    arrived: Vec<ThreadId>,
) -> Result<Vec<(ThreadId, ThreadRows)>, Error> {
    // What each Person had here from before ends now, and what came is new.
    for (person, _) in names::learned(tx, project)? {
        gone::first(tx, project, person, &arrived)?;
    }
    let read = |member| {
        let rows = ThreadRows::read(tx.sql(), member)?;
        Ok((member, rows.ok_or_else(Refusal::internal)?))
    };
    arrived.into_iter().map(read).collect()
}

/// A new or missing tab since the snapshot invalidates the whole move.
pub(crate) fn same_sides(
    sql: &Connection,
    task: ThreadId,
    expected: impl Iterator<Item = ThreadId>,
) -> Result<(), Error> {
    if expected.ne(store::sides::beside(sql, task)?) {
        return Err(Refusal::conflict("The Task's side chats changed. Move it again.").into());
    }
    Ok(())
}

/// Leave in reverse so a pending fork can still name its source.
pub(crate) fn leave_together(
    tx: &mut Tx<'_>,
    author: Participant,
    task: ThreadId,
    members: Vec<(ThreadId, ThreadRows)>,
    to: (ProjectId, Option<String>),
) -> Result<(), Error> {
    same_sides(tx.sql(), task, members.iter().skip(1).map(|(id, _)| *id))?;
    for (member, rows) in members.into_iter().rev() {
        leave(tx, author, member, rows, to.clone())?;
    }
    Ok(())
}

/// A Thread about to move: its rows, the images its items name, and the
/// files they name.
pub(crate) struct Leaving {
    pub(crate) rows: ThreadRows,
    /// An unopened side chat whose source session no longer travels.
    /// The arriving chat takes its history from the log (#5006).
    pub(crate) fresh: bool,
    pub(crate) images: Vec<ImageRow>,
    pub(crate) files: Files,
    /// The sessions of the Harnesses it ran on before as it has them in
    /// the Project it moves to, as JSON, when one of them stays here.
    pub(crate) earlier: Option<String>,
}

/// The files a Thread's rows name in its Project's data.
#[derive(Clone, Debug, serde::Serialize, Deserialize)]
pub(crate) struct Files {
    pub(crate) images: Vec<ImageId>,
    pub(crate) visuals: Vec<VisualId>,
    /// Its sessions' IDs, the one it has and those of the Harnesses it ran
    /// on before (ADR 0078, decision 5): Claude Code's are files here.
    pub(crate) sessions: Vec<String>,
    /// The folders of the files kept for its Person's messages, by their
    /// names ([`ThreadRows::kept_in`]).
    pub(crate) kept: Vec<String>,
    /// Its session's journal, of a Harness that keeps it in its own home
    /// and not here, as Codex: where it is beneath that home's sessions,
    /// and in the artefact beneath `journals` (ADR 0150, decision 9).
    /// Only a move to another machine carries one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) journal: Option<String>,
}

/// One member, either the Task itself or a side chat moving with it.
fn taking(sql: &Connection, thread: ThreadId, across: bool) -> Result<Leaving, Error> {
    let rows = ThreadRows::read(sql, thread)?
        .ok_or_else(|| Refusal::not_found("There is no such Task."))?;
    let fresh = check_move(sql, thread)?;
    if !across {
        moves_here(rows.own("copy"))?;
    }
    let images = rows::thread_images(sql, thread)?;
    let now = store::evidence::<Evidence>(sql, thread)?;
    let mut before = store::sessions::<Evidence>(sql, thread)?;
    // A session of a Harness it ran on before that forks, as a fork's
    // that went to another Harness before its own opened, is its
    // source's, which says what came after the fork too: it stays here,
    // and there the Thread has none on that Harness, so going back to it
    // hands it its history, as to a Harness it never ran on.
    let all = before.len();
    if before.values().any(Evidence::forks) {
        let source = source_sessions(sql, thread)?;
        before.retain(|_, earlier| !earlier.forks() || comes_with(&source, earlier));
    }
    let earlier = (before.len() < all)
        .then(|| serde_json::to_string(&before))
        .transpose()?;
    // A side chat still to fork names the session its Task takes.
    let sessions = now
        .into_iter()
        .chain(before.into_values())
        .filter(|e| !e.forks());
    let files = Files {
        images: images.iter().map(|named| named.image.id).collect(),
        visuals: store::thread_visuals(sql, thread)?,
        sessions: sessions.map(|e| e.session().to_owned()).collect(),
        // As the rows name them in the Project's data, which the caller has.
        kept: Vec::new(),
        journal: None,
    };
    Ok(Leaving {
        rows,
        fresh,
        images,
        files,
        earlier,
    })
}

/// Only a side chat moving with the very session it will fork may
/// keep that marker. Its Task can have switched Harnesses since then.
fn source_sessions(sql: &Connection, thread: ThreadId) -> Result<Vec<Evidence>, Error> {
    let Some(task) = store::sides::of(sql, thread)? else {
        return Ok(Vec::new());
    };
    sessions_of(sql, task)
}

/// The session a Thread has, and those it had on other Harnesses: not one
/// it has yet to fork, which is its source's.
fn sessions_of(sql: &Connection, thread: ThreadId) -> Result<Vec<Evidence>, Error> {
    let mut all = named_by(sql, thread)?;
    all.retain(|e| !e.forks());
    Ok(all)
}

/// [`sessions_of`], with the one it has yet to fork.
pub(crate) fn named_by(sql: &Connection, thread: ThreadId) -> Result<Vec<Evidence>, Error> {
    let now = store::evidence::<Evidence>(sql, thread)?;
    let earlier = store::sessions::<Evidence>(sql, thread)?;
    Ok(now.into_iter().chain(earlier.into_values()).collect())
}

fn comes_with(source: &[Evidence], pending: &Evidence) -> bool {
    source
        .iter()
        .any(|e| e.harness() == pending.harness() && e.session() == pending.session())
}

/// Check each member at packing and again at departure. A side chat
/// whose Task has cleared or rewound its session can go without it. It
/// starts fresh with the history through its own cutoff. An ordinary
/// pending fork has no such history and stays.
fn check_move(sql: &Connection, thread: ThreadId) -> Result<bool, Error> {
    let pending = store::evidence::<Evidence>(sql, thread)?.filter(Evidence::forks);
    let stays = match pending {
        None => false,
        Some(pending) => !comes_with(&source_sessions(sql, thread)?, &pending),
    };
    let fresh = stays && store::sides::of(sql, thread)?.is_some();
    may_move(Stands {
        works: store::running(sql, thread)?.is_some(),
        lanes: store::lanes_unended(sql, thread)?,
        asks: store::asks(sql, thread)?,
        awaited: store::awaited(sql, thread)?,
        answers_elsewhere: crate::elsewhere::awaited_elsewhere(sql, thread)?,
        forks: stays && !fresh,
        closed: store::archived(sql, thread)?.is_some_and(|archived| archived.by.is_some()),
    })?;
    Ok(fresh)
}

/// Copies the files of `files` from one Project's data, `from`, into
/// another's, `to`, each whole: an image, a Visual's page, a kept file's
/// folder, and of a Claude Code session its transcript, its sub-agents'
/// and the project key it was written under, as the adapter Banda carries
/// keeps them (`sessions.ts`). One that is not there is passed over, and
/// one a session ID names that is no plain file name too.
fn copy_files(from: &Path, to: &Path, files: &Files) -> io::Result<()> {
    // Each as it is named beneath a Project's data.
    let data = Path::new("");
    let (images, visuals) = (Images::of(data), Visuals::of(data));
    let mut paths: Vec<PathBuf> = (files.images.iter())
        .map(|&image| images.path(image))
        .collect();
    paths.extend((files.visuals.iter()).map(|&page| visuals.path(page)));
    paths.extend((files.kept.iter()).map(|name| kept::folder(data).join(name)));
    let sessions = claude_sessions(data);
    // Listed through no link; each is copied through none either.
    let kept = from.join(sessions.join("keys"));
    let keys = match std::fs::symlink_metadata(&kept) {
        Ok(found) if found.is_dir() => std::fs::read_dir(&kept)?
            .map(|key| key.map(|k| k.file_name()))
            .collect::<io::Result<_>>()?,
        _ => Vec::new(),
    };
    for session in &files.sessions {
        let Some(its) = transcripts(session) else {
            continue;
        };
        paths.extend(its);
        for key in &keys {
            paths.push(sessions.join("keys").join(key).join(session));
        }
    }
    banda_system::host::copy_beneath(from, to, &paths).map_err(|(error, _)| error)
}

/// Where a Claude Code `session` is beneath a Project's data: its
/// transcript, and its sub-agents'. None for an ID that is no plain name.
fn transcripts(session: &str) -> Option<[PathBuf; 2]> {
    let session = banda_kernel::plain_name(session).filter(|plain| *plain == session)?;
    let sessions = claude_sessions(Path::new(""));
    Some([format!("{session}.jsonl"), session.to_owned()].map(|name| sessions.join(name)))
}

/// The sessions the Threads of this Project have, and had on another
/// Harness: their files here are theirs to go on with ([`set_aside`]). One
/// a fork has yet to begin from is not its own: the copy that comes back
/// has all it had as the Thread left.
pub(crate) fn had(sql: &Connection) -> Result<HashSet<String>, Error> {
    let mut all = HashSet::new();
    for (thread, _) in store::every_thread(sql)? {
        let its = sessions_of(sql, thread)?;
        all.extend(its.iter().map(|e| e.session().to_owned()));
    }
    Ok(all)
}

/// Makes room in the Project's data `to` for the sessions of `files` that
/// come back from `from`: a transcript there, or its sub-agents', that went
/// another way, of a session no Thread there `had`, goes into a folder of
/// its own beneath `moves/`, to the sweep. Claude Code writes its closing
/// lines into one once its Thread was packed (#5255). What goes is told in
/// `aside`: its place, and where it is.
fn set_aside(
    from: &Path,
    to: &Path,
    files: &Files,
    had: &HashSet<String>,
    aside: &mut Vec<(PathBuf, PathBuf)>,
) -> io::Result<()> {
    let copy = |paths: &[PathBuf]| {
        banda_system::host::copy_beneath(from, to, paths).map_err(|(error, _)| error)
    };
    let there = |path: &PathBuf| std::fs::symlink_metadata(to.join(path)).is_ok();
    let into = Uuid::new_v4();
    let left = files.sessions.iter().filter(|one| !had.contains(*one));
    for paths in left.filter_map(|session| transcripts(session)) {
        // Where no transcript comes, as a link does not, the old one stays.
        let came = std::fs::symlink_metadata(from.join(&paths[0]));
        if !came.is_ok_and(|file| file.is_file()) {
            continue;
        }
        for path in paths.into_iter().filter(there) {
            match copy(std::slice::from_ref(&path)) {
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
                    // Its folders are plain ones, or the copy had not got
                    // this far.
                    let name = path.file_name().unwrap_or_default();
                    let (place, into) = (to.join(&path), made(to, into)?.join(name));
                    banda_system::host::move_folder(&place, &into)?;
                    aside.push((place, into));
                }
                copied => copied?,
            }
        }
    }
    Ok(())
}

/// `thread`, when its `rows` say it is an Arc: what keeps a Memory.
pub(crate) fn arc(thread: ThreadId, rows: &ThreadRows) -> Option<ThreadId> {
    (rows.own("kind") == Some("arc")).then_some(thread)
}

/// Copies all a Thread takes along from `from` to `to`, two Projects'
/// data: its `files` ([`copy_files`]), and an `arc`'s Memory
/// ([`memory::take`]). What that takes the place of goes into a folder of
/// its own beneath `moves/`, as the move's is gone before ([`pieces::sweep`]),
/// and so does what the sessions take the place of in a Project whose
/// Threads `had` theirs ([`set_aside`]): back again, where the copy fails.
pub(crate) fn copy_all(
    from: &Path,
    to: &Path,
    files: &Files,
    arc: Option<ThreadId>,
    had: &HashSet<String>,
) -> io::Result<()> {
    let mut aside = Vec::new();
    let copied =
        set_aside(from, to, files, had, &mut aside).and_then(|()| copy_files(from, to, files));
    if let Err(error) = copied {
        for (place, before) in aside {
            // A folder may have come in part; a file is replaced.
            let _ = banda_system::host::remove_all(&place);
            if let Err(error) = banda_system::host::rename(&before, &place) {
                tracing::warn!(%error, "a session set aside could not be put back");
            }
        }
        return Err(apart(error));
    }
    let Some(arc) = arc else { return Ok(()) };
    memory::take(from, to, arc, || made(to, Uuid::new_v4()))
}

/// `error` of [`copy_files`], in words where a file of the Thread's went
/// another way in the other Project, as a session two copies of the Thread
/// went on with.
fn apart(error: io::Error) -> io::Error {
    if error.kind() != io::ErrorKind::AlreadyExists {
        return error;
    }
    let apart = "This Task's session went on another way in that Project, so it stays here.";
    io::Error::other(Refusal::conflict(apart))
}

/// What a move is refused with where a copy of its failed with `error`: in
/// the words the copy has for it, or as any other failure.
pub(crate) fn refusal(error: io::Error) -> Error {
    match error.downcast::<Refusal>() {
        Ok(refusal) => refusal.into(),
        Err(error) => error.into(),
    }
}

/// `thread` as the Project it moves to has it already: none, as it should
/// be; or its rows, when a move cut short left it there as it came with
/// `rows`, and its Person's `message` for the move where it landed, and
/// the move goes on. One that went on there is refused.
pub(crate) fn already(
    sql: &Connection,
    thread: ThreadId,
    rows: &ThreadRows,
    message: Option<&str>,
) -> Result<Option<ThreadRows>, Error> {
    let Some(there) = ThreadRows::read(sql, thread)? else {
        rows.names_no_others(sql)?;
        return Ok(None);
    };
    let conflict = || Refusal::conflict("This Task is in that Project already.");
    if !there.came_with(rows, message.is_some()) {
        return Err(conflict().into());
    }
    // A previous landing with different words in the queue is not the
    // same move. Never acknowledge a message that would not be posted.
    if let Some(message) = message {
        let appended = store::appended_message(sql, thread)?.ok_or_else(conflict)?;
        let (_, item) = store::item(sql, appended)?.ok_or_else(conflict)?;
        if !matches!(item.body, crate::model::Body::Message { text, .. } if text == message) {
            return Err(conflict().into());
        }
    }
    Ok(Some(there))
}

/// Writes `rows` and `images`, `thread` whole, into this Project, from
/// `from`, with the line that says so and its Person's words for the
/// move, `message`, which wait in it (#4779), and answers its rows as
/// they are now.
/// One here already, as it came before, is not written again.
pub(crate) fn arrive(
    tx: &mut Tx<'_>,
    author: Participant,
    thread: ThreadId,
    (rows, images): (&ThreadRows, &[ImageRow]),
    (from, machine): (ProjectId, Option<String>),
    said: &str,
    message: Option<String>,
) -> Result<ThreadRows, Error> {
    if let Some(came) = already(tx.sql(), thread, rows, message.as_deref())? {
        return Ok(came);
    }
    rows.insert(tx.sql())?;
    wrote::landed(tx.sql(), thread)?;
    store::forget_left(tx.sql(), thread)?;
    // Its messages are found here now, and no more there (ADR 0098,
    // decision 17).
    search::index_thread(tx.sql(), thread)?;
    rows::keep_images(tx.sql(), images)?;
    let arrived = Fact::ThreadArrived {
        thread,
        from,
        machine,
    };
    emit(tx, author, thread, &arrived)?;
    if let Some(text) = message {
        let agent = store::agent_of(tx.sql(), thread)?.ok_or_else(Refusal::internal)?;
        let words = effects::Message {
            text,
            images: Vec::new(),
        };
        let held = queue::Goes::Held;
        queue::post(
            tx,
            author,
            (thread, agent),
            words,
            held,
            None,
            Default::default(),
        )?;
    }
    notices::post(tx, author, thread, said)?;
    ThreadRows::read(tx.sql(), thread)?.ok_or_else(|| Refusal::internal().into())
}

/// Takes `thread` out of this Project for `to`, if it is still as `rows`,
/// what was copied there, has it, and still at rest: what other Threads
/// do for it is no row of its own, and what its Person saw of it
/// meanwhile is let go. Those that wait on it are told by who moves it
/// (`waits::tasks_gone`), in the same change: not for the copy of a move
/// that failed, taken back out, since that Task never came.
fn leave(
    tx: &mut Tx<'_>,
    author: Participant,
    thread: ThreadId,
    rows: ThreadRows,
    (to, machine): (ProjectId, Option<String>),
) -> Result<(), Error> {
    // But for what its Person saw of it: a window that shows it marks
    // its latest turn seen while it is carried, as the turn a move
    // waited for ends, and that is no reason for it to stay. It arrives
    // as it was packed, to be seen there.
    if ThreadRows::read(tx.sql(), thread)?.map(ThreadRows::unseen) != Some(rows.unseen()) {
        return Err(changed().into());
    }
    check_move(tx.sql(), thread)?;
    store::forget_thread(tx.sql(), thread, tx.now())?;
    store::keep_left(tx.sql(), thread, (to, machine.as_deref()), tx.now())?;
    let left = Fact::ThreadLeft {
        thread,
        to,
        machine,
    };
    emit(tx, author, thread, &left)
}

/// Who wrote in each of the `members` stays known here as they leave; not as
/// the copy of a move that failed is taken back, which was never here to
/// stay. The move is refused if one wrote in one of them or up its chain who
/// is not among those kept `there`: moved again, it goes as it is.
pub(crate) fn writers_leave(
    sql: &Connection,
    members: &[ThreadId],
    there: &[(ThreadId, Wrote)],
) -> Result<(), Error> {
    if !wrote::all_went(sql, there)? {
        return Err(changed().into());
    }
    for member in members {
        wrote::keep_writers(sql, *member)?;
    }
    Ok(())
}

/// Who wrote in each of the `members` as `project`, where their copies
/// landed, has it. Nothing where that is `across`, on another machine, which
/// keeps none of it: there a Task is wholly its bringer's (ADR 0116,
/// decision 5).
pub(crate) async fn wrote_there(
    call: &Call,
    project: ProjectId,
    across: bool,
    members: &[ThreadId],
) -> Result<Vec<(ThreadId, Wrote)>, Refusal> {
    if across {
        return Ok(Vec::new());
    }
    let there = call.other(project).await?;
    let members = members.to_owned();
    Ok(there.read(move |sql| wrote::of_each(sql, &members)).await?)
}

/// A move refused, as the Task is not as it was read to go.
fn changed() -> Refusal {
    Refusal::conflict("The Task changed as it moved, and stays here: move it again.")
}

/// Takes the copy of `thread` back out of `there`, as it stayed `here`:
/// only while it is still here, so the copy is never the one left, and
/// while the copy is as it `arrived`, so nothing done with it there since
/// is lost. Whether it is there no more.
async fn take_back(
    here: &ModuleProject,
    there: &ModuleProject,
    author: Participant,
    thread: ThreadId,
    arrived: Vec<(ThreadId, ThreadRows)>,
) -> bool {
    let home = here.id();
    let originals: Vec<_> = arrived.iter().map(|(member, _)| *member).collect();
    let stayed = here.read(move |sql| {
        for member in originals {
            if store::thread(sql, member)?.is_none() {
                return Ok(false);
            }
        }
        Ok(true)
    });
    if !matches!(stayed.await, Ok(true)) {
        tracing::warn!("a Task whose move failed is not where it was, so its copy stays");
        return false;
    }
    let taken = there
        .write(move |tx| leave_together(tx, author, thread, arrived, (home, None)))
        .await;
    if taken.is_err() {
        tracing::warn!(%thread, "a Task that did not move is in both Projects");
    }
    taken.is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(path: PathBuf, text: &str) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    #[test]
    fn a_threads_files_go_whole_to_the_other_projects_data_and_what_is_gone_is_passed_over() {
        let (here, there) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let (image, page, gone) = (ImageId::new(), VisualId::new(), ImageId::new());
        write(Images::of(here.path()).path(image), "png");
        write(Visuals::of(here.path()).path(page), "<p>Hi</p>");
        let sessions = claude_sessions(here.path());
        write(sessions.join("s1.jsonl"), "{}");
        write(sessions.join("s1/agent-1.jsonl"), "{}");
        write(sessions.join("keys/-code-work/s1"), "");
        write(sessions.join("other.jsonl"), "{}");
        let files = Files {
            images: vec![image, gone],
            visuals: vec![page],
            sessions: vec!["s1".to_owned(), "../other".to_owned()],
            kept: Vec::new(),
            journal: None,
        };
        copy_files(here.path(), there.path(), &files).unwrap();

        let read = |path: PathBuf| std::fs::read_to_string(path).unwrap();
        assert_eq!(read(Images::of(there.path()).path(image)), "png");
        assert_eq!(read(Visuals::of(there.path()).path(page)), "<p>Hi</p>");
        let moved = claude_sessions(there.path());
        assert_eq!(read(moved.join("s1.jsonl")), "{}");
        assert_eq!(read(moved.join("s1/agent-1.jsonl")), "{}");
        assert!(moved.join("keys/-code-work/s1").is_file());
        assert!(
            !moved.join("other.jsonl").exists(),
            "no path out of its folder"
        );
        assert!(!Images::of(there.path()).path(gone).exists());
        assert!(
            Images::of(here.path()).path(image).is_file(),
            "the old Project's sweep lets go of its own"
        );
        // Copied again, as a move tried again copies, it is the same.
        copy_files(here.path(), there.path(), &files).unwrap();
        assert_eq!(read(moved.join("s1.jsonl")), "{}");
        // A session that went on there, as its source's that a fork names,
        // keeps what it said since; one that went another way refuses.
        write(moved.join("s1.jsonl"), "{}\n{\"more\":1}");
        copy_files(here.path(), there.path(), &files).unwrap();
        assert_eq!(read(moved.join("s1.jsonl")), "{}\n{\"more\":1}");
        write(moved.join("s1.jsonl"), "[]");
        let refused = copy_files(here.path(), there.path(), &files).unwrap_err();
        let refused = Refusal::from(refusal(apart(refused)));
        assert_eq!(refused.code, banda_kernel::Code::Conflict, "{refused:?}");
        // While a Thread there has the session, it stays so, and nothing
        // else of the Thread's comes.
        let comes = |files: &Files, had: &[&str]| {
            let had = had.iter().map(|&session| session.to_owned()).collect();
            copy_all(here.path(), there.path(), files, None, &had)
        };
        write(sessions.join("s0.jsonl"), "{}");
        let mut both = files.clone();
        both.sessions.insert(0, "s0".to_owned());
        let refused = Refusal::from(refusal(comes(&both, &["s1"]).unwrap_err()));
        assert_eq!(refused.code, banda_kernel::Code::Conflict, "{refused:?}");
        assert_eq!(read(moved.join("s1.jsonl")), "[]");
        assert!(!moved.join("s0.jsonl").exists());
        // It is back where it was when another file refuses the move, its
        // sub-agents' too.
        write(moved.join("s1/agent-1.jsonl"), "[]");
        write(Images::of(there.path()).path(image), "another");
        comes(&files, &[]).unwrap_err();
        assert_eq!(read(moved.join("s1.jsonl")), "[]");
        assert_eq!(read(moved.join("s1/agent-1.jsonl")), "[]");
        write(Images::of(there.path()).path(image), "png");
        std::fs::remove_dir_all(moves(there.path())).unwrap();
        // Left by the Thread that comes back, it makes room, and is kept
        // to the sweep.
        comes(&files, &[]).unwrap();
        assert_eq!(read(moved.join("s1.jsonl")), "{}");
        assert_eq!(read(moved.join("s1/agent-1.jsonl")), "{}");
        let kept = std::fs::read_dir(moves(there.path())).unwrap();
        let kept: Vec<_> = kept.map(|one| one.unwrap().path()).collect();
        assert_eq!(kept.len(), 1, "{kept:?}");
        assert_eq!(read(kept[0].join("s1.jsonl")), "[]");
        assert_eq!(read(kept[0].join("s1/agent-1.jsonl")), "[]");
        // One that only went on from the copy that comes stays, and where
        // only its sub-agents' went another way, only they go.
        write(moved.join("s1.jsonl"), "{}\n{\"more\":1}");
        write(moved.join("s1/agent-1.jsonl"), "[]");
        comes(&files, &[]).unwrap();
        assert_eq!(read(moved.join("s1.jsonl")), "{}\n{\"more\":1}");
        assert_eq!(read(moved.join("s1/agent-1.jsonl")), "{}");
        // All stays where the transcript did not come, whatever its
        // sub-agents' say.
        std::fs::remove_file(sessions.join("s1.jsonl")).unwrap();
        write(moved.join("s1/agent-1.jsonl"), "[]");
        comes(&files, &[]).unwrap_err();
        assert_eq!(read(moved.join("s1.jsonl")), "{}\n{\"more\":1}");
        assert_eq!(read(moved.join("s1/agent-1.jsonl")), "[]");
    }

    /// A move cut short is made again, as an unpack of the same artefact.
    /// What was there is not known to have gone on, so it is kept, and so
    /// is the part that came: nothing of them goes where the sweep comes.
    #[test]
    fn an_arcs_memory_copied_again_after_a_cut_comes_whole_and_loses_nothing() {
        let (here, there) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let arc = ThreadId::new();
        let folder = |data: &Path| memory::hole(data).unwrap().join(arc.to_string());
        write(folder(here.path()).join("MEMORY.md"), "now");
        write(folder(there.path()).join("MEMORY.md"), "an earlier stay");
        let files = Files {
            images: Vec::new(),
            visuals: Vec::new(),
            sessions: Vec::new(),
            kept: Vec::new(),
            journal: None,
        };
        copy_all(here.path(), there.path(), &files, None, &HashSet::new()).unwrap();
        let index = || std::fs::read_to_string(folder(there.path()).join("MEMORY.md")).unwrap();
        assert_eq!(index(), "an earlier stay", "a plain Task's move");

        copy_all(
            here.path(),
            there.path(),
            &files,
            Some(arc),
            &HashSet::new(),
        )
        .unwrap();
        // Cut: a part of it came.
        std::fs::write(folder(there.path()).join("MEMORY.md"), "n").unwrap();
        copy_all(
            here.path(),
            there.path(),
            &files,
            Some(arc),
            &HashSet::new(),
        )
        .unwrap();
        assert_eq!(index(), "now");
        assert!(!moves(there.path()).exists());
        // Again, with nothing written there since: that one went on.
        copy_all(
            here.path(),
            there.path(),
            &files,
            Some(arc),
            &HashSet::new(),
        )
        .unwrap();
        assert_eq!(index(), "now");
        let kept = memory::earlier(there.path(), arc);
        let kept = kept
            .iter()
            .map(|path| std::fs::read_to_string(path.join("MEMORY.md")).unwrap());
        assert_eq!(kept.collect::<Vec<_>>(), ["an earlier stay", "n"]);
    }
}
