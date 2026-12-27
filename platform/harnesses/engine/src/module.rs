//! The module `harnesses` (ADR 0040, decisions 1 and 2): the Harnesses
//! this computer can start, and who is signed in to each. It is the
//! machine's, so its methods name no Project, and a Person signs in before
//! there is one.
//!
//! It asks through a Harness process of its own, with no session, in a
//! pool keyed by the machine's ID, let go after five minutes with nothing
//! asked. A sign-in or sign-out writes `account_changed`, whose subject is
//! the Harness's ID: every holder of that Harness's process lets go of it,
//! this module first, and the command answers once every reaction has
//! handled it.
//!
//! It reads how much of each account's limits is spent, too (ADR 0043):
//! [`crate::limits`].

use crate::accounts::gone::{self, GONE_MEMBERS};
use crate::accounts::secrets::{Kept, Secrets};
use crate::accounts::{
    AccountKey, AccountList, AccountProfile, AccountSignIn, AccountStatus, AccountStore, Accounted,
    Accounts, AccountsRefused, AddGateway, ConnectAccount, Ending, GatewayAdded, LoginAccount,
    LoginId, LoginInput, LoginStatus, RemoveAccount, SetModels, SetStart, StartsOnAsk, StartsOnNow,
    UpdateAccount,
};
use crate::github::{self, GithubToken};
use crate::limits::Reader;
use crate::model::{HarnessView, Limits, LimitsLook};
use crate::setup::Setup;
use crate::usage::{By, UsageNow};
use crate::{FILE, Harnesses, Warned};
use banda_kernel::{
    Call, Effect, Error, Kind, Module, ModuleProject, Nothing, OnRestart, Outcome, PersonId,
    Refusal, Retry, Right, Scope, Settled, Stream, Tool, Tx,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::sync::Arc;
use ts_rs::TS;

/// The module's settings files in `~/.config/banda` (ADR 0016).
pub const SETTINGS: [banda_look::SettingsFile; 1] = [FILE];

pub struct HarnessesModule {
    harnesses: Harnesses,
    accounts: Arc<Accounts>,
    setups: crate::setup::Setups,
    limits: Reader,
    usage: crate::usage::Reader,
}

/// The Person who calls, whose own GitHub token it is: refused for an
/// Agent, as it is their Person's to keep (ADR 0179, decision 21), and for
/// a machine.
fn keeper(call: &Call) -> Result<PersonId, Refusal> {
    call.person()
        .ok_or_else(|| Refusal::forbidden("Only a Person keeps their own GitHub token."))
}

impl HarnessesModule {
    pub fn new(harnesses: Harnesses) -> Self {
        let accounts = Accounts::new(harnesses.clone());
        Self {
            limits: Reader::new(harnesses.clone(), accounts.answered.clone()),
            usage: crate::usage::Reader::new(harnesses.clone()),
            accounts: Arc::new(accounts),
            setups: Default::default(),
            harnesses,
        }
    }

    /// Makes accounts' folders in `owned`, keeps them with `store`, and
    /// gateways' keys in `secrets` (ADR 0078, decision 1).
    pub fn with_accounts(
        mut self,
        owned: std::path::PathBuf,
        store: Arc<dyn AccountStore>,
        secrets: Secrets,
    ) -> Self {
        let accounts = Arc::into_inner(self.accounts).expect("the module is being built");
        self.accounts = Arc::new(accounts.with_store(owned, store, secrets));
        self
    }

    /// Says this machine's logins in `network`'s log and answers the other
    /// machines' (ADR 0174).
    pub fn with_network(mut self, network: banda_network::Paired) -> Self {
        let accounts = Arc::into_inner(self.accounts).expect("the module is being built");
        self.accounts = Arc::new(accounts.with_network(network));
        self
    }

    /// Adopts Omarchy's Accounts used in place once, as `marker` says,
    /// then only offers them ([`Accounts::adopt_omarchy`]).
    pub fn adopting_omarchy(self, marker: &std::path::Path) -> Self {
        self.accounts.adopt_omarchy(marker);
        self
    }

    /// Installs `harness` with `line`, a stand-in of its vendor's
    /// installer: only a test does. As `git` it is Git's installer, and as
    /// `git-at` the file Git is looked for at.
    pub fn installing_with(self, harness: &str, line: &str) -> Self {
        self.setups.installing_with(harness, line);
        self
    }

    /// Asks for Claude Code's limits at `url`, a stand-in of Anthropic's,
    /// which gets the token: only a test does.
    pub fn anthropic_at(self, url: &str) -> Self {
        Self {
            limits: self.limits.anthropic_at(url),
            ..self
        }
    }
}

banda_kernel::facts! {
    /// What the harnesses module writes: each about a Harness by its ID,
    /// but `list_changed` and `usage_changed`, which are the machine's.
    pub enum Fact in "harnesses/", version 1 {
        /// A sign-in or a sign-out: every process of the Harness goes.
        /// An account removed says which one the Harness went to.
        #[serde(rename = "account_changed")]
        AccountChanged(Option<Removed>),
        /// The list reads otherwise, with no subject: a window reads it
        /// again. A rename is one, and ends no Turn, as an
        /// `account_changed` would (ADR 0108, decision 4).
        #[serde(rename = "list_changed")]
        ListChanged,
        /// A read of the Harness's limits was kept.
        #[serde(rename = "limits_changed")]
        LimitsChanged,
        /// A window of the Harness's account stands at `[limits] warn` or
        /// over it.
        #[serde(rename = "limits.warned")]
        LimitsWarned(Warned),
        /// What the Harnesses' journals say they used changed.
        #[serde(rename = "usage_changed")]
        UsageChanged,
    }
}

/// What `account_changed` says of an account removed: the one its Harness
/// goes on with.
#[derive(Serialize, Deserialize, TS)]
#[ts(export_to = "harnesses/")]
pub struct Removed {
    /// Always true: it tells this payload from a sign-in's, which is none.
    #[ts(type = "true")]
    pub removed: bool,
    /// The account the Harness goes on with.
    pub to: String,
}

banda_kernel::methods! {
    HarnessesModule(Call) as "HarnessesMethods" in "harnesses/" facts Fact {
        /// The Harnesses this computer can start.
        call list(Nothing) -> Vec<HarnessView>, Read, tool "accounts", seldom;
        /// The machine's Accounts in one answer (ADR 0108, decision 4):
        /// each entry, the Harnesses they are accounts of with what a new
        /// one is called, and the default and the fallback a new Thread
        /// starts on. Read it again on a `list_changed` after its `at`.
        /// Any Agent's pass answers here, as `banda account list` is
        /// theirs too (ADR 0104, decision 4).
        call accounts(Nothing) -> AccountList, Read, pass;
        /// Who each Account is signed in as and when its sign-in ends, read
        /// from its Harness's own files: no Harness starts, no network is
        /// asked and no credential is returned.
        // ADR 0158. A viewer is told no address (#3418).
        call sign_ins(Nothing) -> Vec<AccountSignIn>, Read, tool "account_sign_ins", seldom;
        /// Where a new Task starts now: the default, or the fallback while
        /// the default is out of its limits or signed out and the fallback
        /// is signed in with room (ADR 0167, decision 5). Its caller's:
        /// for a member, or their Agent, their own account that is on
        /// comes first (ADR 0179, decision 18). Read it again on
        /// `list_changed`, `limits_changed` or `account_changed`, as what
        /// its accounts offer or `agents.toml` changes, and as a minute
        /// passes.
        call starts_on(StartsOnAsk) -> StartsOnNow, Read, pass;
        /// Keeps the login an Account's folder holds now as the one it was
        /// signed in as, after another login was said there. An Agent
        /// keeps it when its Person says so: what it kept is said in the
        /// answer, and another sign-in changes it. An admin's for any
        /// Account; a member's for the one kept for them.
        // ADR 0158, decision 1; ADR 0179, decisions 18 and 21.
        command keep_login(OneHarness) -> AccountSignIn, Write, tool "account_keep_login", seldom;
        /// The Accounts whose sign-in ends within five days, or within a
        /// day, that the Person was not yet told of; kept as told, so the
        /// next asking gives each once (ADR 0158, decision 3). The window
        /// asks, and tells. The Person's alone: no pass answers.
        command word_ahead(Nothing) -> Vec<Ending>, Write;
        /// Profile folders on this machine. A discovered folder is not proof
        /// of sign-in; no credentials are returned.
        // ADR 0104. `Write`: the folders are for who works here.
        call account_profiles(Nothing) -> Vec<AccountProfile>, Write, read, tool "account_profiles", seldom;
        /// Connects a profile or creates an empty Account folder, without
        /// changing what the registered Harness runs. An admin's is the
        /// machine's; a member's is kept for them, in a folder Banda makes,
        /// and runs their Tasks alone.
        // ADR 0104; ADR 0179, decision 18.
        command connect_account(ConnectAccount) -> HarnessView, Write, tool "connect_account", seldom;
        /// Changes an entry's name, emblem, or whether it is offered; what
        /// it runs stays the Person's (ADR 0108, decision 1). The machine's
        /// settings: an owner's or an admin's, and their Agent's by its pass,
        /// as `banda account` is theirs too (ADR 0104, decision 4); a
        /// member's for the one kept for them.
        command update_account(UpdateAccount) -> HarnessView, Write, pass;
        /// Chooses the account a new Thread starts on, or the one it starts
        /// on while that one is out of its limits (ADR 0108, decision 1).
        /// The machine's settings: an owner's or an admin's, and their
        /// Agent's by its pass (ADR 0104, decision 4).
        command set_start(SetStart) -> (), Administer, pass;
        /// Sets the models in a Harness's menu, the stars of "All models"
        /// (ADR 0114, decision 7). The machine's settings: an owner's or an
        /// admin's, and no pass answers.
        command set_models(SetModels) -> (), Administer;
        /// A Harness as it says: its program, who is signed in, how to sign
        /// in, at the machine's log's position it is current at. An
        /// admin's for any Account; a member's for the one kept for them,
        /// with no ways: `account_status` names those.
        // ADR 0179, decision 18. It only asks the Harness who is signed in.
        call account(OneHarness) -> Accounted, Write, read;
        /// Who is signed in, as the Harness says. No sign-in program,
        /// environment or credentials are returned.
        // ADR 0104. It starts the Harness to ask it, so no viewer's.
        call account_status(OneHarness) -> AccountStatus, Write, read, tool "account_status", seldom;
        /// Starts the Harness's own sign-in, or answers the one that runs
        /// for the Account already. The Person completes its browser or
        /// terminal step; poll login_status for its output. An admin's for
        /// any Account; a member's for the one kept for them.
        // ADR 0179, decision 18: the module's `yours` asks it, as each
        // method of an Account below that a member calls for their own.
        call login_account(LoginAccount) -> LoginStatus, Write, tool "login_account", seldom;
        /// Reads a sign-in's bounded terminal output and whether it ended.
        // Its link and its code are for whoever may run it (#3418).
        call login_status(LoginId) -> LoginStatus, Write, read, tool "login_status", seldom;
        /// A sign-in's status as it changes, ending once it is done: the
        /// engine runs it to its end and finishes it, so a watcher may go
        /// (ADR 0108, decision 5). For whoever may run it: the machine's
        /// admin, and their Agent as `banda account login` is theirs too,
        /// and a member for the Account kept for them.
        stream login_watch(LoginId) -> LoginStatus, Write, read, pass;
        /// Sends input to the running sign-in terminal, not to a shell.
        call login_input(LoginInput) -> (), Write, tool "login_input", seldom;
        /// Stops a running sign-in; the engine reads the Account again as
        /// it ends.
        call login_cancel(LoginId) -> (), Write, tool "login_cancel", seldom;
        /// Removes an Account from choices and moves its Tasks to the
        /// default after their current Turn. Keeps profiles and history;
        /// refuses removing the default. An admin's for any Account; a
        /// member's for the one kept for them.
        command remove_account(RemoveAccount) -> String, Write, tool "remove_account", seldom;
        /// Lets go of an ended sign-in's report before it expires: the
        /// engine read the Account again as it ended. Ask account_status
        /// to confirm the Harness's report.
        command login_finish(LoginId) -> (), Write, tool "login_finish", seldom;
        /// How a Harness is set up, and where that stands (ADR 0140): its
        /// steps in order, Git, install, then sign in, each done, waiting,
        /// running, asking for the Person or failed. None for a Harness
        /// Banda cannot set up. What a step printed, as a sign-in's link,
        /// and the sign-in itself are the machine's admin's to read.
        // To find who is signed in starts the Harness, so no viewer's.
        call setup(OneHarness) -> Setup, Write, read;
        /// Runs what is not done of a Harness's setup, in order, with its
        /// vendor's own installer, and answers at once; setup_watch says
        /// how it goes. The sign-in waits for the Person in their browser.
        call setup_start(OneHarness) -> Setup, Administer;
        /// A Harness's setup as it changes.
        stream setup_watch(OneHarness) -> Setup, Write, read;
        /// Stops a setup that runs.
        call setup_cancel(OneHarness) -> (), Administer;
        /// Signs in with one of the Harness's ways. A way in a terminal ran
        /// there already: the Person signed in in it.
        command sign_in(SignIn) -> (), Administer;
        /// Asks the Harness to sign out.
        command sign_out(OneHarness) -> (), Write;
        /// Adds an Account that reaches its models through a gateway, its
        /// key kept in the machine's keyring, never in a file the Harness
        /// reads (ADR 0078, decision 1).
        command add_gateway(AddGateway) -> GatewayAdded, Administer;
        /// Keeps a new key for a gateway account.
        command set_key(AccountKey) -> Kept, Administer;
        /// A gateway account's key, for the machine's admin and for that
        /// account's own Harness process, as its `banda secret get` asks.
        call secret(OneHarness) -> String, Read, pass;
        /// Signs a Codex account in with an OpenAI API key, which Codex
        /// keeps.
        command api_key(AccountKey) -> (), Administer;
        /// Keeps a GitHub token of the calling Person's own, or replaces
        /// it: theirs, beside the one the machine's `gh` is signed in
        /// with, for the turns that work for them alone, in a Project said
        /// trusted. The window never reads it back. A Person's own to
        /// keep, and no Agent's.
        // ADR 0179, decisions 18 and 21.
        command github_keep(GithubToken) -> Kept, Write;
        /// Lets go of the calling Person's own GitHub token: their turns
        /// hold the machine's from the next one.
        command github_forget(Nothing) -> (), Write;
        /// Whether the calling Person keeps a GitHub token of their own.
        call github_kept(Nothing) -> bool, Read;
        /// How much of each Harness account's usage limits is spent: a
        /// window for its session and its week, each with the share spent
        /// out of 100 and when it starts again, as last read. Before a long
        /// task, look how much is left. `read` reads them anew, at most
        /// once a minute; `limits_changed` says when that read is kept.
        // A viewer is answered the last read without its address, and
        // starts none (#3418).
        call limits(AskLimits) -> LimitsNow, Read, tool "limits";
        /// Local journal token usage and USD API estimates, including
        /// sessions outside Banda. UTC daily rows for a bounded interval;
        /// unpriced requests are explicit. `read` collects new records,
        /// but for a viewer, who is answered what is kept.
        call usage(AskUsage) -> UsageNow, Read;
    }
}

#[derive(Deserialize, TS, JsonSchema)]
#[ts(export_to = "harnesses/")]
struct OneHarness {
    harness: String,
}

/// What `limits` asks.
#[derive(Deserialize, TS, JsonSchema)]
#[ts(export_to = "harnesses/")]
struct AskLimits {
    /// Read them anew, as a popover opens: within a minute of the last
    /// read, it is not read again.
    #[serde(default)]
    #[ts(as = "Option<bool>", optional)]
    read: bool,
}

/// A half-open interval of at most 90 days. Defaults to the past 24 hours.
/// With split_sessions (ADR 0213), an empty list groups by opaque session
/// key. With keys, return records of just those sessions, one row per
/// record. Omit for the ordinary daily totals. Person with Write.
#[derive(Deserialize, TS, JsonSchema)]
#[ts(export_to = "harnesses/")]
struct AskUsage {
    #[serde(default)]
    #[ts(optional, type = "number")]
    since: Option<i64>,
    #[serde(default)]
    #[ts(optional, type = "number")]
    until: Option<i64>,
    #[serde(default)]
    #[ts(as = "Option<bool>", optional)]
    read: bool,
    #[serde(default)]
    #[ts(optional)]
    split_sessions: Option<Vec<String>>,
    /// Rows by Task too, as split_sessions has them, for a Person with
    /// Write: another gets the ordinary rows.
    #[serde(default)]
    #[ts(as = "Option<bool>", optional)]
    by_task: bool,
}

/// The limits as last read, at the machine's log's position `at`: a
/// window asks again on a `limits_changed` after it.
#[derive(Serialize, Deserialize, TS)]
#[ts(export, export_to = "harnesses/")]
pub struct LimitsNow {
    #[ts(type = "number")]
    pub at: i64,
    /// Every Harness Banda reads the limits of; none while `[limits]
    /// read` is off.
    pub limits: Vec<Limits>,
    /// The share spent from which the bar's widget warns and an Arc is
    /// woken: `[limits] warn`.
    pub warn: u8,
    /// How the bar's widget shows the room left: `[limits] look`, but the
    /// gauge for a ring, which a window from before it does not know.
    #[ts(type = "\"icon\" | \"meter\" | \"number\" | \"providers\"")]
    pub look: LimitsLook,
    /// Whether the look is the ring (ADR 0223).
    #[ts(as = "Option<bool>", optional)]
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub ring: bool,
}

#[derive(Deserialize, TS, JsonSchema)]
#[ts(export_to = "harnesses/")]
struct SignIn {
    harness: String,
    way: String,
}

#[async_trait::async_trait]
impl Module for HarnessesModule {
    fn name(&self) -> &'static str {
        "harnesses"
    }

    fn manifest(&self) -> &'static str {
        include_str!("../../app.toml")
    }

    fn scope(&self) -> Scope {
        Scope::Machine
    }

    fn migrations(&self) -> &'static [&'static str] {
        &[
            crate::limits::TABLE,
            crate::usage::TABLES,
            crate::usage::REREAD_CODEX,
            crate::accounts::ahead::TABLE,
            crate::usage::HOURS,
            crate::usage::RUNS,
        ]
    }

    fn tools(&self) -> Vec<Tool> {
        Self::method_tools(self.name())
    }

    fn passes_reach(&self, method: &str) -> bool {
        Self::method_passes(method)
    }

    async fn opened(&self, project: ModuleProject) -> Result<(), Error> {
        self.accounts.settle_keys_left();
        self.accounts.follow(project.clone());
        let gone = project.hears(GONE_MEMBERS)?;
        let gone = project.listen(GONE_MEMBERS, gone).await?;
        tokio::spawn(self.accounts.clone().let_go_of_gone(gone));
        self.limits.start(project.clone()).await?;
        self.usage.start(project).await
    }

    /// Lets go of what a removed member had, an account at a time.
    async fn run(&self, project: ModuleProject, effect: Effect) -> Outcome {
        self.accounts.run_gone(&project, &effect).await
    }

    /// Each looks at what is there first, so it goes again.
    fn on_restart(&self, _: &str) -> OnRestart {
        OnRestart::Replay
    }

    fn retry(&self, kind: &str) -> Retry {
        gone::tried(kind)
    }

    fn settle(&self, _: &mut Tx<'_>, effect: &Effect, settled: &Settled) -> Result<(), Error> {
        tracing::warn!(
            account = effect.key,
            ?settled,
            "a removed member's account is not let go of whole"
        );
        Ok(())
    }

    fn right(&self, method: &str) -> Option<Right> {
        Self::method_right(method)
    }

    fn kind(&self, method: &str) -> Option<Kind> {
        Self::method_kind(method)
    }

    /// A sign-in waits for the Person, up to ten minutes.
    fn runs_on(&self, method: &str) -> bool {
        method == "sign_in"
    }

    async fn call(&self, call: Call, method: &str, params: Value) -> Result<Value, Refusal> {
        self.dispatch(call, method, params).await
    }

    async fn stream(&self, call: Call, method: &str, params: Value) -> Result<Stream, Refusal> {
        self.dispatch_stream(call, method, params).await
    }
}

/// Whether the caller of `call` only reads, and works nothing here.
async fn only_reads(call: &Call) -> bool {
    call.allowed(Right::Write).await.is_err()
}

/// `views` as one who only reads is told them: a program's arguments may
/// hold a key, so they are for one who may read the file they stand in.
fn without_arguments(views: &mut [HarnessView]) {
    for view in views {
        view.command.truncate(1);
    }
}

/// Whether `call` is the Person whose own account is `kept` for them:
/// theirs to sign in to and change, never their Agent's (ADR 0179,
/// decisions 18 and 21, as amended on 2026-12-20).
fn theirs(call: &Call, kept: Option<PersonId>) -> bool {
    kept.is_some() && call.person() == kept
}

impl HarnessesModule {
    /// Refused unless `call` may change an entry `kept` for whom it
    /// names: an admin, and their Agent where they trust its Project,
    /// any; a member the one kept for them alone
    /// ([`theirs`]). Asked before the entry is: one
    /// refused learns nothing of it.
    async fn yours(
        &self,
        call: &Call,
        kept: impl FnOnce() -> Option<PersonId>,
    ) -> Result<(), Refusal> {
        let Err(refused) = call.allowed(Right::Administer).await else {
            return Ok(());
        };
        match theirs(call, kept()) {
            true => Ok(()),
            false => Err(refused),
        }
    }

    /// The Person entry `harness` is kept for; none for the machine's.
    fn kept(&self, harness: &str) -> Option<PersonId> {
        self.harnesses.find(harness)?.person
    }

    /// [`Self::yours`] of the entry the sign-in `login` signs in to.
    async fn signing_yours(&self, call: &Call, login: &str) -> Result<(), Refusal> {
        self.yours(call, || self.accounts.signing_for(login)).await
    }

    async fn list(&self, call: Call, _: Nothing) -> Result<Vec<HarnessView>, Refusal> {
        let mut views = self.harnesses.views();
        if only_reads(&call).await {
            without_arguments(&mut views);
        }
        Ok(views)
    }

    async fn accounts(&self, call: Call, _: Nothing) -> Result<AccountList, Refusal> {
        // Where the log is first: a change after it is told after it.
        let at = call.project().at().await?;
        let mut list = self.accounts.list(at);
        let reads = only_reads(&call).await;
        if let Err(no) = call.allowed(Right::Administer).await {
            let not_theirs = (list.accounts.iter())
                .filter(|one| reads || !theirs(&call, one.person))
                .map(|one| one.id.clone());
            list.refused = Some(AccountsRefused {
                accounts: not_theirs.collect(),
                adds: !reads && call.person().is_some(),
                why: no.message,
            });
            // Built-ins, and the logins of other machines and Omarchy's,
            // are an admin's to add.
            (list.available, list.elsewhere, list.omarchy) = Default::default();
        }
        if reads {
            without_arguments(&mut list.accounts);
            list.setup_notes.clear();
            list.machines.clear();
        }
        Ok(list)
    }

    async fn starts_on(&self, call: Call, asked: StartsOnAsk) -> Result<StartsOnNow, Refusal> {
        let project = call.project();
        let at = project.at().await?;
        let (limits, _) = self.limits.now(project, false).await?;
        let person = call.own(Right::Read).await.ok();
        // One who only reads the machine starts no read of an Account.
        let asks = !only_reads(&call).await;
        let starts = (self.accounts).starts_on(project, at, &asked, &limits, person, asks);
        Ok(starts.await)
    }

    async fn sign_ins(&self, call: Call, _: Nothing) -> Result<Vec<AccountSignIn>, Refusal> {
        let mut sign_ins = self.accounts.sign_ins().await;
        if only_reads(&call).await {
            for one in &mut sign_ins {
                for login in one.login.iter_mut().chain(one.was.iter_mut()) {
                    login.email = None;
                }
            }
        }
        Ok(sign_ins)
    }

    async fn keep_login(&self, call: Call, one: OneHarness) -> Result<AccountSignIn, Refusal> {
        self.yours(&call, || self.kept(&one.harness)).await?;
        self.accounts.keep_login(&one.harness).await
    }

    async fn account_profiles(&self, _: Call, _: Nothing) -> Result<Vec<AccountProfile>, Refusal> {
        self.accounts.profiles()
    }
    async fn connect_account(
        &self,
        call: Call,
        mut account: ConnectAccount,
    ) -> Result<HarnessView, Refusal> {
        // One who is no admin connects an Account of their own, and only
        // a Person does: an Agent's pass still asks the admin's right.
        if let Err(refused) = call.allowed(Right::Administer).await {
            account.person = Some(call.person().ok_or(refused)?);
            if account.folder.is_some() || account.login.is_some() {
                return Err(Refusal::forbidden(
                    "Your own Account starts in a folder Banda makes: a folder already on this machine is its admin's to connect.",
                ));
            }
        }
        self.accounts.connect(account)
    }
    async fn update_account(
        &self,
        call: Call,
        change: UpdateAccount,
    ) -> Result<HarnessView, Refusal> {
        self.yours(&call, || self.kept(&change.harness)).await?;
        self.accounts.update_account(change)
    }

    async fn set_start(&self, _: Call, start: SetStart) -> Result<(), Refusal> {
        self.accounts.set_start(start)
    }

    async fn word_ahead(&self, call: Call, _: Nothing) -> Result<Vec<Ending>, Refusal> {
        let since = std::time::UNIX_EPOCH.elapsed().unwrap_or_default();
        let now = since.as_millis() as i64;
        let due = self.accounts.ending(now).await;
        call.command(move |tx| Ok(crate::accounts::ahead::told(tx.sql(), due, now)?))
            .await
    }

    async fn set_models(&self, _: Call, set: SetModels) -> Result<(), Refusal> {
        self.accounts.set_models(set)
    }

    async fn remove_account(&self, call: Call, args: RemoveAccount) -> Result<String, Refusal> {
        self.yours(&call, || self.kept(&args.harness)).await?;
        self.accounts.remove_account(call, args).await
    }

    async fn account(
        &self,
        call: Call,
        OneHarness { harness }: OneHarness,
    ) -> Result<Accounted, Refusal> {
        self.yours(&call, || self.kept(&harness)).await?;
        // A way's program holds the values of its entry's environment, and
        // a member's entry has the machine's: they are for one who may
        // read the file they stand in. A member signs in by the ways
        // `account_status` names.
        let admin = call.allowed(Right::Administer).await.is_ok();
        let mut read = self.accounts.account(call, harness).await?;
        if !admin {
            read.account.ways.clear();
        }
        Ok(read)
    }
    async fn account_status(
        &self,
        call: Call,
        OneHarness { harness }: OneHarness,
    ) -> Result<AccountStatus, Refusal> {
        // A running sign-in is its admin's to take up, or the Person's it
        // is kept for, and no Agent's here.
        let runs = call.reaches_whole() || theirs(&call, self.kept(&harness));
        self.accounts.status(call, harness, runs).await
    }
    async fn login_account(&self, call: Call, args: LoginAccount) -> Result<LoginStatus, Refusal> {
        self.yours(&call, || self.kept(&args.harness)).await?;
        self.accounts.login_account(call, args).await
    }
    async fn login_status(&self, call: Call, args: LoginId) -> Result<LoginStatus, Refusal> {
        self.signing_yours(&call, &args.login).await?;
        self.accounts.login_status(args)
    }
    async fn login_input(&self, call: Call, args: LoginInput) -> Result<(), Refusal> {
        self.signing_yours(&call, &args.login).await?;
        self.accounts.login_input(args).await
    }
    async fn login_cancel(&self, call: Call, args: LoginId) -> Result<(), Refusal> {
        self.signing_yours(&call, &args.login).await?;
        self.accounts.login_cancel(args)
    }
    async fn login_finish(&self, call: Call, args: LoginId) -> Result<(), Refusal> {
        self.signing_yours(&call, &args.login).await?;
        self.accounts.login_finish(args)
    }
    async fn login_watch(&self, call: Call, args: LoginId) -> Result<Stream, Refusal> {
        self.signing_yours(&call, &args.login).await?;
        self.accounts.login_watch(args)
    }
    async fn limits(
        &self,
        call: Call,
        AskLimits { read }: AskLimits,
    ) -> Result<LimitsNow, Refusal> {
        let project = call.project();
        // Read before the limits are: a read kept after it is a later event.
        let at = project.at().await?;
        let reads_only = only_reads(&call).await;
        let (mut limits, settings) = self.limits.now(project, read && !reads_only).await?;
        if reads_only {
            for one in &mut limits {
                one.email = None;
                one.subscription = None;
            }
        }
        let ring = settings.look == LimitsLook::Ring;
        Ok(LimitsNow {
            at,
            limits,
            warn: settings.warn,
            look: if ring {
                LimitsLook::Icon
            } else {
                settings.look
            },
            ring,
        })
    }

    async fn usage(&self, call: Call, args: AskUsage) -> Result<UsageNow, Refusal> {
        const DAY: i64 = 86_400_000;
        let now = banda_kernel::now_ms();
        let until = args.until.unwrap_or(now);
        let since = args.since.unwrap_or(until.saturating_sub(DAY));
        if since < now - crate::usage::KEEP
            || until > now
            || since >= until
            || until.saturating_sub(since) > 90 * DAY
        {
            return Err(Refusal::invalid(
                "Usage needs an interval of at most 90 days within the last 92 days.",
            ));
        }
        let reads_only = only_reads(&call).await;
        let by = match args.split_sessions {
            Some(keys) => By::Session(keys),
            None if args.by_task && call.person().is_some() && !reads_only => By::Task,
            None => By::Nothing,
        };
        if let By::Session(keys) = &by {
            if call.person().is_none() {
                return Err(Refusal::forbidden(
                    "Only a Person can ask for Usage by session.",
                ));
            }
            call.allowed(Right::Write).await?;
            if !keys.iter().all(|key| crate::usage::session_key(key)) {
                return Err(Refusal::invalid("Use the session keys from Usage."));
            }
        }
        let read = args.read && !reads_only;
        self.usage
            .now(call.project(), since, until, by, read)
            .await
            .map_err(Into::into)
    }

    async fn setup(
        &self,
        call: Call,
        OneHarness { harness }: OneHarness,
    ) -> Result<Setup, Refusal> {
        let (accounts, list) = (&self.accounts, &self.harnesses);
        let setup = (self.setups.now(accounts, list, call.project(), &harness)).await?;
        Ok(setup.told_to(&call))
    }
    async fn setup_start(
        &self,
        call: Call,
        OneHarness { harness }: OneHarness,
    ) -> Result<Setup, Refusal> {
        self.setups
            .start(self.accounts.clone(), &self.harnesses, &call, &harness)
            .await
    }
    async fn setup_watch(
        &self,
        call: Call,
        OneHarness { harness }: OneHarness,
    ) -> Result<Stream, Refusal> {
        self.setups
            .watch(self.accounts.clone(), &self.harnesses, call, &harness)
    }
    async fn setup_cancel(
        &self,
        _: Call,
        OneHarness { harness }: OneHarness,
    ) -> Result<(), Refusal> {
        self.setups.cancel(&harness);
        Ok(())
    }
    async fn sign_in(&self, call: Call, SignIn { harness, way }: SignIn) -> Result<(), Refusal> {
        self.accounts.sign_in(call, harness, way).await
    }
    async fn sign_out(
        &self,
        call: Call,
        OneHarness { harness }: OneHarness,
    ) -> Result<(), Refusal> {
        self.yours(&call, || self.kept(&harness)).await?;
        self.accounts.sign_out(call, harness).await
    }
    async fn add_gateway(&self, _: Call, args: AddGateway) -> Result<GatewayAdded, Refusal> {
        self.accounts.add_gateway(args).await
    }
    async fn github_keep(&self, call: Call, args: GithubToken) -> Result<Kept, Refusal> {
        github::keep_own(&self.accounts.secrets()?, keeper(&call)?, &args.token).await
    }
    async fn github_forget(&self, call: Call, _: Nothing) -> Result<(), Refusal> {
        github::forget_own(&self.accounts.secrets()?, keeper(&call)?).await
    }
    async fn github_kept(&self, call: Call, _: Nothing) -> Result<bool, Refusal> {
        Ok(github::keeps(&self.accounts.secrets()?, keeper(&call)?))
    }
    async fn set_key(&self, _: Call, args: AccountKey) -> Result<Kept, Refusal> {
        self.accounts.set_key(args).await
    }
    async fn secret(
        &self,
        call: Call,
        OneHarness { harness }: OneHarness,
    ) -> Result<String, Refusal> {
        self.accounts.secret(&call, &harness).await
    }
    async fn api_key(&self, call: Call, args: AccountKey) -> Result<(), Refusal> {
        self.accounts.api_key(call, args).await
    }
}
