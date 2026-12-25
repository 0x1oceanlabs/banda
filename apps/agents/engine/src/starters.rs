//! Whom a Task is for (ADR 0179, decision 21; #3374): the kernel's port
//! `Starters`, which the engine wires as it wires git's `Copier`. A Task's
//! row keeps its author from its first step; one an Agent started is the
//! Person's of the Task whose Agent did, by `parent` or by that Agent's
//! own Task, up the chain. Each other who wrote a message into it, changed
//! one while it waited (#3407) or answered one of its Questions, in it or
//! up that chain, counts too. The kernel asks at each call of its Agent's,
//! and its Agent stands as the lowest role among them; where that fell,
//! the Task says so once. Its Arcs are read here too, each with whom it
//! acts for, and what one hears is said to that Person.

pub mod names;

use crate::model::{
    ArcOf, Body, Hears, ItemId, ListedThread, TaskKind, ThreadId, ThreadSummary, TurnId, gathered,
};
use crate::moving::{Carries, GIVEN_WITHIN};
use crate::rules::{self, Event};
use crate::{notices, store, writer};
use banda_kernel::access::Role;
use banda_kernel::{
    AgentId, Call, Code, Error, ModuleProject, Outcome, Participant, PersonId, ProjectId, Right, Tx,
};
use rusqlite::{Connection, OptionalExtension, params};
use std::collections::{HashMap, HashSet};

/// The port the kernel asks.
pub struct Starters;

#[async_trait::async_trait]
impl banda_kernel::Starters for Starters {
    fn module(&self) -> &'static str {
        "agents"
    }

    async fn acts_for(
        &self,
        project: &ModuleProject,
        agent: AgentId,
        thread: Option<uuid::Uuid>,
    ) -> Result<Option<(uuid::Uuid, Vec<Option<PersonId>>)>, Error> {
        let named = thread.and_then(|thread| thread.to_string().parse::<ThreadId>().ok());
        let read = project.read(move |sql| {
            let thread = match named {
                Some(thread) => Some(thread),
                None => store::thread_of(sql, agent)?,
            };
            // As its rows name them: the kernel knows their names itself,
            // and at once as they change.
            let persons = |thread| Ok::<_, Error>((thread, as_written(sql, thread)?));
            thread.map(persons).transpose()
        });
        let read = (read.await)
            .inspect_err(|error| tracing::warn!(%error, "whom a Task acts for is not read"))?;
        Ok(read.and_then(|(thread, persons)| Some((thread.to_string().parse().ok()?, persons))))
    }

    async fn fell(&self, project: &ModuleProject, thread: uuid::Uuid, now: Option<Role>) {
        let Ok(thread) = thread.to_string().parse::<ThreadId>() else {
            return;
        };
        let said = project.write(move |tx| {
            // Why, from what was written: one not known here, or a role.
            let unknown = writers(tx.sql(), thread)?[1..].contains(&None);
            say(tx, thread, fell_to(now, unknown))
        });
        if let Err(error) = said.await {
            tracing::warn!(%error, "that a Task's standing fell is not said");
        }
    }
}

/// Says `line` in `thread`, for the Person and for its Agent's next
/// prompt, unless the last line said of its standing was this one: each
/// fall is said once, after a restart too, and a fall after a rise again.
fn say(tx: &mut Tx<'_>, thread: ThreadId, line: &str) -> Result<(), Error> {
    let Some(agent) = store::agent_of(tx.sql(), thread)? else {
        return Ok(());
    };
    if said_last(tx.sql(), thread)?.as_deref() == Some(line) {
        return Ok(());
    }
    notices::post(tx, Participant::Agent(agent), thread, line)
}

/// The last line `thread` said of its standing, if it said one.
fn said_last(sql: &Connection, thread: ThreadId) -> Result<Option<String>, Error> {
    Ok(sql
        .query_row(
            "SELECT json_extract(body, '$.text') FROM agents_items WHERE thread = ?1 \
             AND json_extract(body, '$.kind') = 'notice' \
             AND json_extract(body, '$.text') IN (SELECT value FROM json_each(?2)) \
             ORDER BY at DESC, id DESC LIMIT 1",
            params![thread, serde_json::to_string(&FELL)?],
            |row| row.get(0),
        )
        .optional()?)
}

/// Who wrote into one Task: who started it, the authors of its messages,
/// who changed one while it waited and who answered its Harness's
/// Questions, each by its index (`agents_items_by_writer`,
/// `agents_items_by_editor`, `agents_items_by_answerer`), never by the
/// Task's every item: it is read before each of its Agent's calls.
const AUTHORS: &str = "SELECT author FROM agents_threads WHERE id = ?1 \
     UNION SELECT author FROM agents_items \
     WHERE thread = ?1 AND json_extract(body, '$.kind') = 'message' \
     UNION SELECT json_extract(body, '$.answered_by') FROM agents_items \
     WHERE thread = ?1 AND json_extract(body, '$.answered_by') IS NOT NULL \
     AND json_extract(body, '$.app') IS NULL \
     UNION SELECT edited.value FROM agents_items, json_each(body, '$.edited_by') AS edited \
     WHERE thread = ?1 AND json_extract(body, '$.edited_by') IS NOT NULL";

/// Whom `thread` is for: the Person who started it first ([`acts_for`]),
/// then each other who wrote a message into it, changed one while it
/// waited (#3407), or answered one of its Questions, in it or in a Task
/// up its chain, an Agent as the Persons of
/// its own Task; none in place of one not known here, as an Agent whose
/// Task this Project does not keep, a machine's message, an author it
/// cannot read, or a starter it cannot name. A notice
/// a Person's act left, as a card's step, counts for no one.
fn writers(sql: &Connection, thread: ThreadId) -> Result<Vec<Option<PersonId>>, Error> {
    (as_written(sql, thread)?.into_iter())
        .map(|one| one.map(|person| names::of(sql, person)).transpose())
        .collect()
}

/// [`writers`], each by the ID the rows have for them.
fn as_written(sql: &Connection, thread: ThreadId) -> Result<Vec<Option<PersonId>>, Error> {
    let started = started(sql, &[thread])?.remove(&thread).flatten();
    let mut writers = vec![started];
    let (mut tasks, mut passed) = (vec![thread], std::collections::HashSet::new());
    let mut authors = sql.prepare_cached(AUTHORS)?;
    let mut parents = sql.prepare_cached("SELECT parent FROM agents_threads WHERE id = ?1")?;
    while let Some(task) = tasks.pop() {
        if !passed.insert(task) {
            continue;
        }
        let parent = (parents.query_row(params![task], |row| row.get::<_, Option<ThreadId>>(0)))
            .optional()?
            .flatten();
        tasks.extend(parent);
        let read = authors.query_map(params![task], |row| row.get::<_, String>(0))?;
        for author in read {
            let one = match serde_json::from_str::<Participant>(&author?) {
                Ok(Participant::Person(person)) => Some(person),
                Ok(Participant::Agent(agent)) => match store::thread_of(sql, agent)? {
                    Some(of) => {
                        tasks.push(of);
                        continue;
                    }
                    None => None,
                },
                // A machine's word, which has no role (ADR 0182), or an
                // author this build cannot read: one not known here.
                Ok(Participant::Machine(_)) | Err(_) => None,
            };
            // One not known among the writers is kept though the starter,
            // first, is not known either.
            let seen = if one.is_some() {
                &writers[..]
            } else {
                &writers[1..]
            };
            if !seen.contains(&one) {
                writers.push(one);
            }
        }
    }
    Ok(writers)
}

/// The one Person the message `item` works for, whose own GitHub token its
/// turn holds if they keep one (#2950; `banda_harnesses::github`): its
/// author, where no other changed its words; for an Agent, and for what
/// Banda tells a Task's Agent, the one Person that Task is for
/// ([`writers`]). None where they are several, or one not known here: such
/// words never work with one Person's token.
pub fn works_for(sql: &Connection, item: ItemId) -> Result<Option<PersonId>, Error> {
    let Some((thread, item)) = store::item(sql, item)? else {
        return Ok(None);
    };
    let alone = |thread| Ok::<_, Error>(one(&writers(sql, thread)?));
    let Body::Message { edited_by, .. } = &item.body else {
        return alone(thread);
    };
    let mut by = Vec::new();
    for author in std::iter::once(&item.author).chain(edited_by) {
        by.push(person_of(sql, author, alone)?);
    }
    Ok(one(&by))
}

/// The Person `author` is, or, for an Agent, the one `of_task` says its
/// Task is for; none for one not known here.
fn person_of(
    sql: &Connection,
    author: &Participant,
    of_task: impl Fn(ThreadId) -> Result<Option<PersonId>, Error>,
) -> Result<Option<PersonId>, Error> {
    match author {
        Participant::Person(person) => Ok(Some(names::of(sql, *person)?)),
        Participant::Agent(agent) => match store::thread_of(sql, *agent)? {
            Some(task) => of_task(task),
            None => Ok(None),
        },
        Participant::Machine(_) => Ok(None),
    }
}

/// The one Person `persons` all are, if they are one and known.
fn one(persons: &[Option<PersonId>]) -> Option<PersonId> {
    let first = *persons.first()?;
    first.filter(|_| persons.iter().all(|person| *person == first))
}

/// What a Task says once its standing fell (#3374): why, and what to do.
/// The lines `say` knows as its own.
const FELL: [&str; 4] = [
    "A member wrote in this Task, so its Agent now works with a member's rights. For admin \
     work, start a new Task.",
    "Banda could not tell who wrote in this Task, so its Agent now works with a member's \
     rights. For admin work, start a new Task.",
    "A viewer wrote in this Task, so its Agent now only reads. To change anything, start a \
     new Task.",
    "Someone who is not a member of this machine wrote in this Task, so its Agent can no \
     longer act. To go on, start a new Task.",
];

/// The line a Task says once its standing fell to `role`, or, as
/// `by_unknown`, as one whose Person is not known here wrote (another
/// Project's Agent, a deleted Task's, an author it cannot read). It only
/// falls, so never to an admin's.
fn fell_to(role: Option<Role>, by_unknown: bool) -> &'static str {
    match role {
        Some(Role::Admin | Role::Member) if by_unknown => FELL[1],
        Some(Role::Admin | Role::Member) => FELL[0],
        Some(Role::Viewer) => FELL[2],
        None => FELL[3],
    }
}

/// The Person `thread` acts for: the one who started it, or, for one an
/// Agent started, the Person of that Agent's Task, and so on up. None for
/// a Task this Project does not know, and for one whose chain ends in
/// another Project or comes back to a Task it passed.
pub fn acts_for(sql: &Connection, thread: ThreadId) -> Result<Option<PersonId>, Error> {
    Ok(acts_for_each(sql, &[thread])?.remove(&thread).flatten())
}

/// [`acts_for`] of each of `threads`, and of each Task their chains
/// pass: a step read once however many chains pass it, as a list with no
/// Person calling reads its Tasks' (#3425).
pub fn acts_for_each(
    sql: &Connection,
    threads: &[ThreadId],
) -> Result<HashMap<ThreadId, Option<PersonId>>, Error> {
    let mut found = started(sql, threads)?;
    for person in found.values_mut().flatten() {
        *person = names::of(sql, *person)?;
    }
    Ok(found)
}

/// [`acts_for_each`], each by the ID the rows have for them.
fn started(
    sql: &Connection,
    threads: &[ThreadId],
) -> Result<HashMap<ThreadId, Option<PersonId>>, Error> {
    let mut found: HashMap<ThreadId, Option<PersonId>> = HashMap::new();
    for &start in threads {
        let (mut path, mut passed, mut at) = (Vec::new(), HashSet::new(), Some(start));
        let person = loop {
            let Some(thread) = at else { break None };
            if let Some(&known) = found.get(&thread) {
                break known;
            }
            // One that comes back to a Task it passed names none.
            if !passed.insert(thread) {
                break None;
            }
            path.push(thread);
            match up(sql, thread)? {
                Up::Person(person) => break Some(person),
                Up::Task(next) => at = Some(next),
                Up::None => break None,
            }
        };
        found.extend(path.into_iter().map(|thread| (thread, person)));
    }
    Ok(found)
}

/// One step up a Task's chain to the Person it acts for.
enum Up {
    Person(PersonId),
    Task(ThreadId),
    None,
}

/// The step up from `thread`: the Person who started it, or whose it was
/// as an Agent did ([`keep`]); for one kept without, its parent, else that
/// Agent's latest Task ([`store::thread_of`]); none for a Task this Project
/// does not know or a machine's word.
fn up(sql: &Connection, thread: ThreadId) -> Result<Up, Error> {
    let started = sql
        .prepare_cached("SELECT author, parent, person FROM agents_threads WHERE id = ?1")?
        .query_row(params![thread], |row| {
            let author = row.get::<_, String>(0)?;
            Ok((author, row.get::<_, Option<ThreadId>>(1)?, row.get(2)?))
        })
        .optional()?;
    let Some((author, parent, kept)) = started else {
        return Ok(Up::None);
    };
    if let Some(person) = kept {
        return Ok(Up::Person(person));
    }
    Ok(
        match (serde_json::from_str::<Participant>(&author), parent) {
            (Ok(Participant::Person(person)), _) => Up::Person(person),
            (Ok(Participant::Agent(_)), Some(parent)) => Up::Task(parent),
            (Ok(Participant::Agent(agent)), None) => {
                store::thread_of(sql, agent)?.map_or(Up::None, Up::Task)
            }
            _ => Up::None,
        },
    )
}

/// Keeps whose `thread` is, which an Agent began, as it begins: the Task
/// whose Agent did may be deleted or moved after, and so may `thread`
/// (#5368). Never written again; where no one is known, nothing is.
pub fn keep(sql: &Connection, thread: ThreadId) -> Result<(), Error> {
    if let Some(person) = started(sql, &[thread])?.remove(&thread).flatten() {
        let keeps = "UPDATE agents_threads SET person = ?2 WHERE id = ?1";
        sql.execute(keeps, params![thread, person])?;
    }
    Ok(())
}

/// Whose marks of a Task a call reads and writes (#3425).
#[derive(Clone, Copy, Debug)]
pub struct By {
    /// The Person who calls, as this machine names them (`Call::person`);
    /// none for an Agent or a machine's word.
    pub person: Option<PersonId>,
    /// The machine's owner.
    pub owner: PersonId,
}

/// The Person whose marks of `thread` `by` reads and writes: its own;
/// with none, the Person `thread` acts for, else the machine's owner.
/// With one Person they are the same.
pub fn whose(sql: &Connection, by: By, thread: ThreadId) -> Result<PersonId, Error> {
    match by.person {
        Some(person) => Ok(person),
        None => Ok(acts_for(sql, thread)?.unwrap_or(by.owner)),
    }
}

/// Whom a list of Tasks is read for: whose marks it shows, and so where
/// each Task stands (#3425).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reader {
    /// This Person, and no one's marks but theirs.
    One(PersonId),
    /// No one: a Task shows no mark, and its latest turn that ended reads
    /// as seen, as whose it is to see is not said.
    NoOne,
    /// Each Task's own Person, else the owner: the engine alone reads so,
    /// to say where each Task stands.
    EachOwn,
}

impl Reader {
    /// The one Person it is read for, if one.
    pub fn person(self) -> Option<PersonId> {
        match self {
            Reader::One(person) => Some(person),
            Reader::NoOne | Reader::EachOwn => None,
        }
    }

    /// Whom `call` reads a list for: a Person for themselves, and an Agent
    /// for the Person its own Task is for, while no other wrote in that
    /// Task, as the kernel says it ([`Call::own`]). So too where one did
    /// and the Agent stands as an admin still: the machine then has one
    /// member, or who wrote are admins, who read each mark in an export.
    /// Any other, for no one, as one whose writers were not read in time.
    pub async fn of(call: &Call) -> Reader {
        if let Some(person) = call.person() {
            return Reader::One(person);
        }
        // Only a refusal that another wrote falls back, as `[own]` hears it
        // (`router::follows`): any other reads for no one.
        let whose = match call.own(Right::Write).await {
            Err(refused)
                if refused.code == Code::Forbidden
                    && call.allowed(Right::Administer).await.is_ok() =>
            {
                call.own(Right::Read).await
            }
            alone => alone,
        };
        whose.map_or(Reader::NoOne, Reader::One)
    }
}

/// The Arcs of `sql`, the Project `here`'s, but those in the Archive, each
/// with the Person it acts for and its Agent (ADR 0185): what `wakes.rs`
/// and `arcs.rs` read alike.
pub fn arcs(sql: &Connection, here: ProjectId) -> Result<Vec<(PersonId, AgentId, ArcOf)>, Error> {
    let mut read = sql.prepare(
        "SELECT id, agent, hears, main FROM agents_threads WHERE kind = 'arc' AND archived IS NULL",
    )?;
    let rows = read.query_map(params![], |row| {
        let arc = ArcOf {
            task: row.get(0)?,
            project: here,
            hears: match read_hears(row.get(2)?) {
                Some(Hears::Projects(projects)) => Some(projects),
                Some(Hears::Every) | None => None,
            },
            asked: None,
            main: row.get(3)?,
            asleep: false,
        };
        Ok((row.get::<_, AgentId>(1)?, arc))
    })?;
    let mut arcs = Vec::new();
    for row in rows {
        let (agent, mut arc) = row?;
        if let Some(person) = acts_for(sql, arc.task)? {
            let asked = store::asked_tasks(sql, arc.task)?.into_iter();
            arc.asked = Some(asked.map(|one| one.subject).collect());
            arcs.push((person, agent, arc));
        }
    }
    Ok(arcs)
}

/// The Arcs of the Person `agent`'s Task acts for, in every other Project
/// of this machine and of the other machines of its network, whoever else
/// wrote in the Task, as [`gathered`] says them. The kernel names that
/// Person to each machine, which answers for them alone (#5302).
pub async fn arcs_elsewhere(project: &ModuleProject, agent: AgentId) -> (Vec<ArcOf>, bool, bool) {
    let author = Participant::Agent(agent);
    let read = project.read_everywhere("arcs", author, serde_json::json!({}));
    gathered(read.await)
}

/// Whether `person` is the owner, by any name of theirs.
fn owns(project: &ModuleProject, person: PersonId) -> bool {
    project.known(person).is_some_and(|(owner, _)| owner)
}

/// Whether `person` was a member of this machine and is none now. One it
/// never had is not: a Project moved or restored here may name its owner
/// by an ID this machine has not learned.
fn left(project: &ModuleProject, person: PersonId) -> bool {
    project.known(person).is_some_and(|(_, member)| !member)
}

/// Who of the Persons this machine had left it, once it is sure of it: as
/// the engine starts, one who left may be the owner ([`settled`]). Who asks
/// need not know what it waits for.
#[derive(Clone)]
pub struct Gone(Carries);

impl Gone {
    pub fn new(carries: &Carries) -> Self {
        Self(carries.clone())
    }

    /// Whether `person` [`left`]. It fails where the engine does not say in
    /// time, to be asked again.
    pub async fn is(&self, project: &ModuleProject, person: PersonId) -> Result<bool, Error> {
        if !left(project, person) {
            return Ok(false);
        }
        self.0.carrier(GIVEN_WITHIN).await?;
        Ok(left(project, person))
    }

    /// Goes on where `person` did not leave ([`Gone::is`]); else how the
    /// effect that is for them ends: done, or again where that is not sure
    /// yet.
    pub async fn still_here(
        &self,
        project: &ModuleProject,
        person: PersonId,
    ) -> Result<(), Outcome> {
        match self.is(project, person).await {
            Ok(false) => Ok(()),
            Ok(true) => Err(Outcome::Done),
            Err(error) => Err(Outcome::Retry(error.to_string())),
        }
    }
}

/// What a Task says once it starts no turn, as the Person it is for left.
const TASK_WAITS: &str = "The person this Task belongs to is no longer a member of this machine, \
     so its Agent starts no work. Everything in the Task is kept.";
/// What a Task says of a message whose Person left.
const MESSAGE_KEPT: &str = "A message here was written or changed by someone who is no longer a \
     member of this machine, so the Agent does no work on it. It is kept in the Task.";

/// Waits, as the engine starts, until it is sure whom `turn` is for: one
/// who left may be the owner, by a name the kernel hears only once every
/// Project opened (#5272).
pub async fn settled(
    project: &ModuleProject,
    carries: &Carries,
    turn: TurnId,
) -> Result<(), Error> {
    if carries.given() {
        return Ok(());
    }
    let asked = project.clone();
    let left = project.read(move |sql| match store::turn(sql, turn)? {
        Some(turn) => Ok(of_one_who_left(sql, &asked, turn.thread)?
            || by_one_who_left(sql, &asked, turn.message)?),
        None => Ok(false),
    });
    if left.await? {
        carries.carrier(GIVEN_WITHIN).await?;
    }
    Ok(())
}

/// Whether `turn`, about to start, does not: a member who was removed from
/// this machine has no turn start for them. Their Task [`rests`], and a
/// turn of it a restart cut ends stopped, as in a Project restored from a
/// file. In another's Task only their message is passed over: its turn
/// ends unrun, the message stays, and the queue goes on. The Task says
/// which.
pub fn stays(tx: &mut Tx<'_>, project: &ModuleProject, turn: &store::Turn) -> Result<bool, Error> {
    let theirs = of_one_who_left(tx.sql(), project, turn.thread)?;
    if !theirs && !by_one_who_left(tx.sql(), project, turn.message)? {
        return Ok(false);
    }
    // One that would not start anyway, as in a held queue, waits on.
    let known = writer::known(tx.sql(), turn)?;
    if rules::next(&known, Event::Start).is_err() {
        return Ok(false);
    }
    let agent = Participant::Agent(turn.agent);
    if theirs {
        // One a restart cut held the queue itself: its end lets it go.
        if known.restarted {
            writer::tell(tx, agent, turn, Event::Stop)?;
        }
        rest(tx, turn.thread, turn.agent)?;
    } else {
        writer::tell(tx, agent, turn, Event::Stop)?;
        notices::post(tx, agent, turn.thread, MESSAGE_KEPT)?;
    }
    Ok(true)
}

/// Whether `thread`, `agent`'s, is for a member who was removed: its queue
/// is held then, as after a Stop, with all that waits in it, and the Task
/// says so each time it was let go.
pub fn rests(
    tx: &mut Tx<'_>,
    project: &ModuleProject,
    thread: ThreadId,
    agent: AgentId,
) -> Result<bool, Error> {
    let theirs = of_one_who_left(tx.sql(), project, thread)?;
    if theirs {
        rest(tx, thread, agent)?;
    }
    Ok(theirs)
}

fn rest(tx: &mut Tx<'_>, thread: ThreadId, agent: AgentId) -> Result<(), Error> {
    let agent = Participant::Agent(agent);
    if writer::hold(tx, agent, thread)? {
        notices::post(tx, agent, thread, TASK_WAITS)?;
    }
    Ok(())
}

/// Whether `thread` acts for a member who was removed.
fn of_one_who_left(
    sql: &Connection,
    project: &ModuleProject,
    thread: ThreadId,
) -> Result<bool, Error> {
    Ok(acts_for(sql, thread)?.is_some_and(|person| left(project, person)))
}

/// Whether a member who was removed wrote the message `item`, or changed
/// it while it waited: themselves, or the Agent of a Task that is theirs.
/// An answer is the asking Agent's to have, whoever's Task gave it, unless
/// one who left changed it.
pub fn by_one_who_left(
    sql: &Connection,
    project: &ModuleProject,
    item: ItemId,
) -> Result<bool, Error> {
    let Some((_, item)) = store::item(sql, item)? else {
        return Ok(false);
    };
    let Body::Message {
        edited_by, answers, ..
    } = &item.body
    else {
        return Ok(false);
    };
    let author = (!answers).then_some(&item.author);
    for author in author.into_iter().chain(edited_by) {
        let person = person_of(sql, author, |task| acts_for(sql, task))?;
        if person.is_some_and(|person| left(project, person)) {
            return Ok(true);
        }
    }
    Ok(false)
}

/// What `thread` hears, an Arc of `caller`'s own (#3912): the Projects it
/// names may be ones no other Person has, so the list says them to its own
/// alone, as `agents.arcs` does. None for any other, and for what this
/// engine cannot read.
pub fn hears(
    sql: &Connection,
    thread: &ThreadSummary,
    caller: Option<PersonId>,
) -> Result<Option<Hears>, Error> {
    if thread.kind != TaskKind::Arc || !own(sql, thread.id, caller)? {
        return Ok(None);
    }
    Ok(read_hears(kept_hears(sql, thread.id)?))
}

/// Whether `caller` is a Person, the one `thread` acts for ([`acts_for`]):
/// what of a Task its own Person alone reads, as an Arc's `hears` and a
/// wait's words (#3446). Of one whose Person this machine never had, no
/// one reads that, the owner neither, whose own it stands among
/// ([`of_another`]).
pub fn own(sql: &Connection, thread: ThreadId, caller: Option<PersonId>) -> Result<bool, Error> {
    Ok(caller.is_some() && acts_for(sql, thread)? == caller)
}

/// The Person Arc `arc` acts for where they are another than `person`
/// (#5370). None for `person`'s own, and for the owner for one this machine
/// never had, as a Project moved or restored here may name them so
/// ([`left`]). One that acts for no Person is the owner's.
pub fn of_another(
    sql: &Connection,
    project: &ModuleProject,
    arc: ThreadId,
    person: PersonId,
) -> Result<Option<PersonId>, Error> {
    // The owner by another name of theirs, or one it may be.
    let may_own = |of: &PersonId| project.known(*of).is_none_or(|(owner, _)| owner);
    let own = |of: &PersonId| *of == person || (may_own(of) && owns(project, person));
    let of = acts_for(sql, arc)?.unwrap_or_else(|| crate::effects::banda(project));
    Ok((!own(&of)).then_some(of))
}

/// Says of each Arc of `threads` whose it is, where it is another's than
/// `caller`, a Person ([`of_another`]).
pub fn say_whose(
    sql: &Connection,
    project: &ModuleProject,
    caller: Option<PersonId>,
    threads: &mut [ListedThread],
) -> Result<(), Error> {
    let Some(person) = caller else {
        return Ok(());
    };
    for listed in threads {
        if listed.thread.kind == TaskKind::Arc {
            listed.of = of_another(sql, project, listed.thread.id, person)?;
        }
    }
    Ok(())
}

/// What Arc `arc` hears as its row keeps it, as JSON; none for every
/// Project.
pub fn kept_hears(sql: &Connection, arc: ThreadId) -> Result<Option<String>, Error> {
    Ok(sql
        .prepare_cached("SELECT hears FROM agents_threads WHERE id = ?1")?
        .query_row(params![arc], |row| row.get(0))?)
}

/// Whether Arc `arc` hears `project`, as its row keeps it now: every one
/// with none kept, as the main Arc; none where a newer engine wrote it in
/// another shape, so a read it opens stays shut (ADR 0207).
pub fn hears_project(sql: &Connection, arc: ThreadId, project: ProjectId) -> Result<bool, Error> {
    Ok(match read_hears(kept_hears(sql, arc)?) {
        Some(Hears::Every) => true,
        Some(Hears::Projects(projects)) => projects.contains(&project),
        None => false,
    })
}

/// Reads what [`kept_hears`] says; none for what a newer engine wrote in
/// another shape.
fn read_hears(kept: Option<String>) -> Option<Hears> {
    match kept {
        None => Some(Hears::Every),
        Some(kept) => serde_json::from_str(&kept).ok().map(Hears::Projects),
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use banda_kernel::AgentId;

    pub(crate) fn migrated() -> Connection {
        let sql = Connection::open_in_memory().unwrap();
        for migration in store::MIGRATIONS {
            sql.execute_batch(migration).unwrap();
        }
        sql
    }

    /// A message's words, that `edited_by` changed since.
    fn message(edited_by: Vec<Participant>) -> crate::model::Body {
        crate::model::Body::Message {
            text: "hi".to_owned(),
            images: Vec::new(),
            answers: false,
            tells: false,
            from: None,
            question: None,
            replies: None,
            draft: None,
            reactions: Vec::new(),
            edited_by,
            points: None,
        }
    }

    /// A new Task in `sql`, that `author` started, of `agent`.
    pub(crate) fn task(sql: &Connection, author: Participant, agent: AgentId) -> ThreadId {
        let summary = ThreadSummary {
            kind: Default::default(),
            main: false,
            id: ThreadId::new(),
            harness: "fake".to_owned(),
            title: "Work".to_owned(),
            updated_at: 0,
            was: None,
            copy: None,
            plan: Vec::new(),
        };
        let settings = crate::model::Settings::default();
        store::insert_thread(sql, &summary, agent, author, &settings).unwrap();
        summary.id
    }

    /// Whose a Task an Agent began is stays known once the one whose Agent
    /// did is gone, one it began in turn too (#5368); those there already
    /// take it as the store opens.
    #[test]
    fn whose_a_task_an_agent_began_is_stays_known_once_the_task_that_began_it_goes() {
        let sql = Connection::open_in_memory().unwrap();
        let keeps = |step: &&str| step.contains("ADD COLUMN person TEXT;\nWITH RECURSIVE began");
        let at = store::MIGRATIONS.iter().position(keeps).unwrap();
        for migration in &store::MIGRATIONS[..at] {
            sql.execute_batch(migration).unwrap();
        }
        let person = PersonId::new();
        let agents = [(); 5].map(|()| AgentId::new());
        let by = |agent: usize| Participant::Agent(agents[agent]);
        let first = task(&sql, Participant::Person(person), agents[0]);
        let child = task(&sql, by(0), agents[1]);
        store::set_parent(&sql, child, first).unwrap();
        let sent = task(&sql, by(1), agents[2]);
        // Two that began each other, and one of an Agent not known here.
        let [a, b] = [task(&sql, by(4), agents[3]), task(&sql, by(3), agents[4])];
        let unknown = task(&sql, Participant::Agent(AgentId::new()), AgentId::new());
        // Nor of one whose author no build can read.
        let unread = task(&sql, by(0), AgentId::new());
        let torn = "UPDATE agents_threads SET author = 'torn' WHERE id = ?1";
        sql.execute(torn, params![unread]).unwrap();
        for migration in &store::MIGRATIONS[at..] {
            sql.execute_batch(migration).unwrap();
        }
        let begun = task(&sql, by(2), AgentId::new());
        for task in [begun, unknown] {
            keep(&sql, task).unwrap();
        }
        let gone = "DELETE FROM agents_threads WHERE id IN (?1, ?2)";
        sql.execute(gone, params![first, child]).unwrap();
        for task in [sent, begun] {
            assert_eq!(acts_for(&sql, task).unwrap(), Some(person));
        }
        for task in [a, b, unknown, unread] {
            assert_eq!(acts_for(&sql, task).unwrap(), None);
        }
        let kept = "SELECT count(*) FROM agents_threads WHERE person IS NOT NULL";
        let kept: i64 = sql.query_row(kept, [], |row| row.get(0)).unwrap();
        assert_eq!(kept, 2, "and none for one its author names");
    }

    #[test]
    fn a_task_acts_for_the_person_who_started_it_or_who_started_the_one_that_did() {
        let sql = migrated();
        let thread = |author, agent| task(&sql, author, agent);
        let person = PersonId::new();
        let (first_agent, child_agent, sent_agent) =
            (AgentId::new(), AgentId::new(), AgentId::new());
        let first = thread(Participant::Person(person), first_agent);
        assert_eq!(acts_for(&sql, first).unwrap(), Some(person));
        // A child names the Task whose Agent started it.
        let child = thread(Participant::Agent(first_agent), child_agent);
        store::set_parent(&sql, child, first).unwrap();
        assert_eq!(acts_for(&sql, child).unwrap(), Some(person));
        // One an Agent started with no parent named is its Agent's Task's.
        let sent = thread(Participant::Agent(child_agent), sent_agent);
        assert_eq!(acts_for(&sql, sent).unwrap(), Some(person));
        // An Agent of another Project, and a Task this one does not know.
        let elsewhere = thread(Participant::Agent(AgentId::new()), AgentId::new());
        assert_eq!(acts_for(&sql, elsewhere).unwrap(), None);
        // Two Tasks each started by the other's Agent: a chain that comes
        // back names no one.
        let (a_agent, b_agent) = (AgentId::new(), AgentId::new());
        let a = thread(Participant::Agent(b_agent), a_agent);
        thread(Participant::Agent(a_agent), b_agent);
        assert_eq!(acts_for(&sql, a).unwrap(), None);
        assert_eq!(acts_for(&sql, ThreadId::new()).unwrap(), None);
    }

    /// A message works for the one Person whose words it is: one that
    /// several wrote, or no one known here, for none. An Agent's, and what
    /// Banda tells one, is for the Person its Task is, where it is one's
    /// alone.
    #[test]
    fn a_message_works_for_the_one_person_whose_words_it_is() {
        let sql = migrated();
        let (owner, ann) = (PersonId::new(), PersonId::new());
        let (owners, anns) = (AgentId::new(), AgentId::new());
        let first = task(&sql, Participant::Person(owner), owners);
        task(&sql, Participant::Person(ann), anns);
        let put = |author, body| {
            let item = crate::model::Item {
                id: ItemId::new(),
                turn: None,
                author,
                at: 0,
                body,
            };
            store::insert_item(&sql, first, &item, None).unwrap();
            item.id
        };
        let told = || Body::Notice {
            text: "The checks ended.".to_owned(),
            agent: None,
            task: None,
        };
        let who = |item| works_for(&sql, item).unwrap();
        // Banda's news, while the Task is its Person's alone.
        let news = put(Participant::Agent(owners), told());
        assert_eq!(who(news), Some(owner));

        let person = Participant::Person;
        assert_eq!(who(put(person(ann), message(vec![]))), Some(ann));
        let own = message(vec![Participant::Agent(anns)]);
        assert_eq!(who(put(person(ann), own)), Some(ann), "her Agent's edit");
        let edited = message(vec![person(owner)]);
        assert_eq!(who(put(person(ann), edited)), None, "two wrote it");
        let agents = put(Participant::Agent(anns), message(vec![]));
        assert_eq!(who(agents), Some(ann));
        for unknown in [
            Participant::Agent(AgentId::new()),
            Participant::Machine(banda_kernel::DeviceId::new()),
        ] {
            assert_eq!(who(put(unknown, message(vec![]))), None);
        }
        // Once others wrote in the Task, its news is no one Person's.
        assert_eq!(who(news), None);
        assert_eq!(who(ItemId::new()), None);
    }

    /// A Task is for the one who started it, then each other who wrote a
    /// message in it or answered its Question, in it or up its chain, an
    /// Agent as its own Task's, another Project's Agent as no one known
    /// (#3374). A notice counts for no one.
    #[test]
    fn a_task_is_for_everyone_who_wrote_a_message_in_it_or_up_its_chain() {
        let sql = migrated();
        let thread = |author, agent| task(&sql, author, agent);
        let put = |thread: ThreadId, author: Participant, body: crate::model::Body| {
            let item = crate::model::Item {
                id: crate::model::ItemId::new(),
                turn: None,
                author,
                at: 0,
                body,
            };
            store::insert_item(&sql, thread, &item, None).unwrap();
        };
        let (owner, ann, bo, carl, dan) = (
            PersonId::new(),
            PersonId::new(),
            PersonId::new(),
            PersonId::new(),
            PersonId::new(),
        );
        let (owners, child_agent, bos) = (AgentId::new(), AgentId::new(), AgentId::new());
        let first = thread(Participant::Person(owner), owners);
        let child = thread(Participant::Agent(owners), child_agent);
        store::set_parent(&sql, child, first).unwrap();
        thread(Participant::Person(bo), bos);
        // The one who started it first; the others in no order.
        let read = |task| {
            let mut found = writers(&sql, task).unwrap();
            found[1..].sort();
            found
        };
        let sorted = |mut these: Vec<Option<PersonId>>| {
            these[1..].sort();
            these
        };
        assert_eq!(read(child), sorted(vec![Some(owner)]));

        put(first, Participant::Person(ann), message(vec![]));
        put(first, Participant::Agent(owners), message(vec![]));
        put(
            first,
            Participant::Person(carl),
            crate::model::Body::Notice {
                text: "a card's step".to_owned(),
                agent: None,
                task: None,
            },
        );
        put(child, Participant::Agent(bos), message(vec![]));
        assert_eq!(read(first), sorted(vec![Some(owner), Some(ann)]));
        assert_eq!(read(child), sorted(vec![Some(owner), Some(bo), Some(ann)]));
        put(first, Participant::Agent(AgentId::new()), message(vec![]));
        assert_eq!(read(first), sorted(vec![Some(owner), Some(ann), None]));
        // Who answered a Question counts as who writes.
        let question = crate::model::Item {
            id: crate::model::ItemId::new(),
            turn: None,
            author: Participant::Agent(owners),
            at: 0,
            body: crate::model::Body::Question {
                title: "Go on?".to_owned(),
                choices: Vec::new(),
                form: None,
                plan: None,
                state: crate::model::QuestionState::Answered,
                answer: Some("yes".to_owned()),
                values: None,
                sub: None,
                crew: None,
                start: None,
                app: None,
                note: None,
                held: None,
                moves_to: None,
                answered_by: Some(Participant::Person(dan)),
                answered_at: None,
                closed_by: None,
                closed_why: None,
                about: None,
                on: None,
            },
        };
        store::insert_item(&sql, first, &question, None).unwrap();
        assert_eq!(
            read(first),
            sorted(vec![Some(owner), Some(ann), None, Some(dan)])
        );
        // An App's Question steers no Agent: who answered it writes none.
        let mut asked = question.clone();
        asked.id = crate::model::ItemId::new();
        if let crate::model::Body::Question {
            app, answered_by, ..
        } = &mut asked.body
        {
            *app = Some("browser".to_owned());
            *answered_by = Some(Participant::Person(PersonId::new()));
        }
        store::insert_item(&sql, first, &asked, None).unwrap();
        assert_eq!(
            read(first),
            sorted(vec![Some(owner), Some(ann), None, Some(dan)])
        );
        // Who changed a waiting message counts as who wrote it (#3407).
        let eve = PersonId::new();
        put(
            first,
            Participant::Person(owner),
            message(vec![Participant::Person(eve), Participant::Agent(bos)]),
        );
        assert_eq!(
            read(first),
            sorted(vec![
                Some(owner),
                Some(ann),
                None,
                Some(dan),
                Some(eve),
                Some(bo)
            ])
        );
        assert_eq!(writers(&sql, ThreadId::new()).unwrap(), vec![None]);
        // An author this build cannot read is one not known here.
        let odd = thread(Participant::Person(owner), AgentId::new());
        sql.execute(
            "INSERT INTO agents_items (id, thread, author, at, body) \
             VALUES (?1, ?2, '{\"kind\":\"martian\"}', 0, '{\"kind\":\"message\"}')",
            params![crate::model::ItemId::new(), odd],
        )
        .unwrap();
        assert_eq!(read(odd), vec![Some(owner), None]);
        // A machine's message, which has no role, as well.
        let carried = thread(Participant::Person(owner), AgentId::new());
        put(
            carried,
            Participant::Machine(banda_kernel::DeviceId::new()),
            message(vec![]),
        );
        assert_eq!(read(carried), vec![Some(owner), None]);
        // A starter not known keeps the writer not known after it.
        let orphan = thread(Participant::Agent(AgentId::new()), AgentId::new());
        put(orphan, Participant::Agent(AgentId::new()), message(vec![]));
        assert_eq!(read(orphan), vec![None, None]);
        // Read by its indexes, never by every item of the Task.
        let mut plan = sql
            .prepare(&format!("EXPLAIN QUERY PLAN {AUTHORS}"))
            .unwrap();
        let plan: Vec<String> = (plan.query_map(params!["t"], |row| row.get(3)).unwrap())
            .map(Result::unwrap)
            .collect();
        let plan = plan.join("\n");
        assert!(plan.contains("agents_items_by_writer"), "{plan}");
        assert!(plan.contains("agents_items_by_answerer"), "{plan}");
        assert!(plan.contains("agents_items_by_editor"), "{plan}");
    }

    /// #3912: the Projects an Arc hears may be ones no other Person has,
    /// and what an engine cannot read is not said as every Project.
    #[test]
    fn what_an_arc_hears_is_said_to_its_own_person_alone() {
        let sql = migrated();
        let (person, other) = (PersonId::new(), PersonId::new());
        let arc = task(&sql, Participant::Person(person), AgentId::new());
        let kept = |hears: Option<&str>| {
            store::set_kind(&sql, arc, TaskKind::Arc, false, hears).unwrap();
        };
        let said = |caller| {
            let arc = store::thread(&sql, arc).unwrap().unwrap();
            hears(&sql, &arc, caller).unwrap()
        };
        kept(None);
        assert_eq!(said(Some(person)), Some(Hears::Every));
        let heard = vec![ProjectId::new()];
        kept(Some(&store::json(&heard).unwrap()));
        assert_eq!(said(Some(person)), Some(Hears::Projects(heard)));
        assert_eq!(said(Some(other)), None);
        assert_eq!(said(None), None);
        kept(Some(r#"{"newer":1}"#));
        assert_eq!(said(Some(person)), None);
    }

    /// A fall is said again once another was said after it: the last line
    /// of its standing is the one that counts, and no other notice.
    #[test]
    fn the_last_line_of_a_task_s_standing_is_the_one_said_last() {
        let sql = migrated();
        let task = task(&sql, Participant::Person(PersonId::new()), AgentId::new());
        let at = std::cell::Cell::new(0);
        let notice = |text: &str| {
            at.set(at.get() + 1);
            let item = crate::model::Item {
                id: crate::model::ItemId::new(),
                turn: None,
                author: Participant::Agent(AgentId::new()),
                at: at.get(),
                body: crate::model::Body::Notice {
                    text: text.to_owned(),
                    agent: None,
                    task: None,
                },
            };
            store::insert_item(&sql, task, &item, None).unwrap();
        };
        assert_eq!(said_last(&sql, task).unwrap(), None);
        notice(FELL[0]);
        notice("Committed 1 file on main.");
        assert_eq!(said_last(&sql, task).unwrap().as_deref(), Some(FELL[0]));
        notice(FELL[2]);
        assert_eq!(said_last(&sql, task).unwrap().as_deref(), Some(FELL[2]));
        notice(FELL[0]);
        assert_eq!(said_last(&sql, task).unwrap().as_deref(), Some(FELL[0]));
    }
}
