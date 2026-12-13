//! Who started a Task (ADR 0179, decision 21): the kernel's port
//! `Starters`, which the engine wires as it wires git's `Copier`. A Task's
//! row keeps its author from its first step; one an Agent started is the
//! Person's of the Task whose Agent did, by `parent` or by that Agent's
//! own Task, up the chain. The kernel asks once for each Agent, and its
//! Agent stands as that Person.

use crate::model::{ArcOf, ThreadId};
use crate::store;
use banda_kernel::{AgentId, Error, ModuleProject, Participant, PersonId, ProjectId};
use rusqlite::{Connection, OptionalExtension, params};

/// The port the kernel asks.
pub struct Starters;

#[async_trait::async_trait]
impl banda_kernel::Starters for Starters {
    fn module(&self) -> &'static str {
        "agents"
    }

    async fn acts_for(&self, project: &ModuleProject, thread: uuid::Uuid) -> Option<PersonId> {
        let thread: ThreadId = thread.to_string().parse().ok()?;
        let read = project.read(move |sql| acts_for(sql, thread)).await;
        read.inspect_err(|error| tracing::warn!(%error, "whom a Task acts for is not read"))
            .ok()
            .flatten()
    }
}

/// The Person `thread` acts for: the one who started it, or, for one an
/// Agent started, the Person of that Agent's Task, and so on up. None for
/// a Task this Project does not know, and for one whose chain ends in
/// another Project or comes back to a Task it passed.
pub fn acts_for(sql: &Connection, thread: ThreadId) -> Result<Option<PersonId>, Error> {
    let (mut thread, mut passed) = (thread, std::collections::HashSet::new());
    while passed.insert(thread) {
        let started = sql
            .query_row(
                "SELECT author, parent FROM agents_threads WHERE id = ?1",
                params![thread],
                |row| Ok((row.get::<_, String>(0)?, row.get::<_, Option<ThreadId>>(1)?)),
            )
            .optional()?;
        let Some((author, parent)) = started else {
            return Ok(None);
        };
        let Ok(author) = serde_json::from_str::<Participant>(&author) else {
            return Ok(None);
        };
        thread = match (author, parent) {
            (Participant::Person(person), _) => return Ok(Some(person)),
            (Participant::Agent(_), Some(parent)) => parent,
            (Participant::Agent(agent), None) => match store::thread_of(sql, agent)? {
                Some(of) => of,
                None => return Ok(None),
            },
            (Participant::Machine(_), _) => return Ok(None),
        };
    }
    Ok(None)
}

/// The Arcs of `sql`, the Project `here`'s, but those in the Archive, each
/// with the Person it acts for and its Agent (ADR 0185): what `wakes.rs`
/// and `arcs.rs` read alike.
pub fn arcs(sql: &Connection, here: ProjectId) -> Result<Vec<(PersonId, AgentId, ArcOf)>, Error> {
    let mut read = sql.prepare(
        "SELECT id, agent, hears, main FROM agents_threads WHERE kind = 'arc' AND archived IS NULL",
    )?;
    let rows = read.query_map(params![], |row| {
        let hears: Option<String> = row.get(2)?;
        let arc = ArcOf {
            task: row.get(0)?,
            project: here,
            hears: hears.and_then(|hears| serde_json::from_str(&hears).ok()),
            main: row.get(3)?,
            asleep: false,
        };
        Ok((row.get::<_, AgentId>(1)?, arc))
    })?;
    let mut arcs = Vec::new();
    for row in rows {
        let (agent, arc) = row?;
        if let Some(person) = acts_for(sql, arc.task)? {
            arcs.push((person, agent, arc));
        }
    }
    Ok(arcs)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::ThreadSummary;
    use banda_kernel::AgentId;

    fn migrated() -> Connection {
        let sql = Connection::open_in_memory().unwrap();
        for migration in store::MIGRATIONS {
            sql.execute_batch(migration).unwrap();
        }
        sql
    }

    #[test]
    fn a_task_acts_for_the_person_who_started_it_or_who_started_the_one_that_did() {
        let sql = migrated();
        let thread = |author: Participant, agent: AgentId| {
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
            store::insert_thread(
                &sql,
                &summary,
                agent,
                author,
                &crate::model::Settings::default(),
            )
            .unwrap();
            summary.id
        };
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
}
