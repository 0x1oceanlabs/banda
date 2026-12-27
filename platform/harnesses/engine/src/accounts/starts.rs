//! Where a new Task starts now (ADR 0093, decision 7; ADR 0167, decision
//! 5): the default, or the fallback while the default is out and the
//! fallback has room and a sign-in. An Account is out by its limits as last
//! read, and by a turn refused since ([`super::refused`]); by those of some
//! models only where a new Task on it starts on one (#5570). The engine says
//! it, and the window, the CLI and an Agent read it; none works it out.

use super::of_models::{Model, PickedModel, Runs};
use super::refused::Unusable;
use super::{AccountList, Accounts, answered, refused, sign_ins};
use crate::model::{AccountKind, AccountStop, LimitWindow, Limits};
use banda_kernel::{ModuleProject, PersonId};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;
use ts_rs::TS;

/// What a new Task is asked about before it starts.
#[derive(Default, Deserialize, TS, JsonSchema)]
#[serde(deny_unknown_fields)]
#[ts(export, export_to = "harnesses/")]
pub struct StartsOnAsk {
    /// The model its Person picked for it; none, and it starts on what
    /// each account's new Tasks do.
    #[ts(optional)]
    pub picked: Option<PickedModel>,
}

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
    /// The default is out: a limit window of it spent, a turn on it refused
    /// for its limit, or signed out.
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
    /// The account itself is stopped, whatever its windows have, as a turn
    /// on it was told. A window from before says it is out.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub account: Option<AccountStop>,
    /// Its folder keeps no sign-in.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub signed_out: bool,
}

impl Accounts {
    /// Where a new Task starts as of the log's position `at`, by the
    /// default, the fallback, their `limits` as last read and whether
    /// their folders keep a sign-in (ADR 0167, decision 5), and by the
    /// model it runs, as `asked` or as each starts one. It runs no
    /// program itself: while the default is out, what only a Harness says
    /// of its sign-in is asked behind it, where the caller `asks`.
    pub(crate) async fn starts_on(
        self: &Arc<Self>,
        project: &ModuleProject,
        at: i64,
        asked: &StartsOnAsk,
        limits: &[Limits],
        person: Option<PersonId>,
        asks: bool,
    ) -> StartsOnNow {
        let mut chain = chain(&self.list(at), person);
        let runs = |id: &String| self.harnesses.starting(id, asked.picked.as_ref());
        let runs: HashMap<_, _> = chain.iter().map(|id| (id.clone(), runs(id))).collect();
        // A model picked goes first where it is offered, then to the other
        // accounts of its Harness, and to another's once none has room.
        if let Some(picked) = &asked.picked {
            let instead = |id: &str| runs[id].as_ref().is_some_and(|runs| runs.instead);
            chain.sort_by_key(|id| (!self.harnesses.alike(id, &picked.harness), instead(id)));
        }
        let mut signed = Vec::new();
        for id in &chain {
            signed.push((id.clone(), self.signed_in(id).await));
        }
        let signed_in = |id: &str| {
            signed
                .iter()
                .find(|(one, _)| one == id)
                .and_then(|(_, is)| *is)
        };
        let refusals = self.harnesses.refusals();
        let whose = |id: &str| refused::whose(&self.harnesses, id);
        let refused = |one: &[&str], runs: Option<&Model>| refusals.out(one, runs, whose);
        let runs = |id: &str| runs[id].as_ref();
        let starts = starts_on(&chain, limits, refused, runs, signed_in);
        if asks && starts.as_ref().is_some_and(|starts| starts.out.is_some()) {
            self.ask_anew(project, &chain);
        }
        StartsOnNow { at, starts }
    }

    /// Asks each entry of `chain` that is due whether it is signed in
    /// ([`answered`]).
    fn ask_anew(self: &Arc<Self>, project: &ModuleProject, chain: &[String]) {
        let due: Vec<_> = (chain.iter())
            .filter_map(|id| self.harnesses.get(id).ok())
            .filter(|one| answered::only_asked(one) && self.answered.due(one))
            .collect();
        if due.is_empty() {
            return;
        }
        let (accounts, project) = (self.clone(), project.downgrade());
        tokio::spawn(async move {
            // One asked by the round before is due again where a sign-in
            // ended meanwhile.
            let _one = accounts.asking.lock().await;
            for harness in due {
                if !accounts.answered.due(&harness) {
                    continue;
                }
                let Some(project) = project.upgrade() else {
                    return;
                };
                // One that fails is kept as not known.
                let _ = accounts.account_in(&project, harness.id).await;
            }
        });
    }

    /// Whether entry `id`'s folder keeps a sign-in that has not ended, or
    /// its Harness said so of late: an account of a key or a gateway is;
    /// none when it is not known.
    async fn signed_in(&self, id: &str) -> Option<bool> {
        let entry = self.harnesses.find(id)?;
        if entry.kind != AccountKind::Subscription {
            return Some(true);
        }
        if answered::only_asked(&entry) {
            // That it is not signed in may be the want of a plan's sign-in
            // alone: whether it then works by a key it does not say.
            return self.answered.of(&entry).filter(|signed_in| *signed_in);
        }
        let held = sign_ins::held(&entry).await?;
        let now = banda_kernel::now_ms();
        Some(held.is_some_and(|held| held.ends.is_none_or(|ends| ends > now)))
    }
}

/// When `limits` are out for what `runs`, a window it counts in spent:
/// the last of their spent windows' resets, or none when one says none. Not
/// out: none. A window whose reset passed reads as empty already
/// ([`crate::limits`]). One of some models counts where what runs is not
/// known.
fn spent(limits: Option<&Limits>, runs: Option<&Runs>) -> Option<Option<i64>> {
    let counts = |window: &LimitWindow| {
        (window.models().zip(runs)).is_none_or(|(models, runs)| runs.meets(models))
    };
    let spent: Vec<_> = (limits?.windows.iter())
        .filter(|window| window.used >= 100.0 && counts(window))
        .collect();
    if spent.is_empty() {
        return None;
    }
    let resets: Option<Vec<i64>> = spent.iter().map(|window| window.resets_at).collect();
    Some(resets.and_then(|resets| resets.into_iter().max()))
}

/// Where a new Task starts on `chain`, its default first and the rest
/// in order, as `limits` were last read, `refused` says of the entries of
/// one subscription for what runs, `runs` says of a new Task on an entry,
/// where that is known, and `signed_in` says of an entry:
/// `Some(false)` when its folder keeps no sign-in, none when not known.
/// While the default is out, it starts on the first of the rest that has
/// a sign-in and room: one with none, or out too, is no fallback.
pub(super) fn starts_on<'a>(
    chain: &[String],
    limits: &[Limits],
    refused: impl Fn(&[&str], Option<&Model>) -> Option<Unusable>,
    runs: impl Fn(&str) -> Option<&'a Runs>,
    signed_in: impl Fn(&str) -> Option<bool>,
) -> Option<StartsOn> {
    let (default, rest) = chain.split_first()?;
    let of = |id: &String| {
        limits
            .iter()
            .find(|one| &one.harness == id || one.also.contains(id))
    };
    // Out by either, till the later of the times they say.
    let spent = |id: &String| -> Option<Unusable> {
        let limits = of(id);
        let mut one = vec![id.as_str()];
        if let Some(limits) = limits {
            one = vec![&limits.harness];
            one.extend(limits.also.iter().map(String::as_str));
        }
        let runs = runs(id);
        let model = runs.and_then(|runs| runs.model.as_ref());
        let (spent, refused) = (spent(limits, runs), refused(&one, model));
        let until = [spent, refused.map(|one| one.until)];
        Some(Unusable {
            until: until.into_iter().flatten().max()?,
            account: refused.and_then(|one| one.account),
        })
    };
    let spent_default = spent(default);
    let signed_out = signed_in(default) == Some(false);
    let out = (spent_default.is_some() || signed_out).then(|| Out {
        until: spent_default.and_then(|one| one.until),
        account: spent_default.and_then(|one| one.account),
        signed_out,
    });
    let base = StartsOn {
        id: default.clone(),
        default: default.clone(),
        out,
        fallback: false,
    };
    if base.out.is_none() {
        return Some(base);
    }
    let room = |id: &&String| signed_in(id) == Some(true) && spent(id).is_none();
    match rest.iter().find(room) {
        Some(fallback) => Some(StartsOn {
            id: fallback.clone(),
            fallback: true,
            ..base
        }),
        None => Some(base),
    }
}

/// The chain the new Tasks of `person` start on (ADR 0179, decision 18;
/// #2950): their own accounts that are on, then the machine's default and
/// fallback. A member chooses theirs by turning it on; with none of their
/// own, it is the machine's.
pub(super) fn chain(list: &AccountList, person: Option<PersonId>) -> Vec<String> {
    let own = (list.accounts.iter())
        .filter(|one| one.enabled && person.is_some() && one.person == person)
        .map(|one| one.id.clone());
    let machines = [&list.default, &list.fallback]
        .into_iter()
        .flatten()
        .cloned();
    own.chain(machines).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::WindowKind;

    /// [`super::starts_on`] with no turn refused.
    fn starts_on(
        chain: &[String],
        limits: &[Limits],
        signed_in: impl Fn(&str) -> Option<bool>,
    ) -> Option<StartsOn> {
        super::starts_on(chain, limits, |_, _| None, |_| None, signed_in)
    }

    fn chained(ids: &[&str]) -> Vec<String> {
        ids.iter().map(|id| id.to_string()).collect()
    }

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
            refused: None,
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
        let both = chained(&["work", "home"]);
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

    /// Fable's week spent stops who starts on Fable, not who starts on Opus
    /// (#5570).
    #[test]
    fn a_window_of_one_model_counts_for_a_task_that_starts_on_it() {
        let both = chained(&["work", "home"]);
        let of = |id: &str, week: f64, fable: f64| {
            let mut limits = limits(id, week, Some(9));
            let mut window = limits.windows[0].clone();
            (window.label, window.used) = ("Weekly · Fable".into(), fable);
            limits.windows.push(window);
            limits
        };
        let starts = |limits: &[Limits], work: Option<&str>, home: Option<&str>| {
            let runs = [work, home].map(|model| Runs {
                model: model.map(Model::named),
                offered: ["Fable 5.2", "Opus 5.5"].map(Model::named).to_vec(),
                guessed: None,
                instead: false,
            });
            let runs = |id: &str| Some(&runs[usize::from(id == "home")]);
            let asked = |_: &[&str], _: Option<&Model>| None;
            let starts = super::starts_on(&both, limits, asked, runs, |_| Some(true)).unwrap();
            (starts.id, starts.out.is_some())
        };
        let (work, home) = (|out| ("work".to_owned(), out), || ("home".to_owned(), true));
        let (fable, opus) = (Some("Fable 5.2"), Some("Opus 5.5"));

        let spent = [of("work", 40.0, 100.0), of("home", 10.0, 0.0)];
        assert_eq!(starts(&spent, opus, opus), work(false));
        assert_eq!(starts(&spent, fable, opus), home());
        // One not known may be it, as before.
        assert_eq!(starts(&spent, None, opus), home());
        // The window of all models is every one's.
        let all = [of("work", 100.0, 0.0), of("home", 10.0, 0.0)];
        assert_eq!(starts(&all, opus, opus), home());
        // The fallback goes by the model it starts on itself.
        let both_spent = [of("work", 100.0, 0.0), of("home", 10.0, 100.0)];
        assert_eq!(starts(&both_spent, fable, opus), home());
        assert_eq!(starts(&both_spent, opus, fable), work(true));
    }

    #[test]
    fn a_refused_turn_puts_its_account_out_as_a_spent_window_does() {
        let both = chained(&["work", "home"]);
        let starts = |limits: &[Limits], refused: &[(&str, Option<i64>)]| {
            let out = |one: &[&str], _: Option<&Model>| {
                let of = refused.iter().filter(|(id, _)| one.contains(id));
                let until = of.map(|(_, until)| *until).max()?;
                let account = Some(AccountStop::Billing);
                Some(Unusable { until, account })
            };
            super::starts_on(&both, limits, out, |_| None, |_| Some(true)).unwrap()
        };
        // Its limits not known, the default is out by the turn alone, with
        // or without a time.
        for until in [Some(9), None] {
            let starts = starts(&[], &[("work", until)]);
            assert_eq!((starts.id.as_str(), starts.fallback), ("home", true));
            let out = starts.out.unwrap();
            assert_eq!(
                (out.until, out.account),
                (until, Some(AccountStop::Billing))
            );
        }
        // A spent window alone says nothing of the account.
        let window = starts(&[limits("work", 100.0, None)], &[]);
        assert_eq!(window.out.unwrap().account, None);
        // Not known alone puts nothing out; a refused fallback is none.
        assert_eq!(starts(&[], &[]).out, None);
        assert_eq!(starts(&[], &[("home", None)]).id, "work");
        let neither = starts(&[], &[("work", None), ("home", None)]);
        assert_eq!((neither.id.as_str(), neither.fallback), ("work", false));
        assert!(neither.out.is_some());
        let spent = [limits("home", 100.0, None)];
        assert_eq!(starts(&spent, &[("work", None)]).id, "work");

        // By both, it is out till the later time, or the one there is.
        let spent = [limits("work", 100.0, Some(9))];
        for (refused, until) in [(Some(12), 12), (Some(5), 9), (None, 9)] {
            let starts = starts(&spent, &[("work", refused)]);
            assert_eq!(starts.out.unwrap().until, Some(until));
        }

        // One subscription is out as a whole, its limits read or not.
        let mut shared = limits("work", 10.0, None);
        shared.also = chained(&["home"]);
        assert_eq!(starts(&[shared.clone()], &[("home", None)]).id, "work");
        assert!(starts(&[shared], &[("home", None)]).out.is_some());
    }

    #[test]
    fn entries_sharing_limits_still_need_their_own_sign_in() {
        let mut shared = limits("work", 100.0, Some(9));
        shared.also = chained(&["second"]);
        let readings = [shared, limits("home", 10.0, None)];
        let signed = |_: &str| Some(true);

        // The second entry cannot escape the first one's spent limit,
        // whether it is the default or the fallback.
        for pair in [["work", "second"], ["second", "work"]] {
            let starts = starts_on(&chained(&pair), &readings, signed).unwrap();
            assert_eq!(starts.id, pair[0]);
            assert!(!starts.fallback);
            assert_eq!(starts.out.unwrap().until, Some(9));
        }
        let chain = chained(&["work", "second", "home"]);
        assert_eq!(starts_on(&chain, &readings, signed).unwrap().id, "home");

        // After reset the limits reader reports zero. The first entry
        // is signed out and the second must be confirmed independently.
        let mut reset = readings;
        reset[0].windows[0].used = 0.0;
        for (second, expected) in [
            (Some(true), "second"),
            (Some(false), "home"),
            (None, "home"),
        ] {
            let status = |id: &str| match id {
                "second" => second,
                _ => Some(id == "home"),
            };
            assert_eq!(starts_on(&chain, &reset, status).unwrap().id, expected);
        }
    }

    /// A member's own account that is on is where their new Tasks start,
    /// then the machine's default and its fallback while theirs is out or
    /// signed out; another Person's, or theirs turned off, changes nothing.
    #[test]
    fn a_members_own_account_on_starts_first_then_the_machines() {
        let ann = PersonId::new();
        let entry = |id: &str, enabled: bool, person: Option<PersonId>| {
            let view = serde_json::json!({ "id": id, "name": id, "short": id,
                "enabled": enabled, "command": [], "env": [], "harness": "claude",
                "kind": "subscription", "mark": "A", "colour": 1, "sessions": "claude",
                "person": person });
            serde_json::from_value(view).unwrap()
        };
        let mut machines = list(Some("work"), Some("home"));
        machines.accounts = vec![entry("work", true, None), entry("anns", true, Some(ann))];
        let hers = chain(&machines, Some(ann));
        assert_eq!(hers, chained(&["anns", "work", "home"]));
        let signed = |_: &str| Some(true);
        assert_eq!(starts_on(&hers, &[], signed).unwrap().id, "anns");
        let spent = [limits("anns", 100.0, Some(9))];
        let starts = starts_on(&hers, &spent, signed).unwrap();
        assert_eq!((starts.id.as_str(), starts.fallback), ("work", true));
        let both = [limits("anns", 100.0, None), limits("work", 100.0, None)];
        assert_eq!(starts_on(&hers, &both, signed).unwrap().id, "home");
        let starts = starts_on(&hers, &[], |id| Some(id != "anns")).unwrap();
        assert_eq!(
            (starts.id.as_str(), starts.default.as_str()),
            ("work", "anns")
        );
        assert!(starts.out.unwrap().signed_out);
        for other in [Some(PersonId::new()), None] {
            assert_eq!(chain(&machines, other), chained(&["work", "home"]));
        }
        machines.accounts[1] = entry("anns", false, Some(ann));
        assert_eq!(chain(&machines, Some(ann)), chained(&["work", "home"]));
    }

    #[test]
    fn a_default_signed_out_is_out_and_none_is_no_start() {
        let both = chained(&["work", "home"]);
        let starts = starts_on(&both, &[], |id| Some(id != "work")).unwrap();
        assert_eq!(starts.id, "home");
        assert!(starts.out.unwrap().signed_out);
        assert_eq!(starts_on(&[], &[], |_| Some(true)), None);
    }
}
