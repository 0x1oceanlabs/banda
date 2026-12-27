//! What a Task runs with: its mode, its settings, and what its Harness
//! offers to choose from. Kept apart from `model.rs` for its size; the
//! model's, as the rest.

use super::OwnMode;
use banda_harnesses::{Model, Runs};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use ts_rs::TS;

/// Claude Code's own choice of a model, whose description names it.
pub(crate) const DEFAULT_MODEL: &str = "default";

/// Those of Claude Code's choices that are no one model: Opus to plan and
/// Sonnet to work, and the best the account has.
const NO_ONE_MODEL: [&str; 2] = ["opusplan", "best"];

/// How freely an Agent acts in a Task (ADR 0003, decision 9). A Harness
/// that has modes of its own enforces the mode; for any other, the engine
/// answers the Harness's Questions by it.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema,
)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "agents/")]
pub enum Mode {
    /// It asks before it changes anything.
    Supervised,
    /// It edits files without asking, and asks before anything else.
    AcceptEdits,
    /// It decides itself what to ask about.
    Auto,
    /// It never asks.
    #[default]
    FullAccess,
}

impl Mode {
    /// Its name, as the window shows it.
    pub fn name(self) -> &'static str {
        match self {
            Mode::Supervised => "Supervised",
            Mode::AcceptEdits => "Auto-accept edits",
            Mode::Auto => "Auto",
            Mode::FullAccess => "Full access",
        }
    }
}

/// A value of one of the Harness's options: a choice's ID, or on or off.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
#[serde(untagged)]
#[ts(export, export_to = "agents/")]
pub enum OptionValue {
    Choice(String),
    Toggle(bool),
}

/// What a Thread runs with. A Person chooses it; the Harness gets it when
/// a turn starts.
#[derive(
    Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema,
)]
#[ts(export, export_to = "agents/")]
pub struct Settings {
    #[serde(default)]
    pub mode: Mode,
    /// The Agent makes a plan before it changes anything.
    #[serde(default)]
    pub plan: bool,
    /// The Harness's options by their IDs, such as its model.
    #[serde(default)]
    pub options: BTreeMap<String, OptionValue>,
    /// The Agent's own mode chosen, by its id (ADR 0200); `mode` is its
    /// shield, as Banda's word, where Banda knows it.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub own_mode: Option<String>,
}

/// One of the Harness's options for a session, such as its model or
/// effort, as the Harness offers it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "agents/")]
pub struct HarnessOption {
    pub id: String,
    pub name: String,
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// What kind of option it is, such as `model` or `thought_level`.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub category: Option<String>,
    pub value: OptionValue,
    /// The values to choose from; none for an option that is on or off.
    #[serde(default)]
    pub choices: Vec<OptionChoice>,
}

impl HarnessOption {
    /// Where among `options` the one that chooses the model is: by its
    /// category, else by its ID.
    pub fn model_among(options: &[HarnessOption]) -> Option<usize> {
        let is = |one: &HarnessOption| one.category.as_deref() == Some("model");
        (options.iter().position(is)).or_else(|| options.iter().position(|one| one.id == "model"))
    }

    /// Its choice of `value`, as a model: Claude Code's default by the one
    /// it stands for, `Opus 5.5`; none where it does not say which.
    pub fn model(&self, value: &str) -> Option<Model> {
        // With how much it reads, as `opusplan[1m]`, or without.
        let word = value.split('[').next().unwrap_or(value);
        if NO_ONE_MODEL.contains(&word) {
            return None;
        }
        let choice = self.choices.iter().find(|one| one.value == value);
        let name = match choice {
            Some(choice) if value == DEFAULT_MODEL => {
                let said = choice.description.clone()?;
                // Claude's adapter describes it by its name, `Opus 5.5 (1M
                // context)`, or its ID, else in a sentence: a name says the
                // version as its first word ends, or is another choice's.
                // The page's `drafted.ts` reads it alike.
                let digit = |c: char| c.is_ascii_digit();
                let mut words = said.split(' ');
                let is = words.next().is_some_and(|word| word.contains(digit))
                    || words.next().is_some_and(|word| word.starts_with(digit))
                    || self.choices.iter().any(|one| one.name == said);
                is.then_some(said)?
            }
            Some(choice) => choice.name.clone(),
            None if value == DEFAULT_MODEL => return None,
            None => value.to_owned(),
        };
        let value = value.to_owned();
        Some(Model { value, name })
    }

    /// Its own word for `model`, another account's: the same, unless that is
    /// a default, which may stand for another here, else by its name.
    pub fn word_for(&self, model: &Model) -> Option<&str> {
        let named = |one: &&OptionChoice| {
            self.model(&one.value)
                .is_some_and(|own| own.name == model.name)
        };
        let same = |one: &&OptionChoice| {
            one.value == model.value && (model.value != DEFAULT_MODEL || named(one))
        };
        let found = self.choices.iter().find(same);
        let found = found.or_else(|| self.choices.iter().find(named));
        found.map(|one| one.value.as_str())
    }

    /// Whether `value` is one it takes: one of its choices, or on or off
    /// for one that has none.
    pub fn takes(&self, value: &OptionValue) -> bool {
        match value {
            OptionValue::Choice(choice) => self.choices.iter().any(|c| c.value == *choice),
            OptionValue::Toggle(_) => self.choices.is_empty(),
        }
    }
}

/// What the Harness offers a Person to choose in a Thread.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "agents/")]
pub struct Offer {
    /// Its options, the model first. A Harness with modes of its own keeps
    /// them out of this list: the Thread's mode and plan stand for them.
    #[serde(default)]
    pub options: Vec<HarnessOption>,
    /// Its own modes, in its order, but the one it plans in (ADR 0200);
    /// none from an engine older than that.
    #[ts(optional, as = "Option<Vec<OwnMode>>")]
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub modes: Vec<OwnMode>,
    /// The one of its own modes it runs now, as it last said.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub own: Option<String>,
    /// The Harness can plan before it changes anything.
    #[serde(default)]
    pub plans: bool,
    /// What a message can start with to have the Harness run a command,
    /// such as `/compact`, or Banda, as `/clear` (#4733).
    #[serde(default)]
    pub slash_commands: Vec<SlashCommand>,
    /// The skills a message can name anywhere with `$` and a skill's
    /// name, as Codex reads it (ADR 0015, decision 6).
    #[serde(default)]
    pub skills: Vec<Skill>,
    /// The Harness takes no images: a message to it carries text alone.
    #[serde(default)]
    pub no_images: bool,
    /// In plain words, that the Person's CLI is older than the Harness
    /// supports.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outdated: Option<String>,
    /// The version of the Person's CLI that offered it, where the Harness
    /// runs one: another installed since may offer other models (#5162).
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cli: Option<String>,
}

impl Offer {
    /// What a session runs with these options where `chosen` are set over
    /// their own values; none where they choose no model.
    pub fn runs(&self, chosen: &BTreeMap<String, OptionValue>) -> Option<Runs> {
        let option = &self.options[HarnessOption::model_among(&self.options)?];
        let OptionValue::Choice(value) = chosen.get(&option.id).unwrap_or(&option.value) else {
            return None;
        };
        let offered = option.choices.iter();
        Some(Runs {
            model: option.model(value),
            offered: offered.filter_map(|one| option.model(&one.value)).collect(),
            guessed: None,
            instead: false,
        })
    }
}

/// What the Harness runs when a message starts with `/` and its name.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[ts(export, export_to = "agents/")]
pub struct SlashCommand {
    /// Its name, without the `/`.
    pub name: String,
    /// What it does, in the Harness's words.
    pub description: String,
    /// What to write after it, when it takes something.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hint: Option<String>,
}

/// What the Harness can do as a message asks with `$` and its name.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[ts(export, export_to = "agents/")]
pub struct Skill {
    /// Its name, without the `$`.
    pub name: String,
    /// What it does, in the Harness's words.
    pub description: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "agents/")]
pub struct OptionChoice {
    pub value: String,
    pub name: String,
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// What a Question's choice looks like, in markdown, as an Agent
    /// writes a reply: a mock's picture, a table, code. The card shows it
    /// beside the choices while the Person looks at this one (#2361).
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preview: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_offer_names_the_model_a_session_runs() {
        let choice = |value: &str, name: &str, description: Option<&str>| OptionChoice {
            value: value.into(),
            name: name.into(),
            description: description.map(Into::into),
            preview: None,
        };
        let offered = |now: &str, default: Option<&str>| Offer {
            options: vec![HarnessOption {
                id: "model".into(),
                name: "Model".into(),
                description: None,
                category: Some("model".into()),
                value: OptionValue::Choice(now.into()),
                choices: vec![
                    choice("default", "Default (recommended)", default),
                    choice("fable", "Fable 5.2", Some("For your toughest challenges")),
                ],
            }],
            ..Offer::default()
        };
        let named = |offer: &Offer, chosen: &[&str]| {
            let of = |value: &&str| ("model".into(), OptionValue::Choice((*value).into()));
            let model = offer.runs(&chosen.iter().map(of).collect())?.model?;
            Some((model.value, model.name))
        };
        let is = |value: &str, name: &str| Some((value.to_owned(), name.to_owned()));
        let opus = offered("default", Some("Opus 5.5"));
        assert_eq!(named(&opus, &[]), is("default", "Opus 5.5"));
        assert_eq!(named(&opus, &["fable"]), is("fable", "Fable 5.2"));
        // One it does not list goes by its word; a default that does not say
        // what it stands for, and no choice of models, by none.
        assert_eq!(named(&offered("mini", None), &[]), is("mini", "mini"));
        assert_eq!(named(&offered("default", None), &[]), None);
        for words in ["The recommended model", "Use the default (now Opus 5.5)"] {
            assert_eq!(named(&offered("default", Some(words)), &[]), None);
        }
        for names in ["Opus 5.5 (1M context)", "claude-opus-5-5"] {
            let found = named(&offered("default", Some(names)), &[]);
            assert_eq!(found, is("default", names));
        }
        assert_eq!(named(&opus, &["opusplan"]), None);
        assert_eq!(named(&opus, &["opusplan[1m]"]), None);
        assert_eq!(named(&Offer::default(), &[]), None);

        // Another account's model by this one's word: a default by what it
        // stands for, any other by its own word, else its name.
        let word = |offer: &Offer, value: &str, name: &str| {
            let (value, name) = (value.to_owned(), name.to_owned());
            let model = Model { value, name };
            offer.options[0].word_for(&model).map(str::to_owned)
        };
        let is = |word: &str| Some(word.to_owned());
        assert_eq!(word(&opus, "default", "Opus 5.5"), is("default"));
        assert_eq!(word(&opus, "opus", "Opus 5.5"), is("default"));
        assert_eq!(word(&opus, "default", "Fable 5.2"), is("fable"));
        assert_eq!(word(&opus, "default", "Sonnet 5.6"), None);
        assert_eq!(word(&opus, "fable", "Fable"), is("fable"));
        assert_eq!(word(&opus, "claude-fable-5-2", "Fable 5.2"), is("fable"));
    }
}
