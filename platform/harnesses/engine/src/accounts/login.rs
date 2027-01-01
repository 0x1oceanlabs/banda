//! Account status probing, sign-in lifecycle (`login_account`, `sign_in`,
//! `sign_out`), and CLI installer job tracking on [`Accounts`].

use super::ways::{fits, has_device_code};
use super::{
    Account, AccountStatus, Accounted, Accounts, DEVICE_CODE, LoginAccount, LoginId, LoginInput,
    LoginStatus, RunningLogin, answered, device_login, heard, logins, sign_ins, tell_changed,
    tell_list,
};
use crate::Harness;
use crate::hosts::Host;
use crate::kinds::Kind;
use banda_kernel::{Call, ModuleProject, Participant, PersonId, Refusal, Stream};
use std::future::Future;
use std::time::Duration;

/// How long an installer may take: a download on a slow line.
const INSTALLING: Duration = Duration::from_secs(30 * 60);

impl Accounts {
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
        // Grok reports its sign-in only at ACP initialization. Reusing an
        // idle process after an external login or logout repeats the old
        // answer and keeps the process alive for another five minutes.
        if Kind::of(harness) == Some(Kind::Grok) {
            self.refresh_sign_in(project, &harness.id).await;
        }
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
}

/// `way` with the address `harness` was signed in as filled in, where its
/// Harness's own way takes one: the Person signs in as it, not another
/// (ADR 0158, decision 2).
pub(super) fn addressed(
    harness: &Harness,
    mut way: crate::model::SignInWay,
) -> crate::model::SignInWay {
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

/// The way `harness` signs in with a code shown on another computer, its
/// CLI's `login --device-auth` at `cli`, which needs no port of this
/// machine's (ADR 0120, decision 3; ADR 0186, decision 1). None for a
/// Harness whose CLI has none, or an account that is no subscription.
pub(super) fn device_code(harness: &Harness, cli: &str) -> Option<crate::model::SignInWay> {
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
