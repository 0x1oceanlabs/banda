//! What the window and Apps declare, and how an act and a key each
//! find their action (ADR 0071, decisions 2 and 3). The caller that
//! reads a binding checks the same action and args as the caller that
//! runs it. Only a key can have moved to another operation (#5050).

use super::{Args, Bind, Declared, Mod, is_false};
use serde::{Deserialize, Serialize};
use std::borrow::Cow;

/// An action as a manifest declares it (ADR 0071, decision 2), the
/// window's or an App's.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Action {
    pub id: String,
    pub title: String,
    pub section: String,
    pub keys: Vec<Declared>,
    /// An operation kept for `banda act` alone. A saved line freeing
    /// one of its former keys remains valid (#5050).
    #[serde(
        default,
        rename = "formerKeys",
        skip_serializing_if = "Option::is_none"
    )]
    pub former_keys: Option<Vec<Declared>>,
    /// The new owner of a binding of this operation. An act still runs
    /// the named operation.
    #[serde(default, rename = "keysTo", skip_serializing_if = "Option::is_none")]
    pub keys_to: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub family: Option<String>,
    /// Run by its id alone: no key sheet or menu lists it.
    #[serde(default, skip_serializing_if = "is_false")]
    pub unlisted: bool,
    /// Where its key works (ADR 0071, decision 1); none for the window's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scope: Option<String>,
    /// What it takes, as a JSON Schema, as the engine's tools give theirs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub args: Option<serde_json::Value>,
    /// Its key acts as the Person (ADR 0083, decision 3), so only the
    /// Person binds it.
    #[serde(
        default,
        rename = "runsAsPerson",
        skip_serializing_if = "Option::is_none"
    )]
    pub runs_as_person: Option<RunsAsPerson>,
    /// The verb of Banda's it answers, as `new.task@1` (ADR 0157): who
    /// asks for the verb gets this action, checked as the action is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub answers: Option<String>,
}

/// When an action's key acts as the Person (ADR 0083, decision 3): it
/// sends words to an Agent, or runs or opens something outside Banda.
/// Moving Panes or showing a file in Banda does not; the window shows what
/// they do.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(untagged)]
pub enum RunsAsPerson {
    /// `true`: whatever it is given, as `file.outside`. `false` is as if
    /// it were not set.
    Always(bool),
    /// Given any of these args, as `task.new` given `ask`.
    Given(Vec<String>),
}

impl Action {
    /// A binding may still free a key the earlier layout used.
    pub(super) fn had(&self, bind: &Bind, held: Mod) -> bool {
        self.scope == bind.scope
            && self
                .former_keys
                .iter()
                .flatten()
                .any(|key| key.real(held).text() == bind.text)
    }

    /// Whether its key, given `args`, acts as the Person (ADR 0083,
    /// decision 3): none when it does not; else the args given that make
    /// it so, none of them when it does whatever it is given.
    pub fn as_person<'a>(&'a self, args: Option<&'a Args>) -> Option<Vec<&'a str>> {
        match self.runs_as_person.as_ref()? {
            RunsAsPerson::Always(always) => always.then(Vec::new),
            RunsAsPerson::Given(names) => {
                let given: Vec<&str> = (args.into_iter().flat_map(|args| args.keys()))
                    .filter(|name| names.contains(name))
                    .map(String::as_str)
                    .collect();
                (!given.is_empty()).then_some(given)
            }
        }
    }

    /// What it takes, from its JSON Schema: each arg by its name, and what
    /// it is, in the order it declares them.
    pub fn takes(&self) -> Vec<(String, String)> {
        let schema = self.args.as_ref();
        let properties = schema.and_then(|schema| schema["properties"].as_object());
        properties
            .into_iter()
            .flatten()
            .map(|(name, arg)| {
                let about = arg["description"].as_str().unwrap_or_default();
                (name.clone(), about.to_owned())
            })
            .collect()
    }
}

/// Where a key works besides the whole window (ADR 0071, decision 1): a
/// kind of Pane, or a field in one, where a key that types is the field's.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Scope {
    pub id: String,
    pub title: String,
    #[serde(default, skip_serializing_if = "is_false")]
    pub field: bool,
    /// Its keys work with the mod still held too, when no key of the
    /// window's takes the press: the launcher's letters after Alt+N (ADR
    /// 0025, decision 4).
    #[serde(default, rename = "modHeld", skip_serializing_if = "is_false")]
    pub mod_held: bool,
}

/// What the manifests declare: every action there is, and the scopes
/// their keys work in.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
pub struct Manifests {
    pub actions: Vec<Action>,
    #[serde(default)]
    pub scopes: Vec<Scope>,
}

/// The id an action has now, for one it had before, which a line may
/// still name for one stable release (ADR 0069: Settled is the archive,
/// and a Space is a Project; ADR 0098, decision 28: Snooze is Later; ADR
/// 0138: a Thread is a Task, in every id that named one, as `thread.new`
/// and `agents.thread.find`).
pub(super) fn renamed(id: &str) -> Cow<'_, str> {
    let id = match id {
        "sidebar.settle" => "sidebar.archive",
        "space.add" => "project.add",
        "thread.snooze" => "thread.later",
        "sidebar.snooze-picker" => "sidebar.later-picker",
        // The Window's own, gone for the action that answers Banda's verb
        // (ADR 0157), which takes the same args.
        "file.open" => "show.file@1",
        _ => id,
    };
    let parts = || id.split_inclusive(['.', '-']);
    let named = |part: &str| part.trim_end_matches(['.', '-']) == "thread";
    if !parts().any(named) {
        return Cow::Borrowed(id);
    }
    let task = |part: &str| match named(part) {
        true => part.replacen("thread", "task", 1),
        false => part.to_owned(),
    };
    Cow::Owned(parts().map(task).collect())
}

/// The card kept three shortcuts of the previous layout, including
/// the Person's bindings (#3927). Only a key follows them. An act by
/// the original id still names the original operation (#5050).
pub fn key_target<'a>(manifests: &'a Manifests, id: &'a str) -> &'a str {
    action_named(manifests, id)
        .and_then(|(_, action)| action.keys_to.as_deref())
        .unwrap_or(id)
}

/// The action by id or an earlier name, and its index in the manifests.
/// A key's caller passes its `key_target`, an act the id as given.
pub fn action_named<'a>(manifests: &'a Manifests, id: &str) -> Option<(usize, &'a Action)> {
    let id = renamed(id.trim());
    // A name that became a verb of Banda's runs the action that answers it.
    let verb = id.contains('@');
    (manifests.actions.iter().enumerate()).find(|(_, action)| match verb {
        true => action.answers.as_deref() == Some(&*id),
        false => action.id == id,
    })
}

/// The action that answers `verb`, one of Banda's, as `new.task@1` (ADR
/// 0157, decision 4): what an act that names a verb runs. One action
/// answers a verb, which the window's tests hold.
pub fn answering<'a>(manifests: &'a Manifests, verb: &str) -> Option<&'a Action> {
    let answers = |action: &&Action| action.answers.as_deref() == Some(verb);
    manifests.actions.iter().find(answers)
}

/// What is wrong with `args` for `action`, by its JSON Schema: a name it
/// does not take, one it must have, or a value of another kind. A line of
/// keys.toml and an action run by its id (`keys.act`) are checked alike.
pub fn wrong_args(action: &Action, given: &Args) -> Option<String> {
    let schema = action.args.as_ref();
    let properties = schema.and_then(|schema| schema["properties"].as_object());
    let Some(properties) = properties else {
        return (!given.is_empty()).then(|| format!("{} takes no args", action.id));
    };
    for (name, value) in given {
        let Some(property) = properties.get(name) else {
            let names: Vec<&str> = properties.keys().map(String::as_str).collect();
            return Some(format!(
                "{} takes {}, not {name}",
                action.id,
                names.join(", ")
            ));
        };
        let kind = property["type"].as_str().unwrap_or("string");
        let fits = match kind {
            "number" => value.is_number(),
            "boolean" => value.is_boolean(),
            _ => value.is_string(),
        };
        if !fits {
            return Some(format!("{name} is a {kind}"));
        }
    }
    let required = schema
        .and_then(|schema| schema["required"].as_array())
        .into_iter()
        .flatten()
        .filter_map(|name| name.as_str());
    for name in required {
        if !given.contains_key(name) {
            return Some(format!("{} needs {name}", action.id));
        }
    }
    None
}
