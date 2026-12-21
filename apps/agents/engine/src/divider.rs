//! The Thread's divider (ADR 0078, #3529): one thin line before a turn's
//! reply that says what changed of who runs it since the turn before, and
//! only that: its account, its model, its machine, its mode, its session.
//! The engine keeps what each turn ran with, [`Ran`], and says the next
//! against it; a compaction says itself where it starts.

use crate::model::{
    Body, Changed, Fact, Item, ItemId, Mode, Moved, SessionWent, ThreadId, TurnId, Was,
};
use crate::{emit, store};
use banda_kernel::{Error, Participant, Tx};
use rusqlite::{Connection, OptionalExtension as _};
use serde::{Deserialize, Serialize};

/// What a Thread's turn ran with, which the divider of the next says what
/// changed against (#3529): all none before its first turn.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ran {
    /// Its model, by name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mode: Option<crate::model::Mode>,
    /// The machine, by its name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub machine: Option<String>,
    /// Its session since started afresh, which the next divider says.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub afresh: bool,
    /// How the last session it no longer has went, where one was lost or
    /// cleared: its turns then are `forgotten` ([`store::forget_turns`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gone: Option<Forgot>,
}

impl Ran {
    /// What a turn runs with: its model by name, its mode in effect, and
    /// the name of its machine.
    pub fn of(model: Option<String>, mode: Option<Mode>, machine: Option<String>) -> Ran {
        Ran {
            model,
            mode,
            machine,
            ..Ran::default()
        }
    }
}

/// What the Thread's last turn ran with.
fn ran(sql: &Connection, thread: ThreadId) -> Result<Ran, Error> {
    store::thread_json(sql, thread, "ran")
}

fn set_ran(sql: &Connection, thread: ThreadId, ran: &Ran) -> Result<(), Error> {
    store::set_thread_json(sql, thread, "ran", ran)
}

/// Writes the divider a turn starts with: `divider`, the account it moved
/// to if it moved, with what else changed against its turn before, now
/// that it runs as `runs`; where nothing did, none. `missing` is the model
/// its Person chose and its Harness offers not here, beside the one it
/// runs instead.
pub fn at_start(
    tx: &mut Tx<'_>,
    agent: Participant,
    thread: ThreadId,
    turn: TurnId,
    runs: Ran,
    missing: Option<String>,
    divider: Option<(String, String, Moved)>,
) -> Result<(), Error> {
    let before = ran(tx.sql(), thread)?;
    let mut changed = changed(&before, &runs);
    changed.missing = missing;
    changed.session = before.afresh.then_some(SessionWent::Afresh);
    if changed.missing.is_some() && changed.model.is_none() {
        // What the session says runs now, not what ran the turn before.
        changed.instead = runs.model.clone();
    }
    // What a turn does not name, it keeps from the turn before.
    let runs = Ran {
        model: runs.model.or_else(|| before.model.clone()),
        mode: runs.mode.or(before.mode),
        machine: runs.machine.or_else(|| before.machine.clone()),
        afresh: false,
        gone: before.gone,
    };
    if before != runs {
        set_ran(tx.sql(), thread, &runs)?;
    }
    if divider.is_none() && changed.is_empty() {
        return Ok(());
    }
    let divider = match divider {
        Some(divider) => divider,
        None => staying(tx.sql(), thread)?,
    };
    moved(tx, agent, thread, turn, divider, changed)
}

/// Keeps for `thread`, a new fork, how the last session its source no
/// longer has went.
pub fn forked(sql: &Connection, thread: ThreadId) -> Result<(), Error> {
    let gone = match store::forked_from(sql, thread)? {
        Some(source) => ran(sql, source)?.gone,
        None => None,
    };
    if gone.is_none() {
        return Ok(());
    }
    let ran = Ran {
        gone,
        ..ran(sql, thread)?
    };
    set_ran(sql, thread, &ran)
}

/// Keeps what `thread`'s new session, opened for `turn` with nothing of
/// what was said, does not hold: every turn before this one where its
/// Harness `lost` the one it had, else what it did not hold already, as
/// after a clear, or back at the first message since. Its Agent is told
/// as its next message is made ([`forgot`]); and of one lost a turn's
/// divider says it, this one's or, should it fail, a later one's.
pub fn opened(sql: &Connection, thread: ThreadId, turn: TurnId, lost: bool) -> Result<(), Error> {
    let ran = ran(sql, thread)?;
    if lost {
        store::forget_turns(sql, thread, Some(turn))?;
    }
    let gone = match (lost, ran.gone) {
        (false, None) => return Ok(()),
        (false, Some(gone)) => gone,
        (true, None | Some(Forgot::Afresh)) => Forgot::Afresh,
        (true, Some(_)) => Forgot::AfreshSinceCleared,
    };
    set_forgot(sql, thread, gone)?;
    let ran = Ran {
        afresh: gone != Forgot::Cleared,
        gone: Some(gone),
        ..ran
    };
    set_ran(sql, thread, &ran)
}

/// Lets `thread`, gone back in, forget how a session it no longer has went
/// where it is back at its first message (#5034): the session that message
/// opens holds all there is, so its Agent is told nothing of one cleared
/// or lost, and its divider says nothing of one started afresh.
pub fn rewound(sql: &Connection, thread: ThreadId) -> Result<(), Error> {
    let turns = store::turns(sql, thread)?;
    if !turns.iter().all(|one| one.state.withdrawn()) {
        return Ok(());
    }
    forgot(sql, thread)?;
    let ran = ran(sql, thread)?;
    if ran.gone.is_none() && !ran.afresh {
        return Ok(());
    }
    let ran = Ran {
        afresh: false,
        gone: None,
        ..ran
    };
    set_ran(sql, thread, &ran)
}

/// Writes the divider of `turn`, which cleared its Thread's conversation
/// (`clearing.rs`): the session its next message opens holds none of the
/// turns to this one, and its Agent is told only what the Task owes.
/// `moved_from` is the account it moved from, if this is its first turn
/// here.
pub fn cleared(
    tx: &mut Tx<'_>,
    agent: Participant,
    thread: ThreadId,
    turn: TurnId,
    moved_from: Option<String>,
) -> Result<(), Error> {
    store::forget_turns(tx.sql(), thread, None)?;
    let ran = Ran {
        afresh: false,
        gone: Some(Forgot::Cleared),
        ..ran(tx.sql(), thread)?
    };
    set_ran(tx.sql(), thread, &ran)?;
    // What it was to be told of the session before goes with that one.
    forgot(tx.sql(), thread)?;
    let changed = Changed {
        session: Some(SessionWent::Afresh),
        cleared: true,
        ..Changed::default()
    };
    let (from, to, how) = staying(tx.sql(), thread)?;
    let divider = match moved_from.filter(|was| *was != to) {
        // A session of its own there, which is handed nothing.
        Some(was) => {
            let handed = Default::default();
            (was, to, Moved::Handoff { handed })
        }
        None => (from, to, how),
    };
    moved(tx, agent, thread, turn, divider, changed)
}

/// Writes the divider where its Harness compacts the Thread's session:
/// what was said above it, the Agent has only in summary.
pub fn compacted(
    tx: &mut Tx<'_>,
    agent: Participant,
    thread: ThreadId,
    turn: TurnId,
) -> Result<(), Error> {
    let changed = Changed {
        session: Some(SessionWent::Compacted),
        ..Changed::default()
    };
    let divider = staying(tx.sql(), thread)?;
    set_forgot(tx.sql(), thread, Forgot::Summarised)?;
    moved(tx, agent, thread, turn, divider, changed)
}

/// What a Thread's Agent lost of its conversation since it was last told
/// (#4233, #4236): kept as a number, the more it lost the higher.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Forgot {
    /// Its Harness compacted the session: the Agent has it in summary.
    Summarised = 1,
    /// Its Harness could not pick the session up: the Agent has none of it.
    Afresh = 2,
    /// Its Person cleared it: the Agent has none of it, and is not told
    /// where to read it.
    Cleared = 3,
    /// Its Harness could not pick up the session that was new since then.
    AfreshSinceCleared = 4,
}

impl Forgot {
    /// What the Agent of `thread` is told before its next message, with
    /// `owed`, what its Task still owes ([`crate::waits::owed`]): after a
    /// summary only that, and nothing where it owes nothing; after a
    /// session lost, always, and where it reads what was said.
    pub fn said(self, thread: ThreadId, owed: Option<String>) -> Option<String> {
        match self {
            Forgot::Summarised => {
                owed.map(|owed| format!("Your conversation was summarised. {owed}"))
            }
            Forgot::Cleared => {
                owed.map(|owed| format!("Your Person cleared this conversation. {owed}"))
            }
            Forgot::Afresh | Forgot::AfreshSinceCleared => {
                let read = crate::handoff::read_with(thread);
                let mut afresh =
                    format!("Your session started afresh: what was said before, read with {read}");
                if self == Forgot::AfreshSinceCleared {
                    afresh += " Your Person cleared this conversation with `/clear`: read \
                               nothing from before the last one.";
                }
                Some(match owed {
                    Some(owed) => format!("{afresh} {owed}"),
                    None => afresh,
                })
            }
        }
    }
}

/// What `thread`'s Agent lost since this was last asked, as a message it
/// reads is made, so it is told once (#4233). A message that runs as a
/// command asks nothing, so the next that does not is told.
pub fn forgot(sql: &Connection, thread: ThreadId) -> Result<Option<Forgot>, Error> {
    let kept = "SELECT forgot FROM agents_threads WHERE id = ?1";
    let kept: Option<i64> = (sql.prepare_cached(kept)?)
        .query_row(rusqlite::params![thread], |row| row.get(0))
        .optional()?
        .flatten();
    let Some(kept) = kept else {
        return Ok(None);
    };
    let taken = "UPDATE agents_threads SET forgot = NULL WHERE id = ?1";
    sql.prepare_cached(taken)?
        .execute(rusqlite::params![thread])?;
    let mut all = [Forgot::Afresh, Forgot::Cleared, Forgot::AfreshSinceCleared].into_iter();
    let what = all.find(|what| *what as i64 == kept);
    Ok(Some(what.unwrap_or(Forgot::Summarised)))
}

/// Keeps that `thread`'s Agent lost `what`, for [`forgot`]: a loss kept
/// already that is greater stays.
fn set_forgot(sql: &Connection, thread: ThreadId, what: Forgot) -> Result<(), Error> {
    let set = "UPDATE agents_threads SET forgot = max(coalesce(forgot, 0), ?2) WHERE id = ?1";
    sql.execute(set, rusqlite::params![thread, what as i64])?;
    Ok(())
}

/// A divider's account where it stays on its own.
fn staying(sql: &Connection, thread: ThreadId) -> Result<(String, String, Moved), Error> {
    let on = (store::thread(sql, thread)?).map_or_else(String::new, |t| t.harness);
    Ok((on.clone(), on, Moved::Same))
}

/// What changed of who runs a Thread from `before` to `now`: only what
/// both name, so a turn before any was kept, or on no named machine, says
/// nothing of it.
fn changed(before: &Ran, now: &Ran) -> Changed {
    fn was(before: &Option<String>, now: &Option<String>) -> Option<Was> {
        match (before, now) {
            (Some(from), Some(to)) if from != to => Some(Was {
                from: from.clone(),
                to: to.clone(),
            }),
            _ => None,
        }
    }
    Changed {
        model: was(&before.model, &now.model),
        machine: was(&before.machine, &now.machine),
        mode: now
            .mode
            .filter(|_| before.mode.is_some() && before.mode != now.mode),
        ..Changed::default()
    }
}

/// Writes the Thread's divider before `turn`'s replies, as it moved from
/// the Harness entry `from` to `to` (ADR 0078).
pub fn moved(
    tx: &mut Tx<'_>,
    agent: Participant,
    thread: ThreadId,
    turn: TurnId,
    (from, to, how): (String, String, Moved),
    changed: Changed,
) -> Result<(), Error> {
    let item = Item {
        id: ItemId::new(),
        turn: Some(turn),
        author: agent,
        at: tx.now(),
        body: Body::Moved {
            from: from.clone(),
            to: to.clone(),
            how: how.clone(),
            changed: Box::new(changed.clone()),
        },
    };
    store::put(tx.sql(), thread, &item, None, None)?;
    let fact = Fact::ThreadMoved {
        item: item.id,
        turn,
        from,
        to,
        how,
        changed,
    };
    emit(tx, agent, thread, &fact)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Mode;

    fn ran(model: Option<&str>, mode: Option<Mode>, machine: Option<&str>) -> Ran {
        Ran {
            model: model.map(str::to_owned),
            mode,
            machine: machine.map(str::to_owned),
            ..Ran::default()
        }
    }

    #[test]
    fn a_divider_says_only_what_both_turns_name_and_differ_in() {
        let before = ran(Some("Opus 5.5"), Some(Mode::Supervised), Some("arc"));
        assert!(changed(&before, &before).is_empty(), "nothing changed");
        let now = ran(Some("Fable 5.2"), Some(Mode::FullAccess), Some("devbox"));
        let said = changed(&before, &now);
        let was = |from: &str, to: &str| {
            Some(Was {
                from: from.to_owned(),
                to: to.to_owned(),
            })
        };
        assert_eq!(said.model, was("Opus 5.5", "Fable 5.2"));
        assert_eq!(said.machine, was("arc", "devbox"));
        assert_eq!(said.mode, Some(Mode::FullAccess));
        // A machine of no name, a model none said: no change of them.
        let unnamed = ran(None, None, None);
        assert!(changed(&unnamed, &now).is_empty());
        assert!(changed(&now, &unnamed).is_empty());
    }

    // A session lost loses more than a summary: what is kept is the
    // greater, whichever came first, and it is taken once (#4236).
    #[test]
    fn a_session_lost_outweighs_a_summary_and_is_told_once() {
        use crate::model::{Settings, TaskKind, ThreadSummary};
        use banda_kernel::AgentId;
        let sql = Connection::open_in_memory().unwrap();
        for migration in store::MIGRATIONS {
            sql.execute_batch(migration).unwrap();
        }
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
        let started = Participant::Person(banda_kernel::PersonId::new());
        store::insert_thread(
            &sql,
            &summary,
            AgentId::new(),
            started,
            &Settings::default(),
        )
        .unwrap();
        let thread = summary.id;
        assert_eq!(forgot(&sql, thread).unwrap(), None);
        for order in [
            [Forgot::Summarised, Forgot::Afresh],
            [Forgot::Afresh, Forgot::Summarised],
        ] {
            for what in order {
                set_forgot(&sql, thread, what).unwrap();
            }
            assert_eq!(forgot(&sql, thread).unwrap(), Some(Forgot::Afresh));
            assert_eq!(forgot(&sql, thread).unwrap(), None, "once");
        }
        set_forgot(&sql, thread, Forgot::Summarised).unwrap();
        assert_eq!(forgot(&sql, thread).unwrap(), Some(Forgot::Summarised));

        // Cleared by its Person, neither is said, whatever came before.
        set_forgot(&sql, thread, Forgot::Afresh).unwrap();
        set_forgot(&sql, thread, Forgot::Cleared).unwrap();
        assert_eq!(forgot(&sql, thread).unwrap(), Some(Forgot::Cleared));

        // A summary says only what is owed; a session lost says itself.
        let owed = || Some("What your Task still owes, as Banda keeps it. X.".to_owned());
        assert_eq!(Forgot::Summarised.said(thread, None), None);
        assert_eq!(Forgot::Cleared.said(thread, None), None);
        let said = Forgot::Cleared.said(thread, owed()).unwrap();
        assert!(said.starts_with("Your Person cleared this conversation. What your Task"));
        let said = Forgot::Summarised.said(thread, owed()).unwrap();
        assert!(said.starts_with("Your conversation was summarised. What your Task"));
        let said = Forgot::Afresh.said(thread, None).unwrap();
        assert!(said.starts_with("Your session started afresh: "), "{said}");
        assert!(
            said.contains(&format!("`read` tool, task {thread}.")),
            "{said}"
        );
        let said = Forgot::Afresh.said(thread, owed()).unwrap();
        assert!(
            said.ends_with("the page before. What your Task still owes, as Banda keeps it. X.")
        );
    }
}
