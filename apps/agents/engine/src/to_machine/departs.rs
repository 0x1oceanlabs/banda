//! A Task leaves for where its copy was carried.

use super::*;

/// Takes the Thread packed as move `id` out of this Project, for the
/// `project` it went to, if it is still as it was packed and at rest.
pub async fn leave(live: &Live, call: &Call, ask: Leave) -> Result<(), Refusal> {
    let Leave {
        id,
        project,
        machine: to,
        folder: went,
        words,
    } = ask;
    let (across, to) = (to.is_some(), (project, machine(to)));
    person_only(call)?;
    let here = call.project();
    let (author, id) = (call.participant(), named(&id)?);
    let carried = original(here.data(), id).await?;
    let members = carried.members()?;
    let thread = members[0];
    let copy = carried.tabs[0].rows.own("copy").map(str::to_owned);
    let _held = hold(live, &members).map_err(Hold::refused)?;
    let wrote = to_project::wrote_there(call, project, across, &members).await?;
    let originals: Vec<_> = carried
        .tabs
        .into_iter()
        .map(|tab| (tab.thread, tab.rows))
        .collect();
    // Its Copy went with it, all but ignored files: nothing is left
    // here to keep it for (ADR 0150, decision 3). But a fork works where
    // its source does: the Copy stays while one does.
    let gone = members.clone();
    let lone = call
        .command(move |tx| {
            to_project::writers_leave(tx.sql(), &gone, &wrote)?;
            crate::waits::tasks_gone(tx, author, &gone, "moved to another machine")?;
            crate::moving::left(tx, thread, project, id, false, words)?;
            to_project::leave_together(tx, author, thread, originals, to)?;
            unowned(tx.sql(), copy)
        })
        .await?;
    for member in members {
        live.forget_thread(here.id(), member).await;
    }
    if let (Some(name), Some(true)) = (lone, went)
        && let Err(refusal) = here.remove_copy(&name, true).await
    {
        tracing::warn!(%refusal, "the Copy a moved Task left stays");
    }
    live.moves.left(id);
    left(here.data(), id).await;
    Ok(())
}

/// A fork made after packing or arrival may still be using the same Copy.
/// Only its last owner, on either machine, may take that folder away.
pub(super) fn unowned(sql: &Connection, copy: Option<String>) -> Result<Option<String>, Error> {
    let Some(name) = copy else { return Ok(None) };
    if store::threads_in_copy(sql, &name)? > 0 {
        return Ok(None);
    }
    store::forget_copy(sql, &name)?;
    Ok(Some(name))
}
