//! A new Task's Copy, as `send` starts one (ADR 0145): made before its
//! Task is written, as a checkout is no part of a transaction, and named
//! by the command, so one sent again finds its own; then settled, once its
//! Task is written or is not.
//!
//! From before a Copy is made the App keeps a record of it
//! (`agents_copies`), which goes only once it is known what became of the
//! Copy ([`settle`]). What the engine's stop or a failure left there,
//! [`sweep`] settles as the Project next opens.

use crate::sending::Target;
use crate::store;
use banda_kernel::{Call, Code, ModuleProject, Refusal};

/// The Copy a new Task of `target` starts in, made where `said`, or else
/// its Project, asks for one, and named into its start: its name, for
/// [`settle`], where this send or an earlier try of it made it.
pub(crate) async fn make(
    call: &Call,
    target: &mut Target,
    said: Option<bool>,
    text: &str,
) -> Result<Option<String>, Refusal> {
    let project = call.project();
    // Nobody said: as its Project starts what starts in it.
    let wanted = match (&*target, said) {
        (_, Some(said)) => said,
        (Target::New(..), None) => project.starts_in_copy(),
        (Target::Thread(_), None) => false,
    };
    let made = match (target, wanted) {
        (Target::New(_, start, _), true) => {
            let id = call.command_id()?.to_string();
            let name = banda_kernel::copy_named(text, &id);
            let new = !project.copies().iter().any(|one| one.name == name);
            // Kept before it is made, and again as a send sent again
            // finds it, so one whose Task is never written is found
            // ([`sweep`]), and none is taken from under a Task being
            // written. One found with no record is not this send's to
            // settle: its Task is written, or it is another's that is
            // named the same.
            let kept = name.clone();
            let own = project
                .write(move |tx| {
                    let own = new || store::keeps_copy(tx.sql(), &kept)?;
                    if own {
                        store::keep_copy(tx.sql(), &kept, tx.now())?;
                    }
                    Ok(own)
                })
                .await?;
            let made = match new {
                true => project.make_copy(&name).await.map(|_| ()),
                false => Ok(()),
            };
            if made.is_err() {
                forget(project, &name).await;
            }
            match made {
                Ok(()) => {
                    start.copy = Some(name.clone());
                    own.then_some(name)
                }
                // Its Project's settings asked, not its Person, and
                // no Copy of this folder can be made, as its Copier
                // says by `invalid`: it starts in the folder. Any
                // other failure is said, and nothing starts.
                Err(refused) if said.is_none() && refused.code == Code::Invalid => None,
                Err(refused) => return Err(refused),
            }
        }
        (Target::Thread(_), true) => {
            return Err(Refusal::invalid(
                "A Task's Copy is chosen as it starts, and stays.",
            ));
        }
        _ => None,
    };
    Ok(made)
}

/// How old a Copy no Thread works in is before the sweep takes it: one
/// just made is a Task's that is being written.
const SETTLED_MS: i64 = 10 * 60 * 1000;

/// Settles the Copies this App left unsettled, as a Project first opens
/// (ADR 0145, decision 5): one whose Task was deleted as the engine
/// stopped, or was never written, or that a failure kept from it.
pub(crate) async fn sweep(project: ModuleProject) {
    let before = banda_kernel::now_ms() - SETTLED_MS;
    let left = project
        .read(move |sql| store::unsettled_copies(sql, before))
        .await;
    for name in left.unwrap_or_default() {
        settle(&project, Some(name)).await;
    }
}

/// Settles `made`, the Copy a send started its Task in, once it went or was
/// refused, if it started one in a Copy. One a Thread works in is that
/// Task's. One none does goes when nothing would be lost, and stays
/// otherwise, the Project's from then on: that of a Task that did not
/// start, or that one sent again found started elsewhere, as in the folder
/// before its Project's settings changed. Then its record goes. Where that
/// cannot be told or done now, the record stays, for the sweep.
pub(crate) async fn settle(project: &ModuleProject, made: Option<String>) {
    let Some(name) = made else {
        return;
    };
    let asked = name.clone();
    let works = project
        .read(move |sql| store::threads_in_copy(sql, &asked))
        .await;
    let works = match works {
        Ok(works) => works > 0,
        Err(error) => {
            tracing::warn!(%error, copy = %name, "whether a Task works in a Copy could not be read");
            return;
        }
    };
    // One the Project has no more is gone, or was never made.
    if !works && project.copies().iter().any(|copy| copy.name == name) {
        match project.remove_copy(&name, false).await {
            Ok(()) => tracing::info!(copy = %name, "a Copy no Task works in was removed"),
            Err(kept) => {
                let why = kept.message;
                // Git refuses alike for work it would lose and for what
                // passes, as another git's lock: only work makes it stay.
                let lost = project.copy_lost(&name).await;
                if !lost.is_ok_and(|lost| !lost.nothing()) {
                    tracing::warn!(copy = %name, %why, "a Copy no Task works in was not removed");
                    return;
                }
                tracing::info!(copy = %name, %why, "a Copy no Task works in stays");
            }
        }
    }
    forget(project, &name).await;
}

/// Lets the record of the Copy `name` go. One that stays is the sweep's.
async fn forget(project: &ModuleProject, name: &str) {
    let settled = name.to_owned();
    let forgotten = project.write(move |tx| store::forget_copy(tx.sql(), &settled));
    if let Err(error) = forgotten.await {
        tracing::warn!(%error, copy = %name, "a Copy that is settled was not forgotten");
    }
}
