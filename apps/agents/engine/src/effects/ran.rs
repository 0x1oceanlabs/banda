//! Which account and Task each session ran for, as Usage counts it (ADR
//! 0216): a turn says it as its session opens ([`Session::ran`]), and here
//! is what the turns from before say.
//!
//! [`Session::ran`]: crate::acp::Session::ran

use crate::acp::Evidence;
use crate::model::ThreadId;
use crate::store;
use banda_harnesses::{Harnesses, usage::Ran};
use banda_kernel::{Error, ModuleProject, ProjectId};
use rusqlite::Connection;

/// How far back Usage can look.
const KEPT: i64 = 92 * 86_400_000;

/// Says what the Project's turns so far ran on, each time it opens: Usage
/// keeps only what it did not know, as of an engine that went before it
/// was told.
pub async fn say(project: &ModuleProject, harnesses: &Harnesses) -> Result<(), Error> {
    let (list, id) = (harnesses.clone(), project.id());
    let since = banda_kernel::now_ms() - KEPT;
    let ran = project
        .read(move |sql| before(sql, &list, id, since))
        .await?;
    ran.into_iter().for_each(|ran| harnesses.ran(ran));
    Ok(())
}

/// The sessions the turns since `since` ran in, as far as their Threads
/// still have them: one a rewind left is not theirs to name any more.
fn before(
    sql: &Connection,
    harnesses: &Harnesses,
    project: ProjectId,
    since: i64,
) -> Result<Vec<Ran>, Error> {
    let mut found: Vec<Ran> = Vec::new();
    let mut of: Option<(ThreadId, Vec<Evidence>)> = None;
    for (thread, account, since) in store::ran_since(sql, since)? {
        if of.as_ref().is_none_or(|(read, _)| *read != thread) {
            let now = store::evidence::<Evidence>(sql, thread)?;
            let earlier = store::sessions::<Evidence>(sql, thread)?;
            of = Some((
                thread,
                now.into_iter().chain(earlier.into_values()).collect(),
            ));
        }
        let sessions = of.as_ref().map_or(&[][..], |(_, sessions)| sessions);
        let Some(session) = session(harnesses, &account, sessions) else {
            continue;
        };
        let ran = Ran {
            account,
            session: session.to_owned(),
            project,
            task: Some(thread.to_string()),
            since,
        };
        let same = |last: &Ran| {
            (&last.session, &last.account, &last.task) == (&ran.session, &ran.account, &ran.task)
        };
        if !found.last().is_some_and(same) {
            found.push(ran);
        }
    }
    Ok(found)
}

/// The one of a Thread's sessions a turn on `account` ran in: its own, or
/// one another account of the same Harness opened (ADR 0078, decision 4).
/// Of an account that is gone only the first can be told, or the only one.
fn session<'a>(harnesses: &Harnesses, account: &str, sessions: &'a [Evidence]) -> Option<&'a str> {
    let entry = harnesses.find(account);
    let kin = |one: &&Evidence| {
        let entry = entry.as_ref();
        entry
            .zip(harnesses.find(one.harness()))
            .is_some_and(|(on, opened)| opened.shares_sessions(on))
    };
    (sessions.iter().find(|one| one.harness() == account))
        .or_else(|| sessions.iter().find(kin))
        .or_else(|| {
            sessions
                .first()
                .filter(|_| entry.is_none() && sessions.len() == 1)
        })
        .map(Evidence::session)
}
