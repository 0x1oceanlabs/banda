//! What a Project's file carried of its outbox (ADR 0184, decision 6;
//! #3555): abandoned in the file, it runs where it was queued, and each
//! effect's module hears it as the file's Project opens. Of a file a Person
//! restored, and no move's, each module hears so first, as an effect of
//! the kernel's own word, [`RESTORED`] (#4767).

use super::{Claimed, Settled, claimed_where, find};
use crate::project::Project;
use crate::store::KERNEL;
use crate::{Error, Module};
use rusqlite::{Connection, params};
use std::sync::Arc;

/// Abandons every effect of a store's copy not run yet, as a Project's
/// file carries it (ADR 0184, decision 6): it runs where it was queued,
/// never again from the file. The copy is opened by no Project, so its
/// modules do not hear it there: it stays unsettled, with no
/// `settled_at`, and they hear it as the file's Project opens (#3555).
pub(crate) fn abandon_carried(store: &Connection) -> Result<usize, Error> {
    Ok(store.execute(
        "UPDATE kernel_outbox SET state = 'abandoned', lease_until = NULL,
           error = 'It was carried in a file: it runs where it was queued.'
         WHERE state IN ('pending', 'running')",
        [],
    )?)
}

/// The kind of the effect that says to a module that its Project was
/// restored ([`Module::settle`](crate::Module::settle)): no module queued
/// it, and it never runs.
const RESTORED: &str = "project.restored";

/// Says in a file's store, `store`, before its Project opens, that it was
/// restored, and whether `anew`, under an id of its own: once to each module the file holds
/// anything of, by the name its rows are kept under. What waits in its
/// outbox is abandoned, as in the copy the file was made of, whoever made it.
pub(crate) fn restored(store: &Connection, anew: bool) -> Result<(), Error> {
    abandon_carried(store)?;
    let payload = serde_json::json!({ "anew": anew }).to_string();
    store.execute(
        "INSERT INTO kernel_outbox (module, kind, key, payload, state, next_at, created_at, error)
         SELECT module, ?1, ?1, ?2, 'abandoned', ?3, ?3, 'The Project was restored from a file.'
         FROM (SELECT ledger AS module FROM kernel_migrations
               UNION SELECT module FROM kernel_outbox)
         WHERE module != ?4",
        params![RESTORED, payload, crate::now_ms(), KERNEL],
    )?;
    Ok(())
}

/// Has each of `modules`, which run in the Project or are about to, hear
/// what a Project's file abandoned of its effects, once: [`heard`] for
/// each of them, that it was restored the first. One that cannot write
/// that much is refused, and the file does not land, or the module stays
/// off: open, what the file carried would go on. Any other its module
/// cannot write, or whose module does not run here, stays unheard, for a
/// later open.
pub(crate) async fn hear(project: &Arc<Project>, modules: &[Arc<dyn Module>]) -> Result<(), Error> {
    let mut unheard = project.store().read(unheard).await?;
    unheard.sort_by_key(|claimed| claimed.effect.kind != RESTORED);
    for claimed in unheard {
        let (id, kept) = (claimed.effect.id, claimed.module.clone());
        let Some(module) = find(modules, &kept) else {
            if find(&project.modules(), &kept).is_none() {
                tracing::warn!(module = %kept, id, "an effect of a module this Project does not run stays unheard");
            }
            continue;
        };
        let restored = claimed.effect.kind == RESTORED;
        if let Err(error) = heard(project, module.clone(), claimed).await {
            if restored {
                return Err(error);
            }
            tracing::warn!(module = %kept, id, %error, "an effect its module cannot settle stays unheard");
        }
    }
    Ok(())
}

/// The effects abandoned whose modules have not heard it: those a
/// Project's file carried, which it abandons as it is made.
fn unheard(sql: &Connection) -> Result<Vec<Claimed>, Error> {
    claimed_where(sql, "o.state = 'abandoned' AND o.settled_at IS NULL", [])
}

/// Has `module`, of an effect abandoned in a Project's file, write what
/// that means here, once: it settles as the module hears it.
async fn heard(
    project: &Arc<Project>,
    module: Arc<dyn Module>,
    claimed: Claimed,
) -> Result<(), Error> {
    let id = claimed.effect.id;
    let written = project.store().write(module.name(), move |tx| {
        let now = tx.now();
        let first = tx.kernel().execute(
            "UPDATE kernel_outbox SET settled_at = ?1
             WHERE id = ?2 AND state = 'abandoned' AND settled_at IS NULL",
            params![now, id],
        )? == 1;
        if first {
            module.settle(tx, &claimed.effect, &Settled::Abandoned)?;
        }
        Ok(())
    });
    written.await
}
