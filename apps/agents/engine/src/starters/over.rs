//! What of a Person who was removed is over here though they are a member
//! again (#5369), once what waited then has ended (`gone.rs`).

use super::*;
use crate::model::{Opener, TurnId};

/// Whether the message `thread` shows as `entry`, which another Project's Task
/// was sent for `person`, is over: they left, or were removed since
/// ([`asked_before`]), in another Project too, from which `thread` came: that
/// stays, though it be another's by now who brought it.
pub fn sent_before(
    sql: &Connection,
    project: &ModuleProject,
    entry: (ThreadId, Option<ItemId>),
    person: Option<PersonId>,
) -> Result<bool, Error> {
    if person.is_some_and(|person| left(project, person)) {
        return Ok(true);
    }
    match sent::is_over(sql, entry.0, entry.1)? {
        Some(over) => Ok(over && person.is_some()),
        None => asked_before(sql, entry, person),
    }
}

/// Whether the message `thread` shows as `entry` was sent for `person` before
/// they were removed, though they are a member again: no answer to it opens a
/// turn. With none written, as of one sent with no turn at work
/// ([`sent::write`]), or of what its Agent goes on with by itself, whether
/// nothing was asked there for them since.
pub fn asked_before(
    sql: &Connection,
    (thread, entry): (ThreadId, Option<ItemId>),
    person: Option<PersonId>,
) -> Result<bool, Error> {
    let Some(person) = person else {
        return Ok(false);
    };
    // Nearly every one was never removed: no more is read for them.
    if !store::marked(sql, thread, person)? {
        return Ok(false);
    }
    match entry {
        Some(entry) if store::item(sql, entry)?.is_some() => {
            store::wrote_before(sql, entry, person)
        }
        _ => nothing_since(sql, thread, person),
    }
}

/// Whether all `person` has in `thread` is over, new or not: they left, or
/// are a member again and what they had here has not ended yet, but in their
/// own Arc.
pub(super) fn is_all_over(
    sql: &Connection,
    project: &ModuleProject,
    (thread, person): (ThreadId, PersonId),
) -> Result<bool, Error> {
    Ok(left(project, person)
        || (gone::unended(sql, project, person)?.is_some() && arc_of(sql, thread)? != Some(person)))
}

/// Those `turn` is of ([`is_of`]) for whom it is over: all is
/// ([`is_all_over`]), or they were removed since its work was set, and are a
/// member again.
pub(super) fn over_in(
    sql: &Connection,
    project: &ModuleProject,
    turn: &store::Turn,
) -> Result<BTreeSet<PersonId>, Error> {
    let mut over = BTreeSet::new();
    for person in persons_in(sql, turn)? {
        if is_all_over(sql, project, (turn.thread, person))? || set_before(sql, turn, person)? {
            over.insert(person);
        }
    }
    Ok(over)
}

/// Every Person `turn` is of ([`is_of`]).
pub(super) fn persons_in(
    sql: &Connection,
    turn: &store::Turn,
) -> Result<BTreeSet<PersonId>, Error> {
    let persons = std::cell::RefCell::new(BTreeSet::new());
    is_of(sql, turn, |person| {
        persons.borrow_mut().insert(person);
        false
    })?;
    Ok(persons.into_inner())
}

/// Whether the work of `turn`, `person`'s, is from before they were removed,
/// though it was queued since, as all that was then has ended: of a message
/// another turn could not take, where they wrote it before and changed it no
/// more; of what an Agent goes on with by itself, where nothing was asked in
/// its Task for them since; of one a restart cut, where it was queued before
/// and no word of theirs joined it since. News is of a wait, and each from
/// before has ended; an answer to what was asked before is queued as no turn
/// ([`asked_before`]).
fn set_before(sql: &Connection, turn: &store::Turn, person: PersonId) -> Result<bool, Error> {
    let thread = turn.thread;
    if !store::marked(sql, thread, person)? {
        return Ok(false);
    }
    if store::going_on(sql, thread)? == Some(turn.id) {
        return Ok(
            store::began_before(sql, turn.id, person)? && !joined_since(sql, thread, person)?
        );
    }
    match turn.opener {
        Opener::Requeue => store::wrote_before(sql, turn.message, person),
        Opener::ByItself => nothing_since(sql, thread, person),
        _ => Ok(false),
    }
}

/// Whether a message of `person`'s joined a turn of `thread` since: its last
/// turn says whose it is where another changed it, else its author.
fn joined_since(sql: &Connection, thread: ThreadId, person: PersonId) -> Result<bool, Error> {
    store::joined_since(sql, thread, person, |item, author| {
        Ok(match store::person_of_message(sql, item)? {
            Some(whose) => whose == person,
            None => author == Participant::Person(person),
        })
    })
}

/// Whether no turn of `person`'s began in `thread` since what they had here
/// from before a removal ended, and no message of theirs joined one, so
/// nothing was asked or set there for them since, whoever else's ran.
fn nothing_since(sql: &Connection, thread: ThreadId, person: PersonId) -> Result<bool, Error> {
    let theirs = |turn: &store::Turn| Ok(whose_turn(sql, turn)? == Some(person));
    Ok(!store::begun_since(sql, thread, person, theirs)? && !joined_since(sql, thread, person)?)
}

/// Makes the message of `turn`, which waits, new for `author`, who sends it
/// now.
pub fn made_anew(sql: &Connection, author: Participant, turn: &store::Turn) -> Result<(), Error> {
    if let Some(person) = behind(sql, author)? {
        store::keep_anew(sql, turn.message, person)?;
    }
    Ok(())
}

/// [`made_anew`], as `author` changed that message: its words are new for each
/// who changed it before them too, but for the one whose turn it is still.
pub fn rewritten(sql: &Connection, author: Participant, turn: TurnId) -> Result<(), Error> {
    // Read anew: whose it is may have changed with its words.
    let Some(turn) = store::turn(sql, turn)? else {
        return Ok(());
    };
    let whose = whose_turn(sql, &turn)?;
    for person in persons_in(sql, &turn)? {
        if Some(person) != whose {
            store::keep_anew(sql, turn.message, person)?;
        }
    }
    made_anew(sql, author, &turn)
}

/// Whether `turn`, which waits, is of work its Person set before they were
/// removed, and they are a member again: it ends as it would start.
pub fn is_from_before(sql: &Connection, turn: &store::Turn) -> Result<bool, Error> {
    match whose_turn(sql, turn)? {
        Some(person) => set_before(sql, turn, person),
        None => Ok(false),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::TurnState;
    use crate::starters::tests::{message, migrated, task};
    use banda_kernel::AgentId;

    /// What comes of a Task's work after a removal has ended what waited is
    /// from before while nothing ran there since, and a message its turn could
    /// not take while it is as they wrote it then. No time is read, so it is
    /// so by a clock that was set back too, and a rewind makes none older.
    #[test]
    fn what_comes_of_work_from_before_is_known_by_its_place() {
        let sql = migrated();
        let [ann, bob] = [(); 2].map(|()| PersonId::new());
        let (author, agent) = (Participant::Person(ann), AgentId::new());
        let of = task(&sql, author, agent);
        // Each a second before the last.
        let clock = std::cell::Cell::new(9_000);
        let queued = |opener, person| {
            clock.set(clock.get() - 1_000);
            let item = crate::model::Item {
                id: ItemId::new(),
                turn: None,
                author,
                at: clock.get(),
                body: message(vec![]),
            };
            store::insert_item(&sql, of, &item, None).unwrap();
            let turn = store::Turn {
                person: Some(person),
                ..store::Turn::queued(of, agent, item.id, opener)
            };
            store::insert_turn(&sql, &turn, author, clock.get(), &Default::default()).unwrap();
            turn
        };
        let runs = |turn: &store::Turn| {
            store::set_turn(&sql, turn.id, TurnState::Running, None, None, clock.get()).unwrap();
        };
        let over = |turn: &store::Turn| set_before(&sql, turn, ann).unwrap();
        // What its Agent goes on with, and an answer to what no entry shows.
        let goes_on = |person| {
            let over = is_from_before(&sql, &queued(Opener::ByItself, person)).unwrap();
            let asked = asked_before(&sql, (of, None), Some(person)).unwrap();
            assert_eq!(asked, over);
            let unwritten = asked_before(&sql, (of, Some(ItemId::new())), Some(person));
            assert_eq!(unwritten.unwrap(), over);
            !over
        };
        let ran = queued(Opener::Person, ann);
        runs(&ran);
        assert!(goes_on(ann));
        // Another's, that she changed.
        let changed = queued(Opener::Person, bob);
        store::set_body(&sql, changed.message, &message(vec![author])).unwrap();
        store::keep_before(&sql, ann, &[]).unwrap();
        assert!(!goes_on(ann));
        let sent = [Opener::Person, Opener::Retry, Opener::Asked, Opener::Tell];
        // News is of a wait set since, an answer of what was asked since.
        for opener in sent.into_iter().chain([Opener::Told, Opener::Answered]) {
            assert!(!over(&queued(opener, ann)));
        }
        // One put aside waits by its message, as old as that.
        let aside = |message, person| store::Turn {
            message,
            ..queued(Opener::Requeue, person)
        };
        assert!(over(&aside(ran.message, ann)));
        let since = queued(Opener::Person, ann);
        assert!(!over(&aside(since.message, ann)));
        store::set_restarted(&sql, ran.id).unwrap();
        assert!(over(&store::turn(&sql, ran.id).unwrap().unwrap()));
        // Another's turn makes nothing of hers new; hers does.
        store::set_turn(&sql, ran.id, TurnState::Done, None, None, 1).unwrap();
        let his = queued(Opener::Retry, bob);
        runs(&his);
        assert!(!goes_on(ann) && goes_on(bob));
        store::set_turn(&sql, his.id, TurnState::Done, None, None, 1).unwrap();
        // Nor does one of hers that waits; one that joined a turn does.
        let waits = queued(Opener::Person, ann);
        assert!(!goes_on(ann));
        store::set_item_turn(&sql, waits.message, Some(his.id)).unwrap();
        assert!(goes_on(ann));
        // One another changed is theirs.
        store::set_person(&sql, waits.id, Some(bob)).unwrap();
        assert!(!goes_on(ann));
        store::set_person(&sql, waits.id, Some(ann)).unwrap();
        store::set_item_turn(&sql, waits.message, None).unwrap();
        // So is one he changed after her; one of his she changed last is hers.
        rewritten(&sql, Participant::Person(bob), changed.id).unwrap();
        assert!(!store::wrote_before(&sql, changed.message, ann).unwrap());
        for turn in [&changed, &queued(Opener::Person, bob)] {
            store::set_item_turn(&sql, turn.message, Some(his.id)).unwrap();
            store::move_last(&sql, turn.message).unwrap();
            for (by, hers) in [(bob, false), (ann, true), (bob, false)] {
                store::set_person(&sql, turn.id, Some(by)).unwrap();
                assert_eq!(goes_on(ann), hers);
            }
        }
        // What runs since is new, and all that comes of it.
        runs(&since);
        assert!(goes_on(ann));
        // One from before that she changed since is new for her, and its turn.
        assert!(over(&aside(ran.message, ann)));
        store::keep_anew(&sql, ran.message, ann).unwrap();
        assert!(!over(&aside(ran.message, ann)));
        assert!(!store::began_before(&sql, ran.id, ann).unwrap());
        assert!(!over(&store::turn(&sql, ran.id).unwrap().unwrap()));
        // The log rewound to before, its numbers are given again.
        store::rewind(&sql, of, ran.id, 1).unwrap();
        assert!(!store::wrote_before(&sql, queued(Opener::Person, ann).message, ann).unwrap());
    }
}
