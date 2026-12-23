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
    let mut said = said.to_vec();
    in_order(&mut said);
    let said: Vec<(Vec<&str>, Ran)> = said
        .into_iter()
        .map(|ran| (providers(harnesses, &ran.account), ran))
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

/// One put back after a failed write comes after what was said meanwhile,
/// and a run is kept only where it differs from the one before it.
fn in_order(said: &mut [Ran]) {
    said.sort_by_key(|ran| ran.since);
}

/// The Harness `account` runs; of an entry that is gone, each that keeps
/// journals, as their sessions' IDs are never the same.
fn providers(harnesses: &[Harness], account: &str) -> Vec<&'static str> {
    let entry = harnesses.iter().find(|h| h.id == account);
    match entry.and_then(Kind::of) {
        Some(kind) => vec![kind.id()],
        None => Kind::ALL
            .into_iter()
            .filter(|kind| kind.row().journals.is_some())
            .map(Kind::id)
            .collect(),
    }
}

/// Keeps a run where it differs from the one before it. Whose a session was
/// before the first run known is not told later: a Task that came from
/// another machine brings turns that name that machine's accounts.
fn enter(sql: &Connection, session: &[u8], ran: &Ran) -> Result<bool, Error> {
    let project = ran.project.to_string();
    let same: Option<bool> = sql
        .prepare_cached(
            "SELECT since>?2 OR account=?3 AND project=?4 AND task IS ?5 FROM harnesses_usage_runs
             WHERE session=?1 ORDER BY since>?2,since DESC LIMIT 1",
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

/// Lets go of what no counter is left of, nor of a sub-agent below it.
pub(super) fn prune(sql: &Connection, cutoff: i64) -> Result<(), Error> {
    let left = |table: &str| {
        format!(
            "NOT EXISTS (SELECT 1 FROM harnesses_usage_hours h WHERE h.session={table}.session)
             AND session NOT IN (SELECT root FROM harnesses_usage_roots)"
        )
    };
    sql.execute_batch(&format!(
        "DELETE FROM harnesses_usage_roots WHERE {};
         DELETE FROM harnesses_usage_runs WHERE since<{cutoff} AND {};",
        left("harnesses_usage_roots"),
        left("harnesses_usage_runs"),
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
pub(super) struct Runs(Vec<Run>);

/// A session's digest.
type Key = Vec<u8>;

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

/// Every run and root there is, for a view to look its sessions up in.
pub(super) struct Known {
    runs: HashMap<Key, Runs>,
    roots: HashMap<Key, Key>,
}

impl Known {
    pub fn read(sql: &Connection) -> Result<Self, Error> {
        let mut runs: HashMap<Key, Vec<Run>> = HashMap::new();
        let mut statement = sql.prepare_cached(
            "SELECT session,since,account,project,task FROM harnesses_usage_runs
             ORDER BY session,since",
        )?;
        let mut rows = statement.query([])?;
        while let Some(r) = rows.next()? {
            runs.entry(r.get(0)?).or_default().push(Run {
                since: r.get(1)?,
                account: r.get(2)?,
                project: r.get(3)?,
                task: r.get(4)?,
            });
        }
        let roots = sql
            .prepare_cached("SELECT session,root FROM harnesses_usage_roots")?
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<Result<_, _>>()?;
        let runs = runs.into_iter().map(|(key, runs)| (key, Runs(runs)));
        let runs = runs.collect();
        Ok(Self { runs, roots })
    }

    /// A session's runs, or those of the one it is a sub-agent's of. Older
    /// Codex names the parent alone: up from one to the next.
    pub fn of(&self, session: &[u8]) -> Option<&Runs> {
        let up = |at: &&[u8]| self.roots.get(*at).map(Vec::as_slice);
        std::iter::successors(Some(session), up)
            .take(DEEPEST)
            .find_map(|at| self.runs.get(at))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Older Codex names a sub-agent's parent alone, not the root above.
    #[test]
    fn a_sub_agents_sub_agent_is_its_roots_and_a_ring_ends() {
        let sql = super::super::store::emptied();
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
        let known = Known::read(&sql).unwrap();
        let runs = known.of(b"low").unwrap();
        assert_eq!(runs.at(9).unwrap().account, "work");
        assert!(known.of(b"one").is_none());
        // The link between the two stays as long as the lowest counts.
        sql.execute(
            "INSERT INTO harnesses_usage_hours VALUES(?1,0,'','',0,0,0,0,0,0,0,0)",
            [b"low"],
        )
        .unwrap();
        prune(&sql, 9).unwrap();
        let known = Known::read(&sql).unwrap();
        assert!(known.of(b"low").is_some());
    }

    /// What is put back after a failed write is said after a newer run.
    #[test]
    fn what_was_said_out_of_order_is_kept_in_order() {
        let project = ProjectId::new();
        let mut said = [5, 50, 35].map(|since| Ran {
            account: if since == 35 { "b" } else { "a" }.into(),
            session: "s".into(),
            project: project,
            task: None,
            since,
        });
        let sql = super::super::store::emptied();
        in_order(&mut said);
        for ran in &said {
            enter(&sql, b"s", ran).unwrap();
        }
        let known = Known::read(&sql).unwrap();
        let runs = known.of(b"s").unwrap();
        let whose = [6, 40, 60].map(|at| runs.at(at).unwrap().account.clone());
        assert_eq!(whose, ["a", "b", "a"]);
        let before = Ran {
            account: "theirs".into(),
            since: 1,
            ..said[0].clone()
        };
        assert!(!enter(&sql, b"s", &before).unwrap());
    }
}
