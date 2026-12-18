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
//! It says too each tab the Person lent from their window on which an
//! Agent's Task asks them for a site (#3027), as `place: window` with
//! that Question: the tab's pill shows it, as a machine's tab's does, and
//! an answer there or in the Task closes both.
//!
//! Following starts no driver, takes no picture and lays no page out. It
//! ends when its stream is dropped.

use crate::asks::Asks;
use crate::machine::Tabs;
use crate::{Driving, SeenTab, TabPlace};
use banda_kernel::{Call, ProjectId, Stream};
use serde_json::Value;
use std::path::PathBuf;
use std::sync::Arc;
use tokio::sync::mpsc;

/// The tabs the Person lent from their window in `project` on which an
/// Agent's Task asks them for a site (#3027): each with that Agent, the
/// site and the Question, for its pill to show as a machine's tab's.
fn lent_asking(asks: &Asks, project: ProjectId) -> Vec<SeenTab> {
    let asking = asks.lent_asking(project).into_iter();
    asking
        .map(|(id, agent, site, question)| SeenTab {
            id,
            url: String::new(),
            title: String::new(),
            driven: false,
            lent: true,
            place: TabPlace::Window,
            driving: Some(Driving {
                agent: agent.to_string(),
                step: String::new(),
                at: None,
            }),
            here: false,
            icon: None,
            asks: Some(site),
            question: Some(question),
            stopped: None,
            handed: None,
        })
        .collect()
}

/// The machine's tabs of `call`'s Project as they change, for the
/// Person's Pane.
pub(crate) fn start(call: Call, profile: PathBuf, tabs: Arc<Tabs>, asks: Arc<Asks>) -> Stream {
    let (hears, stream) = mpsc::channel(1);
    tokio::spawn(follow(call, profile, tabs, asks, hears));
    stream
}

/// Says the machine's tabs of `call`'s Project, whose profile is in `profile`,
/// to `hears` as they change, until it goes.
async fn follow(
    call: Call,
    profile: PathBuf,
    tabs: Arc<Tabs>,
    asks: Arc<Asks>,
    hears: mpsc::Sender<Value>,
) {
    let project = call.project().id();
    let (mut listed, mut asked) = (tabs.lists(), asks.changes());
    let mut said = None::<Vec<SeenTab>>;
    loop {
        // Heard as of before the read, so that no change is missed.
        listed.borrow_and_update();
        asked.borrow_and_update();
        let read = tokio::select! {
            read = tabs.list(&profile, Some(&asks)) => read,
            () = hears.closed() => return,
        };
        // A list the driver did not give leaves the last one standing,
        // and the first one empty: its end, or its next change, has it
        // read again.
        let mut now = read.unwrap_or_else(|refused| {
            tracing::warn!(%refused, "the browser's driver did not list its tabs to follow");
            said.clone().unwrap_or_default()
        });
        // The last list said, standing in for one not read, has the lent
        // tabs too: they are said anew.
        now.retain(|tab| tab.place == TabPlace::Machine);
        let mut now = crate::readers::shown(&call, now).await;
        now.extend(lent_asking(&asks, project));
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
