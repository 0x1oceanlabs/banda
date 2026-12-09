//! Where each Pane stands in a device's arrangement here, said as shared
//! facts after each change (P1-8 of the refactoring plan): what lets go
//! of what a Pane shows hears them, as the terminal does of its shell.
//! A device removed takes its arrangement, and its Panes leave with it.

use super::{Whose, load, load_aside};
use banda_kernel::{DeviceId, Error, Listener, Participant, Tx};
use banda_tiling::model::{self, Arrangement, PaneId, Shown};
use serde::Serialize;
use std::collections::BTreeMap;

/// A Pane stands in a device's arrangement here, as it is placed or its
/// kind or args change, shown or set aside.
pub const SHOWN: &str = "pane.shown";

/// A Pane no longer stands in a device's arrangement here: it closed, its
/// arrangement was reset, or it went with its device. A move keeps it.
pub const LEFT: &str = "pane.left";

/// What `pane.shown` and `pane.left` say: whose arrangement, which Pane,
/// and what it shows; for `pane.left`, what it showed last.
#[derive(Serialize)]
struct Stood<'a> {
    device: Option<DeviceId>,
    pane: PaneId,
    #[serde(flatten)]
    shows: &'a Shown,
}

/// Every Pane that stands in the list or in the aside, set aside to come
/// back, with what it shows.
fn standing([list, aside]: [&Arrangement; 2]) -> BTreeMap<PaneId, &Shown> {
    // The list's last, so it wins where a Pane is in both.
    (model::panes(aside).chain(model::panes(list)))
        .map(|pane| (pane.id, &pane.shows))
        .collect()
}

/// Says each Pane of `device`'s arrangement, its list and aside, that
/// stands `after` and did not `before`, or shows another thing, and each
/// that stood and stands no more.
pub(crate) fn say(
    tx: &mut Tx<'_>,
    device: Option<DeviceId>,
    author: Participant,
    before: [&Arrangement; 2],
    after: [&Arrangement; 2],
) -> Result<(), Error> {
    let (stood, stands) = (standing(before), standing(after));
    let mut say = |kind: &str, pane: PaneId, shows: &Shown| {
        let said = Stood {
            device,
            pane,
            shows,
        };
        tx.emit(kind, 1, Some(&pane.to_string()), author, &said)
            .map(drop)
    };
    for (pane, shows) in &stands {
        if stood.get(pane) != Some(shows) {
            say(SHOWN, *pane, shows)?;
        }
    }
    for (pane, shows) in &stood {
        if !stands.contains_key(pane) {
            say(LEFT, *pane, shows)?;
        }
    }
    Ok(())
}

/// Lets go of what is kept for each device removed, as the devices say it
/// (ADR 0127, decision 3): its arrangement, with its Undo and what is set
/// aside, and what it placed through. Each once, acked in the change
/// that lets go. This machine's own window's is kept under no device's
/// ID, so it never goes. No page is left to follow a removed device's,
/// but each of its Panes is said to leave (`pane.left`), for whoever
/// keeps what they show, as the terminal does.
pub(crate) async fn forget(mut heard: Listener) {
    loop {
        let removed = match heard.next().await {
            Ok(Some(removed)) => removed,
            Ok(None) => return,
            Err(error) => {
                tracing::warn!(%error, "the workspaces stopped hearing the devices removed");
                return;
            }
        };
        let Some(project) = heard.project() else {
            return;
        };
        let ack = heard.ack(&removed);
        let device =
            (removed.subject.as_deref()).and_then(|device| device.parse::<DeviceId>().ok());
        let by = removed.author;
        let gone = project.write(move |tx| {
            if let Some(device) = device {
                let whose = Whose(Some(device));
                let before = [load(tx.sql(), whose)?, load_aside(tx.sql(), whose)?];
                say(
                    tx,
                    whose.0,
                    by,
                    [&before[0], &before[1]],
                    [&vec![], &vec![]],
                )?;
                let row = whose.row();
                for kept in ["workspaces_arrangements", "workspaces_placed"] {
                    let gone = format!("DELETE FROM {kept} WHERE device = ?1");
                    tx.sql().execute(&gone, [&row])?;
                }
            }
            tx.ack(&ack)
        });
        if let Err(error) = gone.await {
            tracing::warn!(%error, "a removed device's arrangement was not let go");
        }
    }
}
