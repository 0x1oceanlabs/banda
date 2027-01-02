//! The limits through the kernel, as a client reads them (ADR 0043), with
//! no window open: Claude Code's read on the host with its sign-in in its
//! folder, from a stand-in of Anthropic's; Codex's from its app-server,
//! here a stand-in that answers as Codex 0.166.0 did. A read is kept in
//! the machine's store, and a failed one keeps the read before it.
// Its `codex` is a script its `#!` line runs, which Windows does not.
#![cfg(unix)]

mod common;

use banda_environments::{Asks, Local, Recorded};
use banda_harnesses::accounts::{AccountFile, AccountStore};
use banda_harnesses::model::AccountStop;
use banda_harnesses::{Harnesses, HarnessesModule, Limit, Model, PickedModel, Runs, Secrets};
use banda_kernel::{CommandId, EventFilter, Holes, Kernel, Participant, PersonId, Whose};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

/// A `codex` that answers `initialize`, `account/rateLimits/read` and
/// `account/read`.
const CODEX: &str = r#"#!/usr/bin/env node
const lines = require("readline").createInterface({ input: process.stdin })
const say = (message) => process.stdout.write(JSON.stringify(message) + "\n")
lines.on("line", (line) => {
  const { id, method } = JSON.parse(line)
  if (method === "initialize") say({ id, result: { userAgent: "codex" } })
  if (method === "account/rateLimits/read") {
    say({ method: "account/updated", params: {} })
    const week = { usedPercent: 5, windowDurationMins: 10080, resetsAt: 4102444800 }
    say({ id, result: { rateLimitsByLimitId: { codex: { primary: week, planType: "pro" } } } })
  }
  if (method === "account/read") {
    say({ id, result: { account: { type: "chatgpt", email: "p@example.com", planType: "pro" } } })
  }
})
"#;

/// Claude Code's sign-in, as it keeps it in its folder, and the address
/// it is signed in with.
fn signed_in(folder: &Path) {
    signed_in_as(folder, "p@example.com");
}

/// The same of the account at `email`, whose ID is made from it.
fn signed_in_as(folder: &Path, email: &str) {
    std::fs::create_dir_all(folder).unwrap();
    let id = format!("account of {email}");
    let login = json!({ "organizationUuid": "org-1", "claudeAiOauth": {
        "accessToken": "sk-ant-oat01-secret", "expiresAt": 4_102_444_800_000_i64,
        "subscriptionType": "max", "rateLimitTier": "default_claude_max_20x", "accountUuid": id,
    }});
    std::fs::write(folder.join(".credentials.json"), login.to_string()).unwrap();
    let account = json!({ "oauthAccount": { "accountUuid": id, "emailAddress": email } });
    std::fs::write(folder.join(".claude.json"), account.to_string()).unwrap();
}

fn list(root: &Path) -> Harnesses {
    let codex = root.join("codex");
    std::fs::write(&codex, CODEX).unwrap();
    std::fs::set_permissions(&codex, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
    let claude = root.join("claude");
    signed_in(&claude);
    let path = root.join("harnesses.toml");
    let text = format!(
        "[usage]\nread = false\n\n[[harness]]\nid = \"claude\"\ncommand = \"acp\"\nenv = {{ CLAUDE_CONFIG_DIR = {:?} }}\n\n\
         [[harness]]\nid = \"codex\"\ncommand = \"acp\"\n\
         cli = {{ program = {:?}, variable = \"CODEX_PATH\" }}\n\n\
         [[harness]]\nid = \"fake\"\nname = \"Fake\"\ncommand = \"acp\"\n",
        claude.display().to_string(),
        codex.display().to_string()
    );
    std::fs::write(&path, text).unwrap();
    Harnesses::load(&path).unwrap()
}

/// What Anthropic's stand-in does before it answers.
type First = Box<dyn FnMut() + Send>;

/// The status of a request it hangs up on.
const HANGS_UP: u16 = 0;

/// A stand-in for Anthropic: it answers each request with what `next`
/// holds then, and keeps each request's head, in lower case.
struct Anthropic {
    url: String,
    next: Arc<Mutex<(u16, String)>>,
    /// What it answers a token named here, in place of `next`.
    by_token: Arc<Mutex<HashMap<String, (u16, String)>>>,
    /// What it does before it answers.
    first: Arc<Mutex<Option<First>>>,
    heads: Arc<Mutex<Vec<String>>>,
}

impl Anthropic {
    async fn start() -> Anthropic {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/api/oauth/usage", listener.local_addr().unwrap());
        let next = Arc::new(Mutex::new((500, String::new())));
        let heads: Arc<Mutex<Vec<String>>> = Arc::default();
        let by_token: Arc<Mutex<HashMap<String, (u16, String)>>> = Arc::default();
        let (answering, hearing) = (next.clone(), Arc::clone(&heads));
        let tokens = by_token.clone();
        let first: Arc<Mutex<Option<First>>> = Arc::default();
        let before = first.clone();
        tokio::spawn(async move {
            while let Ok((mut socket, _)) = listener.accept().await {
                let mut head = Vec::new();
                let mut byte = [0; 1];
                while !head.ends_with(b"\r\n\r\n") && socket.read(&mut byte).await.unwrap() == 1 {
                    head.push(byte[0]);
                }
                let head = String::from_utf8_lossy(&head).to_lowercase();
                let token = (head.lines())
                    .find_map(|line| line.strip_prefix("authorization: bearer "))
                    .and_then(|token| tokens.lock().unwrap().get(token).cloned());
                hearing.lock().unwrap().push(head);
                if let Some(before) = before.lock().unwrap().as_mut() {
                    before();
                }
                if token
                    .as_ref()
                    .is_some_and(|(status, _)| *status == HANGS_UP)
                {
                    continue;
                }
                let (status, body) = token.unwrap_or_else(|| answering.lock().unwrap().clone());
                let answer = format!(
                    "HTTP/1.1 {status} Said\r\ncontent-type: application/json\r\n\
                     content-length: {}\r\nconnection: close\r\n\r\n{body}",
                    body.len()
                );
                socket.write_all(answer.as_bytes()).await.unwrap();
            }
        });
        Anthropic {
            url,
            next,
            by_token,
            first,
            heads,
        }
    }

    fn answers(&self, status: u16, body: Value) {
        *self.next.lock().unwrap() = (status, body.to_string());
    }

    /// What it answers `token`: the week `used` of a hundred, or no answer.
    fn week(&self, token: &str, used: Option<f64>) {
        let body =
            json!({ "seven_day": { "utilization": used, "resets_at": "2099-01-01T00:00:00Z" } });
        let status = if used.is_some() { 200 } else { 500 };
        (self.by_token.lock().unwrap()).insert(token.into(), (status, body.to_string()));
    }

    fn asked(&self) -> Vec<String> {
        self.heads.lock().unwrap().clone()
    }
}

/// The kernel, and what its environment, the host's, is asked to start.
async fn open(root: &Path, owner: PersonId, anthropic: &Anthropic) -> (Arc<Kernel>, Asks) {
    let environment = Recorded::new(Local);
    let asks = environment.asks();
    let kernel = Kernel::builder(root.join("projects"), root.join("data"), owner)
        .machine(root.join("machine"))
        .environment(environment)
        .module(HarnessesModule::new(list(root)).anthropic_at(&anthropic.url))
        .open()
        .await
        .unwrap();
    (kernel, asks)
}

async fn limits(kernel: &Kernel, owner: PersonId, read: bool) -> Value {
    let person = Participant::Person(owner);
    let call = kernel.call(
        person,
        "harnesses.limits",
        None,
        None,
        json!({ "read": read }),
    );
    call.await.unwrap()
}

/// The limits once every Harness's read was kept since `since`: Claude
/// Code's account of an API key has none.
async fn read_since(kernel: &Kernel, owner: PersonId, since: i64) -> Value {
    for _ in 0..500 {
        let now = limits(kernel, owner, false).await;
        let all = now["limits"].as_array().unwrap();
        let kept = |limits: &Value| {
            let never = limits["kind"] == "claude" && limits["unlimited"] == true;
            let read = limits["read_at"].as_i64();
            never || read.max(limits["failed"]["at"].as_i64()) > Some(since)
        };
        if all.iter().all(kept) {
            return now;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("the limits were not read");
}

#[tokio::test]
async fn each_harnesss_limits_read_on_the_host_with_no_window_and_a_failed_read_keeps_the_last() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let anthropic = Anthropic::start().await;
    let (kernel, asks) = open(root.path(), owner, &anthropic).await;

    // Before any read: each Harness Banda can read, none other.
    let before = limits(&kernel, owner, false).await;
    let ids: Vec<&str> = (before["limits"].as_array().unwrap().iter())
        .map(|limits| limits["harness"].as_str().unwrap())
        .collect();
    assert_eq!(ids, ["claude", "codex"]);
    assert_eq!(before["warn"], 80);
    assert_eq!(before["ring"], true);
    assert_eq!(before["look"], "icon", "as a window from before the ring");
    assert_eq!(before["limits"][0]["name"], "Claude Code");
    assert!(before["limits"][0]["read_at"].is_null());

    // No window holds the road: the engine reads Claude Code's sign-in in
    // the entry's folder and asks Anthropic itself.
    anthropic.answers(
        200,
        json!({
            "five_hour": { "utilization": 12.5, "resets_at": "2099-01-01T00:00:00Z" },
            "seven_day": { "utilization": 74, "resets_at": "2000-01-01T00:00:00Z" },
        }),
    );
    let started = banda_kernel::now_ms() - 1;
    limits(&kernel, owner, true).await;
    let read = read_since(&kernel, owner, started).await;
    let (claude, codex) = (&read["limits"][0], &read["limits"][1]);
    assert_eq!(claude["plan"], "Max 20x");
    assert_eq!(claude["email"], "p@example.com");
    assert_eq!(
        codex["email"], "p@example.com",
        "another Harness's, not shared"
    );
    assert_eq!(claude["windows"][0]["label"], "Session");
    assert_eq!(claude["windows"][0]["used"], 12.5);
    assert_eq!(
        claude["windows"][1]["used"], 0.0,
        "a window whose reset passed is spent none, till the next read"
    );
    assert_eq!(codex["plan"], "Pro 200");
    assert_eq!(codex["windows"][0]["label"], "Weekly");
    assert_eq!(codex["windows"][0]["used"], 5.0);
    assert_eq!(codex["windows"][0]["resets_at"], 4_102_444_800_000_i64);
    // Codex's app-server is a Harness's CLI: it starts in the machine's
    // environment, never by the module itself (ADR 0084, decision 4), and
    // behind the fence, with no Project's grants (ADR 0083, decision 1).
    let servers = asks.of("codex");
    let [server] = &servers[..] else {
        panic!("one app-server: {servers:?}");
    };
    assert_eq!(server.program.args.last().unwrap(), "app-server");
    let whose = (server.program.whose(), server.program.holes());
    assert_eq!(whose, (Whose::HarnessProbe, Some(&Holes::default())));
    let asked = anthropic.asked();
    assert_eq!(asked.len(), 1);
    assert!(
        asked[0].contains("authorization: bearer sk-ant-oat01-secret\r\n"),
        "{}",
        asked[0]
    );
    assert!(
        !read.to_string().contains("secret"),
        "the token is in nothing kept"
    );

    // Asked again within a minute, nothing is read again.
    limits(&kernel, owner, true).await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(anthropic.asked().len(), 1, "read again");

    // The next run reads anew; Anthropic asks it to wait, and the last
    // read stays, with why.
    drop(kernel);
    let (kernel, _) = open(root.path(), owner, &anthropic).await;
    let kept = limits(&kernel, owner, false).await;
    assert_eq!(
        kept["limits"][0]["windows"][0]["used"], 12.5,
        "kept on the machine"
    );
    anthropic.answers(429, json!({}));
    let started = banda_kernel::now_ms() - 1;
    limits(&kernel, owner, true).await;
    let failed = read_since(&kernel, owner, started).await;
    let claude = &failed["limits"][0];
    assert_eq!(claude["windows"][0]["used"], 12.5);
    assert!(claude["failed"]["why"].as_str().unwrap().contains("wait"));

    // Billed by its key: it always has room.
    let path = root.path().join("harnesses.toml");
    let text = std::fs::read_to_string(&path).unwrap();
    let api = "\n[[harness]]\nid = \"api\"\nof = \"claude\"\nkind = \"api\"\n";
    std::fs::write(&path, format!("{text}{api}")).unwrap();
    let with_api = limits(&kernel, owner, false).await;
    let unlimited = |id: &str| {
        let all = with_api["limits"].as_array().unwrap();
        all.iter().find(|one| one["harness"] == id).unwrap()["unlimited"].clone()
    };
    assert_eq!(unlimited("api"), true);
    assert_eq!(unlimited("claude"), Value::Null);

    // Off in harnesses.toml: no Harness's limits are read.
    std::fs::write(&path, format!("{text}\n[limits]\nread = false\n")).unwrap();
    assert_eq!(limits(&kernel, owner, true).await["limits"], json!([]));
}

/// With no window open, only an entry whose Agents work is read (ADR 0043,
/// decision 4, amended 2026-12-17): nothing asks Anthropic or starts
/// Codex for the others.
#[tokio::test]
async fn with_no_window_only_an_entry_at_work_is_read() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let anthropic = Anthropic::start().await;
    anthropic.answers(200, json!({ "five_hour": { "utilization": 12.5 } }));
    let harnesses = list(root.path());
    let open = async |harnesses: Harnesses| {
        let environment = Recorded::new(Local);
        let asks = environment.asks();
        let module = HarnessesModule::new(harnesses).anthropic_at(&anthropic.url);
        let kernel = Kernel::builder(
            root.path().join("projects"),
            root.path().join("data"),
            owner,
        )
        .machine(root.path().join("machine"))
        .environment(environment)
        .module(module)
        .open()
        .await
        .unwrap();
        (kernel, asks)
    };

    // The engine's first look comes as it starts: nothing worked yet.
    let (kernel, asks) = open(harnesses.clone()).await;
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert!(anthropic.asked().is_empty());
    assert!(asks.of("codex").is_empty());
    drop(kernel);
    common::let_go(root.path()).await;

    // Claude Code's Agents work: its account is read, Codex's is not.
    let _at_work = harnesses.at_work("claude");
    let started = banda_kernel::now_ms() - 1;
    let (kernel, asks) = open(harnesses.clone()).await;
    for _ in 0..500 {
        let now = limits(&kernel, owner, false).await;
        if now["limits"][0]["read_at"].as_i64() > Some(started) {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    let now = limits(&kernel, owner, false).await;
    assert_eq!(now["limits"][0]["windows"][0]["used"], 12.5, "{now}");
    assert_eq!(anthropic.asked().len(), 1);
    assert!(now["limits"][1]["read_at"].is_null(), "{now}");
    assert!(asks.of("codex").is_empty());
}

/// An account past `[limits] warn` is said once for its window (#3449),
/// whatever is read after, and the account signed in next by its own read
/// alone: one that failed as it came keeps none of the one before.
#[tokio::test]
async fn an_account_past_warn_is_said_once_and_the_next_one_by_its_own_read() {
    let root = tempfile::tempdir().unwrap();
    let owner = PersonId::new();
    let anthropic = Anthropic::start().await;
    let week =
        |used: f64, at: &str| json!({ "seven_day": { "utilization": used, "resets_at": at } });
    // Each run of the engine reads once, as `who` is signed in, and says
    // what the log has of it by then.
    let run = async |who: &str, status: u16, answer: Value| {
        let (kernel, _) = open(root.path(), owner, &anthropic).await;
        signed_in_as(&root.path().join("claude"), who);
        anthropic.answers(status, answer);
        let started = banda_kernel::now_ms() - 1;
        limits(&kernel, owner, true).await;
        let read = read_since(&kernel, owner, started).await;
        let machine = kernel.machine().unwrap();
        let person = Participant::Person(owner);
        let log = kernel.follow(person, machine).await.unwrap();
        let warned = EventFilter {
            module: Some("harnesses".into()),
            subject: Some("claude".into()),
            kinds: Some(vec!["limits.warned".into()]),
        };
        let said = log.events_after(0, warned, 100).await.unwrap();
        let said: Vec<Value> = said.into_iter().map(|event| event.payload).collect();
        drop((kernel, log));
        common::let_go(root.path()).await;
        (read["limits"][0].clone(), said)
    };

    let (_, said) = run("p@example.com", 200, week(79.0, "2099-01-01T00:00:00Z")).await;
    assert!(said.is_empty(), "{said:?}");
    let (_, said) = run("p@example.com", 200, week(81.0, "2099-01-01T00:00:00Z")).await;
    assert_eq!(said.len(), 1);
    assert_eq!(
        (&said[0]["limit"], &said[0]["used"], &said[0]["some_models"]),
        (&json!("weekly"), &json!(81.0), &json!(false))
    );
    let (_, said) = run("p@example.com", 200, week(95.0, "2099-01-01T00:00:00.4Z")).await;
    assert_eq!(said.len(), 1, "once for a window");

    let (read, said) = run("w@example.com", 429, json!({})).await;
    assert_eq!(read["email"], "w@example.com");
    assert_eq!(read["windows"], json!([]), "not the other account's");
    assert_eq!(said.len(), 1);
    let (_, said) = run("w@example.com", 200, week(85.0, "2099-01-01T00:00:00Z")).await;
    assert_eq!(said.len(), 2, "the next account's own");
    assert_ne!(said[0]["id"], said[1]["id"]);

    // The same subscription keeps what was read before a failure.
    let (read, _) = run("w@example.com", 500, json!({})).await;
    assert_eq!(read["windows"][0]["used"], 85.0, "{read}");
}

#[tokio::test]
async fn a_viewer_reads_the_limits_kept_and_starts_no_read() {
    let root = tempfile::tempdir().unwrap();
    let (first, owner) = (PersonId::new(), PersonId::new());
    let anthropic = Anthropic::start().await;
    anthropic.answers(200, json!({ "five_hour": { "utilization": 12.5 } }));
    drop(open(root.path(), first, &anthropic).await);
    common::let_go(root.path()).await;
    let (kernel, _) = open(root.path(), owner, &anthropic).await;
    common::lowered(&kernel, owner, first).await;
    limits(&kernel, first, true).await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(anthropic.asked().len(), 0, "a viewer's read");

    let started = banda_kernel::now_ms() - 1;
    limits(&kernel, owner, true).await;
    read_since(&kernel, owner, started).await;
    assert_eq!(anthropic.asked().len(), 1);
    let owners = limits(&kernel, owner, false).await;
    assert_eq!(owners["limits"][0]["email"], "p@example.com", "{owners}");
    assert!(owners["limits"][0]["subscription"].is_string(), "{owners}");
    let read = limits(&kernel, first, true).await;
    assert_eq!(read["limits"][0]["windows"][0]["used"], 12.5, "{read}");
    // An account is told them by its name alone (Roma, 2026-12-17).
    assert!(!read.to_string().contains("p@example.com"), "{read}");
    assert!(read["limits"][0]["subscription"].is_null(), "{read}");
}

/// A made-up Claude Code entry's folder: its token, whose the token is, the
/// organization beside it, and the account and address `.claude.json` names.
#[derive(Clone)]
struct Folder {
    id: &'static str,
    token: &'static str,
    of: Option<&'static str>,
    organization: Option<&'static str>,
    profile: (&'static str, &'static str),
}

/// A sign-in to `of`, whose own address `.claude.json` names.
fn folder(id: &'static str, token: &'static str, of: &'static str) -> Folder {
    let profile = (of, "p@example.com");
    Folder {
        id,
        token,
        of: Some(of),
        organization: Some("org-1"),
        profile,
    }
}

impl Folder {
    /// Writes the sign-in it is to `home`.
    fn write(&self, home: &Path) {
        std::fs::create_dir_all(home).unwrap();
        let kept = json!({ "organizationUuid": self.organization, "claudeAiOauth": {
            "accessToken": self.token, "refreshToken": format!("renews-{}", self.token),
            "expiresAt": 4_102_444_800_000_i64, "subscriptionType": "max", "accountUuid": self.of,
        }});
        std::fs::write(home.join(".credentials.json"), kept.to_string()).unwrap();
        let (account, email) = self.profile;
        let profile = json!({ "oauthAccount": { "accountUuid": account, "emailAddress": email } });
        std::fs::write(home.join(".claude.json"), profile.to_string()).unwrap();
    }
}

/// An entry's ID, those that share its limits, and what is spent of each.
type Said = (String, Vec<String>, Vec<f64>);

fn listed(id: &str, also: &[&str], used: &[f64]) -> Said {
    let also = also.iter().map(|id| id.to_string()).collect();
    (id.into(), also, used.to_vec())
}

/// The settings files in a folder, of which `[start]` alone is read here.
struct Store(std::path::PathBuf);

impl AccountStore for Store {
    fn read(&self, file: AccountFile) -> Option<String> {
        let name = match file {
            AccountFile::Harnesses => "harnesses.toml",
            AccountFile::Agents => "agents.toml",
        };
        std::fs::read_to_string(self.0.join(name)).ok()
    }
}

/// What is listed once each entry of `entries`, as `harnesses.toml` has
/// them, was read, and where a new Task starts, `chain` being the default
/// and its fallback.
async fn read_of(
    root: &Path,
    entries: &str,
    chain: [&str; 2],
    anthropic: &Anthropic,
) -> (Vec<Said>, Value) {
    let (said, starts, _) = warned_of(PersonId::new(), root, entries, chain, anthropic).await;
    (said, starts)
}

/// The same, with how often `limits.warned` was said till then, on the
/// machine of `owner`.
async fn warned_of(
    owner: PersonId,
    root: &Path,
    entries: &str,
    chain: [&str; 2],
    anthropic: &Anthropic,
) -> (Vec<Said>, Value, usize) {
    let (kernel, _) = machine_of(owner, root, entries, chain, anthropic).await;
    let started = banda_kernel::now_ms() - 1;
    limits(&kernel, owner, true).await;
    // One listed first may stand for another not read yet.
    tokio::time::sleep(Duration::from_millis(300)).await;
    let now = read_since(&kernel, owner, started).await;
    let said = (now["limits"].as_array().unwrap().iter())
        .map(|one| {
            let also: Vec<String> = serde_json::from_value(one["also"].clone()).unwrap_or_default();
            let used = (one["windows"].as_array().unwrap().iter())
                .map(|window| window["used"].as_f64().unwrap())
                .collect();
            (one["harness"].as_str().unwrap().to_owned(), also, used)
        })
        .collect();
    let person = Participant::Person(owner);
    let starts = starts_on(&kernel, owner).await;
    let log = kernel
        .follow(person, kernel.machine().unwrap())
        .await
        .unwrap();
    let warned = EventFilter {
        module: Some("harnesses".into()),
        subject: None,
        kinds: Some(vec!["limits.warned".into()]),
    };
    let warned = log.events_after(0, warned, 100).await.unwrap().len();
    drop((kernel, log));
    common::let_go(root).await;
    (said, starts, warned)
}

/// The machine of `owner`, whose Harnesses are `entries` and which reads
/// Claude Code's limits of `anthropic`, with its list.
async fn machine_of(
    owner: PersonId,
    root: &Path,
    entries: &str,
    chain: [&str; 2],
    anthropic: &Anthropic,
) -> (Arc<Kernel>, Harnesses) {
    let path = root.join("harnesses.toml");
    let text = format!("[usage]\nread = false\n{entries}");
    std::fs::write(&path, text).unwrap();
    let [default, fallback] = chain;
    let start = format!("[start]\naccount = {default:?}\nfallback = {fallback:?}\n");
    std::fs::write(root.join("agents.toml"), start).unwrap();
    let harnesses = Harnesses::load(&path).unwrap();
    let secrets = Secrets::with_keyring("banda-test", root.join("secrets"), None);
    let module = HarnessesModule::new(harnesses.clone())
        .with_accounts(root.join("owned"), Arc::new(Store(root.into())), secrets)
        .anthropic_at(&anthropic.url);
    let kernel = Kernel::builder(root.join("projects"), root.join("data"), owner)
        .machine(root.join("machine"))
        .environment(Recorded::new(Local))
        .module(module)
        .open()
        .await
        .unwrap();
    (kernel, harnesses)
}

/// Where a new Task of `owner` starts now.
async fn starts_on(kernel: &Kernel, owner: PersonId) -> Value {
    starts_as(kernel, owner, json!({})).await
}

/// [`starts_on`], where it is `asked` with.
async fn starts_as(kernel: &Kernel, owner: PersonId, asked: Value) -> Value {
    let person = Participant::Person(owner);
    let starts = kernel.call(person, "harnesses.starts_on", None, None, asked);
    starts.await.unwrap()["starts"].clone()
}

/// Claude Code's entry `id`, whose folder is `home`.
fn claude_in(id: &str, home: &Path) -> String {
    let of = if id == "claude" {
        ""
    } else {
        "of = \"claude\"\n"
    };
    format!(
        "\n[[harness]]\nid = {id:?}\n{of}command = \"acp\"\nenv = {{ CLAUDE_CONFIG_DIR = {home:?} }}\n"
    )
}

/// [`read_of`] Claude Code's `folders`.
async fn claudes(
    folders: &[Folder],
    chain: [&str; 2],
    anthropic: &Anthropic,
) -> (Vec<Said>, Value) {
    let root = tempfile::tempdir().unwrap();
    let mut entries = String::new();
    for one in folders {
        let home = root.path().join(one.id);
        one.write(&home);
        entries += &claude_in(one.id, &home);
    }
    read_of(root.path(), &entries, chain, anthropic).await
}

#[tokio::test]
async fn an_old_address_joins_no_limits_and_a_new_task_starts_where_there_is_room() {
    let anthropic = Anthropic::start().await;
    anthropic.week("token-one", Some(100.0));
    anthropic.week("token-two", Some(10.0));
    // The first folder's token is the fourth's account, and its address the
    // second's.
    let folders = [
        Folder {
            profile: ("acc-2", "two@example.com"),
            ..folder("first", "token-one", "acc-1")
        },
        Folder {
            profile: ("acc-2", "two@example.com"),
            ..folder("second", "token-two", "acc-2")
        },
        folder("fourth", "token-one", "acc-1"),
    ];
    let apart = [
        listed("first", &["fourth"], &[100.0]),
        listed("second", &[], &[10.0]),
    ];
    for (chain, id, fallback) in [
        (["first", "second"], "second", true),
        (["second", "first"], "second", false),
        // Both are out, whichever is the default.
        (["first", "fourth"], "first", false),
        (["fourth", "first"], "fourth", false),
    ] {
        let (said, starts) = claudes(&folders, chain, &anthropic).await;
        assert_eq!(said, apart);
        let now = (starts["id"].as_str().unwrap(), &starts["fallback"]);
        assert_eq!(now, (id, &json!(fallback)), "{chain:?}");
    }
    // The other way round: the second is out, and the first has room.
    anthropic.week("token-one", Some(10.0));
    anthropic.week("token-two", Some(100.0));
    let (_, starts) = claudes(&folders, ["second", "first"], &anthropic).await;
    assert_eq!(starts["id"], "first", "{starts}");
}

/// A turn refused for its limit puts the default out while its limits are
/// not known (#5566), and every entry of its subscription with it; a read
/// that works brings it back.
#[tokio::test]
async fn a_refused_turn_puts_a_default_out_till_a_read_shows_room() {
    let anthropic = Anthropic::start().await;
    let entries = |root: &Path| {
        let folders = [
            folder("work", "token-one", "acc-1"),
            folder("twin", "token-one", "acc-1"),
            folder("home", "token-two", "acc-2"),
        ];
        let one = |one: Folder| {
            let home = root.join(one.id);
            one.write(&home);
            claude_in(one.id, &home)
        };
        folders.map(one).concat()
    };
    let at = |starts: &Value| {
        let id = starts["id"].as_str().unwrap().to_owned();
        (id, !starts["out"].is_null())
    };

    // No read works, though each says whose its sign-in is.
    for (chain, refused, then) in [
        (["work", "home"], &["work"][..], ("home", true)),
        (["work", "home"], &["twin"], ("home", true)),
        (["work", "home"], &["home"], ("work", false)),
        (["work", "home"], &["work", "home"], ("work", true)),
        (["work", "twin"], &["work"], ("work", true)),
    ] {
        let (root, owner) = (tempfile::tempdir().unwrap(), PersonId::new());
        let entries = entries(root.path());
        let (kernel, harnesses) = machine_of(owner, root.path(), &entries, chain, &anthropic).await;
        limits(&kernel, owner, true).await;
        for tried in 0.. {
            let now = limits(&kernel, owner, false).await;
            let read = now["limits"].as_array().unwrap();
            // The two of one subscription are listed as one.
            if read.len() == 2 && read.iter().all(|one| one["failed"].is_object()) {
                break;
            }
            assert!(tried < 500, "both reads did not fail in time: {now}");
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        let starts = starts_on(&kernel, owner).await;
        assert_eq!(at(&starts), ("work".into(), false), "not known is not out");
        let until = banda_kernel::now_ms() + 3_600_000;
        for id in refused {
            harnesses.at_work(id).refused(Limit::Window, Some(until));
        }
        let starts = starts_on(&kernel, owner).await;
        assert_eq!(
            at(&starts),
            (then.0.into(), then.1),
            "{chain:?} {refused:?}"
        );
        if then.1 {
            assert_eq!(starts["out"]["until"], json!(until));
        }
        // A turn that goes through on it brings it back.
        for id in refused {
            harnesses.at_work(id).went();
        }
        let starts = starts_on(&kernel, owner).await;
        assert_eq!(at(&starts), ("work".into(), false));
        drop(kernel);
        common::let_go(root.path()).await;
    }

    // The refusal has the limits read at once, with no window open: what
    // they say then is what holds, but of an account on hold, which no
    // window shows.
    for (limit, used, then) in [
        (Limit::Window, 10.0, ("work", false)),
        (Limit::Window, 100.0, ("home", true)),
        (Limit::Account(AccountStop::OnHold), 10.0, ("home", true)),
    ] {
        anthropic.week("token-one", Some(used));
        let (root, owner) = (tempfile::tempdir().unwrap(), PersonId::new());
        let entries = entries(root.path());
        let chain = ["work", "home"];
        let (kernel, harnesses) = machine_of(owner, root.path(), &entries, chain, &anthropic).await;
        harnesses.at_work("work").refused(limit.clone(), None);
        // Told a moment after it is kept, so its end is waited for too.
        let then = (then.0.to_owned(), then.1);
        for tried in 0.. {
            let now = limits(&kernel, owner, false).await;
            let starts = starts_on(&kernel, owner).await;
            if now["limits"][0]["read_at"].is_i64() && at(&starts) == then {
                break;
            }
            assert!(
                tried < 500,
                "{limit:?} {used}: no read and {then:?} in time, but {now} and {starts}"
            );
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        // Where it stays out, that moment has passed too.
        tokio::time::sleep(Duration::from_millis(100)).await;
        let starts = starts_on(&kernel, owner).await;
        assert_eq!(at(&starts), then, "{limit:?} {used}");
        drop(kernel);
        common::let_go(root.path()).await;
    }
}

/// A model picked for the Task goes before what its accounts start on, both
/// ways, and its Harness's accounts before another's (#5570).
#[tokio::test]
async fn a_new_task_starts_where_the_model_picked_for_it_has_room() {
    let (root, owner) = (tempfile::tempdir().unwrap(), PersonId::new());
    let anthropic = Anthropic::start().await;
    let gateway = |id: &str, of: &str| {
        let url = "https://gateway.example.com";
        format!(
            "\n[[harness]]\nid = {id:?}\nof = {of:?}\ncommand = \"acp\"\nkind = \"gateway\"\nurl = {url:?}\n"
        )
    };
    let entries = [("work", "claude"), ("home", "claude"), ("other", "codex")];
    let entries = entries.map(|(id, of)| gateway(id, of)).concat();
    for fallback in ["home", "other"] {
        let root = root.path().join(fallback);
        std::fs::create_dir_all(&root).unwrap();
        let (kernel, harnesses) =
            machine_of(owner, &root, &entries, ["work", fallback], &anthropic).await;
        // Each starts on Opus, or on GPT, but for a pick on one like it;
        // Work alone has no Haiku.
        harnesses.runs_from(|of, id, picked: Option<&PickedModel>| {
            let own = if id == "other" { "gpt" } else { "opus" };
            let picked = picked.filter(|one| of.alike(&one.harness, id));
            let has = picked.filter(|one| (id, &*one.model) != ("work", "haiku"));
            let value = has.map_or(own, |one| &one.model).to_owned();
            let model = Model {
                name: value.clone(),
                value,
            };
            Some(Runs {
                offered: vec![model.clone()],
                model: Some(model),
                guessed: None,
                instead: picked.is_some() && has.is_none(),
            })
        });
        let at = async |picked: Option<(&str, &str)>| {
            let asked = picked.map_or(
                json!({}),
                |(harness, model)| json!({ "picked": { "harness": harness, "model": model } }),
            );
            let starts = starts_as(&kernel, owner, asked).await;
            let id = starts["id"].as_str().unwrap().to_owned();
            (id, starts["out"].is_object())
        };
        let (work, then) = (
            || ("work".to_owned(), false),
            || (fallback.to_owned(), true),
        );
        let fable = Limit::Models(Some("fable".into()));
        harnesses.at_work("work").refused(fable, None);
        assert_eq!(at(None).await, work());
        assert_eq!(at(Some(("work", "fable"))).await, then());
        if fallback == "home" {
            // Picked where it went to, the start's own model brings it back.
            assert_eq!(at(Some(("home", "fable"))).await, then());
            assert_eq!(at(Some(("home", "opus"))).await, work());
            // One Work has not stays where it is, till that is out for it.
            let home = || ("home".to_owned(), false);
            assert_eq!(at(Some(("home", "haiku"))).await, home());
            let haiku = Limit::Models(Some("haiku".into()));
            harnesses.at_work("home").refused(haiku, None);
            assert_eq!(at(Some(("home", "haiku"))).await, ("work".into(), true));
        } else {
            // One picked on another Harness is that one's, while it has room.
            let other = || ("other".to_owned(), false);
            assert_eq!(at(Some(("other", "gpt"))).await, other());
            harnesses.at_work("other").refused(Limit::Window, None);
            assert_eq!(at(Some(("other", "gpt"))).await, ("work".into(), true));
        }
        drop(kernel);
        common::let_go(&root).await;
    }
}

/// A gateway's limits are never read: a new key brings it back.
#[tokio::test]
async fn a_refused_gateway_is_back_with_a_new_key() {
    let (root, owner) = (tempfile::tempdir().unwrap(), PersonId::new());
    let anthropic = Anthropic::start().await;
    let gateway = claude_in("work", &root.path().join("work"))
        + "kind = \"gateway\"\nurl = \"https://gateway.example.com\"\n";
    let home = root.path().join("home");
    folder("home", "token-two", "acc-2").write(&home);
    let entries = gateway + &claude_in("home", &home);
    let (kernel, harnesses) =
        machine_of(owner, root.path(), &entries, ["work", "home"], &anthropic).await;
    harnesses.at_work("work").refused(Limit::Window, None);
    assert_eq!(starts_on(&kernel, owner).await["id"], "home");
    let key = json!({ "harness": "work", "key": "sk-another" });
    let person = Participant::Person(owner);
    let set = kernel.call(
        person,
        "harnesses.set_key",
        None,
        Some(CommandId::new()),
        key,
    );
    set.await.unwrap();
    let starts = starts_on(&kernel, owner).await;
    assert_eq!(
        (&starts["id"], &starts["out"]),
        (&json!("work"), &Value::Null)
    );
}

#[tokio::test]
async fn two_organizations_of_one_account_stand_apart_and_so_does_a_sign_in_that_names_none() {
    let anthropic = Anthropic::start().await;
    anthropic.week("token-one", Some(100.0));
    anthropic.week("token-two", Some(10.0));
    let team = Folder {
        organization: Some("org-2"),
        ..folder("second", "token-two", "acc-1")
    };
    let nameless = |one: Folder| Folder { of: None, ..one };
    let first = folder("first", "token-one", "acc-1");
    for folders in [
        [first.clone(), team.clone()],
        [nameless(first), nameless(team)],
    ] {
        let (said, starts) = claudes(&folders, ["first", "second"], &anthropic).await;
        let apart = [
            listed("first", &[], &[100.0]),
            listed("second", &[], &[10.0]),
        ];
        assert_eq!(said, apart);
        assert_eq!(starts["id"], "second", "{starts}");
    }
}

/// An API key's account may run in a folder where a plan is signed in: it is
/// billed by its key, so the plan's limits are not its. It is not asked for
/// them, warned of them or out by them.
#[tokio::test]
async fn an_api_keys_account_is_not_the_subscription_its_folder_is_signed_in_to() {
    let anthropic = Anthropic::start().await;
    anthropic.week("token-one", Some(100.0));
    let root = tempfile::tempdir().unwrap();
    let home = root.path().join("home");
    folder("plan", "token-one", "acc-1").write(&home);
    let entries = claude_in("plan", &home) + &claude_in("api", &home) + "kind = \"api\"\n";
    let (said, starts, warned) = warned_of(
        PersonId::new(),
        root.path(),
        &entries,
        ["api", "plan"],
        &anthropic,
    )
    .await;
    let apart = [listed("plan", &[], &[100.0]), listed("api", &[], &[])];
    assert_eq!(said, apart);
    assert_eq!(
        (&starts["id"], &starts["out"]),
        (&json!("api"), &Value::Null)
    );
    assert_eq!((anthropic.asked().len(), warned), (1, 1));
}

/// A sign-in may name no organization: two of one account are then one
/// subscription, and one that names its own stands apart (ADR 0221,
/// decision 1).
#[tokio::test]
async fn sign_ins_of_one_account_that_name_no_organization_are_one_subscription() {
    let anthropic = Anthropic::start().await;
    anthropic.week("token-one", Some(100.0));
    anthropic.week("token-again", Some(100.0));
    anthropic.week("token-team", Some(10.0));
    let bare = |one: Folder| Folder {
        organization: None,
        ..one
    };
    let folders = [
        bare(folder("first", "token-one", "acc-1")),
        bare(folder("again", "token-again", "acc-1")),
        folder("team", "token-team", "acc-1"),
    ];
    let (said, starts) = claudes(&folders, ["first", "team"], &anthropic).await;
    let joined = [
        listed("first", &["again"], &[100.0]),
        listed("team", &[], &[10.0]),
    ];
    assert_eq!(said, joined);
    assert_eq!(starts["id"], "team", "{starts}");
}

#[tokio::test]
async fn a_subscriptions_limits_are_its_reading_that_worked_under_the_first_entry() {
    let anthropic = Anthropic::start().await;
    anthropic.week("token-one", None);
    anthropic.week("token-again", Some(100.0));
    anthropic.week("token-other", Some(10.0));
    let folders = [
        folder("first", "token-one", "acc-1"),
        folder("other", "token-other", "acc-3"),
        folder("again", "token-again", "acc-1"),
    ];
    let (said, starts) = claudes(&folders, ["first", "other"], &anthropic).await;
    let joined = [
        listed("first", &["again"], &[100.0]),
        listed("other", &[], &[10.0]),
    ];
    assert_eq!(said, joined);
    assert_eq!(starts["id"], "other", "{starts}");
}

/// The windows of a sign-in before are none of the next one's, nor of one
/// that names no account (ADR 0221, decision 4).
#[tokio::test]
async fn a_failed_read_keeps_no_limits_of_a_sign_in_it_does_not_know() {
    let root = tempfile::tempdir().unwrap();
    let anthropic = Anthropic::start().await;
    let home = root.path().join("claude");
    let entries = claude_in("claude", &home);
    let mine = folder("claude", "token-one", "acc-1");
    let nameless = Folder {
        of: None,
        ..mine.clone()
    };
    let other = folder("claude", "token-one", "acc-2");
    for (before, after, kept) in [
        (&mine, &mine, vec![40.0]),
        (&mine, &other, vec![]),
        (&mine, &nameless, vec![]),
        (&nameless, &nameless, vec![]),
        (&nameless, &mine, vec![]),
    ] {
        for (one, used, says) in [
            (before, Some(40.0), vec![40.0]),
            (after, None, kept.clone()),
        ] {
            one.write(&home);
            anthropic.week("token-one", used);
            let chain = ["claude", "claude"];
            let (said, _) = read_of(root.path(), &entries, chain, &anthropic).await;
            let whose = (before.of, after.of);
            assert_eq!(said, [listed("claude", &[], &says)], "{whose:?}");
        }
    }
}

/// Another signs in while the limits are read: they are read again, and
/// where that goes on, they are none's.
#[tokio::test]
async fn limits_read_as_another_signed_in_are_dropped() {
    let anthropic = Anthropic::start().await;
    anthropic.week("token-one", Some(100.0));
    anthropic.week("token-two", Some(10.0));
    for (changes, says) in [(1, vec![10.0]), (2, vec![])] {
        let root = tempfile::tempdir().unwrap();
        let home = root.path().join("claude");
        let entries = claude_in("claude", &home);
        folder("claude", "token-one", "acc-1").write(&home);
        let mut left = changes;
        *anthropic.first.lock().unwrap() = Some(Box::new(move || {
            if left > 0 {
                let next = if left == changes { "acc-2" } else { "acc-3" };
                folder("claude", "token-two", next).write(&home);
                left -= 1;
            }
        }));
        let chain = ["claude", "claude"];
        let (said, _) = read_of(root.path(), &entries, chain, &anthropic).await;
        assert_eq!(said, [listed("claude", &[], &says)], "{changes}");
    }
}

/// A sign-in to another while Anthropic is not reached leaves none of the
/// limits before it, and one that does not read as it is written is read
/// again.
#[tokio::test]
async fn a_sign_in_written_while_the_limits_are_read_is_the_one_they_are_of() {
    let root = tempfile::tempdir().unwrap();
    let anthropic = Anthropic::start().await;
    let home = root.path().join("claude");
    let entries = claude_in("claude", &home);
    let mine = folder("claude", "token-one", "acc-1");
    let chain = ["claude", "claude"];
    mine.write(&home);
    anthropic.week("token-one", Some(100.0));
    let (said, _) = read_of(root.path(), &entries, chain, &anthropic).await;
    assert_eq!(said, [listed("claude", &[], &[100.0])]);
    // Not reached, by the same sign-in: they stand.
    let hangs_up = || {
        let mut tokens = anthropic.by_token.lock().unwrap();
        tokens.insert("token-one".into(), (HANGS_UP, String::new()));
        tokens.insert("token-two".into(), (HANGS_UP, String::new()));
    };
    hangs_up();
    let (said, _) = read_of(root.path(), &entries, chain, &anthropic).await;
    assert_eq!(said, [listed("claude", &[], &[100.0])]);
    // An answer cut short is no account without limits.
    let cut = (200, "{\"seven_day\":".to_owned());
    (anthropic.by_token.lock().unwrap()).insert("token-one".into(), cut);
    let (said, _) = read_of(root.path(), &entries, chain, &anthropic).await;
    assert_eq!(said, [listed("claude", &[], &[100.0])]);
    hangs_up();
    // Another signs in meanwhile.
    let there = home.clone();
    *anthropic.first.lock().unwrap() = Some(Box::new(move || {
        folder("claude", "token-two", "acc-2").write(&there);
    }));
    let (said, _) = read_of(root.path(), &entries, chain, &anthropic).await;
    assert_eq!(said, [listed("claude", &[], &[])]);

    // The same one renewed, half written as it is looked at again.
    anthropic.week("token-one", Some(100.0));
    mine.write(&home);
    let (there, mut once) = (home.clone(), true);
    *anthropic.first.lock().unwrap() = Some(Box::new(move || {
        if std::mem::take(&mut once) {
            std::fs::write(there.join(".credentials.json"), "{\"claudeAi").unwrap();
            let there = there.clone();
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(60));
                folder("claude", "token-one", "acc-1").write(&there);
            });
        }
    }));
    let (said, _) = read_of(root.path(), &entries, chain, &anthropic).await;
    assert_eq!(said, [listed("claude", &[], &[100.0])]);
}

/// Writes the program `text` at `path`.
fn program(path: &Path, text: &str) {
    std::fs::write(path, text).unwrap();
    std::fs::set_permissions(path, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
}

/// An `agy` at `path`, signed in as `who` says, with `left` of its week.
fn antigravity(path: &Path, who: &str, left: f64) {
    let week = json!({ "id": "gemini-weekly", "window": "weekly",
        "remaining_fraction": left, "reset_time": "2099-01-01T00:00:00Z" });
    let groups = json!([{ "name": "Gemini", "buckets": [week] }]);
    let usage = json!({ "command": { "data": { "groups": groups } } });
    let text = format!(
        "#!/bin/sh\ncase \"$1\" in\n  login) echo '{who}' ;;\n  usage) echo '{usage}' ;;\nesac\n"
    );
    program(path, &text);
}

/// The warning of a limit is said once for whom it is of: once more for
/// another signed in to an entry that names no subscription, and not for a
/// read that did not learn whose it is.
#[tokio::test]
async fn a_limit_is_warned_of_again_only_as_another_signed_in() {
    let anthropic = Anthropic::start().await;
    let root = tempfile::tempdir().unwrap();
    let agy = root.path().join("agy");
    let entries = format!(
        "\n[[harness]]\nid = \"agy\"\nof = \"antigravity\"\ncommand = {agy:?}\ncli = {{ program = {agy:?} }}\n"
    );
    let owner = PersonId::new();
    let as_of = |email: &str| format!("Signed in as {email} (Google OAuth).");
    // None fails, and says no address.
    for (who, warned) in [
        (Some(as_of("p@example.com")), 1),
        (Some(as_of("P@example.com")), 1),
        (None, 1),
        (Some("busy".to_owned()), 1),
        (Some("busy".to_owned()), 1),
        (Some(as_of("w@example.com")), 2),
    ] {
        match &who {
            Some(who) => antigravity(&agy, who, 0.1),
            None => program(&agy, "#!/bin/sh\nexit 1\n"),
        }
        let read = warned_of(owner, root.path(), &entries, ["agy", "agy"], &anthropic).await;
        assert_eq!(read.2, warned, "{who:?}");
    }

    // Codex's app-server did not say the address twice.
    let root = tempfile::tempdir().unwrap();
    let entries = codex_in(root.path(), "mine", "space-1", "p@example.com");
    let week = "usedPercent: 5,";
    assert!(CODEX.contains(week));
    let full = CODEX.replace(week, "usedPercent: 90,");
    let silent = full.replace("email: \"p@example.com\",", "");
    for text in [&full, &silent, &silent, &full] {
        program(&root.path().join("codex-mine"), text);
        let read = warned_of(owner, root.path(), &entries, ["mine", "mine"], &anthropic).await;
        assert_eq!((read.0[0].2[0], read.2), (90.0, 1));
    }
}

/// Antigravity's CLI says an address alone, which names no subscription:
/// each entry stands by its own reading, as a default and as a fallback.
#[tokio::test]
async fn two_antigravities_of_one_address_stand_apart() {
    let root = tempfile::tempdir().unwrap();
    let anthropic = Anthropic::start().await;
    let mut entries = String::new();
    for (id, left) in [("out", 0.0), ("room", 0.9)] {
        let agy = root.path().join(id);
        antigravity(&agy, "Signed in as p@example.com (Google OAuth).", left);
        let agy = agy.display().to_string();
        entries += &format!(
            "\n[[harness]]\nid = {id:?}\nof = \"antigravity\"\ncommand = {agy:?}\ncli = {{ program = {agy:?} }}\n"
        );
    }
    let apart = [listed("out", &[], &[100.0]), listed("room", &[], &[10.0])];
    for chain in [["out", "room"], ["room", "out"]] {
        let (said, _) = read_of(root.path(), &entries, chain, &anthropic).await;
        for (one, other) in said.iter().zip(&apart) {
            assert_eq!((&one.0, &one.1), (&other.0, &other.1));
            assert!((one.2[0] - other.2[0]).abs() < 0.01, "{one:?}");
        }
    }
}

/// Codex's entry `id`, signed in to `workspace` as p@example.com in a home
/// of its own, whose app-server says it is `says`.
fn codex_in(root: &Path, id: &str, workspace: &str, says: &str) -> String {
    let claims = "eyJlbWFpbCI6InBAZXhhbXBsZS5jb20ifQ"; // {"email":"p@example.com"}
    let home = root.join(format!("home-{id}"));
    std::fs::create_dir_all(&home).unwrap();
    let auth =
        json!({ "tokens": { "account_id": workspace, "id_token": format!("h.{claims}.s") } });
    std::fs::write(home.join("auth.json"), auth.to_string()).unwrap();
    let codex = root.join(format!("codex-{id}"));
    program(&codex, &CODEX.replace("p@example.com", says));
    format!(
        "\n[[harness]]\nid = {id:?}\nof = \"codex\"\ncommand = \"acp\"\nenv = {{ CODEX_HOME = {home:?} }}\n\
         cli = {{ program = {codex:?}, variable = \"CODEX_PATH\" }}\n"
    )
}

/// Codex's two homes of one person in one workspace are one subscription,
/// where the app-server says the address the home does.
#[tokio::test]
async fn codexs_homes_are_joined_only_where_its_app_server_confirms_the_address() {
    let root = tempfile::tempdir().unwrap();
    let anthropic = Anthropic::start().await;
    let mut entries = String::new();
    for (id, workspace, says) in [
        ("mine", "space-1", "p@example.com"),
        ("again", "space-1", "p@example.com"),
        ("team", "space-2", "p@example.com"),
        ("other", "space-1", "w@example.com"),
        ("silent", "space-1", ""),
    ] {
        entries += &codex_in(root.path(), id, workspace, says);
    }
    // Codex says itself what it runs on, so a key's entry is read too.
    entries += &codex_in(root.path(), "keyed", "space-1", "p@example.com");
    entries += "kind = \"api\"\n";
    let (said, _) = read_of(root.path(), &entries, ["mine", "team"], &anthropic).await;
    let apart = [
        listed("mine", &["again"], &[5.0]),
        listed("team", &[], &[5.0]),
        listed("other", &[], &[5.0]),
        listed("silent", &[], &[5.0]),
        listed("keyed", &[], &[5.0]),
    ];
    assert_eq!(said, apart);
}
