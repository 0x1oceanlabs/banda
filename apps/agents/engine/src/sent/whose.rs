//! Whose each message a Task sent another Project is, kept in
//! `agents_asked` as it goes, by the ID that goes with it (#5369): so its
//! answer, or Banda's word of it, is theirs whoever's turn ran since, and
//! where no turn was at work or its entry is gone. A row goes where its Task
//! does (`store::THREAD_TABLES`).

use crate::elsewhere::Asker;
use crate::model::{Body, Item, ItemId, ThreadId};
use crate::{starters, store, waits, writer};
use banda_kernel::{Error, Participant, PersonId, Tx};
use rusqlite::{Connection, OptionalExtension, params};

/// Whose what a Task sent is, as what comes of it finds them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Whose {
    /// Theirs; none where the Task is for no one known here.
    Of(Option<PersonId>),
    /// One's of several who had turns in the Task, and which is not known, as
    /// of a message sent before it was kept, or answered by an engine from
    /// before that names no entry: what comes of it opens no turn.
    Unsure,
}

impl Whose {
    /// The Person, where they are known.
    pub fn person(self) -> Option<PersonId> {
        match self {
            Whose::Of(person) => person,
            Whose::Unsure => None,
        }
    }
}

/// Keeps whose `item` is, which `thread` sends the Task `to` now: whose turn
/// its entry is in, or, with none at work, whom its Agent works for; no one's
/// where they are not known here. Kept once: it answers whose it is kept as.
/// Nothing is kept of a Task that went meanwhile, whose rows went along: one
/// left behind would keep it from coming back.
pub fn keep(
    sql: &Connection,
    thread: ThreadId,
    item: ItemId,
    to: ThreadId,
) -> Result<Option<PersonId>, Error> {
    if let Some(kept) = kept(sql, thread, item, to)? {
        return Ok(kept);
    }
    if store::agent_of(sql, thread)?.is_none() {
        return Ok(None);
    }
    let person = match by_entry(sql, thread, item, to)? {
        Some(whose) => whose,
        None => starters::works_now(sql, thread)?,
    };
    sql.execute(
        "INSERT OR REPLACE INTO agents_asked (item, thread, asked, person)
         VALUES (?1, ?2, ?3, ?4)",
        params![item, thread, to, person],
    )?;
    Ok(person)
}

/// Whose what `thread` sent the Task `to` of another Project is, by the
/// `item` that went with it: as it was kept, or by its entry's turn; with
/// neither, theirs whom the Agent works for, where no one else had a turn
/// in the Task.
pub fn whose(
    sql: &Connection,
    (thread, item): (ThreadId, Option<ItemId>),
    to: ThreadId,
) -> Result<Whose, Error> {
    if let Some(item) = item {
        let known = match kept(sql, thread, item, to)? {
            None => by_entry(sql, thread, item, to)?,
            kept => kept,
        };
        if let Some(person) = known {
            return Ok(Whose::Of(person));
        }
    }
    Ok(match starters::worked_for(sql, thread)?.len() {
        0 | 1 => Whose::Of(starters::works_now(sql, thread)?),
        _ => Whose::Unsure,
    })
}

/// Whose `item`, which `thread` sent `to`, was kept as; none where it was not.
fn kept(
    sql: &Connection,
    thread: ThreadId,
    item: ItemId,
    to: ThreadId,
) -> Result<Option<Option<PersonId>>, Error> {
    let kept = sql.query_row(
        "SELECT person FROM agents_asked WHERE item = ?1 AND thread = ?2 AND asked = ?3",
        params![item, thread, to],
        |row| row.get(0),
    );
    Ok(kept.optional()?)
}

/// Ends all `person` had sent another Project, as they were removed, wherever
/// its Task goes: in each Task that is marked for them (`store::keep_before`).
pub fn end(sql: &Connection, person: PersonId) -> Result<(), Error> {
    sql.execute(
        "UPDATE agents_asked AS its SET over = 1 WHERE person = ?1 AND NOT over AND EXISTS
             (SELECT 1 FROM agents_before WHERE thread = its.thread AND person = ?1)",
        params![person],
    )?;
    Ok(())
}

/// Whether `item`, which `thread` sent another Project, ended so ([`end`]), here
/// or where `thread` was then: nothing did that is the owner's, by a name of
/// theirs that was a member's too. None where it was not kept.
pub fn is_over(
    sql: &Connection,
    thread: ThreadId,
    item: Option<ItemId>,
) -> Result<Option<bool>, Error> {
    let over = sql.query_row(
        "SELECT over AND NOT EXISTS
             (SELECT 1 FROM agents_owner_names WHERE person = its.person)
         FROM agents_asked AS its WHERE item = ?1 AND thread = ?2",
        params![item, thread],
        |row| row.get(0),
    );
    Ok(over.optional()?)
}

/// Whose the answer of `answerer`, a Task of another Project, is in
/// `thread`, which asked it ([`whose`]).
pub fn asked_for(sql: &Connection, thread: ThreadId, answerer: &Asker) -> Result<Whose, Error> {
    whose(sql, (thread, answerer.sent), answerer.place.thread)
}

/// Theirs in whose turn the entry `item` is, no one's where that is not known
/// here; none where it does not show what `thread` sent `to`.
fn by_entry(
    sql: &Connection,
    thread: ThreadId,
    item: ItemId,
    to: ThreadId,
) -> Result<Option<Option<PersonId>>, Error> {
    let turn = match store::item(sql, item)? {
        Some((
            of,
            Item {
                turn: Some(turn),
                body: Body::Sent { sent },
                ..
            },
        )) if of == thread && sent.to.thread == to => store::turn(sql, turn)?,
        _ => None,
    };
    turn.map(|turn| starters::whose_turn(sql, &turn))
        .transpose()
}

/// Tells `thread`'s Agent `says`, Banda's word of a message that is
/// `whose`: in a turn of theirs, or, where that is not sure, before the next
/// message it gets, its Task out of Archive as a turn would bring it.
pub fn tell(tx: &mut Tx<'_>, thread: ThreadId, whose: Whose, says: &str) -> Result<(), Error> {
    match whose {
        Whose::Of(person) => waits::tell(tx, (thread, person), says),
        Whose::Unsure => {
            let Some(agent) = store::agent_of(tx.sql(), thread)? else {
                return Ok(());
            };
            let agent = Participant::Agent(agent);
            writer::touched_by_line(tx, agent, thread)?;
            waits::note(tx, agent, thread, says)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::{SentBody, SentState, SentTo};
    use super::*;
    use crate::model::{Opener, TurnId};
    use crate::moving::rows::ThreadRows;
    use crate::starters::tests::{migrated, task};
    use banda_kernel::AgentId;

    /// A turn of `thread` that is `person`'s.
    fn turn_of(sql: &Connection, thread: ThreadId, person: Option<PersonId>) -> TurnId {
        let agent = store::agent_of(sql, thread).unwrap().unwrap();
        let turn = store::Turn {
            person,
            ..store::Turn::queued(thread, agent, ItemId::new(), Opener::Told)
        };
        let by = Participant::Agent(agent);
        store::insert_turn(sql, &turn, by, 0, &Default::default()).unwrap();
        turn.id
    }

    /// It is theirs as it was kept, though its entry went, as by a rewind;
    /// by its entry's turn where nothing was kept; and by neither where it
    /// names another Task than the message went to.
    #[test]
    fn whose_a_message_is_goes_by_what_was_kept_then_by_its_entry() {
        let sql = migrated();
        let (owner, ann, agent) = (PersonId::new(), PersonId::new(), AgentId::new());
        let thread = task(&sql, Participant::Person(owner), agent);
        let (to, entry) = (ThreadId::new(), ItemId::new());
        let hers = turn_of(&sql, thread, Some(ann));
        turn_of(&sql, thread, Some(owner));
        let item = Item {
            id: entry,
            turn: Some(hers),
            author: Participant::Agent(agent),
            at: 0,
            body: Body::Sent {
                sent: SentBody {
                    to: SentTo::of(to, String::new()),
                    text: String::new(),
                    tells: false,
                    state: SentState::Delivered,
                    why: None,
                },
            },
        };
        store::insert_item(&sql, thread, &item, None).unwrap();
        let of = |entry, to| whose(&sql, (thread, Some(entry)), to).unwrap();
        assert_eq!(of(entry, to), Whose::Of(Some(ann)));
        assert_eq!(of(entry, ThreadId::new()), Whose::Unsure);

        keep(&sql, thread, entry, to).unwrap();
        // It is over as she is removed, but in a Task that just came.
        for (arrived, over) in [(&[thread][..], false), (&[], true)] {
            store::keep_before(&sql, ann, arrived).unwrap();
            end(&sql, ann).unwrap();
            assert_eq!(is_over(&sql, thread, Some(entry)).unwrap(), Some(over));
        }
        // Nor is it once her ID is known to be the owner's.
        let name = "INSERT INTO agents_owner_names (person, owner) VALUES (?1, ?2)";
        sql.execute(name, params![ann, owner]).unwrap();
        assert_eq!(is_over(&sql, thread, Some(entry)).unwrap(), Some(false));
        sql.execute("DELETE FROM agents_owner_names", []).unwrap();
        sql.execute("DELETE FROM agents_items", []).unwrap();
        assert_eq!(of(entry, to), Whose::Of(Some(ann)));
        assert_eq!(of(entry, ThreadId::new()), Whose::Unsure);
        assert_eq!(of(ItemId::new(), to), Whose::Unsure);

        // It goes where its Task does: on another machine it is theirs who
        // brought it.
        let (there, bob) = (migrated(), PersonId::new());
        let rows = ThreadRows::read(&sql, thread).unwrap().unwrap();
        let rows = rows.persons_as(Participant::Person(bob)).unwrap();
        rows.insert(&there).unwrap();
        let moved = whose(&there, (thread, Some(entry)), to).unwrap();
        assert_eq!(moved, Whose::Of(Some(bob)));
        assert_eq!(is_over(&there, thread, Some(entry)).unwrap(), Some(true));

        // One sent for no one known here stays so, whoever writes there since.
        let (gone, sent) = (Participant::Agent(AgentId::new()), ItemId::new());
        let theirs = task(&sql, gone, AgentId::new());
        keep(&sql, theirs, sent, to).unwrap();
        turn_of(&sql, theirs, Some(ann));
        let of = whose(&sql, (theirs, Some(sent)), to).unwrap();
        assert_eq!(of, Whose::Of(None));
        // Nor is one with nothing kept hers, where a turn was no one's known.
        turn_of(&sql, theirs, None);
        let of = whose(&sql, (theirs, None), to).unwrap();
        assert_eq!(of, Whose::Unsure);

        // Where one Person alone had turns, it is theirs.
        let own = task(&sql, Participant::Person(owner), AgentId::new());
        let of = whose(&sql, (own, None), to).unwrap();
        assert_eq!(of, Whose::Of(Some(owner)));
    }

    /// Another's Agent whose words went from a Task, as by a rewind, was at
    /// work there for them; the owner's own was for the owner.
    #[test]
    fn a_rewound_word_of_anothers_agent_leaves_whose_it_was_unsure() {
        let sql = migrated();
        let [owner, ann] = [(); 2].map(|()| PersonId::new());
        let [agent, own, hers] = [(); 3].map(|()| AgentId::new());
        let thread = task(&sql, Participant::Person(owner), agent);
        task(&sql, Participant::Person(owner), own);
        task(&sql, Participant::Person(ann), hers);
        let of = || whose(&sql, (thread, None), ThreadId::new()).unwrap();
        assert_eq!(of(), Whose::Of(Some(owner)));
        for (agent, whose) in [(own, Whose::Of(Some(owner))), (hers, Whose::Unsure)] {
            starters::wrote::heard(&sql, thread, Participant::Agent(agent)).unwrap();
            assert_eq!(of(), whose);
        }
        // As it goes, it is whose the Agent works for, and stays so.
        let (sent, to) = (ItemId::new(), ThreadId::new());
        assert_eq!(keep(&sql, thread, sent, to).unwrap(), Some(owner));
        turn_of(&sql, thread, Some(ann));
        assert_eq!(keep(&sql, thread, sent, to).unwrap(), Some(owner));
        // Hers is the one turn there, of a Task that is the owner's.
        let theirs = task(&sql, Participant::Person(owner), AgentId::new());
        turn_of(&sql, theirs, Some(ann));
        let of = whose(&sql, (theirs, None), to).unwrap();
        assert_eq!(of, Whose::Unsure);
        // Nothing of one that went, so it may come back.
        let away = ThreadId::new();
        assert_eq!(keep(&sql, away, sent, to).unwrap(), None);
        assert_eq!(kept(&sql, away, sent, to).unwrap(), None);
    }
}
