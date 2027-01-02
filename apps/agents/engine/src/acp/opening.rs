//! Opening a Harness's session for a Thread: a new one, one the Thread
//! had, continued, or a fork, and what the Thread keeps of it.

use super::*;

/// What a Thread keeps of its session: evidence, not identity (ADR 0002,
/// decision 7).
#[derive(Clone, Serialize, Deserialize)]
pub struct Evidence {
    harness: String,
    session: String,
    lasts: Lasts,
    /// The Harness said at open that it cannot fork. Older evidence did
    /// not record this. The connection checks again on first use.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    no_fork: bool,
    /// The Thread's next session is to be a fork of `session` at this
    /// reply (ADR 0027): its conversation to there, and no further. It
    /// goes before a session open in this process, which knows more.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    fork: Option<ForkAt>,
}

/// A reply of a session, which a fork of it goes to: by the ID the
/// Harness gave its message, as Claude Code's and Codex's adapters find it
/// in the request's `_meta.jetbrains.air.fork`, JetBrains AIR's extension.
/// None goes back before the first reply: a new session, as a Thread
/// edited from its first message is.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ForkAt {
    pub message: Option<String>,
}

/// `meta` with what forks a session at `message`.
fn forked_at(mut meta: acp::Meta, message: &str) -> acp::Meta {
    let fork = serde_json::json!({ "version": 1, "messageId": message });
    meta.insert(
        "jetbrains".to_owned(),
        serde_json::json!({ "air": { "fork": fork } }),
    );
    meta
}

impl Evidence {
    /// The Harness entry that opened the session.
    pub fn harness(&self) -> &str {
        &self.harness
    }

    /// The session's ID, as its Harness named it.
    pub fn session(&self) -> &str {
        &self.session
    }

    /// Whether the Thread's next session is a fork of this one, at the
    /// reply it was forked or rewound to (ADR 0027), not opened yet.
    pub fn forks(&self) -> bool {
        self.fork.is_some()
    }

    /// Whether a side chat should prepare a retelling when it opens.
    pub fn no_fork(&self) -> bool {
        self.no_fork
    }

    /// A rewind to the very start, or a fork the current Harness cannot
    /// make. Neither may continue a session open in this process.
    pub fn needs_fresh(&self, forks: bool) -> bool {
        self.fork
            .as_ref()
            .is_some_and(|at| at.message.is_none() || !forks)
    }

    /// The session of a Thread that forks this one's at `at`.
    pub fn forked_at(mut self, at: ForkAt) -> Evidence {
        self.fork = Some(at);
        self
    }

    /// The session a new process of `harness` may continue: one of its
    /// own, or one of an entry `kin` says shares its sessions, another
    /// account of the same Harness (ADR 0078, decision 4).
    fn continued_by(&self, harness: &str, kin: &dyn Fn(&str) -> bool) -> Option<acp::SessionId> {
        let lasts = matches!(self.lasts, Lasts::Harness);
        let ours = self.harness == harness || kin(&self.harness);
        (lasts && ours).then(|| acp::SessionId::new(self.session.as_str()))
    }
}

/// How a Thread's session came to be open in this process.
pub enum Opened {
    /// It was open already.
    Known,
    /// The Harness continued the session the Thread had before.
    Continued,
    /// A new session. `lost` when the Thread had one the Harness could not
    /// continue; `forked` when it is a fork of the Thread's, which opens
    /// with its options.
    New {
        evidence: Evidence,
        lost: bool,
        forked: bool,
    },
}

/// How long a session outlives its Harness process.
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Lasts {
    /// It ends with the process.
    Process,
    /// The Harness can load it again after a restart.
    Harness,
}

/// What a session's request gives its Agent to reach Banda (ADR 0019),
/// and what its Harness may load of the Project's folder (ADR 0083,
/// decision 5).
struct Given {
    /// `banda mcp`, as ACP hands an MCP server to a session, named `banda`.
    servers: Vec<acp::McpServer>,
    /// Claude Code's options, which its adapter takes from
    /// `_meta.claudeCode.options`; another Harness passes them by.
    ///
    /// - `env`: the same pass for the `banda` the Agent runs in its shell.
    ///   The adapter starts the session's Claude Code with it over its
    ///   process's own, and its shell inherits it. Another Harness's
    ///   Agents' shells keep their process's (`live.rs`).
    /// - `settingSources`: in a Project the Person has not trusted, the
    ///   Person's own settings alone, so Claude Code loads none of the
    ///   folder's settings, hooks, `CLAUDE.md` or `.mcp.json` servers.
    ///   Codex's process is told by its variable, `BANDA_UNTRUSTED`.
    /// - `settings`: Claude Code takes no message from another of its
    ///   sessions ([`INBOUND`]): a Task is reached through Banda alone
    ///   (ADR 0166, decision 9). What it sends its own sub-agents and
    ///   teammates is no such message, and stays.
    meta: acp::Meta,
    /// What Banda tells the Agent, as its session's system prompt
    /// appended to its Harness's own (ADR 0165, decision 2): only with
    /// `banda mcp`, which then says the short `instructions`
    /// (`--prompted`).
    prompt: Option<acp::SystemPrompt>,
}

/// Claude Code's setting for a message from another of its sessions, and
/// the value that drops each, as its flag settings carry it over the
/// Person's own.
const INBOUND: (&str, &str) = ("crossSessionInbound", "refuse");

impl Given {
    /// `banda` is `banda mcp` and what Banda tells the session, by the
    /// road `told` names.
    fn of(banda: Option<(Program, Told)>, trusted: bool) -> Given {
        let mut options = serde_json::Map::new();
        let (setting, refuse) = INBOUND;
        options.insert(
            "settings".to_owned(),
            serde_json::json!({ setting: refuse }),
        );
        if !trusted {
            options.insert("settingSources".to_owned(), serde_json::json!(["user"]));
        }
        let (mut servers, mut prompt) = (Vec::new(), None);
        if let Some((
            Program {
                program,
                mut args,
                env,
                ..
            },
            told,
        )) = banda
        {
            options.insert("env".to_owned(), serde_json::json!(env));
            let mut variables: Vec<_> = env.into_iter().collect();
            match told {
                Told::Prompt(text) => {
                    let text = acp::ContentBlock::Text(acp::TextContent::new(text));
                    prompt = Some(acp::SystemPrompt::new(vec![text]));
                    args.push("--prompted".to_owned());
                }
                // Its `banda mcp`'s own, never the Agent's shell's.
                Told::Mcp(text) => variables.push((crate::TOLD_VARIABLE.to_owned(), text)),
            }
            let variables = variables.into_iter();
            let server = acp::McpServerStdio::new("banda", program).args(args).env(
                variables
                    .map(|(name, value)| acp::EnvVariable::new(name, value))
                    .collect(),
            );
            servers.push(acp::McpServer::Stdio(server));
        }
        let claude = serde_json::json!({ "options": options });
        let meta = acp::Meta::from_iter([("claudeCode".to_owned(), claude)]);
        Given {
            servers,
            meta,
            prompt,
        }
    }

    /// A Thread's session also asks Claude Code for the raw frames Crews
    /// and background sub-agents are made of (ADR 0103, decision 9); a
    /// short run's does not. Another Harness passes them by.
    fn with_raw_frames(mut self) -> Given {
        let claude = (self.meta)
            .entry("claudeCode".to_owned())
            .or_insert_with(|| serde_json::json!({}));
        if let Some(claude) = claude.as_object_mut() {
            claude.insert("emitRawSDKMessages".to_owned(), sdk::asked());
        }
        self
    }
}

impl Connection {
    /// A session of its own in `folder`, in no Thread's place and with no
    /// `banda mcp`, for a short run (`agents.write`); closed after with
    /// [`Session::close`]. It loads what the Project's folder names only
    /// as the Thread's own would.
    pub async fn aside(self: &Arc<Self>, folder: &Path) -> Result<Session, Ending> {
        let given = Given::of(None, self.trusted);
        let new = acp::NewSessionRequest::new(folder).meta(given.meta);
        let made = self.open(new, "open a session").await?;
        let options = made.config_options.unwrap_or_default();
        opened(&self.learned, &made.session_id, options, folder);
        Ok(Session::new(self, made.session_id))
    }

    /// The Harness's session for `thread`, opened in `folder` on first use,
    /// with `roots` as extra roots its Agent may read (ADR 0026).
    /// A Thread that had a session continues it when the Harness can, by
    /// resuming it or else by loading it, also one another entry `kin` to
    /// this one opened; otherwise a new one opens. A
    /// session that opens, either way, gets `banda(prompted)`, the `banda mcp` its
    /// Agent reaches Banda through, as a stdio MCP server, its pass for
    /// the Agent's shell, and what Banda tells its Agent as its system
    /// prompt where the Harness takes one; and, in a Project not trusted,
    /// only the Person's own settings ([`Given`]).
    pub async fn session(
        self: &Arc<Self>,
        thread: ThreadId,
        folder: &Path,
        roots: &[PathBuf],
        earlier: Option<&Evidence>,
        kin: &(dyn Fn(&str) -> bool + Sync),
        banda: impl FnOnce(bool) -> Option<Reach>,
    ) -> Result<(Session, Opened), Ending> {
        let mut sessions = self.sessions.lock().await;
        // A session to fork goes before one open here, which knows more;
        // with no fork, the Thread goes on in the one it had.
        let fork = earlier.and_then(|earlier| Some((earlier, earlier.fork.as_ref()?)));
        let earlier = earlier.filter(|_| fork.is_none());
        if fork.is_none()
            && let Some((session, _)) = sessions.get(&thread)
        {
            return Ok((Session::new(self, session.clone()), Opened::Known));
        }
        let reach = banda(self.agreed.prompts);
        let (banda, pass) = (reach.map(|r| ((r.program, r.told), r.pass))).unzip();
        let given = Given::of(banda, self.trusted).with_raw_frames();
        if let Some((
            earlier,
            ForkAt {
                message: Some(message),
            },
        )) = fork
        {
            if !self.forks() {
                return Err(Ending::failed(
                    format!("{} cannot fork a conversation.", self.process.name()),
                    None,
                ));
            }
            let fork = acp::ForkSessionRequest::new(earlier.session.clone(), folder)
                .additional_directories(self.extra_roots(roots))
                .mcp_servers(given.servers)
                .system_prompt(given.prompt)
                .meta(forked_at(given.meta, message));
            let made = self.open(fork, "fork this Task's conversation").await?;
            let (session, options) = ((made.session_id, pass), made.config_options);
            let lost = (false, true);
            return Ok(self.opened(thread, &mut sessions, session, options, folder, lost));
        }
        if let Some(session) = earlier.and_then(|e| e.continued_by(self.process.harness(), kin))
            && let Some(options) = self.continue_session(&session, folder, roots, &given).await
        {
            opened(&self.learned, &session, options, folder);
            sessions.insert(thread, (session.clone(), pass));
            return Ok((Session::new(self, session), Opened::Continued));
        }
        let new = acp::NewSessionRequest::new(folder)
            .additional_directories(self.extra_roots(roots))
            .mcp_servers(given.servers)
            .system_prompt(given.prompt)
            .meta(given.meta);
        let made = self.open(new, "open a session").await?;
        let (session, options) = ((made.session_id, pass), made.config_options);
        Ok(self.opened(
            thread,
            &mut sessions,
            session,
            options,
            folder,
            (earlier.is_some(), false),
        ))
    }

    /// Extra roots the Harness accepts as a session opens: none when it
    /// did not declare `sessionCapabilities.additionalDirectories`.
    fn extra_roots(&self, roots: &[PathBuf]) -> Vec<PathBuf> {
        if self.agreed.roots {
            roots.to_vec()
        } else {
            Vec::new()
        }
    }

    /// Asks the Harness for a session, `doing` that in plain words if it
    /// cannot, or does not within a minute.
    pub(super) async fn open<R: agent_client_protocol::JsonRpcRequest>(
        &self,
        request: R,
        doing: &str,
    ) -> Result<R::Response, Ending> {
        let asked = self.process.cx().send_request(request).block_task();
        match timeout(OPENING, asked).await {
            Ok(made) => made.map_err(|error| {
                // As Claude Code's adapter refuses a CLI too old to start.
                if error.code == acp::ErrorCode::InternalError
                    && let Some(minimum) = self.process.older_than()
                {
                    return too_old(self.process.name(), minimum, &error);
                }
                tracing::info!(
                    %error,
                    doing,
                    harness = %self.process.harness(),
                    "the Harness could not open a session"
                );
                failed(self.process.name(), &error, false)
            }),
            Err(_) => Err(Ending::failed(
                format!("{} did not {doing} within a minute.", self.process.name()),
                Some(Failure::HarnessStopped),
            )),
        }
    }

    /// A session the Harness opened anew for `thread`, kept with its pass,
    /// and its evidence.
    pub(super) fn opened(
        self: &Arc<Self>,
        thread: ThreadId,
        sessions: &mut HashMap<ThreadId, Open>,
        (session, pass): Open,
        options: Option<Vec<acp::SessionConfigOption>>,
        folder: &Path,
        (lost, forked): (bool, bool),
    ) -> (Session, Opened) {
        opened(&self.learned, &session, options.unwrap_or_default(), folder);
        sessions.insert(thread, (session.clone(), pass));
        let evidence = Evidence {
            harness: self.process.harness().to_owned(),
            session: session.0.to_string(),
            lasts: if self.agreed.loads || self.agreed.resumes {
                Lasts::Harness
            } else {
                Lasts::Process
            },
            no_fork: !self.forks(),
            fork: None,
        };
        let opened = Opened::New {
            evidence,
            lost,
            forked,
        };
        (Session::new(self, session), opened)
    }

    /// Asks the Harness to continue `session`: resumed if it can, else
    /// loaded. A load replays the conversation, which nobody hears: the
    /// Thread already shows it. The session's options, if it is open again.
    async fn continue_session(
        &self,
        session: &acp::SessionId,
        folder: &Path,
        roots: &[PathBuf],
        given: &Given,
    ) -> Option<Vec<acp::SessionConfigOption>> {
        let answer = if self.agreed.resumes {
            let resume = acp::ResumeSessionRequest::new(session.clone(), folder)
                .additional_directories(self.extra_roots(roots))
                .mcp_servers(given.servers.clone())
                .system_prompt(given.prompt.clone())
                .meta(given.meta.clone());
            let asked = self.process.cx().send_request(resume).block_task();
            timeout(OPENING, asked)
                .await
                .map(|a| a.map(|r| r.config_options))
        } else if self.agreed.loads {
            let load = acp::LoadSessionRequest::new(session.clone(), folder)
                .additional_directories(self.extra_roots(roots))
                .mcp_servers(given.servers.clone())
                .system_prompt(given.prompt.clone())
                .meta(given.meta.clone());
            let asked = self.process.cx().send_request(load).block_task();
            timeout(OPENING, asked)
                .await
                .map(|a| a.map(|r| r.config_options))
        } else {
            return None;
        };
        match answer {
            Ok(Ok(options)) => Some(options.unwrap_or_default()),
            Ok(Err(error)) => {
                tracing::info!(%error, "the Harness could not continue a session");
                None
            }
            Err(_) => {
                tracing::info!("the Harness took too long to continue a session");
                None
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use banda_kernel::Holes;
    use serde_json::{Value, json};

    #[test]
    fn a_session_s_shell_gets_the_pass_its_banda_mcp_has() {
        let env = BTreeMap::from([
            (
                "BANDA_ENGINE".to_owned(),
                "ws://127.0.0.1:4000/ws".to_owned(),
            ),
            ("BANDA_TOKEN".to_owned(), "f00d".to_owned()),
        ]);
        let mut banda = Program::harness("/bin/banda", vec!["mcp".to_owned()], Holes::default());
        banda.env = env.clone();
        let given = Given::of(Some((banda, Told::Prompt("# Banda".into()))), true);
        let served: BTreeMap<_, _> = (stdio(&given).env.iter())
            .map(|v| (v.name.clone(), v.value.clone()))
            .collect();
        assert_eq!(served, env);
        let refuses = json!({ "crossSessionInbound": "refuse" });
        let shell = json!({ "claudeCode": { "options": { "env": env, "settings": refuses } } });
        assert_eq!(Value::Object(given.meta.clone()), shell);
        let forked = Value::Object(forked_at(given.meta, "m1"));
        assert_eq!(
            forked["claudeCode"]["options"]["env"]["BANDA_TOKEN"],
            "f00d"
        );
        assert_eq!(forked["jetbrains"]["air"]["fork"]["messageId"], "m1");

        // With no pass too, it takes no message of another session.
        let none = Given::of(None, true);
        assert!(none.servers.is_empty());
        let only = json!({ "claudeCode": { "options": { "settings": refuses } } });
        assert_eq!(Value::Object(none.meta), only);
    }

    /// The one MCP server `given` hands its session.
    fn stdio(given: &Given) -> &acp::McpServerStdio {
        let [acp::McpServer::Stdio(server)] = &given.servers[..] else {
            panic!("one stdio server: {:?}", given.servers);
        };
        server
    }

    #[test]
    fn what_banda_tells_goes_as_the_session_s_system_prompt_appended() {
        let banda = Program::harness("/bin/banda", vec!["mcp".to_owned()], Holes::default());
        let given = Given::of(Some((banda.clone(), Told::Prompt("# Banda".into()))), true);
        let prompt = serde_json::to_value(&given.prompt).unwrap();
        let appended =
            json!({ "mode": "append", "content": [{ "type": "text", "text": "# Banda" }] });
        assert_eq!(prompt, appended);
        assert_eq!(stdio(&given).args, ["mcp", "--prompted"]);
        assert!(stdio(&given).env.is_empty());

        // Without one, its `banda mcp` says it, and the shell never reads it.
        let told = Given::of(Some((banda, Told::Mcp("## Where".into()))), true);
        assert!(told.prompt.is_none());
        assert_eq!(stdio(&told).args, ["mcp"]);
        let served = &stdio(&told).env;
        assert_eq!(served.len(), 1);
        assert_eq!(
            (served[0].name.as_str(), served[0].value.as_str()),
            (crate::TOLD_VARIABLE, "## Where")
        );
        let meta = Value::Object(told.meta);
        assert_eq!(meta["claudeCode"]["options"]["env"], json!({}));
    }

    #[test]
    fn a_session_in_a_project_not_trusted_reads_only_the_persons_own_settings() {
        let env = BTreeMap::from([("BANDA_TOKEN".to_owned(), "f00d".to_owned())]);
        let mut banda = Program::harness("/bin/banda", vec!["mcp".to_owned()], Holes::default());
        banda.env = env.clone();
        let trusted = Given::of(Some((banda.clone(), Told::Prompt("# Banda".into()))), true);
        let options = &Value::Object(trusted.meta)["claudeCode"]["options"];
        assert_eq!(options.get("settingSources"), None, "Claude Code's own");

        let given = Given::of(Some((banda, Told::Prompt("# Banda".into()))), false);
        assert_eq!(given.servers.len(), 1, "it reaches Banda all the same");
        let meta = Value::Object(given.meta);
        let refuses = json!({ "crossSessionInbound": "refuse" });
        let only = json!({ "env": env, "settingSources": ["user"], "settings": refuses });
        assert_eq!(meta["claudeCode"]["options"], only);
        // A fork, a resume and a load carry the same `_meta`.
        let forked = Value::Object(forked_at(meta.as_object().unwrap().clone(), "m1"));
        assert_eq!(
            forked["claudeCode"]["options"]["settingSources"],
            json!(["user"])
        );

        let aside = Value::Object(Given::of(None, false).meta);
        let options = json!({ "settingSources": ["user"], "settings": refuses });
        assert_eq!(
            aside,
            json!({ "claudeCode": { "options": options } }),
            "a short run with no pass"
        );
    }
}
