//! What a module hears of another, as its manifest declares it (ADR 0082,
//! decision 2): `[needs.listens]` of its `app.toml`, one table for each
//! listener, by its name, with the part it hears and the kinds of its
//! facts.
//!
//! ```toml
//! [needs.listens.copies]
//! from = "notes"
//! kinds = ["added", "removed"]
//! ```
//!
//! A module's own facts it hears as it likes. Another's it hears only
//! through a listener its manifest declares, and no more of them than it
//! declares, so who hears whom is read in the manifests, and no module's
//! code names another for it.
//!
//! A listener may say `published = true` in place of a part and its kinds:
//! it hears what the Apps installed from a folder publish, whichever they
//! are, and names none (ADR 0217). An App says its published facts in the
//! manifest its folder makes, each by its kind and version with what it
//! says of itself, and is given to such a listener only while the App is
//! on in that Project and publishes the fact at the version it was written
//! with. No part of the build has that table, nor is one heard so in the
//! machine's log, which holds every Person's facts.
//!
//! ```toml
//! [needs.listens.app-facts]
//! published = true
//! ```
//!
//! ```toml
//! [publishes]
//! "wanted@1" = "Someone put an item on the list."
//! ```
//!
//! And what one who only reads hears of a module of the machine, in the
//! machine's log, which holds every Person's and every Project's: the
//! facts its `[readers]` names by their kinds, or those that name the
//! reader's own device in the field `whose` says. With no such table,
//! none (#3418).
//!
//! ```toml
//! [readers]
//! kinds = ["changed"]
//! whose = "device"
//! ```
//!
//! And which of its facts are one Person's own: those that name a Person
//! in the field `[own]` says, but of the kinds in its `open`. A follower
//! is told theirs and no other Person's, whatever their role; one that
//! names none is everyone's (#3425).
//!
//! ```toml
//! [own]
//! whose = "person"
//! open = ["moved"]
//! ```

use crate::module::Module;
use crate::projects::{PROJECT_CHANGED, PROJECTS};
use crate::{DeviceId, Event, EventFilter, ModuleProject, PersonId, Refusal};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

#[derive(Deserialize, Default)]
struct Manifest {
    #[serde(default)]
    needs: Needs,
    /// What it keeps in each Project's data for this machine alone, by
    /// name: out of the Project's file (ADR 0184, decision 2).
    #[serde(default)]
    stays: Vec<String>,
    #[serde(default)]
    readers: Readers,
    own: Option<Own>,
    /// The facts it publishes, of an installed App: each by its kind and
    /// version, with what it says of itself.
    #[serde(default)]
    publishes: BTreeMap<String, String>,
}

/// Which facts of a module are one Person's own.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Own {
    whose: String,
    #[serde(default)]
    open: Vec<String>,
}

/// Whose own a fact is.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Whose {
    Everyones,
    Persons(PersonId),
    /// It names one this engine cannot read: no one is told it.
    Unread,
}

impl Own {
    pub(crate) fn whose(&self, event: &Event) -> Whose {
        let named = &event.payload[self.whose.as_str()];
        if named.is_null() || self.open.contains(&event.kind) {
            return Whose::Everyones;
        }
        let person = named.as_str().and_then(|person| person.parse().ok());
        person.map_or(Whose::Unread, Whose::Persons)
    }
}

/// What one who only reads hears of a module of the machine in its log.
#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
pub(crate) struct Readers {
    #[serde(default)]
    kinds: Vec<String>,
    whose: Option<String>,
}

impl Readers {
    /// Whether one whose session came by `device` hears `event`.
    pub(crate) fn hear(&self, event: &Event, device: Option<DeviceId>) -> bool {
        let own = |(whose, device): (&String, DeviceId)| {
            event.payload[whose.as_str()] == device.to_string()
        };
        self.kinds.contains(&event.kind) || self.whose.as_ref().zip(device).is_some_and(own)
    }
}

#[derive(Deserialize, Default)]
struct Needs {
    #[serde(default)]
    listens: BTreeMap<String, Listens>,
}

/// What one listener hears, as a manifest's `[needs.listens.<name>]`
/// says it: the part whose facts they are, and their kinds, or what the
/// installed Apps publish, naming none.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Listens {
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub from: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub kinds: Vec<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub published: bool,
}

impl Listens {
    /// Whether it says one thing: a part and its kinds, or that it hears
    /// what is published.
    fn whole(&self) -> bool {
        match self.published {
            true => self.from.is_empty() && self.kinds.is_empty(),
            false => !self.from.is_empty(),
        }
    }
}

/// The name a fact is published by: its App, its kind and its version, as
/// `basket.wanted@1` (ADR 0082, decision 5).
fn published_name(app: &str, kind: &str, version: impl std::fmt::Display) -> String {
    format!("{app}.{kind}@{version}")
}

/// What `modules` publish, each fact by its name with what it says of
/// itself: nothing of one whose manifest is not read.
pub(crate) fn published(modules: &[Arc<dyn Module>]) -> BTreeMap<String, String> {
    let mut published = BTreeMap::new();
    for module in modules {
        let Ok(said) = manifest(&**module) else {
            continue;
        };
        let app = module.name();
        let named =
            (said.publishes.into_iter()).map(|(fact, about)| (format!("{app}.{fact}"), about));
        published.extend(named);
    }
    published
}

/// Whether `event` is among the `published` facts, at the version it was
/// written with.
pub(crate) fn is_published(published: &BTreeMap<String, String>, event: &Event) -> bool {
    !published.is_empty()
        && published.contains_key(&published_name(&event.module, &event.kind, event.version))
}

/// What reads from the log the facts `published` holds: their kinds, of
/// any App. Which are published as they were written, [`is_published`]
/// says of each.
pub(crate) fn read_as(published: &BTreeMap<String, String>) -> EventFilter {
    let kind = |name: &String| {
        let (_, fact) = name.split_once('.')?;
        Some(fact.rsplit_once('@')?.0.to_owned())
    };
    EventFilter {
        module: None,
        subject: None,
        kinds: Some(published.keys().filter_map(kind).collect()),
    }
}

/// Refuses a part of the build that says it publishes facts: only an App
/// installed from a folder is heard so.
pub(crate) fn publishes_nothing(module: &dyn Module) -> Result<(), Refusal> {
    match manifest(module)?.publishes.is_empty() {
        true => Ok(()),
        false => Err(Refusal::invalid(format!(
            "{} is a part of Banda's: what it says is heard by its name, not in [publishes].",
            module.name()
        ))),
    }
}

impl ModuleProject {
    /// The facts the installed Apps that are on in this Project publish
    /// now, each by its published name, `basket.wanted@1`, with what it
    /// says of itself: what a listener that says `published` may be given.
    pub fn published(&self) -> BTreeMap<String, String> {
        (*self.project.running.published()).clone()
    }
}

fn manifest(module: &dyn Module) -> Result<Manifest, Refusal> {
    toml::from_str(module.manifest()).map_err(|error| {
        Refusal::invalid(format!("{}'s manifest is not read: {error}", module.name()))
    })
}

/// What `module`'s manifest declares it hears, by each listener's name.
fn read(module: &dyn Module) -> Result<BTreeMap<String, Listens>, Refusal> {
    let listens = manifest(module)?.needs.listens;
    match listens.iter().find(|(_, listens)| !listens.whole()) {
        None => Ok(listens),
        Some((name, _)) => Err(Refusal::invalid(format!(
            "{}'s [needs.listens.{name}] says the part it hears and its kinds, or published = true and neither.",
            module.name()
        ))),
    }
}

/// What `module`'s manifest says it keeps in a Project's data for this
/// machine alone, by name: its `stays`.
pub(crate) fn stays(module: &dyn Module) -> Result<Vec<String>, Refusal> {
    Ok(manifest(module)?.stays)
}

/// What one who only reads hears of the machine's log, by the part that
/// wrote it: what each of `modules`, the machine's, gives in its manifest,
/// and of the kernel's own that a Project changed, as `projects.list` says
/// it. Refused for a manifest that is not read.
pub(crate) fn readers(
    modules: &[Arc<dyn Module>],
) -> Result<HashMap<&'static str, Readers>, Refusal> {
    let projects = Readers {
        kinds: vec![PROJECT_CHANGED.to_owned()],
        whose: None,
    };
    let mut given = HashMap::from([(PROJECTS, projects)]);
    for module in modules {
        given.insert(module.name(), manifest(&**module)?.readers);
    }
    Ok(given)
}

/// Which facts of `module` are one Person's own, as its manifest says.
pub(crate) fn own(module: &dyn Module) -> Result<Option<Own>, Refusal> {
    Ok(manifest(module)?.own)
}

/// Which facts are one Person's own, by the part that wrote them: what
/// each of `modules` says in its manifest. Refused for a manifest that is
/// not read.
pub(crate) fn owns(modules: &[Arc<dyn Module>]) -> Result<HashMap<&'static str, Own>, Refusal> {
    let mut owns = HashMap::new();
    for module in modules {
        if let Some(own) = own(&**module)? {
            owns.insert(module.name(), own);
        }
    }
    Ok(owns)
}

/// The facts `module`'s listener `name` hears of another part, as its
/// manifest declares them. Refused when it declares none by that name.
pub(crate) fn declared(module: &dyn Module, name: &str) -> Result<EventFilter, Refusal> {
    let id = module.name();
    let listens = read(module)?;
    let Some(listens) = listens.get(name) else {
        return Err(Refusal::forbidden(format!(
            "{id} declares no listener {name}: what it hears of another part, its app.toml says in [needs.listens.{name}]."
        )));
    };
    if listens.published {
        return Ok(EventFilter::default());
    }
    Ok(EventFilter {
        module: Some(listens.from.clone()),
        subject: None,
        kinds: Some(listens.kinds.clone()),
    })
}

/// Whether `module`'s listener `name` may hear what `filter` matches: its
/// own facts, or those of another part its manifest declares for `name`.
/// Says whether it hears what is published, for which it asks for all.
pub(crate) fn admits(
    module: &dyn Module,
    name: &str,
    filter: &EventFilter,
) -> Result<bool, Refusal> {
    let id = module.name();
    if *filter == EventFilter::default()
        && read(module)?
            .get(name)
            .is_some_and(|listens| listens.published)
    {
        return Ok(true);
    }
    let Some(from) = filter.module.as_deref() else {
        return Err(Refusal::invalid(format!(
            "{id}'s listener {name} names the part it hears."
        )));
    };
    if from == id || module.was().contains(&from) {
        return Ok(false);
    }
    let declared = declared(module, name)?;
    let kinds = declared.kinds.unwrap_or_default();
    let within = declared.module.as_deref() == Some(from)
        && (filter.kinds.as_ref())
            .is_some_and(|asked| asked.iter().all(|kind| kinds.contains(kind)));
    if within {
        Ok(false)
    } else {
        Err(Refusal::forbidden(format!(
            "{id}'s listener {name} hears more of {from} than its app.toml declares in [needs.listens.{name}]."
        )))
    }
}

/// [`admits`], for the machine's log: what Apps publish is heard in a
/// Project alone.
pub(crate) fn admits_of_machine(
    module: &dyn Module,
    name: &str,
    filter: &EventFilter,
) -> Result<(), Refusal> {
    if admits(module, name, filter)? {
        return Err(Refusal::forbidden(format!(
            "{}'s listener {name} hears what Apps publish in its Project, never the machine's log.",
            module.name()
        )));
    }
    Ok(())
}

/// Whether `module` may count `from`'s facts of `kind`
/// ([`ModuleProject::tally`](crate::ModuleProject::tally)): its own, or
/// those its manifest declares under one name or another.
pub(crate) fn counts(module: &dyn Module, from: &str, kind: &str) -> Result<(), Refusal> {
    let id = module.name();
    if from == id || module.was().contains(&from) {
        return Ok(());
    }
    let declared = (read(module)?.values())
        .any(|listens| listens.from == from && listens.kinds.iter().any(|k| k == kind));
    if declared {
        Ok(())
    } else {
        Err(Refusal::forbidden(format!(
            "{id} counts {from}'s {kind}, which its app.toml does not declare in [needs.listens]."
        )))
    }
}
