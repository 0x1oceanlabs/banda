//! The line a Task says of its Agent's standing, once it fell (#3374).

use super::*;

/// What a Task says once its standing fell (#3374): why, and what to do.
/// The lines `say` knows as its own.
const FELL: [&str; 4] = [
    "A member wrote in this Task, so its Agent now works with a member's rights. For admin \
     work, start a new Task.",
    "Banda could not tell who wrote in this Task, so its Agent now works with a member's \
     rights. For admin work, start a new Task.",
    "A viewer wrote in this Task, so its Agent now only reads. To change anything, start a \
     new Task.",
    "Someone who is not a member of this machine wrote in this Task, so its Agent can no \
     longer act. To go on, start a new Task.",
];

/// The line a Task says once its standing fell to `role`, or, as
/// `by_unknown`, as one whose Person is not known here wrote (another
/// Project's Agent, a deleted Task's, an author it cannot read). It only
/// falls, so never to an admin's.
pub(super) fn to(role: Option<Role>, by_unknown: bool) -> &'static str {
    match role {
        Some(Role::Admin | Role::Member) if by_unknown => FELL[1],
        Some(Role::Admin | Role::Member) => FELL[0],
        Some(Role::Viewer) => FELL[2],
        None => FELL[3],
    }
}

/// Says `line` in `thread`, for the Person and for its Agent's next
/// prompt, unless the last line said of its standing was this one: each
/// fall is said once, after a restart too, and a fall after a rise again.
pub(super) fn say(tx: &mut Tx<'_>, thread: ThreadId, line: &str) -> Result<(), Error> {
    let Some(agent) = store::agent_of(tx.sql(), thread)? else {
        return Ok(());
    };
    if said_last(tx.sql(), thread)?.as_deref() == Some(line) {
        return Ok(());
    }
    notices::post(tx, Participant::Agent(agent), thread, line)
}

/// The last line `thread` said of its standing, if it said one.
fn said_last(sql: &Connection, thread: ThreadId) -> Result<Option<String>, Error> {
    Ok(sql
        .query_row(
            "SELECT json_extract(body, '$.text') FROM agents_items WHERE thread = ?1 \
             AND json_extract(body, '$.kind') = 'notice' \
             AND json_extract(body, '$.text') IN (SELECT value FROM json_each(?2)) \
             ORDER BY at DESC, id DESC LIMIT 1",
            params![thread, serde_json::to_string(&FELL)?],
            |row| row.get(0),
        )
        .optional()?)
}

#[cfg(test)]
mod tests {
    use super::super::tests::{migrated, task};
    use super::*;

    /// A fall is said again once another was said after it: the last line
    /// of its standing is the one that counts, and no other notice.
    #[test]
    fn the_last_line_of_a_task_s_standing_is_the_one_said_last() {
        let sql = migrated();
        let task = task(&sql, Participant::Person(PersonId::new()), AgentId::new());
        let at = std::cell::Cell::new(0);
        let notice = |text: &str| {
            at.set(at.get() + 1);
            let item = crate::model::Item {
                id: crate::model::ItemId::new(),
                turn: None,
                author: Participant::Agent(AgentId::new()),
                at: at.get(),
                body: crate::model::Body::Notice {
                    text: text.to_owned(),
                    agent: None,
                    task: None,
                },
            };
            store::insert_item(&sql, task, &item, None).unwrap();
        };
        assert_eq!(said_last(&sql, task).unwrap(), None);
        notice(FELL[0]);
        notice("Committed 1 file on main.");
        assert_eq!(said_last(&sql, task).unwrap().as_deref(), Some(FELL[0]));
        notice(FELL[2]);
        assert_eq!(said_last(&sql, task).unwrap().as_deref(), Some(FELL[2]));
        notice(FELL[0]);
        assert_eq!(said_last(&sql, task).unwrap().as_deref(), Some(FELL[0]));
    }
}
