//! The settings module (#2296, step 12): the calls that read and write
//! Banda's settings files through the engine, for the settings Pane, `banda
//! settings` and an Agent's tools. A key is set as `banda settings set`
//! sets it, by the one writer ([`Settings::set`]), and what only the Person
//! changes is refused an Agent with the file's reason (ADR 0083).
//!
//! A machine's own settings are read through it too ([`read`](crate::read)),
//! so another device's window shows them as this machine has them (ADR
//! 0106, decision 7).
//!
//! Its methods were the keys module's, `keys.settings_set` for `set`: they
//! answer by those names too (its `app.toml`'s `was-methods`), so a window
//! or a CLI of another build still finds them.

use crate::Settings;
use crate::read::{self, ReadSetting, SettingsRead};
use banda_kernel::{
    Call, DeviceId, Error, Kind, Module, ModuleProject, Named, Nothing, Participant, Refusal,
    Right, Scope, Stream, Tool,
};
use banda_look::{Class, Problem};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::PathBuf;
use std::sync::Arc;
use tokio::sync::watch;
use toml_edit::Key;
use ts_rs::TS;

/// A key of a settings file to set, as `banda settings set` takes it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS, JsonSchema)]
#[ts(export, export_to = "settings/")]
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
#[ts(export, export_to = "settings/")]
pub struct ResetSetting {
    pub file: String,
    pub key: String,
}

/// A settings file to read, or one key or table of it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS, JsonSchema)]
#[ts(export, export_to = "settings/")]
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
#[ts(export, export_to = "settings/")]
pub struct RenameSetting {
    pub file: String,
    pub key: String,
    pub to: String,
}

banda_kernel::facts! {
    /// What the settings module writes: a key set, reset or renamed
    /// through the engine, with the command's receipt (P1-4, #3093). It
    /// says the file and the key, and what a rename made of it, never the
    /// value, as a setting may hold an address or a key. It is the
    /// machine's own, in its store.
    pub enum Fact in "settings/", version 1 {
        #[serde(rename = "set")]
        Set { file: String, key: String },
        #[serde(rename = "reset")]
        Reset { file: String, key: String },
        #[serde(rename = "renamed")]
        Renamed { file: String, key: String, to: String },
    }
}

/// Commits `fact`, about its settings file, with `call`'s receipt, as
/// soon as the file is written, so a change on disk has its fact whatever
/// follows: a resend of the command is answered from it and writes
/// nothing again.
async fn record(call: &Call, fact: Fact) -> Result<(), Refusal> {
    let author = call.participant();
    call.command(move |tx| {
        let (Fact::Set { file, .. } | Fact::Reset { file, .. } | Fact::Renamed { file, .. }) =
            &fact;
        tx.say(&fact, Some(file), author)?;
        Ok(())
    })
    .await
}

/// Which devices at the door are this machine's own window, as it paired
/// itself: what is its window's they change, as a program on it does.
/// Another is told so by the machine's name, as it is called now.
#[derive(Clone)]
pub struct OwnWindow {
    here: Arc<dyn Fn(DeviceId) -> bool + Send + Sync>,
    named: Option<watch::Receiver<Named>>,
}

impl OwnWindow {
    /// The devices `here` says are this machine's window, on a machine
    /// `named` so.
    pub fn new(
        here: impl Fn(DeviceId) -> bool + Send + Sync + 'static,
        named: watch::Receiver<Named>,
    ) -> Self {
        OwnWindow {
            here: Arc::new(here),
            named: Some(named),
        }
    }

    /// No device at the door is this machine's own window.
    pub fn none() -> Self {
        OwnWindow {
            here: Arc::new(|_| false),
            named: None,
        }
    }

    /// What a device that is not the window is told of what is its.
    fn refused(&self) -> Refusal {
        let named = self.named.as_ref().map(|named| named.borrow());
        let machine = named
            .as_deref()
            .map_or("this machine", |named| named.name.as_str());
        Refusal::forbidden(format!(
            "This belongs to the window on {machine}: change it in Banda's app there."
        ))
    }
}

/// Whether the caller of `call` may change what is `class`'s (ADR 0101,
/// decision 3), a Person and an Agent alike (#4198). The machine's own
/// keys ask `Administer`: an owner or an admin, their Agent where they
/// trust its Project. The owner's own, their copy and the machine's
/// window's, are the owner's alone (`Call::as_owner`): an admin is
/// refused them as a member is, and so is an Agent in a Task another
/// Person wrote to. What is this machine's own window's is changed only
/// from that window or a program on the machine, never another device at
/// its door, as a tab shows the machine's look (ADR 0146, decision 4).
/// `own` says which devices are its window.
async fn may_change_class(call: &Call, class: Class, own: &OwnWindow) -> Result<(), Refusal> {
    match class {
        Class::Machine => call.allowed(Right::Administer).await?,
        Class::Shared | Class::Device => call.as_owner(Right::Write).await?,
    }
    if class == Class::Device && call.device().is_some_and(|device| !(own.here)(device)) {
        return Err(own.refused());
    }
    Ok(())
}

/// Whether the caller of `call` may change `key` of the settings file
/// `name`, by its table as the writer reads it, so `"mod"` is `mod`'s.
pub async fn may_change_key(
    settings: Settings,
    call: &Call,
    own: &OwnWindow,
    name: &str,
    key: &str,
) -> Result<(), Refusal> {
    let parts = Key::parse(key).unwrap_or_default();
    let table = parts.first().map_or(key, |table| table.get());
    let class = (settings.file(name)).map_or(Class::Machine, |file| file.class_at(table));
    may_change_class(call, class, own).await
}

/// What the caller may change of one of this machine's settings files, by
/// whose copy a key is (ADR 0101, decision 3): for each, the words a
/// change of it is refused with, as `settings_set` refuses it; none where
/// they may. A window offers no change it would refuse.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS, JsonSchema)]
#[ts(export, export_to = "settings/")]
pub struct SettingsMay {
    /// The machine's own keys.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub machine: Option<String>,
    /// The Person's copy, the owner's here.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shared: Option<String>,
    /// This machine's own window's.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub device: Option<String>,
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

/// What a part does as the Person changes a key of a settings file
/// through the engine, as the settings Pane does: the file's name, the key
/// and the value it is set to, or none as it is taken out. A key renamed
/// is taken out under either name. An Agent's change never comes here.
pub type Chose = Arc<dyn Fn(&str, &str, Option<&str>) -> std::io::Result<()> + Send + Sync>;

/// The settings module, over the Person's config folder.
pub struct SettingsModule {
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
    /// Which devices at the door are this machine's own window.
    own: OwnWindow,
}

impl SettingsModule {
    pub fn new(settings: Settings, config: PathBuf) -> Self {
        SettingsModule {
            settings,
            places: banda_look::Places::at(&config),
            config,
            chose: None,
            heard: Arc::new(watch::Sender::new(())),
            own: OwnWindow::none(),
        }
    }

    /// Reads the look from `places`, as the window does, where it reads
    /// it only from the config folder.
    pub fn reading(self, places: banda_look::Places) -> Self {
        SettingsModule { places, ..self }
    }

    /// Says which devices at the door are this machine's own window, which
    /// change what is its window's ([`may_change_class`]).
    pub fn own_window(self, own: OwnWindow) -> Self {
        SettingsModule { own, ..self }
    }

    /// Whether the caller of `call` may change `key` of the file `name`.
    async fn may_change_key(&self, call: &Call, name: &str, key: &str) -> Result<(), Refusal> {
        may_change_key(self.settings, call, &self.own, name, key).await
    }

    /// Tells `chose` each change the Person makes of a setting through
    /// `set`, `reset` and `rename`: the agents' part keeps so the mode they
    /// choose for a Harness's new Threads (ADR 0083, F0-3).
    pub fn tells(self, chose: Chose) -> Self {
        SettingsModule {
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

    async fn set(&self, call: Call, set: SetSetting) -> Result<String, Refusal> {
        let SetSetting { file, key, value } = set;
        let why = self.settings.only_the_person(&file, &key, Some(&value));
        may_change(call.participant(), &file, &key, why)?;
        self.may_change_key(&call, &file, &key).await?;
        self.settings
            .set(&self.config, &file, &key, &value)
            .map_err(refused)?;
        self.heard.send_replace(());
        let fact = Fact::Set {
            file: file.clone(),
            key: key.clone(),
        };
        record(&call, fact).await?;
        self.tell(call.participant(), |chose| chose(&file, &key, Some(&value)))?;
        Ok(format!("{key} is {value} in {file} now"))
    }

    async fn reset(&self, call: Call, reset: ResetSetting) -> Result<String, Refusal> {
        let ResetSetting { file, key } = reset;
        let why = self.settings.only_the_person(&file, &key, None);
        may_change(call.participant(), &file, &key, why)?;
        self.may_change_key(&call, &file, &key).await?;
        self.settings
            .reset(&self.config, &file, &key)
            .map_err(refused)?;
        self.heard.send_replace(());
        let fact = Fact::Reset {
            file: file.clone(),
            key: key.clone(),
        };
        record(&call, fact).await?;
        self.tell(call.participant(), |chose| chose(&file, &key, None))?;
        Ok(format!("{key} is as Banda has it in {file} now"))
    }

    async fn rename(&self, call: Call, rename: RenameSetting) -> Result<String, Refusal> {
        let RenameSetting { file, key, to } = rename;
        let why = self.settings.only_the_person_renames(&file, &key, &to);
        may_change(call.participant(), &file, &key, why)?;
        self.may_change_key(&call, &file, &key).await?;
        // A key of no table takes `to` as its whole name, so may become
        // another class's.
        if Key::parse(&key).is_ok_and(|parts| parts.len() == 1) {
            self.may_change_key(&call, &file, &to).await?;
        }
        self.settings
            .rename(&self.config, &file, &key, &to)
            .map_err(refused)?;
        self.heard.send_replace(());
        let fact = Fact::Renamed {
            file: file.clone(),
            key: key.clone(),
            to: to.clone(),
        };
        record(&call, fact).await?;
        self.tell(call.participant(), |chose| {
            crate::chose_renamed(chose.as_ref(), &file, &key, &to)
        })?;
        Ok(format!("{key} is {to} in {file} now"))
    }

    async fn get(&self, call: Call, get: GetSetting) -> Result<String, Refusal> {
        let settings = self.settings;
        // Given as it is written, with the keys its Harnesses start with;
        // what is wrong in it quotes it too, for a key of its own.
        if settings.file(&get.file).is_some_and(|file| file.lists()) {
            call.allowed(Right::Write).await?;
        }
        let places = self.places.clone();
        tokio::task::spawn_blocking(move || settings.get(&places, &get.file, get.key.as_deref()))
            .await
            .map_err(|error| Refusal::invalid(error.to_string()))?
            .map_err(Refusal::invalid)
    }

    async fn read(&self, call: Call, ask: ReadSetting) -> Result<SettingsRead, Refusal> {
        let mut read = read::read(self.settings, &self.config, &ask.file)?;
        // What it reads is the machine's part.
        read.refused = (may_change_class(&call, Class::Machine, &self.own).await)
            .err()
            .map(|no| no.message);
        Ok(read)
    }

    async fn may(&self, call: Call, ask: ReadSetting) -> Result<SettingsMay, Refusal> {
        read::known(self.settings, &ask.file)?;
        // As the methods that change a key ask `Write` first.
        let write = call.allowed(Right::Write).await;
        let said = async |class| match &write {
            Err(no) => Some(no.message.clone()),
            Ok(()) => (may_change_class(&call, class, &self.own).await)
                .err()
                .map(|no| no.message),
        };
        Ok(SettingsMay {
            machine: said(Class::Machine).await,
            shared: said(Class::Shared).await,
            device: said(Class::Device).await,
        })
    }

    async fn changed(&self, _: Call, _: Nothing) -> Result<Stream, Refusal> {
        Ok(read::follow(
            self.settings,
            self.config.clone(),
            self.heard.subscribe(),
        ))
    }
}

/// A refusal of a change, with what was wrong, line by line.
/// A refusal that says each of `problems`, a line each.
pub fn refused(problems: Vec<Problem>) -> Refusal {
    let said: Vec<String> = problems.iter().map(ToString::to_string).collect();
    Refusal::invalid(said.join("\n"))
}

banda_kernel::methods! {
    SettingsModule(Call) as "SettingsMethods" in "settings/" facts Fact {
        /// Sets a key of one of Banda's settings files, as `banda settings
        /// set` does (and does through this under your pass: behind the
        /// fence the files are read-only). It refuses what only your
        /// Person changes, as each file says, the machine's own keys where
        /// they may not administer it or do not trust this Project, and
        /// the owner's own where they are not its owner or another Person
        /// wrote to this Task, with the reason: give them the line then.
        /// Keys are bound with `keys_bind`. Tell your Person what changed.
        command set(SetSetting) -> String, Write, tool "settings_set", seldom;
        /// Takes a key of a settings file out, as `banda settings reset`
        /// does, with `settings_set`'s refusals.
        command reset(ResetSetting) -> String, Write, tool "settings_reset", seldom;
        /// Names a key of a settings file otherwise, in its table, as
        /// `banda settings rename` does, with `settings_set`'s refusals for
        /// the key and for what it becomes.
        command rename(RenameSetting) -> String, Write, tool "settings_rename", seldom;
        /// What one of Banda's settings files says now, as `banda settings
        /// get` does: each key a line, `sound.volume = 0.6  # your file,
        /// line 3`, its value as the window has it and where that comes
        /// from (your file, the theme, or Banda's own), then what is wrong
        /// in the file. With `key`, that key or the keys of that table,
        /// or that it has no value now; without, a file Banda only checks, as harnesses.toml, comes as
        /// it is written, its Harnesses with it. Read before
        /// `settings_set`, and tell your Person what it was.
        call get(GetSetting) -> String, Read, tool "settings_get", seldom;
        /// This machine's part of one of Banda's settings files, as a
        /// window of another device shows it: where the file is on this
        /// machine, its keys with their values and where they come from,
        /// the file as the look resolves it, what is wrong at those keys,
        /// and a `rev` that changes only as they read otherwise. A file
        /// that holds nothing of the machine's own is refused, as each
        /// window reads its own copy of it.
        call read(ReadSetting) -> SettingsRead, Read;
        /// What you may change of one of this machine's settings files, by
        /// whose copy a key is: the machine's own (`machine`), its owner's
        /// (`shared`) and its own window's (`device`), each with the words
        /// a change of it is refused with, none where you may. A key only
        /// your Person changes is refused you with its own words still.
        call may(ReadSetting) -> SettingsMay, Read;
        /// Each settings file with a part that is this machine's own, with
        /// its `rev`: first as each is now, then each again as its part
        /// reads otherwise, changed by hand or by `settings_set`.
        stream changed(Nothing) -> read::SettingChanged, Read;
    }
}

#[async_trait::async_trait]
impl Module for SettingsModule {
    fn name(&self) -> &'static str {
        "settings"
    }

    fn was_methods(&self) -> &'static [&'static str] {
        &["keys.settings_"]
    }

    fn manifest(&self) -> &'static str {
        include_str!("../../app.toml")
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

    /// Follows the config folder, so `changed` hears a change by hand at
    /// once, as the one a set makes.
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
    use banda_kernel::{AgentId, PersonId};

    /// What each file says only the Person changes, the settings' door
    /// refuses an Agent: keys.toml's lines, which `keys_bind` binds, too.
    #[test]
    fn only_the_person_writes_what_a_file_says_through_the_settings() {
        let person = Participant::Person(PersonId::new());
        let agent = Participant::Agent(AgentId::new());
        for (file, key, value) in [
            ("keys.toml", "binds.\"Alt+M\"", Some("\"column.maximize\"")),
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
}
