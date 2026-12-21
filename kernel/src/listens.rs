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
use crate::{DeviceId, Event, EventFilter, PersonId, Refusal};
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
/// says it: the part whose facts they are, and their kinds.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Listens {
    pub from: String,
    pub kinds: Vec<String>,
}

fn manifest(module: &dyn Module) -> Result<Manifest, Refusal> {
    toml::from_str(module.manifest()).map_err(|error| {
        Refusal::invalid(format!("{}'s manifest is not read: {error}", module.name()))
    })
}

/// What `module`'s manifest declares it hears, by each listener's name.
fn read(module: &dyn Module) -> Result<BTreeMap<String, Listens>, Refusal> {
    Ok(manifest(module)?.needs.listens)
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
    Ok(EventFilter {
        module: Some(listens.from.clone()),
        subject: None,
        kinds: Some(listens.kinds.clone()),
    })
}

/// Whether `module`'s listener `name` may hear what `filter` matches: its
/// own facts, or those of another part its manifest declares for `name`.
pub(crate) fn admits(module: &dyn Module, name: &str, filter: &EventFilter) -> Result<(), Refusal> {
    let id = module.name();
    let Some(from) = filter.module.as_deref() else {
        return Err(Refusal::invalid(format!(
            "{id}'s listener {name} names the part it hears."
        )));
    };
    if from == id || module.was().contains(&from) {
        return Ok(());
    }
    let declared = declared(module, name)?;
    let kinds = declared.kinds.unwrap_or_default();
    let within = declared.module.as_deref() == Some(from)
        && (filter.kinds.as_ref())
            .is_some_and(|asked| asked.iter().all(|kind| kinds.contains(kind)));
    if within {
        Ok(())
    } else {
        Err(Refusal::forbidden(format!(
            "{id}'s listener {name} hears more of {from} than its app.toml declares in [needs.listens.{name}]."
        )))
    }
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
