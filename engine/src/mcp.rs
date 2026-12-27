//! `banda mcp`: how an Agent in a Thread reaches Banda (ADR 0019). The
//! agents module hands it to every session it opens, as a stdio MCP
//! server, with two variables:
//!
//! - `BANDA_TOKEN`: the session's pass. The engine knows from it which
//!   Thread's Agent calls, and keeps it in that Thread's Project: a call
//!   names no Project, and runs there.
//! - `BANDA_ENGINE`: where the engine's API listens.
//!
//! It is a pipe: MCP on stdio, one JSON-RPC message per line, and the
//! engine's API on the other side. Its tools are the engine's
//! (`projects.tools`, from the methods marked `tool`), read as it
//! connects, and two it answers itself: `skill`, from the Banda skill, as
//! `banda skill` does, and `follow`, a page of the Project's log
//! ([`follow`]). The engine's tools change as an App is installed or
//! removed (ADR 0126, decision 5): `banda mcp` hears the engine's list of
//! Apps change (`machine.apps`), reads the tools again, and tells its
//! client `notifications/tools/list_changed`.
//!
//! Calls are answered as they come (ADR 0173, decision 3). Every call of a
//! session goes over one connection, in the order it came, since the
//! engine keeps the order of those it must by connection; each answer is
//! said as the engine ends it. So calls sent together are answered as each
//! ends, `initialize` and `ping` at once, and a slow tool, as one that
//! waits for a page, holds no other. The tools are read again on that
//! connection as they change, so no call leaves it for another. A call its
//! client cancels (`notifications/cancelled`) is let go: it gets no
//! answer and is not sent again, and what the engine began is not undone.
//! So is what waits as its client says `initialize` again. Once stdin
//! closes, the calls begun are still answered.
//!
//! Each tool call carries a command ID that comes from this session of
//! `banda mcp` and the request's ID (ADR 0082, decision 4). A tool whose
//! method is a command keeps a receipt under it: a request sent again, by
//! its client or by `banda mcp` as it connects again to an engine that
//! broke off, gets the first answer and runs nothing again. It is sent with
//! the same arguments, and the receipt keeps their hash: the same request
//! ID with other arguments or for another tool, which MCP forbids, is
//! refused as `conflict` and runs nothing. The commands that waited as
//! the engine broke off go first on the next connection, in the order they
//! were sent. Any other tool, a `call`, keeps no receipt, so `banda mcp`
//! never sends it again: one the engine broke off on is answered that it
//! may have run. Each tool's kind comes with the engine's tools, from its
//! line in `methods!`. A session ends as `banda mcp` does, or as its
//! client says `initialize` again: the next numbers its requests from one
//! again, and they get other IDs.
//!
//! A resend comes within seven days of the first send. Today that is a
//! convention of Banda's clients, which `banda mcp` keeps by sending again
//! at once, within its session. The host will check it: a command will
//! carry `not_after`, and past it the host will refuse it (ADR 0082,
//! decisions 4 and 16).
//!
//! A refused or malformed call is the tool's answer, marked as an error,
//! with what was wrong and that nothing was done. Only an engine that does
//! not answer is an error of the protocol.

mod follow;

use crate::Failure;
use crate::client::{Client, Pass};
use banda_agents::TOLD_VARIABLE;
use banda_kernel::api::EngineFrame;
use banda_kernel::{
    Code, CommandId, Does, ENGINE_VARIABLE, Kind, Picture, Refusal, TOKEN_VARIABLE, Tool,
};
use banda_skill::Reach;
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashMap, VecDeque};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::sync::mpsc;

/// The MCP versions it speaks, the newest first. Their messages are the
/// same for what it does.
const VERSIONS: &[&str] = &["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];
/// The version it answers a client that asks for one it does not speak.
const VERSION: &str = "2025-06-18";

const PARSE_ERROR: i64 = -32700;
const NO_REQUEST: i64 = -32600;
const NO_PARAMS: i64 = -32602;
const NO_METHOD: i64 = -32601;
const INTERNAL: i64 = -32603;

/// A JSON-RPC error: its code and its words.
type Error = (i64, String);

struct Mcp {
    /// Where the engine is asked ([`carry`]).
    asks: mpsc::UnboundedSender<Ask>,
    /// The requests that wait for the engine, each under a number of its
    /// own, with the ID its client gave it.
    waits: HashMap<u64, Value>,
    /// How many requests waited for the engine so far.
    asked: u64,
    /// Whether its client said `initialize`: none is told anything before.
    initialized: bool,
    /// What it says as its `instructions` ([`instructions`]).
    instructions: String,
    /// This session, new each time `banda mcp` starts and each time its
    /// client says `initialize`: what its tool calls' command IDs are
    /// derived from.
    session: String,
    /// Whether its client keeps every tool ([`whole`]).
    whole: bool,
}

/// What a request asks of the engine. Its answer comes as a
/// [`Said::Answer`] of the number it waits under.
enum Ask {
    /// `tools/list`, and whether its client keeps every tool ([`whole`]).
    Tools(u64, bool),
    /// `tools/call`.
    Call(u64, Call),
    /// Its client waits no more for the request of this number.
    Cancelled(u64),
}

/// One tool call, as its Agent made it.
struct Call {
    /// The name its Agent called the tool by.
    name: String,
    command: CommandId,
    arguments: Value,
    /// Whether its client keeps every tool ([`whole`]).
    whole: bool,
}

/// What [`carry`] says of the engine.
enum Said {
    /// The answer to the request that waits under this number.
    Answer(u64, Result<Value, Error>),
    /// The engine's tools changed, and were read again.
    Changed,
}

/// The engine, as every call of this `banda mcp` reaches it: over one
/// connection, made as it is first asked and again once it broke off.
struct Engine {
    pass: Pass,
    said: mpsc::UnboundedSender<Said>,
    link: Option<Link>,
    /// The calls sent and not answered, by the ID each went under, so in
    /// the order they were sent, each with its tool's kind.
    waiting: BTreeMap<u64, (Kind, Sent)>,
    /// The calls to send again on a new connection, before any other, in
    /// the order they were first sent.
    again: VecDeque<Sent>,
    /// The ID under which the tools are read again, while they are.
    reading: Option<u64>,
}

/// One connection, and the engine's tools as they were last read on it.
struct Link {
    client: Client,
    tools: Vec<Tool>,
}

/// A tool call on its way to the engine.
struct Sent {
    /// The number its request waits under.
    request: u64,
    call: Call,
    /// How the connection broke off on it, once one did: it is sent again
    /// once only.
    broke: Option<String>,
}

/// Carries a session's calls to the engine, one after another as they
/// were asked, and says each answer as the engine ends it, in whatever
/// order it does. It alone holds the connection, so the order the engine
/// keeps by connection is the order the calls came in: after a
/// connection broke off, what waited goes first on the next, as it was
/// sent. It ends as nothing asks any more.
async fn carry(
    pass: Pass,
    mut asks: mpsc::UnboundedReceiver<Ask>,
    mut changed: mpsc::UnboundedReceiver<()>,
    said: mpsc::UnboundedSender<Said>,
) {
    let mut engine = Engine {
        pass,
        said,
        link: None,
        waiting: BTreeMap::new(),
        again: VecDeque::new(),
        reading: None,
    };
    loop {
        if let Some(sent) = engine.again.pop_front() {
            engine.send(sent).await;
            continue;
        }
        tokio::select! {
            ask = asks.recv() => match ask {
                Some(Ask::Tools(request, whole)) => engine.list(request, whole).await,
                Some(Ask::Call(request, call)) if call.name == follow::NAME => {
                    engine.follow(request, call);
                }
                Some(Ask::Call(request, call)) => {
                    let broke = None;
                    engine.send(Sent { request, call, broke }).await;
                }
                // What the engine began is not undone, but nothing sends
                // it again, and its answer goes to no one.
                Some(Ask::Cancelled(request)) => {
                    engine.waiting.retain(|_, (_, sent)| sent.request != request);
                }
                None => return,
            },
            Some(()) = changed.recv() => engine.changed().await,
            frame = engine.heard() => engine.hear(frame),
        }
    }
}

impl Engine {
    /// The connection, made now if there is none: the tools are read as
    /// it is made.
    async fn link(&mut self) -> Result<&mut Link, Failure> {
        match &mut self.link {
            Some(link) => Ok(link),
            none => {
                let mut client = Client::connect_as(&self.pass).await?;
                let tools = client
                    .ask("projects.tools", None, CommandId::new(), Value::Null)
                    .await?;
                let tools = serde_json::from_value(tools).map_err(Failure::broken)?;
                Ok(none.insert(Link { client, tools }))
            }
        }
    }

    fn answer(&self, request: u64, answer: Result<Value, Error>) {
        let _ = self.said.send(Said::Answer(request, answer));
    }

    /// The engine's tools and `skill`, as MCP lists them.
    async fn list(&mut self, request: u64, whole: bool) {
        let listed = self.link().await.map(|link| {
            let own = [follow::tool(), skill_tool()];
            // What an Agent does seldom is a command of `banda`, and no
            // tool here (ADR 0173, decision 4), but for a client that
            // keeps them all.
            let every = link.tools.iter().chain(&own);
            let listed = every.filter(|tool| whole || !tool.seldom).map(listing);
            json!({ "tools": listed.collect::<Vec<_>>() })
        });
        self.answer(request, listed.map_err(|broke| (INTERNAL, broke.words())));
    }

    /// Answers `follow` beside the calls, on a connection of its own. It
    /// only reads, so one that broke off is asked again by its Agent.
    fn follow(&self, request: u64, call: Call) {
        if !call.whole {
            return self.answer(request, Ok(left(follow::NAME)));
        }
        let (pass, said) = (self.pass.clone(), self.said.clone());
        tokio::spawn(async move {
            let answer = match follow::read(&pass, call.arguments).await {
                Ok(page) => Ok(answered(page)),
                Err(Failure::Refused(refusal)) => Ok(refused(&refusal)),
                Err(broke) => Err((INTERNAL, broke.words())),
            };
            let _ = said.send(Said::Answer(request, answer));
        });
    }

    /// Sends one tool call in the Project of the pass, to wait for its
    /// answer: to the tool of its name as the connection it goes on lists
    /// it. A tool Banda has not is answered at once. One sent again, that
    /// no engine answers or that has its tool no more, is told how the
    /// connection broke off on it first.
    async fn send(&mut self, mut sent: Sent) {
        let link = match self.link().await {
            Ok(link) => link,
            Err(broke) => {
                let words = sent.broke.unwrap_or_else(|| broke.words());
                return self.answer(sent.request, Err((INTERNAL, words)));
            }
        };
        let Some(tool) = named(&link.tools, &sent.call.name) else {
            let answer = match sent.broke {
                Some(first) => Err((INTERNAL, first)),
                None => {
                    let name = &sent.call.name;
                    let text = format!("Banda has no tool \"{name}\". Nothing was done.");
                    Ok(said(text, true))
                }
            };
            return self.answer(sent.request, answer);
        };
        if tool.seldom && !sent.call.whole {
            // One sent again was a tool as it first went: it may have run.
            let answer = match sent.broke {
                Some(first) => Err((INTERNAL, first)),
                None => Ok(left(&tool.name)),
            };
            return self.answer(sent.request, answer);
        }
        let kind = tool.kind;
        // Only a command may go again, so only it keeps what it carried.
        let arguments = match kind {
            Kind::Command => sent.call.arguments.clone(),
            _ => sent.call.arguments.take(),
        };
        let went = (link.client).asked(&tool.method, None, sent.call.command, arguments);
        match went.await {
            Ok(id) => {
                self.waiting.insert(id, (kind, sent));
            }
            // A write that failed may still have reached the engine.
            Err(broke) => self.broke(&broke.words(), Some((kind, sent))),
        }
    }

    /// The connection broke off. A call that waited whose method is a
    /// command is sent again on the next, under the same ID: its receipt
    /// makes what ran before run nothing again. Any other keeps no
    /// receipt, so it is not sent again: its Agent is told that it may
    /// have run, and decides. So with `last`, the call it broke off under.
    /// A command sent again already is told how the connection broke off
    /// on it first.
    fn broke(&mut self, words: &str, last: Option<(Kind, Sent)>) {
        self.link = None;
        if self.reading.take().is_some() {
            let _ = self.said.send(Said::Changed);
        }
        let waited = std::mem::take(&mut self.waiting).into_values();
        for (kind, mut sent) in waited.chain(last) {
            if kind != Kind::Command {
                self.answer(sent.request, Ok(cut_short(&sent.call.name, words)));
            } else if let Some(first) = sent.broke.take() {
                self.answer(sent.request, Err((INTERNAL, first)));
            } else {
                sent.broke = Some(words.to_owned());
                self.again.push_back(sent);
            }
        }
    }

    /// The Apps the engine runs changed, so its tools did: they are read
    /// again on the connection there is, beside its calls, and with none
    /// as the next is made.
    async fn changed(&mut self) {
        let Some(link) = &mut self.link else {
            let _ = self.said.send(Said::Changed);
            return;
        };
        let read = (link.client).asked("projects.tools", None, CommandId::new(), Value::Null);
        match read.await {
            Ok(id) => self.reading = Some(id),
            Err(broke) => {
                self.reading = None;
                self.broke(&broke.words(), None);
                let _ = self.said.send(Said::Changed);
            }
        }
    }

    /// The engine's next frame. With no connection, none comes.
    async fn heard(&mut self) -> Result<EngineFrame, Failure> {
        match &mut self.link {
            Some(link) => link.client.heard().await,
            None => std::future::pending().await,
        }
    }

    /// Gives an answer to the call it is of, a refusal among them, as MCP
    /// says it.
    fn hear(&mut self, frame: Result<EngineFrame, Failure>) {
        let (id, ok, error) = match frame {
            Ok(EngineFrame::Result { id, ok, error, .. }) => (id, ok, error),
            Ok(_) => return,
            Err(broke) => return self.broke(&broke.words(), None),
        };
        if self.reading == Some(id) {
            self.reading = None;
            // A read the engine refuses leaves the tools as they were.
            let tools = ok.and_then(|tools| serde_json::from_value(tools).ok());
            if let (Some(link), Some(tools)) = (&mut self.link, tools) {
                link.tools = tools;
            }
            let _ = self.said.send(Said::Changed);
        } else if let Some((_, sent)) = self.waiting.remove(&id) {
            let answer = match error {
                Some(refusal) => refused(&refusal),
                None => answered(ok.unwrap_or(Value::Null)),
            };
            self.answer(sent.request, Ok(answer));
        }
    }
}

/// Answers MCP on stdin and stdout until stdin closes.
pub async fn serve(prompted: bool) -> Result<(), Failure> {
    let pass = Pass::from_env().ok().flatten().ok_or_else(|| {
        Failure::broken(format!(
            "banda mcp needs {TOKEN_VARIABLE} and {ENGINE_VARIABLE}: the agents module sets them for a Task's session."
        ))
    })?;
    let changed = changes(pass.clone());
    let instructions = instructions(prompted, std::env::var(TOLD_VARIABLE).ok());
    let (mcp, said) = Mcp::new(pass, changed, instructions);
    let lines = BufReader::new(tokio::io::stdin());
    speak(mcp, said, lines, tokio::io::stdout()).await
}

/// Speaks MCP on `lines` and `out` until `lines` ends and every call
/// begun is answered. A request that asks the engine waits for `said`,
/// so the next message is read meanwhile: calls sent together are
/// answered as each ends, and `ping` at once.
async fn speak(
    mut mcp: Mcp,
    mut said: mpsc::UnboundedReceiver<Said>,
    lines: impl tokio::io::AsyncBufRead + Unpin,
    mut out: impl tokio::io::AsyncWrite + Unpin,
) -> Result<(), Failure> {
    let mut lines = lines.lines();
    let mut open = true;
    while open || !mcp.waits.is_empty() {
        let told = tokio::select! {
            line = lines.next_line(), if open => match line.map_err(Failure::broken)? {
                None => {
                    open = false;
                    None
                }
                Some(line) if line.trim().is_empty() => None,
                Some(line) => match serde_json::from_str::<Value>(&line) {
                    Ok(message) => mcp.hear(message),
                    Err(error) => Some(reply(Value::Null, Err((PARSE_ERROR, error.to_string())))),
                },
            },
            said = said.recv() => match said {
                // One let go meanwhile waits no more, and is not answered.
                Some(Said::Answer(request, answer)) => {
                    mcp.waits.remove(&request).map(|id| reply(id, answer))
                }
                Some(Said::Changed) => mcp.initialized.then(|| {
                    json!({ "jsonrpc": "2.0", "method": "notifications/tools/list_changed" })
                }),
                None => return Err(Failure::broken("banda mcp stopped carrying calls.")),
            },
        };
        if let Some(told) = told {
            say(&mut out, &told).await?;
        }
    }
    Ok(())
}

/// Writes one message, a line.
async fn say(
    out: &mut (impl tokio::io::AsyncWrite + Unpin),
    message: &Value,
) -> Result<(), Failure> {
    out.write_all(format!("{message}\n").as_bytes())
        .await
        .map_err(Failure::broken)?;
    out.flush().await.map_err(Failure::broken)
}

/// Says once each time the Apps the engine runs changed, so its tools did:
/// heard on a connection of its own, beside the one the calls go on. An
/// engine heard again after it broke off counts as changed, as it may be
/// another build. One with no `machine.apps`, an older engine, says
/// nothing, and the tools stay as they were read.
fn changes(pass: Pass) -> mpsc::UnboundedReceiver<()> {
    const AGAIN_AFTER: std::time::Duration = std::time::Duration::from_secs(2);
    let (say, hears) = mpsc::unbounded_channel();
    tokio::spawn(async move {
        let (mut heard_before, mut opened) = (false, false);
        loop {
            let mut client = match Client::connect_as(&pass).await {
                Ok(client) => client,
                // Its pass is over: so is its session. One full for now,
                // or that says what only a newer banda knows, is asked
                // again, as one that does not answer.
                Err(Failure::Refused(refusal))
                    if !matches!(refusal.code, Code::Busy | Code::Unknown(_)) =>
                {
                    return;
                }
                Err(_) => {
                    tokio::time::sleep(AGAIN_AFTER).await;
                    continue;
                }
            };
            let Ok(stream) = client.stream("machine.apps").await else {
                tokio::time::sleep(AGAIN_AFTER).await;
                continue;
            };
            // The first piece says how it is now: nothing changed yet,
            // unless the engine was heard before.
            let mut first = !heard_before;
            loop {
                match client.heard().await {
                    Ok(EngineFrame::Piece { stream: of, .. }) if of == stream => {
                        if !std::mem::take(&mut first) && say.send(()).is_err() {
                            return;
                        }
                        heard_before = true;
                    }
                    Ok(EngineFrame::Result {
                        id, ok: Some(_), ..
                    }) if id == stream => {
                        opened = true;
                    }
                    Ok(EngineFrame::Result {
                        id,
                        error: Some(refusal),
                        ..
                    }) if id == stream => match refusal.code {
                        // It was the last Person's turn that opened it, or
                        // who that is was not read in time: it is opened
                        // again. So is one refused now that was not before,
                        // as the Person whose turn ran last is no member any
                        // more.
                        Code::Busy => break,
                        Code::Forbidden if opened => break,
                        // This engine says no changes.
                        _ => return,
                    },
                    Ok(EngineFrame::Ended { stream: of }) if of == stream => return,
                    Ok(_) => {}
                    Err(_) => break,
                }
            }
            tokio::time::sleep(AGAIN_AFTER).await;
        }
    });
    hears
}

fn reply(id: Value, answer: Result<Value, Error>) -> Value {
    match answer {
        Ok(result) => json!({ "jsonrpc": "2.0", "id": id, "result": result }),
        Err((code, message)) => {
            json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } })
        }
    }
}

impl Mcp {
    /// A `banda mcp` that reaches the engine with `pass` and hears its
    /// Apps change on `changed`, and what the engine says to it.
    fn new(
        pass: Pass,
        changed: mpsc::UnboundedReceiver<()>,
        instructions: String,
    ) -> (Mcp, mpsc::UnboundedReceiver<Said>) {
        let (asks, asked) = mpsc::unbounded_channel();
        let (says, said) = mpsc::unbounded_channel();
        tokio::spawn(carry(pass, asked, changed, says));
        let mcp = Mcp {
            asks,
            waits: HashMap::new(),
            asked: 0,
            initialized: false,
            instructions,
            session: new_session(),
            whole: false,
        };
        (mcp, said)
    }

    /// What one message is answered at once: nothing for a notification,
    /// or an answer, since it asks its client nothing, and nothing yet
    /// for a request that waits for the engine. A request its client
    /// waits no more for (`notifications/cancelled`) is let go and gets
    /// no answer: what the engine began is not undone.
    fn hear(&mut self, mut message: Value) -> Option<Value> {
        // What is no request is told so under its ID, where no answer
        // would leave its client waiting. A batch is none: MCP has had
        // none since 2025-06-18, and no client of Banda's sends one. Each
        // request of it is answered so, as a batch is answered.
        let no_request = |id: Value, words: &str| reply(id, Err((NO_REQUEST, words.into())));
        if let Value::Array(batch) = &message {
            let words = "banda mcp takes one message a line, not a batch of them.";
            let ids = batch.iter().filter_map(|message| message.get("id"));
            let told: Vec<_> = ids.map(|id| no_request(id.clone(), words)).collect();
            return Some(if told.is_empty() {
                no_request(Value::Null, words)
            } else {
                Value::Array(told)
            });
        }
        let mut params = message.get_mut("params").map_or(Value::Null, Value::take);
        let Some(method) = message.get("method").and_then(Value::as_str) else {
            // An answer to what it never asked is passed over.
            if message.get("result").or(message.get("error")).is_some() {
                return None;
            }
            let id = message.get("id").cloned()?;
            return Some(no_request(id, "A request names its `method`, a string."));
        };
        if method == "notifications/cancelled" {
            let request = params.get("requestId")?;
            self.let_go(|id| id == request);
            return None;
        }
        let id = message.get("id").cloned()?;
        let answer = match method {
            "initialize" => {
                // The session before asked what still waits: not this one.
                self.let_go(|_| true);
                self.session = new_session();
                self.initialized = true;
                self.whole = whole(&params);
                Ok(initialize(&params, &self.instructions))
            }
            "ping" => Ok(json!({})),
            "tools/list" => {
                let whole = self.whole;
                return self.ask(id, |request| Ask::Tools(request, whole));
            }
            "tools/call" => {
                // A tool is named by the client, so a call with no name
                // is its error. What the Agent wrote wrong is the tool's
                // answer, which the Agent reads.
                let named = params["name"]
                    .as_str()
                    .filter(|name| !name.trim().is_empty());
                let Some(name) = named.map(str::to_owned) else {
                    let words = "tools/call names its tool: `name`, a string.";
                    return Some(reply(id, Err((NO_PARAMS, words.into()))));
                };
                let arguments = match params.get_mut("arguments").map(Value::take) {
                    None | Some(Value::Null) => json!({}),
                    Some(arguments) if arguments.is_object() => arguments,
                    Some(_) => {
                        let text = format!(
                            "{name} takes its `arguments` as an object: not as a list, \
                             nor as an object's JSON in a string. Nothing was done."
                        );
                        return Some(reply(id, Ok(said(text, true))));
                    }
                };
                if name != "skill" {
                    // The command request `id` of this session makes.
                    let command = command_id(&self.session, &id);
                    let call = Call {
                        name,
                        command,
                        arguments,
                        whole: self.whole,
                    };
                    return self.ask(id, |request| Ask::Call(request, call));
                }
                Ok(skill(&arguments))
            }
            _ => Err((NO_METHOD, format!("banda mcp has no method {method}."))),
        };
        Some(reply(id, answer))
    }

    /// Lets go the requests that wait whose ID is one of `these`: none
    /// is answered, and the engine is sent none of them again.
    fn let_go(&mut self, these: impl Fn(&Value) -> bool) {
        let asks = &self.asks;
        self.waits.retain(|request, id| {
            let gone = these(id);
            if gone {
                let _ = asks.send(Ask::Cancelled(*request));
            }
            !gone
        });
    }

    /// Asks the engine for the request `id`, which waits for its answer.
    fn ask(&mut self, id: Value, ask: impl FnOnce(u64) -> Ask) -> Option<Value> {
        self.asked += 1;
        self.waits.insert(self.asked, id);
        let _ = self.asks.send(ask(self.asked));
        None
    }
}

/// A session of `banda mcp`: its tool calls' commands are its own.
fn new_session() -> String {
    uuid::Uuid::now_v7().to_string()
}

/// The command ID of request `id` in `session`. A JSON-RPC ID is a number
/// or a string, and `7` and `"7"` are two requests. Any other, such as
/// `null`, which MCP forbids, makes a command of its own each time. The ID
/// names the request, not what it asks: the kernel's receipt holds the
/// tool's method and a hash of its arguments, so a reused ID never gets
/// another call's answer.
fn command_id(session: &str, id: &Value) -> CommandId {
    let integer = id.as_i64().is_some() || id.as_u64().is_some();
    if integer || id.is_string() {
        CommandId::derive(session, &id.to_string())
    } else {
        CommandId::new()
    }
}

/// What `banda mcp` says as its `instructions` (ADR 0165, decision 2):
/// to a session that took Banda's facts as its system prompt, only what
/// Banda is; to another, the brief, then what the engine `told` it of the
/// session's Task in `BANDA_TOLD`: where it is, its Person's words and
/// theirs for its Project.
fn instructions(prompted: bool, told: Option<String>) -> String {
    if prompted {
        return banda_skill::pointer().to_owned();
    }
    match told {
        Some(told) => format!("{}\n{}", banda_skill::brief(), told.trim_end()),
        None => banda_skill::brief().to_owned(),
    }
}

fn initialize(params: &Value, instructions: &str) -> Value {
    let asked = params["protocolVersion"].as_str();
    let version = asked.filter(|v| VERSIONS.contains(v)).unwrap_or(VERSION);
    json!({
        "protocolVersion": version,
        "capabilities": { "tools": { "listChanged": true } },
        "serverInfo": { "name": "banda", "version": env!("BANDA_VERSION") },
        "instructions": instructions,
    })
}

/// What a tool answered, as MCP says it: a text, as a page's tree, as it
/// is; the `pictures` an answer holds as images, after the rest of it.
fn answered(answer: Value) -> Value {
    let mut answer = match answer {
        Value::String(text) => return said(text, false),
        answer => answer,
    };
    let pictures = answer
        .as_object_mut()
        .and_then(|fields| fields.remove("pictures"))
        .and_then(|pictures| serde_json::from_value::<Vec<Picture>>(pictures).ok())
        .unwrap_or_default();
    let mut content = vec![json!({ "type": "text", "text": answer.to_string() })];
    content.extend(
        pictures.into_iter().map(
            |picture| json!({ "type": "image", "data": picture.data, "mimeType": picture.mime }),
        ),
    );
    json!({ "content": content, "isError": false })
}

/// A tool's answer: one text.
fn said(text: String, error: bool) -> Value {
    json!({ "content": [{ "type": "text", "text": text }], "isError": error })
}

fn refused(refusal: &Refusal) -> Value {
    // One that may have run, as a window that answered late, says so
    // itself; of a code this banda does not know, it cannot say.
    let nothing = match refusal.code {
        Code::MayHaveRun | Code::Unknown(_) => "",
        _ => " Nothing was done.",
    };
    let text = format!("Refused ({}): {}{nothing}", refusal.code, refusal.message);
    said(text, true)
}

/// The tool an Agent calls as `name`: the one of that name, or else one
/// that had it (ADR 0138, decision 5).
fn named<'a>(tools: &'a [Tool], name: &str) -> Option<&'a Tool> {
    let had = |tool: &&Tool| tool.was.iter().any(|was| was == name);
    (tools.iter().find(|tool| tool.name == name)).or_else(|| tools.iter().find(had))
}

/// The answer to a call by the name of a tool that left for the CLI: the
/// command that does it now (ADR 0173, decision 4).
/// Whether the client that said `initialize` with `params` keeps every
/// tool, those an Agent does seldom too. Codex does: its sandbox lets its
/// shell open no socket, so a command of `banda` reaches no engine there
/// without its Person's leave, and it loads a tool's definition only as it
/// looks for one, so a long list costs its session nothing.
fn whole(params: &Value) -> bool {
    let name = params["clientInfo"]["name"].as_str().unwrap_or_default();
    name.starts_with("codex")
}

fn left(name: &str) -> Value {
    let text = format!(
        "{name} is a command of `banda` now, and no tool: run `banda {name} --help` in your \
         shell for its flags, then `banda {name}` with them. Nothing was done. If `banda` is \
         read-only in your shell and you need to make a change, ask the Person to make it."
    );
    said(text, true)
}

/// The answer to a tool call the engine broke off on, when its method is
/// not a command: with no receipt to answer a resend from, it was not sent
/// again, and its Agent looks before it asks again.
fn cut_short(name: &str, broke: &str) -> Value {
    said(crate::said::may_have_run(name, broke), true)
}

/// A tool as MCP lists it. What it says of the tool comes from its line
/// in `methods!` (ADR 0173, decisions 1 and 2): one whose method reads is
/// `readOnlyHint`, which a client may plan by, as running it beside
/// others. One whose line says `harmless` neither destroys nor reaches the
/// open world (ADR 0219): MCP takes both of a tool that says nothing, and
/// Codex then has its reviewer judge each call. One the brief names ([`banda_skill::names`]), as `plan`, is
/// kept loaded (Claude Code's `anthropic/alwaysLoad`; #2418, M3): a client that puts
/// off the tools' definitions would else look up, in every Task, what
/// Banda asks of every Task.
fn listing(tool: &Tool) -> Value {
    let mut listed = json!({
        "name": tool.name,
        "description": tool.description,
        "inputSchema": tool.schema,
    });
    if tool.does == Does::Read {
        listed["annotations"] = json!({ "readOnlyHint": true });
    } else if tool.harmless {
        listed["annotations"] = json!({ "destructiveHint": false, "openWorldHint": false });
    }
    if banda_skill::names(&tool.name) {
        listed["_meta"] = json!({ "anthropic/alwaysLoad": true });
    }
    listed
}

/// `skill`, answered by `banda mcp` from the Banda skill.
fn skill_tool() -> Tool {
    Tool {
        name: "skill".into(),
        method: String::new(),
        kind: Kind::Call,
        does: Does::Read,
        description: "A topic of the Banda skill: how to work in Banda and change it for the \
                      Person. With no topic, the skill's core, which lists the topics."
            .into(),
        schema: json!({
            "type": "object",
            "properties": {
                "topic": { "type": "string", "description": "The topic's name, as the list says it." }
            },
        }),
        was: Vec::new(),
        seldom: false,
        harmless: false,
    }
}

fn skill(arguments: &Value) -> Value {
    match banda_skill::read(arguments["topic"].as_str(), Reach::Tool) {
        Ok(text) => said(text, false),
        Err(words) => said(format!("{words}\nNothing was done."), true),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use banda_kernel::api::ClientFrame;
    use futures::{SinkExt, StreamExt};
    use tokio_tungstenite::tungstenite::Message;

    /// Whether a refused call did nothing is said only where it is known:
    /// a newer engine's code says nothing of it here (#3588).
    #[test]
    fn a_refusal_says_nothing_was_done_only_where_it_is_known() {
        let text = |code| {
            let said = refused(&Refusal::new(code, "No."));
            said["content"][0]["text"].as_str().unwrap().to_owned()
        };
        let known = text(Code::Conflict);
        assert_eq!(known, "Refused (conflict): No. Nothing was done.");
        let newer = text(Code::Unknown("asleep".to_owned()));
        assert_eq!(newer, "Refused (asleep): No.");
        assert_eq!(text(Code::MayHaveRun), "Refused (may_have_run): No.");
    }

    #[test]
    fn a_tool_answers_to_the_name_it_had_unless_another_has_it_now() {
        let tool = |name: &str, was: &[&str]| {
            let tool = json!({ "name": name, "method": format!("a.{name}"), "description": "", "schema": {}, "was": was });
            serde_json::from_value::<Tool>(tool).unwrap()
        };
        let tools = [tool("tasks", &["threads"]), tool("read", &[])];
        assert_eq!(named(&tools, "tasks").unwrap().name, "tasks");
        assert_eq!(named(&tools, "threads").unwrap().name, "tasks");
        assert!(named(&tools, "thread").is_none());
        let taken = [tool("tasks", &["threads"]), tool("threads", &[])];
        assert_eq!(named(&taken, "threads").unwrap().name, "threads");
    }

    #[test]
    fn a_tool_is_listed_with_what_its_line_says_it_does() {
        let said = |name: &str, does: Option<&str>, harmless: bool| {
            let mut tool = json!({ "name": name, "method": "a.b", "description": "",
                "schema": {}, "harmless": harmless });
            if let Some(does) = does {
                tool["does"] = json!(does);
            }
            listing(&serde_json::from_value::<Tool>(tool).unwrap())
        };
        let tool = |name: &str, does: Option<&str>| said(name, does, false);
        let reads = json!({ "readOnlyHint": true });
        assert_eq!(tool("tasks", Some("read"))["annotations"], reads);
        // One that acts says nothing, and so does one of an older engine,
        // which says not what its tools do.
        for acts in [tool("send", Some("act")), tool("old", None)] {
            assert_eq!((acts.get("annotations"), acts.get("_meta")), (None, None));
        }
        // One that does no harm says so, and only that it reads where it
        // reads.
        let harmless = json!({ "destructiveHint": false, "openWorldHint": false });
        assert_eq!(said("ask", Some("act"), true)["annotations"], harmless);
        assert_eq!(said("tasks", Some("read"), true)["annotations"], reads);
        // What the brief names is kept loaded, whatever it does.
        let kept = json!({ "anthropic/alwaysLoad": true });
        assert_eq!(tool("plan", Some("act"))["_meta"], kept);
        let skill = listing(&skill_tool());
        assert_eq!((&skill["annotations"], &skill["_meta"]), (&reads, &kept));
    }

    #[test]
    fn an_answer_says_its_text_and_shows_its_pictures() {
        assert_eq!(answered(json!("- a tree")), said("- a tree".into(), false));
        assert_eq!(
            answered(json!({ "height": 3 })),
            said(r#"{"height":3}"#.into(), false)
        );
        let shown = answered(json!({
            "height": 3,
            "pictures": [{ "mime": "image/png", "data": "iVBO" }],
        }));
        assert_eq!(
            shown,
            json!({
                "content": [
                    { "type": "text", "text": r#"{"height":3}"# },
                    { "type": "image", "data": "iVBO", "mimeType": "image/png" },
                ],
                "isError": false,
            })
        );
    }

    #[test]
    fn a_request_is_one_command_by_its_id_as_json_says_it() {
        let session = new_session();
        let seven = command_id(&session, &json!(7));
        assert_eq!(seven, command_id(&session, &json!(7)), "sent again");
        assert_ne!(seven, command_id(&session, &json!("7")));
        // An ID MCP forbids collapses no two requests into one command.
        let null = command_id(&session, &Value::Null);
        assert_ne!(null, command_id(&session, &Value::Null));
        assert_ne!(
            command_id(&session, &json!(7.5)),
            command_id(&session, &json!(7.5))
        );
    }

    /// An engine that lists three tools: `send`, a command; `act`, a
    /// `call`; and `old`, with no kind, as an older engine lists one. It
    /// takes one call to them on each connection, one after another: it
    /// answers it with what `answers` says, or breaks off the connection at
    /// `None`. No engine listens after the last. It hands back the command
    /// each call carried.
    async fn engine(
        answers: Vec<Option<Value>>,
    ) -> (Pass, tokio::task::JoinHandle<Vec<CommandId>>) {
        let (listener, pass) = listening().await;
        let served = tokio::spawn(async move {
            let (mut listener, last) = (Some(listener), answers.len());
            let mut commands = vec![];
            for (n, answer) in answers.into_iter().enumerate() {
                let mut socket = accepted(listener.as_ref().unwrap()).await;
                if n + 1 == last {
                    listener = None;
                }
                while let Some(Ok(Message::Text(text))) = socket.next().await {
                    let Ok(ClientFrame::Call {
                        id,
                        method,
                        command,
                        ..
                    }) = serde_json::from_str(&text)
                    else {
                        continue;
                    };
                    if method == "projects.tools" {
                        socket.send(result(id, listed())).await.unwrap();
                        continue;
                    }
                    commands.push(command.unwrap());
                    if let Some(ok) = answer {
                        socket.send(result(id, ok)).await.unwrap();
                    }
                    break;
                }
            }
            commands
        });
        (pass, served)
    }

    type Socket = tokio_tungstenite::WebSocketStream<tokio::net::TcpStream>;

    /// Where a fake engine listens, and the pass that reaches it.
    async fn listening() -> (tokio::net::TcpListener, Pass) {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let engine = format!("ws://{}", listener.local_addr().unwrap());
        let token = "a pass".into();
        (listener, Pass { engine, token })
    }

    /// The next connection to a fake engine, after its hello.
    async fn accepted(listener: &tokio::net::TcpListener) -> Socket {
        let (stream, _) = listener.accept().await.unwrap();
        let mut socket = tokio_tungstenite::accept_async(stream).await.unwrap();
        socket.next().await.unwrap().unwrap();
        socket.send(framed(&welcome())).await.unwrap();
        socket
    }

    fn framed(frame: &EngineFrame) -> Message {
        Message::text(serde_json::to_string(frame).unwrap())
    }

    /// A fake engine's answer to the call `id`.
    fn result(id: u64, ok: Value) -> Message {
        framed(&EngineFrame::Result {
            id,
            ok: Some(ok),
            error: None,
            at: Some(1),
            as_of: None,
        })
    }

    /// A `banda mcp` whose engine `pass` names, with no App to change,
    /// and what the engine says to it.
    fn mcp(pass: Pass) -> (Mcp, mpsc::UnboundedReceiver<Said>) {
        let (_, changed) = mpsc::unbounded_channel();
        Mcp::new(pass, changed, String::new())
    }

    /// The next answer of the engine's, and the number it waited under.
    async fn next(said: &mut mpsc::UnboundedReceiver<Said>) -> (u64, Result<Value, Error>) {
        match soon(said.recv()).await {
            Some(Said::Answer(request, answer)) => (request, answer),
            _ => panic!("an answer"),
        }
    }

    /// One tool call, from its request to its answer.
    async fn called(pass: Pass, id: u64, params: Value) -> (Mcp, Result<Value, Error>) {
        let (mut mcp, mut said) = mcp(pass);
        assert_eq!(mcp.hear(asks(id, "tools/call", params)), None);
        let (_, answer) = next(&mut said).await;
        (mcp, answer)
    }

    /// What the fake engines say as a client says hello.
    fn welcome() -> EngineFrame {
        EngineFrame::Welcome {
            protocol: banda_kernel::devices::PROTOCOLS.max,
            engine: "fake".into(),
            modules: vec![],
            machine: None,
            boot: "a boot".into(),
            fence: None,
            named: None,
            version: None,
            build: None,
            channel: None,
            apps: vec![],
            door: None,
        }
    }

    /// The tools the fake engines list: `send`, a command; `act`, a
    /// `call`; and `old`, with no kind, as an older engine lists one.
    fn listed() -> Value {
        json!([
            { "name": "send", "method": "agents.send", "kind": "command", "description": "", "schema": {} },
            { "name": "act", "method": "browser.act", "kind": "call", "description": "", "schema": {} },
            { "name": "old", "method": "browser.old", "description": "", "schema": {} },
        ])
    }

    /// What a [`holding`] engine is told that ends its connection.
    const BREAK: &str = "(break)";

    /// An engine that holds every call it is sent and answers the one
    /// whose `text` it is told, with that text, whenever it is told:
    /// before the call came, or long after. Told [`BREAK`], it ends its
    /// connection with what it holds and takes the next. It says what
    /// reached it, in order: the connection's number, and a call's `text`
    /// or `tools` as the tools are read.
    async fn holding() -> (
        Pass,
        mpsc::UnboundedSender<&'static str>,
        mpsc::UnboundedReceiver<(usize, String)>,
    ) {
        let (listener, pass) = listening().await;
        let (release, mut released) = mpsc::unbounded_channel::<&'static str>();
        let (reached, reaches) = mpsc::unbounded_channel();
        tokio::spawn(async move {
            for connection in 1.. {
                let mut socket = accepted(&listener).await;
                let (mut held, mut free) = (HashMap::new(), Vec::new());
                'held: loop {
                    tokio::select! {
                        text = released.recv() => match text {
                            Some(BREAK) => break 'held,
                            Some(text) => free.push(text),
                            None => return,
                        },
                        frame = socket.next() => {
                            let Some(Ok(Message::Text(frame))) = frame else { break 'held };
                            let Ok(ClientFrame::Call { id, method, params, .. }) =
                                serde_json::from_str(&frame)
                            else {
                                continue;
                            };
                            if method == "projects.tools" {
                                let _ = reached.send((connection, "tools".to_owned()));
                                socket.send(result(id, listed())).await.unwrap();
                                continue;
                            }
                            let text = params["text"].as_str().unwrap().to_owned();
                            let _ = reached.send((connection, text.clone()));
                            held.insert(text, id);
                        }
                    }
                    for text in std::mem::take(&mut free) {
                        match held.remove(text) {
                            Some(id) => socket.send(result(id, json!(text))).await.unwrap(),
                            None => free.push(text),
                        }
                    }
                }
            }
        });
        (pass, release, reaches)
    }

    /// Waits for `what` no longer than a test may.
    async fn soon<T>(what: impl Future<Output = T>) -> T {
        let most = std::time::Duration::from_secs(10);
        tokio::time::timeout(most, what).await.expect("in time")
    }

    /// What reaches a [`holding`] engine next is `these`, in this order,
    /// on its connection of this number.
    async fn reached(
        reaches: &mut mpsc::UnboundedReceiver<(usize, String)>,
        connection: usize,
        these: &[&str],
    ) {
        for what in these {
            let next = soon(reaches.recv()).await.unwrap();
            assert_eq!(next, (connection, (*what).to_owned()));
        }
    }

    /// A call of `tool` with `text`, as a [`holding`] engine knows it.
    fn texted(tool: &str, text: &str) -> Value {
        json!({ "name": tool, "arguments": { "text": text } })
    }

    #[tokio::test]
    async fn what_is_no_call_is_told_so_and_asks_the_engine_nothing() {
        // No engine listens: none of these reaches one.
        let pass = Pass {
            engine: "ws://127.0.0.1:1".into(),
            token: "a pass".into(),
        };
        let (mut mcp, _said) = mcp(pass);
        // A batch is answered as one, each request under its ID; one with
        // no request in it, under none.
        let code = |told: &Value| (told["id"].clone(), told["error"]["code"].clone());
        let cancelled = json!({ "jsonrpc": "2.0", "method": "notifications/cancelled" });
        let batch = json!([
            asks(1, "ping", Value::Null),
            cancelled,
            asks(2, "tools/list", Value::Null)
        ]);
        let told = mcp.hear(batch).unwrap();
        let told: Vec<_> = told.as_array().unwrap().iter().map(code).collect();
        assert_eq!(
            told,
            [(json!(1), json!(NO_REQUEST)), (json!(2), json!(NO_REQUEST))]
        );
        for none in [json!([]), json!([cancelled])] {
            assert_eq!(
                code(&mcp.hear(none).unwrap()),
                (Value::Null, json!(NO_REQUEST))
            );
        }
        // So is a request that names no method; an answer is passed over.
        let methodless = mcp.hear(json!({ "jsonrpc": "2.0", "id": 5, "method": 7 }));
        assert_eq!(code(&methodless.unwrap()), (json!(5), json!(NO_REQUEST)));
        assert_eq!(
            mcp.hear(json!({ "jsonrpc": "2.0", "id": 5, "result": {} })),
            None
        );
        assert_eq!(mcp.hear(json!("ping")), None);

        // A call that names no tool is its client's error.
        for nameless in [
            json!({}),
            json!({ "name": 7 }),
            json!({ "name": " " }),
            Value::Null,
        ] {
            let told = mcp.hear(asks(3, "tools/call", nameless)).unwrap();
            assert_eq!(code(&told), (json!(3), json!(NO_PARAMS)));
        }
        // Arguments that are no object are the tool's answer to its Agent.
        for arguments in [json!(["an id"]), json!("{\"task\": \"an id\"}"), json!(7)] {
            let call = json!({ "name": "read", "arguments": arguments });
            let told = mcp.hear(asks(3, "tools/call", call)).unwrap();
            assert_eq!(told["result"]["isError"], true, "{told}");
            let text = told["result"]["content"][0]["text"].as_str().unwrap();
            assert!(
                text.starts_with("read takes its `arguments` as an object"),
                "{text}"
            );
            assert!(text.ends_with("Nothing was done."), "{text}");
        }
        // None at all, or null, is an object with nothing in it.
        for call in [
            json!({ "name": "skill" }),
            json!({ "name": "skill", "arguments": null }),
        ] {
            let core = mcp.hear(asks(4, "tools/call", call)).unwrap();
            assert_eq!(core["result"]["isError"], false);
        }
        assert!(mcp.waits.is_empty());
    }

    #[tokio::test]
    async fn calls_sent_together_are_answered_as_each_ends() {
        let (pass, release, _reaches) = holding().await;
        let (mut mcp, mut said) = mcp(pass);
        assert_eq!(
            mcp.hear(asks(1, "tools/call", texted("send", "first"))),
            None
        );
        assert_eq!(
            mcp.hear(asks(2, "tools/call", texted("send", "second"))),
            None
        );
        // The second ends while the first still waits.
        release.send("second").unwrap();
        let ended = next(&mut said).await;
        assert_eq!(ended, (2, Ok(super::said("second".into(), false))));
        release.send("first").unwrap();
        let ended = next(&mut said).await;
        assert_eq!(ended, (1, Ok(super::said("first".into(), false))));
    }

    #[tokio::test]
    async fn what_waited_as_the_engine_broke_off_goes_again_in_the_order_it_was_sent() {
        let (pass, release, mut reaches) = holding().await;
        let (mut mcp, mut said) = mcp(pass);
        // Three commands, and among them a call that keeps no receipt.
        let calls = [
            (1, "send", "a"),
            (2, "act", "b"),
            (3, "send", "c"),
            (4, "send", "d"),
        ];
        for (id, tool, text) in calls {
            assert_eq!(mcp.hear(asks(id, "tools/call", texted(tool, text))), None);
        }
        reached(&mut reaches, 1, &["tools", "a", "b", "c", "d"]).await;
        // Its client waits no more for the last: it is let go, as the
        // engine's answer to what was asked after it shows.
        let cancelled =
            json!({ "method": "notifications/cancelled", "params": { "requestId": 4 } });
        assert_eq!(mcp.hear(cancelled), None);
        assert_eq!(mcp.hear(asks(5, "tools/list", Value::Null)), None);
        assert_eq!(next(&mut said).await.0, 5);
        release.send(BREAK).unwrap();
        // The call is not sent again: it may have run.
        let (request, answer) = next(&mut said).await;
        let answer = answer.unwrap();
        let text = answer["content"][0]["text"].as_str().unwrap();
        assert!(
            request == 2 && text.starts_with("act may have run"),
            "{answer}"
        );
        // The commands still waited for are, the first one first, on one
        // new connection.
        reached(&mut reaches, 2, &["tools", "a", "c"]).await;
        release.send("c").unwrap();
        release.send("a").unwrap();
        assert_eq!(next(&mut said).await.0, 3);
        assert_eq!(next(&mut said).await.0, 1);
    }

    #[tokio::test]
    async fn a_session_begun_again_lets_go_what_the_one_before_asked() {
        let (pass, release, mut reaches) = holding().await;
        let (mut to, mut from, ended, _changes) = spoken(pass);
        write(&mut to, asks(1, "tools/call", texted("send", "before"))).await;
        reached(&mut reaches, 1, &["tools", "before"]).await;
        write(&mut to, asks(1, "initialize", json!({}))).await;
        assert!(answer(&mut from).await["result"]["serverInfo"].is_object());
        // The same ID in the new session is another request, and the only
        // one answered.
        write(&mut to, asks(1, "tools/call", texted("send", "after"))).await;
        reached(&mut reaches, 1, &["after"]).await;
        release.send("before").unwrap();
        release.send("after").unwrap();
        let answer = answer(&mut from).await;
        assert_eq!(answer["result"], said("after".into(), false));
        drop(to);
        assert!(soon(ended).await.unwrap());
        assert_eq!(soon(from.next_line()).await.unwrap(), None);
    }

    /// `banda mcp` spoken to over pipes, with the engine `pass` names:
    /// where a client writes its lines, where it reads the answers, how
    /// `speak` ended, and what says that the engine's Apps changed.
    fn spoken(
        pass: Pass,
    ) -> (
        tokio::io::DuplexStream,
        tokio::io::Lines<BufReader<tokio::io::DuplexStream>>,
        tokio::task::JoinHandle<bool>,
        mpsc::UnboundedSender<()>,
    ) {
        let (to, input) = tokio::io::duplex(1 << 16);
        let (output, from) = tokio::io::duplex(1 << 16);
        let (changes, changed) = mpsc::unbounded_channel();
        let (mcp, said) = Mcp::new(pass, changed, String::new());
        let ended = tokio::spawn(async move {
            let spoke = speak(mcp, said, BufReader::new(input), output);
            spoke.await.is_ok()
        });
        (to, BufReader::new(from).lines(), ended, changes)
    }

    async fn write(to: &mut tokio::io::DuplexStream, message: Value) {
        to.write_all(format!("{message}\n").as_bytes())
            .await
            .unwrap();
    }

    /// The next message `banda mcp` wrote.
    async fn answer(from: &mut tokio::io::Lines<BufReader<tokio::io::DuplexStream>>) -> Value {
        let line = soon(from.next_line()).await.unwrap().unwrap();
        serde_json::from_str(&line).unwrap()
    }

    /// A `ping`'s answer.
    fn ponged(id: u64) -> Value {
        json!({ "jsonrpc": "2.0", "id": id, "result": {} })
    }

    fn asks(id: u64, method: &str, params: Value) -> Value {
        json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params })
    }

    #[tokio::test]
    async fn a_ping_is_answered_while_a_call_waits_and_a_cancelled_call_gets_no_answer() {
        let (pass, release, _reaches) = holding().await;
        let (mut to, mut from, ended, _changes) = spoken(pass);
        write(&mut to, asks(1, "tools/call", texted("send", "slow"))).await;
        write(&mut to, asks(2, "ping", Value::Null)).await;
        assert_eq!(answer(&mut from).await, ponged(2));

        let cancelled = json!({ "requestId": 1, "reason": "the turn was stopped" });
        let cancelled =
            json!({ "jsonrpc": "2.0", "method": "notifications/cancelled", "params": cancelled });
        write(&mut to, cancelled).await;
        write(&mut to, asks(3, "ping", Value::Null)).await;
        assert_eq!(answer(&mut from).await, ponged(3));

        // The engine's late answer goes to no one, and stdin's end waits
        // for nothing.
        release.send("slow").unwrap();
        drop(to);
        assert!(soon(ended).await.unwrap());
        assert_eq!(soon(from.next_line()).await.unwrap(), None);
    }

    #[tokio::test]
    async fn a_call_that_waits_as_stdin_closes_is_still_answered() {
        let (pass, release, _reaches) = holding().await;
        let (mut to, mut from, ended, _changes) = spoken(pass);
        write(&mut to, asks(1, "tools/call", texted("send", "late"))).await;
        drop(to);
        release.send("late").unwrap();
        let answer = answer(&mut from).await;
        assert_eq!(answer["id"], 1);
        assert_eq!(answer["result"], said("late".into(), false));
        assert!(soon(ended).await.unwrap());
    }

    #[tokio::test]
    async fn changed_tools_are_read_on_the_connection_the_calls_are_on() {
        let (pass, release, mut reaches) = holding().await;
        let (mut to, mut from, _ended, changes) = spoken(pass);
        write(&mut to, asks(1, "initialize", json!({}))).await;
        assert_eq!(answer(&mut from).await["id"], 1);
        write(&mut to, asks(2, "tools/call", texted("send", "slow"))).await;
        reached(&mut reaches, 1, &["tools", "slow"]).await;
        // An App came or went: its client is told once the tools are read.
        changes.send(()).unwrap();
        reached(&mut reaches, 1, &["tools"]).await;
        let told = answer(&mut from).await;
        assert_eq!(told["method"], "notifications/tools/list_changed");
        // The next call follows the one that waits, on its connection.
        write(&mut to, asks(3, "tools/call", texted("send", "next"))).await;
        reached(&mut reaches, 1, &["next"]).await;
        release.send("slow").unwrap();
        assert_eq!(answer(&mut from).await["id"], 2);
    }

    /// What says that the Apps changed is asked for again as it ends with the
    /// turn of the Person it was opened in, or was not read in time; not
    /// where the engine refused it from the start.
    #[tokio::test]
    async fn the_apps_are_heard_on_once_another_persons_turn_ended_their_stream() {
        let (listener, pass) = listening().await;
        let mut heard = changes(pass);
        let (refused, of_refused) = listening().await;
        let mut never = changes(of_refused);
        let mut socket = soon(accepted(&refused)).await;
        let id = asks_for_apps(&mut socket).await;
        socket.send(refusal(id, Code::Forbidden)).await.unwrap();
        assert_eq!(soon(never.recv()).await, None);

        let ends = [
            (true, Some(Code::Forbidden)),
            (true, None),
            // Of one who is no member now.
            (false, Some(Code::Forbidden)),
            (false, Some(Code::Busy)),
            (true, None),
        ];
        for (n, (opens, ends)) in ends.into_iter().enumerate() {
            let mut socket = soon(accepted(&listener)).await;
            let id = asks_for_apps(&mut socket).await;
            if opens {
                let ok = result(id, json!({ "stream": id }));
                socket.send(ok).await.unwrap();
                let data = json!([]);
                let piece = framed(&EngineFrame::Piece { stream: id, data });
                socket.send(piece).await.unwrap();
                // The first says how it is, and each after it that it changed.
                if n > 0 {
                    assert_eq!(soon(heard.recv()).await, Some(()));
                }
            }
            if let Some(code) = ends {
                socket.send(refusal(id, code)).await.unwrap();
            }
        }
    }

    /// The stream that `banda mcp` asks a fake engine for, of its Apps.
    async fn asks_for_apps(socket: &mut Socket) -> u64 {
        let Message::Text(text) = soon(socket.next()).await.unwrap().unwrap() else {
            panic!("a frame");
        };
        let asked = serde_json::from_str(&text).unwrap();
        let ClientFrame::Stream { id, method, .. } = asked else {
            panic!("a stream: {asked:?}");
        };
        assert_eq!(method, "machine.apps");
        id
    }

    fn refusal(id: u64, code: Code) -> Message {
        framed(&EngineFrame::Result {
            id,
            ok: None,
            error: Some(Refusal::new(code, "It ended.")),
            at: None,
            as_of: None,
        })
    }

    #[tokio::test]
    async fn a_command_the_engine_broke_off_is_asked_again_once_under_the_same_id() {
        let (pass, served) = engine(vec![None, Some(json!("sent"))]).await;
        let (mcp, answer) = called(pass, 7, texted("send", "hi")).await;
        assert_eq!(answer, Ok(said("sent".into(), false)));
        let command = command_id(&mcp.session, &json!(7));
        assert_eq!(served.await.unwrap(), [command, command]);
    }

    #[tokio::test]
    async fn an_engine_that_does_not_answer_again_is_told_by_how_it_broke_off() {
        let (pass, served) = engine(vec![None]).await;
        let (_mcp, answer) = called(pass, 7, json!({ "name": "send", "arguments": {} })).await;
        let (code, words) = answer.unwrap_err();
        assert_eq!(code, INTERNAL);
        // Not that nothing listens now: the call may have run.
        assert!(!words.contains("does not answer"), "{words}");
        assert_eq!(served.await.unwrap().len(), 1);
    }

    #[tokio::test]
    async fn a_tool_with_no_receipt_the_engine_broke_off_on_is_not_sent_again() {
        // A `call` keeps no receipt, and a tool with no kind counts as one.
        for name in ["act", "old"] {
            let (pass, served) = engine(vec![None]).await;
            let call = json!({ "name": name, "arguments": { "click": "Buy" } });
            let (_mcp, answer) = called(pass, 7, call).await;
            let answer = answer.unwrap();
            assert_eq!(answer["isError"], true, "{answer}");
            let text = answer["content"][0]["text"].as_str().unwrap();
            assert!(text.starts_with(&format!("{name} may have run")), "{text}");
            assert!(text.contains("not sent again"), "{text}");
            assert!(text.contains("How it broke: "), "{text}");
            assert_eq!(served.await.unwrap().len(), 1, "{name} was sent once");
        }
    }

    #[test]
    fn it_answers_the_version_a_client_asks_for_if_it_speaks_it() {
        let asked =
            |v: &str| initialize(&json!({ "protocolVersion": v }), "")["protocolVersion"].clone();
        assert_eq!(asked("2025-03-26"), "2025-03-26");
        assert_eq!(asked("1999-01-01"), VERSION);
        assert_eq!(initialize(&Value::Null, "")["protocolVersion"], VERSION);
    }

    #[test]
    fn a_session_told_banda_s_facts_is_not_told_them_again() {
        assert_eq!(instructions(false, None), banda_skill::brief());
        assert_eq!(instructions(true, None), banda_skill::pointer());
        let told = "## Where this Task is\n\nIn web.\n";
        let brief = instructions(false, Some(told.into()));
        assert_eq!(
            brief,
            format!("{}\n{}", banda_skill::brief(), told.trim_end())
        );
    }
}
