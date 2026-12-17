//! What one who only reads, a viewer, is shown of the machine's tabs
//! (#3418; Roma, 2026-12-17): an Agent's tab, live, never one handed to
//! a Person to sign in; and their watch changes nothing of a tab: it lays
//! no page out, answers no file chooser and keeps no tab open. Their role
//! is asked again as a watch or a list goes on, as it may change
//! meanwhile.

use crate::SeenTab;
use crate::machine::Tabs;
use banda_kernel::{Call, Refusal, Right};

/// Whether `call`'s caller only reads.
pub(crate) async fn only_reads(call: &Call) -> bool {
    call.allowed(Right::Write).await.is_err()
}

/// `tabs` as `call`'s caller is shown them: to one who only reads, none
/// handed to a Person.
pub(crate) async fn shown(call: &Call, mut tabs: Vec<SeenTab>) -> Vec<SeenTab> {
    if tabs.iter().any(|tab| tab.handed.is_some()) && only_reads(call).await {
        tabs.retain(|tab| tab.handed.is_none());
    }
    tabs
}

/// Whether `call`'s caller only looks as they watch tab `tab`, which is
/// refused them while it is handed to a Person.
pub(crate) async fn watching(call: &Call, tabs: &Tabs, tab: u32) -> Result<bool, Refusal> {
    let looks = only_reads(call).await;
    match looks && tabs.waits(tab).handed.is_some() {
        true => Err(with_a_person(tab)),
        false => Ok(looks),
    }
}

/// Why one who only reads does not watch tab `tab`.
pub(crate) fn with_a_person(tab: u32) -> Refusal {
    Refusal::forbidden(format!("Tab {tab} is with a Person for now."))
}
