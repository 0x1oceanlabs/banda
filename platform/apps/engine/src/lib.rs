//! The apps module: the Apps on this machine.
//!
//! - `apps.describe` answers every App and platform part this engine
//!   runs, each with its methods (ADR 0082, decision 2): Banda's own, as
//!   the engine's scan of their manifests found them, then the installed
//!   Apps it serves. The engine's `welcome` lists the same Apps by their
//!   versions, and its stream `machine.apps` says the list again as it
//!   changes.
//! - `apps.install` installs an App from a folder, which a Person's Agent
//!   writes (ADR 0126): it reads the folder and checks it
//!   ([`folder::Folder`]), copies it into Banda's data
//!   ([`installed::Installed`]), and adds it to the running engine, in the
//!   place of the one installed before. `apps.installed` lists them and
//!   `apps.remove` takes one away.
//! - `apps.export` streams what an App keeps in a Project, its events and
//!   its tables, as lines anyone can read (ADR 0085, decision 10).
//!
//! It is a module of the machine: an App is installed on a machine, and
//! keeps its data in each Project (ADR 0085, decision 5). An Agent's pass
//! reaches its methods, and installs only from a folder inside its own
//! Project: there is no click, for the App runs as the Person's user, as
//! the Agent's shell does (what we build, Decided).
//!
//! The kernel takes each installed App as a module of its own
//! ([`served::Served`]), whose calls go to the App's worker ([`worker`]):
//! those installed before, as the engine builds it ([`Apps::at_start`]),
//! and each as it is installed, through the kernel's
//! [`Registry`](banda_kernel::Registry). An install is staged, taken and
//! then kept, in that order: the engine runs no copy it did not take, and
//! one it refused leaves the App as it ran.

mod fact;
mod fetched;
pub use fetched::is_address;
pub mod folder;
pub mod installed;
pub mod new;
mod params;
mod screen;
pub mod served;
pub mod server;
pub mod tree;
mod worker;

use banda_kernel::{
    App, AppMethods, Call, Code, Kind, Module, Nothing, ProjectId, Reach, Refusal, Registry, Right,
    Scope, Stream, TurnedOff, now_ms,
};
use banda_system::host::Node;
use fact::Fact;
use folder::{Address, Folder};
use installed::{Given, Install as Kept, Installed, InstalledFrom, Repository};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use served::{Served, Turns};
use server::Listed;
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;
use ts_rs::TS;

/// The apps module.
#[derive(Clone)]
pub struct Apps {
    /// Banda's own Apps and parts, which the engine was built with.
    own: Arc<[AppMethods]>,
    installed: Installed,
    /// How it adds an installed App to the running engine; with none, an
    /// App is installed and runs nothing.
    registry: Option<Registry>,
    /// The Node an App's worker runs on; none where this machine has none.
    node: Option<Node>,
    /// How long an App's method has to answer, when it is not what a
    /// worker's and a server's tool each have (a test's).
    answers_within: Option<Duration>,
    serving: Arc<Serving>,
}

/// The installed Apps the engine serves now.
#[derive(Default)]
struct Serving {
    /// Each as `apps.describe` lists it, in the order they were added.
    apps: Mutex<Vec<AppMethods>>,
    /// The turns of each App's commands, by its id: they outlive the
    /// module that serves it, so one put in its place keeps to them.
    turns: Mutex<HashMap<String, Turns>>,
    /// Banda's loop for a worker, a file written once.
    runner: OnceLock<PathBuf>,
    /// Held while an App is installed or removed, so one is done before
    /// the next begins: two at once could leave the engine serving an App
    /// whose copy the other took away.
    changing: tokio::sync::Mutex<()>,
}

/// Where to install an App from: a folder on this machine, or a git
/// repository.
#[derive(Debug, Deserialize, JsonSchema, TS)]
#[ts(export, export_to = "apps/")]
pub struct Install {
    /// The App's folder: absolute, or from the Project's folder for an
    /// Agent. With `git`, the App's folder in the repository, from its
    /// root; the root itself when left out.
    #[ts(optional)]
    #[serde(default)]
    pub folder: Option<String>,
    /// The address of the git repository to fetch the App from, as git
    /// takes it: `https://github.com/owner/name`.
    #[ts(optional)]
    #[serde(default)]
    pub git: Option<String>,
    /// With `git`, the branch, tag or commit to take; what the repository
    /// calls HEAD when left out.
    #[ts(optional)]
    #[serde(default)]
    pub rev: Option<String>,
    /// What the App asks its Person for in `[settings]` of its app.toml,
    /// by name: the address of a server of theirs, a key. One that is
    /// left out keeps the value it had; one it never had is refused, with
    /// what it is. An Agent gives those the App has none of yet; one the
    /// Person gave is theirs to change (`apps.set`).
    #[ts(optional)]
    #[serde(default)]
    pub settings: Option<BTreeMap<String, String>>,
    /// With `git`, the commit a look read (`apps.look`): an install of a
    /// repository that has another now is refused, so what is installed
    /// is what was looked at. The record follows `rev` as without it.
    #[ts(optional)]
    #[serde(default)]
    pub at: Option<String>,
}

/// Where an App to look at is: its folder or its git URL, as an install
/// names it ([`Install`]), with nothing to give it.
#[derive(Debug, Deserialize, JsonSchema, TS)]
#[ts(export, export_to = "apps/")]
pub struct Look {
    /// The App's folder: absolute. With `git`, the App's folder in the
    /// repository, from its root; the root itself when left out.
    #[ts(optional)]
    #[serde(default)]
    pub folder: Option<String>,
    /// The address of the git repository the App is in, as git takes it.
    #[ts(optional)]
    #[serde(default)]
    pub git: Option<String>,
    /// With `git`, the branch, tag or commit to look at; what the
    /// repository calls HEAD when left out.
    #[ts(optional)]
    #[serde(default)]
    pub rev: Option<String>,
}

/// What an App is, read where it is before it is installed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "apps/")]
pub struct Looked {
    pub id: String,
    pub name: String,
    /// What it is for, in words.
    pub about: String,
    pub version: String,
    /// The major of the App API it is written to.
    pub api: u32,
    /// Its folder: on this machine, or in the repository `git` names,
    /// from its root.
    #[ts(type = "string")]
    pub from: PathBuf,
    /// The repository it was read from, with the commit that was read;
    /// none for a folder on this machine.
    #[ts(optional)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub git: Option<Repository>,
    /// What it asks its Person for, each with what they gave an App of
    /// its id installed already: an install keeps those, and asks for
    /// the rest.
    pub settings: Vec<SettingGiven>,
    /// The address of the site it shows in a Pane: written in its
    /// app.toml, or what its Person gave already for the setting it
    /// names. Left out for an App with none, and for one not given yet.
    #[ts(optional)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub web: Option<String>,
    /// Whether it shows a site in a Pane.
    pub site: bool,
    /// Whether it runs code on this machine: a worker, with methods that
    /// are Agents' tools.
    pub code: bool,
    /// Whether it keeps data in each Project: tables, or what its
    /// commands tell.
    pub data: bool,
    /// The version of it installed on this machine now; none when it is
    /// not installed.
    #[ts(optional)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub installed: Option<String>,
}

/// A value to give an installed App.
#[derive(Debug, Deserialize, JsonSchema, TS)]
#[ts(export, export_to = "apps/")]
pub struct Set {
    /// The App's id, as `clients`.
    pub id: String,
    /// The setting's name in the App's app.toml, as `server`.
    pub name: String,
    pub value: String,
}

/// A setting of an installed App, and what its Person gave.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "apps/")]
pub struct SettingGiven {
    pub name: String,
    /// What it is, in words.
    pub about: String,
    /// A token or a key: its value is said to no one.
    pub secret: bool,
    /// Whether it has a value: a secret's is said to no one, so this is
    /// all that says one was given.
    pub given: bool,
    /// What was given; left out for a secret, and for one not given yet.
    #[ts(optional)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value: Option<String>,
}

/// The setting of `app` named `name`, or a refusal that says what it asks
/// for.
fn asked<'a>(app: &'a Folder, name: &str) -> Result<&'a folder::Setting, Refusal> {
    let found = app.settings.iter().find(|asked| asked.name == name);
    found.ok_or_else(|| {
        let names: Vec<_> = app.settings.iter().map(|asked| &*asked.name).collect();
        let names = match names.is_empty() {
            true => "nothing".to_owned(),
            false => names.join(", "),
        };
        Refusal::invalid(format!(
            "{} has no setting named {name}: it asks for {names}.",
            app.name
        ))
    })
}

/// The setting of `app` whose value is the address of its site.
fn site_setting(app: &Folder) -> Option<&str> {
    app.web.as_ref().and_then(Address::setting)
}

/// Gives `app` the `value` of its setting `name`, among what it `had`:
/// with no space around it, and marked a secret as the App asks for it.
/// Refused when it asks for none of that name, or the value is empty.
fn give(
    app: &Folder,
    had: &mut BTreeMap<String, Given>,
    name: String,
    value: &str,
) -> Result<(), Refusal> {
    let secret = asked(app, &name)?.secret;
    let value = value.trim().to_owned();
    if value.is_empty() {
        return Err(Refusal::invalid(format!("{name} is given no value.")));
    }
    // The setting that is the address of the App's site is one.
    if site_setting(app) == Some(&name) {
        folder::web_address(&name, &value)?;
    }
    had.insert(name, Given { value, secret });
    Ok(())
}

/// What of `had` the App `app` keeps: nothing it does not ask for. A
/// value given as a secret is not kept for a setting that is one no
/// more: it would be said.
fn kept(app: &Folder, mut had: BTreeMap<String, Given>) -> BTreeMap<String, Given> {
    had.retain(|name, kept| {
        let asked = app.settings.iter().find(|asked| asked.name == *name);
        // What was given before the setting was the site's address is
        // held to one now, or asked for again.
        let site = site_setting(app) == Some(name);
        let fits = !site || folder::web_address(name, &kept.value).is_ok();
        let keeps = fits && asked.is_some_and(|asked| asked.secret || !kept.secret);
        kept.secret = asked.is_some_and(|asked| asked.secret);
        keeps
    });
    had
}

/// What `app` has of its Person: what it `had`, with what is `given` now,
/// and nothing it does not ask for. Refused, with what each is, when a
/// value is given that it does not ask for, when one it asks for was
/// never given, and when an Agent (`walled`) gives one the Person gave
/// already. A value given as a secret is not kept for a setting that is
/// one no more: it would be said.
fn given_all(
    app: &Folder,
    had: BTreeMap<String, Given>,
    given: BTreeMap<String, String>,
    walled: bool,
) -> Result<BTreeMap<String, Given>, Refusal> {
    let mut had = kept(app, had);
    for (name, value) in given {
        if walled && had.contains_key(&name) {
            return Err(Refusal::forbidden(format!(
                "{name} was given by the Person: they change it, with `banda app set {} {name}`.",
                app.id
            )));
        }
        give(app, &mut had, name, &value)?;
    }
    let missing: Vec<_> = (app.settings.iter())
        .filter(|asked| !had.contains_key(&asked.name))
        .map(|asked| format!("{} ({})", asked.name, asked.about.trim_end_matches('.')))
        .collect();
    if !missing.is_empty() {
        return Err(Refusal::invalid(format!(
            "{} asks its Person for {}: give each in `settings`, by its name (`--set name=value`).",
            app.name,
            missing.join(", ")
        )));
    }
    Ok(had)
}

/// A repository's folder, fetched for an install, that goes with this.
struct Fetched(PathBuf);

impl Drop for Fetched {
    fn drop(&mut self) {
        let _ = banda_system::host::remove_all(&self.0);
    }
}

/// The folder of an App to read, and where it is from.
struct Found {
    /// The folder itself, on this disk.
    path: PathBuf,
    /// As its record says it: the folder, or its place in the repository.
    from: PathBuf,
    git: Option<Repository>,
    /// The repository's folder, which goes with this.
    fetched: Option<Fetched>,
}

impl Found {
    /// A refusal in words of the repository, not of the folder it was
    /// fetched to, which goes with the call.
    fn said(&self, mut refusal: Refusal) -> Refusal {
        if let Some(fetched) = &self.fetched {
            let place = dunce::canonicalize(&fetched.0).unwrap_or_else(|_| fetched.0.clone());
            let place = place.display().to_string();
            refusal.message = refusal.message.replace(&place, "the repository");
        }
        refusal
    }
}

/// An installed App to remove; also what the fact `removed` says
/// (`fact.rs`): a field changed here changes what the log says, and one
/// the log kept before must still read.
#[derive(Debug, Serialize, Deserialize, JsonSchema, TS)]
#[ts(export, export_to = "apps/")]
pub struct Remove {
    /// Its id, as `clients`.
    pub id: String,
}

/// The App to export, and the Project whose data of it.
#[derive(Debug, Deserialize, JsonSchema, TS)]
#[ts(export, export_to = "apps/")]
pub struct Export {
    pub project: ProjectId,
    /// The App's id, as `clients`: one installed from a folder, one of
    /// Banda's own, or one removed whose data stays.
    pub app: String,
}

/// One piece of an App's export: lines of one file of it, `app.json`,
/// `events.ndjson` or `<table>.ndjson`; or, last, `done`, with how many
/// lines each file has. An export with no `done` was cut short.
#[derive(Debug, Serialize, TS)]
#[serde(untagged)]
#[ts(export, export_to = "apps/")]
pub enum ExportPiece {
    Lines {
        file: String,
        #[ts(type = "Array<unknown>")]
        lines: Vec<Value>,
    },
    Done {
        #[ts(type = "Record<string, number>")]
        done: Value,
    },
}

/// An App installed on this machine from a folder; also what the fact
/// `installed` says (`fact.rs`): a field changed here changes what the
/// log says, and one the log kept before must still read.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "apps/")]
pub struct InstalledApp {
    pub id: String,
    pub name: String,
    /// What it is for, in words.
    pub about: String,
    pub version: String,
    /// The major of the App API it is written to.
    pub api: u32,
    #[serde(flatten)]
    #[ts(flatten)]
    pub installed: InstalledFrom,
    /// Whether this engine serves the version installed.
    pub runs: bool,
    /// The address of the site it shows in a Pane (`[web]` of its
    /// app.toml): written there, or what its Person gave for the setting
    /// it names. Left out for an App with no site.
    #[ts(optional)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub web: Option<String>,
    /// What it asks its Person for, and what they gave.
    #[serde(default)]
    pub settings: Vec<SettingGiven>,
}

/// What an install answers: the App as installed, and where it is off.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "apps/")]
pub struct Installing {
    #[serde(flatten)]
    #[ts(flatten)]
    pub app: InstalledApp,
    /// The Projects it is turned off in, each with why: its tables there
    /// did not come up to date. The others have it.
    pub off: Vec<TurnedOff>,
}

banda_kernel::methods! {
    Apps(Call) as "AppsMethods" in "apps/" facts Fact {
        /// Each App this engine runs, and each part of the platform: its
        /// id, its version, the major of the App API it is written to, and
        /// the methods its engine part gives, `<id>.<name>`, each with its
        /// kind, the right it needs, whether it reads or acts, and what it
        /// does.
        call describe(Nothing) -> Vec<AppMethods>, Read, pass;
        /// The Apps installed on this machine from a folder, by id: each
        /// with its version, where it was installed from and when, and
        /// whether this engine serves that version.
        call installed(Nothing) -> Vec<InstalledApp>, Read, pass;
        /// What the App in a folder, or in a git repository, is, before
        /// it is installed: its name and what it is for, what it asks its
        /// Person for, whether it shows a site, runs code and keeps data,
        /// and the version of it installed now. With `git`, the machine's
        /// git fetches the repository first, and the commit read is
        /// answered: an install that names it as `at` installs what was
        /// looked at, or is refused.
        /// Refused as an install would be, with what is wrong in its
        /// files. It installs nothing and runs none of its code.
        call look(Look) -> Looked, Write, read;
        /// Installs the App in a folder on this machine, or installs it
        /// again after a change: reads its app.toml and, of an App with
        /// code, its methods.json, migrations and entry, tries its steps,
        /// says what is wrong in them, copies the folder into Banda's
        /// data, and adds it to the running engine. An App that is a site
        /// alone (`[web]` and no `entry`) has no code, and what is
        /// answered says its address as `web`.
        /// Every Project of this machine gets it at once, each with its
        /// own tables, and its methods are Agents' tools from then. A
        /// Project where its tables did not come up to date is answered in
        /// `off`, with why: there it is turned off, and the rest have it.
        /// Refused, the App installed before goes on as it ran. With
        /// `git`, the machine's git fetches the repository at one commit
        /// first, and the App is copied from there; the commit that is
        /// installed already is not installed again. Nothing updates by
        /// itself: an install of the same `git` and `rev` is the update.
        command install(Install) -> Installing, Write, pass;
        /// Removes an App installed from a folder: it runs nothing from
        /// then. What it kept in each Project stays there, and installing
        /// it again brings it back.
        command remove(Remove) -> (), Write, pass;
        /// Gives an installed App another value for one of its settings.
        /// The Person's own call: an Agent gives them as it installs.
        command set(Set) -> InstalledApp, Write;
        /// What an App keeps in a Project, as lines anyone can read (ADR
        /// 0085, decision 10), in pieces, each the lines of one file of
        /// the export: first `app.json`, with its ledger and each table's
        /// CREATE, then its events in the log's order, then each of its
        /// tables, a row a line by column; and last `done`, with each
        /// file's count of lines. It reads the data whether the engine
        /// runs the App or not. The Person's alone: it is all the App
        /// holds.
        stream export(Export) -> ExportPiece, Administer, read;
    }
}

impl Apps {
    /// The module over Banda's `own` Apps and parts, with the installed
    /// Apps in `folder`: Banda's data's `apps`.
    pub fn new(own: Vec<AppMethods>, folder: impl Into<PathBuf>) -> Apps {
        Apps {
            own: own.into(),
            installed: Installed::in_folder(folder),
            registry: None,
            node: None,
            answers_within: None,
            serving: Default::default(),
        }
    }

    /// The module, adding each installed App to the engine `registry` is
    /// bound to, and running its worker on `node`.
    pub fn serving(mut self, registry: Registry, node: Option<Node>) -> Apps {
        (self.registry, self.node) = (Some(registry), node);
        self
    }

    /// The module, whose Apps' methods have `within` to answer in.
    pub fn answering_within(mut self, within: Duration) -> Apps {
        self.answers_within = Some(within);
        self
    }

    /// Each installed App, as the module the kernel takes for it as it is
    /// built ([`KernelBuilder::added`](banda_kernel::KernelBuilder::added)):
    /// those installed before this start. One that does not fit is logged
    /// and left out: an id or a tool's name that what runs already has.
    /// The copies no install names go, as no worker reads one yet.
    pub fn at_start(&self) -> Vec<(Served, App)> {
        self.installed.sweep();
        let mut made = Vec::new();
        for Kept {
            app, copy, tools, ..
        } in self.installed.list()
        {
            let id = app.id.clone();
            match self.served(app, &copy, tools) {
                Ok((served, described)) => {
                    made.push((served, described.app.clone()));
                    self.serving.apps.lock().unwrap().push(described);
                }
                Err(refusal) => {
                    tracing::error!(app = id, why = %refusal.message, "an installed App is not served");
                }
            }
        }
        made
    }

    /// The module that serves `app` from `copy`, with the `tools` its MCP
    /// server listed, and the App as `apps.describe` lists it; refused
    /// when it does not fit beside what runs.
    fn served(
        &self,
        app: Folder,
        copy: &Path,
        tools: Vec<Listed>,
    ) -> Result<(Served, AppMethods), Refusal> {
        self.fits(&app, &tools)?;
        let described = AppMethods {
            app: App {
                id: app.id.clone(),
                version: app.version.clone(),
                api: app.api,
            },
            methods: served::described(&app, &tools),
        };
        let turns = {
            let mut turns = self.serving.turns.lock().unwrap();
            turns.entry(app.id.clone()).or_default().clone()
        };
        let runner = (self.serving.runner).get_or_init(|| self.installed.runner());
        let served = Served::new(app, copy, runner, self.node.clone(), turns, tools);
        let served = match self.answers_within {
            Some(within) => served.answering_within(within),
            None => served,
        };
        Ok((served, described))
    }

    /// Adds `app` to the running engine from its `copy`, in the place of
    /// the one of its id served before: the Projects it is turned off in,
    /// with why. With no engine to add it to, it is installed and no more.
    async fn serve(
        &self,
        app: Folder,
        copy: &Path,
        tools: Vec<Listed>,
    ) -> Result<Vec<TurnedOff>, Refusal> {
        let Some(registry) = &self.registry else {
            return Ok(Vec::new());
        };
        let (served, described) = self.served(app, copy, tools)?;
        let off = registry.add(served, described.app.clone()).await?;
        let mut apps = self.serving.apps.lock().unwrap();
        apps.retain(|had| had.app.id != described.app.id);
        apps.push(described);
        Ok(off)
    }

    /// What this engine runs: Banda's own Apps and parts, then the
    /// installed Apps it serves.
    fn runs(&self) -> Vec<AppMethods> {
        let served = self.serving.apps.lock().unwrap();
        self.own.iter().chain(served.iter()).cloned().collect()
    }

    /// What `app` asks its Person for, each with what an App of its id
    /// installed here was given, and the address of its site. As an
    /// install of it keeps them: what it does not ask for, or takes no
    /// more, is not said as given.
    fn given(&self, app: &Folder) -> (Vec<SettingGiven>, Option<String>) {
        let given = kept(app, self.installed.settings(&app.id));
        let settings = app.settings.iter().map(|asked| SettingGiven {
            name: asked.name.clone(),
            about: asked.about.clone(),
            secret: asked.secret,
            given: given.contains_key(&asked.name),
            value: (given.get(&asked.name))
                .filter(|kept| !asked.secret && !kept.secret)
                .map(|kept| kept.value.clone()),
        });
        let web = app.web.as_ref().and_then(|address| match address {
            Address::Written(address) => Some(address.clone()),
            Address::Given { setting } => (given.get(setting))
                .filter(|kept| !kept.secret)
                .map(|kept| kept.value.clone()),
        });
        (settings.collect(), web)
    }

    fn listed(&self, app: &Folder, installed: InstalledFrom) -> InstalledApp {
        let (settings, web) = self.given(app);
        let served = self.serving.apps.lock().unwrap();
        let runs =
            (served.iter()).any(|run| run.app.id == app.id && run.app.version == app.version);
        InstalledApp {
            web,
            settings,
            id: app.id.clone(),
            name: app.name.clone(),
            about: app.about.clone(),
            version: app.version.clone(),
            api: app.api,
            installed,
            runs,
        }
    }

    /// Refuses an App whose id one of Banda's own has, or whose tools
    /// another App that runs has, in words for its author, before
    /// anything is copied; and an installed App that would stop the
    /// engine's start. The kernel holds the same as it takes one. An
    /// installed App is installed again over itself. `listed` are the
    /// tools its MCP server said, once it was asked.
    fn fits(&self, app: &Folder, listed: &[Listed]) -> Result<(), Refusal> {
        if self.own.iter().any(|run| run.app.id == app.id) {
            return Err(Refusal::conflict(format!(
                "The id {} is taken on this machine: pick another in app.toml.",
                app.id
            )));
        }
        let served = self.serving.apps.lock().unwrap();
        let tools: Vec<&str> = (self.own.iter().chain(served.iter()))
            .filter(|run| run.app.id != app.id)
            .flat_map(|run| run.methods.iter().filter_map(|method| method.tool))
            .collect();
        for tool in served::tools(app, listed) {
            let taken = tools.contains(&tool.name.as_str());
            // The tool Banda gives an App for its screens is no method of
            // the folder's to rename.
            if taken
                && tool.method == format!("{}.{}", app.id, screen::METHOD)
                && app.reads_screens()
            {
                return Err(Refusal::conflict(format!(
                    "An Agent's tool is named {} already, and Banda names the tool that reads this App's screens so: pick another id in app.toml.",
                    tool.name
                )));
            }
            if taken {
                return Err(Refusal::conflict(format!(
                    "An Agent's tool is named {} already: name the method {} otherwise, or give it \"tool\": false.",
                    tool.name, tool.method
                )));
            }
        }
        Ok(())
    }

    async fn describe(&self, _: Call, _: Nothing) -> Result<Vec<AppMethods>, Refusal> {
        Ok(self.runs())
    }

    async fn installed(&self, _: Call, _: Nothing) -> Result<Vec<InstalledApp>, Refusal> {
        let installed = self.installed.clone();
        let listed = tokio::task::spawn_blocking(move || installed.list()).await;
        let listed = listed.map_err(|_| Refusal::internal())?;
        Ok(listed
            .into_iter()
            .map(|kept| self.listed(&kept.app, kept.from))
            .collect())
    }

    /// The folder of the App that `folder`, `git` and `rev` name: found
    /// on this machine, or fetched at one commit first.
    async fn found(
        &self,
        call: &Call,
        folder: Option<String>,
        git: Option<String>,
        rev: Option<String>,
    ) -> Result<Found, Refusal> {
        let Some(address) = git else {
            let folder = folder.ok_or_else(|| {
                Refusal::invalid("Name the App's folder, or the git repository it is in.")
            })?;
            // An Agent installs from its own Project's folder; the Person,
            // from any folder they name whole.
            let path = Reach::of_machine(call, &folder).await?.into_path();
            return Ok(Found {
                from: path.clone(),
                path,
                git: None,
                fetched: None,
            });
        };
        let folder = PathBuf::from(folder.unwrap_or_else(|| ".".to_owned()));
        // An Agent's, a member's or a viewer's is a repository out on the
        // network: one on this disk would be a folder outside its Project,
        // which only an admin of the machine names (#3112).
        let remote = !call.reaches_whole();
        let fetched = Fetched(self.installed.fetching(now_ms())?);
        let commit = fetched::fetch(&fetched.0, &address, rev.as_deref(), remote).await?;
        // The App's folder is one inside the repository, whatever its
        // links say.
        let inside = Reach::resolve(&fetched.0, &folder, false)?;
        if !inside.inside() {
            let folder = folder.display();
            return Err(Refusal::invalid(format!(
                "{folder} is outside the repository."
            )));
        }
        Ok(Found {
            path: inside.into_path(),
            from: folder,
            git: Some(Repository {
                address,
                rev,
                commit,
            }),
            fetched: Some(fetched),
        })
    }

    async fn look(&self, call: Call, params: Look) -> Result<Looked, Refusal> {
        let Look { folder, git, rev } = params;
        let found = self.found(&call, folder, git, rev).await?;
        let (apps, path) = (self.clone(), found.path.clone());
        let (from, git) = (found.from.clone(), found.git.clone());
        let read = tokio::task::spawn_blocking(move || {
            // Its steps are tried as an install tries them; none of its
            // code runs.
            let app = Folder::check(&path)?;
            apps.fits(&app, &[])?;
            let installed = apps.installed.get(&app.id).ok();
            let (settings, web) = apps.given(&app);
            Ok::<_, Refusal>(Looked {
                site: app.web.is_some(),
                code: app.entry.is_some() || app.mcp.is_some(),
                // Its tables, and the events its commands tell.
                data: !app.migrations.is_empty()
                    || app
                        .methods
                        .iter()
                        .any(|method| method.kind == Kind::Command),
                installed: installed.map(|kept| kept.app.version),
                settings,
                web,
                id: app.id,
                name: app.name,
                about: app.about,
                version: app.version,
                api: app.api,
                from,
                git,
            })
        });
        let read = read.await.map_err(|_| Refusal::internal())?;
        read.map_err(|refusal| found.said(refusal))
    }

    async fn install(&self, call: Call, params: Install) -> Result<Installing, Refusal> {
        let Install {
            folder,
            git,
            rev,
            settings,
            at,
        } = params;
        let settings = settings.unwrap_or_default();
        let found = self.found(&call, folder, git, rev).await?;
        if at.is_some() && at.as_ref() != found.git.as_ref().map(|git| &git.commit) {
            return Err(Refusal::conflict(
                "The repository changed since it was looked at: look at it again.",
            ));
        }
        if found.git.is_some() {
            // The commit that is installed and runs is not installed
            // again: an update with nothing new changes nothing. One that
            // does not run is, which is how it is mended.
            let installed = self.installed.clone();
            let listed = tokio::task::spawn_blocking(move || installed.list()).await;
            let kept = (listed.map_err(|_| Refusal::internal())?.into_iter())
                .find(|kept| kept.from.from == found.from && kept.from.git == found.git)
                .map(|kept| self.listed(&kept.app, kept.from))
                .filter(|app| app.runs || self.registry.is_none())
                .filter(|_| settings.is_empty());
            if let Some(app) = kept {
                let off = Vec::new();
                return Ok(Installing { app, off });
            }
        }
        let from = self.from(&call, found.from.clone(), found.git.clone());
        let taken = self.take(call, found.path.clone(), from, settings).await;
        taken.map_err(|refusal| found.said(refusal))
    }

    /// Who installs now, from `from`.
    fn from(&self, call: &Call, from: PathBuf, git: Option<Repository>) -> InstalledFrom {
        InstalledFrom {
            from,
            git,
            by: call.participant(),
            project: call.wall().map(|wall| wall.project),
            at: now_ms(),
        }
    }

    /// Installs the App in the folder `source`, as `from` says.
    async fn take(
        &self,
        call: Call,
        source: PathBuf,
        from: InstalledFrom,
        given: BTreeMap<String, String>,
    ) -> Result<Installing, Refusal> {
        let _one_at_a_time = self.serving.changing.lock().await;
        // Staged: read, checked and copied to a folder of its own.
        let (apps, at, walled) = (self.clone(), from.at, call.wall().is_some());
        let staged = tokio::task::spawn_blocking(move || {
            let app = Folder::read(&source)?;
            apps.fits(&app, &[])?;
            let settings = given_all(&app, apps.installed.settings(&app.id), given, walled)?;
            // Its steps are tried before anything is copied, so a step
            // that fails leaves the App installed before as it runs.
            app.tried()?;
            let copy = apps.installed.stage(&app, &source, at)?;
            Ok::<_, Refusal>((app, copy, settings))
        });
        let (app, copy, settings) = staged.await.map_err(|_| Refusal::internal())??;
        // Taken by the engine from there, then kept; refused, the copy
        // goes, and the App is as it was.
        // Its MCP server is asked for its tools from the copy, before
        // the engine takes the App: they are its methods.
        let environment = call.project().environment();
        let taken = match server::listed(&app, &copy, &*environment).await {
            Ok(tools) => {
                (self.serve(app.clone(), &copy, tools.clone()).await).map(|off| (off, tools))
            }
            Err(refusal) => Err(refusal),
        };
        let taken = match taken {
            // Its settings before its record: an install that is kept has
            // them.
            Ok((off, tools)) => (self.installed.keep_settings(&app.id, &settings))
                .and_then(|()| self.installed.commit(&app, &from, &copy, &tools))
                .map(|()| off),
            Err(refusal) => Err(refusal),
        };
        let off = taken.inspect_err(|_| self.installed.discard(&copy))?;
        // The copy it ran from before goes now, when the engine let go
        // of it.
        let (installed, id) = (self.installed.clone(), app.id.clone());
        let _ = tokio::task::spawn_blocking(move || installed.tidy(&id)).await;
        let answer = Installing {
            app: self.listed(&app, from),
            off,
        };
        // The fact that it was installed commits with the command's
        // receipt: a resend copies nothing again.
        let (author, said) = (call.participant(), answer.app.clone());
        call.command(move |tx| {
            let id = said.id.clone();
            tx.say(&Fact::Installed(said), Some(&id), author)?;
            Ok(())
        })
        .await?;
        Ok(answer)
    }

    async fn set(&self, call: Call, params: Set) -> Result<InstalledApp, Refusal> {
        let _one_at_a_time = self.serving.changing.lock().await;
        let (installed, set) = (self.installed.clone(), params);
        let kept = tokio::task::spawn_blocking(move || {
            let kept = installed.get(&set.id)?;
            // One value, whatever else is there: it mends an App whose
            // settings were lost, a name at a time.
            let mut settings = installed.settings(&set.id);
            give(&kept.app, &mut settings, set.name, &set.value)?;
            installed.keep_settings(&set.id, &settings)?;
            Ok::<_, Refusal>(kept)
        });
        let kept = kept.await.map_err(|_| Refusal::internal())??;
        let app = self.listed(&kept.app, kept.from);
        call.command(|_| Ok(())).await?;
        Ok(app)
    }

    async fn remove(&self, call: Call, params: Remove) -> Result<(), Refusal> {
        let _one_at_a_time = self.serving.changing.lock().await;
        // Its record first: from here it is not installed, whatever
        // follows.
        let (installed, id) = (self.installed.clone(), params.id.clone());
        let removed = tokio::task::spawn_blocking(move || installed.remove(&id)).await;
        removed.map_err(|_| Refusal::internal())??;
        self.serving
            .apps
            .lock()
            .unwrap()
            .retain(|had| had.app.id != params.id);
        // One the engine never took, installed and not served, has only
        // its record and its copies to lose.
        if let Some(registry) = &self.registry {
            match registry.remove(&params.id).await {
                Err(refusal) if refusal.code != Code::NotFound => return Err(refusal),
                _ => {}
            }
        }
        // Its copies last, when its worker has let go of them.
        let (installed, id) = (self.installed.clone(), params.id.clone());
        let _ = tokio::task::spawn_blocking(move || installed.tidy(&id)).await;
        let author = call.participant();
        call.command(move |tx| {
            let id = params.id.clone();
            tx.say(&Fact::Removed(params), Some(&id), author)?;
            Ok(())
        })
        .await
    }

    async fn export(&self, _: Call, params: Export) -> Result<Stream, Refusal> {
        let registry = (self.registry.as_ref())
            .ok_or_else(|| Refusal::conflict("This engine exports no App's data."))?;
        registry.export(params.project, &params.app).await
    }
}

#[async_trait::async_trait]
impl Module for Apps {
    fn name(&self) -> &'static str {
        "apps"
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

    fn passes_reach(&self, method: &str) -> bool {
        Self::method_passes(method)
    }

    async fn call(&self, call: Call, method: &str, params: Value) -> Result<Value, Refusal> {
        self.dispatch(call, method, params).await
    }

    async fn stream(&self, call: Call, method: &str, params: Value) -> Result<Stream, Refusal> {
        self.dispatch_stream(call, method, params).await
    }
}
