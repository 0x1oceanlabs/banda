//! What runs in a Project now: its modules, and the facts the installed
//! Apps among them publish. Both change at once, so one is never seen
//! without the other.

use crate::listens;
use crate::module::Module;
use std::collections::BTreeMap;
use std::sync::{Arc, RwLock};

type Modules = Arc<[Arc<dyn Module>]>;

pub(crate) struct Running(RwLock<(Modules, Arc<BTreeMap<String, String>>)>);

impl Running {
    pub(crate) fn new(modules: Modules) -> Running {
        Running(RwLock::new(with_published(modules)))
    }

    pub(crate) fn modules(&self) -> Modules {
        self.0.read().unwrap().0.clone()
    }

    /// The module `name` as it runs here now.
    pub(crate) fn serving(&self, name: &str) -> Option<Arc<dyn Module>> {
        let here = self.0.read().unwrap();
        here.0.iter().find(|had| had.name() == name).cloned()
    }

    /// The facts the installed Apps publish here now, as
    /// [`listens::published`] says them.
    pub(crate) fn published(&self) -> Arc<BTreeMap<String, String>> {
        self.0.read().unwrap().1.clone()
    }

    /// Runs `module` as `name` from now on, in the place of the one of that
    /// name; with none, nothing by that name runs any more.
    pub(crate) fn put(&self, name: &str, module: Option<Arc<dyn Module>>) {
        let mut here = self.0.write().unwrap();
        let others = here.0.iter().filter(|had| had.name() != name).cloned();
        *here = with_published(others.chain(module).collect());
    }
}

fn with_published(modules: Modules) -> (Modules, Arc<BTreeMap<String, String>>) {
    let published = Arc::new(listens::published(&modules));
    (modules, published)
}
