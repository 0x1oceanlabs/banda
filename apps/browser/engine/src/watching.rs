//! A Person watches a machine's tab (ADR 0132, decision 6): `browser.watch`,
//! a stream of what its Pane draws. The driver makes the pictures and
//! paces them (`apps/browser/driver/src/watch.ts`); this hands them on,
//! with the watch's id for the ack, and adds what only the engine knows:
//! whether the tab's Agent waits for the Person's say on the page's site
//! (`asks.rs`).
//!
//! A stream has no way back, so the ack is a call, `browser.watched`. A
//! watch ends as its stream is dropped: the driver is told, and stops
//! its screencast with the last one. A tab that closes, and a driver that
//! ends, end the stream with why.

use crate::asks::Asks;
use crate::driver::{Driver, STOPPED_WATCHED};
use crate::{LISTING, site};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::sync::Arc;
use tokio::sync::mpsc;
use ts_rs::TS;

/// Which tab a Pane watches, and what the Pane is: the page is laid out
/// for the Pane that began to watch last of those that still watch, and
/// stays as it is when the last one goes.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "browser/")]
pub struct Watch {
    /// A machine's tab, as `browser.tabs` lists it.
    pub tab: u32,
    /// The Pane's page area, in CSS pixels: the page is laid out this
    /// wide and high. One longer than 1280 has its page laid out
    /// smaller, in its shape, and shows it larger; a side is 200 at the
    /// least.
    pub width: f64,
    pub height: f64,
    /// How many of the screen's pixels a CSS pixel is: 2 on a Mac's
    /// screen, 3 on a phone's. A still page is pictured this sharp, up
    /// to 1920 pixels on its longer side.
    pub scale: f64,
    /// Whether it is a phone's: its page is then laid out as a phone's
    /// browser does it, for touch.
    #[serde(default)]
    pub phone: bool,
}

/// A frame a watcher drew, which lets its next one come.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "browser/")]
pub struct Seen {
    pub tab: u32,
    /// The watch and the frame, as the frame named them.
    pub watch: u32,
    pub frame: u32,
}

/// What a watch says, as it happens.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[ts(export, export_to = "browser/")]
pub enum Watched {
    /// The page's picture now. The next comes only once this one is
    /// acked, with `browser.watched`: the latest there is then, so a slow
    /// watcher misses frames and none waits.
    Frame {
        /// What its ack names, with `frame`.
        #[serde(default)]
        watch: u32,
        frame: u32,
        /// A JPEG, in base64.
        data: String,
        /// The page's size in its CSS pixels, which a cursor's place is
        /// in. The JPEG has as many pixels while the page moves, and
        /// more once it is still, for a finer screen.
        width: u32,
        height: u32,
    },
    /// Where the page is: its address and title, first and as they
    /// change.
    Page { url: String, title: String },
    /// Who drives the tab: first and as it changes.
    State {
        /// The Agent whose call came to the tab last, and its step. It
        /// stays after that Agent's turn ended: the watcher knows which
        /// Agents work.
        driver: Option<Driving>,
        /// The site that Agent may not use yet, when its Task asks the
        /// Person for the site of this page.
        #[serde(default)]
        asks: Option<String>,
    },
    /// The watch is over, and the stream ends after it.
    Ended {
        why: WatchEnd,
        /// It in words.
        #[serde(default)]
        message: String,
    },
}

/// The Agent that drives a tab.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "browser/")]
pub struct Driving {
    /// Its id.
    pub agent: String,
    /// What it does, in words for the Person: "Reading the page".
    pub step: String,
    /// Where its hands went last, when they acted while a Pane watched.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub at: Option<Point>,
}

/// A place in a page, in its CSS pixels from its top left corner.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "browser/")]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

/// Why a watch ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "browser/")]
pub enum WatchEnd {
    /// The tab closed.
    Closed,
    /// The machine's browser stopped, and every tab with it.
    Stopped,
}

/// The watcher went.
struct Gone;

/// Hands what the driver tells the watch `watch` of `tab` on to `hears`,
/// until either ends.
pub(crate) async fn follow(
    watch: u32,
    tab: u32,
    mut told: mpsc::UnboundedReceiver<Value>,
    driver: Arc<Driver>,
    asks: Arc<Asks>,
    hears: mpsc::Sender<Value>,
) {
    let say = async |said: &Watched| {
        let said = serde_json::to_value(said).map_err(|_| Gone)?;
        hears.send(said).await.map_err(|_| Gone)
    };
    let mut asked = asks.changes();
    let (mut driving, mut url) = (None::<Driving>, String::new());
    // The site its Agent's Task asks for, as last said.
    let mut asking = None::<String>;
    let asks_now = |driving: &Option<Driving>, url: &str| {
        let site = site::at(url)?.site;
        asks.asking(&driving.as_ref()?.agent, &site).then_some(site)
    };
    let gone: Result<(), Gone> = async {
        loop {
            let event = tokio::select! {
                event = told.recv() => event,
                Ok(()) = asked.changed() => Some(Value::Null),
                () = hears.closed() => return Err(Gone),
            };
            let Some(mut event) = event else {
                let message = STOPPED_WATCHED.to_owned();
                let why = WatchEnd::Stopped;
                return say(&Watched::Ended { why, message }).await;
            };
            let mut state = false;
            if event["kind"] == "frame" {
                // As it came: a picture is not read here.
                event["watch"] = json!(watch);
                hears.send(event).await.map_err(|_| Gone)?;
            } else if !event.is_null() {
                match serde_json::from_value(event) {
                    Ok(Watched::State { driver, .. }) => {
                        driving = driver;
                        state = true;
                    }
                    Ok(Watched::Ended { why, .. }) => {
                        let message = format!("Tab {tab} was closed.");
                        return say(&Watched::Ended { why, message }).await;
                    }
                    Ok(page @ Watched::Page { .. }) => {
                        say(&page).await?;
                        if let Watched::Page { url: at, .. } = page {
                            url = at;
                        }
                    }
                    _ => tracing::warn!("the browser's driver told a watch what is no event"),
                }
            }
            let site = asks_now(&driving, &url);
            if state || site != asking {
                asking = site;
                let (driver, asks) = (driving.clone(), asking.clone());
                say(&Watched::State { driver, asks }).await?;
            }
        }
    }
    .await;
    driver.unwatch(watch);
    if gone.is_err() {
        let stop = json!({ "watch": watch });
        if let Err(refused) = driver.ask("unwatch", stop, LISTING, false).await {
            tracing::warn!(%refused, "the browser's driver was not told a watch ended");
        }
    }
}
