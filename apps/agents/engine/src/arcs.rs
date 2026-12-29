//! Arcs (ADR 0185): a Task its Person made an Arc, which keeps their work
//! in view. This is the one place a Task's kind is written, what an Arc
//! hears, every Project or those it names (ADR 0207), and where it stands
//! among its Person's Arcs. What wakes it is `wakes.rs`'s.
//!
//! Every Arc is equal (ADR 0227): its Person alone starts one ([`start`])
//! or makes one of a Task ([`make`]), as many as they want, and turns any
//! back. The first they have is told of every Task from its start, which
//! the core gives it in the same write ([`Changed::Became`]).

use crate::model::{ArcOf, ArcsUnread, Fact, TaskKind, ThreadId, WaitsFor};
use crate::starters::{By, Reader};
use crate::{emit, rules, starters, store};
use banda_kernel::{
    Call, Error, ModuleProject, Participant, PersonId, ProjectId, Refusal, Right, Tx,
};
use rusqlite::Connection;
use schemars::JsonSchema;
use serde::Deserialize;
use ts_rs::TS;

/// The effect by which an engine from before ADR 0227 elected a Person's
/// main Arc: one left queued at the update ends with nothing done.
pub const ELECTED: &str = "arc-main";

/// Where an Arc's Agent reads what an Arc is: the Banda skill's topic
/// `arc`, `apps/agents/skill/arc.md`, the one text of it (#4293).
pub const TOPIC: &str = "The Banda skill's topic `arc` says what an Arc is and what you owe \
                         your Person: read it before you reply.";

/// What `agents.make_arc` is asked: a Task, and whether it is an Arc from
/// now, or an ordinary Task again.
#[derive(Deserialize, TS, JsonSchema)]
#[ts(export_to = "agents/")]
pub struct MakeArc {
    pub(crate) task: ThreadId,
    pub(crate) arc: bool,
    /// The Projects it may read and be told of; none for every Project.
    #[serde(default)]
    #[ts(optional)]
    hears: Option<Vec<ProjectId>>,
    /// Whether its Person has an Arc listed that this engine does not count
    /// itself, as far as who asks knows: on another machine, or in a Project
    /// not trusted. Those of this machine's trusted Projects always count,
    /// said or not. An Arc made while its Person has none is told of every
    /// Task from its start (ADR 0227, decision 4); left out, none is known.
    #[serde(default)]
    #[ts(optional, as = "Option<bool>")]
    pub(crate) others: bool,
}

/// What `agents.place_arc` is asked: an Arc, and its place among its
/// Person's.
#[derive(Deserialize, TS, JsonSchema)]
#[ts(export_to = "agents/")]
pub struct PlaceArc {
    task: ThreadId,
    /// Where it stands: Arcs stand by their places compared as text. Up to
    /// 1000 hex digits in lower case, the last not `0`, so another always
    /// fits before it. Each Arc's row says its own (`ListedThread::place`).
    place: String,
}

/// What `agents.send` is asked of a new Task that is an Arc from its first
/// message (#3299).
#[derive(Deserialize, TS, JsonSchema)]
#[ts(export_to = "agents/")]
pub struct NewArc {
    /// The Projects it may read and be told of; none for every one.
    #[serde(default)]
    #[ts(optional)]
    hears: Option<Vec<ProjectId>>,
    /// Its name, as its Person gave it, so no turn names it; none to name
    /// it after its first turn, as any Task.
    #[serde(default)]
    #[ts(optional)]
    title: Option<String>,
    /// As [`MakeArc::others`].
    #[serde(default)]
    #[ts(optional, as = "Option<bool>")]
    pub(crate) others: bool,
}

impl NewArc {
    /// The name its Person gave it; none for a blank one.
    pub fn named(&self) -> Result<Option<String>, Refusal> {
        rules::title::named(self.title.as_deref())
    }
}

/// Refuses, before anything is made for it, a new Arc `call` may not
/// start: one that names a `task`, which [`make`] makes an Arc; in a
/// Project not trusted; under a name too long; by a Person with no
/// `Trust`; or by an Agent (ADR 0227, decision 3).
pub async fn may_start(call: &Call, task: Option<ThreadId>, arc: &NewArc) -> Result<(), Refusal> {
    let Participant::Person(_) = call.participant() else {
        return Err(only_the_person());
    };
    if task.is_some() {
        return Err(Refusal::invalid(
            "A new Arc names no Task: agents.make_arc makes an Arc of one.",
        ));
    }
    if !call.project().trusted() {
        return Err(only_trusted());
    }
    arc.named()?;
    call.allowed(Right::Trust).await
}

/// Makes `task`, started in this transaction by `author`, the Arc it was
/// asked to be ([`may_start`]), so nobody reads it as an ordinary Task.
/// Its first session is told of its Memory as it opens. What changed is as
/// [`make`] says it.
pub fn start(
    tx: &mut Tx<'_>,
    author: Participant,
    project: &ModuleProject,
    task: ThreadId,
    NewArc { hears, others, .. }: NewArc,
) -> Result<Changed, Error> {
    let arc = MakeArc {
        task,
        arc: true,
        hears,
        others,
    };
    // Trusted now, not as its Copy began to be made.
    make(tx, author, project, arc)
}

/// Adds to `others`, whether the caller has an Arc elsewhere, what the other
/// Projects of this machine list of theirs, unless it was said already. One
/// that does not answer has none: told twice is better than by none.
pub async fn others_here(call: &Call, others: &mut bool) {
    if !*others {
        let (listed, _) = starters::arcs_elsewhere(call.project(), call.participant()).await;
        *others = listed.iter().any(|arc| !arc.archived);
    }
}

/// Makes `task` an Arc, or an ordinary Task again, in `project`: an Arc is
/// made only in a trusted one (ADR 0185, decision 4). `author` is the
/// Person, whose `Trust` the caller checked; no Agent does (ADR 0227,
/// decision 3). An Arc is its own Person's alone to change or turn back: no
/// other member ends what it is told of. One of that kind already stays as it
/// is. A Task made an Arc stands last among its Person's; turned back, it
/// loses its place.
pub fn make(
    tx: &mut Tx<'_>,
    author: Participant,
    project: &ModuleProject,
    MakeArc {
        task,
        arc,
        hears,
        others,
    }: MakeArc,
) -> Result<Changed, Error> {
    let Participant::Person(by) = author else {
        return Err(only_the_person().into());
    };
    if arc && !project.trusted() {
        return Err(only_trusted().into());
    }
    let made = store::thread(tx.sql(), task)?.ok_or_else(no_task)?;
    if made.kind == TaskKind::Arc && starters::of_another(tx.sql(), project, task, by)?.is_some() {
        return Err(Refusal::forbidden("Only its own Person changes an Arc.").into());
    }
    let hears = hears
        .filter(|hears| arc && !hears.is_empty())
        .map(|hears| store::json(&hears))
        .transpose()?;
    let (kind, was) = (if arc { TaskKind::Arc } else { TaskKind::Task }, made.kind);
    if kind == was && hears == starters::kept_hears(tx.sql(), task)? {
        return Ok(Changed::Not);
    }
    // Read before it is one itself. What is known of others is of who asks,
    // so one made of another Person's Task is never taken for their first.
    let by = starters::names::of(tx.sql(), by)?;
    let own = starters::acts_for(tx.sql(), task)? == Some(by);
    let first = own && !others && !has_arc(tx.sql(), project.id(), by)?;
    let place = made_at(tx.now(), task);
    store::set_kind(tx.sql(), task, kind, hears.as_deref(), &place)?;
    emit(tx, author, task, &Fact::ThreadKind { thread: task, kind })?;
    Ok(match (was, kind) {
        (TaskKind::Task, TaskKind::Arc) => Changed::Became { first },
        (TaskKind::Arc, TaskKind::Task) => Changed::TurnedBack,
        _ => Changed::Not,
    })
}

/// What [`make`] changed of a Task's kind.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Changed {
    /// It became an Arc now, its Person's `first`: they have no other listed.
    /// The core has it told of every Task then (ADR 0227, decision 4).
    Became { first: bool },
    /// An Arc till now, it is an ordinary Task again.
    TurnedBack,
    /// Its kind is as it was: what it hears may have changed.
    Not,
}

/// Whether `person` has an Arc in the Project `here`, but those in the
/// Archive, or in theirs alone.
fn has_arc(sql: &Connection, here: ProjectId, person: PersonId) -> Result<bool, Error> {
    let arcs = starters::arcs(sql, here)?;
    let listed = |(whose, _, arc): &(_, _, ArcOf)| *whose == person && !arc.archived;
    Ok(arcs.iter().any(listed))
}

/// The place of an Arc made of `task` `at` a moment, in milliseconds since
/// the epoch: after every one made before. Its end is of the Arc's own ID,
/// so no two are equal, and is never `0`, so another fits before it. The
/// update gave the Arcs there were theirs by the same rule
/// (`store/migrations.rs`), and a window ends one it makes the same way.
fn made_at(at: i64, task: ThreadId) -> String {
    let id = task.to_string();
    format!("{at:012x}{}8", &id[id.len() - 12..])
}

/// The longest place an Arc is given, in digits: each drop into one gap
/// takes at most one digit more, so it bounds a call by hand alone.
const LONGEST: usize = 1000;

/// Refuses a place that is not as [`PlaceArc::place`] says.
fn may_stand(place: &str) -> Result<(), Refusal> {
    let digit = |one: u8| matches!(one, b'0'..=b'9' | b'a'..=b'f');
    if place.is_empty()
        || place.len() > LONGEST
        || place.ends_with('0')
        || !place.bytes().all(digit)
    {
        return Err(Refusal::invalid(format!(
            "An Arc's place is up to {LONGEST} hex digits in lower case, the last not 0."
        )));
    }
    Ok(())
}

/// Puts an Arc at its place among its Person's, as `author` says, a Person
/// or an Agent of a trusted Project (ADR 0162): only the Arc of who calls,
/// or of the Person that Agent works for now, known where its Task is of
/// this Project. One there already stays, and nothing is written.
pub fn put(
    tx: &mut Tx<'_>,
    author: Participant,
    by: By,
    project: &ModuleProject,
    PlaceArc { task, place }: PlaceArc,
) -> Result<(), Error> {
    may_stand(&place)?;
    let kind = store::thread(tx.sql(), task)?.ok_or_else(no_task)?.kind;
    if kind != TaskKind::Arc {
        return Err(Refusal::conflict("Only an Arc has a place among the Arcs.").into());
    }
    let person = match by.person {
        Some(person) => Some(person),
        None => starters::behind(tx.sql(), author)?,
    };
    let own = match person {
        Some(person) => starters::of_another(tx.sql(), project, task, person)?.is_none(),
        None => false,
    };
    if !own {
        return Err(Refusal::forbidden("Only its own Person places an Arc.").into());
    }
    if store::place(tx.sql(), task)?.as_ref() == Some(&place) {
        return Ok(());
    }
    store::set_place(tx.sql(), task, &place)?;
    // A list reads the row again at it, as at what an Arc hears.
    emit(tx, author, task, &Fact::ThreadKind { thread: task, kind })
}

fn no_task() -> Refusal {
    Refusal::not_found("There is no such Task.")
}

fn only_the_person() -> Refusal {
    Refusal::forbidden("Only your Person makes or changes an Arc: offer it to them.")
}

fn only_trusted() -> Refusal {
    Refusal::forbidden("A Task becomes an Arc only in a Project its Person trusts.")
}

/// The Project's Arcs not archived, but another Person's
/// ([`starters::of_another`]), their unread messages added
/// (`store::unread`) by the marks of the Person the list is read for,
/// none where it is read for no one, and those that have any, the latest
/// first, with what waits in its outbox for a machine away, `waiting`
/// (#3188): what its list says for the Arcs' section, whatever the list
/// keeps ([`ArcsUnread`]).
pub fn unread(
    sql: &Connection,
    project: &ModuleProject,
    reader: Reader,
    waiting: Vec<WaitsFor>,
) -> Result<ArcsUnread, Error> {
    let mut sum = ArcsUnread {
        waiting,
        ..ArcsUnread::default()
    };
    let Some(person) = reader.person() else {
        return Ok(sum);
    };
    let mut arcs = sql.prepare(
        "SELECT id FROM agents_threads
         WHERE kind = 'arc' AND archived IS NULL
         ORDER BY updated_at DESC",
    )?;
    let arcs = arcs.query_map([], |row| row.get::<_, ThreadId>(0))?;
    for arc in arcs {
        let arc = arc?;
        let unread = store::unread(sql, arc, person)?;
        if unread > 0 && starters::of_another(sql, project, arc, person)?.is_none() {
            sum.unread = sum.unread.saturating_add(unread);
            sum.of.push(arc);
        }
    }
    Ok(sum)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A place made stands after every one made before, two of one moment
    /// apart, and a call's is refused where nothing could fit before it.
    #[test]
    fn a_place_made_is_last_its_own_and_one_that_may_stand() {
        let (one, other) = (ThreadId::new(), ThreadId::new());
        let made = made_at(1_766_000_000_000, one);
        assert_eq!(made.len(), 25);
        assert!(made < made_at(1_766_000_000_001, other));
        assert!(made_at(0, one) < made);
        assert_ne!(made, made_at(1_766_000_000_000, other));
        may_stand(&made).unwrap();
        may_stand(&"1".repeat(LONGEST)).unwrap();
        for refused in ["", "0", "a0", "A1", "g1", "1 ", &"1".repeat(LONGEST + 1)] {
            assert!(may_stand(refused).is_err(), "{refused:?}");
        }
    }
}
