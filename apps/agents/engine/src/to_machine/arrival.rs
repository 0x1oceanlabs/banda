//! Landing checks, handoff/arrival state, and `brought` lookup for a
//! Thread moved from another machine.

use super::{named, no_move, person_only};
use crate::acp::Evidence;
use crate::effects::Arrived;
use crate::handoff;
use crate::model::{Item, Moved, ThreadId};
use crate::moving::came;
use crate::store;
use crate::to_project;
use banda_kernel::{Call, Error, Refusal};
use rusqlite::Connection;
use std::collections::{HashMap, HashSet};
use uuid::Uuid;

pub(super) type Sessions = HashMap<String, HashSet<String>>;

/// A fresh landing needs an empty place for every member. A retry
/// leaves the entire group and all its files alone. Its session choices
/// are the ones made on the first landing, including any failed import.
pub(super) fn previous(
    sql: &Connection,
    id: Uuid,
    members: &[ThreadId],
    copy: Option<&str>,
) -> Result<Option<Sessions>, Error> {
    came::may_land(sql, id)?;
    let task = members[0];
    let sides = &members[1..];
    if store::thread(sql, task)?.is_some() {
        to_project::same_sides(sql, task, sides.iter().copied())?;
        let mut landed = Sessions::new();
        for &member in members {
            if let Some(e) = store::evidence::<Evidence>(sql, member)? {
                landed
                    .entry(e.harness().to_owned())
                    .or_default()
                    .insert(e.session().to_owned());
            }
        }
        return Ok(Some(landed));
    }
    to_project::same_sides(sql, task, std::iter::empty())?;
    for &side in sides {
        if store::thread(sql, side)?.is_some() {
            return Err(Refusal::conflict("A side chat is in this Project already.").into());
        }
    }
    if let Some(name) = copy
        && store::threads_in_copy(sql, name)? > 0
    {
        return Err(Refusal::conflict(
            "Another Task works in that Copy here: the Task that comes gets one of its own.",
        )
        .into());
    }
    Ok(None)
}

/// What a Thread from another machine goes on with here, written with
/// its rows: the account it came from and the one it runs on now, and the
/// Harness whose history it is handed, when its session stayed there.
pub(super) struct Pending {
    pub(super) from: String,
    pub(super) to: String,
    pub(super) hand: Option<String>,
}

/// What `pending` says a Thread's next turn starts with: its
/// history, when it is handed any, and its divider.
pub(super) fn arrival(
    sql: &Connection,
    thread: ThreadId,
    owed: Option<&str>,
    pending: Pending,
) -> Result<Arrived, Error> {
    // A switch before the first prompt changes the selected account,
    // but leaves the handoff addressed to the previous one.
    if pending.hand.is_none()
        && let Some(owed) = owed
    {
        let mut owed: Arrived = serde_json::from_str(owed)?;
        if pending.from == pending.to && owed.divider.1 == pending.to {
            return Ok(owed);
        }
        // A session can travel again before a turn runs. The last reply
        // still belongs to the original account, including when a side
        // chat forks it here. A round trip needs no account divider.
        if !owed.shown && owed.divider.1 == pending.from && owed.divider.2 == Moved::Same {
            owed.divider.1 = pending.to;
            owed.shown = owed.divider.0 == owed.divider.1;
            return Ok(owed);
        }
        if owed.history.is_some() {
            return Ok(Arrived {
                shown: false,
                history: owed.history,
                divider: (pending.from, pending.to, owed.divider.2),
            });
        }
    }
    let items = match pending.hand {
        Some(_) => store::ended_items(sql, thread, None)?,
        None => Vec::new(),
    };
    let between = (pending.from, pending.to);
    Ok(handed(thread, between, pending.hand.as_deref(), &items))
}

/// What `thread`'s next turn starts with as it comes `from` one entry `to`
/// another, or to the same: the history in its `items`, where the one named
/// in `hand` had its session.
pub(crate) fn handed(
    thread: ThreadId,
    (from, to): (String, String),
    hand: Option<&str>,
    items: &[Item],
) -> Arrived {
    let history = hand.and_then(|name| handoff::handoff(thread, name, items));
    let how = match (hand, &history) {
        (None, _) => Moved::Same,
        (Some(_), history) => Moved::Handoff {
            handed: history
                .as_ref()
                .map(|h| h.handed.clone())
                .unwrap_or_default(),
        },
    };
    Arrived {
        shown: false,
        history: history.map(|h| h.text),
        divider: (from, to, how),
    }
}

/// The Thread move `id` brought into this Project, while that is kept
/// ([`came`]).
pub async fn brought(call: &Call, id: &str) -> Result<ThreadId, Refusal> {
    person_only(call)?;
    let id = named(id)?;
    let came = call.project().read(move |sql| came::of(sql, id));
    came.await?.ok_or_else(no_move)
}
