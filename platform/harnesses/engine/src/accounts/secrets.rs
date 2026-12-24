//! The machine's secrets (ADR 0078, decision 1): a gateway's key, kept by
//! its Account's ID, and a Person's own GitHub token, kept by a name no
//! Account's ID takes ([`crate::github`]). It goes in the system keyring
//! where there is one:
//! the Secret Service on Linux, the Keychain on macOS, the Credential
//! Manager on Windows. A host with no keyring, a server with no screen,
//! keeps it in a file of its own that only its owner reads.
//!
//! What the Person typed may be a reference instead, `op://…` for
//! 1Password or `pass:<name>` for pass: it is kept as typed, and read
//! through that program each time the Harness asks.
//!
//! The window writes a key and never reads it back. The Harness asks for
//! it with `banda secret get <account>` ([`super::Accounts::secret`]).

use banda_kernel::Refusal;
use futures::FutureExt;
use keyring_core::{CredentialStore, Entry, Error};
use serde::Serialize;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::sync::{OwnedMutexGuard, oneshot};
use ts_rs::TS;

/// How long the keyring or a reference's program may take to answer, a
/// prompt to unlock it included.
const READING: Duration = Duration::from_secs(60);

/// How long [`Secrets::get`] may take: the keyring, then the program.
pub(crate) const GETTING: Duration = READING.saturating_mul(2);

/// Where a secret went.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "harnesses/")]
pub enum Kept {
    /// The system keyring.
    Keyring,
    /// A file of Banda's state that only its owner reads: this host has
    /// no keyring.
    File,
}

#[derive(Clone)]
pub struct Secrets {
    /// What names this Banda's items in the keyring, its data folder's
    /// name, so Banda Dev's are not Banda's.
    service: String,
    /// The keyring: this host's, looked for each time a secret is until
    /// found, as a session's may start after the engine; or a test's.
    keyring: Arc<Mutex<Option<Arc<CredentialStore>>>>,
    /// Whether the keyring is looked for: not where a test gave it, nor
    /// where there is to be none.
    looks: bool,
    /// What is known of each account's secret, as last kept, forgotten or
    /// read: a look at the account asks the keyring no more.
    known: Arc<Mutex<HashMap<String, Known>>>,
    /// Whose turn it is at an account's secret. A call to a keyring that
    /// waits for its prompt cannot be stopped, so an account's are made one
    /// at a time, in the order they were asked: an old one that ends late
    /// never goes over a newer one. Another account's need not wait, but on
    /// Linux, whose library makes one call at a time.
    turns: Arc<Mutex<HashMap<String, Arc<Turn>>>>,
    /// Where a host with no keyring keeps them, a file each.
    folder: PathBuf,
    /// Where this engine marks the keys to forget, an empty file each, in
    /// its own state: Banda and Banda Dev share the keys, and a mark of
    /// the other's may be of one it is just adding.
    marks: PathBuf,
}

type Turn = tokio::sync::Mutex<()>;

impl std::fmt::Debug for Secrets {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Secrets").finish_non_exhaustive()
    }
}

#[derive(Clone)]
enum Known {
    Has(bool),
    /// The keyring could not be read then, and why.
    Unread(Instant, Refusal),
}

/// How long a look at an account is answered as the one before where the
/// keyring could not be read: a card and its setup look together, and one
/// prompt dismissed or left is enough for both.
const UNREAD: Duration = Duration::from_secs(5);

impl Secrets {
    /// The secrets of the Banda whose items `service` names, in this
    /// host's keyring, else in files in `folder`; `marks` is this engine's
    /// alone. `BANDA_KEYRING=off` says to keep them in files, as a test's
    /// engine does.
    pub fn new(service: &str, folder: PathBuf, marks: PathBuf) -> Secrets {
        let off = std::env::var_os("BANDA_KEYRING").is_some_and(|v| v == "off");
        Secrets::of(service, folder, marks, None, !off)
    }

    /// As [`Secrets::new`], with `keyring` as the system's: a test's.
    pub fn with_keyring(
        service: &str,
        folder: PathBuf,
        keyring: Option<Arc<CredentialStore>>,
    ) -> Secrets {
        let marks = folder.with_file_name("keys-to-forget");
        Secrets::of(service, folder, marks, keyring, false)
    }

    fn of(
        service: &str,
        folder: PathBuf,
        marks: PathBuf,
        keyring: Option<Arc<CredentialStore>>,
        looks: bool,
    ) -> Secrets {
        Secrets {
            service: service.to_owned(),
            keyring: Arc::new(Mutex::new(keyring)),
            looks,
            known: Arc::default(),
            turns: Arc::default(),
            folder,
            marks,
        }
    }

    /// Keeps `value` as `account`'s secret: in the keyring, else, where it
    /// has none or refuses, in its file. One refused as the keyring did
    /// not answer is kept once it does, unless another one is after it.
    pub async fn put(&self, account: &str, value: &str) -> Result<Kept, Refusal> {
        self.keep(account, value, false).await
    }

    /// As [`Secrets::put`], for an `account` with no entry yet: marked
    /// first, so a key whose account never got one is forgotten also where
    /// the engine ends before [`Secrets::settle`].
    pub async fn put_new(&self, account: &str, value: &str) -> Result<Kept, Refusal> {
        self.keep(account, value, true).await
    }

    async fn keep(&self, account: &str, value: &str, new: bool) -> Result<Kept, Refusal> {
        let value = typed(value)?.to_owned();
        let kept = self.queued(account, move |this, account| {
            if new {
                (this.mark(account))
                    .map_err(|e| Refusal::conflict(format!("The key could not be kept: {e}.")))?;
            }
            let kept = match this.entry(account).map(|entry| entry.set_password(&value)) {
                Some(Ok(())) => {
                    // An older copy in a file would be read before this one.
                    this.remove_file(account).map_err(|e| {
                        Refusal::conflict(format!("An older key's file could not go: {e}."))
                    })?;
                    Kept::Keyring
                }
                refused => {
                    if let Some(Err(error)) = refused {
                        tracing::warn!(%error, "the keyring keeps no secret: a file does");
                    }
                    write_private(&this.folder, &this.file(account), &value).map_err(|e| {
                        Refusal::conflict(format!("The key could not be kept: {e}."))
                    })?;
                    Kept::File
                }
            };
            (this.note(account)).map_err(|e| {
                Refusal::conflict(format!("That the key is kept could not be noted: {e}."))
            })?;
            this.knows(account, true);
            // Kept again after it was let go of: the mark that forget left
            // goes, so the next start keeps it.
            if !new {
                this.unmark(account);
            }
            Ok(kept)
        });
        answered(kept).await
    }

    /// Whether `account` has a secret kept, or why that is not known.
    pub async fn has(&self, account: &str) -> Result<bool, Refusal> {
        if let Some(looked) = self.looked(account) {
            return looked;
        }
        // Looked at again in its turn: another look may have asked by then.
        let look = |this: &Secrets, account: &str| {
            this.looked(account).unwrap_or_else(|| {
                (this.read(account).map(|kept| kept.is_some()))
                    .inspect_err(|why| this.unread(account, why))
            })
        };
        // And where it was not answered in time.
        (self.asked(account, look).await).inspect_err(|why| self.unread(account, why))
    }

    /// What a look at `account` is answered with no keyring asked.
    fn looked(&self, account: &str) -> Option<Result<bool, Refusal>> {
        match self.known.lock().unwrap().get(account)? {
            Known::Has(has) => Some(Ok(*has)),
            Known::Unread(at, why) => (at.elapsed() < UNREAD).then(|| Err(why.clone())),
        }
    }

    /// Keeps `why` nothing is known of `account`, unless something is.
    fn unread(&self, account: &str, why: &Refusal) {
        let mut known = self.known.lock().unwrap();
        if !matches!(known.get(account), Some(Known::Has(_))) {
            known.insert(
                account.to_owned(),
                Known::Unread(Instant::now(), why.clone()),
            );
        }
    }

    /// `account`'s secret: what its reference reads, for one.
    pub async fn get(&self, account: &str) -> Result<String, Refusal> {
        let value = self
            .asked(account, Secrets::read)
            .await?
            .ok_or_else(|| Refusal::not_found("No key is kept for this Account."))?;
        match reader(&value) {
            Some((program, args)) => read(program, &args).await,
            None => Ok(value),
        }
    }

    /// `account` is about to be removed: its key is marked as one to
    /// forget, also where the engine ends before [`Secrets::settle`].
    pub fn leaving(&self, account: &str) {
        if let Err(error) = self.mark(account) {
            tracing::warn!(%error, account, "an Account's key to forget is not marked");
        }
    }

    /// Forgets `account`'s secret, answered once it went: marked first,
    /// so one a keyring keeps waiting goes as the engine next starts. Its
    /// note goes at once: who asks no keyring ([`Secrets::noted`]) reads it
    /// as let go of while an older call waits at the keyring's prompt.
    pub async fn forget(&self, account: &str) -> Result<(), Refusal> {
        self.leaving(account);
        self.unnote(account);
        let gone = self.queued(account, |this, account| match this.forgotten(account) {
            Ok(true) => Ok(()),
            Ok(false) => Err(Refusal::conflict(
                "The keyring is not here yet: the key goes once it is.",
            )),
            Err(error) => Err(Refusal::conflict(format!(
                "The key could not be forgotten: {error}."
            ))),
        });
        answered(gone).await
    }

    /// What becomes of `account`'s marked key: it stays where the account
    /// is `in_use`, else it is forgotten, wherever it is, after all that was
    /// asked of it before, however long that takes. It is not waited for:
    /// the log says where it fails, and its mark stays until it went.
    pub fn settle(&self, account: &str, in_use: bool) {
        match in_use {
            true => self.unmark(account),
            false => drop(self.queued(account, Secrets::forgotten)),
        }
    }

    /// [`Secrets::forget`] with no one to wait for it, as
    /// [`Secrets::settle`] does it: nothing for an `account` with no note
    /// or file, and nothing asked of it since the engine started, a key the
    /// keyring is still taking being asked for.
    pub(crate) fn goes(&self, account: &str) {
        let asked = self.turns.lock().unwrap().contains_key(account);
        if !asked && self.noted(account).is_none() && !self.file(account).exists() {
            return;
        }
        self.leaving(account);
        self.unnote(account);
        self.settle(account, false);
    }

    /// Settles the marks this engine left as it last ended, as it starts.
    pub fn settle_left(&self, in_use: impl Fn(&str) -> bool) {
        let files = (std::fs::read_dir(&self.marks).into_iter().flatten()).flatten();
        let left = files.filter_map(|file| file.file_name().into_string().ok());
        for account in left.collect::<Vec<_>>() {
            self.settle(&account, in_use(&account));
        }
    }

    /// Marks `account`'s key as one to forget, until it went.
    fn mark(&self, account: &str) -> std::io::Result<()> {
        write_private(&self.marks, &self.marks.join(account), "")
    }

    fn unmark(&self, account: &str) {
        if let Err(error) = remove(&self.marks.join(account)) {
            tracing::warn!(%error, account, "the mark of an Account's key stays");
        }
    }

    /// Forgets `account`'s secret: whether it went, or why not.
    fn forgotten(&self, account: &str) -> Result<bool, String> {
        // Its note goes first, here too: one asked for before may have
        // been kept, and noted, since `forget` took the note out.
        let noted = remove(&self.note_of(account));
        let file = noted.and_then(|()| self.remove_file(account));
        let file = file.map_err(|error| error.to_string());
        let gone = match self.entry(account).map(|entry| entry.delete_credential()) {
            Some(Ok(()) | Err(Error::NoEntry)) => Ok(true),
            // With no keyring here yet, as before a session's starts, it may
            // be in one still: its mark stays, and the next start asks again.
            None => Ok(!self.looks),
            Some(Err(error)) => Err(error.to_string()),
        };
        let gone = file.and(gone);
        match &gone {
            Ok(true) => {
                self.knows(account, false);
                self.unmark(account);
            }
            Ok(false) => {}
            Err(error) => tracing::warn!(%error, account, "an Account's key is not forgotten"),
        }
        gone
    }

    /// What is kept for `account`, as it was typed: in its file, else in the
    /// keyring.
    fn read(&self, account: &str) -> Result<Option<String>, Refusal> {
        // The file first: one is there only where the keyring refused a key,
        // and it may hold an older one.
        match std::fs::read_to_string(self.file(account)) {
            Ok(value) => {
                self.knows(account, true);
                return Ok(Some(value.trim().to_owned()));
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => {
                return Err(Refusal::conflict(format!(
                    "The key's file could not be read: {error}."
                )));
            }
        }
        let kept = match self.entry(account).map(|entry| entry.get_password()) {
            Some(Ok(value)) => Some(value),
            Some(Err(Error::NoEntry)) => None,
            // One may come yet, as a session's starts after the engine.
            None => return Ok(None),
            Some(Err(error)) => {
                return Err(Refusal::conflict(format!(
                    "The system's keyring could not be read: {error}."
                )));
            }
        };
        self.knows(account, kept.is_some());
        Ok(kept)
    }

    /// Does `work` for `account` in its turn, unless no one waits for what
    /// it answers by then: it may prompt once more.
    async fn asked<T: Send + 'static>(
        &self,
        account: &str,
        work: impl FnOnce(&Secrets, &str) -> Result<T, Refusal> + Send + 'static,
    ) -> Result<T, Refusal> {
        let (tell, told) = oneshot::channel();
        answered(async {
            self.run(self.turn(account).await, account, tell, work);
            told.await
        })
        .await
    }

    fn knows(&self, account: &str, has: bool) {
        (self.known.lock().unwrap()).insert(account.to_owned(), Known::Has(has));
    }

    /// Does `work` for `account` after all that was asked of it before this
    /// call, also where no one waits for what it answers any more.
    fn queued<T: Send + 'static>(
        &self,
        account: &str,
        work: impl FnOnce(&Secrets, &str) -> T + Send + 'static,
    ) -> oneshot::Receiver<T> {
        let (tell, told) = oneshot::channel();
        let (this, account) = (self.clone(), account.to_owned());
        let mut turn = Box::pin(tokio::task::unconstrained(this.turn(&account)));
        // Looked at once here, it stands in line from this call on: a task
        // whose budget is spent would be answered before it stood there.
        let first = turn.as_mut().now_or_never();
        tokio::spawn(async move {
            let turn = match first {
                Some(turn) => turn,
                None => turn.await,
            };
            this.run(turn, &account, tell, work);
        });
        told
    }

    /// The turn at `account`'s secret, after those who asked before.
    fn turn(&self, account: &str) -> impl Future<Output = OwnedMutexGuard<()>> + use<> {
        let mut turns = self.turns.lock().unwrap();
        turns
            .entry(account.to_owned())
            .or_default()
            .clone()
            .lock_owned()
    }

    /// Does `work` in its `turn` on a thread of its own, as the keyring may
    /// hold it for long: the runtime, as it ends, does not wait for it.
    fn run<T: Send + 'static>(
        &self,
        turn: OwnedMutexGuard<()>,
        account: &str,
        tell: oneshot::Sender<T>,
        work: impl FnOnce(&Secrets, &str) -> T + Send + 'static,
    ) {
        let (this, account) = (self.clone(), account.to_owned());
        std::thread::spawn(move || {
            let _turn = turn;
            let _ = tell.send(work(&this, &account));
        });
    }

    fn entry(&self, account: &str) -> Option<Entry> {
        let keyring = {
            let mut keyring = self.keyring.lock().unwrap();
            if keyring.is_none() && self.looks {
                *keyring = system();
            }
            keyring.clone()?
        };
        keyring
            .build(&self.service, account, None)
            .inspect_err(|error| tracing::warn!(%error, "no keyring item for an Account"))
            .ok()
    }

    /// Whether `account` was given a secret and not let go of it, with no
    /// keyring asked, which may wait at its prompt: what its note says,
    /// which is another once it was let go of and kept again, and the same
    /// where one only replaced it.
    pub(crate) fn noted(&self, account: &str) -> Option<String> {
        std::fs::read_to_string(self.note_of(account)).ok()
    }

    /// Whether what is kept in a keyring cannot be read yet, as none is
    /// here: one may come, as a session's starts after the engine.
    pub(crate) fn awaits_keyring(&self) -> bool {
        self.looks && self.keyring.lock().unwrap().is_none()
    }

    /// Notes that `account` has a secret, for every Banda that shares them.
    fn note(&self, account: &str) -> std::io::Result<()> {
        if self.noted(account).is_some() {
            return Ok(());
        }
        let id = uuid::Uuid::now_v7().to_string();
        write_private(&self.folder, &self.note_of(account), &id)
    }

    fn unnote(&self, account: &str) {
        if let Err(error) = remove(&self.note_of(account)) {
            tracing::warn!(%error, account, "the note of a key to forget stays");
        }
    }

    /// The file of `account`'s note, with no secret: with a dot and an end
    /// of its own, so no secret's file.
    fn note_of(&self, account: &str) -> PathBuf {
        self.folder.join(format!("{account}.kept"))
    }

    fn file(&self, account: &str) -> PathBuf {
        self.folder.join(account)
    }

    fn remove_file(&self, account: &str) -> std::io::Result<()> {
        let file = self.file(account);
        // And what an engine that ended as it wrote the file left.
        remove(&fresh(&file))?;
        remove(&file)
    }
}

/// Where what goes to `file` is written first: after its whole name, which
/// may have a dot.
fn fresh(file: &Path) -> PathBuf {
    file.with_added_extension("new")
}

/// Removes `file`, if it is there.
fn remove(file: &Path) -> std::io::Result<()> {
    match banda_system::host::tried(|| std::fs::remove_file(file)) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        removed => removed,
    }
}

/// What `told` says of a secret, waited for [`READING`].
async fn answered<T>(
    told: impl Future<Output = Result<Result<T, Refusal>, oneshot::error::RecvError>>,
) -> Result<T, Refusal> {
    let silent = "The system's keyring did not answer in a minute. Unlock it, then try again.";
    tokio::time::timeout(READING, told)
        .await
        .map_err(|_| Refusal::conflict(silent))?
        .map_err(|_| Refusal::conflict("The secrets could not be reached."))?
}

/// The key as it is kept, of what the Person typed.
pub fn typed(key: &str) -> Result<&str, Refusal> {
    match key.trim() {
        "" => Err(Refusal::invalid("The key is empty.")),
        key => Ok(key),
    }
}

/// This host's keyring, if it has one: none on a Linux with no Secret
/// Service, as a server with no screen.
fn system() -> Option<Arc<CredentialStore>> {
    #[cfg(target_os = "macos")]
    let store = apple_native_keyring_store::keychain::Store::new();
    #[cfg(windows)]
    let store = windows_native_keyring_store::Store::new();
    #[cfg(all(unix, not(target_os = "macos")))]
    let store = zbus_secret_service_keyring_store::Store::new();
    match store {
        Ok(store) => Some(store as Arc<CredentialStore>),
        Err(error) => {
            tracing::debug!(%error, "no keyring here: secrets go in files");
            None
        }
    }
}

/// The program that reads a reference, and its arguments: `op read` for
/// 1Password's `op://`, `pass show` for `pass:`. None for a key itself.
pub(crate) fn reader(value: &str) -> Option<(&'static str, Vec<String>)> {
    if value.starts_with("op://") {
        Some(("op", vec!["read".into(), value.into()]))
    } else {
        let name = value.strip_prefix("pass:")?;
        Some(("pass", vec!["show".into(), name.trim().into()]))
    }
}

/// What `program` prints for a reference: its first line. The engine
/// runs it on the host, as the Person's password manager is there.
async fn read(program: &str, args: &[String]) -> Result<String, Refusal> {
    let mut command = banda_system::host::own(program)
        .map_err(|e| Refusal::conflict(format!("`{program}` could not run: {e}.")))?;
    let asked = banda_system::host::starting(|| {
        command
            .args(args)
            .stdin(std::process::Stdio::null())
            .kill_on_drop(true)
            .output()
    });
    let output = tokio::time::timeout(READING, asked)
        .await
        .map_err(|_| Refusal::conflict(format!("`{program}` did not answer in a minute.")))?
        .map_err(|e| Refusal::conflict(format!("`{program}` could not run: {e}.")))?;
    if !output.status.success() {
        let said = String::from_utf8_lossy(&output.stderr);
        return Err(Refusal::conflict(format!(
            "`{program}` could not read the key: {}",
            said.trim()
        )));
    }
    let text = String::from_utf8_lossy(&output.stdout);
    match text.lines().next().map(str::trim) {
        Some(line) if !line.is_empty() => Ok(line.to_owned()),
        _ => Err(Refusal::conflict(format!("`{program}` printed no key."))),
    }
}

/// Writes `value` to `file` in `folder`, both only their owner's.
fn write_private(folder: &Path, file: &Path, value: &str) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        use std::io::Write;
        use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt};
        std::fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(folder)?;
        std::fs::set_permissions(folder, std::fs::Permissions::from_mode(0o700))?;
        let fresh = fresh(file);
        let mut written = std::fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(&fresh)?;
        written.write_all(value.as_bytes())?;
        written.sync_all()?;
        banda_system::host::rename(&fresh, file)
    }
    #[cfg(not(unix))]
    {
        std::fs::create_dir_all(folder)?;
        std::fs::write(file, value)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use keyring_core::api::CredentialStoreApi;
    use keyring_core::mock;

    /// A keyring that prompts, as a locked one does.
    pub struct Prompts {
        store: Arc<mock::Store>,
        locked: Mutex<HashMap<String, oneshot::Receiver<()>>>,
    }

    impl Prompts {
        pub fn new() -> Arc<Prompts> {
            Arc::new(Prompts {
                store: mock::Store::new().unwrap(),
                locked: Mutex::default(),
            })
        }

        /// The next call for `account` waits until this is dropped.
        pub fn lock(&self, account: &str) -> oneshot::Sender<()> {
            let (unlock, locked) = oneshot::channel();
            (self.locked.lock().unwrap()).insert(account.to_owned(), locked);
            unlock
        }

        /// The next call for `account` is refused, its prompt dismissed.
        pub fn dismiss(&self, account: &str) {
            let entry = self.store.build("banda-test", account, None).unwrap();
            let item: &mock::Cred = entry.as_any().downcast_ref().unwrap();
            item.set_error(Error::NoStorageAccess("dismissed".into()));
        }
    }

    impl CredentialStoreApi for Prompts {
        fn vendor(&self) -> String {
            self.store.vendor()
        }

        fn id(&self) -> String {
            self.store.id()
        }

        fn build(
            &self,
            service: &str,
            account: &str,
            modifiers: Option<&HashMap<&str, &str>>,
        ) -> keyring_core::Result<Entry> {
            let locked = self.locked.lock().unwrap().remove(account);
            locked.map(oneshot::Receiver::blocking_recv);
            self.store.build(service, account, modifiers)
        }

        fn as_any(&self) -> &dyn std::any::Any {
            self
        }
    }

    fn secrets(root: &Path, keyring: bool) -> Secrets {
        let keyring = keyring.then(|| keyring_core::mock::Store::new().unwrap() as Arc<_>);
        Secrets::with_keyring("banda-test", root.join("secrets"), keyring)
    }

    #[tokio::test]
    async fn a_key_goes_in_the_keyring_and_never_in_a_file() {
        let root = tempfile::tempdir().unwrap();
        let secrets = secrets(root.path(), true);
        assert!(!secrets.has("gw").await.unwrap());
        assert_eq!(
            secrets.put("gw", " sk-or-1\n").await.unwrap(),
            Kept::Keyring
        );
        assert_eq!(secrets.get("gw").await.unwrap(), "sk-or-1");
        assert!(!root.path().join("secrets/gw").exists());
        secrets.settle("gw", false);
        assert!(secrets.get("gw").await.is_err());
        assert!(!secrets.has("gw").await.unwrap());
    }

    #[tokio::test]
    async fn a_host_with_no_keyring_keeps_a_key_in_a_file_only_its_owner_reads() {
        let root = tempfile::tempdir().unwrap();
        let secrets = secrets(root.path(), false);
        assert_eq!(secrets.put("gw", "sk-or-2").await.unwrap(), Kept::File);
        assert_eq!(secrets.get("gw").await.unwrap(), "sk-or-2");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = |p: &Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode(&root.path().join("secrets")), 0o700);
            assert_eq!(mode(&root.path().join("secrets/gw")), 0o600);
        }
        secrets.settle("gw", false);
        assert!(secrets.get("gw").await.is_err());
        assert!(!root.path().join("secrets/gw").exists());
        assert!(secrets.put("gw", "  ").await.is_err(), "an empty key");
    }

    /// `asked` is refused after a minute: a paused clock goes on by itself
    /// where all wait.
    pub async fn refused<T>(asked: impl Future<Output = Result<T, Refusal>>) {
        tokio::time::pause();
        let message = asked.await.err().unwrap().message;
        tokio::time::resume();
        assert!(message.contains("did not answer"), "{message}");
    }

    /// A locked keyring whose prompt no one answers refuses each ask after
    /// a minute, and what it does once unlocked undoes nothing newer (#3789).
    #[tokio::test]
    async fn a_keyring_that_does_not_answer_is_waited_for_a_minute() {
        let root = tempfile::tempdir().unwrap();
        let keyring = Prompts::new();
        let folder = root.path().join("secrets");
        let secrets = Secrets::with_keyring("banda-test", folder, Some(keyring.clone()));
        let unlock = keyring.lock("gw");
        refused(secrets.put("gw", "mistyped")).await;
        refused(secrets.put("gw", "typed again")).await;
        refused(secrets.get("gw")).await;
        // Another account's is not held by it.
        secrets.put("other", "kept").await.unwrap();
        assert_eq!(secrets.get("other").await.unwrap(), "kept");
        drop(unlock);
        assert_eq!(secrets.get("gw").await.unwrap(), "typed again");

        assert!(secrets.noted("gw").is_some(), "noted by the one kept late");

        // A removal takes out the key that was at the prompt, and none
        // kept after it.
        let unlock = keyring.lock("gw");
        refused(secrets.put("gw", "late")).await;
        secrets.settle("gw", false);
        drop(unlock);
        assert!(secrets.get("gw").await.is_err());
        assert!(!secrets.has("gw").await.unwrap());
        secrets.settle("gw", false);
        secrets.put("gw", "newer").await.unwrap();
        assert_eq!(secrets.get("gw").await.unwrap(), "newer");
    }

    /// What an engine was still to take out of a locked keyring as it ended,
    /// the next one does: a removed account's key, and a new one's that got
    /// no entry; none of an account in use (#3817).
    #[tokio::test]
    async fn a_key_left_as_the_engine_ended_is_forgotten_at_its_next_start() {
        let root = tempfile::tempdir().unwrap();
        let keyring = Prompts::new();
        let started = || {
            let folder = root.path().join("secrets");
            Secrets::with_keyring("banda-test", folder, Some(keyring.clone()))
        };
        let marks = || {
            let files = std::fs::read_dir(root.path().join("keys-to-forget"));
            files.map_or(0, |files| files.count())
        };
        let secrets = started();
        secrets.put("z.ai", "one").await.unwrap();
        assert_eq!(marks(), 0);
        // The engine ends with the prompt dismissed, as with it open.
        keyring.dismiss("z.ai");
        secrets.leaving("z.ai");
        secrets.settle("z.ai", false);
        secrets.put_new("halfway", "two").await.unwrap();
        secrets.put_new("entered", "three").await.unwrap();
        // Its turns are over before the next engine starts.
        let _ = secrets.get("z.ai").await;
        assert_eq!(marks(), 3);

        let secrets = started();
        secrets.settle_left(|id| id == "entered");
        for gone in ["z.ai", "halfway"] {
            assert!(secrets.get(gone).await.is_err(), "{gone}");
            assert!(!secrets.has(gone).await.unwrap(), "{gone}");
        }
        assert_eq!(secrets.get("entered").await.unwrap(), "three");
        assert_eq!(marks(), 0);
    }

    /// A keyring whose prompt is dismissed is not said to keep no key, and
    /// is asked again, but not at once (#3817).
    #[tokio::test]
    async fn a_keyring_that_refuses_is_not_one_that_keeps_no_key() {
        let root = tempfile::tempdir().unwrap();
        let keyring = Prompts::new();
        let started = || {
            let folder = root.path().join("secrets");
            Secrets::with_keyring("banda-test", folder, Some(keyring.clone()))
        };
        started().put("gw", "kept").await.unwrap();
        let secrets = started();
        keyring.dismiss("gw");
        let (one, other) = tokio::join!(secrets.has("gw"), secrets.has("gw"));
        for look in [one, other, secrets.has("gw").await] {
            let why = look.unwrap_err().message;
            assert!(why.contains("could not be read"), "{why}");
        }
        assert_eq!(secrets.get("gw").await.unwrap(), "kept");
        assert!(secrets.has("gw").await.unwrap());
        // What is known stays, though a Harness's ask is refused.
        keyring.dismiss("gw");
        assert!(secrets.get("gw").await.is_err());
        assert!(secrets.has("gw").await.unwrap());
        // One left at its prompt is remembered too.
        let secrets = started();
        let unlock = keyring.lock("gw");
        refused(secrets.has("gw")).await;
        assert!(secrets.looked("gw").unwrap().is_err());
        drop(unlock);
    }

    /// A key the keyring refused goes in a file, over the older one the
    /// keyring keeps, until it takes one again (#3817).
    #[tokio::test]
    async fn a_key_in_a_file_is_newer_than_the_keyring_s() {
        let root = tempfile::tempdir().unwrap();
        let keyring = Prompts::new();
        let folder = root.path().join("secrets");
        let secrets = Secrets::with_keyring("banda-test", folder, Some(keyring.clone()));
        assert_eq!(secrets.put("gw", "old").await.unwrap(), Kept::Keyring);
        keyring.dismiss("gw");
        assert_eq!(secrets.put("gw", "new").await.unwrap(), Kept::File);
        assert_eq!(secrets.get("gw").await.unwrap(), "new");
        assert_eq!(secrets.put("gw", "newer").await.unwrap(), Kept::Keyring);
        assert_eq!(secrets.get("gw").await.unwrap(), "newer");
        assert!(!root.path().join("secrets/gw").exists());
    }

    #[test]
    fn a_reference_is_read_by_its_program() {
        assert_eq!(
            reader("op://Private/OpenRouter/key"),
            Some((
                "op",
                vec!["read".into(), "op://Private/OpenRouter/key".into()]
            ))
        );
        assert_eq!(
            reader("pass: api/openrouter"),
            Some(("pass", vec!["show".into(), "api/openrouter".into()]))
        );
        assert_eq!(reader("sk-or-v1-abc"), None);
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn a_reference_s_program_gives_its_first_line_or_says_why_not() {
        assert_eq!(
            read("sh", &["-c".into(), "printf 'sk-1\\nnotes\\n'".into()])
                .await
                .unwrap(),
            "sk-1"
        );
        let refused = read("sh", &["-c".into(), "echo locked >&2; exit 1".into()])
            .await
            .unwrap_err();
        assert!(refused.message.contains("locked"), "{}", refused.message);
    }
}
