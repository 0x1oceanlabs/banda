//! An arrangement as this module keeps it, read as it keeps it now: each
//! Pane's args as its kind reads them, and none an Agent may not give.

use super::unasked;
use banda_kernel::Error;
use banda_tiling::model::{self, Arrangement};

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
