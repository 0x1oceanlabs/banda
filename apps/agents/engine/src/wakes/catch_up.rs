//! An Arc catches up (ADR 0185, decision 9): as its engine opens its
//! Project, or a machine of the network is met again, it reads what stands
//! at its Person's turn on each machine and is told, in one turn, of what
//! no wake told it; one made now keeps what stood before it as told,
//! quietly, and is told of what came since (#4756); and one that changed
//! what it hears makes the other machines read their Arcs again at once
//! (#4606).

use super::{
    ArcWake, AtTurn, CATCH_UP, CATCH_UP_TRIES, Known, LIMIT_KEPT, WOKEN_KEPT, arcs_in, at_turn_in,
    by_turn, limits, live, named_out, picked, told, woken,
};
use crate::model::{ThreadId, gathered};
use crate::sending::ArcSettings;
use crate::{starters, store, waits};
use banda_kernel::{AgentId, Effect, Error, ModuleProject, Outcome, Participant, Tx, now_ms};
use rusqlite::params;
use serde::{Deserialize, Serialize};

/// The [`CATCH_UP`] effect: `arc`, whose Agent is `agent`, reads what it
/// was not told; `quiet`, as an Arc is `made`, keeps what stood before it
/// as told, so it is not told of it; `back`, as a machine is met
/// again, says so to it; `only_read` reads alone, so the other machines
/// read their Arcs again ([`read_elsewhere`]).
#[derive(Deserialize, Serialize)]
struct CatchUp {
    arc: ThreadId,
    agent: AgentId,
    quiet: bool,
    #[serde(default)]
    back: bool,
    #[serde(default)]
    only_read: bool,
    /// When the Arc was made, where it is one made now: none from an
    /// engine before (#4756).
    #[serde(default)]
    made: Option<i64>,
}

/// Queues the catch-up of each Arc of this Project, as its engine opens
/// it at `opened`, or `back`, as a machine of the network is met again
/// since.
pub(super) fn catch_ups(tx: &mut Tx<'_>, back: bool, opened: i64) -> Result<(), Error> {
    let mut read = tx
        .sql()
        .prepare("SELECT id, agent FROM agents_threads WHERE kind = 'arc' AND archived IS NULL")?;
    let arcs = read
        .query_map(params![], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<rusqlite::Result<Vec<(ThreadId, AgentId)>>>()?;
    drop(read);
    // A key of this start's own: one a start before left waiting for a
    // machine holds this one back by nothing, and one as a machine is met
    // again waits for this start's, which tells what came while Banda was
    // off as so.
    for (arc, agent) in arcs {
        let up = CatchUp {
            arc,
            agent,
            quiet: false,
            back,
            only_read: false,
            made: None,
        };
        tx.enqueue(CATCH_UP, &format!("catch-up:{arc}:{opened}"), &up)?;
    }
    Ok(())
}

/// Keeps, for `task` made an Arc now, what stood at its Person's turn
/// before it was as told, by a quiet catch-up.
pub fn made(tx: &mut Tx<'_>, task: ThreadId) -> Result<(), Error> {
    quietly(tx, task, false)
}

/// Makes the other machines read their Arcs again at once, not after
/// [`super::FRESH`], as `task`, an Arc or one till now, changed what it hears,
/// its kind or its archive (#4606): `at_turn` read there as an Arc's
/// catch-up reads it, which keeps and tells nothing here. A machine not
/// reached reads them again as it is met, by the catch-up then.
pub(super) fn read_elsewhere(tx: &mut Tx<'_>, task: ThreadId) -> Result<(), Error> {
    quietly(tx, task, true)
}

/// Queues `task`'s quiet catch-up, or its read alone.
fn quietly(tx: &mut Tx<'_>, task: ThreadId, only_read: bool) -> Result<(), Error> {
    let Some(agent) = store::agent_of(tx.sql(), task)? else {
        return Ok(());
    };
    let up = CatchUp {
        arc: task,
        agent,
        quiet: true,
        back: false,
        only_read,
        made: (!only_read).then(|| tx.now()),
    };
    tx.enqueue(CATCH_UP, &format!("catch-up:{task}"), &up)
}

/// Catches an Arc up: what stands at its Person's turn on each machine,
/// in the Projects it hears, of which it was not told, in one turn. While
/// a machine does not answer it reads again, [`CATCH_UP_TRIES`] times,
/// then goes on with what it has.
pub(super) async fn catch_up(
    project: ModuleProject,
    effect: &Effect,
    known: &Known,
    rule: ArcSettings,
    holds: bool,
) -> Outcome {
    let Ok(CatchUp {
        arc,
        agent,
        quiet,
        back,
        only_read,
        made,
    }) = CatchUp::deserialize(&effect.payload)
    else {
        return Outcome::Fail("a catch-up of an Arc that reads amiss".into());
    };
    if !project.trusted() {
        return Outcome::Done;
    }
    let author = Participant::Agent(agent);
    if only_read {
        let read = project.read_everywhere("at_turn", author, serde_json::json!({}));
        read.await;
        return Outcome::Done;
    }
    if !quiet && effect.attempts == 0 {
        return Outcome::Retry("the network joins first".into());
    }
    // The Arc as `agents.arcs` says it, while it is one, not archived.
    let here = project.id();
    let whose = project.read(move |sql| {
        let Some(person) = starters::acts_for(sql, arc)? else {
            return Ok(None);
        };
        let this = arcs_in(sql, here, person, false)?
            .into_iter()
            .find(|one| one.task == arc);
        Ok(this.map(|this| (person, this)))
    });
    let Ok(Some((person, this))) = whose.await else {
        return Outcome::Done;
    };
    let mine = project
        .read(move |sql| at_turn_in(sql, here, person, holds))
        .await;
    let read = project.read_everywhere("at_turn", author, serde_json::json!({}));
    let (mut found, answered, reached) = gathered::<AtTurn>(read.await);
    let heard = now_ms();
    let whole = mine.is_ok() && answered && reached;
    // One made now reads once: what stood before it is all it keeps.
    if !whole && !quiet && effect.attempts + 1 < CATCH_UP_TRIES {
        return Outcome::Retry("a machine of the Person's did not answer".into());
    }
    found.extend(mine.unwrap_or_default());
    // None of a Project whose words this one holds or refuses by name, as
    // no wake of it comes in (#3518).
    let out = match named_out(&project).await {
        Ok(out) => out,
        Err(retry) => return retry,
    };
    // A Task goes to the Arcs a wake of it would pick (decision 7), this
    // one among them though those read are older than it.
    let mut arcs = known.of(&project, agent, person).await;
    if !arcs.iter().any(|known| known.task == arc) {
        arcs.push(this);
    }
    let to = |one: &AtTurn| picked(&arcs, Some(one.task), one.project).0;
    found.retain(|one| !out.contains(&one.project) && to(one).iter().any(|to| to.task == arc));
    // Each is kept as told, and counted only where its Person's `[arc]
    // tells` lets it in, as a wake (ADR 0207, decision 2).
    let tells = rule.tells();
    let caught = move |tx: &mut Tx<'_>| {
        if !live(tx.sql(), arc, person)? {
            return Ok(());
        }
        let mut fresh = Vec::new();
        for one in found {
            // Its own wake may have come first, come next, or have gone
            // to the Arcs its machine had read before this one was made.
            if made.is_some_and(|made| came_since(&one, made, heard)) {
                let wake = ArcWake {
                    arc,
                    task: one.task,
                    cause: one.cause,
                    mark: one.mark,
                    told: None,
                };
                woken(tx, one.project, true, person, &wake, rule)?;
                continue;
            }
            let first = told(tx, arc, by_turn(one.task, one.cause, one.mark))?;
            if first && tells.lets(Some(one.cause)) {
                fresh.push(one.task);
            }
        }
        let new = fresh.len();
        // What stands no more is let go after a week, a limit after a
        // month: a whole read kept what still stands just now.
        if whole {
            let now = tx.now();
            tx.sql().execute(
                "DELETE FROM agents_woken
                 WHERE arc = ?1 AND at < CASE cause WHEN ?2 THEN ?3 ELSE ?4 END",
                params![arc, limits::LIMIT, now - LIMIT_KEPT, now - WOKEN_KEPT],
            )?;
        }
        if quiet || new == 0 {
            return Ok(());
        }
        let (when, yours) = if back {
            (
                "While this machine and your Person's others did not reach each other",
                "While your machines did not reach each other",
            )
        } else {
            (
                "While Banda was off here",
                "While Banda was off on this machine",
            )
        };
        let agent = format!(
            "{when}, {new} of your Person's Tasks came to their turn. \
             `tasks` with `scope: person` shows them."
        );
        let says = match new {
            1 => format!("{yours}, a Task of yours came to your turn."),
            _ => format!("{yours}, {new} of your Tasks came to your turn."),
        };
        // The one Task it is of is named as a wake names it.
        let task = match fresh[..] {
            [one] => Some(one),
            _ => None,
        };
        waits::tell_within(tx, arc, (&says, &agent), task, rule.turns_a_day)
    };
    match project.write(caught).await {
        Ok(()) => Outcome::Done,
        Err(error) => Outcome::Retry(error.to_string()),
    }
}

/// Whether `one`, read by `heard`, came to its Person's turn after `made`:
/// not one whose engine does not say it. One of another machine may be
/// taken for later than it is, by the wait for the answers: told of a Task
/// some seconds older than itself, an Arc misses nothing.
fn came_since(one: &AtTurn, made: i64, heard: i64) -> bool {
    let since = one.since.or(one.stood.map(|stood| heard - stood));
    since.is_some_and(|since| since >= made)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Calls;
    use banda_kernel::ProjectId;

    // Kept as told, one that ended as the Arc was made would never be told
    // (#4756).
    #[test]
    fn a_new_arc_keeps_as_told_only_what_stood_before_it() {
        let came = |since, stood| {
            let one = AtTurn {
                task: ThreadId::new(),
                project: ProjectId::new(),
                cause: Calls::Done,
                mark: None,
                since,
                stood,
            };
            came_since(&one, 1_000, 1_500)
        };
        assert!(!came(Some(900), None), "it stood before");
        assert!(came(Some(1_000), None), "it came after");
        assert!(!came(None, Some(600)), "another machine's stood before");
        assert!(came(None, Some(300)), "another machine's came after");
        assert!(!came(None, None), "an engine before says none");
    }
}
