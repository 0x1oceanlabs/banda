//! Whether a limit of some of an Account's models is one of a Task's
//! (#5570): the model a turn runs, or a new Task on an entry starts on,
//! beside the models a window's label names (`Weekly · Fable`). What a new
//! Task starts on only those who start it know: they give a way to ask
//! ([`Harnesses::runs_from`]), and its Person's pick goes over it
//! ([`PickedModel`]).

use crate::Harnesses;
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

#[cfg(test)]
mod tests {
    use super::*;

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
}
