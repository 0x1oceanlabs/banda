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
//! 18 and 21; #2950): in the machine's secrets, under their id. The turns
//! that work for them get it in place of the machine's, and no other's do
//! ([`credentials`], its one reader).

use crate::accounts::secrets::{Kept, Secrets, reader};
use crate::{Credentials, Harnesses};
use banda_kernel::{Code, PersonId, Refusal};
use banda_system::gh::GITHUB;
use schemars::JsonSchema;
use serde::Deserialize;
use std::hash::{Hash, Hasher};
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

/// Said to everyone in the Task, so it names no reader as theirs.
pub(crate) const UNREAD: &str = "The GitHub sign-in of the person this Agent works for could not be read, so the Agent did not start. They need to connect GitHub again in Banda, then send the message again.";
/// The same, where the keyring it is in did not give it.
const LOCKED: &str = "The GitHub sign-in of the person this Agent works for could not be read, so the Agent did not start. Unlock this machine's keyring, then send the message again.";

/// What a Harness's process for a Project gets of GitHub's credentials, for
/// work of `person`: where the Person said they trust the Project, the
/// token that is theirs ([`holder`]), else none. Refused where a token
/// `person` keeps cannot be read: they chose not to work with the machine's.
pub async fn credentials(
    harnesses: &Harnesses,
    trust_said: bool,
    person: Option<PersonId>,
) -> Result<Credentials, Refusal> {
    if let Some(kept) = keeping(harnesses, trust_said, person) {
        let (secrets, person) = (&kept.secrets, kept.person);
        let token = secrets.get(&own(person)).await.map_err(|refused| {
            tracing::warn!(%person, why = %refused.message, "a Person's GitHub token was not read");
            let gone = refused.code == Code::NotFound && !secrets.awaits_keyring();
            Refusal::conflict(if gone { UNREAD } else { LOCKED })
        })?;
        // The engine's own environment may have the machine's under the
        // other names.
        return Ok(Credentials {
            set: [(VARIABLE.to_owned(), token)].into(),
            unset: VARIABLES[1..].iter().map(|&name| name.to_owned()).collect(),
            kept: Some(kept),
        });
    }
    if !trust_said {
        return Ok(Credentials {
            unset: VARIABLES.map(str::to_owned).into(),
            ..Credentials::default()
        });
    }
    let set = token().await.map(|token| (VARIABLE.to_owned(), token));
    Ok(Credentials {
        set: set.into_iter().collect(),
        ..Credentials::default()
    })
}

/// Whose own token work of `person` holds: theirs, where they keep one and
/// the Project gets any; none for the machine's, which is all others' (ADR
/// 0179, decision 18).
pub fn holder(
    harnesses: &Harnesses,
    trust_said: bool,
    person: Option<PersonId>,
) -> Option<PersonId> {
    keeping(harnesses, trust_said, person).map(|kept| kept.person)
}

/// A token a Person keeps of their own, as it was kept when it was asked
/// for: with no value. One kept anew, after they let go of it, is another.
#[derive(Clone)]
pub(crate) struct Keeping {
    secrets: Secrets,
    pub(crate) person: PersonId,
    note: String,
}

impl PartialEq for Keeping {
    fn eq(&self, other: &Keeping) -> bool {
        (self.person, &self.note) == (other.person, &other.note)
    }
}

impl Eq for Keeping {}

impl Hash for Keeping {
    fn hash<H: Hasher>(&self, state: &mut H) {
        (self.person, &self.note).hash(state);
    }
}

impl Keeping {
    /// Whether its Person let go of it since, also where they keep another
    /// by now; one that only replaced it is the same keeping.
    pub(crate) fn let_go(&self) -> bool {
        self.secrets.noted(&own(self.person)).as_ref() != Some(&self.note)
    }
}

/// [`holder`]'s keeping of it.
fn keeping(harnesses: &Harnesses, trust_said: bool, person: Option<PersonId>) -> Option<Keeping> {
    let (secrets, person) = harnesses.secrets().zip(person)?;
    let note = trust_said.then(|| secrets.noted(&own(person))).flatten()?;
    Some(Keeping {
        secrets,
        person,
        note,
    })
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
fn own(person: PersonId) -> String {
    format!("github.{person}")
}

/// Whether `person` keeps a token of their own.
pub(crate) fn keeps(secrets: &Secrets, person: PersonId) -> bool {
    secrets.noted(&own(person)).is_some()
}

/// Keeps `token` as `person`'s own, or replaces theirs: as typed, never
/// a reference another program reads on this machine.
pub async fn keep_own(secrets: &Secrets, person: PersonId, token: &str) -> Result<Kept, Refusal> {
    if reader(token.trim()).is_some() {
        return Err(Refusal::invalid(
            "A GitHub token is kept as it is typed: give the token, not where it is kept.",
        ));
    }
    secrets.put(&own(person), token).await
}

/// Lets go of the token `person` keeps: from now they work with the
/// machine's, also where a keyring keeps theirs a while more. A process
/// that holds it goes once it has nothing to do ([`crate::hosts`]).
pub async fn forget_own(secrets: &Secrets, person: PersonId) -> Result<(), Refusal> {
    secrets.forget(&own(person)).await
}

/// As [`forget_own`], for one who is no member here any more, with no one
/// to wait for it: also a token the keyring is still taking.
pub(crate) fn let_go_own(secrets: &Secrets, person: PersonId) {
    secrets.goes(&own(person));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn a_project_not_said_trusted_starts_without_any_github_token() {
        let none = Harnesses::default();
        let untrusted = credentials(&none, false, None).await.unwrap();
        assert!(untrusted.set.is_empty());
        for variable in VARIABLES {
            assert!(untrusted.unset.iter().any(|unset| unset == variable));
        }
        keep(Some("t".to_owned()));
        let trusted = credentials(&none, true, None).await.unwrap();
        assert_eq!(trusted.set.get(VARIABLE).map(String::as_str), Some("t"));
        assert!(trusted.unset.is_empty());
    }

    /// Work of a Person who keeps a token of their own gets theirs, with no
    /// other in its environment; everyone else's gets the machine's, and
    /// Banda's own calls to GitHub do.
    #[tokio::test]
    async fn a_persons_own_token_goes_to_their_work_alone() {
        let root = tempfile::tempdir().unwrap();
        let secrets = Secrets::with_keyring("banda-test", root.path().join("secrets"), None);
        let harnesses = Harnesses::default();
        harnesses.secrets_in(secrets.clone());
        keep(Some("t".to_owned()));
        let (ann, bob) = (PersonId::new(), PersonId::new());
        let given = async |person, trust_said| {
            let given = credentials(&harnesses, trust_said, person).await.unwrap();
            (given.set.get(VARIABLE).cloned(), given.of())
        };
        let machines = (Some("t".to_owned()), None);
        assert_eq!(given(Some(ann), true).await, machines, "she keeps none");
        keep_own(&secrets, ann, "ghp_ann").await.unwrap();
        let anns = (Some("ghp_ann".to_owned()), Some(ann));
        assert_eq!(given(Some(ann), true).await, anns);
        let left = credentials(&harnesses, true, Some(ann))
            .await
            .unwrap()
            .unset;
        assert_eq!(left, VARIABLES[1..], "no other token is left beside it");
        for other in [Some(bob), None] {
            assert_eq!(given(other, true).await, machines);
        }
        assert_eq!(token().await.as_deref(), Some("t"), "Banda's own calls");
        assert_eq!(given(Some(ann), false).await, (None, None), "not trusted");

        // One that cannot be read is said so: never the machine's instead.
        std::fs::remove_file(root.path().join("secrets").join(own(ann))).unwrap();
        let unread = credentials(&harnesses, true, Some(ann)).await.unwrap_err();
        assert_eq!(unread.message, UNREAD);
        forget_own(&secrets, ann).await.unwrap();
        assert_eq!(given(Some(ann), true).await, machines);
    }

    /// One a locked keyring does not give is not lost: its turn says to
    /// unlock it, not to sign in again. Let go of, it is so at once, though
    /// an older call still waits at the keyring's prompt.
    #[tokio::test]
    async fn a_token_in_a_locked_keyring_is_said_so_and_let_go_of_at_once() {
        use crate::accounts::secrets::tests::{Prompts, refused};
        let root = tempfile::tempdir().unwrap();
        let (folder, keyring) = (root.path().join("secrets"), Prompts::new());
        let secrets = Secrets::with_keyring("banda-test", folder, Some(keyring.clone()));
        let harnesses = Harnesses::default();
        harnesses.secrets_in(secrets.clone());
        let ann = PersonId::new();
        keep_own(&secrets, ann, "ghp_ann").await.unwrap();
        keyring.dismiss(&own(ann));
        let unread = credentials(&harnesses, true, Some(ann)).await.unwrap_err();
        assert_eq!(unread.message, LOCKED);
        let unlock = keyring.lock(&own(ann));
        refused(secrets.get(&own(ann))).await;
        assert_eq!(holder(&harnesses, true, Some(ann)), Some(ann));
        refused(forget_own(&secrets, ann)).await;
        assert_eq!(holder(&harnesses, true, Some(ann)), None);
        drop(unlock);
    }

    /// A token a locked keyring is still taking is let go of too, once it
    /// is unlocked, and nothing is marked for one who kept none (#4643).
    #[tokio::test]
    async fn a_token_still_being_kept_is_let_go_of_too() {
        use crate::accounts::secrets::tests::{Prompts, refused};
        let root = tempfile::tempdir().unwrap();
        let (folder, keyring) = (root.path().join("secrets"), Prompts::new());
        let secrets = Secrets::with_keyring("banda-test", folder, Some(keyring.clone()));
        let (ann, bob) = (PersonId::new(), PersonId::new());
        let unlock = keyring.lock(&own(ann));
        refused(keep_own(&secrets, ann, "ghp_ann")).await;
        assert!(!keeps(&secrets, ann));
        let_go_own(&secrets, bob);
        let_go_own(&secrets, ann);
        let marked = std::fs::read_dir(root.path().join("keys-to-forget"));
        assert_eq!(marked.unwrap().count(), 1);
        drop(unlock);
        // In line after both.
        assert!(secrets.get(&own(ann)).await.is_err());
        assert!(!keeps(&secrets, ann));
    }

    /// Two Persons' tokens kept at one time in files each keep their own.
    #[tokio::test]
    async fn tokens_kept_at_once_never_mix() {
        let root = tempfile::tempdir().unwrap();
        let secrets = Secrets::with_keyring("banda-test", root.path().join("secrets"), None);
        let persons: Vec<_> = (0..16).map(|_| PersonId::new()).collect();
        let keeping = persons.iter().map(|person| {
            let (secrets, token) = (secrets.clone(), format!("ghp_{person}"));
            async move { keep_own(&secrets, *person, &token).await.unwrap() }
        });
        futures::future::join_all(keeping).await;
        for person in persons {
            let kept = secrets.get(&own(person)).await.unwrap();
            assert_eq!(kept, format!("ghp_{person}"));
        }
    }

    /// A Person's own token is kept, replaced and let go of, theirs alone:
    /// another Person keeps none by it.
    #[tokio::test]
    async fn a_persons_own_token_is_kept_replaced_and_let_go_of() {
        let root = tempfile::tempdir().unwrap();
        let secrets = Secrets::with_keyring("banda-test", root.path().join("secrets"), None);
        let (ann, bob) = (PersonId::new(), PersonId::new());
        assert!(!keeps(&secrets, ann));
        assert!(
            keep_own(&secrets, ann, " ").await.is_err(),
            "an empty one is none"
        );
        let elsewhere = keep_own(&secrets, ann, "pass:work/github").await;
        assert!(elsewhere.is_err(), "a reference is none");
        assert!(!keeps(&secrets, ann));
        keep_own(&secrets, ann, "ghp_one").await.unwrap();
        keep_own(&secrets, ann, "ghp_two").await.unwrap();
        assert_eq!(secrets.get(&own(ann)).await.unwrap(), "ghp_two");
        let harnesses = Harnesses::default();
        harnesses.secrets_in(secrets.clone());
        let two = credentials(&harnesses, true, Some(ann)).await.unwrap();
        keep_own(&secrets, ann, "ghp_three").await.unwrap();
        assert!(!two.let_go(), "only replaced");
        assert!(keeps(&secrets, ann) && !keeps(&secrets, bob));
        forget_own(&secrets, ann).await.unwrap();
        assert!(!keeps(&secrets, ann));
        assert!(!secrets.has(&own(ann)).await.unwrap());
        keep_own(&secrets, ann, "ghp_four").await.unwrap();
        assert!(two.let_go(), "let go of, though another is kept");
    }
}
