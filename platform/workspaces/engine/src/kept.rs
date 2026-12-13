//! An arrangement as this module keeps it, read as it keeps it now: each
//! Pane's args as its kind reads them, and none an Agent may not give.
//! And what a device's row keeps beside its arrangement: the workspaces
//! set aside, and the last Arrange by Project.

use super::{Whose, unasked};
use banda_kernel::{Error, Tx};
use banda_tiling::model::{self, Arrangement};
use rusqlite::OptionalExtension;
use serde::Serialize;

/// An arrangement as this module keeps it, each Pane's args as its kind
/// reads them now, and none an Agent may not give.
pub(crate) fn parsed(text: &str) -> Result<Arrangement, Error> {
    read(serde_json::from_str(text)?)
}

/// An arrangement as kept, read as this module keeps it now.
pub(crate) fn read(mut kept: serde_json::Value) -> Result<Arrangement, Error> {
    unowned(&mut kept);
    let mut list: Arrangement = serde_json::from_value(kept)?;
    upgraded(&mut list);
    Ok(list)
}

/// Reads a Project's own Group, kept before ADR 0134, as columns in no
/// Group, in their order (decision 3). A grace: it goes once every kept
/// arrangement has been written again.
fn unowned(kept: &mut serde_json::Value) {
    for workspace in kept.as_array_mut().into_iter().flatten() {
        let Some(own) = workspace.as_object_mut().and_then(|w| w.remove("own")) else {
            continue;
        };
        for column in workspace["columns"].as_array_mut().into_iter().flatten() {
            if column.get("group") == Some(&own) {
                column.as_object_mut().map(|c| c.remove("group"));
            }
        }
    }
}

/// Reads each Pane's args of `list` as its kind reads them now, and drops
/// any an Agent may not give.
fn upgraded(list: &mut Arrangement) {
    for pane in model::panes_mut(list) {
        pane.shows.upgrade();
        unasked(pane);
    }
}

/// The last Arrange by Project, while Undo may put it back: the
/// arrangement before it, and after it (ADR 0102, decision 9).
#[derive(Serialize)]
pub(crate) struct LastArrange {
    pub(crate) before: Arrangement,
    pub(crate) after: Arrangement,
}

/// The last Arrange by Project, if there is one to undo.
pub(crate) fn load_arranged(
    sql: &rusqlite::Connection,
    whose: Whose,
) -> Result<Option<LastArrange>, Error> {
    let Some(text) = kept_in(sql, whose, "arranged")? else {
        return Ok(None);
    };
    let mut kept: serde_json::Value = serde_json::from_str(&text)?;
    Ok(Some(LastArrange {
        before: read(kept["before"].take())?,
        after: read(kept["after"].take())?,
    }))
}

/// Keeps `last` as the last Arrange by Project; none, when there is none
/// to undo.
pub(crate) fn keep_arranged(
    tx: &Tx<'_>,
    whose: Whose,
    last: Option<&LastArrange>,
) -> Result<(), Error> {
    let kept = last.map(serde_json::to_string).transpose()?;
    tx.sql().execute(
        "UPDATE workspaces_arrangements SET arranged = ?2 WHERE device = ?1",
        [Some(whose.row()), kept],
    )?;
    Ok(())
}

/// The workspaces set aside; none when there are none.
pub(crate) fn load_aside(sql: &rusqlite::Connection, whose: Whose) -> Result<Arrangement, Error> {
    let text = kept_in(sql, whose, "aside")?;
    Ok(text.as_deref().map(parsed).transpose()?.unwrap_or_default())
}

/// Keeps `aside` as the workspaces set aside; none, when it is empty.
pub(crate) fn keep_aside(
    tx: &Tx<'_>,
    whose: Whose,
    aside: &[model::Workspace],
) -> Result<(), Error> {
    let kept = (!aside.is_empty())
        .then(|| serde_json::to_string(aside))
        .transpose()?;
    tx.sql().execute(
        "UPDATE workspaces_arrangements SET aside = ?2 WHERE device = ?1",
        [Some(whose.row()), kept],
    )?;
    Ok(())
}

/// What `whose` row keeps beside its arrangement in `column`, `aside` or
/// `arranged`; none for a device with no row yet.
fn kept_in(
    sql: &rusqlite::Connection,
    whose: Whose,
    column: &str,
) -> Result<Option<String>, Error> {
    let kept: Option<Option<String>> = (sql)
        .query_row(
            &format!("SELECT {column} FROM workspaces_arrangements WHERE device = ?1"),
            [whose.row()],
            |row| row.get(0),
        )
        .optional()?;
    Ok(kept.flatten())
}
