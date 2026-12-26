//! A Harness process, spoken to over ACP v1 on its stdio: starting it in
//! its Project's environment (ADR 0084), recording what it says, agreeing
//! on ACP, and who is signed in to it (`account`). A client adds what it
//! needs to the connection: the agents module its sessions' handlers and
//! the capabilities they declare ([`Process::start`]).
//!
//! Starting a Harness is bounded: [`STARTING`].

use crate::cli::Located;
use crate::model::{Adapter, SignInWay};
use crate::record::{Recording, To};
use crate::{Failed, Harness};
use agent_client_protocol::schema::ProtocolVersion;
use agent_client_protocol::schema::v1 as acp;
use agent_client_protocol::{
    Agent, Builder, Client, ConnectionTo, HandleConnectionClose, HandleDispatchFrom,
    RunWithConnectionTo, is_incoming_transport_closed,
};
use banda_kernel::Environment;
use pipes::{Pipes, Said};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{oneshot, watch};
use tokio::task::JoinHandle;
use tokio::time::timeout;

mod account;
mod pipes;

use account::*;

/// How long a Harness may take to start and agree on ACP. The first start
/// may download it.
pub const STARTING: Duration = Duration::from_secs(120);
/// How long one that did not start may still say why: past the pipes' own
/// waits for its end and for the last of its stderr.
const SAYING_WHY: Duration = Duration::from_secs(3);

/// What a Harness says of itself and its account when it starts.
struct About {
    adapter: Option<Adapter>,
    signs_out: bool,
    /// It pushes who is signed in (`_auth/status_update`).
    reports_account: bool,
    /// A native CLI may name its active method in initialize.
    authenticated: Option<bool>,
}

/// One Harness process and its ACP connection. Dropping it stops the
/// process and everything it started.
pub struct Process {
    cx: ConnectionTo<Agent>,
    harness: String,
    /// The Harness's name, for plain words.
    name: String,
    /// The ways it offers to sign in.
    ways: Vec<SignInWay>,
    about: About,
    /// Where the Person's CLI it runs was found when it started.
    cli: Option<Located>,
    /// Where it runs, which looks for its CLI again.
    environment: Arc<dyn Environment>,
    /// Who it last said is signed in.
    account: watch::Receiver<Option<AuthStatus>>,
    driver: Driver,
    /// Its program's number, once it started.
    leader: pipes::Leader,
}

/// The task that runs a Harness's process. Dropping it stops the process,
/// one whose start is given up half way too.
struct Driver(JoinHandle<Result<(), agent_client_protocol::Error>>);

impl Drop for Driver {
    fn drop(&mut self) {
        self.0.abort();
    }
}

/// What a Harness's error says, in the words it has for a Person.
fn in_words(error: &agent_client_protocol::Error) -> &str {
    let said = error.data.as_ref().and_then(|d| d.get("message"));
    said.and_then(|m| m.as_str())
        .unwrap_or(error.message.trim())
}

/// The shared library a program could not load, by the error its connection
/// ended with, which holds its stderr: Linux's loader says it before any of
/// the program runs.
fn lacking(error: &agent_client_protocol::Error) -> Option<&str> {
    let said = error.data.as_ref()?.as_str()?;
    let (_, said) = said.split_once(": error while loading shared libraries: ")?;
    let (library, why) = said.split_once(": ")?;
    why.starts_with("cannot open shared object file")
        .then_some(library)
}

impl Process {
    /// Starts `harness` in `environment`, its Project's or the machine's,
    /// and agrees on ACP v1 with it. `client` holds the caller's handlers
    /// and `shows` what it declares it can show; terminal sign-in is
    /// declared here. `ended` runs once the connection ends, in
    /// whatever way, a failed start too, which the builder's own close
    /// hook does not see. Answers the process and what the Harness agreed
    /// to, less its account's part: its information and ways to sign in.
    /// Only a CLI that is not installed and an ACP version Banda does not
    /// speak stop it for good; any other start that fails may pass.
    pub async fn start<H, R, C>(
        environment: Arc<dyn Environment>,
        harness: &Harness,
        client: Builder<Client, H, R, C>,
        shows: acp::ClientCapabilities,
        ended: impl FnOnce() + Send + 'static,
    ) -> Result<(Process, acp::InitializeResponse), Failed>
    where
        H: HandleDispatchFrom<Agent> + 'static,
        R: RunWithConnectionTo<Agent> + 'static,
        C: HandleConnectionClose<Agent> + 'static,
    {
        // The entry as it starts, with its CLI's path when it runs one.
        let (harness, cli) = crate::cli::find(&*environment, harness).await?;
        let cli = cli.map(|cli| Located::new(cli, &harness));
        let name = harness.name.clone();
        let recording = match &harness.record {
            Some(folder) => Some(Recording::start(folder, &harness.id).map_err(Failed::Passing)?),
            None => None,
        };
        let id = harness.id.clone();
        let leader = pipes::Leader::default();
        let process = Pipes {
            leader: leader.clone(),
            environment: environment.clone(),
            program: harness.start(),
            hears: Arc::new(move |line, said| {
                let to = match said {
                    Said::ToHarness => To::Harness,
                    Said::ToBanda => To::Banda,
                    Said::Stderr => {
                        tracing::debug!(harness = %id, "{line}");
                        return;
                    }
                };
                if let Some(recording) = &recording {
                    recording.write(to, line);
                }
            }),
        };
        let (ready, started) = oneshot::channel();
        let (told, account) = watch::channel(None);
        let shows = shows.auth(acp::AuthCapabilities::new().terminal(true));
        let mut driver = Driver(tokio::spawn(async move {
            let served = drive(process, client, shows, told, ready, name).await;
            ended();
            served
        }));
        let (cx, mut answer) = match timeout(STARTING, started).await {
            Ok(Ok(Ok(started))) => started,
            Ok(Ok(Err(failed @ Failed::Lasting(_)))) => return Err(failed),
            Ok(failed) => {
                let why = timeout(SAYING_WHY, &mut driver.0).await;
                let name = &harness.name;
                if let Ok(Ok(Err(error))) = &why
                    && let Some(library) = lacking(error)
                {
                    return Err(Failed::Passing(format!(
                        "{name} could not start: this machine is missing a system library it needs ({library}). Install it, then try again."
                    )));
                }
                return Err(match failed {
                    Ok(Err(failed)) => failed,
                    _ => Failed::Passing(format!("{name} stopped while it started.")),
                });
            }
            Err(_) => {
                let said = format!("{} did not start within two minutes.", harness.name);
                return Err(Failed::Passing(said));
            }
        };
        let capabilities = &answer.agent_capabilities;
        let about = About {
            adapter: answer.agent_info.take().map(|info| Adapter {
                name: info.title.unwrap_or(info.name),
                version: info.version,
            }),
            signs_out: capabilities.auth.logout.is_some(),
            authenticated: account::authenticated(&harness, answer.meta.as_ref()),
            reports_account: (capabilities.meta.as_ref())
                .is_some_and(|meta| meta.contains_key(REPORTS_ACCOUNT_META)),
        };
        let process = Process {
            cx,
            harness: harness.id.clone(),
            name: harness.name.clone(),
            ways: ways(&harness, std::mem::take(&mut answer.auth_methods)),
            about,
            cli,
            environment,
            account,
            driver,
            leader,
        };
        Ok((process, answer))
    }

    /// The connection, to ask the Harness.
    pub fn cx(&self) -> &ConnectionTo<Agent> {
        &self.cx
    }

    /// The ID of the Harness entry it runs.
    pub fn harness(&self) -> &str {
        &self.harness
    }

    /// The Harness's name, for plain words.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Whether the process still answers.
    pub fn alive(&self) -> bool {
        !self.driver.0.is_finished() && !self.cx.is_incoming_closed()
    }

    /// Whether what an Agent ran under its program still serves,
    /// listening (`serving.rs`).
    pub fn serving(&self) -> bool {
        match self.leader.load(std::sync::atomic::Ordering::Relaxed) {
            0 => false,
            leader => self.alive() && crate::serving::serves(leader),
        }
    }

    /// Why the Person's CLI it runs is old, as the latest look at it
    /// found, by any process of the Harness.
    pub fn outdated(&self) -> Option<String> {
        self.cli.as_ref()?.outdated(&self.name)
    }

    /// The oldest version of its CLI the Harness supports, when the
    /// Person's is older, as the latest look at it found.
    pub fn older_than(&self) -> Option<&str> {
        self.cli.as_ref()?.older_than()
    }

    /// The version of its CLI it started with, if it runs one that said it.
    pub fn cli_version(&self) -> Option<&str> {
        self.cli.as_ref()?.version()
    }

    /// Whether a fresh start would pick up a different CLI version.
    pub async fn cli_changed(&self, harness: &Harness) -> bool {
        match &self.cli {
            Some(cli) => cli.changed(&*self.environment, harness).await,
            None => false,
        }
    }
}

type Started = (ConnectionTo<Agent>, acp::InitializeResponse);

async fn drive<H, R, C>(
    process: Pipes,
    client: Builder<Client, H, R, C>,
    shows: acp::ClientCapabilities,
    told: watch::Sender<Option<AuthStatus>>,
    ready: oneshot::Sender<Result<Started, Failed>>,
    name: String,
) -> Result<(), agent_client_protocol::Error>
where
    H: HandleDispatchFrom<Agent>,
    R: RunWithConnectionTo<Agent>,
    C: HandleConnectionClose<Agent>,
{
    let served = Client
        .builder()
        .name("banda")
        .on_receive_notification(
            async move |note: AuthStatusUpdate, _cx: ConnectionTo<Agent>| {
                told.send_replace(Some(note.status));
                Ok(())
            },
            agent_client_protocol::on_receive_notification!(),
        )
        .with_connection_builder(client)
        .connect_with(process, async move |cx: ConnectionTo<Agent>| {
            let hello = acp::InitializeRequest::new(ProtocolVersion::V1)
                .client_capabilities(shows)
                .client_info(acp::Implementation::new("banda", banda_system::version()));
            match cx.send_request(hello).block_task().await {
                Ok(answer) if answer.protocol_version == ProtocolVersion::V1 => {
                    let _ = ready.send(Ok((cx.clone(), answer)));
                }
                Ok(answer) => {
                    let protocol = answer.protocol_version;
                    let banda = ProtocolVersion::V1;
                    tracing::warn!(harness = %name, ?protocol, ?banda, "a Harness speaks another ACP version than Banda");
                    let _ = ready.send(Err(Failed::Lasting(format!(
                        "{name} and Banda do not speak the same version: update one of them."
                    ))));
                    return Ok(());
                }
                Err(error) => {
                    let said = format!("{name} did not start: {error}");
                    let _ = ready.send(Err(Failed::Passing(said)));
                    // A program that went may still say why: its pipes end
                    // the connection with that, and returning would drop them.
                    if is_incoming_transport_closed(&error) {
                        let _ = timeout(SAYING_WHY, cx.terminated()).await;
                    }
                    return Ok(());
                }
            }
            cx.incoming_closed().await;
            Ok(())
        })
        .await;
    if let Err(error) = &served {
        tracing::warn!(%error, "a Harness connection ended with an error");
    }
    served
}
