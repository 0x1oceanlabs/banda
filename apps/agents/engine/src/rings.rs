//! Whom a Task rings as its turn ends or it asks (#3425, slice 2): the one
//! place that says it. Those who wrote in it, as [`WRITTEN`] reads
//! them, are its writers; `agents.toml`'s `rings` says which of them it
//! rings ([`Rings`]). One it does not ring sees it unread, with no call;
//! one who never wrote in it, no call and no mark ([`Ring`]). With one
//! Person, they wrote last and are rung, as ever.
//!
//! A list reads it for the Person it is read for (`listing.rs`), so where a
//! Task stands for them (`standing::stands`), the bar's counts, the
//! window's teller and the phone's push, which read the owner's line,
//! follow it.

use crate::marks::{ArchiveAsk, Caller};
use crate::model::{ListedThread, Ring, ThreadId};
use crate::{starters, store};
use banda_kernel::{CommandId, Error, Participant, PersonId, Tx};
use rusqlite::{Connection, params};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// Whom a Task rings, of those who wrote in it, as its turn ends or it
/// asks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum Rings {
    /// The one who wrote in it last; the others who wrote see it unread.
    #[default]
    LastWriter,
    /// Everyone who wrote in it.
    EveryWriter,
    /// No one: everyone who wrote sees it unread.
    Never,
}

/// Those who wrote in `thread`, each with how it reaches them by `rings`
/// (`Rings` or `Unread`),
/// the one who wrote first first. A Person who wrote is theirs; another
/// Task's Agent's write is the Person's its Task acts for
/// (`starters::acts_for`), the one that began it as whose it is where that
/// Agent's Task is not here, and its own Agent's replies are none. Whose
/// write is not known here, another Project's Agent's or a machine's, is
/// no one's; and a Task no one known wrote in is the `owner`'s, as its
/// marks are (`starters::whose`).
pub fn rung(
    sql: &Connection,
    thread: ThreadId,
    rings: Rings,
    owner: PersonId,
) -> Result<Vec<(PersonId, Ring)>, Error> {
    let mut writers = writers(sql, thread)?;
    if writers.is_empty() {
        writers.push(owner);
    }
    let last = writers.last().copied();
    Ok((writers.into_iter())
        .map(|writer| {
            let ring = match rings {
                Rings::LastWriter if Some(writer) == last => Ring::Rings,
                Rings::EveryWriter => Ring::Rings,
                Rings::LastWriter | Rings::Never => Ring::Unread,
            };
            (writer, ring)
        })
        .collect())
}

/// How `thread` reaches `person`, by `rings`: [`Ring::Nothing`] for one
/// who never wrote in it.
pub fn of(
    sql: &Connection,
    thread: ThreadId,
    rings: Rings,
    (person, owner): (PersonId, PersonId),
) -> Result<Ring, Error> {
    let rung = rung(sql, thread, rings, owner)?;
    let theirs = rung.into_iter().find(|(writer, _)| *writer == person);
    Ok(theirs.map_or(Ring::Nothing, |(_, ring)| ring))
}

/// Who wrote in a Task and when they last did, each once: who started
/// it, the authors of its messages, who answered its Harness's Questions,
/// when they answered, and who changed a waiting message, at that
/// message's time (an edit keeps no time of its own). Each by its index
/// (`agents_items_by_writer_at`, `agents_items_by_answerer`,
/// `agents_items_by_editor`), as `starters::writers` reads who wrote; the
/// Task's own Agent, `?2`, is passed over on the index, so its replies,
/// the most of a Task's items, are never read.
const WRITTEN: &str = "SELECT author, max(at) FROM ( \
     SELECT author, created_at AS at FROM agents_threads WHERE id = ?1 \
     UNION ALL SELECT author, max(at) FROM agents_items INDEXED BY agents_items_by_writer_at \
     WHERE thread = ?1 AND author IS NOT ?2 AND json_extract(body, '$.kind') = 'message' \
     GROUP BY author \
     UNION ALL SELECT json_extract(body, '$.answered_by'), \
     coalesce(json_extract(body, '$.answered_at'), at) FROM agents_items \
     WHERE thread = ?1 AND json_extract(body, '$.answered_by') IS NOT NULL \
     AND json_extract(body, '$.app') IS NULL \
     UNION ALL SELECT edited.value, agents_items.at \
     FROM agents_items, json_each(body, '$.edited_by') AS edited \
     WHERE thread = ?1 AND json_extract(body, '$.edited_by') IS NOT NULL \
     ) GROUP BY author";

/// Whether two Persons or more wrote in `thread`: then it is closed for
/// everyone apart from archived (#3425), whoever reads it.
pub fn shared(sql: &Connection, thread: ThreadId) -> Result<bool, Error> {
    Ok(writers(sql, thread)?.len() > 1)
}

/// Whether `listed` may be closed for everyone but for who wrote in it,
/// and two Persons did (#3425): who wrote is asked of no other.
pub fn closes_shared(sql: &Connection, listed: &ListedThread) -> Result<bool, Error> {
    Ok(listed.closable() && shared(sql, listed.thread.id)?)
}

/// Archives a Task as [`crate::marks::archive`] does, which a close asks
/// whether two Persons wrote in it (#3425).
pub fn archive(
    tx: &mut Tx<'_>,
    caller: Caller,
    ask: ArchiveAsk,
    command: CommandId,
) -> Result<(), Error> {
    let shared = ask.close && shared(tx.sql(), ask.thread)?;
    crate::marks::archive(tx, caller, ask, shared, command)
}

/// Of `threads`, those [`closes_shared`] says, as a list says what its
/// reader may do.
pub fn shared_of(
    sql: &Connection,
    threads: &[ListedThread],
) -> Result<std::collections::HashSet<ThreadId>, Error> {
    let mut found = std::collections::HashSet::new();
    for thread in threads {
        if closes_shared(sql, thread)? {
            found.insert(thread.thread.id);
        }
    }
    Ok(found)
}

/// The Persons who wrote in `thread`, each once, by when they last wrote:
/// the latest last.
fn writers(sql: &Connection, thread: ThreadId) -> Result<Vec<PersonId>, Error> {
    let own = store::agent_of(sql, thread)?;
    let itself = own.map(|agent| serde_json::to_string(&Participant::Agent(agent)));
    let mut read = sql.prepare_cached(WRITTEN)?;
    let authors = read.query_map(params![thread, itself.transpose()?], |row| {
        Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?))
    })?;
    let mut writers: Vec<(i64, PersonId)> = Vec::new();
    for author in authors {
        let (author, at) = author?;
        let mut persons = Vec::new();
        match serde_json::from_str::<Participant>(&author) {
            Ok(Participant::Person(person)) => {
                persons.push((at, starters::names::of(sql, person)?));
            }
            // Its own Agent's replies are no one's writes.
            Ok(Participant::Agent(agent)) if Some(agent) == own => {}
            Ok(Participant::Agent(agent)) => {
                // The Agent that began it is not here once it moved: the
                // Task says itself whose it is (#5368).
                let began = "SELECT 1 FROM agents_threads WHERE id = ?1 AND author = ?2";
                let its = match starters::wrote::task_of(sql, thread, agent)? {
                    Some(its) => Some(its),
                    None => (sql.prepare_cached(began)?.exists(params![thread, author])?)
                        .then_some(thread),
                };
                // Whom it worked for as it wrote each (#5369).
                if let Some(its) = its {
                    for (person, at) in store::told_for(sql, thread, &author)? {
                        let person = starters::or_began(sql, its, person)?;
                        persons.extend(person.map(|person| (at, person)));
                    }
                }
            }
            Ok(Participant::Machine(_)) | Err(_) => {}
        }
        for (at, person) in persons {
            match writers.iter_mut().find(|(_, one)| *one == person) {
                Some(kept) => kept.0 = kept.0.max(at),
                None => writers.push((at, person)),
            }
        }
    }
    writers.sort();
    Ok(writers.into_iter().map(|(_, person)| person).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Body, Item, ItemId, QuestionState, Settings, ThreadSummary};
    use banda_kernel::AgentId;

    fn migrated() -> Connection {
        let sql = Connection::open_in_memory().unwrap();
        for migration in store::MIGRATIONS {
            sql.execute_batch(migration).unwrap();
        }
        sql
    }

    /// A new Task in `sql`, that `author` started at 0, of `agent`.
    fn task(sql: &Connection, author: Participant, agent: AgentId) -> ThreadId {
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
        store::insert_thread(sql, &summary, agent, author, &Settings::default()).unwrap();
        sql.execute(
            "UPDATE agents_threads SET created_at = 0 WHERE id = ?1",
            params![summary.id],
        )
        .unwrap();
        summary.id
    }

    fn message(author: Participant, at: i64, edited_by: Vec<Participant>) -> Item {
        Item {
            id: ItemId::new(),
            turn: None,
            author,
            at,
            body: Body::Message {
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
            },
        }
    }

    fn wrote(sql: &Connection, thread: ThreadId, author: Participant, at: i64) {
        store::insert_item(sql, thread, &message(author, at, Vec::new()), None).unwrap();
    }

    #[test]
    fn the_one_who_wrote_last_is_rung_and_the_other_writers_see_it_unread() {
        let sql = migrated();
        let (owner, ann, bo, carl) = (
            PersonId::new(),
            PersonId::new(),
            PersonId::new(),
            PersonId::new(),
        );
        let agent = AgentId::new();
        let work = task(&sql, Participant::Person(ann), agent);
        wrote(&sql, work, Participant::Person(ann), 1);
        wrote(&sql, work, Participant::Person(bo), 2);
        // Its own Agent's reply is no one's write.
        wrote(&sql, work, Participant::Agent(agent), 3);
        let read = |rings| rung(&sql, work, rings, owner).unwrap();
        assert_eq!(
            read(Rings::LastWriter),
            [(ann, Ring::Unread), (bo, Ring::Rings)]
        );
        assert_eq!(
            read(Rings::EveryWriter),
            [(ann, Ring::Rings), (bo, Ring::Rings)]
        );
        assert_eq!(
            read(Rings::Never),
            [(ann, Ring::Unread), (bo, Ring::Unread)]
        );
        // One who never wrote is not among them.
        let whom = |person| of(&sql, work, Rings::LastWriter, (person, owner)).unwrap();
        assert_eq!(whom(bo), Ring::Rings);
        assert_eq!(whom(ann), Ring::Unread);
        assert_eq!(whom(carl), Ring::Nothing);
        // Ann writes again: she is the last.
        wrote(&sql, work, Participant::Person(ann), 4);
        assert_eq!(
            read(Rings::LastWriter),
            [(bo, Ring::Unread), (ann, Ring::Rings)]
        );
    }

    /// One Person alone wrote last, and is rung as ever.
    #[test]
    fn one_person_alone_is_rung() {
        let sql = migrated();
        let (owner, agent) = (PersonId::new(), AgentId::new());
        let work = task(&sql, Participant::Person(owner), agent);
        assert_eq!(
            rung(&sql, work, Rings::LastWriter, owner).unwrap(),
            [(owner, Ring::Rings)]
        );
        wrote(&sql, work, Participant::Person(owner), 1);
        // Its Agent's sub-Task is its Person's too.
        let sub = task(&sql, Participant::Agent(agent), AgentId::new());
        wrote(&sql, sub, Participant::Agent(agent), 2);
        assert_eq!(
            rung(&sql, sub, Rings::LastWriter, PersonId::new()).unwrap(),
            [(owner, Ring::Rings)]
        );
        assert_eq!(
            rung(&sql, sub, Rings::Never, owner).unwrap(),
            [(owner, Ring::Unread)]
        );
    }

    /// What another Task's Agent wrote is theirs whose turn it was, not
    /// whose that Task is (#5369): each who had it write here.
    #[test]
    fn an_agents_words_are_theirs_whose_turn_wrote_them() {
        let sql = migrated();
        let (ann, bo, hers) = (PersonId::new(), PersonId::new(), AgentId::new());
        task(&sql, Participant::Person(ann), hers);
        let (started, its) = (AgentId::new(), Participant::Agent(hers));
        let sub = task(&sql, its, started);
        let tells = |person, at| {
            let item = message(its, at, Vec::new());
            store::insert_item(&sql, sub, &item, None).unwrap();
            let turn = store::Turn {
                person,
                ..store::Turn::queued(sub, started, item.id, crate::model::Opener::Told)
            };
            store::insert_turn(&sql, &turn, its, at, &Default::default()).unwrap();
        };
        let read = || rung(&sql, sub, Rings::LastWriter, PersonId::new()).unwrap();
        tells(Some(bo), 1);
        assert_eq!(read(), [(bo, Ring::Rings)]);
        // One kept before names none: whose that Task is.
        tells(None, 2);
        assert_eq!(read(), [(bo, Ring::Unread), (ann, Ring::Rings)]);
        tells(Some(bo), 3);
        assert_eq!(read(), [(ann, Ring::Unread), (bo, Ring::Rings)]);
    }

    /// Whose write is not known here is no one's; a Task no one known
    /// wrote in is the owner's.
    #[test]
    fn a_task_no_one_known_wrote_in_is_the_owner_s() {
        let sql = migrated();
        let (owner, ann) = (PersonId::new(), PersonId::new());
        let elsewhere = task(&sql, Participant::Agent(AgentId::new()), AgentId::new());
        wrote(&sql, elsewhere, Participant::Agent(AgentId::new()), 1);
        assert_eq!(
            rung(&sql, elsewhere, Rings::LastWriter, owner).unwrap(),
            [(owner, Ring::Rings)]
        );
        wrote(&sql, elsewhere, Participant::Person(ann), 2);
        wrote(&sql, elsewhere, Participant::Agent(AgentId::new()), 3);
        assert_eq!(
            rung(&sql, elsewhere, Rings::LastWriter, owner).unwrap(),
            [(ann, Ring::Rings)]
        );
    }

    /// A Task that says itself whose it is, as one that moved away from the
    /// Agent that began it does, calls them for what that Agent wrote
    /// (#5368); what another Agent not known here writes is no one's.
    #[test]
    fn a_task_calls_whose_it_is_where_the_agent_that_began_it_is_not_here() {
        let sql = migrated();
        let (owner, ann, hers) = (PersonId::new(), PersonId::new(), AgentId::new());
        let moved = task(&sql, Participant::Agent(hers), AgentId::new());
        let keeps = "UPDATE agents_threads SET person = ?2 WHERE id = ?1";
        sql.execute(keeps, params![moved, ann]).unwrap();
        wrote(&sql, moved, Participant::Agent(hers), 1);
        let read = || rung(&sql, moved, Rings::LastWriter, owner).unwrap();
        assert_eq!(read(), [(ann, Ring::Rings)]);
        wrote(&sql, moved, Participant::Person(owner), 2);
        wrote(&sql, moved, Participant::Agent(AgentId::new()), 3);
        assert_eq!(read(), [(ann, Ring::Unread), (owner, Ring::Rings)]);
    }

    /// Who answered a Question, or changed a waiting message, wrote then.
    #[test]
    fn who_answered_or_changed_a_message_wrote_too() {
        let sql = migrated();
        let (owner, ann, bo, dan) = (
            PersonId::new(),
            PersonId::new(),
            PersonId::new(),
            PersonId::new(),
        );
        let agent = AgentId::new();
        let work = task(&sql, Participant::Person(ann), agent);
        wrote(&sql, work, Participant::Person(ann), 1);
        let question = Item {
            id: ItemId::new(),
            turn: None,
            author: Participant::Agent(agent),
            at: 2,
            body: Body::Question {
                title: "Go on?".to_owned(),
                choices: Vec::new(),
                form: None,
                plan: None,
                state: QuestionState::Answered,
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
                answered_at: Some(5),
                closed_by: None,
                closed_why: None,
                about: None,
                on: None,
            },
        };
        store::insert_item(&sql, work, &question, None).unwrap();
        let edited = message(Participant::Person(ann), 4, vec![Participant::Person(bo)]);
        store::insert_item(&sql, work, &edited, None).unwrap();
        // Ann wrote at 4, Bo changed it then, Dan answered at 5.
        let mut found = rung(&sql, work, Rings::LastWriter, owner).unwrap();
        assert_eq!(found.pop(), Some((dan, Ring::Rings)));
        found.sort_by_key(|(person, _)| *person);
        let mut unread = vec![(ann, Ring::Unread), (bo, Ring::Unread)];
        unread.sort_by_key(|(person, _)| *person);
        assert_eq!(found, unread);
    }

    /// Another Task's Agent writes as the Person its Task acts for, but
    /// not an answer to what this Task's Agent asked it (#3425).
    #[test]
    fn an_answer_another_task_s_agent_was_asked_for_is_no_one_s_write() {
        let sql = migrated();
        let (owner, ann) = (PersonId::new(), PersonId::new());
        let (agent, hers) = (AgentId::new(), AgentId::new());
        let work = task(&sql, Participant::Person(owner), agent);
        task(&sql, Participant::Person(ann), hers);
        wrote(&sql, work, Participant::Person(owner), 1);
        let mut answer = message(Participant::Agent(hers), 2, Vec::new());
        if let Body::Message { answers, .. } = &mut answer.body {
            *answers = true;
        }
        store::insert_item(&sql, work, &answer, None).unwrap();
        let read = || rung(&sql, work, Rings::LastWriter, owner).unwrap();
        assert_eq!(read(), [(owner, Ring::Rings)]);
        // What her Agent tells unasked is hers.
        wrote(&sql, work, Participant::Agent(hers), 3);
        assert_eq!(read(), [(owner, Ring::Unread), (ann, Ring::Rings)]);
    }

    /// Whom a Task rings is read by its indexes, never by every item of
    /// it.
    #[test]
    fn who_wrote_and_when_is_read_by_the_indexes() {
        let sql = migrated();
        let mut plan = sql
            .prepare(&format!("EXPLAIN QUERY PLAN {WRITTEN}"))
            .unwrap();
        let plan: Vec<String> = (plan.query_map(params!["t", "a"], |row| row.get(3)).unwrap())
            .map(Result::unwrap)
            .collect();
        let plan = plan.join("\n");
        assert!(plan.contains("agents_items_by_writer_at"), "{plan}");
        assert!(plan.contains("agents_items_by_answerer"), "{plan}");
        assert!(plan.contains("agents_items_by_editor"), "{plan}");
    }
}
