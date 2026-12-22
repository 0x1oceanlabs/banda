use super::files::{Batch, Cursor};
use super::journal::{Record, timestamp};
use super::model::{UsageRead, UsageRow, UsageTotal};
use super::{DAY, Source, prices};
use crate::module::Fact;
use banda_kernel::{Error, ModuleProject, Participant};
use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use rusqlite::{Connection, OptionalExtension};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashSet};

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

pub(super) async fn cursor(
    project: &ModuleProject,
    source: String,
    path: String,
) -> Result<Cursor, Error> {
    project
        .read(move |sql| {
            let text: Option<String> = sql
                .query_row(
                    "SELECT cursor FROM harnesses_usage_files WHERE source=?1 AND path=?2",
                    (&source, &path),
                    |r| r.get(0),
                )
                .optional()?;
            Ok(text
                .and_then(|text| serde_json::from_str(&text).ok())
                .unwrap_or_default())
        })
        .await
}

pub(super) async fn keep(
    project: &ModuleProject,
    source: String,
    path: String,
    batch: Batch,
    cutoff: i64,
) -> Result<(), Error> {
    let owner = Participant::Person(project.owner());
    project.write(move |tx| {
        let sql=tx.sql();
        let mut changed=0;
        if batch.reset {
            changed+=sql.execute("DELETE FROM harnesses_usage_records WHERE source=?1 AND path=?2",(&source,&path))?;
        }
        for record in batch.records {
            let Some(time)=timestamp(&record.timestamp) else { continue; };
            if time < cutoff || time > banda_kernel::now_ms()+DAY { continue; }
            let t=&record.tokens;
            let weight=t.input.saturating_add(t.cache_read).saturating_add(t.cache_write).saturating_add(t.output).min(i64::MAX as u64) as i64;
            let text=serde_json::to_string(&record)?;
            changed+=sql.execute("INSERT INTO harnesses_usage_records(source,path,key,time,weight,record) VALUES(?1,?2,?3,?4,?5,?6)
                ON CONFLICT(source,path,key) DO UPDATE SET time=MIN(time,excluded.time),weight=excluded.weight,record=excluded.record
                WHERE excluded.weight>=weight AND excluded.record<>record",rusqlite::params![source,path,record.key,time,weight,text])?;
        }
        sql.execute("INSERT INTO harnesses_usage_files(source,path,cursor) VALUES(?1,?2,?3)
            ON CONFLICT(source,path) DO UPDATE SET cursor=excluded.cursor",(&source,&path,serde_json::to_string(&batch.cursor)?))?;
        if changed>0 { tx.say(&Fact::UsageChanged,None,owner)?; }
        Ok(())
    }).await
}

pub(super) async fn read_done(
    project: &ModuleProject,
    source: String,
    problems: Vec<String>,
) -> Result<(), Error> {
    let owner = Participant::Person(project.owner());
    project
        .write(move |tx| {
            tx.sql().execute(
                "INSERT INTO harnesses_usage_reads(source,read_at,problems) VALUES(?1,?2,?3)
            ON CONFLICT(source) DO UPDATE SET read_at=excluded.read_at,problems=excluded.problems",
                (
                    &source,
                    banda_kernel::now_ms(),
                    serde_json::to_string(&problems)?,
                ),
            )?;
            tx.say(&Fact::UsageChanged, None, owner)?;
            Ok(())
        })
        .await
}

pub(super) async fn prune(project: &ModuleProject, cutoff: i64) -> Result<(), Error> {
    project
        .write(move |tx| {
            tx.sql().execute(
                "DELETE FROM harnesses_usage_records WHERE time<?1",
                [cutoff],
            )?;
            Ok(())
        })
        .await
}

#[derive(Default)]
struct Sum {
    total: UsageTotal,
    sessions: HashSet<(String, String)>,
}
impl Sum {
    fn add(&mut self, source: &str, record: &Record) {
        let total = &mut self.total;
        let t = &record.tokens;
        total.tokens.input = total.tokens.input.saturating_add(t.input);
        total.tokens.cache_read = total.tokens.cache_read.saturating_add(t.cache_read);
        total.tokens.cache_write = total.tokens.cache_write.saturating_add(t.cache_write);
        total.tokens.output = total.tokens.output.saturating_add(t.output);
        self.sessions
            .insert((source.into(), record.session.clone()));
        if record.prompt {
            total.prompts += 1;
        } else {
            total.requests += 1;
            if let Some(cost) = prices::cost(record) {
                total.cost_usd += cost;
            } else {
                total.unpriced += 1;
            }
        }
    }
    fn finish(mut self) -> UsageTotal {
        self.total.sessions = self.sessions.len() as u64;
        self.total
    }
}

// These are equality keys only (ADR 0213). Neither a journal path nor
// an Account ID can identify a copy. Scope sessions by provider and
// records by session. Keep 128 bits and send no raw journal IDs.
fn opaque(scope: &str, value: &str) -> String {
    let digest = Sha256::new()
        .chain_update(scope)
        .chain_update([0])
        .chain_update(value)
        .finalize();
    URL_SAFE_NO_PAD.encode(&digest[..16])
}

pub(crate) fn session_key(value: &str) -> bool {
    value.len() == 22 && URL_SAFE_NO_PAD.decode(value).is_ok()
}

#[derive(Eq, PartialEq, Ord, PartialOrd)]
struct Group {
    day: i64,
    harness: String,
    model: String,
    session: Option<String>,
    record: Option<String>,
}

pub(super) type View = (UsageTotal, Vec<UsageRow>, Vec<UsageRead>);
pub(super) fn view(
    sql: &Connection,
    sources: &[Source],
    since: i64,
    until: i64,
    split: Option<&HashSet<String>>,
) -> Result<View, Error> {
    let ids: Vec<&str> = sources.iter().map(|s| s.id.as_str()).collect();
    let names: BTreeMap<&str, &Source> = sources.iter().map(|s| (s.id.as_str(), s)).collect();
    // Copies and resumed journals can repeat records. Keep one per
    // source/key, choosing the fullest copy of a streaming message.
    let mut query=sql.prepare("WITH ranked AS (
        SELECT source,time,record,ROW_NUMBER() OVER(PARTITION BY source,key ORDER BY weight DESC,path) AS rank
        FROM harnesses_usage_records WHERE source IN (SELECT value FROM json_each(?1)) AND time>=?2 AND time<?3
    ) SELECT source,time,record FROM ranked WHERE rank=1")?;
    let mut cursor = query.query(rusqlite::params![
        serde_json::to_string(&ids)?,
        since,
        until
    ])?;
    let mut all = Sum::default();
    let mut by: BTreeMap<Group, Sum> = BTreeMap::new();
    while let Some(row) = cursor.next()? {
        let source: String = row.get(0)?;
        let time: i64 = row.get(1)?;
        let record: Record = serde_json::from_str(&row.get::<_, String>(2)?)?;
        let entry = names[source.as_str()];
        let mut group = Group {
            day: time.div_euclid(DAY) * DAY,
            harness: entry.harness.clone(),
            model: record.model.clone(),
            session: None,
            record: None,
        };
        if let Some(keys) = split {
            let session = opaque(entry.provider, &record.session);
            if !keys.is_empty() {
                if !keys.contains(&session) {
                    continue;
                }
                group.record = Some(opaque(&session, &record.copy_key()));
            }
            group.session = Some(session);
        }
        all.add(&source, &record);
        by.entry(group).or_default().add(&source, &record);
    }
    let rows = by
        .into_iter()
        .map(|(group, sum)| UsageRow {
            day: group.day,
            harness: group.harness,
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
        reads.push(UsageRead {
            harness: source.harness.clone(),
            name: source.name.clone(),
            read_at,
            problems,
        });
    }
    Ok((all.finish(), rows, reads))
}
