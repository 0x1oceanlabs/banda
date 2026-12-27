//! What a Task waits on (ADR 0159): `agents_waits`, the rows of the
//! context `crate::waits`.

use crate::elsewhere::{Place, RemoteWatch, WatchSeriesId};
use crate::model::{ThreadId, WaitsOn};
use banda_kernel::{Error, PersonId, ProjectId};
use rusqlite::{Connection, OptionalExtension, params};

/// Keeps that `thread` waits on `subject` of `source`'s facts, called
/// `label` where it shows, from `now`, for `lasts` milliseconds with no
/// news and until `until` by now, or, with no `ends`, that it no longer
/// does. Says whether that changed. A wait asked for again keeps when it
/// was set, takes the label given now, and its time starts again. It is
/// `person`'s, whose turn asks for it now; with none, whose it was.
pub fn keep_wait(
    sql: &Connection,
    thread: ThreadId,
    (source, subject, label): (&str, &str, Option<&str>),
    ends: Option<(i64, i64)>,
    person: Option<PersonId>,
    now: i64,
) -> Result<bool, Error> {
    let changed = if let Some((lasts, until)) = ends {
        sql.execute(
            "INSERT INTO agents_waits
                 (thread, source, subject, set_at, label, lasts, until, person)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
             ON CONFLICT (thread, source, subject)
             DO UPDATE SET label = COALESCE(excluded.label, label),
                 lasts = excluded.lasts, until = excluded.until,
                 person = COALESCE(excluded.person, person)",
            params![thread, source, subject, now, label, lasts, until, person],
        )?
    } else {
        if source == crate::waits::TASK {
            forget_watches(sql, thread, subject)?;
        }
        sql.execute(
            "DELETE FROM agents_waits WHERE thread = ?1 AND source = ?2 AND subject = ?3",
            params![thread, source, subject],
        )?
    };
    Ok(changed > 0)
}

/// The wait ended or the new watch is local. A registration still
/// crossing the network can no longer undo it.
pub fn forget_watches(sql: &Connection, thread: ThreadId, subject: &str) -> Result<(), Error> {
    sql.execute(
        "DELETE FROM agents_remote_waits WHERE thread = ?1 AND subject = ?2",
        params![thread, subject],
    )?;
    Ok(())
}

/// A wait kept before ADR 0212 has no request number.
pub struct RemoteWait {
    pub words: Option<String>,
    /// Whose it is ([`waiting`]).
    pub person: Option<PersonId>,
    pub latest: Option<Request>,
}

/// One request to watch another Project's Task. The newest number for
/// the pair belongs to the live wait. Earlier ones can still have news
/// on the way.
pub struct Request {
    pub watch: RemoteWatch,
    pub project: ProjectId,
    pub numbered: Option<bool>,
}

/// Only new requests take the new series. Replies to requests that
/// were in the backup still match the rows they were sent for.
pub fn begin_watch_series(sql: &Connection) -> Result<WatchSeriesId, Error> {
    let series = WatchSeriesId::new();
    sql.execute(
        "INSERT OR REPLACE INTO agents_watch_series (seen, id) VALUES (0, ?1)",
        [series],
    )?;
    Ok(series)
}

/// A live registration is the first we hear of a peer's new series.
/// Replaying a registration cannot put a superseded series last again.
/// Neither machine's clock decides the order.
pub(super) fn accept_series(
    sql: &Connection,
    thread: ThreadId,
    project: ProjectId,
    series: WatchSeriesId,
) -> Result<bool, Error> {
    let key = params![thread, project, series];
    sql.execute(
        "INSERT INTO agents_watch_series (thread, project, id) VALUES (?1, ?2, ?3)
         ON CONFLICT (thread, project, id) DO NOTHING",
        key,
    )?;
    Ok(sql.query_row(
        "SELECT id = ?3 FROM agents_watch_series
         WHERE thread = ?1 AND project = ?2 ORDER BY seen DESC LIMIT 1",
        key,
        |row| row.get(0),
    )?)
}

pub fn begin_watch(sql: &Connection, thread: ThreadId, on: Place) -> Result<RemoteWatch, Error> {
    // Two upgrades of the same older backup can both start at one.
    // Give each store its own series even on the first request.
    let series = sql
        .query_row(
            "SELECT id FROM agents_watch_series WHERE seen = 0",
            [],
            |row| row.get(0),
        )
        .optional()?
        .map_or_else(|| begin_watch_series(sql), Ok)?;
    let number = sql.query_row(
        "INSERT INTO agents_remote_waits (thread, subject, project, series)
         VALUES (?1, ?2, ?3, ?4) RETURNING number",
        params![thread, on.thread, on.project, series],
        |row| row.get(0),
    )?;
    Ok(RemoteWatch { number, series })
}

/// A reply that crossed an end or a cancellation changes no later wait.
pub fn watch_agreed(sql: &Connection, watch: RemoteWatch, numbered: bool) -> Result<(), Error> {
    sql.execute(
        "UPDATE agents_remote_waits SET numbered = ?3 WHERE number = ?1 AND series = ?2",
        params![watch.number, watch.series, numbered],
    )?;
    Ok(())
}

/// A wait whose latest request the other Project never confirmed here:
/// a restart, or a caller that went away, cut its registration short.
pub struct Unconfirmed {
    pub thread: ThreadId,
    pub on: Place,
    pub watch: RemoteWatch,
    /// When its Agent asked, in milliseconds since the epoch.
    pub asked: i64,
    /// Whose the wait is, none in a row from before (#5369).
    pub person: Option<PersonId>,
}

/// Every such wait. An earlier request of a wait asked anew is not one.
pub fn unconfirmed(sql: &Connection) -> Result<Vec<Unconfirmed>, Error> {
    let mut statement = sql.prepare_cached(
        "SELECT w.thread, r.project, r.subject, r.number, r.series, w.until - w.lasts,
             w.person
         FROM agents_waits w JOIN agents_remote_waits r
           ON r.thread = w.thread AND r.subject = w.subject
         WHERE w.source = ?1 AND r.numbered IS NULL AND NOT EXISTS (
             SELECT 1 FROM agents_remote_waits later WHERE later.thread = r.thread
               AND later.subject = r.subject AND later.number > r.number)
         ORDER BY r.number",
    )?;
    let waits = statement.query_map([crate::waits::TASK], |row| {
        Ok(Unconfirmed {
            thread: row.get(0)?,
            on: Place {
                project: row.get(1)?,
                thread: row.get(2)?,
            },
            watch: RemoteWatch {
                number: row.get(3)?,
                series: row.get(4)?,
            },
            asked: row.get(5)?,
            person: row.get(6)?,
        })
    })?;
    Ok(waits.collect::<Result<_, _>>()?)
}

/// This store is its Project's again, from a file: each request with no
/// answer yet is asked anew, in the new series. One of the old series
/// that came after one of the new would be taken for the newest. The old
/// request stays, as its news may be on its way (ADR 0212).
pub fn renew_unconfirmed(sql: &Connection) -> Result<(), Error> {
    for one in unconfirmed(sql)? {
        begin_watch(sql, one.thread, one.on)?;
    }
    Ok(())
}

/// This store is a copy of its Project, which asks no other Project for
/// what the first one asked.
pub fn forget_unconfirmed(sql: &Connection) -> Result<(), Error> {
    sql.execute("DELETE FROM agents_remote_waits WHERE numbered IS NULL", [])?;
    Ok(())
}

/// Read just this pair, including the words of an unnumbered wait.
pub fn remote_wait(
    sql: &Connection,
    thread: ThreadId,
    subject: ThreadId,
) -> Result<Option<RemoteWait>, Error> {
    Ok(sql
        .query_row(
            "SELECT w.words, r.number, r.project, r.numbered, r.series, w.person
         FROM agents_waits w LEFT JOIN agents_remote_waits r
           ON r.thread = w.thread AND r.subject = w.subject
         WHERE w.thread = ?1 AND w.source = ?2 AND w.subject = ?3
         ORDER BY r.number DESC LIMIT 1",
            params![thread, crate::waits::TASK, subject],
            |row| {
                let latest = match row.get(1)? {
                    Some(number) => Some(Request {
                        watch: RemoteWatch {
                            number,
                            series: row.get(4)?,
                        },
                        project: row.get(2)?,
                        numbered: row.get(3)?,
                    }),
                    None => None,
                };
                Ok(RemoteWait {
                    words: row.get(0)?,
                    person: row.get(5)?,
                    latest,
                })
            },
        )
        .optional()?)
}

/// Take a superseded request only from the Project it was sent to,
/// even on a retry under a fresh command ID.
pub fn take_earlier_watch(
    sql: &Connection,
    thread: ThreadId,
    on: Place,
    watch: RemoteWatch,
) -> Result<bool, Error> {
    Ok(sql.execute(
        "DELETE FROM agents_remote_waits
         WHERE number = ?1 AND series = ?2 AND thread = ?3 AND subject = ?4 AND project = ?5",
        params![watch.number, watch.series, thread, on.thread, on.project],
    )? == 1)
}

/// Keeps what `thread`'s Agent means to do as its wait on `subject` of
/// `source`'s facts ends, its own words (#3446): said back to it then,
/// in that Task alone, and read by its Person in their list. None leaves
/// it none. The wait is its own from then, though Banda gave it.
pub fn keep_words(
    sql: &Connection,
    thread: ThreadId,
    (source, subject): (&str, &str),
    words: Option<&str>,
) -> Result<(), Error> {
    sql.execute(
        "UPDATE agents_waits SET words = ?4, given = 0
         WHERE thread = ?1 AND source = ?2 AND subject = ?3",
        params![thread, source, subject, words],
    )?;
    Ok(())
}

/// News of `subject` of `source`'s facts came at `now`: the time of each
/// wait on it starts again.
pub fn renew_waits(sql: &Connection, source: &str, subject: &str, now: i64) -> Result<(), Error> {
    sql.execute(
        "UPDATE agents_waits SET until = ?3 + lasts WHERE source = ?1 AND subject = ?2",
        params![source, subject, now],
    )?;
    Ok(())
}

/// Whether `thread` waits on anything its turn's end waits for
/// ([`WaitsOn::holds`]).
pub fn waits_on(sql: &Connection, thread: ThreadId) -> Result<bool, Error> {
    Ok(waits(sql, thread)?.iter().any(WaitsOn::holds))
}

/// What Arc `arc` asked to be told of other Tasks (`crate::waits::tasks`),
/// the first first.
pub fn asked_tasks(sql: &Connection, arc: ThreadId) -> Result<Vec<WaitsOn>, Error> {
    let mut asked = waits(sql, arc)?;
    asked.retain(|on| !on.holds());
    Ok(asked)
}

/// Marks that Banda gave Arc `arc` the news of `subject`, as it does the main
/// Arc: its Agent's own once it asks for it, or says what it will do at each
/// ([`keep_words`]).
pub fn mark_given(sql: &Connection, arc: ThreadId, subject: &str) -> Result<(), Error> {
    sql.execute(
        "UPDATE agents_waits SET given = 1 WHERE thread = ?1 AND source = ?2 AND subject = ?3",
        params![arc, crate::waits::TASKS, subject],
    )?;
    Ok(())
}

/// Whether Arc `arc` is told of `subject` because Banda gave it.
pub fn given(sql: &Connection, arc: ThreadId, subject: &str) -> Result<bool, Error> {
    let given = "SELECT EXISTS(SELECT 1 FROM agents_waits
        WHERE thread = ?1 AND source = ?2 AND subject = ?3 AND given)";
    let row = params![arc, crate::waits::TASKS, subject];
    Ok(sql.query_row(given, row, |row| row.get(0))?)
}

/// Takes the Arcs there were as this engine learned that an Arc asks to be
/// told of other Tasks, but the main one: each once.
pub fn take_untold(sql: &Connection) -> Result<Vec<ThreadId>, Error> {
    let mut statement = sql.prepare("DELETE FROM agents_arcs_untold RETURNING arc")?;
    let arcs = statement.query_map([], |row| row.get(0))?;
    Ok(arcs.collect::<Result<_, _>>()?)
}

/// Each Task that waits, and when the first of its waits ends with no
/// news, in milliseconds since the epoch.
pub fn wait_ends(sql: &Connection) -> Result<Vec<(ThreadId, i64)>, Error> {
    let mut statement =
        sql.prepare_cached("SELECT thread, MIN(until) FROM agents_waits GROUP BY thread")?;
    let ends = statement.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?;
    Ok(ends.collect::<Result<_, _>>()?)
}

/// What `thread` waits on, the first set first, and what an Arc asked to be
/// told of other Tasks after the rest, as the first says what it stands
/// waiting on and since when: each by its label, a Task of this Project by
/// its title, or by its subject where it has neither.
pub fn waits(sql: &Connection, thread: ThreadId) -> Result<Vec<WaitsOn>, Error> {
    let all = waits_up(sql, thread, i64::MAX)?;
    Ok(all.into_iter().map(|(on, ..)| on).collect())
}

/// One of a Task's waits: what it is on, how long it lasts and until when,
/// in milliseconds, and whose it is ([`waiting`]).
pub type Wait = (WaitsOn, i64, i64, Option<PersonId>);

/// The waits of `thread` whose time is up at `now`, as [`waits`] says
/// them, each with how long it lasted and when it was up.
pub fn waits_up(sql: &Connection, thread: ThreadId, now: i64) -> Result<Vec<Wait>, Error> {
    let mut statement = sql.prepare_cached(
        "SELECT w.source, w.subject,
            COALESCE(w.label, NULLIF(t.title, ''),
                CASE WHEN t.id IS NOT NULL THEN ?3 WHEN w.source = ?2 THEN ?4 ELSE w.subject END),
            w.set_at, COALESCE(w.lasts, 0), COALESCE(w.until, 0), w.words,
            w.person, w.looked, w.changed, w.failed
         FROM agents_waits w
         LEFT JOIN agents_threads t ON w.source = ?2 AND t.id = w.subject
         WHERE w.thread = ?1 AND COALESCE(w.until, 0) <= ?5
         ORDER BY w.source = ?6, w.set_at, w.rowid",
    )?;
    let (task, elsewhere) = (crate::waits::TASK, crate::waits::ELSEWHERE);
    let (untitled, tasks) = (crate::model::UNTITLED, crate::waits::TASKS);
    let waits = statement.query_map(
        params![thread, task, untitled, elsewhere, now, tasks],
        |row| {
            let (lasts, until): (i64, i64) = (row.get(4)?, row.get(5)?);
            let mut on = WaitsOn {
                source: row.get(0)?,
                subject: row.get(1)?,
                label: row.get(2)?,
                since: row.get(3)?,
                words: row.get(6)?,
                looked: row.get(8)?,
                changed: row.get(9)?,
                ..Default::default()
            };
            on.timed(lasts, until, row.get(10)?);
            Ok((on, lasts, until, row.get(7)?))
        },
    )?;
    Ok(waits.collect::<Result<_, _>>()?)
}

pub type Waiter = (ThreadId, Option<String>, Option<String>, Option<PersonId>);

/// The Tasks that wait on `subject` of `source`'s facts, the first to
/// wait first, each with its wait's label, if its App gave one, and what
/// its Agent meant to do as it ends, if it said, and whose it is: the
/// Person's whose turn asked for it (#5369), none for one kept before
/// waits said it. A Task that just
/// arrived here may still have a remote watch awaiting move news.
/// Its local turns cannot take that watch.
pub fn waiting(sql: &Connection, source: &str, subject: &str) -> Result<Vec<Waiter>, Error> {
    let mut statement = sql.prepare(
        "SELECT thread, label, words, person FROM agents_waits w
         WHERE source = ?1 AND subject = ?2
           AND (source != ?3 OR NOT EXISTS (
               SELECT 1 FROM agents_remote_waits r WHERE r.thread = w.thread AND r.subject = w.subject
           ))
         ORDER BY set_at, rowid",
    )?;
    let threads = statement.query_map(params![source, subject, crate::waits::TASK], |row| {
        row.try_into()
    })?;
    Ok(threads.collect::<Result<_, _>>()?)
}

/// A wait on what an installed App publishes (ADR 0217): its source is the
/// fact's name, its subject the one waited for, or empty for any.
pub struct FactWait {
    pub thread: ThreadId,
    pub source: String,
    pub subject: String,
    pub words: Option<String>,
    /// Where in the log its Agent was told last, or its wait began.
    pub place: i64,
    /// Whose it is, as [`waiting`] says it.
    pub person: Option<PersonId>,
}

const FACT_WAIT: &str = "SELECT thread, source, subject, words, COALESCE(place, 0), person
     FROM agents_waits";

fn fact_wait(row: &rusqlite::Row<'_>) -> rusqlite::Result<FactWait> {
    Ok(FactWait {
        thread: row.get(0)?,
        source: row.get(1)?,
        subject: row.get(2)?,
        words: row.get(3)?,
        place: row.get(4)?,
        person: row.get(5)?,
    })
}

/// The Tasks that wait on the fact `name`, said of `subject` at `seq`, each
/// once, the first to wait first: by its wait on that subject, or else on
/// any. None whose wait began, or was told, after it.
pub fn waiting_on_fact(
    sql: &Connection,
    (name, subject): (&str, &str),
    seq: i64,
) -> Result<Vec<FactWait>, Error> {
    let mut statement = sql.prepare_cached(&format!(
        "{FACT_WAIT} WHERE source = ?1 AND subject IN (?2, '') AND COALESCE(place, 0) < ?3
         ORDER BY subject = '', set_at, rowid"
    ))?;
    let found = statement.query_map(params![name, subject, seq], fact_wait)?;
    let mut waits: Vec<FactWait> = Vec::new();
    for wait in found {
        let wait = wait?;
        if !waits.iter().any(|had| had.thread == wait.thread) {
            waits.push(wait);
        }
    }
    Ok(waits)
}

/// Every wait on what an installed App publishes: a source with a major,
/// which no part of Banda's name has.
pub fn fact_waits(sql: &Connection) -> Result<Vec<FactWait>, Error> {
    let mut statement = sql.prepare_cached(&format!(
        "{FACT_WAIT} WHERE instr(source, '@') > 0 ORDER BY set_at, rowid"
    ))?;
    let waits = statement.query_map([], fact_wait)?;
    Ok(waits.collect::<Result<_, _>>()?)
}

/// Keeps where in the log `thread`'s wait on a fact began; one asked for
/// again keeps where it stood.
pub fn begin_place(
    sql: &Connection,
    thread: ThreadId,
    (name, subject): (&str, &str),
    place: i64,
) -> Result<(), Error> {
    sql.execute(
        "UPDATE agents_waits SET place = COALESCE(place, ?4)
         WHERE thread = ?1 AND source = ?2 AND subject = ?3",
        params![thread, name, subject, place],
    )?;
    Ok(())
}

/// Keeps that `thread`'s Agent was told the fact at `place`, said of
/// `subject`: by its wait on that one and its wait on any alike. One that
/// began after it stays where it is.
pub fn move_place(
    sql: &Connection,
    thread: ThreadId,
    (name, subject): (&str, &str),
    place: i64,
) -> Result<(), Error> {
    sql.execute(
        "UPDATE agents_waits SET place = MAX(COALESCE(place, 0), ?4)
         WHERE thread = ?1 AND source = ?2 AND subject IN (?3, '')",
        params![thread, name, subject, place],
    )?;
    Ok(())
}

/// How many lines on the fact `name` wait for `thread`'s next prompt: each
/// says the name first, and by more of its words, that line alone is found.
pub fn unread_on(sql: &Connection, thread: ThreadId, name: &str) -> Result<usize, Error> {
    let count: i64 = sql.query_row(
        "SELECT COUNT(*) FROM agents_notices n JOIN agents_items i ON i.id = n.item
         WHERE n.thread = ?1 AND n.taken_by IS NULL
           AND instr(json_extract(i.body, '$.agent'), ?2 || ' ') = 1",
        params![thread, name],
        |row| row.get(0),
    )?;
    Ok(usize::try_from(count).unwrap_or(usize::MAX))
}

/// A wait as [`every_wait`] reads it: its Task, its source and subject, and
/// whose it is ([`waiting`]).
pub type Set = (ThreadId, String, String, Option<PersonId>);

/// Every wait of the Project.
pub fn every_wait(sql: &Connection) -> Result<Vec<Set>, Error> {
    let mut statement = sql.prepare("SELECT thread, source, subject, person FROM agents_waits")?;
    let waits = statement.query_map([], |row| row.try_into())?;
    Ok(waits.collect::<Result<_, _>>()?)
}

/// A wait on a change in what an App's call answers (ADR 0226), as its row
/// keeps it: its source is `crate::waits::CALL`, its subject the method and
/// its params.
pub struct CallWait {
    pub words: Option<String>,
    /// Whose it is, as [`waiting`] says it.
    pub person: Option<PersonId>,
    /// What the call answered last, as JSON.
    pub answer: Option<String>,
    /// When it answered last.
    pub looked: Option<i64>,
}

/// `thread`'s wait on the call `subject` says; none where it waits on it no
/// more.
pub fn call_wait(
    sql: &Connection,
    thread: ThreadId,
    subject: &str,
) -> Result<Option<CallWait>, Error> {
    let wait = sql.query_row(
        "SELECT words, person, answer, looked FROM agents_waits
         WHERE thread = ?1 AND source = ?2 AND subject = ?3",
        params![thread, crate::waits::CALL, subject],
        |row| {
            Ok(CallWait {
                words: row.get(0)?,
                person: row.get(1)?,
                answer: row.get(2)?,
                looked: row.get(3)?,
            })
        },
    );
    Ok(wait.optional()?)
}

/// Keeps that the call `subject` says answered `thread`'s wait at `now`:
/// with `answer`, another thing than before, and with none the same. As its
/// wait is set, `first`, what it answers is what is compared from then, and
/// no change.
pub fn call_answered(
    sql: &Connection,
    thread: ThreadId,
    subject: &str,
    (answer, first): (Option<&str>, bool),
    now: i64,
) -> Result<(), Error> {
    sql.execute(
        "UPDATE agents_waits SET answer = COALESCE(?4, answer), looked = ?5, failed = 0,
             changed = CASE WHEN ?6 THEN NULL WHEN ?4 IS NULL THEN changed ELSE ?5 END
         WHERE thread = ?1 AND source = ?2 AND subject = ?3",
        params![thread, crate::waits::CALL, subject, answer, now, first],
    )?;
    Ok(())
}

/// Keeps that the call `subject` says gave `thread`'s wait no answer, and
/// says how many in a row have not.
pub fn call_failed(sql: &Connection, thread: ThreadId, subject: &str) -> Result<i64, Error> {
    let failed = sql.query_row(
        "UPDATE agents_waits SET failed = failed + 1
         WHERE thread = ?1 AND source = ?2 AND subject = ?3 RETURNING failed",
        params![thread, crate::waits::CALL, subject],
        |row| row.get(0),
    );
    Ok(failed.optional()?.unwrap_or(0))
}

/// Each wait on a call looks at `now`, whatever its moment: an App came or
/// went, and one whose method went is to end.
pub fn calls_look(sql: &Connection, now: i64) -> Result<(), Error> {
    sql.execute(
        "UPDATE agents_waits SET until = MIN(until, ?2) WHERE source = ?1",
        params![crate::waits::CALL, now],
    )?;
    Ok(())
}
