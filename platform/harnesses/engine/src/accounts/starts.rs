//! Where a new Task starts now (ADR 0093, decision 7; ADR 0167, decision
//! 5): the default, or the fallback while the default is out and the
//! fallback has room and a sign-in. The engine says it, and the window,
//! the CLI and an Agent read it; none works it out.

use super::AccountList;
use crate::model::Limits;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Where a new Task starts as of the machine's log's position `at`: a
/// window reads it again on a change of the Accounts, their limits or a
/// sign-in after it, and as a minute passes.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "harnesses/")]
pub struct StartsOnNow {
    #[ts(type = "number")]
    pub at: i64,
    /// None while no Account is on.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub starts: Option<StartsOn>,
}

/// Where a new Task starts, and why.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "harnesses/")]
pub struct StartsOn {
    /// The entry it starts on.
    pub id: String,
    /// The default it would start on.
    pub default: String,
    /// The default is out: a limit window of it spent, or signed out.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub out: Option<Out>,
    /// It starts on the fallback, the default being out.
    pub fallback: bool,
}

/// Why the default is out.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "harnesses/")]
pub struct Out {
    /// When it has room again, in ms since the epoch: the last of its
    /// spent windows' resets; none when one of them says none.
    #[ts(optional, type = "number")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub until: Option<i64>,
    /// Its folder keeps no sign-in.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub signed_out: bool,
}

/// When `limits` are out, a window of them spent: the last of their spent
/// windows' resets, or none when one says none. Not out: none. A window
/// whose reset passed reads as empty already ([`crate::limits`]).
fn spent(limits: Option<&Limits>) -> Option<Option<i64>> {
    let spent: Vec<_> = (limits?.windows.iter())
        .filter(|window| window.used >= 100.0)
        .collect();
    if spent.is_empty() {
        return None;
    }
    let resets: Option<Vec<i64>> = spent.iter().map(|window| window.resets_at).collect();
    Some(resets.and_then(|resets| resets.into_iter().max()))
}

/// Where a new Task starts among `list`'s entries, by its default and
/// fallback, as `limits` were last read and `signed_in` says of an entry:
/// `Some(false)` when its folder keeps no sign-in, none when not known. A
/// fallback with no sign-in, or out too, is no fallback.
pub(super) fn starts_on(
    list: &AccountList,
    limits: &[Limits],
    signed_in: impl Fn(&str) -> Option<bool>,
) -> Option<StartsOn> {
    let default = list.default.clone()?;
    let of = |id: &str| limits.iter().find(|one| one.harness == id);
    let until = spent(of(&default));
    let signed_out = signed_in(&default) == Some(false);
    let out = (until.is_some() || signed_out).then(|| Out {
        until: until.flatten(),
        signed_out,
    });
    let base = StartsOn {
        id: default.clone(),
        default,
        out,
        fallback: false,
    };
    if base.out.is_none() {
        return Some(base);
    }
    match &list.fallback {
        Some(fallback) if signed_in(fallback) == Some(true) && spent(of(fallback)).is_none() => {
            Some(StartsOn {
                id: fallback.clone(),
                fallback: true,
                ..base
            })
        }
        _ => Some(base),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{LimitWindow, WindowKind};

    fn list(default: Option<&str>, fallback: Option<&str>) -> AccountList {
        AccountList {
            at: 0,
            accounts: vec![],
            available: vec![],
            setup_notes: Default::default(),
            harnesses: vec![],
            default: default.map(Into::into),
            fallback: fallback.map(Into::into),
            elsewhere: vec![],
            machines: vec![],
            omarchy: vec![],
        }
    }

    fn limits(id: &str, used: f64, resets_at: Option<i64>) -> Limits {
        Limits {
            harness: id.into(),
            windows: vec![LimitWindow {
                id: "week".into(),
                kind: WindowKind::Weekly,
                label: "Weekly".into(),
                used,
                resets_at,
                lasts: None,
            }],
            ..Limits::default()
        }
    }

    #[test]
    fn a_new_task_starts_on_the_fallback_only_while_the_default_is_out() {
        let both = list(Some("work"), Some("home"));
        let signed = |_: &str| Some(true);
        let room = [limits("work", 40.0, Some(9)), limits("home", 10.0, None)];
        let starts = starts_on(&both, &room, signed).unwrap();
        assert_eq!(
            (starts.id.as_str(), starts.out, starts.fallback),
            ("work", None, false)
        );

        let out = [limits("work", 100.0, Some(9)), limits("home", 10.0, None)];
        let starts = starts_on(&both, &out, signed).unwrap();
        assert_eq!((starts.id.as_str(), starts.fallback), ("home", true));
        assert_eq!(starts.out.unwrap().until, Some(9));

        // A fallback out too, or with no sign-in, is none.
        let both_out = [limits("work", 100.0, Some(9)), limits("home", 100.0, None)];
        assert_eq!(starts_on(&both, &both_out, signed).unwrap().id, "work");
        let home_out = |id: &str| Some(id != "home");
        assert_eq!(starts_on(&both, &out, home_out).unwrap().id, "work");
        // Not known to be signed in is no fallback either.
        assert_eq!(starts_on(&both, &out, |_| None).unwrap().id, "work");
    }

    #[test]
    fn a_default_signed_out_is_out_and_none_is_no_start() {
        let both = list(Some("work"), Some("home"));
        let starts = starts_on(&both, &[], |id| Some(id != "work")).unwrap();
        assert_eq!(starts.id, "home");
        assert!(starts.out.unwrap().signed_out);
        assert_eq!(starts_on(&list(None, None), &[], |_| Some(true)), None);
    }
}
