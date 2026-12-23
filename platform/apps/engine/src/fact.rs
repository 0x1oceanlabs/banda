//! What the apps part writes to the machine's log of its own, declared
//! once ([`Fact`]): an App installed or removed. An installed App's own
//! events are its manifest's, and `served.rs` holds them to it.

use crate::{InstalledApp, Remove};

banda_kernel::facts! {
    /// What the apps part writes, each about an App by its id.
    pub enum Fact in "apps/", version 1 {
        /// An App was installed, or a version of it replaced the one
        /// before: the App as installed. One written before 2026-12-04
        /// says no `settings`, which reads as none.
        #[serde(rename = "installed")]
        Installed(InstalledApp),
        /// An App was removed.
        #[serde(rename = "removed")]
        Removed(Remove),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::InstalledFrom;
    use banda_kernel::{Participant, PersonId};

    /// What the log says of an App, by the fields it keeps: an answer's
    /// field added changes them, and this says so. One installed before
    /// its settings, or what it tells Agents, were said reads with none.
    #[test]
    fn what_the_log_says_of_an_app_keeps_its_shape() {
        let app = InstalledApp {
            id: "a".into(),
            name: "A".into(),
            about: "An App.".into(),
            version: "1.0.0".into(),
            api: 1,
            installed: InstalledFrom {
                from: "/apps/a".into(),
                git: None,
                by: Participant::Person(PersonId::new()),
                project: None,
                at: 1,
            },
            runs: true,
            web: None,
            settings: Vec::new(),
            tells: Vec::new(),
        };
        let mut said = serde_json::to_value(Fact::Installed(app.clone())).unwrap();
        let fields = said["payload"].as_object_mut().unwrap();
        let mut keys: Vec<&str> = fields.keys().map(String::as_str).collect();
        keys.sort_unstable();
        assert_eq!(
            keys,
            [
                "about", "api", "at", "by", "from", "id", "name", "runs", "settings", "tells",
                "version"
            ]
        );
        fields.remove("settings");
        fields.remove("tells");
        let read: Fact = serde_json::from_value(said).unwrap();
        assert!(matches!(read, Fact::Installed(read) if read == app));
        let removed = Fact::Removed(Remove { id: "a".into() });
        assert_eq!(
            serde_json::to_value(removed).unwrap(),
            serde_json::json!({ "kind": "removed", "payload": { "id": "a" } })
        );
    }
}
