//! The logins of the Person's other machines (ADR 0174): what this
//! machine says it holds in the network's log, and what the others say
//! that it lacks, of Harnesses it runs.

use super::sign_ins::{AccountSignIn, Login};
use crate::model::{AccountKind, HarnessView, Icon};
use banda_network::{MachineLogins, SaidLogin};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// A login another machine of the Person's holds and this one does not:
/// signed in here, it is that login here too.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "harnesses/")]
pub struct LoginElsewhere {
    /// The Harness, as its accounts' `harness` says it.
    pub harness: String,
    pub login: Login,
    /// What its Account is called there, as the first of `on` says, and
    /// the letters of its emblem there.
    pub name: String,
    pub mark: String,
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<Icon>,
    pub colour: u8,
    /// The machines that hold it, by the names the Person reads them by.
    pub on: Vec<String>,
}

/// Where else an Account's login is held, among the machines of the
/// Person's network (ADR 0174): Settings says it under the Account.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "harnesses/")]
pub struct AccountMachines {
    /// The Account's ID on this machine.
    pub account: String,
    /// The other machines signed in as its login, by their names.
    pub on: Vec<String>,
    /// The other machines that are not.
    pub not_on: Vec<String>,
}

/// Whether two machines say one login: one account at one Harness.
fn same(a: &SaidLogin, b: &SaidLogin) -> bool {
    a.harness == b.harness && a.id == b.id
}

/// An Account of this machine's by its ID, and the login it holds.
pub(super) type Mine = (String, SaidLogin);

/// The logins of plans this machine holds, as `sign_ins` read them, each
/// with its Account of `accounts`: a key or a gateway is no login another
/// machine signs in as. `named_at` says when each Account was named.
pub(super) fn said(
    accounts: &[HarnessView],
    sign_ins: &[AccountSignIn],
    named_at: impl Fn(&str) -> i64,
) -> Vec<Mine> {
    (sign_ins.iter())
        .filter_map(|one| {
            let login = one.login.as_ref()?;
            let account = (accounts.iter())
                .find(|view| view.id == one.account && view.kind == AccountKind::Subscription)?;
            let said = SaidLogin {
                harness: account.harness.clone(),
                id: login.id.clone(),
                email: login.email.clone(),
                name: account.name.clone(),
                mark: account.mark.clone(),
                icon: account.icon.map(Icon::word),
                colour: account.colour,
                named_at: named_at(&account.id),
            };
            Some((account.id.clone(), said))
        })
        .collect()
}

/// What the Person called a login and drew it as, which goes with it to
/// every machine that holds it (ADR 0174, decision 5): the letters and
/// the colour are each machine's own.
fn named(login: &SaidLogin) -> (&str, Option<&str>) {
    (&login.name, login.icon.as_deref())
}

/// The icon a machine says, where this one knows it.
pub(super) fn icon_of(login: &SaidLogin) -> Option<Icon> {
    let icon = login.icon.as_deref()?;
    serde_json::from_value(icon.into()).ok()
}

/// What the other machines of `held` call `login`, the latest naming
/// first: of two at one time, one by the name itself, so every machine
/// picks the same.
fn newest<'a>(login: &SaidLogin, held: &'a [MachineLogins]) -> Option<&'a SaidLogin> {
    (held.iter().filter(|one| !one.here))
        .flat_map(|one| &one.logins)
        .filter(|other| same(other, login))
        .max_by_key(|other| (other.named_at, named(other)))
}

/// The Accounts of `mine` another machine of `held` named later than this
/// one, each with the login as that machine says it: the last name the
/// Person gave a login is its name everywhere. Of two named at one time
/// the name itself says which, and of one name no icon follows another:
/// a machine that could not draw the icon says the name so. One Account
/// for a login, and none for a name another Account of `accounts` has
/// here already, which stays the Person's to settle.
pub(super) fn renamed(
    accounts: &[HarnessView],
    mine: &[Mine],
    held: &[MachineLogins],
) -> Vec<Mine> {
    (mine.iter().enumerate())
        .filter_map(|(at, (account, login))| {
            let other = newest(login, held)?;
            let later =
                other.named_at > 0 && (other.named_at, &other.name) > (login.named_at, &login.name);
            let first = !mine[..at].iter().any(|(_, one)| same(one, login));
            let taken = (accounts.iter())
                .any(|one| one.id != *account && one.name.eq_ignore_ascii_case(&other.name));
            (later && first && named(other) != named(login) && !taken)
                .then(|| (account.clone(), other.clone()))
        })
        .collect()
}

/// Where else each Account of `mine` that is one of `accounts` still is
/// signed in, among the other machines of `held`, and where not: none
/// while no other machine says its logins. One that says none is in
/// neither list: an engine from before ADR 0174 says none either, and
/// "not on it" would be a guess.
pub(super) fn machines(
    accounts: &[HarnessView],
    mine: &[Mine],
    held: &[MachineLogins],
) -> Vec<AccountMachines> {
    let others: Vec<&MachineLogins> = (held.iter())
        .filter(|one| !one.here && !one.logins.is_empty())
        .collect();
    if others.is_empty() {
        return Vec::new();
    }
    (mine.iter())
        .filter(|(account, _)| accounts.iter().any(|one| one.id == *account))
        .map(|(account, login)| {
            let (on, not_on): (Vec<_>, Vec<_>) =
                (others.iter()).partition(|one| one.logins.iter().any(|other| same(other, login)));
            let names =
                |all: Vec<&&MachineLogins>| all.iter().map(|one| one.machine.clone()).collect();
            AccountMachines {
                account: account.clone(),
                on: names(on),
                not_on: names(not_on),
            }
        })
        .collect()
}

/// The logins the other machines of `held` say that this one, `here`
/// among them, does not, of a Harness one of `accounts` is an account of:
/// each once, with every machine that holds it.
pub(super) fn elsewhere(accounts: &[HarnessView], held: &[MachineLogins]) -> Vec<LoginElsewhere> {
    let here: Vec<&SaidLogin> = (held.iter().filter(|one| one.here))
        .flat_map(|one| &one.logins)
        .collect();
    let mut found: Vec<(SaidLogin, Vec<String>)> = Vec::new();
    for machine in held.iter().filter(|one| !one.here) {
        for login in &machine.logins {
            let run = accounts.iter().any(|one| one.harness == login.harness);
            if !run || here.iter().any(|one| same(one, login)) {
                continue;
            }
            match found.iter_mut().find(|(one, _)| same(one, login)) {
                Some((_, on)) => on.push(machine.machine.clone()),
                None => found.push((login.clone(), vec![machine.machine.clone()])),
            }
        }
    }
    (found.into_iter())
        .map(|(login, on)| LoginElsewhere {
            icon: icon_of(&login),
            harness: login.harness,
            login: Login {
                id: login.id,
                email: login.email,
            },
            name: login.name,
            mark: login.mark,
            colour: login.colour,
            on,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn account(id: &str, harness: &str) -> HarnessView {
        HarnessView {
            id: id.into(),
            name: id.to_uppercase(),
            short: id.into(),
            enabled: true,
            command: vec![],
            env: vec![],
            harness: harness.into(),
            kind: AccountKind::Subscription,
            mark: id[..1].into(),
            icon: Some(Icon::Work),
            colour: 2,
            sessions: harness.into(),
        }
    }

    fn login(harness: &str, id: &str) -> SaidLogin {
        SaidLogin {
            harness: harness.into(),
            id: id.into(),
            email: Some(format!("{id}@example.com")),
            name: id.to_uppercase(),
            mark: id[..1].into(),
            icon: Some("work".into()),
            colour: 2,
            named_at: 0,
        }
    }

    fn machine(name: &str, here: bool, logins: Vec<SaidLogin>) -> MachineLogins {
        MachineLogins {
            machine: name.into(),
            here,
            logins,
        }
    }

    #[test]
    fn a_machine_says_the_logins_its_accounts_hold_with_their_names() {
        let key = HarnessView {
            kind: AccountKind::Api,
            ..account("key", "claude")
        };
        let accounts = [account("c1", "claude"), account("codex", "codex"), key];
        let signed = |account: &str, id: Option<&str>| AccountSignIn {
            account: account.into(),
            login: id.map(|id| Login {
                id: id.into(),
                email: Some(format!("{id}@example.com")),
            }),
            ends: None,
            was: None,
            copies: vec![],
        };
        let sign_ins = [
            signed("c1", Some("c1")),
            signed("codex", None),
            signed("gone", Some("x")),
            signed("key", Some("console")),
        ];
        let mine = said(&accounts, &sign_ins, |_| 0);
        assert_eq!(mine, [("c1".to_owned(), login("claude", "c1"))]);

        // Under an Account, the other machines that hold its login and
        // those that do not; none while the machine is alone.
        let held = [
            machine("arc", true, vec![login("claude", "c1")]),
            machine("m1pro", false, vec![login("claude", "c1")]),
            machine("devbox", false, vec![login("claude", "other")]),
        ];
        let found = machines(&accounts, &mine, &held);
        assert_eq!(found.len(), 1);
        assert_eq!(
            (&*found[0].account, &found[0].on),
            ("c1", &vec!["m1pro".to_owned()])
        );
        assert_eq!(found[0].not_on, ["devbox"]);
        assert!(machines(&accounts, &mine, &held[..1]).is_empty());
        // A machine that says no login is in neither list, and an Account
        // that is gone has no line.
        let quiet = [held[0].clone(), machine("old", false, vec![])];
        assert!(machines(&accounts, &mine, &quiet).is_empty());
        assert!(machines(&accounts[1..], &mine, &held).is_empty());
    }

    #[test]
    fn the_last_name_the_person_gave_a_login_is_its_name_on_every_machine() {
        let accounts = [account("c1", "claude"), account("c2", "claude")];
        let called = |name: &str, named_at: i64| SaidLogin {
            name: name.into(),
            named_at,
            ..login("claude", "c1")
        };
        let mine = |login: SaidLogin| vec![("c1".to_owned(), login)];
        let there = |login: SaidLogin| [machine("m1pro", false, vec![login])];
        let follows = |ours: SaidLogin, theirs: SaidLogin| {
            let found = renamed(&accounts, &mine(ours), &there(theirs.clone()));
            assert!(
                found
                    .iter()
                    .all(|one| *one == ("c1".to_owned(), theirs.clone()))
            );
            !found.is_empty()
        };

        // The one named later is its name: here, or there.
        assert!(!follows(called("Ours", 9), called("Theirs", 7)));
        assert!(follows(called("Ours", 4), called("Theirs", 7)));
        // One never named on purpose takes the network's name, and none
        // follows it.
        assert!(follows(called("Claude", 0), called("Theirs", 7)));
        assert!(!follows(called("Ours", 0), called("Claude", 0)));
        // Named at one time, the name says which, on both machines; and
        // of one name, no icon follows the other.
        assert!(follows(called("A", 7), called("B", 7)));
        assert!(!follows(called("B", 7), called("A", 7)));
        let drawn = SaidLogin {
            icon: Some("team".into()),
            ..called("A", 7)
        };
        assert!(!follows(called("A", 7), drawn.clone()));
        assert!(follows(called("A", 5), drawn));
        // A name another Account has here is not taken.
        assert!(!follows(called("Ours", 4), called("c2", 7)));
        // Two Accounts of one login: the first takes the name.
        let two = [
            mine(called("Ours", 4)),
            vec![("c2".to_owned(), called("C2", 0))],
        ]
        .concat();
        let found = renamed(&accounts, &two, &there(called("Theirs", 7)));
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].0, "c1");
    }

    #[test]
    fn the_logins_elsewhere_are_those_this_machine_lacks_of_harnesses_it_runs() {
        let accounts = [account("c1", "claude")];
        let held = [
            machine("arc", true, vec![login("claude", "work")]),
            machine(
                "m1pro",
                false,
                vec![
                    login("claude", "work"),
                    login("claude", "home"),
                    login("codex", "x"),
                ],
            ),
            machine("devbox", false, vec![login("claude", "home")]),
        ];
        let found = elsewhere(&accounts, &held);
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].login.id, "home");
        assert_eq!(found[0].on, ["m1pro", "devbox"]);
        assert_eq!(found[0].icon, Some(Icon::Work));
        // No network: nothing elsewhere.
        assert!(elsewhere(&accounts, &[]).is_empty());
    }
}
