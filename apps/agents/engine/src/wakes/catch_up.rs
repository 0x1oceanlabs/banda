//! An Arc catches up (ADR 0185, decision 9): as its engine opens its
//! Project, or a machine of the network is met again, it reads what stands
//! at its Person's turn on each machine and is told, in one turn, of what
//! no wake told it: of what it asked for (ADR 0220), and not of what stood
//! before it asked, which it keeps as told (#4778). One that asks now keeps
//! it at once, quietly, and is told of what came since (#4756); and one that
//! changed what it hears, or asks for less, makes the other machines read
//! their Arcs again at once (#4606).

use super::{
    ArcWake, AtTurn, AtTurnFor, CATCH_UP, CATCH_UP_TRIES, Known, LIMIT_KEPT, WOKEN_KEPT, asked_of,
    at_turn::at_turn_in, by_turn, limits, live, named_out, told, woken,
};
use crate::model::{ThreadId, WaitsOn, gathered};
use crate::sending::ArcSettings;
use crate::starters::Gone;
use crate::waits::tasks::{self, News};
use crate::{starters, store, waits};
use banda_kernel::{AgentId, Effect, Error, ModuleProject, Outcome, Participant, Tx, now_ms};
use rusqlite::params;
use serde::{Deserialize, Serialize};

/// The [`CATCH_UP`] effect: `arc`, whose Agent is `agent`, reads what it
/// was not told; `quiet`, as an Arc asked now to be told, keeps what stood
/// before as told and says no line of its own; `back`, as a machine is met
/// again, says so to it; `only_read` reads alone, so the other machines
/// read their Arcs again ([`again_elsewhere`]).
#[derive(Deserialize, Serialize)]
struct CatchUp {
    arc: ThreadId,
    agent: AgentId,
    quiet: bool,
    #[serde(default)]
    back: bool,
    #[serde(default)]
    only_read: bool,
    /// The start it is of; none where it is of no start, or was queued by a
    /// Banda that did not say.
    #[serde(default)]
    opened: Option<i64>,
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
            opened: Some(opened),
        };
        tx.enqueue(CATCH_UP, &format!("catch-up:{arc}:{opened}"), &up)?;
    }
    Ok(())
}

/// Makes the other machines read their Arcs again at once, not after
/// [`super::FRESH`], as `task`, an Arc or one till now, changed what it asked
/// or hears, its kind or its archive (#4606): `at_turn` read there as an Arc's
/// catch-up reads it. Where it is `quiet`, as it asked now to be told of other
/// Tasks, it catches up by that read; else that keeps and tells nothing here.
/// A machine not reached reads them again as it is met, by the catch-up then.
pub(super) fn again_elsewhere(tx: &mut Tx<'_>, task: ThreadId, quiet: bool) -> Result<(), Error> {
    let Some(agent) = store::agent_of(tx.sql(), task)? else {
        return Ok(());
    };
    let up = CatchUp {
        arc: task,
        agent,
        quiet: true,
        back: false,
        only_read: !quiet,
        opened: None,
    };
    tx.enqueue(CATCH_UP, &format!("catch-up:{task}"), &up)
}

/// Catches an Arc up: what stands at its Person's turn on each machine
/// that it asked to be told of, and was not, in one turn. While
/// a machine does not answer it reads again, [`CATCH_UP_TRIES`] times,
/// then goes on with what it has. One of a member who was removed catches
/// up on nothing, and so does one of a start before the last: the last's own
/// reads all it would, and it would say of a Task that ends now that it came
/// while Banda was off (#5518).
pub(super) async fn catch_up(
    project: ModuleProject,
    effect: &Effect,
    known: &Known,
    gone: &Gone,
    rule: ArcSettings,
    holds: bool,
) -> Outcome {
    let Ok(CatchUp {
        arc,
        agent,
        quiet,
        back,
        only_read,
        opened,
    }) = CatchUp::deserialize(&effect.payload)
    else {
        return Outcome::Fail("a catch-up of an Arc that reads amiss".into());
    };
    if !project.trusted() {
        return Outcome::Done;
    }
    let whose = project.read(move |sql| starters::acts_for(sql, arc));
    let person = match whose.await {
        Ok(Some(person)) => person,
        Ok(None) => return Outcome::Done,
        Err(error) => return Outcome::Retry(error.to_string()),
    };
    if let Err(ends) = gone.still_here(&project, person).await {
        return ends;
    }
    let author = Participant::Agent(agent);
    if only_read {
        let read = project.read_everywhere("at_turn", author, serde_json::json!({}));
        read.await;
        return Outcome::Done;
    }
    // One that asked for no other Task reads none, on any machine.
    let told_of = project
        .read(move |sql| Ok(live(sql, arc, person)? && !store::asked_tasks(sql, arc)?.is_empty()));
    if !matches!(told_of.await, Ok(true)) {
        return Outcome::Done;
    }
    if !quiet && effect.attempts == 0 {
        return Outcome::Retry("the network joins first".into());
    }
    let here = project.id();
    let mine = project
        .read(move |sql| at_turn_in(sql, (here, false), (person, Some(arc)), holds))
        .await;
    let by = serde_json::json!(AtTurnFor { arc: Some(arc) });
    let read = project.read_everywhere("at_turn", author, by);
    let (mut found, answered, reached) = gathered::<AtTurn>(read.await);
    let heard = now_ms();
    // Asked after the reads, as a start may come while they last.
    if opened.is_some_and(|opened| known.started_since(here, opened)) {
        return Outcome::Done;
    }
    let whole = mine.is_ok() && answered && reached;
    // One made now reads once: a machine it does not reach is caught up
    // with as it is met.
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
    // Nor, of another Project, one that carries an Arc's conversation
    // (#3418).
    found.retain(|one| !out.contains(&one.project) && (!one.home || one.project == here));
    // Each is kept as told, and counted only where its Person's `[arc]
    // tells` lets it in, as a wake (ADR 0207, decision 2).
    let tells = rule.tells();
    let caught = move |tx: &mut Tx<'_>| {
        if !live(tx.sql(), arc, person)? {
            return Ok(());
        }
        let (mut fresh, mut asked_for) = (Vec::new(), Vec::new());
        for one in found {
            let started = one.started;
            let asked = asked_of(tx.sql(), (here, arc), one.project, News::Task { started })?;
            // Since when it is told of such a Task.
            let Some(since) = asked.iter().map(WaitsOn::since_here).min() else {
                continue;
            };
            let came = came_since(&one, since, heard);
            // Its own wake may have come first, come next, or have gone
            // to the Arcs its machine had read before this one asked.
            if quiet && came == Some(true) {
                let wake = ArcWake {
                    arc,
                    task: one.task,
                    cause: one.cause,
                    mark: one.mark,
                    told: None,
                    started,
                };
                woken(tx, (here, one.project), true, person, &wake, rule)?;
                continue;
            }
            let first = told(tx, arc, by_turn(one.task, one.cause, one.mark))?;
            if !quiet && came != Some(false) && first && tells.lets(Some(one.cause)) {
                fresh.push(one.task);
                asked_for.extend(asked);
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
        if new == 0 {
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
        let meant = tasks::meant_by(&asked_for);
        waits::tell_within(tx, arc, (&says, &agent), task, &meant, rule.turns_a_day)
    };
    match project.write(caught).await {
        Ok(()) => Outcome::Done,
        Err(error) => Outcome::Retry(error.to_string()),
    }
}

/// Whether `one`, read by `heard`, came to its Person's turn after `asked`,
/// since when the Arc is told of such Tasks:
/// none where its engine does not say since when it stands, and where the
/// Arc came from another machine with what it asked ([`WaitsOn::since_here`]). One of another
/// machine may be taken for later than it is, by the wait for the answers:
/// told of a Task some seconds older than itself, an Arc misses nothing.
fn came_since(one: &AtTurn, asked: Option<i64>, heard: i64) -> Option<bool> {
    let since = one.since.or(one.stood.map(|stood| heard - stood));
    Some(since? >= asked?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Calls;
    use banda_kernel::ProjectId;

    // Kept as told, one that ended as the Arc asked would never be told
    // (#4756).
    #[test]
    fn an_arc_keeps_as_told_only_what_stood_before_it_asked() {
        let came_to = |asked, since, stood| {
            let one = AtTurn {
                task: ThreadId::new(),
                project: ProjectId::new(),
                cause: Calls::Done,
                mark: None,
                since,
                stood,
                started: None,
                home: false,
            };
            came_since(&one, asked, 1_500)
        };
        let came = |since, stood| came_to(Some(1_000), since, stood);
        assert_eq!(came(Some(900), None), Some(false), "it stood before");
        assert_eq!(came(Some(1_000), None), Some(true), "it came after");
        assert_eq!(came(None, Some(600)), Some(false), "another machine's");
        assert_eq!(came(None, Some(300)), Some(true), "another machine's");
        assert_eq!(came(None, None), None, "an engine before says none");
        assert_eq!(came_to(None, Some(900), None), None, "asked by another's");
    }
}
