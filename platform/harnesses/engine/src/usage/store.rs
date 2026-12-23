use super::files::{Batch, Cursor};
use super::journal::{Record, timestamp};
use super::model::{UsageRead, UsageRow, UsageTask, UsageTokens, UsageTotal};
use super::runs::{Known, Run};
use super::{By, DAY, HOUR, Source, prices, runs};
use crate::module::Fact;
use banda_kernel::{Error, ModuleProject, Participant};
use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use rusqlite::{Connection, OptionalExtension};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

/// Codex's journals read again: its prompts were not counted before.
pub(crate) const REREAD_CODEX: &str = "
DELETE FROM harnesses_usage_records WHERE source LIKE 'codex:%';
DELETE FROM harnesses_usage_files WHERE source LIKE 'codex:%';
";

pub(crate) const TABLES: &str = "
CREATE TABLE harnesses_usage_files (
 source TEXT NOT NULL, path TEXT NOT NULL, cursor TEXT NOT NULL,
 PRIMARY KEY (source,path)
);
CREATE TABLE harnesses_usage_records (
 source TEXT NOT NULL, path TEXT NOT NULL, key TEXT NOT NULL,
 time INTEGER NOT NULL, weight INTEGER NOT NULL, record TEXT NOT NULL,
 PRIMARY KEY (source,path,key)
);
CREATE INDEX harnesses_usage_time ON harnesses_usage_records(time);
CREATE TABLE harnesses_usage_reads (
 source TEXT PRIMARY KEY, read_at INTEGER NOT NULL, problems TEXT NOT NULL
);
";

/// The journals as counters (#2922). Each request or prompt of each file
/// is a row of the ledger, by digests alone. The hours are its sums: a
/// view adds those, and reads the ledger only where its interval cuts an
/// hour. Every write to the ledger makes again the hours it touched.
/// `harnesses_usage_records`, the ledger before, is carried over in the
/// background ([`carry`]), as its files may be gone.
pub(crate) const HOURS: &str = "
CREATE TABLE harnesses_usage_journals (
 id INTEGER PRIMARY KEY, source TEXT NOT NULL, path TEXT NOT NULL, cursor TEXT NOT NULL,
 UNIQUE (source,path)
);
INSERT INTO harnesses_usage_journals(source,path,cursor) SELECT source,path,cursor FROM harnesses_usage_files;
DELETE FROM harnesses_usage_files;
CREATE TABLE harnesses_usage_ledger (
 journal INTEGER NOT NULL, key BLOB NOT NULL, session BLOB NOT NULL, copy BLOB NOT NULL,
 time INTEGER NOT NULL, model TEXT NOT NULL, prompt INTEGER NOT NULL,
 input INTEGER NOT NULL, cache_read INTEGER NOT NULL, cache_write INTEGER NOT NULL,
 cache_write_long INTEGER NOT NULL, output INTEGER NOT NULL, cost REAL,
 PRIMARY KEY (journal,key)
) WITHOUT ROWID;
CREATE INDEX harnesses_usage_ledger_time ON harnesses_usage_ledger(time);
CREATE INDEX harnesses_usage_ledger_session ON harnesses_usage_ledger(session,time);
CREATE TABLE harnesses_usage_hours (
 session BLOB NOT NULL, hour INTEGER NOT NULL, source TEXT NOT NULL, model TEXT NOT NULL,
 prompts INTEGER NOT NULL, requests INTEGER NOT NULL,
 input INTEGER NOT NULL, cache_read INTEGER NOT NULL, cache_write INTEGER NOT NULL,
 output INTEGER NOT NULL, cost REAL NOT NULL, unpriced INTEGER NOT NULL,
 PRIMARY KEY (hour,session,source,model)
) WITHOUT ROWID;
CREATE INDEX harnesses_usage_hours_session ON harnesses_usage_hours(session,hour);
CREATE TABLE harnesses_usage_priced (one INTEGER PRIMARY KEY CHECK (one=1), revision TEXT NOT NULL);
";

/// How many records one transaction keeps, or hours it prices again: the
/// machine's other writers wait no longer than that takes.
const STEP: usize = 2000;

pub(super) async fn cursors(
    project: &ModuleProject,
    source: String,
) -> Result<HashMap<String, Cursor>, Error> {
    project
        .read(move |sql| {
            sql.prepare("SELECT path,cursor FROM harnesses_usage_journals WHERE source=?1")?
                .query_map([&source], |r| Ok((r.get(0)?, r.get::<_, String>(1)?)))?
                .map(|row| {
                    let (path, text) = row?;
                    Ok((path, serde_json::from_str(&text).unwrap_or_default()))
                })
                .collect()
        })
        .await
}

/// Keeps what was read of the source's files. Whether a counter changed.
pub(super) async fn keep(
    project: &ModuleProject,
    source: &Source,
    batches: Vec<(String, Batch)>,
    cutoff: i64,
) -> Result<bool, Error> {
    let mut changed = false;
    let mut left = batches.into_iter().peekable();
    while left.peek().is_some() {
        // A file's cursor is kept with its records, so a batch goes whole.
        let (mut some, mut records) = (Vec::new(), 0);
        while records < STEP
            && let Some(batch) = left.next()
        {
            records += batch.1.records.len();
            some.push(batch);
        }
        let (id, provider) = (source.id.clone(), source.provider);
        changed |= project
            .write(move |tx| {
                let mut touched = Touched::new();
                let mut news = false;
                for (path, batch) in some {
                    news |= put(tx.sql(), &id, provider, &path, &batch, cutoff, &mut touched)?;
                }
                sum(tx.sql(), &touched)?;
                Ok(news || !touched.is_empty())
            })
            .await?;
    }
    Ok(changed)
}

/// The sessions' hours a write touched.
type Touched = BTreeSet<([u8; 16], i64)>;

/// At an hour's edge, another line or copy of the message at `time` can
/// be on the other side, and one of the two stands.
fn touch(touched: &mut Touched, session: [u8; 16], time: i64) {
    for at in [time - APART, time, time + APART] {
        touched.insert((session, at.div_euclid(HOUR) * HOUR));
    }
}

/// The journal's row. With no cursor, the one it has stands.
fn journal(sql: &Connection, source: &str, path: &str, cursor: Option<&str>) -> Result<i64, Error> {
    Ok(sql
        .prepare_cached(
            "INSERT INTO harnesses_usage_journals(source,path,cursor) VALUES(?1,?2,IFNULL(?3,''))
             ON CONFLICT(source,path) DO UPDATE SET cursor=IFNULL(?3,cursor) RETURNING id",
        )?
        .query_row((source, path, cursor), |r| r.get(0))?)
}

/// Keeps what was read of one journal. Whether it named its root anew.
fn put(
    sql: &Connection,
    source: &str,
    provider: &str,
    path: &str,
    batch: &Batch,
    cutoff: i64,
    touched: &mut Touched,
) -> Result<bool, Error> {
    let cursor = serde_json::to_string(&batch.cursor)?;
    let journal = journal(sql, source, path, Some(&cursor))?;
    let rooted = match batch.cursor.root() {
        Some((session, root)) => {
            runs::root(sql, &digest(provider, session), &digest(provider, root))?
        }
        None => false,
    };
    if batch.reset {
        let mut gone =
            sql.prepare_cached("SELECT session,time FROM harnesses_usage_ledger WHERE journal=?1")?;
        for row in gone.query_map([journal], |r| Ok((r.get(0)?, r.get(1)?)))? {
            let (session, time) = row?;
            touch(touched, session, time);
        }
        sql.execute(
            "DELETE FROM harnesses_usage_ledger WHERE journal=?1",
            [journal],
        )?;
    }
    for record in &batch.records {
        if let Some(time) = timestamp(&record.timestamp) {
            enter(sql, journal, provider, record, time, cutoff, touched)?;
        }
    }
    Ok(rooted)
}

/// A message is written as it streams: its fullest line stands, at the
/// time of its first.
fn enter(
    sql: &Connection,
    journal: i64,
    provider: &str,
    record: &Record,
    time: i64,
    cutoff: i64,
    touched: &mut Touched,
) -> Result<(), Error> {
    if time < cutoff || time > banda_kernel::now_ms() + DAY {
        return Ok(());
    }
    let session = digest(provider, &record.session);
    let copy = digest(&URL_SAFE_NO_PAD.encode(session), &record.copy_key());
    let t = &record.tokens;
    let n = |n: u64| n.min(i64::MAX as u64 / 8) as i64;
    let changed = sql
        .prepare_cached(
            "INSERT INTO harnesses_usage_ledger VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13)
             ON CONFLICT(journal,key) DO UPDATE SET copy=excluded.copy,time=MIN(time,excluded.time),
              model=excluded.model,input=excluded.input,cache_read=excluded.cache_read,
              cache_write=excluded.cache_write,cache_write_long=excluded.cache_write_long,
              output=excluded.output,cost=excluded.cost
             WHERE excluded.input+excluded.cache_read+excluded.cache_write+excluded.output
              >= input+cache_read+cache_write+output
              AND (excluded.input,excluded.cache_read,excluded.cache_write,excluded.cache_write_long,excluded.output,excluded.model,excluded.cost)
              IS NOT (input,cache_read,cache_write,cache_write_long,output,model,cost)",
        )?
        .execute(rusqlite::params![
            journal,
            digest("", &record.key),
            session,
            copy,
            time,
            record.model,
            record.prompt,
            n(t.input),
            n(t.cache_read),
            n(t.cache_write),
            n(record.cache_write_long),
            n(t.output),
            record.recorded_cost,
        ])?;
    if changed > 0 {
        touch(touched, session, time);
    }
    Ok(())
}

/// Makes these hours again from the ledger, those in a row at once.
fn sum(sql: &Connection, touched: &Touched) -> Result<(), Error> {
    let mut runs: Vec<([u8; 16], i64, i64)> = Vec::new();
    for &(session, hour) in touched {
        match runs.last_mut() {
            Some((of, _, end)) if *of == session && *end == hour => *end += HOUR,
            _ => runs.push((session, hour, hour + HOUR)),
        }
    }
    for (session, from, to) in runs {
        let mut hours: BTreeMap<(i64, String, String), UsageTotal> = BTreeMap::new();
        ledger(sql, Some(&session), from, to, |row| {
            let hour = row.time.div_euclid(HOUR) * HOUR;
            *hours.entry((hour, row.source, row.model)).or_default() += &row.total;
            Ok(())
        })?;
        sql.prepare_cached(
            "DELETE FROM harnesses_usage_hours WHERE session=?1 AND hour>=?2 AND hour<?3",
        )?
        .execute(rusqlite::params![session, from, to])?;
        let mut insert = sql.prepare_cached(
            "INSERT INTO harnesses_usage_hours VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12)",
        )?;
        for ((hour, source, model), t) in hours {
            insert.execute(rusqlite::params![
                session,
                hour,
                source,
                model,
                t.prompts as i64,
                t.requests as i64,
                t.tokens.input as i64,
                t.tokens.cache_read as i64,
                t.tokens.cache_write as i64,
                t.tokens.output as i64,
                t.cost_usd,
                t.unpriced as i64,
            ])?;
        }
    }
    Ok(())
}

struct Entry {
    source: String,
    session: Vec<u8>,
    copy: Vec<u8>,
    time: i64,
    model: String,
    total: UsageTotal,
}

/// How far apart the lines of one message can be: its copies, each at
/// its own first line, are looked for that far around.
const APART: i64 = HOUR;

/// The ledger's rows from `from` to `to`, of one session or all. Copies
/// and resumed journals can repeat records, also in the folder of another
/// account the session went on with: one of each, the fullest copy of a
/// streaming message, wherever the others stand.
fn ledger(
    sql: &Connection,
    session: Option<&[u8]>,
    from: i64,
    to: i64,
    mut each: impl FnMut(Entry) -> Result<(), Error>,
) -> Result<(), Error> {
    let range = match session {
        Some(_) => "l.session=?1 AND l.time>=?2-?4 AND l.time<?3+?4",
        None => "?1 IS NULL AND l.time>=?2-?4 AND l.time<?3+?4",
    };
    let mut query = sql.prepare_cached(&format!(
        "SELECT * FROM (SELECT j.source,l.session,l.copy,l.time,l.model,l.prompt,l.input,l.cache_read,
          l.cache_write,l.cache_write_long,l.output,l.cost,ROW_NUMBER() OVER(PARTITION BY l.session,l.copy
          ORDER BY l.input+l.cache_read+l.cache_write+l.output DESC,l.time,j.path) AS rank
         FROM harnesses_usage_ledger l JOIN harnesses_usage_journals j ON j.id=l.journal WHERE {range}
        ) WHERE rank=1 AND time>=?2 AND time<?3"
    ))?;
    let mut rows = query.query(rusqlite::params![session, from, to, APART])?;
    while let Some(r) = rows.next()? {
        let n = |i| r.get::<_, i64>(i).map(|n| n as u64);
        // Only to price it: who it is stays in the columns.
        let record = Record {
            key: String::new(),
            timestamp: String::new(),
            session: String::new(),
            model: r.get(4)?,
            prompt: r.get(5)?,
            tokens: UsageTokens {
                input: n(6)?,
                cache_read: n(7)?,
                cache_write: n(8)?,
                output: n(10)?,
            },
            cache_write_long: n(9)?,
            recorded_cost: r.get(11)?,
        };
        each(Entry {
            source: r.get(0)?,
            session: r.get(1)?,
            copy: r.get(2)?,
            time: r.get(3)?,
            total: one(&record),
            model: record.model,
        })?;
    }
    Ok(())
}

/// The sums of the whole hours from `from` to `to`, each as one entry at
/// its hour, a session's of one hour in a row.
fn hours(
    sql: &Connection,
    from: i64,
    to: i64,
    mut each: impl FnMut(Entry) -> Result<(), Error>,
) -> Result<(), Error> {
    let mut query = sql.prepare_cached(
        "SELECT hour,source,model,session,prompts,requests,input,cache_read,cache_write,output,cost,unpriced
         FROM harnesses_usage_hours WHERE hour>=?1 AND hour<?2 ORDER BY hour,session",
    )?;
    let mut rows = query.query([from, to])?;
    while let Some(r) = rows.next()? {
        let n = |i| r.get::<_, i64>(i).map(|n| n as u64);
        each(Entry {
            time: r.get(0)?,
            source: r.get(1)?,
            model: r.get(2)?,
            session: r.get(3)?,
            copy: Vec::new(),
            total: UsageTotal {
                tokens: UsageTokens {
                    input: n(6)?,
                    cache_read: n(7)?,
                    cache_write: n(8)?,
                    output: n(9)?,
                },
                sessions: 0,
                prompts: n(4)?,
                requests: n(5)?,
                cost_usd: r.get(10)?,
                unpriced: n(11)?,
            },
        })?;
    }
    Ok(())
}

/// Carries some of the records kept before the ledger into it. Whether
/// more are left.
pub(super) async fn carry(project: &ModuleProject, cutoff: i64) -> Result<bool, Error> {
    if !project.read(uncarried).await? {
        return Ok(false);
    }
    project
        .write(move |tx| {
            carry_some(tx.sql(), cutoff)?;
            Ok(true)
        })
        .await
}

fn uncarried(sql: &Connection) -> Result<bool, Error> {
    let some = "SELECT EXISTS(SELECT 1 FROM harnesses_usage_records)";
    Ok(sql.query_row(some, [], |r| r.get(0))?)
}

/// Whether the hours are priced by this build's table.
fn priced(sql: &Connection) -> Result<bool, Error> {
    let same = "SELECT EXISTS(SELECT 1 FROM harnesses_usage_priced WHERE revision=?1)";
    Ok(sql.query_row(same, [prices::revision()], |r| r.get(0))?)
}

/// Whether the next scan has more to do than read what is new, so that
/// the counters are not whole before it.
pub(super) fn owes(sql: &Connection) -> Result<bool, Error> {
    let hours = "SELECT EXISTS(SELECT 1 FROM harnesses_usage_hours)";
    Ok(uncarried(sql)? || !priced(sql)? && sql.query_row(hours, [], |r| r.get(0))?)
}

fn carry_some(sql: &Connection, cutoff: i64) -> Result<(), Error> {
    let old: Vec<(i64, String, String, i64, String)> = sql
        .prepare("SELECT rowid,source,path,time,record FROM harnesses_usage_records LIMIT ?1")?
        .query_map([STEP as i64], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))
        })?
        .collect::<Result<_, _>>()?;
    let mut touched = Touched::new();
    for (row, source, path, time, record) in old {
        let journal = journal(sql, &source, &path, None)?;
        let provider = source.split_once(':').map_or("", |(kind, _)| kind);
        if let Ok(record) = serde_json::from_str(&record) {
            enter(sql, journal, provider, &record, time, cutoff, &mut touched)?;
        }
        sql.prepare_cached("DELETE FROM harnesses_usage_records WHERE rowid=?1")?
            .execute([row])?;
    }
    sum(sql, &touched)
}

/// Makes the hours again where they were priced by another table. Whether
/// a counter changed.
pub(super) async fn price(project: &ModuleProject) -> Result<bool, Error> {
    let hours: Option<Vec<([u8; 16], i64)>> = project
        .read(|sql| {
            if priced(sql)? {
                return Ok(None);
            }
            let hours = sql
                .prepare("SELECT DISTINCT session,hour FROM harnesses_usage_hours ORDER BY 1,2")?
                .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
                .collect::<Result<_, _>>()?;
            Ok(Some(hours))
        })
        .await?;
    let Some(hours) = hours else {
        return Ok(false);
    };
    for some in hours.chunks(STEP) {
        let some: Touched = some.iter().cloned().collect();
        project.write(move |tx| sum(tx.sql(), &some)).await?;
    }
    project
        .write(|tx| {
            tx.sql().execute(
                "INSERT OR REPLACE INTO harnesses_usage_priced VALUES(1,?1)",
                [prices::revision()],
            )?;
            Ok(())
        })
        .await?;
    Ok(!hours.is_empty())
}

pub(super) async fn say(project: &ModuleProject) -> Result<(), Error> {
    let owner = Participant::Person(project.owner());
    project
        .write(move |tx| {
            tx.say(&Fact::UsageChanged, None, owner)?;
            Ok(())
        })
        .await
}

/// Keeps when the source was read and what stood in its way. Whether that
/// differs from what the last read met.
pub(super) async fn read_done(
    project: &ModuleProject,
    source: String,
    problems: Vec<String>,
) -> Result<bool, Error> {
    project
        .write(move |tx| {
            let problems = serde_json::to_string(&problems)?;
            let was: Option<String> = tx
                .sql()
                .query_row(
                    "SELECT problems FROM harnesses_usage_reads WHERE source=?1",
                    [&source],
                    |r| r.get(0),
                )
                .optional()?;
            tx.sql().execute(
                "INSERT INTO harnesses_usage_reads(source,read_at,problems) VALUES(?1,?2,?3)
            ON CONFLICT(source) DO UPDATE SET read_at=excluded.read_at,problems=excluded.problems",
                (&source, banda_kernel::now_ms(), &problems),
            )?;
            Ok(was != Some(problems))
        })
        .await
}

pub(super) async fn prune(project: &ModuleProject, cutoff: i64) -> Result<(), Error> {
    project
        .write(move |tx| {
            tx.sql()
                .execute("DELETE FROM harnesses_usage_ledger WHERE time<?1", [cutoff])?;
            // The hour the cutoff is in goes whole, once all of it is past.
            let gone = tx.sql().execute(
                "DELETE FROM harnesses_usage_hours WHERE hour<=?1",
                [cutoff - HOUR],
            )?;
            if gone > 0 {
                runs::prune(tx.sql(), cutoff)?;
            }
            Ok(())
        })
        .await
}

/// What one record counts for, at this build's prices.
fn one(record: &Record) -> UsageTotal {
    let cost = prices::cost(record);
    UsageTotal {
        tokens: record.tokens.clone(),
        sessions: 0,
        prompts: record.prompt.into(),
        requests: (!record.prompt).into(),
        cost_usd: cost.unwrap_or_default(),
        unpriced: (!record.prompt && cost.is_none()).into(),
    }
}

#[derive(Default)]
struct Sum {
    total: UsageTotal,
    sessions: HashSet<Vec<u8>>,
}
impl Sum {
    fn add(&mut self, entry: &Entry) {
        self.total += &entry.total;
        // Its digest is of its Harness too, wherever its journals are.
        self.sessions.insert(entry.session.clone());
    }
    fn finish(mut self) -> UsageTotal {
        self.total.sessions = self.sessions.len() as u64;
        self.total
    }
}

// These are equality keys only (ADR 0213). Neither a journal path nor
// an Account ID can identify a copy. Scope sessions by provider and
// records by session. Keep 128 bits and send no raw journal IDs.
pub(super) fn digest(scope: &str, value: &str) -> [u8; 16] {
    let digest = Sha256::new()
        .chain_update(scope)
        .chain_update([0])
        .chain_update(value)
        .finalize();
    digest[..16].try_into().expect("sixteen bytes")
}

pub(crate) fn session_key(value: &str) -> bool {
    value.len() == 22 && URL_SAFE_NO_PAD.decode(value).is_ok()
}

#[derive(Eq, PartialEq, Ord, PartialOrd)]
struct Group {
    day: i64,
    harness: String,
    outside: bool,
    task: Option<UsageTask>,
    model: String,
    session: Option<String>,
    record: Option<String>,
}

/// The folders a session's journals are in.
fn folders(sql: &Connection, session: &[u8]) -> Result<Vec<String>, Error> {
    let found = sql
        .prepare_cached(
            "SELECT DISTINCT j.source FROM harnesses_usage_ledger l
             JOIN harnesses_usage_journals j ON j.id=l.journal WHERE l.session=?1 ORDER BY 1",
        )?
        .query_map([session], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    Ok(found)
}

pub(super) type View = (UsageTotal, Vec<UsageRow>, Vec<UsageRead>);
pub(super) fn view(
    sql: &Connection,
    sources: &[Source],
    since: i64,
    until: i64,
    apart: &By,
) -> Result<View, Error> {
    let names: BTreeMap<&str, &Source> = sources.iter().map(|s| (s.id.as_str(), s)).collect();
    let mut all = Sum::default();
    let mut by: BTreeMap<Group, Sum> = BTreeMap::new();
    // The records apart are only of the sessions asked for.
    let record = matches!(apart, By::Session(keys) if !keys.is_empty());
    let mut elsewhere: HashMap<Vec<u8>, Option<&Source>> = HashMap::new();
    let mut count = |entry: &Entry, run: Option<&Run>| -> Result<(), Error> {
        let (harness, outside) = if let Some(run) = run {
            (&run.account, false)
        } else {
            let source = match names.get(&*entry.source) {
                Some(source) => Some(*source),
                // The copy that counts is in a folder no entry has now:
                // it is of who has the session's other journal.
                None => match elsewhere.get(&entry.session) {
                    Some(found) => *found,
                    None => {
                        let found = (folders(sql, &entry.session)?.iter())
                            .find_map(|id| names.get(id.as_str()).copied());
                        elsewhere.insert(entry.session.clone(), found);
                        found
                    }
                },
            };
            let Some(source) = source else { return Ok(()) };
            (&source.entries[0].0, source.entries.len() > 1)
        };
        let task = run.filter(|_| !matches!(apart, By::Nothing));
        let session = matches!(apart, By::Session(_));
        let group = Group {
            day: entry.time.div_euclid(DAY) * DAY,
            harness: harness.clone(),
            outside,
            task: task.map(|run| UsageTask {
                project: run.project.clone(),
                id: run.task.clone(),
            }),
            model: entry.model.clone(),
            session: session.then(|| URL_SAFE_NO_PAD.encode(&entry.session)),
            record: record.then(|| URL_SAFE_NO_PAD.encode(&entry.copy)),
        };
        all.add(entry);
        by.entry(group).or_default().add(entry);
        Ok(())
    };
    let known = Known::read(sql)?;
    // What the ledger alone can tell: of one session or all, from when to
    // when.
    let mut looks: Vec<(Option<Vec<u8>>, i64, i64)> = Vec::new();
    match apart {
        By::Session(keys) if record => {
            let keys: HashSet<&String> = keys.iter().collect();
            looks.extend(keys.into_iter().map(|key| {
                let session = URL_SAFE_NO_PAD.decode(key).unwrap_or_default();
                (Some(session), since, until)
            }));
        }
        _ => {
            // Whole hours from their sums, and what is left at the ends
            // from the ledger.
            let first = (since + HOUR - 1).div_euclid(HOUR) * HOUR;
            let last = until.div_euclid(HOUR) * HOUR;
            if first < last {
                looks.extend([(None, since, first), (None, last, until)]);
            } else {
                looks.push((None, since, until));
            }
            hours(sql, first, last, |entry| {
                let (hour, runs) = (entry.time, known.of(&entry.session));
                if runs.is_some_and(|runs| runs.change(hour, hour + HOUR)) {
                    let look = (Some(entry.session), hour, hour + HOUR);
                    // One hour is a row for each source and model.
                    if looks.last() != Some(&look) {
                        looks.push(look);
                    }
                } else {
                    count(&entry, runs.and_then(|runs| runs.at(hour)))?;
                }
                Ok(())
            })?;
        }
    }
    for (session, from, to) in looks.into_iter().filter(|(_, from, to)| from < to) {
        ledger(sql, session.as_deref(), from, to, |entry| {
            let runs = known.of(&entry.session);
            count(&entry, runs.and_then(|runs| runs.at(entry.time)))
        })?;
    }
    let rows = by
        .into_iter()
        .map(|(group, sum)| UsageRow {
            day: group.day,
            harness: group.harness,
            outside: group.outside,
            task: group.task,
            model: group.model,
            session: group.session,
            record: group.record,
            total: sum.finish(),
        })
        .collect();
    let mut reads = Vec::new();
    for source in sources {
        let found: Option<(i64, String)> = sql
            .query_row(
                "SELECT read_at,problems FROM harnesses_usage_reads WHERE source=?1",
                [&source.id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        let (read_at, problems) = match found {
            Some((at, text)) => (Some(at), serde_json::from_str(&text)?),
            None => (None, vec![]),
        };
        reads.extend(source.entries.iter().map(|(harness, name)| UsageRead {
            harness: harness.clone(),
            name: name.clone(),
            read_at,
            problems: problems.clone(),
        }));
    }
    Ok((all.finish(), rows, reads))
}

/// A store with every table and nothing in it.
#[cfg(test)]
pub(super) fn emptied() -> Connection {
    let sql = Connection::open_in_memory().unwrap();
    for step in [TABLES, REREAD_CODEX, HOURS, runs::RUNS] {
        sql.execute_batch(step).unwrap();
    }
    sql
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(id: usize, at: &str, input: u64) -> Record {
        Record {
            key: format!("[\"s\",\"m{id}\"]"),
            timestamp: at.into(),
            model: "gpt-5".into(),
            tokens: UsageTokens {
                input,
                ..Default::default()
            },
            session: "s".into(),
            prompt: false,
            recorded_cost: None,
            cache_write_long: 0,
        }
    }
    fn source() -> Source {
        Source {
            id: "claude:/j".into(),
            entries: vec![("claude".into(), "Claude".into())],
            root: "/j".into(),
            format: crate::kinds::Journal::Claude,
            provider: "claude",
        }
    }
    const AT: &str = "2026-12-01T10:30:00Z";

    /// What the store kept before is counted as it was, copies once, and
    /// reading goes on from where it stood.
    #[test]
    fn records_kept_before_the_hours_are_carried_with_their_cursors() {
        let sql = emptied();
        sql.execute(
            "INSERT INTO harnesses_usage_journals(source,path,cursor) VALUES('claude:/j','/a','kept')",
            [],
        )
        .unwrap();
        let at = timestamp(AT).unwrap() - DAY;
        for (path, n) in [("/a", STEP + 5), ("/b", 10)] {
            for id in 0..n {
                let record = line(id, AT, 7);
                sql.execute(
                    "INSERT INTO harnesses_usage_records VALUES('claude:/j',?1,?2,?3,7,?4)",
                    // The time it began at, before its last line's.
                    (
                        path,
                        &record.key,
                        at,
                        serde_json::to_string(&record).unwrap(),
                    ),
                )
                .unwrap();
            }
        }
        let left = || -> i64 {
            sql.query_row("SELECT COUNT(*) FROM harnesses_usage_records", [], |r| {
                r.get(0)
            })
            .unwrap()
        };
        while left() > 0 {
            carry_some(&sql, 0).unwrap();
        }
        let (total, ..) = view(&sql, &[source()], at - HOUR, at + HOUR, &By::Nothing).unwrap();
        assert_eq!(total.requests, STEP as u64 + 5);
        assert_eq!(total.tokens.input, 7 * (STEP as u64 + 5));
        let cursor: String = sql
            .query_row(
                "SELECT cursor FROM harnesses_usage_journals WHERE path='/a'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(cursor, "kept");
    }

    /// A message that streams over midnight, whose lines two scans read,
    /// or a copy that lacks its first line, is one request at one time.
    #[test]
    fn a_message_over_midnight_counts_once_at_its_fullest() {
        let sql = emptied();
        let (before, after) = ("2026-12-01T23:59:59Z", "2026-12-02T00:00:02Z");
        let first = timestamp("2026-12-01T00:00:00Z").unwrap();
        for (path, at, input) in [("/a", before, 1), ("/a", after, 500), ("/b", after, 500)] {
            let mut batch = Batch::default();
            batch.records.push(line(1, at, input));
            let mut touched = Touched::new();
            put(&sql, "claude:/j", "claude", path, &batch, 0, &mut touched).unwrap();
            sum(&sql, &touched).unwrap();
            let sources = [source()];
            let count = |since, until| view(&sql, &sources, since, until, &By::Nothing).unwrap().0;
            let whole = count(first, first + 2 * DAY);
            assert_eq!((whole.requests, whole.tokens.input), (1, input));
            assert_eq!(count(first, first + DAY).requests, 1);
            assert_eq!(count(first + DAY, first + 2 * DAY).requests, 0);
        }
    }

    /// An interval that cuts hours counts what the ledger holds between
    /// its ends, whatever the hours hold.
    #[test]
    fn an_interval_counts_the_same_from_the_hours_as_from_the_ledger() {
        let sql = emptied();
        let first = timestamp("2026-12-01T00:00:00Z").unwrap();
        let mut batch = Batch::default();
        for id in 0..300 {
            let at = first + id as i64 * 11 * 60_000;
            let text: String = sql
                .query_row(
                    "SELECT strftime('%Y-%m-%dT%H:%M:%fZ',?1/1000.0,'unixepoch')",
                    [at],
                    |r| r.get(0),
                )
                .unwrap();
            batch.records.push(line(id, &text, 1));
        }
        let mut touched = Touched::new();
        put(&sql, "claude:/j", "claude", "/a", &batch, 0, &mut touched).unwrap();
        sum(&sql, &touched).unwrap();
        for (since, until) in [
            (0, 40 * HOUR),
            (1, 40 * HOUR + 1),
            (HOUR / 2, HOUR / 2 + 60_000),
            (HOUR - 1, 3 * HOUR),
            (5 * HOUR + 7, 29 * HOUR - 7),
        ] {
            let (since, until) = (first + since, first + until);
            let whole = (0..300)
                .filter(|id| (since..until).contains(&(first + id * 11 * 60_000)))
                .count();
            let (total, ..) = view(&sql, &[source()], since, until, &By::Nothing).unwrap();
            assert_eq!(total.requests, whole as u64, "{since} {until}");
        }
        // The file is replaced by one line: the hours it had go.
        batch.records.truncate(1);
        batch.reset = true;
        let mut touched = Touched::new();
        put(&sql, "claude:/j", "claude", "/a", &batch, 0, &mut touched).unwrap();
        sum(&sql, &touched).unwrap();
        let (total, ..) = view(&sql, &[source()], first, first + 9 * DAY, &By::Nothing).unwrap();
        assert_eq!(total.requests, 1);
    }
}
