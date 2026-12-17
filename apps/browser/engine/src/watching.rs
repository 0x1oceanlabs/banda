//! A Person watches a machine's tab (ADR 0132, decision 6): `browser.watch`,
//! a stream of what its Pane draws. The driver makes the pictures and
//! paces them (`apps/browser/driver/src/watch.ts`); this hands them on,
//! with the watch's id for the ack, and adds what only the engine knows:
//! whether the tab's Agent waits for the Person's say on the page's site,
//! and in which Question (`asks.rs`); the Agent the Person stopped
//! there, or the one that handed them the tab (`machine.rs`); and the
//! files of their device given the tab (`given.rs`).
//!
//! A stream has no way back, so the ack is a call, `browser.watched`. A
//! watch ends as its stream is dropped: the driver is told, and stops
//! its screencast with the last one. A tab that closes, and a driver that
//! ends, end the stream with why.

use crate::acting::{Handed, Question};
use crate::asks::Asks;
use crate::driver::{Driver, STOPPED_WATCHED};
use crate::given::GivenFile;
use crate::machine::{Tabs, Waits};
use crate::{LISTING, site};
use banda_kernel::Call;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::sync::Arc;
use tokio::sync::mpsc;
use ts_rs::TS;

/// Which tab a Pane watches, and what the Pane is: the page is laid out
/// for the Pane that began to watch last of those that still watch, and
/// stays as it is when the last one goes.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS, schemars::JsonSchema)]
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
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
#[ts(export, export_to = "browser/")]
pub struct Seen {
    pub tab: u32,
    /// The watch and the frame, as the frame named them.
    pub watch: u32,
    pub frame: u32,
}

/// A shape of the pointer a page may ask for, by CSS's word for it:
/// no picture of its own, and not none, over the Person's Pane. `auto`
/// is said as what it shows: `text` over text one may select or a field
/// one types in, `default` elsewhere.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "kebab-case")]
#[ts(export, export_to = "browser/")]
pub enum PointerShape {
    Default,
    ContextMenu,
    Help,
    Pointer,
    Progress,
    Wait,
    Cell,
    Crosshair,
    Text,
    VerticalText,
    Alias,
    Copy,
    Move,
    NoDrop,
    NotAllowed,
    Grab,
    Grabbing,
    AllScroll,
    ColResize,
    RowResize,
    NResize,
    EResize,
    SResize,
    WResize,
    NeResize,
    NwResize,
    SeResize,
    SwResize,
    EwResize,
    NsResize,
    NeswResize,
    NwseResize,
    ZoomIn,
    ZoomOut,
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
    /// Where the page is: its address and title, and whether its history
    /// goes back and forward from there, first and as they change.
    Page {
        url: String,
        title: String,
        /// Whether Back goes anywhere: not known from a driver older
        /// than #3479, and a Pane then keeps the button lit.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        back: Option<bool>,
        /// Whether Forward goes anywhere, as `back`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        forward: Option<bool>,
        /// Why the page shows nothing, when its load failed (#2023):
        /// Chromium's name of the error, as `ERR_CONNECTION_REFUSED`.
        /// `url` is then the address that did not open.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        failed: Option<String>,
    },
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
        /// The Question in that Agent's Task that asks for `asks`, which
        /// `agents.answer` answers: `once`, `always` or `deny`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        question: Option<Box<Question>>,
        /// The Agent the Person stopped in this tab, by its id, until
        /// they let it drive again.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        stopped: Option<String>,
        /// The Agent that handed the tab to the Person, and for what,
        /// until they hand it back.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        handed: Option<Handed>,
        /// The page's dialog, which stops it until it is answered, by
        /// the Person on any device or by an Agent (#3502). The Person
        /// answers it with `Input::Dialog`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        dialog: Option<Box<crate::Dialog>>,
        /// The file chooser the page opened, which the Person answers
        /// with `Input::Files` (#3559).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        chooser: Option<Box<crate::Chooser>>,
        /// The watch, as its frames name it, which the Person answers
        /// the dialog or the chooser under: said with one, as a page a
        /// dialog stops may send no frame to name it.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        watch: Option<u32>,
        /// The files of the Person's device given the tab, each whole,
        /// in their order (#3678): they go as the tab closes.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        #[ts(as = "Option<Vec<GivenFile>>", optional)]
        given: Vec<GivenFile>,
    },
    /// How the page meets the Person's input: whether its focus is where
    /// one types, a text field or text one may edit, and the pointer's
    /// shape where their pointer is. First when either is not as on a
    /// page with neither, and as they change: a phone's Pane shows its
    /// keyboard meanwhile.
    Typing {
        on: bool,
        /// The pointer's shape the page asks for where the Person's
        /// pointer is (#2023), as it changes and to a watcher that comes:
        /// an event where only the focus moved says none, and a driver
        /// older than it never does. Said here, not in an event of its
        /// own, so a Banda of the last Stable still reads the stream.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        pointer: Option<PointerShape>,
    },
    /// The text the Person copied or cut in the page, with Ctrl or Meta
    /// and C or X: for their own device's clipboard. Only the watch that
    /// pressed the keys hears it.
    Copied { text: String },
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

/// The site the Agent that drives a tab, `driving`, may not use yet, and
/// the Question in its Task that asks the Person for it, when the tab's
/// page, at `url`, is on that site.
pub(crate) fn asked_for(
    asks: &Asks,
    (tab, driving): (u32, Option<&Driving>),
    url: &str,
) -> Option<(String, Question)> {
    // A tab that waits to load an address asks before it is there.
    if let Some(waits) = asks.waiting_on(tab) {
        return Some(waits);
    }
    let site = site::at(url)?.site;
    let question = asks.asking(&driving?.agent, &site)?;
    Some((site, question))
}

/// The watcher went.
struct Gone;

/// Hands what the driver tells the watch `watch` of `tab` on to `hears`,
/// until either ends.
pub(crate) async fn follow(
    (watch, tab): (u32, u32),
    call: Call,
    mut told: mpsc::UnboundedReceiver<Value>,
    driver: Arc<Driver>,
    asks: Arc<Asks>,
    tabs: Arc<Tabs>,
    hears: mpsc::Sender<Value>,
) {
    let say = async |said: &Watched| {
        let said = serde_json::to_value(said).map_err(|_| Gone)?;
        hears.send(said).await.map_err(|_| Gone)
    };
    let (mut asked, mut waited) = (asks.changes(), tabs.changes());
    let mut gave = tabs.files.changes();
    let (mut driving, mut url) = (None::<Driving>, String::new());
    // The page's dialog and file chooser, as the driver said them with
    // who drives.
    let mut showing = (None::<Box<crate::Dialog>>, None::<Box<crate::Chooser>>);
    // Whether the driver said who drives yet: no state is said before.
    let mut stated = false;
    // The site its Agent's Task asks for, with its Question, who waits in
    // the tab, and the files given it, as last said.
    let mut waiting = (None::<(String, Question)>, Waits::default(), Vec::new());
    let asks_now =
        |driving: &Option<Driving>, url: &str| asked_for(&asks, (tab, driving.as_ref()), url);
    let gone: Result<(), Gone> = async {
        loop {
            let event = tokio::select! {
                event = told.recv() => event,
                Ok(()) = asked.changed() => Some(Value::Null),
                Ok(()) = waited.changed() => Some(Value::Null),
                Ok(()) = gave.changed() => Some(Value::Null),
                () = hears.closed() => return Err(Gone),
            };
            let Some(mut event) = event else {
                let message = STOPPED_WATCHED.to_owned();
                let why = WatchEnd::Stopped;
                return say(&Watched::Ended { why, message }).await;
            };
            // One who only reads sees nothing of a tab once it is handed
            // to a Person: to them it is gone.
            let waits = tabs.waits(tab);
            if waits.handed.is_some() && crate::readers::only_reads(&call).await {
                let message = crate::readers::with_a_person(tab).message;
                let why = WatchEnd::Closed;
                return say(&Watched::Ended { why, message }).await;
            }
            let mut state = false;
            if event["kind"] == "frame" {
                // As it came: a picture is not read here.
                event["watch"] = json!(watch);
                hears.send(event).await.map_err(|_| Gone)?;
            } else if !event.is_null() {
                match serde_json::from_value(event) {
                    Ok(Watched::State {
                        driver,
                        dialog,
                        chooser,
                        ..
                    }) => {
                        (driving, showing) = (driver, (dialog, chooser));
                        (state, stated) = (true, true);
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
                    Ok(said @ (Watched::Typing { .. } | Watched::Copied { .. })) => {
                        say(&said).await?;
                    }
                    _ => tracing::warn!("the browser's driver told a watch what is no event"),
                }
            }
            let now = (asks_now(&driving, &url), waits, tabs.files.whole(tab));
            if state || (stated && now != waiting) {
                waiting = now;
                let (asking, Waits { stopped, handed }, given) = waiting.clone();
                let (asks, question) = asking.unzip();
                let driver = driving.clone();
                let (dialog, chooser) = showing.clone();
                say(&Watched::State {
                    driver,
                    asks,
                    question: question.map(Box::new),
                    stopped,
                    handed,
                    watch: (dialog.is_some() || chooser.is_some()).then_some(watch),
                    dialog,
                    chooser,
                    given,
                })
                .await?;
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
