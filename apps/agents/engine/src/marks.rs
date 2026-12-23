//! A Person's marks on a Thread, kept by its host (ADR 0096): the latest
//! turn they saw, their Later, their pin, and that the Task is archived.
//! Each window kept them in its own storage before, so a window on
//! another machine never knew them. Now every window and every Agent reads
//! them in the list. Only the Person marks what they saw; an Agent of a
//! trusted Project archives and pins as they do (ADR 0162), which the
//! kernel holds by the right `Manage`.
//!
//! Each Person keeps their own (#3425): `agents_views`, a row for each
//! Person and Task, and this file its one writer; `laters.rs` writes a
//! Later through it. Whose row a call writes is its Person's, an Agent's
//! the Person the Task acts for ([`whose`]). The archive is the Task's, shared
//! by everyone in it, or one Person's own, `hidden` in their row (#3425).

use crate::laters::SeeWokeAsk;
use crate::model::{Archived, Fact, Later, ThreadId, TurnId, Wake};
use crate::rules::archive::{closed, holds, latest, may_archive, may_close, may_pin};
use crate::rules::later::{asleep, may_end};
use crate::starters::{By, acts_for_each, whose};
use crate::{OneThread, emit, emit_in_project, laters, store};
use banda_kernel::{Call, CommandId, Error, Participant, PersonId, Refusal, Tx};
use rusqlite::types::ToSql;
use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use ts_rs::TS;

/// What `agents.read` is asked: the Thread, and the turn of it its Person
/// saw settled.
#[derive(Deserialize, TS, schemars::JsonSchema)]
#[ts(export_to = "agents/")]
pub struct ReadAsk {
    /// The Thread's ID, as `threads` lists it.
    pub thread: ThreadId,
    /// The turn they saw; without it, the Thread's latest that ended.
    #[serde(default)]
    #[ts(optional)]
    pub turn: Option<TurnId>,
}

/// What `agents.import_marks` is asked: the marks a window kept of this
/// Project's Threads before their host kept them, by ID only (ADR 0096,
/// decision 9). A field this host does not know is refused, so a newer
/// window's marks are never dropped unread (decision 8).
#[derive(Deserialize, TS, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
#[ts(export_to = "agents/")]
pub struct ImportMarks {
    /// The turn of each Thread the window saw last. Each moves the host's
    /// seen forward, never back.
    #[serde(default)]
    #[ts(as = "Option<BTreeMap<ThreadId, TurnId>>", optional)]
    pub seen: BTreeMap<ThreadId, TurnId>,
    /// The Threads the window showed archived. Each is archived from now.
    #[serde(default)]
    #[ts(as = "Option<Vec<ThreadId>>", optional)]
    pub archived: Vec<ThreadId>,
}

/// What `agents.import_marks` answers: how many marks moved.
#[derive(Clone, Debug, Serialize, Deserialize, TS)]
#[ts(export, export_to = "agents/")]
pub struct Imported {
    pub count: u32,
}

/// The most marks of each kind one move takes: as many as a window kept.
const MOST: usize = 10_000;

/// Who calls: the Participant its facts name, and whose marks it reads
/// and writes ([`By`]).
pub type Caller = (Participant, By);

/// Who calls ([`Caller`]).
pub fn caller(call: &Call) -> Caller {
    let by = By {
        person: call.person(),
        owner: crate::effects::banda(call.project()),
    };
    (call.participant(), by)
}

/// Only a Person marks what they saw. Keep these four commands together
/// with the check they share (ADR 0096, decision 5).
impl crate::Agents {
    pub(crate) async fn see_woke(&self, call: Call, ask: SeeWokeAsk) -> Result<(), Refusal> {
        let caller = person(&call)?;
        call.command(move |tx| laters::see_woke(tx, caller, ask))
            .await
    }

    pub(crate) async fn read(&self, call: Call, ask: ReadAsk) -> Result<(), Refusal> {
        let caller = person(&call)?;
        call.command(move |tx| read(tx, caller, ask)).await
    }

    pub(crate) async fn unread(
        &self,
        call: Call,
        OneThread { thread }: OneThread,
    ) -> Result<(), Refusal> {
        let caller = person(&call)?;
        call.command(move |tx| unread(tx, caller, thread)).await
    }

    pub(crate) async fn import_marks(
        &self,
        call: Call,
        ask: ImportMarks,
    ) -> Result<Imported, Refusal> {
        let caller = person(&call)?;
        call.command(move |tx| import(tx, caller, ask)).await
    }
}

/// Who calls, or the refusal of an Agent: only a Person marks what they
/// saw (ADR 0096, decision 5), checked before any write, as `switch`
/// checks.
fn person(call: &Call) -> Result<Caller, Refusal> {
    match call.participant().agent() {
        Some(_) => Err(Refusal::forbidden(
            "Only a Person marks what they saw of a Task.",
        )),
        None => Ok(caller(call)),
    }
}

/// Writes `column` of `person`'s marks of `thread`, a row made for them
/// where they had none: the one place a mark is written (#3425).
pub(crate) fn set(
    sql: &Connection,
    thread: ThreadId,
    person: PersonId,
    column: &str,
    value: impl ToSql,
) -> Result<(), Error> {
    sql.execute(
        &format!(
            "INSERT INTO agents_views (thread, person, {column}) VALUES (?1, ?2, ?3)
             ON CONFLICT (thread, person) DO UPDATE SET {column} = excluded.{column}"
        ),
        params![thread, person, value],
    )?;
    Ok(())
}

/// Keeps `later` as `person`'s Later of `thread`, in place of one they had.
pub(crate) fn set_later(
    sql: &Connection,
    thread: ThreadId,
    person: PersonId,
    later: &Later,
) -> Result<(), Error> {
    set(sql, thread, person, "later", store::json(later)?)
}

/// Moves the marks `agents_threads` kept for its one Person before
/// (#3425) to the row of the Person each Task acts for, else the machine's
/// `owner`, as the engine opens the Project, before anything else writes
/// one. The old columns are emptied, so the next open finds none. A mark
/// the row has stays where the old column has none: an older engine
/// opened since may have written them again.
pub fn moved_in(sql: &Connection, owner: PersonId) -> Result<(), Error> {
    let kept: Vec<ThreadId> = sql
        .prepare(&format!("SELECT id FROM agents_threads WHERE {KEPT}"))?
        .query_map([], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    if kept.is_empty() {
        return Ok(());
    }
    let persons = acts_for_each(sql, &kept)?;
    for thread in kept {
        let person = persons.get(&thread).copied().flatten().unwrap_or(owner);
        sql.execute(
            "INSERT INTO agents_views (thread, person, seen, later, cleared_at, pinned)
             SELECT id, ?2, seen, later, cleared_at, pinned FROM agents_threads WHERE id = ?1
             ON CONFLICT (thread, person) DO UPDATE SET
               seen = COALESCE(excluded.seen, seen),
               later = COALESCE(excluded.later, later),
               cleared_at = COALESCE(excluded.cleared_at, cleared_at),
               pinned = COALESCE(excluded.pinned, pinned)",
            params![thread, person],
        )?;
    }
    sql.execute(
        &format!(
            "UPDATE agents_threads SET seen = NULL, later = NULL, cleared_at = NULL,
             pinned = NULL WHERE {KEPT}"
        ),
        [],
    )?;
    Ok(())
}

/// Joins the marks under each other ID of the owner's
/// (`starters::names`) to theirs, and says whether any were. What they saw
/// is the later turn, but one they made unread here stays so. Whether it
/// sleeps or is archived is as they left it by the ID they did something
/// with the Task by last, whole, so no Later of before stands beside an
/// archive. An Agent's Later, woken or not, is nothing they did: it stays
/// only where they did nothing. A pin by any stays, but for an archive of after them all.
pub(crate) fn joined(sql: &Connection) -> Result<bool, Error> {
    let any = "SELECT EXISTS (SELECT 1 FROM agents_views
         WHERE person IN (SELECT person FROM agents_owner_names))";
    if !sql.query_row(any, [], |row| row.get(0))? {
        return Ok(false);
    }
    // Each Task with a mark to join has a row for each of their IDs first,
    // so what they wrote counts with no mark.
    sql.execute(
        "INSERT OR IGNORE INTO agents_views (thread, person)
         SELECT v.thread, ids.id
         FROM agents_views v JOIN agents_owner_names n ON n.person = v.person,
           (SELECT person AS id FROM agents_owner_names
            UNION SELECT owner FROM agents_owner_names) ids",
        [],
    )?;
    let later_of = store::later_of("agents_views.seen", "excluded.seen");
    // An upsert, no `UPDATE FROM`: two other IDs are joined one by one.
    sql.execute(
        &format!(
            "INSERT INTO agents_views (thread, person, seen)
             SELECT v.thread, n.owner, v.seen
             FROM agents_views v JOIN agents_owner_names n ON n.person = v.person
             WHERE true
             ON CONFLICT (thread, person) DO UPDATE SET
               seen = iif(seen IS NULL AND cleared_at IS NOT NULL, NULL, {later_of})"
        ),
        [],
    )?;
    // The rows of a Task under each of their IDs, and when they last put it
    // off, archived it, took that back, wrote in it or answered it by one.
    // That it was woken is left out: a Later keeps no name of who woke it.
    // Nor does an archive, or its end, of who made it: an Agent's for them
    // counts as theirs.
    const THEIRS: &str = "FROM agents_views v WHERE v.thread = mine.thread
        AND (v.person = mine.person OR v.person IN (SELECT person FROM agents_owner_names))";
    const LAST: &str = "max(coalesce(v.cleared_at, 0),
        iif(json_extract(v.later, '$.by.kind') = 'person', json_extract(v.later, '$.at'), 0),
        coalesce(json_extract(v.hidden, '$.at'), 0),
        coalesce((SELECT max(at) FROM agents_items wrote WHERE wrote.thread = v.thread
            AND wrote.author = json_object('kind', 'person', 'id', v.person)
            AND json_extract(wrote.body, '$.kind') = 'message'), 0),
        coalesce((SELECT max(coalesce(json_extract(body, '$.answered_at'), at))
          FROM agents_items answered
          WHERE answered.thread = v.thread AND json_extract(answered.body, '$.answered_by') =
            json_object('kind', 'person', 'id', v.person)), 0))";
    const JOINS: &str = "mine.person IN (SELECT owner FROM agents_owner_names)
        AND mine.thread IN (SELECT thread FROM agents_views
          WHERE person IN (SELECT person FROM agents_owner_names))";
    sql.execute(
        &format!(
            "UPDATE agents_views AS mine SET
               (later, hidden) = (SELECT v.later,
                   iif(json_extract(v.hidden, '$.at') < (SELECT max(v.pinned) {THEIRS}),
                     NULL, v.hidden)
                 {THEIRS}
                 ORDER BY {LAST} DESC, json_extract(v.later, '$.at') DESC,
                   v.person = mine.person DESC LIMIT 1),
               pinned = coalesce(pinned, (SELECT max(v.pinned) {THEIRS})),
               cleared_at = (SELECT max(v.cleared_at) {THEIRS})
             WHERE {JOINS}"
        ),
        [],
    )?;
    sql.execute(
        &format!(
            "UPDATE agents_views AS mine SET pinned = NULL
             WHERE hidden IS NOT NULL AND {JOINS}"
        ),
        [],
    )?;
    sql.execute(
        "DELETE FROM agents_views WHERE person IN (SELECT person FROM agents_owner_names)",
        [],
    )?;
    Ok(true)
}

/// The Laters the old columns keep still, as their Project is restored
/// before [`moved_in`]: at rest, as [`crate::laters::rests`] makes one, each
/// goes on with no failed turn, and one until its turn ends is over.
pub(crate) fn rest_unmoved(sql: &Connection) -> Result<(), Error> {
    sql.execute(
        "UPDATE agents_threads SET later =
           iif(json_extract(later, '$.until') IS NULL
                 AND NOT coalesce(json_extract(later, '$.someday'), 0),
               NULL, json_remove(later, '$.resume'))
         WHERE later IS NOT NULL",
        [],
    )?;
    Ok(())
}

/// A Task whose old columns keep a mark ([`moved_in`]).
const KEPT: &str =
    "seen IS NOT NULL OR later IS NOT NULL OR cleared_at IS NOT NULL OR pinned IS NOT NULL";

/// A seen that named a turn `thread` no longer has, as a rewind took it
/// out, names none (ADR 0096, decision 2), whoever's it is.
pub fn rewound(thread: ThreadId, sql: &Connection) -> Result<(), Error> {
    sql.execute(
        "UPDATE agents_views SET seen = NULL WHERE thread = ?1 AND seen IS NOT NULL
           AND seen NOT IN (SELECT id FROM agents_turns WHERE thread = ?1)",
        params![thread],
    )?;
    Ok(())
}

/// Marks `turn` of `thread` as the latest `by`'s Person saw, or without one,
/// the Thread's latest that ended. Seen moves forward only: a turn of
/// another Thread, one that has not ended, or one older than the mark
/// changes nothing, and the mark it holds writes nothing (ADR 0096,
/// decision 2).
fn read(
    tx: &mut Tx<'_>,
    (author, by): Caller,
    ReadAsk { thread, turn }: ReadAsk,
) -> Result<(), Error> {
    store::thread(tx.sql(), thread)?.ok_or_else(no_thread)?;
    let person = whose(tx.sql(), by, thread)?;
    let turn = match turn {
        Some(turn) => Some(turn),
        None => store::latest_ended(tx.sql(), thread)?,
    };
    let Some(turn) = turn else { return Ok(()) };
    if !forward(tx.sql(), thread, person, turn)? {
        return Ok(());
    }
    set(tx.sql(), thread, person, "seen", turn)?;
    let person = Some(person);
    emit(
        tx,
        author,
        thread,
        &Fact::ThreadSeen {
            thread,
            turn,
            person,
        },
    )
}

/// Takes back what `by`'s Person saw of `thread`, so its latest turn calls
/// them again. One with nothing seen stays as it is, and nothing is
/// written.
fn unread(tx: &mut Tx<'_>, (author, by): Caller, thread: ThreadId) -> Result<(), Error> {
    store::thread(tx.sql(), thread)?.ok_or_else(no_thread)?;
    let person = whose(tx.sql(), by, thread)?;
    // Unread already, and by hand: nothing moves. One unread with no mark
    // of theirs, as a Task they never wrote in reads (`rings.rs`), is
    // marked so it stays unread.
    let unseen = store::seen(tx.sql(), thread, person)?.is_none();
    if unseen && store::cleared(tx.sql(), thread, Some(person))? {
        return Ok(());
    }
    set(tx.sql(), thread, person, "seen", None::<TurnId>)?;
    set(tx.sql(), thread, person, "cleared_at", tx.now())?;
    let person = Some(person);
    emit(tx, author, thread, &Fact::ThreadUnseen { thread, person })
}

/// Whether `person`'s seen of `thread` moves to `turn`: one of its turns
/// that ended, later than the one seen names, if that one is there still.
fn forward(
    sql: &Connection,
    thread: ThreadId,
    person: PersonId,
    turn: TurnId,
) -> Result<bool, Error> {
    let Some(to) = store::ended_turn(sql, thread, turn)? else {
        return Ok(false);
    };
    let from = match store::seen(sql, thread, person)? {
        Some(seen) => store::ended_turn(sql, thread, seen)?,
        None => None,
    };
    Ok(from.is_none_or(|from| to > from))
}

/// What `agents.archive` and `agents.unarchive` are asked: the Thread,
/// and whether for the Person who asks alone (#3425).
#[derive(Deserialize, TS, schemars::JsonSchema)]
#[ts(export_to = "agents/")]
pub struct ArchiveAsk {
    /// The Task's ID, as `tasks` lists it.
    #[serde(rename = "task", alias = "thread")]
    #[ts(rename = "thread")]
    pub thread: ThreadId,
    /// Out of their own list only, an Agent's Person's that its Task acts
    /// for: the others in it keep it, and an Arc still hears of it.
    /// Without it, for everyone in it; brought back so, it is back from
    /// their own too.
    #[serde(default)]
    #[ts(optional, as = "Option<bool>")]
    pub mine: bool,
    /// Closed for everyone, by the caller's Person (#3425): nothing new
    /// takes it out of Archive, a message into it is refused, and only
    /// `agents.unarchive` reopens it. Not with `mine`.
    #[serde(default)]
    #[ts(optional, as = "Option<bool>")]
    pub close: bool,
    /// On `agents.unarchive`, take back just the Close this command
    /// made. Refused if it no longer holds or never did (#5081).
    #[serde(default, deserialize_with = "banda_kernel::present")]
    #[schemars(with = "CommandId")]
    #[ts(optional)]
    pub undo_close: Option<CommandId>,
    /// On `agents.unarchive`, require an ordinary archive of the Task.
    /// A delayed Unarchive must never reopen a later Close (#5081).
    #[serde(default)]
    #[ts(optional, as = "Option<bool>")]
    pub only_plain: bool,
}

/// Archives `thread` for everyone in it, now, or with `mine` for the
/// caller's Person alone, and wakes each Later of it that sleeps that the
/// archive puts away (ADR 0074, decision 4). A Thread at work, one that
/// asks, or the Person's main Arc (ADR 0187), is refused. One archived
/// already, with nothing new since, writes nothing. Archived, it loses
/// the pins it puts away, as what is put away is not kept at hand
/// (#3205). An Agent the kernel let through archives any Task but one a
/// Person put off as only they end it ([`may_end`]). With `close`, it is
/// closed for everyone by the caller's Person (#3425); one closed already
/// writes nothing; one only one Person wrote in (not `shared`) is
/// refused, as it has no one else to close it for.
pub fn archive(
    tx: &mut Tx<'_>,
    (author, by): Caller,
    ArchiveAsk {
        thread,
        mine,
        close,
        undo_close,
        only_plain,
    }: ArchiveAsk,
    shared: bool,
    command: CommandId,
) -> Result<(), Error> {
    if undo_close.is_some() || only_plain {
        let why = "Only agents.unarchive takes `undo_close` or `only_plain`.";
        return Err(Refusal::invalid(why).into());
    }
    if mine && close {
        let both = "A Task is closed for everyone: close it without `mine`.";
        return Err(Refusal::invalid(both).into());
    }
    let summary = store::thread(tx.sql(), thread)?.ok_or_else(no_thread)?;
    let changed = summary.updated_at;
    let (works, asks) = state(tx.sql(), thread)?;
    match close {
        // Closed, it and its side chats would refuse the message their
        // Person is asked to let in: so all its list says it asks counts.
        true => {
            let asks = !crate::listing::asking(tx.sql(), thread)?.is_empty();
            may_close(summary.main, works, asks, shared)?
        }
        false => may_archive(summary.main, works, asks)?,
    }
    let who = (mine || close)
        .then(|| whose(tx.sql(), by, thread))
        .transpose()?;
    let (person, closer) = (who.filter(|_| mine), who.filter(|_| close));
    let now = archive_of(tx.sql(), (thread, person))?;
    if holds(now, changed, works, asks) && (!close || closed(now)) {
        return Ok(());
    }
    for (whose, later) in store::laters(tx.sql(), thread)? {
        if person.is_none_or(|person| person == whose) {
            may_end(author, &later)?;
        }
    }
    let archived = Archived {
        at: tx.now(),
        by: closer,
        close_id: close.then_some(command),
    };
    put_away(tx, author, (thread, person), archived)?;
    let archived = Fact::ThreadArchived {
        thread,
        person,
        by: closer,
    };
    emit(tx, author, thread, &archived)?;
    if close {
        crate::queue::say_with_sides(tx, author, thread)?;
    }
    Ok(())
}

/// Marks `thread` `archived`, as `author` says, for everyone in it, or
/// for `person` alone: it wakes the Laters of it that sleep, and takes
/// the pins off it, of everyone or of that Person.
fn put_away(
    tx: &mut Tx<'_>,
    author: Participant,
    (thread, person): (ThreadId, Option<PersonId>),
    archived: Archived,
) -> Result<(), Error> {
    laters::wake_each(tx, author, (thread, person), Wake::Woken)?;
    set_archive(tx.sql(), (thread, person), Some(archived))?;
    tx.sql().execute(
        "UPDATE agents_views SET pinned = NULL WHERE thread = ?1 AND (?2 IS NULL OR person = ?2)",
        params![thread, person],
    )?;
    Ok(())
}

/// What `agents.pin` is asked: the Thread, and whether it is pinned.
#[derive(Deserialize, TS, schemars::JsonSchema)]
#[ts(export_to = "agents/")]
pub struct PinAsk {
    /// The Thread's ID, as `threads` lists it.
    pub thread: ThreadId,
    /// True pins it, false takes its pin off.
    pub pinned: bool,
}

/// Pins `thread` for `by`'s Person from now, or takes their pin off
/// (#3205). One pinned already keeps its moment, so Pinned keeps its
/// order; one not pinned stays so. Neither writes anything. The pin is no
/// stand and moves no Task; a Later keeps it, and an archive takes it off
/// ([`archive`]), so one in Archive is refused a pin ([`may_pin`]).
pub fn pin(
    tx: &mut Tx<'_>,
    (author, by): Caller,
    PinAsk { thread, pinned }: PinAsk,
) -> Result<(), Error> {
    let summary = store::thread(tx.sql(), thread)?.ok_or_else(no_thread)?;
    let person = whose(tx.sql(), by, thread)?;
    if pinned {
        let own = store::hidden(tx.sql(), thread, person)?;
        let archived = latest(store::archived(tx.sql(), thread)?, own);
        if archived.is_some() {
            let (works, asks) = state(tx.sql(), thread)?;
            may_pin(archived, summary.updated_at, works, asks)?;
        }
    }
    if !set_pinned(tx.sql(), thread, person, pinned.then(|| tx.now()))? {
        return Ok(());
    }
    let person = Some(person);
    emit(
        tx,
        author,
        thread,
        &Fact::ThreadPinned {
            thread,
            pinned,
            person,
        },
    )
}

/// Pins `thread` for `person` from `at`, or with none, takes their pin
/// off; one pinned already keeps its moment. Whether it changed.
fn set_pinned(
    sql: &Connection,
    thread: ThreadId,
    person: PersonId,
    at: Option<i64>,
) -> Result<bool, Error> {
    let changed = match at {
        Some(at) => sql.execute(
            "INSERT INTO agents_views (thread, person, pinned) VALUES (?1, ?2, ?3)
             ON CONFLICT (thread, person) DO UPDATE SET pinned = excluded.pinned
             WHERE pinned IS NULL",
            params![thread, person, at],
        )?,
        None => sql.execute(
            "UPDATE agents_views SET pinned = NULL
             WHERE thread = ?1 AND person = ?2 AND pinned IS NOT NULL",
            params![thread, person],
        )?,
    };
    Ok(changed == 1)
}

/// Brings `thread` back from the caller's Person's own Archive and, but
/// with `mine`, from everyone's, as they take that mark off by hand.
/// One not archived stays as it is, and nothing is written.
pub fn unarchive(
    tx: &mut Tx<'_>,
    (author, by): Caller,
    ArchiveAsk {
        thread,
        mine,
        close,
        undo_close,
        only_plain,
    }: ArchiveAsk,
) -> Result<(), Error> {
    let summary = store::thread(tx.sql(), thread)?.ok_or_else(no_thread)?;
    let person = whose(tx.sql(), by, thread)?;
    // Before changing either mark, in the same transaction. Another
    // window may have reopened and closed it since the toast appeared.
    if undo_close.is_some() || only_plain {
        if mine || close || (only_plain && undo_close.is_some()) {
            let why = "Use `undo_close` or `only_plain` alone, without `mine` or `close`.";
            return Err(Refusal::invalid(why).into());
        }
        let current = store::archived(tx.sql(), thread)?;
        if let Some(id) = undo_close {
            if !closed(current) || current.and_then(|m| m.close_id) != Some(id) {
                return Err(Refusal::conflict("This Task has changed since you closed it.").into());
            }
        } else {
            let (works, asks) = state(tx.sql(), thread)?;
            if closed(current) || !holds(current, summary.updated_at, works, asks) {
                return Err(
                    Refusal::conflict("This Task has changed since it was archived.").into(),
                );
            }
        }
    }
    let own = unarchived(tx, author, (thread, Some(person)))?;
    let everyone = !mine && unarchived(tx, author, (thread, None))?;
    if own || everyone {
        set(tx.sql(), thread, person, "cleared_at", tx.now())?;
    }
    Ok(())
}

/// Takes `thread` out of Archive, everyone's or with `person` their own
/// (#3425), if it is marked: as its Person brings it back, or as `author`
/// puts it off (ADR 0074, decision 4). Says whether it was.
pub fn unarchived(
    tx: &mut Tx<'_>,
    author: Participant,
    (thread, person): (ThreadId, Option<PersonId>),
) -> Result<bool, Error> {
    let Some(was) = archive_of(tx.sql(), (thread, person))? else {
        return Ok(false);
    };
    set_archive(tx.sql(), (thread, person), None)?;
    emit(
        tx,
        author,
        thread,
        &Fact::ThreadUnarchived { thread, person },
    )?;
    // Reopened, what waited in it while it was closed goes on (#3425).
    if closed(Some(was)) {
        crate::queue::say_with_sides(tx, author, thread)?;
        crate::writer::reopened(tx, thread)?;
    }
    Ok(true)
}

/// Something happened in `thread`: it leaves Archive, everyone's, which
/// is said, but where it is closed (#3425), and each Person's own, which
/// their list tells by its time, so an archive is kept only of one in
/// Archive (`writer::touched`, #3197).
pub fn back(tx: &mut Tx<'_>, author: Participant, thread: ThreadId) -> Result<(), Error> {
    if !is_closed(tx.sql(), thread)? {
        unarchived(tx, author, (thread, None))?;
    }
    tx.sql().execute(
        "UPDATE agents_views SET hidden = NULL WHERE thread = ?1 AND hidden IS NOT NULL",
        params![thread],
    )?;
    Ok(())
}

/// Whether `thread` is closed for everyone, until it is reopened (#3425).
pub fn is_closed(sql: &Connection, thread: ThreadId) -> Result<bool, Error> {
    Ok(closed(store::archived(sql, thread)?))
}

/// Whether `thread` takes nothing: closed for everyone, or a side chat of
/// one, which would run its session, until it is reopened (#3425).
pub fn shut(sql: &Connection, thread: ThreadId) -> Result<bool, Error> {
    if is_closed(sql, thread)? {
        return Ok(true);
    }
    match store::sides::of(sql, thread)? {
        Some(task) => is_closed(sql, task),
        None => Ok(false),
    }
}

/// Refused where [`shut`]: `thread` takes no message, nor is put off or
/// run again.
pub fn open(sql: &Connection, thread: ThreadId) -> Result<(), Error> {
    Ok(crate::rules::archive::open(shut(sql, thread)?)?)
}

/// When `thread` was archived for everyone in it, or for `person` alone.
fn archive_of(
    sql: &Connection,
    (thread, person): (ThreadId, Option<PersonId>),
) -> Result<Option<Archived>, Error> {
    match person {
        Some(person) => store::hidden(sql, thread, person),
        None => store::archived(sql, thread),
    }
}

/// Marks `thread` archived as `archived` says, or not, for everyone in it
/// or for `person` alone.
fn set_archive(
    sql: &Connection,
    (thread, person): (ThreadId, Option<PersonId>),
    archived: Option<Archived>,
) -> Result<(), Error> {
    match person {
        Some(person) => {
            let archived = archived.as_ref().map(store::json).transpose()?;
            set(sql, thread, person, "hidden", archived)
        }
        None => store::set_archived(sql, thread, archived),
    }
}

/// Moves the marks a window kept to the host, once (ADR 0096, decision 9).
/// A seen moves the host's forward, never back. An archive is from now,
/// where the host has none, and leaves a Thread at work or that asks, and
/// one asleep. Neither touches a Thread the host does not know, nor one
/// its Person took a mark off since the host kept them, so a window that
/// moves its marks again undoes nothing they chose (#853). One fact says
/// marks moved, not one for each: a list reads itself again, as after a
/// rewind.
fn import(
    tx: &mut Tx<'_>,
    (author, by): Caller,
    ImportMarks { seen, archived }: ImportMarks,
) -> Result<Imported, Error> {
    if seen.len() > MOST || archived.len() > MOST {
        let most = format!("A window moves at most {MOST} marks of each kind at once.");
        return Err(Refusal::invalid(most).into());
    }
    let at = tx.now();
    let mut count = 0;
    for (thread, turn) in seen {
        let person = whose(tx.sql(), by, thread)?;
        if !store::cleared(tx.sql(), thread, Some(person))?
            && forward(tx.sql(), thread, person, turn)?
        {
            set(tx.sql(), thread, person, "seen", turn)?;
            count += 1;
        }
    }
    for thread in archived {
        if takes(tx.sql(), thread, at)? {
            put_away(tx, author, (thread, None), Archived::plain(at))?;
            count += 1;
        }
    }
    if count > 0 {
        emit_in_project(tx, author, &Fact::MarksMoved {})?;
    }
    Ok(Imported { count })
}

/// Whether `thread` takes a window's archive from `at`: the host knows
/// it, it is not its Person's main Arc (ADR 0187), it has none on it, and,
/// as the archive is everyone's (#3425), no Person took a mark off it nor
/// has it asleep under their Later (ADR 0074, decision 4); and the
/// archive holds, so it neither works nor asks.
fn takes(sql: &Connection, thread: ThreadId, at: i64) -> Result<bool, Error> {
    let Some(summary) = store::thread(sql, thread)? else {
        return Ok(false);
    };
    // The main Arc is never archived (ADR 0187, decision 2).
    if summary.main {
        return Ok(false);
    }
    if store::archived(sql, thread)?.is_some() || store::cleared(sql, thread, None)? {
        return Ok(false);
    }
    let laters = store::laters(sql, thread)?;
    if laters.iter().any(|(_, later)| asleep(later, at)) {
        return Ok(false);
    }
    let (works, asks) = state(sql, thread)?;
    Ok(holds(
        Some(Archived::plain(at)),
        summary.updated_at,
        works,
        asks,
    ))
}

/// Whether `thread` works, and whether it asks its Person. It works while
/// its turn runs, and while a direct sub-agent or a Crew of it works on
/// after that turn ended (ADR 0103, decision 19), as its list says
/// (`ListedThread::works`).
pub(crate) fn state(sql: &Connection, thread: ThreadId) -> Result<(bool, bool), Error> {
    let runs = store::running(sql, thread)?.is_some();
    let outlives = store::lanes_at_work(sql, thread)?.direct;
    Ok((runs || outlives, store::asks(sql, thread)?))
}

fn no_thread() -> Refusal {
    Refusal::not_found("There is no such Task.")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_later_an_old_column_keeps_rests_as_its_project_is_restored() {
        let sql = Connection::open_in_memory().unwrap();
        sql.execute_batch(
            r#"CREATE TABLE agents_threads (id INTEGER PRIMARY KEY, later TEXT);
            INSERT INTO agents_threads (later) VALUES
              (NULL), ('{"at":1}'), ('{"at":1,"until":9,"resume":"a turn"}'),
              ('{"at":1,"someday":true}');"#,
        )
        .unwrap();
        rest_unmoved(&sql).unwrap();
        let mut kept = sql.prepare("SELECT later FROM agents_threads").unwrap();
        let kept: Vec<Option<String>> = kept
            .query_map([], |row| row.get(0))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap();
        let kept: Vec<_> = kept.iter().map(Option::as_deref).collect();
        let (at, someday) = (r#"{"at":1,"until":9}"#, r#"{"at":1,"someday":true}"#);
        assert_eq!(kept, [None, None, Some(at), Some(someday)]);
    }
}
