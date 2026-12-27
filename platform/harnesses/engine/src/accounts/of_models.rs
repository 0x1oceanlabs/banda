//! Whether a limit of some of an Account's models is one of a Task's
//! (#5570): the model a turn runs, or a new Task on an entry starts on,
//! beside the models a window's label names (`Weekly · Fable`). What a new
//! Task starts on only those who start it know: they give a way to ask
//! ([`Harnesses::runs_from`]), and its Person's pick goes over it
//! ([`PickedModel`]).

use super::refused;
use crate::Harnesses;
use crate::model::{LimitWindow, Limits, ModelRoom};
use schemars::JsonSchema;
use serde::Deserialize;
use std::fmt;
use std::sync::Arc;
use ts_rs::TS;

/// A model as its Harness offers it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Model {
    /// What chooses it: `claude-fable-5-2`.
    pub value: String,
    /// What the Person reads: `Fable 5.2`.
    pub name: String,
}

impl Model {
    /// One known by `name` alone.
    pub(crate) fn named(name: &str) -> Model {
        let (value, name) = (String::new(), name.to_owned());
        Model { value, name }
    }

    /// What it is called without its maker and version, `fable` of `Fable
    /// 5.2` and of `claude-fable-5-2`: the models a limit is shared by,
    /// where its Harness names none.
    pub(crate) fn family(&self) -> String {
        let words = words(&self.name);
        let version = |word: &&String| word.contains(|c: char| c.is_ascii_digit());
        let family = words.iter();
        let family = family.skip_while(|word| *word == "claude" || version(word));
        let family: Vec<_> = family.take_while(|word| !version(word)).cloned().collect();
        match family.is_empty() {
            true => self.name.clone(),
            false => family.join(" "),
        }
    }

    /// Whether it is one of `models`, as a limit names those it is for:
    /// `Fable`, `Claude and GPT models`. By whole words, of either of its
    /// names, and a version whole: `GPT-5.3` is not of `GPT-5`. Where
    /// `models` says none, it is.
    pub(crate) fn is_of(&self, models: &str) -> bool {
        let own = [words(&self.name), words(&self.value)];
        let mut named = models
            .split([',', '/', '&'])
            .flat_map(|part| part.split(" and "))
            .map(|part| {
                let mut words = words(part);
                words.pop_if(|last| last == "models" || last == "model");
                // An ID's maker, which a name does not say.
                if words.len() > 1 && words[0] == "claude" {
                    words.remove(0);
                }
                words
            })
            .filter(|words| !words.is_empty())
            .peekable();
        named.peek().is_none() || named.any(|one| own.iter().any(|own| has(own, &one)))
    }
}

/// The model a Person picked for a new Task, before it starts: each
/// account of the same Harness is asked for that one, and the others for
/// what they start on themselves.
#[derive(Clone, Debug, Deserialize, TS, JsonSchema)]
#[serde(deny_unknown_fields)]
#[ts(export, export_to = "harnesses/")]
pub struct PickedModel {
    /// The entry it was picked on.
    pub harness: String,
    /// Its value in that entry's offer.
    pub model: String,
}

/// What a new Task on an entry runs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Runs {
    /// None where it is not known.
    pub model: Option<Model>,
    /// The models the entry offers.
    pub offered: Vec<Model>,
    /// The one of them that may be another model here, by its value: the
    /// default of an entry that offered nothing itself, as one like it did.
    pub guessed: Option<String>,
    /// It runs that instead of the one its Person picked, which the entry
    /// does not offer.
    pub instead: bool,
}

impl Runs {
    /// Whether a limit of `models` counts for it: its model is one of them,
    /// or may be; or none the entry offers is, so which they are is not
    /// known.
    pub(crate) fn meets(&self, models: &str) -> bool {
        (self.model.as_ref()).is_none_or(|model| model.is_of(models))
            || !self.offered.iter().any(|one| one.is_of(models))
    }
}

/// Whether `words` hold `part`, no version of it cut short.
fn has(words: &[String], part: &[String]) -> bool {
    let number =
        |word: Option<&String>| word.is_some_and(|word| word.chars().all(|c| c.is_ascii_digit()));
    (0..words.len()).any(|at| {
        let rest = &words[at..];
        rest.starts_with(part) && !(number(part.last()) && number(rest.get(part.len())))
    })
}

/// The words of `text`, in small letters: `GPT-5.3` is `gpt`, `5` and `3`.
fn words(text: &str) -> Vec<String> {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_lowercase)
        .collect()
}

type Says = dyn Fn(&Harnesses, &str, Option<&PickedModel>) -> Option<Runs> + Send + Sync;

/// What says what a new Task on an entry runs.
#[derive(Clone, Default)]
pub(crate) struct Starting(Option<Arc<Says>>);

impl fmt::Debug for Starting {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Starting").field(&self.0.is_some()).finish()
    }
}

impl Harnesses {
    /// `says` answers what a new Task on an entry runs, by the entry's ID
    /// and the model picked for it; none where that is not known. It is
    /// given these Harnesses, which keep it, so it holds none itself.
    pub fn runs_from(
        &self,
        says: impl Fn(&Harnesses, &str, Option<&PickedModel>) -> Option<Runs> + Send + Sync + 'static,
    ) {
        self.0.lock().unwrap().starting = Starting(Some(Arc::new(says)));
    }

    /// Whether entries `one` and `other` are of one Harness, whose models
    /// are the same.
    pub fn alike(&self, one: &str, other: &str) -> bool {
        let of = |id: &str| self.find(id).map(|entry| entry.harness().to_owned());
        of(one).is_some_and(|harness| of(other) == Some(harness))
    }

    /// What a new Task on entry `id` runs, `picked` for it if any, where it
    /// is known.
    pub(super) fn starting(&self, id: &str, picked: Option<&PickedModel>) -> Option<Runs> {
        // Asked with no lock held: it may read a file.
        let says = self.0.lock().unwrap().starting.clone();
        says.0.and_then(|says| says(self, id, picked))
    }
}

/// What is known of each model of the account `limits` are of, while some
/// are out and others are not ([`Limits::models`]): by its windows, and by
/// what its turns were told.
pub(crate) fn rooms(harnesses: &Harnesses, limits: &Limits) -> Vec<ModelRoom> {
    let also = limits.also.iter().map(String::as_str);
    let one: Vec<_> = std::iter::once(limits.harness.as_str())
        .chain(also)
        .collect();
    // Of the entries of one subscription, one that said itself what it offers.
    let said = one.iter().filter_map(|id| harnesses.starting(id, None));
    let Some(runs) = said.min_by_key(|runs| runs.guessed.is_some()) else {
        return Vec::new();
    };
    let refusals = harnesses.refusals();
    let whose = |id: &str| refused::whose(harnesses, id);
    let refused = |model: &Model| refusals.out(&one, Some(model), whose).is_some();
    rooms_of(limits, &runs, refused)
}

/// The same of the models `starts` offers, where `refused` says which of
/// them a turn was told are out.
fn rooms_of(limits: &Limits, starts: &Runs, refused: impl Fn(&Model) -> bool) -> Vec<ModelRoom> {
    // What is left by a read before the last one is not known, nor is it
    // by windows that show no room.
    if limits.failed.is_some() || limits.shut {
        return Vec::new();
    }
    let room = |model: &Model| {
        let runs = Runs {
            model: Some(model.clone()),
            ..starts.clone()
        };
        let meets = |window: &&LimitWindow| window.models().is_none_or(|of| runs.meets(of));
        let its: Vec<_> = limits.windows.iter().filter(meets).collect();
        let spent = its.iter().filter(|window| window.used >= 100.0);
        let spent: Vec<_> = spent.map(|window| window.id.clone()).collect();
        let out = !spent.is_empty() || refused(model);
        // Room is known by a window that speaks of it alone.
        (out || !its.is_empty()).then(|| ModelRoom {
            model: model.value.clone(),
            name: model.name.clone(),
            out,
            spent,
        })
    };
    let known = |model: &&Model| starts.guessed.as_ref() != Some(&model.value);
    let known = starts.offered.iter().filter(known);
    let rooms: Vec<_> = known.filter_map(room).collect();
    let mixed = rooms.iter().any(|one| one.out) && rooms.iter().any(|one| !one.out);
    match mixed {
        true => rooms,
        false => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{LimitsFailed, WindowKind};

    #[test]
    fn a_model_is_of_a_limit_that_names_it_by_whole_words() {
        let is = |value: &str, name: &str, models: &str| {
            let (value, name) = (value.to_owned(), name.to_owned());
            Model { value, name }.is_of(models)
        };
        assert!(is("fable", "Fable 5.2", "Fable"));
        assert!(is("claude-fable-5-1", "Fable 5.1", "Fable"));
        assert!(!is("opus", "Opus 5.5", "Fable"));
        assert!(is("fable", "Fable 5.2", "claude-fable-5-2"));
        assert!(!is("fable", "Fable 5.2", "claude-fable-5-1"));
        // Either of its names, whole.
        let spark = "GPT-5.3-Codex-Spark";
        assert!(is("gpt-5.3-codex-spark", "5.3 Codex Spark", spark));
        assert!(!is("gpt-6.1-sol", "6.1 Sol", spark));
        assert!(!is("operator", "Operator", "Opera"));
        // A version whole.
        assert!(is("gpt-6", "GPT-6", "GPT-6"));
        assert!(!is("gpt-6.1-sol", "GPT-6.1 Sol", "GPT-6"));
        // Several, as Antigravity names them.
        let both = "Claude and GPT models";
        assert!(is("claude-sonnet", "Claude Sonnet 5.5 (Thinking)", both));
        assert!(is("gpt-oss", "GPT-OSS 120B", both));
        assert!(!is("gemini-pro", "Gemini 4 Pro", both));
        // One that names none is of all.
        assert!(is("opus", "Opus 5.5", "models"));
    }

    #[test]
    fn a_limit_whose_models_the_entry_does_not_offer_counts() {
        let runs = Runs {
            model: Some(Model::named("Opus 5.5")),
            offered: ["Opus 5.5", "Fable 5.2"].map(Model::named).to_vec(),
            guessed: None,
            instead: false,
        };
        assert!(runs.meets("Opus"));
        assert!(!runs.meets("Fable"));
        assert!(runs.meets("codex_other"));
    }

    #[test]
    fn a_model_is_of_its_family_whatever_its_version() {
        let family = |name: &str| Model::named(name).family();
        assert_eq!(family("Fable 5.2"), "fable");
        assert!(Model::named("Fable 5.1").is_of(&family("Fable 5.2")));
        assert_eq!(family("Smart"), "smart");
        // One known by its value alone, as Claude Code lists one of its own.
        assert_eq!(family("claude-fable-5-2"), "fable");
        assert_eq!(family("claude-3-5-sonnet"), "sonnet");
        assert_eq!(family("Opus 5.5 (1M context)"), "opus");
        assert_eq!(family("5.3"), "5.3");
    }

    /// Each model is said by the windows that count for it, and only while
    /// some are out and others are not (#5570).
    #[test]
    fn while_some_models_are_out_each_is_said_by_its_own_windows() {
        let offered: Vec<Model> = (["Fable", "Opus", "Sonnet"].iter())
            .map(|name| Model {
                value: name.to_lowercase(),
                name: (*name).to_owned(),
            })
            .collect();
        let read = |windows: &[(&str, f64)]| {
            let window = |(label, used): &(&str, f64)| LimitWindow {
                id: (*label).to_owned(),
                kind: WindowKind::Weekly,
                label: (*label).to_owned(),
                used: *used,
                resets_at: None,
                lasts: None,
            };
            Limits {
                windows: windows.iter().map(window).collect(),
                ..Limits::default()
            }
        };
        // Each as `opus`, or `fable!Weekly · Fable`, out by that window.
        let starts = Runs {
            model: None,
            offered,
            guessed: None,
            instead: false,
        };
        let said_of = |limits: &Limits, starts: &Runs, refused: &str| -> Vec<String> {
            let rooms = rooms_of(limits, starts, |model| model.name == refused);
            let words = rooms.into_iter().map(|one| match one.out {
                true => format!("{}!{}", one.model, one.spent.join(",")),
                false => one.model,
            });
            words.collect()
        };
        let said = |limits: &Limits, refused: &str| said_of(limits, &starts, refused);
        let none: [&str; 0] = [];
        let (all, fable, opus) = ("Weekly", "Weekly · Fable", "Weekly · Opus");
        let week = |general, model| read(&[(all, general), (fable, model)]);
        let one = ["fable!Weekly · Fable", "opus", "sonnet"];
        assert_eq!(said(&week(40.0, 100.0), ""), one);
        assert_eq!(said(&week(40.0, 10.0), ""), none, "all have room");
        assert_eq!(said(&week(100.0, 100.0), ""), none, "none has");
        // Two spent, each by its own.
        let two = read(&[(all, 40.0), (fable, 100.0), (opus, 100.0)]);
        let each = ["fable!Weekly · Fable", "opus!Weekly · Opus", "sonnet"];
        assert_eq!(said(&two, ""), each);
        // Not known: nothing read, a read that failed since, no window that
        // speaks of the others, and a limit of models it does not offer.
        assert_eq!(said(&read(&[]), ""), none);
        let failed = Limits {
            failed: Some(LimitsFailed {
                at: 0,
                why: "no".into(),
            }),
            ..week(40.0, 100.0)
        };
        assert_eq!(said(&failed, ""), none);
        // Nor where its Harness does not say that it may be used.
        let shut = Limits {
            shut: true,
            ..week(40.0, 100.0)
        };
        assert_eq!(said(&shut, ""), none);
        // One that may be another model here is not known, and is still one
        // of those a limit is matched with.
        let borrowed = Runs {
            guessed: Some("opus".into()),
            ..starts.clone()
        };
        let one = ["fable!Weekly · Fable", "sonnet"];
        assert_eq!(said_of(&week(40.0, 100.0), &borrowed, ""), one);
        let theirs = read(&[(all, 40.0), (fable, 100.0), (opus, 100.0)]);
        assert_eq!(said_of(&theirs, &borrowed, ""), one);
        assert_eq!(said(&read(&[(fable, 100.0)]), ""), none);
        let other = read(&[(all, 40.0), ("Weekly · Other", 100.0)]);
        assert_eq!(said(&other, ""), none);
        // What a turn was told counts as a window does, and names none.
        assert_eq!(
            said(&week(40.0, 10.0), "Fable"),
            ["fable!", "opus", "sonnet"]
        );
    }

    /// Of the entries of one subscription, the one that said itself what it
    /// offers is asked, by the names it has for its models.
    #[test]
    fn an_entry_that_said_what_it_offers_goes_before_one_that_did_not() {
        let harnesses = Harnesses::default();
        harnesses.runs_from(|_, id, _| {
            let own = id == "home";
            let model = |value: &str, name: &str| Model {
                value: value.to_owned(),
                name: name.to_owned(),
            };
            let default = if own { "Opus 5.5" } else { "Sonnet 5.6" };
            Some(Runs {
                model: None,
                offered: vec![model("default", default), model("fable", "Fable 5.2")],
                guessed: (!own).then(|| "default".to_owned()),
                instead: false,
            })
        });
        let window = |label: &str, used| LimitWindow {
            id: label.to_owned(),
            kind: WindowKind::Weekly,
            label: label.to_owned(),
            used,
            resets_at: None,
            lasts: None,
        };
        let limits = |also: &[&str]| Limits {
            harness: "work".into(),
            also: also.iter().map(|id| (*id).to_owned()).collect(),
            windows: vec![window("Weekly", 40.0), window("Weekly · Fable", 100.0)],
            ..Limits::default()
        };
        let named = |also: &[&str]| -> Vec<_> {
            let rooms = rooms(&harnesses, &limits(also)).into_iter();
            rooms.map(|one| (one.name, one.out)).collect()
        };
        let fable = || ("Fable 5.2".to_owned(), true);
        assert_eq!(named(&["home"]), [("Opus 5.5".to_owned(), false), fable()]);
        // Alone, its default may be another model: none is known to have
        // room, so nothing is said of any.
        assert_eq!(named(&[]), []);
    }
}
