//! What waits for an older machine holds until it is newer (ADR 0183,
//! decision 5). An effect a machine of the network refused, its Banda
//! older than the command, ends its run as [`Outcome::Held`]: it stays
//! pending, due never, counting no try, by that machine's host key and
//! the version it said, and holds back no other effect of its key. As
//! that machine says another version ([`Kernel::machine_said`]) it wakes,
//! its deadline counted from then; once that machine is in the network
//! no more ([`Kernel::others_are`]) it ends as not delivered.
//!
//! A later effect of the same key may ask to wait behind it
//! ([`Outcome::Behind`], [`behind`]): the kernel holds back none that
//! does not ask.
//!
//! [`Outcome::Held`]: crate::Outcome::Held
//! [`Outcome::Behind`]: crate::Outcome::Behind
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

/// When a new or woken effect is due: at once, by any clock. A wall clock
/// that steps back would otherwise hold it until it caught up (#3543).
pub(crate) const AT_ONCE: i64 = 0;

/// What a held effect ends as, its [`Settled::Failed`] reason, once its
/// machine is in the network no more.
pub const LEFT: &str = "the machine it was held for is in your network no more";

/// What holding writes on an effect that runs, whoever it is held for,
/// with [`NEVER`] bound first: pending, due never, counting no try.
const AT_REST: &str = "state = 'pending', boot = NULL, lease_until = NULL, attempts = 0,
     late_from = NULL, next_at = ?1";

/// Holds the effect `claim` holds for `older`, if that claim still holds
/// it.
pub(crate) fn hold(sql: &Connection, claim: Claim, older: &Older) -> Result<bool, Error> {
    Ok(sql.execute(
        &format!(
            "UPDATE kernel_outbox SET {AT_REST}, error = ?2, held_host = ?3, held_version = ?4
             WHERE id = ?5 AND claim = ?6 AND state = 'running'"
        ),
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

/// Holds the effect `claim` holds as the nearest held one before it of
/// its module and key is held: for that one's machine and version, with
/// its words. So it is a held effect like any other, which [`wake`] and
/// [`let_go`] take with it. False, writing nothing, where none is held
/// before it, or that claim holds it no more. One statement finds and
/// writes: none is held for a version its machine said since.
pub(crate) fn behind(sql: &Connection, claim: Claim) -> Result<bool, Error> {
    Ok(sql.execute(
        &format!(
            "UPDATE kernel_outbox SET {AT_REST}, error = held.error,
               held_host = held.held_host, held_version = held.held_version
             FROM (SELECT p.error, p.held_host, p.held_version
                   FROM kernel_outbox p JOIN kernel_outbox o
                     ON p.module = o.module AND p.key = o.key AND p.id < o.id
                   WHERE o.id = ?2 AND p.state = 'pending' AND p.held_host IS NOT NULL
                   ORDER BY p.id DESC LIMIT 1) AS held
             WHERE kernel_outbox.id = ?2 AND kernel_outbox.claim = ?3
               AND kernel_outbox.state = 'running'"
        ),
        params![NEVER, claim.effect, claim.token],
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
        "UPDATE kernel_outbox SET next_at = ?4, woke_at = ?1, held_host = NULL, held_version = NULL
         WHERE state = 'pending' AND held_host = ?2 AND held_version IS NOT ?3",
        params![now, host_key, version, AT_ONCE],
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
    use super::{AT_ONCE, NEVER, behind, woken};
    use crate::outbox::{CLAIMED, Claim, Retry, next_due, read_claimed};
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
        assert_eq!(due(), Some(AT_ONCE));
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

    /// An effect of `module` and `key` at rest, after two tries: pending
    /// and held for `host` at 0.2690.0, or running under its first claim.
    fn queued(sql: &Connection, module: &str, key: &str, host: Option<&str>) -> Claim {
        let (state, next_at) = host.map_or(("running", 0), |_| ("pending", NEVER));
        sql.execute(
            "INSERT INTO kernel_outbox (module, kind, key, payload, state, next_at, created_at,
               claim, attempts, error, held_host, held_version)
             VALUES (?1, 'ask', ?2, '{}', ?3, ?4, 0, 1, 2, ?5 || ' is older', ?5, ?6)",
            rusqlite::params![module, key, state, next_at, host, host.map(|_| "0.2690.0")],
        )
        .unwrap();
        Claim {
            effect: sql.last_insert_rowid(),
            token: 1,
        }
    }

    /// For whom the effect of `claim` is held, when it is due and how
    /// many tries it counts.
    fn held_for(sql: &Connection, claim: Claim) -> (Option<String>, i64, u32) {
        sql.query_row(
            "SELECT held_host, next_at, attempts FROM kernel_outbox WHERE id = ?1",
            [claim.effect],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .unwrap()
    }

    #[test]
    fn an_effect_behind_holds_as_the_nearest_held_one_before_it_of_its_key() {
        let mut sql = Connection::open_in_memory().unwrap();
        migrate(&mut sql, KERNEL, KERNEL_MIGRATIONS).unwrap();
        queued(&sql, "notes", "a", Some("mac"));
        queued(&sql, "notes", "a", Some("devbox"));
        // Not one of another key, of another module, or after it.
        queued(&sql, "notes", "b", Some("b"));
        queued(&sql, "posts", "a", Some("posts"));
        let asks = queued(&sql, "notes", "a", None);
        queued(&sql, "notes", "a", Some("later"));

        // A claim that holds it no more writes nothing.
        let late = Claim { token: 2, ..asks };
        assert!(!behind(&sql, late).unwrap());
        assert_eq!(held_for(&sql, asks), (None, 0, 2));
        assert!(behind(&sql, asks).unwrap());
        assert_eq!(held_for(&sql, asks), (Some("devbox".to_owned()), NEVER, 0));
        let words = sql.query_row(
            "SELECT error FROM kernel_outbox WHERE id = ?1",
            [asks.effect],
            |row| row.get::<_, String>(0),
        );
        assert_eq!(words.unwrap(), "devbox is older");
        // Held, it is running no more: asked again, nothing is written.
        assert!(!behind(&sql, asks).unwrap());
        // Held, it is one to wait behind, and wakes with the one it is
        // behind: the next one then holds as the nearest still held.
        let next = queued(&sql, "notes", "a", None);
        sql.execute("DELETE FROM kernel_outbox WHERE held_host = 'later'", [])
            .unwrap();
        assert!(behind(&sql, next).unwrap());
        assert_eq!(held_for(&sql, next).0, Some("devbox".to_owned()));
        assert_eq!(woken(&sql, 7, "devbox", "0.2700.0").unwrap(), 3);
        assert_eq!(held_for(&sql, asks), (None, AT_ONCE, 0));
        let last = queued(&sql, "notes", "a", None);
        assert!(behind(&sql, last).unwrap());
        assert_eq!(held_for(&sql, last).0, Some("mac".to_owned()));
    }

    #[test]
    fn an_effect_behind_one_that_just_woke_is_not_held() {
        let mut sql = Connection::open_in_memory().unwrap();
        migrate(&mut sql, KERNEL, KERNEL_MIGRATIONS).unwrap();
        queued(&sql, "notes", "a", Some("devbox"));
        let asks = queued(&sql, "notes", "a", None);
        assert_eq!(woken(&sql, 7, "devbox", "0.2700.0").unwrap(), 1);
        assert!(!behind(&sql, asks).unwrap());
        assert_eq!(held_for(&sql, asks), (None, 0, 2));
    }
}
