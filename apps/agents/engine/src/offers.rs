//! What each Harness entry offers on this machine, its models and their
//! efforts, as its last new session (no fork) offered them before Banda
//! set any, in whichever Project (ADR 0114, decision 5): their values are
//! the Harness's own, never a Task's choice. A new Task offers them before
//! its first turn, and shows them for what its `[start]` leaves out. They
//! keep no commands or skills, which are a Project's.
//!
//! Kept in the engine's state folder, so they outlast a restart. A file
//! lost or unread only means a new Task waits for its first turn to
//! offer them, as before.

use crate::model::Offer;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// Its file, in the engine's state folder.
pub const FILE: &str = "offers.json";

#[derive(Default)]
pub struct Offers {
    /// Where they are kept; none in a test that gives none.
    file: Option<PathBuf>,
    known: Mutex<BTreeMap<String, Offer>>,
}

impl Offers {
    /// The offers `file` keeps, read once.
    pub fn kept_in(file: PathBuf) -> Self {
        let bytes = std::fs::read(&file).unwrap_or_default();
        Self {
            known: Mutex::new(serde_json::from_slice(&bytes).unwrap_or_default()),
            file: Some(file),
        }
    }

    /// What entry `harness` offers here on its own, if it ran.
    pub fn of(&self, harness: &str) -> Option<Offer> {
        self.known.lock().unwrap().get(harness).cloned()
    }

    /// Keeps `offer` as entry `harness`'s, without the Project's commands
    /// and skills; the file is written only when it changed.
    pub fn keep(&self, harness: &str, offer: &Offer) {
        let offer = Offer {
            slash_commands: Vec::new(),
            skills: Vec::new(),
            own: None,
            ..offer.clone()
        };
        let mut known = self.known.lock().unwrap();
        if known.get(harness) == Some(&offer) {
            return;
        }
        known.insert(harness.to_owned(), offer);
        if let Some(file) = &self.file
            && let Err(error) = write(file, &known)
        {
            tracing::warn!(%error, "what a Harness offers could not be kept");
        }
    }
}

/// Writes `known` whole or not at all: beside the file first, then
/// renamed over it.
fn write(file: &Path, known: &BTreeMap<String, Offer>) -> std::io::Result<()> {
    if let Some(folder) = file.parent() {
        std::fs::create_dir_all(folder)?;
    }
    let mut aside = file.as_os_str().to_owned();
    aside.push(".new");
    let aside = Path::new(&aside);
    std::fs::write(aside, serde_json::to_vec(known)?)?;
    banda_system::host::rename(aside, file)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_offer_is_kept_without_its_projects_commands_and_read_again() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join(FILE);
        let offer = Offer {
            plans: true,
            options: vec![crate::model::HarnessOption {
                id: "fast".into(),
                name: "Fast".into(),
                description: None,
                category: None,
                value: crate::model::OptionValue::Toggle(false),
                choices: Vec::new(),
            }],
            skills: vec![crate::model::Skill {
                name: "review".into(),
                description: String::new(),
            }],
            ..Offer::default()
        };
        Offers::kept_in(file.clone()).keep("claude", &offer);
        let again = Offers::kept_in(file).of("claude").unwrap();
        assert!(again.plans);
        assert_eq!(again.options, offer.options);
        assert!(again.skills.is_empty(), "a Project's own");
        assert_eq!(Offers::default().of("claude"), None);
    }
}
