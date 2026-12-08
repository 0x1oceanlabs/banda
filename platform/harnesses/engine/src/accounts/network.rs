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

/// The logins of plans this machine holds, as `sign_ins` read them, each
/// with its Account of `accounts`: a key or a gateway is no login another
/// machine signs in as.
pub(super) fn said(accounts: &[HarnessView], sign_ins: &[AccountSignIn]) -> Vec<SaidLogin> {
    (sign_ins.iter())
        .filter_map(|one| {
            let login = one.login.as_ref()?;
            let account = (accounts.iter())
                .find(|view| view.id == one.account && view.kind == AccountKind::Subscription)?;
            Some(SaidLogin {
                harness: account.harness.clone(),
                id: login.id.clone(),
                email: login.email.clone(),
                name: account.name.clone(),
                mark: account.mark.clone(),
                icon: account.icon.map(Icon::word),
                colour: account.colour,
            })
        })
        .collect()
}

/// The logins the other machines of `held` say that this one, `here`
/// among them, does not, of a Harness one of `accounts` is an account of:
/// each once, with every machine that holds it.
pub(super) fn elsewhere(accounts: &[HarnessView], held: &[MachineLogins]) -> Vec<LoginElsewhere> {
    let same = |a: &SaidLogin, b: &SaidLogin| a.harness == b.harness && a.id == b.id;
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
            icon: (login.icon.as_deref()).and_then(|icon| serde_json::from_value(icon.into()).ok()),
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
        assert_eq!(said(&accounts, &sign_ins), [login("claude", "c1")]);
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
