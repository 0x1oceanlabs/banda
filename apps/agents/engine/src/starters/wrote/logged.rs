//! Who wrote in the Tasks of a Project from before their words were kept as
//! they went, read once from its log, which is never rewritten. It only adds
//! writers, so whom a Task is for only grows: nobody becomes known by it, and
//! no Task gets a Person. A log that says too much, as a restored file's may,
//! lowers its own Tasks and raises none; and where it cannot say all, its
//! Task is for one not known too ([`LOST`]).

use super::{Kept, LOST, as_kept, keep, keep_as, landed, own};
use crate::model::{Fact, ItemId, ThreadId};
use crate::rewinding::FORK;
use crate::store;
use banda_kernel::{AgentId, Error, Event, EventFilter, ModuleProject, Participant, Refusal};
use rusqlite::{Connection, OptionalExtension as _, params};
use serde::Deserialize as _;
use std::collections::{BTreeMap, HashSet};
use std::time::Duration;

/// How many facts one read takes, so no other waits long for the store.
const PAGE: usize = 2000;

/// How long after a read that failed it is tried again.
const AGAIN: Duration = Duration::from_secs(10);

/// Whether the log of `sql`'s Project was read. Until it was, whom a Task is
/// for may be too few.
pub fn through(sql: &Connection) -> Result<bool, Error> {
    let read = "SELECT 1 FROM agents_log_read";
    Ok(sql.prepare_cached(read)?.exists([])?)
}

/// Reads the log of `project` as it opens, before any turn of its Tasks runs.
/// A read that fails keeps no Project closed: it is tried again beside it, and
/// an ID of the owner's that it alone names is learned as it opens next.
pub async fn start(project: &ModuleProject) {
    let Err(mut error) = read(project).await else {
        return;
    };
    let project = project.downgrade();
    tokio::spawn(async move {
        loop {
            tracing::warn!(%error, "who wrote in older Tasks is not read from the log");
            tokio::time::sleep(AGAIN).await;
            let Some(open) = project.upgrade() else {
                return;
            };
            match read(&open).await {
                Ok(()) => return,
                Err(again) => error = again,
            }
        }
    });
}

/// Reads it now, where it was not: what follows takes who wrote along.
pub async fn read(project: &ModuleProject) -> Result<(), Error> {
    if project.read(through).await? {
        return Ok(());
    }
    let mut said = Said::default();
    let mut after = 0;
    loop {
        let facts = project.events_after(after, kinds(), PAGE).await?;
        let Some(last) = facts.last() else { break };
        after = last.seq;
        // After the facts: each Task that they began is here, a new one too.
        said.rows = project.read(rows).await?;
        for fact in &facts {
            said.take(fact)?;
        }
    }
    project.write(move |tx| said.keep(tx.sql(), after)).await
}

/// The facts that name who wrote, and where a Task began or went.
fn kinds() -> EventFilter {
    let kinds = [
        "thread.started",
        "thread.left",
        "thread.arrived",
        "message.posted",
        "message.steered",
        "message.edited",
        "question.asked",
        "question.answered",
    ];
    EventFilter {
        module: Some("agents".into()),
        subject: None,
        kinds: Some(kinds.map(str::to_owned).to_vec()),
    }
}

/// What a Task's row says of it.
struct Row {
    agent: AgentId,
    forked_from: Option<ThreadId>,
    side_of: Option<ThreadId>,
}

/// Each Task here, the oldest first.
fn rows(sql: &Connection) -> Result<BTreeMap<ThreadId, Row>, Error> {
    let mut rows = sql.prepare("SELECT id, agent, forked_from, side_of FROM agents_threads")?;
    let rows = rows.query_map([], |row| {
        let of = Row {
            agent: row.get(1)?,
            forked_from: row.get(2)?,
            side_of: row.get(3)?,
        };
        Ok((row.get(0)?, of))
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// What a log says of its Tasks.
#[derive(Default)]
struct Said {
    rows: BTreeMap<ThreadId, Row>,
    /// The oldest first, so a fork's source is before it.
    tasks: BTreeMap<ThreadId, Task>,
    /// The messages already said: who sends one on that waits writes nothing.
    posted: HashSet<ItemId>,
    /// The Questions of an App: nor does who answers one.
    apps: HashSet<ItemId>,
}

#[derive(Clone, Default)]
struct Task {
    /// Its Agent, where the log says it.
    agent: Option<AgentId>,
    wrote: HashSet<Participant>,
    /// The Agents that wrote from another Project.
    elsewhere: HashSet<AgentId>,
    /// The Task whose Agent began it.
    parent: Option<ThreadId>,
    /// The Task it is a side chat of.
    side_of: Option<ThreadId>,
    /// Of a fork, those its sources were side chats of.
    knows: Vec<ThreadId>,
    /// It began here and was in no other Project, whose log had the rest.
    whole: bool,
    /// What was said in it before is in no log here: it was in another Project
    /// of this machine, which had its members, or is a fork of nobody knows
    /// what. One of another machine is its bringer's, whoever wrote there.
    lost: bool,
}

impl Said {
    fn take(&mut self, event: &Event) -> Result<(), Error> {
        let subject = event.subject.as_deref().and_then(|of| of.parse().ok());
        let Some(thread) = subject else {
            return Ok(());
        };
        let task = self.tasks.entry(thread).or_default();
        let Some(fact) = Fact::read(event) else {
            task.lost = true;
            return Ok(());
        };
        match fact {
            Fact::ThreadStarted {
                agent,
                parent,
                side_of,
                title,
                ..
            } => {
                task.agent = agent;
                task.wrote.insert(event.author);
                task.parent = parent;
                task.side_of = side_of;
                task.whole = true;
                // Its row alone names the source of a fork, and is gone.
                task.lost |= title.ends_with(FORK) && !self.rows.contains_key(&thread);
                self.forked(thread);
            }
            Fact::ThreadLeft { .. } => {
                task.whole = false;
                // The copy of a move that failed: nothing was said in it here.
                task.lost &= !task.wrote.is_empty();
            }
            Fact::ThreadArrived { machine, .. } => {
                task.whole = false;
                if machine.is_some() {
                    task.wrote.insert(event.author);
                } else {
                    task.lost = true;
                }
            }
            Fact::MessagePosted { item, from, .. } => {
                self.posted.insert(item);
                if from.is_some() {
                    task.elsewhere.extend(event.author.agent());
                } else {
                    task.wrote.insert(event.author);
                }
            }
            Fact::MessageSteered { item, .. } => {
                if self.posted.insert(item) {
                    task.wrote.insert(event.author);
                }
            }
            Fact::MessageEdited { edited_by, .. } => {
                task.wrote.insert(event.author);
                task.wrote.extend(edited_by);
            }
            Fact::QuestionAsked { .. } if !event.payload["app"].is_null() => {
                let item = ItemId::deserialize(&event.payload["item"]);
                self.apps.extend(item);
            }
            Fact::QuestionAnswered { item, .. } if !self.apps.contains(&item) => {
                task.wrote.insert(event.author);
            }
            _ => {}
        }
        Ok(())
    }

    /// `fork` begins, if it is one, with what was written in its source until
    /// now, wherever it was forked, which no fact says; of a side chat, with
    /// what was in the Task beside it too.
    fn forked(&mut self, fork: ThreadId) {
        let Some(from) = self.rows.get(&fork).and_then(|row| row.forked_from) else {
            return;
        };
        let mut source = self.tasks.get(&from).cloned().unwrap_or_default();
        // One that came says it in its row alone.
        let row = self.rows.get(&from).and_then(|row| row.side_of);
        let beside = source.side_of.or(row);
        let of_lost = |beside| self.tasks.get(&beside).is_some_and(|task| task.lost);
        // Now: once that Task has left, nothing here says so any more.
        source.lost |= beside.is_some_and(of_lost);
        // Its own Agent says nothing of whom it is for.
        if let Some(agent) = self.agent_of(from) {
            source.wrote.remove(&Participant::Agent(agent));
        }
        let task = self.tasks.entry(fork).or_default();
        task.wrote.extend(source.wrote);
        task.elsewhere.extend(source.elsewhere);
        task.knows.extend(source.knows);
        task.knows.extend(beside);
        task.whole = source.whole;
        task.lost |= source.lost;
    }

    /// The Agent of `thread`, here or gone, where that is said.
    fn agent_of(&self, thread: ThreadId) -> Option<AgentId> {
        let here = self.rows.get(&thread).map(|row| row.agent);
        here.or_else(|| self.tasks.get(&thread)?.agent)
    }

    /// Keeps each writer that the rows do not show, as [`super::keep_writers`]
    /// would have as their words went; and that the log was read.
    fn keep(mut self, sql: &Connection, read: i64) -> Result<(), Error> {
        // Another read, of a move, was first: what came since is no older Task.
        if through(sql)? {
            return Ok(());
        }
        // One made since the last page took what was kept of its source, which
        // this was not yet.
        for (thread, row) in rows(sql)? {
            if self.rows.insert(thread, row).is_none() {
                self.forked(thread);
            }
            if !self.tasks.get(&thread).is_some_and(|task| task.whole) {
                landed(sql, thread)?;
            }
        }
        let agents = self
            .tasks
            .keys()
            .filter_map(|&thread| self.agent_of(thread));
        let agents: HashSet<_> = agents.collect();
        for (&thread, task) in &self.tasks {
            let agent = match self.agent_of(thread) {
                Some(agent) => agent,
                None => gone(sql, thread)?,
            };
            let shown = own(sql, thread)?;
            let mut wrote = Vec::from_iter(task.lost.then(|| LOST.to_owned()));
            for &author in &task.wrote {
                let named = store::json(&author)?;
                if shown.contains(&named) {
                    continue;
                }
                // Who wrote where an Agent works is kept here too.
                let is_here = |of: &AgentId| Ok(agents.contains(of));
                wrote.push(as_kept(named, Some(agent), is_here)?);
            }
            for &elsewhere in &task.elsewhere {
                wrote.push(store::json(&Kept::Elsewhere { elsewhere })?);
            }
            for &above in task.side_of.iter().chain(&task.parent) {
                wrote.push(store::json(&Kept::Above(above))?);
            }
            keep_as(sql, (thread, agent), &wrote)?;
        }
        // For whom each is once all that is kept, as [`super::keep_forked`].
        for (&fork, task) in &self.tasks {
            for &beside in &task.knows {
                keep(sql, fork, &super::wrote(sql, beside)?.authors)?;
            }
        }
        let done = "INSERT INTO agents_log_read (through) VALUES (?1)";
        sql.execute(done, params![read])?;
        Ok(())
    }
}

/// The Agent of `thread`, gone, whose log is too old to name it: as what was
/// kept of it says, or [`unnamed`].
fn gone(sql: &Connection, thread: ThreadId) -> Result<AgentId, Error> {
    let kept = "SELECT agent FROM agents_wrote WHERE thread = ?1 LIMIT 1";
    let mut kept = sql.prepare_cached(kept)?;
    match kept.query_row([thread], |row| row.get(0)).optional()? {
        Some(agent) => Ok(agent),
        None => unnamed(thread),
    }
}

/// Stands for the Agent of `thread` where none is known: the Task's own ID,
/// which no Agent goes by. What it began finds who wrote by the Task alone.
fn unnamed(thread: ThreadId) -> Result<AgentId, Error> {
    let unnamed = thread.to_string().parse();
    unnamed.map_err(|error| Refusal::invalid(format!("{error}")).into())
}

/// `thread` is here again, `agent`'s: so is what was kept of it as [`unnamed`].
pub(super) fn named(sql: &Connection, thread: ThreadId, agent: AgentId) -> Result<(), Error> {
    let its = "UPDATE agents_wrote SET agent = ?2 WHERE thread = ?1 AND agent = ?3";
    let mut its = sql.prepare_cached(its)?;
    its.execute(params![thread, agent, unnamed(thread)?])?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::starters::tests::{migrated, task};
    use crate::starters::writers;
    use banda_kernel::{EventId, PersonId};
    use serde_json::{Value, json};

    /// A fact of `thread` as the log has it, by `author`.
    fn fact(author: Participant, thread: ThreadId, kind: &str, payload: Value) -> Event {
        Event {
            seq: 0,
            id: EventId::new(),
            module: "agents".into(),
            kind: kind.into(),
            version: 1,
            subject: Some(thread.to_string()),
            author,
            at: 0,
            payload,
            source: None,
        }
    }

    fn started(author: Participant, thread: ThreadId, more: &Value) -> Event {
        let mut payload = json!({ "thread": thread, "title": "A Task" });
        let more = more.as_object().unwrap().clone();
        payload.as_object_mut().unwrap().extend(more);
        fact(author, thread, "thread.started", payload)
    }

    fn posted(author: Participant, thread: ThreadId, from: Option<Value>) -> Event {
        let (item, turn) = (ItemId::new(), crate::model::TurnId::new());
        let payload = json!({ "item": item, "turn": turn, "text": "hello", "from": from });
        fact(author, thread, "message.posted", payload)
    }

    fn read(sql: &Connection, facts: &[Event]) {
        sql.execute("DELETE FROM agents_log_read", []).unwrap();
        let rows = rows(sql).unwrap();
        let mut said = Said {
            rows,
            ..Said::default()
        };
        for fact in facts {
            said.take(fact).unwrap();
        }
        said.keep(sql, 1).unwrap();
        assert!(through(sql).unwrap());
    }

    /// Whom the log names is kept as a rewind or a deletion now does: of a
    /// Task gone, for what it began; of a fork's source, up to the fork; and
    /// neither an answer to an App's Question nor Send now is writing.
    #[test]
    fn a_log_says_who_wrote_what_the_rows_do_not_show() {
        let sql = migrated();
        let [owner, ann, bob, later] = [(); 4].map(|()| PersonId::new());
        let person = Participant::Person;
        let [first, second, third, helper] = [(); 4].map(|()| AgentId::new());
        let gone = ThreadId::new();
        // An Agent whose Task is gone began this one, for the owner.
        let last = task(&sql, Participant::Agent(first), second);
        let parent = "UPDATE agents_threads SET parent = ?2, person = ?3 WHERE id = ?1";
        sql.execute(parent, params![last, gone, owner]).unwrap();
        let fork = task(&sql, person(owner), third);
        store::set_forked_from(&sql, fork, last).unwrap();
        let alone = task(&sql, person(owner), AgentId::new());
        let asked = ItemId::new();
        let turn = crate::model::TurnId::new();
        let question = json!({ "item": asked, "turn": turn, "title": "Go?", "choices": [],
            "app": "git" });
        let answer = json!({ "item": asked, "choice": "yes" });
        // She sent on what waited, in its writer's words.
        let waits = json!({ "item": ItemId::new(), "turn": turn, "text": "hello" });
        let sent_now = waits.clone();
        read(
            &sql,
            &[
                started(person(owner), gone, &json!({ "agent": first })),
                posted(person(ann), gone, None),
                started(
                    Participant::Agent(first),
                    last,
                    &json!({ "agent": second, "parent": gone }),
                ),
                // Rewound since.
                posted(person(bob), last, None),
                started(person(owner), fork, &json!({ "agent": third })),
                posted(person(later), last, None),
                started(person(owner), alone, &json!({})),
                fact(person(owner), alone, "message.posted", waits),
                fact(person(ann), alone, "message.steered", sent_now),
                fact(person(owner), alone, "question.asked", question),
                fact(person(ann), alone, "question.answered", answer),
            ],
        );
        let of = |thread| writers(&sql, thread).unwrap();
        let all = |thread| of(thread).into_iter().collect::<HashSet<_>>();
        // Its row names an Agent that is not here: that stays one not known.
        let whom = [Some(owner), Some(ann), Some(bob), Some(later), None];
        assert_eq!(all(last), HashSet::from(whom));
        let whom = [Some(owner), Some(ann), Some(bob)];
        assert!(all(fork).is_superset(&whom.into()), "in its source");
        assert!(!all(fork).contains(&Some(later)), "until it began");
        assert_eq!(of(alone), [Some(owner)]);
        // A word of another Project's Agent is none's of here, once it is.
        let from = json!({ "project": banda_kernel::ProjectId::new(), "thread": gone,
            "project_name": "Home", "title": "Theirs" });
        let theirs = posted(Participant::Agent(helper), alone, Some(from));
        read(&sql, &[theirs]);
        task(&sql, person(owner), helper);
        assert_eq!(of(alone), [Some(owner), None]);
    }

    /// A Task gone whose Agent no log here names, and which comes back: what was
    /// kept of it is its Agent's from then on. What was kept of a named one
    /// stays that one's, whoever comes by the Task's ID.
    #[test]
    fn what_was_kept_of_a_task_that_comes_back_is_its_agents() {
        for known in [false, true] {
            let sql = migrated();
            let hers = PersonId::new();
            let owner = Participant::Person(PersonId::new());
            let (helper, told) = (AgentId::new(), task(&sql, owner, AgentId::new()));
            let began = task(&sql, owner, helper);
            store::delete_thread(&sql, began).unwrap();
            if known {
                let theirs = store::json(&Participant::Person(hers)).unwrap();
                keep_as(&sql, (began, helper), [&theirs]).unwrap();
            }
            read(&sql, &[posted(Participant::Person(hers), began, None)]);
            super::super::heard(&sql, told, Participant::Agent(helper)).unwrap();
            let hers_there = |sql: &Connection| writers(sql, told).unwrap().contains(&Some(hers));
            assert_eq!(hers_there(&sql), known);
            let comes = if known { AgentId::new() } else { helper };
            let another = task(&sql, owner, comes);
            let again = "UPDATE agents_threads SET id = ?1 WHERE id = ?2";
            sql.execute(again, params![began, another]).unwrap();
            landed(&sql, began).unwrap();
            store::delete_thread(&sql, began).unwrap();
            assert!(hers_there(&sql));
        }
    }

    /// A side chat that came from another machine says in its row alone which
    /// Task it is beside, and is its bringer's: so is a fork of it.
    #[test]
    fn a_fork_of_what_was_brought_is_for_its_bringer_and_the_task_beside_it() {
        let sql = migrated();
        let [hers, bringer] = [(); 2].map(|()| PersonId::new());
        let owner = Participant::Person(PersonId::new());
        let [beside, side, fork] = [(); 3].map(|()| task(&sql, owner, AgentId::new()));
        let is_beside = "UPDATE agents_threads SET side_of = ?2 WHERE id = ?1";
        sql.execute(is_beside, params![side, beside]).unwrap();
        store::set_forked_from(&sql, fork, side).unwrap();
        let from = banda_kernel::ProjectId::new();
        let came = json!({ "thread": side, "from": from, "machine": "m1pro" });
        read(
            &sql,
            &[
                fact(Participant::Person(bringer), side, "thread.arrived", came),
                posted(Participant::Person(hers), beside, None),
                started(owner, fork, &json!({})),
            ],
        );
        let wrote = writers(&sql, fork).unwrap();
        for one in [hers, bringer] {
            assert!(wrote.contains(&Some(one)), "{wrote:?}");
        }
    }

    /// A word rewound of an Agent whose Task went too, before either was kept:
    /// the log has who wrote there, so none is one not known.
    #[test]
    fn a_word_gone_of_an_agent_gone_is_of_who_wrote_there() {
        let sql = migrated();
        let person = PersonId::new();
        let owner = Participant::Person(person);
        let (helper, gone) = (AgentId::new(), ThreadId::new());
        let told = task(&sql, owner, AgentId::new());
        read(
            &sql,
            &[
                started(owner, gone, &json!({ "agent": helper })),
                started(owner, told, &json!({})),
                posted(Participant::Agent(helper), told, None),
            ],
        );
        assert_eq!(writers(&sql, told).unwrap(), [Some(person)]);
    }

    /// An older log names no Agent as a Task starts: what it began says it. And
    /// a fork made while the log is read has who wrote in its source too.
    #[test]
    fn an_older_start_and_a_late_fork_count_who_wrote() {
        let sql = migrated();
        let hers = PersonId::new();
        let [owner, ann] = [PersonId::new(), hers].map(Participant::Person);
        let (first, gone) = (AgentId::new(), ThreadId::new());
        let began = task(&sql, Participant::Agent(first), AgentId::new());
        let source = task(&sql, owner, AgentId::new());
        sql.execute("DELETE FROM agents_log_read", []).unwrap();
        let mut said = Said::default();
        for fact in [
            started(owner, gone, &json!({})),
            posted(ann, gone, None),
            started(Participant::Agent(first), began, &json!({ "parent": gone })),
            started(owner, source, &json!({})),
            posted(ann, source, None),
        ] {
            said.take(&fact).unwrap();
        }
        let fork = task(&sql, owner, AgentId::new());
        store::set_forked_from(&sql, fork, source).unwrap();
        said.keep(&sql, 1).unwrap();
        for thread in [began, source, fork] {
            let wrote = writers(&sql, thread).unwrap();
            assert!(wrote.contains(&Some(hers)), "{wrote:?}");
        }
    }

    /// A fork of a side chat knows what the Task beside it held as the log was
    /// read, and so does a fork of that one; not what is written there later.
    #[test]
    fn a_fork_of_a_side_chat_is_for_whom_the_task_beside_it_was() {
        let sql = migrated();
        let [hers, theirs] = [(); 2].map(|()| PersonId::new());
        let owner = Participant::Person(PersonId::new());
        let [beside, side, fork, again] = [(); 4].map(|()| task(&sql, owner, AgentId::new()));
        store::set_forked_from(&sql, fork, side).unwrap();
        read(
            &sql,
            &[
                started(owner, beside, &json!({})),
                posted(Participant::Person(hers), beside, None),
                started(owner, side, &json!({ "side_of": beside })),
                started(owner, fork, &json!({})),
            ],
        );
        super::super::keep_forked(&sql, again, fork).unwrap();
        let later = Participant::Person(theirs);
        super::super::heard(&sql, beside, later).unwrap();
        for (thread, live) in [(side, true), (fork, false), (again, false)] {
            let wrote = writers(&sql, thread).unwrap();
            assert!(wrote.contains(&Some(hers)), "{wrote:?}");
            assert_eq!(wrote.contains(&Some(theirs)), live, "{wrote:?}");
        }
    }

    /// Where a Task was in another Project of the machine, or its source is
    /// gone, one not known may have written: its Agent stands no higher, a
    /// fork's of it too, and yet it works with its one Person's token.
    #[test]
    fn what_no_log_here_says_counts_as_one_not_known() {
        let sql = migrated();
        let person = PersonId::new();
        let owner = Participant::Person(person);
        let [came, brought, fork, orphan, titled, tried, of_side] =
            [(); 7].map(|()| task(&sql, owner, AgentId::new()));
        store::set_forked_from(&sql, fork, came).unwrap();
        // Of a side chat, whose Task then left for another Project with it.
        let [passed, side] = [(); 2].map(|()| ThreadId::new());
        store::set_forked_from(&sql, of_side, side).unwrap();
        let gone = ThreadId::new();
        store::set_forked_from(&sql, orphan, gone).unwrap();
        let arrived = |thread, machine: Option<&str>| {
            let from = banda_kernel::ProjectId::new();
            let payload = json!({ "thread": thread, "from": from, "machine": machine });
            fact(owner, thread, "thread.arrived", payload)
        };
        let to = banda_kernel::ProjectId::new();
        let left = |thread| {
            let payload = json!({ "thread": thread, "to": to });
            fact(owner, thread, "thread.left", payload)
        };
        read(
            &sql,
            &[
                arrived(came, None),
                arrived(brought, Some("m1pro")),
                started(owner, fork, &json!({ "title": "A Task fork" })),
                started(owner, gone, &json!({ "title": "A Task fork" })),
                started(owner, orphan, &json!({ "title": "A Task fork fork" })),
                started(owner, titled, &json!({ "title": "Sync our fork" })),
                arrived(tried, None),
                left(tried),
                arrived(passed, None),
                started(owner, side, &json!({ "side_of": passed })),
                started(owner, of_side, &json!({})),
                left(passed),
                left(side),
            ],
        );
        let known = [brought, titled, tried].map(|thread| (thread, false));
        let lost = [came, fork, orphan, of_side].map(|thread| (thread, true));
        for (thread, lost) in known.into_iter().chain(lost) {
            let wrote = writers(&sql, thread).unwrap();
            assert_eq!(wrote[1..].contains(&None), lost, "{wrote:?}");
            let said = crate::starters::as_said(&sql, thread).unwrap();
            assert_eq!(said, (vec![Some(person)], lost), "as the kernel hears it");
            let worked = crate::starters::worked_for(&sql, thread).unwrap();
            assert_eq!(worked.contains(&None), lost, "an answer may be another's");
            let news = crate::model::Item {
                id: ItemId::new(),
                turn: None,
                author: Participant::Agent(AgentId::new()),
                at: 0,
                body: crate::model::Body::Notice {
                    text: "The checks ended.".to_owned(),
                    agent: None,
                    task: None,
                },
            };
            store::insert_item(&sql, thread, &news, None).unwrap();
            let works = crate::starters::works_for(&sql, thread, news.id).unwrap();
            assert_eq!(works, (!lost).then_some(person), "with whose token");
            let title = crate::starters::works_alone(&sql, thread).unwrap();
            assert_eq!(title, works);
        }
    }

    /// A word of another Project's Agent in a Task that came before such words
    /// were marked: only its row says so, as the log it was posted in is not
    /// here.
    #[test]
    fn a_word_from_elsewhere_is_marked_in_a_task_that_came() {
        let sql = migrated();
        let owns = Participant::Person(PersonId::new());
        let helper = AgentId::new();
        let [came, began] = [(); 2].map(|()| task(&sql, owns, AgentId::new()));
        let said = json!({ "kind": "message", "text": "hello", "from": {} });
        let word_into = "INSERT INTO agents_items (id, thread, author, at, body)
            VALUES (?1, ?2, ?3, 0, ?4)";
        let author = store::json(&Participant::Agent(helper)).unwrap();
        let word = params![ItemId::new(), came, author, said.to_string()];
        sql.execute(word_into, word).unwrap();
        read(&sql, &[started(owns, began, &json!({}))]);
        task(&sql, owns, helper);
        assert_eq!(
            writers(&sql, came).unwrap().len(),
            2,
            "its owner, and none known"
        );
        assert_eq!(writers(&sql, began).unwrap().len(), 1);
    }

    /// Whatever a log says, no Task is for fewer than its rows show, nor is
    /// one known who was not.
    #[test]
    fn a_log_that_names_another_takes_no_writer_away() {
        let sql = migrated();
        let [owner, ann] = [(); 2].map(|()| PersonId::new());
        let [first, second, gone] = [(); 3].map(|()| AgentId::new());
        let hers = task(&sql, Participant::Person(ann), first);
        let helped = task(&sql, Participant::Person(owner), second);
        let began = task(&sql, Participant::Agent(gone), AgentId::new());
        super::super::heard(&sql, helped, Participant::Agent(gone)).unwrap();
        let of = |thread| writers(&sql, thread).unwrap();
        let before = [hers, helped, began].map(of);
        assert_eq!(before[2], [None, None]);
        let owns = Participant::Person(owner);
        let named = ThreadId::new();
        read(
            &sql,
            &[
                started(owns, hers, &json!({ "agent": first })),
                started(owns, named, &json!({ "agent": gone })),
                started(owns, began, &json!({})),
                posted(owns, named, None),
            ],
        );
        for (thread, was) in [hers, helped, began].into_iter().zip(before) {
            let now = of(thread);
            assert!(was.iter().all(|one| now.contains(one)), "{was:?} {now:?}");
            assert_eq!(was[0], now[0], "whose it is");
        }
    }
}
