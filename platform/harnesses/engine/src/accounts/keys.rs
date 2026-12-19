//! An Account's entry in `harnesses.toml`, key by key, and `agents.toml`'s
//! `[start]` and `[models]`: which keys there are and what each holds is
//! said here alone (ADR 0186, decision 3). The settings writer writes them,
//! as it writes every file (ADR 0016), and knows none of them.
use std::collections::BTreeMap;
use std::path::Path;

use banda_kernel::Refusal;
use toml_edit::{InlineTable, Value};

use super::Login;
use super::model::{
    AccountFile, AccountFile::Agents, AccountFile::Harnesses, AccountStore, ConnectedAccount,
    StartRole, UpdateAccount,
};

/// The accounts `[start]` names, the default's and the fallback's.
type Started = (Option<String>, Option<String>);

/// The keys of an Account's entry and of `[start]` and `[models]`, read
/// and written through the settings writer's door.
impl dyn AccountStore {
    /// The accounts `agents.toml`'s `[start]` names, the default's and the
    /// fallback's, as they are written; refused when it does not read.
    pub(super) fn selection(&self) -> Result<Started, Refusal> {
        let agents = read(self, Agents)
            .ok_or_else(|| Refusal::invalid("Fix agents.toml before removing an Account."))?;
        Ok(started(&agents))
    }

    /// As [`selection`], with none where it does not read.
    pub(super) fn start(&self) -> Started {
        self.selection().unwrap_or_default()
    }

    /// What `[start]` names, and each Harness's menu of models as
    /// `[models]` names it, by the Harness's ID, from one read of
    /// `agents.toml`: none when it names none, or does not read (ADR 0114,
    /// decision 7).
    pub(super) fn agents(&self) -> (Started, BTreeMap<String, Vec<String>>) {
        let Some(agents) = read(self, Agents) else {
            return Default::default();
        };
        let models = agents.get("models").and_then(toml::Value::as_table);
        let models = (models.iter().flat_map(|models| models.iter()))
            .filter_map(|(harness, menu)| {
                let menu = menu.as_array()?.iter();
                let menu = menu.filter_map(|model| Some(model.as_str()?.to_owned()));
                Some((harness.to_owned(), menu.collect()))
            })
            .collect();
        (started(&agents), models)
    }

    /// Writes the menu of models of `harness`; with none, takes it out, so the
    /// menu is the Harness's first three again.
    pub(super) fn set_models(&self, harness: &str, models: &[String]) -> Result<(), Refusal> {
        let key = format!("models.{}", Value::from(harness));
        let what = "The menu of models could not be saved";
        if models.is_empty() {
            return written(self.reset(Agents, &key), what);
        }
        let list: toml_edit::Array = models.iter().map(String::as_str).collect();
        written(
            self.set(Agents, &key, &Value::Array(list).to_string()),
            what,
        )
    }

    /// Marks the entry retired, with where its work went and who said so.
    pub(super) fn retire(
        &self,
        id: &str,
        to: &str,
        by: banda_kernel::Participant,
        clear_fallback: bool,
    ) -> Result<(), Refusal> {
        // Clear the fallback before retirement. A failed second write leaves
        // the Account usable and reports the problem; repeating is safe.
        if clear_fallback {
            written(
                self.reset(Agents, "start.fallback"),
                "Could not clear the fallback",
            )?;
        }
        let mut author = InlineTable::new();
        author.insert("kind", Value::from(by.kind()));
        author.insert("id", Value::from(by.id()));
        let mut retired = InlineTable::new();
        retired.insert("to", Value::from(to));
        retired.insert("by", Value::InlineTable(author));
        written(
            self.set(
                Harnesses,
                &format!("harness.{}.retired", Value::from(id)),
                &Value::InlineTable(retired).to_string(),
            ),
            "Could not remove the Account",
        )
    }

    /// Writes a new Account's entry whole.
    pub(super) fn save(&self, account: &ConnectedAccount) -> Result<(), Refusal> {
        let mut env = InlineTable::new();
        env.insert(
            account.variable,
            Value::from(account.folder.to_string_lossy().into_owned()),
        );
        let mut entry = InlineTable::new();
        entry.insert("name", Value::from(account.name.as_str()));
        entry.insert("colour", Value::from(i64::from(account.colour)));
        if let Some(icon) = account.icon {
            entry.insert("icon", Value::from(icon.word()));
        }
        entry.insert("of", Value::from(account.harness.as_str()));
        if account.kind != crate::model::AccountKind::Subscription {
            entry.insert("kind", Value::from(account.kind.as_str()));
        }
        if let Some(url) = &account.url {
            entry.insert("url", Value::from(url.as_str()));
        }
        if let Some(person) = account.person {
            entry.insert("person", Value::from(person.to_string()));
        }
        entry.insert("env", Value::InlineTable(env));
        written(
            self.set(
                Harnesses,
                &format!("harness.{}", account.id),
                &Value::InlineTable(entry).to_string(),
            ),
            "The Account could not be saved",
        )
    }

    /// Writes what `change` names of its entry, and with it when it was named,
    /// where the change names it anew (ADR 0174, decision 5).
    pub(super) fn update(
        &self,
        change: &UpdateAccount,
        named_at: Option<i64>,
    ) -> Result<(), Refusal> {
        let what = "The Account could not be changed";
        let entry = format!("harness.{}", Value::from(change.harness.as_str()));
        // What it names in one write, so that lands whole or not at all.
        let mut named = InlineTable::new();
        if let Some(name) = &change.name {
            named.insert("name", Value::from(name.trim()));
        }
        if let Some(icon) = change.icon {
            named.insert("icon", Value::from(icon.word()));
        }
        if let Some(colour) = change.colour {
            named.insert("colour", Value::from(i64::from(colour)));
        }
        if let Some(at) = named_at {
            named.insert("named_at", Value::from(at));
        }
        if change.enabled == Some(false) {
            named.insert("enabled", Value::from(false));
        }
        if !named.is_empty() {
            let value = Value::InlineTable(named).to_string();
            written(self.set(Harnesses, &entry, &value), what)?;
        }
        // On is how an entry is when it says nothing.
        if change.enabled == Some(true) {
            written(self.reset(Harnesses, &format!("{entry}.enabled")), what)?;
        }
        Ok(())
    }

    /// Writes `folder` as the one `harness` keeps its sign-in in, under its
    /// Harness's `variable` (ADR 0158, decision 2).
    pub(super) fn set_home(
        &self,
        harness: &str,
        variable: &str,
        folder: &Path,
    ) -> Result<(), Refusal> {
        let entry = format!("harness.{}.env", Value::from(harness));
        let mut env = InlineTable::new();
        env.insert(variable, Value::from(folder.to_string_lossy().as_ref()));
        written(
            self.set(Harnesses, &entry, &Value::InlineTable(env).to_string()),
            "The Account's folder could not be changed",
        )
    }

    /// Writes the login `harness` was signed in as (ADR 0158, decision 1).
    pub(super) fn keep_login(&self, harness: &str, login: &Login) -> Result<(), Refusal> {
        let mut kept = InlineTable::new();
        kept.insert("id", Value::from(login.id.as_str()));
        if let Some(email) = &login.email {
            kept.insert("email", Value::from(email.as_str()));
        }
        // Whole, not key by key: a login with no email leaves none of the one
        // before.
        let key = format!("harness.{}.login", Value::from(harness));
        let what = "The Account's login could not be kept";
        written(self.reset(Harnesses, &key), what)?;
        written(
            self.set(Harnesses, &key, &Value::InlineTable(kept).to_string()),
            what,
        )
    }

    /// Writes the account of `role`, or takes it out.
    pub(super) fn set_start(&self, role: StartRole, harness: Option<&str>) -> Result<(), Refusal> {
        let key = match role {
            StartRole::Account => "start.account",
            StartRole::Fallback => "start.fallback",
        };
        written(
            match harness {
                Some(id) => self.set(Agents, key, &Value::from(id).to_string()),
                None => self.reset(Agents, key),
            },
            "The account could not be chosen",
        )
    }
}

/// What `[start]` of `agents` names, the default's and the fallback's.
fn started(agents: &toml::Table) -> Started {
    let start = agents.get("start").and_then(toml::Value::as_table);
    let said = |key| Some(start?.get(key)?.as_str()?.to_owned());
    (said("account"), said("fallback"))
}

/// `file` as it reads, empty when it is not there; none when it does not.
fn read(store: &dyn AccountStore, file: AccountFile) -> Option<toml::Table> {
    store.read(file)?.parse().ok()
}

/// `result`, a refusal that says `what` went wrong and why.
fn written(result: Result<(), String>, what: &str) -> Result<(), Refusal> {
    result.map_err(|problems| Refusal::invalid(format!("{what}: {problems}")))
}
