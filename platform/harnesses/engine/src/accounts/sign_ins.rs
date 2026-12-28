//! Who each Account's folder is signed in as, and when that sign-in ends
//! (ADR 0158, decisions 1 to 3): read from the Harness's own files, with
//! no network and no Harness started. What is read is said and kept
//! nowhere, and no token is among it: two folders with one sign-in are
//! known by comparing their tokens' digests in memory.

use super::Accounts;
use crate::Harness;
use crate::kinds::Kind;
use crate::model::{AccountKind, SignedInAs};
use base64::Engine as _;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::future::Future;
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
    /// The login the Account was signed in as, when its folder now holds
    /// another: the Person signs in again, or keeps the new one.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub was: Option<Login>,
    /// The other Accounts on this machine whose folder holds this very
    /// sign-in, copied: the first of them to renew it ends the others'.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub copies: Vec<String>,
}

/// A login at a vendor: the account as the vendor names it, and its
/// address when the Harness keeps one.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(deny_unknown_fields)]
#[ts(export, export_to = "harnesses/")]
pub struct Login {
    /// The account as the vendor names it.
    pub id: String,
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub email: Option<String>,
}

/// What one folder holds: who, till when, and the digest of its renewing
/// token, which only tells two folders' sign-ins apart.
pub(crate) struct Held {
    pub login: Login,
    /// The address the Harness keeps, where the account's ID beside it tells
    /// whose it is.
    pub address: Option<Address>,
    /// The plan the sign-in names, `Max 20x`, where its Harness keeps it.
    pub plan: Option<String>,
    pub ends: Option<i64>,
    pub digest: Option<[u8; 32]>,
    /// The folder, whole: two entries of one folder share its sign-in and
    /// its lock, so they are no copies.
    pub folder: std::path::PathBuf,
}

/// Whose address a Harness keeps: the signed-in account's, or a different
/// one's, left from a sign-in before.
pub(crate) enum Address {
    Own(String),
    Another(String),
}

/// The digest of a renewing token, when there is one.
pub(crate) fn digest(token: Option<&str>) -> Option<[u8; 32]> {
    let token = token.filter(|token| !token.is_empty())?;
    Some(Sha256::digest(token.as_bytes()).into())
}

/// The sign-ins of `harnesses`, each with the Accounts that hold a copy
/// of it.
pub(super) async fn read_all(harnesses: &[&Harness]) -> Vec<AccountSignIn> {
    let read = futures::future::join_all(harnesses.iter().map(|one| held(one))).await;
    let digests: Vec<_> = (read.iter())
        .map(|held| {
            let held = held.as_ref()?.as_ref()?;
            Some((held.digest?, held.folder.clone()))
        })
        .collect();
    (harnesses.iter().zip(read).enumerate())
        .filter_map(|(at, (harness, held))| {
            let held = held?;
            let copies = match &digests[at] {
                Some((mine, here)) => (harnesses.iter().zip(&digests))
                    .filter(|(_, other)| {
                        other
                            .as_ref()
                            .is_some_and(|(theirs, there)| theirs == mine && there != here)
                    })
                    .map(|(one, _)| one.id.clone())
                    .collect(),
                None => Vec::new(),
            };
            let (login, ends) = held.map(|held| (held.login, held.ends)).unzip();
            let was = (harness.login.as_ref())
                .filter(|kept| login.as_ref().is_some_and(|now| now.id != kept.id))
                .cloned();
            Some(AccountSignIn {
                account: harness.id.clone(),
                login,
                ends: ends.flatten(),
                was,
                copies,
            })
        })
        .collect()
}

/// The sign-in of `harness`, an entry of a Harness Banda knows; none for
/// any other, whose files Banda does not know. Only an account on a plan
/// has one: a gateway's or a key's folder may still hold a plan's sign-in
/// that it does not run on.
pub(super) async fn held(harness: &Harness) -> Option<Option<Held>> {
    Some(match Kind::of(harness)? {
        _ if harness.kind != AccountKind::Subscription => None,
        Kind::Claude => crate::limits::claude::signed(harness).await,
        Kind::Codex => codex(harness),
        Kind::Antigravity | Kind::Grok | Kind::OpenCode | Kind::Goose => return None,
    })
}

/// Puts right the address `who` has, as `harness` said it, by the account
/// its folder is signed in to: Claude Code says the one it keeps, which may
/// be of a sign-in before, and its process the one it started with. The
/// plan said beside it may be of that one too, so the folder's sign-in
/// names it then. An address no ID tells of stays as said.
pub(super) async fn put_right(harness: &Harness, who: &mut SignedInAs) {
    let Some(said) = who.email.clone() else {
        return;
    };
    let same = |one: &str| one.eq_ignore_ascii_case(&said);
    let Some(held) = held(harness).await.flatten() else {
        return;
    };
    match held.address {
        Some(Address::Another(another)) if same(&another) => {
            who.email = None;
            who.email_of_another = true;
        }
        Some(Address::Own(own)) if !same(&own) => who.email = Some(own),
        _ => return,
    }
    // It was kept beside the address said, and is of that account.
    who.organization = None;
    if let Some(kind) = Kind::of(harness).filter(|_| who.signed_in) {
        let account = kind.row().account;
        who.label = (held.plan).map_or_else(|| account.into(), |plan| format!("{account} {plan}"));
        who.detail = None;
    }
}

impl Accounts {
    /// `finish` after the login a sign-in of `harness` ended with is kept,
    /// when the folder holds a new sign-in (`before` was another, or none)
    /// and its entry kept none: a sign-in that failed or was cancelled
    /// keeps nothing, and one that ended as another login is said, not
    /// kept (ADR 0158, decisions 1 and 2). What the turns of the sign-in
    /// before said of its limits is forgotten, unless that one is known to
    /// stay.
    pub(super) fn kept_then(
        &self,
        harness: &str,
        before: Option<[u8; 32]>,
        finish: impl Future<Output = ()> + Send + 'static,
    ) -> impl Future<Output = ()> + Send + 'static {
        let harnesses = self.harnesses.clone();
        let profiles = self.profiles.clone();
        let id = harness.to_owned();
        async move {
            let mut stays = false;
            if let Some(entry) = harnesses.find(&id) {
                let held = held(&entry).await.flatten();
                let digest = held.as_ref().and_then(|held| held.digest);
                let new = digest.is_some() && digest != before;
                stays = digest.is_some() && !new;
                if let (Some(profiles), Some(held)) = (profiles, held)
                    && entry.login.is_none()
                    && new
                    && let Err(refusal) = profiles.keep_login(&id, &held.login)
                {
                    tracing::warn!(account = %id, ?refusal, "a sign-in's login was not kept");
                }
            }
            finish.await;
            // A turn may start on the sign-in before till its processes went.
            if !stays {
                harnesses.refusals().forget(&id);
            }
        }
    }
}

/// The login `harness`'s folder names, read with no network: Claude
/// Code's `.claude.json`, Codex's `auth.json`.
pub(super) fn named(harness: &Harness) -> Option<Login> {
    match Kind::of(harness)? {
        Kind::Claude => crate::limits::claude::profile(harness),
        Kind::Codex => codex_login(harness),
        Kind::Antigravity | Kind::Grok | Kind::OpenCode | Kind::Goose => None,
    }
}

/// Whom a folder names, as far as its subscription hangs on it: the account,
/// and beside it Claude Code's organization, or a Codex workspace's member.
#[derive(Clone, Debug)]
pub(super) struct Whose {
    account: String,
    of: Option<String>,
}

impl Whose {
    #[cfg(test)]
    pub(super) fn named(account: &str) -> Whose {
        Whose {
            account: account.into(),
            of: None,
        }
    }

    /// Whether nothing says that they are two: one not named, as while its
    /// file is written, is no other.
    pub(super) fn same(one: &Option<Whose>, other: &Option<Whose>) -> bool {
        let (Some(one), Some(other)) = (one, other) else {
            return true;
        };
        let apart = (one.of.as_ref().zip(other.of.as_ref())).is_some_and(|(a, b)| a != b);
        one.account == other.account && !apart
    }
}

/// Whom `harness`'s folder names, read with no network and no Keychain.
pub(super) fn whose(harness: &Harness) -> Option<Whose> {
    let (account, of) = match Kind::of(harness)? {
        Kind::Claude => crate::limits::claude::whose(harness)?,
        Kind::Codex => {
            let login = codex_login(harness)?;
            (login.id, login.email.map(|email| email.to_lowercase()))
        }
        Kind::Antigravity | Kind::Grok | Kind::OpenCode | Kind::Goose => return None,
    };
    Some(Whose { account, of })
}

/// The login `harness`'s `auth.json` names, a Codex entry's.
pub(crate) fn codex_login(harness: &Harness) -> Option<Login> {
    codex(harness).map(|held| held.login)
}

/// Who Codex's `auth.json` in `harness`'s home names: the account of its
/// tokens, and the address its ID token carries. Codex says no day its
/// sign-in ends. None when it keeps its sign-in in the keyring, or none.
fn codex(harness: &Harness) -> Option<Held> {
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
    let renews = tokens.get("refresh_token").and_then(Value::as_str);
    (!id.is_empty()).then(|| Held {
        login: Login {
            id: id.to_owned(),
            email,
        },
        address: None,
        plan: None,
        ends: None,
        digest: digest(renews),
        folder: dunce::canonicalize(&home).unwrap_or(home),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Harnesses;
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

    /// The one sign-in of `harness`, as the list says it.
    async fn read(harness: &Harness) -> Option<AccountSignIn> {
        read_all(&[harness]).await.pop()
    }

    /// Claude Code's sign-in of `account`, renewed by `renews`.
    fn claude_in(home: &std::path::Path, account: &str, renews: &str) {
        let oauth = json!({ "claudeAiOauth": {
            "accessToken": "at", "refreshToken": renews, "accountUuid": account,
        } });
        std::fs::write(home.join(".credentials.json"), oauth.to_string()).unwrap();
    }

    #[tokio::test]
    async fn claude_codes_sign_in_names_its_account_its_address_and_its_end_and_no_token() {
        let home = tempfile::tempdir().unwrap();
        let oauth = json!({ "claudeAiOauth": {
            "accessToken": "at-secret", "refreshToken": "rt-secret", "accountUuid": "acc-1",
            "subscriptionType": "pro",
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
        let said = serde_json::to_string(&self::read(&harness).await).unwrap();
        assert!(!said.contains("secret"), "{said}");

        // A gateway's account runs on no plan, whatever its folder holds.
        let gateway = Harness {
            kind: AccountKind::Gateway,
            ..harness.clone()
        };
        let read = self::read(&gateway).await.unwrap();
        assert_eq!((read.login, read.ends), (None, None));

        // The address of the sign-in before is not this account's.
        std::fs::write(&file, profile("acc-0").to_string()).unwrap();
        let read = self::read(&harness).await.unwrap();
        let login = read.login.unwrap();
        assert_eq!((&*login.id, login.email), ("acc-1", None));

        let said = |email: Option<&str>| SignedInAs {
            signed_in: true,
            label: "Claude Max".into(),
            detail: None,
            email: email.map(Into::into),
            organization: Some("Org of another".into()),
            email_of_another: false,
        };
        let mut who = said(Some("p@example.com"));
        put_right(&harness, &mut who).await;
        assert_eq!((who.email, who.organization), (None, None));
        assert_eq!(who.label, "Claude Pro", "the sign-in's own plan");
        assert!(who.email_of_another);
        // Signed in anew in a terminal, its process says the account before:
        // the plan is the folder's sign-in's all the same (#5569).
        std::fs::write(&file, profile("acc-1").to_string()).unwrap();
        let mut who = said(Some("before@example.com"));
        put_right(&harness, &mut who).await;
        assert_eq!(
            (who.email.as_deref(), &*who.label, who.organization),
            (Some("p@example.com"), "Claude Pro", None)
        );
        let mut who = said(Some("P@example.com"));
        put_right(&harness, &mut who).await;
        assert_eq!(who, said(Some("P@example.com")), "the same account");
        std::fs::write(&file, profile("acc-0").to_string()).unwrap();
        // One that said no email is not said to be a different account's.
        let mut who = said(None);
        put_right(&harness, &mut who).await;
        assert_eq!(who, said(None));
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
            id: "unknown".into(),
            of: None,
            cli: None,
            ..harness
        };
        assert_eq!(self::read(&other).await, None);
    }

    /// A sign-in that was cancelled, or failed, leaves the one there was, and
    /// what its turns said of its limits (#5566).
    #[tokio::test]
    async fn only_a_new_sign_in_forgets_that_the_account_was_refused() {
        let home = tempfile::tempdir().unwrap();
        let signs_in = |renews: &str| {
            let oauth = serde_json::json!({ "claudeAiOauth": {
                "accessToken": "at", "refreshToken": renews, "accountUuid": "acc-1" } });
            std::fs::write(home.path().join(".credentials.json"), oauth.to_string()).unwrap();
            digest(Some(renews))
        };
        let mut entry = Harnesses::known().find("claude").unwrap();
        let folder = home.path().display().to_string();
        entry.env.insert("CLAUDE_CONFIG_DIR".into(), folder);
        let harnesses = Harnesses::new(vec![entry]);
        let accounts = Accounts::new(harnesses.clone());
        let out = || {
            harnesses
                .refusals()
                .out(&["claude"], None, |_| None)
                .is_some()
        };
        let before = signs_in("rt-1");
        harnesses
            .at_work("claude")
            .refused(crate::Limit::Window, None);
        accounts.kept_then("claude", before, async {}).await;
        assert!(out(), "the same sign-in");
        signs_in("rt-2");
        accounts.kept_then("claude", before, async {}).await;
        assert!(!out(), "a new one");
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

    #[tokio::test]
    async fn another_login_than_the_kept_one_is_said_with_the_one_it_was() {
        let home = tempfile::tempdir().unwrap();
        claude_in(home.path(), "acc-2", "rt-2");
        let mut harness = entry("c3", "claude", "CLAUDE_CONFIG_DIR", home.path());
        let was = Login {
            id: "acc-1".into(),
            email: Some("p@example.com".into()),
        };
        harness.login = Some(was.clone());
        assert_eq!(read(&harness).await.unwrap().was, Some(was));

        // The kept login in its folder, or no sign-in at all, is no other.
        claude_in(home.path(), "acc-1", "rt-1");
        assert_eq!(read(&harness).await.unwrap().was, None);
        std::fs::remove_file(home.path().join(".credentials.json")).unwrap();
        assert_eq!(read(&harness).await.unwrap().was, None);
    }

    #[tokio::test]
    async fn two_folders_with_one_sign_in_are_each_others_copies_and_a_new_sign_in_is_not() {
        let (one, two, three) = (
            tempfile::tempdir().unwrap(),
            tempfile::tempdir().unwrap(),
            tempfile::tempdir().unwrap(),
        );
        claude_in(one.path(), "acc-1", "rt-same");
        claude_in(two.path(), "acc-1", "rt-same");
        claude_in(three.path(), "acc-1", "rt-own");
        let c1 = entry("c1", "claude", "CLAUDE_CONFIG_DIR", one.path());
        let c2 = entry("c2", "claude", "CLAUDE_CONFIG_DIR", two.path());
        let c3 = entry("c3", "claude", "CLAUDE_CONFIG_DIR", three.path());

        let said = read_all(&[&c1, &c2, &c3]).await;
        let copies: Vec<_> = said.iter().map(|one| one.copies.clone()).collect();
        assert_eq!(
            copies,
            [vec!["c2".to_owned()], vec!["c1".to_owned()], vec![]]
        );
        let words = serde_json::to_string(&said).unwrap();
        assert!(!words.contains("rt-"), "{words}");
    }
}
