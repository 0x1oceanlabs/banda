//! Arcs (ADR 0185): a Task its Person made an Arc, which keeps their work
//! in view. This is the one place a Task's kind is written, and what an
//! Arc hears: every Project, or those it names (decision 7). What wakes
//! it is `wakes.rs`'s; how the window shows it is a later slice (#2748).
//!
//! A Person has one main Arc, and the others are under it (ADR 0187). The
//! Person starts an Arc ([`start`]) or makes one of a Task ([`make`]), and
//! the Agent of their main Arc makes one of a Task of its own Project; no
//! other Agent does. Which Arc is main is elected
//! here, never asked: where a Person has none, the oldest of their Arcs
//! on the machines that answered, soon after a start, at once otherwise,
//! written by its own Project alone, so two machines that see each other
//! come to the same one without talking ([`elect`]).

use crate::model::{ArcOf, ArcsUnread, Fact, TaskKind, ThreadId, WaitsFor};
use crate::starters::Reader;
use crate::{emit, rules, starters, store};
use banda_kernel::{
    AgentId, Call, Effect, Error, ModuleProject, Outcome, Participant, PersonId, ProjectId,
    Refusal, Retry, Right, Tx, WeakModuleProject,
};
use rusqlite::{Connection, params};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;
use ts_rs::TS;

/// The effect that elects a Person's main Arc where they have none.
pub const ELECT: &str = "arc-main";

/// Where an Arc's Agent reads what an Arc is: the Banda skill's topic
/// `arc`, `apps/agents/skill/arc.md`, the one text of it (#4293).
pub const TOPIC: &str = "The Banda skill's topic `arc` says what an Arc is and what you owe \
                         your Person: read it before you reply. \
                         While this Task is an Arc, delegate in the background unless your Person \
                         says otherwise. Keep conversation and quick answers here. When they ask \
                         you to investigate or carry out work, check `tasks` first. For work not \
                         already assigned, use `send` at once to ask a suitable ordinary Task or \
                         start one, never an Arc. End your turn and check the result when it \
                         comes back. A wake or an Agent's message is no new request from your Person.";

/// How often an election runs: as an engine starts it first lets the
/// network join. Where a machine of the Person's did not answer, it reads
/// on while a main is here, and while its write failed, some hour in all,
/// ten minutes apart at the end, to heal two mains (#3206); a write that
/// failed waits for the next start.
const ELECT_TRIES: u32 = 16;

/// The try from which an election at a start elects among the machines
/// that answered: its fifth, some 15 s on as the waits double from a
/// second, when the roads that are up have opened. A machine that does not
/// answer is the usual day, as a laptop closed, so none holds it longer
/// (#3206). An election that is not at a start elects on its first read.
const ELECT_EARLY: u32 = 4;

/// Its waits between those runs.
pub const ELECT_WAITS: Retry =
    Retry::tries(ELECT_TRIES).waiting(Duration::from_secs(1), Duration::from_secs(600));

/// What `agents.make_arc` is asked: a Task, and whether it is an Arc from
/// now, or an ordinary Task again.
#[derive(Deserialize, TS, JsonSchema)]
#[ts(export_to = "agents/")]
pub struct MakeArc {
    pub(crate) task: ThreadId,
    arc: bool,
    /// The Projects it may read and be told of; none for every Project.
    #[serde(default)]
    #[ts(optional)]
    hears: Option<Vec<ProjectId>>,
}

/// What `agents.send` is asked of a new Task that is an Arc from its first
/// message (#3299).
#[derive(Deserialize, TS, JsonSchema)]
#[ts(export_to = "agents/")]
pub struct NewArc {
    /// The Projects it may read and be told of; none for every one. Where it
    /// is elected its Person's main Arc, as their first one is, it hears
    /// every Project all the same (ADR 0187, decision 3).
    #[serde(default)]
    #[ts(optional)]
    hears: Option<Vec<ProjectId>>,
    /// Its name, as its Person gave it, so no turn names it; none to name
    /// it after its first turn, as any Task.
    #[serde(default)]
    #[ts(optional)]
    title: Option<String>,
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
/// `Trust`; or by an Agent, whose main Arc makes one of a Task (ADR 0187,
/// decision 5).
pub async fn may_start(call: &Call, task: Option<ThreadId>, arc: &NewArc) -> Result<(), Refusal> {
    let Participant::Person(_) = call.participant() else {
        return Err(Refusal::forbidden(
            "Only your Person starts an Arc; their main Arc makes one of a Task, with \
             agents.make_arc.",
        ));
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
/// Its first session is told of its Memory as it opens.
pub fn start(
    tx: &mut Tx<'_>,
    author: Participant,
    trusted: bool,
    task: ThreadId,
    NewArc { hears, .. }: NewArc,
) -> Result<(), Error> {
    let arc = true;
    make(tx, author, trusted, MakeArc { task, arc, hears })?;
    Ok(())
}

/// Makes `task` an Arc, or an ordinary Task again, in a Project that is
/// `trusted` or not: an Arc is made only in a trusted one (ADR 0185,
/// decision 4). `author` is the Person, whose `Trust` the caller checked,
/// or the Agent of their main Arc ([`by_main_arc`]). Their main Arc is
/// never turned back. One of that kind already stays as it is. What
/// changed: one that became an Arc now has its Person's main Arc elected,
/// where they have none.
pub fn make(
    tx: &mut Tx<'_>,
    author: Participant,
    trusted: bool,
    MakeArc { task, arc, hears }: MakeArc,
) -> Result<Changed, Error> {
    if arc && !trusted {
        return Err(only_trusted().into());
    }
    let made = store::thread(tx.sql(), task)?
        .ok_or_else(|| Refusal::not_found("There is no such Task."))?;
    match author {
        Participant::Agent(agent) => {
            let makes = arc && made.kind != TaskKind::Arc;
            by_main_arc(tx.sql(), agent, task, makes)?
        }
        Participant::Machine(_) => return Err(only_the_main_arc().into()),
        Participant::Person(_) => {}
    }
    let hears = hears
        .filter(|hears| arc && !hears.is_empty())
        .map(|hears| store::json(&hears))
        .transpose()?;
    if !arc {
        rules::kept(made.main, "turned back into a Task")?;
    } else if hears.is_some() {
        rules::kept(made.main, "narrowed to some Projects")?;
    }
    let (kind, was) = (if arc { TaskKind::Arc } else { TaskKind::Task }, made.kind);
    if kind == was && hears == starters::named_hears(tx.sql(), task)? {
        return Ok(Changed::Not);
    }
    store::set_kind(tx.sql(), task, kind, hears.as_deref())?;
    emit(tx, author, task, &Fact::ThreadKind { thread: task, kind })?;
    Ok(match (was, kind) {
        (TaskKind::Task, TaskKind::Arc) => {
            elect_later(tx, false)?;
            Changed::Became
        }
        (TaskKind::Arc, TaskKind::Task) => Changed::TurnedBack,
        _ => Changed::Not,
    })
}

/// What [`make`] changed of a Task's kind.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Changed {
    /// It became an Arc now.
    Became,
    /// An Arc till now, it is an ordinary Task again.
    TurnedBack,
    /// Its kind is as it was: what it hears may have changed.
    Not,
}

/// Refuses `agent` unless it is the Agent of its Person's main Arc here,
/// in a Project trusted, making `task`, a Task of their own, an Arc (ADR
/// 0187, decision 5): who it is comes from its call, never from what it
/// asks. No Agent turns an Arc back, nor changes what one hears: `makes`
/// is false.
fn by_main_arc(sql: &Connection, agent: AgentId, task: ThreadId, makes: bool) -> Result<(), Error> {
    if !makes {
        return Err(Refusal::forbidden("Only your Person changes an Arc.").into());
    }
    let own = match store::thread_of(sql, agent)? {
        Some(own) => store::thread(sql, own)?,
        None => None,
    };
    let Some(own) = own.filter(|own| own.kind == TaskKind::Arc && own.main) else {
        return Err(only_the_main_arc().into());
    };
    let person = starters::acts_for(sql, own.id)?;
    if person.is_none() || starters::acts_for(sql, task)? != person {
        return Err(Refusal::forbidden("That Task is not your Person's.").into());
    }
    Ok(())
}

fn only_trusted() -> Refusal {
    Refusal::forbidden("A Task becomes an Arc only in a Project its Person trusts.")
}

fn only_the_main_arc() -> Refusal {
    Refusal::forbidden(
        "Only your Person, or their main Arc, makes an Arc, and the main Arc only of a Task of its \
         own Project.",
    )
}

/// The [`ELECT`] effect: `started` as the engine opened the Project, so
/// the network joins first.
#[derive(Deserialize, Serialize)]
struct Elect {
    started: bool,
}

/// Whether an Arc is here, as `starters::arcs` reads them: one cheap read,
/// where a [`pass`] reads each Arc's Agent.
fn holds_arc(sql: &Connection) -> Result<bool, Error> {
    let holds = "SELECT EXISTS (SELECT 1 FROM agents_threads
                  WHERE kind = 'arc' AND archived IS NULL)";
    Ok(sql.query_row(holds, params![], |row| row.get(0))?)
}

/// Queues an election of this Project's Arcs' Persons' main Arc, where
/// it has an Arc. Its key is its time: one still retrying from before a
/// restart does not hold it back.
pub fn elect_later(tx: &mut Tx<'_>, started: bool) -> Result<(), Error> {
    if holds_arc(tx.sql())? {
        let key = format!("{ELECT}:{}", tx.now());
        tx.enqueue(ELECT, &key, &Elect { started })?;
    }
    Ok(())
}

/// What the core writes as an Arc, by its Agent, becomes its Person's main
/// one, or is main no more.
pub type Turned = fn(&mut Tx<'_>, AgentId, ThreadId, bool) -> Result<(), Error>;

/// This Project's Arcs, by Person: each with its Agent, and those of them
/// that are main.
type Here = BTreeMap<PersonId, (Vec<(ThreadId, AgentId)>, Vec<ThreadId>)>;

/// Elects the main Arc of each Person with Arcs here and none main: where
/// every machine of theirs answered `agents.arcs`, or from its early try
/// ([`ELECT_EARLY`]) those that did, and no Arc there is main, the oldest
/// of all, the lowest ID, if it is of this Project ([`decide`]). One asleep, in a Project not
/// trusted, is not elected, but main there counts.
///
/// Two elections may make two main Arcs: at once, or apart on two
/// machines while one was away (#3206); a read waits for every Project
/// here to open first (#3186). Of all main ones read, the lowest ID stays,
/// and each Project turns back its own others: so a Project reads once
/// more after it elected, an election that did not hear every machine
/// reads again its hour long while one is main here, and [`read_on`]
/// reads after that, electing where none is main any more.
pub async fn elect(project: ModuleProject, turned: Turned, effect: &Effect) -> Outcome {
    let Ok(Elect { started }) = Elect::deserialize(&effect.payload) else {
        return Outcome::Fail("an election of a main Arc that reads amiss".into());
    };
    if !project.trusted() {
        return Outcome::Done;
    }
    if started && effect.attempts == 0 {
        return Outcome::Retry("the network joins first".into());
    }
    let partly = !started || effect.attempts >= ELECT_EARLY;
    match pass(&project, turned, Pass::Elects { partly }).await {
        Ok(true) if effect.attempts + 1 < ELECT_TRIES => {
            Outcome::Retry("a machine of the Person's did not answer".into())
        }
        // The kernel fails it after its last try.
        Err(error) => Outcome::Retry(error.to_string()),
        Ok(_) => Outcome::Done,
    }
}

/// How often a Project that holds an Arc reads the others ([`read_on`]).
pub(crate) const READ_ON: Duration = Duration::from_secs(600);

impl crate::Agents {
    /// Reads on for the main Arcs every `reads_on`, instead of ten minutes:
    /// a test's clock.
    pub fn reads_on_every(self, reads_on: Duration) -> Self {
        Self { reads_on, ..self }
    }
}

/// Reads on as long as `project` is open: `every` ([`READ_ON`]), where it
/// is trusted and holds an Arc, it turns its own main one back, as an
/// election does, once it reads a lower one elsewhere. Two main ones that
/// machines elected apart so meet within `every` of their machines meeting
/// (#3206), whichever was main longer. And it elects where every machine
/// answered twice running and none is main any more (#5412), as once its
/// Person was removed from the machine theirs is on. What is not written is
/// tried at the next.
pub async fn read_on(project: WeakModuleProject, turned: Turned, every: Duration) {
    // Who had no main Arc at the last read, known from that one alone.
    let mut without = BTreeSet::new();
    loop {
        tokio::time::sleep(every).await;
        let before = std::mem::take(&mut without);
        let Some(open) = project.upgrade() else {
            return;
        };
        let read_on = async {
            if open.trusted() && open.read(holds_arc).await? {
                let reads_on = Pass::ReadsOn {
                    before,
                    without: &mut without,
                };
                pass(&open, turned, reads_on).await?;
            }
            Ok::<_, Error>(())
        };
        if let Err(error) = read_on.await {
            tracing::warn!(%error, "a Project did not read on for its main Arc");
        }
    }
}

/// What a [`pass`] over a Project's Arcs does.
enum Pass<'a> {
    /// An election's: whether it may elect among those that answered
    /// ([`ELECT_EARLY`]).
    Elects { partly: bool },
    /// [`read_on`]'s: it elects only for one without a main Arc at the read
    /// `before` too, as every machine answered at both, and keeps who is
    /// `without` one at this. A machine away may hold it, and so may a
    /// Project on its way to another machine, which answers on neither.
    ReadsOn {
        before: BTreeSet<PersonId>,
        without: &'a mut BTreeSet<PersonId>,
    },
}

impl Pass<'_> {
    /// Whether it elects for `person`, and whether it heals, from a read
    /// `whole` or not, which found a main Arc of theirs or `none`: an
    /// election heals only where a machine did not answer, at a start too,
    /// as a read waits for every Project here to open (#3186).
    fn may(&mut self, person: PersonId, whole: bool, none: bool) -> (bool, bool) {
        match self {
            Pass::Elects { partly } => (whole || *partly, !whole),
            Pass::ReadsOn { before, without } if whole && none => {
                without.insert(person);
                (before.contains(&person), false)
            }
            Pass::ReadsOn { .. } => (false, false),
        }
    }
}

/// Reads this Project's Arcs and every other's of their Persons, and
/// writes which here are main as [`decide`] says: whether it reads again.
/// Those of a member who was removed stay as they are.
async fn pass(project: &ModuleProject, turned: Turned, mut how: Pass<'_>) -> Result<bool, Error> {
    let id = project.id();
    let here = project.read(move |sql| arcs_here(sql, id)).await?;
    let mut waits = false;
    for (person, (arcs, mains)) in here {
        let Some(&(_, agent)) = arcs.first() else {
            continue;
        };
        if starters::left(project, person) {
            continue;
        }
        let (listed, answered, reached) = starters::arcs_elsewhere(project, agent).await;
        let local: Vec<_> = arcs.iter().map(|(arc, _)| *arc).collect();
        let whole = answered && reached;
        let none = mains.is_empty() && !listed.iter().any(|arc| arc.main);
        let (elects, heals) = how.may(person, whole, none);
        let (writes, reads) = decide(&local, &mains, &listed, elects, heals);
        waits |= reads;
        for (arc, main) in writes {
            // Not written, it reads again: the Arc may be archived since.
            let set = move |tx: &mut Tx<'_>| set_main(tx, id, person, (arc, main), turned);
            match project.write(set).await {
                Ok(written) => waits |= !written,
                Err(error) => {
                    tracing::warn!(%error, "a main Arc was not written");
                    waits = true;
                }
            }
        }
    }
    Ok(waits)
}

/// What an election decides of one Person, from `arcs`, theirs here,
/// those of them `mains`, and those `listed` elsewhere: which Arcs here to
/// write main or not, and whether it reads again. Of the mains read, the
/// lowest stays. With none, once it `elects`, the oldest awake is
/// elected by its own Project; until a main is read here, it reads again,
/// as that election may have ended, and one written reads once more. Where it
/// `heals`, it reads on while a main is here, to turn it back once a
/// lower one is read.
fn decide(
    arcs: &[ThreadId],
    mains: &[ThreadId],
    listed: &[ArcOf],
    elects: bool,
    heals: bool,
) -> (Vec<(ThreadId, bool)>, bool) {
    let theirs = listed.iter().filter(|arc| arc.main).map(|arc| arc.task);
    if let Some(lowest) = mains.iter().copied().chain(theirs).min() {
        let others = mains.iter().filter(|main| **main != lowest);
        let back = others.map(|main| (*main, false)).collect();
        return (back, heals && !mains.is_empty());
    }
    if !elects {
        return (Vec::new(), true);
    }
    let awake = listed.iter().filter(|arc| !arc.asleep).map(|arc| arc.task);
    let Some(oldest) = arcs.iter().copied().chain(awake).min() else {
        return (Vec::new(), false);
    };
    let writes = arcs.contains(&oldest).then_some((oldest, true));
    (writes.into_iter().collect(), true)
}

/// This Project's Arcs, not archived, by Person.
fn arcs_here(sql: &Connection, id: ProjectId) -> Result<Here, Error> {
    let mut here = Here::new();
    for (person, agent, arc) in starters::arcs(sql, id)? {
        let theirs = here.entry(person).or_default();
        theirs.0.push((arc.task, agent));
        if arc.main {
            theirs.1.push(arc.task);
        }
    }
    Ok(here)
}

/// Makes `arc` its `person`'s main Arc, while it is an Arc of theirs here
/// and none of theirs here is main since: the oldest of all may be another
/// Project's, which elects it itself. Or, not `main`, turns `arc`, a main
/// Arc of theirs here, back to one under it, as a lower one is main. What
/// else comes of it `turned` writes with it. False when `arc` is no longer
/// here: the election reads again.
fn set_main(
    tx: &mut Tx<'_>,
    id: ProjectId,
    person: PersonId,
    (arc, main): (ThreadId, bool),
    turned: Turned,
) -> Result<bool, Error> {
    let Some((arcs, mains)) = arcs_here(tx.sql(), id)?.remove(&person) else {
        return Ok(false);
    };
    let Some(&(_, agent)) = arcs.iter().find(|(one, _)| *one == arc) else {
        return Ok(false);
    };
    let stands = match main {
        true => !mains.is_empty(),
        false => !mains.contains(&arc),
    };
    if stands {
        return Ok(true);
    }
    store::set_main(tx.sql(), arc, main)?;
    // No one asked it: the fact is the Arc's own.
    let (author, kind) = (Participant::Agent(agent), TaskKind::Arc);
    emit(tx, author, arc, &Fact::ThreadKind { thread: arc, kind })?;
    turned(tx, agent, arc, main)?;
    Ok(true)
}

/// The Project's Arcs not archived, but another Person's
/// ([`starters::of_another`]), their unread messages added
/// (`store::unread`) by the marks of the Person the list is read for,
/// none where it is read for no one, and those that have any, the latest
/// first, with what waits in its outbox for a machine away, `waiting`
/// (#3188): what its list says for the Arcs' folder, whatever the list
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
    use crate::model::{Settings, ThreadSummary};

    /// A Task started by `person`, with its Agent.
    fn task(sql: &Connection, person: PersonId) -> (ThreadId, AgentId) {
        let summary = ThreadSummary {
            kind: TaskKind::Task,
            main: false,
            id: ThreadId::new(),
            harness: "fake".to_owned(),
            title: "Work".to_owned(),
            updated_at: 0,
            was: None,
            copy: None,
            plan: Vec::new(),
        };
        let (agent, started) = (AgentId::new(), Participant::Person(person));
        store::insert_thread(sql, &summary, agent, started, &Settings::default()).unwrap();
        (summary.id, agent)
    }

    /// An Arc listed elsewhere, main or not.
    fn listed(task: ThreadId, main: bool) -> ArcOf {
        ArcOf {
            task,
            project: ProjectId::new(),
            hears: None,
            asked: Some(Vec::new()),
            main,
            asleep: false,
        }
    }

    #[test]
    fn a_machine_that_does_not_answer_holds_the_election_until_it_may_elect() {
        let (older, newer) = (ThreadId::new(), ThreadId::new());
        let elsewhere = [listed(newer, false)];
        // Some machine did not answer: it reads again, and writes nothing.
        let decided = decide(&[older], &[], &elsewhere, false, false);
        assert_eq!(decided, (vec![], true));
        // Once it may, those that answered elect the oldest.
        let decided = decide(&[older], &[], &elsewhere, true, false);
        assert_eq!(decided, (vec![(older, true)], true));
        // The oldest is another Project's: it writes it, not this one.
        let decided = decide(&[newer], &[], &[listed(older, false)], true, false);
        assert_eq!(decided, (vec![], true));
        // A main read anywhere stays, whether it may elect or not: the lower ID, and
        // this Project turns its own other back.
        let decided = decide(&[newer], &[newer], &[listed(older, true)], true, false);
        assert_eq!(decided, (vec![(newer, false)], false));
        // It heals only where a machine did not answer, at a start or not
        // (#3186).
        let person = PersonId::new();
        let elects = |partly, whole| Pass::Elects { partly }.may(person, whole, true);
        assert_eq!(elects(false, true), (true, false));
        assert_eq!(elects(false, false), (false, true));
        assert_eq!(elects(true, false), (true, true));
    }

    /// Reading on, it elects for a Person once every machine answered twice
    /// running and none was main (#5412): not after one that did not
    /// answer, nor after a main Arc was read, nor for another Person.
    #[test]
    fn reading_on_elects_once_no_main_arc_was_read_twice_running() {
        let (ann, bo) = (PersonId::new(), PersonId::new());
        let mut without = BTreeSet::new();
        // Each round reads for some, and says for whom it elects.
        let mut round = |reads: &[(PersonId, bool, bool)]| {
            let before = std::mem::take(&mut without);
            let without = &mut without;
            let mut pass = Pass::ReadsOn { before, without };
            let mut elects = Vec::new();
            for &(person, whole, none) in reads {
                let (did, heals) = pass.may(person, whole, none);
                assert!(!heals);
                elects.extend(did.then_some(person));
            }
            elects
        };
        let none: &[PersonId] = &[];
        assert_eq!(round(&[(ann, true, true)]), none);
        assert_eq!(round(&[(ann, false, true), (bo, true, true)]), none);
        assert_eq!(round(&[(ann, true, true), (bo, true, true)]), [bo]);
        assert_eq!(round(&[(ann, true, false)]), none);
        assert_eq!(round(&[(ann, true, true)]), none);
        // A round that read nothing, as while the Project is not trusted.
        assert_eq!(round(&[]), none);
        assert_eq!(round(&[(ann, true, true)]), none);
        assert_eq!(round(&[(ann, true, true)]), [ann]);
        assert_eq!(round(&[(ann, true, true)]), [ann]);
    }

    #[test]
    fn the_agent_of_a_main_arc_makes_arcs_of_its_persons_tasks_alone() {
        let sql = Connection::open_in_memory().unwrap();
        for migration in store::MIGRATIONS {
            sql.execute_batch(migration).unwrap();
        }
        let (person, other) = (PersonId::new(), PersonId::new());
        let refused = |made: Result<(), Error>| assert!(made.is_err());
        let (main, by_main) = task(&sql, person);
        let (under, by_under) = task(&sql, person);
        let (mine, _) = task(&sql, person);
        let (theirs, _) = task(&sql, other);
        let (their_main, by_their_main) = task(&sql, other);
        for (arc, is_main) in [(main, true), (under, false), (their_main, true)] {
            store::set_kind(&sql, arc, TaskKind::Arc, None).unwrap();
            store::set_main(&sql, arc, is_main).unwrap();
        }

        by_main_arc(&sql, by_main, mine, true).unwrap();
        // Nor turns one back, nor changes what one hears.
        refused(by_main_arc(&sql, by_main, under, false));
        // An Arc under it makes none; nor a main Arc another Person's.
        refused(by_main_arc(&sql, by_under, mine, true));
        refused(by_main_arc(&sql, by_main, theirs, true));
        refused(by_main_arc(&sql, by_their_main, mine, true));
        by_main_arc(&sql, by_their_main, theirs, true).unwrap();
    }
}
