//! A new Task's Copy, as `send` starts one (ADR 0145): made before its
//! Task is written, as a checkout is no part of a transaction, and named
//! by the command, so one sent again finds its own; then settled, once its
//! Task is written or is not.

use crate::{Sent, Target, store};
use banda_kernel::{Call, ModuleProject, Refusal};

/// The Copy a new Task of `target` starts in, made where `said`, or else
/// its Project, asks for one, and named into its start: its name where
/// this send made it.
pub(crate) async fn make(
    call: &Call,
    project: &ModuleProject,
    target: &mut Target,
    said: Option<bool>,
    text: &str,
) -> Result<Option<String>, Refusal> {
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
            // (`deleting::sweep_copies`), and none is taken from under
            // a Task being written.
            let kept = name.clone();
            project
                .write(move |tx| store::keep_copy(tx.sql(), &kept, tx.now()))
                .await?;
            let made = match new {
                true => project.make_copy(&name).await.map(|_| ()),
                false => Ok(()),
            };
            if made.is_err() {
                let unmade = name.clone();
                let forgotten = project.write(move |tx| store::forget_copy(tx.sql(), &unmade));
                forgotten.await?;
            }
            match made {
                Ok(()) => {
                    start.copy = Some(name.clone());
                    new.then_some(name)
                }
                // Its Project's settings asked, not its Person, and
                // no Copy of this folder can be made, as its Copier
                // says by `invalid`: it starts in the folder. Any
                // other failure is said, and nothing starts.
                Err(refused) if said.is_none() && refused.code == banda_kernel::Code::Invalid => {
                    None
                }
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

/// Settles `made`, the Copy this send made, as `sent` went.
pub(crate) async fn settle(
    project: &ModuleProject,
    made: Option<String>,
    sent: &Result<Sent, Refusal>,
) {
    // A Task that did not start leaves no Copy of its own behind; nor
    // does one sent again, whose first try started it elsewhere, as in
    // the folder before its Project's settings changed.
    if let Some(name) = &made {
        let unused = match sent {
            Err(_) => true,
            Ok(sent) => {
                let thread = sent.thread;
                let found = project.read(move |sql| store::thread(sql, thread)).await;
                found.is_ok_and(|found| found.is_some_and(|it| it.copy.as_ref() != Some(name)))
            }
        };
        if unused && let Err(refused) = project.remove_copy(name, false).await {
            tracing::warn!(%refused, copy = %name, "a Copy stayed of a Task that did not start in it");
        }
    }
    // Its Task is written, or it is gone: it is settled.
    if let Some(name) = made.clone() {
        let settled = project.write(move |tx| store::forget_copy(tx.sql(), &name));
        if let Err(error) = settled.await {
            tracing::warn!(%error, "a Copy that is settled was not forgotten");
        }
    }
}
