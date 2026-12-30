//! An Arc catches up (ADR 0185, decision 9): as its engine opens its
//! Project, or a machine of the network is met again, it reads what stands
//! at its Person's turn on each machine and is told, in one turn, of what
//! no wake told it: of what it asked for (ADR 0220), and not of what stood
//! before it asked, which it keeps as told (#4778). One that asks now keeps
//! it at once, quietly, and is told of what came since (#4756); and one that
//! changed what it hears, or asks for less, makes the other machines read
//! their Arcs again at once (#4606).

use super::{
    ArcWake, AtTurn, AtTurnFor, CATCH_UP, CATCH_UP_TRIES, Known, Once, asked_of,
    at_turn::at_turn_in, by_turn, live, named_out, open_arc, put_off::stopped, told,
    told::forget_old, woken,
};
use crate::model::{ThreadId, WaitsOn, gathered};
use crate::sending::ArcSettings;
use crate::waits::tasks::{self, News};
use crate::{starters, store, waits};
use banda_kernel::{AgentId, Effect, Error, ModuleProject, Outcome, Participant, Tx, now_ms};
use rusqlite::Connection;
use serde::{Deserialize, Serialize};

/// The [`CATCH_UP`] effect: `arc`, whose Agent is `agent`, reads what it
/// was not told; `quiet`, as an Arc asked now to be told, keeps what stood
/// before as told and says no line of its own; `back`, as a machine is met
/// again, `moved`, as its move here is through, or `awake`, as its Person's
/// Later of it ends, says so to it, and tells it of the news that waits as
/// lines too;
/// `only_read` reads alone, so the other machines
/// read their Arcs again ([`again_elsewhere`]).
#[derive(Deserialize, Serialize)]
struct CatchUp {
    arc: ThreadId,
    agent: AgentId,
    quiet: bool,
    #[serde(default)]
    back: bool,
    #[serde(default)]
    moved: bool,
    #[serde(default)]
    awake: bool,
    #[serde(default)]
    only_read: bool,
    /// The start it is of; none where it is of no start, or was queued by a
    /// Banda that did not say.
    #[serde(default)]
    opened: Option<i64>,
}

impl CatchUp {
    /// A plain one of `arc`.
    fn of(arc: ThreadId, agent: AgentId) -> Self {
        Self {
            arc,
            agent,
            quiet: false,
            back: false,
            moved: false,
            awake: false,
            only_read: false,
            opened: None,
        }
    }
}

/// Queues the catch-up of each Arc of this Project, as its engine opens
/// it at `opened`, or `back`, as a machine of the network is met again
/// since.
pub(super) fn catch_ups(tx: &mut Tx<'_>, back: bool, opened: i64) -> Result<(), Error> {
    let mut read = tx
        .sql()
        .prepare("SELECT id, agent FROM agents_threads WHERE kind = 'arc' AND archived IS NULL")?;
    let arcs = read
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<rusqlite::Result<Vec<(ThreadId, AgentId)>>>()?;
    drop(read);
    // A key of this start's own: one a start before left waiting for a
    // machine holds this one back by nothing, and one as a machine is met
    // again waits for this start's, which tells what came while Banda was
    // off as so.
    for (arc, agent) in arcs {
        let up = CatchUp {
            back,
            opened: Some(opened),
            ..CatchUp::of(arc, agent)
        };
        tx.enqueue(CATCH_UP, &format!("catch-up:{arc}:{opened}"), &up)?;
    }
    Ok(())
}

/// Queues the catch-up of `task`, where it is an Arc, as its move here is
/// through and the copy it left is gone: of what came while it was carried,
/// told where it was no more. The other machines read their Arcs again by it.
pub fn moved(tx: &mut Tx<'_>, task: ThreadId) -> Result<(), Error> {
    if !open_arc(tx.sql(), task)? {
        return Ok(());
    }
    queue(tx, task, |up| CatchUp { moved: true, ..up })
}

/// Queues the catch-up of `task`, an Arc its Person put off till now
/// ([`super::put_off`]), of what came meanwhile, in one turn: which opens
/// for the lines that wait alone too.
pub fn awake(tx: &mut Tx<'_>, task: ThreadId) -> Result<(), Error> {
    queue(tx, task, |up| CatchUp { awake: true, ..up })
}

/// Makes the other machines read their Arcs again at once, not after
/// [`super::FRESH`], as `task`, an Arc or one till now, changed what it asked
/// or hears, its kind or its archive (#4606): `at_turn` read there as an Arc's
/// catch-up reads it. Where it is `quiet`, as it asked now to be told of other
/// Tasks, it catches up by that read; else that keeps and tells nothing here.
/// A machine not reached reads them again as it is met, by the catch-up then.
pub(super) fn again_elsewhere(tx: &mut Tx<'_>, task: ThreadId, quiet: bool) -> Result<(), Error> {
    queue(tx, task, |up| CatchUp {
        quiet: true,
        only_read: !quiet,
        ..up
    })
}

/// Queues the catch-up `of` one Task, of no start.
fn queue(
    tx: &mut Tx<'_>,
    task: ThreadId,
    of: impl FnOnce(CatchUp) -> CatchUp,
) -> Result<(), Error> {
    let Some(agent) = store::agent_of(tx.sql(), task)? else {
        return Ok(());
    };
    let up = of(CatchUp::of(task, agent));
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
    rule: ArcSettings,
    holds: bool,
) -> Outcome {
    let Ok(CatchUp {
        arc,
        agent,
        quiet,
        back,
        moved,
        awake,
        only_read,
        opened,
    }) = CatchUp::deserialize(&effect.payload)
    else {
        return Outcome::Fail("a catch-up of an Arc that reads amiss".into());
    };
    // Its own waits open its turn there too, as before it was put off.
    let trusted = project.trusted();
    if !trusted && !(awake || moved) {
        return Outcome::Done;
    }
    if moved && effect.attempts == 0 {
        // Read while it was carried, they are without it.
        known.forget();
    }
    let whose = project.read(move |sql| starters::acts_for(sql, arc));
    let person = match whose.await {
        Ok(Some(person)) => person,
        Ok(None) => return Outcome::Done,
        Err(error) => return Outcome::Retry(error.to_string()),
    };
    if starters::left(&project, person) {
        return Outcome::Done;
    }
    // Its Person's archive of it alone ends their Later, and calls none.
    let hears = move |sql: &Connection| {
        let away = awake && store::hidden(sql, arc, person)?.is_some();
        // Put off anew since, it is told as it wakes from that.
        Ok::<_, Error>(!away && live(sql, arc, person)? && (quiet || !stopped(sql, arc)?))
    };
    if !trusted {
        let told = project.write(move |tx| {
            if hears(tx.sql())? && waits::takes_waiting(tx, arc)? {
                waits::tell_awake(tx, arc)?;
            }
            Ok(())
        });
        return match told.await {
            Ok(()) => Outcome::Done,
            Err(error) => Outcome::Retry(error.to_string()),
        };
    }
    let author = Participant::Agent(agent);
    if only_read {
        let read = project.read_everywhere("at_turn", author, serde_json::json!({}));
        read.await;
        return Outcome::Done;
    }
    // One that asked for no other Task reads none, on any machine, but as it
    // wakes with other news; and one put off reads as it wakes.
    let told_of = project.read(move |sql| {
        Ok(hears(sql)? && (awake || moved || !store::asked_tasks(sql, arc)?.is_empty()))
    });
    let told_of = match told_of.await {
        Ok(told_of) => told_of,
        Err(error) => return Outcome::Retry(error.to_string()),
    };
    if !told_of {
        if moved {
            // Put off, it is told nothing yet; the others learn where it is.
            let read = project.read_everywhere("at_turn", author, serde_json::json!({}));
            read.await;
        }
        return Outcome::Done;
    }
    if !quiet && !awake && effect.attempts == 0 {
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
    let again = !whole && !quiet && effect.attempts + 1 < CATCH_UP_TRIES;
    let unanswered = || Outcome::Retry("a machine of the Person's did not answer".into());
    // One that wakes is told at once what is known, and of the rest as its
    // machine answers.
    if again && !awake {
        return unanswered();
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
        if !hears(tx.sql())? {
            return Ok(());
        }
        // One that moved as it woke brought its news along.
        let lines = (awake || moved) && waits::takes_waiting(tx, arc)?;
        // What covers this Project as the Arc's own alone does since it landed.
        let landed = store::landed_at(tx.sql(), arc)?;
        let hears_here = starters::hears_project(tx.sql(), arc, here)?;
        let (mut fresh, mut asked_for) = (Vec::new(), Vec::new());
        for one in found {
            let started = one.started;
            let news = News::Task { started };
            let asked = asked_of(tx.sql(), (here, arc), one.project, news)?;
            // Since when it is told of such a Task.
            let own = one.project == here;
            let asked_at = |on: &WaitsOn| match own
                && tasks::only_as_own(&on.subject, here, hears_here, news)
            {
                true => on.since_here().max(landed),
                false => on.since_here(),
            };
            let Some(since) = asked.iter().map(asked_at).min() else {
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
                    led: one.led,
                };
                woken(tx, (here, one.project), true, person, &wake, rule)?;
                continue;
            }
            let once = Once {
                led: one.led,
                ..by_turn(one.task, one.cause, one.mark)
            };
            let first = told(tx, arc, once)?;
            if !quiet && came != Some(false) && first && tells.lets(Some(one.cause)) {
                fresh.push(one.task);
                asked_for.extend(asked);
            }
        }
        let new = fresh.len();
        // A whole read kept what still stands just now.
        if whole {
            forget_old(tx, arc)?;
        }
        if new == 0 {
            return match lines {
                true => waits::tell_awake(tx, arc),
                false => Ok(()),
            };
        }
        let (when, yours, came) = if back {
            (
                "While this machine and your Person's others did not reach each other",
                "While your machines did not reach each other",
                "came to",
            )
        } else if moved {
            // One from another machine left behind what it was told there.
            ("As you moved here", "As this Arc moved here", "stood at")
        } else if awake {
            (
                "While you were put off",
                "While this Arc was put off",
                "came to",
            )
        } else {
            (
                "While Banda was off here",
                "While Banda was off on this machine",
                "came to",
            )
        };
        let agent = format!(
            "{when}, {new} of your Person's Tasks {came} their turn. \
             `tasks` with `scope: person` shows them."
        );
        let says = match new {
            1 => format!("{yours}, a Task of yours {came} your turn."),
            _ => format!("{yours}, {new} of your Tasks {came} your turn."),
        };
        // The one Task it is of is named as a wake names it.
        let task = match fresh[..] {
            [one] => Some(one),
            _ => None,
        };
        let meant = tasks::meant_by(&asked_for);
        // The news of its own waits is held by no bound.
        let bound = rule.turns_a_day.filter(|_| !lines);
        waits::tell_within(tx, arc, (&says, &agent), task, &meant, bound)
    };
    match project.write(caught).await {
        Ok(()) if again => unanswered(),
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
                led: None,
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
