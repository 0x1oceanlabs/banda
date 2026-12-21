//! A Project's event log: facts, appended and never rewritten (ADR 0002,
//! decision 6). Each event belongs to the module that emitted it and carries
//! that module's version of its shape.

use crate::{CommandId, DeviceId, EventId, Participant, PersonId};
use rusqlite::OptionalExtension;
use rusqlite::{Connection, Row, params};
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Event {
    /// Its place in the Project's log, from 1. A later event has a larger one.
    #[ts(type = "number")]
    pub seq: i64,
    pub id: EventId,
    /// The module that emitted it. Only that module emits this kind.
    pub module: String,
    pub kind: String,
    /// The version of this kind's payload. Old versions stay readable.
    pub version: u32,
    /// What the event is about, in the module's terms (an Agent, a Room).
    pub subject: Option<String>,
    pub author: Participant,
    #[ts(type = "number")]
    pub at: i64,
    #[ts(type = "unknown")]
    pub payload: serde_json::Value,
    /// Where it came from (ADR 0190); none for one written before the
    /// kernel kept that.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub source: Option<Source>,
}

/// Where a record came from (ADR 0190): what the kernel saw as it wrote
/// it, kept as evidence for the Person and their team, and never read to
/// decide a right. Only the kernel makes one: its fields are its own.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
#[non_exhaustive]
pub struct Source {
    pub(crate) by: By,
    /// The Person the change acts for: a Person's call, that Person; an
    /// Agent's, the member it stands as (#3374).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub(crate) member: Option<PersonId>,
    /// The device whose key opened the session, at the door.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub(crate) device: Option<DeviceId>,
    /// The API session the call came by, as the kernel named it at its
    /// hello.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub(crate) session: Option<Uuid>,
    /// What the Agent's pass names, as the kernel keeps it: for the agents
    /// module, a Task.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub(crate) subject: Option<Uuid>,
    /// The machine of the Person's network that brought the call.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub(crate) machine: Option<DeviceId>,
    /// The command the change was part of.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub(crate) command: Option<CommandId>,
}

/// What made a change: a call, or the engine itself (an effect, a timer,
/// its start).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub(crate) enum By {
    Call,
    Engine,
}

impl Source {
    /// The engine's own change.
    pub(crate) fn engine() -> Source {
        Source {
            by: By::Engine,
            member: None,
            device: None,
            session: None,
            subject: None,
            machine: None,
            command: None,
        }
    }
}

tokio::task_local! {
    /// The source of what the task answering a call writes.
    static CALLED: Source;
}

/// The source of a change made now: the call's, while the kernel answers
/// one ([`within`]); else the engine's own.
pub(crate) fn current() -> Source {
    CALLED
        .try_with(Clone::clone)
        .unwrap_or_else(|_| Source::engine())
}

/// Runs `answer` with `source` as the source of all it writes.
pub(crate) async fn within<T>(source: Source, answer: impl Future<Output = T>) -> T {
    CALLED.scope(source, answer).await
}

/// Which events a subscriber wants. Empty fields match everything.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct EventFilter {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub module: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subject: Option<String>,
    /// Only these kinds, so a view hears just the facts it shows.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kinds: Option<Vec<String>>,
}

impl EventFilter {
    pub fn matches(&self, event: &Event) -> bool {
        self.module.as_ref().is_none_or(|m| *m == event.module)
            && self
                .subject
                .as_ref()
                .is_none_or(|s| event.subject.as_deref() == Some(s.as_str()))
            && self.kinds.as_ref().is_none_or(|k| k.contains(&event.kind))
    }
}

/// The ids a log's modules had before, each with its name now (ADR 0085,
/// decision 12): what a log holds under an old id is read under the name,
/// for good, and a filter that names either hears both.
#[derive(Clone, Debug, Default)]
pub(crate) struct Renamed(Vec<(&'static str, &'static str)>);

impl Renamed {
    /// Of modules, each as its name and the ids it had before.
    pub(crate) fn of(
        modules: impl Iterator<Item = (&'static str, &'static [&'static str])>,
    ) -> Renamed {
        Renamed(
            modules
                .flat_map(|(now, was)| was.iter().map(move |&was| (was, now)))
                .collect(),
        )
    }

    /// The name now of the module a log or a filter names `module`.
    fn now<'a>(&self, module: &'a str) -> &'a str {
        (self.0.iter().find(|(was, _)| *was == module)).map_or(module, |(_, now)| now)
    }

    /// `event` as it is read: under its module's name now.
    fn read(&self, mut event: Event) -> Event {
        if let Some((_, now)) = self.0.iter().find(|(was, _)| *was == event.module) {
            event.module = (*now).to_owned();
        }
        event
    }

    /// `filter` as events match it: by its module's name now, which every
    /// event read or committed carries.
    pub(crate) fn asked(&self, mut filter: EventFilter) -> EventFilter {
        if let Some(module) = &mut filter.module {
            *module = self.now(module).to_owned();
        }
        filter
    }

    /// The names a module called `now` had before.
    fn before<'a>(&'a self, now: &'a str) -> impl Iterator<Item = &'a str> + 'a {
        (self.0.iter())
            .filter(move |(_, n)| *n == now)
            .map(|(was, _)| *was)
    }

    /// Whether a log holds the events of `module` under one name only.
    fn alone(&self, module: &str) -> bool {
        self.before(self.now(module)).next().is_none()
    }

    /// Every id a log may hold the events of `module` under, as a JSON
    /// list: its name now and those it had before.
    fn held(&self, module: &str) -> String {
        let now = self.now(module);
        serde_json::json!(
            std::iter::once(now)
                .chain(self.before(now))
                .collect::<Vec<_>>()
        )
        .to_string()
    }
}

const COLUMNS: &str =
    "seq, id, module, kind, version, subject, author_kind, author_id, at, payload, source";

fn from_row(row: &Row<'_>) -> rusqlite::Result<Event> {
    let author_kind: String = row.get(6)?;
    let author_id: String = row.get(7)?;
    let author = Participant::from_parts(&author_kind, &author_id).ok_or_else(|| {
        rusqlite::Error::FromSqlConversionFailure(
            6,
            rusqlite::types::Type::Text,
            format!("unknown author {author_kind}/{author_id}").into(),
        )
    })?;
    Ok(Event {
        seq: row.get(0)?,
        id: row.get(1)?,
        module: row.get(2)?,
        kind: row.get(3)?,
        version: row.get(4)?,
        subject: row.get(5)?,
        author,
        at: row.get(8)?,
        payload: json_column(row, 9)?,
        // Evidence: one that reads amiss is said as none.
        source: (row.get::<_, Option<String>>(10)?)
            .and_then(|text| serde_json::from_str(&text).ok()),
    })
}

/// A column that holds JSON text.
pub(crate) fn json_column(row: &Row<'_>, index: usize) -> rusqlite::Result<serde_json::Value> {
    let text: String = row.get(index)?;
    serde_json::from_str(&text).map_err(|e| {
        rusqlite::Error::FromSqlConversionFailure(index, rusqlite::types::Type::Text, Box::new(e))
    })
}

/// Appends `event` and gives it its place in the log.
pub(crate) fn append(sql: &Connection, event: &mut Event) -> rusqlite::Result<()> {
    event.seq = sql.query_row(
        "INSERT INTO kernel_events (id, module, kind, version, subject, author_kind, author_id, at, payload, source)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10) RETURNING seq",
        params![
            event.id,
            event.module,
            event.kind,
            event.version,
            event.subject,
            event.author.kind(),
            event.author.id(),
            event.at,
            event.payload.to_string(),
            event.source.as_ref().map(|source| serde_json::json!(source).to_string())
        ],
        |row| row.get(0),
    )?;
    Ok(())
}

/// The events after `?1` that match `filter`: its module `?2`, subject `?3`
/// and kinds `?5`, as [`matching`] binds them. A filter that names a subject
/// and a module with no name before is read by the subject's index, in its
/// order, which needs the module as one value and no `IS NULL` beside it:
/// on a log 100,000 events on, one subject's catch-up goes from 48 to 17 ms
/// (#4840). Any other filter is read along the log, as a module of many
/// names, or a module's index alone, would sort what it reads.
fn after_matching(filter: &EventFilter, renamed: &Renamed) -> String {
    let by_subject = filter.subject.is_some()
        && (filter.module.as_deref()).is_some_and(|module| renamed.alone(module));
    let module_and_subject = if by_subject {
        "module = json_extract(?2, '$[0]') AND subject = ?3"
    } else {
        "(?2 IS NULL OR module IN (SELECT value FROM json_each(?2))) AND (?3 IS NULL OR subject = ?3)"
    };
    format!(
        "seq > ?1 AND {module_and_subject} AND (?5 IS NULL OR kind IN (SELECT value FROM json_each(?5)))"
    )
}

/// [`after_matching`]'s parameters for `filter` after `after`, with `?4`
/// what its statement takes: how many to read, or to pass over.
fn matching<'a>(
    after: i64,
    filter: &'a EventFilter,
    fourth: i64,
    renamed: &Renamed,
) -> (i64, Option<String>, Option<&'a str>, i64, Option<String>) {
    let kinds = filter
        .kinds
        .as_ref()
        .map(|kinds| serde_json::json!(kinds).to_string());
    let module = filter.module.as_deref().map(|module| renamed.held(module));
    (after, module, filter.subject.as_deref(), fourth, kinds)
}

/// The events after `after` that match `filter`, oldest first, at most
/// `limit` of them.
pub(crate) fn after(
    sql: &Connection,
    after: i64,
    filter: &EventFilter,
    limit: usize,
    renamed: &Renamed,
) -> rusqlite::Result<Vec<Event>> {
    let matches = after_matching(filter, renamed);
    let mut statement = sql.prepare_cached(&format!(
        "SELECT {COLUMNS} FROM kernel_events WHERE {matches} ORDER BY seq LIMIT ?4"
    ))?;
    let limit = i64::try_from(limit).unwrap_or(i64::MAX);
    let rows = statement.query_map(matching(after, filter, limit, renamed), from_row)?;
    rows.map(|event| event.map(|event| renamed.read(event)))
        .collect()
}

/// Whether more than `count` events after `after` match `filter`: what a
/// subscription would hear, past `count`.
pub(crate) fn beyond(
    sql: &Connection,
    after: i64,
    filter: &EventFilter,
    count: i64,
    renamed: &Renamed,
) -> rusqlite::Result<bool> {
    let matches = after_matching(filter, renamed);
    let mut statement = sql.prepare_cached(&format!(
        "SELECT EXISTS (SELECT 1 FROM kernel_events WHERE {matches} LIMIT 1 OFFSET ?4)"
    ))?;
    statement.query_row(matching(after, filter, count, renamed), |row| row.get(0))
}

/// The log's position as it stood at `at`, in ms since the epoch: its
/// last event made before then, or 0.
pub(crate) fn position_at(sql: &Connection, at: i64) -> rusqlite::Result<i64> {
    sql.query_row(
        "SELECT COALESCE(MAX(seq), 0) FROM kernel_events WHERE at < ?1",
        [at],
        |row| row.get(0),
    )
}

/// The newest event before `before` in the log that matches `filter`.
pub(crate) fn before(
    sql: &Connection,
    before: i64,
    filter: &EventFilter,
    renamed: &Renamed,
) -> rusqlite::Result<Option<Event>> {
    let mut statement = sql.prepare_cached(&format!(
        "SELECT {COLUMNS} FROM kernel_events
         WHERE seq < ?1 AND (?2 IS NULL OR module IN (SELECT value FROM json_each(?2))) AND (?3 IS NULL OR subject = ?3)
           AND (?4 IS NULL OR kind IN (SELECT value FROM json_each(?4)))
         ORDER BY seq DESC LIMIT 1"
    ))?;
    let kinds = filter
        .kinds
        .as_ref()
        .map(|kinds| serde_json::json!(kinds).to_string());
    let module = filter.module.as_deref().map(|module| renamed.held(module));
    let params = params![before, module, filter.subject, kinds];
    let event = statement.query_row(params, from_row).optional()?;
    Ok(event.map(|event| renamed.read(event)))
}

/// How many events of `tally`'s module and kind the log took in its span,
/// by the text at `path` in their payload, or `""`.
pub(crate) fn tally(
    sql: &Connection,
    tally: &crate::Tally,
    path: &str,
    renamed: &Renamed,
) -> rusqlite::Result<Vec<(String, u64)>> {
    let mut statement = sql.prepare_cached(
        "SELECT CASE WHEN json_type(payload, ?3) = 'text'
                THEN json_extract(payload, ?3) ELSE '' END, COUNT(*)
         FROM kernel_events
         WHERE module IN (SELECT value FROM json_each(?1)) AND kind = ?2 AND at >= ?4 AND at < ?5
         GROUP BY 1",
    )?;
    let params = params![
        renamed.held(&tally.module),
        tally.kind,
        path,
        tally.from,
        tally.to
    ];
    let rows = statement.query_map(params, |row| {
        Ok((row.get(0)?, row.get::<_, i64>(1)?.unsigned_abs()))
    })?;
    rows.collect()
}

/// The newest position in the log, or 0 when it is empty.
pub(crate) fn head(sql: &Connection) -> rusqlite::Result<i64> {
    sql.query_row(
        "SELECT COALESCE(MAX(seq), 0) FROM kernel_events",
        [],
        |row| row.get(0),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::{KERNEL, KERNEL_MIGRATIONS, migrate};

    /// How SQLite reads the events after a place that match `filter`.
    fn plan(filter: &EventFilter, renamed: &Renamed) -> String {
        let mut sql = Connection::open_in_memory().unwrap();
        migrate(&mut sql, KERNEL, KERNEL_MIGRATIONS).unwrap();
        let matches = after_matching(filter, renamed);
        let explain = format!(
            "EXPLAIN QUERY PLAN SELECT seq FROM kernel_events WHERE {matches} ORDER BY seq LIMIT ?4"
        );
        let mut statement = sql.prepare(&explain).unwrap();
        let params = matching(0, filter, 500, renamed);
        let rows = statement
            .query_map(params, |row| row.get::<_, String>(3))
            .unwrap();
        rows.map(Result::unwrap).collect::<Vec<_>>().join(" / ")
    }

    #[test]
    fn a_subject_is_read_by_its_index_and_any_other_filter_along_the_log_and_none_sorts() {
        let of = |module: &str, subject: Option<&str>, kinds: Option<&[&str]>| EventFilter {
            module: Some(module.to_owned()),
            subject: subject.map(str::to_owned),
            kinds: kinds.map(|kinds| kinds.iter().map(|&kind| kind.to_owned()).collect()),
        };
        let renamed = Renamed::of([("now", &["was"][..])].into_iter());
        let by_subject = [
            of("one", Some("its"), None),
            of("one", Some("its"), Some(&["said"])),
        ];
        // A module of many names, or a module's index alone, would sort
        // what it reads.
        let along = [
            of("now", Some("its"), None),
            of("was", Some("its"), None),
            of("one", None, Some(&["said"])),
            EventFilter::default(),
        ];
        for (filters, indexed) in [(&by_subject[..], true), (&along[..], false)] {
            for filter in filters {
                let plan = plan(filter, &renamed);
                assert_eq!(
                    plan.contains("kernel_events_by_subject"),
                    indexed,
                    "{filter:?}: {plan}"
                );
                assert!(!plan.contains("TEMP B-TREE"), "{filter:?}: {plan}");
            }
        }
    }
}
