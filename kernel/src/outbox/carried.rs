//! What a Project's file carried of its outbox (ADR 0184, decision 6;
//! #3555): abandoned in the file, it runs where it was queued, and each
//! effect's module hears it as the file's Project opens.

use super::{Claimed, Settled, claimed_where, find};
use crate::Error;
use crate::project::Project;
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

/// Has each module hear what a Project's file abandoned of its effects,
/// once: [`heard`] for each of them.
pub(super) async fn hear(project: &Arc<Project>) -> Result<(), Error> {
    let unheard = project.store().read(unheard).await?;
    for claimed in unheard {
        heard(project, claimed).await;
    }
    Ok(())
}

/// The effects abandoned whose modules have not heard it: those a
/// Project's file carried, which it abandons as it is made.
fn unheard(sql: &Connection) -> Result<Vec<Claimed>, Error> {
    claimed_where(sql, "o.state = 'abandoned' AND o.settled_at IS NULL", [])
}

/// Has the module of an effect abandoned in a Project's file write what
/// that means here, once: it settles as the module hears it. One of a
/// module this engine lacks or has turned off, or whose module cannot
/// write it, stays unheard, for a later open: it holds back nothing, and
/// never the Project's opening.
async fn heard(project: &Arc<Project>, claimed: Claimed) {
    let (id, kept) = (claimed.effect.id, claimed.module.clone());
    let Some(module) = find(&project.modules(), &kept).cloned() else {
        tracing::warn!(module = %kept, id, "an effect of a module this Project does not run stays unheard");
        return;
    };
    let written = project
        .store()
        .write(module.name(), move |tx| {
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
        })
        .await;
    if let Err(error) = written {
        tracing::warn!(module = %kept, id, %error, "an effect its module cannot settle stays unheard");
    }
}
