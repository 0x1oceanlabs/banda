//! The MCP server of one App, and the engine as its one client (ADR 0148,
//! decision 5).
//!
//! `[mcp]` of an App's `app.toml` names a program. One process of it
//! serves the App on a machine: the engine starts it in the App's copy
//! when a tool of it is first called, as a worker is, and again when it
//! has ended. They talk MCP on its stdin and stdout, a line a message.
//! The engine asks for tools alone: it tells the server it has no roots,
//! sampling or elicitation, and answers a request for one that it has no
//! such method.
//!
//! Its tools are read once, as the App is installed ([`listed`]), and
//! kept with the install: the engine serves them from there, so no
//! server starts until a tool is called. A server whose list changed
//! says its new one when its App is installed again.

use crate::folder;
use crate::worker::{Stderr, next_line};
use banda_kernel::{Environment, Holes, Input, Program, Refusal, Started};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::io::{AsyncWriteExt, BufReader};
use tokio::sync::{mpsc, oneshot};

/// The MCP revision the engine speaks. A server answers the one it
/// speaks, and tools read the same in each.
const PROTOCOL: &str = "2025-06-18";
/// How long a server has to start and say what it is: one fetched as it
/// starts, as `npx` fetches, takes a while the first time.
const READY_WITHIN: Duration = Duration::from_secs(60);
/// The longest a tool has to answer: one that waits for something, as
/// for a message, or builds, takes minutes.
const TOOL_WITHIN: Duration = Duration::from_secs(600);
/// The most pages of its tools that are read.
const PAGES_MOST: usize = 50;
/// The longest a tool's name may be, with the letters it may have: it is
/// part of a tool's name for an Agent, and of a method's.
const NAME_MOST: usize = 64;

/// One tool an App's server lists, as it is kept with the install.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Listed {
    /// As the server names it: `send`.
    pub name: String,
    /// What it does, in the server's words.
    pub description: String,
    /// The JSON Schema of its arguments.
    pub schema: Value,
    /// Whether the server says it only reads (`readOnlyHint`).
    pub reads: bool,
}

/// Whether `name` may be a tool's: letters, digits, `_` and `-`.
fn tool_name(name: &str) -> bool {
    (1..=NAME_MOST).contains(&name.len())
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

/// An error a server answered a request with.
#[derive(Debug, Deserialize)]
struct Failed {
    #[serde(default)]
    code: i64,
    message: String,
}

/// The errors of JSON-RPC that say a request was not taken: a method the
/// server has not, and params that do not fit.
const NOT_TAKEN: [i64; 2] = [-32601, -32602];

/// Who waits for an answer, by the request's id.
type Asked = Arc<Mutex<HashMap<u64, oneshot::Sender<Result<Value, Failed>>>>>;

/// A server that runs.
struct Running {
    /// Lines for its stdin.
    lines: mpsc::UnboundedSender<String>,
    asked: Asked,
    next: AtomicU64,
    said: Arc<Mutex<Stderr>>,
    /// Closed once its process ended; dropped with this, it kills it.
    held: oneshot::Sender<()>,
}

impl Running {
    fn ended(&self) -> bool {
        self.held.is_closed()
    }

    fn last_said(&self) -> String {
        self.said.lock().unwrap().words()
    }

    /// The server `started` is, as it runs. None when it has no pipes.
    fn of(mut started: Started, app: &str) -> Option<Running> {
        let (mut stdin, stdout, stderr) = (
            started.stdin.take()?,
            started.stdout.take()?,
            started.stderr.take()?,
        );
        let asked = Asked::default();
        let said: Arc<Mutex<Stderr>> = Default::default();
        let (lines, mut to_write) = mpsc::unbounded_channel::<String>();
        let (held, mut let_go) = oneshot::channel::<()>();

        tokio::spawn(async move {
            while let Some(line) = to_write.recv().await {
                let written = async {
                    stdin.write_all(line.as_bytes()).await?;
                    stdin.write_all(b"\n").await?;
                    stdin.flush().await
                };
                if written.await.is_err() {
                    break;
                }
            }
        });
        let (name, kept) = (app.to_owned(), said.clone());
        tokio::spawn(async move {
            let mut stderr = BufReader::new(stderr);
            while let Some(line) = next_line(&mut stderr).await {
                tracing::info!(app = name, "{line}");
                kept.lock().unwrap().keep(&line);
            }
        });
        // Its stdout: each answer to who asked, and what it asks of the
        // engine answered here; and its process, until it ends or is let
        // go of, when whoever waits hears so.
        let (name, waiting, answers) = (app.to_owned(), asked.clone(), lines.clone());
        tokio::spawn(async move {
            let mut stdout = BufReader::new(stdout);
            let heard = async {
                while let Some(text) = next_line(&mut stdout).await {
                    match serde_json::from_str::<Value>(&text) {
                        Ok(message) => hear(message, &waiting, &answers),
                        Err(_) if text.is_empty() => {}
                        Err(_) => tracing::warn!(
                            app = name,
                            "its MCP server said a line that is no message: {text}"
                        ),
                    }
                }
            };
            tokio::select! {
                // It says no more: it ends by itself, or as it is let go
                // of, and what it started goes with it.
                () = heard => tokio::select! {
                    status = started.wait() => {
                        tracing::warn!(app = name, ?status, "an App's MCP server ended");
                    }
                    _ = &mut let_go => {}
                },
                _ = &mut let_go => {}
            }
            started.kill();
            drop(let_go);
            waiting.lock().unwrap().clear();
        });
        Some(Running {
            lines,
            asked,
            next: AtomicU64::new(1),
            said,
            held,
        })
    }

    /// Asks `method` with `params`, and waits `within` for its answer.
    async fn ask(
        &self,
        method: &str,
        params: Value,
        within: Duration,
    ) -> Result<Value, Unanswered> {
        let id = self.next.fetch_add(1, Ordering::Relaxed);
        let (answer, answered) = oneshot::channel();
        self.asked.lock().unwrap().insert(id, answer);
        let _waits = Waits(&self.asked, id);
        let line = json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params });
        if self.ended() || self.lines.send(line.to_string()).is_err() {
            return Err(Unanswered::NotSent);
        }
        match tokio::time::timeout(within, answered).await {
            Ok(Ok(Ok(result))) => Ok(result),
            Ok(Ok(Err(failed))) => Err(Unanswered::Failed(
                failed.message,
                NOT_TAKEN.contains(&failed.code),
            )),
            Ok(Err(_)) => Err(Unanswered::Ended),
            Err(_) => Err(Unanswered::Late),
        }
    }

    /// Tells it `method`, which has no answer.
    fn tell(&self, method: &str) {
        let line = json!({ "jsonrpc": "2.0", "method": method });
        let _ = self.lines.send(line.to_string());
    }
}

/// How a request got no result.
enum Unanswered {
    /// It never reached a server: nothing ran.
    NotSent,
    /// The server answered an error: its words, and whether it says the
    /// request was not taken, so nothing ran.
    Failed(String, bool),
    /// The server ended before it answered.
    Ended,
    /// It did not answer in time.
    Late,
}

/// One message a server said: an answer goes to who asked; a request of
/// its own is answered, `ping` with nothing and any other as a method
/// the engine has not; a notification is let go.
fn hear(message: Value, waiting: &Asked, answers: &mpsc::UnboundedSender<String>) {
    let id = message.get("id").filter(|id| !id.is_null());
    match (id, message.get("method").and_then(Value::as_str)) {
        (Some(id), Some(method)) => {
            let answer = match method {
                "ping" => json!({ "jsonrpc": "2.0", "id": id, "result": {} }),
                _ => json!({ "jsonrpc": "2.0", "id": id, "error": {
                    "code": -32601, "message": format!("Banda has no {method}."),
                } }),
            };
            let _ = answers.send(answer.to_string());
        }
        (Some(id), None) => {
            let Some(waits) = (id.as_u64()).and_then(|id| waiting.lock().unwrap().remove(&id))
            else {
                return;
            };
            let answer = match message.get("error") {
                Some(error) => Err(serde_json::from_value(error.clone()).unwrap_or(Failed {
                    code: 0,
                    message: error.to_string(),
                })),
                None => Ok(message.get("result").cloned().unwrap_or(Value::Null)),
            };
            let _ = waits.send(answer);
        }
        (None, _) => {}
    }
}

/// A request that waits for its answer, until it is dropped.
struct Waits<'a>(&'a Asked, u64);

impl Drop for Waits<'_> {
    fn drop(&mut self) {
        self.0.lock().unwrap().remove(&self.1);
    }
}

/// One App's MCP server, started when first asked.
pub(crate) struct Server {
    app: String,
    program: folder::Server,
    /// The copy of the App's folder: where it starts.
    copy: PathBuf,
    running: tokio::sync::Mutex<Option<Arc<Running>>>,
    pub answers_within: Duration,
}

impl Server {
    pub fn new(app: &str, program: folder::Server, copy: &Path) -> Server {
        Server {
            app: app.to_owned(),
            program,
            copy: copy.to_owned(),
            running: Default::default(),
            answers_within: TOOL_WITHIN,
        }
    }

    fn unavailable(&self, why: impl std::fmt::Display) -> Refusal {
        Refusal::app_unavailable(format!("{}'s MCP server does not run. {why}", self.app))
    }

    /// The server that runs, started now when none does.
    async fn running(&self, environment: &dyn Environment) -> Result<Arc<Running>, Refusal> {
        let mut running = self.running.lock().await;
        if let Some(runs) = running.as_ref().filter(|runs| !runs.ended()) {
            return Ok(runs.clone());
        }
        let started = Arc::new(self.start(environment).await?);
        *running = Some(started.clone());
        Ok(started)
    }

    /// Starts it behind the fence, as a worker is, in the App's copy, and
    /// greets it: the engine is a client with nothing but tools to ask
    /// for.
    async fn start(&self, environment: &dyn Environment) -> Result<Running, Refusal> {
        let holes = Holes {
            reads: vec![self.copy.clone()],
            ..Holes::default()
        };
        let folder::Server { command, args } = self.program.clone();
        let mut program = Program::worker(command, args, holes);
        program.cwd = Some(self.copy.clone());
        // A call carries no pass of Banda's.
        program.unset.push(banda_kernel::TOKEN_VARIABLE.to_owned());
        let started = environment
            .spawn(&program, Input::Piped)
            .map_err(|error| self.unavailable(format!("It did not start: {error}.")))?;
        let running = Running::of(started, &self.app)
            .ok_or_else(|| self.unavailable("It started with no pipes."))?;
        let greeting = json!({
            "protocolVersion": PROTOCOL,
            "capabilities": {},
            "clientInfo": { "name": "banda", "version": env!("CARGO_PKG_VERSION") },
        });
        if let Err(unanswered) = running.ask("initialize", greeting, READY_WITHIN).await {
            let why = match unanswered {
                Unanswered::Failed(message, _) => message,
                _ => running.last_said(),
            };
            return Err(self.unavailable(format!("It did not start: {why}")));
        }
        running.tell("notifications/initialized");
        Ok(running)
    }

    /// The tools it lists, started for it when it does not run. One with
    /// a name that cannot be a tool's is logged and left out.
    pub async fn tools(&self, environment: &dyn Environment) -> Result<Vec<Listed>, Refusal> {
        let running = self.running(environment).await?;
        let mut listed: Vec<Listed> = Vec::new();
        let mut cursor = None::<String>;
        for _ in 0..PAGES_MOST {
            let params = match &cursor {
                Some(cursor) => json!({ "cursor": cursor }),
                None => json!({}),
            };
            let page = match running.ask("tools/list", params, self.answers_within).await {
                Ok(page) => page,
                Err(Unanswered::Failed(message, _)) => {
                    return Err(self.unavailable(format!("It lists no tools: {message}")));
                }
                Err(_) => {
                    let said = running.last_said();
                    return Err(self.unavailable(format!("It lists no tools: {said}")));
                }
            };
            for tool in page["tools"].as_array().into_iter().flatten() {
                let name = tool["name"].as_str().unwrap_or_default();
                if !tool_name(name) || listed.iter().any(|had| had.name == name) {
                    tracing::warn!(app = self.app, name, "a tool of an MCP server is left out");
                    continue;
                }
                listed.push(Listed {
                    name: name.to_owned(),
                    description: tool["description"].as_str().unwrap_or_default().to_owned(),
                    schema: match &tool["inputSchema"] {
                        schema @ Value::Object(_) => schema.clone(),
                        _ => json!({ "type": "object", "properties": {} }),
                    },
                    reads: tool["annotations"]["readOnlyHint"] == json!(true),
                });
            }
            cursor = page["nextCursor"].as_str().map(str::to_owned);
            if cursor.is_none() {
                break;
            }
        }
        if cursor.is_some() {
            tracing::warn!(
                app = self.app,
                "an MCP server lists more than {PAGES_MOST} pages of tools: the rest are left out"
            );
        }
        Ok(listed)
    }

    /// Calls its `tool` with `arguments`, and answers what the tool said
    /// ([`answer`]).
    pub async fn call(
        &self,
        environment: &dyn Environment,
        tool: &str,
        arguments: Value,
    ) -> Result<Value, Refusal> {
        let running = self.running(environment).await?;
        let named = format!("{}.{tool}", self.app);
        let params = json!({ "name": tool, "arguments": arguments });
        let unanswered = |why: String| {
            Refusal::may_have_run(format!("{named} {why} What it did by then may be done."))
        };
        match running.ask("tools/call", params, self.answers_within).await {
            Ok(result) => answer(&named, result),
            Err(Unanswered::NotSent) => {
                let said = running.last_said();
                Err(self.unavailable(format!("It ended: {said}")))
            }
            // What the protocol refuses, as a tool it has not or
            // arguments that do not fit, ran nothing. Any other error may
            // come from a tool that ran and then broke.
            Err(Unanswered::Failed(message, true)) => {
                Err(Refusal::invalid(format!("{named}: {message}")))
            }
            Err(Unanswered::Failed(message, false)) => {
                Err(unanswered(format!("failed: {message}.")))
            }
            Err(Unanswered::Ended) => {
                let said = running.last_said();
                Err(unanswered(format!(
                    "got no answer: its server ended: {said}"
                )))
            }
            Err(Unanswered::Late) => {
                // Let go of: the next call starts another, and this one
                // is killed once its last call lets go of it.
                let mut runs = self.running.lock().await;
                if runs
                    .as_ref()
                    .is_some_and(|runs| Arc::ptr_eq(runs, &running))
                {
                    *runs = None;
                }
                let within = self.answers_within.as_secs();
                Err(unanswered(format!("did not answer in {within} s.")))
            }
        }
    }
}

/// What a tool's result is as a method's answer: its text, as it is; with
/// the pictures it holds, when it holds any, as `banda mcp` gives them on
/// (`{ text, pictures }`). A result that says it is an error is a refusal
/// in the tool's words: what it did before it failed may be done.
fn answer(named: &str, result: Value) -> Result<Value, Refusal> {
    let mut texts = Vec::new();
    let mut pictures = Vec::new();
    for item in result["content"].as_array().into_iter().flatten() {
        match item["type"].as_str() {
            Some("text") => texts.extend(item["text"].as_str().map(str::to_owned)),
            Some("image") => match (item["data"].as_str(), item["mimeType"].as_str()) {
                (Some(data), Some(mime)) => pictures.push(json!({ "data": data, "mime": mime })),
                _ => texts.push("(A picture of the answer did not read.)".to_owned()),
            },
            Some("resource_link") => texts.extend(item["uri"].as_str().map(str::to_owned)),
            Some("resource") => {
                let resource = &item["resource"];
                let text = resource["text"].as_str().or(resource["uri"].as_str());
                texts.extend(text.map(str::to_owned));
            }
            other => texts.push(format!(
                "(A part of the answer is {}, which Banda does not carry yet.)",
                other.unwrap_or("of no kind")
            )),
        }
    }
    // A server that answers data alone says it as structured content.
    if texts.is_empty()
        && let Some(data) = result
            .get("structuredContent")
            .filter(|data| !data.is_null())
    {
        texts.push(data.to_string());
    }
    let text = texts.join("\n");
    if result["isError"] == json!(true) {
        return Err(Refusal::may_have_run(format!("{named} failed: {text}")));
    }
    if pictures.is_empty() {
        return Ok(Value::String(text));
    }
    let mut answer = Map::new();
    answer.insert("text".to_owned(), Value::String(text));
    answer.insert("pictures".to_owned(), Value::Array(pictures));
    Ok(Value::Object(answer))
}

/// The tools the server of `app`, whose copy is `copy`, lists: it is
/// started for it, and let go of. As an App is installed, before the
/// engine takes it.
pub(crate) async fn listed(
    app: &folder::Folder,
    copy: &Path,
    environment: &dyn Environment,
) -> Result<Vec<Listed>, Refusal> {
    match &app.mcp {
        Some(program) => {
            Server::new(&app.id, program.clone(), copy)
                .tools(environment)
                .await
        }
        None => Ok(Vec::new()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use banda_kernel::Code;

    #[test]
    fn a_tools_result_is_its_text_its_pictures_or_its_refusal() {
        let said = json!({ "content": [
            { "type": "text", "text": "one" }, { "type": "text", "text": "two" },
        ] });
        assert_eq!(answer("hub.read", said).unwrap(), json!("one\ntwo"));
        let seen = json!({ "content": [
            { "type": "text", "text": "A chart." },
            { "type": "image", "data": "aGk=", "mimeType": "image/png" },
        ] });
        assert_eq!(
            answer("hub.chart", seen).unwrap(),
            json!({ "text": "A chart.", "pictures": [{ "data": "aGk=", "mime": "image/png" }] })
        );
        let data = json!({ "content": [], "structuredContent": { "rooms": 2 } });
        assert_eq!(answer("hub.rooms", data).unwrap(), json!("{\"rooms\":2}"));
        let failed =
            json!({ "isError": true, "content": [{ "type": "text", "text": "No room." }] });
        let refused = answer("hub.read", failed).unwrap_err();
        assert_eq!(
            (refused.code, &*refused.message),
            (Code::MayHaveRun, "hub.read failed: No room.")
        );
    }

    #[test]
    fn a_tools_name_is_letters_digits_and_two_signs() {
        assert!(tool_name("read_room") && tool_name("list-rooms") && tool_name("Send2"));
        assert!(!tool_name("") && !tool_name("a.b") && !tool_name("a b"));
        assert!(!tool_name(&"a".repeat(65)));
    }
}
