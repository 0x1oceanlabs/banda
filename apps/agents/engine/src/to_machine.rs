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
//! Only a Person packs, carries, unpacks, leaves and gives back: the
//! artefact holds the whole conversation, and takes it across the wall
//! between Projects and machines.
//!
//! The archive holds the group in `thread.json` and its files under
//! `data/`. The sender keeps the original rows until departure. The
//! receiver stages the files until they land. Both folders go as the
//! move ends. [`pieces::sweep`] takes leftovers after a day.

mod protocol;

use crate::acp::Evidence;
use crate::effects::Arrived;
use crate::handoff;
use crate::images::blocking;
use crate::kept;
use crate::live::{Hold, Live};
use crate::memory;
use crate::model::{Item, Moved, ThreadId};
use crate::moving::came;
use crate::moving::rows::{Came, ImageRow, ThreadRows};
use crate::notices::NOTICE;
use crate::rules::to_project::{may_go_to, notice, notice_across};
use crate::starters::wrote;
use crate::store;
use crate::to_project::{self, Files, Leaving, hold};
use banda_harnesses::{Harness, Harnesses, claude_sessions};
use banda_kernel::{Call, Code, Error, ModuleProject, Participant, ProjectId, Refusal, Tx};
use banda_system::host::pieces;
pub(crate) use protocol::moves;
use protocol::{
    CARRIED, Part, Ran, artefact, machine, named, no_move, packed_file, part, ran, staging,
};
pub use protocol::{
    Keeps, Leave, MovedOn, OneMove, Packed, Piece, PieceAsk, TakePiece, Unpack, Unpacked, packed,
    take_piece,
};
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Component, Path, PathBuf};
use uuid::Uuid;

/// Where an artefact holds a session's journal, beneath its `data`.
const JOURNALS: &str = "journals";

/// The session and account the Thread actually ran on. Its Person may
/// already have selected another account for the next turn.
fn evidence_of(rows: &ThreadRows) -> Option<Evidence> {
    serde_json::from_str(rows.own("evidence")?).ok()
}

/// A Thread as its artefact carries it.
#[derive(Serialize, Deserialize)]
struct Carried {
    /// The version of the facts' payloads there, and the tables and
    /// columns a Thread's rows are in: only an engine that keeps a Thread
    /// the same way takes it.
    version: u32,
    shape: Vec<(String, Vec<String>)>,
    from: From,
    /// The Task first, followed by its side chats in the store's order.
    tabs: Vec<Tab>,
}

/// One Thread as it was packed. Its rows here are never changed: the
/// departure compares them with the source again before removing it.
#[derive(Serialize, Deserialize)]
struct Tab {
    thread: ThreadId,
    rows: ThreadRows,
    fresh: bool,
    images: Vec<ImageRow>,
    files: Files,
    earlier: Option<String>,
    /// The account it ran on there.
    ran: Option<Ran>,
    /// Where to read the journal here. Only its path relative to the
    /// receiving Harness's home goes into the artefact, in `files`.
    #[serde(skip)]
    journal: Option<PathBuf>,
}

impl Carried {
    /// Gather each member's files beside the rows. If a journal could
    /// not be staged, the receiver must hand off the history instead.
    fn stage(&mut self, data: &Path, into: &Path) -> io::Result<()> {
        for tab in &mut self.tabs {
            let arc = to_project::arc(tab.thread, &tab.rows);
            to_project::copy_all(data, into, &tab.files, arc, &HashSet::new())?;
            // A missing journal is handed over as history instead (ADR 0150).
            if let (Some(file), Some(at)) = (&tab.journal, &tab.files.journal) {
                let to = into.join(JOURNALS).join(at);
                let made = to.parent().map_or(Ok(()), fs::create_dir_all);
                if let Err(error) = made.and_then(|()| fs::copy(file, &to)) {
                    tracing::warn!(%error, "a session's journal does not go with its Task");
                    let _ = fs::remove_file(&to);
                    tab.files.journal = None;
                }
            }
        }
        Ok(())
    }

    /// Check the group before a file is copied or an account is touched.
    /// No duplicate, nested chat or tab of another Task may be in it.
    fn members(&self) -> Result<Vec<ThreadId>, Refusal> {
        let wrong = || Refusal::conflict("The Task did not come whole: carry it again.");
        let task = self.tabs.first().ok_or_else(wrong)?.thread;
        let mut seen = HashSet::new();
        let mut ids = Vec::new();
        for tab in &self.tabs {
            let parent = (tab.thread != task).then_some(task);
            if !seen.insert(tab.thread) || !tab.rows.belongs_to(tab.thread, parent, &self.shape) {
                return Err(wrong());
            }
            ids.push(tab.thread);
        }
        Ok(ids)
    }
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
    crate::leaving::land(harnesses, here, thread, None).await?;
    let (members, shape) = here
        .read(move |sql| {
            Ok((
                to_project::group(sql, thread, true)?,
                ThreadRows::shape(sql)?,
            ))
        })
        .await?;
    let ids = members.iter().skip(1).map(|(id, _)| id);
    let _sides = hold(live, ids).map_err(Hold::refused)?;
    let mut tabs = Vec::new();
    for (member, leaving) in members {
        tabs.push(packing(harnesses, here.data(), member, leaving).await);
    }
    let task = &tabs[0];
    let rows = &task.rows;
    let ran = task.ran.clone();
    let agent = rows.own("agent").map(str::to_owned);
    let side_agents = tabs
        .iter()
        .skip(1)
        .filter_map(|tab| tab.rows.own("agent").map(str::to_owned))
        .collect();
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
    let mut carried = Carried {
        version: CARRIED,
        shape,
        from: From {
            project: here.id(),
            name: here.name(),
            folder: folder.display().to_string(),
            data: here.data().display().to_string(),
        },
        tabs,
    };
    let (data, id) = (here.data().to_owned(), Uuid::new_v4());
    let (size, sha256) = blocking(move || write(&data, id, &mut carried))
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
        side_agents,
    })
}

/// The files and account of one member. An unopened side chat still names
/// its Task's session. Only the Thread that owns a session packs its journal.
async fn packing(harnesses: &Harnesses, data: &Path, thread: ThreadId, leaving: Leaving) -> Tab {
    let Leaving {
        rows,
        fresh,
        images,
        mut files,
        earlier,
    } = leaving;
    let on = rows.own("harness").filter(|id| !id.is_empty());
    let ran = on.map(|id| ran(harnesses, id));
    files.kept = rows.kept_in(&kept::folder(data));
    let evidence = evidence_of(&rows);
    let owner = evidence.as_ref().and_then(|e| harnesses.find(e.harness()));
    // Only the sender knows whether two of its accounts share sessions.
    let fresh = fresh
        || evidence.as_ref().is_some_and(|e| {
            on != Some(e.harness())
                && !owner
                    .as_ref()
                    .zip(ran.as_ref())
                    .is_some_and(|(old, new)| old.sessions() == new.sessions)
        });
    let own = evidence.filter(|e| !fresh && !e.forks());
    // Of an account that is gone, from where `leaving::land` took it.
    let journal = match (owner.or_else(|| harnesses.keeps_journals()), own) {
        (Some(entry), Some(e)) => entry.journal(e.session()).await.unwrap_or_else(|error| {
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
    Tab {
        thread,
        rows,
        fresh,
        images,
        files,
        earlier,
        ran,
        journal: journal.map(|(file, _)| file),
    }
}

/// What all the tabs of one move have in common.
struct Landing<'a> {
    here: &'a ModuleProject,
    harnesses: &'a Harnesses,
    author: Participant,
    from: &'a From,
    copied: &'a Path,
    members: &'a [ThreadId],
    copy: Option<&'a str>,
    elsewhere: bool,
    from_machine: Option<&'a str>,
    on: Option<&'a str>,
    /// A retry reads the first landing's sessions and installs nothing.
    retry: bool,
    /// Account and session of each journal received so far. The Task
    /// lands first, so a tab that will fork it knows if it got here.
    landed: Sessions,
}

type Sessions = HashMap<String, HashSet<String>>;

/// A fresh landing needs an empty place for every member. A retry
/// leaves the entire group and all its files alone. Its session choices
/// are the ones made on the first landing, including any failed import.
fn previous(
    sql: &Connection,
    id: Uuid,
    members: &[ThreadId],
    copy: Option<&str>,
) -> Result<Option<Sessions>, Error> {
    came::may_land(sql, id)?;
    let task = members[0];
    let sides = &members[1..];
    if store::thread(sql, task)?.is_some() {
        to_project::same_sides(sql, task, sides.iter().copied())?;
        let mut landed = Sessions::new();
        for &member in members {
            if let Some(e) = store::evidence::<Evidence>(sql, member)? {
                landed
                    .entry(e.harness().to_owned())
                    .or_default()
                    .insert(e.session().to_owned());
            }
        }
        return Ok(Some(landed));
    }
    to_project::same_sides(sql, task, std::iter::empty())?;
    for &side in sides {
        if store::thread(sql, side)?.is_some() {
            return Err(Refusal::conflict("A side chat is in this Project already.").into());
        }
    }
    if let Some(name) = copy
        && store::threads_in_copy(sql, name)? > 0
    {
        return Err(Refusal::conflict(
            "Another Task works in that Copy here: the Task that comes gets one of its own.",
        )
        .into());
    }
    Ok(None)
}

/// One tab as it will be written, after the whole group checks out.
struct Ready {
    thread: ThreadId,
    rows: ThreadRows,
    files: Files,
    images: Vec<ImageRow>,
    pending: Option<Pending>,
}

impl Landing<'_> {
    async fn prepare(
        &mut self,
        tab: Tab,
        account: Option<Harness>,
        words: bool,
    ) -> Result<Ready, Refusal> {
        let Tab {
            thread,
            rows,
            files,
            mut images,
            earlier,
            fresh,
            ran,
            ..
        } = tab;
        let theirs = kept::folder(Path::new(&self.from.data));
        let ours = kept::folder(self.here.data());
        let mut rows = rows
            .kept_moved(&theirs, &ours, &files.kept)
            .with_own_or_none("copy", self.copy.map(str::to_owned));
        if let Some(earlier) = earlier {
            rows = rows.with_own("sessions", earlier);
        }
        if fresh {
            rows = rows.with_own_or_none("evidence", None);
        }
        let (rows, _) = rows.held_while_carried(words);
        let mut rows = rows.in_project(
            (self.from.project, &self.from.name),
            self.here.id(),
            self.members,
        );
        let mut pending = None;
        if self.elsewhere {
            rows = rows
                .persons_as(self.author)?
                .seen_from(self.from_machine, self.on, self.members)?
                .held_asked_again()
                .tasks_asked_before();
            images = images
                .into_iter()
                .map(|image| image.persons_as(self.author))
                .collect::<Result<_, _>>()?;
            if let (Some(ran), Some(entry)) = (ran, account) {
                (rows, pending) = self.receive(rows, &files, &ran, &entry, fresh).await;
            }
        }
        // A tab with no session starts exactly as a side chat without
        // fork support does. At its next prompt `effects::work` reads its
        // Task only through the original cutoff and its own ended turns.
        // A plain handoff here would know just the tab and miss the Task.
        if rows.own("side_of").is_some() && rows.own("evidence").is_none() {
            pending = None;
            rows = rows.with_own_or_none("arrival", None);
        }
        Ok(Ready {
            thread,
            rows,
            images,
            files,
            pending,
        })
    }

    async fn receive(
        &mut self,
        rows: ThreadRows,
        files: &Files,
        ran: &Ran,
        entry: &Harness,
        fresh: bool,
    ) -> (ThreadRows, Option<Pending>) {
        if !self.retry
            && let (Some(at), Some(e)) = (&files.journal, evidence_of(&rows))
        {
            let from = self.copied.join(JOURNALS).join(at);
            match entry.take_journal(Path::new(at), &from, e.session()).await {
                Ok(()) => {
                    self.landed
                        .entry(entry.id.clone())
                        .or_default()
                        .insert(e.session().to_owned());
                }
                Err(error) => {
                    tracing::warn!(%error, "a session's journal did not land: its history is handed");
                }
            }
        }
        let sessions = claude_sessions(self.copied);
        let carried = |session: &str| {
            self.landed
                .get(&entry.id)
                .is_some_and(|sessions| sessions.contains(session))
                || (banda_kernel::plain_name(session) == Some(session)
                    && sessions.join(format!("{session}.jsonl")).is_file())
        };
        settled(self.harnesses, rows, ran, &carried, entry, fresh)
    }
}

impl Ready {
    /// Writes one tab, or on a `retry` checks that it is here as it came.
    fn write(
        self,
        tx: &mut Tx<'_>,
        author: Participant,
        home: (ProjectId, Option<String>),
        said: &str,
        message: Option<String>,
        retry: bool,
    ) -> Result<ThreadId, Error> {
        let Self {
            thread,
            mut rows,
            images,
            pending,
            ..
        } = self;
        if retry {
            // Compare the handoff the next turn is still owed as well.
            if let Some(pending) = pending {
                let arrived = arrival(tx.sql(), thread, &rows, pending)?;
                rows = rows.with_own("arrival", store::json(&arrived)?);
            }
            to_project::already(tx.sql(), thread, &rows, message.as_deref())?
                .ok_or_else(|| Refusal::conflict("The Task left before the move was confirmed."))?;
            return Ok(thread);
        }
        let rows = to_project::arrive(tx, author, thread, (&rows, &images), home, said, message)?;
        if let Some(pending) = pending {
            let arrived = arrival(tx.sql(), thread, &rows, pending)?;
            store::set_arrival(tx.sql(), thread, Some(&arrived))?;
        }
        Ok(thread)
    }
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
/// here (ADR 0116, decision 5), on `entry`, this machine's choice of the
/// account. The same session continues if it came along. Otherwise
/// the next turn receives the Thread's history.
fn settled(
    harnesses: &Harnesses,
    mut rows: ThreadRows,
    ran: &Ran,
    carried: &dyn Fn(&str) -> bool,
    entry: &Harness,
    mut hand: bool,
) -> (ThreadRows, Option<Pending>) {
    if entry.id != ran.entry {
        rows = rows.with_own("harness", entry.id.clone());
    }
    let session = |evidence: &Value| {
        evidence
            .get("session")
            .and_then(Value::as_str)
            .map(str::to_owned)
    };
    let evidence = rows.own("evidence").map(serde_json::from_str::<Value>);
    if let Some(Ok(mut evidence)) = evidence {
        if session(&evidence).is_some_and(|id| carried(&id)) {
            // The sender checked the owner before packing this session.
            evidence["harness"] = entry.id.clone().into();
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
    let pending =
        (hand || entry.id != ran.entry || rows.own("arrival").is_some()).then(|| Pending {
            from: ran.entry.clone(),
            to: entry.id.clone(),
            hand: hand.then(|| ran.name.clone()),
        });
    (rows, pending)
}

/// What `pending` says a Thread's next turn starts with: its
/// history, when it is handed any, and its divider.
fn arrival(
    sql: &Connection,
    thread: ThreadId,
    rows: &ThreadRows,
    pending: Pending,
) -> Result<Arrived, Error> {
    // A switch before the first prompt changes the selected account,
    // but leaves the handoff addressed to the previous one.
    if pending.hand.is_none()
        && let Some(owed) = rows.own("arrival")
    {
        let mut owed: Arrived = serde_json::from_str(owed)?;
        if pending.from == pending.to && owed.divider.1 == pending.to {
            return Ok(owed);
        }
        // A session can travel again before a turn runs. The last reply
        // still belongs to the original account, including when a side
        // chat forks it here. A round trip needs no account divider.
        if !owed.shown && owed.divider.1 == pending.from && owed.divider.2 == Moved::Same {
            owed.divider.1 = pending.to;
            owed.shown = owed.divider.0 == owed.divider.1;
            return Ok(owed);
        }
        if owed.history.is_some() {
            return Ok(Arrived {
                shown: false,
                history: owed.history,
                divider: (pending.from, pending.to, owed.divider.2),
            });
        }
    }
    let items = match pending.hand {
        Some(_) => store::ended_items(sql, thread, None)?,
        None => Vec::new(),
    };
    let between = (pending.from, pending.to);
    Ok(handed(thread, between, pending.hand.as_deref(), &items))
}

/// What `thread`'s next turn starts with as it comes `from` one entry `to`
/// another, or to the same: the history in its `items`, where the one named
/// in `hand` had its session.
pub(crate) fn handed(
    thread: ThreadId,
    (from, to): (String, String),
    hand: Option<&str>,
    items: &[Item],
) -> Arrived {
    let history = hand.and_then(|name| handoff::handoff(thread, name, items));
    let how = match (hand, &history) {
        (None, _) => Moved::Same,
        (Some(_), history) => Moved::Handoff {
            handed: history
                .as_ref()
                .map(|h| h.handed.clone())
                .unwrap_or_default(),
        },
    };
    Arrived {
        shown: false,
        history: history.map(|h| h.text),
        divider: (from, to, how),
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
        message,
    } = ask;
    person_only(call)?;
    let message = crate::moving::words(call.participant(), message)?;
    let words = message.is_some();
    let here = call.project();
    may_go_to(here.scratch())?;
    // Where it works from now on: the Copy made for it, or the folder.
    let works_in = match &copy {
        Some(name) => here.in_copy(name)?.folder(),
        None => here.folder(),
    };
    let (author, id) = (call.participant(), named(&id)?);
    let (carried, copied) = receive(here.data(), id, sha256).await?;
    let ours = here.read(ThreadRows::shape).await?;
    if carried.version != CARRIED || carried.shape != ours {
        return Err(Refusal::conflict(
            "This machine keeps a Task another way than the one it comes from: update Banda \
             on both, then move the Task.",
        ));
    }
    let members = carried.members()?;
    let thread = members[0];
    let _held = hold(live, &members).map_err(Hold::refused)?;
    let Carried { from, tabs, .. } = carried;
    let (ids, name) = (members.clone(), copy.clone());
    let previous = here
        .read(move |sql| previous(sql, id, &ids, name.as_deref()))
        .await?;
    let retry = previous.is_some();
    // Its Person and accounts are this machine's with a move from
    // another machine. A retry or a move between two Projects here keeps
    // every tab's identity.
    let source = call.other(from.project).await;
    let elsewhere = from.project != here.id() && source.is_err();
    let whose = members.clone();
    let wrote = match source {
        Ok(source) => source.read(move |sql| wrote::of_each(sql, &whose)).await?,
        Err(_) => Vec::new(),
    };
    let (from_machine, on) = (machine(from_machine), machine(on));
    let mut landing = Landing {
        here,
        harnesses,
        author,
        from: &from,
        copied: &copied,
        members: &members,
        copy: copy.as_deref(),
        elsewhere,
        from_machine: from_machine.as_deref(),
        on: on.as_deref(),
        retry,
        landed: previous.unwrap_or_default(),
    };
    let matched = tabs
        .into_iter()
        .map(|tab| {
            tab.ran
                .as_ref()
                .filter(|_| elsewhere)
                .map(|ran| ran.account(harnesses, on.as_deref(), tab.thread == thread))
                .transpose()
                .map(|account| (tab, account))
        })
        .collect::<Result<Vec<_>, _>>()?;
    let mut arriving = Vec::new();
    for (tab, account) in matched {
        let note = words && tab.thread == thread;
        arriving.push(landing.prepare(tab, account, note).await?);
    }
    // A repeat may have diverged on either side. Never replace a
    // file there, even when the previous acknowledgement was lost.
    if !retry {
        let data = here.data().to_owned();
        let had = here.read(to_project::had).await?;
        arriving = blocking(move || {
            if copied.is_dir() {
                for tab in arriving.iter().rev() {
                    let arc = to_project::arc(tab.thread, &tab.rows);
                    to_project::copy_all(&copied, &data, &tab.files, arc, &had)?;
                }
            }
            Ok(arriving)
        })
        .await
        .map_err(to_project::refusal)?;
    }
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
    let whose = here.clone();
    call.command(move |tx| {
        let mut message = message;
        let mut arrived = Vec::new();
        for tab in arriving {
            // The move's words go to the Task alone.
            let note = if tab.thread == thread {
                message.take()
            } else {
                None
            };
            arrived.push(tab.write(tx, author, home.clone(), &said, note, retry)?);
        }
        wrote::came(tx.sql(), &wrote)?;
        to_project::same_sides(tx.sql(), thread, members.iter().skip(1).copied())?;
        let came = Came::Together {
            from: from.project,
            members: to_project::named(tx, &whose, arrived)?,
        };
        came::keep(tx, id, thread, Some(&came))
    })
    .await?;
    arrived(here.data(), id).await;
    Ok(Unpacked { thread, words })
}

/// Takes the Thread packed as move `id` out of this Project, for the
/// `project` it went to, if it is still as it was packed and at rest.
pub async fn leave(live: &Live, call: &Call, ask: Leave) -> Result<(), Refusal> {
    let Leave {
        id,
        project,
        machine: to,
        folder: went,
        words,
    } = ask;
    let (across, to) = (to.is_some(), (project, machine(to)));
    person_only(call)?;
    let here = call.project();
    let (author, id) = (call.participant(), named(&id)?);
    let carried = original(here.data(), id).await?;
    let members = carried.members()?;
    let thread = members[0];
    let copy = carried.tabs[0].rows.own("copy").map(str::to_owned);
    let _held = hold(live, &members).map_err(Hold::refused)?;
    let wrote = to_project::wrote_there(call, project, across, &members).await?;
    let originals: Vec<_> = carried
        .tabs
        .into_iter()
        .map(|tab| (tab.thread, tab.rows))
        .collect();
    // Its Copy went with it, all but ignored files: nothing is left
    // here to keep it for (ADR 0150, decision 3). But a fork works where
    // its source does: the Copy stays while one does.
    let gone = members.clone();
    let lone = call
        .command(move |tx| {
            to_project::writers_leave(tx.sql(), &gone, &wrote)?;
            crate::waits::tasks_gone(tx, author, &gone, "moved to another machine")?;
            crate::moving::left(tx, thread, project, id, false, words)?;
            to_project::leave_together(tx, author, thread, originals, to)?;
            unowned(tx.sql(), copy)
        })
        .await?;
    for member in members {
        live.forget_thread(here.id(), member).await;
    }
    if let (Some(name), Some(true)) = (lone, went)
        && let Err(refusal) = here.remove_copy(&name, true).await
    {
        tracing::warn!(%refusal, "the Copy a moved Task left stays");
    }
    left(here.data(), id).await;
    Ok(())
}

/// A fork made after packing or arrival may still be using the same Copy.
/// Only its last owner, on either machine, may take that folder away.
fn unowned(sql: &Connection, copy: Option<String>) -> Result<Option<String>, Error> {
    let Some(name) = copy else { return Ok(None) };
    if store::threads_in_copy(sql, &name)? > 0 {
        return Ok(None);
    }
    store::forget_copy(sql, &name)?;
    Ok(Some(name))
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

/// Takes the copy move `id` wrote here back out, as the Thread stayed
/// where it was: only while the copy is as it came, so nothing done with
/// it here since is lost. A copy that is gone leaves nothing to do, and one
/// that has not landed yet lands no more; one held meanwhile is asked for
/// again.
pub async fn give_back(live: &Live, call: &Call, OneMove { id }: OneMove) -> Result<(), Refusal> {
    person_only(call)?;
    let here = call.project();
    let (author, id) = (call.participant(), named(&id)?);
    let found = here
        .write(move |tx| {
            let Some(thread) = came::give_back(tx, id)? else {
                return Ok(None);
            };
            Ok(came::kept(tx.sql(), id)?.map(|came| (thread, came)))
        })
        .await?;
    let Some((thread, came)) = found else {
        return Ok(());
    };
    let (from, mut original, earlier) = match came {
        Came::Together { from, members } => (from, members, None),
        Came::Earlier { from, rows, words } => (from, vec![(thread, rows)], Some(words)),
    };
    let members: Vec<_> = original.iter().map(|(id, _)| *id).collect();
    let _held =
        hold(live, &members).map_err(|held| Refusal::new(Code::Busy, held.refused().message))?;
    let gone = members.clone();
    let given = call
        .command(move |tx| {
            // A later move replaces this landing, even if its rows match.
            if came::of(tx.sql(), id)? != Some(thread) {
                return Ok(None);
            }
            // Older landings kept their rows before the arrival notice
            // and any message. Reconstruct the checked copy first.
            if let Some(words) = earlier {
                let went_on = "The Task went on here since it came, so its copy stays.";
                original[0].1 = ThreadRows::read(tx.sql(), thread)?
                    .filter(|there| there.came_with(&original[0].1, words))
                    .ok_or_else(|| Refusal::conflict(went_on))?;
            }
            let copy = original[0].1.own("copy").map(str::to_owned);
            crate::waits::tasks_gone(tx, author, &gone, "left this Project")?;
            to_project::leave_together(tx, author, thread, original, (from, None))?;
            Ok(Some(unowned(tx.sql(), copy)?))
        })
        .await?;
    let Some(copy) = given else {
        return Ok(());
    };
    for member in members {
        live.forget_thread(here.id(), member).await;
    }
    // The Copy made for it here goes with it.
    if let Some(name) = copy
        && let Err(refusal) = here.remove_copy(&name, true).await
    {
        tracing::warn!(%refusal, "the Copy made for a Task that stayed where it was stays");
    }
    Ok(())
}

/// The folder `id` of its own beneath [`moves`], made.
pub(crate) fn made(data: &Path, id: Uuid) -> io::Result<PathBuf> {
    let folder = staging(data, id);
    fs::create_dir_all(&folder)?;
    Ok(folder)
}

/// Writes `carried` and its files as move `id`'s artefact beneath `data`,
/// and answers its size and SHA-256. Its files are copied through no link
/// into a folder of the move's own first, so the tar holds plain files
/// only.
fn write(data: &Path, id: Uuid, carried: &mut Carried) -> io::Result<(u64, String)> {
    pieces::sweep(&moves(data));
    let staged = staging(data, id);
    fs::create_dir_all(staged.join("data"))?;
    carried.stage(data, &staged.join("data"))?;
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

/// Verify the archive and give its contents to the receiving Project.
async fn receive(data: &Path, id: Uuid, sha256: String) -> Result<(Carried, PathBuf), Refusal> {
    let copied = staging(data, id).join("data");
    let data = data.to_owned();
    let opened = blocking(move || open_artefact(&data, id, &sha256)).await;
    let carried = opened.map_err(|error| match error.kind() {
        io::ErrorKind::NotFound => no_move(),
        io::ErrorKind::InvalidData => {
            Refusal::conflict("The Task did not come whole: carry it again.")
        }
        _ => to_project::refusal(error).into(),
    })?;
    Ok((carried, copied))
}

/// The sender's record of the group as packed, for the last comparison.
async fn original(data: &Path, id: Uuid) -> Result<Carried, Refusal> {
    let staged = staging(data, id);
    let said = staged.join("thread.json");
    blocking(move || {
        pieces::plain(&said)?;
        serde_json::from_slice(&fs::read(&said)?).map_err(io::Error::other)
    })
    .await
    .map_err(|_| no_move())
}

/// The transaction kept the group. Forget the incoming files.
async fn arrived(data: &Path, id: Uuid) {
    let staged = staging(data, id);
    let data = data.to_owned();
    let tidied = blocking(move || {
        fs::remove_dir_all(staged)?;
        fs::remove_file(part(&data, id))
    });
    if let Err(error) = tidied.await {
        tracing::warn!(%error, "what a move carried here could not be tidied");
    }
}

/// The source let go of the group. Its packed files can go too.
async fn left(data: &Path, id: Uuid) {
    let staged = staging(data, id);
    let path = artefact(data, id);
    let folder = packed_file(data, id, Part::Folder);
    let tidied = blocking(move || {
        // Its folder's work, where the Git App packed any.
        let _ = fs::remove_file(&folder);
        fs::remove_dir_all(&staged)?;
        fs::remove_file(&path)
    });
    if let Err(error) = tidied.await {
        tracing::warn!(%error, "a move's artefact could not be taken away");
    }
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
