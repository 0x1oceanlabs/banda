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
use rusqlite::Connection;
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
}

impl Ran {
    /// What a turn runs with: its model by name, its mode in effect, and
    /// the name of its machine.
    pub fn of(model: Option<String>, mode: Option<Mode>, machine: Option<String>) -> Ran {
        let afresh = false;
        Ran {
            model,
            mode,
            machine,
            afresh,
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

/// Keeps that the Thread's session starts afresh, till a turn's divider
/// says it, should the turn that found it fail.
pub fn afresh(sql: &Connection, thread: ThreadId) -> Result<(), Error> {
    let ran = ran(sql, thread)?;
    set_ran(
        sql,
        thread,
        &Ran {
            afresh: true,
            ..ran
        },
    )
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
    set_summarised(tx.sql(), thread)?;
    moved(tx, agent, thread, turn, divider, changed)
}

/// Whether `thread`'s Harness compacted its session since this was last
/// asked, as a message its Agent reads is made, so what it owes is said
/// once a summary (#4233). A message that runs as a command asks nothing,
/// so the next that does not is told.
pub fn summarised(sql: &Connection, thread: ThreadId) -> Result<bool, Error> {
    let mut taken = sql.prepare_cached(
        "UPDATE agents_threads SET summarised = NULL WHERE id = ?1 AND summarised IS NOT NULL",
    )?;
    Ok(taken.execute(rusqlite::params![thread])? > 0)
}

/// Keeps that `thread`'s Harness compacted its session, for [`summarised`].
fn set_summarised(sql: &Connection, thread: ThreadId) -> Result<(), Error> {
    let set = "UPDATE agents_threads SET summarised = 1 WHERE id = ?1";
    sql.execute(set, rusqlite::params![thread])?;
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
            afresh: false,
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
}
