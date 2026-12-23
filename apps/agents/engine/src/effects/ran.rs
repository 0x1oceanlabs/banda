//! Which account and Task each session ran for, as Usage counts it (ADR
//! 0216): a turn says it as its session opens ([`Session::ran`]), and here
//! is what the turns from before say.

use crate::acp::{Evidence, Session};
use crate::model::ThreadId;
use crate::store;
use banda_harnesses::Harnesses;
use banda_harnesses::usage::{self, Ran};
use banda_kernel::{Error, ModuleProject, ProjectId};
use rusqlite::Connection;

/// What a run apart from every turn tells Usage as its session opens.
pub fn told(
    harnesses: &Harnesses,
    project: &ModuleProject,
    task: Option<ThreadId>,
) -> impl FnOnce(&Session) + use<> {
    let (harnesses, project) = (harnesses.clone(), project.id());
    move |session| harnesses.ran(session.ran(project, task))
}

/// Says what the Project's turns so far ran on, each time it opens and
/// without its waiting: Usage keeps only what it did not know, as of an
/// engine that went before it was told.
pub fn say(project: &ModuleProject, harnesses: &Harnesses) {
    let (project, harnesses) = (project.downgrade(), harnesses.clone());
    let telling = harnesses.tells();
    tokio::spawn(async move {
        let _telling = telling;
        let Some(project) = project.upgrade() else {
            return;
        };
        let (list, id) = (harnesses.clone(), project.id());
        let since = banda_kernel::now_ms() - usage::KEEP;
        let ran = project.read(move |sql| before(sql, &list, id, since));
        match ran.await {
            Ok(ran) => ran.into_iter().for_each(|ran| harnesses.ran(ran)),
            Err(error) => tracing::warn!(%error, "whose sessions ran before was not told"),
        }
    });
}

/// The sessions the turns since `since` ran in, as far as their Threads
/// still have them: one a rewind left is not theirs to name any more.
fn before(
    sql: &Connection,
    harnesses: &Harnesses,
    project: ProjectId,
    since: i64,
) -> Result<Vec<Ran>, Error> {
    let mut found = Vec::new();
    let turns = store::ran_since(sql, since)?;
    for of_one in turns.chunk_by(|a, b| a.thread == b.thread) {
        let (thread, forked) = (of_one[0].thread, of_one[0].forked);
        let now = store::evidence::<Evidence>(sql, thread)?;
        let earlier = store::sessions::<Evidence>(sql, thread)?;
        // A fork not prompted yet names the session of the Task it is of,
        // whose turns it has too.
        let own = |one: &Evidence| !(forked && one.forks());
        let all = now.into_iter().chain(earlier.into_values());
        let sessions: Vec<Evidence> = all.filter(own).collect();
        for on_one in of_one.chunk_by(|a, b| a.account == b.account) {
            let first = &on_one[0];
            let Some(session) = session(harnesses, &first.account, &sessions) else {
                continue;
            };
            found.push(Ran {
                account: first.account.clone(),
                session: session.to_owned(),
                project,
                task: Some(thread.to_string()),
                since: first.since,
            });
        }
    }
    Ok(found)
}

/// The one of a Thread's sessions a turn on `account` ran in: its own, or
/// one another account of the same Harness opened (ADR 0078, decision 4).
/// Of an account that is gone only the first can be told, or the only one.
fn session<'a>(harnesses: &Harnesses, account: &str, sessions: &'a [Evidence]) -> Option<&'a str> {
    // Finding an entry looks at the file of them: only where it must.
    let shared = || {
        let Some(entry) = harnesses.find(account) else {
            return sessions.first().filter(|_| sessions.len() == 1);
        };
        let kin = |one: &&Evidence| {
            let opened = harnesses.find(one.harness());
            opened.is_some_and(|opened| opened.shares_sessions(&entry))
        };
        sessions.iter().find(kin)
    };
    (sessions.iter().find(|one| one.harness() == account))
        .or_else(shared)
        .map(Evidence::session)
}
