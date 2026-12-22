//! The methods an Account offers and which of them setup can use on
//! the calling device (ADR 0140, decision 10 and ADR 0186, decision 1).
use super::{AccountWay, DEVICE_CODE, LoginAccount};
use crate::Harness;
use crate::model::{Account, AccountKind};
use banda_kernel::Refusal;

impl LoginAccount {
    pub(super) fn check_way(&self, selected: &Harness, remote: bool) -> Result<(), Refusal> {
        if self.way.as_deref().is_some_and(|id| !fits(selected, id)) {
            return Err(Refusal::invalid(
                "Choose a sign-in way from account_status.ways.",
            ));
        }
        // A stale window must not start or resume a browser on the
        // other computer. Check before moving a profile or reserving a job.
        if remote
            && let Some(row) = selected.row()
            && !row.takes_far(self.way.as_deref().unwrap_or_default())
        {
            return Err(Refusal::invalid(
                "Use the device code to sign in from another computer.",
            ));
        }
        Ok(())
    }
}

impl Account {
    /// A setup uses the method the Harness names
    /// for its kind of account and where the Person is. A remote window
    /// cannot use a local browser callback (ADR 0140, decision 10). An
    /// adapter lists a key's way before the plan's, as Codex's does.
    pub(crate) fn setup_way(&self, harness: &Harness, remote: bool) -> Option<AccountWay> {
        let row = harness.row()?;
        let own = match harness.kind {
            AccountKind::Api => row.api_way?,
            AccountKind::Subscription if remote && row.device_code => DEVICE_CODE,
            AccountKind::Subscription => row.own_way,
            AccountKind::Gateway => return None,
        };
        self.ways_for(harness)
            .into_iter()
            .find(|way| way.id == own && (!remote || way.anywhere))
    }

    /// The choices for both the Account page and setup. Device code is
    /// provided by the CLI itself, even when the adapter never lists it.
    pub(super) fn ways_for(&self, harness: &Harness) -> Vec<AccountWay> {
        let row = harness.row();
        let mut ways = Vec::new();
        if self.cli.is_some() && has_device_code(harness) {
            ways.push(AccountWay {
                id: DEVICE_CODE.into(),
                name: "ChatGPT (device code on another computer)".into(),
                anywhere: true,
            });
        }
        for way in &self.ways {
            // Only the CLI supplies its device-code program. An adapter
            // repeating the ID cannot offer it twice or without a CLI.
            if way.id == DEVICE_CODE && row.is_some_and(|row| row.device_code) {
                continue;
            }
            if fits(harness, &way.id) {
                ways.push(AccountWay {
                    id: way.id.clone(),
                    name: way.name.clone(),
                    anywhere: row.is_some_and(|row| row.takes_far(&way.id)),
                });
            }
        }
        ways
    }
}

pub(super) fn has_device_code(harness: &Harness) -> bool {
    harness.kind == AccountKind::Subscription && harness.row().is_some_and(|row| row.device_code)
}

/// Whether the way `way` signs in an account of `harness`'s kind (ADR
/// 0078, decision 1): an API key account of Claude Code signs in to
/// Anthropic Console, and one of Codex takes its key (`api_key`), with no
/// way of its Harness's; any other account every way.
pub(super) fn fits(harness: &Harness, way: &str) -> bool {
    match harness.kind {
        AccountKind::Api => harness.row().and_then(|row| row.api_way) == Some(way),
        AccountKind::Subscription | AccountKind::Gateway => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Harnesses;

    #[test]
    fn a_setup_signs_in_with_the_way_its_row_names_wherever_it_is_listed() {
        let root = tempfile::tempdir().unwrap();
        let file = root.path().join("harnesses.toml");
        let text = concat!(
            "[omarchy]\nenabled = false\n",
            "[[harness]]\nid = \"claude\"\n[[harness]]\nid = \"codex\"\n",
            "[[harness]]\nid = \"antigravity\"\n[[harness]]\nid = \"grok\"\n",
            "[[harness]]\nid = \"work\"\nof = \"codex\"\n",
            "[[harness]]\nid = \"ca\"\nof = \"claude\"\nkind = \"api\"\n",
            "[[harness]]\nid = \"xa\"\nof = \"codex\"\nkind = \"api\"\n",
            "[[harness]]\nid = \"other\"\nname = \"Other\"\ncommand = \"other\"\n",
        );
        std::fs::write(&file, text).unwrap();
        let list = Harnesses::load(&file).unwrap();
        let choose = |id: &str, ids: &[&str], remote: bool, installed: bool| {
            let harness = list.find(id).unwrap();
            let account: crate::model::Account = serde_json::from_value(serde_json::json!({
                "ways": ids.iter().map(|id| serde_json::json!({"id": id, "name": id})).collect::<Vec<_>>(),
                "cli": installed.then_some(serde_json::json!({"path":"test"})),
                "signs_out": false,
            })).unwrap();
            account.setup_way(&harness, remote).map(|way| way.id)
        };
        let took = |id: &str, ids: &[&str]| choose(id, ids, false, true);
        let far = |id: &str, ids: &[&str]| choose(id, ids, true, true);
        // As Codex's adapter lists them: a key's before the Person's own.
        let codex = ["device-code", "api-key", "chat-gpt"];
        let claude = ["claude-ai-login", "console-login"];
        assert_eq!(took("codex", &codex).as_deref(), Some("chat-gpt"));
        assert_eq!(took("work", &codex).as_deref(), Some("chat-gpt"));
        assert_eq!(took("claude", &claude).as_deref(), Some("claude-ai-login"));
        // An account billed by the token is never signed in to a plan.
        assert_eq!(took("ca", &claude).as_deref(), Some("console-login"));
        assert_eq!(took("xa", &codex), None);
        assert_eq!(far("codex", &["chat-gpt"]).as_deref(), Some(DEVICE_CODE));
        assert_eq!(far("work", &codex).as_deref(), Some(DEVICE_CODE));
        assert_eq!(choose("codex", &codex, true, false), None);
        assert_eq!(far("xa", &codex), None);
        assert_eq!(far("ca", &claude).as_deref(), Some("console-login"));
        for (id, way) in [
            ("claude", "claude-ai-login"),
            ("antigravity", "terminal-login"),
            ("grok", "grok.com"),
        ] {
            assert_eq!(far(id, &["api-key", way]).as_deref(), Some(way));
            assert_eq!(far(id, &["api-key"]), None);
        }
        // Its way not offered, no other is taken; nor for one Banda does
        // not know.
        assert_eq!(took("codex", &["device-code", "api-key"]), None);
        assert_eq!(took("other", &codex), None);
    }
}
