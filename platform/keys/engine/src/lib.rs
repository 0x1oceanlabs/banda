//! The keys module (ADR 0071, decision 5): Banda's actions with their keys
//! in force, and the lines of `keys.toml` that bind them. `banda keys` is
//! its command, and an Agent in a Thread has its methods as tools, so the
//! Person asks in words: "put the column's full width on Alt+M".
//!
//! A line is written as `banda settings set` writes it, its comments and
//! the file's other lines kept, and refused as it refuses: with every
//! manifest's actions, a line the look would name is not written, as an
//! action Banda has not, args it does not take, a key the window's fields
//! would type, a `none` that frees nothing. Only the Person binds a key
//! that acts as them (ADR 0083, decision 3).
//!
//! An action runs by its id too (`keys.act`, ADR 0127, decision 2), for
//! `banda act` and an Agent's `act` tool: the id and the args are checked
//! here against what the manifests declare, and the window where the
//! Person is runs it, asked by the kernel's road. An Agent runs any
//! action but what acts as the Person.
//!
//! A machine's own settings are read through it too ([`read`]), so another
//! device's window shows them as this machine has them (ADR 0106,
//! decision 7).

use banda_kernel::{
    Call, Error, Kind, Module, ModuleProject, Nothing, Participant, Refusal, Right, Scope, Stream,
    Tool,
};
use banda_look::Problem;
use banda_look::keys::{self as look, Args, Keys, Mod, NONE};
use banda_settings::Settings;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::watch;
use ts_rs::TS;

pub mod read;
// Banda's settings whole, for the tests: the settings' own list.
#[cfg(test)]
#[path = "../../../settings/tests/whole/mod.rs"]
mod whole;
use read::{ReadSetting, SettingsRead};

/// The file the Person's keys are in.
const FILE: &str = "keys.toml";

/// How long the window has to run an action and say so.
const ACTING: Duration = Duration::from_secs(10);

/// An action as `banda keys` lists it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "keys/")]
pub struct Listed {
    pub id: String,
    pub title: String,
    pub section: String,
    /// Whose it is (ADR 0087, decision 13): the id of the App or the
    /// platform part that declares it, as `workspaces` for the Tiling's,
    /// and `window` for the Window's own.
    pub owner: String,
    /// Where its keys work: a scope's table, as `composer`; none for the
    /// window's, everywhere.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub scope: Option<String>,
    /// Its keys in force, as they are pressed with the mod in force.
    pub keys: Vec<ListedKey>,
    /// What it takes, each arg by its name: what it is.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub takes: BTreeMap<String, String>,
}

/// One key of an action, and whose it is.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "keys/")]
pub struct ListedKey {
    /// As Banda writes it: `Ctrl+Alt+Shift+R`.
    pub key: String,
    /// A line of the Person's in keys.toml binds it; else it is Banda's.
    pub mine: bool,
    /// What it gives its action.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub args: Option<Args>,
}

/// What `keys_list` lists.
#[derive(Clone, Debug, Default, Serialize, TS, JsonSchema)]
#[ts(export, export_to = "keys/")]
pub struct Find {
    /// Words each action listed has, in any case, as `maximize column`.
    /// Left out, all are.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub find: Option<String>,
}

/// Read from `null` too, as the CLI sends a call with no parameters.
impl<'de> Deserialize<'de> for Find {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        struct Given {
            #[serde(default)]
            find: Option<String>,
        }
        let given = Option::<Given>::deserialize(deserializer)?;
        Ok(Find {
            find: given.and_then(|given| given.find),
        })
    }
}

impl Find {
    /// Whether `action` is one it asks for.
    fn finds(&self, action: &Listed) -> bool {
        let Some(words) = &self.find else { return true };
        let keys = action.keys.iter().map(|key| key.key.as_str());
        let said = [&action.id, &action.title, &action.section]
            .into_iter()
            .map(String::as_str)
            .chain(action.scope.as_deref())
            .chain(keys)
            .chain(action.takes.keys().map(String::as_str))
            .collect::<Vec<_>>()
            .join(" ")
            .to_lowercase();
        (words.to_lowercase().split_whitespace()).all(|word| said.contains(word))
    }
}

/// The actions of `listed` that `find` asks for. Words that find none
/// are refused, so no answer reads as Banda having no such action.
fn found(mut listed: Vec<Listed>, find: &Find) -> Result<Vec<Listed>, Refusal> {
    listed.retain(|action| find.finds(action));
    match &find.find {
        Some(words) if listed.is_empty() => Err(Refusal::not_found(format!(
            "No action has every word of \"{words}\": an action is found by the words \
             of its own title, so ask with fewer, or with none for every action."
        ))),
        _ => Ok(listed),
    }
}

/// A key to bind to an action.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS, JsonSchema)]
#[ts(export, export_to = "keys/")]
pub struct Bind {
    /// The key, as `Alt+M` or `Ctrl+Alt+Return`: Alt, Ctrl, Super and
    /// Shift, then a letter, a digit, F1 to F24, an arrow's name, Return,
    /// Space, Tab and the like.
    pub key: String,
    /// The action's id, as `keys_list` lists it.
    pub action: String,
    /// What the action takes, when it takes any, as `keys_list` says.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub args: Option<Args>,
    /// The scope whose table the key goes in, as `composer`, for an action
    /// of a scope; none for the window's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub scope: Option<String>,
}

/// A key of keys.toml, in the window's table or a scope's.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS, JsonSchema)]
#[ts(export, export_to = "keys/")]
pub struct Key {
    /// The key, as `Alt+M`.
    pub key: String,
    /// The scope whose table it is in; none for the window's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub scope: Option<String>,
}

/// An action to run in the Person's window, as its key does.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS, JsonSchema)]
#[ts(export, export_to = "keys/")]
pub struct Act {
    /// The action's id from `banda keys_list`, or a verb: `new.task@1`.
    pub action: String,
    /// What the action takes, when it takes any, as `banda keys_list`
    /// says.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub args: Option<Args>,
}

/// The mod to hold for every Banda key.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS, JsonSchema)]
#[ts(export, export_to = "keys/")]
pub struct SetMod {
    /// One or two of Alt, Ctrl and Super (⌘ on a Mac), as `Ctrl+Alt`.
    pub keys: String,
}

/// Every action there is with its keys in force, and what is wrong in the
/// Person's keys.toml.
pub fn list(settings: Settings, config: &Path) -> (Vec<Listed>, Vec<Problem>) {
    let (keys, problems) = resolved(settings, config);
    // The look gives each action its keys, in the manifests' order.
    let listed = (settings.manifests())
        .actions
        .iter()
        .zip(settings.owners())
        .zip(&keys.actions)
        .map(|((action, owner), inforce)| Listed {
            owner: owner.to_owned(),
            id: action.id.clone(),
            title: action.title.clone(),
            section: action.section.clone(),
            scope: action.scope.clone(),
            keys: inforce
                .keys
                .iter()
                .map(|key| ListedKey {
                    key: key.text(),
                    mine: key.line.is_some(),
                    args: key.args.clone(),
                })
                .collect(),
            takes: action.takes().into_iter().collect(),
        })
        .collect();
    (listed, problems)
}

/// Binds `bind.key` to its action, in its scope's table.
pub fn bind(settings: Settings, config: &Path, bind: &Bind) -> Result<String, Vec<Problem>> {
    let key = named(config, &bind.key)?;
    // The line names the id that was checked, as the look reads it.
    let action = bind.action.trim();
    let value = match &bind.args {
        None => quoted(action),
        Some(args) => call_of(action, args),
    };
    let path = look::path_of(&key, bind.scope.as_deref());
    settings.set(config, FILE, &path, &value)?;
    Ok(format!("{key} runs “{}” now", title_of(settings, action)))
}

/// Whether `by` may bind `bind`: only the Person binds a key whose action,
/// with the args it is given, acts as them, as one that sends words to an
/// Agent or opens a file in its app (ADR 0083, decision 3). The action is
/// found as the look finds a line's, and any caller but the Person binds
/// only an action Banda has.
fn may_bind(settings: Settings, by: Participant, bind: &Bind) -> Result<(), Refusal> {
    if let Participant::Person(_) = by {
        return Ok(());
    }
    let id = bind.action.trim();
    if id == NONE {
        return Ok(());
    }
    let manifests = settings.manifests();
    let action = declared(&manifests, id)?;
    match as_person(action, bind.args.as_ref()) {
        None => Ok(()),
        Some(what) => Err(Refusal::forbidden(format!(
            "Only your Person binds a key to {what}: it acts as them. Give them \
             the line, to add to keys.toml themselves."
        ))),
    }
}

/// The action `id` names among the manifests', as the look finds a line's;
/// or that Banda has none such.
fn declared<'a>(manifests: &'a look::Manifests, id: &str) -> Result<&'a look::Action, Refusal> {
    look::action_named(manifests, id)
        .map(|(_, action)| action)
        .ok_or_else(|| {
            Refusal::invalid(format!(
                "Banda has no action {id}: `banda keys_list --find <words>` finds one by its title"
            ))
        })
}

/// The action an act names: by its id, or the one that answers it where
/// it names a verb of Banda's, as `new.task@1` (ADR 0157, decision 4). A
/// verb is checked as the action that answers it, so it gives no right the
/// action does not. A key is bound to an action by its id alone.
fn asked<'a>(manifests: &'a look::Manifests, name: &str) -> Result<&'a look::Action, Refusal> {
    if !name.contains('@') {
        return declared(manifests, name);
    }
    look::answering(manifests, name).ok_or_else(|| {
        Refusal::invalid(format!(
            "Nothing here answers {name}; `banda modules` lists Banda's verbs"
        ))
    })
}

/// `action` with the args that make it act as the Person, as `task.new
/// with ask`, when given `args` it does (ADR 0083, decision 3); none when
/// it does not.
fn as_person(action: &look::Action, args: Option<&Args>) -> Option<String> {
    let given = action.as_person(args)?;
    Some(if given.is_empty() {
        action.id.clone()
    } else {
        format!("{} with {}", action.id, given.join(", "))
    })
}

/// The action `act` names, for `by` to run it (ADR 0127, decision 2): its
/// id as Banda has it now, and its title. Refused, in words that name what
/// was wrong: an id Banda has not, args the action does not take, as a
/// line of keys.toml's are checked, and for an Agent what stays the
/// Person's own gesture (ADR 0083, decision 3): an action that acts as
/// them, as its mark says, and one of a field's scope, as the Composer's
/// Send, since what is written and sent in a field is theirs, though an
/// Agent may bind its key. Every other action an Agent runs, the Tiling's
/// and the focus's too. An action that declares no args is given none, so
/// what only another part of the window hands it, as `terminal.run` its
/// line, no caller here does.
fn may_act(settings: Settings, by: Participant, act: &Act) -> Result<(String, String), Refusal> {
    let manifests = settings.manifests();
    let action = asked(&manifests, act.action.trim())?;
    let none = Args::new();
    if let Some(wrong) = look::wrong_args(action, act.args.as_ref().unwrap_or(&none)) {
        return Err(Refusal::invalid(wrong));
    }
    if let Participant::Agent(_) = by {
        let in_field = (manifests.scopes.iter())
            .any(|scope| scope.field && Some(&scope.id) == action.scope.as_ref());
        let theirs =
            as_person(action, act.args.as_ref()).or_else(|| in_field.then(|| action.id.clone()));
        if let Some(what) = theirs {
            return Err(Refusal::forbidden(format!(
                "Only your Person runs {what}: it acts as them. Tell them what to do \
                 in the window instead."
            )));
        }
    }
    Ok((action.id.clone(), action.title.clone()))
}

/// A key of a settings file to set, as `banda settings set` takes it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS, JsonSchema)]
#[ts(export, export_to = "keys/")]
pub struct SetSetting {
    /// The file's name, as `look.toml`.
    pub file: String,
    /// The key, dotted, as `tile.border`.
    pub key: String,
    /// A TOML value, or else the text as a string.
    pub value: String,
}

/// A key of a settings file to take out, so its default is back.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS, JsonSchema)]
#[ts(export, export_to = "keys/")]
pub struct ResetSetting {
    pub file: String,
    pub key: String,
}

/// A settings file to read, or one key or table of it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS, JsonSchema)]
#[ts(export, export_to = "keys/")]
pub struct GetSetting {
    /// The file's name, as `look.toml`.
    pub file: String,
    /// A key, dotted as `sound.volume`, or a table, as `sound`; none for
    /// every key of the file.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key: Option<String>,
}

/// A key of a settings file to name otherwise, its value kept.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS, JsonSchema)]
#[ts(export, export_to = "keys/")]
pub struct RenameSetting {
    pub file: String,
    pub key: String,
    pub to: String,
}

/// Whether `by` may change `key` of the file `name` as `why` says, which
/// says why only the Person may (ADR 0083): the Person changes any key.
fn may_change(by: Participant, name: &str, key: &str, why: Option<&str>) -> Result<(), Refusal> {
    match (by, why) {
        (Participant::Agent(_), Some(why)) => {
            Err(Refusal::forbidden(format!("{name}: {key}: {why}")))
        }
        _ => Ok(()),
    }
}

/// Frees `key` in its scope's table, so it goes to the Pane.
pub fn free(settings: Settings, config: &Path, key: &Key) -> Result<String, Vec<Problem>> {
    let text = named(config, &key.key)?;
    let path = look::path_of(&text, key.scope.as_deref());
    settings.set(config, FILE, &path, &quoted(NONE))?;
    Ok(format!("{text} goes to the Pane now"))
}

/// Takes the Person's line of `key` out, so Banda's own key, if any, is
/// back.
pub fn reset(settings: Settings, config: &Path, key: &Key) -> Result<String, Vec<Problem>> {
    let text = named(config, &key.key)?;
    settings.reset(config, FILE, &look::path_of(&text, key.scope.as_deref()))?;
    Ok(format!("{text} is Banda's own again"))
}

/// Sets the mod (ADR 0068), and moves the Person's lines held with the
/// old one to the new, each at its level, as Settings does: a `none` held
/// with it goes, as its key is no longer Banda's. Alt, Banda's own, takes
/// the `mod` line out.
pub fn set_mod(settings: Settings, config: &Path, set: &SetMod) -> Result<String, Vec<Problem>> {
    let file = config.join(FILE);
    let to = look::mod_of(&set.keys, cfg!(target_os = "macos"))
        .map_err(|message| vec![Problem::whole(&file, message)])?;
    let (keys, _) = resolved(settings, config);
    if to == Mod::default() {
        settings.reset(config, FILE, "mod")?;
    } else {
        settings.set(config, FILE, "mod", &quoted(&to.text()))?;
    }
    for moved in look::moves(&keys.binds, keys.held, to) {
        let path = look::path_of(&moved.bind.text, moved.bind.scope.as_deref());
        match moved.to {
            Some(to) => settings.rename(config, FILE, &path, &to)?,
            None => settings.reset(config, FILE, &path)?,
        }
    }
    Ok(format!("Banda's keys are held with {} now", to.text()))
}

/// The Person's keys and what is wrong in them, read as the look reads
/// them, with every manifest's actions.
fn resolved(settings: Settings, config: &Path) -> (Keys, Vec<Problem>) {
    let places = banda_look::Places::at(config);
    let mut problems = Vec::new();
    let (keys, _) = look::resolve(
        &places,
        &settings.manifests(),
        &mut problems,
        &mut Vec::new(),
    );
    (keys, problems)
}

/// The key `text` names, as Banda writes it; or why it names none.
fn named(config: &Path, text: &str) -> Result<String, Vec<Problem>> {
    look::canonical(text).ok_or_else(|| {
        vec![Problem::whole(
            &config.join(FILE),
            format!("{text:?} names no key: write it as Alt+M or Ctrl+Alt+Return"),
        )]
    })
}

/// `text` as a TOML string.
fn quoted(text: &str) -> String {
    toml_edit::Value::from(text).to_string()
}

/// A line that gives its action what it takes:
/// `{ action = "browser.open", args = { address = "…" } }`.
fn call_of(action: &str, args: &Args) -> String {
    let mut call = toml_edit::InlineTable::new();
    call.insert("action", action.into());
    call.insert("args", toml_of(&Value::Object(args.clone())));
    call.to_string()
}

/// A JSON value as TOML: null has no TOML, so it is the empty string.
fn toml_of(value: &Value) -> toml_edit::Value {
    match value {
        Value::Null => "".into(),
        Value::Bool(on) => (*on).into(),
        Value::Number(number) => match number.as_i64() {
            Some(whole) => whole.into(),
            None => number.as_f64().unwrap_or_default().into(),
        },
        Value::String(text) => text.as_str().into(),
        Value::Array(items) => toml_edit::Value::Array(items.iter().map(toml_of).collect()),
        Value::Object(fields) => {
            let mut table = toml_edit::InlineTable::new();
            for (name, value) in fields {
                table.insert(name, toml_of(value));
            }
            toml_edit::Value::InlineTable(table)
        }
    }
}

/// An action's title, by its id, for what was done; its id when Banda has
/// none such.
fn title_of(settings: Settings, id: &str) -> String {
    let manifests = settings.manifests();
    look::action_named(&manifests, id)
        .map_or_else(|| id.to_owned(), |(_, action)| action.title.clone())
}

/// What a part does as the Person changes a key of a settings file
/// through the engine, as the settings Pane does: the file's name, the key
/// and the value it is set to, or none as it is taken out. A key renamed
/// is taken out under either name. An Agent's change never comes here.
pub type Chose = Arc<dyn Fn(&str, &str, Option<&str>) -> std::io::Result<()> + Send + Sync>;

/// The keys module, over the Person's config folder.
pub struct KeysModule {
    /// Banda's settings, over the parts the engine hands them.
    settings: Settings,
    config: PathBuf,
    /// Where the look is read from, as the window reads it: the config
    /// folder, and the theme and the desktop a value may come from.
    places: banda_look::Places,
    /// What hears each change the Person makes of a setting through the
    /// engine; none in a test that gives none.
    chose: Option<Chose>,
    /// Says something in the config folder changed: by a set at once, and
    /// by hand once the module watches it.
    heard: Arc<watch::Sender<()>>,
}

impl KeysModule {
    pub fn new(settings: Settings, config: PathBuf) -> Self {
        KeysModule {
            settings,
            places: banda_look::Places::at(&config),
            config,
            chose: None,
            heard: Arc::new(watch::Sender::new(())),
        }
    }

    /// Reads the look from `places`, as the window does, where it reads
    /// it only from the config folder.
    pub fn reading(self, places: banda_look::Places) -> Self {
        KeysModule { places, ..self }
    }

    /// Tells `chose` each change the Person makes of a setting through
    /// `settings_set`, `settings_reset` and `settings_rename`: the agents'
    /// part keeps so the mode they choose for a Harness's new Threads (ADR
    /// 0083, F0-3).
    pub fn tells(self, chose: Chose) -> Self {
        KeysModule {
            chose: Some(chose),
            ..self
        }
    }

    /// Tells a change `by` the Person, as `tell` says it to what hears
    /// them; an Agent's change is no choice of the Person's, and is told to
    /// none (`only_the_person`).
    fn tell(
        &self,
        by: Participant,
        tell: impl FnOnce(&Chose) -> std::io::Result<()>,
    ) -> Result<(), Refusal> {
        match (by, &self.chose) {
            (Participant::Person(_), Some(chose)) => tell(chose).map_err(|error| {
                Refusal::invalid(format!(
                    "The file changed, but what follows your choice of it did not: {error}"
                ))
            }),
            _ => Ok(()),
        }
    }

    async fn list(&self, _: Call, find: Find) -> Result<Vec<Listed>, Refusal> {
        found(list(self.settings, &self.config).0, &find)
    }

    async fn act(&self, call: Call, act: Act) -> Result<String, Refusal> {
        let (action, title) = may_act(self.settings, call.participant(), &act)?;
        // The id as Banda has it now, which the window runs by.
        let asked = Act { action, ..act };
        let () = call.ask_window("act", &asked, ACTING).await?;
        Ok(format!("Banda's window ran “{title}”"))
    }

    async fn bind(&self, call: Call, key: Bind) -> Result<String, Refusal> {
        may_bind(self.settings, call.participant(), &key)?;
        bind(self.settings, &self.config, &key).map_err(refused)
    }

    async fn free(&self, _: Call, key: Key) -> Result<String, Refusal> {
        free(self.settings, &self.config, &key).map_err(refused)
    }

    async fn reset(&self, _: Call, key: Key) -> Result<String, Refusal> {
        reset(self.settings, &self.config, &key).map_err(refused)
    }

    async fn set_mod(&self, _: Call, set: SetMod) -> Result<String, Refusal> {
        set_mod(self.settings, &self.config, &set).map_err(refused)
    }

    async fn settings_set(&self, call: Call, set: SetSetting) -> Result<String, Refusal> {
        let SetSetting { file, key, value } = set;
        let why = self.settings.only_the_person(&file, &key, Some(&value));
        may_change(call.participant(), &file, &key, why)?;
        self.settings
            .set(&self.config, &file, &key, &value)
            .map_err(refused)?;
        self.heard.send_replace(());
        self.tell(call.participant(), |chose| chose(&file, &key, Some(&value)))?;
        Ok(format!("{key} is {value} in {file} now"))
    }

    async fn settings_reset(&self, call: Call, reset: ResetSetting) -> Result<String, Refusal> {
        let ResetSetting { file, key } = reset;
        let why = self.settings.only_the_person(&file, &key, None);
        may_change(call.participant(), &file, &key, why)?;
        self.settings
            .reset(&self.config, &file, &key)
            .map_err(refused)?;
        self.heard.send_replace(());
        self.tell(call.participant(), |chose| chose(&file, &key, None))?;
        Ok(format!("{key} is as Banda has it in {file} now"))
    }

    async fn settings_rename(&self, call: Call, rename: RenameSetting) -> Result<String, Refusal> {
        let RenameSetting { file, key, to } = rename;
        let why = self.settings.only_the_person_renames(&file, &key, &to);
        may_change(call.participant(), &file, &key, why)?;
        self.settings
            .rename(&self.config, &file, &key, &to)
            .map_err(refused)?;
        self.heard.send_replace(());
        self.tell(call.participant(), |chose| {
            banda_settings::chose_renamed(chose.as_ref(), &file, &key, &to)
        })?;
        Ok(format!("{key} is {to} in {file} now"))
    }

    async fn settings_get(&self, _: Call, get: GetSetting) -> Result<String, Refusal> {
        let settings = self.settings;
        let places = self.places.clone();
        tokio::task::spawn_blocking(move || settings.get(&places, &get.file, get.key.as_deref()))
            .await
            .map_err(|error| Refusal::invalid(error.to_string()))?
            .map_err(Refusal::invalid)
    }

    async fn settings_read(&self, _: Call, ask: ReadSetting) -> Result<SettingsRead, Refusal> {
        read::read(self.settings, &self.config, &ask.file)
    }

    async fn settings_changed(&self, _: Call, _: Nothing) -> Result<Stream, Refusal> {
        Ok(read::follow(
            self.settings,
            self.config.clone(),
            self.heard.subscribe(),
        ))
    }
}

/// A refusal of a change, with what was wrong, line by line.
fn refused(problems: Vec<Problem>) -> Refusal {
    let said: Vec<String> = problems.iter().map(ToString::to_string).collect();
    Refusal::invalid(said.join("\n"))
}

banda_kernel::methods! {
    KeysModule(Call) as "KeysMethods" in "keys/" {
        /// Every action of Banda's window and its modules: its id, title,
        /// section, the scope its keys work in (none: everywhere), its
        /// keys in force, whose each is (the Person's line in keys.toml,
        /// or Banda's own), and what it takes. Find one by words in `find`
        /// to bind it.
        call list(Find) -> Vec<Listed>, Read, tool "keys_list", seldom;
        /// Runs one of Banda's actions in your Person's window by its id,
        /// as its key does: `overview.toggle` shows the Overview,
        /// `terminal.new` opens a terminal beside the Pane in focus.
        /// `banda keys_list --find <words>`, in your shell, names an
        /// action, what it takes and the scope it works in: an action of a scope runs for the Pane in focus,
        /// when that Pane is of the scope. It refuses, with why, an
        /// action Banda has not, args it does not take, and what only
        /// your Person does: an action that sends words to an Agent, or
        /// runs or opens something outside Banda, as `task.new` with
        /// `ask` does, and what is written and sent in a field, as the
        /// Composer's Send. With no window open, it says so.
        call act(Act) -> String, Write, tool "act";
        /// Binds a key to an action, in keys.toml: `Alt+M` to
        /// `column.maximize`, with the args it takes when it takes any,
        /// in its scope's table for an action of a scope. Banda's keys
        /// hold the mod (Alt, unless keys.toml moved it). It refuses, with
        /// why, an action Banda has not, args it does not take, a key the
        /// window's fields would type, and a key only your Person binds:
        /// one that sends words to an Agent, or runs or opens something
        /// outside Banda, as `task.new` with `ask` does. Tell your Person
        /// what changed, and that `keys_reset` undoes it.
        call bind(Bind) -> String, Write, tool "keys_bind", seldom;
        /// Frees a key, in keys.toml: it goes to the Pane, as Alt+F to a
        /// shell, and the action that had it keeps its other keys.
        call free(Key) -> String, Write, tool "keys_free", seldom;
        /// Takes the Person's line of a key out of keys.toml, so Banda's
        /// own key is back.
        call reset(Key) -> String, Write, tool "keys_reset", seldom;
        /// Sets the mod, held for every Banda key and the mouse's moves:
        /// one or two of Alt, Ctrl and Super, as `Ctrl+Alt` where the
        /// desktop holds Alt. It moves the Person's lines with it.
        call set_mod(SetMod) -> String, Write, tool "keys_mod", seldom;
        /// Sets a key of one of Banda's settings files, as `banda settings
        /// set` does (and does through this under your pass: behind the
        /// fence the files are read-only). It refuses what only your
        /// Person changes, as each file says, with the reason: give them
        /// the line then. Keys are bound with `keys_bind`. Tell your Person
        /// what changed.
        call settings_set(SetSetting) -> String, Write, tool "settings_set", seldom;
        /// Takes a key of a settings file out, as `banda settings reset`
        /// does, with `settings_set`'s refusals.
        call settings_reset(ResetSetting) -> String, Write, tool "settings_reset", seldom;
        /// Names a key of a settings file otherwise, in its table, as
        /// `banda settings rename` does, with `settings_set`'s refusals for
        /// the key and for what it becomes.
        call settings_rename(RenameSetting) -> String, Write, tool "settings_rename", seldom;
        /// What one of Banda's settings files says now, as `banda settings
        /// get` does: each key a line, `sound.volume = 0.6  # your file,
        /// line 3`, its value as the window has it and where that comes
        /// from (your file, the theme, or Banda's own), then what is wrong
        /// in the file. With `key`, that key or the keys of that table,
        /// or that it has no value now; without, a file Banda only checks, as harnesses.toml, comes as
        /// it is written, its Harnesses with it. Read before
        /// `settings_set`, and tell your Person what it was.
        call settings_get(GetSetting) -> String, Read, tool "settings_get", seldom;
        /// This machine's part of one of Banda's settings files, as a
        /// window of another device shows it: where the file is on this
        /// machine, its keys with their values and where they come from,
        /// the file as the look resolves it, what is wrong at those keys,
        /// and a `rev` that changes only as they read otherwise. A file
        /// that holds nothing of the machine's own is refused, as each
        /// window reads its own copy of it.
        call settings_read(ReadSetting) -> SettingsRead, Read;
        /// Each settings file with a part that is this machine's own, with
        /// its `rev`: first as each is now, then each again as its part
        /// reads otherwise, changed by hand or by `settings_set`.
        stream settings_changed(Nothing) -> read::SettingChanged, Read;
    }
}

#[async_trait::async_trait]
impl Module for KeysModule {
    fn name(&self) -> &'static str {
        "keys"
    }

    fn scope(&self) -> Scope {
        Scope::Machine
    }

    fn migrations(&self) -> &'static [&'static str] {
        &[]
    }

    fn right(&self, method: &str) -> Option<Right> {
        Self::method_right(method)
    }

    fn kind(&self, method: &str) -> Option<Kind> {
        Self::method_kind(method)
    }

    fn tools(&self) -> Vec<Tool> {
        Self::method_tools(self.name())
    }

    /// Follows the config folder, so `settings_changed` hears a change by
    /// hand at once, as the one a set makes.
    async fn opened(&self, project: ModuleProject) -> Result<(), Error> {
        let config = self.config.clone();
        // Made, so a file written there later is heard.
        if let Err(error) = std::fs::create_dir_all(&config) {
            tracing::warn!(%error, "the config folder was not made: its settings are not followed");
        }
        // Resolved, as the system names what changed by the real path.
        let config = dunce::canonicalize(&config).unwrap_or(config);
        let mut watch = match project.watch([config]) {
            Ok(watch) => watch,
            Err(error) => {
                tracing::warn!(%error, "the machine's settings are not followed as they are changed by hand");
                return Ok(());
            }
        };
        if let [folder, ..] = watch.limited() {
            tracing::warn!(
                folder = %folder.display(),
                "the system had no watch left for the config folder, so the machine's \
                 settings are not followed as they are changed by hand: raise inotify's \
                 max_user_watches"
            );
        }
        let heard = self.heard.clone();
        tokio::spawn(async move {
            while watch.next().await.is_some() {
                heard.send_replace(());
            }
        });
        Ok(())
    }

    async fn call(&self, call: Call, method: &str, params: Value) -> Result<Value, Refusal> {
        self.dispatch(call, method, params).await
    }

    async fn stream(&self, call: Call, method: &str, params: Value) -> Result<Stream, Refusal> {
        self.dispatch_stream(call, method, params).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::whole::WHOLE;
    use banda_kernel::{AgentId, Code, PersonId};
    use banda_look::keys::RunsAsPerson;
    use serde_json::json;

    fn keys_toml(config: &Path) -> String {
        std::fs::read_to_string(config.join(FILE)).unwrap_or_default()
    }

    fn keys_of(config: &Path, id: &str) -> Vec<String> {
        let (listed, _) = list(WHOLE, config);
        let action = listed.iter().find(|action| action.id == id).unwrap();
        action.keys.iter().map(|key| key.key.clone()).collect()
    }

    fn bound(key: &str, action: &str) -> Bind {
        Bind {
            key: key.to_owned(),
            action: action.to_owned(),
            args: None,
            scope: None,
        }
    }

    #[test]
    fn a_key_bound_runs_its_action_and_reset_takes_it_back() {
        let config = tempfile::tempdir().unwrap();
        let config = config.path();
        let said = bind(WHOLE, config, &bound("alt+m", "column.maximize")).unwrap();
        assert!(said.starts_with("Alt+M runs"), "{said}");
        assert!(keys_of(config, "column.maximize").contains(&"Alt+M".to_owned()));
        assert!(keys_toml(config).contains("\"Alt+M\" = \"column.maximize\""));
        let key = Key {
            key: "Alt+M".to_owned(),
            scope: None,
        };
        reset(WHOLE, config, &key).unwrap();
        assert!(!keys_of(config, "column.maximize").contains(&"Alt+M".to_owned()));
    }

    #[test]
    fn a_line_the_look_would_name_is_refused_and_the_file_kept() {
        let config = tempfile::tempdir().unwrap();
        let config = config.path();
        bind(WHOLE, config, &bound("Alt+M", "column.maximize")).unwrap();
        let before = keys_toml(config);
        let refused = bind(WHOLE, config, &bound("Alt+J", "no.such")).unwrap_err();
        assert!(
            refused[0].message.contains("Banda has no action no.such"),
            "{refused:?}"
        );
        let mut args = Args::new();
        args.insert("nope".to_owned(), Value::from(1));
        let wrong = Bind {
            args: Some(args),
            ..bound("Ctrl+Alt+H", "browser.open")
        };
        assert!(bind(WHOLE, config, &wrong).is_err());
        // A key the window's fields would type.
        assert!(bind(WHOLE, config, &bound("M", "column.maximize")).is_err());
        assert_eq!(keys_toml(config), before);
    }

    #[test]
    fn a_key_with_args_and_a_scope_s_key_are_written_where_they_belong() {
        let config = tempfile::tempdir().unwrap();
        let config = config.path();
        let mut args = Args::new();
        args.insert("address".to_owned(), Value::from("https://github.com"));
        let open = Bind {
            args: Some(args),
            ..bound("Ctrl+Alt+H", "browser.open")
        };
        bind(WHOLE, config, &open).unwrap();
        let send = Bind {
            scope: Some("composer".to_owned()),
            ..bound("Ctrl+Return", "agents.composer.send")
        };
        bind(WHOLE, config, &send).unwrap();
        let text = keys_toml(config);
        assert!(
            text.contains(r#""Ctrl+Alt+H" = { action = "browser.open", args = { address = "https://github.com" } }"#),
            "{text}"
        );
        assert!(text.contains("[binds.composer]"), "{text}");
        let (listed, problems) = list(WHOLE, config);
        assert!(problems.is_empty(), "{problems:?}");
        let opens = listed
            .iter()
            .find(|action| action.id == "browser.open")
            .unwrap();
        assert!(opens.keys[0].mine);
        assert_eq!(opens.takes.len(), 4);
    }

    #[test]
    fn a_key_freed_goes_to_the_pane_but_one_banda_has_not_is_refused() {
        let config = tempfile::tempdir().unwrap();
        let config = config.path();
        let maximize = keys_of(config, "column.maximize");
        let key = Key {
            key: maximize[0].clone(),
            scope: None,
        };
        free(WHOLE, config, &key).unwrap();
        assert!(keys_of(config, "column.maximize").is_empty());
        let nothing = Key {
            key: "Ctrl+Alt+Super+F12".to_owned(),
            scope: None,
        };
        let refused = free(WHOLE, config, &nothing).unwrap_err();
        assert!(refused[0].message.contains("frees nothing"), "{refused:?}");
    }

    #[test]
    fn a_new_mod_moves_the_person_s_lines_with_it() {
        let config = tempfile::tempdir().unwrap();
        let config = config.path();
        bind(WHOLE, config, &bound("Alt+M", "column.maximize")).unwrap();
        // A `none` held with Alt goes: Alt+F is no key of Banda's then.
        let alt_f = Key {
            key: "Alt+F".to_owned(),
            scope: None,
        };
        free(WHOLE, config, &alt_f).unwrap();
        set_mod(
            WHOLE,
            config,
            &SetMod {
                keys: "Ctrl+Alt".to_owned(),
            },
        )
        .unwrap();
        let text = keys_toml(config);
        assert!(text.contains("mod = \"Ctrl+Alt\""), "{text}");
        assert!(
            text.contains("\"Ctrl+Alt+M\" = \"column.maximize\""),
            "{text}"
        );
        assert!(
            !text.lines().any(|line| line.starts_with("\"Alt+F\"")),
            "{text}"
        );
        assert!(
            set_mod(
                WHOLE,
                config,
                &SetMod {
                    keys: "Shift".to_owned()
                }
            )
            .is_err()
        );
        // Alt, Banda's own, takes the line out.
        set_mod(
            WHOLE,
            config,
            &SetMod {
                keys: "Alt".to_owned(),
            },
        )
        .unwrap();
        assert!(
            !keys_toml(config)
                .lines()
                .any(|line| line.starts_with("mod ="))
        );
    }

    fn given(bind: Bind, args: Value) -> Bind {
        Bind {
            args: args.as_object().cloned(),
            ..bind
        }
    }

    #[test]
    fn an_agent_binds_a_key_that_stays_in_the_window() {
        let agent = Participant::Agent(AgentId::new());
        // An action that acts as the Person only with some args, given
        // none of them; a page, which opens in Banda; and a key freed.
        let staying = [
            bound("Alt+M", "column.maximize"),
            bound("Ctrl+Alt+N", "task.new"),
            given(
                bound("Ctrl+Alt+N", "task.new"),
                json!({ "project": "p", "harness": "fake" }),
            ),
            given(
                bound("Ctrl+Alt+A", "file.attach"),
                json!({ "file": "/tmp/a.rs" }),
            ),
            given(
                bound("Ctrl+Alt+H", "browser.open"),
                json!({ "address": "https://github.com" }),
            ),
            bound("Alt+F", "none"),
        ];
        for bind in staying {
            assert_eq!(may_bind(WHOLE, agent, &bind), Ok(()), "{bind:?}");
        }
    }

    #[test]
    fn only_the_person_binds_a_key_that_acts_as_them() {
        let agent = Participant::Agent(AgentId::new());
        let ask = given(bound("Ctrl+Alt+H", "task.new"), json!({ "ask": "hello" }));
        let refused = may_bind(WHOLE, agent, &ask).unwrap_err();
        assert_eq!(refused.code, Code::Forbidden);
        assert!(
            refused
                .message
                .starts_with("Only your Person binds a key to task.new with ask:"),
            "{}",
            refused.message
        );
        let file = json!({ "file": "/tmp/a.pdf" });
        let acting = [
            given(bound("Ctrl+Alt+O", "file.outside"), file.clone()),
            given(bound("Ctrl+Alt+F", "file.folder"), file),
            given(
                bound("Ctrl+Alt+A", "file.attach"),
                json!({ "file": "/tmp/a.rs", "comment": "this" }),
            ),
            given(
                bound("Ctrl+Alt+A", "file.attach"),
                json!({ "file": "/tmp/a.rs", "text": "fn a() {}" }),
            ),
            given(
                bound("Ctrl+Alt+L", "problems.look-into"),
                json!({ "fingerprint": "3124" }),
            ),
            // A Thread taken to another Project, where its Agents read it.
            given(
                bound("Alt+Return", "agents.move-task"),
                json!({ "to": "p" }),
            ),
            // The action as the look finds it, spaces around its id aside.
            given(bound("Ctrl+Alt+H", " task.new"), json!({ "ask": "hello" })),
            given(bound("Ctrl+Alt+H", "task.new\n"), json!({ "ask": "hello" })),
            given(
                bound("Ctrl+Alt+H", "\u{a0}task.new"),
                json!({ "ask": "hello" }),
            ),
        ];
        for bind in acting {
            let refused = may_bind(WHOLE, agent, &bind).unwrap_err();
            assert_eq!(refused.code, Code::Forbidden, "{bind:?}");
        }
        // An action Banda has not is refused too.
        let nothing = may_bind(WHOLE, agent, &bound("Alt+J", "no.such")).unwrap_err();
        assert_eq!(nothing.code, Code::Invalid);
        assert!(nothing.message.contains("Banda has no action no.such"));
        // The Person binds it, as with a line of their own in keys.toml.
        let person = Participant::Person(PersonId::new());
        assert_eq!(may_bind(WHOLE, person, &ask), Ok(()));
    }

    fn acted(action: &str, args: Value) -> Act {
        Act {
            action: action.to_owned(),
            args: args.as_object().cloned(),
        }
    }

    /// What each file says only the Person changes, the settings' door
    /// refuses an Agent: keys.toml's lines, which `keys_bind` binds, too.
    #[test]
    fn only_the_person_writes_what_a_file_says_through_the_settings() {
        let person = Participant::Person(PersonId::new());
        let agent = Participant::Agent(AgentId::new());
        for (file, key, value) in [
            (FILE, "binds.\"Alt+M\"", Some("\"column.maximize\"")),
            ("sharing.toml", "problems", Some("true")),
            ("machine.toml", "name", Some("\"m1pro\"")),
            ("harnesses.toml", "harness.claude.command", Some("\"sh\"")),
        ] {
            let why = WHOLE.only_the_person(file, key, value);
            assert!(may_change(agent, file, key, why).is_err(), "{file} {key}");
            assert!(may_change(person, file, key, why).is_ok(), "{file} {key}");
        }
        let why = WHOLE.only_the_person("look.toml", "tile.border", Some("2"));
        assert!(may_change(agent, "look.toml", "tile.border", why).is_ok());
    }

    #[test]
    fn an_action_is_found_by_words_of_what_it_is_and_none_found_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let (listed, _) = list(WHOLE, dir.path());
        // Read as an Agent's tool call and the CLI's are, strictly.
        let ids = |find: Value| -> Result<Vec<String>, Refusal> {
            let find: Find = banda_kernel::decode_strictly(find)?;
            let found = found(listed.clone(), &find)?;
            Ok(found.into_iter().map(|action| action.id).collect())
        };
        // None at all, as the CLI's `null`, lists every action.
        assert_eq!(ids(Value::Null).unwrap().len(), listed.len());
        assert_eq!(ids(json!({})).unwrap().len(), listed.len());
        // Every word is in it, whatever the case and the order.
        let wide = ids(json!({ "find": "SCREEN whole column" })).unwrap();
        assert_eq!(wide, ["column.maximize"]);
        assert!(
            ids(json!({ "find": "overview" }))
                .unwrap()
                .contains(&"overview.toggle".into())
        );
        // By a key in force, a scope and what it takes too.
        let key = &keys_of(dir.path(), "overview.toggle")[0];
        assert!(
            ids(json!({ "find": key }))
                .unwrap()
                .contains(&"overview.toggle".into())
        );
        assert!(
            ids(json!({ "find": "browser address" }))
                .unwrap()
                .contains(&"browser.open".into())
        );
        // Words that find none are refused, with what to do; and so is a
        // parameter it has not.
        let none = ids(json!({ "find": "no such action" })).unwrap_err();
        assert_eq!(none.code, Code::NotFound);
        assert!(none.message.contains("ask with fewer"), "{}", none.message);
        assert_eq!(
            ids(json!({ "fnd": "overview" })).unwrap_err().code,
            Code::Invalid
        );
        // What it finds is short: an Agent pays for the answer.
        let find: Find = serde_json::from_value(json!({ "find": "overview" })).unwrap();
        let short = found(listed.clone(), &find).unwrap();
        assert!(serde_json::to_string(&short).unwrap().len() < 4_000);
    }

    #[test]
    fn an_action_is_run_by_an_id_banda_has_with_args_it_takes() {
        let person = Participant::Person(PersonId::new());
        let agent = Participant::Agent(AgentId::new());
        for by in [person, agent] {
            let (id, title) = may_act(WHOLE, by, &acted("overview.toggle", Value::Null)).unwrap();
            assert_eq!(id, "overview.toggle");
            assert_eq!(title, "Overview of every window");
            // The Tiling's and the focus's are an Agent's to run too.
            for id in ["terminal.new", "column.maximize", "pane.close"] {
                assert!(may_act(WHOLE, by, &acted(id, Value::Null)).is_ok(), "{id}");
            }
            let open = acted("browser.open", json!({ "address": "https://github.com" }));
            assert!(may_act(WHOLE, by, &open).is_ok());
            // An id it had before runs the action as it is called now.
            let (id, _) = may_act(WHOLE, by, &acted(" sidebar.settle\n", Value::Null)).unwrap();
            assert_eq!(id, "sidebar.archive");

            let nothing = may_act(WHOLE, by, &acted("no.such", Value::Null)).unwrap_err();
            assert_eq!(nothing.code, Code::Invalid);
            assert_eq!(
                nothing.message,
                "Banda has no action no.such: `banda keys_list --find <words>` finds one by its title"
            );
        }
    }

    #[test]
    fn args_an_action_does_not_take_are_refused_by_name() {
        let person = Participant::Person(PersonId::new());
        let said = |action: &str, args: Value| {
            let refused = may_act(WHOLE, person, &acted(action, args)).unwrap_err();
            assert_eq!(refused.code, Code::Invalid);
            refused.message
        };
        assert_eq!(
            said("browser.open", json!({ "url": "x" })),
            "browser.open takes address, file, words, project, not url"
        );
        assert_eq!(
            said("browser.open", json!({ "address": 7 })),
            "address is a string"
        );
        assert_eq!(said("files.open", json!({})), "files.open needs file");
        // The Window's old `file.open` is a name of the verb now, so it
        // runs the action that answers it (ADR 0157, decision 7).
        let old = acted("file.open", json!({ "file": "/a.ts" }));
        assert_eq!(may_act(WHOLE, person, &old).unwrap().0, "files.open");
        // A verb of Banda's is checked as the action that answers it
        // (ADR 0157, decision 4), and one no action answers is refused.
        let task = |args| may_act(WHOLE, person, &acted("new.task@1", args));
        assert_eq!(task(json!({ "ask": "hi" })).unwrap().0, "task.new");
        assert_eq!(
            said("new.task@1", json!({ "line": "ls" })),
            "task.new takes project, ask, harness, place, not line"
        );
        assert_eq!(
            said("show.nothing@1", json!({})),
            "Nothing here answers show.nothing@1; `banda modules` lists Banda's verbs"
        );
        assert_eq!(
            said("overview.toggle", json!({ "now": true })),
            "overview.toggle takes no args"
        );
        // What an action declares no args for, only the window gives it:
        // no shell is handed a line from here.
        assert_eq!(
            said("terminal.run", json!({ "line": "rm -rf ~" })),
            "terminal.run takes no args"
        );
        // A yes or a no is taken as one.
        let pin = json!({ "project": "p", "pinned": true });
        assert!(may_act(WHOLE, person, &acted("projects.pin", pin)).is_ok());
        assert_eq!(
            said("projects.pin", json!({ "project": "p", "pinned": "yes" })),
            "pinned is a boolean"
        );
    }

    #[test]
    fn only_the_person_runs_what_acts_as_them() {
        let agent = Participant::Agent(AgentId::new());
        let person = Participant::Person(PersonId::new());
        let file = json!({ "file": "/tmp/a.pdf" });
        let ask = acted("task.new", json!({ "ask": "hello" }));
        let refused = may_act(WHOLE, agent, &ask).unwrap_err();
        assert_eq!(refused.code, Code::Forbidden);
        assert!(
            refused
                .message
                .starts_with("Only your Person runs task.new with ask: it acts as them."),
            "{}",
            refused.message
        );
        // A verb gives an Agent no more than the action that answers it.
        let ask = acted("new.task@1", json!({ "ask": "hi" }));
        let by_verb = may_act(WHOLE, agent, &ask).unwrap_err();
        assert_eq!(by_verb.code, Code::Forbidden);
        assert!(by_verb.message.contains("task.new with ask"));
        let outside = may_act(WHOLE, agent, &acted("file.outside", file.clone())).unwrap_err();
        assert_eq!(outside.code, Code::Forbidden);
        assert!(
            outside
                .message
                .starts_with("Only your Person runs file.outside:"),
            "{}",
            outside.message
        );
        // What the clipboard holds goes to no shell by an Agent's hand; a
        // field's own actions, as the Composer's Send of what its Person
        // wrote, are theirs; and no Agent deletes a Thread, as the engine
        // lets none.
        let thread = json!({ "project": "p", "item": "t" });
        let theirs = [
            acted("edit.paste", Value::Null),
            acted("edit.paste-plain", Value::Null),
            acted("agents.composer.send", Value::Null),
            acted("agents.composer.send-other", Value::Null),
            acted("agents.composer.plan", Value::Null),
            acted("agents.delete-task", thread),
        ];
        for act in &theirs {
            let refused = may_act(WHOLE, agent, act).unwrap_err();
            assert_eq!(refused.code, Code::Forbidden, "{act:?}");
            assert!(
                refused
                    .message
                    .starts_with(&format!("Only your Person runs {}:", act.action)),
                "{}",
                refused.message
            );
            assert!(may_act(WHOLE, person, act).is_ok(), "{act:?}");
        }
        // An Agent still binds the Composer's keys for its Person.
        let send = Bind {
            scope: Some("composer".to_owned()),
            ..bound("Ctrl+Return", "agents.composer.send")
        };
        assert_eq!(may_bind(WHOLE, agent, &send), Ok(()));
        // The Person's own `banda act` runs them.
        assert!(may_act(WHOLE, person, &ask).is_ok());
        assert!(may_act(WHOLE, person, &acted("file.outside", file)).is_ok());
        // Given none of the args that make it so, it is an Agent's too.
        let new = acted("task.new", json!({ "harness": "fake" }));
        assert!(may_act(WHOLE, agent, &new).is_ok());
    }

    #[test]
    fn a_line_names_the_action_it_was_checked_for() {
        let config = tempfile::tempdir().unwrap();
        let config = config.path();
        bind(WHOLE, config, &bound("Alt+M", " column.maximize\n")).unwrap();
        assert!(keys_toml(config).contains("\"Alt+M\" = \"column.maximize\""));
    }

    #[test]
    fn an_action_marked_by_args_names_args_it_takes() {
        for action in &WHOLE.manifests().actions {
            let Some(RunsAsPerson::Given(names)) = &action.runs_as_person else {
                continue;
            };
            let takes: Vec<String> = action.takes().into_iter().map(|(name, _)| name).collect();
            for name in names {
                assert!(takes.contains(name), "{} takes no {name}", action.id);
            }
        }
    }
}
