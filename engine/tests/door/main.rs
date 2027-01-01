//! The engine's door (ADR 0124): a real engine, its `banda devices`, and a
//! device that comes in over a WebSocket by its own key.

#[path = "../common/mod.rs"]
mod common;
// A client's socket and its frames, as the kernel's tests of the door
// have them.
#[path = "../../../kernel/tests/common/mod.rs"]
mod socket;

mod logins;
#[cfg(unix)]
mod marks;
#[cfg(unix)]
mod members;
#[cfg(unix)]
mod moves_asked;
mod network;
mod pairing;
#[cfg(unix)]
mod push;
#[cfg(unix)]
mod roles;
#[cfg(unix)]
mod ssh;
#[cfg(unix)]
mod ssh_pairing;

#[cfg(unix)]
use banda_kernel::devices::invited_message;
use banda_kernel::devices::{ask_message, hello_message};
use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
#[cfg(unix)]
use ring::hmac;
use ring::rand::SystemRandom;
use ring::signature::{Ed25519KeyPair, KeyPair};
use serde_json::{Value, json};
use socket::{Socket, next, say};
use std::io::{BufRead, BufReader, Read, Write};
use std::process::{Child, Command, Stdio};
use std::time::Duration;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;

/// The newest protocol this build speaks.
const PROTOCOL: u32 = banda_kernel::devices::PROTOCOLS.max;

/// What the door says to each network it does not take (#2771).
#[cfg(unix)]
const NETWORK_UNREAD: &str = "This device's network could not be read. Ask who invited you to look at the invitation, or to make a new one.";

/// An engine of the test's own, as a window starts one, and its places.
struct Engine {
    dir: tempfile::TempDir,
    /// Its stdin stays open until the engine is to stop.
    child: Child,
    /// What it said as it began to serve.
    running: Value,
}

impl Engine {
    /// One with no Harness: none of the machine's own sign-ins is in
    /// its log.
    fn start() -> Engine {
        Self::start_in(signed_in_as(&[]))
    }

    fn start_in(dir: tempfile::TempDir) -> Engine {
        Self::start_on(dir, None)
    }

    /// One whose door a `tailscale` of the test's own says it serves, at
    /// [`SERVED`].
    #[cfg(unix)]
    fn start_served() -> Engine {
        Self::start_served_in(signed_in_as(&[]))
    }

    /// The same, in `dir`, as a test laid it out.
    #[cfg(unix)]
    fn start_served_in(dir: tempfile::TempDir) -> Engine {
        let path = fake_tailscale(&dir);
        Self::start_on(dir, Some(path))
    }

    /// The same, whose door asks a member's device for its own network, as
    /// none does until the rest of #2771 is in (`vouching::asked_for`).
    #[cfg(unix)]
    fn start_asking() -> Engine {
        let dir = signed_in_as(&[]);
        let path = fake_tailscale(&dir);
        Self::start_with(dir, &[("PATH", &path), ("BANDA_TEST_NETWORK", "1")])
    }

    fn start_on(dir: tempfile::TempDir, path: Option<String>) -> Engine {
        let path = path.iter().map(|path| ("PATH", path.as_str()));
        Self::start_with(dir, &path.collect::<Vec<_>>())
    }

    fn start_with(dir: tempfile::TempDir, envs: &[(&str, &str)]) -> Engine {
        common::own_top(dir.path());
        let mut serve = banda(&dir, &["serve", "--with-parent"]);
        serve.envs(envs.iter().copied());
        let mut child = serve
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut line = String::new();
        BufReader::new(child.stdout.take().unwrap())
            .read_line(&mut line)
            .unwrap();
        Engine {
            dir,
            child,
            running: serde_json::from_str(&line).expect("the engine says where it serves"),
        }
    }

    /// `banda` with `args`, on this engine: what it printed, as JSON.
    fn banda(&self, args: &[&str]) -> Value {
        let output = banda(&self.dir, args).output().unwrap();
        let said = String::from_utf8_lossy(&output.stdout);
        assert!(
            output.status.success(),
            "banda {args:?}: {said}{}",
            String::from_utf8_lossy(&output.stderr)
        );
        serde_json::from_str(said.trim()).unwrap()
    }

    /// `banda` with `args`, on this engine, which refuses it: what it
    /// printed, as JSON.
    fn refused(&self, args: &[&str]) -> Value {
        let output = banda(&self.dir, args).output().unwrap();
        assert!(!output.status.success(), "banda {args:?}: {output:?}");
        // `devices` says its refusal on stdout, as another machine's
        // `banda pair` reads it; any other command on stderr.
        match serde_json::from_slice(&output.stdout) {
            Ok(said) => said,
            Err(_) => refusal(&output.stderr),
        }
    }

    fn door(&self) -> u64 {
        self.running["door"]
            .as_u64()
            .expect("the engine has a door")
    }

    /// The API's port, for programs on this machine.
    fn port(&self) -> u64 {
        self.running["port"]
            .as_u64()
            .expect("the engine says its port")
    }

    fn host_key(&self) -> &str {
        self.running["host_key"].as_str().unwrap()
    }

    /// Stops it, and hands back its places for the next to start in.
    fn stop(mut self) -> tempfile::TempDir {
        drop(self.child.stdin.take());
        let _ = self.child.wait();
        self.dir
    }

    /// As [`Engine::stop`], with no time for a last word.
    #[cfg(unix)]
    fn killed(mut self) -> tempfile::TempDir {
        self.child.kill().unwrap();
        let _ = self.child.wait();
        self.dir
    }
}

/// `banda` on places of the test's own, as their owner.
fn banda(dir: &tempfile::TempDir, args: &[&str]) -> Command {
    let at = |name: &str| dir.path().join(name);
    let mut command = common::on(&at("config"));
    command
        .args(args)
        .env("BANDA_ROOT", at("root"))
        .env("BANDA_DATA", at("data"))
        .env("BANDA_STATE", at("state"))
        .env("BANDA_CACHE", at("cache"))
        .env("BANDA_THUMBNAILS", "")
        // With each push that did not go, and to which device.
        .env(
            "BANDA_LOG",
            "warn,banda_notifications=info,banda_network=info",
        )
        // A title's run would open a session of its own, whose shells a
        // test reads (ADR 0118).
        .env("BANDA_AUTO_TITLE", "off")
        // The page is the test's own, where it makes one: never what a
        // checkout happens to have built.
        .env("BANDA_PAGE_FILES", at("page"))
        .env_remove("BANDA_TOKEN")
        .env_remove("BANDA_ENGINE")
        .env_remove("BANDA_PROJECT")
        .env_remove("BANDA_SPACE")
        .env_remove("BANDA_ENGINE_AS");
    command
}

fn key() -> Ed25519KeyPair {
    let made = Ed25519KeyPair::generate_pkcs8(&SystemRandom::new()).unwrap();
    Ed25519KeyPair::from_pkcs8(made.as_ref()).unwrap()
}

fn public(key: &Ed25519KeyPair) -> String {
    URL_SAFE_NO_PAD.encode(key.public_key().as_ref())
}

const WINDOW: &str = "app://banda";

const NONCE: &str = "a-nonce-of-the-device";

/// `device` knocks at the door on `port` from Banda's window and says
/// `hello`, signed by `key`: the door's answer, and the socket.
async fn come_in(port: u64, device: &Value, key: &Ed25519KeyPair) -> (Socket, Value) {
    come_in_from(port, device, key, Some(WINDOW)).await
}

/// As [`come_in`], from a page of `origin`, or from a program with none.
async fn come_in_from(
    port: u64,
    device: &Value,
    key: &Ed25519KeyPair,
    origin: Option<&str>,
) -> (Socket, Value) {
    let mut request = format!("ws://127.0.0.1:{port}/ws")
        .into_client_request()
        .unwrap();
    if let Some(origin) = origin {
        (request.headers_mut()).insert("origin", origin.parse().unwrap());
    }
    let (mut socket, _) = tokio_tungstenite::connect_async(request).await.unwrap();
    let challenge = next(&mut socket).await;
    assert_eq!(challenge["type"], "challenge", "{challenge}");
    let said = hello_message(
        challenge["nonce"].as_str().unwrap(),
        challenge["host_key"].as_str().unwrap(),
        origin.unwrap_or_default(),
        NONCE,
    );
    let hello = json!({
        "type": "hello",
        "protocol": { "min": PROTOCOL, "max": PROTOCOL },
        "device": device,
        "nonce": NONCE,
        "sig": URL_SAFE_NO_PAD.encode(key.sign(said.as_bytes())),
    });
    say(&mut socket, hello).await;
    let answer = next(&mut socket).await;
    (socket, answer)
}

/// A plain `GET` of `path` on this machine's `port`, with `headers`: the
/// answer's first line, and its body.
fn get(port: u64, path: &str, headers: &str) -> (String, String) {
    let mut stream = std::net::TcpStream::connect(("127.0.0.1", port as u16)).unwrap();
    write!(
        stream,
        "GET {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n{headers}\r\n"
    )
    .unwrap();
    let mut answer = String::new();
    stream.read_to_string(&mut answer).unwrap();
    let (head, body) = answer.split_once("\r\n\r\n").unwrap_or((&answer, ""));
    (
        head.lines().next().unwrap_or_default().to_owned(),
        body.to_owned(),
    )
}

/// The refusal a command said on stderr, its one line of JSON (ADR 0171,
/// decision 5), or null when it said none.
fn refusal(stderr: &[u8]) -> Value {
    let said = String::from_utf8_lossy(stderr);
    let line = said.lines().rev().find(|line| line.starts_with('{'));
    line.and_then(|line| serde_json::from_str(line).ok())
        .unwrap_or(Value::Null)
}

/// A browser's page at this machine's door, as one served from it.
const BROWSER: &str = "https://arc.example";

/// A device that holds `key` knocks at the door on `port` from a page of
/// `BROWSER` and asks to be paired as `name`: the door's answer, and the
/// socket it waits on.
async fn ask(port: u64, key: &Ed25519KeyPair, name: &str) -> (Socket, Value, Value) {
    ask_invited(port, key, name, None).await
}

/// The proof that the device of `key` holds the invitation of `secret`,
/// on the connection the door gave `nonce`.
#[cfg(unix)]
fn proof(secret: &str, nonce: &str, key: &Ed25519KeyPair) -> String {
    let secret = URL_SAFE_NO_PAD.decode(secret).unwrap();
    let secret = hmac::Key::new(hmac::HMAC_SHA256, &secret);
    let said = invited_message(nonce, &public(key));
    URL_SAFE_NO_PAD.encode(hmac::sign(&secret, said.as_bytes()))
}

/// As [`ask`], with what `invited` makes of the door's nonce as its proof
/// of an invitation.
async fn ask_invited(
    port: u64,
    key: &Ed25519KeyPair,
    name: &str,
    invited: Option<&dyn Fn(&str) -> String>,
) -> (Socket, Value, Value) {
    ask_bringing(port, key, name, invited, false).await
}

/// As [`ask_invited`]; where it `brings` its own network, it says so
/// (#2771).
async fn ask_bringing(
    port: u64,
    key: &Ed25519KeyPair,
    name: &str,
    invited: Option<&dyn Fn(&str) -> String>,
    brings: bool,
) -> (Socket, Value, Value) {
    let mut request = format!("ws://127.0.0.1:{port}/ws")
        .into_client_request()
        .unwrap();
    (request.headers_mut()).insert("origin", BROWSER.parse().unwrap());
    let (mut socket, _) = tokio_tungstenite::connect_async(request).await.unwrap();
    let challenge = next(&mut socket).await;
    let said = ask_message(
        challenge["nonce"].as_str().unwrap(),
        challenge["host_key"].as_str().unwrap(),
        BROWSER,
        &public(key),
        "browser",
        name,
    );
    let mut asks = json!({
        "type": "ask",
        "key": public(key),
        "name": name,
        "kind": "browser",
        "sig": URL_SAFE_NO_PAD.encode(key.sign(said.as_bytes())),
    });
    if let Some(invited) = invited {
        asks["invited"] = json!(invited(challenge["nonce"].as_str().unwrap()));
    }
    if brings {
        asks["network"] = json!(true);
    }
    say(&mut socket, asks).await;
    let answer = next(&mut socket).await;
    (socket, challenge, answer)
}

/// Where the test's `tailscale` says a door is served.
#[cfg(unix)]
const SERVED: &str = "https://arc.example.ts.net";

/// A `tailscale` for the test, in `bin` of `dir`: asked what it serves,
/// it says the door of the engine whose state is in `dir`, at [`SERVED`].
#[cfg(unix)]
fn fake_tailscale(dir: &tempfile::TempDir) -> String {
    use std::os::unix::fs::PermissionsExt;
    let script = "#!/bin/sh\n\
         port=$(sed -n 's/.*\"door\": *\\([0-9]*\\).*/\\1/p' \"$BANDA_STATE/engine.json\")\n\
         printf '{\"Web\":{\"arc.example.ts.net:443\":{\"Handlers\":{\"/\":\
         {\"Proxy\":\"http://127.0.0.1:%s\"}}}}}' \"$port\"\n";
    let bin = dir.path().join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    std::fs::write(bin.join("tailscale"), script).unwrap();
    std::fs::set_permissions(
        bin.join("tailscale"),
        std::fs::Permissions::from_mode(0o755),
    )
    .unwrap();
    format!(
        "{}:{}",
        bin.display(),
        std::env::var("PATH").unwrap_or_default()
    )
}

/// A stream on this machine's engine, as main hears it, until dropped.
#[cfg(unix)]
struct Hearing {
    asked: Child,
    words: std::sync::mpsc::Receiver<Value>,
    within: Duration,
}

#[cfg(unix)]
impl Hearing {
    fn of(here: &Engine, method: &str, params: &Value, within: Duration) -> Hearing {
        let args = ["call", method, "--params", &params.to_string()];
        let mut asked = (banda(&here.dir, &args).stdout(Stdio::piped()).spawn()).unwrap();
        let said = BufReader::new(asked.stdout.take().unwrap());
        let (tells, words) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            for line in said.lines().map_while(Result::ok) {
                let _ = tells.send(serde_json::from_str(&line).unwrap());
            }
        });
        Hearing {
            asked,
            words,
            within,
        }
    }

    /// The next word in which the machine stands so.
    #[track_caller]
    fn until(&self, state: &str) -> Value {
        self.hear(|word| word["reach"]["state"] == state)
    }

    /// The caller identifies which wait timed out, even for two words
    /// of the same stream (#3934).
    #[track_caller]
    fn hear(&self, wanted: impl Fn(&Value) -> bool) -> Value {
        let until = std::time::Instant::now() + self.within;
        let mut heard = Vec::new();
        while let Some(left) = until.checked_duration_since(std::time::Instant::now()) {
            let Ok(word) = self.words.recv_timeout(left) else {
                break;
            };
            if wanted(&word) {
                return word;
            }
            heard.push(word);
        }
        panic!("the stream did not say it: {heard:?}");
    }
}

#[cfg(unix)]
impl Drop for Hearing {
    fn drop(&mut self) {
        let _ = self.asked.kill();
        let _ = self.asked.wait();
    }
}

/// What the engine answers the call `frame` on `socket`.
async fn called(socket: &mut Socket, frame: Value) -> Value {
    say(socket, frame).await;
    next(socket).await
}

/// Places of the test's own whose `harnesses.toml` lists a Claude Code
/// Account for each of `logins`, each folder signed in as that login.
fn signed_in_as(logins: &[&str]) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let config = dir.path().join("config");
    std::fs::create_dir_all(&config).unwrap();
    let mut list = String::new();
    for login in logins {
        let folder = dir.path().join(format!("claude-{login}"));
        std::fs::create_dir_all(&folder).unwrap();
        let oauth = json!({ "claudeAiOauth": {
            "accessToken": "test", "refreshToken": format!("refresh-{login}"),
        } });
        std::fs::write(folder.join(".credentials.json"), oauth.to_string()).unwrap();
        let account = json!({ "oauthAccount": {
            "accountUuid": login, "emailAddress": format!("{login}@example.com"),
        } });
        std::fs::write(folder.join(".claude.json"), account.to_string()).unwrap();
        list.push_str(&format!(
            "[[harness]]\nid = \"claude-{login}\"\nof = \"claude\"\nname = \"{}\"\ncommand = \"true\"\nenv = {{ CLAUDE_CONFIG_DIR = {:?} }}\n",
            login.to_uppercase(),
            folder.display().to_string(),
        ));
    }
    std::fs::write(config.join("harnesses.toml"), list).unwrap();
    dir
}

/// Where a new Task starts, once that is `id`, or as it is after a while.
#[cfg(unix)]
fn starts_on(engine: &Engine, id: &str) -> Value {
    let read = || engine.banda(&["call", "harnesses.starts_on"])["ok"]["starts"].clone();
    common::wait_for(Duration::from_secs(20), || {
        Some(read()).filter(|now| now["id"] == id)
    })
    .unwrap_or_else(read)
}

/// An engine served as [`Engine::start_served`] is, whose one Harness is
/// the fake agent: it writes what the shell of the last session it opened
/// is handed for `banda` in `shells.json` of its places.
#[cfg(unix)]
fn start_with_an_agent() -> Engine {
    let dir = tempfile::tempdir().unwrap();
    let config = dir.path().join("config");
    common::fake_harness(&config, &dir.path().join("shells.json"), None);
    let path = fake_tailscale(&dir);
    Engine::start_on(dir, Some(path))
}

/// The secret of the invitation `made` answered and its links, as its
/// maker reads them by its id: the command's answer keeps none (#3115).
fn link_of(engine: &Engine, made: &Value) -> Value {
    let id = json!({ "id": made["ok"]["id"] }).to_string();
    let read = engine.banda(&["call", "network.invitation", "--params", &id]);
    assert!(read["ok"]["secret"].is_string(), "{read}");
    read["ok"].clone()
}

/// The secret alone.
#[cfg(unix)]
fn secret_of(engine: &Engine, made: &Value) -> String {
    link_of(engine, made)["secret"].as_str().unwrap().to_owned()
}

/// The same, read in the session on `socket` that made it.
#[cfg(unix)]
async fn secret_in(socket: &mut Socket, made: &Value) -> String {
    let read = json!({
        "type": "call", "id": 1, "method": "network.invitation",
        "params": { "id": made["ok"]["id"] },
    });
    let read = called(socket, read).await;
    let secret = read["ok"]["secret"].as_str();
    secret.unwrap_or_else(|| panic!("{read}")).to_owned()
}

/// The device of `key` asks at `engine`'s door as `name`, from a page of
/// `BROWSER`, with the invitation of `secret`: the device it is paired as.
#[cfg(unix)]
async fn invited_in(engine: &Engine, secret: &str, key: &Ed25519KeyPair, name: &str) -> Value {
    let holds = |nonce: &str| proof(secret, nonce, key);
    // It would bring its own network, and no engine asks for it yet: its
    // door says a protocol from before (`vouching::asked_for`).
    let (mut socket, challenge, asked) =
        ask_bringing(engine.door(), key, name, Some(&holds), true).await;
    assert_eq!(asked["type"], "asked", "{asked}");
    assert!(
        challenge["protocol"]["max"].as_u64() < Some(4),
        "{challenge}"
    );
    assert!(asked.get("network").is_none(), "{asked}");
    let paired = next(&mut socket).await;
    assert_eq!(paired["type"], "paired", "{paired}");
    paired["device"].clone()
}

/// What the engine answers `method` with `params` on `socket`, in
/// `project` where one is named: a command, under an ID of its own.
#[cfg(unix)]
async fn commanded(
    socket: &mut Socket,
    method: &str,
    project: Option<&str>,
    params: Value,
) -> Value {
    let mut frame = json!({
        "type": "call", "id": 1, "method": method,
        "command": banda_kernel::CommandId::new(), "params": params,
    });
    if let Some(project) = project {
        frame["project"] = json!(project);
    }
    called(socket, frame).await
}

/// An admin's invitation with a role makes a member of whoever comes in
/// by it (ADR 0179, decision 15): `engine`'s owner makes one, and a phone
/// comes in by it. The member's ID, and the phone's session.
#[cfg(unix)]
async fn a_member_comes_in(engine: &Engine, phone: &Ed25519KeyPair) -> (Value, Value, Socket) {
    let made = engine.banda(&[
        "call",
        "network.invite",
        "--params",
        r#"{"role":"member","name":"Ann"}"#,
    ]);
    let secret = secret_of(engine, &made);
    let device = invited_in(engine, &secret, phone, "Ann's phone").await;
    let members = engine.banda(&["call", "members.list"])["ok"].clone();
    let members = members.as_array().unwrap();
    assert_eq!(members.len(), 2, "{members:?}");
    let ann = (members.iter().find(|one| one["role"] == "member"))
        .expect("a member, as the invitation offered");
    assert_eq!(ann["name"], "Ann", "the name the invitation gave");
    let ann = ann["person"].clone();
    let (session, welcome) = come_in_from(engine.door(), &device, phone, Some(BROWSER)).await;
    assert_eq!(welcome["type"], "welcome", "{welcome}");
    (ann, device, session)
}

/// What `engine`'s machine is called, as its refusals name it.
#[cfg(unix)]
fn machine_name(engine: &Engine) -> String {
    let status = engine.banda(&["status"]);
    status["named"]["name"].as_str().unwrap().to_owned()
}

/// What a member, and an Agent of theirs, is told of the own of a
/// machine called `machine`.
#[cfg(unix)]
fn only_an_admin(machine: &str) -> String {
    format!("Only the owner or an admin of {machine} changes this.")
}

#[cfg(unix)]
const ONLY_READS: &str = "A viewer of this machine reads, and changes nothing.";

#[cfg(unix)]
const ONLY_THE_OWNER: &str = "Only this machine's owner changes this: it is their own.";

/// The session of a Person `engine`'s owner let in as `role`, by the name
/// `name`, come in from a phone of theirs: invited so, or, as the viewer
/// role is not given out yet (#3418), invited as a member and made one.
#[cfg(unix)]
async fn comes_in_as(engine: &Engine, role: &str, name: &str) -> Socket {
    let invited = if role == "viewer" { "member" } else { role };
    let offered = json!({ "role": invited, "name": name }).to_string();
    let made = engine.banda(&["call", "network.invite", "--params", &offered]);
    let secret = secret_of(engine, &made);
    let phone = key();
    let device = invited_in(engine, &secret, &phone, &format!("{name}'s phone")).await;
    if role != invited {
        let person = person_called(engine, name);
        let made = json!({ "person": person, "role": role }).to_string();
        engine.banda(&["call", "members.role", "--params", &made]);
    }
    let (session, welcome) = come_in_from(engine.door(), &device, &phone, Some(BROWSER)).await;
    assert_eq!(welcome["type"], "welcome", "{welcome}");
    session
}

/// The member of `engine`'s machine by the name `name`.
#[cfg(unix)]
fn person_called(engine: &Engine, name: &str) -> Value {
    let members = engine.banda(&["call", "members.list"])["ok"].clone();
    let one = (members.as_array().unwrap().iter()).find(|one| one["name"] == name);
    one.expect("a member")["person"].clone()
}

/// Each of `calls` on `session`, refused in `words`.
#[cfg(unix)]
async fn refuses(session: &mut Socket, calls: &[(&str, Value)], words: &str) {
    for (method, params) in calls {
        let refused = commanded(session, method, None, params.clone()).await;
        assert_eq!(
            refused["error"]["message"], words,
            "{method} {params}: {refused}"
        );
    }
}

/// What its Agent's `banda` answers, under the pass of the session
/// `engine`'s fake agent opened, once it has: the call's whole output.
#[cfg(unix)]
fn its_agent(engine: &Engine) -> impl Fn(&[&str]) -> std::process::Output + '_ {
    let agent = agents_command(engine);
    move |args| agent(args).output().unwrap()
}

/// [`its_agent`]'s `banda`, to run as the test likes.
#[cfg(unix)]
fn agents_command(engine: &Engine) -> impl Fn(&[&str]) -> Command + '_ {
    let session = passes_of(engine)["session"].clone();
    move |args| under(engine, &session, args)
}

/// The passes `engine`'s fake agent was given, once it opened a session: the
/// `process`'s and the `session`'s own.
#[cfg(unix)]
fn passes_of(engine: &Engine) -> Value {
    let shells = engine.dir.path().join("shells.json");
    let read = || serde_json::from_slice::<Value>(&std::fs::read(&shells).ok()?).ok();
    common::wait_for(Duration::from_secs(30), read).expect("a session opened")
}

/// `banda` with `args`, under the pass `pass`, one of [`passes_of`].
#[cfg(unix)]
fn under(engine: &Engine, pass: &Value, args: &[&str]) -> Command {
    let mut agent = banda(&engine.dir, args);
    for name in ["BANDA_TOKEN", "BANDA_ENGINE"] {
        agent.env(name, pass[name].as_str().unwrap());
    }
    agent
}

/// A Task of the owner's in a Project of theirs, its first turn done: the
/// Project, the Task, and its Agent's `banda` under its pass, which does
/// what it is asked.
#[cfg(unix)]
fn a_task(engine: &Engine) -> (String, Value, impl Fn(&[&str]) -> Value) {
    let made = engine.banda(&["call", "projects.create", "--params", r#"{"name":"Work"}"#]);
    let work = made["ok"]["id"].as_str().unwrap().to_owned();
    let hello = json!({ "harness": "fake", "text": "hello" }).to_string();
    let sent = engine.banda(&[
        "call",
        "agents.send",
        "--params",
        &hello,
        "--project",
        &work,
    ]);
    let task = sent["ok"]["task"].clone();
    let done = || {
        let listed = listed(
            &engine.banda(&["call", "agents.tasks", "--project", &work]),
            &task,
        );
        (listed["stands"]["calls"] == "done").then_some(())
    };
    common::wait_for(Duration::from_secs(30), done).expect("its turn ends");
    let agent = its_agent(engine);
    let as_agent = move |args: &[&str]| {
        let said = agent(args);
        assert!(said.status.success(), "{args:?}: {said:?}");
        serde_json::from_slice::<Value>(&said.stdout).unwrap()
    };
    (work, task, as_agent)
}

/// `task` in `list`, as `agents.tasks` answered it.
#[cfg(unix)]
fn listed(list: &Value, task: &Value) -> Value {
    let tasks = list["ok"]["tasks"].as_array();
    let found = (tasks.into_iter().flatten()).find(|one| one["id"] == *task);
    found.unwrap_or_else(|| panic!("{list}")).clone()
}

/// What the engine wrote in its log.
fn logged(engine: &Engine) -> String {
    std::fs::read_to_string(engine.dir.path().join("state/logs/engine.log")).unwrap_or_default()
}
