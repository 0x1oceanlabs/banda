//! A Thread deleted for good (ADR 0098, decision 14): its Person deletes it
//! from Archive, after a confirmation, and it leaves the Project. Its rows
//! go from the module's tables in one transaction with one fact,
//! `thread.deleted`, which every list drops it on and git lets go of its
//! checkpoints on. The Project's log keeps what the Thread said, as after a
//! rewind, since the log is never rewritten (ADR 0002, decision 6).
//!
//! The Project's folder stays, and so does a scratch Thread's, as Banda
//! deletes no folder it made by itself (ADR 0046, decision 5). A Copy the
//! Thread worked in is settled once (ADR 0145, decision 5): it goes when
//! no other Thread works there and nothing would be lost, or its Person
//! said it goes; else it stays, the Project's from then on. [`let_go`]
//! does it after the delete, and [`sweep_copies`] as the Project opens,
//! for one the engine's stop left unsettled.

use crate::images::Images;
use crate::live::Live;
use crate::model::{Fact, ThreadId};
use crate::rules::Event;
use crate::rules::archive::{idle, may_delete};
use crate::visuals::Visuals;
use crate::{emit, images, marks, store, visuals, writer};
use banda_kernel::{Error, ModuleProject, Participant, Refusal, Tx};
use std::sync::Arc;

/// Deletes `thread`, as `author` asks from Archive. One that left Archive
/// since, one at work, or one that asks, is refused, as the confirmation
/// was for none of them; one not there is not found. It answers the Copy
/// the Thread worked in, when no other Thread works there now (ADR 0145):
/// the folder is [`let_go`]'s to remove;
/// and its side chats, which went with it (ADR 0209).
pub fn delete(
    tx: &mut Tx<'_>,
    author: Participant,
    thread: ThreadId,
) -> Result<(Option<String>, Vec<ThreadId>), Error> {
    let summary = store::thread(tx.sql(), thread)?
        .ok_or_else(|| Refusal::not_found("There is no such Task."))?;
    let changed = summary.updated_at;
    let (works, asks) = marks::state(tx.sql(), thread)?;
    let archived = store::archived(tx.sql(), thread)?;
    may_delete(summary.main, archived, changed, works, asks)?;
    let sides = store::sides::beside(tx.sql(), thread)?;
    for side in &sides {
        let (works, asks) = marks::state(tx.sql(), *side)?;
        idle(works, asks, ("deleting", "delete"))
            .map_err(|_| Refusal::conflict("Its side chat works or asks: stop it first."))?;
    }
    for side in &sides {
        take(tx, author, *side)?;
    }
    take(tx, author, thread)?;
    // A fork works where its source does: the Copy stays while one does.
    let copy = match summary.copy {
        Some(copy) if store::threads_in_copy(tx.sql(), &copy)? == 0 => {
            // It is to settle from now, should the engine stop first.
            store::keep_copy(tx.sql(), &copy, tx.now())?;
            Some(copy)
        }
        _ => None,
    };
    Ok((copy, sides))
}

/// Takes `thread` out of the Project, with its fact.
fn take(tx: &mut Tx<'_>, author: Participant, thread: ThreadId) -> Result<(), Error> {
    // What waits in it, as in a queue held since a stop, is taken back
    // first, as a withdraw takes it, so a message another Thread's Agent
    // wrote answers that Thread while this one is there still (ADR 0019).
    // The mark goes first, or the log would say that the Task came back.
    store::set_archived(tx.sql(), thread, None)?;
    for waiting in store::queued(tx.sql(), thread)? {
        writer::apply(tx, author, &waiting, Event::Withdraw)??;
    }
    // What waits in it for its Person's yes is let go: a moved Task takes
    // it along, a deleted one ends it (ADR 0166, decision 3).
    crate::held::left(tx, thread, false)?;
    // The Tasks that wait for it wait no longer (ADR 0166, decision 5).
    crate::waits::tasks_gone(tx, author, &[thread], "was deleted")?;
    crate::moving::gone(tx, thread)?;
    store::delete_thread(tx.sql(), thread)?;
    emit(tx, author, thread, &Fact::ThreadDeleted { thread })
}

/// How old a Copy no Thread works in is before the sweep takes it: one
/// just made is a Task's that is being written.
const SETTLED_MS: i64 = 10 * 60 * 1000;

/// Settles the Copies this App left unsettled, as a Project first opens
/// (ADR 0145, decision 5): one whose Task was deleted as the engine
/// stopped, or was never written. As a deleted Task's, it goes when
/// nothing would be lost, and stays otherwise, the Project's from then
/// on: each is looked at once. One a Thread works in by now is left.
pub async fn sweep_copies(project: ModuleProject) {
    let before = banda_kernel::now_ms() - SETTLED_MS;
    let unused = project
        .read(move |sql| store::unsettled_copies(sql, before))
        .await;
    let Ok(unused) = unused else {
        return;
    };
    for name in unused {
        // One a Thread works in, as a send sent again took it, is that
        // Task's: nothing to do but forget it.
        let asked = name.clone();
        let taken = project
            .read(move |sql| store::threads_in_copy(sql, &asked))
            .await;
        let Ok(taken) = taken else {
            continue;
        };
        if taken == 0 && project.copies().iter().any(|copy| copy.name == name) {
            match project.remove_copy(&name, false).await {
                Ok(()) => tracing::info!(copy = %name, "a Copy no Task works in was removed"),
                Err(kept) if kept.code == banda_kernel::Code::Conflict => {
                    tracing::info!(copy = %name, why = %kept.message, "a Copy no Task works in stays");
                }
                Err(failed) => {
                    tracing::warn!(copy = %name, why = %failed.message, "a Copy no Task works in was not removed");
                }
            }
        }
        let settled = name.clone();
        let _ = project
            .write(move |tx| store::forget_copy(tx.sql(), &settled))
            .await;
    }
}

/// The Copy a deleted Thread leaves, which no other works in, and whether
/// its Person said it goes with what is only there too.
pub struct Leaves {
    pub name: String,
    pub lose: bool,
}

/// Lets go, in the background, of what the engine holds of a deleted
/// `thread` outside its tables, as the delete waits on none of it: its
/// session in each Harness process of `project`, which a Harness may take
/// a while to close, and, with the sweeps, the files of its images and
/// Visuals that no other Thread shows. Then its Copy, once its session
/// there closed: removed when nothing would be lost, or all the same when
/// its Person said so; else its folder and its branch stay, the
/// Project's still (ADR 0145, decision 5).
pub fn let_go(
    live: &Arc<Live>,
    project: &ModuleProject,
    (thread, sides): (ThreadId, Vec<ThreadId>),
    copy: Option<Leaves>,
) {
    let (live, id) = (live.clone(), project.id());
    let of = project.clone();
    tokio::spawn(async move {
        for gone in sides.into_iter().chain([thread]) {
            live.forget_thread(id, gone).await;
        }
        let Some(Leaves { name, lose }) = copy else {
            return;
        };
        match of.remove_copy(&name, lose).await {
            Ok(()) => {}
            // Its Person said it goes, and it did not.
            Err(kept) if lose => {
                tracing::warn!(copy = %name, why = %kept.message, "a deleted Task's Copy could not be removed");
            }
            Err(kept) => {
                tracing::info!(copy = %name, why = %kept.message, "a deleted Task's Copy stays");
            }
        }
        // Gone or kept, it is settled: the Project's from now on.
        let _ = of
            .write(move |tx| store::forget_copy(tx.sql(), &name))
            .await;
    });
    let data = project.data();
    tokio::spawn(images::sweep(project.clone(), Images::of(data)));
    tokio::spawn(visuals::sweep_unnamed(project.clone(), Visuals::of(data)));
}
