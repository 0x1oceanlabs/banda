//! Who lays a Visual's page out for the check and for its heights (ADR
//! 0037, decision 3; ADR 0132, decision 7): the machine's own browser,
//! where it is set up, in a Chromium with no profile, and the window on
//! this machine otherwise. The machine's lays a page out with every
//! window closed, so a Task's Agent checks its Visual on a machine with
//! no screen too.
//!
//! This part does not know the browser's: the engine hands it what asks
//! the machine's browser ([`LaysOut::by`]), once it has built that part,
//! and how this machine looks, which the page then wears.

use banda_kernel::{Call, Refusal};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;
use std::pin::Pin;
use std::sync::{Arc, OnceLock};
use std::time::Duration;

/// Asks the machine's browser `heights` or `lay_out`, with the window's
/// params for it and a `look`, within a time. None where that browser is
/// not set up.
pub type Asks = Arc<
    dyn Fn(
            &'static str,
            Value,
            Duration,
        ) -> Pin<Box<dyn Future<Output = Option<Result<Value, Refusal>>> + Send>>
        + Send
        + Sync,
>;

/// How this machine looks now, as `banda look` says it.
pub type Looks = Arc<dyn Fn() -> Value + Send + Sync>;

/// What lays a page out on this machine, once the engine said: nothing
/// until then, and in a test that gives none, where the window does.
#[derive(Clone, Default)]
pub struct LaysOut {
    asks: Arc<OnceLock<Asks>>,
    looks: Option<Looks>,
}

impl LaysOut {
    pub fn new() -> Self {
        Self::default()
    }

    /// The machine's browser is asked through `asks` from now on.
    pub fn by(&self, asks: Asks) {
        // The first holds: an engine builds one browser.
        let _ = self.asks.set(asks);
    }

    /// The page wears what `looks` says of this machine.
    pub fn looking(self, looks: Looks) -> Self {
        Self {
            looks: Some(looks),
            ..self
        }
    }

    /// Lays a page out as `what` says, `heights` or `lay_out`, with
    /// `params`: on the machine where its browser is set up, in this
    /// machine's look, and in the window otherwise.
    pub(crate) async fn ask<T: DeserializeOwned>(
        &self,
        call: &Call,
        what: &'static str,
        params: &impl Serialize,
        within: Duration,
    ) -> Result<T, Refusal> {
        if let Some(asks) = self.asks.get() {
            let mut asked = serde_json::to_value(params).map_err(|_| Refusal::internal())?;
            if let (Some(looks), Some(fields)) = (&self.looks, asked.as_object_mut()) {
                fields.insert("look".into(), looks());
            }
            if let Some(answer) = asks(what, asked, within).await {
                return serde_json::from_value(answer?).map_err(|error| {
                    tracing::warn!(%error, what, "the machine's browser laid a page out amiss");
                    Refusal::internal()
                });
            }
        }
        call.ask_window(what, params, within).await
    }
}
