//! One owner for Account discovery, connections and sign-in lifetimes.
//! The machine API delegates here. Settings only persists a prepared
//! connection; providers keep their credentials and report identity.
pub(crate) mod ahead;
mod answer;
pub(crate) mod answered;
pub(crate) mod entries;
pub(crate) mod gone;
mod keys;
mod logins;
mod model;
mod network;
mod omarchy;
mod profiles;
pub mod secrets;
mod sign_ins;
mod starts;
mod ways;

use crate::acp::Process;
use crate::hosts::{Activity, Held, Host, Hosts};
use crate::kinds::Kind;
use crate::model::{Account, AccountKind, HarnessView, SignedInAs};
use crate::module::Fact;
use crate::{Failed, Harness, Harnesses};
use agent_client_protocol::Client;
use agent_client_protocol::schema::v1 as acp;
pub use ahead::{Ending, Word};
pub use answer::{AccountList, AccountsRefused, HarnessOf, NewAccount};
use banda_kernel::{
    Call, Environment, EventFilter, ModuleProject, Participant, PersonId, Refusal, Right, Stream,
};
use banda_network::{MachineLogins, Paired};
use logins::Logins;
pub use model::*;
pub use network::{AccountMachines, LoginElsewhere};
pub(crate) use omarchy::Omarchy;
use profiles::Profiles;
use secrets::{Kept, Secrets};
use serde::{Deserialize, Serialize};
pub use sign_ins::{AccountSignIn, Login};
pub(crate) use sign_ins::{Address, Held as SignInHeld, codex_login, digest};
pub use starts::{Out, StartsOn, StartsOnNow};
use std::future::Future;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};
use ts_rs::TS;
use ways::{fits, has_device_code};

/// What an Agent is told that would change an Account in a settings file:
/// its commands are the one door to it (ADR 0108, decision 1).
pub const BY_ITS_COMMANDS: &str = "An Account is changed with banda account, as anyone changes \
                                   it: rename, enable, disable, default, fallback.";

/// The kind of [`Fact::AccountChanged`], which its listeners hear by.
const ACCOUNT_CHANGED: &str = "account_changed";

/// How long the module's own process of a Harness may sit with nothing
/// asked.
const IDLE: Duration = Duration::from_secs(5 * 60);

/// How long an installer may take: a download on a slow line.
const INSTALLING: Duration = Duration::from_secs(30 * 60);

/// How often the logins the folders hold are read again, to say them in
/// the network's log: a sign-in by hand in a terminal tells nothing.
const LOGINS_AGAIN: Duration = Duration::from_secs(5 * 60);

/// How long a sign-in waits for every holder of the Harness's process to
/// let go of it.
const REACTED: Duration = Duration::from_secs(5);

/// What hears that an account changed: the module's `account_changed`.
pub fn account_changed() -> EventFilter {
    EventFilter {
        module: Some("harnesses".into()),
        subject: None,
        kinds: Some(vec![ACCOUNT_CHANGED.into()]),
    }
}

/// Who is signed in to a Harness, as of the machine's log's position `at`:
/// a window reads it again on an `account_changed` after it.
#[derive(Serialize, Deserialize, TS)]
#[ts(export, export_to = "harnesses/")]
pub struct Accounted {
    #[ts(type = "number")]
    pub at: i64,
    pub account: Account,
}

/// The machine's Account service. One instance owns its connections,
/// sign-in sessions and the processes used to ask providers for identity.
pub struct Accounts {
    harnesses: Harnesses,
    profiles: Option<Arc<Profiles>>,
    /// Held as a gateway is added: one at a time (#3138).
    adding: tokio::sync::Mutex<()>,
    logins: Logins,
    hosts: Arc<Hosts<Asker>>,
    /// The Person's network, where the machine says its logins and reads
    /// the others' (ADR 0174); none in a test.
    network: Option<Paired>,
    /// Woken as a sign-in changes, so the logins are said at once.
    signed: Arc<tokio::sync::Notify>,
    /// What each Harness whose folder says nothing of its sign-in last
    /// answered of it (#4884).
    pub(crate) answered: answered::Answered,
    /// Held while they are asked anew: one round at a time.
    asking: tokio::sync::Mutex<()>,
    /// The logins this machine's Accounts hold, as last read to say them.
    mine: tokio::sync::watch::Sender<Vec<network::Mine>>,
}
impl Accounts {
    pub fn new(harnesses: Harnesses) -> Self {
        Self {
            harnesses,
            profiles: None,
            adding: Default::default(),
            logins: Logins::default(),
            hosts: Hosts::new(IDLE),
            network: None,
            signed: Default::default(),
            answered: Default::default(),
            asking: Default::default(),
            mine: tokio::sync::watch::channel(Vec::new()).0,
        }
    }

    /// Says this machine's logins in `network`'s log and reads the other
    /// machines' there (ADR 0174).
    pub fn with_network(mut self, network: Paired) -> Self {
        self.network = Some(network);
        self
    }

    pub(crate) fn secrets(&self) -> Result<Secrets, Refusal> {
        (self.harnesses.secrets()).ok_or_else(|| Refusal::conflict("This engine keeps no secrets."))
    }

    /// Adds a gateway account (ADR 0078, decision 1): a new folder for its
    /// Harness, which sends its requests to `url` and asks for its key
    /// with `banda secret get <id>`, and the key in the machine's secrets.
    pub(crate) async fn add_gateway(&self, args: AddGateway) -> Result<GatewayAdded, Refusal> {
        let url = gateway_url(&args.url)?;
        if !Kind::named(&args.harness).is_some_and(|kind| kind.row().gateways) {
            return Err(Refusal::invalid("A gateway serves Claude Code or Codex."));
        }
        let profiles = self.owning()?;
        // To the end: the key is kept before its entry is, so another add
        // would take the same ID, and forget this one's key once refused.
        let _adding = self.adding.lock().await;
        let owned = Some(&*profiles.owned);
        let id = args.id.unwrap_or_else(|| {
            let base = id_of(args.name.as_deref().unwrap_or_default());
            entries::free_id(&self.harnesses.now(), owned, &base)
        });
        // Both before the key is kept: the ID names its file where there is
        // no keyring, and a taken one's key would be written over.
        profiles::check_id(&id)?;
        self.harnesses.check_free(owned, &id)?;
        secrets::typed(&args.key)?;
        let secrets = self.secrets()?;
        let account = ConnectAccount {
            harness: args.harness,
            id: id.clone(),
            name: args.name,
            colour: args.colour,
            icon: args.icon,
            kind: Some(AccountKind::Gateway),
            folder: None,
            login: None,
            person: None,
        };
        let kept = (secrets.put_new(&id, &args.key).await)
            .and_then(|kept| profiles.enter(account, Some(url)).map(|_| kept));
        match &kept {
            // Its key stays, though its entry may not be read back (#3789).
            Ok(_) => secrets.settle(&id, true),
            // A keyring that did not answer keeps the key once it does: this
            // then takes it out, as it does where the entry is refused.
            Err(_) => self.settle_key(&secrets, &id),
        }
        let kept = kept?;
        let account = profiles.saved(&id)?;
        Ok(GatewayAdded { account, kept })
    }

    /// Changes an entry's name, emblem, or whether it is offered.
    pub fn update_account(&self, change: UpdateAccount) -> Result<HarnessView, Refusal> {
        let updated = self.owning()?.update(change)?;
        // A new name is said to the network's other machines at once.
        self.signed.notify_one();
        Ok(updated)
    }

    /// Chooses the account a new Thread starts on, or takes it back.
    pub fn set_start(&self, start: SetStart) -> Result<(), Refusal> {
        self.owning()?.set_start(start)
    }

    /// Sets the models in a Harness's menu, or takes them back (ADR 0114,
    /// decision 7).
    pub fn set_models(&self, set: SetModels) -> Result<(), Refusal> {
        self.owning()?.set_models(set)
    }

    /// The list of the machine's Accounts as of its log's position `at`
    /// (ADR 0108, decision 4).
    pub fn list(&self, at: i64) -> AccountList {
        self.reader()(at)
    }

    /// Who each Account of a Harness Banda knows is signed in as, and when
    /// that ends, as its folder holds it now (ADR 0158).
    pub async fn sign_ins(&self) -> Vec<AccountSignIn> {
        sign_ins_of(&self.harnesses).await
    }

    /// The sign-ins of the Accounts offered that are due a word at `now`
    /// (ADR 0158, decision 3), not yet kept as told.
    pub async fn ending(&self, now: i64) -> Vec<Ending> {
        let sign_ins = self.sign_ins().await;
        let list = self.harnesses.now();
        let named = |id: &str| {
            let one = list.iter().find(|one| one.id == id)?;
            one.enabled.then(|| one.name.clone())
        };
        ahead::due(&sign_ins, named, now)
    }

    /// Keeps the login `harness`'s folder holds now as the one it was signed
    /// in as: after another login was said there, the Person's choice
    /// (ADR 0158, decision 1).
    pub async fn keep_login(&self, harness: &str) -> Result<AccountSignIn, Refusal> {
        let entry = (self.harnesses.find(harness))
            .ok_or_else(|| Refusal::not_found("There is no Account with that ID."))?;
        let held = sign_ins::held(&entry).await.flatten();
        let held = held.ok_or_else(|| {
            Refusal::conflict(format!("{} keeps no sign-in to a plan.", entry.name))
        })?;
        self.owning()?.keep_login(harness, &held.login)?;
        let said = self
            .sign_ins()
            .await
            .into_iter()
            .find(|one| one.account == harness);
        said.ok_or_else(|| Refusal::not_found("There is no Account with that ID."))
    }

    /// What reads the list as of a position, apart from the service, so a
    /// task can keep it.
    fn reader(&self) -> impl Fn(i64) -> AccountList + Clone + Send + 'static {
        let harnesses = self.harnesses.clone();
        let store = self.profiles.as_ref().map(|profiles| profiles.store());
        let owned = (self.profiles.as_ref()).map(|profiles| profiles.owned.clone());
        let network = self.network.clone();
        let mine = self.mine.subscribe();
        move |at| {
            let (start, models) =
                (store.as_ref()).map_or_else(Default::default, |store| store.agents());
            let views = harnesses.views();
            let listed = harnesses.now();
            let free = |base: &str| entries::free_id(&listed, owned.as_deref(), base);
            let mut list = answer::answer(at, views, free, start, models);
            if let Some(network) = &network {
                let held = network.logins();
                let held = held.borrow();
                list.elsewhere = network::elsewhere(&list.accounts, &held);
                list.machines = network::machines(&list.accounts, &mine.borrow(), &held);
            }
            list.available = crate::list::known()
                .iter()
                .filter(|entry| entries::missing(&listed, entry))
                .map(|entry| HarnessView::of(entry, entry.name.chars().take(1).collect(), 0))
                .collect();
            let google = crate::kinds::ANTIGRAVITY;
            let note = if harnesses.0.lock().unwrap().legacy_gemini {
                "Found Gemini CLI. Install Antigravity CLI separately for Gemini with a personal Google account."
            } else {
                "Antigravity CLI (agy) uses one Google sign-in on this machine. Gemini CLI is a separate program."
            };
            list.setup_notes.insert(google.id.into(), note.into());
            list.omarchy = omarchy::offers(&harnesses);
            list
        }
    }

    /// Follows the folders the list is made from, and the logins the
    /// network's machines say, and writes `list_changed` each time it
    /// reads otherwise: after a command, the CLI or a change by hand
    /// alike. Beside it, says this machine's logins in the network's log
    /// ([`Accounts::say_logins`]).
    pub(crate) fn follow(&self, project: ModuleProject) {
        self.harnesses.discover();
        self.say_logins();
        let mut watch = match project.watch(self.harnesses.folders()) {
            Ok(watch) => watch,
            Err(error) => {
                tracing::warn!(%error, "the Accounts are not followed: a window sees a change as it reads them again");
                return;
            }
        };
        if let [folder, ..] = watch.limited() {
            tracing::warn!(
                folder = %folder.display(),
                "the system had no watch left, so a change of the Accounts by hand is not told: \
                 raise inotify's max_user_watches"
            );
        }
        let reader = self.reader();
        let programs = self.harnesses.clone();
        // Held weakly: a strong hold keeps the machine's Project, and its
        // lock, open after the engine lets it go.
        let project = project.downgrade();
        let read = move || {
            let reader = reader.clone();
            tokio::task::spawn_blocking(move || reader(0))
        };
        let mut held = self.network.as_ref().map(Paired::logins);
        let signed = self.signed.clone();
        let mut mine = self.mine.subscribe();
        tokio::spawn(async move {
            let Ok(mut was) = read().await else {
                return;
            };
            let mut probe = tokio::time::interval(Duration::from_secs(30));
            probe.tick().await;
            loop {
                tokio::select! {
                    _ = probe.tick() => {
                        if project.upgrade().is_none() { return; }
                        let programs = programs.clone();
                        let _ = tokio::task::spawn_blocking(move || programs.discover()).await;
                    }
                    changed = watch.next() => match changed {
                        // An Account came or went: its login with it.
                        Some(_) => signed.notify_one(),
                        None => return,
                    },
                    () = told(&mut held) => {}
                    // What this machine holds was read anew.
                    changed = mine.changed() => if changed.is_err() { return },
                }
                let Ok(now) = read().await else {
                    return;
                };
                if now == was {
                    continue;
                }
                was = now;
                let Some(project) = project.upgrade() else {
                    return;
                };
                tell_list(&project).await;
            }
        });
    }

    /// Says this machine's logins in the network's log (ADR 0174): as it
    /// starts, as a sign-in or an Account changes, as another machine
    /// says its own, and every [`LOGINS_AGAIN`], as a sign-in by hand in a
    /// terminal tells nothing. An Account whose login another machine
    /// named later takes that name and icon (decision 5).
    fn say_logins(&self) {
        let Some(network) = self.network.clone() else {
            return;
        };
        let (harnesses, signed) = (self.harnesses.clone(), self.signed.clone());
        let (mine, profiles) = (self.mine.clone(), self.profiles.clone());
        tokio::spawn(async move {
            let mut again = tokio::time::interval(LOGINS_AGAIN);
            again.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
            again.tick().await;
            let mut told_by = Some(network.logins());
            // The names this machine refused, each said once.
            let mut refused: Vec<network::Mine> = Vec::new();
            let mut sign_ins = None;
            loop {
                // Read again but when another machine spoke, which changes
                // nothing this machine's folders hold.
                if sign_ins.is_none() {
                    sign_ins = Some(sign_ins_of(&harnesses).await);
                }
                let read = sign_ins.as_deref().unwrap_or_default();
                let accounts = harnesses.views();
                let held = network::said(&accounts, read, |id| harnesses.named_at(id));
                let others = (told_by.as_mut())
                    .map(|told| told.borrow_and_update().clone())
                    .unwrap_or_default();
                for renamed in network::renamed(&held, &others) {
                    let Some(profiles) = profiles.as_deref() else {
                        break;
                    };
                    if refused.contains(&renamed) {
                        continue;
                    }
                    let (account, login) = &renamed;
                    let icon = network::icon_of(login);
                    match profiles.take_name(account, &login.name, icon, login.named_at) {
                        // Said again at once, by its new name.
                        Ok(true) => signed.notify_one(),
                        // Named here meanwhile, or the name is another's.
                        Ok(false) => {}
                        Err(refusal) => {
                            tracing::warn!(%account, why = %refusal.message, "an Account keeps its name here, not the one another machine gave its login");
                            refused.retain(|(one, _)| one != account);
                            refused.push(renamed);
                        }
                    }
                }
                let said = held.iter().map(|(_, login)| login.clone()).collect();
                if *mine.borrow() != held {
                    mine.send_replace(held);
                }
                let network = network.clone();
                let saying = tokio::task::spawn_blocking(move || network.say_logins(said)).await;
                if let Ok(Err(refusal)) = saying {
                    tracing::warn!(why = %refusal.message, "this machine's logins are not in its log");
                }
                tokio::select! {
                    () = signed.notified() => sign_ins = None,
                    () = told(&mut told_by) => {}
                    _ = again.tick() => sign_ins = None,
                }
            }
        });
    }

    /// Forgets the keys this engine left with no Account in use as it last
    /// ended, as it starts; none while `harnesses.toml` does not read, as
    /// which are in use is not known then.
    pub(crate) fn settle_keys_left(&self) {
        if let (Some(secrets), Ok(list)) = (self.harnesses.secrets(), self.harnesses.read()) {
            secrets.settle_left(|id| in_use(&list, id));
        }
    }

    /// Keeps or forgets the marked key of `id`, as it is in use or not: left
    /// to the next start where that is not known.
    fn settle_key(&self, secrets: &Secrets, id: &str) {
        if let Ok(list) = self.harnesses.read() {
            secrets.settle(id, in_use(&list, id));
        }
    }

    fn owning(&self) -> Result<&Profiles, Refusal> {
        self.profiles
            .as_deref()
            .ok_or_else(|| Refusal::conflict("Account folders are not configured on this engine."))
    }

    /// Keeps a new key for the gateway account `harness`.
    pub(crate) async fn set_key(&self, args: AccountKey) -> Result<Kept, Refusal> {
        self.gateway(&args.harness)?;
        self.secrets()?.put(&args.harness, &args.key).await
    }

    /// The key of the gateway account `id`, for its Harness's `banda secret
    /// get`: only the machine's admin gets it, and a pass that account
    /// runs, of its own process or of a session in it, which its Claude
    /// Code and Codex ask with, and which its Agents' shells share. The
    /// method is `Read` for that pass, whatever its Person's role and
    /// trust; anyone else is asked the admin's right here (#3371).
    pub(crate) async fn secret(&self, call: &Call, id: &str) -> Result<String, Refusal> {
        // Asked before the entry is looked up: a caller refused learns
        // nothing of which accounts there are.
        match call.participant() {
            Participant::Agent(_) if call.runs() == Some(id) => {}
            Participant::Agent(_) => {
                return Err(Refusal::forbidden(
                    "Only this Account's own Harness reads its key.",
                ));
            }
            _ => call.allowed(Right::Administer).await?,
        }
        self.gateway(id)?;
        self.secrets()?.get(id).await
    }

    /// Hands `key` to Codex's own `codex login --with-api-key` for the
    /// account `harness`, which keeps it: Banda keeps none.
    pub(crate) async fn api_key(&self, call: Call, args: AccountKey) -> Result<(), Refusal> {
        let harness = self
            .harnesses
            .get(&args.harness)
            .map_err(Refusal::invalid)?;
        if !harness.row().is_some_and(|row| row.api_way.is_none()) {
            return Err(Refusal::invalid(
                "Only Codex takes an API key here: Claude Code signs in to Anthropic Console itself.",
            ));
        }
        let key = secrets::typed(&args.key)?;
        let environment = call.project().environment();
        let (harness, cli) = crate::cli::find(&*environment, &harness).await?;
        let cli = cli.ok_or_else(|| Refusal::conflict("This Account names no Codex CLI."))?;
        if let Err(error) = harness.make_shadow().await {
            tracing::warn!(%error, "an account's home does not shadow its Harness's");
        }
        // The Person's own act, with the key they typed on its input:
        // outside the fence, on pipes, as Codex reads a key only from them.
        let mut login =
            banda_kernel::Program::act(&cli.path, vec!["login".into(), "--with-api-key".into()]);
        login.env = harness.env.clone();
        login_with_key(&*environment, &login, key).await?;
        self.changed(&call, &harness.id).await
    }

    /// The entry `id`, if it is a gateway account whose key Banda keeps.
    fn gateway(&self, id: &str) -> Result<Harness, Refusal> {
        let harness = self.harnesses.get(id).map_err(Refusal::invalid)?;
        if harness.url.is_none() {
            return Err(Refusal::not_found(
                "Banda keeps no key for this Account: only a gateway has one.",
            ));
        }
        Ok(harness)
    }

    /// Who a gateway account is signed in as: its address, with its key
    /// kept or not, or why that is not known. No Harness is asked: Banda
    /// holds what it would say.
    async fn gateway_signed_in(&self, harness: &Harness) -> Result<SignedInAs, Refusal> {
        let url = harness.url.clone().unwrap_or_default();
        let host = reqwest::Url::parse(&url)
            .ok()
            .and_then(|u| u.host_str().map(str::to_owned))
            .unwrap_or_else(|| url.clone());
        let kept = match self.harnesses.secrets() {
            Some(secrets) => secrets.has(&harness.id).await?,
            None => false,
        };
        Ok(SignedInAs {
            signed_in: kept,
            label: if kept {
                format!("Gateway · {host}")
            } else {
                "No key".to_owned()
            },
            detail: Some(url),
            email: None,
            organization: None,
            email_of_another: false,
        })
    }

    pub fn with_store(
        mut self,
        owned: PathBuf,
        store: Arc<dyn AccountStore>,
        secrets: Secrets,
    ) -> Self {
        self.profiles = Some(Arc::new(Profiles::new(
            owned,
            self.harnesses.clone(),
            store,
        )));
        self.harnesses.secrets_in(secrets);
        self
    }

    pub fn profiles(&self) -> Result<Vec<AccountProfile>, Refusal> {
        self.owning()?.profiles()
    }

    pub(crate) async fn remove_account(
        &self,
        call: Call,
        args: RemoveAccount,
    ) -> Result<String, Refusal> {
        let to = self.remove(&args.harness, args.to.as_deref(), call.participant())?;
        self.hosts.let_go(call.project().id(), Some(&args.harness));
        let author = call.participant();
        let to = call
            .command(move |tx| {
                gone::tell_removed(tx, author, &args.harness, to.clone())?;
                Ok(to)
            })
            .await?;
        if !call.project().reacted(REACTED).await {
            tracing::warn!("Account removed; some Projects will apply the move when they catch up");
        }
        Ok(to)
    }

    pub fn remove(
        &self,
        id: &str,
        expected: Option<&str>,
        by: banda_kernel::Participant,
    ) -> Result<String, Refusal> {
        self.removing(id, |profiles| profiles.remove(id, expected, by))
    }

    /// Has `remove` take the account `id` out of the list, and its key go
    /// with it where it is a gateway's.
    fn removing(
        &self,
        id: &str,
        remove: impl FnOnce(&Profiles) -> Result<String, Refusal>,
    ) -> Result<String, Refusal> {
        let profiles = self.owning()?;
        // A removed gateway's key does not outlive it in the keyring, though
        // the engine ends right after: marked first. One turned off has one.
        let gateway =
            (self.harnesses.find(id)).is_some_and(|one| one.url.is_some() && one.retired.is_none());
        let Some(secrets) = self.harnesses.secrets().filter(|_| gateway) else {
            return remove(profiles);
        };
        secrets.leaving(id);
        let removed = remove(profiles);
        self.settle_key(&secrets, id);
        removed
    }

    pub fn connect(&self, mut account: ConnectAccount) -> Result<HarnessView, Refusal> {
        let profiles = self.owning()?;
        let login = account.login.take();
        let made = profiles.connect(account)?;
        if let Some(login) = login {
            profiles.keep_login(&made.id, &login)?;
        }
        Ok(made)
    }

    pub(crate) async fn account(&self, call: Call, harness: String) -> Result<Accounted, Refusal> {
        let mut read = self.account_in(call.project(), harness.clone()).await?;
        if let (Some(who), Ok(entry)) =
            (&mut read.account.signed_in_as, self.harnesses.get(&harness))
        {
            sign_ins::put_right(&entry, who).await;
        }
        Ok(read)
    }

    /// Some adapters report sign-in only at startup. A recheck after an
    /// external sign-in needs a fresh report. Leave an active login alone.
    pub(crate) async fn refresh_sign_in(&self, project: &ModuleProject, harness: &str) {
        self.hosts
            .let_go_if(project.id(), harness, |asker| asker.idle_since().is_some())
            .await;
    }

    /// [`Accounts::account`] in `project`, the machine's: what a setup
    /// asks, which no call waits for.
    pub(crate) async fn account_in(
        &self,
        project: &ModuleProject,
        harness: String,
    ) -> Result<Accounted, Refusal> {
        // Read before the Harness is: a change after it is a later event.
        let at = project.at().await?;
        if let Ok(gateway) = self.gateway(&harness) {
            let account = Account {
                ways: Vec::new(),
                adapter: None,
                cli: None,
                signed_in_as: Some(self.gateway_signed_in(&gateway).await?),
                signs_out: false,
            };
            return Ok(Accounted { at, account });
        }
        let harness = self.harnesses.get(&harness).map_err(Refusal::invalid)?;
        let asked = self.answered.asking();
        // Another machine's window signs in by `login_account` too, by the
        // ways `status` marks for it (ADR 0186, decision 1).
        let account = self.ask(project, &harness).await;
        if answered::only_asked(&harness) {
            let said = account
                .as_ref()
                .ok()
                .and_then(|one| one.signed_in_as.as_ref());
            let signed_in = said.map(|one| one.signed_in);
            if self.answered.keep(asked, &harness, signed_in) {
                tell_list(project).await;
            }
        }
        Ok(Accounted {
            at,
            account: account?,
        })
    }

    /// What `harness` itself says of its account.
    async fn ask(&self, project: &ModuleProject, harness: &Harness) -> Result<Account, Refusal> {
        let (asker, _asking) = self.asker_of(project, harness).await?;
        Ok(asker.process.account(harness).await?)
    }

    /// `harness`'s status; with the sign-in that runs for it when `runs`,
    /// its caller being one who takes it up.
    pub(crate) async fn status(
        &self,
        call: Call,
        harness: String,
        runs: bool,
    ) -> Result<AccountStatus, Refusal> {
        let account = self.account(call, harness.clone()).await?;
        let entry = self.harnesses.get(&harness).map_err(Refusal::invalid)?;
        let ways = account.account.ways_for(&entry);
        Ok(AccountStatus {
            login: runs
                .then(|| self.logins.running(&harness, None))
                .flatten()
                .and_then(|now| {
                    Some(RunningLogin {
                        way: now.way?,
                        login: now.login,
                    })
                }),
            harness,
            ways,
            signed_in_as: account.account.signed_in_as,
        })
    }

    /// The local window also comes through the door. Only a different
    /// device needs a sign-in that works away from the CLI's computer.
    pub(crate) fn remote(&self, call: &Call) -> bool {
        call.device().is_some_and(|id| {
            !self
                .network
                .as_ref()
                .is_some_and(|network| network.here(id))
        })
    }

    pub(crate) async fn login_account(
        &self,
        call: Call,
        args: LoginAccount,
    ) -> Result<LoginStatus, Refusal> {
        self.login_in(call.project(), call.participant(), self.remote(&call), args)
            .await
    }

    /// [`Accounts::login_account`] in `project`, the machine's, as `by`
    /// asked: what a setup starts, which no call waits for.
    pub(crate) async fn login_in(
        &self,
        project: &ModuleProject,
        by: Participant,
        remote: bool,
        args: LoginAccount,
    ) -> Result<LoginStatus, Refusal> {
        let selected = self
            .harnesses
            .get(&args.harness)
            .map_err(Refusal::invalid)?;
        if !selected.engine_signs_in() {
            return Err(Refusal::invalid(if selected.url.is_some() {
                "A gateway signs in with its key: set_key gives it a new one."
            } else {
                "Managed sign-in supports Claude Code and Codex Accounts."
            }));
        }
        args.check_way(&selected, remote)?;
        // One that runs already, by the way asked, is the one: wherever
        // the Person started it, a Task, Settings or the CLI, each shows it
        // (ADR 0186, decision 1). An Agent is not handed the Person's.
        if let Participant::Person(_) = by
            && let Some(running) = self.logins.running(&args.harness, args.way.as_deref())
        {
            return Ok(running);
        }
        // An Account whose folder is Omarchy's signs in to Banda's own
        // from now on, as the login it held there, whose address the
        // sign-in starts with; its process starts again there (ADR 0158,
        // decision 2).
        if let Some(profiles) = &self.profiles
            && profiles.omarchy_s(&selected)
        {
            if selected.login.is_none()
                && let Some(held) = sign_ins::held(&selected).await.flatten()
            {
                profiles.keep_login(&args.harness, &held.login)?;
            }
            if profiles.home_for_sign_in(&selected)? {
                self.hosts.let_go(project.id(), Some(&args.harness));
            }
        }
        let (harness, asker, held) = self.asker(project, &args.harness).await?;
        let ways = asker.process.ways();
        let way = if args.way.as_deref() == Some(DEVICE_CODE) && has_device_code(&harness) {
            let (_, cli) = crate::cli::find(&*project.environment(), &harness).await?;
            let cli = cli.ok_or_else(|| Refusal::conflict("This Account names no Codex CLI."))?;
            device_code(&harness, &cli.path)
                .ok_or_else(|| Refusal::conflict("This Account signs in with no device code."))?
        } else {
            match args.way {
                Some(id) => ways.iter().find(|way| way.id == id),
                None if ways.len() == 1 => ways.first(),
                _ => None,
            }
            .filter(|way| fits(&harness, &way.id))
            .ok_or_else(|| Refusal::invalid("Choose a sign-in way from account_status.ways."))?
            .clone()
        };
        let (status, cancel) = self
            .logins
            .reserve(&harness.id, Some(&way), harness.person)?;
        // It may be removed while its Harness started: one removed after
        // this cancels the sign-in it finds (`gone.rs`).
        if let Err(off) = self.harnesses.get(&harness.id) {
            self.logins.forget(&status.login);
            return Err(Refusal::invalid(off));
        }
        let way = addressed(&harness, way);
        let before = sign_ins::held(&harness)
            .await
            .flatten()
            .and_then(|held| held.digest);
        if let Some(program) = way.terminal {
            let environment = project.environment();
            let size = banda_kernel::PtySize {
                rows: 30,
                cols: 100,
            };
            let finish = self.kept_then(&harness.id, before, self.finish(project, by, &harness.id));
            let started = match environment.pty(&program, size) {
                Ok((process, pty)) => {
                    let process = process.holding(held);
                    self.logins
                        .terminal(&status.login, process, pty, cancel, finish);
                    Ok(())
                }
                // Where there is no terminal, as on Windows yet, the
                // program runs on pipes: Claude Code's and Codex's own
                // sign-in print their page and read a code so too.
                Err(error) if error.kind() == std::io::ErrorKind::Unsupported => environment
                    .spawn(&program.on_pipes(), banda_kernel::Input::Piped)
                    .map(|process| {
                        let process = process.holding(held);
                        self.logins
                            .piped(&status.login, process, cancel, finish, logins::BOUND);
                    }),
                Err(error) => Err(error),
            };
            if let Err(error) = started {
                self.logins.forget(&status.login);
                return Err(Refusal::conflict(format!(
                    "The sign-in could not start: {error}"
                )));
            }
        } else {
            self.logins.agent(
                &status.login,
                async move {
                    let _held = held;
                    asker.process.sign_in(&way.id).await.map_err(Into::into)
                },
                cancel,
                self.kept_then(&harness.id, before, self.finish(project, by, &harness.id)),
            );
        }
        Ok(status)
    }

    /// `finish` after the login a sign-in of `harness` ended with is kept,
    /// when the folder holds a new sign-in (`before` was another, or none)
    /// and its entry kept none: a sign-in that failed or was cancelled
    /// keeps nothing, and one that ended as another login is said, not
    /// kept (ADR 0158, decisions 1 and 2).
    fn kept_then(
        &self,
        harness: &str,
        before: Option<[u8; 32]>,
        finish: impl Future<Output = ()> + Send + 'static,
    ) -> impl Future<Output = ()> + Send + 'static {
        let harnesses = self.harnesses.clone();
        let profiles = self.profiles.clone();
        let id = harness.to_owned();
        async move {
            if let (Some(profiles), Some(entry)) = (profiles, harnesses.find(&id))
                && entry.login.is_none()
                && let Some(held) = sign_ins::held(&entry).await.flatten()
                && held.digest.is_some_and(|now| Some(now) != before)
                && let Err(refusal) = profiles.keep_login(&id, &held.login)
            {
                tracing::warn!(account = %id, ?refusal, "a sign-in's login was not kept");
            }
            finish.await;
        }
    }

    /// Runs `line`, the installer of `harness`'s CLI, to its end, as a
    /// sign-in runs: watched, cancelled and bounded the same
    /// way, and every process of the Harness let go of as it ends, so the
    /// next look finds its CLI (ADR 0140, decision 3).
    pub(crate) fn install(
        &self,
        project: &ModuleProject,
        by: Participant,
        harness: &str,
        line: &str,
    ) -> Result<LoginStatus, Refusal> {
        let (status, cancel) = self.logins.reserve(harness, None, None)?;
        let program = crate::kinds::installer(line);
        let input = banda_kernel::Input::Null;
        match project.environment().spawn(&program, input) {
            Ok(process) => self.logins.piped(
                &status.login,
                process,
                cancel,
                self.finish(project, by, harness),
                INSTALLING,
            ),
            Err(error) => {
                self.logins.forget(&status.login);
                return Err(Refusal::conflict(format!(
                    "The installer could not start: {error}"
                )));
            }
        }
        Ok(status)
    }

    /// A sign-in's or an install's status as it changes.
    pub(crate) fn job(
        &self,
        id: &str,
    ) -> Result<tokio::sync::watch::Receiver<LoginStatus>, Refusal> {
        self.logins.watch(id)
    }

    /// Stops a sign-in or an install that runs; one that ended stays so.
    pub(crate) fn cancel_job(&self, id: &str) {
        let _ = self.logins.cancel(id);
    }

    /// Lets go of an ended job's report.
    pub(crate) fn forget_job(&self, id: &str) {
        self.logins.forget(id);
    }

    /// The Person whose own account the sign-in `login` signs in to.
    pub(crate) fn signing_for(&self, login: &str) -> Option<PersonId> {
        self.logins.kept(login)
    }
    pub(crate) fn login_status(&self, args: LoginId) -> Result<LoginStatus, Refusal> {
        self.logins.status(&args.login)
    }
    pub(crate) async fn login_input(&self, args: LoginInput) -> Result<(), Refusal> {
        self.logins.input(&args.login, &args.text).await
    }
    pub(crate) fn login_cancel(&self, args: LoginId) -> Result<(), Refusal> {
        self.logins.cancel(&args.login)
    }
    /// A sign-in's status as it changes (ADR 0108, decision 5).
    pub(crate) fn login_watch(&self, args: LoginId) -> Result<Stream, Refusal> {
        self.logins.watching(&args.login)
    }

    /// Lets go of an ended sign-in's report before it expires: the engine
    /// finished the sign-in as it ended, so the Account is read again
    /// already. It stays for Agents' tools (ADR 0108, decision 5).
    pub(crate) fn login_finish(&self, args: LoginId) -> Result<(), Refusal> {
        if !self.logins.status(&args.login)?.done {
            return Err(Refusal::conflict("Sign-in is still running."));
        }
        self.logins.forget(&args.login);
        Ok(())
    }

    /// What the engine does as a sign-in of `harness` ends, before it says
    /// so: lets go of the Harness's processes and says its account changed,
    /// so nothing waits for a window to finish it (ADR 0108, decision 5).
    fn finish(
        &self,
        project: &ModuleProject,
        by: Participant,
        harness: &str,
    ) -> impl Future<Output = ()> + Send + 'static {
        let (hosts, answered) = (self.hosts.clone(), self.answered.clone());
        let entry = self.harnesses.find(harness);
        let project = project.downgrade();
        let subject = harness.to_owned();
        async move {
            let Some(project) = project.upgrade() else {
                return;
            };
            hosts.let_go(project.id(), Some(&subject));
            if let Some(entry) = entry {
                answered.forget(&entry);
            }
            let told = subject.clone();
            match project.write(move |tx| tell_changed(tx, by, &told)).await {
                Ok(()) => heard(&project, &subject).await,
                Err(error) => tracing::warn!(%error, "a sign-in's end was not told"),
            }
        }
    }

    pub(crate) async fn sign_in(
        &self,
        call: Call,
        harness: String,
        way: String,
    ) -> Result<(), Refusal> {
        let (harness, asker, _asking) = self.asker(call.project(), &harness).await?;
        let process = &asker.process;
        // One in a terminal ran there: only the account changed. A Harness
        // whose sign-in the engine runs has one door to it, `login_account`,
        // on its machine's window as on another's (ADR 0186, decision 1):
        // an old window's terminal is refused.
        let by_its_door = || {
            Refusal::invalid(format!(
                "{} signs in from the Task or Settings now: sign in there again.",
                harness.name
            ))
        };
        match process.ways().iter().find(|w| w.id == way) {
            Some(found) if found.terminal.is_none() => process.sign_in(&way).await?,
            Some(_) if !harness.engine_signs_in() => {}
            Some(_) => return Err(by_its_door()),
            // An older window's way for another machine's, Codex's CLI.
            None if harness.engine_signs_in() => return Err(by_its_door()),
            None => {
                return Err(Refusal::not_found(format!(
                    "{} offers no such way to sign in.",
                    harness.name
                )));
            }
        }
        self.changed(&call, &harness.id).await
    }

    pub(crate) async fn sign_out(&self, call: Call, harness: String) -> Result<(), Refusal> {
        let (harness, asker, _asking) = self.asker(call.project(), &harness).await?;
        asker.process.sign_out().await?;
        self.changed(&call, &harness.id).await
    }

    /// Harness entry `id` with the module's process of it, started if need
    /// be, held busy while the guard lives. A start that failed is refused
    /// as [`Failed`] says: `conflict` only when it lasts.
    async fn asker(
        &self,
        project: &ModuleProject,
        id: &str,
    ) -> Result<(Harness, Arc<Asker>, Held), Refusal> {
        let harness = self.harnesses.get(id).map_err(Refusal::invalid)?;
        let (asker, held) = self.asker_of(project, &harness).await?;
        Ok((harness, asker, held))
    }

    /// [`Accounts::asker`] of `harness`, an entry that is off or removed
    /// too.
    async fn asker_of(
        &self,
        project: &ModuleProject,
        harness: &Harness,
    ) -> Result<(Arc<Asker>, Held), Refusal> {
        let asker = (self.hosts)
            .get(project.id(), project.environment(), harness)
            .await?;
        let held = asker.activity.hold();
        Ok((asker, held))
    }

    /// After a sign-in or a sign-out: ACP has a client start the Harness
    /// again, so it reads the account anew. The module lets go of its own
    /// process, says the account changed, and answers once every holder of
    /// the Harness's process has heard it. The receipt keeps the answer,
    /// and the kernel answers the same command, sent again, from it.
    async fn changed(&self, call: &Call, harness: &str) -> Result<(), Refusal> {
        self.hosts.let_go(call.project().id(), Some(harness));
        if let Some(entry) = self.harnesses.find(harness) {
            self.answered.forget(&entry);
        }
        self.signed.notify_one();
        let (by, subject) = (call.participant(), harness.to_owned());
        call.command(move |tx| tell_changed(tx, by, &subject))
            .await?;
        heard(call.project(), harness).await;
        Ok(())
    }
}

/// Who each Account of a Harness Banda knows in `harnesses` is signed in
/// as, and when that ends (ADR 0158).
async fn sign_ins_of(harnesses: &Harnesses) -> Vec<AccountSignIn> {
    let (list, _) = harnesses.followed();
    let offered: Vec<_> = list.iter().filter(|one| one.retired.is_none()).collect();
    sign_ins::read_all(&offered).await
}

/// Returns once the logins of the network's machines in `held` change;
/// never with no network, or once it is gone.
async fn told(held: &mut Option<tokio::sync::watch::Receiver<Vec<MachineLogins>>>) {
    let gone = match held {
        Some(held) => held.changed().await.is_err(),
        None => true,
    };
    if gone {
        std::future::pending().await
    }
}

/// An Account ID made of `name`: its letters and digits, lowercase, the
/// rest a hyphen; `gateway` for a name with none.
fn id_of(name: &str) -> String {
    let words: Vec<String> = (name
        .to_lowercase()
        .split(|c: char| !c.is_ascii_alphanumeric()))
    .filter(|word| !word.is_empty())
    .map(str::to_owned)
    .collect();
    // Short enough for a number after it, in the 80 an ID may be.
    let id: String = words.join("-").chars().take(60).collect();
    match id.trim_end_matches('-') {
        "" => "gateway".into(),
        id => id.into(),
    }
}

/// Says that the list of Accounts, or where a new Task starts by it, reads
/// otherwise.
async fn tell_list(project: &ModuleProject) {
    let owner = Participant::Person(project.owner());
    let wrote = project
        .write(move |tx| tx.say(&Fact::ListChanged, None, owner).map(|_| ()))
        .await;
    if let Err(error) = wrote {
        tracing::warn!(%error, "a change of the Accounts was not told");
    }
}

/// Says that `harness`'s sign-in changed: every process of it goes.
fn tell_changed(
    tx: &mut banda_kernel::Tx<'_>,
    by: Participant,
    harness: &str,
) -> Result<(), banda_kernel::Error> {
    let changed = tx.say(&Fact::AccountChanged(None), Some(harness), by);
    changed.map(|_| ())
}

/// Waits a while for everything that lets go of `harness`'s processes to
/// hear it changed.
async fn heard(project: &ModuleProject, harness: &str) {
    if !project.reacted(REACTED).await {
        tracing::warn!(harness, "an account changed before all heard it");
    }
}

/// The way that signs in with a code shown on another computer.
pub(crate) const DEVICE_CODE: &str = "device-code";

/// `way` with the address `harness` was signed in as filled in, where its
/// Harness's own way takes one: the Person signs in as it, not another
/// (ADR 0158, decision 2).
fn addressed(harness: &Harness, mut way: crate::model::SignInWay) -> crate::model::SignInWay {
    let email = harness
        .login
        .as_ref()
        .and_then(|login| login.email.as_deref());
    if let (Some(row), Some(email)) = (harness.row(), email)
        && let (Some(flag), Some(program)) = (row.email, way.terminal.as_mut())
        && way.id == row.own_way
    {
        program.args.extend([flag.to_owned(), email.to_owned()]);
    }
    way
}

const DEVICE_ARGS: [&str; 2] = ["login", "--device-auth"];

/// The CLI's own device login, without its ACP server arguments. Codex
/// offers this alongside browser login, Grok uses it for its own way.
pub(crate) fn device_login(harness: &Harness, cli: &str) -> banda_kernel::Program {
    let args = Vec::from(DEVICE_ARGS.map(str::to_owned));
    let mut program = banda_kernel::Program::terminal(cli, args);
    program.env = harness.env.clone();
    program
}

/// The way `harness` signs in with a code shown on another computer, its
/// CLI's `login --device-auth` at `cli`, which needs no port of this
/// machine's (ADR 0120, decision 3; ADR 0186, decision 1). None for a
/// Harness whose CLI has none, or an account that is no subscription.
fn device_code(harness: &Harness, cli: &str) -> Option<crate::model::SignInWay> {
    if !has_device_code(harness) {
        return None;
    }
    Some(crate::model::SignInWay {
        id: DEVICE_CODE.into(),
        name: "ChatGPT (device code)".into(),
        description: Some("For an account with device codes turned on.".into()),
        terminal: Some(device_login(harness, cli)),
        elsewhere: false,
    })
}

/// Whether `list` has an Account `id` that stands, one turned off too.
fn in_use(list: &[Harness], id: &str) -> bool {
    (list.iter()).any(|one| one.id == id && one.retired.is_none())
}

/// `url` as a gateway's address: an absolute http(s) URL with no
/// credentials in it, which go in the key.
fn gateway_url(url: &str) -> Result<String, Refusal> {
    let parsed = reqwest::Url::parse(url.trim()).map_err(|_| {
        Refusal::invalid("A gateway's address is a URL, such as https://openrouter.ai/api.")
    })?;
    if !matches!(parsed.scheme(), "https" | "http") || parsed.host_str().is_none() {
        return Err(Refusal::invalid(
            "A gateway's address starts with https://.",
        ));
    }
    if !parsed.username().is_empty() || parsed.password().is_some() {
        return Err(Refusal::invalid(
            "A gateway's address carries no credentials: the key goes in the key.",
        ));
    }
    Ok(url.trim().trim_end_matches('/').to_owned())
}

/// Keeps in `marker` that Omarchy's Accounts were adopted, so a start
/// adopts them once.
fn mark_adopted(marker: &Path) {
    if let Err(error) = std::fs::write(marker, "") {
        tracing::warn!(%error, "that Omarchy's Accounts are adopted was not kept");
    }
}

/// Has Claude Code in `folder`, a gateway account's own, ask for its key
/// with `banda secret get <id>`: its `apiKeyHelper` (ADR 0078, decision 1).
/// `banda` is first on the PATH of each Harness process Banda starts.
fn ask_for_key(folder: &Path, id: &str) -> std::io::Result<()> {
    let file = folder.join("settings.json");
    let mut settings = match std::fs::read_to_string(&file) {
        Ok(text) => serde_json::from_str(&text).unwrap_or_else(|_| serde_json::json!({})),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => serde_json::json!({}),
        Err(error) => return Err(error),
    };
    settings["apiKeyHelper"] = format!("banda secret get {id}").into();
    let text = serde_json::to_string_pretty(&settings).map_err(std::io::Error::other)?;
    std::fs::write(file, text + "\n")
}

/// Runs `login`, Codex's `login --with-api-key`, in `environment` with
/// `key` on its input.
async fn login_with_key(
    environment: &dyn Environment,
    login: &banda_kernel::Program,
    key: &str,
) -> Result<(), Refusal> {
    use tokio::io::AsyncWriteExt;
    let mut started = environment
        .spawn(login, banda_kernel::Input::Piped)
        .map_err(|e| Refusal::conflict(format!("Codex could not start: {e}.")))?;
    if let Some(mut input) = started.stdin.take() {
        input
            .write_all(format!("{key}\n").as_bytes())
            .await
            .map_err(|e| Refusal::conflict(format!("Codex took no key: {e}.")))?;
    }
    let output = tokio::time::timeout(Duration::from_secs(60), started.wait_with_output())
        .await
        .map_err(|_| Refusal::conflict("Codex's sign-in did not end in a minute."))?
        .map_err(|e| Refusal::conflict(format!("Codex's sign-in failed: {e}.")))?;
    if !output.status.success() {
        let said = String::from_utf8_lossy(&output.stderr);
        return Err(Refusal::conflict(format!(
            "Codex refused the key: {}",
            said.trim()
        )));
    }
    Ok(())
}

/// The module's own process of a Harness: no session, only asked.
struct Asker {
    process: Process,
    activity: Activity,
}

impl Host for Asker {
    async fn start(
        environment: Arc<dyn Environment>,
        harness: &Harness,
    ) -> Result<Arc<Self>, Failed> {
        let shows = acp::ClientCapabilities::new();
        let (process, _) =
            Process::start(environment, harness, Client.builder(), shows, || {}).await?;
        let activity = Activity::default();
        Ok(Arc::new(Asker { process, activity }))
    }

    fn alive(&self) -> bool {
        self.process.alive()
    }

    fn idle_since(&self) -> Option<Instant> {
        self.activity.idle_since()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use keyring_core::CredentialStore;

    /// The listeners of a sign-in hear the kind its fact is written as.
    #[test]
    fn the_listeners_hear_the_kind_account_changed_is_written_as() {
        let written = serde_json::to_value(Fact::AccountChanged(None)).unwrap();
        assert_eq!(written["kind"], ACCOUNT_CHANGED);
    }

    #[test]
    fn an_api_key_account_signs_in_to_console_or_with_its_key_alone() {
        let root = tempfile::tempdir().unwrap();
        let file = root.path().join("harnesses.toml");
        let text = concat!(
            "[omarchy]\nenabled = false\n",
            "[[harness]]\nid = \"claude\"\n[[harness]]\nid = \"codex\"\n",
            "[[harness]]\nid = \"ca\"\nof = \"claude\"\nkind = \"api\"\n",
            "[[harness]]\nid = \"xa\"\nof = \"codex\"\nkind = \"api\"\n",
        );
        std::fs::write(&file, text).unwrap();
        let list = Harnesses::load(&file).unwrap();
        let ways = |id: &str| {
            let harness = list.find(id).unwrap();
            [
                "claude-ai-login",
                "console-login",
                "chat-gpt",
                "device-code",
            ]
            .into_iter()
            .filter(|way| fits(&harness, way))
            .collect::<Vec<_>>()
        };
        assert_eq!(ways("ca"), ["console-login"]);
        assert_eq!(ways("xa"), Vec::<&str>::new());
        assert_eq!(
            ways("claude").len(),
            4,
            "a subscription's are all its Harness's"
        );
    }

    #[test]
    fn claude_codes_own_sign_in_fills_in_the_kept_address_and_no_other_way_does() {
        let mut claude = crate::list::known()
            .into_iter()
            .find(|h| h.id == "claude")
            .unwrap();
        let way = |id: &str| crate::model::SignInWay {
            id: id.into(),
            name: id.into(),
            description: None,
            terminal: Some(banda_kernel::Program::terminal(
                "claude",
                vec!["auth".into(), "login".into()],
            )),
            elsewhere: false,
        };
        let args = |harness: &Harness, id: &str| addressed(harness, way(id)).terminal.unwrap().args;
        assert_eq!(args(&claude, "claude-ai-login"), ["auth", "login"]);
        claude.login = Some(super::Login {
            id: "acc-1".into(),
            email: Some("p@example.com".into()),
        });
        assert_eq!(
            args(&claude, "claude-ai-login"),
            ["auth", "login", "--email", "p@example.com"]
        );
        assert_eq!(args(&claude, "console-login"), ["auth", "login"]);
    }

    #[test]
    fn another_computer_signs_codex_in_with_its_cli_s_device_code() {
        let root = tempfile::tempdir().unwrap();
        let file = root.path().join("harnesses.toml");
        let text = concat!(
            "[omarchy]\nenabled = false\n",
            "[[harness]]\nid = \"claude\"\n[[harness]]\nid = \"codex\"\n",
            "[[harness]]\nid = \"xa\"\nof = \"codex\"\nkind = \"api\"\n",
        );
        std::fs::write(&file, text).unwrap();
        let list = Harnesses::load(&file).unwrap();
        let way = device_code(&list.find("codex").unwrap(), "/bin/codex").unwrap();
        let program = way.terminal.unwrap();
        assert_eq!(way.id, DEVICE_CODE);
        assert_eq!(program.program, "/bin/codex");
        assert_eq!(program.args.join(" "), "login --device-auth");
        // Claude Code's own ways work from another computer already; a
        // key is no subscription.
        assert!(device_code(&list.find("claude").unwrap(), "/bin/claude").is_none());
        assert!(device_code(&list.find("xa").unwrap(), "/bin/codex").is_none());
    }

    /// Codex reads a key only from its input, on pipes: the Person's
    /// act's, which the environment starts so.
    #[cfg(unix)]
    #[tokio::test]
    async fn a_key_goes_to_its_sign_in_on_its_input() {
        let check = r#"read key; [ "$key" = sk-1 ] || { echo "got $key" >&2; exit 1; }"#;
        let login = banda_kernel::Program::act("sh", vec!["-c".into(), check.into()]);
        let local = banda_environments::Local;
        login_with_key(&local, &login, "sk-1").await.unwrap();
        let refused = login_with_key(&local, &login, "sk-2").await.unwrap_err();
        assert!(refused.message.contains("got sk-2"), "{}", refused.message);
    }
    /// A store that keeps nothing.
    struct Refuses;
    impl AccountStore for Refuses {
        fn set(&self, _: AccountFile, _: &str, _: &str) -> Result<(), String> {
            Err("no".into())
        }
    }

    #[tokio::test]
    async fn a_gateway_that_cannot_be_saved_leaves_no_folder_and_no_key() {
        let root = tempfile::tempdir().unwrap();
        let keyring = keyring_core::mock::Store::new().unwrap();
        let secrets =
            Secrets::with_keyring("banda-test", root.path().join("secrets"), Some(keyring));
        let owned = root.path().join("accounts");
        let accounts = Accounts::new(Harnesses::known()).with_store(
            owned.clone(),
            Arc::new(Refuses),
            secrets.clone(),
        );
        let refused = accounts.add_gateway(gateway(Some("or"), "sk-test")).await;
        assert!(refused.is_err());
        assert!(!owned.join("or").exists(), "no folder is left behind");
        assert!(secrets.get("or").await.is_err(), "no key is left behind");
    }

    /// One refused as the keyring does not answer leaves no key either,
    /// once it does (#3789).
    #[tokio::test]
    async fn a_gateway_whose_keyring_does_not_answer_leaves_no_key() {
        let root = tempfile::tempdir().unwrap();
        let keyring = secrets::tests::Prompts::new();
        let (accounts, secrets) = saving_in(root.path(), Some(keyring.clone()));
        let unlock = keyring.lock("or");
        secrets::tests::refused(accounts.add_gateway(gateway(Some("or"), "sk-test"))).await;
        drop(unlock);
        assert!(secrets.get("or").await.is_err(), "no key is left behind");
        accounts
            .add_gateway(gateway(Some("or"), "sk-new"))
            .await
            .unwrap();
        assert_eq!(secrets.get("or").await.unwrap(), "sk-new");
    }

    /// A gateway whose keyring is not read is not said to be signed out
    /// (#3817).
    #[tokio::test]
    async fn a_gateway_whose_key_is_not_read_says_why() {
        let root = tempfile::tempdir().unwrap();
        let keyring = secrets::tests::Prompts::new();
        let add = saving_in(root.path(), Some(keyring.clone())).0;
        (add.add_gateway(gateway(Some("or"), "sk-test")).await).unwrap();
        // As the engine starts again.
        let accounts = saving_in(root.path(), Some(keyring.clone())).0;
        let harness = accounts.gateway("or").unwrap();
        keyring.dismiss("or");
        let refused = accounts.gateway_signed_in(&harness).await.unwrap_err();
        assert!(refused.message.contains("could not be read"));
    }

    /// A gateway to add, named `Z.ai`.
    fn gateway(id: Option<&str>, key: &str) -> AddGateway {
        AddGateway {
            harness: "claude".into(),
            id: id.map(Into::into),
            name: Some("Z.ai".into()),
            colour: None,
            icon: None,
            url: "https://api.z.ai".into(),
            key: key.into(),
        }
    }

    /// Accounts kept in `root`, and their keys, in files there.
    fn saving(root: &Path) -> (Accounts, Secrets) {
        saving_in(root, None)
    }

    /// As [`saving`], the keys in `keyring` where there is one.
    fn saving_in(root: &Path, keyring: Option<Arc<CredentialStore>>) -> (Accounts, Secrets) {
        let secrets = Secrets::with_keyring("banda-test", root.join("secrets"), keyring);
        let list = Harnesses::load(&root.join("harnesses.toml")).unwrap();
        let store = Arc::new(profiles::tests::Store(root.into()));
        let accounts =
            Accounts::new(list).with_store(root.join("accounts"), store, secrets.clone());
        (accounts, secrets)
    }

    /// A mark an engine left forgets no key of an Account in use, nor any
    /// while which are in use is not known (#3817).
    #[tokio::test]
    async fn a_key_marked_to_forget_goes_only_where_no_account_is_in_use() {
        let root = tempfile::tempdir().unwrap();
        let (accounts, secrets) = saving(root.path());
        let add = accounts.add_gateway(gateway(Some("or"), "sk-test"));
        add.await.unwrap();
        let mark = root.path().join("keys-to-forget/or");
        assert!(!mark.exists(), "its entry stands");
        std::fs::write(&mark, "").unwrap();
        let file = root.path().join("harnesses.toml");
        let whole = std::fs::read_to_string(&file).unwrap();
        // Emptied, it is being saved.
        for unread in ["harness = 1", ""] {
            std::fs::write(&file, unread).unwrap();
            accounts.settle_keys_left();
            assert!(mark.exists(), "which are in use is not known");
        }
        std::fs::write(&file, whole).unwrap();
        accounts.settle_keys_left();
        assert!(!mark.exists());
        assert_eq!(secrets.get("or").await.unwrap(), "sk-test");
    }

    /// A removed gateway's key goes, one turned off too, and one a keyring
    /// refused to give up stays marked; a refused removal's key stays
    /// (#3817).
    #[tokio::test]
    async fn a_removed_gateways_key_goes_with_it() {
        let root = tempfile::tempdir().unwrap();
        let keyring = secrets::tests::Prompts::new();
        let (accounts, secrets) = saving_in(root.path(), Some(keyring.clone()));
        let person = Participant::Person(banda_kernel::PersonId::new());
        let mark = root.path().join("keys-to-forget/or");
        let add = accounts.add_gateway(gateway(Some("or"), "sk-test"));
        add.await.unwrap();

        assert!(accounts.remove("or", Some("gone"), person).is_err());
        assert!(!mark.exists());
        assert_eq!(secrets.get("or").await.unwrap(), "sk-test");

        let file = root.path().join("harnesses.toml");
        let on = std::fs::read_to_string(&file).unwrap();
        let off = on.replace("id = \"or\"", "id = \"or\"\nenabled = false");
        assert_ne!(on, off);
        std::fs::write(&file, off).unwrap();
        keyring.dismiss("or");
        accounts.remove("or", None, person).unwrap();
        // Asked in its turn, after the refused one.
        assert_eq!(secrets.get("or").await.unwrap(), "sk-test");
        assert!(mark.exists(), "the next start forgets it");
        accounts.settle_keys_left();
        assert!(secrets.get("or").await.is_err());
        assert!(!mark.exists());
    }

    /// The next account offered is one that can be added, also after one
    /// was removed, whose ID its old Tasks keep (#3139).
    #[test]
    fn the_account_offered_after_one_was_removed_can_be_added() {
        let root = tempfile::tempdir().unwrap();
        let accounts = saving(root.path()).0;
        let next = || {
            let list = accounts.list(0);
            let of = list.harnesses.into_iter().find(|one| one.id == "claude");
            of.unwrap().next.id
        };
        let add = |id: String| accounts.connect(profiles::tests::add(&id, None));
        assert_eq!(add(next()).unwrap().id, "claude-2");
        let person = Participant::Person(banda_kernel::PersonId::new());
        let profiles = accounts.owning().unwrap();
        profiles.remove("claude-2", None, person).unwrap();
        assert_eq!(add(next()).unwrap().id, "claude-3");
        // One whose folder is left with no entry is stepped over (#3789).
        std::fs::create_dir(root.path().join("accounts/claude-4")).unwrap();
        assert_eq!(add(next()).unwrap().id, "claude-5");
    }

    /// No Account takes a Harness's own ID, though `harnesses.toml` lists
    /// no entry of it: a Codex added later would find it there (#3789).
    #[tokio::test]
    async fn a_gateway_never_takes_a_harnesss_own_id() {
        let root = tempfile::tempdir().unwrap();
        std::fs::write(
            root.path().join("harnesses.toml"),
            "[omarchy]\nenabled = false\n[[harness]]\nid = \"claude\"\n",
        )
        .unwrap();
        let (accounts, secrets) = saving(root.path());
        let refused = accounts.add_gateway(gateway(Some("codex"), "key")).await;
        assert!(refused.err().unwrap().message.contains("a Harness's own"));
        assert!(!secrets.has("codex").await.unwrap());
        let mut named = gateway(None, "key");
        named.name = Some("Codex".into());
        let added = accounts.add_gateway(named).await.unwrap();
        assert_eq!(added.account.id, "codex-2");
    }

    /// While `harnesses.toml` does not read, nothing is added to it: it
    /// would not show, and each try would add one more (#3789).
    #[tokio::test]
    async fn nothing_is_added_while_the_list_does_not_read() {
        let root = tempfile::tempdir().unwrap();
        let (accounts, secrets) = saving(root.path());
        std::fs::write(root.path().join("harnesses.toml"), "[[harness").unwrap();
        let refused = [
            accounts.add_gateway(gateway(None, "key")).await.err(),
            accounts.connect(profiles::tests::add("work", None)).err(),
        ];
        for refused in refused {
            let refused = refused.unwrap().message;
            assert!(refused.starts_with("Correct harnesses.toml"), "{refused}");
        }
        assert!(!secrets.has("z-ai").await.unwrap());
        assert!(!root.path().join("accounts").exists());
    }

    /// A gateway kept but not read back, as `harnesses.toml` is changed by
    /// hand at that moment, keeps its key (#3789).
    #[tokio::test]
    async fn a_gateway_kept_but_not_read_back_keeps_its_key() {
        /// Keeps nothing, and says it did.
        struct Says;
        impl AccountStore for Says {
            fn set(&self, _: AccountFile, _: &str, _: &str) -> Result<(), String> {
                Ok(())
            }
        }
        let root = tempfile::tempdir().unwrap();
        let secrets = Secrets::with_keyring("banda-test", root.path().join("secrets"), None);
        let accounts = Accounts::new(Harnesses::known()).with_store(
            root.path().join("accounts"),
            Arc::new(Says),
            secrets.clone(),
        );
        let refused = accounts.add_gateway(gateway(Some("or"), "key")).await;
        let refused = refused.err().unwrap().message;
        assert!(refused.contains("saved but could not be read"), "{refused}");
        // Asked again, it is refused before the key it has is touched.
        let again = accounts.add_gateway(gateway(Some("or"), "other")).await;
        assert!(again.err().unwrap().message.contains("is there already"));
        assert_eq!(secrets.get("or").await.unwrap(), "key");
    }

    /// A key is kept by its Account's ID, a file's name where there is no
    /// keyring: an ID that is none touches no file.
    #[tokio::test]
    async fn a_gateway_whose_id_is_a_path_is_refused_before_its_key_is_kept() {
        let root = tempfile::tempdir().unwrap();
        let (accounts, _) = saving(root.path());
        let there = root.path().join("there");
        std::fs::write(&there, "mine").unwrap();
        for id in ["../there", there.to_str().unwrap()] {
            let refused = accounts.add_gateway(gateway(Some(id), "key")).await;
            assert!(refused.err().unwrap().message.contains("An Account ID is"));
            assert_eq!(std::fs::read_to_string(&there).unwrap(), "mine");
        }
    }

    /// Two windows add a gateway of one name at once: each gets an ID of
    /// its own and keeps its own key (#3138).
    #[tokio::test]
    async fn two_gateways_of_one_name_added_at_once_keep_their_keys() {
        let root = tempfile::tempdir().unwrap();
        let (accounts, secrets) = saving(root.path());
        let add = |key: &str| accounts.add_gateway(gateway(None, key));
        let (one, two) = tokio::join!(add("key-1"), add("key-2"));
        let (one, two) = (one.unwrap().account.id, two.unwrap().account.id);
        assert_eq!((&*one, &*two), ("z-ai", "z-ai-2"));
        assert_eq!(secrets.get(&one).await.unwrap(), "key-1");
        assert_eq!(secrets.get(&two).await.unwrap(), "key-2");
    }

    #[test]
    fn missing_persistence_is_a_refusal_not_a_partial_connection() {
        let accounts = Accounts::new(Harnesses::known());
        assert!(accounts.profiles().is_err());
        assert!(
            accounts
                .connect(ConnectAccount {
                    harness: "claude".into(),
                    id: "work".into(),
                    name: None,
                    colour: None,
                    icon: None,
                    kind: None,
                    folder: None,
                    login: None,
                    person: None,
                })
                .is_err()
        );
    }
}
