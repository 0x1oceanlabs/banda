//! An App's folder, as a Person's Agent writes it (ADR 0126, decisions 1
//! and 2): plain files that a Person and an Agent both read.
//!
//! ```text
//! clients/
//!   app.toml          its id, name, about, version, api, and entry
//!   methods.json      its methods and its events, as data
//!   migrations/       001.sql, 002.sql, …: its tables, one step a file
//!   worker.mjs        its code, the entry
//! ```
//!
//! An App may be less: a site alone (`[web]`), or an MCP server alone
//! (`[mcp]`), with no methods, tables or entry of its own.
//!
//! [`Folder::read`] reads one and checks it, and what it refuses it says
//! in words an Agent can act on: the file, and what is wrong in it.

use crate::described::AppEvent;
use crate::screen;
use banda_kernel::{Does, Kind, Method, Refusal, Right, Tool};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::Mutex;

/// The file an App declares itself in, as Banda's own do (ADR 0022).
pub const MANIFEST: &str = "app.toml";
/// The file that holds its methods, as data.
pub const METHODS: &str = "methods.json";
/// The folder of its migration steps.
pub const MIGRATIONS: &str = "migrations";

/// The major of the App API this engine runs an App from a folder by.
pub const API: u32 = 1;

/// The longest an App's id may be: it prefixes its tables and its tools.
const ID_MOST: usize = 32;
/// The longest a method's name may be: it is part of its tool's.
const NAME_MOST: usize = 64;
/// The longest a file of its manifest may be, a step too.
const FILE_MOST: u64 = 1024 * 1024;

/// An App's `app.toml`, as it is written.
#[derive(Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
struct Manifest {
    id: String,
    name: String,
    about: String,
    version: String,
    api: u32,
    /// Its code. An App that is a site alone has none.
    entry: Option<String>,
    /// The site it shows in a Pane (ADR 0148, decision 4).
    web: Option<Site>,
    /// The MCP server whose tools are its own (ADR 0148, decision 5).
    mcp: Option<WrittenServer>,
    /// `app`, as every App's that is not the platform's; left out, it is.
    kind: Option<String>,
    /// Where it keeps its data (ADR 0147, decision 5): `project`, in each
    /// Project, and so it is when left out. `machine`, once on this
    /// machine, is not built yet, so it is refused.
    scope: Option<String>,
    /// Banda's own Apps are built into it, and none comes from a folder.
    #[serde(default)]
    from_banda: bool,
    /// What it needs of Banda (ADR 0082, decision 2). None is built yet,
    /// so a need in it is refused.
    #[serde(default)]
    needs: BTreeMap<String, toml::Value>,
    /// What only its Person knows, asked as it is installed (ADR 0148,
    /// decision 3), by name.
    #[serde(default)]
    settings: BTreeMap<String, AskedFor>,
}

/// `[web]` of `app.toml`, as it is written.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Site {
    address: toml::Value,
}

/// `[mcp]` of `app.toml`, as it is written.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WrittenServer {
    command: Option<String>,
    #[serde(default)]
    args: Vec<String>,
    /// A server at an address, and one started for each Task: read, and
    /// refused by name until they are built.
    url: Option<toml::Value>,
    per: Option<toml::Value>,
}

/// The MCP server of an App: a program the engine starts on the machine,
/// in the App's folder, and speaks MCP with on its stdin and stdout.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Server {
    pub command: String,
    pub args: Vec<String>,
}

impl WrittenServer {
    fn read(self) -> Result<Server, Refusal> {
        let WrittenServer {
            command,
            args,
            url,
            per,
        } = self;
        for (key, what) in [(url, "url"), (per, "per")] {
            if key.is_some() {
                return Err(invalid(
                    MANIFEST,
                    format!(
                        "[mcp] names {what}, which is not built yet: an App's MCP server is a command the engine starts, with its args."
                    ),
                ));
            }
        }
        match command.filter(|command| !command.trim().is_empty()) {
            Some(command) => Ok(Server { command, args }),
            None => Err(invalid(
                MANIFEST,
                "[mcp] command is the program that is the App's MCP server, as \"node\", with args = [\"server.mjs\"].",
            )),
        }
    }
}

/// Where an App's site is: an address written in its `app.toml`, or the
/// setting its Person gives it, which is one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Address {
    Written(String),
    Given { setting: String },
}

impl Address {
    /// The setting whose value is the address, when it is one.
    pub fn setting(&self) -> Option<&str> {
        match self {
            Address::Given { setting } => Some(setting),
            Address::Written(_) => None,
        }
    }

    /// `address` of `[web]`: text, or `{ setting = "name" }`.
    fn written(address: toml::Value) -> Option<Address> {
        match address {
            toml::Value::String(address) => Some(Address::Written(address)),
            toml::Value::Table(table) if table.len() == 1 => {
                let setting = table.get("setting")?.as_str()?.to_owned();
                Some(Address::Given { setting })
            }
            _ => None,
        }
    }
}

/// Refuses an address that is no `http` or `https` one with a host and
/// no name or password in it, in words that say `what` it is the address
/// of.
pub fn web_address(what: &str, address: &str) -> Result<(), Refusal> {
    let whole = url::Url::parse(address).is_ok_and(|url| {
        matches!(url.scheme(), "http" | "https")
            && url.host_str().is_some_and(|host| !host.is_empty())
            && url.username().is_empty()
            && url.password().is_none()
    });
    if whole {
        return Ok(());
    }
    Err(Refusal::invalid(format!(
        "{what} is {address:?}, and a site's address is as https://hub.example.com."
    )))
}

/// One `[settings.<name>]` of `app.toml`, as it is written.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AskedFor {
    about: String,
    #[serde(default)]
    secret: bool,
}

/// A value an App asks its Person for as it is installed: the address of
/// a server of theirs, a key.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Setting {
    pub name: String,
    /// What it is, in words: the Person, or their Agent, reads it to
    /// answer.
    pub about: String,
    /// A token or a key: Banda shows it to no one once it is given.
    pub secret: bool,
}

/// One method of `methods.json`, as it is written.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Written {
    kind: Kind,
    right: Option<Right>,
    about: String,
    params: Option<Value>,
    tool: Option<bool>,
    #[serde(default)]
    ui: bool,
}

/// One event of `methods.json`, as it is written.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WrittenEvent {
    /// `event`: what tells it from a method.
    #[allow(dead_code)]
    kind: String,
    about: String,
    major: Option<u32>,
    payload: Option<Value>,
    #[serde(default)]
    published: bool,
}

/// One method an App gives, checked.
#[derive(Clone, Debug, PartialEq)]
pub struct Declared {
    /// Without the App's prefix: `add`.
    pub name: String,
    pub kind: Kind,
    pub right: Right,
    /// What it does, in words: an Agent reads it as its tool's
    /// description.
    pub about: String,
    /// The JSON Schema of its params, an object's.
    pub params: Value,
    /// Whether an Agent calls it as a tool, `<app>_<method>`.
    pub tool: bool,
    /// Whether a control of the App's screen may send it: a command's
    /// `ui` (ADR 0062, decision 7).
    pub ui: bool,
}

impl Declared {
    /// Whether it reads or acts: a view writes nothing, whatever right it
    /// asks, and a call reads by its right `Read`.
    pub fn does(&self) -> Does {
        match (self.kind, self.right) {
            (Kind::View, _) | (Kind::Call, Right::Read) => Does::Read,
            _ => Does::Act,
        }
    }
}

/// An App read from its folder, and checked.
#[derive(Clone, Debug, PartialEq)]
pub struct Folder {
    pub id: String,
    pub name: String,
    pub about: String,
    pub version: String,
    pub api: u32,
    /// Its code, a file's path inside the folder; none for an App with no
    /// worker, which has no methods and no tables either.
    pub entry: Option<String>,
    /// Where the site it shows in a Pane is; none for an App with none.
    pub web: Option<Address>,
    /// Its MCP server; none for an App with none.
    pub mcp: Option<Server>,
    /// Its methods, by name.
    pub methods: Vec<Declared>,
    /// The events its commands may say, by name.
    pub events: Vec<AppEvent>,
    /// Its migration steps, in order: `migrations/001.sql` first.
    pub migrations: Vec<String>,
    /// What it asks its Person for as it is installed, by name.
    pub settings: Vec<Setting>,
}

fn invalid(file: &str, why: impl std::fmt::Display) -> Refusal {
    Refusal::invalid(format!("{file}: {why}"))
}

/// A file of the folder as text; refused when it is missing, too long or
/// not UTF-8.
fn text(folder: &Path, file: &str) -> Result<String, Refusal> {
    let path = folder.join(file);
    let long = std::fs::metadata(&path).is_ok_and(|meta| meta.len() > FILE_MOST);
    if long {
        return Err(invalid(file, "it is longer than 1 MB."));
    }
    std::fs::read_to_string(&path).map_err(|error| match error.kind() {
        std::io::ErrorKind::NotFound => {
            invalid(file, "an App's folder has one, and it is missing.")
        }
        _ => invalid(file, format!("it could not be read: {error}.")),
    })
}

/// Whether `name` is lowercase letters, then letters, digits and `_`: a
/// method's name, which is part of its tool's.
fn method_name(name: &str) -> bool {
    let mut letters = name.bytes();
    letters.next().is_some_and(|b| b.is_ascii_lowercase())
        && letters.all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
        && name.len() <= NAME_MOST
}

/// `text` kept for as long as the engine runs: the kernel takes a module's
/// name, its steps and its methods' names so. A text kept before is the
/// same one again, so an App installed again keeps only what changed.
pub(crate) fn kept(text: String) -> &'static str {
    static KEPT: Mutex<BTreeSet<&'static str>> = Mutex::new(BTreeSet::new());
    let mut kept = KEPT.lock().unwrap();
    match kept.get(text.as_str()) {
        Some(had) => had,
        None => {
            let leaked: &'static str = Box::leak(text.into_boxed_str());
            kept.insert(leaked);
            leaked
        }
    }
}

/// `steps` kept so too: an App installed again with the steps it had
/// keeps the same list.
pub(crate) fn kept_steps(steps: Vec<&'static str>) -> &'static [&'static str] {
    static KEPT: Mutex<Vec<&'static [&'static str]>> = Mutex::new(Vec::new());
    let mut kept = KEPT.lock().unwrap();
    match kept.iter().find(|had| ***had == steps[..]) {
        Some(had) => had,
        None => {
            let leaked: &'static [&'static str] = Box::leak(steps.into_boxed_slice());
            kept.push(leaked);
            leaked
        }
    }
}

/// Whether `id` may be an App's from a folder: a module's name
/// ([`banda_kernel::module_name`]), no longer than its tables' and its
/// tools' names bear.
pub fn is_id(id: &str) -> bool {
    banda_kernel::module_name(id) && id.len() <= ID_MOST
}

impl Folder {
    /// Reads the App in `folder` and checks all it says. It runs nothing.
    pub fn read(folder: &Path) -> Result<Folder, Refusal> {
        if !folder.is_dir() {
            return Err(Refusal::not_found(format!(
                "{} is not a folder.",
                folder.display()
            )));
        }
        let manifest: Manifest = toml::from_str(&text(folder, MANIFEST)?)
            .map_err(|error| invalid(MANIFEST, error.message()))?;
        let Manifest {
            id,
            name,
            about,
            version,
            api,
            entry,
            web,
            mcp,
            kind,
            scope,
            from_banda,
            needs,
            settings,
        } = manifest;
        let said = |what: &str, value: &str| {
            if value.trim().is_empty() {
                return Err(invalid(MANIFEST, format!("{what} is empty.")));
            }
            Ok(())
        };
        if !is_id(&id) {
            return Err(invalid(
                MANIFEST,
                format!(
                    "id is {id:?}, and an App's id is 1 to {ID_MOST} lowercase letters that Banda does not keep for itself, as \"clients\": it prefixes the App's methods and tables."
                ),
            ));
        }
        said("name", &name)?;
        said("about", &about)?;
        said("version", &version)?;
        if api != API {
            return Err(invalid(
                MANIFEST,
                format!("api is {api}, and this Banda runs an App written to api {API}."),
            ));
        }
        if kind.as_deref().is_some_and(|kind| kind != "app") {
            return Err(invalid(MANIFEST, "kind is \"app\", or is left out."));
        }
        match scope.as_deref() {
            None | Some("project") => {}
            Some("machine") => {
                return Err(invalid(
                    MANIFEST,
                    "scope is \"machine\", and an App that keeps its data once for the machine is not built yet: leave scope out, and it keeps it in each Project.",
                ));
            }
            Some(scope) => {
                return Err(invalid(
                    MANIFEST,
                    format!("scope is {scope:?}, and it is \"project\", or is left out."),
                ));
            }
        }
        if from_banda {
            return Err(invalid(
                MANIFEST,
                "from-banda is for the Apps built into Banda.",
            ));
        }
        if let Some(need) = needs.keys().next() {
            return Err(invalid(
                MANIFEST,
                format!("[needs] names {need}, and no need is built yet: leave [needs] empty."),
            ));
        }
        let mut asked = Vec::new();
        for (name, AskedFor { about, secret }) in settings {
            if !method_name(&name) {
                return Err(invalid(
                    MANIFEST,
                    format!(
                        "[settings] names {name:?}, and a setting's name is lowercase letters, digits and _, as \"server\"."
                    ),
                ));
            }
            said(&format!("[settings.{name}] about"), &about)?;
            asked.push(Setting {
                name,
                about,
                secret,
            });
        }
        let shaped = |site: Site| {
            Address::written(site.address).ok_or_else(|| {
                invalid(
                    MANIFEST,
                    "[web] address is the site's address, as \"https://hub.example.com\", or { setting = \"server\" }, the setting that is one.",
                )
            })
        };
        let web = web.map(shaped).transpose()?;
        match &web {
            Some(Address::Written(address)) => web_address("[web] address", address)
                .map_err(|refusal| invalid(MANIFEST, refusal.message))?,
            Some(Address::Given { setting }) => {
                let plain = |asked: &Setting| asked.name == *setting && !asked.secret;
                if !asked.iter().any(plain) {
                    return Err(invalid(
                        MANIFEST,
                        format!(
                            "[web] address names the setting {setting:?}, and [settings] has none of that name that is no secret."
                        ),
                    ));
                }
            }
            None => {}
        }
        let mcp = mcp.map(WrittenServer::read).transpose()?;
        let ((methods, events), migrations) = match &entry {
            Some(entry) => {
                let inside = Path::new(entry)
                    .components()
                    .all(|part| matches!(part, std::path::Component::Normal(_)));
                if entry.is_empty() || !inside || !folder.join(entry).is_file() {
                    return Err(invalid(
                        MANIFEST,
                        format!("entry is {entry:?}, and that is no file in the App's folder."),
                    ));
                }
                (declared(folder, &id)?, migrations(folder)?)
            }
            // A site alone, or an MCP server alone: no code of its own, so
            // no methods for it to answer and no tables for it to keep.
            None if web.is_some() || mcp.is_some() => {
                for part in [METHODS, MIGRATIONS] {
                    if folder.join(part).exists() {
                        return Err(invalid(
                            part,
                            "an App with no entry has none: its entry is the code that answers its methods and keeps its tables.",
                        ));
                    }
                }
                ((Vec::new(), Vec::new()), Vec::new())
            }
            None => {
                return Err(invalid(
                    MANIFEST,
                    "an App has an entry, the code a worker runs, a [web], the site it shows, or an [mcp], the MCP server whose tools are its own.",
                ));
            }
        };
        Ok(Folder {
            methods,
            events,
            migrations,
            web,
            mcp,
            id,
            name,
            about,
            version,
            api,
            entry,
            settings: asked,
        })
    }

    /// Reads the App in `folder` as [`Folder::read`] does, and tries its
    /// steps ([`Folder::tried`]). It runs none of its code.
    pub fn check(folder: &Path) -> Result<Folder, Refusal> {
        let app = Folder::read(folder)?;
        app.tried()?;
        Ok(app)
    }

    /// Tries its steps as a Project's store would run them, on a database
    /// of its own that is not kept: a step that would turn the App off
    /// there is refused here, with why. Its tables there are empty, so a
    /// step that fails only over what a Project holds passes.
    pub(crate) fn tried(&self) -> Result<(), Refusal> {
        let steps: Vec<&str> = self.migrations.iter().map(String::as_str).collect();
        banda_kernel::try_steps(kept(self.id.clone()), &steps)
            .map_err(|why| invalid(MIGRATIONS, why))
    }

    /// The method it declares by this name.
    pub fn declared(&self, name: &str) -> Option<&Declared> {
        self.methods.iter().find(|declared| declared.name == name)
    }

    /// The event it declares by this name.
    pub fn event(&self, name: &str) -> Option<&AppEvent> {
        self.events.iter().find(|event| event.name == name)
    }

    /// The name an Agent calls `method` by, as a tool.
    pub fn tool_name(&self, method: &str) -> String {
        format!("{}_{method}", self.id)
    }

    /// The events it publishes: what a Task may wait on (ADR 0217).
    pub fn published(&self) -> impl Iterator<Item = &AppEvent> {
        self.events.iter().filter(|event| event.published)
    }

    /// What it tells the Agents that wait on it, as its Person reads it
    /// where it is installed: each event it publishes, by its `about`.
    pub fn tells(&self) -> Vec<String> {
        self.published().map(|event| event.about.clone()).collect()
    }

    /// Whether it answers `screen`, its screens as text for an Agent (ADR
    /// 0139): an App with a view does, unless a method of its own has the
    /// name.
    pub fn reads_screens(&self) -> bool {
        self.declared(screen::METHOD).is_none() && screen::views(self).next().is_some()
    }

    /// Its methods as `apps.describe` lists them.
    pub fn described(&self) -> Vec<Method> {
        let screen = self.reads_screens().then(|| Method {
            name: screen::METHOD,
            kind: Kind::Call,
            right: Right::Read,
            does: Does::Read,
            tool: Some(kept(self.tool_name(screen::METHOD))),
            seldom: false,
            pass: false,
            guest: false,
            here: false,
            about: screen::about(self),
        });
        self.methods
            .iter()
            .map(|method| Method {
                name: kept(method.name.clone()),
                kind: method.kind,
                right: method.right,
                does: method.does(),
                tool: method.tool.then(|| kept(self.tool_name(&method.name))),
                seldom: false,
                pass: false,
                guest: false,
                here: false,
                about: method.about.clone(),
            })
            .chain(screen)
            .collect()
    }

    /// Its methods an Agent calls as tools (ADR 0126, decision 2), and
    /// `screen` (ADR 0139).
    pub fn tools(&self) -> Vec<Tool> {
        let screen = self.reads_screens().then(|| Tool {
            name: self.tool_name(screen::METHOD),
            method: format!("{}.{}", self.id, screen::METHOD),
            kind: Kind::Call,
            does: Does::Read,
            description: screen::about(self),
            schema: screen::schema(self),
            was: Vec::new(),
            seldom: false,
            harmless: false,
        });
        (self.methods.iter())
            .filter(|method| method.tool)
            .map(|method| Tool {
                name: self.tool_name(&method.name),
                method: format!("{}.{}", self.id, method.name),
                // A tool's kind says only whether to send it again: a
                // view goes as a call does.
                kind: match method.kind {
                    Kind::View => Kind::Call,
                    kind => kind,
                },
                does: method.does(),
                description: method.about.clone(),
                schema: method.params.clone(),
                was: Vec::new(),
                seldom: false,
                harmless: false,
            })
            .chain(screen)
            .collect()
    }
}

/// `methods.json` as it is written: what it declares by name, in its
/// order, a name written twice kept twice, so it is refused and neither is
/// lost.
struct Named(Vec<(String, Value)>);

impl<'de> Deserialize<'de> for Named {
    fn deserialize<D: serde::Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        struct Pairs;
        impl<'de> serde::de::Visitor<'de> for Pairs {
            type Value = Named;
            fn expecting(&self, says: &mut std::fmt::Formatter) -> std::fmt::Result {
                says.write_str("an object")
            }
            fn visit_map<A: serde::de::MapAccess<'de>>(
                self,
                mut map: A,
            ) -> Result<Named, A::Error> {
                let mut pairs = Vec::new();
                while let Some(pair) = map.next_entry()? {
                    pairs.push(pair);
                }
                Ok(Named(pairs))
            }
        }
        from.deserialize_map(Pairs)
    }
}

/// The schema of an object with nothing said of what it holds: what a
/// method's params and an event's payload are when left out.
fn any_object() -> Value {
    json!({ "type": "object", "properties": {} })
}

/// The methods and the events `methods.json` declares, each by name.
fn declared(folder: &Path, id: &str) -> Result<(Vec<Declared>, Vec<AppEvent>), Refusal> {
    let Named(mut written) = serde_json::from_str(&text(folder, METHODS)?).map_err(|error| {
        invalid(
            METHODS,
            format!("it is an object of methods and events by name: {error}."),
        )
    })?;
    // By name, as they have always been listed: a name written twice is
    // then beside itself.
    written.sort_by(|one, other| one.0.cmp(&other.0));
    if let Some(twice) = written.windows(2).find(|pair| pair[0].0 == pair[1].0) {
        return Err(invalid(
            METHODS,
            format!(
                "{}: it is written twice: a method and an event each have a name of their own.",
                twice[0].0
            ),
        ));
    }
    let mut methods = Vec::with_capacity(written.len());
    let mut events = Vec::new();
    for (name, method) in written {
        let wrong = |why: String| invalid(METHODS, format!("{name}: {why}"));
        if !method_name(&name) {
            return Err(wrong(
                "a method's name, and an event's, starts with a lowercase letter, then letters, digits and _."
                    .into(),
            ));
        }
        let kind = method.get("kind").and_then(Value::as_str);
        if kind.is_some_and(|kind| !["call", "command", "view", "event"].contains(&kind)) {
            return Err(wrong(
                "kind is \"call\", \"command\", \"view\" or \"event\".".into(),
            ));
        }
        // An event is written beside the methods, and is told from one by
        // its kind.
        if kind == Some("event") {
            let WrittenEvent {
                kind: _,
                about,
                major,
                payload,
                published,
            } = serde_json::from_value(method).map_err(|error| wrong(format!("{error}.")))?;
            if about.trim().is_empty() {
                return Err(wrong(
                    "about is empty: say in words what happened, for what hears the event reads it."
                        .into(),
                ));
            }
            let major = major.unwrap_or(1);
            if major == 0 {
                return Err(wrong("major is 1 or more: 1 when left out.".into()));
            }
            let payload = payload.unwrap_or_else(any_object);
            if payload.get("type") != Some(&json!("object")) {
                return Err(wrong(
                    "payload is a JSON Schema of an object, with \"type\": \"object\": what the event holds, by name."
                        .into(),
                ));
            }
            events.push(AppEvent {
                name,
                about: about.trim().to_owned(),
                major,
                payload,
                published,
            });
            continue;
        }
        let Written {
            kind,
            right,
            about,
            params,
            tool,
            ui,
        } = serde_json::from_value(method).map_err(|error| wrong(format!("{error}.")))?;
        if ui && kind != Kind::Command {
            return Err(wrong(
                "\"ui\" marks a command a control of the App's screen may send: this is no command."
                    .into(),
            ));
        }
        if about.trim().is_empty() {
            return Err(wrong(
                "about is empty: say in words what the method does, for an Agent reads it.".into(),
            ));
        }
        let right = right.unwrap_or(match kind {
            Kind::Command => Right::Write,
            _ => Right::Read,
        });
        if (kind, right) == (Kind::Command, Right::Read) {
            return Err(wrong(
                "a command changes what the App keeps: its right is \"write\".".into(),
            ));
        }
        // To decide for a Person, to run programs as them, to say what is
        // trusted and to administer the machine are no App's from a folder.
        if matches!(
            right,
            Right::Decide | Right::Run | Right::Trust | Right::Administer
        ) {
            return Err(wrong("right is \"read\", \"write\" or \"manage\".".into()));
        }
        let params = params.unwrap_or_else(any_object);
        if params.get("type") != Some(&json!("object")) {
            return Err(wrong(format!(
                "params is a JSON Schema of an object, with \"type\": \"object\": {id}.{name} takes its params by name."
            )));
        }
        methods.push(Declared {
            name,
            kind,
            right,
            about: about.trim().to_owned(),
            params,
            // A view's answer is a screen for a client to draw: no
            // Agent's tool unless the App says so.
            tool: tool.unwrap_or(kind != Kind::View),
            ui,
        });
    }
    Ok((methods, events))
}

/// The steps in `migrations/`, `001.sql` first, with none left out. An App
/// that keeps nothing has no such folder.
fn migrations(folder: &Path) -> Result<Vec<String>, Refusal> {
    let dir = folder.join(MIGRATIONS);
    if !dir.exists() {
        return Ok(Vec::new());
    }
    let wrong = |why: String| invalid(MIGRATIONS, why);
    let entries = std::fs::read_dir(&dir).map_err(|error| wrong(format!("{error}.")))?;
    let mut names: Vec<String> = entries
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| !name.starts_with('.'))
        .collect();
    names.sort();
    let mut steps = Vec::with_capacity(names.len());
    for (step, name) in (1..).zip(names) {
        let expected = format!("{step:03}.sql");
        if name != expected {
            return Err(wrong(format!(
                "it holds {name} where {expected} is next: the steps are 001.sql, 002.sql, … with none left out."
            )));
        }
        let file = format!("{MIGRATIONS}/{name}");
        let script = text(folder, &file)?;
        if script.trim().is_empty() {
            return Err(invalid(&file, "it is empty."));
        }
        steps.push(script);
    }
    Ok(steps)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use banda_kernel::Code;

    const MANIFEST_OK: &str = "id = \"clients\"\nname = \"Clients\"\nabout = \"The people I work with.\"\nversion = \"0.1.0\"\napi = 1\nentry = \"worker.mjs\"\n";

    /// A clients App's folder, with `files` over its own.
    pub(crate) fn app(files: &[(&str, &str)]) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        let own = [
            (MANIFEST, MANIFEST_OK),
            (
                METHODS,
                r#"{ "find": { "kind": "call", "about": "The clients in a city." } }"#,
            ),
            (
                "migrations/001.sql",
                "CREATE TABLE clients_people (name TEXT)",
            ),
            ("worker.mjs", "export const methods = {}"),
        ];
        for (file, text) in own.iter().chain(files) {
            let path = dir.path().join(file);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
        dir
    }

    #[test]
    fn a_folder_reads_as_its_app_with_its_methods_and_steps() {
        let methods = r#"{
            "add": { "kind": "command", "about": " Adds a client. ", "ui": true,
                     "params": { "type": "object", "required": ["name"] } },
            "purge": { "kind": "command", "right": "manage", "about": "Forgets all.", "tool": false },
            "find": { "kind": "call", "about": "The clients in a city." },
            "home": { "kind": "view", "about": "The clients, and a form to add one." },
            "added": { "kind": "event", "about": " A client was added. " },
            "merged": { "kind": "event", "about": "Two clients became one.", "major": 2,
                        "published": true,
                        "payload": { "type": "object", "required": ["into"] } }
        }"#;
        let dir = app(&[
            (METHODS, methods),
            (
                "migrations/002.sql",
                "ALTER TABLE clients_people ADD COLUMN city TEXT",
            ),
        ]);
        let read = Folder::read(dir.path()).unwrap();
        assert_eq!(
            (&*read.id, &*read.version, read.api),
            ("clients", "0.1.0", 1)
        );
        assert_eq!(read.migrations.len(), 2);
        let said: Vec<_> = (read.methods.iter())
            .map(|m| (&*m.name, m.kind, m.right, m.tool))
            .collect();
        assert_eq!(
            said,
            [
                ("add", Kind::Command, Right::Write, true),
                ("find", Kind::Call, Right::Read, true),
                // A view reads, and is a screen: no tool unless it says so.
                ("home", Kind::View, Right::Read, false),
                ("purge", Kind::Command, Right::Manage, false),
            ]
        );
        // Its events are beside its methods, and are none of them: an
        // event is version 1 and the App's own unless it says so.
        assert_eq!(
            read.event("added"),
            Some(&AppEvent {
                name: "added".into(),
                about: "A client was added.".into(),
                major: 1,
                payload: json!({ "type": "object", "properties": {} }),
                published: false,
            })
        );
        let merged = read.event("merged").unwrap();
        assert_eq!((merged.major, merged.published), (2, true));
        assert_eq!(read.events.len(), 2);
        // Only the command marked so may be sent from the App's screen.
        let ui: Vec<_> = (read.methods.iter()).filter(|m| m.ui).collect();
        assert_eq!(ui.len(), 1);
        assert_eq!(ui[0].name, "add");
        // A method with no params takes an object with nothing in it.
        assert_eq!(
            read.methods[1].params,
            json!({ "type": "object", "properties": {} })
        );
        // Each is an Agent's tool by its App's name, but those left out;
        // and `screen`, as it has a view (ADR 0139).
        let tools: Vec<_> = read
            .tools()
            .into_iter()
            .map(|t| (t.name, t.method))
            .collect();
        assert_eq!(
            tools,
            [
                ("clients_add".to_owned(), "clients.add".to_owned()),
                ("clients_find".to_owned(), "clients.find".to_owned()),
                ("clients_screen".to_owned(), "clients.screen".to_owned()),
            ]
        );
        let described = read.described();
        assert_eq!(described[0].about, "Adds a client.");
        assert_eq!(
            (described[0].does, described[1].does),
            (Does::Act, Does::Read)
        );
        assert_eq!(
            (described[1].tool, described[2].tool),
            (Some("clients_find"), None)
        );
    }

    #[test]
    fn what_is_wrong_in_a_folder_is_said_by_its_file() {
        let manifest = |change: &str| {
            let (from, to) = change.split_once(" -> ").unwrap();
            MANIFEST_OK.replace(from, to)
        };
        let cases: [(&str, String, &str); 37] = [
            (
                MANIFEST,
                manifest("\"clients\" -> \"Clients2\""),
                "app.toml: id is \"Clients2\"",
            ),
            (
                MANIFEST,
                manifest("\"clients\" -> \"json\""),
                "app.toml: id is \"json\"",
            ),
            (
                MANIFEST,
                manifest("api = 1 -> api = 2"),
                "app.toml: api is 2",
            ),
            (
                MANIFEST,
                manifest("\"worker.mjs\" -> \"../worker.mjs\""),
                "app.toml: entry is \"../worker.mjs\"",
            ),
            (
                MANIFEST,
                manifest("\"worker.mjs\" -> \"gone.mjs\""),
                "app.toml: entry is \"gone.mjs\"",
            ),
            (
                MANIFEST,
                manifest("about = \"The people I work with.\" -> about = \" \""),
                "app.toml: about is empty",
            ),
            (
                MANIFEST,
                format!("{MANIFEST_OK}from-banda = true\n"),
                "app.toml: from-banda",
            ),
            (
                MANIFEST,
                format!("{MANIFEST_OK}[mcp]\nurl = \"https://hub.example.com/mcp\"\n"),
                "app.toml: [mcp] names url, which is not built yet",
            ),
            (
                MANIFEST,
                format!("{MANIFEST_OK}[mcp]\ncommand = \"node\"\nper = \"task\"\n"),
                "app.toml: [mcp] names per, which is not built yet",
            ),
            (
                MANIFEST,
                format!("{MANIFEST_OK}[mcp]\nargs = [\"server.mjs\"]\n"),
                "app.toml: [mcp] command is the program",
            ),
            (
                MANIFEST,
                format!("{MANIFEST_OK}[mcp]\ncommand = \"node\"\nshell = true\n"),
                "app.toml: unknown field `shell`",
            ),
            (
                MANIFEST,
                format!("{MANIFEST_OK}scope = \"machine\"\n"),
                "app.toml: scope is \"machine\", and an App that keeps its data once for the machine is not built yet",
            ),
            (
                MANIFEST,
                format!("{MANIFEST_OK}scope = \"person\"\n"),
                "app.toml: scope is \"person\", and it is \"project\", or is left out.",
            ),
            (
                MANIFEST,
                format!("{MANIFEST_OK}[needs]\nnet = [\"example.com\"]\n"),
                "app.toml: [needs] names net",
            ),
            (
                MANIFEST,
                format!("{MANIFEST_OK}[web]\naddress = \"hub.example.com\"\n"),
                "app.toml: [web] address is \"hub.example.com\"",
            ),
            (
                MANIFEST,
                format!("{MANIFEST_OK}[web]\naddress = {{ setting = \"server\" }}\n"),
                "app.toml: [web] address names the setting \"server\"",
            ),
            (
                MANIFEST,
                format!(
                    "{MANIFEST_OK}[settings.key]\nabout = \"A key.\"\nsecret = true\n\n[web]\naddress = {{ setting = \"key\" }}\n"
                ),
                "app.toml: [web] address names the setting \"key\"",
            ),
            (
                MANIFEST,
                manifest("entry = \"worker.mjs\"\n -> "),
                "app.toml: an App has an entry",
            ),
            (
                MANIFEST,
                manifest(
                    "entry = \"worker.mjs\"\n -> [web]\naddress = \"https://hub.example.com\"\n",
                ),
                "methods.json: an App with no entry has none",
            ),
            (
                MANIFEST,
                format!("{MANIFEST_OK}[settings.Server]\nabout = \"Your server.\"\n"),
                "app.toml: [settings] names \"Server\"",
            ),
            (
                MANIFEST,
                format!("{MANIFEST_OK}[settings.server]\nabout = \"\"\n"),
                "app.toml: [settings.server] about is empty",
            ),
            (
                MANIFEST,
                format!("{MANIFEST_OK}[settings.server]\nabout = \"Your server.\"\nask = true\n"),
                "app.toml: unknown field `ask`",
            ),
            (
                MANIFEST,
                format!("{MANIFEST_OK}colour = \"red\"\n"),
                "app.toml: unknown field `colour`",
            ),
            (
                METHODS,
                "[]".into(),
                "methods.json: it is an object of methods and events by name",
            ),
            (
                METHODS,
                r#"{ "Find": { "kind": "call", "about": "x" } }"#.into(),
                "methods.json: Find: a method's name",
            ),
            (
                METHODS,
                r#"{ "find": { "kind": "stream", "about": "x" } }"#.into(),
                "methods.json: find: kind is",
            ),
            (
                METHODS,
                r#"{ "added": { "kind": "fact", "about": "x" } }"#.into(),
                "methods.json: added: kind is \"call\", \"command\", \"view\" or \"event\".",
            ),
            (
                METHODS,
                r#"{ "add": { "kind": "command", "about": "x" }, "add": { "kind": "event", "about": "x" } }"#
                    .into(),
                "methods.json: add: it is written twice",
            ),
            (
                METHODS,
                r#"{ "find": { "kind": "call", "about": "" } }"#.into(),
                "methods.json: find: about is empty",
            ),
            (
                METHODS,
                r#"{ "add": { "kind": "command", "right": "read", "about": "x" } }"#.into(),
                "methods.json: add: a command changes",
            ),
            (
                METHODS,
                r#"{ "add": { "kind": "command", "right": "run", "about": "x" } }"#.into(),
                "methods.json: add: right is",
            ),
            (
                METHODS,
                r#"{ "find": { "kind": "call", "about": "x", "params": { "type": "string" } } }"#
                    .into(),
                "methods.json: find: params is a JSON Schema of an object",
            ),
            (
                METHODS,
                r#"{ "find": { "kind": "call", "about": "x", "ui": true } }"#.into(),
                "methods.json: find: \"ui\" marks a command",
            ),
            (
                METHODS,
                r#"{ "added": { "kind": "event", "about": " " } }"#.into(),
                "methods.json: added: about is empty: say in words what happened",
            ),
            (
                METHODS,
                r#"{ "added": { "kind": "event", "about": "x", "major": 0 } }"#.into(),
                "methods.json: added: major is 1 or more",
            ),
            (
                METHODS,
                r#"{ "added": { "kind": "event", "about": "x", "payload": { "type": "array" } } }"#
                    .into(),
                "methods.json: added: payload is a JSON Schema of an object",
            ),
            (
                METHODS,
                r#"{ "added": { "kind": "event", "about": "x", "right": "read" } }"#.into(),
                "methods.json: added: unknown field `right`",
            ),
        ];
        for (file, text, words) in cases {
            let dir = app(&[(file, &text)]);
            let refused = Folder::read(dir.path()).unwrap_err();
            assert_eq!(refused.code, Code::Invalid, "{text}");
            assert!(refused.message.starts_with(words), "{}", refused.message);
        }
        // A step left out, or an empty one.
        let gap = app(&[("migrations/003.sql", "SELECT 1")]);
        let refused = Folder::read(gap.path()).unwrap_err();
        assert!(
            refused
                .message
                .starts_with("migrations: it holds 003.sql where 002.sql is next"),
            "{}",
            refused.message
        );
        let empty = app(&[("migrations/002.sql", " \n")]);
        let refused = Folder::read(empty.path()).unwrap_err();
        assert_eq!(refused.message, "migrations/002.sql: it is empty.");
        // A file that is not there.
        let bare = tempfile::tempdir().unwrap();
        let refused = Folder::read(bare.path()).unwrap_err();
        assert!(
            refused
                .message
                .starts_with("app.toml: an App's folder has one"),
            "{}",
            refused.message
        );
    }

    #[test]
    fn a_check_tries_the_steps_as_a_project_would_run_them() {
        assert_eq!(Folder::check(app(&[]).path()).unwrap().migrations.len(), 1);
        let cases = [
            ("CREATE TABEL clients_notes (id INTEGER)", "syntax error"),
            ("CREATE TABLE notes (id INTEGER)", "not authorized"),
            (
                "INSERT INTO clients_peple (name) VALUES ('x')",
                "no such table",
            ),
        ];
        for (step, why) in cases {
            let dir = app(&[("migrations/002.sql", step)]);
            let refused = Folder::check(dir.path()).unwrap_err();
            assert_eq!(refused.code, Code::Invalid, "{step}");
            let words = "migrations: Step 2 of its tables failed:";
            assert!(refused.message.starts_with(words), "{}", refused.message);
            assert!(refused.message.contains(why), "{}", refused.message);
            // Read alone, it is the folder it says it is.
            assert!(Folder::read(dir.path()).is_ok());
        }
    }

    #[test]
    fn an_app_may_be_an_mcp_server_alone() {
        let manifest = MANIFEST_OK.replace(
            "entry = \"worker.mjs\"\n",
            "[mcp]\ncommand = \"node\"\nargs = [\"server.mjs\"]\n",
        );
        let dir = app(&[(MANIFEST, &manifest)]);
        std::fs::remove_file(dir.path().join(METHODS)).unwrap();
        std::fs::remove_dir_all(dir.path().join(MIGRATIONS)).unwrap();
        let read = Folder::read(dir.path()).unwrap();
        let server = Server {
            command: "node".to_owned(),
            args: vec!["server.mjs".to_owned()],
        };
        assert_eq!(read.mcp, Some(server));
        // Its tools are what its server lists, once it is installed.
        assert!(read.methods.is_empty() && read.tools().is_empty());
    }

    #[test]
    fn an_app_may_say_that_its_data_is_each_projects() {
        let scoped = format!("{MANIFEST_OK}scope = \"project\"\n");
        assert!(Folder::read(app(&[(MANIFEST, &scoped)]).path()).is_ok());
    }

    #[test]
    fn an_app_that_keeps_nothing_has_no_steps() {
        let dir = app(&[]);
        std::fs::remove_dir_all(dir.path().join(MIGRATIONS)).unwrap();
        assert!(Folder::read(dir.path()).unwrap().migrations.is_empty());
    }
}
