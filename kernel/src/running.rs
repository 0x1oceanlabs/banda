//! What runs in a Project now: its modules, which of them are Apps
//! installed from a folder, and the facts those publish. All change at
//! once, so one is never seen without the others.

use crate::listens;
use crate::module::Module;
use std::collections::BTreeMap;
use std::sync::{Arc, RwLock};

type Modules = Arc<[Arc<dyn Module>]>;

struct Here {
    modules: Modules,
    /// What the installed Apps publish, as [`listens::published`] says it.
    published: Arc<BTreeMap<String, String>>,
    /// The names of the modules added to the engine from outside the
    /// build ([`Runs::added`](crate::kernel::Runs)): the Apps installed
    /// from a folder.
    added: Vec<&'static str>,
}

pub(crate) struct Running(RwLock<Here>);

impl Running {
    pub(crate) fn new(modules: Modules, added: Vec<&'static str>) -> Running {
        let published = Arc::new(listens::published(&modules));
        Running(RwLock::new(Here {
            modules,
            published,
            added,
        }))
    }

    pub(crate) fn modules(&self) -> Modules {
        self.0.read().unwrap().modules.clone()
    }

    /// The module `name` as it runs here now.
    pub(crate) fn serving(&self, name: &str) -> Option<Arc<dyn Module>> {
        let here = self.0.read().unwrap();
        here.modules.iter().find(|had| had.name() == name).cloned()
    }

    /// The App installed from a folder that runs here now as `name`: none
    /// for a part of Banda's own.
    pub(crate) fn installed(&self, name: &str) -> Option<Arc<dyn Module>> {
        let here = self.0.read().unwrap();
        let added = here.added.contains(&name);
        (here.modules.iter().find(|had| added && had.name() == name)).cloned()
    }

    /// The facts the installed Apps publish here now, as
    /// [`listens::published`] says them.
    pub(crate) fn published(&self) -> Arc<BTreeMap<String, String>> {
        self.0.read().unwrap().published.clone()
    }

    /// Runs `module`, added while the engine runs, as `name` from now on,
    /// in the place of the one of that name; with none, nothing by that
    /// name runs any more.
    pub(crate) fn put(&self, name: &str, module: Option<Arc<dyn Module>>) {
        let mut here = self.0.write().unwrap();
        here.added.retain(|had| *had != name);
        here.added.extend(module.iter().map(|module| module.name()));
        let others = here.modules.iter().filter(|had| had.name() != name);
        let modules: Modules = others.cloned().chain(module).collect();
        here.published = Arc::new(listens::published(&modules));
        here.modules = modules;
    }
}
