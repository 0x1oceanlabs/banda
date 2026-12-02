//! A Person follows their Project's machine tabs (ADR 0132; #2030):
//! `browser.following`, a stream of their list, for a Pane to show each
//! tab with who drives it and who waits there, without watching it. Each
//! event is the whole list, first at once, and then each time it differs
//! from the one said last.
//!
//! The engine reads the list again when something of it may have changed:
//! what it keeps of the tabs itself (`Tabs::lists`), a Question on a site
//! that began to wait or stopped (`Asks::changes`), and what the driver
//! says changed of its own tabs, in a line that says only so
//! (`driver.rs`). Changes that come while it reads make one more read,
//! not one each.
//!
//! Following starts no driver, takes no picture and lays no page out. It
//! ends when its stream is dropped.

use crate::SeenTab;
use crate::asks::Asks;
use crate::machine::Tabs;
use banda_kernel::ProjectId;
use serde_json::Value;
use std::path::PathBuf;
use std::sync::Arc;
use tokio::sync::mpsc;

/// Says the machine's tabs of `project`, whose profile is in `profile`,
/// to `hears` as they change, until it goes.
pub(crate) async fn follow(
    project: ProjectId,
    profile: PathBuf,
    tabs: Arc<Tabs>,
    asks: Arc<Asks>,
    hears: mpsc::Sender<Value>,
) {
    let (mut listed, mut asked) = (tabs.lists(), asks.changes());
    let mut said = None::<Vec<SeenTab>>;
    loop {
        // Heard as of before the read, so that no change is missed.
        listed.borrow_and_update();
        asked.borrow_and_update();
        let read = tokio::select! {
            read = tabs.list(project, &profile, Some(&asks)) => read,
            () = hears.closed() => return,
        };
        // A list the driver did not give leaves the last one standing,
        // and the first one empty: its end, or its next change, has it
        // read again.
        let now = read.unwrap_or_else(|refused| {
            tracing::warn!(%refused, "the browser's driver did not list its tabs to follow");
            said.clone().unwrap_or_default()
        });
        if said.as_ref() != Some(&now) {
            let Ok(list) = serde_json::to_value(&now) else {
                return;
            };
            if hears.send(list).await.is_err() {
                return;
            }
            said = Some(now);
        }
        tokio::select! {
            Ok(()) = listed.changed() => {}
            Ok(()) = asked.changed() => {}
            () = hears.closed() => return,
        }
    }
}
