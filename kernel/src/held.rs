//! What waits for an older machine holds until it is newer (ADR 0183,
//! decision 5). An effect a machine of the network refused, its Banda
//! older than the command, ends its run as [`Outcome::Held`]: it stays
//! pending, due never, counting no try, by that machine's host key and
//! the version it said, and holds back no other effect of its key. As
//! that machine says another version ([`Kernel::machine_said`]) it wakes,
//! its deadline counted from then; once that machine is in the network
//! no more ([`Kernel::others_are`]) it ends as not delivered.
//!
//! [`Outcome::Held`]: crate::Outcome::Held
//! [`Kernel::machine_said`]: crate::Kernel::machine_said
//! [`Kernel::others_are`]: crate::Kernel::others_are

use crate::outbox::{CLAIMED, Claim, Settled, kept_of, read_claimed, settle, take};
use crate::project::Project;
use crate::store::KERNEL;
use crate::{Error, Older};
use rusqlite::{Connection, params};
use std::sync::Arc;

/// When a held effect is due: never, until it wakes.
const NEVER: i64 = i64::MAX;

/// What a held effect ends as, its [`Settled::Failed`] reason, once its
/// machine is in the network no more.
pub const LEFT: &str = "the machine it was held for is in your network no more";

/// Holds the effect `claim` holds for `older`, if that claim still holds
/// it.
pub(crate) fn hold(sql: &Connection, claim: Claim, older: &Older) -> Result<bool, Error> {
    Ok(sql.execute(
        "UPDATE kernel_outbox SET state = 'pending', boot = NULL, lease_until = NULL,
           attempts = 0, late_from = NULL, next_at = ?1, error = ?2, held_host = ?3,
           held_version = ?4
         WHERE id = ?5 AND claim = ?6 AND state = 'running'",
        params![
            NEVER,
            older.words(),
            older.host_key,
            older.version,
            claim.effect,
            claim.token
        ],
    )? == 1)
}

/// Wakes the effects of `project` held for the machine of `host_key`
/// under a version other than `version`, which that machine says now.
/// It writes only where it finds one. How many woke.
pub(crate) async fn wake(
    project: &Arc<Project>,
    host_key: &str,
    version: &str,
) -> Result<usize, Error> {
    let (host_key, version) = (host_key.to_owned(), version.to_owned());
    let (host, said) = (host_key.clone(), version.clone());
    let any = (project.store())
        .read(move |sql| {
            Ok(sql.query_row(
                "SELECT EXISTS (SELECT 1 FROM kernel_outbox
                   WHERE held_host = ?1 AND held_version IS NOT ?2 AND state = 'pending')",
                params![host, said],
                |row| row.get::<_, bool>(0),
            )?)
        })
        .await?;
    if !any {
        return Ok(0);
    }
    let woke = (project.store())
        .write(KERNEL, move |tx| {
            let now = tx.now();
            woken(&tx.kernel(), now, &host_key, &version)
        })
        .await?;
    if woke > 0 {
        project.store().outbox_signal().notify_one();
    }
    Ok(woke)
}

/// What [`wake`] writes, at `now`.
fn woken(sql: &Connection, now: i64, host_key: &str, version: &str) -> Result<usize, Error> {
    Ok(sql.execute(
        "UPDATE kernel_outbox SET next_at = ?1, woke_at = ?1, held_host = NULL, held_version = NULL
         WHERE state = 'pending' AND held_host = ?2 AND held_version IS NOT ?3",
        params![now, host_key, version],
    )?)
}

/// The held effects of machines not among `others`, a JSON list of host
/// keys, whose module goes by `kept` at rest.
const GONE: &str = "o.state = 'pending' AND o.held_host IS NOT NULL
     AND o.held_host NOT IN (SELECT value FROM json_each(?1))";

/// Ends as failed, by its module, each effect of `project` held for a
/// machine whose host key is not among `others`, the network's other
/// machines now as a JSON list. It writes only for a module it finds one
/// of. How many ended.
pub(crate) async fn let_go(project: &Arc<Project>, others: String) -> Result<usize, Error> {
    let listed = others.clone();
    let modules: Vec<String> = (project.store())
        .read(move |sql| {
            let mut statement = sql.prepare(&format!(
                "SELECT DISTINCT o.module FROM kernel_outbox o WHERE {GONE}"
            ))?;
            let rows = statement.query_map(params![listed], |row| row.get(0))?;
            Ok(rows.collect::<rusqlite::Result<_>>()?)
        })
        .await?;
    let boot = project.boot().id().to_owned();
    let mut ended = 0;
    for module in project.modules().iter() {
        let kept = kept_of(&**module);
        if !modules.iter().any(|one| one == kept) {
            continue;
        }
        let (others, boot, of) = (others.clone(), boot.clone(), module.clone());
        ended += (project.store())
            .write(module.name(), move |tx| {
                let mut gone = {
                    let sql = tx.kernel();
                    let mut statement = sql.prepare(&format!(
                        "SELECT {CLAIMED} FROM kernel_outbox o
                         WHERE {GONE} AND o.module = ?2 ORDER BY o.id"
                    ))?;
                    let rows = statement.query_map(params![others, kept], read_claimed)?;
                    rows.collect::<rusqlite::Result<Vec<_>>>()?
                };
                let mut ended = 0;
                for claimed in &mut gone {
                    take(&tx.kernel(), claimed, &boot)?;
                    let left = Settled::Failed(LEFT.to_owned());
                    ended += usize::from(settle(tx, &*of, claimed, left)?);
                }
                Ok(ended)
            })
            .await?;
    }
    if ended > 0 {
        project.store().outbox_signal().notify_one();
    }
    Ok(ended)
}

#[cfg(test)]
mod tests {
    use super::{NEVER, woken};
    use crate::outbox::{CLAIMED, Retry, next_due, read_claimed};
    use crate::store::{KERNEL, KERNEL_MIGRATIONS, migrate};
    use rusqlite::Connection;
    use std::time::Duration;

    #[test]
    fn a_held_effect_is_never_due_and_counts_its_deadline_from_when_it_woke() {
        let mut sql = Connection::open_in_memory().unwrap();
        migrate(&mut sql, KERNEL, KERNEL_MIGRATIONS).unwrap();
        // Queued a day ago, and held since for devbox at its version.
        let (day, now) = (24 * 3600 * 1000, 100 * 24 * 3600 * 1000);
        sql.execute(
            "INSERT INTO kernel_outbox (module, kind, key, payload, state, next_at, created_at,
               held_host, held_version)
             VALUES ('notes', 'ask', 'a', '{}', 'pending', ?1, ?2, 'devbox', '0.2690.0')",
            rusqlite::params![NEVER, now - day],
        )
        .unwrap();
        let due = || next_due(&sql, "this boot", now, r#"["notes"]"#).unwrap().0;
        assert_eq!(due(), None);
        assert_eq!(woken(&sql, now, "devbox", "0.2690.0").unwrap(), 0);
        assert_eq!(woken(&sql, now, "mac", "0.2700.0").unwrap(), 0);
        assert_eq!(woken(&sql, now, "devbox", "0.2700.0").unwrap(), 1);
        assert_eq!(due(), Some(now));
        // A ten-minute deadline counts from now, not from a day ago: it
        // is not late at its first try.
        let claimed = sql
            .query_row(
                &format!("SELECT {CLAIMED} FROM kernel_outbox o"),
                [],
                read_claimed,
            )
            .unwrap();
        assert_eq!(claimed.queued, now);
        let retry = Retry::within(Duration::from_secs(600));
        assert_eq!(retry.late_from(None, 0, claimed.queued, now + 1), None);
    }
}
