//! Whose usage a session is. A journal names its session, not the account
//! it ran on, and several accounts can keep one folder of journals. Banda
//! knows what it ran: the parts that start sessions say so
//! ([`crate::Harnesses::ran`]), and a view asks here. So what comes to be
//! known late, as of the Tasks from before, needs no counting anew.
use super::store::digest;
use crate::Harness;
use crate::kinds::Kind;
use banda_kernel::{Error, ModuleProject, ProjectId};
use rusqlite::{Connection, OptionalExtension, params};
use std::collections::HashMap;
use std::rc::Rc;

/// A run says who has the session from then on, and is written only where
/// that changes. A sub-agent's session of its own is its root's, or its
/// parent's. The hours are summed again, as a session copied into another
/// account's folder counts once now.
pub(crate) const RUNS: &str = "
CREATE TABLE harnesses_usage_runs (
 session BLOB NOT NULL, since INTEGER NOT NULL, account TEXT NOT NULL, project TEXT NOT NULL, task TEXT,
 PRIMARY KEY (session,since)
) WITHOUT ROWID;
CREATE TABLE harnesses_usage_roots (session BLOB PRIMARY KEY, root BLOB NOT NULL) WITHOUT ROWID;
DELETE FROM harnesses_usage_priced;
";

/// How many sub-agents one can be under.
const DEEPEST: usize = 16;

/// A session Banda opened or went on with, from `since` on.
#[derive(Clone, Debug, PartialEq)]
pub struct Ran {
    /// The Harness entry it ran on.
    pub account: String,
    /// The session, as its Harness names it.
    pub session: String,
    /// The Project it ran for, and its Task if it had one.
    pub project: ProjectId,
    pub task: Option<String>,
    pub since: i64,
}

/// Keeps what was said of the sessions Banda ran. Whether a view can now
/// say more.
pub(super) async fn keep(
    project: &ModuleProject,
    harnesses: &[Harness],
    said: &[Ran],
) -> Result<bool, Error> {
    if said.is_empty() {
        return Ok(false);
    }
    let said: Vec<(Vec<&str>, Ran)> = said
        .iter()
        .map(|ran| (providers(harnesses, &ran.account), ran.clone()))
        .collect();
    project
        .write(move |tx| {
            let mut changed = false;
            for (providers, ran) in &said {
                for provider in providers {
                    changed |= enter(tx.sql(), &digest(provider, &ran.session), ran)?;
                }
            }
            Ok(changed)
        })
        .await
}

/// The Harness `account` runs; of an entry that is gone, each that keeps
/// journals, as their sessions' IDs are never the same.
fn providers(harnesses: &[Harness], account: &str) -> Vec<&'static str> {
    let entry = harnesses.iter().find(|h| h.id == account);
    match entry.and_then(Kind::of) {
        Some(kind) => vec![kind.row().id],
        None => Kind::ALL
            .into_iter()
            .map(Kind::row)
            .filter(|row| row.journals.is_some())
            .map(|row| row.id)
            .collect(),
    }
}

fn enter(sql: &Connection, session: &[u8], ran: &Ran) -> Result<bool, Error> {
    let project = ran.project.to_string();
    let same = sql
        .prepare_cached(
            "SELECT account=?3 AND project=?4 AND task IS ?5 FROM harnesses_usage_runs
             WHERE session=?1 AND since<=?2 ORDER BY since DESC LIMIT 1",
        )?
        .query_row(
            params![session, ran.since, ran.account, project, ran.task],
            |r| r.get(0),
        )
        .optional()?;
    if same == Some(true) {
        return Ok(false);
    }
    let kept = sql
        .prepare_cached("INSERT OR IGNORE INTO harnesses_usage_runs VALUES(?1,?2,?3,?4,?5)")?
        .execute(params![session, ran.since, ran.account, project, ran.task])?;
    Ok(kept > 0)
}

/// A journal said its session is a sub-agent's of `root`. Whether that is
/// news.
pub(super) fn root(sql: &Connection, session: &[u8], root: &[u8]) -> Result<bool, Error> {
    let kept = sql
        .prepare_cached("INSERT OR IGNORE INTO harnesses_usage_roots VALUES(?1,?2)")?
        .execute([session, root])?;
    Ok(kept > 0)
}

/// Lets go of what no counter is left of.
pub(super) fn prune(sql: &Connection, cutoff: i64) -> Result<(), Error> {
    let counted = "(SELECT 1 FROM harnesses_usage_hours h WHERE h.session=";
    sql.execute_batch(&format!(
        "DELETE FROM harnesses_usage_runs WHERE since<{cutoff}
          AND NOT EXISTS {counted} harnesses_usage_runs.session)
          AND NOT EXISTS (SELECT 1 FROM harnesses_usage_roots r WHERE r.root=harnesses_usage_runs.session);
         DELETE FROM harnesses_usage_roots WHERE NOT EXISTS {counted} harnesses_usage_roots.session);"
    ))?;
    Ok(())
}

/// Who had a session from `since` on.
pub(super) struct Run {
    pub since: i64,
    pub account: String,
    pub project: String,
    pub task: Option<String>,
}

/// One session's runs, in order.
#[derive(Clone)]
pub(super) struct Runs(Rc<[Run]>);

impl Runs {
    /// Whose the session was at `at`. What came before the first run
    /// Banda knows of is that one's too.
    pub fn at(&self, at: i64) -> Option<&Run> {
        let after = self.0.partition_point(|run| run.since <= at);
        self.0.get(after.saturating_sub(1))
    }

    /// Whether the session changes hands inside the interval.
    pub fn change(&self, from: i64, to: i64) -> bool {
        let mut later = self.0.iter().skip(1);
        later.any(|run| from < run.since && run.since < to)
    }
}

/// The runs of the sessions a view meets, each read once.
pub(super) struct Known<'a> {
    sql: &'a Connection,
    read: HashMap<Vec<u8>, Runs>,
}

impl<'a> Known<'a> {
    pub fn new(sql: &'a Connection) -> Self {
        let read = HashMap::new();
        Self { sql, read }
    }

    pub fn of(&mut self, session: &[u8]) -> Result<Runs, Error> {
        if let Some(runs) = self.read.get(session) {
            return Ok(runs.clone());
        }
        let mut runs = self.runs(session)?;
        let mut above = session.to_owned();
        // Older Codex names the parent alone: up from one to the next.
        for _ in 0..DEEPEST {
            if !runs.is_empty() {
                break;
            }
            let root: Option<Vec<u8>> = self
                .sql
                .prepare_cached("SELECT root FROM harnesses_usage_roots WHERE session=?1")?
                .query_row([&above], |r| r.get(0))
                .optional()?;
            let Some(root) = root else { break };
            runs = self.runs(&root)?;
            above = root;
        }
        let runs = Runs(runs.into());
        self.read.insert(session.to_owned(), runs.clone());
        Ok(runs)
    }

    fn runs(&self, session: &[u8]) -> Result<Vec<Run>, Error> {
        Ok(self
            .sql
            .prepare_cached(
                "SELECT since,account,project,task FROM harnesses_usage_runs
                 WHERE session=?1 ORDER BY since",
            )?
            .query_map([session], |r| {
                Ok(Run {
                    since: r.get(0)?,
                    account: r.get(1)?,
                    project: r.get(2)?,
                    task: r.get(3)?,
                })
            })?
            .collect::<Result<_, _>>()?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store() -> Connection {
        let sql = Connection::open_in_memory().unwrap();
        for step in [
            super::super::TABLES,
            super::super::REREAD_CODEX,
            super::super::HOURS,
            RUNS,
        ] {
            sql.execute_batch(step).unwrap();
        }
        sql
    }

    /// Older Codex names a sub-agent's parent alone, not the root above.
    #[test]
    fn a_sub_agents_sub_agent_is_its_roots_and_a_ring_ends() {
        let sql = store();
        let ran = Ran {
            account: "work".into(),
            session: "top".into(),
            project: ProjectId::new(),
            task: None,
            since: 5,
        };
        assert!(enter(&sql, b"top", &ran).unwrap());
        assert!(!enter(&sql, b"top", &ran).unwrap());
        for (sub, above) in [
            (b"mid", b"top"),
            (b"low", b"mid"),
            (b"one", b"two"),
            (b"two", b"one"),
        ] {
            root(&sql, sub, above).unwrap();
        }
        let mut known = Known::new(&sql);
        let runs = known.of(b"low").unwrap();
        assert_eq!(runs.at(9).unwrap().account, "work");
        assert!(known.of(b"one").unwrap().at(9).is_none());
    }
}
