//! Profile discovery, identity and creation. The store writes only the
//! keys `keys.rs` names, of what this service validated; it never decides
//! account policy.
use super::answer::{fresh, roles, title};
use super::{
    AccountProfile, AccountStore, ConnectAccount, ConnectedAccount, SetModels, SetStart, StartRole,
    UpdateAccount,
};
use crate::model::{AccountKind, HarnessView};
use crate::{Harness, Harnesses};
use banda_kernel::Refusal;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

pub(super) struct Profiles {
    store: Arc<dyn AccountStore>,
    pub(super) owned: PathBuf,
    harnesses: Harnesses,
    home: Option<PathBuf>,
    state_home: Option<PathBuf>,
    writing: Mutex<()>,
}

impl Profiles {
    /// Changes what `change` names of its entry, and says how it is now.
    /// A new name or icon is named now, later than any it had or took
    /// from another machine, whatever this one's clock says.
    pub fn update(&self, change: UpdateAccount) -> Result<HarnessView, Refusal> {
        let _writing = self.lock()?;
        let was = self.listed(&change.harness)?;
        if let Some(name) = &change.name {
            check_name(name)?;
        }
        if let Some(colour) = change.colour {
            check_colour(colour)?;
        }
        let renamed = (change.name.as_deref()).is_some_and(|name| name.trim() != was.name)
            || change.icon.is_some_and(|icon| Some(icon) != was.icon);
        let named_at = renamed
            .then(|| banda_kernel::now_ms().max(self.harnesses.named_at(&change.harness) + 1));
        self.store.update(&change, named_at)?;
        self.listed(&change.harness)
    }

    /// Writes `change` into the list as it is and named at no time: an
    /// Omarchy Account adopted as it was (ADR 0174, decision 5), with none
    /// of `update`'s checks, which a name it had already may fail.
    pub(super) fn adopt(&self, change: &UpdateAccount) -> Result<(), Refusal> {
        let _writing = self.lock()?;
        self.store.update(change, None)
    }

    /// Gives `harness` the name and icon another machine gave its login
    /// at `named_at` (ADR 0174, decision 5): whether it took them. Not
    /// when it was named later here since the caller looked, and not a
    /// name another Account has here already, which stays the Person's to
    /// settle.
    pub fn take_name(
        &self,
        harness: &str,
        name: &str,
        icon: Option<crate::model::Icon>,
        named_at: i64,
    ) -> Result<bool, Refusal> {
        let _writing = self.lock()?;
        self.listed(harness)?;
        let taken = (self.harnesses.views().iter())
            .any(|one| one.id != harness && one.name.eq_ignore_ascii_case(name));
        if taken || self.harnesses.named_at(harness) > named_at {
            return Ok(false);
        }
        check_name(name)?;
        let change = UpdateAccount {
            harness: harness.to_owned(),
            name: Some(name.to_owned()),
            icon,
            colour: None,
            enabled: None,
        };
        self.store.update(&change, Some(named_at))?;
        Ok(true)
    }

    /// Keeps `login` as the one `harness` was signed in as.
    pub fn keep_login(&self, harness: &str, login: &super::Login) -> Result<(), Refusal> {
        let _writing = self.lock()?;
        self.listed(harness)?;
        self.store.keep_login(harness, login)
    }

    /// Chooses the account of `start.role`, or takes it back. An account
    /// that is off takes no role, and the default is not its own fallback.
    pub fn set_start(&self, start: SetStart) -> Result<(), Refusal> {
        let _writing = self.lock()?;
        if let Some(id) = &start.harness {
            let account = self.listed(id)?;
            if !account.enabled {
                return Err(Refusal::invalid(format!(
                    "{} is turned off: enable it first.",
                    account.name
                )));
            }
            // Every Person's Task may start on the machine's (ADR 0179, decision 18).
            if account.person.is_some() {
                return Err(Refusal::invalid(format!(
                    "{} is a member's own: the machine's start is one of its own accounts.",
                    account.name
                )));
            }
            if start.role == StartRole::Fallback && self.default().as_deref() == Some(id.as_str()) {
                return Err(Refusal::invalid(format!(
                    "{} is the default: a fallback is another account.",
                    account.name
                )));
            }
        }
        self.store.set_start(start.role, start.harness.as_deref())
    }

    /// Sets the menu of models of a Harness some account here is of: each
    /// model once, in the order given. The models are its offer's values,
    /// which only a Project knows, so they are taken as said.
    pub fn set_models(&self, set: SetModels) -> Result<(), Refusal> {
        let _writing = self.lock()?;
        if !(self.harnesses.views().iter()).any(|one| one.harness == set.harness) {
            return Err(Refusal::invalid(format!(
                "No account here is of {}.",
                set.harness
            )));
        }
        let mut models: Vec<String> = Vec::new();
        for model in set.models {
            let model = model.trim();
            if model.is_empty() {
                return Err(Refusal::invalid("A model has no name."));
            }
            if !models.iter().any(|one| one == model) {
                models.push(model.to_owned());
            }
        }
        self.store.set_models(&set.harness, &models)
    }

    /// The account a new Thread starts on, by the answer's rule: the one
    /// `[start]` names while it is on, else the first one on.
    fn default(&self) -> Option<String> {
        let (account, fallback) = self.store.start();
        roles(
            &self.harnesses.views(),
            account.as_deref(),
            fallback.as_deref(),
        )
        .0
    }

    /// Where the Accounts are written.
    pub fn store(&self) -> Arc<dyn AccountStore> {
        self.store.clone()
    }

    fn lock(&self) -> Result<std::sync::MutexGuard<'_, ()>, Refusal> {
        self.writing
            .lock()
            .map_err(|_| Refusal::conflict("Account settings are busy after an error."))
    }

    /// Entry `id` as the list shows it.
    fn listed(&self, id: &str) -> Result<HarnessView, Refusal> {
        (self.harnesses.views().into_iter())
            .find(|harness| harness.id == id)
            .ok_or_else(|| Refusal::not_found("There is no Account with that ID."))
    }

    pub fn remove(
        &self,
        id: &str,
        expected: Option<&str>,
        by: banda_kernel::Participant,
    ) -> Result<String, Refusal> {
        let _writing = self.lock()?;
        let harness = self
            .harnesses
            .find(id)
            .ok_or_else(|| Refusal::not_found("That Account does not exist."))?;
        if harness.retired.is_some() {
            return self
                .harnesses
                .replacement(id)
                .map_err(Refusal::conflict)?
                .map(|(to, _)| to)
                .ok_or_else(|| Refusal::conflict("The Account's removal destination is missing."));
        }
        let (default, fallback) = self.store.selection()?;
        let to = roles(&self.harnesses.views(), default.as_deref(), None)
            .0
            .ok_or_else(|| Refusal::conflict("Choose a default Account first."))?;
        if expected.is_some_and(|was| was != to) {
            return Err(Refusal::conflict(
                "The default Account changed. Review the removal again.",
            ));
        }
        if to == id {
            return Err(Refusal::conflict(
                "Choose another default Account before removing this one.",
            ));
        }
        self.harnesses.get(&to).map_err(Refusal::conflict)?;
        if self.harnesses.views().iter().any(|h| {
            self.harnesses
                .find(&h.id)
                .is_some_and(|h| h.of.as_deref() == Some(id))
        }) {
            return Err(Refusal::conflict(
                "Other accounts are set up on this Agent. Remove them first.",
            ));
        }
        self.store
            .retire(id, &to, by, fallback.as_deref() == Some(id))?;
        Ok(to)
    }

    /// Removes `id`, kept for a member who is gone, whatever else is on: its
    /// Tasks go to the machine's default, else wait for the account it is
    /// of. One removed before answers where they went.
    pub(super) fn remove_gone(
        &self,
        id: &str,
        by: banda_kernel::Participant,
    ) -> Result<String, Refusal> {
        let _writing = self.lock()?;
        let harness = (self.harnesses.find(id))
            .ok_or_else(|| Refusal::not_found("That Account does not exist."))?;
        if let Some(retired) = harness.retired {
            return Ok(retired.to);
        }
        let (default, _) = self.store.selection()?;
        let to = (roles(&self.harnesses.views(), default.as_deref(), None).0)
            .or(harness.of)
            .ok_or_else(|| Refusal::conflict("Choose a default Account first."))?;
        self.store.retire(id, &to, by, false)?;
        Ok(to)
    }

    pub fn new(owned: PathBuf, harnesses: Harnesses, store: Arc<dyn AccountStore>) -> Self {
        Self {
            store,
            owned,
            harnesses,
            home: std::env::var_os("HOME")
                .or_else(|| std::env::var_os("USERPROFILE"))
                .map(PathBuf::from),
            state_home: std::env::var_os("XDG_STATE_HOME").map(PathBuf::from),
            writing: Mutex::new(()),
        }
    }

    /// Gives `harness` a folder of Banda's own for its next sign-in when
    /// the one it keeps is Omarchy's: made empty, and written into its
    /// entry; Omarchy's folder stays as it is (ADR 0158, decision 2).
    /// Whether it moved.
    pub fn home_for_sign_in(&self, harness: &Harness) -> Result<bool, Refusal> {
        let Some(kind) = crate::kinds::Kind::of(harness).filter(|_| self.omarchy_s(harness)) else {
            return Ok(false);
        };
        let Some(variable) = kind.row().home else {
            return Ok(false);
        };
        let _writing = self.lock()?;
        std::fs::create_dir_all(&self.owned)
            .map_err(|e| Refusal::invalid(format!("Account folders cannot be created: {e}")))?;
        let folder = self.owned.join(&harness.id);
        #[cfg(unix)]
        let made = {
            use std::os::unix::fs::DirBuilderExt;
            std::fs::DirBuilder::new().mode(0o700).create(&folder)
        };
        #[cfg(not(unix))]
        let made = std::fs::create_dir(&folder);
        match made {
            Ok(()) => {}
            // One made before, by a sign-in that did not finish.
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(error) => {
                return Err(Refusal::conflict(format!(
                    "This Account's folder could not be made: {error}"
                )));
            }
        }
        let folder = dunce::canonicalize(&folder).map_err(|e| Refusal::invalid(e.to_string()))?;
        self.store.set_home(&harness.id, variable, &folder)?;
        Ok(true)
    }

    /// Whether `harness`, an account of a Harness, keeps its sign-in in a
    /// folder of Omarchy's.
    pub fn omarchy_s(&self, harness: &Harness) -> bool {
        let Some(home) = &self.home else {
            return false;
        };
        let omarchy = omarchy_root(home, self.state_home.as_deref());
        harness.of.is_some()
            && (self.folder(harness))
                .and_then(|folder| dunce::canonicalize(folder).ok())
                .zip(dunce::canonicalize(&omarchy).ok())
                .is_some_and(|(folder, omarchy)| folder.starts_with(omarchy))
    }

    fn folder(&self, harness: &Harness) -> Option<PathBuf> {
        crate::kinds::Kind::of(harness)?
            .row()
            .home(&harness.env, self.home.as_deref())
    }

    /// Whether the sign-in of `removed`, an account in the list no more, is
    /// its alone: in a folder Banda made, which no account has since.
    pub(super) fn alone(&self, removed: &Harness) -> bool {
        (self.folder(removed))
            .filter(|folder| self.harnesses.made_for(folder).is_some())
            .and_then(|folder| dunce::canonicalize(folder).ok())
            .is_some_and(|folder| !self.connected(&self.harnesses.now()).contains_key(&folder))
    }

    fn connected(&self, harnesses: &[Harness]) -> HashMap<PathBuf, String> {
        let mut connected = HashMap::new();
        for harness in harnesses.iter().filter(|h| h.retired.is_none()) {
            let Some(folder) = self
                .folder(harness)
                .and_then(|p| dunce::canonicalize(p).ok())
            else {
                continue;
            };
            connected
                .entry(folder)
                .or_insert_with(|| harness.id.clone());
        }
        connected
    }
}

fn check_name(name: &str) -> Result<(), Refusal> {
    if name.trim().is_empty() || name.len() > 200 {
        return Err(Refusal::invalid(
            "An Account needs a name of at most 200 bytes.",
        ));
    }
    Ok(())
}

fn check_colour(colour: u8) -> Result<(), Refusal> {
    if colour > super::entries::COLOURS as u8 {
        return Err(Refusal::invalid(format!(
            "An Account's colour is 0 to {}.",
            super::entries::COLOURS
        )));
    }
    Ok(())
}

/// Both automatic discovery and the connect picker use the same XDG rule.
pub(super) fn omarchy_root(home: &Path, state_home: Option<&Path>) -> PathBuf {
    state_home
        .filter(|p| p.is_absolute())
        .map(Path::to_path_buf)
        .unwrap_or_else(|| home.join(".local/state"))
        .join("omarchy/agents/accounts")
}

/// Refuses an Account ID of another form: it names a folder and a key.
pub(super) fn check_id(id: &str) -> Result<(), Refusal> {
    let valid = !id.is_empty()
        && id.len() <= 80
        && id.as_bytes()[0].is_ascii_alphanumeric()
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');
    if valid {
        return Ok(());
    }
    Err(Refusal::invalid(
        "An Account ID is 1–80 lowercase letters, digits and hyphens, starting with a letter or digit.",
    ))
}

impl Profiles {
    pub fn profiles(&self) -> Result<Vec<AccountProfile>, Refusal> {
        let harnesses = self.harnesses.followed().0;
        let connected = self.connected(&harnesses);
        let mut profiles = Vec::new();
        for id in ["claude", "codex"] {
            let Some(harness) = harnesses.iter().find(|h| h.id == id) else {
                continue;
            };
            let mut folders = self.folder(harness).into_iter().collect::<Vec<_>>();
            if let Some(home) = &self.home {
                let root = omarchy_root(home, self.state_home.as_deref()).join(id);
                if let Ok(entries) = std::fs::read_dir(root) {
                    // Omarchy's own folders, such as the `.pending` of a
                    // sign-in it has not finished, are no account's.
                    folders.extend(
                        entries
                            .flatten()
                            .filter(|entry| !entry.file_name().to_string_lossy().starts_with('.'))
                            .map(|entry| entry.path()),
                    );
                }
                // Ordinary named homes, e.g. ~/.claude_second.
                if let Ok(entries) = std::fs::read_dir(home) {
                    folders.extend(
                        entries
                            .flatten()
                            .filter(|entry| {
                                entry
                                    .file_name()
                                    .to_string_lossy()
                                    .starts_with(&format!(".{id}_"))
                            })
                            .map(|entry| entry.path()),
                    );
                }
            }
            for folder in folders {
                let Ok(folder) = dunce::canonicalize(folder) else {
                    continue;
                };
                if !folder.is_dir()
                    || profiles
                        .iter()
                        .any(|p: &AccountProfile| p.folder == folder.to_string_lossy())
                {
                    continue;
                }
                profiles.push(AccountProfile {
                    harness: id.into(),
                    account: connected.get(&folder).cloned(),
                    folder: folder.to_string_lossy().into_owned(),
                });
            }
        }
        profiles.sort_by(|a, b| (&a.harness, &a.folder).cmp(&(&b.harness, &b.folder)));
        Ok(profiles)
    }

    pub fn connect(&self, account: ConnectAccount) -> Result<HarnessView, Refusal> {
        if account.kind == Some(AccountKind::Gateway) {
            return Err(Refusal::invalid(
                "A gateway needs its key: the Person adds it in Settings → Agents.",
            ));
        }
        self.saved(&self.enter(account, None)?)
    }

    /// The Account [`Profiles::enter`] kept as `id`, read back.
    pub(super) fn saved(&self, id: &str) -> Result<HarnessView, Refusal> {
        self.listed(id).map_err(|_| {
            Refusal::conflict("The Account was saved but could not be read. Check harnesses.toml.")
        })
    }

    /// Keeps `account`, at `url` when it is a gateway's, and answers its ID.
    /// Refused, it has no entry.
    pub(super) fn enter(
        &self,
        mut account: ConnectAccount,
        url: Option<String>,
    ) -> Result<String, Refusal> {
        let _writing = self.lock()?;
        // A folder Banda made and left with no entry is taken again by
        // naming it, as the Account it is called after, whatever ID came
        // with it: no other may write in it (`entries::own_folder`). A
        // removed Account's keeps its ID, so its folder takes a new one,
        // which may.
        let left = (account.folder.as_deref())
            .and_then(|folder| self.harnesses.made_for(Path::new(folder)))
            .filter(|id| self.harnesses.find(id).is_none());
        let owned = left.is_none().then_some(&*self.owned);
        account.id = left.unwrap_or(account.id);
        check_id(&account.id)?;
        let variable = crate::kinds::Kind::named(&account.harness).and_then(|kind| kind.row().home);
        let variable = variable.ok_or_else(|| {
            Refusal::invalid("Accounts can be connected to Claude Code or Codex.")
        })?;
        self.harnesses.check_free(owned, &account.id)?;
        let views = self.harnesses.views();
        let theirs: Vec<_> = (views.iter())
            .filter(|h| h.harness == account.harness)
            .collect();
        // It starts as its Harness does, whichever entry of it is on: its
        // first may be off, or not in the file (#5535).
        if !theirs.iter().any(|one| one.enabled) {
            (self.harnesses.get(&account.harness)).map_err(Refusal::invalid)?;
        }
        let (default_name, default_colour) = fresh(&title(&views, &account.harness), &theirs);
        let name = account.name.unwrap_or(default_name);
        let colour = account.colour.unwrap_or(default_colour);
        check_colour(colour)?;
        check_name(&name)?;
        let made = account.folder.is_none();
        let folder = if let Some(folder) = account.folder {
            let folder = PathBuf::from(folder);
            if !folder.is_absolute() {
                return Err(Refusal::invalid(
                    "The profile folder must be an absolute path on the engine's machine.",
                ));
            }
            dunce::canonicalize(folder).map_err(|e| {
                Refusal::invalid(format!("The profile folder cannot be opened: {e}"))
            })?
        } else {
            std::fs::create_dir_all(&self.owned)
                .map_err(|e| Refusal::invalid(format!("Account folders cannot be created: {e}")))?;
            let folder = self.owned.join(&account.id);
            #[cfg(unix)]
            let made = {
                use std::os::unix::fs::DirBuilderExt;
                std::fs::DirBuilder::new().mode(0o700).create(&folder)
            };
            #[cfg(not(unix))]
            let made = std::fs::create_dir(&folder);
            made.map_err(|e| {
                Refusal::conflict(format!("This Account's folder could not be created: {e}."))
            })?;
            dunce::canonicalize(folder).map_err(|e| Refusal::invalid(e.to_string()))?
        };
        if !folder.is_dir() {
            return Err(Refusal::invalid("A profile must be a folder."));
        }
        if let Some(id) = self.connected(&self.harnesses.followed().0).get(&folder) {
            return Err(Refusal::conflict(format!(
                "That folder is already connected as {id}."
            )));
        }
        // A gateway's folder is new, and its Claude Code asks Banda for
        // its key, written before the entry so that no entry stands
        // without it.
        let helper =
            crate::kinds::Kind::named(&account.harness).is_some_and(|k| k.row().key_helper);
        let asks_for_key = url.is_some() && helper;
        let undo = || {
            // A newly made folder holding nothing but what this wrote;
            // never an adopted folder or data written concurrently.
            if asks_for_key {
                let _ = std::fs::remove_file(folder.join("settings.json"));
            }
            if made {
                let _ = std::fs::remove_dir(&folder);
            }
        };
        if asks_for_key && let Err(error) = super::ask_for_key(&folder, &account.id) {
            undo();
            return Err(Refusal::conflict(format!(
                "The gateway's Claude Code settings could not be written: {error}."
            )));
        }
        let result = self.store.save(&ConnectedAccount {
            id: account.id.clone(),
            name: name.trim().into(),
            colour,
            icon: account.icon,
            harness: account.harness,
            variable,
            folder: folder.clone(),
            kind: account.kind.unwrap_or_default(),
            url,
            person: account.person,
        });
        if let Err(error) = result {
            undo();
            return Err(error);
        }
        Ok(account.id)
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use crate::accounts::AccountFile;
    use banda_kernel::{Participant, PersonId};

    /// The settings writer, as far as these tests need it: `harnesses.toml`
    /// key by key, an entry by its id, a table set on one merged into it.
    pub(in crate::accounts) struct Store(pub PathBuf);
    impl Store {
        fn edit(
            &self,
            file: AccountFile,
            key: &str,
            change: impl FnOnce(&mut toml::Table, Option<&str>),
        ) -> Result<(), String> {
            if file != AccountFile::Harnesses {
                return Err(format!("{file:?} is not kept here"));
            }
            let path = self.0.join("harnesses.toml");
            let text = std::fs::read_to_string(&path).unwrap_or_else(|_| {
                "[omarchy]\nenabled = false\n[[harness]]\nid = \"claude\"\n[[harness]]\nid = \"codex\"\n".into()
            });
            let mut document: toml::Table = text.parse().unwrap();
            // `harness.<id>`, then what of the entry, as the writer reads it.
            let parts = toml_edit::Key::parse(key).unwrap();
            let [_, id, rest @ ..] = parts.as_slice() else {
                panic!("an entry's key")
            };
            let (id, sub) = (id.get(), rest.first().map(toml_edit::Key::get));
            let entries = (document.entry("harness"))
                .or_insert_with(|| toml::Value::Array(vec![]))
                .as_array_mut()
                .unwrap();
            if !entries.iter().any(|one| one["id"].as_str() == Some(id)) {
                entries.push(toml::Value::Table(toml::Table::from_iter([(
                    "id".into(),
                    id.into(),
                )])));
            }
            let entry = (entries.iter_mut())
                .find(|one| one["id"].as_str() == Some(id))
                .and_then(toml::Value::as_table_mut)
                .unwrap();
            change(entry, sub);
            std::fs::write(path, toml::to_string(&document).unwrap()).map_err(|e| e.to_string())
        }
    }
    impl AccountStore for Store {
        fn read(&self, file: AccountFile) -> Option<String> {
            let path = self.0.join(match file {
                AccountFile::Harnesses => "harnesses.toml",
                AccountFile::Agents => "agents.toml",
            });
            Some(std::fs::read_to_string(path).unwrap_or_default())
        }
        fn set(&self, file: AccountFile, key: &str, value: &str) -> Result<(), String> {
            let mut held: toml::Table = format!("v = {value}").parse().unwrap();
            let value = held.remove("v").unwrap();
            self.edit(file, key, |entry, sub| match (sub, value) {
                // A table into the one there, as the writer merges it.
                (Some(sub), toml::Value::Table(pairs)) => {
                    let there = entry
                        .entry(sub)
                        .or_insert_with(|| toml::Table::new().into());
                    there.as_table_mut().unwrap().extend(pairs);
                }
                (Some(sub), value) => {
                    entry.insert(sub.into(), value);
                }
                (None, toml::Value::Table(named)) => entry.extend(named),
                (None, _) => panic!("an entry is a table"),
            })
        }
        fn reset(&self, file: AccountFile, key: &str) -> Result<(), String> {
            self.edit(file, key, |entry, sub| {
                entry.remove(sub.unwrap());
            })
        }
    }

    fn accounts(root: &Path) -> Profiles {
        let config = root.join("config");
        std::fs::create_dir_all(&config).unwrap();
        let list = Harnesses::load(&config.join("harnesses.toml")).unwrap();
        Profiles {
            home: Some(root.join("home")),
            state_home: None,
            ..Profiles::new(root.join("data/accounts"), list, Arc::new(Store(config)))
        }
    }

    pub(in crate::accounts) fn add(id: &str, folder: Option<&Path>) -> ConnectAccount {
        ConnectAccount {
            harness: "claude".into(),
            id: id.into(),
            name: Some("Work".into()),
            colour: None,
            icon: None,
            kind: None,
            folder: folder.map(|p| p.to_string_lossy().into_owned()),
            login: None,
            person: None,
        }
    }

    #[test]
    fn an_account_is_added_while_any_of_its_harness_is_on() {
        let root = tempfile::tempdir().unwrap();
        let config = root.path().join("config");
        std::fs::create_dir_all(&config).unwrap();
        let added = |listed: &str, id: &str| {
            let text = format!("[omarchy]\nenabled = false\n{listed}");
            std::fs::write(config.join("harnesses.toml"), text).unwrap();
            let made = accounts(root.path()).connect(add(id, None));
            made.map(|one| one.harness).map_err(|error| error.message)
        };
        let codex = "[[harness]]\nid = \"codex\"\n";
        let off = "[[harness]]\nid = \"claude\"\nenabled = false\n";
        let work = "[[harness]]\nid = \"work\"\nof = \"claude\"\n";
        // Its first is off, or is not there.
        for (listed, id) in [(format!("{off}{work}"), "a"), (work.into(), "b")] {
            assert_eq!(added(&listed, id).as_deref(), Ok("claude"), "{listed}");
        }
        let refused = added(off, "c").unwrap_err();
        assert!(refused.contains("is turned off"), "{refused}");
        let refused = added(codex, "d").unwrap_err();
        assert!(refused.contains("has no Agent named"), "{refused}");
    }

    #[test]
    fn an_account_keeps_when_it_was_named_and_takes_only_a_later_name() {
        use crate::model::Icon;
        let root = tempfile::tempdir().unwrap();
        let accounts = accounts(root.path());
        accounts.connect(add("work", None)).unwrap();
        let named_at = || accounts.harnesses.named_at("work");
        let rename = |name: Option<&str>, icon: Option<Icon>, colour: Option<u8>| {
            let change = UpdateAccount {
                harness: "work".into(),
                name: name.map(str::to_owned),
                icon,
                colour,
                enabled: None,
            };
            accounts.update(change).unwrap().name
        };
        assert_eq!(named_at(), 0, "never named on purpose");
        // Its own name again, or a colour, names nothing.
        rename(Some("Work"), None, Some(2));
        assert_eq!(named_at(), 0);
        // A name another machine gave it comes with that machine's time,
        // here a clock far ahead of this one's.
        let ahead = banda_kernel::now_ms() + 600_000;
        assert!(
            accounts
                .take_name("work", "Theirs", Some(Icon::Team), ahead)
                .unwrap()
        );
        assert_eq!(accounts.listed("work").unwrap().name, "Theirs");
        assert_eq!(accounts.listed("work").unwrap().icon, Some(Icon::Team));
        assert_eq!(named_at(), ahead);
        // Named here after it, it is later still, whatever the clock; and
        // the name it took before comes back no more.
        assert_eq!(rename(Some("Mine"), None, None), "Mine");
        assert_eq!(named_at(), ahead + 1);
        assert!(!accounts.take_name("work", "Theirs", None, ahead).unwrap());
        assert_eq!(accounts.listed("work").unwrap().name, "Mine");
        // An icon alone is a naming too.
        rename(None, Some(Icon::Client), None);
        assert_eq!(named_at(), ahead + 2);
        // A name another Account has here is not taken.
        accounts.connect(add("home", None)).unwrap();
        assert!(!accounts.take_name("home", "mine", None, ahead).unwrap());
        assert!(accounts.take_name("home", "Home", None, ahead).unwrap());
    }

    /// A member's own Account is kept for them in its entry, and the
    /// machine's start never names it (ADR 0179, decision 18). An entry
    /// that names no one is the machine's.
    #[test]
    fn a_members_own_account_is_kept_for_them_and_is_no_machines_start() {
        let root = tempfile::tempdir().unwrap();
        let accounts = accounts(root.path());
        let ann = banda_kernel::PersonId::new();
        let hers = ConnectAccount {
            person: Some(ann),
            ..add("anns", None)
        };
        assert_eq!(accounts.connect(hers).unwrap().person, Some(ann));
        let file = std::fs::read_to_string(root.path().join("config/harnesses.toml")).unwrap();
        assert!(file.contains(&format!("person = \"{ann}\"")), "{file}");
        assert_eq!(accounts.harnesses.find("anns").unwrap().person, Some(ann));
        let start = |role, id: &str| SetStart {
            role,
            harness: Some(id.into()),
        };
        for role in [StartRole::Account, StartRole::Fallback] {
            let refused = accounts.set_start(start(role, "anns")).unwrap_err();
            assert!(refused.message.contains("a member's own"), "{refused:?}");
        }
        accounts.connect(add("work", None)).unwrap();
        assert_eq!(accounts.listed("work").unwrap().person, None);
    }

    /// What a member kept goes with them, on or off, and a folder connected
    /// again since is the new account's, not to be signed out of (#4643).
    #[test]
    fn a_gone_members_account_is_removed_and_its_folder_may_be_anothers_since() {
        let root = tempfile::tempdir().unwrap();
        let accounts = accounts(root.path());
        let person = Some(PersonId::new());
        let hers = ConnectAccount {
            person,
            ..add("anns", None)
        };
        accounts.connect(hers).unwrap();
        let by = Participant::Person(PersonId::new());
        for _again in 0..2 {
            assert_eq!(accounts.remove_gone("anns", by).unwrap(), "claude");
        }
        let removed = accounts.harnesses.find("anns").unwrap();
        assert!(removed.retired.is_some() && removed.person == person);
        // One Banda did not make may hold the owner's own sign-in.
        assert!(!accounts.alone(&removed));
        (accounts.harnesses).accounts_in(vec![root.path().join("data/accounts")]);
        assert!(accounts.alone(&removed));
        let folder = accounts.folder(&removed).unwrap();
        accounts.connect(add("again", Some(&folder))).unwrap();
        assert!(!accounts.alone(&removed));
    }

    #[test]
    fn a_new_account_has_a_private_home_and_cannot_be_connected_twice() {
        let root = tempfile::tempdir().unwrap();
        let accounts = accounts(root.path());
        let view = accounts.connect(add("work", None)).unwrap();
        assert_eq!(view.harness, "claude");
        let folder = dunce::canonicalize(accounts.owned.join("work")).unwrap();
        assert!(folder.is_dir());
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(
                std::fs::metadata(&folder).unwrap().permissions().mode() & 0o777,
                0o700
            );
        }
        assert_eq!(
            accounts.harnesses.find("work").unwrap().env["CLAUDE_CONFIG_DIR"],
            folder.to_string_lossy()
        );
        assert!(accounts.connect(add("work", None)).is_err());
        assert!(accounts.connect(add("alias", Some(&folder))).is_err());
    }

    /// A folder left with no entry, which may hold a login, is taken again
    /// by naming it, and no other Account takes its ID (#3789).
    #[test]
    fn a_folder_left_under_an_id_is_connected_by_its_name_alone() {
        let root = tempfile::tempdir().unwrap();
        let accounts = accounts(root.path());
        let owned = accounts.owned.clone();
        let left = owned.join("work");
        accounts.harnesses.accounts_in(vec![owned]);
        std::fs::create_dir_all(&left).unwrap();
        let other = root.path().join("other");
        std::fs::create_dir(&other).unwrap();
        for folder in [None, Some(&*other)] {
            let refused = accounts.connect(add("work", folder)).err().unwrap();
            let message = refused.message;
            assert!(message.contains("is there already"), "{message}");
        }
        // Settings sends the ID it offers, which is another by then.
        let again = accounts.connect(add("claude-2", Some(&left))).unwrap();
        assert_eq!(again.id, "work");
    }

    #[test]
    fn a_new_account_is_named_and_coloured_after_the_others() {
        let root = tempfile::tempdir().unwrap();
        let config = root.path().join("config");
        std::fs::create_dir_all(&config).unwrap();
        let unnamed = |id: &str| ConnectAccount {
            name: None,
            ..add(id, None)
        };
        let looks = |view: HarnessView| (view.name, view.colour);
        std::fs::write(
            config.join("harnesses.toml"),
            "[omarchy]\nenabled = false\n[[harness]]\nid = \"claude\"\n",
        )
        .unwrap();
        // The Harness's own entry ends in no number: its program's name.
        let first = accounts(root.path());
        assert_eq!(
            looks(first.connect(unnamed("a")).unwrap()),
            ("Claude Code 2".into(), 1)
        );
        assert_eq!(
            looks(first.connect(unnamed("b")).unwrap()),
            ("Claude Code 3".into(), 2)
        );
        // C1 to C3: the next is C4, in the colour none of them has.
        std::fs::write(
            config.join("harnesses.toml"),
            "[omarchy]\nenabled = false\n[[harness]]\nid = \"claude\"\nname = \"C1\"\n\
             [[harness]]\nid = \"c2\"\nof = \"claude\"\nname = \"C2\"\ncolour = 1\n\
             [[harness]]\nid = \"c3\"\nof = \"claude\"\nname = \"C3\"\ncolour = 3\n",
        )
        .unwrap();
        let numbered = accounts(root.path());
        assert_eq!(
            looks(numbered.connect(unnamed("c4")).unwrap()),
            ("C4".into(), 2)
        );
        assert_eq!(numbered.harnesses.find("c4").unwrap().colour, Some(2));
        // The colour the Person picked wins; one of none of the five is refused.
        let picked = |id: &str, colour| ConnectAccount {
            colour: Some(colour),
            ..unnamed(id)
        };
        assert_eq!(looks(numbered.connect(picked("c5", 4)).unwrap()).1, 4);
        assert!(numbered.connect(picked("c6", 9)).is_err());
    }

    #[test]
    fn an_omarchy_account_signs_in_next_in_a_folder_of_banda_s() {
        let root = tempfile::tempdir().unwrap();
        let accounts = accounts(root.path());
        let theirs = (accounts.home.as_ref().unwrap())
            .join(".local/state/omarchy/agents/accounts/claude/c2");
        std::fs::create_dir_all(&theirs).unwrap();
        std::fs::write(theirs.join(".credentials.json"), "theirs").unwrap();
        accounts.connect(add("their-c2", Some(&theirs))).unwrap();
        accounts.connect(add("work", None)).unwrap();
        let entry = |id| accounts.harnesses.find(id).unwrap();
        let home = |id| entry(id).env["CLAUDE_CONFIG_DIR"].clone();
        let own = home("work");
        assert!(!accounts.home_for_sign_in(&entry("work")).unwrap());
        assert_eq!(home("work"), own, "a folder of Banda's stays");
        assert!(accounts.home_for_sign_in(&entry("their-c2")).unwrap());
        let moved = PathBuf::from(home("their-c2"));
        assert_eq!(moved.file_name().unwrap(), "their-c2");
        assert!(moved.starts_with(dunce::canonicalize(&accounts.owned).unwrap()));
        assert_eq!(
            std::fs::read_dir(&moved).unwrap().count(),
            0,
            "it starts empty"
        );
        assert_eq!(
            std::fs::read_to_string(theirs.join(".credentials.json")).unwrap(),
            "theirs",
            "Omarchy's folder stays as it is"
        );
        assert!(!accounts.home_for_sign_in(&entry("their-c2")).unwrap());
    }

    #[test]
    fn omarchy_s_own_folders_are_no_profiles() {
        let root = tempfile::tempdir().unwrap();
        let accounts = accounts(root.path());
        let omarchy =
            (accounts.home.as_ref().unwrap()).join(".local/state/omarchy/agents/accounts/claude");
        for folder in ["c2", ".pending"] {
            std::fs::create_dir_all(omarchy.join(folder)).unwrap();
        }
        let found: Vec<_> = (accounts.profiles().unwrap().into_iter())
            .map(|p| p.folder)
            .filter(|f| f.contains("omarchy"))
            .collect();
        let c2 = dunce::canonicalize(omarchy.join("c2")).unwrap();
        assert_eq!(found, [c2.to_string_lossy()]);
    }

    #[test]
    fn discovery_and_adoption_do_not_read_or_copy_credentials() {
        let root = tempfile::tempdir().unwrap();
        let accounts = accounts(root.path());
        let folder = accounts
            .home
            .as_ref()
            .unwrap()
            .join(".local/state/omarchy/agents/accounts/claude/c2");
        std::fs::create_dir_all(&folder).unwrap();
        let folder = dunce::canonicalize(folder).unwrap();
        let credentials = folder.join(".credentials.json");
        std::fs::write(&credentials, "not even JSON: never parsed here").unwrap();
        let profiles = accounts.profiles().unwrap();
        assert!(
            profiles
                .iter()
                .any(|p| p.folder == folder.to_string_lossy() && p.account.is_none())
        );
        accounts.connect(add("work", Some(&folder))).unwrap();
        assert_eq!(
            std::fs::read_to_string(credentials).unwrap(),
            "not even JSON: never parsed here"
        );
        assert!(!accounts.owned.exists());
        assert!(
            accounts
                .profiles()
                .unwrap()
                .iter()
                .any(|p| p.account.as_deref() == Some("work"))
        );
    }

    #[test]
    fn invalid_inputs_write_nothing() {
        let root = tempfile::tempdir().unwrap();
        let accounts = accounts(root.path());
        for id in ["", "..", "a.b", "../claude", "a/b", "UPPER", "a\"b"] {
            assert!(accounts.connect(add(id, None)).is_err(), "{id}");
        }
        assert!(
            accounts
                .connect(add("relative", Some(Path::new("relative"))))
                .is_err()
        );
        let mut custom = add("work", None);
        custom.harness = "sh".into();
        assert!(accounts.connect(custom).is_err());
        assert!(!root.path().join("config/harnesses.toml").exists());
        assert!(!accounts.owned.exists());
        assert!(
            serde_json::from_value::<ConnectAccount>(
                serde_json::json!({"id":"x", "harness":"claude", "command":"sh"})
            )
            .is_err()
        );
    }
    struct Refusing;
    impl AccountStore for Refusing {
        fn set(&self, _: AccountFile, _: &str, _: &str) -> Result<(), String> {
            Err("Settings changed while connecting.".into())
        }
    }
    #[test]
    fn a_failed_save_removes_only_a_new_empty_folder_and_allows_retry() {
        let root = tempfile::tempdir().unwrap();
        let mut accounts = accounts(root.path());
        let store = accounts.store.clone();
        accounts.store = Arc::new(Refusing);
        let error = accounts.connect(add("work", None)).err().unwrap();
        assert_eq!(
            error.message,
            "The Account could not be saved: Settings changed while connecting."
        );
        assert!(!accounts.owned.join("work").exists());
        let adopted = root.path().join("adopted");
        std::fs::create_dir(&adopted).unwrap();
        std::fs::write(adopted.join("keep"), "provider data").unwrap();
        assert!(accounts.connect(add("adopted", Some(&adopted))).is_err());
        assert_eq!(
            std::fs::read_to_string(adopted.join("keep")).unwrap(),
            "provider data"
        );
        accounts.store = store;
        assert!(accounts.connect(add("work", None)).is_ok());
    }

    #[test]
    fn a_failed_save_does_not_remove_data_written_by_the_provider() {
        /// The provider writes in the Account's folder as the save fails.
        struct Writing(PathBuf);
        impl AccountStore for Writing {
            fn set(&self, _: AccountFile, _: &str, _: &str) -> Result<(), String> {
                std::fs::write(self.0.join("keep"), "provider data").unwrap();
                Err("Cannot save.".into())
            }
        }
        let root = tempfile::tempdir().unwrap();
        let mut accounts = accounts(root.path());
        accounts.store = Arc::new(Writing(accounts.owned.join("work")));
        assert!(accounts.connect(add("work", None)).is_err());
        assert_eq!(
            std::fs::read_to_string(accounts.owned.join("work/keep")).unwrap(),
            "provider data"
        );
    }
    #[test]
    fn discovery_uses_the_same_custom_state_root_as_automatic_accounts() {
        let root = tempfile::tempdir().unwrap();
        let mut accounts = accounts(root.path());
        let state = root.path().join("custom-state");
        accounts.state_home = Some(state.clone());
        let home = accounts.home.as_ref().unwrap();
        let folder = state.join("omarchy/agents/accounts/claude/c2");
        std::fs::create_dir_all(&folder).unwrap();
        let folder = dunce::canonicalize(folder).unwrap();
        assert!(
            accounts
                .profiles()
                .unwrap()
                .iter()
                .any(|p| p.folder == folder.to_string_lossy())
        );
        assert_eq!(
            omarchy_root(home, Some(Path::new("relative"))),
            home.join(".local/state/omarchy/agents/accounts")
        );
    }
}
