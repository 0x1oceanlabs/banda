//! Session state, options, ACP wire helpers and lifecycle handlers for the
//! scripted fake agent.

use crate::{account, banda, commands, crew, forgets, modes, prompt, subagents, tell_test};
use agent_client_protocol::schema::ProtocolVersion;
use agent_client_protocol::schema::v1::{
    AgentAuthCapabilities, AgentCapabilities, AuthMethod, AuthMethodAgent, AuthMethodTerminal,
    CloseSessionRequest, CloseSessionResponse, ConfigOptionUpdate, ContentBlock, ContentChunk,
    ForkSessionRequest, ForkSessionResponse, Implementation, InitializeRequest, InitializeResponse,
    LoadSessionRequest, LoadSessionResponse, LogoutCapabilities, NewSessionRequest,
    NewSessionResponse, PromptCapabilities, RequestPermissionOutcome, RequestPermissionRequest,
    ResumeSessionRequest, ResumeSessionResponse, SessionAdditionalDirectoriesCapabilities,
    SessionCapabilities, SessionCloseCapabilities, SessionConfigOption,
    SessionConfigOptionCategory, SessionConfigOptionValue, SessionConfigSelectOption,
    SessionForkCapabilities, SessionId, SessionNotification, SessionResumeCapabilities,
    SessionSystemPromptCapabilities, SessionUpdate, SetSessionConfigOptionRequest,
    SetSessionConfigOptionResponse, TextContent,
};
use agent_client_protocol::{Client, ConnectionTo, Error, Responder};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::{HashMap, HashSet};
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::mpsc;

/// What a turn says right after its answer, before anything else.
pub(crate) type After = Pin<Box<dyn Future<Output = ()> + Send + 'static>>;

/// `_session/steering`, as Claude Code's and Codex's adapters take it.
#[derive(Debug, Clone, Serialize, Deserialize, agent_client_protocol::JsonRpcRequest)]
#[request(method = "_session/steering", response = SteeringResponse)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SteeringRequest {
    pub(crate) session_id: SessionId,
    pub(crate) prompt: Vec<ContentBlock>,
    #[serde(rename = "_meta", default)]
    pub(crate) meta: serde_json::Value,
}

#[derive(Debug, Clone, Serialize, Deserialize, agent_client_protocol::JsonRpcResponse)]
pub(crate) struct SteeringResponse {
    pub(crate) outcome: String,
}

#[derive(Clone, Default)]
pub(crate) struct Fake {
    pub(crate) sessions: Arc<AtomicU64>,
    pub(crate) cancelled: Arc<Mutex<HashSet<SessionId>>>,
    /// How many sessions the client closed.
    pub(crate) closed: Arc<AtomicU64>,
    /// The client declared that it shows notices.
    pub(crate) notices: Arc<AtomicBool>,
    /// The `flaky` prompts, and the limits `on cue`, that have failed once.
    pub(crate) failed_once: Arc<Mutex<HashSet<String>>>,
    /// The client shows options that are on or off.
    pub(crate) toggles: Arc<AtomicBool>,
    /// The client shows forms.
    pub(crate) forms: Arc<AtomicBool>,
    /// The client takes what a command prints in pieces.
    pub(crate) output: Arc<AtomicBool>,
    /// The client shows sub-agents, each in a session of its own.
    pub(crate) subagents: Arc<AtomicBool>,
    /// The turn each session runs, by where a message sent into it goes.
    pub(crate) running: Arc<Mutex<HashMap<SessionId, mpsc::UnboundedSender<String>>>>,
    pub(crate) setups: Arc<Mutex<HashMap<SessionId, Setup>>>,
    /// Its Person signed in, as it read when it started or signed in since.
    pub(crate) signed_in: Arc<AtomicBool>,
    /// The words each session was asked to remember, each with the ID of
    /// the reply that said so.
    pub(crate) kept: Arc<Mutex<HashMap<SessionId, Vec<Kept>>>>,
}

/// A word a session was asked to remember, and the ID of the reply that
/// said so.
pub(crate) type Kept = (String, String);

/// What a session kept in another process, as when changing Projects.
pub(crate) fn remembered(session: &SessionId) -> Vec<Kept> {
    subagents::file_of(session)
        .and_then(|path| std::fs::read(path.with_extension("words")).ok())
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

pub(crate) fn remember(session: &SessionId, words: &[Kept]) {
    if let Some(path) = subagents::file_of(session) {
        subagents::write_session(path.with_extension("words"), words).unwrap();
    }
}

/// What a session runs with.
#[derive(Clone)]
pub(crate) struct Setup {
    pub(crate) mode: String,
    pub(crate) model: String,
    pub(crate) effort: String,
    pub(crate) fast: bool,
    pub(crate) brief: bool,
    /// Claude's Ultracode: a Crew for every big task.
    pub(crate) ultracode: bool,
    /// The folder it works in.
    pub(crate) folder: std::path::PathBuf,
}

impl Default for Setup {
    fn default() -> Self {
        Setup {
            mode: "default".into(),
            model: "fast".into(),
            effort: "medium".into(),
            fast: false,
            brief: false,
            ultracode: false,
            folder: Default::default(),
        }
    }
}

const MODELS: [(&str, &str); 3] = [("fast", "Fast"), ("smart", "Smart"), ("mini", "Mini")];

/// Its models: the small one only where it has one ([`modes::mini`]).
fn models() -> &'static [(&'static str, &'static str)] {
    &MODELS[..if modes::mini() { 3 } else { 2 }]
}

const EFFORTS: [(&str, &str); 7] = [
    ("low", "Low"),
    ("medium", "Medium"),
    ("high", "High"),
    ("xhigh", "Extra high"),
    ("max", "Max"),
    ("ultra", "Ultra"),
    ("persistent", "Persistent"),
];

pub(crate) fn select(values: &[(&str, &str)]) -> Vec<SessionConfigSelectOption> {
    values
        .iter()
        .map(|(value, name)| SessionConfigSelectOption::new(value.to_string(), *name))
        .collect()
}

impl Fake {
    /// Keep a named reply as a fork point, even when the next session
    /// opens in a different process after a move.
    pub(crate) fn keep_reply(&self, session: &SessionId, word: &str, id: &str) {
        let mut kept = self.kept.lock().unwrap();
        let replies = kept
            .entry(session.clone())
            .or_insert_with(|| remembered(session));
        replies.push((word.to_owned(), id.to_owned()));
        remember(session, replies);
    }

    /// Once `path` is there: false where `session`'s turn was cancelled
    /// first.
    pub(crate) async fn until_there(&self, session: &SessionId, path: &std::path::Path) -> bool {
        while !path.exists() {
            if self.cancelled(session) {
                return false;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        true
    }

    pub(crate) fn cancelled(&self, session: &SessionId) -> bool {
        self.cancelled.lock().unwrap().contains(session)
    }

    /// `session` works in `folder`.
    pub(crate) fn at_folder(&self, session: SessionId, folder: std::path::PathBuf) {
        (self.setups.lock().unwrap())
            .entry(session)
            .or_default()
            .folder = folder;
    }

    pub(crate) fn setup(&self, session: &SessionId) -> Setup {
        let mut setups = self.setups.lock().unwrap();
        setups.entry(session.clone()).or_default().clone()
    }

    /// A new session's ID, unique across processes, so a resumed session
    /// shows.
    pub(crate) fn new_session(&self) -> SessionId {
        let number = self.sessions.fetch_add(1, Ordering::Relaxed) + 1;
        SessionId::new(format!("fake-{}-{number}", std::process::id()))
    }

    /// The session's options, as the Harness offers them.
    pub(crate) fn options(&self, session: &SessionId) -> Vec<SessionConfigOption> {
        let setup = self.setup(session);
        let mut options = Vec::new();
        if std::env::var_os("FAKE_AGENT_NO_MODES").is_none() {
            options.push(
                SessionConfigOption::select("mode", "Mode", setup.mode, modes::options())
                    .category(SessionConfigOptionCategory::Mode),
            );
        }
        options.push(
            SessionConfigOption::select("model", "Model", setup.model, select(models()))
                .category(SessionConfigOptionCategory::Model),
        );
        options.push(
            SessionConfigOption::select("effort", "Effort", setup.effort, select(&EFFORTS))
                .category(SessionConfigOptionCategory::ThoughtLevel),
        );
        if self.toggles.load(Ordering::Relaxed) {
            options.push(
                SessionConfigOption::boolean("fast", "Fast mode", setup.fast)
                    .category(SessionConfigOptionCategory::Other("model_config".into())),
            );
            options.push(SessionConfigOption::boolean("brief", "Brief", setup.brief));
        }
        // Offered once the `ultracode` word turned it on, so the options
        // other runs read stay as they were.
        if setup.ultracode {
            options.push(
                SessionConfigOption::boolean("ultracode", "Ultracode", true)
                    .category(SessionConfigOptionCategory::Other("model_config".into())),
            );
        }
        options
    }

    /// Turns Ultracode on, as Claude Code's `--effort ultracode` does: the
    /// options to tell the client, if they changed.
    pub(crate) fn ultracode(&self, session: &SessionId) -> Option<SessionUpdate> {
        {
            let mut setups = self.setups.lock().unwrap();
            let setup = setups.entry(session.clone()).or_default();
            if setup.ultracode {
                return None;
            }
            setup.ultracode = true;
        }
        let update = ConfigOptionUpdate::new(self.options(session));
        Some(SessionUpdate::ConfigOptionUpdate(update))
    }

    /// Leaves plan mode for accepting edits, as Claude Code does once its
    /// plan is accepted: what to tell the client, if it was planning.
    pub(crate) fn leave_plan(&self, session: &SessionId) -> Option<SessionUpdate> {
        {
            let mut setups = self.setups.lock().unwrap();
            let setup = setups.entry(session.clone()).or_default();
            if setup.mode != "plan" {
                return None;
            }
            setup.mode = "acceptEdits".into();
        }
        let update = ConfigOptionUpdate::new(self.options(session));
        Some(SessionUpdate::ConfigOptionUpdate(update))
    }

    /// Moves itself to Auto, as Claude Code does on Shift+Tab: what to
    /// tell the client.
    pub(crate) fn switch_itself(&self, session: &SessionId) -> SessionUpdate {
        let mut setups = self.setups.lock().unwrap();
        setups.entry(session.clone()).or_default().mode = "auto".into();
        drop(setups);
        SessionUpdate::ConfigOptionUpdate(ConfigOptionUpdate::new(self.options(session)))
    }

    /// Sets one option, if the session offers it and the value is one of
    /// its own.
    pub(crate) fn set(&self, request: &SetSessionConfigOptionRequest) -> Result<(), Error> {
        let offered = self.options(&request.session_id);
        let option = offered
            .iter()
            .find(|o| o.id == request.config_id)
            .ok_or_else(|| Error::invalid_params().data("no such option"))?;
        let mut setups = self.setups.lock().unwrap();
        let setup = setups.entry(request.session_id.clone()).or_default();
        let choose = |values: &[(&str, &str)], value: &SessionConfigOptionValue| {
            let value = value.as_value_id().map(|v| v.0.to_string());
            value
                .filter(|v| values.iter().any(|(id, _)| id == v))
                .ok_or_else(|| Error::invalid_params().data("no such value"))
        };
        match &*option.id.0 {
            "mode" => setup.mode = choose(modes::ids(), &request.value)?,
            "model" => setup.model = choose(models(), &request.value)?,
            "effort" => setup.effort = choose(&EFFORTS, &request.value)?,
            "fast" => setup.fast = on_off(&request.value)?,
            "ultracode" => setup.ultracode = on_off(&request.value)?,
            _ => setup.brief = on_off(&request.value)?,
        }
        Ok(())
    }
}

fn on_off(value: &SessionConfigOptionValue) -> Result<bool, Error> {
    value
        .as_bool()
        .ok_or_else(|| Error::invalid_params().data("on or off"))
}

pub(crate) fn say(
    cx: &ConnectionTo<Client>,
    session: &SessionId,
    update: SessionUpdate,
) -> Result<(), Error> {
    cx.send_notification(SessionNotification::new(session.clone(), update))
}

/// Who is signed in, as Claude Code's adapter pushes it.
#[derive(Clone, Debug, Serialize, Deserialize, agent_client_protocol::JsonRpcNotification)]
#[notification(method = "_auth/status_update")]
struct AuthStatusUpdate {
    #[serde(rename = "authStatus")]
    status: serde_json::Value,
}

pub(crate) fn report(cx: &ConnectionTo<Client>, signed_in: bool) -> Result<(), Error> {
    let status = match signed_in {
        true => json!({
            "kind": "account", "label": "Fake Pro",
            "account": { "email": "person@example.invalid", "plan": "pro" },
        }),
        false => json!({ "kind": "none", "label": "Not logged in" }),
    };
    cx.send_notification(AuthStatusUpdate { status })
}

pub(crate) fn text(words: &str) -> ContentChunk {
    ContentChunk::new(ContentBlock::Text(TextContent::new(words)))
}

/// What it says of the images it was shown, if it was shown any.
pub(crate) fn seen(prompt: &[ContentBlock]) -> Option<String> {
    let kinds: Vec<&str> = prompt
        .iter()
        .filter_map(|block| match block {
            ContentBlock::Image(image) => Some(image.mime_type.as_str()),
            _ => None,
        })
        .collect();
    match kinds.len() {
        0 => None,
        1 => Some(format!("I see 1 image: {}. ", kinds[0])),
        n => Some(format!("I see {n} images: {}. ", kinds.join(", "))),
    }
}

/// Waits for a message sent into the turn, and gives its words; none when
/// the turn is cancelled first.
pub(crate) async fn steered_on(
    fake: &Fake,
    session: &SessionId,
    steered: &mut mpsc::UnboundedReceiver<String>,
) -> Option<String> {
    loop {
        if fake.cancelled(session) {
            return None;
        }
        let heard = tokio::time::timeout(Duration::from_millis(50), steered.recv()).await;
        if let Ok(Some(words)) = heard {
            return Some(prompt::past_context(&words).to_owned());
        }
    }
}

/// Whether the client answers `question` with one of the options
/// `allowing` names; a question it fails to answer allows nothing.
pub(crate) async fn allowed(
    cx: &ConnectionTo<Client>,
    question: RequestPermissionRequest,
    allowing: &[&str],
) -> bool {
    match cx.send_request(question).block_task().await {
        Ok(answer) => matches!(
            answer.outcome,
            RequestPermissionOutcome::Selected(selected)
                if allowing.contains(&selected.option_id.0.as_ref())
        ),
        Err(_) => false,
    }
}

pub(crate) async fn initialize(
    fake: Fake,
    request: InitializeRequest,
    responder: Responder<InitializeResponse>,
    cx: ConnectionTo<Client>,
) -> Result<(), Error> {
    let shows = request.client_capabilities.session.as_ref();
    let notices = shows.is_some_and(|s| s.notices.is_some());
    fake.notices.store(notices, Ordering::Relaxed);
    let options = shows.and_then(|s| s.config_options.as_ref());
    let toggles = options.is_some_and(|o| o.boolean.is_some());
    fake.toggles.store(toggles, Ordering::Relaxed);
    let elicitation = request.client_capabilities.elicitation.as_ref();
    let forms = elicitation.is_some_and(|e| e.form.is_some());
    fake.forms.store(forms, Ordering::Relaxed);
    let subagents = request.client_capabilities.subagents.is_some();
    fake.subagents.store(subagents, Ordering::Relaxed);
    let meta = request.client_capabilities.meta.as_ref();
    let output = meta.and_then(|m| m.get("terminal_output_delta"));
    fake.output
        .store(output == Some(&json!(true)), Ordering::Relaxed);
    let protocol = if request.protocol_version >= ProtocolVersion::V1 {
        ProtocolVersion::V1
    } else {
        request.protocol_version
    };
    let images = std::env::var_os("FAKE_AGENT_NO_IMAGES").is_none();
    let steers = std::env::var_os("FAKE_AGENT_NO_STEERING").is_none();
    let resumes = std::env::var_os("FAKE_AGENT_NO_RESUME").is_none();
    let forks = std::env::var_os("FAKE_AGENT_NO_FORK").is_none();
    let roots = std::env::var_os("FAKE_AGENT_NO_ROOTS").is_none();
    let meta = json!({ "steering": { "supported": steers } });
    let mut capabilities = AgentCapabilities::new()
        .prompt_capabilities(PromptCapabilities::new().image(images))
        .load_session(true)
        .session_capabilities(
            SessionCapabilities::new()
                .additional_directories(roots.then(SessionAdditionalDirectoriesCapabilities::new))
                .resume(resumes.then(SessionResumeCapabilities::new))
                .fork(forks.then(SessionForkCapabilities::new))
                .close(SessionCloseCapabilities::new())
                .system_prompt(
                    (std::env::var_os("FAKE_AGENT_NO_PROMPT").is_none())
                        .then(SessionSystemPromptCapabilities::new),
                ),
        );
    let mut ways = Vec::new();
    let has_account = account().is_some();
    if has_account {
        capabilities = capabilities
            .auth(AgentAuthCapabilities::new().logout(LogoutCapabilities::new()))
            .meta(json!({ "authStatus": {} }).as_object().cloned());
        if request.client_capabilities.auth.terminal {
            ways.push(AuthMethod::Terminal(
                AuthMethodTerminal::new("fake-sign-in", "Fake account")
                    .description("Paste a code from the browser")
                    .args(vec!["--sign-in".to_owned()]),
            ));
        }
        ways.push(AuthMethod::Agent(AuthMethodAgent::new(
            "fake-browser",
            "Fake browser",
        )));
    }
    responder.respond(
        InitializeResponse::new(protocol)
            .auth_methods(ways)
            .agent_capabilities(capabilities)
            .meta(meta.as_object().cloned())
            .agent_info(Implementation::new(
                "banda-fake-agent",
                env!("CARGO_PKG_VERSION"),
            )),
    )?;
    // Once it started, as Claude Code's adapter does.
    match has_account {
        true => report(&cx, fake.signed_in.load(Ordering::Relaxed)),
        false => Ok(()),
    }
}

fn refuses_roots(roots: &[std::path::PathBuf]) -> Option<Error> {
    (std::env::var_os("FAKE_AGENT_NO_ROOTS").is_some() && !roots.is_empty()).then(|| {
        Error::invalid_params()
            .data("additionalDirectories is not supported: a session works only in its cwd")
    })
}

pub(crate) async fn new_session(
    fake: Fake,
    request: NewSessionRequest,
    responder: Responder<NewSessionResponse>,
    cx: ConnectionTo<Client>,
) -> Result<(), Error> {
    // One given none is no Agent's, as where Banda asks a
    // Harness for its own commands.
    if !request.mcp_servers.is_empty() {
        tell_test("FAKE_AGENT_MCP", || json!(request.mcp_servers));
    }
    if let Some(error) = refuses_roots(&request.additional_directories) {
        return responder.respond_with_error(error);
    }
    tell_test("FAKE_AGENT_ROOTS", || json!(request.additional_directories));
    banda::tell_shells(request.meta.as_ref(), request.system_prompt.as_ref());
    let id = fake.new_session();
    crew::asked(&id, request.meta.as_ref());
    fake.at_folder(id.clone(), request.cwd.clone());
    banda::keep(&id, &request.mcp_servers);
    let options = fake.options(&id);
    responder.respond(NewSessionResponse::new(id.clone()).config_options(options))?;
    // Before any prompt, as Claude Code does.
    say(&cx, &id, commands::said(false, &request.cwd))
}

pub(crate) async fn fork_session(
    fake: Fake,
    request: ForkSessionRequest,
    responder: Responder<ForkSessionResponse>,
    cx: ConnectionTo<Client>,
) -> Result<(), Error> {
    if let Some(error) = refuses_roots(&request.additional_directories) {
        return responder.respond_with_error(error);
    }
    banda::tell_shells(request.meta.as_ref(), request.system_prompt.as_ref());
    let id = fake.new_session();
    // A fork works in the folder it is opened in, as a new
    // session does: a Task's own Copy, when it has one.
    fake.at_folder(id.clone(), request.cwd.clone());
    crew::asked(&id, request.meta.as_ref());
    let at = request
        .meta
        .as_ref()
        .and_then(|meta| meta.get("jetbrains")?.get("air")?.get("fork"))
        .and_then(|fork| fork.get("messageId")?.as_str().map(str::to_owned));
    {
        let mut kept = fake.kept.lock().unwrap();
        let mut copied = kept
            .get(&request.session_id)
            .cloned()
            .unwrap_or_else(|| remembered(&request.session_id));
        if let Some(at) = at {
            let Some(end) = copied.iter().position(|(_, id)| *id == at) else {
                return responder
                    .respond_with_error(Error::invalid_params().data("no such message"));
            };
            copied.truncate(end + 1);
        }
        remember(&id, &copied);
        kept.insert(id.clone(), copied);
    }
    let options = fake.options(&id);
    responder.respond(ForkSessionResponse::new(id.clone()).config_options(options))?;
    say(&cx, &id, commands::said(false, &request.cwd))
}

pub(crate) async fn resume_session(
    fake: Fake,
    request: ResumeSessionRequest,
    responder: Responder<ResumeSessionResponse>,
) -> Result<(), Error> {
    if forgets() {
        return responder.respond_with_error(Error::resource_not_found(None));
    }
    if let Some(error) = refuses_roots(&request.additional_directories) {
        return responder.respond_with_error(error);
    }
    banda::tell_shells(request.meta.as_ref(), request.system_prompt.as_ref());
    fake.at_folder(request.session_id.clone(), request.cwd.clone());
    crew::asked(&request.session_id, request.meta.as_ref());
    banda::keep(&request.session_id, &request.mcp_servers);
    let options = fake.options(&request.session_id);
    responder.respond(ResumeSessionResponse::new().config_options(options))
}

pub(crate) async fn load_session(
    fake: Fake,
    request: LoadSessionRequest,
    responder: Responder<LoadSessionResponse>,
    cx: ConnectionTo<Client>,
) -> Result<(), Error> {
    if forgets() {
        return responder.respond_with_error(Error::resource_not_found(None));
    }
    if let Some(error) = refuses_roots(&request.additional_directories) {
        return responder.respond_with_error(error);
    }
    banda::tell_shells(request.meta.as_ref(), request.system_prompt.as_ref());
    crew::asked(&request.session_id, request.meta.as_ref());
    fake.at_folder(request.session_id.clone(), request.cwd.clone());
    banda::keep(&request.session_id, &request.mcp_servers);
    // As a load replays the conversation, before it answers.
    subagents::replay(&cx, &request.session_id)?;
    let options = fake.options(&request.session_id);
    responder.respond(LoadSessionResponse::new().config_options(options))
}

pub(crate) async fn set_config(
    fake: Fake,
    request: SetSessionConfigOptionRequest,
    responder: Responder<SetSessionConfigOptionResponse>,
) -> Result<(), Error> {
    if let Err(error) = fake.set(&request) {
        return responder.respond_with_error(error);
    }
    let options = fake.options(&request.session_id);
    responder.respond(SetSessionConfigOptionResponse::new(options))
}

pub(crate) async fn steer(
    fake: Fake,
    request: SteeringRequest,
    responder: Responder<SteeringResponse>,
) -> Result<(), Error> {
    let running = fake.running.lock().unwrap();
    // As Claude Code's adapter: an idle session leaves the
    // message to the client only when the client asks it to.
    let leaves = request.meta["steering"]["idleBehavior"] == "promptRequired";
    let outcome = match running.get(&request.session_id) {
        Some(turn) if turn.send(prompt::words_of(&request.prompt)).is_ok() => "injected",
        _ if leaves => "promptRequired",
        _ => "startedNewTurn",
    };
    responder.respond(SteeringResponse {
        outcome: outcome.to_owned(),
    })
}

pub(crate) async fn close_session(
    fake: Fake,
    request: CloseSessionRequest,
    responder: Responder<CloseSessionResponse>,
) -> Result<(), Error> {
    let session = request.session_id;
    fake.setups.lock().unwrap().remove(&session);
    fake.kept.lock().unwrap().remove(&session);
    subagents::forget(&session);
    crew::forget(&session);
    fake.closed.fetch_add(1, Ordering::Relaxed);
    responder.respond(CloseSessionResponse::new())
}
