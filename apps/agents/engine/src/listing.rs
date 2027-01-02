//! What a list of Tasks reads of each (ADR 0103, decision 10; ADR 0098):
//! the store's rows, with the rules that say what they show. Who asks a
//! Question, what names a sub-agent, a Crew in brief, and whether the
//! latest turn went into a wait are the rules' (`lanes`, `crews`, `waits`);
//! the rows are the store's, which calls no rule (P5-1).

use crate::doing::AtWork;
use crate::model::{
    Asking, CrewBrief, CrewId, LISTED_MESSAGE, LatestTurn, ListedThread, Ring, SubagentId,
    Subagents, TaskKind, ThreadId, WaitsOn,
};
use crate::rings::{self, Rings};
use crate::rules::title::{one_line, plain};
use crate::starters::{self, By, Reader};
use crate::store;
use banda_kernel::{Error, PersonId};
use rusqlite::Connection;

/// The Project's Threads, the latest first, each with where its work
/// stands and what it does now, from `doing`: memory's, not the store's,
/// read before them. A Thread takes what its latest turn does while that
/// runs, so one whose turn ended or was handed over meanwhile takes none.
/// All of them, or `only` that one; the latest `limit` of them and every
/// one its reader pinned, reading no more than those. Each with the
/// marks of whom it is read for ([`Reader`]; #3425): where that is each
/// Task's own Person, the owner's pins keep those past `limit`; and how
/// it reaches that Person, as `rings` says whom ([`rings`]): one who
/// never wrote in it sees no mark. What only a Person reads, an Arc's
/// `hears` and a wait's words, is for the one who calls, `by`'s.
pub fn listed(
    sql: &Connection,
    doing: &AtWork,
    (only, limit): (Option<ThreadId>, Option<u16>),
    (by, reader, rings): (By, Reader, Rings),
) -> Result<Vec<ListedThread>, Error> {
    let marks_of = match reader {
        Reader::One(person) => Some(person),
        Reader::NoOne => None,
        Reader::EachOwn => Some(by.owner),
    };
    let rows = store::thread_rows(sql, only, limit, marks_of)?;
    // Each Task's own Person's marks, read for these rows at once: who
    // each acts for, then their marks.
    let mut each = match reader {
        Reader::One(_) | Reader::NoOne => None,
        Reader::EachOwn => {
            let ids: Vec<ThreadId> = rows.iter().map(|(thread, ..)| thread.id).collect();
            Some((
                starters::acts_for_each(sql, &ids)?,
                store::marks_of(sql, &ids)?,
            ))
        }
    };
    rows.into_iter()
        .map(|(thread, (agent, parent), plan_mode, (archived, marks))| {
            let (person, (later, mut seen, pinned, hidden)) = match &mut each {
                None => (marks_of, marks),
                Some((persons, marks)) => {
                    let person = persons.get(&thread.id).copied().flatten();
                    let person = person.unwrap_or(by.owner);
                    let marks = marks.remove(&(thread.id, person)).unwrap_or_default();
                    (Some(person), marks)
                }
            };
            let last = store::last_begun(sql, thread.id)?;
            let mut latest = store::latest_told(sql, thread.id)?;
            if let Some(latest) = latest.as_mut() {
                (latest.into_wait, latest.quiet) = crate::waits::of_latest(sql, latest.turn)?;
                if latest.rested.is_some() {
                    let after = store::outlasted(sql, thread.id, latest.turn)?;
                    latest.rested = latest.rested.max(after);
                }
                // Seen by the end of a silent turn after it, it is seen.
                let place = |turn| store::ended_turn(sql, thread.id, turn);
                if last.as_ref().is_some_and(|last| last.turn != latest.turn)
                    && let Some(saw) = seen
                    && place(saw)? > place(latest.turn)?
                {
                    seen = Some(latest.turn);
                }
            }
            let now = latest.as_ref().and_then(|latest| {
                let (turn, now) = doing.get(&thread.id)?;
                let runs = latest.turn == *turn && latest.state.running();
                runs.then(|| now.clone())
            });
            let asking = asking(sql, thread.id)?;
            // Asked only of one that may call: it asks, its latest turn
            // ended unseen, or a step of its Plan waits.
            let ended = (latest.as_ref()).filter(|latest| !latest.state.running());
            let may_call = !asking.is_empty()
                || ended.is_some_and(|latest| seen != Some(latest.turn))
                || crate::plans::waits(&thread.plan).is_some();
            // Read for no one, it calls no one: what it asks shows, and
            // is no reader's turn.
            let rung = match person {
                Some(person) if may_call => rings::of(sql, thread.id, rings, (person, by.owner))?,
                Some(_) => Ring::Rings,
                None => Ring::Nothing,
            };
            // One who never wrote in it sees no mark: its latest turn that
            // ended reads as seen, and an Arc's messages as read; but one
            // they marked unread by hand stays so until they open it.
            let ended = ended.map(|latest| latest.turn);
            let by_hand = || store::cleared(sql, thread.id, person);
            let seen = match rung {
                // Read for no one, it is no one's to see.
                _ if person.is_none() => None,
                Ring::Nothing if seen.is_some() || !by_hand()? => ended.or(seen),
                _ => seen,
            };
            Ok(ListedThread {
                plan_mode,
                agent,
                parent,
                subagents: subagents(sql, thread.id, last.as_ref())?,
                crew: crew(sql, thread.id)?,
                crew_ended: store::crew_went_on(sql, thread.id, latest.as_ref())?,
                stands: None,
                can: None,
                manages: None,
                latest,
                starting: store::on_its_way(sql, thread.id)?,
                asking,
                message: store::latest_message(sql, thread.id)?
                    .map(|text| said(&text, &thread.title)),
                waits: worded(sql, store::waits(sql, thread.id)?, thread.id, by.person)?,
                later,
                seen,
                rung,
                unread: match (thread.kind, person) {
                    (TaskKind::Arc, Some(person)) if rung != Ring::Nothing => {
                        store::unread(sql, thread.id, person)?
                    }
                    (TaskKind::Arc | TaskKind::Task, _) => 0,
                },
                hears: starters::hears(sql, &thread, by.person)?,
                place: match thread.kind {
                    TaskKind::Arc => store::place(sql, thread.id)?,
                    TaskKind::Task => None,
                },
                of: None,
                archived,
                hidden,
                pinned,
                now: now.unwrap_or_default(),
                changed_lines: store::last_changed_lines(sql, thread.id)?,
                thread,
            })
        })
        .collect()
}

/// The start of `text`, a Task's latest message, as it reads (#4334); as
/// it is written where its `title` is so, from before titles were said as
/// they read, so a list sees that it says nothing new.
fn said(text: &str, title: &str) -> String {
    let titled = text.lines().next().map(str::trim) == Some(title);
    let plain = (!titled).then(|| {
        // Its spaces as a title's, also where a mark stood between two.
        let plain = plain::text(text);
        plain.lines().map(one_line).collect::<Vec<_>>().join("\n")
    });
    let said = plain.as_deref().unwrap_or(text);
    said.chars().take(LISTED_MESSAGE).collect()
}

/// `thread`'s `waits`, with what its Agent meant to do as each ends only
/// where `caller` is the Person it acts for (#3446): an Agent's words to
/// itself reach its Person, and no other Person or Agent.
fn worded(
    sql: &Connection,
    mut waits: Vec<WaitsOn>,
    thread: ThreadId,
    caller: Option<PersonId>,
) -> Result<Vec<WaitsOn>, Error> {
    let worded = waits.iter().any(|on| on.words.is_some());
    if worded && !starters::own(sql, thread, caller)? {
        waits.iter_mut().for_each(|on| on.words = None);
    }
    Ok(waits)
}

/// The Thread's Questions that still wait for an answer, the first asked
/// first, each with who asks it: a sub-agent by its label, a Crew's agent
/// by its Crew.
pub fn asking(sql: &Connection, thread: ThreadId) -> Result<Vec<Asking>, Error> {
    let mut asking = Vec::new();
    for (question, (sub, crew)) in store::asking_rows(sql, thread)? {
        let asker = asker(sql, sub, crew)?;
        asking.push(Asking { asker, ..question });
    }
    // Its side chats are in no list, so what they ask stands here (ADR 0209).
    for side in store::sides::beside(sql, thread)? {
        for (question, _) in store::asking_rows(sql, side)? {
            let asker = Some(store::sides::TITLE.to_owned());
            asking.push(Asking {
                asker,
                side: Some(side),
                ..question
            });
        }
    }
    Ok(asking)
}

/// Who asks a Question, in words: sub-agent `sub` by its label, else the
/// agent of Crew `crew` by its Crew; none for the Agent itself.
pub fn asker(
    sql: &Connection,
    sub: Option<SubagentId>,
    crew: Option<CrewId>,
) -> Result<Option<String>, Error> {
    match (sub, crew) {
        (Some(sub), _) => lane_label(sql, sub),
        (None, Some(crew)) => {
            Ok(store::crew_title(sql, crew)?.map(|title| crate::crews::asker(&title)))
        }
        (None, None) => Ok(None),
    }
}

/// What names sub-agent `sub` (ADR 0103, decision 17), among those started
/// beside it, by the same parent in the same turn; none for a lane no
/// longer kept.
pub fn lane_label(sql: &Connection, sub: SubagentId) -> Result<Option<String>, Error> {
    Ok(store::lane_beside(sql, sub)?.map(|(lane, siblings)| crate::lanes::label(&lane, &siblings)))
}

/// The Thread's direct sub-agents as its list says them (ADR 0103,
/// decision 10): how many work, and how many failed since `latest` began,
/// while the Thread works, its turn running or one of them working on
/// after it ended, and one of them works or failed. None otherwise.
fn subagents(
    sql: &Connection,
    thread: ThreadId,
    latest: Option<&LatestTurn>,
) -> Result<Option<Subagents>, Error> {
    let Some(latest) = latest else {
        return Ok(None);
    };
    let (working, failed, one) = store::subagents_at_work(sql, thread, latest.began)?;
    let works = latest.state.running() || working > 0;
    if !works || working + failed == 0 {
        return Ok(None);
    }
    let only = match one {
        Some(one) if working == 1 => lane_label(sql, one)?,
        _ => None,
    };
    Ok(Some(Subagents {
        working,
        failed,
        only,
    }))
}

/// The Thread's Crew at work as its list says it (ADR 0103, decision 10):
/// the one that started last.
fn crew(sql: &Connection, thread: ThreadId) -> Result<Option<CrewBrief>, Error> {
    Ok(store::working_crew(sql, thread)?.map(|crew| crate::crews::brief(&crew)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_listed_message_reads_as_its_title_does() {
        let text = "Do **it**\nnow";
        assert_eq!(said(text, "Do it now"), "Do it\nnow");
        assert_eq!(said(text, "Do **it**"), text, "a title from before");
        assert_eq!(said("run `` `a` `` now", ""), "run `a` now");
        let long = format!("{}**a**", "b ".repeat(98));
        assert_eq!(said(&long, "Bees"), format!("{}a", "b ".repeat(98)));
        assert_eq!(said(&"b".repeat(300), "").len(), LISTED_MESSAGE);
    }
}
