//! `banda call <method> <params>`: the `banda` a session was given as its
//! MCP server, run as an Agent runs it in its turn, its answer said back:
//! a trial's way to have an Agent use a tool; and what a session's shell
//! is handed for `banda` ([`tell_shells`]).

use agent_client_protocol::schema::v1::{McpServer, SessionId, SystemPrompt};
use serde_json::json;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{LazyLock, Mutex};

/// A session's `banda`, and the environment it starts with.
type Given = (PathBuf, Vec<(String, String)>);

/// Each session's.
static GIVEN: LazyLock<Mutex<HashMap<SessionId, Given>>> = LazyLock::new(Default::default);

/// Keeps the `banda` of the MCP servers `session` was given, if it was.
pub fn keep(session: &SessionId, servers: &[McpServer]) {
    let banda = servers.iter().find_map(|server| match server {
        McpServer::Stdio(stdio) if stdio.name == "banda" => {
            let env = stdio
                .env
                .iter()
                .map(|var| (var.name.clone(), var.value.clone()));
            Some((stdio.command.clone(), env.collect()))
        }
        _ => None,
    });
    if let Some(banda) = banda {
        GIVEN.lock().unwrap().insert(session.clone(), banda);
    }
}

/// What `banda call` answers in `session` to `asked`, "<method> <params>".
pub fn call(session: &SessionId, asked: &str) -> String {
    let Some((command, env)) = GIVEN.lock().unwrap().get(session).cloned() else {
        return "This session was given no banda.".to_owned();
    };
    let (method, params) = asked.split_once(' ').unwrap_or((asked, "{}"));
    let ran = std::process::Command::new(command)
        .args(["call", method, params])
        .envs(env)
        .output();
    match ran {
        Ok(out) if out.status.success() => String::from_utf8_lossy(&out.stdout).trim().to_owned(),
        Ok(out) => String::from_utf8_lossy(&out.stderr).trim().to_owned(),
        Err(error) => format!("banda did not start: {error}"),
    }
}

/// Writes in `FAKE_AGENT_SHELLS`, when it names a file, what the shell of
/// a session opened with `meta` would be handed for `banda`, and the
/// system prompt it was given.
pub fn tell_shells(
    meta: Option<&serde_json::Map<String, serde_json::Value>>,
    prompt: Option<&SystemPrompt>,
) {
    crate::tell_test("FAKE_AGENT_SHELLS", || shells(meta, prompt));
}

/// What [`tell_shells`] writes.
fn shells(
    meta: Option<&serde_json::Map<String, serde_json::Value>>,
    prompt: Option<&SystemPrompt>,
) -> serde_json::Value {
    let own = |name| std::env::var(name).ok();
    let process = json!({ "BANDA_TOKEN": own("BANDA_TOKEN"), "BANDA_ENGINE": own("BANDA_ENGINE") });
    let options = meta.and_then(|meta| meta.get("claudeCode")?.get("options"));
    let session = options.and_then(|options| options.get("env"));
    let sources = options.and_then(|options| options.get("settingSources"));
    json!({
        "process": process,
        "session": session,
        "untrusted": own("BANDA_UNTRUSTED"),
        "sources": sources,
        "settings": options.and_then(|options| options.get("settings")),
        "prompt": prompt.map(|prompt| crate::prompt::words_of(&prompt.content)),
    })
}
