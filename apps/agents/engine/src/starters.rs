//! Whom a Task is for (ADR 0179, decision 21; #3374): the kernel's port
//! `Starters`, which the engine wires as it wires git's `Copier`. A Task's
//! row keeps its author from its first step; one an Agent started is the
//! Person's of the Task whose Agent did, by `parent` or by that Agent's
//! own Task, up the chain. Each other who wrote a message into it, changed
//! one while it waited (#3407) or answered one of its Questions, in it or
//! up that chain, counts too. The kernel asks at each call of its Agent's,
//! which works for one of them at a time, whose turn runs or ran last
//! ([`works_now`], #5369), and may do no more than the lowest role among
//! them allows; where that fell, the Task says so once. Its Arcs are read here too, each with whom it
//! acts for, and what one hears is said to that Person.

pub mod gone;
pub mod names;
mod over;
pub mod wrote;

use crate::model::{
    ArcOf, Body, Hears, ItemId, ListedThread, TaskKind, ThreadId, ThreadSummary, gathered,
};
use crate::moving::{Carries, GIVEN_WITHIN};
use crate::rules::{self, Event};
use crate::sent::{self, SentState, SentWent};
use crate::{notices, store, writer};
use banda_kernel::access::Role;
use banda_kernel::{
    AgentId, Call, Code, Error, EventId, ModuleProject, Outcome, Participant, PersonId, ProjectId,
    Refusal, Right, Tx,
};
pub use over::{asked_before, is_from_before, made_anew, rewritten, sent_before};
use over::{is_all_over, over_in};
use rusqlite::{Connection, OptionalExtension, params};
use std::collections::{BTreeSet, HashMap, HashSet};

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
            let persons = |thread| {
                let mut persons = vec![works_now(sql, thread)?];
                persons.extend(as_written(sql, thread)?);
                Ok::<_, Error>((thread, persons))
            };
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
/// who changed one while it waited, who answered its Harness's Questions
/// and those kept of it ([`wrote`]), each by its index
/// (`agents_items_by_writer`, `agents_items_by_editor`,
/// `agents_items_by_answerer`), never by the Task's every item, nor its
/// every message, but from one author to the next: it is read before each of
/// its Agent's calls, and as each change of its Task's is written while the
/// Agent has a stream open.
const AUTHORS: &str = "WITH RECURSIVE wrote (author) AS ( \
         SELECT min(author) FROM agents_items \
         WHERE thread = ?1 AND json_extract(body, '$.kind') = 'message' \
         UNION ALL SELECT (SELECT min(author) FROM agents_items \
             WHERE thread = ?1 AND json_extract(body, '$.kind') = 'message' \
             AND author > wrote.author) \
         FROM wrote WHERE author IS NOT NULL) \
     SELECT author FROM agents_threads WHERE id = ?1 \
     UNION SELECT author FROM wrote WHERE author IS NOT NULL \
     UNION SELECT json_extract(body, '$.answered_by') FROM agents_items \
     WHERE thread = ?1 AND json_extract(body, '$.answered_by') IS NOT NULL \
     AND json_extract(body, '$.app') IS NULL \
     UNION SELECT edited.value FROM agents_items, json_each(body, '$.edited_by') AS edited \
     WHERE thread = ?1 AND json_extract(body, '$.edited_by') IS NOT NULL \
     UNION SELECT author FROM agents_wrote WHERE thread = ?1";

/// Whom `thread` is for: the Person who started it first ([`acts_for`]),
/// then each other who wrote a message into it, changed one while it
/// waited (#3407), or answered one of its Questions, in it or in a Task
/// up its chain ([`wrote::wrote`]), an Agent as the Persons of its own
/// Task; none in place of one not known here, as an Agent whose Task this
/// Project does not keep, a machine's message, an author it cannot read, or
/// a starter it cannot name. A notice a Person's act left, as a card's
/// step, counts for no one.
fn writers(sql: &Connection, thread: ThreadId) -> Result<Vec<Option<PersonId>>, Error> {
    by_name(sql, as_written(sql, thread)?)
}

/// `persons`, each by the one ID of theirs, not the one the rows have.
fn by_name<C: FromIterator<Option<PersonId>>>(
    sql: &Connection,
    persons: impl IntoIterator<Item = Option<PersonId>>,
) -> Result<C, Error> {
    let named = |one: Option<PersonId>| one.map(|person| names::of(sql, person)).transpose();
    persons.into_iter().map(named).collect()
}

/// The Person a row's `author` is. None for one not known here: a machine,
/// which has no role (ADR 0182), an Agent whose Task is not here, or an
/// author this build cannot read.
fn person_in(author: &str) -> Option<PersonId> {
    match serde_json::from_str(author) {
        Ok(Participant::Person(person)) => Some(person),
        _ => None,
    }
}

/// [`writers`], each by the ID the rows have for them.
fn as_written(sql: &Connection, thread: ThreadId) -> Result<Vec<Option<PersonId>>, Error> {
    let began = began(sql, thread)?;
    let wrote = wrote::wrote(sql, thread)?;
    let others: BTreeSet<_> = wrote
        .authors
        .iter()
        .map(|author| person_in(author))
        .collect();
    // One not known is kept though the starter, first, is not known either.
    let others = (others.into_iter()).filter(|one| one.is_none() || *one != began);
    Ok(std::iter::once(began).chain(others).collect())
}

/// The one Person the message `item` works for, whose own GitHub token its
/// turn holds if they keep one (#2950; `banda_harnesses::github`): its
/// author, where no other changed its words, nor is its turn another's
/// ([`whose_turn`]); for an Agent, and for what Banda tells a Task's Agent,
/// the one Person that Task is for ([`writers`]). None where they are several,
/// or one not known here: such words never work with one Person's token.
/// So does what is no entry of `thread`, whose turn it is: a Task that came
/// may name another's.
pub fn works_for(
    sql: &Connection,
    thread: ThreadId,
    item: ItemId,
) -> Result<Option<PersonId>, Error> {
    let Some((_, item)) = store::item(sql, item)?.filter(|(of, _)| *of == thread) else {
        return Ok(None);
    };
    let alone = |thread| Ok::<_, Error>(one(&writers(sql, thread)?));
    let mut by = Vec::new();
    match &item.body {
        Body::Message { edited_by, .. } => {
            for author in std::iter::once(&item.author).chain(edited_by) {
                by.push(person_of(sql, author, Some(thread), alone)?);
            }
        }
        _ => by.push(alone(thread)?),
    }
    // Whose its turn says it is, where it does: one that came from another
    // machine is its bringer's, whichever Agent here it names.
    if let Some(person) = store::person_of_message(sql, item.id)? {
        by.push(Some(names::of(sql, person)?));
    }
    Ok(one(&by))
}

/// The Person `author` is, or, for an Agent, the one `of_task` says its
/// Task is for; none for one not known here, as one that wrote `in_thread` from
/// another Project.
fn person_of(
    sql: &Connection,
    author: &Participant,
    in_thread: Option<ThreadId>,
    of_task: impl Fn(ThreadId) -> Result<Option<PersonId>, Error>,
) -> Result<Option<PersonId>, Error> {
    match author {
        Participant::Person(person) => Ok(Some(names::of(sql, *person)?)),
        Participant::Agent(agent) => {
            let task = match in_thread {
                Some(thread) => wrote::task_of(sql, thread, *agent)?,
                None => store::thread_of(sql, *agent)?,
            };
            task.map_or(Ok(None), of_task)
        }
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

/// Whom `thread`'s Agent works for now (#5369): the Person whose its turn
/// is that runs, or that ran last, as what it goes on with is theirs; with
/// none yet, the one the Task is for. By the ID the rows have for them, as
/// [`whose_turn`] says it.
pub fn works_now(sql: &Connection, thread: ThreadId) -> Result<Option<PersonId>, Error> {
    match store::latest_run(sql, thread)? {
        Some(turn) => whose_turn(sql, &turn),
        None => began(sql, thread),
    }
}

/// Whom `thread`'s Agent may have worked for, none in place of one not known
/// here: whom it is for ([`began`]), whose each turn of it is
/// ([`whose_turn`]), and who wrote in it or answered there, whose turns may
/// be rewound, an Agent as those of its own Task ([`wrote::behind_gone`])
/// where they are known here.
pub fn worked_for(sql: &Connection, thread: ThreadId) -> Result<BTreeSet<Option<PersonId>>, Error> {
    // Whose turn an Agent's word opened that is there still, the turn says.
    let mut wrote = wrote::own(sql, thread)?;
    wrote.extend(wrote::behind_gone(sql, thread)?);
    let wrote = wrote.iter().filter_map(|author| person_in(author));
    let mut persons: BTreeSet<_> = wrote.map(Some).collect();
    persons.extend(began(sql, thread)?.map(Some));
    for turn in store::every_turn(sql, thread)? {
        persons.insert(whose_turn(sql, &turn)?);
    }
    by_name(sql, persons)
}

/// The Person `author` is, or, an Agent, the one it works for now
/// ([`works_now`]): whose what it leaves for later is. None for one whose
/// Task is not of this Project, and for a machine.
pub fn behind(sql: &Connection, author: Participant) -> Result<Option<PersonId>, Error> {
    person_of(sql, &author, None, |task| works_now(sql, task))
}

/// [`behind`], as it was `at` that time: of what an App said for `author`,
/// which is heard later.
pub fn behind_at(
    sql: &Connection,
    author: Participant,
    at: i64,
) -> Result<Option<PersonId>, Error> {
    person_of(sql, &author, None, |task| {
        match store::run_by(sql, task, at)? {
            Some(turn) => whose_turn(sql, &turn),
            None => began(sql, task),
        }
    })
}

/// Whose `turn` is (#5369): the Person's whose message it runs, or who changed
/// it last; for any other, as an Agent's word, news of a wait or what its Agent goes on with
/// by itself, theirs whose turn left it behind, as it was queued with. One
/// kept before turns said it is as before: of the Task its message came
/// from, or its own.
pub fn whose_turn(sql: &Connection, turn: &store::Turn) -> Result<Option<PersonId>, Error> {
    // One a Person's message opened keeps none, unless another changed it.
    if turn.person.is_some() {
        return Ok(turn.person);
    }
    let message = store::item(sql, turn.message)?.filter(|(of, _)| *of == turn.thread);
    let message = message.map(|(_, item)| (item.author, item.body));
    let from = match message {
        Some((Participant::Person(person), Body::Message { .. })) => return Ok(Some(person)),
        // An answer is the asking Agent's to have, whoever's Task gave it.
        Some((Participant::Agent(agent), Body::Message { answers: false, .. })) => {
            wrote::task_of(sql, turn.thread, agent)?
        }
        _ => None,
    };
    began(sql, from.unwrap_or(turn.thread))
}

/// The one Person `person` names, or, with none, whose `thread` is: so
/// what rows from before say and what those since do is one Person's.
pub fn or_began(
    sql: &Connection,
    thread: ThreadId,
    person: Option<PersonId>,
) -> Result<Option<PersonId>, Error> {
    match person {
        Some(person) => names::of(sql, person).map(Some),
        None => acts_for(sql, thread),
    }
}

/// [`acts_for`], by the ID the rows have for them.
fn began(sql: &Connection, thread: ThreadId) -> Result<Option<PersonId>, Error> {
    Ok(started(sql, &[thread])?.remove(&thread).flatten())
}

/// The Person `thread` acts for: the one who started it, or, for one an
/// Agent started, the one it says it is for (#5369), else
/// the Person of that Agent's Task, and so on up. None for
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

/// Keeps whose `thread` is, which `author`, an Agent, began, as it begins:
/// theirs it works for then ([`behind`], #5369). Its Task may be deleted or
/// moved after, and so may `thread` (#5368). Never written again; where no
/// one is known, nothing is.
pub fn keep(sql: &Connection, thread: ThreadId, author: Participant) -> Result<(), Error> {
    if let Some(person) = behind(sql, author)? {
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
        alone(call).await.map_or(Reader::NoOne, Reader::One)
    }
}

/// The Person `call`'s Agent works for, while no other wrote in its Task;
/// or where one did, it stands as an admin still ([`Reader::of`]).
pub async fn alone(call: &Call) -> Result<PersonId, Refusal> {
    // Only a refusal that another wrote falls back, as `[own]` hears it
    // (`router::follows`): any other is none's.
    match call.own(Right::Write).await {
        Err(refused)
            if refused.code == Code::Forbidden && call.allowed(Right::Administer).await.is_ok() =>
        {
            call.own(Right::Read).await
        }
        alone => alone,
    }
}

/// The Arcs of `sql`, the Project `here`'s, but those in the Archive, each
/// with the Person it acts for and its Agent (ADR 0185): what `wakes.rs`
/// and `arcs.rs` read alike.
pub fn arcs(sql: &Connection, here: ProjectId) -> Result<Vec<(PersonId, AgentId, ArcOf)>, Error> {
    let mut read = sql.prepare(&format!(
        "SELECT id, agent, {HEARS}, main
         FROM agents_threads WHERE kind = 'arc' AND archived IS NULL",
    ))?;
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
    project.known(person).is_some_and(|(owner, ..)| owner)
}

/// Whether `person` was a member of this machine and is none now. One it
/// never had is not: a Project moved or restored here may name its owner
/// by an ID this machine has not learned.
pub fn left(project: &ModuleProject, person: PersonId) -> bool {
    project.known(person).is_some_and(|(_, member, _)| !member)
}

/// Of one who was ever removed from this machine, the fact that did it last,
/// or that made them a member again since. None for the owner.
fn begins_anew(project: &ModuleProject, person: PersonId) -> Option<EventId> {
    let (owner, _, anew) = project.known(person)?;
    anew.filter(|_| !owner)
}

/// Who of the Persons this machine had left it, once the engine is up. Who
/// asks need not know what it waits for.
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

/// What an Arc says once it starts no turn, as its Person left.
const ARC_WAITS: &str = "The person this Arc belongs to is no longer a member of this machine, \
     so its Agent starts no work. Everything in the Arc is kept.";
/// What of one who left does not go on, as the Task says it.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Stopped {
    /// Messages, which stay in it unsent.
    Messages,
    /// Any other work for them: a wait, what its Agent went on with by
    /// itself, a turn a restart cut.
    Work,
}

impl Stopped {
    /// What `turn`, which waits as it is `known`, is of it.
    fn of(turn: &store::Turn, known: &rules::TurnFacts) -> Stopped {
        match turn.opener.by_person() && !known.restarted {
            true => Stopped::Messages,
            false => Stopped::Work,
        }
    }
}

/// Says in `thread` that `stopped` of one who left does not go on, and to
/// write where nothing goes on without it: its Agent works for them, and
/// nobody else's message waits.
fn say_stopped(
    tx: &mut Tx<'_>,
    project: &ModuleProject,
    thread: ThreadId,
    agent: AgentId,
    stopped: Stopped,
) -> Result<(), Error> {
    let said = match stopped {
        Stopped::Messages => {
            "Messages here were not sent to the Agent: the person who wrote them was removed from \
             this machine."
        }
        Stopped::Work => {
            "What the Agent still had to do here was stopped: the person it was for was removed \
             from this machine."
        }
    };
    let removed = |person| begins_anew(project, person).is_some();
    let mut goes_on = !works_now(tx.sql(), thread)?.is_some_and(removed);
    for turn in store::queued(tx.sql(), thread)? {
        goes_on = goes_on || over_in(tx.sql(), project, &turn)?.is_empty();
    }
    let said = match goes_on {
        true => said.to_owned(),
        false => format!("{said} To go on with this Task, write to it."),
    };
    notices::post(tx, Participant::Agent(agent), thread, &said)
}

/// Whether `turn`, about to start, does not: a member who was removed from
/// this machine has no turn start for them (#5367, #5369). Theirs ends
/// unrun, its message stays, the queue goes on, and the Task says so; one a
/// restart cut ends stopped. Their Arc [`rests`], whoever writes in it, as
/// it reads their other Projects for them. All that waited as they were
/// removed ended then ([`gone::first`]), or ends here one by one where that
/// is late or failed; the rest is for what comes after.
pub fn stays(tx: &mut Tx<'_>, project: &ModuleProject, turn: &store::Turn) -> Result<bool, Error> {
    let arc = is_arc_of_one_who_left(tx.sql(), project, turn.thread)?;
    let over = over_in(tx.sql(), project, turn)?;
    if !arc && over.is_empty() {
        return Ok(false);
    }
    // One that would not start anyway, as in a held queue, waits on.
    let known = writer::known(tx.sql(), turn)?;
    if rules::next(&known, Event::Start).is_err() {
        return Ok(false);
    }
    // One a restart cut held the queue itself: its end lets it go.
    if !arc || known.restarted {
        stop(tx, turn.clone(), |person| over.contains(&person))?;
    }
    match arc {
        true => rest(tx, turn.thread, turn.agent)?,
        false => {
            let stopped = Stopped::of(turn, &known);
            say_stopped(tx, project, turn.thread, turn.agent, stopped)?;
        }
    }
    Ok(true)
}

/// Ends `turn` unrun, as its Person, one of those `theirs` says, was
/// removed. No answer goes back to a Task of this Project that asked for
/// them: it would be a new turn of theirs, and take the Task out of the
/// Archive. Its entry there says the message was stopped.
fn stop(
    tx: &mut Tx<'_>,
    mut turn: store::Turn,
    theirs: impl Fn(PersonId) -> bool,
) -> Result<(), Error> {
    let here = match turn.answers() {
        Some(asking) => store::thread(tx.sql(), asking)?.is_some(),
        None => false,
    };
    if here && whose_turn(tx.sql(), &turn)?.is_some_and(theirs) {
        let went = SentWent::because(SentState::Undelivered, sent::LEFT);
        sent::went_here(tx, &turn, went)?;
        turn.from_thread = None;
    }
    writer::tell(tx, Participant::Agent(turn.agent), &turn, Event::Stop)?;
    Ok(())
}

/// Whether what `thread`'s Agent, `agent`, would go on with by itself is
/// for a member who was removed, so it opens no turn, and the Task says so:
/// it is theirs whose turn ran last, whoever's turn began it. So it is for
/// one who is a member again, where nothing was asked for them since. The Arc
/// of one who is gone is held then, as after a Stop, and says so each time it
/// was let go.
pub fn rests(
    tx: &mut Tx<'_>,
    project: &ModuleProject,
    thread: ThreadId,
    agent: AgentId,
) -> Result<bool, Error> {
    if is_arc_of_one_who_left(tx.sql(), project, thread)? {
        rest(tx, thread, agent)?;
        return Ok(true);
    }
    let theirs = match works_now(tx.sql(), thread)? {
        Some(person) => {
            is_all_over(tx.sql(), project, (thread, person))?
                || asked_before(tx.sql(), (thread, None), Some(person))?
        }
        None => false,
    };
    if theirs {
        say_stopped(tx, project, thread, agent, Stopped::Work)?;
    }
    Ok(theirs)
}

fn rest(tx: &mut Tx<'_>, thread: ThreadId, agent: AgentId) -> Result<(), Error> {
    let agent = Participant::Agent(agent);
    if writer::hold(tx, agent, thread)? {
        notices::post(tx, agent, thread, ARC_WAITS)?;
    }
    Ok(())
}

/// Whether `thread` is an Arc of a member who was removed.
fn is_arc_of_one_who_left(
    sql: &Connection,
    project: &ModuleProject,
    thread: ThreadId,
) -> Result<bool, Error> {
    Ok(
        began(sql, thread)?.is_some_and(|person| left(project, person))
            && arc_of(sql, thread)?.is_some(),
    )
}

/// Who began `thread`, where it is an Arc.
fn arc_of(sql: &Connection, thread: ThreadId) -> Result<Option<PersonId>, Error> {
    let arc = store::thread(sql, thread)?.is_some_and(|thread| thread.kind == TaskKind::Arc);
    if !arc {
        return Ok(None);
    }
    began(sql, thread)
}

/// Whether `turn` is of one that `is`: theirs ([`whose_turn`]), or one whose
/// message they changed.
fn is_of(
    sql: &Connection,
    turn: &store::Turn,
    is: impl Fn(PersonId) -> bool,
) -> Result<bool, Error> {
    Ok(whose_turn(sql, turn)?.is_some_and(&is) || changed_by(sql, turn.message, is)?)
}

/// Whether one that `is` changed the message `item` while it waited:
/// themselves, or an Agent for them. Of a Person's message its turn says for
/// whom it was changed last ([`store::set_person`]); of an Agent's, or of
/// one kept before turns said it, the Agent counts for who began its Task.
fn changed_by(
    sql: &Connection,
    item: ItemId,
    is: impl Fn(PersonId) -> bool,
) -> Result<bool, Error> {
    let Some((thread, item)) = store::item(sql, item)? else {
        return Ok(false);
    };
    let Body::Message { edited_by, .. } = &item.body else {
        return Ok(false);
    };
    if edited_by.is_empty() {
        return Ok(false);
    }
    let last = match item.author {
        Participant::Person(_) => store::person_of_message(sql, item.id)?,
        _ => None,
    };
    for editor in edited_by {
        let whose = match editor {
            Participant::Agent(_) if last.is_some() => last,
            _ => person_of(sql, editor, Some(thread), |task| began(sql, task))?,
        };
        if whose.is_some_and(&is) {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Whether the message `item`, sent into `turn` as it runs, goes to it: not
/// one a removed member wrote or changed, or wrote before they were one
/// again, nor any into a turn of theirs, which runs to its end with no
/// rights. Each waits for a turn of its own.
pub fn may_join(
    sql: &Connection,
    project: &ModuleProject,
    item: ItemId,
    turn: &store::Turn,
) -> Result<bool, Error> {
    // Before a removal has ended all that was theirs, all of it may be from
    // before: no one keeps when one changed a message.
    let is_over = |person| {
        let ended = gone::is_over(sql, project, person);
        let before = || asked_before(sql, (turn.thread, Some(item)), Some(person));
        ended.and_then(|over| Ok(over || before()?)).unwrap_or(true)
    };
    let wrote = match store::item(sql, item)?.map(|(_, item)| item.author) {
        Some(Participant::Person(person)) => is_over(person),
        _ => false,
    };
    Ok(!wrote
        && !changed_by(sql, item, is_over)?
        && !whose_turn(sql, turn)?.is_some_and(|person| left(project, person)))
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
    let may_own = |of: &PersonId| project.known(*of).is_none_or(|(owner, ..)| owner);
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

/// What an Arc hears, of its row: the main one every Project, whatever its
/// Person named before it was main (ADR 0187, decision 3).
const HEARS: &str = "iif(main, NULL, hears)";

/// What Arc `arc` hears as its row keeps it, as JSON; none for every
/// Project.
pub fn kept_hears(sql: &Connection, arc: ThreadId) -> Result<Option<String>, Error> {
    Ok(sql
        .prepare_cached(&format!("SELECT {HEARS} FROM agents_threads WHERE id = ?1"))?
        .query_row(params![arc], |row| row.get(0))?)
}

/// The Projects its Person named for Arc `arc`, as JSON, kept while it is
/// main and hears every one.
pub fn named_hears(sql: &Connection, arc: ThreadId) -> Result<Option<String>, Error> {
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
    use crate::model::{Opener, TurnState};
    use banda_kernel::AgentId;

    pub(crate) fn migrated() -> Connection {
        let sql = Connection::open_in_memory().unwrap();
        for migration in store::MIGRATIONS {
            sql.execute_batch(migration).unwrap();
        }
        sql
    }

    /// A message's words, that `edited_by` changed since.
    pub(crate) fn message(edited_by: Vec<Participant>) -> crate::model::Body {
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
        keep(&sql, begun, by(2)).unwrap();
        keep(&sql, unknown, Participant::Agent(AgentId::new())).unwrap();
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
        let who = |item| works_for(&sql, first, item).unwrap();
        // Banda's news, while the Task is its Person's alone.
        let news = put(Participant::Agent(owners), told());
        assert_eq!(who(news), Some(owner));
        let hers = put(Participant::Agent(owners), told());
        let turn = store::Turn {
            person: Some(ann),
            ..store::Turn::queued(first, owners, hers, Opener::Told)
        };
        let by = Participant::Agent(owners);
        store::insert_turn(&sql, &turn, by, 0, &Default::default()).unwrap();
        assert_eq!(who(hers), None, "another's turn");

        let person = Participant::Person;
        assert_eq!(who(put(person(ann), message(vec![]))), Some(ann));
        let own = message(vec![Participant::Agent(anns)]);
        assert_eq!(who(put(person(ann), own)), Some(ann), "her Agent's edit");
        let edited = message(vec![person(owner)]);
        assert_eq!(who(put(person(ann), edited)), None, "two wrote it");
        let agents = put(Participant::Agent(anns), message(vec![]));
        assert_eq!(who(agents), Some(ann));
        for (person, works) in [(ann, Some(ann)), (owner, None)] {
            let agents = put(Participant::Agent(anns), message(vec![]));
            let turn = store::Turn {
                person: Some(person),
                ..store::Turn::queued(first, owners, agents, Opener::Told)
            };
            let by = Participant::Agent(anns);
            store::insert_turn(&sql, &turn, by, 0, &Default::default()).unwrap();
            assert_eq!(who(agents), works, "as its turn says");
        }
        for unknown in [
            Participant::Agent(AgentId::new()),
            Participant::Machine(banda_kernel::DeviceId::new()),
        ] {
            assert_eq!(who(put(unknown, message(vec![]))), None);
        }
        // Once others wrote in the Task, its news is no one Person's.
        assert_eq!(who(news), None);
        assert_eq!(who(ItemId::new()), None);
        // Nor is another Task's message, whatever a turn here names; and a
        // word from another Project is no Agent's of here.
        let hers = put(person(ann), message(vec![]));
        let other = store::thread_of(&sql, anns).unwrap().unwrap();
        assert_eq!(works_for(&sql, other, hers).unwrap(), None);
        let agents = put(Participant::Agent(anns), message(vec![]));
        assert_eq!(who(agents), Some(ann));
        let from = "UPDATE agents_items SET body = json_set(body, '$.from', json(?2))
            WHERE id = ?1";
        let wrote = crate::model::FromTask {
            project: ProjectId::new(),
            thread: ThreadId::new(),
            project_name: "Home".to_owned(),
            title: "Theirs".to_owned(),
            machine: None,
        };
        let wrote = store::json(&wrote).unwrap();
        sql.execute(from, params![agents, wrote]).unwrap();
        wrote::landed(&sql, first).unwrap();
        assert_eq!(who(agents), None);
    }

    /// A message its Agent changed in another member's turn is not hers who
    /// began the Task (#5369); one it changed in her turn is.
    #[test]
    fn a_message_an_agent_changed_is_theirs_whose_turn_it_was() {
        let sql = migrated();
        let [ann, bob] = [(); 2].map(|()| PersonId::new());
        let agent = AgentId::new();
        let of = task(&sql, Participant::Person(ann), agent);
        for editor in [ann, bob] {
            for (author, whose) in [
                (Participant::Person(bob), editor),
                (Participant::Agent(AgentId::new()), ann),
            ] {
                let item = crate::model::Item {
                    id: ItemId::new(),
                    turn: None,
                    author,
                    at: 0,
                    body: message(vec![Participant::Agent(agent)]),
                };
                store::insert_item(&sql, of, &item, None).unwrap();
                let turn = store::Turn {
                    person: Some(editor),
                    ..store::Turn::queued(of, agent, item.id, Opener::Person)
                };
                store::insert_turn(&sql, &turn, author, 0, &Default::default()).unwrap();
                for person in [ann, bob] {
                    let changed = changed_by(&sql, item.id, |one| one == person);
                    assert_eq!(changed.unwrap(), person == whose);
                }
            }
        }
    }

    /// Its Agent works for whose turn began last here, though the times of
    /// one it came with, from a machine whose clock is ahead, say later.
    #[test]
    fn an_agent_works_for_whose_turn_began_last_whatever_the_clocks_said() {
        let sql = migrated();
        let (owner, ann, agent) = (PersonId::new(), PersonId::new(), AgentId::new());
        let of = task(&sql, Participant::Person(owner), agent);
        let ran = |person, at| {
            let turn = store::Turn {
                person: Some(person),
                ..store::Turn::queued(of, agent, ItemId::new(), Opener::Told)
            };
            let by = Participant::Agent(agent);
            store::insert_turn(&sql, &turn, by, at, &Default::default()).unwrap();
            for state in [TurnState::Running, TurnState::Done] {
                store::set_turn(&sql, turn.id, state, None, None, at).unwrap();
            }
        };
        assert_eq!(works_now(&sql, of).unwrap(), Some(owner));
        // One that waits is theirs who changed its message, queued anew too.
        let waits = store::Turn::queued(of, agent, ItemId::new(), Opener::Person);
        let by = Participant::Person(owner);
        let item = crate::model::Item {
            id: waits.message,
            turn: None,
            author: by,
            at: 0,
            body: message(vec![]),
        };
        store::insert_item(&sql, of, &item, None).unwrap();
        store::insert_turn(&sql, &waits, by, 1, &Default::default()).unwrap();
        let of_message = || store::person_of_message(&sql, waits.message).unwrap();
        assert_eq!(of_message(), None);
        store::set_person(&sql, waits.id, Some(ann)).unwrap();
        store::set_person(&sql, waits.id, None).unwrap();
        assert_eq!(of_message(), Some(ann));
        ran(owner, 500);
        ran(ann, 100);
        assert_eq!(works_now(&sql, of).unwrap(), Some(ann));
        // What an App said for it before is theirs whose turn it was then.
        let next = task(&sql, Participant::Person(owner), AgentId::new());
        let by = Participant::Agent(store::agent_of(&sql, next).unwrap().unwrap());
        for (person, at) in [(ann, 10), (owner, 20)] {
            let agent = by.agent().unwrap();
            let turn = store::Turn {
                person: Some(person),
                ..store::Turn::queued(next, agent, ItemId::new(), Opener::Told)
            };
            store::insert_turn(&sql, &turn, by, at, &Default::default()).unwrap();
            for state in [TurnState::Running, TurnState::Done] {
                store::set_turn(&sql, turn.id, state, None, None, at).unwrap();
            }
        }
        for (at, whose) in [(5, owner), (15, ann), (25, owner)] {
            assert_eq!(behind_at(&sql, by, at).unwrap(), Some(whose));
        }
        // One a restart cut since goes on later, and is the one of then.
        let last = store::latest_run(&sql, next).unwrap().unwrap().id;
        store::set_restarted(&sql, last).unwrap();
        store::set_turn(&sql, last, TurnState::Running, None, None, 40).unwrap();
        assert_eq!(behind_at(&sql, by, 25).unwrap(), Some(owner));
        assert_eq!(behind_at(&sql, by, 15).unwrap(), Some(ann));
        // What it asked with nothing kept of whose it is, one of the two's.
        let asked = sent::whose(&sql, (of, None), ThreadId::new());
        assert_eq!(asked.unwrap(), sent::Whose::Unsure);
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
        // And from one author to the next, however much each wrote.
        assert!(plan.contains("(thread=? AND author>?)"), "{plan}");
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
            store::set_kind(&sql, arc, TaskKind::Arc, hears).unwrap();
        };
        let said = |caller| {
            let arc = store::thread(&sql, arc).unwrap().unwrap();
            hears(&sql, &arc, caller).unwrap()
        };
        kept(None);
        assert_eq!(said(Some(person)), Some(Hears::Every));
        let heard = vec![ProjectId::new()];
        kept(Some(&store::json(&heard).unwrap()));
        let named = Some(Hears::Projects(heard));
        assert_eq!(said(Some(person)), named);
        // Main for a while, as its machine was alone, it hears every one, and
        // then those named again (#5511).
        store::set_main(&sql, arc, true).unwrap();
        assert_eq!(said(Some(person)), Some(Hears::Every));
        store::set_main(&sql, arc, false).unwrap();
        assert_eq!(said(Some(person)), named);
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
