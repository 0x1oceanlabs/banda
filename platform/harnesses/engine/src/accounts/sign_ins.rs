//! Who each Account's folder is signed in as, and when that sign-in ends
//! (ADR 0158, decisions 1 and 3): read from the Harness's own files, with
//! no network and no Harness started. What is read is said and kept
//! nowhere, and no token is among it.

use crate::Harness;
use crate::kinds::Kind;
use crate::model::AccountKind;
use base64::Engine as _;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

/// An Account's sign-in on its machine, as its folder holds it now.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "harnesses/")]
pub struct AccountSignIn {
    /// The Account's ID.
    pub account: String,
    /// Who is signed in; none when its folder keeps no sign-in to a plan.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub login: Option<Login>,
    /// When the sign-in ends, in ms since the epoch, where its Harness
    /// says: using it does not move the day, and only a new sign-in does.
    #[ts(optional, type = "number")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ends: Option<i64>,
}

/// A login at a vendor: the account as the vendor names it, and its
/// address when the Harness keeps one.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "harnesses/")]
pub struct Login {
    pub id: String,
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub email: Option<String>,
}

/// The sign-in of `harness`, an entry of a Harness Banda knows; none for
/// any other, whose files Banda does not know. Only an account on a plan
/// has one: a gateway's or a key's folder may still hold a plan's sign-in
/// that it does not run on.
pub(super) async fn read(harness: &Harness) -> Option<AccountSignIn> {
    let signed = match Kind::of(harness)? {
        _ if harness.kind != AccountKind::Subscription => None,
        Kind::Claude => crate::limits::claude::signed(harness).await,
        Kind::Codex => codex(harness).map(|login| (login, None)),
    };
    let (login, ends) = signed.unzip();
    Some(AccountSignIn {
        account: harness.id.clone(),
        login,
        ends: ends.flatten(),
    })
}

/// Who Codex's `auth.json` in `harness`'s home names: the account of its
/// tokens, and the address its ID token carries. Codex says no day its
/// sign-in ends. None when it keeps its sign-in in the keyring, or none.
fn codex(harness: &Harness) -> Option<Login> {
    let home = (Kind::Codex.row()).home(&harness.env, dirs::home_dir().as_deref())?;
    let kept: Value = serde_json::from_slice(&std::fs::read(home.join("auth.json")).ok()?).ok()?;
    let tokens = kept.get("tokens")?;
    let id = tokens.get("account_id")?.as_str()?;
    let email = (tokens.get("id_token").and_then(Value::as_str)).and_then(|token| {
        let claims = token.split('.').nth(1)?;
        let claims = base64::engine::general_purpose::URL_SAFE_NO_PAD.decode(claims);
        let claims: Value = serde_json::from_slice(&claims.ok()?).ok()?;
        Some(claims.get("email")?.as_str()?.to_owned())
    });
    (!id.is_empty()).then(|| Login {
        id: id.to_owned(),
        email,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// An account `id` of the Harness `of`, with its home in `home`.
    fn entry(id: &str, of: &str, variable: &str, home: &std::path::Path) -> Harness {
        let known = crate::list::known().into_iter().find(|one| one.id == of);
        let mut harness = known.unwrap();
        harness.id = id.into();
        harness.of = Some(of.into());
        (harness.env).insert(variable.into(), home.display().to_string());
        harness
    }

    #[tokio::test]
    async fn claude_codes_sign_in_names_its_account_its_address_and_its_end_and_no_token() {
        let home = tempfile::tempdir().unwrap();
        let oauth = json!({ "claudeAiOauth": {
            "accessToken": "at-secret", "refreshToken": "rt-secret", "accountUuid": "acc-1",
            "expiresAt": 1.0, "refreshTokenExpiresAt": 1_800_000_000_000_i64,
        } });
        std::fs::write(home.path().join(".credentials.json"), oauth.to_string()).unwrap();
        let profile = |id: &str| json!({ "oauthAccount": { "accountUuid": id, "emailAddress": "p@example.com" } });
        let file = home.path().join(".claude.json");
        std::fs::write(&file, profile("acc-1").to_string()).unwrap();
        let harness = entry("c2", "claude", "CLAUDE_CONFIG_DIR", home.path());

        let read = read(&harness).await.unwrap();
        let login = Login {
            id: "acc-1".into(),
            email: Some("p@example.com".into()),
        };
        assert_eq!(
            (read.login, read.ends),
            (Some(login), Some(1_800_000_000_000))
        );
        let said = serde_json::to_string(&super::read(&harness).await).unwrap();
        assert!(!said.contains("secret"), "{said}");

        // A gateway's account runs on no plan, whatever its folder holds.
        let gateway = Harness {
            kind: AccountKind::Gateway,
            ..harness.clone()
        };
        let read = super::read(&gateway).await.unwrap();
        assert_eq!((read.login, read.ends), (None, None));

        // The address of the sign-in before is not this account's.
        std::fs::write(&file, profile("acc-0").to_string()).unwrap();
        let read = super::read(&harness).await.unwrap();
        let login = read.login.unwrap();
        assert_eq!((&*login.id, login.email), ("acc-1", None));
    }

    #[tokio::test]
    async fn a_folder_with_no_sign_in_says_no_one_and_an_unknown_harness_nothing() {
        let home = tempfile::tempdir().unwrap();
        let harness = entry("c3", "claude", "CLAUDE_CONFIG_DIR", home.path());
        let read = read(&harness).await.unwrap();
        assert_eq!(
            (read.account.as_str(), read.login, read.ends),
            ("c3", None, None)
        );
        let other = Harness {
            id: "opencode".into(),
            of: None,
            cli: None,
            ..harness
        };
        assert_eq!(super::read(&other).await, None);
    }

    #[tokio::test]
    async fn codexs_sign_in_names_its_account_and_the_address_of_its_id_token() {
        let home = tempfile::tempdir().unwrap();
        let claims = json!({ "email": "p@example.com" }).to_string();
        let claims = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(claims);
        let auth = json!({ "tokens": {
            "account_id": "acct-1", "id_token": format!("h.{claims}.s"),
            "refresh_token": "rt-secret",
        } });
        std::fs::write(home.path().join("auth.json"), auth.to_string()).unwrap();
        let harness = entry("codex-2", "codex", "CODEX_HOME", home.path());

        let read = read(&harness).await.unwrap();
        let login = Login {
            id: "acct-1".into(),
            email: Some("p@example.com".into()),
        };
        assert_eq!((read.login, read.ends), (Some(login), None));
    }
}
