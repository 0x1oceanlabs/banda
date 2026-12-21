//! Why Banda cut a sub-agent or a Crew off from its Harness's process, and
//! the words it is Lost in.

use crate::acp::Connection;

/// Why Banda cut a sub-agent off from its Harness's process, as it let the
/// process go: the lane ends Lost in these words (ADR 0103, decision 3).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Cut {
    /// The Person changed the Project's trust.
    Trust,
    /// The Harness's account changed.
    Account,
    /// Its Thread moved to another Harness entry, by its name.
    Moved(String),
    /// Its Thread's next turn holds another Person's own GitHub token, in a
    /// process of its own (#2950).
    Person,
    /// Its Thread's next turn holds another GitHub token: one of the two is
    /// the machine's, or its Person kept one anew.
    Token,
    /// Its Thread's turn was stopped, and the Harness did not end it in
    /// time (ADR 0109, decision 4).
    Unanswered,
}

impl Cut {
    /// Why a Thread's session in the process `was` is cut off, as its next
    /// turn goes on in the process `on`.
    pub(super) fn going_on(was: &Connection, on: &Connection) -> Cut {
        if was.process().harness() != on.process().harness() {
            return Cut::Moved(on.process().name().to_owned());
        }
        match (was.token_of(), on.token_of()) {
            (Some(was), Some(on)) if was != on => Cut::Person,
            _ => Cut::Token,
        }
    }

    /// Why a sub-agent or a Crew Banda cut off is Lost, its Harness named
    /// `harness`.
    pub fn words(&self, harness: &str) -> String {
        match self {
            Cut::Trust => "Stopped when you changed the Project's trust.".to_owned(),
            Cut::Account => format!("Stopped when {harness}'s account changed."),
            Cut::Moved(to) => format!("Stopped when the Task moved to {to}."),
            Cut::Person => "Stopped: the next message is from another person, and the Agent works with their GitHub sign-in.".to_owned(),
            Cut::Token => "Stopped: the next message works with another GitHub sign-in.".to_owned(),
            Cut::Unanswered => "Stopped with its Task's turn.".to_owned(),
        }
    }
}
