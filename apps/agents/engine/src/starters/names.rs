//! The other IDs this machine's owner goes by in this Project's rows
//! (ADR 0179, decision 8; #5215). Another machine of theirs knew them by
//! an ID of its own, and a Project it began keeps it. So each Person a row
//! names is read through [`of`], and nothing written is changed but the
//! marks, which join the owner's (`marks::joined`).

use super::{begins_anew, owns};
use crate::model::Fact;
use crate::moving::Carries;
use crate::{arcs, effects, emit_in_project, marks};
use banda_kernel::{Error, EventFilter, ModuleProject, Participant, PersonId, Tx};
use rusqlite::{Connection, OptionalExtension, params};
use std::collections::BTreeSet;
use std::time::Duration;

/// How soon a name learned while the Project is open is taken: a look at
/// what the kernel holds, and no read of the Project.
const LOOKS: Duration = Duration::from_secs(5);

/// The Person `person` names here: the owner, by any ID of theirs the
/// Project's rows name, else themselves.
pub fn of(sql: &Connection, person: PersonId) -> Result<PersonId, Error> {
    let owner = sql
        .prepare_cached("SELECT owner FROM agents_owner_names WHERE person = ?1")?
        .query_row(params![person], |row| row.get(0))
        .optional()?;
    Ok(owner.unwrap_or(person))
}

/// The listener of the Tasks that come into a Project, from another here
/// or of another machine, whose rows may name a Person it did not.
const LISTENER: &str = "owner-names";

/// Learns the owner's names as `project` opens, before anything reads
/// whose a Task is, and again as the kernel learns another, or a Task came,
/// as long as it is open. One whose rows name no other Person is looked at
/// again only then, or as it opens again: what is written here names the
/// owner by their ID here. Answers whom its rows name that were ever removed
/// from this machine.
pub async fn start(project: &ModuleProject, carries: &Carries) -> Result<Vec<PersonId>, Error> {
    let mut others = learn(project, carries.given()).await?;
    let named = others.iter().map(|&(person, _)| person);
    let removed = named.filter(|person| begins_anew(project, *person).is_some());
    let removed = removed.collect();
    let came = EventFilter {
        module: Some("agents".into()),
        subject: None,
        kinds: Some(vec!["thread.arrived".into()]),
    };
    let mut came = project.listen(LISTENER, came).await?;
    let carries = carries.clone();
    tokio::spawn(async move {
        // The place of the last Task that came, whose rows are to be read.
        let mut due = None;
        loop {
            tokio::select! {
                more = came.next() => match more {
                    Ok(Some(event)) => due = Some(event.seq),
                    Ok(None) | Err(_) => return,
                },
                () = tokio::time::sleep(LOOKS), if due.is_some() || !others.is_empty() => {}
            }
            let Some(open) = came.project() else { return };
            let up = carries.given();
            let moved = |&(person, theirs)| owners(&open, up, person, theirs) != theirs;
            if due.is_none() && !others.iter().any(moved) {
                continue;
            }
            match learn(&open, up).await {
                Ok(learned) => others = learned,
                Err(error) => {
                    tracing::warn!(%error, "a name of the owner's is not learned");
                    continue;
                }
            }
            drop(open);
            if let Some(seq) = due.take()
                && let Err(error) = came.ack_through(seq).await
            {
                tracing::warn!(%error, "the names' place in the log was not kept");
            }
        }
    });
    Ok(removed)
}

/// Whether `person` is the owner, as the kernel says. One `kept` as theirs
/// stays so until the engine is `up`: the kernel hears the network's names
/// only once every Project opened (#5272 would have it know them before).
fn owners(project: &ModuleProject, up: bool, person: PersonId, kept: bool) -> bool {
    owns(project, person) || (kept && !up)
}

/// Reads the names of `project`'s rows anew, as [`learned`] says them.
async fn learn(project: &ModuleProject, up: bool) -> Result<Vec<(PersonId, bool)>, Error> {
    let asked = project.clone();
    (project.write(move |tx| learned(tx, &asked, up))).await
}

/// Each Person the rows of `project` name but the owner by their ID here,
/// and whether that is the owner too ([`owners`]). Those that are, are
/// kept, and the marks under them join the owner's; where that changes,
/// every list is read anew, and an Arc here may be of a Person who has
/// their main one elsewhere. A Task that called the other ID is said to no
/// one again: the lists show it, and an Arc's next catch-up tells it. One
/// they wrote in here, which called no one, calls them now.
pub(crate) fn learned(
    tx: &mut Tx<'_>,
    project: &ModuleProject,
    up: bool,
) -> Result<Vec<(PersonId, bool)>, Error> {
    let owner = effects::banda(project);
    let kept = kept(tx.sql())?;
    let (mut others, mut names) = (Vec::new(), BTreeSet::new());
    for person in named(tx.sql())? {
        if person == owner {
            continue;
        }
        let theirs = owners(project, up, person, kept.contains(&(person, owner)));
        if theirs {
            names.insert((person, owner));
        }
        others.push((person, theirs));
    }
    let renamed = names != kept;
    if renamed {
        keep(tx.sql(), &names)?;
        arcs::elect_later(tx, true)?;
    }
    if (!names.is_empty() && marks::joined(tx.sql())?) || renamed {
        emit_in_project(tx, Participant::Person(owner), &Fact::MarksMoved {})?;
    }
    Ok(others)
}

/// Keeps `names` in place of those kept, each with the owner's ID here.
fn keep(sql: &Connection, names: &BTreeSet<(PersonId, PersonId)>) -> Result<(), Error> {
    sql.execute("DELETE FROM agents_owner_names", [])?;
    for (person, owner) in names {
        sql.execute(
            "INSERT INTO agents_owner_names (person, owner) VALUES (?1, ?2)",
            params![person, owner],
        )?;
    }
    Ok(())
}

/// The names kept, each with the owner's ID.
fn kept(sql: &Connection) -> Result<BTreeSet<(PersonId, PersonId)>, Error> {
    let mut read = sql.prepare("SELECT person, owner FROM agents_owner_names")?;
    let rows = read.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// Every Person this Project's rows name: who started a Task, wrote in one
/// or is kept as one who did, as [`super::AUTHORS`] reads it of one Task,
/// whose marks it keeps, and whose a Task an Agent began is, or a turn, a
/// wait or a message that waits for a yes or for its machine. The Agents,
/// most of the authors of a long log, are left in it.
pub(super) fn named(sql: &Connection) -> Result<BTreeSet<PersonId>, Error> {
    let mut read = sql.prepare(
        r#"SELECT author FROM agents_threads WHERE author LIKE '{"kind":"person"%'
         UNION SELECT author FROM agents_wrote WHERE author LIKE '{"kind":"person"%'
         UNION SELECT author FROM agents_items INDEXED BY agents_items_by_writer
           WHERE json_extract(body, '$.kind') = 'message' AND author LIKE '{"kind":"person"%'
         UNION SELECT json_extract(body, '$.answered_by') FROM agents_items
           WHERE json_extract(body, '$.answered_by') IS NOT NULL
             AND json_extract(body, '$.app') IS NULL
         UNION SELECT edited.value FROM agents_items, json_each(body, '$.edited_by') AS edited
           WHERE json_extract(body, '$.edited_by') IS NOT NULL"#,
    )?;
    let authors = read.query_map([], |row| row.get::<_, String>(0))?;
    let mut named = BTreeSet::new();
    for author in authors {
        // One this build cannot read names no one it knows.
        if let Ok(Participant::Person(person)) = serde_json::from_str(&author?) {
            named.insert(person);
        }
    }
    let mut whose = sql.prepare(
        "SELECT person FROM agents_views
         UNION SELECT person FROM agents_threads WHERE person IS NOT NULL
         UNION SELECT person FROM agents_waits WHERE person IS NOT NULL
         UNION SELECT person FROM agents_held WHERE person IS NOT NULL
         UNION SELECT person FROM agents_queued WHERE person IS NOT NULL
         UNION SELECT person FROM agents_asked WHERE person IS NOT NULL",
    )?;
    let whose = whose.query_map([], |row| row.get(0))?;
    named.extend(whose.collect::<rusqlite::Result<Vec<PersonId>>>()?);
    named.extend(crate::store::persons_of_turns(sql)?);
    Ok(named)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{ItemId, ThreadId, TurnId};
    use crate::starters::tests::{migrated, task};
    use crate::starters::{acts_for, writers};
    use crate::store;
    use banda_kernel::AgentId;

    /// A Task the owner began on another machine of theirs is theirs here
    /// once its ID is known, and one another Person began is not (#5215).
    #[test]
    fn a_task_another_machine_of_the_owner_began_is_the_owners() {
        let sql = migrated();
        let [owner, there, ann] = [(); 3].map(|()| PersonId::new());
        let moved = task(&sql, Participant::Person(there), AgentId::new());
        let anns = task(&sql, Participant::Person(ann), AgentId::new());
        // The turn that began later is the later one, by whichever clock.
        let mut turns = [TurnId::new(), TurnId::new()];
        turns.reverse();
        for turn in turns {
            sql.execute(
                "INSERT INTO agents_turns (id, thread, agent, author, message, state, created_at)
                 VALUES (?1, ?2, '', '', '', 'done', 0)",
                params![turn, moved],
            )
            .unwrap();
        }
        let seen = |person, turn| marks::set(&sql, moved, person, "seen", turn).unwrap();
        seen(there, turns[1]);
        seen(owner, turns[0]);
        marks::set(&sql, moved, there, "pinned", 5).unwrap();
        marks::set(&sql, anns, ann, "pinned", 6).unwrap();
        assert_eq!(named(&sql).unwrap(), [owner, there, ann].into());
        // Those too whom only a message that waits names (#5369).
        let [held, queued, asked] = [(); 3].map(|()| PersonId::new());
        for (row, person) in [
            (
                "agents_held (item, thread, held, at, person) VALUES ('h', '', '', 0, ?1)",
                held,
            ),
            (
                "agents_queued (id, key, person) VALUES ('q', '', ?1)",
                queued,
            ),
            (
                "agents_asked (item, thread, asked, person) VALUES ('a', '', '', ?1)",
                asked,
            ),
        ] {
            sql.execute(&format!("INSERT INTO {row}"), params![person])
                .unwrap();
        }
        assert_eq!(
            named(&sql).unwrap(),
            [owner, there, ann, held, queued, asked].into()
        );
        assert_eq!(acts_for(&sql, moved).unwrap(), Some(there));

        store::keep_before(&sql, there, &[]).unwrap();
        keep(&sql, &[(there, owner)].into()).unwrap();
        assert!(!store::marked(&sql, moved, there).unwrap());
        assert!(marks::joined(&sql).unwrap());
        assert_eq!(acts_for(&sql, moved).unwrap(), Some(owner));
        assert_eq!(writers(&sql, moved).unwrap(), [Some(owner)]);
        assert_eq!(acts_for(&sql, anns).unwrap(), Some(ann));
        // Their marks under both IDs are one: the newest turn seen, and
        // each other mark either had.
        let marks = |thread: ThreadId, person| {
            store::marks_of(&sql, &[thread])
                .unwrap()
                .remove(&(thread, person))
        };
        let (_, seen, pinned, _) = marks(moved, owner).unwrap();
        assert_eq!((seen, pinned), (Some(turns[1]), Some(5)));
        assert!(marks(moved, there).is_none());
        assert!(marks(anns, ann).is_some());

        // One the owner pinned, made unread or wrote in here since is not
        // back in the archive of before; one they only saw here, or wrote in
        // before, is. A pin takes no Later away, and neither does a Later it.
        let mine = || task(&sql, Participant::Person(owner), AgentId::new());
        let [pinned, unread, wrote, before, only_saw, off] = [(); 6].map(|()| mine());
        let set = |task, person, column, value: &dyn rusqlite::ToSql| {
            marks::set(&sql, task, person, column, value).unwrap();
        };
        for task in [pinned, unread, wrote, before, only_saw] {
            set(task, there, "hidden", &r#"{"at":7}"#);
            set(task, there, "seen", &turns[1]);
        }
        set(pinned, owner, "pinned", &8);
        set(unread, owner, "cleared_at", &8);
        set(only_saw, owner, "seen", &turns[0]);
        let by = Participant::Person(owner);
        let later = serde_json::json!({ "at": 7, "by": by, "someday": true });
        set(off, there, "pinned", &9);
        set(off, owner, "later", &store::json(&later).unwrap());
        let wrote_in = |task: ThreadId, person: PersonId, at: i64| {
            let author = store::json(&Participant::Person(person)).unwrap();
            sql.execute(
                r#"INSERT INTO agents_items (id, thread, author, at, body)
                 VALUES (?1, ?2, ?3, ?4, '{"kind":"message"}')"#,
                params![ItemId::new(), task, author, at],
            )
            .unwrap();
        };
        wrote_in(wrote, owner, 8);
        wrote_in(before, owner, 6);
        assert!(marks::joined(&sql).unwrap());
        let of = |task| {
            let (_, seen, pinned, hidden) = marks(task, owner).unwrap();
            (seen, pinned, hidden.is_some())
        };
        assert_eq!(of(pinned), (Some(turns[1]), Some(8), false));
        assert_eq!(of(unread), (None, None, false));
        assert_eq!(of(wrote), (Some(turns[1]), None, false));
        assert_eq!(of(off), (None, Some(9), false));
        assert!(marks(off, owner).unwrap().0.is_some(), "its Later stays");
        for task in [before, only_saw] {
            assert_eq!(of(task), (Some(turns[1]), None, true));
        }

        // Of a Later and an archive the one of last stands, and nothing of
        // before beside it: a Later that woke here goes for one put off
        // there since, an archive here too, and an archive there ends a pin
        // and a Later here. One answered here since sleeps no more.
        let [woke, away, put_away, slept, answered] = [(); 5].map(|()| mine());
        let mut over = later.clone();
        over["woke"] = serde_json::json!({ "at": 8, "by": "time" });
        let mut since = later.clone();
        since["at"] = 9.into();
        // One their Agent put off, and that one woken since, by it too.
        let mut put_off = since.clone();
        put_off["by"] = serde_json::json!(Participant::Agent(AgentId::new()));
        let mut again = put_off.clone();
        again["woke"] = serde_json::json!({ "at": 10, "by": "woken" });
        let [later, over, since, put_off, again] =
            [later, over, since, put_off, again].map(|one| store::json(&one).unwrap());
        set(woke, owner, "later", &over);
        set(woke, there, "later", &since);
        set(away, owner, "hidden", &r#"{"at":7}"#);
        set(away, there, "later", &since);
        set(put_away, owner, "pinned", &5);
        set(put_away, there, "hidden", &r#"{"at":7}"#);
        set(slept, owner, "later", &later);
        set(slept, there, "hidden", &r#"{"at":9}"#);
        set(answered, there, "later", &later);
        let body = serde_json::json!({ "kind": "question", "answered_by": by, "answered_at": 8 });
        sql.execute(
            "INSERT INTO agents_items (id, thread, author, at, body) VALUES (?1, ?2, '', 6, ?3)",
            params![ItemId::new(), answered, store::json(&body).unwrap()],
        )
        .unwrap();
        // What their Agent put off by the ID it knows is nothing they did:
        // their own Someday stays. Its Later stays where they did nothing.
        let [theirs, woken_by_agent, agents] = [(); 3].map(|()| mine());
        for task in [theirs, agents] {
            set(task, there, "later", &put_off);
        }
        // `woke` says one an Agent woke as by hand.
        set(woken_by_agent, there, "later", &again);
        set(woken_by_agent, owner, "later", &later);
        set(theirs, owner, "later", &later);
        set(agents, owner, "seen", &turns[0]);
        // So too of three IDs, whichever is read first: what they wrote by
        // one takes a Later of before by another, and a pin by one the
        // archive of before.
        let two = [(there, PersonId::new()), (PersonId::new(), there)];
        let apart = two.map(|(one, other)| {
            let [wrote, pinned] = [(); 2].map(|()| mine());
            set(wrote, one, "later", &later);
            set(wrote, other, "seen", &turns[0]);
            wrote_in(wrote, other, 8);
            set(pinned, one, "hidden", &r#"{"at":7}"#);
            set(pinned, other, "pinned", &8);
            set(pinned, owner, "pinned", &5);
            [wrote, pinned]
        });
        let third = [two[0].1, two[1].0];
        keep(
            &sql,
            &[there, third[0], third[1]].map(|one| (one, owner)).into(),
        )
        .unwrap();
        assert!(marks::joined(&sql).unwrap());
        let of = |task| {
            let (later, _, pinned, hidden) = marks(task, owner).unwrap_or_default();
            (later.map(|later| later.at), pinned, hidden.is_some())
        };
        assert_eq!(of(woke), (Some(9), None, false));
        assert_eq!(of(away), (Some(9), None, false));
        assert_eq!(of(put_away), (None, None, true));
        assert_eq!(of(slept), (None, None, true));
        assert_eq!(of(answered), (None, None, false));
        assert_eq!(of(theirs), (Some(7), None, false));
        assert_eq!(of(woken_by_agent), (Some(7), None, false));
        assert_eq!(of(agents), (Some(9), None, false));
        for [wrote, pinned] in apart {
            assert_eq!(of(wrote), (None, None, false));
            assert_eq!(of(pinned), (None, Some(5), false));
        }

        // One that is a member's now names the owner no more.
        keep(&sql, &BTreeSet::new()).unwrap();
        assert_eq!(acts_for(&sql, moved).unwrap(), Some(there));
    }
}
