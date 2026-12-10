//! A module turned off in one store: see [`Off`].

use crate::Error;

/// A module turned off in one store: its tables there did not come up to
/// date, so nothing of it runs there, and the store's other modules go on
/// (the architecture vision, D4). It stays off until the engine opens the
/// store again with steps that pass: a step that failed left nothing, so
/// it may be put right.
#[derive(Debug)]
pub(crate) struct Off {
    /// The module, which its ledger is named after.
    pub module: &'static str,
    /// The step that failed, counted from 1; none when its ledger was not
    /// read, or holds more steps than this engine knows.
    pub step: Option<i64>,
    pub why: Error,
}

impl Off {
    /// Why it is off, in words for whoever calls it.
    pub(crate) fn words(&self) -> String {
        let why = match &self.why {
            Error::Refused(refusal) => refusal.message.clone(),
            Error::Database(error) => format!("{error}."),
            other => format!("{other}."),
        };
        match self.step {
            Some(step) => format!("Step {step} of its tables failed: {why}"),
            None => why,
        }
    }
}
