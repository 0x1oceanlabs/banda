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
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Arc;
use tokio::sync::mpsc;
use ts_rs::TS;

/// How the Person follows their machine tabs (#4349).
#[derive(Clone, Debug, Default, PartialEq, Serialize, TS, schemars::JsonSchema)]
#[ts(export, export_to = "browser/")]
pub struct Following {
    /// Each page icon once: a tab whose `icon_key` this stream said
    /// already comes without its `icon`, which the follower keeps by
    /// that key while a tab in the list shows it. Without it, every
    /// list carries every icon, as a window older than this one reads
    /// them.
    #[serde(default)]
    #[ts(as = "Option<bool>", optional)]
    pub once: bool,
}

/// `null` reads as `{}`, as the CLI sends it, and as this method took
/// nothing before (#4349).
impl<'de> Deserialize<'de> for Following {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        struct Fields {
            #[serde(default)]
            once: bool,
        }
        let fields = Option::<Fields>::deserialize(deserializer)?;
        Ok(Self {
            once: fields.is_some_and(|fields| fields.once),
        })
    }
}

/// `now` as a stream that says each icon once (`Following::once`) says
/// it: each icon named by its key, and taken out where `said` has that
/// key already.
fn said_once(now: &[SeenTab], said: &mut HashSet<String>) -> Vec<SeenTab> {
    let mut now = now.to_vec();
    for tab in &mut now {
        tab.icon_key = tab.icon.as_deref().map(icon_key);
    }
    // A key no tab shows now is forgotten, as the follower forgets its
    // icon: a tab that shows it again has it said again.
    said.retain(|key| now.iter().any(|tab| tab.icon_key.as_ref() == Some(key)));
    for tab in &mut now {
        let Some(key) = &tab.icon_key else { continue };
        if said.contains(key) {
            tab.icon = None;
        } else {
            said.insert(key.clone());
        }
    }
    now
}

/// A short key of the page icon `icon`, the same for the same image:
/// SHA-256's first 128 bits, so that no page makes its icon's key
/// another's.
fn icon_key(icon: &str) -> String {
    let hash = Sha256::digest(icon.as_bytes());
    format!("{hash:x}")[..32].to_owned()
}

/// The tabs the Person lent from their window in `project` on which an
/// Agent's Task asks them for a site (#3027): each with that Agent, the
/// site and the Question, for its pill to show as a machine's tab's, and
/// the address a tab waits to load there.
fn lent_asking(asks: &Asks, project: ProjectId) -> Vec<SeenTab> {
    let asking = asks.lent_asking(project).into_iter();
    asking
        .map(|(id, agent, site, question, to)| SeenTab {
            id,
            url: to.unwrap_or_default(),
            title: String::new(),
            driven: false,
            lent: true,
            place: TabPlace::Window,
            driving: Some(Driving {
                agent: agent.to_string(),
                step: String::new(),
                at: None,
            }),
            here: None,
            icon: None,
            icon_key: None,
            asks: Some(site),
            question: Some(question),
            stopped: None,
            handed: None,
        })
        .collect()
}

/// The machine's tabs of `call`'s Project as they change, for the
/// Person's Pane.
pub(crate) fn start(
    call: Call,
    profile: PathBuf,
    tabs: Arc<Tabs>,
    asks: Arc<Asks>,
    how: Following,
) -> Stream {
    let (hears, stream) = mpsc::channel(1);
    tokio::spawn(follow(call, profile, tabs, asks, how, hears));
    stream
}

/// Says the machine's tabs of `call`'s Project, whose profile is in `profile`,
/// to `hears` as they change, until it goes.
async fn follow(
    call: Call,
    profile: PathBuf,
    tabs: Arc<Tabs>,
    asks: Arc<Asks>,
    how: Following,
    hears: mpsc::Sender<Value>,
) {
    let project = call.project().id();
    let (mut listed, mut asked) = (tabs.lists(), asks.changes());
    let mut said = None::<Vec<SeenTab>>;
    // The icons said, by their keys, where each is said once.
    let mut said_icons = HashSet::new();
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
            let list = if how.once {
                serde_json::to_value(said_once(&now, &mut said_icons))
            } else {
                serde_json::to_value(&now)
            };
            let Ok(list) = list else {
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
