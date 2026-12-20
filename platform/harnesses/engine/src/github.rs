//! The Person's GitHub token, for the Harnesses' programs of a Project
//! the Person said they trust (ADR 0083): `gh` keeps it in the system's
//! keyring, which the fence keeps out of their reach, so it goes to them
//! as `GH_TOKEN`. A Project's programs get no GitHub token in any other,
//! not even one in the engine's own environment ([`credentials`]).
//!
//! It is read where gh keeps it, with no `gh` run on Linux
//! ([`banda_system::gh`]), and kept a while: a Harness that starts again
//! gets the same, and a read that fails keeps the last.
//!
//! A Person may keep a token of their own beside it (ADR 0179, decisions
//! 18 and 21; #2950): in the machine's secrets, under their id, read back by
//! nothing yet.

use crate::Credentials;
use crate::accounts::secrets::{Kept, Secrets, reader};
use banda_kernel::{PersonId, Refusal};
use banda_system::gh::GITHUB;
use schemars::JsonSchema;
use serde::Deserialize;
use ts_rs::TS;

/// The variable `gh` and GitHub's tools read a token from.
pub const VARIABLE: &str = "GH_TOKEN";

/// Every variable `gh` and git's helpers read a GitHub token from.
const VARIABLES: [&str; 4] = [
    VARIABLE,
    "GITHUB_TOKEN",
    "GH_ENTERPRISE_TOKEN",
    "GITHUB_ENTERPRISE_TOKEN",
];

/// What a Harness's process for a Project gets of the Person's GitHub
/// credentials: their token, where they said they trust the Project, else
/// none.
pub async fn credentials(trust_said: bool) -> Credentials {
    if !trust_said {
        return Credentials {
            unset: VARIABLES.map(str::to_owned).into(),
            ..Credentials::default()
        };
    }
    let set = token().await.map(|token| (VARIABLE.to_owned(), token));
    Credentials {
        set: set.into_iter().collect(),
        ..Credentials::default()
    }
}

/// The token `gh` is signed in with for github.com: none without `gh`,
/// signed out, or its keyring locked or not read.
pub async fn token() -> Option<String> {
    banda_system::gh::token(GITHUB).await.ok()
}

/// Keeps `token` as if `gh` had said it now: for a test, on a machine
/// whose `gh` says what it says.
pub fn keep(token: Option<String>) {
    banda_system::gh::keep(GITHUB, token);
}

/// A GitHub token a Person keeps of their own. The window never reads it
/// back.
#[derive(Deserialize, TS, JsonSchema)]
#[serde(deny_unknown_fields)]
#[ts(export, export_to = "harnesses/")]
pub struct GithubToken {
    pub token: String,
}

/// The name in the machine's secrets of the token `person` keeps: with a
/// dot, which no Account's ID has, so it is never an Account's key.
pub(crate) fn own(person: PersonId) -> String {
    format!("github.{person}")
}

/// Keeps `token` as `person`'s own, or replaces theirs: as typed, never
/// a reference another program reads on this machine.
pub(crate) async fn keep_own(
    secrets: &Secrets,
    person: PersonId,
    token: &str,
) -> Result<Kept, Refusal> {
    if reader(token.trim()).is_some() {
        return Err(Refusal::invalid(
            "A GitHub token is kept as it is typed: give the token, not where it is kept.",
        ));
    }
    secrets.put(&own(person), token).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn a_project_not_said_trusted_starts_without_any_github_token() {
        let untrusted = credentials(false).await;
        assert!(untrusted.set.is_empty());
        for variable in VARIABLES {
            assert!(untrusted.unset.iter().any(|unset| unset == variable));
        }
        keep(Some("t".to_owned()));
        let trusted = credentials(true).await;
        assert_eq!(trusted.set.get(VARIABLE).map(String::as_str), Some("t"));
        assert!(trusted.unset.is_empty());
    }

    /// A Person's own token is kept, replaced and let go of, theirs alone:
    /// another Person keeps none by it.
    #[tokio::test]
    async fn a_persons_own_token_is_kept_replaced_and_let_go_of() {
        let root = tempfile::tempdir().unwrap();
        let secrets = Secrets::with_keyring("banda-test", root.path().join("secrets"), None);
        let (ann, bob) = (PersonId::new(), PersonId::new());
        assert!(!secrets.has(&own(ann)).await.unwrap());
        assert!(
            keep_own(&secrets, ann, " ").await.is_err(),
            "an empty one is none"
        );
        let elsewhere = keep_own(&secrets, ann, "pass:work/github").await;
        assert!(elsewhere.is_err(), "a reference is none");
        keep_own(&secrets, ann, "ghp_one").await.unwrap();
        keep_own(&secrets, ann, "ghp_two").await.unwrap();
        assert_eq!(secrets.get(&own(ann)).await.unwrap(), "ghp_two");
        assert!(secrets.has(&own(ann)).await.unwrap());
        assert!(!secrets.has(&own(bob)).await.unwrap());
        secrets.forget(&own(ann)).await.unwrap();
        assert!(!secrets.has(&own(ann)).await.unwrap());
    }
}
