//! Who wrote in a Task or up its chain, kept in `agents_wrote` as those
//! words go: as it is deleted, as it leaves for another Project and as it is
//! rewound. A Task whose Agent they reached is for them still. A row
//! ([`Kept`]) is one who wrote, never a role: whom an Agent stands for, and
//! what a Person may, is read anew; or the Task above, by its ID, so what is
//! kept grows with what was written in the Task alone. No row is ever taken
//! back.

use super::*;
use rusqlite::ToSql;

pub mod logged;

/// A row, in JSON. The Tasks above alone are no objects, so a fork leaves
/// them out by that ([`keep_forked`]).
#[derive(serde::Serialize, serde::Deserialize)]
#[serde(untagged)]
enum Kept {
    /// As the entry named them.
    Author(Participant),
    /// An Agent whose Task was here as its words went. Who wrote in that
    /// Task is kept as it goes in its turn, so it stays known; not where
    /// nothing was, as of the copy of a move that failed.
    Here {
        here: AgentId,
    },
    Above(ThreadId),
    /// An Agent of another Project ([`from_elsewhere`]): no one here knows it.
    Elsewhere {
        elsewhere: AgentId,
    },
}

/// Kept of a Task in which one may have written whom nothing here says any
/// more ([`logged`]), or whom a file does not ([`from_a_file`]).
pub(super) const LOST: &str = r#"{"lost":true}"#;

/// Whom a Task is for, as [`wrote`] read it, each as a row or an entry has them.
#[derive(Clone, Default)]
pub struct Wrote {
    /// A Person, a machine, and an Agent whose Task went elsewhere, who may
    /// be known where, or when, it is.
    pub authors: BTreeSet<String>,
    /// The Agents whose Tasks are here, read as who wrote there.
    here: BTreeSet<String>,
}

/// [`wrote`] of each of the `members` of a move.
pub fn of_each(sql: &Connection, members: &[ThreadId]) -> Result<Vec<(ThreadId, Wrote)>, Error> {
    let members = members.iter();
    members.map(|&one| Ok((one, wrote(sql, one)?))).collect()
}

/// The Tasks `thread` is for whom they are: its parent, and the Task it is a
/// side chat of, whose session it knows.
fn above(sql: &Connection, thread: ThreadId) -> Result<Vec<ThreadId>, Error> {
    let mut above =
        sql.prepare_cached("SELECT parent, side_of FROM agents_threads WHERE id = ?1")?;
    let above = above.query_row(params![thread], |row| {
        Ok([row.get::<_, Option<ThreadId>>(0)?, row.get(1)?])
    });
    Ok(above.optional()?.into_iter().flatten().flatten().collect())
}

/// Who wrote into `thread` itself, and what was kept of it.
pub(super) fn own(sql: &Connection, thread: ThreadId) -> Result<Vec<String>, Error> {
    authors(sql, AUTHORS, thread)
}

/// The authors `query` reads `of` a Task or an Agent.
fn authors(sql: &Connection, query: &str, of: impl ToSql) -> Result<Vec<String>, Error> {
    let mut authors = sql.prepare_cached(query)?;
    let authors = authors.query_map(params![of], |row| row.get(0))?;
    Ok(authors.collect::<Result<_, _>>()?)
}

/// Who wrote into `thread` or up its chain, each Agent whose Task is here as
/// who wrote there.
pub fn wrote(sql: &Connection, thread: ThreadId) -> Result<Wrote, Error> {
    reached(sql, vec![thread], Vec::new())
}

/// The authors who wrote where each Agent worked whose words went from
/// `thread`, as by a rewind: whose the turns were that those words opened.
pub(super) fn behind_gone(sql: &Connection, thread: ThreadId) -> Result<BTreeSet<String>, Error> {
    Ok(reached(sql, Vec::new(), kept_authors(sql, thread)?)?.authors)
}

/// Who wrote into the `tasks` or up their chains, and whom the authors
/// `heard` are.
fn reached(
    sql: &Connection,
    mut tasks: Vec<ThreadId>,
    mut heard: Vec<String>,
) -> Result<Wrote, Error> {
    let mut wrote = Wrote::default();
    let (mut passed, mut seen) = (HashSet::new(), HashSet::new());
    let kept = "SELECT author FROM agents_wrote WHERE agent = ?1";
    loop {
        while let Some(author) = heard.pop() {
            if !seen.insert(author.clone()) {
                continue;
            }
            let (agent, known) = match serde_json::from_str(&author) {
                Ok(Kept::Author(Participant::Agent(agent))) => (agent, false),
                Ok(Kept::Here { here }) => (here, true),
                Ok(Kept::Above(above)) => {
                    tasks.push(above);
                    continue;
                }
                _ => {
                    wrote.authors.insert(author);
                    continue;
                }
            };
            let read = authors(sql, kept, agent)?;
            let known = known && !read.is_empty();
            heard.extend(read);
            let of = store::thread_of(sql, agent)?;
            tasks.extend(of);
            if of.is_some() {
                wrote.here.insert(author);
            } else if !known {
                wrote.authors.insert(author);
            }
        }
        let Some(task) = tasks.pop() else {
            return Ok(wrote);
        };
        if passed.insert(task) {
            tasks.extend(above(sql, task)?);
            heard = own(sql, task)?;
        }
    }
}

/// Who was kept of `thread`, without the Tasks above it.
fn kept_authors(sql: &Connection, thread: ThreadId) -> Result<Vec<String>, Error> {
    let kept = "SELECT author FROM agents_wrote WHERE thread = ?1 AND author LIKE '{%'";
    authors(sql, kept, thread)
}

/// `author` as it is kept of a Task that the Agent `itself` works in: another
/// Agent whose Task `is_here` as such.
fn as_kept(
    author: String,
    itself: Option<AgentId>,
    is_here: impl Fn(&AgentId) -> Result<bool, Error>,
) -> Result<String, Error> {
    match serde_json::from_str(&author) {
        Ok(Participant::Agent(here)) if Some(here) != itself && is_here(&here)? => {
            store::json(&Kept::Here { here })
        }
        _ => Ok(author),
    }
}

/// Keeps who wrote in `thread`, and the Tasks above it, before their words go
/// from it, or it goes.
pub fn keep_writers(sql: &Connection, thread: ThreadId) -> Result<(), Error> {
    let itself = store::agent_of(sql, thread)?;
    let mut wrote = own(sql, thread)?;
    let is_here = |of: &AgentId| Ok(store::thread_of(sql, *of)?.is_some());
    for author in &mut wrote {
        *author = as_kept(std::mem::take(author), itself, is_here)?;
    }
    for above in above(sql, thread)? {
        wrote.push(store::json(&Kept::Above(above))?);
    }
    keep(sql, thread, &wrote)
}

/// The answer of `author`, another Task's Agent, is posted in `thread` in no
/// message ([`crate::talk::answer_noted`]): it wrote there as by one.
pub fn heard(sql: &Connection, thread: ThreadId, author: Participant) -> Result<(), Error> {
    keep(sql, thread, &[store::json(&author)?])
}

/// `thread`, where `agent` works, came in its Project's file, and what that
/// says of who wrote is whoever's who made the file: one not known may have
/// written too.
pub fn from_a_file(sql: &Connection, thread: ThreadId, agent: AgentId) -> Result<(), Error> {
    // The file may say this too, of another Agent than works in it.
    sql.execute(
        "INSERT INTO agents_wrote (thread, agent, author) VALUES (?1, ?2, ?3)
         ON CONFLICT (thread, author) DO UPDATE SET agent = excluded.agent",
        params![thread, agent, LOST],
    )?;
    Ok(())
}

/// `author`, of another Project, writes into `thread`. An Agent works in one
/// Project, so its word is never one's of here, whichever Task has that ID
/// here, or comes to, or is where this one goes.
pub fn from_elsewhere(
    sql: &Connection,
    thread: ThreadId,
    author: Participant,
) -> Result<(), Error> {
    let Participant::Agent(elsewhere) = author else {
        return Ok(());
    };
    keep(sql, thread, &[store::json(&Kept::Elsewhere { elsewhere })?])
}

/// [`from_elsewhere`], of each word in `thread` that says so, as it lands, and
/// [`from_a_file`], where it or a word in it came in one (`store/filed.rs`): it
/// takes no marks of who wrote along to another machine. What was kept of it
/// here while no log named its Agent ([`logged`]) is that Agent's now.
pub fn landed(sql: &Connection, thread: ThreadId) -> Result<(), Error> {
    if let Some(agent) = store::agent_of(sql, thread)? {
        logged::named(sql, thread, agent)?;
        if store::from_file(sql, thread)? {
            from_a_file(sql, thread, agent)?;
        }
    }
    let said = "SELECT DISTINCT author FROM agents_items WHERE thread = ?1
        AND json_extract(body, '$.kind') = 'message' AND json_extract(body, '$.from') IS NOT NULL";
    for author in authors(sql, said, thread)? {
        if let Ok(author) = serde_json::from_str(&author) {
            from_elsewhere(sql, thread, author)?;
        }
    }
    Ok(())
}

/// The Task here of `agent`, who wrote in `thread`; none where it wrote
/// [`from_elsewhere`].
pub fn task_of(
    sql: &Connection,
    thread: ThreadId,
    agent: AgentId,
) -> Result<Option<ThreadId>, Error> {
    let other = store::json(&Kept::Elsewhere { elsewhere: agent })?;
    let is = "SELECT 1 FROM agents_wrote WHERE thread = ?1 AND author = ?2";
    if sql.prepare_cached(is)?.exists(params![thread, other])? {
        return Ok(None);
    }
    store::thread_of(sql, agent)
}

fn keep<'a>(
    sql: &Connection,
    thread: ThreadId,
    authors: impl IntoIterator<Item = &'a String>,
) -> Result<(), Error> {
    match store::agent_of(sql, thread)? {
        Some(agent) => keep_as(sql, (thread, agent), authors),
        None => Ok(()),
    }
}

/// The same, of a Task that `agent` works in, or did: it may be gone.
fn keep_as<'a>(
    sql: &Connection,
    (thread, agent): (ThreadId, AgentId),
    authors: impl IntoIterator<Item = &'a String>,
) -> Result<(), Error> {
    let mut keeps = sql.prepare_cached(
        "INSERT OR IGNORE INTO agents_wrote (thread, agent, author) VALUES (?1, ?2, ?3)",
    )?;
    // Its own Agent says nothing of whom it is for, and is another's word in
    // a fork.
    let itself = store::json(&Participant::Agent(agent))?;
    for author in authors.into_iter().filter(|author| **author != itself) {
        keeps.execute(params![thread, agent, author])?;
    }
    Ok(())
}

/// `to`, a fork of `from`, is for those kept of `from`, as its entries go
/// along, and not for the Tasks above it; of a side chat, whose fork is
/// beside no Task, for whom it was.
pub fn keep_forked(sql: &Connection, to: ThreadId, from: ThreadId) -> Result<(), Error> {
    if store::sides::of(sql, from)?.is_some() {
        return keep(sql, to, &wrote(sql, from)?.authors);
    }
    keep(sql, to, &kept_authors(sql, from)?)
}

/// The `members` came from another Project of this machine, each with who
/// `wrote` in it there.
pub fn came(sql: &Connection, members: &[(ThreadId, Wrote)]) -> Result<(), Error> {
    for (member, went) in members {
        keep(sql, *member, &went.authors)?;
    }
    Ok(())
}

/// Whether all who wrote in each of the `members` or up its chain `went`
/// along to another Project of this machine: false where another did since.
/// An Agent whose Task went meanwhile is known by who wrote there.
pub fn all_went(sql: &Connection, members: &[(ThreadId, Wrote)]) -> Result<bool, Error> {
    for (member, went) in members {
        let known = |author| went.authors.contains(author) || went.here.contains(author);
        if !wrote(sql, *member)?.authors.iter().all(known) {
            return Ok(false);
        }
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::super::tests::{message, migrated, task};
    use super::*;

    /// A Task that came in its Project's file is one's not known on the machine
    /// it lands on too, and so are what was forked from it and one its Agent
    /// wrote in: no title of theirs is written with a Person's own token.
    #[test]
    fn a_task_of_a_file_is_one_s_not_known_where_it_lands() {
        let sql = migrated();
        let ann = Participant::Person(PersonId::new());
        let its = AgentId::new();
        let came = task(&sql, ann, its);
        store::all_from_file(&sql).unwrap();
        let [side, fork, told, beside, new] = [(); 5].map(|()| task(&sql, ann, AgentId::new()));
        for (to, author) in [(told, its), (new, AgentId::new())] {
            let item = crate::model::Item {
                id: ItemId::new(),
                turn: None,
                author: ann,
                at: 0,
                body: message(vec![]),
            };
            store::insert_item(&sql, to, &item, None).unwrap();
            store::keep_said_by_file(&sql, item.id, &Participant::Agent(author)).unwrap();
        }
        for (to, from) in [(side, came), (fork, side), (beside, told), (new, new)] {
            store::keep_from_file(&sql, to, from).unwrap();
        }
        for one in [came, fork, told, beside, new] {
            landed(&sql, one).unwrap();
            assert_eq!(works_alone(&sql, one).unwrap().is_some(), one == new);
        }
    }

    /// Whom a Task is for stays known as the words that say so go: of a Task
    /// deleted or moved, by its ID and its Agent's, a Task one of its Agent's
    /// began in turn too; and, moved, in the Project it came to.
    #[test]
    fn who_wrote_up_a_task_s_chain_is_kept_as_their_words_go() {
        let sql = migrated();
        let [owner, ann] = [(); 2].map(|()| PersonId::new());
        let [first, second, third] = [(); 3].map(|()| AgentId::new());
        let began = task(&sql, Participant::Person(ann), first);
        let next = task(&sql, Participant::Agent(first), second);
        let last = task(&sql, Participant::Agent(second), third);
        // Begun in the owner's turn there: her words alone lower it.
        for of in [next, last] {
            let keeps = "UPDATE agents_threads SET person = ?2 WHERE id = ?1";
            sql.execute(keeps, params![of, owner]).unwrap();
        }
        let theirs = |sql: &Connection, of| writers(sql, of).unwrap().contains(&Some(ann));
        assert!(theirs(&sql, last));
        // It moves: there, by what went with it.
        let there = migrated();
        task(&there, Participant::Agent(second), third);
        let went = wrote(&sql, last).unwrap();
        let landed = store::thread_of(&there, third).unwrap().unwrap();
        assert!(!theirs(&there, landed));
        let went = [(landed, went)];
        came(&there, &went).unwrap();
        came(&there, &went).unwrap();
        assert!(theirs(&there, landed));
        let rows = "SELECT COUNT(*) FROM agents_wrote";
        let rows = there.query_row(rows, [], |row| row.get::<_, i64>(0));
        assert_eq!(
            rows.unwrap(),
            i64::try_from(went[0].1.authors.len()).unwrap(),
            "each once"
        );
        let fork = task(&there, Participant::Person(owner), AgentId::new());
        keep_forked(&there, fork, landed).unwrap();
        assert!(theirs(&there, fork));
        // And here, as each above it goes.
        for of in [began, next] {
            keep_writers(&sql, of).unwrap();
            store::delete_thread(&sql, of).unwrap();
            assert!(theirs(&sql, last));
        }
        // One whose Agent is not here is not known until its Task is, here
        // or where it went.
        let (gone, came) = (AgentId::new(), AgentId::new());
        let waits = task(&sql, Participant::Agent(gone), came);
        let keeps = "UPDATE agents_threads SET person = ?2 WHERE id = ?1";
        sql.execute(keeps, params![waits, owner]).unwrap();
        keep_writers(&sql, waits).unwrap();
        assert_eq!(writers(&sql, waits).unwrap(), [Some(owner), None]);
        task(&sql, Participant::Person(owner), gone);
        assert_eq!(writers(&sql, waits).unwrap(), [Some(owner)]);
        // What its own Agent wrote says nothing of it, nor of a fork.
        let (author, source) = (AgentId::new(), Participant::Person(owner));
        let source = task(&sql, source, author);
        let itself = store::json(&Participant::Agent(author)).unwrap();
        keep(&sql, source, &[itself]).unwrap();
        keep_writers(&sql, source).unwrap();
        let fork = task(&sql, Participant::Person(owner), AgentId::new());
        keep_forked(&sql, fork, source).unwrap();
        store::delete_thread(&sql, source).unwrap();
        assert_eq!(writers(&sql, fork).unwrap(), [Some(owner)]);
        // A side chat is for whom its Task is, and so is a fork of it.
        let side = task(&sql, Participant::Person(owner), AgentId::new());
        store::sides::link(&sql, side, last, None).unwrap();
        let fork = task(&sql, Participant::Person(owner), AgentId::new());
        keep_forked(&sql, fork, side).unwrap();
        assert!(theirs(&sql, side) && theirs(&sql, fork));
        // Who writes in the Task since is not in what the fork knows.
        let max = Participant::Person(PersonId::new());
        let started = "UPDATE agents_threads SET author = ?2 WHERE id = ?1";
        let max = store::json(&max).unwrap();
        sql.execute(started, params![side, max]).unwrap();
        let known = |of| wrote(&sql, of).unwrap().authors.contains(&max);
        assert!(known(side) && !known(fork));
        // A Task up the chain that goes as one moves changes nothing of who
        // wrote, nor does one that comes; another who writes there does, and
        // an Agent not known here.
        let (top, low) = (AgentId::new(), AgentId::new());
        let up = task(&sql, Participant::Person(ann), top);
        let moves = task(&sql, Participant::Agent(top), low);
        let went = [(moves, wrote(&sql, moves).unwrap())];
        keep_writers(&sql, up).unwrap();
        store::delete_thread(&sql, up).unwrap();
        assert!(all_went(&sql, &went).unwrap());
        let gone = [(moves, wrote(&sql, moves).unwrap())];
        let up = task(&sql, Participant::Person(ann), top);
        assert!(all_went(&sql, &gone).unwrap());
        sql.execute(started, params![up, max]).unwrap();
        assert!(!all_went(&sql, &gone).unwrap());
        let other = store::json(&Participant::Agent(AgentId::new())).unwrap();
        sql.execute(started, params![up, other]).unwrap();
        assert!(!all_went(&sql, &went).unwrap());
        // What is kept of each is its own, however long the chain is.
        let each =
            "SELECT MAX(kept) FROM (SELECT COUNT(*) AS kept FROM agents_wrote GROUP BY thread)";
        let first = task(&sql, Participant::Person(owner), AgentId::new());
        let mut above = first;
        for _ in 0..20 {
            let next = task(&sql, Participant::Person(owner), AgentId::new());
            store::set_parent(&sql, next, above).unwrap();
            above = next;
        }
        let mut goes = Some(above);
        while let Some(of) = goes {
            goes = store::parent_of(&sql, of).unwrap();
            keep_writers(&sql, of).unwrap();
            store::delete_thread(&sql, of).unwrap();
        }
        let each: i64 = sql.query_row(each, [], |row| row.get(0)).unwrap();
        assert!(each < 6, "{each}");
        // An Agent whose Task was here as its words went is known by who
        // wrote there, as that Task goes too.
        for by in [owner, ann] {
            let agent = AgentId::new();
            let other = task(&sql, Participant::Person(by), agent);
            let of = task(&sql, Participant::Agent(agent), AgentId::new());
            keep_writers(&sql, of).unwrap();
            let own = store::json(&Participant::Person(owner)).unwrap();
            sql.execute(started, params![of, own]).unwrap();
            keep_writers(&sql, other).unwrap();
            store::delete_thread(&sql, other).unwrap();
            let theirs = [Some(owner), Some(ann)];
            let known = if by == owner { &theirs[..1] } else { &theirs };
            assert_eq!(writers(&sql, of).unwrap(), known);
        }
        // Not where nobody was kept of it, as of a copy taken back.
        let agent = AgentId::new();
        let other = task(&sql, Participant::Person(ann), agent);
        let of = task(&sql, Participant::Agent(agent), AgentId::new());
        keep_writers(&sql, of).unwrap();
        store::delete_thread(&sql, other).unwrap();
        assert!(writers(&sql, of).unwrap().contains(&None));
        // One who wrote in none of them is not among them.
        let alone = task(&sql, Participant::Person(owner), AgentId::new());
        keep_writers(&sql, alone).unwrap();
        assert_eq!(writers(&sql, alone).unwrap(), [Some(owner)]);
    }
}
