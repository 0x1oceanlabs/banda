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

/// Takes the copy move `id` wrote here back out, as the Thread stayed
/// where it was: only while the copy is as it came, so nothing done with
/// it here since is lost. A copy that is gone leaves nothing to do, and one
/// that has not landed yet lands no more; one held meanwhile is asked for
/// again.
pub async fn give_back(live: &Live, call: &Call, OneMove { id }: OneMove) -> Result<(), Refusal> {
    person_only(call)?;
    let here = call.project();
    let (author, id) = (call.participant(), named(&id)?);
    let found = here
        .write(move |tx| {
            let Some(thread) = came::give_back(tx, id)? else {
                return Ok(None);
            };
            Ok(came::kept(tx.sql(), id)?.map(|came| (thread, came)))
        })
        .await?;
    let Some((thread, came)) = found else {
        return Ok(());
    };
    let (from, mut original, earlier) = match came {
        Came::Together {
            from,
            machine,
            members,
        } => ((from, machine), members, None),
        Came::Earlier { from, rows, words } => ((from, None), vec![(thread, rows)], Some(words)),
    };
    let members: Vec<_> = original.iter().map(|(id, _)| *id).collect();
    let _held =
        hold(live, &members).map_err(|held| Refusal::new(Code::Busy, held.refused().message))?;
    let gone = members.clone();
    let given = call
        .command(move |tx| {
            // A later move replaces this landing, even if its rows match.
            if came::of(tx.sql(), id)? != Some(thread) {
                return Ok(None);
            }
            // Older landings kept their rows before the arrival notice
            // and any message. Reconstruct the checked copy first.
            if let Some(words) = earlier {
                original[0].1 = checked_earlier(tx.sql(), thread, &original[0].1, words)?;
            }
            let copy = original[0].1.own("copy").map(str::to_owned);
            crate::waits::tasks_gone(tx, author, &gone, "left this Project")?;
            to_project::leave_together(tx, author, thread, original, from)?;
            Ok(Some(unowned(tx.sql(), copy)?))
        })
        .await?;
    let Some(copy) = given else {
        return Ok(());
    };
    for member in members {
        live.forget_thread(here.id(), member).await;
    }
    // The Copy made for it here goes with it.
    if let Some(name) = copy
        && let Err(refusal) = here.remove_copy(&name, true).await
    {
        tracing::warn!(%refusal, "the Copy made for a Task that stayed where it was stays");
    }
    Ok(())
}
